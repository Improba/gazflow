//! Gas inventory predicted at the instant of an implicit stage, and its flow corrections.

use super::*;

/// Mean flows over a span of the step, at the ports of every element and inside the pipes.
#[derive(Clone)]
pub(in crate::transient) struct SpanFlows {
    pub ports: TransportFlows,
    /// Flow at every point of each pipe, in kg/s.
    points_kg_s: BTreeMap<String, Vec<f64>>,
}

impl SpanFlows {
    pub fn new(state: &TransientState, ports: &TransportFlows) -> Self {
        let points_kg_s = state
            .pipes
            .iter()
            .map(|(id, points)| {
                (id.clone(), points.iter().map(|point| point.mass_flow_kg_s).collect())
            })
            .collect();
        Self { ports: ports.clone(), points_kg_s }
    }

    /// Weighted sum of flows of the same network. Every balance is linear in the flows, so
    /// weights of sum one keep them.
    pub fn combine(terms: &[(f64, &Self)]) -> Self {
        fn add(sum: &mut BTreeMap<String, f64>, weight: f64, values: &BTreeMap<String, f64>) {
            for (id, value) in values {
                *sum.entry(id.clone()).or_default() += weight * value;
            }
        }
        let mut ports = TransportFlows::default();
        let mut points_kg_s = BTreeMap::<String, Vec<f64>>::new();
        for &(weight, term) in terms {
            for (id, &[from, to]) in &term.ports.element_ports_kg_s {
                let sum = ports.element_ports_kg_s.entry(id.clone()).or_default();
                sum[0] += weight * from;
                sum[1] += weight * to;
            }
            add(&mut ports.external_kg_s, weight, &term.ports.external_kg_s);
            for (id, fuel) in &term.ports.fuel_kg_s {
                ports
                    .fuel_kg_s
                    .entry(id.clone())
                    .or_insert_with(|| FuelWithdrawal {
                        node_id: fuel.node_id.clone(),
                        mass_flow_kg_s: 0.0,
                    })
                    .mass_flow_kg_s += weight * fuel.mass_flow_kg_s;
            }
            ports.relative_mass_balance_tolerance = ports
                .relative_mass_balance_tolerance
                .max(term.ports.relative_mass_balance_tolerance);
            ports.absolute_mass_balance_tolerance_kg_s = ports
                .absolute_mass_balance_tolerance_kg_s
                .max(term.ports.absolute_mass_balance_tolerance_kg_s);
            for (id, points) in &term.points_kg_s {
                let sum = points_kg_s
                    .entry(id.clone())
                    .or_insert_with(|| vec![0.0; points.len()]);
                for (total, value) in sum.iter_mut().zip(points) {
                    *total += weight * value;
                }
            }
        }
        Self { ports, points_kg_s }
    }
}

/// Gas inventory predicted inside a step, before its hydraulic solution is known.
pub(in crate::transient) struct Prediction {
    pub(super) transport: TransportState,
    /// Mean flows and duration that lead from the accepted parcels to this inventory.
    pub flows: SpanFlows,
    seconds: f64,
    pub(super) cell_mass_kg: BTreeMap<String, Vec<f64>>,
    /// Predicted cell pressures of a thermal study, needed to read temperatures from enthalpies.
    pub(super) cell_pressure: BTreeMap<String, Vec<Pressure>>,
}

impl Prediction {
    /// Follows a small correction of the flows without moving all the parcels again: the gas
    /// received or given at each pipe end changes, with the composition already found there.
    pub fn correct(&mut self, flows: &SpanFlows) -> Result<(), String> {
        for (id, points) in &flows.points_kg_s {
            let shift: Vec<_> = points
                .iter()
                .zip(&self.flows.points_kg_s[id])
                .map(|(now, before)| (now - before) * self.seconds)
                .collect();
            let cells = self.cell_mass_kg.get_mut(id).expect("predicted pipe");
            for (mass, ports) in cells.iter_mut().zip(shift.windows(2)) {
                *mass += ports[0] - ports[1];
                if !(mass.is_finite() && *mass > 0.0) {
                    return Err(format!("{id}: predicted cell stock is not positive"));
                }
            }
            let (first, last) = (shift[0], shift[shift.len() - 1]);
            if first != 0.0 || last != 0.0 {
                self.transport.shift_pipe(id, [first, -last])?;
            }
        }
        self.flows = flows.clone();
        Ok(())
    }

