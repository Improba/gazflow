use std::{collections::BTreeMap, fs};

use gazflow_core::{
    network::{
        Element, Network, RegulationControl, SimulationConditions, StationBypassDirection,
        StationControl, regulation::ServiceControl,
    },
    nova::enumerate::Switch,
};
use gazflow_io::{
    v2::gaslib::{
        FlowDensities, load_network, parse_nomination,
        decisions::{published_decision_ids, study_alternatives},
    },
    workspace,
};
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

fn network(name: &str) -> Network {
    let data = workspace::data_dir();
    load_network(
        &data.join(format!("{name}.net")),
        Some(&data.join(format!("{name}.cs"))),
    )
    .unwrap_or_else(|why| panic!("published {name} corpus is required: {why}"))
    .network
}

fn study_582(network: &Network) -> SimulationConditions {
    let docs = workspace::docs_dir().join("science/validation/nominations");
    let read = |file| -> serde_json::Value {
        serde_json::from_slice(&fs::read(docs.join(file)).unwrap()).unwrap()
    };
    let mut defaults: SimulationConditions =
        serde_json::from_value(read("gaslib582-commands.json")["conditions"].clone()).unwrap();
    let pressure = serde_json::from_value(read("gaslib582.json")["regulator_pressure_pa_abs"].clone())
        .unwrap();
    for element in &network.elements {
        if let Element::Regulator { link, .. } = element {
            defaults.regulation.insert(
                link.id.clone(),
                RegulationControl::InService(ServiceControl {
                    pressure_setpoint_pa_abs: Some(pressure),
                    ..ServiceControl::default()
                }),
            );
        }
    }
    defaults
}

#[test]
fn published_582_groups_keep_their_ids_and_exact_switches_before_equipment_variants() {
    let network = network("GasLib-582");
    let defaults = study_582(&network);
    let cdf = fs::read_to_string(workspace::data_dir().join("GasLib-582-v2-20211129.cdf")).unwrap();
    let priority = BTreeMap::from([("dG_1".into(), vec!["d4".into()])]);
    let published = published_decision_ids(&cdf, &priority).unwrap();
    assert_eq!(published.len(), 2);
    assert_eq!(published["dG_1"], ["d4", "d1", "d2", "d3"]);
    assert_eq!(published["dG_2"].len(), 19);
    assert_eq!(published.values().map(Vec::len).product::<usize>(), 76);

    let groups = study_alternatives(&network, &cdf, &defaults, &priority).unwrap();
    assert_eq!(groups["dG_1"].len(), 4);
    assert_eq!(groups["dG_2"].len(), 97);
    for (group, ids) in &published {
        let actual: Vec<_> = groups[group].iter().take(ids.len()).map(|a| &a.id).collect();
        assert_eq!(actual, ids.iter().collect::<Vec<_>>());
    }

    let valves = ["valve_11", "valve_10", "valve_26", "valve_9", "valve_7"];
    let manual = [
        ("d1", false, [false, false, false, false, true]),
        ("d2", true, [true, true, false, false, false]),
        ("d3", false, [false, true, false, true, false]),
        ("d4", true, [false, false, true, true, false]),
    ];
    for (id, station_open, states) in manual {
        let expected_station = if station_open {
            defaults.stations["compressorStation_4"].clone()
        } else {
            StationControl::Stopped
        };
        let mut expected = BTreeMap::from([(
            "compressorStation_4".to_owned(),
            Switch::Station { command: expected_station, bypass_direction: None },
        )]);
        expected.extend(
            valves.into_iter().zip(states).map(|(id, open)| (id.into(), Switch::Valve { open })),
        );
        let actual = groups["dG_1"].iter().find(|a| a.id == id).unwrap();
        assert_eq!(actual.switches, expected, "{id}");
    }

    let d1_2 = groups["dG_2"].iter().find(|a| a.id == "d1_2").unwrap();
    assert_eq!(
        d1_2.switches["controlValve_1"],
        Switch::Regulator(RegulationControl::ForcedClosed)
    );
    assert_eq!(
        d1_2.switches["controlValve_2"],
        Switch::Regulator(defaults.regulation["controlValve_2"])
    );
    assert_eq!(
        groups["@equipment:controlValve_3"]
            .iter()
            .map(|a| a.switches["controlValve_3"].clone())
            .collect::<Vec<_>>(),
        [
            Switch::Regulator(defaults.regulation["controlValve_3"]),
            Switch::Regulator(RegulationControl::ForcedBypass)
        ]
    );
    assert_eq!(
        groups["@equipment:compressorStation_5"]
            .iter()
            .map(|a| a.id.as_str())
            .collect::<Vec<_>>(),
        ["config_2", "config_1", "config_3", "bypass"]
    );
    let variant = groups["dG_2"]
        .iter()
        .find(|a| a.id == "d2_2_1:compressorStation_1=config_2")
        .unwrap();
    assert!(matches!(
        &variant.switches["compressorStation_1"],
        Switch::Station {
            command: StationControl::InService(service),
            bypass_direction: None,
        } if service.configuration_id == "config_2"
    ));
}

