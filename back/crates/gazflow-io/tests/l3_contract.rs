//! Sentinelles du contrat d'import v2 contre les écarts du moteur historique.

use std::{collections::BTreeMap, fs};

use gazflow_core::{
    network::{CompressorKind, Element, Resistance},
    quality::{GlobalGas, GlobalGasSet},
    units::Pressure,
};
use gazflow_io::{v2::gaslib, workspace};

fn dataset(name: &str) -> gaslib::GasLibNetwork {
    let data = workspace::data_dir();
    let net = data.join(format!("{name}.net"));
    let cs = data.join(format!("{name}.cs"));
    gaslib::load_network(&net, Some(&cs)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn a_m2_resistor_coefficient_is_not_roughness() {
    let instance = dataset("GasLib-582");
    let resistor = instance
        .network
        .elements
        .iter()
        .find(|p| p.link().id == "resistor_1")
        .unwrap();
    let Element::Resistor {
        resistance: Resistance::Drag { zeta, diameter_m },
        ..
    } = resistor
    else {
        panic!("resistor_1 must use GasLib's drag law");
    };
    assert_eq!(*zeta, 63.50999832);
    assert!(diameter_m.metres() > 0.0);
}

#[test]
fn a_m7_source_properties_are_retained() {
    let instance = dataset("GasLib-11");
    let entry = &instance.network.gas_sources["entry01"];
    assert_eq!(entry.normal_density_kg_m3, Some(0.785));
    assert_eq!(entry.temperature_k.unwrap().kelvin(), 283.15);
    assert!((entry.molar_mass_kg_mol.unwrap() - 0.018_567_4).abs() < 1e-14);
    assert_eq!(
        entry.pseudocritical_temperature_k.unwrap().kelvin(),
        188.549758911
    );
    assert_eq!(
        entry.heat_capacity_coefficients,
        Some([31.8251781464, -0.00846800766885, 7.44647331885e-05])
    );
    assert!(instance.network.elements.iter().any(|e| matches!(
        e,
        Element::Pipe {
            heat_transfer_w_m2_k: Some(_),
            ..
        }
    )));
}

#[test]
fn a_m11_unknown_unit_is_rejected() {
    let data = workspace::data_dir();
    let source = fs::read_to_string(data.join("GasLib-11.net")).unwrap();
    let cs = fs::read_to_string(data.join("GasLib-11.cs")).unwrap();
    let xml = source.replacen("unit=\"km\"", "unit=\"inconnu\"", 1);
    assert_ne!(source, xml);
    let error = gaslib::parse_network(&xml, Some(&cs)).unwrap_err();
    assert_eq!(error.field, "length");
    assert!(error.message.contains("inconnu"));
}

#[test]
fn a_m12_a_bound_does_not_create_flow_or_pressure_reference() {
    let xml = r#"<boundaryValue><scenario id="bounds"><node id="exit" type="exit">
        <flow bound="lower" unit="m_cube_per_s" value="2"/>
        <flow bound="upper" unit="m_cube_per_s" value="4"/>
        <pressure bound="lower" unit="bar" value="40"/>
        </node></scenario></boundaryValue>"#;
    let scn = gaslib::parse_nomination(xml).unwrap();
    let boundary = &scn.boundaries["exit"];
    assert!(boundary.fixed_flow.is_none());
    assert_eq!(boundary.flow_bounds.min.unwrap().value, 2.0);
    assert_eq!(boundary.flow_bounds.max.unwrap().value, 4.0);
    assert_eq!(boundary.pressure_bounds_pa_abs.min.unwrap().pascals(), 4e6);
    assert!(boundary.pressure_bounds_pa_abs.max.is_none());
}

#[test]
fn a_m16_catalog_keeps_piston_and_turbo_units() {
    let path = workspace::data_dir().join("GasLib-582.cs");
    let catalog = gaslib::load_compressor_catalog(&path).unwrap();
    let units: Vec<_> = catalog
        .values()
        .flat_map(|station| &station.compressors)
        .collect();
    assert_eq!(units.len(), 9);
    let pistons: Vec<_> = units
        .iter()
        .filter_map(|unit| match unit.machine {
            CompressorKind::Piston {
                operating_volume_m3,
                max_compression_ratio,
                ..
            } => Some((operating_volume_m3, max_compression_ratio)),
            _ => None,
        })
        .collect();
    assert_eq!(pistons, [(0.5, Some(2.0))]);
    assert!(
        units
            .iter()
            .any(|unit| matches!(&unit.machine, CompressorKind::Turbo {
        efficiency_coefficients: Some(_), characteristic, ..
    } if characteristic.iter().any(|point| point.inlet_flow_m3_s == 4.0446)))
    );
    assert!(
        catalog
            .values()
            .any(|station| station.configurations.iter().any(|config| config
                .stages
                .iter()
                .any(|stage| stage.parallel_units.len() > 1)))
    );
}

#[test]
fn published_topologies_and_catalogs_load_without_normalizing_mixed_densities() {
    for (name, nodes, edges) in [
        ("GasLib-11", 11, 11),
        ("GasLib-24", 24, 25),
        ("GasLib-40", 40, 45),
        ("GasLib-135", 135, 170),
        ("GasLib-582", 582, 609),
        ("GasLib-4197", 4197, 4466),
    ] {
        let instance = dataset(name);
        assert_eq!(instance.network.nodes.len(), nodes, "{name}");
        assert_eq!(instance.network.elements.len(), edges, "{name}");
        assert!(!instance.network.gas_sources.is_empty(), "{name}");
        if name != "GasLib-4197" {
            instance
                .to_mass_flow_network(&gaslib::FlowDensities::default())
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }
}

/// Le convertisseur strict des enveloppes exige encore une densité pour chaque borne volumique.
#[test]
fn gaslib4197_needs_declared_outlet_densities() {
    let instance = dataset("GasLib-4197");
    let error = instance
        .to_mass_flow_network(&gaslib::FlowDensities::default())
        .unwrap_err();
    assert_eq!(error.field, "flowMin", "{error}");
    assert!(
        error.message.contains("reference density required"),
        "{error}"
    );
    let declared = gaslib::FlowDensities {
        common_kg_m3: Some(0.8),
        ..Default::default()
    };
    instance.to_mass_flow_network(&declared).unwrap();
}

/// Les 11 sources de GasLib-4197 publient des grandeurs globales sans composition molaire : elles
/// forment un jeu de pseudo-constituants que le transport de qualité sait mélanger, de sorte que
/// l'erreur « requires a composition » ne se produit plus (elle protégeait l'absence de gaz).
#[test]
fn gaslib4197_sources_form_a_global_gas_set_instead_of_requiring_a_composition() {
    let instance = dataset("GasLib-4197");
    assert!(instance.network.gas_sources.values().all(|g| g.mole_fractions.is_empty()));
    let gases: Vec<_> = instance
        .network
        .gas_sources
        .iter()
        .map(|(id, source)| {
            let gas = GlobalGas::from_source(source)
                .unwrap_or_else(|| panic!("{id}: grandeurs globales incomplètes"));
            (id.clone(), gas)
        })
        .collect();
    assert_eq!(gases.len(), 11);
    let lightest = gases.iter().map(|(_, g)| g.molar_mass_kg_mol).fold(f64::INFINITY, f64::min);
    let heaviest = gases.iter().map(|(_, g)| g.molar_mass_kg_mol).fold(0.0, f64::max);
    let set = GlobalGasSet::new(gases).unwrap();
    let mixture = set.mix_molar_flows(&[1.0; 11]).unwrap();
    assert!((lightest..=heaviest).contains(&mixture.molar_mass_kg_mol));
    assert!(mixture.gross_j_m3 > 0.0 && mixture.normal_density_kg_m3 > 0.0);
}

#[test]
fn nomination_requires_known_node_and_explicit_pressure_reference() {
    let instance = dataset("GasLib-11");
    let scn = gaslib::load_nomination(
        &workspace::data_dir().join("GasLib-11.scn"),
        &instance.network,
    )
    .unwrap();
    let densities = gaslib::FlowDensities::default();
    let error = scn
        .to_simulation_conditions(&instance.network, &densities, BTreeMap::new())
        .unwrap_err();
    assert_eq!(error.field, "pressure_pa_abs");
    let pressure = BTreeMap::from([("entry01".into(), Pressure::from_bar_abs(60.0).unwrap())]);
    let sim = scn
        .to_simulation_conditions(&instance.network, &densities, pressure)
        .unwrap();
    assert_eq!(sim.pressure_pa_abs.len(), 1);
    assert!(
        (sim.mass_injection_kg_s["exit01"].kg_per_second() + 100_000.0 * 0.785 / 3600.0).abs()
            < 1e-12
    );
    let other = workspace::data_dir().join("GasLib-24.scn");
    let error = gaslib::load_nomination(&other, &instance.network).unwrap_err();
    assert!(error.message.contains("unknown node"), "{error}");
    let matched = gaslib::load_nomination(&other, &dataset("GasLib-24").network).unwrap();
    assert_eq!(
        matched.pipes["L101"].soil_temperature_k.unwrap().kelvin(),
        311.0
    );
}

#[test]
fn mixed_source_nomination_can_preserve_a_normal_volume_exit() {
    let xml = r#"<network><nodes>
        <source id="a"><height unit="m" value="0"/><gasTemperature unit="K" value="290"/><normDensity unit="kg_per_m_cube" value="0.8"/></source>
        <source id="b"><height unit="m" value="0"/><gasTemperature unit="K" value="290"/><normDensity unit="kg_per_m_cube" value="0.9"/></source>
        <sink id="exit"><height unit="m" value="0"/></sink>
        </nodes><connections><shortPipe id="a-e" from="a" to="exit"/><shortPipe id="b-e" from="b" to="exit"/></connections></network>"#;
    let instance = gaslib::parse_network(xml, None).unwrap();
    let scn = gaslib::parse_nomination(
        r#"<boundaryValue><scenario id="mixed"><node id="exit" type="exit">
        <flow bound="both" unit="m_cube_per_s" value="2"/></node></scenario></boundaryValue>"#,
    )
    .unwrap();
    let unset = gaslib::FlowDensities::default();
    let error = scn.to_mass_flows(&instance.network, &unset).unwrap_err();
    assert_eq!(error.object, "exit");
    assert!(error.message.contains("reference density"));
    let anchors = BTreeMap::from([("a".into(), Pressure::from_bar_abs(30.0).unwrap())]);
    let conditions = scn
        .to_simulation_conditions(&instance.network, &unset, anchors.clone())
        .unwrap();
    let volume = conditions.normal_volume_flow["exit"];
    assert_eq!(volume.cubic_metres_per_second(), -2.0);
    assert_eq!(
        volume.reference(),
        gazflow_core::units::ReferenceConditions::default()
    );
    assert!(conditions.mass_injection_kg_s.is_empty());
    let explicit = gaslib::FlowDensities {
        by_id_kg_m3: BTreeMap::from([("exit".into(), 0.82)]),
        ..unset
    };
    let flows = scn.to_mass_flows(&instance.network, &explicit).unwrap();
    assert_eq!(flows["exit"].fixed_kg_s.unwrap().kg_per_second(), -1.64);
    let conditions = scn
        .to_simulation_conditions(&instance.network, &explicit, anchors)
        .unwrap();
    assert!(conditions.normal_volume_flow.is_empty());
    assert_eq!(conditions.mass_injection_kg_s["exit"].kg_per_second(), -1.64);
}

#[test]
fn schema_units_and_gauge_reference_are_explicit() {
    let xml = r#"<boundaryValue><scenario id="local"><node id="exit" type="exit">
        <pressure bound="lower" value="0"/>
        <pressure bound="upper" unit="bar" value="2"/>
        <contractPressureMin unit="Pa" value="98050"/>
        <flow bound="both" value="2"/>
        </node></scenario></boundaryValue>"#;
    let options = gaslib::ReadOptions {
        gauge_atmosphere: Pressure::from_pascals(98_000.0).unwrap(),
    };
    let scenario = gaslib::parse_nomination_with_options(xml, options).unwrap();
    let boundary = &scenario.boundaries["exit"];
    assert_eq!(
        boundary.pressure_bounds_pa_abs.min.unwrap().pascals(),
        98_000.0
    );
    assert_eq!(
        boundary.pressure_bounds_pa_abs.max.unwrap().pascals(),
        200_000.0
    );
    assert_eq!(
        boundary
            .contract_pressure_bounds_pa_abs
            .min
            .unwrap()
            .pascals(),
        98_050.0
    );
    assert_eq!(
        boundary.fixed_flow.unwrap().unit,
        gaslib::FlowUnit::CubicMetresPerSecond
    );
    let benchmark = gaslib::parse_nomination(xml).unwrap();
    assert_eq!(
        benchmark.boundaries["exit"]
            .pressure_bounds_pa_abs
            .min
            .unwrap()
            .pascals(),
        101_325.0
    );
}

#[test]
fn nomination_norm_density_overrides_only_its_declared_source() {
    let instance = dataset("GasLib-11");
    let xml = r#"<boundaryValue><scenario id="density"><node id="entry01" type="entry">
        <flow bound="both" unit="m_cube_per_s" value="2"/>
        <normDensity value="0.9"/>
        </node><node id="entry02" type="entry">
        <flow bound="both" unit="m_cube_per_s" value="2"/>
        </node></scenario></boundaryValue>"#;
    let scenario = gaslib::parse_nomination(xml).unwrap();
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(0.82),
        ..gaslib::FlowDensities::default()
    };
    let flows = scenario
        .to_mass_flows(&instance.network, &densities)
        .unwrap();
    assert_eq!(
        scenario.boundaries["entry01"]
            .gas
            .as_ref()
            .unwrap()
            .normal_density_kg_m3,
        Some(0.9)
    );
    assert_eq!(flows["entry01"].fixed_kg_s.unwrap().kg_per_second(), 1.8);
    assert_eq!(flows["entry02"].fixed_kg_s.unwrap().kg_per_second(), 1.57);
}

#[test]
fn published_small_network_scenarios_match_their_topologies() {
    for name in ["GasLib-11", "GasLib-24", "GasLib-40", "GasLib-135"] {
        let network = dataset(name).network;
        let file = workspace::data_dir().join(format!("{name}.scn"));
        let scn = gaslib::load_nomination(&file, &network)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(!scn.boundaries.is_empty(), "{name}");
    }
}

#[test]
fn validation_case_preserves_the_network_and_checks_supported_fields() {
    use gazflow_io::v2::validation_case;
    use serde_json::json;

    let mut case = json!({
        "schema": "validation-case/v1", "id": "pipe", "level": "V1", "kind": "steady",
        "input": {
            "network": {"nodes": [{"id": "a", "elevation_m": 0}, {"id": "b", "elevation_m": 0}],
                "edges": [{"id": "p", "from": "a", "to": "b", "kind": "pipe", "length_m": 1000, "diameter_m": 0.6, "roughness_m": 0.00005}]},
            "gas": {"eos": "ideal", "mole_fractions": {"methane": 1}},
            "closure": {"friction_law": "colebrook_white"},
            "boundary_conditions": {"pressure_pa_abs": {"a": 5e6}, "mass_injection_kg_s": {"b": -2}}
        },
        "comparisons": [{"path": "/pressure_pa_abs/b", "absolute_tolerance": 1e-8, "relative_tolerance": 1e-9}]
    });
    let (network, conditions) = validation_case::read_simulation(&case).unwrap();
    assert_eq!(conditions.pressure_pa_abs["a"].pascals(), 5e6);
    let boundary = case["input"]["boundary_conditions"].clone();
    let full = dataset("GasLib-582").network;
    validation_case::write_network(&mut case, &full).unwrap();
    assert_eq!(validation_case::read_network(&case).unwrap(), full);
    assert_eq!(case["input"]["boundary_conditions"], boundary);
    validation_case::write_network(&mut case, &network).unwrap();
    case["input"]["network"]["edges"][0]["extra_friction"] = json!(7);
    let error = validation_case::read_network(&case).unwrap_err();
    assert_eq!(error.field, "input.network.edges[0].extra_friction");
}

#[test]
fn local_regulator_setpoint_and_terminal_losses_survive_network_import() {
    // Gas.xsd controlValveType, choice of a fixed local pressureSet or differential bounds.
    let xml = r#"<network><nodes><innode id="up"><height unit="m" value="0"/></innode>
    <sink id="down"><height unit="m" value="0"/></sink></nodes><connections>
    <controlValve id="local" from="up" to="down"><pressureSet unit="barg" value="20"/>
    <pressureLossIn unit="bar" value="0.5"/><pressureLossOut unit="bar" value="0.3"/>
    </controlValve>
    </connections></network>"#;
    let network = gaslib::parse_network(xml, None).unwrap().network;
    let edge = serde_json::to_value(&network.elements[0]).unwrap();
    assert_eq!(edge["pressure_set_pa_abs"], 2_101_325.0);
    assert_eq!(edge["limits"]["internal_bypass_required"], true);
    assert_eq!(edge["limits"]["inlet_loss"]["pressure_loss_pa"], 50_000.0);
    assert_eq!(edge["limits"]["outlet_loss"]["pressure_loss_pa"], 30_000.0);
    assert!(edge.get("open_loss").is_none());
    let no_internal_bypass =
        xml.replace(r#"id="local""#, r#"id="local" internalBypassRequired="0""#);
    let explicit = gaslib::parse_network(&no_internal_bypass, None)
        .unwrap()
        .network;
    let edge = serde_json::to_value(&explicit.elements[0]).unwrap();
    assert_eq!(edge["limits"]["internal_bypass_required"], false);
    let incompatible = xml.replace(
        "</controlValve>",
        r#"<pressureDifferentialMax unit="bar" value="10"/></controlValve>"#,
    );
    assert_eq!(
        gaslib::parse_network(&incompatible, None)
            .unwrap_err()
            .field,
        "pressure_set_pa_abs"
    );
}

#[test]
fn mild_618_probability_is_metadata_and_never_rescales_the_nomination() {
    let xml = r#"<boundaryValue><scenario id="mild"><scenarioProbability value="0.023"/><node id="s" type="entry"><flow bound="both" value="10" unit="1000m_cube_per_hour"/></node></scenario></boundaryValue>"#;
    let scn = gaslib::parse_nomination(xml).unwrap();
    assert_eq!(scn.probability, Some(0.023));
    assert_eq!(scn.boundaries["s"].fixed_flow.unwrap().value, 10.);
    assert!(gaslib::parse_nomination(&xml.replace("0.023", "1.01")).is_err());
}

#[test]
fn full_gaslib4197_nomination_preserves_metadata_and_every_boundary() {
    let source = dataset("GasLib-4197");
    let nomination = gaslib::load_nomination(
        &workspace::data_dir().join("Nominations-4197-v1-20220119/nomination_hot_2476.scn"),
        &source.network,
    )
    .unwrap();
    assert_eq!(nomination.boundaries.len(), 1020);
    assert_eq!(nomination.scenario_temperature_k.unwrap().kelvin(), 298.15);
    assert_eq!(nomination.ambient_temperature_k.unwrap().kelvin(), 298.15);
    assert_eq!(nomination.soil_temperature_k.unwrap().kelvin(), 293.15);
    assert_eq!(nomination.contract_date.as_deref(), Some("2015-10-02"));
    assert!(nomination.boundaries.values().all(|boundary| {
        boundary
            .pressure_bounds_pa_abs
            .min
            .zip(boundary.pressure_bounds_pa_abs.max)
            .is_none_or(|(low, high)| low != high)
    }));
    // Choose a published pressure bound explicitly for this import test. The nomination
    // itself does not fix that pressure and this is not a hydraulic feasibility case.
    let (anchor, pressure) = source
        .network
        .nodes
        .iter()
        .filter(|node| node.kind == gazflow_core::network::NodeKind::Entry)
        .find_map(|node| node.pressure_bounds_pa_abs.max.map(|p| (node.id.clone(), p)))
        .unwrap();
    let boundary = nomination
        .to_simulation_conditions(
            &source.network,
            &gaslib::FlowDensities::default(),
            BTreeMap::from([(anchor, pressure)]),
        )
        .unwrap();
    assert_eq!(boundary.mass_injection_kg_s.len(), 11);
    assert_eq!(boundary.normal_volume_flow.len(), 1009);
    assert_eq!(
        boundary
            .normal_volume_flow
            .values()
            .filter(|flow| flow.cubic_metres_per_second() > 0.0)
            .count(),
        32
    );
    assert!(
        source
            .network
            .gas_sources
            .values()
            .all(|gas| gas.mole_fractions.is_empty())
    );
}
