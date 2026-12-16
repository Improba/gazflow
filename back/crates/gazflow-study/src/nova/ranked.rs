//! Optional ranking of discrete commands. Only the independent hydraulic replay may accept a point.
use super::NominatedStudy;
use crate::{Result, Study, StudyError as Problem, fingerprint};
use gazflow_core::{
    elements::station::law::StationMode,
    network::SimulationConditions,
    nova::{
        capacity::{SearchFailure, Verdict},
        enumerate::{self, Alternative},
        verify::{self, FuelAllowance, Tolerance, VerifiedPoint},
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, WarmStart},
};
use serde::{Deserialize, Deserializer, Serialize, de::{Error, MapAccess, Visitor}};
use std::collections::{BTreeMap, BTreeSet};

/// Version of the ranking request and candidate reply.
pub const RANKING_SCHEMA: &str = "gazflow-discrete-ranking/v1";
/// Decision group to declared alternative identifier.
pub type Choices = BTreeMap<String, String>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiscreteAlternative {
    pub decision: Alternative,
    #[serde(default)]
    pub unavailable: bool,
    #[serde(default)]
    pub fixed_cost_per_hour: f64,
    /// Approximate ranking weight, never used to score a verified point.
    pub ranking_weight: f64,
    /// Optional first-stage throughput approximation, with no hydraulic claim.
    pub ranking_maximum_flow_kg_s: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StationaryObjective {
    /// Actual electric input plus the lower heating power of the consumed fuel, in W.
    InputPower,
    /// Fixed charges and metered electrical and lower heating inputs, in currency per hour.
    Cost { electricity_per_kwh: f64, fuel_per_kwh: f64 },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChoicePlan {
    pub groups: BTreeMap<String, Vec<DiscreteAlternative>>,
    pub objective: StationaryObjective,
    pub tolerance: Tolerance,
    #[serde(default)]
    pub fuel: FuelAllowance,
    /// Optional ranking-only throughput requirement for a group.
    #[serde(default)]
    pub ranking_flow_kg_s: BTreeMap<String, f64>,
    pub max_proposals: usize,
    pub max_replays: usize,
    /// Maximum combinations visited during the deterministic reference or fallback.
    pub max_discovery: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RankingAlternative {
    pub id: String,
    pub weight: f64,
    pub maximum_flow_kg_s: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChoiceId {
    pub group: String,
    pub alternative: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RankingProblem {
    pub schema_version: &'static str,
    pub problem_sha256: Fingerprint,
    pub groups: BTreeMap<String, Vec<RankingAlternative>>,
    pub incompatible: Vec<[ChoiceId; 2]>,
    pub required_flow_kg_s: BTreeMap<String, f64>,
}

#[derive(Serialize)]
pub struct RankingRequest<'a> {
    pub problem: &'a RankingProblem,
    pub excluded: &'a BTreeSet<Choices>,
}

/// A ranking reply contains only identifiers. Pressures, flows and prices come from the study.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RankedCandidate {
    pub schema_version: String,
    pub problem_sha256: String,
    #[serde(deserialize_with = "unique_choices")]
    pub choices: Choices,
}

fn unique_choices<'de, D: Deserializer<'de>>(input: D) -> std::result::Result<Choices, D::Error> {
    struct ChoiceVisitor;
    impl<'de> Visitor<'de> for ChoiceVisitor {
        type Value = Choices;

        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("one alternative identifier per distinct decision group")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> std::result::Result<Choices, A::Error> {
            let mut choices = BTreeMap::new();
            while let Some((group, alternative)) = entries.next_entry::<String, String>()? {
                if choices.insert(group.clone(), alternative).is_some() {
                    return Err(A::Error::custom(format!("duplicate choice group {group}")));
                }
            }
            Ok(choices)
        }
    }

    input.deserialize_map(ChoiceVisitor)
}

/// Trusted application hook. An unavailable or invalid reply falls back to native enumeration.
pub trait Ranker {
    fn propose(&mut self, request: &RankingRequest<'_>) -> std::result::Result<Option<RankedCandidate>, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptOrigin {
    Ranking,
    Enumeration,
}

#[derive(Debug, Serialize)]
pub struct ChoiceAttempt {
    pub choices: Choices,
    pub origin: AttemptOrigin,
    pub status: &'static str,
    pub objective_value: Option<f64>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BestChoice {
    pub choices: Choices,
    pub objective_value: f64,
    pub point: Box<VerifiedPoint>,
}

#[derive(Debug, Serialize)]
pub struct ChoiceReport {
    pub problem_sha256: Fingerprint,
    pub objective: StationaryObjective,
    pub attempts: Vec<ChoiceAttempt>,
    pub proposals: usize,
    pub ranking_diagnostic: Option<String>,
    pub enumeration_examined: usize,
    pub enumeration_conflicts: usize,
    pub domain_empty: bool,
    pub configurations_remaining: bool,
    /// Lowest scored verified point among the replays performed.
    pub best: Option<BestChoice>,
}

struct Formulation<'a> {
    problem: RankingProblem,
    groups: BTreeMap<String, Vec<Alternative>>,
    fixed_charge: BTreeMap<(&'a str, &'a str), f64>,
    domain_empty: bool,
}

impl<'a> Formulation<'a> {
    fn new(nominated: &NominatedStudy, plan: &'a ChoicePlan, identity: Fingerprint) -> Result<Self> {
        let invalid = |reason| Problem::input("choice_plan", reason);
        if plan.max_replays == 0 || plan.max_discovery == 0 {
            return Err(invalid("les budgets de rejeu et de parcours doivent être positifs"));
        }
        let tolerance = plan.tolerance;
        if ![tolerance.mass_kg_s, tolerance.pressure_pa, tolerance.replay_relative]
            .iter().all(|value| value.is_finite() && *value > 0.0)
        {
            return Err(invalid("les tolérances de vérification doivent être finies et positives"));
        }
        if let StationaryObjective::Cost { electricity_per_kwh, fuel_per_kwh } = plan.objective
            && (!electricity_per_kwh.is_finite() || !fuel_per_kwh.is_finite())
        {
            return Err(invalid("les tarifs doivent être finis"));
        }
        if plan.ranking_flow_kg_s.iter().any(|(group, flow)| {
            !plan.groups.contains_key(group) || !flow.is_finite() || *flow < 0.0
        }) {
            return Err(invalid("besoin de débit de classement invalide"));
        }
        let mut groups = BTreeMap::new();
        let mut ranking_groups = BTreeMap::new();
        let mut fixed_charge = BTreeMap::new();
        let mut domain_empty = false;
        for (group, alternatives) in &plan.groups {
            let mut ids = BTreeSet::new();
            if alternatives.is_empty() || group.is_empty() || alternatives.iter().any(|choice| {
                choice.decision.id.is_empty()
                    || !ids.insert(&choice.decision.id)
                    || !choice.fixed_cost_per_hour.is_finite()
                    || !choice.ranking_weight.is_finite()
                    || choice.ranking_maximum_flow_kg_s.is_some_and(|q| !q.is_finite() || q < 0.0)
                    || (plan.ranking_flow_kg_s.contains_key(group)
                        && !choice.unavailable
                        && choice.ranking_maximum_flow_kg_s.is_none())
            }) {
                return Err(invalid("domaine, identifiant, coût ou limite de classement invalide"));
            }
            let mut physical = Vec::new();
            let mut ranking = Vec::new();
            for choice in alternatives.iter().filter(|choice| !choice.unavailable) {
                let id = &choice.decision.id;
                fixed_charge.insert((group.as_str(), id.as_str()), choice.fixed_cost_per_hour);
                physical.push(choice.decision.clone());
                ranking.push(RankingAlternative {
                    id: id.clone(),
                    weight: choice.ranking_weight,
                    maximum_flow_kg_s: choice.ranking_maximum_flow_kg_s,
                });
            }
            domain_empty |= physical.is_empty();
            groups.insert(group.clone(), physical);
            ranking_groups.insert(group.clone(), ranking);
        }
        if !domain_empty {
            // Validate equipment classes even when the optional ranker never selects them.
            enumerate::enumerate_choices::<()>(
                &nominated.network, &nominated.initial, &groups, 1, |_, _| None,
            ).map_err(|error| Problem::input("choice_plan", error.to_string()))?;
        }
        let incompatible = conflicts(&groups);
        Ok(Self {
            problem: RankingProblem {
                schema_version: RANKING_SCHEMA,
                problem_sha256: identity,
                groups: ranking_groups,
                incompatible,
                required_flow_kg_s: plan.ranking_flow_kg_s.clone(),
            },
            groups,
            fixed_charge,
            domain_empty,
        })
    }

    fn resolve(&self, nominated: &NominatedStudy, candidate: &RankedCandidate) -> Result<SimulationConditions> {
        let bad = |reason| Problem::input("ranked_candidate", reason);
        if candidate.schema_version != RANKING_SCHEMA
            || candidate.problem_sha256 != self.problem.problem_sha256.as_str()
        {
            return Err(bad("format ou empreinte de classement incompatible"));
        }
        if candidate.choices.keys().ne(self.groups.keys()) {
            return Err(bad("les groupes du candidat diffèrent des groupes de l’étude"));
        }
        let selected = candidate.choices.iter().map(|(group, id)| {
            self.groups[group].iter().find(|alternative| &alternative.id == id)
                .map(|alternative| (group.clone(), vec![alternative.clone()]))
                .ok_or_else(|| Problem::input("ranked_candidate", "choix inconnu ou indisponible")
                    .with_object(format!("{group}/{id}")))
        }).collect::<Result<_>>()?;
        let resolved = enumerate::enumerate_choices(
            &nominated.network, &nominated.initial, &selected, 1,
            |_, commands| Some(commands.clone()),
        ).map_err(|error| Problem::input("ranked_candidate", error.to_string()))?;
        resolved.witness.map(|(_, commands)| commands)
            .ok_or_else(|| bad("commandes contradictoires pour un même organe"))
    }
}

fn conflicts(groups: &BTreeMap<String, Vec<Alternative>>) -> Vec<[ChoiceId; 2]> {
    let domains: Vec<_> = groups.iter().collect();
    let mut conflicts = Vec::new();
    for (i, (name, left)) in domains.iter().enumerate() {
        for (other, right) in &domains[i + 1..] {
            for a in *left {
                for b in *right {
                    if a.switches.iter().any(|(id, switch)| b.switches.get(id).is_some_and(|b| b != switch)) {
                        conflicts.push([
                            ChoiceId { group: (*name).clone(), alternative: a.id.clone() },
                            ChoiceId { group: (*other).clone(), alternative: b.id.clone() },
                        ]);
                    }
                }
            }
        }
    }
    conflicts
}

fn score(
    point: &VerifiedPoint,
    objective: StationaryObjective,
    fixed: f64,
) -> Option<f64> {
    let mut electric = 0.0;
    let mut gas = 0.0;
    for station in point.replay().values().compressor_stations.values() {
        if station.simplified_point.is_some()
            || (station.drives.is_empty() && matches!(station.mode, StationMode::Compression | StationMode::Recycling))
        {
            return None;
        }
        for drive in &station.drives {
            electric += drive.electrical_input_w;
            if drive.fuel_kg_s > 0.0 {
                gas += drive.fuel_kg_s * drive.net_calorific_value_j_kg?;
            }
        }
    }
    let value = match objective {
        StationaryObjective::InputPower => electric + gas,
        StationaryObjective::Cost { electricity_per_kwh, fuel_per_kwh } =>
            fixed + (electric * electricity_per_kwh + gas * fuel_per_kwh) / 1000.0,
    };
    value.is_finite().then_some(value)
}

fn record(
    report: &mut ChoiceReport,
    formulation: &Formulation<'_>,
    choices: Choices,
    origin: AttemptOrigin,
    verdict: Verdict,
) {
    let mut attempt = ChoiceAttempt {
        choices,
        origin,
        status: "verified",
        objective_value: None,
        reason: None,
    };
    match verdict {
        Verdict::Feasible(point) => {
            let fixed = attempt.choices.iter().map(|(group, id)| {
                formulation.fixed_charge[&(group.as_str(), id.as_str())]
            }).sum();
            attempt.objective_value = score(&point, report.objective, fixed);
            if let Some(value) = attempt.objective_value {
                let better = report.best.as_ref().is_none_or(|best| {
                    value.total_cmp(&best.objective_value)
                        .then_with(|| attempt.choices.cmp(&best.choices))
                        .is_lt()
                });
                if better {
                    report.best = Some(BestChoice { choices: attempt.choices.clone(), objective_value: value, point });
                }
            } else {
                attempt.reason = Some("objectif indisponible pour le point vérifié".into());
            }
        }
        Verdict::NotFound(failure) => {
            attempt.status = "not_found";
            attempt.reason = failure.diagnostics.first().cloned();
        }
        Verdict::Infeasible(proof) => {
            attempt.status = "combination_infeasible";
            attempt.reason = Some(proof.reason().to_owned());
        }
    }
    report.attempts.push(attempt);
}

pub(super) fn run_choices(
    nominated: &NominatedStudy,
    plan: &ChoicePlan,
    identity: Fingerprint,
    mut ranker: Option<&mut dyn Ranker>,
    mut replay: impl FnMut(&SimulationConditions) -> Result<Verdict>,
) -> Result<ChoiceReport> {
    let formulation = Formulation::new(nominated, plan, identity.clone())?;
    let mut report = ChoiceReport {
        problem_sha256: identity,
        objective: plan.objective,
        attempts: Vec::new(),
        proposals: 0,
        ranking_diagnostic: None,
        enumeration_examined: 0,
        enumeration_conflicts: 0,
        domain_empty: formulation.domain_empty,
        configurations_remaining: false,
        best: None,
    };
    if formulation.domain_empty {
        return Ok(report);
    }

    let mut excluded = BTreeSet::new();
    while report.proposals < plan.max_proposals && report.attempts.len() < plan.max_replays {
        let Some(ranker) = ranker.as_deref_mut() else { break; };
        report.proposals += 1;
        let request = RankingRequest { problem: &formulation.problem, excluded: &excluded };
        let candidate = match ranker.propose(&request) {
            Ok(Some(candidate)) => candidate,
            Ok(None) => {
                report.ranking_diagnostic = Some("aucune proposition de classement".into());
                break;
            }
            Err(reason) => {
                report.ranking_diagnostic = Some(reason);
                break;
            }
        };
        if excluded.contains(&candidate.choices) {
            report.ranking_diagnostic = Some("proposition déjà rejouée".into());
            break;
        }
        let controls = match formulation.resolve(nominated, &candidate) {
            Ok(controls) => controls,
            Err(error) => {
                report.ranking_diagnostic = Some(error.to_string());
                break;
            }
        };
        let verdict = replay(&controls)?;
        excluded.insert(candidate.choices.clone());
        record(&mut report, &formulation, candidate.choices, AttemptOrigin::Ranking, verdict);
    }

    let mut error = None;
    let fallback = enumerate::enumerate_choices(
        &nominated.network,
        &nominated.initial,
        &formulation.groups,
        plan.max_discovery,
        |choice, controls| {
            if excluded.contains(choice) {
                return None;
            }
            if report.attempts.len() == plan.max_replays {
                return Some(());
            }
            match replay(controls) {
                Ok(verdict) => {
                    record(&mut report, &formulation, choice.clone(), AttemptOrigin::Enumeration, verdict);
                    None
                }
                Err(failure) => {
                    error = Some(failure);
                    Some(())
                }
            }
        },
    ).map_err(|error| Problem::input("choice_plan", error.to_string()))?;
    if let Some(error) = error {
        return Err(error);
    }
    report.enumeration_examined = fallback.examined;
    report.enumeration_conflicts = fallback.conflicting_combinations;
    report.configurations_remaining = fallback.remaining || fallback.witness.is_some();
    Ok(report)
}

/// Compare explicitly supplied discrete commands, with a direct-EOS hydraulic replay of each point.
pub fn search_fixed_choices(
    nominated: &NominatedStudy,
    study: &Study,
    plan: &ChoicePlan,
    ranker: Option<&mut dyn Ranker>,
) -> Result<ChoiceReport> {
    let eos = study.engine()?;
    let hydraulic = study.config(eos.as_ref());
    let network_sha = fingerprint(&nominated.network)?;
    let inputs = study.explicit_input();
    let identity = fingerprint(&(
        RANKING_SCHEMA, "fixed_controls", &network_sha, &nominated.nomination,
        &nominated.initial, &inputs, plan,
    ))?;
    run_choices(nominated, plan, identity, ranker, |controls| {
        let stamp = ModelStamp::new(
            study.model, study.solver, network_sha.clone(),
            fingerprint(&(&nominated.nomination, controls, &inputs))?,
            EosEvaluation::Direct,
        ).map_err(Problem::internal)?;
        let replay = steady::solve(&nominated.network, controls, &hydraulic, None, stamp.clone())
            .map_err(|error| verify::Reject::Simulation(Box::new(error)))
            .and_then(|solution| verify::verify_with_fuel(
                &nominated.network, &nominated.nomination, controls,
                &WarmStart::from(solution.values()), &hydraulic, stamp, plan.tolerance, plan.fuel,
            ));
        Ok(match replay {
            Ok(point) => Verdict::Feasible(Box::new(point)),
            Err(reject) => Verdict::NotFound(Box::new(SearchFailure::from_replay(reject))),
        })
    })
}
