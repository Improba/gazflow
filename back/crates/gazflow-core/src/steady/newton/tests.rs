use super::*;
use crate::assembly::structure;
use crate::gas::composition::{Component, Composition};
use crate::gas::eos::IdealGas;
use crate::network::{Network, SimulationConditions};
use crate::options::ModelOptions;
use crate::steady::SteadyConfig;
use crate::units::Temperature;
use serde_json::json;

thread_local! {
    pub(super) static JACOBIAN_ASSEMBLIES: std::cell::Cell<u32> =
        const { std::cell::Cell::new(0) };
    pub(super) static SCALAR_TRIALS: std::cell::Cell<u32> =
        const { std::cell::Cell::new(0) };
}

#[test]
fn a_cached_transient_factor_uses_one_fresh_jacobian() {
    use crate::options::EosModel;
    use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
    use crate::transient::{TransientConfig, TransientStepper, initial_state};
    use crate::units::MassFlow;

    let (network, mut conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"sink", "kind":"exit", "elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe", "id":"a", "from":"source", "to":"sink", "length_m":1_000.0,
                 "diameter_m":0.75, "roughness_m":0.0001}
            ]
        }, {
            "pressure_pa_abs":{"source":6000000.0},
            "mass_injection_kg_s":{"sink":-50.0}
        }]))
        .unwrap();
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &gas,
        &composition,
        Temperature::from_kelvin(288.0).unwrap(),
    ));
    let stationary = crate::steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&conditions),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut stepper = TransientStepper::new(&network, &config);
    conditions.mass_injection_kg_s.insert(
        "sink".into(),
        MassFlow::from_kg_per_second(-50.1).unwrap(),
    );
    let first = stepper
        .euler(&conditions, &initial, 60.0, stamp(&conditions))
        .unwrap();
    assert!(first.values().numeric_factorizations > 0);
    conditions.mass_injection_kg_s.insert(
        "sink".into(),
        MassFlow::from_kg_per_second(-50.2).unwrap(),
    );
    JACOBIAN_ASSEMBLIES.with(|count| count.set(0));
    let second = stepper
        .euler(&conditions, &first.values().state, 60.0, stamp(&conditions))
        .unwrap();
    assert_eq!(second.values().numeric_factorizations, 0);
    assert_eq!(JACOBIAN_ASSEMBLIES.with(|count| count.get()), 1);
}

#[test]
fn pseudo_time_recovers_and_checks_the_undamped_equations() {
    let (network, conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"sink", "kind":"exit", "elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe", "id":"a", "from":"source", "to":"sink", "length_m":25000.0,
                 "diameter_m":0.75, "roughness_m":0.0001}
            ]
        }, {
            "pressure_pa_abs":{"source":6000000.0},
            "mass_injection_kg_s":{"sink":-50.0}
        }]))
        .unwrap();
    let structure = structure::build(&network, &conditions).unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config =
        SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    let system = System::prepare(
        &network,
        &structure,
        &config,
        &ModelOptions::default(),
        &conditions,
    )
    .unwrap();
    let options = SolverOptions::default();
    let symbolic = Some(
        FaerSparseLu
            .analyze(system.pattern.as_ref().unwrap())
            .unwrap(),
    );
    // Start deliberately away from the steady solution, with low pressure and reversed flow.
    let mut solver = Newton {
        time: TimeTerm::Steady,
        read_modes: None,
        numeric: None,
        reuse_numeric: false,
        refine: false,
        verify: false,
        used_cached_direction: false,
        trial: policy::Trial::default(),
        factorizations: 0,
        system: &system,
        options: &options,
        state: vec![0.4, -0.5],
        iteration: 0,
        floating: FloatingState::default(),
        symbolic,
        eval: system.evaluation(),
        trial_eval: system.evaluation(),
        trial_state: vec![0.0; system.dimension()],
        step_start: Vec::new(),
    };
    let report = ptc::recover(
        &mut solver,
        Failure {
            reason: "forced globalization".into(),
            report: unavailable_report(),
        },
    )
    .unwrap_or_else(|failure| panic!("{}", failure.reason));
    assert!(report.iterations > 0);
    let (_, unchecked) = solver.steady_residual().unwrap();
    assert!(converged(&unchecked, &options));
    assert!((solver.state[1] - 1.0).abs() <= options.continuity_tolerance);
}

