//! A study owns both search passes and the independent direct-EOS replay.
use super::{
    capacity::{PhaseOnePoint, SearchFailure, Verdict},
    enumerate::{self, Alternative},
    nlp::{self, NlpOptions, PhaseOneReport, SearchResult},
    proof,
    verify::{self, Nomination},
};
use crate::{
    network::{Network, SimulationConditions, StationControl},
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
};
use serde::Serialize;
use std::collections::BTreeMap;
use thiserror::Error;

pub struct StudyOptions<'a> {
    pub hydraulic: &'a SteadyConfig<'a>,
    pub model: ModelOptions,
    pub solver: SolverOptions,
    pub optimizer: NlpOptions,
    pub alternatives: &'a BTreeMap<String, Vec<Alternative>>,
    pub configuration_budget: usize,
}

/// One discrete configuration examined by the search, with the reason it was set aside.
#[derive(Debug, Serialize)]
pub struct ConfigurationAttempt {
    /// Station commands of the configuration, e.g. `entry01-exit01=stopped`.
    pub label: String,
    /// Choice of every decision group (GasLib `.cdf` groups and station groups), by group id.
    pub choices: BTreeMap<String, String>,
    pub verified: bool,
    /// First diagnostic of a failed attempt (assembly error, local search or replay rejection).
    pub reason: Option<String>,
    /// Normalized violation sum of the best phase-1 point, when one exists.
    pub scaled_violation_sum: Option<f64>,
}

