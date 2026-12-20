//! Replay an independently generated pipe state. See docs/science/validation/transient/yamal.
use std::{env, fs, time::Instant};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, PipePointState, TransientConfig, TransientState,
        Transition, simulate_observed_with_diagnostics,
    },
    units::Temperature,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const R: f64 = 8.314 / (0.02896 * 0.6);
const T: f64 = 285.11;
const START: u32 = 1440;
const END: u32 = 86400;
const SOURCE: &str = "8aa91c38e167fc2061744f6e2e334b5a07b8720eefc3c7ac939c908c2bd7fb93";

fn demand(t: u32) -> f64 {
    match t {
        ..=21600 | 57600.. => 400.,
        21601..25200 => 400. + f64::from(t - 21600) / 18.,
        25200..=54000 => 600.,
        _ => 600. - f64::from(t - 54000) / 18.,
    }
}

// Synthetic holdout for D02. Keep independent of the public two-ramp forcing.
const LOAD: [(u32, f64); 9] = [
    (START, 400.),
    (10800, 400.),
    (16500, 510.),
    (28800, 510.),
    (33600, 365.),
    (45300, 365.),
    (52900, 565.),
    (69300, 565.),
    (80100, 400.),
];

// Second synthetic profile reserved for the pressure-only update.
const RECOVERY: [(u32, f64); 9] = [
    (START, 400.),
    (7200, 400.),
    (16400, 550.),
    (21500, 550.),
    (30200, 420.),
    (44500, 420.),
    (54700, 355.),
    (66000, 355.),
    (78500, 535.),
];

fn load(profile: &[(u32, f64)], t: u32) -> f64 {
    for pair in profile.windows(2) {
        let [(t0, q0), (t1, q1)] = [pair[0], pair[1]];
        if t <= t1 {
            return q0 + (q1 - q0) * f64::from(t - t0) / f64::from(t1 - t0);
        }
    }
    profile.last().unwrap().1
}

fn schedule(profile: Option<&[(u32, f64)]>) -> BoundarySchedule {
    let mut times: Vec<_> = (1..=60).map(|i| i * START).collect();
    if let Some(knots) = profile {
        times.extend(knots.iter().map(|p| p.0));
    } else {
        times.extend([25200, 54000]);
    }
    times.sort_unstable();
    times.dedup();
    let outlet = |t| profile.map_or_else(|| demand(t), |knots| load(knots, t));
    BoundarySchedule::new(
        times
            .into_iter()
            .map(|t| BoundaryKnot {
                time_s: f64::from(t - START),
                conditions: serde_json::from_value(json!({
                    "pressure_pa_abs":{"1":8.4e6},
                    "mass_injection_kg_s":{"2":-outlet(t)}
                }))
                .unwrap(),
                transition: if t == START {
                    Transition::Hold
                } else {
                    Transition::Linear
                },
            })
            .collect(),
    )
    .unwrap()
}

fn initial(snapshot: &Value, stride: usize) -> TransientState {
    let read = |key: &str, i: usize| snapshot[key]["1"]["value"][i].as_f64().unwrap();
    let mut points = Vec::new();
    for i in 0..=121 * stride {
        let value = |key| {
            if i % stride == 0 {
                read(key, i / stride)
            } else {
                0.5 * (read(key, i / stride) + read(key, i / stride + 1))
            }
        };
        let pressure_pa_abs = value("initial_pipe_pressure");
        points.push(PipePointState {
            pressure_pa_abs,
            density_kg_m3: pressure_pa_abs / (R * T),
            mass_flow_kg_s: value("initial_pipe_flow"),
        });
    }
    serde_json::from_value(json!({
        "pressure_pa_abs":snapshot["initial_nodal_pressure"],
        "pipes":{"p1":points},
        "element_inlet_flow_kg_s":{"p1":points[0].mass_flow_kg_s}
    }))
    .unwrap()
}

