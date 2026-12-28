//! Fixed flows of one hydraulic interval, their mixing at the nodes and their exchanges.

use super::*;

pub(super) struct PipeFlux<'a> {
    pub(super) id: &'a str,
    pub(super) nodes: [usize; 2],
    pub(super) into_pipe: [f64; 2],
    pub(super) out_of_pipe: [f64; 2],
}

impl PipeFlux<'_> {
    // These are the only time-varying inputs that this column supplies to
    // FluxPlan::mix. Include both ports on a draining pipe and preserve -0.
    pub(super) fn outlet_bits(&self, column: &BatchColumn) -> [Option<[u64; COMPONENT_COUNT]>; 2] {
        std::array::from_fn(|i| {
            if self.out_of_pipe[i] > 0.0 {
                column
                    .at([End::Left, End::Right][i])
                    .map(|batch| batch.composition.fractions().map(f64::to_bits))
            } else {
                None
            }
        })
    }
}

pub(super) struct FluxPlan<'a> {
    pub(super) node_ids: Vec<&'a str>,
    pub(super) external: Vec<f64>,
    pub(super) injection: Vec<Option<Composition>>,
    pub(super) pipes: Vec<PipeFlux<'a>>,
    pub(super) direct: Vec<Transfer>,
    pub(super) direct_ids: Vec<&'a str>,
    pub(super) fuel: Vec<(usize, f64)>,
    pub(super) incoming: Vec<f64>,
    pub(super) outgoing: Vec<f64>,
    /// Flow under which a node without upstream reference is idle: relative tolerance times the
    /// gas injected at the boundaries.
    pub(super) negligible_kg_s: f64,
    pub(super) element_defects: Vec<(usize, f64)>,
    pub(super) constituents: Constituents,
}

impl<'a> FluxPlan<'a> {
    pub(super) fn new(
        state: &'a TransportState,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        constituents: Constituents,
    ) -> Result<Self, String> {
        let indices: BTreeMap<_, _> = state
            .nodes
            .keys()
            .map(String::as_str)
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let n = indices.len();
        if state.topology.keys().ne(flows.element_ports_kg_s.keys()) {
            return Err("transport snapshot requires two port fluxes per network element".into());
        }
        if flows
            .external_kg_s
            .keys()
            .chain(injections.keys())
            .any(|id| !state.nodes.contains_key(id))
        {
            return Err(
                "transport external flux or injection recipe references an unknown node".into(),
            );
        }
        if flows.fuel_kg_s.keys().any(|id| {
            !matches!(
                state.topology.get(id).map(|p| &p.kind),
                Some(ElementKind::Station { .. })
            )
        }) {
            return Err("fuel withdrawal references an unknown compressor station".into());
        }
        let tolerance = [
            flows.relative_mass_balance_tolerance,
            flows.absolute_mass_balance_tolerance_kg_s,
        ];
        if tolerance.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("invalid hydraulic balance tolerances".into());
        }

        let mut plan = Self {
            node_ids: indices.keys().copied().collect(),
            external: vec![0.0; n],
            injection: vec![None; n],
            pipes: Vec::new(),
            direct: Vec::new(),
            direct_ids: Vec::new(),
            fuel: Vec::new(),
            incoming: vec![0.0; n],
            outgoing: vec![0.0; n],
            negligible_kg_s: 0.0,
            element_defects: Vec::new(),
            constituents,
        };
        for (id, &q) in &flows.external_kg_s {
            if !q.is_finite() {
                return Err(format!("{id}: nonfinite external flux"));
            }
            let node = indices[id.as_str()];
            plan.external[node] = q;
            if q > 0.0 {
                plan.injection[node] =
                    Some(*injections.get(id).ok_or_else(|| {
                        format!("{id}: positive injection requires a gas recipe")
                    })?);
                plan.incoming[node] += q;
                plan.negligible_kg_s += q;
            } else {
                plan.outgoing[node] -= q;
            }
        }
        plan.negligible_kg_s *= tolerance[0];

