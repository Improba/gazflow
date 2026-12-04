use gazflow_core::elements::pipe::PipeFriction;
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, IdealGas};
use gazflow_core::network::{Network, SimulationConditions};
use gazflow_core::options::{EosModel, ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp, SolveStatus};
use gazflow_core::steady::{SteadyConfig, WarmStart, solve};
use gazflow_core::units::Temperature;
use serde_json::json;

fn fixture() -> (Network, SimulationConditions) {
    serde_json::from_value(json!([{
        "nodes": [
            {"id":"source", "kind":"entry", "elevation_m":0.0},
            {"id":"sink", "kind":"exit", "elevation_m":0.0},
            {"id":"dead", "kind":"interior", "elevation_m":10.0},
            {"id":"dead_tip", "kind":"interior", "elevation_m":10.0}
        ],
        "edges": [
            {"kind":"pipe", "id":"main", "from":"source", "to":"sink", "length_m":25000.0,
             "diameter_m":0.75, "roughness_m":0.0},
            {"kind":"valve", "id":"valve", "from":"sink", "to":"dead"},
            {"kind":"pipe", "id":"dead_leg", "from":"dead", "to":"dead_tip", "length_m":3000.0,
             "diameter_m":0.75, "roughness_m":0.0}
        ]
    }, {
        "pressure_pa_abs":{"source":6000000.0},
        "mass_injection_kg_s":{"sink":-50.0}
    }]))
    .unwrap()
}

fn stamp() -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..ModelOptions::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(b"fixture network"),
        Fingerprint::from_bytes(b"fixture conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn relative(actual: f64, expected: f64) {
    assert!(
        (actual / expected - 1.0).abs() < 1e-8,
        "{actual} != {expected}"
    );
}

#[test]
fn pressure_mass_flow_and_open_dead_branch_are_analytic_and_warm() {
    let (network, conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.0).unwrap();
    let mut config = SteadyConfig::new(&gas, &composition, temperature);
    config.friction = Some(PipeFriction::Constant(0.01));
    config.max_cell_length_m = Some(6_250.0);

    let result = solve(&network, &conditions, &config, None, stamp()).unwrap();
    let values = result.values();
    let inlet = conditions.pressure_pa_abs["source"];
    let rt = inlet.pascals()
        / gas
            .evaluate(inlet, temperature, &composition)
            .unwrap()
            .values
            .density_kg_m3;
    let area = std::f64::consts::PI * 0.75_f64.powi(2) / 4.0;
    let expected = (inlet.pascals().powi(2)
        - rt * 0.01 * 50.0_f64.powi(2) * 25_000.0 / (0.75 * area.powi(2)))
    .sqrt();
    relative(values.pressure_pa_abs["sink"], expected);
    relative(values.mass_flow_kg_s["main"], 50.0);
    relative(values.net_injection_kg_s["source"], 50.0);
    assert_eq!(values.mass_flow_kg_s["dead_leg"], 0.0);
    assert_eq!(values.mass_flow_kg_s["valve"], 0.0);
    assert_eq!(
        values.pressure_pa_abs["sink"],
        values.pressure_pa_abs["dead"]
    );

    let warm = WarmStart::from(values);
    let repeated = solve(&network, &conditions, &config, Some(&warm), stamp()).unwrap();
    relative(repeated.values().pressure_pa_abs["sink"], expected);
    assert!(repeated.report().iterations <= result.report().iterations);
}

#[test]
fn an_initial_island_without_pressure_reports_ill_posed() {
    let (network, mut conditions) = fixture();
    conditions.closed_elements.insert("valve".into());
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    assert_eq!(
        solve(&network, &conditions, &config, None, stamp())
            .unwrap_err()
            .status(),
        SolveStatus::IllPosed
    );
}

