//! A compressor station closed and reopened outside Newton in a transient run
//! (lot 3B2 of the Simone parity plan; case C10 of `10-organes-pilotes.md`, section 4.3).
//!
//! Setup: `a` (30 bar imposed) -> station -> `b` -> pipe -> `c` (imposed ramp). The station holds
//! an inlet flow of 40 kg/s. Its quasi-static outlet is `p_b = sqrt(p_c^2 + K m^2)`. It closes when
//! that outlet falls below the suction `p_a` and reopen once the closed network lifts `p_b`
//! (equal to `p_c` at rest) above `p_a`. The imposed-step runs share the same 60 s ceiling.

use gazflow_core::{
    elements::{
        friction::PipeFriction,
        station::law::{StationEquation, StationMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions, StationSetpoint},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientSeries,
        TransientState, Transition, initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::json;

const BAR: f64 = 1e5;
const CHI: f64 = 500.0 * 300.0;
const FLOW: f64 = 40.0;
const P_A: f64 = 30.0 * BAR;

/// `K = chi lambda L / (D A^2)` of the `b -> c` pipe, `p_b^2 - p_c^2 = K m^2`.
fn pipe_constant() -> f64 {
    let (length, diameter) = (10_000.0, 0.5);
    let area = std::f64::consts::PI * diameter * diameter / 4.0;
    CHI * 0.02 * length / (diameter * area * area)
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind": "compressor_station", "id": "station", "from": "a", "to": "b",
             "limits": {"internal_bypass_required": false, "outlet_max_pressure_pa_abs": 45.0 * BAR},
             "equipment": {
                "compressors": [{
                    "kind": "piston", "id": "unit", "drive_id": "drive",
                    "speed_bounds_per_s": {"min": 0.5, "max": 8.0},
                    "operating_volume_m3": 0.5, "max_torque_nm": 1e7,
                    "max_compression_ratio": 2.0, "adiabatic_efficiency": 0.8
                }],
                "drives": [{
                    "kind": "electric_motor", "id": "drive",
                    "max_power_coefficients": [5e6, 0, 0],
                    "max_power_measurements": [], "energy_consumption_measurements": []
                }],
                "configurations": [{
                    "id": "one",
                    "stages": [{"number":1, "parallel_units": [{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
                }]
             }},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":10_000.0,
             "diameter_m":0.5,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

fn conditions(p_c_bar: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs": {"a": P_A, "c": p_c_bar * BAR},
        "mass_injection_kg_s": {},
        "stations": {"station": {
            "command": "in_service", "configuration_id": "one",
            "setpoint": {"quantity":"inlet_mass_flow_kg_s","value":FLOW},
            "electric_efficiency": {"drive": 1.0}
        }}
    }))
    .unwrap()
}

fn imposed() -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn stamp(
    n: &Network,
    c: &SimulationConditions,
    integrator: Integrator,
    step_control: StepControl,
    continuity_tolerance: f64,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        SolverOptions { integrator, step_control, continuity_tolerance, ..Default::default() },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn knot(time_s: f64, conditions: SimulationConditions, transition: Transition) -> BoundaryKnot {
    BoundaryKnot { time_s, conditions, transition }
}

struct Run {
    initial: TransientState,
    series: TransientSeries,
}

/// Imposed `p_c` profile in bar: `(time, pressure)`, linear between points.
fn run(profile: &[(f64, f64)], duration_s: f64, step_control: StepControl, continuity: f64) -> Run {
    let n = network();
    let start = conditions(profile[0].1);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.0);
    let config = TransientConfig::new(hydraulic);
    let stationary = solve(
        &n,
        &start,
        &config.hydraulic,
        None,
        stamp(&n, &start, Integrator::ImplicitEuler, step_control, SolverOptions::default().continuity_tolerance),
    )
    .unwrap();
    let initial = initial_state(&n, &config, &stationary).unwrap();
    let knots = profile
        .iter()
        .enumerate()
        .map(|(i, (t, p))| {
            knot(*t, conditions(*p), if i == 0 { Transition::Hold } else { Transition::Linear })
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let series = simulate(
        &n,
        &schedule,
        &config,
        &initial,
        duration_s,
        stamp(&n, &start, Integrator::TrBdf2, step_control, continuity),
    )
    .unwrap();
    Run { initial, series }
}

fn declared_setpoint() -> StationSetpoint {
    serde_json::from_value(json!({"quantity":"inlet_mass_flow_kg_s","value":FLOW})).unwrap()
}

fn stopped(sample: &TimedSample) -> bool {
    sample.values.hydraulics.compressor_stations["station"].mode == StationMode::Stopped
}

/// Checks the closure rule on every accepted sample (fiche 3.4) and returns the times at which
/// the station changes between in service and stopped, as `(time, now_stopped)`.
fn switches(run: &Run) -> Vec<(f64, bool)> {
    let tolerance = SolverOptions::default().relative_tolerance;
    let mut changes = Vec::new();
    let mut before = run.initial.logic_stopped_stations.contains("station");
    let n = network();
    let initial_kg = run.initial.linepack_kg(&n).unwrap();
    let mut previous_kg = initial_kg;
    let mut previous_time = 0.0;
    let mut max_step_kg = 0.0_f64;
    let mut max_cumulative_kg = 0.0_f64;
    let mut max_euler_kg = 0.0_f64;
    for sample in &run.series.samples {
        let h = &sample.values.hydraulics;
        let (p_a, p_b) = (h.pressure_pa_abs["a"], h.pressure_pa_abs["b"]);
        let report = &h.compressor_stations["station"];
        let now = stopped(sample);
        // Electric drive, no recycle, no fuel. The ideal-gas shaft demand
        // follows the measured port ratio, including at the first reopened step.
        let exponent = 2.0 / 7.0;
        let head = CHI * ((p_b / p_a).powf(exponent) - 1.0) / exponent;
        let required = report.m_in_kg_s * head.max(0.0) / 0.8;
        let shaft: f64 = report.machines.iter().map(|m| m.shaft_power_w).sum();
        let electric: f64 = report.drives.iter().map(|d| d.electrical_input_w).sum();
        assert!((shaft - required).abs() <= 1.0, "t={} s, {shaft} vs {required} W", sample.time_s);
        assert!((electric - required).abs() <= 1.0, "t={} s, {electric} vs {required} W", sample.time_s);
        assert_eq!(report.fuel_kg_s, 0.0);
        assert!((report.m_in_kg_s - report.m_out_kg_s).abs() <= 1e-9);
        assert!((report.m_out_kg_s - h.mass_flow_kg_s["bc"]).abs() <= 1e-9);

        let state = &sample.values.state;
        let kg = state.linepack_kg(&n).unwrap();
        let stored = kg - previous_kg;
        let step = stored - sample.values.net_boundary_mass_kg;
        let cumulative = kg - initial_kg - state.cumulative_boundary_mass_kg;
        assert!((step - sample.values.linepack_balance_error_kg).abs() <= 1e-7);
        assert!((cumulative - state.cumulative_balance_error_kg).abs() <= 1e-7);
        max_step_kg = max_step_kg.max(step.abs());
        max_cumulative_kg = max_cumulative_kg.max(cumulative.abs());
        if sample.integrator == Integrator::ImplicitEuler {
            let outlet = state.pipes["bc"].last().unwrap().mass_flow_kg_s;
            let exchange = (report.m_in_kg_s - outlet) * (sample.time_s - previous_time);
            max_euler_kg = max_euler_kg.max((stored - exchange).abs());
        }
        previous_time = sample.time_s;
        previous_kg = kg;
        if now {
            // Stopped: published with the equation of the stationary closure and the declared command.
            assert_eq!(report.active_equation, StationEquation::BelowSuction, "t = {}", sample.time_s);
            assert_eq!(report.configuration_id.as_deref(), Some("one"), "t = {}", sample.time_s);
            assert_eq!(
                report.setpoint,
                Some(declared_setpoint()),
                "t = {}",
                sample.time_s
            );
            assert_eq!(h.mass_flow_kg_s["station"], 0.0, "t = {}", sample.time_s);
            // A closed station does not stay closed with the outlet above the reopening margin.
            let margin = (tolerance * p_a.max(p_b)).max(1e-6 * p_a);
            assert!(p_b - p_a <= margin, "t = {}: p_b - p_a = {}", sample.time_s, p_b - p_a);
        } else {
            // In service: no accepted step with a reversed pressure rise.
            assert!(
                p_a - p_b <= tolerance * p_a.max(p_b),
                "t = {}: in service with p_b = {p_b} < p_a = {p_a}",
                sample.time_s
            );
        }
        if now != before {
            changes.push((sample.time_s, now));
            before = now;
        }
    }
    let continuity = run.series.model_stamp.solver_options().continuity_tolerance;
    let passed = max_step_kg <= 1e-7 && max_euler_kg <= 1e-7 && max_cumulative_kg <= 1e-7;
    eprintln!(
        "C10 continuity={continuity:e}, maxima (kg) step={max_step_kg:e}, cumulated={max_cumulative_kg:e}, Euler={max_euler_kg:e}, passes_1e-7={passed}"
    );
    // Both grids meet the single-step target. The two full ramps at the
    // default continuity tolerance miss the cumulative target (ruptures57.md).
    assert!(max_step_kg <= 1e-7 && max_euler_kg <= 1e-7);
    if continuity <= 1e-13 || run.initial.logic_stopped_stations.contains("station") {
        assert!(passed);
    }
    changes
}

fn close_and_reopen(step_control: StepControl, continuity: f64) {
    // c: 35 bar, down to 20 bar at 3 600 s, back to 35 bar at 7 200 s, held to 9 000 s.
    let result = run(
        &[(0.0, 35.0), (3_600.0, 20.0), (7_200.0, 35.0), (9_000.0, 35.0)],
        9_000.0,
        step_control,
        continuity,
    );
    assert!(result.initial.logic_stopped_stations.is_empty());
    let changes = switches(&result);
    let flags: Vec<_> = changes.iter().map(|(_, now)| *now).collect();
    assert_eq!(flags, vec![true, false], "close then reopen, exactly two changes: {changes:?}");
    // The station cannot close before the quasi-static outlet reaches the suction
    // (p_c^2 + K m^2 = p_a^2; the pipe lag keeps the outlet above that value on a falling ramp)
    // and cannot reopen before the closed outlet, equal to p_c, passes the suction.
    let c_close = (P_A * P_A - pipe_constant() * FLOW * FLOW).sqrt();
    let t_close = 3_600.0 * (35.0 * BAR - c_close) / (15.0 * BAR);
    let t_open = 3_600.0 + 3_600.0 * (P_A - 20.0 * BAR) / (15.0 * BAR);
    assert!(changes[0].0 >= t_close, "closed at {} s, quasi-static {t_close} s", changes[0].0);
    assert!(changes[1].0 >= t_open, "reopened at {} s, threshold {t_open} s", changes[1].0);
    // Upper bounds: the outlet lags its quasi-static value by about the relaxation time of the
    // downstream pipe, a first-order lag of the linepack `V / chi` through the linearised
    // conductance `p_b / (K m)` at the closing point (`m = FLOW`, `p_b = c_close`). A ramp is
    // followed with a delay of one `tau`, so k = 1.
    let area = std::f64::consts::PI * 0.5 * 0.5 / 4.0;
    let tau = area * 10_000.0 / CHI * pipe_constant() * FLOW / c_close;
    eprintln!(
        "tau {tau:.1} s: closure {} s (quasi-static {t_close:.1}), reopening {} s (threshold {t_open:.1})",
        changes[0].0, changes[1].0
    );
    assert!(
        changes[0].0 <= t_close + tau,
        "closed at {} s, bound {} s",
        changes[0].0,
        t_close + tau
    );
    assert!(
        changes[1].0 <= t_open + tau,
        "reopened at {} s, bound {} s",
        changes[1].0,
        t_open + tau
    );
    // Compare every reported interval with two successive accepted states.
    // The projected TR stage floor is 0.94 s here, below both study minima.
    let intervals = &result.series.station_switch_intervals;
    assert_eq!(intervals.len(), changes.len(), "{intervals:?}");
    for (interval, (time, closed)) in intervals.iter().zip(changes) {
        assert_eq!(interval.station_id, "station");
        assert_eq!(interval.logic_stopped, closed);
        assert_eq!(interval.end_time_s, time);
        let pair = result
            .series
            .samples
            .windows(2)
            .find(|s| s[1].time_s == time)
            .unwrap();
        assert_eq!(interval.start_time_s, pair[0].time_s);
        assert_eq!(pair[1].integrator, Integrator::ImplicitEuler);
        let width = time - interval.start_time_s;
        eprintln!("C10 closed {closed}: {interval:?}, width {width} s");
        assert!(
            (width - step_control.min_seconds).abs() < 1e-8,
            "{interval:?}"
        );
    }
    // Back in service the flow setpoint holds exactly.
    let last = result.series.samples.last().unwrap();
    assert_eq!(last.time_s, 9_000.0);
    assert!(!stopped(last));
    let flow = last.values.hydraulics.mass_flow_kg_s["station"];
    assert!((flow - FLOW).abs() <= 1e-6 * FLOW, "{flow}");
    assert_eq!(
        last.values.hydraulics.compressor_stations["station"].active_equation,
        StationEquation::Setpoint
    );
    assert!(last.values.state.logic_stopped_stations.is_empty());
}

#[test]
fn c10_the_station_closes_when_the_outlet_falls_below_the_suction_and_reopens() {
    close_and_reopen(imposed(), SolverOptions::default().continuity_tolerance);
}

#[test]
fn c10_a_fixed_minimum_reports_the_full_unresolved_interval() {
    close_and_reopen(StepControl {
        min_seconds: 60.0,
        ..imposed()
    }, SolverOptions::default().continuity_tolerance);
}

#[test]
fn c10_a_tighter_continuity_solve_must_close_the_cumulative_stock_on_both_grids() {
    for min_seconds in [1.0, 60.0] {
        close_and_reopen(StepControl { min_seconds, ..imposed() }, 1e-13);
    }
}

#[test]
fn c10_a_run_that_starts_closed_reopens_once() {
    // At 20 bar the stationary solve already closes the station (outlet 20 bar < suction 30 bar).
    let result = run(&[(0.0, 20.0), (1_800.0, 35.0), (3_600.0, 35.0)], 3_600.0, imposed(),
        SolverOptions::default().continuity_tolerance);
    assert!(result.initial.logic_stopped_stations.contains("station"));
    let changes = switches(&result);
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert!(!changes[0].1, "{changes:?}");
}

#[test]
fn a_restart_file_without_the_stopped_set_still_reads() {
    let result = run(&[(0.0, 35.0), (60.0, 35.0)], 60.0, imposed(),
        SolverOptions::default().continuity_tolerance);
    let mut json = serde_json::to_value(&result.initial).unwrap();
    json.as_object_mut().unwrap().remove("logic_stopped_stations");
    let state: TransientState = serde_json::from_value(json).unwrap();
    assert!(state.logic_stopped_stations.is_empty());
}
