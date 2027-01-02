//! One hydraulic stage at fixed gas properties. The coupling iteration owns
//! the gas prediction and may repeat this solve before advancing any parcels.

use super::*;
use crate::{
    options::PipeStorage,
    steady::newton::{self, LinearizationContext, SolvedStep, StepSeed},
    transient::{pipe::PipeForcing, quality::GasField},
};

impl TransientStepper<'_, '_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn solve_stage(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        scheme: StageScheme<'_>,
        stamp: &ModelStamp,
        quality: Option<&GasField<'_>>,
        start: Option<&TransientState>,
        publish: bool,
        origin: &TransientState,
    ) -> Result<AcceptedStage, SolveError> {
        // The isentropic storage keeps the origin of each pipe point from the first step on;
        // the thermal relaxation starts from zero offsets at a steady departure.
        let anchored = previous
            .anchored_storage(pipe_storage(self.config, stamp))
            .map_err(|why| ill_posed(stamp, why, vec![]))?;
        let previous = anchored.as_ref().unwrap_or(previous);
        // A pipe with algebraic momentum can provide an undamped flow split.
        // Keep the explicit station checks for configurations outside inertial low Mach.
        let contract_bypasses =
            self.config.quasi_steady_below_m.is_none() && !stamp.model_options().convective_term;
        #[cfg(feature = "d14-timings")]
        let _cost_preparation = crate::timings::scope("preparation");
        let topology = structure::build_transient(self.network, conditions, contract_bypasses)
            .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
        let system = System::prepare_transient(
            self.network,
            &topology,
            self.config,
            stamp.model_options(),
            conditions,
            previous,
            quality,
            Some(&mut self.layout),
        )
        .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_preparation);
        StageEquations {
            system: &system,
            config: self.config,
            conditions,
            previous,
            origin,
            stamp,
            seconds,
            scheme,
        }
        .solve(self, start, publish, quality.is_some())
    }
}

/// Keep Newton's mode reader and the stage checks on the same prepared
/// system, boundary conditions and tolerances. No history or cache is owned.
struct StageEquations<'a> {
    system: &'a System<'a>,
    config: &'a TransientConfig<'a>,
    conditions: &'a SimulationConditions,
    /// Hydraulic history (the intermediate state for BDF).
    previous: &'a TransientState,
    /// Start of the transport span, used for wall exchange.
    origin: &'a TransientState,
    stamp: &'a ModelStamp,
    seconds: f64,
    scheme: StageScheme<'a>,
}

