//! R12 synthetic fallback through the public replay, estimation and anticipation APIs.

use std::{
    f64::consts::TAU,
    time::{Duration, Instant},
};

use gazflow_study::anticipation::{
    Anticipation, Confidence, CyclePolicy, CycleReport, DemandVariant, Freshness, PipeForecast,
    WindowStatus, cycle_due, freshness,
};
use gazflow_study::measurement_replay::{
    Archive, Disposition, Provenance, Replay, SyntheticOptions, TruthArchive, generate,
};
use gazflow_study::state_estimation::{
    Calibration, Estimate, EstimationMethod, EstimationOptions, Estimator, Issue, PipeModel,
    PressureGauge, Value,
};
use serde::Serialize;

const MIN: i64 = 60_000;
const MINUTES_PER_DAY: i64 = 1_440;
const MINUTES: i64 = 3 * MINUTES_PER_DAY;
const START: i64 = 86_400_000;
const DEFAULT_KEY: FixtureKey = FixtureKey {
    seed: 913,
    phase_minutes: 173,
};

#[derive(Clone, Copy, Serialize, PartialEq)]
struct FixtureKey {
    seed: u64,
    phase_minutes: i64,
}

fn d02_key() -> FixtureKey {
    match std::env::var("GAZFLOW_R12_RESERVE") {
        Err(std::env::VarError::NotPresent) => DEFAULT_KEY,
        Err(error) => panic!("clé de réserve illisible : {error}"),
        Ok(key) => {
            let (seed, phase_minutes) = key.split_once(':').expect("clé attendue graine:phase");
            let seed = seed.parse().expect("graine u64 attendue");
            let phase_minutes = phase_minutes.parse().expect("phase entière attendue");
            assert!((0..MINUTES_PER_DAY).contains(&phase_minutes));
            FixtureKey {
                seed,
                phase_minutes,
            }
        }
    }
}
const CALIBRATION_MINUTE: i64 = 120;
const BIAS_MINUTE: i64 = MINUTES / 2;
const PRESSURE_LOSS: std::ops::Range<i64> = 1_800..1_806;
const FLOW_LOSS: std::ops::Range<i64> = 2_300..2_302;
const METHOD: EstimationMethod = EstimationMethod::Window {
    lookback_ms: 240_000,
};
const FLOOR_PA: f64 = 5_995_000.0;
const LOSS_COEFFICIENT: f64 = 220_000_000.0;

fn at(minute: i64) -> i64 {
    START + minute * MIN
}

// Retain the D01 analytical model and change the synthetic oscillation's phase.
// Add the new noise/bias realization from D01 to the independently shifted truth.
fn fixture(noisy: bool, masked: bool) -> (Archive, TruthArchive) {
    fixture_with_key(noisy, masked, DEFAULT_KEY)
}

