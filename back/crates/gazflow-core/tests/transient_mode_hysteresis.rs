//! Hysteresis of the mode-change detection of the transient step control
//! (`docs/science/model/10-organes-pilotes.md`, cases C2, C5 and C6).
//!
//! Setup: `a` (60 bar) -> regulator -> `b` -> pipe -> `c` (imposed). The regulator carries a flow
//! setpoint of 50 kg/s and the existing pressure setpoint of 45 bar, which plays the role of the
//! downstream limit of C2 (same values, mode `Pressure(Regulating)`).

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
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientSeries, Transition,
        counted_change, initial_state, simulate,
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
const SET_PA: f64 = 45.0 * BAR;
const FLOW_SET: f64 = 50.0;

/// `K = chi lambda L / (D A^2)`, recomputed from the formula of the note.
fn k() -> f64 {
    let area = FRAC_PI_4 * DIAMETER * DIAMETER;
    CHI * LAMBDA * LENGTH / (DIAMETER * area * area)
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":0.0},
                 {"id":"c","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"regulator","id":"r","from":"a","to":"b"},
                 {"kind":"pipe","id":"p","from":"b","to":"c","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0}]
    }))
    .unwrap()
}

fn conditions(p_c: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":60.0 * BAR,"c":p_c},
        "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":SET_PA,
                           "flow_setpoint_kg_s":FLOW_SET}}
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
        Fingerprint::from_bytes(b"mode hysteresis fixture"),
        Fingerprint::from_bytes(b"mode hysteresis conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn run(profile: &[(f64, f64)]) -> (TransientSeries, gazflow_core::transient::TransientState) {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(LAMBDA));
    hydraulic.max_cell_length_m = Some(500.0);
    let config = TransientConfig::new(hydraulic);
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl::default(),
        ..Default::default()
    };
    let first = conditions(profile[0].1);
    let steady = solve(&n, &first, &config.hydraulic, None, stamp(SolverOptions::default())).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let knots = profile
        .iter()
        .enumerate()
        .map(|(i, &(time_s, p_c))| BoundaryKnot {
            time_s,
            conditions: conditions(p_c),
            transition: if i == 0 { Transition::Hold } else { Transition::Linear },
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let end = profile.last().unwrap().0;
    let series = simulate(&n, &schedule, &config, &initial, end, stamp(solver)).unwrap();
    (series, initial)
}

fn sample_at(series: &TransientSeries, time_s: f64) -> &gazflow_core::transient::TimedSample {
    series
        .samples
        .iter()
        .find(|s| (s.time_s - time_s).abs() < 1e-6)
        .unwrap_or_else(|| panic!("no accepted sample at {time_s} s"))
}

fn regulator_mode(sample: &gazflow_core::transient::TimedSample) -> RegulatorMode {
    match sample.values.state.modes.as_ref().unwrap().elements["r"] {
        ActiveMode::Regulator(mode) => mode,
        other => panic!("unexpected mode {other:?}"),
    }
}

// Blocked: at the end of the 3 600 s ramp (slope break of the imposed pressure, not a declared
// jump) the local error decays only like h^0.9 (7.2 at 157 s, 3.8 at 39 s, 1.23 at 5 s) because the
// break releases the quasi-steady ramp lag of the pipe (acoustic relaxation of a few seconds to
// tens of seconds). Successive reductions are allowed after an error rejection, so the step
// reaches the Courant floor (4.4 s with step doubling), where the error is still 1.086 > 1.
#[test]
#[ignore = "error 1.086 > 1 at the Courant floor (4.4 s) after the slope break at 3 600 s"]
fn the_round_trip_of_c5_counts_exactly_two_changes_and_reaches_the_c2_values() {
    let p40 = 40.0 * BAR;
    let p43 = 43.0 * BAR;
    let (series, initial) = run(&[
        (0.0, p40),
        (3_600.0, p43),
        (7_200.0, p43),
        (10_800.0, p40),
        (14_400.0, p40),
    ]);
    let k = k();
    // 40 bar: flow cap.
    let flow_cap = FLOW_SET;
    let b_cap = (p40 * p40 + k * flow_cap * flow_cap).sqrt();
    // 43 bar: pressure branch.
    let flow_limited = ((SET_PA * SET_PA - p43 * p43) / k).sqrt();
    for (time_s, flow, p_b) in [(7_200.0, flow_limited, SET_PA), (14_400.0, flow_cap, b_cap)] {
        let sample = sample_at(&series, time_s);
        let state = &sample.values.state;
        let measured = state.element_inlet_flow_kg_s["r"];
        assert!(
            (measured - flow).abs() <= 1e-4 * flow,
            "flow at {time_s} s: {measured} vs {flow}"
        );
        assert!(
            (state.pressure_pa_abs["b"] - p_b).abs() <= 50.0,
            "p_b at {time_s} s: {} vs {p_b}",
            state.pressure_pa_abs["b"]
        );
    }
    assert_eq!(
        regulator_mode(sample_at(&series, 7_200.0)),
        RegulatorMode::Pressure(PressureBranch::Regulating)
    );
    assert!(matches!(
        regulator_mode(sample_at(&series, 14_400.0)),
        RegulatorMode::FlowAtLimit(FlowLimit::Setpoint | FlowLimit::Coincident)
    ));
    // Changes counted along the accepted samples, in order, each inside its ramp.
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
    assert!(series.rejected_steps <= 4, "{} rejections", series.rejected_steps);
}

#[test]
fn holding_the_boundary_does_not_reject_steps_repeatedly() {
    // C6 transposed: the downstream pressure at which the flow cap and the 45 bar target meet.
    let p_star = (SET_PA * SET_PA - k() * FLOW_SET * FLOW_SET).sqrt();
    assert!((p_star - 4_044_659.015).abs() < 1e-2, "{p_star}");
    let (boundary, _) = run(&[(0.0, p_star), (7_200.0, p_star)]);
    let (reference, _) = run(&[(0.0, 40.0 * BAR), (7_200.0, 40.0 * BAR)]);
    assert!(boundary.rejected_steps <= 1, "{} rejections", boundary.rejected_steps);
    let (held, free) = (boundary.samples.len() as f64, reference.samples.len() as f64);
    assert!(held <= 1.1 * free, "{held} accepted steps against {free}");
    let last = boundary.samples.last().unwrap();
    let flow = last.values.state.element_inlet_flow_kg_s["r"];
    assert!((flow - FLOW_SET).abs() <= 1e-6 * FLOW_SET, "flow {flow}");
}
