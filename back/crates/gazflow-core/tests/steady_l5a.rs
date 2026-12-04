//! Network-level L5a sentinels through the production stationary entry point.

use gazflow_core::elements::active::ActiveMode;
use gazflow_core::elements::check_valve::CheckValveMode;
use gazflow_core::elements::cv_valve::CvMode;
use gazflow_core::elements::friction::PipeFriction;
use gazflow_core::elements::regulator::{PressureBranch, RegulatorMode};
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::IdealGas;
use gazflow_core::network::{Bounds, Element, Link, Network, Node, NodeKind, SimulationConditions};
use gazflow_core::options::{EosModel, ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError};
use gazflow_core::steady::{SteadyConfig, SteadyResult, WarmStart, solve};
use gazflow_core::units::{Length, MassFlow, Pressure, ReferenceConditions, Temperature};

const SPECIFIC_GAS_CONSTANT: f64 = 500.0; // Prescribed ideal benchmark gas, J/(kg·K).
const TEMPERATURE_K: f64 = 288.15;
const DARCY_FACTOR: f64 = 0.01;
const DIAMETER_M: f64 = 0.70;
const PIPE_LENGTH_M: f64 = 30_000.0;

fn pressure(bar: f64) -> Pressure {
    Pressure::from_bar_abs(bar).unwrap()
}

fn link(id: &str, from: &str, to: &str) -> Link {
    Link {
        id: id.into(),
        from: from.into(),
        to: to.into(),
        mass_flow_bounds_kg_s: Bounds::default(),
    }
}

fn regulator(id: &str, from: &str, to: &str, setpoint_bar: f64) -> Element {
    serde_json::from_value(serde_json::json!({
        "kind":"regulator",
        "id":id,
        "from":from,
        "to":to,
        "pressure_set_pa_abs":pressure(setpoint_bar).pascals()
    }))
    .unwrap()
}

fn pipe(id: &str, from: &str, to: &str) -> Element {
    Element::Pipe {
        link: link(id, from, to),
        length_m: Length::from_metres(PIPE_LENGTH_M).unwrap(),
        diameter_m: Length::from_metres(DIAMETER_M).unwrap(),
        roughness_m: Length::from_metres(0.0).unwrap(),
        pressure_max_pa_abs: None,
        heat_transfer_w_m2_k: None,
    }
}

fn network(nodes: &[&str], elements: Vec<Element>) -> Network {
    Network {
        nodes: nodes
            .iter()
            .map(|&id| Node {
                id: id.into(),
                kind: NodeKind::Interior,
                elevation_m: 0.0,
                coordinates: None,
                pressure_bounds_pa_abs: Bounds::default(),
                mass_flow_bounds_kg_s: Bounds::default(),
            })
            .collect(),
        elements,
        gas_sources: Default::default(),
    }
}

fn boundaries(pressures_bar: &[(&str, f64)], injections: &[(&str, f64)]) -> SimulationConditions {
    SimulationConditions {
        pressure_pa_abs: pressures_bar
            .iter()
            .map(|&(id, bar)| (id.into(), pressure(bar)))
            .collect(),
        mass_injection_kg_s: injections
            .iter()
            .map(|&(id, q)| (id.into(), MassFlow::from_kg_per_second(q).unwrap()))
            .collect(),
        ..SimulationConditions::default()
    }
}

fn simulation(
    network: &Network,
    conditions: &SimulationConditions,
    warm: Option<&WarmStart>,
) -> Result<Solution<SteadyResult>, SolveError> {
    simulation_with_options(network, conditions, warm, SolverOptions::default())
}

