//! Portable input archives for transient studies.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read, Write},
    sync::{Arc, OnceLock},
    time::Duration,
};

use axum::{
    Json,
    body::Bytes,
    extract::{
        Path, State as RouteState,
        rejection::{BytesRejection, JsonRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gazflow_core::{network::Network, options::PipeStorage, result::Fingerprint};
use gazflow_study::{PreparedTransient, TransientInput};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, DeserializeOwned, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use time::{Date, Month, OffsetDateTime, Time};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    MAX_UPLOAD_BYTES, Problem, Published, Result, Runtime, State,
    archive::{Run, RunResult},
    blocking,
    network::NetworkDocument,
    transient::{self, StudySnapshot, TransientRequest},
};
use crate::store::V2RunRecord;

mod reading;
mod validation;

use reading::*;
pub(super) use validation::valid_origin;
use validation::*;

const VERSION: &str = "gazflow-study/v1";
const ZIP: &str = "application/zip";
const MANIFEST: &str = "manifest.json";
const PIECES: [&str; 5] = [
    "network.json",
    "scenario.json",
    "engine.json",
    "calendar.json",
    "publication.json",
];
const ENTRY_COUNT: usize = PIECES.len() + 1;
pub(super) const MATCH_BODY_BYTES: usize = 2 * 1024 * 1024;
const MATCH_ARCHIVE_BYTES: usize = 8 * 1024 * 1024;
const MAX_MATCH_CANDIDATES: usize = 3;
// One full day at five-minute intervals, including the initial state.
const MAX_MATCH_INSTANTS: usize = 289;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: String,
    sha256: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    units: Map<String, Value>,
    start_utc: String,
    source: String,
    request: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Engine {
    #[serde(deserialize_with = "Option::deserialize")]
    revision: Option<String>,
    cargo_lock_sha256: String,
    features: Vec<String>,
    profile: String,
    #[serde(deserialize_with = "Option::deserialize")]
    binary_sha256: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SolverStatus {
    Converged,
    NotConverged,
    IllPosed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Calendar {
    output_times_s: Vec<f64>,
    accepted_times_s: Vec<f64>,
    status: SolverStatus,
    #[serde(
        default,
        deserialize_with = "non_null_reason",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OutputMode {
    AllSteps,
    Requested,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PublicationStatus {
    Complete,
    Failed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    output_mode: OutputMode,
    status: PublicationStatus,
    times_s: Vec<f64>,
    #[serde(
        default,
        deserialize_with = "non_null_reason",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<String>,
}

struct ReplayStudy {
    network: Network,
    scenario: Scenario,
    calendar: Calendar,
    publication: Publication,
}

impl Runtime {
    /// Read the original replay snapshot on demand, without adding it to the shared catalog.
    pub(super) fn persisted_replay_network(
        &self,
        id: &str,
    ) -> Result<Option<Arc<NetworkDocument>>> {
        if !id
            .strip_prefix("replay-network-")
            .is_some_and(|suffix| lowercase_hex(suffix, 32))
        {
            return Ok(None);
        }
        let Some((archive, expected_hash)) = self
            .repository
            .v2_replayed_network_archive(id)
            .map_err(Problem::internal)?
        else {
            return Ok(None);
        };
        let study = read_archive(&archive).map_err(|error| Problem::internal(error.body.reason))?;
        let document = NetworkDocument::new(id.to_owned(), study.network)
            .map_err(|error| Problem::internal(error.body.reason))?;
        if expected_hash.as_deref() != Some(document.network_sha256.as_str()) {
            return Err(Problem::internal(
                "empreinte du réseau persisté incompatible avec le calcul associé",
            ));
        }
        Ok(Some(Arc::new(document)))
    }

    pub(super) fn publish_transient(
        &self,
        run: Run,
        snapshot: StudySnapshot,
    ) -> Result<Published> {
        self.persist_study(run, snapshot, None)
    }

    fn persist_study(
        &self,
        run: Run,
        snapshot: StudySnapshot,
        original: Option<Scenario>,
    ) -> Result<Published> {
        let RunResult::Study(mut result) = run.result else {
            return Err(Problem::internal("résultat transitoire attendu"));
        };
        if let Some(scenario) = &original {
            result["calendar_origin"] = json!({
                "start_utc": scenario.start_utc,
                "source": scenario.source,
            });
        } else if let Some(origin) = &snapshot.calendar_origin {
            result["calendar_origin"] = json!(origin);
        }
        let archive = build_archive(snapshot, &result, original)?;
        let mut record = V2RunRecord {
            id: run.id,
            network_id: run.network_id,
            study_kind: run.kind.to_owned(),
            result_json: serde_json::to_string(&result).map_err(Problem::internal)?,
        };
        self.repository
            .insert_v2_study(&record, &archive)
            .map_err(Problem::internal)?;
        Ok(Published {
            value: result,
            body: std::mem::take(&mut record.result_json),
        })
    }
}

pub(super) async fn download(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
) -> Result<Response> {
    let archive = blocking(move || {
        state
            .repository
            .v2_study_archive(&run_id)
            .map_err(Problem::internal)?
            .ok_or_else(|| {
                Problem::new(
                    StatusCode::NOT_FOUND,
                    "run_id",
                    format!("aucun dossier d’étude disponible pour {run_id}"),
                )
            })
    })
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, ZIP),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"gazflow-study.zip\"",
            ),
        ],
        archive,
    )
        .into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StudyMatch {
    expected_network_sha256: Fingerprint,
    candidates: Vec<Value>,
}

/// Compare candidates with the effective request in an existing archive.
/// Preparation resolves defaults but it never integrates or persists a run.
pub(super) async fn match_study(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
    payload: std::result::Result<Json<StudyMatch>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(StudyMatch {
        expected_network_sha256,
        candidates,
    }) = payload?;
    if !(1..=MAX_MATCH_CANDIDATES).contains(&candidates.len()) {
        return Err(Problem::input("candidates", "une à trois requêtes sont attendues"));
    }
    let unavailable = || {
        Problem::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "study",
            "aucun créneau de préparation disponible",
        )
    };
    let slot = tokio::time::timeout(
        Duration::from_secs(2),
        Arc::clone(&state.simulation_slots).acquire_owned(),
    )
    .await
    .map_err(|_| unavailable())?
    .map_err(|_| unavailable())?;
    blocking(move || {
        let _slot = slot;
        let record = state
            .repository
            .v2_study_match_archive(&run_id, MATCH_ARCHIVE_BYTES, MAX_UPLOAD_BYTES)
            .map_err(Problem::internal)?
            .ok_or_else(|| Problem::not_found("run_id", &run_id))?;
        let archive = record.archive.ok_or_else(match_size_limit)?;
        let study = read_archive_limited(&archive, MATCH_ARCHIVE_BYTES)?;
        let mut archived = study.scenario.request;
        let is_steady = archived
            .get("initial")
            .and_then(|initial| initial["method"].as_str())
            == Some("steady");
        if study.network.nodes.len() > 135 || study.network.elements.len() > 512
            || duration(&archived).map_err(Problem::internal)? > 86_400.0
            || !is_steady
        {
            return Err(Problem::input(
                "study",
                "le dossier dépasse le périmètre de la comparaison des journées",
            ));
        }
        let document = NetworkDocument::new(run_id, study.network)?;
        if record.network_sha256.as_deref() != Some(document.network_sha256.as_str()) {
            return Err(Problem::internal("révision du réseau incompatible avec le calcul associé"));
        }
        if document.network_sha256 != expected_network_sha256 {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "expected_network_sha256",
                "la révision du fichier de journées diffère du dossier",
            ));
        }
        let network = document.network;
        archived.insert("output_mode".into(), json!(study.publication.output_mode));
        let times = study.calendar.output_times_s;
        let mut matches = Vec::new();
        for (index, candidate) in candidates.into_iter().enumerate() {
            let valid_horizon = candidate["duration_s"]
                .as_f64()
                .is_some_and(|duration| duration > 0.0 && duration <= 86_400.0);
            if candidate["initial"]["method"] != "steady"
                || !valid_horizon
            {
                return Err(Problem::input(
                    "candidates",
                    "reconstruction stationnaire et durée de 24 h au plus requises",
                ));
            }
            let candidate: TransientInput = decode("candidates", candidate)?;
            let incompatible = |_| {
                Problem::input(
                    "candidates",
                    format!("requête {} incompatible avec le réseau archivé", index + 1),
                )
            };
            if candidate.hydraulic_instant_count(&network).map_err(incompatible)? > MAX_MATCH_INSTANTS {
                return Err(Problem::input(
                    "candidates",
                    format!(
                        "requête {} limitée à {MAX_MATCH_INSTANTS} instants hydrauliques distincts, origine comprise",
                        index + 1,
                    ),
                ));
            }
            let prepared = PreparedTransient::prepare(Arc::clone(&network), candidate)
                .map_err(incompatible)?;
            let Value::Object(mut effective) =
                serde_json::to_value(prepared.input()).map_err(Problem::internal)?
            else {
                return Err(Problem::internal("objet de requête transitoire attendu"));
            };
            // The archived request names its storage law: so must the candidate.
            explicit_pipe_storage(&mut effective, PipeStorage::default())?;
            if take_output_times(&mut effective)? == times && effective == archived {
                matches.push(index);
            }
        }
        Ok(Json(json!({"network_sha256": expected_network_sha256, "matches": matches})))
    })
    .await
}

