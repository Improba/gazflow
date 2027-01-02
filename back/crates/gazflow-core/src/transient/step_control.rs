use std::collections::BTreeSet;

use serde::Serialize;

use crate::{
    elements::station::law::StationEquation,
    network::{Element, Network, SimulationConditions, StationControl},
    options::{ErrorEstimator, Integrator, StepControl},
    result::{ModelStamp, SolveError},
    steady::station_modes,
};

use super::{
    BoundarySchedule, EventAction, EventMonitoring, EventRecord, InitialEquilibrium,
    InverseCourantFloor, TransientConfig, TransientResult, TransientState, TransientStepper,
    UnresolvedEventReason,
    adaptation::ThermalGrowth,
    integrator::{IMPLICIT_WEIGHT, TR_BDF2_GAMMA},
    mode_change::counted_change_between,
    quality::TransportBoundary,
    study::{ExitOrigin, ModeSnapshot, ill_posed, initial_equilibrium},
};

#[cfg(feature = "c12-prefix")]
mod stock;
#[cfg(feature = "c12-prefix")]
pub use stock::{StockPrefix, StockReport, StockWork};

mod acceptance;
mod attempts;
mod calendar;
#[cfg(feature = "c12-prefix")]
mod checkpoints;
mod conditional;
mod error;
pub mod front;
#[cfg(test)]
mod front90;
mod setup;
mod sizing;
mod trial;

use self::{conditional::Events, error::*, sizing::*, trial::*};

#[derive(Clone, Debug, Serialize)]
pub struct TimedSample {
    pub time_s: f64,
    pub integrator: Integrator,
    pub normalized_error: Option<f64>,
    /// False when the study computes results on demand and this instant is not on the output
    /// grid: the state and the cumulative balances are exact, the detailed hydraulic result of
    /// the step (`values.hydraulics`) is not computed.
    pub detailed: bool,
    pub values: TransientResult,
}

/// A step of the imposed-step mode that Newton failed and that was retried at half its length.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct StepReduction {
    /// Start of the failed step.
    pub time_s: f64,
    pub failed_seconds: f64,
    pub retried_seconds: f64,
}

fn no_rechecks(count: &u32) -> bool {
    *count == 0
}

/// Accepted interval on which the pressure-reversal override changed.
/// The two endpoints bound the numerical decision, not an interpolated crossing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StationSwitchInterval {
    pub station_id: String,
    pub start_time_s: f64,
    pub end_time_s: f64,
    /// False also covers a new command that no longer needs the override.
    pub logic_stopped: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TransientSeries {
    pub initial_equilibrium: InitialEquilibrium,
    pub samples: Vec<TimedSample>,
    /// Accepted steps, including those whose sample is not retained (`retain_outputs_only`).
    #[serde(default)]
    pub accepted_steps: usize,
    pub rejected_steps: u32,
    /// Newton failures of the imposed-step mode, each answered by a shorter step.
    pub step_reductions: Vec<StepReduction>,
    /// Implicit stages solved, including those of rejected and fallback trials.
    pub implicit_stages: u32,
    /// Accepted implicit Euler steps of the restarts after a discontinuity (a station switch, a
    /// declared jump or a mode change), counted over the whole series.
    #[serde(default)]
    pub restart_euler_steps: u32,
    /// Rejected embedded trials recomputed at the same step by pairwise doubling.
    #[serde(skip_serializing_if = "no_rechecks")]
    pub embedded_rechecks: u32,
    /// Changes of the station closure set, even when the publication grid omits those steps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub station_switch_intervals: Vec<StationSwitchInterval>,
    /// Firings of the conditional events, in the order of their trigger instants.
    pub events: Vec<EventRecord>,
    /// Threshold evidence at numerical observations, present when monitoring is configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_monitoring: Option<EventMonitoring>,
    pub model_stamp: ModelStamp,
}

/// Diagnostics recorded before a transient calculation stopped.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TransientDiagnostics {
    pub step_reductions: Vec<StepReduction>,
    pub restart_euler_steps: u32,
    /// Rejected embedded trials recomputed at the same step by pairwise doubling.
    #[serde(skip_serializing_if = "no_rechecks")]
    pub embedded_rechecks: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub station_switch_intervals: Vec<StationSwitchInterval>,
    pub events: Vec<EventRecord>,
    pub conditional_monitoring: Option<EventMonitoring>,
}

/// An interrupted calculation and the diagnostics that preceded the failure.
#[derive(Debug)]
pub struct InterruptedTransient {
    pub error: SolveError,
    pub diagnostics: TransientDiagnostics,
}

