//! Isolates interpolation in temperature at pressure nodes of the bicubic table.

use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};
use gazflow_core::units::{Pressure, Temperature};

const CUBICS: [usize; 5] = [11, 16, 21, 31, 51];
const CHEB: [usize; 5] = [5, 7, 9, 11, 13];

fn main() {
    let h = Composition::pure(Component::Hydrogen);
    for sources in [
        [
            Composition::pure(Component::Methane),
            h,
            Composition::pure(Component::Nitrogen),
        ],
        [Preset::GazH.composition(), h, Preset::GazB.composition()],
    ] {
        let mut errors = [[0.0_f64; 5]; 2];
        for (x, y) in [
            (0., 0.),
            (1., 0.),
            (0., 1.),
            (0.00359375, 0.01859375),
            (0., 0.36),
            (0.09, 0.11),
            (0.4, 0.0),
            (0.2, 0.4),
            (0.5, 0.5),
        ] {
            let fractions = [1.0 - x - y, x, y];
            let composition = Composition::new(std::array::from_fn(|i| {
                sources
                    .iter()
                    .zip(fractions)
                    .map(|(s, f)| s.fractions()[i] * f)
                    .sum()
            }))
            .unwrap();
            for pa in [1.73e5, 2.13e6, 7.25e6, 15.573e6, 19.2e6, 24.9e6] {
                let pressure = Pressure::from_pascals(pa).unwrap();
                let direct = |t: f64| {
                    Gerg2008
                        .evaluate(pressure, Temperature::from_kelvin(t).unwrap(), &composition)
                        .unwrap()
                        .values
                        .compressibility
                };
                let samples: Vec<_> = (0..100)
                    .map(|i| {
                        let t = 250. + (i as f64 + 0.371);
                        (t, direct(t))
                    })
                    .collect();
                for (i, n) in CUBICS.into_iter().enumerate() {
                    let spec = TableSpec {
                        pressure: GridAxis::new(pa - 400.0, pa + 400.0, 5).unwrap(),
                        temperature: TemperatureGrid::Thermal(
                            GridAxis::new(250.0, 350.0, n).unwrap(),
                        ),
                        sources: vec![composition],
                        simplex_degree: 0,
                    };
                    let table = GasTable::build(&Gerg2008, &spec).unwrap();
                    for &(t, reference) in &samples {
                        let z = table
                            .compressibility(pressure, Temperature::from_kelvin(t).unwrap(), &[1.])
                            .unwrap();
                        errors[0][i] = errors[0][i].max((z / reference - 1.0).abs());
                    }
                }
                for (i, n) in CHEB.into_iter().enumerate() {
                    let cosines: Vec<_> = (0..n)
                        .map(|k| std::f64::consts::PI * (k as f64 + 0.5) / n as f64)
                        .collect();
                    let nodes: Vec<_> = cosines
                        .iter()
                        .map(|angle| direct(300. + 50. * angle.cos()))
                        .collect();
                    let coefficients: Vec<f64> = (0..n)
                        .map(|j| {
                            let scale = if j == 0 { 1.0 } else { 2.0 } / n as f64;
                            scale
                                * cosines
                                    .iter()
                                    .zip(&nodes)
                                    .map(|(angle, v)| v * (j as f64 * angle).cos())
                                    .sum::<f64>()
                        })
                        .collect();
                    for &(t, reference) in &samples {
                        let z = coefficients
                            .iter()
                            .enumerate()
                            .map(|(j, c)| c * (j as f64 * ((t - 300.) / 50.).acos()).cos())
                            .sum::<f64>();
                        errors[1][i] = errors[1][i].max((z / reference - 1.0).abs());
                    }
                }
            }
        }
        println!(
            "cubic nodes {CUBICS:?}: {:?}; Chebyshev nodes {CHEB:?}: {:?}",
            errors[0], errors[1]
        );
    }
}
