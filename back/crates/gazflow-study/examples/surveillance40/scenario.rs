//! Deterministic observations for a short synthetic shift. No labels enter the service.
use gazflow_study::measurement_replay::{
    Archive, Event, Provenance, Quality, SCHEMA_VERSION, Sensor, Unit,
};
use gazflow_study::surveillance::{Collector, Error, SENSORS, Surveillance};

pub const N: i64 = 30;
pub const MIN: i64 = 60_000;

pub fn at(m: i64) -> i64 {
    (1440 + m) * MIN
}

pub fn archive() -> Archive {
    let mut events = Vec::new();
    let mut send = |id: &str, minute: i64, value: f64, delay: i64, average: bool| {
        let measured = at(minute);
        events.push(Event {
            id: format!("{id}/{minute}"),
            sensor: id.into(),
            measured_utc_ms: measured,
            received_utc_ms: measured + delay,
            revision: 1,
            quality: Quality::Good,
            value: Some(value),
            uncertainty_stddev: match SENSORS.iter().find(|(name, _)| *name == id).unwrap().1 {
                Unit::PaAbs => 20.0,
                Unit::Kg => 0.1,
                _ => 0.01,
            },
            window_start_utc_ms: average.then_some(measured - MIN),
            civil: None,
        });
    };
    for m in 1..N + 5 {
        send("inlet", m - 1440, 6_000_000.0, 0, false);
        send(
            "demand",
            m - 1440,
            if (5..=10).contains(&m) { 18.0 } else { 10.0 },
            0,
            false,
        );
    }
    for m in 0..N {
        let flow: f64 = if m == 12 { 13.0 } else { 10.0 };
        let pressure = (6_000_000_f64.powi(2) - 220_000_000.0 * flow.powi(2)).sqrt();
        send(
            "inlet",
            m,
            6_000_000.0 + if m % 2 == 0 { 10.0 } else { -10.0 },
            if m == 10 { 600 } else { 0 },
            false,
        );
        if m != 4 {
            send("demand", m, flow, 0, false);
        }
        send("pressure_a", m, pressure, 900, false);
        send(
            "pressure_b",
            m,
            pressure + if (27..=28).contains(&m) { 3_000.0 } else { 0.0 },
            1_200,
            false,
        );
        // Independent, bounded interval accounts. The stock variation changes sign every minute.
        let up = if matches!(m, 2..=4 | 14..=16 | 23..=26) {
            0.85
        } else {
            0.0
        };
        let down = if (10..=12).contains(&m) { 0.90 } else { 0.0 };
        let delta = if m % 2 == 0 { 1.0 } else { -1.0 };
        let middle = flow + down - 0.1 * delta;
        send("entry", m, middle + up + 0.2 * delta, 500, true);
        send("middle", m, middle, 800, true);
        let bias = if (19..=21).contains(&m) { -1.0 } else { 0.0 };
        send(
            "exit",
            m,
            flow + bias - if (6..=8).contains(&m) { 1.0 } else { 0.0 },
            if m == 9 { 5_001 } else { 1_800 },
            true,
        );
        send("check_exit", m, flow + bias, 2_000, true);
        if !(14..=16).contains(&m) {
            send("stock_up", m, 5_600.0 + 6.0 * delta, 2_500, false);
        }
        if !(3..=4).contains(&m) {
            send("stock_down", m, 5_500.0 - 3.0 * delta, 5_000, false);
        }
    }
    let mut repeated = events.iter().find(|e| e.id == "middle/3").unwrap().clone();
    repeated.received_utc_ms += 1_000;
    events.push(repeated);
    let mut corrected = events.iter().find(|e| e.id == "demand/15").unwrap().clone();
    corrected.id.push_str("/v2");
    corrected.received_utc_ms += 95_000;
    corrected.value = Some(12.0);
    corrected.revision = 2;
    events.push(corrected);
    Archive {
        schema_version: SCHEMA_VERSION.into(),
        source: "surveillance40/v1".into(),
        window_start_utc_ms: 0,
        window_end_utc_ms: at(N),
        replay_end_utc_ms: at(N),
        civil_clock: None,
        sensors: SENSORS
            .iter()
            .map(|(id, unit)| Sensor {
                id: (*id).into(),
                location: (*id).into(),
                unit: *unit,
                provenance: Provenance::Synthetic {
                    generator: "surveillance40/v1".into(),
                    seed: 40,
                },
                cadence: None,
            })
            .collect(),
        events,
    }
}

