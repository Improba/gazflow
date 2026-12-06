//! Gas described by global properties (no molar composition): mixing law, normal-volume
//! conversion, and mass and energy closure on a Y.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::{GlobalGas, GlobalGasSet, QualityInput},
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
    units::{Pressure, ReferenceConditions, Temperature},
};
use serde_json::{Value, json};

/// Source A is the published `source_1` of GasLib-4197.
const A: [f64; 7] = [0.0186007, 0.82619, 34_204_032.0, 4_684_849.0, 188.83519, 0.0, 0.0];
const A_CP: [f64; 3] = [31.78009, -0.00965, 7e-5];
/// Source B is a heavier gas, chosen to differ from A on every property.
const B: [f64; 7] = [0.0217, 0.9741, 39_500_000.0, 4_510_000.0, 215.6, 0.0, 0.0];
const B_CP: [f64; 3] = [33.9, -0.0101, 8.1e-5];

fn source(p: [f64; 7], cp: [f64; 3]) -> Value {
    json!({
        "molar_mass_kg_mol": p[0], "normal_density_kg_m3": p[1], "calorific_value_j_m3": p[2],
        "pseudocritical_pressure_pa_abs": p[3], "pseudocritical_temperature_k": p[4],
        "heat_capacity_coefficients": cp
    })
}

fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"id":id,"kind":"pipe","from":from,"to":to,"length_m":20000.0,
        "diameter_m":0.5,"roughness_m":0.00015,"heat_transfer_w_m2_k":0.0})
}

fn y_network() -> Value {
    json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"entry","elevation_m":0.0},
            {"id":"join","kind":"interior","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges": [pipe("left","a","join"), pipe("right","b","join"), pipe("stem","join","exit")],
        "gas_sources": {"a": source(A, A_CP), "b": source(B, B_CP)}
    })
}

fn quality() -> QualityInput {
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.mole_fraction_tolerance = 1e-13;
    input
}

fn run(net: Value, conditions: Value) -> Result<Solution<SteadyResult>, SolveError> {
    run_with(net, conditions, quality())
}

