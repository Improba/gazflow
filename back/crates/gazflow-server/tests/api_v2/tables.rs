use super::*;
use std::io::Read;

fn example() -> Vec<(String, Vec<u8>)> {
    let dir = gazflow_io::workspace::docs_dir().join("testing/corpus/synthetic/tables-gaslib-11");
    let mut parts = vec![("format".into(), b"tables".to_vec())];
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "csv") {
            parts.push((
                path.file_name().unwrap().to_str().unwrap().into(),
                fs::read(path).unwrap(),
            ));
        }
    }
    parts.push(("compressor_points.csv".into(), b"station,compressor,curve,speed[1/min],inlet_flow[m3/h],adiabatic_head[kJ/kg],efficiency[1]\nCS01_entry03_N01,T_CS2_M4,characteristic,4200,7200,8,0.82\nCS01_entry03_N01,T_CS2_M4,surge_line,-60,-3600,-1,\n".to_vec()));
    parts.push(("drive_power.csv".into(), b"station,drive,speed[1/s],ambient_temperature[C],max_power[MW]\nCS01_entry03_N01,P_CS2_M4,70,25,2\n".to_vec()));
    parts.push((
        "drive_consumption.csv".into(),
        b"station,drive,compressor_power[kW],fuel_consumption[kW]\nCS01_entry03_N01,P_CS2_M4,0,0\n"
            .to_vec(),
    ));
    parts
}

async fn import(router: &Router, parts: &[(String, Vec<u8>)], expected: StatusCode) -> Value {
    let fields = parts
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_slice()))
        .collect::<Vec<_>>();
    upload(router, &fields, expected).await
}

#[tokio::test]
async fn measured_tables_roundtrip_through_http_with_units_and_case() {
    let tmp = tempfile::tempdir().unwrap();
    let router = app(tmp.path().into(), &[]);
    let receipt = import(&router, &example(), StatusCode::CREATED).await;
    save_http_example("tables-import", &receipt);
    assert_eq!(receipt["table_report"]["format"], "gazflow-tables/1");
    assert!(receipt["conditions"].is_object());
    let document = &receipt["document"];
    let equipment = &document["network"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["id"] == "CS01_entry03_N01")
        .unwrap()["equipment"];
    let point = &equipment["compressors"][0]["characteristic"][0];
    assert_eq!(point["inlet_flow_m3_s"], 2.);
    assert_eq!(point["speed_per_s"], 70.);
    assert_eq!(point["adiabatic_head_j_kg"], 8000.);
    let signed = &equipment["compressors"][0]["surge_line"][0];
    assert_eq!(signed["speed_per_s"], -1.);
    assert_eq!(signed["inlet_flow_m3_s"], -1.);
    assert_eq!(signed["adiabatic_head_j_kg"], -1000.);
    let power = &equipment["drives"][0]["max_power_measurements"][0];
    assert_eq!(power["ambient_temperature_k"], 298.15);
    assert_eq!(power["max_power_w"], 2e6);
    let consumption = &equipment["drives"][0]["energy_consumption_measurements"][0];
    assert_eq!(consumption["compressor_power_w"], 0.);
    assert_eq!(consumption["fuel_consumption_w"], 0.);
    let path = format!(
        "/networks/{}/tables",
        document["network_id"].as_str().unwrap()
    );
    let body = json!({"base_sha256":document["network_sha256"],"conditions":receipt["conditions"]});
    let (status, mime, contents) = send(
        &router,
        &path,
        "POST",
        "application/json",
        "application/zip",
        body.to_string(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&contents)
    );
    assert_eq!(mime, "application/zip");
    let mut archive = zip::ZipArchive::new(Cursor::new(contents)).unwrap();
    let mut parts = vec![("format".into(), b"tables".to_vec())];
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        parts.push((file.name().to_owned(), data));
    }
    let exported = import(&router, &parts, StatusCode::CREATED).await;
    assert_eq!(exported["document"], receipt["document"]);
    assert_eq!(exported["conditions"], receipt["conditions"]);
    let mut stale = body;
    stale["base_sha256"] = json!("0".repeat(64));
    let (status, _, _) = send(
        &router,
        &path,
        "POST",
        "application/json",
        "application/zip",
        stale.to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn reject_negative_drive_power_magnitudes_in_csv() {
    let tmp = tempfile::tempdir().unwrap();
    let router = app(tmp.path().into(), &[]);
    let cases = [
        (
            "drive_power.csv",
            "station,drive,speed[1/s],max_power[MW]",
            "70,-1",
            "max_power",
        ),
        (
            "drive_consumption.csv",
            "station,drive,compressor_power[kW],fuel_consumption[kW]",
            "-1,2",
            "compressor_power",
        ),
        (
            "drive_consumption.csv",
            "station,drive,compressor_power[kW],fuel_consumption[kW]",
            "1,-2",
            "fuel_consumption",
        ),
    ];
    for (name, header, fields, column) in cases {
        let mut parts = example();
        let (_, bytes) = parts.iter_mut().find(|(key, _)| key == name).unwrap();
        *bytes = format!("{header}\nCS01_entry03_N01,P_CS2_M4,{fields}\n").into_bytes();
        let error = import(&router, &parts, StatusCode::BAD_REQUEST).await;
        assert_eq!(error["field"], format!("{name}:2"));
        assert!(
            error["reason"]
                .as_str()
                .unwrap()
                .contains(&format!("colonne {column}:")),
            "{error}"
        );
    }
}

#[tokio::test]
async fn reject_table_export_when_native_catalogue_contains_invalid_power() {
    let tmp = tempfile::tempdir().unwrap();
    let router = app(tmp.path().into(), &[]);
    let receipt = import(&router, &example(), StatusCode::CREATED).await;
    let document = &receipt["document"];
    let path = format!("/networks/{}", document["network_id"].as_str().unwrap());
    let mut network = document["network"].clone();
    let station = network["edges"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|edge| edge["id"] == "CS01_entry03_N01")
        .unwrap();
    station["equipment"]["drives"][0]["max_power_measurements"][0]["max_power_w"] = json!(-1);
    let revised = json_request(
        &router,
        &path,
        "PUT",
        json!({"base_sha256": document["network_sha256"], "network": network}),
        StatusCode::OK,
    )
    .await;
    let error = json_request(
        &router,
        &format!("{path}/tables"),
        "POST",
        json!({"base_sha256": revised["network_sha256"]}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(error["field"], "tables");
    assert!(error["reason"].as_str().unwrap().contains("max_power"));
}

#[tokio::test]
async fn refuse_ambiguous_units_and_unknown_file_names() {
    let tmp = tempfile::tempdir().unwrap();
    let router = app(tmp.path().into(), &[]);
    let mut parts = example();
    let (_, bytes) = parts
        .iter_mut()
        .find(|(k, _)| k == "compressor_points.csv")
        .unwrap();
    *bytes = String::from_utf8(bytes.clone())
        .unwrap()
        .replace("m3/h", "Nm3/h")
        .into_bytes();
    let error = import(&router, &parts, StatusCode::BAD_REQUEST).await;
    assert!(
        error["reason"].as_str().unwrap().contains("Nm3/h"),
        "{error}"
    );
    parts.push(("../unknown.csv".into(), vec![]));
    let error = import(&router, &parts, StatusCode::BAD_REQUEST).await;
    assert_eq!(error["field"], "../unknown.csv");
}
