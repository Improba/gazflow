//! Run the independent D05 bench replay or project causal nominal references from D04.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use gazflow_core::result::Fingerprint;
use gazflow_study::anticipation::CycleReport;
use gazflow_study::incidents::{Assessment, CycleEvidence, Detector, Frame, Thresholds};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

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

#[derive(Serialize)]
struct Projection {
    target_utc_ms: i64,
    cycle: Option<CycleEvidence>,
}

fn diagnose(observations: &Path, thresholds: &Path) -> Result<Diagnoses> {
    let source = fs::read(observations)?;
    let frozen = fs::read(thresholds)?;
    let archive: Archive = serde_json::from_slice(&source)?;
    let policy: Thresholds = serde_json::from_slice(&frozen)?;
    if archive.schema_version != "gazflow-incidents-observations/v1" || archive.runs.is_empty() {
        return Err(io::Error::other("archive synthétique D05 invalide").into());
    }
    let mut ids = BTreeSet::new();
    let mut runs = Vec::new();
    for run in archive.runs {
        if run.id.trim().is_empty() || !ids.insert(run.id.clone()) || run.frames.is_empty() {
            return Err(io::Error::other("rejeu D05 vide ou dupliqué").into());
        }
        let mut detector = Detector::new(policy)?;
        let assessments = run
            .frames
            .iter()
            .map(|frame| detector.observe(frame))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        runs.push(Replay {
            id: run.id,
            assessments,
        });
    }
    Ok(Diagnoses {
        schema_version: "gazflow-incidents-diagnoses/v1",
        observations_sha256: Fingerprint::from_bytes(&source),
        thresholds_sha256: Fingerprint::from_bytes(&frozen),
        runs,
    })
}

fn project(directory: &Path, variant: &str, advance_ms: i64) -> Result<Vec<Projection>> {
    if advance_ms <= 0 || variant.is_empty() {
        return Err(io::Error::other("variante et décalage positif requis").into());
    }
    let mut projections = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let report: CycleReport = serde_json::from_reader(fs::File::open(path)?)?;
        let target_utc_ms = report
            .issued_utc_ms
            .checked_add(advance_ms)
            .ok_or_else(|| io::Error::other("décalage hors horloge"))?;
        projections.push(Projection {
            target_utc_ms,
            cycle: CycleEvidence::from_report(&report, variant, target_utc_ms),
        });
    }
    projections.sort_by_key(|projection| projection.target_utc_ms);
    if projections.is_empty()
        || projections
            .windows(2)
            .any(|pair| pair[0].target_utc_ms == pair[1].target_utc_ms)
    {
        return Err(io::Error::other("journal D04 vide ou dupliqué").into());
    }
    Ok(projections)
}

fn emit(value: &impl Serialize) -> Result<()> {
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, value)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, observations, thresholds] if command == "replay" => {
            emit(&diagnose(Path::new(observations), Path::new(thresholds))?)
        }
        [command, directory, variant, advance] if command == "project-cycles" => {
            emit(&project(Path::new(directory), variant, advance.parse()?)?)
        }
        _ => Err(io::Error::other(
            "diagnose_d05 replay OBSERVATIONS SEUILS | project-cycles CYCLES_D04 VARIANTE DECALAGE_MS"
        ).into()),
    }
}
