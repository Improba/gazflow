use std::{fs, io::Cursor, path::PathBuf};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{Request, StatusCode, header},
};
use gazflow_core::{
    network::{Network, SimulationConditions},
    result::Fingerprint,
};
use gazflow_server::api;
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
  <flowMin value="-360" unit="1000m_cube_per_hour"/><flowMax value="540" unit="1000m_cube_per_hour"/>
</pipe>
</connections>
</network>"#;

fn app(data_dir: PathBuf, datasets: &[&str]) -> Router {
    api::create_v2_router(
        datasets.iter().map(|id| (*id).into()).collect(),
        data_dir,
        2,
        gazflow_server::store::ScenarioRepo::open(None).unwrap(),
    )
}

async fn send(
    app: &Router,
    path: &str,
    method: &str,
    content_type: &str,
    accept: &str,
    body: impl Into<Body>,
) -> (StatusCode, String, Bytes) {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v2{path}"))
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT, accept)
        .body(body.into())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    (
        response.status(),
        content_type,
        to_bytes(response.into_body(), usize::MAX).await.unwrap(),
    )
}

async fn json_request(
    app: &Router,
    path: &str,
    method: &str,
    body: Value,
    expected: StatusCode,
) -> Value {
    let (status, content_type, body) = send(
        app,
        path,
        method,
        "application/json",
        "application/json",
        body.to_string(),
    )
    .await;
    assert_eq!(content_type, "application/json");
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&body));
    serde_json::from_slice(&body).unwrap()
}

fn multipart(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in parts {
        body.extend_from_slice(
            format!("--gazflow-test\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(value);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--gazflow-test--\r\n");
    body
}

async fn upload(app: &Router, parts: &[(&str, &[u8])], expected: StatusCode) -> Value {
    let (status, _, result) = send(
        app,
        "/networks/import",
        "POST",
        "multipart/form-data; boundary=gazflow-test",
        "application/json",
        multipart(parts),
    )
    .await;
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&result));
    serde_json::from_slice(&result).unwrap()
}

fn hash<T: serde::Serialize>(value: &T) -> Value {
    json!(Fingerprint::from_bytes(&serde_json::to_vec(value).unwrap()))
}

