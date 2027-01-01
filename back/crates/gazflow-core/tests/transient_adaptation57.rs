//! S5: independent complete replays, with a prescribed uniform-grid witness.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    quality::QualityInput,
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, InjectionCompositionKnot, TransientConfig, Transition,
        adaptation::{Campaign, RefinementPolicy, RefinementStudy, Replay, Stop},
    },
    units::Temperature,
};
use serde_json::json;

fn network(length_m: f64, other_m: f64) -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},
                 {"id":"d","kind":"exit","elevation_m":0.0},
                 {"id":"e","kind":"exit","elevation_m":0.0}],
        "edges":[{"id":"line","kind":"pipe","from":"s","to":"d","length_m":length_m,
                   "diameter_m":0.8,"roughness_m":0.0},
                 {"id":"side","kind":"pipe","from":"s","to":"e","length_m":other_m,
                   "diameter_m":0.8,"roughness_m":0.0}]
    }))
    .unwrap()
}

fn schedule(base: f64, peak: f64) -> BoundarySchedule {
    BoundarySchedule::new(
        [(0., base), (8., peak), (16., peak), (24., peak)]
            .into_iter()
            .map(|(time_s, demand)| BoundaryKnot {
                time_s,
                transition: Transition::Linear,
                conditions: serde_json::from_value(json!({
                    "pressure_pa_abs":{"s":3e6},
                    "mass_injection_kg_s":{"d":-demand, "e":-base}
                }))
                .unwrap(),
            })
            .collect(),
    )
    .unwrap()
}

const POLICY: RefinementPolicy = RefinementPolicy {
    pressure_pa: 20.,
    flow_kg_s: 0.1,
    mole_fraction: 0.01,
    max_cells: 9,
    max_runs: 2,
    max_steps_per_run: 200,
};

fn run(
    network: &Network,
    schedule: &BoundarySchedule,
    dx: f64,
    dt: f64,
    quality: bool,
    quasi: Option<f64>,
    policy: RefinementPolicy,
) -> Campaign {
    let gas = if quality {
        IdealGas::new(2200.)
    } else {
        IdealGas::with_specific_gas_constant(2200., 500.)
    }
    .unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(dx);
    hydraulic.friction = Some(if quality {
        PipeFriction::Constant(0.02)
    } else {
        PipeFriction::Frictionless
    });
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    input.injection_composition.insert("s".into(), mix);
    if quality {
        hydraulic.quality = Some(&input);
    }
    let mut config = TransientConfig::new(hydraulic);
    config.quasi_steady_below_m = quasi;
    config.output_times_s = Some(vec![8., 16., 24.]);
    config.retain_outputs_only = true;
    // Both ceilings must follow the reduced study step on every replay.
    config.initial_step_s = Some(dt);
    config.step_windows = vec![gazflow_core::transient::StepWindow {
        start_s: 0.,
        end_s: 24.,
        max_seconds: dt,
    }];
    RefinementStudy {
        network,
        schedule,
        config: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: PipeStorage::Isothermal,
            quality,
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
        duration_s: 24.,
    }
    .run(policy)
}

#[test]
fn rest_and_hard_budgets() {
    let net = network(4000., 500.);
    let quiet = run(&net, &schedule(0., 0.), 1000., 2., false, None, POLICY);
    assert!(matches!(quiet.stop, Stop::NoMarks), "{:?}", quiet.stop);
    assert_eq!(quiet.runs.len(), 1);
    let ramp = schedule(0., 2.);
    let full = run(
        &net,
        &ramp,
        1000.,
        2.,
        false,
        None,
        RefinementPolicy {
            max_cells: 8,
            ..POLICY
        },
    );
    assert!(matches!(full.stop, Stop::CellBudget), "{:?}", full.stop);
    assert_eq!(full.runs.len(), 1);
    let limited = run(
        &net,
        &ramp,
        1000.,
        2.,
        false,
        None,
        RefinementPolicy {
            max_steps_per_run: 12,
            ..POLICY
        },
    );
    assert!(
        matches!(limited.stop, Stop::StepBudget { time_s: 12. }),
        "{:?}",
        limited.stop
    );
    assert_eq!(limited.runs.len(), 1);
}

