//! GERG sampling on the physical triangle and fitting after Cartesian continuation.

use crate::gas::composition::Composition;
use crate::gas::eos::{Eos, Gerg2008};
use crate::units::{Pressure, Temperature};

use super::{
    FIELDS, Fields, FractionAxis, PRESSURE_CELLS, PRESSURE_CONTROLS, PRESSURE_MAX, PRESSURE_MIN,
    TableError,
};
use crate::gas::table::spline_controls;

const GHOST_ORDER: usize = 4;

pub(super) fn controls(
    sources: &[Composition],
    temperature: Temperature,
    fraction_axis: FractionAxis,
) -> Result<[Vec<f64>; FIELDS], TableError> {
    let n = fraction_axis.cells();
    let fraction_controls = n + 3;
    let nx = n + 1;
    let ny = if sources.len() == 2 { 1 } else { nx };
    let np = PRESSURE_CELLS + 1;
    let nodes: Vec<_> = (0..=n)
        .map(|i| fraction_axis.physical(i as f64 / n as f64))
        .collect();
    let mut samples = vec![[0.0; FIELDS]; ny * nx * np];
    for j in 0..ny {
        for i in 0..=n - j {
            let [x, y] = [nodes[i], nodes[j]];
            let fractions = [(1.0 - (x + y)).max(0.0), x, y];
            let composition = super::super::combined_composition(sources, fractions)?;
            let start = (j * nx + i) * np;
            for (k, field) in samples[start..start + np].iter_mut().enumerate() {
                let pressure =
                    PRESSURE_MIN + (PRESSURE_MAX - PRESSURE_MIN) * k as f64 / PRESSURE_CELLS as f64;
                let pressure =
                    Pressure::from_pascals(pressure).map_err(|_| TableError::InvalidAxis)?;
                let v = reference(pressure, temperature, &composition, fractions)?;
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
    for j in 0..ny {
        for i in (n - j + 1)..nx {
            let excess = i + j - n;
            let horizontal = n - j;
            let vertical = n - i;
            let (origin, step, distance) = extension_ray(n, i, j);
            let default = physical_starts(nx, np, origin, step);
            let both_chords = matches!(fraction_axis, FractionAxis::RefinedEdges)
                && horizontal >= GHOST_ORDER
                && vertical >= GHOST_ORDER;
            let rays = both_chords.then(|| {
                let x = physical_starts(nx, np, (horizontal, j), (1, 0));
                let y = physical_starts(nx, np, (i, vertical), (0, 1));
                // Weight the chords by available inward span, tapering away from the face ends.
                let wx = ((horizontal + 1 - GHOST_ORDER) as f64).powi(4);
                let wy = ((vertical + 1 - GHOST_ORDER) as f64).powi(4);
                (x, y, wx / (wx + wy))
            });
            for k in 0..np {
                let extend = |starts: [usize; GHOST_ORDER + 1], distance| {
                    let physical = starts.map(|offset| samples[offset + k]);
                    continue_quartic(physical, distance)
                };
                samples[(j * nx + i) * np + k] = if let Some((x, y, wx)) = rays {
                    let a = extend(x, excess);
                    let b = extend(y, excess);
                    std::array::from_fn(|field| wx * a[field] + (1.0 - wx) * b[field])
                } else {
                    extend(default, distance)
                };
            }
        }
    }

    let mut along_p = Vec::with_capacity(ny * nx * PRESSURE_CONTROLS);
    for line in samples.chunks_exact(np) {
        along_p.extend(spline_controls(line));
    }
    drop(samples);

    let mut along_px = vec![[0.0; FIELDS]; ny * fraction_controls * PRESSURE_CONTROLS];
    let mut line = vec![[0.0; FIELDS]; nx];
    for y in 0..ny {
        for p in 0..PRESSURE_CONTROLS {
            for (x, value) in line.iter_mut().enumerate() {
                *value = along_p[(y * nx + x) * PRESSURE_CONTROLS + p];
            }
            for (x, value) in spline_controls(&line).into_iter().enumerate() {
                along_px[(y * fraction_controls + x) * PRESSURE_CONTROLS + p] = value;
            }
        }
    }
    drop(along_p);

    let row_size = fraction_controls * PRESSURE_CONTROLS;
    if ny == 1 {
        return Ok(std::array::from_fn(|field| {
            along_px.iter().map(|values| values[field]).collect()
        }));
    }
    let mut controls = std::array::from_fn(|_| vec![0.0; fraction_controls * row_size]);
    for x in 0..fraction_controls {
        for p in 0..PRESSURE_CONTROLS {
            for (y, value) in line.iter_mut().enumerate() {
                *value = along_px[(y * fraction_controls + x) * PRESSURE_CONTROLS + p];
            }
            for (y, values) in spline_controls(&line).into_iter().enumerate() {
                let offset = (y * fraction_controls + x) * PRESSURE_CONTROLS + p;
                for (field, value) in controls.iter_mut().zip(values) {
                    field[offset] = value;
                }
            }
        }
    }
    Ok(controls)
}

pub(super) fn reference(
    pressure: Pressure,
    temperature: Temperature,
    composition: &Composition,
    fractions: [f64; 3],
) -> Result<crate::gas::eos::EosValues, TableError> {
    Gerg2008
        .evaluate(pressure, temperature, composition)
        .map(|state| state.values)
        .map_err(|error| TableError::LocalReference {
            pressure_pa: pressure.pascals(),
            fractions,
            error,
        })
}

fn physical_starts(
    row: usize,
    pressures: usize,
    origin: (usize, usize),
    step: (usize, usize),
) -> [usize; GHOST_ORDER + 1] {
    std::array::from_fn(|q| {
        let x = origin.0 - q * step.0;
        let y = origin.1 - q * step.1;
        debug_assert!(x + y < row);
        (y * row + x) * pressures
    })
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
