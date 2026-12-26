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
        newton::{TransientLinearCache, solve_step},
    },
    transient::{
        TransientConfig, initial_state,
        integrator::{IMPLICIT_WEIGHT, StageScheme},
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

#[test]
fn experiment_is_local_to_one_cache_and_starts_without_history() {
    let mut first = TransientLinearCache::default().with_experiment(Policy::Predict);
    first.experiment.record(0, 3, false);
    let second = TransientLinearCache::default().with_experiment(Policy::Refresh);
    assert_eq!(first.experiment.policy, Policy::Predict);
    assert_eq!(first.experiment.history[0].last_updates, 3);
    assert_eq!(second.experiment.policy, Policy::Refresh);
    assert_eq!(second.experiment.history[0].last_updates, 0);
    assert_eq!(TransientLinearCache::default().experiment.policy, Policy::Reference);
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
    let stamp = ModelStamp::new(
        model,
        options,
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        table.evaluation(),
    )
    .unwrap();
    let steady = steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap();
    let initial = initial_state(&network, &config, &steady)
        .unwrap()
        .with_temperature_offsets();
    conditions
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-50.1).unwrap());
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
    let mut cache = TransientLinearCache::default();
    let mut run = |policy, scheme: StageScheme<'_>, seconds| {
        cache.experiment.policy = policy;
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
            seed.clone(),
            TimeTerm::Implicit { forcing: &forcing },
            &options,
            &mut cache,
            context,
            &|_| None,
        )
        .unwrap_or_else(|failure| panic!("{}", failure.reason));
        let jacobian = cache.previous(&system).unwrap().jacobian.clone();
        let scalar = super::super::tests::SCALAR_TRIALS.with(|count| count.replace(0));
        (solved, jacobian, scalar)
    };
    for scheme in [
        StageScheme::Trapezoidal,
        StageScheme::Bdf { initial: &initial },
    ] {
        let (cold, _, _) = run(Policy::Reference, scheme, 30.);
        assert_eq!(cold.factorizations, 1);
        let (reference, jacobian, probes) = run(Policy::Reference, scheme, 30.);
        let (candidate, actual, remaining) = run(Policy::Predict, scheme, 30.);
        assert_eq!(candidate.factorizations, 0);
        assert_eq!(candidate.state, reference.state);
        assert_eq!(candidate.report.iterations, reference.report.iterations);
        assert_eq!(
            candidate.report.scaled_residual,
            reference.report.scaled_residual
        );
        assert_eq!(actual, jacobian);
        assert_eq!(remaining + 1, probes);
        // A step ratio of two invalidates the factors and the prediction.
        let (changed, _, _) = run(Policy::Predict, scheme, 60.);
        assert!(changed.factorizations > 0);
    }

    // The first trapezoid after Euler could reuse the 30 s factors for a
    // 100 s TR-BDF2 step. Neither policy should learn from the Euler solve.
    let (restart, _, _) = run(Policy::Predict, StageScheme::Euler, 30.);
    assert!(restart.report.iterations > 0);
    let euler = cache.context[0].unwrap();
    let trapezoid = LinearizationContext {
        seconds: IMPLICIT_WEIGHT * 100.,
        ..euler
    };
    assert!(euler.compatible_with(trapezoid));
    assert_eq!(cache.experiment.history[0].last_updates, 0);
    assert_eq!(cache.experiment.history[0].excess, 0);

    cache.experiment.policy = Policy::Refresh;
    cache.experiment.record(1, EXTRA_UPDATES + 2, false);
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
        cache
            .experiment
            .prepare(&mut solver, cache.context[slot].unwrap());
        assert_eq!(solver.numeric.is_none(), expected_refresh);
    }
}
