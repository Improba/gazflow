use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::nova::{capacity::Verdict, search::SearchReport, verify::Margin};
use gazflow_core::result::Fingerprint;
use gazflow_study::nova::{
    NominatedStudy, NominationInput, PreparedSearch, ResolvedNomination, SearchInput,
};
use serde::Deserialize;
use serde_json::{Value, json};

pub(super) mod outages;

use super::{
    Problem, Published, Result, Runtime, State,
    archive::Run,
    blocking,
    network::{NetworkDocument, fingerprint},
    steady::{SteadyResponse, Study, StudyInput, UNITS},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NovaRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    nomination: NominationInput,
    #[serde(default, deserialize_with = "present_hash")]
    nomination_sha256: Option<Fingerprint>,
    search: SearchInput,
}

// Only omission opts a legacy HTTP request out of the catalogue check.
fn present_hash<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Fingerprint>, D::Error> {
    Fingerprint::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CapacityRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    nomination: NominationInput,
    search: SearchInput,
    exit_id: String,
    maximum_fraction: f64,
    fraction_resolution: Option<f64>,
    evaluation_budget: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ComparisonRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    first: NominationInput,
    second: NominationInput,
    search: SearchInput,
}

pub(super) async fn validate(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<NovaRequest>, JsonRejection>,
) -> Result<Response> {
    let Json(request) = request?;
    validate_request(state, request, false, IntoResponse::into_response).await
}

/// Search, publish, then pass the published result to `finish` on the
/// blocking thread.
pub(super) async fn validate_request<T: Send + 'static>(
    state: State,
    request: NovaRequest,
    require_catalogue_hash: bool,
    finish: impl FnOnce(Published) -> T + Send + 'static,
) -> Result<T> {
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        state
            .limits
            .check_mesh(&document.network, study.max_cell_length_m)?;
        let nominated = prepare_checked_nomination(
            request.nomination,
            &state,
            &document,
            request.nomination_sha256,
            require_catalogue_hash,
        )?;
        let search = state.nova_engine.prepare(&study, &request.search)?;
        let report = search.report(
            &nominated.network,
            &nominated.nomination,
            &nominated.initial,
        )?;
        publish_report(
            &state,
            &request.network_id,
            &nominated,
            &search,
            &request.search,
            report,
        )
        .map(finish)
    })
    .await
}

pub(super) async fn estimate_capacity(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<CapacityRequest>, JsonRejection>,
) -> Result<Response> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        state
            .limits
            .check_mesh(&document.network, study.max_cell_length_m)?;
        let nominated = prepare_nomination(request.nomination, &state, &document)?;
        let search = state.nova_engine.prepare(&study, &request.search)?;
        let resolution = request.fraction_resolution.unwrap_or(0.01);
        let budget = request.evaluation_budget.unwrap_or(12);
        let trials = search.capacity(&nominated, &request.exit_id, request.maximum_fraction, resolution, budget)?;
        let mut outcomes = Vec::with_capacity(trials.trials.len());
        for trial in trials.trials {
            outcomes.push(json!({
                "fraction": trial.fraction,
                "outcome": publish_verdict(&state, &request.network_id, &nominated.nomination.anchor_id, trial.outcome)?,
            }));
        }
        let run_id = state.run_id("capacity");
        let body = json!({
            "run_id": run_id, "status": "completed", "units": UNITS,
            "model_stamp": search.aggregate_stamp(&nominated.network, &(&nominated.nomination, &nominated.initial,
                request.maximum_fraction, resolution, budget, &request.exit_id))?,
            "exit_id": request.exit_id,
            "verified_fraction": trials.verified_fraction,
            "first_proven_infeasible_fraction": trials.first_proven_infeasible_fraction,
            "capacity_status": trials.status,
            "trials": outcomes,
        });
        state
            .publish(Run::study(request.network_id, run_id, "capacity", body))
            .map(IntoResponse::into_response)
    }).await
}

