//! Resolve a reversed pressure rise as a discrete shutdown between steady solves.

use super::{SteadyResult, WarmStart};
use crate::{
    elements::station::law::StationEquation,
    network::{Element, Link, Network, SimulationConditions, StationControl, StationSetpoint},
    result::{ModelStamp, Solution, SolveError},
};
use std::collections::{BTreeMap, BTreeSet};

/// Relative margin, on the suction pressure, that a closed station's outlet must exceed to reopen.
/// A station closes as soon as the reversal exceeds the solver tolerance; asking the pressure rise
/// to clear a larger margin before reopening keeps solver noise from toggling the mode.
const REOPEN_RELATIVE_MARGIN: f64 = 1e-6;

/// Maximum number of mode switches (closing or reopening a station) between steady solves.
/// It is independent of the Newton iteration limit. A repeated set of modes stops the loop first.
const MAX_MODE_SWITCHES: usize = 32;

/// Stations the closure rule applies to: in service, open, valid, under an inlet-side setpoint
/// (inlet pressure, inlet flow or speed).
pub(crate) fn candidates<'a>(
    network: &'a Network,
    conditions: &SimulationConditions,
) -> Vec<&'a Link> {
    network
        .elements
        .iter()
        .filter_map(|element| {
            let Element::CompressorStation { link, .. } = element else {
                return None;
            };
            let command = conditions.stations.get(&link.id)?;
            let StationControl::InService(service) = command else {
                return None;
            };
            if conditions.closed_elements.contains(&link.id)
                || command.validate(&link.id, element).is_err()
            {
                return None;
            }
            matches!(
                service.setpoint,
                StationSetpoint::InletPressurePaAbs { .. }
                    | StationSetpoint::InletMassFlowKgS { .. }
                    | StationSetpoint::SpeedPerS { .. }
            )
            .then_some(link)
        })
        .collect()
}

/// A pressure rise reversed beyond the solver tolerance closes the station.
pub(crate) fn reversed(relative_tolerance: f64, inlet: f64, outlet: f64) -> bool {
    inlet - outlet > relative_tolerance * inlet.max(outlet)
}

/// A closed station reopens when its outlet exceeds its suction by more than the tolerance and
/// the reopening margin.
pub(crate) fn reopened(relative_tolerance: f64, inlet: f64, outlet: f64) -> bool {
    outlet - inlet > (relative_tolerance * inlet.max(outlet)).max(REOPEN_RELATIVE_MARGIN * inlet)
}

pub(super) fn solve(
    network: &Network,
    conditions: &SimulationConditions,
    warm_start: Option<&WarmStart>,
    stamp: &ModelStamp,
    mut hydraulic: impl FnMut(
        &SimulationConditions,
        Option<&WarmStart>,
    ) -> Result<Solution<SteadyResult>, SolveError>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let candidates = candidates(network, conditions);
    if candidates.is_empty() {
        return hydraulic(conditions, warm_start);
    }

    let relative_tolerance = stamp.solver_options().relative_tolerance;
    let reversed = |inlet: f64, outlet: f64| reversed(relative_tolerance, inlet, outlet);
    let reopened = |inlet: f64, outlet: f64| reopened(relative_tolerance, inlet, outlet);
    let mut stopped: BTreeSet<_> = candidates
        .iter()
        .filter_map(|link| {
            let inlet = conditions.pressure_pa_abs.get(&link.from)?.pascals();
            let outlet = conditions.pressure_pa_abs.get(&link.to)?.pascals();
            reversed(inlet, outlet).then_some(link.id.as_str())
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut warm = None;
    for _ in 0..MAX_MODE_SWITCHES {
        if !seen.insert(stopped.clone()) {
            break;
        }
        let mut effective = conditions.clone();
        for id in &stopped {
            effective
                .stations
                .insert((*id).to_owned(), StationControl::Stopped);
        }
        let solution = hydraulic(&effective, warm.as_ref().or(warm_start))?;
        let pressures = &solution.values().pressure_pa_abs;
        let next: BTreeSet<_> = candidates
            .iter()
            .filter_map(|link| {
                let (inlet, outlet) = port_pressures(link, pressures)?;
                let was_stopped = stopped.contains(link.id.as_str());
                (if was_stopped {
                    !reopened(inlet, outlet)
                } else {
                    reversed(inlet, outlet)
                })
                .then_some(link.id.as_str())
            })
            .collect();
        if next == stopped {
            if stopped.is_empty() {
                return Ok(solution);
            }
            let report = solution.report().clone();
            let mut values = solution.into_values();
            for id in stopped {
                if let StationControl::InService(service) = &conditions.stations[id]
                    && let Some(result) = values.compressor_stations.get_mut(id)
                {
                    result.active_equation = StationEquation::BelowSuction;
                    result.configuration_id = Some(service.configuration_id.clone());
                    result.setpoint = Some(service.setpoint.clone());
                }
            }
            return Solution::checked(values, stamp.clone(), report);
        }
        stopped = next;
        warm = Some(WarmStart::from(solution.values()));
    }
    Err(SolveError::IllPosed {
        reason: "station operating modes did not settle with the pressure reversal hysteresis"
            .into(),
        objects: candidates.iter().map(|link| link.id.clone()).collect(),
        model_stamp: Box::new(stamp.clone()),
    })
}

fn port_pressures(link: &Link, pressures: &BTreeMap<String, f64>) -> Option<(f64, f64)> {
    Some((*pressures.get(&link.from)?, *pressures.get(&link.to)?))
}
