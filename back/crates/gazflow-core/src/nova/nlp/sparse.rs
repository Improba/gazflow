//! Element-local exact differentiation and predetermined sparse scatter coordinates.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use crate::real::{Dual, Dual2, Real};

use super::ipopt::{Definition, Evaluate};

const TILE: usize = 4;
const WIDTH: usize = 2 * TILE;

/// A contribution to one objective or one constraint row. Several elements can
/// contribute to the same conservation row without coupling their Hessian blocks.
#[derive(Clone, Copy)]
pub(crate) enum Output {
    Objective,
    Constraint(usize),
}

pub(crate) struct Block<K> {
    pub kernel: K,
    /// Unique columns in the order expected by the local kernel.
    pub columns: Vec<usize>,
    pub rows: Vec<Output>,
}

/// Only the selected equations are evaluated on seeded local variables; neither a
/// full-network dense dual vector nor a global dense Hessian is formed.
pub(crate) trait Kernel<K> {
    fn evaluate<R: Real>(&self, kernel: &K, x: &[R], values: &mut [R]) -> Result<(), String>;
}

pub(crate) struct Sparse<K> {
    kernels: Vec<Prepared<K>>,
}

struct Prepared<K> {
    block: Block<K>,
    jacobian: Vec<Option<usize>>,
    hessian: Vec<usize>,
}

impl<K> Sparse<K> {
    pub fn prepare(
        blocks: Vec<Block<K>>,
        variable_bounds: Vec<[f64; 2]>,
        constraint_bounds: Vec<[f64; 2]>,
    ) -> Result<(Self, Definition), String> {
        let n = variable_bounds.len();
        let m = constraint_bounds.len();
        let mut jac = BTreeSet::new();
        let mut hess = BTreeSet::new();
        for block in &blocks {
            if block.columns.iter().any(|&col| col >= n)
                || block.columns.iter().collect::<BTreeSet<_>>().len() != block.columns.len()
            {
                return Err("invalid or duplicate local derivative column".into());
            }
            for output in &block.rows {
                if let Output::Constraint(row) = *output {
                    if row >= m {
                        return Err("invalid local derivative row".into());
                    }
                    jac.extend(block.columns.iter().map(|&col| (row, col)));
                }
            }
            for (p, &i) in block.columns.iter().enumerate() {
                for &j in &block.columns[..=p] {
                    hess.insert((i.max(j), i.min(j)));
                }
            }
        }
        let jacobian: Vec<_> = jac.into_iter().collect();
        let hessian: Vec<_> = hess.into_iter().collect();
        let jac_slots: BTreeMap<_, _> = jacobian
            .iter()
            .enumerate()
            .map(|(i, &key)| (key, i))
            .collect();
        let hess_slots: BTreeMap<_, _> = hessian
            .iter()
            .enumerate()
            .map(|(i, &key)| (key, i))
            .collect();
        let kernels = blocks
            .into_iter()
            .map(|block| {
                let jacobian = block
                    .rows
                    .iter()
                    .flat_map(|out| {
                        block.columns.iter().map(|&col| match *out {
                            Output::Objective => None,
                            Output::Constraint(row) => Some(jac_slots[&(row, col)]),
                        })
                    })
                    .collect();
                let hessian = block
                    .columns
                    .iter()
                    .enumerate()
                    .flat_map(|(p, &i)| {
                        let hess_slots = &hess_slots;
                        block.columns[..=p]
                            .iter()
                            .map(move |&j| hess_slots[&(i.max(j), i.min(j))])
                    })
                    .collect();
                Prepared {
                    block,
                    jacobian,
                    hessian,
                }
            })
            .collect();
        Ok((
            Self { kernels },
            Definition {
                variable_bounds,
                constraint_bounds,
                jacobian,
                hessian,
            },
        ))
    }

    pub fn evaluator<'a, E: Kernel<K>>(&'a self, equations: &'a E) -> impl Evaluate + 'a {
        SparseEvaluator {
            tape: self,
            equations,
        }
    }
}

struct SparseEvaluator<'a, K, E> {
    tape: &'a Sparse<K>,
    equations: &'a E,
}

impl<K, E: Kernel<K>> SparseEvaluator<'_, K, E> {
    fn values(&self, x: &[f64], mut save: impl FnMut(Output, f64)) -> Result<(), String> {
        for Prepared { block, .. } in &self.tape.kernels {
            let local: Vec<_> = block.columns.iter().map(|&col| x[col]).collect();
            let mut rows = vec![0.0; block.rows.len()];
            self.equations.evaluate(&block.kernel, &local, &mut rows)?;
            for (&output, value) in block.rows.iter().zip(rows) {
                if !value.is_finite() {
                    return Err("nonfinite NLP constraint or objective".into());
                }
                save(output, value);
            }
        }
        Ok(())
    }

    fn first(&self, x: &[f64], objective: bool, result: &mut [f64]) -> Result<(), String> {
        result.fill(0.0);
        for Prepared {
            block, jacobian, ..
        } in &self.tape.kernels
        {
            if !block
                .rows
                .iter()
                .any(|output| matches!(output, Output::Objective) == objective)
            {
                continue;
            }
            let width = block.columns.len();
            for tile in tiles(width, WIDTH) {
                let local: Vec<_> = block
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(i, &col)| {
                        if tile.contains(&i) {
                            Dual::<WIDTH>::variable(x[col], i - tile.start)
                        } else {
                            Dual::<WIDTH>::from_f64(x[col])
                        }
                    })
                    .collect();
                let mut rows = vec![Dual::<WIDTH>::from_f64(0.0); block.rows.len()];
                self.equations.evaluate(&block.kernel, &local, &mut rows)?;
                for (i, (&output, row)) in block.rows.iter().zip(rows).enumerate() {
                    if matches!(output, Output::Objective) != objective {
                        continue;
                    }
                    for col in tile.clone() {
                        let slot = if objective {
                            block.columns[col]
                        } else {
                            jacobian[i * width + col].unwrap()
                        };
                        let value = row.gradient()[col - tile.start];
                        if !value.is_finite() {
                            return Err("nonfinite NLP first derivative".into());
                        }
                        result[slot] += value;
                    }
                }
            }
        }
        Ok(())
    }
}

