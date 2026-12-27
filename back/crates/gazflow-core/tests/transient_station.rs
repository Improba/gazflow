//! A compressor station in service held or driven through the production transient entry point
//! (lot 3B0 of the Simone parity plan; cases C4, C5 and C9 of `10-organes-pilotes.md`).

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
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution},
    steady::{SteadyConfig, SteadyResult, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientSeries, Transition,
        balance::{BalanceSummary, TransientBalance}, initial_state, simulate_observed,
    },
    units::Temperature,
};
use serde_json::json;

const BAR: f64 = 1e5;
const CHI: f64 = 500.0 * 300.0;
/// `K = chi lambda L / (D A^2)` of the `b -> c` pipe, `p_b^2 - p_c^2 = K m^2`.
fn pipe_constant() -> f64 {
    let (length, diameter) = (10_000.0, 0.5);
    let area = std::f64::consts::PI * diameter * diameter / 4.0;
    CHI * 0.02 * length / (diameter * area * area)
}

fn network(gas_motor: bool) -> Network {
    let mut drive = json!({
        "kind": "electric_motor", "id": "drive",
        "max_power_coefficients": [5e6, 0, 0],
        "max_power_measurements": [], "energy_consumption_measurements": []
    });
    if gas_motor {
        drive["kind"] = json!("gas_driven_motor");
        // Input kW = 100 + 2.5 x shaft kW (40 % at full load). The [1000, 0, 0] curve of
        // steady_l5c.rs gives 1 MW, below the 2.84 MW shaft power of C4: InputBelowShaftPower.
        drive["energy_rate_coefficients"] = json!([100.0, 2.5, 0.0]);
    }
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
                "drives": [drive],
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

fn conditions(p_c_bar: f64, gas_motor: bool) -> SimulationConditions {
    let mut command = json!({
        "command": "in_service", "configuration_id": "one",
        "setpoint": {"quantity":"inlet_mass_flow_kg_s","value":40.0}
    });
    if gas_motor {
        // Net calorific value of the fuel, as in steady_l5c.rs (no quality field in this fixture).
        command["fuel_lhv_j_kg"] = json!(50e6);
    } else {
        command["electric_efficiency"] = json!({"drive": 1.0});
    }
    serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 30.0 * BAR, "c": p_c_bar * BAR},
        "mass_injection_kg_s": {},
        "stations": {"station": command}
    }))
    .unwrap()
}

thread_local! {
    /// Pipe storage law of the stamps of this test thread: the default unless a test pins it.
    static STORAGE: std::cell::Cell<PipeStorage> = std::cell::Cell::new(PipeStorage::default());
}

fn stamp(
    n: &Network,
    c: &SimulationConditions,
    integrator: Integrator,
    step_control: StepControl,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: STORAGE.get(),
            ..Default::default()
        },
        SolverOptions {
            integrator,
            step_control,
            ..Default::default()
        },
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
    stationary: Solution<SteadyResult>,
    series: TransientSeries,
    summary: BalanceSummary,
}

fn run(
    n: &Network,
    start: &SimulationConditions,
    knots: Vec<BoundaryKnot>,
    duration_s: f64,
) -> Run {
    run_with(
        n,
        start,
        knots,
        duration_s,
        StepControl { adaptive: true, ..Default::default() },
    )
}

fn run_with(
    n: &Network,
    start: &SimulationConditions,
    knots: Vec<BoundaryKnot>,
    duration_s: f64,
    step_control: StepControl,
) -> Run {
    run_on_mesh(n, start, knots, duration_s, step_control, 250.0, None)
}

