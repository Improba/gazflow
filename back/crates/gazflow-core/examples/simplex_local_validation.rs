//! Reproducible scientific characterization of the prototype and public local table.

use std::{hint::black_box, time::Instant};

use gazflow_core::gas::table::GasTable;
use gazflow_core::units::{Pressure, Temperature};

#[path = "../benches/support/local_simplex.rs"]
mod local_simplex;
#[path = "../benches/support/local_simplex_data.rs"]
mod local_simplex_data;

use local_simplex::{Jet, LocalSimplex, PRESSURE_CELLS, bench_points};
use local_simplex_data::{PRESSURE_MAX, PRESSURE_MIN, build_controls, reference};

const SCALE: [f64; 3] = [1e6, 1.0, 1.0];

fn public_jet(table: &GasTable, temperature: Temperature, [p, x, y]: [f64; 3]) -> Jet {
    let (z, d) = table
        .compressibility_with_derivatives(
            Pressure::from_pascals(p).unwrap(),
            temperature,
            &fractions(x, y),
        )
        .unwrap();
    let [px, py] = d.pressure_mixture;
    let [[xx, xy], [yx, yy]] = d.mixture_mixture;
    Jet {
        z,
        gradient: [d.pressure, d.mixture[0], d.mixture[1]],
        hessian: [[d.pressure_pressure, px, py], [px, xx, xy], [py, yx, yy]],
    }
}

fn fractions(x: f64, y: f64) -> [f64; 3] {
    [(1.0 - (x + y)).max(0.0), x, y]
}

fn perturb(mut point: [f64; 3], axis: usize, delta: f64) -> [f64; 3] {
    point[axis] += delta;
    point
}

fn characterize(evaluate: &impl Fn([f64; 3]) -> Jet, temperature: Temperature, n: usize) -> f64 {
    // Impose a noncoincident composition grid and off-node pressure states.
    let mut worst = [(0.0_f64, [0.0; 3]); 4];
    let mut samples = 0;
    for i in 0..=37 {
        for j in 0..=37 - i {
            let x = i as f64 / 37.0;
            let y = j as f64 / 37.0;
            let boundary = i == 0 || j == 0 || i + j == 37;
            let vertex = i == 37 || j == 37 || (i == 0 && j == 0);
            let block = if vertex {
                2
            } else if boundary {
                1
            } else {
                0
            };
            for p in [1.01e5, 1.71e6, 7.25e6, 15.573e6, 19.2e6, 24.9e6, 25e6] {
                let state = [p, x, y];
                let expected = reference(
                    Pressure::from_pascals(p).unwrap(),
                    temperature,
                    fractions(x, y),
                )
                .0;
                let rel = (evaluate(state).z / expected - 1.0).abs();
                if rel > worst[block].0 {
                    worst[block] = (rel, state);
                }
                samples += 1;
                if !boundary {
                    continue;
                }
                // Sample just inside each face, at two distances below the cell size.
                for distance in [1e-8, 0.13 / n as f64] {
                    let x = (1.0 - distance) * x + distance / 3.0;
                    let y = (1.0 - distance) * y + distance / 3.0;
                    let state = [p, x, y];
                    let expected = reference(
                        Pressure::from_pascals(p).unwrap(),
                        temperature,
                        fractions(x, y),
                    )
                    .0;
                    let rel = (evaluate(state).z / expected - 1.0).abs();
                    if rel > worst[3].0 {
                        worst[3] = (rel, state);
                    }
                    samples += 1;
                }
            }
        }
    }
    for (name, (error, [p, x, y])) in ["interior", "faces", "vertices", "near faces"]
        .into_iter()
        .zip(worst)
    {
        println!("  {name:>10}: max rel ΔZ={error:.6e} at p={p:.0} Pa x={x:.8} y={y:.8}");
    }
    let mut worst_cell = (0.0_f64, [0.0; 3]);
    for i in 0..n {
        for j in 0..n - i {
            for (shift_x, shift_y) in [(0.23, 0.19), (0.72, 0.11)] {
                let x = (i as f64 + shift_x) / n as f64;
                let y = (j as f64 + shift_y) / n as f64;
                for p in [1.71e6, 7.25e6, 15.573e6, 19.2e6, 24.9e6] {
                    let state = [p, x, y];
                    let expected = reference(
                        Pressure::from_pascals(p).unwrap(),
                        temperature,
                        fractions(x, y),
                    )
                    .0;
                    let rel = (evaluate(state).z / expected - 1.0).abs();
                    if rel > worst_cell.0 {
                        worst_cell = (rel, state);
                    }
                    samples += 1;
                }
            }
        }
    }
    let (error, [p, x, y]) = worst_cell;
    println!("  two probes/cell: max rel ΔZ={error:.6e} at p={p:.0} Pa x={x:.8} y={y:.8}");
    let maximum = worst
        .iter()
        .map(|(value, _)| *value)
        .fold(worst_cell.0, f64::max);
    println!(
        "  {samples} independent comparisons; max < 1e-6: {}",
        maximum < 1e-6
    );
    maximum
}

