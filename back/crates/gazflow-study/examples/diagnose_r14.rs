//! Offline R14 comparison. Accept only synthetic archives with independent inventory.
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};

use gazflow_core::result::Fingerprint;
use gazflow_study::incidents::{Assessment, Frame, Thresholds};
use gazflow_study::incidents_r14::IndependentInventoryDetector;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    schema_version: String,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    id: String,
    frames: Vec<Frame>,
}

#[derive(Serialize)]
struct Diagnoses {
    schema_version: &'static str,
    observations_sha256: Fingerprint,
    thresholds_sha256: Fingerprint,
    runs: Vec<Replay>,
}

#[derive(Serialize)]
struct Replay {
    id: String,
    assessments: Vec<Assessment>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [observations, thresholds] = args.as_slice() else {
        return Err("diagnose_r14 OBSERVATIONS_INDEPENDANTES SEUILS".into());
    };
    let source = fs::read(observations)?;
    let frozen = fs::read(thresholds)?;
    let archive: Archive = serde_json::from_slice(&source)?;
    let policy: Thresholds = serde_json::from_slice(&frozen)?;
    if archive.schema_version != "gazflow-r14-independent-inventory/v1" || archive.runs.is_empty() {
        return Err("archive synthétique à inventaires indépendants requise".into());
    }
    let mut ids = BTreeSet::new();
    let mut runs = Vec::new();
    for run in archive.runs {
        if run.id.trim().is_empty() || !ids.insert(run.id.clone()) || run.frames.is_empty() {
            return Err("rejeu R14 vide ou dupliqué".into());
        }
        let mut detector = IndependentInventoryDetector::new(policy)?;
        let assessments = run
            .frames
            .iter()
            .map(|frame| detector.observe(frame))
            .collect::<Result<Vec<_>, _>>()?;
        runs.push(Replay {
            id: run.id,
            assessments,
        });
    }
    let mut output = io::stdout().lock();
    serde_json::to_writer(
        &mut output,
        &Diagnoses {
            schema_version: "gazflow-r14-independent-diagnoses/v1",
            observations_sha256: Fingerprint::from_bytes(&source),
            thresholds_sha256: Fingerprint::from_bytes(&frozen),
            runs,
        },
    )?;
    output.write_all(b"\n")?;
    Ok(())
}