fn fixture_with_key(noisy: bool, masked: bool, key: FixtureKey) -> (Archive, TruthArchive) {
    let mut scenario = generate(SyntheticOptions {
        start_utc_ms: START,
        step_ms: MIN as u32,
        samples: MINUTES as u32,
        seed: key.seed,
        noise_stddev_pa: if noisy { 40.0 } else { 0.0 },
        bias_pa: if noisy { 900.0 } else { 0.0 },
        disturbed_delivery: noisy,
        mask_all_pressures: masked,
    })
    .unwrap();
    let original_truth = scenario.truth.points.clone();
    for (minute, truth) in scenario.truth.points.iter_mut().enumerate() {
        let phase = ((minute as i64 + key.phase_minutes) % MINUTES_PER_DAY) as f64 * TAU
            / MINUTES_PER_DAY as f64;
        truth.flow_kg_s = 8.0 + 2.0 * phase.sin();
        truth.inlet_pa_abs = 6_000_000.0 + 40_000.0 * phase.cos();
        let pressure = |fraction: f64| {
            (truth.inlet_pa_abs.powi(2) - LOSS_COEFFICIENT * truth.flow_kg_s.powi(2) * fraction)
                .sqrt()
        };
        truth.midpoint_pa_abs = pressure(0.5);
        truth.hidden_outlet_pa_abs = pressure(1.0);
    }
    scenario
        .observations
        .sensors
        .retain(|sensor| sensor.id != "hidden-pressure");
    let generator = format!(
        "gazflow-r12-periodic-fallback/v1 phase={}",
        key.phase_minutes
    );
    for sensor in &mut scenario.observations.sensors {
        sensor.provenance = Provenance::Synthetic {
            generator: generator.clone(),
            seed: key.seed,
        };
    }
    scenario.truth.generator = generator;
    scenario.observations.source = scenario.truth.generator.clone();
    for event in &mut scenario.observations.events {
        let minute = ((event.measured_utc_ms - START) / MIN) as usize;
        let old = &original_truth[minute];
        let new = &scenario.truth.points[minute];
        if let Some(value) = event.value.as_mut() {
            *value = match event.sensor.as_str() {
                "demand" => new.flow_kg_s,
                "inlet-pressure" => new.inlet_pa_abs + (*value - old.inlet_pa_abs),
                "middle-pressure" => new.midpoint_pa_abs + (*value - old.midpoint_pa_abs),
                other => panic!("capteur inattendu {other}"),
            };
        }
    }
    if noisy {
        scenario.observations.events.retain(|event| {
            let minute = (event.measured_utc_ms - START) / MIN;
            if event.sensor == "demand" {
                !FLOW_LOSS.contains(&minute)
            } else {
                !PRESSURE_LOSS.contains(&minute)
            }
        });
    }
    let bytes = serde_json::to_vec(&scenario.observations).unwrap();
    (Archive::from_json(&bytes).unwrap(), scenario.truth)
}

fn model() -> PipeModel {
    PipeModel {
        pressure_drop_coefficient: LOSS_COEFFICIENT,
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
    }
}

fn options() -> EstimationOptions {
    EstimationOptions {
        max_pressure_age_ms: 120_000,
        max_pressure_half_width_pa: 1_000.0,
        pressure_process_stddev_pa_per_minute: 20.0,
    }
}

fn calibrate(archive: &Archive) -> Calibration {
    let mut replay = Replay::new(archive.clone()).unwrap();
    replay.advance_to(at(CALIBRATION_MINUTE)).unwrap();
    Estimator::calibrate(&model(), &replay, START..at(CALIBRATION_MINUTE)).unwrap()
}

fn restore(archive: &Archive, replay: &Replay) -> Replay {
    let checkpoint = serde_json::to_vec(&replay.checkpoint()).unwrap();
    let checkpoint = serde_json::from_slice(&checkpoint).unwrap();
    Replay::resume(archive.clone(), checkpoint).unwrap()
}

struct Frame {
    snapshot: Estimate,
    window: Estimate,
    persistence: Option<f64>,
    snapshot_us: f64,
    window_us: f64,
}

#[derive(Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Policy {
    Original,
    ConflictGuard,
}

impl Policy {
    fn window(self, estimator: &Estimator, replay: &Replay) -> Estimate {
        match self {
            Self::Original => estimator.estimate(replay, METHOD),
            Self::ConflictGuard => {
                gazflow_study::conflict_window::estimate(estimator, replay, METHOD)
            }
        }
        .unwrap()
    }
}

