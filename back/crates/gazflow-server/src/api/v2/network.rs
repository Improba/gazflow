use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Json,
    extract::{Multipart, Path as RoutePath, Query, State as RouteState, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
};
use gazflow_core::{
    network::{Network, SimulationConditions},
    result::Fingerprint,
    units::Pressure,
};
use gazflow_io::v2::{
    cartography::{self, AppliedValue, Format, Mapping},
    gaslib::{self, FlowDensities, Nomination, ReadOptions},
    tables,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Problem, Result, Runtime, State, blocking};
use crate::store::{NetworkRevision, NetworkRevisionData, NetworkSnapshot};

mod pressure_provenance;

#[derive(Clone, Serialize)]
pub(super) struct NetworkDocument {
    pub network_id: String,
    pub network_sha256: Fingerprint,
    pub network: Arc<Network>,
    // Set only at catalogue load. Revisions, imports and replays never inherit it.
    #[serde(skip)]
    local_catalog: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReplaceRequest {
    base_sha256: Fingerprint,
    network: Network,
}

#[derive(Serialize)]
pub(super) struct ImportReceipt {
    document: NetworkDocument,
    applied: Vec<AppliedValue>,
    nomination_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conditions: Option<SimulationConditions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    table_report: Option<tables::ImportReport>,
}

impl NetworkDocument {
    pub(super) fn new(network_id: String, network: Network) -> Result<Self> {
        network.validate()?;
        let network_sha256 = fingerprint(&network)?;
        Ok(Self {
            network_id,
            network_sha256,
            network: Arc::new(network),
            local_catalog: false,
        })
    }

    fn stored(network_id: String, data: &NetworkRevisionData) -> Result<Self> {
        let network = serde_json::from_str(&data.network_json).map_err(Problem::internal)?;
        let document = Self::new(network_id, network)
            .map_err(|problem| Problem::internal(format!("{problem:?}")))?;
        if document.network_sha256.as_str() != data.revision.network_sha256 {
            return Err(Problem::internal("empreinte de révision SQLite incohérente"));
        }
        Ok(document)
    }
}

pub(super) fn fingerprint(value: &impl Serialize) -> Result<Fingerprint> {
    serde_json::to_vec(value)
        .map(|bytes| Fingerprint::from_bytes(&bytes))
        .map_err(Problem::internal)
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct StoredNomination {
    pub nomination: Nomination,
    pub densities: FlowDensities,
}

#[derive(Serialize)]
pub(super) struct NetworkCatalog {
    networks: Vec<NetworkInfo>,
}

#[derive(Serialize)]
struct NetworkInfo {
    id: String,
    tier: NetworkTier,
    node_count: usize,
    recommended_demo: bool,
    local_catalog: bool,
    local_nomination_sha256: BTreeMap<String, Fingerprint>,
    nomination_ids: Vec<String>,
}

// Public catalog labels only. The solver uses explicitly requested options.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum NetworkTier {
    Demo,
    Standard,
    Large,
    XLarge,
}

impl NetworkTier {
    fn for_network(id: &str, nodes: usize) -> Self {
        match (id, nodes) {
            ("GasLib-11", _) | (_, 0..=50) => Self::Demo,
            (_, 51..=199) => Self::Standard,
            (_, 200..=2000) => Self::Large,
            _ => Self::XLarge,
        }
    }
}

impl Runtime {
    pub(super) fn network(&self, id: &str) -> Result<Arc<NetworkDocument>> {
        if let Some(data) = self.repository.network_head(id).map_err(Problem::internal)? {
            return Ok(Arc::new(NetworkDocument::stored(id.to_owned(), &data)?));
        }
        self.unversioned_network(id)
    }

