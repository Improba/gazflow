use gazflow_core::blowdown::{Blowdown, BlowdownError, IsothermalBlowdown, Regime, Segment};

fn close(value: f64, expected: f64, relative: f64) {
    assert!(
        (value - expected).abs() <= relative * expected.abs(),
        "{value:.16e} != {expected:.16e} at {relative:.1e}"
    );
}

fn ramp(duration_s: f64, start: f64, end: f64, back: f64) -> Segment {
    Segment {
        duration_s,
        area_start_m2: start,
        area_end_m2: end,
        back_pressure_pa_abs: back,
    }
}

fn vessel() -> Blowdown {
    Blowdown::new(1.0, 300.0, 1.4, 800_000.0, 300.0).unwrap()
}

#[test]
fn choked_ramp_matches_closed_form_and_is_independent_of_back_pressure() {
    // γ = 7/5. Critical temperature ratio 5/6 and flow factor (5/6)^3.
    let mut tank = vessel();
    let outlet = tank.outlet(0.001, 100_000.0).unwrap();
    let q = 0.001 * 800_000.0 / 300.0 * 1.4_f64.sqrt() * (5.0_f64 / 6.0).powi(3);
    assert_eq!(outlet.regime, Regime::Choked);
    assert_eq!(outlet.mach, 1.0);
    close(outlet.mass_flow_kg_s, q, 1e-14);
    close(outlet.energy_flow_w, q * 315_000.0, 1e-14);
    let initial_mass = 800_000.0 / 90_000.0;
    let z = 1.0 + q * 2.0 / (5.0 * initial_mass);
    for pb in [50_000.0, 100_000.0] {
        tank = vessel();
        let r = tank.advance(ramp(2.0, 0.0, 0.002, pb), 2.0).unwrap();
        assert_eq!(r.sonic_end_s, None);
        assert_eq!(r.equalization_s, None);
        close(r.state.pressure_pa_abs, 800_000.0 / z.powi(7), 2e-14);
        close(r.state.temperature_k, 300.0 / z.powi(2), 2e-14);
        close(r.state.mass_kg, initial_mass / z.powi(5), 2e-14);
        close(
            r.discharged_mass_kg,
            initial_mass * (1.0 - z.powi(-5)),
            2e-14,
        );
        close(r.discharged_energy_j, 2e6 * (1.0 - z.powi(-7)), 2e-14);
    }
}

// γ = 3/2, R = 300, V = 1. At pressure equality T = 288 K.
// With x = Mach/2, integration of dm/(ρ_exit u_exit) gives x + x³/3.
const PB: f64 = 100_000.0;

fn subsonic(x: f64) -> Blowdown {
    let factor = 1.0 + x * x;
    Blowdown::new(1.0, 300.0, 1.5, PB * factor.powi(3), 288.0 * factor).unwrap()
}

#[test]
fn fourth_order_pressure_convergence_against_cubic_primitive() {
    let x0 = 0.4_f64;
    let x1 = 0.2_f64;
    let area = (x0 - x1 + (x0.powi(3) - x1.powi(3)) / 3.0) / 180.0;
    let mut previous = None;
    for n in [8, 16, 32, 64] {
        let mut tank = subsonic(x0);
        let result = tank
            .advance(ramp(1.0, area, area, PB), 1.0 / n as f64)
            .unwrap();
        assert_eq!(result.sonic_end_s, None);
        assert_eq!(result.equalization_s, None);
        let expected = 1.04_f64.powi(3) * PB;
        let error = (result.state.pressure_pa_abs - expected).abs();
        println!("subsonic n={n}, absolute pressure error {error:.6e} Pa");
        if let Some(coarser) = previous {
            assert!((13.0..19.0).contains(&(coarser / error)));
        }
        previous = Some(error);
        if n == 64 {
            let flow = tank.outlet(area, PB).unwrap();
            assert_eq!(flow.regime, Regime::Subsonic);
            close(flow.mach, 0.4, 1e-10);
            close(flow.mass_flow_kg_s, area * PB / 86_400.0 * 144.0, 1e-10);
            close(
                flow.energy_flow_w,
                flow.mass_flow_kg_s * 900.0 * 288.0 * 1.04,
                1e-10,
            );
        }
    }
}