impl StageEquations<'_> {
    fn solve(
        &self,
        stepper: &mut TransientStepper<'_, '_>,
        start: Option<&TransientState>,
        publish: bool,
        tracks_gas: bool,
    ) -> Result<AcceptedStage, SolveError> {
        let Self {
            system,
            previous,
            stamp,
            seconds,
            scheme,
            ..
        } = *self;
        let report_error = |reason| ill_posed(stamp, reason, vec![]);
        // Only the guess may come from a composition correction. The pressure
        // anchor and cell history always come from the physical stage input.
        #[cfg(feature = "d14-timings")]
        let _cost_history = crate::timings::scope("history");
        let (initial, historical) = system.transient_seed(previous).map_err(report_error)?;
        let correction = start
            .map(|guess| system.transient_seed(guess).map(|(values, _)| values))
            .transpose()
            .map_err(report_error)?;
        let mut check_floor = |values: &[f64]| {
            system
                .check_inverse_cfl(values, &historical, seconds)
                .map_err(|refusal| {
                    stepper.cfl_refusal = refusal.required_ratio;
                    refusal.reason
                })
        };
        check_floor(correction.as_deref().unwrap_or(&initial)).map_err(report_error)?;
        let mut forcing = system
            .transient_forcing(&historical, seconds, scheme, stepper.cache.previous(system))
            .map_err(report_error)?;
        let coupled = if pipe_storage(self.config, stamp) == PipeStorage::ThermalRelaxation {
            thermal::stage_exchange(system.network, &self.config.hydraulic, self.origin)
                .map_err(report_error)?
        } else {
            None
        };
        system
            .relax_storage(
                &historical,
                &mut forcing,
                scheme.elapsed_seconds(seconds),
                self.config.exchange_time_factor,
                self.config.exact_relaxed_storage,
                coupled.as_ref(),
            )
            .map_err(report_error)?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_history);

        let solved = self.newton(
            StepSeed {
                initial,
                correction,
            },
            TimeTerm::Implicit { forcing: &forcing },
            &mut stepper.cache,
        )?;
        let mut factorizations = solved.factorizations;
        let failure = |reason| SolveError::NotConverged {
            reason,
            report: solved.report.clone(),
            model_stamp: Box::new(stamp.clone()),
        };
        #[cfg(feature = "d14-timings")]
        let _cost_results = crate::timings::scope("results");
        let inverse_cfl = check_floor(&solved.state).map_err(failure)?;
        // Parcel transport reads the full result of every stage.
        let hydraulics = self
            .hydraulics(&solved.state, publish || tracks_gas)
            .map_err(failure)?;
        self.check_active_devices(&solved.state, &hydraulics)?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_results);
        #[cfg(feature = "d14-timings")]
        let _cost_state = crate::timings::scope("state");
        let (mut state, linepack, change) = system
            .transient_result(
                &solved.state,
                &historical,
                &forcing,
                carries_defect(stamp.solver_options(), tracks_gas),
                &hydraulics,
            )
            .map_err(failure)?;
        state
            .pipe_isentropic_reference_pa_abs
            .clone_from(&previous.pipe_isentropic_reference_pa_abs);
        #[cfg(feature = "d14-timings")]
        drop(_cost_state);

        if stepper.estimate_euler_error
            && matches!(scheme, StageScheme::Euler)
            && !modes_changed(previous, &state)
        {
            stepper.euler_error = Some(
                self.euler_error(&forcing, &solved, &mut factorizations, &stepper.cache)
                    .map_err(failure)?,
            );
        }
        // A small net flow can be lost when all inlets precede all withdrawals.
        let nodes = hydraulics.net_injection_kg_s.values().copied();
        let fuel = hydraulics.compressor_stations.values().map(|s| s.fuel_kg_s);
        let boundary_flow = boundary_exchange(nodes, fuel, stamp.solver_options());
        if !boundary_flow.is_finite() {
            return Err(failure("nonfinite net boundary flow".into()));
        }
        let transport = tracks_gas
            .then(|| self.transport_snapshot(&state, &hydraulics))
            .transpose()
            .map_err(failure)?;
        Ok(AcceptedStage {
            state,
            hydraulics,
            report: solved.report,
            balances: solved.balances,
            numeric_factorizations: factorizations,
            inverse_cfl,
            linepack,
            change,
            boundary_flow,
            exit_mass_kg: None,
            transport,
        })
    }

    fn newton(
        &self,
        seed: StepSeed,
        time: TimeTerm<'_>,
        cache: &mut TransientLinearCache,
    ) -> Result<SolvedStep, SolveError> {
        let stamp = self.stamp;
        // With a finite, nonzero exchange time, the relaxation storage slope depends on the
        // time elapsed since the history state, which differs between the TR and BDF stages.
        let factor = self.config.exchange_time_factor;
        let elapsed_slope = pipe_storage(self.config, stamp) == PipeStorage::ThermalRelaxation
            && factor > 0.0
            && factor.is_finite();
        let context = LinearizationContext {
            seconds: self.seconds,
            model: *stamp.model_options(),
            pressure_ref: self.system.pressure_ref,
            flow_ref: self.system.flow_ref,
            // Isothermal stages share the same LU but have distinct prediction histories.
            slot: usize::from(
                (elapsed_slope || stamp.model_options().pipe_storage.is_isothermal())
                    && matches!(self.scheme, StageScheme::Bdf { .. }),
            ),
        };
        #[cfg(feature = "d14-timings")]
        let _cost_newton_total = crate::timings::scope("newton_total");
        newton::solve_step(
            self.system,
            seed,
            time,
            stamp.solver_options(),
            cache,
            context,
            &|state| {
                // Use the publication path, including modes on contracted links.
                let hydraulic = self.hydraulics(state, false).ok()?;
                Some(ModeSnapshot::from_hydraulics(&hydraulic))
            },
        )
        .map_err(|failure| SolveError::NotConverged {
            reason: failure.reason.to_string(),
            report: failure.report,
            model_stamp: Box::new(stamp.clone()),
        })
    }

    fn hydraulics(&self, values: &[f64], detail: bool) -> Result<SteadyResult, String> {
        self.system.results_detailed(
            values,
            self.conditions,
            &self.config.hydraulic,
            self.stamp.model_options(),
            self.stamp.solver_options().relative_tolerance,
            detail,
        )
    }

    fn check_active_devices(
        &self,
        values: &[f64],
        hydraulics: &SteadyResult,
    ) -> Result<(), SolveError> {
        let stamp = self.stamp;
        if let Some(objects) =
            self.system
                .station_bypass_circulation(values, hydraulics, stamp.solver_options())
        {
            return Err(ill_posed(
                stamp,
                "indeterminate station bypass circulation during step",
                objects,
            ));
        }
        self.system
            .structure
            .check_solution_parallel_sharing(
                self.system.network,
                self.conditions,
                &hydraulics.element_modes,
                &hydraulics.mass_flow_kg_s,
            )
            .map_err(|error| ill_posed(stamp, &error, error.objects()))
    }

    fn euler_error(
        &self,
        forcing: &[PipeForcing],
        solved: &SolvedStep,
        factorizations: &mut u32,
        cache: &TransientLinearCache,
    ) -> Result<f64, String> {
        self.system.euler_step_error(
            &solved.state,
            self.previous,
            self.seconds,
            forcing,
            self.stamp.solver_options().step_control,
            |rhs| {
                *factorizations += 1;
                cache.solve_current_tangent(
                    self.system,
                    &solved.state,
                    TimeTerm::Implicit { forcing },
                    &solved.floating,
                    rhs,
                )
            },
        )
    }

    fn transport_snapshot(
        &self,
        state: &TransientState,
        hydraulics: &SteadyResult,
    ) -> Result<PhaseSnapshot, String> {
        let flows = quality::flow_snapshot(
            self.system.network,
            state,
            hydraulics,
            self.stamp.solver_options(),
            self.system.flow_ref,
        );
        let station_discharge_temperature_k = if self.config.hydraulic.thermal.is_some() {
            thermal::station_temperatures(hydraulics)?
        } else {
            BTreeMap::new()
        };
        Ok(PhaseSnapshot {
            flows,
            station_discharge_temperature_k,
        })
    }
}
