use super::*;
use crate::gas::composition::Component;
use crate::gas::eos::Gerg2008;

#[test]
fn mixture_kernel_matches_dual_values_and_every_derivative_on_the_simplex() {
    let sources = [
        Composition::pure(Component::Methane),
        Composition::pure(Component::Hydrogen),
        Composition::pure(Component::Nitrogen),
    ];
    let iso = Temperature::from_kelvin(288.15).unwrap();
    let p_axis = GridAxis::new(1e5, 9e6, 6).unwrap();
    let t_axis = GridAxis::new(255.0, 340.0, 5).unwrap();
    for (n, degree, thermal) in [(2, 1, false), (2, 5, true), (3, 5, false), (3, 14, true)] {
        let table = GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: p_axis,
                temperature: if thermal {
                    TemperatureGrid::Thermal(t_axis)
                } else {
                    TemperatureGrid::Isothermal(iso)
                },
                sources: sources[..n].to_vec(),
                simplex_degree: degree,
            },
        )
        .unwrap();
        let mixtures: &[[f64; 3]] = if n == 2 {
            &[
                [1.0, 0.0, 0.0],
                [1e-14, 1.0 - 1e-14, 0.0],
                [0.17, 0.83, 0.0],
                [0.0, 1.0, 0.0],
            ]
        } else {
            &[
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.37, 0.63],
                [0.26, 0.0, 0.74],
                [0.79, 0.21, 0.0],
                [1e-14, 0.73, 0.27 - 1e-14],
                [0.42, 0.23, 0.35],
            ]
        };
        for &fractions in mixtures {
            for (p, t) in [
                (0.8e5, 254.0),
                (1e5, 255.0),
                (4.39e6, 302.5),
                (9e6, 340.0),
                (9.5e6, 351.0),
            ] {
                let t = if thermal { t } else { iso.kelvin() };
                let pressure = Dual2::<4>::variable(p, 0);
                let temperature = Dual2::<4>::variable(t, 1);
                let x1 = Dual2::variable(fractions[1], 2);
                let x2 = if n == 3 {
                    Dual2::variable(fractions[2], 3)
                } else {
                    Dual2::from_f64(0.0)
                };
                let x0 = Dual2::from_f64(fractions[0])
                    - (x1 - Dual2::from_f64(fractions[1]))
                    - (x2 - Dual2::from_f64(fractions[2]));
                let expected = table.interpolate(pressure, temperature, [x0, x1, x2], [0, 1]);
                let actual = table.interpolate_hydraulics(p, t, fractions, [0, 1]);
                let scales = [1e6, 100.0, 1.0, 1.0];
                let equal = |a: f64, b: f64, scale: f64| {
                    assert!(
                        ((a - b) * scale).abs() <= 2e-10 * (b * scale).abs().max(1.0),
                        "n={n} d={degree} x={fractions:?} p={p} t={t}: {a} vs {b} (scale {scale})"
                    );
                };
                for ((value, d), oracle) in actual.into_iter().zip(expected) {
                    equal(value, oracle.value(), 1.0);
                    let gradient = [
                        d.pressure,
                        d.temperature.unwrap_or(0.0),
                        d.mixture[0],
                        d.mixture[1],
                    ];
                    let tx = d.temperature_mixture.unwrap_or([0.0; 2]);
                    let hessian = [
                        [
                            d.pressure_pressure,
                            d.pressure_temperature.unwrap_or(0.0),
                            d.pressure_mixture[0],
                            d.pressure_mixture[1],
                        ],
                        [
                            d.pressure_temperature.unwrap_or(0.0),
                            d.temperature_temperature.unwrap_or(0.0),
                            tx[0],
                            tx[1],
                        ],
                        [
                            d.pressure_mixture[0],
                            tx[0],
                            d.mixture_mixture[0][0],
                            d.mixture_mixture[0][1],
                        ],
                        [
                            d.pressure_mixture[1],
                            tx[1],
                            d.mixture_mixture[1][0],
                            d.mixture_mixture[1][1],
                        ],
                    ];
                    assert_eq!(d.temperature.is_some(), thermal);
                    assert_eq!(d.pressure_temperature.is_some(), thermal);
                    assert_eq!(d.temperature_temperature.is_some(), thermal);
                    assert_eq!(d.temperature_mixture.is_some(), thermal);
                    for (i, &scale) in scales.iter().enumerate() {
                        equal(gradient[i], oracle.gradient()[i], scale);
                        for (j, &other_scale) in scales.iter().enumerate() {
                            equal(hessian[i][j], oracle.hessian()[i][j], scale * other_scale);
                        }
                    }
                }
                // Exercise the standalone scalar kernel for all eight properties.
                let fields = [0, 1, 2, 3, 4, 5, 6, 7];
                let primal = table.interpolate_values(p, t, fractions, fields);
                for (value, oracle) in primal
                    .into_iter()
                    .zip(table.interpolate(p, t, fractions, fields))
                {
                    equal(value, oracle, 1.0);
                }
            }
        }
    }
}

