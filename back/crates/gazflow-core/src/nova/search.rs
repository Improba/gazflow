//! A study owns both search passes and the independent direct-EOS replay.
use super::{
    capacity::{PhaseOnePoint, SearchFailure, Verdict},
    components::Components,
    enumerate::{self, Alternative},
    nlp::{self, NlpOptions, PhaseOneReport, SearchResult},
    proof, relaxation, screen,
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
    /// Node IDs of each component excluded from this configuration.
    pub out_of_service: Vec<Vec<String>>,
    /// Pressure score used to rank the configuration, when the relaxation supplied one.
    pub relaxation_score: Option<f64>,
}

struct ScheduledConfiguration {
    choices: BTreeMap<String, String>,
    commands: SimulationConditions,
    components: Components,
    relaxation_score: Option<f64>,
    stations_in_service: usize,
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
                StationControl::Simplified(_) => "simplified",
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
    pub discovery_budget: usize,
    pub discovery_truncated: bool,
    pub nonlinear_attempts: usize,
    pub untested_ranked_configurations: usize,
    pub conflicting_combinations: usize,
    pub configurations_remaining: bool,
    /// Screening rejections followed by the nonlinear trials actually attempted.
    pub attempts: Vec<ConfigurationAttempt>,
    pub verified_choices: Option<BTreeMap<String, String>>,
    pub optimization_stamp: Option<ModelStamp>,
    pub phase_two_objective_si: Option<f64>,
    pub phase_two_solver_status: Option<i32>,
    /// Absolute pressure references of the verified point, in Pa, by node ID.
    pub replay_references: BTreeMap<String, f64>,
    /// Node IDs of each out-of-service component of the verified configuration.
    pub out_of_service: Vec<Vec<String>>,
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
    search_impl(network, nomination, defaults, options, false)
}

/// Screen the discrete alternatives with every continuous command fixed. Try the fewest
/// stations in service first, then use the pressure ranking to break ties.
/// The candidate and replay both use the direct EOS. No continuous optimum is claimed.
pub fn search_fixed_controls(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    options: &StudyOptions<'_>,
) -> Result<SearchReport, StudyError> {
    search_impl(network, nomination, defaults, options, true)
}

// Across a shut regulator, a zero-transfer branch can retain an arbitrary
// pressure. Seed its pressure level from the downstream setpoint instead of
// the inlet reference. This neither adds an anchor nor constrains the solve.
fn idle_seed(network: &Network, controls: &SimulationConditions) -> Option<crate::steady::WarmStart> {
    use crate::network::RegulationControl;
    let mut breaks = controls.closed_elements.clone();
    breaks.extend(controls.stations.keys().cloned());
    breaks.extend(controls.regulation.keys().cloned());
    let mut outlets = BTreeMap::<_, Vec<_>>::new();
    for element in &network.elements {
        let link = element.link();
        if let Some(RegulationControl::InService(service)) = controls.regulation.get(&link.id)
            && let Some(p) = service.pressure_setpoint_pa_abs
        {
            outlets.entry(link.to.as_str()).or_default().push(p.pascals());
        }
    }
    let mut seed = crate::steady::WarmStart::default();
    for zone in network.components(&network.node_index(), &breaks) {
        let id = |i: &usize| network.nodes[*i].id.as_str();
        if zone.iter().map(id).any(|node| {
            controls.pressure_pa_abs.contains_key(node)
                || controls.mass_injection_kg_s.get(node).is_some_and(|q| q.kg_per_second() != 0.0)
        }) {
            continue;
        }
        let mut levels = zone.iter().map(id).filter_map(|node| outlets.get(node)).flatten();
        if let Some(&level) = levels.next() && levels.next().is_none() {
            for node in zone.iter().map(id) {
                seed.pressure_pa_abs.insert(node.to_owned(), level);
            }
        }
    }
    (!seed.pressure_pa_abs.is_empty()).then_some(seed)
}

