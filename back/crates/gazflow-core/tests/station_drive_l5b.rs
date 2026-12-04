use gazflow_core::elements::station::drive::{
    DriveEnergy, DriveError, DriveLaw, DriveOperation, ElectricalInput, GasWithdrawal,
    station_mass_balance,
};
use gazflow_core::gas::{
    calorific::{CombustionTemperature, MeteringTemperature, calculate},
    composition::{Component, Composition},
};
use gazflow_core::network::{Drive, DriveKind};
use gazflow_core::real::{Dual, Real};
use gazflow_core::units::Temperature;

fn drive(id: &str, kind: DriveKind, power: &[f64], energy: Option<[f64; 3]>) -> DriveLaw {
    DriveLaw::from_gaslib(&Drive {
        id: id.into(),
        kind,
        max_power_coefficients: Some(power.to_vec()),
        energy_rate_coefficients: energy.map(Vec::from),
        max_power_measurements: Vec::new(),
        energy_consumption_measurements: Vec::new(),
    })
    .unwrap()
}

fn gas(composition: &Composition) -> DriveEnergy<'_> {
    DriveEnergy::NetworkGas {
        composition,
        combustion_temperature: CombustionTemperature::C25,
    }
}

const CS8_DRIVE1_4197: [f64; 9] = [
    218.901581627,
    3.39006873561,
    -0.000240713587488,
    -0.956199536368,
    -0.0210381500319,
    1.49313052539e-6,
    -0.0378285128524,
    3.70211499791e-5,
    -2.68548655643e-9,
];

#[test]
fn gaslib_4197_turbine_uses_rpm_celsius_and_column_first_coefficients() {
    let drive = drive(
        "drive_1",
        DriveKind::GasTurbine,
        &CS8_DRIVE1_4197,
        Some([27000., 1.83, 2.50638780425e-19]),
    );
    for (n, ambient_c, observed_kw) in [(4778., -5., 11260.), (6825., 25., 10325.)] {
        let kelvin = Temperature::from_kelvin(ambient_c + 273.15).unwrap();
        let max = drive.maximum_shaft_power_w(n / 60., Some(kelvin)).unwrap();
        // Independent source measurement, not an exact interpolation constraint for the fit.
        assert!((max / 1e3 - observed_kw).abs() < 1.0);
    }
    let composition = Composition::pure(Component::Methane);
    let point = drive
        .evaluate(
            DriveOperation::Running {
                shaft_power_w: 10_500_000.,
                speed_per_s: 4778. / 60.,
                ambient_temperature_k: Some(Temperature::from_kelvin(268.15).unwrap()),
            },
            Some(gas(&composition)),
        )
        .unwrap();
    assert_eq!(drive.id(), "drive_1");
    assert!((point.input_power_w - 46_215_000.).abs() < 1e-4);
    assert!(point.shaft_power_margin_w.unwrap() > 0.);
    let net = calculate(
        &composition,
        CombustionTemperature::C25,
        MeteringTemperature::C0,
    )
    .net_j_kg;
    assert!((point.mass_fuel_kg_s - 46_215_000. / net).abs() < 1e-12);
    assert_eq!(point.electrical_input_w, 0.);
    assert!(drive.maximum_shaft_power_w(100.0, None).is_err());
}

