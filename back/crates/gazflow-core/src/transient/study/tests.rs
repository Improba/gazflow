mod waves;

use super::*;
use crate::gas::{composition::Component, eos::IdealGas};
use crate::options::{EosModel, ModelOptions, SolverOptions};
use crate::result::{EosEvaluation, Fingerprint};
use crate::units::Temperature;
use serde_json::json;

fn pocket_case() -> (Network, TransientState) {
    // At zero flow, both 1 bar losses still enter the service law.
    serde_json::from_value(json!([{
        "nodes": [
            {"id":"pocket","kind":"entry","elevation_m":0.0},
            {"id":"out","kind":"exit","elevation_m":0.0}
        ],
        "edges": [{"kind":"regulator","id":"r","from":"pocket","to":"out",
            "mass_flow_bounds_kg_s":{"max":500.0},
            "limits": {"internal_bypass_required":true,
                       "inlet_loss":{"pressure_loss_pa":100000.0},
                       "outlet_loss":{"pressure_loss_pa":100000.0}}}]
    }, {
        "pressure_pa_abs":{"pocket":5500000.0,"out":5300000.0},
        "element_inlet_flow_kg_s":{"r":0.0},
        "pipes":{}
    }]))
    .unwrap()
}

fn pocket_stamp(network: &Network, conditions: &SimulationConditions, method: Integrator) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        SolverOptions { integrator: method, ..Default::default() },
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn downstream_pressure(out: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"out":out},
        "regulation":{"r":{"command":"in_service"}}
    }))
    .unwrap()
}

#[test]
fn composition_correction_preserves_the_pressure_before_the_stage() {
    let (network, previous) = pocket_case();
    let gas = IdealGas::new(2200.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &gas,
        &mix,
        Temperature::from_kelvin(288.0).unwrap(),
    ));
    let mut stepper = TransientStepper::new(&network, &config);
    let mut guess = previous.clone();
    guess.pressure_pa_abs.insert("pocket".into(), 5_399_900.0);
    for (out, expected) in [(5_400_000.0, 5_500_000.0), (5_200_000.0, 5_400_000.0)] {
        let conditions = downstream_pressure(out);
        let stamp = pocket_stamp(&network, &conditions, Integrator::ImplicitEuler);
        let mut tied = previous.clone();
        tied.pressure_pa_abs.insert("pocket".into(), out + 200_000.);
        for start in [None, Some(&guess), Some(&tied)] {
            let stage = stepper
                .solve_stage(
                    &conditions, &previous, 60., StageScheme::Euler, &stamp, None,
                    start, true, &previous,
                )
                .unwrap();
            let actual = stage.state.pressure_pa_abs["pocket"];
            assert!((actual - expected).abs() < 1e-6, "got {actual}, expected {expected}");
            assert!(stage.state.element_inlet_flow_kg_s["r"].abs() < 1e-12);
        }
    }

    // Only the intermediate trapezoid reaches the lower pressure. The BDF
    // stage must hold its value, even when the outlet returns to its start.
    let end = downstream_pressure(5_300_000.);
    let stamp = pocket_stamp(&network, &end, Integrator::TrBdf2);
    let result = stepper
        .tr_bdf2(&downstream_pressure(5_200_000.), &end, &previous, 60., stamp)
        .unwrap();
    assert!((result.values().state.pressure_pa_abs["pocket"] - 5_400_000.).abs() < 1e-6);
    assert!(result.values().net_boundary_mass_kg.abs() < 1e-10);
}

#[test]
fn pocket_history_only_applies_to_a_zero_transfer_closure() {
    let (network, previous) = pocket_case();
    let gas = IdealGas::new(2200.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &gas,
        &mix,
        Temperature::from_kelvin(288.0).unwrap(),
    ));
    let mut stepper = TransientStepper::new(&network, &config);
    // Downstream closure at a regulation setpoint. Starting exactly on the
    // new setpoint must not lower an isolated downstream pressure.
    let regulated = json!({
        "pressure_pa_abs":{"pocket":5700000.0},
        "regulation":{"r":{"command":"in_service", "pressure_setpoint_pa_abs":5200000.0}}
    });
    let flowing = json!({
        "pressure_pa_abs":{"out":5400000.0}, "mass_injection_kg_s":{"pocket":1.0},
        "regulation":{"r":{"command":"in_service"}}
    });
    let bypass = json!({
        "pressure_pa_abs":{"out":5600000.0}, "regulation":{"r":{"command":"forced_bypass"}}
    });
    for (command, node, guess, expected, flow) in [
        (regulated, "out", 5_200_000., 5_300_000., 0.),
        (flowing, "pocket", 5_600_000., 5_600_000., 1.),
        (bypass, "pocket", 5_600_000., 5_600_000., 0.),
    ] {
        let conditions = serde_json::from_value(command).unwrap();
        let stamp = pocket_stamp(&network, &conditions, Integrator::ImplicitEuler);
        let mut start = previous.clone();
        start.pressure_pa_abs.insert(node.into(), guess);
        start.element_inlet_flow_kg_s.insert("r".into(), flow);
        let stage = stepper
            .solve_stage(
                &conditions, &previous, 60., StageScheme::Euler, &stamp, None,
                Some(&start), true, &previous,
            )
            .unwrap();
        assert!((stage.state.pressure_pa_abs[node] - expected).abs() < 1e-6);
        assert!((stage.state.element_inlet_flow_kg_s["r"] - flow).abs() < 1e-12);
        assert!(stage.report.relative_mass_imbalance <= stamp.solver_options().continuity_tolerance);
    }
}

