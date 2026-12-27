//! One attempt of a step: solve, compare, and tell whether to accept, shorten or switch modes.

use super::*;

pub(super) enum Trial {
    Accepted(Box<TransientResult>, Option<f64>, Vec<(usize, f64)>),
    Rejected { error: f64, embedded: bool },
    ModeChange,
    /// The set of stations closed for a reversed pressure rise changed: redo the interval with it.
    StationSwitch(BTreeSet<String>),
}

pub(super) struct ScheduledStepper<'a, 'study> {
    pub(super) network: &'a Network,
    pub(super) stepper: TransientStepper<'a, 'study>,
    pub(super) half_stepper: TransientStepper<'a, 'study>,
    pub(super) schedule: BoundarySchedule,
    pub(super) boundary: TransportBoundary,
    pub(super) stamp: &'a ModelStamp,
    pub(super) controls: StepControl,
    pub(super) lagged_transport: bool,
    pub(super) algebraic_momentum: BTreeSet<&'a str>,
    /// Step derivative `h·f` of the last accepted state, for the embedded estimator.
    pub(super) fsal: Option<Fsal>,
    pub(super) stages: u32,
}

/// `z₃ = h·f(y_{n+1})` of the last accepted TR-BDF2 step, which is `z₁` of the next one.
pub(super) struct Fsal {
    pub(super) z3: Vec<f64>,
    pub(super) seconds: f64,
}

impl ScheduledStepper<'_, '_> {
    /// Largest `floor / received stage` ratio of the inverse-CFL refusals since the last call.
    pub(super) fn take_cfl_refusal(&mut self) -> Option<f64> {
        let full = self.stepper.take_cfl_refusal();
        let half = self.half_stepper.take_cfl_refusal();
        match (full, half) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    pub(super) fn reset_factors(&mut self) {
        self.stepper.reset_factors();
        self.half_stepper.reset_factors();
        self.fsal = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn trial(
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
        if (restart && (!self.stepper.estimate_euler_error || full.active_mode_changed))
            || !self.controls.adaptive
        {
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
                Ok(Trial::Rejected { error, embedded: false })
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
            return Ok(Trial::Rejected { error, embedded: false });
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
    pub(super) fn stage_crossings(&self, stages: &[(f64, Option<&TransientState>)]) -> Vec<(usize, f64)> {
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
    pub(super) fn station_switch(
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

    pub(super) fn stage_count(method: Integrator) -> u32 {
        if method == Integrator::TrBdf2 { 2 } else { 1 }
    }

    /// Error of a TR-BDF2 step by the embedded third-order pair, with no further solve.
    pub(super) fn embedded_outcome(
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
            return Ok(Trial::Rejected { error, embedded: true });
        }
        self.fsal = Some(Fsal { z3, seconds });
        Ok(Trial::Accepted(Box::new(full), Some(error), stages))
    }

    /// Derivative history of a step taken with step doubling, from its last half step.
    pub(super) fn stage_derivative_of(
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
    pub(super) fn advance(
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
