//! Produce the two separate synthetic archives and verify cold replay of the observation journal.

use std::{error::Error, fs, io, path::PathBuf};

use gazflow_study::measurement_replay::{
    Archive, CivilClock, CivilTimestamp, OffsetChange, Replay, SyntheticOptions, generate,
};

fn main() -> Result<(), Box<dyn Error>> {
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "usage: replay_d01 <nouveau-dossier>",
            )
        })?;
    fs::create_dir(&output)?;
    let mut scenario = generate(SyntheticOptions {
        // 25 octobre 2025 à 00:00 UTC, puis 48 h physiques de mesures.
        start_utc_ms: 1_761_350_400_000,
        step_ms: 3_600_000,
        samples: 49,
        seed: 912,
        noise_stddev_pa: 40.0,
        bias_pa: 900.0,
        disturbed_delivery: true,
        mask_all_pressures: false,
    })?;
    let transition = 1_761_440_400_000;
    scenario.observations.civil_clock = Some(CivilClock {
        name: "Europe/Paris, transition déclarée le 26 octobre 2025".into(),
        initial_offset_minutes: 120,
        transitions: vec![OffsetChange {
            utc_ms: transition,
            offset_minutes: 60,
        }],
    });
    for event in &mut scenario.observations.events {
        let offset = match event.measured_utc_ms {
            time if time == transition - 3_600_000 => 120,
            time if time == transition => 60,
            _ => continue,
        };
        event.civil = Some(CivilTimestamp {
            local: "2025-10-26T02:00:00.000".into(),
            offset_minutes: offset,
        });
    }
    let observations = serde_json::to_vec_pretty(&scenario.observations)?;
    let truth = serde_json::to_vec_pretty(&scenario.truth)?;
    fs::write(output.join("observations.json"), &observations)?;
    fs::write(output.join("truth.json"), truth)?;

    let archive = Archive::from_json(&observations)?;
    let mut continuous = Replay::new(archive.clone())?;
    continuous.advance_to(archive.window_start_utc_ms + 86_400_000)?;
    let checkpoint = continuous.checkpoint();
    let mut resumed = Replay::resume(archive.clone(), checkpoint.clone())?;
    continuous.advance_to(archive.replay_end_utc_ms)?;
    resumed.advance_to(archive.replay_end_utc_ms)?;
    if continuous.journal() != resumed.journal() {
        return Err(io::Error::other("journal différent après reprise").into());
    }
    fs::write(
        output.join("arrivals.json"),
        serde_json::to_vec_pretty(resumed.journal())?,
    )?;
    fs::write(
        output.join("checkpoint.json"),
        serde_json::to_vec_pretty(&checkpoint)?,
    )?;
    Ok(())
}
