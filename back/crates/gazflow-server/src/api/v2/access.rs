use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State as RouteState, rejection::JsonRejection},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    api::access::{AuditedMutation, Identity, decode_digest},
    store::{
        AUDIT_PAGE_SIZE, ApprovalResult, AuditEvent, ConnectorActor, ConnectorOperation, IngestProof,
        RunReview, build_revision,
    },
};

use super::{Problem, Result, State, blocking};

pub(super) fn routes(router: Router<State>, protected: bool) -> Router<State> {
    if !protected {
        return router.route("/identity", get(local_identity));
    }
    router
        .route("/identity", get(identity))
        .route("/connectors/ingest/authorization", post(authorize_ingest))
        .route("/connectors/ingest/attestation", post(attest_ingest))
        .route(
            "/connectors/publish/authorization",
            post(authorize_publish),
        )
        .route("/connectors/publish/attestation", post(attest_publish))
        .route("/runs/{run_id}/approval", get(review).post(approve))
        .route("/runs/{run_id}/review", get(super::archive::reviewed))
        .route("/admin/audit", get(audit))
        .route("/admin/versions", get(versions))
}

async fn local_identity() -> Json<Value> {
    Json(json!({"protected":false, "actor":null, "role":null}))
}

async fn identity(Extension(identity): Extension<Identity>) -> Json<Value> {
    Json(json!({"protected":true, "actor":identity.actor, "role":identity.role.name()}))
}

fn subject(authorized: &AuditedMutation) -> ConnectorActor<'_> {
    ConnectorActor {
        actor: &authorized.identity.actor,
        role: authorized.identity.role.name(),
        audit_id: authorized.audit_id,
    }
}

fn connector_unavailable(error: anyhow::Error) -> Problem {
    tracing::error!(%error, "échec de la transaction du connecteur");
    Problem::new(StatusCode::SERVICE_UNAVAILABLE, "audit", "preuve du connecteur indisponible")
}

async fn authorize_ingest(
    RouteState(state): RouteState<State>,
    authorized: AuditedMutation,
) -> Result<Json<Value>> {
    grant_connector(state, authorized, ConnectorOperation::Ingest).await
}

async fn authorize_publish(
    RouteState(state): RouteState<State>,
    authorized: AuditedMutation,
) -> Result<Json<Value>> {
    grant_connector(state, authorized, ConnectorOperation::Publish).await
}

