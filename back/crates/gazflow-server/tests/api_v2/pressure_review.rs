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
