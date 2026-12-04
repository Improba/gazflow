use gazflow_core::elements::Constraint;
use gazflow_core::elements::check_valve::{CheckValve, CheckValveMode};
use gazflow_core::elements::complementarity::{
    NcpMethod, Scales, fischer_burmeister, ncp_min, project_interval,
};
use gazflow_core::elements::regulator::{
    Bypass, FlowLimit, OpenLoss, PressureBranch, Regulator, RegulatorCommand, RegulatorMode,
    RegulatorService, ServiceLimits,
};
use gazflow_core::real::{Dual, Dual2, Real};

const EXACT: f64 = 1e-12;
const P: f64 = 100_000.0;

fn scales() -> Scales {
    Scales::new(1.0, P).unwrap()
}

fn satisfies(constraint: Constraint<f64>) -> bool {
    match constraint {
        Constraint::Equality(row) => row.abs() < EXACT,
        Constraint::NonNegative(row) => row >= -EXACT,
        Constraint::Complementarity { left, right } => {
            left >= -EXACT && right >= -EXACT && (left * right).abs() < EXACT
        }
    }
}

fn regulator(service: RegulatorService) -> Regulator {
    Regulator::new(scales(), RegulatorCommand::InService(service)).unwrap()
}

fn check_regulator(regulator: &Regulator, state: [f64; 3], mode: RegulatorMode) {
    assert_eq!(regulator.mode_of(&state, EXACT).unwrap(), mode, "{state:?}");
    let satisfies = regulator
        .constraints(&state)
        .unwrap()
        .into_iter()
        .flatten()
        .all(satisfies);
    let technical_only = mode == RegulatorMode::OutsideTechnicalLimits;
    for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
        let residual = regulator.residual(&state, method).unwrap();
        assert_eq!(
            residual.abs() < EXACT,
            satisfies || technical_only,
            "{state:?}: {residual} {method:?}"
        );
    }
    assert_eq!(
        satisfies,
        !matches!(
            mode,
            RegulatorMode::OutOfLaw | RegulatorMode::OutsideTechnicalLimits
        )
    );
}

#[test]
fn ncp_and_projection_preserve_regions_and_deterministic_local_derivatives() {
    let x = Dual2::<2>::variable(0.0, 0);
    let y = Dual2::variable(0.0, 1);
    let min = ncp_min(x, y);
    assert_eq!(min.gradient(), &[1.0, 0.0]);
    let fb = fischer_burmeister(x, y);
    let coefficient = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
    assert_eq!(fb.gradient(), &[coefficient; 2]);
    assert_eq!(fb.hessian(), &[[0.0; 2]; 2]);
    for (a, b, good) in [
        (0.0, 2.0, true),
        (2.0, 0.0, true),
        (0.0, 0.0, true),
        (2.0, 3.0, false),
        (-2.0, 0.0, false),
        (0.0, -3.0, false),
    ] {
        assert_eq!(ncp_min(a, b) == 0.0, good);
        assert_eq!(fischer_burmeister(a, b) == 0.0, good);
    }
    assert!(fischer_burmeister(1e250_f64, 1e-10) > 0.0);
    assert_eq!(fischer_burmeister(1e250_f64, 1e-250), 1e-250);
    let tiny = 1e-180;
    let near_origin = fischer_burmeister(Dual2::<2>::variable(tiny, 0), Dual2::variable(tiny, 1));
    assert!((near_origin.gradient()[0] - coefficient).abs() < EXACT);
    assert!(
        (near_origin.hessian()[0][0] * tiny + 0.5 * std::f64::consts::FRAC_1_SQRT_2).abs() < EXACT
    );
    assert!(
        (near_origin.hessian()[0][1] * tiny - 0.5 * std::f64::consts::FRAC_1_SQRT_2).abs() < EXACT
    );
    let lower = Dual::<1>::from_f64(0.0);
    let upper = Dual::<1>::from_f64(2.0);
    for (value, expected, slope) in [
        (-1.0, 0.0, 0.0),
        (0.0, 0.0, 1.0),
        (1.0, 1.0, 1.0),
        (2.0, 2.0, 1.0),
        (3.0, 2.0, 0.0),
    ] {
        let projected = project_interval(Dual::variable(value, 0), lower, upper);
        assert_eq!(
            (projected.value(), projected.gradient()[0]),
            (expected, slope)
        );
    }
}

