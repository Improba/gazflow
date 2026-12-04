use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use quick_xml::de::from_str;
use serde::Deserialize;

use crate::graph::{ConnectionKind, GasNetwork};

#[derive(Debug, Deserialize)]
#[serde(rename = "boundaryValue")]
struct XmlBoundaryValue {
    #[serde(alias = "scenario")]
    scenario: XmlScenario,
}

#[derive(Debug, Deserialize)]
struct XmlScenario {
    #[serde(rename = "@id", default)]
    id: Option<String>,
    #[serde(rename = "node", default)]
    nodes: Vec<XmlScenarioNode>,
}

#[derive(Debug, Deserialize)]
struct XmlScenarioNode {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@type", default)]
    node_type: Option<String>,
    #[serde(rename = "flow", default)]
    flows: Vec<XmlFlowBound>,
    #[serde(rename = "pressure", default)]
    pressures: Vec<XmlPressureBound>,
}

#[derive(Debug, Deserialize)]
struct XmlFlowBound {
    #[serde(rename = "@bound", default)]
    bound: Option<String>,
    #[serde(rename = "@value")]
    value: f64,
    #[serde(rename = "@unit", default)]
    unit: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XmlPressureBound {
    #[serde(rename = "@bound", default)]
    bound: Option<String>,
    #[serde(rename = "@value")]
    value: f64,
    #[serde(rename = "@unit", default)]
    unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PressureSlackHint {
    pub node_id: String,
    pub pressure_bar: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroFlowBoundaryAnchor {
    pub node_id: String,
    /// Borne basse scénario ; complétée depuis le `.net` à l'enrichissement si absente.
    pub scenario_pressure_bar: Option<f64>,
}

/// Enveloppe pression scénario (entry/exit à Q nominé) — inégalités GasLib, pas égalités Newton.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioPressureEnvelope {
    pub node_id: String,
    pub lower_bar: Option<f64>,
    pub upper_bar: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioDemands {
    pub scenario_id: Option<String>,
    pub demands: HashMap<String, f64>,
    /// Slack pression implicite (ex. sortie principale avec borne basse seule).
    pub pressure_slack: Option<PressureSlackHint>,
    /// Hubs de balance transport (boundaries Q≈0 les plus connectés).
    pub balance_hubs: Vec<PressureSlackHint>,
    /// Junctions internes fortement couplées à des boundaries Q≈0.
    pub junction_anchors: Vec<PressureSlackHint>,
    /// Boundaries Q≈0 très connectées (source/sink), hors hubs balance.
    pub boundary_spine_anchors: Vec<PressureSlackHint>,
    /// Ancrages ajoutés itérativement depuis le bilan massique post-solve.
    pub mass_balance_anchors: Vec<PressureSlackHint>,
    /// Boundaries nominalement à Q=0 (entries/exits).
    pub zero_flow_boundary_anchors: Vec<ZeroFlowBoundaryAnchor>,
    /// Entries/exits dont le débit nominatif est retiré avant solve (abandon partiel de nomination Q, v18).
    pub contract_flow_relaxed: Vec<String>,
    /// Pression fixée lors de l'abandon Q v18 (typ. pression résolue partielle).
    pub contract_pressure_anchors: Vec<PressureSlackHint>,
    /// Enveloppes pression `.scn` sur boundaries à Q nominé (hors slack).
    pub pressure_envelopes: Vec<ScenarioPressureEnvelope>,
    /// Nœuds déclarés `type="entry"` dans le `.scn` (y compris à Q = 0), triés.
    pub entry_ids: Vec<String>,
}

/// Applique les enveloppes pression scénario au réseau (intersection avec bornes `.net`).
pub fn apply_scenario_pressure_envelopes(
    network: &mut GasNetwork,
    scenario: &ScenarioDemands,
) {
    let reserved = all_applied_anchor_ids(scenario);
    for envelope in &scenario.pressure_envelopes {
        if reserved.contains(&envelope.node_id) {
            continue;
        }
        let Some(node) = network.node_mut(&envelope.node_id) else {
            continue;
        };
        if node.pressure_fixed_bar.is_some() {
            continue;
        }
        node.pressure_lower_bar =
            merge_pressure_bound(node.pressure_lower_bar, envelope.lower_bar, true);
        node.pressure_upper_bar =
            merge_pressure_bound(node.pressure_upper_bar, envelope.upper_bar, false);
        network
            .scenario_pressure_envelope_nodes
            .insert(envelope.node_id.clone());
    }
    apply_shortpipe_coupled_envelopes(network, scenario);
    apply_scenario_pressure_floor_anchors(network, scenario);
}

/// Paire entry/exit GasLib au même point physique (liaison `shortPipe`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ShortPipeBoundaryPair {
    pub shortpipe_id: String,
    pub sink_id: String,
    pub source_id: String,
}

/// Détecte les couples `sink_*` ↔ `source_*` reliés par un `shortPipe`.
pub fn detect_shortpipe_boundary_pairs(network: &GasNetwork) -> Vec<ShortPipeBoundaryPair> {
    let mut pairs = Vec::new();
    for pipe in network.pipes() {
        if pipe.kind != ConnectionKind::ShortPipe {
            continue;
        }
        let (sink_id, source_id) = match (pipe.from.as_str(), pipe.to.as_str()) {
            (from, to) if from.starts_with("sink_") && to.starts_with("source_") => {
                (from.to_string(), to.to_string())
            }
            (from, to) if from.starts_with("source_") && to.starts_with("sink_") => {
                (to.to_string(), from.to_string())
            }
            _ => continue,
        };
        pairs.push(ShortPipeBoundaryPair {
            shortpipe_id: pipe.id.clone(),
            sink_id,
            source_id,
        });
    }
    pairs.sort_by(|a, b| a.sink_id.cmp(&b.sink_id).then_with(|| a.source_id.cmp(&b.source_id)));
    pairs
}

pub fn shortpipe_coupled_envelopes_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_SHORTPIPE_COUPLED_ENVELOPES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Fusionne les couples `sink_*`/`source_*` shortPipe en une frontière physique (Phase II).
pub fn shortpipe_merge_boundaries_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || scenario_boundary_active_envelopes_enabled()
}

/// Somme les nominations Q du `source_*` esclave sur le `sink_*` maître (même point physique).
pub fn merge_shortpipe_boundary_demands(
    network: &GasNetwork,
    demands: &mut HashMap<String, f64>,
) {
    if !shortpipe_merge_boundaries_enabled() {
        return;
    }
    for pair in detect_shortpipe_boundary_pairs(network) {
        let slave_q = demands.remove(&pair.source_id).unwrap_or(0.0);
        if slave_q.is_finite() && slave_q != 0.0 {
            *demands.entry(pair.sink_id.clone()).or_insert(0.0) += slave_q;
        }
    }
}

/// Demandes effectives + fusion shortPipe si [`shortpipe_merge_boundaries_enabled`].
pub fn effective_solver_demands_for_network(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    scenario: &ScenarioDemands,
) -> HashMap<String, f64> {
    let mut adjusted = effective_solver_demands(demands, scenario);
    for id in entry_transport_anchored_ids(scenario) {
        adjusted.remove(&id);
    }
    merge_shortpipe_boundary_demands(network, &mut adjusted);
    adjusted
}

/// Propage l'enveloppe P du `sink_*` nominé vers le `source_*` couplé (même point physique).
fn apply_shortpipe_coupled_envelopes(network: &mut GasNetwork, scenario: &ScenarioDemands) {
    if !shortpipe_coupled_envelopes_enabled() || !scenario_pressure_envelopes_enabled() {
        return;
    }
    let pairs = detect_shortpipe_boundary_pairs(network);
    let env_map: HashMap<&str, &ScenarioPressureEnvelope> = scenario
        .pressure_envelopes
        .iter()
        .map(|e| (e.node_id.as_str(), e))
        .collect();
    let reserved = all_applied_anchor_ids(scenario);
    for pair in pairs {
        let Some(env) = env_map.get(pair.sink_id.as_str()) else {
            continue;
        };
        if reserved.contains(&pair.source_id) {
            continue;
        }
        let Some(node) = network.node_mut(&pair.source_id) else {
            continue;
        };
        if node.pressure_fixed_bar.is_some() {
            continue;
        }
        node.pressure_lower_bar =
            merge_pressure_bound(node.pressure_lower_bar, env.lower_bar, true);
        node.pressure_upper_bar =
            merge_pressure_bound(node.pressure_upper_bar, env.upper_bar, false);
        network
            .scenario_pressure_envelope_nodes
            .insert(pair.source_id.clone());
    }
}

pub fn scenario_pressure_floor_anchor_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_PRESSURE_FLOOR_ANCHOR")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Ancrage P à la borne basse scénario (égalité — change le problème, bench opt-in Phase I-c).
fn apply_scenario_pressure_floor_anchors(network: &mut GasNetwork, scenario: &ScenarioDemands) {
    if !scenario_pressure_floor_anchor_enabled() || !scenario_pressure_envelopes_enabled() {
        return;
    }
    let reserved = all_applied_anchor_ids(scenario);
    for envelope in &scenario.pressure_envelopes {
        if reserved.contains(&envelope.node_id) {
            continue;
        }
        let Some(lower) = envelope.lower_bar else {
            continue;
        };
        let Some(node) = network.node_mut(&envelope.node_id) else {
            continue;
        };
        if node.pressure_fixed_bar.is_none() {
            node.pressure_fixed_bar = Some(lower);
        }
    }
}

pub fn shortpipe_partner_for(network: &GasNetwork, node_id: &str) -> Option<String> {
    detect_shortpipe_boundary_pairs(network)
        .into_iter()
        .find_map(|p| {
            if p.sink_id == node_id {
                Some(p.source_id)
            } else if p.source_id == node_id {
                Some(p.sink_id)
            } else {
                None
            }
        })
}

pub fn scenario_pressure_envelopes_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_PRESSURE_ENVELOPES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || scenario_boundary_active_envelopes_enabled()
}

/// Contrat dual Q+P GasLib : enveloppes P actives in-Newton + pas de partial accept si violation.
pub fn scenario_boundary_active_envelopes_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_BOUNDARY_ACTIVE_ENVELOPES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Pénalité / inégalités P dans le Newton (enveloppes scénario appliquées).
pub fn scenario_pressure_in_newton_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_PRESSURE_IN_NEWTON")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || scenario_boundary_active_envelopes_enabled()
}

