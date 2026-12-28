//! Isothermal fork with delayed reversal and two reflected pressure waves.
//! The independent characteristic solution lives in independant66/controle.py.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, PostJump, StepWindow, TransientConfig, Transition,
        adaptation::{Campaign, RefinementPolicy, RefinementStudy, Stop},
        maneuver_windows,
    },
    units::Temperature,
};
use serde_json::json;

fn fork(valve: bool) -> Network {
    let mut network = json!({
        "nodes": [
            {"id":"s","kind":"entry","elevation_m":0.0},
            {"id":"j","kind":"interior","elevation_m":0.0},
            {"id":"a","kind":"exit","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"sj","from":"s","to":"j",
                "length_m":1600.0,"diameter_m":1.0,"roughness_m":0.0},
            {"kind":"pipe","id":"ja","from":"j","to":"a",
                "length_m":3200.0,"diameter_m":0.6,"roughness_m":0.0},
            {"kind":"pipe","id":"jb","from":"j","to":"b",
                "length_m":3200.0,"diameter_m":0.8,"roughness_m":0.0}
        ]
    });
    if valve {
        network["nodes"].as_array_mut().unwrap().push(json!({
            "id":"i","kind":"interior","elevation_m":0.0
        }));
        network["edges"][0]["from"] = json!("i");
        network["edges"].as_array_mut().unwrap().push(json!({
            "kind":"valve","id":"gate","from":"s","to":"i"
        }));
    }
    serde_json::from_value(network).unwrap()
}

fn schedule() -> BoundarySchedule {
    BoundarySchedule::new(
        [
            (0., 0.),
            (2., 0.),
            (4., 1.),
            (6., 1.),
            (8., -1.),
            (21., -1.),
        ]
        .into_iter()
        .map(|(time_s, u)| BoundaryKnot {
            time_s,
            transition: Transition::Linear,
            conditions: serde_json::from_value(json!({
                "pressure_pa_abs":{"s":3e6 + 1000. * u},
                "mass_injection_kg_s":{"a":0., "b":0.}
            }))
            .unwrap(),
        })
        .collect(),
    )
    .unwrap()
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Grid {
    Uniform,
    Commands,
    Arrivals,
    Propagation,
}

impl Grid {
    fn windows(self) -> Vec<StepWindow> {
        match self {
            Self::Uniform => vec![],
            Self::Commands => maneuver_windows(21., &[2., 4., 6., 8.], 2., 0.0625).unwrap(),
            Self::Arrivals | Self::Propagation => {
                let mut intervals: Vec<StepWindow> = Vec::new();
                // One coarse step of guard time around the arriving pair of ramps.
                for distance in [0., 1600., 4800.] {
                    let delay = distance / 400.;
                    let start_s = 2. + delay - 0.25;
                    let end_s = 8. + delay + 0.25;
                    if let Some(last) = intervals.last_mut()
                        && (matches!(self, Self::Propagation) || last.end_s >= start_s)
                    {
                        last.end_s = end_s;
                    } else {
                        intervals.push(StepWindow {
                            start_s,
                            end_s,
                            max_seconds: 0.0625,
                        });
                    }
                }
                intervals
            }
        }
    }

    fn local(self, t: f64) -> bool {
        match self {
            Self::Uniform => false,
            Self::Commands => t < 10.,
            Self::Arrivals => (1.75..12.25).contains(&t) || (13.75..20.25).contains(&t),
            Self::Propagation => (1.75..20.25).contains(&t),
        }
    }
}

const THRESHOLD: f64 = 3_000_531.25;

fn run(dx: f64, dt: f64, grid: Grid, closure_tolerance: Option<f64>) -> Campaign {
    let gas = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(dx);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let mut config = TransientConfig::new(hydraulic);
    config.step_windows = grid.windows();
    let mut schedule = schedule();
    let valve = closure_tolerance.is_some();
    if let Some(tolerance) = closure_tolerance {
        config.post_jump = Some(PostJump {
            span_s: 1.,
            max_seconds: dt / 2.,
        });
        let event = serde_json::from_value(json!({
            "id":"isolate", "quantity":{"kind":"node_pressure","node_id":"j"},
            "direction":"above", "threshold":THRESHOLD, "time_tolerance_s":tolerance,
            "delay_s":1.5, "action":{"kind":"close","element_id":"gate"}
        }))
        .unwrap();
        schedule = schedule.with_conditional_events(vec![event]).unwrap();
    }
    // Optional reproduction of the preliminary run at a tighter Newton tolerance.
    let defaults = SolverOptions::default();
    let relative_tolerance = if !valve && std::env::var_os("GAZFLOW_Y66_STRICT").is_some() {
        1e-12
    } else {
        defaults.relative_tolerance
    };
    RefinementStudy {
        network: &fork(valve),
        schedule: &schedule,
        config: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::TrBdf2,
            relative_tolerance,
            step_control: StepControl {
                adaptive: false,
                min_seconds: if valve { dt / 2. } else { 0.001 },
                max_seconds: dt,
                max_step_ratio: if valve { 2. } else { 4. },
                ..Default::default()
            },
            ..defaults
        },
        duration_s: 21.,
    }
    .run(RefinementPolicy {
        pressure_pa: 1.,
        flow_kg_s: 0.001,
        mole_fraction: 0.01,
        max_cells: 640,
        max_runs: 1,
        max_steps_per_run: 336,
    })
}

