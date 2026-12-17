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
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientSeries, Transition,
        counted_change, initial_state, simulate, simulate_observed,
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
    run_with(profile, 500.0, StepControl::default())
}

fn run_with(
    profile: &[(f64, f64)],
    max_cell_length_m: f64,
    step_control: StepControl,
) -> (TransientSeries, gazflow_core::transient::TransientState) {
    run_profile(
        profile,
        max_cell_length_m,
        step_control,
        profile.last().unwrap().0,
        |_| {},
        false,
    )
}

fn run_profile(
    profile: &[(f64, f64)],
    max_cell_length_m: f64,
    step_control: StepControl,
    end: f64,
    observe: impl FnMut(&TimedSample),
    retain_only_observed: bool,
) -> (TransientSeries, gazflow_core::transient::TransientState) {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(LAMBDA));
    hydraulic.max_cell_length_m = Some(max_cell_length_m);
    let mut config = TransientConfig::new(hydraulic);
    if retain_only_observed {
        config.output_times_s = Some(Vec::new());
        config.retain_outputs_only = true;
    }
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
        .map(|(i, &(time_s, p_c))| BoundaryKnot {
            time_s,
            conditions: conditions(p_c),
            transition: if i == 0 { Transition::Hold } else { Transition::Linear },
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let series = simulate_observed(
        &n, &schedule, &config, &initial, end, stamp(solver), observe,
    ).unwrap();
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

/// C5 profile of `docs/science/model/10-organes-pilotes.md`.
const C5_PROFILE: [(f64, f64); 5] = [
    (0.0, 40.0 * BAR),
    (3_600.0, 43.0 * BAR),
    (7_200.0, 43.0 * BAR),
    (10_800.0, 40.0 * BAR),
    (14_400.0, 40.0 * BAR),
];

/// Checks the C2 values at 7 200 s and 14 400 s and the two counted mode changes; returns the
/// number of rejected steps.
fn check_c5_round_trip(
    series: &TransientSeries,
    initial: &gazflow_core::transient::TransientState,
) -> u32 {
    let p40 = 40.0 * BAR;
    let p43 = 43.0 * BAR;
    let k = k();
    // 40 bar: flow cap.
    let flow_cap = FLOW_SET;
    let b_cap = (p40 * p40 + k * flow_cap * flow_cap).sqrt();
    // 43 bar: pressure branch.
    let flow_limited = ((SET_PA * SET_PA - p43 * p43) / k).sqrt();
    for (time_s, flow, p_b) in [(7_200.0, flow_limited, SET_PA), (14_400.0, flow_cap, b_cap)] {
        let sample = sample_at(series, time_s);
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
        regulator_mode(sample_at(series, 7_200.0)),
        RegulatorMode::Pressure(PressureBranch::Regulating)
    );
    assert!(matches!(
        regulator_mode(sample_at(series, 14_400.0)),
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
    series.rejected_steps
}
#[test]
fn the_round_trip_of_c5_counts_exactly_two_changes_and_reaches_the_c2_values() {
    check_regulator_restart(StepControl::default());
}

#[test]
#[ignore = "B13 experimental estimator comparison"]
fn b13_estimators_c5_regulator() {
    use gazflow_core::options::ErrorEstimator::{Embedded, StepDoubling};

    for error_estimator in [StepDoubling, Embedded] {
        eprintln!("C5 regulator {error_estimator:?}");
        check_regulator_restart(StepControl {
            error_estimator,
            ..Default::default()
        });
    }
}

fn check_regulator_restart(control: StepControl) {
    let (series, initial) = run_with(&C5_PROFILE, 500.0, control);
    let rejected = check_c5_round_trip(&series, &initial);
    eprintln!(
        "C5 {} steps, {} rejections, {} stages",
        series.accepted_steps, rejected, series.implicit_stages
    );
    assert!(rejected <= 4, "{rejected} rejections");
    for time in [0.0, 3600.0, 7200.0, 10800.0] {
        let after = series.samples.iter().find(|sample| sample.time_s > time).unwrap();
        assert_eq!(after.integrator, Integrator::ImplicitEuler);
        assert!(after.normalized_error.is_some_and(|error| error <= 1.0));
    }
}

#[test]
fn c5_round_trip_with_the_pipe_mesh_refined_twice_in_adaptive_mode() {
    let (series, initial) = run_with(&C5_PROFILE, 250.0, StepControl::default());
    let rejected = check_c5_round_trip(&series, &initial);
    // Preserve the historical refined-mesh non-regression ceiling.
    eprintln!("C5 adaptive 250 m: {rejected} rejections");
    assert!(rejected <= 60, "{rejected}");
}

#[test]
fn c5_round_trip_in_imposed_step_mode_of_60_s() {
    let imposed = StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    };
    let (series, initial) = run_with(&C5_PROFILE, 500.0, imposed);
    let rejected = check_c5_round_trip(&series, &initial);
    assert!(rejected <= 4, "{rejected} rejections");
    assert!(series.step_reductions.is_empty(), "{:?}", series.step_reductions);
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

/// Open GasLib bypass whose flow changes sign around its lower link bound of 0 kg/s: the class
/// `OutsideEnvelope` comes and goes with the sign of the flow, the law (equal port pressures)
/// stays the same, and no step is refused for it (section 4.1 of `10-organes-pilotes.md`;
/// GasLib-4197 `compressorStation_6/7` in the all-open study).
#[test]
fn a_bypass_flow_changing_sign_at_its_link_bound_rejects_no_step() {
    use gazflow_core::elements::station::law::{StationEquation, StationMode};
    let n: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":0.0},
                 {"id":"c","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"p","from":"a","to":"b","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0},
                 {"kind":"compressor_station","id":"s","from":"b","to":"c",
                  "mass_flow_bounds_kg_s":{"min":0.0,"max":100.0},
                  "limits":{"internal_bypass_required":true},
                  "equipment":{"bypass_characteristic":"gas_lib_open_valve",
                               "compressors":[],"drives":[],"configurations":[]}}]
    }))
    .unwrap();
    let conditions = |injection: f64| -> SimulationConditions {
        serde_json::from_value(json!({
            "pressure_pa_abs":{"a":50.0 * BAR},
            "mass_injection_kg_s":{"c":injection},
            "stations":{"s":{"command":"forced_bypass"}}
        }))
        .unwrap()
    };
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(LAMBDA));
    hydraulic.max_cell_length_m = Some(500.0);
    let config = TransientConfig::new(hydraulic);
    let first = conditions(-1.0);
    let steady = solve(&n, &first, &config.hydraulic, None, stamp(SolverOptions::default())).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    // Withdrawal and injection of 1 kg/s alternate every 600 s: the flow crosses 0 in every
    // other step of 300 s.
    let knots = (0..=6)
        .map(|k| BoundaryKnot {
            time_s: 600.0 * f64::from(k),
            conditions: conditions(if k % 2 == 0 { -1.0 } else { 1.0 }),
            transition: if k == 0 { Transition::Hold } else { Transition::Linear },
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl {
            adaptive: false,
            max_seconds: 300.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let series = simulate(&n, &schedule, &config, &initial, 3_600.0, stamp(solver)).unwrap();
    assert_eq!(series.samples.last().unwrap().time_s, 3_600.0);
    let mut classes = (0, 0);
    for sample in series.samples.iter().filter(|s| s.detailed) {
        let station = &sample.values.hydraulics.compressor_stations["s"];
        assert_eq!(station.active_equation, StationEquation::BypassPressure);
        match station.mode {
            StationMode::Bypass => classes.0 += 1,
            StationMode::OutsideEnvelope => classes.1 += 1,
            other => panic!("{other:?} at {} s", sample.time_s),
        }
    }
    // Both verdicts are published: the bound is crossed in both directions.
    assert!(classes.0 >= 2 && classes.1 >= 2, "{classes:?}");
    assert_eq!(series.rejected_steps, 0, "{:?}", series.step_reductions);
    assert!(series.step_reductions.is_empty(), "{:?}", series.step_reductions);
}

/// Measure the adaptive trajectory against two meshes finer in both space and time.
/// The fixed-step trajectories use the original TR-BDF2 and its inverse-CFL checks.
#[test]
#[ignore = "diagnostic de convergence, plusieurs milliers de pas"]
fn c5_measures_the_trajectory_near_the_pressure_slope_change() {
    fn window(max_cell_length: f64, control: StepControl) -> Vec<TimedSample> {
        let mut snapshots = Vec::new();
        run_profile(
            &C5_PROFILE[..3], max_cell_length, control, 3630.0,
            |sample| {
                if sample.time_s >= 3580.0 {
                    snapshots.push(sample.clone());
                }
            },
            true,
        );
        snapshots
    }

    fn interpolate(fine: &[TimedSample], time: f64, read: impl Fn(&TimedSample) -> f64) -> f64 {
        let i = fine.partition_point(|sample| sample.time_s < time);
        let after = &fine[i];
        if after.time_s == time {
            return read(after);
        }
        let before = &fine[i - 1];
        let fraction = (time - before.time_s) / (after.time_s - before.time_s);
        read(before) + fraction * (read(after) - read(before))
    }

    fn errors(coarse: &[TimedSample], fine: &[TimedSample]) {
        let first = coarse.iter().find(|sample| sample.time_s > 3600.0).unwrap();
        let (mut dp, mut dq, mut stock) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut first_error = (0.0_f64, 0.0_f64, 0.0_f64);
        for sample in coarse.iter().filter(|sample| sample.time_s >= 3600.0) {
            let time = sample.time_s;
            let points = &sample.values.state.pipes["p"];
            let n = points.len() - 1;
            for (i, point) in points.iter().enumerate() {
                let p = interpolate(fine, time, |s| {
                    let points = &s.values.state.pipes["p"];
                    points[i * (points.len() - 1) / n].pressure_pa_abs
                });
                let ep = (point.pressure_pa_abs - p).abs();
                dp = dp.max(ep);
                if time == first.time_s {
                    first_error.0 = first_error.0.max(ep);
                }
            }
            for (i, pair) in points.windows(2).enumerate() {
                let q = interpolate(fine, time, |s| {
                    let points = &s.values.state.pipes["p"];
                    let r = (points.len() - 1) / n;
                    0.5 * (points[i * r].mass_flow_kg_s + points[(i + 1) * r].mass_flow_kg_s)
                });
                let eq = (0.5 * (pair[0].mass_flow_kg_s + pair[1].mass_flow_kg_s) - q).abs();
                dq = dq.max(eq);
                if time == first.time_s {
                    first_error.1 = first_error.1.max(eq);
                }
            }
            let m = interpolate(fine, time, |s| s.values.linepack_kg);
            let em = (sample.values.linepack_kg - m).abs();
            stock = stock.max(em);
            if time == first.time_s {
                first_error.2 = em;
            }
        }
        eprintln!(
            "premier pas à {:.9} s : {:?} ; maximum à 3600..3630 : {dp:.8} Pa, {dq:.8} kg/s, {stock:.8} kg",
            first.time_s,
            first_error
        );
    }

    let imposed = |seconds| StepControl {
        adaptive: false, min_seconds: 0.1, max_seconds: seconds, ..StepControl::default()
    };
    let adaptive = window(500.0, StepControl::default());
    let finer = window(125.0, imposed(1.0));
    let finest = window(62.5, imposed(0.5));
    eprintln!("adaptatif 500 m contre imposé 125 m / 1 s");
    errors(&adaptive, &finer);
    eprintln!("adaptatif 500 m contre imposé 62,5 m / 0,5 s");
    errors(&adaptive, &finest);
    eprintln!("imposé 125 m / 1 s contre imposé 62,5 m / 0,5 s");
    errors(&finer, &finest);
}
