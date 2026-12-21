use gazflow_study::incidents::{
    AlarmKind, Assessment, CycleEvidence, Detector, Frame, Reading, SectionSample, Thresholds,
};
use gazflow_study::incidents_r14::IndependentInventoryDetector;

const POLICY: Thresholds = Thresholds {
    cadence_ms: 60_000,
    confirmation_samples: 2,
    pressure_guard_pa: 120.0,
    balance_guard_kg_s: 0.30,
};

fn frame(step: i64, withdrawal: f64, cycle: bool) -> Frame {
    let section = |extra| SectionSample {
        inflow_kg_s: Reading {
            value: 10.0,
            bound: 0.025,
        },
        outflow_kg_s: Reading {
            value: 10.0 - extra,
            bound: 0.025,
        },
        linepack_kg: Reading {
            value: 100_000.0,
            bound: 0.5,
        },
    };
    Frame {
        utc_ms: step * POLICY.cadence_ms,
        cycle: cycle.then_some(CycleEvidence {
            issued_utc_ms: (step - 1) * POLICY.cadence_ms,
            outlet_pressure_pa_abs: 6e6,
        }),
        pressure_a: Some(Reading {
            value: 6_000_500.0,
            bound: 40.0,
        }),
        pressure_b: Some(Reading {
            value: 6e6,
            bound: 40.0,
        }),
        sections: [
            ("amont".into(), Some(section(0.0))),
            ("aval".into(), Some(section(withdrawal))),
        ]
        .into(),
    }
}

fn has(result: &Assessment, kind: AlarmKind) -> bool {
    result.alarms.iter().any(|alarm| alarm.kind == kind)
}

#[test]
fn same_output_with_forecasts_and_earlier_loss_only_on_independent_path() {
    for outage in [false, true] {
        let mut baseline = Detector::new(POLICY).unwrap();
        let mut candidate = IndependentInventoryDetector::new(POLICY).unwrap();
        for step in 0..10 {
            let input = frame(
                step,
                f64::from((2..=8).contains(&step)),
                !outage || !(2..=4).contains(&step),
            );
            let original = baseline.observe(&input).unwrap();
            let current = candidate.observe(&input).unwrap();
            if !outage {
                assert_eq!(
                    serde_json::to_value(&original).unwrap(),
                    serde_json::to_value(&current).unwrap()
                );
            }
            assert_eq!(
                has(&original, AlarmKind::SimulatedLoss),
                ((if outage { 7 } else { 3 })..=8).contains(&step)
            );
            assert_eq!(
                has(&current, AlarmKind::SimulatedLoss),
                (3..=8).contains(&step)
            );
            assert_eq!(
                has(&current, AlarmKind::Unavailable),
                outage && (3..=4).contains(&step)
            );
            assert_eq!(
                has(&current, AlarmKind::InstrumentDrift),
                has(&original, AlarmKind::InstrumentDrift)
            );
            assert_eq!(current.pressure_observable, input.cycle.is_some());
        }
    }
}

#[test]
fn absent_section_breaks_confirmation_and_keeps_other_locations_ambiguous() {
    let mut detector = IndependentInventoryDetector::new(POLICY).unwrap();
    for step in 0..=5 {
        let mut input = frame(step, 1.0, false);
        input.sections.insert("amont".into(), None);
        if step == 2 {
            input.sections.insert("aval".into(), None);
        }
        let result = detector.observe(&input).unwrap();
        assert_eq!(has(&result, AlarmKind::SimulatedLoss), step == 5);
        if step == 5 {
            let location = result.alarms.last().unwrap().location.as_ref().unwrap();
            assert_eq!(location.candidates, ["amont", "aval"]);
            assert!(location.resolved.is_none());
        }
    }
}

#[test]
fn neither_charging_nor_large_inventory_uncertainty_can_force_an_alarm() {
    for charging in [true, false] {
        let mut detector = IndependentInventoryDetector::new(POLICY).unwrap();
        for step in 0..=4 {
            let mut input = frame(step, 1.0, false);
            let stock = &mut input
                .sections
                .get_mut("aval")
                .unwrap()
                .as_mut()
                .unwrap()
                .linepack_kg;
            if charging {
                stock.value += step as f64 * 60.0;
            } else {
                stock.bound = 25.0;
            }
            let result = detector.observe(&input).unwrap();
            assert!(!has(&result, AlarmKind::SimulatedLoss));
        }
    }
}

#[test]
fn invalid_inputs_leave_both_channels_unchanged() {
    let mut detector = IndependentInventoryDetector::new(POLICY).unwrap();
    detector.observe(&frame(0, 0.0, true)).unwrap();
    detector.observe(&frame(1, 1.0, false)).unwrap();
    let mut invalid = frame(2, 0.0, false);
    let sample = invalid.sections.get_mut("aval").unwrap().as_mut().unwrap();
    sample.inflow_kg_s.value = f64::MAX;
    sample.outflow_kg_s.value = -f64::MAX;
    assert!(detector.observe(&invalid).is_err());
    let mut late = frame(2, 0.0, true);
    late.cycle.as_mut().unwrap().issued_utc_ms = late.utc_ms;
    assert!(detector.observe(&late).is_err());
    assert!(detector.observe(&frame(3, 0.0, false)).is_err());
    let result = detector.observe(&frame(2, 1.0, false)).unwrap();
    assert!(has(&result, AlarmKind::SimulatedLoss));
    assert!(has(&result, AlarmKind::Unavailable));
}
