//! Exact comparison with the general table path, including all four Newton lanes.
use super::*;
use crate::{
    gas::{
        composition::Component,
        eos::Gerg2008,
        table::{GridAxis, TableSpec, TemperatureGrid},
    },
    options::FrictionLaw,
    real::{Dual, Dual2},
    transient::pipe::{
        MomentumModel, PipeHistory, PipePorts, euler_box, inverse_cfl_bound_seconds,
    },
};

fn table(temperature: TemperatureGrid, gas: Composition, nodes: usize) -> GasTable {
    GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, nodes).unwrap(),
            temperature,
            sources: vec![gas],
            simplex_degree: 0,
        },
    )
    .unwrap()
}

fn general<'a>(
    temperature: Temperature,
    mixture: &'a Composition,
    table: &'a GasTable,
) -> IsothermalGas<'a, Gerg2008> {
    let mut gas = IsothermalGas::new(&Gerg2008, mixture, temperature)
        .with_table(table, &[1.0])
        .unwrap();
    gas.pressure_spline = None;
    gas.prepared_viscosity = None;
    gas
}

fn bits<const N: usize>(actual: Dual<N>, expected: Dual<N>) {
    assert_eq!(actual.value().to_bits(), expected.value().to_bits());
    assert_eq!(
        actual.gradient().map(f64::to_bits),
        expected.gradient().map(f64::to_bits)
    );
}

#[test]
fn pressure_row_matches_axes_extension_and_nonunit_seeds() {
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mix = Composition::pure(Component::Methane);
    let grid = table(TemperatureGrid::Isothermal(t), mix, 121);
    let fast = IsothermalGas::new(&Gerg2008, &mix, t)
        .with_table(&grid, &[1.0])
        .unwrap();
    let slow = general(t, &mix, &grid);
    assert!(fast.pressure_spline.is_some());
    assert!(fast.prepared_viscosity.is_some());
    for i in -1..=241 {
        let pa = if i < 0 {
            90_000.0
        } else {
            1e5 + f64::from(i) * 103_750.0
        };
        assert_eq!(
            fast.density_only(pa).unwrap().to_bits(),
            slow.density_only(pa).unwrap().to_bits()
        );
        assert_eq!(fast.density(pa), slow.density(pa));
        let p = Dual::<1>::variable(pa, 0);
        bits(fast.density_only(p).unwrap(), slow.density_only(p).unwrap());
        let p = Dual::<4>::variable(pa, 1) + Dual::<4>::variable(0.0, 0) * Dual::from_f64(-1.17e6);
        bits(fast.density_only(p).unwrap(), slow.density_only(p).unwrap());
        let p = Dual2::<1>::variable(pa, 0);
        let a = fast.density_only(p).unwrap();
        let b = slow.density_only(p).unwrap();
        assert_eq!(a.hessian()[0][0].to_bits(), b.hessian()[0][0].to_bits());
    }
    for pa in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(
            fast.density_only(pa).unwrap_err(),
            slow.density_only(pa).unwrap_err()
        );
        assert_eq!(fast.density(pa).unwrap_err(), slow.density(pa).unwrap_err());
        assert_eq!(
            fast.dynamic_viscosity(pa).unwrap_err(),
            slow.dynamic_viscosity(pa).unwrap_err()
        );
    }
}

#[test]
fn closed_box_residual_gradient_cfl_and_diagnostics_are_unchanged() {
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mix = Composition::pure(Component::Methane);
    let grid = table(TemperatureGrid::Isothermal(t), mix, 121);
    let fast = IsothermalGas::new(&Gerg2008, &mix, t)
        .with_table(&grid, &[1.0])
        .unwrap();
    let slow = general(t, &mix, &grid);
    let cell = PipeCell {
        length_m: 2_000.,
        diameter_m: 0.8,
        roughness_m: 1e-5,
        elevation_change_m: -21.,
        efficiency: 0.95,
        friction: PipeFriction::Dynamic(FrictionLaw::ColebrookWhite),
    };
    for q in [-30., -0.02, -0.0, 0.0, 0.02, 30.] {
        let ports = PipePorts {
            pressure_pa_abs: [6.012345e6, 5.981234e6],
            mass_flow_kg_s: [q, 1.01 * q],
        };
        let history = PipeHistory::from_ports(ports, &slow).unwrap();
        let [a, b] = ports.pressure_pa_abs;
        let [l, r] = ports.mass_flow_kg_s;
        let dual = PipePorts {
            pressure_pa_abs: [Dual::<4>::variable(a, 0), Dual::variable(b, 1)],
            mass_flow_kg_s: [Dual::variable(l, 2), Dual::variable(r, 3)],
        };
        for convective in [false, true] {
            let model = MomentumModel::Inertial { convective };
            let bound = |gas| {
                inverse_cfl_bound_seconds(&cell, ports, gas, model)
                    .unwrap()
                    .to_bits()
            };
            assert_eq!(bound(&fast), bound(&slow));
            let x = euler_box(&cell, dual, history, 75., &fast, convective).unwrap();
            let y = euler_box(&cell, dual, history, 75., &slow, convective).unwrap();
            bits(x.momentum_pa_squared, y.momentum_pa_squared);
            bits(x.continuity_kg_s, y.continuity_kg_s);
            assert_eq!(
                euler_box(&cell, ports, history, 75., &fast, convective),
                euler_box(&cell, ports, history, 75., &slow, convective)
            );
        }
        let state = [a, b, q];
        assert_eq!(
            cell.diagnostics(&state, &fast),
            cell.diagnostics(&state, &slow)
        );
    }
}

#[test]
fn validation_rebinding_and_viscosity_override_remain_effective() {
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mix = Composition::pure(Component::Methane);
    let grid = table(TemperatureGrid::Isothermal(t), mix, 7);
    let gas = || IsothermalGas::new(&Gerg2008, &mix, t);
    assert!(gas().with_table(&grid, &[0.25]).is_err());
    let other = Temperature::from_kelvin(289.).unwrap();
    assert!(
        IsothermalGas::new(&Gerg2008, &mix, other)
            .with_table(&grid, &[1.])
            .is_err()
    );
    let thermal = table(
        TemperatureGrid::Thermal(GridAxis::new(270., 300., 5).unwrap()),
        mix,
        7,
    );
    let fixed = gas()
        .with_constant_viscosity(1.23e-5)
        .unwrap()
        .with_table(&grid, &[1.])
        .unwrap();
    assert_eq!(fixed.dynamic_viscosity(40.).unwrap(), 1.23e-5);
    let rebound = fixed.with_table(&thermal, &[1.]).unwrap();
    assert!(rebound.pressure_spline.is_none());
    assert!(rebound.prepared_viscosity.is_none());
    assert_eq!(
        rebound.density_only(6e6),
        general(t, &mix, &thermal).density_only(6e6)
    );
    let blend = Composition::methane_hydrogen(0.1).unwrap();
    assert!(LeeGonzalezEakin::prepare(t, &blend).is_none());
}
