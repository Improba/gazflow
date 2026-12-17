//! R04. Check XML measurements against the drive actually loaded by the GasLib importer.
//! See docs/science/validation/stations/entrainements-r04.md.

use std::{collections::BTreeMap, fs};

use gazflow_core::{
    elements::station::drive::{DriveEnergy, DriveError, DriveLaw, DriveOperation},
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature, calculate},
        composition::{Component, Composition},
    },
    network::{Drive, DriveKind, StationEquipment},
    result::Fingerprint,
    units::Temperature,
};
use gazflow_io::{v2::gaslib, workspace};

fn catalogue(size: usize) -> BTreeMap<String, StationEquipment> {
    let name = format!("GasLib-{size}.cs");
    let path = workspace::data_dir().join(&name);
    let hashes =
        fs::read_to_string(workspace::docs_dir().join("testing/references/gaslib-import.sha256"))
            .unwrap();
    let expected = hashes
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(digest, file)| (file == name).then_some(digest))
        .unwrap_or_else(|| panic!("missing fingerprint for {name}"));
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(Fingerprint::from_bytes(&bytes).as_str(), expected, "{name}");
    gaslib::load_compressor_catalog(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn linked_drive<'a>(station: &'a StationEquipment, compressor: &str, id: &str) -> &'a Drive {
    let unit = station
        .compressors
        .iter()
        .find(|c| c.id == compressor)
        .unwrap();
    assert_eq!(unit.drive_id, id);
    station
        .drives
        .iter()
        .find(|d| d.id == unit.drive_id)
        .unwrap()
}

// Same tolerances and calorific-value convention as gazflow-core/tests/station_drive_l5b.rs.
fn check_measurements(
    drive: &Drive,
    gas: Composition,
    tolerance_kw: f64,
    reference_rpm: f64,
    reference_ambient_k: Option<f64>,
    reference_shaft_w: f64,
) {
    let law = DriveLaw::from_gaslib(drive).unwrap();
    for measurement in &drive.max_power_measurements {
        let maximum = law
            .maximum_shaft_power_w(measurement.speed_per_s, measurement.ambient_temperature_k)
            .unwrap();
        assert!(
            ((maximum - measurement.max_power_w) / 1000.).abs() < tolerance_kw,
            "{}: {measurement:?}, calculated {maximum} W",
            drive.id
        );
    }

    // The energy series has no associated shaft speed. Use the same fixed
    // envelope point as the core test, not a fitted turbine efficiency.
    let net = calculate(&gas, CombustionTemperature::C25, MeteringTemperature::C0).net_j_kg;
    for measurement in &drive.energy_consumption_measurements {
        let point = law
            .evaluate(
                DriveOperation::Running {
                    shaft_power_w: measurement.compressor_power_w,
                    speed_per_s: reference_rpm / 60.,
                    ambient_temperature_k: reference_ambient_k
                        .map(|k| Temperature::from_kelvin(k).unwrap()),
                },
                Some(DriveEnergy::NetworkGas {
                    composition: &gas,
                    combustion_temperature: CombustionTemperature::C25,
                }),
            )
            .unwrap();
        let fuel_w = measurement.fuel_consumption_w;
        assert!(
            (point.input_power_w - fuel_w).abs() < 1e-4,
            "{}: {measurement:?}, calculated {} W",
            drive.id,
            point.input_power_w
        );
        assert!((point.mass_fuel_kg_s - fuel_w / net).abs() < 1e-12);
        if measurement.compressor_power_w == reference_shaft_w {
            assert!(point.shaft_power_margin_w.unwrap() > 0.);
        }
    }
}

#[test]
fn imported_4197_turbine_matches_the_published_measurements() {
    let stations = catalogue(4197);
    let drive = linked_drive(&stations["compressorStation_8"], "compressor_1", "drive_1");
    assert_eq!(drive.kind, DriveKind::GasTurbine);
    assert_eq!(drive.max_power_measurements.len(), 16);
    assert_eq!(drive.energy_consumption_measurements.len(), 5);
    // SI anchors catch an erroneous scale shared by the fit and the measurements.
    assert!(drive.max_power_measurements.iter().any(|m| {
        m.speed_per_s == 4778. / 60.
            && m.ambient_temperature_k
                .is_some_and(|t| t.kelvin() == 268.15)
            && m.max_power_w == 11_260_000.
    }));
    assert!(
        drive.energy_consumption_measurements.iter().any(|m| {
            m.compressor_power_w == 10_500_000. && m.fuel_consumption_w == 46_215_000.
        })
    );
    check_measurements(
        drive,
        Composition::pure(Component::Methane),
        1.,
        4778.,
        Some(268.15),
        10_500_000.,
    );
}

#[test]
fn imported_582_motor_matches_the_quadratic_consumption_curve() {
    let stations = catalogue(582);
    let drive = linked_drive(&stations["compressorStation_5"], "compressor_2", "drive_2");
    assert_eq!(drive.kind, DriveKind::GasDrivenMotor);
    assert_eq!(drive.max_power_measurements.len(), 3);
    assert_eq!(drive.energy_consumption_measurements.len(), 3);
    assert!(drive.max_power_measurements.iter().any(|m| {
        m.speed_per_s == 330. / 60.
            && m.ambient_temperature_k.is_none()
            && m.max_power_w == 8_750_000.
    }));
    assert!(
        drive
            .energy_consumption_measurements
            .iter()
            .any(|m| { m.compressor_power_w == 7_000_000. && m.fuel_consumption_w == 20_621_000. })
    );
    check_measurements(
        drive,
        Composition::methane_hydrogen(0.2).unwrap(),
        1e-6,
        330.,
        None,
        7_000_000.,
    );
}

#[test]
fn original_135_has_no_measured_consumption_and_refuses_a_megawatt() {
    let stations = catalogue(135);
    assert_eq!(stations.len(), 29);
    for (name, station) in &stations {
        assert_eq!(station.drives.len(), 1, "{name}");
        let drive = &station.drives[0];
        assert_eq!(drive.kind, DriveKind::GasTurbine, "{name}");
        assert_eq!(
            drive.energy_rate_coefficients.as_deref(),
            Some(&[0.01, 0., 0.][..]),
            "{name}"
        );
        assert!(drive.energy_consumption_measurements.is_empty(), "{name}");
    }
    let drive = linked_drive(&stations["compressorStation_2"], "compressor_2", "drive_2");
    let law = DriveLaw::from_gaslib(drive).unwrap();
    let ambient = Some(Temperature::from_kelvin(288.15).unwrap());
    let speed = 5300. / 60.;
    assert!(law.maximum_shaft_power_w(speed, ambient).unwrap() > 1e6);
    let evaluate = |shaft_power_w: f64| {
        law.evaluate(
            DriveOperation::Running {
                shaft_power_w,
                speed_per_s: speed,
                ambient_temperature_k: ambient,
            },
            Some(DriveEnergy::NetworkGasLhv { net_j_kg: 50e6 }),
        )
    };
    assert_eq!(evaluate(10.).unwrap().input_power_w, 10.);
    assert_eq!(evaluate(1e6).unwrap_err(), DriveError::InputBelowShaftPower);
}
