//! Stations in parallel share one pressure command in a direct steady calculation.

use gazflow_core::{
    elements::friction::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{SteadyConfig, SteadyResult, solve},
    transient::{TransientConfig, initial_state, step_euler},
    units::Temperature,
};
use serde_json::{Value, json};

fn station(id: &str) -> Value {
    json!({
        "kind": "compressor_station", "id": id, "from": "a", "to": "b",
        "limits": {"internal_bypass_required": false},
        "equipment": {
            "compressors": [{
                "kind": "piston", "id": "unit", "drive_id": "drive",
                "speed_bounds_per_s": {"min": 1.0, "max": 8.0},
                "operating_volume_m3": 0.1, "max_torque_nm": 1e6,
                "max_compression_ratio": 2.0, "adiabatic_efficiency": 0.8
            }],
            "drives": [{
                "kind": "electric_motor", "id": "drive",
                "max_power_coefficients": [1e4,0,0], "max_power_measurements": [], "energy_consumption_measurements": []
            }],
            "configurations": [{
                "id": "one",
                "stages": [{"number":1, "parallel_units": [{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
            }]
        }
    })
}

fn service(discharge_pa: f64) -> Value {
    json!({
        "command": "in_service",
        "configuration_id": "one",
        "setpoint": {"quantity":"outlet_pressure_pa_abs","value":discharge_pa},
        "electric_efficiency": {"drive": 0.95}
    })
}

fn run(stations: &[(&str, Value)], flow: f64) -> Result<Solution<SteadyResult>, SolveError> {
    run_capped(stations, flow, None)
}

fn run_capped(
    stations: &[(&str, Value)],
    flow: f64,
    capacity: Option<(&str, f64)>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let (n, c) = fixture(stations, flow, capacity);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    solve(&n, &c, &config, None, sharing_stamp(&n, &c))
}

fn fixture(
    stations: &[(&str, Value)],
    flow: f64,
    capacity: Option<(&str, f64)>,
) -> (Network, SimulationConditions) {
    let pipe = json!({"kind":"pipe","id":"pipe","from":"b","to":"c","length_m":20000.0,
                      "diameter_m":0.4,"roughness_m":0.0001});
    let edges: Vec<_> = stations
        .iter()
        .map(|(id, _)| {
            let mut element = station(id);
            if let Some((limited, max)) = capacity
                && *id == limited
            {
                element["mass_flow_bounds_kg_s"] = json!({"max":max});
            }
            element
        })
        .chain([pipe])
        .collect();
    let commands = stations
        .iter()
        .map(|(id, value)| ((*id).to_owned(), value.clone()))
        .collect::<serde_json::Map<String, Value>>();
    let n: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0}
        ],
        "edges": edges
    }))
    .unwrap();
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 3e6},
        "mass_injection_kg_s": {"c": -flow},
        "stations": commands
    }))
    .unwrap();
    (n, c)
}

