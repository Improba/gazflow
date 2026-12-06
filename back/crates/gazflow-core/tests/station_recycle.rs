//! Network-level and transient recycling of a station (lot 3C of the Simone parity plan;
//! case C7 of `10-organes-pilotes.md`). The anti-surge recycle is algebraic at each stage, so
//! the transient identity `q_r = max(0, m_min - m_net)` must hold at every accepted sample.

use gazflow_core::{
    elements::{
        friction::PipeFriction,
        station::law::{StationMode, StationReport},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::json;

const BAR: f64 = 1e5;
const CHI: f64 = 500.0 * 300.0;
/// `e = (kappa - 1) / kappa` for `c_p = 1750`, `R_s = 500`.
const E: f64 = 2.0 / 7.0;
const VOLUME_M3: f64 = 0.1;
const MIN_SPEED_PER_S: f64 = 1.0;
/// `rho = p / chi` at 30 bar and 300 K.
const SUCTION_DENSITY: f64 = 20.0;
const EFFICIENCY: f64 = 0.8;

fn setpoint_pa() -> f64 {
    30.0 * BAR * 1.1_f64.powf(3.5)
}

/// Specific work of the stage, `H = chi (r^e - 1) / e`, `r = p_b / p_a`.
fn head() -> f64 {
    CHI * ((setpoint_pa() / (30.0 * BAR)).powf(E) - 1.0) / E
}

/// Minimum machine flow, `rho_1 V n_min`.
fn minimum_flow() -> f64 {
    SUCTION_DENSITY * VOLUME_M3 * MIN_SPEED_PER_S
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"interior","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"compressor_station","id":"station","from":"a","to":"b",
             "gas_cooler_existing": true,
             "limits": {"internal_bypass_required": false},
             "equipment": {
                "recycle_installed": true,
                "compressors": [{
                    "kind":"piston","id":"unit","drive_id":"drive",
                    "speed_bounds_per_s":{"min":MIN_SPEED_PER_S,"max":8.0},
                    "operating_volume_m3":VOLUME_M3,"max_torque_nm":1e7,
                    "max_compression_ratio":4.0,"adiabatic_efficiency":EFFICIENCY
                }],
                "drives": [{
                    "kind":"electric_motor","id":"drive",
                    "max_power_coefficients":[1e4,0,0],
                    "max_power_measurements":[],"energy_consumption_measurements":[]
                }],
                "configurations": [{
                    "id":"one",
                    "stages":[{"number":1,"parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
                }]
             }},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":1000.0,
             "diameter_m":0.5,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

fn conditions(withdrawal_kg_s: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 30.0 * BAR},
        "mass_injection_kg_s": {"c": -withdrawal_kg_s},
        "stations": {"station": {
            "command":"in_service","configuration_id":"one",
            "setpoint":{"quantity":"outlet_pressure_pa_abs","value":setpoint_pa()},
            "electric_efficiency":{"drive":1.0},
            "cooler_setpoint_k":300.0
        }}
    }))
    .unwrap()
}

fn stamp(
    n: &Network,
    c: &SimulationConditions,
    integrator: Integrator,
    step_control: StepControl,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        SolverOptions { integrator, step_control, ..Default::default() },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs()
}

/// Checks the recycle law on one report against the independent expectation from the net flow.
fn check_report(report: &StationReport, label: &str) {
    let net = report.m_in_kg_s;
    let expected_recycle = (minimum_flow() - net).max(0.0);
    assert!(
        (report.recycle_kg_s - expected_recycle).abs() <= 1e-6,
        "{label}: q_r {} != {expected_recycle} (net {net})",
        report.recycle_kg_s
    );
    let machine = net + expected_recycle;
    assert!(
        relative(report.machines[0].mass_flow_kg_s, machine) <= 1e-6,
        "{label}: machine flow {} != {machine}",
        report.machines[0].mass_flow_kg_s
    );
    // The shaft power also proves the suction temperature: H scales with chi = R_s T.
    let power = machine * head() / EFFICIENCY;
    assert!(
        relative(report.drives[0].shaft_power_w, power) <= 1e-6,
        "{label}: power {} != {power}",
        report.drives[0].shaft_power_w
    );
    let mode = if expected_recycle > 1e-6 { StationMode::Recycling } else { StationMode::Compression };
    assert_eq!(report.mode, mode, "{label}");
}

