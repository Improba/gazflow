//! Admissible fixed-command studies on the complete small GasLib networks.

use std::{collections::BTreeMap, fs};

use gazflow_core::{
    elements::{
        active::ActiveMode,
        regulator::{PressureBranch, RegulatorMode},
        station::law::{StationEquation, StationMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{
        Element, SimulationConditions, StationControl, StationSetpoint, regulation::LossReference,
    },
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    units::Temperature,
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Deserialize;

#[derive(Deserialize)]
struct Study {
    size: u32,
    nomination_reference: String,
    source_sha256: BTreeMap<String, Fingerprint>,
    gas: Gas,
    conditions: SimulationConditions,
    gaslib_losses: BTreeMap<String, LossReference>,
    required_station_count: usize,
    expected_station_equations: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Gas {
    normal_density_kg_m3: f64,
    temperature_k: Temperature,
    cp_over_cv: f64,
}

fn within(id: &str, quantity: &str, value: f64, min: Option<f64>, max: Option<f64>, roundoff: f64) {
    assert!(
        value.is_finite()
            && min.is_none_or(|lo| value + roundoff >= lo)
            && max.is_none_or(|hi| value - roundoff <= hi),
        "{id} {quantity}: {value} outside [{min:?}, {max:?}]"
    );
}

fn replay_service(size: u32) {
    let study: Study = serde_json::from_slice(
        &fs::read(
            workspace::docs_dir()
                .join("science/validation/stations")
                .join(format!("gaslib{size}-service.json")),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(size, study.size);
    let dat = workspace::data_dir();
    for (name, expected) in &study.source_sha256 {
        let bytes = fs::read(dat.join(name)).unwrap();
        assert_eq!(&Fingerprint::from_bytes(&bytes), expected, "{name}");
    }
    let base = format!("GasLib-{size}");
    let (source, nomination) = gaslib::load_case(
        &dat.join(format!("{base}.net")),
        Some(&dat.join(format!("{base}.cs"))),
        &dat.join(format!("{base}.scn")),
    )
    .unwrap();
    assert_eq!(nomination.id, study.nomination_reference);
    let gas = study.gas;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(gas.normal_density_kg_m3),
        ..Default::default()
    };
    assert!(
        source
            .network
            .gas_sources
            .values()
            .all(|source| source.normal_density_kg_m3 == densities.common_kg_m3)
    );
    let mut network = source.to_mass_flow_network(&densities).unwrap();
    for element in &mut network.elements {
        if let Element::Regulator {
            link, open_loss, ..
        } = element
        {
            let reference = &study.gaslib_losses[&link.id];
            open_loss.inlet_reference = Some(reference.clone());
            open_loss.outlet_reference = Some(reference.clone());
        }
    }

    // Match the declared normal-state density using the benchmark's normal reference.
    let reference = gazflow_core::units::ReferenceConditions::default();
    let r = reference.pressure_pa.pascals()
        / (gas.normal_density_kg_m3 * reference.temperature_k.kelvin());
    let cp = gas.cp_over_cv * r / (gas.cp_over_cv - 1.0);
    let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, gas.temperature_k);
    let conditions = study.conditions;
    let solver_options = SolverOptions::default();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            friction: FrictionLaw::Nikuradse,
            ..Default::default()
        },
        solver_options,
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let solution = solve(&network, &conditions, &config, None, stamp).unwrap();
    let result = solution.values();
    println!("{base}: {:?}", solution.report());
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert_eq!(
        result.compressor_stations.len(),
        study.required_station_count
    );
    let pressure_roundoff_pa = 0.01;
    let flow_roundoff_kg_s = 1e-8;
    for node in &network.nodes {
        let id = &node.id;
        let p = node.pressure_bounds_pa_abs;
        let q = node.mass_flow_bounds_kg_s;
        within(
            id,
            "pressure [Pa]",
            result.pressure_pa_abs[id],
            p.min.map(|p| p.pascals()),
            p.max.map(|p| p.pascals()),
            pressure_roundoff_pa,
        );
        within(
            id,
            "mass injection [kg/s]",
            result.net_injection_kg_s[id],
            q.min.map(|q| q.kg_per_second()),
            q.max.map(|q| q.kg_per_second()),
            flow_roundoff_kg_s,
        );
    }
    for element in &network.elements {
        let link = element.link();
        let id = &link.id;
        let q = link.mass_flow_bounds_kg_s;
        within(
            id,
            "edge flow [kg/s]",
            result.mass_flow_kg_s[id],
            q.min.map(|q| q.kg_per_second()),
            q.max.map(|q| q.kg_per_second()),
            flow_roundoff_kg_s,
        );
        if let Element::Regulator {
            differential_bounds_pa,
            ..
        } = element
        {
            assert_eq!(
                result.element_modes[id],
                ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating))
            );
            let drop = result.pressure_pa_abs[&link.from] - result.pressure_pa_abs[&link.to];
            within(
                id,
                "regulator pressure reduction [Pa]",
                drop,
                differential_bounds_pa.min,
                differential_bounds_pa.max,
                pressure_roundoff_pa,
            );
        }
        if let Element::Pipe {
            pressure_max_pa_abs: Some(limit),
            ..
        } = element
        {
            within(
                id,
                "pipe pressure [Pa]",
                result.pressure_pa_abs[&link.from].max(result.pressure_pa_abs[&link.to]),
                None,
                Some(limit.pascals()),
                pressure_roundoff_pa,
            );
        }
    }
    for (id, station) in &result.compressor_stations {
        assert_eq!(station.mode, StationMode::Compression, "{id}");
        assert_eq!(
            serde_json::to_value(station.active_equation)
                .unwrap()
                .as_str(),
            Some(study.expected_station_equations[id].as_str()),
            "{id}"
        );
        assert!(
            station.violated_limits.is_empty(),
            "{id}: {:?}",
            station.violated_limits
        );
        assert!(station.m_in_kg_s > 0.0 && station.fuel_kg_s > 0.0, "{id}");
        let StationControl::InService(service) = &conditions.stations[id] else {
            panic!("{id} is not in service")
        };
        let StationSetpoint::SpeedPerS { machine_id, value } = &service.setpoint else {
            panic!("{id} lacks a speed command")
        };
        let point = station
            .machines
            .iter()
            .find(|machine| machine.machine_id == *machine_id)
            .unwrap();
        match station.active_equation {
            StationEquation::Setpoint => assert!((point.speed_per_s - value).abs() <= 1e-8, "{id}"),
            StationEquation::Choke => {
                assert!(point.speed_per_s < *value, "{id}");
                assert!(
                    station.active_limits.iter().any(|margin| {
                        margin.equation == StationEquation::Choke
                            && margin.value_si.abs()
                                <= solver_options.relative_tolerance * margin.scale_si
                    }),
                    "{id}: missing active choke limit"
                );
            }
            equation => panic!("{id}: unexpected active equation {equation:?}"),
        }
        for (machine, speed) in &service.fixed_machine_speed_per_s {
            let point = station
                .machines
                .iter()
                .find(|p| p.machine_id == *machine)
                .unwrap();
            assert!((point.speed_per_s - speed).abs() <= 1e-8, "{id} {machine}");
        }
    }
    let fuel: f64 = result
        .compressor_stations
        .values()
        .map(|s| s.fuel_kg_s)
        .sum();
    let injection: f64 = result.net_injection_kg_s.values().sum();
    assert!(
        (injection - fuel).abs() <= flow_roundoff_kg_s,
        "net input {injection} kg/s vs {fuel} kg/s of fuel"
    );
}

#[test]
fn complete_gaslib11_serves_the_declared_terminal_study_inside_machine_envelopes() {
    replay_service(11);
}

#[test]
fn complete_gaslib24_serves_the_declared_terminal_study_at_the_parallel_choke_limit() {
    replay_service(24);
}