#[test]
fn check_valve_passes_blocks_and_preserves_coincidence() {
    let valve = CheckValve::new(scales());
    for (state, mode) in [
        ([2.0 * P, 2.0 * P, 2.0], CheckValveMode::Passing),
        ([2.0 * P, 3.0 * P, 0.0], CheckValveMode::Blocked),
        ([2.0 * P, 2.0 * P, 0.0], CheckValveMode::Coincident),
        ([3.0 * P, 2.0 * P, 0.0], CheckValveMode::OutOfLaw),
        ([2.0 * P, 2.0 * P, -1.0], CheckValveMode::OutOfLaw),
        ([2.0 * P, 3.0 * P, 2.0], CheckValveMode::OutOfLaw),
    ] {
        assert_eq!(valve.mode_of(&state, EXACT).unwrap(), mode);
        let good = mode != CheckValveMode::OutOfLaw;
        assert_eq!(satisfies(valve.constraints(&state).unwrap()[0]), good);
        for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
            assert_eq!(valve.residual(&state, method).unwrap().abs() < EXACT, good);
        }
    }
    assert!(valve.residual(&[0.0, P, 0.0], NcpMethod::Min).is_err());
}

#[test]
fn regulator_service_regions_and_pressure_coincidences() {
    let r = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(3.0 * P),
        ..Default::default()
    });
    for (state, mode) in [
        (
            [4.0 * P, 3.0 * P, 2.0],
            RegulatorMode::Pressure(PressureBranch::Regulating),
        ),
        (
            [2.0 * P, 2.0 * P, 2.0],
            RegulatorMode::Pressure(PressureBranch::WideOpen),
        ),
        (
            [3.0 * P, 3.0 * P, 2.0],
            RegulatorMode::Pressure(PressureBranch::Coincident),
        ),
        ([2.0 * P, 3.0 * P, 0.0], RegulatorMode::AutomaticClosed),
        (
            [2.0 * P, 2.0 * P, 0.0],
            RegulatorMode::ClosingBoundary(PressureBranch::WideOpen),
        ),
        (
            [3.0 * P, 3.0 * P, 0.0],
            RegulatorMode::ClosingBoundary(PressureBranch::Coincident),
        ),
        (
            [4.0 * P, 3.0 * P, 0.0],
            RegulatorMode::ClosingBoundary(PressureBranch::Regulating),
        ),
        ([2.0 * P, 2.0 * P, -1.0], RegulatorMode::OutOfLaw),
        ([2.0 * P, 1.9 * P, 0.0], RegulatorMode::OutOfLaw),
        ([2.0 * P, 3.0 * P, 2.0], RegulatorMode::OutOfLaw),
    ] {
        check_regulator(&r, state, mode);
    }
}

#[test]
fn commanded_closing_and_bypass_use_only_their_own_bounds() {
    let closed = Regulator::new(scales(), RegulatorCommand::ForcedClosed).unwrap();
    check_regulator(&closed, [P, 3.0 * P, 0.0], RegulatorMode::ForcedClosed);
    check_regulator(&closed, [3.0 * P, P, 0.0], RegulatorMode::ForcedClosed);
    check_regulator(&closed, [P, P, 1.0], RegulatorMode::OutOfLaw);
    let bypass = Regulator::new(
        scales(),
        RegulatorCommand::ForcedBypass(Bypass {
            internal_available: true,
            min_flow_kg_s: Some(-1.0),
            max_flow_kg_s: Some(2.0),
        }),
    )
    .unwrap();
    for (q, mode) in [
        (-1.1, RegulatorMode::OutsideTechnicalLimits),
        (-1.0, RegulatorMode::BypassReverse),
        (0.0, RegulatorMode::BypassStill),
        (2.0, RegulatorMode::BypassForward),
        (2.1, RegulatorMode::OutsideTechnicalLimits),
    ] {
        check_regulator(&bypass, [P, P, q], mode);
    }
    check_regulator(&bypass, [2.0 * P, P, 1.0], RegulatorMode::OutOfLaw);
    assert!(
        Regulator::new(
            scales(),
            RegulatorCommand::ForcedBypass(Bypass {
                internal_available: false,
                min_flow_kg_s: None,
                max_flow_kg_s: None,
            })
        )
        .is_err()
    );
}