pub(super) async fn replay(
    RouteState(state): RouteState<State>,
    headers: HeaderMap,
    body: std::result::Result<Bytes, BytesRejection>,
) -> Result<Response> {
    let media = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next());
    if !media.is_some_and(|media| media.trim().eq_ignore_ascii_case(ZIP)) {
        return Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "request",
            "le rejeu attend application/zip",
        ));
    }
    let bytes = body.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            size_limit()
        } else {
            Problem::input("request", error.body_text())
        }
    })?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let mut study = read_archive(&bytes)?;
        let network_id = state.run_id("replay-network");
        let document = Arc::new(NetworkDocument::new(network_id.clone(), study.network)?);
        let mut request = std::mem::take(&mut study.scenario.request);
        request.insert("network_id".into(), json!(network_id));
        request.insert("delivery".into(), json!("batch"));
        request.insert("output_mode".into(), json!(study.publication.output_mode));
        request.insert(
            "output_times_s".into(),
            json!(study.calendar.output_times_s),
        );
        let request: TransientRequest = decode("scenario.json.request", Value::Object(request))?;
        let (run, snapshot) = transient::replay(&state, Arc::clone(&document), request)?;
        let location = HeaderValue::from_str(&format!("/api/v2/runs/{}/export", run.id))
            .map_err(Problem::internal)?;
        let mut catalog = state.catalog.write().map_err(Problem::internal)?;
        let published = state.persist_study(run, snapshot, Some(study.scenario))?;
        catalog.remember_replay(network_id, document);
        Ok(([(header::LOCATION, location)], published).into_response())
    })
    .await
}

