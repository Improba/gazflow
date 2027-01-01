//! Calendar policy for a new origin, followed by fitting for each attempt.

use super::*;
use crate::transient::windows;

impl Controller<'_, '_> {
    pub(super) fn begin<'s>(
        &mut self,
        origin: ExitOrigin<'s>,
        floor: Option<&'s InverseCourantFloor>,
        initial_jump: bool,
    ) -> (Interval<'s>, Attempts) {
        let time = self.time;
        let study = &mut self.study;
        let controls = study.controls;
        let config = self.config;
        let duration_s = self.duration_s;
        let recovery = &mut self.restart;
        let previous = origin.state;
        let jump = study.schedule.jumps_at(time) || (time == 0.0 && initial_jump);
        if jump {
            recovery.last_jump_s = time;
        }
        if jump || recovery.mode_horizon.is_some_and(|upper| time >= upper) {
            recovery.mode_horizon = None;
        }
        if jump {
            recovery.smoothing = Some(previous.clone());
            recovery.smoothing_steps = 0;
        }
        let restart = jump || recovery.smoothing.is_some() || recovery.mode_horizon.is_some();
        if restart {
            recovery.filtered = false;
        }
        let (stop, ceiling) = calendar_limits(
            &study.schedule,
            config,
            controls,
            time,
            duration_s,
            recovery.last_jump_s,
        );
        let remaining = stop - time;
        if jump {
            study.reset_factors();
            self.proposed = self
                .last_seconds
                .map_or(self.proposed, |h| h / controls.max_step_ratio);
        }

        self.events.adjust_proposal(time, &mut self.proposed);
        let proposed = self.proposed;
        let mut attempt_seconds = proposed;
        if let Some(upper) = recovery.mode_horizon {
            attempt_seconds = attempt_seconds.min((upper - time) / controls.max_step_ratio);
        }
        if self.estimate_euler_recovery
            && !restart
            && self.events.bracket.is_none()
            && let Some(floor) = floor
        {
            let euler_floor = controls
                .min_seconds
                .max(step_above_floor(floor.seconds, time));
            let tr_floor = controls.min_seconds.max(step_above_floor(
                2.0 * floor.seconds / IMPLICIT_WEIGHT,
                time,
            ));
            let return_to_tr = (controls.max_step_ratio * tr_floor).min(ceiling);
            if study.schedule.pressure_slope_break(time) {
                // A continuous pressure command can still abruptly change its forcing rate.
                recovery.filtered = true;
                attempt_seconds = euler_floor;
            } else if recovery.filtered && proposed >= return_to_tr {
                recovery.filtered = false;
            }
            if stop < duration_s
                && !study.schedule.jumps_at(stop)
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
                    recovery.filtered = true;
                }
            }
        }

        let interval = Interval {
            time,
            origin,
            floor,
            jump,
            stop,
            ceiling,
        };
        let attempts = Attempts {
            seconds: attempt_seconds,
            restart,
            stopped: previous.logic_stopped_stations.clone(),
            station_redos: 0,
            switch_end: None,
            mode_rejected: recovery.mode_horizon.is_some(),
            error_rejected: self.events.bracket.is_some(),
            floor_redone: false,
            // A thermal half step can expose a slower wave. Retain the measured
            // floor for this origin only, with at most one redo per stage.
            floor_redos: if self.thermal_doubling {
                3 * ScheduledStepper::stage_count(study.stamp.solver_options().integrator)
            } else {
                1
            },
            observed_floor: 0.0,
        };
        (interval, attempts)
    }

    pub(super) fn fit(
        &mut self,
        interval: &Interval<'_>,
        attempts: &Attempts,
    ) -> Result<Candidate, SolveError> {
        let Interval {
            time,
            stop,
            floor,
            ceiling,
            ..
        } = *interval;
        let remaining = stop - time;
        let study = &mut self.study;
        let stamp = study.stamp;
        let controls = study.controls;
        let options = stamp.solver_options();
        let restart = attempts.restart;
        let filtered_restart = self.restart.filtered;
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
            (filtered_restart && !restart) || self.restart.mode_horizon.is_some();
        study.stepper.euler_error = None;
        let mut limits = controls;
        limits.max_seconds = ceiling;
        let mut floor_step = 0.0_f64;
        if let Some(floor) = floor {
            floor_step = step_above_floor(
                floor.seconds.max(attempts.observed_floor) / implicit_fraction,
                time,
            );
            limits.min_seconds = limits.min_seconds.max(floor_step);
        }
        let physical_minimum = limits.min_seconds;
        let reserve = if restart
            && !filtered_restart
            && let Some(floor) = floor
        {
            physical_minimum.max(following_floor(
                floor,
                time,
                options.integrator,
                controls.adaptive,
            ))
        } else {
            physical_minimum
        };
        if let Some(last) = self.last_seconds {
            // The imposed-step mode may halve its step repeatedly after a Newton failure, and
            // the adaptive mode after an error rejection (successive reductions).
            if (controls.adaptive || restart) && !attempts.error_rejected {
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
                stamp,
                format!(
                    "at {time:.9} s cannot fit a step of at least {:.9} s before {stop:.9} s within the step limits{cause}",
                    limits.min_seconds
                ),
                vec![],
            ));
        }
        let seconds = fit_interval(remaining, attempts.seconds, limits, reserve, ceiling)
            .ok_or_else(|| {
                ill_posed(
                    stamp,
                    format!(
                        "at {time:.9} s cannot fit consecutive admissible steps before {stop:.9} s"
                    ),
                    vec![],
                )
            })?;
        let (end, seconds) = step_end(time, stop, seconds, limits, reserve);
        if end <= time {
            return Err(ill_posed(
                stamp,
                "step cannot advance time in floating point",
                vec![],
            ));
        }
        let detail = !self.on_demand
            || end == self.duration_s
            || self
                .output_times
                .binary_search_by(|time| time.total_cmp(&end))
                .is_ok();

        Ok(Candidate {
            method,
            implicit_fraction,
            limits,
            physical_minimum,
            reserve,
            end,
            seconds,
            detail,
        })
    }
}

