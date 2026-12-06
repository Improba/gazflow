//! Regulator command with an upstream setpoint and active pressure limits: the school cases
//! C1 to C3 of `docs/science/model/10-organes-pilotes.md` (section 6), with closed-form values.

use gazflow_core::{
    elements::{
        active::ActiveMode,
        friction::PipeFriction,
        regulator::{FlowLimit, PressureBranch, RegulatorMode},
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

const BAR: f64 = 1e5;
const LENGTH_M: f64 = 10_000.0;
const DIAMETER_M: f64 = 0.5;
const LAMBDA: f64 = 0.02;
const SPECIFIC_GAS_CONSTANT: f64 = 500.0;
const TEMPERATURE_K: f64 = 300.0;

/// `K = χ λ L / (D A²)` of the model sheet, recomputed from the formula: `p₁² − p₂² = K ṁ²`.
fn pipe_constant() -> f64 {
    let chi = SPECIFIC_GAS_CONSTANT * TEMPERATURE_K;
    let area = std::f64::consts::PI * DIAMETER_M * DIAMETER_M / 4.0;
    chi * LAMBDA * LENGTH_M / (DIAMETER_M * area * area)
}

fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"kind":"pipe","id":id,"from":from,"to":to,"length_m":LENGTH_M,
           "diameter_m":DIAMETER_M,"roughness_m":0.0001})
}

fn node(id: &str) -> Value {
    json!({"id":id,"kind":"interior","elevation_m":0.0})
}

fn solve_case(
    network: &Network,
    conditions: &SimulationConditions,
) -> Result<Solution<SteadyResult>, SolveError> {
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..ModelOptions::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, SPECIFIC_GAS_CONSTANT).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(TEMPERATURE_K).unwrap());
    config.friction = Some(PipeFriction::Constant(LAMBDA));
    solve(network, conditions, &config, None, stamp)
}

struct Point {
    flow: f64,
    inner: f64,
    mode: ActiveMode,
}

/// C1 and C3 layout: `s` (imposed) — pipe — `a` — regulator `r` — `b` (imposed, 30 bar).
fn upstream_case(source_pa: f64, command: Value) -> Point {
    let network: Network = serde_json::from_value(json!({
        "nodes": [node("s"), node("a"), node("b")],
        "edges": [
            pipe("sa", "s", "a"),
            {"kind":"regulator","id":"r","from":"a","to":"b",
             "limits":{"internal_bypass_required":false}}
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"s": source_pa, "b": 30.0 * BAR},
        "regulation": {"r": command}
    }))
    .unwrap();
    let solution = solve_case(&network, &conditions).unwrap();
    let data = solution.values();
    Point {
        flow: data.mass_flow_kg_s["r"],
        inner: data.pressure_pa_abs["a"],
        mode: data.element_modes["r"],
    }
}

/// C2 layout: `a` (imposed, 60 bar) — regulator `r` — `b` — pipe — `c` (imposed).
fn downstream_case(outlet_pa: f64, command: Value) -> Point {
    let network: Network = serde_json::from_value(json!({
        "nodes": [node("a"), node("b"), node("c")],
        "edges": [
            {"kind":"regulator","id":"r","from":"a","to":"b",
             "limits":{"internal_bypass_required":false}},
            pipe("bc", "b", "c")
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 60.0 * BAR, "c": outlet_pa},
        "regulation": {"r": command}
    }))
    .unwrap();
    let solution = solve_case(&network, &conditions).unwrap();
    let data = solution.values();
    Point {
        flow: data.mass_flow_kg_s["r"],
        inner: data.pressure_pa_abs["b"],
        mode: data.element_modes["r"],
    }
}

fn expect(label: &str, point: &Point, flow: f64, inner: f64, mode: RegulatorMode) {
    // At the cap the flow is the declared one: 1e-9 kg/s. Whenever a pressure condition takes
    // part (pressure branch or switch point), the flow is solved from it: 1e-8 relative (measured gap 3.4e-9 kg/s on 50 kg/s, 7e-11).
    let flow_tolerance = match mode {
        RegulatorMode::FlowAtLimit(_) => 1e-9,
        _ => 1e-8 * flow,
    };
    assert!(
        (point.flow - flow).abs() <= flow_tolerance,
        "{label}: flow {} expected {flow}",
        point.flow
    );
    assert!(
        (point.inner - inner).abs() <= 1.0,
        "{label}: pressure {} expected {inner}",
        point.inner
    );
    assert_eq!(point.mode, ActiveMode::Regulator(mode), "{label}");
}

