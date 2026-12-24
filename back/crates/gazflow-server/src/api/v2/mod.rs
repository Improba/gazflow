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
    routing::{MethodRouter, get, post, put},
};
use gazflow_io::v2::ImportError;
use serde::Serialize;
use tokio::sync::Semaphore;

mod access;
mod archive;
mod calibration;
mod characteristic_pipe;
mod limits;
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
pub use limits::StudyLimits;
use network::NetworkDocument;
pub use offline::run_offline;

type Result<T> = std::result::Result<T, Problem>;
const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024;
/// Body limit of network revisions and calculation requests. One GasLib-4197
/// revision sent by the editor weighs about 2.2 Mio, above axum's default 2 Mio.
const MAX_STUDY_BYTES: usize = 32 * 1024 * 1024;

struct Runtime {
    data_dir: Arc<PathBuf>,
    datasets: BTreeSet<String>,
    simulation_slots: Arc<Semaphore>,
    catalog: RwLock<Catalog>,
    queue_started: std::sync::OnceLock<()>,
    repository: ScenarioRepo,
    transient_streams: RwLock<HashMap<String, Arc<transient::stream::LiveRun>>>,
    limits: StudyLimits,
    #[cfg(feature = "nlp-ipopt")]
    nova_engine: gazflow_study::nova::NovaEngine,
}

/// Networks kept in memory: installed datasets (bounded by the data folder)
/// and the most recent replay networks.
#[derive(Default)]
struct Catalog {
    networks: HashMap<String, Arc<NetworkDocument>>,
    replays: std::collections::VecDeque<String>,
}

/// Replay networks kept in memory. An evicted one is read again from its
/// persisted study ([Runtime::persisted_replay_network]), without loss.
const MAX_CACHED_REPLAYS: usize = 32;