fn configuration_label(commands: &SimulationConditions) -> String {
    if commands.stations.is_empty() {
        return "base configuration".into();
    }
    commands
        .stations
        .iter()
        .map(|(id, command)| {
            let mode = match command {
                StationControl::Stopped => "stopped",
                StationControl::ForcedBypass => "forced_bypass",
                StationControl::InService(_) => "in_service",
            };
            format!("{id}={mode}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Serialize)]
pub struct SearchReport {
    pub nomination: Nomination,
    pub optimizer: NlpOptions,
    pub configuration_budget: usize,
    pub outcome: Verdict,
    pub examined: usize,
    pub conflicting_combinations: usize,
    pub configurations_remaining: bool,
    /// Every configuration visited, in order, including the one that produced the verified point.
    pub attempts: Vec<ConfigurationAttempt>,
    pub verified_choices: Option<BTreeMap<String, String>>,
    pub optimization_stamp: Option<ModelStamp>,
    pub phase_two_objective_si: Option<f64>,
    pub phase_two_solver_status: Option<i32>,
}

#[derive(Debug, Error)]
pub enum StudyError {
    #[error("invalid study options: {0}")]
    Options(String),
    #[error(transparent)]
    Enumeration(#[from] enumerate::EnumerationError),
    #[error(transparent)]
    Encoding(#[from] serde_json::Error),
}

fn fingerprint(value: &impl Serialize) -> Result<Fingerprint, serde_json::Error> {
    Ok(Fingerprint::from_bytes(&serde_json::to_vec(value)?))
}

fn phase_evidence(report: PhaseOneReport, stamp: ModelStamp, failure: &mut SearchFailure) {
    failure.diagnostics.extend(report.diagnostic);
    if let Some(status) = report.solver_status {
        failure.diagnostics.push(format!(
            "phase 1: Ipopt status {status}, {} start(s)",
            report.starts_completed
        ));
    }
    if let (Some(point), Some(scaled_violation_sum)) = (report.best_point, report.normalized_sum) {
        failure.best_phase_one = Some(Box::new(PhaseOnePoint {
            scaled_violation_sum,
            pressure_pa_abs: point.pressure_pa_abs,
            mass_flow_kg_s: point.mass_flow_kg_s,
            boundary_injection_kg_s: point.boundary_injection_kg_s,
            largest_normalized_violations: report
                .largest_violations
                .into_iter()
                .map(|v| (v.label, v.normalized))
                .collect(),
            controls: point.replay_commands,
            model_stamp: stamp,
        }));
    }
}

fn score(failure: &SearchFailure) -> f64 {
    failure
        .best_phase_one
        .as_ref()
        .map_or(f64::INFINITY, |p| p.scaled_violation_sum)
}

/// Optimize bounded controls under each discrete configuration. A candidate is replayed
/// with its own controls and the direct equation of state. Only the replay may issue Feasible.
pub fn search(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    options: &StudyOptions<'_>,
) -> Result<SearchReport, StudyError> {
    let hydraulic = options.hydraulic;
    let evaluation = hydraulic
        .table
        .map_or(EosEvaluation::Direct, |(t, _)| t.evaluation());
    hydraulic
        .validate(&options.model, evaluation)
        .map_err(|why| StudyError::Options(why.into()))?;
    options
        .solver
        .validate()
        .map_err(|why| StudyError::Options(why.to_string()))?;
    let tolerance = options.optimizer.tolerance;
    if options.configuration_budget == 0
        || options.optimizer.starts == 0
        || options.optimizer.max_iterations == 0
        || ![
            tolerance.mass_kg_s,
            tolerance.pressure_pa,
            tolerance.replay_relative,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.)
    {
        return Err(StudyError::Options(
            "positive budgets, iterations and finite tolerances required".into(),
        ));
    }
    if let Some((table, fractions)) = hydraulic.table {
        let mixture = table
            .composition_at(hydraulic.temperature, fractions)
            .map_err(|why| StudyError::Options(why.to_string()))?;
        if mixture
            .fractions()
            .iter()
            .zip(hydraulic.composition.fractions())
            .any(|(a, b)| (a - b).abs() > crate::gas::composition::MOLE_FRACTION_SUM_TOLERANCE)
        {
            return Err(StudyError::Options(
                "tabulated mixture differs from the direct replay composition".into(),
            ));
        }
    }
    if defaults.pressure_pa_abs.len() != 1
        || !defaults.pressure_pa_abs.contains_key(&nomination.anchor_id)
        || !nomination.boundaries.contains_key(&nomination.anchor_id)
        || defaults
            .mass_injection_kg_s
            .contains_key(&nomination.anchor_id)
        || defaults
            .mass_injection_kg_s
            .iter()
            .any(|(id, q)| !nomination.boundaries.contains_key(id) && q.kg_per_second() != 0.)
    {
        return Err(StudyError::Options("expected one nominated pressure anchor with its injection free and no undeclared supply or withdrawal".into()));
    }
    let network_hash = fingerprint(network)?;
    let stamped =
        |conditions: &SimulationConditions, evaluation| -> Result<ModelStamp, StudyError> {
            let boundary_hash = fingerprint(&(
                nomination,
                conditions,
                hydraulic.eos.specification(),
                hydraulic.composition,
                hydraulic.temperature,
                hydraulic.friction,
                hydraulic.constant_viscosity_pa_s,
                hydraulic.max_cell_length_m,
                if evaluation == EosEvaluation::Direct {
                    None
                } else {
                    hydraulic.table.map(|(t, f)| (t.specification(), f))
                },
            ))?;
            ModelStamp::new(
                options.model,
                options.solver,
                network_hash.clone(),
                boundary_hash,
                evaluation,
            )
            .map_err(|err| StudyError::Options(err.to_string()))
        };
    if let Some(certificate) = proof::prove(
        network,
        nomination,
        &Default::default(),
        tolerance.mass_kg_s,
    ) {
        return Ok(SearchReport {
            attempts: Vec::new(),
            nomination: nomination.clone(),
            optimizer: options.optimizer,
            configuration_budget: options.configuration_budget,
            outcome: Verdict::Infeasible(certificate),
            examined: 0,
            conflicting_combinations: 0,
            configurations_remaining: false,
            verified_choices: None,
            optimization_stamp: None,
            phase_two_objective_si: None,
            phase_two_solver_status: None,
        });
    }
    let direct = SteadyConfig {
        table: None,
        ..*hydraulic
    };
    let mut best: Option<SearchFailure> = None;
    let mut attempts = Vec::new();
    let result = enumerate::enumerate_choices(
        network,
        defaults,
        options.alternatives,
        options.configuration_budget,
        |choices, commands| {
            let evaluate = || -> Result<_, StudyError> {
                let stamp = stamped(commands, evaluation)?;
                let failure = match nlp::optimize(
                    network,
                    nomination,
                    commands,
                    hydraulic,
                    stamp.clone(),
                    &options.optimizer,
                ) {
                    Ok(SearchResult::Candidate(candidate)) => {
                        let replay_stamp = stamped(&candidate.conditions, EosEvaluation::Direct)?;
                        match verify::verify_with_fuel(
                            network,
                            nomination,
                            &candidate.conditions,
                            &candidate.state,
                            &direct,
                            replay_stamp,
                            tolerance,
                            options.optimizer.fuel,
                        ) {
                            Ok(verified) => {
                                return Ok(Ok((
                                    verified,
                                    candidate.optimization_stamp,
                                    candidate.phase_two_objective_si,
                                    candidate.phase_two_solver_status,
                                )));
                            }
                            Err(rejected) => {
                                let mut failure = SearchFailure::from_replay(rejected);
                                phase_evidence(
                                    candidate.phase_one,
                                    candidate.optimization_stamp,
                                    &mut failure,
                                );
                                failure
                            }
                        }
                    }
                    Ok(SearchResult::NotFound(report)) => {
                        let mut failure = SearchFailure::from_reason(
                            "local search did not produce a verified point",
                        );
                        phase_evidence(report, stamp, &mut failure);
                        failure
                    }
                    Err(error) => SearchFailure::from_reason(error.to_string()),
                };
                Ok(Err(failure))
            };
            let label = configuration_label(commands);
            match evaluate() {
                Ok(Ok(witness)) => {
                    attempts.push(ConfigurationAttempt {
                        label,
                        choices: choices.clone(),
                        verified: true,
                        reason: None,
                        scaled_violation_sum: None,
                    });
                    Some(Ok(witness))
                }
                Ok(Err(failure)) => {
                    attempts.push(ConfigurationAttempt {
                        label,
                        choices: choices.clone(),
                        verified: false,
                        reason: failure.diagnostics.first().cloned(),
                        scaled_violation_sum: failure
                            .best_phase_one
                            .as_ref()
                            .map(|p| p.scaled_violation_sum),
                    });
                    if best.as_ref().is_none_or(|old| score(&failure) < score(old)) {
                        best = Some(failure);
                    }
                    None
                }
                Err(err) => Some(Err(err)),
            }
        },
    )?;
    let (outcome, verified_choices, winning_stamp, objective, phase_two_status) =
        match result.witness {
            Some((choices, witness)) => {
                let (point, stamp, objective, phase_two_status) = witness?;
                (
                    Verdict::Feasible(Box::new(point)),
                    Some(choices),
                    Some(stamp),
                    objective,
                    Some(phase_two_status),
                )
            }
            None => (
                Verdict::NotFound(Box::new(best.unwrap_or_else(|| {
                    SearchFailure::from_reason("no compatible discrete configuration examined")
                }))),
                None,
                None,
                None,
                None,
            ),
        };
    Ok(SearchReport {
        nomination: nomination.clone(),
        optimizer: options.optimizer,
        configuration_budget: options.configuration_budget,
        outcome,
        examined: result.examined,
        conflicting_combinations: result.conflicting_combinations,
        configurations_remaining: result.remaining,
        attempts,
        verified_choices,
        optimization_stamp: winning_stamp,
        phase_two_objective_si: objective,
        phase_two_solver_status: phase_two_status,
    })
}
