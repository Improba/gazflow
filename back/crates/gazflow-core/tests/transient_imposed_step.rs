//! Imposed-step operating mode of the TR-BDF2 integrator and results on demand.
//!
//! The reference case is the meshed network of `transient_reference`. The adaptive step
//! doubling controller stays the reference: the imposed-step mode is checked against it.

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp, SolveError},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientSeries,
        Transition, initial_state, simulate,
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":30.0},
                 {"id":"c","kind":"exit","elevation_m":60.0},
                 {"id":"d","kind":"exit","elevation_m":10.0}],
        "edges":[
            {"kind":"pipe","id":"ab","from":"a","to":"b","length_m":9_000.0,"diameter_m":0.6,"roughness_m":1e-4},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":6_000.0,"diameter_m":0.5,"roughness_m":2e-4},
            {"kind":"pipe","id":"ad","from":"a","to":"d","length_m":11_000.0,"diameter_m":0.4,"roughness_m":1e-4},
            {"kind":"pipe","id":"bd","from":"b","to":"d","length_m":5_000.0,"diameter_m":0.3,"roughness_m":5e-5},
            {"kind":"valve","id":"v","from":"c","to":"d"}
        ]
    }))
    .unwrap()
}

fn conditions(demand_c: f64, demand_d: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":5e6},
        "mass_injection_kg_s":{"c":demand_c,"d":demand_d}
    }))
    .unwrap()
}

const DURATION_S: f64 = 1_200.0;
/// Instants every step lands on: breakpoints of the schedule, also used as output grid.
const GRID_S: [f64; 7] = [150.0, 300.0, 450.0, 600.0, 900.0, 1_050.0, 1_200.0];

/// Demand ramp of the reference case, with extra breakpoints on the linear segments so the
/// adaptive and imposed-step runs both have a sample at each grid instant.
fn run(
    control: StepControl,
    max_iterations: Option<u32>,
    output_times: Option<&[f64]>,
) -> Result<TransientSeries, SolveError> {
    run_schedule(control, max_iterations, output_times, false, false)
}

/// `jump`: the rise of the demand at 300 s is a declared discontinuity (hold) instead of a ramp.
fn run_schedule(
    control: StepControl,
    max_iterations: Option<u32>,
    output_times: Option<&[f64]>,
    jump: bool,
    retain_outputs_only: bool,
) -> Result<TransientSeries, SolveError> {
    let n = network();
    let start = conditions(-6.0, -4.0);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic =
        SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.max_cell_length_m = Some(1_000.0);
    let mut config = TransientConfig::new(hydraulic);
    config.output_times_s = output_times.map(<[f64]>::to_vec);
    config.retain_outputs_only = retain_outputs_only;
    let stamp = |conditions: &SimulationConditions, solver: SolverOptions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let mut solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: control,
        ..Default::default()
    };
    if let Some(limit) = max_iterations {
        solver.max_iterations = limit;
    }
    let steady = solve(
        &n,
        &start,
        &config.hydraulic,
        None,
        stamp(&start, SolverOptions::default()),
    )
    .unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let mut peak = conditions(-6.0, -4.0);
    peak.mass_injection_kg_s
        .insert("c".into(), MassFlow::from_kg_per_second(-14.0).unwrap());
    peak.mass_injection_kg_s
        .insert("d".into(), MassFlow::from_kg_per_second(-2.0).unwrap());
    let knot = |time_s, conditions: &SimulationConditions, transition| BoundaryKnot {
        time_s,
        conditions: conditions.clone(),
        transition,
    };
    let coarse = BoundarySchedule::new(vec![
        knot(0.0, &start, Transition::Hold),
        knot(300.0, &peak, Transition::Linear),
        knot(900.0, &start, Transition::Linear),
    ])
    .unwrap();
    let mut knots = vec![knot(0.0, &start, Transition::Hold)];
    for time_s in [150.0, 300.0, 450.0, 600.0, 900.0, 1_050.0] {
        knots.push(knot(
            time_s,
            &coarse.sample(time_s).unwrap(),
            Transition::Linear,
        ));
    }
    let mut schedule = BoundarySchedule::new(knots).unwrap();
    if jump {
        schedule = BoundarySchedule::new(vec![
            knot(0.0, &start, Transition::Hold),
            knot(300.0, &peak, Transition::Hold),
            knot(900.0, &start, Transition::Linear),
        ])
        .unwrap();
    }
    simulate(
        &n,
        &schedule,
        &config,
        &initial,
        DURATION_S,
        stamp(&start, solver),
    )
}

