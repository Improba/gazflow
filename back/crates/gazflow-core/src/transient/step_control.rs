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
    integrator::{IMPLICIT_WEIGHT, TR_BDF2_GAMMA},
    mode_change::counted_change_between,
    quality::TransportBoundary,
    study::{ExitOrigin, ModeSnapshot, ill_posed, initial_equilibrium},
};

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
    /// Firings of the conditional events, in the order of their trigger instants.
    pub events: Vec<EventRecord>,
    /// Threshold evidence at numerical observations, present when monitoring is configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_monitoring: Option<EventMonitoring>,
    pub model_stamp: ModelStamp,
}

/// Diagnostics recorded before a transient calculation stopped.
#[derive(Debug, Default, Serialize)]
pub struct TransientDiagnostics {
    pub step_reductions: Vec<StepReduction>,
    pub restart_euler_steps: u32,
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
    observe: impl FnMut(&TimedSample, &TransientDiagnostics) -> bool,
) -> Result<Option<TransientSeries>, Box<InterruptedTransient>> {
    let mut diagnostics = TransientDiagnostics::default();
    integrate_observed(
        network,
        schedule,
        config,
        initial,
        duration_s,
        stamp,
        observe,
        &mut diagnostics,
    )
    .map_err(|error| Box::new(InterruptedTransient { error, diagnostics }))
}

