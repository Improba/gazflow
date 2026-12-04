use gazflow_core::network::{Element, Network};
use gazflow_io::v2::gaslib::{FlowDensities, parse_nomination};
use serde_json::json;

#[test]
fn study_intersects_limits_and_converts_signed_rates_without_mutating_the_import() {
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,
            "roughness_m":1e-5,"pressure_max_pa_abs":6e6}]
    })).unwrap();
    let xml = r#"<boundaryValue><scenario id="contract">
        <node id="s" type="entry"><flow bound="both" unit="m_cube_per_s" value="10"/></node>
        <node id="d" type="exit">
        <flow bound="both" unit="1000m_cube_per_hour" value="36"/>
        <pressure bound="lower" unit="bar" value="30"/>
        <contractPressureMin unit="bar" value="32"/>
        <contractPressureMax unit="bar" value="54"/></node>
        <pipe id="p"><physicalPressureMax unit="bar" value="58"/>
        <contractPressureMax unit="bar" value="55"/></pipe>
        </scenario></boundaryValue>"#;
    let densities = FlowDensities {
        common_kg_m3: Some(0.8),
        ..Default::default()
    };
    let scn = parse_nomination(xml).unwrap();
    let (copy, study) = scn.to_nova_study(&network, &densities, "s").unwrap();
    let exit = &study.boundaries["d"];
    assert_eq!(exit.injection_kg_s.min.unwrap().kg_per_second(), -8.0);
    assert_eq!(exit.pressure_pa_abs.min.unwrap().pascals(), 3.2e6);
    assert_eq!(exit.pressure_pa_abs.max.unwrap().pascals(), 5.4e6);
    let max = |net: &Network| match &net.elements[0] {
        Element::Pipe {
            pressure_max_pa_abs,
            ..
        } => pressure_max_pa_abs.unwrap().pascals(),
        _ => unreachable!(),
    };
    assert_eq!((max(&network), max(&copy)), (6e6, 5.5e6));
    assert!(scn.to_nova_study(&network, &densities, "missing").is_err());
    let conflicting = parse_nomination(&xml.replace("value=\"30\"", "value=\"55\"")).unwrap();
    assert_eq!(
        conflicting
            .to_nova_study(&network, &densities, "s")
            .unwrap_err()
            .field,
        "pressure"
    );
}
