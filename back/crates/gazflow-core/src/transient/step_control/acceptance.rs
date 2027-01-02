//! Accepted-step bookkeeping, before and after the observer.

use super::*;

impl Controller<'_, '_> {
    fn next_proposal(
        &self,
        interval: &Interval<'_>,
        restart: bool,
        step: &Candidate,
        error: Option<f64>,
    ) -> f64 {
        let Candidate {
            method,
            seconds,
            end,
            physical_minimum,
            ..
        } = *step;
        let controls = self.study.controls;
        let stop = interval.stop;
        let damped = self.thermal_doubling
            && method == Integrator::TrBdf2
            && self.thermal_growth == ThermalGrowth::Damped;
        let growth = error.map_or(1.0, |error| {
            if damped {
                // A resolved acoustic front can dominate the lagged thermal
                // term. Dampen proposals only. The order used to test the
                // two half steps and the reduction after refusal are unchanged.
                let ratio = controls.max_step_ratio;
                (ERROR_SAFETY / error.cbrt()).clamp(ratio.recip(), ratio)
            } else {
                resize_factor(error, method, self.study.lagged_transport, controls)
            }
        });
        let mut proposed = (seconds * growth).min(controls.max_seconds);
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

        proposed
    }

    pub(super) fn accept(
        &mut self,
        interval: &Interval<'_>,
        attempts: &Attempts,
        accepted: Accepted,
    ) -> TimedSample {
        let Accepted {
            values,
            error,
            step,
        } = accepted;
        self.proposed = self.next_proposal(interval, attempts.restart, &step, error);
        let Candidate {
            end,
            method,
            seconds,
            detail,
            ..
        } = step;
        let controls = self.study.controls;
        let time = interval.time;
        let previous = interval.origin.state;
        let stopped = &attempts.stopped;
        let recovery = &mut self.restart;
        recovery.post_switch = attempts.mode_rejected && values.active_mode_changed;
        if recovery.post_switch || self.events.actions_changed {
            recovery.mode_horizon = None;
        }
        let mut values = *values;
        if stopped != &previous.logic_stopped_stations {
            for id in stopped.symmetric_difference(&previous.logic_stopped_stations) {
                self.diagnostics
                    .station_switch_intervals
                    .push(StationSwitchInterval {
                        station_id: id.clone(),
                        start_time_s: time,
                        end_time_s: end,
                        logic_stopped: stopped.contains(id),
                    });
            }
            recovery.smoothing = Some(previous.clone());
            recovery.smoothing_steps = 0;
        }
        if attempts.restart
            && let Some(reference) = &recovery.smoothing
        {
            // Euler steps keep growing while the front stays steep, then TR-BDF2 resumes.
            recovery.smoothing_steps += 1;
            self.diagnostics.restart_euler_steps += 1;
            let growth = (seconds * controls.max_step_ratio).min(controls.max_seconds);
            if recovery.smoothing_steps < FRONT_MAX_EULER_STEPS
                && let Some(next) = recovery.continuation(&values.state, reference, growth)
            {
                self.proposed = next;
            } else {
                recovery.smoothing = None;
            }
        }
        values.stage_state = None;

        TimedSample {
            time_s: end,
            integrator: method,
            normalized_error: error,
            detailed: detail || !self.on_demand,
            values,
        }
    }

    /// Compact posterior replay only needs the latest origin. This choice
    /// leaves the detail grid and observation of every accepted step intact.
    pub(super) fn publish(
        &mut self,
        samples: &mut Vec<TimedSample>,
        sample: TimedSample,
        seconds: f64,
        last_only: bool,
    ) {
        let end = sample.time_s;
        self.accepted_steps += 1;
        if last_only {
            samples.clear();
        }
        samples.push(sample);
        if self.config.retain_outputs_only && samples.len() >= 2 {
            // The sample before the new one is only kept on the output grid.
            let before = samples.len() - 2;
            let on_grid = self
                .output_times
                .binary_search_by(|time| time.total_cmp(&samples[before].time_s))
                .is_ok();
            if !on_grid {
                samples.remove(before);
            }
        }
        self.last_seconds = Some(seconds);
        self.time = end;
    }
}

impl Restart {
    fn continuation(
        &self,
        state: &TransientState,
        reference: &TransientState,
        growth: f64,
    ) -> Option<f64> {
        #[cfg(test)]
        if let Some(trial) = self.experiment {
            return trial.continuation(state, reference, growth);
        }
        front_is_steep(state, reference).then_some(growth)
    }
}
