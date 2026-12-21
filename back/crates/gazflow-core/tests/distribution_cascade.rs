//! R20: a tapped low-pressure loop between two regulators, with diameter replacement.
use std::collections::BTreeMap;

use gazflow_core::{
    elements::{
        active::ActiveMode,
        friction::PipeFriction,
        regulator::{PressureBranch, RegulatorMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Network, SimulationConditions},
    nova::verify::{self, Margin, NominatedBoundary, Nomination, Reject, Tolerance},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, WarmStart, solve},
    units::{MassFlow, Pressure, Temperature},
};
use serde::Deserialize;
use serde_json::{Value, json};

const EXPECTED: &str =
    include_str!("../../../../docs/science/validation/distribution/e05/cascade/expected.json");
const TAP: f64 = 0.003;
const PA_TOLERANCE: f64 = 0.02;
const FLOW_TOLERANCE: f64 = 1e-8;

#[derive(Deserialize)]
struct Case {
    diameter_mm: u16,
    demand_kg_s: f64,
    flow_kg_s: BTreeMap<String, f64>,
    pressure_pa_abs: BTreeMap<String, f64>,
    delivery_pa_gauge: f64,
    delivery_margin_pa: f64,
    second_regulates: bool,
}

fn near(label: &str, actual: f64, expected: f64, tolerance: f64) -> f64 {
    let error = (actual - expected).abs();
    assert!(
        error <= tolerance,
        "{label}: {actual} instead of {expected}"
    );
    error
}

fn gauge(bar: f64) -> Pressure {
    Pressure::from_bar_gauge(bar, Pressure::from_pascals(101_325.0).unwrap()).unwrap()
}

fn pipe(id: &str, from: &str, to: &str, diameter_mm: u16) -> Value {
    json!({"id": id, "kind": "pipe", "from": from, "to": to, "length_m": 175.0,
        "diameter_m": f64::from(diameter_mm) / 1000.0, "roughness_m": 0.0001})
}

fn network(diameter_mm: u16) -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"s", "kind":"entry", "elevation_m":0.0},
            {"id":"u", "kind":"interior", "elevation_m":0.0},
            {"id":"a", "kind":"exit", "elevation_m":0.0},
            {"id":"b", "kind":"interior", "elevation_m":0.0},
            {"id":"v", "kind":"interior", "elevation_m":0.0},
            {"id":"d", "kind":"exit", "elevation_m":0.0,
                "pressure_bounds_pa_abs":{"min":gauge(0.02025)}}
        ],
        "edges":[
            {"id":"r1", "kind":"regulator", "from":"s", "to":"u",
                "pressure_set_pa_abs":gauge(0.02675)},
            pipe("ua", "u", "a", 75), pipe("av", "a", "v", 75),
            pipe("ub", "u", "b", diameter_mm), pipe("bv", "b", "v", diameter_mm),
            {"id":"r2", "kind":"regulator", "from":"v", "to":"d",
                "pressure_set_pa_abs":gauge(0.02075)}
        ]
    }))
    .unwrap()
}

fn nominated_boundary(injection_kg_s: f64) -> NominatedBoundary {
    let injection = Some(MassFlow::from_kg_per_second(injection_kg_s).unwrap());
    NominatedBoundary {
        injection_kg_s: Bounds {
            min: injection,
            max: injection,
        },
        pressure_pa_abs: Bounds::default(),
    }
}

fn delivery_margin(margins: &[Margin]) -> &Margin {
    margins
        .iter()
        .find(|margin| margin.object == "d" && margin.quantity == "node_pressure")
        .expect("the delivery pressure floor must be verified by the product")
}

