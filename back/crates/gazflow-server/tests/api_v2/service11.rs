//! Replay exactly the three service profiles through the public transient route.
use super::*;
use gazflow_study::PreparedTransient;
use std::sync::Arc;

const CS2: &str = "CS02_N04_N05";
const ROUTE: &str = "/simulate/transient";

#[tokio::test]
#[ignore = "requires GAZFLOW_B14_SERVICE11_FILE and the GasLib-11 corpus, run in release"]
async fn replay_service_days() {
    let path = std::env::var_os("GAZFLOW_B14_SERVICE11_FILE").expect("missing service11.b14");
    let bytes = fs::read(path).unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(bundle["schema_version"], "gazflow-active-day/v3");
    assert_eq!(bundle["duration_s"], 86_400.);
    let studies = bundle["studies"].as_array().unwrap();
    assert_eq!(studies.len(), 3);
    let app = app(gazflow_io::workspace::data_dir(), &["GasLib-11"]);
    let doc = json_request(
        &app,
        "/networks/GasLib-11",
        "GET",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let network: Arc<Network> = Arc::new(serde_json::from_value(doc["network"].clone()).unwrap());
    for (study, variant) in studies.iter().zip(["nominal", "peak", "outage"]) {
        assert_eq!(study["variant"], variant);
        assert_eq!(study["network_sha256"], doc["network_sha256"]);
        let mut request = study["model"].clone();
        request["duration_s"] = bundle["duration_s"].clone();
        request["initial"] = json!({"method":"steady","conditions":study["conditions"]});
        request["boundary_profiles"] = study["boundary_profiles"].clone();
        let mut legacy = request.clone();
        let profiles = legacy["boundary_profiles"].as_object_mut().unwrap();
        profiles.remove("station_speed_per_s");
        if variant == "nominal" {
            // Same constant pressure and same times as the v1 precision option.
            profiles.remove("pressure_pa_abs");
        }
        let prepared =
            PreparedTransient::prepare(network.clone(), serde_json::from_value(legacy).unwrap())
                .unwrap();
        assert!(
            serde_json::to_value(prepared.input()).unwrap()["boundary_profiles"]
                .get("station_speed_per_s")
                .is_none()
        );
        request["network_id"] = json!("GasLib-11");
        request["delivery"] = json!("batch");
        if variant == "peak" {
            let mut conflict = request.clone();
            conflict["conditional_events"] = json!([{
                "id":"stop","quantity":{"kind":"node_pressure","node_id":"N04"},
                "direction":"below","threshold":4e6,"rearm_threshold":4.05e6,
                "time_tolerance_s":10,"delay_s":0,
                "action":{"kind":"station","element_id":CS2,"control":{"command":"stopped"}}
            }]);
            let error = json_request(&app, ROUTE, "POST", conflict, StatusCode::BAD_REQUEST).await;
            assert!(error.to_string().contains("station_speed_per_s"), "{error}");
        } else {
            assert!(
                request["boundary_profiles"]
                    .get("station_speed_per_s")
                    .is_none()
            );
        }
        let row = json_request(&app, ROUTE, "POST", request, StatusCode::OK).await;
        assert_eq!(row["status"], "converged", "{variant}: {}", row["reason"]);
        assert_eq!(row["initial_equilibrium"]["is_equilibrium"], true);
        let stamp = &row["model_stamp"];
        assert_eq!(*stamp == json!(prepared.stamp()), variant != "peak");
        assert_eq!(stamp["network_sha256"], study["network_sha256"]);
        assert_eq!(stamp["solver_options"], study["model"]["solver_options"]);
        let steps = row["accepted_steps"].as_array().unwrap();
        let summary = &row["summary"];
        assert!(steps.len() >= 288);
        assert_eq!(summary["accepted_steps"], steps.len());
        assert_eq!(steps.last().unwrap()["time_s"], 86_400.);
        assert_eq!(summary["residual"]["coverage"]["complete"], steps.len());
        assert!(summary["residual"]["signed_kg"].as_f64().unwrap().abs() <= 1e-7);
        let mut margin = f64::INFINITY;
        let mut network_margin = f64::INFINITY;
        for step in steps {
            let time = step["time_s"].as_f64().unwrap();
            let stations = &step["compressor_stations"];
            let cs1_mode = if variant == "outage" {
                "bypass"
            } else {
                "compression"
            };
            assert_eq!(stations["CS01_entry03_N01"]["mode"], cs1_mode);
            assert_eq!(stations[CS2]["mode"], "compression");
            let machine = &stations[CS2]["machines"][0];
            assert_eq!(machine["machine_id"], "T_CS2_M4_2");
            let expected = if variant == "peak" {
                let points = &study["boundary_profiles"]["station_speed_per_s"][CS2]["points"];
                let hour = ((time / 3600.).floor() as usize).min(23);
                let a = points[hour]["value"].as_f64().unwrap();
                let b = points[hour + 1]["value"].as_f64().unwrap();
                a + (b - a) * (time / 3600. - hour as f64)
            } else {
                5500. / 60.
            };
            let actual = machine["speed_per_s"].as_f64().unwrap();
            assert!(
                (actual - expected).abs() <= 1e-6,
                "{variant} at {time}: {actual} vs {expected}"
            );
            for node in &network.nodes {
                let p = step["pressure_pa_abs"][&node.id].as_f64().unwrap();
                let bounds = node.pressure_bounds_pa_abs;
                let low = bounds.min.unwrap().pascals();
                let high = bounds.max.unwrap().pascals();
                network_margin = network_margin.min((p - low).min(high - p));
            }
            for id in ["exit02", "exit03"] {
                let pa = step["pressure_pa_abs"][id].as_f64().unwrap();
                margin = margin.min((pa - 4e6).min(6e6 - pa));
            }
        }
        assert!(margin >= -1.);
        assert!(network_margin >= -1.);
        for id in study["active"].as_array().unwrap() {
            let station = &summary["stations"][id.as_str().unwrap()];
            let margins = station["margins"].as_array().unwrap();
            assert!(!margins.is_empty());
            assert!(margins.iter().any(|m| m["equation"] == "setpoint"));
            for limit in margins {
                assert_eq!(limit["observed_steps"], steps.len());
                assert_eq!(limit["violated_steps"], 0);
                if limit["equation"] == "setpoint" {
                    assert_eq!(limit["active_steps"], steps.len());
                }
            }
        }
        let digest = Fingerprint::from_bytes(&serde_json::to_vec(&steps).unwrap());
        eprintln!(
            "B14-SERVICE-HTTP {}",
            json!({
                "variant":variant,"bundle":Fingerprint::from_bytes(&bytes),"stamp":stamp,
                "steps_sha256":digest,"steps":steps.len(),"exit02_03_min_margin_pa":margin,
                "residual_kg":summary["residual"]["signed_kg"],"nodes_min_margin_pa":network_margin
            })
        );
    }
}
