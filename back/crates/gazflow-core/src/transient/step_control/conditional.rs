//! Refine witnesses before recording triggers. Apply commands only after observation.

use super::*;

pub(super) struct Events<'a> {
    pub(super) schedule: &'a BoundarySchedule,
    armed: Vec<bool>,
    // Physical action time, declaration index, and command.
    actions: Vec<(f64, usize, &'a EventAction)>,
    pub(super) actions_changed: bool,
    // Last triggered endpoint and finest tolerance among crossing events.
    pub(super) bracket: Option<(f64, f64)>,
}

impl<'a> Events<'a> {
    pub(super) fn new(
        network: &Network,
        schedule: &'a BoundarySchedule,
        initial: &TransientState,
        stamp: &ModelStamp,
        diagnostics: &mut TransientDiagnostics,
    ) -> Result<Self, SolveError> {
        let conditional = schedule.conditional_events();
        for event in conditional {
            event
                .check_network(network)
                .map_err(|(reason, object)| ill_posed(stamp, reason, vec![object]))?;
        }
        diagnostics.conditional_monitoring =
            (!conditional.is_empty()).then(EventMonitoring::default);
        let armed: Vec<bool> = conditional
            .iter()
            .map(|event| {
                event
                    .value(initial)
                    .is_some_and(|value| !event.triggered(value))
            })
            .collect();

        Ok(Self {
            schedule,
            armed,
            actions: Vec::new(),
            actions_changed: false,
            bracket: None,
        })
    }

    pub(super) fn adjust_proposal(&mut self, time: f64, proposed: &mut f64) {
        if let Some((upper, tolerance)) = self.bracket {
            if time >= upper {
                self.bracket = None;
            } else if upper - time <= tolerance {
                *proposed = upper - time;
            } else {
                *proposed = (upper - time) / 2.0;
            }
        }
    }
}

impl Controller<'_, '_> {
    /// A hydraulic acceptance may still require refinement. Only a final
    /// endpoint can disarm events, queue actions or alter monitoring.
    pub(super) fn check_events(
        &mut self,
        interval: &Interval<'_>,
        step: &Candidate,
        values: &TransientResult,
        stages: Vec<(usize, f64)>,
    ) -> Result<Option<f64>, SolveError> {
        let conditional = self.events.schedule.conditional_events();
        let previous = interval.origin.state;
        let time = interval.time;
        let Candidate { end, seconds, .. } = *step;
        let armed = &self.events.armed;
        let crossed: Vec<_> = conditional
            .iter()
            .enumerate()
            .filter(|(index, _)| armed[*index])
            .filter_map(|(index, event)| {
                event
                    .value(&values.state)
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
        let first_interior = interior_crossings
            .iter()
            .map(|(_, when)| *when)
            .reduce(f64::min);
        if let Some(when) = first_interior
            && let Some(smaller) = step.refine(interval, when - time)
        {
            // A stage is only a witness. Retry with a possible accepted endpoint
            // at that time before reporting a trigger or applying a command.
            return Ok(Some(smaller));
        }
        if !crossed.is_empty() {
            // The crossing lies in `[time, end]`: bisect the step down to the
            // finest declared tolerance, unless the step limits forbid it.
            let tolerance = crossed
                .iter()
                .map(|&(i, _)| conditional[i].time_tolerance_s)
                .fold(f64::INFINITY, f64::min);
            let smaller = if observed_seconds > tolerance {
                step.refine(interval, seconds / 2.0)
            } else {
                None
            };
            if let Some(smaller) = smaller {
                self.events.bracket = Some((end, tolerance));
                return Ok(Some(smaller));
            }
            self.events.trigger(
                &crossed,
                time,
                end,
                self.duration_s,
                self.study.stamp,
                self.diagnostics,
            )?;
        }
        let diagnostics = &mut *self.diagnostics;
        if let Some(monitoring) = &mut diagnostics.conditional_monitoring {
            for (index, _) in interior_crossings {
                monitoring.record(
                    &conditional[index],
                    time,
                    end,
                    UnresolvedEventReason::InteriorWitness,
                );
            }
        }
        for (event, armed) in conditional.iter().zip(&mut self.events.armed) {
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

        Ok(None)
    }
}

impl Events<'_> {
    fn trigger(
        &mut self,
        crossed: &[(usize, f64)],
        time: f64,
        end: f64,
        duration_s: f64,
        stamp: &ModelStamp,
        diagnostics: &mut TransientDiagnostics,
    ) -> Result<(), SolveError> {
        let conditional = self.schedule.conditional_events();
        let observed_seconds = end - time;
        if let Some(event) = crossed
            .iter()
            .map(|&(i, _)| &conditional[i])
            .find(|event| !(end + event.delay_s).is_finite())
        {
            return Err(ill_posed(
                stamp,
                "conditional event action time is not finite",
                vec![event.id.clone()],
            ));
        }
        // All the triggers read the same accepted hydraulic state. Actions
        // at the same instant are applied in declaration order afterward.
        for &(i, value) in crossed {
            let event = &conditional[i];
            self.armed[i] = false;
            let action_time = end + event.delay_s;
            let tolerance_met = observed_seconds <= event.time_tolerance_s;
            if !tolerance_met && let Some(monitoring) = &mut diagnostics.conditional_monitoring {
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
                self.actions.push((action_time, i, &event.action));
                self.actions_changed = true;
            }
        }
        self.bracket = None;

        Ok(())
    }

    pub(super) fn apply_actions(
        &mut self,
        study: &mut ScheduledStepper<'_, '_>,
    ) -> Result<(), SolveError> {
        if self.actions_changed {
            self.actions_changed = false;
            let rebuilt = self
                .schedule
                .with_actions(&self.actions)
                .map_err(|error| ill_posed(study.stamp, error, vec![]))?;

            setup::validate_knots(study.network, &rebuilt, study.stamp)?;
            study.schedule = rebuilt;
        }
        Ok(())
    }
}