fn build_archive(
    snapshot: StudySnapshot,
    result: &Value,
    original: Option<Scenario>,
) -> Result<Vec<u8>> {
    let StudySnapshot {
        network,
        request,
        calendar_origin,
        accepted_times_s,
        solver_status,
        solver_reason,
    } = snapshot;
    let Value::Object(mut request) = request else {
        return Err(Problem::internal("objet de requête transitoire attendu"));
    };
    let output_mode = take_field(&mut request, "output_mode")?;
    let output_times_s = take_output_times(&mut request)?;
    let calendar = Calendar {
        output_times_s,
        accepted_times_s,
        status: serde_json::from_value(json!(solver_status)).map_err(Problem::internal)?,
        reason: solver_reason,
    };
    // The ordinary serialization omits the default law: the archive always names it.
    explicit_pipe_storage(&mut request, PipeStorage::default())?;
    let duration = duration(&request).map_err(Problem::internal)?;
    let times_s = result
        .get("accepted_steps")
        .and_then(Value::as_array)
        .ok_or_else(|| Problem::internal("pas publiés absents"))?
        .iter()
        .map(|step| {
            step.get("time_s")
                .and_then(Value::as_f64)
                .ok_or_else(|| Problem::internal("instant publié absent"))
        })
        .collect::<Result<Vec<_>>>()?;
    let incomplete = times_s.len() < expected_publication(&calendar, duration, output_mode).len();
    let publication = Publication {
        output_mode,
        status: if incomplete {
            PublicationStatus::Failed
        } else {
            PublicationStatus::Complete
        },
        reason: incomplete
            .then(|| {
                result
                    .get("reason")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .flatten(),
        times_s,
    };
    let scenario = match original {
        Some(scenario) => Scenario {
            request,
            ..scenario
        },
        None => {
            let (start_utc, source) = calendar_origin
                .map(|origin| (origin.start_utc, origin.source))
                .unwrap_or_else(|| {
                    (
                        current_origin(),
                        "Requête transitoire v2 à temps relatif. Origine UTC fixée à la publication."
                            .to_owned(),
                    )
                });
            Scenario { units: units(), start_utc, source, request }
        }
    };
    validate_scenario(&scenario).map_err(Problem::internal)?;
    validate_calendar(&calendar, &publication, duration).map_err(Problem::internal)?;
    let pieces = [
        encode(&network)?,
        encode(&scenario)?,
        encode(engine())?,
        encode(&calendar)?,
        encode(&publication)?,
    ];
    let sha256 = PIECES
        .iter()
        .zip(&pieces)
        .map(|(&name, value)| (name.to_owned(), digest(value)))
        .collect();
    let manifest = encode(&Manifest {
        schema_version: VERSION.to_owned(),
        sha256,
    })?;
    if pieces.iter().map(Vec::len).sum::<usize>() + manifest.len() > MAX_UPLOAD_BYTES {
        return Err(size_limit());
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, value) in [(MANIFEST, manifest)]
        .into_iter()
        .chain(PIECES.into_iter().zip(pieces))
    {
        writer
            .start_file(name, options)
            .map_err(Problem::internal)?;
        writer.write_all(&value).map_err(Problem::internal)?;
    }
    let archive = writer.finish().map_err(Problem::internal)?.into_inner();
    if archive.len() > MAX_UPLOAD_BYTES {
        return Err(size_limit());
    }
    Ok(archive)
}

/// The study calendar contains step ends only. HTTP also accepts the initial instant.
fn take_output_times(request: &mut Map<String, Value>) -> Result<Vec<f64>> {
    let mut times: Vec<f64> = take_field(request, "output_times_s")?;
    times.retain(|time| *time != 0.0);
    Ok(times)
}

fn take_field<T: DeserializeOwned>(request: &mut Map<String, Value>, field: &str) -> Result<T> {
    let value = request.remove(field).ok_or_else(|| {
        Problem::internal(format!("champ {field} absent du scénario transitoire"))
    })?;
    serde_json::from_value(value).map_err(Problem::internal)
}

/// Gives `model_options.pipe_storage` its explicit value in a scenario request, `absent` when
/// the request omits it. An archive written before the thermal relaxation became the default
/// omits the isothermal law, the only one it left out; a request serialized since then omits
/// the default law.
fn explicit_pipe_storage(request: &mut Map<String, Value>, absent: PipeStorage) -> Result<()> {
    if let Some(Value::Object(options)) = request.get_mut("model_options")
        && !options.contains_key("pipe_storage")
    {
        options.insert(
            "pipe_storage".into(),
            serde_json::to_value(absent).map_err(Problem::internal)?,
        );
    }
    Ok(())
}

fn digest(bytes: &[u8]) -> String {
    Fingerprint::from_bytes(bytes).as_str().to_owned()
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(Problem::internal)
}

fn size_limit() -> Problem {
    Problem::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "study",
        "le dossier dépasse la limite de 64 Mio en ZIP ou après décompression",
    )
}

fn match_size_limit() -> Problem {
    Problem::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "study",
        "dossier ou résultat trop volumineux pour vérifier les journées",
    )
}