fn run_on_mesh(
    n: &Network,
    start: &SimulationConditions,
    knots: Vec<BoundaryKnot>,
    duration_s: f64,
    step_control: StepControl,
    cell_length_m: f64,
    observe: Option<&mut dyn FnMut(&TimedSample)>,
) -> Run {
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(cell_length_m);
    let mut config = TransientConfig::new(hydraulic);
    if observe.is_some() {
        config.output_times_s = Some(Vec::new());
        config.retain_outputs_only = true;
    }
    let stationary =
        solve(n, start, &config.hydraulic, None, stamp(n, start, Integrator::ImplicitEuler, step_control))
            .unwrap();
    let initial = initial_state(n, &config, &stationary).unwrap();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let mut observe = observe;
    let mut balance = TransientBalance::new(n, 0.0, duration_s, &initial, None).unwrap();
    let series = simulate_observed(
        n,
        &schedule,
        &config,
        &initial,
        duration_s,
        stamp(n, start, Integrator::TrBdf2, step_control),
        |sample| {
            balance.observe_accepted(sample).unwrap();
            if let Some(callback) = observe.as_mut() {
                callback(sample);
            }
        },
    )
    .unwrap();
    Run { stationary, series, summary: balance.summary().clone() }
}

fn hold(n: &Network, c: &SimulationConditions, duration_s: f64) -> Run {
    run(n, c, vec![knot(0.0, c.clone(), Transition::Hold)], duration_s)
}

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs()
}

#[test]
fn c4_station_at_40_bar_keeps_its_stationary_state_for_an_hour() {
    let n = network(false);
    let c = conditions(40.0, false);
    let run = hold(&n, &c, 3_600.0);
    let steady = run.stationary.values();
    // Independent check of the stationary solution (fiche C4, row 40 bar).
    let p_b = (1600.0e10 + pipe_constant() * 40.0 * 40.0).sqrt();
    assert!((steady.pressure_pa_abs["b"] - p_b).abs() < 1e-2, "{}", steady.pressure_pa_abs["b"]);
    assert_eq!(run.series.rejected_steps, 0, "no ModeChange rejection expected");
    assert_eq!(run.series.samples.last().unwrap().time_s, 3_600.0);
    for sample in &run.series.samples {
        let h = &sample.values.hydraulics;
        for (node, p) in &steady.pressure_pa_abs {
            assert!(
                (h.pressure_pa_abs[node] - p).abs() <= 1.0,
                "t = {} s, node {node}: {} != {p}",
                sample.time_s,
                h.pressure_pa_abs[node]
            );
        }
        assert!(
            relative(h.mass_flow_kg_s["station"], steady.mass_flow_kg_s["station"]) <= 1e-6,
            "t = {} s: flow {}",
            sample.time_s,
            h.mass_flow_kg_s["station"]
        );
        let report = &h.compressor_stations["station"];
        assert_eq!(report.active_equation, StationEquation::Setpoint, "t = {}", sample.time_s);
    }
}

#[test]
fn c9_fuel_is_drawn_at_the_suction_and_counted_in_the_transient_balance() {
    let n = network(true);
    let c = conditions(40.0, true);
    let run = hold(&n, &c, 3_600.0);
    let steady = &run.stationary.values().compressor_stations["station"];
    assert!(steady.fuel_kg_s > 0.0);
    assert_eq!(run.series.rejected_steps, 0);
    for sample in &run.series.samples {
        let report = &sample.values.hydraulics.compressor_stations["station"];
        assert!(
            (report.m_in_kg_s - report.m_out_kg_s - report.fuel_kg_s).abs() <= 1e-9,
            "t = {} s",
            sample.time_s
        );
        assert!(
            relative(report.fuel_kg_s, steady.fuel_kg_s) <= 1e-6,
            "t = {} s: fuel {} != {}",
            sample.time_s,
            report.fuel_kg_s,
            steady.fuel_kg_s
        );
        assert!(
            sample.values.state.cumulative_balance_error_kg.abs() < 1e-7,
            "t = {} s: balance {}",
            sample.time_s,
            sample.values.state.cumulative_balance_error_kg
        );
    }
}

fn c4_profile() -> (SimulationConditions, Vec<BoundaryKnot>) {
    let low = conditions(40.0, false);
    let high = conditions(43.5, false);
    let knots = vec![
        knot(0.0, low.clone(), Transition::Hold),
        knot(3_600.0, high.clone(), Transition::Linear),
        knot(7_200.0, high, Transition::Linear),
        knot(10_800.0, low.clone(), Transition::Linear),
        knot(14_400.0, low.clone(), Transition::Linear),
    ];
    (low, knots)
}