// This phase only receives the observation archive. Truth is joined by the caller.
fn estimate(archive: &Archive, policy: Policy) -> Vec<Frame> {
    let calibration = calibrate(archive);
    assert_eq!(calibration.gauges["middle-pressure"].samples, 118);
    let estimator = Estimator::new(model(), options(), Some(calibration)).unwrap();
    let mut replay = Replay::new(archive.clone()).unwrap();
    let mut restarted = None;
    let mut persistence = None;
    let mut frames = Vec::new();
    for minute in CALIBRATION_MINUTE..MINUTES {
        let now = at(minute);
        replay.advance_to(now).unwrap();
        let started = Instant::now();
        let snapshot = estimator
            .estimate(&replay, EstimationMethod::Snapshot)
            .unwrap();
        let snapshot_us = started.elapsed().as_secs_f64() * 1e6;
        let started = Instant::now();
        let window = policy.window(&estimator, &replay);
        let window_us = started.elapsed().as_secs_f64() * 1e6;
        if let Some(resumed) = &mut restarted {
            let resumed: &mut Replay = resumed;
            resumed.advance_to(now).unwrap();
            assert_eq!(
                snapshot,
                estimator
                    .estimate(resumed, EstimationMethod::Snapshot)
                    .unwrap()
            );
            assert_eq!(window, policy.window(&estimator, resumed));
        }
        if minute == BIAS_MINUTE {
            restarted = Some(restore(archive, &replay));
        }
        let next_persistence = snapshot
            .outlet
            .map_or(persistence, |value| Some(value.value));
        frames.push(Frame {
            persistence,
            snapshot,
            window,
            snapshot_us,
            window_us,
        });
        persistence = next_persistence;
    }
    let resumed = restarted.unwrap();
    assert_eq!(resumed.checkpoint(), replay.checkpoint());
    assert_eq!(resumed.journal(), replay.journal());
    assert!(
        replay
            .journal()
            .iter()
            .any(|arrival| matches!(arrival.disposition, Disposition::Corrected { .. }))
    );
    assert!(
        replay
            .journal()
            .iter()
            .any(|arrival| matches!(arrival.disposition, Disposition::Duplicate { .. }))
    );
    let gaps = replay
        .gaps(
            "inlet-pressure",
            at(PRESSURE_LOSS.start)..at(PRESSURE_LOSS.end),
        )
        .unwrap()
        .unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].samples, 6);
    frames
}

#[derive(Default)]
struct Scores {
    errors: Vec<f64>,
    half_widths: Vec<f64>,
    covered: usize,
}

#[derive(Debug, Serialize)]
struct Summary {
    samples: usize,
    mae_pa: f64,
    bias_pa: f64,
    max_abs_pa: f64,
    p95_abs_pa: f64,
    coverage: Option<f64>,
    p95_half_width_pa: Option<f64>,
}

fn p95(mut data: Vec<f64>) -> f64 {
    data.sort_by(f64::total_cmp);
    data[(data.len() * 95).div_ceil(100) - 1]
}

impl Scores {
    fn add(&mut self, value: Value, truth: f64) {
        let error = value.value - truth;
        self.errors.push(error);
        self.half_widths.push(value.nominal_95_half_width);
        self.covered += usize::from(error.abs() <= value.nominal_95_half_width);
    }
    fn summary(&self) -> Summary {
        let samples = self.errors.len();
        let abs: Vec<_> = self.errors.iter().map(|error| error.abs()).collect();
        Summary {
            samples,
            mae_pa: abs.iter().sum::<f64>() / samples as f64,
            bias_pa: self.errors.iter().sum::<f64>() / samples as f64,
            max_abs_pa: abs.iter().copied().fold(0.0, f64::max),
            p95_abs_pa: p95(abs),
            coverage: (!self.half_widths.is_empty())
                .then_some(self.covered as f64 / samples as f64),
            p95_half_width_pa: (!self.half_widths.is_empty())
                .then(|| p95(self.half_widths.clone())),
        }
    }
}

#[test]
fn d01_d02_baseline_reproduces_the_original_breach() {
    score_d02(Policy::Original);
}

#[test]
fn d01_d02_score_withheld_hydraulics_and_refuse_unobservable_states() {
    score_d02(Policy::ConflictGuard);
}