fn adaptive() -> StepControl {
    StepControl {
        adaptive: true,
        min_seconds: 1.0,
        max_seconds: 40.0,
        relative_tolerance: 0.01,
        max_step_ratio: 4.0,
        ..Default::default()
    }
}

fn imposed(seconds: f64) -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: seconds,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn sample_at(series: &TransientSeries, time_s: f64) -> &TimedSample {
    series
        .samples
        .iter()
        .find(|sample| sample.time_s == time_s)
        .unwrap_or_else(|| panic!("no sample at {time_s} s"))
}

/// Largest gap between two runs on the grid: node pressure (Pa) and pipe point flow (kg/s).
fn gap(a: &TransientSeries, b: &TransientSeries) -> (f64, f64) {
    let mut pressure: f64 = 0.0;
    let mut flow: f64 = 0.0;
    for time in GRID_S {
        let x = &sample_at(a, time).values.state;
        let y = &sample_at(b, time).values.state;
        for (id, p) in &x.pressure_pa_abs {
            pressure = pressure.max((p - y.pressure_pa_abs[id]).abs());
        }
        for (id, points) in &x.pipes {
            for (p, q) in points.iter().zip(&y.pipes[id]) {
                flow = flow.max((p.mass_flow_kg_s - q.mass_flow_kg_s).abs());
            }
        }
    }
    (pressure, flow)
}

/// Measured gap between the imposed-step mode (40 s) and the adaptive reference, max norm over
/// the grid: 55.85 Pa (1.1e-5 of the 5 MPa anchor) and 0.04798 kg/s, rounded up. Never relax them.
const IMPOSED_PRESSURE_GAP_PA: f64 = 56.0;
const IMPOSED_FLOW_GAP_KG_S: f64 = 0.048;

#[test]
fn imposed_step_stays_within_the_measured_gap_of_the_adaptive_reference() {
    let reference = run(adaptive(), None, None).unwrap();
    let operating = run(imposed(40.0), None, None).unwrap();
    let (pressure, flow) = gap(&reference, &operating);
    eprintln!("GAP pressure_pa={pressure:e} flow_kg_s={flow:e}");
    assert!(pressure <= IMPOSED_PRESSURE_GAP_PA, "pressure gap {pressure}");
    assert!(flow <= IMPOSED_FLOW_GAP_KG_S, "flow gap {flow}");
}

#[test]
fn imposed_step_solves_exactly_two_stages_per_accepted_step() {
    let operating = run(imposed(40.0), None, None).unwrap();
    assert!(operating.step_reductions.is_empty());
    assert_eq!(operating.rejected_steps, 0);
    assert!(operating.samples.iter().all(|s| s.normalized_error.is_none()));
    assert!(
        operating
            .samples
            .iter()
            .all(|s| s.integrator == Integrator::TrBdf2)
    );
    assert_eq!(
        operating.implicit_stages as usize,
        2 * operating.samples.len()
    );
}

/// Newton iterations that cannot absorb the long steps of the ramp but can absorb shorter ones.
const STIFF_MAX_ITERATIONS: u32 = 8;

