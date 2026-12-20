use super::*;
use gazflow_study::characteristic_pipe::simulate;

const PATH: &str = "/studies/characteristic-pipe";

fn example() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../docs/science/validation/transient/ondes/suivi/etude.json"
    ))
    .unwrap()
}

#[tokio::test]
async fn returns_the_full_offline_series_in_all_three_closure_modes() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    for (closure, action) in [
        (
            json!({"kind":"below","outlet_pa":2999754.8828125}),
            json!(6.75),
        ),
        (json!({"kind":"at","time_s":6.25}), json!(6.25)),
        (json!({"kind":"never"}), Value::Null),
    ] {
        let mut study = example();
        study["closure"] = closure;
        if action.is_null() {
            study.as_object_mut().unwrap().remove("profile_times_s");
        }
        let expected = simulate(serde_json::from_value(study.clone()).unwrap()).unwrap();
        let reply = json_request(&router, PATH, "POST", study.clone(), StatusCode::OK).await;
        assert_eq!(reply, serde_json::to_value(expected).unwrap());
        assert_eq!(reply["method"], "isolated_characteristic_pipe/v1");
        assert_eq!(reply["action_s"], action);
        let samples = reply["samples"].as_array().unwrap();
        assert_eq!(samples.last().unwrap()["t"], 8.0);
        if action.is_null() {
            assert_eq!(reply["profiles"], json!([]));
        } else {
            let time = action.as_f64().unwrap();
            let index = samples.iter().position(|row| row["t"] == time).unwrap();
            assert!(samples[index]["flow"].as_f64().unwrap() < 0.);
            let retained = samples[index]["mass"].as_f64().unwrap();
            assert!(samples[index + 1..].iter().all(|row| {
                row["flow"] == 0.0
                    && row["inlet_kg"] == 0.0
                    && row["outlet_kg"] == 0.0
                    && (row["mass"].as_f64().unwrap() - retained).abs() <= 1e-7
            }));
        }
        if study["closure"]["kind"] == "below" {
            save_http_example("characteristic-pipe-request", &study);
            save_http_example("characteristic-pipe", &reply);
        }
    }
}

#[tokio::test]
async fn rejects_network_options_conflicting_closures_and_unsupported_physics() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    for (key, value) in [
        ("network_id", json!("not-applicable")),
        ("solver_options", json!({"method":"tr_bdf2"})),
        ("role", json!("admin")),
        ("closure", json!({"kind":"never","outlet_pa":2000000})),
        ("closure", json!({"kind":"at","time_s":1,"delay_s":0.2})),
        ("closure", json!({"kind":"below","outlet_pa":3e6})),
        ("closure", json!({"kind":"at","time_s":9})),
        ("profile_times_s", json!([4, 4])),
        ("max_step_s", json!(0)),
    ] {
        let mut study = example();
        study[key] = value;
        let error = json_request(&router, PATH, "POST", study, StatusCode::BAD_REQUEST).await;
        assert!(error["field"].is_string());
        assert!(error.get("samples").is_none());
    }
    for (key, value) in [
        ("convective_term", json!(true)),
        ("roughness_m", json!(0.0)),
        ("source_pa", json!([[0, 3000000], [4, 2999000]])),
        ("source_pa", json!([[0, 3000000], [8, 2999000, 3]])),
    ] {
        let mut study = example();
        study["pipe"][key] = value;
        json_request(&router, PATH, "POST", study, StatusCode::BAD_REQUEST).await;
    }
}

#[tokio::test]
async fn rejects_oversized_input_and_work_without_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let mut study = example();
    study["padding"] = json!("x".repeat(256 * 1024));
    let error = json_request(&router, PATH, "POST", study, StatusCode::PAYLOAD_TOO_LARGE).await;
    assert_eq!(error["field"], "request");
    for (cells, dt, points, profiles, field) in [
        (4097, 0.125, 2, 0, "cells"),
        (64, 0.125, 1025, 0, "pipe.source_pa"),
        (64, 0.125, 2, 65, "profile_times_s"),
        (4096, 0.125, 2, 17, "profile_times_s"),
        (1, 0.0001, 2, 0, "budget"),
        (4096, 0.01, 2, 0, "budget"),
    ] {
        let mut study = example();
        study["cells"] = json!(cells);
        study["max_step_s"] = json!(dt);
        study["profile_times_s"] =
            json!((1..=profiles).map(|i| i as f64 / 10.).collect::<Vec<_>>());
        study["pipe"]["source_pa"] = json!(
            (0..points)
                .map(|i| [8. * i as f64 / (points - 1) as f64, 3e6])
                .collect::<Vec<_>>()
        );
        let error = json_request(&router, PATH, "POST", study, StatusCode::BAD_REQUEST).await;
        assert_eq!(error["field"], field);
        assert!(error.get("samples").is_none());
    }
}
