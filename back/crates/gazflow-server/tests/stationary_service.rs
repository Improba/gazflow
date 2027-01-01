//! The same fixed-command and NoVa study inputs run through Rust, HTTP and the CLI.
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use gazflow_core::{
    network::Network,
    nova::{capacity::Verdict, verify::Tolerance},
    result::{EosEvaluation, Fingerprint, ModelStamp},
};
use gazflow_io::{
    v2::gaslib::{self, FlowDensities, ReadOptions},
    workspace,
};
use gazflow_server::{api, store::ScenarioRepo};
use gazflow_study::{
    PreparedSteady, Study, StudyError,
    nova::{NominatedStudy, NominationInput, NovaEngine, verify_fixed},
};
use serde_json::{Value, from_value, json};
use tower::ServiceExt;

const DEMOS: [(&str, &str, &str); 2] = [
    (
        "nomination_jour",
        include_str!("../../../../front/src/fixtures/gaslib11/nomination-jour.scn"),
        include_str!(
            "../../../../docs/science/validation/demo/commandes/gaslib11-jour-commandes.json"
        ),
    ),
    (
        "nomination_pointe",
        include_str!("../../../../front/src/fixtures/gaslib11/nomination-pointe.scn"),
        include_str!(
            "../../../../docs/science/validation/demo/commandes/gaslib11-pointe-commandes.json"
        ),
    ),
];

fn app() -> axum::Router {
    api::create_v2_router(
        vec!["GasLib-11".into()],
        workspace::data_dir(),
        1,
        ScenarioRepo::open(None).unwrap(),
    )
}

fn network() -> Network {
    let dat = workspace::data_dir();
    gaslib::load_network(&dat.join("GasLib-11.net"), Some(&dat.join("GasLib-11.cs")))
        .unwrap()
        .to_mass_flow_network(&FlowDensities::default())
        .unwrap()
}

async fn call(
    app: &axum::Router,
    method: &str,
    path: &str,
    request: Value,
    expected: StatusCode,
) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(format!("/api/v2{path}"))
                .header("content-type", "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&bytes));
    serde_json::from_slice(&bytes).unwrap()
}

fn nominated(network: &Network, id: &str, xml: &str) -> NominatedStudy {
    // Independent witness: direct Rust gets explicit controls from the validation case.
    let reference: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/stations/gaslib11-service.json"
    ))
    .unwrap();
    let nomination: NominationInput = from_value(json!({
        "nomination_id": id,
        "verification_pressure_node":"entry01",
        "verification_initial_pressure_pa_abs":6e6,
        "controls":{"stations":reference["conditions"]["stations"]},
    }))
    .unwrap();
    nomination
        .prepare(network, "GasLib-11", |key| -> Result<_, StudyError> {
            assert_eq!(key, id);
            Ok((
                gaslib::parse_nomination_with_options(xml, ReadOptions::benchmark())?,
                FlowDensities::default(),
            ))
        })
        .unwrap()
}

fn search_options() -> Value {
    let bypass = |station: &str| {
        json!([
            {"id":"default", "switches":{}},
            {"id":"forced_bypass", "switches":{station:{
                "equipment":"station", "settings":{"command":{"command":"forced_bypass"}}
            }}},
        ])
    };
    json!({
        "seed":421, "max_starts":2, "max_configurations":4, "mass_tolerance_kg_s":1e-6,
        "alternatives":{
            "CS01_entry03_N01":bypass("CS01_entry03_N01"),
            "CS02_N04_N05":bypass("CS02_N04_N05"),
        },
    })
}

