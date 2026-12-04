use std::path::Path;

use anyhow::{Context, Result};
use quick_xml::de::from_str;
use serde::Deserialize;

use crate::compressor::{load_compressor_catalog, ratios_from_catalog};
use crate::graph::{
    ConnectionKind, EquipmentSpec, GasNetwork, RawNetwork, RawNode, RawNodeRole, RawPipe,
};

// ---------------------------------------------------------------------------
// Structures XML miroir du schéma GasLib (.net)
//
// GasLib utilise des namespaces XML (ex: <framework:nodes>). quick-xml avec
// serde traite `prefix:local` comme un nom d'élément opaque. On définit
// donc deux variantes pour chaque conteneur (avec et sans préfixe) afin
// de supporter à la fois le format GasLib réel et les tests simplifiés.
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename = "network")]
struct XmlNetwork {
    #[serde(alias = "framework:nodes", alias = "nodes")]
    nodes: XmlNodes,
    #[serde(alias = "framework:connections", alias = "connections")]
    connections: XmlConnections,
}

#[derive(Debug, Deserialize)]
struct XmlNodes {
    #[serde(rename = "$value", default)]
    entries: Vec<XmlNodeEntry>,
}

#[derive(Debug, Deserialize)]
enum XmlNodeEntry {
    #[serde(rename = "source")]
    Source(XmlNode),
    #[serde(rename = "sink")]
    Sink(XmlNode),
    #[serde(rename = "innode")]
    Innode(XmlNode),
    #[serde(rename = "node")]
    Node(XmlNode),
}

impl XmlNodeEntry {
    fn inner(&self) -> &XmlNode {
        match self {
            Self::Source(n) | Self::Sink(n) | Self::Innode(n) | Self::Node(n) => n,
        }
    }

    fn is_sink(&self) -> bool {
        matches!(self, Self::Sink(_))
    }
}

/// Un nœud du réseau.  Peut être <node>, <source>, <sink> ou <innode> dans GasLib.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XmlNode {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@x")]
    x: f64,
    #[serde(rename = "@y")]
    y: f64,
    #[serde(rename = "@geoWGS84Long", default)]
    lon: Option<f64>,
    #[serde(rename = "@geoWGS84Lat", default)]
    lat: Option<f64>,
    #[serde(rename = "@height", default)]
    height_attr: Option<f64>,
    #[serde(rename = "height", default)]
    height: Option<XmlValue>,
    #[serde(default)]
    pressure: Option<XmlBound>,
    #[serde(rename = "pressureMin", default)]
    pressure_min: Option<XmlValue>,
    #[serde(rename = "pressureMax", default)]
    pressure_max: Option<XmlValue>,
    #[serde(rename = "flowMin", default)]
    flow_min: Option<XmlValue>,
    #[serde(rename = "flowMax", default)]
    flow_max: Option<XmlValue>,
}

