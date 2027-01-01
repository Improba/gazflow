//! The local batch result must agree with HTTP, including off-grid pressure violations.
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use gazflow_io::workspace;
use gazflow_server::{api, store::ScenarioRepo};
use serde_json::{Value, json};
use tower::ServiceExt;

fn study() -> Value {
    serde_json::from_str(include_str!(
        "../../../../docs/testing/calcul-transient.json"
    ))
    .unwrap()
}

fn local(study: &Value, expected: u8) -> Value {
    let (code, response) = api::run_offline(
        &serde_json::to_vec(study).unwrap(),
        workspace::data_dir(),
        vec!["GasLib-11".into()],
    );
    assert_eq!(code, expected, "{response}");
    response
}

async fn batch(app: &axum::Router, study: &Value, expected: StatusCode) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::post("/api/v2/simulate/transient")
                .header("content-type", "application/json")
                .body(Body::from(study["request"].to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&bytes));
    serde_json::from_slice(&bytes).unwrap()
}

fn client() -> (axum::Router, tokio::runtime::Runtime) {
    let app = api::create_v2_router(
        vec!["GasLib-11".into()],
        workspace::data_dir(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    (app, runtime)
}

fn compare_batch(
    app: &axum::Router,
    runtime: &tokio::runtime::Runtime,
    study: &Value,
    code: u8,
) -> Value {
    let mut offline = local(study, code);
    assert_eq!(offline["schema_version"], "gazflow-calculation-result/v1");
    assert_eq!(offline["kind"], "transient");
    assert_eq!(offline["network_id"], "GasLib-11");
    assert_eq!(offline["network_sha256"], study["network_sha256"]);
    assert_eq!(offline.get("replay"), Some(&Value::Null));
    let mut result = offline["result"].take();
    let mut http = runtime.block_on(batch(app, study, StatusCode::OK));
    for body in [&mut http, &mut result] {
        assert!(
            body["run_id"]
                .take()
                .as_str()
                .unwrap()
                .starts_with("transient-")
        );
    }
    assert_eq!(result, http);
    assert_eq!(
        result["calendar_origin"],
        study["request"]["calendar_origin"]
    );
    assert_eq!(result["output_mode"], study["request"]["output_mode"]);
    result
}

#[test]
fn batch_matches_http_for_all_steps_requested_outputs_and_an_interruption() {
    let (app, runtime) = client();
    let compare = |study: &Value, code| compare_batch(&app, &runtime, study, code);
    let mut study = study();
    let selected = compare(&study, 0);
    assert_eq!(selected["status"], "converged");
    assert_eq!(selected["accepted_steps"].as_array().unwrap().len(), 1);
    let last = &selected["accepted_steps"][0];
    assert_eq!(last["time_s"], 60.0);
    assert!(last["pressure_pa_abs"]["entry01"].as_f64().unwrap() > 4e6);
    let limits = &selected["summary"]["node_pressure_limits"];
    assert_eq!(limits["bounded_nodes"], 11);
    assert_eq!(
        limits["coverage"]["complete"],
        selected["accepted_step_count"]
    );
    assert!(limits["violated_steps"].as_u64().unwrap() > 0);
    let minimum = &limits["minimum"];
    assert_eq!(minimum["node"], "entry01");
    assert_eq!(minimum["bound"], "min");
    assert_eq!(minimum["time_s"], 30.0);
    assert_eq!(minimum["boundary_pa_abs"], 4e6);
    assert!((minimum["margin_pa"].as_f64().unwrap() + 10000.0).abs() < 1e-4);

    study["request"]["output_mode"] = json!("all_steps");
    let full = compare(&study, 0);
    assert_eq!(full["summary"], selected["summary"]);
    let steps = full["accepted_steps"].as_array().unwrap();
    assert_eq!(steps.len(), 6);
    assert_eq!(steps.last().unwrap(), last);
    assert_eq!(
        steps[2]["pressure_pa_abs"]["entry01"],
        minimum["pressure_pa_abs"]
    );

    // The final millisecond lies below the minimum time step after the last profile knot.
    study["request"]["output_mode"] = json!("requested");
    study["request"]["duration_s"] = json!(60.001);
    let partial = compare(&study, 3);
    assert_eq!(partial["status"], "ill_posed");
    assert!(partial["reason"].is_string());
    assert_eq!(partial["last_accepted_time_s"], 60.0);
    assert_eq!(partial["accepted_steps"], selected["accepted_steps"]);
    assert_eq!(partial["summary"]["node_pressure_limits"], *limits);
}

fn gerg_study() -> Value {
    let mut study = study();
    let request = &mut study["request"];
    request["model_options"]["eos"] = json!("gerg2008");
    request["closure"]["eos"] = json!({"model": "gerg2008"});
    request["closure"]["max_cell_length_m"] = json!(2000.0);
    request["output_mode"] = json!("all_steps");
    study
}

#[test]
fn gerg_isothermal_table_is_opt_in_and_tracks_direct_gerg_on_every_step() {
    let (app, runtime) = client();
    let mut study = gerg_study();
    let direct = compare_batch(&app, &runtime, &study, 0);
    assert_eq!(direct["model_stamp"]["eos_evaluation"], "direct");
    study["request"]["gerg_isothermal_table"] = json!(false);
    assert_eq!(compare_batch(&app, &runtime, &study, 0), direct);
    study["request"]["gerg_isothermal_table"] = json!(true);
    let tabulated = compare_batch(&app, &runtime, &study, 0);
    let stamp = &tabulated["model_stamp"];
    assert_eq!(stamp["eos_evaluation"], "pressure_table");
    assert_eq!(stamp["model_options"]["eos"], "gerg2008");
    assert_eq!(stamp["network_sha256"], study["network_sha256"]);
    for key in ["network_sha256", "model_options", "solver_options"] {
        assert_eq!(stamp[key], direct["model_stamp"][key]);
    }
    assert_ne!(
        stamp["boundaries_sha256"],
        direct["model_stamp"]["boundaries_sha256"]
    );

    // Same imposed 10 s grid. Check the actual inventory to catch a flag that
    // changes provenance but inadvertently keeps direct EOS evaluations.
    let reference = direct["accepted_steps"].as_array().unwrap();
    let steps = tabulated["accepted_steps"].as_array().unwrap();
    assert_eq!(reference.len(), 6);
    assert_eq!(steps.len(), reference.len());
    let mut changed = false;
    for (actual, expected) in steps.iter().zip(reference) {
        assert_eq!(actual["time_s"], expected["time_s"]);
        let difference = |a: &Value, b: &Value| (a.as_f64().unwrap() - b.as_f64().unwrap()).abs();
        let stock_error = difference(&actual["linepack_kg"], &expected["linepack_kg"]);
        assert!(stock_error < 1.0, "inventory difference {stock_error} kg");
        changed |= stock_error > 0.0;
        for (field, tolerance) in [
            ("pressure_pa_abs", 1.0),
            ("inlet_mass_flow_kg_s", 1e-3),
            ("outlet_mass_flow_kg_s", 1e-3),
        ] {
            let values = expected[field].as_object().unwrap();
            assert!(!values.is_empty());
            assert_eq!(actual[field].as_object().unwrap().len(), values.len());
            for (id, value) in values {
                let gap = difference(&actual[field][id], value);
                assert!(
                    gap < tolerance,
                    "{field}/{id} at {} s: {gap}",
                    actual["time_s"]
                );
            }
        }
    }
    assert!(changed, "no measurable effect on inventory from tabulation");
}

#[test]
fn gerg_isothermal_table_rejects_ideal_gas_and_transport_in_both_entry_points() {
    let (app, runtime) = client();
    let mut quality = gerg_study();
    let mut recipe = [0.0; 21];
    recipe[0] = 1.0;
    quality["request"]["model_options"]["quality"] = json!(true);
    quality["request"]["closure"]["quality"] = json!({
        "injection_composition": {"entry01": recipe, "entry02": recipe, "entry03": recipe},
        "combustion_temperature": "c25", "metering_temperature": "c0",
        "max_iterations": 80, "damping": 1.0, "mole_fraction_tolerance": 1e-10
    });
    let mut thermal = gerg_study();
    thermal["request"]["model_options"]["thermal"] = json!(true);
    thermal["request"]["closure"]["thermal"] = json!({
        "ground_temperature_k": 280.0, "default_heat_transfer_w_m2_k": 0.0,
        "injection_temperature_k": {"entry01": 288.15}, "temperature_tolerance_k": 1e-6,
        "pressure_tolerance_pa": 0.01, "max_iterations": 80, "damping": 1.0
    });
    for mut invalid in [study(), quality, thermal] {
        invalid["request"]["gerg_isothermal_table"] = json!(true);
        let error = local(&invalid, 2);
        assert_eq!(error["field"], "gerg_isothermal_table", "{error}");
        let http = runtime.block_on(batch(&app, &invalid, StatusCode::BAD_REQUEST));
        assert_eq!(http, error);
    }
}

#[test]
fn local_transient_rejects_streaming_invalid_origin_and_network_mismatch() {
    let mut study = study();
    study["request"]["delivery"] = json!("stream");
    assert_eq!(local(&study, 2)["field"], "delivery");
    study["request"]["delivery"] = json!("batch");
    study["request"]["calendar_origin"]["start_utc"] = json!("invalid");
    assert_eq!(local(&study, 2)["field"], "calendar_origin.start_utc");
    study["network_sha256"] = json!("f".repeat(64));
    assert_eq!(local(&study, 2)["field"], "network_sha256");
}

#[test]
fn refinement_caps_are_opt_in_stamped_and_applied_to_the_actual_grid() {
    let (app, runtime) = client();
    let mut study = study();
    study["request"]["output_mode"] = json!("all_steps");
    // The original 5.5 km mesh excludes the finer steps by inverse CFL.
    let mut coarse = study.clone();
    coarse["request"]["post_jump"] = json!({"span_s":10, "max_seconds":2.5});
    let rejected = compare_batch(&app, &runtime, &coarse, 3);
    assert_eq!(rejected["status"], "ill_posed");
    assert_eq!(rejected["accepted_step_count"], 0);
    study["request"]["closure"]["max_cell_length_m"] = json!(1500);
    let compare = |study: &Value| compare_batch(&app, &runtime, study, 0);
    let original = compare(&study);
    study["request"]["step_windows"] = json!([]);
    assert_eq!(compare(&study), original);
    study["request"]["post_jump"] = json!({"span_s":10, "max_seconds":5});
    let startup = compare(&study);
    assert_eq!(startup["accepted_steps"][0]["time_s"], 5.);
    study["request"]["step_windows"] = json!([
        {"start_s":0, "end_s":10, "max_seconds":2.5},
        {"start_s":30, "end_s":40, "max_seconds":5}
    ]);
    let refined = compare(&study);
    let times = refined["accepted_steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["time_s"].as_f64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(&times[..4], &[2.5, 5., 7.5, 10.]);
    assert!(times.windows(3).any(|w| w == [30., 35., 40.]), "{times:?}");
    assert_eq!(times.last().copied(), Some(60.));
    assert!(times.windows(2).any(|w| w[1] - w[0] > 5.));
    assert_eq!(
        original["model_stamp"]["solver_options"],
        refined["model_stamp"]["solver_options"]
    );
    let digest = |v: &Value| v["model_stamp"]["boundaries_sha256"].clone();
    assert_ne!(digest(&startup), digest(&original));
    assert_ne!(digest(&refined), digest(&startup));
    study["request"]["output_mode"] = json!("requested");
    let sparse = compare(&study);
    assert_eq!(sparse["model_stamp"], refined["model_stamp"]);
    assert_eq!(sparse["accepted_step_count"], times.len());
    assert_eq!(
        sparse["accepted_steps"],
        json!([refined["accepted_steps"][times.len() - 1]])
    );
}

#[test]
fn refinement_rejects_bad_intervals_and_excessive_step_budgets_before_integration() {
    let (app, runtime) = client();
    for (field, value) in [
        ("post_jump", Value::Null),
        (
            "post_jump",
            json!({"span_s":10,"max_seconds":2,"unexpected":1}),
        ),
        ("parcel_refinement", Value::Null),
        ("transport_execution", json!("parallel")),
    ] {
        let mut bad = study();
        bad["request"][field] = value;
        assert_eq!(local(&bad, 2)["field"], "request");
        let body = runtime.block_on(batch(&app, &bad, StatusCode::BAD_REQUEST));
        assert_eq!(body["field"], "request");
    }
    for (field, value, duration) in [
        ("post_jump", json!({"span_s":0,"max_seconds":1}), 60),
        ("post_jump", json!({"span_s":1,"max_seconds":11}), 60),
        (
            "step_windows",
            json!([{"start_s":0,"end_s":61,"max_seconds":1}]),
            60,
        ),
        (
            "step_windows",
            json!([{"start_s":0,"end_s":10,"max_seconds":0.01}]),
            60,
        ),
        (
            "step_windows",
            json!([{"start_s":0,"end_s":30,"max_seconds":1},{"start_s":29,"end_s":40,"max_seconds":1}]),
            60,
        ),
        (
            "step_windows",
            json!(vec![json!({"start_s":0,"end_s":1,"max_seconds":1}); 1025]),
            60,
        ),
        (
            "parcel_refinement",
            json!({"outlet_count":1,"horizon_s":60,"subdivisions":10}),
            60,
        ),
        ("post_jump", json!({"span_s":10,"max_seconds":0.1}), 240000),
        (
            "step_windows",
            json!([{"start_s":0,"end_s":200000,"max_seconds":0.1}]),
            240000,
        ),
    ] {
        let mut study = study();
        study["request"][field] = value;
        study["request"]["duration_s"] = json!(duration);
        let error = local(&study, 2);
        assert_eq!(error["field"], field, "{error}");
        if duration == 240000 {
            assert!(error.to_string().contains("GAZFLOW_MAX_STEPS"));
        }
        assert_eq!(
            runtime.block_on(batch(&app, &study, StatusCode::BAD_REQUEST)),
            error
        );
    }
}

#[test]
fn refinement_of_composition_records_the_stationary_pipe_selection() {
    let (app, runtime) = client();
    let mut study = study();
    study["request"]["closure"]["max_cell_length_m"] = json!(2000);
    let mut recipe = [0.0; 21];
    recipe[0] = 1.0;
    study["request"]["model_options"]["quality"] = json!(true);
    study["request"]["closure"]["quality"] = json!({
        "injection_composition": {"entry01": recipe, "entry02": recipe, "entry03": recipe},
        "combustion_temperature": "c25", "metering_temperature": "c0",
        "max_iterations": 80, "damping": 1.0, "mole_fraction_tolerance": 1e-10
    });
    study["request"]["parcel_reduction"] =
        json!({"max_parcels_per_pipe":100,"mole_fraction_bin_width":0.001});
    let global = compare_batch(&app, &runtime, &study, 0);
    assert!(global.get("refined_parcels").is_none());
    study["request"]["parcel_refinement"] =
        json!({"outlet_count":1,"horizon_s":60,"subdivisions":10});
    let selection_only = compare_batch(&app, &runtime, &study, 0);
    assert_ne!(
        global["model_stamp"]["boundaries_sha256"],
        selection_only["model_stamp"]["boundaries_sha256"]
    );
    study["request"]["post_jump"] = json!({"span_s":10,"max_seconds":5});
    study["request"]["step_windows"] = json!([{"start_s":30,"end_s":40,"max_seconds":5}]);
    let refined = compare_batch(&app, &runtime, &study, 0);
    assert_ne!(
        global["model_stamp"]["boundaries_sha256"],
        refined["model_stamp"]["boundaries_sha256"]
    );
    assert_eq!(refined["refined_parcels"]["subdivisions"], 10);
    assert_eq!(
        refined["refined_parcels"]["pipes"],
        json!(["pipe04_N02_exit01"])
    );
    runtime.block_on(async {
        let run = batch(&app, &study, StatusCode::OK).await;
        let id = run["run_id"].as_str().unwrap();
        let package = app
            .clone()
            .oneshot(
                Request::get(format!("/api/v2/runs/{id}/study"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(package.status(), StatusCode::OK);
        let replay = app
            .clone()
            .oneshot(
                Request::post("/api/v2/studies/replay")
                    .header("content-type", "application/zip")
                    .body(package.into_body())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = replay.status();
        let bytes = to_bytes(replay.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            status,
            StatusCode::OK,
            "{}",
            String::from_utf8_lossy(&bytes)
        );
        let replay: Value = serde_json::from_slice(&bytes).unwrap();
        for field in [
            "status",
            "model_stamp",
            "refined_parcels",
            "accepted_steps",
            "summary",
        ] {
            assert_eq!(replay[field], run[field], "{field}");
        }
    });
    for (key, value) in [("outlet_count", 0), ("horizon_s", 61), ("subdivisions", 1)] {
        let mut bad = study.clone();
        bad["request"]["parcel_refinement"][key] = json!(value);
        assert_eq!(local(&bad, 2)["field"], "parcel_refinement");
    }
    study["request"]["initial"]["conditions"]["mass_injection_kg_s"]["exit01"] = json!(0.0);
    let error = local(&study, 2);
    assert_eq!(error["field"], "parcel_refinement");
    assert_eq!(
        runtime.block_on(batch(&app, &study, StatusCode::BAD_REQUEST)),
        error
    );
}
