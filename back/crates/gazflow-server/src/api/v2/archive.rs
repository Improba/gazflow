use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

use axum::{
    Json,
    extract::{Path, State as RouteState, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gazflow_core::result::ModelStamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{Problem, Result, State, blocking, steady::SteadyResponse};

const HISTORICAL: &str = "gazflow-export/v1";
const CURRENT: &str = "gazflow-export/v2";
const LOCAL: &str = "gazflow-calculation-result/v1";
const JSON: &str = "application/json";
const CSV: &str = "text/csv";
const ZIP: &str = "application/zip";

#[derive(Serialize)]
struct Export<'a> {
    schema_version: &'static str,
    kind: &'a str,
    network_id: &'a str,
    result: &'a RawValue,
}

pub(super) struct Run {
    pub(super) network_id: String,
    pub(super) id: String,
    pub(super) kind: &'static str,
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
}

pub(super) async fn list(
    RouteState(state): RouteState<State>,
) -> Result<Json<Vec<crate::store::V2RunSummary>>> {
    blocking(move || state.repository.list_v2_runs().map(Json).map_err(Problem::internal)).await
}

pub(super) async fn reviewed(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
) -> Result<Response> {
    #[derive(Serialize)]
    struct Reviewed<'a> {
        archive: Export<'a>,
        review: crate::store::RunReview,
    }

    let bytes = blocking(move || {
        let (run, review) = state
            .repository
            .run_review(&run_id)
            .map_err(Problem::internal)?
            .ok_or_else(|| Problem::not_found("run_id", &run_id))?;
        // Keep decimal spelling. A JSON-only review needs no CSV eligibility scan.
        let result = RawValue::from_string(run.result_json).map_err(Problem::internal)?;
        let archive = Export {
            schema_version: CURRENT,
            kind: &run.study_kind,
            network_id: &run.network_id,
            result: &result,
        };
        serde_json::to_vec(&Reviewed { archive, review }).map_err(Problem::internal)
    })
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, JSON),
            (header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response())
}

pub(super) async fn download(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response> {
    let (media, bytes) = blocking(move || {
        let run = state
            .repository
            .v2_run(&run_id)
            .map_err(Problem::internal)?
            .ok_or_else(|| Problem::not_found("run_id", &run_id))?;
        #[derive(Deserialize)]
        struct Header<'a> {
            status: &'a str,
            #[serde(default, borrow)]
            accepted_steps: Vec<&'a RawValue>,
        }
        let header: Header<'_> =
            serde_json::from_str(&run.result_json).map_err(Problem::internal)?;
        let tabular = (run.study_kind == "steady" && header.status == "converged")
            || (run.study_kind == "transient" && !header.accepted_steps.is_empty());
        // Keep the original decimal representation when reading a published result.
        let result = RawValue::from_string(run.result_json).map_err(Problem::internal)?;
        let available = if tabular {
            &[JSON, CSV, ZIP][..]
        } else {
            &[JSON, ZIP]
        };
        let media = negotiate(&headers, available)?;
        let export = Export {
            schema_version: CURRENT,
            kind: &run.study_kind,
            network_id: &run.network_id,
            result: &result,
        };
        let bytes = match media {
            CSV => csv(&export),
            ZIP => zip(&export, tabular),
            _ => serde_json::to_vec(&export).map_err(Problem::internal),
        }?;
        Ok((media, bytes))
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

#[derive(Deserialize)]
struct TabularRun<'a> {
    run_id: &'a str,
    status: &'a str,
    #[serde(borrow)]
    model_stamp: TabularStamp<'a>,
    #[serde(borrow)]
    values: Option<Measurements<'a>>,
    #[serde(default, borrow)]
    accepted_steps: Vec<TransientMeasurements<'a>>,
}

#[derive(Deserialize)]
struct TabularStamp<'a> {
    network_sha256: &'a str,
    boundaries_sha256: &'a str,
    version: &'a str,
    #[serde(borrow)]
    model_options: &'a RawValue,
    #[serde(borrow)]
    solver_options: &'a RawValue,
    eos_evaluation: &'a str,
}

#[derive(Deserialize)]
struct TabularModel<'a> {
    #[serde(borrow)]
    reference_conditions: TabularReference<'a>,
}

#[derive(Deserialize)]
struct TabularReference<'a> {
    #[serde(borrow)]
    pressure_pa: &'a RawValue,
    #[serde(borrow)]
    temperature_k: &'a RawValue,
}