#[test]
fn sonic_exit_and_equalization_times_on_opening_and_closing_ramps() {
    let initial = Blowdown::new(1.0, 300.0, 1.5, PB * 1.5125_f64.powi(3), 435.6).unwrap();
    let sonic_area = 0.1 / 63.36;
    let equal_area = sonic_area + (0.5 + 0.125 / 3.0) / 180.0;
    for opening in [false, true] {
        let mut tank = initial;
        let segment = if opening {
            ramp(10.0, 0.0, 0.002, PB)
        } else {
            ramp(10.0, 0.002, 0.0, PB)
        };
        let time = |area: f64| {
            if opening {
                10.0 * (area / 0.01).sqrt()
            } else {
                10.0 * (1.0 - (1.0 - area / 0.01).sqrt())
            }
        };
        let r = tank.advance(segment, 0.005).unwrap();
        close(r.sonic_end_s.unwrap(), time(sonic_area), 1e-13);
        close(r.equalization_s.unwrap(), time(equal_area), 1e-11);
        assert_eq!(r.state.pressure_pa_abs, PB);
        close(r.state.temperature_k, 288.0, 1e-14);
        close(r.state.mass_kg, PB / 86_400.0, 1e-14);
        close(r.state.internal_energy_j, 2.0 * PB, 1e-14);
        let hold = tank.advance(segment, 1.0).unwrap();
        assert_eq!(hold.equalization_s, Some(0.0));
        assert_eq!(hold.state, r.state);
        assert_eq!(hold.discharged_mass_kg, 0.0);
        assert_eq!(hold.discharged_energy_j, 0.0);
        assert_eq!(
            tank.outlet(0.001, PB).unwrap().regime,
            Regime::EqualPressure
        );
        let restart = tank
            .advance(ramp(1.0, 0.001, 0.001, PB / 4.0), 0.1)
            .unwrap();
        assert!(restart.state.pressure_pa_abs < PB);
        assert!(restart.discharged_mass_kg > 0.0);
    }
}

#[test]
fn outlet_is_continuous_at_choking_and_resolves_tiny_pressure_differences() {
    let tank = vessel();
    let critical = 800_000.0 * (5.0_f64 / 6.0).powf(3.5);
    let a = tank.outlet(0.01, critical - 0.1).unwrap();
    let b = tank.outlet(0.01, critical + 0.1).unwrap();
    assert_eq!(a.regime, Regime::Choked);
    assert_eq!(b.regime, Regime::Subsonic);
    close(a.mass_flow_kg_s, b.mass_flow_kg_s, 1e-12);
    let almost = tank.outlet(0.01, 800_000.0 - 1e-9).unwrap();
    assert!(almost.mass_flow_kg_s > 0.0);
    assert!(almost.mach < 1e-6);
}

#[test]
fn invalid_inputs_and_refused_reversal_leave_the_vessel_unchanged() {
    for invalid in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(Blowdown::new(invalid, 300.0, 1.4, PB, 300.0).is_err());
        assert!(Blowdown::new(1.0, invalid, 1.4, PB, 300.0).is_err());
        assert!(Blowdown::new(1.0, 300.0, 1.4, invalid, 300.0).is_err());
        assert!(Blowdown::new(1.0, 300.0, 1.4, PB, invalid).is_err());
        assert!(vessel().advance(ramp(invalid, 0.0, 0.0, PB), 1.0).is_err());
        assert!(vessel().advance(ramp(1.0, 0.0, 0.0, invalid), 1.0).is_err());
        assert!(vessel().advance(ramp(1.0, 0.0, 0.0, PB), invalid).is_err());
    }
    for gamma in [1.0, 1.09, 1.67, f64::NAN] {
        assert!(Blowdown::new(1.0, 300.0, gamma, PB, 300.0).is_err());
    }
    let mut tank = subsonic(0.25);
    let before = tank.state();
    for invalid in [-1.0, f64::INFINITY, f64::NAN] {
        assert!(tank.advance(ramp(1.0, invalid, 0.0, PB), 1.0).is_err());
        assert!(tank.advance(ramp(1.0, 0.0, invalid, PB), 1.0).is_err());
    }
    let closed = tank.advance(ramp(1.0, 0.0, 0.0, 2.0 * PB), 1.0).unwrap();
    assert_eq!(closed.state, before);
    assert_eq!(tank.outlet(0.0, 2.0 * PB).unwrap().regime, Regime::Closed);
    assert_eq!(
        tank.advance(ramp(1.0, 0.0, 0.001, 2.0 * PB), 1.0)
            .unwrap_err(),
        BlowdownError::ReverseFlow
    );
    assert_eq!(
        tank.advance(ramp(1.0, 0.0, 0.001, PB), 1e-8).unwrap_err(),
        BlowdownError::StepLimit
    );
    assert_eq!(
        tank.advance(ramp(f64::MAX, 1.0, 2.0, PB), 1.0).unwrap_err(),
        BlowdownError::NumericalRange
    );
    assert_eq!(tank.state(), before);
}