fn search_impl(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    options: &StudyOptions<'_>,
    fixed_controls: bool,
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
    if !defaults.normal_volume_flow.is_empty() {
        return Err(StudyError::Options(
            "normal-volume boundaries are supported only in stationary quality simulations".into(),
        ));
    }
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
    // Screening and ranking can look beyond the nonlinear budget. The separate cap
    // keeps the product of independent equipment groups finite and reports truncation.
    let discovery_budget = options
        .configuration_budget
        .saturating_mul(16)
        .min(options.configuration_budget.max(4096));
    if let Some(certificate) = proof::prove_with_fuel(
        network,
        nomination,
        &Default::default(),
        tolerance.mass_kg_s,
        options.optimizer.fuel,
    ) {
        return Ok(SearchReport {
            attempts: Vec::new(),
            nomination: nomination.clone(),
            optimizer: options.optimizer,
            configuration_budget: options.configuration_budget,
            outcome: Verdict::Infeasible(certificate),
            examined: 0,
            discovery_budget,
            discovery_truncated: false,
            nonlinear_attempts: 0,
            untested_ranked_configurations: 0,
            conflicting_combinations: 0,
            configurations_remaining: false,
            verified_choices: None,
            optimization_stamp: None,
            phase_two_objective_si: None,
            phase_two_solver_status: None,
            replay_references: BTreeMap::new(),
            out_of_service: Vec::new(),
        });
    }
    let direct = SteadyConfig {
        table: None,
        ..*hydraulic
    };
    let mut attempts = Vec::new();
    let mut pending = Vec::new();
    let discovery = enumerate::enumerate_choices::<()>(
        network,
        defaults,
        options.alternatives,
        discovery_budget,
        |choices, commands| {
            let mut reject = |reason, out_of_service| {
                attempts.push(ConfigurationAttempt {
                    label: configuration_label(commands),
                    choices: choices.clone(),
                    verified: false,
                    reason: Some(reason),
                    scaled_violation_sum: None,
                    out_of_service,
                    relaxation_score: None,
                });
            };
            let components = match nlp::plan(network, nomination, commands, &options.optimizer) {
                Ok(components) => components,
                Err(error) => {
                    reject(error.to_string(), Vec::new());
                    return None;
                }
            };
            if let Some(reason) = components.balance_failure.clone() {
                reject(reason, components.out_of_service);
                return None;
            }
            let (active, nominated, controls) = components.restrict(network, nomination, commands);
            let relaxation_score = match screen::check(
                &active,
                &nominated,
                &controls,
                options.optimizer.fuel,
                tolerance.mass_kg_s,
            ) {
                Some(screen::Screen::Rejected(rejection)) => {
                    reject(rejection.reason, components.out_of_service);
                    return None;
                }
                Some(screen::Screen::Flow(flow)) => relaxation::score(
                    &active,
                    &nominated,
                    &controls,
                    &flow,
                    hydraulic,
                    options.model.friction,
                    tolerance.mass_kg_s,
                ),
                None => None,
            };
            pending.push(ScheduledConfiguration {
                choices: choices.clone(),
                commands: commands.clone(),
                components,
                relaxation_score,
                stations_in_service: commands
                    .stations
                    .values()
                    .filter(|command| matches!(command, StationControl::InService(_)))
                    .count(),
            });
            None
        },
    )?;
    pending.sort_by(|a, b| {
        a.relaxation_score
            .unwrap_or(f64::INFINITY)
            .total_cmp(&b.relaxation_score.unwrap_or(f64::INFINITY))
            // If pressure bounds are equally well served, prefer fewer stations that
            // must operate inside a machine envelope and consume power.
            .then_with(|| a.stations_in_service.cmp(&b.stations_in_service))
    });
    if fixed_controls {
        // Stable ordering: prefer an unpowered solution if the pressure heuristic is
        // inconclusive or favors a powered topology. Neither score certifies feasibility.
        pending.sort_by_key(|candidate| candidate.stations_in_service);
    }
    let discovered_candidates = pending.len();
    let mut nonlinear_attempts = 0;
    let mut witness = None;
    let mut best: Option<SearchFailure> = None;
    for ScheduledConfiguration {
        choices,
        commands,
        components,
        relaxation_score,
        stations_in_service: _,
    } in pending.into_iter().take(options.configuration_budget)
    {
        nonlinear_attempts += 1;
        let evaluate = || -> Result<_, StudyError> {
            if fixed_controls {
                // A zero-transfer island does not need a reference. Use the same restriction
                // for the first solve as the independent verifier will derive from the full case.
                let (active, _, controls) = components.restrict(network, nomination, &commands);
                let stamp = stamped(&commands, EosEvaluation::Direct)?;
                let seed = idle_seed(&active, &controls);
                let result = crate::steady::solve(&active, &controls, &direct, seed.as_ref(), stamp.clone())
                    .map_err(|why| verify::Reject::Simulation(Box::new(why)))
                    .and_then(|solution| verify::verify_with_fuel(
                        network,
                        nomination,
                        &commands,
                        &crate::steady::WarmStart::from(solution.values()),
                        &direct,
                        stamp,
                        tolerance,
                        options.optimizer.fuel,
                    ));
                return Ok(result.map(|point| (point, None, None, None))
                    .map_err(SearchFailure::from_replay));
            }
            let stamp = stamped(&commands, evaluation)?;
            let failure = match nlp::optimize_planned(
                network,
                nomination,
                &commands,
                hydraulic,
                stamp.clone(),
                &options.optimizer,
                &components,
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
                                Some(candidate.optimization_stamp),
                                candidate.phase_two_objective_si,
                                Some(candidate.phase_two_solver_status),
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
                    let mut failure =
                        SearchFailure::from_reason("local search did not produce a verified point");
                    phase_evidence(report, stamp, &mut failure);
                    failure
                }
                Err(error) => SearchFailure::from_reason(error.to_string()),
            };
            Ok(Err(failure))
        };
        let label = configuration_label(&commands);
        match evaluate()? {
            Ok(point) => {
                attempts.push(ConfigurationAttempt {
                    label,
                    choices: choices.clone(),
                    verified: true,
                    reason: None,
                    scaled_violation_sum: None,
                    out_of_service: components.out_of_service,
                    relaxation_score,
                });
                witness = Some((choices, point));
                break;
            }
            Err(failure) => {
                attempts.push(ConfigurationAttempt {
                    label,
                    choices,
                    verified: false,
                    reason: failure.diagnostics.first().cloned(),
                    scaled_violation_sum: failure
                        .best_phase_one
                        .as_ref()
                        .map(|p| p.scaled_violation_sum),
                    out_of_service: components.out_of_service,
                    relaxation_score,
                });
                if best.as_ref().is_none_or(|old| score(&failure) < score(old)) {
                    best = Some(failure);
                }
            }
        }
    }
    let (outcome, verified_choices, winning_stamp, objective, phase_two_status) = match witness {
        Some((choices, (point, stamp, objective, phase_two_status))) => (
            Verdict::Feasible(Box::new(point)),
            Some(choices),
            stamp,
            objective,
            phase_two_status,
        ),
        None => (
            Verdict::NotFound(Box::new(best.unwrap_or_else(|| {
                SearchFailure::from_reason(
                    attempts
                        .first()
                        .and_then(|a| a.reason.as_deref())
                        .unwrap_or("no compatible discrete configuration examined"),
                )
            }))),
            None,
            None,
            None,
            None,
        ),
    };
    let (replay_references, out_of_service) = match &outcome {
        Verdict::Feasible(point) => (
            point.replay_references().clone(),
            point.out_of_service().to_vec(),
        ),
        _ => (BTreeMap::new(), Vec::new()),
    };
    Ok(SearchReport {
        nomination: nomination.clone(),
        optimizer: options.optimizer,
        configuration_budget: options.configuration_budget,
        outcome,
        examined: discovery.examined,
        discovery_budget,
        discovery_truncated: discovery.remaining,
        nonlinear_attempts,
        untested_ranked_configurations: discovered_candidates - nonlinear_attempts,
        conflicting_combinations: discovery.conflicting_combinations,
        configurations_remaining: discovery.remaining || discovered_candidates > nonlinear_attempts,
        attempts,
        verified_choices,
        optimization_stamp: winning_stamp,
        phase_two_objective_si: objective,
        phase_two_solver_status: phase_two_status,
        replay_references,
        out_of_service,
    })
}

