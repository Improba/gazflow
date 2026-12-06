#![cfg(feature = "nlp-ipopt")]

use std::collections::BTreeMap;

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Element, Network, SimulationConditions, StationControl, StationSetpoint},
    nova::{
        nlp::{NlpOptions, Objective, SearchResult, optimize},
        verify::{NominatedBoundary, Nomination, Tolerance, verify},
    },
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

#[test]
fn pressure_command_can_move_from_the_default_to_the_independent_threshold() {
    // At fixed flow the necessary discharge pressure is the square root of the
    // sum of the mandated delivery pressure squared and the Weymouth loss.
    let r = 500.0;
    let temperature_k = 300.0;
    let d = 0.4_f64;
    let length = 20_000.0;
    let epsilon = 0.0001_f64;
    let q = 2.00_f64;
    let outlet_floor = 4_400_000.0_f64;
    let lambda = (-2.0 * (epsilon / (3.7 * d)).log10()).powi(-2);
    let area = std::f64::consts::PI * d * d / 4.0;
    let threshold = (outlet_floor.powi(2)
        + lambda * length * r * temperature_k * q.powi(2) / (d * area.powi(2)))
    .sqrt();
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"discharge","kind":"interior","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":outlet_floor,"max":6e6}}
        ],
        "edges": [
            {"kind":"compressor_station","id":"station","from":"source","to":"discharge",
             "equipment":{
                "compressors":[{"kind":"piston","id":"unit","drive_id":"motor","speed_bounds_per_s":{"min":1.0,"max":8.0},
                   "operating_volume_m3":0.025,"max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                "drives":[{"id":"motor","kind":"electric_motor","max_power_coefficients":[1e4,0.0,0.0],"max_power_measurements":[],"energy_consumption_measurements":[]}],
                "configurations":[{"id":"one","stages":[{"number":1,"parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]
             }},
            {"kind":"pipe","id":"pipe","from":"discharge","to":"demand","length_m":length,"diameter_m":d,"roughness_m":epsilon}
        ]
    })).unwrap();
    let default_pressure = 4_200_000.0;
    assert!(threshold > default_pressure);
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-q},
        "stations":{"station":{"command":"in_service","configuration_id":"one",
          "setpoint":{"quantity":"outlet_pressure_pa_abs","value":default_pressure},
          "electric_efficiency":{"motor":0.95}}}
    }))
    .unwrap();
    let fixed = |v| NominatedBoundary {
        injection_kg_s: Bounds {
            min: Some(MassFlow::from_kg_per_second(v).unwrap()),
            max: Some(MassFlow::from_kg_per_second(v).unwrap()),
        },
        pressure_pa_abs: Bounds::default(),
    };
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: BTreeMap::from([("source".into(), fixed(q)), ("demand".into(), fixed(-q))]),
    };
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        friction: FrictionLaw::Nikuradse,
        ..Default::default()
    };
    let stamp = |network: &Network, conditions: &SimulationConditions| {
        ModelStamp::new(
            options,
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let eos = IdealGas::with_specific_gas_constant(1750.0, r).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(
        &eos,
        &composition,
        Temperature::from_kelvin(temperature_k).unwrap(),
    );
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    let nlp_options = NlpOptions {
        objective: Objective::ShaftPower,
        starts: 1,
        tolerance,
        ..NlpOptions::default()
    };
    let result = optimize(
        &network,
        &nomination,
        &defaults,
        &config,
        stamp(&network, &defaults),
        &nlp_options,
    )
    .unwrap();
    let SearchResult::Candidate(candidate) = result else {
        panic!("no optimized candidate: {result:?}")
    };
    let StationControl::InService(control) = &candidate.conditions.stations["station"] else {
        panic!("station is not running")
    };
    let StationSetpoint::OutletPressurePaAbs { value: command } = control.setpoint else {
        panic!("expected outlet command")
    };
    assert!(
        (command.pascals() - threshold).abs() <= 0.1,
        "required {threshold} Pa, optimized {}",
        command.pascals()
    );
    assert!((candidate.state.pressure_pa_abs["demand"] - outlet_floor).abs() <= 0.1);
    let anchor_pressure = candidate.conditions.pressure_pa_abs["source"].pascals();
    assert!(
        (anchor_pressure - 4.0e6).abs() <= tolerance.pressure_pa,
        "anchor {anchor_pressure} Pa"
    );
    let exponent = r / 1750.0;
    let adiabatic_head = r * temperature_k / exponent * ((threshold / 4e6).powf(exponent) - 1.0);
    let shaft_power = q * adiabatic_head / 0.8;
    let objective = candidate.phase_two_objective_si.unwrap();
    assert!(
        (objective - shaft_power).abs() <= 0.1,
        "oracle {shaft_power} W, NLP {objective} W"
    );
    println!(
        "school case: threshold {threshold:.6} Pa, command {:.6} Pa, power {objective:.6} W",
        command.pascals()
    );
    assert!(
        !candidate
            .conditions
            .mass_injection_kg_s
            .contains_key("source")
    );
    let verified = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&network, &candidate.conditions),
        tolerance,
    )
    .unwrap();
    assert!((verified.replay().values().pressure_pa_abs["discharge"] - threshold).abs() <= 0.1);

    // Replacing the default command alone cannot overcome a physical delivery ceiling.
    let mut limited = network;
    let Element::CompressorStation { limits, .. } = &mut limited.elements[0] else {
        panic!("missing station")
    };
    limits.outlet_max_pressure_pa_abs = Some(Pressure::from_pascals(4_300_000.0).unwrap());
    let result = optimize(
        &limited,
        &nomination,
        &defaults,
        &config,
        stamp(&limited, &defaults),
        &nlp_options,
    )
    .unwrap();
    let SearchResult::NotFound(report) = result else {
        panic!("unexpected local candidate: {result:?}")
    };
    assert!(report.normalized_sum.is_some_and(|sum| sum > 1e-4));
    let best = report.best_point.unwrap();
    assert_eq!(best.pressure_pa_abs.len(), 3);
    assert_eq!(best.mass_flow_kg_s.len(), 2);
    assert!(best.boundary_injection_kg_s.contains_key("source"));
    assert!(report.largest_violations.iter().any(|entry| {
        entry.normalized > 1e-4
            && (entry.label.contains("MaximumOutletPressure")
                || entry.label.contains("demand: minimum node pressure"))
    }));
}

