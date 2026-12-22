//! Optional service-side identity and policy for the versioned HTTP API.

use std::{collections::HashSet, fs::File, io::Read, path::Path, sync::Arc};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{FromRequestParts, MatchedPath, Request, State},
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::store::ScenarioRepo;

const MAX_CONFIG_BYTES: usize = 128 * 1024;
const MAX_PRINCIPALS: usize = 256;

/// Bearer identities loaded exclusively from the service's configuration.
pub struct AccessConfig {
    principals: Vec<Principal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    principals: Vec<PrincipalEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrincipalEntry {
    id: String,
    role: Role,
    token_sha256: String,
}

struct Principal {
    identity: Identity,
    digest: [u8; 32],
}

#[derive(Clone)]
pub(super) struct Identity {
    pub(super) actor: String,
    pub(super) role: Role,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Role {
    Reader,
    Editor,
    Validator,
    Admin,
}

impl Role {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::Editor => "editor",
            Self::Validator => "validator",
            Self::Admin => "admin",
        }
    }

    fn allows(self, permission: Permission) -> bool {
        permission != Permission::Deny
            && matches!(
                (self, permission),
                (_, Permission::Read)
                    | (Self::Admin, _)
                    | (Self::Editor, Permission::Edit)
                    | (Self::Validator, Permission::Validate)
            )
    }
}

impl AccessConfig {
    /// Reads a bounded JSON identity file containing SHA-256 token fingerprints.
    pub fn from_file(path: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)
            .context("ouverture de la configuration d'accès")?
            .take((MAX_CONFIG_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .context("lecture de la configuration d'accès")?;
        ensure!(
            bytes.len() <= MAX_CONFIG_BYTES,
            "configuration d'accès trop volumineuse"
        );
        let file: ConfigFile = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("configuration JSON des identités d'accès invalide"))?;
        ensure!(
            (1..=MAX_PRINCIPALS).contains(&file.principals.len()),
            "nombre d'identités d'accès invalide"
        );
        let mut principals = Vec::new();
        let mut identity_ids = HashSet::new();
        let mut digests = HashSet::new();
        for entry in file.principals {
            ensure!(
                (1..=64).contains(&entry.id.len())
                    && entry.id.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'@')
                    }),
                "identifiant de service invalide"
            );
            ensure!(
                identity_ids.insert(entry.id.clone()),
                "identifiant de service en double"
            );
            let digest = decode_digest(&entry.token_sha256)
                .context("empreinte SHA-256 d'identité invalide")?;
            ensure!(
                digests.insert(digest),
                "empreinte SHA-256 d'identité en double"
            );
            principals.push(Principal {
                identity: Identity {
                    actor: entry.id,
                    role: entry.role,
                },
                digest,
            });
        }
        Ok(Self { principals })
    }

    fn authenticate(&self, headers: &axum::http::HeaderMap) -> Option<Identity> {
        let mut values = headers.get_all(header::AUTHORIZATION).iter();
        let (scheme, token) = values.next()?.to_str().ok()?.split_once(' ')?;
        if values.next().is_some()
            || !scheme.eq_ignore_ascii_case("bearer")
            || !(43..=128).contains(&token.len())
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return None;
        }
        let supplied: [u8; 32] = Sha256::digest(token).into();
        // Compare fixed-length digests and scan the whole registry for every token.
        let mut matched = None;
        for principal in &self.principals {
            if bool::from(principal.digest.ct_eq(&supplied)) {
                matched = Some(&principal.identity);
            }
        }
        matched.cloned()
    }
}

