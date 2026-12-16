use gazflow_core::{
    reservoir::{CapacityPoint, Constraint, Phase, Reservoir},
    units::Temperature,
};

fn point(inventory_kg: f64, injection: f64, withdrawal: f64) -> CapacityPoint {
    CapacityPoint {
        inventory_kg,
        max_injection_kg_s: injection,
        max_withdrawal_kg_s: withdrawal,
    }
}

fn model(capacity: Vec<CapacityPoint>) -> Reservoir {
    // R T / V = 500 (J/kg/K) * 300 K / 1000 m³ = 150 Pa/kg.
    Reservoir::ideal(
        1_000.0,
        Temperature::from_kelvin(300.0).unwrap(),
        500.0,
        capacity,
    )
    .unwrap()
}

fn constant_capacity() -> Reservoir {
    model(vec![
        point(7_200.0, 10.0, 10.0),
        point(20_000.0, 10.0, 10.0),
    ])
}

fn phase(duration_s: f64, injection_kg_s: f64, withdrawal_kg_s: f64) -> Phase {
    Phase {
        duration_s,
        injection_kg_s,
        withdrawal_kg_s,
    }
}

fn close(got: f64, expected: f64, tolerance: f64) {
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn r05_first_passage_and_saturation_conserve_mass() {
    let run = constant_capacity()
        .simulate(18_000.0, &[phase(4_000.0, 2.0, 5.0)], 0.1)
        .unwrap();
    // Independent balance: 18 000 − (5 − 2)t = 7 200 at t = 3 600.
    let first = run.first_constraint.unwrap();
    assert_eq!(first.constraints, [Constraint::MinimumInventory]);
    assert!(first.earliest_s <= 3_600.0 && first.latest_s >= 3_600.0);
    assert!(first.latest_s - first.earliest_s <= 0.100000000001);
    close(run.initial.pressure_pa_abs.pascals(), 2_700_000.0, 1e-8);
    let result = &run.phases[0];
    close(result.state.inventory_kg, 7_200.0, 1e-10);
    close(result.state.pressure_pa_abs.pascals(), 1_080_000.0, 1e-8);
    close(result.injected_kg, 8_000.0, 1e-9);
    close(result.withdrawn_kg, 5.0 * 3_600.0 + 2.0 * 400.0, 1e-9);
    close(result.unserved_withdrawal_kg, 1_200.0, 1e-9);
    close(
        result.state.inventory_kg - run.initial.inventory_kg,
        result.injected_kg - result.withdrawn_kg,
        1e-9,
    );
}

#[test]
fn balanced_phase_cut_and_restart_do_not_change_stock_instantaneously() {
    let run = constant_capacity()
        .simulate(
            18_000.0,
            &[
                phase(600.0, 2.0, 2.0),
                phase(1_800.0, 0.0, 2.0),
                phase(1_800.0, 4.0, 2.0),
            ],
            1.0,
        )
        .unwrap();
    assert!(run.first_constraint.is_none());
    for (outcome, time, mass) in [
        (&run.phases[0], 600.0, 18_000.0),
        (&run.phases[1], 2_400.0, 14_400.0),
        (&run.phases[2], 4_200.0, 18_000.0),
    ] {
        close(outcome.end_time_s, time, 1e-10);
        close(outcome.state.inventory_kg, mass, 1e-10);
        close(outcome.unserved_withdrawal_kg, 0.0, 1e-10);
    }
    close(run.phases[1].injected_kg, 0.0, 1e-10);
}

#[test]
fn withdrawal_envelope_crossing_has_the_closed_form_solution() {
    let reservoir = model(vec![point(3_000.0, 10.0, 1.5), point(20_000.0, 10.0, 10.0)]);
    let t_limit = 8_000.0 / 3.0;
    let horizon = t_limit + 2_000.0 * 2.0_f64.ln();
    let run = reservoir
        .simulate(18_000.0, &[phase(horizon, 2.0, 5.0)], 0.05)
        .unwrap();
    // After m=10 000, dm/dt = 2 − m/2000 and m approaches 4 000 exponentially.
    let outcome = &run.phases[0];
    close(outcome.state.inventory_kg, 7_000.0, 1e-9);
    close(outcome.injected_kg, 2.0 * horizon, 1e-8);
    close(outcome.withdrawn_kg, 2.0 * horizon + 11_000.0, 1e-8);
    let event = run.first_constraint.unwrap();
    assert_eq!(event.constraints, [Constraint::WithdrawalCapacity]);
    assert!(event.earliest_s <= t_limit && event.latest_s >= t_limit);
    close(event.time_s, t_limit, 1e-9);
}

#[test]
fn two_affine_rate_caps_preserve_gross_and_net_mass() {
    let reservoir = model(vec![point(3_000.0, 1.0, 2.0), point(18_000.0, 6.0, 12.0)]);
    let horizon = 3_000.0 * 2.0_f64.ln();
    let run = reservoir
        .simulate(12_000.0, &[phase(horizon, 20.0, 20.0)], 0.1)
        .unwrap();
    // With both ports limited, dm/dt = -m/3000 and the integrated inlet:outlet ratio is 1:2.
    let outcome = &run.phases[0];
    close(outcome.state.inventory_kg, 6_000.0, 1e-8);
    close(outcome.injected_kg, 6_000.0, 1e-8);
    close(outcome.withdrawn_kg, 12_000.0, 1e-8);
    let event = run.first_constraint.unwrap();
    assert_eq!(
        event.constraints,
        [
            Constraint::InjectionCapacity,
            Constraint::WithdrawalCapacity
        ]
    );
    assert_eq!((event.earliest_s, event.latest_s), (0.0, 0.0));
}

#[test]
fn upper_inventory_limit_caps_injection_and_then_allows_discharge() {
    let run = constant_capacity()
        .simulate(
            18_000.0,
            &[phase(600.0, 6.0, 1.0), phase(300.0, 0.0, 1.0)],
            1.0,
        )
        .unwrap();
    let event = run.first_constraint.unwrap();
    close(event.time_s, 400.0, 1e-10);
    assert_eq!(event.constraints, [Constraint::MaximumInventory]);
    close(run.phases[0].state.inventory_kg, 20_000.0, 1e-9);
    close(run.phases[0].injected_kg, 2_600.0, 1e-9);
    close(run.phases[0].unaccepted_injection_kg, 1_000.0, 1e-9);
    close(run.phases[1].state.inventory_kg, 19_700.0, 1e-9);
}

#[test]
fn equilibrium_at_the_inventory_bound_is_approached_without_crossing() {
    let reservoir = model(vec![point(3_000.0, 10.0, 0.0), point(6_000.0, 10.0, 3.0)]);
    let run = reservoir
        .simulate(5_000.0, &[phase(100_000.0, 0.0, 9.0)], 0.01)
        .unwrap();
    let result = &run.phases[0];
    assert!(result.state.inventory_kg > 3_000.0);
    close(result.state.inventory_kg, 3_000.0, 1e-10);
    close(result.withdrawn_kg, 2_000.0, 1e-9);
}

#[test]
fn invalid_stock_geometry_and_flows_are_rejected() {
    let points = vec![point(3_000.0, 10.0, 10.0), point(6_000.0, 10.0, 10.0)];
    let t = Temperature::from_kelvin(300.0).unwrap();
    assert!(Reservoir::ideal(0.0, t, 500.0, points.clone()).is_err());
    assert!(Reservoir::ideal(1_000.0, t, f64::INFINITY, points.clone()).is_err());
    assert!(Reservoir::ideal(1_000.0, t, 500.0, vec![points[0], points[0]]).is_err());
    assert!(Reservoir::ideal(1_000.0, t, 500.0, vec![point(0.0, 5.0, 0.0), points[1]]).is_err());
    let reservoir = model(points);
    assert!(reservoir.state(2_999.0).is_err());
    assert!(reservoir.capacity_at(f64::NAN).is_err());
    assert!(
        reservoir
            .simulate(4_000.0, &[phase(10.0, 0.0, -1.0)], 1.0)
            .is_err()
    );
    assert!(
        reservoir
            .simulate(4_000.0, &[phase(0.0, 0.0, 0.0)], 1.0)
            .is_err()
    );
    assert!(
        reservoir
            .simulate(4_000.0, &[phase(10.0, 0.0, 0.0)], 0.0)
            .is_err()
    );
}

#[test]
fn rejects_a_phase_when_the_port_totals_cannot_represent_the_stock_change() {
    let large = model(vec![point(100.0, 2e16, 2e16), point(2000.0, 2e16, 2e16)]);
    // 3 s * (-2 kg/s) = -6 kg. Rounded gross transfers would report -8 kg.
    assert!(matches!(
        large.simulate(1000.0, &[phase(3.0, 1e16, 1e16 + 2.0)], 0.1),
        Err(gazflow_core::reservoir::ReservoirError::NumericalRange)
    ));
}