#[test]
fn passing_check_valve_has_a_relaxed_nlp_path_and_an_exact_replay() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"port","kind":"interior","elevation_m":0.0},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":3e6,"max":4e6}}
        ],
        "edges": [
            {"kind":"check_valve","id":"check","from":"source","to":"port"},
            {"kind":"pipe","id":"pipe","from":"port","to":"demand","length_m":20000.0,"diameter_m":0.4,"roughness_m":0.0001}
        ]
    })).unwrap();
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-2.0}
    }))
    .unwrap();
    let mut nominal = BTreeMap::new();
    for (name, q) in [("source", 2.0), ("demand", -2.0)] {
        let q = Some(MassFlow::from_kg_per_second(q).unwrap());
        nominal.insert(
            name.into(),
            NominatedBoundary {
                injection_kg_s: Bounds { min: q, max: q },
                pressure_pa_abs: Bounds::default(),
            },
        );
    }
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: nominal,
    };
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    let options = NlpOptions {
        tolerance,
        starts: 1,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions, eos| {
        ModelStamp::new(
            ModelOptions {
                eos,
                friction: FrictionLaw::Nikuradse,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.).unwrap();
    let config = SteadyConfig::new(&gas, &composition, temperature);
    let result = optimize(
        &network,
        &nomination,
        &defaults,
        &config,
        stamp(&defaults, EosModel::IdealGas),
        &options,
    )
    .unwrap();
    let SearchResult::Candidate(candidate) = result else {
        panic!("no passing check-valve point: {result:?}")
    };
    let replay = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&candidate.conditions, EosModel::IdealGas),
        tolerance,
    )
    .unwrap();
    let value = replay.replay().values();
    assert!((value.mass_flow_kg_s["check"] - 2.0).abs() <= 1e-7);
    assert!((value.pressure_pa_abs["source"] - value.pressure_pa_abs["port"]).abs() <= 1e-2);
    use gazflow_core::gas::{
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    };
    let direct = SteadyConfig::new(&Gerg2008, &composition, temperature);
    let invalid = optimize(
        &network, &nomination, &defaults, &direct, stamp(&defaults, EosModel::Gerg2008), &options,
    );
    assert!(matches!(invalid, Err(gazflow_core::nova::nlp::NlpError::Unsupported(_))));
    let spec = TableSpec {
        pressure: GridAxis::new(3e6,5e6,41).unwrap(),
        temperature: TemperatureGrid::Isothermal(temperature),
        sources: vec![composition],
        simplex_degree: 0,
    };
    let table = GasTable::build(&Gerg2008,&spec).unwrap();
    let mut tabulated_config = SteadyConfig::new(&Gerg2008,&composition,temperature);
    tabulated_config.table = Some((&table,&[1.0]));
    let table_stamp = ModelStamp::new(
        *stamp(&defaults,EosModel::Gerg2008).model_options(),SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&defaults).unwrap()),
        table.evaluation(),
    ).unwrap();
    let found = optimize(&network,&nomination,&defaults,&tabulated_config,table_stamp,&options).unwrap();
    let SearchResult::Candidate(candidate) = found else {panic!("tabulated search: {found:?}")};
    assert_eq!(candidate.interpolant.as_ref(),Some(&spec));
    assert_eq!(candidate.interpolant_source_fractions.as_deref(),Some([1.0].as_slice()));
    let verified = verify(
        &network,&nomination,&candidate.conditions,&candidate.state,&direct,
        stamp(&candidate.conditions,EosModel::Gerg2008),tolerance,
    ).unwrap();
    assert_ne!(candidate.optimization_stamp.eos_evaluation(),verified.replay().stamp().eos_evaluation());

}