fn check_derivatives(evaluate: &impl Fn([f64; 3]) -> Jet, temperature: Temperature) {
    let mut jet_fd_error = 0.0_f64;
    let mut oracle_mixed_error = [0.0_f64; 3];
    for point in [
        [7_827_234.0, 0.23141, 0.37013],
        [22_836_233.0, 0.59874, 0.08616],
    ] {
        let jet = evaluate(point);
        for (axis, h) in [5.0, 1e-5, 1e-5].into_iter().enumerate() {
            let hi = evaluate(perturb(point, axis, h));
            let lo = evaluate(perturb(point, axis, -h));
            let fd = (hi.z - lo.z) / (2.0 * h);
            jet_fd_error = jet_fd_error.max(((fd - jet.gradient[axis]) * SCALE[axis]).abs());
            for (j, scale) in SCALE.iter().enumerate() {
                let fd = (hi.gradient[j] - lo.gradient[j]) / (2.0 * h);
                jet_fd_error =
                    jet_fd_error.max(((fd - jet.hessian[j][axis]) * scale * SCALE[axis]).abs());
            }
        }
        let direct = |[p, x, y]: [f64; 3]| {
            reference(
                Pressure::from_pascals(p).unwrap(),
                temperature,
                fractions(x, y),
            )
        };
        let h = 2e-4;
        for axis in 1..=2 {
            let mixed = (direct(perturb(point, axis, h)).1 - direct(perturb(point, axis, -h)).1)
                / (2.0 * h);
            oracle_mixed_error[axis - 1] =
                oracle_mixed_error[axis - 1].max(((mixed - jet.hessian[0][axis]) * SCALE[0]).abs());
        }
        let xy = (direct(perturb(perturb(point, 1, h), 2, h)).0
            - direct(perturb(perturb(point, 1, h), 2, -h)).0
            - direct(perturb(perturb(point, 1, -h), 2, h)).0
            + direct(perturb(perturb(point, 1, -h), 2, -h)).0)
            / (4.0 * h * h);
        oracle_mixed_error[2] = oracle_mixed_error[2].max((xy - jet.hessian[1][2]).abs());
    }
    println!(
        "  derivatives vs centered differences of the interpolant: max scaled error {jet_fd_error:.3e}"
    );
    assert!(jet_fd_error < 2e-7);
    println!(
        "  mixed derivatives vs GERG differences (scaled px, py, xy): {:.3e}, {:.3e}, {:.3e}",
        oracle_mixed_error[0], oracle_mixed_error[1], oracle_mixed_error[2]
    );
}

fn check_boundary_derivatives(evaluate: &impl Fn([f64; 3]) -> Jet) {
    let mut max_error = 0.0_f64;
    let h = 2e-5;
    for (x, y, directions) in [
        (0.0, 0.0, [[1.0, 0.0], [0.0, 1.0]]),
        (1.0, 0.0, [[-1.0, 0.0], [-1.0, 1.0]]),
        (0.0, 1.0, [[0.0, -1.0], [1.0, -1.0]]),
        (0.0, 0.53, [[1.0, 0.0], [0.0, 1.0]]),
        (0.68, 0.0, [[1.0, 0.0], [0.0, 1.0]]),
        (0.43, 0.57, [[-1.0, 0.0], [0.0, -1.0]]),
    ] {
        for p in [7_827_234.0, 22_836_233.0] {
            let at = evaluate([p, x, y]);
            for [dx, dy] in directions {
                // Both probes are in the physical triangle, also at the vertices.
                let a = evaluate([p, x + h * dx, y + h * dy]);
                let b = evaluate([p, x + 2.0 * h * dx, y + 2.0 * h * dy]);
                let one_sided = |f0, f1, f2| (-3.0 * f0 + 4.0 * f1 - f2) / (2.0 * h);
                let actual = at.gradient[1] * dx + at.gradient[2] * dy;
                max_error = max_error.max((actual - one_sided(at.z, a.z, b.z)).abs());
                for (i, &scale) in SCALE.iter().enumerate() {
                    let actual = at.hessian[i][1] * dx + at.hessian[i][2] * dy;
                    let numeric = one_sided(at.gradient[i], a.gradient[i], b.gradient[i]);
                    max_error = max_error.max(((actual - numeric) * scale).abs());
                }
            }
        }
    }
    println!("  derivatives at faces/vertices vs feasible one-sided differences: {max_error:.3e}");
    assert!(max_error < 2e-7);
}

