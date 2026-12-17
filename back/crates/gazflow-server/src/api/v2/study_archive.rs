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
use gazflow_core::{network::Network, result::Fingerprint};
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
    MAX_UPLOAD_BYTES, Problem, Result, Runtime, State,
    archive::{Run, RunResult},
    blocking,
    network::NetworkDocument,
    transient::{self, StudySnapshot, TransientRequest},
};
use crate::store::V2RunRecord;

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
    ) -> Result<Json<Value>> {
        self.persist_study(run, snapshot, None)
    }

    fn persist_study(
        &self,
        run: Run,
        snapshot: StudySnapshot,
        original: Option<Scenario>,
    ) -> Result<Json<Value>> {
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
        let result_json = serde_json::to_string(&result).map_err(Problem::internal)?;
        self.repository
            .insert_v2_study(
                &V2RunRecord {
                    id: run.id,
                    network_id: run.network_id,
                    study_kind: run.kind.to_owned(),
                    result_json,
                },
                &archive,
            )
            .map_err(Problem::internal)?;
        Ok(Json(result))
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
        archived.insert("output_times_s".into(), json!(study.calendar.output_times_s));
        let archived = Value::Object(archived);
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
            if serde_json::to_value(prepared.input()).map_err(Problem::internal)? == archived {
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
        catalog.networks.insert(network_id, document);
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
    let mut output_times_s: Vec<f64> = take_field(&mut request, "output_times_s")?;
    // V2 also accepts an explicit zero, which is already the initial condition.
    output_times_s.retain(|time| *time != 0.0);
    let calendar = Calendar {
        output_times_s,
        accepted_times_s,
        status: serde_json::from_value(json!(solver_status)).map_err(Problem::internal)?,
        reason: solver_reason,
    };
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

fn take_field<T: DeserializeOwned>(request: &mut Map<String, Value>, field: &str) -> Result<T> {
    let value = request.remove(field).ok_or_else(|| {
        Problem::internal(format!("champ {field} absent du scénario transitoire"))
    })?;
    serde_json::from_value(value).map_err(Problem::internal)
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

fn duration(request: &Map<String, Value>) -> std::result::Result<f64, &'static str> {
    request
        .get("duration_s")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or("durée strictement positive attendue")
}

fn validate_scenario(scenario: &Scenario) -> std::result::Result<(), &'static str> {
    if scenario.units != units() {
        return Err("unités SI et pression absolue requises");
    }
    if !valid_origin(&scenario.start_utc) || scenario.source.trim().is_empty() {
        return Err("origine UTC ou source du scénario invalide");
    }
    let request = &scenario.request;
    for field in [
        "network_id",
        "delivery",
        "output_times_s",
        "output_mode",
        "preset",
        "calendar_origin",
    ] {
        if request.contains_key(field) {
            return Err("option de transport ou préréglage dans le scénario");
        }
    }
    if ![
        "model_options",
        "solver_options",
        "initial",
        "boundary_profiles",
    ]
    .iter()
    .all(|field| request.get(*field).is_some_and(Value::is_object))
        || !request
            .get("closure")
            .and_then(|closure| closure.get("max_cell_length_m"))
            .and_then(Value::as_f64)
            .is_some_and(|value| value.is_finite() && value > 0.0)
    {
        return Err("entrées explicites et maillage résolu requis");
    }
    duration(request)?;
    Ok(())
}

pub(super) fn valid_origin(origin: &str) -> bool {
    if origin.len() != 20
        || !origin.is_ascii()
        || &origin[4..5] != "-"
        || &origin[7..8] != "-"
        || &origin[10..11] != "T"
        || &origin[13..14] != ":"
        || &origin[16..17] != ":"
        || !origin.ends_with('Z')
    {
        return false;
    }
    let number = |from, to| {
        let field: &str = &origin[from..to];
        field
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| field.parse::<u16>().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        number(0, 4),
        number(5, 7),
        number(8, 10),
        number(11, 13),
        number(14, 16),
        number(17, 19),
    ) else {
        return false;
    };
    let Ok(month) = Month::try_from(month as u8) else {
        return false;
    };
    year > 0
        && Date::from_calendar_date(i32::from(year), month, day as u8).is_ok()
        && Time::from_hms(hour as u8, minute as u8, second as u8).is_ok()
}

fn validate_engine(engine: &Engine) -> Result<()> {
    let optional_hex = |value: &Option<String>, len| {
        value
            .as_deref()
            .is_none_or(|value| lowercase_hex(value, len))
    };
    let features: BTreeSet<_> = engine.features.iter().collect();
    if !optional_hex(&engine.revision, 40)
        || !lowercase_hex(&engine.cargo_lock_sha256, 64)
        || !optional_hex(&engine.binary_sha256, 64)
        || engine.profile.is_empty()
        || features.len() != engine.features.len()
        || engine.features.iter().any(String::is_empty)
    {
        return Err(Problem::input("engine.json", "provenance moteur invalide"));
    }
    Ok(())
}

fn lowercase_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn validate_calendar(
    calendar: &Calendar,
    publication: &Publication,
    duration: f64,
) -> std::result::Result<(), &'static str> {
    for times in [&calendar.output_times_s, &calendar.accepted_times_s] {
        if times
            .iter()
            .any(|time| !(time.is_finite() && 0.0 < *time && *time <= duration))
            || times.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("instants strictement croissants dans l’horizon requis");
        }
    }
    let end = calendar.accepted_times_s.last().copied().unwrap_or(0.0);
    if calendar.status == SolverStatus::Converged && end != duration {
        return Err("horizon incomplet pour un calcul convergé");
    }
    if !valid_reason(calendar.status != SolverStatus::Converged, &calendar.reason) {
        return Err("motif du calcul incompatible avec son statut");
    }
    for &forced in calendar
        .output_times_s
        .iter()
        .take_while(|time| **time <= end)
    {
        if !includes_time(&calendar.accepted_times_s, forced) {
            return Err("fin de pas imposée absente du calendrier intégré");
        }
    }
    let failed = publication.status == PublicationStatus::Failed;
    let expected = expected_publication(calendar, duration, publication.output_mode);
    let valid_times = if failed {
        publication.times_s.len() < expected.len() && expected.starts_with(&publication.times_s)
    } else {
        publication.times_s == expected
    };
    if !valid_times || !valid_reason(failed, &publication.reason) {
        return Err("publication incompatible avec le calendrier intégré");
    }
    Ok(())
}

