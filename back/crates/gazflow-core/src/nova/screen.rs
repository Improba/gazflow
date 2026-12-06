//! A necessary mass-flow condition for a fixed discrete configuration.

use super::{
    circulation::{self, Arc, Circulation, Cut},
    verify::{FuelAllowance, Nomination},
};
use crate::{
    network::{
        Bounds, DriveKind, Element, Network, RegulationControl, SimulationConditions,
        StationBypassDirection, StationControl,
    },
    units::MassFlow,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Flow {
    positive: Option<usize>,
    negative: Option<usize>,
}

fn interval(bounds: Bounds<MassFlow>, tolerance: f64) -> (f64, f64) {
    (
        bounds
            .min
            .map_or(f64::NEG_INFINITY, |m| m.kg_per_second() - tolerance),
        bounds
            .max
            .map_or(f64::INFINITY, |m| m.kg_per_second() + tolerance),
    )
}

fn signed_arcs(arcs: &mut Vec<Arc>, from: usize, to: usize, lower: f64, upper: f64) -> Flow {
    let mut add = |from, to, lower, upper| {
        let index = arcs.len();
        arcs.push(Arc {
            from,
            to,
            lower,
            upper,
        });
        index
    };
    Flow {
        positive: (upper > 0.0).then(|| add(from, to, lower.max(0.0), upper)),
        negative: (lower < 0.0).then(|| add(to, from, (-upper).max(0.0), -lower)),
    }
}

pub(super) enum Screen {
    Flow(BTreeMap<String, f64>),
    Rejected(String),
}

pub(super) fn is_closed(commands: &SimulationConditions, id: &str) -> bool {
    commands.closed_elements.contains(id)
        || matches!(
            commands.regulation.get(id),
            Some(RegulationControl::ForcedClosed | RegulationControl::EffectiveCv { cv: 0.0 })
        )
        || matches!(commands.stations.get(id), Some(StationControl::Stopped))
}

/// Relax pressure, equipment equations and fuel demand. Keep only signed mass bounds and
/// directions imposed structurally by this particular choice of discrete controls.
/// A malformed input still goes through the normal study validation.
pub(super) fn check(
    network: &Network,
    nomination: &Nomination,
    commands: &SimulationConditions,
    fuel: FuelAllowance,
    tolerance: f64,
) -> Option<Screen> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return None;
    }
    let nodes = network.node_index();
    let outside = network.nodes.len();
    let mut arcs = Vec::new();
    let mut edges = BTreeMap::new();
    let mut fuel_nodes = Vec::new();
    for element in &network.elements {
        let link = element.link();
        let from = *nodes.get(link.from.as_str())?;
        let to = *nodes.get(link.to.as_str())?;
        let id = &link.id;
        if is_closed(commands, id) {
            edges.insert(id, Flow::default());
            continue;
        }
        let (mut lower, mut upper) = interval(link.mass_flow_bounds_kg_s, tolerance);
        match element {
            Element::CheckValve { .. } => lower = lower.max(-tolerance),
            Element::Regulator { .. } => match commands.regulation.get(id) {
                Some(RegulationControl::ForcedBypass) => {}
                Some(RegulationControl::DirectedBypass {
                    direction: StationBypassDirection::Backward,
                }) => upper = upper.min(tolerance),
                _ => lower = lower.max(-tolerance),
            },
            Element::CompressorStation {
                equipment,
                fuel_gas_node,
                ..
            } => {
                match commands.stations.get(id)? {
                    StationControl::InService(_) => {
                        let potentially_burns_fuel = equipment.as_ref().is_none_or(|equipment| {
                            equipment
                                .drives
                                .iter()
                                .any(|d| d.kind != DriveKind::ElectricMotor)
                        });
                        if potentially_burns_fuel {
                            let fuel_node = fuel_gas_node.as_deref().unwrap_or(&link.from);
                            fuel_nodes.push(*nodes.get(fuel_node)?);
                            // Net transported flow omits fuel drawn at the inlet. Inlet lower
                            // bounds then do not constrain the mass received at the outlet.
                            if fuel_node == link.from {
                                lower = f64::NEG_INFINITY;
                            }
                        }
                        lower = lower.max(-tolerance);
                    }
                    StationControl::ForcedBypass => match commands.bypass_directions.get(id) {
                        Some(StationBypassDirection::Forward) => lower = lower.max(-tolerance),
                        Some(StationBypassDirection::Backward) => upper = upper.min(tolerance),
                        None => {}
                    },
                    StationControl::Stopped => unreachable!("stopped links were omitted"),
                }
            }
            _ => {}
        }
        if upper < lower {
            return None;
        }
        edges.insert(id, signed_arcs(&mut arcs, from, to, lower, upper));
    }
    for id in nomination.boundaries.keys() {
        nodes.get(id.as_str())?;
    }
    for (node, item) in network.nodes.iter().enumerate() {
        let (mut min, mut max) = nomination.boundaries.get(&item.id).map_or_else(
            || (-tolerance, tolerance),
            |boundary| interval(boundary.injection_kg_s, tolerance),
        );
        if item.id == nomination.anchor_id
            && fuel == FuelAllowance::AnchorCoversFuel
            && !fuel_nodes.is_empty()
        {
            // A safe upper bound on the burn is not necessarily published by every drive.
            max = f64::INFINITY;
        }
        let (node_min, node_max) = interval(item.mass_flow_bounds_kg_s, tolerance);
        min = min.max(node_min);
        max = max.min(node_max);
        if max < min {
            return None;
        }
        signed_arcs(&mut arcs, outside, node, min, max);
    }
    for node in fuel_nodes {
        signed_arcs(&mut arcs, node, outside, 0.0, f64::INFINITY);
    }
    match circulation::solve(outside + 1, &arcs)? {
        Circulation::Feasible(flows) => Some(Screen::Flow(
            edges
                .into_iter()
                .map(|(id, f)| {
                    (
                        id.clone(),
                        f.positive.map_or(0.0, |i| flows[i]) - f.negative.map_or(0.0, |i| flows[i]),
                    )
                })
                .collect(),
        )),
        Circulation::Infeasible(cut) => Some(Screen::Rejected(describe(network, &arcs, &cut))),
    }
}

