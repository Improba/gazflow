//! Five fresh replays of a prescribed ideal gas ramp. No external fixtures.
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
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition,
        adaptation::{RefinementStudy, Replay, Stop},
        posterior::{AxisReport, PosteriorPolicy, PosteriorReport, Problem, Status},
    },
    units::Temperature,
};
use serde_json::json;

const POLICY: PosteriorPolicy = PosteriorPolicy {
    pressure_pa: 5.,
    flow_kg_s: 0.001,
    linepack_kg: 0.001,
    max_cells: 32,
    max_steps_per_run: 32,
};

fn campaign(
    length: f64,
    peak: f64,
    dt: f64,
    policy: PosteriorPolicy,
) -> Result<PosteriorReport, Stop> {
    study_with_event(length, peak, dt, policy, false)
}

fn pipe_network(length: f64, monitoring: bool) -> Network {
    let mut network = json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},
                 {"id":"d","kind":"exit","elevation_m":0.0}],
        "edges":[{"id":"line","kind":"pipe","from":"s","to":"d","length_m":length,
                   "diameter_m":0.8,"roughness_m":0.0}]
    });
    if monitoring {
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

fn study_with_event(
    length: f64,
    peak: f64,
    dt: f64,
    policy: PosteriorPolicy,
    monitoring: bool,
) -> Result<PosteriorReport, Stop> {
    let mut schedule = BoundarySchedule::new(
        [(0., 0.), (4., peak), (8., peak)]
            .into_iter()
            .map(|(time_s, demand)| BoundaryKnot {
                time_s,
                transition: Transition::Linear,
                conditions: serde_json::from_value(json!({
                    "pressure_pa_abs":{"s":3e6},
                    "mass_injection_kg_s":{"d":-demand}
                }))
                .unwrap(),
            })
            .collect(),
    )
    .unwrap();
    if monitoring {
        // A delayed command outside the horizon still has a monitored crossing.
        let event = serde_json::from_value(json!({
            "id":"isolate","quantity":{"kind":"node_pressure","node_id":"d"},
            "direction":"below","threshold":2999250.,"time_tolerance_s":0.01,
            "delay_s":10.,"action":{"kind":"close","element_id":"gate"}
        }))
        .unwrap();
        schedule = schedule.with_conditional_events(vec![event]).unwrap();
    }
    let network = pipe_network(length, monitoring);
    let gas = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(250.);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let mut config = TransientConfig::new(hydraulic);
    config.quasi_steady_below_m = Some(100.);
    config.output_times_s = Some(vec![4., 8.]);
    config.retain_outputs_only = true;
    RefinementStudy {
        network: &network,
        schedule: &schedule,
        config: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::ImplicitEuler,
            step_control: StepControl {
                adaptive: false,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        duration_s: 8.,
    }
    .posterior(policy)
}

#[test]
fn at_rest_checks_both_axes_and_all_accepted_endpoints() {
    let r = campaign(2000., 0., 1., POLICY).unwrap();
    for (run, cells, steps) in [
        (r.space.pilot.as_ref().unwrap(), 8, 16),
        (&r.candidate, 16, 16),
        (r.space.control.as_ref().unwrap(), 32, 16),
        (r.time.pilot.as_ref().unwrap(), 16, 8),
        (r.time.control.as_ref().unwrap(), 16, 32),
    ] {
        assert_eq!(run.cells["line"], cells);
        assert_eq!(run.series.samples.len(), steps);
        assert_eq!(run.series.accepted_steps, steps);
    }
    assert_eq!(r.space.indicators.as_ref().unwrap().common_steps, 16);
    assert_eq!(r.time.indicators.as_ref().unwrap().common_steps, 8);
    assert_eq!(r.status, Status::WithinTolerance);
}

// Independent check for this single pipe. Inspect actual common observations
// before deciding whether a formerly unresolved ramp has improved.
fn check_axis(axis: &AxisReport, candidate: &Replay, temporal: bool, recorded: [[f64; 2]; 3]) {
    let report = axis.indicators.as_ref().unwrap();
    let runs = [
        axis.pilot.as_ref().unwrap(),
        candidate,
        axis.control.as_ref().unwrap(),
    ];
    let steps = if temporal { [8, 16, 32] } else { [16; 3] };
    let cells = if temporal { [16; 3] } else { [8, 16, 32] };
    let network = pipe_network(2000., false);
    assert_eq!(report.common_steps, steps[0]);
    for (i, run) in runs.iter().enumerate() {
        assert_eq!(run.cells["line"], cells[i]);
        assert_eq!(run.series.samples.len(), steps[i]);
        assert_eq!(run.series.accepted_steps, steps[i]);
        assert!(run.series.step_reductions.is_empty());
        for (k, s) in run.series.samples.iter().enumerate() {
            assert_eq!(s.time_s, 8. * (k + 1) as f64 / steps[i] as f64);
            assert_eq!(s.integrator, Integrator::ImplicitEuler);
            assert!(s.values.state.cumulative_balance_error_kg.abs() < 1e-7);
            assert!(s.values.linepack_balance_error_kg.abs() < 1e-7);
        }
    }
    let mut maxima = [[0_f64; 2]; 3];
    let mut stalls = [0; 3];
    for k in 0..=steps[0] {
        let readings = runs.map(|run| {
            let (state, stock) = if k == 0 {
                (&run.initial, run.initial.linepack_kg(&network).unwrap())
            } else {
                let v = &run.series.samples[k * run.series.samples.len() / steps[0] - 1].values;
                (&v.state, v.linepack_kg)
            };
            [
                state.pressure_pa_abs["s"],
                state.pressure_pa_abs["d"],
                state.pipes["line"][0].mass_flow_kg_s,
                state.pipes["line"].last().unwrap().mass_flow_kg_s,
                stock,
            ]
        });
        for (column, field) in [0, 0, 1, 1, 2].into_iter().enumerate() {
            let [a, b, c] = readings.map(|r| r[column]);
            let (first, last) = (b - a, c - b);
            assert!(first.is_finite() && last.is_finite());
            assert!(first == 0. || last == 0. || first.signum() == last.signum());
            if last != 0. && last.abs() >= first.abs() {
                stalls[field] += 1;
            }
            maxima[field][0] = maxima[field][0].max(first.abs());
            maxima[field][1] = maxima[field][1].max(last.abs());
        }
    }
    let thresholds = [POLICY.pressure_pa, POLICY.flow_kg_s, POLICY.linepack_kg];
    let mut above = false;
    let mut marked = false;
    for (i, gaps) in [&report.pressure_pa, &report.flow_kg_s, &report.linepack_kg]
        .iter()
        .enumerate()
    {
        assert_eq!(maxima[i], [gaps.pilot_max, gaps.control_max]);
        assert_eq!(gaps.reversals, 0);
        assert_eq!(gaps.non_contracting, stalls[i]);
        assert!(stalls[i] <= usize::from(temporal && i == 2));
        for (actual, published) in maxima[i].into_iter().zip(recorded[i]) {
            assert!(
                actual <= published + 0.5e-6,
                "observed {actual} vs {published}"
            );
        }
        above |= gaps.control_max > thresholds[i];
        // A global inventory difference alone cannot identify a pipe.
        marked |= (temporal || i < 2) && gaps.pilot_max > thresholds[i];
    }
    let expected = if stalls[2] > 0 {
        Status::Unresolved
    } else if above {
        Status::AboveTolerance
    } else {
        Status::WithinTolerance
    };
    assert_eq!(axis.status, expected);
    if temporal {
        assert_eq!(!report.marked_windows.is_empty(), marked);
        assert!(report.linepack_kg.control_max < report.linepack_kg.pilot_max);
    } else {
        assert_eq!(report.marked_pipes.contains("line"), marked);
        assert!(report.pressure_pa.control_max <= POLICY.pressure_pa);
    }
}

#[test]
fn ramp_verdict_follows_local_changes_even_when_maxima_decrease() {
    let r = campaign(2000., 2., 1., POLICY).unwrap();
    let space = r.space.indicators.as_ref().unwrap();
    let time = r.time.indicators.as_ref().unwrap();
    println!("space {space:?}, time {time:?}");
    // Published pilot and control maxima from refinement68.md, in SI units.
    check_axis(
        &r.space,
        &r.candidate,
        false,
        [
            [10.321874, 2.475638],
            [0.023005, 0.005723],
            [0.030680, 0.007631],
        ],
    );
    check_axis(
        &r.time,
        &r.candidate,
        true,
        [
            [195.044602, 110.427776],
            [0.245019, 0.181555],
            [0.932395, 0.575272],
        ],
    );
    let statuses = [r.space.status, r.time.status];
    let expected = [
        Status::Unresolved,
        Status::AboveTolerance,
        Status::WithinTolerance,
    ]
    .into_iter()
    .find(|status| statuses.contains(status))
    .unwrap();
    assert_eq!(r.status, expected);
}

#[test]
fn missing_controls_leave_completed_replays_inspectable() {
    let r = campaign(
        2000.,
        0.,
        1.,
        PosteriorPolicy {
            max_cells: 16,
            max_steps_per_run: 16,
            ..POLICY
        },
    )
    .unwrap();
    assert!(matches!(r.space.control, Err(Stop::CellBudget)));
    assert!(matches!(r.time.control, Err(Stop::StepBudget { .. })));
    for axis in [r.space, r.time] {
        assert!(axis.pilot.is_ok());
        assert_eq!(axis.indicators.unwrap_err(), Problem::MissingControl);
        assert_eq!(axis.status, Status::Unresolved);
    }
    assert_eq!(r.status, Status::Unresolved);
}

#[test]
fn impossible_coarse_mesh_and_fine_time_pair_preserves_inverse_cfl_refusal() {
    let r = campaign(
        2000.,
        0.,
        0.5,
        PosteriorPolicy {
            max_steps_per_run: 64,
            ..POLICY
        },
    )
    .unwrap();
    assert!(matches!(r.space.pilot, Err(Stop::TimeFloor { .. })));
    assert!(matches!(r.time.control, Err(Stop::TimeFloor { .. })));
    assert_eq!(r.status, Status::Unresolved);
}

#[test]
fn equal_partitions_or_algebraic_only_grids_do_not_count() {
    let r = campaign(80., 0., 8., POLICY).unwrap();
    assert_eq!(r.space.indicators.unwrap_err(), Problem::NoSpatialChange);
    assert!(matches!(
        r.time.indicators,
        Err(Problem::IncomparableSteps {
            start_s: 0.,
            end_s: 4.
        })
    ));
    assert_eq!(r.status, Status::Unresolved);
    assert_eq!(r.candidate.cells["line"], 1);
}

#[test]
fn thresholds_must_be_finite_positive() {
    for x in [0., f64::NAN, -1., f64::INFINITY] {
        assert!(matches!(
            campaign(
                2000.,
                0.,
                1.,
                PosteriorPolicy {
                    flow_kg_s: x,
                    ..POLICY
                }
            ),
            Err(Stop::Invalid { .. })
        ));
    }
}

#[test]
fn an_unresolved_crossing_precludes_both_verdicts_even_with_deferred_action() {
    let r = study_with_event(
        2000.,
        2.,
        1.,
        PosteriorPolicy {
            max_steps_per_run: 64,
            ..POLICY
        },
        true,
    )
    .unwrap();
    let event = &r.candidate.series.events[0];
    assert!(!event.tolerance_met && event.action_time_s > 8.);
    assert_eq!(r.space.indicators.unwrap_err(), Problem::UnresolvedEvent);
    assert_eq!(r.time.indicators.unwrap_err(), Problem::UnresolvedEvent);
    assert_eq!(r.status, Status::Unresolved);
}
