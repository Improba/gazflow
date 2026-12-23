//! Exercise the quality field through the same hydraulic and scheduled entry points as a study.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{
        CompositionCoupling, EosModel, Integrator, ModelOptions, SolverOptions, StepControl,
    },
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, AssemblyMode, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientResult, TransientState,
        Transition, initial_state,
        integrator::{TR_BDF2_GAMMA, tr_bdf2_mass_weights},
        simulate, step_euler, step_tr_bdf2,
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn fixture() -> (Network, SimulationConditions) {
    let network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":1_000.0,
             "diameter_m":0.8,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let conditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6},
        "mass_injection_kg_s":{"b":-2.0}
    }))
    .unwrap();
    (network, conditions)
}

fn stamp(
    network: &Network,
    conditions: &SimulationConditions,
    quality: bool,
    integrator: Integrator,
    step_control: StepControl,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            quality,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            step_control,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn with_solver(model: &ModelStamp, change: impl FnOnce(&mut SolverOptions)) -> ModelStamp {
    let mut solver = *model.solver_options();
    change(&mut solver);
    ModelStamp::new(
        *model.model_options(),
        solver,
        Fingerprint::from_bytes(b"network"),
        Fingerprint::from_bytes(b"conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn config<'a>(eos: &'a IdealGas, composition: &'a Composition) -> TransientConfig<'a> {
    let mut hydraulic =
        SteadyConfig::new(eos, composition, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.0);
    TransientConfig::new(hydraulic)
}

fn quality_input() -> QualityInput {
    QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15)
}

fn with_demand(conditions: &SimulationConditions, kg_s: f64) -> SimulationConditions {
    let mut next = conditions.clone();
    next.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(kg_s).unwrap());
    next
}

fn assert_conservative(result: &TransientResult) {
    let quality = result.quality.as_ref().unwrap();
    let column = &result.state.quality.as_ref().unwrap().transport.columns()["p"];
    assert!((column.mass_kg() - result.linepack_kg).abs() < 1e-8);
    assert!(quality.balance.mass_residual_kg().abs() < 1e-8);
    assert!(
        quality
            .balance
            .component_residual_moles()
            .iter()
            .all(|v| v.abs() < 1e-6),
        "{:?}",
        quality.balance
    );
    let external = quality.balance.injected_mass_kg
        - quality.balance.withdrawn_mass_kg
        - quality.balance.fuel_mass_kg;
    assert!((external - result.net_boundary_mass_kg).abs() < 1e-8);
}

#[test]
fn homogeneous_quality_preserves_euler_and_tr_bdf2_hydraulics() {
    let (network, conditions) = fixture();
    let methane = Composition::pure(Component::Methane);
    let eos = IdealGas::new(2200.0).unwrap();
    let hydraulic = config(&eos, &methane);
    let input = quality_input();
    let mut coupled = config(&eos, &methane);
    coupled.hydraulic.quality = Some(&input);
    let control = StepControl::default();
    let initial_stamp = stamp(
        &network,
        &conditions,
        false,
        Integrator::ImplicitEuler,
        control,
    );
    let steady = steady::solve(
        &network,
        &conditions,
        &hydraulic.hydraulic,
        None,
        initial_stamp,
    )
    .unwrap();
    let plain = initial_state(&network, &hydraulic, &steady).unwrap();
    let tracked = initial_state(&network, &coupled, &steady).unwrap();
    let next = with_demand(&conditions, -2.2);
    for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
        let run = |quality, config: &TransientConfig<'_>, previous: &TransientState| {
            let study_stamp = stamp(&network, &next, quality, integrator, control);
            match integrator {
                Integrator::ImplicitEuler => {
                    step_euler(&network, &next, config, previous, 60.0, study_stamp)
                }
                Integrator::TrBdf2 => {
                    step_tr_bdf2(&network, &next, &next, config, previous, 60.0, study_stamp)
                }
            }
            .unwrap()
            .values()
            .clone()
        };
        let plain = run(false, &hydraulic, &plain);
        let tracked = run(true, &coupled, &tracked);
        for (a, b) in plain.state.pipes["p"].iter().zip(&tracked.state.pipes["p"]) {
            assert_eq!(a.pressure_pa_abs, b.pressure_pa_abs);
            assert_eq!(a.density_kg_m3, b.density_kg_m3);
            assert_eq!(a.mass_flow_kg_s, b.mass_flow_kg_s);
        }
        assert_conservative(&tracked);
    }
}