fn simulation_with_options(
    network: &Network,
    conditions: &SimulationConditions,
    warm: Option<&WarmStart>,
    solver_options: SolverOptions,
) -> Result<Solution<SteadyResult>, SolveError> {
    let model_options = ModelOptions {
        eos: EosModel::IdealGas,
        ..ModelOptions::default()
    };
    let stamp = ModelStamp::new(
        model_options,
        solver_options,
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    // At gamma = 1.4, cp = 3.5 R. The geometry is horizontal throughout.
    let eos =
        IdealGas::with_specific_gas_constant(3.5 * SPECIFIC_GAS_CONSTANT, SPECIFIC_GAS_CONSTANT)
            .unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(TEMPERATURE_K).unwrap();
    let mut config = SteadyConfig::new(&eos, &composition, temperature);
    config.friction = Some(PipeFriction::Constant(DARCY_FACTOR));
    config.constant_viscosity_pa_s = Some(1e-5); // Prescribed fixture value in Pa·s.
    solve(network, conditions, &config, warm, stamp)
}

fn solved(
    network: &Network,
    conditions: &SimulationConditions,
    warm: Option<&WarmStart>,
) -> SteadyResult {
    simulation(network, conditions, warm)
        .unwrap_or_else(|error| panic!("the network must converge: {error:?}"))
        .values()
        .clone()
}

fn close(actual: f64, expected: f64) {
    let tolerance = 1e-8 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual:.12e} != {expected:.12e}"
    );
}

fn regulator_mode(result: &SteadyResult, id: &str, mode: RegulatorMode) {
    assert_eq!(result.element_modes[id], ActiveMode::Regulator(mode));
}

fn pipe_pressure_square_drop(flow: f64) -> f64 {
    let area = std::f64::consts::PI * DIAMETER_M.powi(2) / 4.0;
    SPECIFIC_GAS_CONSTANT * TEMPERATURE_K * DARCY_FACTOR * PIPE_LENGTH_M * flow * flow.abs()
        / (DIAMETER_M * area.powi(2))
}

