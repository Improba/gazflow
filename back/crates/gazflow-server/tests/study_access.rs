use std::{fs, path::Path};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use gazflow_server::{api, store::ScenarioRepo};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const READER: &str = "fake-reader-credential-for-only-isolated-test";
const EDITOR: &str = "fake-editor-credential-for-only-isolated-test";
const VALIDATOR: &str = "fake-validator-token-for-only-isolated-test";
const ADMIN: &str = "fake-admin-credential-for-only-isolated-test";
const BAD: &str = "not-a-valid-registry-key-test-only-xxxxxxx";

const NET: &str = r#"<network xmlns="http://gaslib.zib.de/Gas">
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

fn configuration() -> Value {
    let identities = [
        ("reader", READER),
        ("editor", EDITOR),
        ("validator", VALIDATOR),
        ("admin", ADMIN),
    ];
    json!({"principals": identities.map(|(role, token)| json!({
        "id":format!("test-{role}"),
        "role":role,
        "token_sha256":format!("{:x}", Sha256::digest(token)),
    }))})
}

fn protected_app(directory: &Path) -> Router {
    let config_file = directory.join("access.json");
    fs::write(&config_file, configuration().to_string()).unwrap();
    api::create_service_router(
        vec![],
        directory.into(),
        1,
        ScenarioRepo::open(Some(&directory.join("test.db"))).unwrap(),
        Some(api::AccessConfig::from_file(&config_file).unwrap()),
    )
    .unwrap()
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    media: &str,
    body: String,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", media)
        .header("x-gazflow-role", "admin")
        .header("x-gazflow-user", "forged-admin");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        assert_eq!(response.headers()["www-authenticate"], "Bearer");
    }
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn json(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    value: Value,
    expect: StatusCode,
) -> Value {
    let (status, body) = send(
        app,
        method,
        path,
        token,
        "application/json",
        value.to_string(),
    )
    .await;
    assert_eq!(status, expect, "{method} {path}: {body}");
    body
}