#[test]
fn pseudo_time_can_open_a_blocked_loaded_zone_without_restarting_cold() {
    let (network, conditions): (Network, SimulationConditions) = serde_json::from_value(json!([{
        "nodes": [
            {"id":"source", "kind":"entry", "elevation_m":0.0},
            {"id":"middle", "kind":"interior", "elevation_m":0.0},
            {"id":"exit", "kind":"exit", "elevation_m":0.0}
        ],
        "edges": [
            {"kind":"regulator", "id":"a", "from":"source", "to":"middle", "pressure_set_pa_abs":3000000.0},
            {"kind":"regulator", "id":"b", "from":"middle", "to":"exit", "pressure_set_pa_abs":3500000.0}
        ]
    }, {
        "pressure_pa_abs":{"source":7000000.0},
        "mass_injection_kg_s":{"exit":-3.0}
    }])).unwrap();
    let structure = structure::build(&network, &conditions).unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config =
        SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    let system = System::prepare(
        &network,
        &structure,
        &config,
        &ModelOptions::default(),
        &conditions,
    )
    .unwrap();
    let options = SolverOptions::default();
    let symbolic = Some(
        FaerSparseLu
            .analyze(system.pattern.as_ref().unwrap())
            .unwrap(),
    );
    let warm = WarmStart {
        pressure_pa_abs: [("middle".into(), 7_500_000.0), ("exit".into(), 3_500_000.0)].into(),
        mass_flow_kg_s: [("a".into(), 0.0), ("b".into(), 3.0)].into(),
        ..WarmStart::default()
    };
    let mut solver = Newton {
        time: TimeTerm::Steady,
        read_modes: None,
        numeric: None,
        reuse_numeric: false,
        refine: false,
        verify: false,
        used_cached_direction: false,
        trial: policy::Trial::default(),
        factorizations: 0,
        system: &system,
        options: &options,
        state: init::initial_state(&system, symbolic.as_ref(), Some(&warm)),
        iteration: 0,
        floating: FloatingState::default(),
        symbolic,
        eval: system.evaluation(),
        trial_eval: system.evaluation(),
        trial_state: vec![0.0; system.dimension()],
        step_start: Vec::new(),
    };
    let attempt = solver.stage(None, options.max_iterations);
    let report = solver
        .globalize(attempt)
        .unwrap_or_else(|failure| panic!("{}", failure.reason));
    assert!(converged(&report, &options));
    assert!(report.iterations > 0);
    for point in ["middle", "exit"] {
        let column = system
            .points
            .iter()
            .find(|candidate| candidate.id.as_ref() == point)
            .unwrap()
            .column
            .unwrap();
        assert!((solver.state[column] * system.pressure_ref - 3_000_000.0).abs() < 0.1);
    }
}

#[test]
fn refinement_requires_a_measurable_decrease_in_merit() {
    assert!(improves_merit(&[1.0], &[0.0]));
    assert!(!improves_merit(&[1.0], &[1.0]));
    assert!(!improves_merit(&[1.0], &[f64::NAN]));
    assert!(!improves_merit(&[f64::MAX], &[1.0]));
    assert!(!improves_merit(&[1e-160], &[0.0]));
    assert!(!improves_merit(&[1e-200], &[0.0]));
}

fn resting_box(check: impl FnOnce(&System<'_>, Vec<f64>, TimeTerm<'_>)) {
    use crate::elements::pipe::PipeFriction;
    use crate::transient::{TransientConfig, TransientState, integrator::StageScheme};

    let (network, conditions, previous): (Network, SimulationConditions, TransientState) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"a","kind":"entry","elevation_m":0.0},
                {"id":"b","kind":"exit","elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe","id":"p","from":"a","to":"b","length_m":200.0,
                "diameter_m":0.6,"roughness_m":0.0}
            ]
        }, {"pressure_pa_abs":{"a":3e6}}, {
            "pressure_pa_abs":{"a":3e6,"b":3e6},
            "element_inlet_flow_kg_s":{"p":0.0},
            "pipes":{"p":[
                {"pressure_pa_abs":3e6,"density_kg_m3":20.0,"mass_flow_kg_s":0.0},
                {"pressure_pa_abs":3e6,"density_kg_m3":20.0,"mass_flow_kg_s":0.0}
            ]}
        }]))
        .unwrap();
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let config = TransientConfig::new(hydraulic);
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    let system = System::prepare_transient(
        &network,
        &topology,
        &config,
        &ModelOptions::default(),
        &conditions,
        &previous,
        None,
        None,
    )
    .unwrap();
    let (seed, old) = system.transient_seed(&previous).unwrap();
    let forcing = system
        .transient_forcing(&old, 30., StageScheme::Euler, None)
        .unwrap();
    check(&system, seed, TimeTerm::Implicit { forcing: &forcing });
}

