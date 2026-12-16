//! Delivered gas quality, gross chemical energy and material provenance.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    gas::{
        calorific::{self, CombustionTemperature, MeteringTemperature},
        composition::{COMPONENT_COUNT, Composition},
    },
    network::{Network, NodeKind},
};

const HYDROGEN_EQUALITY_MARGIN: f64 = 16.0 * f64::EPSILON;

/// Opt-in audit of physical injection nodes, blending junctions and delivery points.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryAuditInput {
    pub injection_nodes: BTreeSet<String>,
    #[serde(default)]
    pub mixing_nodes: BTreeMap<String, HydrogenLimits>,
    #[serde(default)]
    pub delivery_nodes: BTreeMap<String, HydrogenLimits>,
}

/// Inclusive limits in mole fraction, not percent by volume or mass.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HydrogenLimits {
    pub minimum_hydrogen_mole_fraction: Option<f64>,
    pub maximum_hydrogen_mole_fraction: Option<f64>,
}

impl DeliveryAuditInput {
    /// Reject unknown sites and inconsistent quality limits before a calculation.
    pub fn validate(&self, network: &Network) -> Result<(), String> {
        let kind = |id: &str| {
            network
                .nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.kind)
        };
        if self.injection_nodes.is_empty()
            || (self.mixing_nodes.is_empty() && self.delivery_nodes.is_empty())
        {
            return Err(
                "delivery audit requires declared injections and a mixing or delivery node".into(),
            );
        }
        for id in &self.injection_nodes {
            if kind(id).is_none() {
                return Err(format!("{id}: unknown audit injection node"));
            }
        }
        for (nodes, role) in [
            (&self.mixing_nodes, NodeKind::Interior),
            (&self.delivery_nodes, NodeKind::Exit),
        ] {
            for (id, limits) in nodes {
                if kind(id) != Some(role) {
                    return Err(format!("{id}: incompatible mixing or delivery node kind"));
                }
                limits.validate().map_err(|why| format!("{id}: {why}"))?;
            }
        }
        Ok(())
    }

    pub(crate) fn hydrogen_boundaries(&self) -> impl Iterator<Item = f64> + '_ {
        self.mixing_nodes
            .values()
            .chain(self.delivery_nodes.values())
            .flat_map(|limits| {
                let inclusive_lower = limits.lower_guard();
                // C02 assigns equality to the upper side of its partition. For an
                // inclusive maximum, start that side at the next representable value.
                let exclusive_upper = limits.upper_guard().map(f64::next_up);
                [inclusive_lower, exclusive_upper]
                    .into_iter()
                    .flatten()
                    .filter(|x| (0.0..=1.0).contains(x))
            })
    }
}

impl HydrogenLimits {
    fn lower_guard(&self) -> Option<f64> {
        self.minimum_hydrogen_mole_fraction
            .map(|limit| limit - HYDROGEN_EQUALITY_MARGIN)
    }

    fn upper_guard(&self) -> Option<f64> {
        self.maximum_hydrogen_mole_fraction
            .map(|limit| limit + HYDROGEN_EQUALITY_MARGIN)
    }

    fn validate(&self) -> Result<(), String> {
        if self
            .minimum_hydrogen_mole_fraction
            .into_iter()
            .chain(self.maximum_hydrogen_mole_fraction)
            .any(|value| !(0.0..=1.0).contains(&value))
            || self
                .minimum_hydrogen_mole_fraction
                .zip(self.maximum_hydrogen_mole_fraction)
                .is_some_and(|(lo, hi)| lo > hi)
        {
            return Err(
                "hydrogen limits must be ordered finite mole fractions between zero and one".into(),
            );
        }
        Ok(())
    }
}

/// The two independent ISO 6976 temperature references. Metering uses 101325 Pa absolute.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryBasis {
    pub combustion_temperature: CombustionTemperature,
    pub metering_temperature: MeteringTemperature,
    pub metering_pressure_pa_abs: f64,
}