    fn unversioned_network(&self, id: &str) -> Result<Arc<NetworkDocument>> {
        if let Some(network) = self
            .catalog
            .read()
            .map_err(Problem::internal)?
            .networks
            .get(id)
        {
            return Ok(Arc::clone(network));
        }
        // Only installed dataset IDs can resolve a filesystem path. Replay IDs may
        // resolve through their persisted study and never become filesystem paths.
        if !self.datasets.contains(id) {
            return self
                .persisted_replay_network(id)?
                .ok_or_else(|| Problem::not_found("network_id", id));
        }
        let net = self.data_dir.join(format!("{id}.net"));
        if !net.try_exists().map_err(Problem::internal)? {
            return Err(Problem::not_found("network_id", id));
        }
        let cs = self.data_dir.join(format!("{id}.cs"));
        let cs = cs
            .try_exists()
            .map_err(Problem::internal)?
            .then_some(cs.as_path());
        let typed = gaslib::load_network(&net, cs)?;
        let mut document = NetworkDocument::new(
            id.to_owned(),
            typed.to_mass_flow_network(&FlowDensities::default())?,
        )?;
        document.local_catalog = true;
        let mut catalog = self.catalog.write().map_err(Problem::internal)?;
        Ok(Arc::clone(
            catalog.networks.entry(id.to_owned()).or_insert(Arc::new(document)),
        ))
    }
}

const DEMO_NOMINATIONS: [(&str, &str); 2] = [
    (
        "nomination_jour",
        include_str!("../../../../../../front/src/fixtures/gaslib11/nomination-jour.scn"),
    ),
    (
        "nomination_pointe",
        include_str!("../../../../../../front/src/fixtures/gaslib11/nomination-pointe.scn"),
    ),
];

fn demo_nomination(document: &NetworkDocument, xml: &str) -> Result<StoredNomination> {
    let nomination = gaslib::parse_nomination_with_options(xml, ReadOptions::benchmark())?;
    nomination.validate_network(&document.network)?;
    Ok(StoredNomination {
        nomination,
        densities: FlowDensities::default(),
    })
}

impl Runtime {
    fn installed_nomination(&self, document: &NetworkDocument) -> Result<Option<StoredNomination>> {
        let network_id = &document.network_id;
        if !self.datasets.contains(network_id) {
            return Ok(None);
        }
        let path = self.data_dir.join(format!("{network_id}.scn"));
        if !path.try_exists().map_err(Problem::internal)? {
            return Ok(None);
        }
        Ok(Some(StoredNomination {
            nomination: gaslib::load_nomination(&path, &document.network)?,
            densities: FlowDensities::default(),
        }))
    }

