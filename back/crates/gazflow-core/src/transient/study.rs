use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    assembly::{
        structure,
        system::{ActiveAssembly, System, TimeTerm},
    },
    elements::{
        active::ActiveMode,
        complementarity::NcpMethod,
        pipe::IsothermalGas,
        station::law::{StationEquation, StationMode},
    },
    network::{Element, Network, SimulationConditions},
    options::Integrator,
    result::{ConvergenceReport, ModelStamp, Solution, SolveError},
    steady::{
        self, SteadyConfig, SteadyResult,
        newton::{LinearizationContext, TransientLinearCache},
    },
};

use super::{
    integrator::{IMPLICIT_WEIGHT, StageScheme, tr_bdf2_mass_weights},
    mesh::PipeMesh,
    pipe::PipeForcing,
};

/// Hydraulic closures shared with the stationary study and the optional short-pipe reduction.
pub struct TransientConfig<'a> {
    pub hydraulic: SteadyConfig<'a>,
    /// A one-cell pipe at or below this physical length retains storage with algebraic momentum.
    pub quasi_steady_below_m: Option<f64>,
}

impl<'a> TransientConfig<'a> {
    pub fn new(hydraulic: SteadyConfig<'a>) -> Self {
        Self {
            hydraulic,
            quasi_steady_below_m: None,
        }
    }
}

/// One accepted pipe point in the stored orientation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PipePointState {
    pub pressure_pa_abs: f64,
    pub density_kg_m3: f64,
    pub mass_flow_kg_s: f64,
}

/// The previously accepted active equations, when present in a restart file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModeSnapshot {
    pub elements: BTreeMap<String, ActiveMode>,
    pub stations: BTreeMap<String, (StationMode, StationEquation)>,
}

impl ModeSnapshot {
    pub(crate) fn from_hydraulics(hydraulics: &SteadyResult) -> Self {
        Self {
            elements: hydraulics.element_modes.clone(),
            stations: hydraulics
                .compressor_stations
                .iter()
                .map(|(id, station)| (id.clone(), (station.mode, station.active_equation)))
                .collect(),
        }
    }
}

/// Accepted isothermal state for the next physical step.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransientState {
    pub pressure_pa_abs: BTreeMap<String, f64>,
    pub pipes: BTreeMap<String, Vec<PipePointState>>,
    pub element_inlet_flow_kg_s: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<ModeSnapshot>,
    #[serde(default)]
    pub cumulative_boundary_mass_kg: f64,
    #[serde(default)]
    pub cumulative_balance_error_kg: f64,
}

/// Residual summary over all pipe continuity rows of the accepted method stages.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct CellBalance {
    pub max_error_kg_s: f64,
    pub max_relative_to_dynamic_terms: f64,
}

/// Strict lower bound on an implicit stage at the given physical state.
#[derive(Clone, Debug, Serialize)]
pub struct InverseCourantFloor {
    pub pipe_cell: String,
    pub seconds: f64,
}

/// Hydraulic state and conservative step balance.
#[derive(Clone, Debug, Serialize)]
pub struct TransientResult {
    pub state: TransientState,
    pub hydraulics: SteadyResult,
    pub linepack_kg: f64,
    pub linepack_change_kg: f64,
    pub net_boundary_mass_kg: f64,
    pub linepack_balance_error_kg: f64,
    pub linepack_relative_imbalance: f64,
    pub cell_balance: CellBalance,
    pub numeric_factorizations: u32,
    pub inverse_cfl: Option<InverseCourantFloor>,
    /// An implicit stage selected active equations distinct from a neighboring accepted state.
    pub active_mode_changed: bool,
}

pub(super) fn ill_posed(
    stamp: &ModelStamp,
    reason: impl ToString,
    objects: Vec<String>,
) -> SolveError {
    SolveError::IllPosed {
        reason: reason.to_string(),
        objects,
        model_stamp: Box::new(stamp.clone()),
    }
}

/// Residuals of the initial state with the physical time derivatives set to zero.
#[derive(Clone, Debug, Serialize)]
pub struct InitialEquilibrium {
    pub is_equilibrium: bool,
    pub report: ConvergenceReport,
    pub max_relative_pressure_mismatch: f64,
    pub max_relative_density_mismatch: f64,
    pub inverse_cfl: Option<InverseCourantFloor>,
}