/// One arc of a rejected balance cut, with what the nonlinear phase 1 says about it.
#[derive(Debug, Serialize)]
pub struct CutLine {
    /// `link`, `boundary` or `fuel`.
    pub kind: &'static str,
    pub id: String,
    pub from: String,
    pub to: String,
    /// `required` (lower bound of an arc entering the zone) or `capacity` (upper bound leaving it).
    pub side: &'static str,
    /// Bound used by the balance filter on this arc, in kg/s, tolerance included.
    pub filter_bound_kg_s: f64,
    /// Phase 1 value along `from` to `to`, in kg/s, when the point carries it.
    pub phase_one_kg_s: Option<f64>,
    /// Violated phase 1 rows of this link or node, in kg/s (label, violation).
    pub nlp_violations_kg_s: Vec<(String, f64)>,
}

/// Diagnostic of the balance filter against the nonlinear phase 1, for one configuration.
#[derive(Debug, Serialize)]
pub struct ScreenExplanation {
    /// The filter's message, or `None` if the filter does not reject the configuration.
    pub rejection: Option<String>,
    pub lines: Vec<CutLine>,
    pub phase_one_normalized_sum: Option<f64>,
    pub flow_reference_kg_s: f64,
    /// Sum over the links and nodes of the cut of their largest phase 1 violation, in kg/s.
    pub cut_violation_kg_s: f64,
    pub phase_one_diagnostic: Option<String>,
}