fn run_with(
    net: Value,
    conditions: Value,
    input: QualityInput,
) -> Result<Solution<SteadyResult>, SolveError> {
    let network: Network = serde_json::from_value(net.clone()).unwrap();
    let boundary: SimulationConditions = serde_json::from_value(conditions.clone()).unwrap();
    // The nominal pseudo-critical EOS only selects the Papay form: the constants of the
    // local mixture replace its own.
    let eos = PseudoCritical::new(
        Pressure::from_pascals(4.6e6).unwrap(),
        Temperature::from_kelvin(190.0).unwrap(),
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut gas = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(285.0).unwrap());
    gas.friction = Some(PipeFriction::Constant(0.012));
    // Required: the viscosity correlation reads GERG constituents, not source slots.
    gas.constant_viscosity_pa_s = Some(1.1e-5);
    gas.quality = Some(&input);
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        SolverOptions {
            relative_tolerance: 1e-11,
            continuity_tolerance: 1e-14,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(conditions, &input)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    steady::solve(&network, &boundary, &gas, None, stamp)
}

fn rel(actual: f64, expected: f64) -> f64 {
    ((actual - expected) / expected).abs()
}

/// Mixture properties from the molar formula, written independently of the implementation.
struct Expected {
    m: f64,
    rho_n: f64,
    gross_mol: f64,
    gross_kg: f64,
    gross_m3: f64,
    pc: f64,
    tc: f64,
    cp: [f64; 3],
}

fn expected(n_a: f64, n_b: f64) -> Expected {
    let (xa, xb) = (n_a / (n_a + n_b), n_b / (n_a + n_b));
    let m = xa * A[0] + xb * B[0];
    // Normal volume per mole is the molar-weighted quantity; the density follows from it.
    let v = xa * A[0] / A[1] + xb * B[0] / B[1];
    let h = xa * A[2] * A[0] / A[1] + xb * B[2] * B[0] / B[1];
    Expected {
        m,
        rho_n: m / v,
        gross_mol: h,
        gross_kg: h / m,
        gross_m3: h / v,
        pc: xa * A[3] + xb * B[3],
        tc: xa * A[4] + xb * B[4],
        cp: std::array::from_fn(|i| xa * A_CP[i] + xb * B_CP[i]),
    }
}

fn set() -> GlobalGasSet {
    let gas = |p: [f64; 7], cp| GlobalGas {
        molar_mass_kg_mol: p[0],
        normal_density_kg_m3: p[1],
        calorific_value_j_m3: p[2],
        pseudocritical_pressure_pa: p[3],
        pseudocritical_temperature_k: p[4],
        heat_capacity_coefficients: cp,
    };
    GlobalGasSet::new(vec![("a".into(), gas(A, A_CP)), ("b".into(), gas(B, B_CP))]).unwrap()
}

fn assert_mixture(m: &gazflow_core::quality::GlobalMixture, e: &Expected) {
    assert!(rel(m.molar_mass_kg_mol, e.m) < 1e-12);
    assert!(rel(m.normal_density_kg_m3, e.rho_n) < 1e-12);
    assert!(rel(m.gross_j_mol, e.gross_mol) < 1e-12);
    assert!(rel(m.gross_j_kg, e.gross_kg) < 1e-12);
    assert!(rel(m.gross_j_m3, e.gross_m3) < 1e-12);
    assert!(rel(m.pseudocritical_pressure_pa, e.pc) < 1e-12);
    assert!(rel(m.pseudocritical_temperature_k, e.tc) < 1e-12);
    for i in 0..3 {
        assert!(rel(m.heat_capacity_coefficients[i], e.cp[i]) < 1e-12, "cp {i}");
    }
}

/// (a) The law itself: weights are the molar flows, not the mass flows.
#[test]
fn mixing_law_is_exact_against_the_molar_formula() {
    let (m_a, m_b) = (30.0, 20.0);
    let (n_a, n_b) = (m_a / A[0], m_b / B[0]);
    let mixture = set().mix_molar_flows(&[n_a, n_b]).unwrap();
    assert_mixture(&mixture, &expected(n_a, n_b));
    // A mass weighting would give a different molar mass: the test discriminates.
    let by_mass = (m_a * A[0] + m_b * B[0]) / (m_a + m_b);
    assert!(rel(mixture.molar_mass_kg_mol, by_mass) > 1e-3);
}

/// (a) End to end: the nodal mixing of the Y gives the same mixture at the exit.
#[test]
fn y_junction_mixes_by_molar_flow_through_the_quality_transport() {
    let (m_a, m_b) = (30.0, 20.0);
    let result = run(
        y_network(),
        json!({"pressure_pa_abs":{"exit":5e6},
               "mass_injection_kg_s":{"a":m_a,"b":m_b}}),
    )
    .unwrap();
    let quality = result.values().quality.as_ref().unwrap();
    let global = quality.global_gas.as_ref().unwrap();
    assert_eq!(global.source_ids, ["a", "b"]);
    assert_mixture(&global.node_mixtures["exit"], &expected(m_a / A[0], m_b / B[0]));
    assert_mixture(&global.node_mixtures["join"], &expected(m_a / A[0], m_b / B[0]));
    // Each entry keeps its own gas.
    assert_mixture(&global.node_mixtures["a"], &expected(1.0, 0.0));
    assert_mixture(&global.node_mixtures["b"], &expected(0.0, 1.0));
}

/// (b) A withdrawal in normal volume is converted with the local mixture's normal density.
#[test]
fn normal_volume_withdrawal_uses_the_normal_density_of_the_local_mixture() {
    let normal = ReferenceConditions::default();
    let volume = 60.0 / 0.9;
    let m_b = 20.0;
    let result = run(
        y_network(),
        json!({"pressure_pa_abs":{"a":6e6},
               "mass_injection_kg_s":{"b":m_b},
               "normal_volume_flow":{"exit":{"value":-volume,"reference":normal}}}),
    )
    .unwrap();
    let state = result.values();
    let rho = state.normal_density_kg_m3["exit"];
    let global = state.quality.as_ref().unwrap().global_gas.as_ref().unwrap();
    // The conversion density is that of the mixture reaching the exit, not a source density.
    assert!(rel(rho, global.node_mixtures["exit"].normal_density_kg_m3) < 1e-12);
    assert!(rho > A[1] && rho < B[1], "{rho}");
    assert!(rel(-state.net_injection_kg_s["exit"], volume * rho) < 1e-12);
    // The share of B follows from the mass balance with the converted withdrawal.
    let m_a = volume * rho - m_b;
    assert!(rel(state.net_injection_kg_s["a"], m_a) < 1e-10);
    assert_mixture(&global.node_mixtures["exit"], &expected(m_a / A[0], m_b / B[0]));
}

/// (c) Mass and energy are closed on the Y.
#[test]
fn y_closes_mass_and_energy_balances() {
    let (m_a, m_b) = (30.0, 20.0);
    let result = run(
        y_network(),
        json!({"pressure_pa_abs":{"exit":5e6},
               "mass_injection_kg_s":{"a":m_a,"b":m_b}}),
    )
    .unwrap();
    let state = result.values();
    let quality = state.quality.as_ref().unwrap();
    assert!(state.net_injection_kg_s.values().sum::<f64>().abs() < 1e-12);
    assert!(rel(-state.net_injection_kg_s["exit"], m_a + m_b) < 1e-12);
    // Energy entering with each source, from its own gross calorific value per kilogram.
    let energy_in = m_a * A[2] / A[1] + m_b * B[2] / B[1];
    assert!(rel(quality.delivered_energy_w["exit"], energy_in) < 1e-12);
    let stem = state.energy_flow_w.as_ref().unwrap()["stem"];
    assert!(rel(stem, energy_in) < 1e-12);
    let left = state.energy_flow_w.as_ref().unwrap()["left"];
    let right = state.energy_flow_w.as_ref().unwrap()["right"];
    assert!(rel(left + right, stem) < 1e-12);
    // Energy balance in moles of normal volume: delivered volume at the metering density.
    let volume = quality.delivery_volume_m3_s["exit"].unwrap();
    let mixture = &quality.global_gas.as_ref().unwrap().node_mixtures["exit"];
    assert!(rel(volume * mixture.gross_j_m3, energy_in) < 1e-12);
}

/// Study assumption: a node that injects without being a source needs a declared gas, and it
/// takes that of the named source. The mixture reaching the exit then follows the molar law.
#[test]
fn injection_gas_gives_a_non_source_injector_the_declared_source_gas() {
    let (m_a, m_b, m_x) = (30.0, 20.0, 10.0);
    let conditions = json!({"pressure_pa_abs":{"exit":5e6},
        "mass_injection_kg_s":{"a":m_a,"b":m_b,"join":m_x}});
    // Without a declaration the injection of `join` has no gas: the error is kept.
    let error = run(y_network(), conditions.clone()).unwrap_err();
    assert!(format!("{error:?}").contains("join: positive gas injection requires a composition"));
    // An unknown or non-source target, or a source borrowing a gas, is refused.
    for (node, target) in [("join", "stem"), ("join", "nowhere"), ("a", "b"), ("nowhere", "a")] {
        let mut input = quality();
        input.injection_gas.insert(node.into(), target.into());
        assert!(run_with(y_network(), conditions.clone(), input).is_err(), "{node}->{target}");
    }
    let mut input = quality();
    input.injection_gas.insert("join".into(), "b".into());
    let result = run_with(y_network(), conditions, input).unwrap();
    let global = result.values().quality.as_ref().unwrap().global_gas.as_ref().unwrap();
    // `join` receives B's gas on top of the inflow of the two branches: moles of B add up.
    assert_mixture(
        &global.node_mixtures["exit"],
        &expected(m_a / A[0], m_b / B[0] + m_x / B[0]),
    );
}
