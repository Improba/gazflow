use super::*;

const PATH: &str = "/studies/vessel";

fn air() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../docs/science/validation/transient/e06/cuve/etude/air.json"
    ))
    .unwrap()
}

#[tokio::test]
async fn isolated_vessel_returns_both_series_and_the_same_threshold_as_the_local_study() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let study = air();
    let expected: gazflow_study::vessel::Study = serde_json::from_value(study.clone()).unwrap();
    let reply = json_request(&router, PATH, "POST", study.clone(), StatusCode::OK).await;
    assert_eq!(
        reply,
        serde_json::to_value(expected.compare().unwrap()).unwrap()
    );
    assert_eq!(reply["method"], "isolated_vessel_comparison/v1");
    assert_eq!(reply["adiabatic"]["samples"].as_array().unwrap().len(), 121);
    save_http_example("vessel-request", &study);
    save_http_example("vessel", &reply);
}

#[tokio::test]
async fn vessel_rejects_network_and_accident_requests_and_invalid_limits_without_partial_results() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    for (key, value) in [
        ("network_id", json!("A")),
        ("phase", json!("two_phase")),
        ("events", json!([{"action":"rupture"}])),
        ("gamma", json!(1.01)),
        ("wall_conductance_w_k", json!(null)),
        ("wall_conductance_w_k", json!(0)),
        ("wall_conductance_w_k", json!(-10)),
        ("area_m2", json!(0)),
        ("target_pa_abs", json!(101325)),
        ("target_pa_abs", json!(1000000)),
        ("back_pressure_pa_abs", json!(1100000)),
        ("duration_s", json!(10000)),
        ("temperature_k", json!(-1)),
    ] {
        let mut study = air();
        study[key] = value;
        let error = json_request(&router, PATH, "POST", study, StatusCode::BAD_REQUEST).await;
        assert!(error["field"].is_string() && error.get("adiabatic").is_none());
    }
    let mut study = air();
    study["padding"] = json!("x".repeat(16 * 1024));
    json_request(&router, PATH, "POST", study, StatusCode::PAYLOAD_TOO_LARGE).await;
}

#[tokio::test]
async fn finite_exchange_keeps_the_reference_curves_and_tracks_wall_heat() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let mut study = air();
    let base = json_request(&router, PATH, "POST", study.clone(), StatusCode::OK).await;
    assert!(base.get("finite_exchange").is_none());
    study["wall_conductance_w_k"] = json!(20);
    let reply = json_request(&router, PATH, "POST", study, StatusCode::OK).await;
    for key in ["adiabatic", "isothermal"] {
        assert_eq!(base[key], reply[key]);
    }
    let series = &reply["finite_exchange"];
    let samples = series["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 121);
    let target = series["target_s"].as_f64().unwrap();
    assert!((target - 24.36950).abs() < 0.0001);
    assert!((series["sonic_end_s"].as_f64().unwrap() - 20.429896).abs() < 0.001);
    assert_eq!(series.get("equalization_s"), Some(&Value::Null));
    let heat = |s: &Value| s["wall_heat_j"].as_f64().unwrap();
    assert!(samples.windows(2).all(|s| heat(&s[0]) <= heat(&s[1])));
    assert!(heat(&samples[120]) > 0.);
}

#[test]
fn cli_vessel_matches_the_study_and_rejects_bad_inputs_before_output() {
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("vessel.json");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_gazflow-back"))
            .current_dir(dir.path())
            .env_remove("GAZFLOW_ACCESS_FILE")
            .arg("vessel")
            .arg(&file)
            .output()
            .unwrap()
    };
    fs::write(&file, air().to_string()).unwrap();
    let output = run();
    assert!(output.status.success(), "{:?}", output.stderr);
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    let study: gazflow_study::vessel::Study = serde_json::from_value(air()).unwrap();
    assert_eq!(
        response,
        serde_json::to_value(study.compare().unwrap()).unwrap()
    );
    assert!(!dir.path().join("dat").exists());
    for input in ["{}".to_owned(), " ".repeat(16385)] {
        fs::write(&file, input).unwrap();
        let out = run();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}
