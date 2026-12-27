use serde_json::json;

use super::*;
use crate::assembly::structure;
use crate::gas::composition::{Component, Composition};
use crate::gas::eos::{Gerg2008, IdealGas};
use crate::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};
use crate::units::{Pressure, Temperature};

#[test]
fn contracted_station_bypass_matches_the_explicit_transient_equations() {
    use crate::options::EosModel;
    use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
    use crate::steady::newton::{LinearizationContext, StepSeed, solve_step};
    use crate::transient::{initial_state, integrator::StageScheme};
    use crate::units::MassFlow;

    let network: Network = serde_json::from_value(json!({
        "nodes":[
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"exit","elevation_m":0.0}
        ],
        "edges":[
            {"kind":"compressor_station","id":"s","from":"a","to":"b",
             "limits":{"internal_bypass_required":true},
             "equipment":{"bypass_characteristic":"gas_lib_open_valve",
                          "compressors":[],"drives":[],"configurations":[]}},
            {"kind":"pipe","id":"p","from":"b","to":"c","length_m":1000.0,
             "diameter_m":0.8,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let mut conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6},"mass_injection_kg_s":{"c":2.0},
        "stations":{"s":{"command":"forced_bypass"}}
    }))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let solver_options = SolverOptions::default();
    let stamp = ModelStamp::new(
        options,
        solver_options,
        Fingerprint::from_bytes(b"network"),
        Fingerprint::from_bytes(b"conditions"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let steady =
        crate::steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap();
    let previous = initial_state(&network, &config, &steady).unwrap();
    conditions
        .mass_injection_kg_s
        .insert("c".into(), MassFlow::from_kg_per_second(2.1).unwrap());
    // The hydraulic root carries reverse flow. Change the direction command to check
    // that reporting still evaluates the recovered signed flow against the bounds.
    conditions
        .bypass_directions
        .insert("s".into(), StationBypassDirection::Forward);
    let explicit = structure::build_transient(&network, &conditions, false).unwrap();
    let contracted = structure::build_transient(&network, &conditions, true).unwrap();
    let [explicit, contracted] = [&explicit, &contracted].map(|topology| {
        let system = System::prepare_transient(
            &network,
            topology,
            &config,
            &options,
            &conditions,
            &previous,
            None,
            None,
        )
        .unwrap();
        let (seed, history) = system.transient_seed(&previous).unwrap();
        let seconds = 60.0;
        let forcing = system
            .transient_forcing(&history, seconds, StageScheme::Euler, None)
            .unwrap();
        let state = solve_step(
            &system,
            StepSeed { initial: seed, correction: None },
            TimeTerm::Implicit { forcing: &forcing },
            &solver_options,
            &mut Default::default(),
            LinearizationContext {
                seconds,
                model: options,
                pressure_ref: system.pressure_ref,
                flow_ref: system.flow_ref,
                slot: 0,
            },
            &|_| panic!("default tolerances must skip refinement"),
        )
        .map_err(|error| error.reason)
        .unwrap()
        .state;
        let hydraulic = system
            .results(
                &state,
                &conditions,
                &config.hydraulic,
                &options,
                solver_options.relative_tolerance,
            )
            .unwrap();
        (system.dimension(), hydraulic)
    });
    assert_eq!(explicit.0 - contracted.0, 2);
    for id in ["a", "b", "c"] {
        assert!(
            (explicit.1.pressure_pa_abs[id] - contracted.1.pressure_pa_abs[id]).abs() < 1e-7
        );
        assert!(
            (explicit.1.net_injection_kg_s[id] - contracted.1.net_injection_kg_s[id]).abs()
                < 1e-9
        );
    }
    for id in ["s", "p"] {
        assert!((explicit.1.mass_flow_kg_s[id] - contracted.1.mass_flow_kg_s[id]).abs() < 1e-9);
    }
    let report = &contracted.1.compressor_stations["s"];
    assert_eq!(report.mode, StationMode::OutsideEnvelope);
    assert_eq!(report.m_in_kg_s, report.m_out_kg_s);
    assert!(report.m_in_kg_s < 0.0);
    assert_eq!(report.fuel_kg_s, 0.0);
    assert_eq!(report.violated_limits.len(), 1);

    let mut two_anchors = conditions.clone();
    two_anchors
        .pressure_pa_abs
        .insert("b".into(), Pressure::from_pascals(3e6).unwrap());
    let error = structure::build_transient(&network, &two_anchors, true).unwrap_err();
    assert!(error.to_string().contains("indeterminate bypass flow"));
}

#[test]
fn floating_reference_keeps_the_physical_balance_and_fixed_csc_coordinates() {
    let (network, conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes":[
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"exit", "kind":"exit", "elevation_m":0.0}
            ],
            "edges":[{"kind":"check_valve", "id":"check", "from":"source", "to":"exit"}]
        }, {
            "pressure_pa_abs":{"source":6000000.0}
        }]))
        .unwrap();
    let topology = structure::build(&network, &conditions).unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let composition = Composition::pure(Component::Methane);
    let setup = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(288.).unwrap());
    let system = System::prepare(
        &network,
        &topology,
        &setup,
        &ModelOptions::default(),
        &conditions,
    )
    .unwrap();
    let pattern = system.pattern.as_ref().unwrap();
    let state = [1.05, 0.1];
    assert!(system.active_connectivity(&state, 1e-8).unwrap()[0].passing);
    assert!(!system.active_connectivity(&[1.05, 0.0], 1e-8).unwrap()[0].passing);
    let mut batch = system.evaluation();
    let floating = FloatingState {
        anchors: BTreeMap::from([(0, 1.0)]),
    };
    system
        .assemble_with_modes(
            &state,
            TimeTerm::Steady,
            None,
            true,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &floating,
            },
            &mut batch,
        )
        .unwrap();
    assert_eq!(batch.physical_mass_residual, [-0.1]);
    assert!((batch.residual[0] - 0.05).abs() < 1e-14);
    for column in 0..pattern.dimension() {
        let range = pattern.col_offsets()[column]..pattern.col_offsets()[column + 1];
        let diagonal = pattern.row_indices()[range.clone()]
            .binary_search(&0)
            .unwrap();
        let expected = if column == 0 { 1.0 } else { 0.0 };
        assert_eq!(batch.jacobian[range.start + diagonal], expected);
    }
    let report = system.report(&batch, 1, 0.);
    assert_eq!(report.relative_mass_imbalance, 1.0);
    assert!((report.scaled_residual - 0.05).abs() < 1e-14);
    assert_eq!(report.worst_equation, "mass balance at exit");
    let rank = system.active_jacobian_rank(pattern, &batch.jacobian);
    assert!(
        rank.contains("structural rank 1/2") && rank.contains("flow in check[1]"),
        "{rank}"
    );
    let diagnostic = serde_json::to_value(report).unwrap();
    assert_eq!(
        diagnostic["worst_residual"],
        json!({
            "value": -0.1, "unit": "kg/s", "scaled_magnitude": 1.0
        })
    );

    system
        .assemble_with_modes(
            &[state[0], 0.0],
            TimeTerm::Steady,
            None,
            true,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &floating,
            },
            &mut batch,
        )
        .unwrap();
    let report = system.report(&batch, 1, 0.);
    assert_eq!(report.worst_equation, "pressure anchor at exit");
    let diagnostic = serde_json::to_value(report).unwrap();
    assert_eq!(diagnostic["worst_residual"]["unit"], "Pa");
    assert!((diagnostic["worst_residual"]["value"].as_f64().unwrap() - 3e5).abs() < 1e-8);
}

