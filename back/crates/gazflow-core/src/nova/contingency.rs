//! Single-component availability studies. Each evaluation owns the changed data.
use super::{
    capacity::Verdict,
    enumerate::Alternative,
    proof::{PhysicalProof, ProofKind, prove_with_fuel},
    verify::{FuelAllowance, Nomination},
};
use crate::{
    network::{Bounds, Element, Network, NodeKind, SimulationConditions, StationControl},
    units::MassFlow,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Outage {
    Pipe { id: String },
    Valve { id: String },
    Regulator { id: String },
    Station { id: String },
    Machine { station_id: String, id: String },
    Entry { id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    FixedControls,
    AdjustableControls,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", content = "evidence", rename_all = "snake_case")]
pub enum Outcome {
    Isolated(PhysicalProof),
    Evaluated(Verdict),
    Invalid(String),
}

#[derive(Debug, Serialize)]
pub struct CaseResult {
    pub outage: Outage,
    pub mode: ControlMode,
    pub outcome: Outcome,
    pub islands: Vec<Vec<String>>,
}

pub fn catalogue(net: &Network) -> Vec<Outage> {
    let mut cases = Vec::new();
    for e in &net.elements {
        let id = e.link().id.clone();
        let kind = match e {
            Element::Pipe { .. } | Element::ShortPipe { .. } => Outage::Pipe { id },
            Element::Valve { .. } | Element::CheckValve { .. } | Element::CvValve { .. } => {
                Outage::Valve { id }
            }
            Element::Regulator { .. } => Outage::Regulator { id },
            Element::CompressorStation { equipment, .. } => {
                if let Some(eq) = equipment {
                    cases.extend(eq.compressors.iter().map(|m| Outage::Machine {
                        station_id: id.clone(),
                        id: m.id.clone(),
                    }));
                }
                Outage::Station { id }
            }
            Element::Resistor { .. } => continue,
        };
        cases.push(kind);
    }
    cases.extend(
        net.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Entry)
            .map(|n| Outage::Entry { id: n.id.clone() }),
    );
    cases.sort();
    cases
}

/// Edges that are physically unavailable are removed from the optimization network. This
/// prevents a free valve, machine, or compressor command from restoring failed equipment.
pub struct OutageStudy {
    pub network: Network,
    pub nomination: Nomination,
    pub conditions: SimulationConditions,
    /// When the original pressure boundary is lost the caller may explicitly designate a
    /// substitute and its pressure. An unspecified replacement remains a visible diagnostic.
    pub anchor_unavailable: bool,
    unavailable_edges: BTreeSet<String>,
}

/// Build the independent topology and commands for one explicit outage.
pub fn prepare(
    network: &Network,
    n: &Nomination,
    c: &SimulationConditions,
    outage: &Outage,
) -> Result<OutageStudy, String> {
    let mut net = network.clone();
    let mut nomination = n.clone();
    let mut conditions = c.clone();
    let mut unavailable_edges = BTreeSet::new();
    let mut anchor_unavailable = false;
    match outage {
        Outage::Entry { id } => {
            if !net
                .nodes
                .iter()
                .any(|node| node.id == *id && node.kind == NodeKind::Entry)
            {
                return Err(format!("unknown entry {id}"));
            }
            let zero = MassFlow::from_kg_per_second(0.).expect("zero mass flow");
            if let Some(b) = nomination.boundaries.get_mut(id) {
                b.injection_kg_s = Bounds {
                    min: Some(zero),
                    max: Some(zero),
                };
            }
            anchor_unavailable = &nomination.anchor_id == id;
            conditions.pressure_pa_abs.remove(id);
            conditions.mass_injection_kg_s.remove(id);
            let node = net
                .nodes
                .iter_mut()
                .find(|node| node.id == *id)
                .expect("known entry");
            node.mass_flow_bounds_kg_s = Bounds {
                min: Some(zero),
                max: Some(zero),
            };
        }
        Outage::Machine { station_id, id } => {
            let Some(Element::CompressorStation {
                equipment: Some(eq),
                ..
            }) = net.elements.iter_mut().find(|e| e.link().id == *station_id)
            else {
                return Err(format!("unknown or unspecified station {station_id}"));
            };
            if !eq.compressors.iter().any(|m| m.id == *id) {
                return Err(format!("unknown machine {station_id}/{id}"));
            }
            eq.compressors.retain(|m| m.id != *id);
            // A configuration is a declared allowable machine combination. Removing a unit
            // does not implicitly authorize a new combination of its remaining machines.
            eq.configurations.retain(|cfg| {
                !cfg.stages
                    .iter()
                    .flat_map(|s| &s.parallel_units)
                    .any(|unit| unit.compressor_id == *id)
            });
            if let Some(StationControl::InService(service)) = conditions.stations.get(station_id)
                && !eq
                    .configurations
                    .iter()
                    .any(|cfg| cfg.id == service.configuration_id)
            {
                conditions
                    .stations
                    .insert(station_id.clone(), StationControl::Stopped);
            }
        }
        Outage::Pipe { id }
        | Outage::Valve { id }
        | Outage::Regulator { id }
        | Outage::Station { id } => {
            let index = net
                .elements
                .iter()
                .position(|e| e.link().id == *id)
                .ok_or_else(|| format!("unknown equipment {id}"))?;
            let element = &net.elements[index];
            let legal = matches!(
                (outage, element),
                (
                    Outage::Pipe { .. },
                    Element::Pipe { .. } | Element::ShortPipe { .. }
                ) | (
                    Outage::Valve { .. },
                    Element::Valve { .. } | Element::CheckValve { .. } | Element::CvValve { .. }
                ) | (Outage::Regulator { .. }, Element::Regulator { .. })
                    | (Outage::Station { .. }, Element::CompressorStation { .. })
            );
            if !legal {
                return Err(format!("outage kind differs from equipment {id}"));
            }
            unavailable_edges.insert(id.clone());
            net.elements.remove(index);
            conditions.closed_elements.remove(id);
            conditions.regulation.remove(id);
            conditions.stations.remove(id);
            conditions.bypass_directions.remove(id);
        }
    }
    Ok(OutageStudy {
        network: net,
        nomination,
        conditions,
        anchor_unavailable,
        unavailable_edges,
    })
}

/// The evaluator receives the control mode and an independent owned scenario for each outage.
/// Rayon indexed iteration preserves the order of the requested cases.
pub fn run(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    requests: &[Outage],
    mode: ControlMode,
    mass_tolerance_kg_s: f64,
    evaluate: impl Fn(ControlMode, OutageStudy) -> Verdict + Sync,
) -> Vec<CaseResult> {
    run_with_fuel(network, nomination, conditions, requests, mode, (mass_tolerance_kg_s, FuelAllowance::Fixed), evaluate)
}

/// Evaluate an outage with the same fuel policy for the structural check and the supplied solve.
pub fn run_with_fuel(
    network: &Network,
    nomination: &Nomination,
    conditions: &SimulationConditions,
    requests: &[Outage],
    mode: ControlMode,
    (mass_tolerance_kg_s, allowance): (f64, FuelAllowance),
    evaluate: impl Fn(ControlMode, OutageStudy) -> Verdict + Sync,
) -> Vec<CaseResult> {
    requests
        .par_iter()
        .map(|outage| {
            let (islands, outcome) = match prepare(network, nomination, conditions, outage) {
                Err(error) => (Vec::new(), Outcome::Invalid(error)),
                Ok(study) => {
                    let closed = study.closed_in_mode(mode);
                    let islands = study.islands_with(&closed);
                    let mut unavailable = study.unavailable_edges.clone();
                    unavailable.extend(closed);
                    let outcome = match prove_with_fuel(
                        network,
                        &study.nomination,
                        &unavailable,
                        mass_tolerance_kg_s,
                        allowance,
                    ) {
                        Some(proof) if proof.kind() == ProofKind::DisconnectedExit => {
                            Outcome::Isolated(proof)
                        }
                        Some(proof) => Outcome::Evaluated(Verdict::Infeasible(proof)),
                        None => Outcome::Evaluated(evaluate(mode, study)),
                    };
                    (islands, outcome)
                }
            };
            CaseResult {
                outage: outage.clone(),
                mode,
                outcome,
                islands,
            }
        })
        .collect()
}

/// Alternatives of a study restricted to the equipment still present after an outage.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RestrictedAlternatives {
    pub groups: BTreeMap<String, Vec<Alternative>>,
    /// One line per removed choice, in deterministic order.
    pub dropped: Vec<String>,
}

impl OutageStudy {
    /// The decision groups of the study minus every switch on equipment removed by the outage:
    /// an alternative that only named the failed equipment is dropped, one that also names
    /// available equipment keeps its other switches, and an empty group disappears. Without
    /// this the enumeration rejects the whole case as incompatible before examining anything.
    /// The state of the failed equipment is no longer a decision, so the restriction cannot
    /// admit a verdict the full study would refuse.
    pub fn restrict_alternatives(
        &self,
        groups: &BTreeMap<String, Vec<Alternative>>,
    ) -> RestrictedAlternatives {
        let mut restricted = RestrictedAlternatives::default();
        for (group, alternatives) in groups {
            let mut kept = Vec::with_capacity(alternatives.len());
            for alternative in alternatives {
                let removed: Vec<_> = alternative
                    .switches
                    .keys()
                    .filter(|id| self.unavailable_edges.contains(*id))
                    .collect();
                if removed.is_empty() {
                    kept.push(alternative.clone());
                    continue;
                }
                let switches: BTreeMap<_, _> = alternative
                    .switches
                    .iter()
                    .filter(|(id, _)| !self.unavailable_edges.contains(*id))
                    .map(|(id, switch)| (id.clone(), switch.clone()))
                    .collect();
                restricted.dropped.push(format!(
                    "{group}/{}: {} unavailable{}",
                    alternative.id,
                    removed
                        .iter()
                        .map(|id| id.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    if switches.is_empty() {
                        ", alternative removed"
                    } else {
                        ", remaining switches kept"
                    }
                ));
                if !switches.is_empty() {
                    kept.push(Alternative {
                        id: alternative.id.clone(),
                        switches,
                    });
                }
            }
            if !kept.is_empty() {
                restricted.groups.insert(group.clone(), kept);
            }
        }
        restricted
    }

    fn closed_in_mode(&self, mode: ControlMode) -> BTreeSet<String> {
        if mode == ControlMode::AdjustableControls {
            return BTreeSet::new();
        }
        let mut closed = self.conditions.closed_elements.clone();
        closed.extend(
            self.conditions
                .stations
                .iter()
                .filter(|(_, command)| matches!(command, StationControl::Stopped))
                .map(|(id, _)| id.clone()),
        );
        closed.extend(
            self.conditions
                .regulation
                .iter()
                .filter(|(_, command)| {
                    matches!(
                        command,
                        crate::network::RegulationControl::ForcedClosed
                            | crate::network::RegulationControl::EffectiveCv { cv: 0. }
                    )
                })
                .map(|(id, _)| id.clone()),
        );
        closed
    }

    fn islands_with(&self, closed: &BTreeSet<String>) -> Vec<Vec<String>> {
        let index = self.network.node_index();
        let mut islands: Vec<_> = self
            .network
            .components(&index, closed)
            .into_iter()
            .map(|nodes| {
                let mut ids: Vec<_> = nodes
                    .into_iter()
                    .map(|n| self.network.nodes[n].id.clone())
                    .collect();
                ids.sort_unstable();
                ids
            })
            .collect();
        islands.sort_unstable();
        islands
    }

    /// The connected node sets after removing the failed equipment and, in fixed mode, the
    /// equipment declared closed. The result includes every node, including singletons.
    pub fn islands(&self, mode: ControlMode) -> Vec<Vec<String>> {
        self.islands_with(&self.closed_in_mode(mode))
    }

    /// A replacement pressure reference is supplied by the study owner if the nominated
    /// anchor fails. Its former injection is made free and checked against its nomination.
    pub fn replace_unavailable_anchor(
        &mut self,
        id: &str,
        pressure: crate::units::Pressure,
    ) -> Result<(), String> {
        if !self.anchor_unavailable
            || !self.nomination.boundaries.contains_key(id)
            || id == self.nomination.anchor_id
            || !self
                .network
                .nodes
                .iter()
                .any(|n| n.id == id && n.kind != NodeKind::Interior)
        {
            return Err(format!("invalid replacement pressure boundary {id}"));
        }
        self.nomination.anchor_id = id.to_owned();
        self.conditions.pressure_pa_abs.clear();
        self.conditions.pressure_pa_abs.insert(id.into(), pressure);
        self.conditions.mass_injection_kg_s.remove(id);
        self.anchor_unavailable = false;
        Ok(())
    }

    /// Fixed controls use the stationary simulator followed by the same independent bounds
    /// verifier as an optimized point. Only a verified point can qualify the outage.
    pub fn fixed_verdict(
        &self,
        config: &crate::steady::SteadyConfig<'_>,
        stamp: crate::result::ModelStamp,
        tolerance: super::verify::Tolerance,
    ) -> Verdict {
        self.fixed_verdict_with_warm_start(config, stamp, tolerance, None)
    }

    /// Reuses a neighboring state for the primary solve of a fixed-control outage.
    /// The independent replay still starts from the candidate it verifies.
    pub fn fixed_verdict_with_warm_start(
        &self,
        config: &crate::steady::SteadyConfig<'_>,
        stamp: crate::result::ModelStamp,
        tolerance: super::verify::Tolerance,
        warm: Option<&crate::steady::WarmStart>,
    ) -> Verdict {
        use super::{
            capacity::SearchFailure,
            verify::{Reject, verify},
        };
        if self.anchor_unavailable {
            return Verdict::NotFound(Box::new(SearchFailure::from_reason(
                "pressure boundary unavailable; explicit replacement required",
            )));
        }
        let result =
            crate::steady::solve(&self.network, &self.conditions, config, warm, stamp.clone())
                .map_err(|e| Reject::Simulation(Box::new(e)))
                .and_then(|state| {
                    verify(
                        &self.network,
                        &self.nomination,
                        &self.conditions,
                        &crate::steady::WarmStart::from(state.values()),
                        config,
                        stamp,
                        tolerance,
                    )
                });
        match result {
            Ok(witness) => Verdict::Feasible(Box::new(witness)),
            Err(reject) => Verdict::NotFound(Box::new(SearchFailure::from_replay(reject))),
        }
    }
}
