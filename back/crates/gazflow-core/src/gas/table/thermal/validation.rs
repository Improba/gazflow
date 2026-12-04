//! Independent in-domain thermal, pressure and composition probes.

use super::{LocalTableValidation, LocalThermal, TableError};
use crate::gas::composition::Composition;
use crate::gas::eos::{Eos, Gerg2008};
use crate::gas::table::{checked_values, combined_composition};
use crate::units::{Pressure, Temperature};

const RELATIVE_Z_LIMIT: f64 = 1e-6;
const PRESSURES: [f64; 7] = [1.01e5, 1.71e6, 7.25e6, 15.573e6, 19.2e6, 24.9e6, 25e6];

pub(super) fn check(
    table: &LocalThermal,
    sources: &[Composition],
) -> Result<LocalTableValidation, TableError> {
    let binary = sources.len() == 2;
    let mut report = LocalTableValidation {
        probes: 0,
        max_relative_compressibility_error: 0.0,
    };
    let mut probe = |p: f64, t: f64, x: f64, y: f64| -> Result<(), TableError> {
        let pressure = Pressure::from_pascals(p).map_err(|_| TableError::InvalidAxis)?;
        let temperature = Temperature::from_kelvin(t).map_err(|_| TableError::InvalidAxis)?;
        let fractions = [(1.0 - (x + y)).max(0.0), x, y];
        let composition = combined_composition(sources, fractions)?;
        let expected = Gerg2008
            .evaluate(pressure, temperature, &composition)
            .map_err(|error| TableError::LocalThermalReference {
                pressure_pa: p,
                temperature_k: t,
                fractions,
                error,
            })?
            .values;
        let actual = checked_values(table.values(p, t, fractions, [0, 1, 2, 3, 4, 5, 6, 7]))
            .map_err(|_| TableError::LocalThermalInterpolatedState {
                pressure_pa: p,
                temperature_k: t,
                fractions,
            })?;
        let relative_error = (actual.compressibility / expected.compressibility - 1.0).abs();
        if relative_error >= RELATIVE_Z_LIMIT {
            return Err(TableError::LocalThermalAccuracy {
                pressure_pa: p,
                temperature_k: t,
                fractions,
                relative_error,
            });
        }
        report.probes += 1;
        report.max_relative_compressibility_error = report
            .max_relative_compressibility_error
            .max(relative_error);
        Ok(())
    };

    let axis = table.temperature;
    let thermal_temperatures = [
        axis.low,
        axis.low + 0.37 * axis.width(),
        axis.low + 0.53 * (axis.high - axis.low),
        axis.high - 0.31 * axis.width(),
        axis.high,
    ];
    // Every pressure cell at noncoincident temperatures, including the vertices.
    let flashes = if binary {
        &[(0.0, 0.0), (1.0, 0.0), (0.37, 0.0)][..]
    } else {
        &[
            (0.0, 0.0),
            (1.0, 0.0),
            (0.0, 1.0),
            (0.23, 0.39),
            (0.43, 0.57),
        ][..]
    };
    for i in 0..table.pressure.nodes - 1 {
        let p = table.pressure.at(i) + 0.41 * table.pressure.width();
        for &(x, y) in flashes {
            for t in thermal_temperatures {
                probe(p, t, x, y)?;
            }
        }
    }

    // Every thermal cell on a noncoincident physical composition lattice.
    for i in 0..axis.nodes - 1 {
        let t = axis.at(i) + 0.37 * axis.width();
        for ix in 0..=13 {
            for iy in 0..=if binary { 0 } else { 13 - ix } {
                for p in PRESSURES {
                    probe(p, t, ix as f64 / 13.0, iy as f64 / 13.0)?;
                }
            }
        }
    }

    // Every composition cell, including cells clipped by a simplex face.
    let n = table.fraction_cells();
    for i in 0..n {
        for j in 0..if binary { 1 } else { n - i } {
            for (dx, dy) in [(0.23, 0.19), (0.72, 0.11)] {
                let x = table.axis.physical((i as f64 + dx) / n as f64);
                let y = if binary {
                    0.0
                } else {
                    table.axis.physical((j as f64 + dy) / n as f64)
                };
                for t in thermal_temperatures {
                    for p in PRESSURES {
                        probe(p, t, x, y)?;
                    }
                }
            }
        }
    }
    Ok(report)
}
