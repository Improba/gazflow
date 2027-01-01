//! In-memory reuse at a physical schedule knot. No external checkpoint can be imported.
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

fn supported(schedule: &BoundarySchedule) -> bool {
    schedule.conditional_events().is_empty()
        && schedule.injection_composition_knots().is_empty()
        && schedule.injection_temperature_knots().is_empty()
}

// Each interval reads the right command at its start and the left command at
// its end. At a mixed ramp/jump the explicit left limit wins. The right side
// of the cut is first read on the next step (fixed grid, no jump look-ahead).
fn interval(schedule: &BoundarySchedule, index: usize) -> Option<Fingerprint> {
    let start = schedule.knots().get(index)?;
    let end = schedule.knots().get(index + 1)?;
    let left = schedule.interval_end(end.time_s).ok()?;
    let departure = if index == 0 {
        Some(schedule.interval_end(0.).ok()?)
    } else {
        None
    };
    let bytes = serde_json::to_vec(&(
        departure,
        start.time_s,
        &start.conditions,
        end.time_s,
        end.transition,
        left,
    ))
    .ok()?;
    Some(Fingerprint::from_bytes(&bytes))
}

/// Latest common interior hydraulic knot before the first differing interval.
/// A changed ramp endpoint invalidates that ramp. A held change at the same
/// instant still permits reuse through its left limit. This only selects a
/// candidate cut. The solver checks the inputs and controller independently.
pub fn common_cut_s(schedules: &[&BoundarySchedule], duration_s: f64) -> Option<f64> {
    let (base, others) = schedules.split_first()?;
    if !duration_s.is_finite() || schedules.iter().any(|s| !supported(s)) {
        return None;
    }
    let mut cut = None;
    for (index, end) in base.knots().iter().skip(1).enumerate() {
        if end.time_s >= duration_s {
            break;
        }
        let expected = interval(base, index)?;
        if others
            .iter()
            .any(|s| interval(s, index).as_ref() != Some(&expected))
        {
            break;
        }
        cut = Some(end.time_s);
    }
    cut
}

/// Shared physical identity for both observer contracts. Hash the actual
/// inputs, never a caller's assertion that two schedules have the same ID.
pub(super) fn input_key(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    cut_s: f64,
    stamp: &ModelStamp,
) -> Option<Fingerprint> {
    let solver = stamp.solver_options();
    let h = &config.hydraulic;
    let interior = duration_s.is_finite() && 0. < cut_s && cut_s < duration_s;
    // Keep the intermediate stage strictly before the endpoint at clock resolution.
    let resolvable = solver.step_control.min_seconds > 8. * f64::EPSILON * cut_s;
    if !interior
        || !resolvable
        || !supported(schedule)
        || solver.step_control.adaptive
        || config.post_jump.is_some()
        || !config.retain_outputs_only
        || stamp.model_options().thermal
        || h.thermal.is_some()
        || h.table.is_some()
        || stamp.eos_evaluation() != EosEvaluation::Direct
        || h.quality_field.is_some()
        || h.cell_temperature.is_some()
    {
        return None;
    }
    let count = schedule
        .knots()
        .binary_search_by(|k| k.time_s.total_cmp(&cut_s))
        .ok()?;
    let intervals = (0..count)
        .map(|i| interval(schedule, i))
        .collect::<Option<Vec<_>>>()?;
    let sources = h.source_gas.map(|gas| {
        let set = gas.set();
        set.source_ids()
            .iter()
            .enumerate()
            .map(|(i, id)| (id, gas.mixture(&set.pure_composition(i))))
            .collect::<Vec<_>>()
    });
    let bytes = serde_json::to_vec(&(
        "fixed-prefix-v3",
        network,
        initial,
        duration_s,
        cut_s,
        intervals,
        stamp.model_options(),
        stamp.eos_evaluation(),
        solver,
        (
            h.eos.specification()?,
            h.temperature,
            h.composition,
            h.quality,
            sources,
            h.friction,
            h.constant_viscosity_pa_s,
            h.pipe_adjustments,
            h.assembly,
            h.max_cell_length_m,
            h.pipe_cells,
            h.velocity_warning_m_s,
        ),
        (
            config.quasi_steady_below_m,
            config.measure_exit_masses,
            &config.output_times_s,
            &config.step_windows,
            config.initial_step_s,
            config.exchange_time_factor.to_bits(),
            config.exact_relaxed_storage,
            format!("{:?}", config.newton_policy),
        ),
    ))
    .ok()?;
    Some(Fingerprint::from_bytes(&bytes))
}

pub(super) struct Checkpoint {
    pub history: Vec<TimedSample>,
    pub proposed: f64,
    pub last_seconds: f64,
    pub stages: u32,
    pub cache: TransientLinearCache,
    history_json_bytes: usize,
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

/// Audited hydraulic history. A failed or interrupted integration invalidates the session.
pub struct C12Prefix {
    cut_s: Option<f64>,
    reuse: bool,
    parameters: Fingerprint,
    inputs: Option<Fingerprint>,
    active: bool,
    pending: Vec<TimedSample>,
    pending_json_bytes: usize,
    max_history_json_bytes: usize,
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
        let deliveries: Vec<_> = self
            .history
            .iter()
            .map(|s| &s.values.exit_mass_kg)
            .collect();
        hash(
            &(
                key,
                &self.history,
                deliveries,
                self.proposed,
                self.last_seconds,
                self.stages,
            ),
            stamp,
        )
    }
}

impl C12Prefix {
    /// Bind an experiment to the study revision, locked dispatch, budget and verification limits.
    pub fn new(reuse: bool, parameters: Fingerprint) -> Self {
        Self {
            cut_s: None,
            reuse,
            parameters,
            inputs: None,
            active: false,
            pending: Vec::new(),
            pending_json_bytes: 2, // Brackets of the serialized history.
            max_history_json_bytes: 32 * 1024 * 1024,
            checkpoint: None,
            work: Vec::new(),
        }
    }

