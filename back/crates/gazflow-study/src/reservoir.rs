use gazflow_core::{
    reservoir::{CapacityPoint, Phase, Reservoir, ReservoirError, ReservoirRun},
    units::Temperature,
};
use serde::Deserialize;

use crate::{Result, StudyError};

/// Study of an independent isothermal reservoir, with no network boundary feedback.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReservoirStudy {
    volume_m3: f64,
    temperature_k: Temperature,
    specific_gas_constant_j_kg_k: f64,
    initial_inventory_kg: f64,
    envelope: Vec<CapacityPoint>,
    phases: Vec<Phase>,
    time_resolution_s: f64,
}

impl ReservoirStudy {
    /// Evaluate the piecewise-affine transfer law and the first operating constraint.
    pub fn run(self) -> Result<ReservoirRun> {
        if self.phases.is_empty() {
            return Err(StudyError::input(
                "phases",
                "au moins une phase est requise",
            ));
        }
        let reservoir = Reservoir::ideal(
            self.volume_m3,
            self.temperature_k,
            self.specific_gas_constant_j_kg_k,
            self.envelope,
        )
        .map_err(|why| StudyError::input("reservoir", why.to_string()))?;
        reservoir
            .simulate(
                self.initial_inventory_kg,
                &self.phases,
                self.time_resolution_s,
            )
            .map_err(|why| {
                let field = match why {
                    ReservoirError::InventoryOutsideEnvelope(_) => "initial_inventory_kg",
                    ReservoirError::Invalid("time_resolution_s") => "time_resolution_s",
                    _ => "phases",
                };
                StudyError::input(field, why.to_string())
            })
    }
}
