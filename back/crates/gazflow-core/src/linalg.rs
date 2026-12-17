//! Sparse pivoted LU with reusable symbolic ordering and numerical factors.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use dyn_stack::{MemBuffer, MemStack};
use faer::perm::Perm;
use faer::sparse::linalg::LuError;
use faer::sparse::linalg::colamd;
use faer::sparse::linalg::lu::simplicial::{
    SimplicialLu, factorize_simplicial_numeric_lu, factorize_simplicial_numeric_lu_scratch,
};
use faer::sparse::{FaerError, SparseColMatRef, SymbolicSparseColMat};
use faer::{Conj, MatMut, Par};
use thiserror::Error;

/// Canonical compressed column structure of a nonempty square matrix.
/// Cloning shares the validated indices without copying them.
#[derive(Clone, Debug)]
pub struct CscPattern(Arc<SymbolicSparseColMat<usize>>);

impl CscPattern {
    /// Validates column offsets and strictly increasing, in-bounds row indices per column.
    /// A stored position may carry a numerical zero without changing the structure.
    pub fn try_new(
        dimension: usize,
        col_offsets: Vec<usize>,
        row_indices: Vec<usize>,
    ) -> Result<Self, SparseError> {
        if dimension == 0
            || dimension > isize::MAX as usize
            || row_indices.len() > isize::MAX as usize
            || col_offsets.len() != dimension + 1
            || col_offsets.first() != Some(&0)
            || col_offsets.last() != Some(&row_indices.len())
        {
            return Err(SparseError::InvalidPattern);
        }
        for offsets in col_offsets.windows(2) {
            let Some(rows) = row_indices.get(offsets[0]..offsets[1]) else {
                return Err(SparseError::InvalidPattern);
            };
            if rows.last().is_some_and(|&row| row >= dimension)
                || rows.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(SparseError::InvalidPattern);
            }
        }
        Ok(Self(Arc::new(SymbolicSparseColMat::new_checked(
            dimension,
            dimension,
            col_offsets,
            None,
            row_indices,
        ))))
    }

    /// Number of rows and columns.
    pub fn dimension(&self) -> usize {
        self.0.nrows()
    }

    /// Number of stored coordinates, including positions holding numerical zeros.
    pub fn nnz(&self) -> usize {
        self.row_indices().len()
    }

    /// Offsets into the row index and coefficient arrays, including the final offset.
    pub fn col_offsets(&self) -> &[usize] {
        self.0.col_ptr()
    }

    /// Row indices in ascending order within each column.
    pub fn row_indices(&self) -> &[usize] {
        self.0.row_idx()
    }

    pub(crate) fn same_structure(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.col_offsets() == other.col_offsets()
                && self.row_indices() == other.row_indices())
    }
}

/// Failure to analyze, factorize, or solve a sparse system.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SparseError {
    /// The compressed-column structure is invalid.
    #[error("invalid square compressed column structure")]
    InvalidPattern,
    /// Coefficients were supplied for a different matrix structure.
    #[error("matrix structure differs from the symbolic analysis")]
    PatternChanged,
    /// The supplied coefficient or RHS vector has the wrong length.
    #[error("expected {expected} values, received {actual}")]
    WrongLength {
        /// Required number of values.
        expected: usize,
        /// Supplied number of values.
        actual: usize,
    },
    /// A matrix coefficient or RHS value is not finite.
    #[error("non-finite matrix coefficient or right-hand side")]
    NonFiniteInput,
    /// A factor or solution produced by the numerical algorithm is not finite.
    #[error("non-finite sparse factor or solution")]
    NonFiniteResult,
    /// The input pattern does not admit a complete pivot sequence.
    #[error("structurally singular matrix at pivot {index}")]
    StructuralSingularity {
        /// Position in the permuted pivot sequence.
        index: usize,
    },
    /// The numerical factorization did not complete, for example due to an exact zero pivot.
    #[error("sparse numerical factorization broke down")]
    NumericBreakdown,
    /// The solver could not allocate workspace or factor storage.
    #[error("sparse solver allocation failed")]
    OutOfMemory,
    /// An index exceeds the range supported by the solver.
    #[error("sparse solver index overflow")]
    IndexOverflow,
    /// A backend error without a corresponding portable error variant.
    #[error("sparse solver error: {0}")]
    Backend(String),
}