/// Clamp pression en line-search Newton (avec [`scenario_pressure_in_newton_enabled`]).
pub fn scenario_pressure_clamp_in_newton_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_PRESSURE_CLAMP")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

pub fn transport_minimal_anchors_enabled() -> bool {
    std::env::var("GAZFLOW_TRANSPORT_MINIMAL_ANCHORS")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Poids pénalité enveloppe pression dans le résidu Newton (m³/s par bar).
pub fn scenario_pressure_penalty_weight() -> f64 {
    std::env::var("GAZFLOW_SCENARIO_PRESSURE_PENALTY_WEIGHT")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w: &f64| w.is_finite() && *w > 0.0)
        .unwrap_or(if scenario_boundary_active_envelopes_enabled() {
            1.0
        } else {
            0.01
        })
}

/// Partial accept autorisé quand le contrat dual Q+P est actif (désactivé par défaut).
pub fn scenario_boundary_partial_accept_enabled() -> bool {
    std::env::var("GAZFLOW_SCENARIO_BOUNDARY_PARTIAL_ACCEPT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Ancrage des entries en régime transport (P fixé, Q libre). Test décisif Phase II.
pub fn entry_transport_anchor_enabled() -> bool {
    std::env::var("GAZFLOW_ENTRY_TRANSPORT_ANCHOR")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Active le mode compresseurs variables de décision (Phase III, opt-in).
pub fn compressor_decision_variables_enabled() -> bool {
    std::env::var("GAZFLOW_COMPRESSOR_DECISION_VARIABLES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Active le couplage compresseur dur P_out = r·P_in (Phase IV, opt-in).
/// N'effec­te que si `compressor_decision_variables_enabled()` est aussi vrai
/// (le ratio r est alors la variable de décision fixée par l'outer-loop).
pub fn compressor_hard_coupling_enabled() -> bool {
    std::env::var("GAZFLOW_COMPRESSOR_HARD_COUPLING")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Pression d'ancrage des entries (bar). Défaut 70 bar (régime transport).
pub fn entry_transport_anchor_bar() -> f64 {
    std::env::var("GAZFLOW_ENTRY_TRANSPORT_ANCHOR_BAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|p: &f64| p.is_finite() && *p > 1.0)
        .unwrap_or(70.0)
}

/// Ancre aussi les entries à Q=0 (ex. `source_25` sur mild_618) au régime transport.
/// Utile quand une entry structurelle n'a pas de nomination mais alimente une zone aval.
pub fn entry_zero_flow_anchor_enabled() -> bool {
    std::env::var("GAZFLOW_ENTRY_ZERO_FLOW_ANCHOR")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Ancre chaque source à son propre `pressureMax` du `.net` (au lieu de la pression uniforme
/// `GAZFLOW_ENTRY_TRANSPORT_ANCHOR_BAR`). Test de reachabilité NoVa (Phase VIII) :
/// les entries non nominées ont des `pressureMax` de 51 à 121 bar dans GasLib-582 ; les
/// ancrer à leur borne `.net` maximise la pression amont disponible pour les sinks aval
/// et permet de distinguer une vraie infeasibilité topologique d'un artefact d'ancrage.
pub fn entry_anchor_use_pressure_max_enabled() -> bool {
    std::env::var("GAZFLOW_ENTRY_ANCHOR_USE_PRESSURE_MAX")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Pression d'ancrage d'une source : `pressureMax` du `.net` si le flag de reachabilité est
/// actif, sinon la pression uniforme `GAZFLOW_ENTRY_TRANSPORT_ANCHOR_BAR` (défaut 70 bar).
/// Bornée supérieurement par `pressureMax` du nœud quand l'ancrage uniforme est utilisé
/// (on ne dépasse jamais la limite physique de l'entry).
fn source_anchor_bar(node: &crate::graph::Node) -> f64 {
    let uniform = entry_transport_anchor_bar();
    if entry_anchor_use_pressure_max_enabled() {
        node.pressure_upper_bar.unwrap_or(uniform)
    } else {
        match node.pressure_upper_bar {
            Some(pmax) if pmax > 1.0 => uniform.min(pmax),
            _ => uniform,
        }
    }
}

/// Traite les control valves GasLib comme détendeurs à consigne aval (Phase VII).
pub fn control_valve_regulator_enabled() -> bool {
    std::env::var("GAZFLOW_CONTROL_VALVE_AS_REGULATOR")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Solveur NoVa borné (Phase VIII) : recherche d'un point faisable local.
///
/// Active la pénalité de bornes pression native `.net` sur **tous** les nœuds (entries
/// comprises), laisse les pressions d'entry **flotter** dans `[pressureMin, pressureMax]`
/// (Q fixé par la nomination, pas d'ancrage transport), et s'appuie sur le slack scénario
/// pour la jauge. Les ratios compresseurs et consignes CV restent pilotés par leurs flags
/// (`GAZFLOW_COMPRESSOR_DECISION_VARIABLES`, `GAZFLOW_CONTROL_VALVE_DECISION_VARIABLES`).
///
/// Per Pfetsch et al. (ZIB-12-41), un solveur local ne peut **pas** prouver l'infeasibilité :
/// ce mode répond « point faisable trouvé » vs « non résolu (local) », jamais « infeasible ».
pub fn nova_feasibility_enabled() -> bool {
    std::env::var("GAZFLOW_NOVA_FEASIBILITY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Poids de la pénalité de bornes pression natives en mode NoVa faisabilité (m³/s par bar).
/// Défaut : poids de pénalité scénario (cohérent avec l'existant).
pub fn nova_native_penalty_weight() -> f64 {
    std::env::var("GAZFLOW_NOVA_NATIVE_PENALTY_WEIGHT")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w: &f64| w.is_finite() && *w > 0.0)
        .unwrap_or_else(scenario_pressure_penalty_weight)
}

/// Outer-loop NoVa : ajuste les consignes aval des control valves pour réduire les déficits P.
pub fn control_valve_decision_variables_enabled() -> bool {
    std::env::var("GAZFLOW_CONTROL_VALVE_DECISION_VARIABLES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Consigne CV via pénalité Newton (P_aval ≥ setpoint) au lieu du slack régulateur dur (Phase VII-bis).
pub fn control_valve_soft_setpoint_enabled() -> bool {
    std::env::var("GAZFLOW_CONTROL_VALVE_SOFT_SETPOINT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Active l'étude NoVa max Q faisable par sink marginal (Phase VII-bis, bench).
pub fn nova_sink_capacity_study_enabled() -> bool {
    std::env::var("GAZFLOW_NOVA_SINK_CAPACITY_STUDY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Poids pénalité setpoint CV souple dans Newton (m³/s par bar).
pub fn control_valve_soft_penalty_weight() -> f64 {
    std::env::var("GAZFLOW_CONTROL_VALVE_SOFT_PENALTY_WEIGHT")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|w: &f64| w.is_finite() && *w > 0.0)
        .unwrap_or_else(scenario_pressure_penalty_weight)
}

/// Fraction initiale de `pressureOutMax` pour la consigne aval des CV (défaut 0,85).
pub fn control_valve_initial_setpoint_fraction() -> f64 {
    std::env::var("GAZFLOW_CONTROL_VALVE_INITIAL_SETPOINT_FRACTION")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|f: &f64| f.is_finite() && *f > 0.0 && *f <= 1.0)
        .unwrap_or(0.85)
}

/// Vrai si le nœud est une entry ancrable (source avec nomination Q > 0).
fn is_nominated_entry(scenario: &ScenarioDemands, node_id: &str) -> bool {
    node_id.starts_with("source_")
        && scenario.demands.get(node_id).is_some_and(|q| *q > 0.0)
}

/// Fixe P aux entries nominées (régime transport) ; leur Q devient libre.
/// Test décisif : distingue l'artefact basse-pression (slack exit unique) d'une infeasibilité réelle.
fn apply_entry_transport_anchors(network: &mut GasNetwork, scenario: &ScenarioDemands) {
    if !entry_transport_anchor_enabled() {
        return;
    }
    // Mode NoVa faisabilité : les entries flottent dans leurs bornes `.net` (Q fixé par la
    // nomination, P pénalisée si hors bornes). On n'ancre pas leur pression.
    if nova_feasibility_enabled() {
        return;
    }
    let entry_ids: Vec<String> = network
        .nodes()
        .filter(|n| is_nominated_entry(scenario, &n.id))
        .map(|n| n.id.clone())
        .collect();
    for id in entry_ids {
        if let Some(node) = network.node_mut(&id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(source_anchor_bar(node));
            }
        }
    }
    if entry_zero_flow_anchor_enabled() {
        let zero_flow_sources: Vec<String> = network
            .nodes()
            .filter(|n| n.id.starts_with("source_"))
            .filter(|n| !is_nominated_entry(scenario, &n.id))
            .map(|n| n.id.clone())
            .collect();
        for id in zero_flow_sources {
            if let Some(n) = network.node_mut(&id) {
                if n.pressure_fixed_bar.is_none() {
                    n.pressure_fixed_bar = Some(source_anchor_bar(n));
                }
            }
        }
    }
}

/// Initialise les consignes aval des control valves (Phase VII).
/// Ne force pas de consigne par défaut : seules les CV mises à jour par la
/// boucle de décision (`regulator_setpoint_bar` défini) deviennent des régulateurs.
pub fn apply_control_valve_regulators(_network: &mut GasNetwork) {
    // Pas d'initialisation globale : activer 23 CV régulateurs à 0,85·p_out_max
    // sur-contraint le réseau (résidu >> 1). La boucle de décision active
    // sélectivement les CV qui ont des sinks aval en déficit.
}

/// Entries ancrées (P fixé) dont le Q doit être libéré (retiré des demandes).
pub fn entry_transport_anchored_ids(scenario: &ScenarioDemands) -> Vec<String> {
    if !entry_transport_anchor_enabled() {
        return Vec::new();
    }
    scenario
        .demands
        .iter()
        .filter(|(id, q)| id.starts_with("source_") && **q > 0.0)
        .map(|(id, _)| id.clone())
        .collect()
}

/// Entries ancrées (P fixé) incluant Q=0 si `GAZFLOW_ENTRY_ZERO_FLOW_ANCHOR=1`.
pub fn entry_transport_anchored_ids_for_network(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
) -> Vec<String> {
    if !entry_transport_anchor_enabled() {
        return Vec::new();
    }
    let mut ids = entry_transport_anchored_ids(scenario);
    if entry_zero_flow_anchor_enabled() {
        for node in network.nodes() {
            if !node.id.starts_with("source_") || ids.contains(&node.id) {
                continue;
            }
            if !is_nominated_entry(scenario, &node.id) {
                ids.push(node.id.clone());
            }
        }
    }
    ids.sort();
    ids.dedup();
    ids
}

fn merge_pressure_bound(
    existing: Option<f64>,
    incoming: Option<f64>,
    take_max: bool,
) -> Option<f64> {
    match (existing, incoming) {
        (None, inc) => inc,
        (Some(ex), None) => Some(ex),
        (Some(ex), Some(inc)) => Some(if take_max { ex.max(inc) } else { ex.min(inc) }),
    }
}

/// Applique les conditions aux limites du scénario au réseau (slack pression + hub balance).
pub fn apply_scenario_boundaries(network: &mut GasNetwork, scenario: &ScenarioDemands) {
    if !network.nodes().any(|n| n.pressure_fixed_bar.is_some()) {
        if let Some(slack) = scenario.pressure_slack.as_ref() {
            if let Some(node) = network.node_mut(&slack.node_id) {
                node.pressure_fixed_bar = Some(slack.pressure_bar);
            }
        }
    }
    for hub in &scenario.balance_hubs {
        if let Some(node) = network.node_mut(&hub.node_id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(hub.pressure_bar);
            }
        }
    }
    for anchor in &scenario.boundary_spine_anchors {
        if let Some(node) = network.node_mut(&anchor.node_id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(anchor.pressure_bar);
            }
        }
    }
    for anchor in &scenario.junction_anchors {
        if let Some(node) = network.node_mut(&anchor.node_id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(anchor.pressure_bar);
            }
        }
    }
    for anchor in &scenario.mass_balance_anchors {
        if let Some(node) = network.node_mut(&anchor.node_id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(anchor.pressure_bar);
            }
        }
    }
    for anchor in &scenario.contract_pressure_anchors {
        if let Some(node) = network.node_mut(&anchor.node_id) {
            if node.pressure_fixed_bar.is_none() {
                node.pressure_fixed_bar = Some(anchor.pressure_bar);
            }
        }
    }
}

/// Active l'abandon itératif de Q nominatif sur boundaries (v18, **opt-in** bench).
pub fn contract_boundary_refinement_enabled() -> bool {
    std::env::var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Enrichit le scénario transport et applique les ancrages pression statiques au réseau.
///
/// N'inclut pas le refinement itératif (`solve_with_mass_balance_refinement`) : réservé à
/// `compressor_diag` et aux benches explicites.
pub fn prepare_transport_scenario(
    base: &GasNetwork,
    scenario: &mut ScenarioDemands,
) -> GasNetwork {
    enrich_scenario_with_balance_hub(base, scenario);
    network_with_scenario_boundaries(base, scenario)
}

/// Retire la demande imposée sur le nœud slack pression et les boundaries dont la nomination Q a été abandonnée (v18).
///
/// **Slack pression** (`sink_109` mild_618) : en transport GasLib, P est fixée (référence) et Q
/// est une inconnue du solveur — imposer les deux serait sur-contraint. Le Q nominal du `.scn`
/// est donc retiré.
///
/// **Entries/exits à Q nominé** : en métier, Q imposé + enveloppe pression (inégalité) est
/// standard ; ce n'est pas sur-contraint. Le MVP GazFlow impose Q en égalité et laisse P libre
/// (bornes `.net` vérifiées a posteriori). v18 retire optionnellement Q — cela **viole** la nomination.
pub fn effective_solver_demands(
    demands: &HashMap<String, f64>,
    scenario: &ScenarioDemands,
) -> HashMap<String, f64> {
    let mut adjusted = demands.clone();
    if let Some(slack) = scenario.pressure_slack.as_ref() {
        adjusted.remove(&slack.node_id);
    }
    for node_id in &scenario.contract_flow_relaxed {
        adjusted.remove(node_id);
    }
    adjusted
}

/// Alias historique — préférer [`effective_solver_demands`].
pub fn demands_without_pressure_slack(
    demands: &HashMap<String, f64>,
    scenario: &ScenarioDemands,
) -> HashMap<String, f64> {
    effective_solver_demands(demands, scenario)
}

/// Charge un fichier GasLib `.scn` et retourne les demandes nodales.
///
/// Convention de signe utilisée:
/// - `entry` -> demande positive (injection)
/// - `exit` -> demande négative (consommation)
pub fn load_scenario_demands<P: AsRef<Path>>(path: P) -> Result<ScenarioDemands> {
    let xml = std::fs::read_to_string(path.as_ref())
        .with_context(|| format!("lecture de {:?}", path.as_ref()))?;
    parse_scenario_demands_from_str(&xml)
}

/// Résout le chemin d'un scénario `.scn` pour un dataset donné.
///
/// Recherche `{scenario_id}.scn` (ex. `nomination_mild_618`) récursivement sous `dat_dir`
/// (cohérent avec `api::nova::collect_scenarios` qui liste récursivement), puis en fallback
/// `{dataset}.scn` à la racine. Retourne `None` si non trouvé.
pub fn resolve_scenario_path(dat_dir: &Path, dataset: &str, scenario_id: &str) -> Option<PathBuf> {
    let target = format!("{scenario_id}.scn");
    fn walk(dir: &Path, target: &str) -> Option<PathBuf> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return None;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.file_name().is_some_and(|n| n == target) {
                return Some(path);
            }
            if path.is_dir() {
                if let Some(found) = walk(&path, target) {
                    return Some(found);
                }
            }
        }
        None
    }
    if let Some(found) = walk(dat_dir, &target) {
        return Some(found);
    }
    let fallback = dat_dir.join(format!("{dataset}.scn"));
    fallback.is_file().then_some(fallback)
}

pub fn parse_scenario_demands_from_str(xml: &str) -> Result<ScenarioDemands> {
    let raw: XmlBoundaryValue =
        from_str(xml).with_context(|| "parsing XML GasLib scenario (.scn)")?;

    let nodes = &raw.scenario.nodes;
    let demands = nodes
        .iter()
        .filter_map(|node| {
            let magnitude = extract_flow_value(&node.flows)?;
            let sign = match node.node_type.as_deref() {
                Some("entry") => 1.0,
                Some("exit") => -1.0,
                _ => 1.0,
            };
            Some((node.id.clone(), sign * magnitude))
        })
        .collect();

    let mut entry_ids: Vec<String> = nodes
        .iter()
        .filter(|node| node.node_type.as_deref() == Some("entry"))
        .map(|node| node.id.clone())
        .collect();
    entry_ids.sort();
    let pressure_slack = detect_pressure_slack(nodes);
    let slack_id_owned = pressure_slack.as_ref().map(|s| s.node_id.clone());
    let pressure_envelopes =
        collect_scenario_pressure_envelopes(nodes, slack_id_owned.as_deref());

    Ok(ScenarioDemands {
        scenario_id: raw.scenario.id,
        demands,
        pressure_slack,
        balance_hubs: Vec::new(),
        junction_anchors: Vec::new(),
        boundary_spine_anchors: Vec::new(),
        mass_balance_anchors: Vec::new(),
        zero_flow_boundary_anchors: collect_zero_flow_boundary_anchors(nodes),
        contract_flow_relaxed: initial_contract_flow_relaxed(nodes),
        contract_pressure_anchors: Vec::new(),
        pressure_envelopes,
        entry_ids,
    })
}

fn extract_scenario_pressure_bounds(node: &XmlScenarioNode) -> (Option<f64>, Option<f64>) {
    let mut lower = None;
    let mut upper = None;
    for p in &node.pressures {
        let abs = pressure_to_bar_absolute(p.value, p.unit.as_deref());
        match p.bound.as_deref() {
            Some("lower") => lower = Some(abs),
            Some("upper") => upper = Some(abs),
            Some("both") => {
                lower = Some(abs);
                upper = Some(abs);
            }
            _ => {}
        }
    }
    (lower, upper)
}

fn collect_scenario_pressure_envelopes(
    nodes: &[XmlScenarioNode],
    slack_id: Option<&str>,
) -> Vec<ScenarioPressureEnvelope> {
    nodes
        .iter()
        .filter_map(|node| {
            let node_type = node.node_type.as_deref();
            if node_type != Some("entry") && node_type != Some("exit") {
                return None;
            }
            if slack_id == Some(node.id.as_str()) {
                return None;
            }
            let flow_mag = extract_flow_value(&node.flows).unwrap_or(0.0).abs();
            if flow_mag < 1e-6 {
                return None;
            }
            let (lower_bar, upper_bar) = extract_scenario_pressure_bounds(node);
            if lower_bar.is_none() && upper_bar.is_none() {
                return None;
            }
            Some(ScenarioPressureEnvelope {
                node_id: node.id.clone(),
                lower_bar,
                upper_bar,
            })
        })
        .collect()
}

fn dual_pressure_contract_relaxation_enabled() -> bool {
    std::env::var("GAZFLOW_RELAX_DUAL_PRESSURE_CONTRACTS")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Entries/exits avec Q nominé et enveloppe pression scénario (lower+upper).
/// Nom historique « dual pressure » : ce n'est pas une sur-contrainte P+Q au solveur
/// (enveloppe P = inégalité GasLib, non imposée au Newton dans le MVP).
fn detect_dual_pressure_contract_flow_nodes(
    nodes: &[XmlScenarioNode],
    slack_id: Option<&str>,
) -> Vec<String> {
    nodes
        .iter()
        .filter_map(|node| {
            let node_type = node.node_type.as_deref();
            if node_type != Some("entry") && node_type != Some("exit") {
                return None;
            }
            let flow_mag = extract_flow_value(&node.flows).unwrap_or(0.0).abs();
            if flow_mag < 1e-6 {
                return None;
            }
            if slack_id == Some(node.id.as_str()) {
                return None;
            }
            let mut has_lower = false;
            let mut has_upper = false;
            for p in &node.pressures {
                match p.bound.as_deref() {
                    Some("lower") => has_lower = true,
                    Some("upper") => has_upper = true,
                    Some("both") => {
                        has_lower = true;
                        has_upper = true;
                    }
                    _ => {}
                }
            }
            if has_lower && has_upper {
                Some(node.id.clone())
            } else {
                None
            }
        })
        .collect()
}

fn initial_contract_flow_relaxed(nodes: &[XmlScenarioNode]) -> Vec<String> {
    if !dual_pressure_contract_relaxation_enabled() {
        return Vec::new();
    }
    let slack_id = detect_pressure_slack(nodes).map(|s| s.node_id);
    detect_dual_pressure_contract_flow_nodes(nodes, slack_id.as_deref())
}

fn collect_zero_flow_boundary_anchors(nodes: &[XmlScenarioNode]) -> Vec<ZeroFlowBoundaryAnchor> {
    let mut anchors = Vec::new();
    for node in nodes {
        let node_type = node.node_type.as_deref();
        if node_type != Some("exit") && node_type != Some("entry") {
            continue;
        }
        let flow_mag = extract_flow_value(&node.flows).unwrap_or(0.0).abs();
        if flow_mag > 1e-6 {
            continue;
        }
        let mut lower: Option<f64> = None;
        for p in &node.pressures {
            if matches!(p.bound.as_deref(), Some("lower") | Some("both")) {
                lower = Some(pressure_to_bar_absolute(p.value, p.unit.as_deref()));
            }
        }
        anchors.push(ZeroFlowBoundaryAnchor {
            node_id: node.id.clone(),
            scenario_pressure_bar: lower,
        });
    }
    anchors
}

fn resolve_anchor_pressure_bar(
    network: &GasNetwork,
    node_id: &str,
    scenario_lower: Option<f64>,
) -> Option<f64> {
    if let Some(p) = scenario_lower {
        return Some(p);
    }
    network
        .nodes()
        .find(|n| n.id == node_id)
        .and_then(|n| n.pressure_lower_bar)
}

fn zero_flow_boundary_kind_sets(
    scenario: &ScenarioDemands,
) -> (
    std::collections::HashSet<String>,
    std::collections::HashSet<String>,
) {
    let mut entries = std::collections::HashSet::new();
    let mut exits = std::collections::HashSet::new();
    for anchor in &scenario.zero_flow_boundary_anchors {
        if anchor.node_id.starts_with("source_") {
            entries.insert(anchor.node_id.clone());
        } else if anchor.node_id.starts_with("sink_") {
            exits.insert(anchor.node_id.clone());
        }
    }
    (entries, exits)
}

fn count_mixed_zero_flow_neighbors(
    network: &GasNetwork,
    node_id: &str,
    zero_flow_entries: &std::collections::HashSet<String>,
    zero_flow_exits: &std::collections::HashSet<String>,
) -> (usize, usize, bool) {
    let mut neighbors = std::collections::HashSet::new();
    for pipe in network.pipes().filter(|p| p.hydraulically_active()) {
        if pipe.from == node_id {
            neighbors.insert(pipe.to.as_str());
        } else if pipe.to == node_id {
            neighbors.insert(pipe.from.as_str());
        }
    }
    let mut entry_neighbors = 0usize;
    let mut exit_neighbors = 0usize;
    for id in neighbors {
        if zero_flow_entries.contains(id) {
            entry_neighbors += 1;
        }
        if zero_flow_exits.contains(id) {
            exit_neighbors += 1;
        }
    }
    (
        entry_neighbors,
        exit_neighbors,
        entry_neighbors > 0 && exit_neighbors > 0,
    )
}

fn node_hydraulic_degree(network: &GasNetwork, node_id: &str) -> usize {
    network
        .pipes()
        .filter(|p| p.hydraulically_active())
        .filter(|p| p.from == node_id || p.to == node_id)
        .count()
}

fn is_compressor_endpoint(network: &GasNetwork, node_id: &str) -> bool {
    network.pipes().any(|pipe| {
        pipe.kind == ConnectionKind::CompressorStation
            && pipe.hydraulically_active()
            && (pipe.from == node_id || pipe.to == node_id)
    })
}

fn all_applied_anchor_ids(scenario: &ScenarioDemands) -> std::collections::HashSet<String> {
    scenario
        .pressure_slack
        .iter()
        .map(|s| s.node_id.clone())
        .chain(scenario.balance_hubs.iter().map(|h| h.node_id.clone()))
        .chain(scenario.boundary_spine_anchors.iter().map(|h| h.node_id.clone()))
        .chain(scenario.junction_anchors.iter().map(|h| h.node_id.clone()))
        .chain(scenario.mass_balance_anchors.iter().map(|h| h.node_id.clone()))
        .chain(scenario.contract_pressure_anchors.iter().map(|h| h.node_id.clone()))
        .collect()
}

const MIN_CONTRACT_RELAX_IMBALANCE_M3S: f64 = 1.5;
const MAX_CONTRACT_RELAX_PER_PASS: usize = 3;

fn contract_fix_pressure_on_relax() -> bool {
    std::env::var("GAZFLOW_CONTRACT_FIX_PRESSURE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Abandonne la contrainte de débit nominatif sur des boundaries (v18, opt-in bench).
pub fn try_relax_contract_boundary(
    scenario: &mut ScenarioDemands,
    top_imbalances: &[(String, f64)],
    solved_pressures: &HashMap<String, f64>,
) -> bool {
    if !contract_boundary_refinement_enabled() {
        return false;
    }
    let slack_id = scenario
        .pressure_slack
        .as_ref()
        .map(|s| s.node_id.as_str());
    let relaxed_at_start = scenario.contract_flow_relaxed.len();
    let mut relaxed = false;
    for (node_id, imbalance) in top_imbalances {
        if scenario.contract_flow_relaxed.len() >= relaxed_at_start + MAX_CONTRACT_RELAX_PER_PASS {
            break;
        }
        if imbalance.abs() < MIN_CONTRACT_RELAX_IMBALANCE_M3S {
            continue;
        }
        if !node_id.starts_with("source_") && !node_id.starts_with("sink_") {
            continue;
        }
        if Some(node_id.as_str()) == slack_id {
            continue;
        }
        if scenario.contract_flow_relaxed.iter().any(|id| id == node_id) {
            continue;
        }
        scenario.contract_flow_relaxed.push(node_id.clone());
        if contract_fix_pressure_on_relax() {
            if let Some(pressure_bar) = solved_pressures
                .get(node_id)
                .copied()
                .filter(|p| p.is_finite() && *p > 0.0)
            {
                scenario.contract_pressure_anchors.push(PressureSlackHint {
                    node_id: node_id.clone(),
                    pressure_bar,
                });
            }
        }
        relaxed = true;
        if scenario.contract_flow_relaxed.len() >= relaxed_at_start + MAX_CONTRACT_RELAX_PER_PASS {
            break;
        }
    }
    relaxed
}

/// Clone réseau baseline avec toutes les conditions aux limites scénario appliquées.
pub fn network_with_scenario_boundaries(
    base: &GasNetwork,
    scenario: &ScenarioDemands,
) -> GasNetwork {
    network_with_scenario_boundaries_impl(base, scenario, false)
}

/// Variante NoVa : applique **toujours** les enveloppes pression contractuelles (bornes
/// `.scn`), indépendamment du flag `GAZFLOW_SCENARIO_PRESSURE_ENVELOPES`. Utilisée par
/// l'étude capacité API pour évaluer la faisabilité sous bornes contractuelles.
pub fn network_with_scenario_boundaries_for_nova(
    base: &GasNetwork,
    scenario: &ScenarioDemands,
) -> GasNetwork {
    network_with_scenario_boundaries_impl(base, scenario, true)
}

fn network_with_scenario_boundaries_impl(
    base: &GasNetwork,
    scenario: &ScenarioDemands,
    force_envelopes: bool,
) -> GasNetwork {
    let mut network = base.clone();
    apply_scenario_boundaries(&mut network, scenario);
    if entry_transport_anchor_enabled() {
        apply_entry_transport_anchors(&mut network, scenario);
    }
    apply_control_valve_regulators(&mut network);
    if force_envelopes || scenario_pressure_envelopes_enabled() {
        apply_scenario_pressure_envelopes(&mut network, scenario);
    }
    network
}

const MIN_MASS_BALANCE_ANCHOR_IMBALANCE_M3S: f64 = 1.0;

/// Ajoute un ancrage pression sur le pire `innode_*` libre du bilan massique.
pub fn try_add_mass_balance_anchor(
    network: &GasNetwork,
    scenario: &mut ScenarioDemands,
    top_imbalances: &[(String, f64)],
    solved_pressures: Option<&HashMap<String, f64>>,
) -> bool {
    let reserved = all_applied_anchor_ids(scenario);
    for (node_id, imbalance) in top_imbalances {
        if imbalance.abs() < MIN_MASS_BALANCE_ANCHOR_IMBALANCE_M3S {
            continue;
        }
        if !node_id.starts_with("innode_") {
            continue;
        }
        if reserved.contains(node_id) {
            continue;
        }
        if is_compressor_endpoint(network, node_id) {
            continue;
        }
        let net_node = network.nodes().find(|n| n.id == *node_id);
        let Some(pressure_bar) = solved_pressures
            .and_then(|p| p.get(node_id).copied())
            .filter(|p| p.is_finite() && *p > 0.0)
            .or_else(|| net_node.and_then(|n| n.pressure_lower_bar))
        else {
            continue;
        };
        scenario.mass_balance_anchors.push(PressureSlackHint {
            node_id: node_id.clone(),
            pressure_bar,
        });
        return true;
    }
    false
}

const MIN_BOUNDARY_SPINE_DEGREE: usize = 4;

/// Boundaries Q≈0 très connectées (ex. `source_17`) pour fermer les boucles locales.
pub fn detect_boundary_spine_anchors(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
    max_anchors: usize,
) -> Vec<PressureSlackHint> {
    let (zero_flow_entries, zero_flow_exits) = zero_flow_boundary_kind_sets(scenario);
    let reserved = all_applied_anchor_ids(scenario);

    let mut ranked: Vec<(bool, usize, usize, PressureSlackHint)> = scenario
        .zero_flow_boundary_anchors
        .iter()
        .filter(|a| !reserved.contains(&a.node_id))
        .filter(|a| a.node_id.starts_with("source_") || a.node_id.starts_with("sink_"))
        .filter_map(|anchor| {
            let degree = node_hydraulic_degree(network, &anchor.node_id);
            if degree < MIN_BOUNDARY_SPINE_DEGREE {
                return None;
            }
            let (entry_neighbors, exit_neighbors, mixed) = count_mixed_zero_flow_neighbors(
                network,
                &anchor.node_id,
                &zero_flow_entries,
                &zero_flow_exits,
            );
            let zf_neighbors = entry_neighbors + exit_neighbors;
            if zf_neighbors < MIN_ZERO_FLOW_BOUNDARY_NEIGHBORS {
                return None;
            }
            let pressure_bar =
                resolve_anchor_pressure_bar(network, &anchor.node_id, anchor.scenario_pressure_bar)?;
            Some((
                mixed,
                zf_neighbors,
                degree,
                PressureSlackHint {
                    node_id: anchor.node_id.clone(),
                    pressure_bar,
                },
            ))
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.node_id.cmp(&b.3.node_id))
    });
    ranked
        .into_iter()
        .take(max_anchors)
        .map(|(_, _, _, anchor)| anchor)
        .collect()
}

/// Choisit les hubs de balance (boundaries Q≈0 les plus connectés) pour ancrer la pression locale.
pub fn detect_balance_hubs_for_network(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
    max_hubs: usize,
) -> Vec<PressureSlackHint> {
    let slack_id = scenario
        .pressure_slack
        .as_ref()
        .map(|s| s.node_id.as_str());
    let mut ranked: Vec<(usize, PressureSlackHint)> = scenario
        .zero_flow_boundary_anchors
        .iter()
        .filter(|a| Some(a.node_id.as_str()) != slack_id)
        .filter_map(|node| {
            let degree = node_hydraulic_degree(network, &node.node_id);
            if degree == 0 {
                return None;
            }
            let pressure_bar =
                resolve_anchor_pressure_bar(network, &node.node_id, node.scenario_pressure_bar)?;
            Some((
                degree,
                PressureSlackHint {
                    node_id: node.node_id.clone(),
                    pressure_bar,
                },
            ))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.node_id.cmp(&b.1.node_id)));
    ranked
        .into_iter()
        .take(max_hubs.max(1))
        .map(|(_, hub)| hub)
        .collect()
}

const MIN_JUNCTION_DEGREE: usize = 4;
const MIN_JUNCTION_DEGREE_MIXED: usize = 3;
const MIN_JUNCTION_DEGREE_EXIT_HUB: usize = 3;
const MIN_ZERO_FLOW_BOUNDARY_NEIGHBORS: usize = 2;

fn min_junction_degree(entry_neighbors: usize, exit_neighbors: usize, mixed: bool) -> usize {
    if mixed {
        return MIN_JUNCTION_DEGREE_MIXED;
    }
    if entry_neighbors == 0 && exit_neighbors >= MIN_ZERO_FLOW_BOUNDARY_NEIGHBORS {
        return MIN_JUNCTION_DEGREE_EXIT_HUB;
    }
    MIN_JUNCTION_DEGREE
}

/// Junctions internes (ex. `innode_381`) adjacentes à entry+exit Q≈0.
pub fn detect_junction_balance_anchors(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
    max_anchors: usize,
) -> Vec<PressureSlackHint> {
    let (zero_flow_entries, zero_flow_exits) = zero_flow_boundary_kind_sets(scenario);
    let reserved = all_applied_anchor_ids(scenario);

    let mut ranked: Vec<(bool, usize, usize, PressureSlackHint)> = network
        .nodes()
        .filter(|node| node.id.starts_with("innode_"))
        .filter(|node| !is_compressor_endpoint(network, &node.id))
        .filter(|node| node.pressure_fixed_bar.is_none())
        .filter(|node| !reserved.contains(&node.id))
        .filter(|node| {
            scenario
                .demands
                .get(&node.id)
                .map(|q| q.abs() <= 1e-6)
                .unwrap_or(true)
        })
        .filter_map(|node| {
            let degree = node_hydraulic_degree(network, &node.id);
            let (entry_neighbors, exit_neighbors, mixed) = count_mixed_zero_flow_neighbors(
                network,
                &node.id,
                &zero_flow_entries,
                &zero_flow_exits,
            );
            let zf_neighbors = entry_neighbors + exit_neighbors;
            if zf_neighbors < MIN_ZERO_FLOW_BOUNDARY_NEIGHBORS {
                return None;
            }
            let min_degree = min_junction_degree(entry_neighbors, exit_neighbors, mixed);
            if degree < min_degree {
                return None;
            }
            let pressure_bar = node.pressure_lower_bar?;
            Some((
                mixed,
                zf_neighbors,
                degree,
                PressureSlackHint {
                    node_id: node.id.clone(),
                    pressure_bar,
                },
            ))
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.node_id.cmp(&b.3.node_id))
    });
    ranked
        .into_iter()
        .take(max_anchors)
        .map(|(_, _, _, anchor)| anchor)
        .collect()
}

/// Meilleure junction exit-only (ex. `innode_314` → `sink_94`/`sink_95`).
pub fn detect_exit_hub_junction_anchor(
    network: &GasNetwork,
    scenario: &ScenarioDemands,
) -> Option<PressureSlackHint> {
    let (zero_flow_entries, zero_flow_exits) = zero_flow_boundary_kind_sets(scenario);
    let reserved = all_applied_anchor_ids(scenario);

    let mut ranked: Vec<(usize, usize, PressureSlackHint)> = network
        .nodes()
        .filter(|node| node.id.starts_with("innode_"))
        .filter(|node| !is_compressor_endpoint(network, &node.id))
        .filter(|node| node.pressure_fixed_bar.is_none())
        .filter(|node| !reserved.contains(&node.id))
        .filter(|node| {
            scenario
                .demands
                .get(&node.id)
                .map(|q| q.abs() <= 1e-6)
                .unwrap_or(true)
        })
        .filter_map(|node| {
            let degree = node_hydraulic_degree(network, &node.id);
            let (entry_neighbors, exit_neighbors, _) = count_mixed_zero_flow_neighbors(
                network,
                &node.id,
                &zero_flow_entries,
                &zero_flow_exits,
            );
            if entry_neighbors != 0 || exit_neighbors < MIN_ZERO_FLOW_BOUNDARY_NEIGHBORS {
                return None;
            }
            let min_degree = min_junction_degree(0, exit_neighbors, false);
            if degree < min_degree {
                return None;
            }
            let pressure_bar = node.pressure_lower_bar?;
            Some((
                exit_neighbors,
                degree,
                PressureSlackHint {
                    node_id: node.id.clone(),
                    pressure_bar,
                },
            ))
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.node_id.cmp(&b.2.node_id))
    });
    ranked.into_iter().next().map(|(_, _, anchor)| anchor)
}

/// Enrichit le scénario avec les ancrages pression détectés sur le réseau chargé.
pub fn enrich_scenario_with_balance_hub(
    network: &GasNetwork,
    scenario: &mut ScenarioDemands,
) {
    if transport_minimal_anchors_enabled() {
        return;
    }
    scenario.balance_hubs = detect_balance_hubs_for_network(network, scenario, 2);
    scenario.boundary_spine_anchors = detect_boundary_spine_anchors(network, scenario, 1);
    scenario.junction_anchors = detect_junction_balance_anchors(network, scenario, 2);
    if let Some(exit_hub) = detect_exit_hub_junction_anchor(network, scenario) {
        if !scenario
            .junction_anchors
            .iter()
            .any(|a| a.node_id == exit_hub.node_id)
        {
            scenario.junction_anchors.push(exit_hub);
        }
    }
}

/// Détecte le nœud slack pression pour les scénarios transport GasLib.
///
/// Heuristique : sortie avec débit significatif et borne pression basse seule
/// (typique des nœuds de balancement type sink_109 sur GasLib-582).
fn detect_pressure_slack(nodes: &[XmlScenarioNode]) -> Option<PressureSlackHint> {
    let mut best: Option<(String, f64, f64)> = None;

    for node in nodes {
        let flow_mag = extract_flow_value(&node.flows).unwrap_or(0.0).abs();
        if flow_mag < 5.0 {
            continue;
        }

        let mut lower: Option<f64> = None;
        let mut upper: Option<f64> = None;
        for p in &node.pressures {
            let abs = pressure_to_bar_absolute(p.value, p.unit.as_deref());
            match p.bound.as_deref() {
                Some("lower") => lower = Some(abs),
                Some("upper") => upper = Some(abs),
                Some("both") => {
                    lower = Some(abs);
                    upper = Some(abs);
                }
                _ => {}
            }
        }

        if lower.is_some() && upper.is_none() {
            let pressure = lower?;
            let replace = best
                .as_ref()
                .map(|(_, _, prev_flow)| flow_mag > *prev_flow)
                .unwrap_or(true);
            if replace {
                best = Some((node.id.clone(), pressure, flow_mag));
            }
        }
    }

    best.map(|(node_id, pressure_bar, _)| PressureSlackHint {
        node_id,
        pressure_bar,
    })
}

fn pressure_to_bar_absolute(value: f64, unit: Option<&str>) -> f64 {
    match unit {
        Some("barg") => value + 1.01325,
        _ => value,
    }
}

fn extract_flow_value(flows: &[XmlFlowBound]) -> Option<f64> {
    if flows.is_empty() {
        return None;
    }

    let mut lower: Option<f64> = None;
    let mut upper: Option<f64> = None;
    let mut first: Option<f64> = None;

    for flow in flows {
        let value = convert_flow_to_m3_per_s(flow.value, flow.unit.as_deref());
        if first.is_none() {
            first = Some(value);
        }
        match flow.bound.as_deref() {
            Some("lower") => lower = Some(value),
            Some("upper") => upper = Some(value),
            Some("both") => {
                lower = Some(value);
                upper = Some(value);
            }
            _ => {}
        }
    }

    match (lower, upper, first) {
        (Some(l), Some(u), _) => Some((l + u) / 2.0),
        (Some(l), None, _) => Some(l),
        (None, Some(u), _) => Some(u),
        (None, None, Some(v)) => Some(v),
        (None, None, None) => None,
    }
}

fn convert_flow_to_m3_per_s(value: f64, unit: Option<&str>) -> f64 {
    match unit {
        Some("1000m_cube_per_hour") => value * 1000.0 / 3600.0,
        Some("m_cube_per_hour") => value / 3600.0,
        Some("m_cube_per_second") => value,
        _ => value,
    }
}

/// Nm³/s → valeur `.scn` dans l'unité native (débit positif).
fn m3_per_s_to_scn_flow(q_m3s: f64, unit: Option<&str>) -> f64 {
    let abs_q = q_m3s.abs();
    match unit.unwrap_or("1000m_cube_per_hour") {
        "1000m_cube_per_hour" => abs_q * 3.6,
        "m_cube_per_hour" => abs_q * 3600.0,
        "m_cube_per_second" => abs_q,
        _ => abs_q * 3.6,
    }
}

fn format_scn_flow_value(value: f64) -> String {
    format!("{value:.4}")
}

fn extract_xml_attr(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pattern = format!("{name}={quote}");
        if let Some(start) = tag.find(&pattern) {
            let rest = &tag[start + pattern.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn replace_flow_values_in_node_block(node_block: &str, q_m3s: f64) -> String {
    let mut out = String::with_capacity(node_block.len());
    let mut pos = 0;
    while pos < node_block.len() {
        let Some(flow_start) = node_block[pos..].find("<flow") else {
            out.push_str(&node_block[pos..]);
            break;
        };
        let abs_flow = pos + flow_start;
        out.push_str(&node_block[pos..abs_flow]);
        let tag_end = node_block[abs_flow..]
            .find('>')
            .map(|i| abs_flow + i + 1)
            .unwrap_or(node_block.len());
        let flow_tag = &node_block[abs_flow..tag_end];
        let unit = extract_xml_attr(flow_tag, "unit");
        let new_value = format_scn_flow_value(m3_per_s_to_scn_flow(q_m3s, unit.as_deref()));
        let replaced = if let Some(value_start) = flow_tag.find("value=") {
            let after = &flow_tag[value_start + 6..];
            let quote = after.chars().next().unwrap_or('"');
            if let Some(end) = after[1..].find(quote) {
                format!(
                    "{prefix}{q}{new_value}{q}{suffix}",
                    prefix = &flow_tag[..value_start + 6],
                    q = quote,
                    new_value = new_value,
                    suffix = &after[1 + end + 1..],
                )
            } else {
                flow_tag.to_string()
            }
        } else {
            flow_tag.to_string()
        };
        out.push_str(&replaced);
        pos = tag_end;
    }
    out
}

const FLOW_BALANCE_EPS_M3S: f64 = 1e-6;

fn scn_flow_unit_default(unit: Option<&str>) -> &str {
    unit.unwrap_or("1000m_cube_per_hour")
}

fn flow_value_m3s_from_tag(flow_tag: &str) -> Option<f64> {
    let value = extract_xml_attr(flow_tag, "value")?.parse::<f64>().ok()?;
    let unit = extract_xml_attr(flow_tag, "unit");
    Some(convert_flow_to_m3_per_s(
        value,
        Some(scn_flow_unit_default(unit.as_deref())),
    ))
}

fn extract_flow_bounds_m3s_from_node_block(node_block: &str) -> (Option<f64>, Option<f64>) {
    let mut lower = None;
    let mut upper = None;
    let mut pos = 0;
    while pos < node_block.len() {
        let Some(flow_start) = node_block[pos..].find("<flow") else {
            break;
        };
        let abs_flow = pos + flow_start;
        let tag_end = node_block[abs_flow..]
            .find('>')
            .map(|i| abs_flow + i + 1)
            .unwrap_or(node_block.len());
        let flow_tag = &node_block[abs_flow..tag_end];
        let Some(value_m3s) = flow_value_m3s_from_tag(flow_tag) else {
            pos = tag_end;
            continue;
        };
        match extract_xml_attr(flow_tag, "bound").as_deref() {
            Some("lower") => lower = Some(value_m3s),
            Some("upper") => upper = Some(value_m3s),
            Some("both") => {
                lower = Some(value_m3s);
                upper = Some(value_m3s);
            }
            _ => {}
        }
        pos = tag_end;
    }
    (lower, upper)
}

fn nominal_flow_m3s_from_node_block(node_block: &str) -> Option<f64> {
    let (lower, upper) = extract_flow_bounds_m3s_from_node_block(node_block);
    match (lower, upper) {
        (Some(l), Some(u)) => Some((l + u) / 2.0),
        (Some(l), None) => Some(l),
        (None, Some(u)) => Some(u),
        (None, None) => None,
    }
}

fn is_fixed_flow_node_block(node_block: &str) -> bool {
    let (lower, upper) = extract_flow_bounds_m3s_from_node_block(node_block);
    match (lower, upper) {
        (Some(l), Some(u)) => (l - u).abs() < FLOW_BALANCE_EPS_M3S,
        _ => false,
    }
}

fn compute_exit_rebalance_factor(
    base_xml: &str,
    reduced_demands: &HashMap<String, f64>,
) -> f64 {
    let mut sum_exit_nominal = 0.0;
    let mut sum_exit_reduced = 0.0;
    let mut pos = 0;

    while pos < base_xml.len() {
        let Some(node_start) = base_xml[pos..].find("<node") else {
            break;
        };
        let abs_start = pos + node_start;
        let open_end = base_xml[abs_start..]
            .find('>')
            .map(|i| abs_start + i + 1)
            .unwrap_or(base_xml.len());
        let open_tag = &base_xml[abs_start..open_end];
        if open_tag.ends_with("/>") {
            pos = open_end;
            continue;
        }
        let close_tag = "</node>";
        let Some(close_rel) = base_xml[open_end..].find(close_tag) else {
            break;
        };
        let close_pos = open_end + close_rel + close_tag.len();
        let node_block = &base_xml[abs_start..close_pos];
        let node_id = extract_xml_attr(open_tag, "id");
        let node_type = extract_xml_attr(open_tag, "type");

        if node_type.as_deref() == Some("exit") {
            if let Some(q_nom_m3s) = nominal_flow_m3s_from_node_block(node_block) {
                let abs_nom = q_nom_m3s.abs();
                sum_exit_nominal += abs_nom;
                let abs_red = node_id
                    .as_ref()
                    .and_then(|id| reduced_demands.get(id))
                    .map(|q| q.abs())
                    .unwrap_or(abs_nom);
                sum_exit_reduced += abs_red;
            }
        }

        pos = close_pos;
    }

    if sum_exit_nominal < FLOW_BALANCE_EPS_M3S {
        1.0
    } else {
        sum_exit_reduced / sum_exit_nominal
    }
}

/// Substitute exit-node flow lower/upper bounds in a base `.scn` XML.
/// `reduced_demands` values are Nm³/s (signed or absolute); only listed exit ids are touched.
pub fn apply_reduced_demands_to_scn_xml(
    base_xml: &str,
    reduced_demands: &HashMap<String, f64>,
) -> Result<String> {
    if reduced_demands.is_empty() {
        anyhow::bail!("reduced_demands must not be empty");
    }

    let entry_scale = compute_exit_rebalance_factor(base_xml, reduced_demands);

    let mut result = String::with_capacity(base_xml.len());
    let mut pos = 0;
    let mut touched_ids = HashSet::new();

    while pos < base_xml.len() {
        let Some(node_start) = base_xml[pos..].find("<node") else {
            result.push_str(&base_xml[pos..]);
            break;
        };
        let abs_start = pos + node_start;
        result.push_str(&base_xml[pos..abs_start]);

        let open_end = base_xml[abs_start..]
            .find('>')
            .map(|i| abs_start + i + 1)
            .context("malformed .scn XML: unclosed <node tag")?;
        let open_tag = &base_xml[abs_start..open_end];

        if open_tag.ends_with("/>") {
            result.push_str(open_tag);
            pos = open_end;
            continue;
        }

        let close_tag = "</node>";
        let close_pos = base_xml[open_end..]
            .find(close_tag)
            .map(|i| open_end + i + close_tag.len())
            .context("malformed .scn XML: missing </node>")?;

        let mut node_block = base_xml[abs_start..close_pos].to_string();
        let node_id = extract_xml_attr(open_tag, "id");
        let node_type = extract_xml_attr(open_tag, "type");

        if node_type.as_deref() == Some("exit") {
            if let Some(ref id) = node_id {
                if let Some(&q_m3s) = reduced_demands.get(id) {
                    node_block = replace_flow_values_in_node_block(&node_block, q_m3s);
                    touched_ids.insert(id.clone());
                }
            }
        } else if node_type.as_deref() == Some("entry") && (entry_scale - 1.0).abs() > FLOW_BALANCE_EPS_M3S
        {
            if let Some(q_nom_m3s) = nominal_flow_m3s_from_node_block(&node_block) {
                if q_nom_m3s.abs() > FLOW_BALANCE_EPS_M3S && is_fixed_flow_node_block(&node_block)
                {
                    node_block =
                        replace_flow_values_in_node_block(&node_block, q_nom_m3s * entry_scale);
                }
            }
        }

        result.push_str(&node_block);
        pos = close_pos;
    }

    let missing: Vec<&String> = reduced_demands
        .keys()
        .filter(|id| !touched_ids.contains(*id))
        .collect();
    if !missing.is_empty() {
        let mut ids: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
        ids.sort_unstable();
        anyhow::bail!(
            "reduced_demands sink ids not found in base .scn: {}",
            ids.join(", ")
        );
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    fn test_apply_reduced_demands_to_scn_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue xmlns="http://gaslib.zib.de/Gas">
  <scenario id="base">
    <node type="entry" id="entry01">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="exit" id="exit01">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
  </scenario>
</boundaryValue>"#;
        let mut reduced = HashMap::new();
        // 25 Nm³/s → 90.0000 en 1000m³/h
        reduced.insert("exit01".to_string(), -25.0);
        let patched = apply_reduced_demands_to_scn_xml(xml, &reduced).expect("patch");
        let parsed = parse_scenario_demands_from_str(&patched).expect("re-parse");
        assert!((parsed.demands["exit01"] + 25.0).abs() < 1e-6);
        assert!((parsed.demands["entry01"] - 25.0).abs() < 1e-6);
        assert!(patched.contains(r#"value="90.0000""#));
        let sum: f64 = parsed.demands.values().sum();
        assert!(sum.abs() < 1e-6, "global balance sum={sum}");
    }

    #[test]
    fn test_apply_reduced_demands_mass_balance_multi_exit() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue xmlns="http://gaslib.zib.de/Gas">
  <scenario id="base">
    <node type="entry" id="entry01">
      <flow bound="lower" value="200.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="200.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="entry" id="entry02">
      <flow bound="lower" value="0.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="0.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="exit" id="exit01">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="exit" id="exit02">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
  </scenario>
</boundaryValue>"#;
        let mut reduced = HashMap::new();
        reduced.insert("exit01".to_string(), -20.0);
        let patched = apply_reduced_demands_to_scn_xml(xml, &reduced).expect("patch");
        let parsed = parse_scenario_demands_from_str(&patched).expect("re-parse");
        let exit_sum: f64 = ["exit01", "exit02"]
            .iter()
            .map(|id| parsed.demands[*id].abs())
            .sum();
        let entry_sum: f64 = parsed.demands["entry01"];
        assert!((entry_sum - exit_sum).abs() < 1e-6);
        assert!((parsed.demands["entry02"]).abs() < 1e-6);
    }

    #[test]
    fn test_apply_reduced_demands_to_scn_xml_missing_sink_ids() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue xmlns="http://gaslib.zib.de/Gas">
  <scenario id="base">
    <node type="exit" id="exit01">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
  </scenario>
</boundaryValue>"#;
        let mut reduced = HashMap::new();
        reduced.insert("exit01".to_string(), -25.0);
        reduced.insert("exit_missing".to_string(), -10.0);
        let err = apply_reduced_demands_to_scn_xml(xml, &reduced).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("exit_missing"));
        assert!(!msg.contains("exit01"));
    }

    #[test]
    fn test_parse_scenario_scn() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue xmlns="http://gaslib.zib.de/Gas" xmlns:framework="http://gaslib.zib.de/Framework">
  <scenario id="GasLib_11_scenario">
    <node type="entry" id="entry01">
      <flow bound="lower" value="160.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="160.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="exit" id="exit01">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>
    <node type="exit" id="exit02">
      <flow bound="both" value="120.00" unit="1000m_cube_per_hour"/>
    </node>
  </scenario>
</boundaryValue>"#;

        let parsed = parse_scenario_demands_from_str(xml).expect("scenario parsing");
        assert_eq!(parsed.scenario_id.as_deref(), Some("GasLib_11_scenario"));
        assert!((parsed.demands["entry01"] - 44.444_444_444).abs() < 1e-9);
        assert!((parsed.demands["exit01"] + 27.777_777_777).abs() < 1e-9);
        assert!((parsed.demands["exit02"] + 33.333_333_333).abs() < 1e-9);
        assert!(parsed.pressure_slack.is_none());
    }

    #[test]
    fn test_detect_transport_pressure_slack() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue>
  <scenario id="transport">
    <node type="exit" id="sink_109">
      <pressure unit="barg" bound="lower" value="50.0"/>
      <flow unit="1000m_cube_per_hour" bound="lower" value="920.1659"/>
      <flow unit="1000m_cube_per_hour" bound="upper" value="920.1659"/>
    </node>
  </scenario>
</boundaryValue>"#;

        let parsed = parse_scenario_demands_from_str(xml).expect("parse");
        let slack = parsed.pressure_slack.expect("slack");
        assert_eq!(slack.node_id, "sink_109");
        assert!((slack.pressure_bar - 51.01325).abs() < 1e-4);
    }

    #[test]
    fn test_apply_scenario_boundaries_sets_slack() {
        use crate::graph::Node;

        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "sink_109".into(),
            x: 0.0,
            y: 0.0,
            lon: None,
            lat: None,
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });

        let scenario = ScenarioDemands {
            scenario_id: None,
            demands: HashMap::new(),
            pressure_slack: Some(PressureSlackHint {
                node_id: "sink_109".into(),
                pressure_bar: 51.01325,
            }),
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: Vec::new(),
        };

        apply_scenario_boundaries(&mut net, &scenario);
        let fixed = net
            .nodes()
            .find(|n| n.id == "sink_109")
            .and_then(|n| n.pressure_fixed_bar);
        assert_eq!(fixed, Some(51.01325));
    }

    #[test]
    fn test_scenario_keeps_unknown_node_type_positive() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue>
  <scenario id="x">
    <node type="sink" id="n1">
      <flow value="42.0"/>
    </node>
  </scenario>
</boundaryValue>"#;

        let parsed = parse_scenario_demands_from_str(xml).expect("scenario parsing");
        assert_eq!(parsed.demands.get("n1"), Some(&42.0));
    }

    #[test]
    fn test_parse_gaslib_11_scenario_file() {
        let path = crate::workspace::data_dir().join("GasLib-11.scn");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let parsed = load_scenario_demands(path).expect("load scenario file");
        assert_eq!(parsed.scenario_id.as_deref(), Some("GasLib_11_scenario"));
        assert_eq!(parsed.demands.len(), 6);
        assert!((parsed.demands["entry01"] - 44.444_444_444).abs() < 1e-9);
        assert!((parsed.demands["entry02"] - 38.888_888_888).abs() < 1e-9);
        assert!((parsed.demands["entry03"] - 0.0).abs() < 1e-9);
        assert!((parsed.demands["exit01"] + 27.777_777_777).abs() < 1e-9);
        assert!((parsed.demands["exit02"] + 33.333_333_333).abs() < 1e-9);
        assert!((parsed.demands["exit03"] + 22.222_222_222).abs() < 1e-9);
        assert!(parsed.pressure_slack.is_none());

        let sum: f64 = parsed.demands.values().sum();
        assert!(
            sum.abs() < 1e-9,
            "scenario should be globally balanced, got sum={sum}"
        );
    }

    #[test]
    fn test_parse_gaslib_582_scenario_slack() {
        let path = crate::workspace::data_dir().join("GasLib-582.scn");
        if !path.exists() {
            eprintln!("skip: {:?} not found", path);
            return;
        }

        let parsed = load_scenario_demands(path).expect("load 582 scenario");
        let slack = parsed
            .pressure_slack
            .as_ref()
            .expect("582 scenario should expose pressure slack");
        assert_eq!(slack.node_id, "sink_109");
    }

    #[test]
    fn test_demands_without_pressure_slack() {
        let mut demands = HashMap::new();
        demands.insert("sink_109".into(), -255.0);
        let scenario = ScenarioDemands {
            scenario_id: None,
            demands: demands.clone(),
            pressure_slack: Some(PressureSlackHint {
                node_id: "sink_109".into(),
                pressure_bar: 51.01325,
            }),
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: Vec::new(),
        };
        let adjusted = effective_solver_demands(&demands, &scenario);
        assert!(!adjusted.contains_key("sink_109"));
    }

    #[test]
    fn test_effective_solver_demands_contract_relaxed() {
        let mut demands = HashMap::new();
        demands.insert("sink_24".into(), -5.0);
        let scenario = ScenarioDemands {
            scenario_id: None,
            demands: demands.clone(),
            pressure_slack: None,
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: vec!["sink_24".into()],
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: Vec::new(),
        };
        let adjusted = effective_solver_demands(&demands, &scenario);
        assert!(!adjusted.contains_key("sink_24"));
    }

    #[test]
    #[serial]
    fn test_try_relax_contract_boundary() {
        unsafe { std::env::set_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT", "1") };
        let mut scenario = ScenarioDemands {
            scenario_id: None,
            demands: HashMap::new(),
            pressure_slack: Some(PressureSlackHint {
                node_id: "sink_109".into(),
                pressure_bar: 51.0,
            }),
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: Vec::new(),
        };
        let mut pressures = HashMap::new();
        pressures.insert("sink_24".into(), 45.0);
        let imbalances = vec![("sink_24".into(), -2.0)];
        assert!(try_relax_contract_boundary(
            &mut scenario,
            &imbalances,
            &pressures
        ));
        assert_eq!(scenario.contract_flow_relaxed, vec!["sink_24"]);
        assert!(scenario.contract_pressure_anchors.is_empty());
        unsafe { std::env::remove_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT") };
    }

    #[test]
    #[serial]
    fn test_contract_boundary_refinement_defaults_off() {
        unsafe { std::env::remove_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT") };
        assert!(!contract_boundary_refinement_enabled());
        unsafe { std::env::set_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT", "1") };
        assert!(contract_boundary_refinement_enabled());
        unsafe { std::env::remove_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT") };
    }

    #[test]
    #[serial]
    fn test_try_relax_contract_boundary_respects_enable_flag() {
        unsafe { std::env::set_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT", "0") };
        let mut scenario = ScenarioDemands {
            scenario_id: None,
            demands: HashMap::new(),
            pressure_slack: None,
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: Vec::new(),
        };
        let mut pressures = HashMap::new();
        pressures.insert("sink_24".into(), 45.0);
        let imbalances = vec![("sink_24".into(), -2.0)];
        assert!(!try_relax_contract_boundary(
            &mut scenario,
            &imbalances,
            &pressures
        ));
        unsafe { std::env::remove_var("GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT") };
    }

    #[test]
    fn test_collect_scenario_pressure_envelopes() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<boundaryValue>
  <scenario id="transport">
    <node type="exit" id="sink_109">
      <pressure unit="barg" bound="lower" value="50.0"/>
      <flow unit="1000m_cube_per_hour" bound="both" value="920.1659"/>
    </node>
    <node type="exit" id="sink_24">
      <pressure unit="barg" bound="lower" value="40.0"/>
      <pressure unit="barg" bound="upper" value="55.0"/>
      <flow unit="1000m_cube_per_hour" bound="both" value="100.0"/>
    </node>
    <node type="exit" id="sink_0">
      <flow unit="1000m_cube_per_hour" bound="both" value="0.0"/>
      <pressure unit="barg" bound="lower" value="30.0"/>
    </node>
  </scenario>
</boundaryValue>"#;

        let parsed = parse_scenario_demands_from_str(xml).expect("parse");
        assert_eq!(parsed.pressure_envelopes.len(), 1);
        let env = &parsed.pressure_envelopes[0];
        assert_eq!(env.node_id, "sink_24");
        assert!(env.lower_bar.is_some());
        assert!(env.upper_bar.is_some());
        assert!(
            !parsed
                .pressure_envelopes
                .iter()
                .any(|e| e.node_id == "sink_109"),
            "slack excluded from envelopes"
        );
    }

    #[test]
    fn test_apply_scenario_pressure_envelopes_merges_net_bounds() {
        use crate::graph::Node;

        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "sink_24".into(),
            x: 0.0,
            y: 0.0,
            lon: None,
            lat: None,
            height_m: 0.0,
            pressure_lower_bar: Some(35.0),
            pressure_upper_bar: Some(60.0),
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });

        let scenario = ScenarioDemands {
            scenario_id: None,
            demands: HashMap::new(),
            pressure_slack: None,
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: vec![ScenarioPressureEnvelope {
                node_id: "sink_24".into(),
                lower_bar: Some(40.0),
                upper_bar: Some(55.0),
            }],
        };

        apply_scenario_pressure_envelopes(&mut net, &scenario);
        let node = net.nodes().find(|n| n.id == "sink_24").expect("node");
        assert_eq!(node.pressure_lower_bar, Some(40.0));
        assert_eq!(node.pressure_upper_bar, Some(55.0));
        assert!(net.scenario_pressure_envelope_nodes.contains("sink_24"));
    }

    #[test]
    #[serial]
    fn test_transport_minimal_anchors_skips_enrich() {
        let net_path = crate::workspace::data_dir().join("GasLib-582.net");
        let scn_path = crate::workspace::data_dir().join("Nominations-582-v2-20211129/nomination_mild_618.scn");
        if !net_path.exists() || !scn_path.exists() {
            eprintln!("skip: 582 mild_618 data missing");
            return;
        }
        unsafe { std::env::set_var("GAZFLOW_TRANSPORT_MINIMAL_ANCHORS", "1") };
        let network = crate::gaslib::load_network(net_path).expect("net");
        let mut scenario = load_scenario_demands(scn_path).expect("scn");
        enrich_scenario_with_balance_hub(&network, &mut scenario);
        assert!(scenario.balance_hubs.is_empty());
        assert!(scenario.junction_anchors.is_empty());
        assert!(scenario.boundary_spine_anchors.is_empty());
        unsafe { std::env::remove_var("GAZFLOW_TRANSPORT_MINIMAL_ANCHORS") };
    }

    #[test]
    #[serial]
    fn test_merge_shortpipe_boundary_demands() {
        use crate::graph::{ConnectionKind, GasNetwork, Node, Pipe};

        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "sink_122".into(),
            ..Default::default()
        });
        net.add_node(Node {
            id: "source_10".into(),
            ..Default::default()
        });
        net.add_pipe(Pipe {
            id: "shortPipe_55".into(),
            from: "sink_122".into(),
            to: "source_10".into(),
            kind: ConnectionKind::ShortPipe,
            ..Default::default()
        });
        unsafe { std::env::set_var("GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES", "1") };
        let mut demands = HashMap::from([
            ("sink_122".into(), -10.4),
            ("source_10".into(), 0.0),
        ]);
        merge_shortpipe_boundary_demands(&net, &mut demands);
        assert_eq!(demands.get("sink_122"), Some(&-10.4));
        assert!(!demands.contains_key("source_10"));
        unsafe { std::env::remove_var("GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES") };
    }

    #[test]
    #[serial]
    fn test_boundary_active_envelopes_flags() {
        unsafe {
            std::env::set_var("GAZFLOW_SCENARIO_BOUNDARY_ACTIVE_ENVELOPES", "1");
            std::env::remove_var("GAZFLOW_SCENARIO_PRESSURE_ENVELOPES");
            std::env::remove_var("GAZFLOW_SCENARIO_PRESSURE_IN_NEWTON");
            std::env::remove_var("GAZFLOW_SCENARIO_PRESSURE_PENALTY_WEIGHT");
        }
        assert!(scenario_boundary_active_envelopes_enabled());
        assert!(scenario_pressure_envelopes_enabled());
        assert!(scenario_pressure_in_newton_enabled());
        assert!((scenario_pressure_penalty_weight() - 1.0).abs() < 1e-12);
        assert!(!scenario_boundary_partial_accept_enabled());
        unsafe {
            std::env::remove_var("GAZFLOW_SCENARIO_BOUNDARY_ACTIVE_ENVELOPES");
        }
    }

    #[test]
    #[serial]
    fn test_compressor_decision_variables_flag_defaults_off() {
        unsafe { std::env::remove_var("GAZFLOW_COMPRESSOR_DECISION_VARIABLES") };
        assert!(!compressor_decision_variables_enabled());
        unsafe { std::env::set_var("GAZFLOW_COMPRESSOR_DECISION_VARIABLES", "true") };
        assert!(compressor_decision_variables_enabled());
        unsafe { std::env::remove_var("GAZFLOW_COMPRESSOR_DECISION_VARIABLES") };
    }

    #[test]
    fn test_detect_shortpipe_boundary_pairs() {
        use crate::graph::{ConnectionKind, GasNetwork, Node, Pipe};

        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "sink_122".into(),
            ..Default::default()
        });
        net.add_node(Node {
            id: "source_10".into(),
            ..Default::default()
        });
        net.add_pipe(Pipe {
            id: "shortPipe_55".into(),
            from: "sink_122".into(),
            to: "source_10".into(),
            kind: ConnectionKind::ShortPipe,
            ..Default::default()
        });
        let pairs = detect_shortpipe_boundary_pairs(&net);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].sink_id, "sink_122");
        assert_eq!(pairs[0].source_id, "source_10");
    }

    #[test]
    #[serial]
    fn test_mild_618_balance_hub_is_sink_2() {
        unsafe { std::env::remove_var("GAZFLOW_TRANSPORT_MINIMAL_ANCHORS") };
        let net_path = crate::workspace::data_dir().join("GasLib-582.net");
        let scn_path = crate::workspace::data_dir().join("Nominations-582-v2-20211129/nomination_mild_618.scn");
        if !net_path.exists() || !scn_path.exists() {
            eprintln!("skip: 582 mild_618 data missing");
            return;
        }
        let network = crate::gaslib::load_network(net_path).expect("net");
        let mut scenario = load_scenario_demands(scn_path).expect("scn");
        enrich_scenario_with_balance_hub(&network, &mut scenario);
        let hub = scenario
            .balance_hubs
            .first()
            .expect("balance hub");
        assert_eq!(hub.node_id, "sink_2");
        assert!(
            scenario.balance_hubs.iter().any(|h| h.node_id == "sink_96"),
            "second hub should include sink_96, got {:?}",
            scenario
                .balance_hubs
                .iter()
                .map(|h| &h.node_id)
                .collect::<Vec<_>>()
        );
        assert!(
            scenario
                .boundary_spine_anchors
                .iter()
                .any(|a| a.node_id == "source_17"),
            "spine anchor should include source_17, got {:?}",
            scenario
                .boundary_spine_anchors
                .iter()
                .map(|a| &a.node_id)
                .collect::<Vec<_>>()
        );
        assert!(
            scenario
                .junction_anchors
                .iter()
                .any(|a| a.node_id == "innode_381"),
            "junction anchor should include innode_381, got {:?}",
            scenario
                .junction_anchors
                .iter()
                .map(|a| &a.node_id)
                .collect::<Vec<_>>()
        );
        assert!(
            scenario.junction_anchors.len() >= 3,
            "expected mixed + exit-hub junctions, got {:?}",
            scenario
                .junction_anchors
                .iter()
                .map(|a| &a.node_id)
                .collect::<Vec<_>>()
        );
        assert!(
            scenario.junction_anchors.iter().any(|a| {
                matches!(
                    a.node_id.as_str(),
                    "innode_314" | "innode_315" | "innode_331"
                )
            }),
            "exit-hub junction expected, got {:?}",
            scenario
                .junction_anchors
                .iter()
                .map(|a| &a.node_id)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_units_scn_to_si() {
        let v1 = convert_flow_to_m3_per_s(1.0, Some("1000m_cube_per_hour"));
        let v2 = convert_flow_to_m3_per_s(3600.0, Some("m_cube_per_hour"));
        let v3 = convert_flow_to_m3_per_s(1.0, Some("m_cube_per_second"));

        assert!((v1 - (1000.0 / 3600.0)).abs() < 1e-12);
        assert!((v2 - 1.0).abs() < 1e-12);
        assert!((v3 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_m3_per_s_to_scn_flow_units() {
        let q = 1.0;
        assert!((m3_per_s_to_scn_flow(q, Some("1000m_cube_per_hour")) - 3.6).abs() < 1e-12);
        assert!((m3_per_s_to_scn_flow(q, Some("m_cube_per_hour")) - 3600.0).abs() < 1e-12);
        assert!((m3_per_s_to_scn_flow(q, Some("m_cube_per_second")) - 1.0).abs() < 1e-12);
        assert!((m3_per_s_to_scn_flow(q, None) - 3.6).abs() < 1e-12);
    }

    #[test]
    fn test_replace_flow_values_preserves_native_unit() {
        let xml_1000 = r#"<node type="exit" id="e1">
      <flow bound="lower" value="100.00" unit="1000m_cube_per_hour"/>
      <flow bound="upper" value="100.00" unit="1000m_cube_per_hour"/>
    </node>"#;
        let patched = replace_flow_values_in_node_block(xml_1000, -25.0);
        assert!(patched.contains(r#"unit="1000m_cube_per_hour""#));
        assert!(patched.contains(r#"value="90.0000""#));

        let xml_m3h = r#"<node type="exit" id="e2">
      <flow bound="both" value="36000.00" unit="m_cube_per_hour"/>
    </node>"#;
        let patched = replace_flow_values_in_node_block(xml_m3h, -10.0);
        assert!(patched.contains(r#"unit="m_cube_per_hour""#));
        assert!(patched.contains(r#"value="36000.0000""#));

        let xml_m3s = r#"<node type="exit" id="e3">
      <flow bound="both" value="5.00" unit="m_cube_per_second"/>
    </node>"#;
        let patched = replace_flow_values_in_node_block(xml_m3s, -2.5);
        assert!(patched.contains(r#"unit="m_cube_per_second""#));
        assert!(patched.contains(r#"value="2.5000""#));

        let xml_default = r#"<node type="exit" id="e4">
      <flow bound="both" value="90.00"/>
    </node>"#;
        let patched = replace_flow_values_in_node_block(xml_default, -25.0);
        assert!(!patched.contains("unit="));
        assert!(patched.contains(r#"value="90.0000""#));
    }
}
