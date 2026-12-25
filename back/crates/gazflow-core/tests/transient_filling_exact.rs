//! Filling a closed pipe has an exact pressure, whatever the profile inside.
//!
//! With negligible friction the pressure is uniform. For an ideal gas in a rigid volume `V`:
//! - isothermal, the amount of substance gives `p = p0 + R T m_in(t) / (M_in V)`,
//! - adiabatic, the first law gives `p = p0 + cp r / (cp - r) T_in m_in(t) / V`.
//!
//! The injected flow grows linearly, so `m_in` is exact as well. No GazFlow run is a reference.

use std::f64::consts::PI;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{
        CompositionCoupling, EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl,
    },
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::ThermalInput,
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientResult, Transition,
        initial_state, simulate,
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

const LENGTH_M: f64 = 1000.0;
const DIAMETER_M: f64 = 1.0;
const PRESSURE_PA: f64 = 3e6;
const INITIAL_K: f64 = 300.0;
const DURATION_S: f64 = 1200.0;
/// Injected flow at the start and at the end. It starts from the initial state, at rest: a jump
/// at the first instant would add a first-order error on the injected mass itself.
const FLOW_KG_S: [f64; 2] = [0.0, 8.0];
const CP: f64 = 2200.0;
const SPECIFIC_CONSTANT: f64 = 500.0;
const HOT_K: f64 = 340.0;

fn volume_m3() -> f64 {
    PI * DIAMETER_M.powi(2) / 4.0 * LENGTH_M
}

fn injected_kg() -> f64 {
    0.5 * (FLOW_KG_S[0] + FLOW_KG_S[1]) * DURATION_S
}

fn kelvin(value: f64) -> Temperature {
    Temperature::from_kelvin(value).unwrap()
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":LENGTH_M,
             "diameter_m":DIAMETER_M,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

fn blend() -> Composition {
    let mut fractions = *Composition::pure(Component::Hydrogen).fractions();
    fractions[Component::Hydrogen as usize] = 0.3;
    fractions[Component::Methane as usize] = 0.7;
    Composition::new(fractions).unwrap()
}

fn stamp(thermal: bool, quality: bool, solver: SolverOptions, storage: PipeStorage) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, thermal, quality, pipe_storage: storage, ..Default::default() },
        solver,
        Fingerprint::from_bytes(b"closed pipe"),
        Fingerprint::from_bytes(b"filling"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

/// Fills the pipe and returns the last accepted state.
fn fill(
    thermal: bool,
    coupling: CompositionCoupling,
    integrator: Integrator,
    seconds: f64,
    storage: PipeStorage,
) -> TransientResult {
    let network = network();
    let methane = Composition::pure(Component::Methane);
    let eos = if thermal {
        IdealGas::with_specific_gas_constant(CP, SPECIFIC_CONSTANT).unwrap()
    } else {
        IdealGas::new(5000.0).unwrap()
    };
    let mut hydraulic = SteadyConfig::new(&eos, &methane, kelvin(INITIAL_K));
    hydraulic.friction = Some(PipeFriction::Constant(1e-6));
    hydraulic.max_cell_length_m = Some(100.0);
    let rest: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":PRESSURE_PA}, "mass_injection_kg_s":{"b":0.0}
    }))
    .unwrap();
    let steady = steady::solve(
        &network,
        &rest,
        &hydraulic,
        None,
        stamp(false, false, SolverOptions::default(), storage),
    )
    .unwrap();
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    quality.injection_composition.insert("a".into(), blend());
    let heat = ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(kelvin(INITIAL_K)),
        pipe_ground_temperature_k: Default::default(),
        default_heat_transfer_w_m2_k: Some(0.0),
        pipe_heat_transfer_w_m2_k: Default::default(),
        injection_temperature_k: [("a".into(), kelvin(HOT_K))].into(),
        max_iterations: 80,
        damping: 0.8,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    };
    if thermal {
        hydraulic.thermal = Some(&heat);
    } else {
        hydraulic.quality = Some(&quality);
    }
    let config = TransientConfig::new(hydraulic);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let knot = |time_s, flow| {
        let mut conditions = rest.clone();
        conditions.pressure_pa_abs.clear();
        conditions
            .mass_injection_kg_s
            .insert("a".into(), MassFlow::from_kg_per_second(flow).unwrap());
        BoundaryKnot { time_s, transition: Transition::Linear, conditions }
    };
    let schedule =
        BoundarySchedule::new(vec![knot(0.0, FLOW_KG_S[0]), knot(DURATION_S, FLOW_KG_S[1])])
            .unwrap();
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
    let series = simulate(
        &network,
        &schedule,
        &config,
        &initial,
        DURATION_S,
        stamp(thermal, !thermal, solver, storage),
    )
    .unwrap();
    series.samples.last().unwrap().values.clone()
}