#[test]
fn c1_flow_setpoint_then_minimum_inlet_pressure() {
    let k = pipe_constant();
    let p_min = 50.0 * BAR;
    let command = json!({"command":"in_service","flow_setpoint_kg_s":50.0,
                         "min_inlet_pressure_pa_abs":p_min});

    // 60 bar: the flow setpoint is met and the inlet stays above its minimum.
    let high = 60.0 * BAR;
    let p_a = (high * high - k * 50.0 * 50.0).sqrt();
    assert!((p_a - 5_666_503.909).abs() < 1e-2, "sheet value, {p_a}");
    let point = upstream_case(high, command.clone());
    expect("60 bar", &point, 50.0, p_a, RegulatorMode::FlowAtLimit(FlowLimit::Setpoint));

    // 52 bar: the minimum inlet pressure limits the flow.
    let low = 52.0 * BAR;
    let flow = ((low * low - p_min * p_min) / k).sqrt();
    assert!((flow - 36.205_066).abs() < 1e-6, "sheet value, {flow}");
    let point = upstream_case(low, command.clone());
    expect(
        "52 bar",
        &point,
        flow,
        p_min,
        RegulatorMode::Pressure(PressureBranch::InletMinimum),
    );

    // Switch point: both hold, the limit is reported together with the flow cap.
    let switch = (p_min * p_min + k * 50.0 * 50.0).sqrt();
    assert!((switch - 5_375_010.089).abs() < 1e-2, "sheet value, {switch}");
    let point = upstream_case(switch, command);
    expect(
        "switch",
        &point,
        50.0,
        p_min,
        RegulatorMode::FlowPressureBoundary(FlowLimit::Setpoint, PressureBranch::InletMinimum),
    );
}

#[test]
fn c2_flow_setpoint_then_maximum_outlet_pressure() {
    let k = pipe_constant();
    let p_max = 45.0 * BAR;
    let limit = json!({"command":"in_service","flow_setpoint_kg_s":50.0,
                       "max_outlet_pressure_pa_abs":p_max});

    let low = 40.0 * BAR;
    let p_b = (low * low + k * 50.0 * 50.0).sqrt();
    assert!((p_b - 4_459_902.852).abs() < 1e-2, "sheet value, {p_b}");
    let point = downstream_case(low, limit.clone());
    expect("40 bar", &point, 50.0, p_b, RegulatorMode::FlowAtLimit(FlowLimit::Setpoint));

    let high = 43.0 * BAR;
    let flow = ((p_max * p_max - high * high) / k).sqrt();
    assert!((flow - 33.628_740).abs() < 1e-6, "sheet value, {flow}");
    let point = downstream_case(high, limit.clone());
    expect(
        "43 bar",
        &point,
        flow,
        p_max,
        RegulatorMode::Pressure(PressureBranch::OutletMaximum),
    );

    let switch = (p_max * p_max - k * 50.0 * 50.0).sqrt();
    assert!((switch - 4_044_659.015).abs() < 1e-2, "sheet value, {switch}");
    let point = downstream_case(switch, limit);
    expect(
        "switch",
        &point,
        50.0,
        p_max,
        RegulatorMode::FlowPressureBoundary(FlowLimit::Setpoint, PressureBranch::OutletMaximum),
    );
}

/// The existing downstream setpoint gives the same flows and pressures as the new limit.
#[test]
fn c2_with_the_existing_pressure_setpoint_is_unchanged() {
    let k = pipe_constant();
    let p_max = 45.0 * BAR;
    let setpoint = json!({"command":"in_service","flow_setpoint_kg_s":50.0,
                          "pressure_setpoint_pa_abs":p_max});

    let low = 40.0 * BAR;
    let p_b = (low * low + k * 50.0 * 50.0).sqrt();
    let point = downstream_case(low, setpoint.clone());
    expect("40 bar", &point, 50.0, p_b, RegulatorMode::FlowAtLimit(FlowLimit::Setpoint));

    let high = 43.0 * BAR;
    let flow = ((p_max * p_max - high * high) / k).sqrt();
    let point = downstream_case(high, setpoint);
    expect(
        "43 bar",
        &point,
        flow,
        p_max,
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
}

#[test]
fn c3_inlet_pressure_setpoint_alone_then_closed() {
    let k = pipe_constant();
    let command = json!({"command":"in_service","inlet_pressure_setpoint_pa_abs":55.0 * BAR});

    let source = 60.0 * BAR;
    let flow = ((source * source - (55.0 * BAR).powi(2)) / k).sqrt();
    assert!((flow - 60.783_848).abs() < 1e-6, "sheet value, {flow}");
    let point = upstream_case(source, command.clone());
    expect(
        "60 bar",
        &point,
        flow,
        55.0 * BAR,
        RegulatorMode::Pressure(PressureBranch::InletSetpoint),
    );

    // 54 bar: no positive flow can keep 55 bar upstream, the regulator closes.
    let point = upstream_case(54.0 * BAR, command);
    assert!(point.flow.abs() <= 1e-9, "closed flow {}", point.flow);
    assert!((point.inner - 54.0 * BAR).abs() <= 1.0, "closed {}", point.inner);
    assert_eq!(point.mode, ActiveMode::Regulator(RegulatorMode::AutomaticClosed));
}

#[test]
fn the_new_fields_roundtrip_and_are_absent_by_default() {
    let source = json!({"regulation":{"r":{"command":"in_service",
        "inlet_pressure_setpoint_pa_abs":5500000.0,
        "min_inlet_pressure_pa_abs":5000000.0,
        "max_outlet_pressure_pa_abs":4500000.0,
        "droop_pa_per_kg_s":0.0}}});
    let conditions: SimulationConditions = serde_json::from_value(source.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(&conditions).unwrap()["regulation"],
        source["regulation"]
    );

    let plain = json!({"regulation":{"r":{"command":"in_service","flow_setpoint_kg_s":5.0,
        "droop_pa_per_kg_s":0.0}}});
    let conditions: SimulationConditions = serde_json::from_value(plain.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(&conditions).unwrap()["regulation"],
        plain["regulation"]
    );
}
