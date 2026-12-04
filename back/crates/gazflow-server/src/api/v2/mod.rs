//! HTTP contract for the typed solver, independent of the legacy active network.

use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use gazflow_io::v2::{ImportError, gaslib::Nomination};
use serde::Serialize;
use tokio::sync::Semaphore;

mod archive;
mod network;
mod steady;

use network::NetworkDocument;
use steady::Run;

type Result<T> = std::result::Result<T, Problem>;

struct Runtime {
    data_dir: Arc<PathBuf>,
    datasets: BTreeSet<String>,
    simulation_slots: Arc<Semaphore>,
    next_run: AtomicU64,
    catalog: RwLock<Catalog>,
}

#[derive(Default)]
struct Catalog {
    networks: HashMap<String, Arc<NetworkDocument>>,
    nominations: HashMap<(String, String), Nomination>,
    runs: HashMap<String, Arc<Run>>,
}

type State = Arc<Runtime>;

pub(super) fn router(
    data_dir: Arc<PathBuf>,
    datasets: Vec<String>,
    simulation_slots: Arc<Semaphore>,
) -> Router {
    let runtime = Arc::new(Runtime {
        data_dir,
        datasets: datasets.into_iter().collect(),
        simulation_slots,
        next_run: AtomicU64::new(1),
        catalog: RwLock::new(Catalog::default()),
    });
    Router::new()
        .route("/simulate/steady", post(steady::simulate))
        .route(
            "/networks/{network_id}",
            get(network::read).put(network::replace),
        )
        .route(
            "/networks/import",
            post(network::import).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route("/runs/{run_id}/export", get(archive::download))
        .route("/exports/read", post(archive::read))
        .with_state(runtime)
}

impl Runtime {
    fn run_id(&self) -> String {
        format!("steady-{}", self.next_run.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Debug)]
struct Problem {
    status: StatusCode,
    body: InputError,
}

#[derive(Debug, Serialize)]
struct InputError {
    field: String,
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    object: Option<String>,
}

impl Problem {
    fn new(status: StatusCode, field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            status,
            body: InputError {
                field: field.into(),
                reason: reason.into(),
                object: None,
            },
        }
    }

    fn input(field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, field, reason)
    }

    fn not_found(field: &str, id: &str) -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            field,
            format!("identifiant inconnu {id}"),
        )
    }

    fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(%error, "échec de la route v2");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "server",
            "erreur interne du serveur",
        )
    }

    fn with_object(mut self, object: String) -> Self {
        self.body.object = (!object.is_empty()).then_some(object);
        self
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

impl From<JsonRejection> for Problem {
    fn from(error: JsonRejection) -> Self {
        Self::input("request", error.body_text())
    }
}

impl From<gazflow_core::network::NetworkError> for Problem {
    fn from(error: gazflow_core::network::NetworkError) -> Self {
        Self::input(error.field, error.message).with_object(error.object)
    }
}

impl From<ImportError> for Problem {
    fn from(error: ImportError) -> Self {
        Self::input(error.field, error.message).with_object(error.object)
    }
}

async fn blocking<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(Problem::internal)?
}
