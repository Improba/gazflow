use gazflow_core::{
    elements::station::{
        piston::{Piston, PistonDiagnostic},
        thermo::{MachineError, Suction},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Compressor, CompressorKind},
    real::{Dual, Real},
    units::{Pressure, Temperature},
};

fn pressure(pa: f64) -> Pressure {
    Pressure::from_pascals(pa).unwrap()
}

fn suction() -> Suction<'static> {
    static EOS: std::sync::LazyLock<IdealGas> =
        std::sync::LazyLock::new(|| IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap());
    Suction::evaluate(
        &*EOS,
        pressure(3e6),
        Temperature::from_kelvin(300.0).unwrap(),
        &Composition::pure(Component::Methane),
    )
    .unwrap()
}

fn machine(max_torque_nm: f64, additional_reduction: Option<f64>) -> Compressor {
    Compressor {
        id: "compressor_2".into(),
        drive_id: "drive_2".into(),
        speed_bounds_per_s: Bounds {
            min: Some(165.0 / 60.0),
            max: Some(350.0 / 60.0),
        },
        machine: CompressorKind::Piston {
            operating_volume_m3: 0.5,
            max_torque_nm,
            max_compression_ratio: Some(2.0),
            adiabatic_efficiency: Some(0.95),
            additional_volume_flow_reduction: additional_reduction,
        },
    }
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

#[test]
fn displacement_head_temperature_and_torque_match_the_hand_point() {
    let piston = Piston::new(&machine(100_000.0, None)).unwrap();
    // With p1=3 MPa, T1=300 K, Rs=500 and cp=1750: rho1=20, kappa=7/5.
    let ratio = 1.1_f64.powf(3.5);
    let point = piston
        .evaluate(&suction(), pressure(3e6 * ratio), 50.0, 5.0)
        .unwrap();
    let expected_power = 50.0 * 52_500.0 / 0.95;
    let expected_torque = expected_power / (std::f64::consts::TAU * 5.0);
    near(point.compression.inlet_volume_flow_m3_s, 2.5, 1e-14);
    near(point.volume_flow_residual_m3_s, 0.0, 1e-14);
    near(point.compression.adiabatic_head_j_kg, 52_500.0, 1e-9);
    near(
        point.compression.outlet_temperature_k.kelvin(),
        300.0 + 30.0 / 0.95,
        1e-10,
    );
    near(point.compression.shaft_power_w, expected_power, 1e-7);
    near(point.shaft_torque_nm, expected_torque, 1e-8);
    near(point.margins.speed_min_per_s, 2.25, 1e-14);
    near(point.margins.speed_max_per_s, 5.0 / 6.0, 1e-14);
    near(
        point.margins.compression_ratio_max.unwrap(),
        2.0 - ratio,
        1e-14,
    );
    near(
        point.margins.torque_max_nm.unwrap(),
        100_000.0 - expected_torque,
        1e-8,
    );
    assert!(point.diagnostics.is_empty());
}

#[test]
fn published_gaslib_582_record_keeps_unknown_limits_visible() {
    // Public GasLib reference article, figure 17. Maximal torque = 0 kNm,
    // maximum compression ratio = 2, additional flow reduction = 0.35.
    let piston = Piston::new(&machine(0.0, Some(0.35))).unwrap();
    let nominal = piston
        .evaluate(&suction(), pressure(6e6), 55.0 / 2.0, 2.75)
        .unwrap();
    near(nominal.volume_flow_residual_m3_s, 0.0, 1e-14);
    near(nominal.margins.compression_ratio_max.unwrap(), 0.0, 1e-14);
    assert!(nominal.margins.torque_max_nm.is_none());
    assert_eq!(
        nominal.diagnostics,
        [PistonDiagnostic::UnspecifiedZeroMaximumTorque]
    );

    let reduced = piston
        .evaluate(&suction(), pressure(6e6), 20.0, 2.75)
        .unwrap();
    near(reduced.volume_flow_residual_m3_s, -0.375, 1e-14);
    assert!(
        reduced
            .diagnostics
            .contains(&PistonDiagnostic::UndocumentedReducedFlow { factor: 0.35 })
    );
}

#[test]
fn nominal_volume_equation_has_exact_automatic_derivatives() {
    let piston = Piston::new(&machine(100_000.0, None)).unwrap();
    let q = Dual::<2>::variable(2.5, 0);
    let speed = Dual::<2>::variable(5.5, 1);
    let residual = piston.volume_flow_residual(q, speed);
    assert_eq!(residual.value(), -0.25);
    assert_eq!(residual.gradient(), &[1.0, -0.5]);
}

#[test]
fn technical_margins_and_invalid_state_are_distinct() {
    let piston = Piston::new(&machine(5_000.0, None)).unwrap();
    let point = piston
        .evaluate(&suction(), pressure(6.6e6), 60.0, 6.0)
        .unwrap();
    near(point.volume_flow_residual_m3_s, 0.0, 1e-14);
    assert!(point.margins.speed_max_per_s < 0.0);
    assert!(point.margins.compression_ratio_max.unwrap() < 0.0);
    assert!(point.margins.torque_max_nm.unwrap() < 0.0);
    assert!(
        piston
            .evaluate(&suction(), pressure(2e6), 0.0, 3.0)
            .is_err()
    );
    assert!(
        piston
            .evaluate(&suction(), pressure(3e6), 0.0, f64::NAN)
            .is_err()
    );

    let mut invalid = machine(5_000.0, None);
    invalid.speed_bounds_per_s.min = Some(6.0);
    assert!(matches!(
        Piston::new(&invalid),
        Err(MachineError::Invalid("piston shaft speed bounds"))
    ));
}
