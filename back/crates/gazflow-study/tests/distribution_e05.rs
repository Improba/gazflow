//! E05 / R20. Low pressure, prescribed ideal gas, independent analytical targets.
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
    network::{Network, SimulationConditions},
    nova::verify::Tolerance,
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, SteadyResult, solve},
    units::{Length, Pressure, Temperature},
};
use gazflow_study::{
    Study,
    reinforcement::{Comparison, Design, Horizon, Upgrade, compare},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const REFERENCE: &str =
    include_str!("../../../../docs/science/validation/distribution/e05/expected.json");
const PA: f64 = 0.02;
const KG_S: f64 = 1e-8;

fn target(case: &str) -> Value {
    serde_json::from_str::<Value>(REFERENCE).unwrap()[case].take()
}

fn near(value: f64, goal: f64, tolerance: f64) {
    assert!(
        (value - goal).abs() <= tolerance,
        "{value} != {goal} (+/- {tolerance})"
    );
}

fn pressure(value: f64, goal: &Value) {
    near(value, goal.as_f64().unwrap(), PA);
}

fn pipe(id: &str, from: &str, to: &str, length_m: f64, mm: u16) -> Value {
    json!({"kind":"pipe","id":id,"from":from,"to":to,"length_m":length_m,
        "diameter_m":f64::from(mm)/1000.0, "roughness_m":0.0001})
}

fn run(
    nodes: Value,
    edges: Value,
    boundaries: Value,
    max_cell_length_m: Option<f64>,
) -> SteadyResult {
    let network: Network = serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap();
    let conditions: SimulationConditions = serde_json::from_value(boundaries).unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_celsius(26.85).unwrap();
    near(temperature.kelvin(), 300.0, 1e-12);
    let mut config = SteadyConfig::new(&eos, &composition, temperature);
    config.friction = Some(PipeFriction::Constant(0.02));
    config.constant_viscosity_pa_s = Some(1e-5);
    config.max_cell_length_m = max_cell_length_m;
    solve(&network, &conditions, &config, None, stamp)
        .unwrap()
        .values()
        .clone()
}

#[test]
fn tree_equal_outlet_pressures_split_imposed_total_even_when_reoriented() {
    let goal = target("tree");
    for (from, to, sign) in [("j", "b", 1.0), ("b", "j", -1.0)] {
        let v = run(
            json!([{"id":"s","kind":"entry","elevation_m":0.0},{"id":"j","kind":"interior","elevation_m":0.0},
                   {"id":"a","kind":"exit","elevation_m":0.0},{"id":"b","kind":"exit","elevation_m":0.0}]),
            json!([
                pipe("t", "s", "j", 100.0, 90),
                pipe("left", "j", "a", 100.0, 75),
                pipe("right", from, to, 100.0, 75)
            ]),
            json!({"pressure_pa_abs":{"a":103325.0,"b":103325.0},"mass_injection_kg_s":{"s":0.016}}),
            None,
        );
        near(v.mass_flow_kg_s["t"], 0.016, KG_S);
        near(v.mass_flow_kg_s["left"], 0.008, KG_S);
        near(v.mass_flow_kg_s["right"], sign * 0.008, KG_S);
        for id in ["a", "b"] {
            near(v.net_injection_kg_s[id], -0.008, KG_S);
            near(v.pressure_pa_abs[id], 103325.0, PA);
        }
        pressure(v.pressure_pa_abs["j"], &goal["junction_pa_abs"]);
        pressure(v.pressure_pa_abs["s"], &goal["source_pa_abs"]);
    }
}

#[test]
fn diamond_unequal_inner_diameters_split_unevenly_with_the_same_midpoint_pressure() {
    let goal = target("mesh");
    let v = run(
        json!([{"id":"s","kind":"entry","elevation_m":0.0},{"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},{"id":"d","kind":"exit","elevation_m":0.0}]),
        json!([
            pipe("sa", "s", "a", 100.0, 75),
            pipe("ad", "a", "d", 100.0, 75),
            pipe("sb", "s", "b", 100.0, 90),
            pipe("bd", "b", "d", 100.0, 90)
        ]),
        json!({"pressure_pa_abs":{"s":103925.0},"mass_injection_kg_s":{"d":-0.016}}),
        None,
    );
    for (i, path) in [["sa", "ad"], ["sb", "bd"]].iter().enumerate() {
        for &id in path {
            near(
                v.mass_flow_kg_s[id],
                goal["flow_kg_s"][i].as_f64().unwrap(),
                KG_S,
            );
        }
    }
    near(v.net_injection_kg_s["s"], 0.016, KG_S);
    for id in ["a", "b"] {
        pressure(v.pressure_pa_abs[id], &goal["mid_pa_abs"]);
    }
    pressure(v.pressure_pa_abs["d"], &goal["out_pa_abs"]);
}

#[test]
fn column_at_rest_absolute_pressure_drops_and_local_gauge_rises() {
    let goal = target("column");
    let base_air = Pressure::from_pascals(101325.0).unwrap();
    let base = Pressure::from_bar_gauge(0.026, base_air).unwrap();
    near(base.pascals(), 103925.0, 1e-9);
    near(base.bar_abs(), 1.03925, 1e-12);
    let top_air = Pressure::from_pascals(goal["air_pa_abs"].as_f64().unwrap()).unwrap();
    let length = Length::from_kilometres(1.1).unwrap().metres();
    near(length, 1100.0, 1e-9);
    assert!(Pressure::from_bar_gauge(-1.1, base_air).is_err());
    for (from, to) in [("s", "d"), ("d", "s")] {
        for cells in [1_usize, 11] {
            let v = run(
                json!([{"id":"s","kind":"entry","elevation_m":227.0},{"id":"d","kind":"exit","elevation_m":265.0}]),
                json!([pipe("p", from, to, length, 75)]),
                json!({"pressure_pa_abs":{"s":base},"mass_injection_kg_s":{"d":0.0}}),
                Some(if cells == 1 { 1100.0 } else { 100.0 }),
            );
            near(v.mass_flow_kg_s["p"], 0.0, KG_S);
            let internal = &v.pipe_internal_pressure_pa_abs["p"];
            assert_eq!(internal.len(), cells - 1);
            for (index, &p) in internal.iter().enumerate() {
                let position = if from == "s" {
                    index + 1
                } else {
                    cells - 1 - index
                };
                pressure(p, &goal["gas_pa_abs"][position]);
            }
            let top = Pressure::from_pascals(v.pressure_pa_abs["d"]).unwrap();
            pressure(top.pascals(), &goal["gas_pa_abs"][11]);
            assert!(top < base);
            assert!(top.bar_gauge(base_air) < 0.026);
            assert!(top.bar_gauge(top_air) > 0.026);
            pressure(top.bar_gauge(top_air) * 100_000.0, &goal["top_pa_gauge"]);
        }
    }
}

#[test]
fn rising_demand_exhausts_second_pressure_reduction() {
    use PressureBranch::{Regulating, WideOpen};
    let goal = target("cascade");
    for (i, (q, mode)) in [(0.008, Regulating), (0.016, WideOpen)]
        .into_iter()
        .enumerate()
    {
        let v = run(
            json!([{"id":"s","kind":"entry","elevation_m":0.0},{"id":"u","kind":"interior","elevation_m":0.0},
              {"id":"v","kind":"interior","elevation_m":0.0},{"id":"d","kind":"exit","elevation_m":0.0}]),
            json!([{"id":"r1","kind":"regulator","from":"s","to":"u","pressure_set_pa_abs":104000.0},
                pipe("line","u","v",300.0,75),
                {"id":"r2","kind":"regulator","from":"v","to":"d","pressure_set_pa_abs":103400.0}]),
            json!({"pressure_pa_abs":{"s":104525.0},"mass_injection_kg_s":{"d":-q}}),
            None,
        );
        for id in ["r1", "line", "r2"] {
            near(v.mass_flow_kg_s[id], q, KG_S);
        }
        for (id, m) in [("r1", Regulating), ("r2", mode)] {
            assert_eq!(
                v.element_modes[id],
                ActiveMode::Regulator(RegulatorMode::Pressure(m))
            );
        }
        near(v.pressure_pa_abs["u"], 104000.0, PA);
        pressure(v.pressure_pa_abs["v"], &goal[i]["inlet2_pa_abs"]);
        pressure(v.pressure_pa_abs["d"], &goal[i]["out_pa_abs"]);
    }
}

fn distribution(mm: u16) -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},
            {"id":"d","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":103325.0}}],
        "edges":[pipe("p","s","d",300.0,mm)]
    }))
    .unwrap()
}

