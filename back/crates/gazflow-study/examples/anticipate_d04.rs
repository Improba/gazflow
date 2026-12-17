//! Offline D04 replay. Reads observations only, and publishes one immutable report per cycle.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use gazflow_core::result::Fingerprint;
use gazflow_study::anticipation::{
    Anticipation, CyclePolicy, CycleReport, DemandVariant, PipeForecast, cycle_due,
};
use gazflow_study::measurement_replay::{Archive, Replay};
use gazflow_study::state_estimation::{
    EstimationMethod, EstimationOptions, Estimator, PipeModel, PressureGauge,
};
use serde::{Deserialize, Serialize};

const PROTOCOL: &str = include_str!("../../../../docs/testing/anticipation-d04-protocole.json");
const MINUTE: i64 = 60_000;
const CALIBRATION_END: i64 = 120 * MINUTE;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct Protocol {
    cycle: Case,
}

#[derive(Deserialize)]
struct Case {
    start_utc_ms: i64,
    end_utc_ms: i64,
    cadence_ms: i64,
    max_state_age_ms: u64,
    max_catch_up_age_ms: u64,
    max_cycle_wall_ms: u64,
    max_nominal_input_pressure_half_width_pa: f64,
    horizons_minutes: Vec<u16>,
    variants: BTreeMap<String, f64>,
    minimum_outlet_pressure_pa_abs: f64,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    protocol_sha256: Fingerprint,
    observations_sha256: Fingerprint,
    budget_ms: u64,
}

fn file_at(directory: &Path, instant: i64) -> PathBuf {
    directory.join("cycles").join(format!("{instant:016}.json"))
}

