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
    linalg::{FaerSparseLu, SparseSolver},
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
    first.schedule.record(0, 3, false, Trial::default());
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
fn auto_learns_repeated_ranks_and_suspends_wasteful_trials() {
    let observe = |history, updates| Trial::adaptive(history).next(updates);
    let first = observe(History::default(), 2);
    assert_eq!(Trial::adaptive(first).target, 0);
    let mut trial = Trial::adaptive(observe(first, 2));
    assert_eq!(trial.target, 2);
    trial.differentiated(true);
    let good = trial.next(2);
    assert_eq!(good.credit, 2);
    let mut early = Trial::adaptive(good);
    early.differentiated(false);
    let suspended = early.next(4);
    assert_eq!(Trial::adaptive(suspended).target, 0);
    assert_eq!(Trial::adaptive(observe(suspended, 4)).target, 4);
    let mut unstable = good;
    for rank in [1, 2, 1, 2, 1, 2] {
        unstable = observe(unstable, rank);
    }
    assert_eq!(unstable.credit, -2);
    assert_eq!(Trial::adaptive(unstable).target, 0);
    let mut lost = Trial::adaptive(good);
    lost.interrupt();
    assert_eq!(lost.target, 0);
    assert_eq!(lost.next(2).last_updates, 0);
    assert_eq!(observe(good, 0).last_updates, 0);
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
    assert_eq!(Policy::default(), Policy::Auto);
    assert_eq!(config.newton_policy, Policy::Auto);
    let mut baseline = config.clone();
    baseline.newton_policy = Policy::Reference;
    let model = ModelOptions::default();
    let options = SolverOptions {
        integrator: Integrator::TrBdf2,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions, model| {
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
        stamp(&conditions, model),
    )
    .unwrap();
    let raw = initial_state(&network, &config, &steady).unwrap();
    let initial = raw.with_temperature_offsets();
    conditions
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-50.1).unwrap());
    // Each stage must learn from compatible solves again after a restart.
    for (policy, pipe_storage) in [
        (Policy::Predict, PipeStorage::ThermalRelaxation),
        (Policy::Auto, PipeStorage::ThermalRelaxation),
        (Policy::Auto, PipeStorage::Isothermal),
    ] {
        let stamp = stamp(
            &conditions,
            ModelOptions {
                pipe_storage,
                ..model
            },
        );
        let mut prediction = config.clone();
        if policy == Policy::Predict {
            prediction.newton_policy = policy;
        }
        let mut reference = TransientStepper::new(&network, &baseline);
        let mut candidate = TransientStepper::new(&network, &prediction);
        let probes = |stepper: &mut TransientStepper<'_, '_>| {
            let count = &super::super::tests::SCALAR_TRIALS;
            count.with(|n| n.set(0));
            let result = stepper
                .tr_bdf2(
                    &conditions,
                    &conditions,
                    &raw,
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
            for round in 0..6 {
                let (expected, full) = probes(&mut reference);
                let (actual, left) = probes(&mut candidate);
                assert_eq!(actual, expected);
                if round == 0 || (round == 1 && policy == Policy::Auto) {
                    assert_eq!(left, full);
                } else if round == 5 {
                    assert!(left < full, "{policy:?}, {pipe_storage:?}");
                }
            }
            candidate.reset_factors();
            reference.reset_factors();
        }
        if policy == Policy::Auto && pipe_storage == PipeStorage::ThermalRelaxation {
            // Equal results alone would not demonstrate that the scheduler
            // was disabled. Compare the work on a warmed cache as well.
            let check_fallback = |candidate: &TransientConfig<'_>| {
                let mut control = candidate.clone();
                control.newton_policy = Policy::Reference;
                let mut a = TransientStepper::new(&network, candidate);
                let mut b = TransientStepper::new(&network, &control);
                for _ in 0..6 {
                    assert_eq!(probes(&mut a), probes(&mut b));
                }
            };
            let mut exact = config.clone();
            exact.exact_relaxed_storage = true;
            check_fallback(&exact);
            for factor in [0., f64::INFINITY] {
                let mut limit = config.clone();
                limit.exchange_time_factor = factor;
                check_fallback(&limit);
            }
            let mut override_law = config.clone();
            override_law.hydraulic.friction = Some(crate::elements::pipe::PipeFriction::Dynamic(
                FrictionLaw::ColebrookWhite,
            ));
            check_fallback(&override_law);
            let mut viscosity = config.clone();
            viscosity.hydraulic.constant_viscosity_pa_s = Some(1.1e-5);
            check_fallback(&viscosity);
            let adjustments = Default::default();
            let mut calibrated = config.clone();
            calibrated.hydraulic.pipe_adjustments = Some(&adjustments);
            check_fallback(&calibrated);
            #[cfg(feature = "c12-prefix")]
            {
                use crate::transient::prefix::C12Prefix;
                let session = std::sync::Mutex::new(C12Prefix::new(
                    true,
                    Fingerprint::from_bytes(b"cache guard"),
                ));
                let mut prefixed = config.clone();
                prefixed.prefix = Some(&session);
                check_fallback(&prefixed);
            }
        }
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

    // A cached 4 J generates roughly one quarter of a Newton step.
    // Armijo accepts it, but a residual ratio near 3/4 loses contraction.
    // Test a prediction on that very trial, then one due after the loss.
    let slow = |policy, target| {
        let mut cache = TransientLinearCache::with_policy(policy);
        let scheme = StageScheme::Trapezoidal;
        let (_, jacobian, _) = run(&mut cache, scheme, 30.);
        let scaled: Vec<_> = jacobian.iter().map(|x| 4. * x).collect();
        let factors = FaerSparseLu
            .factorize(
                cache.symbolic.as_ref().unwrap(),
                cache.pattern.as_ref().unwrap(),
                &scaled,
            )
            .unwrap();
        #[cfg(feature = "c12-prefix")]
        let factors = std::sync::Arc::new(factors);
        cache.numeric[0] = Some(factors);
        if policy == Policy::Auto {
            cache.schedule.history[0] = History {
                last_updates: target,
                credit: 2,
                ..Default::default()
            };
        }
        let result = run(&mut cache, scheme, 30.);
        assert!(result.0.factorizations > 0);
        assert_eq!(cache.schedule.history[0].last_updates, 0);
        assert_eq!(cache.schedule.history[0].credit, 0);
        result
    };
    let (reference, jacobian, probes) = slow(Policy::Reference, 0);
    for target in [1, 3] {
        let (actual, tangent, count) = slow(Policy::Auto, target);
        assert_eq!(actual.state, reference.state);
        assert_eq!(actual.report, reference.report);
        assert_eq!(actual.factorizations, reference.factorizations);
        assert_eq!(tangent, jacobian);
        assert_eq!(count + u32::from(target == 1), probes);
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
    renewal.record(1, EXTRA_UPDATES + 2, false, Trial::default());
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
                eos: EosModel::IdealGas,
                ..model
            },
            ModelOptions {
                friction: FrictionLaw::Hofer,
                ..model
            },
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
            for policy in [Policy::Predict, Policy::Auto] {
                if policy == Policy::Auto && excluded.pipe_storage.is_isothermal() {
                    continue;
                }
                let mut schedule = Schedule::new(policy);
                schedule.history.fill(History {
                    last_updates: 3,
                    credit: 2,
                    ..Default::default()
                });
                assert!(!schedule.prepare(
                    &mut solver,
                    LinearizationContext {
                        model: excluded,
                        ..context
                    },
                ));
                assert_eq!(solver.trial.target, 0);
                assert_eq!(schedule.history[slot].last_updates, 0);
                if policy == Policy::Auto {
                    assert!(schedule.history.iter().all(|h| h.credit == 0 && h.last_updates == 0));
                }
            }
        }
        renewal.prepare(&mut solver, context);
        assert_eq!(solver.numeric.is_none(), expected_refresh);
    }
}

