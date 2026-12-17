//! Opt-in, in-memory C12 experiment. No external checkpoint can be deserialized.
use serde::Serialize;

use super::{
    InitialEquilibrium, TimedSample, TransientConfig, TransientState, schedule::BoundarySchedule,
    study::ill_posed,
};
use crate::{
    network::Network,
    options::{EosModel, Integrator},
    result::{EosEvaluation, Fingerprint, ModelStamp, SolveError},
    steady::newton::TransientLinearCache,
};

pub(super) const CUT: f64 = 60.0;
const STEPS: usize = 6;
const STEP: f64 = 10.0;

pub(super) struct Checkpoint {
    pub history: Vec<TimedSample>,
    pub proposed: f64,
    pub last_seconds: f64,
    pub stages: u32,
    pub cache: TransientLinearCache,
    seal: Fingerprint,
}

/// Measured work excludes implicitly solved stages already present in the prefix.
#[derive(Debug, Serialize)]
pub struct Work {
    pub inputs_sha256: Fingerprint,
    pub checkpoint_sha256: Fingerprint,
    pub history_json_bytes: usize,
    pub reused_steps: usize,
    pub solved_stages: u32,
    pub accepted_steps: usize,
    pub rejected_steps: u32,
}

/// One family of immutable C12 inputs. A failed or interrupted run invalidates the session.
pub struct C12Prefix {
    reuse: bool,
    parameters: Fingerprint,
    inputs: Option<Fingerprint>,
    active: bool,
    pending: Vec<TimedSample>,
    checkpoint: Option<Checkpoint>,
    work: Vec<Work>,
}

fn encode(value: &impl Serialize, stamp: &ModelStamp) -> Result<Vec<u8>, SolveError> {
    serde_json::to_vec(value).map_err(|why| ill_posed(stamp, why, vec![]))
}

fn hash(value: &impl Serialize, stamp: &ModelStamp) -> Result<Fingerprint, SolveError> {
    Ok(Fingerprint::from_bytes(&encode(value, stamp)?))
}

impl Checkpoint {
    fn checksum(&self, key: &Fingerprint, stamp: &ModelStamp) -> Result<Fingerprint, SolveError> {
        // Exit quadratures are deliberately absent from the public sample wire format.
        let deliveries: Vec<_> = self.history.iter().map(|s| &s.values.exit_mass_kg).collect();
        hash(&(key, &self.history, deliveries, self.proposed, self.last_seconds, self.stages), stamp)
    }
}

impl C12Prefix {
    /// Bind an experiment to the study revision, locked dispatch, budget and verification limits.
    pub fn new(reuse: bool, parameters: Fingerprint) -> Self {
        Self {
            reuse, parameters, inputs: None, active: false, pending: Vec::new(),
            checkpoint: None, work: Vec::new(),
        }
    }

    /// Completed runs, in invocation order.
    pub fn work(&self) -> &[Work] {
        &self.work
    }

