//! Compléments déterministes du verdict NoVa compact : condition de pression de référence,
//! bilan matière aux frontières, pressions aux entrées/sorties, état des stations de compression
//! et tampon de reproductibilité (version, empreintes, réglages solveur).
//!
//! Tout est dérivé du point de fonctionnement retenu (pressions et débits résolus) ; rien n'est
//! estimé ni interpolé.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::gaslib::ScenarioDemands;
use crate::graph::{ConnectionKind, GasNetwork};
use crate::solver::GasComposition;
use crate::solver::gas_properties::{
    DEFAULT_GAS_TEMPERATURE_K, STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K,
};

/// Injection nodale sous laquelle un nœud interne est considéré sans apport (Nm³/s, 3,6 m³/h).
const ZERO_INJECTION_M3S: f64 = 1e-3;
/// Rapport de compression appliqué par le modèle MVP quand le réseau n'en fixe pas.
const DEFAULT_COMPRESSOR_RATIO: f64 = 1.08;

/// Condition aux limites demandée : pression imposée (bar absolus) sur une entrée ou une sortie.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub(super) struct PressureReference {
    pub node_id: String,
    pub pressure_bar: f64,
}

/// Nœud à pression imposée et débit calculé (nœud d'équilibre).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct BalancingNode {
    pub node_id: String,
    pub pressure_bar: f64,
    /// Injection nette calculée (Nm³/s, positive = apport au réseau).
    pub injection_m3s: f64,
    /// `true` si la pression vient de `pressure_reference` (sinon ancrage automatique).
    pub requested: bool,
}

/// Bilan matière aux frontières du point de fonctionnement retenu (Nm³/s).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct MassBalance {
    pub supply_m3s: f64,
    pub delivery_m3s: f64,
    /// Apports − livraisons ; nul en régime permanent (au résidu Newton près).
    pub imbalance_m3s: f64,
}

/// Pression et débit à une entrée ou une sortie.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct BoundaryResult {
    pub node_id: String,
    /// `entry`, `exit`, ou `anchor` (nœud interne ancré en pression par le solveur).
    pub kind: &'static str,
    pub pressure_bar: Option<f64>,
    /// Injection nette (Nm³/s, positive = apport, négative = livraison).
    pub injection_m3s: f64,
    pub fixed_pressure: bool,
    pub pressure_lower_bar: Option<f64>,
    pub pressure_upper_bar: Option<f64>,
    /// Pression − borne basse (bar) ; négatif = déficit.
    pub margin_to_lower_bar: Option<f64>,
    /// Borne haute − pression (bar) ; négatif = dépassement.
    pub margin_to_upper_bar: Option<f64>,
}

/// État d'une station de compression au point retenu.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct CompressorResult {
    pub id: String,
    pub from: String,
    pub to: String,
    pub inlet_bar: Option<f64>,
    pub outlet_bar: Option<f64>,
    /// Rapport atteint P_sortie / P_entrée.
    pub ratio: Option<f64>,
    /// Rapport de consigne du modèle (fixe, MVP).
    pub ratio_setting: f64,
    pub flow_m3s: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct RoughnessRange {
    pub min_mm: f64,
    pub max_mm: f64,
}