#[test]
fn retained_regulator_and_euler_clear_both_auto_ranks() {
    // Prepare the same tabulated pipes with and without a regulator.
    // No Newton solve is needed to test the dispatch on the assembled laws.
    let mixture = Composition::pure(Component::Methane);
    let t = Temperature::from_kelvin(288.15).unwrap();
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
    hydraulic.table = Some((&table, &[1.]));
    let config = TransientConfig::new(hydraulic);
    let pipe = |id, from, to| {
        json!({"kind":"pipe", "id":id, "from":from, "to":to, "length_m":2000.0,
               "diameter_m":0.75, "roughness_m":0.0001})
    };
    for active in [false, true] {
        let first = if active {
            json!({"kind":"regulator", "id":"r", "from":"a", "to":"b"})
        } else {
            pipe("r", "a", "b")
        };
        let network: Network = serde_json::from_value(json!({
            "nodes": [
                {"id":"a", "kind":"entry", "elevation_m":0.0},
                {"id":"b", "kind":"interior", "elevation_m":0.0},
                {"id":"c", "kind":"exit", "elevation_m":0.0}
            ],
            "edges":[first, pipe("p", "b", "c")]
        }))
        .unwrap();
        let mut controls = json!({
            "pressure_pa_abs":{"a":6e6}, "mass_injection_kg_s":{"c":-10.0}
        });
        if active {
            controls["regulation"] = json!({
                "r":{"command":"in_service", "pressure_setpoint_pa_abs":4.5e6,
                     "flow_setpoint_kg_s":50.0}
            });
        }
        let conditions = serde_json::from_value(controls).unwrap();
        let topology = structure::build_transient(&network, &conditions, true).unwrap();
        let initial = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":6e6}, "element_inlet_flow_kg_s":{}, "pipes":{}
        }))
        .unwrap();
        let model = ModelOptions::default();
        let system = System::prepare_transient(
            &network, &topology, &config, &model, &conditions, &initial, None, None,
        )
        .unwrap();
        assert_eq!(system.has_active(), active);
        assert_eq!(Schedule::new(Policy::Refine).refines(&system), !active);
        assert!(!Schedule::new(Policy::Auto).refines(&system));
        assert_eq!(Schedule::new(Policy::Verify).verifies(&system), !active);
        assert!(!Schedule::new(Policy::Auto).verifies(&system));
        let context = LinearizationContext {
            seconds: 30.,
            model,
            pressure_ref: system.pressure_ref,
            flow_ref: system.flow_ref,
            slot: 0,
        };
        for integrator in [Integrator::TrBdf2, Integrator::ImplicitEuler] {
            let options = SolverOptions {
                integrator,
                ..Default::default()
            };
            let mut solver = Newton::new(&system, &options, None, TimeTerm::Steady, vec![], None);
            let mut schedule = Schedule::new(config.newton_policy);
            schedule.history.fill(History {
                last_updates: 2,
                credit: 2,
                ..Default::default()
            });
            let learn = !active && integrator == Integrator::TrBdf2;
            assert_eq!(schedule.prepare(&mut solver, context), learn);
            assert_eq!(solver.trial.target, 0);
            if !learn {
                assert!(schedule.history.iter().all(|h| h.credit == 0 && h.last_updates == 0));
            }
        }
    }
}
