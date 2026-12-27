//! Local control of terminal linepack by bounded, weighted changes of source ramps.

mod correction;
pub mod external;
mod verification;

use std::collections::BTreeMap;

use gazflow_core::{
    network::{Element, Network, NodeKind},
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};

use super::nonnegative;
use crate::{Result, StudyError, TransientInput};

pub use correction::{Iteration, Report, optimize, replan};
pub use verification::{Trial, check};

/// One existing knot of a linear entry profile. Bounds use the profile's SI unit.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub node_id: String,
    pub quantity: Quantity,
    pub time_s: f64,
    pub min: f64,
    pub max: f64,
    /// Relative penalty for a displacement of one full declared range.
    pub weight: f64,
}

/// A hydraulic setpoint applied at a source.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    PressurePaAbs,
    MassInjectionKgS,
}

/// Additional station ceilings, independent of the catalogue's operating envelope.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StationLimit {
    /// Mechanical power delivered to the compressor shafts.
    pub maximum_power_w: f64,
    pub maximum_fuel_kg_s: Option<f64>,
}

/// Control budget and hard acceptance criteria, for the horizon of the supplied study.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub frozen_until_s: f64,
    pub controls: Vec<Control>,
    /// Omit this absolute target to restore the opening inventory.
    pub target_stock_kg: Option<f64>,
    pub stock_tolerance_kg: f64,
    pub balance_tolerance_kg: f64,
    pub max_iterations: usize,
    #[serde(default)]
    pub station_limits: BTreeMap<String, StationLimit>,
}

fn invalid(reason: impl Into<String>) -> StudyError {
    StudyError::input("pilotage", reason)
}

impl Request {
    /// Change only the selected knots, keeping the model and all other commands intact.
    /// This operation does not authorize a schedule. Use [check] for a hydraulic verification.
    pub fn program(&self, template: &TransientInput, values: &[f64]) -> Result<TransientInput> {
        if values.len() != self.controls.len() {
            return Err(invalid("nombre de consignes incorrect"));
        }
        let mut copy = template.clone();
        self.edit(&mut copy, Some(values))?;
        Ok(copy)
    }

    fn edit(&self, template: &mut TransientInput, values: Option<&[f64]>) -> Result<Vec<f64>> {
        if !nonnegative(self.frozen_until_s) || !(1..=64).contains(&self.controls.len()) {
            return Err(invalid("date de gel ou nombre de consignes invalide"));
        }
        let profiles = template.pilotage_profiles();
        let mut initial = Vec::new();
        for (i, c) in self.controls.iter().enumerate() {
            if !c.time_s.is_finite()
                || c.time_s <= self.frozen_until_s
                || !nonnegative(c.min)
                || (matches!(c.quantity, Quantity::PressurePaAbs) && c.min == 0.0)
                || !c.max.is_finite()
                || c.max <= c.min
                || !c.weight.is_finite()
                || c.weight <= 0.0
                || self.controls[..i]
                    .iter()
                    .any(|other| other.node_id == c.node_id && other.time_s == c.time_s)
            {
                return Err(invalid(format!(
                    "point de commande {i} invalide ou dupliqué"
                )));
            }
            let select = |current: f64| {
                let next = values.map_or(current, |v| v[i]);
                if !(c.min..=c.max).contains(&next) {
                    return Err(invalid(format!("consigne {i} hors limites")));
                }
                Ok(next)
            };
            let id = &c.node_id;
            let unit_error = |why: gazflow_core::units::UnitError| invalid(why.to_string());
            let previous = match c.quantity {
                Quantity::PressurePaAbs => {
                    let p = profiles.pressure_control(id, c.time_s, self.frozen_until_s)?;
                    let previous = p.pascals();
                    *p = Pressure::from_pascals(select(previous)?).map_err(unit_error)?;
                    previous
                }
                Quantity::MassInjectionKgS => {
                    let q = profiles.injection_control(id, c.time_s, self.frozen_until_s)?;
                    let previous = q.kg_per_second();
                    *q = MassFlow::from_kg_per_second(select(previous)?).map_err(unit_error)?;
                    previous
                }
            };
            initial.push(previous);
        }
        Ok(initial)
    }

    fn validate(&self, network: &Network) -> Result<()> {
        validate_budget(
            self.max_iterations,
            self.target_stock_kg,
            self.stock_tolerance_kg,
            self.balance_tolerance_kg,
        )?;
        for c in &self.controls {
            if !network
                .nodes
                .iter()
                .any(|node| node.id == c.node_id && node.kind == NodeKind::Entry)
            {
                return Err(invalid(format!("entrée requise pour {}", c.node_id)));
            }
        }
        for (id, limit) in &self.station_limits {
            if !network
                .elements
                .iter()
                .any(|e| matches!(e, Element::CompressorStation { link, .. } if link.id == *id))
                || !nonnegative(limit.maximum_power_w)
                || limit.maximum_fuel_kg_s.is_some_and(|q| !nonnegative(q))
            {
                return Err(invalid(format!("station ou capacité invalide pour {id}")));
            }
        }
        Ok(())
    }
}

fn validate_budget(
    max_iterations: usize,
    target_stock_kg: Option<f64>,
    stock_tolerance_kg: f64,
    balance_tolerance_kg: f64,
) -> Result<()> {
    let valid = (1..=64).contains(&max_iterations)
        && target_stock_kg.is_none_or(|s| s.is_finite() && s > 0.0)
        && stock_tolerance_kg > 0.0
        && stock_tolerance_kg <= 1.0
        && balance_tolerance_kg > 0.0
        && balance_tolerance_kg <= 1e-7;
    if !valid {
        return Err(invalid(
            "budget ou tolérances de restitution non admissibles",
        ));
    }
    Ok(())
}
