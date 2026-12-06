//! The embedded error estimator of TR-BDF2 against step doubling on a meshed network.
//!
//! Both estimators run the transient of `transient_reference` at several tolerances and are
//! compared with a tight step-doubling run at the breakpoints of the schedule, where every run
//! has a sample. The deviation is reported relative to the requested tolerance.

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ErrorEstimator, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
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

const KNOTS: [f64; 3] = [300.0, 900.0, 1_200.0];

struct Run {
    steps: usize,
    rejected: u32,
    stages: u32,
    /// Pressures, flows and linepack at the breakpoints.
    probes: Vec<[f64; 5]>,
}

fn run(estimator: ErrorEstimator, relative_tolerance: f64, max_seconds: f64) -> Run {
    let n = network();
    let start = conditions(-6.0, -4.0);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.max_cell_length_m = Some(1_000.0);
    let config = TransientConfig::new(hydraulic);
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive: true,
                    min_seconds: 0.5,
                    max_seconds,
                    relative_tolerance,
                    max_step_ratio: 4.0,
                    error_estimator: estimator,
                    ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let steady = solve(&n, &start, &config.hydraulic, None, stamp(&start)).unwrap();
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
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &start, Transition::Hold),
        knot(300.0, &peak, Transition::Linear),
        knot(900.0, &start, Transition::Linear),
    ])
    .unwrap();
    let series = simulate(&n, &schedule, &config, &initial, 1_200.0, stamp(&start)).unwrap();
    let probes = KNOTS
        .iter()
        .map(|&time| {
            let sample = series
                .samples
                .iter()
                .find(|sample| sample.time_s == time)
                .expect("a sample at each breakpoint");
            let state = &sample.values.state;
            [
                state.pressure_pa_abs["c"],
                state.pressure_pa_abs["d"],
                state.pipes["ab"].last().unwrap().mass_flow_kg_s,
                state.pipes["bd"][1].mass_flow_kg_s,
                sample.values.linepack_kg,
            ]
        })
        .collect();
    Run {
        steps: series.samples.len(),
        rejected: series.rejected_steps,
        stages: series.implicit_stages,
        probes,
    }
}

/// Largest relative deviation at the breakpoints, in units of the requested tolerance.
fn deviation(run: &Run, reference: &Run, tolerance: f64) -> f64 {
    run.probes
        .iter()
        .zip(&reference.probes)
        .flat_map(|(a, b)| a.iter().zip(b))
        .map(|(a, b)| (a - b).abs() / b.abs() / tolerance)
        .fold(0.0, f64::max)
}

#[test]
fn embedded_estimator_tracks_step_doubling_within_the_requested_tolerance() {
    for tolerance in [1e-1, 5e-2, 3e-2] {
        let doubling = run(ErrorEstimator::StepDoubling, tolerance, 40.0);
        let embedded = run(ErrorEstimator::Embedded, tolerance, 40.0);
        let gap = deviation(&embedded, &doubling, tolerance);
        eprintln!(
            "ESTIMATOR rtol={tolerance:e} doubling steps={} rejected={} stages={} | embedded steps={} rejected={} stages={} | gap={gap:.3e} tolerances",
            doubling.steps, doubling.rejected, doubling.stages, embedded.steps, embedded.rejected, embedded.stages
        );
        assert!(gap <= 1.0, "trajectories differ by {gap} tolerances at rtol {tolerance}");
        assert!(embedded.stages < doubling.stages);
        assert!(embedded.rejected <= doubling.rejected + embedded.steps as u32 / 4 + 2);
    }
}
