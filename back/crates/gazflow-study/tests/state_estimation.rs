use gazflow_study::measurement_replay::{Replay, SyntheticOptions, generate};
use gazflow_study::state_estimation::{
    EstimationMethod, EstimationOptions, Estimator, Issue, PipeModel, PressureGauge,
};

const MINUTE: i64 = 60_000;

fn model() -> PipeModel {
    PipeModel {
        pressure_drop_coefficient: 220_000_000.0,
        flow_sensor: "demand".into(),
        reference_pressure: "inlet-pressure".into(),
        gauges: vec![
            PressureGauge {
                sensor: "inlet-pressure".into(),
                fraction: 0.0,
                noise_floor_pa: 20.0,
            },
            PressureGauge {
                sensor: "middle-pressure".into(),
                fraction: 0.5,
                noise_floor_pa: 50.0,
            },
        ],
    }
}

fn options() -> EstimationOptions {
    EstimationOptions {
        max_pressure_age_ms: 2 * MINUTE as u64,
        max_pressure_half_width_pa: 1_000.0,
        pressure_process_stddev_pa_per_minute: 20.0,
    }
}

fn source() -> SyntheticOptions {
    SyntheticOptions {
        start_utc_ms: 0,
        step_ms: MINUTE as u32,
        samples: 400,
        seed: 912,
        noise_stddev_pa: 0.0,
        bias_pa: 0.0,
        disturbed_delivery: false,
        mask_all_pressures: false,
    }
}

#[test]
fn exact_analytical_outlet_and_24h_periodicity() {
    let source = generate(SyntheticOptions {
        step_ms: 3_600_000,
        samples: 25,
        ..source()
    })
    .unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    let mut replay = Replay::new(source.observations).unwrap();
    let estimate = estimator
        .estimate(&replay, EstimationMethod::Snapshot)
        .unwrap();
    let expected = 6_038_834.324_602_721;
    assert!((estimate.outlet.unwrap().value - expected).abs() < 1e-5);
    assert_eq!(estimate.flow.unwrap().value, 8.0);
    assert!(estimate.issues.is_empty());
    let first = &source.truth.points[0];
    let last = &source.truth.points[24];
    assert!((first.inlet_pa_abs - last.inlet_pa_abs).abs() < 1e-9);
    assert!((first.midpoint_pa_abs - last.midpoint_pa_abs).abs() < 1e-9);
    assert!((first.hidden_outlet_pa_abs - last.hidden_outlet_pa_abs).abs() < 1e-9);
    assert!((first.flow_kg_s - last.flow_kg_s).abs() < 1e-9);
    replay.advance_to(86_400_000).unwrap();
    assert!(
        (estimator
            .estimate(&replay, EstimationMethod::Snapshot)
            .unwrap()
            .outlet
            .unwrap()
            .value
            - expected)
            .abs()
            < 1e-5
    );
}

#[test]
fn rank_loss_produces_no_pressure_even_if_flow_is_known() {
    let source = generate(SyntheticOptions {
        mask_all_pressures: true,
        ..source()
    })
    .unwrap();
    let replay = Replay::new(source.observations).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    for method in [
        EstimationMethod::Snapshot,
        EstimationMethod::Window {
            lookback_ms: 240_000,
        },
    ] {
        let estimate = estimator.estimate(&replay, method).unwrap();
        assert_eq!(estimate.flow.unwrap().value, 8.0);
        assert!(estimate.inlet.is_none() && estimate.outlet.is_none());
        assert_eq!(estimate.issues, [Issue::PressureAnchorMissing]);
    }
}

#[test]
fn causal_window_explains_temporal_support_and_then_goes_unobservable() {
    let mut source = generate(source()).unwrap();
    source.observations.events.retain(|event| {
        event.sensor == "demand"
            || event.measured_utc_ms < 10 * MINUTE
            || event.measured_utc_ms >= 16 * MINUTE
    });
    let mut replay = Replay::new(source.observations).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    let method = EstimationMethod::Window {
        lookback_ms: 240_000,
    };
    replay.advance_to(11 * MINUTE).unwrap();
    let report = estimator.estimate(&replay, method).unwrap();
    assert!(report.outlet.is_some());
    assert_eq!(report.pressure_age_ms, Some(120_000));
    assert!(report.issues.contains(&Issue::HistoricalPressure));
    assert!(
        estimator
            .estimate(&replay, EstimationMethod::Snapshot)
            .unwrap()
            .outlet
            .is_none()
    );
    replay.advance_to(12 * MINUTE).unwrap();
    let stale = estimator.estimate(&replay, method).unwrap();
    assert!(stale.outlet.is_none());
    assert_eq!(stale.pressure_age_ms, Some(180_000));
    assert!(stale.issues.contains(&Issue::PressureStale));
}