#[test]
fn audit_a_c1_hp70_dn700_regulator_delivers_eight_normal_cubic_metres_per_second() {
    let n = network(
        &["source", "inlet", "exit"],
        vec![
            pipe("line", "source", "inlet"),
            regulator("reg", "inlet", "exit", 20.0),
        ],
    );
    let reference = ReferenceConditions::default();
    let rho_normal = reference.pressure_pa.pascals()
        / (SPECIFIC_GAS_CONSTANT * reference.temperature_k.kelvin());
    let mass = 8.0 * rho_normal;
    let c = boundaries(&[("source", 70.0)], &[("exit", -mass)]);
    let result = solved(&n, &c, None);
    let expected_inlet =
        (pressure(70.0).pascals().powi(2) - pipe_pressure_square_drop(mass)).sqrt();
    close(result.pressure_pa_abs["inlet"], expected_inlet);
    close(result.pressure_pa_abs["exit"], pressure(20.0).pascals());
    close(result.mass_flow_kg_s["line"], mass);
    close(result.mass_flow_kg_s["reg"], mass);
    close(result.normal_flow_m3_s["reg"], 8.0);
    regulator_mode(
        &result,
        "reg",
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
}

#[test]
fn insufficient_upstream_pressure_opens_the_regulator() {
    let n = network(
        &["source", "exit"],
        vec![regulator("reg", "source", "exit", 20.0)],
    );
    let c = boundaries(&[("source", 15.0)], &[("exit", -2.0)]);
    let result = solved(&n, &c, None);
    close(result.pressure_pa_abs["exit"], pressure(15.0).pascals());
    close(result.mass_flow_kg_s["reg"], 2.0);
    regulator_mode(
        &result,
        "reg",
        RegulatorMode::Pressure(PressureBranch::WideOpen),
    );
}

#[test]
fn downstream_injection_closes_the_regulator_and_returns_to_the_other_boundary() {
    let n = network(
        &["source", "offer", "backpressure"],
        vec![
            regulator("reg", "source", "offer", 20.0),
            pipe("return", "offer", "backpressure"),
        ],
    );
    let c = boundaries(
        &[("source", 30.0), ("backpressure", 35.0)],
        &[("offer", 3.0)],
    );
    let result = solved(&n, &c, None);
    let expected_offer = (pressure(35.0).pascals().powi(2) + pipe_pressure_square_drop(3.0)).sqrt();
    close(result.pressure_pa_abs["offer"], expected_offer);
    close(result.mass_flow_kg_s["return"], 3.0);
    assert_eq!(result.mass_flow_kg_s["reg"], 0.0);
    regulator_mode(&result, "reg", RegulatorMode::AutomaticClosed);
}

fn cascade() -> (Network, SimulationConditions) {
    let n = network(
        &["source", "middle", "exit"],
        vec![
            regulator("reg_30", "source", "middle", 30.0),
            regulator("reg_35", "middle", "exit", 35.0),
        ],
    );
    (n, boundaries(&[("source", 70.0)], &[("exit", -3.0)]))
}

fn check_cascade(result: &SteadyResult) {
    close(result.pressure_pa_abs["middle"], pressure(30.0).pascals());
    close(result.pressure_pa_abs["exit"], pressure(30.0).pascals());
    close(result.mass_flow_kg_s["reg_30"], 3.0);
    close(result.mass_flow_kg_s["reg_35"], 3.0);
    regulator_mode(
        result,
        "reg_30",
        RegulatorMode::Pressure(PressureBranch::Regulating),
    );
    regulator_mode(
        result,
        "reg_35",
        RegulatorMode::Pressure(PressureBranch::WideOpen),
    );
}

#[test]
fn audit_a_m4_cascade_30_then_35_bar_opens_the_second_regulator() {
    let (n, c) = cascade();
    check_cascade(&solved(&n, &c, None));
}

#[test]
fn cascade_switches_both_regulators_from_wrong_initial_modes() {
    let (n, c) = cascade();
    // Initially reg_30 is closed and reg_35 regulates. Both local states satisfy
    // their branches, but the middle-node mass balance requires both modes to change.
    let warm = WarmStart {
        pressure_pa_abs: [
            ("middle".into(), pressure(75.0).pascals()),
            ("exit".into(), pressure(35.0).pascals()),
        ]
        .into(),
        mass_flow_kg_s: [("reg_30".into(), 0.0), ("reg_35".into(), 3.0)].into(),
        ..WarmStart::default()
    };
    let from_wrong_modes = solved(&n, &c, Some(&warm));
    let cold = solved(&n, &c, None);
    check_cascade(&from_wrong_modes);
    check_cascade(&cold);
}

fn parallel(second_setpoint_bar: f64) -> (Network, SimulationConditions) {
    let n = network(
        &["source", "exit"],
        vec![
            regulator("reg_a", "source", "exit", 30.0),
            regulator("reg_b", "source", "exit", second_setpoint_bar),
        ],
    );
    (n, boundaries(&[("source", 50.0)], &[("exit", -6.0)]))
}

#[test]
fn higher_setpoint_alone_supplies_the_parallel_load() {
    let (n, c) = parallel(25.0);
    let result = solved(&n, &c, None);
    close(result.pressure_pa_abs["exit"], pressure(30.0).pascals());
    close(result.mass_flow_kg_s["reg_a"], 6.0);
    assert_eq!(result.mass_flow_kg_s["reg_b"], 0.0);
    regulator_mode(&result, "reg_b", RegulatorMode::AutomaticClosed);
}

#[test]
fn equal_parallel_setpoints_without_droop_name_both_indeterminate_flows() {
    let (n, c) = parallel(30.0);
    let error = simulation(&n, &c, None).unwrap_err();
    let SolveError::IllPosed { objects, .. } = error else {
        panic!("indeterminate sharing must report an ill-posed system: {error:?}");
    };
    for id in ["reg_a", "reg_b"] {
        assert!(
            objects.iter().any(|label| label.contains(id)),
            "{id} missing: {objects:?}"
        );
    }
}

#[test]
fn a_demand_free_zone_behind_an_automatic_closure_keeps_its_last_pressure() {
    let n = network(
        &["source", "floating"],
        vec![regulator("reg", "source", "floating", 20.0)],
    );
    let c = boundaries(&[("source", 10.0)], &[]);
    let previous_pressure = pressure(25.0).pascals();
    let warm = WarmStart {
        pressure_pa_abs: [("floating".into(), previous_pressure)].into(),
        mass_flow_kg_s: [("reg".into(), 0.0)].into(),
        ..WarmStart::default()
    };
    let result = solved(&n, &c, Some(&warm));
    assert_eq!(result.mass_flow_kg_s["reg"], 0.0);
    close(result.pressure_pa_abs["floating"], previous_pressure);
    close(
        result.floating_pressure_anchors_pa_abs["floating"],
        previous_pressure,
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.contains("floating"))
    );
}