/// Runs the C5 profile with the station and checks the C2 values at 7 200 s and 14 400 s and the
/// sequence of active equations. Returns the number of rejected steps.
fn c4_follows_the_c5_profile(step_control: StepControl) -> (u32, usize) {
    let n = network(false);
    let (low, knots) = c4_profile();
    let run = run_with(&n, &low, knots, 14_400.0, step_control);
    let k = pipe_constant();
    let at = |t: f64| {
        run.series
            .samples
            .iter()
            .find(|s| (s.time_s - t).abs() < 1e-9)
            .unwrap_or_else(|| panic!("no sample at {t} s"))
    };
    // 43.5 bar: maximum outlet pressure 45 bar is active, flow from p_b^2 - p_c^2 = K m^2.
    let flow_limited = ((45.0e5_f64.powi(2) - 43.5e5_f64.powi(2)) / k).sqrt();
    let flow_setpoint = 40.0;
    for (t, p_b, flow, power, equation) in [
        (7_200.0, 45.0 * BAR, flow_limited, 2_354_101.0, StationEquation::MaximumOutletPressure),
        (
            14_400.0,
            (1600.0e10 + k * flow_setpoint * flow_setpoint).sqrt(),
            flow_setpoint,
            2_843_781.0,
            StationEquation::Setpoint,
        ),
    ] {
        let h = &at(t).values.hydraulics;
        assert!((h.pressure_pa_abs["b"] - p_b).abs() <= 50.0, "t = {t}: p_b {}", h.pressure_pa_abs["b"]);
        assert!(relative(h.mass_flow_kg_s["station"], flow) <= 1e-4, "t = {t}: {}", h.mass_flow_kg_s["station"]);
        let station = &h.compressor_stations["station"];
        assert_eq!(station.active_equation, equation, "t = {t}");
        assert_eq!(station.mode, StationMode::Compression);
        assert_eq!(station.fuel_kg_s, 0.0);
        let shaft = station.machines[0].shaft_power_w;
        assert!(relative(shaft, power) <= 1e-4, "t = {t}: shaft power {shaft} vs {power}");
        assert!(relative(station.drives[0].electrical_input_w, power) <= 1e-4);
    }
    // Sequence of active equations read on the accepted samples: two changes, there and back.
    let mut sequence: Vec<(f64, StationEquation)> = Vec::new();
    let mut time = 0.0;
    let mut estimates = 0;
    let mut max_error = 0.0_f64;
    let mut max_balance = 0.0_f64;
    for s in &run.series.samples {
        let state = &s.values.state;
        let station = &s.values.hydraulics.compressor_stations["station"];
        assert!(station.m_in_kg_s > 0.0 && station.m_out_kg_s > 0.0, "t = {}", s.time_s);
        let equation = station.active_equation;
        // The ideal gas drive, suction flow and inventory are checked throughout
        // the ramp, including the Euler intervals in which the mode changes.
        let ratio = state.pressure_pa_abs["b"] / state.pressure_pa_abs["a"];
        let e = 2.0 / 7.0;
        let shaft = station.m_in_kg_s * CHI * (ratio.powf(e) - 1.0) / (e * 0.8);
        assert!((station.machines[0].shaft_power_w - shaft).abs() <= 1.0);
        assert!((station.drives[0].electrical_input_w - shaft).abs() <= 1.0);
        assert_eq!(station.fuel_kg_s, 0.0);
        assert!((station.m_in_kg_s - station.m_out_kg_s).abs() <= 1e-9);
        assert!((state.linepack_kg(&n).unwrap() - s.values.linepack_kg).abs() <= 1e-7);
        if s.integrator == Integrator::ImplicitEuler {
            let outlet = state.pipes["bc"].last().unwrap().mass_flow_kg_s;
            let exchange = (station.m_in_kg_s - outlet) * (s.time_s - time);
            assert!((s.values.net_boundary_mass_kg - exchange).abs() <= 1e-7);
        }
        if step_control.adaptive {
            assert_eq!(s.normalized_error.is_none(), s.values.active_mode_changed);
        }
        if let Some(error) = s.normalized_error {
            assert!((0.0..=1.0).contains(&error));
            estimates += 1;
            max_error = max_error.max(error);
        }
        max_balance = max_balance.max(state.cumulative_balance_error_kg.abs());
        if sequence.last().map(|(_, e)| *e) != Some(equation) {
            if !sequence.is_empty() {
                eprintln!("C4 mode {equation:?} on [{time:.6}, {:.6}] s", s.time_s);
            }
            sequence.push((s.time_s, equation));
        }
        time = s.time_s;
    }
    let max_error = (estimates > 0).then_some(max_error);
    eprintln!(
        "C4 {} steps, {} stages, {estimates} estimates, max error {max_error:.6?}, max balance {max_balance:.3e} kg",
        run.series.accepted_steps, run.series.implicit_stages,
    );
    let equations: Vec<_> = sequence.iter().map(|(_, e)| *e).collect();
    assert_eq!(
        equations,
        vec![
            StationEquation::Setpoint,
            StationEquation::MaximumOutletPressure,
            StationEquation::Setpoint
        ],
        "{sequence:?}"
    );
    assert!(sequence[1].0 > 0.0 && sequence[1].0 <= 3_600.0, "{sequence:?}");
    assert!((7_200.0..=10_800.0).contains(&sequence[2].0), "{sequence:?}");
    if step_control.adaptive {
        // Both actual switches must have a rejected predictor. Only the two
        // switching Euler steps lack a local estimate on this continuous ramp.
        assert!(run.series.rejected_steps >= 2);
        assert_eq!(estimates + 2, run.series.accepted_steps);
    }
    (run.series.rejected_steps, run.series.step_reductions.len())
}