#[test]
fn tapped_low_pressure_loop_verifies_cascade_and_diameter_replacement() {
    let cases: Vec<Case> = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(cases.len(), 6);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config =
        SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    config.constant_viscosity_pa_s = Some(1e-5);
    let mut operating_refusals = 0;
    for case in cases {
        let network = network(case.diameter_mm);
        let conditions: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"s":gauge(0.032)},
            "mass_injection_kg_s":{"a":-TAP,"d":-case.demand_kg_s}
        }))
        .unwrap();
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..ModelOptions::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let solution = solve(&network, &conditions, &config, None, stamp.clone()).unwrap();
        let result = solution.values();
        let q = &result.mass_flow_kg_s;
        let p = &result.pressure_pa_abs;
        let boundary = &result.net_injection_kg_s;
        let mut max_pressure_error: f64 = 0.0;
        let mut max_flow_error: f64 = 0.0;
        for (id, expected) in &case.flow_kg_s {
            max_flow_error = max_flow_error.max(near(id, q[id], *expected, FLOW_TOLERANCE));
        }
        for (id, expected) in &case.pressure_pa_abs {
            max_pressure_error = max_pressure_error.max(near(id, p[id], *expected, PA_TOLERANCE));
        }
        for (id, balance) in [
            ("s", boundary["s"] - q["r1"]),
            ("u", q["r1"] - q["ua"] - q["ub"]),
            ("a", q["ua"] - q["av"] + boundary["a"]),
            ("b", q["ub"] - q["bv"]),
            ("v", q["av"] + q["bv"] - q["r2"]),
            ("d", q["r2"] + boundary["d"]),
        ] {
            near(id, balance, 0.0, FLOW_TOLERANCE);
        }
        near("total mass", boundary.values().sum(), 0.0, FLOW_TOLERANCE);
        near(
            "delivery gauge pressure",
            Pressure::from_pascals(p["d"])
                .unwrap()
                .bar_gauge(Pressure::from_pascals(101_325.0).unwrap())
                * 1e5,
            case.delivery_pa_gauge,
            PA_TOLERANCE,
        );
        assert_eq!(q["av"].is_sign_negative(), case.demand_kg_s == 0.001);
        let second_mode = if case.second_regulates {
            PressureBranch::Regulating
        } else {
            PressureBranch::WideOpen
        };
        for (id, mode) in [("r1", PressureBranch::Regulating), ("r2", second_mode)] {
            assert_eq!(
                result.element_modes[id],
                ActiveMode::Regulator(RegulatorMode::Pressure(mode))
            );
        }

        let nomination = Nomination {
            anchor_id: "s".into(),
            boundaries: [
                ("s".into(), nominated_boundary(TAP + case.demand_kg_s)),
                ("a".into(), nominated_boundary(-TAP)),
                ("d".into(), nominated_boundary(-case.demand_kg_s)),
            ]
            .into(),
        };
        let check = verify::verify(
            &network,
            &nomination,
            &conditions,
            &WarmStart::from(result),
            &config,
            stamp,
            Tolerance {
                mass_kg_s: FLOW_TOLERANCE,
                pressure_pa: 0.01,
                replay_relative: 1e-6,
            },
        );
        match check {
            Ok(verified) => {
                assert!(case.delivery_margin_pa > 0.0);
                near(
                    "verified delivery margin",
                    delivery_margin(verified.margins()).value_si,
                    case.delivery_margin_pa,
                    PA_TOLERANCE,
                );
            }
            Err(Reject::Operating { margins, .. }) => {
                operating_refusals += 1;
                assert!(case.delivery_margin_pa < 0.0);
                let margin = delivery_margin(&margins);
                assert!(margin.violated());
                assert_eq!(margins.iter().filter(|item| item.violated()).count(), 1);
                near(
                    "refused delivery margin",
                    margin.value_si,
                    case.delivery_margin_pa,
                    PA_TOLERANCE,
                );
            }
            Err(error) => panic!("unexpected product rejection: {error}"),
        }
        println!(
            "cascade diameter_mm={} demand_kg_s={:.3} r2={second_mode:?} av_kg_s={:.9} delivery_pa_abs={:.6} max_error_pa={:.9e} max_error_kg_s={:.9e}",
            case.diameter_mm, case.demand_kg_s, q["av"], p["d"], max_pressure_error, max_flow_error
        );
    }
    assert_eq!(operating_refusals, 1);
}
