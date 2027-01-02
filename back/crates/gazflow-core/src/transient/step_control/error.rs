//! Local error of a step, and detection of a steep front that needs damped steps.

use super::*;

/// Weight of the explicit stages in the TR-BDF2 update, `√2/4`.
pub(super) const EXPLICIT_WEIGHT: f64 = std::f64::consts::SQRT_2 / 4.0;

/// `z₃ = h·f(y_{n+1})` of a TR-BDF2 step from its three states. The update
/// `y_{n+1} = y_n + w·z₁ + w·z₂ + d·z₃` with `y_γ = y_n + d·z₁ + d·z₂` eliminates `z₁` and `z₂`.
pub(super) fn stage_derivative(start: f64, middle: f64, end: f64) -> f64 {
    (end - start - EXPLICIT_WEIGHT / IMPLICIT_WEIGHT * (middle - start)) / IMPLICIT_WEIGHT
}

/// Embedded estimate `(b − b̂)·z` of the error of `y_{n+1}` (Hosea and Shampine 1996) with the
/// derivative `z₁ = h·f(y_n)`, and the derivative `z₃` of the step.
pub(super) fn embedded_estimate(start: f64, middle: f64, end: f64, z1: f64) -> (f64, f64) {
    let (w, d) = (EXPLICIT_WEIGHT, IMPLICIT_WEIGHT);
    let z2 = (middle - start) / d - z1;
    let z3 = stage_derivative(start, middle, end);
    ((4.0 * w - 1.0) / 3.0 * z1 - z2 / 3.0 + 2.0 * d / 3.0 * z3, z3)
}

/// Differential components of the step error norm, with their absolute floor, in a fixed order.
pub(super) fn components(
    state: &TransientState,
    control: &StepControl,
    algebraic_momentum: &BTreeSet<&str>,
) -> Vec<(f64, f64)> {
    let mut values = Vec::new();
    for (id, points) in &state.pipes {
        for (index, pair) in points.windows(2).enumerate() {
            let [left, right] = state.cell_densities(id, index, pair);
            values.push((0.5 * (left + right), control.absolute_density_kg_m3));
            if !algebraic_momentum.contains(id.as_str()) {
                values.push((
                    0.5 * (pair[0].mass_flow_kg_s + pair[1].mass_flow_kg_s),
                    control.absolute_flow_kg_s,
                ));
            }
        }
    }
    values
}

pub(super) fn error_estimate(
    full: &TransientResult,
    halves: &TransientResult,
    control: StepControl,
    algebraic_momentum: &BTreeSet<&str>,
) -> f64 {
    let scaled_error = |a: f64, b: f64, floor| {
        (a - b).abs() / (floor + control.relative_tolerance * a.abs().max(b.abs()))
    };
    let mut max_error: f64 = 0.0;
    for (id, points) in &full.state.pipes {
        for (index, (a, b)) in points
            .windows(2)
            .zip(halves.state.pipes[id].windows(2))
            .enumerate()
        {
            let density = |[left, right]: [f64; 2]| 0.5 * (left + right);
            let flow = |points: &[crate::transient::PipePointState]| {
                0.5 * (points[0].mass_flow_kg_s + points[1].mass_flow_kg_s)
            };
            max_error = max_error.max(scaled_error(
                density(full.state.cell_densities(id, index, a)),
                density(halves.state.cell_densities(id, index, b)),
                control.absolute_density_kg_m3,
            ));
            if !algebraic_momentum.contains(id.as_str()) {
                max_error =
                    max_error.max(scaled_error(flow(a), flow(b), control.absolute_flow_kg_s));
            }
        }
    }
    if let Some((full_heat, halves_heat)) = full.thermal.as_ref().zip(halves.thermal.as_ref()) {
        for id in full.state.pipes.keys() {
            for (a, b) in full_heat.cell_temperature_k[id]
                .iter()
                .zip(&halves_heat.cell_temperature_k[id])
            {
                max_error = max_error.max(scaled_error(
                    a.kelvin(),
                    b.kelvin(),
                    control.absolute_temperature_k,
                ));
            }
        }
        for (id, full_cells) in &full_heat.radial_temperature_k {
            let halves_cells = &halves_heat.radial_temperature_k[id];
            for (full, halves) in full_cells.iter().zip(halves_cells) {
                for (a, b) in [(full.wall_k, halves.wall_k), (full.soil_k, halves.soil_k)] {
                    max_error = max_error.max(scaled_error(
                        a.kelvin(),
                        b.kelvin(),
                        control.absolute_temperature_k,
                    ));
                }
            }
        }
        for (id, full_cells) in &full_heat.multilayer_cells {
            for (full, halves) in full_cells.iter().zip(&halves_heat.multilayer_cells[id]) {
                for (a, b) in full.temperatures_k().iter().zip(halves.temperatures_k()) {
                    max_error = max_error.max(scaled_error(
                        a.kelvin(),
                        b.kelvin(),
                        control.absolute_temperature_k,
                    ));
                }
            }
        }
    }
    max_error
}

/// Pipes with fewer cells cannot resolve a front: smoothing them never ends.
const FRONT_MIN_CELLS: usize = 21;

/// Largest share of the pressure change along a pipe that one cell may carry before the front is
/// called steep: the larger of this floor and `FRONT_UNIFORM_FACTOR` times the mean share
/// `1 / (N - 1)`, so that a smooth non-uniform profile is not mistaken for a front on a pipe of 22
/// to 40 points, where the mean share is already 2.5 to 4.8 %.
pub(super) const FRONT_MAX_CELL_SHARE: f64 = 0.05;

/// A cell must carry this multiple of the mean share `1 / (N - 1)` to be called a front.
const FRONT_UNIFORM_FACTOR: f64 = 3.0;

/// Pressure changes below this fraction of the pipe pressure are not fronts.
pub(super) const FRONT_MIN_CHANGE: f64 = 1e-5;

/// Bound on the Euler run after one discontinuity, a guard that the criterion is not expected to reach.
pub(super) const FRONT_MAX_EULER_STEPS: usize = 64;

/// True while a pipe of at least `FRONT_MIN_CELLS` cells carries a pressure change since the
/// discontinuity that one cell holds in more than `max(FRONT_MAX_CELL_SHARE, 3 / (N - 1))` of the
/// total variation.
pub(super) fn front_is_steep(state: &TransientState, reference: &TransientState) -> bool {
    state.pipes.iter().any(|(id, points)| {
        let Some(before) = reference.pipes.get(id) else {
            return false;
        };
        if points.len() <= FRONT_MIN_CELLS || points.len() != before.len() {
            return false;
        }
        let change: Vec<f64> = points
            .iter()
            .zip(before)
            .map(|(a, b)| a.pressure_pa_abs - b.pressure_pa_abs)
            .collect();
        let (mut total, mut largest) = (0.0_f64, 0.0_f64);
        for pair in change.windows(2) {
            let step = (pair[1] - pair[0]).abs();
            total += step;
            largest = largest.max(step);
        }
        let scale = points.iter().map(|p| p.pressure_pa_abs).sum::<f64>() / points.len() as f64;
        let share = FRONT_MAX_CELL_SHARE.max(FRONT_UNIFORM_FACTOR / (points.len() - 1) as f64);
        total > FRONT_MIN_CHANGE * scale && largest > share * total
    })
}