fn check_injector_change(coupling: CompositionCoupling) {
    let (network, conditions) = fixture();
    let methane = Composition::pure(Component::Methane);
    let hydrogen = Composition::pure(Component::Hydrogen);
    // The test requires a mass heat capacity above the specific gas constant of hydrogen.
    let eos = IdealGas::new(5000.0).unwrap();
    let mut config = config(&eos, &methane);
    let mut input = quality_input();
    input.injection_composition.insert("a".into(), hydrogen);
    let control = StepControl::default();
    let transient_stamp = stamp(
        &network,
        &conditions,
        true,
        Integrator::ImplicitEuler,
        control,
    );
    let transient_stamp =
        with_solver(&transient_stamp, |solver| solver.composition_coupling = coupling);
    let steady = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            control,
        ),
    )
    .unwrap();
    config.hydraulic.quality = Some(&input);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let euler = |previous, stamp| {
        step_euler(&network, &conditions, &config, previous, 60.0, stamp)
            .unwrap()
            .values()
            .clone()
    };
    let first = euler(&initial, transient_stamp.clone());
    let first_densities = &first.state.pipe_cell_density_kg_m3["p"];
    match coupling {
        // The injected hydrogen reaches the equation of state one step late.
        CompositionCoupling::Lagged => {
            assert_eq!(first_densities[0][1], first_densities[1][0]);
        }
        // It replaces, within the step that injects it, the volume of gas that leaves the pipe:
        // 2 kg/s of methane, at a pressure that friction barely changes.
        CompositionCoupling::Predicted => {
            let methane_density = first_densities[1][0];
            let volume = 2.0 * 60.0 / methane_density;
            let cell = std::f64::consts::PI * 0.8_f64.powi(2) / 4.0 * 250.0;
            let lighter = 1.0 - hydrogen.molar_mass_kg_mol() / methane.molar_mass_kg_mol();
            let expected = methane_density * (1.0 - volume / cell * lighter);
            let relative = first_densities[0][1] / expected - 1.0;
            assert!(relative.abs() < 1e-3, "{relative}");
        }
    }
    assert!(first.quality.as_ref().unwrap().node_properties["a"].hydrogen_mole_fraction > 0.99);
    assert_eq!(
        first.state.quality.as_ref().unwrap().transport.columns()["p"]
            .parcels()
            .count(),
        2
    );
    let restart: TransientState =
        serde_json::from_slice(&serde_json::to_vec(&first.state).unwrap()).unwrap();
    let second = euler(&first.state, transient_stamp.clone());
    let mut parallel = TransientConfig::new(config.hydraulic.clone());
    parallel.hydraulic.assembly = AssemblyMode::Parallel;
    let resumed = step_euler(&network, &conditions, &parallel, &restart, 60.0, transient_stamp)
        .unwrap()
        .values()
        .clone();
    let second_densities = &second.state.pipe_cell_density_kg_m3["p"];
    assert!(second_densities[0][1] < 0.95 * second_densities[1][0]);
    for (a, b) in second_densities
        .iter()
        .flatten()
        .zip(resumed.state.pipe_cell_density_kg_m3["p"].iter().flatten())
    {
        assert!((a - b).abs() < 1e-10);
    }
    assert_conservative(&first);
    assert_conservative(&second);
    assert_conservative(&resumed);
}

#[test]
fn a_lagged_injector_change_reaches_the_eos_one_step_later_and_survives_restart() {
    check_injector_change(CompositionCoupling::Lagged);
}

#[test]
fn a_predicted_injector_change_reaches_the_eos_in_its_own_step_and_survives_restart() {
    check_injector_change(CompositionCoupling::Predicted);
}

#[test]
fn tr_bdf2_transport_weights_the_old_and_reversed_boundary_flows_separately() {
    let (network, conditions) = fixture();
    let methane = Composition::pure(Component::Methane);
    let hydrogen = Composition::pure(Component::Hydrogen);
    // The test requires a mass heat capacity above the specific gas constant of hydrogen.
    let eos = IdealGas::new(5000.0).unwrap();
    let mut config = config(&eos, &methane);
    let control = StepControl::default();
    let steady = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            control,
        ),
    )
    .unwrap();
    let mut input = quality_input();
    input.injection_composition.insert("b".into(), hydrogen);
    config.hydraulic.quality = Some(&input);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let reversed = with_demand(&conditions, 2.0);
    let result = step_tr_bdf2(
        &network,
        &reversed,
        &reversed,
        &config,
        &initial,
        60.0,
        stamp(&network, &reversed, true, Integrator::TrBdf2, control),
    )
    .unwrap()
    .values()
    .clone();
    let balance = &result.quality.as_ref().unwrap().balance;
    let weights = tr_bdf2_mass_weights();
    let hydrogen_index = Component::Hydrogen as usize;
    let expected_moles = (weights[1] + weights[2])
        * 60.0
        * 2.0
        * hydrogen.molar_concentrations_mol_kg()[hydrogen_index];
    assert!((balance.injected_moles[hydrogen_index] - expected_moles).abs() < 1e-7);
    assert!(balance.withdrawn_mass_kg >= weights[0] * 60.0 * 2.0 - 1e-8);
    assert_conservative(&result);
}