pub(super) fn initial_equilibrium(
    network: &Network,
    conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    state: &TransientState,
    stamp: &ModelStamp,
) -> Result<InitialEquilibrium, SolveError> {
    let report_error = |reason| ill_posed(stamp, reason, vec![]);
    let topology = structure::build_transient(network, conditions)
        .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
    let system = System::prepare_transient(
        network,
        &topology,
        config,
        stamp.model_options(),
        conditions,
        state,
    )
    .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
    let (seed, old) = system.transient_seed(state).map_err(report_error)?;
    let forcing: Vec<_> = old.into_iter().map(PipeForcing::equilibrium).collect();
    let mut evaluation = system.evaluation();
    system
        .assemble_with_modes(
            &seed,
            TimeTerm::Implicit { forcing: &forcing },
            None,
            false,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &structure::FloatingState::default(),
            },
            &mut evaluation,
        )
        .map_err(report_error)?;
    let report = system.report(&evaluation, 0, 0.0);
    let (pressure, density) = system
        .transient_history_mismatch(&seed, state)
        .map_err(report_error)?;
    let options = stamp.solver_options();
    Ok(InitialEquilibrium {
        is_equilibrium: report.scaled_residual <= options.relative_tolerance
            && report.relative_mass_imbalance <= options.continuity_tolerance
            && pressure <= options.relative_tolerance
            && density <= options.relative_tolerance,
        report,
        max_relative_pressure_mismatch: pressure,
        max_relative_density_mismatch: density,
        inverse_cfl: system.inverse_cfl_floor(&seed).map_err(report_error)?,
    })
}

/// Builds the conservative pipe history from a checked stationary result on the common mesh.
pub fn initial_state(
    network: &Network,
    config: &TransientConfig<'_>,
    solution: &Solution<SteadyResult>,
) -> Result<TransientState, SolveError> {
    let stationary = solution.values();
    let stamp = solution.stamp();
    network
        .validate_fields()
        .map_err(|error| ill_posed(stamp, &error, vec![error.object.clone()]))?;
    config
        .hydraulic
        .validate(stamp.model_options(), stamp.eos_evaluation())
        .map_err(|error| ill_posed(stamp, error, vec![]))?;
    let mut gas = IsothermalGas::new(
        config.hydraulic.eos,
        config.hydraulic.composition,
        config.hydraulic.temperature,
    );
    if let Some((table, fractions)) = config.hydraulic.table {
        gas = gas
            .with_table(table, fractions)
            .map_err(|error| ill_posed(stamp, error, vec![]))?;
    }
    let elevations: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|node| (&node.id, node.elevation_m))
        .collect();
    let mut pipes = BTreeMap::new();
    for element in &network.elements {
        let Element::Pipe { link, length_m, .. } = element else {
            continue;
        };
        let report_error = |error| ill_posed(stamp, error, vec![link.id.clone()]);
        let mesh = PipeMesh::new(
            length_m.metres(),
            elevations[&link.to] - elevations[&link.from],
            config.hydraulic.max_cell_length_m,
        )
        .map_err(|error| ill_posed(stamp, error, vec![link.id.clone()]))?;
        let missing = || report_error("missing stationary pipe state");
        let from = *stationary
            .pressure_pa_abs
            .get(&link.from)
            .ok_or_else(missing)?;
        let to = *stationary
            .pressure_pa_abs
            .get(&link.to)
            .ok_or_else(missing)?;
        let inside = stationary
            .pipe_internal_pressure_pa_abs
            .get(&link.id)
            .ok_or_else(missing)?;
        let flow = *stationary
            .mass_flow_kg_s
            .get(&link.id)
            .ok_or_else(missing)?;
        if inside.len() + 2 != mesh.point_count() {
            return Err(report_error("stationary and transient pipe meshes differ"));
        }
        let points = std::iter::once(from)
            .chain(inside.iter().copied())
            .chain(std::iter::once(to))
            .map(|pressure| {
                let rho = gas
                    .density_only(pressure)
                    .map_err(|error| ill_posed(stamp, error, vec![link.id.clone()]))?;
                Ok(PipePointState {
                    pressure_pa_abs: pressure,
                    density_kg_m3: rho,
                    mass_flow_kg_s: flow,
                })
            })
            .collect::<Result<Vec<_>, SolveError>>()?;
        pipes.insert(link.id.clone(), points);
    }
    Ok(TransientState {
        pressure_pa_abs: stationary.pressure_pa_abs.clone(),
        pipes,
        element_inlet_flow_kg_s: stationary.mass_flow_kg_s.clone(),
        modes: Some(ModeSnapshot::from_hydraulics(stationary)),
        cumulative_boundary_mass_kg: 0.0,
        cumulative_balance_error_kg: 0.0,
    })
}

/// Advances a succession of steps on one network while reusing compatible sparse factors.
pub struct TransientStepper<'a, 'study> {
    network: &'a Network,
    config: &'a TransientConfig<'study>,
    cache: TransientLinearCache,
}

impl<'a, 'study> TransientStepper<'a, 'study> {
    pub fn new(network: &'a Network, config: &'a TransientConfig<'study>) -> Self {
        Self {
            network,
            config,
            cache: TransientLinearCache::default(),
        }
    }

