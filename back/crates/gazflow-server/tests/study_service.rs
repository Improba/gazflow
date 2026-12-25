//! Replay an existing GasLib-11 fixed-command case, without any configuration search.
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use gazflow_core::units::ReferenceConditions;
use gazflow_io::{
    v2::gaslib::{self, FlowDensities},
    workspace,
};
use gazflow_server::{api, store::ScenarioRepo};
use gazflow_study::PreparedTransient;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

fn fixture() -> Value {
    let study: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/science/validation/stations/gaslib11-service.json"
    ))
    .unwrap();
    let gas = &study["gas"];
    let normal = ReferenceConditions::default();
    let r = normal.pressure_pa.pascals()
        / (gas["normal_density_kg_m3"].as_f64().unwrap() * normal.temperature_k.kelvin());
    let gamma = gas["cp_over_cv"].as_f64().unwrap();
    json!({
        "duration_s":120.0, "output_times_s":[60,120], "output_mode":"requested",
        "model_options":{"eos":"ideal_gas","friction":"nikuradse"},
        "solver_options":{"integrator":"implicit_euler","step_control":{"adaptive":false,"max_seconds":30}},
        "closure":{"temperature_k":gas["temperature_k"],"mole_fractions":{"CH4":1.0},
            "eos":{"model":"ideal_gas","cp_j_kg_k":gamma*r/(gamma-1.),"specific_gas_constant_j_kg_k":r}},
        "initial":{"method":"steady","conditions":study["conditions"]},
        "boundary_profiles":{}
    })
}

#[tokio::test]
async fn gaslib11_fixed_commands_match_the_service() {
    let app = api::create_v2_router(
        vec!["GasLib-11".into()],
        workspace::data_dir(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    let mut request = fixture();
    request["network_id"] = json!("GasLib-11");
    request["delivery"] = json!("batch");
    let response = app
        .oneshot(
            Request::post("/api/v2/simulate/transient")
                .header("content-type", "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let http: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(status.is_success(), "{http}");
    assert_eq!(http["status"], "converged", "{}", http["reason"]);
    let steps = http["accepted_steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        steps[0]["compressor_stations"].as_object().unwrap().len(),
        2
    );
    // The fingerprint covers the default mesh, sized with the adiabatic speed of the default
    // thermal relaxation storage. With `pipe_storage: isothermal`, it is still
    // e604052aa98651e57b2b87e4db8424d132449b1134f4f9f6c7dfbf0bddd086dd, the value before the
    // relaxation became the default.
    assert_eq!(
        http["model_stamp"]["boundaries_sha256"],
        "dd4f79e55e9556286427f5a890708059b5ca9f36b4d6c0f692ba47a88d8fa040"
    );
    assert!(
        (steps[0]["pressure_pa_abs"]["exit01"].as_f64().unwrap() - 4_207_166.359_449_930_5).abs()
            < 1e-6
    );
    let dat = workspace::data_dir();
    let network = Arc::new(
        gaslib::load_network(&dat.join("GasLib-11.net"), Some(&dat.join("GasLib-11.cs")))
            .unwrap()
            .to_mass_flow_network(&FlowDensities::default())
            .unwrap(),
    );
    let direct = PreparedTransient::prepare(
        network.clone(),
        serde_json::from_str(&fixture().to_string()).unwrap(),
    )
    .unwrap();
    let mut count = 0;
    let execution = direct
        .run(|sample, _| {
            let step = &sample.values;
            let published = &steps[count];
            let mut outlet = step.hydraulics.mass_flow_kg_s.clone();
            for (id, points) in &step.state.pipes {
                outlet.insert(id.clone(), points.last().unwrap().mass_flow_kg_s);
            }
            for (id, station) in &step.hydraulics.compressor_stations {
                outlet.insert(id.clone(), station.m_out_kg_s);
            }
            assert_eq!(published["time_s"], sample.time_s);
            assert_eq!(
                published["pressure_pa_abs"],
                json!(step.state.pressure_pa_abs)
            );
            assert_eq!(
                published["inlet_mass_flow_kg_s"],
                json!(step.hydraulics.mass_flow_kg_s)
            );
            assert_eq!(published["outlet_mass_flow_kg_s"], json!(outlet));
            assert_eq!(
                published["compressor_stations"],
                json!(step.hydraulics.compressor_stations)
            );
            assert_eq!(published["linepack_kg"], step.linepack_kg);
            count += 1;
        })
        .unwrap();
    assert_eq!(count, steps.len());
    assert_eq!(http["status"], json!(execution.status));
    assert_eq!(execution.accepted_times_s, [30., 60., 90., 120.]);
    assert_eq!(http["summary"], json!(execution.summary));
    let departure = &http["initial_equilibrium"];
    let checked = execution.initial_equilibrium.as_ref().unwrap();
    assert_eq!(departure["is_equilibrium"], checked.is_equilibrium);
    assert_eq!(departure["scaled_residual"], json!(checked.report.scaled_residual));
    for name in [
        "scaled_residual",
        "relative_mass_imbalance",
        "max_relative_pressure_mismatch",
        "max_relative_density_mismatch",
    ] {
        assert!(departure[name].as_f64().is_some_and(|v| v.is_finite() && v >= 0.0));
    }
    let stations = http["summary"]["stations"].as_object().unwrap();
    assert_eq!(stations.len(), 2);
    for station in stations.values() {
        for flow in ["outlet_kg_s", "fuel_kg_s"] {
            assert_eq!(station[flow]["coverage"]["complete"], 4);
        }
        let margins = station["margins"].as_array().unwrap();
        assert!(!margins.is_empty());
        assert!(margins.iter().all(|m| m["observed_steps"] == 4));
    }
    assert_eq!(
        http["accepted_step_count"],
        execution.accepted_times_s.len()
    );
    assert_eq!(http["model_stamp"], json!(direct.stamp()));
    let portable = serde_json::to_string(direct.input()).unwrap();
    let replay =
        PreparedTransient::prepare(network, serde_json::from_str(&portable).unwrap()).unwrap();
    assert_eq!(json!(replay.stamp()), json!(direct.stamp()));
}

#[tokio::test]
async fn transient_rejects_unknown_top_level_fields() {
    let app = api::create_v2_router(
        vec!["GasLib-11".into()],
        workspace::data_dir(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    let mut request = fixture();
    request["network_id"] = json!("GasLib-11");
    request["delivery"] = json!("batch");
    request["typo_duration"] = json!(65);
    let response = app
        .oneshot(
            Request::post("/api/v2/simulate/transient")
                .header("content-type", "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(response.status().is_client_error());
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(
        std::str::from_utf8(&bytes)
            .unwrap()
            .contains("typo_duration")
    );
}
