//! Stationary pipe convection and the discrete equilibrium of a convective start.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{self, BoundaryKnot, BoundarySchedule, TransientConfig, Transition},
    units::Temperature,
};
use serde_json::json;
use std::f64::consts::PI;

const LENGTH_M: f64 = 1_000.0;
const DIAMETER_M: f64 = 0.8;
const INLET_PA: f64 = 3e6;
const RS: f64 = 500.0;
const T_K: f64 = 300.0;
const DARCY: f64 = 0.02;

fn fixture(flow_kg_s: f64) -> (Network, SimulationConditions) {
    let network = serde_json::from_value(json!({
        "nodes": [
            {"id": "inlet", "kind": "entry", "elevation_m": 0.0},
            {"id": "outlet", "kind": "exit", "elevation_m": 0.0}
        ],
        "edges": [
            {"kind": "pipe", "id": "pipe", "from": "inlet", "to": "outlet",
             "length_m": LENGTH_M, "diameter_m": DIAMETER_M, "roughness_m": 0.0}
        ]
    }))
    .unwrap();
    let conditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"inlet": INLET_PA},
        "mass_injection_kg_s": {"outlet": -flow_kg_s}
    }))
    .unwrap();
    (network, conditions)
}

fn config<'a>(eos: &'a IdealGas, mixture: &'a Composition) -> SteadyConfig<'a> {
    let mut config = SteadyConfig::new(eos, mixture, Temperature::from_kelvin(T_K).unwrap());
    config.friction = Some(PipeFriction::Constant(DARCY));
    config.max_cell_length_m = Some(100.0);
    config
}

fn stamp(network: &Network, conditions: &SimulationConditions, convective_term: bool) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term,
            ..ModelOptions::default()
        },
        SolverOptions {
            relative_tolerance: 1e-12,
            step_control: StepControl {
                adaptive: false,
                max_seconds: 10.0,
                ..StepControl::default()
            },
            ..SolverOptions::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

#[test]
fn convection_changes_the_low_velocity_outlet_pressure_by_less_than_two_millipascals() {
    let (network, conditions) = fixture(10.0);
    let eos = IdealGas::with_specific_gas_constant(1750.0, RS).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = config(&eos, &mixture);
    let outlet = |convective_term| {
        steady::solve(
            &network,
            &conditions,
            &config,
            None,
            stamp(&network, &conditions, convective_term),
        )
        .unwrap()
        .values()
        .pressure_pa_abs["outlet"]
    };

    let difference = outlet(false) - outlet(true);
    assert!(difference > 0.0 && difference < 0.002, "{difference} Pa");
}

// For horizontal ideal-gas flow, rho = p/chi and the momentum flux is p + k/p.
// Integrate (1 - k/p²) dp/dx = -lambda*k/(2*D*p) independently of the pipe boxes.
fn reference_outlet(flow_kg_s: f64, steps: u32) -> f64 {
    let area = PI * DIAMETER_M.powi(2) / 4.0;
    let k = RS * T_K * (flow_kg_s / area).powi(2);
    let slope = |p: f64| -DARCY * k / (2.0 * DIAMETER_M * p * (1.0 - k / p.powi(2)));
    let dx = LENGTH_M / f64::from(steps);
    let mut p = INLET_PA;
    for _ in 0..steps {
        let a = slope(p);
        let b = slope(p + dx * a / 2.0);
        let c = slope(p + dx * b / 2.0);
        let d = slope(p + dx * c);
        p += dx * (a + 2.0 * b + 2.0 * c + d) / 6.0;
    }
    p
}

#[test]
fn fast_convective_steady_flow_matches_the_ode_and_starts_in_discrete_equilibrium() {
    let flow = 450.0;
    let (network, conditions) = fixture(flow);
    let eos = IdealGas::with_specific_gas_constant(1750.0, RS).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = TransientConfig::new(config(&eos, &mixture));
    let model = stamp(&network, &conditions, true);
    let stationary = |stamp| {
        steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap()
    };
    let convective = stationary(model.clone());
    let plain = stationary(stamp(&network, &conditions, false));
    assert!(convective.stamp().model_options().convective_term);
    let reference = reference_outlet(flow, 10_000);
    assert!((reference - reference_outlet(flow, 20_000)).abs() < 1e-5);
    let error = convective.values().pressure_pa_abs["outlet"] - reference;
    assert!(error.abs() < 1.0, "{error} Pa");
    assert!((plain.values().pressure_pa_abs["outlet"] - reference).abs() > 10_000.0);

    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        conditions,
        transition: Transition::Hold,
    }])
    .unwrap();
    let initial = transient::initial_state(&network, &config, &convective).unwrap();
    let run =
        transient::simulate(&network, &schedule, &config, &initial, 10.0, model.clone()).unwrap();
    assert!(
        run.initial_equilibrium.is_equilibrium,
        "{:?}",
        run.initial_equilibrium
    );
    let first = &run.samples[0].values.state;
    for (after, before) in first.pipes["pipe"].iter().zip(&initial.pipes["pipe"]) {
        assert!((after.pressure_pa_abs - before.pressure_pa_abs).abs() < 1e-5);
        assert!((after.mass_flow_kg_s - before.mass_flow_kg_s).abs() < 1e-9);
    }

    let initial = transient::initial_state(&network, &config, &plain).unwrap();
    let run = transient::simulate(&network, &schedule, &config, &initial, 10.0, model).unwrap();
    assert!(!run.initial_equilibrium.is_equilibrium);
    let first = &run.samples[0].values.state;
    assert!((first.pressure_pa_abs["outlet"] - initial.pressure_pa_abs["outlet"]).abs() > 100.0);
}