    #[cfg(feature = "nlp-ipopt")]
    pub(super) fn nomination(
        &self,
        document: &NetworkDocument,
        id: &str,
    ) -> Result<StoredNomination> {
        if let Some(record) = self
            .repository
            .network_nomination(&document.network_id, id)
            .map_err(Problem::internal)?
        {
            let record: StoredNomination = serde_json::from_str(&record).map_err(Problem::internal)?;
            record.nomination.validate_network(&document.network)?;
            return Ok(record);
        }
        if document.network_id == "GasLib-11"
            && let Some((_, xml)) = DEMO_NOMINATIONS.iter().find(|(name, _)| *name == id)
        {
            return demo_nomination(document, xml);
        }
        self.installed_nomination(document)?
            .filter(|record| record.nomination.id == id)
            .ok_or_else(|| Problem::not_found("nomination.nomination_id", id))
    }
}

pub(super) async fn list(RouteState(state): RouteState<State>) -> Result<Json<NetworkCatalog>> {
    blocking(move || {
        let mut ids = state.datasets.clone();
        ids.extend(state.repository.network_ids().map_err(Problem::internal)?);
        let catalog = state.catalog.read().map_err(Problem::internal)?;
        ids.extend(catalog.networks.keys().cloned());
        drop(catalog);
        let mut networks = Vec::new();
        for id in ids {
            let document = match state.network(&id) {
                Ok(document) => document,
                Err(error)
                    if matches!(
                        error.status,
                        StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST
                    ) =>
                {
                    tracing::debug!(network_id = id, ?error, "réseau indisponible en v2");
                    continue;
                }
                Err(error) => return Err(error),
            };
            let mut nomination_ids: BTreeSet<_> = state
                .repository
                .network_nomination_ids(&id)
                .map_err(Problem::internal)?
                .into_iter()
                .collect();
            // Preserve the resolver's priority: database, embedded demo, disk.
            // Parse the installed SCN just once, regardless of the catalogue size.
            let mut local_nomination_sha256 = BTreeMap::new();
            if id == "GasLib-11" {
                for (name, xml) in DEMO_NOMINATIONS {
                    if nomination_ids.insert(name.to_owned())
                        && document.local_catalog
                        && let Ok(record) = demo_nomination(&document, xml)
                    {
                        local_nomination_sha256.insert(name.to_owned(), fingerprint(&record)?);
                    }
                }
            }
            match state.installed_nomination(&document) {
                Ok(Some(record)) => {
                    let name = &record.nomination.id;
                    if nomination_ids.insert(name.clone()) && document.local_catalog {
                        local_nomination_sha256.insert(name.clone(), fingerprint(&record)?);
                    }
                }
                Ok(None) => {}
                Err(error) => tracing::debug!(
                    network_id = id,
                    ?error,
                    "nomination installée indisponible en v2"
                ),
            }
            let node_count = document.network.nodes.len();
            networks.push(NetworkInfo {
                tier: NetworkTier::for_network(&id, node_count),
                recommended_demo: matches!(id.as_str(), "GasLib-11" | "GasLib-135"),
                node_count,
                id,
                local_catalog: document.local_catalog,
                local_nomination_sha256,
                nomination_ids: nomination_ids.into_iter().collect(),
            });
        }
        Ok(Json(NetworkCatalog { networks }))
    })
    .await
}

pub(super) async fn read(
    RouteState(state): RouteState<State>,
    RoutePath(id): RoutePath<String>,
) -> Result<Json<NetworkDocument>> {
    blocking(move || Ok(Json((*state.network(&id)?).clone()))).await
}

const MAX_REVISION_ID: i64 = 9_007_199_254_740_991;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RevisionQuery {
    before_revision_id: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct RevisionHistory {
    network_id: String,
    current_revision_id: Option<i64>,
    revisions: Vec<NetworkRevision>,
    next_before_revision_id: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct RevisionView {
    document: NetworkDocument,
    revision: NetworkRevision,
    #[serde(skip_serializing_if = "Option::is_none")]
    import_metadata: Option<serde_json::Value>,
}

pub(super) async fn revisions(
    RouteState(state): RouteState<State>,
    RoutePath(id): RoutePath<String>,
    query: std::result::Result<Query<RevisionQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<RevisionHistory>> {
    let Query(query) = query.map_err(|error| Problem::input("query", error.body_text()))?;
    if query.before_revision_id.is_some_and(|id| !(1..=MAX_REVISION_ID).contains(&id)) {
        return Err(Problem::input("before_revision_id", "identifiant de révision entier compris entre 1 et 9007199254740991 attendu"));
    }
    blocking(move || {
        let page = state.repository.network_revisions(&id, query.before_revision_id)
            .map_err(Problem::internal)?;
        if page.current_revision_id.is_none() {
            // An installed or replayed network can still be read before its first durable edit.
            state.network(&id)?;
        }
        Ok(Json(RevisionHistory {
            network_id: id,
            current_revision_id: page.current_revision_id,
            revisions: page.revisions,
            next_before_revision_id: page.next_before_revision_id,
        }))
    })
    .await
}

pub(super) async fn revision(
    RouteState(state): RouteState<State>,
    RoutePath((id, revision_id)): RoutePath<(String, String)>,
) -> Result<Json<RevisionView>> {
    let revision_id = revision_id.parse::<i64>().ok().filter(|id| (1..=MAX_REVISION_ID).contains(id))
        .ok_or_else(|| Problem::input("revision_id", "identifiant de révision entier compris entre 1 et 9007199254740991 attendu"))?;
    blocking(move || {
        let data = state.repository.network_revision(&id, revision_id).map_err(Problem::internal)?
            .ok_or_else(|| Problem::not_found("revision_id", &revision_id.to_string()))?;
        let document = NetworkDocument::stored(id, &data)?;
        let import_metadata = data.import_metadata.as_deref().map(serde_json::from_str)
            .transpose().map_err(Problem::internal)?;
        Ok(Json(RevisionView { document, revision: data.revision, import_metadata }))
    })
    .await
}

pub(super) async fn replace(
    RouteState(state): RouteState<State>,
    RoutePath(id): RoutePath<String>,
    request: std::result::Result<Json<ReplaceRequest>, JsonRejection>,
) -> Result<Json<NetworkDocument>> {
    let Json(request) = request?;
    blocking(move || {
        let snapshot = state.network(&id)?;
        let document = NetworkDocument::new(id.clone(), request.network)?;
        let saved = state.repository.replace_network(
            &id,
            request.base_sha256.as_str(),
            &NetworkSnapshot {
                sha256: snapshot.network_sha256.as_str(),
                json: &serde_json::to_string(&snapshot.network).map_err(Problem::internal)?,
            },
            &NetworkSnapshot {
                sha256: document.network_sha256.as_str(),
                json: &serde_json::to_string(&document.network).map_err(Problem::internal)?,
            },
        ).map_err(Problem::internal)?;
        if !saved {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "base_sha256",
                "la révision du réseau a changé",
            )
            .with_object(id));
        }
        Ok(Json(document))
    })
    .await
}

pub(super) async fn import(
    RouteState(state): RouteState<State>,
    multipart: std::result::Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Result<(StatusCode, Json<ImportReceipt>)> {
    let mut multipart = multipart.map_err(|error| Problem::input("request", error.to_string()))?;
    let mut parts = HashMap::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| Problem::input("request", error.to_string()))?
    {
        let name = field
            .name()
            .ok_or_else(|| Problem::input("request", "partie multipart sans nom"))?
            .to_owned();
        if parts.contains_key(&name) {
            return Err(Problem::input(name, "partie multipart dupliquée"));
        }
        let bytes = field
            .bytes()
            .await
            .map_err(|error| Problem::input(&name, error.to_string()))?;
        parts.insert(name, bytes.to_vec());
    }
    blocking(move || {
        let format = text(required(&parts, "format")?, "format")?.to_owned();
        let ParsedUpload {
            network,
            applied,
            nomination,
            conditions,
            table_report,
        } = parse_upload(parts)?;
        let mut document = NetworkDocument::new(String::new(), network)?;
        let nomination_ids = nomination.iter().map(|n| n.nomination.id.clone()).collect();
        let nomination_json = nomination.as_ref().map(serde_json::to_string).transpose()
            .map_err(Problem::internal)?;
        let import_metadata = serde_json::to_string(&json!({
            "format": format,
            "applied": applied,
            "nomination_ids": nomination_ids,
            "conditions": conditions,
            "table_report": table_report,
            "nomination": nomination,
        })).map_err(Problem::internal)?;
        document.network_id = state.repository.import_network(
            &NetworkSnapshot {
                sha256: document.network_sha256.as_str(),
                json: &serde_json::to_string(&document.network).map_err(Problem::internal)?,
            },
            &import_metadata,
            nomination.as_ref().zip(nomination_json.as_deref())
                .map(|(record, json)| (record.nomination.id.as_str(), json)),
        ).map_err(Problem::internal)?;
        Ok((
            StatusCode::CREATED,
            Json(ImportReceipt {
                document,
                applied,
                nomination_ids,
                conditions,
                table_report,
            }),
        ))
    })
    .await
}

type Parts = HashMap<String, Vec<u8>>;

fn required<'a>(parts: &'a Parts, field: &str) -> Result<&'a [u8]> {
    parts
        .get(field)
        .map(Vec::as_slice)
        .ok_or_else(|| Problem::input(field, "partie multipart requise"))
}

