use gazflow_core::elements::pipe::PipeFriction;
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, IdealGas};
use gazflow_core::network::{Network, SimulationConditions};
use gazflow_core::options::{EosModel, ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp, SolveStatus};
use gazflow_core::steady::{AssemblyMode, SteadyConfig, WarmStart, solve};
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
    use gazflow_core::gas::eos::{EosError, EosState};
    use gazflow_core::units::Pressure;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct RecordingGas {
        gas: IdealGas,
        workers: AtomicUsize,
    }

    impl Eos for RecordingGas {
        fn specification(&self) -> Option<gazflow_core::gas::eos::EosSpecification> {
            self.gas.specification()
        }

        fn evaluate(
            &self,
            pressure: Pressure,
            temperature: Temperature,
            composition: &Composition,
        ) -> Result<EosState, EosError> {
            if let Some(worker) = rayon::current_thread_index() {
                self.workers.fetch_or(1 << worker, Ordering::Relaxed);
                for _ in 0..128 {
                    std::hint::spin_loop();
                }
            }
            self.gas.evaluate(pressure, temperature, composition)
        }
    }

    let (network, conditions) = fixture();
    let composition = Composition::pure(Component::Methane);
    let execute = |assembly, workers| {
        let gas = RecordingGas {
            gas: IdealGas::new(2200.0).unwrap(),
            workers: AtomicUsize::new(0),
        };
        let mut config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        config.max_cell_length_m = Some(50.0);
        config.assembly = assembly;
        let result = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| solve(&network, &conditions, &config, None, stamp()).unwrap());
        (result, gas.workers.into_inner().count_ones())
    };
    let (serial, serial_workers) = execute(AssemblyMode::Sequential, 1);
    let (rayon_single, single_workers) = execute(AssemblyMode::Parallel, 1);
    let (rayon_parallel, parallel_workers) = execute(AssemblyMode::Parallel, 3);
    assert_eq!((serial_workers, single_workers), (1, 1));
    assert!(
        parallel_workers > 1,
        "the parallel evaluation must use several workers"
    );
    for parallel in [rayon_single, rayon_parallel] {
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

#[test]
fn tabulated_closure_is_recorded_and_must_match_the_model_stamp() {
    use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};

    let (network, conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.0).unwrap();
    let mut config = SteadyConfig::new(&gas, &composition, temperature);
    let table = GasTable::build(
        &gas,
        &TableSpec {
            pressure: GridAxis::new(4.0e6, 8.0e6, 9).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    config.table = Some((&table, &[1.0]));
    config.constant_viscosity_pa_s = Some(1e-5);
    config.friction = Some(PipeFriction::Constant(0.01));
    assert_eq!(
        solve(&network, &conditions, &config, None, stamp())
            .unwrap_err()
            .status(),
        SolveStatus::IllPosed
    );
    let direct = stamp();
    let tabulated = ModelStamp::new(
        *direct.model_options(),
        *direct.solver_options(),
        Fingerprint::from_bytes(b"fixture network"),
        Fingerprint::from_bytes(b"fixture conditions"),
        EosEvaluation::PressureTable,
    )
    .unwrap();
    let output = solve(&network, &conditions, &config, None, tabulated).unwrap();
    let closure = &output.values().closure;
    assert_eq!(closure.friction, PipeFriction::Constant(0.01));
    assert_eq!(closure.constant_viscosity_pa_s, Some(1e-5));
    assert_eq!(closure.table.as_ref().unwrap().source_fractions, [1.0]);
    assert_eq!(
        closure.table.as_ref().unwrap().specification,
        *table.specification()
    );
}

#[test]
fn fixed_drop_between_pressure_boundaries_reports_named_free_flow() {
    use gazflow_core::result::SolveError;
    use gazflow_core::units::Pressure;

    let (mut network, mut conditions) = fixture();
    network.elements[0] = serde_json::from_value(json!({
        "kind":"resistor", "id":"main", "from":"source", "to":"sink",
        "resistance":{"model":"fixed_loss","pressure_loss_pa":10000.0}
    }))
    .unwrap();
    conditions.mass_injection_kg_s.clear();
    conditions
        .pressure_pa_abs
        .insert("sink".into(), Pressure::from_pascals(5_990_000.0).unwrap());
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    let failure = solve(&network, &conditions, &config, None, stamp()).unwrap_err();
    let SolveError::IllPosed { objects, .. } = failure else {
        panic!("{failure:?}");
    };
    assert!(objects.iter().any(|label| label == "flow in main[1]"));
}

#[test]
fn fixed_drop_uses_the_physical_sign_after_the_linear_initializer() {
    let (mut network, mut conditions) = fixture();
    network.elements[0] = serde_json::from_value(json!({
        "kind":"resistor", "id":"main", "from":"source", "to":"sink",
        "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}
    }))
    .unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    for forward_flow in [-1.0, 1.0] {
        let injection = gazflow_core::units::MassFlow::from_kg_per_second(-forward_flow).unwrap();
        conditions
            .mass_injection_kg_s
            .insert("sink".into(), injection);
        let output = solve(&network, &conditions, &config, None, stamp()).unwrap();
        let delta =
            output.values().pressure_pa_abs["source"] - output.values().pressure_pa_abs["sink"];
        relative(delta, 50_000.0 * forward_flow);
        relative(output.values().mass_flow_kg_s["main"], forward_flow);
        assert!(delta * output.values().mass_flow_kg_s["main"] > 0.0);
    }
}

// Two parallel laminar pipes (Re < 2000) between the same two nodes. With the laminar weight
// g = 16·π·D·μ (src/elements/pipe.rs and friction.rs), the residual of one cell reads
//   p₁² − p₂² = χ·L·g·ṁ / (D·(A·η)²),  A = π·D²/4,  η = 1,
// so ṁ = π·D⁴·(p₁² − p₂²) / (256·χ·L·μ). With one cell per pipe, a common drop and a constant
// viscosity, the flow split is the ratio of D⁴: the small branch (D = 0.5 m) carries
// 0.5⁴ / (1 + 0.5⁴) = 1/17 of the total.
#[test]
fn parallel_laminar_split_follows_the_fourth_power_of_the_diameter() {
    let (network, conditions): (Network, SimulationConditions) = serde_json::from_value(json!([{
        "nodes": [
            {"id":"source", "kind":"entry", "elevation_m":0.0},
            {"id":"sink", "kind":"exit", "elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe", "id":"big", "from":"source", "to":"sink", "length_m":10000.0,
             "diameter_m":1.0, "roughness_m":0.0},
            {"kind":"pipe", "id":"small", "from":"source", "to":"sink", "length_m":10000.0,
             "diameter_m":0.5, "roughness_m":0.0}
        ]
    }, {
        "pressure_pa_abs":{"source":6000000.0},
        "mass_injection_kg_s":{"sink":-0.005}
    }]))
    .unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    config.constant_viscosity_pa_s = Some(1.1e-5);
    let result = solve(&network, &conditions, &config, None, stamp()).unwrap();
    let values = result.values();
    let big = values.mass_flow_kg_s["big"];
    let small = values.mass_flow_kg_s["small"];
    assert!(result.report().iterations > 0, "no Newton direction was computed");
    assert!((small / (big + small) * 17.0 - 1.0).abs() < 1e-6, "{small} {big}");
    relative(small + big, 0.005);
}

// A fixed-loss resistor feeds a dead-end branch: no flow, so the law Δp = ξ·sign(ṁ) must give
// Δp = 0 and the antenna sits at the source pressure, whatever the orientation of the arc.
#[test]
fn fixed_loss_antenna_without_demand_is_orientation_invariant() {
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    for (from, to) in [("source", "tip"), ("tip", "source")] {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"tip", "kind":"interior", "elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"resistor", "id":"loss", "from":from, "to":to,
                     "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0}
            }]))
            .unwrap();
        let result = solve(&network, &conditions, &config, None, stamp()).unwrap();
        let values = result.values();
        assert_eq!(values.mass_flow_kg_s["loss"], 0.0, "{from}->{to}");
        relative(values.pressure_pa_abs["tip"], 6_000_000.0);
    }
}

