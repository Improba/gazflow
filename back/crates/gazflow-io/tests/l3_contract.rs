//! Sentinelles du contrat d'import v2 contre les écarts du moteur historique.

use std::{collections::BTreeMap, fs};

use gazflow_core::{
    network::{CompressorKind, Element, Resistance},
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
fn two_distinct_source_densities_require_explicit_exit_density() {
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
    let explicit = gaslib::FlowDensities {
        by_id_kg_m3: BTreeMap::from([("exit".into(), 0.82)]),
        ..unset
    };
    let flows = scn.to_mass_flows(&instance.network, &explicit).unwrap();
    assert_eq!(flows["exit"].fixed_kg_s.unwrap().kg_per_second(), -1.64);
}
