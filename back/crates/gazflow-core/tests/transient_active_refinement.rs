//! Converged implicit steps at a device boundary and through physical mode changes.
use gazflow_core::{
    elements::{active::ActiveMode, check_valve::CheckValveMode, pipe::PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{TransientConfig, TransientState, TransientStepper},
    units::Temperature,
};
use serde_json::json;

fn stamp(
    network: &Network,
    conditions: &SimulationConditions,
    solver: SolverOptions,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

#[test]
fn continuity_selects_one_correction_but_cannot_change_a_valve_mode() {
    // At equal pressures the valve law is satisfied for every positive flow.
    // The outlet balance gives the correction directly, with reference 1 kg/s.
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"check_valve","id":"v","from":"a","to":"b"}]
    }))
    .unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &gas,
        &mix,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let eps = f64::EPSILON;
    for (relative, continuity, expected) in [
        (1e-8, 1e-12, 0),
        (1e-14, 1e-12, 0),
        (2e-13, 65.0 * eps, 0),
        (2e-13, 64.0 * eps, 1),
        (2e-13, 1e-14, 1),
        (1e-8, 32.0 * eps, 1),
        (1e-14, 16.0 * eps, 1),
    ] {
        for crosses in [false, true] {
            // The scaling floor of the nodal mass norm is 1e-3 kg/s.
            let delta = 1e-18;
            let demand = if crosses {
                relative - delta
            } else {
                2.0 * relative
            };
            let seed = demand + 2.0 * delta;
            let conditions = serde_json::from_value(json!({
                "pressure_pa_abs":{"a":3e6},"mass_injection_kg_s":{"b":-demand}
            }))
            .unwrap();
            let previous = serde_json::from_value(json!({
                "pressure_pa_abs":{"a":3e6,"b":3e6},"pipes":{},
                "element_inlet_flow_kg_s":{"v":seed}
            }))
            .unwrap();
            let options = SolverOptions {
                relative_tolerance: relative,
                continuity_tolerance: continuity,
                max_iterations: 1,
                ..Default::default()
            };
            let result = TransientStepper::new(&network, &config)
                .euler(
                    &conditions,
                    &previous,
                    60.,
                    stamp(&network, &conditions, options),
                )
                .unwrap();
            let value = result.values();
            let report = result.report();
            let updates = if crosses { 0 } else { expected };
            assert_eq!(report.iterations, updates, "{options:?} crosses={crosses}");
            assert_eq!(value.numeric_factorizations, 1);
            assert_eq!(
                value.hydraulics.element_modes["v"],
                ActiveMode::CheckValve(CheckValveMode::Passing)
            );
            let flow = value.state.element_inlet_flow_kg_s["v"];
            assert_eq!(flow, if updates == 1 { demand } else { seed });
            assert_eq!(report.relative_mass_imbalance, (flow - demand).abs() / 1e-3);
            assert!(report.scaled_step > 0. && report.scaled_step <= relative);
        }
    }
}

fn switching_run(
    regulator: bool,
    solver: SolverOptions,
) -> (Vec<ActiveMode>, f64, u32, u32, Fingerprint) {
    let edge = if regulator {
        json!({"kind":"regulator","id":"v","from":"a","to":"middle","pressure_set_pa_abs":3e6})
    } else {
        json!({"kind":"check_valve","id":"v","from":"middle","to":"b"})
    };
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"middle","kind":if regulator {"interior"} else {"entry"},"elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[edge,{"kind":"pipe","id":"p","from":if regulator {"middle"} else {"a"},
                       "to":"b","length_m":1_000.0,"diameter_m":0.8,"roughness_m":0.0}]
    }))
    .unwrap();
    let boundary = |high: bool| -> SimulationConditions {
        serde_json::from_value(if regulator {
            json!({"pressure_pa_abs":{"a":if high {3_001_000.} else {2_999_000.}},
                "mass_injection_kg_s":{"b":-10.}})
        } else {
            json!({"pressure_pa_abs":{"a":3e6,"middle":2_999_850.},
                "mass_injection_kg_s":{"b":if high {-28.} else {-2.}}})
        })
        .unwrap()
    };
    let gas = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.);
    let config = TransientConfig::new(hydraulic);
    let first = boundary(false);
    let steady = gazflow_core::steady::solve(
        &network,
        &first,
        &config.hydraulic,
        None,
        stamp(&network, &first, SolverOptions::default()),
    )
    .unwrap();
    let mut state = gazflow_core::transient::initial_state(&network, &config, &steady).unwrap();
    let mode = |s: &TransientState| s.modes.as_ref().unwrap().elements["v"];
    let mut modes = vec![mode(&state)];
    let mut trace = Vec::new();
    let mut stepper = TransientStepper::new(&network, &config);
    let mut worst: f64 = 0.;
    let mut iterations = 0;
    let mut factors = 0;
    for high in [false, true, true, true, false, false] {
        let c = boundary(high);
        let stamp = stamp(&network, &c, solver);
        let result = match solver.integrator {
            Integrator::ImplicitEuler => stepper.euler(&c, &state, 30., stamp),
            Integrator::TrBdf2 => stepper.tr_bdf2(&c, &c, &state, 30., stamp),
        }
        .unwrap_or_else(|e| panic!("regulator={regulator} {solver:?} after {modes:?}: {e:?}"));
        let step = result.values();
        serde_json::to_writer(&mut trace, &result).unwrap();
        let report = result.report();
        assert!(report.scaled_step <= solver.relative_tolerance);
        assert!(report.scaled_residual <= solver.relative_tolerance);
        assert!(report.relative_mass_imbalance <= solver.continuity_tolerance);
        assert!(step.linepack_balance_error_kg.abs() <= 1e-8);
        assert_eq!(step.active_mode_changed, mode(&state) != mode(&step.state));
        state = step.state.clone();
        modes.push(mode(&state));
        iterations += report.iterations;
        factors += step.numeric_factorizations;
        worst = worst.max(state.cumulative_balance_error_kg.abs());
    }
    (
        modes,
        worst,
        iterations,
        factors,
        Fingerprint::from_bytes(&trace),
    )
}

#[test]
fn physical_changes_survive_on_a_series_regulator_and_a_parallel_check_valve() {
    use gazflow_core::elements::regulator::{PressureBranch, RegulatorMode};
    for regulator in [false, true] {
        let (low, high) = if regulator {
            (
                ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::WideOpen)),
                ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating)),
            )
        } else {
            (
                ActiveMode::CheckValve(CheckValveMode::Blocked),
                ActiveMode::CheckValve(CheckValveMode::Passing),
            )
        };
        for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
            for (relative_tolerance, continuity_tolerance) in
                [(1e-8, 1e-12), (2e-13, 1e-14), (1e-11, 64.0 * f64::EPSILON)]
            {
                let solver = SolverOptions {
                    relative_tolerance,
                    continuity_tolerance,
                    integrator,
                    ..Default::default()
                };
                let (modes, worst, iterations, factors, trace) = switching_run(regulator, solver);
                println!(
                    "regulator={regulator} {integrator:?} rel={relative_tolerance:e} cont={continuity_tolerance:e} cumulative={worst:e} iterations={iterations} factors={factors} trace={}",
                    trace.as_str()
                );
                assert_eq!(modes, [low, low, high, high, high, low, low]);
                assert!(worst <= 1e-8);
            }
        }
    }
}
