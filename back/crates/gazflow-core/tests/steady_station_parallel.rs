//! Stations in parallel with one pressure setpoint: the stationary solver names them.

use gazflow_core::{
    elements::friction::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp, SolveError},
    steady::{SteadyConfig, solve},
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

fn run(first: f64, second: f64) -> Result<(), SolveError> {
    let n: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0}
        ],
        "edges": [
            station("s1"), station("s2"),
            {"kind":"pipe","id":"pipe","from":"b","to":"c","length_m":20000.0,"diameter_m":0.4,"roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 3e6},
        "mass_injection_kg_s": {"c": -1.0},
        "stations": {"s1": service(first), "s2": service(second)}
    }))
    .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..ModelOptions::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    solve(&n, &c, &config, None, stamp).map(|_| ())
}

#[test]
fn parallel_stations_with_one_pressure_setpoint_are_reported_as_ill_posed() {
    let error = run(4e6, 4e6).unwrap_err();
    let SolveError::IllPosed {
        reason, objects, ..
    } = error
    else {
        panic!("expected an ill-posed status, got {error}")
    };
    assert_eq!(objects, ["s1", "s2"]);
    assert!(reason.contains("flow sharing is indeterminate"), "{reason}");
}

#[test]
fn parallel_stations_with_different_setpoints_are_not_named_as_indeterminate() {
    // Two different discharge setpoints on one node cannot both hold: the failure is not
    // reported as a flow-sharing ambiguity.
    if let Err(SolveError::IllPosed { reason, .. }) = run(4e6, 4.5e6) {
        assert!(!reason.contains("flow sharing is indeterminate"), "{reason}");
    }
}
