use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use gazflow_server::{api::create_v2_router, store::ScenarioRepo};
use serde_json::{Value, json};
use tower::ServiceExt;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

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

fn router(data: &Path, db: &Path, datasets: &[&str]) -> Router {
    create_v2_router(
        datasets.iter().map(|name| (*name).to_owned()).collect(),
        data.into(),
        1,
        ScenarioRepo::open(Some(db)).unwrap(),
    )
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    media: &str,
    body: impl Into<Body>,
) -> (StatusCode, HeaderMap, Bytes) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, media)
        .body(body.into())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        to_bytes(body, usize::MAX).await.unwrap(),
    )
}

fn read_pieces(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            (file.name().to_owned(), bytes)
        })
        .collect()
}

fn rezip(pieces: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in pieces {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[tokio::test]
async fn persisted_study_replays_after_restart_on_a_fresh_network() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("original.db");
    fs::write(temp.path().join("synthetic.net"), NETWORK).unwrap();
    let app = router(temp.path(), &db, &["synthetic"]);
    let request = json!({
        "network_id": "synthetic",
        "calendar_origin": {
            "start_utc": "2025-10-25T04:00:00Z",
            "source": "Journée gazière déclarée le 2025-10-25 à 06:00 dans Europe/Paris (UTC+02:00)."
        },
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"step_control": {"adaptive": false, "max_seconds": 10}},
        "closure": {
            "temperature_k": 288.15,
            "mole_fractions": {"CH4": 1.0},
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
        },
        "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
        "delivery": "batch",
        "duration_s": 20,
        "boundary_profiles": {},
        "output_mode": "requested",
        "output_times_s": [-0.0]
    });
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/v2/simulate/transient",
        "application/json",
        request.to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let before: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(before["status"], "converged", "{before}");
    assert_eq!(before["calendar_origin"], request["calendar_origin"]);
    assert_eq!(before["accepted_step_count"], 2);
    assert_eq!(before["accepted_steps"].as_array().unwrap().len(), 1);
    let id = before["run_id"].as_str().unwrap();
    let study_path = format!("/api/v2/runs/{id}/study");
    drop(app);
    fs::remove_file(temp.path().join("synthetic.net")).unwrap();

    let reopened = router(temp.path(), &db, &[]);
    let (status, headers, archive) = send(
        &reopened,
        "GET",
        &study_path,
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/zip");
    let pieces = read_pieces(&archive);
    assert_eq!(pieces.len(), 6);
    let calendar: Value = serde_json::from_slice(&pieces["calendar.json"]).unwrap();
    assert_eq!(calendar["output_times_s"], json!([]));
    assert_eq!(calendar["accepted_times_s"], json!([10.0, 20.0]));
    let scenario: Value = serde_json::from_slice(&pieces["scenario.json"]).unwrap();
    assert_eq!(
        scenario["start_utc"],
        request["calendar_origin"]["start_utc"]
    );
    assert_eq!(scenario["source"], request["calendar_origin"]["source"]);
    assert!(scenario["request"].get("calendar_origin").is_none());
    assert!(scenario["request"].get("network_id").is_none());
    assert!(scenario["request"]["closure"]["max_cell_length_m"].is_number());

    let replay_db = temp.path().join("clean.db");
    let app = router(temp.path(), &replay_db, &[]);
    let (status, before_headers, body) = send(
        &app,
        "POST",
        "/api/v2/studies/replay",
        "application/zip",
        archive,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let after: Value = serde_json::from_slice(&body).unwrap();
    assert_ne!(after["run_id"], before["run_id"]);
    for field in [
        "status",
        "accepted_step_count",
        "accepted_steps",
        "model_stamp",
        "last_accepted_time_s",
        "calendar_origin",
    ] {
        assert_eq!(after[field], before[field], "{field}");
    }
    assert!(before["summary"].is_object());
    assert_eq!(after["summary"], before["summary"]);
    let location = before_headers[header::LOCATION].to_str().unwrap();
    assert_eq!(
        location,
        format!("/api/v2/runs/{}/export", after["run_id"].as_str().unwrap())
    );
    let (status, _, body) = send(&app, "GET", location, "application/json", Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    let legacy: Value = serde_json::from_slice(&body).unwrap();
    assert_ne!(legacy["network_id"], "synthetic");
    assert_eq!(legacy["result"], after);

    let new_study_path = format!("/api/v2/runs/{}/study", after["run_id"].as_str().unwrap());
    let (status, _, replayed_archive) = send(
        &app,
        "GET",
        &new_study_path,
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let replayed_pieces = read_pieces(&replayed_archive);
    let replayed_scenario: Value =
        serde_json::from_slice(&replayed_pieces["scenario.json"]).unwrap();
    assert_eq!(replayed_scenario["start_utc"], scenario["start_utc"]);
    assert_eq!(replayed_scenario["source"], scenario["source"]);

    let replay_id = legacy["network_id"].as_str().unwrap();
    assert!(replay_id.starts_with("replay-network-"));
    let network_path = format!("/api/v2/networks/{replay_id}");
    let (status, _, hot_network) = send(
        &app,
        "GET",
        &network_path,
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    drop(app);
    let app = router(temp.path(), &replay_db, &[]);
    let (status, _, cold_network) = send(
        &app,
        "GET",
        &network_path,
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&cold_network)
    );
    assert_eq!(
        cold_network, hot_network,
        "the archived network survives a restart"
    );

    // Loading by exact identifier must not enumerate persisted networks globally.
    let (status, _, catalog) = send(
        &app,
        "GET",
        "/api/v2/networks",
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let catalog: Value = serde_json::from_slice(&catalog).unwrap();
    assert_eq!(catalog["networks"], json!([]));

    // An instance with a separate repository cannot resolve the identifier.
    let foreign = router(temp.path(), &temp.path().join("foreign.db"), &[]);
    let (status, _, _) = send(
        &foreign,
        "GET",
        &network_path,
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mut cold_request = request.clone();
    cold_request["network_id"] = json!(replay_id);
    let (status, _, cold_result) = send(
        &app,
        "POST",
        "/api/v2/simulate/transient",
        "application/json",
        cold_request.to_string(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&cold_result)
    );
    let cold_result: Value = serde_json::from_slice(&cold_result).unwrap();
    assert_eq!(cold_result["model_stamp"], after["model_stamp"]);
    assert_eq!(cold_result["summary"], after["summary"]);

    let doc: Value = serde_json::from_slice(&cold_network).unwrap();
    let (status, _, _) = send(
        &app,
        "PUT",
        &network_path,
        "application/json",
        json!({"base_sha256": doc["network_sha256"], "network": doc["network"]}).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let mut altered = pieces.clone();
    altered.get_mut("network.json").unwrap().push(b' ');
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/v2/studies/replay",
        "application/zip",
        rezip(&altered),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap()["field"],
        "network.json"
    );

    // A small payload declaring an excessive uncompressed size must fail before reading it.
    let mut oversized = rezip(&pieces);
    let first = oversized
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .unwrap();
    oversized[first + 24..first + 28].copy_from_slice(&((64u32 << 20) + 1).to_le_bytes());
    let (status, _, _) = send(
        &app,
        "POST",
        "/api/v2/studies/replay",
        "application/zip",
        oversized,
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);

    let mut wrong_path = pieces;
    let network = wrong_path.remove("network.json").unwrap();
    wrong_path.insert("../network.json".to_owned(), network);
    let (status, _, _) = send(
        &app,
        "POST",
        "/api/v2/studies/replay",
        "application/zip",
        rezip(&wrong_path),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, body) = send(
        &app,
        "GET",
        "/api/v2/runs",
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // Only the replay and its explicit rerun after reopening should have been stored.
    let runs: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(runs.len(), 2);
    assert_ne!(after["run_id"], cold_result["run_id"]);
    for expected in [after, cold_result] {
        assert!(runs.iter().any(|item| item["run_id"] == expected["run_id"]));
    }
}

/// Archive of a 60 s isothermal or default study on `synthetic`, with the published result.
async fn archived_study(app: &Router, pipe_storage: Option<&str>) -> (Value, Vec<u8>) {
    let mut request = json!({
        "network_id": "synthetic",
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"step_control": {"adaptive": false, "max_seconds": 10}},
        "closure": {
            "temperature_k": 288.15,
            "mole_fractions": {"CH4": 1.0},
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
        },
        "initial": {"method": "steady", "conditions": {
            "pressure_pa_abs": {"source": 5e6}, "mass_injection_kg_s": {"sink": -20}}},
        "delivery": "batch",
        "duration_s": 60,
        "boundary_profiles": {"mass_injection_kg_s": {"sink": {"interpolation": "linear",
            "points": [{"time_s": 0, "value": -20}, {"time_s": 10, "value": -60}]}}},
        "output_mode": "requested",
        "output_times_s": [60]
    });
    if let Some(law) = pipe_storage {
        request["model_options"]["pipe_storage"] = json!(law);
    }
    let (status, _, body) = send(
        app,
        "POST",
        "/api/v2/simulate/transient",
        "application/json",
        request.to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let run: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(run["status"], "converged", "{run}");
    let path = format!("/api/v2/runs/{}/study", run["run_id"].as_str().unwrap());
    let (status, _, archive) = send(app, "GET", &path, "application/zip", Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    (run, archive.to_vec())
}

/// Before the thermal relaxation became the default, a scenario omitted the isothermal law,
/// then the default. Such an archive replays with the isothermal storage it was computed with,
/// and an archive written since names the default law explicitly.
#[tokio::test]
async fn an_archive_without_a_storage_law_replays_with_the_isothermal_storage() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("synthetic.net"), NETWORK).unwrap();
    let app = router(temp.path(), &temp.path().join("runs.db"), &["synthetic"]);
    let scenario_of = |archive: &[u8]| -> Value {
        serde_json::from_slice(&read_pieces(archive)["scenario.json"]).unwrap()
    };
    let (default_run, default_archive) = archived_study(&app, None).await;
    assert_eq!(
        default_run["model_stamp"]["model_options"]["pipe_storage"],
        "thermal_relaxation"
    );
    assert_eq!(
        scenario_of(&default_archive)["request"]["model_options"]["pipe_storage"],
        "thermal_relaxation"
    );
    let (isothermal_run, isothermal_archive) = archived_study(&app, Some("isothermal")).await;
    assert_ne!(isothermal_run["summary"], default_run["summary"]);

    // Rewrite the isothermal archive as the earlier version wrote it, without the law.
    let mut pieces = read_pieces(&isothermal_archive);
    let mut scenario = scenario_of(&isothermal_archive);
    let options = scenario["request"]["model_options"].as_object_mut().unwrap();
    assert_eq!(options.remove("pipe_storage"), Some(json!("isothermal")));
    let solver = scenario["request"]["solver_options"].as_object_mut().unwrap();
    assert_eq!(solver.remove("composition_coupling"), Some(json!("predicted")));
    let bytes = serde_json::to_vec(&scenario).unwrap();
    let mut manifest: Value = serde_json::from_slice(&pieces["manifest.json"]).unwrap();
    manifest["sha256"]["scenario.json"] =
        json!(gazflow_core::result::Fingerprint::from_bytes(&bytes).as_str());
    pieces.insert("scenario.json".into(), bytes);
    pieces.insert("manifest.json".into(), serde_json::to_vec(&manifest).unwrap());

    let replay_app = router(temp.path(), &temp.path().join("replay.db"), &[]);
    let (status, _, body) = send(
        &replay_app,
        "POST",
        "/api/v2/studies/replay",
        "application/zip",
        rezip(&pieces),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let replayed: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(replayed["model_stamp"]["model_options"]["pipe_storage"], "isothermal");
    assert_eq!(
        replayed["model_stamp"]["solver_options"]["composition_coupling"],
        "lagged"
    );
    let path = format!("/api/v2/runs/{}/study", replayed["run_id"].as_str().unwrap());
    let (status, _, archive) = send(&replay_app, "GET", &path, "application/zip", Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        scenario_of(&archive)["request"]["solver_options"]["composition_coupling"],
        "lagged"
    );
    assert_eq!(replayed["summary"], isothermal_run["summary"]);
    assert_eq!(replayed["accepted_steps"], isothermal_run["accepted_steps"]);
}

#[tokio::test]
async fn pre_migration_result_remains_readable_without_study_archive() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("old.db");
    let examples: Value = serde_json::from_str(include_str!(
        "../../../../docs/contracts/v2/steady-examples.json"
    ))
    .unwrap();
    let old = &examples["converged_response"];
    let result_id = old["run_id"].as_str().unwrap();
    {
        let connection = rusqlite::Connection::open(&db).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE v2_runs (
                id TEXT PRIMARY KEY NOT NULL, network_id TEXT NOT NULL,
                study_kind TEXT NOT NULL, result_json TEXT NOT NULL
            );",
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO v2_runs VALUES (?1, 'historical', 'steady', ?2)",
                rusqlite::params![result_id, old.to_string()],
            )
            .unwrap();
    }
    let app = router(temp.path(), &db, &[]);
    let (status, _, export) = send(
        &app,
        "GET",
        &format!("/api/v2/runs/{result_id}/export"),
        "application/json",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_slice::<Value>(&export).unwrap()["result"],
        *old
    );
    let (status, _, returned) = send(
        &app,
        "POST",
        "/api/v2/exports/read",
        "application/json",
        export.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(returned, export);
    let (status, _, _) = send(
        &app,
        "GET",
        &format!("/api/v2/runs/{result_id}/study"),
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_calendar_origin_reports_a_contextual_input_error() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("calendar.db");
    let app = router(temp.path(), &db, &[]);
    let long = "x".repeat(257);
    for (date, source, field) in [
        (
            "2025-02-29T04:00:00Z",
            "Europe/Paris",
            "calendar_origin.start_utc",
        ),
        (
            "2025-10-25T06:00:00+02:00",
            "Europe/Paris",
            "calendar_origin.start_utc",
        ),
        ("2025-10-25T04:00:00Z", "   ", "calendar_origin.source"),
        (
            "2025-10-25T04:00:00Z",
            "source\nlocale",
            "calendar_origin.source",
        ),
        (
            "2025-10-25T04:00:00Z",
            long.as_str(),
            "calendar_origin.source",
        ),
    ] {
        let request = json!({
            "network_id": "synthetic",
            "calendar_origin": {"start_utc": date, "source": source},
            "preset": "gaz_h",
            "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
            "delivery": "batch",
            "duration_s": 20,
            "boundary_profiles": {}
        });
        let (status, _, body) = send(
            &app,
            "POST",
            "/api/v2/simulate/transient",
            "application/json",
            request.to_string(),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "{}",
            String::from_utf8_lossy(&body)
        );
        let error: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(error["field"], field);
    }
}

async fn campaign_call(
    app: &Router,
    method: &str,
    tail: &str,
    input: &Value,
    expected: StatusCode,
) -> Value {
    let (status, _, bytes) = send(
        app,
        method,
        &format!("/api/v2/jobs{tail}"),
        "application/json",
        input.to_string(),
    )
    .await;
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&bytes));
    serde_json::from_slice(&bytes).unwrap()
}

async fn wait_for_terminal(app: &Router) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let view = campaign_call(app, "GET", "/cold", &Value::Null, StatusCode::OK).await;
            if !matches!(view["status"].as_str(), Some("running" | "queued")) {
                return view;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("worker did not finish")
}

#[tokio::test]
async fn durable_job_reconstructs_a_verified_prefix_after_process_loss() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("jobs.db");
    fs::write(temp.path().join("synthetic.net"), NETWORK).unwrap();
    let app = router(temp.path(), &db, &["synthetic"]);
    let mut study = json!({
        "model_options":{"eos":"ideal_gas","friction":"nikuradse"},
        "solver_options":{"step_control":{"adaptive":false,"max_seconds":10}},
        "closure":{"temperature_k":288.15,"mole_fractions":{"CH4":1.0},
           "eos":{"model":"ideal_gas","cp_j_kg_k":2200.0,"specific_gas_constant_j_kg_k":518.0}},
        "initial":{"method":"steady","conditions":{"pressure_pa_abs":{"source":5e6}}},
        "duration_s":350,"boundary_profiles":{},"output_mode":"requested","output_times_s":[50,210,350]
    });
    study["network_id"] = json!("synthetic");
    study["delivery"] = json!("stream");
    campaign_call(
        &app,
        "POST",
        "",
        &json!({"id":"cold","request":study}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    study["delivery"] = json!("batch");
    let mut request = json!({"id":"cold","request":study});
    for _ in 0..2 {
        campaign_call(&app, "POST", "", &request, StatusCode::ACCEPTED).await;
    }
    request["request"]["duration_s"] = json!(370);
    campaign_call(&app, "POST", "", &request, StatusCode::CONFLICT).await;
    let job = wait_for_terminal(&app).await;
    assert_eq!(job["status"], "completed", "{job}");
    assert_eq!(job["attempts"], 1);
    assert_eq!(job["block_count"], 3);
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/v2/simulate/transient",
        "application/json",
        study.to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut expected: Value = serde_json::from_slice(&body).unwrap();
    let outputs = expected
        .as_object_mut()
        .unwrap()
        .remove("accepted_steps")
        .unwrap();
    expected["run_id"] = json!("cold");
    assert_eq!(job["result"], expected);
    let page = campaign_call(
        &app,
        "GET",
        "/cold/blocks?limit=1",
        &Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(page["next_after"], 1);
    campaign_call(
        &app,
        "GET",
        "/cold/blocks?limit=0",
        &Value::Null,
        StatusCode::BAD_REQUEST,
    )
    .await;
    drop(app);
    // Simulate process loss with the first commit durable and the original catalogue gone.
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("BEGIN IMMEDIATE;
      DELETE FROM v2_job_blocks WHERE number>1;
      UPDATE v2_jobs SET blocks=1,status='running',result=NULL,finished_at=NULL,owner='stale',lease_until=0;
      COMMIT;").unwrap();
    let cold = router(temp.path(), &db, &[]);
    let restored = wait_for_terminal(&cold).await;
    assert_eq!(restored["attempts"], 2);
    assert_eq!(restored["result"], expected);
    let all = campaign_call(&cold, "GET", "/cold/blocks", &Value::Null, StatusCode::OK).await;
    let blocks = all["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0], page["blocks"][0]);
    for entry in blocks {
        let block = &entry["block"];
        let outputs = block["outputs"].as_array().unwrap();
        let prefixes = block["output_prefix_sha256"].as_array().unwrap();
        assert_eq!(prefixes.len(), outputs.len());
        let last_time = block["times_s"].as_array().unwrap().last().unwrap();
        for (output, prefix) in outputs.iter().zip(prefixes) {
            assert_eq!(prefix.as_str().unwrap().len(), 64);
            assert_eq!(
                prefix == &block["checkpoint_sha256"],
                &output["time_s"] == last_time
            );
        }
    }
    let samples: Vec<_> = blocks
        .iter()
        .flat_map(|b| b["block"]["outputs"].as_array().unwrap())
        .collect();
    assert_eq!(json!(samples), outputs);
    let times: Vec<_> = blocks
        .iter()
        .flat_map(|b| b["block"]["times_s"].as_array().unwrap())
        .map(|v| v.as_f64().unwrap() as i32)
        .collect();
    assert_eq!(times, (1..=35).map(|i| i * 10).collect::<Vec<_>>());
    // A block stored by an older server remains readable, with no fabricated proof.
    let mut legacy = blocks[0]["block"].clone();
    legacy
        .as_object_mut()
        .unwrap()
        .remove("output_prefix_sha256");
    conn.execute(
        "UPDATE v2_job_blocks SET data=?1 WHERE number=1",
        [legacy.to_string()],
    )
    .unwrap();
    let old = campaign_call(&cold, "GET", "/cold/blocks", &Value::Null, StatusCode::OK).await;
    assert_eq!(old["blocks"][0]["block"], legacy);
    drop(cold);
    conn.execute_batch(
        "BEGIN IMMEDIATE;
      UPDATE v2_job_blocks SET data='{}' WHERE number=1;
      UPDATE v2_jobs SET status='running',result=NULL,finished_at=NULL,owner='stale',lease_until=0;
      COMMIT;",
    )
    .unwrap();
    let corrupt = router(temp.path(), &db, &[]);
    let refused = wait_for_terminal(&corrupt).await;
    assert_eq!(refused["status"], "failed");
    assert!(
        refused["result"]["reason"]
            .as_str()
            .unwrap()
            .contains("bloc 1")
    );
    assert_eq!(refused["block_count"], 3);
}