async fn upload(app: &Router, token: Option<&str>, expect: StatusCode) -> Value {
    let mut payload = String::new();
    for (field, value) in [
        ("format", "gaslib"),
        ("net", NET),
        ("atmosphere_pa_abs", "101325"),
        ("flow_densities", r#"{"by_id_kg_m3":{"pipe":1.0}}"#),
    ] {
        payload.push_str(&format!(
            "--d06-boundary\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n",
        ));
    }
    payload.push_str("--d06-boundary--\r\n");
    let (status, body) = send(
        app,
        "POST",
        "/api/v2/networks/import",
        token,
        "multipart/form-data; boundary=d06-boundary",
        payload,
    )
    .await;
    assert_eq!(status, expect, "{body}");
    body
}

#[tokio::test]
async fn authenticated_routes_reject_before_mutation_and_keep_refusals() {
    let directory = tempfile::tempdir().unwrap();
    let app = protected_app(directory.path());
    json(
        &app,
        "GET",
        "/api/health",
        None,
        Value::Null,
        StatusCode::OK,
    )
    .await;
    json(
        &app,
        "GET",
        "/api/v2/networks",
        Some(BAD),
        Value::Null,
        StatusCode::UNAUTHORIZED,
    )
    .await;
    upload(&app, None, StatusCode::UNAUTHORIZED).await;
    upload(&app, Some(READER), StatusCode::FORBIDDEN).await;
    let before = json(
        &app,
        "GET",
        "/api/v2/networks",
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(before["networks"], json!([]));
    let imported = upload(&app, Some(EDITOR), StatusCode::CREATED).await;
    let document = &imported["document"];
    let path = format!(
        "/api/v2/networks/{}",
        document["network_id"].as_str().unwrap()
    );
    let mut network = document["network"].clone();
    network["nodes"][1]["elevation_m"] = json!(2.0);
    let edit = json!({"base_sha256": document["network_sha256"], "network":network});
    let mut forged = edit.clone();
    forged["role"] = json!("admin");
    for token in [READER, VALIDATOR] {
        json(
            &app,
            "PUT",
            &path,
            Some(token),
            edit.clone(),
            StatusCode::FORBIDDEN,
        )
        .await;
        json(
            &app,
            "PUT",
            &path,
            Some(token),
            forged.clone(),
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    json(
        &app,
        "PUT",
        &path,
        Some(EDITOR),
        forged,
        StatusCode::BAD_REQUEST,
    )
    .await;
    let unchanged = json(
        &app,
        "GET",
        &path,
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(unchanged, *document);

    for path in [
        "/api/v2/simulate/steady",
        "/api/v2/simulate/transient",
        "/api/v2/jobs",
        "/api/v2/jobs/test-id/cancel",
        "/api/v2/calibrate",
        "/api/v2/nova/capacity",
        "/api/v2/nova/compare",
        "/api/v2/studies/reservoir",
        "/api/v2/studies/characteristic-pipe",
        "/api/v2/studies/tube",
        "/api/v2/studies/vessel",
        "/api/v2/studies/n-1",
        "/api/v2/studies/replay",
        "/api/v2/runs/nonexistent/study/match",
        "/api/v2/nova/validate",
    ] {
        json(
            &app,
            "POST",
            path,
            Some(READER),
            Value::Null,
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    json(
        &app,
        "POST",
        "/api/v2/nova/validate",
        Some(EDITOR),
        Value::Null,
        StatusCode::FORBIDDEN,
    )
    .await;
    for path in [
        "/api/networks/import",
        "/networks/import",
        "/api/v2/networks/import/",
        "/api/v2/networks//import",
        "/api/v2//networks/import",
    ] {
        json(
            &app,
            "POST",
            path,
            Some(READER),
            Value::Null,
            StatusCode::NOT_FOUND,
        )
        .await;
    }
    let changed = json(&app, "PUT", &path, Some(EDITOR), edit, StatusCode::OK).await;
    assert_ne!(changed["network_sha256"], document["network_sha256"]);

    drop(app);
    let app = protected_app(directory.path());
    json(
        &app,
        "GET",
        "/api/v2/admin/audit",
        Some(EDITOR),
        Value::Null,
        StatusCode::FORBIDDEN,
    )
    .await;
    let report = json(
        &app,
        "GET",
        "/api/v2/admin/audit",
        Some(ADMIN),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let entries = report["events"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry["http_status"] == 401 && entry["actor"].is_null())
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry["http_status"] == 403 && entry["actor"] == "test-reader")
    );
    assert!(entries.iter().any(|entry| entry["http_status"] == 200
        && entry["method"] == "PUT"
        && entry["route"] == "/api/v2/networks/{network_id}"
        && entry["actor"] == "test-editor"));
    for secret in [
        READER,
        EDITOR,
        VALIDATOR,
        ADMIN,
        BAD,
        "forged-admin",
        "test-id",
    ] {
        assert!(!report.to_string().contains(secret));
        assert!(
            !String::from_utf8_lossy(&fs::read(directory.path().join("test.db")).unwrap())
                .contains(secret)
        );
    }
}

#[tokio::test]
async fn study_match_requires_edition_and_checks_all_effective_settings_without_running() {
    let temp = tempfile::tempdir().unwrap();
    let app = protected_app(temp.path());
    let imported = upload(&app, Some(EDITOR), StatusCode::CREATED).await;
    let document = &imported["document"];
    let candidate = json!({
        "preset":"pure_ch4", "duration_s":0.001,
        "initial":{"method":"steady","conditions":{"pressure_pa_abs":{"source":6000000},"mass_injection_kg_s":{"sink":-2}}},
        "boundary_profiles":{}
    });
    let mut request = candidate.clone();
    request["network_id"] = document["network_id"].clone();
    request["delivery"] = json!("batch");
    let run = json(&app, "POST", "/api/v2/simulate/transient", Some(EDITOR), request, StatusCode::OK).await;
    assert_eq!(run["accepted_steps"], json!([]));
    assert!(matches!(run["status"].as_str(), Some("ill_posed" | "not_converged")));
    let path = format!("/api/v2/runs/{}/study/match", run["run_id"].as_str().unwrap());
    let mut changed = candidate.clone();
    changed["initial"]["conditions"]["mass_injection_kg_s"]["sink"] = json!(-2.01);
    let mut publication = candidate.clone();
    publication["output_mode"] = json!("requested");
    let body = json!({"expected_network_sha256":document["network_sha256"],
                      "candidates":[changed, candidate.clone(), publication]});
    for token in [READER, VALIDATOR] {
        let refusal = json(&app, "POST", &path, Some(token), body.clone(), StatusCode::FORBIDDEN).await;
        assert!(refusal.get("matches").is_none());
    }
    let matched = json(&app, "POST", &path, Some(EDITOR), body.clone(), StatusCode::OK).await;
    assert_eq!(matched, json!({"network_sha256":document["network_sha256"],"matches":[1]}));
    // calendar.json drops the optional initial instant in the HTTP request.
    let mut origin = body.clone();
    let mut zero = candidate.clone();
    zero["output_times_s"] = json!([-0.0]);
    let mut another = candidate.clone();
    another["output_times_s"] = json!([0, 0.0005]);
    origin["candidates"] = json!([zero, another, candidate.clone()]);
    let result = json(&app, "POST", &path, Some(EDITOR), origin, StatusCode::OK).await;
    assert_eq!(result["matches"], json!([0, 2]));
    let mut ambiguous = body.clone();
    ambiguous["candidates"] = json!([candidate.clone(), candidate.clone()]);
    let result = json(&app, "POST", &path, Some(EDITOR), ambiguous, StatusCode::OK).await;
    assert_eq!(result["matches"], json!([0, 1]));
    let mut stale = body.clone();
    stale["expected_network_sha256"] = json!("f".repeat(64));
    json(&app, "POST", &path, Some(EDITOR), stale, StatusCode::CONFLICT).await;

    // Exactly 289 distinct knots including the implicit origin. Overlapping
    // profile and output times must count once, not once per series.
    let mut bounded = candidate.clone();
    bounded["duration_s"] = json!(86400);
    bounded["output_times_s"] = json!((1..=288).map(|i| i * 300).collect::<Vec<_>>());
    bounded["boundary_profiles"] = json!({
        "pressure_pa_abs":{"source":{"interpolation":"linear","points":[
            {"time_s":0,"value":6000000},{"time_s":300,"value":6000000}]}},
        "mass_injection_kg_s":{"sink":{"interpolation":"step","points":[
            {"time_s":0,"value":-2},{"time_s":86400,"value":-2}]}}
    });
    let mut limits = body.clone();
    limits["candidates"] = json!([candidate.clone(), bounded]);
    let within = json(&app, "POST", &path, Some(EDITOR), limits.clone(), StatusCode::OK).await;
    assert_eq!(within["matches"], json!([0]));
    limits["candidates"][1]["boundary_profiles"]["pressure_pa_abs"]["source"]["points"][1]["time_s"] = json!(150);
    let excess = json(&app, "POST", &path, Some(EDITOR), limits, StatusCode::BAD_REQUEST).await;
    assert_eq!(excess["field"], "candidates");
    assert!(excess["reason"].as_str().unwrap().contains("289"));

    let mut oversized = body;
    oversized["candidates"] = json!([candidate.clone(), candidate.clone(), candidate.clone(), candidate]);
    json(&app, "POST", &path, Some(EDITOR), oversized, StatusCode::BAD_REQUEST).await;
    let archived = json(&app, "GET", "/api/v2/runs", Some(READER), Value::Null, StatusCode::OK).await;
    assert_eq!(archived.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn approval_requires_the_archived_revision_and_restores_with_the_audit() {
    let directory = tempfile::tempdir().unwrap();
    let db_path = directory.path().join("test.db");
    let source = rusqlite::Connection::open(&db_path).unwrap();
    source.pragma_update(None, "journal_mode", "WAL").unwrap();
    let app = protected_app(directory.path());
    let imported = upload(&app, Some(EDITOR), StatusCode::CREATED).await;
    let document = &imported["document"];
    let result = json(
        &app,
        "POST",
        "/api/v2/simulate/steady",
        Some(EDITOR),
        json!({
            "network_id":document["network_id"], "preset":"g20_nominal",
            "conditions":{"pressure_pa_abs":{"source":6000000},"mass_injection_kg_s":{"sink":-2}},
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(result["status"], "converged", "{result}");
    let run_id = result["run_id"].as_str().unwrap();
    let path = format!("/api/v2/runs/{run_id}/approval");
    let revision = json(
        &app,
        "GET",
        &path,
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert!(revision["approval"].is_null());
    let study_path = format!("/api/v2/runs/{run_id}/review");
    let study = json(
        &app,
        "GET",
        &study_path,
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let export = json(
        &app,
        "GET",
        &format!("/api/v2/runs/{run_id}/export"),
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(study["archive"], export);
    assert_eq!(study["archive"]["result"], result);
    assert_eq!(study["review"], revision);
    let form = json!({"revision_sha256": revision["revision_sha256"]});
    json(
        &app,
        "POST",
        &path,
        Some(EDITOR),
        form.clone(),
        StatusCode::FORBIDDEN,
    )
    .await;
    json(
        &app,
        "POST",
        &path,
        Some(VALIDATOR),
        json!({"revision_sha256": "0".repeat(64)}),
        StatusCode::CONFLICT,
    )
    .await;
    let approved = json(
        &app,
        "POST",
        &path,
        Some(VALIDATOR),
        form.clone(),
        StatusCode::OK,
    )
    .await;
    assert_eq!(approved["approval"]["actor"], "test-validator");
    assert_eq!(approved["revision_sha256"], revision["revision_sha256"]);
    let duplicate = json(&app, "POST", &path, Some(ADMIN), form, StatusCode::OK).await;
    assert_eq!(duplicate, approved);
    let reviewed = json(
        &app,
        "GET",
        &study_path,
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(reviewed["archive"], export);
    assert_eq!(reviewed["review"], approved);
    if let Some(directory) = std::env::var_os("GAZFLOW_V2_HTTP_EXAMPLES") {
        let directory = std::path::PathBuf::from(directory);
        for (file, value) in [("review-pending.json", &study), ("review-approved.json", &reviewed)] {
            std::fs::write(directory.join(file), serde_json::to_vec(value).unwrap()).unwrap();
        }
    }
    let versions = json(
        &app,
        "GET",
        "/api/v2/admin/versions",
        Some(ADMIN),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(versions["sqlite_schema_version"], 6);

    let isolated = tempfile::tempdir().unwrap();
    let snapshot = directory.path().join("snapshot");
    let restored = isolated.path().join("restored.db");
    let backup_started = std::time::Instant::now();
    let manifest =
        gazflow_server::store::backup_database(&directory.path().join("test.db"), &snapshot)
            .unwrap();
    let backup_elapsed = backup_started.elapsed();
    json(
        &app,
        "POST",
        "/api/v2/jobs",
        Some(READER),
        Value::Null,
        StatusCode::FORBIDDEN,
    )
    .await;
    let restore_started = std::time::Instant::now();
    assert_eq!(
        gazflow_server::store::restore_database(&snapshot, &restored).unwrap(),
        manifest
    );
    let restore_elapsed = restore_started.elapsed();
    assert!(gazflow_server::store::restore_database(&snapshot, &restored).is_err());
    let audit = rusqlite::Connection::open(&restored).unwrap();
    let (count, rejected): (i64, i64) = audit
        .query_row(
            "SELECT count(*),sum(http_status=403) FROM v2_access_audit",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((count, rejected), (6, 1));
    let live_count: i64 = source
        .query_row("SELECT count(*) FROM v2_access_audit", [], |row| row.get(0))
        .unwrap();
    assert_eq!(live_count, count + 1);
    let snapshot_digest: String = audit
        .query_row(
            "SELECT revision_sha256 FROM v2_run_approvals WHERE run_id=?1",
            [run_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(snapshot_digest, revision["revision_sha256"]);
    let logged_actor: String = audit
        .query_row(
            "SELECT a.actor FROM v2_run_approvals p JOIN v2_access_audit a ON a.id = p.audit_id
         WHERE p.run_id=?1 AND a.http_status=200",
            [run_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(logged_actor, "test-validator");
    let recovered_app = api::create_service_router(
        vec![],
        isolated.path().into(),
        1,
        ScenarioRepo::open(Some(&restored)).unwrap(),
        Some(api::AccessConfig::from_file(&directory.path().join("access.json")).unwrap()),
    )
    .unwrap();
    let recovered = json(
        &recovered_app,
        "GET",
        &path,
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(recovered, approved);
    println!(
        "D06 bac isolé, sauvegarde {:?}, restauration {:?}, reprise jusqu’à la lecture {:?}, {count} actions restaurées, {} hors instantané",
        backup_elapsed,
        restore_elapsed,
        restore_started.elapsed(),
        live_count - count
    );

    let tampered = snapshot.join("studies.sqlite");
    let mut bytes = fs::read(&tampered).unwrap();
    bytes[100] ^= 1;
    fs::write(&tampered, bytes).unwrap();
    let rejected = isolated.path().join("invalid.db");
    assert!(gazflow_server::store::restore_database(&snapshot, &rejected).is_err());
    assert!(!rejected.exists());

    // Historically constructed local routers keep accepting anonymous operations.
    let local = api::create_v2_router(
        vec![],
        isolated.path().into(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    upload(&local, None, StatusCode::CREATED).await;
    json(
        &local,
        "GET",
        &study_path,
        None,
        Value::Null,
        StatusCode::NOT_FOUND,
    )
    .await;
    json(
        &local,
        "GET",
        "/api/v2/admin/audit",
        None,
        Value::Null,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[test]
fn rejects_empty_duplicate_or_client_controlled_service_identity_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("access.json");
    for invalid in [
        json!({"principals":[]}),
        json!({"principals":[{"id":"reader","role":"admin","token":ADMIN}]}),
        json!({"principals":[configuration()["principals"][0], configuration()["principals"][0]]}),
        json!({"principals":[{"id":"reader","role":"administrator","token_sha256":"a".repeat(64)}]}),
    ] {
        fs::write(&config, invalid.to_string()).unwrap();
        let error = api::AccessConfig::from_file(&config)
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains(ADMIN));
    }
}

#[tokio::test]
async fn audit_write_failure_prevents_authorized_mutation() {
    let directory = tempfile::tempdir().unwrap();
    let app = protected_app(directory.path());
    let source = rusqlite::Connection::open(directory.path().join("test.db")).unwrap();
    source
        .execute_batch(
            "CREATE TRIGGER d06_test_failed_audit BEFORE INSERT ON v2_access_audit
         BEGIN SELECT RAISE(ABORT, 'audit unavailable'); END;",
        )
        .unwrap();
    upload(&app, Some(EDITOR), StatusCode::SERVICE_UNAVAILABLE).await;
    let catalogue = json(
        &app,
        "GET",
        "/api/v2/networks",
        Some(READER),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(catalogue["networks"], json!([]));
}

#[test]
fn migrates_version_three_with_existing_results_and_keeps_cli_snapshots_usable() {
    let directory = tempfile::tempdir().unwrap();
    let db = directory.path().join("v3.db");
    drop(ScenarioRepo::open(Some(&db)).unwrap());
    {
        let connection = rusqlite::Connection::open(&db).unwrap();
        connection
            .execute_batch(
                "DROP TABLE v2_connector_attestations;
             DROP TABLE v2_connector_grants;
             DROP TABLE v2_run_approvals;
             DROP TABLE v2_access_audit;
             DROP TABLE v2_access_policy;
             DELETE FROM v2_store_migrations WHERE version >= 4;
             INSERT INTO v2_runs (id, network_id, study_kind, result_json)
             VALUES ('historic-run','historic-network','steady','{}');",
            )
            .unwrap();
    }
    let snapshot = directory.path().join("before-upgrade");
    let restored = directory.path().join("restored.db");
    for (command, source, target) in [
        ("backup", &db, &snapshot),
        ("restore", &snapshot, &restored),
    ] {
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_gazflow-back"))
            .arg(command)
            .arg(source)
            .arg(target)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let manifest: Value = serde_json::from_slice(&run.stdout).unwrap();
        assert_eq!(manifest["evidence"]["schema_version"], 3);
        assert_eq!(manifest["evidence"]["archived_runs"], 1);
    }
    assert!(
        std::process::Command::new(env!("CARGO_BIN_EXE_gazflow-back"))
            .env("GAZFLOW_ACCESS_FILE", directory.path().join("missing"))
            .current_dir(directory.path())
            .output()
            .unwrap()
            .status
            .code()
            .is_some_and(|code| code != 0)
    );
    assert!(!directory.path().join("dat").exists());
    drop(ScenarioRepo::open(Some(&restored)).unwrap());
    let restored = rusqlite::Connection::open(restored).unwrap();
    let runs: i64 = restored
        .query_row("SELECT count(*) FROM v2_runs", [], |row| row.get(0))
        .unwrap();
    let schema: i64 = restored
        .query_row("SELECT max(version) FROM v2_store_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!((runs, schema), (1, 6));
}

#[tokio::test]
async fn ignored_audit_inserts_must_not_reuse_an_old_id() {
    let directory = tempfile::tempdir().unwrap();
    let app = protected_app(directory.path());
    upload(&app, None, StatusCode::UNAUTHORIZED).await;
    let db = rusqlite::Connection::open(directory.path().join("test.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER d06_ignore BEFORE INSERT ON v2_access_audit
         BEGIN SELECT RAISE(IGNORE); END;",
    )
    .unwrap();
    for token in [None, Some(READER), Some(EDITOR)] {
        upload(&app, token, StatusCode::SERVICE_UNAVAILABLE).await;
    }
    let count: i64 = db
        .query_row("SELECT count(*) FROM v2_network_revisions", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn the_service_does_not_fall_back_to_anonymous_after_restore() {
    let directory = tempfile::tempdir().unwrap();
    drop(protected_app(directory.path()));
    let snapshot = directory.path().join("backup");
    let restored = directory.path().join("isolated.db");
    gazflow_server::store::backup_database(&directory.path().join("test.db"), &snapshot).unwrap();
    gazflow_server::store::restore_database(&snapshot, &restored).unwrap();
    // An invalid port makes even a broken implementation stop before listening.
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_gazflow-back"))
        .env_remove("GAZFLOW_ACCESS_FILE")
        .env("GAZFLOW_DB_PATH", &restored)
        .env("GAZFLOW_PORT", "invalid")
        .current_dir(directory.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("GAZFLOW_ACCESS_FILE"));
}

#[tokio::test]
async fn connector_access_requires_an_audited_service_decision() {
    let directory = tempfile::tempdir().unwrap();
    let app = protected_app(directory.path());
    let local = api::create_v2_router(
        vec![],
        directory.path().into(),
        1,
        ScenarioRepo::open(None).unwrap(),
    );
    let identity = "/api/v2/identity";
    assert_eq!(
        json(&local, "GET", identity, None, Value::Null, StatusCode::OK).await,
        json!({"protected":false,"actor":null,"role":null}),
    );
    json(
        &app,
        "GET",
        identity,
        None,
        Value::Null,
        StatusCode::UNAUTHORIZED,
    )
    .await;
    assert_eq!(
        json(
            &app,
            "GET",
            identity,
            Some(READER),
            Value::Null,
            StatusCode::OK
        )
        .await,
        json!({"protected":true,"actor":"test-reader","role":"reader"}),
    );
    for operation in ["ingest", "publish"] {
        let path = format!("/api/v2/connectors/{operation}/authorization");
        json(
            &local,
            "POST",
            &path,
            Some(ADMIN),
            Value::Null,
            StatusCode::NOT_FOUND,
        )
        .await;
        json(
            &app,
            "POST",
            &path,
            None,
            Value::Null,
            StatusCode::UNAUTHORIZED,
        )
        .await;
        for (role, token) in [
            ("reader", READER),
            ("editor", EDITOR),
            ("validator", VALIDATOR),
            ("admin", ADMIN),
        ] {
            let allowed = operation == "ingest" || matches!(role, "editor" | "admin");
            let expected = if allowed {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            };
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(&path)
                        .header("authorization", format!("Bearer {token}"))
                        .header("x-gazflow-role", "admin")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), expected);
            let id: i64 = resp.headers()["x-gazflow-audit-id"]
                .to_str()
                .unwrap()
                .parse()
                .unwrap();
            let actor = format!("test-{role}");
            if allowed {
                let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
                let decision = serde_json::from_slice::<Value>(&bytes).unwrap();
                assert_eq!(decision["actor"], actor);
                assert_eq!(decision["role"], role);
                assert_eq!(decision["audit_id"], id);
                assert_eq!(decision["grant_id"].as_str().unwrap().len(), 64);
            }
            let audit = json(
                &app,
                "GET",
                "/api/v2/admin/audit",
                Some(ADMIN),
                Value::Null,
                StatusCode::OK,
            )
            .await;
            let event = &audit["events"][0];
            assert_eq!(event["id"], id);
            assert_eq!(event["actor"], actor);
            assert_eq!(event["route"], path);
            assert_eq!(event["http_status"], expected.as_u16());
        }
    }
}

#[tokio::test]
async fn connector_attestations_bind_manifests_roles_and_the_original_audit() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let ingest_grant = "/api/v2/connectors/ingest/authorization";
    let ingest_attest = "/api/v2/connectors/ingest/attestation";
    let publish_grant = "/api/v2/connectors/publish/authorization";
    let publish_attest = "/api/v2/connectors/publish/attestation";
    let ingest = json(&app, "POST", ingest_grant, Some(READER), Value::Null, StatusCode::OK).await;
    let body = json!({"grant_id":ingest["grant_id"],"manifest_sha256":"a".repeat(64)});
    json(&app, "POST", ingest_attest, Some(VALIDATOR), body.clone(), StatusCode::CONFLICT).await;

    let db = dir.path().join("test.db");
    let earlier = dir.path().join("before-attestation");
    gazflow_server::store::backup_database(&db, &earlier).unwrap();
    let receipt = json(&app, "POST", ingest_attest, Some(READER), body.clone(), StatusCode::OK).await;
    assert_eq!(receipt["manifest_sha256"], body["manifest_sha256"]);
    assert_eq!(receipt["grant_id"], ingest["grant_id"]);
    assert!(receipt["audit_id"].as_i64() > ingest["audit_id"].as_i64());
    json(&app, "POST", ingest_attest, Some(READER), body, StatusCode::CONFLICT).await;

    let publication = json(&app, "POST", publish_grant, Some(EDITOR), Value::Null, StatusCode::OK).await;
    let mut request = json!({
        "publication":{"grant_id":publication["grant_id"],"manifest_sha256":"b".repeat(64)},
        "ingestion":{"attestation_id":receipt["attestation_id"],"manifest_sha256":"0".repeat(64)},
    });
    json(&app, "POST", publish_attest, Some(READER), request.clone(), StatusCode::FORBIDDEN).await;
    json(&app, "POST", publish_attest, Some(EDITOR), request.clone(), StatusCode::CONFLICT).await;
    request["ingestion"]["manifest_sha256"] = receipt["manifest_sha256"].clone();
    // A valid ingest receipt cannot turn an unused ingest grant into a publish grant.
    // Use the same editor for both operations so that only the purpose differs.
    let other = json(&app, "POST", ingest_grant, Some(EDITOR), Value::Null, StatusCode::OK).await;
    let mut swapped = request.clone();
    swapped["publication"]["grant_id"] = other["grant_id"].clone();
    for (token, payload, expected, actor) in [
        (READER, request.clone(), StatusCode::FORBIDDEN, "test-reader"),
        (VALIDATOR, request.clone(), StatusCode::FORBIDDEN, "test-validator"),
        (EDITOR, swapped, StatusCode::CONFLICT, "test-editor"),
    ] {
        let refusal = json(&app, "POST", publish_attest, Some(token), payload, expected).await;
        assert!(refusal.get("attestation_id").is_none());
        let audit = json(&app, "GET", "/api/v2/admin/audit", Some(ADMIN), Value::Null, StatusCode::OK).await;
        let denied = &audit["events"][0];
        assert_eq!(denied["actor"], actor);
        assert_eq!(denied["route"], publish_attest);
        assert_eq!(denied["http_status"], expected.as_u16());
    }
    // A failed exchange must not consume either grant.
    let original = json!({"grant_id":other["grant_id"],"manifest_sha256":"c".repeat(64)});
    json(&app, "POST", ingest_attest, Some(EDITOR), original, StatusCode::OK).await;
    let release = json(&app, "POST", publish_attest, Some(EDITOR), request.clone(), StatusCode::OK).await;
    assert_eq!(release["manifest_sha256"], request["publication"]["manifest_sha256"]);
    assert_eq!(release["grant_id"], publication["grant_id"]);
    let audit = json(&app, "GET", "/api/v2/admin/audit", Some(ADMIN), Value::Null, StatusCode::OK).await;
    assert_eq!(audit["events"][0]["id"], release["audit_id"]);
    assert_eq!(audit["events"][0]["http_status"], 200);

    let later = dir.path().join("after-attestation");
    gazflow_server::store::backup_database(&db, &later).unwrap();
    for (snapshot, status) in [(&earlier, StatusCode::CONFLICT), (&later, StatusCode::OK)] {
        let restored = tempfile::tempdir().unwrap();
        gazflow_server::store::restore_database(snapshot, &restored.path().join("test.db")).unwrap();
        let restored_app = protected_app(restored.path());
        let new_grant = json(&restored_app, "POST", publish_grant, Some(EDITOR), Value::Null, StatusCode::OK).await;
        request["publication"]["grant_id"] = new_grant["grant_id"].clone();
        json(&restored_app, "POST", publish_attest, Some(EDITOR), request.clone(), status).await;
    }
}

#[tokio::test]
async fn websocket_authentication_precedes_upgrade_and_ignores_url_credentials() {
    use futures_util::StreamExt;
    use tokio_tungstenite::{
        connect_async,
        tungstenite::{Error, Message, client::IntoClientRequest},
    };
    let directory = tempfile::tempdir().unwrap();
    let app = protected_app(directory.path());
    let db = rusqlite::Connection::open(directory.path().join("test.db")).unwrap();
    db.execute(
        "INSERT INTO v2_runs (id, network_id, study_kind, result_json)
         VALUES ('ws-test','test','transient',?1)",
        [json!({"run_id":"ws-test","status":"finished","accepted_steps":[]}).to_string()],
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "ws://{}/api/v2/runs/ws-test/stream",
        listener.local_addr().unwrap()
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    for path in [url.clone(), format!("{url}?access_token={ADMIN}")] {
        let Err(Error::Http(response)) = connect_async(path).await else {
            panic!("anonymous websocket was not rejected by HTTP")
        };
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(response.headers().contains_key("x-gazflow-audit-id"));
    }
    let mut request = url.into_client_request().unwrap();
    request
        .headers_mut()
        .insert("authorization", format!("Bearer {READER}").parse().unwrap());
    let (mut socket, response) = connect_async(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
    let Some(Ok(Message::Text(text))) = socket.next().await else {
        panic!("archived terminal message missing")
    };
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["run_id"],
        "ws-test"
    );
    server.abort();
    assert!(
        !String::from_utf8_lossy(&fs::read(directory.path().join("test.db")).unwrap())
            .contains(ADMIN)
    );
}

#[tokio::test]
async fn approvals_are_atomic_with_their_audits_and_idempotent_across_connections() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let other = protected_app(dir.path());
    let db = rusqlite::Connection::open(dir.path().join("test.db")).unwrap();
    db.execute_batch(
        "INSERT INTO v2_runs (id, network_id, study_kind, result_json)
         VALUES ('race','test','transient','{}');
         INSERT INTO v2_study_archives (run_id, archive_zip) VALUES ('race',X'00');",
    )
    .unwrap();
    let path = "/api/v2/runs/race/approval";
    let revision = json(&app, "GET", path, Some(READER), Value::Null, StatusCode::OK).await;
    let form = json!({"revision_sha256":revision["revision_sha256"]});
    db.execute_batch(
        "CREATE TRIGGER d06_no_finish BEFORE UPDATE ON v2_access_audit
         WHEN NEW.http_status = 200
         BEGIN SELECT RAISE(ABORT, 'no final status'); END;",
    )
    .unwrap();
    json(
        &app,
        "POST",
        path,
        Some(VALIDATOR),
        form.clone(),
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    assert_eq!(
        json(&app, "GET", path, Some(READER), Value::Null, StatusCode::OK).await,
        revision
    );
    db.execute_batch("DROP TRIGGER d06_no_finish").unwrap();
    let (a, b) = tokio::join!(
        json(
            &app,
            "POST",
            path,
            Some(VALIDATOR),
            form.clone(),
            StatusCode::OK
        ),
        json(
            &other,
            "POST",
            path,
            Some(ADMIN),
            form.clone(),
            StatusCode::OK
        )
    );
    assert_eq!(a, b);
    let logged: String = db
        .query_row(
            "SELECT a.actor FROM v2_access_audit a JOIN v2_run_approvals p ON a.id=p.audit_id
         WHERE a.http_status=200 AND p.run_id='race'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(a["approval"]["actor"], logged);
    db.execute_batch("UPDATE v2_study_archives SET archive_zip=X'01'")
        .unwrap();
    json(
        &other,
        "POST",
        path,
        Some(ADMIN),
        form,
        StatusCode::CONFLICT,
    )
    .await;
    let changed = json(&app, "GET", path, Some(READER), Value::Null, StatusCode::OK).await;
    assert!(changed["approval"].is_null());
    assert_ne!(changed["revision_sha256"], revision["revision_sha256"]);
}

#[test]
fn restoration_rejects_sidecars_and_inconsistent_migrations() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("studies.db");
    drop(ScenarioRepo::open(Some(&db)).unwrap());
    let snapshot = dir.path().join("backup");
    gazflow_server::store::backup_database(&db, &snapshot).unwrap();
    let restored = dir.path().join("restored.db");
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = dir.path().join(format!("restored.db{suffix}"));
        fs::write(&sidecar, "occupied").unwrap();
        assert!(gazflow_server::store::restore_database(&snapshot, &restored).is_err());
        assert!(!restored.exists());
        fs::remove_file(sidecar).unwrap();
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("missing-file", dir.path().join("restored.db-wal")).unwrap();
        assert!(gazflow_server::store::restore_database(&snapshot, &restored).is_err());
        assert!(!restored.exists());
    }
    let connection = rusqlite::Connection::open(&db).unwrap();
    connection
        .execute_batch("DELETE FROM v2_store_migrations WHERE version=2")
        .unwrap();
    assert!(ScenarioRepo::open(Some(&db)).is_err());
    assert!(gazflow_server::store::backup_database(&db, &dir.path().join("damaged")).is_err());
}

#[tokio::test]
async fn isolated_pipe_runs_are_reserved_for_editors_and_admins_and_audited() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let path = "/api/v2/studies/characteristic-pipe";
    let study: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/ondes/suivi/etude.json"
    ))
    .unwrap();
    for (token, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(READER), StatusCode::FORBIDDEN),
        (Some(VALIDATOR), StatusCode::FORBIDDEN),
        (Some(EDITOR), StatusCode::OK),
        (Some(ADMIN), StatusCode::OK),
    ] {
        let body = json(&app, "POST", path, token, study.clone(), status).await;
        assert_eq!(body["samples"].is_array(), status == StatusCode::OK);
    }
    let report = json(
        &app,
        "GET",
        "/api/v2/admin/audit",
        Some(ADMIN),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let events = report["events"].as_array().unwrap();
    for (actor, code) in [("test-editor", 200), ("test-reader", 403)] {
        assert!(events.iter().any(|e| e["route"] == path
            && e["actor"] == actor
            && e["http_status"] == code));
    }
}

#[tokio::test]
async fn each_documented_operation_checks_identity_and_roles_before_input() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let spec: Value =
        serde_yaml::from_str(include_str!("../../../../docs/contracts/openapi-v2.yaml")).unwrap();
    assert_eq!(
        spec["paths"]["/runs/{run_id}/review"]["get"]["x-gazflow-roles"],
        json!(["reader", "editor", "validator", "admin"])
    );
    let mut operations = 0;
    for (template, path_item) in spec["paths"].as_object().unwrap() {
        let path = format!("/api/v2{template}")
            .replace("{id}", "test")
            .replace("{run_id}", "test")
            .replace("{network_id}", "test")
            .replace("{revision_id}", "1");
        for (verb, operation) in path_item.as_object().unwrap() {
            if operation.get("operationId").is_none() {
                continue;
            }
            operations += 1;
            let roles = operation["x-gazflow-roles"].as_array().unwrap();
            let method = verb.to_uppercase();
            // The body is deliberately invalid for computations and mutations.
            json(
                &app,
                &method,
                &path,
                None,
                Value::Null,
                StatusCode::UNAUTHORIZED,
            )
            .await;
            for (role, token) in [
                ("reader", READER),
                ("editor", EDITOR),
                ("validator", VALIDATOR),
                ("admin", ADMIN),
            ] {
                let (status, _) = send(
                    &app,
                    &method,
                    &path,
                    Some(token),
                    "application/json",
                    "null".to_owned(),
                )
                .await;
                if roles.iter().any(|allowed| allowed == role) {
                    assert!(
                        !matches!(
                            status,
                            StatusCode::UNAUTHORIZED
                                | StatusCode::FORBIDDEN
                                | StatusCode::SERVICE_UNAVAILABLE
                                | StatusCode::METHOD_NOT_ALLOWED
                        ),
                        "{role}: {method} {path} {status}"
                    );
                } else {
                    assert_eq!(status, StatusCode::FORBIDDEN, "{role}: {method} {path}");
                }
            }
        }
    }
    assert!(operations >= 32);
}

#[tokio::test]
async fn rejects_duplicate_credentials_and_an_unfinished_connector_decision() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/admin/versions")
                .header("authorization", format!("Bearer {ADMIN}"))
                .header("authorization", format!("Bearer {READER}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let db = rusqlite::Connection::open(dir.path().join("test.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER d06_no_update BEFORE UPDATE ON v2_access_audit
         BEGIN SELECT RAISE(ABORT, 'no final status'); END;",
    )
    .unwrap();
    json(
        &app,
        "POST",
        "/api/v2/connectors/ingest/authorization",
        Some(READER),
        Value::Null,
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
}

#[tokio::test]
async fn cross_origin_browser_needs_a_listed_origin_and_still_a_token() {
    let dir = tempfile::tempdir().unwrap();
    let preflight = |app: Router, origin: &'static str| async move {
        app.oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/v2/identity")
                .header("origin", origin)
                .header("access-control-request-method", "GET")
                .header(
                    "access-control-request-headers",
                    "authorization,content-type",
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
    };
    // Default: no third-party origin, whatever the requested headers.
    let response = preflight(protected_app(dir.path()), "https://local.example").await;
    assert!(response.headers().get("access-control-allow-origin").is_none());
    assert!(response.headers().get("access-control-allow-headers").is_none());

    // GAZFLOW_CORS_ORIGINS lists the origin: the browser may send the token.
    let config_file = dir.path().join("access.json");
    let listed = api::create_configured_router(
        vec![],
        dir.path().into(),
        1,
        ScenarioRepo::open(Some(&dir.path().join("listed.db"))).unwrap(),
        Some(api::AccessConfig::from_file(&config_file).unwrap()),
        api::HttpPolicy::parse("", "https://local.example").unwrap(),
        api::StudyLimits::default(),
    )
    .unwrap();
    let response = preflight(listed.clone(), "https://local.example").await;
    assert!(response.status().is_success());
    assert_eq!(
        response.headers()["access-control-allow-origin"],
        "https://local.example"
    );
    let allowed = response.headers()["access-control-allow-headers"]
        .to_str()
        .unwrap();
    assert!(
        allowed
            .split(',')
            .any(|name| name.trim() == "authorization")
    );
    let other = preflight(listed.clone(), "https://autre.example").await;
    assert!(other.headers().get("access-control-allow-origin").is_none());
    json(
        &listed,
        "GET",
        "/api/v2/identity",
        None,
        Value::Null,
        StatusCode::UNAUTHORIZED,
    )
    .await;
}

#[test]
fn legacy_network_heads_survive_v2_restore_and_migration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v2.db");
    drop(ScenarioRepo::open(Some(&path)).unwrap());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "DROP TABLE v2_connector_attestations;
         DROP TABLE v2_connector_grants;
         DROP TABLE v2_run_approvals;
         DROP TABLE v2_access_audit;
         DROP TABLE v2_access_policy;
         DROP TABLE v2_job_blocks;
         DROP TABLE v2_jobs;
         DELETE FROM v2_store_migrations WHERE version>2;
         INSERT INTO v2_network_revisions
         (revision_id,network_id,network_sha256,network_json,source)
         VALUES (7,'import-old','archive','{}','import');
         INSERT INTO v2_network_heads VALUES ('import-old',7);",
    )
    .unwrap();
    let backup = dir.path().join("v2-snapshot");
    let restored = dir.path().join("restored.db");
    gazflow_server::store::backup_database(&path, &backup).unwrap();
    gazflow_server::store::restore_database(&backup, &restored).unwrap();
    drop(ScenarioRepo::open(Some(&restored)).unwrap());
    let upgraded = rusqlite::Connection::open(&restored).unwrap();
    let revision: i64 = upgraded
        .query_row(
            "SELECT revision_id FROM v2_network_heads WHERE network_id='import-old'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(revision, 7);
    let migrated: (i64, i64, i64) = upgraded
        .query_row(
            "SELECT max(version), (SELECT count(*) FROM v2_connector_grants),
             (SELECT count(*) FROM v2_connector_attestations) FROM v2_store_migrations",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(migrated, (6, 0, 0));
    let source_version: i64 = db
        .query_row("SELECT max(version) FROM v2_store_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(source_version, 2);
}

#[tokio::test]
async fn review_binds_large_raw_results_and_optional_zip_to_the_exact_revision() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let db = rusqlite::Connection::open(dir.path().join("test.db")).unwrap();
    let raw = format!(
        r#"{{"run_id":"big","status":"ill_posed","sample":1.230000000000000123,"reason":"{}"}}"#,
        "x".repeat(256 * 1024)
    );
    db.execute(
        "INSERT INTO v2_runs (id, network_id, study_kind, result_json) VALUES ('big','n','transient',?1)",
        [&raw],
    ).unwrap();
    let path = "/api/v2/runs/big/review";
    let zip = vec![0x42_u8; 1024 * 1024];
    for has_zip in [false, true] {
        if has_zip {
            db.execute("INSERT INTO v2_study_archives VALUES ('big',?1)", [&zip])
                .unwrap();
        }
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .header("authorization", format!("Bearer {READER}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(std::str::from_utf8(&bytes).unwrap().contains(&raw));
        assert!(bytes.len() < raw.len() + 1024);
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        let mut digest = Sha256::new();
        digest.update(b"gazflow-result-revision/v1\0");
        digest.update(Sha256::digest(&raw));
        if has_zip {
            digest.update(Sha256::digest(&zip));
        }
        let expected = format!("{:x}", digest.finalize());
        assert_eq!(body["review"]["run_id"], "big");
        assert_eq!(body["review"]["revision_sha256"], expected);
        assert!(body["review"]["approval"].is_null());
        let approved = json(
            &app,
            "POST",
            "/api/v2/runs/big/approval",
            Some(VALIDATOR),
            json!({"revision_sha256":expected}),
            StatusCode::OK,
        )
        .await;
        assert_eq!(approved["approval"]["actor"], "test-validator");
    }
    let old = json(&app, "GET", path, Some(READER), Value::Null, StatusCode::OK).await;
    db.execute(
        "UPDATE v2_runs SET result_json=?1 WHERE id='big'",
        [raw.replace("1.23", "1.24")],
    )
    .unwrap();
    let changed = json(&app, "GET", path, Some(READER), Value::Null, StatusCode::OK).await;
    assert_ne!(
        old["review"]["revision_sha256"],
        changed["review"]["revision_sha256"]
    );
    assert!(changed["review"]["approval"].is_null());
    json(
        &app,
        "POST",
        "/api/v2/runs/big/approval",
        Some(VALIDATOR),
        json!({"revision_sha256":old["review"]["revision_sha256"]}),
        StatusCode::CONFLICT,
    )
    .await;
}

#[tokio::test]
async fn vessel_study_requires_editor_and_is_audited() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let path = "/api/v2/studies/vessel";
    let study: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/e06/cuve/etude/air.json"
    ))
    .unwrap();
    for (token, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(READER), StatusCode::FORBIDDEN),
        (Some(VALIDATOR), StatusCode::FORBIDDEN),
        (Some(EDITOR), StatusCode::OK),
        (Some(ADMIN), StatusCode::OK),
    ] {
        let body = json(&app, "POST", path, token, study.clone(), status).await;
        assert_eq!(
            body["isothermal"]["samples"].is_array(),
            status == StatusCode::OK
        );
    }
    let report = json(
        &app,
        "GET",
        "/api/v2/admin/audit",
        Some(ADMIN),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let events = report["events"].as_array().unwrap();
    for (actor, code) in [("test-editor", 200), ("test-reader", 403)] {
        assert!(
            events
                .iter()
                .any(|e| e["route"] == path && e["actor"] == actor && e["http_status"] == code)
        );
    }
}

#[tokio::test]
async fn tube_study_requires_editor_and_audits_success_and_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let app = protected_app(dir.path());
    let path = "/api/v2/studies/tube";
    let study: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/e06/tube49/azote.json"
    ))
    .unwrap();
    for (token, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(READER), StatusCode::FORBIDDEN),
        (Some(VALIDATOR), StatusCode::FORBIDDEN),
        (Some(EDITOR), StatusCode::OK),
        (Some(ADMIN), StatusCode::OK),
    ] {
        let body = json(&app, "POST", path, token, study.clone(), status).await;
        assert_eq!(body["samples"].is_array(), status == StatusCode::OK);
    }
    let report = json(
        &app,
        "GET",
        "/api/v2/admin/audit",
        Some(ADMIN),
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let events = report["events"].as_array().unwrap();
    for (actor, code) in [("test-editor", 200), ("test-reader", 403)] {
        assert!(
            events
                .iter()
                .any(|e| e["route"] == path && e["actor"] == actor && e["http_status"] == code)
        );
    }
}
