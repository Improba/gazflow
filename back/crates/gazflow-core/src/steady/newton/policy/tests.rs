use super::*;
use crate::{
    assembly::{
        structure,
        system::{System, TimeTerm},
    },
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Network, SimulationConditions},
    options::{ModelOptions, SolverOptions},
    result::{Fingerprint, ModelStamp},
    steady::{
        self, SteadyConfig,
        newton::{StepSeed, TransientLinearCache, solve_step},
    },
    transient::{
        TransientConfig, TransientStepper, initial_state,
        integrator::{IMPLICIT_WEIGHT, StageScheme},
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

#[test]
fn history_is_local_to_the_cache_and_stage() {
    let mut first = TransientLinearCache::with_policy(Policy::Predict);
    first.schedule.record(0, 3, false);
    let second = TransientLinearCache::with_policy(Policy::Predict);
    assert_eq!(first.schedule.history[0].last_updates, 3);
    assert_eq!(first.schedule.history[1].last_updates, 0);
    assert_eq!(second.schedule.history[0].last_updates, 0);
    assert_eq!(
        TransientLinearCache::default().schedule.policy,
        Policy::Reference
    );
}

#[test]
fn terminal_trial_matches_fresh_jacobian_and_refresh_respects_the_stage() {
    let (network, mut conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"a", "kind":"entry", "elevation_m":0.0},
                {"id":"b", "kind":"exit", "elevation_m":10.0}
            ],
            "edges": [
                {"kind":"pipe", "id":"p", "from":"a", "to":"b", "length_m":2000.0,
                 "diameter_m":0.75, "roughness_m":0.0001}
            ]
        }, {
            "pressure_pa_abs":{"a":6000000.0},
            "mass_injection_kg_s":{"b":-50.0}
        }]))
        .unwrap();
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![mixture],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &mixture, t);
    hydraulic.max_cell_length_m = Some(500.);
    hydraulic.table = Some((&table, &[1.]));
    let config = TransientConfig::new(hydraulic);
    let model = ModelOptions::default();
    let options = SolverOptions {
        integrator: Integrator::TrBdf2,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            model,
            options,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            table.evaluation(),
        )
        .unwrap()
    };
    let steady = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&conditions),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &steady)
        .unwrap()
        .with_temperature_offsets();
    conditions
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-50.1).unwrap());
    // A public stepper restart clears both stages and retains the policy. Repeat
    // the same forcing and initial state to isolate Newton from the controller.
    let stamp = stamp(&conditions);
    let mut prediction = config.clone();
    prediction.newton_policy = Policy::Predict;
    let mut reference = TransientStepper::new(&network, &config);
    let mut candidate = TransientStepper::new(&network, &prediction);
    let probes = |stepper: &mut TransientStepper<'_, '_>| {
        let count = &super::super::tests::SCALAR_TRIALS;
        count.with(|n| n.set(0));
        let result = stepper
            .tr_bdf2(
                &conditions,
                &conditions,
                &initial,
                30. / IMPLICIT_WEIGHT,
                stamp.clone(),
            )
            .unwrap();
        (
            serde_json::to_vec(result.values()).unwrap(),
            count.with(|n| n.get()),
        )
    };
    for _ in 0..2 {
        for round in 0..3 {
            let (expected, full) = probes(&mut reference);
            let (actual, left) = probes(&mut candidate);
            assert_eq!(actual, expected);
            if round == 0 {
                assert_eq!(left, full);
            } else if round == 2 {
                assert!(left < full);
            }
        }
        candidate.reset_factors();
        reference.reset_factors();
    }
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    let system = System::prepare_transient(
        &network,
        &topology,
        &config,
        &model,
        &conditions,
        &initial,
        None,
        None,
    )
    .unwrap();
    let (seed, old) = system.transient_seed(&initial).unwrap();
    let run = |cache: &mut TransientLinearCache, scheme: StageScheme<'_>, seconds| {
        super::super::tests::SCALAR_TRIALS.with(|count| count.set(0));
        let mut options = options;
        if matches!(scheme, StageScheme::Euler) {
            options.integrator = Integrator::ImplicitEuler;
        }
        let slot = usize::from(matches!(scheme, StageScheme::Bdf { .. }));
        let context = LinearizationContext {
            seconds,
            model,
            pressure_ref: system.pressure_ref,
            flow_ref: system.flow_ref,
            slot,
        };
        let mut forcing = system
            .transient_forcing(&old, seconds, scheme, cache.previous(&system))
            .unwrap();
        system
            .relax_storage(
                &old,
                &mut forcing,
                scheme.elapsed_seconds(seconds),
                1.,
                false,
                None,
            )
            .unwrap();
        let solved = solve_step(
            &system,
            StepSeed {
                initial: seed.clone(),
                correction: None,
            },
            TimeTerm::Implicit { forcing: &forcing },
            &options,
            cache,
            context,
            &|_| None,
        )
        .unwrap_or_else(|failure| panic!("{}", failure.reason));
        let jacobian = cache.previous(&system).unwrap().jacobian.clone();
        let scalar = super::super::tests::SCALAR_TRIALS.with(|count| count.replace(0));
        (solved, jacobian, scalar)
    };
    let mut control = TransientLinearCache::default();
    let mut cache = TransientLinearCache::with_policy(Policy::Predict);
    for scheme in [
        StageScheme::Trapezoidal,
        StageScheme::Bdf { initial: &initial },
    ] {
        let slot = usize::from(matches!(scheme, StageScheme::Bdf { .. }));
        // Independent, interleaved trajectories. Warm the cached directions
        // once before checking the prediction learned from a reused solve.
        for round in 0..6 {
            let seconds = if round == 5 { 60. } else { 30. };
            match round {
                3 => cache.schedule.history[slot].last_updates = 1,
                4 => cache.schedule.history[slot].last_updates = u32::MAX,
                _ => {}
            }
            let (reference, jacobian, probes) = run(&mut control, scheme, seconds);
            let (candidate, actual, remaining) = run(&mut cache, scheme, seconds);
            assert_eq!(candidate.factorizations, reference.factorizations);
            assert_eq!(candidate.state, reference.state);
            assert_eq!(candidate.report, reference.report);
            assert_eq!(actual, jacobian);
            assert_eq!(control.schedule.history[slot].last_updates, 0);
            match round {
                0 | 5 => {
                    // A step ratio of two invalidates the factors and prediction.
                    assert!(candidate.factorizations > 0);
                    assert_eq!(remaining, probes);
                }
                2 => {
                    assert_eq!(candidate.factorizations, 0);
                    assert_eq!(remaining + 1, probes);
                }
                4 => assert_eq!(remaining, probes),
                _ => {}
            }
        }
    }

    // The first trapezoid after Euler could reuse the 30 s factors for a
    // 100 s TR-BDF2 step. Neither policy should learn from the Euler solve.
    let (restart, _, _) = run(&mut cache, StageScheme::Euler, 30.);
    assert!(restart.report.iterations > 0);
    let euler = cache.context[0].unwrap();
    let trapezoid = LinearizationContext {
        seconds: IMPLICIT_WEIGHT * 100.,
        ..euler
    };
    assert!(euler.compatible_with(trapezoid));
    assert_eq!(cache.schedule.history[0].last_updates, 0);
    assert_eq!(cache.schedule.history[0].excess, 0);

    let mut renewal = Schedule::new(Policy::Refresh);
    renewal.record(1, EXTRA_UPDATES + 2, false);
    for (slot, expected_refresh) in [(0, false), (1, true)] {
        let mut solver = Newton::new(
            &system,
            &options,
            None,
            TimeTerm::Steady,
            seed.clone(),
            None,
        );
        solver.numeric = cache.numeric[slot].take();
        assert!(solver.numeric.is_some());
        let context = cache.context[slot].unwrap();
        for excluded in [
            ModelOptions {
                quality: true,
                ..model
            },
            ModelOptions {
                thermal: true,
                ..model
            },
            ModelOptions {
                convective_term: true,
                ..model
            },
            ModelOptions {
                pipe_storage: PipeStorage::Isothermal,
                ..model
            },
            ModelOptions {
                pipe_storage: PipeStorage::Isentropic,
                ..model
            },
        ] {
            cache.schedule.record(slot, 3, false);
            assert!(!cache.schedule.prepare(
                &mut solver,
                LinearizationContext {
                    model: excluded,
                    ..context
                },
            ));
            assert_eq!(solver.predict_update, 0);
            assert_eq!(cache.schedule.history[slot].last_updates, 0);
        }
        renewal.prepare(&mut solver, context);
        assert_eq!(solver.numeric.is_none(), expected_refresh);
    }
}
