use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
};
use gazflow_core::{
    network::SimulationConditions,
    nova::{
        capacity::{SearchFailure, Verdict},
        contingency::{self, CaseResult, ControlMode, Outage, OutageStudy, Outcome},
        nlp::NlpOptions,
        verify::{self, Nomination},
    },
    result::{EosEvaluation, ModelStamp},
    steady::{self, WarmStart},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    NominatedStudy, NominationInput, PreparedSearch, Problem, Result, Run, Runtime, SearchInput,
    State, SteadyResponse, Study, StudyInput, UNITS, blocking, fingerprint, publish_verdict,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api::v2) struct ContingencyRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    nomination: NominationInput,
    search: Option<SearchInput>,
    mode: ControlMode,
    fixed_conditions: Option<SimulationConditions>,
    outages: Vec<Outage>,
}

pub(in crate::api::v2) async fn run(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<ContingencyRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    if request.outages.is_empty()
        || request.outages.iter().collect::<BTreeSet<_>>().len() != request.outages.len()
    {
        return Err(Problem::input(
            "outages",
            "indiquer des indisponibilités distinctes",
        ));
    }
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let nominated = request.nomination.prepare(&state, &document)?;
        let allowed: BTreeSet<_> = contingency::catalogue(&nominated.network).into_iter().collect();
        if let Some(outage) = request.outages.iter().find(|outage| !allowed.contains(*outage)) {
            return Err(Problem::input("outages", "ouvrage absent ou type d’ouvrage incompatible")
                .with_object(serde_json::to_string(outage).map_err(Problem::internal)?));
        }
        let (stamp, cases) = match (request.mode, request.fixed_conditions, request.search) {
            (ControlMode::FixedControls, Some(conditions), None) => fixed(
                &state, &request.network_id, &nominated, &study, &conditions, &request.outages,
            )?,
            (ControlMode::AdjustableControls, None, Some(settings)) => {
                let search = PreparedSearch::new(&state, &study, &settings)?;
                adjustable(&state, &request.network_id, &nominated, &search, &request.outages)?
            }
            _ => return Err(Problem::input(
                "mode",
                "indiquer fixed_conditions pour des commandes figées ou search pour des commandes réajustables",
            )),
        };
        let run_id = state.run_id("n-minus-one");
        let body = json!({
            "run_id": run_id, "status": "completed", "units": UNITS,
            "model_stamp": stamp, "mode": request.mode, "cases": cases,
        });
        state.publish(Run::study(request.network_id, run_id, "n_minus_one", body))
    }).await
}

type SteadyOutcome = std::result::Result<
    gazflow_core::result::Solution<steady::SteadyResult>,
    gazflow_core::result::SolveError,
>;

/// Stamp of the stationary solve and replay of one outage scenario.
fn subcase_stamp(subcase: &OutageStudy, study: &Study) -> Result<ModelStamp> {
    ModelStamp::new(
        study.model,
        study.solver,
        fingerprint(&subcase.network)?,
        fingerprint(&(
            &subcase.nomination,
            &subcase.conditions,
            study.eos,
            study.composition,
            study.temperature,
        ))?,
        EosEvaluation::Direct,
    )
    .map_err(|error| Problem::input("solver_options", error.to_string()))
}