#[test]
fn regulator_inside_a_contracted_group_has_zero_flow_and_a_named_warning() {
    let n = network(
        &["source", "same_group"],
        vec![
            Element::ShortPipe {
                link: link("connection", "source", "same_group"),
            },
            regulator("reg", "source", "same_group", 20.0),
        ],
    );
    let c = boundaries(&[("source", 30.0)], &[]);
    let result = solved(&n, &c, None);
    assert_eq!(result.mass_flow_kg_s["reg"], 0.0);
    close(
        result.pressure_pa_abs["same_group"],
        pressure(30.0).pascals(),
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.contains("reg"))
    );
}

#[test]
fn check_valve_passes_forward_flow_or_blocks_reverse_pressure() {
    let n = network(
        &["source", "exit"],
        vec![Element::CheckValve {
            link: link("check", "source", "exit"),
        }],
    );
    let forward = boundaries(&[("source", 20.0)], &[("exit", -2.0)]);
    let passing = solved(&n, &forward, None);
    close(passing.pressure_pa_abs["exit"], pressure(20.0).pascals());
    close(passing.mass_flow_kg_s["check"], 2.0);
    assert_eq!(
        passing.element_modes["check"],
        ActiveMode::CheckValve(CheckValveMode::Passing)
    );

    let reverse = boundaries(&[("source", 20.0), ("exit", 25.0)], &[]);
    let blocked = solved(&n, &reverse, None);
    assert_eq!(blocked.mass_flow_kg_s["check"], 0.0);
    assert_eq!(
        blocked.element_modes["check"],
        ActiveMode::CheckValve(CheckValveMode::Blocked)
    );
    close(blocked.pressure_pa_abs["exit"], pressure(25.0).pascals());
}

fn with_commands(c: &SimulationConditions, commands: serde_json::Value) -> SimulationConditions {
    let mut input = serde_json::to_value(c).unwrap();
    input["regulation"] = commands;
    serde_json::from_value(input).unwrap()
}

#[test]
fn equal_parallel_setpoints_with_identical_droop_share_flow_equally() {
    let (n, original) = parallel(30.0);
    let command = serde_json::json!({
        "command": "in_service",
        "pressure_setpoint_pa_abs": pressure(30.0).pascals(),
        "droop_pa_per_kg_s": 10_000.0
    });
    let c = with_commands(
        &original,
        serde_json::json!({"reg_a": command, "reg_b": command}),
    );
    let result = solved(&n, &c, None);
    close(result.pressure_pa_abs["exit"], pressure(29.7).pascals());
    close(result.mass_flow_kg_s["reg_a"], 3.0);
    close(result.mass_flow_kg_s["reg_b"], 3.0);
}

#[test]
fn forced_regulator_bypass_carries_declared_reverse_flow() {
    let mut reg = regulator("reg", "withdrawal", "source", 20.0);
    let Element::Regulator { link, limits, .. } = &mut reg else {
        unreachable!()
    };
    limits.internal_bypass_required = Some(true);
    link.mass_flow_bounds_kg_s.min = Some(MassFlow::from_kg_per_second(-3.0).unwrap());
    let n = network(&["withdrawal", "source"], vec![reg]);
    let original = boundaries(&[("source", 40.0)], &[("withdrawal", -2.0)]);
    let c = with_commands(
        &original,
        serde_json::json!({"reg": {"command":"forced_bypass"}}),
    );
    let result = solved(&n, &c, None);
    close(
        result.pressure_pa_abs["withdrawal"],
        pressure(40.0).pascals(),
    );
    close(result.mass_flow_kg_s["reg"], -2.0);
    regulator_mode(&result, "reg", RegulatorMode::BypassReverse);
}

#[test]
fn forced_regulator_closure_decouples_two_pressure_boundaries() {
    let n = network(
        &["source", "exit"],
        vec![regulator("reg", "source", "exit", 20.0)],
    );
    let original = boundaries(&[("source", 60.0), ("exit", 18.0)], &[]);
    let c = with_commands(
        &original,
        serde_json::json!({"reg": {"command":"forced_closed"}}),
    );
    let result = solved(&n, &c, None);
    assert_eq!(result.mass_flow_kg_s["reg"], 0.0);
    regulator_mode(&result, "reg", RegulatorMode::ForcedClosed);
    close(result.pressure_pa_abs["source"], pressure(60.0).pascals());
    close(result.pressure_pa_abs["exit"], pressure(18.0).pascals());
}