fn score_d02(policy: Policy) {
    let key = d02_key();
    let (observations, truth) = fixture_with_key(true, false, key);
    assert!(
        observations
            .events
            .iter()
            .all(|event| event.sensor != "hidden-pressure")
    );
    let frames = estimate(&observations, policy);
    let mut switched = Vec::new();
    let mut snapshot = Scores::default();
    let mut window = Scores::default();
    let mut common = [Scores::default(), Scores::default(), Scores::default()];
    let mut biased = 0;
    let mut worst_window = None;
    for (minute, frame) in (CALIBRATION_MINUTE..MINUTES).zip(&frames) {
        let expected = truth.points[minute as usize].hidden_outlet_pa_abs;
        if frame.window.method == EstimationMethod::Snapshot {
            assert!(frame.snapshot.issues.contains(&Issue::PressureConflict));
            assert_eq!(frame.snapshot.outlet, frame.window.outlet);
            assert_eq!(frame.window.pressure_age_ms, Some(0));
            switched.push(minute);
        }
        if let Some(value) = frame.snapshot.outlet {
            snapshot.add(value, expected);
        }
        if let Some(value) = frame.window.outlet {
            window.add(value, expected);
            let error = value.value - expected;
            if worst_window
                .is_none_or(|(max, ..): (f64, i64, Value, f64, Option<u64>)| error.abs() > max)
            {
                worst_window = Some((
                    error.abs(),
                    minute,
                    value,
                    expected,
                    frame.window.pressure_age_ms,
                ));
            }
        }
        if let (Some(a), Some(b), Some(c)) = (
            frame.snapshot.outlet,
            frame.window.outlet,
            frame.persistence,
        ) {
            common[0].add(a, expected);
            common[1].add(b, expected);
            common[2].errors.push(c - expected);
        }
        if PRESSURE_LOSS.contains(&minute) {
            assert!(frame.snapshot.outlet.is_none());
            assert_eq!(
                frame.window.outlet.is_some(),
                minute < PRESSURE_LOSS.start + 2
            );
            if minute < PRESSURE_LOSS.start + 2 {
                assert!(frame.window.issues.contains(&Issue::HistoricalPressure));
            }
        }
        if FLOW_LOSS.contains(&minute) {
            assert!(frame.snapshot.outlet.is_none() && frame.window.outlet.is_none());
            assert!(frame.window.issues.contains(&Issue::FlowMissing));
        } else if minute >= BIAS_MINUTE {
            assert!(frame.snapshot.issues.contains(&Issue::PressureConflict));
            assert!(frame.window.issues.contains(&Issue::PressureConflict));
            biased += 1;
        }
    }
    let snapshot = snapshot.summary();
    let window = window.summary();
    let common = common.map(|scores| scores.summary());
    let worst = worst_window.unwrap();
    println!(
        "{}",
        serde_json::json!({
            "section": "d02", "fixture": key, "policy": policy, "switched_minutes": switched,
            "snapshot": snapshot, "window": window, "common": common, "bias_flagged": biased,
            "snapshot_gate_passes": snapshot.max_abs_pa <= 175.0,
            "window_gate_passes": window.max_abs_pa <= 300.0,
            "worst_window": {"minute": worst.1, "utc_ms": at(worst.1),
                "issues": frames[(worst.1 - CALIBRATION_MINUTE) as usize].window.issues,
                "estimate_pa": worst.2.value, "truth_pa": worst.3,
                "half_width_pa": worst.2.nominal_95_half_width, "age_ms": worst.4},
            "snapshot_p95_us": p95(frames.iter().map(|frame| frame.snapshot_us).collect()),
            "window_p95_us": p95(frames.iter().map(|frame| frame.window_us).collect())
        })
    );
    assert!(common[0].mae_pa < common[2].mae_pa && common[1].mae_pa < common[2].mae_pa);
    assert!(snapshot.coverage.unwrap() >= 0.9 && window.coverage.unwrap() >= 0.9);
    assert_eq!(
        (snapshot.samples, window.samples, biased),
        (4192, 4194, 2158)
    );

    assert!(common.iter().all(|scores| scores.samples == 4191));
    let (only_flow, _) = fixture(false, true);
    let mut clock = Replay::new(only_flow).unwrap();
    clock.advance_to(at(MINUTES_PER_DAY)).unwrap();
    let result = policy.window(&Estimator::new(model(), options(), None).unwrap(), &clock);
    assert!(result.flow.is_some() && result.inlet.is_none() && result.outlet.is_none());
    assert!(result.issues.contains(&Issue::PressureAnchorMissing));
    assert!(snapshot.max_abs_pa <= 175.0);
    // Retain the negative control on development data. On fresh draws report
    // both verdicts, including any baseline failures, without presuming them.
    if policy == Policy::Original {
        if key == DEFAULT_KEY {
            assert!(window.max_abs_pa > 300.0);
            assert_eq!((worst.1, worst.4), (2304, Some(0)));
        }
        return;
    }
    assert!(
        window.max_abs_pa <= 300.0,
        "critère D02 fenêtre : {:.6} Pa > 300 Pa à la minute {}",
        window.max_abs_pa,
        worst.1
    );
}

