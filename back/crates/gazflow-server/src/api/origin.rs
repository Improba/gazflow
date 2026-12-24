//! Origins and host names admitted by the HTTP service.
//!
//! The interface calls the API from its own origin (same process, or the
//! development proxy). No third-party origin is admitted by default. An
//! instance without access control additionally checks the `Host` header
//! (protection against DNS rebinding) and the `Origin` header of every
//! browser request (protection against cross-site requests, including the
//! multipart import and WebSocket handshakes, which escape CORS preflight).

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use serde_json::json;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer, ExposeHeaders};

/// Comma-separated host names admitted in addition to the loopback names.
pub const ALLOWED_HOSTS_VARIABLE: &str = "GAZFLOW_ALLOWED_HOSTS";
/// Comma-separated exact origins allowed to call the API from another page (CORS).
pub const CORS_ORIGINS_VARIABLE: &str = "GAZFLOW_CORS_ORIGINS";

/// Host names that always designate the local machine.
const LOCAL_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const MAX_ENTRIES: usize = 64;

/// Host names and origins admitted by the HTTP service.
#[derive(Clone, Debug, Default)]
pub struct HttpPolicy {
    /// Lowercase host names without port, in addition to [LOCAL_HOSTS].
    allowed_hosts: Vec<String>,
    /// Exact origins (`scheme://host[:port]`) allowed by CORS.
    cors_origins: Vec<String>,
}

impl HttpPolicy {
    /// Reads [ALLOWED_HOSTS_VARIABLE] and [CORS_ORIGINS_VARIABLE]. Empty or absent
    /// variables keep the defaults: loopback names only and no CORS.
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Same as [HttpPolicy::from_env], from the two comma-separated values.
    pub fn parse(allowed_hosts: &str, cors_origins: &str) -> Result<Self> {
        Self::from_lookup(|name| match name {
            ALLOWED_HOSTS_VARIABLE => Some(allowed_hosts.to_owned()),
            CORS_ORIGINS_VARIABLE => Some(cors_origins.to_owned()),
            _ => None,
        })
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let allowed_hosts = entries(lookup(ALLOWED_HOSTS_VARIABLE))
            .map(|entry| parse_host(&entry))
            .collect::<Result<Vec<_>>>()
            .with_context(|| format!("valeur de {ALLOWED_HOSTS_VARIABLE}"))?;
        let cors_origins = entries(lookup(CORS_ORIGINS_VARIABLE))
            .map(|entry| parse_origin(&entry))
            .collect::<Result<Vec<_>>>()
            .with_context(|| format!("valeur de {CORS_ORIGINS_VARIABLE}"))?;
        ensure!(
            allowed_hosts.len() <= MAX_ENTRIES && cors_origins.len() <= MAX_ENTRIES,
            "au plus {MAX_ENTRIES} noms d’hôte et {MAX_ENTRIES} origines"
        );
        Ok(Self {
            allowed_hosts,
            cors_origins,
        })
    }

    fn host_allowed(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        LOCAL_HOSTS.contains(&host.as_str()) || self.allowed_hosts.contains(&host)
    }

    /// An origin is admitted if its host is local or allowed, or if it is listed for CORS.
    fn origin_allowed(&self, origin: &str) -> bool {
        if self
            .cors_origins
            .iter()
            .any(|listed| listed.eq_ignore_ascii_case(origin))
        {
            return true;
        }
        let Some(rest) = origin
            .strip_prefix("http://")
            .or_else(|| origin.strip_prefix("https://"))
        else {
            return false;
        };
        !rest.contains(['/', '@', '?', '#']) && self.host_allowed(host_name(rest))
    }

    fn cors(&self) -> Option<CorsLayer> {
        if self.cors_origins.is_empty() {
            return None;
        }
        let origins = self
            .cors_origins
            .iter()
            .filter_map(|origin| HeaderValue::from_str(origin).ok());
        // Browsers require an explicit Authorization name for bearer tokens.
        Some(
            CorsLayer::new()
                .allow_origin(AllowOrigin::list(origins))
                .allow_methods(AllowMethods::mirror_request())
                .allow_headers(AllowHeaders::mirror_request())
                .expose_headers(ExposeHeaders::any()),
        )
    }
}

fn entries(value: Option<String>) -> impl Iterator<Item = String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}