/// Analyzes a matrix structure once, then factorizes multiple sets of coefficients or solves
/// multiple right-hand sides from an existing factorization.
pub trait SparseSolver {
    /// Analysis of a specific compressed-column structure.
    type Symbolic;
    /// Factorization for a particular set of coefficients.
    type Numeric;

    /// Performs symbolic analysis for the supplied matrix structure.
    fn analyze(&self, pattern: &CscPattern) -> Result<Self::Symbolic, SparseError>;

    /// Factors one matrix. `values` follow the CSC order of `pattern`, which must match `symbolic`.
    fn factorize(
        &self,
        symbolic: &Self::Symbolic,
        pattern: &CscPattern,
        values: &[f64],
    ) -> Result<Self::Numeric, SparseError>;

    /// Solves `A x = rhs` using existing numerical factors, preserving the input RHS.
    fn solve(&self, numeric: &Self::Numeric, rhs: &[f64]) -> Result<Vec<f64>, SparseError>;
}

/// Single-threaded faer simplicial LU with COLAMD ordering and partial row pivoting.
#[derive(Clone, Copy, Debug, Default)]
pub struct FaerSparseLu;

/// Reusable validated structure and fill-reducing column permutation.
#[cfg_attr(feature = "c12-prefix", derive(Clone))]
pub struct FaerSymbolicLu {
    pattern: CscPattern,
    col_perm: Arc<Perm<usize>>,
}

/// Numerical factors and row and column permutations for repeated solves.
pub struct FaerNumericLu {
    factors: SimplicialLu<usize, f64>,
    row_perm: Perm<usize>,
    col_perm: Arc<Perm<usize>>,
    stats: SparseFactorStats,
}

/// Storage observed for a completed factorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SparseFactorStats {
    /// Stored coordinates in L and U, including both factor diagonals.
    pub stored_factor_entries: usize,
    /// Logical CSC payload of L and U, excluding permutations and allocation overhead.
    pub csc_factor_bytes: usize,
    /// Scratch bytes requested by faer for numerical factorization.
    pub factorization_scratch_bytes: usize,
}

impl FaerNumericLu {
    /// Returns counts and logical sizes, independent of allocator capacity and process RSS.
    pub fn stats(&self) -> SparseFactorStats {
        self.stats
    }
}

impl SparseSolver for FaerSparseLu {
    type Symbolic = FaerSymbolicLu;
    type Numeric = FaerNumericLu;

    fn analyze(&self, pattern: &CscPattern) -> Result<Self::Symbolic, SparseError> {
        #[cfg(feature = "d14-timings")]
        let _cost = crate::timings::scope("symbolic");
        let n = pattern.dimension();
        let mut forward = try_zeroed(n, 0usize)?;
        let mut inverse = try_zeroed(n, 0usize)?;
        let mut scratch = MemBuffer::try_new(colamd::order_scratch::<usize>(n, n, pattern.nnz()))
            .map_err(|_| SparseError::OutOfMemory)?;
        colamd::order(
            &mut forward,
            &mut inverse,
            pattern.0.as_ref().as_ref(),
            Default::default(),
            MemStack::new(&mut scratch),
        )
        .map_err(faer_error)?;
        Ok(FaerSymbolicLu {
            pattern: pattern.clone(),
            col_perm: Arc::new(Perm::new_checked(
                forward.into_boxed_slice(),
                inverse.into_boxed_slice(),
                n,
            )),
        })
    }