#[test]
fn either_tolerance_selects_precise_boundary_exchange_at_the_threshold() {
    use crate::options::SolverOptions;

    assert!(!precise_exchange(&SolverOptions::default()));
    for (residual, continuity, expected) in [
        (65., 65., false),
        (64., 65., true),
        (65., 64., true),
        (64., 64., true),
    ] {
        let options = SolverOptions {
            relative_tolerance: residual * f64::EPSILON,
            continuity_tolerance: continuity * f64::EPSILON,
            ..Default::default()
        };
        assert_eq!(precise_exchange(&options), expected);
        // The exact dyadic balance is -3 eps. Ordinary addition loses
        // the small injection before the two large ones cancel.
        let nodes = [24.0, f64::EPSILON, -24.0];
        let fuel = [4.0 * f64::EPSILON];
        let flow = boundary_exchange(nodes.into_iter(), fuel.into_iter(), &options);
        assert_eq!(flow, (if expected { -3.0 } else { -4.0 }) * f64::EPSILON);
    }
}

#[test]
fn compensation_preserves_small_withdrawals_between_opposite_flows() {
    let residual = -f64::EPSILON;
    let terms = [24.0, residual, -24.0];
    assert_eq!(terms.iter().sum::<f64>(), 0.0);
    assert_eq!(compensated(terms), residual);
}

#[test]
fn inverse_cfl_refusals_distinguish_the_seed_from_the_solved_state() {
    // At rest the limiting speed is c. A withdrawal reduces it to c - |u|,
    // so a trial just above the initial floor must fail only after Newton.
    let point = json!({"pressure_pa_abs":3e6,"density_kg_m3":20.0,"mass_flow_kg_s":0.0});
    let (network, conditions, previous): (Network, SimulationConditions, TransientState) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"a","kind":"entry","elevation_m":0.0},
                {"id":"b","kind":"exit","elevation_m":0.0}
            ],
            "edges": [{"kind":"pipe","id":"p","from":"a","to":"b",
                       "length_m":250.0,"diameter_m":0.8,"roughness_m":0.0}]
        }, {
            "pressure_pa_abs":{"a":3e6},"mass_injection_kg_s":{"b":-40.0}
        }, {
            "pressure_pa_abs":{"a":3e6,"b":3e6},
            "element_inlet_flow_kg_s":{"p":0.0},"pipes":{"p":[point,point]}
        }]))
        .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: true,
            pipe_storage: crate::options::PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &gas,
        &mix,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let mut stepper = TransientStepper::new(&network, &config);
    let floor = 125.0 / (500.0_f64 * 300.0).sqrt();
    for factor in [0.99, 1.002] {
        let err = stepper
            .euler(&conditions, &previous, factor * floor, stamp.clone())
            .unwrap_err();
        match err {
            SolveError::IllPosed { reason, .. } if factor < 1.0 => {
                assert!(reason.contains("inverse CFL"));
            }
            SolveError::NotConverged { reason, report, .. } if factor > 1.0 => {
                assert!(reason.contains("inverse CFL"));
                assert!(report.iterations > 0);
            }
            other => panic!("unexpected failure at {factor} times the floor: {other}"),
        }
        assert!(stepper.take_cfl_refusal().unwrap() > 1.0);
        assert!(stepper.take_cfl_refusal().is_none());
    }
    let accepted = stepper.euler(&conditions, &previous, 1.05 * floor, stamp).unwrap();
    assert!(accepted.values().inverse_cfl.as_ref().unwrap().seconds > 1.002 * floor);
    assert!(stepper.take_cfl_refusal().is_none());
}
