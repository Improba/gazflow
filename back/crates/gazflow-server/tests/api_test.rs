use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use gazflow_server::api;
use gazflow_server::graph::{ConnectionKind, EquipmentSpec, GasNetwork, Node, Pipe};
use gazflow_server::solver::GasComposition;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};

fn build_test_network(with_isolated: bool) -> GasNetwork {
    let mut net = GasNetwork::new();
    net.add_node(Node {
        id: "source".into(),
        x: 0.0,
        y: 0.0,
        lon: Some(10.0),
        lat: Some(50.0),
        height_m: 0.0,
        pressure_lower_bar: None,
        pressure_upper_bar: None,
        pressure_fixed_bar: Some(70.0),
        flow_min_m3s: None,
        flow_max_m3s: None,
    });
    net.add_node(Node {
        id: "sink".into(),
        x: 1.0,
        y: 0.0,
        lon: Some(11.0),
        lat: Some(50.0),
        height_m: 0.0,
        pressure_lower_bar: None,
        pressure_upper_bar: None,
        pressure_fixed_bar: None,
        flow_min_m3s: None,
        flow_max_m3s: None,
    });
    if with_isolated {
        net.add_node(Node {
            id: "isolated".into(),
            x: 2.0,
            y: 0.0,
            lon: Some(12.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
    }
    net.add_pipe(Pipe {
        id: "p1".into(),
        from: "source".into(),
        to: "sink".into(),
        kind: ConnectionKind::Pipe,
        is_open: true,
        length_km: 10.0,
        diameter_mm: 500.0,
        roughness_mm: 0.012,
        compressor_ratio_max: None,
        flow_min_m3s: None,
        flow_max_m3s: None,
        equipment: EquipmentSpec::default(),
    });
    net
}

async fn spawn_server(with_isolated: bool) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let mut default_demands = HashMap::new();
    default_demands.insert("sink".to_string(), -5.0);
    let app = api::create_router_with_limits(build_test_network(with_isolated), default_demands, 4);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (addr, handle)
}

#[tokio::test]
async fn test_api_network_count() {
    let (addr, _server) = spawn_server(false).await;
    let url = format!("http://{addr}/api/network");
    let json: Value = reqwest::get(url)
        .await
        .expect("request")
        .json()
        .await
        .expect("json");
    assert_eq!(json.get("node_count").and_then(Value::as_u64), Some(2));
    assert_eq!(json.get("edge_count").and_then(Value::as_u64), Some(1));
    let gas = json.get("gas").expect("gas field on /api/network");
    assert!(gas.get("composition").is_some());
    assert!(gas.get("pcs_mj_per_nm3").and_then(Value::as_f64).is_some());
    assert!(
        gas.get("wobbe_mj_per_nm3")
            .and_then(Value::as_f64)
            .is_some()
    );
}

#[tokio::test]
async fn test_api_patch_gas_composition() {
    let (addr, _server) = spawn_server(false).await;
    let client = reqwest::Client::new();
    let url = format!("http://{addr}/api/network/gas-composition");
    let resp = client
        .patch(&url)
        .json(&serde_json::json!({
            "gas_composition": {
                "ch4": 1.0,
                "c2h6": 0.0,
                "co2": 0.0,
                "n2": 0.0,
                "h2": 0.0
            }
        }))
        .send()
        .await
        .expect("patch gas");
    assert_eq!(resp.status(), 200);
    let gas: Value = resp.json().await.expect("gas json");
    let pcs = gas
        .get("pcs_mj_per_nm3")
        .and_then(Value::as_f64)
        .expect("pcs");
    // ISO 6976:2016 Annex D, methane row, combustion and metering at 0 °C.
    assert!(
        (pcs - 39.932_990_122_421_955).abs() < 1e-8,
        "pure CH4 PCS expected 39.93299 MJ/Nm³, got {pcs}"
    );
    let ch4 = gas
        .pointer("/composition/ch4")
        .and_then(Value::as_f64)
        .expect("ch4");
    assert!((ch4 - 1.0).abs() < 1e-9);

    let contract: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/contracts/gas-presets.json"
    )))
    .expect("gas preset contract");
    let g25 = &contract["g25"];
    let changed = client
        .patch(&url)
        .json(&serde_json::json!({ "gas_composition": g25 }))
        .send()
        .await
        .expect("patch G25");
    assert_eq!(changed.status(), 200);
    let g25_properties: Value = changed.json().await.expect("G25 response");
    let saved_g25: GasComposition =
        serde_json::from_value(g25_properties["composition"].clone()).expect("G25 composition");
    assert_eq!(saved_g25, GasComposition::g25());

    let rejected = client
        .patch(&url)
        .json(&serde_json::json!({
            "gas_composition": { "ch4": 0.99, "c2h6": 0.0, "co2": 0.0, "n2": 0.0, "h2": 0.0 }
        }))
        .send()
        .await
        .expect("patch invalid gas");
    assert_eq!(rejected.status(), 422);

    let network: Value = client
        .get(format!("http://{addr}/api/network"))
        .send()
        .await
        .expect("get network")
        .json()
        .await
        .expect("network json");
    assert_eq!(
        network.pointer("/gas/composition"),
        g25_properties.get("composition")
    );
}