#[test]
fn a_newton_failure_halves_the_imposed_step_then_returns_to_it() {
    let operating = run(imposed(300.0), Some(STIFF_MAX_ITERATIONS), None).unwrap();
    assert!(
        !operating.step_reductions.is_empty(),
        "the stiff case must make Newton fail at the imposed step"
    );
    for reduction in &operating.step_reductions {
        assert_eq!(reduction.retried_seconds, reduction.failed_seconds / 2.0);
        assert!(reduction.retried_seconds >= 1.0);
    }
    assert_eq!(operating.rejected_steps as usize, operating.step_reductions.len());
    let durations: Vec<(f64, f64)> = operating
        .samples
        .iter()
        .scan(0.0, |previous, s| {
            let seconds = s.time_s - *previous;
            *previous = s.time_s;
            Some((s.time_s, seconds))
        })
        .collect();
    let first = &operating.step_reductions[0];
    let reduced = durations
        .iter()
        .position(|(time, seconds)| *time > first.time_s && *seconds < first.failed_seconds)
        .expect("a reduced step is accepted");
    assert!(
        durations[reduced..]
            .windows(2)
            .any(|pair| pair[1].1 > pair[0].1),
        "the step grows back toward the imposed value: {durations:?}"
    );
    assert_eq!(operating.samples.last().unwrap().time_s, DURATION_S);
    assert!(operating.implicit_stages as usize > 2 * operating.samples.len());
}

#[test]
fn results_at_the_output_instants_do_not_depend_on_computing_on_demand() {
    for control in [imposed(40.0), adaptive()] {
        let full = run(control, None, None).unwrap();
        let demanded = run(control, None, Some(&GRID_S)).unwrap();
        assert_eq!(full.samples.len(), demanded.samples.len());
        for (a, b) in full.samples.iter().zip(&demanded.samples) {
            assert_eq!(a.time_s, b.time_s);
            assert!(a.detailed);
            // The trajectory is the same step by step.
            assert_eq!(
                serde_json::to_string(&a.values.state).unwrap(),
                serde_json::to_string(&b.values.state).unwrap()
            );
            if GRID_S.contains(&b.time_s) {
                assert!(b.detailed);
                assert_eq!(
                    serde_json::to_string(a).unwrap(),
                    serde_json::to_string(b).unwrap(),
                    "sample at {} s",
                    a.time_s
                );
            } else {
                assert!(!b.detailed, "no detailed result at {} s", b.time_s);
            }
        }
    }
}

#[test]
fn retaining_only_the_outputs_keeps_the_grid_and_the_end_without_changing_the_trajectory() {
    for control in [imposed(40.0), adaptive()] {
        let full = run(control, None, Some(&GRID_S)).unwrap();
        let lean = run_schedule(control, None, Some(&GRID_S), false, true).unwrap();
        assert_eq!(full.accepted_steps, full.samples.len(), "default keeps every step");
        assert_eq!(lean.accepted_steps, full.accepted_steps);
        assert_eq!(lean.rejected_steps, full.rejected_steps);
        let end = full.samples.last().unwrap().time_s;
        let kept: Vec<_> = full
            .samples
            .iter()
            .filter(|s| GRID_S.contains(&s.time_s) || s.time_s == end)
            .collect();
        assert!(kept.len() < full.samples.len());
        assert_eq!(lean.samples.len(), kept.len());
        for (a, b) in kept.iter().zip(&lean.samples) {
            // Same instants, same bits: the retained samples are those of the full series.
            assert_eq!(
                serde_json::to_string(a).unwrap(),
                serde_json::to_string(b).unwrap(),
                "sample at {} s",
                a.time_s
            );
        }
    }
}

/// Measured with `STIFF_MAX_ITERATIONS` and a 300 s imposed step: Newton fails twice on the first
/// restart steps after the jump of 300 s (150 s, then 75 s), and the study used to stop there.
#[test]
fn a_newton_failure_during_the_restart_halves_the_step_instead_of_stopping_the_study() {
    let series = run_schedule(imposed(300.0), Some(STIFF_MAX_ITERATIONS), None, true, false)
        .expect("the restart window reduces its step like any other");
    let at_jump: Vec<_> = series
        .step_reductions
        .iter()
        .filter(|reduction| reduction.time_s == 300.0)
        .collect();
    assert!(!at_jump.is_empty(), "no Newton failure in the restart: {:?}", series.step_reductions);
    for reduction in &series.step_reductions {
        assert_eq!(reduction.retried_seconds, reduction.failed_seconds / 2.0);
        assert!(reduction.retried_seconds >= 1.0);
    }
    assert_eq!(series.rejected_steps as usize, series.step_reductions.len());
    assert!(series.restart_euler_steps >= 1, "{}", series.restart_euler_steps);
    assert_eq!(series.samples.last().unwrap().time_s, DURATION_S);
}