#[test]
fn topology_event_uses_previous_pressure_only_for_a_demand_free_island() {
    let (network, mut conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    let prior = solve(&network, &conditions, &config, None, stamp()).unwrap();
    conditions.closed_elements.insert("valve".into());
    let continued = gazflow_core::steady::solve_after_event(
        &network,
        &conditions,
        &config,
        prior.values(),
        stamp(),
    )
    .unwrap();
    assert_eq!(continued.values().mass_flow_kg_s["valve"], 0.0);
    assert_eq!(continued.values().floating_pressure_anchors_pa_abs.len(), 1);
    let (anchor, pressure) = continued
        .values()
        .floating_pressure_anchors_pa_abs
        .iter()
        .next()
        .unwrap();
    assert_eq!(*pressure, prior.values().pressure_pa_abs[anchor]);
    assert!(
        continued
            .values()
            .warnings
            .iter()
            .any(|message| message.contains(anchor))
    );
    conditions.mass_injection_kg_s.insert(
        "dead_tip".into(),
        gazflow_core::units::MassFlow::from_kg_per_second(-1.0).unwrap(),
    );
    assert_eq!(
        gazflow_core::steady::solve_after_event(
            &network,
            &conditions,
            &config,
            prior.values(),
            stamp(),
        )
        .unwrap_err()
        .status(),
        SolveStatus::IllPosed
    );
}

#[test]
fn orientation_and_input_order_preserve_the_hydraulic_state() {
    let (mut network, conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config =
        SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    config.max_cell_length_m = Some(6_250.0);
    let original = solve(&network, &conditions, &config, None, stamp()).unwrap();
    network.nodes.reverse();
    network.elements.reverse();
    for element in &mut network.elements {
        let link = element.link_mut();
        std::mem::swap(&mut link.from, &mut link.to);
    }
    let reversed = solve(&network, &conditions, &config, None, stamp()).unwrap();
    for (node, &pressure) in &original.values().pressure_pa_abs {
        relative(reversed.values().pressure_pa_abs[node], pressure);
    }
    relative(
        reversed.values().mass_flow_kg_s["main"],
        -original.values().mass_flow_kg_s["main"],
    );
    assert_eq!(reversed.values().mass_flow_kg_s["dead_leg"], 0.0);
}

#[test]
fn numerically_infeasible_demand_is_not_published() {
    let (network, mut conditions) = fixture();
    conditions.mass_injection_kg_s.insert(
        "sink".into(),
        gazflow_core::units::MassFlow::from_kg_per_second(-10_000.0).unwrap(),
    );
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config =
        SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.01));
    assert_eq!(
        solve(&network, &conditions, &config, None, stamp())
            .unwrap_err()
            .status(),
        SolveStatus::NotConverged
    );
}

#[test]
fn parallel_local_evaluation_is_bit_reproducible() {
    let (network, conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config =
        SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    config.max_cell_length_m = Some(50.0);
    let execute = |workers| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| solve(&network, &conditions, &config, None, stamp()).unwrap())
    };
    let serial = execute(1);
    let parallel = execute(3);
    assert_eq!(serial.report(), parallel.report());
    assert_eq!(
        serial.values().pressure_pa_abs,
        parallel.values().pressure_pa_abs
    );
    assert_eq!(
        serial.values().mass_flow_kg_s,
        parallel.values().mass_flow_kg_s
    );
    assert_eq!(
        serial.values().pipe_internal_pressure_pa_abs,
        parallel.values().pipe_internal_pressure_pa_abs
    );
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config { cases: 1000, failure_persistence: None, ..proptest::test_runner::Config::default() })]
    #[test]
    fn small_passive_loops_balance_mass(
        withdrawal in 0.1_f64..80.0,
        injection in -10.0_f64..25.0,
        chord_length in 2000.0_f64..20_000.0,
        chord_diameter in 0.55_f64..0.9,
    ) {
        use proptest::prop_assert;
        let (mut network, mut conditions) = fixture();
        let other: gazflow_core::network::Element = serde_json::from_value(json!({
            "kind":"pipe", "id":"chord", "from":"source", "to":"dead_tip",
            "length_m":chord_length, "diameter_m":chord_diameter, "roughness_m":0.00005
        })).unwrap();
        network.elements.push(other);
        conditions.mass_injection_kg_s.insert("sink".into(), gazflow_core::units::MassFlow::from_kg_per_second(-withdrawal).unwrap());
        conditions.mass_injection_kg_s.insert("dead_tip".into(), gazflow_core::units::MassFlow::from_kg_per_second(injection).unwrap());
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let result = solve(&network, &conditions, &config, None, stamp()).unwrap();
        let flows = &result.values().mass_flow_kg_s;
        prop_assert!((flows["main"] - flows["valve"] - withdrawal).abs() <= 1e-10);
        prop_assert!((flows["valve"] - flows["dead_leg"]).abs() <= 1e-10);
        prop_assert!((flows["dead_leg"] + flows["chord"] + injection).abs() <= 1e-10);
        prop_assert!(result.report().relative_mass_imbalance <= 1e-10);
    }
}