impl Candidate {
    // Refine against the same reserve as the next pass through fit.
    // In particular, Euler may have to leave room for a TR-BDF2 half step.
    pub(super) fn retry(
        &self,
        interval: &Interval<'_>,
        proposed: f64,
        limits: StepControl,
    ) -> Option<f64> {
        shorter_step(
            interval.time,
            interval.stop,
            self.end,
            proposed,
            limits,
            self.reserve,
            interval.ceiling,
        )
    }

    pub(super) fn refine(&self, interval: &Interval<'_>, proposed: f64) -> Option<f64> {
        let mut limits = self.limits;
        limits.min_seconds = self.physical_minimum;
        self.retry(interval, proposed, limits)
    }
}

/// Consider the next jump before a step window can shorten the calendar.
fn calendar_limits(
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    controls: StepControl,
    time: f64,
    duration_s: f64,
    last_jump_s: f64,
) -> (f64, f64) {
    let stop = schedule
        .next_break(time)
        .unwrap_or(duration_s)
        .min(duration_s);
    // A restart enforces the ratio even on fixed grids. Approach a
    // dated jump before reaching it instead of violating that ratio.
    let next_jump = config
        .post_jump
        .filter(|_| stop < duration_s && schedule.jumps_at(stop))
        .map(|policy| (stop - time, policy.max_seconds));
    let (stop, ceiling) = windows::limit(&config.step_windows, time, stop, controls.max_seconds);
    let ceiling = config
        .post_jump
        .filter(|rule| time - last_jump_s < rule.span_s)
        .map_or(ceiling, |rule| ceiling.min(rule.max_seconds));
    let ceiling = if let Some((until_jump, cap)) = next_jump {
        let ratio = controls.max_step_ratio;
        ceiling.min((until_jump * (1.0 - ratio.recip())).max(ratio * cap))
    } else {
        ceiling
    };
    let ceiling = if controls.adaptive && !config.step_windows.is_empty() {
        windows::approach(&config.step_windows, time, ceiling, controls.max_step_ratio)
    } else {
        ceiling
    };

    (stop, ceiling)
}

/// After a restart, leave room for the study integrator and its larger floor.
fn following_floor(
    floor: &InverseCourantFloor,
    time: f64,
    integrator: Integrator,
    adaptive: bool,
) -> f64 {
    let later_fraction = if integrator == Integrator::TrBdf2 {
        if adaptive {
            IMPLICIT_WEIGHT / 2.0
        } else {
            IMPLICIT_WEIGHT
        }
    } else if adaptive {
        0.5
    } else {
        1.0
    };
    step_above_floor(floor.seconds / later_fraction, time)
}