fn fixed(
    state: &Runtime,
    network_id: &str,
    nominated: &NominatedStudy,
    study: &Study,
    conditions: &SimulationConditions,
    outages: &[Outage],
) -> Result<(ModelStamp, Vec<Value>)> {
    let eos = study.engine()?;
    let config = study.config(eos.as_ref());
    let network = &nominated.network;
    let stamp = ModelStamp::new(
        study.model,
        study.solver,
        fingerprint(network)?,
        fingerprint(&(
            &nominated.nomination,
            conditions,
            outages,
            study.eos,
            study.composition,
            study.temperature,
        ))?,
        EosEvaluation::Direct,
    )
    .map_err(|error| Problem::input("solver_options", error.to_string()))?;
    // The stationary solves done by the evaluator are kept to publish them without a second
    // solve; they are looked up by the stamp of their scenario.
    let solved: Mutex<BTreeMap<String, SteadyOutcome>> = Mutex::new(BTreeMap::new());
    let tolerance = NlpOptions::default().tolerance;
    let evaluated = contingency::run(
        network,
        &nominated.nomination,
        conditions,
        outages,
        ControlMode::FixedControls,
        NlpOptions::default().tolerance.mass_kg_s,
        |_, subcase| {
            if subcase.anchor_unavailable {
                return Verdict::NotFound(Box::new(SearchFailure::from_reason(
                    "frontière de référence indisponible après l’aléa",
                )));
            }
            let stamp = match subcase_stamp(&subcase, study) {
                Ok(stamp) => stamp,
                Err(error) => {
                    return Verdict::NotFound(Box::new(SearchFailure::from_reason(
                        error.body.reason,
                    )));
                }
            };
            let result = steady::solve(
                &subcase.network,
                &subcase.conditions,
                &config,
                None,
                stamp.clone(),
            );
            let verdict = match &result {
                Ok(solution) => match verify::verify(
                    &subcase.network,
                    &subcase.nomination,
                    &subcase.conditions,
                    &WarmStart::from(solution.values()),
                    &config,
                    stamp.clone(),
                    tolerance,
                ) {
                    Ok(point) => Verdict::Feasible(Box::new(point)),
                    Err(reject) => Verdict::NotFound(Box::new(SearchFailure::from_replay(reject))),
                },
                Err(error) => Verdict::NotFound(Box::new(SearchFailure::from_replay(
                    verify::Reject::Simulation(Box::new(error.clone())),
                ))),
            };
            if let (Ok(key), Ok(mut map)) = (serde_json::to_string(&stamp), solved.lock()) {
                map.insert(key, result);
            }
            verdict
        },
    );
    let mut solved = solved.into_inner().map_err(Problem::internal)?;
    let mut cases = Vec::with_capacity(evaluated.len());
    for CaseResult {
        outage, outcome, ..
    } in evaluated
    {
        let verdict = match outcome {
            Outcome::Evaluated(verdict) => verdict,
            Outcome::Isolated(proof) => Verdict::Infeasible(proof),
            Outcome::Invalid(error) => return Err(Problem::input("outages", error)),
        };
        let subcase = contingency::prepare(network, &nominated.nomination, conditions, &outage)
            .map_err(|error| Problem::input("outages", error))?;
        let stamp = subcase_stamp(&subcase, study)?;
        let key = serde_json::to_string(&stamp).map_err(Problem::internal)?;
        // An islanded or structurally infeasible case has no stored solve; the stationary
        // solver still reports its own diagnosis, as the contract requires a fixed result.
        let result = solved.remove(&key).unwrap_or_else(|| {
            steady::solve(&subcase.network, &subcase.conditions, &config, None, stamp)
        });
        let run = Run::steady(
            network_id.to_owned(),
            SteadyResponse::new(state.run_id("steady"), result),
        );
        let fixed_result = state.publish(run)?.0;
        cases.push(json!({
            "outage": outage,
            "islands": subcase.islands(ControlMode::FixedControls),
            "fixed_result": fixed_result,
            "contract_check": with_anchor(state, network_id, &subcase.nomination, verdict)?,
        }));
    }
    Ok((stamp, cases))
}

fn adjustable(
    state: &Runtime,
    network_id: &str,
    nominated: &NominatedStudy,
    search: &PreparedSearch<'_>,
    outages: &[Outage],
) -> Result<(ModelStamp, Vec<Value>)> {
    let stamp = search.aggregate_stamp(
        &nominated.network,
        &(&nominated.nomination, &nominated.initial, outages),
    )?;
    let evaluated = contingency::run_with_fuel(
        &nominated.network,
        &nominated.nomination,
        &nominated.initial,
        outages,
        ControlMode::AdjustableControls,
        (search.settings.mass_tolerance_kg_s, search.settings.fuel),
        |_, subcase| {
            if subcase.anchor_unavailable {
                return Verdict::NotFound(Box::new(SearchFailure::from_reason(
                    "frontière de référence indisponible après l’aléa",
                )));
            }
            // Decisions on the failed equipment no longer exist: they must not reject the case.
            let restricted = subcase.restrict_alternatives(&search.settings.alternatives);
            match search.report_with(
                &subcase.network,
                &subcase.nomination,
                &subcase.conditions,
                &restricted.groups,
            ) {
                Ok(report) => match report.outcome {
                    Verdict::NotFound(mut failure) if !restricted.dropped.is_empty() => {
                        failure.diagnostics.push(format!(
                            "choix écartés car portant sur l’ouvrage indisponible : {}",
                            restricted.dropped.join("; ")
                        ));
                        Verdict::NotFound(failure)
                    }
                    outcome => outcome,
                },
                Err(error) => {
                    Verdict::NotFound(Box::new(SearchFailure::from_reason(error.body.reason)))
                }
            }
        },
    );
    let mut cases = Vec::with_capacity(evaluated.len());
    for CaseResult {
        outage,
        islands,
        outcome,
        ..
    } in evaluated
    {
        let verdict = match outcome {
            Outcome::Evaluated(verdict) => verdict,
            Outcome::Isolated(proof) => Verdict::Infeasible(proof),
            Outcome::Invalid(error) => return Err(Problem::input("outages", error)),
        };
        cases.push(json!({
            "outage": outage,
            "islands": islands,
            "adjustable_result": with_anchor(state, network_id, &nominated.nomination, verdict)?,
        }));
    }
    Ok((stamp, cases))
}

fn with_anchor(
    state: &Runtime,
    network_id: &str,
    nomination: &Nomination,
    verdict: Verdict,
) -> Result<Value> {
    publish_verdict(state, network_id, &nomination.anchor_id, verdict)
}