#[test]
fn closed_valve_differential_cap_is_a_constraint_of_the_search() {
    // A regulator and a closed valve in parallel join two pressure zones. The default
    // regulator setpoint leaves 1 MPa across the closed valve, whose published cap is 0.1 MPa.
    // The search starts from that point and has no other reason to move: only the cap on the
    // closed valve brings the downstream zone back within 0.1 MPa of the upstream one.
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"high","kind":"interior","elevation_m":0.0},
            {"id":"low","kind":"interior","elevation_m":0.0},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":2e6,"max":4.2e6}}
        ],
        "edges": [
            {"kind":"pipe","id":"feed","from":"source","to":"high","length_m":1000.0,"diameter_m":0.4,"roughness_m":0.0001},
            {"kind":"regulator","id":"reg","from":"high","to":"low"},
            {"kind":"valve","id":"iso","from":"high","to":"low","max_differential_pa":1e5},
            {"kind":"pipe","id":"pipe","from":"low","to":"demand","length_m":20000.0,"diameter_m":0.4,"roughness_m":0.0001}
        ]
    })).unwrap();
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-2.0},
        "closed_elements":["iso"],
        "regulation":{"reg":{"command":"in_service","pressure_setpoint_pa_abs":3e6}}
    }))
    .unwrap();
    let mut nominal = BTreeMap::new();
    for (name, q) in [("source", 2.0), ("demand", -2.0)] {
        let q = Some(MassFlow::from_kg_per_second(q).unwrap());
        nominal.insert(
            name.into(),
            NominatedBoundary {
                injection_kg_s: Bounds { min: q, max: q },
                pressure_pa_abs: Bounds::default(),
            },
        );
    }
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: nominal,
    };
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    let options = NlpOptions {
        tolerance,
        starts: 1,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                friction: FrictionLaw::Nikuradse,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.).unwrap();
    let config = SteadyConfig::new(&gas, &composition, temperature);
    let result = optimize(&network, &nomination, &defaults, &config, stamp(&defaults), &options)
        .unwrap();
    let SearchResult::Candidate(candidate) = result else {
        panic!("no point: {result:?}")
    };
    let verified = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&candidate.conditions),
        tolerance,
    );
    let replay = match verified {
        Ok(point) => point,
        Err(gazflow_core::nova::verify::Reject::Operating { margins, .. }) => {
            let violated: Vec<_> = margins
                .iter()
                .filter(|m| m.value_si < -m.tolerance_si)
                .map(|m| (&m.object, &m.quantity, m.value_si))
                .collect();
            panic!("the replay refuses the point of the search: {violated:?}")
        }
        Err(reject) => panic!("the replay refuses the point of the search: {reject:?}"),
    };
    let values = replay.replay().values();
    let differential = values.pressure_pa_abs["high"] - values.pressure_pa_abs["low"];
    assert!(
        differential.abs() <= 1e5 + 1e-2,
        "closed valve differential {differential}"
    );
}