fn text<'a>(bytes: &'a [u8], field: &str) -> Result<&'a str> {
    let text =
        std::str::from_utf8(bytes).map_err(|error| Problem::input(field, error.to_string()))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn fields(parts: &Parts, allowed: &[&str]) -> Result<()> {
    if let Some(name) = parts.keys().find(|name| !allowed.contains(&name.as_str())) {
        Err(Problem::input(
            name,
            "partie multipart inconnue pour ce format",
        ))
    } else {
        Ok(())
    }
}

struct ParsedUpload {
    network: Network,
    applied: Vec<AppliedValue>,
    nomination: Option<StoredNomination>,
    conditions: Option<SimulationConditions>,
    table_report: Option<tables::ImportReport>,
}

fn parse_upload(parts: Parts) -> Result<ParsedUpload> {
    match text(required(&parts, "format")?, "format")? {
        "gaslib" => {
            fields(
                &parts,
                &[
                    "format",
                    "net",
                    "cs",
                    "scn",
                    "atmosphere_pa_abs",
                    "flow_densities",
                    "inlet_pressure_review",
                ],
            )?;
            let raw = text(required(&parts, "atmosphere_pa_abs")?, "atmosphere_pa_abs")?;
            let value = raw
                .parse::<f64>()
                .map_err(|error| Problem::input("atmosphere_pa_abs", error.to_string()))?;
            let pressure = Pressure::from_pascals(value)
                .map_err(|error| Problem::input("atmosphere_pa_abs", error.to_string()))?;
            let options = ReadOptions {
                gauge_atmosphere: pressure,
            };
            let net = text(required(&parts, "net")?, "net")?;
            let cs = parts.get("cs").map(|bytes| text(bytes, "cs")).transpose()?;
            let mut applied = vec![AppliedValue {
                object: "network".to_owned(),
                field: "atmosphere_pa_abs".to_owned(),
                source: "request",
                value: json!(value),
            }];
            let typed = if let Some(review) = parts.get("inlet_pressure_review") {
                let review: gaslib::InletPressureReview = serde_json::from_slice(review)
                    .map_err(|error| Problem::input("inlet_pressure_review", error.to_string()))?;
                let original = std::str::from_utf8(required(&parts, "net")?)
                    .map_err(|error| Problem::input("net", error.to_string()))?;
                let (network, reviewed) =
                    gaslib::parse_network_with_pressure_review(original, cs, options, &review)?;
                applied.push(AppliedValue {
                    object: "network".into(),
                    field: "inlet_pressure_review".into(),
                    source: "review",
                    value: serde_json::to_value(&review).map_err(Problem::internal)?,
                });
                for row in reviewed {
                    applied.push(AppliedValue {
                        object: row.object.clone(),
                        field: "pressureInMin".into(),
                        source: "review",
                        value: serde_json::to_value(row).map_err(Problem::internal)?,
                    });
                }
                network
            } else {
                gaslib::parse_network_with_options(net, cs, options)?
            };
            let nomination = if let Some(scn) = parts.get("scn") {
                let nomination = gaslib::parse_nomination_with_options(text(scn, "scn")?, options)?;
                nomination.validate_network(&typed.network)?;
                Some(nomination)
            } else {
                None
            };
            let densities = match parts.get("flow_densities") {
                Some(bytes) => {
                    let densities: FlowDensities = serde_json::from_slice(bytes)
                        .map_err(|error| Problem::input("flow_densities", error.to_string()))?;
                    if densities
                        .common_kg_m3
                        .iter()
                        .chain(densities.by_id_kg_m3.values())
                        .any(|value| !value.is_finite() || *value <= 0.0)
                    {
                        return Err(Problem::input(
                            "flow_densities",
                            "les densités requises sont finies et positives",
                        ));
                    }
                    if let Some(id) = densities
                        .by_id_kg_m3
                        .keys()
                        .find(|id| !typed.declared_flow_bounds.contains_key(*id))
                    {
                        return Err(Problem::input(
                            "flow_densities.by_id_kg_m3",
                            "aucune borne de débit à convertir",
                        )
                        .with_object(id.clone()));
                    }
                    applied.push(AppliedValue {
                        object: "network".to_owned(),
                        field: "flow_densities".to_owned(),
                        source: "request",
                        value: serde_json::to_value(&densities).map_err(Problem::internal)?,
                    });
                    densities
                }
                None => FlowDensities::default(),
            };
            Ok(ParsedUpload {
                network: typed.to_mass_flow_network(&densities)?,
                applied,
                nomination: nomination.map(|nomination| StoredNomination {
                    nomination,
                    densities,
                }),
                conditions: None,
                table_report: None,
            })
        }
        "tables" => {
            let directory = tempfile::tempdir().map_err(Problem::internal)?;
            for (name, data) in &parts {
                if name == "format" || name == pressure_provenance::FILE {
                    continue;
                }
                // Never use client filenames. Accept only exact field names from the importer.
                if !tables::is_table_file(name) {
                    return Err(Problem::input(name, "table inconnue"));
                }
                fs::write(directory.path().join(name), data).map_err(Problem::internal)?;
            }
            let imported = tables::import_dir(directory.path()).map_err(|error| {
                Problem::input(format!("{}:{}", error.file, error.line), error.to_string())
            })?;
            let applied = pressure_provenance::read(&parts, &imported.network)?;
            Ok(ParsedUpload {
                network: imported.network,
                applied,
                nomination: None,
                conditions: imported.has_case.then_some(imported.conditions),
                table_report: Some(imported.report),
            })
        }
        "cartography" => {
            fields(&parts, &["format", "mapping", "nodes", "edges"])?;
            let mapping: Mapping = serde_json::from_slice(required(&parts, "mapping")?)
                .map_err(|error| Problem::input("mapping", error.to_string()))?;
            let temp = tempfile::tempdir().map_err(Problem::internal)?;
            let nodes = write_layer(
                temp.path(),
                "nodes",
                required(&parts, "nodes")?,
                &mapping.format,
            )?;
            let edges = write_layer(
                temp.path(),
                "edges",
                required(&parts, "edges")?,
                &mapping.format,
            )?;
            let imported = cartography::import(&nodes, &edges, &mapping)?;
            Ok(ParsedUpload {
                network: imported.network,
                applied: imported.applied,
                nomination: None,
                conditions: Some(imported.conditions),
                table_report: None,
            })
        }
        _ => Err(Problem::input(
            "format",
            "format gaslib, tables ou cartography requis",
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExportTables {
    base_sha256: Fingerprint,
    conditions: Option<SimulationConditions>,
}

/// Export the selected network revision and optionally its explicit stationary conditions.
pub(super) async fn export_tables(
    RouteState(state): RouteState<State>,
    RoutePath(id): RoutePath<String>,
    request: std::result::Result<Json<ExportTables>, JsonRejection>,
) -> Result<impl IntoResponse> {
    let Json(request) = request?;
    let archive = blocking(move || {
        // The same network hash can have several imports with different reviews.
        // Read the document and its metadata from one SQLite snapshot.
        let head = state.repository.network_head(&id).map_err(Problem::internal)?;
        let document = match &head {
            Some(data) => Arc::new(NetworkDocument::stored(id.clone(), data)?),
            None => state.unversioned_network(&id)?,
        };
        if document.network_sha256 != request.base_sha256 {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "base_sha256",
                "la révision du réseau a changé",
            )
            .with_object(id));
        }
        if let Some(conditions) = &request.conditions {
            document.network.validate_simulation(conditions)?;
        }
        let directory = tempfile::tempdir().map_err(Problem::internal)?;
        tables::export_dir(
            &document.network,
            request.conditions.as_ref(),
            directory.path(),
        )
        .map_err(|err| match err {
            tables::ExportError::Io(reason) => Problem::internal(reason),
            other => Problem::input("tables", other.to_string()),
        })?;
        let mut files = fs::read_dir(directory.path())
            .map_err(Problem::internal)?
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(Problem::internal)?;
        files.sort_by_key(|file| file.file_name());
        let metadata = head.as_ref().and_then(|data| data.import_metadata.as_deref());
        let review = pressure_provenance::stored(metadata)?;
        let mut hashes = BTreeMap::new();
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for file in files {
            let name = file.file_name();
            archive
                .start_file(
                    name.to_string_lossy(),
                    zip::write::SimpleFileOptions::default(),
                )
                .map_err(Problem::internal)?;
            let bytes = fs::read(file.path()).map_err(Problem::internal)?;
            if review.is_some() {
                hashes.insert(name.to_string_lossy().into_owned(), Fingerprint::from_bytes(&bytes));
            }
            archive.write_all(&bytes).map_err(Problem::internal)?;
        }
        if let Some(review) = review {
            let bytes = review.encode(&document.network, fingerprint(&hashes)?)?;
            archive
                .start_file(pressure_provenance::FILE, zip::write::SimpleFileOptions::default())
                .map_err(Problem::internal)?;
            archive.write_all(&bytes).map_err(Problem::internal)?;
        }
        Ok(archive.finish().map_err(Problem::internal)?.into_inner())
    })
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"gazflow-tables.zip\"",
            ),
        ],
        archive,
    ))
}