#[test]
fn adaptive_tr_bdf2_commits_both_half_steps_with_their_own_quality_history() {
    let (network, conditions) = fixture();
    let methane = Composition::pure(Component::Methane);
    let hydrogen = Composition::pure(Component::Hydrogen);
    // The test requires a mass heat capacity above the specific gas constant of hydrogen.
    let eos = IdealGas::new(5000.0).unwrap();
    let mut config = config(&eos, &methane);
    let control = StepControl {
        adaptive: true,
        min_seconds: 10.0,
        max_seconds: 60.0,
        relative_tolerance: 1.0,
        ..Default::default()
    };
    let steady = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            control,
        ),
    )
    .unwrap();
    let mut input = quality_input();
    input.injection_composition.insert("a".into(), hydrogen);
    config.hydraulic.quality = Some(&input);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        transition: Transition::Hold,
        conditions: conditions.clone(),
    }])
    .unwrap();
    // Both paths solve the same equations from different factors: compare them below 1e-8 kg.
    let study_stamp = with_solver(
        &stamp(&network, &conditions, true, Integrator::TrBdf2, control),
        |solver| solver.relative_tolerance = 1e-11,
    );
    let series = simulate(
        &network,
        &schedule,
        &config,
        &initial,
        60.0,
        study_stamp.clone(),
    )
    .unwrap();
    assert_eq!(series.samples.len(), 1);
    let sample = &series.samples[0];
    assert!(sample.normalized_error.is_some());
    let half = |start, previous| {
        step_tr_bdf2(
            &network,
            &schedule.sample(start + TR_BDF2_GAMMA * 30.0).unwrap(),
            &schedule.sample(start + 30.0).unwrap(),
            &config,
            previous,
            30.0,
            study_stamp.clone(),
        )
        .unwrap()
        .values()
        .clone()
    };
    let first = half(0.0, &initial);
    let second = half(30.0, &first.state);
    let independent_net = first.net_boundary_mass_kg + second.net_boundary_mass_kg;
    assert!((sample.values.net_boundary_mass_kg - independent_net).abs() < 1e-8);
    let first_balance = &first.quality.as_ref().unwrap().balance;
    let second_balance = &second.quality.as_ref().unwrap().balance;
    let actual_balance = &sample.values.quality.as_ref().unwrap().balance;
    assert!((actual_balance.initial_mass_kg - first_balance.initial_mass_kg).abs() < 1e-8);
    assert!((actual_balance.final_mass_kg - second_balance.final_mass_kg).abs() < 1e-8);
    let expected_injected = first_balance.injected_mass_kg + second_balance.injected_mass_kg;
    assert!((actual_balance.injected_mass_kg - expected_injected).abs() < 1e-8);
    assert_conservative(&sample.values);
}