#[test]
fn parallel_regulators_get_a_replayable_split_of_the_nlp_point() {
    // Two regulators in parallel without droop. The point of the search is replayed with the
    // commands deduced from it: identical outlet setpoints would leave the flow sharing
    // indeterminate, so the commands must separate pressure control and flow sharing.
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"high","kind":"interior","elevation_m":0.0},
            {"id":"low","kind":"interior","elevation_m":0.0},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":2e6,"max":4.2e6}}
        ],
        "edges": [
            {"kind":"pipe","id":"feed","from":"source","to":"high","length_m":1000.0,"diameter_m":0.4,"roughness_m":0.0001},
            {"kind":"regulator","id":"reg","from":"high","to":"low"},
            {"kind":"regulator","id":"reg2","from":"high","to":"low"},
            {"kind":"pipe","id":"pipe","from":"low","to":"demand","length_m":20000.0,"diameter_m":0.4,"roughness_m":0.0001}
        ]
    })).unwrap();
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-2.0},
        "regulation":{
            "reg":{"command":"in_service","pressure_setpoint_pa_abs":3e6},
            "reg2":{"command":"in_service","pressure_setpoint_pa_abs":3e6}
        }
    }))
    .unwrap();
    let mut nominal = BTreeMap::new();
    for (name, q) in [("source", 2.0), ("demand", -2.0)] {
        let q = Some(MassFlow::from_kg_per_second(q).unwrap());
        nominal.insert(
            name.into(),
            NominatedBoundary {
                injection_kg_s: Bounds { min: q, max: q },
                pressure_pa_abs: Bounds::default(),
            },
        );
    }
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: nominal,
    };
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    let options = NlpOptions {
        tolerance,
        starts: 1,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                friction: FrictionLaw::Nikuradse,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.).unwrap();
    let config = SteadyConfig::new(&gas, &composition, temperature);
    let result = optimize(&network, &nomination, &defaults, &config, stamp(&defaults), &options)
        .unwrap();
    let SearchResult::Candidate(candidate) = result else {
        panic!("no point: {result:?}")
    };
    let verified = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&candidate.conditions),
        tolerance,
    );
    let replay = match verified {
        Ok(point) => point,
        Err(gazflow_core::nova::verify::Reject::Operating { margins, .. }) => {
            let violated: Vec<_> = margins
                .iter()
                .filter(|m| m.value_si < -m.tolerance_si)
                .map(|m| (&m.object, &m.quantity, m.value_si))
                .collect();
            panic!("the replay refuses the point of the search: {violated:?}")
        }
        Err(reject) => panic!("the replay refuses the point of the search: {reject:?}"),
    };
    let values = replay.replay().values();
    assert!((values.mass_flow_kg_s["reg"] + values.mass_flow_kg_s["reg2"] - 2.0).abs() <= 1e-6);
}

fn fixed_loss_study(flow_kg_s: f64) -> (Network, Nomination, SimulationConditions, Tolerance) {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":3e6,"max":4e6}}
        ],
        "edges": [
            {"kind":"resistor","id":"loss","from":"source","to":"demand","diameter_m":0.4,
             "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}}
        ]
    }))
    .unwrap();
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-flow_kg_s}
    }))
    .unwrap();
    let boundary = |q: f64| {
        let q = Some(MassFlow::from_kg_per_second(q).unwrap());
        NominatedBoundary {
            injection_kg_s: Bounds { min: q, max: q },
            pressure_pa_abs: Bounds::default(),
        }
    };
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: [
            ("source".into(), boundary(flow_kg_s)),
            ("demand".into(), boundary(-flow_kg_s)),
        ]
        .into(),
    };
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    (network, nomination, defaults, tolerance)
}