    /// Discards the numerical and symbolic factors before an explicit topology restart.
    pub fn reset_factors(&mut self) {
        self.cache = TransientLinearCache::default();
    }

    /// Takes one implicit Euler step without changing the recorded old densities.
    pub fn euler(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        stamp: ModelStamp,
    ) -> Result<Solution<TransientResult>, SolveError> {
        validate_step(
            Integrator::ImplicitEuler,
            self.config,
            previous,
            seconds,
            &stamp,
        )?;
        let stage = self.solve_stage(conditions, previous, seconds, StageScheme::Euler, &stamp)?;
        let net_boundary_mass = seconds * stage.boundary_flow;
        let mode_changed = modes_changed(previous, &stage.state);
        finish(stage, previous, net_boundary_mass, mode_changed, stamp)
    }

    /// Advances one TR-BDF2 step. The intermediate conditions are at `t + γ Δt`.
    pub fn tr_bdf2(
        &mut self,
        intermediate_conditions: &SimulationConditions,
        final_conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        stamp: ModelStamp,
    ) -> Result<Solution<TransientResult>, SolveError> {
        validate_step(Integrator::TrBdf2, self.config, previous, seconds, &stamp)?;
        if intermediate_conditions.closed_elements != final_conditions.closed_elements {
            return Err(ill_posed(
                &stamp,
                "restart with Euler at a topology change",
                vec![],
            ));
        }
        let stage_seconds = IMPLICIT_WEIGHT * seconds;
        let intermediate = self.solve_stage(
            intermediate_conditions,
            previous,
            stage_seconds,
            StageScheme::Trapezoidal,
            &stamp,
        )?;
        let mut last = self.solve_stage(
            final_conditions,
            &intermediate.state,
            stage_seconds,
            StageScheme::Bdf { initial: previous },
            &stamp,
        )?;
        let previous_boundary: f64 = previous
            .pipes
            .values()
            .map(|points| {
                points
                    .first()
                    .zip(points.last())
                    .map_or(0.0, |(first, last)| {
                        first.mass_flow_kg_s - last.mass_flow_kg_s
                    })
            })
            .sum();
        let weights = tr_bdf2_mass_weights();
        let net_boundary_mass = seconds
            * (weights[0] * previous_boundary
                + weights[1] * intermediate.boundary_flow
                + weights[2] * last.boundary_flow);
        last.change += intermediate.change;
        last.report.iterations = last
            .report
            .iterations
            .saturating_add(intermediate.report.iterations);
        last.numeric_factorizations += intermediate.numeric_factorizations;
        last.balances.max_error_kg_s = last
            .balances
            .max_error_kg_s
            .max(intermediate.balances.max_error_kg_s);
        last.balances.max_relative_to_dynamic_terms = last
            .balances
            .max_relative_to_dynamic_terms
            .max(intermediate.balances.max_relative_to_dynamic_terms);
        let mode_changed = modes_changed(previous, &intermediate.state)
            || modes_changed(&intermediate.state, &last.state);
        finish(last, previous, net_boundary_mass, mode_changed, stamp)
    }
}

/// Takes one implicit Euler step. A stepper retains factors across multiple steps.
pub fn step_euler(
    network: &Network,
    conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    TransientStepper::new(network, config).euler(conditions, previous, seconds, stamp)
}

/// Advances one L-stable TR-BDF2 step using the supplied intermediate and final boundaries.
pub fn step_tr_bdf2(
    network: &Network,
    intermediate_conditions: &SimulationConditions,
    final_conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    TransientStepper::new(network, config).tr_bdf2(
        intermediate_conditions,
        final_conditions,
        previous,
        seconds,
        stamp,
    )
}

fn validate_step(
    expected: Integrator,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: &ModelStamp,
) -> Result<(), SolveError> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(ill_posed(stamp, "invalid physical time step", vec![]));
    }
    if stamp.solver_options().integrator != expected {
        return Err(ill_posed(
            stamp,
            "physical time entry point and stamped integrator differ",
            vec![],
        ));
    }
    if config
        .quasi_steady_below_m
        .is_some_and(|x| !(x.is_finite() && x >= 0.0))
    {
        return Err(ill_posed(stamp, "invalid quasi-steady pipe length", vec![]));
    }
    if !(previous.cumulative_boundary_mass_kg.is_finite()
        && previous.cumulative_balance_error_kg.is_finite())
    {
        return Err(ill_posed(stamp, "invalid cumulative mass history", vec![]));
    }
    let mut options = *stamp.model_options();
    options.convective_term = false;
    config
        .hydraulic
        .validate(&options, stamp.eos_evaluation())
        .map_err(|error| ill_posed(stamp, error, vec![]))
}

