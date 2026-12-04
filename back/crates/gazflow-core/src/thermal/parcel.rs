//! Frozen-coefficient thermal source for a Lagrangian gas parcel.

use crate::{
    gas::{composition::Composition, eos::Eos},
    units::{Pressure, Temperature},
};

use super::{
    enthalpy::{caloric_state, temperature_at_enthalpy},
    pipe::ExponentialProfile,
};

/// Heat conductance and Eulerian pressure work per kilogram of transported gas.
pub(crate) struct ParcelSource {
    pub pressure: Pressure,
    pub ground: Temperature,
    pub conductance_w_kg_k: f64,
    pub pressure_work_w_kg: f64,
}

pub(crate) struct ParcelEnergy {
    pub temperature: Temperature,
    pub heat_from_ground_j_kg: f64,
    pub pressure_work_j_kg: f64,
}

impl ParcelSource {
    pub fn apply(
        &self,
        eos: &dyn Eos,
        mixture: &Composition,
        initial_h_j_kg: f64,
        guess: Temperature,
        duration_s: f64,
    ) -> Result<ParcelEnergy, String> {
        let pressure_work_j_kg = self.pressure_work_w_kg * duration_s;
        let heat_from_ground_j_kg = if self.conductance_w_kg_k == 0.0 {
            0.0
        } else {
            let initial =
                temperature_at_enthalpy(eos, mixture, self.pressure, initial_h_j_kg, guess)?;
            let (_, cp) = caloric_state(eos, mixture, self.pressure, initial)?;
            let conductance = self.conductance_w_kg_k * duration_s;
            let profile = ExponentialProfile::new(conductance / cp);
            // Integrate the modelled wall flux, rather than deriving it from the
            // energy residual. The second term is the warming from pressure work.
            -conductance
                * ((initial.kelvin() - self.ground.kelvin()) * profile.retained_mean
                    + (pressure_work_j_kg / cp) * profile.source_mean)
        };
        let enthalpy_j_kg = initial_h_j_kg + pressure_work_j_kg + heat_from_ground_j_kg;
        let temperature =
            temperature_at_enthalpy(eos, mixture, self.pressure, enthalpy_j_kg, guess)?;
        Ok(ParcelEnergy {
            temperature,
            heat_from_ground_j_kg,
            pressure_work_j_kg,
        })
    }
}