async fn grant_connector(
    state: State,
    authorized: AuditedMutation,
    operation: ConnectorOperation,
) -> Result<Json<Value>> {
    blocking(move || {
        let grant = state.repository.issue_connector_grant(operation, subject(&authorized))
            .map_err(connector_unavailable)?;
        Ok(Json(json!({
            "actor":authorized.identity.actor,
            "role":authorized.identity.role.name(),
            "audit_id":authorized.audit_id,
            "grant_id":grant,
        })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectorManifest {
    grant_id: String,
    manifest_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IngestAttestation {
    attestation_id: String,
    manifest_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublishManifest {
    publication: ConnectorManifest,
    ingestion: IngestAttestation,
}

async fn attest_ingest(
    RouteState(state): RouteState<State>,
    authorized: AuditedMutation,
    request: std::result::Result<Json<ConnectorManifest>, JsonRejection>,
) -> Result<Json<Value>> {
    attest_connector(state, authorized, request?.0, None).await
}

async fn attest_publish(
    RouteState(state): RouteState<State>,
    authorized: AuditedMutation,
    request: std::result::Result<Json<PublishManifest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    attest_connector(state, authorized, request.publication, Some(request.ingestion)).await
}

async fn attest_connector(
    state: State,
    authorized: AuditedMutation,
    request: ConnectorManifest,
    ingestion: Option<IngestAttestation>,
) -> Result<Json<Value>> {
    if decode_digest(&request.grant_id).is_none() || decode_digest(&request.manifest_sha256).is_none()
        || ingestion.as_ref().is_some_and(|proof| {
            decode_digest(&proof.attestation_id).is_none() || decode_digest(&proof.manifest_sha256).is_none()
        })
    {
        return Err(Problem::input("attestation", "identifiant et empreinte hexadécimaux invalides"));
    }
    blocking(move || {
        let ingest = ingestion.as_ref().map(|proof| IngestProof {
            attestation_id: &proof.attestation_id,
            manifest_sha256: &proof.manifest_sha256,
        });
        let attestation = state.repository.attest_connector(
            subject(&authorized), &request.grant_id, &request.manifest_sha256, ingest,
        ).map_err(connector_unavailable)?.ok_or_else(|| Problem::new(
            StatusCode::CONFLICT, "attestation", "autorisation ou empreinte du connecteur différente de l’audit d’origine",
        ))?;
        Ok(Json(json!({
            "attestation_id":attestation,
            "audit_id":authorized.audit_id,
            "grant_id":request.grant_id,
            "manifest_sha256":request.manifest_sha256,
        })))
    })
    .await
}

async fn review(
    RouteState(state): RouteState<State>,
    Path(id): Path<String>,
) -> Result<Json<RunReview>> {
    blocking(move || {
        let (_, review) = state
            .repository
            .run_review(&id)
            .map_err(Problem::internal)?
            .ok_or_else(|| Problem::not_found("run_id", &id))?;
        Ok(Json(review))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApprovalRequest {
    revision_sha256: String,
}

async fn approve(
    RouteState(state): RouteState<State>,
    Path(id): Path<String>,
    authorized: AuditedMutation,
    request: std::result::Result<Json<ApprovalRequest>, JsonRejection>,
) -> Result<Json<RunReview>> {
    let Json(request) = request?;
    if decode_digest(&request.revision_sha256).is_none() {
        return Err(Problem::input(
            "revision_sha256",
            "empreinte SHA-256 minuscule attendue",
        ));
    }
    blocking(move || {
        let result = state
            .repository
            .approve_run(
                &id,
                &request.revision_sha256,
                &authorized.identity.actor,
                authorized.audit_id,
            )
            .map_err(|error| {
                tracing::error!(%error, "échec de la transaction d'approbation");
                Problem::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "audit",
                    "approbation indisponible",
                )
            })?;
        match result {
            ApprovalResult::Missing => Err(Problem::not_found("run_id", &id)),
            ApprovalResult::Stale => Err(Problem::new(
                StatusCode::CONFLICT,
                "revision_sha256",
                "version du résultat différente",
            )),
            ApprovalResult::Approved(review) => Ok(Json(review)),
        }
    })
    .await
}

#[derive(Deserialize)]
struct AuditQuery {
    before_id: Option<i64>,
}

#[derive(Serialize)]
struct AuditPage {
    events: Vec<AuditEvent>,
    next_before_id: Option<i64>,
}

async fn audit(
    RouteState(state): RouteState<State>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<AuditPage>> {
    if query.before_id.is_some_and(|id| id < 1) {
        return Err(Problem::input(
            "before_id",
            "identifiant d'audit positif attendu",
        ));
    }
    blocking(move || {
        let mut events = state
            .repository
            .audit_page(query.before_id)
            .map_err(Problem::internal)?;
        let has_next = events.len() > AUDIT_PAGE_SIZE;
        events.truncate(AUDIT_PAGE_SIZE);
        let next_before_id = has_next.then(|| events[AUDIT_PAGE_SIZE - 1].id);
        Ok(Json(AuditPage {
            events,
            next_before_id,
        }))
    })
    .await
}

async fn versions(RouteState(state): RouteState<State>) -> Result<Json<Value>> {
    blocking(move || {
        Ok(Json(json!({
            "server_version": env!("CARGO_PKG_VERSION"),
            "build_revision": build_revision(),
            "sqlite_schema_version": state.repository.schema_version().map_err(Problem::internal)?,
        })))
    })
    .await
}