/// Integrates the schedule through its breakpoints using the stamped step controller.
pub fn simulate(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
) -> Result<TransientSeries, SolveError> {
    simulate_observed(
        network,
        schedule,
        config,
        initial,
        duration_s,
        stamp,
        |_| {},
    )
}

/// Integrates the schedule and visits each accepted sample before attempting its successor.
/// The observer retains any published samples even if a later step fails.
pub fn simulate_observed(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    observe: impl FnMut(&TimedSample),
) -> Result<TransientSeries, SolveError> {
    simulate_observed_with_diagnostics(
        network, schedule, config, initial, duration_s, stamp, observe,
    )
    .map_err(|failure| failure.error)
}

/// Like `simulate_observed`, with the diagnostics of the attempted prefix on error.
/// A recorded event identifies its accepted trigger instant and scheduled action time.
pub fn simulate_observed_with_diagnostics(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    mut observe: impl FnMut(&TimedSample),
) -> Result<TransientSeries, Box<InterruptedTransient>> {
    simulate_while(
        network,
        schedule,
        config,
        initial,
        duration_s,
        stamp,
        |sample, _| {
            observe(sample);
            true
        },
    )
    .map(|series| series.expect("unconditional observer"))
}

/// Observe every accepted step, including steps outside the publication grid.
/// Returning false stops before the next step. A stopped observer gets no solver
/// verdict, so cancellation cannot be mistaken for failed hydraulic convergence.
pub fn simulate_while(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    mut observe: impl FnMut(&TimedSample, &TransientDiagnostics) -> bool,
) -> Result<Option<TransientSeries>, Box<InterruptedTransient>> {
    let mut diagnostics = TransientDiagnostics::default();
    integrate_observed(
        network,
        schedule,
        config,
        initial,
        duration_s,
        stamp,
        ThermalGrowth::Standard,
        false,
        |_, sample, diagnostics| observe(sample, diagnostics),
        &mut diagnostics,
    )
    .map_err(|error| Box::new(InterruptedTransient { error, diagnostics }))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn integrate_observed(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    thermal_growth: ThermalGrowth,
    last_only: bool,
    observe: impl FnMut(&TransientState, &TimedSample, &TransientDiagnostics) -> bool,
    diagnostics: &mut TransientDiagnostics,
) -> Result<Option<TransientSeries>, SolveError> {
    integrate_inner(
        network,
        schedule,
        config,
        initial,
        duration_s,
        stamp,
        thermal_growth,
        last_only,
        observe,
        diagnostics,
        #[cfg(test)]
        None,
        #[cfg(feature = "c12-prefix")]
        None,
    )
}

// Run-wide state. The accepted history lives outside the controller so that
// each attempt can borrow its origin directly, even with output retention.
struct Controller<'a, 'study> {
    study: ScheduledStepper<'a, 'study>,
    config: &'a TransientConfig<'study>,
    duration_s: f64,
    thermal_growth: ThermalGrowth,
    thermal_doubling: bool,
    on_demand: bool,
    output_times: Vec<f64>,
    estimate_euler_recovery: bool,
    diagnostics: &'a mut TransientDiagnostics,
    events: Events<'a>,
    restart: Restart,
    time: f64,
    proposed: f64,
    last_seconds: Option<f64>,
    accepted_steps: usize,
    rejected_steps: u32,
}

#[derive(Default)]
struct Restart {
    last_jump_s: f64,
    filtered: bool,
    post_switch: bool,
    // A discarded mode change is a time horizon only. Re-evaluate the active
    // equations on every Euler step, never copy the discarded solution.
    mode_horizon: Option<f64>,
    // State before the discontinuity, retained while its front is steep.
    smoothing: Option<TransientState>,
    smoothing_steps: usize,
    #[cfg(test)]
    experiment: Option<front90::Experiment>,
}

// All retries from a single accepted state share this calendar and origin.
struct Interval<'s> {
    origin: ExitOrigin<'s>,
    floor: Option<&'s InverseCourantFloor>,
    time: f64,
    stop: f64,
    ceiling: f64,
    jump: bool,
}

struct Attempts {
    seconds: f64,
    restart: bool,
    stopped: BTreeSet<String>,
    station_redos: usize,
    switch_end: Option<f64>,
    mode_rejected: bool,
    // Allow further reductions below the accepted-step ratio.
    error_rejected: bool,
    floor_redone: bool,
    floor_redos: u32,
    observed_floor: f64,
}

// Recomputed for each trial, including retries at the same endpoint.
struct Candidate {
    method: Integrator,
    implicit_fraction: f64,
    limits: StepControl,
    physical_minimum: f64,
    reserve: f64,
    end: f64,
    seconds: f64,
    detail: bool,
}