#[test]
fn fixed_loss_at_zero_or_tiny_flow_is_the_simulation_law_and_the_point_is_replayed() {
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(300.).unwrap());
    for flow in [0.0, 1e-9, 2.0] {
        let (network, nomination, defaults, tolerance) = fixed_loss_study(flow);
        let stamp = |conditions: &SimulationConditions| {
            ModelStamp::new(
                ModelOptions {
                    eos: EosModel::IdealGas,
                    friction: FrictionLaw::Nikuradse,
                    ..Default::default()
                },
                SolverOptions::default(),
                Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
                Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
                EosEvaluation::Direct,
            )
            .unwrap()
        };
        let options = NlpOptions {
            tolerance,
            starts: 1,
            ..Default::default()
        };
        let result = optimize(&network, &nomination, &defaults, &config, stamp(&defaults), &options)
            .unwrap();
        let SearchResult::Candidate(candidate) = result else {
            panic!("no point for flow {flow}: {result:?}")
        };
        // The replay is the judge: it must accept the NLP point unchanged.
        let replay = verify(
            &network,
            &nomination,
            &candidate.conditions,
            &candidate.state,
            &config,
            stamp(&candidate.conditions),
            tolerance,
        )
        .unwrap_or_else(|why| panic!("replay refused the point for flow {flow}: {why:?}"));
        let value = replay.replay().values();
        let drop = value.pressure_pa_abs["source"] - value.pressure_pa_abs["demand"];
        // Regularized law ξ·ṁ/√(ṁ²+ε²): no loss at zero flow, the full loss at 2 kg/s, and a
        // partial loss (sign 0.995 at ten widths) at 1e-9 kg/s. The replay accepted all three.
        match flow {
            0.0 => assert!(drop.abs() <= 1.0, "flow {flow}: drop {drop}"),
            2.0 => assert!((drop - 50_000.0).abs() <= 1.0, "flow {flow}: drop {drop}"),
            _ => assert!((0.0..=50_000.0 + 1.0).contains(&drop), "flow {flow}: drop {drop}"),
        }
    }
}

