use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    assembly::{
        structure,
        system::{System, TimeTerm},
    },
    elements::pipe::IsothermalGas,
    network::{Element, Network, SimulationConditions},
    options::Integrator,
    result::{ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
};

use super::mesh::PipeMesh;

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

/// Accepted isothermal state for the next physical step.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransientState {
    pub pressure_pa_abs: BTreeMap<String, f64>,
    pub pipes: BTreeMap<String, Vec<PipePointState>>,
    pub element_inlet_flow_kg_s: BTreeMap<String, f64>,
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
}

fn ill_posed(stamp: &ModelStamp, reason: impl ToString, objects: Vec<String>) -> SolveError {
    SolveError::IllPosed {
        reason: reason.to_string(),
        objects,
        model_stamp: Box::new(stamp.clone()),
    }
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
                    .density(pressure)
                    .map_err(|error| ill_posed(stamp, error, vec![link.id.clone()]))?
                    .0;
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
    })
}

/// Takes one implicit Euler step without changing the recorded old densities.
pub fn step_euler(
    network: &Network,
    conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(ill_posed(&stamp, "invalid physical time step", vec![]));
    }
    if stamp.solver_options().integrator != Integrator::ImplicitEuler {
        return Err(ill_posed(
            &stamp,
            "the Euler entry point requires ImplicitEuler",
            vec![],
        ));
    }
    if config
        .quasi_steady_below_m
        .is_some_and(|x| !(x.is_finite() && x >= 0.0))
    {
        return Err(ill_posed(
            &stamp,
            "invalid quasi-steady pipe length",
            vec![],
        ));
    }
    let mut options = *stamp.model_options();
    options.convective_term = false;
    config
        .hydraulic
        .validate(&options, stamp.eos_evaluation())
        .map_err(|error| ill_posed(&stamp, error, vec![]))?;
    let topology = structure::build_transient(network, conditions)
        .map_err(|error| ill_posed(&stamp, &error, error.objects()))?;
    let system = System::prepare_transient(
        network,
        &topology,
        config,
        stamp.model_options(),
        conditions,
        previous,
    )
    .map_err(|error| ill_posed(&stamp, error.reason, error.objects))?;
    let (seed, historical) = system
        .transient_seed(previous)
        .map_err(|reason| ill_posed(&stamp, reason, vec![]))?;
    system
        .check_inverse_cfl(&seed, seconds)
        .map_err(|reason| ill_posed(&stamp, reason, vec![]))?;
    let time = TimeTerm::Implicit {
        dt: seconds,
        previous_state: &historical,
    };
    let (state, report) = steady::newton::solve_step(&system, seed, time, stamp.solver_options())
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
    system.check_inverse_cfl(&state, seconds).map_err(failure)?;
    let hydraulics = system
        .results(
            &state,
            conditions,
            &config.hydraulic,
            stamp.model_options(),
            stamp.solver_options().relative_tolerance,
        )
        .map_err(failure)?;
    if let Some(objects) =
        system.station_bypass_circulation(&state, &hydraulics, stamp.solver_options())
    {
        return Err(ill_posed(
            &stamp,
            "indeterminate station bypass circulation during step",
            objects,
        ));
    }
    topology
        .check_solution_parallel_sharing(
            network,
            conditions,
            &hydraulics.element_modes,
            &hydraulics.mass_flow_kg_s,
        )
        .map_err(|error| ill_posed(&stamp, &error, error.objects()))?;
    let (accepted, linepack, change) = system
        .transient_result(&state, &historical, &hydraulics)
        .map_err(failure)?;
    let fuel: f64 = hydraulics
        .compressor_stations
        .values()
        .map(|station| station.fuel_kg_s)
        .sum();
    let net: f64 = hydraulics.net_injection_kg_s.values().copied().sum::<f64>() - fuel;
    let net_boundary_mass_kg = seconds * net;
    if !net_boundary_mass_kg.is_finite() {
        return Err(failure("nonfinite net boundary mass".into()));
    }
    let values = TransientResult {
        state: accepted,
        hydraulics,
        linepack_kg: linepack,
        linepack_change_kg: change,
        net_boundary_mass_kg,
        linepack_balance_error_kg: change - net_boundary_mass_kg,
    };
    Solution::checked(values, stamp, report)
}