struct Accepted {
    values: Box<TransientResult>,
    error: Option<f64>,
    step: Candidate,
}

#[allow(clippy::too_many_arguments)]
fn integrate_inner(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    thermal_growth: ThermalGrowth,
    last_only: bool,
    mut observe: impl FnMut(&TransientState, &TimedSample, &TransientDiagnostics) -> bool,
    diagnostics: &mut TransientDiagnostics,
    #[cfg(test)] experiment: Option<front90::Experiment>,
    #[cfg(feature = "c12-prefix")] mut stock: Option<&mut stock::Slot>,
) -> Result<Option<TransientSeries>, SolveError> {
    if stamp.uses_parcel_volumes()
        || initial.quality.as_ref().is_some_and(|q| q.transport.parcel_volume_storage)
    {
        return Err(super::study::ill_posed(
            &stamp,
            "parcel volumes require direct implicit Euler steps",
            vec![],
        ));
    }
    let boundary = setup::initial_boundary(network, schedule, config, duration_s, &stamp)?;
    let (initial_equilibrium, initial_stations, initial_jump) =
        initial_equilibrium(network, schedule, config, initial, &boundary, &stamp)?;

    let mut run = Controller::new(
        network,
        schedule,
        config,
        initial,
        duration_s,
        &stamp,
        boundary,
        thermal_growth,
        diagnostics,
    )?;
    #[cfg(test)]
    {
        run.restart.experiment = experiment;
    }
    let mut samples: Vec<TimedSample> = Vec::new();
    #[cfg(feature = "c12-prefix")]
    let mut experiment = config
        .prefix
        .map(|lock| {
            lock.try_lock()
                .map_err(|_| ill_posed(&stamp, "busy C12 prefix", vec![]))
        })
        .transpose()?;

    #[cfg(feature = "c12-prefix")]
    if !run.restore(
        experiment.as_deref_mut(),
        stock.as_deref(),
        initial,
        &initial_equilibrium,
        &mut samples,
        &mut observe,
    )? {
        return Ok(None);
    }

    while run.time < duration_s {
        let start = samples.last();
        let origin = start.map_or_else(
            || ExitOrigin::initial(initial, initial_stations.as_ref()),
            |sample| ExitOrigin::accepted(&sample.values),
        );
        let floor = start.map_or(initial_equilibrium.inverse_cfl.as_ref(), |sample| {
            sample.values.inverse_cfl.as_ref()
        });

        let (interval, mut attempts) = run.begin(origin, floor, initial_jump);
        let accepted = run.solve(&interval, &mut attempts)?;
        let seconds = accepted.step.seconds;
        let sample = run.accept(&interval, &attempts, accepted);

        // Actions are visible in diagnostics before they affect the schedule.
        if !observe(origin.state, &sample, run.diagnostics) {
            return Ok(None);
        }
        run.publish(&mut samples, sample, seconds, last_only);
        #[cfg(feature = "c12-prefix")]
        run.checkpoint(
            experiment.as_deref_mut(),
            stock.as_deref_mut(),
            &samples,
            seconds,
            &attempts,
        )?;
        run.events.apply_actions(&mut run.study)?;
    }
    let Controller {
        accepted_steps,
        rejected_steps,
        study,
        diagnostics,
        ..
    } = run;
    #[cfg(feature = "c12-prefix")]
    if let Some(prefix) = experiment.as_mut() {
        prefix.finish(accepted_steps, study.stages, rejected_steps, &stamp)?;
    }
    Ok(Some(TransientSeries {
        initial_equilibrium,
        samples,
        accepted_steps,
        rejected_steps,
        step_reductions: std::mem::take(&mut diagnostics.step_reductions),
        implicit_stages: study.stages,
        restart_euler_steps: diagnostics.restart_euler_steps,
        embedded_rechecks: diagnostics.embedded_rechecks,
        station_switch_intervals: std::mem::take(&mut diagnostics.station_switch_intervals),
        events: std::mem::take(&mut diagnostics.events),
        conditional_monitoring: diagnostics.conditional_monitoring.take(),
        model_stamp: stamp,
    }))
}

fn interval_error(mut error: SolveError, start: f64, end: f64) -> SolveError {
    let reason = match &mut error {
        SolveError::NotConverged { reason, .. } | SolveError::IllPosed { reason, .. } => reason,
    };
    *reason = format!("time interval [{start:.9}, {end:.9}] s: {reason}");
    error
}

/// Most times the closure set may change within one step before the run is called ill posed.
const MAX_STATION_REDOS: usize = 2;

#[cfg(test)]
mod tests;
