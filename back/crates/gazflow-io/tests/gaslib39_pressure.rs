//! Diagnostic d'import de la version GasLib-39-v1-20231119.
//!
//! Depuis la racine du dépôt, après installation du corpus externe via
//! `./scripts/fetch_test_corpus.sh`.
//!
//! `docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure -- --ignored --nocapture`

use std::{fs, path::Path};

use gazflow_core::{network::Element, result::Fingerprint, units::Pressure};
use gazflow_io::{
    v2::{ImportError, gaslib},
    workspace,
};
use serde::Deserialize;

const PRESSURE_ATMOSPHERE_PA: f64 = 101_325.0;
const EXPECTED_IDS: [&str; 6] = ["CS_NW", "CS_SE", "CV_E", "CV_NE_1", "CV_NE_2", "CV_W"];

#[test]
fn absolute_state_pressure_must_be_strictly_positive() {
    let atmosphere = Pressure::from_pascals(PRESSURE_ATMOSPHERE_PA).unwrap();
    assert!(Pressure::from_pascals(0.0).is_err());
    assert!(Pressure::from_bar_abs(0.0).is_err());
    assert_eq!(Pressure::from_bar_abs(1.0).unwrap().pascals(), 100_000.0);
    assert_eq!(
        Pressure::from_bar_gauge(0.0, atmosphere).unwrap().pascals(),
        PRESSURE_ATMOSPHERE_PA
    );
}

fn regulator_network(inlet_bound: &str) -> String {
    format!(
        r#"<network>
  <nodes>
    <innode id="a"><height value="0"/></innode>
    <innode id="b"><height value="0"/></innode>
  </nodes>
  <connections>
    <controlValve id="regulator" from="a" to="b">
      {inlet_bound}
    </controlValve>
  </connections>
</network>"#
    )
}

fn assert_zero_bar_error(error: &ImportError, object: &str) {
    assert_eq!(error.object, object, "{error}");
    assert_eq!(error.field, "pressureInMin", "{error}");
    assert_eq!(error.message, "Pressure: invalid SI value 0");
}

#[test]
fn inlet_bound_preserves_bar_barg_and_absence() {
    let zero_bar = regulator_network(r#"<pressureInMin value="0.0" unit="bar"/>"#);
    let error = gaslib::parse_network(&zero_bar, None).unwrap_err();
    assert_zero_bar_error(&error, "regulator");

    for (bound, expected_pa) in [
        ("", None),
        (
            r#"<pressureInMin value="1.0" unit="bar"/>"#,
            Some(100_000.0),
        ),
        (
            r#"<pressureInMin value="0.0" unit="barg"/>"#,
            Some(PRESSURE_ATMOSPHERE_PA),
        ),
    ] {
        let parsed = gaslib::parse_network(&regulator_network(bound), None).unwrap();
        let [Element::Regulator { limits, .. }] = parsed.network.elements.as_slice() else {
            panic!("expected a single regulator");
        };
        assert_eq!(
            limits.inlet_min_pressure_pa_abs.map(Pressure::pascals),
            expected_pa,
            "{bound}"
        );
    }
}

#[derive(Deserialize)]
struct RawNetwork {
    connections: RawConnections,
}

#[derive(Deserialize)]
struct RawConnections {
    #[serde(rename = "controlValve")]
    control_valves: Vec<RawDevice>,
    #[serde(rename = "compressorStation")]
    compressor_stations: Vec<RawDevice>,
}

#[derive(Deserialize)]
struct RawDevice {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "pressureInMin")]
    pressure_in_min: Option<RawPressure>,
    #[serde(rename = "pressureOutMax")]
    pressure_out_max: Option<RawPressure>,
}

#[derive(Deserialize)]
struct RawPressure {
    #[serde(rename = "@value")]
    value: f64,
    #[serde(rename = "@unit")]
    unit: Option<String>,
}

#[derive(Deserialize)]
struct RawNomination {
    scenario: ScenarioId,
}

#[derive(Deserialize)]
struct ScenarioId {
    #[serde(rename = "@id")]
    id: String,
}

fn corpus_xml<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    let xml = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!(
            "required GasLib-39 fixture {}: {error}. Run ./scripts/fetch_test_corpus.sh",
            path.display()
        )
    });
    quick_xml::de::from_str(&xml).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
#[ignore = "requires the external GasLib-39-v1-20231119 corpus"]
fn gaslib39_nominations_fail_on_shared_network_pressure_bound() {
    let corpus = workspace::docs_dir().join("testing/corpus/external/gaslib-39");
    let stem = "GasLib-39-v1-20231119";
    let net = corpus.join(format!("{stem}.net"));
    let cs = corpus.join(format!("{stem}.cs"));

    // Inventorier les bornes d'entrée et de sortie sans convertir les unités.
    let raw: RawNetwork = corpus_xml(&net);
    let mut zero_bounds = Vec::new();
    for device in raw
        .connections
        .control_valves
        .iter()
        .chain(&raw.connections.compressor_stations)
    {
        for (field, bound) in [
            ("pressureInMin", &device.pressure_in_min),
            ("pressureOutMax", &device.pressure_out_max),
        ] {
            if let Some(bound) = bound
                && bound.value == 0.0
            {
                zero_bounds.push((device.id.as_str(), field, bound.unit.as_deref()));
            }
        }
    }
    zero_bounds.sort_unstable();
    assert_eq!(
        zero_bounds,
        EXPECTED_IDS.map(|id| (id, "pressureInMin", Some("bar")))
    );
    for (id, field, unit) in zero_bounds {
        eprintln!("{id}.{field} = 0 {}", unit.unwrap());
    }

    for index in 1..=10 {
        let scn = corpus.join(format!("{stem}_{index:02}.scn"));
        // load_case échoue à la lecture du .net. Vérifier séparément le fichier et
        // l'identifiant de chaque nomination pour exiger les dix entrées du corpus.
        let raw: RawNomination = corpus_xml(&scn);
        assert_eq!(raw.scenario.id, format!("GasLib_39_scenario_{index:02}"));
        let error = gaslib::load_case(&net, Some(&cs), &scn)
            .expect_err("the shared topology must fail before reading the nomination");
        eprintln!("{}: {error}", raw.scenario.id);
        assert_zero_bar_error(&error, "CV_E");
    }
}