/// Hypothèses et réglages réellement utilisés pour ce calcul.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct ModelStamp {
    pub engine: &'static str,
    pub engine_version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_commit: Option<&'static str>,
    /// Pressions en bar absolus (loi d'état et équation P² en absolu).
    pub pressure_basis: &'static str,
    pub flow_unit: &'static str,
    pub flow_reference_temperature_c: f64,
    pub flow_reference_pressure_bar: f64,
    pub gas_temperature_c: f64,
    pub gas_composition: GasComposition,
    pub gas_standard_density_kg_per_m3: f64,
    pub pipe_flow_law: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipe_roughness_mm: Option<RoughnessRange>,
    pub compressor_model: &'static str,
    pub max_iter: usize,
    pub tolerance_m3s: f64,
    pub robust_mode: bool,
    /// SHA-256 du réseau tel que calculé (topologie, géométrie, bornes, pressions imposées).
    pub network_sha256: String,
    /// SHA-256 du fichier `.net` du dataset quand il est sur disque.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_file_sha256: Option<String>,
    /// SHA-256 du XML de la nomination `.scn` résolue.
    pub scenario_sha256: String,
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Empreinte canonique du réseau calculé (ordre trié, valeurs formatées en notation exacte).
pub(super) fn network_fingerprint(network: &GasNetwork) -> String {
    let mut nodes: Vec<String> = network
        .nodes()
        .map(|n| {
            format!(
                "N|{}|{:?}|{:?}|{:?}|{:?}",
                n.id, n.height_m, n.pressure_lower_bar, n.pressure_upper_bar, n.pressure_fixed_bar
            )
        })
        .collect();
    nodes.sort();
    let mut pipes: Vec<String> = network
        .pipes()
        .map(|p| {
            format!(
                "P|{}|{}|{}|{:?}|{}|{:?}|{:?}|{:?}|{:?}",
                p.id,
                p.from,
                p.to,
                p.kind,
                p.is_open,
                p.length_km,
                p.diameter_mm,
                p.roughness_mm,
                p.compressor_ratio_max
            )
        })
        .collect();
    pipes.sort();
    let mut text = nodes.join("\n");
    text.push('\n');
    text.push_str(&pipes.join("\n"));
    sha256_hex(text.as_bytes())
}

/// Vérifie la référence et l'applique : pression imposée sur ce seul nœud, ancrages automatiques
/// retirés, débit du nœud libéré (il devient le nœud d'équilibre).
pub(super) fn apply_pressure_reference(
    network: &mut GasNetwork,
    scenario: &mut ScenarioDemands,
    demands: &mut HashMap<String, f64>,
    reference: &PressureReference,
) -> Result<(), String> {
    let node_id = reference.node_id.trim();
    if node_id.is_empty() {
        return Err("pressure_reference.node_id must not be empty".to_string());
    }
    if !reference.pressure_bar.is_finite() || reference.pressure_bar <= STANDARD_PRESSURE_BAR {
        return Err("pressure_reference.pressure_bar must be a finite absolute pressure above 1.01325 bar".to_string());
    }
    if !scenario.demands.contains_key(node_id) {
        return Err(format!(
            "pressure_reference.node_id {node_id} is not an entry or exit of the nomination"
        ));
    }
    let Some(node) = network.nodes().find(|n| n.id == node_id) else {
        return Err(format!("pressure_reference.node_id {node_id} not in network"));
    };
    if let Some(lower) = node.pressure_lower_bar
        && reference.pressure_bar < lower
    {
        return Err(format!(
            "pressure_reference {} bar below the node lower bound {lower} bar",
            reference.pressure_bar
        ));
    }
    if let Some(upper) = node.pressure_upper_bar
        && reference.pressure_bar > upper
    {
        return Err(format!(
            "pressure_reference {} bar above the node upper bound {upper} bar",
            reference.pressure_bar
        ));
    }
    let ids: Vec<String> = network.nodes().map(|n| n.id.clone()).collect();
    for id in ids {
        if let Some(n) = network.node_mut(&id) {
            n.pressure_fixed_bar = if id == node_id {
                Some(reference.pressure_bar)
            } else {
                None
            };
        }
    }
    scenario.pressure_slack = Some(crate::gaslib::PressureSlackHint {
        node_id: node_id.to_string(),
        pressure_bar: reference.pressure_bar,
    });
    scenario.balance_hubs.clear();
    scenario.junction_anchors.clear();
    scenario.boundary_spine_anchors.clear();
    scenario.mass_balance_anchors.clear();
    scenario.contract_pressure_anchors.clear();
    scenario.zero_flow_boundary_anchors.clear();
    scenario.contract_flow_relaxed.clear();
    demands.remove(node_id);
    Ok(())
}