#[test]
fn one_cell_momentum_defect_has_the_predicted_flow_amplification() {
    resting_box(|system, seed, time| {
        let options = SolverOptions::default();
        let symbolic = analyze(system).unwrap_or_else(|e| panic!("{}", e.reason));
        let mut solver = Newton::new(system, &options, symbolic, time, seed, None);
        solver
            .assemble_current(NcpMethod::Min, None, true, 0.)
            .unwrap_or_else(|e| panic!("{}", e.reason));
        // Inject a unit right-hand side only in the normalized momentum
        // equation. Neither the load nor the mass equation changes.
        assert_eq!(solver.eval.residual, [0.; 3]);
        solver.eval.residual[1] = -1.;
        let delta = solver.direction().unwrap();
        let c = (500_f64 * 300.).sqrt();
        let theta = 200. / (2. * c * 30.);
        let beta = std::f64::consts::PI * 0.3_f64.powi(2) * 3e6 / c;
        let pressure = -0.5 / (1. + theta * theta);
        let flow = beta * theta * pressure;
        assert!((delta[0] - pressure).abs() <= 16. * f64::EPSILON);
        assert!((delta[1] / flow - 1.).abs() <= 16. * f64::EPSILON);
        assert_eq!(delta[2], 0.);
    });
}

#[test]
fn implicit_refinement_keeps_a_converged_state_when_the_trial_is_worse() {
    resting_box(|system, mut seed, time| {
        let inlet = system.pressure_count;
        let error = 8.0 * f64::EPSILON;
        seed[inlet] = error;
        for (tolerance, expected_steps) in [
            (1e-8, 0),
            (65.0 * f64::EPSILON, 0),
            (64.0 * f64::EPSILON, 1),
        ] {
            let options = SolverOptions {
                relative_tolerance: tolerance,
                max_iterations: 1,
                ..Default::default()
            };
            let symbolic = analyze(system).unwrap_or_else(|e| panic!("{}", e.reason));
            let mut solver = Newton::new(system, &options, symbolic, time, seed.clone(), None);
            let report = solver
                .stage(None, 1)
                .unwrap_or_else(|e| panic!("{}", e.reason));
            assert!(converged(&report, &options));
            assert_eq!(report.iterations, expected_steps);
            assert_eq!(solver.factorizations, 1);
            if expected_steps == 0 {
                assert_eq!(solver.state, seed);
                continue;
            }
            assert!(solver.state[inlet].abs() < error);
            let accepted = solver.state.clone();
            let residual = solver.eval.residual.clone();
            let mut wrong = vec![0.0; seed.len()];
            wrong[inlet] = error;
            assert!(solver.refine_endpoint(&wrong, error).is_none());
            assert_eq!(solver.state, accepted);
            assert_eq!(solver.eval.residual, residual);
        }
    });
}

#[test]
fn opt_in_correction_preserves_the_budget_and_uses_current_factors() {
    resting_box(|system, mut seed, time| {
        let inlet = system.pressure_count;
        // At rest a tiny uniform flow is strictly resolvable in the outlet
        // equation. It already passes the ordinary dimensionless mass floor.
        // Compare the same seed twice to exercise both cold and warm caches.
        let options = SolverOptions {
            max_iterations: 1,
            ..Default::default()
        };
        seed[inlet..].fill(f64::EPSILON);
        use crate::transient::NewtonPolicy;
        for policy in [NewtonPolicy::Reference, NewtonPolicy::Refine, NewtonPolicy::Verify] {
            let mut cache = TransientLinearCache::with_policy(policy);
            for cold in [true, false] {
                let solved = solve_step(
                    system,
                    StepSeed {
                        initial: seed.clone(),
                        correction: None,
                    },
                    time,
                    &options,
                    &mut cache,
                    LinearizationContext {
                        seconds: 30.,
                        model: ModelOptions::default(),
                        pressure_ref: system.pressure_ref,
                        flow_ref: system.flow_ref,
                        slot: 0,
                    },
                    &|_| None,
                )
                .unwrap_or_else(|e| panic!("{}", e.reason));
                let refining = policy == NewtonPolicy::Refine;
                assert!(converged(&solved.report, &options));
                assert_eq!(solved.report.iterations, u32::from(refining));
                let fresh = cold || policy != NewtonPolicy::Reference;
                assert_eq!(solved.factorizations, u32::from(fresh));
                if refining {
                    assert!(solved.state[inlet..].iter().all(|q| q.abs() < f64::EPSILON));
                } else {
                    assert_eq!(solved.state, seed);
                }
            }
        }
    });
}

