//! Common transient acceptance of the controlled devices (`docs/science/model/10-organes-pilotes.md`,
//! cases C5 and C6 for the regulator of C1).
//!
//! Setup of C1: `s` (imposed, variable) - pipe - `a` - regulator `r` (flow setpoint 50 kg/s, minimum
//! inlet pressure 50 bar) - `b` (imposed, 30 bar). The reference acceptance mode is the imposed step
//! (60 s); the adaptive variant is not covered: it ends in `IllPosed` at 0 s (slope break of the ramp), at
//! 500 m (error 1.92) as at 250 m (error 1.05), see `docs/science/limitations.md`.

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
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientSeries,
        TransientState, Transition, counted_change, initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::json;
use std::f64::consts::FRAC_PI_4;

const BAR: f64 = 1e5;
const LENGTH: f64 = 10_000.0;
const DIAMETER: f64 = 0.5;
const LAMBDA: f64 = 0.02;
const CHI: f64 = 500.0 * 300.0;
const P_MIN: f64 = 50.0 * BAR;
const FLOW_SET: f64 = 50.0;

/// `K = chi lambda L / (D A^2)` of the sheet, recomputed from the formula.
fn k() -> f64 {
    let area = FRAC_PI_4 * DIAMETER * DIAMETER;
    CHI * LAMBDA * LENGTH / (DIAMETER * area * area)
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},
                 {"id":"a","kind":"interior","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"sa","from":"s","to":"a","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0001},
                 {"kind":"regulator","id":"r","from":"a","to":"b",
                  "limits":{"internal_bypass_required":false}}]
    }))
    .unwrap()
}

fn conditions(p_s: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"s":p_s,"b":30.0 * BAR},
        "regulation":{"r":{"command":"in_service","flow_setpoint_kg_s":FLOW_SET,
                           "min_inlet_pressure_pa_abs":P_MIN}}
    }))
    .unwrap()
}