#[test]
fn large_pipe_inventory_does_not_hide_a_dynamic_mass_residual() {
    use crate::options::{EosModel, SolverOptions};
    use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
    use crate::transient::{TransientConfig, initial_state, integrator::StageScheme};

    let (network, conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":4.0,
             "diameter_m":2.0,"roughness_m":0.0}
        ]
    },{"pressure_pa_abs":{"a":3e6}}]))
        .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic =
        SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let mut config = TransientConfig::new(hydraulic);
    config.quasi_steady_below_m = Some(5.0);
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let solver_options = SolverOptions::default();
    let stamp = ModelStamp::new(
        options,
        solver_options,
        Fingerprint::from_bytes(b"pipe"),
        Fingerprint::from_bytes(b"conditions"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let steady =
        crate::steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap();
    let previous = initial_state(&network, &config, &steady).unwrap();
    let structure = structure::build_transient(&network, &conditions, false).unwrap();
    let system = System::prepare_transient(
        &network,
        &structure,
        &config,
        &options,
        &conditions,
        &previous,
        None,
        None,
    )
    .unwrap();
    let (mut perturbation, history) = system.transient_seed(&previous).unwrap();
    let forcing = system
        .transient_forcing(&history, 0.1, StageScheme::Euler, None)
        .unwrap();
    // Inject a finite mass-flow error at the fixed-pressure inlet, leaving the outlet
    // flow and both stored pressures alone. Nodal and momentum rows retain zero residual.
    perturbation[system.pressure_count] = 1e-9 / system.flow_ref;
    let mut evaluation = system.evaluation();
    system
        .assemble_with_modes(
            &perturbation,
            TimeTerm::Implicit { forcing: &forcing },
            None,
            true,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &FloatingState::default(),
            },
            &mut evaluation,
        )
        .unwrap();
    let layout = system.transient.as_ref().unwrap();
    let row = layout
        .continuity_rows
        .iter()
        .position(|&flag| flag)
        .unwrap();
    let stock_only = evaluation.residual[row].abs() / evaluation.throughflow[row];
    assert!(stock_only < solver_options.continuity_tolerance);
    let report = system.report(&evaluation, 1, 0.0);
    assert!(report.relative_mass_imbalance > solver_options.continuity_tolerance);
    assert_eq!(report.worst_equation, "continuity in p[1]");
    assert!((report.worst_residual.unwrap().value.abs() - 1e-9).abs() < 1e-15);
}