#[derive(Deserialize)]
struct Measurements<'a> {
    #[serde(borrow)]
    pressure_pa_abs: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    mass_flow_kg_s: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    normal_flow_m3_s: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    net_injection_kg_s: BTreeMap<String, &'a RawValue>,
    #[serde(default, borrow)]
    temperature_k: BTreeMap<String, &'a RawValue>,
    #[serde(default, borrow)]
    energy_flow_w: BTreeMap<String, &'a RawValue>,
}

#[derive(Deserialize)]
struct TransientMeasurements<'a> {
    time_s: &'a RawValue,
    linepack_kg: &'a RawValue,
    linepack_balance_error_kg: Option<&'a RawValue>,
    #[serde(borrow)]
    pressure_pa_abs: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    inlet_mass_flow_kg_s: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    outlet_mass_flow_kg_s: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    inlet_normal_flow_m3_s: BTreeMap<String, &'a RawValue>,
    #[serde(borrow)]
    outlet_normal_flow_m3_s: BTreeMap<String, &'a RawValue>,
    #[serde(default, borrow)]
    temperature_k: BTreeMap<String, &'a RawValue>,
    #[serde(default, borrow)]
    inlet_energy_flow_w: BTreeMap<String, &'a RawValue>,
    #[serde(default, borrow)]
    outlet_energy_flow_w: BTreeMap<String, &'a RawValue>,
}

type CsvMeasurement<'a> = (&'a str, &'static str, &'a RawValue, &'static str, &'static str);

fn measurements<'a>(
    groups: impl IntoIterator<Item = (&'static str, &'a BTreeMap<String, &'a RawValue>, &'static str, &'static str)>,
) -> Vec<CsvMeasurement<'a>> {
    groups.into_iter().flat_map(|(quantity, map, unit, basis)| {
        map.iter().map(move |(id, value)| (id.as_str(), quantity, *value, unit, basis))
    }).collect()
}

fn csv(export: &Export<'_>) -> Result<Vec<u8>> {
    let TabularRun {
        run_id,
        status,
        model_stamp: stamp,
        values,
        accepted_steps,
    } = serde_json::from_str(export.result.get()).map_err(Problem::internal)?;
    let model: TabularModel<'_> =
        serde_json::from_str(stamp.model_options.get()).map_err(Problem::internal)?;
    let reference = model.reference_conditions;
    let prefix = [
        run_id,
        export.network_id,
        stamp.network_sha256,
        stamp.boundaries_sha256,
        stamp.version,
        stamp.model_options.get(),
        stamp.solver_options.get(),
        stamp.eos_evaluation,
        status,
    ];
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
    let mut write = |time_s: &str, mut rows: Vec<CsvMeasurement<'_>>| -> Result<()> {
        rows.sort_unstable_by_key(|&(id, quantity, ..)| (id, quantity));
        for (id, quantity, value, unit, pressure_basis) in rows {
            output
                .write_record(prefix.into_iter().chain([
                    id,
                    time_s,
                    quantity,
                    value.get(),
                    unit,
                    pressure_basis,
                    reference.pressure_pa.get(),
                    reference.temperature_k.get(),
                ]))
                .map_err(Problem::internal)?;
        }
        Ok(())
    };
    if let Some(values) = values {
        write("", measurements([
            ("pressure_pa_abs", &values.pressure_pa_abs, "Pa", "absolute"),
            ("mass_flow_kg_s", &values.mass_flow_kg_s, "kg/s", ""),
            ("normal_flow_m3_s", &values.normal_flow_m3_s, "m3/s", ""),
            ("net_injection_kg_s", &values.net_injection_kg_s, "kg/s", ""),
                ("temperature_k", &values.temperature_k, "K", ""),
                ("energy_flow_w", &values.energy_flow_w, "W", ""),
        ]))?;
    }
    for step in &accepted_steps {
        let mut rows = measurements([
            ("pressure_pa_abs", &step.pressure_pa_abs, "Pa", "absolute"),
            ("inlet_mass_flow_kg_s", &step.inlet_mass_flow_kg_s, "kg/s", ""),
            ("outlet_mass_flow_kg_s", &step.outlet_mass_flow_kg_s, "kg/s", ""),
            ("inlet_normal_flow_m3_s", &step.inlet_normal_flow_m3_s, "m3/s", ""),
            ("outlet_normal_flow_m3_s", &step.outlet_normal_flow_m3_s, "m3/s", ""),
            ("temperature_k", &step.temperature_k, "K", ""),
            ("inlet_energy_flow_w", &step.inlet_energy_flow_w, "W", ""),
            ("outlet_energy_flow_w", &step.outlet_energy_flow_w, "W", ""),
        ]);
        rows.push((export.network_id, "linepack_kg", step.linepack_kg, "kg", ""));
        if let Some(error) = step.linepack_balance_error_kg {
            rows.push((export.network_id, "linepack_balance_error_kg", error, "kg", ""));
        }
        write(step.time_s.get(), rows)?;
    }
    output.into_inner().map_err(Problem::internal)
}

