//! Retry policy. Every attempt starts from the same borrowed origin.

use super::*;

impl Controller<'_, '_> {
    pub(super) fn solve(
        &mut self,
        interval: &Interval<'_>,
        attempts: &mut Attempts,
    ) -> Result<Accepted, SolveError> {
        let Interval { time, origin, .. } = *interval;
        loop {
            let step = self.fit(interval, attempts)?;
            let Candidate {
                end,
                detail,
                method,
                seconds,
                ..
            } = step;
            if attempts
                .switch_end
                .is_some_and(|candidate| candidate != end)
            {
                // A station decision belongs only to its trial endpoint.
                attempts
                    .stopped
                    .clone_from(&origin.state.logic_stopped_stations);
                attempts.station_redos = 0;
                attempts.switch_end = None;
                self.study.reset_factors();
            }
            let trial = self.study.trial(
                time,
                end,
                origin,
                method,
                attempts.restart,
                detail,
                &attempts.stopped,
            );
            // Drain both steppers on every trial, even on success.
            let refusal = self.study.take_cfl_refusal();
            if let (Err(_), Some(ratio)) = (&trial, refusal)
                && attempts.redo_floor(interval, &step, ratio, self.thermal_doubling)
            {
                continue;
            }
            match trial {
                Ok(Trial::Accepted(values, error, stages)) => {
                    if let Some(smaller) = self.check_events(interval, &step, &values, stages)? {
                        attempts.error_rejected = true;
                        self.study.reset_factors();
                        attempts.seconds = smaller;
                        continue;
                    }
                    return Ok(Accepted {
                        values,
                        error,
                        step,
                    });
                }
                Ok(Trial::ModeChange) => {
                    self.rejected_steps += 1;
                    attempts.restart = true;
                    attempts.mode_rejected = true;
                    if self.estimate_euler_recovery && interval.floor.is_some() {
                        self.restart.mode_horizon = Some(end);
                    }
                    self.restart.filtered = false;
                    self.study.reset_factors();
                    attempts.seconds = seconds / self.study.controls.max_step_ratio;
                }
                Ok(Trial::StationSwitch(next)) => {
                    self.retry_station(interval, attempts, &step, next)?
                }
                Ok(Trial::Rejected { error, embedded }) => {
                    self.retry_error(interval, attempts, &step, error, embedded)?
                }
                Err(error @ SolveError::NotConverged { .. }) => {
                    self.retry_newton(interval, attempts, &step, error)?
                }
                Err(error) => return Err(interval_error(error, time, end)),
            }
        }
    }

    fn retry_station(
        &mut self,
        interval: &Interval<'_>,
        attempts: &mut Attempts,
        step: &Candidate,
        next: BTreeSet<String>,
    ) -> Result<(), SolveError> {
        let Interval { time, jump, .. } = *interval;
        let Candidate { seconds, end, .. } = *step;
        // First seek a shorter endpoint with the old law. A decision
        // at the end of a long step must not close the whole step
        // when we can still resolve the approach to the boundary.
        if !jump
            && attempts.station_redos == 0
            && !attempts.floor_redone
            && let Some(smaller) = step.refine(interval, seconds / 2.0)
        {
            attempts.error_rejected = true;
            self.study.reset_factors();
            attempts.seconds = smaller;
            return Ok(());
        }
        // Only the remaining interval is recomputed under the new
        // law. A second change there must still pass the redo guard.
        attempts.station_redos += 1;
        if attempts.station_redos > MAX_STATION_REDOS {
            let objects: Vec<_> = next
                .symmetric_difference(&attempts.stopped)
                .cloned()
                .collect();
            return Err(ill_posed(
                self.study.stamp,
                format!(
                    "at {time:.9} s the closed stations changed more than {MAX_STATION_REDOS} times within one step"
                ),
                objects,
            ));
        }
        attempts.switch_end = Some(end);
        attempts.stopped = next;
        self.restart.mode_horizon = None;
        attempts.restart = true;
        self.restart.filtered = false;
        attempts.error_rejected = true;
        self.study.reset_factors();
        attempts.seconds = seconds;

        Ok(())
    }

