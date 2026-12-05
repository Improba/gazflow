use gazflow_core::elements::friction::darcy_mass_weight;
use gazflow_core::elements::passive::PassiveElement;
use gazflow_core::elements::pipe::{IsothermalGas, PipeCell, PipeFriction};
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Gerg2008, IdealGas};
use gazflow_core::network::Resistance;
use gazflow_core::options::FrictionLaw;
use gazflow_core::real::{Dual, Dual2, Real};
use gazflow_core::units::{Length, Temperature};
use std::f64::consts::PI;

fn relative(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs(),
        "{actual:.16e} != {expected:.16e}"
    );
}

fn pipe(friction: PipeFriction) -> PipeCell {
    PipeCell {
        length_m: 60_000.0,
        diameter_m: 0.6,
        roughness_m: 20e-6,
        elevation_change_m: 1100.0,
        efficiency: 0.95,
        friction,
    }
}

#[test]
fn fitted_residual_checks_both_pipe_efficiency_bounds() {
    use gazflow_core::elements::pipe::ElementError;

    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let gas = IsothermalGas::new(&ideal, &composition, temperature)
        .with_constant_viscosity(1.1e-5)
        .unwrap();
    let law = pipe(PipeFriction::Constant(0.012));
    let state = [6e6, 5e6, 40.0];
    for efficiency in [-0.01, 0.0, 1.01, f64::NAN] {
        let cell = PipeCell { efficiency, ..law };
        assert!(
            matches!(
                cell.residual(&state, &gas),
                Err(ElementError::InvalidParameter("pipe efficiency"))
            ),
            "efficiency={efficiency}"
        );
    }
    let full_efficiency = PipeCell {
        efficiency: 1.0,
        ..law
    };
    assert!(full_efficiency.residual(&state, &gas).is_ok());
}

#[test]
fn inclined_cells_reproduce_the_closed_form_at_every_refinement() {
    // SI Brochure §2.2, R = N_A*k_B; CGPM 1901, standard acceleration of gravity.
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let gas = IsothermalGas::new(&ideal, &composition, temperature)
        .with_constant_viscosity(1.1e-5)
        .unwrap();
    let base = pipe(PipeFriction::Constant(0.012));
    let chi = 8.314_462_618_153_24 * temperature.kelvin() / composition.molar_mass_kg_mol();
    let a = PI * base.diameter_m.powi(2) / 4.0;
    let s = 2.0 * 9.80665 * base.elevation_change_m / chi;
    let start = 6e6_f64;
    let flow = 40.0_f64;
    let friction = 0.012 * chi * base.length_m * flow.powi(2)
        / (base.efficiency.powi(2) * base.diameter_m * a.powi(2));
    let pressure = |x: f64| {
        let exponent = -s * x;
        (start.powi(2) * exponent.exp() + friction / s * exponent.exp_m1()).sqrt()
    };
    for count in [1, 4, 32] {
        let cell = PipeCell {
            length_m: base.length_m / f64::from(count),
            elevation_change_m: base.elevation_change_m / f64::from(count),
            ..base
        };
        for j in 0..count {
            let from = pressure(f64::from(j) / f64::from(count));
            let to = pressure(f64::from(j + 1) / f64::from(count));
            let r = cell.residual(&[from, to, flow], &gas).unwrap();
            assert!(r.abs() < 1e-8 * friction / f64::from(count), "{count}: {r}");
            let reverse = PipeCell {
                elevation_change_m: -cell.elevation_change_m,
                ..cell
            };
            let r_rev = reverse.residual(&[to, from, -flow], &gas).unwrap();
            assert!(
                r_rev.abs() < 1e-8 * friction / f64::from(count),
                "{count}: {r_rev}"
            );
        }
    }
}