fn zip(export: &Export<'_>, tabular: bool) -> Result<Vec<u8>> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("result.json", SimpleFileOptions::default())
        .map_err(Problem::internal)?;
    serde_json::to_writer(&mut archive, export).map_err(Problem::internal)?;
    if tabular {
        archive
            .start_file("result.csv", SimpleFileOptions::default())
            .map_err(Problem::internal)?;
        archive
            .write_all(&csv(export)?)
            .map_err(Problem::internal)?;
    }
    Ok(archive.finish().map_err(Problem::internal)?.into_inner())
}

pub(super) async fn read(
    body: std::result::Result<Json<Box<RawValue>>, JsonRejection>,
) -> Result<Response> {
    let Json(raw) = body.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Problem::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "request",
                "la taille du JSON dépasse la limite de 64 Mio",
            )
        } else {
            Problem::from(error)
        }
    })?;
    // Parsing up to 64 MiB of JSON and validating it is CPU-bound work.
    blocking(move || {
        let export: Value = serde_json::from_str(raw.get())
            .map_err(|error| Problem::input("request", error.to_string()))?;
        match export["schema_version"].as_str() {
            Some(HISTORICAL) => {
                for field in ["simulation", "units", "results", "stats"] {
                    require(&export, field, Value::is_object)?;
                }
                #[derive(Serialize)]
                struct HistoricalView {
                    compatibility: &'static str,
                    original: Box<RawValue>,
                }
                Ok(Json(HistoricalView {
                    compatibility: "modèle 0.x, non comparable",
                    original: raw,
                })
                .into_response())
            }
            Some(CURRENT) => {
                validate_v2(&export)?;
                Ok(Json(raw).into_response())
            }
            Some(LOCAL) => read_local_transient(&raw, export),
            _ => Err(Problem::input(
                "schema_version",
                "version d’export inconnue",
            )),
        }
    })
    .await
}

fn read_local_transient(raw: &RawValue, mut export: Value) -> Result<Response> {
    // Check the six envelope keys (including duplicates) on the original JSON.
    // Only the envelope changes. Preserve all decimal tokens of the trajectory.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Local<'a> {
        #[serde(rename = "schema_version")]
        _version: String,
        kind: String,
        network_id: String,
        network_sha256: String,
        #[serde(borrow)]
        replay: &'a RawValue,
        #[serde(borrow)]
        result: &'a RawValue,
    }
    let local: Local<'_> = serde_json::from_str(raw.get())
        .map_err(|error| Problem::input("request", error.to_string()))?;
    if local.kind != "transient" {
        return Err(Problem::input("kind", "résultat transitoire attendu"));
    }
    if local.network_id.trim().is_empty() {
        return Err(Problem::input("network_id", "identifiant de réseau vide"));
    }
    if local.replay.get() != "null" {
        return Err(Problem::input("replay", "rejeu non applicable au transitoire"));
    }
    let stamped = export["result"]["model_stamp"]["network_sha256"].as_str();
    if stamped != Some(local.network_sha256.as_str())
        || local.network_sha256.bytes().any(|b| b.is_ascii_uppercase())
    {
        return Err(Problem::input(
            "network_sha256",
            "empreinte du réseau incompatible avec le résultat",
        ));
    }
    let fields = export.as_object_mut().expect("checked local envelope");
    fields.remove("network_sha256");
    fields.remove("replay");
    export["schema_version"] = CURRENT.into();
    validate_v2(&export)?;
    Ok(Json(Export {
        schema_version: CURRENT,
        kind: &local.kind,
        network_id: &local.network_id,
        result: local.result,
    })
    .into_response())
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
    ModelStamp::deserialize(&result["model_stamp"])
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
        (Some("calibration"), Some("completed")) => {
            require(result, "estimates", Value::is_array)?;
        }
        (Some("calibration"), Some("not_converged" | "ill_posed")) => {
            if result.get("estimates").is_some() {
                return Err(Problem::input(
                    "estimates",
                    "un calage non abouti ne publie pas d’estimations",
                ));
            }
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
