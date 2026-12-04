//! Independent cold-path and accuracy comparisons for local GERG source recipes.

use std::time::Instant;

use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GasTableCache, TemperatureGrid};
use gazflow_core::units::{Pressure, Temperature};

fn main() {
    let mut temperatures: Vec<f64> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().unwrap())
        .collect();
    if temperatures.is_empty() {
        temperatures = vec![250.0, 288.15, 350.0];
    }
    let h = Preset::GazH.composition();
    let b = Preset::GazB.composition();
    let hydrogen = Composition::pure(Component::Hydrogen);
    let carbon_dioxide = Composition::pure(Component::CarbonDioxide);
    let mut cache = GasTableCache::new(Gerg2008);
    for kelvin in temperatures {
        let temperature = Temperature::from_kelvin(kelvin).unwrap();
        for (name, sources) in [
            ("Gaz H/H₂", [h, hydrogen].as_slice()),
            ("Gaz H/H₂/Gaz B", [h, hydrogen, b].as_slice()),
            ("CO₂/H₂", [carbon_dioxide, hydrogen].as_slice()),
        ] {
            let start = Instant::now();
            let table =
                cache.for_gerg_study(sources, TemperatureGrid::Isothermal(temperature), None);
            match table {
                Ok(Some(table)) => {
                    let elapsed = start.elapsed();
                    let (z_error, rho_error) = independent_grid(&table, temperature, sources);
                    check_derivatives(&table, temperature, sources.len());
                    println!(
                        "{name}, {kelvin} K: {elapsed:?}, {:?}, independent max relative Z error {z_error:.3e}, density {rho_error:.3e}",
                        table.local_validation().unwrap()
                    );
                    assert!(z_error < 1e-6);
                }
                Err(error) => println!(
                    "{name}, {kelvin} K: rejected after {:?}: {error}",
                    start.elapsed()
                ),
                Ok(None) => unreachable!("all examples have two or three isothermal sources"),
            }
        }
    }
}

fn independent_grid(
    table: &GasTable,
    temperature: Temperature,
    sources: &[Composition],
) -> (f64, f64) {
    let mut max_z = 0.0_f64;
    let mut max_rho = 0.0_f64;
    const N: usize = 41;
    for i in 0..=N {
        for j in 0..=if sources.len() == 2 { 0 } else { N - i } {
            let x = i as f64 / N as f64;
            let y = j as f64 / N as f64;
            let fractions = [(1.0 - (x + y)).max(0.0), x, y];
            let composition = Composition::new(std::array::from_fn(|k| {
                sources
                    .iter()
                    .zip(fractions)
                    .map(|(s, a)| s.fractions()[k] * a)
                    .sum()
            }))
            .unwrap();
            for p in [1.73e5, 4.322e6, 8.931e6, 12.948e6, 17.678e6, 23.897e6] {
                let pressure = Pressure::from_pascals(p).unwrap();
                let direct = Gerg2008
                    .evaluate(pressure, temperature, &composition)
                    .unwrap()
                    .values;
                let state = table
                    .evaluate(pressure, temperature, &fractions[..sources.len()])
                    .unwrap();
                max_z =
                    max_z.max((state.values.compressibility / direct.compressibility - 1.0).abs());
                max_rho =
                    max_rho.max((state.values.density_kg_m3 / direct.density_kg_m3 - 1.0).abs());
            }
        }
    }
    (max_z, max_rho)
}

fn check_derivatives(table: &GasTable, temperature: Temperature, source_count: usize) {
    let jet = |[p, x, y]: [f64; 3]| {
        table
            .compressibility_with_derivatives(
                Pressure::from_pascals(p).unwrap(),
                temperature,
                &[1.0 - x - y, x, y][..source_count],
            )
            .unwrap()
    };
    let point = [
        7_853_421.0,
        0.21439,
        if source_count == 2 { 0.0 } else { 0.34123 },
    ];
    let (_, d) = jet(point);
    let gradient =
        |d: gazflow_core::gas::table::TableDerivatives| [d.pressure, d.mixture[0], d.mixture[1]];
    let [px, py] = d.pressure_mixture;
    let [[xx, xy], [yx, yy]] = d.mixture_mixture;
    let hessian = [[d.pressure_pressure, px, py], [px, xx, xy], [py, yx, yy]];
    let scale = [1e6, 1.0, 1.0];
    for axis in 0..source_count {
        let h = [5.0, 1e-5, 1e-5][axis];
        let mut hi = point;
        let mut lo = point;
        hi[axis] += h;
        lo[axis] -= h;
        let (hi_z, hi_d) = jet(hi);
        let (lo_z, lo_d) = jet(lo);
        let slope = (hi_z - lo_z) / (2.0 * h);
        assert!(((slope - gradient(d)[axis]) * scale[axis]).abs() < 1e-7);
        for i in 0..source_count {
            let curvature = (gradient(hi_d)[i] - gradient(lo_d)[i]) / (2.0 * h);
            assert!(((curvature - hessian[i][axis]) * scale[i] * scale[axis]).abs() < 1e-7);
        }
    }
}