fn check(dx: f64, dt: f64, grid: Grid) {
    let campaign = run(dx, dt, grid, None);
    let floor = dx / (800. * (1. - std::f64::consts::FRAC_1_SQRT_2));
    if dt <= floor {
        assert!(campaign.runs.is_empty());
        let Stop::TimeFloor {
            start_s,
            end_s,
            inverse_cfl_s,
            ..
        } = campaign.stop
        else {
            panic!("dx={dx}, dt={dt}: {:?}", campaign.stop);
        };
        assert_eq!((start_s, end_s), (0., 2.));
        assert!((inverse_cfl_s - floor).abs() < 1e-12);
        println!(
            "Y66 {}",
            json!({"dx":dx,"dt":dt,"floor":inverse_cfl_s,"stop":[start_s,end_s]})
        );
        return;
    }
    assert!(
        matches!(campaign.stop, Stop::RunBudget),
        "{:?}",
        campaign.stop
    );
    let run = &campaign.runs[0];
    assert!((run.peak_floor_s - floor).abs() < 1e-12);
    for (id, length) in [("sj", 1600.), ("ja", 3200.), ("jb", 3200.)] {
        assert_eq!(run.cells[id] as f64 * dx, length);
    }
    let mut rows = Vec::new();
    let mut t = 0.;
    let series = &run.series;
    assert!(
        series.step_reductions.is_empty(),
        "dx={dx}, dt={dt}: {:?}",
        series.step_reductions
    );
    assert_eq!(series.accepted_steps, series.samples.len());
    for sample in &series.samples {
        t += if grid.local(t) { 0.0625 } else { dt };
        assert_eq!(sample.time_s, t);
        assert_eq!(sample.integrator, Integrator::TrBdf2);
        let v = &sample.values;
        let p = &v.state.pressure_pa_abs;
        let pipes = &v.state.pipes;
        let q = pipes["sj"].last().unwrap().mass_flow_kg_s;
        let qa = pipes["ja"][0].mass_flow_kg_s;
        let qb = pipes["jb"][0].mass_flow_kg_s;
        assert!((q - qa - qb).abs() <= 1e-8);
        assert!(v.linepack_balance_error_kg.abs() <= 1e-7);
        assert!(v.state.cumulative_balance_error_kg.abs() <= 1e-7);
        if t == 9. || t == 13. {
            let sign = if t == 9. { 1. } else { -1. };
            assert!(sign * (p["j"] - 3e6) > 0.);
            assert!(sign * q > 0. && sign * qa > 0. && sign * qb > 0.);
        }
        rows.push([
            t,
            p["j"],
            p["a"],
            p["b"],
            q,
            qa,
            qb,
            v.linepack_kg,
            v.linepack_balance_error_kg,
            v.state.cumulative_balance_error_kg,
        ]);
    }
    assert_eq!(t, 21.);
    if std::env::var_os("GAZFLOW_Y66").is_some() {
        println!(
            "Y66 {}",
            json!({
                "dx":dx, "dt":dt, "floor":run.peak_floor_s, "windows":grid,
                "stages":series.implicit_stages, "rows":rows, "newton":series.model_stamp.solver_options().relative_tolerance
            })
        );
    }
}

#[test]
fn delayed_reversal_and_reflections_on_independent_grids() {
    for dx in [50., 25., 12.5] {
        for dt in [0.25, 0.125, 0.0625] {
            check(dx, dt, Grid::Uniform);
        }
    }
    check(12.5, 0.25, Grid::Commands);
}