#[tokio::test]
async fn gaslib11_steady_day_and_peak_match_rust_and_verify_fixed_commands() {
    let app = app();
    let network = network();
    for (id, xml, captured) in DEMOS {
        let captured: Value = serde_json::from_str(captured).unwrap();
        let input = json!({"preset":"g20_nominal"});
        let controls = &captured["controls"];
        let prepared = PreparedSteady::prepare(
            from_value(input.clone()).unwrap(),
            from_value(controls.clone()).unwrap(),
        )
        .unwrap();
        let result = prepared.run(&network).unwrap().unwrap();
        let http = call(
            &app,
            "POST",
            "/simulate/steady",
            json!({
                "network_id":"GasLib-11", "preset":"g20_nominal", "conditions":controls,
            }),
            StatusCode::OK,
        )
        .await;
        let direct = json!(result);
        for field in ["status", "model_stamp", "values", "report"] {
            assert_eq!(http[field], direct[field], "{id} {field}");
        }
        assert_eq!(http["status"], "converged", "{id}");
        let nominated = nominated(&network, id, xml);
        let closure = Study::new(from_value(input).unwrap()).unwrap();
        let eos = closure.engine().unwrap();
        let controls = from_value(controls.clone()).unwrap();
        let stamp = ModelStamp::new(
            closure.model,
            closure.solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&nominated.network).unwrap()),
            Fingerprint::from_bytes(
                &serde_json::to_vec(&(&nominated.nomination, &controls)).unwrap(),
            ),
            EosEvaluation::Direct,
        )
        .unwrap();
        let (solved, outcome) = verify_fixed(
            &nominated.network,
            &nominated.nomination,
            &controls,
            &closure.config(eos.as_ref()),
            stamp,
            Tolerance {
                mass_kg_s: 1e-6,
                pressure_pa: 1.0,
                replay_relative: 1e-6,
            },
        );
        assert!(solved.is_ok(), "{id} {solved:?}");
        let Verdict::Feasible(point) = outcome else {
            panic!("{id} {outcome:?}");
        };
        assert_eq!(json!(point.controls()), json!(controls));
        let expected = captured["fuel_kg_s"].as_f64().unwrap();
        assert!(
            (point.fuel().station_fuel_kg_s - expected).abs() <= 1e-6,
            "{id}"
        );
    }
}