#[test]
fn laminar_loss_has_a_finite_nonzero_slope_at_zero_flow() {
    let c = Composition::pure(Component::Methane);
    let t = Temperature::from_kelvin(288.15).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let mu = 1.1e-5;
    let gas = IsothermalGas::new(&ideal, &c, t)
        .with_constant_viscosity(mu)
        .unwrap();
    let cell = PipeCell {
        elevation_change_m: 0.0,
        ..pipe(PipeFriction::Dynamic(FrictionLaw::ColebrookWhite))
    };
    let p = Dual2::<1>::from_f64(6e6);
    let r = cell
        .residual(&[p, p, Dual2::variable(0.0, 0)], &gas)
        .unwrap();
    let chi = 8.314_462_618_153_24 * t.kelvin() / c.molar_mass_kg_mol();
    let area = PI * cell.diameter_m.powi(2) / 4.0;
    let expected = -16.0 * PI * mu * chi * cell.length_m / (area * cell.efficiency).powi(2);
    assert_eq!(r.value(), 0.0);
    relative(r.gradient()[0], expected, 1e-12);
    assert_eq!(r.hessian(), &[[0.0]]);
    let diagnostic = cell.diagnostics(&[6e6, 6e6, 0.0], &gas).unwrap();
    assert_eq!(diagnostic.reynolds, 0.0);
    assert_eq!(diagnostic.darcy_factor, None);
    let tiny = f64::from_bits(1);
    let diagnostic = cell.diagnostics(&[6e6, 6e6, tiny], &gas).unwrap();
    assert!(diagnostic.reynolds.is_finite() && diagnostic.mach.is_finite());
    assert_eq!(diagnostic.darcy_factor, None);
    assert!(cell.residual(&[6e6, 6e6, tiny], &gas).unwrap().is_finite());
}

#[test]
fn colebrook_factor_solves_the_implicit_equation_and_the_join_is_c2() {
    let d = 0.6;
    let mu = 1.1e-5;
    let law = PipeFriction::Dynamic(FrictionLaw::ColebrookWhite);
    for reynolds in [4e3, 5e4, 7e6, 1e8] {
        for roughness in [0.0, 1e-5, 0.02] {
            let m = reynolds * PI * d * mu / 4.0;
            let lambda = darcy_mass_weight(m, d, roughness, mu, law).unwrap() / m;
            let x = lambda.sqrt().recip();
            // Colebrook implicit relation, rather than a second copy of the solver iteration.
            let error = x + 2.0 * (roughness / (3.7 * d) + 2.51 * x / reynolds).log10();
            assert!(error.abs() < 2e-13, "{reynolds}, {roughness}: {error}");
        }
    }
    for boundary in [2000.0, 4000.0] {
        let evaluate = |re| {
            let mass = Dual2::<1>::variable(re, 0) * Dual2::from_f64(PI * d * mu / 4.0);
            darcy_mass_weight(mass, d, 1e-5, Dual2::from_f64(mu), law).unwrap()
        };
        let left = evaluate(boundary - 1e-3);
        let right = evaluate(boundary + 1e-3);
        relative(left.value(), right.value(), 1e-6);
        assert!((left.gradient()[0] - right.gradient()[0]).abs() < 1e-9);
        assert!((left.hessian()[0][0] - right.hessian()[0][0]).abs() < 2e-12);
    }
}

#[test]
fn real_eos_and_viscosity_are_differentiated_in_the_same_pipe_law() {
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(
        &Gerg2008,
        &composition,
        Temperature::from_kelvin(288.15).unwrap(),
    );
    let cell = pipe(PipeFriction::Dynamic(FrictionLaw::Hofer));
    let p = [6e6, 5e6, 40.0];
    let ad = cell
        .residual(&std::array::from_fn(|i| Dual::<3>::variable(p[i], i)), &gas)
        .unwrap();
    for index in 0..3 {
        let step = if index < 2 { 10.0 } else { 1e-3 };
        let mut low = p;
        let mut high = p;
        low[index] -= step;
        high[index] += step;
        let fd = (cell.residual(&high, &gas).unwrap() - cell.residual(&low, &gas).unwrap())
            / (2.0 * step);
        relative(ad.gradient()[index], fd, 1e-8);
    }
    assert!(cell.residual(&[-100.0, 5e6, 40.0], &gas).is_err());
}

#[test]
fn drag_resistance_keeps_its_local_loss_units_and_an_exact_zero() {
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(
        &Gerg2008,
        &composition,
        Temperature::from_kelvin(288.15).unwrap(),
    );
    let diameter = Length::from_metres(0.45).unwrap();
    let element = PassiveElement::Resistor(Resistance::Drag {
        zeta: 2.4,
        diameter_m: diameter,
    });
    let from = 6e6;
    let to = 5.95e6;
    let m = 10.0_f64;
    let r = element.residual(&[from, to, m], &gas, 25.0).unwrap();
    let reverse = element.residual(&[to, from, -m], &gas, 25.0).unwrap();
    relative(r, -reverse, 1e-12);
    assert_eq!(
        element.residual(&[from, from, 0.0], &gas, 25.0).unwrap(),
        0.0
    );
    assert_eq!(
        PassiveElement::Valve { open: false }
            .residual(&[from, to, 0.0], &gas, 25.0)
            .unwrap(),
        0.0
    );
}