    /// Reject changes even to thresholds outside the numerical solver.
    pub fn matches(&self, parameters: &Fingerprint) -> bool {
        &self.parameters == parameters
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn enter(
        &mut self,
        network: &Network,
        schedule: &BoundarySchedule,
        config: &TransientConfig<'_>,
        initial: &TransientState,
        duration: f64,
        stamp: &ModelStamp,
        equilibrium: &InitialEquilibrium,
    ) -> Result<Option<&Checkpoint>, SolveError> {
        let options = stamp.solver_options();
        let h = &config.hydraulic;
        let eos = h.eos.specification();
        if self.active || self.work.len() >= 16
            || network.nodes.len() != 3 || network.elements.len() != 3
            || duration != 180.0 || schedule.next_break(0.0) != Some(CUT)
            || schedule.jumps_at(CUT) || !schedule.conditional_events().is_empty()
            || !schedule.injection_composition_knots().is_empty()
            || !schedule.injection_temperature_knots().is_empty()
            || stamp.model_options().quality || stamp.model_options().thermal
            || h.quality.is_some() || h.thermal.is_some() || initial.quality.is_some()
            || h.assembly != crate::steady::AssemblyMode::Sequential
            || h.source_gas.is_some() || h.friction.is_some() || h.table.is_some()
            || h.pipe_adjustments.is_some() || h.constant_viscosity_pa_s.is_some()
            || h.max_cell_length_m != Some(1_000.0) || config.quasi_steady_below_m.is_some()
            || eos.is_none_or(|value| value.model() != EosModel::IdealGas)
            || stamp.eos_evaluation() != EosEvaluation::Direct
            || options.integrator != Integrator::TrBdf2 || options.step_control.adaptive
            || options.step_control.max_seconds != STEP || !config.retain_outputs_only
            || config.output_times_s.is_some()
        {
            return Err(ill_posed(stamp, "not an eligible C12 fixed hydraulic run", vec![]));
        }
        self.active = true;
        let left = schedule.interval_end(CUT).map_err(|e| ill_posed(stamp, e, vec![]))?;
        let key = hash(&(
            "c12-prefix-v2", &self.parameters, network, initial, equilibrium, config.measure_exit_masses,
            (&schedule.knots()[..2], left), stamp.model_options(), options,
            (eos, h.temperature, h.composition, h.max_cell_length_m, h.velocity_warning_m_s),
        ), stamp)?;
        if self.inputs.get_or_insert_with(|| key.clone()) != &key {
            return Err(ill_posed(stamp, "C12 physical prefix changed", vec![]));
        }
        if self.reuse && let Some(checkpoint) = &self.checkpoint {
            if checkpoint.history.len() != STEPS || checkpoint.checksum(&key, stamp)? != checkpoint.seal {
                return Err(ill_posed(stamp, "C12 history or controller changed", vec![]));
            }
            return Ok(Some(checkpoint));
        }
        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn accept(
        &mut self, sample: &TimedSample, seconds: f64, proposed: f64, stages: u32,
        clean: bool, cache: &TransientLinearCache, stamp: &ModelStamp,
    ) -> Result<(), SolveError> {
        let index = self.pending.len() + 1;
        if !clean || index > STEPS || sample.time_s != STEP * index as f64
            || proposed != STEP || seconds != STEP || stages != 2 * index as u32
            || sample.normalized_error.is_some() || sample.integrator != Integrator::TrBdf2
            || !sample.detailed || sample.values.state.quality.is_some()
            || sample.values.quality.is_some() || sample.values.thermal.is_some()
            || sample.values.active_mode_changed
        {
            return Err(ill_posed(stamp, "C12 prefix includes a retry or unsupported step", vec![]));
        }
        self.pending.push(sample.clone());
        if index == STEPS {
            let key = self.inputs.as_ref().expect("entered C12 run");
            let mut point = Checkpoint {
                history: std::mem::take(&mut self.pending), proposed, last_seconds: seconds, stages,
                cache: cache.clone(), seal: key.clone(),
            };
            point.seal = point.checksum(key, stamp)?;
            if self.checkpoint.as_ref().is_some_and(|prior| prior.seal != point.seal) {
                return Err(ill_posed(stamp, "recomputed C12 prefix differs", vec![]));
            }
            self.checkpoint = Some(point);
        }
        Ok(())
    }

    pub(super) fn finish(
        &mut self, accepted_steps: usize, stages: u32, rejected_steps: u32, stamp: &ModelStamp,
    ) -> Result<(), SolveError> {
        let point = self.checkpoint.as_ref()
            .ok_or_else(|| ill_posed(stamp, "incomplete C12 history", vec![]))?;
        let reused = self.reuse && !self.work.is_empty();
        self.work.push(Work {
            inputs_sha256: self.inputs.clone().expect("entered C12 run"),
            checkpoint_sha256: point.seal.clone(),
            history_json_bytes: encode(&point.history, stamp)?.len(),
            reused_steps: if reused { STEPS } else { 0 },
            solved_stages: if reused { stages - point.stages } else { stages },
            accepted_steps, rejected_steps,
        });
        self.active = false;
        Ok(())
    }
}
