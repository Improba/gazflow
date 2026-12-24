//! Bounded, synchronous HTTP study. No network registration or run archive.
use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use gazflow_study::characteristic_pipe::{Study, simulate_with_limits};
use std::sync::Arc;

use super::{Problem, Result, State, blocking};

const MAX_STEPS: usize = 10_000;
const MAX_CELL_STEPS: usize = 2_000_000;

pub(super) async fn run(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<Study>, JsonRejection>,
) -> Result<Response> {
    let Json(study) = request.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Problem::new(error.status(), "request", "requête supérieure à 256 Kio")
        } else {
            Problem::from(error)
        }
    })?;
    if !(1..=4096).contains(&study.cells) {
        return Err(Problem::input("cells", "de 1 à 4 096 mailles par conduite"));
    }
    if study.pipe.source_pa.len() > 1024 {
        return Err(Problem::input(
            "pipe.source_pa",
            "au plus 1 024 points de consigne",
        ));
    }
    let profiles = study.profile_times_s.len();
    if profiles > 64 || profiles * study.cells > 65_536 {
        return Err(Problem::input(
            "profile_times_s",
            "au plus 64 dates et 65 536 mailles cumulées sur les profils",
        ));
    }
    let limit = MAX_STEPS.min(MAX_CELL_STEPS / study.cells);
    if study.duration_s > study.max_step_s * limit as f64 {
        return Err(Problem::input(
            "budget",
            "trop de pas pour le maillage demandé",
        ));
    }
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        // Keep the slot even if the client disconnects. Serialize the potentially
        // large profile response on this same blocking thread.
        let _permit = permit;
        let result = simulate_with_limits(study, MAX_STEPS, MAX_CELL_STEPS)?;
        Ok(Json(result).into_response())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tokio::sync::Semaphore;
    use tower::ServiceExt;

    #[tokio::test]
    async fn request_waits_for_the_shared_simulation_slot() {
        let dir = tempfile::tempdir().unwrap();
        // Open but temporarily exhausted. A closed semaphore would give HTTP 503.
        let slots = Arc::new(Semaphore::new(0));
        let router = super::super::router(
            Arc::new(dir.path().into()),
            vec![],
            Arc::clone(&slots),
            crate::store::ScenarioRepo::open(None).unwrap(),
            false,
            super::super::StudyLimits::default(),
        );
        let body = include_str!(
            "../../../../../../docs/science/validation/transient/ondes/suivi/etude.json"
        );
        let req = Request::post("/studies/characteristic-pipe")
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap();
        let response = router.oneshot(req);
        tokio::pin!(response);
        // No scheduling point for the background queue before this first poll.
        assert!(futures_util::poll!(&mut response).is_pending());
        slots.add_permits(1);
        assert!(
            slots.try_acquire().is_err(),
            "pending request must reserve the permit"
        );
        let resolved = tokio::time::timeout(std::time::Duration::from_secs(10), response)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(resolved.status(), StatusCode::OK);
    }
}
