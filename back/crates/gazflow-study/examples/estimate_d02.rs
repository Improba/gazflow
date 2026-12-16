//! Independent D01 generation, D02 estimation without withheld truth and a separate evaluator.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::{fs, io, time::Instant};

use gazflow_study::measurement_replay::{
    Archive, Replay, SyntheticOptions, TruthArchive, generate,
};
use gazflow_study::state_estimation::{
    Estimate, EstimationMethod, EstimationOptions, Estimator, Issue, PipeModel, PressureGauge,
};
use serde::{Deserialize, Serialize};

const MINUTE: i64 = 60_000;
const CALIBRATION_MINUTES: i64 = 120;
const RESTART_MINUTE: i64 = 2160;
const MINUTES: i64 = 4320;
const WINDOW: EstimationMethod = EstimationMethod::Window {
    lookback_ms: 240_000,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn prepare(output: &Path) -> Result<()> {
    let mut scenario = generate(SyntheticOptions {
        start_utc_ms: 0,
        step_ms: MINUTE as u32,
        samples: MINUTES as u32,
        seed: 912,
        noise_stddev_pa: 40.0,
        bias_pa: 900.0,
        disturbed_delivery: true,
        mask_all_pressures: false,
    })?;
    scenario.observations.events.retain(|event| {
        let minute = event.measured_utc_ms / MINUTE;
        match event.sensor.as_str() {
            "demand" => ![2300, 2301].contains(&minute),
            _ => !(1800..1806).contains(&minute),
        }
    });
    scenario.observations.validate()?;
    fs::create_dir(output)?;
    fs::write(
        output.join("observations.json"),
        serde_json::to_vec(&scenario.observations)?,
    )?;
    fs::write(
        output.join("truth.json"),
        serde_json::to_vec(&scenario.truth)?,
    )?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Frame {
    snapshot: Estimate,
    window: Estimate,
    snapshot_ns: u64,
    window_ns: u64,
    persistence_pa: Option<f64>,
}

#[derive(Serialize, Deserialize)]
struct Run {
    restart_verified: bool,
    gauge_calibration: BTreeMap<String, gazflow_study::state_estimation::GaugeCalibration>,
    frames: Vec<Frame>,
}

fn estimate(input: &Path, output: &Path) -> Result<()> {
    let archive = Archive::from_json(&fs::read(input)?)?;
    ensure(
        !archive
            .events
            .iter()
            .any(|event| event.sensor == "hidden-pressure"),
        "outlet appeared among observations",
    )?;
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
    let options = EstimationOptions {
        max_pressure_age_ms: 120_000,
        max_pressure_half_width_pa: 1_000.0,
        pressure_process_stddev_pa_per_minute: 20.0,
    };
    let mut replay = Replay::new(archive.clone())?;
    let first = CALIBRATION_MINUTES * MINUTE;
    replay.advance_to(first)?;
    let calibration = Estimator::calibrate(&model, &replay, 0..first)?;
    let gauge_calibration = calibration.gauges.clone();
    let estimator = Estimator::new(model, options, Some(calibration))?;
    let mut frames = Vec::new();
    let mut restarted = None;
    let mut persistence_pa = None;
    for minute in CALIBRATION_MINUTES..MINUTES {
        let at = minute * MINUTE;
        replay.advance_to(at)?;
        let time = Instant::now();
        let snapshot = estimator.estimate(&replay, EstimationMethod::Snapshot)?;
        let snapshot_ns = time.elapsed().as_nanos().try_into()?;
        let time = Instant::now();
        let window = estimator.estimate(&replay, WINDOW)?;
        let window_ns = time.elapsed().as_nanos().try_into()?;
        if minute == RESTART_MINUTE {
            let checkpoint = serde_json::from_slice(&serde_json::to_vec(&replay.checkpoint())?)?;
            restarted = Some(Replay::resume(archive.clone(), checkpoint)?);
        }
        if let Some(restarted) = &mut restarted {
            restarted.advance_to(at)?;
            ensure(
                snapshot == estimator.estimate(restarted, EstimationMethod::Snapshot)?
                    && window == estimator.estimate(restarted, WINDOW)?,
                "states differ after restart",
            )?;
        }
        let current = snapshot.outlet.map(|outlet| outlet.value);
        frames.push(Frame {
            snapshot,
            window,
            snapshot_ns,
            window_ns,
            persistence_pa,
        });
        if current.is_some() {
            // Every numeric snapshot remains eligible for the baseline, including flagged values.
            persistence_pa = current;
        }
    }
    let restart_verified = restarted.is_some_and(|restart| restart.journal() == replay.journal());
    ensure(restart_verified, "different journal after restart")?;
    let file = fs::File::create_new(output)?;
    serde_json::to_writer(
        file,
        &Run {
            restart_verified,
            gauge_calibration,
            frames,
        },
    )?;
    Ok(())
}

fn ensure(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::other(message).into())
    }
}