fn tiles(n: usize, width: usize) -> impl Iterator<Item = Range<usize>> {
    (0..n)
        .step_by(width)
        .map(move |start| start..(start + width).min(n))
}

impl<K, E: Kernel<K>> Evaluate for SparseEvaluator<'_, K, E> {
    fn objective(&self, x: &[f64]) -> Result<f64, String> {
        let mut f = 0.0;
        self.values(x, |output, value| {
            if let Output::Objective = output {
                f += value
            }
        })?;
        Ok(f)
    }

    fn gradient(&self, x: &[f64], result: &mut [f64]) -> Result<(), String> {
        self.first(x, true, result)
    }

    fn constraints(&self, x: &[f64], result: &mut [f64]) -> Result<(), String> {
        result.fill(0.0);
        self.values(x, |output, value| {
            if let Output::Constraint(row) = output {
                result[row] += value
            }
        })
    }

    fn jacobian(&self, x: &[f64], result: &mut [f64]) -> Result<(), String> {
        self.first(x, false, result)
    }

    fn hessian(
        &self,
        x: &[f64],
        objective_factor: f64,
        lambda: &[f64],
        result: &mut [f64],
    ) -> Result<(), String> {
        result.fill(0.0);
        for Prepared { block, hessian, .. } in &self.tape.kernels {
            let width = block.columns.len();
            for high in tiles(width, TILE) {
                for low in tiles(high.end, TILE) {
                    let diagonal = high.start == low.start;
                    let local: Vec<_> = block
                        .columns
                        .iter()
                        .enumerate()
                        .map(|(i, &col)| {
                            if high.contains(&i) {
                                Dual2::<WIDTH>::variable(x[col], i - high.start)
                            } else if low.contains(&i) {
                                Dual2::<WIDTH>::variable(x[col], TILE + i - low.start)
                            } else {
                                Dual2::<WIDTH>::from_f64(x[col])
                            }
                        })
                        .collect();
                    let mut rows = vec![Dual2::<WIDTH>::from_f64(0.0); block.rows.len()];
                    self.equations.evaluate(&block.kernel, &local, &mut rows)?;
                    let sum = rows.into_iter().zip(&block.rows).fold(
                        Dual2::<WIDTH>::from_f64(0.0),
                        |sum, (value, output)| {
                            let weight = match *output {
                                Output::Objective => objective_factor,
                                Output::Constraint(i) => lambda[i],
                            };
                            sum + value * Dual2::from_f64(weight)
                        },
                    );
                    for i in high.clone() {
                        for j in low.clone().take_while(|&j| j <= i) {
                            let lane = j - low.start + if diagonal { 0 } else { TILE };
                            let value = sum.hessian()[i - high.start][lane];
                            if !value.is_finite() {
                                return Err("nonfinite NLP Hessian entry".into());
                            }
                            result[hessian[i * (i + 1) / 2 + j]] += value;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nova::nlp::ipopt;

    struct Polynomial;

    impl Kernel<bool> for Polynomial {
        fn evaluate<R: Real>(
            &self,
            objective: &bool,
            x: &[R],
            rows: &mut [R],
        ) -> Result<(), String> {
            rows[0] = if *objective {
                (x[0] - R::from_f64(3.0)).powi(2) + (x[5] - R::from_f64(2.0)).powi(2)
            } else {
                x[0] * x[5] + x[5].powi(2)
            };
            Ok(())
        }
    }

    #[test]
    fn exact_hessian_crosses_tiles_and_ipopt_magnifies_the_correct_lagrangian_rows() {
        let block = |kernel, row| Block {
            kernel,
            columns: (0..6).collect(),
            rows: vec![row],
        };
        let (tape, definition) = Sparse::prepare(
            vec![
                block(true, Output::Objective),
                block(false, Output::Constraint(0)),
            ],
            vec![
                [0.0, 10.0],
                [1.0, 1.0],
                [1.0, 1.0],
                [1.0, 1.0],
                [1.0, 1.0],
                [0.0, 10.0],
            ],
            vec![[10.0, 10.0]],
        )
        .unwrap();
        let evaluator = tape.evaluator(&Polynomial);
        let mut start = [2.0, 1.0, 1.0, 1.0, 1.0, 2.0];
        let mut hessian = vec![0.0; definition.hessian.len()];
        evaluator
            .hessian(&start, 7.0, &[5.0], &mut hessian)
            .unwrap();
        let expected = [((0, 0), 14.0), ((5, 0), 5.0), ((5, 5), 24.0)];
        for (&key, value) in definition.hessian.iter().zip(hessian) {
            assert_eq!(
                value,
                expected.iter().find(|r| r.0 == key).map_or(0.0, |r| r.1)
            );
        }
        let outcome = ipopt::solve(&definition, &evaluator, &mut start, 100, 1e-10).unwrap();
        assert_eq!(outcome.status, 0, "{:?}", outcome.last_callback_error);
        assert!(outcome.objective < 1e-16);
        assert!((start[0] - 3.0).abs() < 1e-8);
        assert!((start[5] - 2.0).abs() < 1e-8);
    }
}