    /// Effect of a flow correction on the cell densities, relative and signed, for every pipe
    /// point. A shift of mass `dq * seconds` moves the parcels between two cells; it matters in
    /// proportion to the density contrast of the gases present in the pipe or at its ends.
    /// A pipe end that starts to receive gas may receive any gas of the network: the prediction
    /// says nothing about it, so the contrast of the whole network applies.
    pub fn sensitivity(
        &self,
        network: &Network,
        constituents: &Constituents,
        boundary: &TransportBoundary,
        realized: &SpanFlows,
    ) -> Vec<f64> {
        let (used, seconds) = (&self.flows, self.seconds);
        // Ideal-gas density contrast. In a SourceGas study the slots represent
        // sources, so their molar masses must match the transport basis.
        let weight = |mix: &Composition, temperature: Option<Temperature>| {
            constituents.molar_mass_kg_mol(mix) / temperature.map_or(1.0, |t| t.kelvin())
        };
        let widen = |(low, high): (f64, f64), value: f64| (low.min(value), high.max(value));
        let mut whole = (f64::INFINITY, 0.0);
        let temperatures = self.transport.node_temperatures();
        for (id, mix) in self.transport.nodes() {
            let local = temperatures.map(|all| all[id]);
            whole = widen(whole, weight(mix, local));
            if realized.ports.external_kg_s.get(id).is_some_and(|&q| q > 0.0) {
                let recipe = boundary.recipes.get(id).unwrap_or(mix);
                let injected = boundary.temperatures.get(id).copied().or(local);
                whole = widen(whole, weight(recipe, injected));
            }
        }
        for parcel in self.transport.columns().values().flat_map(|column| column.parcels()) {
            whole = widen(whole, weight(&parcel.composition, parcel.temperature()));
        }
        let mut effects = Vec::new();
        for element in &network.elements {
            if !matches!(element, Element::Pipe { .. }) {
                continue;
            }
            let link = element.link();
            let nodes = [&link.from, &link.to].map(|node| {
                let temperature = self.transport.node_temperatures().map(|all| all[node]);
                weight(&self.transport.nodes()[node], temperature)
            });
            let inlets = |flows: &SpanFlows| {
                let [from, to] = flows.ports.element_ports_kg_s[&link.id];
                [from > 0.0, to < 0.0]
            };
            let (before, after) = (inlets(used), inlets(realized));
            let (low, high) = if (0..2).any(|end| after[end] && !before[end]) {
                whole
            } else {
                self.transport.columns()[&link.id]
                    .parcels()
                    .map(|parcel| weight(&parcel.composition, parcel.temperature()))
                    .chain(nodes)
                    .fold((f64::INFINITY, 0.0), widen)
            };
            let contrast = high / low - 1.0;
            let cells = &self.cell_mass_kg[&link.id];
            let points = used.points_kg_s[&link.id].iter().zip(&realized.points_kg_s[&link.id]);
            for (index, (before, after)) in points.enumerate() {
                let stock = cells[index.saturating_sub(1)].min(cells[index.min(cells.len() - 1)]);
                effects.push(contrast * (after - before) * seconds / stock);
            }
        }
        effects
    }
}

