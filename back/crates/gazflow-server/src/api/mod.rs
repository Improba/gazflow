//! HTTP routes for GazFlow v2 and the deployment health probe.

use std::{path::PathBuf, sync::Arc};

use axum::{Router, routing::get};
use tokio::sync::Semaphore;
use tower_http::cors::CorsLayer;

use crate::store::ScenarioRepo;

mod v2;

/// Builds the production API. The unversioned health probe is shared with existing deployments.
pub fn create_v2_router(
    available_datasets: Vec<String>,
    data_dir: PathBuf,
    max_concurrent_simulations: usize,
    repository: ScenarioRepo,
) -> Router {
    let simulation_slots = Arc::new(Semaphore::new(max_concurrent_simulations.max(1)));
    Router::new()
        .route("/api/health", get(health))
        .nest(
            "/api/v2",
            v2::router(
                Arc::new(data_dir),
                available_datasets,
                simulation_slots,
                repository,
            ),
        )
        .layer(CorsLayer::permissive())
}

/// Limits the number of simultaneous solver requests served by this process.
pub fn max_concurrent_simulations_from_env() -> usize {
    std::env::var("GAZFLOW_MAX_CONCURRENT_SIMULATIONS")
        .ok()
        .and_then(|raw| raw.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(2)
}

async fn health() -> &'static str {
    "ok"
}