#[test]
fn regulator_maximum_flow_binds_with_available_pressure_margin() {
    let n = network(
        &["source", "exit"],
        vec![regulator("reg", "source", "exit", 30.0)],
    );
    let original = boundaries(&[("source", 60.0), ("exit", 20.0)], &[]);
    let c = with_commands(
        &original,
        serde_json::json!({"reg": {
            "command":"in_service",
            "pressure_setpoint_pa_abs": pressure(30.0).pascals(),
            "max_flow_kg_s": 3.0
        }}),
    );
    let result = solved(&n, &c, None);
    close(result.mass_flow_kg_s["reg"], 3.0);
    close(result.net_injection_kg_s["exit"], -3.0);
}

#[test]
fn audit_a_m3_cv_network_matches_subcritical_and_choked_hand_calculations() {
    let valve: Element = serde_json::from_value(serde_json::json!({
        "kind":"cv_valve",
        "id":"valve",
        "from":"source",
        "to":"exit",
        "cv":100.0,
        "sizing":{
            "diameter_mm":100.0,
            "forward":{"x_t":0.5,"x_tp":0.5,"piping_factor":1.0}
        }
    }))
    .unwrap();
    let n = network(&["source", "exit"], vec![valve]);
    let rho_upstream = pressure(10.0).pascals() / (SPECIFIC_GAS_CONSTANT * TEMPERATURE_K);
    for (downstream_bar, x_effective, expansion) in
        [(8.75, 0.125, 11.0 / 12.0), (1.0, 0.5, 2.0 / 3.0)]
    {
        let original = boundaries(&[("source", 10.0), ("exit", downstream_bar)], &[]);
        for cv in [100.0, 25.0] {
            let c = with_commands(
                &original,
                serde_json::json!({"valve": {"command":"effective_cv", "cv":cv}}),
            );
            let result = solved(&n, &c, None);
            // IEC 60534-2-1:2011 §7, N6 = 27.3 for bar, kg/m³, US Cv and kg/h.
            let expected =
                27.3 * cv / 3600.0 * expansion * (10.0 * rho_upstream * x_effective).sqrt();
            close(result.mass_flow_kg_s["valve"], expected);
            close(result.net_injection_kg_s["exit"], -expected);
            let mode = if x_effective < 0.5 {
                CvMode::Subcritical
            } else {
                CvMode::Choked
            };
            assert_eq!(result.element_modes["valve"], ActiveMode::CvValve(mode));
        }
    }
}

#[test]
fn regulator_opens_with_a_pressure_gap_smaller_than_its_reference_loss() {
    for (open_loss, terminal) in [
        (
            serde_json::json!({"quadratic_pa_per_kg_s_squared":10_000.0}),
            serde_json::json!({}),
        ),
        (
            serde_json::json!({"inlet_reference":{"mass_flow_kg_s":1.0,"source":"analytic fixture"}}),
            serde_json::json!({"inlet_loss":{"pressure_loss_pa":10_000.0}}),
        ),
    ] {
        let regulator: Element = serde_json::from_value(serde_json::json!({
            "kind":"regulator",
            "id":"reg",
            "from":"source",
            "to":"exit",
            "pressure_set_pa_abs":pressure(45.0).pascals(),
            "open_loss":open_loss,
            "limits":terminal
        }))
        .unwrap();
        let n = network(&["source", "exit"], vec![regulator]);
        let c = boundaries(&[("source", 40.0), ("exit", 39.95)], &[]);
        let result = solved(&n, &c, None);
        // A 5 kPa gap balances K m², even though it is below the calibrated 10 kPa loss.
        close(result.mass_flow_kg_s["reg"], 0.5_f64.sqrt());
    }
}

