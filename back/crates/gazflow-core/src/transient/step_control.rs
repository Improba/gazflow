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
    TransientConfig, TransientResult, TransientState, TransientStepper, UnresolvedEventReason,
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

mod error;
mod sizing;
mod trial;

use self::{error::*, sizing::*, trial::*};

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
    simulate_observed(network, schedule, config, initial, duration_s, stamp, |_| {})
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
    simulate_observed_with_diagnostics(network, schedule, config, initial, duration_s, stamp, observe)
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
    simulate_while(network, schedule, config, initial, duration_s, stamp, |sample, _| {
        observe(sample);
        true
    }).map(|series| series.expect("unconditional observer"))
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
    observe: impl FnMut(&TransientState, &TimedSample, &TransientDiagnostics) -> bool,
    diagnostics: &mut TransientDiagnostics,
) -> Result<Option<TransientSeries>, SolveError> {
    integrate_inner(
        network, schedule, config, initial, duration_s, stamp, thermal_growth, observe, diagnostics,
        #[cfg(feature = "c12-prefix")]
        None,
    )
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
    mut observe: impl FnMut(&TransientState, &TimedSample, &TransientDiagnostics) -> bool,
    diagnostics: &mut TransientDiagnostics,
    #[cfg(feature = "c12-prefix")] mut stock: Option<&mut Option<stock::Point>>,
) -> Result<Option<TransientSeries>, SolveError> {
    if !duration_s.is_finite() || duration_s <= 0.0 {
        return Err(ill_posed(&stamp, "invalid series duration in s", vec![]));
    }
    for knot in schedule.knots() {
        network
            .validate_transient(&knot.conditions)
            .map_err(|error| ill_posed(&stamp, &error, vec![error.object.clone()]))?;
    }
    let initial_conditions = schedule
        .sample(0.0)
        .map_err(|error| ill_posed(&stamp, error, vec![]))?;
    let boundary =
        TransientStepper::new(network, config).transport_boundary(&initial_conditions, &stamp)?;
    let (initial_equilibrium, initial_stations, initial_jump) =
        initial_equilibrium(network, schedule, config, initial, &boundary, &stamp)?;
    let options = stamp.solver_options();
    let controls = options.step_control;
    let first_step = config.initial_step_s.unwrap_or(controls.max_seconds);
    if !(first_step >= controls.min_seconds && first_step <= controls.max_seconds) {
        return Err(ill_posed(&stamp, "initial step outside study limits", vec![]));
    }
    super::windows::validate(&config.step_windows, duration_s, controls)
        .map_err(|why| ill_posed(&stamp, why, vec![]))?;
    if let Some(policy) = config.post_jump {
        policy.validate(controls).map_err(|why| ill_posed(&stamp, why, vec![]))?;
    }
    #[cfg(feature = "c12-prefix")]
    if config.prefix.is_some()
        && (config.post_jump.is_some() || !config.step_windows.is_empty() || config.initial_step_s.is_some())
    {
        return Err(ill_posed(&stamp, "C12 prefix does not carry local step limits or an initial step", vec![]));
    }
    let algebraic_momentum = network
        .elements
        .iter()
        .filter_map(|element| {
            let Element::Pipe { link, length_m, .. } = element else {
                return None;
            };
            (config
                .quasi_steady_below_m
                .is_some_and(|limit| length_m.metres() <= limit)
                && initial
                    .pipes
                    .get(&link.id)
                    .is_some_and(|points| points.len() == 2))
            .then_some(link.id.as_str())
        })
        .collect();
    let stepper = TransientStepper::new(network, config);
    let scheduled_compositions = schedule.injection_composition_knots();
    if !scheduled_compositions.is_empty() && config.hydraulic.quality.is_none() {
        return Err(ill_posed(
            &stamp,
            "scheduled injection compositions require quality tracking",
            vec![],
        ));
    }
    for id in scheduled_compositions
        .iter()
        .flat_map(|knot| knot.injection_composition.keys())
    {
        if !boundary.recipes.contains_key(id) {
            return Err(ill_posed(
                &stamp,
                "unknown scheduled injection node",
                vec![id.clone()],
            ));
        }
    }
    let scheduled_temperatures = schedule.injection_temperature_knots();
    if !scheduled_temperatures.is_empty() && config.hydraulic.thermal.is_none() {
        return Err(ill_posed(
            &stamp,
            "scheduled injection temperatures require thermal transport",
            vec![],
        ));
    }
    for id in scheduled_temperatures
        .iter()
        .flat_map(|knot| knot.injection_temperature_k.keys())
    {
        if !boundary.recipes.contains_key(id) {
            return Err(ill_posed(
                &stamp,
                "unknown scheduled thermal injection node",
                vec![id.clone()],
            ));
        }
    }
    let lagged_transport = if config.hydraulic.thermal.is_some() {
        true
    } else if let Some(quality) = &initial.quality {
        let reference = config.hydraulic.composition;
        boundary
            .recipes
            .values()
            .chain(quality.transport.nodes().values())
            .chain(
                scheduled_compositions
                    .iter()
                    .flat_map(|knot| knot.injection_composition.values()),
            )
            .any(|x| x != reference)
            || quality.transport.columns().values().any(|column| {
                column
                    .parcels()
                    .any(|batch| &batch.composition != reference)
            })
    } else {
        false
    };
    let mut study = ScheduledStepper {
        network,
        stepper,
        half_stepper: TransientStepper::new(network, config),
        schedule: schedule.clone(),
        boundary,
        stamp: &stamp,
        controls,
        lagged_transport,
        algebraic_momentum,
        fsal: None,
        stages: 0,
    };
    // Results on demand: only the output instants and the end get the detailed result.
    // Parcel and thermal transport read the detailed result of every stage, so they opt out.
    let on_demand = config.output_times_s.is_some()
        && initial.quality.is_none()
        && config.hydraulic.thermal.is_none();
    let mut output_times = config.output_times_s.clone().unwrap_or_default();
    output_times.sort_by(f64::total_cmp);
    let mut samples: Vec<TimedSample> = Vec::new();
    let mut accepted_steps = 0_usize;
    let mut rejected_steps = 0;
    let estimate_euler_recovery = controls.adaptive
        && options.integrator == Integrator::TrBdf2
        && initial.quality.is_none()
        && config.hydraulic.quality.is_none()
        && config.hydraulic.thermal.is_none()
        && controls.max_step_ratio > 1.0;
    let mut filtered_restart = false;
    let mut post_switch = false;
    // A discarded mode change is a time horizon only. Re-evaluate the active
    // equations on every Euler step, never copy the discarded solution.
    let mut mode_horizon: Option<f64> = None;
    let mut time = 0.0;
    let mut proposed = first_step;
    let mut last_seconds = None;
    // State just before the last declared discontinuity while the front behind it is still steep.
    let mut smoothing: Option<TransientState> = None;
    let mut smoothing_steps = 0;
    // Conditional events: armed flags, actions fired so far and the bracket being refined.
    let conditional = schedule.conditional_events();
    for event in conditional {
        event
            .check_network(network)
            .map_err(|(reason, object)| ill_posed(&stamp, reason, vec![object]))?;
    }
    diagnostics.conditional_monitoring = (!conditional.is_empty()).then(EventMonitoring::default);
    let mut armed: Vec<bool> = conditional
        .iter()
        .map(|event| event.value(initial).is_some_and(|value| !event.triggered(value)))
        .collect();
    // Physical action time, declaration index, and command.
    let mut actions: Vec<(f64, usize, &EventAction)> = Vec::new();
    // End of a trial on the triggered side and the finest tolerance of the events that crossed.
    let mut bracket: Option<(f64, f64)> = None;
    let mut actions_changed = false;
    #[cfg(feature = "c12-prefix")]
    let mut experiment = config.prefix.map(|lock| {
        lock.try_lock().map_err(|_| ill_posed(&stamp, "busy C12 prefix", vec![]))
    }).transpose()?;
    #[cfg(feature = "c12-prefix")]
    if let Some(prefix) = experiment.as_mut()
        && let Some(checkpoint) = prefix.enter(
            network, schedule, config, initial, duration_s, &stamp, &initial_equilibrium,
        )?
    {
        // Rebuild every observer in ordinary acceptance order on the original timeline.
        let mut previous = initial;
        for sample in &checkpoint.history {
            if !observe(previous, sample, diagnostics) {
                return Ok(None);
            }
            previous = &sample.values.state;
        }
        let last = checkpoint.history.last().expect("verified C12 history");
        samples.push(last.clone());
        time = last.time_s;
        accepted_steps = checkpoint.history.len();
        proposed = checkpoint.proposed;
        last_seconds = Some(checkpoint.last_seconds);
        study.stages = checkpoint.stages;
        study.stepper.cache = checkpoint.cache.clone();
    }
    #[cfg(feature = "c12-prefix")]
    if let Some(Some(point)) = stock.as_deref() {
        time = point.last.time_s;
        samples.push(point.last.clone());
        proposed = point.proposed;
        last_seconds = Some(point.seconds);
        accepted_steps = point.accepted;
        rejected_steps = point.rejected;
        *diagnostics = point.diagnostics.clone();
        study.stages = point.stages;
        study.stepper.cache = point.cache.clone();
    }
    let mut last_jump_s = 0.0;
    while time < duration_s {
        let start = samples.last();
        let origin = start.map_or_else(
            || ExitOrigin::initial(initial, initial_stations.as_ref()),
            |sample| ExitOrigin::accepted(&sample.values),
        );
        let previous = origin.state;
        let jump = study.schedule.jumps_at(time) || (time == 0.0 && initial_jump);
        if jump {
            last_jump_s = time;
        }
        if jump || mode_horizon.is_some_and(|upper| time >= upper) {
            mode_horizon = None;
        }
        if jump {
            smoothing = Some(previous.clone());
            smoothing_steps = 0;
        }
        let mut restart = jump || smoothing.is_some() || mode_horizon.is_some();
        if restart {
            filtered_restart = false;
        }
        let stop = study
            .schedule
            .next_break(time)
            .unwrap_or(duration_s)
            .min(duration_s);
        // A restart enforces the ratio even on fixed grids. Approach a
        // dated jump before reaching it instead of violating that ratio.
        let next_jump = config.post_jump
            .filter(|_| stop < duration_s && study.schedule.jumps_at(stop))
            .map(|policy| (stop - time, policy.max_seconds));
        let (stop, ceiling) =
            super::windows::limit(&config.step_windows, time, stop, controls.max_seconds);
        let ceiling = config.post_jump
            .filter(|rule| time - last_jump_s < rule.span_s)
            .map_or(ceiling, |rule| ceiling.min(rule.max_seconds));
        let ceiling = if let Some((until_jump, cap)) = next_jump {
            let ratio = controls.max_step_ratio;
            ceiling.min((until_jump * (1.0 - ratio.recip())).max(ratio * cap))
        } else {
            ceiling
        };
        let ceiling = if controls.adaptive && !config.step_windows.is_empty() {
            super::windows::approach(&config.step_windows, time, ceiling, controls.max_step_ratio)
        } else {
            ceiling
        };
        let remaining = stop - time;
        if jump {
            study.reset_factors();
            proposed = last_seconds.map_or(proposed, |h| h / controls.max_step_ratio);
        }
        if let Some((upper, tolerance)) = bracket {
            if time >= upper {
                bracket = None;
            } else if upper - time <= tolerance {
                proposed = upper - time;
            } else {
                proposed = (upper - time) / 2.0;
            }
        }
        let floor = start.map_or(initial_equilibrium.inverse_cfl.as_ref(), |sample| {
            sample.values.inverse_cfl.as_ref()
        });
        let mut attempt_seconds = proposed;
        if let Some(upper) = mode_horizon {
            attempt_seconds = attempt_seconds.min((upper - time) / controls.max_step_ratio);
        }
        if estimate_euler_recovery
            && !restart
            && bracket.is_none()
            && let Some(floor) = floor
        {
            let euler_floor = controls.min_seconds.max(step_above_floor(floor.seconds, time));
            let tr_floor = controls.min_seconds.max(
                step_above_floor(2.0 * floor.seconds / IMPLICIT_WEIGHT, time),
            );
            let return_to_tr = (controls.max_step_ratio * tr_floor).min(ceiling);
            if study.schedule.pressure_slope_break(time) {
                // A continuous pressure command can still abruptly change its forcing rate.
                filtered_restart = true;
                attempt_seconds = euler_floor;
            } else if filtered_restart && proposed >= return_to_tr {
                filtered_restart = false;
            }
            if stop < duration_s && !study.schedule.jumps_at(stop)
                && study.schedule.pressure_slope_break(stop)
            {
                // Approach the dated break geometrically so a short following step can
                // respect the ratio of accepted steps without any old-side trial rejection.
                let bound = if remaining > controls.max_step_ratio * euler_floor {
                    (remaining + euler_floor) * (1.0 - 1.0 / controls.max_step_ratio)
                } else {
                    remaining
                };
                attempt_seconds = attempt_seconds.min(bound);
                if attempt_seconds < return_to_tr {
                    filtered_restart = true;
                }
            }
        }
        let mut stopped = previous.logic_stopped_stations.clone();
        let mut station_redos = 0;
        let mut switch_end = None;
        let mut mode_rejected = mode_horizon.is_some();
        // After an error rejection the step may keep shrinking down to the study minimum.
        let mut error_rejected = bracket.is_some();
        // The candidate state may refuse a step that the state at the start of the step accepted.
        let mut floor_redone = false;
        // A thermal half step can expose a slower wave than the first trial.
        // Remember the measured stage floor during retries from this origin,
        // never across accepted steps. Bound the effort by one redo per stage.
        let thermal_doubling = controls.adaptive && config.hydraulic.thermal.is_some();
        let mut floor_redos = if thermal_doubling {
            3 * ScheduledStepper::stage_count(options.integrator)
        } else {
            1
        };
        let mut observed_floor = 0.0_f64;
        loop {
            let method = if restart || filtered_restart {
                Integrator::ImplicitEuler
            } else {
                options.integrator
            };
            let stage_fraction = if method == Integrator::TrBdf2 {
                IMPLICIT_WEIGHT
            } else {
                1.0
            };
            let implicit_fraction = if controls.adaptive && !restart && !filtered_restart {
                stage_fraction / 2.0
            } else {
                stage_fraction
            };
            study.stepper.estimate_euler_error =
                (filtered_restart && !restart) || mode_horizon.is_some();
            study.stepper.euler_error = None;
            let mut limits = controls;
            limits.max_seconds = ceiling;
            let mut floor_step = 0.0_f64;
            if let Some(floor) = floor {
                floor_step = step_above_floor(floor.seconds.max(observed_floor) / implicit_fraction, time);
                limits.min_seconds = limits.min_seconds.max(floor_step);
            }
            let physical_minimum = limits.min_seconds;
            // The step that follows a restart step uses the integrator of the study and its
            // larger floor: the room kept before a break must fit that step too.
            let mut reserve = physical_minimum;
            if restart && !filtered_restart && let Some(floor) = floor {
                let later_fraction = if options.integrator == Integrator::TrBdf2 {
                    if controls.adaptive { IMPLICIT_WEIGHT / 2.0 } else { IMPLICIT_WEIGHT }
                } else if controls.adaptive {
                    0.5
                } else {
                    1.0
                };
                reserve = reserve.max(step_above_floor(floor.seconds / later_fraction, time));
            }
            if let Some(last) = last_seconds {
                // The imposed-step mode may halve its step repeatedly after a Newton failure, and
                // the adaptive mode after an error rejection (successive reductions).
                if (controls.adaptive || restart) && !error_rejected {
                    limits.min_seconds = limits.min_seconds.max(last / controls.max_step_ratio);
                }
                // The growth cap yields to the inverse-CFL floor: after a restart on a short step,
                // the floor of the next state can exceed `ratio * last` by a rounding-level amount.
                let grown: f64 = last * controls.max_step_ratio;
                limits.max_seconds = limits.max_seconds.min(grown.max(floor_step));
            }
            if limits.min_seconds > remaining || limits.min_seconds > limits.max_seconds {
                let cause = floor.map_or_else(String::new, |floor| {
                    format!(
                        "; inverse CFL at {} requires each implicit stage above {:.9} s",
                        floor.pipe_cell, floor.seconds
                    )
                });
                return Err(ill_posed(
                    &stamp,
                    format!(
                        "at {time:.9} s cannot fit a step of at least {:.9} s before {stop:.9} s within the step limits{cause}",
                        limits.min_seconds
                    ),
                    vec![],
                ));
            }
            let seconds = fit_interval(remaining, attempt_seconds, limits, reserve, ceiling)
                .ok_or_else(|| ill_posed(&stamp, format!(
                    "at {time:.9} s cannot fit consecutive admissible steps before {stop:.9} s"
                ), vec![]))?;
            let (end, seconds) = step_end(time, stop, seconds, limits, reserve);
            if end <= time {
                return Err(ill_posed(
                    &stamp,
                    "step cannot advance time in floating point",
                    vec![],
                ));
            }
            // Refine against the same reserve as the next pass through this loop.
            // In particular, Euler may have to leave room for a TR-BDF2 half step.
            let retry = |proposed, retry_limits| {
                shorter_step(
                    time,
                    stop,
                    end,
                    proposed,
                    retry_limits,
                    reserve,
                    ceiling,
                )
            };
            let detail = !on_demand
                || end == duration_s
                || output_times
                    .binary_search_by(|time| time.total_cmp(&end))
                    .is_ok();
            if switch_end.is_some_and(|candidate| candidate != end) {
                // A calendar, event or Newton retry changes the endpoint. The old
                // decision was made there and cannot be carried back to this trial.
                stopped.clone_from(&previous.logic_stopped_stations);
                station_redos = 0;
                switch_end = None;
                study.reset_factors();
            }
            let trial = study.trial(time, end, origin, method, restart, detail, &stopped);
            let refusal = study.take_cfl_refusal();
            if let (Err(_), Some(ratio)) = (&trial, refusal) && floor_redos > 0 {
                // Inverse-CFL refusal on a state of this step: redo with the step that
                // clears the floor of the refusing state by the same margin.
                floor_redone = true;
                floor_redos -= 1;
                let redo = redo_after_refusal(seconds, ratio, time);
                if redo <= limits.max_seconds && redo < remaining {
                    if thermal_doubling {
                        observed_floor = observed_floor.max(seconds * ratio * implicit_fraction);
                    }
                    attempt_seconds = redo;
                    continue;
                }
            }
            match trial {
                Ok(Trial::Accepted(values, error, stages)) => {
                    let crossed: Vec<_> = conditional.iter().enumerate()
                        .filter(|(index, _)| armed[*index])
                        .filter_map(|(index, event)| {
                            event.value(&values.state)
                                .filter(|value| event.triggered(*value))
                                .map(|value| (index, value))
                        })
                        .collect();
                    let observed_seconds = end - time;
                    let mut interior_crossings = stages;
                    interior_crossings.retain(|(index, when)| {
                        armed[*index]
                            && crossed.binary_search_by_key(index, |(i, _)| *i).is_err()
                            && conditional[*index].value(&values.state).is_some()
                            && time < *when
                            && *when < end
                    });
                    let mut refine = limits;
                    refine.min_seconds = physical_minimum;
                    let first_interior = interior_crossings.iter()
                        .map(|(_, when)| *when)
                        .reduce(f64::min);
                    if let Some(when) = first_interior
                        && let Some(smaller) = retry(when - time, refine)
                    {
                        // A stage is only a witness. Retry with a possible accepted endpoint
                        // at that time before reporting a trigger or applying a command.
                        error_rejected = true;
                        study.reset_factors();
                        attempt_seconds = smaller;
                        continue;
                    }
                    if !crossed.is_empty() {
                        // The crossing lies in `[time, end]`: bisect the step down to the
                        // finest declared tolerance, unless the step limits forbid it.
                        let tolerance = crossed
                            .iter()
                            .map(|&(i, _)| conditional[i].time_tolerance_s)
                            .fold(f64::INFINITY, f64::min);
                        let smaller = if observed_seconds > tolerance {
                            retry(seconds / 2.0, refine)
                        } else {
                            None
                        };
                        if let Some(smaller) = smaller {
                            bracket = Some((end, tolerance));
                            error_rejected = true;
                            study.reset_factors();
                            attempt_seconds = smaller;
                            continue;
                        }
                        if let Some(event) = crossed.iter().map(|&(i, _)| &conditional[i])
                            .find(|event| !(end + event.delay_s).is_finite())
                        {
                            return Err(ill_posed(
                                &stamp, "conditional event action time is not finite",
                                vec![event.id.clone()],
                            ));
                        }
                        // All the triggers read the same accepted hydraulic state. Actions
                        // at the same instant are applied in declaration order afterward.
                        for &(i, value) in &crossed {
                            let event = &conditional[i];
                            armed[i] = false;
                            let action_time = end + event.delay_s;
                            let tolerance_met = observed_seconds <= event.time_tolerance_s;
                            if !tolerance_met
                                && let Some(monitoring) = &mut diagnostics.conditional_monitoring
                            {
                                monitoring.record(event, time, end, UnresolvedEventReason::TimeTolerance);
                            }
                            diagnostics.events.push(EventRecord {
                                event_id: event.id.clone(),
                                trigger_time_s: end,
                                bracket_start_s: time,
                                tolerance_met,
                                action_time_s: action_time,
                                trigger_value: value,
                            });
                            if action_time < duration_s {
                                actions.push((action_time, i, &event.action));
                                actions_changed = true;
                            }
                        }
                        bracket = None;
                    }
                    if let Some(monitoring) = &mut diagnostics.conditional_monitoring {
                        for (index, _) in interior_crossings {
                            monitoring.record(
                                &conditional[index], time, end, UnresolvedEventReason::InteriorWitness,
                            );
                        }
                    }
                    for (event, armed) in conditional.iter().zip(&mut armed) {
                        let observed = event.value(&values.state);
                        if (observed.is_none() || event.value(previous).is_none())
                            && let Some(monitoring) = &mut diagnostics.conditional_monitoring
                        {
                            monitoring.record(event, time, end, UnresolvedEventReason::MissingObservation);
                        }
                        if observed.is_none() {
                            *armed = false;
                        } else if !*armed && observed.is_some_and(|value| event.rearmed(value)) {
                            *armed = true;
                        }
                    }
                    let damped = thermal_doubling && method == Integrator::TrBdf2
                        && thermal_growth == ThermalGrowth::Damped;
                    let growth = error.map_or(1.0, |error| {
                        if damped {
                            // A resolved acoustic front can dominate the lagged thermal
                            // term. Dampen proposals only. The order used to test the
                            // two half steps and the reduction after refusal are unchanged.
                            let ratio = controls.max_step_ratio;
                            (0.9 / error.cbrt()).clamp(ratio.recip(), ratio)
                        } else {
                            resize_factor(error, method, lagged_transport, controls)
                        }
                    });
                    proposed = (seconds * growth).min(controls.max_seconds);
                    if damped && proposed < 2.0 * physical_minimum {
                        // Near the floor a tail below two minima cannot be split
                        // after a rejection. Spread the remaining time evenly
                        // when only two to four floor steps still fit. This is a
                        // proposal only: retries and new limits still apply.
                        let tail = stop - end;
                        let count = (tail / physical_minimum).floor();
                        if (2.0..=4.0).contains(&count) {
                            proposed = (tail / count).min(controls.max_seconds);
                        }
                    }
                    if !controls.adaptive && !restart {
                        proposed = (seconds * controls.max_step_ratio).min(controls.max_seconds);
                    }
                    post_switch = mode_rejected && values.active_mode_changed;
                    if post_switch || actions_changed {
                        mode_horizon = None;
                    }
                    let mut values = *values;
                    if stopped != previous.logic_stopped_stations {
                        for id in stopped.symmetric_difference(&previous.logic_stopped_stations) {
                            diagnostics
                                .station_switch_intervals
                                .push(StationSwitchInterval {
                                    station_id: id.clone(),
                                    start_time_s: time,
                                    end_time_s: end,
                                    logic_stopped: stopped.contains(id),
                                });
                        }
                        smoothing = Some(previous.clone());
                        smoothing_steps = 0;
                    }
                    if restart && let Some(reference) = &smoothing {
                        // Euler steps keep growing while the front stays steep, then TR-BDF2 resumes.
                        smoothing_steps += 1;
                        diagnostics.restart_euler_steps += 1;
                        if smoothing_steps < FRONT_MAX_EULER_STEPS && front_is_steep(&values.state, reference) {
                            proposed = (seconds * controls.max_step_ratio).min(controls.max_seconds);
                        } else {
                            smoothing = None;
                        }
                    }
                    values.stage_state = None;
                    let sample = TimedSample {
                        time_s: end,
                        integrator: method,
                        normalized_error: error,
                        detailed: detail || !on_demand,
                        values,
                    };
                    if !observe(previous, &sample, diagnostics) {
                        return Ok(None);
                    }
                    accepted_steps += 1;
                    samples.push(sample);
                    if config.retain_outputs_only && samples.len() >= 2 {
                        // The sample before the new one is only kept on the output grid.
                        let before = samples.len() - 2;
                        let on_grid = output_times
                            .binary_search_by(|time| time.total_cmp(&samples[before].time_s))
                            .is_ok();
                        if !on_grid {
                            samples.remove(before);
                        }
                    }
                    last_seconds = Some(seconds);
                    time = end;
                    #[cfg(feature = "c12-prefix")]
                    if let Some(prefix) = experiment.as_mut()
                        && time <= super::prefix::CUT
                    {
                        let clean = !filtered_restart && !post_switch && smoothing.is_none()
                            && !restart && !floor_redone && !mode_rejected && !error_rejected
                            && station_redos == 0 && study.fsal.is_none() && rejected_steps == 0
                            && diagnostics.step_reductions.is_empty()
                            && diagnostics.restart_euler_steps == 0;
                        prefix.accept(
                            samples.last().expect("accepted sample"), seconds, proposed, study.stages,
                            clean, &study.stepper.cache, &stamp,
                        )?;
                    }
                    // Exclusive to the fixed-step stock bench. A pending
                    // restart, unresolved event or derivative disallows reuse.
                    #[cfg(feature = "c12-prefix")]
                    if time == stock::CUT && let Some(slot) = stock.as_deref_mut()
                        && slot.is_none() && !filtered_restart && !post_switch
                        && smoothing.is_none() && mode_horizon.is_none()
                        && bracket.is_none() && !actions_changed && study.fsal.is_none()
                        && !study.stepper.estimate_euler_error && conditional.is_empty()
                    {
                        *slot = Some(stock::Point {
                            last: samples.last().expect("accepted step").clone(),
                            proposed, seconds, stages: study.stages, accepted: accepted_steps,
                            rejected: rejected_steps, diagnostics: diagnostics.clone(),
                            cache: study.stepper.cache.clone(),
                        });
                    }
                    if actions_changed {
                        actions_changed = false;
                        let rebuilt = schedule
                            .with_actions(&actions)
                            .map_err(|error| ill_posed(&stamp, error, vec![]))?;
                        for knot in rebuilt.knots() {
                            network.validate_transient(&knot.conditions).map_err(|error| {
                                ill_posed(&stamp, &error, vec![error.object.clone()])
                            })?;
                        }
                        study.schedule = rebuilt;
                    }
                    break;
                }
                Ok(Trial::ModeChange) => {
                    rejected_steps += 1;
                    restart = true;
                    mode_rejected = true;
                    if estimate_euler_recovery && floor.is_some() {
                        mode_horizon = Some(end);
                    }
                    filtered_restart = false;
                    study.reset_factors();
                    attempt_seconds = seconds / controls.max_step_ratio;
                }
                Ok(Trial::StationSwitch(next)) => {
                    // First seek a shorter endpoint with the old law. A decision
                    // at the end of a long step must not close the whole step
                    // when we can still resolve the approach to the boundary.
                    let mut refine = limits;
                    refine.min_seconds = physical_minimum;
                    if !jump
                        && station_redos == 0
                        && !floor_redone
                        && let Some(smaller) = retry(seconds / 2.0, refine)
                    {
                        error_rejected = true;
                        study.reset_factors();
                        attempt_seconds = smaller;
                        continue;
                    }
                    // Only the remaining interval is recomputed under the new
                    // law. A second change there must still pass the redo guard.
                    station_redos += 1;
                    if station_redos > MAX_STATION_REDOS {
                        let objects: Vec<_> =
                            next.symmetric_difference(&stopped).cloned().collect();
                        return Err(ill_posed(
                            &stamp,
                            format!(
                                "at {time:.9} s the closed stations changed more than {MAX_STATION_REDOS} times within one step"
                            ),
                            objects,
                        ));
                    }
                    switch_end = Some(end);
                    stopped = next;
                    mode_horizon = None;
                    restart = true;
                    filtered_restart = false;
                    error_rejected = true;
                    study.reset_factors();
                    attempt_seconds = seconds;
                }
                Ok(Trial::Rejected { error, embedded }) => {
                    rejected_steps += 1;
                    error_rejected = true;
                    // After a restart a sharp travelling front can make the raw
                    // embedded estimator overreact to a stiff component. Check this
                    // rejected interval by step doubling before shortening it. Reset
                    // the derivative so the retry must solve both half steps. Their
                    // own rejection follows normal error control, never this branch.
                    if embedded && diagnostics.restart_euler_steps > 0 {
                        diagnostics.embedded_rechecks += 1;
                        study.reset_factors();
                        attempt_seconds = seconds;
                        continue;
                    }
                    if estimate_euler_recovery && post_switch && !restart && !filtered_restart
                        && let Some(floor) = floor
                    {
                        // The failed first attempt respected the accepted-step ratio. A new
                        // active equation can reduce regularity, so retry under the Euler norm.
                        filtered_restart = true;
                        attempt_seconds = step_above_floor(floor.seconds, time);
                        continue;
                    }
                    limits.min_seconds = physical_minimum;
                    let proposed =
                        seconds * resize_factor(error, method, lagged_transport, controls);
                    let Some(smaller) = retry(proposed, limits) else {
                        let recovery = if filtered_restart { " (filtered recovery)" } else { "" };
                        let cfl = floor.map_or_else(String::new, |bound| format!(
                            "; inverse CFL at {} requires each implicit stage above {:.9} s",
                            bound.pipe_cell, bound.seconds,
                        ));
                        return Err(ill_posed(
                            &stamp,
                            format!(
                                "at {time:.9} s normalized local error {error:.6} exceeds 1 at the smallest admissible step ({seconds:.9} s); {method:?}{recovery}; study minimum {:.9} s; next calendar stop {stop:.9} s{cfl}",
                                controls.min_seconds,
                            ),
                            vec![],
                        ));
                    };
                    attempt_seconds = smaller;
                }
                Err(error @ SolveError::NotConverged { .. }) => {
                    // Adaptive control shrinks by its step ratio; the imposed-step mode halves.
                    let factor = if controls.adaptive {
                        controls.max_step_ratio
                    } else {
                        2.0
                    };
                    // During a restart the ratio window around the last step must not block the
                    // reduction: it may fall to the physical minimum like after an error rejection.
                    if restart {
                        limits.min_seconds = physical_minimum;
                    }
                    let Some(smaller) = retry(seconds / factor, limits) else {
                        return Err(interval_error(error, time, end));
                    };
                    rejected_steps += 1;
                    if !controls.adaptive {
                        diagnostics.step_reductions.push(StepReduction {
                            time_s: time,
                            failed_seconds: seconds,
                            retried_seconds: smaller,
                        });
                    }
                    attempt_seconds = smaller;
                    error_rejected = true;
                    study.reset_factors();
                }
                Err(error) => return Err(interval_error(error, time, end)),
            }
        }
    }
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
