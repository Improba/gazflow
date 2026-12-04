use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};

#[path = "support/local_simplex.rs"]
mod local_simplex;
#[path = "support/local_simplex_data.rs"]
mod local_simplex_data;

use gazflow_core::units::Temperature;
use local_simplex::{LocalSimplex, PRESSURE_CELLS, bench_points};

fn benchmark_simplex(c: &mut Criterion) {
    // Smooth nonconstant synthetic controls: timings do not require GERG calibration.
    const FRACTION_CELLS: usize = 32;
    let mut controls = Vec::new();
    for y in 0..FRACTION_CELLS + 3 {
        for x in 0..FRACTION_CELLS + 3 {
            for p in 0..PRESSURE_CELLS + 3 {
                let (p, x, y) = (p as f64 / 120.0, x as f64 / 32.0, y as f64 / 32.0);
                controls.push(1.0 + 0.02 * p * x - 0.015 * p * y + 0.09 * p.powi(2) + 0.05 * x * y);
            }
        }
    }
    let shared = LocalSimplex::<false>::from_controls(
        1e5,
        25e6,
        PRESSURE_CELLS,
        FRACTION_CELLS,
        controls.clone(),
    );
    let packed =
        LocalSimplex::<true>::from_controls(1e5, 25e6, PRESSURE_CELLS, FRACTION_CELLS, controls);
    eprintln!(
        "synthetic coefficient memory: shared={} bytes, packed={} bytes",
        shared.bytes(),
        packed.bytes()
    );
    let points = bench_points();
    let mut group = c.benchmark_group("local_simplex_prototype");
    fn measure<const PACKED: bool>(
        table: &LocalSimplex<PACKED>,
        points: &[(gazflow_core::units::Pressure, [f64; 3]); 64],
        b: &mut criterion::Bencher<'_>,
    ) {
        let mut cursor = 0;
        b.iter(|| {
            let (pressure, fractions) = black_box(points[cursor]);
            cursor = (cursor + 1) % points.len();
            let jet = table.evaluate(pressure, fractions).unwrap();
            black_box((jet.z, jet.gradient, jet.hessian))
        });
    }
    group.bench_function("shared_controls", |b| measure(&shared, &points, b));
    group.bench_function("packed_cells", |b| measure(&packed, &points, b));
    group.finish();

    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let mut group = c.benchmark_group("local_simplex_calibrated");
    for resolution in [32, 48, 64] {
        let controls = local_simplex_data::build_controls(resolution, temperature);
        let shared = LocalSimplex::<false>::from_controls(
            local_simplex_data::PRESSURE_MIN,
            local_simplex_data::PRESSURE_MAX,
            PRESSURE_CELLS,
            resolution,
            controls,
        );
        group.bench_function(format!("shared_{resolution}"), |b| {
            measure(&shared, &points, b)
        });
    }
    group.finish();
}

criterion_group!(benches, benchmark_simplex);
criterion_main!(benches);
