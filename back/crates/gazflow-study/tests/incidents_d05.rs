use std::collections::BTreeMap;

use gazflow_study::incidents::{
    AlarmKind, CycleEvidence, Detector, Frame, Reading, SectionSample, Thresholds,
};

const STEP: i64 = 60_000;

fn thresholds() -> Thresholds {
    Thresholds {
        cadence_ms: STEP,
        confirmation_samples: 2,
        pressure_guard_pa: 120.0,
        balance_guard_kg_s: 0.30,
    }
}

fn reading(value: f64, bound: f64) -> Reading {
    Reading { value, bound }
}

fn frame(step: i64, sections: [Option<f64>; 2]) -> Frame {
    Frame {
        utc_ms: step * STEP,
        cycle: Some(CycleEvidence {
            issued_utc_ms: (step - 1) * STEP,
            outlet_pressure_pa_abs: 6e6,
        }),
        pressure_a: Some(reading(6e6, 40.0)),
        pressure_b: Some(reading(6e6, 40.0)),
        sections: ["amont", "aval"]
            .into_iter()
            .zip(sections)
            .map(|(id, inflow)| {
                let interval = inflow.map(|flow| SectionSample {
                    inflow_kg_s: reading(flow, 0.025),
                    outflow_kg_s: reading(10.0, 0.025),
                    linepack_kg: reading(1_000.0, 0.5),
                });
                (id.to_owned(), interval)
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn normal_storage_change_and_pressure_motion_do_not_count_as_loss_or_drift() {
    let mut detector = Detector::new(thresholds()).unwrap();
    detector
        .observe(&frame(0, [Some(10.0), Some(10.0)]))
        .unwrap();
    for step in 1..4 {
        let mut current = frame(step, [Some(11.0), Some(10.0)]);
        current
            .sections
            .get_mut("amont")
            .unwrap()
            .as_mut()
            .unwrap()
            .linepack_kg
            .value += (step as f64) * 60.0;
        current.pressure_a = Some(reading(5_999_700.0, 40.0));
        current.pressure_b = Some(reading(5_999_650.0, 40.0));
        let result = detector.observe(&current).unwrap();
        assert!(result.alarms.is_empty());
        assert_eq!(result.balances["amont"].residual_kg_s, 0.0);
    }
}

#[test]
fn detection_and_uncertainty_are_distinct_when_a_section_is_hidden() {
    let mut detector = Detector::new(thresholds()).unwrap();
    detector.observe(&frame(0, [Some(10.0), None])).unwrap();
    let pending = detector.observe(&frame(1, [Some(11.2), None])).unwrap();
    assert!(
        pending
            .alarms
            .iter()
            .all(|alarm| alarm.kind != AlarmKind::SimulatedLoss)
    );
    let result = detector.observe(&frame(2, [Some(11.2), None])).unwrap();
    let alarm = result
        .alarms
        .iter()
        .find(|alarm| alarm.kind == AlarmKind::SimulatedLoss)
        .unwrap();
    assert_eq!(
        alarm.location.as_ref().unwrap().candidates,
        ["amont", "aval"]
    );
    assert_eq!(alarm.location.as_ref().unwrap().resolved.as_deref(), None);
    assert_eq!(result.unobservable_sections, ["aval"]);
    assert!(
        result
            .alarms
            .iter()
            .any(|alarm| alarm.kind == AlarmKind::Unavailable)
    );
}

#[test]
fn an_outage_breaks_pending_confirmation_and_recovery_needs_two_fresh_balances() {
    let mut detector = Detector::new(thresholds()).unwrap();
    detector
        .observe(&frame(0, [Some(10.0), Some(10.0)]))
        .unwrap();
    detector
        .observe(&frame(1, [Some(11.0), Some(10.0)]))
        .unwrap();
    let mut gap = frame(2, [Some(11.0), Some(10.0)]);
    gap.cycle = None;
    let result = detector.observe(&gap).unwrap();
    assert_eq!(result.unobservable_sections, ["amont", "aval"]);
    for step in 3..=4 {
        let result = detector
            .observe(&frame(step, [Some(11.0), Some(10.0)]))
            .unwrap();
        assert!(result.alarms.is_empty(), "{step}");
    }
    let result = detector
        .observe(&frame(5, [Some(11.0), Some(10.0)]))
        .unwrap();
    let alarm = result
        .alarms
        .iter()
        .find(|alarm| alarm.kind == AlarmKind::SimulatedLoss)
        .unwrap();
    assert_eq!(
        alarm.location.as_ref().unwrap().resolved.as_deref(),
        Some("amont")
    );
}

#[test]
fn a_consistent_pressure_disagreement_resolves_only_with_a_reference() {
    let mut detector = Detector::new(thresholds()).unwrap();
    for step in 0..=2 {
        let mut current = frame(step, [Some(10.0), Some(10.0)]);
        current.pressure_a = Some(reading(6_000_500.0, 40.0));
        let result = detector.observe(&current).unwrap();
        assert_eq!(result.alarms.len(), usize::from(step > 0));
        if let Some(alarm) = result.alarms.first() {
            assert_eq!(alarm.kind, AlarmKind::InstrumentDrift);
            assert_eq!(
                alarm.location.as_ref().unwrap().resolved.as_deref(),
                Some("pressure_a")
            );
        }
    }
    let mut current = frame(3, [Some(10.0), Some(10.0)]);
    current.pressure_a = Some(reading(6_000_500.0, 40.0));
    current.pressure_b = Some(reading(5_999_600.0, 40.0));
    let result = detector.observe(&current).unwrap();
    assert_eq!(
        result.alarms[0].location.as_ref().unwrap().candidates,
        ["pressure_a", "pressure_b"]
    );
    assert_eq!(result.alarms[0].location.as_ref().unwrap().resolved, None);
}

#[test]
fn invalid_frames_are_rejected_without_advancing_or_changing_state() {
    let mut detector = Detector::new(thresholds()).unwrap();
    detector
        .observe(&frame(0, [Some(10.0), Some(10.0)]))
        .unwrap();
    assert!(
        detector
            .observe(&frame(2, [Some(10.0), Some(10.0)]))
            .is_err()
    );
    let mut invalid = frame(1, [Some(10.0), Some(10.0)]);
    invalid.cycle.as_mut().unwrap().issued_utc_ms = STEP;
    assert!(detector.observe(&invalid).is_err());
    invalid.cycle.as_mut().unwrap().issued_utc_ms = 0;
    invalid.pressure_a.as_mut().unwrap().bound = f64::NAN;
    assert!(detector.observe(&invalid).is_err());
    invalid = frame(1, [Some(10.0), Some(10.0)]);
    invalid.sections.remove("aval");
    assert!(detector.observe(&invalid).is_err());
    assert!(
        detector
            .observe(&frame(1, [Some(10.0), Some(10.0)]))
            .is_ok()
    );
}
