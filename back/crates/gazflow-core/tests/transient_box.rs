//! Independent SI witnesses for the implicit box and the shared pipe partition.

use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    real::{Dual, Real},
    transient::{
        mesh::PipeMesh,
        pipe::{PipeHistory, PipePorts, euler_box},
    },
    units::Temperature,
};
use std::f64::consts::FRAC_PI_4;

const RS: f64 = 500.0; // Prescribed ideal benchmark gas.
const TEMPERATURE_K: f64 = 300.0;
const CHI: f64 = RS * TEMPERATURE_K;

fn fixture() -> PipeCell {
    PipeCell {
        length_m: 2_000.0,
        diameter_m: 0.8,
        roughness_m: 0.0,
        elevation_change_m: 0.0,
        efficiency: 1.0,
        friction: PipeFriction::Frictionless,
    }
}

fn benchmark_gas<'a>(
    eos: &'a IdealGas,
    composition: &'a Composition,
) -> IsothermalGas<'a, IdealGas> {
    IsothermalGas::new(
        eos,
        composition,
        Temperature::from_kelvin(TEMPERATURE_K).unwrap(),
    )
    .with_constant_viscosity(1.0e-5)
    .unwrap()
}

fn compare(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() <= tolerance,
        "{value} != {expected} ± {tolerance}"
    );
}

#[test]
fn one_euler_box_keeps_stored_density_and_includes_signed_inertia() {
    let eos = IdealGas::with_specific_gas_constant(3.5 * RS, RS).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = benchmark_gas(&eos, &composition);
    let cell = fixture();
    let area = FRAC_PI_4 * cell.diameter_m.powi(2);
    let current = PipePorts {
        pressure_pa_abs: [3e6; 2],
        mass_flow_kg_s: [10.0, 7.0],
    };
    let previous = PipeHistory {
        density_kg_m3: [19.8; 2],
        mass_flow_kg_s: [4.0; 2],
    };
    let dt = 20.0;
    let residual = euler_box(&cell, current, previous, dt, &gas, false).unwrap();
    // rho^n is deliberately different despite equal current pressures.
    let stored_mass_change = area * cell.length_m * 0.2;
    compare(
        residual.continuity_kg_s,
        stored_mass_change / dt + 7.0 - 10.0,
        1e-12,
    );
    compare(
        residual.momentum_pa_squared,
        -(3e6 * cell.length_m / (area * dt)) * 9.0,
        1e-6,
    );
}

#[test]
fn static_box_matches_exponentially_fitted_steady_pipe_when_sloped() {
    let eos = IdealGas::with_specific_gas_constant(3.5 * RS, RS).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = benchmark_gas(&eos, &composition);
    let mut template = fixture();
    template.friction = PipeFriction::Constant(0.018);
    let inlet = 4e6;
    let mass = 9.0_f64;
    let area = FRAC_PI_4 * template.diameter_m.powi(2);
    for elevation_m in [0.0, 150.0] {
        let cell = PipeCell {
            elevation_change_m: elevation_m,
            ..template
        };
        let s = 2.0 * 9.80665 * elevation_m / CHI;
        let length = if s == 0.0 {
            cell.length_m
        } else {
            cell.length_m * s.exp_m1() / s
        };
        let q = CHI * 0.018 * mass.powi(2) * length / (cell.diameter_m * area.powi(2));
        let outlet = ((inlet * inlet - q) * (-s).exp()).sqrt();
        let ports = PipePorts {
            pressure_pa_abs: [inlet, outlet],
            mass_flow_kg_s: [mass; 2],
        };
        let previous = PipeHistory {
            density_kg_m3: [inlet / CHI, outlet / CHI],
            mass_flow_kg_s: [mass; 2],
        };
        let now = euler_box(&cell, ports, previous, 30.0, &gas, false).unwrap();
        let steady = cell.residual(&[inlet, outlet, mass], &gas).unwrap();
        compare(now.continuity_kg_s, 0.0, 2e-13);
        compare(now.momentum_pa_squared / inlet.powi(2), 0.0, 1e-13);
        compare(
            (now.momentum_pa_squared - steady) / inlet.powi(2),
            0.0,
            1e-14,
        );
    }
}

#[test]
fn reversing_a_pipe_preserves_mass_and_reweights_exponential_momentum() {
    let eos = IdealGas::with_specific_gas_constant(3.5 * RS, RS).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = benchmark_gas(&eos, &composition);
    let cell = PipeCell {
        elevation_change_m: 150.0,
        friction: PipeFriction::Constant(0.018),
        ..fixture()
    };
    let reverse_cell = PipeCell {
        elevation_change_m: -cell.elevation_change_m,
        ..cell
    };
    let direct = PipePorts {
        pressure_pa_abs: [4e6, 3.8e6],
        mass_flow_kg_s: [6.0, 9.0],
    };
    let reverse = PipePorts {
        pressure_pa_abs: [3.8e6, 4e6],
        mass_flow_kg_s: [-9.0, -6.0],
    };
    let old = PipeHistory {
        density_kg_m3: [26.5, 25.2],
        mass_flow_kg_s: [5.0, 7.0],
    };
    let reverse_old = PipeHistory {
        density_kg_m3: [25.2, 26.5],
        mass_flow_kg_s: [-7.0, -5.0],
    };
    for convective in [false, true] {
        let a = euler_box(&cell, direct, old, 60.0, &gas, convective).unwrap();
        let b = euler_box(&reverse_cell, reverse, reverse_old, 60.0, &gas, convective).unwrap();
        compare(a.continuity_kg_s, b.continuity_kg_s, 1e-11);
        let s = 2.0 * 9.80665 * cell.elevation_change_m / CHI;
        compare(
            b.momentum_pa_squared / a.momentum_pa_squared,
            -(-s).exp(),
            2e-13,
        );
    }
}