fn main() {
    let raw = fs::read(env::args_os().nth(1).expect("path to snapshot 0")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&raw)), SOURCE);
    let snapshot: Value = serde_json::from_slice(&raw).unwrap();
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"1","kind":"entry","elevation_m":0.0},
                 {"id":"2","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"p1","from":"1","to":"2","length_m":122000.0,
                  "diameter_m":1.422,"roughness_m":0.0}]
    }))
    .unwrap();
    let (profile, label) = match env::args().nth(2).as_deref() {
        None => (None, ""),
        Some("--holdout") => (Some(LOAD.as_slice()), "d02-holdout"),
        Some("--recovery") => (Some(RECOVERY.as_slice()), "d02-recovery"),
        Some(_) => panic!("expected --holdout, --recovery or no second argument"),
    };
    let schedule = schedule(profile);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, R).unwrap();
    for (stride, dt) in [(1, 20.), (1, 10.), (1, 5.), (2, 5.)] {
        if profile.is_some() && (stride != 1 || dt != 5.) {
            continue;
        }
        let mut hydraulics =
            SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(T).unwrap());
        hydraulics.friction = Some(PipeFriction::Constant(0.03));
        hydraulics.max_cell_length_m = Some(1009. / stride as f64);
        let mut config = TransientConfig::new(hydraulics);
        config.output_times_s = Some((1..60).map(|i| f64::from(i * START)).collect());
        config.retain_outputs_only = true;
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                convective_term: false,
                ..Default::default()
            },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive: false,
                    max_seconds: dt,
                    min_seconds: 1.,
                    ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let restart = initial(&snapshot, stride);
        let mut max_balance = 0.0_f64;
        let clock = Instant::now();
        let result = simulate_observed_with_diagnostics(
            &network,
            &schedule,
            &config,
            &restart,
            f64::from(END - START),
            stamp,
            |s| max_balance = max_balance.max(s.values.state.cumulative_balance_error_kg.abs()),
        );
        let mut row = json!({"restart_sha256":SOURCE,"stride":stride,"dt_s":dt,
            "max_balance_kg":max_balance, "duration_s":clock.elapsed().as_secs_f64()});
        if profile.is_some() {
            row["scenario"] = json!(label);
        }
        match result {
            Ok(series) => {
                let samples: Vec<_> = series.samples.iter().map(|s| {
                    let points = &s.values.state.pipes["p1"];
                    assert_eq!(points.len(), 121 * stride + 1);
                    json!({"time_s": s.time_s + f64::from(START),
                        "pressure_pa_abs": points.iter().step_by(stride).map(|p| p.pressure_pa_abs).collect::<Vec<_>>(),
                        "mass_flow_kg_s": points.iter().step_by(stride).map(|p| p.mass_flow_kg_s).collect::<Vec<_>>()})
                }).collect();
                row["accepted_steps"] = json!(series.accepted_steps);
                row["rejected_steps"] = json!(series.rejected_steps);
                row["samples"] = json!(samples);
            }
            Err(failure) => {
                row["error"] = json!(failure.error.to_string());
                row["diagnostics"] = json!(failure.diagnostics);
            }
        }
        println!("{row}");
    }
}

#[test]
fn ramp_and_plateau() {
    let s = schedule(None);
    for (t, q) in [
        (21600, 400.),
        (23040, 480.),
        (25200, 600.),
        (54000, 600.),
        (54720, 560.),
        (57600, 400.),
        (86400, 400.),
    ] {
        assert_eq!(
            s.sample(f64::from(t - START)).unwrap().mass_injection_kg_s["2"].kg_per_second(),
            -q
        );
    }
}

#[test]
fn holdout_schedule_keeps_every_change() {
    let s = schedule(Some(&LOAD));
    for &(t, q) in LOAD.iter().chain(&[
        (13650, 455.),
        (31200, 437.5),
        (49100, 465.),
        (74700, 482.5),
        (END, 400.),
    ]) {
        let actual =
            -s.sample(f64::from(t - START)).unwrap().mass_injection_kg_s["2"].kg_per_second();
        assert!((actual - q).abs() < 1e-10);
    }
}

#[test]
fn recovery_pressure_gap_and_terminal_hold() {
    let s = schedule(Some(&RECOVERY));
    for &(t, q) in RECOVERY.iter().chain(&[(72250, 445.), (END, 535.)]) {
        let actual =
            -s.sample(f64::from(t - START)).unwrap().mass_injection_kg_s["2"].kg_per_second();
        assert!((actual - q).abs() < 1e-10);
    }
}
