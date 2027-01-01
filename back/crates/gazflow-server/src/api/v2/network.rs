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

mod demo;
mod pressure_provenance;
mod upload;

use upload::*;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    demo_profile: Option<demo::Profile>,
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
    fn for_network(nodes: usize) -> Self {
        match nodes {
            0..=50 => Self::Demo,
            51..=199 => Self::Standard,
            200..=2000 => Self::Large,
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

fn parse_scn(document: &NetworkDocument, xml: &str) -> Result<StoredNomination> {
    let nomination = gaslib::parse_nomination_with_options(xml, ReadOptions::benchmark())?;
    nomination.validate_network(&document.network)?;
    Ok(StoredNomination {
        nomination,
        densities: FlowDensities::default(),
    })
}

impl Runtime {
    fn installed_nomination(
        &self,
        document: &NetworkDocument,
    ) -> Result<Option<(StoredNomination, Fingerprint)>> {
        let network_id = &document.network_id;
        if !self.datasets.contains(network_id) {
            return Ok(None);
        }
        let path = self.data_dir.join(format!("{network_id}.scn"));
        if !path.try_exists().map_err(Problem::internal)? {
            return Ok(None);
        }
        // Parse and identify the same bytes, even when the file is replaced concurrently.
        let xml = fs::read_to_string(&path).map_err(|error| {
            Problem::input("file", error.to_string()).with_object(path.display().to_string())
        })?;
        Ok(Some((
            parse_scn(document, &xml)?,
            Fingerprint::from_bytes(xml.as_bytes()),
        )))
    }

    #[cfg(feature = "nlp-ipopt")]
    pub(super) fn nomination(
        &self,
        document: &NetworkDocument,
        id: &str,
    ) -> Result<(
        StoredNomination,
        Option<gazflow_study::nova::NominationDefaults>,
    )> {
        if let Some(record) = self
            .repository
            .network_nomination(&document.network_id, id)
            .map_err(Problem::internal)?
        {
            let record: StoredNomination =
                serde_json::from_str(&record).map_err(Problem::internal)?;
            record.nomination.validate_network(&document.network)?;
            return Ok((record, None));
        }
        let profile = demo::Profile::for_document(document)?;
        if let Some((_, xml)) = profile
            .as_ref()
            .and_then(|p| p.examples().find(|(name, _)| *name == id))
        {
            return Ok((
                parse_scn(document, xml)?,
                profile.map(demo::Profile::defaults),
            ));
        }
        let (record, hash) = self
            .installed_nomination(document)?
            .filter(|(record, _)| record.nomination.id == id)
            .ok_or_else(|| Problem::not_found("nomination.nomination_id", id))?;
        let defaults = profile
            .filter(|p| p.matches_installed(&hash))
            .map(demo::Profile::defaults);
        Ok((record, defaults))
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
            let mut profile = demo::Profile::for_document(&document)?;
            if let Some(profile) = &mut profile {
                for (name, xml) in profile.examples() {
                    if nomination_ids.insert(name.to_owned()) {
                        let record = parse_scn(&document, xml)?;
                        local_nomination_sha256.insert(name.to_owned(), fingerprint(&record)?);
                        profile.nomination_ids.push(name.to_owned());
                    }
                }
            }
            match state.installed_nomination(&document) {
                Ok(Some((record, hash))) => {
                    let name = &record.nomination.id;
                    if nomination_ids.insert(name.clone()) && document.local_catalog {
                        local_nomination_sha256.insert(name.clone(), fingerprint(&record)?);
                        if let Some(profile) = &mut profile
                            && profile.matches_installed(&hash)
                        {
                            profile.nomination_ids.push(name.clone());
                        }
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
            let demo_profile = profile.filter(|p| !p.nomination_ids.is_empty());
            networks.push(NetworkInfo {
                tier: NetworkTier::for_network(node_count),
                recommended_demo: demo::recommended(&document, demo_profile.is_some()),
                demo_profile,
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
    let mut multipart = multipart.map_err(|error| {
        Problem::input("request", format!("formulaire multipart invalide : {}", error.body_text()))
    })?;
    let mut parts = HashMap::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| multipart_error("request", &error))?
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
            .map_err(|error| multipart_error(&name, &error))?;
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

/// A body cut by the upload limit is a 413 with the limit, not a parsing error.
fn multipart_error(field: &str, error: &axum::extract::multipart::MultipartError) -> Problem {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return Problem::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "request",
            "import au-delà de la limite de 64 Mio",
        );
    }
    Problem::input(field, format!("lecture du formulaire impossible : {}", error.body_text()))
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