fn adaptive() -> StepControl {
    StepControl { adaptive: true, ..Default::default() }
}

#[test]
fn c4_follows_the_c5_profile_through_the_outlet_limit_and_back() {
    let (rejected, _) = c4_follows_the_c5_profile(adaptive());
    eprintln!("C4 adaptive: {rejected} rejections");
    assert!(rejected <= 4, "{rejected} rejected");
}

/// Budget of the B03 validation, measured with the isothermal storage.
#[test]
fn c4_keeps_the_b03_budget_of_four_rejections_with_the_isothermal_storage() {
    STORAGE.set(PipeStorage::Isothermal);
    let (rejected, _) = c4_follows_the_c5_profile(adaptive());
    assert!(rejected <= 4, "{rejected} rejected");
}

#[test]
#[ignore = "B13 experimental estimator comparison"]
fn b13_estimators_c4_station() {
    use gazflow_core::options::ErrorEstimator::{Embedded, StepDoubling};

    // Keep the historical four-rejection gate. Test every configuration before
    // reporting misses so a change of storage default cannot mask the other arms.
    let mut misses = Vec::new();
    for storage in [PipeStorage::Isothermal, PipeStorage::ThermalRelaxation] {
        STORAGE.set(storage);
        for error_estimator in [StepDoubling, Embedded] {
            eprintln!("C4 station {storage:?} {error_estimator:?}");
            let (rejected, reductions) = c4_follows_the_c5_profile(StepControl {
                error_estimator,
                ..adaptive()
            });
            eprintln!("C4 {rejected} rejections, {reductions} reductions");
            if rejected > 4 || reductions != 0 {
                misses.push((storage, error_estimator, rejected, reductions));
            }
        }
    }
    STORAGE.set(PipeStorage::default());
    assert!(misses.is_empty(), "B13 gate exceeded: {misses:?}");
}

#[test]
fn c4_follows_the_c5_profile_in_imposed_step_mode_of_60_s() {
    let imposed = StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    };
    let (rejected, reductions) = c4_follows_the_c5_profile(imposed);
    assert!(rejected <= 4, "{rejected} rejected");
    eprintln!("imposed 60 s: {rejected} rejections, {reductions} reductions");
}