// The velocity is largest where the density is smallest, at the low-pressure end of a cell.
// A single 60 -> ~20 bar cell has a mean-pressure Mach below 0.2 while the outlet Mach is above
// it: the warning must be evaluated at min(p₁, p₂), not at the mean pressure.
#[test]
fn mach_warning_uses_the_low_pressure_end_of_the_cell() {
    let (network, conditions): (Network, SimulationConditions) = serde_json::from_value(json!([{
        "nodes": [
            {"id":"source", "kind":"entry", "elevation_m":0.0},
            {"id":"sink", "kind":"exit", "elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe", "id":"line", "from":"source", "to":"sink", "length_m":4900.0,
             "diameter_m":0.5, "roughness_m":0.0}
        ]
    }, {
        "pressure_pa_abs":{"source":6000000.0},
        "mass_injection_kg_s":{"sink":-290.0}
    }]))
    .unwrap();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.01));
    config.velocity_warning_m_s = Some(60.0);
    let result = solve(&network, &conditions, &config, None, stamp()).unwrap();
    let values = result.values();
    let cell = &values.pipe_cells["line"][0];
    let outlet = values.pressure_pa_abs["sink"];
    assert!(cell.mach < 0.2, "mean Mach {}", cell.mach);
    // Ideal gas, isothermal: velocity ∝ 1/p, so the outlet Mach is mean Mach × p_mean / p_out.
    assert!(cell.mach * cell.mean_pressure_pa / outlet > 0.2);
    assert!(values.warnings.iter().any(|w| w.contains("line[1]: Mach")), "{:?}", values.warnings);
    assert!(values.warnings.iter().any(|w| w.contains("line[1]: speed")), "{:?}", values.warnings);
}

