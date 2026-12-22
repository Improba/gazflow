//! Admission and audit in the absence of an enforceable CPU reserve.
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use gazflow_server::{api, store::ScenarioRepo};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

#[tokio::test]
async fn no_cpu_permit_keeps_reads_audits_and_expired_job_prefixes_intact() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("access.json");
    let token = "test-admin-credential-for-isolated-budget-tests";
    let access = json!({"principals":[{
        "id":"budget-admin","role":"admin","token_sha256":format!("{:x}", Sha256::digest(token))
    }]});
    std::fs::write(&file, access.to_string()).unwrap();
    let db = dir.path().join("sandbox.sqlite");
    let repository = ScenarioRepo::open(Some(&db)).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "INSERT INTO v2_jobs(id,network_id,digest,input,status,attempts,owner,lease_until,blocks)
         VALUES ('partial','network','hash','{}','running',1,'old',0,1);
         INSERT INTO v2_job_blocks VALUES ('partial',1,'{}');",
    )
    .unwrap();
    let app = api::create_service_router(
        vec![],
        dir.path().into(),
        0,
        repository,
        Some(api::AccessConfig::from_file(&file).unwrap()),
    )
    .unwrap();
    let send = |method: &'static str, path: &'static str, authenticated: bool| {
        let router = app.clone();
        async move {
            let mut request = Request::builder().method(method).uri(path);
            if authenticated {
                request = request.header("authorization", format!("Bearer {token}"));
            }
            let response = router
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap())
        }
    };
    assert_eq!(
        send("POST", "/api/v2/jobs", false).await.0,
        StatusCode::UNAUTHORIZED
    );
    let routes = [
        "/api/v2/jobs",
        "/api/v2/simulate/steady",
        "/api/v2/simulate/transient",
        "/api/v2/studies/replay",
        "/api/v2/studies/reservoir",
        "/api/v2/studies/characteristic-pipe",
        "/api/v2/studies/tube",
        "/api/v2/studies/vessel",
        "/api/v2/calibrate",
    ];
    for path in routes {
        let (status, body) = send("POST", path, true).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(body["field"], "cpu_budget");
    }
    let optional = [
        "/api/v2/nova/capacity",
        "/api/v2/nova/validate",
        "/api/v2/nova/compare",
        "/api/v2/studies/n-1",
    ];
    for path in optional {
        let expected = if cfg!(feature = "nlp-ipopt") {
            StatusCode::SERVICE_UNAVAILABLE
        } else {
            StatusCode::NOT_IMPLEMENTED
        };
        assert_eq!(send("POST", path, true).await.0, expected, "{path}");
    }
    assert_eq!(
        send("GET", "/api/v2/networks", true).await.0,
        StatusCode::OK
    );
    let (status, job) = send("GET", "/api/v2/jobs/partial", true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(job["attempts"], 1);
    assert_eq!(job["block_count"], 1);
    assert_eq!(job["status"], "running");
    let (_, audit) = send("GET", "/api/v2/admin/audit", true).await;
    let refusals = audit["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["http_status"] == 503 && event["actor"] == "budget-admin")
        .count();
    let extra = if cfg!(feature = "nlp-ipopt") { optional.len() } else { 0 };
    assert_eq!(refusals, routes.len() + extra);
}
