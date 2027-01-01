use super::*;

#[tokio::test]
async fn convective_transient_steady_start_matches_the_convective_steady_endpoint() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let mut study = json!({
        "network_id": imported["document"]["network_id"],
        "model_options": {"eos": "ideal_gas", "convective_term": true},
        "solver_options": {"relative_tolerance": 1e-12},
        "closure": {
            "temperature_k": 288.15,
            "mole_fractions": {"CH4": 1.0},
            "max_cell_length_m": 100.0,
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
        }
    });
    let conditions = json!({
        "pressure_pa_abs": {"source": 5e6},
        "mass_injection_kg_s": {"sink": -110.0}
    });
    let mut steady_request = study.clone();
    steady_request["conditions"] = conditions.clone();
    let steady = json_request(
        &app,
        "/simulate/steady",
        "POST",
        steady_request,
        StatusCode::OK,
    )
    .await;
    assert_eq!(steady["status"], "converged", "{steady}");
    assert_eq!(
        steady["model_stamp"]["model_options"]["convective_term"],
        true
    );

    study["initial"] = json!({"method": "steady", "conditions": conditions});
    study["delivery"] = json!("batch");
    study["duration_s"] = json!(10.0);
    study["boundary_profiles"] = json!({});
    study["output_times_s"] = json!([10.0]);
    let transient = json_request(&app, "/simulate/transient", "POST", study, StatusCode::OK).await;
    assert_eq!(transient["status"], "converged", "{transient}");
    assert_eq!(
        transient["model_stamp"]["model_options"]["convective_term"],
        true
    );
    let before = steady["values"]["pressure_pa_abs"]["sink"]
        .as_f64()
        .unwrap();
    let after = transient["accepted_steps"][0]["pressure_pa_abs"]["sink"]
        .as_f64()
        .unwrap();
    assert!((before - after).abs() < 1e-5, "{before} Pa / {after} Pa");
}

