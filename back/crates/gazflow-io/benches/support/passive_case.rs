//! Preparation and pressure-envelope preflight of passive timing fixtures.

use std::{collections::BTreeMap, fmt};

use gazflow_core::{
    network::{Element, Network, NodeKind, SimulationConditions},
    units::{MassFlow, Pressure},
};
use gazflow_io::{v2::gaslib, workspace};

/// Original synthetic timing scenario on the passive topology.
pub fn original_passive_case(name: &str) -> (Network, SimulationConditions) {
    let dir = workspace::data_dir();
    let mut network = gaslib::load_network(
        &dir.join(format!("{name}.net")),
        Some(&dir.join(format!("{name}.cs"))),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"))
    .network;
    // Keep passive physical geometry and remove all active links for this timing fixture.
    network.elements.retain(|element| {
        matches!(
            element,
            Element::Pipe { .. }
                | Element::ShortPipe { .. }
                | Element::Valve { .. }
                | Element::Resistor { .. }
        )
    });
    let node_index: BTreeMap<_, _> = network
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut adjacency = vec![vec![]; network.nodes.len()];
    for element in &network.elements {
        let link = element.link();
        let a = node_index[link.from.as_str()];
        let b = node_index[link.to.as_str()];
        adjacency[a].push(b);
        adjacency[b].push(a);
    }
    let mut visited = vec![false; network.nodes.len()];
    let mut conditions = SimulationConditions::default();
    for index in 0..network.nodes.len() {
        if std::mem::replace(&mut visited[index], true) {
            continue;
        }
        let mut stack = vec![index];
        let mut component = Vec::new();
        while let Some(node) = stack.pop() {
            component.push(node);
            for &next in &adjacency[node] {
                if !std::mem::replace(&mut visited[next], true) {
                    stack.push(next);
                }
            }
        }
        let priority = |&i: &usize| {
            let node = &network.nodes[i];
            (node.kind != NodeKind::Entry, node.id.as_str())
        };
        let anchor = *component.iter().min_by_key(|i| priority(i)).unwrap();
        conditions.pressure_pa_abs.insert(
            network.nodes[anchor].id.clone(),
            Pressure::from_bar_abs(60.0).unwrap(),
        );
        for node in component {
            let terminal = &network.nodes[node];
            if node != anchor && terminal.kind == NodeKind::Exit {
                conditions.mass_injection_kg_s.insert(
                    terminal.id.clone(),
                    MassFlow::from_kg_per_second(-0.02).unwrap(),
                );
            }
        }
    }
    (network, conditions)
}

/// A prescribed pressure conflicts with a declared envelope in a bounded benchmark.
#[derive(Debug)]
pub struct PressureBoundConflict<'a> {
    pub node: &'a str,
    pub prescribed: Pressure,
    pub bound: Pressure,
    pub is_maximum: bool,
}

impl fmt::Display for PressureBoundConflict<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let relation = if self.is_maximum {
            "above the maximum"
        } else {
            "below the minimum"
        };
        write!(
            out,
            "{}: prescribed pressure {} Pa is {relation} {} Pa",
            self.node,
            self.prescribed.pascals(),
            self.bound.pascals(),
        )
    }
}

impl std::error::Error for PressureBoundConflict<'_> {}

/// Reject contradictory prescribed pressures before starting a bounded benchmark.
pub fn check_prescribed_pressure_bounds<'a>(
    network: &'a Network,
    conditions: &SimulationConditions,
) -> Result<(), PressureBoundConflict<'a>> {
    for node in &network.nodes {
        let Some(&prescribed) = conditions.pressure_pa_abs.get(&node.id) else {
            continue;
        };
        let bounds = &node.pressure_bounds_pa_abs;
        for (limit, is_maximum) in [(bounds.min, false), (bounds.max, true)] {
            if let Some(bound) = limit
                && (if is_maximum {
                    prescribed > bound
                } else {
                    prescribed < bound
                })
            {
                return Err(PressureBoundConflict {
                    node: &node.id,
                    prescribed,
                    bound,
                    is_maximum,
                });
            }
        }
    }
    Ok(())
}