#[derive(Debug, Deserialize)]
struct XmlBound {
    #[serde(rename = "@lower", default)]
    lower: Option<f64>,
    #[serde(rename = "@upper", default)]
    upper: Option<f64>,
    #[serde(rename = "@value", default)]
    value: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct XmlValue {
    #[serde(rename = "@value")]
    value: f64,
    #[serde(rename = "@unit", default)]
    unit: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XmlConnections {
    #[serde(rename = "$value", default)]
    entries: Vec<XmlConnection>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XmlConnectionRaw {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@from")]
    from: String,
    #[serde(rename = "@to")]
    to: String,
    #[serde(rename = "@length", default)]
    length_km_attr: Option<f64>,
    #[serde(rename = "@diameter", default)]
    diameter_mm_attr: Option<f64>,
    #[serde(rename = "@roughness", default)]
    roughness_mm_attr: Option<f64>,
    #[serde(rename = "length", default)]
    length: Option<XmlValue>,
    #[serde(rename = "diameter", default)]
    diameter: Option<XmlValue>,
    #[serde(rename = "roughness", default)]
    roughness: Option<XmlValue>,
    #[serde(rename = "flowMin", default)]
    flow_min: Option<XmlValue>,
    #[serde(rename = "flowMax", default)]
    flow_max: Option<XmlValue>,
    #[serde(rename = "@dragFactor", default)]
    drag_factor_attr: Option<f64>,
    #[serde(rename = "dragFactor", default)]
    drag_factor: Option<XmlValue>,
    #[serde(rename = "@internalBypassRequired", default)]
    internal_bypass_required_attr: Option<u8>,
    #[serde(rename = "pressureInMin", default)]
    pressure_in_min: Option<XmlValue>,
    #[serde(rename = "pressureOutMax", default)]
    pressure_out_max: Option<XmlValue>,
    #[serde(rename = "pressureLossIn", default)]
    pressure_loss_in: Option<XmlValue>,
    #[serde(rename = "pressureLossOut", default)]
    pressure_loss_out: Option<XmlValue>,
}

#[derive(Debug, Deserialize)]
enum XmlConnection {
    #[serde(rename = "pipe")]
    Pipe(XmlConnectionRaw),
    #[serde(rename = "valve")]
    Valve(XmlConnectionRaw),
    #[serde(rename = "shortPipe")]
    ShortPipe(XmlConnectionRaw),
    #[serde(rename = "resistor")]
    Resistor(XmlConnectionRaw),
    #[serde(rename = "controlValve")]
    ControlValve(XmlConnectionRaw),
    #[serde(rename = "compressorStation")]
    CompressorStation(XmlConnectionRaw),
}

impl XmlConnection {
    fn raw(&self) -> &XmlConnectionRaw {
        match self {
            Self::Pipe(raw)
            | Self::Valve(raw)
            | Self::ShortPipe(raw)
            | Self::Resistor(raw)
            | Self::ControlValve(raw)
            | Self::CompressorStation(raw) => raw,
        }
    }

    fn kind(&self) -> ConnectionKind {
        match self {
            Self::Pipe(_) => ConnectionKind::Pipe,
            Self::Valve(_) => ConnectionKind::Valve,
            Self::ShortPipe(_) => ConnectionKind::ShortPipe,
            Self::Resistor(_) => ConnectionKind::Resistor,
            // MVP: les controlValve GasLib sont traitées comme liaisons quasi-passantes
            // (évite de couper le réseau sur des états partiels de contrôle).
            Self::ControlValve(_) => ConnectionKind::ControlValve,
            Self::CompressorStation(_) => ConnectionKind::CompressorStation,
        }
    }
}

fn connection_defaults(kind: ConnectionKind) -> (f64, f64, f64) {
    match kind {
        ConnectionKind::Pipe => (1.0, 500.0, 0.012),
        // MVP: valve/shortPipe/compressor sont traités comme des liaisons quasi-passantes.
        ConnectionKind::Valve
        | ConnectionKind::ShortPipe
        | ConnectionKind::CompressorStation
        | ConnectionKind::Resistor
        | ConnectionKind::PressureRegulator
        | ConnectionKind::ControlValve
        | ConnectionKind::DeliveryStation => (0.001, 1000.0, 0.012),
    }
}

fn parse_length_km(value: &XmlValue) -> f64 {
    match value.unit.as_deref() {
        Some("km") | None => value.value,
        Some("m") => value.value / 1000.0,
        _ => value.value,
    }
}

fn parse_diameter_mm(value: &XmlValue) -> f64 {
    match value.unit.as_deref() {
        Some("mm") | None => value.value,
        Some("m") => value.value * 1000.0,
        _ => value.value,
    }
}

fn parse_roughness_mm(value: &XmlValue) -> f64 {
    match value.unit.as_deref() {
        Some("mm") | None => value.value,
        Some("m") => value.value * 1000.0,
        _ => value.value,
    }
}

fn convert_flow_to_m3s(value: &XmlValue) -> f64 {
    let raw = value.value;
    match value.unit.as_deref() {
        Some("1000m_cube_per_hour") => raw * 1000.0 / 3600.0,
        Some("m_cube_per_hour") => raw / 3600.0,
        Some("m_cube_per_second") | None => raw,
        _ => raw,
    }
}

fn valve_is_open(kind: ConnectionKind, raw: &XmlConnectionRaw) -> bool {
    // Transport GasLib : ouvert par défaut ; le `.cdf` et le scénario ferment explicitement.
    // Cas particulier : une valve avec `flowMin = flowMax = 0` bloque tout débit -> fermée.
    if matches!(
        kind,
        ConnectionKind::Valve | ConnectionKind::ControlValve
    ) {
        if let (Some(fmin), Some(fmax)) = (raw.flow_min.as_ref(), raw.flow_max.as_ref()) {
            if fmin.value == 0.0 && fmax.value == 0.0 {
                return false;
            }
        }
    }
    true
}

fn compressor_ratio_from_pressure_bounds(raw: &XmlConnectionRaw) -> Option<f64> {
    let p_in = raw.pressure_in_min.as_ref()?.value;
    let p_out = raw.pressure_out_max.as_ref()?.value;
    if p_in > 0.0 && p_out > p_in {
        Some((p_out / p_in).clamp(1.0, 5.0))
    } else {
        None
    }
}

/// Ratio d'exploitation (carte `.cs`) vs plafond pression `.net` (équipement).
#[derive(Debug, Clone, Copy, PartialEq)]
struct CompressorRatioSemantics {
    operating: f64,
    pressure_cap: Option<f64>,
}

fn compressor_ratio_semantics(
    net_ratio: Option<f64>,
    cs_ratio: Option<f64>,
) -> CompressorRatioSemantics {
    let operating = cs_ratio.unwrap_or(1.08).clamp(1.0, 5.0);
    let pressure_cap = net_ratio.map(|bound| bound.clamp(operating, 5.0));
    CompressorRatioSemantics {
        operating,
        pressure_cap,
    }
}

fn internal_bypass_required(raw: &XmlConnectionRaw) -> bool {
    raw.internal_bypass_required_attr.is_some_and(|v| v != 0)
}

// ---------------------------------------------------------------------------
// Chargement
// ---------------------------------------------------------------------------

/// Charge un fichier réseau GasLib (.net) en modèle intermédiaire.
pub fn load_network_raw<P: AsRef<Path>>(path: P) -> Result<RawNetwork> {
    let path_ref = path.as_ref();
    let xml =
        std::fs::read_to_string(path_ref).with_context(|| format!("lecture de {path_ref:?}"))?;

    let raw_xml: XmlNetwork = from_str(&xml).with_context(|| "parsing XML GasLib")?;
    let cs_path = path_ref.with_extension("cs");
    let compressor_catalog = if cs_path.exists() {
        match load_compressor_catalog(&cs_path) {
            Ok(catalog) => Some(catalog),
            Err(err) => {
                tracing::warn!(
                    "unable to load compressor station file {:?}: {err:#}",
                    cs_path
                );
                None
            }
        }
    } else {
        None
    };
    let compressor_ratios = compressor_catalog
        .as_ref()
        .map(ratios_from_catalog)
        .unwrap_or_default();

    let mut nodes = Vec::new();
    for entry in &raw_xml.nodes.entries {
        let node = entry.inner();
        let role = match entry {
            XmlNodeEntry::Source(_) => RawNodeRole::Source,
            XmlNodeEntry::Sink(_) => RawNodeRole::Sink,
            XmlNodeEntry::Innode(_) => RawNodeRole::Innode,
            XmlNodeEntry::Node(_) => RawNodeRole::Innode,
        };
        let pressure_lower_bar = node
            .pressure
            .as_ref()
            .and_then(|p| p.lower)
            .or_else(|| node.pressure_min.as_ref().map(|v| v.value));
        let pressure_upper_bar = node
            .pressure
            .as_ref()
            .and_then(|p| p.upper)
            .or_else(|| node.pressure_max.as_ref().map(|v| v.value));
        let (flow_min_m3s, flow_max_m3s) = if entry.is_sink() {
            (
                node.flow_max.as_ref().map(|v| -convert_flow_to_m3s(v)),
                node.flow_min.as_ref().map(|v| -convert_flow_to_m3s(v)),
            )
        } else {
            (
                node.flow_min.as_ref().map(convert_flow_to_m3s),
                node.flow_max.as_ref().map(convert_flow_to_m3s),
            )
        };
        nodes.push(RawNode {
            id: node.id.clone(),
            role,
            x: node.x,
            y: node.y,
            lon: node.lon,
            lat: node.lat,
            height_m: node
                .height
                .as_ref()
                .map(|h| h.value)
                .or(node.height_attr)
                .unwrap_or(0.0),
            pressure_lower_bar,
            pressure_upper_bar,
            pressure_fixed_bar: node.pressure.as_ref().and_then(|p| p.value),
            flow_min_m3s,
            flow_max_m3s,
        });
    }

    let mut pipes = Vec::new();
    for conn in &raw_xml.connections.entries {
        let src = conn.raw();
        let kind = conn.kind();
        let is_open = valve_is_open(kind, src);
        let (default_length_km, default_diameter_mm, default_roughness_mm) =
            connection_defaults(kind);
        let compressor_ratio_nominal = if kind == ConnectionKind::CompressorStation {
            let net_ratio = compressor_ratio_from_pressure_bounds(src);
            let cs_ratio = compressor_ratios.get(&src.id).copied();
            let semantics = compressor_ratio_semantics(net_ratio, cs_ratio);
            Some(semantics.operating)
        } else {
            None
        };
        let compressor_ratio_max = compressor_ratio_nominal;
        let mut equipment = EquipmentSpec::default();
        if kind == ConnectionKind::CompressorStation {
            let net_ratio = compressor_ratio_from_pressure_bounds(src);
            let cs_ratio = compressor_ratios.get(&src.id).copied();
            let semantics = compressor_ratio_semantics(net_ratio, cs_ratio);
            equipment.compressor_nominal_ratio = Some(semantics.operating);
            equipment.compressor_pressure_cap_ratio = semantics.pressure_cap;
            equipment.compressor_pressure_out_max_bar =
                src.pressure_out_max.as_ref().map(|v| v.value);
            equipment.internal_bypass_required = Some(internal_bypass_required(src));
        } else if kind == ConnectionKind::ControlValve {
            let loss_in = src
                .pressure_loss_in
                .as_ref()
                .map(|v| v.value)
                .unwrap_or(0.0);
            let loss_out = src
                .pressure_loss_out
                .as_ref()
                .map(|v| v.value)
                .unwrap_or(0.0);
            equipment.control_valve_pressure_out_max_bar =
                src.pressure_out_max.as_ref().map(|v| v.value);
            equipment.regulator_delta_p_min_bar = Some((loss_in + loss_out).max(0.1));
        }
        pipes.push(RawPipe {
            id: src.id.clone(),
            from: src.from.clone(),
            to: src.to.clone(),
            kind,
            is_open,
            length_km: src
                .length
                .as_ref()
                .map(parse_length_km)
                .or(src.length_km_attr)
                .unwrap_or(default_length_km),
            diameter_mm: src
                .diameter
                .as_ref()
                .map(parse_diameter_mm)
                .or(src.diameter_mm_attr)
                .unwrap_or(default_diameter_mm),
            roughness_mm: src
                .roughness
                .as_ref()
                .map(parse_roughness_mm)
                .or(src.roughness_mm_attr)
                .or(src.drag_factor.as_ref().map(|v| v.value))
                .or(src.drag_factor_attr)
                .unwrap_or(default_roughness_mm),
            compressor_ratio_max,
            flow_min_m3s: src.flow_min.as_ref().map(convert_flow_to_m3s),
            flow_max_m3s: src.flow_max.as_ref().map(convert_flow_to_m3s),
            equipment,
        });
    }

    Ok(RawNetwork {
        nodes,
        pipes,
        source: Some(format!("gaslib:{}", path_ref.display())),
        compressor_catalog,
    })
}

/// Charge un fichier réseau GasLib (.net) et construit le `GasNetwork`.
pub fn load_network<P: AsRef<Path>>(path: P) -> Result<GasNetwork> {
    GasNetwork::from_raw(load_network_raw(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    #[derive(Debug, Serialize)]
    struct NetworkSnapshot {
        node_count: usize,
        edge_count: usize,
        nodes: Vec<crate::graph::Node>,
        pipes: Vec<crate::graph::Pipe>,
    }

    #[test]
    fn test_parse_minimal_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network xmlns:framework="http://gaslib.zib.de/Framework">
  <nodes>
    <node id="N1" x="10.0" y="50.0" geoWGS84Long="10.0" geoWGS84Lat="50.0"/>
    <node id="N2" x="11.0" y="51.0" geoWGS84Long="11.0" geoWGS84Lat="51.0"/>
  </nodes>
  <connections>
    <pipe id="P1" from="N1" to="N2" length="50.0" diameter="500.0" roughness="0.012"/>
  </connections>
</network>"#;

        let raw: XmlNetwork = from_str(xml).expect("parsing XML");
        assert_eq!(raw.nodes.entries.len(), 2);
        assert_eq!(raw.connections.entries.len(), 1);
    }

    #[test]
    fn test_parse_with_namespace_prefix() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network xmlns:framework="http://gaslib.zib.de/Framework">
  <framework:nodes>
    <node id="A" x="0" y="0"/>
    <node id="B" x="1" y="1"/>
  </framework:nodes>
  <framework:connections>
    <pipe id="P" from="A" to="B"/>
  </framework:connections>
</network>"#;

        let raw: XmlNetwork = from_str(xml).expect("parsing XML with ns prefix");
        assert_eq!(raw.nodes.entries.len(), 2);
        assert_eq!(raw.connections.entries.len(), 1);
    }

    #[test]
    fn test_parse_connection_kinds() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network>
  <nodes>
    <node id="A" x="0" y="0"/>
    <node id="B" x="1" y="0"/>
    <node id="C" x="2" y="0"/>
    <node id="D" x="3" y="0"/>
    <node id="E" x="4" y="0"/>
  </nodes>
  <connections>
    <pipe id="P1" from="A" to="B" length="10.0" diameter="500.0" roughness="0.02"/>
    <valve id="V1" from="B" to="C"/>
    <shortPipe id="SP1" from="C" to="D"/>
    <resistor id="R1" from="D" to="E"/>
    <compressorStation id="CS1" from="E" to="A"/>
  </connections>
</network>"#;

        let dir = std::env::temp_dir().join("gazflow_test_xml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_connections.net");
        std::fs::write(&path, xml).unwrap();

        let net = load_network(&path).expect("load_network");
        assert_eq!(net.edge_count(), 5);

        let mut kinds: Vec<_> = net.pipes().map(|p| p.kind).collect();
        kinds.sort_by_key(|k| match k {
            ConnectionKind::Pipe => 0,
            ConnectionKind::Valve => 1,
            ConnectionKind::ShortPipe => 2,
            ConnectionKind::Resistor => 3,
            ConnectionKind::CompressorStation => 4,
            ConnectionKind::PressureRegulator
            | ConnectionKind::ControlValve
            | ConnectionKind::DeliveryStation => 5,
        });
        assert_eq!(
            kinds,
            vec![
                ConnectionKind::Pipe,
                ConnectionKind::Valve,
                ConnectionKind::ShortPipe,
                ConnectionKind::Resistor,
                ConnectionKind::CompressorStation,
            ]
        );

        let valve = net.pipes().find(|p| p.id == "V1").expect("valve exists");
        assert_eq!(valve.length_km, 0.001);
        assert_eq!(valve.diameter_mm, 1000.0);
        assert!(valve.is_open, "default valve should be treated as open");
    }

    #[test]
    fn test_parse_closed_valve_from_zero_flow_bounds() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network>
  <nodes>
    <node id="A" x="0" y="0"/>
    <node id="B" x="1" y="0"/>
  </nodes>
  <connections>
    <valve id="V1" from="A" to="B">
      <flowMin value="0.0"/>
      <flowMax value="0.0"/>
    </valve>
  </connections>
</network>"#;

        let dir = std::env::temp_dir().join("gazsim_test_xml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_closed_valve.net");
        std::fs::write(&path, xml).unwrap();

        let net = load_network(&path).expect("load_network");
        let valve = net.pipes().find(|p| p.id == "V1").expect("valve exists");
        assert!(
            !valve.is_open,
            "zero flow bounds should mark valve as closed"
        );
    }

    #[test]
    fn test_parse_child_value_elements() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network>
  <nodes>
    <source id="A" x="0" y="0">
      <height value="12.5"/>
      <pressureMin value="40.0"/>
      <pressureMax value="70.0"/>
    </source>
    <sink id="B" x="1" y="1">
      <height value="4.0"/>
      <pressureMin value="35.0"/>
      <pressureMax value="60.0"/>
    </sink>
  </nodes>
  <connections>
    <pipe id="P1" from="A" to="B">
      <length value="55.0"/>
      <diameter value="500.0"/>
      <roughness value="0.1"/>
    </pipe>
  </connections>
</network>"#;

        let dir = std::env::temp_dir().join("gazflow_test_xml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_child_values.net");
        std::fs::write(&path, xml).unwrap();

        let net = load_network(&path).expect("load_network");
        let node_a = net.nodes().find(|n| n.id == "A").expect("node A");
        let pipe = net.pipes().find(|p| p.id == "P1").expect("pipe P1");

        assert_eq!(node_a.height_m, 12.5);
        assert_eq!(node_a.pressure_lower_bar, Some(40.0));
        assert_eq!(node_a.pressure_upper_bar, Some(70.0));
        assert_eq!(pipe.length_km, 55.0);
        assert_eq!(pipe.diameter_mm, 500.0);
        assert_eq!(pipe.roughness_mm, 0.1);
    }