fn write_layer(dir: &Path, role: &str, bytes: &[u8], format: &Format) -> Result<PathBuf> {
    let extension = match format {
        Format::Csv => "csv",
        Format::Geojson => "geojson",
        Format::Shapefile => return unzip_layer(dir, role, bytes),
    };
    let path = dir.join(format!("{role}.{extension}"));
    fs::write(&path, bytes).map_err(Problem::internal)?;
    Ok(path)
}

fn unzip_layer(dir: &Path, role: &str, data: &[u8]) -> Result<PathBuf> {
    const MAX_UNCOMPRESSED: u64 = 64 * 1024 * 1024;
    let mut zip = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|error| Problem::input(role, error.to_string()))?;
    let destination = dir.join(role);
    fs::create_dir(&destination).map_err(Problem::internal)?;
    let mut shape = None;
    let mut remaining = MAX_UNCOMPRESSED;
    for i in 0..zip.len() {
        let file = zip
            .by_index(i)
            .map_err(|error| Problem::input(role, error.to_string()))?;
        if file.is_dir() {
            continue;
        }
        let name = file
            .enclosed_name()
            .and_then(|path| path.file_name().map(|name| name.to_owned()))
            .ok_or_else(|| Problem::input(role, "chemin ZIP non valide"))?;
        let path = destination.join(name);
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if !["shp", "shx", "dbf", "prj", "cpg"]
            .iter()
            .any(|e| extension.eq_ignore_ascii_case(e))
        {
            continue;
        }
        if file.size() > remaining {
            return Err(Problem::input(
                role,
                "couche ZIP décompressée trop volumineuse",
            ));
        }
        let mut output =
            File::create_new(&path).map_err(|error| Problem::input(role, error.to_string()))?;
        let written = std::io::copy(&mut file.take(remaining + 1), &mut output)
            .map_err(|error| Problem::input(role, error.to_string()))?;
        remaining = remaining
            .checked_sub(written)
            .ok_or_else(|| Problem::input(role, "couche ZIP décompressée trop volumineuse"))?;
        if extension.eq_ignore_ascii_case("shp") && shape.replace(path).is_some() {
            return Err(Problem::input(role, "plusieurs shapefiles pour une couche"));
        }
    }
    shape.ok_or_else(|| Problem::input(role, "shapefile .shp absent de la couche ZIP"))
}
