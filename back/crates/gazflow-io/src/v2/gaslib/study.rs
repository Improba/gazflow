//! Hypothèses d'étude « tout ouvert » pour un réseau GasLib sans commandes publiées.
//!
//! Rien de ce qui est construit ici n'est une donnée publiée : les fichiers GasLib de très
//! grands réseaux (GasLib-4197) ne fournissent ni commande par station et par régulateur, ni
//! pression de référence, ni gaz pour les nœuds qui injectent sans être des sources. Chaque
//! fonction nomme son hypothèse ; l'appelant doit la reprendre dans son rapport d'étude.

use super::super::ImportError;
use gazflow_core::network::{
    Element, Network, RegulationControl, Resistance, SimulationConditions, StationControl,
    regulation::ServiceControl,
};
use gazflow_core::gas::eos::Eos;
use gazflow_core::units::Pressure;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Commandes de l'hypothèse « tout ouvert ».
#[derive(Clone, Debug, Default)]
pub struct AllOpenCommands {
    /// Stations de compression : toutes en by-pass interne.
    pub stations: BTreeMap<String, StationControl>,
    /// Régulateurs : by-pass interne s'il est déclaré, sinon grand ouvert sans consigne.
    pub regulation: BTreeMap<String, RegulationControl>,
    /// Régulateurs sans by-pass déclaré, laissés en service sans consigne (grand ouverts).
    pub regulators_open_without_setpoint: Vec<String>,
    /// Stations arrêtées parce qu'un chemin externe sans perte relie déjà leurs ports.
    pub stations_stopped_lossless_path: Vec<String>,
}

/// Hypothèse d'étude « tout ouvert » : aucune vanne fermée, toutes les stations de compression
/// en by-pass, tous les régulateurs en by-pass ou grand ouverts sans consigne.
///
/// Une station sans by-pass interne déclaré ne peut pas être ouverte sans invention de données
/// (configuration, consigne) : elle est refusée avec son identifiant.
pub fn all_open_commands(network: &Network) -> Result<AllOpenCommands, ImportError> {
    let mut commands = AllOpenCommands::default();
    for element in &network.elements {
        match element {
            Element::CompressorStation { link, limits, .. } => {
                if limits.internal_bypass_required != Some(true) {
                    return Err(ImportError::new(
                        &link.id,
                        "stations",
                        "all-open study requires a declared internal bypass",
                    ));
                }
                commands
                    .stations
                    .insert(link.id.clone(), StationControl::ForcedBypass);
            }
            Element::Regulator { link, limits, .. } => {
                let command = if limits.internal_bypass_required == Some(true) {
                    RegulationControl::ForcedBypass
                } else {
                    commands
                        .regulators_open_without_setpoint
                        .push(link.id.clone());
                    RegulationControl::InService(ServiceControl::default())
                };
                commands.regulation.insert(link.id.clone(), command);
            }
            _ => {}
        }
    }
    commands.stop_stations_shorted_by_lossless_path(network);
    Ok(commands)
}

fn lossless(element: &Element) -> bool {
    match element {
        Element::Valve { .. } | Element::ShortPipe { .. } => true,
        Element::Resistor { resistance, .. } => match resistance {
            Resistance::Drag { zeta, .. } => *zeta == 0.0,
            Resistance::FixedLoss { pressure_loss_pa } => *pressure_loss_pa == 0.0,
        },
        _ => false,
    }
}

impl AllOpenCommands {
    /// Une station en by-pass dont les deux ports sont déjà reliés par un chemin externe sans
    /// perte (vannes ouvertes, raccords courts, régulateurs en by-pass) a une circulation
    /// indéterminée : le noyau la refuse. Hypothèse d'étude : elle est arrêtée (le gaz passe par
    /// le chemin externe, sans perte comme son by-pass). Seuls les éléments sans perte comptent
    /// comme chemin : deux stations en parallèle sans chemin externe restent en by-pass.
    fn stop_stations_shorted_by_lossless_path(&mut self, network: &Network) {
        let index: BTreeMap<&str, usize> = network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let mut stations: Vec<&gazflow_core::network::Link> = network
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::CompressorStation { link, .. } => Some(link),
                _ => None,
            })
            .collect();
        stations.sort_by(|a, b| a.id.cmp(&b.id));
        fn root(parent: &mut [usize], mut node: usize) -> usize {
            while parent[node] != node {
                parent[node] = parent[parent[node]];
                node = parent[node];
            }
            node
        }
        let mut lossless_links: Vec<(usize, usize)> = Vec::new();
        for element in &network.elements {
            let link = element.link();
            let bypassed_regulator = matches!(element, Element::Regulator { .. })
                && self.regulation.get(&link.id) == Some(&RegulationControl::ForcedBypass);
            if lossless(element) || bypassed_regulator {
                lossless_links.push((index[link.from.as_str()], index[link.to.as_str()]));
            }
        }
        let mut parent: Vec<usize> = (0..network.nodes.len()).collect();
        for &(a, b) in &lossless_links {
            let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
            parent[ra] = rb;
        }
        for link in stations {
            let (ra, rb) = (
                root(&mut parent, index[link.from.as_str()]),
                root(&mut parent, index[link.to.as_str()]),
            );
            if ra == rb {
                self.stations
                    .insert(link.id.clone(), StationControl::Stopped);
                self.stations_stopped_lossless_path.push(link.id.clone());
            }
        }
    }
}

