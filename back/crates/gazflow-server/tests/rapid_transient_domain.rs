use std::fs;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use gazflow_server::{api::create_v2_router, store::ScenarioRepo};
use serde_json::{Value, json};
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
    let app = create_v2_router(
        vec!["synthetic".into()],
        dir.path().into(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    (dir, app)
}

fn study(flow: f64) -> Value {
    json!({
        "network_id": "synthetic", "duration_s": 10.0, "delivery": "batch",
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"integrator":"implicit_euler", "step_control": {"adaptive": false, "max_seconds": 10}},
        "closure": {
            "temperature_k": 300.0, "mole_fractions": {"CH4": 1.0},
            "eos": {"model":"ideal_gas", "cp_j_kg_k":1750.0, "specific_gas_constant_j_kg_k":500.0},
            "max_cell_length_m": 1000.0
        },
        "initial": {
            "method":"supplied",
            "pressure_pa_abs":{"source":5e6,"sink":5e6},
            "pipe_profiles":{"pipe":[
                {"position_m":0, "pressure_pa_abs":5e6, "mass_flow_kg_s":flow},
                {"position_m":1000, "pressure_pa_abs":5e6, "mass_flow_kg_s":flow}
            ]},
            "conditions":{"pressure_pa_abs":{"source":5e6}, "mass_injection_kg_s":{"sink":-flow}}
        },
        "boundary_profiles":{}
    })
}

async fn send(app: &Router, path: &str, body: Value, expected: StatusCode) -> Value {
    let request = Request::builder()
        .method(if body.is_null() { "GET" } else { "POST" })
        .uri(format!("/api/v2/{path}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(
        status,
        expected,
        "{path}: {}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn explicit_unsupported_physics_cannot_create_a_run_or_job() {
    let (_dir, app) = fixture();
    let mut phase = study(0.0);
    phase["closure"]["phase"] = json!("two_phase");
    let mut liquid = study(0.0);
    liquid["initial"]["pipe_profiles"]["pipe"][0]["liquid_volume_fraction"] = json!(0.1);
    let mut rupture = study(0.0);
    rupture["events"] = json!([{"time_s":5,"element_id":"pipe","action":"rupture"}]);
    for (batch, field, reason) in [
        (phase, "phase", "gaz monophasique"),
        (liquid, "liquid_volume_fraction", "gaz monophasique"),
        (rupture, "rupture", "conduite intacte"),
    ] {
        let mut stream = batch.clone();
        stream["delivery"] = json!("stream");
        let job = json!({"id":"invalid","request":batch});
        for (path, body) in [
            ("simulate/transient", batch),
            ("simulate/transient", stream),
            ("jobs", job),
        ] {
            let error = send(&app, path, body, StatusCode::BAD_REQUEST).await;
            assert_eq!(error["field"], "request");
            let message = error["reason"].as_str().unwrap();
            assert!(
                message.contains(field) && message.contains(reason),
                "{error}"
            );
            assert!(error.get("run_id").is_none());
        }
    }
    send(&app, "jobs/invalid", Value::Null, StatusCode::NOT_FOUND).await;
    assert_eq!(
        send(&app, "runs", Value::Null, StatusCode::OK).await,
        json!([])
    );
}

#[tokio::test]
async fn unrelated_schema_errors_keep_their_own_diagnostics() {
    let (_dir, app) = fixture();
    let mut typo = study(0.0);
    typo["closure"]["unrelated"] = json!(1);
    let mut event = study(0.0);
    event["events"] = json!([{"time_s":5,"element_id":"pipe","action":"unknown_action"}]);
    for (request, detail) in [
        (typo, "unknown field `unrelated`"),
        (event, "unknown variant `unknown_action`"),
    ] {
        let error = send(&app, "simulate/transient", request, StatusCode::BAD_REQUEST).await;
        assert!(
            error["reason"].as_str().unwrap().contains(detail),
            "{error}"
        );
    }
}

#[tokio::test]
async fn numeric_step_limit_and_subsonic_domain_are_distinct_diagnostics() {
    let (_dir, app) = fixture();
    let nominal = send(&app, "simulate/transient", study(0.0), StatusCode::OK).await;
    assert_eq!(nominal["status"], "converged", "{nominal}");
    assert_eq!(nominal["last_accepted_time_s"], 10.0);

    // One ideal gas cell. At rest the inverse CFL floor is 1000 / (2 sqrt(500 * 300)) s.
    let mut short = study(0.0);
    short["duration_s"] = json!(0.2);
    // Synthetic inadmissible initial state, |u| > sqrt(R T). No accident is simulated.
    let sonic_flow =
        std::f64::consts::PI * 0.5_f64.powi(2) / 4.0 * 5e6 / (500.0_f64 * 300.0).sqrt();
    for (request, reason) in [
        (short, "inverse CFL"),
        (
            study(1.1 * sonic_flow),
            "subsonic isothermal characteristic speed",
        ),
    ] {
        let run = send(&app, "simulate/transient", request, StatusCode::OK).await;
        assert_eq!(run["status"], "ill_posed", "{run}");
        let message = run["reason"].as_str().unwrap();
        assert!(
            message.contains(reason) && message.contains("pipe[1]"),
            "{run}"
        );
        assert_eq!(run["accepted_step_count"], 0);
        assert!(run["last_accepted_time_s"].is_null());
        assert_eq!(run["accepted_steps"], json!([]));
    }
}