#[tokio::test]
async fn long_transient_exports_can_be_reopened_within_the_upload_limit() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let step_count = 8192;
    let interval_s = 10;
    let run = json_request(
        &app,
        "/simulate/transient",
        "POST",
        json!({
            "network_id": imported["document"]["network_id"],
            "delivery": "batch", "duration_s": step_count * interval_s,
            "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
            "solver_options": {"step_control": {"adaptive": false, "max_seconds": interval_s}},
            "closure": {
                "temperature_k": 288.15,
                "mole_fractions": {"CH4": 1.0},
                "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
            },
            "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
            "boundary_profiles": {
                "pressure_pa_abs": {"source": {"interpolation": "step", "points": [
                    {"time_s": 0, "value": 5e6}
                ]}},
                "mass_injection_kg_s": {"sink": {"interpolation": "step", "points": [
                    {"time_s": 0, "value": 0}
                ]}}
            },
            "output_times_s": (1..=step_count).map(|step| step * interval_s).collect::<Vec<_>>(),
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(run["status"], "converged", "{}", run["reason"]);
    assert_eq!(run["accepted_steps"].as_array().unwrap().len(), step_count);

    let path = format!("/runs/{}/export", run["run_id"].as_str().unwrap());
    let (status, _, export) = send(
        &app,
        &path,
        "GET",
        "application/json",
        "application/json",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(export.len() > 2 * 1024 * 1024);
    let (status, _, reopened) = send(
        &app,
        "/exports/read",
        "POST",
        "application/json",
        "application/json",
        export.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reopened, export);

    let chunk = Bytes::from_static(&[b' '; 64 * 1024]);
    let oversized = Body::from_stream(futures_util::stream::iter(std::iter::repeat_n(
        Ok::<_, std::convert::Infallible>(chunk),
        1025,
    )));
    let (status, _, response) = send(
        &app,
        "/exports/read",
        "POST",
        "application/json",
        "application/json",
        oversized,
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let problem: Value = serde_json::from_slice(&response).unwrap();
    assert_eq!(problem["field"], "request");
}

fn hydraulic_summary(run: &Value) -> &Value {
    let summary = run.get("summary").expect("integral transient summary");
    let accepted = run["accepted_step_count"].as_u64().unwrap();
    assert_eq!(summary["accepted_steps"], accepted);
    assert_eq!(summary["last_accepted_time_s"], run["last_accepted_time_s"]);
    assert_eq!(summary["initial_time_s"], 0.0);
    assert_eq!(
        summary["initial"]["node_pressure_pa_abs"]["coverage"]["complete"],
        1
    );
    let opening = &summary["initial"]["linepack_kg"];
    assert_eq!(
        opening["coverage"],
        json!({"complete": 1, "partial": 0, "missing": 0})
    );
    assert_eq!(opening["min"], opening["max"]);
    assert_eq!(opening["min"]["time_s"], 0.0);
    assert!(opening["min"]["value"].as_f64().unwrap() > 0.0);
    for quantity in [
        "node_pressure_pa_abs",
        "pipe_outlet_flow_kg_s",
        "linepack_kg",
    ] {
        assert_eq!(
            summary["accepted"][quantity]["coverage"],
            json!({"complete": accepted, "partial": 0, "missing": 0})
        );
    }
    assert_eq!(summary["residual"]["coverage"]["complete"], accepted);
    summary
}

fn transient_summary(run: &Value) -> &Value {
    let summary = hydraulic_summary(run);
    let accepted = summary["accepted_steps"].as_u64().unwrap();
    assert!(summary.get("stations").is_none());
    for quantity in ["station_outlet_flow_kg_s", "station_margin"] {
        assert_eq!(
            summary[quantity],
            json!({"min": null, "max": null, "coverage": {
                "complete": 0, "partial": 0, "missing": accepted
            }})
        );
    }
    summary
}

#[tokio::test]
async fn transient_http_stream_and_archive_share_the_accepted_trajectory() {
    use futures_util::StreamExt;
    use tokio_tungstenite::{connect_async, tungstenite::Message};

    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("runs.sqlite");
    let app = api::create_v2_router(
        Vec::new(),
        temp.path().into(),
        2,
        gazflow_server::store::ScenarioRepo::open(Some(&database)).unwrap(),
    );
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network = &imported["document"];
    let mut request = json!({
        "network_id": network["network_id"], "preset": "pure_ch4", "delivery": "batch",
        "duration_s": 120,
        "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
        "boundary_profiles": {
            "pressure_pa_abs": {"source": {"interpolation": "linear", "points": [
                {"time_s": 0, "value": 5e6}, {"time_s": 120, "value": 5e6}
            ]}},
            "mass_injection_kg_s": {"sink": {"interpolation": "step", "points": [
                {"time_s": 0, "value": 0}, {"time_s": 60, "value": 0}
            ]}}
        },
        "output_times_s": [60, 120]
    });
    let batch = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(batch["status"], "converged", "{batch}");
    let summary = transient_summary(&batch);
    assert_eq!(summary["requested_end_s"], 120.0);
    assert_eq!(
        batch["model_stamp"]["network_sha256"],
        network["network_sha256"]
    );
    let steps = batch["accepted_steps"].as_array().unwrap();
    for time in [60.0, 120.0] {
        assert!(steps.iter().any(|step| step["time_s"] == time));
    }
    assert!(steps.iter().all(|step| {
        step["pressure_pa_abs"]["sink"].as_f64().unwrap() > 0.0
            && step["linepack_kg"].as_f64().unwrap() > 0.0
    }));
    save_http_example("transient-batch", &batch);

    let submission = json!({"id":"example","request":request});
    let ticket = json_request(&app, "/jobs", "POST", submission.clone(), StatusCode::ACCEPTED).await;
    assert_eq!(ticket["id"], "example");
    let completed = tokio::time::timeout(std::time::Duration::from_secs(60), async {
        loop {
            let job = json_request(&app, "/jobs/example", "GET", Value::Null, StatusCode::OK).await;
            if !matches!(job["status"].as_str(), Some("queued" | "running")) {
                break job;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }).await.expect("campaign timed out");
    assert_eq!(completed["status"], "completed", "{completed}");
    assert_eq!(completed["result"]["summary"], batch["summary"]);
    let page = json_request(&app, "/jobs/example/blocks", "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(page["blocks"][0]["block"]["outputs"], batch["accepted_steps"]);
    save_http_example("job-submission", &submission);
    save_http_example("job-status", &completed);
    save_http_example("job-page", &page);

    let mut abort = request.clone();
    abort["duration_s"] = json!(120.001);
    let interrupted =
        json_request(&app, "/simulate/transient", "POST", abort, StatusCode::OK).await;
    assert_eq!(interrupted["status"], "ill_posed", "{interrupted}");
    assert_eq!(interrupted["accepted_steps"], batch["accepted_steps"]);
    assert_ne!(
        interrupted["model_stamp"]["boundaries_sha256"],
        batch["model_stamp"]["boundaries_sha256"]
    );

    let mut bad = request.clone();
    bad["boundary_profiles"]["pressure_pa_abs"]["source"]["points"][0]["time_s"] = json!(1);
    json_request(
        &app,
        "/simulate/transient",
        "POST",
        bad,
        StatusCode::BAD_REQUEST,
    )
    .await;

    let mut supplied = request.clone();
    supplied["initial"] = json!({
        "method": "supplied", "pressure_pa_abs": {"source": 5e6, "sink": 5e6},
        "pipe_profiles": {"pipe": [
            {"position_m": 0, "pressure_pa_abs": 5e6, "mass_flow_kg_s": 0},
            {"position_m": 1000, "pressure_pa_abs": 5e6, "mass_flow_kg_s": 0}
        ]}
    });
    let supplied_run = json_request(
        &app,
        "/simulate/transient",
        "POST",
        supplied.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(supplied_run["status"], "converged", "{supplied_run}");
    supplied["initial"]["pipe_profiles"]["pipe"][1]["position_m"] = json!(999);
    json_request(
        &app,
        "/simulate/transient",
        "POST",
        supplied,
        StatusCode::BAD_REQUEST,
    )
    .await;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server_app = app.clone();
    let server = tokio::spawn(async move { axum::serve(listener, server_app).await.unwrap() });
    request["delivery"] = json!("stream");
    let ticket = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request,
        StatusCode::ACCEPTED,
    )
    .await;
    save_http_example("transient-ticket", &ticket);
    assert_eq!(ticket["model_stamp"], batch["model_stamp"]);
    assert!(ticket["mesh"]["max_cell_length_m"].as_f64().unwrap() > 0.0);
    assert_eq!(ticket["mesh"], batch["mesh"]);
    let path = ticket["stream_path"].as_str().unwrap();
    let url = format!("ws://{address}{path}");
    for _ in 0..2 {
        let (mut socket, _) = connect_async(&url).await.unwrap();
        for step in steps {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
                .await
                .unwrap();
            let Message::Text(text) = frame.unwrap().unwrap() else {
                panic!("expected accepted step")
            };
            let frame: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(frame["status"], "step_accepted");
            assert_eq!(frame["run_id"], ticket["run_id"]);
            assert_eq!(frame["model_stamp"], batch["model_stamp"]);
            assert_eq!(&frame["step"], step);
            assert!(frame.get("summary").is_none());
            save_http_example("transient-frame", &frame);
        }
        let terminal = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let Message::Text(text) = terminal else {
            panic!("expected terminal frame")
        };
        let terminal: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(terminal["status"], "converged");
        assert_eq!(terminal["last_accepted_time_s"], 120.0);
        assert_eq!(&terminal["summary"], summary);
        save_http_example("transient-terminal", &terminal);
    }

    let run_id = ticket["run_id"].as_str().unwrap();
    let export = json_request(
        &app,
        &format!("/runs/{run_id}/export"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(export["kind"], "transient");
    assert_eq!(export["result"]["accepted_steps"], batch["accepted_steps"]);
    assert_eq!(&export["result"]["summary"], summary);
    let (status, _, csv) = send(
        &app,
        &format!("/runs/{run_id}/export"),
        "GET",
        "application/json",
        "text/csv",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut csv = csv::Reader::from_reader(csv.as_ref());
    let last = csv.records().map(|record| record.unwrap()).last().unwrap();
    assert_eq!(last[0], *run_id);
    assert_eq!(last[10], *"120.0");
    save_http_example("transient-export", &export);

    let (status, _, bytes) = send(
        &app,
        &format!("/runs/{run_id}/export"),
        "GET",
        "application/json",
        "application/zip",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let zipped: Value = serde_json::from_reader(zip.by_name("result.json").unwrap()).unwrap();
    assert_eq!(&zipped["result"]["summary"], summary);

    // Historical records have neither a summary nor separate progress fields.
    let mut historical = export;
    let historical_id = "historical-transient";
    let result = historical["result"].as_object_mut().unwrap();
    result.insert("run_id".into(), json!(historical_id));
    for key in ["summary", "accepted_step_count", "last_accepted_time_s"] {
        result.remove(key);
    }
    let read = json_request(
        &app,
        "/exports/read",
        "POST",
        historical.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(read, historical);
    rusqlite::Connection::open(database)
        .unwrap()
        .execute(
            "INSERT INTO v2_runs (id, network_id, study_kind, result_json) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                historical_id,
                historical["network_id"].as_str().unwrap(),
                "transient",
                historical["result"].to_string(),
            ],
        )
        .unwrap();
    let (mut socket, _) =
        connect_async(format!("ws://{address}/api/v2/runs/{historical_id}/stream"))
            .await
            .unwrap();
    for expected in steps {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let Message::Text(text) = frame else {
            panic!("expected historic step")
        };
        let message: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(&message["step"], expected);
    }
    let frame = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let Message::Text(text) = frame else {
        panic!("expected historic terminal")
    };
    let message: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(message["last_accepted_time_s"], 120.0);
    assert_eq!(message["accepted_step_count"], steps.len());
    assert!(message.get("summary").is_none());
    server.abort();
}

async fn pressure_ramp(app: &Router, duration_s: u32, max_seconds: u32) -> Value {
    pressure_ramp_on(app, NETWORK, duration_s, max_seconds).await
}

async fn pressure_ramp_on(app: &Router, network: &str, duration_s: u32, max_seconds: u32) -> Value {
    let imported = upload(
        app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", network.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    json!({
        "network_id": imported["document"]["network_id"],
        "duration_s": duration_s, "delivery": "batch",
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"step_control": {"adaptive": false, "max_seconds": max_seconds}},
        "closure": {
            "temperature_k": 288.15,
            "mole_fractions": {"CH4": 1.0},
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
        },
        "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
        "boundary_profiles": {
            "pressure_pa_abs": {"source": {"interpolation": "linear", "points": [
                {"time_s": 0, "value": 5e6}, {"time_s": duration_s, "value": 4.99e6}
            ]}}
        }
    })
}

#[tokio::test]
async fn local_transient_import_preserves_off_grid_pressure_violations() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let network = NETWORK.replace(
        "</source>",
        r#"<pressureMin value="4970000" unit="Pa"/></source>"#,
    );
    let mut request = pressure_ramp_on(&app, &network, 120, 10).await;
    request["boundary_profiles"]["pressure_pa_abs"]["source"]["points"] = json!([
        {"time_s": 0, "value": 5e6},
        {"time_s": 60, "value": 4.94e6},
        {"time_s": 120, "value": 5e6}
    ]);
    let simulate = |body| json_request(&app, "/simulate/transient", "POST", body, StatusCode::OK);
    request["output_mode"] = json!("all_steps");
    let full = simulate(request.clone()).await;
    request["output_mode"] = json!("requested");
    let selected = simulate(request.clone()).await;
    assert_eq!(full["status"], "converged", "{}", full["reason"]);
    assert_eq!(selected["status"], "converged", "{}", selected["reason"]);
    assert_eq!(full["accepted_steps"].as_array().unwrap().len(), 12);
    assert_eq!(selected["accepted_steps"], json!([full["accepted_steps"][11]]));
    assert_eq!(selected["accepted_steps"][0]["pressure_pa_abs"]["source"], 5e6);
    let summary = transient_summary(&selected);
    assert_eq!(summary, transient_summary(&full));
    let limits = &summary["node_pressure_limits"];
    assert_eq!(limits["node_count"], 2);
    assert_eq!(limits["bounded_nodes"], 1);
    assert_eq!(limits["coverage"], json!({"complete": 12, "partial": 0, "missing": 0}));
    // At 30 and 90 s equality is admissible. Only 40 through 80 s violate the limit.
    assert_eq!(limits["violated_steps"], 5);
    for (field, time, pressure) in [
        ("minimum", 60.0, 4.94e6),
        ("first_violation", 40.0, 4.96e6),
    ] {
        assert_eq!(limits[field]["node"], "source");
        assert_eq!(limits[field]["bound"], "min");
        assert_eq!(limits[field]["boundary_pa_abs"], 4.97e6);
        assert_eq!(limits[field]["time_s"], time);
        assert_eq!(limits[field]["pressure_pa_abs"], pressure);
        assert_eq!(limits[field]["margin_pa"], pressure - 4.97e6);
    }

    let local = json!({
        "schema_version": "gazflow-calculation-result/v1",
        "kind": "transient", "network_id": request["network_id"],
        "network_sha256": selected["model_stamp"]["network_sha256"],
        "result": selected, "replay": null
    });
    save_http_example("local-transient", &local);
    // Use a noncanonical decimal spelling to detect reserialization through Value.
    let body = local.to_string().replace(r#""time_s":60.0"#, r#""time_s":60.0000000000000000"#);
    let read = |body: String| send(
        &app, "/exports/read", "POST", "application/json", "application/json", body,
    );
    let (status, _, bytes) = read(body.clone()).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&bytes));
    assert!(std::str::from_utf8(&bytes).unwrap().contains("60.0000000000000000"));
    let reopened: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(reopened, json!({
        "schema_version": "gazflow-export/v2", "kind": "transient",
        "network_id": request["network_id"], "result": selected
    }));
    let duplicate = body.replacen('{', r#"{"replay":null,"#, 1);
    assert_eq!(read(duplicate).await.0, StatusCode::BAD_REQUEST);
    let mut missing = local.clone();
    missing.as_object_mut().unwrap().remove("replay");
    assert_eq!(read(missing.to_string()).await.0, StatusCode::BAD_REQUEST);
    for (path, replacement) in [
        ("/kind", json!("steady")),
        ("/network_id", json!("")),
        ("/network_sha256", json!("0".repeat(64))),
        ("/result/model_stamp/network_sha256", json!("1".repeat(64))),
        ("/replay", json!({})),
        ("/result/units/pressure", json!("bar")),
        ("/result/accepted_steps", Value::Null),
    ] {
        let mut invalid = local.clone();
        *invalid.pointer_mut(path).unwrap() = replacement;
        assert_eq!(read(invalid.to_string()).await.0, StatusCode::BAD_REQUEST, "{path}");
    }
    let mut extra = local;
    extra["unknown"] = Value::Null;
    assert_eq!(read(extra.to_string()).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn hourly_exports_preserve_the_full_day_at_common_breakpoints() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let mut request = pressure_ramp(&app, 86_400, 60).await;
    request["output_times_s"] = json!((1..24).map(|h| h * 3600).collect::<Vec<_>>());
    let mut archives = Vec::new();
    for mode in ["all_steps", "requested"] {
        request["output_mode"] = json!(mode);
        let run = json_request(
            &app,
            "/simulate/transient",
            "POST",
            request.clone(),
            StatusCode::OK,
        )
        .await;
        assert_eq!(run["status"], "converged", "{}", run["reason"]);
        assert_eq!(run["accepted_step_count"], 1440);
        let path = format!("/runs/{}/export", run["run_id"].as_str().unwrap());
        let (status, _, bytes) = send(
            &app,
            &path,
            "GET",
            "application/json",
            "application/json",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let archive: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(archive["result"], run);
        eprintln!("{mode}: {} bytes", bytes.len());
        archives.push((run, bytes.len()));
    }
    let (full, full_size) = &archives[0];
    let (hourly, hourly_size) = &archives[1];
    assert!(hourly_size < full_size);
    assert_eq!(full["model_stamp"], hourly["model_stamp"]);
    assert_eq!(transient_summary(full), transient_summary(hourly));
    assert_eq!(full["accepted_steps"].as_array().unwrap().len(), 1440);
    assert_eq!(hourly["accepted_steps"].as_array().unwrap().len(), 24);
    for hour in 1..=24 {
        let step = &hourly["accepted_steps"][hour - 1];
        assert_eq!(step["time_s"], (hour * 3600) as f64);
        assert_eq!(step, &full["accepted_steps"][hour * 60 - 1]);
    }
    let path = format!("/runs/{}/export", hourly["run_id"].as_str().unwrap());
    let (status, _, bytes) = send(&app, &path, "GET", "application/json", "text/csv", "").await;
    assert_eq!(status, StatusCode::OK);
    let mut csv = csv::Reader::from_reader(bytes.as_ref());
    let time = csv
        .headers()
        .unwrap()
        .iter()
        .position(|name| name == "time_s")
        .unwrap();
    let mut times: Vec<f64> = csv
        .records()
        .map(|row| row.unwrap()[time].parse().unwrap())
        .collect();
    times.dedup();
    assert_eq!(
        times,
        (1..=24).map(|h| f64::from(h * 3600)).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn requested_outputs_preserve_the_trajectory_and_report_unpublished_steps_on_failure() {
    use futures_util::StreamExt;
    use tokio_tungstenite::{connect_async, tungstenite::Message};

    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let mut request = pressure_ramp(&app, 120, 10).await;
    request["output_times_s"] = json!([80, 0, 120, 20]);
    let simulate = |body| json_request(&app, "/simulate/transient", "POST", body, StatusCode::OK);
    let full = simulate(request.clone()).await;
    assert_eq!(full["status"], "converged", "{full}");
    let steps = full["accepted_steps"].as_array().unwrap();
    assert_eq!(steps.len(), 12);

    request["output_mode"] = json!("requested");
    let selected = simulate(request.clone()).await;
    assert_eq!(selected["status"], "converged", "{selected}");
    assert_eq!(selected["model_stamp"], full["model_stamp"]);
    assert_eq!(selected["output_mode"], "requested");
    assert_eq!(selected["accepted_step_count"], steps.len());
    assert_eq!(selected["last_accepted_time_s"], 120.0);
    assert_eq!(
        selected["accepted_steps"],
        json!([steps[1], steps[7], steps[11]])
    );
    let summary = transient_summary(&selected);
    assert_eq!(summary, transient_summary(&full));
    let (time, node, value) = steps
        .iter()
        .flat_map(|step| {
            let time = step["time_s"].as_f64().unwrap();
            step["pressure_pa_abs"]
                .as_object()
                .unwrap()
                .iter()
                .map(move |(node, p)| (time, node, p.as_f64().unwrap()))
        })
        .max_by(|a, b| {
            a.2.total_cmp(&b.2)
                .then_with(|| b.0.total_cmp(&a.0))
                .then_with(|| b.1.cmp(a.1))
        })
        .unwrap();
    assert_eq!(
        summary["accepted"]["node_pressure_pa_abs"]["max"],
        json!({"value": value, "time_s": time, "location": {"node": node}})
    );
    let residuals = || {
        steps
            .iter()
            .map(|step| step["linepack_balance_error_kg"].as_f64().unwrap())
    };
    let signed = residuals().sum::<f64>();
    let absolute = residuals().map(f64::abs).sum::<f64>();
    let tolerance = 8.0 * f64::EPSILON * absolute;
    assert!((summary["residual"]["signed_kg"].as_f64().unwrap() - signed).abs() <= tolerance);
    assert!((summary["residual"]["absolute_kg"].as_f64().unwrap() - absolute).abs() <= tolerance);
    save_http_example("transient-requested", &selected);

    for invalid_times in [json!([20, 80, 20]), json!([121]), json!([-1])] {
        let mut invalid = request.clone();
        invalid["output_times_s"] = invalid_times;
        let error = json_request(
            &app,
            "/simulate/transient",
            "POST",
            invalid,
            StatusCode::BAD_REQUEST,
        )
        .await;
        assert_eq!(error["field"], "output_times_s");
    }

    request.as_object_mut().unwrap().remove("output_times_s");
    // Removing breakpoints also changes the interpolation intervals of the ramp.
    // Compare the final state against the full run on this same schedule.
    let mut unfiltered = request.clone();
    unfiltered["output_mode"] = json!("all_steps");
    let no_grid = simulate(unfiltered).await;
    let final_only = simulate(request.clone()).await;
    assert_eq!(no_grid["status"], "converged");
    assert_eq!(final_only["model_stamp"], no_grid["model_stamp"]);
    assert_eq!(
        final_only["accepted_steps"],
        json!([no_grid["accepted_steps"][11]])
    );
    assert_eq!(transient_summary(&final_only), transient_summary(&no_grid));

    let mut before_any_step = request.clone();
    before_any_step["duration_s"] = json!(0.001);
    before_any_step["boundary_profiles"] = json!({});
    let empty = simulate(before_any_step).await;
    assert_eq!(empty["status"], "ill_posed", "{empty}");
    let empty = transient_summary(&empty);
    assert_eq!(empty["accepted_steps"], 0);
    assert!(empty["last_accepted_time_s"].is_null());
    assert!(empty["accepted"]["node_pressure_pa_abs"]["max"].is_null());
    assert!(empty["residual"]["signed_kg"].is_null());
    assert!(empty["residual"]["absolute_kg"].is_null());

    // The profile ends at 120 s. The remaining millisecond cannot fit another step.
    request["duration_s"] = json!(120.001);
    let failed = simulate(request.clone()).await;
    assert_eq!(failed["status"], "ill_posed", "{failed}");
    assert_eq!(failed["accepted_steps"], json!([]));
    assert_eq!(failed["last_accepted_time_s"], 120.0);
    assert_eq!(failed["accepted_step_count"], steps.len());
    let failure_summary = transient_summary(&failed);
    assert_eq!(failure_summary["requested_end_s"], 120.001);
    assert_eq!(failure_summary["last_accepted_time_s"], 120.0);
    assert!(failure_summary["accepted"]["node_pressure_pa_abs"]["max"].is_object());
    // Replay the accepted prefix even when there were no steps to publish.
    let path = format!("/runs/{}/study", failed["run_id"].as_str().unwrap());
    let (status, _, zip) = send(
        &app,
        &path,
        "GET",
        "application/json",
        "application/zip",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, replay) = send(
        &app,
        "/studies/replay",
        "POST",
        "application/zip",
        "application/json",
        zip,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&replay)
    );
    let replay: Value = serde_json::from_slice(&replay).unwrap();
    for field in [
        "status",
        "reason",
        "accepted_steps",
        "summary",
        "model_stamp",
    ] {
        assert_eq!(replay[field], failed[field], "{field}");
    }

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server_app = app.clone();
    let server = tokio::spawn(async move { axum::serve(listener, server_app).await.unwrap() });
    request["output_times_s"] = json!([20]);
    let partial = simulate(request.clone()).await;
    assert_eq!(partial["accepted_steps"], json!([steps[1]]));
    request["delivery"] = json!("stream");
    let ticket = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request,
        StatusCode::ACCEPTED,
    )
    .await;
    let url = format!("ws://{address}{}", ticket["stream_path"].as_str().unwrap());
    for _ in 0..2 {
        let (mut socket, _) = connect_async(&url).await.unwrap();
        for expected in ["step_accepted", "ill_posed"] {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            let Message::Text(text) = frame else {
                panic!("expected {expected}")
            };
            let message: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(message["status"], expected);
            if expected == "step_accepted" {
                assert_eq!(message["step"], steps[1]);
                assert!(message.get("summary").is_none());
            } else {
                assert_eq!(message["last_accepted_time_s"], 120.0);
                assert_eq!(message["accepted_step_count"], 12);
                assert_eq!(&message["summary"], transient_summary(&partial));
                save_http_example("transient-requested-terminal", &message);
            }
        }
    }
    server.abort();
}

#[tokio::test]
async fn transient_balance_keeps_station_inlet_distinct_from_delivery_and_fuel() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let document = &imported["document"];
    let network_id = document["network_id"].as_str().unwrap();
    // Same topology, gas and station as the C9 core test. The fully rough pipe has lambda 0.02.
    let roughness_m = 3.7 * 0.5 * 10_f64.powf(-0.5 / 0.02_f64.sqrt());
    let network = json!({
        "nodes": [
            {"id": "a", "kind": "entry", "elevation_m": 0.0},
            {"id": "b", "kind": "interior", "elevation_m": 0.0},
            {"id": "c", "kind": "exit", "elevation_m": 0.0}
        ],
        "edges": [
            {"kind": "compressor_station", "id": "station", "from": "a", "to": "b",
             "limits": {"internal_bypass_required": false, "outlet_max_pressure_pa_abs": 4.5e6},
             "equipment": {
                "compressors": [{
                    "kind": "piston", "id": "unit", "drive_id": "drive",
                    "speed_bounds_per_s": {"min": 0.5, "max": 8.0},
                    "operating_volume_m3": 0.5, "max_torque_nm": 1e7,
                    "max_compression_ratio": 2.0, "adiabatic_efficiency": 0.8
                }],
                "drives": [{
                    "kind": "gas_driven_motor", "id": "drive",
                    "max_power_coefficients": [5e6, 0, 0], "energy_rate_coefficients": [100.0, 2.5, 0.0],
                    "max_power_measurements": [], "energy_consumption_measurements": []
                }],
                "configurations": [{
                    "id": "one",
                    "stages": [{"number": 1, "parallel_units": [{"compressor_id": "unit", "nominal_speed_per_s": 4.0}]}]
                }]
             }},
            {"kind": "pipe", "id": "bc", "from": "b", "to": "c",
             "length_m": 10000.0, "diameter_m": 0.5, "roughness_m": roughness_m}
        ]
    });
    json_request(
        &app,
        &format!("/networks/{network_id}"),
        "PUT",
        json!({"base_sha256": document["network_sha256"], "network": network}),
        StatusCode::OK,
    )
    .await;
    let mut request = json!({
        "network_id": network_id, "delivery": "batch", "duration_s": 120.0, "boundary_profiles": {},
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
        "solver_options": {"step_control": {"adaptive": false, "max_seconds": 60.0}},
        "closure": {"temperature_k": 300.0, "max_cell_length_m": 250.0,
                    "mole_fractions": {"CH4": 1.0}, "eos": {
                        "model": "ideal_gas", "cp_j_kg_k": 1750.0, "specific_gas_constant_j_kg_k": 500.0
                    }},
        "initial": {"method": "steady", "conditions": {
            "pressure_pa_abs": {"a": 3.0e6, "c": 4.0e6},
            "stations": {"station": {
                "command": "in_service", "configuration_id": "one", "fuel_lhv_j_kg": 50e6,
                "setpoint": {"quantity": "inlet_mass_flow_kg_s", "value": 40.0}
            }}
        }}
    });
    let run = |body| json_request(&app, "/simulate/transient", "POST", body, StatusCode::OK);
    let full = run(request.clone()).await;
    request["output_mode"] = json!("requested");
    let reduced = run(request.clone()).await;
    assert_eq!(full["status"], "converged", "{full}");
    assert_eq!(reduced["status"], "converged", "{reduced}");
    let reduced_steps = reduced["accepted_steps"].as_array().unwrap();
    assert_eq!(reduced_steps.len(), 1);
    let step = &reduced_steps[0];
    assert_eq!(
        step["compressor_stations"]["station"]["active_equation"],
        "setpoint"
    );
    assert!(
        step["inlet_mass_flow_kg_s"]["station"].as_f64().unwrap()
            > step["outlet_mass_flow_kg_s"]["station"].as_f64().unwrap()
    );
    save_http_example("transient-station", &reduced);
    let summary = hydraulic_summary(&reduced);
    assert_eq!(summary, hydraulic_summary(&full));
    let station = &summary["stations"]["station"];
    let discharge = &summary["station_outlet_flow_kg_s"];
    assert_eq!(discharge, &station["outlet_kg_s"]);
    assert_eq!(discharge["min"]["location"], json!({"station": "station"}));
    assert_eq!(discharge["coverage"]["complete"], 2);
    assert_eq!(summary["station_margin"]["coverage"]["complete"], 2);
    assert_eq!(station["modes"]["compression"], 2);
    assert_eq!(station["fuel_kg_s"]["coverage"]["complete"], 2);
    assert!(station["fuel_kg_s"]["min"]["value"].as_f64().unwrap() > 0.);
    assert_eq!(discharge["min"]["time_s"], 60.0);
    assert_eq!(
        discharge["min"]["value"],
        full["accepted_steps"][0]["outlet_mass_flow_kg_s"]["station"]
    );
    assert_eq!(summary["accepted_steps"], 2);
    assert_eq!(
        summary["accepted"]["element_inlet_flow_kg_s"]["max"]["location"],
        json!({"element_inlet": "station"})
    );

    // The aggregate is selected explicitly even if the topology also has a catalogue.
    request["initial"]["conditions"]["stations"]["station"] = json!({
        "command": "simplified", "configuration_id": "trial",
        "model": {"kind": "generic", "adiabatic_efficiency": 0.8, "envelope": [
            {"ratio": 1.0, "min_kg_s": 0., "max_kg_s": 20., "max_power_w": 5e6},
            {"ratio": 2.0, "min_kg_s": 0., "max_kg_s": 20., "max_power_w": 4e6}
        ]},
        "setpoint": {"quantity":"inlet_mass_flow_kg_s","value":40.0}
    });
    let generic = run(request).await;
    assert_eq!(generic["status"], "converged", "{generic}");
    let report = &generic["accepted_steps"][0]["compressor_stations"]["station"];
    assert_eq!(report["simplified_point"]["kind"], "generic");
    assert_eq!(report["active_equation"], "maximum_inlet_flow");
    assert!((report["m_out_kg_s"].as_f64().unwrap() - 20.).abs() < 1e-6);
    assert_eq!(report["fuel_kg_s"], 0.);
    assert_eq!(report["machines"], json!([]));
    assert_ne!(generic["model_stamp"]["boundaries_sha256"], full["model_stamp"]["boundaries_sha256"]);
    save_http_example("transient-generic", &generic);
}

#[tokio::test]
async fn calibration_recovers_synthetic_roughness_and_reports_rejected_measurements() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network = &imported["document"];
    use gazflow_core::options::{EosModel, FrictionLaw, ModelOptions, SolverOptions};

    const DIAMETER_M: f64 = 0.5;
    const LENGTH_M: f64 = 1000.0;
    const TRUE_ROUGHNESS_M: f64 = 0.00025;
    const SOURCE_PRESSURE_PA: f64 = 5e6;
    const REFERENCE_TEMPERATURE_K: f64 = 288.15;
    const SYNTHETIC_GAS_CONSTANT: f64 = 518.0;
    let model = ModelOptions {
        eos: EosModel::IdealGas,
        friction: FrictionLaw::Nikuradse,
        ..ModelOptions::default()
    };
    let solver = SolverOptions {
        relative_tolerance: 1e-12,
        ..SolverOptions::default()
    };
    let mut fitting_input = json!({
        "network_id": network["network_id"], "model_options": model, "solver_options": solver,
        "closure": {
            "temperature_k": REFERENCE_TEMPERATURE_K, "mole_fractions": {"CH4": 1},
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200, "specific_gas_constant_j_kg_k": SYNTHETIC_GAS_CONSTANT},
        },
        "parameters": [{"id": "test-section", "pipe_ids": ["pipe"], "quantity": "roughness_m",
                        "lower": 1e-6, "upper": 0.002, "initial": 0.0007}],
        "operating_points": [], "measurements": [],
    });
    let area = std::f64::consts::PI * DIAMETER_M.powi(2) / 4.0;
    // Fully rough stationary limit, as in the analytical L10 acceptance.
    let darcy = (-2.0 * (TRUE_ROUGHNESS_M / (3.7 * DIAMETER_M)).log10()).powi(-2);
    for (time, flow) in [
        ("2026-01-01T00:00:00Z", -15.0_f64),
        ("2026-01-01T01:00:00Z", -22.0),
    ] {
        let conditions = json!({"pressure_pa_abs": {"source": SOURCE_PRESSURE_PA}, "mass_injection_kg_s": {"sink": flow}});
        let pressure_drop_squared =
            darcy * LENGTH_M * SYNTHETIC_GAS_CONSTANT * REFERENCE_TEMPERATURE_K * flow.powi(2)
                / (DIAMETER_M * area.powi(2));
        let observed = (SOURCE_PRESSURE_PA.powi(2) - pressure_drop_squared).sqrt();
        fitting_input["operating_points"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "time": time, "conditions": conditions
            }));
        fitting_input["measurements"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "time": time, "object_id": "sink", "quantity": "pressure", "unit": "Pa",
                "pressure_basis": "absolute", "value": observed, "standard_deviation": 100.0,
            }));
    }
    fitting_input["measurements"].as_array_mut().unwrap().push(json!({
        "time": "2026-01-01T00:00:00Z", "object_id": "inconnu", "quantity": "pressure", "unit": "Pa",
        "pressure_basis": "absolute", "value": 5e6, "standard_deviation": 1.0,
    }));
    let fit = json_request(
        &app,
        "/calibrate",
        "POST",
        fitting_input.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(fit["status"], "completed", "{fit}");
    assert_eq!(
        fit["model_stamp"]["network_sha256"],
        network["network_sha256"]
    );
    assert_eq!(fit["identifiability"], "identified");
    assert!(fit.get("last_iterate").is_none(), "{fit}");
    assert_eq!(fit["estimates"][0]["object_id"], "test-section");
    let estimate = fit["estimates"][0]["value"].as_f64().unwrap();
    assert!((estimate - TRUE_ROUGHNESS_M).abs() < 1e-9, "{fit}");
    let confidence_interval = fit["estimates"][0]["confidence_interval"]
        .as_array()
        .unwrap();
    assert!(confidence_interval[0].as_f64().unwrap() < TRUE_ROUGHNESS_M);
    assert!(confidence_interval[1].as_f64().unwrap() > TRUE_ROUGHNESS_M);
    assert_eq!(fit["statistics"]["pressure"]["count"], 2);
    assert_eq!(fit["statistics"]["flow"]["count"], 0);
    assert_eq!(fit["statistics"]["flow"]["weighted_rmse"], Value::Null);
    assert_eq!(fit["rejected_rows"][0]["index"], 2);
    save_http_example("calibration", &fit);

    fitting_input["measurements"] = json!([]);
    let no_fit = json_request(&app, "/calibrate", "POST", fitting_input, StatusCode::OK).await;
    assert_eq!(no_fit["status"], "ill_posed");
    assert!(no_fit.get("estimates").is_none(), "{no_fit}");
    assert!(no_fit["last_iterate"].is_array(), "{no_fit}");
    assert!(no_fit["reason"].is_string(), "{no_fit}");
    assert_ne!(
        fit["model_stamp"]["boundaries_sha256"],
        no_fit["model_stamp"]["boundaries_sha256"]
    );

    let run_id = fit["run_id"].as_str().unwrap();
    let export = json_request(
        &app,
        &format!("/runs/{run_id}/export"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(export["kind"], "calibration");
    assert_eq!(export["result"], fit);
    save_http_example("calibration-export", &export);
}

#[cfg(not(feature = "nlp-ipopt"))]
#[tokio::test]
async fn optional_ipopt_routes_respond_with_structured_errors() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    for route in [
        "/nova/validate",
        "/nova/capacity",
        "/nova/compare",
        "/studies/n-1",
    ] {
        let error = json_request(&app, route, "POST", json!({}), StatusCode::NOT_IMPLEMENTED).await;
        assert_eq!(error["field"], "solver_options");
    }
}

#[tokio::test]
async fn api_exposes_calculated_temperature_quality_and_heating_power() {
    use gazflow_core::options::{EosModel, FrictionLaw, ModelOptions, SolverOptions};

    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", NETWORK.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network = &imported["document"];
    let mut recipe = [0.0; 21];
    recipe[0] = 1.0;
    let model = ModelOptions {
        eos: EosModel::IdealGas,
        friction: FrictionLaw::Nikuradse,
        thermal: true,
        quality: true,
        ..ModelOptions::default()
    };
    let closure = json!({
        "temperature_k": 288.15,
        "mole_fractions": {"CH4": 1.0},
        "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200, "specific_gas_constant_j_kg_k": 518.0},
        "thermal": {
            "ground_temperature_k": 280.0, "default_heat_transfer_w_m2_k": 0.0,
            "injection_temperature_k": {"source": 300.0}, "temperature_tolerance_k": 1e-6,
            "pressure_tolerance_pa": 0.01, "max_iterations": 80, "damping": 1.0,
        },
        "quality": {
            "injection_composition": {"source": recipe}, "combustion_temperature": "c25",
            "metering_temperature": "c0", "max_iterations": 80, "damping": 1.0,
            "mole_fraction_tolerance": 1e-10,
        }
    });
    let conditions =
        json!({"pressure_pa_abs": {"source": 5e6}, "mass_injection_kg_s": {"sink": -1.0}});
    let steady = json_request(
        &app, "/simulate/steady", "POST",
        json!({
            "network_id": network["network_id"], "model_options": model,
            "solver_options": SolverOptions::default(), "closure": closure, "conditions": conditions,
        }), StatusCode::OK,
    ).await;
    assert_eq!(steady["status"], "converged", "{steady}");
    assert_eq!(steady["units"]["energy_flow"], "W");
    assert_eq!(
        steady["model_stamp"]["solver_options"]["step_control"]["absolute_temperature_k"],
        0.001
    );
    let absolute = steady["values"]["temperature_k"]["sink"].as_f64().unwrap();
    assert!((absolute - 300.0).abs() < 1e-5, "{steady}");
    let powers = steady["values"]["energy_flow_w"]["pipe"].as_f64().unwrap();
    let heating = steady["values"]["quality"]["node_properties"]["sink"]["pcs_j_kg"]
        .as_f64()
        .unwrap();
    assert!((powers / heating - 1.0).abs() < 1e-9, "{steady}");
    save_http_example("steady-thermal-quality", &steady);

    // Prior v2 envelopes omitted the new tolerance. Reading one preserves its JSON.
    let mut historical = json!({
        "schema_version": "gazflow-export/v2", "kind": "steady",
        "network_id": network["network_id"], "result": steady,
    });
    historical["result"]["model_stamp"]["solver_options"]["step_control"]
        .as_object_mut()
        .unwrap()
        .remove("absolute_temperature_k");
    let reread = json_request(
        &app,
        "/exports/read",
        "POST",
        historical.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(reread, historical);

    let normal_density = 101_325.0 / (518.0 * 273.15);
    let volume = json_request(
        &app,
        "/simulate/steady",
        "POST",
        json!({
            "network_id": network["network_id"], "model_options": model,
            "solver_options": SolverOptions::default(), "closure": closure,
            "conditions": {
                "pressure_pa_abs": {"source": 5e6},
                "normal_volume_flow": {"sink": {
                    "value": -1.0 / normal_density,
                    "reference": {"temperature_k": 273.15, "pressure_pa": 101_325.0}
                }},
            },
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(volume["status"], "converged", "{volume}");
    let rho = volume["values"]["normal_density_kg_m3"]["sink"]
        .as_f64()
        .unwrap();
    assert!((rho - normal_density).abs() < 1e-12);
    assert!(
        (volume["values"]["net_injection_kg_s"]["sink"]
            .as_f64()
            .unwrap()
            + 1.0)
            .abs()
            < 1e-12
    );
    assert_ne!(
        volume["model_stamp"]["boundaries_sha256"],
        steady["model_stamp"]["boundaries_sha256"]
    );
    save_http_example("steady-normal-volume", &volume);
    let volume_archive = json!({
        "schema_version": "gazflow-export/v2", "kind": "steady",
        "network_id": network["network_id"], "result": volume
    });
    let reopened = json_request(
        &app,
        "/exports/read",
        "POST",
        volume_archive.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(reopened, volume_archive);

    let mut thermal_request = json!({
        "network_id": network["network_id"], "model_options": model,
        "solver_options": SolverOptions::default(), "closure": closure,
        "duration_s": 120.0, "delivery": "batch",
        "initial": {"method": "steady", "conditions": conditions},
        "boundary_profiles": {},
        "injection_temperature_knots": [{"time_s": 0.0, "injection_temperature_k": {"source": 300.0}}],
        "injection_composition_knots": [{"time_s": 0.0, "injection_composition": {"source": recipe}}],
        "output_times_s": [],
    });
    thermal_request["solver_options"]["step_control"]["max_seconds"] = json!(60.0);
    let transient = json_request(
        &app,
        "/simulate/transient",
        "POST",
        thermal_request.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(transient["status"], "converged", "{transient}");
    assert_eq!(transient["units"]["energy_flow"], "W");
    let last = transient["accepted_steps"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert!(
        (last["temperature_k"]["sink"].as_f64().unwrap() - 300.0).abs() < 1e-5,
        "{last}"
    );
    assert!((last["outlet_energy_flow_w"]["pipe"].as_f64().unwrap() / heating - 1.0).abs() < 1e-6);
    assert_eq!(last["quality"]["metering_temperature"], "c0");
    assert_eq!(last["time_s"], 120.0);
    save_http_example("transient-thermal-quality", &transient);
    thermal_request["output_mode"] = json!("requested");
    let selected = json_request(
        &app,
        "/simulate/transient",
        "POST",
        thermal_request.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(selected["status"], "converged", "{selected}");
    assert_eq!(selected["model_stamp"], transient["model_stamp"]);
    assert_eq!(transient["accepted_steps"].as_array().unwrap().len(), 2);
    assert_eq!(selected["accepted_step_count"], 2);
    assert_eq!(selected["accepted_steps"], json!([last]));
    assert_eq!(transient_summary(&selected), transient_summary(&transient));

    let mut bounded = thermal_request.clone();
    bounded["parcel_reduction"] = json!({
        "max_parcels_per_pipe": 2, "mole_fraction_bin_width": 0.01,
        "protected_mole_fractions": {"hydrogen": [0.205]},
    });
    let reduced = json_request(
        &app, "/simulate/transient", "POST", bounded.clone(), StatusCode::OK,
    ).await;
    assert_eq!(reduced["status"], "converged", "{reduced}");
    assert_eq!(reduced["accepted_steps"], selected["accepted_steps"]);
    assert_ne!(
        reduced["model_stamp"]["boundaries_sha256"],
        selected["model_stamp"]["boundaries_sha256"],
    );
    // Balanced thermal initial condition. At 1 kg/s the thermostat aiming
    // above 300 K is limited to 1 W, so it must add 60 J in each 60 s step.
    let mut coupled = bounded.clone();
    coupled["closure"]["thermal"]["ground_temperature_k"] = json!(300.0);
    coupled["closure"]["thermal"]["dynamic"] = json!({
        "pipes": {"pipe": {
            "wall_thickness_m": 0.012, "wall_conductivity_w_m_k": 45.0,
            "wall_volumetric_capacity_j_m3_k": 3600000.0, "soil_outer_radius_m": 0.9,
            "soil_conductivity_w_m_k": 1.6, "soil_volumetric_capacity_j_m3_k": 2100000.0,
            "gas_film_w_m2_k": 8.0,
        }},
        "conditioners": {"source": {"target_temperature_k": 301.0, "max_heating_w": 1.0, "max_cooling_w": 0.0}},
    });
    let radial = json_request(
        &app, "/simulate/transient", "POST", coupled.clone(), StatusCode::OK,
    ).await;
    assert_eq!(radial["status"], "converged", "{}", radial["reason"]);
    let thermal = &radial["accepted_steps"][0]["thermal"];
    let cells = thermal["radial_temperature_k"]["pipe"].as_array().unwrap();
    assert!(!cells.is_empty());
    assert!(thermal["coupled_internal_energy_residual_j"].as_f64().unwrap().is_finite());
    assert!((thermal["balance"]["conditioner_to_gas_j"].as_f64().unwrap() - 60.0).abs() < 1e-8);
    assert_ne!(radial["model_stamp"]["boundaries_sha256"],reduced["model_stamp"]["boundaries_sha256"]);
    save_http_example("radial-request", &coupled);
    save_http_example("radial-response", &radial);
    bounded["parcel_reduction"]["max_parcels_per_pipe"] = json!(0);
    let invalid = json_request(
        &app, "/simulate/transient", "POST", bounded, StatusCode::BAD_REQUEST,
    ).await;
    assert_eq!(invalid["field"], "parcel_reduction");

    for (disabled, schedule) in [
        ("thermal", "injection_temperature_knots"),
        ("quality", "injection_composition_knots"),
    ] {
        let mut single = thermal_request.clone();
        single["model_options"][disabled] = json!(false);
        single["closure"].as_object_mut().unwrap().remove(disabled);
        single.as_object_mut().unwrap().remove(schedule);
        let selected = json_request(
            &app,
            "/simulate/transient",
            "POST",
            single.clone(),
            StatusCode::OK,
        )
        .await;
        single["output_mode"] = json!("all_steps");
        let full = json_request(&app, "/simulate/transient", "POST", single, StatusCode::OK).await;
        assert_eq!(selected["status"], "converged", "{disabled}: {selected}");
        assert_eq!(full["status"], "converged", "{disabled}: {full}");
        assert_eq!(selected["model_stamp"], full["model_stamp"]);
        assert_eq!(selected["accepted_steps"].as_array().unwrap().len(), 1);
        assert_eq!(transient_summary(&selected), transient_summary(&full));
    }
}

#[tokio::test]
async fn production_router_only_mounts_the_calculation_api_v2() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    for (method, path, status) in [
        ("GET", "/api/health", StatusCode::OK),
        ("GET", "/api/v2/networks", StatusCode::OK),
        ("GET", "/api/v2/runs", StatusCode::OK),
        ("GET", "/api/networks", StatusCode::NOT_FOUND),
        ("PUT", "/api/compressor/map-mode", StatusCode::NOT_FOUND),
        ("POST", "/api/nova/validate", StatusCode::NOT_FOUND),
        ("GET", "/api/ws/sim", StatusCode::NOT_FOUND),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .method(method)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status, "{method} {path}");
    }
}

#[tokio::test]
async fn historical_export_retains_its_report_units_and_numeric_encoding() {
    let directory = tempfile::tempdir().unwrap();
    let app = app(directory.path().into(), &[]);
    let original = r#"{
      "schema_version": "gazflow-export/v1",
      "simulation": {
        "id": "sim-historical",
        "model": {"version": "0.2.0", "solver": "historical"},
        "solver": {"converged": true, "iterations": 4}
      },
      "units": {"pressure": "bar", "flow": "m3/s"},
      "results": {
        "pressures": [{"node_id": "B", "pressure": 66.30}],
        "flows": [{"pipe_id": "SJ", "from": "S", "to": "J", "flow": -10.0, "abs_flow": 10.0, "direction": "reverse"}]
      },
      "stats": {"node_count": 1, "pipe_count": 1, "min_pressure": 66.30, "max_abs_flow": 10.0}
    }"#;
    let (status, content_type, response) = send(
        &app,
        "/exports/read",
        "POST",
        "application/json",
        "application/json",
        original,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "application/json");
    let view: Value = serde_json::from_slice(&response).unwrap();
    assert_eq!(view["compatibility"], "modèle 0.x, non comparable");
    assert_eq!(
        view["original"],
        serde_json::from_str::<Value>(original).unwrap()
    );
    assert!(std::str::from_utf8(&response).unwrap().contains(original));
}

#[tokio::test]
async fn long_pipe_transient_defaults_to_a_mesh_that_fits_the_step_limits() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let long_network = NETWORK.replace(
        r#"<length value="1000" unit="m"/>"#,
        r#"<length value="100000" unit="m"/>"#,
    );
    assert_ne!(long_network, NETWORK);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", long_network.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let request = |declared: Option<f64>| {
        let mut closure = json!({
            "temperature_k": 288.15,
            "mole_fractions": {"CH4": 1.0},
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
        });
        if let Some(length) = declared {
            closure["max_cell_length_m"] = json!(length);
        }
        json!({
            "network_id": imported["document"]["network_id"],
            "delivery": "batch", "duration_s": 1200,
            "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
            "solver_options": {"integrator": "tr_bdf2"},
            "closure": closure,
            "initial": {"method": "steady", "conditions": {"pressure_pa_abs": {"source": 5e6}}},
            "boundary_profiles": {
                "pressure_pa_abs": {"source": {"interpolation": "step", "points": [
                    {"time_s": 0, "value": 5e6}
                ]}},
                "mass_injection_kg_s": {"sink": {"interpolation": "step", "points": [
                    {"time_s": 0, "value": 0}
                ]}}
            },
            "output_times_s": [600, 1200],
        })
    };
    // One cell for 100 km was the former default: the inverse-CFL floor exceeds the step.
    let single_cell = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request(Some(1.0e9)),
        StatusCode::OK,
    )
    .await;
    assert_eq!(single_cell["status"], "ill_posed", "{single_cell}");
    assert!(
        single_cell["reason"]
            .as_str()
            .unwrap()
            .contains("cannot fit a step")
    );
    assert_eq!(single_cell["mesh"]["source"], "declared");
    assert_eq!(single_cell["mesh"]["max_cell_length_m"], 1.0e9);

    let defaulted = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request(None),
        StatusCode::OK,
    )
    .await;
    assert_eq!(defaulted["status"], "converged", "{defaulted}");
    assert_eq!(defaulted["mesh"]["source"], "default");
    let length = defaulted["mesh"]["max_cell_length_m"].as_f64().unwrap();
    assert!(
        length < 100_000.0 && 100_000.0 / length <= 1000.0,
        "{length}"
    );

    let declared = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request(Some(25_000.0)),
        StatusCode::OK,
    )
    .await;
    assert_eq!(declared["status"], "converged", "{declared}");
    assert_eq!(declared["mesh"]["source"], "declared");
    assert_eq!(declared["mesh"]["max_cell_length_m"], 25_000.0);
    // The mesh is part of the stamped boundaries fingerprint.
    assert_ne!(
        declared["model_stamp"]["boundaries_sha256"],
        defaulted["model_stamp"]["boundaries_sha256"]
    );
}

#[tokio::test]
async fn transient_conditional_events_publish_their_trigger_and_action_instants() {
    // Hypotheses of the test: a valve `gate` parallel to the pipe, a 5 kg/s withdrawal at the
    // sink, and a source pressure falling linearly from 5.00 to 4.90 MPa over 400 s. The
    // threshold of 4.95 MPa is therefore crossed at 200 s.
    let net = NETWORK.replace(
        "</connections>",
        r#"<valve id="gate" from="source" to="sink"/></connections>"#,
    );
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("atmosphere_pa_abs", b"101325"),
            ("net", net.as_bytes()),
        ],
        StatusCode::CREATED,
    )
    .await;
    let request = |event: Value| {
        json!({
            "network_id": imported["document"]["network_id"],
            "delivery": "batch", "duration_s": 400,
            "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
            "solver_options": {"step_control": {"adaptive": false, "max_seconds": 25}},
            "closure": {
                "temperature_k": 288.15,
                "mole_fractions": {"CH4": 1.0},
                "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200.0, "specific_gas_constant_j_kg_k": 518.0}
            },
            "initial": {"method": "steady", "conditions": {
                "pressure_pa_abs": {"source": 5e6}, "mass_injection_kg_s": {"sink": -5}
            }},
            "boundary_profiles": {
                "pressure_pa_abs": {"source": {"interpolation": "linear", "points": [
                    {"time_s": 0, "value": 5e6}, {"time_s": 400, "value": 4.9e6}
                ]}},
                "mass_injection_kg_s": {"sink": {"interpolation": "step", "points": [
                    {"time_s": 0, "value": -5}
                ]}}
            },
            "conditional_events": [event]
        })
    };
    let event = |threshold: f64, node: &str| {
        json!({
            "id": "low-source",
            "quantity": {"kind": "node_pressure", "node_id": node},
            "direction": "below", "threshold": threshold, "rearm_threshold": 4.99e6,
            "time_tolerance_s": 10, "delay_s": 50,
            "action": {"kind": "close", "element_id": "gate"}
        })
    };
    let run = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request(event(4.95e6, "source")),
        StatusCode::OK,
    )
    .await;
    assert_eq!(run["status"], "converged", "{run}");
    let events = run["events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{run}");
    let record = &events[0];
    let (lower, trigger, action) = (
        record["bracket_start_s"].as_f64().unwrap(),
        record["trigger_time_s"].as_f64().unwrap(),
        record["action_time_s"].as_f64().unwrap(),
    );
    assert_eq!(record["event_id"], "low-source");
    assert_eq!(record["tolerance_met"], true);
    assert_eq!(run["conditional_monitoring"], json!({
        "status": "sampled", "unresolved_intervals": []
    }));
    assert!(
        lower <= 200.0 + 1e-6 && 200.0 <= trigger + 1e-6,
        "[{lower}, {trigger}]"
    );
    assert!(trigger - lower <= 10.0);
    assert_eq!(action, trigger + 50.0);
    let steps = run["accepted_steps"].as_array().unwrap();
    assert!(
        steps.iter().any(|step| step["time_s"] == json!(action)),
        "a step ends at the action"
    );
    let mut final_only = request(event(4.95e6, "source"));
    final_only["output_mode"] = json!("requested");
    let selected = json_request(
        &app,
        "/simulate/transient",
        "POST",
        final_only,
        StatusCode::OK,
    )
    .await;
    assert_eq!(selected["events"], run["events"]);
    assert_eq!(selected["conditional_monitoring"], run["conditional_monitoring"]);
    assert_eq!(selected["accepted_step_count"], steps.len());
    assert_eq!(selected["accepted_steps"], json!([steps.last().unwrap()]));

    // The 400 s input knot remains an imposed end of step. The extra millisecond
    // is below the minimum step, after the valve action and its Euler restart.
    let mut interrupted = request(event(4.95e6, "source"));
    interrupted["duration_s"] = json!(400.001);
    let interrupted = json_request(
        &app,
        "/simulate/transient",
        "POST",
        interrupted,
        StatusCode::OK,
    )
    .await;
    assert_eq!(interrupted["status"], "ill_posed", "{interrupted}");
    assert!(
        interrupted["reason"]
            .as_str()
            .unwrap()
            .contains("cannot fit a step")
    );
    assert_eq!(interrupted["last_accepted_time_s"], 400.0);
    assert_eq!(interrupted["accepted_step_count"], steps.len());
    assert_eq!(interrupted["accepted_steps"], run["accepted_steps"]);
    assert_eq!(interrupted["summary"]["requested_end_s"], 400.001);
    assert_eq!(interrupted["summary"]["last_accepted_time_s"], 400.0);
    assert_eq!(
        interrupted["summary"]["accepted"],
        run["summary"]["accepted"]
    );
    assert_eq!(interrupted["events"], run["events"]);
    assert_eq!(interrupted["conditional_monitoring"], run["conditional_monitoring"]);
    assert!(run["restart_euler_steps"].as_u64().unwrap() > 0);
    assert_eq!(
        interrupted["restart_euler_steps"],
        run["restart_euler_steps"]
    );

    let mut unresolved = request(event(4.95e6, "source"));
    unresolved["conditional_events"][0]["time_tolerance_s"] = json!(0.01);
    unresolved["duration_s"] = json!(400.001);
    unresolved["output_mode"] = json!("requested");
    let unresolved = json_request(
        &app, "/simulate/transient", "POST", unresolved, StatusCode::OK,
    ).await;
    assert_eq!(unresolved["status"], "ill_posed", "{unresolved}");
    let record = &unresolved["events"][0];
    assert_eq!(record["tolerance_met"], false);
    assert_eq!(unresolved["conditional_monitoring"], json!({
        "status": "unresolved",
        "unresolved_intervals": [{
            "event_id": record["event_id"], "start_time_s": record["bracket_start_s"],
            "end_time_s": record["trigger_time_s"], "reason": "time_tolerance"
        }]
    }));

    // Unknown identifiers are refused as inputs, with the object named.
    let refused = json_request(
        &app,
        "/simulate/transient",
        "POST",
        request(event(4.95e6, "nowhere")),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert!(refused.to_string().contains("nowhere"), "{refused}");
}
