use gazflow_core::{
    network::Network,
    nova::{
        reinforcement::{CutOwner, GraphCapacity, pipe_capacity},
        verify::Tolerance,
    },
    units::Pressure,
};
use gazflow_study::reinforcement::{Comparison, Design, Horizon, Upgrade, compare};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CASE: &str = include_str!("../../../../docs/science/validation/nominations/c08/cas-r10.json");
const HORIZONS: [Horizon; 2] = [
    Horizon {
        year: 0,
        demand_kg_s: 6.0,
        reserve_fraction: 0.10,
    },
    Horizon {
        year: 5,
        demand_kg_s: 7.0,
        reserve_fraction: 0.10,
    },
];

fn case() -> Value {
    serde_json::from_str(CASE).unwrap()
}

fn network(case: &Value, plan: &str, minimum_pressure: f64) -> Network {
    let edge = |id| {
        let pipe = &case[plan][id];
        let cap = pipe["maximum_flow_kg_s"].as_f64().unwrap();
        json!({
            "kind":"pipe", "id":id, "from":case["entry"], "to":case["exit"],
            "length_m":pipe["length_m"], "diameter_m":case["diameter_m"], "roughness_m":case["roughness_m"],
            "mass_flow_bounds_kg_s": {"min":-cap,"max":cap},
            "pressure_max_pa_abs": 5500000
        })
    };
    serde_json::from_value(json!({
        "nodes": [
            {"id":case["entry"],"kind":"entry","elevation_m":0.0},
            {"id":case["exit"],"kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":minimum_pressure}},
        ],
        "edges":[edge("a"),edge("b")]
    })).unwrap()
}

fn study(case: &Value) -> gazflow_study::Study {
    let inputs = serde_json::from_value(json!({
        "model_options":{"eos":"ideal_gas"},
        "solver_options":{},
        "closure":{"temperature_k":case["gas_temperature_k"],"mole_fractions":{"CH4":1.0},
                   "eos":{"model":"ideal_gas","cp_j_kg_k":2200}}
    }))
    .unwrap();
    gazflow_study::Study::new(inputs).unwrap()
}