#[test]
fn flow_projection_covers_saturated_undersupplied_and_zero_intervals() {
    let r = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(3.0 * P),
        flow_setpoint_kg_s: Some(2.0),
        max_flow_kg_s: Some(2.0),
        ..Default::default()
    });
    for (state, mode) in [
        (
            [4.0 * P, 2.5 * P, 2.0],
            RegulatorMode::FlowAtLimit(FlowLimit::Coincident),
        ),
        (
            [4.0 * P, 3.0 * P, 2.0],
            RegulatorMode::FlowPressureBoundary(FlowLimit::Coincident, PressureBranch::Regulating),
        ),
        (
            [4.0 * P, 3.0 * P, 1.0],
            RegulatorMode::Pressure(PressureBranch::Regulating),
        ),
        (
            [2.0 * P, 2.0 * P, 1.0],
            RegulatorMode::Pressure(PressureBranch::WideOpen),
        ),
        ([2.0 * P, 2.5 * P, 0.0], RegulatorMode::AutomaticClosed),
        (
            [2.0 * P, 2.0 * P, 0.0],
            RegulatorMode::ClosingBoundary(PressureBranch::WideOpen),
        ),
        ([4.0 * P, 3.5 * P, 2.0], RegulatorMode::OutOfLaw),
        ([4.0 * P, 3.0 * P, 2.1], RegulatorMode::OutOfLaw),
    ] {
        check_regulator(&r, state, mode);
    }
    let zero = regulator(RegulatorService {
        max_flow_kg_s: Some(0.0),
        ..Default::default()
    });
    for p2 in [0.5 * P, P, 1.5 * P] {
        check_regulator(&zero, [P, p2, 0.0], RegulatorMode::ZeroFlowLimit);
    }
    check_regulator(&zero, [P, P, 0.1], RegulatorMode::OutOfLaw);
    let only_flow = regulator(RegulatorService {
        flow_setpoint_kg_s: Some(2.0),
        ..Default::default()
    });
    check_regulator(
        &only_flow,
        [2.0 * P, P, 2.0],
        RegulatorMode::FlowAtLimit(FlowLimit::Setpoint),
    );
    let cap = regulator(RegulatorService {
        flow_setpoint_kg_s: Some(3.0),
        max_flow_kg_s: Some(2.0),
        ..Default::default()
    });
    check_regulator(
        &cap,
        [2.0 * P, P, 2.0],
        RegulatorMode::FlowAtLimit(FlowLimit::Maximum),
    );
}

#[test]
fn calibrated_open_loss_is_zero_at_rest_and_has_no_dead_band() {
    let loss = OpenLoss::from_fixed_loss(0.25 * P, 2.0, "bench P3 / row 8").unwrap();
    assert!(OpenLoss::from_fixed_loss(P, 0.0, "bench P3 / row 8").is_err());
    assert!(OpenLoss::from_fixed_loss(P, 2.0, " ").is_err());
    assert_eq!(loss.reference().unwrap().source(), "bench P3 / row 8");
    assert_eq!(loss.pressure_loss(0.0), 0.0);
    assert_eq!(loss.pressure_loss(2.0), 0.25 * P);
    let r = regulator(RegulatorService {
        open_loss: loss,
        ..Default::default()
    });
    check_regulator(
        &r,
        [4.0 * P, 3.75 * P, 2.0],
        RegulatorMode::Pressure(PressureBranch::WideOpen),
    );
    check_regulator(
        &r,
        [4.0 * P, 3.9375 * P, 1.0],
        RegulatorMode::Pressure(PressureBranch::WideOpen),
    );
    check_regulator(&r, [4.0 * P, 3.9375 * P, 0.0], RegulatorMode::OutOfLaw);
}

#[test]
fn service_technical_limits_only_apply_while_passing_and_are_inclusive() {
    let r = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(3.0 * P),
        limits: ServiceLimits {
            min_inlet_pressure_pa_abs: Some(4.0 * P),
            max_outlet_pressure_pa_abs: Some(3.0 * P),
            min_pressure_drop_pa: Some(P),
            max_pressure_drop_pa: Some(P),
        },
        ..Default::default()
    });
    check_regulator(
        &r,
        [4.0 * P, 3.0 * P, 1.0],
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
    check_regulator(
        &r,
        [5.0 * P, 3.0 * P, 1.0],
        RegulatorMode::OutsideTechnicalLimits,
    );
    check_regulator(
        &r,
        [3.5 * P, 3.0 * P, 1.0],
        RegulatorMode::OutsideTechnicalLimits,
    );
    check_regulator(&r, [2.0 * P, 5.0 * P, 0.0], RegulatorMode::AutomaticClosed);
    assert!(
        Regulator::new(
            scales(),
            RegulatorCommand::InService(RegulatorService {
                limits: ServiceLimits {
                    min_pressure_drop_pa: Some(P),
                    max_pressure_drop_pa: Some(0.5 * P),
                    ..Default::default()
                },
                ..Default::default()
            })
        )
        .is_err()
    );
}

