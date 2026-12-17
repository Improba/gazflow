//! Refined 200-cell comparison at unchanged physical thresholds. See docs/science/validation/transient/b13.
use std::collections::BTreeMap;
use std::time::Instant;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ErrorEstimator, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, Transition, initial_state,
        simulate_observed_with_diagnostics,
    },
    units::Temperature,
};
use serde::Serialize;
use serde_json::{Value, json};

fn knot(index: u32) -> BoundaryKnot {
    let time_s = f64::from(index) * 10.0;
    let demand = if index <= 3 {
        2.0 + time_s / 15.0
    } else {
        (4.0 - (time_s - 30.0) / 10.0).max(-2.0)
    };
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6},
        "mass_injection_kg_s":{"b":-demand}
    }))
    .unwrap();
    BoundaryKnot {
        time_s,
        conditions,
        transition: if index == 0 { Transition::Hold } else { Transition::Linear },
    }
}

fn probe(sample: &TimedSample) -> Value {
    let points = &sample.values.state.pipes["line"];
    let profile = |value: fn(&gazflow_core::transient::PipePointState) -> f64| {
        points
            .iter()
            .enumerate()
            .map(|(i, point)| (i.to_string(), value(point)))
            .collect::<BTreeMap<_, _>>()
    };
    json!({
        "time_s": sample.time_s,
        "pressure_pa_abs": profile(|p| p.pressure_pa_abs),
        "mass_flow_kg_s": profile(|p| p.mass_flow_kg_s),
        "linepack_kg": sample.values.linepack_kg,
    })
}

#[derive(Serialize)]
struct Step {
    time_s: f64,
    normalized_error: Option<f64>,
    cumulative_balance_kg: f64,
    integrator: Integrator,
}

fn main() {
    rayon::ThreadPoolBuilder::new().num_threads(1).build_global().unwrap();
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":500.0,
                  "diameter_m":0.8,"roughness_m":0.0}]
    }))
    .unwrap();
    let schedule = BoundarySchedule::new((0..=12).map(knot).collect()).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(2.5);
    let config = TransientConfig::new(hydraulic);
    let stamp = |step_control| {
        ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control,
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let steady = solve(&network, &knot(0).conditions, &config.hydraulic, None, stamp(StepControl::default()))
        .unwrap();
    let initial = initial_state(&network, &config, &steady).unwrap();
    let mut runs = Vec::new();
    for (name, adaptive, max_seconds, error_estimator) in [
        ("default", true, 5.0, ErrorEstimator::StepDoubling),
        ("embedded", true, 5.0, ErrorEstimator::Embedded),
        ("coarse", false, 0.03125, ErrorEstimator::StepDoubling),
        ("fine", false, 0.015625, ErrorEstimator::StepDoubling),
    ] {
        let control = StepControl {
            adaptive,
            max_seconds,
            min_seconds: 0.0125,
            error_estimator,
            ..Default::default()
        };
        let provenance = stamp(control);
        let mut steps = Vec::new();
        let start = Instant::now();
        let result = simulate_observed_with_diagnostics(
            &network,
            &schedule,
            &config,
            &initial,
            120.0,
            provenance,
            |s| steps.push(Step {
                time_s: s.time_s,
                normalized_error: s.normalized_error,
                cumulative_balance_kg: s.values.state.cumulative_balance_error_kg,
                integrator: s.integrator,
            }),
        );
        let duration_ms = start.elapsed().as_secs_f64() * 1e3;
        let mut row = json!({
            "name":name, "control":control, "steps":steps, "duration_ms":duration_ms,
        });
        match result {
            Ok(series) => {
                let samples: Vec<_> = series.samples.iter()
                    .filter(|s| s.time_s % 10.0 == 0.0)
                    .map(probe)
                    .collect();
                row["detail"] = json!({
                    "accepted_steps":series.accepted_steps,
                    "rejected_steps":series.rejected_steps,
                    "implicit_stages":series.implicit_stages,
                    "restart_euler_steps":series.restart_euler_steps,
                    "step_reductions":series.step_reductions,
                    "samples":samples,
                });
            }
            Err(failure) => {
                row["error"] = json!(failure.error.to_string());
                row["diagnostics"] = json!(failure.diagnostics);
            }
        }
        runs.push(row);
    }
    println!("{}", json!({"cells":200, "network":network, "schedule":schedule, "runs":runs}));
}
