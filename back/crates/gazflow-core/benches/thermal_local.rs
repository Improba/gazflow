use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};

#[path = "../src/gas/table/thermal/kernel.rs"]
mod kernel;
use kernel::{Stencil, cubic};

const NP: usize = 123;
const NT: usize = 33;

fn check<const Y: usize>(c: &mut Criterion, name: &str) {
    // Match the footprint and pressure stride of the fitted coefficient array.
    let nx = if Y == 1 { 99 } else { 67 };
    let rows = if Y == 1 { 1 } else { nx };
    let coefficients: Vec<_> = (0..rows * nx * NT * NP)
        .map(|i| 0.8 + (i % 997) as f64 / 9870.0)
        .collect();
    let points = std::array::from_fn::<_, 64, _>(|i| {
        let r = ((29 * i) % 64) as f64 / 64.0;
        let hydrogen = 0.05 + 0.35 * r;
        let nitrogen = 0.12 - 0.10 * r;
        let (x, y) = if Y == 1 {
            (hydrogen + nitrogen, 0.0)
        } else {
            (hydrogen, nitrogen)
        };
        [2e5 + 24e6 * r, 340.0 - 80.0 * r, x, y]
    });
    let axes = |[p, t, x, y]: [f64; 4]| {
        let p = (p - 1e5) * 120.0 / 24.9e6;
        let t = (t - 250.0) * 30.0 / 100.0;
        let scaled = (nx - 3) as f64;
        let x = if Y == 1 {
            x + x * (1.0 - x) * (1.0 - 2.0 * x)
        } else {
            x
        };
        let x = scaled * x;
        let y = scaled * y;
        let [pi, ti, xi, yi] = [p, t, x, y].map(|u| u as usize);
        Stencil::<Y> {
            coefficients: &coefficients,
            row: std::array::from_fn(|b| (((yi + b) * nx + xi) * NT + ti) * NP + pi),
            x_stride: NT * NP,
            t_stride: NP,
            p: cubic(p - pi as f64, 0.0),
            t: cubic(t - ti as f64, 0.0),
            x: cubic(x - xi as f64, 0.0),
            y: if Y == 1 {
                std::array::from_fn(|_| [1.0, 0.0, 0.0])
            } else {
                let wy = cubic(y - yi as f64, 0.0);
                std::array::from_fn(|i| wy[i])
            },
        }
    };
    for point in points {
        let s = axes(point);
        let differentiated = kernel::evaluate(&s);
        assert!((kernel::value(&s) - differentiated[0]).abs() < 2e-15);
        for (a, b) in kernel::scalar(&s).into_iter().zip(differentiated) {
            assert!((a - b).abs() < 2e-15, "{a} ≠ {b}");
        }
    }
    let mut group = c.benchmark_group(name);
    let mut i = 0;
    for (name, f) in [
        ("scalar", kernel::scalar::<Y> as fn(&Stencil<'_, Y>) -> _),
        (
            "dispatched",
            kernel::evaluate::<Y> as fn(&Stencil<'_, Y>) -> _,
        ),
    ] {
        group.bench_function(name, |b| {
            b.iter(|| {
                let point = black_box(points[i % 64]);
                i += 1;
                black_box(f(&axes(point)))
            })
        });
    }
    let stencils = points.map(axes);
    group.bench_function("preindexed", |b| {
        b.iter(|| {
            let at = black_box(&stencils[i % 64]);
            i += 1;
            black_box(kernel::evaluate(at))
        })
    });
    group.finish();
}

fn benches(c: &mut Criterion) {
    check::<1>(c, "thermal_binary_tensor");
    check::<4>(c, "thermal_ternary_tensor");
}
criterion_group!(group, benches);
criterion_main!(group);