#[tokio::test]
async fn test_ws_start_simulation() {
    let (addr, _server) = spawn_server(false).await;
    let url = format!("ws://{addr}/api/ws/sim");
    let (mut ws, _) = connect_async(url).await.expect("connect ws");

    ws.send(WsMessage::Text(
        serde_json::json!({
            "type": "start_simulation",
            "run_id": "it-ws-start",
            "options": {"max_iter": 200, "tolerance": 1e-4, "snapshot_every": 10, "timeout_ms": 10_000}
        })
        .to_string(),
    ))
    .await
    .expect("send start");

    let mut got_iteration = false;
    let mut got_converged = false;
    for _ in 0..200 {
        let Some(Ok(WsMessage::Text(txt))) = ws.next().await else {
            continue;
        };
        let msg: Value = serde_json::from_str(&txt).expect("json");
        match msg.get("type").and_then(Value::as_str) {
            Some("iteration") => got_iteration = true,
            Some("converged") => {
                assert_eq!(msg.pointer("/result/converged"), Some(&Value::Bool(true)));
                assert_eq!(msg.pointer("/result/demand_scale_achieved").and_then(Value::as_f64), Some(1.0));
                got_converged = true;
                break;
            }
            _ => {}
        }
    }
    assert!(got_iteration, "expected at least one iteration");
    assert!(got_converged, "expected converged message");
}

#[test]
fn test_ws_cancel_simulation() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .expect("runtime");
    runtime
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                // Hold the only blocking worker so the solve cannot finish before cancellation.
                let (worker_ready, ready) = tokio::sync::oneshot::channel();
                let (release_worker, released) = tokio::sync::oneshot::channel();
                tokio::task::spawn_blocking(move || {
                    worker_ready.send(()).expect("test waiting for worker");
                    let _ = released.blocking_recv();
                });
                ready.await.expect("blocking worker ready");

                let (addr, _server) = spawn_server(true).await;
                let url = format!("ws://{addr}/api/ws/sim");
                let (mut ws, _) = connect_async(url).await.expect("connect ws");
                let run_id = "it-ws-cancel";
                let start = serde_json::json!({
                    "type": "start_simulation",
                    "run_id": run_id,
                    "demands": {"sink": -5.0, "isolated": -1.0},
                    "options": {"max_iter": 1_000_000, "tolerance": 1e-12, "iteration_every": 1000, "snapshot_every": 1000, "timeout_ms": 60_000}
                });
                ws.send(WsMessage::Text(start.to_string()))
                    .await
                    .expect("send start");
                let started = ws
                    .next()
                    .await
                    .expect("started frame")
                    .expect("read started");
                let started: Value =
                    serde_json::from_str(started.to_text().expect("started JSON")).expect("JSON");
                assert_eq!(started["type"], "started");
                assert_eq!(started["run_id"], run_id);

                let cancel = serde_json::json!({"type": "cancel_simulation", "run_id": run_id});
                ws.send(WsMessage::Text(cancel.to_string()))
                    .await
                    .expect("send cancel");
                // The Pong acknowledges a later frame on this same connection.
                let checkpoint = vec![1];
                ws.send(WsMessage::Ping(checkpoint.clone()))
                    .await
                    .expect("send ping");
                assert_eq!(
                    ws.next().await.expect("Pong frame").expect("read Pong"),
                    WsMessage::Pong(checkpoint),
                );
                release_worker.send(()).expect("release blocking worker");

                let cancelled = ws
                    .next()
                    .await
                    .expect("cancelled frame")
                    .expect("read cancelled");
                let cancelled: Value = serde_json::from_str(cancelled.to_text().expect("cancelled JSON"))
                    .expect("JSON");
                assert_eq!(cancelled["type"], "cancelled", "{cancelled}");
                assert_eq!(cancelled["run_id"], run_id);
                assert_eq!(cancelled["reason"], "client_request");
            })
            .await
            .expect("timed out waiting for WebSocket cancellation");
        });
}

#[tokio::test]
async fn test_concurrent_simulations() {
    let (addr, _server) = spawn_server(false).await;
    let url = format!("ws://{addr}/api/ws/sim");
    let (mut ws1, _) = connect_async(url.clone()).await.expect("connect ws1");
    let (mut ws2, _) = connect_async(url).await.expect("connect ws2");

    ws1.send(WsMessage::Text(
        serde_json::json!({
            "type": "start_simulation",
            "run_id": "it-concurrent-1",
            "options": {"max_iter": 400, "tolerance": 1e-4, "snapshot_every": 10, "timeout_ms": 10_000}
        })
        .to_string(),
    ))
    .await
    .expect("send start ws1");

    ws2.send(WsMessage::Text(
        serde_json::json!({
            "type": "start_simulation",
            "run_id": "it-concurrent-2",
            "options": {"max_iter": 400, "tolerance": 1e-4, "snapshot_every": 10, "timeout_ms": 10_000}
        })
        .to_string(),
    ))
    .await
    .expect("send start ws2");

    let mut got_converged_1 = false;
    for _ in 0..200 {
        let Some(Ok(WsMessage::Text(txt))) = ws1.next().await else {
            continue;
        };
        let msg: Value = serde_json::from_str(&txt).expect("json ws1");
        if msg.get("type").and_then(Value::as_str) == Some("converged") {
            got_converged_1 = true;
            break;
        }
    }

    let mut got_converged_2 = false;
    for _ in 0..200 {
        let Some(Ok(WsMessage::Text(txt))) = ws2.next().await else {
            continue;
        };
        let msg: Value = serde_json::from_str(&txt).expect("json ws2");
        if msg.get("type").and_then(Value::as_str) == Some("converged") {
            got_converged_2 = true;
            break;
        }
    }

    assert!(
        got_converged_1,
        "first websocket simulation should converge"
    );
    assert!(
        got_converged_2,
        "second websocket simulation should converge"
    );
}