pub(super) async fn compare(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<ComparisonRequest>, JsonRejection>,
) -> Result<Response> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        state
            .limits
            .check_mesh(&document.network, study.max_cell_length_m)?;
        let first = prepare_nomination(request.first, &state, &document)?;
        let second = prepare_nomination(request.second, &state, &document)?;
        let search = state.nova_engine.prepare(&study, &request.search)?;
        let first_report = search.report(&first.network, &first.nomination, &first.initial)?;
        let second_report = search.report(&second.network, &second.nomination, &second.initial)?;
        let stamp = search.aggregate_stamp(
            &document.network,
            &(
                fingerprint(&first.network)?,
                &first.nomination,
                &first.initial,
                fingerprint(&second.network)?,
                &second.nomination,
                &second.initial,
            ),
        )?;
        let first = publish_report(
            &state,
            &request.network_id,
            &first,
            &search,
            &request.search,
            first_report,
        )?
        .value;
        let second = publish_report(
            &state,
            &request.network_id,
            &second,
            &search,
            &request.search,
            second_report,
        )?
        .value;
        let run_id = state.run_id("comparison");
        let body = json!({
            "run_id": run_id, "status": "completed", "units": UNITS,
            "model_stamp": stamp, "first": first, "second": second,
        });
        state
            .publish(Run::study(request.network_id, run_id, "comparison", body))
            .map(IntoResponse::into_response)
    })
    .await
}

fn prepare_nomination(
    input: NominationInput,
    state: &Runtime,
    document: &NetworkDocument,
) -> Result<NominatedStudy> {
    prepare_checked_nomination(input, state, document, None, false)
}

fn prepare_checked_nomination(
    input: NominationInput,
    state: &Runtime,
    document: &NetworkDocument,
    mut expected: Option<Fingerprint>,
    required: bool,
) -> Result<NominatedStudy> {
    // Check exactly what will be consumed, without reopening the SCN or
    // resolving the catalogue ID a second time after validation.
    let study = input.prepare_resolved(&document.network, |id| {
        if required && expected.is_none() {
            return Err(Problem::input(
                "nomination_sha256",
                "empreinte requise pour une nomination du catalogue hors ligne",
            ));
        }
        let (record, defaults) = state.nomination(document, id)?;
        if let Some(hash) = expected.take()
            && fingerprint(&record)? != hash
        {
            return Err(Problem::input(
                "nomination_sha256",
                "la nomination du catalogue a changé, vérifier ses données",
            ));
        }
        Ok(ResolvedNomination {
            nomination: record.nomination,
            densities: record.densities,
            defaults,
        })
    })?;
    if expected.is_some() {
        return Err(Problem::input(
            "nomination_sha256",
            "empreinte réservée aux nominations identifiées par nomination_id",
        ));
    }
    Ok(study)
}

fn margin(margin: &Margin) -> Value {
    json!({
        "object": margin.object,
        "quantity": margin.quantity,
        "unit": margin.unit,
        "bound": margin.side,
        "margin": margin.value_si,
        "tolerance_si": margin.tolerance_si,
    })
}