fn exact_pa(thermal: bool) -> f64 {
    let rise = if thermal {
        CP * SPECIFIC_CONSTANT / (CP - SPECIFIC_CONSTANT) * HOT_K
    } else {
        8.314_462_618 / blend().molar_mass_kg_mol() * INITIAL_K
    };
    PRESSURE_PA + rise * injected_kg() / volume_m3()
}

fn errors(thermal: bool, coupling: CompositionCoupling, steps: [f64; 4]) -> [f64; 4] {
    storage_errors(thermal, coupling, steps, PipeStorage::Isothermal)
}

fn storage_errors(
    thermal: bool,
    coupling: CompositionCoupling,
    steps: [f64; 4],
    storage: PipeStorage,
) -> [f64; 4] {
    let exact = exact_pa(thermal);
    let errors = steps.map(|seconds| {
        let last = fill(thermal, coupling, Integrator::TrBdf2, seconds, storage);
        let mass = last.state.cumulative_boundary_mass_kg;
        assert!((mass - injected_kg()).abs() < 1e-9 * injected_kg(), "{mass} kg");
        (last.state.pressure_pa_abs["b"] - exact).abs()
    });
    println!("thermal {thermal} {coupling:?} {storage:?} {steps:?} s: {errors:?} Pa of {exact} Pa");
    errors
}

const STEPS_S: [f64; 4] = [120.0, 60.0, 30.0, 15.0];

fn orders(errors: [f64; 4]) -> [f64; 3] {
    [0, 1, 2].map(|i| (errors[i] / errors[i + 1]).log2())
}

fn assert_order_one(errors: [f64; 4]) {
    let orders = orders(errors);
    assert!(orders.iter().all(|order| (0.8..1.2).contains(order)), "{orders:?}");
}

/// Once its flows agree with the hydraulics, the parcel transport is exact here at any step.
#[test]
fn the_isothermal_filling_gives_the_exact_pressure_at_any_step() {
    assert_order_one(errors(false, CompositionCoupling::Lagged, STEPS_S));
    let predicted = errors(false, CompositionCoupling::Predicted, STEPS_S);
    assert!(predicted.iter().all(|error| *error < 5.0), "{predicted:?}");
}

#[test]
fn the_adiabatic_filling_converges_to_the_exact_pressure_with_order_two() {
    assert_order_one(errors(true, CompositionCoupling::Lagged, STEPS_S));
    let predicted = orders(errors(true, CompositionCoupling::Predicted, STEPS_S));
    assert!(predicted.iter().all(|order| *order > 1.7), "{predicted:?}");
}

/// Default relaxed storage with the coupled thermal model and `U = 0`: the stage follows the
/// isentrope, like the parcel transport, which no longer adds the work a second time.
#[test]
fn the_relaxed_adiabatic_filling_keeps_order_two_without_degrading() {
    let isothermal = errors(true, CompositionCoupling::Predicted, STEPS_S);
    let relaxed = storage_errors(
        true,
        CompositionCoupling::Predicted,
        STEPS_S,
        PipeStorage::ThermalRelaxation,
    );
    let lagged = storage_errors(
        true,
        CompositionCoupling::Lagged,
        STEPS_S,
        PipeStorage::ThermalRelaxation,
    );
    println!("relaxed orders: predicted {:?}, lagged {:?}", orders(relaxed), orders(lagged));
    assert!(orders(relaxed).iter().all(|order| *order > 1.7), "{relaxed:?}");
    assert!(relaxed.iter().zip(isothermal).all(|(new, old)| *new <= old), "{relaxed:?}");
}
