//! Hydraulic components of a discrete configuration.

use std::{borrow::Cow, collections::BTreeSet};

use crate::{
    assembly::structure::with_forced_closures,
    network::{DriveKind, Element, Network, NetworkError, SimulationConditions, StationControl},
    units::MassFlow,
};

use super::verify::Nomination;

pub(super) struct Components {
    /// Ordered node IDs for each component in operation, including the primary anchor's.
    pub live: Vec<Vec<String>>,
    /// Every node of a component with zero nominated transfer outside the anchor's component.
    pub out_of_service: Vec<Vec<String>>,
    pub balance_failure: Option<String>,
}

pub(super) fn analyze(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    mass_tolerance: f64,
) -> Result<Components, NetworkError> {
    let effective = with_forced_closures(conditions);
    network.validate_unanchored_boundaries(&effective)?;
    let indices = network.node_index();
    let groups = network.components(&indices, &effective.closed_elements);
    let mut group_of = vec![0; network.nodes.len()];
    for (group, nodes) in groups.iter().enumerate() {
        for &node in nodes {
            group_of[node] = group;
        }
    }

    let mut fuel_nodes = BTreeSet::new();
    let mut external_fuel_groups = BTreeSet::new();
    for element in &network.elements {
        let Element::CompressorStation {
            link,
            equipment,
            fuel_gas_node,
            ..
        } = element
        else {
            continue;
        };
        if effective.closed_elements.contains(&link.id)
            || !matches!(
                conditions.stations.get(&link.id),
                Some(StationControl::InService(_))
            )
        {
            continue;
        }
        let from = indices[link.from.as_str()];
        let fuel = fuel_gas_node.as_deref().map_or(from, |id| indices[id]);
        if group_of[from] != group_of[fuel] {
            // The retained station law references this node, even when its fuel flow is zero.
            external_fuel_groups.insert(group_of[fuel]);
        }
        if equipment
            .as_ref()
            .is_none_or(|eq| eq.drives.iter().any(|d| d.kind != DriveKind::ElectricMotor))
        {
            fuel_nodes.insert(fuel);
        }
    }

    let mut result = Components {
        live: Vec::new(),
        out_of_service: Vec::new(),
        balance_failure: None,
    };
    for (group, members) in groups.into_iter().enumerate() {
        let mut ids: Vec<_> = members
            .iter()
            .map(|&i| network.nodes[i].id.clone())
            .collect();
        ids.sort_unstable();
        if ids.contains(&nomination.anchor_id) {
            result.live.push(ids);
            continue;
        }
        let mut lower = Some(0.0);
        let mut upper = Some(0.0);
        let mut total_magnitude = 0.0;
        let mut nominated = 0;
        let mut at_rest = true;
        for id in &ids {
            if let Some(boundary) = nomination.boundaries.get(id) {
                let min = boundary.injection_kg_s.min.map(MassFlow::kg_per_second);
                let max = boundary.injection_kg_s.max.map(MassFlow::kg_per_second);
                lower = lower.zip(min).map(|(sum, q)| sum + q);
                upper = upper.zip(max).map(|(sum, q)| sum + q);
                total_magnitude += min.unwrap_or(0.0).abs() + max.unwrap_or(0.0).abs();
                nominated += 1;
                at_rest &= min == Some(0.0) && max == Some(0.0);
            }
        }
        if at_rest && !external_fuel_groups.contains(&group) {
            result.out_of_service.push(ids);
            continue;
        }
        let tolerance = nominated as f64 * (mass_tolerance + 4.0 * f64::EPSILON * total_magnitude);
        let can_consume_fuel = members.iter().any(|i| fuel_nodes.contains(i));
        if result.balance_failure.is_none() {
            let incompatible = upper
                .filter(|q| q.is_finite() && *q < -tolerance)
                .map(|q| format!("maximum net injection {q} kg/s below zero"))
                .or_else(|| {
                    lower
                        .filter(|q| !can_consume_fuel && q.is_finite() && *q > tolerance)
                        .map(|q| {
                            format!(
                                "minimum net injection {q} kg/s above zero, with no fuel consumer"
                            )
                        })
                });
            result.balance_failure = incompatible
                .map(|reason| format!("component mass balance at [{}]: {reason}", ids.join(", ")));
        }
        result.live.push(ids);
    }
    result.live.sort_unstable();
    result.out_of_service.sort_unstable();
    Ok(result)
}