fn publish_report(
    state: &Runtime,
    network_id: &str,
    nominated: &NominatedStudy,
    search: &PreparedSearch,
    settings: &SearchInput,
    report: SearchReport,
) -> Result<Published> {
    let SearchReport {
        nomination,
        optimizer,
        configuration_budget,
        outcome,
        examined,
        discovery_budget,
        discovery_truncated,
        nonlinear_attempts,
        untested_ranked_configurations,
        conflicting_combinations,
        configurations_remaining,
        attempts,
        verified_choices,
        optimization_stamp,
        phase_two_objective_si,
        phase_two_solver_status,
        replay_references,
        out_of_service,
    } = report;
    let optimization_stamp = optimization_stamp.or_else(|| match &outcome {
        Verdict::NotFound(failure) => failure
            .best_phase_one
            .as_ref()
            .map(|point| point.model_stamp.clone()),
        _ => None,
    });
    let stamp = match &optimization_stamp {
        Some(stamp) => stamp.clone(),
        None => search.aggregate_stamp(
            &nominated.network,
            &(&nominated.nomination, &nominated.initial),
        )?,
    };
    let outcome = publish_verdict(state, network_id, &nominated.nomination.anchor_id, outcome)?;
    let run_id = state.run_id("nova");
    let body = json!({
        "run_id": run_id,
        "status": "completed",
        "model_stamp": stamp,
        "units": UNITS,
        "outcome": outcome,
        "nomination": nomination,
        "reference_pressure": nominated.reference_pressure,
        "initial_controls": nominated.initial,
        "initial_controls_source": nominated.controls_source,
        "outlet_flow_multiplier": nominated.outlet_flow_multiplier,
        "search": {
            "options": settings,
            "optimizer": optimizer,
            "configuration_budget": configuration_budget,
            "examined": examined,
            "discovery_budget": discovery_budget,
            "discovery_truncated": discovery_truncated,
            "nonlinear_attempts": nonlinear_attempts,
            "untested_ranked_configurations": untested_ranked_configurations,
            "conflicting_combinations": conflicting_combinations,
            "configurations_remaining": configurations_remaining,
            "attempts": attempts,
            "verified_choices": verified_choices,
            "optimization_stamp": optimization_stamp,
            "phase_two_objective_si": phase_two_objective_si,
            "phase_two_solver_status": phase_two_solver_status,
            "replay_references": replay_references,
            "out_of_service": out_of_service,
        },
    });
    state.publish(Run::study(network_id.to_owned(), run_id, "nova", body))
}

fn publish_verdict(
    state: &Runtime,
    network_id: &str,
    anchor: &str,
    outcome: Verdict,
) -> Result<Value> {
    Ok(match outcome {
        Verdict::Feasible(point) => {
            let replay_run_id = state.run_id("steady");
            let _ = state.publish(Run::steady(
                network_id.to_owned(),
                SteadyResponse::new(replay_run_id.clone(), Ok(point.replay().clone())),
            ))?;
            let boundaries: BTreeMap<_, _> = point
                .boundaries()
                .iter()
                .map(|(id, outcome)| {
                    let bounds = outcome.nominated_injection_kg_s;
                    let fixed = bounds
                        .min
                        .zip(bounds.max)
                        .filter(|(min, max)| min == max)
                        .map(|(min, _)| min);
                    (
                        id,
                        json!({
                            "nominated_mass_injection_kg_s": fixed,
                            "nominated_injection_bounds_kg_s": bounds,
                            "delivered_mass_injection_kg_s": outcome.delivered_injection_kg_s,
                            "pressure_pa_abs": outcome.pressure_pa_abs,
                            "pressure_anchor": outcome.pressure_anchor,
                        }),
                    )
                })
                .collect();
            json!({
                "verdict": "feasible",
                "replay_run_id": replay_run_id,
                "pressure_anchor": anchor,
                "boundaries": boundaries,
                "margins": point.margins().iter().map(margin).collect::<Vec<_>>(),
                "fuel": point.fuel(),
                "replay_references": point.replay_references(),
                "out_of_service": point.out_of_service(),
                "replay_controls": point.controls(),
            })
        }
        Verdict::NotFound(failure) => json!({
            "verdict": "not_found",
            "search_diagnostics": failure.diagnostics,
            "violations": failure.violations.iter().map(margin).collect::<Vec<_>>(),
            "best_phase_one": failure.best_phase_one,
            "hydraulic_error": failure.hydraulic_error,
        }),
        Verdict::Infeasible(proof) => json!({
            "verdict": "infeasible",
            "proof_kind": proof.kind(),
            "objects": proof.objects(),
            "reason": proof.reason(),
        }),
    })
}