    fn retry_error(
        &mut self,
        interval: &Interval<'_>,
        attempts: &mut Attempts,
        step: &Candidate,
        error: f64,
        embedded: bool,
    ) -> Result<(), SolveError> {
        let Interval {
            time, stop, floor, ..
        } = *interval;
        let Candidate {
            method, seconds, ..
        } = *step;
        let controls = self.study.controls;
        self.rejected_steps += 1;
        attempts.error_rejected = true;
        // After a restart a sharp travelling front can make the raw
        // embedded estimator overreact to a stiff component. Check this
        // rejected interval by step doubling before shortening it. Reset
        // the derivative so the retry must solve both half steps. Their
        // own rejection follows normal error control, never this branch.
        if embedded && self.diagnostics.restart_euler_steps > 0 {
            self.diagnostics.embedded_rechecks += 1;
            self.study.reset_factors();
            attempts.seconds = seconds;
            return Ok(());
        }
        if self.estimate_euler_recovery
            && self.restart.post_switch
            && !attempts.restart
            && !self.restart.filtered
            && let Some(floor) = floor
        {
            // The failed first attempt respected the accepted-step ratio. A new
            // active equation can reduce regularity, so retry under the Euler norm.
            self.restart.filtered = true;
            attempts.seconds = step_above_floor(floor.seconds, time);
            return Ok(());
        }
        let proposed =
            seconds * resize_factor(error, method, self.study.lagged_transport, controls);
        let Some(smaller) = step.refine(interval, proposed) else {
            let recovery = if self.restart.filtered {
                " (filtered recovery)"
            } else {
                ""
            };
            let cfl = floor.map_or_else(String::new, |bound| {
                format!(
                    "; inverse CFL at {} requires each implicit stage above {:.9} s",
                    bound.pipe_cell, bound.seconds,
                )
            });
            return Err(ill_posed(
                self.study.stamp,
                format!(
                    "at {time:.9} s normalized local error {error:.6} exceeds 1 at the smallest admissible step ({seconds:.9} s); {method:?}{recovery}; study minimum {:.9} s; next calendar stop {stop:.9} s{cfl}",
                    controls.min_seconds,
                ),
                vec![],
            ));
        };
        attempts.seconds = smaller;

        Ok(())
    }

    fn retry_newton(
        &mut self,
        interval: &Interval<'_>,
        attempts: &mut Attempts,
        step: &Candidate,
        error: SolveError,
    ) -> Result<(), SolveError> {
        let time = interval.time;
        let Candidate {
            seconds,
            end,
            mut limits,
            physical_minimum,
            ..
        } = *step;
        let controls = self.study.controls;
        // Adaptive control shrinks by its step ratio; the imposed-step mode halves.
        let factor = if controls.adaptive {
            controls.max_step_ratio
        } else {
            2.0
        };
        // During a restart the ratio window around the last step must not block the
        // reduction: it may fall to the physical minimum like after an error rejection.
        if attempts.restart {
            limits.min_seconds = physical_minimum;
        }
        let Some(smaller) = step.retry(interval, seconds / factor, limits) else {
            return Err(interval_error(error, time, end));
        };
        self.rejected_steps += 1;
        if !controls.adaptive {
            self.diagnostics.step_reductions.push(StepReduction {
                time_s: time,
                failed_seconds: seconds,
                retried_seconds: smaller,
            });
        }
        attempts.seconds = smaller;
        attempts.error_rejected = true;
        self.study.reset_factors();

        Ok(())
    }
}

impl Attempts {
    fn redo_floor(
        &mut self,
        interval: &Interval<'_>,
        step: &Candidate,
        ratio: f64,
        thermal_doubling: bool,
    ) -> bool {
        if self.floor_redos == 0 {
            return false;
        }
        let remaining = interval.stop - interval.time;
        let time = interval.time;
        let Candidate {
            seconds,
            limits,
            implicit_fraction,
            ..
        } = *step;
        // Inverse-CFL refusal on a state of this step: redo with the step that
        // clears the floor of the refusing state by the same margin.
        self.floor_redone = true;
        self.floor_redos -= 1;
        let redo = redo_after_refusal(seconds, ratio, time);
        if redo <= limits.max_seconds && redo < remaining {
            if thermal_doubling {
                self.observed_floor = self.observed_floor.max(seconds * ratio * implicit_fraction);
            }
            self.seconds = redo;
            return true;
        }

        false
    }
}
