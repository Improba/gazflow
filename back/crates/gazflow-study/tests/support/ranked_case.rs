use gazflow_core::{
    network::{Network, StationControl},
    nova::{enumerate::{Alternative, Switch}, verify::{FuelAllowance, Tolerance}},
};
use gazflow_study::{
    Study,
    nova::{NominatedStudy, NominationInput, ranked::{ChoicePlan, DiscreteAlternative, StationaryObjective}},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Machine {
    fixed_cost: f64,
    linear_capacity_kg_s: f64,
}

#[derive(Deserialize)]
struct Case {
    unavailable: BTreeSet<String>,
    min_exit_pressure_pa_abs: f64,
    #[serde(default)]
    machine_max_power_w: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Fixture {
    anchor_id: String,
    exit_id: String,
    station_id: String,
    source_pressure_pa_abs: f64,
    station_outlet_target_pa_abs: f64,
    demand_kg_s: f64,
    choices: BTreeMap<String, Machine>,
    cases: BTreeMap<String, Case>,
    network: Value,
}

pub const CASES: [&str; 5] = [
    "nominal", "indisponibilite", "contre-exemple", "aucune-machine", "repli-apres-rejet",
];

pub fn load(case: &str, with_valve: bool) -> (Study, NominatedStudy, ChoicePlan) {
    let source = include_str!("../../../../../docs/science/validation/nominations/c06/cas-r09.json");
    let Fixture { anchor_id, exit_id, station_id, source_pressure_pa_abs,
        station_outlet_target_pa_abs, demand_kg_s, choices, cases, mut network } =
        serde_json::from_str(source).unwrap();
    let case = &cases[case];
    for (name, maximum) in &case.machine_max_power_w {
        let drive = network["edges"][0]["equipment"]["drives"].as_array_mut().unwrap()
            .iter_mut().find(|drive| drive["id"] == format!("moteur-{name}")).unwrap();
        drive["max_power_coefficients"][0] = json!(maximum / 1000.0);
    }

    let selection: Vec<_> = choices.iter().rev().map(|(id, machine)| {
        let command: StationControl = serde_json::from_value(json!({
            "command": "in_service",
            "configuration_id": id,
            "setpoint": {"quantity":"outlet_pressure_pa_abs", "value": station_outlet_target_pa_abs},
            "electric_efficiency": {format!("moteur-{id}"): 1.0},
        })).unwrap();
        DiscreteAlternative {
            decision: Alternative {
                id: id.clone(),
                switches: [(station_id.clone(), Switch::Station { command, bypass_direction: None })].into(),
            },
            unavailable: case.unavailable.contains(id),
            fixed_cost_per_hour: machine.fixed_cost,
            ranking_weight: machine.fixed_cost,
            ranking_maximum_flow_kg_s: Some(machine.linear_capacity_kg_s),
        }
    }).collect();
    let mut groups = BTreeMap::from([("machine".into(), selection)]);
    if with_valve {
        network["nodes"].as_array_mut().unwrap().push(json!({
            "id": "junction", "kind": "interior", "elevation_m": 0,
        }));
        let edges = network["edges"].as_array_mut().unwrap();
        let pipe = edges.iter_mut().find(|edge| edge["kind"] == "pipe").unwrap();
        pipe["to"] = json!("junction");
        edges.push(json!({"id":"isolate", "kind":"valve", "from":"junction", "to":exit_id}));
        groups.insert("path".into(), [("open", true, 0.0), ("closed", false, -20.0)]
            .into_iter().map(|(id, open, ranking_weight)| DiscreteAlternative {
                decision: Alternative { id: id.into(), switches: [("isolate".into(), Switch::Valve {open})].into() },
                unavailable: false, fixed_cost_per_hour: 0.0, ranking_weight, ranking_maximum_flow_kg_s: None,
            }).collect());
    }
    let network: Network = serde_json::from_value(network).unwrap();
    let nomination: NominationInput = serde_json::from_value(json!({
        "verification_pressure_node": anchor_id,
        "verification_initial_pressure_pa_abs": source_pressure_pa_abs,
        "verification_fixed_pressure_pa_abs": source_pressure_pa_abs,
        "boundaries": {
            anchor_id: {"mass_injection_kg_s": demand_kg_s},
            exit_id: {"mass_injection_kg_s": -demand_kg_s, "pressure_min_pa_abs": case.min_exit_pressure_pa_abs}
        }
    })).unwrap();
    let nominated = nomination.prepare::<gazflow_study::StudyError>(&network, "c07_fixture",
        |_| unreachable!()).unwrap();
    let study = Study::new(serde_json::from_value(json!({
        "model_options": {"eos": "ideal_gas"},
        "solver_options": {},
        "closure": {"temperature_k": 288, "mole_fractions": {"CH4": 1.0},
                    "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200}}
    })).unwrap()).unwrap();
    let plan = ChoicePlan {
        groups,
        objective: StationaryObjective::Cost { electricity_per_kwh: 0.0, fuel_per_kwh: 0.0 },
        tolerance: Tolerance { mass_kg_s: 1e-8, pressure_pa: 0.01, replay_relative: 1e-6 },
        fuel: FuelAllowance::Fixed,
        ranking_flow_kg_s: [("machine".into(), demand_kg_s)].into(),
        max_proposals: if with_valve { 4 } else { 2 },
        max_replays: if with_valve { 4 } else { 2 },
        max_discovery: 4,
    };
    (study, nominated, plan)
}