#[derive(Default)]
struct Scores {
    errors: Vec<f64>,
    signed_sum: f64,
    squares: f64,
    covered: usize,
    widths: Vec<f64>,
    times_ns: Vec<u64>,
    unobservable: usize,
    flagged: usize,
    flags: BTreeMap<Issue, usize>,
}

impl Scores {
    fn add(&mut self, state: &Estimate, elapsed_ns: u64, truth: f64) {
        self.times_ns.push(elapsed_ns);
        for issue in &state.issues {
            *self.flags.entry(*issue).or_default() += 1;
        }
        if let Some(outlet) = state.outlet {
            let difference = outlet.value - truth;
            self.errors.push(difference.abs());
            self.signed_sum += difference;
            self.squares += difference.powi(2);
            self.widths.push(outlet.nominal_95_half_width);
            self.covered += usize::from(difference.abs() <= outlet.nominal_95_half_width);
            self.flagged += usize::from(!state.issues.is_empty());
        } else {
            self.unobservable += 1;
        }
    }

    fn summary(&mut self) -> serde_json::Value {
        let n = self.errors.len() as f64;
        self.errors.sort_unstable_by(f64::total_cmp);
        self.widths.sort_unstable_by(f64::total_cmp);
        self.times_ns.sort_unstable();
        serde_json::json!({
            "outlet_estimated": self.errors.len(), "outlet_unobservable": self.unobservable,
            "outlet_estimated_with_flags": self.flagged, "issue_counts": self.flags,
            "bias_pa": self.signed_sum / n, "mae_pa": self.errors.iter().sum::<f64>() / n,
            "rmse_pa": (self.squares / n).sqrt(), "p95_abs_error_pa": self.errors[rank95(self.errors.len())],
            "max_abs_error_pa": self.errors.last(), "interval_coverage": self.covered as f64 / n,
            "p95_interval_half_width_pa": self.widths[rank95(self.widths.len())],
            "p50_compute_us": self.times_ns[self.times_ns.len() / 2] as f64 / 1000.0,
            "p95_compute_us": self.times_ns[rank95(self.times_ns.len())] as f64 / 1000.0,
        })
    }
}

fn rank95(len: usize) -> usize {
    (95 * len).div_ceil(100) - 1
}