#[test]
fn hydraulic_density_preserves_the_full_tabulated_state_and_its_pressure_derivatives() {
    let t = Temperature::from_kelvin(288.15).unwrap();
    let spec = TableSpec {
        pressure: GridAxis::new(1e5, 1e7, 11).unwrap(),
        temperature: TemperatureGrid::Isothermal(t),
        sources: vec![Composition::pure(Component::Methane)],
        simplex_degree: 0,
    };
    let table = GasTable::build(&Gerg2008, &spec).unwrap();
    for p in [1e5, 2.08e6, 3.456e6, 1e7] {
        let full = table
            .evaluate(Pressure::from_pascals(p).unwrap(), t, &[1.0])
            .unwrap();
        let value = table.density_at_pressure(p, t, &[1.0]).unwrap();
        let actual = table
            .density_at_pressure(Dual2::<1>::variable(p, 0), t, &[1.0])
            .unwrap();
        assert_eq!(actual.value(), full.values.density_kg_m3);
        assert_eq!(value, full.values.density_kg_m3);
        assert_eq!(actual.gradient()[0], full.density.pressure);
        assert_eq!(actual.hessian()[0][0], full.density.pressure_pressure);
    }
}

#[test]
fn bicubic_tensor_derivatives_match_independent_dual_evaluation() {
    let spec = TableSpec {
        pressure: GridAxis::new(1e5, 1e7, 11).unwrap(),
        temperature: TemperatureGrid::Thermal(GridAxis::new(250.0, 350.0, 11).unwrap()),
        sources: vec![Composition::pure(Component::Methane)],
        simplex_degree: 0,
    };
    let table = GasTable::build(&Gerg2008, &spec).unwrap();
    for p in [5e4, 1e5, 2.08e6, 3.456e6, 1e7, 1.1e7] {
        for t in [240.0, 250.0, 275.32, 300.0, 350.0, 360.0] {
            let [dual] = table.interpolate(
                Dual2::<2>::variable(p, 0),
                Dual2::variable(t, 1),
                [1.0, 0.0, 0.0].map(Dual2::from_f64),
                [0],
            );
            let [(value, d)] = table.interpolate_hydraulics(p, t, [1.0, 0.0, 0.0], [0]);
            // Compare dimensionless derivatives in local coordinates to avoid
            // concealing small physical Hessians expressed per pascal squared.
            let dp = spec.pressure.width();
            let dt = 10.0;
            let calc = [
                value,
                d.pressure * dp,
                d.temperature.unwrap() * dt,
                d.pressure_pressure * dp * dp,
                d.pressure_temperature.unwrap() * dp * dt,
                d.temperature_temperature.unwrap() * dt * dt,
            ];
            let known = [
                dual.value(),
                dual.gradient()[0] * dp,
                dual.gradient()[1] * dt,
                dual.hessian()[0][0] * dp * dp,
                dual.hessian()[0][1] * dp * dt,
                dual.hessian()[1][1] * dt * dt,
            ];
            for (a, b) in calc.into_iter().zip(known) {
                assert!((a - b).abs() < 2e-14, "{p} Pa {t} K: {a} versus {b}");
            }
        }
    }
}
