use std::f64::consts::PI;

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, IdealGas},
    },
    thermal::{enthalpy::temperature_at_enthalpy, pipe::HeatCell},
    units::{Pressure, Temperature},
};

fn p(pa: f64) -> Pressure {
    Pressure::from_pascals(pa).unwrap()
}

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn h(eos: &dyn Eos, mix: &Composition, pressure: Pressure, temperature: Temperature) -> f64 {
    eos.evaluate(pressure, temperature, mix)
        .unwrap()
        .values
        .enthalpy_j_kg
}

#[test]
fn ideal_horizontal_pipe_matches_exponential_and_integrated_ground_flux() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let cell = HeatCell {
        length_m: 25_000.0,
        diameter_m: 0.6,
        elevation_gain_m: 0.0,
        transfer_w_m2_k: 0.85,
        ground: t(283.0),
    };
    let mass = 65.0;
    let capacity = mass * 2200.0;
    let ntu = PI * cell.diameter_m * cell.length_m * cell.transfer_w_m2_k / capacity;
    let r = (-ntu).exp();
    let inlet = t(315.0);
    let delta = inlet.kelvin() - cell.ground.kelvin();
    let answer = cell
        .advance(&eos, &mix, mass, p(6e6), p(3e6), inlet)
        .unwrap();
    let expected_out = cell.ground.kelvin() + r * delta;
    let expected_mean = cell.ground.kelvin() + (1.0 - r) / ntu * delta;
    assert!((answer.outlet.kelvin() - expected_out).abs() < 1e-6);
    assert!((answer.mean_temperature.kelvin() - expected_mean).abs() < 1e-6);
    assert!((answer.retained_fraction - r).abs() < 1e-14);
    assert!((answer.ground_heat_w - capacity * (r - 1.0) * delta).abs() < 1e-6);
    let warming = cell
        .advance(&eos, &mix, mass, p(6e6), p(3e6), t(260.0))
        .unwrap();
    assert!(warming.ground_heat_w > 0.0);
    assert!((warming.outlet.kelvin() - (283.0 + r * (260.0 - 283.0))).abs() < 1e-6);

    let almost_closed = cell
        .advance(&eos, &mix, 1e-280, p(6e6), p(3e6), inlet)
        .unwrap();
    let closed = cell
        .advance(&eos, &mix, 0.0, p(6e6), p(3e6), inlet)
        .unwrap();
    for answer in [almost_closed, closed] {
        assert_eq!(answer.outlet, cell.ground);
        assert_eq!(answer.mean_temperature, cell.ground);
        assert_eq!(answer.retained_fraction, 0.0);
        assert!(answer.ground_heat_w.abs() < 1e-270);
    }
    assert!(
        cell.advance(&eos, &mix, -1.0, p(6e6), p(3e6), inlet)
            .is_err()
    );
}

#[test]
fn isenthalpic_flash_matches_independent_coolprop_reference() {
    let eos = Gerg2008;
    let cases = [
        (Component::Methane, p(3e6), 287.477_023_846_952, 0.1),
        (Component::Hydrogen, p(3e6), 300.977_812_531_973_4, 0.1),
        (Component::Methane, p(6e6), 300.0, 1e-8),
    ];
    // CoolProp HEOS 7.1.0, validation case v2_isenthalpic_throttle from LV.
    for (component, outlet_pressure, expected, tolerance) in cases {
        let mix = Composition::pure(component);
        let target = h(&eos, &mix, p(6e6), t(300.0));
        let answer =
            temperature_at_enthalpy(&eos, &mix, outlet_pressure, target, t(330.0)).unwrap();
        eprintln!("{component:?}: {:.10} K", answer.kelvin());
        assert!((answer.kelvin() - expected).abs() < tolerance);
        assert!((h(&eos, &mix, outlet_pressure, answer) - target).abs() < 1e-7);
    }
}

#[test]
fn gerg_pipe_conserves_energy_and_refines_with_joule_thomson_effect() {
    let eos = Gerg2008;
    let mix = Composition::pure(Component::Methane);
    let total_length_m = 150_000.0;
    let total_elevation_m = 250.0;
    let inlet = t(315.0);
    let mass = 25.0;
    let solve = |count: usize, transfer_w_m2_k| {
        let cell = HeatCell {
            length_m: total_length_m / count as f64,
            diameter_m: 0.65,
            elevation_gain_m: total_elevation_m / count as f64,
            transfer_w_m2_k,
            ground: t(280.0),
        };
        let pressure_at = |i| p(8e6 - 5e6 * i as f64 / count as f64);
        let mut current = inlet;
        let mut exchange = 0.0;
        for i in 0..count {
            let next = cell
                .advance(
                    &eos,
                    &mix,
                    mass,
                    pressure_at(i),
                    pressure_at(i + 1),
                    current,
                )
                .unwrap();
            exchange += next.ground_heat_w;
            current = next.outlet;
        }
        let total_enthalpy = h(&eos, &mix, pressure_at(count), current)
            - h(&eos, &mix, pressure_at(0), inlet)
            + 9.80665 * total_elevation_m;
        let residual_w = exchange - mass * total_enthalpy;
        eprintln!("{count} cells: ground {exchange:.8} W, energy residual {residual_w:.3e} W");
        assert!(residual_w.abs() < 1e-4);
        (current.kelvin(), exchange)
    };
    let (adiabatic, heat) = solve(1, 0.0);
    assert_eq!(heat, 0.0);
    assert!(inlet.kelvin() - adiabatic > 10.0);
    let (coarse, first_exchange) = solve(8, 1.4);
    let (medium, _) = solve(16, 1.4);
    let (fine, _) = solve(32, 1.4);
    let (reference, _) = solve(128, 1.4);
    eprintln!(
        "outlets over refinements: {coarse:.10}, {medium:.10}, {fine:.10}, {reference:.10} K"
    );
    assert!(first_exchange < 0.0);
    assert!((fine - reference).abs() < (medium - reference).abs());
    assert!((medium - reference).abs() < (coarse - reference).abs());
}