#[test]
fn fixed_loss_residual_derivatives_match_finite_differences() {
    use gazflow_core::{
        elements::{passive::PassiveElement, pipe::IsothermalGas},
        network::Resistance,
        real::Dual2,
    };
    let gas = IdealGas::new(2200.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let model = IsothermalGas::new(&gas, &composition, Temperature::from_kelvin(288.15).unwrap());
    let resistor = PassiveElement::Resistor(Resistance::FixedLoss {
        pressure_loss_pa: 40_000.0,
    });
    let flow_ref = 1.0;
    let value = |state: [f64; 3]| resistor.residual(&state, &model, flow_ref).unwrap();
    let step = |state: &[f64; 3], i: usize| {
        if i == 2 {
            1e-3 * state[2].abs().max(1e-10)
        } else {
            1e3
        }
    };
    // Rounding floor of the sign derivatives: cancellation in ξ·ṁ/√(ṁ²+ε²) leaves about
    // 1e-13·ξ/ṁ in the gradient and 1e-13·ξ/ṁ² in the Hessian, whose true values decay as ε².
    let noise = 1e-13 * 40_000.0;
    // Flows from a few regularization widths (1e-10) up to a normal flow, both signs.
    for flow in [3e-10, 1e-9, 1e-3, 2.0, -0.5] {
        let state = [4.04e6, 4e6, flow];
        let lifted = resistor
            .residual(
                &std::array::from_fn(|i| Dual2::<3>::variable(state[i], i)),
                &model,
                flow_ref,
            )
            .unwrap();
        for i in 0..3 {
            let h = step(&state, i);
            let shifted = |s: f64| {
                let mut x = state;
                x[i] += s;
                x
            };
            let fd = (value(shifted(h)) - value(shifted(-h))) / (2.0 * h);
            let exact = lifted.gradient()[i];
            assert!(
                (fd - exact).abs() <= 1e-5 * exact.abs().max(fd.abs()) + noise / flow.abs(),
                "flow {flow}, d/dx{i}: fd {fd}, exact {exact}"
            );
            // The Hessian row is the finite difference of the exact gradient.
            for j in 0..3 {
                let gradient_at = |s: f64| {
                    let x = shifted(s);
                    resistor
                        .residual(
                            &std::array::from_fn(|k| Dual2::<3>::variable(x[k], k)),
                            &model,
                            flow_ref,
                        )
                        .unwrap()
                        .gradient()[j]
                };
                let fd = (gradient_at(h) - gradient_at(-h)) / (2.0 * h);
                let exact = lifted.hessian()[i][j];
                assert!(
                    (fd - exact).abs() <= 1e-4 * exact.abs().max(fd.abs()) + noise / (flow * flow),
                    "flow {flow}, d2/dx{i}dx{j}: fd {fd}, exact {exact}"
                );
            }
        }
    }
}

#[test]
fn parallel_stations_get_a_replayable_split_of_the_nlp_point() {
    // Two identical stations in parallel share one effective pressure command in both
    // the NLP and the direct replay.
    let equipment = json!({"compressors":[{"kind":"piston","id":"unit","drive_id":"motor","speed_bounds_per_s":{"min":1.0,"max":8.0},
                   "operating_volume_m3":0.025,"max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                "drives":[{"id":"motor","kind":"electric_motor","max_power_coefficients":[1e4,0.0,0.0],"max_power_measurements":[],"energy_consumption_measurements":[]}],
                "configurations":[{"id":"one","stages":[{"number":1,"parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]});
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4e6,"max":4e6}},
            {"id":"discharge","kind":"interior","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}},
            {"id":"demand","kind":"exit","elevation_m":0.0,"pressure_bounds_pa_abs":{"min":4.4e6,"max":6e6}}
        ],
        "edges": [
            {"kind":"compressor_station","id":"cs1","from":"source","to":"discharge","equipment":equipment},
            {"kind":"compressor_station","id":"cs2","from":"source","to":"discharge","equipment":equipment},
            {"kind":"pipe","id":"pipe","from":"discharge","to":"demand","length_m":20000.0,"diameter_m":0.4,"roughness_m":0.0001}
        ]
    })).unwrap();
    let command = json!({"command":"in_service","configuration_id":"one",
          "setpoint":{"quantity":"outlet_pressure_pa_abs","value":4.6e6},
          "electric_efficiency":{"motor":0.95}});
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":4e6},
        "mass_injection_kg_s":{"demand":-2.0},
        "stations":{"cs1":command,"cs2":command}
    }))
    .unwrap();
    let mut nominal = BTreeMap::new();
    for (name, q) in [("source", 2.0), ("demand", -2.0)] {
        let q = Some(MassFlow::from_kg_per_second(q).unwrap());
        nominal.insert(
            name.into(),
            NominatedBoundary {
                injection_kg_s: Bounds { min: q, max: q },
                pressure_pa_abs: Bounds::default(),
            },
        );
    }
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: nominal,
    };
    let tolerance = Tolerance {
        mass_kg_s: 1e-7,
        pressure_pa: 1e-2,
        replay_relative: 1e-6,
    };
    let options = NlpOptions {
        tolerance,
        starts: 1,
        ..Default::default()
    };
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                friction: FrictionLaw::Nikuradse,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.).unwrap();
    let config = SteadyConfig::new(&gas, &composition, temperature);
    let result = optimize(&network, &nomination, &defaults, &config, stamp(&defaults), &options)
        .unwrap();
    let SearchResult::Candidate(candidate) = result else {
        panic!("no point: {result:?}")
    };
    let verified = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&candidate.conditions),
        tolerance,
    );
    let replay = match verified {
        Ok(point) => point,
        Err(gazflow_core::nova::verify::Reject::Operating { margins, .. }) => {
            let violated: Vec<_> = margins
                .iter()
                .filter(|m| m.value_si < -m.tolerance_si)
                .map(|m| (&m.object, &m.quantity, m.value_si))
                .collect();
            panic!("the replay refuses the point of the search: {violated:?}")
        }
        Err(reject) => panic!("the replay refuses the point of the search: {reject:?}"),
    };
    let values = replay.replay().values();
    for id in ["cs1", "cs2"] {
        assert!((values.mass_flow_kg_s[id] - 1.0).abs() <= 1e-6);
    }
    let [group] = &values.station_load_sharing[..] else {
        panic!("one station sharing group expected");
    };
    assert_eq!(group.leader, "cs1");
    assert_eq!(group.weights, [("cs1".into(), 0.5), ("cs2".into(), 0.5)].into());
    let StationControl::InService(first) = &candidate.conditions.stations["cs1"] else {
        panic!("cs1 is not running")
    };
    let StationControl::InService(second) = &candidate.conditions.stations["cs2"] else {
        panic!("cs2 is not running")
    };
    assert!(matches!(first.setpoint, StationSetpoint::OutletPressurePaAbs { .. }));
    assert_eq!(first.setpoint, second.setpoint);
}
