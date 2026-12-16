//! Replay H2-SimNet observations without loading the reserved clean trajectory.
use std::{error::Error, fs};

use gazflow_study::measurement_replay::{Archive, Provenance, Quality, Replay, Unit};
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("observations.json required")?;
    let bytes = fs::read(path)?;
    let source = Archive::from_json(&bytes)?;
    let start = source.window_start_utc_ms;
    let end = source.window_end_utc_ms;
    let channels = (1..=12)
        .filter(|i| *i != 2)
        .map(|i| format!("PS{i}"))
        .chain((1..=3).map(|i| format!("MFS{i}")))
        .collect::<Vec<_>>();
    if start != 5_000_000
        || end != 20_000_000
        || end != source.replay_end_utc_ms
        || source.sensors.len() != channels.len()
        || source.events.len() != 15_000 * channels.len()
    {
        return Err("unanticipated SimNet evaluation coverage".into());
    }
    for sensor in &source.sensors {
        let expected = if sensor.id.starts_with("PS") {
            Unit::PaAbs
        } else {
            Unit::KgS
        };
        if !channels.contains(&sensor.id)
            || expected != sensor.unit
            || !matches!(&sensor.provenance, Provenance::OpenSimulation {reference, license}
                if reference == "https://doi.org/10.5281/zenodo.17871393" && license == "CC BY 4.0")
        {
            return Err("reserved or unknown channel, unit or source".into());
        }
    }
    let mut continuous = Replay::new(source)?;
    let mid = start.midpoint(end);
    continuous.advance_to(mid)?;
    let checkpoint = serde_json::to_vec(&continuous.checkpoint())?;
    let mut restarted = Replay::resume(
        Archive::from_json(&bytes)?,
        serde_json::from_slice(&checkpoint)?,
    )?;
    if continuous.journal() != restarted.journal()
        || restarted.journal().len() != 7_501 * channels.len()
    {
        return Err("incomplete or different prefix".into());
    }
    continuous.advance_to(end)?;
    restarted.advance_to(end)?;
    if continuous.journal() != restarted.journal()
        || restarted.journal().len() != 15_000 * channels.len()
    {
        return Err("different arrival sequence after restart".into());
    }
    let mut count = 0;
    for id in &channels {
        if restarted
            .gaps(id, start..end)?
            .is_none_or(|gaps| !gaps.is_empty())
        {
            return Err("missing cadence or measurements".into());
        }
        let baseline = continuous.readings(id, start..end)?;
        if !baseline.eq(restarted.readings(id, start..end)?) {
            return Err("different reconstructed observations".into());
        }
        let mut next = start;
        for r in restarted.readings(id, start..end)? {
            if r.measured_utc_ms != next
                || r.received_utc_ms != next
                || r.revision != 1
                || r.quality != Quality::Good
                || r.value.is_none()
                || r.uncertainty_stddev <= 0.0
            {
                return Err("invalid measurement or time grid".into());
            }
            next += 1000;
            count += 1;
        }
        if next != end {
            return Err("incomplete measurement range".into());
        }
    }
    println!(
        "{}",
        json!({"channels":channels, "values":count, "resumed_at_ms":mid,
        "clock_end_ms":end,"checkpoint":serde_json::from_slice::<serde_json::Value>(&checkpoint)?,
        "replay_match":true, "physical_validation":"not_assessed"})
    );
    Ok(())
}
