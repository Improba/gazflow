//! An unverified deficit must never become an alarm or clear a missing balance.
#[allow(dead_code)]
#[path = "../examples/surveillance40/scenario.rs"]
mod scenario;
use gazflow_study::measurement_replay::{Archive, Quality};
use gazflow_study::surveillance::{Collector, Error, Surveillance, Verdict};
use scenario::at;

fn missing_index() -> Archive {
    let mut input = scenario::counter_archive();
    let mut index = input
        .sensors
        .iter()
        .find(|s| s.id == "stock_up")
        .unwrap()
        .clone();
    index.id = "total_middle".into();
    index.location = index.id.clone();
    input.sensors.push(index);
    input
}

fn replay(input: Archive, count: i64) -> Collector {
    let mut s = Surveillance::new(input, at(0)).unwrap();
    let mut c = Collector::default();
    for minute in 0..count {
        s.tick(at(minute) + 5000).unwrap();
        s.publish(&mut c, at(minute) + 7000).unwrap();
    }
    c
}

#[test]
fn no_credit_for_missing_register_false_deficit_or_missing_witness() {
    let c = replay(missing_index(), 20);
    for (m, r) in c.receipts().iter().enumerate() {
        assert_eq!(r.verdict, Verdict::Abstain);
        assert!(r.assessment.balances.is_empty());
        // Common outlet bias on 16..=18 looks exactly like the loss on 1..=3.
        // Missing custody on 6..=8 and disagreements on 11..=13 are vetoes.
        if matches!(m, 2 | 3 | 17 | 18) {
            assert_eq!(r.meter_discrepancies.len(), 1);
            let b = r.meter_discrepancies["down"];
            assert!((b.residual_kg_s - 0.9).abs() < 1e-12);
            assert!((b.half_width_kg_s - 1. / 15.).abs() < 1e-12);
        } else {
            assert!(
                serde_json::to_value(r)
                    .unwrap()
                    .get("meter_discrepancies")
                    .is_none()
            );
        }
    }
    for r in replay(scenario::counter_archive(), 4).receipts() {
        assert!(r.meter_discrepancies.is_empty());
    }
}

#[test]
fn one_invalid_slot_breaks_the_independent_streak() {
    for fault in [
        "missing", "late", "window", "conflict", "negative", "suspect", "isolated",
    ] {
        let mut a = missing_index();
        for e in a.events.iter_mut().filter(|e| e.measured_utc_ms == at(1)) {
            match (fault, e.sensor.as_str()) {
                ("missing", "middle") => {
                    e.quality = Quality::Missing;
                    e.value = None;
                }
                ("late", "stock_up") => e.received_utc_ms = at(1) + 5001,
                ("window", "entry") => e.window_start_utc_ms = None,
                ("conflict", "check_exit") => e.value = Some(8.),
                ("negative", "stock_down") => e.value = Some(-1.),
                ("suspect", "custody") => e.quality = Quality::Suspect,
                ("isolated", "exit" | "check_exit" | "custody") => e.value = Some(11.),
                _ => {}
            }
        }
        let c = replay(a, 3);
        assert!(c.receipts()[2].meter_discrepancies.is_empty(), "{fault}");
    }
}

#[test]
fn both_local_and_whole_pipe_deficits_are_required_on_the_same_section_twice() {
    for fault in ["gain", "global", "local", "switch", "stock", "up"] {
        let mut a = missing_index();
        for e in a
            .events
            .iter_mut()
            .filter(|e| (at(1)..=at(2)).contains(&e.measured_utc_ms))
        {
            let second = e.measured_utc_ms == at(2);
            match (fault, e.sensor.as_str()) {
                // Global deficit of 0.9, incompatible local gain of 0.2.
                ("gain", "middle") => e.value = Some(11.2),
                // Local lower bound > 0.30 but whole-pipe lower bound <= 0.30.
                ("global", "entry" | "middle") => e.value = Some(10.48),
                // Global deficit of 0.6 divided across the two sections.
                ("local", "entry") => e.value = Some(10.7),
                ("local", "middle") => e.value = Some(10.4),
                ("switch", "middle") if second => e.value = Some(10.1),
                ("stock", "stock_down") => e.value = Some(5409. + if second { 108. } else { 54. }),
                ("up", "middle") => e.value = Some(10.1),
                _ => {}
            }
        }
        let c = replay(a, 3);
        let signals = &c.receipts()[2].meter_discrepancies;
        assert_eq!(signals.contains_key("up"), fault == "up", "{fault}");
        assert!(!signals.contains_key("down"), "{fault}");
    }
}

#[test]
fn restart_preserves_pending_review_and_refuses_tampering() {
    let a = missing_index();
    let mut s = Surveillance::new(a.clone(), at(0)).unwrap();
    for m in 0..2 {
        s.tick(at(m) + 5000).unwrap();
    }
    let mut resumed = Surveillance::resume(a.clone(), &s.snapshot().unwrap()).unwrap();
    resumed.tick(at(2) + 5000).unwrap();
    assert!(
        resumed.records()[2]
            .meter_discrepancies
            .contains_key("down")
    );
    let bytes = resumed.snapshot().unwrap();
    assert_eq!(
        Surveillance::resume(a.clone(), &bytes)
            .unwrap()
            .snapshot()
            .unwrap(),
        bytes
    );
    let mut tampered: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    tampered[1]["records"][2]
        .as_object_mut()
        .unwrap()
        .remove("meter_discrepancies")
        .unwrap();
    assert!(matches!(
        Surveillance::resume(a, &serde_json::to_vec(&tampered).unwrap()),
        Err(Error::Conflict)
    ));
    assert!(matches!(resumed.into_legacy(), Err(Error::Conflict)));
}

#[test]
fn reset_does_not_clear_a_missing_balance_and_conflict_is_never_an_outage() {
    use gazflow_study::surveillance::RegisterCheck;
    for conflict in [false, true] {
        let mut a = missing_index();
        let sample = a
            .events
            .iter()
            .find(|e| e.sensor == "stock_up")
            .unwrap()
            .clone();
        for (m, volume) in [2000., 2660., 0., 660., 1320.].into_iter().enumerate() {
            let time = at(m as i64 - 1);
            let mut index = sample.clone();
            index.id = format!("index/{m}");
            index.sensor = "total_middle".into();
            index.measured_utc_ms = time;
            index.received_utc_ms = time + 5000;
            index.value = Some(volume + if conflict && m >= 3 { 100. } else { 0. });
            a.events.push(index);
        }
        let c = replay(a, 4);
        let r = c.receipts();
        assert_eq!(r[1].register_checks["middle"], RegisterCheck::Unavailable);
        let status = if conflict {
            RegisterCheck::Conflict
        } else {
            RegisterCheck::Consistent
        };
        assert_eq!(r[2].register_checks["middle"], status);
        assert_eq!(r[2].meter_discrepancies.contains_key("down"), !conflict);
        assert_eq!(r[2].verdict, Verdict::Abstain);
        assert!(r[3].meter_discrepancies.is_empty());
    }
}