        // The ordered keys were checked above, including direct links.
        for ((id, element), &ports) in state.topology.iter().zip(flows.element_ports_kg_s.values())
        {
            if ports.iter().any(|q| !q.is_finite()) {
                return Err(format!("{id}: nonfinite element port flux"));
            }
            let nodes = [indices[element.from.as_str()], indices[element.to.as_str()]];
            let into_element = [ports[0], -ports[1]];
            let into_pipe = into_element.map(|q| q.max(0.0));
            let out_of_pipe = into_element.map(|q| (-q).max(0.0));
            for ((node, sent), received) in nodes.into_iter().zip(into_pipe).zip(out_of_pipe) {
                plan.incoming[node] += received;
                plan.outgoing[node] += sent;
            }
            if element.kind == ElementKind::Storage {
                plan.pipes.push(PipeFlux {
                    id,
                    nodes,
                    into_pipe,
                    out_of_pipe,
                });
                continue;
            }

            let internal_fuel = match flows.fuel_kg_s.get(id) {
                Some(fuel) => plan.station_fuel(id, element, fuel, &indices)?,
                None => 0.0,
            };
            let forward = ports[0] > 0.0 || ports[1] > 0.0;
            let (upstream, downstream, sent, received) = if forward {
                (nodes[0], nodes[1], ports[0], ports[1])
            } else {
                (nodes[1], nodes[0], -ports[1], -ports[0])
            };
            if sent < 0.0 || received < 0.0 || (!forward && internal_fuel > 0.0) {
                return Err(format!(
                    "{id}: incompatible directions for a storage-free element"
                ));
            }
            check_mass_rate(sent, received + internal_fuel, tolerance)
                .map_err(|why| format!("{id}: {why}"))?;
            let defect = (sent - received - internal_fuel).abs();
            if defect > 0.0 {
                plan.element_defects.push((upstream, defect));
            }
            if received > 0.0 {
                plan.direct_ids.push(id);
                plan.direct.push(Transfer {
                    from: upstream,
                    to: downstream,
                    received,
                });
            }
        }
        for (i, id) in plan.node_ids.iter().enumerate() {
            check_mass_rate(plan.incoming[i], plan.outgoing[i], tolerance)
                .map_err(|why| format!("{id}: {why}"))?;
        }
        Ok(plan)
    }

    fn station_fuel(
        &mut self,
        id: &str,
        element: &ElementPorts,
        fuel: &FuelWithdrawal,
        indices: &BTreeMap<&str, usize>,
    ) -> Result<f64, String> {
        let ElementKind::Station { external_fuel_node } = &element.kind else {
            return Err(format!("{id}: fuel requires a compressor station"));
        };
        let expected = external_fuel_node.as_ref().unwrap_or(&element.from);
        let rate = fuel.mass_flow_kg_s;
        if &fuel.node_id != expected || !rate.is_finite() || rate < 0.0 {
            return Err(format!("{id}: invalid fuel node or fuel rate"));
        }
        let node = indices[expected.as_str()];
        self.fuel.push((node, rate));
        if external_fuel_node.is_some() {
            self.outgoing[node] += rate;
            Ok(0.0)
        } else {
            Ok(rate)
        }
    }

    pub(super) fn mix(
        &self,
        mixer: &mut mixing::FixedMixing<'_>,
        columns: &BTreeMap<String, BatchColumn>,
        previous: &[Composition],
    ) -> Result<Vec<Composition>, String> {
        let constituents = self.constituents;
        let mut known = vec![[0.0; COMPONENT_COUNT]; self.node_ids.len()];
        let mut first = None;
        let mut homogeneous = true;
        let mut include = |node: usize, rate: f64, recipe: Composition| {
            homogeneous &= *first.get_or_insert(recipe) == recipe;
            add_scaled(
                &mut known[node],
                constituents.concentrations_mol_kg(&recipe),
                rate,
            );
        };
        for (node, &recipe) in self.injection.iter().enumerate() {
            if let Some(recipe) = recipe {
                include(node, self.external[node], recipe);
            }
        }
        for (pipe, column) in self.pipes.iter().zip(columns.values()) {
            for (i, end) in [End::Left, End::Right].into_iter().enumerate() {
                let rate = pipe.out_of_pipe[i];
                if rate > 0.0 {
                    let parcel = column
                        .at(end)
                        .ok_or_else(|| format!("{}: no material at outflow port", pipe.id))?;
                    include(pipe.nodes[i], rate, parcel.composition);
                }
            }
        }

        let mixed = mixer.mix(&known, previous)?;
        let nodes = mixed
            .values
            .into_iter()
            .zip(mixed.reached)
            .enumerate()
            .map(|(i, (values, reached))| {
                if !reached {
                    return Ok(previous[i]);
                }
                if homogeneous && let Some(recipe) = first {
                    return Ok(recipe);
                }
                Composition::from_molar_concentrations(values).map_err(|why| {
                    format!("{}: invalid nodal molar mixture: {why}", self.node_ids[i])
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let actual: Vec<_> = nodes
            .iter()
            .map(|composition| constituents.concentrations_mol_kg(composition))
            .collect();
        for transfer in &self.direct {
            add_scaled(
                &mut known[transfer.to],
                actual[transfer.from],
                transfer.received,
            );
        }
        for (i, incoming) in known.into_iter().enumerate() {
            self.check_mixture(i, incoming, actual[i])?;
        }
        Ok(nodes)
    }

    pub(super) fn check_mixture(
        &self,
        i: usize,
        incoming: Moles,
        actual: Moles,
    ) -> Result<(), String> {
        for (value, concentration) in incoming.into_iter().zip(actual) {
            let mixed = self.incoming[i] * concentration;
            let scale = value.abs().max(mixed.abs());
            // Below the smallest normal number, rounding has no relative bound: gas slowing
            // down in a dead end gets there. That floor is under 1e-307 mol/s.
            if !(value.is_finite()
                && mixed.is_finite()
                && (value - mixed).abs() <= COMPONENT_BALANCE_TOLERANCE * scale + f64::MIN_POSITIVE)
            {
                return Err(format!(
                    "{}: nodal constituent balance failed",
                    self.node_ids[i]
                ));
            }
        }
        Ok(())
    }

    pub(super) fn measure_hydraulic_defect(
        &self,
        concentration: impl Fn(usize) -> Moles,
        dt: f64,
        defect: &mut HydraulicDefect,
    ) {
        let nodal = self
            .incoming
            .iter()
            .zip(&self.outgoing)
            .enumerate()
            .map(|(i, (incoming, outgoing))| (i, (incoming - outgoing).abs()));
        for (i, rate) in nodal.chain(self.element_defects.iter().copied()) {
            if rate > 0.0 {
                let mass = rate * dt;
                defect.mass += mass;
                add_scaled(&mut defect.moles, concentration(i), mass);
            }
        }
    }

    pub(super) fn exchange(
        &self,
        concentration: impl Fn(usize) -> Moles,
        dt: f64,
        balance: &mut TransportBalance,
    ) {
        for (i, &q) in self.external.iter().enumerate() {
            let mass = q.abs() * dt;
            if let Some(recipe) = self.injection[i] {
                balance.injected_mass_kg += mass;
                add_scaled(
                    &mut balance.injected_moles,
                    self.constituents.concentrations_mol_kg(&recipe),
                    mass,
                );
            } else if q < 0.0 {
                balance.withdrawn_mass_kg += mass;
                add_scaled(&mut balance.withdrawn_moles, concentration(i), mass);
            }
        }
        for &(i, rate) in &self.fuel {
            let mass = rate * dt;
            balance.fuel_mass_kg += mass;
            add_scaled(&mut balance.fuel_moles, concentration(i), mass);
        }
    }
}

fn check_mass_rate(incoming: f64, outgoing: f64, tolerance: [f64; 2]) -> Result<(), String> {
    let scale = incoming.max(outgoing);
    let allowed = (tolerance[0] + 8.0 * f64::EPSILON) * scale + tolerance[1];
    let residual = incoming - outgoing;
    if !(incoming.is_finite()
        && outgoing.is_finite()
        && allowed.is_finite()
        && residual.abs() <= allowed)
    {
        return Err(format!(
            "mass flux imbalance {residual} kg/s exceeds {allowed} kg/s"
        ));
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct HydraulicDefect {
    pub(super) mass: f64,
    pub(super) moles: Moles,
}