#[test]
fn loose_newton_tolerance_still_checks_the_min_residual_before_publishing() {
    let n = network(
        &["source", "exit"],
        vec![regulator("reg", "source", "exit", 20.0)],
    );
    let c = boundaries(&[("source", 60.0), ("exit", 25.4)], &[]);
    let warm = WarmStart {
        mass_flow_kg_s: [("reg".into(), 0.09)].into(),
        ..WarmStart::default()
    };
    let options = SolverOptions {
        relative_tolerance: 0.07,
        ..SolverOptions::default()
    };
    // Initially both normalized margins equal 0.09. FB is about 0.053,
    // already below 0.07, but min is 0.09 and must force another iteration.
    let result = simulation_with_options(&n, &c, Some(&warm), options).unwrap();
    assert!(result.report().iterations > 0);
    assert_eq!(result.values().mass_flow_kg_s["reg"], 0.0);
    regulator_mode(result.values(), "reg", RegulatorMode::AutomaticClosed);
}

#[test]
fn a_newly_floating_pocket_is_detected_after_the_connected_start() {
    let n = network(
        &["source", "hub", "pocket"],
        vec![
            regulator("feed", "source", "hub", 35.0),
            regulator("gate", "pocket", "hub", 30.0),
        ],
    );
    let c = boundaries(&[("source", 70.0)], &[("hub", -3.0)]);
    let warm = WarmStart {
        pressure_pa_abs: [
            ("hub".into(), pressure(25.0).pascals()),
            ("pocket".into(), pressure(25.0).pascals()),
        ]
        .into(),
        mass_flow_kg_s: [("feed".into(), 2.0), ("gate".into(), 1.0)].into(),
        ..WarmStart::default()
    };
    let result = solved(&n, &c, Some(&warm));
    close(result.pressure_pa_abs["hub"], pressure(35.0).pascals());
    close(result.mass_flow_kg_s["feed"], 3.0);
    assert_eq!(result.mass_flow_kg_s["gate"], 0.0);
    close(
        result.pressure_pa_abs["pocket"],
        result.floating_pressure_anchors_pa_abs["pocket"],
    );
    regulator_mode(&result, "gate", RegulatorMode::AutomaticClosed);
}

#[test]
fn regulator_technical_violation_is_reported_separately_from_convergence() {
    let mut reg = regulator("reg", "source", "exit", 20.0);
    let Element::Regulator { limits, .. } = &mut reg else {
        unreachable!()
    };
    limits.inlet_min_pressure_pa_abs = Some(pressure(60.0));
    let n = network(&["source", "exit"], vec![reg]);
    let c = boundaries(&[("source", 50.0)], &[("exit", -2.0)]);
    let result = solved(&n, &c, None);
    close(result.pressure_pa_abs["exit"], pressure(20.0).pascals());
    close(result.mass_flow_kg_s["reg"], 2.0);
    regulator_mode(&result, "reg", RegulatorMode::OutsideTechnicalLimits);
    assert!(
        result.warnings.iter().any(|message| {
            message.contains("reg") && message.contains("minimum inlet pressure")
        })
    );
}

#[test]
fn parallel_regulation_with_a_shared_supply_pipe_names_indeterminate_sharing() {
    let n = network(
        &["source", "inlet", "exit"],
        vec![
            pipe("feed", "source", "inlet"),
            regulator("reg_a", "inlet", "exit", 30.0),
            regulator("reg_b", "inlet", "exit", 30.0),
        ],
    );
    let c = boundaries(&[("source", 70.0)], &[("exit", -6.0)]);
    let error = simulation(&n, &c, None).unwrap_err();
    let SolveError::IllPosed { objects, .. } = error else {
        panic!("parallel allocation must be diagnosed by name: {error:?}");
    };
    for id in ["reg_a", "reg_b"] {
        assert!(
            objects.iter().any(|label| label.contains(id)),
            "{id} missing: {objects:?}"
        );
    }
}

#[test]
fn parallel_equal_setpoints_do_not_hide_unique_individual_caps() {
    let (n, _) = parallel(30.0);
    let original = boundaries(&[("source", 60.0), ("exit", 20.0)], &[]);
    let c = with_commands(
        &original,
        serde_json::json!({
            "reg_a":{"command":"in_service","max_flow_kg_s":2.0},
            "reg_b":{"command":"in_service","max_flow_kg_s":3.0}
        }),
    );
    let result = solved(&n, &c, None);
    close(result.mass_flow_kg_s["reg_a"], 2.0);
    close(result.mass_flow_kg_s["reg_b"], 3.0);
}
