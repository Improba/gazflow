use super::*;

fn sensor() -> Sensor {
    Sensor {
        id: "p".into(),
        location: "Point de pression".into(),
        unit: Unit::BarAbs,
        provenance: Provenance::OpenSimulation {
            reference: "Fixture analytique D01".into(),
            license: "Documentation de test".into(),
        },
        cadence: Some(Cadence {
            anchor_utc_ms: 0,
            step_ms: 10,
            grace_ms: 5,
        }),
    }
}

fn archive(events: Vec<Event>) -> Archive {
    Archive {
        schema_version: SCHEMA_VERSION.into(),
        source: "Témoin D01".into(),
        window_start_utc_ms: 0,
        window_end_utc_ms: 100,
        replay_end_utc_ms: 150,
        civil_clock: None,
        sensors: vec![sensor()],
        events,
    }
}

fn event(id: &str, measured: i64, received: i64, revision: u32, at_bar: f64) -> Event {
    Event {
        id: id.into(),
        sensor: "p".into(),
        measured_utc_ms: measured,
        received_utc_ms: received,
        revision,
        quality: Quality::Good,
        value: Some(at_bar),
        uncertainty_stddev: 0.02,
        window_start_utc_ms: None,
        civil: None,
    }
}

#[test]
fn late_values_corrections_and_retries_are_visible_only_on_arrival() {
    let a = event("a", 0, 0, 1, 50.0);
    let late = event("late", 10, 30, 1, 49.0);
    let late_retry = Event {
        received_utc_ms: 49,
        ..late.clone()
    };
    let correction = event("correction", 10, 43, 3, 51.0);
    let obsolete = event("obsolete", 10, 50, 2, 52.0);
    let repeat = event("repeat", 10, 53, 3, 51.0);
    let data = archive(vec![repeat, late_retry, correction, a, obsolete, late]);
    let mut replay = Replay::new(data.clone()).unwrap();
    assert_eq!(replay.now_utc_ms(), 0);
    assert_eq!(replay.journal().len(), 1);
    let first = replay.latest("p").unwrap();
    assert_eq!(first.value, Some(5_000_000.0));
    assert_eq!(first.unit, Unit::PaAbs);
    assert_eq!(first.uncertainty_stddev, 2_000.0);
    assert!(matches!(
        replay.sensor("p").unwrap().provenance,
        Provenance::OpenSimulation { .. }
    ));
    replay.advance_to(29).unwrap();
    assert!(replay.reading("p", 10).is_none());
    assert_eq!(replay.readings("p", 0..90).unwrap().count(), 1);
    let pre_correction = replay.advance_to(42).unwrap();
    assert_eq!(pre_correction.len(), 1);
    assert_eq!(pre_correction[0].delay_ms, 20);
    assert_eq!(replay.reading("p", 10).unwrap().value, Some(4_900_000.0));

    let mut restored = Replay::resume(data, replay.checkpoint()).unwrap();
    let evidence = restored.advance_to(55).unwrap().to_vec();
    assert_eq!(
        evidence[0].disposition,
        Disposition::Corrected {
            previous_event_id: "late".into(),
            previous_revision: 1,
        }
    );
    assert_eq!(
        evidence[1].disposition,
        Disposition::Duplicate {
            previous_event_id: "late".into()
        }
    );
    assert_eq!(
        evidence[2].disposition,
        Disposition::StaleRevision {
            current_event_id: "correction".into(),
            current_revision: 3,
        }
    );
    assert_eq!(
        evidence[3].disposition,
        Disposition::Duplicate {
            previous_event_id: "correction".into()
        }
    );
    assert_eq!(restored.reading("p", 10).unwrap().value, Some(5_100_000.0));
    assert_eq!(replay.advance_to(55).unwrap(), evidence);
    assert_eq!(replay.journal(), restored.journal());
}

#[test]
fn rational_clock_and_restart_are_independent_of_tick_size() {
    let data = archive(vec![
        event("one", 0, 10, 1, 49.0),
        event("two", 10, 20, 1, 50.0),
    ]);
    let mut clock = Replay::new(data.clone()).unwrap();
    clock.set_rate(3, 2).unwrap();
    clock.elapse(1);
    assert_eq!(clock.now_utc_ms(), 1);
    let mut restarted = Replay::resume(data.clone(), clock.checkpoint()).unwrap();
    for _ in 0..6 {
        restarted.elapse(1);
    }
    clock.elapse(6);
    assert_eq!(clock.now_utc_ms(), 10);
    assert_eq!(restarted.now_utc_ms(), 10);
    assert_eq!(clock.journal(), restarted.journal());
    clock.set_paused(true);
    clock.elapse(100);
    assert_eq!(clock.now_utc_ms(), 10);
    assert_eq!(clock.advance_to(1).unwrap_err(), ReplayError::Backwards);
    clock.advance_to(150).unwrap();
    assert_eq!(clock.journal().len(), 2);
    assert!(clock.advance_to(151).unwrap().is_empty());
    assert_eq!(clock.now_utc_ms(), 150);
    let mut changed = data;
    changed.source = "Référence différente".into();
    assert!(matches!(
        Replay::resume(changed, clock.checkpoint()),
        Err(ReplayError::DifferentArchive)
    ));
}