#[test]
fn verify_requires_a_tangent_only_for_a_nonzero_residual() {
    resting_box(|system, mut seed, time| {
        let options = SolverOptions::default();
        for flow in [0., f64::EPSILON] {
            seed[system.pressure_count..].fill(flow);
            let mut solver = Newton::new(system, &options, None, time, seed.clone(), None);
            solver.verify = true;
            let result = solver.stage(None, 1);
            assert_eq!(result.is_ok(), flow == 0.);
            assert_eq!(solver.iteration, 0);
            assert_eq!(solver.factorizations, 0);
        }
    });
}

#[test]
fn verify_checks_the_endpoint_after_damping_even_at_the_update_limit() {
    resting_box(|system, mut seed, time| {
        // Construct a stale LU by rescaling its two flow columns. In units
        // of the step tolerance the proposed flow change is (-0.2, 1.95).
        // The merit increases on a full update and decreases at half length.
        // Set the synthetic mass test between the initial and trial defects.
        let options = SolverOptions {
            continuity_tolerance: 1e-5,
            max_iterations: 1,
            ..Default::default()
        };
        let tol = options.relative_tolerance;
        let inlet = system.pressure_count;
        seed[inlet..].copy_from_slice(&[1.5 * tol, -0.1 * tol]);
        for verify in [false, true] {
            let symbolic = analyze(system).unwrap_or_else(|e| panic!("{}", e.reason));
            let mut solver = Newton::new(system, &options, symbolic, time, seed.clone(), None);
            solver.verify = verify;
            let initial = solver
                .assemble_current(NcpMethod::Min, None, true, 0.)
                .unwrap_or_else(|e| panic!("{}", e.reason));
            assert!(!solver.residual_converged(&initial));
            let pattern = system.pattern.as_ref().unwrap();
            let offsets = pattern.col_offsets();
            let mut matrix = solver.eval.jacobian.clone();
            for (col, factor) in [(inlet, 7.5), (inlet + 1, 1. / 19.5)] {
                for value in &mut matrix[offsets[col]..offsets[col + 1]] {
                    *value *= factor;
                }
            }
            let lu = FaerSparseLu
                .factorize(solver.symbolic.as_ref().unwrap(), pattern, &matrix)
                .unwrap();
            #[cfg(feature = "c12-prefix")]
            let lu = std::sync::Arc::new(lu);
            solver.numeric = Some(lu);
            let result = solver.stage(None, 1);
            assert_eq!(solver.iteration, 1);
            assert!((solver.state[inlet] / tol - 1.4).abs() < 1e-10);
            assert!((solver.state[inlet + 1] / tol - 0.875).abs() < 1e-10);
            if verify {
                let failure = result.unwrap_err();
                assert!(solver.residual_converged(&failure.report));
                assert!((failure.report.scaled_step / tol - 1.4).abs() < 1e-10);
                assert_eq!(solver.factorizations, 1);
            } else {
                let report = result.unwrap_or_else(|e| panic!("{}", e.reason));
                assert!((report.scaled_step / tol - 0.975).abs() < 1e-10);
            }
        }
    });
}

#[test]
fn line_search_limits_a_negative_pressure_trial() {
    let pressure = [1.0, 0.1];
    let direction = [-20.0, -0.5];
    let floor = 0.01;
    let alpha = positive_step(&pressure, &direction, floor);
    assert!(alpha < 0.05);
    assert!(
        pressure
            .iter()
            .zip(direction)
            .all(|(&p, d)| p + alpha * d > floor)
    );
}