fn describe(network: &Network, arcs: &[Arc], cut: &Cut) -> String {
    // Keep the node set on the network side if the external node is in the cut.
    let inverted = cut.reachable[network.nodes.len()];
    let mut zone = network
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, node)| (cut.reachable[i] != inverted).then_some(node.id.as_str()))
        .collect::<Vec<_>>();
    zone.sort_unstable();
    let direction = if inverted { "incoming" } else { "outgoing" };
    let mut links = network
        .elements
        .iter()
        .filter_map(|element| {
            let link = element.link();
            let from_inside = zone.binary_search(&link.from.as_str()).is_ok();
            let to_inside = zone.binary_search(&link.to.as_str()).is_ok();
            (from_inside != to_inside).then_some(link.id.as_str())
        })
        .collect::<Vec<_>>();
    links.sort_unstable();
    let required: f64 = arcs
        .iter()
        .filter(|arc| !cut.reachable[arc.from] && cut.reachable[arc.to])
        .map(|arc| arc.lower)
        .sum();
    let capacity: f64 = arcs
        .iter()
        .filter(|arc| cut.reachable[arc.from] && !cut.reachable[arc.to])
        .map(|arc| arc.upper)
        .sum();
    format!(
        "mass balance cut: zone [{}] needs {required:.9} kg/s of {direction} capacity across [{}], at most {capacity:.9} kg/s available (deficit {:.9} kg/s)",
        zone.join(", "),
        links.join(", "),
        cut.required - cut.carried,
    )
}