fn valid_reason(failed: bool, reason: &Option<String>) -> bool {
    match reason {
        Some(reason) => failed && !reason.trim().is_empty(),
        None => !failed,
    }
}

fn non_null_reason<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

fn includes_time(times: &[f64], time: f64) -> bool {
    times
        .binary_search_by(|probe| probe.total_cmp(&time))
        .is_ok()
}

fn expected_publication(calendar: &Calendar, duration: f64, mode: OutputMode) -> Vec<f64> {
    calendar
        .accepted_times_s
        .iter()
        .copied()
        .filter(|&time| {
            mode == OutputMode::AllSteps
                || time == duration
                || includes_time(&calendar.output_times_s, time)
        })
        .collect()
}

fn read_archive(bytes: &[u8]) -> Result<ReplayStudy> {
    read_archive_limited(bytes, MAX_UPLOAD_BYTES)
}

fn read_archive_limited(bytes: &[u8], limit: usize) -> Result<ReplayStudy> {
    let mut pieces = unzip(bytes, limit)?;
    let manifest: Manifest = parse_piece(MANIFEST, &pieces.remove(MANIFEST).expect("fixed names"))?;
    if manifest.schema_version != VERSION {
        return Err(Problem::input(
            "schema_version",
            "version de dossier inconnue",
        ));
    }
    if manifest.sha256.len() != PIECES.len() {
        return Err(Problem::input(
            MANIFEST,
            "empreintes des cinq pièces requises",
        ));
    }
    for (name, value) in &pieces {
        if manifest
            .sha256
            .get(name)
            .is_none_or(|expected| *expected != digest(value))
        {
            return Err(Problem::input(name, "empreinte SHA-256 incorrecte"));
        }
    }
    let network: Network = parse_piece(PIECES[0], &pieces[PIECES[0]])?;
    let scenario: Scenario = parse_piece(PIECES[1], &pieces[PIECES[1]])?;
    validate_scenario(&scenario).map_err(|why| Problem::input(PIECES[1], why))?;
    let engine: Engine = parse_piece(PIECES[2], &pieces[PIECES[2]])?;
    validate_engine(&engine)?;
    let calendar: Calendar = parse_piece(PIECES[3], &pieces[PIECES[3]])?;
    let publication: Publication = parse_piece(PIECES[4], &pieces[PIECES[4]])?;
    let duration = duration(&scenario.request).map_err(|why| Problem::input(PIECES[1], why))?;
    validate_calendar(&calendar, &publication, duration)
        .map_err(|why| Problem::input("calendar.json / publication.json", why))?;
    Ok(ReplayStudy {
        network,
        scenario,
        calendar,
        publication,
    })
}