fn steady_report(withdrawal_kg_s: f64) -> (StationReport, f64) {
    let n = network();
    let c = conditions(withdrawal_kg_s);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    let solution = solve(
        &n,
        &c,
        &config,
        None,
        stamp(&n, &c, Integrator::ImplicitEuler, StepControl::default()),
    )
    .unwrap();
    let data = solution.values();
    (data.compressor_stations["station"].clone(), data.pressure_pa_abs["b"])
}

#[test]
fn c7_steady_compression_above_the_minimum_machine_flow() {
    // Independent values of the fiche: H = chi 0.1 / e = 52 500 J/kg, p* = 4 187 893.731 Pa.
    assert!((head() - 52_500.0).abs() <= 1e-6 * 52_500.0, "{}", head());
    assert!((setpoint_pa() - 4_187_893.731).abs() <= 1.0, "{}", setpoint_pa());
    let (report, p_b) = steady_report(3.0);
    assert_eq!(report.mode, StationMode::Compression);
    assert!(report.recycle_kg_s.abs() <= 1e-9, "{}", report.recycle_kg_s);
    assert!(relative(report.machines[0].mass_flow_kg_s, 3.0) <= 1e-6);
    assert!(
        relative(report.drives[0].shaft_power_w, 196_875.0) <= 1e-6,
        "{}",
        report.drives[0].shaft_power_w
    );
    assert!((p_b - setpoint_pa()).abs() <= 1.0, "{p_b}");
    check_report(&report, "q = 3");
}

#[test]
fn c7_steady_recycling_below_the_minimum_machine_flow() {
    let (report, p_b) = steady_report(1.0);
    assert_eq!(report.mode, StationMode::Recycling);
    assert!(relative(report.m_in_kg_s, 1.0) <= 1e-6, "{}", report.m_in_kg_s);
    assert!(relative(report.recycle_kg_s, 1.0) <= 1e-6, "{}", report.recycle_kg_s);
    assert!(relative(report.machines[0].mass_flow_kg_s, 2.0) <= 1e-6);
    assert!(
        relative(report.drives[0].shaft_power_w, 131_250.0) <= 1e-6,
        "{}",
        report.drives[0].shaft_power_w
    );
    assert!((p_b - setpoint_pa()).abs() <= 1.0, "{p_b}");
    check_report(&report, "q = 1");
}

/// Ramp of the withdrawal 3 -> 1 -> 3 kg/s. The reference acceptance mode is the imposed step
/// (a mode switch inside a ramp is expensive in adaptive mode, see `limitations.md`).
fn recycle_follows_the_ramp(step_control: StepControl) -> u32 {
    let n = network();
    let high = conditions(3.0);
    let low = conditions(1.0);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.0);
    let config = TransientConfig::new(hydraulic);
    let stationary = solve(
        &n,
        &high,
        &config.hydraulic,
        None,
        stamp(&n, &high, Integrator::ImplicitEuler, step_control),
    )
    .unwrap();
    let initial = initial_state(&n, &config, &stationary).unwrap();
    let knot = |time_s: f64, conditions: &SimulationConditions, transition| BoundaryKnot {
        time_s,
        conditions: conditions.clone(),
        transition,
    };
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &high, Transition::Hold),
        knot(3_600.0, &low, Transition::Linear),
        knot(7_200.0, &low, Transition::Linear),
        knot(10_800.0, &high, Transition::Linear),
        knot(14_400.0, &high, Transition::Linear),
    ])
    .unwrap();
    let series = simulate(
        &n,
        &schedule,
        &config,
        &initial,
        14_400.0,
        stamp(&n, &high, Integrator::TrBdf2, step_control),
    )
    .unwrap();
    assert_eq!(series.samples.last().unwrap().time_s, 14_400.0);
    let mut modes: Vec<StationMode> = Vec::new();
    for sample in &series.samples {
        let report = &sample.values.hydraulics.compressor_stations["station"];
        check_report(report, &format!("t = {} s", sample.time_s));
        if modes.last() != Some(&report.mode) {
            modes.push(report.mode);
        }
    }
    assert_eq!(
        modes,
        vec![StationMode::Compression, StationMode::Recycling, StationMode::Compression]
    );
    series.rejected_steps
}

#[test]
fn c7_transient_recycle_follows_the_net_flow_in_imposed_step_mode_of_60_s() {
    let imposed = StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    };
    let rejected = recycle_follows_the_ramp(imposed);
    eprintln!("imposed 60 s: {rejected} rejections");
}

#[test]
fn c7_transient_recycle_follows_the_net_flow_in_adaptive_mode() {
    let rejected = recycle_follows_the_ramp(StepControl { adaptive: true, ..Default::default() });
    eprintln!("adaptive: {rejected} rejections");
}
