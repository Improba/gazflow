//! Restart after a declared discontinuity: a run of growing implicit Euler steps smooths the
//! front before TR-BDF2 resumes, in the adaptive and in the imposed-step modes.
//!
//! The witness is the instantaneous closure of `transient_acoustics`: a frictionless pipe held at
//! `MEAN_PRESSURE` upstream, a demand of 2 kg/s downstream that drops to zero at once. The
//! Joukowsky jump is exact, so the plateau level and the overshoot behind the front are known.

use std::f64::consts::FRAC_PI_4;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientSeries, Transition,
        initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::json;

const LENGTH: f64 = 1_000.0;
const DIAMETER: f64 = 0.8;
const MEAN_PRESSURE: f64 = 3e6;
const CHI: f64 = 150_000.0;
const FLOW: f64 = 2.0;

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0}]
    }))
    .unwrap()
}

fn conditions(demand: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":MEAN_PRESSURE},"mass_injection_kg_s":{"b":-demand}
    }))
    .unwrap()
}

struct Measure {
    /// Largest pressure in the pipe above the exact plateau, over the Joukowsky jump.
    peak_excess: f64,
    /// Largest total variation of `p` along the pipe over the Joukowsky jump.
    variation: f64,
    /// Final downstream jump over the exact one.
    jump: f64,
    accepted: usize,
    rechecks: u32,
    after_closure: usize,
    euler_after_closure: usize,
}

/// Closes the demand at `closure_s` and follows the front until just before its reflection.
fn closure(control: StepControl, cells: usize, closure_s: f64, step_s: f64, horizon_s: f64, smooth: bool) -> Measure {
    let n = network();
    let flowing = conditions(FLOW);
    let closed = conditions(0.0);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(LENGTH / cells as f64);
    let config = TransientConfig::new(hydraulic);
    let stamp = |solver: SolverOptions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                // Analytic isothermal reference: the storage law is pinned.
                pipe_storage: PipeStorage::Isothermal,
                ..Default::default()
            },
            solver,
            Fingerprint::from_bytes(b"restart fixture"),
            Fingerprint::from_bytes(b"restart conditions"),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let steady = solve(&n, &flowing, &config.hydraulic, None, stamp(SolverOptions::default()))
        .unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let knot = |time_s, conditions: &SimulationConditions, transition| BoundaryKnot {
        time_s,
        conditions: conditions.clone(),
        transition,
    };
    // Declared discontinuity at `closure_s`, or a smooth ramp of the demand ending there.
    let closing = if smooth { Transition::Linear } else { Transition::Hold };
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &flowing, Transition::Hold),
        knot(closure_s, &closed, closing),
    ])
    .unwrap();
    let sound = CHI.sqrt();
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: control,
        ..Default::default()
    };
    // The imposed step tiles the interval only for some horizons: take the first that does.
    let mut failures = std::collections::BTreeMap::new();
    let series: TransientSeries = (0..64)
        .find_map(|k| {
            let end = closure_s + horizon_s + f64::from(k) * 0.03125 * step_s;
            simulate(&n, &schedule, &config, &initial, end, stamp(solver))
                .inspect_err(|err| *failures.entry(err.to_string()).or_insert(0_u32) += 1)
                .ok()
        })
        .unwrap_or_else(|| {
            panic!("all 64 horizons failed with {cells} cells, dt={step_s} s: {failures:?}")
        });
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let exact_jump = sound * FLOW / area;
    let mut measure = Measure {
        peak_excess: f64::MIN,
        variation: 0.0,
        jump: 0.0,
        accepted: series.samples.len(),
        rechecks: series.embedded_rechecks,
        after_closure: 0,
        euler_after_closure: 0,
    };
    // The pipe is at its steady profile before the closure: the plateau is that level plus the jump.
    let reference = initial.pipes["line"]
        .iter()
        .map(|q| q.pressure_pa_abs)
        .fold(f64::MIN, f64::max);
    let level = reference + exact_jump;
    for sample in series.samples.iter().filter(|s| s.time_s > closure_s && s.time_s <= closure_s + 0.97 * LENGTH / sound) {
        measure.after_closure += 1;
        if sample.integrator == Integrator::ImplicitEuler {
            measure.euler_after_closure += 1;
        }
        let pipe = &sample.values.state.pipes["line"];
        let variation: f64 = pipe
            .windows(2)
            .map(|pair| (pair[1].pressure_pa_abs - pair[0].pressure_pa_abs).abs())
            .sum();
        measure.variation = measure.variation.max(variation / exact_jump);
        let highest = pipe.iter().map(|q| q.pressure_pa_abs).fold(f64::MIN, f64::max);
        measure.peak_excess = measure.peak_excess.max((highest - level) / exact_jump);
        measure.jump = (sample.values.state.pressure_pa_abs["b"] - reference) / exact_jump;
    }
    measure
}

