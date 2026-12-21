use super::*;
use gazflow_core::result::Fingerprint;

const NET: &str = r#"<network>
  <nodes>
    <innode id="a"><height value="0"/></innode>
    <innode id="b"><height value="0"/></innode>
  </nodes>
  <connections><controlValve id="regulator" from="a" to="b">
    <pressureInMin value="0.0" unit="bar"/>
    <pressureOutMax value="50" unit="bar"/>
  </controlValve></connections>
</network>"#;

#[tokio::test]
async fn inlet_pressure_review_keeps_the_bound_and_import_revision_provenance() {
    let temp = tempfile::tempdir().unwrap();
    let app = app(temp.path().into(), &[]);
    let parts: &[(&str, &[u8])] = &[
        ("format", b"gaslib"),
        ("net", NET.as_bytes()),
        ("atmosphere_pa_abs", b"101325"),
    ];
    let strict = upload(&app, parts, StatusCode::BAD_REQUEST).await;
    assert_eq!(strict["field"], "pressureInMin");
    let mut review = json!({
        "schema_version": "gazflow-gaslib-inlet-pressure-review/v1",
        "net_sha256": Fingerprint::from_bytes(NET.as_bytes()),
        "atmosphere_pa_abs": 101325.0,
        "decisions": [{
            "object": "regulator", "source": "Hypothèse explicite de recette selon Gas.xsd",
            "interpretation": {"kind":"zero_gauge"}
        }]
    });
    let mut reviewed = parts.to_vec();
    let review_bytes = review.to_string();
    reviewed.push(("inlet_pressure_review", review_bytes.as_bytes()));
    let receipt = upload(&app, &reviewed, StatusCode::CREATED).await;
    let network = &receipt["document"];
    assert_eq!(
        network["network"]["edges"][0]["limits"]["inlet_min_pressure_pa_abs"],
        101325.0
    );
    assert_eq!(
        network["network"]["edges"][0]["limits"]["outlet_max_pressure_pa_abs"],
        5e6
    );
    assert_eq!(receipt["applied"][1]["value"], review);
    assert_eq!(receipt["applied"][2]["value"]["original_value"], "0.0");
    assert_eq!(receipt["applied"][2]["value"]["original_unit"], "bar");
    let history_path = format!(
        "/networks/{}/revisions",
        network["network_id"].as_str().unwrap()
    );
    let history = json_request(&app, &history_path, "GET", Value::Null, StatusCode::OK).await;
    let revision_path = format!(
        "{history_path}/{}",
        history["current_revision_id"].as_i64().unwrap()
    );
    let revision = json_request(&app, &revision_path, "GET", Value::Null, StatusCode::OK).await;
    assert_eq!(revision["import_metadata"]["applied"], receipt["applied"]);
    assert_eq!(upload(&app, &reviewed, StatusCode::CREATED).await, receipt);
    review["net_sha256"] = json!("f".repeat(64));
    let bad_bytes = review.to_string();
    *reviewed.last_mut().unwrap() = ("inlet_pressure_review", bad_bytes.as_bytes());
    let bad = upload(&app, &reviewed, StatusCode::BAD_REQUEST).await;
    assert_eq!(bad["field"], "inlet_pressure_review");
}

const ANNEX: &str = "inlet_pressure_review.json";
type Tables = std::collections::BTreeMap<String, Vec<u8>>;

async fn reviewed(router: &Router, interpretation: Value) -> Value {
    let review = json!({
        "schema_version": "gazflow-gaslib-inlet-pressure-review/v1",
        "net_sha256": Fingerprint::from_bytes(NET.as_bytes()),
        "atmosphere_pa_abs": 101325.0,
        "decisions": [{
            "object": "regulator", "source": "Justification confidentielle",
            "interpretation": interpretation
        }]
    });
    let bytes = serde_json::to_vec(&review).unwrap();
    let receipt = upload(
        router,
        &[
            ("format", b"gaslib"),
            ("net", NET.as_bytes()),
            ("atmosphere_pa_abs", b"101325"),
            ("inlet_pressure_review", &bytes),
        ],
        StatusCode::CREATED,
    )
    .await;
    receipt["document"].clone()
}

async fn export(router: &Router, document: &Value) -> Tables {
    use std::io::Read;
    let (status, _, contents) = send(
        router,
        &format!(
            "/networks/{}/tables",
            document["network_id"].as_str().unwrap()
        ),
        "POST",
        "application/json",
        "application/zip",
        json!({"base_sha256":document["network_sha256"]}).to_string(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&contents)
    );
    let mut archive = zip::ZipArchive::new(Cursor::new(contents)).unwrap();
    let mut files = Tables::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        assert!(files.insert(file.name().to_owned(), data).is_none());
    }
    files
}

async fn import(router: &Router, files: &Tables, status: StatusCode) -> Value {
    let mut fields = vec![("format", &b"tables"[..])];
    fields.extend(
        files
            .iter()
            .map(|(name, data)| (name.as_str(), data.as_slice())),
    );
    upload(router, &fields, status).await
}

