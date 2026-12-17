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
    store::{AUDIT_PAGE_SIZE, ApprovalResult, AuditEvent, RunReview, build_revision},
};

use super::{Problem, Result, State, blocking};

pub(super) fn routes(router: Router<State>, protected: bool) -> Router<State> {
    if !protected {
        return router.route("/identity", get(local_identity));
    }
    router
        .route("/identity", get(identity))
        .route("/connectors/ingest/authorization", post(connector_decision))
        .route(
            "/connectors/publish/authorization",
            post(connector_decision),
        )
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

async fn connector_decision(authorized: AuditedMutation) -> Json<Value> {
    Json(json!({
        "actor":authorized.identity.actor,
        "role":authorized.identity.role.name(),
        "audit_id":authorized.audit_id,
    }))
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