#[tokio::test]
async fn import_revision_solve_and_archive_retain_the_typed_inputs() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let multipart = [
        ("format", &b"gaslib"[..]),
        ("net", NETWORK.as_bytes()),
        ("atmosphere_pa_abs", &b"101325"[..]),
        ("flow_densities", &br#"{"by_id_kg_m3":{"pipe":1.0}}"#[..]),
    ];
    let imported = upload(&app, &multipart, StatusCode::CREATED).await;
    let document = &imported["document"];
    assert_eq!(
        document["network"]["edges"][0]["mass_flow_bounds_kg_s"],
        json!({"min": -100.0, "max": 150.0})
    );
    let network: Network = serde_json::from_value(document["network"].clone()).unwrap();
    assert_eq!(document["network_sha256"], hash(&network));
    let network_id = document["network_id"].as_str().unwrap();
    let path = format!("/networks/{network_id}");
    assert_eq!(
        &json_request(&app, &path, "GET", Value::Null, StatusCode::OK).await,
        document
    );

    let mut edited = document["network"].clone();
    edited["nodes"][1]["elevation_m"] = json!(2.0);
    let next = json_request(
        &app,
        &path,
        "PUT",
        json!({
            "base_sha256": document["network_sha256"], "network": edited,
        }),
        StatusCode::OK,
    )
    .await;
    assert_ne!(next["network_sha256"], document["network_sha256"]);
    assert_eq!(next["network"]["edges"], document["network"]["edges"]);
    let conflict = json_request(
        &app,
        &path,
        "PUT",
        json!({
            "base_sha256": document["network_sha256"], "network": document["network"],
        }),
        StatusCode::CONFLICT,
    )
    .await;
    assert_eq!(conflict["field"], "base_sha256");
    let other = upload(&app, &multipart, StatusCode::CREATED).await;
    assert_ne!(other["document"]["network_id"], document["network_id"]);
    assert_eq!(
        other["document"]["network_sha256"],
        document["network_sha256"]
    );

    let conditions =
        json!({"pressure_pa_abs":{"source":6000000}, "mass_injection_kg_s":{"sink":-2.0}});
    let mut request =
        json!({"network_id":network_id, "conditions": conditions, "preset":"g20_nominal"});
    let solved = json_request(
        &app,
        "/simulate/steady",
        "POST",
        request.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(solved["status"], "converged", "{solved}");
    assert_eq!(solved["units"]["pressure_basis"], "absolute");
    assert_eq!(
        solved["model_stamp"]["network_sha256"],
        next["network_sha256"]
    );
    let boundaries: SimulationConditions = serde_json::from_value(conditions).unwrap();
    assert_ne!(
        solved["model_stamp"]["boundaries_sha256"],
        hash(&boundaries),
        "the steady stamp also covers the gas closure"
    );
    assert_eq!(solved["values"]["closure"]["composition"][0], 1.0);
    assert_eq!(solved["values"]["mass_flow_kg_s"]["pipe"], 2.0);

    let export_path = format!("/runs/{}/export", solved["run_id"].as_str().unwrap());
    let archive = json_request(&app, &export_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(
        archive,
        json!({
            "schema_version": "gazflow-export/v2", "kind": "steady", "network_id": network_id, "result": solved,
        })
    );
    assert_eq!(
        json_request(
            &app,
            "/exports/read",
            "POST",
            archive.clone(),
            StatusCode::OK
        )
        .await,
        archive
    );
    let (status, media, csv) = send(
        &app,
        &export_path,
        "GET",
        "application/json",
        "application/json;q=0.1,text/csv;q=0.9",
        Body::empty(),
    )
    .await;
    assert_eq!(
        (status, media.as_str()),
        (StatusCode::OK, "text/csv; charset=utf-8")
    );
    let mut rows = csv::Reader::from_reader(csv.as_ref());
    let columns = rows.headers().unwrap().clone();
    assert_eq!(columns.get(2), Some("network_sha256"));
    assert_eq!(columns.get(16), Some("reference_temperature_k"));
    let measurements: Vec<_> = rows.records().map(|row| row.unwrap()).collect();
    assert!(measurements.iter().any(|row| row.get(9) == Some("pipe")
        && row.get(11) == Some("mass_flow_kg_s")
        && row.get(12).and_then(|value| value.parse::<f64>().ok()) == Some(2.0)));
    let (status, _, zip) = send(
        &app,
        &export_path,
        "GET",
        "application/json",
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    assert_eq!(
        serde_json::from_reader::<_, Value>(zip.by_name("result.json").unwrap()).unwrap(),
        archive
    );
    assert!(zip.by_name("result.csv").is_ok());
    let (status, _, _) = send(
        &app,
        &export_path,
        "GET",
        "application/json",
        "image/png",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_ACCEPTABLE);

    request["conditions"]["closed_elements"] = json!(["pipe"]);
    let diagnostic = json_request(&app, "/simulate/steady", "POST", request, StatusCode::OK).await;
    assert_eq!(diagnostic["status"], "ill_posed", "{diagnostic}");
    assert!(diagnostic.get("values").is_none());
    let path = format!("/runs/{}/export", diagnostic["run_id"].as_str().unwrap());
    let (status, _, bytes) = send(
        &app,
        &path,
        "GET",
        "application/json",
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert!(zip.by_name("result.json").is_ok());
    assert!(zip.by_name("result.csv").is_err());
    let (status, _, _) = send(
        &app,
        &path,
        "GET",
        "application/json",
        "text/csv",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_ACCEPTABLE);
}

#[tokio::test]
async fn steady_stamp_distinguishes_gas_closures_and_repeats_for_identical_requests() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let imported = upload(
        &app,
        &[
            ("format", &b"gaslib"[..]),
            ("net", NETWORK.as_bytes()),
            ("atmosphere_pa_abs", &b"101325"[..]),
            ("flow_densities", &br#"{"by_id_kg_m3":{"pipe":1.0}}"#[..]),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network_id = imported["document"]["network_id"].as_str().unwrap();
    let conditions =
        json!({"pressure_pa_abs":{"source":6000000}, "mass_injection_kg_s":{"sink":-2.0}});
    let stamp = async |preset: &str| {
        let solved = json_request(
            &app,
            "/simulate/steady",
            "POST",
            json!({"network_id": network_id, "conditions": conditions, "preset": preset}),
            StatusCode::OK,
        )
        .await;
        assert_eq!(solved["status"], "converged", "{solved}");
        solved["model_stamp"]["boundaries_sha256"].clone()
    };
    let methane = stamp("pure_ch4").await;
    assert_eq!(stamp("pure_ch4").await, methane);
    assert_ne!(stamp("g25").await, methane);
}

#[tokio::test]
async fn input_and_archive_errors_are_structured() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let missing = json!({"network_id":"absent", "conditions":{"pressure_pa_abs":{"source":600000}}, "preset":"g25"});
    let unknown = json_request(
        &app,
        "/simulate/steady",
        "POST",
        missing.clone(),
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_eq!(unknown["field"], "network_id");
    let mut preset = missing.clone();
    preset["preset"] = json!("inconnu");
    let unknown = json_request(
        &app,
        "/simulate/steady",
        "POST",
        preset,
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_eq!(unknown["field"], "preset");
    let mut bad = missing;
    bad["conditions"]["pressure_pa_abs"] = json!({});
    let error = json_request(
        &app,
        "/simulate/steady",
        "POST",
        bad,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(error["field"], "conditions.pressure_pa_abs");

    let legacy = json!({"schema_version":"gazflow-export/v1","simulation":{},"stats":{},"results":{},"units":{}});
    let view = json_request(
        &app,
        "/exports/read",
        "POST",
        legacy.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(view["compatibility"], "modèle 0.x, non comparable");
    assert_eq!(view["original"], legacy);
    let wrong = json_request(
        &app,
        "/exports/read",
        "POST",
        json!({"schema_version":"gazflow-export/v2","kind":"steady"}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(wrong["field"], "network_id");
}

#[tokio::test]
async fn gaslib_service_reports_survive_the_http_contract() {
    let docs = gazflow_io::workspace::docs_dir();
    let data = gazflow_io::workspace::data_dir();
    let app = app(data.clone(), &["GasLib-11", "GasLib-24"]);
    for size in [11, 24] {
        let path = docs.join(format!(
            "science/validation/stations/gaslib{size}-service.json"
        ));
        let study: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for (name, expected) in study["source_sha256"].as_object().unwrap() {
            assert_eq!(
                &json!(Fingerprint::from_bytes(&fs::read(data.join(name)).unwrap())),
                expected,
                "{name}"
            );
        }
        let network_id = format!("GasLib-{size}");
        let path = format!("/networks/{network_id}");
        let document = json_request(&app, &path, "GET", Value::Null, StatusCode::OK).await;
        let mut network = document["network"].clone();
        for element in network["edges"].as_array_mut().unwrap() {
            if let Some(reference) = study["gaslib_losses"].get(element["id"].as_str().unwrap()) {
                element["open_loss"]["inlet_reference"] = reference.clone();
                element["open_loss"]["outlet_reference"] = reference.clone();
            }
        }
        let revised = json_request(
            &app,
            &path,
            "PUT",
            json!({
                "base_sha256": document["network_sha256"], "network": network,
            }),
            StatusCode::OK,
        )
        .await;
        let gas = &study["gas"];
        let r = 101325.0 / (273.15 * gas["normal_density_kg_m3"].as_f64().unwrap());
        let gamma = gas["cp_over_cv"].as_f64().unwrap();
        let request = json!({
            "network_id": network_id,
            "conditions": study["conditions"],
            "model_options": gazflow_core::options::ModelOptions {
                eos: gazflow_core::options::EosModel::IdealGas,
                friction: gazflow_core::options::FrictionLaw::Nikuradse,
                ..Default::default()
            },
            "solver_options": gazflow_core::options::SolverOptions::default(),
            "closure": {
                "temperature_k": gas["temperature_k"],
                "mole_fractions": {"CH4":1.0},
                "eos": {"model":"ideal_gas", "cp_j_kg_k":gamma*r/(gamma-1.0), "specific_gas_constant_j_kg_k":r}
            }
        });
        let result = json_request(&app, "/simulate/steady", "POST", request, StatusCode::OK).await;
        assert_eq!(result["status"], "converged", "{network_id}: {result}");
        assert_eq!(
            result["model_stamp"]["network_sha256"],
            revised["network_sha256"]
        );
        let stations = result["values"]["compressor_stations"].as_object().unwrap();
        assert_eq!(json!(stations.len()), study["required_station_count"]);
        for (id, expected) in study["expected_station_equations"].as_object().unwrap() {
            assert_eq!(&stations[id]["active_equation"], expected, "{id}");
            assert!(stations[id]["margins"].is_array());
        }
    }
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn catalogue_pins_the_scn_consumed_and_marks_durable_network_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let data = gazflow_io::workspace::data_dir();
    for file in ["GasLib-11.net", "GasLib-11.cs"] {
        fs::copy(data.join(file), dir.path().join(file)).unwrap();
    }
    let scn = dir.path().join("GasLib-11.scn");
    let day = include_str!("../../../../front/src/fixtures/gaslib11/nomination-jour.scn");
    let named = day.replace("nomination_jour", "GasLib_11_scenario");
    fs::write(&scn, &named).unwrap();
    let app = app(dir.path().into(), &["GasLib-11"]);
    let catalog = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    let hashes = &catalog["networks"][0]["local_nomination_sha256"];
    assert_eq!(catalog["networks"][0]["local_catalog"], true);
    assert!(hashes["GasLib_11_scenario"].is_string());
    let profile = &catalog["networks"][0]["demo_profile"];
    assert_eq!(profile["version"], "gaslib11/v1");
    assert_eq!(
        profile["nomination_ids"],
        json!(["nomination_jour", "nomination_pointe"])
    );
    let payload = json!({
        "network_id": "GasLib-11",
        "preset": "gaz_h",
        "nomination": {"nomination_id": "GasLib_11_scenario"},
        "nomination_sha256": hashes["GasLib_11_scenario"],
        "search": {"seed":421, "max_starts":1, "max_configurations":1, "mass_tolerance_kg_s":1e-6},
    });
    let missing = json_request(
        &app,
        "/nova/validate",
        "POST",
        payload.clone(),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(
        missing["field"],
        "nomination.verification_initial_pressure_pa_abs"
    );
    fs::write(&scn, named.replace("160.00", "159.00")).unwrap();
    let rejected = json_request(
        &app, "/nova/validate", "POST", payload, StatusCode::BAD_REQUEST,
    ).await;
    assert_eq!(rejected["field"], "nomination_sha256");
    let changed = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    assert_ne!(
        changed["networks"][0]["local_nomination_sha256"]["GasLib_11_scenario"],
        hashes["GasLib_11_scenario"]
    );
    // An on-disk ID collision must not shadow the embedded demo.
    fs::write(&scn, day.replace("160.00", "159.00")).unwrap();
    let collision = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(
        collision["networks"][0]["local_nomination_sha256"]["nomination_jour"],
        hashes["nomination_jour"]
    );

    let path = "/networks/GasLib-11";
    let document = json_request(&app, path, "GET", Value::Null, StatusCode::OK).await;
    let mut network = document["network"].clone();
    network["nodes"][0]["elevation_m"] = json!(17.5);
    json_request(
        &app, path, "PUT",
        json!({"base_sha256":document["network_sha256"], "network":network}),
        StatusCode::OK,
    ).await;
    let edited = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(edited["networks"][0]["local_catalog"], false);
    assert_eq!(edited["networks"][0]["local_nomination_sha256"], json!({}));
    assert!(edited["networks"][0].get("demo_profile").is_none());
    assert_eq!(edited["networks"][0]["recommended_demo"], false);
    assert_eq!(
        edited["networks"][0]["nomination_ids"],
        json!(["nomination_jour"])
    );
    let missing = json_request(
        &app, "/nova/validate", "POST", json!({
            "network_id":"GasLib-11", "preset":"gaz_h",
            "nomination":{"nomination_id":"nomination_jour"},
            "search":{"seed":421, "max_starts":1, "max_configurations":1, "mass_tolerance_kg_s":1e-6},
        }), StatusCode::BAD_REQUEST,
    ).await;
    assert_eq!(
        missing["field"],
        "nomination.verification_initial_pressure_pa_abs"
    );
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn v2_catalogue_resolves_the_internal_gaslib_nomination_id() {
    let dir = gazflow_io::workspace::data_dir();
    let app = app(dir, &["GasLib-11"]);
    let catalog = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    assert!(catalog.get("active").is_none());
    assert_eq!(catalog["networks"][0]["id"], "GasLib-11");
    assert_eq!(catalog["networks"][0]["node_count"], 11);
    assert_eq!(
        catalog["networks"][0]["nomination_ids"],
        json!(["GasLib_11_scenario", "nomination_jour", "nomination_pointe"])
    );
    let payload = json!({
        "network_id": "GasLib-11",
        "preset": "gaz_h",
        "nomination": {"nomination_id": "GasLib_11_scenario", "outlet_flow_multiplier": 0.9},
        "nomination_sha256": catalog["networks"][0]["local_nomination_sha256"]["GasLib_11_scenario"],
        "search": {"seed": 421, "max_starts": 1, "max_configurations": 1, "mass_tolerance_kg_s": 1e-6},
    });
    let outcome = json_request(&app, "/nova/validate", "POST", payload, StatusCode::OK).await;
    assert_eq!(outcome["status"], "completed", "{outcome}");
    assert_eq!(
        outcome["reference_pressure"],
        json!({
            "node_id": "entry01",
            "initial_pressure_pa_abs": 6e6,
            "fixed_pressure_pa_abs": null,
            "source": "gaslib11_nomination_profile",
        })
    );
    assert_eq!(outcome["outlet_flow_multiplier"], 0.9);
    let path = format!("/runs/{}/export", outcome["run_id"].as_str().unwrap());
    assert_eq!(
        json_request(&app, &path, "GET", Value::Null, StatusCode::OK).await["result"],
        outcome
    );
    save_http_example("gaslib11-workproba", &outcome);
    assert_eq!(
        outcome["initial_controls_source"],
        "gaslib11_service_profile"
    );
    assert_eq!(
        outcome["initial_controls"]["stations"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
    for id in ["nomination_jour", "nomination_pointe"] {
        let demo = json_request(&app, "/nova/validate", "POST", json!({
            "network_id": "GasLib-11",
            "preset": "gaz_h",
            "nomination": {"nomination_id": id},
            "search": {"seed": 421, "max_starts": 1, "max_configurations": 1, "mass_tolerance_kg_s": 1e-6},
        }), StatusCode::OK).await;
        assert_eq!(demo["status"], "completed", "{demo}");
        let lower = demo["nomination"]["boundaries"]["exit01"]["pressure_pa_abs"]["min"]
            .as_f64()
            .unwrap();
        assert_eq!(
            lower,
            if id == "nomination_jour" {
                2_101_325.0
            } else {
                4_701_325.0
            }
        );
        save_http_example(id, &demo);
    }
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn nova_demos_are_verified_with_the_front_bypass_alternatives() {
    let app = app(gazflow_io::workspace::data_dir(), &["GasLib-11"]);
    let bypass = |station: &str| {
        json!([
            {"id": "default", "switches": {}},
            {"id": "forced_bypass", "switches": {station: {
                "equipment": "station", "settings": {"command": {"command": "forced_bypass"}}}}},
        ])
    };
    for (preset, nomination, choice) in [
        ("gaz_h", "nomination_jour", "forced_bypass"),
        ("g20_nominal", "nomination_jour", "forced_bypass"),
        ("g20_nominal", "nomination_pointe", "default"),
    ] {
        let demo = json_request(&app, "/nova/validate", "POST", json!({
            "network_id": "GasLib-11",
            "preset": preset,
            "nomination": {"nomination_id": nomination, "outlet_flow_multiplier": 1.0},
            "search": {
                "seed": 421, "max_starts": 2, "max_configurations": 4, "mass_tolerance_kg_s": 1e-6,
                "alternatives": {
                    "CS01_entry03_N01": bypass("CS01_entry03_N01"),
                    "CS02_N04_N05": bypass("CS02_N04_N05"),
                },
            },
        }), StatusCode::OK).await;
        assert_eq!(demo["outcome"]["verdict"], "feasible", "{preset} {nomination}: {demo}");
        assert_eq!(
            demo["search"]["verified_choices"],
            json!({"CS01_entry03_N01": choice, "CS02_N04_N05": choice})
        );
        assert_eq!(demo["search"]["attempts"].as_array().unwrap().last().unwrap()["verified"], true);
        let point = &demo["outcome"];
        assert_eq!(point["fuel"]["allowance"], "fixed");
        let margins = point["margins"].as_array().unwrap();
        assert!(!margins.is_empty());
        for margin in margins {
            let value = margin["margin"].as_f64().unwrap();
            let tolerance = margin["tolerance_si"].as_f64().unwrap();
            assert!(value >= -tolerance, "{margin}");
        }
        let replay_id = point["replay_run_id"].as_str().unwrap();
        let replay = json_request(
            &app, &format!("/runs/{replay_id}/export"), "GET", Value::Null, StatusCode::OK,
        ).await;
        let result = &replay["result"];
        assert_eq!(result["status"], "converged");
        assert_eq!(result["model_stamp"]["eos_evaluation"], "direct");
        assert_eq!(result["model_stamp"]["model_options"]["eos"], "gerg2008");
        let pressure = result["values"]["pressure_pa_abs"]["exit01"].as_f64().unwrap();
        assert_eq!(pressure, point["boundaries"]["exit01"]["pressure_pa_abs"].as_f64().unwrap());
        // The peak demo nominates 2,000 more normal m³/h at the inlets than at the outlets.
        let fuel = point["fuel"]["station_fuel_kg_s"].as_f64().unwrap();
        let expected = if nomination == "nomination_pointe" {
            2_000.0 * 0.785 / 3600.0
        } else {
            0.0
        };
        assert!((fuel - expected).abs() <= 1e-6, "{preset} {nomination}: {fuel} kg/s");
    }
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn nova_replays_an_eos_table_candidate_with_direct_gerg_and_scales_only_outlets() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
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
    let network_id = imported["document"]["network_id"].as_str().unwrap();
    let mut payload = json!({
        "network_id": network_id,
        "preset": "g20_nominal",
        "nomination": {
            "boundaries": {
                "source": {"min_mass_injection_kg_s": 1.0, "max_mass_injection_kg_s": 4.0},
                "sink": {"mass_injection_kg_s": -4.0, "pressure_min_pa_abs": 4e6}
            },
            "outlet_flow_multiplier": 0.5,
            "verification_pressure_node": "source",
            "verification_initial_pressure_pa_abs": 6e6,
            "verification_fixed_pressure_pa_abs": 5e6
        },
        "search": {
            "seed": 421, "max_starts": 1, "max_configurations": 1, "mass_tolerance_kg_s": 1e-6,
            "table_pressure_pa_abs": [1e6, 8e6]
        }
    });
    let study = json_request(
        &app,
        "/nova/validate",
        "POST",
        payload.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(study["outcome"]["verdict"], "feasible", "{study}");
    assert_eq!(study["outcome"]["fuel"]["allowance"], "fixed");
    assert_eq!(study["model_stamp"]["eos_evaluation"], "pressure_table");
    assert_eq!(
        study["nomination"]["boundaries"]["source"]["injection_kg_s"],
        json!({"min":1.0,"max":4.0})
    );
    assert_eq!(
        study["nomination"]["boundaries"]["sink"]["injection_kg_s"],
        json!({"min":-2.0,"max":-2.0})
    );
    let replay_id = study["outcome"]["replay_run_id"].as_str().unwrap();
    assert!(replay_id.starts_with("steady-"));
    assert_eq!(replay_id.len(), 39);
    let replay = json_request(
        &app,
        &format!("/runs/{replay_id}/export"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(replay["result"]["model_stamp"]["eos_evaluation"], "direct");
    assert!(
        (replay["result"]["values"]["pressure_pa_abs"]["source"]
            .as_f64()
            .unwrap()
            - 5e6)
            .abs()
            <= 1.0
    );
    save_http_example("nova-feasible", &study);
    save_http_example("nova-direct-replay", &replay);

    payload["search"]["fuel"] = json!("anchor_covers_fuel");
    let covers_fuel = json_request(
        &app,
        "/nova/validate",
        "POST",
        payload.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(covers_fuel["outcome"]["verdict"], "feasible", "{covers_fuel}");
    assert_eq!(covers_fuel["search"]["options"]["fuel"], "anchor_covers_fuel");
    assert_eq!(covers_fuel["outcome"]["fuel"]["allowance"], "anchor_covers_fuel");
    assert_eq!(covers_fuel["outcome"]["fuel"]["station_fuel_kg_s"], 0.0);
    payload["search"].as_object_mut().unwrap().remove("fuel");

    payload["nomination"]["outlet_flow_multiplier"] = json!(2.0);
    let rejected = json_request(
        &app,
        "/nova/validate",
        "POST",
        payload.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(rejected["outcome"]["verdict"], "infeasible");
    assert_eq!(rejected["outcome"]["proof_kind"], "mass_balance");
    assert!(rejected["outcome"].get("replay_run_id").is_none());
    save_http_example("nova-infeasible", &rejected);
    let mut first = payload["nomination"].clone();
    first["outlet_flow_multiplier"] = json!(0.5);
    let compared = json_request(
        &app,
        "/nova/compare",
        "POST",
        json!({
            "network_id": network_id, "preset": "g20_nominal", "search": payload["search"],
            "first": first, "second": payload["nomination"],
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(compared["first"]["outcome"]["verdict"], "feasible");
    assert_eq!(compared["second"]["outcome"]["verdict"], "infeasible");
    save_http_example("nova-comparison", &compared);

    let capacity = json_request(
        &app,
        "/nova/capacity",
        "POST",
        json!({
            "network_id": network_id, "preset": "g20_nominal", "search": payload["search"],
            "nomination": first, "exit_id": "sink", "maximum_fraction": 1.5, "evaluation_budget": 4,
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(capacity["verified_fraction"], 1.5, "{capacity}");
    assert_eq!(capacity["capacity_status"], "non_monotone");
    save_http_example("nova-capacity", &capacity);

    let mut outage = json!({
        "network_id": network_id,
        "preset": "g20_nominal",
        "nomination": first,
        "mode": "fixed_controls",
        "fixed_conditions": {"pressure_pa_abs":{"source":5000000}, "mass_injection_kg_s":{"sink":-2}},
        "outages": [{"kind":"pipe","id":"pipe"}]
    });
    let fixed = json_request(&app, "/studies/n-1", "POST", outage.clone(), StatusCode::OK).await;
    assert_eq!(fixed["cases"][0]["islands"], json!([["sink"], ["source"]]));
    assert_eq!(fixed["cases"][0]["fixed_result"]["status"], "ill_posed");
    assert!(fixed["cases"][0]["fixed_result"].get("values").is_none());
    save_http_example("contingency-fixed", &fixed);

    outage.as_object_mut().unwrap().remove("fixed_conditions");
    outage["mode"] = json!("adjustable_controls");
    outage["search"] = payload["search"].clone();
    let adjustable = json_request(&app, "/studies/n-1", "POST", outage, StatusCode::OK).await;
    assert_eq!(
        adjustable["cases"][0]["islands"],
        json!([["sink"], ["source"]])
    );
    assert_eq!(
        adjustable["cases"][0]["adjustable_result"]["verdict"],
        "infeasible"
    );
    assert_eq!(
        adjustable["cases"][0]["adjustable_result"]["proof_kind"],
        "disconnected_exit"
    );
    save_http_example("contingency-adjustable", &adjustable);
}

/// Both layers were written by GDAL in Lambert 93, with Latin-1 attributes.
#[tokio::test]
async fn zipped_shapefiles_are_reprojected_and_keep_their_identifiers() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let corpus = gazflow_io::workspace::docs_dir().join("testing/corpus/synthetic/shapefile");
    let file = |name: &str| std::fs::read(corpus.join(name)).unwrap();
    let imported = upload(
        &app,
        &[
            ("format", b"cartography"),
            ("mapping", &file("mapping.json")),
            ("nodes", &file("noeuds.zip")),
            ("edges", &file("conduites.zip")),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network = &imported["document"]["network"];
    assert_eq!(network["nodes"][0]["id"], "001");
    assert_eq!(network["nodes"][1]["id"], "Orée");
    let pipe = &network["edges"][0];
    assert_eq!((&pipe["id"], &pipe["to"]), (&json!("12"), &json!("Orée")));
    // Independent value: pyproj reprojection and geodesic of the three source points.
    assert!((pipe["length_m"].as_f64().unwrap() - 11_663.041910632714).abs() < 1e-5, "{pipe}");
}

#[cfg(feature = "nlp-ipopt")]
const NOMINATION_FOR_OUTAGES: fn() -> Value = || {
    json!({
        "boundaries": {
            "source": {"min_mass_injection_kg_s": 1.0, "max_mass_injection_kg_s": 4.0},
            "sink": {"mass_injection_kg_s": -2.0, "pressure_min_pa_abs": 4e6}
        },
        "verification_pressure_node": "source",
        "verification_initial_pressure_pa_abs": 6e6,
        "verification_fixed_pressure_pa_abs": 5e6
    })
};

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn fixed_controls_outage_reports_an_islanded_exit_like_adjustable_controls() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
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
    let network_id = imported["document"]["network_id"].as_str().unwrap();
    let fixed_conditions =
        json!({"pressure_pa_abs":{"source":5000000}, "mass_injection_kg_s":{"sink":-2}});
    let mut by_mode = Vec::new();
    for (mode, key) in [
        ("fixed_controls", "contract_check"),
        ("adjustable_controls", "adjustable_result"),
    ] {
        let mut request = json!({
            "network_id": network_id,
            "preset": "g20_nominal",
            "nomination": NOMINATION_FOR_OUTAGES(),
            "mode": mode,
            "outages": [{"kind":"pipe","id":"pipe"}, {"kind":"entry","id":"source"}]
        });
        if mode == "fixed_controls" {
            request["fixed_conditions"] = fixed_conditions.clone();
        } else {
            request["search"] = json!({
                "seed": 1, "max_starts": 1, "max_configurations": 1, "mass_tolerance_kg_s": 1e-6,
                "table_pressure_pa_abs": [1e6, 8e6]
            });
        }
        let response = json_request(&app, "/studies/n-1", "POST", request, StatusCode::OK).await;
        by_mode.push((response, key));
    }
    for index in 0..2 {
        let verdicts: Vec<_> = by_mode
            .iter()
            .map(|(response, key)| {
                let case = &response["cases"][index];
                (case["islands"].clone(), case[*key].clone())
            })
            .collect();
        assert_eq!(verdicts[0].0, verdicts[1].0, "islands, case {index}");
        assert_eq!(
            verdicts[0].1["verdict"], "infeasible",
            "fixed mode, case {index}: {}",
            verdicts[0].1
        );
        assert_eq!(
            verdicts[0].1["proof_kind"], verdicts[1].1["proof_kind"],
            "case {index}"
        );
    }
    assert_eq!(
        by_mode[0].0["cases"][0]["contract_check"]["proof_kind"],
        "disconnected_exit"
    );
    // The published steady result of the fixed mode is unchanged.
    assert_eq!(by_mode[0].0["cases"][0]["fixed_result"]["status"], "ill_posed");
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn adjustable_outage_ignores_alternatives_naming_the_failed_valve() {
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
            ("net", net.as_bytes()),
            ("atmosphere_pa_abs", b"101325"),
        ],
        StatusCode::CREATED,
    )
    .await;
    let network_id = imported["document"]["network_id"].as_str().unwrap();
    let valve = |open: bool| json!({"gate": {"equipment": "valve", "settings": {"open": open}}});
    let request = json!({
        "network_id": network_id,
        "preset": "g20_nominal",
        "nomination": NOMINATION_FOR_OUTAGES(),
        "mode": "adjustable_controls",
        "search": {
            "seed": 1, "max_starts": 1, "max_configurations": 4, "mass_tolerance_kg_s": 1e-6,
            "table_pressure_pa_abs": [1e6, 8e6],
            "alternatives": {"gate": [
                {"id": "open", "switches": valve(true)},
                {"id": "closed", "switches": valve(false)}
            ]}
        },
        "outages": [{"kind":"valve","id":"gate"}]
    });
    let response = json_request(&app, "/studies/n-1", "POST", request, StatusCode::OK).await;
    let result = &response["cases"][0]["adjustable_result"];
    assert_eq!(result["verdict"], "feasible", "{response}");
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn nova_fallback_stamp_declares_the_configured_eos_table() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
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
    let network_id = imported["document"]["network_id"].as_str().unwrap();
    // The source cannot supply the sink demand: the infeasibility is proved without any
    // optimization, so the response carries no optimization stamp.
    let payload = json!({
        "network_id": network_id,
        "preset": "g20_nominal",
        "nomination": {
            "boundaries": {
                "source": {"min_mass_injection_kg_s": 0.5, "max_mass_injection_kg_s": 1.0},
                "sink": {"mass_injection_kg_s": -4.0, "pressure_min_pa_abs": 4e6}
            },
            "verification_pressure_node": "source",
            "verification_initial_pressure_pa_abs": 6e6,
            "verification_fixed_pressure_pa_abs": 5e6
        },
        "search": {
            "seed": 421, "max_starts": 1, "max_configurations": 1, "mass_tolerance_kg_s": 1e-6,
            "table_pressure_pa_abs": [1e6, 8e6]
        }
    });
    let with_table =
        json_request(&app, "/nova/validate", "POST", payload, StatusCode::OK).await;
    assert_eq!(with_table["outcome"]["verdict"], "infeasible", "{with_table}");
    assert_eq!(with_table["model_stamp"]["eos_evaluation"], "pressure_table");
}

fn save_http_example(name: &str, value: &Value) {
    if let Some(directory) = std::env::var_os("GAZFLOW_V2_HTTP_EXAMPLES") {
        let directory = PathBuf::from(directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join(format!("{name}.json"));
        fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }
}

#[tokio::test]
async fn v2_archives_survive_reopening_the_sqlite_repository() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("scenarios.db");
    let open = || {
        api::create_v2_router(
            vec![],
            temp.path().into(),
            2,
            gazflow_server::store::ScenarioRepo::open(Some(&database)).unwrap(),
        )
    };
    let app = open();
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
    let request = json!({
        "network_id": imported["document"]["network_id"],
        "preset": "g20_nominal",
        "conditions": {"pressure_pa_abs":{"source":6000000}, "mass_injection_kg_s":{"sink":-2}}
    });
    let outcome = json_request(&app, "/simulate/steady", "POST", request, StatusCode::OK).await;
    assert_eq!(outcome["status"], "converged", "{outcome}");
    let path = format!("/runs/{}/export", outcome["run_id"].as_str().unwrap());
    let original = json_request(&app, &path, "GET", Value::Null, StatusCode::OK).await;
    drop(app);
    let reopened = open();
    let recovered = json_request(&reopened, &path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(original, recovered);
    assert_eq!(recovered["result"], outcome);
    let catalogue = json_request(&reopened, "/runs", "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(catalogue[0]["run_id"], outcome["run_id"]);
    assert_eq!(catalogue[0]["kind"], "steady");
    save_http_example("run-catalogue", &catalogue[0]);
    let (status, _, bundle) = send(
        &reopened,
        &path,
        "GET",
        "application/json",
        "application/zip",
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bundle)).unwrap();
    assert!(zip.by_name("result.csv").is_ok());
    let error = json_request(
        &reopened,
        "/runs/steady-unknown/export",
        "GET",
        Value::Null,
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_eq!(error["field"], "run_id");
}

#[path = "api_v2/characteristic_pipe.rs"]
mod characteristic_pipe;

#[path = "api_v2/tube.rs"]
mod tube;

#[path = "api_v2/vessel.rs"]
mod vessel;

#[path = "api_v2/extended.rs"]
mod extended;

#[path = "api_v2/tables.rs"]
mod tables;

#[tokio::test]
async fn reservoir_first_contact_and_unserved_mass_use_an_independent_balance() {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path().into(), &[]);
    let mut study: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/reservoir-r05.json"
    ))
    .unwrap();
    let path = "/studies/reservoir";
    let run = json_request(&router, path, "POST", study.clone(), StatusCode::OK).await;
    save_http_example("reservoir", &run);
    // Loss 3 kg/s, usable mass 10 800 kg. For the last 400 s only the 2 kg/s inlet is served.
    assert_eq!(run["first_constraint"]["time_s"], 3600.);
    assert_eq!(
        run["first_constraint"]["constraints"],
        json!(["minimum_inventory"])
    );
    assert_eq!(run["phases"][0]["unserved_withdrawal_kg"], 1200.);
    assert_eq!(run["phases"][0]["state"]["pressure_pa_abs"], 1_080_000.);
    study["phases"][0]["withdrawal_kg_s"] = json!(2.);
    let balanced = json_request(&router, path, "POST", study.clone(), StatusCode::OK).await;
    assert!(balanced["first_constraint"].is_null());
    assert_eq!(balanced["phases"][0]["state"]["inventory_kg"], 18_000.);
    study["initial_inventory_kg"] = json!(7100.);
    let rejected = json_request(&router, path, "POST", study, StatusCode::BAD_REQUEST).await;
    assert_eq!(rejected["field"], "initial_inventory_kg");
}

#[tokio::test]
async fn network_revision_history_survives_restart_and_rejects_stale_updates() {
    const SCN: &[u8] = br#"<boundaryValue><scenario id="morning">
      <node id="source" type="entry">
        <pressure bound="lower" value="50" unit="bar"/>
      </node>
      <node id="sink" type="exit">
        <flow bound="lower" value="2" unit="m_cube_per_s"/>
        <flow bound="upper" value="2" unit="m_cube_per_s"/>
      </node>
    </scenario></boundaryValue>"#;
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("scenarios.db");
    let open = || {
        api::create_v2_router(
            vec![],
            temp.path().into(),
            2,
            gazflow_server::store::ScenarioRepo::open(Some(&database)).unwrap(),
        )
    };
    let app = open();
    let parts: &[(&str, &[u8])] = &[
        ("format", b"gaslib"),
        ("net", NETWORK.as_bytes()),
        ("scn", SCN),
        ("atmosphere_pa_abs", b"101325"),
        ("flow_densities", br#"{"by_id_kg_m3":{"pipe":1.0}}"#),
    ];
    let import = upload(&app, parts, StatusCode::CREATED).await;
    let original = &import["document"];
    let path = format!("/networks/{}", original["network_id"].as_str().unwrap());
    let history_path = format!("{path}/revisions");
    let initial = json_request(&app, &history_path, "GET", Value::Null, StatusCode::OK).await;
    let initial_id = initial["current_revision_id"].as_i64().unwrap();
    assert_eq!(initial["revisions"].as_array().unwrap().len(), 1);
    let initial_path = format!("{history_path}/{initial_id}");
    let baseline = json_request(&app, &initial_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(&baseline["document"], original);
    assert_eq!(baseline["revision"]["source"], "import");
    assert_eq!(baseline["import_metadata"]["format"], "gaslib");
    assert_eq!(
        baseline["import_metadata"]["nomination_ids"],
        json!(["morning"])
    );
    assert_eq!(
        baseline["import_metadata"]["nomination"]["nomination"]["id"],
        "morning"
    );
    assert_eq!(
        baseline["import_metadata"]["nomination"]["densities"]["by_id_kg_m3"]["pipe"],
        1.0
    );

    let concurrent = open();
    let mut edited = original["network"].clone();
    edited["nodes"][1]["elevation_m"] = json!(2.5);
    let edit = json!({"base_sha256": original["network_sha256"], "network": edited});
    let next = json_request(&concurrent, &path, "PUT", edit.clone(), StatusCode::OK).await;
    assert_eq!(
        json_request(&app, &path, "GET", Value::Null, StatusCode::OK).await,
        next
    );
    let stale = json_request(&app, &path, "PUT", edit, StatusCode::CONFLICT).await;
    assert_eq!(stale["field"], "base_sha256");
    let mut invalid = next["network"].clone();
    invalid["edges"][0]["to"] = json!("missing-node");
    json_request(
        &app,
        &path,
        "PUT",
        json!({"base_sha256": next["network_sha256"], "network": invalid}),
        StatusCode::BAD_REQUEST,
    )
    .await;

    drop(app);
    drop(concurrent);
    let reopened = open();
    let catalogue = json_request(&reopened, "/networks", "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(catalogue["networks"][0]["id"], original["network_id"]);
    assert_eq!(catalogue["networks"][0]["local_catalog"], false);
    assert_eq!(catalogue["networks"][0]["local_nomination_sha256"], json!({}));
    assert_eq!(
        catalogue["networks"][0]["nomination_ids"],
        json!(["morning"])
    );
    assert_eq!(
        json_request(&reopened, &path, "GET", Value::Null, StatusCode::OK).await,
        next
    );
    assert_eq!(
        json_request(&reopened, &initial_path, "GET", Value::Null, StatusCode::OK).await,
        baseline
    );
    let history = json_request(&reopened, &history_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(history["revisions"].as_array().unwrap().len(), 2);
    assert_eq!(history["revisions"][0]["source"], "edit");
    assert_eq!(history["revisions"][0]["parent_revision_id"], initial_id);
    let latest_id = history["current_revision_id"].as_i64().unwrap();
    let older = json_request(
        &reopened,
        &format!("{history_path}?before_revision_id={latest_id}"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(older["current_revision_id"], latest_id);
    assert_eq!(older["revisions"], initial["revisions"]);

    let reimport = upload(&reopened, parts, StatusCode::CREATED).await;
    let reimport_id = format!("{}-1", original["network_id"].as_str().unwrap());
    assert_eq!(reimport["document"]["network_id"], reimport_id);
    assert_eq!(reimport["document"]["network"], original["network"]);
    assert_eq!(
        json_request(&reopened, &path, "GET", Value::Null, StatusCode::OK).await,
        next
    );
    let reimport = upload(&reopened, parts, StatusCode::CREATED).await;
    assert_eq!(reimport["document"]["network_id"], reimport_id);
    let unrelated = format!("/networks/{reimport_id}/revisions/{initial_id}");
    json_request(
        &reopened,
        &unrelated,
        "GET",
        Value::Null,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test]
async fn first_edit_preserves_the_installed_network_even_without_its_files() {
    let temp = tempfile::tempdir().unwrap();
    let path_to_net = temp.path().join("synthetic.net");
    fs::write(&path_to_net, NETWORK).unwrap();
    let database = temp.path().join("scenarios.db");
    let open = |datasets: Vec<String>| {
        api::create_v2_router(
            datasets,
            temp.path().into(),
            2,
            gazflow_server::store::ScenarioRepo::open(Some(&database)).unwrap(),
        )
    };
    let app = open(vec!["synthetic".into()]);
    let path = "/networks/synthetic";
    let history_path = "/networks/synthetic/revisions";
    let original = json_request(&app, path, "GET", Value::Null, StatusCode::OK).await;
    let initial = json_request(&app, history_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(initial["current_revision_id"], Value::Null);
    assert_eq!(initial["revisions"], json!([]));
    let mut edited = original["network"].clone();
    edited["nodes"][1]["elevation_m"] = json!(5.0);
    let next = json_request(
        &app,
        path,
        "PUT",
        json!({"base_sha256": original["network_sha256"], "network": edited}),
        StatusCode::OK,
    )
    .await;
    assert_eq!(fs::read_to_string(&path_to_net).unwrap(), NETWORK);
    fs::remove_file(path_to_net).unwrap();
    drop(app);

    let app = open(vec![]);
    assert_eq!(
        json_request(&app, path, "GET", Value::Null, StatusCode::OK).await,
        next
    );
    let history = json_request(&app, history_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(history["revisions"].as_array().unwrap().len(), 2);
    assert_eq!(history["revisions"][1]["source"], "baseline");
    let initial_id = history["revisions"][1]["revision_id"].as_i64().unwrap();
    let detail = json_request(
        &app,
        &format!("{history_path}/{initial_id}"),
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(detail["document"], original);
    assert!(detail.get("import_metadata").is_none());
}

#[path = "api_v2/delivery.rs"]
mod delivery;
#[path = "api_v2/pressure_review.rs"]
mod pressure_review;
#[path = "api_v2/service11.rs"]
mod service11;

#[tokio::test]
async fn catalogue_rejects_demo_defaults_for_a_different_installed_topology() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("GasLib-11.net"), NETWORK).unwrap();
    let app = app(dir.path().into(), &["GasLib-11"]);
    let catalog = json_request(&app, "/networks", "GET", Value::Null, StatusCode::OK).await;
    let info = &catalog["networks"][0];
    assert_eq!(info["local_catalog"], true);
    assert_eq!(info["recommended_demo"], false);
    assert_eq!(info["nomination_ids"], json!([]));
    assert!(info.get("demo_profile").is_none());
}
