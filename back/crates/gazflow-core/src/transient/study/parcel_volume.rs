//! Experimental closure for predicted ideal-gas inventories.
use super::*;
use crate::{gas::eos::EosSpecification, options::PipeStorage};

impl TransientStepper<'_, '_> {
    /// Fixed implicit Euler with storage based on the sum of ideal parcel volumes.
    /// Requires corrected replay on horizontal adiabatic pipes. The caloric
    /// temperature used by transport and friction is unchanged. Continue with
    /// the same closure after a restart. See the front109 qualification.
    pub fn euler_with_parcel_volumes(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        mut stamp: ModelStamp,
    ) -> Result<Solution<TransientResult>, SolveError> {
        stamp.parcel_volume_storage = true;
        self.euler(conditions, previous, seconds, stamp)
    }

    pub(super) fn check_parcel_volumes(
        &self,
        previous: &TransientState,
        stamp: &ModelStamp,
    ) -> Result<(), SolveError> {
        let reject = |why: &str| ill_posed(stamp, why, vec![]);
        let enabled = stamp.uses_parcel_volumes();
        if previous.quality.as_ref().is_some_and(|q| {
            let prior = q.transport.parcel_volume_storage;
            prior != enabled && (prior || q.pressure_rates.is_some())
        }) {
            return Err(reject(
                "cannot switch storage closure during a thermal trajectory",
            ));
        }
        if !enabled {
            return Ok(());
        }
        let cfg = &self.config.hydraulic;
        let model = stamp.model_options();
        let thermal = cfg
            .thermal
            .ok_or_else(|| reject("parcel volumes require thermal transport"))?;
        if self.coupling_replay != CouplingReplay::Correct
            || stamp.solver_options().composition_coupling != CompositionCoupling::Predicted
            || model.pipe_storage != PipeStorage::ThermalRelaxation
            || !model.quality
            || !model.thermal
            || previous.quality.is_none()
            || self.config.quasi_steady_below_m.is_some()
            || cfg.table.is_some()
            || cfg.source_gas.is_some()
            || thermal.dynamic.is_some()
            || !matches!(
                cfg.eos.specification(),
                Some(EosSpecification::IdealGas { .. })
            )
            || self
                .network
                .nodes
                .windows(2)
                .any(|p| p[0].elevation_m != p[1].elevation_m)
        {
            return Err(reject(
                "parcel volumes require predicted ideal gas, corrected replay and horizontal adiabatic thermal relaxation",
            ));
        }
        for element in &self.network.elements {
            let Element::Pipe {
                link,
                diameter_m,
                heat_transfer_w_m2_k,
                ..
            } = element
            else {
                return Err(reject("parcel volumes require a pipe-only network"));
            };
            let (transfer, _) = thermal
                .pipe_exchange(
                    &link.id,
                    *heat_transfer_w_m2_k,
                    diameter_m.metres(),
                    cfg.temperature,
                )
                .map_err(|why| reject(&why))?;
            if transfer != 0. {
                return Err(reject("parcel volumes require adiabatic pipes"));
            }
        }
        Ok(())
    }
}