fn sharing_stamp(n: &Network, c: &SimulationConditions) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..ModelOptions::default()
        },
        SolverOptions {
            relative_tolerance: 1e-11,
            integrator: Integrator::ImplicitEuler,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

#[test]
fn parallel_stations_with_one_pressure_setpoint_share_equally() {
    let solution = run(&[("s2", service(4e6)), ("s1", service(4e6))], 1.0).unwrap();
    let data = solution.values();
    assert!((data.pressure_pa_abs["b"] - 4e6).abs() <= 1.0);
    for id in ["s1", "s2"] {
        assert!((data.mass_flow_kg_s[id] - 0.5).abs() <= 1e-9);
    }
    let [group] = &data.station_load_sharing[..] else {
        panic!("expected exactly one sharing group");
    };
    assert_eq!(group.leader, "s1");
    assert_eq!(group.weights, [("s1".into(), 0.5), ("s2".into(), 0.5)].into());
}

#[test]
fn weighted_station_sharing_renormalizes_when_a_unit_is_stopped() {
    let mut weighted = service(4e6);
    weighted["load_sharing"] = json!(2.0);
    let commands = [("s1", weighted.clone()), ("s2", service(4e6)), ("s3", service(4e6))];
    let solution = run(&commands, 12.0).unwrap();
    let data = solution.values();
    let group = &data.station_load_sharing[0];
    assert_eq!(group.weights, [("s1".into(), 0.5), ("s2".into(), 0.25), ("s3".into(), 0.25)].into());
    for (id, flow) in [("s1", 6.0), ("s2", 3.0), ("s3", 3.0)] {
        assert!(
            (data.mass_flow_kg_s[id] - flow).abs() <= 1e-9,
            "{id}: actual {}, expected {flow}",
            data.mass_flow_kg_s[id]
        );
    }

    let stopped = [("s1", weighted), ("s2", json!({"command":"stopped"})), ("s3", service(4e6))];
    let solution = run(&stopped, 12.0).unwrap();
    let data = solution.values();
    let group = &data.station_load_sharing[0];
    assert_eq!(group.weights, [("s1".into(), 2.0 / 3.0), ("s3".into(), 1.0 / 3.0)].into());
    for (id, flow) in [("s1", 8.0), ("s2", 0.0), ("s3", 4.0)] {
        assert!((data.mass_flow_kg_s[id] - flow).abs() <= 1e-9);
    }
}

#[test]
fn stations_at_an_active_flow_limit_release_the_share_to_the_others() {
    let commands = [("s1", service(4e6)), ("s2", service(4e6)), ("s3", service(4e6))];
    let solution = run_capped(&commands, 12.0, Some(("s1", 3.0))).unwrap();
    let data = solution.values();
    let group = &data.station_load_sharing[0];
    assert_eq!(group.leader, "s2");
    assert_eq!(group.weights, [("s2".into(), 0.5), ("s3".into(), 0.5)].into());
    for (id, flow) in [("s1", 3.0), ("s2", 4.5), ("s3", 4.5)] {
        assert!((data.mass_flow_kg_s[id] - flow).abs() <= 1e-9);
    }
}

#[test]
fn a_transient_stage_preserves_the_parallel_station_split_at_equilibrium() {
    let stations = [("s1", service(4e6)), ("s2", service(4e6))];
    let (network, conditions) = fixture(&stations, 12.0, None);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    let config = TransientConfig::new(hydraulic);
    let stamp = sharing_stamp(&network, &conditions);
    let steady = solve(&network, &conditions, &config.hydraulic, None, stamp.clone()).unwrap();
    let state = initial_state(&network, &config, &steady).unwrap();
    let solution = step_euler(&network, &conditions, &config, &state, 60.0, stamp).unwrap();
    let data = &solution.values().hydraulics;
    for id in ["s1", "s2"] {
        assert!((data.mass_flow_kg_s[id] - 6.0).abs() <= 1e-9);
    }
    assert_eq!(data.station_load_sharing[0].leader, "s1");
}

#[test]
fn parallel_stations_with_different_setpoints_hold_the_higher_one_and_close_the_other() {
    // Two different discharge setpoints on one node cannot both hold. The network keeps the
    // higher one (45 bar) on the node: the 40 bar station is closed by its own law, so there is
    // no flow sharing to publish.
    let solution = run(&[("s1", service(4e6)), ("s2", service(4.5e6))], 1.0).unwrap();
    let data = solution.values();
    assert!(data.station_load_sharing.is_empty());
    assert!((data.pressure_pa_abs["b"] - 4.5e6).abs() <= 1e-3, "{}", data.pressure_pa_abs["b"]);
    assert_eq!(data.mass_flow_kg_s["s1"], 0.0);
    assert!((data.mass_flow_kg_s["s2"] - 1.0).abs() <= 1e-9);
}

#[test]
fn station_below_suction_names_the_demand_zone_and_its_blocker() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            station("station_55_bar"),
            {"kind":"pipe","id":"pipe","from":"b","to":"c","length_m":500.0,
             "diameter_m":0.4,"roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 8.8e6},
        "mass_injection_kg_s": {"c": -1.0},
        "stations": {"station_55_bar": service(5.5e6)}
    }))
    .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..ModelOptions::default() },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    let failure = solve(&network, &conditions, &config, None, stamp).unwrap_err();
    let SolveError::IllPosed { reason, objects, .. } = failure else {
        panic!("expected an isolation diagnostic, got {failure}");
    };
    assert!(reason.contains("without a pressure reference"), "{reason}");
    assert_eq!(objects, ["b", "c", "station_55_bar"]);
}