#[test]
fn integrated_outlet_fluxes_recover_transfers_across_both_regimes() {
    // Sample the nozzle independently by composite Simpson quadrature, without
    // using the segment's reported transfers or event dates in the quadrature.
    for gamma in [1.1, 1.35, 5.0 / 3.0] {
        let start = Blowdown::new(1.0, 300.0, gamma, 3.0 * PB, 300.0).unwrap();
        let duration = 4.0;
        let opening = 0.0015;
        let panels = 1024;
        let dt = duration / panels as f64;
        let mut mass = 0.0;
        let mut energy = 0.0;
        let mut tank = start;
        let mut end = None;
        for i in 0..=panels {
            let t = i as f64 * dt;
            let area = opening * t / duration;
            tank = start;
            if i > 0 {
                end = Some(tank.advance(ramp(t, 0.0, area, PB), 0.05).unwrap());
            }
            let flow = tank.outlet(area, PB).unwrap();
            let weight = if i == 0 || i == panels {
                1.0
            } else if i % 2 == 0 {
                2.0
            } else {
                4.0
            };
            mass += dt * weight * flow.mass_flow_kg_s / 3.0;
            energy += dt * weight * flow.energy_flow_w / 3.0;
        }
        let report = end.unwrap();
        assert!(report.sonic_end_s.is_some());
        assert_eq!(tank.outlet(opening, PB).unwrap().regime, Regime::Subsonic);
        close(mass, report.discharged_mass_kg, 1e-8);
        close(energy, report.discharged_energy_j, 1e-8);
        close(
            report.state.pressure_pa_abs,
            report.state.mass_kg * 300.0 * report.state.temperature_k,
            1e-13,
        );
    }
}

fn isothermal() -> IsothermalBlowdown {
    IsothermalBlowdown::new(1.0, 300.0, 1.4, 4.0 * PB, 300.0).unwrap()
}

#[test]
fn isothermal_choked_exponential_and_first_law() {
    let mut tank = isothermal();
    let before = tank.state();
    let k = 300.0 * 1.4_f64.sqrt() * (5.0_f64 / 6.0).powi(3);
    let r = tank.advance(ramp(2.0, 0.0005, 0.0015, PB)).unwrap();
    let pressure = 4.0 * PB * (-k * 0.002).exp();
    let mass_out = (4.0 * PB - pressure) / 90_000.0;
    assert_eq!(r.sonic_end_s, None);
    assert_eq!(r.equalization_s, None);
    assert_eq!(r.state.temperature_k, before.temperature_k);
    close(r.state.pressure_pa_abs, pressure, 1e-14);
    close(r.discharged_mass_kg, mass_out, 1e-14);
    close(
        r.state.mass_kg + r.discharged_mass_kg,
        before.mass_kg,
        1e-14,
    );
    close(r.discharged_energy_j, mass_out * 315_000.0, 1e-14);
    close(r.wall_heat_j, mass_out * 90_000.0, 1e-14);
    close(
        r.state.internal_energy_j - before.internal_energy_j,
        r.wall_heat_j - r.discharged_energy_j,
        1e-14,
    );
}