fn stamp(solver: SolverOptions) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver,
        Fingerprint::from_bytes(b"controlled devices fixture"),
        Fingerprint::from_bytes(b"controlled devices conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn imposed_step() -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn run_with(
    profile: &[(f64, f64)],
    max_cell_length_m: f64,
    step_control: StepControl,
) -> (TransientSeries, TransientState) {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(LAMBDA));
    hydraulic.max_cell_length_m = Some(max_cell_length_m);
    let config = TransientConfig::new(hydraulic);
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control,
        ..Default::default()
    };
    let first = conditions(profile[0].1);
    let steady = solve(&n, &first, &config.hydraulic, None, stamp(SolverOptions::default())).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let knots = profile
        .iter()
        .enumerate()
        .map(|(i, &(time_s, p_s))| BoundaryKnot {
            time_s,
            conditions: conditions(p_s),
            transition: if i == 0 { Transition::Hold } else { Transition::Linear },
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let end = profile.last().unwrap().0;
    let series = simulate(&n, &schedule, &config, &initial, end, stamp(solver)).unwrap();
    (series, initial)
}

fn sample_at(series: &TransientSeries, time_s: f64) -> &TimedSample {
    series
        .samples
        .iter()
        .find(|s| (s.time_s - time_s).abs() < 1e-6)
        .unwrap_or_else(|| panic!("no accepted sample at {time_s} s"))
}

fn regulator_mode(sample: &TimedSample) -> RegulatorMode {
    match sample.values.state.modes.as_ref().unwrap().elements["r"] {
        ActiveMode::Regulator(mode) => mode,
        other => panic!("unexpected mode {other:?}"),
    }
}

/// Switch point of the sheet: `p_s* = sqrt(p_min^2 + K 50^2)`.
fn switch_pressure() -> f64 {
    (P_MIN * P_MIN + k() * FLOW_SET * FLOW_SET).sqrt()
}

/// C5 profile: 60 bar held, ramp to 52 bar at 3 600 s, held to 7 200 s, ramp back to 60 bar at
/// 10 800 s, held to 14 400 s.
const C5_PROFILE: [(f64, f64); 5] = [
    (0.0, 60.0 * BAR),
    (3_600.0, 52.0 * BAR),
    (7_200.0, 52.0 * BAR),
    (10_800.0, 60.0 * BAR),
    (14_400.0, 60.0 * BAR),
];

/// Checks the C1 values at 7 200 s and 14 400 s and the two counted changes.
fn check_round_trip(series: &TransientSeries, initial: &TransientState) {
    let k = k();
    let (high, low) = (60.0 * BAR, 52.0 * BAR);

    // Sheet values of C1, recomputed from the formulas.
    let p_a_high = (high * high - k * FLOW_SET * FLOW_SET).sqrt();
    let flow_low = ((low * low - P_MIN * P_MIN) / k).sqrt();
    assert!((p_a_high - 5_666_503.909).abs() < 1e-2, "sheet value, {p_a_high}");
    assert!((flow_low - 36.205_066).abs() < 1e-6, "sheet value, {flow_low}");

    // 7 200 s: pressure branch, the flow comes from the pressure condition (1e-8 relative as in
    // `regulator_limits.rs`; measured 2e-12). 14 400 s: back at the flow cap.
    for (time_s, flow, p_a, flow_tolerance) in [
        (7_200.0, flow_low, P_MIN, 1e-8 * flow_low),
        (14_400.0, FLOW_SET, p_a_high, 1e-9),
    ] {
        let state = &sample_at(series, time_s).values.state;
        let measured = state.element_inlet_flow_kg_s["r"];
        eprintln!("C5 regulator flow gap at {time_s} s: {:e} kg/s", (measured - flow).abs());
        assert!(
            (measured - flow).abs() <= flow_tolerance,
            "flow at {time_s} s: {measured} vs {flow}"
        );
        assert!(
            (state.pressure_pa_abs["a"] - p_a).abs() <= 1.0,
            "p_a at {time_s} s: {} vs {p_a}",
            state.pressure_pa_abs["a"]
        );
    }
    assert_eq!(
        regulator_mode(sample_at(series, 7_200.0)),
        RegulatorMode::Pressure(PressureBranch::InletMinimum)
    );
    assert!(matches!(
        regulator_mode(sample_at(series, 14_400.0)),
        RegulatorMode::FlowAtLimit(FlowLimit::Setpoint | FlowLimit::Coincident)
    ));

    // Exactly two counted changes along the accepted samples, each inside its ramp.
    let mut previous = initial.modes.clone().unwrap();
    let mut changes = Vec::new();
    for sample in &series.samples {
        let modes = sample.values.state.modes.clone().unwrap();
        if counted_change(&previous, &modes) {
            changes.push(sample.time_s);
        }
        previous = modes;
    }
    assert_eq!(changes.len(), 2, "counted changes at {changes:?}");
    assert!((0.0..=3_600.0 + 1.0).contains(&changes[0]), "{changes:?}");
    assert!((7_200.0..=10_800.0 + 1.0).contains(&changes[1]), "{changes:?}");

}

#[test]
fn c5_regulator_round_trip_in_imposed_step_mode_of_60_s() {
    let (series, initial) = run_with(&C5_PROFILE, 500.0, imposed_step());
    check_round_trip(&series, &initial);
    assert!(series.rejected_steps <= 4, "{} rejections", series.rejected_steps);
    assert!(series.step_reductions.is_empty(), "{:?}", series.step_reductions);
}

#[test]
fn c6_holding_the_switch_point_does_not_reject_steps_repeatedly() {
    let p_star = switch_pressure();
    assert!((p_star - 5_375_010.089).abs() < 1e-2, "sheet value, {p_star}");
    let (boundary, _) = run_with(&[(0.0, p_star), (7_200.0, p_star)], 500.0, imposed_step());
    let (reference, _) = run_with(&[(0.0, 60.0 * BAR), (7_200.0, 60.0 * BAR)], 500.0, imposed_step());
    assert!(boundary.rejected_steps <= 1, "{} rejections", boundary.rejected_steps);
    let (held, free) = (boundary.samples.len() as f64, reference.samples.len() as f64);
    assert!(held <= 1.1 * free, "{held} accepted steps against {free}");
    let last = boundary.samples.last().unwrap();
    let flow = last.values.state.element_inlet_flow_kg_s["r"];
    eprintln!("C6 flow gap: {:e} kg/s", (flow - FLOW_SET).abs());
    // Held stationary point: 1e-8 relative as in `regulator_limits.rs` (measured 8e-10).
    assert!((flow - FLOW_SET).abs() <= 1e-8 * FLOW_SET, "flow {flow}");
}
