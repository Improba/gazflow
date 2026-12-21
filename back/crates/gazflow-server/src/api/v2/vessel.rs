//! Two thermal hypotheses for one isolated vessel, outside the network catalogue.
use super::{Problem, Result, State, blocking};
use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use gazflow_study::vessel::Study;
use std::sync::Arc;

pub(super) async fn run(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<Study>, JsonRejection>,
) -> Result<Response> {
    let Json(study) = request.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Problem::new(error.status(), "request", "requête supérieure à 16 Kio")
        } else {
            Problem::from(error)
        }
    })?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        Ok(Json(study.compare()?).into_response())
    })
    .await
}
