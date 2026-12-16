//! Two-phase stationary search. Only the independent replay can certify a point.

use crate::{
    assembly::system::nlp,
    network::{Network, SimulationConditions},
    result::ModelStamp,
    steady::{SteadyConfig, WarmStart},
    units::{MassFlow, Pressure},
};
use serde::Serialize;
use thiserror::Error;

use super::{
    components::{self, Components},
    verify::{FuelAllowance, Nomination, Tolerance},
};

pub(crate) mod ipopt;
pub(crate) mod sparse;

/// Physical objective for the second phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Objective {
    #[default]
    ShaftPower,
    GasFuel,
}

/// Settings of the deterministic local search.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct NlpOptions {
    pub objective: Objective,
    /// Number of starts, including the default simulation first.
    pub starts: u32,
    /// Seed for bounded deterministic perturbations after the first start.
    pub seed: u64,
    pub max_iterations: u32,
    pub tolerance: Tolerance,
    /// Fuel semantics of the anchor, shared by the search and the replay.
    pub fuel: FuelAllowance,
}

impl Default for NlpOptions {
    fn default() -> Self {
        Self {
            objective: Objective::ShaftPower,
            starts: 3,
            seed: 0,
            max_iterations: 250,
            tolerance: Tolerance {
                mass_kg_s: 1e-6,
                pressure_pa: 1.0,
                replay_relative: 1e-6,
            },
            fuel: FuelAllowance::Fixed,
        }
    }
}

/// A nonnegative pressure, rate or machine-envelope violation in phase 1.
#[derive(Clone, Debug, Serialize)]
pub struct Violation {
    pub label: String,
    pub normalized: f64,
}

/// SI coordinates of one phase 1 iterate. The boundary rates include the prospective
/// replay anchor, whose rate becomes a calculated output during independent verification.
#[derive(Clone, Debug, Serialize)]
pub struct PhaseOnePoint {
    pub pressure_pa_abs: std::collections::BTreeMap<String, f64>,
    pub mass_flow_kg_s: std::collections::BTreeMap<String, f64>,
    pub boundary_injection_kg_s: std::collections::BTreeMap<String, f64>,
    pub replay_commands: SimulationConditions,
}

/// Search evidence from the best observed phase 1 point.
#[derive(Clone, Debug, Serialize)]
pub struct PhaseOneReport {
    pub starts_completed: u32,
    pub solver_status: Option<i32>,
    pub normalized_sum: Option<f64>,
    pub maximum_constraint_residual: Option<f64>,
    pub largest_violations: Vec<Violation>,
    /// Every violated soft row of the best point, largest first (diagnostics only).
    #[serde(skip)]
    pub all_violations: Vec<Violation>,
    /// Mass-flow scale that normalizes the violations, in kg/s (diagnostics only).
    #[serde(skip)]
    pub flow_reference_kg_s: f64,
    pub best_point: Option<Box<PhaseOnePoint>>,
    pub diagnostic: Option<String>,
}

/// A proposed point and replay commands, still subject to the independent verifier.
#[derive(Debug)]
pub struct Candidate {
    pub conditions: SimulationConditions,
    pub state: WarmStart,
    pub phase_one: PhaseOneReport,
    pub phase_two_objective_si: Option<f64>,
    pub phase_two_solver_status: i32,
    pub phase_two_diagnostic: Option<String>,
    /// Model and domain of the EOS representation that produced the candidate.
    pub optimization_stamp: ModelStamp,
    pub interpolant: Option<crate::gas::table::TableSpec>,
    pub interpolant_source_fractions: Option<Vec<f64>>,
}

/// The search deliberately makes no claim of global infeasibility.
#[derive(Debug)]
pub enum SearchResult {
    Candidate(Box<Candidate>),
    NotFound(PhaseOneReport),
}

#[derive(Debug, Error)]
pub enum NlpError {
    #[error("invalid NoVa NLP input: {0}")]
    Input(String),
    #[error("unavailable exact NLP law: {0}")]
    Unsupported(String),
    #[error("NoVa NLP assembly: {0}")]
    Assembly(String),
    #[error("{0}")]
    ComponentBalance(String),
    #[error("Ipopt interface: {0}")]
    Ipopt(String),
}

