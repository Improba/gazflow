//! Origin tracers and delivery accounting use the same material fronts as the gas.
use std::collections::{BTreeMap, btree_map::Entry};

use serde::{Deserialize, Serialize};

use crate::{
    gas::composition::{Component, Composition},
    quality::delivery::{
        DeliveryAudit, DeliveryAuditInput, DeliveryBasis, DeliveryMeasurement, GrossEnergyBalance,
        HydrogenObservation, OriginMass, QualityRange, SourceMassBalance,
    },
};

use super::{BatchColumn, End, FluxPlan, TransportBalance, mixing};

type Shares = Box<[f64]>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AuditState {
    pub input: DeliveryAuditInput,
    basis: DeliveryBasis,
    node_origins: BTreeMap<String, Shares>,
    pub cumulative: Option<DeliveryAudit>,
}

impl AuditState {
    pub fn new(
        input: DeliveryAuditInput,
        basis: DeliveryBasis,
        nodes: &BTreeMap<String, Composition>,
    ) -> Self {
        let stock = pure_origin(1 + input.injection_nodes.len(), 0);
        Self {
            input,
            basis,
            node_origins: nodes.keys().map(|id| (id.clone(), stock.clone())).collect(),
            cumulative: None,
        }
    }

    pub fn initial_origin(&self) -> Shares {
        pure_origin(1 + self.input.injection_nodes.len(), 0)
    }

    pub fn validate(
        &self,
        nodes: &BTreeMap<String, Composition>,
        columns: &BTreeMap<String, BatchColumn>,
    ) -> Result<(), String> {
        let len = 1 + self.input.injection_nodes.len();
        if !self.basis.valid_reference()
            || self.node_origins.keys().ne(nodes.keys())
            || !self.node_origins.values().all(|shares| valid(shares, len))
            || columns
                .values()
                .flat_map(BatchColumn::parcels)
                .any(|parcel| {
                    !parcel
                        .origins
                        .as_ref()
                        .is_some_and(|shares| valid(shares, len))
                })
        {
            return Err("checkpoint is missing valid delivery origin shares".into());
        }
        Ok(())
    }

    pub fn commit(&mut self, interval: FinishedAudit) -> DeliveryAudit {
        self.node_origins = interval.node_origins;
        let report = interval.report;
        match &mut self.cumulative {
            Some(total) => total.append(report.clone()),
            None => self.cumulative = Some(report.clone()),
        }
        report
    }
}

fn pure_origin(len: usize, slot: usize) -> Shares {
    let mut shares = vec![0.0; len].into_boxed_slice();
    shares[slot] = 1.0;
    shares
}

fn valid(shares: &[f64], len: usize) -> bool {
    shares.len() == len
        && shares.iter().all(|&x| (0.0..=1.0).contains(&x))
        && (shares.iter().sum::<f64>() - 1.0).abs() <= 1e-10
}

fn add(target: &mut [f64], input: &[f64], weight: f64) {
    for (out, fraction) in target.iter_mut().zip(input) {
        *out += fraction * weight;
    }
}

fn inventory(columns: &BTreeMap<String, BatchColumn>, len: usize) -> Vec<f64> {
    let mut stock = vec![0.0; len];
    for parcel in columns.values().flat_map(BatchColumn::parcels) {
        add(
            &mut stock,
            parcel.origins.as_ref().expect("validated origins"),
            parcel.mass_kg,
        );
    }
    stock
}

pub(super) struct FinishedAudit {
    pub report: DeliveryAudit,
    node_origins: BTreeMap<String, Shares>,
}

pub(super) struct AuditRun<'a> {
    input: &'a DeliveryAuditInput,
    basis: DeliveryBasis,
    incoming_slot: Vec<Option<usize>>,
    origins: Vec<Shares>,
    initial: Vec<f64>,
    injected: Vec<f64>,
    withdrawn: Vec<f64>,
    fuel: Vec<f64>,
    mixing: BTreeMap<String, HydrogenObservation>,
    deliveries: BTreeMap<String, DeliveryMeasurement>,
}