pub(super) fn decode_digest(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    let mut digest = [0; 32];
    for (index, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(digest)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Permission {
    Read,
    Edit,
    Validate,
    Admin,
    Deny,
}

fn permission(method: &Method, route: &str) -> Permission {
    // Unclassified routes are inaccessible even to administrators until reviewed.
    match (method, route) {
        (&Method::GET | &Method::HEAD, "/admin/audit" | "/admin/versions") => Permission::Admin,
        (
            &Method::GET | &Method::HEAD,
            "/identity"
            | "/jobs/{id}"
            | "/jobs/{id}/blocks"
            | "/networks"
            | "/networks/{network_id}"
            | "/networks/{network_id}/revisions"
            | "/networks/{network_id}/revisions/{revision_id}"
            | "/runs"
            | "/runs/{run_id}/export"
            | "/runs/{run_id}/study"
            | "/runs/{run_id}/stream"
            | "/runs/{run_id}/review"
            | "/runs/{run_id}/approval",
        )
        | (
            &Method::POST,
            "/exports/read"
            | "/networks/{network_id}/tables"
            | "/connectors/ingest/authorization"
            | "/connectors/ingest/attestation",
        ) => Permission::Read,
        (&Method::POST, "/nova/validate" | "/runs/{run_id}/approval") => Permission::Validate,
        (&Method::PUT, "/networks/{network_id}")
        | (
            &Method::POST,
            "/jobs"
            | "/jobs/{id}/cancel"
            | "/networks/import"
            | "/simulate/steady"
            | "/simulate/transient"
            | "/calibrate"
            | "/studies/replay"
            | "/runs/{run_id}/study/match"
            | "/studies/reservoir"
            | "/studies/characteristic-pipe"
            | "/studies/tube"
            | "/studies/vessel"
            | "/studies/n-1"
            | "/nova/capacity"
            | "/nova/compare"
            | "/connectors/publish/authorization"
            | "/connectors/publish/attestation",
        ) => Permission::Edit,
        _ => Permission::Deny,
    }
}

#[derive(Clone)]
struct Gate {
    config: Arc<AccessConfig>,
    repository: ScenarioRepo,
}

/// Request identity and durable audit event injected for a permitted mutation.
#[derive(Clone)]
pub(super) struct AuditedMutation {
    pub(super) identity: Identity,
    pub(super) audit_id: i64,
}

impl<S: Send + Sync> FromRequestParts<S> for AuditedMutation {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _: &S,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or_else(unavailable)
    }
}

pub(super) fn protect(router: Router, config: AccessConfig, repository: ScenarioRepo) -> Router {
    router.route_layer(middleware::from_fn_with_state(
        Gate {
            config: Arc::new(config),
            repository,
        },
        authorize,
    ))
}

async fn authorize(State(gate): State<Gate>, mut request: Request, next: Next) -> Response {
    let Some(template) = request.extensions().get::<MatchedPath>() else {
        return unavailable();
    };
    let route = template
        .as_str()
        .strip_prefix("/api/v2")
        .unwrap_or(template.as_str());
    let permission = permission(request.method(), route);
    let connector = route.starts_with("/connectors/");
    let approval = route == "/runs/{run_id}/approval" && request.method() == Method::POST;
    let route = format!("/api/v2{route}");
    let method = match *request.method() {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        _ => "OTHER",
    };
    let identity = gate.config.authenticate(request.headers());
    request.headers_mut().remove(header::AUTHORIZATION);
    let denied = match &identity {
        None => Some(StatusCode::UNAUTHORIZED),
        Some(identity) if !identity.role.allows(permission) => Some(StatusCode::FORBIDDEN),
        Some(_) => None,
    };
    let track = denied.is_some()
        || connector
        || !matches!(*request.method(), Method::GET | Method::HEAD)
            && permission != Permission::Read;
    if !track {
        if let Some(identity) = identity {
            request.extensions_mut().insert(identity);
        }
        return next.run(request).await;
    }

    let actor = identity
        .as_ref()
        .map(|identity| (identity.actor.clone(), identity.role.name()));
    let repository = gate.repository.clone();
    let audit_id = tokio::task::spawn_blocking(move || {
        repository.start_audit(
            actor.as_ref().map(|(actor, role)| (actor.as_str(), *role)),
            method,
            &route,
            denied,
        )
    })
    .await;
    let Ok(Ok(audit_id)) = audit_id else {
        tracing::error!("impossible d'écrire l'audit d'accès");
        return unavailable();
    };

    if let Some(status) = denied {
        return with_audit_id(rejection(status), audit_id);
    }
    if let Some(identity) = identity {
        request
            .extensions_mut()
            .insert(AuditedMutation { identity, audit_id });
    }
    let response = next.run(request).await;
    let status = response.status();
    // Approvals and connector grants/attestations complete their audit transactionally.
    if (approval || connector) && status == StatusCode::OK {
        return with_audit_id(response, audit_id);
    }
    let recorded =
        tokio::task::spawn_blocking(move || gate.repository.finish_audit(audit_id, status)).await;
    if !matches!(recorded, Ok(Ok(()))) {
        tracing::error!(
            audit_id,
            "statut final de l'action absent du journal d'audit"
        );
        // No external work should start without a completed authorization record.
        if connector {
            return with_audit_id(unavailable(), audit_id);
        }
    }
    with_audit_id(response, audit_id)
}

fn with_audit_id(mut response: Response, id: i64) -> Response {
    use axum::http::HeaderValue;

    if let Ok(value) = HeaderValue::try_from(id.to_string()) {
        response.headers_mut().insert("x-gazflow-audit-id", value);
    }
    response
}

fn unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({"field":"audit","reason":"journal d'audit indisponible"})),
    )
        .into_response()
}

fn rejection(status: StatusCode) -> Response {
    let reason = if status == StatusCode::UNAUTHORIZED {
        "identification requise"
    } else {
        "rôle non habilité"
    };
    let mut response = (
        status,
        Json(json!({"field":"authorization","reason":reason})),
    )
        .into_response();
    if status == StatusCode::UNAUTHORIZED {
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
    }
    response
}