impl DeliveryBasis {
    pub fn new(
        combustion_temperature: CombustionTemperature,
        metering_temperature: MeteringTemperature,
    ) -> Self {
        Self {
            combustion_temperature,
            metering_temperature,
            metering_pressure_pa_abs: calorific::REFERENCE_PA,
        }
    }

    pub(crate) fn valid_reference(self) -> bool {
        self.metering_pressure_pa_abs == calorific::REFERENCE_PA
    }

    pub(crate) fn properties(self, composition: &Composition) -> calorific::CalorificValues {
        calorific::calculate(
            composition,
            self.combustion_temperature,
            self.metering_temperature,
        )
    }

    pub(crate) fn energy(self, moles: &[f64; COMPONENT_COUNT]) -> Result<f64, String> {
        let total: f64 = moles.iter().sum();
        if total == 0.0 {
            return Ok(0.0);
        }
        let composition =
            Composition::from_molar_concentrations(*moles).map_err(|why| why.to_string())?;
        Ok(total * self.properties(&composition).gross_j_mol)
    }
}

/// Mass attributed by the conservative transport. The initial linepack has
/// known composition when the model declares it, but no inferred provenance.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OriginMass {
    pub initial_stock_kg: f64,
    pub source_kg: BTreeMap<String, f64>,
}

impl OriginMass {
    pub(crate) fn add(&mut self, next: Self) {
        self.initial_stock_kg += next.initial_stock_kg;
        for (id, mass) in next.source_kg {
            *self.source_kg.entry(id).or_default() += mass;
        }
    }
}

/// Signed residuals are formed from the uncorrected inventories and movements.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceMassBalance {
    pub initial: OriginMass,
    pub final_stock: OriginMass,
    pub injected: OriginMass,
    pub withdrawn: OriginMass,
    pub fuel: OriginMass,
    pub max_absolute_residual_kg: f64,
}

impl SourceMassBalance {
    pub(crate) fn update_residual(&mut self) {
        let ledger = [
            &self.initial,
            &self.final_stock,
            &self.injected,
            &self.withdrawn,
            &self.fuel,
        ];
        let defect = |[start, end, added, drawn, fuel]: [f64; 5]| {
            ((end - start) - (added - drawn - fuel)).abs()
        };
        self.max_absolute_residual_kg = self.initial.source_kg.keys().fold(
            defect(ledger.map(|origin| origin.initial_stock_kg)),
            |maximum, source| {
                maximum.max(defect(
                    ledger.map(|side| side.source_kg.get(source).copied().unwrap_or(0.0)),
                ))
            },
        );
    }

    pub(crate) fn append(&mut self, next: Self) {
        self.final_stock = next.final_stock;
        self.injected.add(next.injected);
        self.withdrawn.add(next.withdrawn);
        self.fuel.add(next.fuel);
        self.update_residual();
    }
}

/// Gross chemical energy. Thermal enthalpy, station heat and pressure work are separate.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrossEnergyBalance {
    pub initial_j: f64,
    pub final_j: f64,
    pub injected_j: f64,
    pub withdrawn_j: f64,
    pub fuel_j: f64,
}

impl GrossEnergyBalance {
    pub fn residual_j(&self) -> f64 {
        (self.final_j - self.initial_j) - (self.injected_j - self.withdrawn_j - self.fuel_j)
    }

