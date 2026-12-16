//! An analytical reference independent of GazFlow's assembly and discretisation.

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use super::{
    Archive, Cadence, Event, Provenance, Quality, Result, SCHEMA_VERSION, Sensor, Unit, invalid,
};

const DAY_MS: i64 = 86_400_000;
const GENERATOR: &str = "gazflow-analytic-periodic-pipe/v1";
const TRUTH_VERSION: &str = "gazflow-synthetic-truth/v1";

/// Perturbations and sampling of a periodic analytical pipe.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticOptions {
    pub start_utc_ms: i64,
    pub step_ms: u32,
    pub samples: u32,
    pub seed: u64,
    pub noise_stddev_pa: f64,
    pub bias_pa: f64,
    pub disturbed_delivery: bool,
    pub mask_all_pressures: bool,
}

/// A hydraulic reference at a single time. This type is separate from sensor readings
/// so a calibration or estimator need not receive any withheld pressure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruthPoint {
    pub utc_ms: i64,
    pub inlet_pa_abs: f64,
    pub midpoint_pa_abs: f64,
    pub hidden_outlet_pa_abs: f64,
    pub flow_kg_s: f64,
}

/// Independently generated truth and labels, reserved for evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruthArchive {
    pub schema_version: String,
    pub generator: String,
    pub seed: u64,
    pub bias: Option<SyntheticBias>,
    pub points: Vec<TruthPoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticBias {
    pub sensor: String,
    pub from_utc_ms: i64,
    pub increment_pa: f64,
}

/// Export the two parts individually. The observation archive contains no outlet truth.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntheticScenario {
    pub observations: Archive,
    pub truth: TruthArchive,
}

fn sensor(id: &str, location: &str, unit: Unit, opt: SyntheticOptions) -> Sensor {
    Sensor {
        id: id.into(),
        location: location.into(),
        unit,
        provenance: Provenance::Synthetic {
            generator: GENERATOR.into(),
            seed: opt.seed,
        },
        cadence: Some(Cadence {
            anchor_utc_ms: opt.start_utc_ms,
            step_ms: u64::from(opt.step_ms),
            grace_ms: u64::from(opt.step_ms),
        }),
    }
}

fn reading(sensor: &str, i: u32, at: i64, value: f64, uncertainty: f64) -> Event {
    Event {
        id: format!("{sensor}-{i}-1"),
        sensor: sensor.into(),
        measured_utc_ms: at,
        received_utc_ms: at,
        revision: 1,
        quality: Quality::Good,
        value: Some(value),
        uncertainty_stddev: uncertainty,
        window_start_utc_ms: None,
        civil: None,
    }
}

/// Generate a 24 h periodic mass demand and the analytical nodal pressures of a
/// horizontal isothermal pipe with a fixed quadratic pressure-drop coefficient.
/// The series are simulated reference data, not measurements.
pub fn generate(opt: SyntheticOptions) -> Result<SyntheticScenario> {
    if opt.step_ms == 0
        || !(2..=1_000_000).contains(&opt.samples)
        || (opt.disturbed_delivery && opt.samples < 8)
        || !opt.noise_stddev_pa.is_finite()
        || opt.noise_stddev_pa < 0.0
        || !opt.bias_pa.is_finite()
    {
        return Err(invalid("paramètres du générateur synthétique invalides"));
    }
    let at = |i: u32| {
        let instant = i128::from(opt.start_utc_ms) + i128::from(i) * i128::from(opt.step_ms);
        i64::try_from(instant).map_err(|_| invalid("fenêtre synthétique hors domaine UTC"))
    };
    let bias_at = at(opt.samples / 2)?;
    let sensors = vec![
        sensor("inlet-pressure", "amont", Unit::PaAbs, opt),
        sensor("middle-pressure", "milieu", Unit::PaAbs, opt),
        sensor("hidden-pressure", "extrémité aval", Unit::PaAbs, opt),
        sensor("demand", "soutirage aval", Unit::KgS, opt),
    ];
    let mut observations = Archive {
        schema_version: SCHEMA_VERSION.into(),
        source: "Conduite horizontale analytique et cycle synthétique de 24 h".into(),
        window_start_utc_ms: opt.start_utc_ms,
        window_end_utc_ms: at(opt.samples)?,
        replay_end_utc_ms: at(opt.samples + if opt.disturbed_delivery { 6 } else { 0 })?,
        civil_clock: None,
        sensors,
        events: Vec::new(),
    };
    let bias = (opt.bias_pa != 0.0).then(|| SyntheticBias {
        sensor: "middle-pressure".into(),
        from_utc_ms: bias_at,
        increment_pa: opt.bias_pa,
    });
    let mut truth = TruthArchive {
        schema_version: TRUTH_VERSION.into(),
        generator: GENERATOR.into(),
        seed: opt.seed,
        bias,
        points: Vec::with_capacity(opt.samples as usize),
    };
    let mut noise = SplitMix64(opt.seed);
    for i in 0..opt.samples {
        let time = at(i)?;
        let phase =
            ((time.abs_diff(opt.start_utc_ms) % DAY_MS as u64) as f64) * TAU / DAY_MS as f64;
        let flow_kg_s = 8.0 + 2.0 * phase.sin();
        let inlet_pa_abs = 6_000_000.0 + 40_000.0 * phase.cos();
        let pressure_at = |fraction: f64| {
            (inlet_pa_abs.powi(2) - 220_000_000.0 * flow_kg_s.powi(2) * fraction).sqrt()
        };
        let midpoint_pa_abs = pressure_at(0.5);
        truth.points.push(TruthPoint {
            utc_ms: time,
            inlet_pa_abs,
            midpoint_pa_abs,
            hidden_outlet_pa_abs: pressure_at(1.0),
            flow_kg_s,
        });
        observations
            .events
            .push(reading("demand", i, time, flow_kg_s, 0.0));
        let inlet = inlet_pa_abs + noise.centered() * opt.noise_stddev_pa;
        let midpoint = midpoint_pa_abs
            + noise.centered() * opt.noise_stddev_pa
            + if time >= bias_at { opt.bias_pa } else { 0.0 };
        if opt.mask_all_pressures {
            continue;
        }
        observations.events.push(reading(
            "inlet-pressure",
            i,
            time,
            inlet,
            opt.noise_stddev_pa,
        ));
        let mut sample = reading("middle-pressure", i, time, midpoint, opt.noise_stddev_pa);
        if opt.disturbed_delivery {
            match i {
                1 => {
                    let mut corrected = sample.clone();
                    corrected.id = "middle-pressure-1-2".into();
                    corrected.revision = 2;
                    corrected.received_utc_ms = at(6)?;
                    sample.received_utc_ms = at(4)?;
                    sample.value = Some(midpoint + 600.0);
                    sample.quality = Quality::Suspect;
                    let mut retry = sample.clone();
                    retry.received_utc_ms = at(7)?;
                    observations.events.push(retry);
                    observations.events.push(corrected);
                }
                2 => continue,
                3 => {
                    sample.value = None;
                    sample.quality = Quality::Missing;
                }
                _ => {}
            }
        }
        observations.events.push(sample);
    }
    observations.validate()?;
    Ok(SyntheticScenario {
        observations,
        truth,
    })
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn centered(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let uniform = ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64;
        // A uniform law on ±sqrt(3) has unit standard deviation.
        (2.0 * uniform - 1.0) * 3.0_f64.sqrt()
    }
}