fn policy() -> CyclePolicy {
    CyclePolicy {
        cadence_ms: MIN,
        max_catch_up_age_ms: MIN as u64,
        max_state_age_ms: MIN as u64,
        budget: Duration::from_millis(500),
    }
}

fn engine(calibration: Option<Calibration>) -> Anticipation {
    Anticipation::new(
        PipeForecast {
            pressure_floor_pa_abs: FLOOR_PA,
            horizons_minutes: vec![15, 60],
            variants: vec![
                DemandVariant {
                    id: "nominal".into(),
                    multiplier: 1.0,
                },
                DemandVariant {
                    id: "stress".into(),
                    multiplier: 1.4,
                },
            ],
        },
        policy(),
        model(),
        options(),
        calibration,
        METHOD,
    )
    .unwrap()
}

fn run_clean(archive: &Archive) -> Vec<CycleReport> {
    let cycle = engine(Some(calibrate(archive)));
    let mut clock = Replay::new(archive.clone()).unwrap();
    (24..71)
        .map(|hour| {
            let now = at(hour * 60);
            let report = cycle.run_cycle(&mut clock, now, now).unwrap();
            // Check the whole source interval against D01's as-of view and event identity.
            for knot in &report.forecast {
                let source = knot.utc_ms - MINUTES_PER_DAY * MIN;
                assert!(source < now && now < knot.utc_ms);
                for (sensor, event_id, value) in [
                    (
                        "inlet-pressure",
                        &knot.pressure_event_id,
                        knot.pressure_pa_abs,
                    ),
                    ("demand", &knot.withdrawal_event_id, knot.withdrawal_kg_s),
                ] {
                    let reading = clock.reading(sensor, source).unwrap();
                    assert_eq!((&reading.event_id, reading.value), (event_id, Some(value)));
                    assert!(reading.received_utc_ms <= now);
                }
                assert!(knot.latest_received_utc_ms <= now);
                assert!(clock.reading("demand", knot.utc_ms).is_none());
            }
            if hour == 47 {
                clock = restore(archive, &clock);
                assert_eq!(clock.checkpoint(), report.checkpoint);
            }
            report
        })
        .collect()
}

