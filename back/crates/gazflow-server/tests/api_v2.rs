use std::{collections::HashMap, fs, io::Cursor, path::PathBuf};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{Request, StatusCode, header},
};
use gazflow_core::{
    network::{Network, SimulationConditions},
    result::Fingerprint,
};
use gazflow_server::{api, graph::GasNetwork};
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
    api::create_router_with_limits_and_datasets(
        GasNetwork::new(),
        HashMap::new(),
        "custom".into(),
        datasets.iter().map(|id| (*id).into()).collect(),
        data_dir,
        2,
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
    assert_eq!(
        solved["model_stamp"]["boundaries_sha256"],
        hash(&boundaries)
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
        && row.get(12) == Some("2")));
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