#[test]
fn station_cannot_use_inlet_flow_or_speed_control_to_expand_gas() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [station("s1")]
    }))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    for setpoint in [
        json!({"quantity":"inlet_pressure_pa_abs","value":4e6}),
        json!({"quantity":"inlet_mass_flow_kg_s","value":1.0}),
        json!({"quantity":"speed_per_s","machine_id":"unit","value":4.0}),
    ] {
        let mut command = service(3e6);
        command["setpoint"] = setpoint;
        let conditions: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs": {"a": 4e6, "b": 3e6},
            "stations": {"s1": command}
        }))
        .unwrap();
        let stamp = ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, ..ModelOptions::default() },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let solution = solve(&network, &conditions, &config, None, stamp).unwrap();
        let report = &solution.values().compressor_stations["s1"];
        assert_eq!(report.mode, gazflow_core::elements::station::law::StationMode::Stopped);
        assert_eq!(report.active_equation, gazflow_core::elements::station::law::StationEquation::BelowSuction);
        assert_eq!((report.m_in_kg_s, report.m_out_kg_s), (0.0, 0.0));
    }
}

#[test]
fn b06_free_and_generic_share_the_pressure_target_and_redistribute_at_a_limit() {
    let free = json!({"command":"simplified", "configuration_id":"ideal", "model":{"kind":"free"},
        "setpoint":{"quantity":"outlet_pressure_pa_abs","value":4.5e6}});
    let mut generic = free.clone();
    generic["configuration_id"] = json!("bounded");
    generic["model"] = json!({"kind":"generic", "adiabatic_efficiency":0.8, "envelope":[
        {"ratio":1., "min_kg_s":0., "max_kg_s":5., "max_power_w":1e6},
        {"ratio":2., "min_kg_s":0., "max_kg_s":3., "max_power_w":1e6}
    ]});
    for (flow, expected) in [(6., 3.), (12., 4.)] {
        for (one, two) in [("a1", "a2"), ("a2", "a1")] {
            let solution = run(&[(one, free.clone()), (two, generic.clone())], flow).unwrap();
            let data = solution.values();
            assert!((data.pressure_pa_abs["b"] - 4.5e6).abs() <= 0.1);
            assert!(
                (data.mass_flow_kg_s[one] - (flow - expected)).abs() < 1e-8,
                "{:?}",
                data.mass_flow_kg_s
            );
            assert!((data.mass_flow_kg_s[two] - expected).abs() < 1e-8);
            assert_eq!(data.compressor_stations[two].fuel_kg_s, 0.);
            let point = data.compressor_stations[one].simplified_point.unwrap();
            let head = 1750. * 300. * (1.5_f64.powf(500. / 1750.) - 1.);
            assert!((point.shaft_power_w - (flow - expected) * head).abs() < 1e-4);
        }
    }
    let mut twice = free.clone();
    twice["load_sharing"] = json!(2.);
    let solution = run(&[("s1", twice), ("s2", generic), ("s3", free)], 18.).unwrap();
    let data = solution.values();
    for (id, mass) in [("s1", 28. / 3.), ("s2", 4.), ("s3", 14. / 3.)] {
        assert!((data.mass_flow_kg_s[id] - mass).abs() < 1e-8);
    }
}
