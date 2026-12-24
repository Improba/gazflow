use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::{
    network::SimulationConditions,
    result::{Solution, SolveError},
    steady::SteadyResult,
};
use gazflow_study::PreparedSteady;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use super::{Problem, Published, Result, State, archive::Run, blocking};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SteadyRequest {
    network_id: String,
    conditions: SimulationConditions,
    #[serde(flatten)]
    study: StudyInput,
}

pub(super) use gazflow_study::{Study, StudyInput};

#[derive(Serialize)]
pub(super) struct SteadyResponse {
    pub(super) run_id: String,
    units: Units,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Outcome {
    Converged(Box<Solution<SteadyResult>>),
    Diagnosed(SolveError),
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct Units {
    pressure: &'static str,
    pressure_basis: &'static str,
    mass_flow: &'static str,
    normal_volume_flow: &'static str,
    temperature: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    energy_flow: Option<&'static str>,
}

pub(super) const ENERGY_UNITS: Units = Units {
    energy_flow: Some("W"),
    ..UNITS
};

pub(super) const UNITS: Units = Units {
    pressure: "Pa",
    pressure_basis: "absolute",
    mass_flow: "kg/s",
    normal_volume_flow: "m3/s",
    temperature: "K",
    energy_flow: None,
};

pub(super) async fn simulate(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<SteadyRequest>, JsonRejection>,
) -> Result<Response> {
    compute(state, request, IntoResponse::into_response).await
}

/// Solve and publish, then pass the published result to `finish` on the
/// blocking thread.
pub(super) async fn compute<T: Send + 'static>(
    state: State,
    request: std::result::Result<Json<SteadyRequest>, JsonRejection>,
    finish: impl FnOnce(Published) -> T + Send + 'static,
) -> Result<T> {
    let Json(request) = request?;
    if request.network_id.is_empty() {
        return Err(Problem::input("network_id", "identifiant vide"));
    }
    let max_cell_length_m = request.study.max_cell_length_m();
    let study = PreparedSteady::prepare(request.study, request.conditions)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        state
            .limits
            .check_mesh(&document.network, max_cell_length_m)?;
        let simulation = study.run(&document.network)?;
        state
            .publish(Run::steady(
                request.network_id,
                SteadyResponse::new(state.run_id("steady"), simulation),
            ))
            .map(finish)
    })
    .await
}

impl SteadyResponse {
    pub(super) fn new(
        run_id: String,
        result: std::result::Result<Solution<SteadyResult>, SolveError>,
    ) -> Self {
        let units = if result
            .as_ref()
            .is_ok_and(|value| value.stamp().model_options().quality)
        {
            ENERGY_UNITS
        } else {
            UNITS
        };
        Self {
            run_id,
            units,
            outcome: match result {
                Ok(solution) => Outcome::Converged(Box::new(solution)),
                Err(diagnostic) => Outcome::Diagnosed(diagnostic),
            },
        }
    }
}
