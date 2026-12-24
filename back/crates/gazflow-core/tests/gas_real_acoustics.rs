//! Real-gas isothermal sound speed used by the transient model (audit T6).
//!
//! The transient storage term and its CFL bound use `c_T = (∂ρ/∂p)_T^(−1/2)`, not
//! `√(ZRT/M)`. Both differ by several percent in dense methane: these tests lock the
//! choice at the gas-property level and through the public default mesh, without
//! touching the transient solver.

use std::collections::BTreeMap;

use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008, IdealGas};
use gazflow_core::network::Network;
use gazflow_core::options::SolverOptions;
use gazflow_core::steady::SteadyConfig;
use gazflow_core::transient::mesh::default_max_cell_length_m;
use gazflow_core::units::{Pressure, Temperature};

// Exact R = N_A k_B, BIPM SI Brochure (9th ed.), §2.2.
const R: f64 = 8.314_462_618_153_24;
const PRESSURE_PA: f64 = 70e5;
const TEMPERATURE_K: f64 = 288.15;

fn density(gas: &Composition, pressure_pa: f64) -> f64 {
    Gerg2008
        .evaluate(
            Pressure::from_pascals(pressure_pa).unwrap(),
            Temperature::from_kelvin(TEMPERATURE_K).unwrap(),
            gas,
        )
        .unwrap()
        .values
        .density_kg_m3
}

#[test]
fn isothermal_sound_speed_of_dense_methane_is_not_sqrt_zrt() {
    let methane = Composition::pure(Component::Methane);
    let state = Gerg2008
        .evaluate(
            Pressure::from_pascals(PRESSURE_PA).unwrap(),
            Temperature::from_kelvin(TEMPERATURE_K).unwrap(),
            &methane,
        )
        .unwrap();
    let c_t = state.density_gradient.pressure.recip().sqrt();
    // Independent slope: central difference of the published density.
    let h = 100.0;
    let slope =
        (density(&methane, PRESSURE_PA + h) - density(&methane, PRESSURE_PA - h)) / (2.0 * h);
    let c_fd = slope.recip().sqrt();
    assert!((c_t / c_fd - 1.0).abs() < 1e-6, "{c_t} vs {c_fd}");
    let z = state.values.compressibility;
    let c_zrt = (z * R * TEMPERATURE_K / methane.molar_mass_kg_mol()).sqrt();
    let ratio = c_t / c_zrt;
    println!(
        "CH₄ 70 bar 288.15 K: Z = {z:.5}, c_T = {c_t:.2} m/s, √(ZRT/M) = {c_zrt:.2} m/s, \
         ratio {ratio:.4}, adiabatic w = {:.2} m/s",
        state.values.speed_of_sound_m_s
    );
    // c_T lies at least 4 % below √(ZRT/M) and below the adiabatic sound speed.
    assert!(ratio < 0.96 && ratio > 0.90, "{ratio}");
    assert!(c_t < state.values.speed_of_sound_m_s);
}

#[test]
fn default_transient_mesh_follows_the_real_gas_isothermal_sound_speed() {
    let methane = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(TEMPERATURE_K).unwrap();
    let network = Network {
        nodes: Vec::new(),
        elements: Vec::new(),
        gas_sources: BTreeMap::new(),
    };
    let solver = SolverOptions::default();
    let cell = |eos: &(dyn Eos + Sync)| {
        default_max_cell_length_m(
            &network,
            &SteadyConfig::new(eos, &methane, temperature),
            &solver,
            &[PRESSURE_PA],
        )
        .unwrap()
    };
    let state = Gerg2008
        .evaluate(
            Pressure::from_pascals(PRESSURE_PA).unwrap(),
            temperature,
            &methane,
        )
        .unwrap();
    let c_t = state.density_gradient.pressure.recip().sqrt();
    // An ideal gas with Rₛ = ZR/M has exactly c = √(ZRT/M) at this state.
    let z = state.values.compressibility;
    let ideal =
        IdealGas::with_specific_gas_constant(2_200.0, z * R / methane.molar_mass_kg_mol()).unwrap();
    let c_zrt = (z * R * TEMPERATURE_K / methane.molar_mass_kg_mol()).sqrt();
    // The mesh length is proportional to the sound speed seen by the transient model.
    let ratio = cell(&Gerg2008) / cell(&ideal);
    assert!(
        (ratio / (c_t / c_zrt) - 1.0).abs() < 1e-9,
        "{ratio} vs {}",
        c_t / c_zrt
    );
    assert!(ratio < 0.96, "{ratio}");
}