#[test]
fn d04_forecast_across_days_uses_exact_24h_persistence() {
    let (archive, truth) = fixture(false, false);
    let mut clock = Replay::new(archive.clone()).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    for minute in (0..=MINUTES_PER_DAY).step_by(60) {
        clock.advance_to(at(minute)).unwrap();
        let state = estimator
            .estimate(&clock, EstimationMethod::Snapshot)
            .unwrap();
        assert!(
            (state.outlet.unwrap().value - truth.points[minute as usize].hidden_outlet_pa_abs)
                .abs()
                <= 1e-5
        );
    }
    let reports = run_clean(&archive);
    let mut demand_knots = 0;
    let mut hydraulics = Scores::default();
    let mut max_mass_kg = 0.0_f64;
    let mut first_limits = 0;
    let mut stressed_earlier = 0;
    let mut max_ms = 0.0_f64;
    for report in &reports {
        assert_eq!(
            report.forecast_method.as_deref(),
            Some("previous_utc_day_received/v1")
        );
        assert_eq!(report.forecast.len(), 60);
        assert_eq!(report.confidence, Confidence::Eligible);
        assert_eq!(report.pressure_freshness, Freshness::Fresh);
        assert!(report.state_valid_at_processing && !report.budget_exceeded);
        assert_eq!(
            report.valid_through_utc_ms,
            Some(report.issued_utc_ms + MIN)
        );
        assert_eq!(report.windows.len(), 4);
        max_ms = max_ms.max(report.elapsed_ms);
        let start = ((report.issued_utc_ms - START) / MIN) as usize;
        let initial = report.estimate.as_ref().unwrap().outlet.unwrap().value;
        assert!((initial - truth.points[start].hidden_outlet_pa_abs).abs() <= 1000.0);
        for knot in &report.forecast {
            let target = &truth.points[((knot.utc_ms - START) / MIN) as usize];
            assert_eq!(knot.withdrawal_kg_s, target.flow_kg_s);
            assert_eq!(knot.pressure_pa_abs, target.inlet_pa_abs);
            demand_knots += 1;
        }
        for nominal in report
            .windows
            .iter()
            .filter(|window| window.variant == "nominal")
        {
            let stress = report
                .windows
                .iter()
                .find(|window| {
                    window.variant == "stress" && window.end_utc_ms == nominal.end_utc_ms
                })
                .unwrap();
            let onset = |window: &gazflow_study::anticipation::Window| {
                window
                    .first_limit_at_samples
                    .map_or(i64::MAX, |limit| limit.upper_utc_ms)
            };
            assert!(onset(stress) <= onset(nominal));
            stressed_earlier += usize::from(onset(stress) < onset(nominal));
        }
        for window in &report.windows {
            assert_eq!(window.status, WindowStatus::Complete);
            assert!(window.forecast_sha256.is_some());
            for sample in &window.samples {
                max_mass_kg = max_mass_kg.max(sample.balance_error_kg.abs());
            }
            if window.variant == "nominal" && window.end_utc_ms - window.start_utc_ms == 60 * MIN {
                let expected_first = std::iter::once(report.issued_utc_ms)
                    .chain(window.samples.iter().map(|sample| sample.utc_ms))
                    .find(|at| {
                        let i = ((*at - START) / MIN) as usize;
                        truth.points[i].hidden_outlet_pa_abs < FLOOR_PA
                    });
                match (window.first_limit_at_samples, expected_first) {
                    (Some(actual), Some(expected)) => {
                        assert!(actual.upper_utc_ms.abs_diff(expected) <= MIN as u64);
                        first_limits += 1;
                    }
                    (None, None) => {}
                    pair => panic!("franchissement nominal inattendu {pair:?}"),
                }
                for sample in &window.samples {
                    if (sample.utc_ms - START) % MIN == 0 {
                        let i = ((sample.utc_ms - START) / MIN) as usize;
                        hydraulics.errors.push(
                            sample.outlet_pressure_pa_abs - truth.points[i].hidden_outlet_pa_abs,
                        );
                    }
                }
            }
        }
    }
    let hydraulics = hydraulics.summary();
    println!(
        "{}",
        serde_json::json!({
            "section": "d04_periodique", "cycles": reports.len(), "windows": reports.len() * 4,
            "demand_knots_exact": demand_knots, "hydraulics": hydraulics,
            "max_mass_balance_kg": max_mass_kg, "nominal_long_first_limits": first_limits,
        "stress_first_limit_earlier_or_additional": stressed_earlier,
            "max_cycle_ms": max_ms
        })
    );
    assert!(hydraulics.max_abs_pa <= 1000.0 && max_mass_kg <= 0.001);
    assert_eq!(demand_knots, 47 * 60);
    assert!(first_limits > 0 && stressed_earlier > 0);
}

fn assert_refusal(report: &CycleReport, status: WindowStatus) {
    assert_eq!(report.windows.len(), 4);
    assert!(report.forecast.is_empty());
    assert!(
        report.windows.iter().all(|window| {
            window.status == status && window.samples.is_empty() && window.reason.is_some()
        }),
        "refus attendu {status:?} à {}, statuts {:?}",
        (report.issued_utc_ms - START) / MIN,
        report
            .windows
            .iter()
            .map(|window| (window.status, &window.reason))
            .collect::<Vec<_>>()
    );
}