fn errors(run: &Replay, reference: &Replay) -> [f64; 3] {
    let mut maxima = [0.0_f64; 3];
    for date in (1..=12).map(|k| 2. * f64::from(k)) {
        let read = |r: &Replay| {
            let x = &r
                .series
                .samples
                .iter()
                .find(|s| s.time_s == date)
                .unwrap()
                .values;
            [
                x.state.pressure_pa_abs["d"],
                x.state.pipes["line"][0].mass_flow_kg_s,
                x.linepack_kg,
            ]
        };
        let a = read(run);
        let b = read(reference);
        for i in 0..3 {
            assert!(a[i].is_finite() && b[i].is_finite());
            maxima[i] = maxima[i].max((a[i] - b[i]).abs());
        }
    }
    maxima
}

// Linear isothermal acoustics. A fixed source pressure doubles the first
// arriving flow wave. No second return reaches that port before 3L/c.
fn front_metrics(run: &Replay) -> f64 {
    let flight = 4000. / 150_000_f64.sqrt();
    assert!(24. < 3. * flight);
    let mut previous = (0., 0.);
    let mut arrivals = [None; 3];
    let mut error = 0.0_f64;
    let mut peak = 0.0_f64;
    for s in &run.series.samples {
        let q = s.values.state.pipes["line"][0].mass_flow_kg_s;
        assert!(q.is_finite());
        let exact = (0.5 * (s.time_s - flight)).clamp(0., 4.);
        error = error.max((q - exact).abs());
        peak = peak.max(q);
        for (arrival, threshold) in arrivals.iter_mut().zip([0.4, 2., 3.6]) {
            if arrival.is_none() && previous.1 < threshold && q >= threshold {
                *arrival = Some(
                    previous.0
                        + (s.time_s - previous.0) * (threshold - previous.1) / (q - previous.1),
                );
            }
        }
        previous = (s.time_s, q);
    }
    let phase = arrivals[1].unwrap() - (flight + 4.);
    let width = arrivals[2].zip(arrivals[0]).map(|(b, a)| b - a);
    let overshoot = (peak - 4.).max(0.);
    println!(
        "{} cells, {} steps, inlet max error {error:.6} kg/s, t50 bias {phase:.6} s, width {width:?} s, overshoot {overshoot:.6} kg/s",
        run.cells["line"], run.series.accepted_steps
    );
    error
}