impl AllOpenCommands {
    /// Applique les commandes : vannes toutes ouvertes (aucun élément fermé) et commandes
    /// de stations et de régulateurs de l'hypothèse « tout ouvert ».
    pub fn apply(&self, conditions: &mut SimulationConditions) {
        conditions.closed_elements.clear();
        conditions.bypass_directions.clear();
        conditions.stations = self.stations.clone();
        conditions.regulation = self.regulation.clone();
    }
}

fn adjacency(network: &Network) -> BTreeMap<&str, Vec<&str>> {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = network
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), Vec::new()))
        .collect();
    for element in &network.elements {
        let link = element.link();
        adjacency
            .entry(link.from.as_str())
            .or_default()
            .push(link.to.as_str());
        adjacency
            .entry(link.to.as_str())
            .or_default()
            .push(link.from.as_str());
    }
    adjacency
}

/// Composantes connexes du réseau tout ouvert (tout élément relie ses deux nœuds), triées par
/// identifiant de nœud.
pub fn open_components(network: &Network) -> Vec<Vec<String>> {
    let adjacency = adjacency(network);
    let mut seen = BTreeSet::new();
    let mut components = Vec::new();
    for &root in adjacency.keys() {
        if !seen.insert(root) {
            continue;
        }
        let mut queue = vec![root];
        let mut component = Vec::new();
        while let Some(node) = queue.pop() {
            component.push(node.to_owned());
            for &next in &adjacency[node] {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        component.sort();
        components.push(component);
    }
    components
}

/// Hypothèse d'étude : une pression de référence par composante connexe, posée à la source de
/// plus fort débit nominé de la composante (départage par identifiant), à la borne supérieure
/// publiée de pression de ce nœud. Une composante sans source nominée ou sans borne publiée est
/// refusée plutôt que complétée par une valeur inventée.
///
/// `source_flows_kg_s` donne le débit massique nominé de chaque source (positif en injection).
pub fn reference_pressures(
    network: &Network,
    source_flows_kg_s: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, Pressure>, ImportError> {
    let nodes: BTreeMap<_, _> = network.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut anchors = BTreeMap::new();
    for component in open_components(network) {
        let anchor = component
            .iter()
            .filter(|id| network.gas_sources.contains_key(id.as_str()))
            .filter_map(|id| Some((id, *source_flows_kg_s.get(id.as_str())?)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(id, _)| id)
            .ok_or_else(|| {
                ImportError::new(&component[0], "pressure", "component without a nominated source")
            })?;
        let pressure = nodes[anchor.as_str()]
            .pressure_bounds_pa_abs
            .max
            .ok_or_else(|| {
                ImportError::new(anchor, "pressure", "no published upper pressure bound")
            })?;
        anchors.insert(anchor.clone(), pressure);
    }
    Ok(anchors)
}

/// Hypothèse d'étude : chaque nœud donné reprend le gaz de la source la plus proche en distance
/// de graphe (nombre d'éléments, tout élément étant franchissable), départage par identifiant de
/// source. Renvoie `nœud -> source`, au format de `QualityInput::injection_gas`.
pub fn nearest_source_gas<'a>(
    network: &Network,
    injectors: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>, ImportError> {
    let adjacency = adjacency(network);
    let mut best: BTreeMap<&str, (usize, &str)> = BTreeMap::new();
    for source in network.gas_sources.keys() {
        let mut dist: BTreeMap<&str, usize> = BTreeMap::from([(source.as_str(), 0)]);
        let mut queue = VecDeque::from([source.as_str()]);
        while let Some(node) = queue.pop_front() {
            let d = dist[node];
            for &next in adjacency.get(node).into_iter().flatten() {
                if !dist.contains_key(next) {
                    dist.insert(next, d + 1);
                    queue.push_back(next);
                }
            }
        }
        for (node, d) in dist {
            let candidate = (d, source.as_str());
            best.entry(node)
                .and_modify(|current| *current = (*current).min(candidate))
                .or_insert(candidate);
        }
    }
    injectors
        .into_iter()
        .map(|id| {
            let (_, source) = best.get(id).ok_or_else(|| {
                ImportError::new(id, "injection_gas", "no gas source reaches this node")
            })?;
            Ok((id.to_owned(), (*source).to_owned()))
        })
        .collect()
}

/// Nœuds qui injectent sans être des sources : tout nœud dont l'injection nominée est positive
/// (masse ou volume normal), hors sources.
pub fn non_source_injectors(network: &Network, conditions: &SimulationConditions) -> Vec<String> {
    let mut ids: BTreeSet<&str> = conditions
        .mass_injection_kg_s
        .iter()
        .filter(|(_, flow)| flow.kg_per_second() > 0.0)
        .map(|(id, _)| id.as_str())
        .collect();
    ids.extend(
        conditions
            .normal_volume_flow
            .iter()
            .filter(|(_, flow)| flow.cubic_metres_per_second() > 0.0)
            .map(|(id, _)| id.as_str()),
    );
    ids.into_iter()
        .filter(|id| !network.gas_sources.contains_key(*id))
        .map(str::to_owned)
        .collect()
}

/// Étude GasLib « tout ouvert » à gaz décrit par grandeurs globales : toutes les hypothèses
/// d'étude de ce module, assemblées pour une nomination publiée.
#[derive(Clone, Debug)]
pub struct AllOpenGlobalGasCase {
    pub network: Network,
    pub conditions: SimulationConditions,
    pub commands: AllOpenCommands,
    /// Nœud non source qui injecte -> source dont il reprend le gaz (hypothèse d'étude).
    pub injection_gas: BTreeMap<String, String>,
    /// Nœud de référence de chaque composante -> pression posée (hypothèse d'étude).
    pub anchors: BTreeMap<String, Pressure>,
    /// Débit nominé (kg/s, positif en injection) retiré de chaque nœud d'ancre : à comparer au
    /// débit que le calcul y trouve (`net_injection_kg_s`), l'écart étant le déséquilibre de
    /// la nomination de sa composante.
    pub anchor_nominated_kg_s: BTreeMap<String, f64>,
    pub temperature: gazflow_core::units::Temperature,
    /// Hypothèses d'étude, une phrase chacune, à reprendre dans le rapport.
    pub assumptions: Vec<String>,
}

/// Charge un réseau GasLib sans composition (`.net`, `.cs`) et sa nomination (`.scn`) et pose
/// les hypothèses « tout ouvert », « gaz des injections hors sources » et « pression de
/// référence par composante ». Les débits nominés ne sont jamais annulés, sauf celui d'un
/// nœud ancré qui absorbe le bilan de sa composante.
pub fn all_open_global_gas_case(
    net: &std::path::Path,
    cs: &std::path::Path,
    scn: &std::path::Path,
) -> Result<AllOpenGlobalGasCase, ImportError> {
    let (source, nomination) = super::load_case(net, Some(cs), scn)?;
    // Débits des sources : leur masse volumique normale publiée. Aucune densité commune : les
    // soutirages des sorties restent des débits en volume normal.
    let densities = super::FlowDensities {
        common_kg_m3: None,
        by_id_kg_m3: source
            .network
            .gas_sources
            .iter()
            .filter_map(|(id, gas)| Some((id.clone(), gas.normal_density_kg_m3?)))
            .collect(),
    };
    // ASSUMPTION: les bornes de débit en volume des nœuds et des ouvrages sont converties à la
    // masse volumique normale du méthane pur (GERG-2008, 273,15 K, 101 325 Pa), comme le banc
    // passif. Seules ces bornes en dépendent : les nominations restent en volume normal.
    let methane_density = gazflow_core::gas::eos::Gerg2008
        .evaluate(
            Pressure::from_pascals(101_325.0).map_err(|why| ImportError::new("network", "density", why.to_string()))?,
            gazflow_core::units::Temperature::from_kelvin(273.15)
                .map_err(|why| ImportError::new("network", "density", why.to_string()))?,
            &gazflow_core::gas::composition::Composition::pure(
                gazflow_core::gas::composition::Component::Methane,
            ),
        )
        .map_err(|why| ImportError::new("network", "density", why.to_string()))?
        .values
        .density_kg_m3;
    let bounds_densities = super::FlowDensities {
        common_kg_m3: Some(methane_density),
        by_id_kg_m3: densities.by_id_kg_m3.clone(),
    };
    let network = source.to_mass_flow_network(&bounds_densities)?;
    let commands = all_open_commands(&network)?;
    // Débits des sources seules : les soutirages en volume des sorties n'ont pas de densité
    // de conversion à ce stade.
    let mut sources_only = nomination.clone();
    sources_only
        .boundaries
        .retain(|id, _| network.gas_sources.contains_key(id.as_str()));
    let source_flows: BTreeMap<String, f64> = sources_only
        .to_mass_flows(&network, &densities)?
        .into_iter()
        .filter_map(|(id, flow)| Some((id, flow.fixed_kg_s?.kg_per_second())))
        .collect();
    let anchors = reference_pressures(&network, &source_flows)?;
    let anchor_nominated_kg_s: BTreeMap<String, f64> = anchors
        .keys()
        .map(|id| (id.clone(), source_flows.get(id).copied().unwrap_or(0.0)))
        .collect();
    // Le débit nominé d'un nœud ancré est retiré : le nœud absorbe le bilan de sa composante.
    let mut nomination = nomination;
    for id in anchors.keys() {
        nomination.boundaries.remove(id);
    }
    let mut conditions =
        nomination.to_simulation_conditions(&network, &densities, anchors.clone())?;
    commands.apply(&mut conditions);
    let injectors = non_source_injectors(&network, &conditions);
    let injection_gas = nearest_source_gas(&network, injectors.iter().map(String::as_str))?;
    let temperature = network
        .gas_sources
        .values()
        .find_map(|gas| gas.temperature_k)
        .ok_or_else(|| {
            ImportError::new("network", "temperature", "no published gas temperature")
        })?;
    let assumptions = vec![
        format!(
            "ASSUMPTION flow bounds of nodes and elements are converted from normal volume to mass at the normal density of pure methane under GERG-2008 ({methane_density:.6} kg/m3 at 273.15 K, 101325 Pa); nominations stay in normal volume and are not affected"
        ),
        format!(
            "ASSUMPTION all-open commands (not published data): every valve open, {} compressor stations in internal bypass, {} stations stopped because a lossless external path already joins their ports, {} regulators in internal bypass, {} regulators left open without setpoint",
            commands.stations.len() - commands.stations_stopped_lossless_path.len(),
            commands.stations_stopped_lossless_path.len(),
            commands.regulation.len() - commands.regulators_open_without_setpoint.len(),
            commands.regulators_open_without_setpoint.len()
        ),
        format!(
            "ASSUMPTION one reference pressure per connected component, at the source of largest nominated flow, at its published upper pressure bound: {} anchors, whose nominated flow absorbs the component balance",
            anchors.len()
        ),
        format!(
            "ASSUMPTION injection gas: {} non-source injecting nodes take the gas of the nearest source by graph distance (ties by identifier); no nominated flow is cancelled",
            injection_gas.len()
        ),
    ];
    Ok(AllOpenGlobalGasCase {
        network,
        conditions,
        commands,
        injection_gas,
        anchors,
        anchor_nominated_kg_s,
        temperature,
        assumptions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> Network {
        let link = |id: &str, a: &str, b: &str| {
            serde_json::json!({"id":id,"kind":"pipe","from":a,"to":b,"length_m":1000.0,
                "diameter_m":0.5,"roughness_m":0.0001,"heat_transfer_w_m2_k":0.0})
        };
        let src = serde_json::json!({"molar_mass_kg_mol":0.0186});
        serde_json::from_value(serde_json::json!({
            "nodes":[
                {"id":"s1","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"max":6e6}},
                {"id":"s2","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"max":5e6}},
                {"id":"m","kind":"interior","elevation_m":0.0},
                {"id":"x","kind":"exit","elevation_m":0.0},
                {"id":"y","kind":"exit","elevation_m":0.0},
                {"id":"z1","kind":"entry","elevation_m":0.0,"pressure_bounds_pa_abs":{"max":4e6}},
                {"id":"z2","kind":"exit","elevation_m":0.0}],
            "edges":[link("a","s1","m"),link("b","s2","m"),link("c","m","x"),link("d","x","y"),
                     link("e","z1","z2")],
            "gas_sources":{"s1":src,"s2":src,"z1":src}
        }))
        .unwrap()
    }

    #[test]
    fn nearest_source_breaks_ties_by_identifier() {
        let network = network();
        let gas = nearest_source_gas(&network, ["m", "x", "y", "z2"]).unwrap();
        assert_eq!(gas["m"], "s1", "equal distance: smaller identifier");
        assert_eq!(gas["x"], "s1");
        assert_eq!(gas["y"], "s1");
        assert_eq!(gas["z2"], "z1");
    }

    #[test]
    fn one_reference_pressure_per_component_at_the_largest_source() {
        let network = network();
        let flows = BTreeMap::from([("s1".into(), 10.0), ("s2".into(), 30.0), ("z1".into(), 1.0)]);
        let anchors = reference_pressures(&network, &flows).unwrap();
        assert_eq!(anchors.keys().map(String::as_str).collect::<Vec<_>>(), ["s2", "z1"]);
        assert_eq!(anchors["s2"].pascals(), 5e6);
    }
}
