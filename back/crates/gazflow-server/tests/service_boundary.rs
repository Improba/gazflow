//! Service boundary: origins admitted, size limits and error format, published bytes.

use std::{fs, time::Instant};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use gazflow_server::{api, store::ScenarioRepo};
use serde_json::{Value, json, value::RawValue};
use tower::ServiceExt;

const NETWORK: &str = r#"<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="source"><height value="0" unit="m"/><gasTemperature value="288.15" unit="K"/><normDensity value="0.785" unit="kg_per_m_cube"/></source>
<sink id="sink"><height value="0" unit="m"/></sink>
</nodes>
<connections>
<pipe id="pipe" from="source" to="sink">
  <length value="1000" unit="m"/><diameter value="0.5" unit="m"/><roughness value="0.00001" unit="m"/>
</pipe>
</connections>
</network>"#;

fn fixture() -> (tempfile::TempDir, Router) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("synthetic.net"), NETWORK).unwrap();
    let app = api::create_v2_router(
        vec!["synthetic".into()],
        dir.path().into(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    (dir, app)
}

fn closure() -> Value {
    json!({
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"integrator":"implicit_euler", "step_control": {"adaptive": false, "max_seconds": 10}},
        "closure": {
            "temperature_k": 300.0, "mole_fractions": {"CH4": 1.0},
            "eos": {"model":"ideal_gas", "cp_j_kg_k":1750.0, "specific_gas_constant_j_kg_k":500.0},
            "max_cell_length_m": 1000.0
        }
    })
}

fn transient(flow: f64) -> Value {
    let mut study = closure();
    let fields = json!({
        "network_id": "synthetic", "duration_s": 10.0, "delivery": "batch",
        "initial": {
            "method":"steady",
            "conditions":{"pressure_pa_abs":{"source":5e6}, "mass_injection_kg_s":{"sink":-flow}}
        },
        "boundary_profiles":{}
    });
    for (key, value) in fields.as_object().unwrap() {
        study[key] = value.clone();
    }
    study
}