#[test]
fn regulator_terminal_loss_differentiates_density_at_both_ports() {
    let eos = IdealGas::with_specific_gas_constant(2200.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas: Gas<'_> =
        IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.).unwrap());
    let [p1, p2, q] = [5e6_f64, 4e6, 40.];
    let gradient = std::array::from_fn(|i| Dual::<3>::variable([p1, p2, q][i], i));
    let a = 300.;
    let b = 400.;
    let chi = 500. * 300.;
    let loss = terminal_loss(&gradient, &gas, [a, b]).unwrap();
    let expected = chi * q * q * (a / p1 + b / p2);
    let derivative = [
        -chi * q * q * a / p1.powi(2),
        -chi * q * q * b / p2.powi(2),
        2. * expected / q,
    ];
    assert!((loss.value() / expected - 1.).abs() < 1e-14);
    for (calculated, expected) in loss.gradient().iter().zip(derivative) {
        assert!((calculated / expected - 1.).abs() < 1e-14);
    }
    assert_eq!(terminal_loss(&[p1, p2, 0.], &gas, [a, b]).unwrap(), 0.0);
}

#[test]
fn cv_port_uses_and_differentiates_the_isentropic_exponent_of_each_eos_representation() {
    let eos = Gerg2008;
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let table = GasTable::build(
        &eos,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let direct = IsothermalGas::new(&eos, &composition, temperature);
    let tabulated = IsothermalGas::new(&eos, &composition, temperature)
        .with_table(&table, &[1.0])
        .unwrap();
    let p = 5.1e6;
    let h = 100.;
    for (gas, expected) in [
        (
            &direct,
            eos.evaluate(
                Pressure::from_pascals(p).unwrap(),
                temperature,
                &composition,
            )
            .unwrap()
            .values,
        ),
        (
            &tabulated,
            table
                .evaluate(Pressure::from_pascals(p).unwrap(), temperature, &[1.])
                .unwrap()
                .values,
        ),
    ] {
        let property = gas.cv_port(Dual::<1>::variable(p, 0), true).unwrap();
        // Real-gas κ = ρc²/p, not cp/cv, which is about 0.1 larger for methane at 51 bar.
        assert!((property.isentropic_exponent.value() - expected.isentrope_exponent).abs() < 1e-12);
        assert!(
            (property.isentropic_exponent.value() - expected.cp_j_kg_k / expected.cv_j_kg_k)
                .abs()
                > 1e-2
        );
        let low = gas.cv_port(p - h, false).unwrap();
        let high = gas.cv_port(p + h, false).unwrap();
        let finite = (high.isentropic_exponent - low.isentropic_exponent) / (2. * h);
        assert!(finite.abs() > 1e-10);
        assert!((property.isentropic_exponent.gradient()[0] / finite - 1.).abs() < 5e-6);
    }
}

#[test]
fn initializer_has_no_arbitrary_fixed_loss_at_equal_reference_pressures() {
    let (network, conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"exit", "kind":"exit", "elevation_m":0.0}
            ],
            "edges": [
                {"kind":"resistor", "id":"a", "from":"source", "to":"exit",
                 "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}}
            ]
        }, {
            "pressure_pa_abs":{"source":6000000.0},
            "mass_injection_kg_s":{"exit":-1.0}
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
    let mut linear = system.evaluation();
    system.initializer_system(&[1.0, 0.0], &mut linear).unwrap();
    assert_eq!(linear.residual[1], 0.0);
}

#[test]
fn stationary_and_pseudo_time_csc_match_finite_differences() {
    let (network, conditions): (Network, SimulationConditions) =
        serde_json::from_value(json!([{
            "nodes": [
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"joint", "kind":"interior", "elevation_m":100.0},
                {"id":"exit", "kind":"exit", "elevation_m":100.0}
            ],
            "edges": [
                {"kind":"pipe", "id":"pipe", "from":"source", "to":"joint", "length_m":25000.0,
                 "diameter_m":0.75, "roughness_m":0.0001},
                {"kind":"resistor", "id":"resistor", "from":"joint", "to":"exit",
                 "resistance":{"model":"drag","zeta":4.0,"diameter_m":0.75}}
            ]
        }, {
            "pressure_pa_abs":{"source":6000000.0},
            "mass_injection_kg_s":{"exit":-50.0}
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
    let pattern = system.pattern.as_ref().unwrap();
    let state = [0.98, 0.95, 0.83, 0.91];
    for pseudo in [
        None,
        Some(PseudoTime {
            old: &[1.0, 1.0, 1.0, 1.0],
            inverse_step: 2.0,
        }),
    ] {
        let mut exact = system.evaluation();
        let mut low = system.evaluation();
        let mut high = system.evaluation();
        system
            .assemble(&state, TimeTerm::Steady, pseudo, true, &mut exact)
            .unwrap();
        let h = 1e-5;
        for column in 0..pattern.dimension() {
            let mut from = state;
            let mut to = state;
            from[column] -= h;
            to[column] += h;
            system
                .assemble(&from, TimeTerm::Steady, pseudo, false, &mut low)
                .unwrap();
            system
                .assemble(&to, TimeTerm::Steady, pseudo, false, &mut high)
                .unwrap();
            let start = pattern.col_offsets()[column];
            let end = pattern.col_offsets()[column + 1];
            for row in 0..pattern.dimension() {
                let actual = pattern.row_indices()[start..end]
                    .binary_search(&row)
                    .map_or(0.0, |i| exact.jacobian[start + i]);
                let expected = (high.residual[row] - low.residual[row]) / (2.0 * h);
                assert!(
                    (actual - expected).abs() < 1e-7,
                    "J[{row},{column}]: {actual} != {expected}"
                );
            }
        }
    }
}
