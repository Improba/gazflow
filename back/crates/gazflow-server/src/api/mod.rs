//! HTTP routes for GazFlow v2 and the deployment health probe.

use std::{path::PathBuf, sync::Arc};

use axum::{
    Router,
    http::{HeaderValue, header},
    middleware,
    response::Response,
    routing::get,
};
use tokio::sync::Semaphore;
use tower_http::cors::{AllowHeaders, CorsLayer};

use crate::store::ScenarioRepo;

mod access;
mod site;
mod v2;

pub use access::AccessConfig;
pub use site::{for_window, with_interface};
pub use v2::{prepare_job_identity, run_offline};

/// Builds an anonymous router for local studies.
///
/// # Panics
/// If the database requires authentication or its access policy is unreadable.
/// Use [create_service_router] for configurable deployments and fallible startup.
pub fn create_v2_router(
    available_datasets: Vec<String>,
    data_dir: PathBuf,
    max_concurrent_simulations: usize,
    repository: ScenarioRepo,
) -> Router {
    create_service_router(
        available_datasets,
        data_dir,
        max_concurrent_simulations,
        repository,
        None,
    )
    .expect("le mode local exige une base sans protection")
}

/// Checks the persistent access policy before starting any queue worker or HTTP route.
/// A zero budget suspends both new studies and pending queue claims.
pub fn create_service_router(
    available_datasets: Vec<String>,
    data_dir: PathBuf,
    max_concurrent_simulations: usize,
    repository: ScenarioRepo,
    access: Option<AccessConfig>,
) -> anyhow::Result<Router> {
    repository.configure_access(access.is_some())?;
    let simulation_slots = Arc::new(Semaphore::new(max_concurrent_simulations));
    if max_concurrent_simulations == 0 {
        simulation_slots.close();
    }
    let v2 = v2::router(
        Arc::new(data_dir),
        available_datasets,
        simulation_slots,
        repository.clone(),
        access.is_some(),
    );
    let v2 = match access {
        Some(config) => access::protect(v2, config, repository),
        None => v2,
    };
    Ok(Router::new()
        .route("/api/health", get(health))
        .nest("/api/v2", v2)
        .layer(middleware::map_response(no_store))
        // Browsers require an explicit Authorization name even with wildcard CORS headers.
        .layer(CorsLayer::permissive().allow_headers(AllowHeaders::mirror_request())))
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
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
