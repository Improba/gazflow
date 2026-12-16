//! Sparse command rows for pressure-controlled compressor stations in parallel.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    elements::station::law::{Sharing, StationReport},
    network::Network,
    steady::StationLoadSharing,
};

use super::{Cell, Evaluation, Law};

pub(super) struct StationSharing {
    members: Vec<Member>,
}

struct Member {
    cell: usize,
    station: usize,
    flow: usize,
    weight: f64,
    slots: Vec<usize>,
}

pub(super) fn normalized_weights(weights: &[f64]) -> impl Iterator<Item = f64> + '_ {
    let largest = weights.iter().copied().fold(0.0, f64::max);
    let sum: f64 = weights.iter().map(|w| w / largest).sum();
    weights.iter().map(move |w| (w / largest) / sum)
}

impl StationSharing {
    pub fn prepare(
        group: Vec<(usize, f64)>,
        cells: &[Cell],
        cell_by_element: &BTreeMap<usize, usize>,
        pressure_count: usize,
    ) -> Self {
        let members = group
            .into_iter()
            .map(|(element, weight)| {
                let cell = cell_by_element[&element];
                let Law::Station(station) = &cells[cell].law else {
                    unreachable!("only stations share this command");
                };
                Member {
                    cell,
                    station: station.index,
                    flow: pressure_count + cell,
                    weight,
                    slots: Vec::new(),
                }
            })
            .collect();
        Self { members }
    }

    pub fn add_dependencies(&self, rows: &mut [BTreeSet<usize>]) {
        for member in &self.members {
            rows[member.flow].extend(self.members.iter().map(|other| other.flow));
        }
    }

    pub fn bind_slots(&mut self, slot: &impl Fn(usize, usize) -> usize) {
        let flows: Vec<_> = self.members.iter().map(|m| m.flow).collect();
        for member in &mut self.members {
            member.slots = flows.iter().map(|&flow| slot(member.flow, flow)).collect();
        }
    }

    pub fn assemble(
        &self,
        cells: &[Cell],
        state: &[f64],
        derivatives: bool,
        output: &mut Evaluation,
    ) {
        let mode = |m: &Member| output.station[m.station].sharing;
        let mut participating: Vec<_> = self
            .members
            .iter()
            .enumerate()
            .filter(|(_, m)| mode(m) == Sharing::Target)
            .collect();
        if participating.is_empty() {
            return;
        }
        // Keep a pressure row as the leader. A capacity and a pressure target can both
        // vanish at a split that overloads one member relative to the requested shares.
        // Release a capacity row when the proposed share fits strictly below the cap.
        // Recompute shares after removing saturated members, whose own rows stay intact.
        let targets = participating.len();
        participating.extend(
            self.members
                .iter()
                .enumerate()
                .filter(|(_, m)| matches!(mode(m), Sharing::Capacity(_))),
        );
        while participating.len() > targets {
            let count = participating.len();
            let total: f64 = participating.iter().map(|(_, m)| state[m.flow]).sum();
            let weights: Vec<_> = participating.iter().map(|(_, m)| m.weight).collect();
            let mut fractions = normalized_weights(&weights);
            participating.retain(|(_, m)| {
                let requested = fractions.next().expect("one fraction per member") * total;
                match mode(m) {
                    Sharing::Capacity(cap) => requested > 0. && requested < cap,
                    _ => true,
                }
            });
            if participating.len() == count {
                break;
            }
        }
        if participating.len() < 2 {
            return;
        }
        let total: f64 = participating.iter().map(|(_, m)| state[m.flow]).sum();
        let weights: Vec<_> = participating.iter().map(|(_, m)| m.weight).collect();
        for (&(index, member), fraction) in participating
            .iter()
            .zip(normalized_weights(&weights))
            .skip(1)
        {
            output.residual[member.flow] = state[member.flow] - fraction * total;
            if derivatives {
                let Law::Station(station) = &cells[member.cell].law else {
                    unreachable!("only stations share this command");
                };
                for slot in station.command_slots() {
                    output.jacobian[slot] = 0.0;
                }
                for &(other, _) in &participating {
                    output.jacobian[member.slots[other]] = f64::from(other == index) - fraction;
                }
            }
        }
    }

    pub fn report(
        &self,
        network: &Network,
        cells: &[Cell],
        results: &BTreeMap<String, StationReport>,
    ) -> Option<StationLoadSharing> {
        let participating: Vec<_> = self
            .members
            .iter()
            .filter_map(|member| {
                let id = &network.elements[cells[member.cell].element].link().id;
                results[id].shares_load.then_some((id, member.weight))
            })
            .collect();
        if participating.len() < 2 {
            return None;
        }
        let weights: Vec<_> = participating.iter().map(|(_, weight)| *weight).collect();
        Some(StationLoadSharing {
            leader: participating[0].0.clone(),
            weights: participating
                .iter()
                .zip(normalized_weights(&weights))
                .map(|((id, _), fraction)| ((*id).clone(), fraction))
                .collect(),
        })
    }
}
