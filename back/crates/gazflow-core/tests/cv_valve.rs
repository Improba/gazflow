use gazflow_core::elements::Constraint;
use gazflow_core::elements::cv_valve::{CvMode, CvValve, InstalledFactors, PortState};
use gazflow_core::real::{Dual, Real};

fn fixture() -> CvValve {
    let forward = InstalledFactors::new(0.5, 0.5, 1.0).unwrap();
    let reverse = InstalledFactors::new(0.5, 0.5, 0.8).unwrap();
    CvValve::new(100.0, 100.0, forward, Some(reverse)).unwrap()
}
fn port<R: Real>(pa: R) -> PortState<R> {
    PortState {
        pressure_pa_abs: pa,
        density_kg_m3: R::from_f64(10.0),
        cp_over_cv: R::from_f64(1.4),
    }
}

#[test]
fn subcritical_and_choked_flow_agree_with_hand_calculation() {
    // At 10 bar abs with rho = 10, N6 Cv / 3600 = 91/120.
    // For x=1/8, Y=11/12; at x=1/2, Y=2/3.
    let valve = fixture();
    for (down, mode, known) in [
        (
            875_000.0,
            CvMode::Subcritical,
            (91.0 / 120.0) * (11.0 / 12.0) * 12.5_f64.sqrt(),
        ),
        (
            500_000.0,
            CvMode::CriticalBoundary,
            (91.0 / 120.0) * (2.0 / 3.0) * 50.0_f64.sqrt(),
        ),
        (
            100_000.0,
            CvMode::Choked,
            (91.0 / 120.0) * (2.0 / 3.0) * 50.0_f64.sqrt(),
        ),
    ] {
        let state = valve.evaluate(port(1e6), port(down), known, 100.0).unwrap();
        assert_eq!(state.mode, mode);
        assert!(state.residual.abs() < 1e-13);
        assert!((state.mass_flow_capacity_kg_s - known).abs() < 2e-14);
    }
}

#[test]
fn zero_reverse_and_critical_derivatives_have_the_declared_limits() {
    let valve = fixture();
    let p = Dual::<1>::from_f64(1e6);
    let at_equal = valve
        .evaluate(
            port(p),
            port(Dual::variable(1e6, 0)),
            Dual::from_f64(0.0),
            Dual::from_f64(100.0),
        )
        .unwrap();
    assert_eq!(at_equal.mode, CvMode::EqualPressure);
    assert_eq!(at_equal.residual.value(), 0.0);
    assert!(at_equal.residual.gradient()[0] > 0.0);
    let choked = valve
        .evaluate(
            port(p),
            port(Dual::variable(3e5, 0)),
            Dual::from_f64(2.0),
            Dual::from_f64(100.0),
        )
        .unwrap();
    assert_eq!(choked.residual.gradient()[0], 0.0);
    let f = valve.evaluate(port(1e6), port(8e5), 0.0, 100.0).unwrap();
    let b = valve.evaluate(port(8e5), port(1e6), 0.0, 100.0).unwrap();
    assert!((b.mass_flow_capacity_kg_s + 0.8 * f.mass_flow_capacity_kg_s).abs() < 1e-12);
    assert_eq!(
        valve
            .evaluate(port(2e5), port(1e6), 2.0, 0.0)
            .unwrap()
            .residual,
        2.0
    );
}

#[test]
fn free_and_fixed_command_forms_respect_the_declared_cv_range() {
    let valve = fixture();
    let [
        Constraint::Equality(eq),
        Constraint::NonNegative(low),
        Constraint::NonNegative(high),
    ] = valve.constraints(port(1e6), port(8e5), 1.0, 70.0).unwrap()
    else {
        panic!("unexpected constraints")
    };
    assert_eq!((low, high), (70.0, 30.0));
    assert_eq!(
        eq,
        valve
            .evaluate(port(1e6), port(8e5), 1.0, 70.0)
            .unwrap()
            .residual
    );
    assert!(valve.evaluate(port(1e6), port(8e5), 0.0, 110.0).is_err());
    assert!(InstalledFactors::new(0.85, 0.6, 1.0).is_err());
}

#[test]
fn effective_cv_scales_mass_flow_in_both_sizing_regimes() {
    let valve = fixture();
    for downstream_pa in [900_000.0, 100_000.0] {
        let capacity = |cv| {
            valve
                .evaluate(port(1e6), port(downstream_pa), 0.0, cv)
                .unwrap()
                .mass_flow_capacity_kg_s
        };
        // At fixed port states and installed factors IEC §7 is linear in effective Cv.
        // The audit of the historical geometry surrogate measured 0.16874 for Cv25/Cv100.
        let rated = capacity(100.0);
        for cv in [1.0, 25.0, 50.0] {
            assert!((capacity(cv) / rated - cv / 100.0).abs() < 1e-14);
        }
    }
}