pub fn checked_archive() -> Archive {
    let mut input = archive();
    let mut sensor = input
        .sensors
        .iter()
        .find(|s| s.id == "exit")
        .unwrap()
        .clone();
    sensor.id = "custody".into();
    sensor.location = "delivery".into();
    input.sensors.push(sensor);
    for m in 0..N {
        input.events.push(Event {
            id: format!("custody/{m}"),
            sensor: "custody".into(),
            measured_utc_ms: at(m),
            received_utc_ms: at(m) + 3000,
            revision: 1,
            quality: Quality::Good,
            value: Some(if m == 12 { 13.0 } else { 10.0 }),
            uncertainty_stddev: 0.01,
            window_start_utc_ms: Some(at(m) - MIN),
            civil: None,
        });
    }
    input
}

pub fn run(checked: bool) -> Result<(Surveillance, Collector, Collector), Error> {
    let input = if checked {
        checked_archive()
    } else {
        archive()
    };
    let mut mirror = Collector::default();
    let mut service = Surveillance::new(input.clone(), at(0))?;
    let mut recipient = Collector::default();
    for m in 0..N {
        let now = match m {
            4 => at(4) + 30_000,
            24 | 25 => at(25) + 36_000,
            _ => at(m) + 5_000,
        };
        if m == 4 {
            // The collector was offline for three full messages.
            assert!(matches!(service.tick(at(4) + 5_000), Err(Error::Full)));
            while service.publish(&mut recipient, now)? {}
        }
        service.tick(now)?;
        if checked && m != 24 {
            while service.mirror(&mut mirror, now + 2_000)? {}
        }
        if (1..=3).contains(&m) || m == 24 {
            continue;
        }
        if m == 11 {
            // The recipient saved minute 11, the producer lost the acknowledgement.
            let bytes = service.snapshot()?;
            assert!(service.publish(&mut recipient, now + 2_000)?);
            drop(service);
            service = Surveillance::resume(input.clone(), &bytes)?;
            assert!(service.publish(&mut recipient, now + 25_000)?);
        } else {
            while service.publish(&mut recipient, now + 2_000)? {}
        }
        if m == 23 {
            let bytes = service.snapshot()?;
            drop(service);
            service = Surveillance::resume(input.clone(), &bytes)?;
        }
    }
    Ok((service, recipient, mirror))
}

// The two injected explanations for minutes 1-3 and 16-18 yield exactly the
// same sensor values. They differ in the unobserved, true delivered average.
pub fn counter_archive() -> Archive {
    let mut input = checked_archive();
    input.events.retain(|e| e.measured_utc_ms < at(0));
    input.window_end_utc_ms = at(20);
    for m in 0..20 {
        for sensor in &input.sensors {
            let id = sensor.id.as_str();
            if id == "custody" && (6..=8).contains(&m) {
                continue;
            }
            let fault = matches!(m,1..=3 | 6..=8 | 11..=13 | 16..=18);
            let value = match id {
                "inlet" => 6_000_000.0,
                "pressure_a" | "pressure_b" => 5_997_781.0,
                "stock_up" => 5_502.0,
                "stock_down" => 5_409.0,
                "exit" | "check_exit" if fault => 10.1,
                "custody" if fault && !(11..=13).contains(&m) => 10.1,
                _ => 11.0,
            };
            let average = sensor.unit == Unit::KgS && id != "demand";
            input.events.push(Event {
                id: format!("counter/{id}/{m}"),
                sensor: id.into(),
                measured_utc_ms: at(m),
                received_utc_ms: at(m) + if average { 2_700 } else { 0 },
                revision: 1,
                quality: Quality::Good,
                value: Some(value),
                uncertainty_stddev: 0.01,
                window_start_utc_ms: average.then_some(at(m) - MIN),
                civil: None,
            });
        }
    }
    input
}

pub fn counter() -> Result<Surveillance, Error> {
    let mut service = Surveillance::new(counter_archive(), at(0))?;
    let mut collector = Collector::default();
    for m in 0..20 {
        service.tick(at(m) + 5000)?;
        service.publish(&mut collector, at(m) + 7000)?;
    }
    Ok(service)
}