fn arrangement<'a>(case: &'a Value, outages: &'a BTreeSet<String>) -> Comparison<'a> {
    Comparison {
        entry: case["entry"].as_str().unwrap(),
        exit: case["exit"].as_str().unwrap(),
        entry_pressure_pa_abs: Pressure::from_pascals(
            case["entry_pressure_pa_abs"].as_f64().unwrap(),
        )
        .unwrap(),
        horizons: &HORIZONS,
        outages,
        discount_rate: 0.10,
        replay_budget: 40,
        tolerance: Tolerance {
            mass_kg_s: 1e-8,
            pressure_pa: 0.01,
            replay_relative: 1e-6,
        },
    }
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

#[test]
fn paired_paths_cuts_outages_and_reinforcement_replay_on_common_limits() {
    let case = case();
    let reference = &case["reference"];
    let study = study(&case);
    let p_min = case["minimum_exit_pressure_pa_abs"].as_f64().unwrap();
    let base = network(&case, "original", p_min);
    let reinforced = network(&case, "upgrade", p_min);
    let outages = ["a".to_owned(), "b".to_owned()].into();
    let common = arrangement(&case, &outages);
    let original = Design {
        id: "original",
        reinforcement: None,
        operating_costs_eur: [(0, 30.0), (5, 40.0)].into(),
    };
    let upgrade = Design {
        id: "upgrade",
        reinforcement: Some(Upgrade {
            network: &reinforced,
            year: 5,
            investment_eur: 100.0,
        }),
        operating_costs_eur: [(0, 30.0), (5, 22.0)].into(),
    };
    let reports = compare(&study, &base, &common, &[original, upgrade]).unwrap();
    for report in &reports {
        let key = format!("{}_upper_kg_s", report.id);
        for (index, current) in report.horizons[1].cases.iter().enumerate() {
            let expected = reference[&key][index].as_f64().unwrap();
            assert_eq!(current.graph.upper_kg_s(), Some(expected));
            let (expected_cut, expected_delivery) = match current.outage_pipe.as_deref() {
                None => (vec!["a", "b"], current.graph.upper_kg_s().unwrap().min(7.7)),
                Some("a") => (vec!["b"], expected),
                Some("b") => (vec!["a"], expected),
                _ => panic!("a different outage was evaluated"),
            };
            let GraphCapacity::Bounded { cut, .. } = &current.graph else {
                panic!("finite cut")
            };
            let cut_ids: Vec<_> = cut
                .iter()
                .map(|member| {
                    let CutOwner::Pipe { id, forward: true } = &member.owner else {
                        panic!("wrong cut member")
                    };
                    id.as_str()
                })
                .collect();
            assert_eq!(cut_ids, expected_cut);
            assert_near(current.verified_delivery_kg_s.unwrap(), expected_delivery);
            let replay = current.witness.as_ref().unwrap();
            assert!(replay.boundaries()["d"].pressure_pa_abs >= p_min);
            if let Some(pipe) = &current.outage_pipe {
                assert!(!replay.replay().values().mass_flow_kg_s.contains_key(pipe));
            }
        }
        let firm = report.horizons[1].firm_unserved;
        let expected = reference[format!("firm_unserved_{}_at_year_5_kg_s", report.id)]
            .as_f64()
            .unwrap();
        assert_near(firm.minimum_kg_s, expected);
        assert_near(firm.maximum_kg_s, expected);
        assert_near(
            report.present_cost_eur,
            reference[format!("{}_present_cost_eur", report.id)]
                .as_f64()
                .unwrap(),
        );
    }
    assert_eq!(
        reports[0].horizons[0].firm_unserved,
        reports[1].horizons[0].firm_unserved
    );
    assert_eq!(
        reports[0].horizons[0].cases[0].graph.upper_kg_s(),
        Some(8.0)
    );
    assert_eq!(
        reports[1].horizons[0].cases[0].graph.upper_kg_s(),
        Some(8.0)
    );
}

#[test]
fn pressure_rejection_does_not_change_the_graph_bound_or_prove_infeasibility() {
    let case = case();
    let p_min = 4_999_000.0;
    let base = network(&case, "original", p_min);
    let outages = BTreeSet::new();
    let common = arrangement(&case, &outages);
    let original = Design {
        id: "pressure",
        reinforcement: None,
        operating_costs_eur: [(0, 30.0), (5, 40.0)].into(),
    };
    let report = compare(&study(&case), &base, &common, &[original]).unwrap();
    let actual = &report[0].horizons[1].cases[0];
    assert_eq!(actual.graph.upper_kg_s(), Some(8.0));
    assert_eq!(actual.unserved.minimum_kg_s, 0.0);
    assert!(actual.unserved.maximum_kg_s > 0.0);
    assert!(
        actual.failed_replays[0]
            .failure
            .violations
            .iter()
            .any(|margin| margin.quantity == "node_pressure" && margin.object == "d")
    );
    assert!(actual.witness.as_ref().unwrap().boundaries()["d"].pressure_pa_abs >= p_min);
    assert!(
        actual.reserve_margin_verified_kg_s.unwrap() < 0.0
            && actual.reserve_margin_upper_kg_s.unwrap() > 0.0
    );
}

#[test]
fn graph_enforces_direction_boundary_capacity_and_missing_bounds() {
    let case = case();
    let mut base = network(&case, "original", 4_800_000.0);
    let out = BTreeSet::new();
    let data = serde_json::to_value(&base).unwrap();
    let mut directional = data;
    directional["edges"][0]["mass_flow_bounds_kg_s"] = json!({"min": -3.0, "max": 0.0});
    base = serde_json::from_value(directional.clone()).unwrap();
    assert_eq!(
        pipe_capacity(&base, "s", "d", &out).unwrap().upper_kg_s(),
        Some(5.0)
    );
    directional["edges"][1]
        .as_object_mut()
        .unwrap()
        .remove("mass_flow_bounds_kg_s");
    base = serde_json::from_value(directional.clone()).unwrap();
    assert!(matches!(
        pipe_capacity(&base, "s", "d", &out).unwrap(),
        GraphCapacity::Unbounded
    ));
    directional["nodes"][0]["mass_flow_bounds_kg_s"] = json!({"max":4.0});
    base = serde_json::from_value(directional).unwrap();
    let GraphCapacity::Bounded { upper_kg_s, cut } = pipe_capacity(&base, "s", "d", &out).unwrap()
    else {
        panic!("finite entry cut")
    };
    assert_eq!(upper_kg_s, 4.0);
    assert!(matches!(&cut[0].owner,CutOwner::Entry {id} if id == "s"));
    assert!(pipe_capacity(&base, "s", "d", &["absent".into()].into()).is_err());
}

#[test]
fn public_gaslib11_serial_projection_retains_source_bound_and_pipe_orientation() {
    let source =
        include_str!("../../../../docs/science/validation/nominations/c08/gaslib11-bornes.json");
    let extracted: Value = serde_json::from_str(source).unwrap();
    let route = &extracted["isolated_route"];
    let catalog = extracted["bounds"].as_array().unwrap();
    let get = |id: &Value| catalog.iter().find(|row| row["id"] == *id).unwrap();
    let flow_bounds =
        |row: &Value| json!({"min":row["signed_mass_kg_s"][0],"max":row["signed_mass_kg_s"][1]});
    let source = &route["entry"];
    let sink = &route["exit"];
    let mut nodes = BTreeSet::new();
    let pipes: Vec<_> = route["pipes_and_directions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            let row = get(&member[0]);
            nodes.insert(row["from"].as_str().unwrap());
            nodes.insert(row["to"].as_str().unwrap());
            json!({
                "kind":"short_pipe","id":row["id"],"from":row["from"],"to":row["to"],
                "mass_flow_bounds_kg_s":flow_bounds(row),
            })
        })
        .collect();
    let nodes: Vec<_> = nodes
        .into_iter()
        .map(|node| {
            let kind = if source == node {
                "entry"
            } else if sink == node {
                "exit"
            } else {
                "interior"
            };
            let mut item = json!({"kind":kind,"id":node,"elevation_m":0.0});
            if kind != "interior" {
                item["mass_flow_bounds_kg_s"] = flow_bounds(get(&json!(node)));
            }
            item
        })
        .collect();
    // Only the signed capacities and orientations are used. Short pipes in
    // this projection stand for arcs, without assumptions on real hydraulics.
    let network = serde_json::from_value(json!({"nodes":nodes,"edges":pipes})).unwrap();
    let graph = |unavailable: &BTreeSet<String>| {
        pipe_capacity(
            &network,
            source.as_str().unwrap(),
            sink.as_str().unwrap(),
            unavailable,
        )
        .unwrap()
    };
    let GraphCapacity::Bounded { upper_kg_s, cut } = graph(&BTreeSet::new()) else {
        panic!("source-limited cut");
    };
    assert_near(upper_kg_s, route["graph_upper_kg_s"].as_f64().unwrap());
    assert!(
        matches!(&cut[0].owner, CutOwner::Entry { id } if route["binding_bound"] == id.as_str())
    );
    for pipe in route["pipes_and_directions"].as_array().unwrap() {
        let id = pipe[0].as_str().unwrap();
        assert_eq!(
            graph(&[id.to_owned()].into()).upper_kg_s(),
            Some(0.0),
            "{id}"
        );
    }
}