// A reader sees either the whole report and checkpoint or no commit. An already committed
// instant cannot be overwritten, including when two processes race or a retry is started.
fn publish(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("journal sans répertoire parent"))?;
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_nanos();
    let temporary = parent.join(format!(".tmp-{}-{nonce}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| -> Result<()> {
        serde_json::to_writer(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        fs::hard_link(&temporary, path)?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    fs::remove_file(temporary)?;
    result
}

fn resume(directory: &Path, archive: &Archive, case: &Case) -> Result<(i64, Replay)> {
    let mut reports = fs::read_dir(directory.join("cycles"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()?;
    reports.retain(|path| {
        path.extension()
            .is_some_and(|extension| extension == "json")
    });
    reports.sort();
    let mut next = case.start_utc_ms;
    let mut latest = None;
    for path in reports {
        let report: CycleReport = serde_json::from_reader(File::open(&path)?)?;
        if report.schema_version != "gazflow-anticipation/v1"
            || report.issued_utc_ms != next
            || path != file_at(directory, next)
            || next > case.end_utc_ms
        {
            return Err(io::Error::other("journal non contigu ou incompatible").into());
        }
        next += case.cadence_ms;
        latest = Some(report);
    }
    let replay = match latest {
        None => Replay::new(archive.clone())?,
        Some(report) => {
            let replay = Replay::resume(archive.clone(), report.checkpoint)?;
            if replay.now_utc_ms() != report.issued_utc_ms {
                return Err(io::Error::other("checkpoint et rapport incompatibles").into());
            }
            replay
        }
    };
    Ok((next, replay))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [observations, output, until, options @ ..] = args.as_slice() else {
        return Err(io::Error::other(
            "anticipate_d04 OBSERVATIONS JOURNAL FIN_UTC_MS [REPRISE_UTC_MS] [--budget-ms=N]",
        )
        .into());
    };
    let (restart, budget_override) = match options {
        [] => (None, None),
        [flag] if flag.starts_with("--budget-ms=") => {
            (None, Some(flag.trim_start_matches("--budget-ms=").parse()?))
        }
        [instant] => (Some(instant.parse::<i64>()?), None),
        _ => return Err(io::Error::other("arguments de rejeu invalides").into()),
    };
    let until = until.parse::<i64>()?;
    let case = serde_json::from_str::<Protocol>(PROTOCOL)?.cycle;
    if !(case.start_utc_ms..=case.end_utc_ms).contains(&until)
        || restart.is_some_and(|at| !(case.start_utc_ms..=until).contains(&at))
    {
        return Err(io::Error::other("fin ou reprise hors campagne").into());
    }
    let started = Instant::now();
    let bytes = fs::read(observations)?;
    let archive = Archive::from_json(&bytes)?;
    if archive
        .events
        .iter()
        .any(|event| event.sensor == "hidden-pressure")
    {
        return Err(io::Error::other("vérité hydraulique présente dans les entrées").into());
    }
    let budget_ms = budget_override.unwrap_or(case.max_cycle_wall_ms);
    let identity = Identity {
        protocol_sha256: Fingerprint::from_bytes(PROTOCOL.as_bytes()),
        observations_sha256: Fingerprint::from_bytes(&bytes),
        budget_ms,
    };
    let directory = Path::new(output);
    fs::create_dir_all(directory.join("cycles"))?;
    let identity_path = directory.join("manifest.json");
    if !identity_path.exists() {
        publish(&identity_path, &identity)?;
    }
    if identity != serde_json::from_reader(File::open(identity_path)?)? {
        return Err(
            io::Error::other("protocole ou observations différents du journal existant").into(),
        );
    }
    let (next, mut replay) = resume(directory, &archive, &case)?;
    let restored_utc_ms = replay.now_utc_ms();
    let model = PipeModel {
        pressure_drop_coefficient: 220_000_000.0,
        flow_sensor: "demand".into(),
        reference_pressure: "inlet-pressure".into(),
        gauges: vec![
            PressureGauge {
                sensor: "inlet-pressure".into(),
                fraction: 0.0,
                noise_floor_pa: 20.0,
            },
            PressureGauge {
                sensor: "middle-pressure".into(),
                fraction: 0.5,
                noise_floor_pa: 50.0,
            },
        ],
    };
    let mut calibration_replay = Replay::new(archive)?;
    calibration_replay.advance_to(CALIBRATION_END)?;
    let calibration = Estimator::calibrate(&model, &calibration_replay, 0..CALIBRATION_END)?;
    let forecast = PipeForecast {
        pressure_floor_pa_abs: case.minimum_outlet_pressure_pa_abs,
        horizons_minutes: case.horizons_minutes,
        variants: case
            .variants
            .into_iter()
            .map(|(id, multiplier)| DemandVariant { id, multiplier })
            .collect(),
    };
    let estimation = EstimationOptions {
        max_pressure_age_ms: 120_000,
        max_pressure_half_width_pa: case.max_nominal_input_pressure_half_width_pa,
        pressure_process_stddev_pa_per_minute: 20.0,
    };
    let policy = CyclePolicy {
        cadence_ms: case.cadence_ms,
        max_catch_up_age_ms: case.max_catch_up_age_ms,
        max_state_age_ms: case.max_state_age_ms,
        budget: Duration::from_millis(budget_ms),
    };
    let anticipation = Anticipation::new(
        forecast,
        policy,
        model,
        estimation,
        Some(calibration),
        EstimationMethod::Window {
            lookback_ms: 240_000,
        },
    )?;
    let network_path = directory.join("planning-network.json");
    if !network_path.exists() {
        publish(&network_path, anticipation.planning_network())?;
    }
    if serde_json::to_value(anticipation.planning_network())?
        != serde_json::from_reader::<_, serde_json::Value>(File::open(&network_path)?)?
    {
        return Err(
            io::Error::other("réseau de planification différent du journal existant").into(),
        );
    }
    let startup_ms = started.elapsed().as_secs_f64() * 1_000.0;
    let mut published = 0;
    let mut publication_elapsed_ms_max: f64 = 0.0;
    let mut cycle_wall_ms_max: f64 = 0.0;
    for (issued, _) in cycle_due(next, until, policy)? {
        let cycle_wall = Instant::now();
        let processed_at = restart.map_or(issued, |resume| issued.max(resume));
        let report = anticipation.run_cycle(&mut replay, issued, processed_at)?;
        let publication = Instant::now();
        publish(&file_at(directory, issued), &report)?;
        publication_elapsed_ms_max =
            publication_elapsed_ms_max.max(publication.elapsed().as_secs_f64() * 1_000.0);
        cycle_wall_ms_max = cycle_wall_ms_max.max(cycle_wall.elapsed().as_secs_f64() * 1_000.0);
        published += 1;
    }
    println!(
        "{}",
        serde_json::json!({
            "restored_utc_ms": restored_utc_ms,
            "startup_ms": startup_ms,
            "elapsed_ms": started.elapsed().as_secs_f64() * 1_000.0,
            "published": published,
            "publication_elapsed_ms_max": publication_elapsed_ms_max,
            "cycle_wall_ms_max": cycle_wall_ms_max
        })
    );
    Ok(())
}
