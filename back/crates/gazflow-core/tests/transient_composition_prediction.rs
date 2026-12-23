//! Predicting the composition seen by the hydraulic stages removes the one-step lag of the
//! parcel coupling. Checked by refining the step on a pipe crossed by a hydrogen blend.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{
        CompositionCoupling, EosModel, Integrator, ModelOptions, SolverOptions, StepControl,
    },
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientResult, Transition,
        initial_state, simulate,
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

const DURATION_S: f64 = 1200.0;

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":20_000.0,
             "diameter_m":0.3,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

fn conditions(demand_kg_s: f64) -> SimulationConditions {
    let mut conditions: SimulationConditions =
        serde_json::from_value(json!({"pressure_pa_abs":{"a":3e6}})).unwrap();
    conditions.mass_injection_kg_s.insert(
        "b".into(),
        MassFlow::from_kg_per_second(-demand_kg_s).unwrap(),
    );
    conditions
}

fn stamp(network: &Network, solver: SolverOptions, quality: bool) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, quality, ..Default::default() },
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(b"ramp"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

/// Injects a blend with 30 % hydrogen into a methane pipe while the demand grows.
fn run(coupling: CompositionCoupling, integrator: Integrator, seconds: f64) -> TransientResult {
    let network = network();
    let methane = Composition::pure(Component::Methane);
    let mut fractions = *Composition::pure(Component::Hydrogen).fractions();
    fractions[Component::Hydrogen as usize] = 0.3;
    fractions[Component::Methane as usize] = 0.7;
    let blend = Composition::new(fractions).unwrap();
    let eos = IdealGas::new(5000.0).unwrap();
    let mut hydraulic =
        SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(1000.0);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    let solver = SolverOptions {
        relative_tolerance: 1e-11,
        integrator,
        composition_coupling: coupling,
        step_control: StepControl {
            adaptive: false,
            max_seconds: seconds,
            ..Default::default()
        },
        ..Default::default()
    };
    let steady = steady::solve(
        &network,
        &conditions(4.0),
        &hydraulic,
        None,
        stamp(&network, SolverOptions::default(), false),
    )
    .unwrap();
    input.injection_composition.insert("a".into(), blend);
    hydraulic.quality = Some(&input);
    let config = TransientConfig::new(hydraulic);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let knot = |time_s, demand| BoundaryKnot {
        time_s,
        transition: Transition::Linear,
        conditions: conditions(demand),
    };
    let schedule =
        BoundarySchedule::new(vec![knot(0.0, 4.0), knot(DURATION_S, 5.0)]).unwrap();
    let series = simulate(
        &network,
        &schedule,
        &config,
        &initial,
        DURATION_S,
        stamp(&network, solver, true),
    )
    .unwrap();
    series.samples.last().unwrap().values.clone()
}

fn outlet_pressure(result: &TransientResult) -> f64 {
    result.state.pressure_pa_abs["b"]
}

#[test]
fn the_prediction_cuts_the_step_error_and_keeps_the_balances() {
    let reference = outlet_pressure(&run(
        CompositionCoupling::Predicted,
        Integrator::TrBdf2,
        6.0,
    ));
    let errors = |coupling| {
        [120.0, 60.0, 30.0].map(|seconds| {
            let result = run(coupling, Integrator::TrBdf2, seconds);
            let quality = result.quality.as_ref().unwrap();
            assert!(quality.balance.mass_residual_kg().abs() < 1e-7);
            assert!(quality.pipe_linepack_error_kg["p"].abs() < 1e-7);
            (outlet_pressure(&result) - reference).abs()
        })
    };
    let lagged = errors(CompositionCoupling::Lagged);
    let predicted = errors(CompositionCoupling::Predicted);
    println!("lagged {lagged:?} Pa, predicted {predicted:?} Pa");
    for (late, early) in lagged.iter().zip(predicted) {
        assert!(early < 0.2 * late, "{early} Pa against {late} Pa");
    }
    // One order lost by the lag: halving the step only halves its error.
    assert!(lagged[1] > 0.4 * lagged[0] && lagged[2] > 0.4 * lagged[1]);
}

#[test]
fn the_prediction_is_the_default_and_the_stamp_always_names_the_coupling() {
    let default = SolverOptions::default();
    assert_eq!(default.composition_coupling, CompositionCoupling::Predicted);
    for (coupling, name) in [
        (CompositionCoupling::Predicted, "predicted"),
        (CompositionCoupling::Lagged, "lagged"),
    ] {
        let options = SolverOptions { composition_coupling: coupling, ..default };
        let text = serde_json::to_string(&options).unwrap();
        assert!(text.contains(&format!(r#""composition_coupling":"{name}""#)));
        assert_eq!(serde_json::from_str::<SolverOptions>(&text).unwrap(), options);
    }
}