#[test]
fn travel_times_determine_the_windows_without_a_trial_run() {
    check(12.5, 0.25, Grid::Arrivals);
    check(12.5, 0.25, Grid::Propagation);
}

#[test]
fn post_jump_starts_at_the_delayed_closure_not_the_trigger() {
    use gazflow_core::transient::{EventMonitoringStatus, UnresolvedEventReason};
    use std::f64::consts::PI;

    for (dt, tolerance) in [(0.25, 0.25), (0.125, 0.125), (0.125, 0.01)] {
        let local = dt / 2.;
        let campaign = run(12.5, dt, Grid::Uniform, Some(tolerance));
        assert!(
            matches!(campaign.stop, Stop::RunBudget),
            "{:?}",
            campaign.stop
        );
        let series = &campaign.runs[0].series;
        let [event] = series.events.as_slice() else {
            panic!("{:?}", series.events)
        };
        let trigger = event.trigger_time_s;
        let action = event.action_time_s;
        assert_eq!(action - trigger, 1.5);
        assert!((8.0..10.).contains(&action));
        let at = |time| {
            &series
                .samples
                .iter()
                .find(|s| s.time_s == time)
                .unwrap_or_else(|| panic!("missing stop at {time} s"))
                .values
        };
        for stop in [2., 4., 6., 8., 21., action] {
            at(stop);
        }
        assert!(at(event.bracket_start_s).state.pressure_pa_abs["j"] <= THRESHOLD);
        assert!(at(trigger).state.pressure_pa_abs["j"] >= THRESHOLD);
        let monitor = series.conditional_monitoring.as_ref().unwrap();
        if tolerance < local {
            assert_eq!(monitor.status, EventMonitoringStatus::Unresolved);
            let [gap] = monitor.unresolved_intervals.as_slice() else {
                panic!("{monitor:?}")
            };
            assert_eq!(gap.reason, UnresolvedEventReason::TimeTolerance);
            assert_eq!(
                (gap.start_time_s, gap.end_time_s),
                (event.bracket_start_s, trigger)
            );
            assert!(!event.tolerance_met);
        } else {
            assert!(event.tolerance_met && trigger - event.bracket_start_s <= tolerance);
            assert_eq!(monitor.status, EventMonitoringStatus::Sampled);
            assert!(monitor.unresolved_intervals.is_empty());
        }
        let mut previous = 0.;
        let mut windows = [0; 2];
        let mut released = [false; 2];
        let mut positive = false;
        let mut reversed = false;
        let mut drift = 0_f64;
        let mut imbalance = 0_f64;
        assert!(at(action).state.element_inlet_flow_kg_s["gate"] < 0.);
        for sample in &series.samples {
            let time = sample.time_s;
            let h = time - previous;
            assert!((local..=dt).contains(&h), "step {h} from {previous}");
            // All steps are in [dt/2, dt], so even across a jump the ratio is <= 2.
            let i = usize::from(previous >= action);
            if previous - [0., action][i] < 1. {
                assert_eq!(h, local);
                windows[i] += 1;
            } else {
                released[i] |= h > local;
            }
            let v = &sample.values;
            if time > action {
                assert!(v.state.element_inlet_flow_kg_s["gate"].abs() <= 1e-8);
                drift = drift.max((v.linepack_kg - at(action).linepack_kg).abs());
            }
            if (9.0..=12.0).contains(&time) {
                let q = v.state.pipes["sj"].last().unwrap().mass_flow_kg_s;
                reversed |= positive && q < 0.;
                positive |= q > 0.;
            }
            imbalance = imbalance
                .max(v.linepack_balance_error_kg.abs())
                .max(v.state.cumulative_balance_error_kg.abs());
            previous = time;
        }
        assert_eq!(windows, [(1. / local) as usize; 2]);
        assert!(reversed && released == [true, true]);
        assert!(imbalance <= 1e-7 && drift <= 1e-7);
        let residual = |t| {
            at(21.).linepack_kg
                - PI / 4. * (4800. * 3e6 / 400_f64.powi(2) + 1000. * (11. - t) / 400.)
        };
        println!(
            "V66 {}",
            json!({
                "dt":dt, "tolerance":tolerance, "event":event, "monitor":monitor,
                "steps":series.accepted_steps, "euler":series.restart_euler_steps,
                "drift_kg":drift, "imbalance_kg":imbalance,
                "actual_error_kg":residual(action), "ideal_error_kg":residual(8.5625)
            })
        );
        assert!(residual(action).abs() <= 0.001);
    }
}