/// Run the balance filter on the configuration `choices` (group to alternative), and, when it
/// rejects it by a cut, still run phase 1 to compare each arc of the cut with the rows the
/// nonlinear problem knows. By flow/cut duality a correct cut must leave the phase 1 point
/// violating flow bounds of the cut by at least its deficit.
pub fn explain_screen(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    options: &StudyOptions<'_>,
    choices: &BTreeMap<String, String>,
) -> Result<ScreenExplanation, StudyError> {
    let tolerance = options.optimizer.tolerance;
    let found = enumerate::enumerate_choices(
        network,
        defaults,
        options.alternatives,
        options
            .configuration_budget
            .saturating_mul(16)
            .min(options.configuration_budget.max(4096)),
        |candidate, commands| (candidate == choices).then(|| commands.clone()),
    )?;
    let (_, commands) = found
        .witness
        .ok_or_else(|| StudyError::Options("no configuration matches the requested choices".into()))?;
    let components = nlp::plan(network, nomination, &commands, &options.optimizer)
        .map_err(|why| StudyError::Options(why.to_string()))?;
    let (active, nominated, controls) = components.restrict(network, nomination, &commands);
    let rejection = match screen::check(
        &active,
        &nominated,
        &controls,
        options.optimizer.fuel,
        tolerance.mass_kg_s,
    ) {
        Some(screen::Screen::Rejected(rejection)) => rejection,
        _ => {
            return Ok(ScreenExplanation {
                rejection: None,
                lines: Vec::new(),
                phase_one_normalized_sum: None,
                flow_reference_kg_s: 0.0,
                cut_violation_kg_s: 0.0,
                phase_one_diagnostic: None,
            });
        }
    };
    let stamp = ModelStamp::new(
        options.model,
        options.solver,
        fingerprint(network)?,
        fingerprint(&(nomination, &commands))?,
        hydraulic_evaluation(options),
    )
    .map_err(|err| StudyError::Options(err.to_string()))?;
    let phase_one = match nlp::optimize_planned(
        network,
        nomination,
        &commands,
        options.hydraulic,
        stamp,
        &options.optimizer,
        &components,
    ) {
        Ok(SearchResult::Candidate(candidate)) => candidate.phase_one,
        Ok(SearchResult::NotFound(report)) => report,
        Err(error) => return Err(StudyError::Options(error.to_string())),
    };
    let scale = phase_one.flow_reference_kg_s;
    let name = |node: usize| {
        active
            .nodes
            .get(node)
            .map_or_else(|| "outside".to_owned(), |n| n.id.clone())
    };
    let nodes = active.node_index();
    // One violation per link or node: both rows of an owner (node flow and nominated flow, say)
    // bound the same flow, so the larger one counts.
    let mut worst: BTreeMap<(&'static str, String), f64> = BTreeMap::new();
    let mut lines = Vec::new();
    for arc in rejection.arcs.iter().filter(|arc| {
        !(arc.side == screen::Side::Required && arc.bound <= 0.0)
    }) {
        let (kind, id) = match &arc.owner {
            screen::Owner::Link(id) => ("link", id.as_str()),
            screen::Owner::Boundary(id) => ("boundary", id.as_str()),
            screen::Owner::Fuel => ("fuel", ""),
        };
        let prefix = format!("{id}: ");
        let violations: Vec<_> = phase_one
            .all_violations
            .iter()
            .filter(|v| !id.is_empty() && v.label.starts_with(&prefix))
            .map(|v| (v.label.clone(), v.normalized * scale))
            .collect();
        if let Some(largest) = violations.iter().map(|v| v.1).reduce(f64::max) {
            let entry = worst.entry((kind, id.to_owned())).or_insert(0.0);
            *entry = entry.max(largest);
        }
        let point = phase_one.best_point.as_deref();
        let phase_one_kg_s = match (&arc.owner, point) {
            (screen::Owner::Link(id), Some(p)) => {
                let element = active.elements.iter().find(|e| e.link().id == *id);
                let q = p.mass_flow_kg_s.get(id.as_str()).copied();
                element.zip(q).map(|(element, q)| {
                    let forward = nodes.get(element.link().from.as_str()) == Some(&arc.from);
                    if forward { q } else { -q }
                })
            }
            (screen::Owner::Boundary(id), Some(p)) => p
                .boundary_injection_kg_s
                .get(id.as_str())
                .map(|&q| if arc.from == active.nodes.len() { q } else { -q }),
            _ => None,
        };
        lines.push(CutLine {
            kind,
            id: id.to_owned(),
            from: name(arc.from),
            to: name(arc.to),
            side: match arc.side {
                screen::Side::Required => "required",
                screen::Side::Capacity => "capacity",
            },
            filter_bound_kg_s: arc.bound,
            phase_one_kg_s,
            nlp_violations_kg_s: violations,
        });
    }
    let cut_violation_kg_s = worst.values().sum();
    Ok(ScreenExplanation {
        rejection: Some(rejection.reason),
        lines,
        phase_one_normalized_sum: phase_one.normalized_sum,
        flow_reference_kg_s: scale,
        cut_violation_kg_s,
        phase_one_diagnostic: phase_one.diagnostic,
    })
}

fn hydraulic_evaluation(options: &StudyOptions<'_>) -> EosEvaluation {
    options
        .hydraulic
        .table
        .map_or(EosEvaluation::Direct, |(t, _)| t.evaluation())
}