#[tokio::test]
async fn pressure_review_tables_preserve_external_declaration_without_free_text_or_replay() {
    let temp = tempfile::tempdir().unwrap();
    let original = app(temp.path().into(), &[]);
    let document = reviewed(&original, json!({"kind":"zero_gauge"})).await;
    let files = export(&original, &document).await;
    let annex: Value = serde_json::from_slice(&files[ANNEX]).unwrap();
    assert_eq!(
        annex["review"],
        json!({
            "net_sha256": Fingerprint::from_bytes(NET.as_bytes()),
            "atmosphere_pa_abs": 101325.0,
            "decisions": [{
                "object":"regulator", "original_value":"0.0", "original_unit":"bar",
                "interpretation":"zero_gauge", "minimum_pa_abs":101325.0
            }]
        })
    );
    for (name, data) in &files {
        assert!(!String::from_utf8_lossy(data).contains("confidentielle"));
        fs::write(temp.path().join(name), data).unwrap();
    }
    // Same directory reader as the historical tables-import CLI.
    let native = gazflow_io::v2::tables::import_dir(temp.path()).unwrap();
    assert_eq!(json!(native.network), document["network"]);
    let expected = json!([{
        "object":"network", "field":"inlet_pressure_review",
        "source":"external_declaration", "value":annex
    }]);
    let mut next = files.clone();
    for _ in 0..2 {
        let cold = app(temp.path().into(), &[]);
        let receipt = import(&cold, &next, StatusCode::CREATED).await;
        assert_eq!(receipt["document"], document);
        assert_eq!(receipt["applied"], expected);
        let path = format!(
            "/networks/{}/revisions",
            document["network_id"].as_str().unwrap()
        );
        let history = json_request(&cold, &path, "GET", Value::Null, StatusCode::OK).await;
        let revision = json_request(
            &cold,
            &format!("{path}/{}", history["current_revision_id"]),
            "GET",
            Value::Null,
            StatusCode::OK,
        )
        .await;
        assert_eq!(revision["import_metadata"]["applied"], expected);
        next = export(&cold, &receipt["document"]).await;
        assert_eq!(next, files);
    }
}

#[tokio::test]
async fn pressure_review_tables_match_only_the_current_import_even_when_hash_is_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let router = app(temp.path().into(), &[]);
    let document = reviewed(&router, json!({"kind":"zero_gauge"})).await;
    let mut files = export(&router, &document).await;
    assert!(files.remove(ANNEX).is_some());
    let receipt = import(&router, &files, StatusCode::CREATED).await;
    assert_eq!(receipt["applied"], json!([]));
    assert_eq!(receipt["document"], document);
    assert_eq!(export(&router, &document).await, files);
    let same = reviewed(
        &router,
        json!({"kind":"corrected_absolute", "minimum_pa_abs":101325.0}),
    )
    .await;
    assert_eq!(same, document);
    let corrected = export(&router, &same).await;
    let annex: Value = serde_json::from_slice(&corrected[ANNEX]).unwrap();
    assert_eq!(
        annex["review"]["decisions"][0]["interpretation"],
        "corrected_absolute"
    );
    let mut edited = document["network"].clone();
    edited["nodes"][0]["elevation_m"] = json!(1.0);
    let next = json_request(
        &router,
        &format!("/networks/{}", document["network_id"].as_str().unwrap()),
        "PUT",
        json!({"base_sha256":document["network_sha256"],"network":edited}),
        StatusCode::OK,
    )
    .await;
    assert!(!export(&router, &next).await.contains_key(ANNEX));
}

#[tokio::test]
async fn pressure_review_tables_reject_modified_files_and_inconsistent_declarations() {
    let temp = tempfile::tempdir().unwrap();
    let router = app(temp.path().into(), &[]);
    let document = reviewed(
        &router,
        json!({"kind":"corrected_absolute","minimum_pa_abs":150000.0}),
    )
    .await;
    let files = export(&router, &document).await;
    let receipt = import(&router, &files, StatusCode::CREATED).await;
    assert_eq!(receipt["document"], document);
    let mut changed = files.clone();
    // Even a semantically equivalent CSV must not retain an old file checksum.
    changed.get_mut("nodes.csv").unwrap().push(b'\n');
    assert_eq!(
        import(&router, &changed, StatusCode::BAD_REQUEST).await["field"],
        ANNEX
    );
    let mut annex: Value = serde_json::from_slice(&files[ANNEX]).unwrap();
    annex["review"]["net_sha256"] = json!("f".repeat(64));
    let mut changed = files.clone();
    changed.insert(ANNEX.into(), serde_json::to_vec(&annex).unwrap());
    assert_eq!(
        import(&router, &changed, StatusCode::BAD_REQUEST).await["field"],
        ANNEX
    );

    // Recomputing a public checksum must not bypass semantic validation.
    for (key, value) in [
        ("object", json!("absent")),
        ("original_unit", json!("barg")),
        ("original_value", json!("1.0")),
        ("minimum_pa_abs", json!(150001.0)),
        ("interpretation", json!("zero_gauge")),
        ("source", json!("non autorisé")),
        ("duplicate", Value::Null),
    ] {
        let mut invalid: Value = serde_json::from_slice(&files[ANNEX]).unwrap();
        let decisions = invalid["review"]["decisions"].as_array_mut().unwrap();
        if key == "duplicate" {
            decisions.push(decisions[0].clone());
        } else {
            decisions[0][key] = value;
        }
        invalid["declaration_sha256"] = hash(&json!([invalid["tables_sha256"], invalid["review"]]));
        changed.insert(ANNEX.into(), serde_json::to_vec(&invalid).unwrap());
        assert_eq!(
            import(&router, &changed, StatusCode::BAD_REQUEST).await["field"],
            ANNEX
        );
    }
    assert_eq!(export(&router, &document).await, files);
}