    fn factorize(
        &self,
        symbolic: &Self::Symbolic,
        pattern: &CscPattern,
        values: &[f64],
    ) -> Result<Self::Numeric, SparseError> {
        #[cfg(feature = "d14-timings")]
        let _cost = crate::timings::scope("factorization");
        if !symbolic.pattern.same_structure(pattern) {
            return Err(SparseError::PatternChanged);
        }
        validate_values(values, pattern.nnz())?;
        let n = pattern.dimension();
        let matrix = SparseColMatRef::new(symbolic.pattern.0.as_ref().as_ref(), values);
        let mut forward = try_zeroed(n, 0usize)?;
        let mut inverse = try_zeroed(n, 0usize)?;
        let scratch_req = factorize_simplicial_numeric_lu_scratch::<usize, f64>(n, n);
        let mut scratch = MemBuffer::try_new(scratch_req).map_err(|_| SparseError::OutOfMemory)?;
        let mut factors = SimplicialLu::new();

        // faer 0.22's simplicial LU panics on a zero numerical pivot. Local buffers are
        // discarded on failure, so an unsuccessful factorization cannot invalidate the analysis.
        catch_unwind(AssertUnwindSafe(|| {
            factorize_simplicial_numeric_lu(
                &mut forward,
                &mut inverse,
                &mut factors,
                matrix,
                symbolic.col_perm.as_ref().as_ref(),
                MemStack::new(&mut scratch),
            )
        }))
        .map_err(|_| SparseError::NumericBreakdown)?
        .map_err(|err| match err {
            LuError::SymbolicSingular { index } => SparseError::StructuralSingularity { index },
            LuError::Generic(err) => faer_error(err),
        })?;

        let lower = factors.l_factor_unsorted();
        let upper = factors.u_factor_unsorted();
        let lower_nnz = lower.compute_nnz();
        let upper_nnz = upper.compute_nnz();
        if lower.val()[..lower_nnz]
            .iter()
            .chain(&upper.val()[..upper_nnz])
            .any(|value| !value.is_finite())
        {
            return Err(SparseError::NonFiniteResult);
        }
        let stored_factor_entries = lower_nnz + upper_nnz;
        let stats = SparseFactorStats {
            stored_factor_entries,
            csc_factor_bytes: stored_factor_entries * (size_of::<usize>() + size_of::<f64>())
                + 2 * (n + 1) * size_of::<usize>(),
            factorization_scratch_bytes: scratch_req.size_bytes(),
        };
        Ok(FaerNumericLu {
            factors,
            row_perm: Perm::new_checked(forward.into_boxed_slice(), inverse.into_boxed_slice(), n),
            col_perm: Arc::clone(&symbolic.col_perm),
            stats,
        })
    }

    fn solve(&self, numeric: &Self::Numeric, rhs: &[f64]) -> Result<Vec<f64>, SparseError> {
        #[cfg(feature = "d14-timings")]
        let _cost = crate::timings::scope("linear_solve");
        let n = numeric.factors.nrows();
        validate_values(rhs, n)?;
        let mut solution = try_zeroed(n, 0.0)?;
        solution.copy_from_slice(rhs);
        let mut work = try_zeroed(n, 0.0)?;
        numeric.factors.solve_in_place_with_conj(
            numeric.row_perm.as_ref(),
            numeric.col_perm.as_ref().as_ref(),
            Conj::No,
            MatMut::from_column_major_slice_mut(&mut solution, n, 1),
            Par::Seq,
            MatMut::from_column_major_slice_mut(&mut work, n, 1),
        );
        if solution.iter().any(|value| !value.is_finite()) {
            return Err(SparseError::NonFiniteResult);
        }
        Ok(solution)
    }
}

fn validate_values(values: &[f64], expected: usize) -> Result<(), SparseError> {
    if values.len() != expected {
        return Err(SparseError::WrongLength {
            expected,
            actual: values.len(),
        });
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err(SparseError::NonFiniteInput);
    }
    Ok(())
}

fn try_zeroed<T: Copy>(count: usize, zero: T) -> Result<Vec<T>, SparseError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| SparseError::OutOfMemory)?;
    values.resize(count, zero);
    Ok(values)
}