/// Search at fixed topology and discrete device modes. The stamp describes the same
/// gas closure and default boundaries used to generate the initial hydraulic state.
pub fn optimize(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    options: &NlpOptions,
) -> Result<SearchResult, NlpError> {
    if options.starts == 0
        || options.max_iterations == 0
        || ![
            options.tolerance.mass_kg_s,
            options.tolerance.pressure_pa,
            options.tolerance.replay_relative,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0)
    {
        return Err(NlpError::Input(
            "starts, iteration limit, and tolerances must be positive".into(),
        ));
    }
    let components = plan(network, nomination, defaults, options)?;
    optimize_planned(network, nomination, defaults, config, stamp, options, &components)
}

pub(super) fn plan(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    options: &NlpOptions,
) -> Result<Components, NlpError> {
    if let Some((id,_)) = defaults.stations.iter().find(|(_,command)|
        matches!(command, crate::network::StationControl::Simplified(_))) {
        return Err(NlpError::Unsupported(format!(
            "station {id}: simplified station commands are for fixed-control simulation only"
        )));
    }
    nlp::validate_nomination(network, nomination, defaults)?;
    components::analyze(network, nomination, defaults, options.tolerance.mass_kg_s)
        .map_err(|why| NlpError::Assembly(why.to_string()))
}

pub(super) fn optimize_planned(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    options: &NlpOptions,
    components: &Components,
) -> Result<SearchResult, NlpError> {
    if let Some(reason) = &components.balance_failure {
        return Err(NlpError::ComponentBalance(reason.clone()));
    }
    let (active, nominated, controls) = components.restrict(network, nomination, defaults);
    let mut preferred_pressure_nodes = Vec::new();
    if config.table.is_none() {
        let nodes = network.node_index();
        for zone in &components.live {
            if !zone.contains(&nomination.anchor_id)
                && !zone.iter().any(|id| {
                    network.nodes[nodes[id.as_str()]].pressure_bounds_pa_abs.max.is_some()
                        || nomination.boundaries.get(id).is_some_and(|b| b.pressure_pa_abs.max.is_some())
                })
            {
                preferred_pressure_nodes.push(zone[0].as_str());
            }
        }
    }
    let mut result = nlp::optimize(
        &active,
        &nominated,
        &controls,
        config,
        stamp,
        options,
        &preferred_pressure_nodes,
    )?;
    let phase_one = match &mut result {
        SearchResult::Candidate(candidate) => {
            replay_controls(
                &mut candidate.conditions,
                &candidate.state.pressure_pa_abs,
                nomination,
                defaults,
                components,
            )?;
            &mut candidate.phase_one
        }
        SearchResult::NotFound(report) => report,
    };
    if let Some(point) = &mut phase_one.best_point {
        replay_controls(
            &mut point.replay_commands,
            &point.pressure_pa_abs,
            nomination,
            defaults,
            components,
        )?;
    }
    Ok(result)
}

fn replay_controls(
    controls: &mut SimulationConditions,
    pressure_pa_abs: &std::collections::BTreeMap<String, f64>,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    components: &Components,
) -> Result<(), NlpError> {
    for zone in &components.live {
        if zone.contains(&nomination.anchor_id) {
            continue;
        }
        let reference = zone.iter().max_by(|a, b| {
            let injection = |id: &str| {
                controls.mass_injection_kg_s.get(id).copied()
                    .map_or(0.0, MassFlow::kg_per_second).max(0.0)
            };
            injection(a).total_cmp(&injection(b)).then_with(|| b.cmp(a))
        }).expect("components always contain a node");
        let pressure = pressure_pa_abs.get(reference)
            .and_then(|&p| Pressure::from_pascals(p).ok())
            .ok_or_else(|| NlpError::Assembly(format!("missing replay pressure at {reference}")))?;
        controls.pressure_pa_abs.insert(reference.clone(), pressure);
        controls.mass_injection_kg_s.remove(reference);
    }
    // Keep the commands of omitted branches so the verifier can reconstruct the whole
    // effective topology before excluding the same components.
    if !components.out_of_service.is_empty() {
        controls.bypass_directions.clone_from(&defaults.bypass_directions);
        controls.closed_elements.clone_from(&defaults.closed_elements);
        for (id, command) in &defaults.stations {
            controls.stations.entry(id.clone()).or_insert_with(|| command.clone());
        }
        for (id, command) in &defaults.regulation {
            controls.regulation.entry(id.clone()).or_insert(*command);
        }
    }
    Ok(())
}