#[test]
fn gaps_are_due_slots_and_late_valid_samples_reduce_the_gap() {
    let missing = Event {
        quality: Quality::Missing,
        value: None,
        ..event("missing", 20, 22, 1, 50.0)
    };
    let bad = Event {
        quality: Quality::Bad,
        ..event("bad", 40, 40, 1, -999.0)
    };
    let irregular = event("irregular", 31, 31, 1, 50.0);
    let mut replay = Replay::new(archive(vec![
        missing,
        bad,
        irregular,
        event("first", 0, 0, 1, 50.0),
        event("late", 10, 35, 1, 49.0),
    ]))
    .unwrap();
    replay.advance_to(24).unwrap();
    assert_eq!(
        replay.gaps("p", 0..70).unwrap().unwrap(),
        vec![Gap {
            first_utc_ms: 10,
            last_utc_ms: 10,
            samples: 1
        }]
    );
    replay.advance_to(45).unwrap();
    assert_eq!(
        replay.gaps("p", 0..70).unwrap().unwrap(),
        vec![Gap {
            first_utc_ms: 20,
            last_utc_ms: 40,
            samples: 3
        }]
    );
    assert_eq!(replay.latest("p").unwrap().quality, Quality::Bad);
    assert_eq!(replay.reading("p", 20).unwrap().quality, Quality::Missing);
    assert_eq!(replay.readings("p", 0..21).unwrap().count(), 3);

    let mut later = archive(Vec::new());
    later.sensors[0].cadence.as_mut().unwrap().anchor_utc_ms = 20;
    let mut later = Replay::new(later).unwrap();
    later.advance_to(55).unwrap();
    assert_eq!(
        later.gaps("p", 0..50).unwrap().unwrap(),
        vec![Gap {
            first_utc_ms: 20,
            last_utc_ms: 40,
            samples: 3
        }]
    );
}

fn civil(local: &str, offset_minutes: i16) -> CivilTimestamp {
    CivilTimestamp {
        local: local.into(),
        offset_minutes,
    }
}

#[test]
fn repeated_civil_time_and_nonexistent_spring_hour_use_declared_offsets() {
    let early = civil("2025-10-26T02:30:00.000", 120);
    let later = civil("2025-10-26T02:30:00.000", 60);
    let a = early.utc_ms().unwrap();
    let b = later.utc_ms().unwrap();
    assert_eq!(b - a, 3_600_000);
    assert_eq!(a, 1_761_438_600_000);
    let mut input = archive(Vec::new());
    input.window_start_utc_ms = a;
    input.window_end_utc_ms = b + 1;
    input.replay_end_utc_ms = b + 2;
    input.civil_clock = Some(CivilClock {
        name: "Europe/Paris, transitions déclarées de la recette".into(),
        initial_offset_minutes: 120,
        transitions: vec![OffsetChange {
            utc_ms: a + 1_800_000,
            offset_minutes: 60,
        }],
    });
    input.events = vec![
        Event {
            civil: Some(later),
            ..event("later", b, b, 1, 51.0)
        },
        Event {
            civil: Some(early),
            ..event("early", a, a, 1, 50.0)
        },
    ];
    let mut replay = Replay::new(input).unwrap();
    assert!(replay.reading("p", b).is_none());
    replay.advance_to(b).unwrap();
    assert_eq!(replay.readings("p", a..b + 1).unwrap().count(), 2);
    assert_eq!(
        replay
            .journal()
            .iter()
            .map(|arrival| arrival.event_id.as_str())
            .collect::<Vec<_>>(),
        ["early", "later"]
    );

    let jump = civil("2025-03-30T03:00:00.000", 120).utc_ms().unwrap();
    for offset in [60, 120] {
        let nonexistent = civil("2025-03-30T02:30:00.000", offset);
        let time = nonexistent.utc_ms().unwrap();
        let mut input = archive(vec![Event {
            civil: Some(nonexistent),
            ..event("gap", time, time, 1, 50.0)
        }]);
        input.window_start_utc_ms = jump - 3_600_000;
        input.window_end_utc_ms = jump + 3_600_000;
        input.replay_end_utc_ms = input.window_end_utc_ms;
        input.civil_clock = Some(CivilClock {
            name: "Europe/Paris, transitions déclarées de la recette".into(),
            initial_offset_minutes: 60,
            transitions: vec![OffsetChange {
                utc_ms: jump,
                offset_minutes: 120,
            }],
        });
        assert!(
            input
                .validate()
                .unwrap_err()
                .to_string()
                .contains("transition déclarée")
        );
    }
}

