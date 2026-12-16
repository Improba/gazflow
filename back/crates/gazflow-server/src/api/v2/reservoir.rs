use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
};
use gazflow_core::reservoir::ReservoirRun;
use gazflow_study::ReservoirStudy;
use std::sync::Arc;

use super::{Problem, Result, State, blocking};

pub(super) async fn run(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<ReservoirStudy>, JsonRejection>,
) -> Result<Json<ReservoirRun>> {
    let Json(study) = request?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        Ok(Json(study.run()?))
    })
    .await
}