fn review(net: &str, ids: &[&str]) -> gaslib::InletPressureReview {
    gaslib::InletPressureReview {
        schema_version: gaslib::ReviewVersion::V1,
        net_sha256: Fingerprint::from_bytes(net.as_bytes()),
        atmosphere_pa_abs: gaslib::ReadOptions::benchmark().gauge_atmosphere,
        decisions: ids
            .iter()
            .map(|id| gaslib::InletPressureDecision {
                object: (*id).into(),
                source: "Hypothèse explicite de recette selon Gas.xsd".into(),
                interpretation: gaslib::InletPressureInterpretation::ZeroGauge,
            })
            .collect(),
    }
}

#[test]
fn reviewed_zero_preserves_a_positive_bound_and_requires_exact_sources() {
    let net = regulator_network(r#"<pressureInMin value="0.0" unit="bar"/>"#);
    let options = gaslib::ReadOptions::benchmark();
    let mut review = review(&net, &["regulator"]);
    let (network, audit) =
        gaslib::parse_network_with_pressure_review(&net, None, options, &review).unwrap();
    let [Element::Regulator { limits, .. }] = network.network.elements.as_slice() else {
        panic!("expected a single regulator");
    };
    assert_eq!(
        limits.inlet_min_pressure_pa_abs,
        Some(options.gauge_atmosphere)
    );
    assert_eq!(audit[0].original_value, "0.0");
    assert_eq!(audit[0].original_unit, "bar");
    assert_eq!(audit[0].minimum_pa_abs.pascals(), PRESSURE_ATMOSPHERE_PA);
    assert_eq!(audit[0].decision.source, review.decisions[0].source);
    let tampered = format!("{net}\n");
    assert!(gaslib::parse_network_with_pressure_review(&tampered, None, options, &review).is_err());
    let changed = gaslib::ReadOptions {
        gauge_atmosphere: Pressure::from_pascals(95_000.0).unwrap(),
    };
    assert!(gaslib::parse_network_with_pressure_review(&net, None, changed, &review).is_err());

    review.decisions[0].interpretation = gaslib::InletPressureInterpretation::CorrectedAbsolute {
        minimum_pa_abs: Pressure::from_pascals(125_000.0).unwrap(),
    };
    let (_, applied) =
        gaslib::parse_network_with_pressure_review(&net, None, options, &review).unwrap();
    assert_eq!(applied[0].minimum_pa_abs.pascals(), 125_000.0);
    review.decisions[0].interpretation = gaslib::InletPressureInterpretation::CorrectedAbsolute {
        minimum_pa_abs: Pressure::from_pascals(95_000.0).unwrap(),
    };
    assert!(gaslib::parse_network_with_pressure_review(&net, None, options, &review).is_err());
    review.decisions.push(review.decisions[0].clone());
    assert!(
        gaslib::parse_network_with_pressure_review(&net, None, options, &review)
            .unwrap_err()
            .message
            .contains("double")
    );
    review.decisions.clear();
    assert!(
        gaslib::parse_network_with_pressure_review(&net, None, options, &review)
            .unwrap_err()
            .message
            .contains("requise")
    );
}

#[test]
#[ignore = "requires the external GasLib-39-v1-20231119 corpus"]
fn gaslib39_imports_ten_nominations_under_explicit_benchmark_review() {
    let corpus = workspace::docs_dir().join("testing/corpus/external/gaslib-39");
    let stem = "GasLib-39-v1-20231119";
    let net = fs::read_to_string(corpus.join(format!("{stem}.net"))).unwrap();
    let cs = fs::read_to_string(corpus.join(format!("{stem}.cs"))).unwrap();
    let options = gaslib::ReadOptions::benchmark();
    let review = review(&net, &EXPECTED_IDS);
    let (typed, reviewed) =
        gaslib::parse_network_with_pressure_review(&net, Some(&cs), options, &review).unwrap();
    assert_eq!(typed.network.nodes.len(), 39);
    assert_eq!(typed.network.elements.len(), 41);
    assert_eq!(reviewed.len(), 6);
    assert!(
        reviewed
            .iter()
            .all(|row| row.minimum_pa_abs.pascals() == PRESSURE_ATMOSPHERE_PA)
    );
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(0.8),
        ..Default::default()
    };
    let network = typed.to_mass_flow_network(&densities).unwrap();
    for index in 1..=10 {
        let scn = corpus.join(format!("{stem}_{index:02}.scn"));
        let nomination = gaslib::load_nomination_with_options(&scn, &network, options).unwrap();
        assert_eq!(nomination.id, format!("GasLib_39_scenario_{index:02}"));
        assert_eq!(
            nomination
                .to_mass_flows(&network, &densities)
                .unwrap()
                .len(),
            7
        );
    }
    assert_zero_bar_error(&gaslib::parse_network(&net, Some(&cs)).unwrap_err(), "CV_E");
}
