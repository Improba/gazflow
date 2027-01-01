//! Replay and capture at accepted endpoints in the C12 experiments.

use super::*;
use crate::transient::prefix::C12Prefix;

impl Controller<'_, '_> {
    pub(super) fn restore(
        &mut self,
        experiment: Option<&mut C12Prefix>,
        stock: Option<&stock::Slot>,
        initial: &TransientState,
        initial_equilibrium: &InitialEquilibrium,
        samples: &mut Vec<TimedSample>,
        observe: &mut impl FnMut(&TransientState, &TimedSample, &TransientDiagnostics) -> bool,
    ) -> Result<bool, SolveError> {
        let study = &mut self.study;
        let diagnostics = &mut *self.diagnostics;
        if let Some(prefix) = experiment
            && let Some(checkpoint) = prefix.enter(
                study.network,
                self.events.schedule,
                self.config,
                initial,
                self.duration_s,
                study.stamp,
                initial_equilibrium,
            )?
        {
            // Rebuild every observer in ordinary acceptance order on the original timeline.
            let mut previous = initial;
            for sample in &checkpoint.history {
                if !observe(previous, sample, diagnostics) {
                    return Ok(false);
                }
                previous = &sample.values.state;
            }
            let last = checkpoint.history.last().expect("verified C12 history");
            samples.push(last.clone());
            self.time = last.time_s;
            self.accepted_steps = checkpoint.history.len();
            self.proposed = checkpoint.proposed;
            self.last_seconds = Some(checkpoint.last_seconds);
            study.stages = checkpoint.stages;
            study.stepper.cache = checkpoint.cache.clone();
        }
        if let Some(point) = stock.and_then(|slot| slot.point.as_ref()) {
            self.time = point.last.time_s;
            samples.push(point.last.clone());
            self.proposed = point.proposed;
            self.last_seconds = Some(point.seconds);
            self.accepted_steps = point.accepted;
            self.rejected_steps = point.rejected;
            *diagnostics = point.diagnostics.clone();
            study.stages = point.stages;
            study.stepper.cache = point.cache.clone();
        }

        Ok(true)
    }

    pub(super) fn checkpoint(
        &self,
        experiment: Option<&mut C12Prefix>,
        stock: Option<&mut stock::Slot>,
        samples: &[TimedSample],
        seconds: f64,
        attempts: &Attempts,
    ) -> Result<(), SolveError> {
        let study = &self.study;
        let diagnostics = &*self.diagnostics;
        let recovery = &self.restart;
        let proposed = self.proposed;
        if let Some(prefix) = experiment
            && self.time <= prefix.cut_s()
        {
            let clean = !recovery.filtered
                && !recovery.post_switch
                && recovery.smoothing.is_none()
                && !attempts.restart
                && !attempts.floor_redone
                && !attempts.mode_rejected
                && !attempts.error_rejected
                && attempts.station_redos == 0
                && study.fsal.is_none()
                && self.rejected_steps == 0
                && diagnostics.step_reductions.is_empty()
                && diagnostics.restart_euler_steps == 0;
            prefix.accept(
                samples.last().expect("accepted sample"),
                seconds,
                proposed,
                study.stages,
                clean,
                &study.stepper.cache,
                study.stamp,
            )?;
        }
        // The single snapshot cannot carry a pending restart,
        // an event bracket or a derivative across the cut.
        if let Some(slot) = stock
            && self.time == slot.cut_s
            && slot.point.is_none()
            && !recovery.filtered
            && !recovery.post_switch
            && recovery.smoothing.is_none()
            && recovery.mode_horizon.is_none()
            && self.events.bracket.is_none()
            && !self.events.actions_changed
            && study.fsal.is_none()
            && !study.stepper.estimate_euler_error
            && self.events.schedule.conditional_events().is_empty()
        {
            slot.point = Some(stock::Point {
                last: samples.last().expect("accepted step").clone(),
                proposed,
                seconds,
                stages: study.stages,
                accepted: self.accepted_steps,
                rejected: self.rejected_steps,
                diagnostics: diagnostics.clone(),
                cache: study.stepper.cache.clone(),
            });
        }

        Ok(())
    }
}
