//! Linearized pressure-square initializer and optional replay of a nearby state.

use crate::assembly::system::System;
use crate::linalg::{FaerSparseLu, FaerSymbolicLu, SparseSolver};

use super::WarmStart;

pub(super) fn initial_state(
    system: &System<'_>,
    symbolic: Option<&FaerSymbolicLu>,
    warm: Option<&WarmStart>,
) -> Vec<f64> {
    let count = system.pressure_count;
    let mut state = vec![0.0; system.dimension()];
    state[..count].fill(1.0);
    if let Some(warm) = warm {
        let mut complete = state.clone();
        if apply_warm(system, &mut complete, warm) {
            system.seed_stations(&mut complete);
            return complete;
        }
    }

    if let Some((pattern, symbolic)) = system.pattern.as_ref().zip(symbolic) {
        let mut linear = system.evaluation();
        if system.initializer_system(&state, &mut linear).is_ok()
            && let Ok(factors) = FaerSparseLu.factorize(symbolic, pattern, &linear.jacobian)
        {
            let rhs: Vec<_> = linear.residual.iter().map(|value| -value).collect();
            if let Ok(increment) = FaerSparseLu.solve(&factors, &rhs) {
                for (value, delta) in state[..count].iter_mut().zip(&increment[..count]) {
                    // A negative predicted p² is outside the linearization domain. Use the
                    // positive anchor as the seed and let the safeguarded Newton solve decide.
                    let squared = 1.0 + delta;
                    if squared > system.pressure_floor().powi(2) {
                        *value = squared.sqrt();
                    }
                }
                state[count..].copy_from_slice(&increment[count..]);
            }
        }
    }
    if let Some(warm) = warm {
        apply_warm(system, &mut state, warm);
    }
    system.seed_stations(&mut state);
    state
}

fn apply_warm(system: &System<'_>, state: &mut [f64], warm: &WarmStart) -> bool {
    let mut seen = vec![false; system.base_dimension()];
    let floor = system.pressure_floor() * system.pressure_ref;
    for (group, nodes) in system.structure.groups.iter().enumerate() {
        let Some(column) = system.points[group].column else {
            continue;
        };
        let pressure = nodes
            .iter()
            .filter_map(|&node| {
                let id = &system.network.nodes[node].id;
                warm.pressure_pa_abs
                    .get(id)
                    .filter(|&&value| value.is_finite() && value > floor)
                    .map(|&value| (id, value))
            })
            .min_by_key(|(id, _)| *id);
        if let Some((_, pressure)) = pressure {
            let scaled = pressure / system.pressure_ref;
            if scaled.is_finite() {
                state[column] = scaled;
                seen[column] = true;
            }
        }
    }
    let mut internal = system.structure.groups.len();
    for (edge, range) in &system.cell_ranges {
        let id = &system.network.elements[*edge].link().id;
        if let Some(&flow) = warm.mass_flow_kg_s.get(id) {
            let scaled = flow / system.flow_ref;
            if scaled.is_finite() {
                for cell in range.clone() {
                    let column = system.pressure_count + cell;
                    state[column] = scaled;
                    seen[column] = true;
                }
            }
        }
        let count = range.len() - 1;
        if let Some(pressures) = warm.pipe_internal_pressure_pa_abs.get(id)
            && pressures.len() == count
        {
            for (&pressure, point) in pressures
                .iter()
                .zip(&system.points[internal..internal + count])
            {
                let scaled = pressure / system.pressure_ref;
                if pressure > floor && scaled.is_finite() {
                    let column = point.column.expect("pipe interior pressure is free");
                    state[column] = scaled;
                    seen[column] = true;
                }
            }
        }
        internal += count;
    }
    seen.into_iter().all(|loaded| loaded)
}
