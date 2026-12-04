//! Independent in-domain probes of each recipe and isotherm before making a table available.

use crate::gas::composition::Composition;
use crate::gas::table::{LocalTableValidation, checked_values, combined_composition};
use crate::units::{Pressure, Temperature};

use super::build::reference;
use super::{LocalSimplex, PRESSURE_CELLS, PRESSURE_MAX, PRESSURE_MIN, TableError};

const MAX_RELATIVE_Z_ERROR: f64 = 1e-6;

pub(super) fn check(
    table: &LocalSimplex,
    sources: &[Composition],
    temperature: Temperature,
) -> Result<LocalTableValidation, TableError> {
    let binary = sources.len() == 2;
    let mut report = LocalTableValidation {
        probes: 0,
        max_relative_compressibility_error: 0.0,
    };
    let mut check = |x: f64, y: f64, pressures: &mut dyn Iterator<Item = f64>| {
        let fractions = [(1.0 - (x + y)).max(0.0), x, y];
        let composition = combined_composition(sources, fractions)?;
        for p in pressures {
            let pressure = Pressure::from_pascals(p).map_err(|_| TableError::InvalidAxis)?;
            let direct = reference(pressure, temperature, &composition, fractions)?;
            let fields = table.values(p, fractions, [0, 1, 2, 3, 4, 5, 6, 7]);
            let state = checked_values(fields).map_err(|_| TableError::LocalInterpolatedState {
                pressure_pa: p,
                fractions,
            })?;
            let relative_error = (state.compressibility / direct.compressibility - 1.0).abs();
            if relative_error >= MAX_RELATIVE_Z_ERROR {
                return Err(TableError::LocalAccuracy {
                    pressure_pa: p,
                    fractions,
                    relative_error,
                });
            }
            report.probes += 1;
            report.max_relative_compressibility_error = report
                .max_relative_compressibility_error
                .max(relative_error);
        }
        Ok(())
    };

    // Probe each pressure cell at representative recipes, including all vertices.
    let pressure_midpoints = || {
        (0..PRESSURE_CELLS).map(|k| {
            PRESSURE_MIN + (PRESSURE_MAX - PRESSURE_MIN) * (k as f64 + 0.5) / PRESSURE_CELLS as f64
        })
    };
    if binary {
        for x in [0.0, 0.125, 0.5, 0.875, 1.0] {
            check(x, 0.0, &mut pressure_midpoints())?;
        }
    } else {
        for [x, y] in [
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [0.12, 0.0],
            [0.0, 0.67],
            [0.32, 0.68],
            [0.23, 0.45],
            [0.05, 0.05],
        ] {
            check(x, y, &mut pressure_midpoints())?;
        }
    }

    // Every intersecting Cartesian composition cell has two interior probes.
    // The seven pressures are independent of the fit grid, apart from the upper endpoint.
    const PRESSURES: [f64; 7] = [1.01e5, 1.71e6, 7.25e6, 15.573e6, 19.2e6, 24.9e6, 25e6];
    let n = table.fraction_cells();
    for i in 0..n {
        for j in 0..if binary { 1 } else { n - i } {
            for (dx, dy) in [(0.23, 0.19), (0.72, 0.11)] {
                let x = table.fraction_axis.physical((i as f64 + dx) / n as f64);
                let y = if binary {
                    0.0
                } else {
                    table.fraction_axis.physical((j as f64 + dy) / n as f64)
                };
                check(x, y, &mut PRESSURES.into_iter())?;
            }
        }
    }
    // Probe at and just inside each face, at fractions off the fit grid.
    if !binary {
        for i in 1..37 {
            let u = i as f64 / 37.0;
            for (x, y) in [(u, 0.0), (0.0, u), (u, 1.0 - u)] {
                for distance in [0.0, 1e-8, 0.13 / n as f64] {
                    let x = (1.0 - distance) * x + distance / 3.0;
                    let y = (1.0 - distance) * y + distance / 3.0;
                    check(x, y, &mut PRESSURES.into_iter())?;
                }
            }
        }
    }
    Ok(report)
}
