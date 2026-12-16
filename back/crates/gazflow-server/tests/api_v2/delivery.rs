use super::*;

#[tokio::test]
async fn gas_delivery_audit_survives_sparse_publication_and_replay() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(tmp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", b"gaslib"),
            ("net", NETWORK.as_bytes()),
            ("atmosphere_pa_abs", b"101325"),
        ],
        StatusCode::CREATED,
    )
    .await;
    use gazflow_core::options::{EosModel, ModelOptions, SolverOptions, StepControl};
    let model = ModelOptions {
        eos: EosModel::IdealGas,
        quality: true,
        ..ModelOptions::default()
    };
    let solver = SolverOptions {
        step_control: StepControl {
            adaptive: false,
            max_seconds: 10.0,
            ..StepControl::default()
        },
        ..SolverOptions::default()
    };
    let mut study = json!({
        "network_id":imported["document"]["network_id"], "delivery":"batch", "duration_s":40,
        "model_options": model,
        "solver_options": solver,
        "closure":{
            "temperature_k":288.15,"mole_fractions":{"CH4":1.0},
            "eos":{"model":"ideal_gas","cp_j_kg_k":2200.0},
            "quality":{
                "injection_composition":{"source":[1.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0]},
                "combustion_temperature":"c25","metering_temperature":"c15",
                "max_iterations":80,"damping":0.85,"mole_fraction_tolerance":1e-10
            }
        },
        "initial":{"method":"steady","conditions":{"pressure_pa_abs":{"source":3e6},"mass_injection_kg_s":{"sink":-10.0}}},
        "boundary_profiles":{},
        "delivery_audit":{"injection_nodes":["source"],"delivery_nodes":{"sink":{"minimum_hydrogen_mole_fraction":0.0,"maximum_hydrogen_mole_fraction":0.0}}},
        "transport_cost":{
            "rule":"source_mass_v1","opening_stock_eur_per_kg":0.4,
            "purchase_eur_per_kg":{"source":0.5},"loss_nodes":[],
            "electricity_energy_j":3.6e6,"electricity_eur_per_mwh":100.0,"operating_cost_eur":1.1
        }
    });
    let full = json_request(
        &app,
        "/simulate/transient",
        "POST",
        study.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(full["status"], "converged", "{full}");
    study["output_mode"] = json!("requested");
    let sparse = json_request(
        &app,
        "/simulate/transient",
        "POST",
        study.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(sparse["status"], "converged", "{sparse}");
    save_http_example("delivery-request", &study);
    save_http_example("delivery-response", &sparse);
    assert_eq!(sparse["accepted_steps"].as_array().unwrap().len(), 1);
    assert_eq!(full["delivery_audit"], sparse["delivery_audit"]);
    let costs = &sparse["transport_cost"];
    assert_eq!(full["transport_cost"], *costs);
    assert_eq!(costs["status"], "allocated", "{costs}");
    let report = &costs["report"];
    assert_eq!(report["duration_s"], 40.0);
    assert!((report["deliveries"]["sink"]["gas_eur"].as_f64().unwrap() - 160.0).abs() < 1e-9);
    assert!((report["shared_cost_eur"].as_f64().unwrap() - 1.2).abs() < 1e-9);
    assert!(report["signed_residual_eur"].as_f64().unwrap().abs() < 1e-7);

    let total = &sparse["delivery_audit"];
    assert_eq!(total["duration_s"], 40.0);
    let outlet = &total["deliveries"]["sink"];
    assert!((outlet["mass_kg"].as_f64().unwrap() - 400.0).abs() < 1e-9);
    assert_eq!(outlet["hydrogen"]["hydrogen_above_maximum_s"], 0.0);
    assert_eq!(outlet["origin_mass_kg"]["source_kg"]["source"], 0.0);
    assert!(
        (outlet["gross_energy_j"].as_f64().unwrap() - 400.0 * 890_580.0 / 0.016_042_46).abs()
            < 1e-4
    );
    assert_eq!(
        sparse["accepted_steps"][0]["quality"]["delivery_audit_cumulative"],
        *total
    );
    assert_eq!(
        sparse["accepted_steps"][0]["quality"]["balance"]["delivery_audit"]["duration_s"],
        10.0
    );
    let run = sparse["run_id"].as_str().unwrap();
    let archived = json_request(
        &app,
        &format!("/runs/{run}/export"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(archived["result"]["delivery_audit"], *total);
    assert_eq!(archived["result"]["transport_cost"], *costs);
    let (status, _, zip) = send(
        &app,
        &format!("/runs/{run}/study"),
        "GET",
        "application/zip",
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, body) = send(
        &app,
        "/studies/replay",
        "POST",
        "application/zip",
        "application/json",
        zip,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let replay: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(replay["delivery_audit"], *total);
    assert_eq!(replay["transport_cost"], *costs);

    let mut invalid_cost = study.clone();
    invalid_cost["transport_cost"]["purchase_eur_per_kg"] = json!({});
    let rejected = json_request(
        &app,
        "/simulate/transient",
        "POST",
        invalid_cost,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(rejected["field"], "transport_cost");
    let mut no_cost = study.clone();
    no_cost.as_object_mut().unwrap().remove("transport_cost");
    let baseline = json_request(&app, "/simulate/transient", "POST", no_cost, StatusCode::OK).await;
    assert!(baseline.get("transport_cost").is_none());
    assert_eq!(baseline["model_stamp"], sparse["model_stamp"]);
    assert_eq!(baseline["delivery_audit"], sparse["delivery_audit"]);

    study["delivery_audit"]["delivery_nodes"]["sink"] =
        json!({"minimum_hydrogen_mole_fraction":0.21,"maximum_hydrogen_mole_fraction":0.20});
    let invalid = json_request(
        &app,
        "/simulate/transient",
        "POST",
        study,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(invalid["field"], "delivery_audit");
}
