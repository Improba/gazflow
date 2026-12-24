//! D02/R12 blind dynamic replay. The only input stream is the visible D01 archive.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    time::Instant,
};

use gazflow_core::{network::Network, result::Fingerprint};
use gazflow_study::{
    measurement_replay::{Archive, Quality, Replay, Unit},
    state_estimation::{
        EstimationMethod, EstimationOptions,
        mesh::{MeshEstimator, MeshModel},
    },
};
use serde_json::{Value, json};

const PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/science/validation/series/d02-dynamic/protocol.json");
const SEAL: &str = "b6c7923138ab51f04af0c8a139cabda2131ae864e9dd817524767b45d28dd83b";
const COUPLED: &[u8] =
    include_bytes!("../../../../docs/science/validation/series/d02-dynamic/coupled.json");
const COUPLED_SEAL: &str = "c52c21031bfb09dda4e28fffeced4977f292894ba089e6ccc84f09c40223f3aa";
const STEP: i64 = 300_000;
const COUNT: usize = 289;

fn checked_archive(bytes: &[u8]) -> Result<Archive, Box<dyn std::error::Error>> {
    let archive = Archive::from_json(bytes)?;
    let allowed = [
        ("pa", "A", Unit::PaAbs),
        ("pb", "B", Unit::PaAbs),
        ("pc", "C", Unit::PaAbs),
        ("qb", "B", Unit::KgS),
        ("qd", "D", Unit::KgS),
    ];
    if archive.sensors.len() != allowed.len()
        || archive.events.len() != COUNT * allowed.len()
        || archive.window_start_utc_ms != 0
        || archive.window_end_utc_ms != STEP * COUNT as i64
        || archive.replay_end_utc_ms != archive.window_end_utc_ms
        || archive.civil_clock.is_some()
    {
        return Err("wrong sensor count or UTC grid".into());
    }
    for (sensor, (name, location, unit)) in archive.sensors.iter().zip(allowed) {
        if sensor.id != name || sensor.location != location || sensor.unit != unit {
            return Err("unexpected sensor, location or unit".into());
        }
    }
    for (index, event) in archive.events.iter().enumerate() {
        let i = index / 5;
        let (name, _, unit) = allowed[index % 5];
        let time = i as i64 * STEP;
        let expected = match (name, i) {
            ("pa" | "pb" | "pc", 76..=79) | ("pb", 27) | ("qd", 155) => Quality::Missing,
            ("qb", 156) => Quality::Bad,
            ("pc", 54) => Quality::Suspect,
            _ => Quality::Good,
        };
        let sigma = if unit == Unit::KgS { 0.08 } else { 100.0 };
        if event.sensor != name || event.id != format!("{name}-{i}")
            || event.measured_utc_ms != time || event.received_utc_ms != time
            || event.window_start_utc_ms.is_some() || event.revision != 1
            || event.quality != expected || event.uncertainty_stddev != sigma
            || event.value.is_none() != (expected == Quality::Missing)
        {
            return Err("unexpected event, timestamp, uncertainty or quality".into());
        }
    }
    Ok(archive)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (protocol, seal) = match std::env::var("D02_CASE").as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("single") => (PROTOCOL, SEAL),
        Ok("coupled") => (COUPLED, COUPLED_SEAL),
        _ => return Err("unknown D02_CASE".into()),
    };
    if Fingerprint::from_bytes(protocol).as_str() != seal {
        return Err("changed R12 protocol".into());
    }
    let spec: Value = serde_json::from_slice(protocol)?;
    let network: Network = serde_json::from_value(spec["network"].clone())?;
    let mut pipe_coefficients = BTreeMap::new();
    for pipe in spec["network"]["edges"].as_array().ok_or("missing pipes")? {
        let diameter = pipe["diameter_m"].as_f64().ok_or("no diameter")?;
        let length = pipe["length_m"].as_f64().ok_or("no length")?;
        let area = std::f64::consts::PI * diameter.powi(2) / 4.0;
        let k = 0.012 * 400.0_f64.powi(2) * length / (diameter * area.powi(2));
        pipe_coefficients.insert(pipe["id"].as_str().ok_or("no id")?.to_owned(), k);
    }
    let estimator = MeshEstimator::new(
        &network,
        MeshModel {
            slack_node: "A".into(),
            zero_injection_nodes: BTreeSet::from(["C".into()]),
            injection_sensors: BTreeMap::from([
                ("B".into(), "qb".into()),
                ("D".into(), "qd".into()),
            ]),
            pressure_sensors: BTreeMap::from([
                ("A".into(), "pa".into()),
                ("B".into(), "pb".into()),
                ("C".into(), "pc".into()),
            ]),
            pipe_coefficients,
            out_of_service: BTreeSet::new(),
        },
        EstimationOptions {
            max_pressure_age_ms: 600_000,
            max_pressure_half_width_pa: 1_000.0,
            pressure_process_stddev_pa_per_minute: 20.0,
        },
    )?;
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes)?;
    let mut replay = Replay::new(checked_archive(&bytes)?)?;
    let mut snapshot = Vec::with_capacity(COUNT);
    let mut window = Vec::with_capacity(COUNT);
    let start = Instant::now();
    for i in 0..COUNT {
        replay.advance_to(i as i64 * STEP)?;
        snapshot.push(estimator.estimate(&replay, EstimationMethod::Snapshot)?);
        window.push(estimator.estimate(
            &replay, EstimationMethod::Window { lookback_ms: 1_200_000 },
        )?);
    }
    let elapsed_ns = start.elapsed().as_nanos() as u64;
    println!("{}", json!({
        "protocol_sha256": seal,
        "input_sha256": Fingerprint::from_bytes(&bytes),
        "elapsed_ns": elapsed_ns,
        "snapshot": snapshot, "window": window
    }));
    Ok(())
}