pub(super) fn binary_digest() -> Option<&'static str> {
    engine().binary_sha256.as_deref()
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine {
        revision: match env!("GAZFLOW_BUILD_REVISION") {
            "" => None,
            revision => Some(revision.to_owned()),
        },
        cargo_lock_sha256: digest(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../Cargo.lock"
        ))),
        features: if cfg!(feature = "nlp-ipopt") {
            vec!["nlp-ipopt".to_owned()]
        } else {
            Vec::new()
        },
        profile: env!("GAZFLOW_BUILD_PROFILE").to_owned(),
        binary_sha256: executable_digest().ok(),
    })
}

fn executable_digest() -> std::io::Result<String> {
    let begin = std::time::Instant::now();
    // On Linux this opens the running image even if the path used to start it
    // has since been replaced by a deployment.
    let path = if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        std::env::current_exe()?
    };
    let mut file = File::open(path)?;
    let mut hashing = Sha256::new();
    let mut buffer = [0; 32 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            let fingerprint = format!("{:x}", hashing.finalize());
            tracing::debug!(target: "gazflow_admission", "engine-identity-us {} {fingerprint}",
                begin.elapsed().as_micros());
            return Ok(fingerprint);
        }
        hashing.update(&buffer[..read]);
    }
}

fn current_origin() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

fn units() -> Map<String, Value> {
    [
        ("pressure", json!("Pa_abs")),
        ("mass_flow", json!("kg/s")),
        ("temperature", json!("K")),
        ("length", json!("m")),
        ("time", json!("s")),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value))
    .collect()
}

fn non_null_reason<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}