#[test]
fn isothermal_ramps_match_polynomial_event_dates_and_allow_new_back_pressure() {
    let speed = 300.0 * 1.4_f64.sqrt();
    let critical = 4.0 * (5.0_f64 / 6.0).powf(3.5);
    let choked = critical.ln() / (speed * (5.0_f64 / 6.0).powi(3));
    let y = 0.2_f64.sqrt();
    let total = choked + (y + 2.0 * y.powi(3) / 3.0 + y.powi(5) / 5.0) * 1.4 / (speed * y);
    for opening in [false, true] {
        let mut tank = isothermal();
        let segment = if opening {
            ramp(10.0, 0.0, 0.002, PB)
        } else {
            ramp(10.0, 0.002, 0.0, PB)
        };
        let time = |area: f64| {
            if opening {
                10.0 * (area / 0.01).sqrt()
            } else {
                10.0 * (1.0 - (1.0 - area / 0.01).sqrt())
            }
        };
        let initial = tank.state();
        let r = tank.advance(segment).unwrap();
        close(r.sonic_end_s.unwrap(), time(choked), 1e-14);
        close(r.equalization_s.unwrap(), time(total), 1e-14);
        assert_eq!(r.state.pressure_pa_abs, PB);
        close(r.wall_heat_j, 3.0 * PB, 1e-14);
        close(
            r.state.internal_energy_j - initial.internal_energy_j,
            r.wall_heat_j - r.discharged_energy_j,
            1e-14,
        );
        let hold = tank.advance(segment).unwrap();
        assert_eq!(hold.equalization_s, Some(0.0));
        assert_eq!(hold.wall_heat_j, 0.0);
        let resumed = tank.advance(ramp(1.0, 0.001, 0.001, PB * 0.9)).unwrap();
        assert!(resumed.wall_heat_j > 0.0);
        assert!(resumed.state.pressure_pa_abs < PB);
        assert_eq!(resumed.state.temperature_k, initial.temperature_k);
    }
}

#[test]
fn isothermal_noninteger_exponent_matches_hyperbolic_primitive() {
    // γ = 3/2 gives an independent elementary integral for the subsonic phase.
    let f = |x: f64| (x * (1.0 + x * x).sqrt() * (5.0 + 2.0 * x * x) + 3.0 * x.asinh()) / 8.0;
    let x0 = 0.45_f64;
    let x1 = 0.25_f64;
    let p0 = PB * (1.0 + x0 * x0).powi(3);
    let mut tank = IsothermalBlowdown::new(1.0, 300.0, 1.5, p0, 288.0).unwrap();
    let area = (f(x0) - f(x1)) / 120.0;
    let r = tank.advance(ramp(1.0, area, area, PB)).unwrap();
    assert_eq!(r.sonic_end_s, None);
    assert_eq!(r.equalization_s, None);
    close(r.state.pressure_pa_abs, PB * (1.0 + x1 * x1).powi(3), 1e-14);
    close(tank.outlet(area, PB).unwrap().mach, 0.5, 1e-14);
    let second = tank.advance(ramp(2.0, area, area, PB)).unwrap();
    close(
        second.equalization_s.unwrap(),
        f(x1) / (120.0 * area),
        1e-14,
    );
}

#[test]
fn isothermal_partition_invariance_and_atomic_errors() {
    for gamma in [1.1, 1.24, 1.35, 1.4, 5.0 / 3.0] {
        let mut tank = IsothermalBlowdown::new(0.5, 300.0, gamma, 4.0 * PB, 300.0).unwrap();
        let mut whole = tank;
        let r = whole.advance(ramp(3.0, 0.0, 0.002, PB)).unwrap();
        assert!(r.sonic_end_s.is_some());
        assert_eq!(r.equalization_s, None);
        let mut heat = 0.0;
        for i in 0..20 {
            let a = 0.0001 * i as f64;
            heat += tank
                .advance(ramp(0.15, a, a + 0.0001, PB))
                .unwrap()
                .wall_heat_j;
        }
        let state = tank.state();
        close(state.pressure_pa_abs, r.state.pressure_pa_abs, 1e-13);
        close(heat, r.wall_heat_j, 1e-13);
        close(heat, 0.5 * (4.0 * PB - state.pressure_pa_abs), 1e-13);
        assert_eq!(
            tank.advance(ramp(1.0, 0.0, 0.0, 5.0 * PB))
                .unwrap()
                .wall_heat_j,
            0.0
        );
        assert_eq!(
            tank.advance(ramp(1.0, 0.0, 0.001, 5.0 * PB)).unwrap_err(),
            BlowdownError::ReverseFlow
        );
        assert!(tank.advance(ramp(0.0, 0.001, 0.001, PB)).is_err());
        assert!(tank.advance(ramp(1.0, 0.001, f64::NAN, PB)).is_err());
        assert_eq!(tank.state(), state);
    }
    assert!(IsothermalBlowdown::new(1.0, 300.0, 1.01, PB, 300.0).is_err());
}