fn adaptive(max_seconds: f64) -> StepControl {
    StepControl {
        adaptive: true,
        min_seconds: 1e-4,
        max_seconds,
        relative_tolerance: 10.0,
        ..Default::default()
    }
}

fn imposed(seconds: f64) -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: seconds / 64.0,
        max_seconds: seconds,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn arrival() -> f64 {
    LENGTH / CHI.sqrt()
}

/// (name, control, cells, step, whole steps simulated after the closure).
fn cases() -> Vec<(&'static str, StepControl, usize, f64, f64)> {
    let dt = |steps: f64| arrival() / steps;
    vec![
        ("imposed 120/68", imposed(dt(68.0)), 120, dt(68.0), 66.0),
        ("imposed 60/25", imposed(dt(25.0)), 60, dt(25.0), 24.0),
        ("imposed 60/20", imposed(dt(20.0)), 60, dt(20.0), 19.0),
        ("adaptive 120/20", adaptive(dt(20.0)), 120, dt(20.0), 19.0),
        ("adaptive 60/10", adaptive(dt(10.0)), 60, dt(10.0), 9.0),
    ]
}

/// Measured before the Euler run, with one Euler step at the discontinuity, for the same cases:
/// (peak excess, variation / jump, accepted steps) = imposed 120/68 (0.1775, 1.5207, 77),
/// imposed 60/25 (0.1998, 1.6661, 35), imposed 60/20 (0.2052, 1.7231, 30),
/// adaptive 120/20 (0.1749, 1.6636, 30), adaptive 60/10 (0.1470, 1.4865, 20).
const ACCEPTED_BEFORE: [usize; 5] = [77, 35, 30, 30, 20];

/// Measured with the Euler run: peak excess below 0.0022 (imposed) and 0.0176 (adaptive), total
/// variation below 1.0049 and 1.0472. The bounds are those values rounded up; never relax them.
const IMPOSED_PEAK: f64 = 0.003;
const IMPOSED_VARIATION: f64 = 1.005;
const ADAPTIVE_PEAK: f64 = 0.018;
const ADAPTIVE_VARIATION: f64 = 1.05;

#[test]
fn the_euler_run_removes_the_closure_overshoot_without_more_steps() {
    check_discontinuity(Default::default());
}

#[test]
fn b13_estimators_euler_restart() {
    check_discontinuity(gazflow_core::options::ErrorEstimator::Embedded);
}

fn check_discontinuity(estimator: gazflow_core::options::ErrorEstimator) {
    for (index, (name, mut control, cells, dt, count)) in cases().into_iter().enumerate() {
        if !estimator.is_default() && !control.adaptive {
            continue;
        }
        control.error_estimator = estimator;
        let m = closure(control, cells, 9.98 * dt, dt, count * dt, false);
        eprintln!(
            "{name}: peak {:.4} variation {:.4} jump {:.4} accepted {} euler {} rechecks {}",
            m.peak_excess, m.variation, m.jump, m.accepted, m.euler_after_closure, m.rechecks
        );
        if estimator.is_default() {
            assert_eq!(m.rechecks, 0);
        } else if cells == 120 {
            assert!(m.rechecks > 0, "the front must exercise the independent recheck");
        }
        let (peak, variation) = if control.adaptive {
            (ADAPTIVE_PEAK, ADAPTIVE_VARIATION)
        } else {
            (IMPOSED_PEAK, IMPOSED_VARIATION)
        };
        assert!((m.jump - 1.0).abs() < 0.01, "{name}: jump ratio {}", m.jump);
        assert!(m.peak_excess <= peak, "{name}: peak excess {}", m.peak_excess);
        assert!(m.variation <= variation, "{name}: variation {}", m.variation);
        assert!(
            m.accepted as f64 <= 1.05 * ACCEPTED_BEFORE[index] as f64,
            "{name}: {} accepted steps against {}",
            m.accepted,
            ACCEPTED_BEFORE[index]
        );
        // The run is a few Euler steps, decided by the front, and TR-BDF2 resumes after it.
        assert!(m.euler_after_closure >= 2, "{name}: {} Euler steps", m.euler_after_closure);
        assert!(m.euler_after_closure < m.after_closure, "{name}: TR-BDF2 never resumes");
    }
}

#[test]
fn without_a_discontinuity_no_euler_step_is_taken() {
    for (name, control, cells, dt, count) in cases() {
        let m = closure(control, cells, 9.98 * dt, dt, count * dt, true);
        assert_eq!(m.euler_after_closure, 0, "{name}");
    }
}
