//! Monetary allocation after integration, using the accepted C04 material ledger.
use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::quality::delivery::{
    DeliveryAudit, DeliveryAuditInput, DeliveryBasis, OriginMass,
};
use serde::{Deserialize, Serialize};

pub(crate) const JOULES_PER_MWH: f64 = 3.6e9;
const RELATIVE_TOLERANCE: f64 = 1e-8;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocationRule {
    SourceMassV1,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransportCostInput {
    pub rule: AllocationRule,
    pub opening_stock_eur_per_kg: f64,
    pub purchase_eur_per_kg: BTreeMap<String, f64>,
    pub loss_nodes: BTreeSet<String>,
    pub electricity_energy_j: f64,
    pub electricity_eur_per_mwh: f64,
    pub operating_cost_eur: f64,
}

impl TransportCostInput {
    pub(crate) fn validate(&self, audit: &DeliveryAuditInput) -> Result<(), String> {
        if !self.valid_values() {
            return Err("les quantités et prix doivent être finis et positifs ou nuls".into());
        }
        let priced: BTreeSet<_> = self.purchase_eur_per_kg.keys().cloned().collect();
        if priced != audit.injection_nodes {
            return Err("un prix distinct est requis pour chaque source suivie".into());
        }
        if self
            .loss_nodes
            .iter()
            .any(|id| !audit.delivery_nodes.contains_key(id))
        {
            return Err("chaque perte déclarée doit être à un point de retrait suivi".into());
        }
        Ok(())
    }

    fn valid_values(&self) -> bool {
        [
            self.opening_stock_eur_per_kg,
            self.electricity_energy_j,
            self.electricity_eur_per_mwh,
            self.operating_cost_eur,
        ]
        .into_iter()
        .chain(self.purchase_eur_per_kg.values().copied())
        .all(nonnegative)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostUnavailable {
    IncompleteHorizon,
    InvalidLedger,
    UnpricedSource,
    UnclassifiedWithdrawal,
    UnbalancedMass,
    NoAllocationBase,
    ArithmeticLimit,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TransportCost {
    Allocated {
        report: Box<CostReport>,
    },
    Unavailable {
        rule: AllocationRule,
        reason: CostUnavailable,
    },
}

#[derive(Debug, Serialize)]
pub struct CostReport {
    pub inputs: TransportCostInput,
    pub duration_s: f64,
    pub basis: DeliveryBasis,
    pub opening_stock: GasCost,
    pub purchases: GasCost,
    pub fuel: GasCost,
    pub losses: BTreeMap<String, GasCost>,
    pub electricity_eur: f64,
    pub shared_cost_eur: f64,
    pub allocation_mass_kg: f64,
    pub deliveries: BTreeMap<String, DeliveryCost>,
    pub closing_stock: Allocation,
    pub total_input_eur: f64,
    pub total_allocated_eur: f64,
    pub signed_residual_eur: f64,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GasCost {
    pub mass_kg: f64,
    pub gas_eur: f64,
}

#[derive(Debug, Serialize)]
pub struct Allocation {
    #[serde(flatten)]
    pub direct: GasCost,
    pub shared_eur: f64,
    pub total_eur: f64,
}

#[derive(Debug, Serialize)]
pub struct DeliveryCost {
    #[serde(flatten)]
    pub allocation: Allocation,
    pub gross_energy_j: f64,
    pub total_eur_per_mwh_gross: Option<f64>,
}

fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn tolerance(scale: f64) -> f64 {
    RELATIVE_TOLERANCE * scale.max(1.0)
}

impl GasCost {
    fn new(input: &TransportCostInput, mass: &OriginMass) -> Result<Self, CostUnavailable> {
        if !std::iter::once(mass.initial_stock_kg)
            .chain(mass.source_kg.values().copied())
            .all(nonnegative)
        {
            return Err(CostUnavailable::InvalidLedger);
        }
        let mut result = Self {
            mass_kg: mass.initial_stock_kg,
            gas_eur: mass.initial_stock_kg * input.opening_stock_eur_per_kg,
        };
        for (id, &mass) in &mass.source_kg {
            let price = input
                .purchase_eur_per_kg
                .get(id)
                .ok_or(CostUnavailable::UnpricedSource)?;
            result.mass_kg += mass;
            result.gas_eur += mass * price;
        }
        if nonnegative(result.mass_kg) && nonnegative(result.gas_eur) {
            Ok(result)
        } else {
            Err(CostUnavailable::ArithmeticLimit)
        }
    }

    fn allocate(self, shared_cost_eur: f64, allocation_mass_kg: f64) -> Allocation {
        let share = if allocation_mass_kg == 0.0 {
            0.0
        } else {
            self.mass_kg / allocation_mass_kg
        };
        let shared_eur = shared_cost_eur * share;
        Allocation {
            direct: self,
            shared_eur,
            total_eur: self.gas_eur + shared_eur,
        }
    }
}

impl TransportCostInput {
    /// Evaluate only a complete horizon. Physical integration retains its own status.
    pub fn evaluate(
        &self,
        audit: Option<&DeliveryAudit>,
        horizon_s: f64,
        converged: bool,
    ) -> TransportCost {
        let result = audit
            .filter(|audit| {
                converged
                    && horizon_s.is_finite()
                    && horizon_s > 0.0
                    && audit.duration_s > 0.0
                    && (audit.duration_s - horizon_s).abs() <= tolerance(horizon_s)
            })
            .ok_or(CostUnavailable::IncompleteHorizon)
            .and_then(|audit| self.allocate(audit));
        match result {
            Ok(report) => TransportCost::Allocated {
                report: Box::new(report),
            },
            Err(reason) => TransportCost::Unavailable {
                rule: self.rule,
                reason,
            },
        }
    }

    fn allocate(&self, audit: &DeliveryAudit) -> Result<CostReport, CostUnavailable> {
        if !self.valid_values() {
            return Err(CostUnavailable::InvalidLedger);
        }
        let ledger = &audit.source_mass_balance;
        let opening_stock = GasCost::new(self, &ledger.initial)?;
        let purchases = GasCost::new(self, &ledger.injected)?;
        let fuel = GasCost::new(self, &ledger.fuel)?;
        let closing = GasCost::new(self, &ledger.final_stock)?;
        let withdrawn = GasCost::new(self, &ledger.withdrawn)?;
        let available_mass = opening_stock.mass_kg + purchases.mass_kg;
        if !nonnegative(available_mass) {
            return Err(CostUnavailable::ArithmeticLimit);
        }
        let mass_tolerance = tolerance(available_mass);
        if ledger.injected.initial_stock_kg > mass_tolerance
            || ledger
                .initial
                .source_kg
                .values()
                .any(|&mass| mass > mass_tolerance)
        {
            return Err(CostUnavailable::InvalidLedger);
        }

        let mut measured = OriginMass::default();
        let mut losses: BTreeMap<_, _> = self
            .loss_nodes
            .iter()
            .map(|id| (id.clone(), GasCost::default()))
            .collect();
        let mut beneficiaries = BTreeMap::new();
        for (id, delivery) in &audit.deliveries {
            let origin = &delivery.origin_mass_kg;
            let gas = GasCost::new(self, origin)?;
            if !nonnegative(delivery.mass_kg)
                || !nonnegative(delivery.gross_energy_j)
                || (gas.mass_kg - delivery.mass_kg).abs() > tolerance(delivery.mass_kg)
                || (gas.mass_kg == 0.0 && delivery.gross_energy_j > 0.0)
            {
                return Err(CostUnavailable::InvalidLedger);
            }
            measured.initial_stock_kg += origin.initial_stock_kg;
            for (id, &mass) in &origin.source_kg {
                *measured.source_kg.entry(id.clone()).or_default() += mass;
            }
            if let Some(loss) = losses.get_mut(id) {
                *loss = gas;
            } else {
                beneficiaries.insert(id.clone(), (gas, delivery.gross_energy_j));
            }
        }
        let origin_kg = |origin: &OriginMass, id: Option<&String>| match id {
            Some(id) => origin.source_kg.get(id).copied().unwrap_or(0.0),
            None => origin.initial_stock_kg,
        };
        for id in std::iter::once(None).chain(self.purchase_eur_per_kg.keys().map(Some)) {
            let [initial, injected, closing, drawn, fuel, measured] = [
                &ledger.initial,
                &ledger.injected,
                &ledger.final_stock,
                &ledger.withdrawn,
                &ledger.fuel,
                &measured,
            ]
            .map(|origin| origin_kg(origin, id));
            if (measured - drawn).abs() > tolerance(drawn) {
                return Err(CostUnavailable::UnclassifiedWithdrawal);
            }
            if ((initial + injected) - (closing + drawn + fuel)).abs() > mass_tolerance {
                return Err(CostUnavailable::UnbalancedMass);
            }
        }
        if (available_mass - (closing.mass_kg + withdrawn.mass_kg + fuel.mass_kg)).abs()
            > mass_tolerance
        {
            return Err(CostUnavailable::UnbalancedMass);
        }

        let electricity_eur =
            self.electricity_energy_j / JOULES_PER_MWH * self.electricity_eur_per_mwh;
        let losses_eur = losses.values().map(|gas| gas.gas_eur).sum::<f64>();
        let shared_cost_eur = fuel.gas_eur + losses_eur + electricity_eur + self.operating_cost_eur;
        let allocation_mass_kg = closing.mass_kg
            + beneficiaries
                .values()
                .map(|(gas, _)| gas.mass_kg)
                .sum::<f64>();
        let total_input_eur =
            opening_stock.gas_eur + purchases.gas_eur + electricity_eur + self.operating_cost_eur;
        if ![shared_cost_eur, allocation_mass_kg, total_input_eur]
            .into_iter()
            .all(nonnegative)
        {
            return Err(CostUnavailable::ArithmeticLimit);
        }
        if allocation_mass_kg == 0.0 && shared_cost_eur > 0.0 {
            return Err(CostUnavailable::NoAllocationBase);
        }
        let closing_stock = closing.allocate(shared_cost_eur, allocation_mass_kg);
        let mut deliveries = BTreeMap::new();
        for (id, (gas, gross_energy_j)) in beneficiaries {
            let allocation = gas.allocate(shared_cost_eur, allocation_mass_kg);
            let total_eur_per_mwh_gross = (gross_energy_j > 0.0)
                .then(|| allocation.total_eur / (gross_energy_j / JOULES_PER_MWH));
            if !total_eur_per_mwh_gross.into_iter().all(nonnegative) {
                return Err(CostUnavailable::ArithmeticLimit);
            }
            deliveries.insert(
                id,
                DeliveryCost {
                    allocation,
                    gross_energy_j,
                    total_eur_per_mwh_gross,
                },
            );
        }
        let total_allocated_eur = closing_stock.total_eur
            + deliveries
                .values()
                .map(|delivery| delivery.allocation.total_eur)
                .sum::<f64>();
        let signed_residual_eur = total_allocated_eur - total_input_eur;
        if !nonnegative(total_allocated_eur) {
            return Err(CostUnavailable::ArithmeticLimit);
        }
        // The printed residual remains visible, and no movement is adjusted to close it.
        if signed_residual_eur.abs() > tolerance(total_input_eur) {
            return Err(CostUnavailable::UnbalancedMass);
        }
        Ok(CostReport {
            inputs: self.clone(),
            duration_s: audit.duration_s,
            basis: audit.basis,
            opening_stock,
            purchases,
            fuel,
            losses,
            electricity_eur,
            shared_cost_eur,
            allocation_mass_kg,
            deliveries,
            closing_stock,
            total_input_eur,
            total_allocated_eur,
            signed_residual_eur,
        })
    }
}
