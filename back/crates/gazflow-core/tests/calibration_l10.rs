use std::collections::BTreeMap;

use gazflow_core::{
    calibration::{
        CalibrationOptions, CalibrationStatus, Identifiability, Measurement, MeasurementQuantity,
        MeasurementUnit, OperatingPoint, Parameter, ParameterQuantity, PressureBasis, calibrate,
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const TRUE_ROUGHNESS_M: [f64; 2] = [0.00015, 0.00070];

fn network(roughness: [f64; 2]) -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"entry","kind":"entry","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"left","from":"entry","to":"exit","length_m":20000.0,
             "diameter_m":0.65,"roughness_m":roughness[0]},
            {"kind":"pipe","id":"right","from":"entry","to":"exit","length_m":30000.0,
             "diameter_m":0.70,"roughness_m":roughness[1]}
        ]
    }))
    .unwrap()
}

fn point(time: &str, anchor: f64, withdrawal: f64) -> OperatingPoint {
    OperatingPoint {
        time: time.to_owned(),
        conditions: SimulationConditions {
            pressure_pa_abs: BTreeMap::from([(
                "entry".to_owned(),
                Pressure::from_pascals(anchor).unwrap(),
            )]),
            mass_injection_kg_s: BTreeMap::from([(
                "exit".to_owned(),
                MassFlow::from_kg_per_second(-withdrawal).unwrap(),
            )]),
            ..Default::default()
        },
    }
}

fn model_options() -> ModelOptions {
    ModelOptions {
        eos: EosModel::IdealGas,
        friction: FrictionLaw::ColebrookWhite,
        ..Default::default()
    }
}

fn stamp(network: &Network, conditions: &SimulationConditions) -> ModelStamp {
    ModelStamp::new(
        model_options(),
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn parameter(pipe: &str, initial: f64) -> Parameter {
    Parameter {
        id: pipe.into(),
        pipe_ids: vec![pipe.into()],
        quantity: ParameterQuantity::RoughnessM,
        lower: 0.00003,
        upper: 0.003,
        initial,
    }
}

fn pressure(value: f64, time: &str) -> Measurement {
    Measurement {
        object_id: "exit".into(),
        time: Some(time.into()),
        quantity: MeasurementQuantity::Pressure,
        value,
        unit: Some(MeasurementUnit::Bar),
        standard_deviation: Some(0.003),
        pressure_basis: Some(PressureBasis::Gauge),
        atmospheric_pressure_pa_abs: Some(98_000.0),
        normal_reference: None,
    }
}

fn flow(value: f64, time: &str) -> Measurement {
    Measurement {
        object_id: "left".into(),
        time: Some(time.into()),
        quantity: MeasurementQuantity::MassFlow,
        value,
        unit: Some(MeasurementUnit::KgPerS),
        standard_deviation: Some(0.05),
        pressure_basis: None,
        atmospheric_pressure_pa_abs: None,
        normal_reference: None,
    }
}

#[test]
fn twin_recovers_roughness_with_known_noise_and_records_every_rejected_row() {
    let points = [
        point("2026-12-04T10:00:00Z", 5_000_000.0, 68.0),
        point("2026-12-04T11:00:00Z", 4_800_000.0, 114.0),
        point("2026-12-04T12:00:00Z", 5_200_000.0, 139.0),
    ];
    let equivalent_offset_times = [
        "2026-12-04T11:00:00+01:00",
        "2026-12-04T12:00:00+01:00",
        "2026-12-04T13:00:00+01:00",
    ];
    let truth = network(TRUE_ROUGHNESS_M);
    let initial = network([0.0003, 0.0003]);
    let eos = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(293.15).unwrap(),
    );
    let mut measurements = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let state = steady::solve(
            &truth,
            &p.conditions,
            &config,
            None,
            stamp(&truth, &p.conditions),
        )
        .unwrap();
        let recovered = state.values();
        // These offsets are a fixed, declared realization of the known standard deviations.
        let pressure_noise_pa = [40.0, -95.0, 55.0][i];
        let flow_noise_kg_s = [0.015, -0.024, 0.009][i];
        measurements.push(pressure(
            (recovered.pressure_pa_abs["exit"] - 98_000.0 + pressure_noise_pa) / 100_000.0,
            equivalent_offset_times[i],
        ));
        measurements.push(flow(
            recovered.mass_flow_kg_s["left"] + flow_noise_kg_s,
            &p.time,
        ));
    }
    let mut missing_unit = measurements[0].clone();
    missing_unit.unit = None;
    let mut wrong_date = measurements[1].clone();
    wrong_date.time = Some("2026-12-04T15:00:00Z".into());
    let mut invalid_uncertainty = measurements[1].clone();
    invalid_uncertainty.standard_deviation = Some(0.0);
    let mut missing_atmosphere = measurements[0].clone();
    missing_atmosphere.atmospheric_pressure_pa_abs = None;
    measurements.extend([
        missing_unit,
        wrong_date,
        invalid_uncertainty,
        missing_atmosphere,
    ]);

    let parameters = [parameter("left", 0.0003), parameter("right", 0.0003)];
    let result = calibrate(
        &initial,
        &parameters,
        &points,
        &measurements,
        &config,
        &CalibrationOptions {
            model_options: model_options(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(result.status, CalibrationStatus::Completed);
    assert_eq!(result.identifiability, Identifiability::Identified);
    assert_eq!(result.rank, 2);
    assert_eq!(result.pressure_statistics.count, 3);
    assert_eq!(result.flow_statistics.count, 3);
    assert_eq!(
        result
            .rejected
            .iter()
            .map(|row| row.row)
            .collect::<Vec<_>>(),
        [7, 8, 9, 10]
    );
    let covariance = result.covariance.as_ref().unwrap();
    assert!(covariance[0][0] > 0.0 && covariance[1][1] > 0.0);
    assert!((covariance[0][1] - covariance[1][0]).abs() < 1e-14);
    for (number, estimate) in result.estimates.iter().enumerate() {
        let [lo, hi] = estimate.confidence_interval.unwrap();
        assert!(
            (lo..=hi).contains(&TRUE_ROUGHNESS_M[number]),
            "{estimate:?}"
        );
    }
}

#[test]
fn one_pressure_row_cannot_identify_two_roughnesses() {
    let p = point("2026-12-04T10:00:00Z", 5_000_000.0, 100.0);
    let run_network = network([0.0002, 0.0004]);
    let eos = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(293.15).unwrap(),
    );
    let data = steady::solve(
        &run_network,
        &p.conditions,
        &config,
        None,
        stamp(&run_network, &p.conditions),
    )
    .unwrap();
    let m = pressure(
        (data.values().pressure_pa_abs["exit"] - 98_000.0) / 100_000.0,
        &p.time,
    );
    let result = calibrate(
        &run_network,
        &[parameter("left", 0.0002), parameter("right", 0.0004)],
        &[p],
        &[m],
        &config,
        &CalibrationOptions {
            model_options: model_options(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(result.identifiability, Identifiability::RankDeficient);
    assert_eq!(result.rank, 1);
    assert!(result.covariance.is_none());
    assert!(
        result
            .estimates
            .iter()
            .all(|estimate| estimate.confidence_interval.is_none())
    );
    assert!(!result.warnings.is_empty());
}