    /// Select a mandatory interior schedule knot instead of the first break.
    /// The cut is validated against the actual schedule at each invocation.
    pub fn at_cut(reuse: bool, parameters: Fingerprint, cut_s: f64) -> Self {
        Self {
            cut_s: Some(cut_s),
            ..Self::new(reuse, parameters)
        }
    }

    /// Tighten the default 32 MiB cap on the serialized sample array.
    /// This bounds retained history by wire size, not actual heap usage.
    pub fn with_history_limit(mut self, bytes: usize) -> Self {
        self.max_history_json_bytes = self.max_history_json_bytes.min(bytes);
        self
    }

    pub(super) fn cut_s(&self) -> f64 {
        self.cut_s.expect("entered prefix session")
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
        let h = &config.hydraulic;
        let ineligible = || ill_posed(stamp, "not an eligible C12 fixed hydraulic run", vec![]);
        if self.active
            || stamp.model_options().quality
            || h.quality.is_some()
            || initial.quality.is_some()
            || h.source_gas.is_some()
            || h.assembly != crate::steady::AssemblyMode::Sequential
            || h.eos
                .specification()
                .is_none_or(|value| value.model() != EosModel::IdealGas)
            || config.output_times_s.is_some()
        {
            return Err(ineligible());
        }
        self.active = true;
        let cut = self
            .cut_s
            .or_else(|| schedule.next_break(0.))
            .ok_or_else(ineligible)?;
        self.cut_s = Some(cut);
        let physical = input_key(network, schedule, config, initial, duration, cut, stamp)
            .ok_or_else(ineligible)?;
        let key = hash(&(&self.parameters, physical, equilibrium), stamp)?;
        if self.inputs.get_or_insert_with(|| key.clone()) != &key {
            return Err(ill_posed(stamp, "C12 physical prefix changed", vec![]));
        }
        // A full replay compares seals in the work ledger. Drop the
        // previous history before collecting another one.
        if !self.reuse {
            self.checkpoint = None;
        }
        if let Some(checkpoint) = &self.checkpoint {
            if checkpoint.history_json_bytes > self.max_history_json_bytes
                || checkpoint.history.last().is_none_or(|s| s.time_s != cut)
                || checkpoint.checksum(&key, stamp)? != checkpoint.seal
            {
                return Err(ill_posed(
                    stamp,
                    "C12 history or controller changed",
                    vec![],
                ));
            }
            return Ok(Some(checkpoint));
        }
        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn accept(
        &mut self,
        sample: &TimedSample,
        seconds: f64,
        proposed: f64,
        stages: u32,
        clean: bool,
        cache: &TransientLinearCache,
        stamp: &ModelStamp,
    ) -> Result<(), SolveError> {
        let integrator = stamp.solver_options().integrator;
        let per_step = match integrator {
            Integrator::ImplicitEuler => 1,
            Integrator::TrBdf2 => 2,
        };
        let expected = (self.pending.len() + 1) * per_step;
        if !clean
            || stages as usize != expected
            || sample.normalized_error.is_some()
            || sample.integrator != integrator
            || !sample.detailed
            || sample.values.state.quality.is_some()
            || sample.values.quality.is_some()
            || sample.values.thermal.is_some()
            || sample.values.active_mode_changed
        {
            return Err(ill_posed(
                stamp,
                "C12 prefix includes a retry or unsupported step",
                vec![],
            ));
        }
        // Count before retaining a deep copy. The single-point stock session
        // does not record this journal or pay its per-step encoding cost.
        self.pending_json_bytes = self
            .pending_json_bytes
            .saturating_add(usize::from(!self.pending.is_empty()))
            .saturating_add(encode(sample, stamp)?.len());
        if self.pending_json_bytes > self.max_history_json_bytes {
            return Err(ill_posed(
                stamp,
                "prefix history exceeds the JSON byte budget",
                vec![],
            ));
        }
        self.pending.push(sample.clone());
        if sample.time_s == self.cut_s() {
            let key = self.inputs.as_ref().expect("entered C12 run");
            let mut point = Checkpoint {
                history: std::mem::take(&mut self.pending),
                history_json_bytes: std::mem::replace(&mut self.pending_json_bytes, 2),
                proposed,
                last_seconds: seconds,
                stages,
                cache: cache.clone(),
                seal: key.clone(),
            };
            point.seal = point.checksum(key, stamp)?;
            if self
                .work
                .last()
                .is_some_and(|prior| prior.checkpoint_sha256 != point.seal)
            {
                return Err(ill_posed(stamp, "recomputed C12 prefix differs", vec![]));
            }
            self.checkpoint = Some(point);
        }
        Ok(())
    }

    pub(super) fn finish(
        &mut self,
        accepted_steps: usize,
        stages: u32,
        rejected_steps: u32,
        stamp: &ModelStamp,
    ) -> Result<(), SolveError> {
        let point = self
            .checkpoint
            .as_ref()
            .ok_or_else(|| ill_posed(stamp, "incomplete C12 history", vec![]))?;
        let reused = self.reuse && !self.work.is_empty();
        self.work.push(Work {
            inputs_sha256: self.inputs.clone().expect("entered C12 run"),
            checkpoint_sha256: point.seal.clone(),
            history_json_bytes: point.history_json_bytes,
            reused_steps: if reused { point.history.len() } else { 0 },
            solved_stages: if reused {
                stages - point.stages
            } else {
                stages
            },
            accepted_steps,
            rejected_steps,
        });
        self.active = false;
        Ok(())
    }
}
