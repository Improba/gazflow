//! Structural reduction for the stationary passive model (D13).
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::elements::active::ActiveMode;
use crate::elements::regulator::{PressureBranch, RegulatorMode};
use crate::elements::station::law::compression_target_below_suction;
use crate::network::{
    Element, Network, NetworkError, RegulationControl, Resistance, SimulationConditions,
    StationBypassCharacteristic, StationControl,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StructureError {
    #[error(transparent)]
    Network(#[from] NetworkError),
    #[error("{objects:?}: {reason}")]
    IllPosed {
        objects: Vec<String>,
        reason: &'static str,
    },
    #[error("flow reconstruction requires one finite retained flow per retained element")]
    InvalidFlow,
}

impl StructureError {
    pub fn objects(&self) -> Vec<String> {
        match self {
            Self::Network(e) => vec![e.object.clone()],
            Self::IllPosed { objects, .. } => objects.clone(),
            Self::InvalidFlow => Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct PassiveStructure {
    pub groups: Vec<Vec<usize>>,
    pub node_group: Vec<usize>,
    pub retained: Vec<usize>,
    pub contracted: Vec<usize>,
    pub closed: Vec<usize>,
    /// Automatic devices with both ports in the same contracted point.
    pub zero_active: Vec<usize>,
    pub fixed_pressure_pa: BTreeMap<usize, f64>,
    pub injection_kg_s: Vec<f64>,
    /// Non-tree lossless edges. Only their independent circulation is undetermined.
    pub zero_circulation: Vec<usize>,
    endpoints: Vec<(usize, usize)>,
    tree: Vec<Vec<(usize, usize)>>,
    anchor: Vec<Option<usize>>,
}

/// Temporary pressure references by normalized pressure column.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FloatingState {
    pub anchors: BTreeMap<usize, f64>,
}

#[derive(Clone)]
pub(crate) struct Partition(Vec<usize>);

impl Partition {
    pub(crate) fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    pub(crate) fn root(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    pub(crate) fn join(&mut self, x: usize, y: usize) -> bool {
        let a = self.root(x);
        let b = self.root(y);
        self.0[b] = a;
        a != b
    }
}

fn lossless(e: &Element) -> bool {
    match e {
        Element::Valve { .. } | Element::ShortPipe { .. } => true,
        Element::Resistor { resistance, .. } => match resistance {
            Resistance::Drag { zeta, .. } => *zeta == 0.0,
            Resistance::FixedLoss { pressure_loss_pa } => *pressure_loss_pa == 0.0,
        },
        _ => false,
    }
}

fn is_forced_open_station_bypass(element: &Element, conditions: &SimulationConditions) -> bool {
    matches!(element, Element::CompressorStation { link, limits, equipment: Some(equipment), .. }
        if limits.internal_bypass_required == Some(true)
            && equipment.bypass_characteristic == StationBypassCharacteristic::GasLibOpenValve
            && matches!(conditions.stations.get(&link.id), Some(StationControl::ForcedBypass)))
}

pub(crate) fn with_forced_closures(conditions: &SimulationConditions) -> Cow<'_, SimulationConditions> {
    let mut effective = Cow::Borrowed(conditions);
    for (id, command) in &conditions.regulation {
        if matches!(command, RegulationControl::ForcedClosed)
            && !conditions.closed_elements.contains(id)
        {
            effective.to_mut().closed_elements.insert(id.clone());
        }
    }
    for (id, command) in &conditions.stations {
        if matches!(command, StationControl::Stopped) && !conditions.closed_elements.contains(id) {
            effective.to_mut().closed_elements.insert(id.clone());
        }
    }
    effective
}

fn active(element: &Element) -> bool {
    matches!(
        element,
        Element::Regulator { .. } | Element::CheckValve { .. } | Element::CvValve { .. }
    )
}

fn pressure_setpoint_without_droop(
    element: &Element,
    conditions: &SimulationConditions,
) -> Option<crate::units::Pressure> {
    let Element::Regulator {
        link,
        pressure_set_pa_abs,
        ..
    } = element
    else {
        return None;
    };
    match conditions.regulation.get(&link.id) {
        None => *pressure_set_pa_abs,
        Some(RegulationControl::InService(service)) if service.droop_pa_per_kg_s == 0.0 => {
            service.pressure_setpoint_pa_abs.or(*pressure_set_pa_abs)
        }
        _ => None,
    }
}

pub fn build(
    n: &Network,
    conditions: &SimulationConditions,
) -> Result<PassiveStructure, StructureError> {
    build_with_mode(n, conditions, BuildMode::Steady)
}

#[cfg(feature = "nlp-ipopt")]
pub(crate) fn build_for_optimization(
    network: &Network,
    conditions: &SimulationConditions,
) -> Result<PassiveStructure, StructureError> {
    build_with_mode(network, conditions, BuildMode::Adjustable)
}

/// Retained pipe inventories supply pressure references through transient storage.
pub(crate) fn build_transient(
    n: &Network,
    conditions: &SimulationConditions,
    contract_bypasses: bool,
) -> Result<PassiveStructure, StructureError> {
    build_with_mode(n, conditions, BuildMode::Transient { contract_bypasses })
}

enum BuildMode {
    Steady,
    #[cfg(feature = "nlp-ipopt")]
    Adjustable,
    Transient {
        contract_bypasses: bool,
    },
}

fn build_with_mode(
    n: &Network,
    conditions: &SimulationConditions,
    mode: BuildMode,
) -> Result<PassiveStructure, StructureError> {
    let transient = matches!(mode, BuildMode::Transient { .. });
    let contract_bypasses = matches!(
        mode,
        BuildMode::Transient {
            contract_bypasses: true
        }
    );
    #[cfg(feature = "nlp-ipopt")]
    let adjustable_controls = matches!(mode, BuildMode::Adjustable);
    #[cfg(not(feature = "nlp-ipopt"))]
    let adjustable_controls = false;
    let c = with_forced_closures(conditions);
    if transient || adjustable_controls {
        n.validate_unanchored_boundaries(&c)?;
    } else {
        n.validate_simulation(&c)?;
    }
    let count = n.nodes.len();
    let ids: BTreeMap<_, _> = n
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut partition = Partition::new(count);
    let mut tree = vec![vec![]; count];
    let mut retained = Vec::new();
    let mut closed = Vec::new();
    let mut contracted = Vec::new();
    let mut zero_circulation = Vec::new();
    let mut station_bypasses = Vec::new();
    let endpoints: Vec<_> = n
        .elements
        .iter()
        .map(|e| (ids[e.link().from.as_str()], ids[e.link().to.as_str()]))
        .collect();
    // Select the spanning tree by stable element ID, also after input permutations.
    let mut order: Vec<_> = (0..n.elements.len()).collect();
    order.sort_by_key(|&i| &n.elements[i].link().id);
    for i in order {
        let e = &n.elements[i];
        let (a, b) = endpoints[i];
        if c.closed_elements.contains(&e.link().id) {
            if transient && matches!(e, Element::Pipe { .. }) {
                return Err(StructureError::IllPosed {
                    objects: vec![e.link().id.clone()],
                    reason: "isolate a physical pipe by closing its terminal valves to retain its inventory",
                });
            }
            closed.push(i);
        } else if lossless(e)
            || matches!(
                c.regulation.get(&e.link().id),
                Some(RegulationControl::ForcedBypass | RegulationControl::DirectedBypass { .. })
            )
        {
            contracted.push(i);
            if partition.join(a, b) {
                tree[a].push((b, i));
                tree[b].push((a, i));
            } else {
                zero_circulation.push(i);
            }
        } else if contract_bypasses && is_forced_open_station_bypass(e, &c) {
            station_bypasses.push(i);
        } else if active(e)
            || matches!(
                e,
                Element::Pipe { .. } | Element::Resistor { .. } | Element::CompressorStation { .. }
            )
        {
            retained.push(i);
        } else {
            return Err(StructureError::IllPosed {
                objects: vec![e.link().id.clone()],
                reason: "element requires the active hydraulic model",
            });
        }
    }
    if !station_bypasses.is_empty() {
        let mut candidate = partition.clone();
        // Keep the explicit rank and circulation checks when a retained element can
        // contribute an additional lossless path or change its pressure relation.
        let pipes_only = retained
            .iter()
            .all(|&i| matches!(n.elements[i], Element::Pipe { .. }));
        let is_forest = pipes_only
            && station_bypasses.iter().all(|&i| {
                let (a, b) = endpoints[i];
                candidate.join(a, b)
            });
        let mut anchors = BTreeSet::new();
        let anchors_distinct = is_forest
            && c.pressure_pa_abs
                .keys()
                .all(|id| anchors.insert(candidate.root(ids[id.as_str()])));
        let referenced = anchors_distinct && {
            // A detached bypass tree cannot determine its absolute pressure.
            let mut components = candidate.clone();
            for &i in &retained {
                let (a, b) = endpoints[i];
                components.join(a, b);
            }
            let references: BTreeSet<_> = anchors
                .iter()
                .copied()
                .chain(retained.iter().map(|&i| endpoints[i].0))
                .map(|node| components.root(node))
                .collect();
            (0..count).all(|node| references.contains(&components.root(node)))
        };
        if referenced {
            partition = candidate;
            for i in station_bypasses {
                let (a, b) = endpoints[i];
                tree[a].push((b, i));
                tree[b].push((a, i));
                contracted.push(i);
            }
        } else {
            retained.extend(station_bypasses);
            retained.sort_by_key(|&i| &n.elements[i].link().id);
        }
    }
    let mut by_root: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for i in 0..count {
        by_root.entry(partition.root(i)).or_default().push(i);
    }
    let groups: Vec<_> = by_root.into_values().collect();
    let mut node_group = vec![0; count];
    let mut anchor: Vec<Option<usize>> = vec![None; groups.len()];
    let mut fixed_pressure_pa = BTreeMap::new();
    let mut injection_kg_s = vec![0.0; groups.len()];
    for (group, nodes) in groups.iter().enumerate() {
        for &idx in nodes {
            let id = &n.nodes[idx].id;
            node_group[idx] = group;
            if let Some(p) = c.pressure_pa_abs.get(id) {
                if c.mass_injection_kg_s.contains_key(id) {
                    return Err(StructureError::IllPosed {
                        objects: vec![id.clone()],
                        reason: "fixed pressure and fixed injection on the same node",
                    });
                }
                if let Some(previous) = anchor[group] {
                    return Err(StructureError::IllPosed {
                        objects: vec![n.nodes[previous].id.clone(), id.clone()],
                        reason: "multiple fixed pressures on a contracted group",
                    });
                }
                anchor[group] = Some(idx);
                fixed_pressure_pa.insert(group, p.pascals());
            }
            if let Some(q) = c.mass_injection_kg_s.get(id) {
                injection_kg_s[group] += q.kg_per_second();
            }
        }
    }
    for &index in &retained {
        let element = &n.elements[index];
        let Element::CompressorStation {
            link,
            limits,
            equipment,
            ..
        } = element
        else {
            continue;
        };
        let (from, to) = endpoints[index];
        let (from_group, to_group) = (node_group[from], node_group[to]);
        let id = &link.id;
        let command = c.stations.get(id);
        let suction = fixed_pressure_pa.get(&from_group).copied();
        let below_suction = !adjustable_controls
            && matches!(command.and_then(StationControl::operation), Some(service)
            if suction.is_some_and(|p| compression_target_below_suction(
                service.setpoint,
                limits.outlet_max_pressure_pa_abs,
                p,
            )));
        let has_bypass = limits.internal_bypass_required == Some(true);
        let bypass =
            matches!(command, Some(StationControl::ForcedBypass)) || (below_suction && has_bypass);
        let stopped_below_suction = below_suction && !has_bypass;
        if from_group == to_group && !stopped_below_suction {
            return Err(StructureError::IllPosed {
                objects: vec![id.clone()],
                reason: if bypass {
                    "indeterminate station bypass circulation across an external lossless path"
                } else {
                    "active station ports take the same pressure in a contracted group"
                },
            });
        }
        if bypass
            && let Some(suction) = suction
            && let Some(&discharge) = fixed_pressure_pa.get(&to_group)
        {
            if suction == discharge {
                return Err(StructureError::IllPosed {
                    objects: vec![id.clone()],
                    reason: "indeterminate bypass flow between separately fixed equal pressures",
                });
            }
            if equipment.as_ref().is_some_and(|equipment| {
                equipment.bypass_characteristic == StationBypassCharacteristic::GasLibOpenValve
            }) {
                return Err(StructureError::IllPosed {
                    objects: vec![id.clone()],
                    reason: "GasLib open bypass requires equal port pressures",
                });
            }
        }
    }
    let mut zero_active = Vec::new();
    retained.retain(|&index| {
        let (from, to) = endpoints[index];
        if node_group[from] == node_group[to] && active(&n.elements[index]) {
            zero_active.push(index);
            false
        } else {
            true
        }
    });
    let structure = PassiveStructure {
        groups,
        node_group,
        retained,
        contracted,
        closed,
        zero_active,
        fixed_pressure_pa,
        injection_kg_s,
        zero_circulation,
        endpoints,
        tree,
        anchor,
    };
    if !adjustable_controls {
        structure.check_free_parallel_sharing(n, &c)?;
    }
    Ok(structure)
}

/// Non-symmetric mass contributions of a retained element, in kg/s.
pub(crate) struct PortTransfer {
    pub discharge: f64,
    pub external_fuel: Option<(usize, f64)>,
}

impl PassiveStructure {
    /// Stations in service in parallel between the same two pressure groups with the same
    /// pressure-type setpoint (outlet, inlet or ratio): the setpoint equations coincide and
    /// nothing fixes how the flow is shared. The result is only meaningful as the explanation
    /// of a singular Jacobian: a station closed by its law would not hold its setpoint.
    pub(crate) fn parallel_station_sharing(
        &self,
        network: &Network,
        conditions: &SimulationConditions,
    ) -> Vec<Vec<(usize, f64)>> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for &index in &self.retained {
            let element = &network.elements[index];
            if !matches!(element, Element::CompressorStation { .. }) {
                continue;
            }
            let id = &element.link().id;
            let Some(service) = conditions.stations.get(id).and_then(StationControl::operation) else {
                continue;
            };
            let Some(setpoint) = service.setpoint.pressure_group() else {
                continue;
            };
            let (from, to) = self.endpoints[index];
            groups
                .entry((self.node_group[from], self.node_group[to], setpoint))
                .or_default()
                .push((index, service.load_sharing.unwrap_or(1.0)));
        }
        let mut groups: Vec<_> = groups
            .into_values()
            .filter(|members| members.len() > 1)
            .map(|mut members| {
                members.sort_unstable_by_key(|&(index, _)| &network.elements[index].link().id);
                members
            })
            .collect();
        groups.sort_unstable_by_key(|members| &network.elements[members[0].0].link().id);
        groups
    }

    fn check_free_parallel_sharing(
        &self,
        network: &Network,
        conditions: &SimulationConditions,
    ) -> Result<(), StructureError> {
        if !self
            .retained
            .iter()
            .any(|&i| matches!(network.elements[i], Element::Regulator { .. }))
        {
            return Ok(());
        }
        let mut incident = vec![vec![]; self.groups.len()];
        for &index in &self.retained {
            let (a, b) = self.endpoints[index];
            incident[self.node_group[a]].push(index);
            incident[self.node_group[b]].push(index);
        }
        // One terminal withdrawal fed only by identical unrestricted pressure
        // controls admits every nonnegative split of the requested total flow.
        for (down, edges) in incident.iter().enumerate() {
            if edges.len() < 2
                || self.injection_kg_s[down] >= 0.0
                || self.fixed_pressure_pa.contains_key(&down)
            {
                continue;
            }
            let signature = |index: usize| {
                let (from, to) = self.endpoints[index];
                let up = self.node_group[from];
                let Element::Regulator {
                    link,
                    limits,
                    differential_bounds_pa,
                    open_loss,
                    ..
                } = &network.elements[index]
                else {
                    return None;
                };
                if self.node_group[to] != down
                    || !link.mass_flow_bounds_kg_s.is_empty()
                    || !differential_bounds_pa.is_empty()
                    || !limits.inlet_loss.is_empty()
                    || !limits.outlet_loss.is_empty()
                    || limits.inlet_min_pressure_pa_abs.is_some()
                    || limits.outlet_max_pressure_pa_abs.is_some()
                    || !open_loss.is_empty()
                {
                    return None;
                }
                if matches!(conditions.regulation.get(&link.id), Some(RegulationControl::InService(service))
                    if service.flow_setpoint_kg_s.is_some() || service.max_flow_kg_s.is_some())
                {
                    return None;
                }
                let setpoint =
                    pressure_setpoint_without_droop(&network.elements[index], conditions)?
                        .pascals();
                (self
                    .fixed_pressure_pa
                    .get(&up)
                    .is_some_and(|&p| p > setpoint))
                .then_some((up, setpoint))
            };
            let first = signature(edges[0]);
            if first.is_some() && edges[1..].iter().all(|&edge| signature(edge) == first) {
                return Err(StructureError::IllPosed {
                    objects: edges
                        .iter()
                        .map(|&i| network.elements[i].link().id.clone())
                        .collect(),
                    reason: "parallel regulators have indeterminate flow sharing at an identical setpoint",
                });
            }
        }
        Ok(())
    }

    /// Reject a converged pressure allocation that admits a local redistribution
    /// of flow between parallel regulators without changing any pressure or balance.
    pub(crate) fn check_solution_parallel_sharing(
        &self,
        network: &Network,
        conditions: &SimulationConditions,
        modes: &BTreeMap<String, ActiveMode>,
        flows: &BTreeMap<String, f64>,
    ) -> Result<(), StructureError> {
        if modes.is_empty() {
            return Ok(());
        }
        #[derive(Default)]
        struct SharingDirections<'a> {
            donors: Vec<&'a str>,
            receivers: Vec<&'a str>,
        }
        let mut parallel = BTreeMap::<_, SharingDirections<'_>>::new();
        for &index in &self.retained {
            let element = &network.elements[index];
            let Element::Regulator {
                link,
                limits,
                differential_bounds_pa,
                ..
            } = element
            else {
                continue;
            };
            let Some(setpoint) = pressure_setpoint_without_droop(element, conditions) else {
                continue;
            };
            if limits.inlet_min_pressure_pa_abs.is_some()
                || limits.outlet_max_pressure_pa_abs.is_some()
                || !differential_bounds_pa.is_empty()
            {
                continue;
            }
            let (mut can_donate, mut can_receive) = match modes.get(&link.id) {
                Some(ActiveMode::Regulator(RegulatorMode::Pressure(
                    PressureBranch::Regulating,
                ))) => (true, true),
                Some(ActiveMode::Regulator(RegulatorMode::ClosingBoundary(
                    PressureBranch::Regulating,
                ))) => (false, true),
                Some(ActiveMode::Regulator(RegulatorMode::FlowPressureBoundary(
                    _,
                    PressureBranch::Regulating,
                ))) => (true, false),
                _ => continue,
            };
            let q = flows[&link.id];
            let bounds = &link.mass_flow_bounds_kg_s;
            can_donate &= q > bounds
                .min
                .map_or(0.0, |minimum| minimum.kg_per_second().max(0.0));
            can_receive &= bounds.max.is_none_or(|maximum| q < maximum.kg_per_second());
            let (from, to) = self.endpoints[index];
            let group = parallel
                .entry((
                    self.node_group[from],
                    self.node_group[to],
                    setpoint.pascals().to_bits(),
                ))
                .or_default();
            if can_donate {
                group.donors.push(&link.id);
            }
            if can_receive {
                group.receivers.push(&link.id);
            }
        }
        for group in parallel.into_values() {
            for donor in group.donors {
                if let Some(receiver) = group.receivers.iter().find(|&&id| id != donor) {
                    return Err(StructureError::IllPosed {
                        objects: vec![donor.to_owned(), (*receiver).to_owned()],
                        reason: "parallel regulators have indeterminate flow sharing at an identical setpoint",
                    });
                }
            }
        }
        Ok(())
    }

    /// Recover lossless flows from nodal balances, signed in each edge's stored orientation.
    pub fn recover_flows(
        &self,
        n: &Network,
        c: &SimulationConditions,
        flows: &mut [f64],
    ) -> Result<Vec<f64>, StructureError> {
        self.recover_flows_with_ports(n, c, flows, &BTreeMap::new())
    }

    pub(crate) fn recover_flows_with_ports(
        &self,
        n: &Network,
        c: &SimulationConditions,
        flows: &mut [f64],
        transfers: &BTreeMap<usize, PortTransfer>,
    ) -> Result<Vec<f64>, StructureError> {
        if flows.len() != self.endpoints.len()
            || self.retained.iter().any(|&i| !flows[i].is_finite())
        {
            return Err(StructureError::InvalidFlow);
        }
        let mut external = vec![0.0; self.node_group.len()];
        let mut port_throughput = vec![0.0; self.node_group.len()];
        for &i in &self.retained {
            let (a, b) = self.endpoints[i];
            let transfer = transfers.get(&i);
            let sent = flows[i];
            let received = transfer.map_or(sent, |ports| ports.discharge);
            external[a] += sent;
            external[b] -= received;
            port_throughput[a] += sent.abs();
            port_throughput[b] += received.abs();
            if let Some((fuel_node, mass)) = transfer.and_then(|ports| ports.external_fuel) {
                external[fuel_node] += mass;
                port_throughput[fuel_node] += mass.abs();
            }
        }
        for &i in self
            .closed
            .iter()
            .chain(&self.contracted)
            .chain(&self.zero_active)
        {
            flows[i] = 0.0;
        }
        let mut injection: Vec<_> = n
            .nodes
            .iter()
            .map(|node| {
                c.mass_injection_kg_s
                    .get(&node.id)
                    .map_or(0.0, |q| q.kg_per_second())
            })
            .collect();
        let mut balance: Vec<_> = injection
            .iter()
            .zip(&external)
            .map(|(q, e)| q - e)
            .collect();
        let mut visited = vec![false; n.nodes.len()];
        for (g, nodes) in self.groups.iter().enumerate() {
            // An unanchored group has one hydraulic balance. Keep its residual
            // at a node carrying external flow, so an idle spur remains at zero.
            let root = self.anchor[g].unwrap_or_else(|| {
                nodes
                    .iter()
                    .copied()
                    .max_by(|&left, &right| {
                        let lhs = port_throughput[left] + injection[left].abs();
                        let rhs = port_throughput[right] + injection[right].abs();
                        lhs.total_cmp(&rhs)
                            .then_with(|| n.nodes[right].id.cmp(&n.nodes[left].id))
                    })
                    .expect("nonempty lossless group")
            });
            visited[root] = true;
            let mut queue = VecDeque::from([root]);
            let mut edges = Vec::new();
            while let Some(parent) = queue.pop_front() {
                for &(child, i) in &self.tree[parent] {
                    if !visited[child] {
                        visited[child] = true;
                        queue.push_back(child);
                        edges.push((parent, child, i));
                    }
                }
            }
            for (p, s, i) in edges.into_iter().rev() {
                flows[i] = if self.endpoints[i].0 == s {
                    balance[s]
                } else {
                    -balance[s]
                };
                balance[p] += balance[s];
            }
            if self.anchor[g].is_some() {
                injection[root] -= balance[root];
            }
        }
        Ok(injection)
    }
}

/// Dulmage-Mendelsohn deficient blocks of a bipartite row/column dependency graph.
#[derive(Debug, PartialEq, Eq)]
pub struct RankDiagnostic {
    pub rank: usize,
    pub free_columns: Vec<usize>,
    pub excess_rows: Vec<usize>,
    pub underdetermined_columns: Vec<usize>,
    pub overdetermined_rows: Vec<usize>,
}

/// Compute a maximum matching and alternating reachable deficient blocks.
/// Row lists contain zero-based column offsets into the supplied matrix.
///
/// # Panics
/// If an internal dependency index does not belong to the matrix.
pub fn structural_rank(rows: &[Vec<usize>], columns: usize) -> RankDiagnostic {
    let mut row_match = vec![None; rows.len()];
    let mut col_match = vec![None; columns];
    for start in 0..rows.len() {
        // Fast path for the common structurally diagonal case.
        if let Some(&j) = rows[start].iter().find(|&&j| col_match[j].is_none()) {
            row_match[start] = Some(j);
            col_match[j] = Some(start);
            continue;
        }
        let mut via = vec![None; columns];
        let mut queue = VecDeque::from([start]);
        'search: while let Some(i) = queue.pop_front() {
            for &j in &rows[i] {
                if via[j].is_some() || row_match[i] == Some(j) {
                    continue;
                }
                via[j] = Some(i);
                if let Some(next) = col_match[j] {
                    queue.push_back(next);
                } else {
                    let mut current = j;
                    loop {
                        let row = via[current].expect("visited column");
                        let previous = row_match[row].replace(current);
                        col_match[current] = Some(row);
                        let Some(p) = previous else { break };
                        current = p;
                    }
                    break 'search;
                }
            }
        }
    }
    let unmatched = |m: &[Option<usize>]| {
        m.iter()
            .enumerate()
            .filter_map(|(i, x)| x.is_none().then_some(i))
            .collect::<Vec<_>>()
    };
    let excess_rows = unmatched(&row_match);
    let free_columns = unmatched(&col_match);
    let deficient = |graph: &[Vec<usize>],
                     cross: &[Option<usize>],
                     matched: &[Option<usize>],
                     starts: &[usize]| {
        let mut seen = vec![false; graph.len()];
        let mut queue = VecDeque::new();
        for &i in starts {
            queue.push_back(i);
            seen[i] = true;
        }
        while let Some(i) = queue.pop_front() {
            for &j in &graph[i] {
                if matched[i] != Some(j)
                    && let Some(next) = cross[j]
                    && !seen[next]
                {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        seen.iter()
            .enumerate()
            .filter_map(|(i, &found)| found.then_some(i))
            .collect()
    };
    let mut cols = vec![vec![]; columns];
    for (i, row) in rows.iter().enumerate() {
        for &j in row {
            cols[j].push(i);
        }
    }
    RankDiagnostic {
        rank: rows.len() - excess_rows.len(),
        overdetermined_rows: deficient(rows, &col_match, &row_match, &excess_rows),
        underdetermined_columns: deficient(&cols, &row_match, &col_match, &free_columns),
        free_columns,
        excess_rows,
    }
}

/// Boundary conditions immediately after a prescribed topology change. A previous
/// equilibrium supplies one pressure datum per isolated, quiescent island (D13).
/// An initial solve must use `build` directly and supply every pressure boundary.
pub fn continue_after_event(
    network: &Network,
    conditions: &SimulationConditions,
    previous: &BTreeMap<String, f64>,
) -> Result<(SimulationConditions, Vec<String>), StructureError> {
    use crate::units::Pressure;
    network.validate_fields()?;
    let ids = network
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut next = conditions.clone();
    let mut frozen = Vec::new();
    let effective = with_forced_closures(conditions);
    for component in network.components(&ids, &effective.closed_elements) {
        let mut names: Vec<_> = component
            .iter()
            .map(|&i| network.nodes[i].id.as_str())
            .collect();
        if names
            .iter()
            .any(|id| conditions.pressure_pa_abs.contains_key(*id))
        {
            continue;
        }
        names.sort_unstable();
        if names.iter().any(|id| {
            conditions
                .mass_injection_kg_s
                .get(*id)
                .is_some_and(|q| q.kg_per_second() != 0.0)
                || conditions
                    .normal_volume_flow
                    .get(*id)
                    .is_some_and(|q| q.cubic_metres_per_second() != 0.0)
        }) {
            return Err(StructureError::IllPosed {
                objects: names.into_iter().map(str::to_owned).collect(),
                reason: "isolated component has prescribed nonzero flow and no fixed pressure",
            });
        }
        let id = names[0];
        let reference = previous
            .get(id)
            .and_then(|&p| Pressure::from_pascals(p).ok())
            .ok_or_else(|| StructureError::IllPosed {
                objects: vec![id.to_owned()],
                reason: "isolated component needs a previous positive pressure",
            })?;
        next.mass_injection_kg_s.remove(id);
        next.normal_volume_flow.remove(id);
        next.pressure_pa_abs.insert(id.into(), reference);
        frozen.extend(names.into_iter().map(str::to_owned));
    }
    network.validate_simulation(&with_forced_closures(&next))?;
    Ok((next, frozen))
}
