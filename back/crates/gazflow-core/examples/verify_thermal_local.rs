//! Release-mode holdout of the actual thermal table. The full ternary build is
//! measured here and in the Criterion bench rather than repeated by debug tests.

use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GridAxis, TableDerivatives};
use gazflow_core::units::{Pressure, Temperature};

type Point = [f64; 4];
type Jet = (f64, [f64; 4], [[f64; 4]; 4]);
const SCALE: [f64; 4] = [1e6, 10.0, 1.0, 1.0];

fn main() {
    let natural = std::env::args().skip(1).any(|s| s == "--natural");
    let hydrogen = Composition::pure(Component::Hydrogen);
    let sources = if natural {
        [
            Preset::GazH.composition(),
            hydrogen,
            Preset::GazB.composition(),
        ]
    } else {
        [
            Composition::pure(Component::Methane),
            hydrogen,
            Composition::pure(Component::Nitrogen),
        ]
    };
    let axis = GridAxis::new(250.0, 350.0, 31).unwrap();
    let start = std::time::Instant::now();
    let table = GasTable::build_local_thermal(axis, &sources).unwrap();
    let elapsed = start.elapsed();
    let cut = |point| jet(&table, point);
    let maximum = verify_values(&cut, &sources);
    verify_derivatives(&cut, table.local_fraction_cells().unwrap(), natural);
    println!(
        "Construction and calibration {elapsed:?}; {} bytes; {:?}; holdout relative max {maximum:.9e}",
        table.local_thermal_coefficient_bytes().unwrap(),
        table.local_validation().unwrap()
    );
}

fn jet(table: &GasTable, [p, t, x, y]: Point) -> Jet {
    let p = Pressure::from_pascals(p).unwrap();
    let t = Temperature::from_kelvin(t).unwrap();
    let fractions = [(1.0 - (x + y)).max(0.0), x, y];
    let (
        z,
        TableDerivatives {
            pressure,
            temperature,
            mixture: [x, y],
            pressure_pressure: pp,
            pressure_temperature: pt,
            temperature_temperature: tt,
            pressure_mixture: [px, py],
            temperature_mixture: tx_ty,
            mixture_mixture: [[xx, xy], [yx, yy]],
        },
    ) = table
        .compressibility_with_derivatives(p, t, &fractions)
        .unwrap();
    let pt = pt.unwrap();
    let [tx, ty] = tx_ty.unwrap();
    (
        z,
        [pressure, temperature.unwrap(), x, y],
        [
            [pp, pt, px, py],
            [pt, tt.unwrap(), tx, ty],
            [px, tx, xx, xy],
            [py, ty, yx, yy],
        ],
    )
}

fn verify_values(at: &impl Fn(Point) -> Jet, sources: &[Composition; 3]) -> f64 {
    let mut max = 0.0_f64;
    let n = 23;
    for i in 0..=n {
        for j in 0..=n - i {
            let [x, y] = [i, j].map(|w| w as f64 / n as f64);
            let fractions = [(1.0 - (x + y)).max(0.0), x, y];
            let composition = Composition::new(std::array::from_fn(|k| {
                sources
                    .iter()
                    .zip(fractions)
                    .map(|(s, w)| s.fractions()[k] * w)
                    .sum()
            }))
            .unwrap();
            for p in [1.73e5, 2.13e6, 8.931e6, 12.948e6, 17.678e6, 23.897e6] {
                for t in [250.3, 253.613, 262.589, 288.15, 311.239, 335.1, 349.83] {
                    let direct = Gerg2008
                        .evaluate(
                            Pressure::from_pascals(p).unwrap(),
                            Temperature::from_kelvin(t).unwrap(),
                            &composition,
                        )
                        .unwrap()
                        .values
                        .compressibility;
                    let actual = at([p, t, x, y]).0;
                    max = max.max((actual / direct - 1.0).abs());
                }
            }
        }
    }
    assert!(max < 1e-6, "maximum error {max}");
    max
}

fn verify_derivatives(at: &impl Fn(Point) -> Jet, cells: usize, natural: bool) {
    for point in [
        [7_827_234., 287.613, 0.23141, 0.37013],
        [22_836_233., 321.421, 0.59874, 0.08616],
    ] {
        let (_, g, hess) = at(point);
        for (i, h) in [5.0, 1e-3, 1e-5, 1e-5].into_iter().enumerate() {
            let mut hi = point;
            let mut lo = point;
            hi[i] += h;
            lo[i] -= h;
            let (za, ga, _) = at(hi);
            let (zb, gb, _) = at(lo);
            assert!((((za - zb) / (2.0 * h) - g[i]) * SCALE[i]).abs() < 2e-7);
            for j in 0..4 {
                assert!(
                    (((ga[j] - gb[j]) / (2.0 * h) - hess[j][i]) * SCALE[i] * SCALE[j]).abs() < 2e-7
                );
            }
        }
    }
    let fraction_node = |i: usize| {
        let target = i as f64 / cells as f64;
        if !natural {
            return target;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..53 {
            let x = (lo + hi) * 0.5;
            if x + x * (1.0 - x) * (1.0 - 2.0 * x) < target {
                lo = x;
            } else {
                hi = x;
            }
        }
        (lo + hi) * 0.5
    };
    let stitch = [
        1e5 + 24.9e6 * 37.0 / 120.0,
        250.0 + 100.0 * 11.0 / 30.0,
        fraction_node(13),
        fraction_node(21),
    ];
    for (i, delta) in [1e-3, 1e-8, 1e-9, 1e-9].into_iter().enumerate() {
        let mut hi = stitch;
        let mut lo = stitch;
        hi[i] += delta;
        lo[i] -= delta;
        let a = at(hi).2;
        let b = at(lo).2;
        for (j, scale_j) in SCALE.iter().enumerate() {
            for (k, scale_k) in SCALE.iter().enumerate() {
                assert!(((a[j][k] - b[j][k]) * scale_j * scale_k).abs() < 1e-6);
            }
        }
    }
    for (t, dt) in [(250.0, -0.5), (350.0, 0.5)] {
        let p = 7_827_234.0;
        let x = 0.23141;
        let y = 0.37013;
        let (z, g, h) = at([p, t, x, y]);
        let (zc, gc, hc) = at([p, t + dt, x, y]);
        assert!((zc - z - dt * g[1]).abs() < 1e-12);
        for i in [0, 2, 3] {
            assert!(((gc[i] - g[i] - dt * h[i][1]) * SCALE[i]).abs() < 1e-11);
        }
        assert_eq!(hc[1][1], 0.0);
    }
}
