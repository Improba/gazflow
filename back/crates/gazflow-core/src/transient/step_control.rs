use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::{
    gas::composition::Composition,
    network::{Element, Network},
    options::{Integrator, StepControl},
    result::{ModelStamp, SolveError},
};

use super::{
    BoundarySchedule, InitialEquilibrium, TransientConfig, TransientResult, TransientState,
    TransientStepper,
    integrator::{IMPLICIT_WEIGHT, TR_BDF2_GAMMA},
    study::{ill_posed, initial_equilibrium},
};

#[derive(Clone, Debug, Serialize)]
pub struct TimedSample {
    pub time_s: f64,
    pub integrator: Integrator,
    pub normalized_error: Option<f64>,
    pub values: TransientResult,
}

#[derive(Clone, Debug, Serialize)]
pub struct TransientSeries {
    pub initial_equilibrium: InitialEquilibrium,
    pub samples: Vec<TimedSample>,
    pub rejected_steps: u32,
    pub model_stamp: ModelStamp,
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
    mut observe: impl FnMut(&TimedSample),
) -> Result<TransientSeries, SolveError> {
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
    let initial_equilibrium =
        initial_equilibrium(network, &initial_conditions, config, initial, &stamp)?;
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
    let recipes = stepper.recipes(&initial_conditions, &stamp)?;
    let scheduled_compositions = schedule.injection_composition_knots();
    if !scheduled_compositions.is_empty() && initial.quality.is_none() {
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
        if !recipes.contains_key(id) {
            return Err(ill_posed(
                &stamp,
                "unknown scheduled injection node",
                vec![id.clone()],
            ));
        }
    }
    let lagged_quality = if let Some(quality) = &initial.quality {
        let reference = config.hydraulic.composition;
        recipes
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
        stepper,
        half_stepper: TransientStepper::new(network, config),
        schedule,
        recipes,
        stamp: &stamp,
        controls,
        lagged_quality,
        algebraic_momentum,
    };
    let mut samples: Vec<TimedSample> = Vec::new();
    let mut rejected_steps = 0;
    let mut time = 0.0;
    let mut proposed = controls.max_seconds;
    let mut last_seconds = None;
    while time < duration_s {
        let start = samples.last();
        let previous = start.map_or(initial, |sample| &sample.values.state);
        let mut restart = schedule.jumps_at(time);
        let stop = schedule
            .next_break(time)
            .unwrap_or(duration_s)
            .min(duration_s);
        let remaining = stop - time;
        if restart {
            study.reset_factors();
            proposed = last_seconds.map_or(proposed, |h| h / controls.max_step_ratio);
        }
        let floor = start.map_or(initial_equilibrium.inverse_cfl.as_ref(), |sample| {
            sample.values.inverse_cfl.as_ref()
        });
        let mut attempt_seconds = proposed;
        loop {
            let method = if restart {
                Integrator::ImplicitEuler
            } else {
                options.integrator
            };
            let stage_fraction = if method == Integrator::TrBdf2 {
                IMPLICIT_WEIGHT
            } else {
                1.0
            };
            let implicit_fraction = if controls.adaptive && !restart {
                stage_fraction / 2.0
            } else {
                stage_fraction
            };
            let mut limits = controls;
            if let Some(floor) = floor {
                let bound = floor.seconds / implicit_fraction;
                limits.min_seconds = limits
                    .min_seconds
                    .max(bound + 8.0 * f64::EPSILON * (time + bound).max(1.0));
            }
            let physical_minimum = limits.min_seconds;
            if let Some(last) = last_seconds {
                limits.min_seconds = limits.min_seconds.max(last / controls.max_step_ratio);
                limits.max_seconds = limits.max_seconds.min(last * controls.max_step_ratio);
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
            let seconds = fit_interval(remaining, attempt_seconds, limits, physical_minimum)
                .ok_or_else(|| ill_posed(&stamp, format!(
                    "at {time:.9} s cannot fit consecutive admissible steps before {stop:.9} s"
                ), vec![]))?;
            let end = if seconds >= remaining {
                stop
            } else {
                time + seconds
            };
            if end <= time {
                return Err(ill_posed(
                    &stamp,
                    "step cannot advance time in floating point",
                    vec![],
                ));
            }
            let trial = study.trial(time, end, previous, method, restart);
            match trial {
                Ok(Trial::Accepted(values, error)) => {
                    let growth = error.map_or(1.0, |error| {
                        resize_factor(error, method, lagged_quality, controls)
                    });
                    proposed = (seconds * growth).min(controls.max_seconds);
                    if !controls.adaptive && !restart {
                        proposed = (seconds * controls.max_step_ratio).min(controls.max_seconds);
                    }
                    let sample = TimedSample {
                        time_s: end,
                        integrator: method,
                        normalized_error: error,
                        values: *values,
                    };
                    observe(&sample);
                    samples.push(sample);
                    last_seconds = Some(seconds);
                    time = end;
                    break;
                }
                Ok(Trial::ModeChange) => {
                    rejected_steps += 1;
                    restart = true;
                    study.reset_factors();
                    attempt_seconds = seconds / controls.max_step_ratio;
                }
                Ok(Trial::Rejected(error)) => {
                    rejected_steps += 1;
                    let smaller = fit_interval(
                        remaining,
                        seconds * resize_factor(error, method, lagged_quality, controls),
                        limits,
                        physical_minimum,
                    )
                    .unwrap_or(seconds);
                    if smaller >= seconds {
                        return Err(ill_posed(
                            &stamp,
                            format!(
                                "at {time:.9} s normalized local error {error:.6} exceeds 1 at the smallest admissible step ({seconds:.9} s)"
                            ),
                            vec![],
                        ));
                    }
                    attempt_seconds = smaller;
                }
                Err(error @ SolveError::NotConverged { .. }) if controls.adaptive && !restart => {
                    let smaller = fit_interval(
                        remaining,
                        seconds / controls.max_step_ratio,
                        limits,
                        physical_minimum,
                    )
                    .unwrap_or(seconds);
                    if smaller >= seconds {
                        return Err(interval_error(error, time, end));
                    }
                    rejected_steps += 1;
                    attempt_seconds = smaller;
                    study.reset_factors();
                }
                Err(error) => return Err(interval_error(error, time, end)),
            }
        }
    }
    Ok(TransientSeries {
        initial_equilibrium,
        samples,
        rejected_steps,
        model_stamp: stamp,
    })
}

fn interval_error(mut error: SolveError, start: f64, end: f64) -> SolveError {
    let reason = match &mut error {
        SolveError::NotConverged { reason, .. } | SolveError::IllPosed { reason, .. } => reason,
    };
    *reason = format!("time interval [{start:.9}, {end:.9}] s: {reason}");
    error
}

fn fit_interval(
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

fn resize_factor(error: f64, method: Integrator, quality: bool, controls: StepControl) -> f64 {
    let exponent = -1.0 / (order(method, quality) + 1.0);
    (0.9 * error.powf(exponent)).clamp(controls.max_step_ratio.recip(), controls.max_step_ratio)
}

fn order(method: Integrator, quality: bool) -> f64 {
    match (method, quality) {
        (Integrator::TrBdf2, false) => 2.0,
        // The lagged composition coupling brings the coupled method to order one.
        _ => 1.0,
    }
}

enum Trial {
    Accepted(Box<TransientResult>, Option<f64>),
    Rejected(f64),
    ModeChange,
}

struct ScheduledStepper<'a, 'study> {
    stepper: TransientStepper<'a, 'study>,
    half_stepper: TransientStepper<'a, 'study>,
    schedule: &'a BoundarySchedule,
    recipes: BTreeMap<String, Composition>,
    stamp: &'a ModelStamp,
    controls: StepControl,
    lagged_quality: bool,
    algebraic_momentum: BTreeSet<&'a str>,
}

impl ScheduledStepper<'_, '_> {
    fn reset_factors(&mut self) {
        self.stepper.reset_factors();
        self.half_stepper.reset_factors();
    }

    fn trial(
        &mut self,
        time: f64,
        end: f64,
        previous: &TransientState,
        method: Integrator,
        restart: bool,
    ) -> Result<Trial, SolveError> {
        let full = Self::advance(
            &mut self.stepper,
            self.schedule,
            &self.recipes,
            self.stamp,
            time..end,
            previous,
            method,
        )?;
        if !restart && full.active_mode_changed {
            return Ok(Trial::ModeChange);
        }
        if restart || !self.controls.adaptive {
            return Ok(Trial::Accepted(Box::new(full), None));
        }
        let middle = time + (end - time) / 2.0;
        let first = Self::advance(
            &mut self.half_stepper,
            self.schedule,
            &self.recipes,
            self.stamp,
            time..middle,
            previous,
            method,
        )?;
        let mut second = Self::advance(
            &mut self.half_stepper,
            self.schedule,
            &self.recipes,
            self.stamp,
            middle..end,
            &first.state,
            method,
        )?;
        if first.active_mode_changed
            || second.active_mode_changed
            || full.state.modes != second.state.modes
        {
            return Ok(Trial::ModeChange);
        }
        let error = error_estimate(
            &full.state,
            &second.state,
            self.controls,
            &self.algebraic_momentum,
        ) / (2_f64.powf(order(method, self.lagged_quality)) - 1.0);
        if error > 1.0 {
            return Ok(Trial::Rejected(error));
        }
        if let Some((mut initial, final_quality)) = first.quality.zip(second.quality.as_mut()) {
            initial
                .balance
                .accumulate(std::mem::take(&mut final_quality.balance));
            final_quality.balance = initial.balance;
        }
        second.linepack_change_kg += first.linepack_change_kg;
        second.net_boundary_mass_kg += first.net_boundary_mass_kg;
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
        Ok(Trial::Accepted(Box::new(second), Some(error)))
    }

    fn advance(
        stepper: &mut TransientStepper<'_, '_>,
        schedule: &BoundarySchedule,
        base_recipes: &BTreeMap<String, Composition>,
        stamp: &ModelStamp,
        interval: std::ops::Range<f64>,
        previous: &TransientState,
        method: Integrator,
    ) -> Result<TransientResult, SolveError> {
        let seconds = interval.end - interval.start;
        let stamp = stamp.with_integrator(method);
        let final_conditions = schedule
            .interval_end(interval.end)
            .map_err(|error| ill_posed(&stamp, error, vec![]))?;
        let recipes = schedule
            .interval_end_injection_composition(interval.end)
            .filter(|overrides| !overrides.is_empty())
            .map(|overrides| {
                let mut recipes = base_recipes.clone();
                recipes.extend(overrides.iter().map(|(id, mix)| (id.clone(), *mix)));
                recipes
            });
        let recipes = recipes.as_ref().unwrap_or(base_recipes);
        let solution = match method {
            Integrator::ImplicitEuler => {
                stepper.euler_with_recipes(&final_conditions, previous, seconds, recipes, stamp)
            }
            Integrator::TrBdf2 => {
                let intermediate = schedule
                    .sample(interval.start + TR_BDF2_GAMMA * seconds)
                    .map_err(|error| ill_posed(&stamp, error, vec![]))?;
                stepper.tr_bdf2_with_recipes(
                    &intermediate,
                    &final_conditions,
                    previous,
                    seconds,
                    recipes,
                    stamp,
                )
            }
        }?;
        Ok(solution.into_values())
    }
}

fn error_estimate(
    full: &TransientState,
    halves: &TransientState,
    control: StepControl,
    algebraic_momentum: &BTreeSet<&str>,
) -> f64 {
    let scaled_error = |a: f64, b: f64, floor| {
        (a - b).abs() / (floor + control.relative_tolerance * a.abs().max(b.abs()))
    };
    let mut max_error: f64 = 0.0;
    for (id, points) in &full.pipes {
        for (index, (a, b)) in points
            .windows(2)
            .zip(halves.pipes[id].windows(2))
            .enumerate()
        {
            let density = |[left, right]: [f64; 2]| 0.5 * (left + right);
            let flow = |points: &[super::PipePointState]| {
                0.5 * (points[0].mass_flow_kg_s + points[1].mass_flow_kg_s)
            };
            max_error = max_error.max(scaled_error(
                density(full.cell_densities(id, index, a)),
                density(halves.cell_densities(id, index, b)),
                control.absolute_density_kg_m3,
            ));
            if !algebraic_momentum.contains(id.as_str()) {
                max_error =
                    max_error.max(scaled_error(flow(a), flow(b), control.absolute_flow_kg_s));
            }
        }
    }
    max_error
}
