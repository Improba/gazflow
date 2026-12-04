use gazflow_core::{
    elements::pipe::IsothermalGas,
    gas::{
        composition::{Component, Composition},
        eos::{Gerg2008, IdealGas},
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    real::{Dual2, Real},
    units::Temperature,
};

fn temperature(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

#[test]
fn station_head_and_directional_derivatives_match_independent_gaslib_and_ideal_points() {
    let c = Composition::pure(Component::Methane);
    let g = IsothermalGas::new(&Gerg2008, &c, temperature(300.));
    let state = g.suction(2.5e6, 300.).unwrap();
    let outlet = 3_226_574.514_298_237;
    assert!((state.head(outlet).unwrap() - 39_220.170_56).abs() < 1e-8);
    assert!(
        (state
            .discharge_temperature(outlet, 0.840_431_167_36)
            .unwrap()
            - 322.662_023_298_217_44)
            .abs()
            < 1e-8
    );
    let ideal = IdealGas::new(2200.).unwrap();
    let g = IsothermalGas::new(&ideal, &c, temperature(300.));
    let p = Dual2::<1>::variable(3e6, 0);
    let state = g.suction(p, Dual2::from_f64(300.)).unwrap();
    let equal = state.head(Dual2::from_f64(3e6)).unwrap();
    let rho = state.density_kg_m3.value();
    let k = state.isentropic_exponent.value();
    assert_eq!(equal.value(), 0.);
    assert!((equal.gradient()[0] + 1. / rho).abs() < 1e-11);
    let curvature = (2. - 1. / k) / (rho * 3e6);
    assert!((equal.hessian()[0][0] / curvature - 1.).abs() < 1e-8);
}

#[test]
fn ideal_enthalpy_mixing_conserves_energy_and_differentiates_inlet_mass() {
    let c = Composition::pure(Component::Methane);
    let eos = IdealGas::new(2200.).unwrap();
    let g = IsothermalGas::new(&eos, &c, temperature(300.));
    let x = Dual2::<1>::variable(2., 0);
    let d = Dual2::<1>::from_f64;
    let mix = g
        .mixed_temperature_from_states(
            d(2.4e6),
            &[(x, d(2.5e6), d(280.)), (d(3.), d(3e6), d(330.))],
        )
        .unwrap();
    // T=(280x+990)/(x+3); ideal h depends on T alone, including after throttling.
    assert!((mix.value() - 310.).abs() < 1e-11);
    assert!((mix.gradient()[0] + 6.).abs() < 1e-7);
    assert!((mix.hessian()[0][0] - 2.4).abs() < 1e-6);
    assert!(
        g.mixed_temperature_from_states(2e6, &[(0., 2e6, 300.)])
            .is_err()
    );
}

#[test]
fn fixed_temperature_table_rejects_an_off_isotherm_stage() {
    let c = Composition::pure(Component::Methane);
    let ideal = IdealGas::new(2200.).unwrap();
    let spec = TableSpec {
        pressure: GridAxis::new(2e6, 4e6, 9).unwrap(),
        temperature: TemperatureGrid::Isothermal(temperature(300.)),
        sources: vec![c],
        simplex_degree: 0,
    };
    let table = GasTable::build(&ideal, &spec).unwrap();
    let g = IsothermalGas::new(&ideal, &c, temperature(300.))
        .with_table(&table, &[1.])
        .unwrap();
    assert!(g.suction(3e6, 300.).is_ok());
    assert!(g.suction(3e6, 301.).is_err());
}

#[test]
fn gerg_throttle_and_mix_recovers_the_incoming_enthalpy_flux() {
    use gazflow_core::{gas::eos::Eos, units::Pressure};
    let c = Composition::pure(Component::Methane);
    let g = IsothermalGas::new(&Gerg2008, &c, temperature(300.));
    let streams = [(2.5, 6.0e6, 340.), (4.0, 3.0e6, 295.)];
    let mixed = g.mixed_temperature_from_states(2.5e6, &streams).unwrap();
    let h = |p, t| {
        Gerg2008
            .evaluate(Pressure::from_pascals(p).unwrap(), temperature(t), &c)
            .unwrap()
            .values
            .enthalpy_j_kg
    };
    let input = streams.iter().map(|&(m, p, t)| m * h(p, t)).sum::<f64>();
    assert!((input - 6.5 * h(2.5e6, mixed)).abs() < 1e-6);
    let weighted_temperature = (2.5 * 340. + 4. * 295.) / 6.5;
    assert!((weighted_temperature - mixed).abs() > 1.);
}

#[test]
fn thermal_interpolant_supplies_the_station_temperature_derivative() {
    let c = Composition::pure(Component::Methane);
    let spec = TableSpec {
        pressure: GridAxis::new(1e6, 5e6, 13).unwrap(),
        temperature: TemperatureGrid::Thermal(GridAxis::new(280., 330., 11).unwrap()),
        sources: vec![c],
        simplex_degree: 0,
    };
    let table = GasTable::build(&Gerg2008, &spec).unwrap();
    let g = IsothermalGas::new(&Gerg2008, &c, temperature(300.))
        .with_table(&table, &[1.])
        .unwrap();
    let head = |t: f64| g.suction(2.75e6, t).unwrap().head(3.2e6).unwrap();
    let point = g
        .suction(Dual2::<1>::from_f64(2.75e6), Dual2::variable(305.2, 0))
        .unwrap()
        .head(Dual2::from_f64(3.2e6))
        .unwrap();
    let h = 0.01;
    let lo = head(305.2 - h);
    let hi = head(305.2 + h);
    assert!((point.gradient()[0] - (hi - lo) / (2. * h)).abs() < 1e-5);
    assert!((point.hessian()[0][0] - (hi + lo - 2. * head(305.2)) / (h * h)).abs() < 2e-6);
}
