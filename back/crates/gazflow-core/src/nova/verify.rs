//! A candidate can be published only after a fresh hydraulic solve with its own controls.
use crate::{
    elements::{active::ActiveMode, regulator::RegulatorMode, station::law::StationMode},
    network::{Bounds, Element, Network, NodeKind, SimulationConditions},
    result::{ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult, WarmStart},
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

use super::components;

/// A fixed nomination has equal lower and upper flow bounds. Signs are net injections.
#[derive(Clone, Debug, Serialize)]
pub struct NominatedBoundary {
    pub injection_kg_s: Bounds<MassFlow>,
    pub pressure_pa_abs: Bounds<Pressure>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Nomination {
    pub anchor_id: String,
    pub boundaries: BTreeMap<String, NominatedBoundary>,
}

/// How the pressure anchor's rate relates to its nomination when stations burn fuel.
///
/// GasLib nominations balance entries and exits without the fuel of the stations, so with
/// every boundary fixed the fuel has no source. The choice is explicit and published.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FuelAllowance {
    /// Every boundary rate, the anchor's included, stays within its nominated interval.
    #[default]
    Fixed,
    /// The anchor's rate may exceed the upper nominated bound by at most the total fuel consumed
    /// by the stations at the same point: `max <= rate <= max + fuel`. No other bound is relaxed.
    AnchorCoversFuel,
}

/// Fuel account of a verified point and deviation of the anchor from its nomination.
#[derive(Clone, Debug, Serialize)]
pub struct FuelAccount {
    pub allowance: FuelAllowance,
    /// Sum of the fuel mass flows of all stations in the replay.
    pub station_fuel_kg_s: f64,
    /// Upper nominated bound of the anchor, when it has one.
    pub anchor_nominated_kg_s: Option<f64>,
    pub anchor_delivered_kg_s: f64,
    /// Delivered rate minus the nominated bound, in kg/s.
    pub anchor_excess_kg_s: Option<f64>,
    /// The excess relative to the magnitude of the nominated rate, when it is nonzero.
    pub anchor_excess_relative: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tolerance {
    pub mass_kg_s: f64,
    pub pressure_pa: f64,
    pub replay_relative: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct BoundaryOutcome {
    pub nominated_injection_kg_s: Bounds<MassFlow>,
    pub delivered_injection_kg_s: f64,
    pub pressure_pa_abs: f64,
    pub pressure_anchor: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundSide {
    Min,
    Max,
}

#[derive(Clone, Debug, Serialize)]
pub struct Margin {
    pub object: String,
    pub quantity: &'static str,
    pub unit: &'static str,
    pub side: BoundSide,
    pub value_si: f64,
    pub tolerance_si: f64,
}

impl Margin {
    pub fn violated(&self) -> bool {
        self.value_si < -self.tolerance_si
    }
}

#[derive(Debug, Error)]
pub enum Reject {
    #[error("invalid verification input at {object}: {reason}")]
    Input {
        object: String,
        reason: &'static str,
    },
    #[error(transparent)]
    Simulation(#[from] Box<SolveError>),
    #[error("candidate differs from its replay or violates operating limits")]
    Operating {
        margins: Vec<Margin>,
        modes: Vec<String>,
        boundaries: BTreeMap<String, BoundaryOutcome>,
    },
}

/// The replay and report are kept together. Only this module can construct a verified point.
#[derive(Debug, Serialize)]
pub struct VerifiedPoint {
    replay: Solution<SteadyResult>,
    controls: SimulationConditions,
    boundaries: BTreeMap<String, BoundaryOutcome>,
    margins: Vec<Margin>,
    fuel: FuelAccount,
    replay_references: BTreeMap<String, f64>,
    out_of_service: Vec<Vec<String>>,
}
impl VerifiedPoint {
    pub fn fuel(&self) -> &FuelAccount {
        &self.fuel
    }
    pub fn replay(&self) -> &Solution<SteadyResult> {
        &self.replay
    }
    pub fn controls(&self) -> &SimulationConditions {
        &self.controls
    }
    pub fn boundaries(&self) -> &BTreeMap<String, BoundaryOutcome> {
        &self.boundaries
    }
    pub fn margins(&self) -> &[Margin] {
        &self.margins
    }
    /// Absolute pressure imposed for the replay at each component's reference node, in Pa.
    pub fn replay_references(&self) -> &BTreeMap<String, f64> {
        &self.replay_references
    }
    /// Node IDs of each component excluded from the operating point.
    pub fn out_of_service(&self) -> &[Vec<String>] {
        &self.out_of_service
    }
}

fn input(object: &str, reason: &'static str) -> Reject {
    Reject::Input {
        object: object.to_owned(),
        reason,
    }
}

fn interval<T: Copy>(b: &Bounds<T>, get: fn(T) -> f64) -> [Option<f64>; 2] {
    [b.min.map(get), b.max.map(get)]
}

fn check_range(bounds: [Option<f64>; 2]) -> bool {
    !matches!(bounds, [Some(lo), Some(hi)] if lo > hi)
}

fn add(
    margins: &mut Vec<Margin>,
    object: &str,
    quantity: &'static str,
    unit: &'static str,
    actual: f64,
    bounds: [Option<f64>; 2],
    tolerance_si: f64,
) {
    for (side, value) in [
        (BoundSide::Min, bounds[0].map(|b| actual - b)),
        (BoundSide::Max, bounds[1].map(|b| b - actual)),
    ] {
        if let Some(value_si) = value {
            margins.push(Margin {
                object: object.into(),
                quantity,
                unit,
                side,
                value_si,
                tolerance_si,
            });
        }
    }
}

fn candidate_value(map: &BTreeMap<String, f64>, id: &str) -> Result<f64, Reject> {
    map.get(id)
        .copied()
        .filter(|v| v.is_finite())
        .ok_or_else(|| input(id, "candidate lacks a finite value"))
}

/// Verify the supplied point with one pressure reference per live component. A candidate may
/// select the flow of a ranged nomination, but the replay must satisfy that range independently.
pub fn verify(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    candidate: &WarmStart,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    tol: Tolerance,
) -> Result<VerifiedPoint, Reject> {
    verify_with_fuel(
        network,
        nomination,
        conditions,
        candidate,
        config,
        stamp,
        tol,
        FuelAllowance::Fixed,
    )
}

/// Solve fixed controls and replay the candidate with the same restriction to live components.
pub fn solve_and_verify(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    tolerance: Tolerance,
) -> Result<VerifiedPoint, Reject> {
    let components = components::analyze(network, nomination, conditions, tolerance.mass_kg_s)
        .map_err(|why| input(&why.object, "invalid replay topology or boundaries"))?;
    let (active, _, controls) = components.restrict(network, nomination, conditions);
    let initial =
        steady::solve(&active, &controls, config, None, stamp.clone()).map_err(Box::new)?;
    verify(
        network,
        nomination,
        conditions,
        &WarmStart::from(initial.values()),
        config,
        stamp,
        tolerance,
    )
}

/// [`verify`] with an explicit fuel allowance for the anchor. The replay judges the anchor
/// against the same interval as the search: `[min, max + fuel]` with the replay's own fuel.
#[allow(clippy::too_many_arguments)]
pub fn verify_with_fuel(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    candidate: &WarmStart,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    tol: Tolerance,
    allowance: FuelAllowance,
) -> Result<VerifiedPoint, Reject> {
    if ![tol.mass_kg_s, tol.pressure_pa, tol.replay_relative]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
    {
        return Err(input("tolerance", "tolerances must be finite and positive"));
    }
    if let Some((id, _)) = conditions.stations.iter().find(|(_, command)| {
        matches!(command, crate::network::StationControl::Simplified(_))
    }) {
        return Err(input(id, "simplified station commands are for fixed-control simulation only"));
    }
    let anchor = &nomination.anchor_id;
    if !conditions.pressure_pa_abs.contains_key(anchor)
        || !nomination.boundaries.contains_key(anchor)
        || conditions.pressure_pa_abs.keys().any(|id| conditions.mass_injection_kg_s.contains_key(id))
    {
        return Err(input(
            anchor,
            "expected the nominated pressure anchor with its injection free",
        ));
    }
    for (id, boundary) in &nomination.boundaries {
        if !network
            .nodes
            .iter()
            .any(|node| &node.id == id && node.kind != NodeKind::Interior)
            || boundary.injection_kg_s.is_empty()
            || !check_range(interval(&boundary.injection_kg_s, MassFlow::kg_per_second))
            || !check_range(interval(&boundary.pressure_pa_abs, Pressure::pascals))
        {
            return Err(input(id, "invalid boundary or nomination interval"));
        }
    }
    for (id, q) in &conditions.mass_injection_kg_s {
        if !nomination.boundaries.contains_key(id) && q.kg_per_second() != 0.0 {
            return Err(input(id, "unlisted injection or withdrawal"));
        }
    }
    let components = components::analyze(network, nomination, conditions, tol.mass_kg_s)
        .map_err(|why| input(&why.object, "invalid replay topology or boundaries"))?;
    if conditions.pressure_pa_abs.len() != components.live.len()
        || components.live.iter().any(|zone| {
            zone.iter().filter(|id| conditions.pressure_pa_abs.contains_key(*id)).count() != 1
        })
    {
        return Err(input(anchor, "expected one pressure reference in each live component"));
    }
    let original_conditions = conditions;
    let (active, nominated, controls) = components.restrict(network, nomination, conditions);
    let (network, nomination, conditions) = (&*active, &*nominated, &*controls);
    for node in &network.nodes {
        if candidate_value(&candidate.pressure_pa_abs, &node.id)? <= 0.0 {
            return Err(input(&node.id, "candidate pressure must be positive"));
        }
    }
    for edge in &network.elements {
        candidate_value(&candidate.mass_flow_kg_s, &edge.link().id)?;
    }
    let replay =
        steady::solve(network, conditions, config, Some(candidate), stamp).map_err(Box::new)?;
    let v = replay.values();
    let station_fuel_kg_s: f64 = v.compressor_stations.values().map(|r| r.fuel_kg_s).sum();
    let fuel_margin = match allowance {
        FuelAllowance::Fixed => 0.0,
        FuelAllowance::AnchorCoversFuel => {
            // Only the fuel drawn in the anchor's own component: the other components balance
            // theirs with their own reference.
            let zone = components::anchor_zone(network, anchor, conditions)
                .ok_or_else(|| input(anchor, "the anchor belongs to no component"))?;
            v.compressor_stations
                .iter()
                .filter(|(id, _)| zone.fuel_stations.contains(id.as_str()))
                .map(|(_, r)| r.fuel_kg_s)
                .sum()
        }
    };
    let mut margins = Vec::new();
    let mut modes = Vec::new();
    let mut boundaries = BTreeMap::new();
    for node in &network.nodes {
        let id = &node.id;
        let p = v.pressure_pa_abs[id];
        let q = v.net_injection_kg_s[id];
        let delta = (p - candidate.pressure_pa_abs[id]).abs();
        add(
            &mut margins,
            id,
            "replay_pressure_error",
            "Pa",
            delta,
            [None, Some(tol.replay_relative * p)],
            0.0,
        );
        add(
            &mut margins,
            id,
            "node_pressure",
            "Pa",
            p,
            interval(&node.pressure_bounds_pa_abs, Pressure::pascals),
            tol.pressure_pa,
        );
        add(
            &mut margins,
            id,
            "node_injection",
            "kg/s",
            q,
            interval(&node.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
            tol.mass_kg_s,
        );
        if let Some(n) = nomination.boundaries.get(id) {
            let mut allowed = interval(&n.injection_kg_s, MassFlow::kg_per_second);
            if id == anchor {
                allowed[1] = allowed[1].map(|max| max + fuel_margin);
            }
            add(
                &mut margins,
                id,
                "nominated_injection",
                "kg/s",
                q,
                allowed,
                tol.mass_kg_s,
            );
            add(
                &mut margins,
                id,
                "nominated_pressure",
                "Pa",
                p,
                interval(&n.pressure_pa_abs, Pressure::pascals),
                tol.pressure_pa,
            );
            boundaries.insert(
                id.clone(),
                BoundaryOutcome {
                    nominated_injection_kg_s: n.injection_kg_s,
                    delivered_injection_kg_s: q,
                    pressure_pa_abs: p,
                    pressure_anchor: conditions.pressure_pa_abs.contains_key(id),
                },
            );
        } else {
            add(
                &mut margins,
                id,
                "unlisted_injection",
                "kg/s",
                q,
                [Some(0.), Some(0.)],
                tol.mass_kg_s,
            );
        }
    }
    for e in &network.elements {
        let link = e.link();
        let id = &link.id;
        let q = v.mass_flow_kg_s[id];
        let p1 = v.pressure_pa_abs[&link.from];
        let p2 = v.pressure_pa_abs[&link.to];
        let limit = tol.mass_kg_s + tol.replay_relative * q.abs();
        add(
            &mut margins,
            id,
            "replay_flow_error",
            "kg/s",
            (q - candidate.mass_flow_kg_s[id]).abs(),
            [None, Some(limit)],
            0.,
        );
        add(
            &mut margins,
            id,
            "edge_flow",
            "kg/s",
            q,
            interval(&link.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
            tol.mass_kg_s,
        );
        match e {
            Element::Pipe {
                pressure_max_pa_abs: Some(cap),
                ..
            } => {
                let peak = v
                    .pipe_internal_pressure_pa_abs
                    .get(id)
                    .into_iter()
                    .flatten()
                    .copied()
                    .fold(p1.max(p2), f64::max);
                add(
                    &mut margins,
                    id,
                    "pipe_pressure",
                    "Pa",
                    peak,
                    [None, Some(cap.pascals())],
                    tol.pressure_pa,
                );
            }
            Element::Valve {
                max_differential_pa: Some(cap),
                ..
            } => add(
                &mut margins,
                id,
                "valve_differential",
                "Pa",
                (p1 - p2).abs(),
                [None, Some(*cap)],
                tol.pressure_pa,
            ),
            _ => {}
        }
        if matches!(
            v.element_modes.get(id),
            Some(ActiveMode::Regulator(RegulatorMode::OutsideTechnicalLimits))
        ) {
            modes.push(format!("{id}: regulator outside technical limits"));
        }
        if let Some(report) = v.compressor_stations.get(id) {
            if report.mode == StationMode::OutsideEnvelope || !report.violated_limits.is_empty() {
                modes.push(format!(
                    "{id}: {:?} {:?}",
                    report.mode, report.violated_limits
                ));
            }
        }
    }
    if !modes.is_empty() || margins.iter().any(Margin::violated) {
        return Err(Reject::Operating {
            margins,
            modes,
            boundaries,
        });
    }
    let nominated = nomination.boundaries[anchor]
        .injection_kg_s
        .max
        .map(MassFlow::kg_per_second);
    let delivered = boundaries[anchor].delivered_injection_kg_s;
    let excess = nominated.map(|n| delivered - n);
    let fuel = FuelAccount {
        allowance,
        station_fuel_kg_s,
        anchor_nominated_kg_s: nominated,
        anchor_delivered_kg_s: delivered,
        anchor_excess_kg_s: excess,
        anchor_excess_relative: nominated
            .zip(excess)
            .filter(|(n, _)| *n != 0.0)
            .map(|(n, e)| e / n.abs()),
    };
    Ok(VerifiedPoint {
        replay,
        controls: original_conditions.clone(),
        boundaries,
        margins,
        fuel,
        replay_references: conditions
            .pressure_pa_abs
            .iter()
            .map(|(id, pressure)| (id.clone(), pressure.pascals()))
            .collect(),
        out_of_service: components.out_of_service,
    })
}
