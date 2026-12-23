//! Serves the web interface from the API process, and restricts a desktop
//! instance to the window that started it.

use std::{convert::Infallible, path::Path, sync::Arc};

use axum::{
    Router,
    extract::{Path as RoutePath, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use subtle::ConstantTimeEq;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

const COOKIE: &str = "gazflow_window";

/// Adds the built interface. Unknown page addresses open the application,
/// unknown API routes and missing files keep a 404.
pub fn with_interface(api: Router, dir: &Path) -> Router {
    let files = ServeDir::new(dir);
    let page = ServeFile::new(dir.join("index.html"));
    api.fallback_service(tower::service_fn(move |request: Request| {
        let (files, page) = (files.clone(), page.clone());
        async move {
            let path = request.uri().path();
            let is_api = path == "/api" || path.starts_with("/api/");
            let is_file = path
                .rsplit('/')
                .next()
                .is_some_and(|name| name.contains('.'));
            let mut response = if is_api {
                StatusCode::NOT_FOUND.into_response()
            } else if is_file {
                files.oneshot(request).await?.into_response()
            } else {
                page.oneshot(request).await?.into_response()
            };
            // Files revalidate, so an update is visible at the next opening.
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            Ok::<_, Infallible>(response)
        }
    }))
}

/// Requires the secret given to the desktop window at startup. Other local
/// accounts and pages opened in a browser reach the port but no study.
pub fn for_window(app: Router, secret: String) -> Router {
    let secret: Arc<str> = secret.into();
    app.layer(middleware::from_fn_with_state(Arc::clone(&secret), guard))
        .route("/window/{secret}", get(open).with_state(secret))
}

fn same(left: &str, right: &str) -> bool {
    left.as_bytes().ct_eq(right.as_bytes()).into()
}

async fn open(State(secret): State<Arc<str>>, RoutePath(given): RoutePath<String>) -> Response {
    if !same(&given, &secret) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie = format!("{COOKIE}={given}; Path=/; HttpOnly; SameSite=Strict");
    ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response()
}

fn admitted(headers: &HeaderMap, secret: &str) -> bool {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .any(|(name, value)| name == COOKIE && same(value, secret))
}

async fn guard(State(secret): State<Arc<str>>, request: Request, next: Next) -> Response {
    if admitted(request.headers(), &secret) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};

    fn site(dir: &Path) -> Router {
        std::fs::write(dir.join("index.html"), "application").unwrap();
        std::fs::write(dir.join("app.js"), "script").unwrap();
        with_interface(
            Router::new().route("/api/health", get(|| async { "ok" })),
            dir,
        )
    }

    async fn fetch(
        app: &Router,
        path: &str,
        cookie: Option<&str>,
    ) -> (StatusCode, HeaderMap, String) {
        let mut request = Request::builder().uri(path);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let response = app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap();
        (
            parts.status,
            parts.headers,
            String::from_utf8(body.to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn pages_open_the_application_but_missing_files_and_routes_do_not() {
        let dir = tempfile::tempdir().unwrap();
        let app = site(dir.path());
        for page in ["/", "/transient", "/transport-plan"] {
            assert_eq!(fetch(&app, page, None).await.2, "application", "{page}");
        }
        assert_eq!(fetch(&app, "/app.js", None).await.2, "script");
        assert_eq!(fetch(&app, "/api/health", None).await.2, "ok");
        for missing in ["/api/v2/absent", "/api", "/absent.js", "/../Cargo.toml"] {
            assert_eq!(
                fetch(&app, missing, None).await.0,
                StatusCode::NOT_FOUND,
                "{missing}"
            );
        }
    }

    #[tokio::test]
    async fn only_the_window_holding_the_secret_reaches_the_studies() {
        let dir = tempfile::tempdir().unwrap();
        let app = for_window(site(dir.path()), "secret-de-fenetre".into());
        for path in ["/", "/app.js", "/api/health"] {
            for cookie in [
                None,
                Some("gazflow_window=autre"),
                Some("autre=secret-de-fenetre"),
            ] {
                assert_eq!(fetch(&app, path, cookie).await.0, StatusCode::FORBIDDEN);
            }
        }
        assert_eq!(
            fetch(&app, "/window/autre", None).await.0,
            StatusCode::FORBIDDEN
        );
        let (status, headers, _) = fetch(&app, "/window/secret-de-fenetre", None).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        let cookie = headers[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.contains("HttpOnly; SameSite=Strict"));
        let pair = format!("a=b; {}", cookie.split(';').next().unwrap());
        assert_eq!(fetch(&app, "/api/health", Some(&pair)).await.2, "ok");
    }
}