fn score(estimates: &Path, truth: &Path) -> Result<()> {
    let run: Run = serde_json::from_slice(&fs::read(estimates)?)?;
    let truth: TruthArchive = serde_json::from_slice(&fs::read(truth)?)?;
    let count = usize::try_from(MINUTES - CALIBRATION_MINUTES)?;
    ensure(
        run.restart_verified && run.frames.len() == count && truth.points.len() == MINUTES as usize,
        "incomplete analytical run",
    )?;
    let mut snapshot = Scores::default();
    let mut window = Scores::default();
    let mut paired = [0.0; 3];
    let mut paired_count = 0;
    let mut missed_bias = 0;
    for (index, frame) in run.frames.iter().enumerate() {
        let minute = CALIBRATION_MINUTES + i64::try_from(index)?;
        let point = &truth.points[minute as usize];
        ensure(
            frame.snapshot.utc_ms == point.utc_ms && frame.window.utc_ms == point.utc_ms,
            "misaligned analytical reference",
        )?;
        let outlet = point.hidden_outlet_pa_abs;
        snapshot.add(&frame.snapshot, frame.snapshot_ns, outlet);
        window.add(&frame.window, frame.window_ns, outlet);
        if let (Some(a), Some(b), Some(previous)) = (
            frame.snapshot.outlet,
            frame.window.outlet,
            frame.persistence_pa,
        ) {
            paired_count += 1;
            for (sum, prediction) in paired.iter_mut().zip([a.value, b.value, previous]) {
                *sum += (prediction - outlet).abs();
            }
        }
        if (1800..1806).contains(&minute) {
            ensure(
                frame.snapshot.outlet.is_none(),
                "snapshot published during pressure loss",
            )?;
            let window = &frame.window;
            let expected = minute < 1802;
            ensure(
                window.outlet.is_some() == expected,
                "incorrect pressure loss coverage",
            )?;
            if expected {
                ensure(
                    window.issues.contains(&Issue::HistoricalPressure),
                    "stale pressure was not labelled",
                )?;
            }
        }
        if [2300, 2301].contains(&minute) {
            ensure(
                frame.snapshot.outlet.is_none() && frame.window.outlet.is_none(),
                "pressure inferred without flow",
            )?;
        } else if truth
            .bias
            .as_ref()
            .is_some_and(|bias| point.utc_ms >= bias.from_utc_ms)
            && (!frame.snapshot.issues.contains(&Issue::PressureConflict)
                || !frame.window.issues.contains(&Issue::PressureConflict))
        {
            missed_bias += 1;
        }
    }
    ensure(
        paired_count == count - 9,
        "different observed interval coverage",
    )?;
    let snapshot_summary = snapshot.summary();
    let window_summary = window.summary();
    let metrics = serde_json::json!({
        "evidence": "analytical_d01_quasi_steady_pipe", "restart_verified": run.restart_verified,
        "gauge_calibration": run.gauge_calibration, "paired_samples": paired_count,
        "paired_mae_pa": {"snapshot": paired[0]/paired_count as f64, "window": paired[1]/paired_count as f64,
                          "hold_last_snapshot": paired[2]/paired_count as f64},
        "bias_flags_missed": missed_bias, "snapshot": snapshot_summary, "window": window_summary,
    });
    println!("{}", serde_json::to_string_pretty(&metrics)?);
    ensure(
        paired[0] < paired[2] && paired[1] < paired[2],
        "paired MAE did not beat persistence",
    )?;
    ensure(
        *snapshot.errors.last().expect("observed snapshot") <= 175.0,
        "snapshot max absolute error above 175 Pa",
    )?;
    ensure(
        *window.errors.last().expect("observed window") <= 300.0,
        "window max absolute error above 300 Pa",
    )?;
    ensure(
        snapshot.covered as f64 / snapshot.errors.len() as f64 >= 0.90
            && window.covered as f64 / window.errors.len() as f64 >= 0.90,
        "interval coverage below 90 percent",
    )?;
    ensure(missed_bias == 0, "missed injected pressure discordance")?;
    Ok(())
}

fn main() -> Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [command, output] if command == "prepare" => prepare(Path::new(output)),
        [command, observations, output] if command == "estimate" => estimate(Path::new(observations), Path::new(output)),
        [command, estimates, truth] if command == "score" => score(Path::new(estimates), Path::new(truth)),
        _ => Err(io::Error::other("usage: estimate_d02 prepare <out> | estimate <observations> <estimates> | score <estimates> <truth>").into()),
    }
}
