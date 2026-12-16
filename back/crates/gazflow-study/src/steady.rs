//! Stationary hydraulic calculation from the study input shared with HTTP.
use crate::{Result, Study, StudyError, StudyInput, fingerprint};
use gazflow_core::{
    network::{Network, SimulationConditions},
    result::{EosEvaluation, ModelStamp, Solution, SolveError},
    steady::{self, SteadyResult},
};

pub type SteadyOutcome = std::result::Result<Solution<SteadyResult>, SolveError>;

pub struct PreparedSteady {
    study: Study,
    conditions: SimulationConditions,
}

impl PreparedSteady {
    /// Resolve model parameters before starting a fixed-command stationary calculation.
    pub fn prepare(input: StudyInput, conditions: SimulationConditions) -> Result<Self> {
        if conditions.pressure_pa_abs.is_empty() {
            return Err(StudyError::input(
                "conditions.pressure_pa_abs",
                "au moins une pression absolue doit être déclarée",
            ));
        }
        Ok(Self {
            study: Study::configured(input, true, true)?,
            conditions,
        })
    }

    /// Derive the provenance from the actual network, even for direct callers.
    pub fn run(&self, network: &Network) -> Result<SteadyOutcome> {
        let study = &self.study;
        let eos = study.engine()?;
        let config = study.config(eos.as_ref());
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            fingerprint(network)?,
            fingerprint(&(
                &self.conditions,
                study.eos,
                study.temperature,
                &study.composition,
                &study.quality,
                &study.thermal,
                config.max_cell_length_m,
            ))?,
            EosEvaluation::Direct,
        )
        .map_err(|error| {
            StudyError::input(format!("solver_options.{}", error.0), error.to_string())
        })?;
        Ok(steady::solve(
            network,
            &self.conditions,
            &config,
            None,
            stamp,
        ))
    }
}