#[test]
fn gaslib_582_motor_reproduces_maximum_power_and_consumption_measurements() {
    let drive = drive(
        "drive_2",
        DriveKind::GasDrivenMotor,
        &[230.514705882, 24.4195632799, 0.00423351158645],
        Some([2629., 2.47428571429, 1.37142857143e-05]),
    );
    for (n, max_kw) in [(165., 4375.), (250., 6600.), (330., 8750.)] {
        assert!(
            (drive.maximum_shaft_power_w(n / 60., None).unwrap() / 1000. - max_kw).abs() < 1e-6
        );
    }
    let gas_mix = Composition::methane_hydrogen(0.2).unwrap();
    let full = drive
        .evaluate(
            DriveOperation::Running {
                shaft_power_w: 7_000_000.,
                speed_per_s: 330. / 60.,
                ambient_temperature_k: None,
            },
            Some(gas(&gas_mix)),
        )
        .unwrap();
    assert!((full.input_power_w - 20_621_000.).abs() < 1e-4);
    let net = calculate(
        &gas_mix,
        CombustionTemperature::C25,
        MeteringTemperature::C0,
    )
    .net_j_kg;
    assert!((full.mass_fuel_kg_s - 20_621_000. / net).abs() < 1e-12);
    assert!(full.shaft_power_margin_w.unwrap() > 0.);
}

#[test]
fn historical_11_fuel_rate_and_two_station_mass_balances_are_explicit() {
    let drive = drive(
        "P_CS2_M4",
        DriveKind::GasTurbine,
        &[
            -1507.55,
            3.23595,
            -0.000215272,
            9.38,
            -0.02044,
            1.35429e-6,
            0.0448214,
            -8.49405e-05,
            5.83333e-9,
        ],
        Some([5000., 2.5, 0.]),
    );
    let composition = Composition::pure(Component::Methane);
    let ambient = Some(Temperature::from_kelvin(288.15).unwrap());
    let point = drive
        .evaluate(
            DriveOperation::Running {
                shaft_power_w: 8_000_000.,
                speed_per_s: 6000. / 60.,
                ambient_temperature_k: ambient,
            },
            Some(gas(&composition)),
        )
        .unwrap();
    assert_eq!(point.input_power_w, 25_000_000.);
    let from_inlet =
        station_mass_balance(12.0, point.mass_fuel_kg_s, GasWithdrawal::Suction).unwrap();
    assert!((from_inlet.inlet_kg_s - from_inlet.outlet_kg_s - point.mass_fuel_kg_s).abs() < 1e-12);
    assert_eq!(from_inlet.separate_fuel_withdrawal_kg_s, 0.);
    let separate =
        station_mass_balance(12.0, point.mass_fuel_kg_s, GasWithdrawal::SeparateNode).unwrap();
    assert_eq!(separate.inlet_kg_s, separate.outlet_kg_s);
    assert_eq!(separate.separate_fuel_withdrawal_kg_s, point.mass_fuel_kg_s);
    assert!(station_mass_balance(0.0, point.mass_fuel_kg_s, GasWithdrawal::Suction).is_err());
    let idle = drive
        .evaluate(
            DriveOperation::Running {
                shaft_power_w: 0.,
                speed_per_s: 6000. / 60.,
                ambient_temperature_k: ambient,
            },
            Some(gas(&composition)),
        )
        .unwrap();
    let off = drive.evaluate::<f64>(DriveOperation::Off, None).unwrap();
    assert_eq!(idle.input_power_w, 5_000_000.);
    assert_eq!(off.input_power_w, 0.);
    assert_eq!(off.mass_fuel_kg_s, 0.);
}

#[test]
fn declared_mass_lhv_is_used_and_validated() {
    let drive = drive(
        "G",
        DriveKind::GasDrivenMotor,
        &[2500., 0., 0.],
        Some([0., 2., 0.]),
    );
    let operation = DriveOperation::Running {
        shaft_power_w: 3_000_000.,
        speed_per_s: 2.,
        ambient_temperature_k: None,
    };
    let point = drive
        .evaluate(
            operation,
            Some(DriveEnergy::NetworkGasLhv {
                net_j_kg: 50_000_000.,
            }),
        )
        .unwrap();
    assert_eq!(point.net_calorific_value_j_kg, Some(50_000_000.));
    assert_eq!(point.shaft_power_margin_w, Some(-500_000.));
    assert!((point.mass_fuel_kg_s - 0.12_f64).abs() < 1e-12);
    for invalid in [0., f64::NAN, f64::INFINITY] {
        assert_eq!(
            drive
                .evaluate(
                    operation,
                    Some(DriveEnergy::NetworkGasLhv { net_j_kg: invalid })
                )
                .unwrap_err(),
            DriveError::Parameter("net mass calorific value, J/kg"),
        );
    }
}

