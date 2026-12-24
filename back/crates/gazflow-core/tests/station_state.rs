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
    // The ideal-gas closed form is kept as the starting point of the enthalpy balance.
    assert!(
        (state
            .ideal_discharge_temperature(outlet, 0.840_431_167_36)
            .unwrap()
            - 322.662_023_298_217_44)
            .abs()
            < 1e-8
    );
    // First law with GERG enthalpy; the exact s-then-h GERG inversion gives 322.068_857_773_648_9 K
    // (back/oracles/nist-gerg/compression.cpp). The 0.5 mK gap comes from the closed-form head.
    let discharge = g
        .discharge_temperature(state, outlet, 0.840_431_167_36)
        .unwrap();
    assert!((discharge - 322.068_857_773_648_9).abs() < 1e-3, "{discharge}");
    assert!((discharge - 322.069_326_018_4).abs() < 1e-6, "{discharge}");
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

/// Natural gas of the station audit: CH₄ 0.89, N₂ 0.02, CO₂ 0.015, C₂H₆ 0.065, C₃H₈ 0.01.
fn audit_natural_gas() -> Composition {
    use Component::*;
    Composition::from_components([
        (Methane, 0.89),
        (Nitrogen, 0.02),
        (CarbonDioxide, 0.015),
        (Ethane, 0.065),
        (Propane, 0.01),
    ])
    .unwrap()
}

#[test]
fn discharge_temperature_closes_the_first_law_at_transport_pressure() {
    use gazflow_core::elements::station::thermo::exact_gerg_compression;
    use gazflow_core::gas::eos::Eos;
    use gazflow_core::units::Pressure;
    let (p1, p2, t1, eta) = (5e6, 7e6, 288.15, 0.80);
    let pa = |p| Pressure::from_pascals(p).unwrap();
    for c in [
        audit_natural_gas(),
        gazflow_core::gas::composition::Preset::GazH.composition(),
    ] {
        let g = IsothermalGas::new(&Gerg2008, &c, temperature(t1));
        let state = g.suction(p1, t1).unwrap();
        let head = state.head(p2).unwrap();
        let t2 = g.discharge_temperature(state, p2, eta).unwrap();
        let exact = exact_gerg_compression(
            pa(p1),
            temperature(t1),
            pa(p2),
            1.0,
            eta,
            &c,
            [temperature(t1), temperature(400.)],
        )
        .unwrap();
        // The former closed form T₁[1 + (rᵉ − 1)/η] gave 319.95 K against 317.17 K for the
        // audit gas (NIST GERG-2008, s then h): 2.8 K too hot.
        let closure = state.ideal_discharge_temperature(p2, eta).unwrap();
        assert!(closure - exact.outlet_temperature_k.kelvin() > 2.0, "{closure}");
        assert!(
            (t2 - exact.outlet_temperature_k.kelvin()).abs() < 0.2,
            "{t2} {exact:?}"
        );
        // Energy given to the gas per kilogram equals the shaft work H/η.
        let enthalpy = |p, t| {
            Gerg2008
                .evaluate(pa(p), temperature(t), &c)
                .unwrap()
                .values
                .enthalpy_j_kg
        };
        let delivered = enthalpy(p2, t2) - enthalpy(p1, t1);
        assert!((delivered / (head / eta) - 1.).abs() < 1e-9, "{delivered} {head}");
    }
    let c = audit_natural_gas();
    let g = IsothermalGas::new(&Gerg2008, &c, temperature(t1));
    let t2 = g
        .discharge_temperature(g.suction(p1, t1).unwrap(), p2, eta)
        .unwrap();
    assert!((t2 - 317.17).abs() < 0.1, "{t2}");
}

#[test]
fn discharge_temperature_derivatives_match_finite_differences() {
    let c = audit_natural_gas();
    let g = IsothermalGas::new(&Gerg2008, &c, temperature(288.15));
    let value = |p1: f64, t1: f64, p2: f64, eta: f64| {
        g.discharge_temperature(g.suction(p1, t1).unwrap(), p2, eta)
            .unwrap()
    };
    let x = [5e6, 288.15, 7e6, 0.8];
    let v = |i| Dual2::<4>::variable(x[i], i);
    let t2 = g
        .discharge_temperature(g.suction(v(0), v(1)).unwrap(), v(2), v(3))
        .unwrap();
    assert!((t2.value() - value(x[0], x[1], x[2], x[3])).abs() < 1e-9);
    for i in 0..4 {
        let h = x[i] * 1e-5;
        let shifted = |sign: f64| {
            let mut y = x;
            y[i] += sign * h;
            value(y[0], y[1], y[2], y[3])
        };
        let finite = (shifted(1.) - shifted(-1.)) / (2. * h);
        let analytic = t2.gradient()[i];
        assert!(
            (analytic - finite).abs() <= 1e-4 * finite.abs().max(1e-6),
            "derivative {i}: {analytic} against {finite}"
        );
    }
}
