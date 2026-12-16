//! Pipe network capacity relaxation, with a cut kept separate from hydraulic proof.
use std::collections::BTreeSet;

use serde::Serialize;

use super::circulation::{self, Arc, Circulation};
use crate::{
    network::{Element, Network, NetworkError, NodeKind},
    units::MassFlow,
};

#[derive(Debug, thiserror::Error)]
pub enum CapacityError {
    #[error(transparent)]
    Network(#[from] NetworkError),
    #[error("expected the declared single entry and exit, with interior junctions")]
    BoundaryKind,
    #[error("{0}: the pipe-only capacity graph cannot represent this equipment")]
    UnsupportedEquipment(String),
    #[error("{0}: unknown out-of-service pipe")]
    UnknownOutage(String),
    #[error("capacity graph exceeds the supported numerical range")]
    Arithmetic,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CutOwner {
    Pipe { id: String, forward: bool },
    Entry { id: String },
    Exit { id: String },
}

#[derive(Debug, Serialize)]
pub struct CutMember {
    pub owner: CutOwner,
    pub capacity_kg_s: f64,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GraphCapacity {
    Bounded {
        upper_kg_s: f64,
        cut: Vec<CutMember>,
    },
    Unbounded,
}

impl GraphCapacity {
    /// An upper bound from pipe and boundary mass-flow limits, without pressure.
    pub fn upper_kg_s(&self) -> Option<f64> {
        match self {
            Self::Bounded { upper_kg_s, .. } => Some(*upper_kg_s),
            Self::Unbounded => None,
        }
    }
}

/// Relax hydraulic equations and retain the directional upper flow of each pipe.
/// Missing bounds are unbounded in the corresponding direction. Interior junctions
/// have zero net injection. A present entry/exit capacity is part of the cut.
pub fn pipe_capacity(
    network: &Network,
    entry: &str,
    exit: &str,
    unavailable: &BTreeSet<String>,
) -> Result<GraphCapacity, CapacityError> {
    network.validate_fields()?;
    let nodes = network.node_index();
    let boundary = |id: &str, required| {
        nodes
            .get(id)
            .copied()
            .filter(|&i| network.nodes[i].kind == required)
            .ok_or(CapacityError::BoundaryKind)
    };
    let entry = boundary(entry, NodeKind::Entry)?;
    let exit = boundary(exit, NodeKind::Exit)?;
    if network
        .nodes
        .iter()
        .enumerate()
        .any(|(i, node)| i != entry && i != exit && node.kind != NodeKind::Interior)
    {
        return Err(CapacityError::BoundaryKind);
    }

    let source = network.nodes.len();
    let sink = source + 1;
    let mut arcs = Vec::new();
    let mut owners = Vec::new();
    let mut add = |from, to, upper, owner| {
        arcs.push(Arc {
            from,
            to,
            lower: 0.0,
            upper,
        });
        owners.push(owner);
    };
    let mut matched = 0;
    for element in &network.elements {
        let link = element.link();
        if !matches!(element, Element::Pipe { .. } | Element::ShortPipe { .. }) {
            return Err(CapacityError::UnsupportedEquipment(link.id.clone()));
        }
        if unavailable.contains(&link.id) {
            matched += 1;
            continue;
        }
        let from = nodes[link.from.as_str()];
        let to = nodes[link.to.as_str()];
        let bounds = link.mass_flow_bounds_kg_s;
        add(
            from,
            to,
            forward(bounds.max),
            CutOwner::Pipe {
                id: link.id.clone(),
                forward: true,
            },
        );
        add(
            to,
            from,
            backward(bounds.min),
            CutOwner::Pipe {
                id: link.id.clone(),
                forward: false,
            },
        );
    }
    if unavailable.len() != matched {
        let id = unavailable
            .iter()
            .find(|id| {
                !network
                    .elements
                    .iter()
                    .any(|element| &element.link().id == *id)
            })
            .expect("one unavailable pipe is undeclared");
        return Err(CapacityError::UnknownOutage(id.clone()));
    }
    let entry_node = &network.nodes[entry];
    let exit_node = &network.nodes[exit];
    add(
        source,
        entry,
        forward(entry_node.mass_flow_bounds_kg_s.max),
        CutOwner::Entry {
            id: entry_node.id.clone(),
        },
    );
    add(
        exit,
        sink,
        backward(exit_node.mass_flow_bounds_kg_s.min),
        CutOwner::Exit {
            id: exit_node.id.clone(),
        },
    );

    // A cut with finite capacity cannot exceed the sum of all finite arcs.
    // Probe beyond that sum so feasibility detects an all-unbounded route.
    let finite_sum = arcs
        .iter()
        .filter(|arc| arc.upper.is_finite())
        .map(|arc| arc.upper)
        .sum::<f64>();
    let probe = 2.0 * finite_sum.max(1.0);
    if !probe.is_finite() {
        return Err(CapacityError::Arithmetic);
    }
    arcs.push(Arc {
        from: sink,
        to: source,
        lower: probe,
        upper: probe,
    });
    match circulation::solve(sink + 1, &arcs).ok_or(CapacityError::Arithmetic)? {
        Circulation::Feasible(flows) if flows.last() == Some(&probe) => {
            Ok(GraphCapacity::Unbounded)
        }
        Circulation::Feasible(_) => Err(CapacityError::Arithmetic),
        Circulation::Infeasible(found) => {
            debug_assert!(found.required > found.carried);
            let cut: Vec<_> = arcs
                .iter()
                .zip(owners)
                .filter(|(arc, _)| {
                    arc.upper > 0.0 && found.reachable[arc.from] && !found.reachable[arc.to]
                })
                .map(|(arc, owner)| CutMember {
                    owner,
                    capacity_kg_s: arc.upper,
                })
                .collect();
            let upper_kg_s = cut.iter().map(|member| member.capacity_kg_s).sum::<f64>();
            if !upper_kg_s.is_finite() {
                return Err(CapacityError::Arithmetic);
            }
            Ok(GraphCapacity::Bounded { upper_kg_s, cut })
        }
    }
}

fn forward(bound: Option<MassFlow>) -> f64 {
    bound.map_or(f64::INFINITY, |rate| rate.kg_per_second().max(0.0))
}

fn backward(bound: Option<MassFlow>) -> f64 {
    bound.map_or(f64::INFINITY, |rate| (-rate.kg_per_second()).max(0.0))
}