/// Injection nette par nœud (Nm³/s, positive = le nœud apporte du gaz au réseau).
fn net_injections(network: &GasNetwork, flows: &HashMap<String, f64>) -> HashMap<String, f64> {
    let mut out: HashMap<String, f64> = HashMap::new();
    for pipe in network.pipes() {
        let Some(q) = flows.get(&pipe.id).copied().filter(|q| q.is_finite()) else {
            continue;
        };
        *out.entry(pipe.from.clone()).or_insert(0.0) += q;
        *out.entry(pipe.to.clone()).or_insert(0.0) -= q;
    }
    out
}

pub(super) struct BoundaryReport {
    pub balancing_nodes: Vec<BalancingNode>,
    pub mass_balance: Option<MassBalance>,
    pub boundaries: Vec<BoundaryResult>,
    pub compressors: Vec<CompressorResult>,
}

/// Construit le bilan et les tableaux frontière depuis le point résolu. Sans pressions
/// (résolution non établie), seul un rapport vide est renvoyé.
pub(super) fn boundary_report(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
    pressures: &HashMap<String, f64>,
    flows: &HashMap<String, f64>,
    reference: Option<&PressureReference>,
) -> BoundaryReport {
    if pressures.is_empty() || flows.is_empty() {
        return BoundaryReport {
            balancing_nodes: Vec::new(),
            mass_balance: None,
            boundaries: Vec::new(),
            compressors: Vec::new(),
        };
    }
    let injections = net_injections(network, flows);
    let entries: HashSet<&str> = scenario.entry_ids.iter().map(String::as_str).collect();
    let mut rows: BTreeMap<String, BoundaryResult> = BTreeMap::new();
    let mut balancing = Vec::new();
    for node in network.nodes() {
        let injection = injections.get(&node.id).copied().unwrap_or(0.0);
        let declared = scenario.demands.contains_key(&node.id);
        let fixed = node.pressure_fixed_bar.is_some();
        if !declared && !fixed && injection.abs() <= ZERO_INJECTION_M3S {
            continue;
        }
        let pressure = pressures.get(&node.id).copied().filter(|p| p.is_finite());
        if fixed {
            balancing.push(BalancingNode {
                node_id: node.id.clone(),
                pressure_bar: node.pressure_fixed_bar.unwrap_or_default(),
                injection_m3s: injection,
                requested: reference.is_some_and(|r| r.node_id.trim() == node.id),
            });
        }
        let kind = if entries.contains(node.id.as_str()) {
            "entry"
        } else if declared {
            "exit"
        } else {
            "anchor"
        };
        rows.insert(
            node.id.clone(),
            BoundaryResult {
                node_id: node.id.clone(),
                kind,
                pressure_bar: pressure,
                injection_m3s: injection,
                fixed_pressure: fixed,
                pressure_lower_bar: node.pressure_lower_bar,
                pressure_upper_bar: node.pressure_upper_bar,
                margin_to_lower_bar: pressure.zip(node.pressure_lower_bar).map(|(p, lo)| p - lo),
                margin_to_upper_bar: pressure.zip(node.pressure_upper_bar).map(|(p, hi)| hi - p),
            },
        );
    }
    balancing.sort_by(|a, b| a.node_id.cmp(&b.node_id));
    let supply: f64 = rows.values().map(|r| r.injection_m3s.max(0.0)).sum();
    let delivery: f64 = rows.values().map(|r| (-r.injection_m3s).max(0.0)).sum();
    let compressors = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation)
        .map(|p| {
            let inlet = pressures.get(&p.from).copied().filter(|v| v.is_finite());
            let outlet = pressures.get(&p.to).copied().filter(|v| v.is_finite());
            CompressorResult {
                id: p.id.clone(),
                from: p.from.clone(),
                to: p.to.clone(),
                inlet_bar: inlet,
                outlet_bar: outlet,
                ratio: inlet
                    .zip(outlet)
                    .filter(|(i, _)| *i > 0.0)
                    .map(|(i, o)| o / i),
                ratio_setting: p
                    .compressor_ratio_max
                    .unwrap_or(DEFAULT_COMPRESSOR_RATIO)
                    .clamp(1.0, 5.0),
                flow_m3s: flows.get(&p.id).copied().filter(|v| v.is_finite()),
            }
        })
        .collect::<Vec<_>>();
    let mut compressors = compressors;
    compressors.sort_by(|a, b| a.id.cmp(&b.id));
    BoundaryReport {
        balancing_nodes: balancing,
        mass_balance: Some(MassBalance {
            supply_m3s: supply,
            delivery_m3s: delivery,
            imbalance_m3s: supply - delivery,
        }),
        boundaries: rows.into_values().collect(),
        compressors,
    }
}