#[test]
fn droop_equalizes_the_share_and_local_jacobians_match_finite_differences() {
    let r = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(3.0 * P),
        droop_pa_per_kg_s: 0.2 * P,
        open_loss: OpenLoss::quadratic(0.01 * P).unwrap(),
        ..Default::default()
    });
    for q in [1.0, 2.0, 3.0] {
        let outlet = (3.0 - q * 0.2) * P;
        check_regulator(
            &r,
            [4.0 * P, outlet, q],
            RegulatorMode::Pressure(PressureBranch::Regulating),
        );
        if q != 2.0 {
            assert!(
                r.residual(&[4.0 * P, 2.6 * P, q], NcpMethod::Min)
                    .unwrap()
                    .abs()
                    > 0.01
            );
        }
    }
    for state in [[4.0 * P, 2.6 * P, 2.0], [2.0 * P, 1.96 * P, 2.0]] {
        for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
            let dual = std::array::from_fn(|i| Dual::<3>::variable(state[i], i));
            let res = r.residual(&dual, method).unwrap();
            for i in 0..3 {
                let mut a = state;
                let mut b = state;
                let h = if i == 2 { 1e-5 } else { 0.1 };
                a[i] -= h;
                b[i] += h;
                let finite =
                    (r.residual(&b, method).unwrap() - r.residual(&a, method).unwrap()) / (2.0 * h);
                assert!(
                    (finite - res.gradient()[i]).abs() < 2e-8,
                    "{state:?} {method:?} {i}"
                );
            }
        }
    }
}

#[test]
fn a_regulated_offtake_preserves_the_upstream_pipe_pressure() {
    use gazflow_core::elements::pipe::{IsothermalGas, PipeCell, PipeFriction};
    use gazflow_core::gas::composition::{Component, Composition};
    use gazflow_core::gas::eos::IdealGas;
    use gazflow_core::units::Temperature;
    use std::f64::consts::PI;

    // Synthetic ideal gas at the declared normal state, with no imported density assumption.
    let r = 500.0;
    let gas = IdealGas::with_specific_gas_constant(2300.0, r).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temp = 288.15;
    let temp_units = Temperature::from_kelvin(temp).unwrap();
    let closure = IsothermalGas::new(&gas, &composition, temp_units);
    let flow: f64 = 8.0 * 101_325.0 / (r * 273.15);
    let pipe = PipeCell {
        length_m: 30_000.0,
        diameter_m: 0.7,
        roughness_m: 1e-5,
        elevation_change_m: 0.0,
        efficiency: 1.0,
        friction: PipeFriction::Constant(0.012),
    };
    let supply: f64 = 70.0 * P;
    let area = PI * pipe.diameter_m.powi(2) / 4.0;
    let pressure_before_regulator = (supply.powi(2)
        - 0.012 * r * temp * pipe.length_m * flow.powi(2) / (pipe.diameter_m * area.powi(2)))
    .sqrt();
    assert!(pressure_before_regulator > 69.0 * P);
    assert!(
        pipe.residual(&[supply, pressure_before_regulator, flow], &closure)
            .unwrap()
            .abs()
            / supply.powi(2)
            < EXACT
    );
    let valve = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(20.0 * P),
        ..Default::default()
    });
    check_regulator(
        &valve,
        [pressure_before_regulator, 20.0 * P, flow],
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
}

#[test]
fn a_cascade_and_different_parallel_setpoints_select_the_physical_branch() {
    let valve = |setpoint| {
        regulator(RegulatorService {
            pressure_setpoint_pa_abs: Some(setpoint * P),
            ..Default::default()
        })
    };
    let first = valve(30.0);
    let higher = valve(35.0);
    check_regulator(
        &first,
        [60.0 * P, 30.0 * P, 8.0],
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
    check_regulator(
        &higher,
        [30.0 * P, 30.0 * P, 8.0],
        RegulatorMode::Pressure(PressureBranch::WideOpen),
    );
    check_regulator(
        &first,
        [60.0 * P, 35.0 * P, 0.0],
        RegulatorMode::AutomaticClosed,
    );
    check_regulator(
        &higher,
        [60.0 * P, 35.0 * P, 8.0],
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
}

#[test]
fn identical_parallel_valves_without_droop_leave_the_split_undetermined() {
    let r = regulator(RegulatorService {
        pressure_setpoint_pa_abs: Some(3.0 * P),
        ..Default::default()
    });
    for (q1, q2) in [(1.0, 3.0), (2.0, 2.0), (3.0, 1.0)] {
        for q in [q1, q2] {
            check_regulator(
                &r,
                [4.0 * P, 3.0 * P, q],
                RegulatorMode::Pressure(PressureBranch::Regulating),
            );
            let state = [
                Dual::<1>::from_f64(4.0 * P),
                Dual::from_f64(3.0 * P),
                Dual::variable(q, 0),
            ];
            assert_eq!(
                r.residual(&state, NcpMethod::Min).unwrap().gradient(),
                &[0.0]
            );
        }
        assert_eq!(q1 + q2, 4.0);
    }
}
