//! HTTP contract for the typed GazFlow solver.

use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{Arc, RwLock},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use gazflow_io::v2::ImportError;
use serde::Serialize;
use tokio::sync::Semaphore;

mod access;
mod archive;
mod calibration;
mod characteristic_pipe;
mod network;
#[cfg(feature = "nlp-ipopt")]
mod nova;
mod offline;
mod reservoir;
mod steady;
mod study_archive;
mod transient;
mod tube;
mod vessel;

use crate::store::{ScenarioRepo, V2RunRecord};
use archive::Run;
use network::NetworkDocument;
pub use offline::run_offline;

type Result<T> = std::result::Result<T, Problem>;
const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024;

struct Runtime {
    data_dir: Arc<PathBuf>,
    datasets: BTreeSet<String>,
    simulation_slots: Arc<Semaphore>,
    catalog: RwLock<Catalog>,
    queue_started: std::sync::OnceLock<()>,
    repository: ScenarioRepo,
    transient_streams: RwLock<HashMap<String, Arc<transient::stream::LiveRun>>>,
    #[cfg(feature = "nlp-ipopt")]
    nova_engine: gazflow_study::nova::NovaEngine,
}

#[derive(Default)]
struct Catalog {
    networks: HashMap<String, Arc<NetworkDocument>>,
}

type State = Arc<Runtime>;

/// Compute the identity shared by study archives and durable jobs before serving HTTP.
/// An unavailable identity continues to prevent durable job admission.
pub fn prepare_job_identity() -> bool {
    study_archive::binary_digest().is_some()
}

fn runtime(
    data_dir: Arc<PathBuf>,
    datasets: Vec<String>,
    simulation_slots: Arc<Semaphore>,
    repository: ScenarioRepo,
) -> State {
    Arc::new(Runtime {
        data_dir,
        datasets: datasets.into_iter().collect(),
        simulation_slots,
        catalog: RwLock::new(Catalog::default()),
        queue_started: std::sync::OnceLock::new(),
        repository,
        transient_streams: RwLock::default(),
        #[cfg(feature = "nlp-ipopt")]
        nova_engine: gazflow_study::nova::NovaEngine::default(),
    })
}

pub(super) fn router(
    data_dir: Arc<PathBuf>,
    datasets: Vec<String>,
    simulation_slots: Arc<Semaphore>,
    repository: ScenarioRepo,
    protected: bool,
) -> Router {
    let runtime = runtime(data_dir, datasets, simulation_slots, repository);
    let router = Router::new()
        .route("/jobs", post(transient::queue::submit))
        .route(
            "/studies/replay",
            post(study_archive::replay).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        )
        .route(
            "/runs/{run_id}/study/match",
            post(study_archive::match_study).layer(DefaultBodyLimit::max(study_archive::MATCH_BODY_BYTES)),
        )
        .route("/studies/reservoir", post(reservoir::run))
        .route(
            "/studies/vessel",
            post(vessel::run).layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route(
            "/studies/tube",
            post(tube::run).layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route(
            "/studies/characteristic-pipe",
            post(characteristic_pipe::run).layer(DefaultBodyLimit::max(256 * 1024)),
        )
        .route("/simulate/steady", post(steady::simulate))
        .route("/simulate/transient", post(transient::simulate))
        .route("/calibrate", post(calibration::run));
    #[cfg(feature = "nlp-ipopt")]
    let router = router
        .route("/nova/validate", post(nova::validate))
        .route("/nova/capacity", post(nova::estimate_capacity))
        .route("/nova/compare", post(nova::compare))
        .route("/studies/n-1", post(nova::outages::run));
    // Only the calculation routes above are suspended. The outer access
    // middleware still authenticates and audits refusals before this layer.
    let router = if runtime.simulation_slots.is_closed() {
        router.route_layer(axum::middleware::from_fn(cpu_unavailable))
    } else {
        transient::queue::start(&runtime);
        router
    };
    #[cfg(not(feature = "nlp-ipopt"))]
    let router = router
        .route("/nova/validate", post(ipopt_unavailable))
        .route("/nova/capacity", post(ipopt_unavailable))
        .route("/nova/compare", post(ipopt_unavailable))
        .route("/studies/n-1", post(ipopt_unavailable));
    let router = router
        .route("/jobs/{id}", get(transient::queue::status))
        .route("/jobs/{id}/cancel", post(transient::queue::cancel))
        .route("/jobs/{id}/blocks", get(transient::queue::blocks))
        .route("/networks", get(network::list))
        .route(
            "/networks/{network_id}/tables",
            post(network::export_tables),
        )
        .route("/runs/{run_id}/stream", get(transient::stream::open))
        .route(
            "/networks/{network_id}",
            get(network::read).put(network::replace),
        )
        .route(
            "/networks/import",
            post(network::import).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        )
        .route("/networks/{network_id}/revisions", get(network::revisions))
        .route(
            "/networks/{network_id}/revisions/{revision_id}",
            get(network::revision),
        )
        .route("/runs", get(archive::list))
        .route("/runs/{run_id}/export", get(archive::download))
        .route("/runs/{run_id}/study", get(study_archive::download))
        .route(
            "/exports/read",
            post(archive::read).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        );
    access::routes(router, protected).with_state(runtime)
}

async fn cpu_unavailable(_: axum::extract::Request, _: axum::middleware::Next) -> Problem {
    Problem::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "cpu_budget",
        "calcul suspendu, vérifier la réservation CPU du serveur",
    )
}

#[cfg(not(feature = "nlp-ipopt"))]
async fn ipopt_unavailable() -> Problem {
    gazflow_study::StudyError::IpoptUnavailable.into()
}

impl Runtime {
    fn run_id(&self, kind: &str) -> String {
        format!("{kind}-{:032x}", rand::random::<u128>())
    }

    fn publish(&self, run: Run) -> Result<Json<serde_json::Value>> {
        let response = match run.result {
            archive::RunResult::Steady(steady) => {
                serde_json::to_value(steady).map_err(Problem::internal)?
            }
            archive::RunResult::Study(value) => value,
        };
        let result_json = serde_json::to_string(&response).map_err(Problem::internal)?;
        self.repository
            .insert_v2_run(&V2RunRecord {
                id: run.id,
                network_id: run.network_id,
                study_kind: run.kind.to_owned(),
                result_json,
            })
            .map_err(Problem::internal)?;
        Ok(Json(response))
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

impl From<gazflow_study::StudyError> for Problem {
    fn from(error: gazflow_study::StudyError) -> Self {
        match error {
            gazflow_study::StudyError::Input {
                field,
                reason,
                object,
            } => Self::input(field, reason).with_object(object.unwrap_or_default()),
            gazflow_study::StudyError::NotFound { field, id } => Self::not_found(&field, &id),
            gazflow_study::StudyError::IpoptUnavailable => Self::new(
                StatusCode::NOT_IMPLEMENTED,
                "solver_options",
                "cette route exige un serveur compilé avec nlp-ipopt",
            ),
            gazflow_study::StudyError::Internal(why) => Self::internal(why),
        }
    }
}
