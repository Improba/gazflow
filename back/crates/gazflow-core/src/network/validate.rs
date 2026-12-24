use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use thiserror::Error;

use super::{ActiveLimits, Bounds, Element, Network, NodeKind, Resistance, SimulationConditions};

/// Diagnostic de validation portant le champ et l'identifiant concernés.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{object}.{field}: {message}")]
pub struct NetworkError {
    pub object: String,
    pub field: &'static str,
    pub message: String,
}

impl NetworkError {
    pub(super) fn new(object: &str, field: &'static str, message: impl Into<String>) -> Self {
        Self {
            object: object.into(),
            field,
            message: message.into(),
        }
    }
}

impl Network {
    /// Valide les paramètres physiques, les références et la connexité de la topologie.
    pub fn validate(&self) -> Result<(), NetworkError> {
        self.validate_fields()?;
        let components = self.components(&self.node_index(), &BTreeSet::new());
        if let Some(component) = components.get(1) {
            let id = &self.nodes[component[0]].id;
            return Err(NetworkError::new(
                id,
                "connectivity",
                "disconnected component",
            ));
        }
        Ok(())
    }

    pub(crate) fn node_index(&self) -> HashMap<&str, usize> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect()
    }

    pub(crate) fn validate_fields(&self) -> Result<(), NetworkError> {
        if self.nodes.is_empty() {
            return Err(NetworkError::new("network", "nodes", "empty network"));
        }
        let mut ids = HashSet::new();
        let mut node_index = HashMap::new();
        for (index, node) in self.nodes.iter().enumerate() {
            check_id(&mut ids, &node.id)?;
            node_index.insert(node.id.as_str(), index);
            finite(&node.id, "elevation_m", node.elevation_m)?;
            if let Some(position) = node.coordinates {
                in_range(
                    &node.id,
                    "longitude_deg",
                    position.longitude_deg,
                    -180.0,
                    180.0,
                )?;
                in_range(&node.id, "latitude_deg", position.latitude_deg, -90.0, 90.0)?;
            }
            check_order(
                &node.id,
                "pressure_bounds_pa_abs",
                node.pressure_bounds_pa_abs,
            )?;
            check_order(
                &node.id,
                "mass_flow_bounds_kg_s",
                node.mass_flow_bounds_kg_s,
            )?;
        }
        for element in &self.elements {
            let link = element.link();
            check_id(&mut ids, &link.id)?;
            for (field, endpoint) in [("from", &link.from), ("to", &link.to)] {
                if !node_index.contains_key(endpoint.as_str()) {
                    return Err(NetworkError::new(
                        &link.id,
                        field,
                        format!("unknown node {endpoint}"),
                    ));
                }
            }
            if link.from == link.to {
                return Err(NetworkError::new(&link.id, "to", "self-loop"));
            }
            check_order(
                &link.id,
                "mass_flow_bounds_kg_s",
                link.mass_flow_bounds_kg_s,
            )?;
            validate_element(element, &node_index)?;
            if let Element::Pipe { length_m, .. } = element {
                // The integrated pipe law needs |sin θ| = |Δz|/L ≤ 1.
                let elevation = |id: &str| self.nodes[node_index[id]].elevation_m;
                let rise = elevation(&link.to) - elevation(&link.from);
                if rise.abs() > length_m.metres() {
                    return Err(NetworkError::new(
                        &link.id,
                        "elevation_m",
                        format!(
                            "elevation change {rise} m between {} and {} exceeds length_m {} m",
                            link.from,
                            link.to,
                            length_m.metres()
                        ),
                    ));
                }
            }
        }
        for (id, gas) in &self.gas_sources {
            let node = node_index.get(id.as_str()).map(|&index| &self.nodes[index]);
            if !node.is_some_and(|node| node.kind == NodeKind::Entry) {
                return Err(NetworkError::new(
                    id,
                    "gas_sources",
                    "gas source must reference an entry",
                ));
            }
            for (field, value) in [
                ("normal_density_kg_m3", gas.normal_density_kg_m3),
                ("molar_mass_kg_mol", gas.molar_mass_kg_mol),
                ("calorific_value_j_m3", gas.calorific_value_j_m3),
            ] {
                if let Some(value) = value {
                    positive(id, field, value)?;
                }
            }
            if let Some(coefficients) = gas.heat_capacity_coefficients {
                for coefficient in coefficients {
                    finite(id, "heat_capacity_coefficients", coefficient)?;
                }
            }
            for &fraction in gas.mole_fractions.values() {
                in_range(id, "mole_fractions", fraction, 0.0, 1.0)?;
            }
            if !gas.mole_fractions.is_empty()
                && (gas.mole_fractions.values().sum::<f64>() - 1.0).abs() > 1e-12
            {
                return Err(NetworkError::new(
                    id,
                    "mole_fractions",
                    "fractions must sum to 1",
                ));
            }
        }
        Ok(())
    }

    /// Vérifie notamment qu'une pression est imposée dans chaque composante active.
    pub fn validate_simulation(
        &self,
        conditions: &SimulationConditions,
    ) -> Result<(), NetworkError> {
        self.validate_boundaries(conditions, true)
    }

    pub(crate) fn validate_unanchored_boundaries(
        &self,
        conditions: &SimulationConditions,
    ) -> Result<(), NetworkError> {
        if let Some((id, _)) = conditions.normal_volume_flow.first_key_value() {
            return Err(NetworkError::new(
                id,
                "normal_volume_flow",
                "normal-volume boundaries require a stationary gas-quality solve",
            ));
        }
        self.validate_boundaries(conditions, false)
    }

    /// Normal-volume boundaries are admitted: the transient step converts them to mass flows
    /// with the normal density of the local gas.
    pub(crate) fn validate_transient(
        &self,
        conditions: &SimulationConditions,
    ) -> Result<(), NetworkError> {
        self.validate_boundaries(conditions, false)
    }

    pub(crate) fn validate_normal_volume_flows(
        &self,
        conditions: &SimulationConditions,
    ) -> Result<(), NetworkError> {
        if conditions.normal_volume_flow.is_empty() {
            return Ok(());
        }
        let nodes = self.node_index();
        for id in conditions.normal_volume_flow.keys() {
            if nodes
                .get(id.as_str())
                .is_none_or(|&index| self.nodes[index].kind != NodeKind::Exit)
            {
                return Err(NetworkError::new(
                    id,
                    "normal_volume_flow",
                    "normal-volume flow requires an exit node",
                ));
            }
            if conditions.mass_injection_kg_s.contains_key(id)
                || conditions.pressure_pa_abs.contains_key(id)
            {
                return Err(NetworkError::new(
                    id,
                    "normal_volume_flow",
                    "normal-volume flow cannot share a mass or pressure boundary",
                ));
            }
        }
        Ok(())
    }

    fn validate_boundaries(
        &self,
        conditions: &SimulationConditions,
        require_pressure: bool,
    ) -> Result<(), NetworkError> {
        self.validate_fields()?;
        self.validate_normal_volume_flows(conditions)?;
        let node_index = self.node_index();
        for id in conditions
            .pressure_pa_abs
            .keys()
            .chain(conditions.mass_injection_kg_s.keys())
        {
            if !node_index.contains_key(id.as_str()) {
                return Err(NetworkError::new(id, "boundary_conditions", "unknown node"));
            }
        }
        if !conditions.closed_elements.is_empty() {
            let elements: HashSet<_> = self
                .elements
                .iter()
                .map(|edge| edge.link().id.as_str())
                .collect();
            for id in &conditions.closed_elements {
                if !elements.contains(id.as_str()) {
                    return Err(NetworkError::new(id, "closed_elements", "unknown element"));
                }
            }
        }
        if !conditions.regulation.is_empty() || !conditions.stations.is_empty() || !conditions.bypass_directions.is_empty() {
            let elements: HashMap<_, _> = self
                .elements
                .iter()
                .map(|e| (e.link().id.as_str(), e))
                .collect();
            for id in conditions.bypass_directions.keys() {
                if !matches!(elements.get(id.as_str()), Some(Element::CompressorStation { .. })) {
                    return Err(NetworkError::new(id, "bypass_directions", "expected a compressor station"));
                }
            }
            for (id, command) in &conditions.stations {
                let element = elements.get(id.as_str())
                    .ok_or_else(|| NetworkError::new(id, "stations", "unknown station"))?;
                if conditions.closed_elements.contains(id) && !matches!(command, super::StationControl::Stopped) {
                    return Err(NetworkError::new(id, "stations", "conflicting closure and station command"));
                }
                command.validate(id, element)?;
            }
            for (id, command) in &conditions.regulation {
                let element = elements
                    .get(id.as_str())
                    .ok_or_else(|| NetworkError::new(id, "regulation", "unknown element"))?;
                if conditions.closed_elements.contains(id)
                    && !matches!(command, super::RegulationControl::ForcedClosed)
                {
                    return Err(NetworkError::new(
                        id,
                        "regulation",
                        "conflicting closure and operating command",
                    ));
                }
                check_regulation(id, element, command)?;
            }
        }
        if !require_pressure {
            return Ok(());
        }
        for component in self.components(&node_index, &conditions.closed_elements) {
            if !component.iter().any(|&index| {
                conditions
                    .pressure_pa_abs
                    .contains_key(&self.nodes[index].id)
            }) {
                return Err(NetworkError::new(
                    &self.nodes[component[0]].id,
                    "pressure_pa_abs",
                    "active component requires an explicit fixed pressure",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn components(
        &self,
        index: &HashMap<&str, usize>,
        closed: &BTreeSet<String>,
    ) -> Vec<Vec<usize>> {
        let mut adjacency = vec![Vec::new(); index.len()];
        for element in &self.elements {
            let edge = element.link();
            if !closed.contains(&edge.id) {
                let a = index[edge.from.as_str()];
                let b = index[edge.to.as_str()];
                adjacency[a].push(b);
                adjacency[b].push(a);
            }
        }
        let mut visited = vec![false; index.len()];
        let mut components = Vec::new();
        for start in 0..index.len() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut queue = VecDeque::from([start]);
            let mut component = Vec::new();
            while let Some(node) = queue.pop_front() {
                component.push(node);
                for &next in &adjacency[node] {
                    if !std::mem::replace(&mut visited[next], true) {
                        queue.push_back(next);
                    }
                }
            }
            components.push(component);
        }
        components
    }
}

fn validate_element(
    element: &Element,
    node_index: &HashMap<&str, usize>,
) -> Result<(), NetworkError> {
    let id = &element.link().id;
    match element {
        Element::Pipe {
            length_m,
            diameter_m,
            roughness_m,
            heat_transfer_w_m2_k,
            ..
        } => {
            positive(id, "length_m", length_m.metres())?;
            positive(id, "diameter_m", diameter_m.metres())?;
            if roughness_m >= diameter_m {
                return Err(NetworkError::new(
                    id,
                    "roughness_m",
                    "must be smaller than diameter_m",
                ));
            }
            check_optional_nonnegative(id, "heat_transfer_w_m2_k", *heat_transfer_w_m2_k)
        }
        Element::Valve {
            max_differential_pa,
            ..
        } => check_optional_nonnegative(id, "max_differential_pa", *max_differential_pa),
        Element::Resistor {
            resistance: Resistance::Drag { zeta, diameter_m },
            ..
        } => {
            positive(id, "diameter_m", diameter_m.metres())?;
            nonnegative(id, "zeta", *zeta)
        }
        Element::Resistor {
            resistance: Resistance::FixedLoss { pressure_loss_pa },
            ..
        } => nonnegative(id, "pressure_loss_pa", *pressure_loss_pa),
        Element::Regulator {
            limits,
            differential_bounds_pa,
            open_loss,
            pressure_set_pa_abs,
            ..
        } => {
            validate_limits(id, limits)?;
            check_optional_nonnegative(
                id,
                "quadratic_pa_per_kg_s_squared",
                open_loss.quadratic_pa_per_kg_s_squared,
            )?;
            if open_loss.quadratic_pa_per_kg_s_squared.is_some()
                && (!limits.inlet_loss.is_empty() || !limits.outlet_loss.is_empty())
            {
                return Err(NetworkError::new(
                    id,
                    "open_loss",
                    "native coefficient and terminal losses overlap",
                ));
            }
            for (terminal, reference) in [
                (limits.inlet_loss, open_loss.inlet_reference.as_ref()),
                (limits.outlet_loss, open_loss.outlet_reference.as_ref()),
            ] {
                if let Some(point) = reference {
                    if terminal.pressure_loss_pa.is_none() || point.source.trim().is_empty() {
                        return Err(NetworkError::new(
                            id,
                            "open_loss",
                            "reference requires an identified source and a fixed terminal loss",
                        ));
                    }
                    positive(
                        id,
                        "open_loss.mass_flow_kg_s",
                        point.mass_flow_kg_s.kg_per_second(),
                    )?;
                }
            }
            if pressure_set_pa_abs.is_some() && !differential_bounds_pa.is_empty() {
                return Err(NetworkError::new(
                    id,
                    "pressure_set_pa_abs",
                    "local outlet setpoint and remote differential bounds are mutually exclusive",
                ));
            }
            for value in [differential_bounds_pa.min, differential_bounds_pa.max]
                .into_iter()
                .flatten()
            {
                finite(id, "differential_bounds_pa", value)?;
            }
            check_order(id, "differential_bounds_pa", *differential_bounds_pa)
        }
        Element::CvValve { cv, sizing, .. } => {
            positive(id, "cv", *cv)?;
            if let Some(sizing) = sizing {
                sizing
                    .valve(*cv)
                    .map_err(|error| NetworkError::new(id, "sizing", error.to_string()))?;
            }
            Ok(())
        }
        Element::CompressorStation {
            limits,
            fuel_gas_node,
            ..
        } => {
            validate_limits(id, limits)?;
            if let Some(node) = fuel_gas_node
                && !node_index.contains_key(node.as_str())
            {
                return Err(NetworkError::new(
                    id,
                    "fuel_gas_node",
                    format!("unknown node {node}"),
                ));
            }
            Ok(())
        }
        Element::ShortPipe { .. } | Element::CheckValve { .. } => Ok(()),
    }
}

fn check_regulation(
    id: &str,
    element: &Element,
    command: &super::RegulationControl,
) -> Result<(), NetworkError> {
    use super::RegulationControl::*;
    match (element, command) {
        (Element::Regulator { .. }, InService(service)) => {
            check_optional_nonnegative(
                id,
                "flow_setpoint_kg_s",
                service.flow_setpoint_kg_s.map(|q| q.kg_per_second()),
            )?;
            check_optional_nonnegative(
                id,
                "max_flow_kg_s",
                service.max_flow_kg_s.map(|q| q.kg_per_second()),
            )?;
            check_optional_nonnegative(id, "droop_pa_per_kg_s", Some(service.droop_pa_per_kg_s))
        }
        (Element::Regulator { limits, .. }, ForcedBypass | DirectedBypass { .. }) => {
            if limits.internal_bypass_required != Some(true) {
                return Err(NetworkError::new(
                    id,
                    "forced_bypass",
                    "internal bypass must be available",
                ));
            }
            Ok(())
        }
        (Element::Regulator { .. }, ForcedClosed) => Ok(()),
        (Element::CvValve { cv: rated, .. }, EffectiveCv { cv }) => {
            in_range(id, "effective_cv", *cv, 0.0, *rated)
        }
        _ => Err(NetworkError::new(
            id,
            "regulation",
            "command incompatible with element type",
        )),
    }
}

fn validate_limits(id: &str, limits: &ActiveLimits) -> Result<(), NetworkError> {
    for (field, loss) in [
        ("inlet_loss", &limits.inlet_loss),
        ("outlet_loss", &limits.outlet_loss),
    ] {
        if let Some(diameter) = loss.diameter_m {
            positive(id, field, diameter.metres())?;
        }
        check_optional_nonnegative(id, field, loss.pressure_loss_pa)?;
        check_optional_nonnegative(id, field, loss.drag_factor)?;
    }
    Ok(())
}

fn check_id<'a>(ids: &mut HashSet<&'a str>, id: &'a str) -> Result<(), NetworkError> {
    if id.trim().is_empty() {
        return Err(NetworkError::new(id, "id", "empty identifier"));
    }
    if !ids.insert(id) {
        return Err(NetworkError::new(id, "id", "duplicate identifier"));
    }
    Ok(())
}

fn check_order<T: PartialOrd>(
    id: &str,
    field: &'static str,
    bounds: Bounds<T>,
) -> Result<(), NetworkError> {
    if let (Some(min), Some(max)) = (bounds.min, bounds.max)
        && min > max
    {
        return Err(NetworkError::new(id, field, "minimum exceeds maximum"));
    }
    Ok(())
}

fn finite(id: &str, field: &'static str, n: f64) -> Result<(), NetworkError> {
    if n.is_finite() {
        Ok(())
    } else {
        Err(NetworkError::new(id, field, "must be finite"))
    }
}

fn in_range(id: &str, field: &'static str, n: f64, min: f64, max: f64) -> Result<(), NetworkError> {
    if (min..=max).contains(&n) {
        Ok(())
    } else {
        Err(NetworkError::new(
            id,
            field,
            format!("must be in [{min}, {max}]"),
        ))
    }
}

fn positive(id: &str, field: &'static str, n: f64) -> Result<(), NetworkError> {
    if n.is_finite() && n > 0.0 {
        Ok(())
    } else {
        Err(NetworkError::new(id, field, "must be finite and positive"))
    }
}

fn nonnegative(id: &str, field: &'static str, n: f64) -> Result<(), NetworkError> {
    if n.is_finite() && n >= 0.0 {
        Ok(())
    } else {
        Err(NetworkError::new(
            id,
            field,
            "must be finite and nonnegative",
        ))
    }
}

fn check_optional_nonnegative(
    id: &str,
    field: &'static str,
    n: Option<f64>,
) -> Result<(), NetworkError> {
    n.map_or(Ok(()), |n| nonnegative(id, field, n))
}