/// Diagnostic of the active-equation transition time and the following hydraulic trajectory.
#[test]
#[ignore = "diagnostic de convergence, plusieurs milliers de pas"]
fn c4_measures_the_trajectory_near_station_modes() {
    use gazflow_core::options::ErrorEstimator::{Embedded, StepDoubling};

    fn window(cell: f64, control: StepControl) -> (Vec<[f64; 5]>, Vec<f64>) {
        let n = network(false);
        let (low, knots) = c4_profile();
        let mut points = Vec::new();
        let mut switches = Vec::new();
        let mut last = StationEquation::Setpoint;
        // Keep the original ramps on the adaptive path even after the second
        // switch. The imposed references can end after the comparison window.
        let duration = if control.adaptive { 14_400.0 } else { 8_800.0 };
        let run = run_on_mesh(&n, &low, knots, duration, control, cell, Some(&mut |s| {
            let time = s.time_s;
            let station = &s.values.hydraulics.compressor_stations["station"];
            if station.active_equation != last {
                switches.push(time);
                last = station.active_equation;
            }
            points.push([
                time,
                s.values.state.pressure_pa_abs["b"],
                station.m_in_kg_s,
                s.values.linepack_kg,
                station.machines[0].shaft_power_w,
            ]);
        }));
        assert_eq!(points.last().unwrap()[0], duration);
        assert!(run.series.step_reductions.is_empty());
        assert_eq!(switches.len(), 2);
        (points, switches)
    }

    fn max_errors(a: &[[f64; 5]], b: &[[f64; 5]]) -> [f64; 4] {
        let mut errors = [0.0_f64; 4];
        let mut covered = [false; 2];
        for after in a.iter().filter(|row| {
            (2_180.0..=2_350.0).contains(&row[0]) || (8_500.0..=8_790.0).contains(&row[0])
        }) {
            covered[usize::from(after[0] >= 8_500.0)] = true;
            let i = b.partition_point(|row| row[0] < after[0]);
            let (left, right) = (b[i - 1], b[i]);
            assert!(left[0] < after[0] && after[0] <= right[0]);
            let ratio = (after[0] - left[0]) / (right[0] - left[0]);
            for (j, error) in errors.iter_mut().enumerate() {
                let col = j + 1;
                let value = left[col] + ratio * (right[col] - left[col]);
                assert!(value.is_finite() && after[col].is_finite());
                *error = error.max((after[col] - value).abs());
            }
        }
        assert_eq!(covered, [true; 2]);
        errors
    }

    let imposed = |seconds| StepControl {
        adaptive: false, min_seconds: 0.1, max_seconds: seconds, ..StepControl::default()
    };
    for storage in [PipeStorage::Isothermal, PipeStorage::ThermalRelaxation] {
        STORAGE.set(storage);
        eprintln!("C4 {storage:?} (Pa, kg/s, kg, W)");
        let (fine, fine_switches) = window(125.0, imposed(1.0));
        let (space, space_switches) = window(62.5, imposed(1.0));
        let (finest, finest_switches) = window(62.5, imposed(0.5));
        eprintln!("125 m / 1 s {fine_switches:?}, 62.5 m / 1 s {space_switches:?}, 62.5 m / 0.5 s {finest_switches:?}");
        eprintln!("space {:?}, time {:?}, both {:?}", max_errors(&fine, &space), max_errors(&space, &finest), max_errors(&fine, &finest));
        for error_estimator in [StepDoubling, Embedded] {
            let (coarse, switches) = window(250.0, StepControl { error_estimator, ..adaptive() });
            let lag: Vec<_> = switches.iter().zip(&finest_switches).map(|(a, b)| a - b).collect();
            eprintln!("{error_estimator:?} {switches:?}, lag {lag:?} s");
            eprintln!("at adaptive dates {:?}, at reference dates {:?}", max_errors(&coarse, &finest), max_errors(&finest, &coarse));
        }
    }
    STORAGE.set(PipeStorage::default());
}

