use std::sync::Arc;

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::{
    calibration::{
        self, CalibrationError, CalibrationOptions, CalibrationStatus, Measurement, OperatingPoint,
        Parameter, ParameterQuantity,
    },
    result::{EosEvaluation, ModelStamp},
};
use serde::Deserialize;
use serde_json::json;

use super::{
    Problem, Result, State,
    archive::Run,
    blocking,
    network::fingerprint,
    steady::{Study, StudyInput, UNITS},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CalibrationRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    measurements: Vec<Measurement>,
    operating_points: Vec<OperatingPoint>,
    parameters: Vec<ParameterInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParameterInput {
    id: Option<String>,
    pipe_ids: Vec<String>,
    quantity: ParameterQuantity,
    lower: f64,
    upper: f64,
    initial: f64,
}

pub(super) async fn run(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<CalibrationRequest>, JsonRejection>,
) -> Result<Response> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let parameters: Vec<_> = request
        .parameters
        .into_iter()
        .enumerate()
        .map(|(index, input)| Parameter {
            id: input
                .id
                .unwrap_or_else(|| format!("parameter-{}", index + 1)),
            pipe_ids: input.pipe_ids,
            quantity: input.quantity,
            lower: input.lower,
            upper: input.upper,
            initial: input.initial,
        })
        .collect();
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
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            document.network_sha256.clone(),
            fingerprint(&(
                &request.operating_points,
                &request.measurements,
                &parameters,
                study.eos,
                study.temperature,
                study.composition,
            ))?,
            EosEvaluation::Direct,
        )
        .map_err(|error| Problem::input(format!("solver_options.{}", error.0), error.to_string()))?;
        let eos = study.engine()?;
        let config = study.config(eos.as_ref());
        let options = CalibrationOptions {
            model_options: study.model,
            solver_options: study.solver,
            ..CalibrationOptions::default()
        };
        let run_id = state.run_id("calibration");
        let body = match calibration::calibrate(
            &document.network, &parameters, &request.operating_points, &request.measurements, &config, &options,
        ) {
            Ok(fit) => {
                let rejected_rows: Vec<_> = fit.rejected.iter().map(|row| json!({
                    "index": row.row - 1, "object_id": row.object_id, "time": row.time, "reason": row.reason
                })).collect();
                let mut body = json!({
                    "run_id": run_id, "units": UNITS, "model_stamp": stamp,
                    "status": fit.status, "covariance": fit.covariance,
                    "condition_number": fit.condition_number, "identifiability": fit.identifiability,
                    "statistics": {"pressure": fit.pressure_statistics, "flow": fit.flow_statistics},
                    "rank": fit.rank, "objective": fit.objective,
                    "iterations": fit.iterations, "warnings": fit.warnings, "residuals": fit.residuals,
                    "snapshots": fit.snapshots, "rejected_rows": rejected_rows
                });
                if fit.status == CalibrationStatus::Completed {
                    body["estimates"] = json!(fit.estimates);
                } else {
                    body["last_iterate"] = json!(fit.last_iterate);
                    body["reason"] = json!(fit.warnings.first().map_or("échec de la calibration", String::as_str));
                }
                body
            }
            Err(error @ (CalibrationError::Input(_) | CalibrationError::UnsupportedDerivative(_))) => {
                return Err(Problem::input("calibration", error.to_string()));
            }
            Err(CalibrationError::Numerical(reason)) => json!({
                "run_id": run_id, "units": UNITS, "model_stamp": stamp,
                "status": "not_converged", "reason": reason, "rejected_rows": []
            }),
        };
        state
            .publish(Run::study(request.network_id, run_id, "calibration", body))
            .map(IntoResponse::into_response)
    }).await
}