#[test]
fn hydrostatic_cell_has_zero_residual_without_friction() {
    let c = Composition::pure(Component::Methane);
    let t = Temperature::from_kelvin(288.15).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let gas = IsothermalGas::new(&ideal, &c, t)
        .with_constant_viscosity(1.1e-5)
        .unwrap();
    let base = pipe(PipeFriction::Dynamic(FrictionLaw::ColebrookWhite));
    let chi = 8.314_462_618_153_24 * t.kelvin() / c.molar_mass_kg_mol();
    for elevation_change_m in [0.0, 0.002, 1100.0, -1800.0] {
        let cell = PipeCell {
            elevation_change_m,
            ..base
        };
        let p_1 = 5e6;
        let p_2 = p_1 * (-9.80665 * elevation_change_m / chi).exp();
        assert!(cell.residual(&[p_1, p_2, 0.0], &gas).unwrap().abs() < 0.01);
    }
}

#[test]
fn prescribed_loss_is_signed_with_the_flow_and_vanishes_at_zero_flow() {
    let c = Composition::pure(Component::Methane);
    let ideal = IdealGas::new(2200.0).unwrap();
    let gas = IsothermalGas::new(&ideal, &c, Temperature::from_kelvin(288.15).unwrap());
    // Schmidt et al., GasLib §2.3 and Tasseff et al., constraints (10a,b), with the sign
    // regularized as ξ·ṁ/√(ṁ² + ε²), ε = 1e-10 ṁ_ref (same ε as the drag resistor).
    let resistor = PassiveElement::Resistor(Resistance::FixedLoss {
        pressure_loss_pa: 40_000.0,
    });
    let m_ref = 1.0;
    for m in [2.0, 1e-6 * m_ref] {
        let forward = resistor.residual(&[4.04e6, 4e6, m], &gas, m_ref).unwrap();
        let backward = resistor.residual(&[4e6, 4.04e6, -m], &gas, m_ref).unwrap();
        // The loss equals ξ within 1e-6 (relative to ξ) at and above 1e-6 ṁ_ref.
        assert!(forward.abs() <= 1e-6 * 40_000.0, "{forward}");
        assert!(backward.abs() <= 1e-6 * 40_000.0, "{backward}");
    }
    // The flow derivative is finite and nonzero at zero flow: -ξ/ε.
    let state = [4e6, 4e6, 0.0].map(f64::from);
    let dual = resistor
        .residual(&std::array::from_fn(|i| Dual::<3>::variable(state[i], i)), &gas, m_ref)
        .unwrap();
    relative(dual.gradient()[2], -40_000.0 / (1e-10 * m_ref), 1e-9);
    // No offset at zero flow: the residual is the plain pressure difference.
    for (from, to) in [(4e6, 4e6), (4.04e6, 4e6), (4e6, 4.04e6)] {
        assert_eq!(
            resistor.residual(&[from, to, 0.0], &gas, m_ref).unwrap(),
            from - to
        );
    }
}

#[test]
fn drag_regularization_respects_reference_scale_and_upstream_eos() {
    let composition = Composition::pure(Component::Methane);
    let t = Temperature::from_kelvin(285.0).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let gas = IsothermalGas::new(&ideal, &composition, t);
    let zeta = 3.2;
    let diameter = Length::from_metres(0.35).unwrap();
    let element = PassiveElement::Resistor(Resistance::Drag {
        zeta,
        diameter_m: diameter,
    });
    let chi = 8.314_462_618_153_24 * t.kelvin() / composition.molar_mass_kg_mol();
    let area = PI * diameter.metres().powi(2) / 4.0;
    let p = 4e6;
    let m_ref = 50.0;
    let m = 1e-6 * m_ref;
    let expected = -zeta * m * m / (2.0 * (p / chi) * area.powi(2));
    relative(
        element.residual(&[p, p, m], &gas, m_ref).unwrap(),
        expected,
        5.01e-9,
    );
    let [p_1, p_2, m] = [4e6, 5e6, -50.0_f64];
    let expected = (p_1 - p_2) - zeta * m * m.abs() / (2.0 * (p_2 / chi) * area.powi(2));
    relative(
        element.residual(&[p_1, p_2, m], &gas, m_ref).unwrap(),
        expected,
        1e-12,
    );
}

#[test]
fn pandapipes_compared_law_uses_the_gas_specific_rough_term() {
    // v0.12.0 derivative_toolbox.py: calc_lambda_nikuradse_comp_np.
    let diameter = 0.6_f64;
    let roughness = 3e-4_f64;
    let mu = 1.3e-5;
    let m = 12.0;
    let re = m * diameter / (mu * PI * diameter.powi(2) / 4.0);
    let lambda_oracle = 64.0 / re + 1.0 / (2.0 * (diameter / roughness).log10() + 1.14).powi(2);
    let model = PipeFriction::PandapipesNikuradse;
    relative(
        darcy_mass_weight(m, diameter, roughness, mu, model).unwrap() / m,
        lambda_oracle,
        1e-14,
    );
}