#[allow(clippy::too_many_arguments)]
fn integrate_observed(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    duration_s: f64,
    stamp: ModelStamp,
    mut observe: impl FnMut(&TimedSample, &TransientDiagnostics) -> bool,
    diagnostics: &mut TransientDiagnostics,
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
    let boundary = TransientStepper::new(network, config)
        .transport_boundary(&initial_conditions, &stamp)?;
    let (initial_equilibrium, initial_stations) = initial_equilibrium(
        network,
        &initial_conditions,
        config,
        initial,
        &boundary.recipes,
        &stamp,
    )?;
    let options = stamp.solver_options();
    let controls = options.step_control;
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
    let mut time = 0.0;
    let mut proposed = controls.max_seconds;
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
        for sample in &checkpoint.history {
            if !observe(sample, diagnostics) {
                return Ok(None);
            }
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
    while time < duration_s {
        let start = samples.last();
        let origin = start.map_or_else(
            || ExitOrigin::initial(initial, initial_stations.as_ref()),
            |sample| ExitOrigin::accepted(&sample.values),
        );
        let previous = origin.state;
        let jump = study.schedule.jumps_at(time);
        if jump {
            smoothing = Some(previous.clone());
            smoothing_steps = 0;
        }
        let mut restart = jump || smoothing.is_some();
        if restart {
            filtered_restart = false;
        }
        let stop = study
            .schedule
            .next_break(time)
            .unwrap_or(duration_s)
            .min(duration_s);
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
        if estimate_euler_recovery
            && !restart
            && bracket.is_none()
            && let Some(floor) = floor
        {
            let euler_floor = controls.min_seconds.max(step_above_floor(floor.seconds, time));
            let tr_floor = controls.min_seconds.max(
                step_above_floor(2.0 * floor.seconds / IMPLICIT_WEIGHT, time),
            );
            let return_to_tr = (controls.max_step_ratio * tr_floor).min(controls.max_seconds);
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
        let mut mode_rejected = false;
        // After an error rejection the step may keep shrinking down to the study minimum.
        let mut error_rejected = bracket.is_some();
        // The candidate state may refuse a step that the state at the start of the step accepted.
        let mut floor_redone = false;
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
            study.stepper.estimate_euler_error = filtered_restart && !restart;
            study.stepper.euler_error = None;
            let mut limits = controls;
            let mut floor_step = 0.0_f64;
            if let Some(floor) = floor {
                floor_step = step_above_floor(floor.seconds / implicit_fraction, time);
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
            let seconds = fit_interval(remaining, attempt_seconds, limits, reserve, controls.max_seconds)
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
                    controls.max_seconds,
                )
            };
            let detail = !on_demand
                || end == duration_s
                || output_times
                    .binary_search_by(|time| time.total_cmp(&end))
                    .is_ok();
            let trial = study.trial(time, end, origin, method, restart, detail, &stopped);
            let refusal = study.take_cfl_refusal();
            if let (Err(_), Some(ratio), false) = (&trial, refusal, floor_redone) {
                // Inverse-CFL refusal on a state of this step: redo once with the step that
                // clears the floor of the refusing state by the same margin.
                floor_redone = true;
                let redo = redo_after_refusal(seconds, ratio, time);
                if redo <= limits.max_seconds && redo < remaining {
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
                    let growth = error.map_or(1.0, |error| {
                        resize_factor(error, method, lagged_transport, controls)
                    });
                    proposed = (seconds * growth).min(controls.max_seconds);
                    if !controls.adaptive && !restart {
                        proposed = (seconds * controls.max_step_ratio).min(controls.max_seconds);
                    }
                    post_switch = mode_rejected && values.active_mode_changed;
                    let mut values = *values;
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
                    if !observe(&sample, diagnostics) {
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
                    filtered_restart = false;
                    study.reset_factors();
                    attempt_seconds = seconds / controls.max_step_ratio;
                }
                Ok(Trial::StationSwitch(next)) => {
                    // A closure or reopening is a jump of the station flow: redo the same interval
                    // with the new set and arm the Euler restart after a discontinuity.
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
                    stopped = next;
                    restart = true;
                    filtered_restart = false;
                    smoothing = Some(previous.clone());
                    smoothing_steps = 0;
                    study.reset_factors();
                    attempt_seconds = seconds;
                }
                Ok(Trial::Rejected(error)) => {
                    rejected_steps += 1;
                    error_rejected = true;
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
        events: std::mem::take(&mut diagnostics.events),
        conditional_monitoring: diagnostics.conditional_monitoring.take(),
        model_stamp: stamp,
    }))
}

/// Relative margin above the inverse-CFL floor (`07-numerics.md`). The floor is read on the state
/// at the start of the step but also checked on the candidate state, where it can be slightly
/// larger; a step set exactly on the first floor is then refused. The margin dominates that
/// variation, measured on GasLib-4197 at the order of 1e-8 per step reduction.
const INVERSE_CFL_MARGIN: f64 = 1e-6;

/// Smallest step set above an inverse-CFL `bound`: the relative margin, plus a few ulps of the
/// absolute time so that the end of the step moves in floating point.
fn step_above_floor(bound: f64, time: f64) -> f64 {
    bound * (1.0 + INVERSE_CFL_MARGIN) + 8.0 * f64::EPSILON * (time + bound).max(1.0)
}

/// Step redone after a refusal on a state of the step: the received `seconds` scaled by the
/// refusing floor over the received stage (`ratio`), with the same margin.
fn redo_after_refusal(seconds: f64, ratio: f64, time: f64) -> f64 {
    step_above_floor(seconds * ratio, time)
}

/// Pipes with fewer cells cannot resolve a front: smoothing them never ends.
const FRONT_MIN_CELLS: usize = 21;
/// Largest share of the pressure change along a pipe that one cell may carry before the front is
/// called steep: the larger of this floor and `FRONT_UNIFORM_FACTOR` times the mean share
/// `1 / (N - 1)`, so that a smooth non-uniform profile is not mistaken for a front on a pipe of 22
/// to 40 points, where the mean share is already 2.5 to 4.8 %.
const FRONT_MAX_CELL_SHARE: f64 = 0.05;
/// A cell must carry this multiple of the mean share `1 / (N - 1)` to be called a front.
const FRONT_UNIFORM_FACTOR: f64 = 3.0;
/// Pressure changes below this fraction of the pipe pressure are not fronts.
const FRONT_MIN_CHANGE: f64 = 1e-5;
/// Bound on the Euler run after one discontinuity, a guard that the criterion is not expected to reach.
const FRONT_MAX_EULER_STEPS: usize = 64;

/// True while a pipe of at least `FRONT_MIN_CELLS` cells carries a pressure change since the
/// discontinuity that one cell holds in more than `max(FRONT_MAX_CELL_SHARE, 3 / (N - 1))` of the
/// total variation.
fn front_is_steep(state: &TransientState, reference: &TransientState) -> bool {
    state.pipes.iter().any(|(id, points)| {
        let Some(before) = reference.pipes.get(id) else {
            return false;
        };
        if points.len() <= FRONT_MIN_CELLS || points.len() != before.len() {
            return false;
        }
        let change: Vec<f64> = points
            .iter()
            .zip(before)
            .map(|(a, b)| a.pressure_pa_abs - b.pressure_pa_abs)
            .collect();
        let (mut total, mut largest) = (0.0_f64, 0.0_f64);
        for pair in change.windows(2) {
            let step = (pair[1] - pair[0]).abs();
            total += step;
            largest = largest.max(step);
        }
        let scale = points.iter().map(|p| p.pressure_pa_abs).sum::<f64>() / points.len() as f64;
        let share = FRONT_MAX_CELL_SHARE.max(FRONT_UNIFORM_FACTOR / (points.len() - 1) as f64);
        total > FRONT_MIN_CHANGE * scale && largest > share * total
    })
}

fn interval_error(mut error: SolveError, start: f64, end: f64) -> SolveError {
    let reason = match &mut error {
        SolveError::NotConverged { reason, .. } | SolveError::IllPosed { reason, .. } => reason,
    };
    *reason = format!("time interval [{start:.9}, {end:.9}] s: {reason}");
    error
}

/// Refuse reductions that cannot advance to a strictly earlier representable endpoint.
/// A smaller duration alone is insufficient after calendar fitting or floating-point rounding.
fn shorter_step(
    time: f64,
    stop: f64,
    end: f64,
    proposed: f64,
    limits: StepControl,
    reserve: f64,
    ceiling: f64,
) -> Option<f64> {
    let candidate = fit_interval(stop - time, proposed, limits, reserve, ceiling)?;
    let (next_end, seconds) = step_end(time, stop, candidate, limits, reserve);
    (time < next_end && next_end < end).then_some(seconds)
}

fn fit_interval(
    remaining: f64,
    proposed: f64,
    limits: StepControl,
    physical_minimum: f64,
    study_ceiling: f64,
) -> Option<f64> {
    let choice = fit_next_step(remaining, proposed, limits, physical_minimum);
    if limits.adaptive {
        return choice;
    }
    // Reserve the absolute-time roundoff allowance through the end of the interval.
    // The physical floor used to accept a step is still evaluated on its actual state.
    let later_floor = physical_minimum + 8.0 * f64::EPSILON * remaining;
    if choice.is_some_and(|step| {
        let tail = remaining - step;
        tail == 0.0 || (tail / study_ceiling).ceil() <= (tail / later_floor).floor()
    }) {
        return choice;
    }
    // A projected floor can change on the next state. If there is no witness at
    // these fixed bounds, retain the local rule and its physical checks.
    fit_even_tail(remaining, limits, later_floor, study_ceiling).or(choice)
}

/// Try an admissible first step followed by equal steps at the projected fixed bounds.
/// The first-step and tail bounds also impose the ratio at their interface.
fn fit_even_tail(remaining: f64, limits: StepControl, floor: f64, ceiling: f64) -> Option<f64> {
    let ratio = limits.max_step_ratio;
    let first_min = limits.min_seconds.max(floor / ratio);
    let first_max = limits.max_seconds.min(ceiling * ratio);
    if first_min > first_max || floor > ceiling {
        return None;
    }
    let tail_min = floor.max(first_min / ratio);
    let tail_max = ceiling.min(first_max * ratio);
    // For n tail steps, the extreme totals occur at the extreme feasible first steps.
    let n = ((remaining - first_max) / tail_max).ceil().max(1.0);
    if !n.is_finite() || remaining < first_min + n * tail_min {
        return None;
    }
    let low = first_min
        .max(remaining - n * ceiling)
        .max(remaining / (1.0 + n * ratio));
    let high = first_max
        .min(remaining - n * floor)
        .min(remaining / (1.0 + n / ratio));
    if low > high {
        return None;
    }
    let first = (remaining / (1.0 + n)).clamp(low, high);
    let later = (remaining - first) / n;
    (later >= floor.max(first / ratio) && later <= ceiling.min(first * ratio)).then_some(first)
}

fn fit_next_step(
    remaining: f64,
    proposed: f64,
    limits: StepControl,
    physical_minimum: f64,
) -> Option<f64> {
    let candidate = proposed.clamp(limits.min_seconds, limits.max_seconds);
    if remaining <= candidate {
        return Some(remaining);
    }
    // Leave room for another step that respects both the physical floor and the ratio.
    let split = candidate
        .min(remaining - physical_minimum)
        .min(remaining / (1.0 + limits.max_step_ratio.recip()));
    if split >= limits.min_seconds {
        Some(split)
    } else if remaining <= limits.max_seconds {
        Some(remaining)
    } else {
        None
    }
}

fn step_end(
    time: f64,
    stop: f64,
    seconds: f64,
    limits: StepControl,
    physical_minimum: f64,
) -> (f64, f64) {
    if seconds >= stop - time {
        return (stop, seconds);
    }
    let end = time + seconds;
    // Rounding the end time up can consume the room reserved by fit_interval.
    // Move the split one float earlier only when both steps still meet the limits.
    if end < stop && stop - end < physical_minimum.max(seconds / limits.max_step_ratio) {
        let earlier = end.next_down();
        let elapsed = earlier - time;
        let remaining = stop - earlier;
        if elapsed >= limits.min_seconds
            && remaining >= physical_minimum.max(elapsed / limits.max_step_ratio)
            && remaining <= limits.max_seconds.min(elapsed * limits.max_step_ratio)
        {
            return (earlier, elapsed);
        }
    }
    (end, seconds)
}

fn resize_factor(error: f64, method: Integrator, quality: bool, controls: StepControl) -> f64 {
    let exponent = -1.0 / (order(method, quality) + 1.0);
    (0.9 * error.powf(exponent)).clamp(controls.max_step_ratio.recip(), controls.max_step_ratio)
}

fn order(method: Integrator, lagged_transport: bool) -> f64 {
    match (method, lagged_transport) {
        (Integrator::TrBdf2, false) => 2.0,
        // The lagged parcel coupling brings the coupled method to order one.
        _ => 1.0,
    }
}

enum Trial {
    Accepted(Box<TransientResult>, Option<f64>, Vec<(usize, f64)>),
    Rejected(f64),
    ModeChange,
    /// The set of stations closed for a reversed pressure rise changed: redo the interval with it.
    StationSwitch(BTreeSet<String>),
}

/// Most times the closure set may change within one step before the run is called ill posed.
const MAX_STATION_REDOS: usize = 2;

struct ScheduledStepper<'a, 'study> {
    network: &'a Network,
    stepper: TransientStepper<'a, 'study>,
    half_stepper: TransientStepper<'a, 'study>,
    schedule: BoundarySchedule,
    boundary: TransportBoundary,
    stamp: &'a ModelStamp,
    controls: StepControl,
    lagged_transport: bool,
    algebraic_momentum: BTreeSet<&'a str>,
    /// Step derivative `h·f` of the last accepted state, for the embedded estimator.
    fsal: Option<Fsal>,
    stages: u32,
}

/// `z₃ = h·f(y_{n+1})` of the last accepted TR-BDF2 step, which is `z₁` of the next one.
struct Fsal {
    z3: Vec<f64>,
    seconds: f64,
}

impl ScheduledStepper<'_, '_> {
    /// Largest `floor / received stage` ratio of the inverse-CFL refusals since the last call.
    fn take_cfl_refusal(&mut self) -> Option<f64> {
        let full = self.stepper.take_cfl_refusal();
        let half = self.half_stepper.take_cfl_refusal();
        match (full, half) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    fn reset_factors(&mut self) {
        self.stepper.reset_factors();
        self.half_stepper.reset_factors();
        self.fsal = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn trial(
        &mut self,
        time: f64,
        end: f64,
        origin: ExitOrigin<'_>,
        method: Integrator,
        restart: bool,
        detail: bool,
        stopped: &BTreeSet<String>,
    ) -> Result<Trial, SolveError> {
        let previous = origin.state;
        // Only the state that becomes the step result needs the full result of its last stage:
        // the other stages and the trial solutions keep what the control and the error checks use.
        let embedded = self.controls.error_estimator == ErrorEstimator::Embedded
            && method == Integrator::TrBdf2
            && !restart
            && self.controls.adaptive
            && !self.lagged_transport;
        if !embedded {
            // Euler restarts and non-TR-BDF2 steps give no derivative for the next step.
            self.fsal = None;
        }
        let use_embedded = embedded && self.fsal.is_some();
        let published_full = (restart
            || !self.controls.adaptive
            || use_embedded
            || self.stepper.estimate_euler_error)
            && detail;
        self.stages += Self::stage_count(method);
        let full = Self::advance(
            &mut self.stepper,
            &self.schedule,
            &self.boundary,
            self.stamp,
            time..end,
            origin,
            method,
            published_full,
            stopped,
        )?;
        if let Some(next) = self.station_switch(end, stopped, &full)? {
            return Ok(Trial::StationSwitch(next));
        }
        if !restart && full.active_mode_changed {
            return Ok(Trial::ModeChange);
        }
        if restart || !self.controls.adaptive {
            let stages = self.stage_crossings(&[(
                time + TR_BDF2_GAMMA * (end - time),
                full.stage_state.as_deref(),
            )]);
            return Ok(Trial::Accepted(Box::new(full), None, stages));
        }
        if self.stepper.estimate_euler_error {
            let error = self.stepper.euler_error.take().ok_or_else(|| {
                ill_posed(self.stamp, "missing filtered Euler error estimate", vec![])
            })?;
            return if error <= 1.0 {
                Ok(Trial::Accepted(Box::new(full), Some(error), Vec::new()))
            } else {
                Ok(Trial::Rejected(error))
            };
        }
        if use_embedded {
            let stages = self.stage_crossings(&[(
                time + TR_BDF2_GAMMA * (end - time),
                full.stage_state.as_deref(),
            )]);
            return self.embedded_outcome(full, previous, end - time, stages);
        }
        let middle = time + (end - time) / 2.0;
        self.stages += 2 * Self::stage_count(method);
        let first = Self::advance(
            &mut self.half_stepper,
            &self.schedule,
            &self.boundary,
            self.stamp,
            time..middle,
            origin,
            method,
            false,
            stopped,
        )?;
        let mut second = Self::advance(
            &mut self.half_stepper,
            &self.schedule,
            &self.boundary,
            self.stamp,
            middle..end,
            ExitOrigin::accepted(&first),
            method,
            detail,
            stopped,
        )?;
        if let Some(next) = self.station_switch(end, stopped, &second)? {
            return Ok(Trial::StationSwitch(next));
        }
        if first.active_mode_changed
            || second.active_mode_changed
            || counted_change_between(full.state.modes.as_ref(), second.state.modes.as_ref())
        {
            return Ok(Trial::ModeChange);
        }
        let error = error_estimate(&full, &second, self.controls, &self.algebraic_momentum)
            / (2_f64.powf(order(method, self.lagged_transport)) - 1.0);
        if error > 1.0 {
            return Ok(Trial::Rejected(error));
        }
        if embedded {
            self.fsal = self.stage_derivative_of(&second, &first.state, (end - time) / 2.0);
        }
        let stages = self.stage_crossings(&[
            (time + TR_BDF2_GAMMA * (middle - time), first.stage_state.as_deref()),
            (middle, Some(&first.state)),
            (middle + TR_BDF2_GAMMA * (end - middle), second.stage_state.as_deref()),
        ]);
        if let Some((mut initial, final_quality)) = first.quality.zip(second.quality.as_mut()) {
            initial
                .balance
                .accumulate(std::mem::take(&mut final_quality.balance));
            final_quality.balance = initial.balance;
        }
        if let Some((initial, final_thermal)) = first.thermal.zip(second.thermal.as_mut()) {
            final_thermal.prepend(initial);
        }
        second.linepack_change_kg += first.linepack_change_kg;
        second.net_boundary_mass_kg += first.net_boundary_mass_kg;
        // Step doubling accepts the two half steps, never the full trial.
        if let Some(last) = &mut second.exit_mass_kg {
            last.retain(|id, kg| {
                let Some(before) = first.exit_mass_kg.as_ref().and_then(|values| values.get(id))
                else {
                    return false;
                };
                *kg += before;
                kg.is_finite()
            });
        }
        second.linepack_balance_error_kg += first.linepack_balance_error_kg;
        second.linepack_relative_imbalance = second
            .linepack_relative_imbalance
            .max(first.linepack_relative_imbalance);
        second.cell_balance.max_error_kg_s = second
            .cell_balance
            .max_error_kg_s
            .max(first.cell_balance.max_error_kg_s);
        second.cell_balance.max_relative_to_dynamic_terms = second
            .cell_balance
            .max_relative_to_dynamic_terms
            .max(first.cell_balance.max_relative_to_dynamic_terms);
        second.numeric_factorizations += first.numeric_factorizations + full.numeric_factorizations;
        Ok(Trial::Accepted(Box::new(second), Some(error), stages))
    }

    /// The earliest interior witness for each event, using only the trial's retained path.
    fn stage_crossings(&self, stages: &[(f64, Option<&TransientState>)]) -> Vec<(usize, f64)> {
        self.schedule
            .conditional_events()
            .iter()
            .enumerate()
            .filter_map(|(index, event)| {
                stages.iter().find_map(|(when, state)| {
                    state.and_then(|state| event.value(state))
                        .filter(|value| event.triggered(*value))
                        .map(|_| (index, *when))
                })
            })
            .collect()
    }

    /// The closure set read on a converged result at `end` (fiche 3.4 and 4.3), when it differs
    /// from `stopped`. Stations that are no longer candidates leave the set.
    fn station_switch(
        &self,
        end: f64,
        stopped: &BTreeSet<String>,
        result: &TransientResult,
    ) -> Result<Option<BTreeSet<String>>, SolveError> {
        let conditions = self
            .schedule
            .interval_end(end)
            .map_err(|error| ill_posed(self.stamp, error, vec![]))?;
        let candidates = station_modes::candidates(self.network, &conditions);
        if candidates.is_empty() && stopped.is_empty() {
            return Ok(None);
        }
        let tolerance = self.stamp.solver_options().relative_tolerance;
        let pressures = &result.state.pressure_pa_abs;
        let next: BTreeSet<String> = candidates
            .iter()
            .filter_map(|link| {
                let (inlet, outlet) = (*pressures.get(&link.from)?, *pressures.get(&link.to)?);
                let closed = if stopped.contains(&link.id) {
                    !station_modes::reopened(tolerance, inlet, outlet)
                } else {
                    station_modes::reversed(tolerance, inlet, outlet)
                };
                closed.then(|| link.id.clone())
            })
            .collect();
        Ok((next != *stopped).then_some(next))
    }

    fn stage_count(method: Integrator) -> u32 {
        if method == Integrator::TrBdf2 { 2 } else { 1 }
    }

    /// Error of a TR-BDF2 step by the embedded third-order pair, with no further solve.
    fn embedded_outcome(
        &mut self,
        mut full: TransientResult,
        previous: &TransientState,
        seconds: f64,
        stages: Vec<(usize, f64)>,
    ) -> Result<Trial, SolveError> {
        let fsal = self.fsal.take().expect("derivative of the previous step");
        let stage = full.stage_state.take().expect("TR-BDF2 stage state");
        let start = components(previous, &self.controls, &self.algebraic_momentum);
        let middle = components(&stage, &self.controls, &self.algebraic_momentum);
        let end = components(&full.state, &self.controls, &self.algebraic_momentum);
        if start.len() != fsal.z3.len() || start.len() != end.len() || start.len() != middle.len()
        {
            return Err(ill_posed(
                self.stamp,
                "embedded error estimator: component count changed between steps",
                vec![],
            ));
        }
        let ratio = seconds / fsal.seconds;
        let mut error: f64 = 0.0;
        let mut z3 = Vec::with_capacity(start.len());
        for (i, ((y0, floor), ((yg, _), (y1, _)))) in start.iter().zip(middle.iter().zip(&end)).enumerate() {
            let (estimate, next) = embedded_estimate(*y0, *yg, *y1, ratio * fsal.z3[i]);
            error = error.max(estimate.abs() / (floor + self.controls.relative_tolerance * y1.abs()));
            z3.push(next);
        }
        if !error.is_finite() {
            return Err(ill_posed(self.stamp, "nonfinite embedded error estimate", vec![]));
        }
        if error > 1.0 {
            // The state stays the same, so its derivative remains valid for the retry.
            self.fsal = Some(fsal);
            return Ok(Trial::Rejected(error));
        }
        self.fsal = Some(Fsal { z3, seconds });
        Ok(Trial::Accepted(Box::new(full), Some(error), stages))
    }

    /// Derivative history of a step taken with step doubling, from its last half step.
    fn stage_derivative_of(
        &self,
        second: &TransientResult,
        before: &TransientState,
        seconds: f64,
    ) -> Option<Fsal> {
        let stage = second.stage_state.as_deref()?;
        let start = components(before, &self.controls, &self.algebraic_momentum);
        let middle = components(stage, &self.controls, &self.algebraic_momentum);
        let end = components(&second.state, &self.controls, &self.algebraic_momentum);
        (start.len() == middle.len() && start.len() == end.len()).then(|| Fsal {
            z3: start
                .iter()
                .zip(&middle)
                .zip(&end)
                .map(|(((y0, _), (yg, _)), (y1, _))| stage_derivative(*y0, *yg, *y1))
                .collect(),
            seconds,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn advance(
        stepper: &mut TransientStepper<'_, '_>,
        schedule: &BoundarySchedule,
        base_boundary: &TransportBoundary,
        stamp: &ModelStamp,
        interval: std::ops::Range<f64>,
        origin: ExitOrigin<'_>,
        method: Integrator,
        publish: bool,
        stopped: &BTreeSet<String>,
    ) -> Result<TransientResult, SolveError> {
        let previous = origin.state;
        let seconds = interval.end - interval.start;
        let stamp = stamp.with_integrator(method);
        let declared = schedule
            .interval_end(interval.end)
            .map_err(|error| ill_posed(&stamp, error, vec![]))?;
        let mut final_conditions = declared.clone();
        force_stopped(&mut final_conditions, stopped);
        let recipes = schedule
            .interval_end_injection_composition(interval.end)
            .filter(|overrides| !overrides.is_empty());
        let temperatures = schedule
            .interval_end_injection_temperature(interval.end)
            .filter(|overrides| !overrides.is_empty());
        let mut overridden;
        let boundary = if recipes.is_some() || temperatures.is_some() {
            overridden = base_boundary.clone();
            overridden.recipes.extend(
                recipes
                    .into_iter()
                    .flatten()
                    .map(|(id, mix)| (id.clone(), *mix)),
            );
            overridden.temperatures.extend(
                temperatures
                    .into_iter()
                    .flatten()
                    .map(|(id, t)| (id.clone(), *t)),
            );
            &overridden
        } else {
            base_boundary
        };
        let solution = match method {
            Integrator::ImplicitEuler => {
                stepper.euler_with_boundary(
                    &final_conditions,
                    previous,
                    seconds,
                    boundary,
                    stamp,
                    publish,
                )
            }
            Integrator::TrBdf2 => {
                let mut intermediate = schedule
                    .sample(interval.start + TR_BDF2_GAMMA * seconds)
                    .map_err(|error| ill_posed(&stamp, error, vec![]))?;
                force_stopped(&mut intermediate, stopped);
                stepper.tr_bdf2_with_boundary(
                    &intermediate,
                    &final_conditions,
                    origin,
                    seconds,
                    boundary,
                    stamp,
                    publish,
                )
            }
        }?;
        let mut result = solution.into_values();
        result.state.logic_stopped_stations.clone_from(stopped);
        if !stopped.is_empty() {
            publish_closed(&mut result, previous, &declared, stopped);
        }
        Ok(result)
    }
}

/// Forces the stations closed by the pressure-reversal rule to `Stopped`.
fn force_stopped(conditions: &mut SimulationConditions, stopped: &BTreeSet<String>) {
    for id in stopped {
        if conditions.stations.get(id).and_then(StationControl::operation).is_some() {
            conditions
                .stations
                .insert(id.clone(), StationControl::Stopped);
        }
    }
}

/// Publishes a closed station like the stationary closure: the declared command and the
/// `BelowSuction` equation. The mode snapshots and the mode-change flag follow.
fn publish_closed(
    result: &mut TransientResult,
    previous: &TransientState,
    declared: &SimulationConditions,
    stopped: &BTreeSet<String>,
) {
    for id in stopped {
        if let Some(service) = declared.stations.get(id).and_then(StationControl::operation)
            && let Some(report) = result.hydraulics.compressor_stations.get_mut(id)
        {
            report.active_equation = StationEquation::BelowSuction;
            report.configuration_id = Some(service.configuration_id.to_owned());
            report.setpoint = Some(service.setpoint.clone());
        }
    }
    result.state.modes = Some(ModeSnapshot::from_hydraulics(&result.hydraulics));
    if let Some(middle) = result.stage_state.as_mut() {
        // The intermediate stage ran under the same closure set: only the stopped stations change.
        if let Some(modes) = middle.modes.as_mut() {
            for id in stopped {
                if let Some(entry) = result.state.modes.as_ref().and_then(|m| m.stations.get(id)) {
                    modes.stations.insert(id.clone(), *entry);
                }
            }
        }
    }
    let changed = |before: &TransientState, after: &TransientState| {
        before.modes.is_some()
            && counted_change_between(before.modes.as_ref(), after.modes.as_ref())
    };
    result.active_mode_changed = match result.stage_state.as_deref() {
        Some(middle) => changed(previous, middle) || changed(middle, &result.state),
        None => changed(previous, &result.state),
    };
}

/// Weight of the explicit stages in the TR-BDF2 update, `√2/4`.
const EXPLICIT_WEIGHT: f64 = std::f64::consts::SQRT_2 / 4.0;

/// `z₃ = h·f(y_{n+1})` of a TR-BDF2 step from its three states. The update
/// `y_{n+1} = y_n + w·z₁ + w·z₂ + d·z₃` with `y_γ = y_n + d·z₁ + d·z₂` eliminates `z₁` and `z₂`.
fn stage_derivative(start: f64, middle: f64, end: f64) -> f64 {
    (end - start - EXPLICIT_WEIGHT / IMPLICIT_WEIGHT * (middle - start)) / IMPLICIT_WEIGHT
}

/// Embedded estimate `(b − b̂)·z` of the error of `y_{n+1}` (Hosea and Shampine 1996) with the
/// derivative `z₁ = h·f(y_n)`, and the derivative `z₃` of the step.
fn embedded_estimate(start: f64, middle: f64, end: f64, z1: f64) -> (f64, f64) {
    let (w, d) = (EXPLICIT_WEIGHT, IMPLICIT_WEIGHT);
    let z2 = (middle - start) / d - z1;
    let z3 = stage_derivative(start, middle, end);
    ((4.0 * w - 1.0) / 3.0 * z1 - z2 / 3.0 + 2.0 * d / 3.0 * z3, z3)
}

/// Differential components of the step error norm, with their absolute floor, in a fixed order.
fn components(
    state: &TransientState,
    control: &StepControl,
    algebraic_momentum: &BTreeSet<&str>,
) -> Vec<(f64, f64)> {
    let mut values = Vec::new();
    for (id, points) in &state.pipes {
        for (index, pair) in points.windows(2).enumerate() {
            let [left, right] = state.cell_densities(id, index, pair);
            values.push((0.5 * (left + right), control.absolute_density_kg_m3));
            if !algebraic_momentum.contains(id.as_str()) {
                values.push((
                    0.5 * (pair[0].mass_flow_kg_s + pair[1].mass_flow_kg_s),
                    control.absolute_flow_kg_s,
                ));
            }
        }
    }
    values
}

fn error_estimate(
    full: &TransientResult,
    halves: &TransientResult,
    control: StepControl,
    algebraic_momentum: &BTreeSet<&str>,
) -> f64 {
    let scaled_error = |a: f64, b: f64, floor| {
        (a - b).abs() / (floor + control.relative_tolerance * a.abs().max(b.abs()))
    };
    let mut max_error: f64 = 0.0;
    for (id, points) in &full.state.pipes {
        for (index, (a, b)) in points
            .windows(2)
            .zip(halves.state.pipes[id].windows(2))
            .enumerate()
        {
            let density = |[left, right]: [f64; 2]| 0.5 * (left + right);
            let flow = |points: &[super::PipePointState]| {
                0.5 * (points[0].mass_flow_kg_s + points[1].mass_flow_kg_s)
            };
            max_error = max_error.max(scaled_error(
                density(full.state.cell_densities(id, index, a)),
                density(halves.state.cell_densities(id, index, b)),
                control.absolute_density_kg_m3,
            ));
            if !algebraic_momentum.contains(id.as_str()) {
                max_error =
                    max_error.max(scaled_error(flow(a), flow(b), control.absolute_flow_kg_s));
            }
        }
    }
    if let Some((full_heat, halves_heat)) = full.thermal.as_ref().zip(halves.thermal.as_ref()) {
        for id in full.state.pipes.keys() {
            for (a, b) in full_heat.cell_temperature_k[id]
                .iter()
                .zip(&halves_heat.cell_temperature_k[id])
            {
                max_error = max_error.max(scaled_error(
                    a.kelvin(),
                    b.kelvin(),
                    control.absolute_temperature_k,
                ));
            }
        }
        for (id, full_cells) in &full_heat.radial_temperature_k {
            let halves_cells = &halves_heat.radial_temperature_k[id];
            for (full, halves) in full_cells.iter().zip(halves_cells) {
                for (a, b) in [(full.wall_k, halves.wall_k), (full.soil_k, halves.soil_k)] {
                    max_error = max_error.max(scaled_error(
                        a.kelvin(),
                        b.kelvin(),
                        control.absolute_temperature_k,
                    ));
                }
            }
        }
    }
    max_error
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transient::integrator::INITIAL_BDF_WEIGHT;

    const W: f64 = EXPLICIT_WEIGHT;
    const D: f64 = IMPLICIT_WEIGHT;
    const C: [f64; 3] = [0.0, TR_BDF2_GAMMA, 1.0];

    fn pipe_state(pressures: &[f64]) -> TransientState {
        let points: Vec<_> = pressures
            .iter()
            .map(|p| serde_json::json!({"pressure_pa_abs": p, "density_kg_m3": 20.0, "mass_flow_kg_s": 1.0}))
            .collect();
        serde_json::from_value(serde_json::json!({
            "pressure_pa_abs": {},
            "pipes": {"line": points},
            "element_inlet_flow_kg_s": {}
        }))
        .unwrap()
    }

    /// Pressure change over `n` points: a smooth profile whose cell increments fall from 1.5 to 0.5
    /// of their mean (largest cell 1.5 times the mean share), or a step carried by one or two cells.
    fn change(n: usize, smooth: bool) -> TransientState {
        let base = 3e6;
        let pressures: Vec<f64> = (0..n)
            .map(|i| {
                let x = i as f64 / (n - 1) as f64;
                if smooth {
                    base + 1e4 * (x + 0.5 * x * (1.0 - x))
                } else {
                    base + 1e4 * ((x - 0.5) * (n - 1) as f64).clamp(0.0, 1.0)
                }
            })
            .collect();
        pipe_state(&pressures)
    }

    #[test]
    fn a_step_set_on_the_floor_clears_a_floor_that_grew_by_8e_9() {
        // pipe_1827[1] of GasLib-4197 at t = 21 890.6 s: floor 3.304217038 s at the start of the
        // step, 8e-9 higher (relative) on the candidate state.
        let start_floor = 3.304217038;
        let candidate_floor = start_floor * (1.0 + 8e-9);
        let time = 21_890.625;
        // Before the margin the step sat on the floor plus a few ulps and was refused.
        let old_step = start_floor + 8.0 * f64::EPSILON * (time + start_floor);
        assert!(old_step <= candidate_floor);
        assert!(step_above_floor(start_floor, time) > candidate_floor);
        const { assert!(INVERSE_CFL_MARGIN > 100.0 * 8e-9) };
    }

    #[test]
    fn a_refusal_on_the_candidate_state_redoes_the_step_above_the_candidate_floor() {
        let time = 21_890.625;
        let seconds = 3.304217011; // received by the candidate check
        let candidate_floor = 3.304217038;
        let ratio = candidate_floor / seconds;
        let redo = redo_after_refusal(seconds, ratio, time);
        assert!(redo > candidate_floor * (1.0 + INVERSE_CFL_MARGIN));
        assert!(redo < candidate_floor * (1.0 + 2.0 * INVERSE_CFL_MARGIN));
    }

    #[test]
    fn a_smooth_non_uniform_profile_of_22_points_is_not_a_front() {
        let before = pipe_state(&[3e6; 22]);
        // The largest cell carries about 1.5 / 21 = 7 % of the variation: above 5 %, below 3 / 21.
        let smooth = change(22, true);
        let largest_share = {
            let steps: Vec<f64> = smooth.pipes["line"]
                .windows(2)
                .map(|w| w[1].pressure_pa_abs - w[0].pressure_pa_abs)
                .collect();
            steps.iter().cloned().fold(0.0, f64::max) / steps.iter().sum::<f64>()
        };
        assert!(largest_share > FRONT_MAX_CELL_SHARE && largest_share < 3.0 / 21.0, "{largest_share}");
        assert!(!front_is_steep(&smooth, &before));
        // A jump carried by a single cell is still a front, on 22 and on 41 points.
        assert!(front_is_steep(&change(22, false), &before));
        let before = pipe_state(&[3e6; 41]);
        assert!(front_is_steep(&change(41, false), &before));
    }

    #[test]
    fn retry_respects_the_next_step_and_the_representable_endpoint() {
        let limits = StepControl {
            min_seconds: 1.3,
            max_seconds: 100.0,
            max_step_ratio: 4.0,
            ..Default::default()
        };
        // A 4.75 s retry would fit two Euler steps, but not the next TR-BDF2 step.
        assert_eq!(
            shorter_step(12.0, 21.5, 21.5, 4.75, limits, 8.82, 100.0),
            None
        );
        assert_eq!(
            shorter_step(12.0, 29.0, 21.5, 4.75, limits, 8.82, 100.0),
            Some(4.75)
        );
        let t = 2.0_f64.powi(54);
        assert_eq!(t + 3.0, t + 4.0);
        assert_eq!(
            shorter_step(t, t + 20.0, t + 4.0, 3.0, limits, 1.3, 100.0),
            None
        );
        assert_eq!(
            shorter_step(t, t + 20.0, t + 4.0, 1.5, limits, 1.3, 100.0),
            None
        );
    }

    #[test]
    fn rounding_a_split_preserves_room_for_the_last_step() {
        let time = 1153.6309127947286;
        let stop = 1200.0;
        let physical_minimum = 8.815461511646465;
        let limits = StepControl {
            min_seconds: physical_minimum,
            max_seconds: 40.0,
            max_step_ratio: 4.0,
            ..Default::default()
        };
        let seconds = fit_interval(stop - time, 40.0, limits, physical_minimum, 40.0).unwrap();
        assert!(stop - (time + seconds) < seconds / limits.max_step_ratio);
        let (end, seconds) = step_end(time, stop, seconds, limits, physical_minimum);
        assert!(seconds >= physical_minimum);
        let remaining = stop - end;
        let next_minimum = physical_minimum.max(seconds / limits.max_step_ratio);
        assert!(remaining >= next_minimum);
        let next_limits = StepControl {
            min_seconds: next_minimum,
            ..limits
        };
        assert_eq!(
            fit_interval(remaining, 40.0, next_limits, physical_minimum, 40.0),
            Some(remaining)
        );
    }

    #[test]
    fn imposed_step_anticipates_a_tail_that_cannot_be_partitioned() {
        let limits = StepControl {
            adaptive: false,
            min_seconds: 2.2038675817766347,
            max_seconds: 4.0,
            ..Default::default()
        };
        let duration = 8.15290068633246;
        // A 4 s first step strands a tail too long for one step and too short for two.
        let tail = duration - limits.max_seconds;
        assert!(tail > limits.max_seconds && tail < 2.0 * limits.min_seconds);
        let mut time = 0.0;
        let mut previous: Option<f64> = None;
        let mut steps = 0;
        while time < duration {
            let seconds = fit_interval(
                duration - time, limits.max_seconds, limits, limits.min_seconds,
                limits.max_seconds,
            ).unwrap();
            let (end, actual) = step_end(time, duration, seconds, limits, limits.min_seconds);
            assert!(actual >= limits.min_seconds && actual <= limits.max_seconds);
            if let Some(last) = previous {
                assert!(actual <= last * limits.max_step_ratio);
                assert!(last <= actual * limits.max_step_ratio);
            }
            assert!(end > time);
            time = end;
            previous = Some(actual);
            steps += 1;
        }
        assert_eq!(steps, 3);
    }

    #[test]
    fn imposed_step_preserves_feasible_splits_and_refuses_impossible_durations() {
        let limits = StepControl {
            adaptive: false,
            min_seconds: 0.2754834477223,
            max_seconds: 0.3125,
            ..Default::default()
        };
        let fit = |remaining| fit_interval(
            remaining, limits.max_seconds, limits, limits.min_seconds, limits.max_seconds,
        );
        assert_eq!(fit(1.25), Some(0.3125));
        assert_eq!(fit(0.46875), None);
        // No integer n admits n * floor <= duration <= n * ceiling.
        assert_eq!((0.78125_f64 / limits.max_seconds).ceil(), 3.0);
        assert_eq!((0.78125_f64 / limits.min_seconds).floor(), 2.0);
        assert_eq!(fit_even_tail(0.78125, limits, limits.min_seconds, limits.max_seconds), None);
    }

    fn moment(b: &[f64; 3], power: i32) -> f64 {
        b.iter().zip(C).map(|(b, c)| b * c.powi(power)).sum()
    }

    #[test]
    fn embedded_weights_satisfy_the_order_conditions() {
        let hat = [(1.0 - W) / 3.0, (3.0 * W + 1.0) / 3.0, D / 3.0];
        let advance = [W, W, D];
        // Third order: sum b = 1, sum b c = 1/2, sum b c^2 = 1/3.
        assert!((moment(&hat, 0) - 1.0).abs() < 1e-15);
        assert!((moment(&hat, 1) - 0.5).abs() < 1e-15);
        assert!((moment(&hat, 2) - 1.0 / 3.0).abs() < 1e-15);
        // The remaining order-three condition involves the stage matrix, not just c.
        let ac = [0.0, D * C[1], W * C[1] + D];
        let tree: f64 = hat.iter().zip(ac).map(|(b, v)| b * v).sum();
        assert!((tree - 1.0 / 6.0).abs() < 1e-15);
        // The advancing weights are second order and not third order.
        assert!((moment(&advance, 0) - 1.0).abs() < 1e-15);
        assert!((moment(&advance, 1) - 0.5).abs() < 1e-15);
        assert!((moment(&advance, 2) - 1.0 / 3.0).abs() > 0.01);
        // The estimate weights are b - b_hat.
        let estimate = [(4.0 * W - 1.0) / 3.0, -1.0 / 3.0, 2.0 * D / 3.0];
        for i in 0..3 {
            assert!((estimate[i] - (advance[i] - hat[i])).abs() < 1e-15);
        }
        assert!((D - (1.0 - TR_BDF2_GAMMA) / (2.0 - TR_BDF2_GAMMA)).abs() < 1e-15);
    }

    /// One TR-BDF2 step of `y' = a·y + g(t)` with the stage equations of the integrator
    /// (trapezoidal stage, then BDF2 stage with its weights), solved exactly.
    fn step(a: f64, g: impl Fn(f64) -> f64, t: f64, y0: f64, h: f64) -> (f64, f64) {
        let stage = D * h;
        let tm = t + TR_BDF2_GAMMA * h;
        let ym = (y0 + stage * (a * y0 + g(t) + g(tm))) / (1.0 - stage * a);
        let y1 = ((1.0 - INITIAL_BDF_WEIGHT) * ym + INITIAL_BDF_WEIGHT * y0 + stage * g(t + h))
            / (1.0 - stage * a);
        (ym, y1)
    }

    #[test]
    fn raw_embedded_estimate_overstates_the_error_of_a_stiff_decay() {
        // Independent rational stability functions for y' = z y over one unit step.
        for z in [-0.1_f64, -1.0, -100.0, -10000.0] {
            let (middle, end) = step(z, |_| 0.0, 0.0, 1.0, 1.0);
            let (estimate, _) = embedded_estimate(1.0, middle, end, z);
            let denominator = (1.0 - D * z).powi(2);
            let stability = (1.0 + (1.0 - 2.0 * D) * z) / denominator;
            let defect = (3.0 * std::f64::consts::SQRT_2 - 4.0) * z.powi(3) / (6.0 * denominator);
            assert!((end - stability).abs() < 1e-14);
            assert!((estimate - defect).abs() < 1e-14 * defect.abs().max(1.0));
            if z <= -100.0 {
                assert!((end - z.exp()).abs() < 0.05);
                assert!(estimate.abs() > 40.0);
            }
        }
    }

    #[test]
    fn embedded_estimate_follows_the_true_local_error() {
        let exact = |t: f64| 0.5 * (t.sin() - t.cos()) + 1.5 * (-t).exp();
        let g = |t: f64| t.sin();
        let mut previous: Option<f64> = None;
        for h in [0.4, 0.2, 0.1, 0.05] {
            let t = 0.7;
            let y0 = exact(t);
            let (ym, y1) = step(-1.0, g, t, y0, h);
            let z1 = h * (-y0 + g(t));
            let (estimate, z3) = embedded_estimate(y0, ym, y1, z1);
            // The formulation of the integrator is the (w, d) form: z3 is h f(y_{n+1}).
            assert!((z3 - h * (-y1 + g(t + h))).abs() < 1e-14, "z3 at h={h}");
            let error = y1 - exact(t + h);
            let ratio = estimate / error;
            assert!((0.7..1.5).contains(&ratio), "estimate/error {ratio} at h={h}");
            if let Some(coarse) = previous {
                // Local error of order three: halving the step divides it by about eight.
                let gain = coarse / estimate.abs();
                assert!((6.0..10.0).contains(&gain), "gain {gain} at h={h}");
            }
            previous = Some(estimate.abs());
        }
    }

    #[test]
    fn derivative_history_does_not_need_the_previous_derivative() {
        let (a, g) = (-3.0, |t: f64| (2.0 * t).cos());
        let (t, y0, h) = (0.2, 0.9, 0.3);
        let (ym, y1) = step(a, g, t, y0, h);
        let z3 = stage_derivative(y0, ym, y1);
        assert!((z3 - h * (a * y1 + g(t + h))).abs() < 1e-13);
    }
}