impl Catalog {
    /// Adds a replay network and evicts the oldest beyond [MAX_CACHED_REPLAYS].
    fn remember_replay(&mut self, id: String, document: Arc<NetworkDocument>) {
        if self.networks.insert(id.clone(), document).is_none() {
            self.replays.push_back(id);
        }
        while self.replays.len() > MAX_CACHED_REPLAYS {
            if let Some(oldest) = self.replays.pop_front() {
                self.networks.remove(&oldest);
            }
        }
    }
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
    limits: StudyLimits,
) -> State {
    Arc::new(Runtime {
        data_dir,
        datasets: datasets.into_iter().collect(),
        simulation_slots,
        catalog: RwLock::new(Catalog::default()),
        queue_started: std::sync::OnceLock::new(),
        repository,
        transient_streams: RwLock::default(),
        limits,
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
    limits: StudyLimits,
) -> Router {
    let runtime = runtime(data_dir, datasets, simulation_slots, repository, limits);
    let router = Router::new()
        .route("/jobs", limited(post(transient::queue::submit), MAX_STUDY_BYTES))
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
        .route(
            "/simulate/steady",
            limited(post(steady::simulate), MAX_STUDY_BYTES),
        )
        .route(
            "/simulate/transient",
            limited(post(transient::simulate), MAX_STUDY_BYTES),
        )
        .route(
            "/calibrate",
            limited(post(calibration::run), MAX_STUDY_BYTES),
        );
    #[cfg(feature = "nlp-ipopt")]
    let router = router
        .route(
            "/nova/validate",
            limited(post(nova::validate), MAX_STUDY_BYTES),
        )
        .route(
            "/nova/capacity",
            limited(post(nova::estimate_capacity), MAX_STUDY_BYTES),
        )
        .route(
            "/nova/compare",
            limited(post(nova::compare), MAX_STUDY_BYTES),
        )
        .route(
            "/studies/n-1",
            limited(post(nova::outages::run), MAX_STUDY_BYTES),
        );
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
            get(network::read).merge(limited(put(network::replace), MAX_STUDY_BYTES)),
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
    access::routes(router, protected)
        .layer(axum::middleware::map_response(structured_rejection))
        .with_state(runtime)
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

    fn publish(&self, run: Run) -> Result<Published> {
        let value = match run.result {
            archive::RunResult::Steady(steady) => {
                serde_json::to_value(steady).map_err(Problem::internal)?
            }
            archive::RunResult::Study(value) => value,
        };
        let result_json = serde_json::to_string(&value).map_err(Problem::internal)?;
        let mut record = V2RunRecord {
            id: run.id,
            network_id: run.network_id,
            study_kind: run.kind.to_owned(),
            result_json,
        };
        self.repository
            .insert_v2_run(&record)
            .map_err(Problem::internal)?;
        Ok(Published {
            value,
            body: std::mem::take(&mut record.result_json),
        })
    }
}

/// A published result and the exact JSON text stored for it.
///
/// The response sends the stored bytes, which `Json(value)` would only
/// reproduce by serializing the result again on a Tokio worker. Convert it
/// with [IntoResponse::into_response] inside the blocking task, so that a large
/// result is neither serialized nor freed on the event loop.
pub(super) struct Published {
    pub(super) value: serde_json::Value,
    body: String,
}

impl IntoResponse for Published {
    fn into_response(self) -> Response {
        let Self { value, body } = self;
        drop(value);
        (
            [(
                axum::http::header::CONTENT_TYPE,
                axum::http::HeaderValue::from_static("application/json"),
            )],
            body,
        )
            .into_response()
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
    /// French and structured. The serde detail (path and cause) is kept after
    /// the prefix, without axum's English sentence.
    fn from(error: JsonRejection) -> Self {
        let text = error.body_text();
        let detail = text.split_once(": ").map_or(text.as_str(), |(_, detail)| detail);
        match &error {
            JsonRejection::JsonDataError(_) => {
                Self::input("request", format!("JSON invalide : {detail}"))
            }
            JsonRejection::JsonSyntaxError(_) => {
                Self::input("request", format!("JSON mal formé : {detail}"))
            }
            JsonRejection::MissingJsonContentType(_) => Self::input(
                "request",
                "en-tête Content-Type: application/json attendu",
            ),
            _ if error.status() == StatusCode::PAYLOAD_TOO_LARGE => too_large(None),
            _ => Self::input("request", format!("lecture de la requête impossible : {text}")),
        }
    }
}

/// Size of a request body, in French binary units.
fn mebibytes(bytes: u64) -> String {
    let value = bytes as f64 / (1024.0 * 1024.0);
    if value < 0.1 {
        format!("{} Kio", bytes.div_ceil(1024))
    } else if value.fract() == 0.0 {
        format!("{value} Mio")
    } else {
        format!("{value:.1} Mio").replace('.', ",")
    }
}

fn too_large(limit: Option<(u64, usize)>) -> Problem {
    Problem::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "request",
        match limit {
            Some((length, limit)) => format!(
                "requête de {} au-delà de la limite de {} de cette route",
                mebibytes(length),
                mebibytes(limit as u64)
            ),
            None => "requête au-delà de la taille admise par cette route".to_owned(),
        },
    )
}

/// Body limit of a route. A declared `Content-Length` above it is refused
/// before reading, with the limit in the message. A chunked body is cut by
/// [DefaultBodyLimit] and reported by the extractor.
fn limited(route: MethodRouter<State>, bytes: usize) -> MethodRouter<State> {
    route
        .layer(DefaultBodyLimit::max(bytes))
        .layer(axum::middleware::from_fn_with_state(bytes, declared_length))
}

async fn declared_length(
    axum::extract::State(limit): axum::extract::State<usize>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let declared = request
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    match declared {
        Some(length) if length > limit as u64 => too_large(Some((length, limit))).into_response(),
        _ => next.run(request).await,
    }
}

/// Puts the plain-text rejections of axum extractors (path, query, body size,
/// WebSocket handshake) in the structured format of the other errors.
async fn structured_rejection(response: Response) -> Response {
    let status = response.status();
    let plain = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/plain"));
    if !plain || !status.is_client_error() {
        return response;
    }
    if status == StatusCode::PAYLOAD_TOO_LARGE {
        return too_large(None).into_response();
    }
    let text = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    Problem::new(status, "request", format!("requête refusée : {}", text.trim())).into_response()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn document(id: &str) -> Arc<NetworkDocument> {
        let network = serde_json::from_value(serde_json::json!({
            "nodes": [
                {"id": "a", "kind": "entry", "elevation_m": 0.0,
                 "pressure_bounds_pa_abs": {"min": 1e5, "max": 1e7}},
                {"id": "b", "kind": "exit", "elevation_m": 0.0,
                 "pressure_bounds_pa_abs": {"min": 1e5, "max": 1e7}}
            ],
            "edges": [
                {"id": "p", "kind": "pipe", "from": "a", "to": "b", "length_m": 1000.0,
                 "diameter_m": 0.5, "roughness_m": 1e-5, "pressure_max_pa_abs": 1e7}
            ]
        }))
        .unwrap();
        Arc::new(NetworkDocument::new(id.to_owned(), network).unwrap())
    }

    #[test]
    fn only_the_most_recent_replay_networks_stay_in_memory() {
        let mut catalog = Catalog::default();
        catalog
            .networks
            .insert("GasLib-11".to_owned(), document("GasLib-11"));
        for index in 0..MAX_CACHED_REPLAYS + 5 {
            let id = format!("replay-network-{index}");
            catalog.remember_replay(id.clone(), document(&id));
        }
        assert_eq!(catalog.networks.len(), MAX_CACHED_REPLAYS + 1);
        assert!(catalog.networks.contains_key("GasLib-11"));
        assert!(!catalog.networks.contains_key("replay-network-4"));
        assert!(catalog.networks.contains_key("replay-network-5"));
        assert_eq!(catalog.replays.len(), MAX_CACHED_REPLAYS);
    }

    #[test]
    fn rejections_are_french_and_sizes_readable() {
        assert_eq!(mebibytes(2 * 1024 * 1024), "2 Mio");
        assert_eq!(mebibytes(2_260_485), "2,2 Mio");
        assert_eq!(mebibytes(16 * 1024), "16 Kio");
    }
}
