use std::{
    io::{Cursor, Write},
    sync::Arc,
};

use axum::{
    Json,
    extract::{Path, State as RouteState, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gazflow_core::result::ModelStamp;
use serde::Serialize;
use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{Problem, Result, State, blocking, steady::SteadyResponse};

const HISTORICAL: &str = "gazflow-export/v1";
const CURRENT: &str = "gazflow-export/v2";
const JSON: &str = "application/json";
const CSV: &str = "text/csv";
const ZIP: &str = "application/zip";

#[derive(Serialize)]
struct Export<'a> {
    schema_version: &'static str,
    kind: &'static str,
    network_id: &'a str,
    result: &'a RunResult,
}

pub(super) struct Run {
    pub(super) network_id: String,
    pub(super) id: String,
    kind: &'static str,
    pub(super) result: RunResult,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum RunResult {
    Steady(Box<SteadyResponse>),
    Study(Value),
}

impl Run {
    pub(super) fn steady(network_id: String, response: SteadyResponse) -> Self {
        Self {
            network_id,
            id: response.run_id.clone(),
            kind: "steady",
            result: RunResult::Steady(Box::new(response)),
        }
    }

    pub(super) fn study(network_id: String, id: String, kind: &'static str, result: Value) -> Self {
        Self {
            network_id,
            id,
            kind,
            result: RunResult::Study(result),
        }
    }

    fn values(&self) -> Option<&gazflow_core::steady::SteadyResult> {
        match &self.result {
            RunResult::Steady(response) => response.values(),
            RunResult::Study(_) => None,
        }
    }
}

pub(super) async fn download(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response> {
    let run = state
        .catalog
        .read()
        .map_err(Problem::internal)?
        .runs
        .get(&run_id)
        .map(Arc::clone)
        .ok_or_else(|| Problem::not_found("run_id", &run_id))?;
    let available = if run.values().is_some() {
        &[JSON, CSV, ZIP][..]
    } else {
        &[JSON, ZIP]
    };
    let media = negotiate(&headers, available)?;
    let bytes = blocking(move || {
        let export = Export {
            schema_version: CURRENT,
            kind: run.kind,
            network_id: &run.network_id,
            result: &run.result,
        };
        match media {
            CSV => csv(&run),
            ZIP => zip(&run, &export),
            _ => serde_json::to_vec(&export).map_err(Problem::internal),
        }
    })
    .await?;
    let content_type = if media == CSV {
        "text/csv; charset=utf-8"
    } else {
        media
    };
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::VARY, "Accept"),
        ],
        bytes,
    )
        .into_response())
}