#[tokio::test]
async fn missing_pressure_reference_matches_the_http_error() {
    let input = json!({"preset":"g20_nominal"});
    let error = PreparedSteady::prepare(from_value(input).unwrap(), Default::default())
        .err()
        .unwrap();
    let StudyError::Input {
        field,
        reason,
        object: None,
    } = error
    else {
        panic!("{error:?}");
    };
    let http = call(
        &app(),
        "POST",
        "/simulate/steady",
        json!({"network_id":"GasLib-11", "preset":"g20_nominal", "conditions":{}}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(http, json!({"field":field, "reason":reason}));
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn gaslib11_nova_day_and_peak_match_rust_and_http() {
    let app = app();
    let network = network();
    let engine = NovaEngine::default();
    for (id, xml, _) in DEMOS {
        let study = Study::new(from_value(json!({"preset":"g20_nominal"})).unwrap()).unwrap();
        let settings = from_value(search_options()).unwrap();
        let nominated = nominated(&network, id, xml);
        let direct = engine
            .prepare(&study, &settings)
            .unwrap()
            .report(
                &nominated.network,
                &nominated.nomination,
                &nominated.initial,
            )
            .unwrap();
        let Verdict::Feasible(point) = direct.outcome else {
            panic!("{id} {:?}", direct.outcome)
        };
        let http = call(
            &app,
            "POST",
            "/nova/validate",
            json!({
                "network_id":"GasLib-11", "preset":"g20_nominal", "nomination":{"nomination_id":id},
                "search": search_options(),
            }),
            StatusCode::OK,
        )
        .await;
        assert_eq!(http["outcome"]["verdict"], "feasible", "{id}");
        assert_eq!(http["nomination"], json!(direct.nomination));
        assert_eq!(http["model_stamp"], json!(direct.optimization_stamp));
        assert_eq!(http["initial_controls"], json!(nominated.initial));
        assert_eq!(
            http["search"]["verified_choices"],
            json!(direct.verified_choices)
        );
        assert_eq!(http["search"]["attempts"], json!(direct.attempts));
        assert_eq!(http["outcome"]["replay_controls"], json!(point.controls()));
        assert_eq!(http["outcome"]["fuel"], json!(point.fuel()));
        for (id, boundary) in point.boundaries() {
            let observed = &http["outcome"]["boundaries"][id];
            assert_eq!(
                observed["delivered_mass_injection_kg_s"],
                boundary.delivered_injection_kg_s
            );
            assert_eq!(observed["pressure_pa_abs"], boundary.pressure_pa_abs);
        }
        let run = http["outcome"]["replay_run_id"].as_str().unwrap();
        let archived = call(
            &app,
            "GET",
            &format!("/runs/{run}/export"),
            Value::Null,
            StatusCode::OK,
        )
        .await;
        let expected = json!(point.replay());
        for field in ["status", "model_stamp", "values", "report"] {
            assert_eq!(archived["result"][field], expected[field], "{id} {field}");
        }
    }
}

#[cfg(not(feature = "nlp-ipopt"))]
#[tokio::test]
async fn nova_without_the_native_solver_is_unavailable_for_both_demos() {
    let app = app();
    let study = Study::new(from_value(json!({"preset":"g20_nominal"})).unwrap()).unwrap();
    let settings = from_value(search_options()).unwrap();
    let error = NovaEngine::default()
        .prepare(&study, &settings)
        .err()
        .unwrap();
    assert!(matches!(error, StudyError::IpoptUnavailable));
    for (id, _, _) in DEMOS {
        let response = call(
            &app,
            "POST",
            "/nova/validate",
            json!({
                "network_id":"GasLib-11", "preset":"g20_nominal", "nomination":{"nomination_id":id},
                "search":search_options(),
            }),
            StatusCode::NOT_IMPLEMENTED,
        )
        .await;
        assert_eq!(
            response,
            json!({"field":"solver_options", "reason":"cette route exige un serveur compilé avec nlp-ipopt"})
        );
    }
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn missing_catalogue_nomination_matches_the_http_error() {
    let selected = "nomination_absente";
    let input = json!({
        "nomination_id":selected, "verification_pressure_node":"entry01",
        "verification_initial_pressure_pa_abs":6e6,
    });
    let typed: NominationInput = from_value(input.clone()).unwrap();
    let error = typed
        .prepare(&network(), "GasLib-11", |id| {
            Err(StudyError::NotFound {
                field: "nomination.nomination_id".into(),
                id: id.into(),
            })
        })
        .err()
        .unwrap();
    let StudyError::NotFound { field, id } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(id, selected);
    let response = call(
        &app(),
        "POST",
        "/nova/validate",
        json!({
            "network_id":"GasLib-11", "preset":"g20_nominal", "nomination":input,
            "search":search_options(),
        }),
        StatusCode::NOT_FOUND,
    )
    .await;
    assert_eq!(
        response,
        json!({"field":field, "reason":format!("identifiant inconnu {id}")})
    );
}

fn envelope(kind: &str, request: Value) -> Value {
    let capture: Value = serde_json::from_str(DEMOS[0].2).unwrap();
    json!({
        "schema_version": "gazflow-calculation/v1",
        "kind": kind,
        "network_sha256": capture["network_sha256"],
        "request": request,
    })
}

fn local(study: &Value, expected: u8) -> Value {
    let (code, response) = api::run_offline(
        &serde_json::to_vec(study).unwrap(),
        workspace::data_dir(),
        vec!["GasLib-11".into()],
    );
    assert_eq!(code, expected, "{response}");
    if !matches!(code, 1 | 2) {
        assert_eq!(response["schema_version"], "gazflow-calculation-result/v1");
        assert_eq!(response["kind"], study["kind"]);
        assert_eq!(response["network_id"], study["request"]["network_id"]);
        assert_eq!(response["network_sha256"], study["network_sha256"]);
    }
    response
}

fn catalogue_hashes() -> Value {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let catalog = call(&app(), "GET", "/networks", Value::Null, StatusCode::OK).await;
            let info = &catalog["networks"][0];
            assert_eq!(info["local_catalog"], true);
            info["local_nomination_sha256"].clone()
        })
}

#[test]
fn catalogue_hashes_repeat_across_cold_starts() {
    let hashes = catalogue_hashes();
    assert_eq!(hashes, catalogue_hashes());
    assert_eq!(hashes.as_object().unwrap().len(), 3);
    for id in ["nomination_jour", "nomination_pointe", "GasLib_11_scenario"] {
        from_value::<Fingerprint>(hashes[id].clone()).unwrap();
    }
    assert_ne!(hashes["nomination_jour"], hashes["nomination_pointe"]);
}

#[test]
fn offline_and_http_agree_on_day_and_peak_including_the_hydraulic_replay() {
    let hashes = catalogue_hashes();
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    for (id, _, captured) in DEMOS {
        let captured: Value = serde_json::from_str(captured).unwrap();
        let fixed = json!({
            "network_id":"GasLib-11", "preset":"g20_nominal", "conditions":captured["controls"],
        });
        let nova = json!({
            "network_id":"GasLib-11", "preset":"g20_nominal",
            "nomination":{"nomination_id":id}, "search":search_options(),
            "nomination_sha256":hashes[id],
        });
        for (kind, path, request) in [
            ("steady", "/simulate/steady", fixed),
            ("nova", "/nova/validate", nova),
        ] {
            let study = envelope(kind, request.clone());
            let unavailable = kind == "nova" && !cfg!(feature = "nlp-ipopt");
            let status = if unavailable {
                StatusCode::NOT_IMPLEMENTED
            } else {
                StatusCode::OK
            };
            let app = executor.block_on(async { app() });
            let mut http = executor.block_on(call(&app, "POST", path, request, status));
            if unavailable {
                assert_eq!(local(&study, 1), http);
                continue;
            }
            let response = local(&study, 0);
            let result = &response["result"];
            // Run identifiers are random and only meaningful within each process.
            http["run_id"] = result["run_id"].clone();
            if kind == "nova" {
                assert_eq!(result["outcome"]["verdict"], "feasible");
                let run = http["outcome"]["replay_run_id"].as_str().unwrap();
                let mut archived = executor.block_on(call(
                    &app,
                    "GET",
                    &format!("/runs/{run}/export"),
                    Value::Null,
                    StatusCode::OK,
                ));
                let replay = &response["replay"];
                assert_eq!(replay["status"], "converged");
                assert_eq!(replay["run_id"], result["outcome"]["replay_run_id"]);
                archived["result"]["run_id"] = replay["run_id"].clone();
                http["outcome"]["replay_run_id"] = replay["run_id"].clone();
                assert_eq!(replay, &archived["result"]);
            } else {
                assert_eq!(result["status"], "converged");
                assert!(response["replay"].is_null());
            }
            assert_eq!(result, &http, "{kind} {id}");
        }
    }
}

#[test]
fn offline_retains_the_diagnostic_for_an_isolated_outlet() {
    let captured: Value = serde_json::from_str(DEMOS[0].2).unwrap();
    let mut study = envelope(
        "steady",
        json!({
            "network_id":"GasLib-11", "preset":"g20_nominal", "conditions":captured["controls"],
        }),
    );
    study["request"]["conditions"]["closed_elements"] = json!(["pipe04_N02_exit01"]);
    let diagnostic = local(&study, 3);
    assert_eq!(diagnostic["result"]["status"], "ill_posed");
    assert!(diagnostic["result"].get("values").is_none());
    assert!(diagnostic["replay"].is_null());
}

#[cfg(feature = "nlp-ipopt")]
#[test]
fn offline_distinguishes_unsuccessful_search_from_a_proof() {
    let mut study = envelope("nova", json!({
        "network_id":"GasLib-11", "preset":"g20_nominal",
        "nomination":{"nomination_id":"nomination_jour"},
        "search":{"seed":421, "max_starts":1, "max_configurations":4, "mass_tolerance_kg_s":1e-6},
    }));
    assert_eq!(local(&study, 2)["field"], "nomination_sha256");
    study["request"]["nomination_sha256"] = Value::Null;
    assert_eq!(local(&study, 2)["field"], "request");
    let hashes = catalogue_hashes();
    study["request"]["nomination_sha256"] = hashes["nomination_pointe"].clone();
    assert_eq!(local(&study, 2)["field"], "nomination_sha256");
    study["request"]["nomination_sha256"] = hashes["nomination_jour"].clone();
    let search = local(&study, 3);
    assert_eq!(search["result"]["outcome"]["verdict"], "not_found");
    assert!(search["replay"].is_null());
    study["request"]["nomination"]["outlet_flow_multiplier"] = json!(2.0);
    let proof = local(&study, 4);
    assert_eq!(proof["result"]["outcome"]["verdict"], "infeasible");
    assert!(proof["replay"].is_null());

    // An embedded nomination has no catalogue dependency.
    study["request"]["nomination"] = json!({
        "gaslib_scn":{"xml":DEMOS[0].1, "atmosphere_pa_abs":101325.0},
        "verification_pressure_node":"entry01",
        "verification_initial_pressure_pa_abs":6e6,
        "outlet_flow_multiplier":2.0,
    });
    assert_eq!(local(&study, 2)["field"], "nomination_sha256");
    study["request"].as_object_mut().unwrap().remove("nomination_sha256");
    assert_eq!(local(&study, 4)["result"]["outcome"]["verdict"], "infeasible");
}

#[test]
fn offline_rejects_mismatches_before_solving_and_obeys_the_request_schema() {
    let mut study = envelope("steady", json!({"network_id":"GasLib-11"}));
    assert_eq!(local(&study, 2)["field"], "request");
    study["network_sha256"] = json!("f".repeat(64));
    assert_eq!(local(&study, 2)["field"], "network_sha256");
    study["request"]["network_id"] = json!("../GasLib-11");
    assert_eq!(local(&study, 2)["field"], "network_id");
    study["schema_version"] = json!("gazflow-calculation/v2");
    assert_eq!(local(&study, 2)["field"], "schema_version");
    study["extra"] = json!(true);
    assert_eq!(local(&study, 2)["field"], "calculation");
}

#[test]
fn cli_refuses_protected_contexts_and_unavailable_cpu_without_starting_a_server() {
    use std::process::Command;
    let binary = env!("CARGO_BIN_EXE_gazflow-back");
    let temp = tempfile::tempdir().unwrap();
    for (key, value, reason) in [
        ("GAZFLOW_ACCESS_FILE", "private-file", "protégé"),
        ("GAZFLOW_CPU_HOST_CAPACITY", "0", "budget CPU"),
    ] {
        let output = Command::new(binary)
            .current_dir(temp.path())
            .env_remove("GAZFLOW_ACCESS_FILE")
            .env_remove("MKL_NUM_THREADS")
            .env("GAZFLOW_PORT", "disabled")
            .env(key, value)
            .args(["run", "-"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(reason), "{error}");
        assert!(!error.contains("private-file"));
        assert!(!temp.path().join("dat").exists());
    }
}

#[test]
fn catalogue_names_alone_never_enable_study_defaults() {
    let network = network();
    for (id, xml, _) in DEMOS {
        let resolve = |_: &str| -> Result<_, StudyError> {
            Ok((gaslib::parse_nomination(xml)?, FlowDensities::default()))
        };
        let mut request = json!({"nomination_id":id});
        let input: NominationInput = from_value(request.clone()).unwrap();
        assert!(input.prepare(&network, "GasLib-11", resolve).is_err());
        request["verification_pressure_node"] = json!("entry01");
        request["verification_initial_pressure_pa_abs"] = json!(5.8e6);
        let input: NominationInput = from_value(request).unwrap();
        let study = input.prepare(&network, "GasLib-11", resolve).unwrap();
        assert!(study.initial.stations.is_empty());
        assert_eq!(study.controls_source, "request");
    }
}

#[test]
fn catalogue_examples_match_historical_inputs() {
    assert_eq!(
        DEMOS[0].1,
        include_str!("../demos/gaslib11/v1/nomination-jour.scn")
    );
    assert_eq!(
        DEMOS[1].1,
        include_str!("../demos/gaslib11/v1/nomination-pointe.scn")
    );
    let profile: Value =
        serde_json::from_str(include_str!("../demos/gaslib11/v1/profile.json")).unwrap();
    let case: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/stations/gaslib11-service.json"
    ))
    .unwrap();
    assert_eq!(profile["stations"], case["conditions"]["stations"]);
    assert_eq!(
        profile["installed_scn_sha256"],
        case["source_sha256"]["GasLib-11.scn"]
    );
    assert_eq!(
        profile["verification_initial_pressure_pa_abs"],
        case["conditions"]["pressure_pa_abs"]["entry01"]
    );
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn catalogue_preserves_explicit_anchor_and_station_overrides() {
    let stations = json!({
        "CS01_entry03_N01":{"command":"forced_bypass"},
        "CS02_N04_N05":{"command":"forced_bypass"}
    });
    let outcome = call(
        &app(),
        "POST",
        "/nova/validate",
        json!({
            "network_id":"GasLib-11", "preset":"g20_nominal",
            "nomination":{
                "nomination_id":"nomination_jour",
                "verification_pressure_node":"entry02",
                "verification_initial_pressure_pa_abs":5.8e6,
                "controls":{"stations":stations},
            },
            "search":search_options(),
        }),
        StatusCode::OK,
    )
    .await;
    assert_eq!(outcome["reference_pressure"]["source"], "request");
    assert_eq!(outcome["reference_pressure"]["node_id"], "entry02");
    assert_eq!(
        outcome["reference_pressure"]["initial_pressure_pa_abs"],
        5.8e6
    );
    assert_eq!(outcome["initial_controls_source"], "request");
    assert_eq!(outcome["initial_controls"]["stations"], stations);
}

#[cfg(feature = "nlp-ipopt")]
#[tokio::test]
async fn catalogue_stored_nomination_on_identical_revision_has_no_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("catalogue.sqlite");
    let app = api::create_v2_router(
        vec!["GasLib-11".into()],
        workspace::data_dir(),
        1,
        ScenarioRepo::open(Some(&db)).unwrap(),
    );
    let path = "/networks/GasLib-11";
    let document = call(&app, "GET", path, Value::Null, StatusCode::OK).await;
    // Even a baseline with identical serialized content is now a durable head.
    call(
        &app,
        "PUT",
        path,
        json!({
            "base_sha256":document["network_sha256"], "network":document["network"]
        }),
        StatusCode::OK,
    )
    .await;
    let (id, xml, _) = DEMOS[0];
    let stored = json!({
        "nomination": gaslib::parse_nomination(xml).unwrap(),
        "densities": FlowDensities::default(),
    });
    rusqlite::Connection::open(db)
        .unwrap()
        .execute(
            "INSERT INTO v2_network_nominations(network_id,nomination_id,nomination_json)
         VALUES('GasLib-11',?1,?2)",
            rusqlite::params![id, stored.to_string()],
        )
        .unwrap();
    let catalog = call(&app, "GET", "/networks", Value::Null, StatusCode::OK).await;
    let info = &catalog["networks"][0];
    assert_eq!(info["local_catalog"], false);
    assert!(info.get("demo_profile").is_none());
    assert_eq!(info["nomination_ids"], json!(["GasLib_11_scenario", id]));
    let request = json!({
        "network_id":"GasLib-11", "preset":"g20_nominal",
        "nomination":{"nomination_id":id},
        "search":search_options(),
    });
    let missing = call(
        &app,
        "POST",
        "/nova/validate",
        request,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(
        missing["field"],
        "nomination.verification_initial_pressure_pa_abs"
    );
}
