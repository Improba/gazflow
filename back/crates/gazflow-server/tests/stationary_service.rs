//! The same fixed-command and NoVa study inputs run through Rust and HTTP.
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
    let nomination: NominationInput = from_value(json!({"nomination_id": id})).unwrap();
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
