//! Single calculation in an isolated catalogue. No HTTP listener, queue or service database.
use super::{Problem, Result, Runtime, ScenarioRepo, StudyLimits, runtime, steady, transient};
use axum::Json;
use gazflow_core::result::Fingerprint;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Steady,
    Transient,
    Nova,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Calculation<'a> {
    schema_version: String,
    kind: Kind,
    network_sha256: Fingerprint,
    // Preserve the exact bytes for the same typed deserialization as the HTTP route.
    #[serde(borrow)]
    request: &'a RawValue,
}

#[derive(Deserialize)]
struct Target {
    network_id: String,
}

/// Run a single admitted calculation synchronously from the command line.
/// The codes 0, 3 and 4 carry a calculation result. Codes 1 (runtime) and 2
/// (input) carry a v2 diagnostic for stderr. Only pass installed catalogue IDs.
pub fn run_offline(bytes: &[u8], data_dir: PathBuf, datasets: Vec<String>) -> (u8, Value) {
    calculate(bytes, data_dir, datasets).unwrap_or_else(|problem| {
        let code = if problem.status.is_client_error() {
            2
        } else {
            1
        };
        (code, json!(problem.body))
    })
}

fn calculate(bytes: &[u8], data_dir: PathBuf, datasets: Vec<String>) -> Result<(u8, Value)> {
    let study: Calculation = serde_json::from_slice(bytes).map_err(|error| {
        Problem::input(
            "calculation",
            format!(
                "format gazflow-calculation/v1 invalide, ligne {}, colonne {}",
                error.line(),
                error.column()
            ),
        )
    })?;
    if study.schema_version != "gazflow-calculation/v1" {
        return Err(Problem::input(
            "schema_version",
            "gazflow-calculation/v1 attendu",
        ));
    }
    let bytes = study.request.get().as_bytes();
    let Json(Target { network_id }) = Json::from_bytes(bytes)?;
    let state = runtime(
        Arc::new(data_dir),
        datasets,
        Arc::new(Semaphore::new(1)),
        ScenarioRepo::open(None).map_err(Problem::internal)?,
        StudyLimits::from_env().map_err(Problem::internal)?,
    );
    // The handler will receive the very same cached network. This repository
    // has no revisions, no other writers and never reads GAZFLOW_DB_PATH.
    if state.network(&network_id)?.network_sha256 != study.network_sha256 {
        return Err(Problem::input(
            "network_sha256",
            "révision du réseau local différente de celle du calcul",
        ));
    }
    let executor = || {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(Problem::internal)
    };
    let result = match study.kind {
        Kind::Steady => executor()?.block_on(steady::compute(
            Arc::clone(&state),
            Json::from_bytes(bytes),
            |published| published.value,
        ))?,
        Kind::Transient => {
            let Json(request) = Json::from_bytes(bytes)?;
            transient::simulate_offline(&state, request)?.0
        }
        #[cfg(feature = "nlp-ipopt")]
        Kind::Nova => {
            let Json(request) = Json::from_bytes(bytes)?;
            executor()?.block_on(super::nova::validate_request(
                state.clone(),
                request,
                true,
                |published| published.value,
            ))?
        }
        #[cfg(not(feature = "nlp-ipopt"))]
        Kind::Nova => return Err(gazflow_study::StudyError::IpoptUnavailable.into()),
    };
    let (code, replay) = match study.kind {
        // Pressure limits describe the trajectory independently of solver convergence.
        Kind::Steady | Kind::Transient => match result["status"].as_str() {
            Some("converged") => (0, Value::Null),
            Some("not_converged" | "ill_posed") => (3, Value::Null),
            _ => return Err(Problem::internal("statut de calcul absent ou inconnu")),
        },
        Kind::Nova => match result["outcome"]["verdict"].as_str() {
            Some("feasible") => (0, replay(&state, &result["outcome"])?),
            Some("not_found") => (3, Value::Null),
            Some("infeasible") => (4, Value::Null),
            _ => return Err(Problem::internal("verdict absent")),
        },
    };
    let mut response = json!({
        "schema_version": "gazflow-calculation-result/v1",
        "kind": study.kind,
        "network_id": network_id,
        "network_sha256": study.network_sha256,
    });
    // Move potentially large step histories directly into the envelope.
    response["result"] = result;
    response["replay"] = replay;
    Ok((code, response))
}

fn replay(state: &Runtime, outcome: &Value) -> Result<Value> {
    let id = outcome["replay_run_id"]
        .as_str()
        .ok_or_else(|| Problem::internal("référence de rejeu absente"))?;
    let record = state
        .repository
        .v2_run(id)
        .map_err(Problem::internal)?
        .ok_or_else(|| Problem::internal("rejeu absent"))?;
    serde_json::from_str(&record.result_json).map_err(Problem::internal)
}