#[test]
fn scheduled_recipe_pulse_has_two_sharp_fronts_and_analytical_breakthrough() {
    use gazflow_core::{network::Element, transient::InjectionCompositionKnot, units::Length};

    let (mut network, conditions) = fixture();
    let Element::Pipe {
        length_m,
        diameter_m,
        ..
    } = &mut network.elements[0]
    else {
        unreachable!("one-pipe fixture");
    };
    *length_m = Length::from_metres(50.0).unwrap();
    *diameter_m = Length::from_metres(0.3).unwrap();
    let methane = Composition::pure(Component::Methane);
    let hydrogen = Composition::pure(Component::Hydrogen);
    // Keep density and Darcy factor composition-independent to obtain a constant-velocity oracle.
    let eos = IdealGas::with_specific_gas_constant(2200.0, 500.0).unwrap();
    let mut config = config(&eos, &methane);
    let control = StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 20.0,
        ..Default::default()
    };
    let steady = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            control,
        ),
    )
    .unwrap();
    let input = quality_input();
    config.hydraulic.quality = Some(&input);
    let initial = initial_state(&network, &config, &steady).unwrap();
    let stock = initial.quality.as_ref().unwrap().transport.columns()["p"].mass_kg();
    assert!(stock > 40.0 && stock < 80.0);

    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        transition: Transition::Hold,
        conditions: conditions.clone(),
    }])
    .unwrap()
    .with_injection_composition(vec![
        InjectionCompositionKnot {
            time_s: 20.0,
            injection_composition: [("a".into(), hydrogen)].into(),
        },
        InjectionCompositionKnot {
            time_s: 40.0,
            injection_composition: Default::default(),
        },
    ])
    .unwrap();
    let schedule: BoundarySchedule =
        serde_json::from_slice(&serde_json::to_vec(&schedule).unwrap()).unwrap();
    assert_eq!(
        schedule
            .sample_injection_composition(20.0)
            .unwrap()
            .unwrap()["a"],
        hydrogen
    );
    let series = simulate(
        &network,
        &schedule,
        &config,
        &initial,
        100.0,
        stamp(&network, &conditions, true, Integrator::TrBdf2, control),
    )
    .unwrap();
    let index = Component::Hydrogen as usize;
    let per_kg = hydrogen.molar_concentrations_mol_kg()[index];
    let mut cumulative_delivered = 0.0;
    let mut prior = 0.0;
    let mut saw_leading_and_trailing_fronts = false;
    for sample in series.samples {
        let quality = sample.values.quality.as_ref().unwrap();
        let parcels = sample
            .values
            .state
            .quality
            .as_ref()
            .unwrap()
            .transport
            .columns()["p"]
            .parcels()
            .collect::<Vec<_>>();
        let time = sample.time_s;
        if prior == 20.0 || prior == 40.0 {
            assert_eq!(sample.integrator, Integrator::ImplicitEuler);
        }
        let injected = 2.0 * ((time - 20.0).clamp(0.0, 20.0) - (prior - 20.0_f64).clamp(0.0, 20.0));
        assert!((quality.balance.injected_moles[index] / per_kg - injected).abs() < 1e-8);
        cumulative_delivered += quality.balance.withdrawn_moles[index] / per_kg;
        let analytical_delivered = (2.0 * (time - 20.0) - stock).clamp(0.0, 40.0);
        assert!((cumulative_delivered - analytical_delivered).abs() < 1e-8);
        assert!(
            parcels
                .iter()
                .all(|b| b.composition == methane || b.composition == hydrogen)
        );
        if let [head, pulse, tail] = parcels.as_slice()
            && head.composition == methane
            && tail.composition == methane
            && pulse.composition == hydrogen
        {
            saw_leading_and_trailing_fronts = true;
            assert!((pulse.mass_kg - 40.0).abs() < 1e-8);
        }
        assert_conservative(&sample.values);
        prior = time;
    }
    assert!(saw_leading_and_trailing_fronts);
    assert!((cumulative_delivered - 40.0).abs() < 1e-8);
}

/// At a fixed pressure, the volume leaving the pipe sets the volume entering it. The injected
/// mass flow follows at once the density of the new gas, without oscillating between steps.
#[test]
fn a_sudden_hydrogen_injection_settles_in_one_step() {
    let (network, conditions) = fixture();
    let methane = Composition::pure(Component::Methane);
    let eos = IdealGas::new(5000.0).unwrap();
    let base = config(&eos, &methane);
    let control = StepControl::default();
    let model = stamp(&network, &conditions, false, Integrator::ImplicitEuler, control);
    let steady = steady::solve(&network, &conditions, &base.hydraulic, None, model).unwrap();
    for hydrogen in [0.3, 1.0] {
        let mut fractions = *Composition::pure(Component::Hydrogen).fractions();
        fractions[Component::Hydrogen as usize] = hydrogen;
        fractions[Component::Methane as usize] = 1.0 - hydrogen;
        let gas = Composition::new(fractions).unwrap();
        let mut input = quality_input();
        input.injection_composition.insert("a".into(), gas);
        let mut config = TransientConfig::new(base.hydraulic.clone());
        config.hydraulic.quality = Some(&input);
        let initial = initial_state(&network, &config, &steady).unwrap();
        let expected = 2.0 * gas.molar_mass_kg_mol() / methane.molar_mass_kg_mol();
        let schedule = BoundarySchedule::new(vec![BoundaryKnot {
            time_s: 0.0,
            transition: Transition::Hold,
            conditions: conditions.clone(),
        }])
        .unwrap();
        for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
            let control = StepControl { adaptive: false, max_seconds: 60.0, ..control };
            let model = stamp(&network, &conditions, true, integrator, control);
            let series =
                simulate(&network, &schedule, &config, &initial, 1200.0, model).unwrap();
            for sample in &series.samples {
                let flow = sample.values.state.pipes["p"][0].mass_flow_kg_s;
                assert!((flow / expected - 1.0).abs() < 0.02, "{flow} against {expected} kg/s");
                assert_conservative(&sample.values);
            }
        }
    }
}