#[test]
fn explicit_station_config_refines_an_active_choice_and_requires_declared_service() {
    let network = network("GasLib-582");
    let defaults = study_582(&network);
    let cdf = r#"<combinedDecisions><decisionGroup id="station">
        <decision id="runs"><compressorStation id="compressorStation_1"
          value="1" mode="active" config="config_2" flowDirection="1"/></decision>
        </decisionGroup></combinedDecisions>"#;
    let priorities = BTreeMap::new();
    let groups = study_alternatives(&network, cdf, &defaults, &priorities).unwrap();
    assert_eq!(groups["station"].len(), 1);
    assert_eq!(groups["station"][0].id, "runs");
    assert!(matches!(
        &groups["station"][0].switches["compressorStation_1"],
        Switch::Station {
            command: StationControl::InService(service),
            bypass_direction: None,
        } if service.configuration_id == "config_2"
    ));
    let unknown = study_alternatives(
        &network, &cdf.replace("config_2", "absent"), &defaults, &priorities,
    )
    .unwrap_err();
    assert_eq!(unknown.field, "config");
    assert!(study_alternatives(&network, cdf, &SimulationConditions::default(), &priorities).is_err());
    let unavailable = cdf.replace("mode=\"active\" config=\"config_2\"", "mode=\"bypass\"");
    let error = study_alternatives(&network, &unavailable, &defaults, &priorities).unwrap_err();
    assert!(error.message.contains("available internal bypass"));
    let conditional = cdf.replace("<decision id=\"runs\">", "<validity/><decision id=\"runs\">");
    let error = study_alternatives(&network, &conditional, &defaults, &priorities).unwrap_err();
    assert_eq!(error.field, "validity");
    let wrong_kind = cdf.replace("compressorStation id=", "controlValve id=")
        .replace(" config=\"config_2\"", "");
    let error = study_alternatives(&network, &wrong_kind, &defaults, &priorities).unwrap_err();
    assert_eq!(error.field, "kind");
}

#[test]
fn published_4197_bypass_direction_becomes_a_directed_regulator_command() {
    let network = network("GasLib-4197");
    let cdf = fs::read_to_string(workspace::data_dir().join("GasLib-4197-v1-20211129.cdf")).unwrap();
    let (_, decision) = cdf.split_once("<decision id=\"dG_19_d_1\">").unwrap();
    let (decision, _) = decision.split_once("</decision>").unwrap();
    // Isolate the two published switches from unrelated service commands in the same decision.
    let bypasses: Vec<_> = decision
        .lines()
        .filter(|line| line.contains("id=\"controlValve_44\"") || line.contains("id=\"controlValve_45\""))
        .collect();
    assert_eq!(bypasses.len(), 2);
    let fixture = format!(
        "<combinedDecisions><decisionGroup id=\"dG_19\"><decision id=\"dG_19_d_1\">{}</decision></decisionGroup></combinedDecisions>",
        bypasses.join("\n")
    );
    let groups = study_alternatives(
        &network, &fixture, &SimulationConditions::default(), &BTreeMap::new(),
    )
    .unwrap();
    let alternative = &groups["dG_19"][0];
    assert_eq!(alternative.id, "dG_19_d_1");
    for id in ["controlValve_44", "controlValve_45"] {
        assert_eq!(
            alternative.switches[id],
            Switch::Regulator(RegulationControl::DirectedBypass {
                direction: StationBypassDirection::Forward,
            })
        );
    }
    // The .net permits bypass here. An omitted CDF mode can use it without a made-up service command.
    let unspecified = fixture.replace(" mode=\"bypass\"", "");
    let groups = study_alternatives(
        &network, &unspecified, &SimulationConditions::default(), &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(groups["dG_19"][0].switches, alternative.switches);
}