struct AcceptedStage {
    state: TransientState,
    hydraulics: SteadyResult,
    report: ConvergenceReport,
    balances: CellBalance,
    numeric_factorizations: u32,
    inverse_cfl: Option<InverseCourantFloor>,
    linepack: f64,
    change: f64,
    boundary_flow: f64,
}

impl TransientStepper<'_, '_> {
    fn solve_stage(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        scheme: StageScheme<'_>,
        stamp: &ModelStamp,
    ) -> Result<AcceptedStage, SolveError> {
        let report_error = |reason| ill_posed(stamp, reason, vec![]);
        let topology = structure::build_transient(self.network, conditions)
            .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
        let system = System::prepare_transient(
            self.network,
            &topology,
            self.config,
            stamp.model_options(),
            conditions,
            previous,
        )
        .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
        let (seed, historical) = system.transient_seed(previous).map_err(report_error)?;
        system
            .check_inverse_cfl(&seed, seconds)
            .map_err(report_error)?;
        let forcing = system
            .transient_forcing(&historical, previous, seconds, scheme)
            .map_err(report_error)?;
        let time = TimeTerm::Implicit { forcing: &forcing };
        let context = LinearizationContext {
            seconds,
            model: *stamp.model_options(),
            pressure_ref: system.pressure_ref,
            flow_ref: system.flow_ref,
        };
        let (state, report, balances, numeric_factorizations) = steady::newton::solve_step(
            &system,
            seed,
            time,
            stamp.solver_options(),
            &mut self.cache,
            context,
        )
        .map_err(|failure| SolveError::NotConverged {
            reason: failure.reason,
            report: failure.report,
            model_stamp: Box::new(stamp.clone()),
        })?;
        let failure = |reason| SolveError::NotConverged {
            reason,
            report: report.clone(),
            model_stamp: Box::new(stamp.clone()),
        };
        let inverse_cfl = system.check_inverse_cfl(&state, seconds).map_err(failure)?;
        let hydraulics = system
            .results(
                &state,
                conditions,
                &self.config.hydraulic,
                stamp.model_options(),
                stamp.solver_options().relative_tolerance,
            )
            .map_err(failure)?;
        if let Some(objects) =
            system.station_bypass_circulation(&state, &hydraulics, stamp.solver_options())
        {
            return Err(ill_posed(
                stamp,
                "indeterminate station bypass circulation during step",
                objects,
            ));
        }
        topology
            .check_solution_parallel_sharing(
                self.network,
                conditions,
                &hydraulics.element_modes,
                &hydraulics.mass_flow_kg_s,
            )
            .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
        let (state, linepack, change) = system
            .transient_result(&state, &historical, &hydraulics)
            .map_err(failure)?;
        let fuel: f64 = hydraulics
            .compressor_stations
            .values()
            .map(|station| station.fuel_kg_s)
            .sum();
        let boundary_flow = hydraulics.net_injection_kg_s.values().copied().sum::<f64>() - fuel;
        if !boundary_flow.is_finite() {
            return Err(failure("nonfinite net boundary flow".into()));
        }
        Ok(AcceptedStage {
            state,
            hydraulics,
            report,
            balances,
            numeric_factorizations,
            inverse_cfl,
            linepack,
            change,
            boundary_flow,
        })
    }
}

fn modes_changed(before: &TransientState, after: &TransientState) -> bool {
    before.modes.is_some() && before.modes != after.modes
}

fn finish(
    stage: AcceptedStage,
    previous: &TransientState,
    net_boundary_mass_kg: f64,
    active_mode_changed: bool,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    let mut state = stage.state;
    let net = net_boundary_mass_kg;
    let error = stage.change - net;
    state.cumulative_boundary_mass_kg = previous.cumulative_boundary_mass_kg + net;
    state.cumulative_balance_error_kg = previous.cumulative_balance_error_kg + error;
    if ![
        net,
        error,
        state.cumulative_boundary_mass_kg,
        state.cumulative_balance_error_kg,
    ]
    .into_iter()
    .all(f64::is_finite)
    {
        return Err(SolveError::NotConverged {
            reason: "nonfinite total boundary mass or inventory balance".into(),
            report: stage.report,
            model_stamp: Box::new(stamp),
        });
    }
    let values = TransientResult {
        state,
        hydraulics: stage.hydraulics,
        linepack_kg: stage.linepack,
        linepack_change_kg: stage.change,
        net_boundary_mass_kg: net,
        linepack_balance_error_kg: error,
        linepack_relative_imbalance: error.abs()
            / (stage.change.abs() + net.abs()).max(f64::MIN_POSITIVE),
        cell_balance: stage.balances,
        numeric_factorizations: stage.numeric_factorizations,
        inverse_cfl: stage.inverse_cfl,
        active_mode_changed,
    };
    Solution::checked(values, stamp, stage.report)
}