fn parse_host(entry: &str) -> Result<String> {
    let host = entry.to_ascii_lowercase();
    let valid = if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        inner.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    };
    ensure!(
        valid,
        "nom d’hôte invalide « {entry} » : indiquer un nom sans schéma ni port, par exemple gazflow.exemple.fr"
    );
    Ok(host)
}

fn parse_origin(entry: &str) -> Result<String> {
    if entry == "*" {
        bail!("« * » est refusé : lister les origines exactes");
    }
    let Some(rest) = entry
        .strip_prefix("http://")
        .or_else(|| entry.strip_prefix("https://"))
    else {
        bail!("origine invalide « {entry} » : schéma http:// ou https:// attendu");
    };
    let host = host_name(rest);
    ensure!(
        !rest.contains(['/', '@', '?', '#'])
            && parse_host(host).is_ok()
            && HeaderValue::from_str(entry).is_ok(),
        "origine invalide « {entry} » : indiquer schéma://hôte[:port], sans chemin"
    );
    Ok(entry.to_ascii_lowercase())
}

/// Removes the port from an authority. Keeps the brackets of an IPv6 address.
fn host_name(authority: &str) -> &str {
    if authority.starts_with('[') {
        return authority
            .find(']')
            .map_or(authority, |end| &authority[..=end]);
    }
    authority.split(':').next().unwrap_or(authority)
}

/// Adds the CORS allow-list, and for an instance without access control the
/// `Host` and `Origin` checks.
pub(super) fn apply(router: Router, policy: HttpPolicy, anonymous: bool) -> Router {
    let cors = policy.cors();
    let router = if anonymous {
        router.layer(middleware::from_fn_with_state(Arc::new(policy), guard))
    } else {
        router
    };
    match cors {
        Some(cors) => router.layer(cors),
        None => router,
    }
}

async fn guard(State(policy): State<Arc<HttpPolicy>>, request: Request, next: Next) -> Response {
    // HTTP/2 carries the authority in the URI, HTTP/1.1 in Host. Clients that
    // send neither are not browsers and cannot be rebound.
    let host = request.uri().authority().map(|a| a.as_str().to_owned()).or_else(|| {
        request
            .headers()
            .get(header::HOST)
            .map(|value| value.to_str().unwrap_or("\u{fffd}").to_owned())
    });
    if let Some(host) = host
        && !policy.host_allowed(host_name(&host))
    {
        tracing::warn!(host, "requête refusée : nom d’hôte inattendu");
        return refused(
            "host",
            format!(
                "nom d’hôte « {} » refusé par une instance sans contrôle d’accès, l’ajouter à {ALLOWED_HOSTS_VARIABLE}",
                printable(&host)
            ),
        );
    }
    for origin in request.headers().get_all(header::ORIGIN) {
        let origin = origin.to_str().unwrap_or("\u{fffd}");
        if !policy.origin_allowed(origin) {
            tracing::warn!(origin, "requête refusée : origine tierce");
            return refused(
                "origin",
                format!(
                    "origine « {} » refusée par une instance sans contrôle d’accès",
                    printable(origin)
                ),
            );
        }
    }
    next.run(request).await
}

fn printable(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(128).collect()
}