#[test]
fn calibration_uses_a_disjoint_received_prefix_and_flags_later_bias() {
    let mut source = generate(SyntheticOptions {
        bias_pa: 900.0,
        ..source()
    })
    .unwrap();
    for event in &mut source.observations.events {
        if event.sensor == "middle-pressure" {
            event.value = event.value.map(|value| value + 100.0);
        }
    }
    let archive = source.observations;
    // Audit E-07: nine coincidences are too few for the asymptotic offset uncertainty.
    let mut short = Replay::new(archive.clone()).unwrap();
    short.advance_to(9 * MINUTE).unwrap();
    assert!(Estimator::calibrate(&model(), &short, 0..9 * MINUTE).is_err());
    short.advance_to(10 * MINUTE).unwrap();
    assert_eq!(
        Estimator::calibrate(&model(), &short, 0..10 * MINUTE)
            .unwrap()
            .gauges["middle-pressure"]
            .samples,
        10
    );
    let mut replay = Replay::new(archive.clone()).unwrap();
    assert!(Estimator::calibrate(&model(), &replay, 0..120 * MINUTE).is_err());
    replay.advance_to(120 * MINUTE).unwrap();
    let calibration = Estimator::calibrate(&model(), &replay, 0..120 * MINUTE).unwrap();
    assert!((calibration.gauges["middle-pressure"].offset_pa - 100.0).abs() < 1e-8);
    assert_eq!(calibration.gauges["middle-pressure"].samples, 120);
    let estimator = Estimator::new(model(), options(), Some(calibration)).unwrap();
    let earlier = Replay::new(archive.clone()).unwrap();
    assert!(
        estimator
            .estimate(&earlier, EstimationMethod::Snapshot)
            .is_err()
    );
    replay.advance_to(200 * MINUTE).unwrap();
    let before_restart = estimator
        .estimate(&replay, EstimationMethod::Snapshot)
        .unwrap();
    let truth = source.truth.points[200].hidden_outlet_pa_abs;
    assert!(before_restart.issues.contains(&Issue::PressureConflict));
    assert!((before_restart.outlet.as_ref().unwrap().value - truth).abs() < 175.0);
    let restored = Replay::resume(
        archive,
        serde_json::from_slice(&serde_json::to_vec(&replay.checkpoint()).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        before_restart,
        estimator
            .estimate(&restored, EstimationMethod::Snapshot)
            .unwrap()
    );
}

#[test]
fn invalid_bindings_and_missing_flow_fail_explicitly() {
    let mut source = generate(source()).unwrap();
    source
        .observations
        .events
        .retain(|event| event.sensor != "demand" || event.measured_utc_ms != 0);
    let replay = Replay::new(source.observations).unwrap();
    let estimate = Estimator::new(model(), options(), None)
        .unwrap()
        .estimate(&replay, EstimationMethod::Snapshot)
        .unwrap();
    assert!(estimate.flow.is_none() && estimate.outlet.is_none());
    assert_eq!(estimate.inlet.unwrap().value, 6_040_000.0);
    assert!(estimate.issues.contains(&Issue::FlowMissing));
    let mut bad = model();
    bad.gauges[0].sensor = "demand".into();
    assert!(Estimator::new(bad, options(), None).is_err());
    let mut bad = model();
    bad.gauges[1].sensor = "missing-sensor".into();
    assert!(
        Estimator::new(bad, options(), None)
            .unwrap()
            .estimate(&replay, EstimationMethod::Snapshot)
            .is_err()
    );
}

#[test]
fn a_late_pressure_revision_changes_only_windows_at_or_after_its_arrival() {
    let mut source = generate(source()).unwrap();
    let time = 10 * MINUTE;
    let mut correction = source
        .observations
        .events
        .iter()
        .find(|event| event.sensor == "inlet-pressure" && event.measured_utc_ms == time)
        .unwrap()
        .clone();
    correction.id.push_str("-correction");
    correction.revision += 1;
    correction.received_utc_ms = 12 * MINUTE;
    correction.value = correction.value.map(|value| value + 400.0);
    let mut original = Replay::new(source.observations.clone()).unwrap();
    source.observations.events.push(correction);
    let mut revised = Replay::new(source.observations).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    let window = EstimationMethod::Window {
        lookback_ms: 240_000,
    };
    original.advance_to(11 * MINUTE).unwrap();
    revised.advance_to(11 * MINUTE).unwrap();
    assert_eq!(
        estimator.estimate(&original, window).unwrap(),
        estimator.estimate(&revised, window).unwrap()
    );
    original.advance_to(12 * MINUTE).unwrap();
    revised.advance_to(12 * MINUTE).unwrap();
    let amended_window = estimator.estimate(&revised, window).unwrap();
    assert_ne!(
        estimator.estimate(&original, window).unwrap(),
        amended_window
    );
    assert!(amended_window.issues.contains(&Issue::PressureConflict));
    assert_eq!(
        estimator
            .estimate(&original, EstimationMethod::Snapshot)
            .unwrap(),
        estimator
            .estimate(&revised, EstimationMethod::Snapshot)
            .unwrap()
    );
}

#[test]
fn signed_flow_reversal_and_finite_uncertainty_propagate_to_the_outlet() {
    let mut source = generate(source()).unwrap();
    let inlet = 6_040_000.0_f64;
    let flow = -8.0_f64;
    let expected = (inlet.powi(2) + 220_000_000.0 * flow.powi(2)).sqrt();
    for event in source
        .observations
        .events
        .iter_mut()
        .filter(|event| event.measured_utc_ms == 0)
    {
        if event.sensor == "demand" {
            event.value = Some(flow);
            event.uncertainty_stddev = 0.1;
        } else if event.sensor == "middle-pressure" {
            event.value = Some((inlet.powi(2) + 110_000_000.0 * flow.powi(2)).sqrt());
        }
    }
    let replay = Replay::new(source.observations).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    let estimate = estimator
        .estimate(&replay, EstimationMethod::Snapshot)
        .unwrap();
    let outlet = estimate.outlet.unwrap();
    assert!((outlet.value - expected).abs() < 1e-5);
    assert!(outlet.nominal_95_half_width > 1.96 * 220_000_000.0 * flow.abs() / expected * 0.1);
    assert_eq!(estimate.flow.unwrap().value, flow);
}