pub(super) struct StampInputs<'a> {
    pub network: &'a GasNetwork,
    pub network_file: Option<&'a [u8]>,
    pub scenario_xml: &'a str,
    pub gas: GasComposition,
    pub max_iter: usize,
    pub tolerance_m3s: f64,
    pub robust_mode: bool,
}

pub(super) fn model_stamp(inputs: StampInputs<'_>) -> ModelStamp {
    let roughness: Vec<f64> = inputs
        .network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::Pipe)
        .map(|p| p.roughness_mm)
        .filter(|r| r.is_finite())
        .collect();
    let pipe_roughness_mm = if roughness.is_empty() {
        None
    } else {
        Some(RoughnessRange {
            min_mm: roughness.iter().copied().fold(f64::INFINITY, f64::min),
            max_mm: roughness.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    };
    ModelStamp {
        engine: "GazFlow",
        engine_version: env!("CARGO_PKG_VERSION"),
        engine_commit: option_env!("GAZFLOW_GIT_COMMIT"),
        pressure_basis: "bar_absolute",
        flow_unit: "Nm3/s",
        flow_reference_temperature_c: STANDARD_TEMPERATURE_K - 273.15,
        flow_reference_pressure_bar: STANDARD_PRESSURE_BAR,
        gas_temperature_c: DEFAULT_GAS_TEMPERATURE_K - 273.15,
        gas_composition: inputs.gas,
        gas_standard_density_kg_per_m3: inputs
            .gas
            .density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K),
        pipe_flow_law: "isothermal P2 law, Darcy-Weisbach friction (Swamee-Jain), GERG-2008 compressibility",
        pipe_roughness_mm,
        compressor_model: "fixed pressure ratio per station (1.08 when the network sets none)",
        max_iter: inputs.max_iter,
        tolerance_m3s: inputs.tolerance_m3s,
        robust_mode: inputs.robust_mode,
        network_sha256: network_fingerprint(inputs.network),
        network_file_sha256: inputs.network_file.map(sha256_hex),
        scenario_sha256: sha256_hex(inputs.scenario_xml.as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Node, Pipe};

    fn line_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        for (id, lo, hi) in [("S", 40.0, 70.0), ("J", 40.0, 70.0), ("D", 40.0, 60.0)] {
            net.add_node(Node {
                id: id.into(),
                pressure_lower_bar: Some(lo),
                pressure_upper_bar: Some(hi),
                ..Node::default()
            });
        }
        net.add_pipe(Pipe {
            id: "P1".into(),
            from: "S".into(),
            to: "J".into(),
            length_km: 10.0,
            diameter_mm: 500.0,
            roughness_mm: 0.1,
            ..Pipe::default()
        });
        net.add_pipe(Pipe {
            id: "C1".into(),
            from: "J".into(),
            to: "D".into(),
            kind: ConnectionKind::CompressorStation,
            length_km: 0.001,
            diameter_mm: 1000.0,
            roughness_mm: 0.1,
            ..Pipe::default()
        });
        net
    }

    fn scenario(demands: &[(&str, f64)], entries: &[&str]) -> ScenarioDemands {
        let mut s = crate::gaslib::parse_scenario_demands_from_str(
            r#"<boundaryValue><scenario id="t"></scenario></boundaryValue>"#,
        )
        .expect("empty scenario");
        s.demands = demands.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        s.entry_ids = entries.iter().map(|e| e.to_string()).collect();
        s
    }

    #[test]
    fn reference_replaces_anchors_and_frees_the_node_flow() {
        let mut net = line_network();
        net.node_mut("J").unwrap().pressure_fixed_bar = Some(40.0);
        let mut scn = scenario(&[("S", 10.0), ("D", -10.0)], &["S"]);
        let mut demands = scn.demands.clone();
        let reference = PressureReference {
            node_id: "S".into(),
            pressure_bar: 60.0,
        };
        apply_pressure_reference(&mut net, &mut scn, &mut demands, &reference).unwrap();
        let fixed: Vec<_> = net
            .nodes()
            .filter_map(|n| n.pressure_fixed_bar.map(|p| (n.id.clone(), p)))
            .collect();
        assert_eq!(fixed, vec![("S".to_string(), 60.0)]);
        assert!(!demands.contains_key("S"));
        assert_eq!(demands.get("D"), Some(&-10.0));
        assert_eq!(scn.pressure_slack.as_ref().map(|s| s.node_id.as_str()), Some("S"));
    }

    #[test]
    fn reference_outside_bounds_or_unknown_is_rejected() {
        let mut net = line_network();
        let mut scn = scenario(&[("S", 10.0), ("D", -10.0)], &["S"]);
        let mut demands = scn.demands.clone();
        for (node, p) in [("S", 75.0), ("S", 30.0), ("J", 50.0), ("S", f64::NAN)] {
            let reference = PressureReference {
                node_id: node.into(),
                pressure_bar: p,
            };
            assert!(
                apply_pressure_reference(&mut net, &mut scn, &mut demands, &reference).is_err(),
                "{node} @ {p} should be rejected"
            );
        }
    }

    #[test]
    fn boundary_report_balances_and_reports_compressor_ratio() {
        let mut net = line_network();
        net.node_mut("S").unwrap().pressure_fixed_bar = Some(60.0);
        let scn = scenario(&[("S", 0.0), ("D", -10.0)], &["S"]);
        let pressures: HashMap<String, f64> =
            [("S", 60.0), ("J", 58.0), ("D", 58.0 * 1.08)]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
        let flows: HashMap<String, f64> = [("P1", 10.0), ("C1", 10.0)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let reference = PressureReference {
            node_id: "S".into(),
            pressure_bar: 60.0,
        };
        let report = boundary_report(&net, &scn, &pressures, &flows, Some(&reference));
        let balance = report.mass_balance.unwrap();
        assert!((balance.supply_m3s - 10.0).abs() < 1e-12);
        assert!((balance.delivery_m3s - 10.0).abs() < 1e-12);
        assert!(balance.imbalance_m3s.abs() < 1e-12);
        assert_eq!(report.balancing_nodes.len(), 1);
        assert!(report.balancing_nodes[0].requested);
        assert!((report.balancing_nodes[0].injection_m3s - 10.0).abs() < 1e-12);
        let exit = report.boundaries.iter().find(|b| b.node_id == "D").unwrap();
        assert_eq!(exit.kind, "exit");
        assert!((exit.margin_to_lower_bar.unwrap() - (58.0 * 1.08 - 40.0)).abs() < 1e-9);
        assert!((exit.margin_to_upper_bar.unwrap() - (60.0 - 58.0 * 1.08)).abs() < 1e-9);
        assert_eq!(report.compressors.len(), 1);
        assert!((report.compressors[0].ratio.unwrap() - 1.08).abs() < 1e-12);
    }

    #[test]
    fn unresolved_point_gives_empty_report() {
        let net = line_network();
        let scn = scenario(&[("S", 10.0), ("D", -10.0)], &["S"]);
        let report = boundary_report(&net, &scn, &HashMap::new(), &HashMap::new(), None);
        assert!(report.mass_balance.is_none());
        assert!(report.boundaries.is_empty());
    }

    #[test]
    fn network_fingerprint_changes_with_fixed_pressure() {
        let mut net = line_network();
        let a = network_fingerprint(&net);
        assert_eq!(a, network_fingerprint(&line_network()));
        net.node_mut("S").unwrap().pressure_fixed_bar = Some(60.0);
        assert_ne!(a, network_fingerprint(&net));
        assert_eq!(a.len(), 64);
    }
}