impl<'a> AuditRun<'a> {
    pub fn new(
        state: &'a AuditState,
        columns: &BTreeMap<String, BatchColumn>,
        plan: &FluxPlan<'_>,
    ) -> Result<Self, String> {
        let slots: BTreeMap<_, _> = state
            .input
            .injection_nodes
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i + 1))
            .collect();
        let len = slots.len() + 1;
        let mut incoming_slot = vec![None; plan.node_ids.len()];
        for (i, q) in plan.external.iter().enumerate() {
            if *q > 0.0 {
                let id = plan.node_ids[i];
                incoming_slot[i] = Some(*slots.get(id).ok_or_else(|| {
                    format!("{id}: external injection origin not declared for delivery audit")
                })?);
            }
        }
        Ok(Self {
            input: &state.input,
            basis: state.basis,
            incoming_slot,
            origins: plan
                .node_ids
                .iter()
                .map(|id| state.node_origins[*id].clone())
                .collect(),
            initial: inventory(columns, len),
            injected: vec![0.0; len],
            withdrawn: vec![0.0; len],
            fuel: vec![0.0; len],
            mixing: BTreeMap::new(),
            deliveries: BTreeMap::new(),
        })
    }

    pub fn mix(
        &mut self,
        plan: &FluxPlan<'_>,
        columns: &BTreeMap<String, BatchColumn>,
    ) -> Result<(), String> {
        let len = self.initial.len();
        let mut known = vec![vec![0.0; len].into_boxed_slice(); plan.node_ids.len()];
        for (i, slot) in self.incoming_slot.iter().enumerate() {
            if let Some(slot) = slot {
                known[i][*slot] = plan.external[i];
            }
        }
        for pipe in &plan.pipes {
            for (i, end) in [End::Left, End::Right].into_iter().enumerate() {
                let rate = pipe.out_of_pipe[i];
                if rate > 0.0 {
                    let parcel = columns[pipe.id]
                        .at(end)
                        .and_then(|parcel| parcel.origins.as_ref())
                        .ok_or_else(|| {
                            format!("{}: missing gas provenance at flowing pipe port", pipe.id)
                        })?;
                    add(&mut known[pipe.nodes[i]], parcel, rate);
                }
            }
        }
        let (mut mixed, reached) = mixing::mix_fields(
            &plan.node_ids,
            &plan.direct,
            &plan.incoming,
            &plan.outgoing,
            &known,
            |i| self.origins[i].clone(),
            plan.negligible_kg_s,
        )?;
        for (i, (fractions, reached)) in mixed.iter_mut().zip(reached).enumerate() {
            if !reached {
                continue;
            }
            if fractions
                .iter()
                .any(|x| !(-1e-12..=1.0 + 1e-10).contains(x))
            {
                return Err(format!(
                    "{}: invalid solved injection origin shares",
                    plan.node_ids[i]
                ));
            }
            let sum: f64 = fractions.iter().map(|x| x.max(0.0)).sum();
            if (sum - 1.0).abs() > 1e-10 {
                return Err(format!(
                    "{}: injection origin shares do not close",
                    plan.node_ids[i]
                ));
            }
            for share in fractions.iter_mut() {
                *share = share.max(0.0) / sum;
            }
        }
        self.origins = mixed;
        Ok(())
    }

    pub fn origins(&self, node: usize) -> Shares {
        self.origins[node].clone()
    }

    fn origin_mass(&self, masses: &[f64]) -> OriginMass {
        OriginMass {
            initial_stock_kg: masses[0],
            source_kg: self
                .input
                .injection_nodes
                .iter()
                .cloned()
                .zip(masses[1..].iter().copied())
                .collect(),
        }
    }

    pub fn observe(&mut self, plan: &FluxPlan<'_>, nodes: &[Composition], seconds: f64) {
        for (i, id) in plan.node_ids.iter().enumerate() {
            let composition = &nodes[i];
            let fraction = composition.fraction(Component::Hydrogen);
            if let Some(limits) = self
                .input
                .mixing_nodes
                .get(*id)
                .filter(|_| plan.incoming[i] > plan.negligible_kg_s)
            {
                let next = HydrogenObservation::new(limits, fraction, seconds);
                match self.mixing.entry((*id).into()) {
                    Entry::Occupied(mut entry) => entry.get_mut().append(next),
                    Entry::Vacant(entry) => {
                        entry.insert(next);
                    }
                }
            }
            let q = plan.external[i];
            if let Some(slot) = self.incoming_slot[i] {
                self.injected[slot] += q * seconds;
            } else if q < 0.0 {
                let mass_kg = -q * seconds;
                add(&mut self.withdrawn, &self.origins[i], mass_kg);
                if let Some(limits) = self.input.delivery_nodes.get(*id) {
                    let calorific = self.basis.properties(composition);
                    let origin = self.origins[i]
                        .iter()
                        .map(|share| share * mass_kg)
                        .collect::<Vec<_>>();
                    let next = DeliveryMeasurement {
                        mass_kg,
                        component_moles: plan
                            .constituents
                            .concentrations_mol_kg(composition)
                            .map(|concentration| concentration * mass_kg),
                        gross_energy_j: mass_kg * calorific.gross_j_kg,
                        gross_calorific_value_j_kg: calorific.gross_j_kg,
                        reference_volume_m3: calorific
                            .volume
                            .map(|volume| mass_kg / volume.density_kg_m3),
                        gross_wobbe_j_m3: calorific
                            .volume
                            .map(|volume| QualityRange::point(volume.gross_wobbe_j_m3)),
                        origin_mass_kg: self.origin_mass(&origin),
                        hydrogen: HydrogenObservation::new(limits, fraction, seconds),
                    };
                    match self.deliveries.entry((*id).into()) {
                        Entry::Occupied(mut entry) => entry.get_mut().append(next),
                        Entry::Vacant(entry) => {
                            entry.insert(next);
                        }
                    }
                }
            }
        }
        for &(node, rate) in &plan.fuel {
            add(&mut self.fuel, &self.origins[node], rate * seconds);
        }
    }

    pub fn finish(
        self,
        plan: &FluxPlan<'_>,
        columns: &BTreeMap<String, BatchColumn>,
        balance: &TransportBalance,
        duration_s: f64,
        hydraulic_mass_defect: f64,
    ) -> Result<FinishedAudit, String> {
        let mut source_mass_balance = SourceMassBalance {
            initial: self.origin_mass(&self.initial),
            final_stock: self.origin_mass(&inventory(columns, self.initial.len())),
            injected: self.origin_mass(&self.injected),
            withdrawn: self.origin_mass(&self.withdrawn),
            fuel: self.origin_mass(&self.fuel),
            max_absolute_residual_kg: 0.0,
        };
        source_mass_balance.update_residual();
        let scale = balance
            .initial_mass_kg
            .max(balance.final_mass_kg)
            .max(balance.injected_mass_kg + balance.withdrawn_mass_kg + balance.fuel_mass_kg);
        let tolerance = hydraulic_mass_defect + super::COMPONENT_BALANCE_TOLERANCE * scale;
        if !(source_mass_balance.max_absolute_residual_kg <= tolerance && tolerance.is_finite()) {
            return Err(format!(
                "injection source mass ledger does not close: {} kg",
                source_mass_balance.max_absolute_residual_kg
            ));
        }
        Ok(FinishedAudit {
            node_origins: plan
                .node_ids
                .iter()
                .map(|&id| id.to_owned())
                .zip(self.origins)
                .collect(),
            report: DeliveryAudit {
                basis: self.basis,
                duration_s,
                mixing: self.mixing,
                deliveries: self.deliveries,
                source_mass_balance,
                gross_energy_balance: GrossEnergyBalance {
                    initial_j: self.basis.energy(&balance.initial_moles)?,
                    final_j: self.basis.energy(&balance.final_moles)?,
                    injected_j: self.basis.energy(&balance.injected_moles)?,
                    withdrawn_j: self.basis.energy(&balance.withdrawn_moles)?,
                    fuel_j: self.basis.energy(&balance.fuel_moles)?,
                },
            },
        })
    }
}