#[test]
fn b06_c4_preserves_a_hidden_pressure_limit_on_the_reduced_grid() {
    let n = network(false);
    let run_case = |only_last: bool| {
        let (low, knots) = c4_profile();
        let mut discard = |_: &TimedSample| {};
        let observe: Option<&mut dyn FnMut(&TimedSample)> = if only_last { Some(&mut discard) } else { None };
        run_on_mesh(&n, &low, knots, 14_400.0, StepControl {
            adaptive: false, max_seconds: 60.0, ..Default::default()
        }, 250.0, observe)
    };
    let full = run_case(false);
    let reduced = run_case(true);
    assert_eq!(reduced.series.samples.len(), 1);
    let final_report = &reduced.series.samples[0]
        .values
        .hydraulics
        .compressor_stations["station"];
    assert_eq!(final_report.active_equation, StationEquation::Setpoint);
    let expected = ((45.0e5_f64.powi(2) - 43.5e5_f64.powi(2)) / pipe_constant()).sqrt();
    let plateau = full
        .series
        .samples
        .iter()
        .find(|s| s.time_s == 7_200.0)
        .unwrap();
    assert!(
        relative(
            plateau.values.hydraulics.compressor_stations["station"].m_out_kg_s,
            expected
        ) <= 1e-4
    );
    let summary = &reduced.summary;
    assert_eq!(summary.accepted_steps, full.series.samples.len());
    assert_eq!(
        summary.station_outlet_flow_kg_s.coverage.complete,
        summary.accepted_steps
    );
    assert_eq!(
        summary.station_margin.coverage.complete,
        summary.accepted_steps
    );
    assert_eq!(full.summary, *summary);
    let station = &json!(summary)["stations"]["station"];
    assert_eq!(station["modes"]["compression"], summary.accepted_steps);
    assert_eq!(station["fuel_kg_s"]["max"]["value"], 0.0);
    let limit = station["margins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["equation"] == "maximum_outlet_pressure")
        .unwrap();
    assert_eq!(limit["unit"], "pascal");
    assert_eq!(limit["violated_steps"], 0);
    assert!(limit["active_steps"].as_u64().unwrap() > 0);
    assert!(limit["min_si"].as_f64().unwrap().abs() <= 50.0);
    assert!(limit["time_s"].as_f64().unwrap() < 10_800.0);
    let (time, value) = full
        .series
        .samples
        .iter()
        .map(|s| {
            let m = s.values.hydraulics.compressor_stations["station"]
                .margins
                .iter()
                .find(|m| m.equation == StationEquation::MaximumOutletPressure)
                .unwrap();
            (s.time_s, m.value_si)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    assert_eq!(limit["time_s"], time);
    assert_eq!(limit["min_si"], value);
}

#[test]
fn b06_c9_records_the_delivery_and_the_drive_fuel_independently() {
    let run = hold(&network(true), &conditions(40.0, true), 3_600.0);
    let sample = &run.series.samples[0];
    let report = &sample.values.hydraulics.compressor_stations["station"];
    let fuel = (100_000.0 + 2.5 * report.drives[0].shaft_power_w) / 50e6;
    let station = &json!(run.summary)["stations"]["station"];
    assert_eq!(
        station["fuel_kg_s"]["coverage"]["complete"],
        run.series.accepted_steps
    );
    for bound in ["min", "max"] {
        assert!(relative(station["fuel_kg_s"][bound]["value"].as_f64().unwrap(), fuel) <= 1e-6);
        assert!(
            relative(
                station["outlet_kg_s"][bound]["value"].as_f64().unwrap(),
                40.0 - fuel
            ) <= 1e-6
        );
    }
}

#[test]
fn b06_r04_constant_ten_megawatt_input_delivers_eleven_point_eight() {
    // At 50 MJ/kg, a constant 10 MW input requires 0.2 kg/s, irrespective of the shaft power.
    let mut model = json!(network(true));
    model["edges"][0]["equipment"]["drives"][0]["energy_rate_coefficients"] =
        json!([10_000., 0., 0.]);
    let n = serde_json::from_value(model).unwrap();
    let mut command = json!(conditions(40.0, true));
    command["stations"]["station"]["setpoint"]["value"] = json!(12.);
    let start = serde_json::from_value(command).unwrap();
    let run = hold(&n, &start, 300.0);
    let station = &run.summary.stations["station"];
    assert!((station.fuel_kg_s.min.as_ref().unwrap().value - 0.2).abs() < 1e-9);
    assert!((station.outlet_kg_s.min.as_ref().unwrap().value - 11.8).abs() < 1e-9);
    assert!((station.outlet_kg_s.max.as_ref().unwrap().value - 11.8).abs() < 1e-9);
}

#[test]
fn b06_observer_separates_active_limits_from_violations_and_missing_reports() {
    // Deliberately edit one real report to exercise classifications the solver refuses to accept.
    let n = network(false);
    let run = hold(&n, &conditions(40.0, false), 300.0);
    let mut sample = run.series.samples.into_iter().next().unwrap();
    let mut balance = TransientBalance::new(&n, 0.0, 3.0, &sample.values.state, None).unwrap();
    let report = sample
        .values
        .hydraulics
        .compressor_stations
        .get_mut("station")
        .unwrap();
    let mut margin = report.margins[0].clone();
    margin.value_si = -1e-7;
    report.margins = vec![margin.clone()];
    report.active_limits = vec![margin.clone()];
    report.violated_limits.clear();
    balance.observe_accepted_at(1., &sample).unwrap();
    margin.value_si = -1e4;
    let report = sample
        .values
        .hydraulics
        .compressor_stations
        .get_mut("station")
        .unwrap();
    report.margins = vec![margin.clone()];
    report.active_limits.clear();
    report.violated_limits = vec![margin];
    balance.observe_accepted_at(2., &sample).unwrap();
    sample.values.hydraulics.compressor_stations.clear();
    balance.observe_accepted_at(3., &sample).unwrap();
    let station = &balance.summary().stations["station"];
    let item = &station.margins[0];
    assert_eq!(
        (item.observed_steps, item.active_steps, item.violated_steps),
        (2, 1, 1)
    );
    assert_eq!(item.first_violation_s, Some(2.));
    assert_eq!(balance.summary().station_margin.coverage.missing, 1);
    assert_eq!(station.fuel_kg_s.coverage.missing, 1);
}

#[test]
fn b06_simplified_generic_saturates_on_power_and_holds_without_equipment() {
    let mut model = json!(network(false));
    model["edges"][0]
        .as_object_mut()
        .unwrap()
        .remove("equipment");
    let n: Network = serde_json::from_value(model).unwrap();
    let mut conditions = json!(conditions(40., false));
    // With no extraction and a constant 0.8 efficiency the power cap at the
    // selected pressure is determined independently by the pipe and ideal cp.
    let pressure = 4.15e6_f64;
    let flow = ((pressure.powi(2) - 4.0e6_f64.powi(2)) / pipe_constant()).sqrt();
    let head = 1750. * 300. * ((pressure / 3e6).powf(500. / 1750.) - 1.);
    let max_power = flow * head / 0.8;
    conditions["stations"]["station"] = json!({
        "command":"simplified", "configuration_id":"generic",
        "model":{"kind":"generic","adiabatic_efficiency":0.8,"envelope":[
            {"ratio":1., "min_kg_s":0., "max_kg_s":100., "max_power_w":max_power},
            {"ratio":2., "min_kg_s":0., "max_kg_s":100., "max_power_w":max_power}
        ]},
        "setpoint":{"quantity":"outlet_pressure_pa_abs","value":4.4e6}
    });
    let start = serde_json::from_value(conditions).unwrap();
    let run = hold(&n, &start, 600.);
    for s in &run.series.samples {
        let station = &s.values.hydraulics.compressor_stations["station"];
        assert_eq!(station.active_equation, StationEquation::MaximumPower);
        assert!(relative(station.m_out_kg_s, flow) <= 1e-4);
        assert!((s.values.hydraulics.pressure_pa_abs["b"] - pressure).abs() <= 50.);
    }
}

#[test]
fn b06_simplified_ramps_only_interpolate_the_target() {
    let point = |pressure, id| {
        serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6},
        "stations":{"station":{"command":"simplified", "configuration_id":id, "model":{"kind":"free"},
          "setpoint":{"quantity":"outlet_pressure_pa_abs","value":pressure}}}
    })).unwrap()
    };
    let profile = |id| {
        BoundarySchedule::new(vec![
            knot(0., point(4e6, "ideal"), Transition::Hold),
            knot(120., point(5e6, id), Transition::Linear),
        ])
    };
    let half = profile("ideal").unwrap().sample(60.).unwrap();
    assert_eq!(half, point(4.5e6, "ideal"));
    assert!(profile("other").is_err());
}