#[test]
fn d04_distinguishes_freshness_refusals_and_preserves_causal_prefix() {
    let (archive, _) = fixture(true, false);
    let cycle = engine(Some(calibrate(&archive)));
    let mut clock = Replay::new(archive).unwrap();

    let now = at(PRESSURE_LOSS.start);
    let degraded = cycle.run_cycle(&mut clock, now, now).unwrap();
    assert_eq!(degraded.pressure_freshness, Freshness::Fresh);
    assert_eq!(degraded.confidence, Confidence::Degraded);
    assert_eq!(degraded.valid_through_utc_ms, Some(now));
    assert_eq!(degraded.estimate.unwrap().pressure_age_ms, Some(MIN as u64));
    let now = at(PRESSURE_LOSS.start) + 1;
    let expired = cycle.run_cycle(&mut clock, now, now).unwrap();
    assert_eq!(
        expired.estimate.as_ref().unwrap().pressure_age_ms,
        Some(60_001)
    );
    assert_eq!(expired.pressure_freshness, Freshness::Expired);
    assert_refusal(&expired, WindowStatus::StateExpired);
    let now = at(PRESSURE_LOSS.end - 1);
    let missing = cycle.run_cycle(&mut clock, now, now).unwrap();
    assert_eq!(missing.pressure_freshness, Freshness::Missing);
    assert_refusal(&missing, WindowStatus::StateUnavailable);
    for now in [at(BIAS_MINUTE), at(FLOW_LOSS.start)] {
        let refused = cycle.run_cycle(&mut clock, now, now).unwrap();
        assert_eq!(refused.pressure_freshness, Freshness::Fresh);
        assert_eq!(refused.confidence, Confidence::Unavailable);
        assert_refusal(&refused, WindowStatus::StateUnavailable);
    }
    assert_eq!(freshness(Some(60_001), 60_000), Freshness::Expired);

    let (no_pressure, _) = fixture(false, true);
    let mut clock = Replay::new(no_pressure).unwrap();
    let now = at(MINUTES_PER_DAY);
    let refused = engine(None).run_cycle(&mut clock, now, now).unwrap();
    assert_eq!(refused.pressure_freshness, Freshness::Missing);
    assert_refusal(&refused, WindowStatus::StateUnavailable);

    let (clean, _) = fixture(false, false);
    let mut modified = clean.clone();
    let get = |sensor: &str, minute| {
        clean
            .events
            .iter()
            .find(|event| event.sensor == sensor && event.measured_utc_ms == at(minute))
            .unwrap()
            .clone()
    };
    let mut late = get("demand", 60);
    late.id.push_str("-late");
    late.revision = 2;
    late.received_utc_ms = now + MIN;
    late.value = late.value.map(|value| value + 0.25);
    let mut future = get("demand", MINUTES_PER_DAY + 15);
    future.id.push_str("-future");
    future.revision = 2;
    future.value = future.value.map(|value| value + 1.0);
    modified.events.extend([late.clone(), future]);
    let cycle = engine(Some(calibrate(&clean)));
    let mut a = Replay::new(clean.clone()).unwrap();
    let mut b = Replay::new(modified.clone()).unwrap();
    let before_a = cycle.run_cycle(&mut a, now, now).unwrap();
    let before_b = cycle.run_cycle(&mut b, now, now).unwrap();
    assert_eq!(before_a.estimate, before_b.estimate);
    assert_eq!(before_a.forecast, before_b.forecast);
    assert_eq!(
        serde_json::to_value(&before_a.windows).unwrap(),
        serde_json::to_value(&before_b.windows).unwrap()
    );
    assert!(Replay::resume(modified, before_a.checkpoint).is_err());
    let after_a = cycle.run_cycle(&mut a, now + MIN, now + MIN).unwrap();
    let after_b = cycle.run_cycle(&mut b, now + MIN, now + MIN).unwrap();
    assert_eq!(after_b.forecast[58].withdrawal_event_id, late.id);
    assert_eq!(after_b.forecast[58].withdrawal_kg_s, late.value.unwrap());
    assert_ne!(
        after_a.windows[0].forecast_sha256,
        after_b.windows[0].forecast_sha256
    );
    b.advance_to(now + 15 * MIN).unwrap();
    assert_eq!(b.reading("demand", now + 15 * MIN).unwrap().revision, 2);

    let mut missing_history = clean.clone();
    missing_history
        .events
        .retain(|event| !(event.sensor == "demand" && event.measured_utc_ms == at(60)));
    let mut clock = Replay::new(missing_history).unwrap();
    let refused = cycle.run_cycle(&mut clock, now, now).unwrap();
    assert_eq!(refused.confidence, Confidence::Eligible);
    assert_refusal(&refused, WindowStatus::ForecastUnavailable);

    let mut clock = restore(&clean, &a);
    let resume_at = now + 5 * MIN;
    let due = cycle_due(now + 2 * MIN, resume_at, policy())
        .unwrap()
        .collect::<Vec<_>>();
    assert_eq!(
        due.iter().map(|(_, compute)| *compute).collect::<Vec<_>>(),
        [false, false, true, true]
    );
    for (slot, computable) in due {
        let report = cycle.run_cycle(&mut clock, slot, resume_at).unwrap();
        if computable {
            let continuous = cycle.run_cycle(&mut a, slot, slot).unwrap();
            assert_eq!(continuous.checkpoint, report.checkpoint);
            assert_eq!(continuous.forecast, report.forecast);
            assert_eq!(continuous.estimate, report.estimate);
            assert_eq!(
                serde_json::to_value(continuous.windows).unwrap(),
                serde_json::to_value(report.windows).unwrap()
            );
        } else {
            assert_refusal(&report, WindowStatus::CatchUpExpired);
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "section": "d04_degradation", "catch_up_expired_cycles": 2,
            "recovered_cycles_equal": 2, "late_revision_changes_consumption_only_after_arrival": true,
            "mutating_future_target_invariant": true, "missing_history_refused": true
        })
    );
}
#[test]
fn conflict_guard_preserves_diagnostics_after_flow_recovers_on_a_ramp() {
    // Replace all measurements on this short replay. Zero flow makes the
    // true pressure uniform in space. No periodicity or calibration.
    let mut archive = generate(SyntheticOptions {
        start_utc_ms: START,
        step_ms: 50_000,
        samples: 10,
        seed: 0,
        noise_stddev_pa: 40.0,
        bias_pa: 0.0,
        disturbed_delivery: false,
        mask_all_pressures: false,
    })
    .unwrap()
    .observations;
    let pressure = |i: i64| 5_000_000.0 + 80.0 * i as f64;
    archive.events.retain_mut(|event| {
        let i = (event.measured_utc_ms - START) / 50_000;
        if event.sensor == "demand" {
            event.value = Some(0.0);
            return i >= 2;
        }
        if i == 5 {
            return false;
        }
        if event.sensor == "middle-pressure" {
            if i == 3 {
                event.quality = gazflow_study::measurement_replay::Quality::Suspect;
            }
            event.value = Some(pressure(i) + 900.0);
        } else {
            event.value = Some(
                pressure(i)
                    + match i {
                        0 => -50.0,
                        1 => 50.0,
                        _ => 0.0,
                    },
            );
        }
        true
    });
    let mut replay = Replay::new(archive).unwrap();
    let estimator = Estimator::new(model(), options(), None).unwrap();
    for i in [1, 4, 5, 9] {
        replay.advance_to(START + i * 50_000).unwrap();
        let original = Policy::Original.window(&estimator, &replay);
        let guarded = Policy::ConflictGuard.window(&estimator, &replay);
        if i == 4 {
            assert_eq!(guarded.method, EstimationMethod::Snapshot);
            assert!(guarded.issues.contains(&Issue::WideInterval));
            assert!(guarded.issues.contains(&Issue::PressureSuspect));
            assert!(guarded.issues.contains(&Issue::PressureConflict));
            let original = original.outlet.unwrap();
            let guarded = guarded.outlet.unwrap();
            assert!(guarded.nominal_95_half_width > original.nominal_95_half_width);
            assert!((guarded.value - pressure(i)).abs() < (original.value - pressure(i)).abs());
        } else {
            // Missing flow, historical pressure, then sustained conflict.
            assert_eq!(guarded, original);
        }
    }
}
