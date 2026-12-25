//! Near roundoff, the mass defect of each cell is absorbed by the next step instead of adding up.

use std::f64::consts::FRAC_PI_4;

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, IdealGas},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, TransientState, TransientStepper, initial_state},
    units::Temperature,
};
use serde_json::json;

const LENGTH: f64 = 60_000.0;
const DIAMETER: f64 = 0.8;
const CELLS: usize = 6;
const STEP: f64 = 150.0;

fn strict(integrator: Integrator) -> SolverOptions {
    SolverOptions {
        relative_tolerance: 2e-13,
        continuity_tolerance: 1e-14,
        integrator,
        ..Default::default()
    }
}

fn demand(time_s: f64) -> SimulationConditions {
    let q = 40.0 + 15.0 * (time_s / 7000.0).sin();
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":5e6},"mass_injection_kg_s":{"b":-q}
    }))
    .unwrap()
}

fn masses(state: &TransientState) -> Vec<[f64; 2]> {
    let half = 0.5 * FRAC_PI_4 * DIAMETER * DIAMETER * (LENGTH / CELLS as f64);
    state.pipes["line"]
        .windows(2)
        .map(|p| [half * p[0].density_kg_m3, half * p[1].density_kg_m3])
        .collect()
}

fn outflow(state: &TransientState) -> Vec<f64> {
    state.pipes["line"]
        .windows(2)
        .map(|p| p[1].mass_flow_kg_s - p[0].mass_flow_kg_s)
        .collect()
}

struct Run {
    /// Independent running defect of every cell, from published values only.
    summed: Vec<f64>,
    /// Largest absolute network defect met at a step end.
    peak: f64,
    last: TransientState,
}

fn run(eos: &(dyn Eos + Sync), model: EosModel, options: SolverOptions, steps: usize, carry: bool) -> Run {
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":1e-5}]
    }))
    .unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(eos, &mixture, Temperature::from_kelvin(288.15).unwrap());
    hydraulic.max_cell_length_m = Some(LENGTH / CELLS as f64);
    let config = TransientConfig::new(hydraulic);
    let stamp = |solver| {
        ModelStamp::new(
            ModelOptions { eos: model, ..Default::default() },
            solver,
            Fingerprint::from_bytes(b"mass carry"),
            Fingerprint::from_bytes(b"mass carry demand"),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let steady = solve(&network, &demand(0.0), &config.hydraulic, None, stamp(options)).unwrap();
    let mut state = initial_state(&network, &config, &steady).unwrap();
    let mut stepper = TransientStepper::new(&network, &config);
    let mut summed = vec![0.0; CELLS];
    let mut peak: f64 = 0.0;
    for step in 0..steps {
        let start = step as f64 * STEP;
        let next = if options.integrator == Integrator::ImplicitEuler {
            stepper.euler(&demand(start + STEP), &state, STEP, stamp(options)).unwrap()
        } else {
            let middle = demand(start + (2.0 - std::f64::consts::SQRT_2) * STEP);
            stepper.tr_bdf2(&middle, &demand(start + STEP), &state, STEP, stamp(options)).unwrap()
        }
        .values()
        .state
        .clone();
        if options.integrator == Integrator::ImplicitEuler {
            let (old, new, out) = (masses(&state), masses(&next), outflow(&next));
            for i in 0..CELLS {
                summed[i] += (new[i][0] - old[i][0]) + (new[i][1] - old[i][1]) + STEP * out[i];
            }
        }
        state = next;
        if step == 1 && !state.pipe_mass_defect_kg.is_empty() {
            let reread: TransientState =
                serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
            assert_eq!(reread.pipe_mass_defect_kg, state.pipe_mass_defect_kg);
            for bad in [vec![0.0; CELLS - 1], vec![f64::NAN; CELLS]] {
                let mut broken = state.clone();
                broken.pipe_mass_defect_kg.insert("line".into(), bad);
                let next = demand(start + 2.0 * STEP);
                assert!(stepper.euler(&next, &broken, STEP, stamp(options)).is_err());
            }
        }
        if !carry {
            state.pipe_mass_defect_kg.clear();
        }
        peak = peak.max(state.cumulative_balance_error_kg.abs());
    }
    Run { summed, peak, last: state }
}

#[test]
fn a_cell_defect_never_exceeds_its_last_step() {
    let ideal = IdealGas::with_specific_gas_constant(518.28, 288.15).unwrap();
    for (eos, model) in [(&Gerg2008 as &(dyn Eos + Sync), EosModel::Gerg2008), (&ideal, EosModel::IdealGas)] {
        let result = run(eos, model, strict(Integrator::ImplicitEuler), 600, true);
        let left = &result.last.pipe_mass_defect_kg["line"];
        assert_eq!(left.len(), CELLS);
        for ((defect, summed), mass) in left.iter().zip(&result.summed).zip(masses(&result.last)) {
            let mass = mass[0] + mass[1];
            // 600 steps later, one continuity request still bounds the whole history.
            assert!(defect.abs() <= CARRIED_DEFECT * mass, "{defect:e} for {mass}");
            assert!((defect - summed).abs() <= 1e-15 * mass, "{defect:e} {summed:e}");
        }
    }
}

/// Largest network defect allowed with the carry: one continuity request on the whole stock,
/// the bound that `a_cell_defect_never_exceeds_its_last_step` checks cell by cell, whatever the
/// number of steps.
const CARRIED_DEFECT: f64 = 4.0 * 1e-14;

#[test]
fn both_schemes_keep_the_carried_defect_under_one_request() {
    for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
        let with = run(&Gerg2008, EosModel::Gerg2008, strict(integrator), 600, true);
        let without = run(&Gerg2008, EosModel::Gerg2008, strict(integrator), 600, false);
        let stock: f64 = masses(&with.last).iter().map(|m| m[0] + m[1]).sum();
        println!(
            "{integrator:?}: {:e} kg against {:e} kg, ceiling {:e} kg",
            with.peak,
            without.peak,
            CARRIED_DEFECT * stock
        );
        // The carry never makes the balance worse, and bounds the defect by one request.
        assert!(with.peak <= without.peak);
        assert!(with.peak <= CARRIED_DEFECT * stock);
        // Without the carry nothing bounds the sum of 600 requests; the signed defects of
        // successive steps mostly cancel and the measured peaks stay under the same ceiling
        // (Euler 2.0e-8 kg, TR-BDF2 2.6e-9 kg for 4.4e-8 kg). Their ratio to the carried peak
        // depends on the storage law: 1.2 with TR-BDF2 and the default thermal relaxation,
        // 11.6 with the isothermal storage.
        assert!(without.peak <= CARRIED_DEFECT * stock);
        for (a, b) in with.last.pipes["line"].iter().zip(&without.last.pipes["line"]) {
            assert!((a.pressure_pa_abs - b.pressure_pa_abs).abs() < 1e-3);
            assert!((a.mass_flow_kg_s - b.mass_flow_kg_s).abs() < 1e-7);
        }
    }
}

#[test]
fn default_tolerances_never_publish_a_defect() {
    for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
        let options = SolverOptions { integrator, ..Default::default() };
        let state = run(&Gerg2008, EosModel::Gerg2008, options, 3, true).last;
        assert!(state.pipe_mass_defect_kg.is_empty());
        assert!(!serde_json::to_string(&state).unwrap().contains("defect"));
    }
}