/// Moves the accepted parcels with the given mean flows during `seconds`.
///
/// The hydraulic stages then see their own composition and temperature, instead of those of the
/// last accepted state. Pressures of a thermal study follow their last accepted rate. The
/// predicted inventory is discarded: the accepted transport still starts from the last accepted
/// parcels with the solved flows.
///
/// `earlier` is a prediction of the same step at an intermediate instant: the parcels then only
/// move over the remaining time, with the flows that complete the requested mean.
#[allow(clippy::too_many_arguments)]
pub(in crate::transient) fn predict(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &TransientState,
    boundary: &TransportBoundary,
    merge_temperature_tolerance_k: f64,
    flows: &SpanFlows,
    seconds: f64,
    earlier: Option<Prediction>,
    relaxed_storage: bool,
) -> Result<Prediction, String> {
    let quality = state.quality.as_ref().expect("active parcel history");
    let remaining;
    let (mut transport, advance_flows, advance_s) = match earlier {
        Some(earlier) => {
            let advance_s = seconds - earlier.seconds;
            remaining = SpanFlows::combine(&[
                (seconds / advance_s, flows),
                (-earlier.seconds / advance_s, &earlier.flows),
            ]);
            (earlier.transport, &remaining.ports, advance_s)
        }
        None => (quality.transport.clone(), &flows.ports, seconds),
    };
    let cell_mass_kg = network
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Pipe { .. }))
        .map(|pipe| {
            let id = &pipe.link().id;
            let masses = cell_stocks(state, pipe)?
                .into_iter()
                .zip(flows.points_kg_s[id].windows(2))
                .map(|(mass, ports)| {
                    let next = mass + seconds * (ports[0] - ports[1]);
                    (next.is_finite() && next > 0.0)
                        .then_some(next)
                        .ok_or_else(|| format!("{id}: predicted cell stock is not positive"))
                })
                .collect::<Result<_, String>>()?;
            Ok((id.clone(), masses))
        })
        .collect::<Result<BTreeMap<_, Vec<f64>>, String>>()?;
    let mut cell_pressure = BTreeMap::new();
    if let Some(input) = config.thermal {
        let phase = thermal::predicted_phase(
            network,
            config,
            state,
            boundary,
            &cell_mass_kg,
            seconds,
            merge_temperature_tolerance_k,
            relaxed_storage,
        )?;
        cell_pressure = phase
            .pipes
            .iter()
            .map(|(id, pipe)| {
                (id.clone(), pipe.cells.iter().map(|cell| cell.pressure_pa_abs).collect())
            })
            .collect();
        let (ports, recipes) = (advance_flows, &boundary.recipes);
        match &input.dynamic {
            // The relaxed storage of the stage carries the pressure work and the exchange.
            dynamic if relaxed_storage => transport.advance_thermal_advection(
                ports,
                recipes,
                advance_s,
                &phase,
                dynamic.as_ref(),
            )?,
            Some(dynamic) => {
                transport.advance_thermal_dynamic(ports, recipes, advance_s, &phase, dynamic)?
            }
            None => transport.advance_thermal(ports, recipes, advance_s, &phase)?,
        };
    } else {
        transport.advance_in(
            &constituents(config),
            advance_flows,
            &boundary.recipes,
            advance_s,
        )?;
    }
    Ok(Prediction { transport, flows: flows.clone(), seconds, cell_mass_kg, cell_pressure })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Component;
    use serde_json::json;

    #[test]
    fn sensitivity_follows_source_masses_when_slots_are_permuted() {
        let network: Network = serde_json::from_value(json!({
            "nodes": [{"id":"a","kind":"entry","elevation_m":0.0},
                      {"id":"b","kind":"exit","elevation_m":0.0}],
            "edges": [{"kind":"pipe","id":"p","from":"a","to":"b",
                       "length_m":1.0,"diameter_m":0.5,"roughness_m":0.0001}]
        }))
        .unwrap();
        let span = |q: f64| SpanFlows {
            ports: TransportFlows {
                element_ports_kg_s: [("p".into(), [q; 2])].into(),
                external_kg_s: [("a".into(), q), ("b".into(), -q)].into(),
                ..Default::default()
            },
            points_kg_s: [("p".into(), vec![q; 2])].into(),
        };
        let light = Composition::pure(Component::ALL[0]);
        for (slot, masses) in [(1, [0.018, 0.0189, 0.021]), (2, [0.018, 0.021, 0.0189])] {
            let heavy = Composition::pure(Component::ALL[slot]);
            let transport = TransportState::new(
                &network,
                [("p".into(), BatchColumn::uniform(1.0, light).unwrap())].into(),
                [("a".into(), heavy), ("b".into(), light)].into(),
            )
            .unwrap();
            let boundary = TransportBoundary {
                recipes: [("a".into(), heavy)].into(),
                ..Default::default()
            };
            // Both the local contrast and the network contrast at a new inlet
            // must give (18.9 / 18 - 1) * 0.0001 kg / 1 kg.
            for q in [0.0, 0.0001] {
                let prediction = Prediction {
                    transport: transport.clone(),
                    flows: span(q),
                    seconds: 1.0,
                    cell_mass_kg: [("p".into(), vec![1.0])].into(),
                    cell_pressure: BTreeMap::new(),
                };
                let effects = prediction.sensitivity(
                    &network,
                    &Constituents::sources(&masses),
                    &boundary,
                    &span(q + 0.0001),
                );
                assert_eq!(effects.len(), 2);
                for effect in effects {
                    assert!(
                        (effect - 5e-6).abs() < 1e-16,
                        "slot {slot}, q {q}, effect {effect}"
                    );
                }
            }
        }
    }
}