#[test]
fn archive_rejects_bad_timestamps_unknown_sensors_and_conflicting_revisions() {
    let good = event("one", 10, 15, 1, 50.0);
    let cases: [(Event, &str); 7] = [
        (
            Event {
                received_utc_ms: 5,
                ..good.clone()
            },
            "hors fenêtre",
        ),
        (
            Event {
                sensor: "inconnu".into(),
                ..good.clone()
            },
            "capteur inconnu",
        ),
        (
            Event {
                civil: Some(civil("2025-12-01T04:30:00.000", 0)),
                ..good.clone()
            },
            "incompatible",
        ),
        (
            Event {
                value: Some(51.0),
                ..good.clone()
            },
            "retransmission contradictoire",
        ),
        (
            Event {
                id: "autre".into(),
                value: Some(51.0),
                ..good.clone()
            },
            "même révision",
        ),
        (
            Event {
                id: "autre".into(),
                revision: 2,
                uncertainty_stddev: -1.0,
                ..good.clone()
            },
            "écart-type",
        ),
        (
            Event {
                id: "autre".into(),
                revision: 2,
                quality: Quality::Missing,
                ..good.clone()
            },
            "missing",
        ),
    ];
    for (event, expected) in cases {
        assert!(
            archive(vec![good.clone(), event])
                .validate()
                .unwrap_err()
                .to_string()
                .contains(expected),
            "{expected}"
        );
    }
    let mut malformed_json = serde_json::to_value(archive(vec![good])).unwrap();
    malformed_json["events"][0]["quality"] = serde_json::json!("missing");
    malformed_json["events"][0]
        .as_object_mut()
        .unwrap()
        .remove("value");
    assert!(Archive::from_json(&serde_json::to_vec(&malformed_json).unwrap()).is_err());
    assert!(civil("2025-02-29T01:00:00.000", 0).utc_ms().is_err());
    assert!(civil("2025-10-26T02:30:00.000", 1500).utc_ms().is_err());
}

#[test]
fn archive_order_changes_neither_tied_arrivals_nor_the_final_reading() {
    let first = event("a", 10, 25, 1, 50.0);
    let second = event("z", 10, 25, 2, 55.0);
    let mut a = Replay::new(archive(vec![first.clone(), second.clone()])).unwrap();
    let mut b = Replay::new(archive(vec![second, first])).unwrap();
    a.advance_to(25).unwrap();
    b.advance_to(25).unwrap();
    assert_eq!(a.journal(), b.journal());
    assert_eq!(a.reading("p", 10), b.reading("p", 10));
    assert_eq!(a.reading("p", 10).unwrap().value, Some(5_500_000.0));
}

#[test]
fn synthetic_truth_is_reproducible_hidden_and_exactly_periodic_in_physical_time() {
    let options = SyntheticOptions {
        start_utc_ms: 1_761_438_600_000,
        step_ms: 3_600_000,
        samples: 49,
        seed: 912,
        noise_stddev_pa: 0.0,
        bias_pa: 0.0,
        disturbed_delivery: false,
        mask_all_pressures: false,
    };
    let clean = generate(options).unwrap();
    for i in 0..25 {
        let a = &clean.truth.points[i];
        let b = &clean.truth.points[i + 24];
        assert_eq!(a.flow_kg_s, b.flow_kg_s);
        assert_eq!(a.hidden_outlet_pa_abs, b.hidden_outlet_pa_abs);
        assert!(a.inlet_pa_abs > a.midpoint_pa_abs && a.midpoint_pa_abs > a.hidden_outlet_pa_abs);
        assert_eq!(
            clean
                .observations
                .events
                .iter()
                .find(|line| line.sensor == "demand" && line.measured_utc_ms == a.utc_ms)
                .unwrap()
                .value,
            clean
                .observations
                .events
                .iter()
                .find(|line| line.sensor == "demand" && line.measured_utc_ms == b.utc_ms)
                .unwrap()
                .value
        );
    }
    let encoded = serde_json::to_vec(&clean.observations).unwrap();
    assert_eq!(Archive::from_json(&encoded).unwrap(), clean.observations);
    assert!(!String::from_utf8_lossy(&encoded).contains("hidden_outlet_pa_abs"));
    assert!(
        clean
            .observations
            .events
            .iter()
            .all(|event| event.sensor != "hidden-pressure")
    );

    let options = SyntheticOptions {
        disturbed_delivery: true,
        bias_pa: 900.0,
        noise_stddev_pa: 10.0,
        ..options
    };
    let witnesses = generate(options).unwrap();
    assert_eq!(witnesses, generate(options).unwrap());
    assert_eq!(
        witnesses.truth.bias.as_ref().unwrap().from_utc_ms,
        witnesses.truth.points[24].utc_ms
    );
    let mut replay = Replay::new(witnesses.observations.clone()).unwrap();
    replay
        .advance_to(witnesses.observations.replay_end_utc_ms)
        .unwrap();
    assert!(
        replay
            .journal()
            .iter()
            .any(|entry| matches!(entry.disposition, Disposition::Corrected { .. }))
    );
    assert!(
        replay
            .journal()
            .iter()
            .any(|entry| matches!(entry.disposition, Disposition::Duplicate { .. }))
    );
    let masked = generate(SyntheticOptions {
        mask_all_pressures: true,
        ..options
    })
    .unwrap();
    assert_eq!(masked.truth, witnesses.truth);
    assert!(
        masked
            .observations
            .events
            .iter()
            .all(|event| event.sensor == "demand")
    );
}
