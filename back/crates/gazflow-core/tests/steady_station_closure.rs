//! Closing a station outside Newton when the converged in-service point has p2 < p1.

use gazflow_core::{
    elements::{
        friction::PipeFriction,
        station::law::{StationEquation, StationMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{SteadyConfig, SteadyResult, solve},
    units::Temperature,
};
use serde_json::{Value, json};

fn station(id: &str, from: &str, to: &str) -> Value {
    json!({
        "kind": "compressor_station", "id": id, "from": from, "to": to,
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

fn command(setpoint: &Value) -> Value {
    json!({
        "command": "in_service", "configuration_id": "one", "setpoint": setpoint,
        "electric_efficiency": {"drive": 0.95}
    })
}

fn solve_case(
    network: &Network,
    conditions: &SimulationConditions,
) -> Result<Solution<SteadyResult>, SolveError> {
    let stamp = ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..ModelOptions::default() },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    solve(network, conditions, &config, None, stamp)
}

/// The station a-b feeds a short wide pipe b-c; a long narrow pipe a-c runs in parallel.
/// Only one pressure is imposed, so the closure decision cannot be taken before the solve.
fn run(
    pressures: Value,
    injections: Value,
    station_command: Value,
) -> Result<Solution<SteadyResult>, SolveError> {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0}
        ],
        "edges": [
            station("s", "a", "b"),
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":1000.0,
             "diameter_m":0.6,"roughness_m":0.0001},
            {"kind":"pipe","id":"ac","from":"a","to":"c","length_m":40000.0,
             "diameter_m":0.3,"roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": pressures,
        "mass_injection_kg_s": injections,
        "stations": {"s": station_command}
    }))
    .unwrap();
    solve_case(&network, &conditions)
}

/// Each setpoint kind gives p2 < p1 at the first in-service convergence: the converged point
/// is rejected, the station is closed and the network recomputed.
#[test]
fn a_reversed_in_service_point_closes_the_station_for_each_setpoint_kind() {
    let cases = [
        // Suction held at 32 bar: the station draws gas until the narrow pipe gives that suction.
        (json!({"c": 3e6}), json!({"a": 5.0}), json!({"quantity":"inlet_pressure_pa_abs","value":3.2e6})),
        (json!({"a": 3e6}), json!({"c": -5.0}), json!({"quantity":"inlet_mass_flow_kg_s","value":0.5})),
        (json!({"a": 3e6}), json!({"c": -5.0}), json!({"quantity":"speed_per_s","machine_id":"unit","value":1.0})),
    ];
    for (pressures, injections, setpoint) in cases {
        let label = setpoint["quantity"].as_str().unwrap().to_owned();
        let solution = run(pressures.clone(), injections.clone(), command(&setpoint)).unwrap();
        let data = solution.values();
        let report = &data.compressor_stations["s"];
        assert_eq!(report.mode, StationMode::Stopped, "{label}");
        assert_eq!(report.active_equation, StationEquation::BelowSuction, "{label}");
        assert_eq!((report.m_in_kg_s, report.m_out_kg_s), (0.0, 0.0), "{label}");
        assert_eq!(data.mass_flow_kg_s["s"], 0.0, "{label}");
        assert_eq!(report.configuration_id.as_deref(), Some("one"), "{label}");
        let expected: gazflow_core::network::StationSetpoint =
            serde_json::from_value(setpoint.clone()).unwrap();
        assert_eq!(report.setpoint.as_ref(), Some(&expected), "{label}");
        // Closed, the demand travels through the narrow pipe only.
        assert!(
            (data.mass_flow_kg_s["ac"].abs() - 5.0).abs() <= 1e-6,
            "{label}: {}",
            data.mass_flow_kg_s["ac"]
        );
        let (a, b) = (data.pressure_pa_abs["a"], data.pressure_pa_abs["b"]);
        assert!(b < a, "{label}: the closed station stays below its suction");

        // The result equals the one of an explicit shutdown.
        let stopped = run(pressures, injections, json!({"command":"stopped"})).unwrap();
        for node in ["a", "b", "c"] {
            let reference = stopped.values().pressure_pa_abs[node];
            assert!(
                (data.pressure_pa_abs[node] - reference).abs() <= 1e-6 * reference,
                "{label} {node}"
            );
        }
    }
}

/// s2 expands towards a 20 bar node and closes. While s2 draws gas, node b sits below the
/// suction of s1, which closes too. With both closed, b rises to the pressure of node e,
/// above the suction of s1, so s1 reopens and ends in service.
#[test]
fn a_station_closed_by_a_first_pass_reopens_when_the_network_lifts_its_outlet() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0},
            {"id":"e","kind":"interior","elevation_m":0.0}
        ],
        "edges": [
            station("s1", "a", "b"),
            station("s2", "b", "c"),
            {"kind":"pipe","id":"eb","from":"e","to":"b","length_m":20000.0,
             "diameter_m":0.3,"roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let flow = |value: f64| command(&json!({"quantity":"inlet_mass_flow_kg_s","value":value}));
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 3e6, "c": 2e6, "e": 3.5e6},
        "stations": {"s1": flow(1.0), "s2": flow(20.0)}
    }))
    .unwrap();
    let solution = solve_case(&network, &conditions).unwrap();
    let data = solution.values();
    let s1 = &data.compressor_stations["s1"];
    assert_ne!(s1.mode, StationMode::Stopped);
    assert_ne!(s1.active_equation, StationEquation::BelowSuction);
    assert!((s1.m_in_kg_s - 1.0).abs() <= 1e-9, "{}", s1.m_in_kg_s);
    let s2 = &data.compressor_stations["s2"];
    assert_eq!(s2.mode, StationMode::Stopped);
    assert_eq!(s2.active_equation, StationEquation::BelowSuction);
    assert_eq!(s2.m_in_kg_s, 0.0);
    assert!(data.pressure_pa_abs["b"] > data.pressure_pa_abs["a"]);
}