    #[test]
    fn test_parse_flow_bounds_sign_convention() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network>
  <nodes>
    <source id="SRC" x="0" y="0">
      <flowMin value="50.0" unit="1000m_cube_per_hour"/>
      <flowMax value="750.0" unit="1000m_cube_per_hour"/>
    </source>
    <sink id="SNK" x="1" y="0">
      <flowMin value="80.0" unit="1000m_cube_per_hour"/>
      <flowMax value="400.0" unit="1000m_cube_per_hour"/>
    </sink>
    <innode id="MID" x="0.5" y="0">
      <flowMin value="-1100" unit="1000m_cube_per_hour"/>
      <flowMax value="1100" unit="1000m_cube_per_hour"/>
    </innode>
  </nodes>
  <connections>
    <pipe id="P1" from="SRC" to="MID"/>
    <pipe id="P2" from="MID" to="SNK"/>
  </connections>
</network>"#;

        let dir = std::env::temp_dir().join("gazflow_test_xml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_flow_sign.net");
        std::fs::write(&path, xml).unwrap();

        let net = load_network(&path).expect("load_network");

        let src = net.nodes().find(|n| n.id == "SRC").expect("SRC");
        assert!(
            src.flow_min_m3s.unwrap() > 0.0,
            "source flow_min should be positive (injection)"
        );
        assert!(
            src.flow_max_m3s.unwrap() > src.flow_min_m3s.unwrap(),
            "source flow_max > flow_min"
        );

