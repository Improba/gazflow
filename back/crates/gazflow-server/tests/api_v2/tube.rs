use super::*;
use gazflow_study::tube::Study;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const PATH: &str = "/studies/tube";
const NITROGEN: &str =
    include_str!("../../../../../docs/science/validation/transient/e06/tube49/azote.json");

#[tokio::test]
async fn isolated_tube_serves_the_local_report_without_creating_a_run() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let mut study: Value = serde_json::from_str(NITROGEN).unwrap();
    study["sensors_m"] = json!([123.308, 30.827, 77.0675, 0]);
    let local: Study = serde_json::from_value(study.clone()).unwrap();

    let reply = json_request(&router, PATH, "POST", study.clone(), StatusCode::OK).await;
    assert_eq!(reply, serde_json::to_value(local.solve().unwrap()).unwrap());
    assert_eq!(reply["method"], "isolated_tube_first_return/v1");
    assert_eq!(reply["sensors"][0]["position_m"], 123.308);
    assert_eq!(reply["sensors"][3]["position_m"], 0.0);
    let samples = reply["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 121);
    assert_eq!(samples[0]["time_s"], 0.0);
    assert_eq!(samples[0]["pressures_pa_abs"], json!(vec![5130000.0; 4]));
    assert_eq!(samples[120]["time_s"], reply["horizon_s"]);
    assert_eq!(
        json_request(&router, "/runs", "GET", Value::Null, StatusCode::OK).await,
        json!([])
    );
    save_http_example("tube-request", &study);
    save_http_example("tube", &reply);
}

#[tokio::test]
async fn isolated_tube_refuses_unsupported_inputs_without_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let example: Value = serde_json::from_str(NITROGEN).unwrap();
    for (field, value) in [
        ("network_id", json!("A")),
        ("events", json!([{"action":"rupture"}])),
        ("gas", json!("hydrogen")),
        ("opening_m", json!(123.308)),
        ("back_pressure_pa_abs", json!(3e6)),
        ("sensors_m", json!([])),
        ("sensors_m", json!([1, 2, 3, 4, 5, 6, 7, 8, 9])),
        ("sensors_m", json!([0, 0])),
        ("sensors_m", json!([61.654])),
        ("sensors_m", json!([124])),
    ] {
        let mut study = example.clone();
        study[field] = value;
        let error = json_request(&router, PATH, "POST", study, StatusCode::BAD_REQUEST).await;
        assert!(error["field"].is_string(), "{field}: {error}");
        assert!(error["reason"].is_string());
        assert!(error.get("samples").is_none());
    }

    let mut oversized = example;
    oversized["padding"] = json!("x".repeat(16 * 1024));
    let error = json_request(
        &router,
        PATH,
        "POST",
        oversized,
        StatusCode::PAYLOAD_TOO_LARGE,
    )
    .await;
    assert_eq!(error["field"], "request");
}

#[test]
fn cli_tube_accepts_file_and_stdin_and_refuses_invalid_or_protected_calls() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("azote.json");
    fs::write(&file, NITROGEN).unwrap();
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_gazflow-back"));
        command
            .current_dir(dir.path())
            .env_remove("GAZFLOW_ACCESS_FILE")
            .arg("tube");
        command
    };

    let expected: Study = serde_json::from_str(NITROGEN).unwrap();
    let local = command().arg(&file).output().unwrap();
    assert!(
        local.status.success(),
        "{}",
        String::from_utf8_lossy(&local.stderr)
    );
    let response: Value = serde_json::from_slice(&local.stdout).unwrap();
    assert_eq!(
        response,
        serde_json::to_value(expected.solve().unwrap()).unwrap()
    );

    let mut child = command()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(NITROGEN.as_bytes())
        .unwrap();
    let stdin = child.wait_with_output().unwrap();
    assert!(
        stdin.status.success(),
        "{}",
        String::from_utf8_lossy(&stdin.stderr)
    );
    assert_eq!(stdin.stdout, local.stdout);
    assert!(!dir.path().join("dat").exists());

    let protected = command()
        .env("GAZFLOW_ACCESS_FILE", dir.path().join("access.json"))
        .arg(&file)
        .output()
        .unwrap();
    assert!(!protected.status.success());
    assert!(protected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&protected.stderr).contains("mode protégé"));

    for input in [
        "{".to_owned(),
        NITROGEN.replace("100000", "3000000"),
        " ".repeat(16 * 1024 + 1),
    ] {
        fs::write(&file, input).unwrap();
        let out = command().arg(&file).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