#[test]
fn euler_box_differentiates_both_port_flows_and_pressures() {
    let eos = IdealGas::with_specific_gas_constant(3.5 * RS, RS).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = benchmark_gas(&eos, &composition);
    let cell = fixture();
    let ports = PipePorts {
        pressure_pa_abs: [Dual::<4>::variable(3e6, 0), Dual::<4>::variable(3e6, 1)],
        mass_flow_kg_s: [Dual::<4>::variable(0.0, 2), Dual::<4>::variable(0.0, 3)],
    };
    let previous = PipeHistory {
        density_kg_m3: [20.0; 2],
        mass_flow_kg_s: [0.0; 2],
    };
    let dt = 15.0;
    let area = FRAC_PI_4 * cell.diameter_m.powi(2);
    let result = euler_box(&cell, ports, previous, dt, &gas, false).unwrap();
    let density_coefficient = area * cell.length_m / (2.0 * dt * CHI);
    let inertia = -3e6 * cell.length_m / (area * dt);
    for (value, expected) in result.continuity_kg_s.gradient().iter().zip([
        density_coefficient,
        density_coefficient,
        -1.0,
        1.0,
    ]) {
        compare(*value, expected, 1e-15);
    }
    for (value, expected) in result
        .momentum_pa_squared
        .gradient()
        .iter()
        .zip([6e6, -6e6, inertia, inertia])
    {
        compare(*value, expected, expected.abs() * 2e-15);
    }
    compare(result.continuity_kg_s.value(), 0.0, 1e-14);
    compare(result.momentum_pa_squared.value(), 0.0, 1e-14);
}

#[test]
fn the_common_mesh_keeps_two_ports_even_for_a_short_pipe() {
    let short = PipeMesh::new(4.0, -1.0, Some(1_000.0)).unwrap();
    assert_eq!(short.cell_count(), 1);
    assert_eq!(short.point_count(), 2);
    let long = PipeMesh::new(1_500.0, 75.0, Some(600.0)).unwrap();
    assert_eq!(long.cell_count(), 3);
    assert_eq!(long.point_count(), 4);
    assert_eq!(long.cell_length_m(), 500.0);
    assert_eq!(long.cell_elevation_change_m(), 25.0);
}

#[test]
fn short_cell_keeps_linepack_when_its_momentum_is_quasi_steady() {
    use gazflow_core::transient::pipe::{MomentumModel, euler_box_with_momentum};

    let eos = IdealGas::with_specific_gas_constant(3.5 * RS, RS).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = benchmark_gas(&eos, &composition);
    let cell = PipeCell {
        length_m: 4.0,
        ..fixture()
    };
    let area = FRAC_PI_4 * cell.diameter_m.powi(2);
    let old = PipeHistory {
        density_kg_m3: [20.0; 2],
        mass_flow_kg_s: [0.0; 2],
    };
    let pressure = 3e6 + 75_000.0;
    let seconds = 2.0;
    let incoming = area * cell.length_m * 0.5 / seconds;
    let fill = PipePorts {
        pressure_pa_abs: [pressure; 2],
        mass_flow_kg_s: [incoming, 0.0],
    };
    let received =
        euler_box_with_momentum(&cell, fill, old, seconds, &gas, MomentumModel::QuasiSteady)
            .unwrap();
    compare(received.continuity_kg_s, 0.0, 1e-14);
    compare(received.momentum_pa_squared, 0.0, 1e-14);
    let filled = PipeHistory::from_ports(fill, &gas).unwrap();
    compare(
        filled.linepack_kg(&cell).unwrap() - old.linepack_kg(&cell).unwrap(),
        seconds * incoming,
        1e-14,
    );

    let isolated = PipePorts {
        mass_flow_kg_s: [0.0; 2],
        ..fill
    };
    let impossible = euler_box_with_momentum(
        &cell,
        isolated,
        old,
        seconds,
        &gas,
        MomentumModel::QuasiSteady,
    )
    .unwrap();
    compare(impossible.continuity_kg_s, incoming, 1e-14);
    compare(impossible.momentum_pa_squared, 0.0, 1e-14);
    let retained = PipePorts {
        pressure_pa_abs: [3e6; 2],
        ..isolated
    };
    let preserved = euler_box_with_momentum(
        &cell,
        retained,
        old,
        seconds,
        &gas,
        MomentumModel::QuasiSteady,
    )
    .unwrap();
    compare(preserved.continuity_kg_s, 0.0, 1e-14);
}