fn refused(field: &str, reason: String) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({"field": field, "reason": reason})),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        routing::{get, post},
    };
    use std::collections::HashMap;
    use tower::ServiceExt;

    fn policy(variables: &[(&str, &str)]) -> Result<HttpPolicy> {
        let variables: HashMap<_, _> = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        HttpPolicy::from_lookup(|name| variables.get(name).cloned())
    }

    fn app(policy: HttpPolicy, anonymous: bool) -> Router {
        let router = Router::new().route("/api/v2/runs", get(|| async { "[]" }).post(|| async { "ok" }));
        let router = router.route("/api/v2/networks/import", post(|| async { "créé" }));
        apply(router, policy, anonymous)
    }

    async fn status(app: &Router, method: &str, path: &str, headers: &[(&str, &str)]) -> (StatusCode, axum::http::HeaderMap) {
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        (response.status(), response.headers().clone())
    }

    #[test]
    fn variables_are_validated() {
        let empty = policy(&[]).unwrap();
        assert!(empty.allowed_hosts.is_empty() && empty.cors_origins.is_empty());
        let set = policy(&[
            (ALLOWED_HOSTS_VARIABLE, " back , GazFlow.Exemple.fr,[::2]"),
            (CORS_ORIGINS_VARIABLE, "https://outil.exemple.fr, http://127.0.0.1:8080"),
        ])
        .unwrap();
        assert_eq!(set.allowed_hosts, ["back", "gazflow.exemple.fr", "[::2]"]);
        assert_eq!(set.cors_origins, ["https://outil.exemple.fr", "http://127.0.0.1:8080"]);
        for (name, value) in [
            (ALLOWED_HOSTS_VARIABLE, "https://exemple.fr"),
            (ALLOWED_HOSTS_VARIABLE, "exemple.fr:443"),
            (CORS_ORIGINS_VARIABLE, "*"),
            (CORS_ORIGINS_VARIABLE, "exemple.fr"),
            (CORS_ORIGINS_VARIABLE, "https://exemple.fr/chemin"),
        ] {
            assert!(policy(&[(name, value)]).is_err(), "{name}={value}");
        }
    }

    #[test]
    fn hosts_and_origins_are_compared_without_port() {
        let policy = policy(&[(ALLOWED_HOSTS_VARIABLE, "back")]).unwrap();
        for host in ["localhost", "127.0.0.1", "[::1]", "LOCALHOST", "back"] {
            assert!(policy.host_allowed(host), "{host}");
        }
        assert!(!policy.host_allowed("attaquant.example"));
        for origin in ["http://localhost:9000", "http://127.0.0.1:3001", "https://[::1]", "http://back:3001"] {
            assert!(policy.origin_allowed(origin), "{origin}");
        }
        for origin in [
            "null",
            "https://attaquant.example",
            "http://localhost.attaquant.example",
            "http://localhost@attaquant.example",
            "file://",
        ] {
            assert!(!policy.origin_allowed(origin), "{origin}");
        }
    }

    #[tokio::test]
    async fn an_anonymous_instance_refuses_rebinding_and_cross_site_requests() {
        let app = app(HttpPolicy::default(), true);
        let local = [("host", "localhost:3001"), ("origin", "http://localhost:3001")];
        assert_eq!(status(&app, "GET", "/api/v2/runs", &local).await.0, StatusCode::OK);
        assert_eq!(status(&app, "GET", "/api/v2/runs", &[]).await.0, StatusCode::OK);
        let rebound = [("host", "attaquant.example:3001")];
        assert_eq!(status(&app, "GET", "/api/v2/runs", &rebound).await.0, StatusCode::FORBIDDEN);
        let foreign = [("host", "localhost:3001"), ("origin", "https://attaquant.example")];
        for (method, path) in [("POST", "/api/v2/networks/import"), ("GET", "/api/v2/runs")] {
            assert_eq!(status(&app, method, path, &foreign).await.0, StatusCode::FORBIDDEN);
        }
        let preflight = [
            ("host", "localhost:3001"),
            ("origin", "https://attaquant.example"),
            ("access-control-request-method", "POST"),
        ];
        let (_, headers) = status(&app, "OPTIONS", "/api/v2/runs", &preflight).await;
        assert!(headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    }

    #[tokio::test]
    async fn listed_origins_and_hosts_are_admitted() {
        let policy = policy(&[
            (ALLOWED_HOSTS_VARIABLE, "gazflow.exemple.fr"),
            (CORS_ORIGINS_VARIABLE, "https://outil.exemple.fr"),
        ])
        .unwrap();
        for anonymous in [true, false] {
            let app = app(policy.clone(), anonymous);
            let listed = [("host", "gazflow.exemple.fr"), ("origin", "https://outil.exemple.fr")];
            let (code, headers) = status(&app, "GET", "/api/v2/runs", &listed).await;
            assert_eq!(code, StatusCode::OK);
            assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "https://outil.exemple.fr");
            let preflight = [
                ("host", "gazflow.exemple.fr"),
                ("origin", "https://outil.exemple.fr"),
                ("access-control-request-method", "PUT"),
                ("access-control-request-headers", "authorization,content-type"),
            ];
            let (_, headers) = status(&app, "OPTIONS", "/api/v2/runs", &preflight).await;
            assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "https://outil.exemple.fr");
            let other = [("host", "gazflow.exemple.fr"), ("origin", "https://autre.exemple.fr")];
            let (_, headers) = status(&app, "GET", "/api/v2/runs", &other).await;
            assert!(headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
        }
        // A protected instance relies on bearer tokens, never on Host.
        let protected = app(HttpPolicy::default(), false);
        let rebound = [("host", "attaquant.example")];
        assert_eq!(status(&protected, "GET", "/api/v2/runs", &rebound).await.0, StatusCode::OK);
    }
}
