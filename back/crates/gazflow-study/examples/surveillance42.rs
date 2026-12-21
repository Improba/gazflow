//! Generate a synthetic replay request. No incident labels enter the CLI.
#[allow(dead_code)]
#[path = "surveillance40/scenario.rs"]
mod scenario;
use gazflow_study::measurement_replay::{Archive, Event, Quality, Unit};
use scenario::{MIN, N, at};
use serde_json::json;

fn add(input: &mut Archive, id: &str, unit: Unit, minute: i64, value: f64, delay: i64) {
    if !input.sensors.iter().any(|s| s.id == id) {
        let mut sensor = input.sensors[0].clone();
        sensor.id = id.into();
        sensor.location = id.into();
        sensor.unit = unit;
        input.sensors.push(sensor);
    }
    input.events.push(Event {
        id: format!("{id}/{minute}"),
        sensor: id.into(),
        measured_utc_ms: at(minute),
        received_utc_ms: at(minute) + delay,
        revision: 1,
        quality: Quality::Good,
        value: Some(value),
        uncertainty_stddev: if unit == Unit::Kg { 0.1 } else { 0.01 },
        window_start_utc_ms: (unit == Unit::KgS).then_some(at(minute) - MIN),
        civil: None,
    });
}

fn backup() -> Archive {
    let mut input = scenario::checked_archive();
    for minute in 0..N {
        let sign = if minute % 2 == 0 { 1. } else { -1. };
        add(
            &mut input,
            "backup_up",
            Unit::Kg,
            minute,
            5600. + 6. * sign,
            3100,
        );
        add(
            &mut input,
            "backup_down",
            Unit::Kg,
            minute,
            5500. - 3. * sign,
            3200,
        );
    }
    input
}

fn buffer(mode: &str) -> Archive {
    let mut input = scenario::counter_archive();
    let mut stock = 800.;
    add(&mut input, "buffer_mass", Unit::Kg, -1, stock, 3300);
    for m in 0..20 {
        let delivered = if matches!(m, 1..=3 | 6..=8) {
            10.1
        } else {
            11.
        };
        let bias = if mode == "common" && (16..=18).contains(&m) {
            -0.9
        } else {
            0.
        };
        let change = if m % 2 == 0 { 6. } else { -6. };
        stock += change;
        if !(mode == "missing" && m == 6) {
            add(&mut input, "buffer_mass", Unit::Kg, m, stock, 3300);
        }
        let delay = if mode == "late" && m == 7 { 5001 } else { 3500 };
        add(
            &mut input,
            "buffer_use",
            Unit::KgS,
            m,
            delivered - change / 60. + bias,
            delay,
        );
    }
    input
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "backup".into());
    let (archive, count) = match mode.as_str() {
        "base" => (scenario::checked_archive(), N),
        "backup" => (backup(), N),
        "counter" => (scenario::counter_archive(), 20),
        "buffer" | "late" | "missing" | "common" => (buffer(&mode), 20),
        _ => {
            eprintln!("base | backup | counter | buffer | late | missing | common");
            std::process::exit(2);
        }
    };
    let mut actions = Vec::new();
    let mut push = |kind: &str, time| actions.push(json!({"kind":kind,"utc_ms":time}));
    for m in 0..count {
        let now = if m == 24 || m == 25 {
            at(25) + 36000
        } else {
            at(m) + 5000
        };
        push("tick", now);
        match m {
            1 | 2 => continue,
            3 => {
                push("publish", now + 2000);
                push("publish", now + 2000);
            }
            11 => {
                push("receive", now + 2000);
                push("receive", now + 19000);
                push("publish", now + 25000);
                continue;
            }
            24 => {
                push("publish", now);
                continue;
            }
            _ => {}
        }
        push("publish", now + 2000);
    }
    println!(
        "{}",
        json!({"schema":"gazflow-shift/v1","first_utc_ms":at(0),"archive":archive,"actions":actions})
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazflow_study::surveillance::{Collector, Error, Surveillance, Verdict};

    fn replay(input: Archive) -> Vec<Verdict> {
        let n = (input.window_end_utc_ms - at(0)) / MIN;
        let mut service = Surveillance::new(input, at(0)).unwrap();
        let mut recipient = Collector::default();
        for m in 0..n {
            service.tick(at(m) + 5000).unwrap();
            assert!(service.publish(&mut recipient, at(m) + 7000).unwrap());
        }
        recipient.receipts().iter().map(|r| r.verdict).collect()
    }

    #[test]
    fn diverse_balance_requires_two_stocks_and_an_on_time_consumption() {
        let control = replay(scenario::counter_archive());
        let checked = replay(buffer("buffer"));
        for i in [2, 3, 7, 8] {
            assert_eq!(checked[i], Verdict::Alarm);
        }
        for i in [17, 18] {
            assert_eq!(control[i], Verdict::Alarm);
            assert_eq!(checked[i], Verdict::Abstain);
            assert_eq!(replay(buffer("common"))[i], Verdict::Alarm);
        }
        for mode in ["late", "missing"] {
            let r = replay(buffer(mode));
            for i in [7, 8] {
                assert_eq!(r[i], Verdict::Abstain);
            }
        }
        let mut malformed = buffer("buffer");
        malformed.sensors.retain(|s| s.id != "buffer_mass");
        malformed.events.retain(|e| e.sensor != "buffer_mass");
        assert!(matches!(
            Surveillance::new(malformed, at(0)),
            Err(Error::Registry)
        ));
    }

    #[test]
    fn conflicting_backup_blocks_the_section_and_an_unknown_unit_is_refused() {
        let mut input = backup();
        assert_eq!(replay(input.clone())[15], Verdict::Alarm);
        input
            .events
            .iter_mut()
            .find(|e| e.id == "backup_up/2")
            .unwrap()
            .value = Some(5620.);
        assert_eq!(replay(input.clone())[3], Verdict::Abstain);
        input
            .sensors
            .iter_mut()
            .find(|s| s.id == "backup_up")
            .unwrap()
            .unit = Unit::KgS;
        assert!(matches!(
            Surveillance::new(input, at(0)),
            Err(Error::Registry)
        ));
    }
}
