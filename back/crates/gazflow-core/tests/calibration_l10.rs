use std::collections::BTreeMap;

use gazflow_core::{
    calibration::{
        ActiveBound, CalibrationOptions, CalibrationStatus, Identifiability, Measurement,
        MeasurementQuantity, MeasurementUnit, OperatingPoint, Parameter, ParameterQuantity,
        PressureBasis, calibrate,
    },
    gas::{
        composition::{Component, Composition},
        eos::{Eos, IdealGas},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    units::{MassFlow, Pressure, ReferenceConditions, Temperature},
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
        let mass = recovered.mass_flow_kg_s["left"] + flow_noise_kg_s;
        let mut row = flow(mass, &p.time);
        if i == 2 {
            let reference = ReferenceConditions {
                pressure_pa: Pressure::from_pascals(100_000.0).unwrap(),
                temperature_k: Temperature::from_kelvin(288.15).unwrap(),
            };
            let density = eos
                .evaluate(reference.pressure_pa, reference.temperature_k, &composition)
                .unwrap()
                .values
                .density_kg_m3;
            row.quantity = MeasurementQuantity::NormalVolumeFlow;
            row.unit = Some(MeasurementUnit::M3PerS);
            row.value /= density;
            row.standard_deviation = Some(0.05 / density);
            row.normal_reference = Some(reference);
        }
        measurements.push(row);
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
    eprintln!(
        "twin estimates: {:?}; condition: {:?}; pressure: {:?}; flow: {:?}",
        result.estimates,
        result.condition_number,
        result.pressure_statistics,
        result.flow_statistics
    );
    let normal_flow = &result.residuals[5];
    assert_eq!(normal_flow.quantity, MeasurementQuantity::NormalVolumeFlow);
    assert!((normal_flow.standard_deviation_si - 0.05).abs() < 1e-14);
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
    // Global goodness of fit: six accepted rows, two parameter groups.
    let chi_square = result.chi_square.unwrap();
    let standardized: f64 = result
        .residuals
        .iter()
        .map(|r| r.standardized.powi(2))
        .sum();
    assert!((chi_square - standardized).abs() < 1e-12 * standardized.max(1.0));
    assert_eq!(result.degrees_of_freedom, Some(4));
    let p_value = result.chi_square_p_value.unwrap();
    eprintln!("twin chi-square {chi_square} p {p_value}");
    assert!(p_value > 0.5, "{p_value}");
    assert!(result.scaled_condition_number.unwrap() < 30.0);
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);

    // Declared standard deviations ten times too small: the test rejects the fit
    // and warns that the intervals are too narrow, without changing the estimates.
    let understated: Vec<_> = measurements
        .iter()
        .map(|row| Measurement {
            standard_deviation: row.standard_deviation.map(|s| s * 0.1),
            ..row.clone()
        })
        .collect();
    let overconfident = calibrate(
        &initial,
        &parameters,
        &points,
        &understated,
        &config,
        &CalibrationOptions {
            model_options: model_options(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(overconfident.status, CalibrationStatus::Completed);
    let p_value = overconfident.chi_square_p_value.unwrap();
    eprintln!(
        "understated chi-square {:?} p {p_value}",
        overconfident.chi_square
    );
    assert!(p_value < 0.01, "{p_value}");
    assert!(
        overconfident
            .warnings
            .iter()
            .any(|w| w.starts_with("chi-square")),
        "{:?}",
        overconfident.warnings
    );
}

/// Audit E-02: one pipe of 0.6 m, ε = 1.5e-4 m, two regimes at Re = 5e6 and 1e7,
/// pressure uncertainty equivalent to 1 % on ln λ. Roughness and efficiency on the
/// same pipe are nearly collinear: raw condition number about 695, 95 % factors
/// ×117 on ε and ×1.61 on η.
#[test]
fn roughness_and_efficiency_on_one_pipe_are_flagged_and_intervals_stay_in_bounds() {
    const DIAMETER: f64 = 0.6;
    const ROUGHNESS: f64 = 1.5e-4;
    const EFFICIENCY: f64 = 0.95;
    const VISCOSITY: f64 = 1.1e-5;
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"entry","kind":"entry","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"left","from":"entry","to":"exit","length_m":100000.0,
             "diameter_m":DIAMETER,"roughness_m":ROUGHNESS}
        ]
    }))
    .unwrap();
    let reynolds_flow = |re: f64| re * std::f64::consts::PI * DIAMETER * VISCOSITY / 4.0;
    let points = [
        point("2026-12-04T10:00:00Z", 5_000_000.0, reynolds_flow(5e6)),
        point("2026-12-04T11:00:00Z", 5_000_000.0, reynolds_flow(1e7)),
    ];
    let eos = IdealGas::with_specific_gas_constant(2200.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(293.15).unwrap(),
    );
    config.constant_viscosity_pa_s = Some(VISCOSITY);
    let parameters = [
        Parameter {
            id: "roughness".into(),
            pipe_ids: vec!["left".into()],
            quantity: ParameterQuantity::RoughnessM,
            lower: 1e-5,
            upper: 1e-3,
            initial: ROUGHNESS,
        },
        Parameter {
            id: "efficiency".into(),
            pipe_ids: vec!["left".into()],
            quantity: ParameterQuantity::PipeEfficiency,
            lower: 0.5,
            upper: 1.0,
            initial: EFFICIENCY,
        },
    ];
    let mut truth_adjustment = BTreeMap::new();
    truth_adjustment.insert(
        "left".to_owned(),
        steady::PipeAdjustment {
            roughness_m: Some(ROUGHNESS),
            efficiency: Some(EFFICIENCY),
        },
    );
    let mut truth_config = config.clone();
    truth_config.pipe_adjustments = Some(&truth_adjustment);
    let measurements: Vec<_> = points
        .iter()
        .map(|p| {
            let outlet = steady::solve(
                &network,
                &p.conditions,
                &truth_config,
                None,
                stamp(&network, &p.conditions),
            )
            .unwrap()
            .values()
            .pressure_pa_abs["exit"];
            let inlet: f64 = p.conditions.pressure_pa_abs["entry"].pascals();
            // δp_out = −(p_in² − p_out²) δ ln λ / (2 p_out), with σ(ln λ) = 1 %.
            let sigma = 0.01 * (inlet.powi(2) - outlet.powi(2)) / (2.0 * outlet);
            Measurement {
                value: outlet,
                unit: Some(MeasurementUnit::Pascal),
                standard_deviation: Some(sigma),
                pressure_basis: Some(PressureBasis::Absolute),
                atmospheric_pressure_pa_abs: None,
                ..pressure(0.0, &p.time)
            }
        })
        .collect();
    let result = calibrate(
        &network,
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
    eprintln!(
        "confounded: {:?}; condition {:?}; scaled {:?}; warnings {:?}",
        result.estimates, result.condition_number, result.scaled_condition_number, result.warnings
    );
    assert_eq!(result.status, CalibrationStatus::Completed);
    assert_eq!(result.identifiability, Identifiability::Identified);
    // The fitted values are not altered by the diagnostics.
    assert!((result.estimates[0].value / ROUGHNESS - 1.0).abs() < 1e-6);
    assert!((result.estimates[1].value / EFFICIENCY - 1.0).abs() < 1e-6);
    let raw = result.condition_number.unwrap();
    assert!((raw / 695.0 - 1.0).abs() < 0.05, "{raw}");
    assert!(result.scaled_condition_number.unwrap() > 30.0);
    assert_eq!(result.degrees_of_freedom, Some(0));
    assert!(result.chi_square_p_value.is_none());
    for expected in [
        "left carries both",
        "scaled condition number",
        "confidence interval of roughness truncated",
        "confidence interval of efficiency truncated",
    ] {
        assert!(
            result.warnings.iter().any(|w| w.starts_with(expected)),
            "{expected}: {:?}",
            result.warnings
        );
    }
    // Unclipped widths from the covariance reproduce the audit factors.
    let covariance = result.covariance.as_ref().unwrap();
    let factor = |i: usize| {
        (1.959_963_984_540_054 * covariance[i][i].sqrt() / result.estimates[i].value).exp()
    };
    assert!((factor(0) / 117.0 - 1.0).abs() < 0.1, "{}", factor(0));
    assert!((factor(1) / 1.61 - 1.0).abs() < 0.05, "{}", factor(1));
    for (estimate, p) in result.estimates.iter().zip(&parameters) {
        let [lo, hi] = estimate.confidence_interval.unwrap();
        assert!(p.lower <= lo && lo <= estimate.value && estimate.value <= hi && hi <= p.upper);
    }
    assert_eq!(result.estimates[1].confidence_interval.unwrap()[1], 1.0);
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

#[test]
fn analytical_efficiency_and_active_bound() {
    const DIAMETER: f64 = 0.65;
    const LENGTH: f64 = 20_000.0;
    const ROUGHNESS: f64 = 0.00015;
    const TEMPERATURE: f64 = 293.15;
    const SPECIFIC_GAS_CONSTANT: f64 = 500.0;
    const EFFICIENCY: f64 = 0.86;
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"entry","kind":"entry","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"left","from":"entry","to":"exit","length_m":LENGTH,
             "diameter_m":DIAMETER,"roughness_m":ROUGHNESS}
        ]
    }))
    .unwrap();
    let operating_points = [
        point("2026-12-04T10:00:00Z", 5_000_000.0, 68.0),
        point("2026-12-04T11:00:00Z", 4_800_000.0, 114.0),
    ];
    let eos = IdealGas::with_specific_gas_constant(2200.0, SPECIFIC_GAS_CONSTANT).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    let options = CalibrationOptions {
        model_options: ModelOptions {
            friction: FrictionLaw::Nikuradse,
            ..model_options()
        },
        ..Default::default()
    };
    let area = std::f64::consts::PI * DIAMETER.powi(2) / 4.0;
    let darcy = (-2.0 * (ROUGHNESS / (3.7 * DIAMETER)).log10()).powi(-2);
    let measurements: Vec<_> = operating_points
        .iter()
        .map(|point| {
            let entry = point.conditions.pressure_pa_abs["entry"].pascals();
            let mass = point.conditions.mass_injection_kg_s["exit"].kg_per_second();
            let squared_drop = darcy * LENGTH * SPECIFIC_GAS_CONSTANT * TEMPERATURE * mass.powi(2)
                / (DIAMETER * area.powi(2) * EFFICIENCY.powi(2));
            Measurement {
                value: (entry.powi(2) - squared_drop).sqrt(),
                unit: Some(MeasurementUnit::Pascal),
                standard_deviation: Some(100.0),
                pressure_basis: Some(PressureBasis::Absolute),
                atmospheric_pressure_pa_abs: None,
                ..pressure(0.0, &point.time)
            }
        })
        .collect();
    let mut parameter = Parameter {
        id: "efficiency".into(),
        pipe_ids: vec!["left".into()],
        quantity: ParameterQuantity::PipeEfficiency,
        lower: 0.6,
        upper: 1.0,
        initial: 0.7,
    };
    let result = calibrate(
        &network,
        std::slice::from_ref(&parameter),
        &operating_points,
        &measurements,
        &config,
        &options,
    )
    .unwrap();
    assert_eq!(result.status, CalibrationStatus::Completed);
    assert!((result.estimates[0].value - EFFICIENCY).abs() < 1e-6);
    let [lo, hi] = result.estimates[0].confidence_interval.unwrap();
    assert!((lo..=hi).contains(&EFFICIENCY));
    assert!(result.last_iterate.is_none());

    // An unfinished fit publishes no estimates, only a clearly named last iterate.
    let unfinished = calibrate(
        &network,
        std::slice::from_ref(&parameter),
        &operating_points,
        &measurements,
        &config,
        &CalibrationOptions {
            max_iterations: 1,
            ..options
        },
    )
    .unwrap();
    assert_eq!(unfinished.status, CalibrationStatus::NotConverged);
    assert!(unfinished.estimates.is_empty());
    assert!(unfinished.covariance.is_none());
    let iterate = unfinished.last_iterate.as_ref().unwrap();
    assert_eq!(iterate.len(), 1);
    assert!(iterate[0].confidence_interval.is_none());
    assert!(!unfinished.warnings.is_empty() || unfinished.iterations == 1);

    parameter.upper = 0.8;
    let constrained = calibrate(
        &network,
        &[parameter],
        &operating_points,
        &measurements,
        &config,
        &options,
    )
    .unwrap();
    assert_eq!(constrained.status, CalibrationStatus::Completed);
    assert_eq!(
        constrained.estimates[0].active_bound,
        Some(ActiveBound::Upper)
    );
    assert!((constrained.estimates[0].value - 0.8).abs() < 1e-12);
    assert!(constrained.estimates[0].confidence_interval.is_none());
    assert!(constrained.covariance.is_none());
    assert!(!constrained.warnings.is_empty());
}