fn tabulated_stamp() -> ModelStamp {
    let direct = stamp();
    ModelStamp::new(
        *direct.model_options(),
        *direct.solver_options(),
        Fingerprint::from_bytes(b"fixture network"),
        Fingerprint::from_bytes(b"fixture conditions"),
        EosEvaluation::PressureTable,
    )
    .unwrap()
}

// The table continues affinely outside its range (gas/table.rs). The solution is published, but
// every node or pipe whose pressure leaves the specification is named in the warnings.
#[test]
fn pressures_outside_the_eos_table_range_are_named_in_the_warnings() {
    use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};

    let (network, conditions) = fixture();
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.0).unwrap();
    let build = |low: f64, high: f64| {
        GasTable::build(
            &gas,
            &TableSpec {
                pressure: GridAxis::new(low, high, 9).unwrap(),
                temperature: TemperatureGrid::Isothermal(temperature),
                sources: vec![composition],
                simplex_degree: 0,
            },
        )
        .unwrap()
    };
    let solve_with = |table: &GasTable| {
        let mut config = SteadyConfig::new(&gas, &composition, temperature);
        config.table = Some((table, &[1.0]));
        config.constant_viscosity_pa_s = Some(1e-5);
        config.friction = Some(PipeFriction::Constant(0.01));
        solve(&network, &conditions, &config, None, tabulated_stamp()).unwrap()
    };

    let narrow = build(4.0e6, 5.0e6);
    let result = solve_with(&narrow);
    assert_eq!(result.status(), SolveStatus::Converged);
    let warnings = &result.values().warnings;
    for name in ["node source", "node sink", "pipe main"] {
        assert!(
            warnings
                .iter()
                .any(|w| w.contains(name) && w.contains("outside the EOS table range")),
            "{name}: {warnings:?}"
        );
    }

    let wide = build(4.0e6, 8.0e6);
    let result = solve_with(&wide);
    assert!(
        !result
            .values()
            .warnings
            .iter()
            .any(|w| w.contains("EOS table range")),
        "{:?}",
        result.values().warnings
    );
}