fn check_stitches(evaluate: &impl Fn([f64; 3]) -> Jet, n: usize) {
    let dp = (PRESSURE_MAX - PRESSURE_MIN) / PRESSURE_CELLS as f64;
    let point = [
        PRESSURE_MIN + 37.0 * dp,
        (n / 4) as f64 / n as f64,
        (n / 6) as f64 / n as f64,
    ];
    let mut jump = 0.0_f64;
    for (axis, h) in [1e-3, 1e-9, 1e-9].into_iter().enumerate() {
        let hi = evaluate(perturb(point, axis, h));
        let lo = evaluate(perturb(point, axis, -h));
        for (i, &scale_i) in SCALE.iter().enumerate() {
            for (j, &scale_j) in SCALE.iter().enumerate() {
                jump = jump.max(((hi.hessian[i][j] - lo.hessian[i][j]) * scale_i * scale_j).abs());
            }
        }
    }
    println!("  max scaled Hessian difference across p/x/y cell boundaries: {jump:.3e}");
    assert!(jump < 1e-6);
    for (p, delta) in [(PRESSURE_MIN, -2e4), (PRESSURE_MAX, 2e4)] {
        let edge = evaluate([p, point[1], point[2]]);
        let extension = evaluate([p + delta, point[1], point[2]]);
        assert!((extension.z - edge.z - delta * edge.gradient[0]).abs() < 1e-12);
        assert!((extension.gradient[0] - edge.gradient[0]).abs() < 1e-16);
        assert_eq!(extension.hessian[0][0], 0.0);
        for axis in 1..=2 {
            assert!(
                (extension.gradient[axis] - edge.gradient[axis] - delta * edge.hessian[0][axis])
                    .abs()
                    < 1e-11
            );
        }
    }
    println!("  pressure extension tangents and mixed derivatives verified at both bounds");
}

fn timing(table: &LocalSimplex<false>) -> f64 {
    let points = bench_points();
    let mut samples = [0.0; 7];
    for time in &mut samples {
        let start = Instant::now();
        for i in 0..256_000 {
            let (p, x) = black_box(points[i % points.len()]);
            let jet = table.evaluate(p, x).unwrap();
            black_box((jet.z, jet.gradient, jet.hessian));
        }
        *time = start.elapsed().as_secs_f64() * 1e9 / 256_000.0;
    }
    samples.sort_by(f64::total_cmp);
    samples[3]
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|argument| argument == "--api").is_some() {
        let temperatures = args.map(|arg| arg.parse::<f64>().unwrap());
        for kelvin in temperatures {
            let temperature = Temperature::from_kelvin(kelvin).unwrap();
            let start = Instant::now();
            let table = GasTable::build_local_ternary_isothermal(temperature).unwrap();
            let n = table.local_fraction_cells().unwrap();
            println!(
                "public table {n}² at {kelvin:.3} K: construction {:.3}s",
                start.elapsed().as_secs_f64(),
            );
            let evaluate = |point| public_jet(&table, temperature, point);
            assert!(characterize(&evaluate, temperature, n) < 1e-6);
            check_derivatives(&evaluate, temperature);
            check_boundary_derivatives(&evaluate);
            check_stitches(&evaluate, n);
        }
        return;
    }
    let temperature =
        Temperature::from_kelvin(args.next().map_or(288.15_f64, |s| s.parse().unwrap())).unwrap();
    let degrees: Vec<_> = args.map(|s| s.parse::<usize>().unwrap()).collect();
    let resolutions = if degrees.is_empty() {
        vec![16, 32, 48, 64]
    } else {
        degrees
    };
    for n in resolutions {
        let start = Instant::now();
        let data = build_controls(n, temperature);
        let table = LocalSimplex::<false>::from_controls(
            PRESSURE_MIN,
            PRESSURE_MAX,
            PRESSURE_CELLS,
            n,
            data,
        );
        println!(
            "{n}² at {:.2} K: {} physical EOS calls, construction {:.3}s, {} bytes, {} ns/query",
            temperature.kelvin(),
            (n + 1) * (n + 2) / 2 * (PRESSURE_CELLS + 1),
            start.elapsed().as_secs_f64(),
            table.bytes(),
            timing(&table).round(),
        );
        let evaluate = |[p, x, y]: [f64; 3]| {
            table
                .evaluate(Pressure::from_pascals(p).unwrap(), fractions(x, y))
                .unwrap()
        };
        characterize(&evaluate, temperature, n);
        check_derivatives(&evaluate, temperature);
        check_boundary_derivatives(&evaluate);
        check_stitches(&evaluate, n);
    }
}
