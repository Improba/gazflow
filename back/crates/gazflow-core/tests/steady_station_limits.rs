//! Steady proof of the station limits (design sheet 10, case C4): an in-service station holds
//! its mass-flow setpoint until the maximum outlet pressure binds, then holds that limit.
//! Expected values are recomputed here from the closed forms of the sheet.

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

const R_S: f64 = 500.0;
const CP: f64 = 1750.0;
const T: f64 = 300.0;
const LAMBDA: f64 = 0.02;
const PIPE_LENGTH_M: f64 = 10_000.0;
const PIPE_DIAMETER_M: f64 = 0.5;
const SUCTION_PA: f64 = 30e5;
const OUTLET_MAX_PA: f64 = 45e5;
const FLOW_SETPOINT: f64 = 40.0;
const VOLUME_M3: f64 = 0.5;
const EFFICIENCY: f64 = 0.8;

fn station(id: &str, from: &str, to: &str) -> Value {
    json!({
        "kind": "compressor_station", "id": id, "from": from, "to": to,
        "limits": {"internal_bypass_required": false, "outlet_max_pressure_pa_abs": OUTLET_MAX_PA},
        "equipment": {
            "compressors": [{
                "kind": "piston", "id": "unit", "drive_id": "drive",
                "speed_bounds_per_s": {"min": 0.5, "max": 8.0},
                "operating_volume_m3": VOLUME_M3, "max_torque_nm": 1e7,
                "max_compression_ratio": 4.0, "adiabatic_efficiency": EFFICIENCY
            }],
            // Capacity in kW: 10 MW, far above the 2.9 MW drawn.
            "drives": [{
                "kind": "electric_motor", "id": "drive",
                "max_power_coefficients": [1e4,0,0], "max_power_measurements": [],
                "energy_consumption_measurements": []
            }],
            "configurations": [{
                "id": "one",
                "stages": [{"number":1, "parallel_units": [{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
            }]
        }
    })
}

fn command() -> Value {
    json!({
        "command": "in_service", "configuration_id": "one",
        "setpoint": {"quantity": "inlet_mass_flow_kg_s", "value": FLOW_SETPOINT},
        "electric_efficiency": {"drive": 1.0}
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
    let eos = IdealGas::with_specific_gas_constant(CP, R_S).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(T).unwrap());
    config.friction = Some(PipeFriction::Constant(LAMBDA));
    solve(network, conditions, &config, None, stamp)
}

fn run(p_c: f64) -> Solution<SteadyResult> {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0}
        ],
        "edges": [
            station("s", "a", "b"),
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":PIPE_LENGTH_M,
             "diameter_m":PIPE_DIAMETER_M,"roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": SUCTION_PA, "c": p_c},
        "mass_injection_kg_s": {},
        "stations": {"s": command()}
    }))
    .unwrap();
    solve_case(&network, &conditions).unwrap()
}

/// `K = chi lambda L / (D A^2)` of `p_b^2 - p_c^2 = K m^2`.
fn pipe_constant() -> f64 {
    let chi = R_S * T;
    let area = std::f64::consts::PI * PIPE_DIAMETER_M.powi(2) / 4.0;
    chi * LAMBDA * PIPE_LENGTH_M / (PIPE_DIAMETER_M * area * area)
}

/// Shaft power `m H / eta`, `H = chi (r^e - 1) / e`, `r = p_out / p_in`.
fn shaft_power(m: f64, p_out: f64) -> f64 {
    let chi = R_S * T;
    // e = (kappa - 1) / kappa = R_s / c_p = 2/7.
    let e = R_S / CP;
    m * chi * ((p_out / SUCTION_PA).powf(e) - 1.0) / e / EFFICIENCY
}

fn assert_relative(actual: f64, expected: f64, tolerance: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs(),
        "{label}: {actual} against {expected}"
    );
}

fn check(
    solution: &Solution<SteadyResult>,
    equation: StationEquation,
    m: f64,
    p_b: f64,
    label: &str,
) {
    let data = solution.values();
    let report = &data.compressor_stations["s"];
    assert_eq!(report.mode, StationMode::Compression, "{label}");
    assert_eq!(report.active_equation, equation, "{label}");
    assert_relative(data.mass_flow_kg_s["s"], m, 1e-6, &format!("{label} flow"));
    assert_relative(report.m_in_kg_s, m, 1e-6, &format!("{label} inlet flow"));
    assert!(
        (data.pressure_pa_abs["b"] - p_b).abs() <= 1.0,
        "{label}: p_b {} against {p_b}",
        data.pressure_pa_abs["b"]
    );
    // rho_1 = p_a / chi = 20 kg/m3 and m = rho_1 V n.
    let speed = m / (SUCTION_PA / (R_S * T) * VOLUME_M3);
    let point = &report.machines[0];
    assert_relative(point.speed_per_s, speed, 1e-6, &format!("{label} speed"));
    assert_relative(
        point.shaft_power_w,
        shaft_power(m, p_b),
        1e-6,
        &format!("{label} power"),
    );
}

#[test]
fn flow_setpoint_then_maximum_outlet_pressure_regime_c4() {
    let k = pipe_constant();

    // 40 bar at c: the setpoint of 40 kg/s binds and the outlet stays under its limit.
    let p_c = 40e5;
    let p_b = (p_c * p_c + k * FLOW_SETPOINT * FLOW_SETPOINT).sqrt();
    assert!(p_b < OUTLET_MAX_PA);
    let first = run(p_c);
    check(&first, StationEquation::Setpoint, FLOW_SETPOINT, p_b, "40 bar");

    // 43.5 bar at c: holding 40 kg/s would need more than 45 bar, the limit binds.
    let p_c = 43.5e5;
    assert!((OUTLET_MAX_PA.powi(2) - p_c * p_c) / k < FLOW_SETPOINT * FLOW_SETPOINT);
    let m = ((OUTLET_MAX_PA.powi(2) - p_c * p_c) / k).sqrt();
    let second = run(p_c);
    check(&second, StationEquation::MaximumOutletPressure, m, OUTLET_MAX_PA, "43.5 bar");

    // Back to 40 bar: the setpoint is recovered with the same values as the first run.
    let back = run(40e5);
    check(&back, StationEquation::Setpoint, FLOW_SETPOINT, p_b, "back to 40 bar");
}