        let snk = net.nodes().find(|n| n.id == "SNK").expect("SNK");
        assert!(
            snk.flow_min_m3s.unwrap() < 0.0,
            "sink flow_min should be negative (withdrawal): got {}",
            snk.flow_min_m3s.unwrap()
        );
        assert!(
            snk.flow_max_m3s.unwrap() < 0.0,
            "sink flow_max should be negative: got {}",
            snk.flow_max_m3s.unwrap()
        );
        assert!(
            snk.flow_min_m3s.unwrap() < snk.flow_max_m3s.unwrap(),
            "sink flow_min < flow_max (more negative < less negative)"
        );

        let mid = net.nodes().find(|n| n.id == "MID").expect("MID");
        assert!(
            mid.flow_min_m3s.unwrap() < 0.0,
            "innode flow_min should be negative"
        );
        assert!(
            mid.flow_max_m3s.unwrap() > 0.0,
            "innode flow_max should be positive"
        );

        let conv = 1000.0 / 3600.0;
        assert!(
            (src.flow_min_m3s.unwrap() - 50.0 * conv).abs() < 1e-9,
            "source flow_min unit conversion"
        );
        assert!(
            (snk.flow_min_m3s.unwrap() - (-400.0 * conv)).abs() < 1e-9,
            "sink flow_min = -flowMax_gaslib * conv: got {}",
            snk.flow_min_m3s.unwrap()
        );
        assert!(
            (snk.flow_max_m3s.unwrap() - (-80.0 * conv)).abs() < 1e-9,
            "sink flow_max = -flowMin_gaslib * conv: got {}",
            snk.flow_max_m3s.unwrap()
        );
    }

    #[test]
    fn test_parse_gaslib_11_topology() {
        let path = crate::workspace::data_dir().join("GasLib-11.net");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let net = load_network(path).expect("load GasLib-11");
        assert_eq!(net.node_count(), 11);
        assert_eq!(net.edge_count(), 11);

        let mut pipes = 0usize;
        let mut valves = 0usize;
        let mut compressors = 0usize;
        for edge in net.pipes() {
            match edge.kind {
                ConnectionKind::Pipe => pipes += 1,
                ConnectionKind::Valve => valves += 1,
                ConnectionKind::CompressorStation => compressors += 1,
                ConnectionKind::ShortPipe | ConnectionKind::Resistor => {}
                ConnectionKind::PressureRegulator
                | ConnectionKind::ControlValve
                | ConnectionKind::DeliveryStation => {}
            }
        }
        assert_eq!(pipes, 8, "GasLib-11 should contain 8 pipes");
        assert_eq!(valves, 1, "GasLib-11 should contain 1 valve");
        assert_eq!(compressors, 2, "GasLib-11 should contain 2 compressors");

        for pipe in net
            .pipes()
            .filter(|p| p.kind == ConnectionKind::CompressorStation)
        {
            let ratio = pipe.compressor_ratio_max.unwrap_or(1.0);
            assert!(
                ratio >= 1.0,
                "compressor ratio should be >= 1 for {}",
                pipe.id
            );
        }
    }

    #[test]
    fn test_all_nodes_have_gps() {
        let path = crate::workspace::data_dir().join("GasLib-11.net");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let net = load_network(path).expect("load GasLib-11");
        for node in net.nodes() {
            assert!(
                node.x.is_finite(),
                "invalid x for node {}: {}",
                node.id,
                node.x
            );
            assert!(
                node.y.is_finite(),
                "invalid y for node {}: {}",
                node.id,
                node.y
            );
            match (node.lon, node.lat) {
                (Some(lon), Some(lat)) => {
                    assert!(
                        (-180.0..=180.0).contains(&lon),
                        "invalid lon for node {}: {}",
                        node.id,
                        lon
                    );
                    assert!(
                        (-90.0..=90.0).contains(&lat),
                        "invalid lat for node {}: {}",
                        node.id,
                        lat
                    );
                }
                (None, None) => {}
                _ => panic!("partial GPS data for node {}", node.id),
            }
        }
    }

    #[test]
    fn test_parse_gaslib_24_extended_connection_kinds() {
        let path = crate::workspace::data_dir().join("GasLib-24.net");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let net = load_network(path).expect("load GasLib-24");
        let has_resistor = net.pipes().any(|p| p.kind == ConnectionKind::Resistor);
        assert!(
            has_resistor,
            "GasLib-24 should include at least one resistor connection"
        );
    }

    #[test]
    fn test_gaslib_11_snapshot() {
        let path = crate::workspace::data_dir().join("GasLib-11.net");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let net = load_network(path).expect("load GasLib-11");
        let mut nodes: Vec<_> = net.nodes().cloned().collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        let mut pipes: Vec<_> = net.pipes().cloned().collect();
        pipes.sort_by(|a, b| a.id.cmp(&b.id));

        let snapshot = NetworkSnapshot {
            node_count: net.node_count(),
            edge_count: net.edge_count(),
            nodes,
            pipes,
        };

        insta::assert_yaml_snapshot!("gaslib_11_network", snapshot);
    }

    #[test]
    fn test_load_network_builds_graph() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<network>
  <nodes>
    <node id="S" x="10.0" y="50.0" geoWGS84Long="10.0" geoWGS84Lat="50.0"/>
    <node id="D" x="11.0" y="51.0" geoWGS84Long="11.0" geoWGS84Lat="51.0"/>
  </nodes>
  <connections>
    <pipe id="P1" from="S" to="D" length="100.0" diameter="500.0" roughness="0.012"/>
  </connections>
