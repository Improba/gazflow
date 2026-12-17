//! Bridge between the isolated D07 adapters and the unchanged D01 replay API.

use std::{collections::BTreeMap, error::Error, io, io::Read, process::ExitCode};

use gazflow_study::measurement_replay::{Archive, Arrival, Gap, Reading, Replay};
use serde::Serialize;
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn snapshot(replay: &Replay, archive: &Archive) -> Result<Value> {
    let range = archive.window_start_utc_ms..archive.window_end_utc_ms;
    let mut latest = BTreeMap::new();
    let mut readings = BTreeMap::new();
    let mut gaps = BTreeMap::new();
    for sensor in &archive.sensors {
        let id = sensor.id.as_str();
        latest.insert(id, replay.latest(id));
        readings.insert(id, replay.readings(id, range.clone())?.collect::<Vec<_>>());
        gaps.insert(id, replay.gaps(id, range.clone())?);
    }
    Ok(serde_json::to_value(Snapshot {
        utc_ms: replay.now_utc_ms(),
        latest,
        readings,
        gaps,
        arrivals: replay.journal(),
    })?)
}

#[derive(Serialize)]
struct Snapshot<'a> {
    utc_ms: i64,
    latest: BTreeMap<&'a str, Option<&'a Reading>>,
    readings: BTreeMap<&'a str, Vec<&'a Reading>>,
    gaps: BTreeMap<&'a str, Option<Vec<Gap>>>,
    arrivals: &'a [Arrival],
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [decision] = args.as_slice() else {
        return Err(io::Error::other("usage : replay_d07 <utc-decision-ms> < archive.json").into());
    };
    let decision: i64 = decision.parse()?;
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    let archive = Archive::from_json(&bytes)?;
    if !(archive.window_start_utc_ms..=archive.replay_end_utc_ms).contains(&decision) {
        return Err(io::Error::other("décision hors fenêtre du rejeu").into());
    }
    let canonical_units: BTreeMap<_, _> = archive
        .sensors
        .iter()
        .map(|sensor| (sensor.id.as_str(), sensor.unit.canonical()))
        .collect();
    let mut continuous = Replay::new(archive.clone())?;
    continuous.advance_to(decision)?;
    let decision_report = snapshot(&continuous, &archive)?;
    let checkpoint = continuous.checkpoint();
    let mut resumed = Replay::resume(archive.clone(), checkpoint.clone())?;
    if snapshot(&resumed, &archive)? != decision_report {
        return Err(io::Error::other("préfixe D01 différent après reprise").into());
    }
    continuous.advance_to(archive.replay_end_utc_ms)?;
    resumed.advance_to(archive.replay_end_utc_ms)?;
    let final_report = snapshot(&resumed, &archive)?;
    if snapshot(&continuous, &archive)? != final_report {
        return Err(io::Error::other("résultat D01 différent après reprise").into());
    }
    serde_json::to_writer(
        io::stdout().lock(),
        &json!({
            "schema_version": "gazflow-d07-replay/v1",
            "canonical_units": canonical_units,
            "continuous_equals_resumed": true,
            "checkpoint": checkpoint,
            "decision": decision_report,
            "final": final_report,
        }),
    )?;
    Ok(())
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