    fn append(&mut self, next: Self) {
        self.final_j = next.final_j;
        self.injected_j += next.injected_j;
        self.withdrawn_j += next.withdrawn_j;
        self.fuel_j += next.fuel_j;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HydrogenObservation {
    pub limits: HydrogenLimits,
    pub flowing_seconds: f64,
    pub minimum_hydrogen_mole_fraction: f64,
    pub maximum_hydrogen_mole_fraction: f64,
    pub hydrogen_below_minimum_s: f64,
    pub hydrogen_above_maximum_s: f64,
}

impl HydrogenObservation {
    pub(crate) fn new(limits: &HydrogenLimits, fraction: f64, seconds: f64) -> Self {
        // Treat values separated only by floating-point normalization as equal.
        let duration = |violated| if violated { seconds } else { 0.0 };
        Self {
            limits: limits.clone(),
            flowing_seconds: seconds,
            minimum_hydrogen_mole_fraction: fraction,
            maximum_hydrogen_mole_fraction: fraction,
            hydrogen_below_minimum_s: duration(
                limits.lower_guard().is_some_and(|lo| fraction < lo),
            ),
            hydrogen_above_maximum_s: duration(
                limits.upper_guard().is_some_and(|hi| fraction > hi),
            ),
        }
    }

    pub(crate) fn append(&mut self, next: Self) {
        self.flowing_seconds += next.flowing_seconds;
        self.minimum_hydrogen_mole_fraction = self
            .minimum_hydrogen_mole_fraction
            .min(next.minimum_hydrogen_mole_fraction);
        self.maximum_hydrogen_mole_fraction = self
            .maximum_hydrogen_mole_fraction
            .max(next.maximum_hydrogen_mole_fraction);
        self.hydrogen_below_minimum_s += next.hydrogen_below_minimum_s;
        self.hydrogen_above_maximum_s += next.hydrogen_above_maximum_s;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityRange {
    pub minimum: f64,
    pub maximum: f64,
}

impl QualityRange {
    pub(crate) fn point(value: f64) -> Self {
        Self {
            minimum: value,
            maximum: value,
        }
    }
}

/// Totals and actually encountered quality at one withdrawal point.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryMeasurement {
    pub mass_kg: f64,
    pub component_moles: [f64; COMPONENT_COUNT],
    pub gross_energy_j: f64,
    pub gross_calorific_value_j_kg: f64,
    pub reference_volume_m3: Option<f64>,
    pub gross_wobbe_j_m3: Option<QualityRange>,
    pub origin_mass_kg: OriginMass,
    pub hydrogen: HydrogenObservation,
}

impl DeliveryMeasurement {
    pub(crate) fn append(&mut self, next: Self) {
        self.mass_kg += next.mass_kg;
        for (total, portion) in self.component_moles.iter_mut().zip(next.component_moles) {
            *total += portion;
        }
        self.gross_energy_j += next.gross_energy_j;
        self.gross_calorific_value_j_kg = self.gross_energy_j / self.mass_kg;
        self.reference_volume_m3 = self
            .reference_volume_m3
            .zip(next.reference_volume_m3)
            .map(|(a, b)| a + b);
        self.gross_wobbe_j_m3 =
            self.gross_wobbe_j_m3
                .take()
                .zip(next.gross_wobbe_j_m3)
                .map(|(a, b)| QualityRange {
                    minimum: a.minimum.min(b.minimum),
                    maximum: a.maximum.max(b.maximum),
                });
        self.origin_mass_kg.add(next.origin_mass_kg);
        self.hydrogen.append(next.hydrogen);
    }
}

/// An integrated audit over contiguous accepted intervals, at the report's stated basis.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryAudit {
    pub basis: DeliveryBasis,
    pub duration_s: f64,
    pub mixing: BTreeMap<String, HydrogenObservation>,
    pub deliveries: BTreeMap<String, DeliveryMeasurement>,
    pub source_mass_balance: SourceMassBalance,
    pub gross_energy_balance: GrossEnergyBalance,
}

impl DeliveryAudit {
    pub(crate) fn append(&mut self, next: Self) {
        use std::collections::btree_map::Entry;
        self.duration_s += next.duration_s;
        for (id, value) in next.mixing {
            match self.mixing.entry(id) {
                Entry::Occupied(mut entry) => entry.get_mut().append(value),
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
            }
        }
        for (id, value) in next.deliveries {
            match self.deliveries.entry(id) {
                Entry::Occupied(mut entry) => entry.get_mut().append(value),
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
            }
        }
        self.source_mass_balance.append(next.source_mass_balance);
        self.gross_energy_balance.append(next.gross_energy_balance);
    }
}
