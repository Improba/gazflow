//! Offline terminal inventory control. A finer replay can veto a plan but never tune it.
use gazflow_core::{network::Network, result::Fingerprint};
use gazflow_study::{
    PreparedTransient, StudyError, TransientInput,
    planning::pilotage::{Report, Request, Trial, check, optimize, replan},
};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::{Value, value::RawValue};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    #[serde(deserialize_with = "read_network")]
    network: Network,
    template: TransientInput,
    previous_program: Option<TransientInput>,
    request: Request,
    verification_max_seconds: f64,
}

// Shared catalogue types tolerate additional attributes. In a control request an
// ignored numeric field could turn a misspelled capacity into an unlimited source.
// Decode the original bytes first so duplicate struct fields remain errors.
fn read_network<'de, D: Deserializer<'de>>(input: D) -> Result<Network, D::Error> {
    let raw = <&RawValue>::deserialize(input)?;
    let network: Network = serde_json::from_str(raw.get()).map_err(D::Error::custom)?;
    let declared: Value = serde_json::from_str(raw.get()).map_err(D::Error::custom)?;
    let effective = serde_json::to_value(&network).map_err(D::Error::custom)?;
    check_keys("network", &declared, &effective).map_err(D::Error::custom)?;
    Ok(network)
}

fn check_keys(path: &str, declared: &Value, effective: &Value) -> Result<(), String> {
    match declared {
        Value::Object(fields) => {
            for (key, value) in fields {
                let name = if path == "network" && key == "elements" {
                    "edges"
                } else {
                    key.as_str()
                };
                // Optional values and empty sets of bounds can disappear on serialization.
                // Recurse into omitted objects as well: {"maximum":1.1} is not empty.
                let next = format!("{path}.{key}");
                if let Some(child) = effective.get(name) {
                    check_keys(&next, value, child)?;
                } else if value.is_object() {
                    check_keys(&next, value, &Value::Null)?;
                } else if !(value.is_null()
                    || (name == "recycle_installed"
                        && path.ends_with(".equipment")
                        && value.as_bool() == Some(false)))
                {
                    return Err(format!("champ réseau non reconnu : {next}"));
                }
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                check_keys(&format!("{path}[{index}]"), value, &effective[index])?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[derive(Serialize)]
struct Outcome {
    input_sha256: Fingerprint,
    accepted: bool,
    planning: Report,
    verification_max_seconds: f64,
    verification: Option<Trial>,
    reason: Option<String>,
}

fn solve(case: Case, input_sha256: Fingerprint) -> Result<Outcome, StudyError> {
    let network = Arc::new(case.network);
    let seconds = case.verification_max_seconds;
    let prepared = PreparedTransient::prepare(network.clone(), case.template.clone())?;
    if seconds >= prepared.study().solver.step_control.max_seconds || seconds <= 0.0 {
        return Err(StudyError::Input {
            field: "verification_max_seconds".into(),
            reason: "pas positif strictement inférieur à celui du réglage attendu".into(),
            object: None,
        });
    }
    // Validate the solver's floor before starting a potentially expensive search.
    prepared.with_max_seconds(seconds)?;
    drop(prepared);
    let planning = if let Some(previous) = &case.previous_program {
        replan(network.clone(), previous, &case.template, &case.request)?
    } else {
        optimize(network.clone(), &case.template, &case.request)?
    };

    let (verification, reason) = match (&planning.program, planning.verified) {
        (Some(program), Some(index)) => {
            let reference = &planning.trials[index];
            let prepared = PreparedTransient::prepare(network.clone(), program.clone())?;
            let refined = prepared.with_max_seconds(seconds)?;
            let trial = check(network, &refined, &case.request)?;
            let reason = trial.reason.clone().or_else(|| {
                if trial.values != reference.values
                    || trial.opening_stock_kg != reference.opening_stock_kg
                    || trial.target_stock_kg != reference.target_stock_kg
                {
                    Some("consignes, stock de départ ou cible différents lors du rejeu".into())
                } else if trial.max_step_s >= reference.max_step_s {
                    Some("le maximum des pas effectivement acceptés n’a pas diminué".into())
                } else if trial.max_step_after_freeze_s >= reference.max_step_after_freeze_s {
                    Some("le pas maximal après la date de gel n’a pas diminué".into())
                } else {
                    None
                }
            });
            (Some(trial), reason)
        }
        _ => (
            None,
            Some(
                planning
                    .reason
                    .clone()
                    .unwrap_or_else(|| "aucun programme vérifié".into()),
            ),
        ),
    };
    Ok(Outcome {
        input_sha256,
        accepted: reason.is_none(),
        planning,
        verification_max_seconds: seconds,
        verification,
        reason,
    })
}

pub(super) fn run(bytes: &[u8]) -> anyhow::Result<ExitCode> {
    let case = match serde_json::from_slice(bytes) {
        Ok(case) => case,
        Err(error) => {
            eprintln!("{error}");
            return Ok(ExitCode::from(2));
        }
    };
    match solve(case, Fingerprint::from_bytes(bytes)) {
        Ok(outcome) => {
            let mut out = io::stdout().lock();
            serde_json::to_writer(&mut out, &outcome)?;
            writeln!(out)?;
            Ok(ExitCode::from(if outcome.accepted { 0 } else { 3 }))
        }
        Err(error @ (StudyError::Input { .. } | StudyError::NotFound { .. })) => {
            eprintln!("{error}");
            Ok(ExitCode::from(2))
        }
        Err(error) => Err(error.into()),
    }
}
