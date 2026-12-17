//! A direct outlet beyond a forced open GasLib bypass, with either stored orientation.
use gazflow_core::{
    gas::{composition::{Component, Composition}, eos::IdealGas},
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition, initial_state,
        simulate, step_tr_bdf2,
    },
    units::Temperature,
};
use serde_json::json;

fn fixture(
    reverse: bool,
    adaptive: bool,
    check: impl FnOnce(
        &Network, &SimulationConditions, &BoundarySchedule, &mut TransientConfig<'_>,
        TransientState, ModelStamp,
    ),
) {
    let (from, to) = if reverse { ("d", "j") } else { ("j", "d") };
    let network = serde_json::from_value(json!({
        "nodes":[
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"j","kind":"interior","elevation_m":0.0},
            {"id":"d","kind":"exit","elevation_m":0.0}
        ],
        "edges":[
            {"id":"p","kind":"pipe","from":"a","to":"j",
             "length_m":1000.0,"diameter_m":0.8,"roughness_m":0.0},
            {"id":"s","kind":"compressor_station","from":from,"to":to,
             "limits":{"internal_bypass_required":true},
             "equipment":{"bypass_characteristic":"gas_lib_open_valve",
                          "compressors":[],"drives":[],"configurations":[]}}
        ]
    })).unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6}, "mass_injection_kg_s":{"d":-2.0},
        "stations":{"s":{"command":"forced_bypass"}}
    })).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(
        &eos, &composition, Temperature::from_kelvin(300.0).unwrap(),
    ));
    let stamp = ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl { adaptive, max_seconds: 10.0, ..Default::default() },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    ).unwrap();
    let solved = steady::solve(&network, &conditions, &config.hydraulic, None, stamp.clone()).unwrap();
    let initial = initial_state(&network, &config, &solved).unwrap();
    assert_eq!(initial.element_inlet_flow_kg_s["s"].is_sign_negative(), reverse);
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0, conditions: conditions.clone(), transition: Transition::Hold,
    }]).unwrap();
    config.measure_exit_masses = true;
    check(&network, &conditions, &schedule, &mut config, initial, stamp);
}

#[test]
fn signed_bypass_matches_two_kg_s_including_both_half_steps_without_changing_physics() {
    for reverse in [false, true] {
        for adaptive in [false, true] {
            fixture(reverse, adaptive, |n, _, schedule, config, initial, stamp| {
                let observed = simulate(n, schedule, config, &initial, 20.0, stamp.clone()).unwrap();
                assert!(observed.initial_equilibrium.is_equilibrium);
                assert!(observed.samples.len() >= 2);
                let mut start = 0.0;
                for sample in &observed.samples {
                    assert_eq!(sample.integrator, Integrator::TrBdf2);
                    let kg = sample.values.exit_mass_kg.as_ref().unwrap()["d"];
                    assert!((kg - 2.0 * (sample.time_s - start)).abs() <= 1e-8);
                    start = sample.time_s;
                }
                config.measure_exit_masses = false;
                let plain = simulate(n, schedule, config, &initial, 20.0, stamp).unwrap();
                assert!(plain.samples.iter().all(|s| s.values.exit_mass_kg.is_none()));
                assert_eq!(serde_json::to_vec(&observed).unwrap(), serde_json::to_vec(&plain).unwrap());
            });
        }
    }
}

#[test]
fn incomplete_history_is_unavailable_until_the_next_accepted_step() {
    for alteration in ["modes", "missing", "inconsistent"] {
        fixture(true, false, |n, _, schedule, config, mut initial, stamp| {
            match alteration {
                "modes" => initial.modes = None,
                "missing" => { initial.element_inlet_flow_kg_s.remove("s"); }
                _ => { initial.element_inlet_flow_kg_s.insert("s".into(), -3.0); }
            }
            let series = simulate(n, schedule, config, &initial, 20.0, stamp).unwrap();
            let first = &series.samples[0];
            assert_eq!(first.integrator, Integrator::TrBdf2);
            assert!(!first.values.exit_mass_kg.as_ref().unwrap().contains_key("d"));
            let second = &series.samples[1];
            assert_eq!(second.integrator, Integrator::TrBdf2);
            let kg = second.values.exit_mass_kg.as_ref().unwrap()["d"];
            assert!((kg - 2.0 * (second.time_s - first.time_s)).abs() <= 1e-8);
        });
    }
}

#[test]
fn standalone_step_has_no_proof_even_when_modes_and_rates_are_present() {
    fixture(false, false, |n, c, _, config, initial, stamp| {
        let step = step_tr_bdf2(n, c, c, config, &initial, 10.0, stamp).unwrap();
        assert!(!step.values().exit_mass_kg.as_ref().unwrap().contains_key("d"));
    });
}

#[test]
fn rejected_mode_change_does_not_contribute_and_euler_restarts_the_history() {
    use gazflow_core::elements::station::law::{StationEquation, StationMode};

    fixture(false, false, |n, _, schedule, config, mut initial, stamp| {
        initial.modes.as_mut().unwrap().stations.insert(
            "s".into(), (StationMode::Stopped, StationEquation::Stopped),
        );
        let series = simulate(n, schedule, config, &initial, 20.0, stamp).unwrap();
        assert!(series.rejected_steps > 0);
        assert_eq!(series.samples[0].integrator, Integrator::ImplicitEuler);
        assert!(series.samples.iter().any(|s| s.integrator == Integrator::TrBdf2));
        let kg: f64 = series.samples.iter()
            .map(|s| s.values.exit_mass_kg.as_ref().unwrap()["d"])
            .sum();
        assert!((kg - 40.0).abs() <= 1e-8);
    });
}