fn negotiate(headers: &HeaderMap, available: &[&'static str]) -> Result<&'static str> {
    if !headers.contains_key(header::ACCEPT) {
        return Ok(available[0]);
    }
    let ranges: Vec<_> = headers
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|range| {
            let mut fields = range.split(';');
            let (major, minor) = fields.next()?.trim().split_once('/')?;
            let quality = fields.find_map(|parameter| {
                let (name, value) = parameter.trim().split_once('=')?;
                name.eq_ignore_ascii_case("q").then_some(value)
            });
            let quality = quality.map_or(Some(1.0), |value| value.trim().parse::<f64>().ok())?;
            (0.0..=1.0)
                .contains(&quality)
                .then_some((major, minor, quality))
        })
        .collect();
    available
        .iter()
        .rev()
        .filter_map(|&candidate| {
            let (major, minor) = candidate.split_once('/').expect("static media type");
            ranges
                .iter()
                .filter_map(|&(range_major, range_minor, quality)| {
                    let specificity = match (range_major, range_minor) {
                        ("*", "*") => 0,
                        (a, "*") if a.eq_ignore_ascii_case(major) => 1,
                        (a, b)
                            if a.eq_ignore_ascii_case(major) && b.eq_ignore_ascii_case(minor) =>
                        {
                            2
                        }
                        _ => return None,
                    };
                    Some((specificity, quality))
                })
                .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
                .filter(|&(_, quality)| quality > 0.0)
                .map(|(_, quality)| (candidate, quality))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(media, _)| media)
        .ok_or_else(|| {
            Problem::new(
                StatusCode::NOT_ACCEPTABLE,
                "accept",
                "représentation indisponible pour cette exécution",
            )
        })
}

fn csv(run: &Run) -> Result<Vec<u8>> {
    let values = run.values().expect("only converged runs have a CSV");
    let result = serde_json::to_value(&run.result).map_err(Problem::internal)?;
    let stamp = &result["model_stamp"];
    let model_options = stamp["model_options"].to_string();
    let solver_options = stamp["solver_options"].to_string();
    let reference = &stamp["model_options"]["reference_conditions"];
    let reference_pressure = reference["pressure_pa"].to_string();
    let reference_temperature = reference["temperature_k"].to_string();
    let prefix = [
        result["run_id"].as_str().unwrap_or_default(),
        &run.network_id,
        stamp["network_sha256"].as_str().unwrap_or_default(),
        stamp["boundaries_sha256"].as_str().unwrap_or_default(),
        stamp["version"].as_str().unwrap_or_default(),
        &model_options,
        &solver_options,
        stamp["eos_evaluation"].as_str().unwrap_or_default(),
        "converged",
    ];
    let mut measurements = Vec::new();
    for (quantity, map, unit, pressure_basis) in [
        ("pressure_pa_abs", &values.pressure_pa_abs, "Pa", "absolute"),
        ("mass_flow_kg_s", &values.mass_flow_kg_s, "kg/s", ""),
        ("normal_flow_m3_s", &values.normal_flow_m3_s, "m3/s", ""),
        ("net_injection_kg_s", &values.net_injection_kg_s, "kg/s", ""),
    ] {
        measurements.extend(
            map.iter()
                .map(|(id, value)| (id, quantity, value, unit, pressure_basis)),
        );
    }
    measurements.sort_unstable_by_key(|&(id, quantity, ..)| (id, quantity));
    let mut output = csv::Writer::from_writer(Vec::new());
    output
        .write_record([
            "run_id",
            "network_id",
            "network_sha256",
            "boundaries_sha256",
            "model_version",
            "model_options_json",
            "solver_options_json",
            "eos_evaluation",
            "status",
            "object_id",
            "time_s",
            "quantity",
            "value",
            "unit",
            "pressure_basis",
            "reference_pressure_pa_abs",
            "reference_temperature_k",
        ])
        .map_err(Problem::internal)?;
    for (id, quantity, value, unit, pressure_basis) in measurements {
        output
            .write_record(prefix.into_iter().chain([
                id,
                "",
                quantity,
                &value.to_string(),
                unit,
                pressure_basis,
                &reference_pressure,
                &reference_temperature,
            ]))
            .map_err(Problem::internal)?;
    }
    output.into_inner().map_err(Problem::internal)
}

fn zip(run: &Run, export: &Export<'_>) -> Result<Vec<u8>> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("result.json", SimpleFileOptions::default())
        .map_err(Problem::internal)?;
    serde_json::to_writer(&mut archive, export).map_err(Problem::internal)?;
    if run.values().is_some() {
        archive
            .start_file("result.csv", SimpleFileOptions::default())
            .map_err(Problem::internal)?;
        archive.write_all(&csv(run)?).map_err(Problem::internal)?;
    }
    Ok(archive.finish().map_err(Problem::internal)?.into_inner())
}

pub(super) async fn read(
    body: std::result::Result<Json<Value>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(export) = body?;
    match export["schema_version"].as_str() {
        Some(HISTORICAL) => {
            for field in ["simulation", "units", "results", "stats"] {
                require(&export, field, Value::is_object)?;
            }
            Ok(Json(
                json!({"compatibility": "modèle 0.x, non comparable", "original": export}),
            ))
        }
        Some(CURRENT) => {
            validate_v2(&export)?;
            Ok(Json(export))
        }
        _ => Err(Problem::input(
            "schema_version",
            "version d’export inconnue",
        )),
    }
}

fn require(value: &Value, field: &str, check: impl FnOnce(&Value) -> bool) -> Result<()> {
    if value.get(field).is_some_and(check) {
        Ok(())
    } else {
        Err(Problem::input(
            field,
            "champ absent ou invalide dans cette archive",
        ))
    }
}

fn validate_v2(export: &Value) -> Result<()> {
    let is_id = |value: &Value| value.as_str().is_some_and(|text| !text.is_empty());
    require(export, "network_id", is_id)?;
    require(export, "result", Value::is_object)?;
    if export.as_object().is_some_and(|fields| fields.len() != 4) {
        return Err(Problem::input(
            "request",
            "l’enveloppe v2 contient un champ inconnu",
        ));
    }
    let result = &export["result"];
    require(result, "run_id", is_id)?;
    let _: ModelStamp = serde_json::from_value(result["model_stamp"].clone())
        .map_err(|error| Problem::input("result.model_stamp", error.to_string()))?;
    for (key, expected) in [
        ("pressure", "Pa"),
        ("pressure_basis", "absolute"),
        ("mass_flow", "kg/s"),
        ("normal_volume_flow", "m3/s"),
        ("temperature", "K"),
    ] {
        if result["units"][key].as_str() != Some(expected) {
            return Err(Problem::input(
                format!("result.units.{key}"),
                "unité v2 invalide",
            ));
        }
    }
    let status = result["status"].as_str();
    match (export["kind"].as_str(), status) {
        (Some("steady"), Some("converged")) => {
            require(result, "report", Value::is_object)?;
            require(result, "values", Value::is_object)?;
            let values = &result["values"];
            for field in [
                "pressure_pa_abs",
                "mass_flow_kg_s",
                "normal_flow_m3_s",
                "net_injection_kg_s",
                "closure",
                "element_modes",
            ] {
                require(values, field, Value::is_object)?;
            }
            require(values, "warnings", Value::is_array)?;
        }
        (Some("steady"), Some("not_converged" | "ill_posed")) => {
            if result.get("values").is_some() {
                return Err(Problem::input(
                    "result.values",
                    "valeurs interdites pour un diagnostic",
                ));
            }
            require(result, "reason", Value::is_string)?;
            if status == Some("ill_posed") {
                require(result, "objects", Value::is_array)?;
            } else {
                require(result, "report", Value::is_object)?;
            }
        }
        (Some("transient"), Some("converged" | "not_converged" | "ill_posed")) => {
            require(result, "accepted_steps", Value::is_array)?;
            if status != Some("converged") {
                require(result, "reason", Value::is_string)?;
            }
        }
        (Some("nova"), Some("completed")) => require(result, "outcome", Value::is_object)?,
        (Some("comparison"), Some("completed")) => {
            require(result, "first", Value::is_object)?;
            require(result, "second", Value::is_object)?;
        }
        (Some("capacity"), Some("completed")) => {
            require(result, "exit_id", is_id)?;
            require(result, "verified_fraction", |value| {
                value.is_null() || value.is_number()
            })?;
            require(result, "trials", Value::is_array)?;
        }
        (Some("n_minus_one"), Some("completed")) => {
            require(result, "mode", is_id)?;
            require(result, "cases", Value::is_array)?;
        }
        (Some("calibration"), Some("completed" | "not_converged" | "ill_posed")) => {
            require(result, "estimates", Value::is_array)?;
        }
        _ => {
            return Err(Problem::input(
                "kind",
                "famille d’étude ou statut d’export invalide",
            ));
        }
    }
    Ok(())
}