fn steady() -> Value {
    let mut study = closure();
    study["network_id"] = json!("synthetic");
    study["conditions"] =
        json!({"pressure_pa_abs":{"source":5e6}, "mass_injection_kg_s":{"sink":-2.0}});
    study
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&self.body)))
    }
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: impl Into<Body>,
) -> Reply {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(body.into()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    Reply {
        status: parts.status,
        headers: parts.headers,
        body: to_bytes(body, usize::MAX).await.unwrap().to_vec(),
    }
}

const JSON: (&str, &str) = ("content-type", "application/json");

fn multipart(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in parts {
        body.extend_from_slice(
            format!("--limite\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(value);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--limite--\r\n");
    body
}

fn import_form() -> Vec<u8> {
    multipart(&[
        ("format", b"gaslib"),
        ("net", NETWORK.as_bytes()),
        ("atmosphere_pa_abs", b"101325"),
    ])
}

#[tokio::test]
async fn a_local_instance_serves_its_own_pages_only() {
    let (_dir, app) = fixture();
    let form = ("content-type", "multipart/form-data; boundary=limite");

    // The interface: same origin, or the development proxy (Host rewritten).
    for (host, origin) in [
        ("localhost:3001", "http://localhost:3001"),
        ("127.0.0.1:40123", "http://127.0.0.1:40123"),
        ("[::1]:3001", "http://[::1]:3001"),
    ] {
        let reply = send(
            &app,
            "POST",
            "/api/v2/networks/import",
            &[("host", host), ("origin", origin), form],
            import_form(),
        )
        .await;
        assert_eq!(reply.status, StatusCode::CREATED, "{host}");
    }
    let runs = send(&app, "GET", "/api/v2/runs", &[("host", "localhost:3001")], Body::empty()).await;
    assert_eq!(runs.status, StatusCode::OK);
    assert!(runs.headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());

    // A third-party page: no import, even as a simple form without preflight.
    let before = send(&app, "GET", "/api/v2/networks", &[], Body::empty()).await.json();
    for origin in ["https://exemple.invalid", "null"] {
        let reply = send(
            &app,
            "POST",
            "/api/v2/networks/import",
            &[("host", "localhost:3001"), ("origin", origin), form],
            import_form(),
        )
        .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{origin}");
        assert_eq!(reply.json()["field"], "origin");
    }
    let after = send(&app, "GET", "/api/v2/networks", &[], Body::empty()).await.json();
    assert_eq!(before, after);

    // DNS rebinding: the page's own host name reaches the loopback port.
    let rebound = send(
        &app,
        "GET",
        "/api/v2/runs",
        &[("host", "attaquant.example:3001")],
        Body::empty(),
    )
    .await;
    assert_eq!(rebound.status, StatusCode::FORBIDDEN);
    assert_eq!(rebound.json()["field"], "host");

    // A preflight from another origin never receives CORS permissions.
    let preflight = send(
        &app,
        "OPTIONS",
        "/api/v2/simulate/steady",
        &[
            ("host", "localhost:3001"),
            ("origin", "https://exemple.invalid"),
            ("access-control-request-method", "POST"),
            ("access-control-request-headers", "content-type"),
        ],
        Body::empty(),
    )
    .await;
    assert!(preflight.headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    assert!(preflight.headers.get(header::ACCESS_CONTROL_ALLOW_METHODS).is_none());
}

#[tokio::test]
async fn a_protected_instance_grants_no_cors_permission_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("access.json");
    fs::write(
        &config,
        json!({"principals":[{"id":"lecteur","role":"reader","token_sha256":"0".repeat(64)}]})
            .to_string(),
    )
    .unwrap();
    let app = api::create_service_router(
        vec![],
        dir.path().into(),
        1,
        ScenarioRepo::open(None).unwrap(),
        Some(api::AccessConfig::from_file(&config).unwrap()),
    )
    .unwrap();
    let preflight = send(
        &app,
        "OPTIONS",
        "/api/v2/runs",
        &[
            ("host", "gazflow.exemple.fr"),
            ("origin", "https://exemple.invalid"),
            ("access-control-request-method", "GET"),
            ("access-control-request-headers", "authorization"),
        ],
        Body::empty(),
    )
    .await;
    assert!(preflight.headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    assert!(preflight.headers.get(header::ACCESS_CONTROL_ALLOW_HEADERS).is_none());
    // Behind its proxy, a protected instance answers under its public name.
    let health = send(&app, "GET", "/api/health", &[("host", "gazflow.exemple.fr")], Body::empty()).await;
    assert_eq!(health.status, StatusCode::OK);
}

#[tokio::test]
async fn oversized_meshes_and_durations_are_refused_before_any_allocation() {
    let (_dir, app) = fixture();
    let mut fine = steady();
    fine["closure"]["max_cell_length_m"] = json!(1e-6);
    let started = Instant::now();
    let reply = send(&app, "POST", "/api/v2/simulate/steady", &[JSON], fine.to_string()).await;
    assert!(started.elapsed().as_secs_f64() < 5.0);
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let error = reply.json();
    assert_eq!(error["field"], "closure.max_cell_length_m");
    assert!(error["reason"].as_str().unwrap().contains("1000000000 mailles"), "{error}");

    let mut fine = transient(1.0);
    fine["closure"]["max_cell_length_m"] = json!(1e-6);
    let mut long = transient(1.0);
    long["duration_s"] = json!(1e12);
    // 23 days, within the duration limit, with one-second steps: 2.5 million steps.
    let mut tiny_steps = transient(1.0);
    tiny_steps["duration_s"] = json!(2.5e6);
    tiny_steps["solver_options"]["step_control"]["max_seconds"] = json!(1.0);
    for (request, field) in [
        (fine, "closure.max_cell_length_m"),
        (long, "duration_s"),
        (tiny_steps, "solver_options.step_control.max_seconds"),
    ] {
        let job = json!({"id": "trop-grand", "request": request.clone()});
        for (path, body) in [("/api/v2/simulate/transient", request), ("/api/v2/jobs", job)] {
            let reply = send(&app, "POST", path, &[JSON], body.to_string()).await;
            assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{path} {field}");
            assert_eq!(reply.json()["field"], field, "{path}");
        }
    }
    let runs = send(&app, "GET", "/api/v2/runs", &[], Body::empty()).await.json();
    assert_eq!(runs, json!([]));

    // The ordinary study is still admitted.
    let reply = send(&app, "POST", "/api/v2/simulate/steady", &[JSON], steady().to_string()).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", String::from_utf8_lossy(&reply.body));
}

#[tokio::test]
async fn published_results_are_sent_with_their_stored_bytes() {
    let (_dir, app) = fixture();
    for (path, request) in [
        ("/api/v2/simulate/steady", steady()),
        ("/api/v2/simulate/transient", transient(2.0)),
    ] {
        let reply = send(&app, "POST", path, &[JSON], request.to_string()).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", String::from_utf8_lossy(&reply.body));
        assert_eq!(reply.headers[header::CONTENT_TYPE], "application/json");
        let run_id = reply.json()["run_id"].as_str().unwrap().to_owned();
        let export = send(
            &app,
            "GET",
            &format!("/api/v2/runs/{run_id}/export"),
            &[("accept", "application/json")],
            Body::empty(),
        )
        .await;
        #[derive(serde::Deserialize)]
        struct Export<'a> {
            #[serde(borrow)]
            result: &'a RawValue,
        }
        let export: Export<'_> = serde_json::from_slice(&export.body).unwrap();
        assert_eq!(export.result.get().as_bytes(), &reply.body[..], "{path}");
    }
}

/// A network of the size of GasLib-4197 (4 197 nodes, 4 466 elements), with
/// the fields the editor sends back.
fn large_network(document: &Value) -> Value {
    let mut network = document["network"].clone();
    let node = |id: String, kind: &str, index: usize| {
        json!({
            "coordinates": {"latitude_deg": 47.5 + index as f64 * 1.37e-4, "longitude_deg": 8.79 + index as f64 * 2.11e-4},
            "elevation_m": 0.0, "id": id, "kind": kind,
            "mass_flow_bounds_kg_s": {"max": 3333.333333333334, "min": -3333.333333333334},
            "pressure_bounds_pa_abs": {"max": 10101325.0, "min": 101325.0}
        })
    };
    let pipe = |index: usize, from: &str, to: &str| {
        json!({
            "diameter_m": 0.3, "from": from, "heat_transfer_w_m2_k": 2.0, "id": format!("pipe_{index}"),
            "kind": "pipe", "length_m": 2049.06969634 + index as f64 * 1e-3,
            "mass_flow_bounds_kg_s": {"max": 3333.333333333334, "min": -3333.333333333334},
            "pressure_max_pa_abs": 20000000.0, "roughness_m": 0.0001, "to": to
        })
    };
    let ids: Vec<String> = std::iter::once("source".to_owned())
        .chain((1..4196).map(|index| format!("innode_{index}")))
        .chain(std::iter::once("sink".to_owned()))
        .collect();
    let mut nodes: Vec<Value> = network["nodes"].as_array().unwrap().clone();
    for (index, id) in ids.iter().enumerate().skip(1).take(4195) {
        nodes.push(node(id.clone(), if index % 4 == 0 { "exit" } else { "interior" }, index));
    }
    let mut edges = Vec::new();
    for index in 0..ids.len() - 1 {
        edges.push(pipe(index + 1, &ids[index], &ids[index + 1]));
    }
    for chord in 0..4466 - edges.len() {
        let start = 1 + chord * 15;
        edges.push(pipe(4197 + chord, &ids[start], &ids[start + 3]));
    }
    network["nodes"] = json!(nodes);
    network["edges"] = json!(edges);
    network
}

#[tokio::test]
async fn the_editor_saves_a_network_of_the_largest_size_and_errors_stay_structured() {
    let (_dir, app) = fixture();
    let form = ("content-type", "multipart/form-data; boundary=limite");
    let imported = send(&app, "POST", "/api/v2/networks/import", &[form], import_form()).await;
    assert_eq!(imported.status, StatusCode::CREATED);
    let document = imported.json()["document"].clone();
    let path = format!("/api/v2/networks/{}", document["network_id"].as_str().unwrap());
    let network = large_network(&document);
    assert_eq!(network["nodes"].as_array().unwrap().len(), 4197);
    assert_eq!(network["edges"].as_array().unwrap().len(), 4466);
    let body = json!({"base_sha256": document["network_sha256"], "network": network}).to_string();
    // Measured on GasLib-4197 itself: 2 260 485 octets.
    assert!(body.len() > 2 * 1024 * 1024, "{}", body.len());
    let length = body.len().to_string();
    let reply = send(&app, "PUT", &path, &[JSON, ("content-length", &length)], body).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", String::from_utf8_lossy(&reply.body[..reply.body.len().min(500)]));
    assert_eq!(reply.json()["network"]["nodes"].as_array().unwrap().len(), 4197);

    // A declared body above the route's limit: refused before reading, in French.
    let oversized = (33 * 1024 * 1024).to_string();
    let reply = send(&app, "PUT", &path, &[JSON, ("content-length", &oversized)], "{}").await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.headers[header::CONTENT_TYPE], "application/json");
    let error = reply.json();
    assert_eq!(error["field"], "request");
    assert_eq!(error["reason"], "requête de 33 Mio au-delà de la limite de 32 Mio de cette route");
    // A chunked body cut by the limit keeps the structured format.
    let reply = send(
        &app,
        "POST",
        "/api/v2/studies/reservoir",
        &[JSON],
        Body::from_stream(futures_util::stream::iter([Ok::<_, std::io::Error>(
            vec![b' '; 3 * 1024 * 1024],
        )])),
    )
    .await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.json()["field"], "request");

    // Rejected JSON: French prefix, serde path kept.
    let mut typo = steady();
    typo["closure"]["inconnu"] = json!(1);
    let reply = send(&app, "POST", "/api/v2/simulate/steady", &[JSON], typo.to_string()).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let reason = reply.json()["reason"].as_str().unwrap().to_owned();
    assert!(reason.starts_with("JSON invalide : "), "{reason}");
    assert!(reason.contains("inconnu") && !reason.contains("Failed to"), "{reason}");
    let reply = send(&app, "POST", "/api/v2/simulate/steady", &[JSON], "{").await;
    assert!(reply.json()["reason"].as_str().unwrap().starts_with("JSON mal formé : "));
    let reply = send(&app, "POST", "/api/v2/simulate/steady", &[], steady().to_string()).await;
    assert_eq!(reply.json()["reason"], "en-tête Content-Type: application/json attendu");

    // Extractor rejections outside the handlers keep the same format: here a
    // WebSocket handshake without its headers.
    let reply = send(&app, "GET", "/api/v2/runs/absent/stream", &[], Body::empty()).await;
    assert!(reply.status.is_client_error());
    assert_eq!(reply.headers[header::CONTENT_TYPE], "application/json");
    assert!(reply.json()["reason"].as_str().unwrap().starts_with("requête refusée : "));
}