#[test]
fn station_departure_uses_the_resolved_machine_variables_only_for_equilibrium() {
    use gazflow_core::{
        network::{StationControl, StationSetpoint},
        transient::{TransientState, simulate},
        units::MassFlow,
    };

    for gas_motor in [false, true] {
        let n = network(gas_motor);
        let c = conditions(40.0, gas_motor);
        let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
        let mixture = Composition::pure(Component::Methane);
        let mut hydraulic =
            SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
        hydraulic.friction = Some(PipeFriction::Constant(0.02));
        hydraulic.max_cell_length_m = Some(250.0);
        let cfg = TransientConfig::new(hydraulic);
        let control = StepControl {
            adaptive: false,
            max_seconds: 60.0,
            ..Default::default()
        };
        let stationary = solve(
            &n,
            &c,
            &cfg.hydraulic,
            None,
            stamp(&n, &c, Integrator::ImplicitEuler, control),
        )
        .unwrap();
        let initial = initial_state(&n, &cfg, &stationary).unwrap();
        let run = |start: &TransientState, conditions: &SimulationConditions| {
            let plan = BoundarySchedule::new(vec![knot(0.0, conditions.clone(), Transition::Hold)])
                .unwrap();
            simulate(
                &n,
                &plan,
                &cfg,
                start,
                60.0,
                stamp(&n, conditions, Integrator::TrBdf2, control),
            )
        };

        let bytes = serde_json::to_vec(&initial).unwrap();
        let restored: TransientState = serde_json::from_slice(&bytes).unwrap();
        let point = &restored.stationary_station_values["station"];
        assert_eq!(point.configuration_id, "one");
        assert!(point.unknowns_si.iter().any(|(key, _)| key == "machine/unit/speed"));
        assert_eq!(
            point.unknowns_si.iter().any(|(key, value)| key == "fuel" && *value > 0.0),
            gas_motor
        );
        let complete = run(&restored, &c).unwrap();
        let equilibrium = &complete.initial_equilibrium;
        assert!(equilibrium.is_equilibrium, "{equilibrium:?}");
        assert!(equilibrium.report.scaled_residual <= SolverOptions::default().relative_tolerance);
        assert!(equilibrium.report.relative_mass_imbalance <= SolverOptions::default().continuity_tolerance);

        // A restart without the optional data remains readable. Step values stay bit-identical.
        let mut legacy = serde_json::to_value(&restored).unwrap();
        legacy.as_object_mut().unwrap().remove("stationary_station_values");
        let legacy: TransientState = serde_json::from_value(legacy).unwrap();
        let old = run(&legacy, &c).unwrap();
        assert_eq!(
            serde_json::to_vec(&complete.samples).unwrap(),
            serde_json::to_vec(&old.samples).unwrap()
        );
        assert!(complete.samples[0].values.state.stationary_station_values.is_empty());
        if gas_motor {
            assert!(!old.initial_equilibrium.is_equilibrium);
        }

        // Rechecking the physical equations must reveal a changed command or machine state.
        let mut changed = c.clone();
        let StationControl::InService(service) = changed.stations.get_mut("station").unwrap() else {
            unreachable!()
        };
        service.setpoint = StationSetpoint::InletMassFlowKgS {
            value: MassFlow::from_kg_per_second(39.9).unwrap(),
        };
        assert!(!run(&restored, &changed).unwrap().initial_equilibrium.is_equilibrium);
        let mut altered = restored.clone();
        let values = &mut altered.stationary_station_values.get_mut("station").unwrap().unknowns_si;
        values[0].1 *= 1.01;
        assert!(!run(&altered, &c).unwrap().initial_equilibrium.is_equilibrium);

        let mut invalid = restored.clone();
        invalid.stationary_station_values.get_mut("station").unwrap().unknowns_si[0].1 = f64::NAN;
        assert!(run(&invalid, &c).is_err());
        let mut invalid = restored.clone();
        invalid.stationary_station_values.get_mut("station").unwrap().unknowns_si[0].0 = "bad".into();
        assert!(run(&invalid, &c).is_err());
        let mut invalid = restored.clone();
        invalid.stationary_station_values.get_mut("station").unwrap().unknowns_si.pop();
        assert!(run(&invalid, &c).is_err());
        let mut stale = restored;
        stale.stationary_station_values.get_mut("station").unwrap().configuration_id = "old".into();
        assert!(!run(&stale, &c).unwrap().initial_equilibrium.is_equilibrium);
    }
}