fn faer_error(err: FaerError) -> SparseError {
    match err {
        FaerError::IndexOverflow => SparseError::IndexOverflow,
        FaerError::OutOfMemory => SparseError::OutOfMemory,
        _ => SparseError::Backend(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saddle_pattern() -> CscPattern {
        CscPattern::try_new(3, vec![0, 2, 4, 6], vec![1, 2, 0, 1, 0, 2]).unwrap()
    }

    fn assert_solution(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            assert!(
                (actual - expected).abs() < 1e-12,
                "expected {expected}, got {actual}"
            );
        }
    }

    #[test]
    fn reuses_symbolic_pattern_with_new_coefficients_and_numeric_factors_with_new_rhs() {
        let solver = FaerSparseLu;
        let pattern = saddle_pattern();
        let symbolic = solver.analyze(&pattern).unwrap();
        // [0, B; Bᵀ, -D], B = [1, -1]. The RHS values are matrix-vector products.
        let first = solver
            .factorize(&symbolic, &pattern, &[1., -1., 1., -2., -1., -3.])
            .unwrap();
        assert_solution(
            &solver.solve(&first, &[-2., -4., -17.]).unwrap(),
            &[2., 3., 5.],
        );
        assert_solution(
            &solver.solve(&first, &[-2., -9., -17.]).unwrap(),
            &[-1., 4., 6.],
        );
        let second = solver
            .factorize(&symbolic, &pattern, &[1., -1., 1., -4., -1., -5.])
            .unwrap();
        assert_solution(
            &solver.solve(&second, &[-2., -17., -29.]).unwrap(),
            &[-1., 4., 6.],
        );
        assert_solution(
            &solver.solve(&first, &[-2., -4., -17.]).unwrap(),
            &[2., 3., 5.],
        );
        assert!(first.stats().stored_factor_entries >= pattern.nnz());
    }

    #[test]
    fn rejects_different_pattern_even_with_matching_dimension_and_entry_count() {
        let solver = FaerSparseLu;
        let original = saddle_pattern();
        let changed = CscPattern::try_new(3, vec![0, 2, 4, 6], vec![0, 2, 0, 1, 0, 2]).unwrap();
        let symbolic = solver.analyze(&original).unwrap();
        let result = solver.factorize(&symbolic, &changed, &[1., -1., 1., -2., -1., -3.]);
        assert!(matches!(result, Err(SparseError::PatternChanged)));
    }

    #[test]
    fn invalid_inputs_return_errors() {
        let solver = FaerSparseLu;
        assert!(matches!(
            CscPattern::try_new(2, vec![0, 2, 2], vec![0, 0]),
            Err(SparseError::InvalidPattern)
        ));
        let pattern = saddle_pattern();
        let symbolic = solver.analyze(&pattern).unwrap();
        assert!(matches!(
            solver.factorize(&symbolic, &pattern, &[1.]),
            Err(SparseError::WrongLength {
                expected: 6,
                actual: 1
            })
        ));
        assert!(matches!(
            solver.factorize(&symbolic, &pattern, &[1., f64::NAN, 1., -2., -1., -3.]),
            Err(SparseError::NonFiniteInput)
        ));
        let factors = solver
            .factorize(&symbolic, &pattern, &[1., -1., 1., -2., -1., -3.])
            .unwrap();
        assert!(matches!(
            solver.solve(&factors, &[1., 2.]),
            Err(SparseError::WrongLength {
                expected: 3,
                actual: 2
            })
        ));
    }

    #[test]
    fn empty_column_reports_a_structural_singularity() {
        let solver = FaerSparseLu;
        let pattern = CscPattern::try_new(2, vec![0, 1, 1], vec![0]).unwrap();
        let symbolic = solver.analyze(&pattern).unwrap();
        assert!(matches!(
            solver.factorize(&symbolic, &pattern, &[1.]),
            Err(SparseError::StructuralSingularity { .. })
        ));
    }

    #[test]
    fn numerically_singular_matrix_returns_an_error_without_invalidating_symbolic_analysis() {
        let solver = FaerSparseLu;
        let pattern = CscPattern::try_new(2, vec![0, 2, 4], vec![0, 1, 0, 1]).unwrap();
        let symbolic = solver.analyze(&pattern).unwrap();
        assert!(matches!(
            solver.factorize(&symbolic, &pattern, &[1., 1., 1., 1.]),
            Err(SparseError::NumericBreakdown)
        ));
        let factors = solver
            .factorize(&symbolic, &pattern, &[2., 1., 1., 2.])
            .unwrap();
        assert_solution(&solver.solve(&factors, &[4., 5.]).unwrap(), &[1., 2.]);
    }
}