#[test]
fn ramp_selects_one_pipe_and_reduces_the_common_time_errors() {
    let net = network(4000., 500.);
    let ramp = schedule(0., 2.);
    let reference = run(
        &net,
        &ramp,
        125.,
        0.25,
        false,
        None,
        RefinementPolicy {
            max_runs: 1,
            max_cells: 36,
            ..POLICY
        },
    );
    assert!(
        matches!(reference.stop, Stop::RunBudget),
        "{:?}",
        reference.stop
    );
    let result = run(&net, &ramp, 1000., 2., false, None, POLICY);
    assert!(matches!(result.stop, Stop::RunBudget), "{:?}", result.stop);
    assert_eq!(result.differences[0].common_times, 12);
    if let Some(path) = std::env::var_os("GAZFLOW_REFINEMENT_AUDIT") {
        let file = std::fs::File::create_new(path).unwrap();
        serde_json::to_writer(file, &result).unwrap();
    }
    let [base, fine] = result.runs.as_slice() else {
        panic!("two complete runs required")
    };
    assert_eq!(base.initial.pipes["line"].len(), 5);
    assert!(base.indicators["line"].manoeuvre && !base.indicators["side"].manoeuvre);
    assert!(base.indicators["line"].pressure_change_pa > 20.);
    assert_eq!(fine.cells["line"], 8);
    assert_eq!(fine.cells["side"], 1);
    assert!(fine.initial_floor_s < base.initial_floor_s);
    // Independent axes. Refine the space grid at 2 s, then time at 500 m.
    let space = run(
        &net,
        &ramp,
        500.,
        2.,
        false,
        None,
        RefinementPolicy {
            max_runs: 1,
            ..POLICY
        },
    );
    assert!(matches!(space.stop, Stop::RunBudget), "{:?}", space.stop);
    let runs = [base, &space.runs[0], fine, &reference.runs[0]];
    for (r, cells, steps) in [
        (runs[0], 4, 12),
        (runs[1], 8, 12),
        (runs[2], 8, 24),
        (runs[3], 32, 96),
    ] {
        assert_eq!(r.cells["line"], cells);
        assert_eq!(r.series.accepted_steps, steps);
        assert_eq!(r.series.samples.len(), steps);
        assert!(r.series.step_reductions.is_empty());
        assert_eq!(r.initial.cumulative_boundary_mass_kg, 0.);
        for (i, s) in r.series.samples.iter().enumerate() {
            assert_eq!(s.time_s, (i + 1) as f64 * 24. / steps as f64);
            assert_eq!(s.integrator, Integrator::ImplicitEuler);
            for (id, &count) in &r.cells {
                assert_eq!(s.values.state.pipes[id].len(), count + 1);
            }
            assert!(s.values.linepack_balance_error_kg.abs() < 1e-7);
            assert!(s.values.state.cumulative_balance_error_kg.abs() < 1e-7);
        }
    }
    let inlet = runs.map(front_metrics);
    // The increase at fixed step belongs to the adaptation57.md record.
    // Bound each error at the precision of the published table, in kg/s.
    for (error, recorded) in inlet
        .into_iter()
        .zip([0.781050, 0.795407, 0.543981, 0.299167])
    {
        assert!(
            error <= recorded + 0.5e-6,
            "inlet error {error} vs {recorded}"
        );
    }
    assert!(inlet[3] < inlet[2] && inlet[2] < inlet[0]);
    let a = errors(base, &reference.runs[0]);
    let b = errors(fine, &reference.runs[0]);
    println!(
        "ramp max errors [Pa, kg/s, kg] {a:?} -> {b:?}, paired differences {:?}",
        result.differences
    );
    assert!((0..3).all(|i| b[i] < a[i]));
    let gas = IdealGas::with_specific_gas_constant(2200., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(1000.);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let mixed = gazflow_core::transient::simulate(
        &net,
        &ramp,
        &TransientConfig::new(hydraulic),
        &fine.initial,
        24.,
        base.series.model_stamp.clone(),
    );
    assert!(
        mixed
            .unwrap_err()
            .to_string()
            .contains("do not match the mesh")
    );
}

#[test]
fn static_branch_can_prevent_temporal_refinement() {
    let result = run(
        &network(4000., 1000.),
        &schedule(0., 2.),
        1000.,
        2.,
        false,
        None,
        POLICY,
    );
    let Stop::TimeFloor {
        target_s,
        inverse_cfl_s,
        cells,
        ..
    } = result.stop
    else {
        panic!("expected inverse CFL refusal: {:?}", result.stop)
    };
    assert_eq!(result.runs.len(), 1);
    assert_eq!(target_s, 1.);
    assert!(inverse_cfl_s > target_s);
    assert_eq!(cells["line"], 8);
    assert_eq!(cells["side"], 1);
}

#[test]
fn short_algebraic_pipe_keeps_its_momentum_law() {
    let result = run(
        &network(80., 50.),
        &schedule(0., 2.),
        1000.,
        2.,
        false,
        Some(100.),
        POLICY,
    );
    assert!(matches!(result.stop, Stop::RunBudget), "{:?}", result.stop);
    for r in &result.runs {
        assert!(r.indicators["line"].algebraic_momentum);
        assert_eq!(r.cells["line"], 1);
    }
    assert_eq!(result.runs[1].series.accepted_steps, 24);
}

#[test]
fn composition_front_alone_marks_and_replays_the_parcels() {
    let front = schedule(2., 2.)
        .with_injection_composition(vec![InjectionCompositionKnot {
            time_s: 8.,
            injection_composition: [("s".into(), Composition::methane_hydrogen(0.05).unwrap())]
                .into(),
        }])
        .unwrap();
    let result = run(
        &network(4000., 500.),
        &front,
        1000.,
        4.,
        true,
        None,
        RefinementPolicy {
            max_cells: 10,
            pressure_pa: 1e6,
            flow_kg_s: 1e3,
            ..POLICY
        },
    );
    assert!(matches!(result.stop, Stop::RunBudget), "{:?}", result.stop);
    assert_eq!(result.runs[1].cells["line"], 8);
    for r in &result.runs {
        assert!(!r.indicators["line"].manoeuvre);
        assert!((r.indicators["line"].parcel_jump - 0.05).abs() < 1e-9);
        let column = &r.initial.quality.as_ref().unwrap().transport.columns()["line"];
        assert!(
            column
                .parcels()
                .all(|p| p.composition.fraction(Component::Hydrogen) == 0.)
        );
        for s in &r.series.samples {
            let balance = &s.values.quality.as_ref().unwrap().balance;
            assert!(balance.mass_residual_kg().abs() < 1e-7);
            assert!(
                balance
                    .component_residual_moles()
                    .iter()
                    .all(|v| v.abs() < 1e-6)
            );
        }
    }
}

#[test]
fn the_departure_jump_survives_every_replay() {
    let before = schedule(0., 0.).sample(0.).unwrap();
    let after = schedule(0., 2.).sample(8.).unwrap();
    let knots: Vec<_> = [0., 8., 16., 24.]
        .into_iter()
        .map(|time_s| BoundaryKnot {
            time_s,
            conditions: after.clone(),
            transition: Transition::Hold,
        })
        .collect();
    let plan = BoundarySchedule::with_left_limits(
        knots,
        vec![before, after.clone(), after.clone(), after],
    )
    .unwrap();
    let result = run(&network(4000., 500.), &plan, 1000., 2., false, None, POLICY);
    assert!(matches!(result.stop, Stop::RunBudget), "{:?}", result.stop);
    assert_eq!(result.runs.len(), 2);
    for r in &result.runs {
        assert!(r.indicators["line"].manoeuvre);
        assert!(r.initial.pipes["line"].last().unwrap().mass_flow_kg_s.abs() < 1e-10);
        assert!(
            (r.series.samples[0].values.state.pipes["line"]
                .last()
                .unwrap()
                .mass_flow_kg_s
                - 2.)
                .abs()
                < 1e-10
        );
    }
}

#[test]
fn inconsistent_physics_never_produces_a_trajectory() {
    use gazflow_core::options::FrictionLaw;
    let gas = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.).unwrap());
    hydraulic.friction = Some(PipeFriction::Dynamic(FrictionLaw::Hofer));
    let mut study = RefinementStudy {
        network: &network(4000., 500.),
        schedule: &schedule(0., 0.),
        config: &TransientConfig::new(hydraulic),
        model: ModelOptions::default(),
        solver: SolverOptions::default(),
        duration_s: 24.,
    };
    let conflict = study.run(POLICY);
    assert!(conflict.runs.is_empty() && matches!(conflict.stop, Stop::Invalid { .. }));
    study.model.friction = FrictionLaw::Hofer;
    let wrong_eos = study.run(POLICY);
    assert!(wrong_eos.runs.is_empty() && matches!(wrong_eos.stop, Stop::Solver { .. }));
}
