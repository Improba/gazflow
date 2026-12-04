//! GERG sampling on the physical triangle and fitting after Cartesian continuation.

use crate::gas::composition::Composition;
use crate::gas::eos::{Eos, Gerg2008};
use crate::units::{Pressure, Temperature};

use super::{
    FIELDS, FRACTION_CELLS, FRACTION_CONTROLS, Fields, PRESSURE_CELLS, PRESSURE_CONTROLS,
    PRESSURE_MAX, PRESSURE_MIN, TableError,
};
use crate::gas::table::spline_controls;

const GHOST_ORDER: usize = 4;

pub(super) fn controls(
    sources: &[Composition],
    temperature: Temperature,
) -> Result<[Vec<f64>; FIELDS], TableError> {
    let n = FRACTION_CELLS;
    let nxy = n + 1;
    let np = PRESSURE_CELLS + 1;
    let mut samples = vec![[0.0; FIELDS]; nxy * nxy * np];
    for j in 0..nxy {
        for i in 0..=n - j {
            let fractions = [n - i - j, i, j].map(|count| count as f64 / n as f64);
            let composition = super::super::combined_composition(sources, fractions)?;
            let start = (j * nxy + i) * np;
            for (k, field) in samples[start..start + np].iter_mut().enumerate() {
                let pressure =
                    PRESSURE_MIN + (PRESSURE_MAX - PRESSURE_MIN) * k as f64 / PRESSURE_CELLS as f64;
                let pressure =
                    Pressure::from_pascals(pressure).map_err(|_| TableError::InvalidAxis)?;
                let v = Gerg2008
                    .evaluate(pressure, temperature, &composition)?
                    .values;
                *field = [
                    v.compressibility,
                    v.density_kg_m3,
                    v.cp_j_kg_k,
                    v.cv_j_kg_k,
                    v.joule_thomson_k_pa,
                    v.speed_of_sound_m_s,
                    v.isentrope_exponent,
                    v.enthalpy_j_kg,
                ];
            }
        }
    }
    for j in 0..nxy {
        for i in (n - j + 1)..nxy {
            let (origin, step, distance) = extension_ray(n, i, j);
            let starts = std::array::from_fn::<_, { GHOST_ORDER + 1 }, _>(|q| {
                let x = origin.0 - q * step.0;
                let y = origin.1 - q * step.1;
                debug_assert!(x + y <= n);
                (y * nxy + x) * np
            });
            for k in 0..np {
                let physical = starts.map(|offset| samples[offset + k]);
                samples[(j * nxy + i) * np + k] = continue_quartic(physical, distance);
            }
        }
    }

    let mut along_p = Vec::with_capacity(nxy * nxy * PRESSURE_CONTROLS);
    for line in samples.chunks_exact(np) {
        along_p.extend(spline_controls(line));
    }
    drop(samples);

    let mut along_px = vec![[0.0; FIELDS]; nxy * FRACTION_CONTROLS * PRESSURE_CONTROLS];
    let mut line = vec![[0.0; FIELDS]; nxy];
    for y in 0..nxy {
        for p in 0..PRESSURE_CONTROLS {
            for (x, value) in line.iter_mut().enumerate() {
                *value = along_p[(y * nxy + x) * PRESSURE_CONTROLS + p];
            }
            for (x, value) in spline_controls(&line).into_iter().enumerate() {
                along_px[(y * FRACTION_CONTROLS + x) * PRESSURE_CONTROLS + p] = value;
            }
        }
    }
    drop(along_p);

    let size = FRACTION_CONTROLS * FRACTION_CONTROLS * PRESSURE_CONTROLS;
    let mut controls = std::array::from_fn(|_| vec![0.0; size]);
    for x in 0..FRACTION_CONTROLS {
        for p in 0..PRESSURE_CONTROLS {
            for (y, value) in line.iter_mut().enumerate() {
                *value = along_px[(y * FRACTION_CONTROLS + x) * PRESSURE_CONTROLS + p];
            }
            for (y, values) in spline_controls(&line).into_iter().enumerate() {
                let offset = (y * FRACTION_CONTROLS + x) * PRESSURE_CONTROLS + p;
                for (field, value) in controls.iter_mut().zip(values) {
                    field[offset] = value;
                }
            }
        }
    }
    Ok(controls)
}

// Continue outwards along the longest Cartesian chord in the physical triangle.
// At the distant corner where neither chord has five samples, use the diagonal.
fn extension_ray(n: usize, x: usize, y: usize) -> ((usize, usize), (usize, usize), usize) {
    let excess = x + y - n;
    if y <= x && n - y >= GHOST_ORDER {
        ((n - y, y), (1, 0), excess)
    } else if x < y && n - x >= GHOST_ORDER {
        ((x, n - x), (0, 1), excess)
    } else {
        let steps = excess.div_ceil(2);
        ((x - steps, y - steps), (1, 1), steps)
    }
}

fn continue_quartic(mut values: [Fields; GHOST_ORDER + 1], distance: usize) -> Fields {
    let mut result = values[0];
    let mut weight = 1.0;
    for order in 1..=GHOST_ORDER {
        for i in 0..=GHOST_ORDER - order {
            let next = values[i + 1];
            for (value, delta) in values[i].iter_mut().zip(next) {
                *value -= delta;
            }
        }
        weight *= (distance + order - 1) as f64 / order as f64;
        for (value, coefficient) in result.iter_mut().zip(values[0]) {
            *value += weight * coefficient;
        }
    }
    result
}