fn unzip(bytes: &[u8], limit: usize) -> Result<BTreeMap<String, Vec<u8>>> {
    let over_limit: fn() -> Problem = if limit == MAX_UPLOAD_BYTES {
        size_limit
    } else {
        match_size_limit
    };
    if bytes.len() > limit {
        return Err(over_limit());
    }
    check_zip_directory(bytes)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|why| Problem::input("study", why.to_string()))?;
    if archive.len() != ENTRY_COUNT {
        return Err(Problem::input(
            "study",
            "six noms de fichiers distincts requis",
        ));
    }
    let mut pieces = BTreeMap::new();
    let mut remaining = limit as u64;
    for index in 0..ENTRY_COUNT {
        let mut file = archive
            .by_index(index)
            .map_err(|why| Problem::input("study", why.to_string()))?;
        let name = file.name().to_owned();
        if (name != MANIFEST && !PIECES.contains(&name.as_str()))
            || file.name_raw() != name.as_bytes()
            || !file.is_file()
            || !matches!(
                file.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(Problem::input("study", "pièce ZIP non autorisée"));
        }
        let declared = file.size();
        if declared > remaining {
            return Err(over_limit());
        }
        let mut value = Vec::new();
        (&mut file)
            .take(remaining + 1)
            .read_to_end(&mut value)
            .map_err(|why| Problem::input(&name, why.to_string()))?;
        let actual = value.len() as u64;
        if actual > remaining {
            return Err(over_limit());
        }
        if actual != declared {
            return Err(Problem::input(&name, "taille de pièce ZIP incohérente"));
        }
        remaining -= actual;
        pieces.insert(name, value);
    }
    Ok(pieces)
}

// The ZIP reader indexes the directory by name. Check its physical entry
// count before opening it so duplicate names cannot disappear in that index.
fn check_zip_directory(bytes: &[u8]) -> Result<()> {
    const END_SIZE: usize = 22;
    const HEADER_SIZE: usize = 46;
    let invalid = || Problem::input("study", "répertoire ZIP32 invalide ou incompatible");
    let search_from = bytes.len().saturating_sub(END_SIZE + usize::from(u16::MAX));
    let (relative, end) = bytes[search_from..]
        .windows(END_SIZE)
        .enumerate()
        .rev()
        .find(|&(index, end)| {
            end.starts_with(b"PK\x05\x06")
                && search_from + index + END_SIZE + le16(&end[20..22]) == bytes.len()
        })
        .ok_or_else(invalid)?;
    if end[4..8] != [0; 4] || le16(&end[8..10]) != ENTRY_COUNT || le16(&end[10..12]) != ENTRY_COUNT
    {
        return Err(invalid());
    }
    let directory_end = search_from + relative;
    let offset = le32(&end[16..20]);
    if offset.checked_add(le32(&end[12..16])) != Some(directory_end) {
        return Err(invalid());
    }
    let mut directory = &bytes[offset..directory_end];
    for _ in 0..ENTRY_COUNT {
        let entry = directory.get(..HEADER_SIZE).ok_or_else(invalid)?;
        if !entry.starts_with(b"PK\x01\x02") {
            return Err(invalid());
        }
        let entry_size =
            HEADER_SIZE + le16(&entry[28..30]) + le16(&entry[30..32]) + le16(&entry[32..34]);
        directory = directory.get(entry_size..).ok_or_else(invalid)?;
    }
    if !directory.is_empty() {
        return Err(invalid());
    }
    Ok(())
}

fn le16(bytes: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn le32(bytes: &[u8]) -> usize {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
}

fn decode<T: DeserializeOwned>(field: &str, value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|why| Problem::input(field, why.to_string()))
}

fn parse_piece<T: DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<T> {
    let UniqueJson(value) =
        serde_json::from_slice(bytes).map_err(|why| Problem::input(name, why.to_string()))?;
    decode(name, value)
}

struct UniqueJson(Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct JsonVisitor;

        impl<'de> Visitor<'de> for JsonVisitor {
            type Value = UniqueJson;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("JSON sans clé répétée")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Map::new();
                while let Some((key, UniqueJson(value))) = map.next_entry::<String, UniqueJson>()? {
                    if values.insert(key.clone(), value).is_some() {
                        return Err(de::Error::custom(format!("clé en double : {key}")));
                    }
                }
                Ok(UniqueJson(Value::Object(values)))
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(UniqueJson(value)) = seq.next_element()? {
                    values.push(value);
                }
                Ok(UniqueJson(Value::Array(values)))
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Bool(value)))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> std::result::Result<Self::Value, E> {
                serde_json::Number::from_f64(value)
                    .map(|number| UniqueJson(Value::Number(number)))
                    .ok_or_else(|| E::custom("nombre non fini"))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_unit<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Null))
            }
        }

        deserializer.deserialize_any(JsonVisitor)
    }
}
