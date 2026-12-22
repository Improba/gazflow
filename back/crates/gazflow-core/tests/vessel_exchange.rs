use gazflow_core::blowdown::{Blowdown, WallBlowdown};

#[test]
fn heat_and_mass_stay_physical_across_pressure_and_time_scales() {
    for gamma in [1.1, 1.4, 5. / 3.] {
        let gas = Blowdown::new(1.0, 1.0, gamma, 1.0, 1.0).unwrap();
        for b in [1e-5, 0.093, 0.5, 0.9, 0.999999] {
            for ua in [1e-8, 0.05, 1.0, 10.0, 45.75, 1000., 1e8] {
                let mut vessel = WallBlowdown::new(gas, 1. / gamma.sqrt(), b, ua).unwrap();
                for i in 0..120 {
                    let before = vessel.state();
                    let transfer = vessel
                        .advance(0.1, 0.01)
                        .unwrap_or_else(|e| panic!("{gamma} {b} {ua} {i} {before:?} {e}"));
                    let after = transfer.state;
                    assert!(
                        after.pressure_pa_abs >= b
                            && after.pressure_pa_abs <= before.pressure_pa_abs,
                        "{gamma} {b} {ua} {i} {before:?} {after:?}"
                    );
                    assert!(
                        after.temperature_k <= 1.
                            && after.mass_kg <= before.mass_kg
                            && transfer.wall_heat_j >= 0.
                    );
                    let imbalance = after.internal_energy_j - before.internal_energy_j
                        + transfer.discharged_energy_j
                        - transfer.wall_heat_j;
                    assert!(imbalance.abs() < 2e-12, "{gamma} {b} {ua} {i} {imbalance}");
                }
            }
        }
    }
}

// Independent reference in SI variables (m, U, Q), classical RK4 in time.
// The subsonic flow uses the difference of two pressure-ratio powers,
// not the Mach formulation of the production nozzle.
fn reference(ua: f64, duration: f64, steps: usize) -> [f64; 3] {
    let gamma = 1.4;
    let r = 287.053;
    let area = std::f64::consts::PI * 0.0025_f64.powi(2);
    let mut state = [50000. / (r * 298.15), 50000. / (gamma - 1.), 0.];
    let dt = duration / steps as f64;
    let rates = |[m, u, _]: [f64; 3]| {
        let p = u * (gamma - 1.) / 0.05;
        let t = u * (gamma - 1.) / (r * m);
        let b = (101325. / p).max((2. / (gamma + 1.)).powf(gamma / (gamma - 1.)));
        assert!(b < 1.0);
        let flow = area
            * p
            * (2. * gamma / (r * t * (gamma - 1.))
                * (b.powf(2. / gamma) - b.powf((gamma + 1.) / gamma)))
            .sqrt();
        let heat = ua * (298.15 - t);
        [-flow, heat - gamma * u * flow / m, heat]
    };
    for _ in 0..steps {
        let at = |rates: [f64; 3], w: f64| std::array::from_fn(|i| state[i] + dt * w * rates[i]);
        let a = rates(state);
        let b = rates(at(a, 0.5));
        let c = rates(at(b, 0.5));
        let d = rates(at(c, 1.));
        state = std::array::from_fn(|i| state[i] + dt * (a[i] + 2. * b[i] + 2. * c[i] + d[i]) / 6.);
    }
    state
}

#[test]
fn exchange_converges_through_unchoking_against_independent_si_balance() {
    let gas = Blowdown::new(0.05, 287.053, 1.4, 1e6, 298.15).unwrap();
    let area = std::f64::consts::PI * 0.0025_f64.powi(2);
    let scale = 0.05 / (area * (1.4_f64 * 287.053 * 298.15).sqrt());
    let reference = reference(20., 22., 40000);
    let mut previous = f64::INFINITY;
    for n in [256, 512, 1024] {
        let mut vessel = WallBlowdown::new(gas, area, 101325., 20.).unwrap();
        let report = vessel.advance(22., scale / n as f64).unwrap();
        let p = report.state.pressure_pa_abs;
        let dp = (p - reference[1] * 0.4 / 0.05).abs();
        let dm = (reference[0] - report.state.mass_kg).abs();
        let dq = (reference[2] - report.wall_heat_j).abs();
        let sonic = report.sonic_end_s.unwrap();
        eprintln!("n={n} p={p} dp={dp} dm={dm} dq={dq} sonic={sonic}");
        assert!(sonic > 0. && sonic < 22.);
        assert!(dp < previous / 3. && dp < 2. && dm < 1.5e-6 && dq < 0.2);
        previous = dp;
        let balance =
            gas.state().internal_energy_j + report.wall_heat_j - report.discharged_energy_j;
        assert!((balance - report.state.internal_energy_j).abs() < 1e-7);
    }
}

#[test]
fn conductance_limits_and_failed_advances() {
    use gazflow_core::blowdown::{IsothermalBlowdown, Segment};
    let area = std::f64::consts::PI * 0.0025_f64.powi(2);
    let mut gas = Blowdown::new(0.05, 287.053, 1.4, 1e6, 298.15).unwrap();
    let mut isothermal = IsothermalBlowdown::new(0.05, 287.053, 1.4, 1e6, 298.15).unwrap();
    let segment = Segment {
        duration_s: 18.,
        area_start_m2: area,
        area_end_m2: area,
        back_pressure_pa_abs: 101325.,
    };
    for ua in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(WallBlowdown::new(gas, area, 101325., ua).is_err());
    }
    let mut weak = WallBlowdown::new(gas, area, 101325., 1e-10).unwrap();
    let mut strong = WallBlowdown::new(gas, area, 101325., 1e10).unwrap();
    assert!(weak.advance(9., 1e-8).is_err());
    assert_eq!(weak.state(), gas.state());
    let insulated = gas.advance(segment, 0.001).unwrap();
    let fixed = isothermal.advance(segment).unwrap();
    let low = weak.advance(18., 0.02).unwrap();
    let high = strong.advance(18., 0.02).unwrap();
    eprintln!(
        "limit errors {} {} Pa",
        low.state.pressure_pa_abs - insulated.state.pressure_pa_abs,
        high.state.pressure_pa_abs - fixed.state.pressure_pa_abs
    );
    assert!((low.state.pressure_pa_abs - insulated.state.pressure_pa_abs).abs() < 1.);
    assert!((high.state.pressure_pa_abs - fixed.state.pressure_pa_abs).abs() < 1.);
    assert!(low.wall_heat_j < 1e-6);
    assert!((high.wall_heat_j - fixed.wall_heat_j).abs() < 0.1);
}

#[test]
fn the_two_thermal_limits_do_not_bracket_the_time_to_target() {
    // At 150 kPa the gas is warming back up. Check the crossing using
    // SI balances independent of the production nozzle and event finder.
    for steps in [24000, 48000] {
        let pressure = |t| reference(20., t, steps)[1] * 0.4 / 0.05;
        assert!(pressure(24.36949) > 150000.);
        assert!(pressure(24.36951) < 150000.);
    }
}