/// Separate 8 kg/s study, keeping both C08 pressure floors and the original geometry.
#[test]
#[ignore = "R10 exports all hydraulic witnesses and refusals for independent verification"]
fn r10_export() {
    r10_grid(None);
}

#[test]
#[ignore = "R10 same grid with tighter nonlinear convergence for the pressure check"]
fn r10_precise() {
    r10_grid(Some(1e-11));
}

fn r10_grid(relative: Option<f64>) {
    use gazflow_core::options::FrictionLaw;

    let case = case();
    let outages = ["a".to_owned(), "b".to_owned()].into();
    let horizons = [Horizon {
        year: 0,
        demand_kg_s: 8.0,
        reserve_fraction: 0.0,
    }];
    let mut common = arrangement(&case, &outages);
    common.horizons = &horizons;
    let original = [Design {
        id: "original",
        reinforcement: None,
        operating_costs_eur: [(0, 30.0)].into(),
    }];
    for law in [FrictionLaw::ColebrookWhite, FrictionLaw::Nikuradse] {
        let mut model = study(&case);
        model.model.friction = law;
        if let Some(tolerance) = relative {
            model.solver.relative_tolerance = tolerance;
        }
        for minimum in [4_800_000.0, 4_999_000.0] {
            let base = network(&case, "original", minimum);
            let reports = compare(&model, &base, &common, &original).unwrap();
            let mut row = json!({
                "friction": law, "floor_pa": minimum, "geometry": case,
                "budget": common.replay_budget, "tolerance": common.tolerance,
                "result": reports[0].horizons[0]
            });
            if let Some(tolerance) = relative {
                row["solver_relative"] = json!(tolerance);
            }
            println!("\nR10-DATA {row}");
        }
    }
}
