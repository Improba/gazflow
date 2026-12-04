use std::hint::black_box;
use std::time::Duration;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use gazflow_core::linalg::{CscPattern, FaerSparseLu, SparseSolver};

struct SaddleSystem {
    pattern: CscPattern,
    values: Vec<f64>,
    rhs: Vec<f64>,
    expected: Vec<f64>,
}

fn rooted_tree_saddle(pipe_count: usize) -> SaddleSystem {
    let dimension = 2 * pipe_count;
    let expected: Vec<_> = (0..dimension).map(|i| (i % 7) as f64 - 3.0).collect();
    let mut rhs = vec![0.0; dimension];
    let mut entries = Vec::with_capacity(5 * pipe_count);

    // [0, B; Bᵀ, -D], with the incidence row of the root omitted. Each remaining
    // vertex has one parent pipe. With this numbering B has unit diagonal and is triangular.
    for child in 1..=pipe_count {
        let parent = (child - 1) / 2;
        let child_row = child - 1;
        let pipe_row = pipe_count + child_row;
        let resistance = 2.0 + (child % 4) as f64 * 0.25;

        entries.push((pipe_row, child_row, 1.0));
        entries.push((child_row, pipe_row, 1.0));
        entries.push((pipe_row, pipe_row, -resistance));
        rhs[child_row] += expected[pipe_row];
        rhs[pipe_row] = expected[child_row] - resistance * expected[pipe_row];
        if parent > 0 {
            let parent_row = parent - 1;
            entries.push((pipe_row, parent_row, -1.0));
            entries.push((parent_row, pipe_row, -1.0));
            rhs[parent_row] -= expected[pipe_row];
            rhs[pipe_row] -= expected[parent_row];
        }
    }

    entries.sort_unstable_by_key(|&(col, row, _)| (col, row));
    let mut offsets = vec![0; dimension + 1];
    let mut rows = Vec::with_capacity(entries.len());
    let mut values = Vec::with_capacity(entries.len());
    for (col, row, value) in entries {
        offsets[col + 1] += 1;
        rows.push(row);
        values.push(value);
    }
    for col in 0..dimension {
        offsets[col + 1] += offsets[col];
    }
    let pattern = CscPattern::try_new(dimension, offsets, rows).expect("valid saddle pattern");
    SaddleSystem {
        pattern,
        values,
        rhs,
        expected,
    }
}

fn sparse_saddle(c: &mut Criterion) {
    let mut group = c.benchmark_group("sparse_saddle");
    group
        .warm_up_time(Duration::from_secs(2))
        .measurement_time(Duration::from_secs(4))
        .sample_size(20);
    let solver = FaerSparseLu;
    for pipe_count in [5_000, 50_000] {
        let case = rooted_tree_saddle(pipe_count);
        let n = case.pattern.dimension();
        let symbolic = solver.analyze(&case.pattern).expect("symbolic analysis");
        let numeric = solver
            .factorize(&symbolic, &case.pattern, &case.values)
            .expect("full-rank saddle factorization");
        let solution = solver.solve(&numeric, &case.rhs).expect("saddle solve");
        let error = solution
            .iter()
            .zip(&case.expected)
            .map(|(actual, expected)| (actual - expected).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            error < 1e-9,
            "maximum solution error for {n} unknowns: {error}"
        );
        let stats = numeric.stats();
        let input_entries = case.pattern.nnz();
        let factor_entries = stats.stored_factor_entries - n;
        let fill = factor_entries as f64 / input_entries as f64;
        eprintln!(
            "sparse_saddle n={n}, input_entries={input_entries}, factor_entries={factor_entries}, \
             fill={fill:.6}, csc_factor_bytes={}, factor_scratch_bytes={}, max_solution_error={error:.3e}",
            stats.csc_factor_bytes, stats.factorization_scratch_bytes,
        );

        group.bench_with_input(BenchmarkId::new("analyze", n), &case, |b, case| {
            b.iter(|| solver.analyze(black_box(&case.pattern)).expect("analyze"));
        });
        group.bench_with_input(BenchmarkId::new("factorize", n), &case, |b, case| {
            b.iter(|| {
                solver
                    .factorize(black_box(&symbolic), &case.pattern, black_box(&case.values))
                    .expect("factorize with reused analysis")
            });
        });
        group.bench_with_input(BenchmarkId::new("solve", n), &case, |b, case| {
            b.iter(|| {
                solver
                    .solve(black_box(&numeric), black_box(&case.rhs))
                    .expect("solve")
            });
        });
    }
    group.finish();
}

criterion_group!(benches, sparse_saddle);
criterion_main!(benches);