#[test]
fn electricity_never_draws_gas_and_does_not_infer_efficiency() {
    let drive = drive(
        "E-1",
        DriveKind::ElectricMotor,
        &[0., 10., 0.],
        Some([0., 1.1, 0.]),
    );
    let point = || DriveOperation::Running {
        shaft_power_w: 500_000.,
        speed_per_s: 2.,
        ambient_temperature_k: None,
    };
    assert_eq!(
        drive.evaluate(point(), None).unwrap_err(),
        DriveError::MissingEnergyConvention
    );
    let curve = drive
        .evaluate(
            point(),
            Some(DriveEnergy::Electrical(ElectricalInput::CatalogInputCurve)),
        )
        .unwrap();
    assert!((curve.electrical_input_w - 550_000.).abs() < 1e-8);
    assert_eq!(curve.mass_fuel_kg_s, 0.);
    let efficiency = drive
        .evaluate(
            point(),
            Some(DriveEnergy::Electrical(ElectricalInput::Efficiency(0.8))),
        )
        .unwrap();
    assert_eq!(efficiency.electrical_input_w, 625_000.);
    assert!(efficiency.shaft_power_margin_w.unwrap() > 0.);
    assert!(
        drive
            .evaluate(
                point(),
                Some(DriveEnergy::Electrical(ElectricalInput::Efficiency(1.01)))
            )
            .is_err()
    );
    let drive = superposed_electric();
    assert!(drive.maximum_shaft_power_w(100.0, None).is_err());
    assert!(
        (drive
            .maximum_shaft_power_w(4778. / 60., Some(Temperature::from_kelvin(268.15).unwrap()))
            .unwrap()
            - 11_260_221.816988944)
            .abs()
            < 1e-5
    );
}

fn superposed_electric() -> DriveLaw {
    drive("E-2", DriveKind::ElectricMotor, &CS8_DRIVE1_4197, None)
}

#[test]
fn rate_and_power_limits_are_differentiable_and_a_negative_margin_is_named() {
    let drive = drive(
        "G",
        DriveKind::GasDrivenMotor,
        &[100., 2., 0.005],
        Some([100., 2., 0.0001]),
    );
    let composition = Composition::pure(Component::Methane);
    let requested = Dual::<2>::variable(5e6, 1);
    let point = drive
        .evaluate(
            DriveOperation::Running {
                shaft_power_w: requested,
                speed_per_s: Dual::variable(10.0, 0),
                ambient_temperature_k: None,
            },
            Some(gas(&composition)),
        )
        .unwrap();
    let margin = point.shaft_power_margin_w.unwrap();
    assert!(margin.value() < 0.);
    assert!((margin.gradient()[0] - 1000. * 60. * (2. + 2. * 0.005 * 600.)).abs() < 1e-7);
    assert_eq!(margin.gradient()[1], -1.);
    assert!((point.input_power_w.gradient()[1] - (2. + 2. * 0.0001 * 5000.)).abs() < 1e-12);
    let balance = station_mass_balance(
        Dual::from_f64(100.),
        point.mass_fuel_kg_s,
        GasWithdrawal::Suction,
    )
    .unwrap();
    assert_eq!(
        balance.outlet_kg_s.gradient()[1],
        -point.mass_fuel_kg_s.gradient()[1]
    );
    let inert = Composition::pure(Component::Nitrogen);
    assert!(
        drive
            .evaluate(
                DriveOperation::Running {
                    shaft_power_w: 5e6,
                    speed_per_s: 10.,
                    ambient_temperature_k: None
                },
                Some(gas(&inert))
            )
            .is_err()
    );
}
