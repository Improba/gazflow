//! Sufficient certificates independent of a numerical search or a choice of operating point.
use super::verify::{FuelAllowance, Nomination};
use crate::network::{DriveKind, Element, Network, NodeKind};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProofKind {
    MassBalance,
    DisconnectedExit,
}

#[derive(Debug, Serialize)]
pub struct PhysicalProof {
    kind: ProofKind,
    objects: Vec<String>,
    reason: String,
}
impl PhysicalProof {
    pub fn kind(&self) -> ProofKind {
        self.kind
    }
    pub fn objects(&self) -> &[String] {
        &self.objects
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

/// Check only a structural relaxation: all available edges can pass flow in either direction
/// and all potentially positive nominated boundaries can supply gas. Closing extra equipment at
/// one optimization trial must never be treated as a permanent outage of the study.
pub fn prove(
    network: &Network,
    n: &Nomination,
    unavailable_edges: &BTreeSet<String>,
    mass_tolerance_kg_s: f64,
) -> Option<PhysicalProof> {
    prove_with_fuel(
        network,
        n,
        unavailable_edges,
        mass_tolerance_kg_s,
        FuelAllowance::Fixed,
    )
}

pub(super) fn prove_with_fuel(
    network: &Network,
    n: &Nomination,
    unavailable_edges: &BTreeSet<String>,
    mass_tolerance_kg_s: f64,
    allowance: FuelAllowance,
) -> Option<PhysicalProof> {
    if !mass_tolerance_kg_s.is_finite()
        || mass_tolerance_kg_s <= 0.0
        || n.boundaries.is_empty()
        || network.validate_fields().is_err()
    {
        return None;
    }
    let mut adjacency: BTreeMap<&str, Vec<&str>> = network
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), Vec::new()))
        .collect();
    let mut removed = 0;
    for e in &network.elements {
        let l = e.link();
        if unavailable_edges.contains(&l.id) {
            removed += 1;
            continue;
        }
        adjacency.get_mut(l.from.as_str())?.push(&l.to);
        adjacency.get_mut(l.to.as_str())?.push(&l.from);
    }
    if removed != unavailable_edges.len() {
        return None;
    }
    let kinds: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node.kind))
        .collect();
    if !n.boundaries.contains_key(&n.anchor_id) {
        return None;
    }
    let may_use_fuel = network.elements.iter().any(|e| match e {
        Element::CompressorStation {
            link, equipment, ..
        } if !unavailable_edges.contains(&link.id) => equipment
            .as_ref()
            .is_none_or(|eq| eq.drives.iter().any(|d| d.kind != DriveKind::ElectricMotor)),
        _ => false,
    });
    let mut upper_injection = BTreeMap::new();
    let mut high = Some(0.);
    let mut low = Some(0.);
    let mut absolute_sum = 0.;
    for (id, boundary) in &n.boundaries {
        if *kinds.get(id.as_str())? == NodeKind::Interior {
            return None;
        }
        let b = boundary.injection_kg_s;
        if b.is_empty()
            || b.min
                .zip(b.max)
                .is_some_and(|(lo, hi)| lo.kg_per_second() > hi.kg_per_second())
        {
            return None;
        }
        if boundary
            .pressure_pa_abs
            .min
            .zip(boundary.pressure_pa_abs.max)
            .is_some_and(|(lo, hi)| lo.pascals() > hi.pascals())
        {
            return None;
        }
        let upper = b.max.map(|q| q.kg_per_second());
        if let Some(q) = upper {
            absolute_sum += q.abs();
        }
        let lower = b.min.map(|q| q.kg_per_second());
        if let Some(q) = lower {
            absolute_sum += q.abs();
        }
        low = low.zip(lower).map(|(prev, q)| prev + q);
        high = high.zip(upper).map(|(prev, q)| prev + q);
        let potentially_supplemented =
            allowance == FuelAllowance::AnchorCoversFuel && may_use_fuel && id == &n.anchor_id;
        upper_injection.insert(
            id.as_str(),
            if potentially_supplemented {
                None
            } else {
                upper
            },
        );
    }
    let mut seen = BTreeSet::new();
    let mut disconnected = vec![];
    for start in adjacency.keys().copied() {
        if !seen.insert(start) {
            continue;
        }
        let mut queue = VecDeque::from([start]);
        let mut sinks = vec![];
        let mut possible_source = false;
        let mut withdrawal = 0.;
        let mut count = 0;
        while let Some(node) = queue.pop_front() {
            if let Some(upper) = upper_injection.get(node) {
                count += 1;
                match upper {
                    None => possible_source = true,
                    Some(q) if *q > 0. => possible_source = true,
                    Some(q) if *q < 0. => {
                        sinks.push(node.to_owned());
                        withdrawal -= q;
                    }
                    _ => {}
                }
            }
            for next in adjacency.get(node)? {
                if seen.insert(next) {
                    queue.push_back(*next);
                }
            }
        }
        if !possible_source
            && withdrawal > count as f64 * (mass_tolerance_kg_s + 4. * f64::EPSILON * withdrawal)
        {
            disconnected.extend(sinks);
        }
    }
    if !disconnected.is_empty() {
        disconnected.sort();
        return Some(PhysicalProof {
            kind: ProofKind::DisconnectedExit,
            objects: disconnected,
            reason: "nominated withdrawal without a path to any potentially injecting boundary"
                .into(),
        });
    }
    // Even the largest allowed external injection must cover all withdrawals and nonnegative fuel.
    let count = n.boundaries.len() as f64;
    let tolerance = count * (mass_tolerance_kg_s + 4.0 * f64::EPSILON * absolute_sum);
    if let Some(upper) = high
        && upper.is_finite()
        && upper < -tolerance
    {
        return Some(PhysicalProof {
            kind: ProofKind::MassBalance,
            objects: n.boundaries.keys().cloned().collect(),
            reason: format!(
                "total maximum net injection {upper} kg/s below zero beyond {tolerance} kg/s"
            ),
        });
    }
    if let Some(lower) = low
        && !may_use_fuel
        && lower.is_finite()
        && lower > tolerance
    {
        return Some(PhysicalProof {
            kind: ProofKind::MassBalance,
            objects: n.boundaries.keys().cloned().collect(),
            reason: format!(
                "total minimum net injection {lower} kg/s exceeds zero beyond {tolerance} kg/s with no fuel consumer"
            ),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{network::Bounds, nova::verify::NominatedBoundary, units::MassFlow};
    use serde_json::json;

    #[test]
    fn the_possible_fuel_allowance_of_the_anchor_is_not_proved_disconnected() {
        let network: Network = serde_json::from_value(json!({
            "nodes": [
                {"id":"anchor", "kind":"entry", "elevation_m":0},
                {"id":"demand", "kind":"exit", "elevation_m":0},
                {"id":"fuel", "kind":"entry", "elevation_m":0},
                {"id":"delivered", "kind":"exit", "elevation_m":0}
            ],
            "edges": [
                {"id":"first", "kind":"short_pipe", "from":"anchor", "to":"demand"},
                {"id":"second", "kind":"compressor_station", "from":"fuel", "to":"delivered"}
            ]
        }))
        .unwrap();
        let nomination = Nomination {
            anchor_id: "anchor".into(),
            boundaries: [
                ("anchor", 0.0),
                ("demand", -1.0),
                ("fuel", 3.0),
                ("delivered", -2.0),
            ]
            .into_iter()
            .map(|(id, rate)| {
                let flow = Some(MassFlow::from_kg_per_second(rate).unwrap());
                (
                    id.to_owned(),
                    NominatedBoundary {
                        injection_kg_s: Bounds {
                            min: flow,
                            max: flow,
                        },
                        pressure_pa_abs: Bounds::default(),
                    },
                )
            })
            .collect(),
        };
        let absent = BTreeSet::new();
        assert_eq!(
            prove(&network, &nomination, &absent, 1e-6).unwrap().kind(),
            ProofKind::DisconnectedExit
        );
        assert!(
            prove_with_fuel(
                &network,
                &nomination,
                &absent,
                1e-6,
                FuelAllowance::AnchorCoversFuel
            )
            .is_none()
        );
    }
}
