#[path = "../examples/surveillance40/scenario.rs"]
mod scenario;
use gazflow_study::incidents::AlarmKind;
use gazflow_study::surveillance::{Collector, Error, Plan, Surveillance, Verdict};
use scenario::{N, at};

#[test]
fn shift_keeps_every_minute_in_order_and_reports_ambiguous_missed_and_false_alarms() {
    let (service, recipient, _) = scenario::run(false).unwrap();
    let r = service.records();
    let inbox = recipient.receipts();
    assert_eq!(inbox.len(), N as usize);
    assert_eq!(inbox.len(), r.len());
    for (i, (receipt, record)) in inbox.iter().zip(r).enumerate() {
        assert_eq!(receipt.issued_utc_ms, at(i as i64));
        assert_eq!(receipt.verdict, record.verdict);
        assert!(receipt.received_utc_ms >= record.cycle.processed_at_utc_ms);
    }
    assert_eq!(inbox[3].plan_at_reception, Plan::Expired);
    assert_eq!(r[3].verdict, Verdict::Ambiguous);
    assert_eq!(r[4].plan, Plan::Unavailable);
    for record in &r[6..=8] {
        assert!(record.meter_conflict);
        assert_eq!(record.verdict, Verdict::Abstain);
    }
    assert_eq!(r[10].plan, Plan::Unavailable);
    assert!(r[9].frame.sections["down"].is_none());
    assert_eq!(inbox[11].received_utc_ms, at(11) + 7000);
    assert_eq!(r[12].verdict, Verdict::Alarm);
    for record in &r[14..=16] {
        assert_eq!(record.verdict, Verdict::Abstain);
    }
    assert_eq!(r[20].verdict, Verdict::Alarm);
    assert_eq!(r[24].verdict, Verdict::Abstain);
    assert!(r[24].cycle.estimate.is_none());
    assert!(
        r[28]
            .assessment
            .alarms
            .iter()
            .any(|a| a.kind == AlarmKind::InstrumentDrift)
    );
}

#[test]
fn failed_retries_and_future_changes_cannot_rewrite_committed_history() {
    let archive = scenario::archive();
    let mut s = Surveillance::new(archive.clone(), at(0)).unwrap();
    let mut recipient = Collector::default();
    assert!(matches!(s.tick(at(0) + 4999), Err(Error::Clock)));
    s.tick(at(0) + 5000).unwrap();
    let snapshot = s.snapshot().unwrap();
    let mut different = archive.clone();
    different
        .events
        .iter_mut()
        .find(|e| e.id == "inlet/29")
        .unwrap()
        .value = Some(6_050_000.0);
    assert!(Surveillance::resume(different.clone(), &snapshot).is_err());
    let mut other = Surveillance::new(different, at(0)).unwrap();
    other.tick(at(0) + 5000).unwrap();
    assert_eq!(
        s.records()[0].cycle.estimate,
        other.records()[0].cycle.estimate
    );
    assert_eq!(s.records()[0].plan, other.records()[0].plan);
    assert_eq!(
        s.records()[0].cycle.windows[0].samples,
        other.records()[0].cycle.windows[0].samples
    );
    s.publish(&mut recipient, at(0) + 6000).unwrap();
    assert!(matches!(
        other.publish(&mut recipient, at(0) + 7000),
        Err(Error::Conflict)
    ));
    let mut restored = Surveillance::resume(archive.clone(), &snapshot).unwrap();
    assert_eq!(restored.snapshot().unwrap(), snapshot);
    let earlier = serde_json::to_vec(restored.records()).unwrap();
    restored.tick(at(1) + 5000).unwrap();
    assert_eq!(
        serde_json::to_vec(&restored.records()[..1]).unwrap(),
        earlier
    );
    let mut tampered: serde_json::Value = serde_json::from_slice(&snapshot).unwrap();
    tampered[1]["acknowledged"] = 1.into();
    assert!(matches!(
        Surveillance::resume(archive, &serde_json::to_vec(&tampered).unwrap()),
        Err(Error::Conflict)
    ));
}

#[test]
fn no_ingestion_when_saturated_and_no_stale_schedule_sent() {
    let mut service = Surveillance::new(scenario::archive(), at(0)).unwrap();
    let mut recipient = Collector::default();
    for minute in 0..3 {
        service.tick(at(minute) + 5000).unwrap();
    }
    let frozen = service.snapshot().unwrap();
    assert!(matches!(service.tick(at(3) + 5000), Err(Error::Full)));
    assert_eq!(frozen, service.snapshot().unwrap());
    assert!(service.publish(&mut recipient, at(3) + 5000).unwrap());
    assert_eq!(recipient.receipts()[0].plan_at_reception, Plan::Expired);
    assert!(recipient.receipts()[0].withdrawals_kg_s.is_empty());
    service.tick(at(3) + 5000).unwrap();
    assert_eq!(service.records()[3].frame.utc_ms, at(3));
}

#[test]
fn missing_redundant_meter_and_bad_interval_are_not_substituted() {
    let mut archive = scenario::archive();
    archive.events.retain(|e| e.id != "check_exit/1");
    archive
        .events
        .iter_mut()
        .find(|e| e.id == "entry/1")
        .unwrap()
        .window_start_utc_ms = None;
    let mut service = Surveillance::new(archive, at(0)).unwrap();
    service.tick(at(0) + 5000).unwrap();
    service.tick(at(1) + 5000).unwrap();
    assert_eq!(service.records()[1].verdict, Verdict::Abstain);
    assert!(
        service.records()[1]
            .frame
            .sections
            .values()
            .all(Option::is_none)
    );
}

#[test]
fn mirrored_reader_and_delivery_check_do_not_silently_clear_missing_losses() {
    let (service, primary, mirror) = scenario::run(true).unwrap();
    let r = service.records();
    assert_eq!(mirror.receipts().len(), N as usize);
    for (a, b) in primary.receipts().iter().zip(mirror.receipts()) {
        assert_eq!(a.record_sha256, b.record_sha256);
    }
    assert_eq!(primary.receipts()[3].received_utc_ms - at(2), 150_000);
    assert_eq!(mirror.receipts()[3].received_utc_ms - at(2), 67_000);
    assert_eq!(r[3].verdict, Verdict::Ambiguous);
    assert_eq!(r[11].verdict, Verdict::Alarm);
    assert_eq!(primary.receipts()[11].received_utc_ms - at(10), 67_000);
    assert_eq!(primary.receipts()[0].withdrawals_kg_s[4], (at(5), 13.5));
    assert_eq!(primary.receipts()[11].withdrawals_kg_s[0], (at(12), 10.0));
    for m in [14, 15, 16, 19, 20, 21, 23, 24, 25, 26] {
        assert_eq!(r[m].verdict, Verdict::Abstain);
    }
    assert!(r[20].meter_conflict);
    assert!(!r[15].meter_conflict);
}

#[test]
fn common_bias_on_all_meters_is_indistinguishable_from_a_real_loss() {
    let service = scenario::counter().unwrap();
    let r = service.records();
    for m in [2, 3, 17, 18] {
        assert_eq!(r[m].verdict, Verdict::Alarm);
    }
    for m in [6, 7, 8, 11, 12, 13] {
        assert_eq!(r[m].verdict, Verdict::Abstain);
    }
    assert_eq!(
        serde_json::to_value(&r[2].frame.sections).unwrap(),
        serde_json::to_value(&r[17].frame.sections).unwrap()
    );
    assert_eq!(
        r[2].assessment.balances["down"].residual_kg_s,
        r[17].assessment.balances["down"].residual_kg_s
    );
}