#[test]
fn diameter_catalogue_growth_verifies_pressures_and_diagnoses_rejected_draws() {
    let goal = target("diameters");
    let study = Study::new(
        serde_json::from_value(json!({
            "model_options":{"eos":"ideal_gas","friction":"nikuradse"},"solver_options":{},
            "closure":{"temperature_k":300.0,"mole_fractions":{"CH4":1.0},
                "eos":{"model":"ideal_gas","cp_j_kg_k":1750.0,"specific_gas_constant_j_kg_k":500.0}}
        }))
        .unwrap(),
    )
    .unwrap();
    let horizons = [(0, 0.008), (5, 0.012), (10, 0.016)].map(|(year, demand_kg_s)| Horizon {
        year,
        demand_kg_s,
        reserve_fraction: 0.0,
    });
    let common = Comparison {
        entry: "s",
        exit: "d",
        entry_pressure_pa_abs: Pressure::from_pascals(103925.0).unwrap(),
        horizons: &horizons,
        outages: &BTreeSet::new(),
        discount_rate: 0.0,
        replay_budget: 1,
        tolerance: Tolerance {
            mass_kg_s: KG_S,
            pressure_pa: 0.01,
            replay_relative: 1e-6,
        },
    };
    let catalogue = [63, 75, 90];
    let networks = catalogue.map(distribution);
    let designs = [("small", 0), ("medium", 1), ("large", 2)].map(|(id, index)| Design {
        id,
        reinforcement: Some(Upgrade {
            network: &networks[index],
            year: 0,
            investment_eur: 0.0,
        }),
        operating_costs_eur: [(0, 0.0), (5, 0.0), (10, 0.0)].into(),
    });
    let reports = compare(&study, &networks[0], &common, &designs).unwrap();
    assert_eq!(reports.len(), 3);
    for (i, horizon) in horizons.iter().enumerate() {
        let mut smallest = None;
        for (j, report) in reports.iter().enumerate() {
            let point = &report.horizons[i].cases[0];
            let expected = &goal[i]["out_pa_abs"][j];
            if expected.as_f64().unwrap() >= 103325.0 {
                near(
                    point.verified_delivery_kg_s.unwrap(),
                    horizon.demand_kg_s,
                    KG_S,
                );
                pressure(
                    point.witness.as_ref().unwrap().boundaries()["d"].pressure_pa_abs,
                    expected,
                );
                assert!(point.failed_replays.is_empty());
                smallest.get_or_insert(catalogue[j]);
            } else {
                assert!(point.witness.is_none() && point.verified_delivery_kg_s.is_none());
                assert_eq!(point.failed_replays.len(), 1);
                let failure = &point.failed_replays[0].failure;
                assert!(
                    failure
                        .violations
                        .iter()
                        .any(|m| m.quantity == "node_pressure" && m.object == "d")
                );
                pressure(failure.boundaries["d"].pressure_pa_abs, expected);
            }
        }
        assert_eq!(json!(smallest), goal[i]["smallest_mm"]);
    }
}