#[test]
fn external_eos_curvature_is_lazy_and_agrees_with_a_wider_gradient_difference() {
    use gazflow_core::gas::eos::{Eos, EosError, EosState};
    use gazflow_core::units::Pressure;
    use std::cell::Cell;

    struct CountedGerg(Cell<usize>);
    impl Eos for CountedGerg {
        fn evaluate(
            &self,
            p: Pressure,
            t: Temperature,
            c: &Composition,
        ) -> Result<EosState, EosError> {
            self.0.set(self.0.get() + 1);
            Gerg2008.evaluate(p, t, c)
        }
    }

    let composition = Composition::methane_hydrogen(0.2).unwrap();
    let eos = CountedGerg(Cell::new(0));
    let t = Temperature::from_kelvin(288.15).unwrap();
    let gas = IsothermalGas::new(&eos, &composition, t);
    let cell = pipe(PipeFriction::Dynamic(FrictionLaw::ColebrookWhite));
    let x = [6e6, 5e6, 40.0];
    let gradient = |x: [f64; 3]| {
        cell.residual(&std::array::from_fn(|i| Dual::<3>::variable(x[i], i)), &gas)
            .unwrap()
    };
    let _ = cell.residual(&x, &gas).unwrap();
    assert_eq!(eos.0.replace(0), 1);
    let _ = gradient(x);
    assert_eq!(eos.0.replace(0), 1);
    let hessian = cell
        .residual(
            &std::array::from_fn(|i| Dual2::<3>::variable(x[i], i)),
            &gas,
        )
        .unwrap();
    assert_eq!(eos.0.replace(0), 3);
    for j in 0..3 {
        let step = if j < 2 { 250.0 } else { 0.005 };
        let mut low = x;
        let mut high = x;
        low[j] -= step;
        high[j] += step;
        let low = gradient(low);
        let high = gradient(high);
        for i in 0..3 {
            let from_difference = (high.gradient()[i] - low.gradient()[i]) / (2.0 * step);
            relative(hessian.hessian()[i][j], from_difference, 1e-6);
        }
    }
}

#[test]
fn table_evaluation_uses_the_recorded_composition() {
    use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};

    let composition = Composition::pure(Component::Methane);
    let t = Temperature::from_kelvin(288.15).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let table = GasTable::build(
        &ideal,
        &TableSpec {
            pressure: GridAxis::new(3e6, 7e6, 9).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let gas = IsothermalGas::new(&ideal, &composition, t)
        .with_constant_viscosity(1.1e-5)
        .unwrap();
    let through_table = IsothermalGas::new(&ideal, &composition, t)
        .with_constant_viscosity(1.1e-5)
        .unwrap()
        .with_table(&table, &[1.0])
        .unwrap();
    let cell = pipe(PipeFriction::Dynamic(FrictionLaw::ColebrookWhite));
    let x = [6e6, 5e6, 40.0];
    let state = std::array::from_fn(|i| Dual2::<3>::variable(x[i], i));
    let direct = cell.residual(&state, &gas).unwrap();
    let tabulated = cell.residual(&state, &through_table).unwrap();
    relative(direct.value(), tabulated.value(), 1e-12);
    for i in 0..3 {
        relative(direct.gradient()[i], tabulated.gradient()[i], 1e-10);
    }

    let nitrogen = Composition::pure(Component::Nitrogen);
    assert!(
        IsothermalGas::new(&ideal, &nitrogen, t)
            .with_table(&table, &[1.0])
            .is_err()
    );
}

#[test]
fn colebrook_matches_moodys_two_published_chart_examples() {
    // Moody (1944), Friction Factors for Pipe Flow, pp. 673–674, examples 1 and 2.
    // These are graphical readings, tested to half a unit in the third decimal.
    let diameter = 0.6;
    let mu = 1.1e-5;
    let law = PipeFriction::Dynamic(FrictionLaw::ColebrookWhite);
    for (re, roughness_ratio, expected) in [(2.5e5, 0.0008, 0.020), (2e6, 0.0007, 0.018)] {
        let mass = re * PI * diameter * mu / 4.0;
        let actual =
            darcy_mass_weight(mass, diameter, diameter * roughness_ratio, mu, law).unwrap() / mass;
        assert!((actual - expected).abs() < 5e-4, "{actual} vs {expected}");
    }
}