</network>"#;

        let dir = std::env::temp_dir().join("gazflow_test_xml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.net");
        std::fs::write(&path, xml).unwrap();

        let net = load_network(&path).expect("load_network");
        assert_eq!(net.node_count(), 2);
        assert_eq!(net.edge_count(), 1);
    }

    #[test]
    fn test_compressor_semantics_operating_from_cs_cap_from_net() {
        let semantics = compressor_ratio_semantics(Some(4.09), Some(1.08));
        assert!((semantics.operating - 1.08).abs() < 1e-9);
        assert!((semantics.pressure_cap.unwrap() - 4.09).abs() < 1e-3);

        let distribution = compressor_ratio_semantics(Some(1.2), Some(1.08));
        assert!((distribution.operating - 1.08).abs() < 1e-9);
        assert!((distribution.pressure_cap.unwrap() - 1.2).abs() < 1e-9);
    }

    #[test]
    fn test_load_gaslib_582_compressor_operating_not_net_bound() {
        let path = crate::workspace::data_dir().join("GasLib-582.net");
        if !path.exists() {
            eprintln!("skip: GasLib-582.net not found");
            return;
        }
        let net = load_network(path).expect("582");
        let cs1 = net
            .pipes()
            .find(|p| p.id == "compressorStation_1")
            .expect("CS1");
        assert!(
            cs1.compressor_ratio_max.unwrap_or(0.0) < 2.0,
            "operating ratio should come from .cs not .net bound"
        );
        assert!(
            cs1.equipment.compressor_pressure_cap_ratio.unwrap_or(0.0) > 3.0,
            "pressure cap should retain .net bound"
        );
        // Phase VI : la limite physique outlet absolue (pressureOutMax) est
        // reportée sur l'équipement pour le cap dynamique pressureOutMax/P_in.
        assert!(
            cs1.equipment.compressor_pressure_out_max_bar.is_some(),
            "pressureOutMax should be populated from .net for the dynamic outlet cap"
        );
    }

    #[test]
    fn test_load_gaslib_582_control_valve_pressure_out_max() {
        let path = crate::workspace::data_dir().join("GasLib-582.net");
        if !path.exists() {
            eprintln!("skip: GasLib-582.net not found");
            return;
        }
        let net = load_network(path).expect("582");
        let cv_count = net
            .pipes()
            .filter(|p| p.kind == ConnectionKind::ControlValve)
            .count();
        assert_eq!(cv_count, 23, "GasLib-582 has 23 control valves");
        let cv1 = net
            .pipes()
            .find(|p| p.id == "controlValve_1")
            .expect("CV1");
        assert!(
            cv1.equipment
                .control_valve_pressure_out_max_bar
                .is_some_and(|p| (p - 86.01325).abs() < 1e-3),
            "pressureOutMax parsed for control valve"
        );
    }
}