impl Components {
    /// Restrict calculation inputs to the components that have nominated activity.
    pub fn restrict<'a>(
        &self,
        network: &'a Network,
        nomination: &'a Nomination,
        conditions: &'a SimulationConditions,
    ) -> (
        Cow<'a, Network>,
        Cow<'a, Nomination>,
        Cow<'a, SimulationConditions>,
    ) {
        if self.out_of_service.is_empty() {
            return (
                Cow::Borrowed(network),
                Cow::Borrowed(nomination),
                Cow::Borrowed(conditions),
            );
        }
        let omitted: BTreeSet<_> = self
            .out_of_service
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let mut network = network.clone();
        network.nodes.retain(|n| !omitted.contains(n.id.as_str()));
        network.elements.retain(|e| {
            let link = e.link();
            !omitted.contains(link.from.as_str()) && !omitted.contains(link.to.as_str())
        });
        for element in &mut network.elements {
            if let Element::CompressorStation { fuel_gas_node, .. } = element
                && fuel_gas_node
                    .as_deref()
                    .is_some_and(|id| omitted.contains(id))
            {
                // Only a stopped or bypassed station can remain without its fuel supply node.
                *fuel_gas_node = None;
            }
        }
        network
            .gas_sources
            .retain(|id, _| !omitted.contains(id.as_str()));
        let mut nomination = nomination.clone();
        nomination
            .boundaries
            .retain(|id, _| !omitted.contains(id.as_str()));
        let edges: BTreeSet<_> = network
            .elements
            .iter()
            .map(|e| e.link().id.as_str())
            .collect();
        let mut conditions = conditions.clone();
        conditions
            .pressure_pa_abs
            .retain(|id, _| !omitted.contains(id.as_str()));
        conditions
            .mass_injection_kg_s
            .retain(|id, _| !omitted.contains(id.as_str()));
        conditions
            .regulation
            .retain(|id, _| edges.contains(id.as_str()));
        conditions
            .stations
            .retain(|id, _| edges.contains(id.as_str()));
        conditions
            .bypass_directions
            .retain(|id, _| edges.contains(id.as_str()));
        conditions
            .closed_elements
            .retain(|id| edges.contains(id.as_str()));
        (
            Cow::Owned(network),
            Cow::Owned(nomination),
            Cow::Owned(conditions),
        )
    }
}

/// Nodes of the anchor's component and the stations in service whose fuel is drawn there.
/// The anchor covers the fuel burnt in its own component only: another live component
/// has its own pressure reference, which balances the fuel drawn inside it.
pub(crate) struct AnchorZone {
    // Read by the NLP and by the balance filter, both built with `nlp-ipopt` only.
    #[cfg_attr(not(feature = "nlp-ipopt"), allow(dead_code))]
    pub nodes: BTreeSet<String>,
    pub fuel_stations: BTreeSet<String>,
}

pub(crate) fn anchor_zone(
    network: &Network,
    anchor_id: &str,
    conditions: &SimulationConditions,
) -> Option<AnchorZone> {
    let effective = with_forced_closures(conditions);
    let indices = network.node_index();
    let anchor = *indices.get(anchor_id)?;
    let nodes: BTreeSet<String> = network
        .components(&indices, &effective.closed_elements)
        .into_iter()
        .find(|group| group.contains(&anchor))?
        .into_iter()
        .map(|i| network.nodes[i].id.clone())
        .collect();
    let fuel_stations = network
        .elements
        .iter()
        .filter_map(|element| {
            let Element::CompressorStation {
                link,
                fuel_gas_node,
                ..
            } = element
            else {
                return None;
            };
            let in_service = !effective.closed_elements.contains(&link.id)
                && matches!(
                    conditions.stations.get(&link.id),
                    Some(StationControl::InService(_))
                );
            let fuel = fuel_gas_node.as_deref().unwrap_or(&link.from);
            (in_service && nodes.contains(fuel)).then(|| link.id.clone())
        })
        .collect();
    Some(AnchorZone {
        nodes,
        fuel_stations,
    })
}
