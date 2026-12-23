//! Variables, constraints and relaxations of the optimization problem.

use super::*;

pub(super) enum BlockKind {
    PressurePreference,
    Affine {
        constant: f64,
        coefficients: Vec<f64>,
        phase_one_only: bool,
    },
    Cell {
        index: usize,
        input: Vec<usize>,
        fuel_external: bool,
        /// The station's fuel also enters the anchor's bounded allowance row.
        fuel_allowance: bool,
    },
}

pub(super) struct Equations<'a, 'b> {
    pub(super) system: &'b System<'a>,
    pub(super) defaults: &'b SimulationConditions,
    pub(super) objective: Option<Objective>,
    pub(super) pressure_preference: bool,
}

const PRESSURE_PREFERENCE_WEIGHT: f64 = 1e-8;

impl sparse::Kernel<BlockKind> for Equations<'_, '_> {
    fn evaluate<R: Real>(&self, kind: &BlockKind, x: &[R], rows: &mut [R]) -> Result<(), String> {
        let zero = R::from_f64(0.);
        match kind {
            BlockKind::PressurePreference => {
                rows[0] = if self.pressure_preference {
                    R::from_f64(PRESSURE_PREFERENCE_WEIGHT) * (x[0] - R::from_f64(1.0)).powi(2)
                } else {
                    zero
                };
            }
            BlockKind::Affine {
                constant,
                coefficients,
                phase_one_only,
            } => {
                rows[0] = if *phase_one_only && self.objective.is_some() {
                    zero
                } else {
                    coefficients
                        .iter()
                        .zip(x)
                        .fold(R::from_f64(*constant), |sum, (&a, &v)| {
                            sum + R::from_f64(a) * v
                        })
                };
            }
            BlockKind::Cell {
                index,
                input,
                fuel_external,
                fuel_allowance,
            } => {
                let local: Vec<_> = input.iter().map(|&i| x[i]).collect();
                let point = self
                    .system
                    .optimize_cell(*index, &local, self.defaults)
                    .map_err(|error| error.to_string())?;
                // The block was sized from the build point: the station law must keep the same
                // rows at every iterate, otherwise report it instead of indexing past the end.
                let needed = point.rows.len()
                    + 3
                    + usize::from(*fuel_external)
                    + usize::from(*fuel_allowance);
                if rows.len() != needed {
                    return Err(format!(
                        "station block row count changed: {} at the build point, {needed} here",
                        rows.len()
                    ));
                }
                // Scalar nozzle pressure/momentum rows, then signed mass contributions.
                for (out, (_, value)) in rows.iter_mut().zip(&point.rows) {
                    *out = *value;
                }
                let base = point.rows.len();
                rows[base] = local[2];
                rows[base + 1] = -point.discharge;
                let mut next = base + 2;
                if *fuel_external {
                    rows[next] = point.fuel;
                    next += 1;
                }
                if *fuel_allowance {
                    rows[next] = point.fuel;
                    next += 1;
                }
                rows[next] = match self.objective {
                    Some(Objective::ShaftPower) => point.power,
                    Some(Objective::GasFuel) => point.fuel,
                    None => zero,
                };
            }
        }
        Ok(())
    }
}

pub(super) struct Builder {
    pub(super) bounds: Vec<[f64; 2]>,
    pub(super) constraints: Vec<[f64; 2]>,
    pub(super) start: Vec<f64>,
    pub(super) blocks: Vec<sparse::Block<BlockKind>>,
    pub(super) slack: Vec<(String, usize, usize)>,
    pub(super) relaxations: Vec<usize>,
}

impl Builder {
    fn row(&mut self, bounds: [f64; 2]) -> usize {
        let index = self.constraints.len();
        self.constraints.push(bounds);
        index
    }

    fn variable(&mut self, bounds: [f64; 2], start: f64) -> usize {
        let index = self.bounds.len();
        self.bounds.push(bounds);
        self.start.push(start);
        index
    }

    fn affine(
        &mut self,
        row: sparse::Output,
        constant: f64,
        columns: Vec<usize>,
        coefficients: Vec<f64>,
        phase_one_only: bool,
    ) {
        self.blocks.push(sparse::Block {
            kernel: BlockKind::Affine {
                constant,
                coefficients,
                phase_one_only,
            },
            columns,
            rows: vec![row],
        });
    }

    fn soften(&mut self, label: String, row: usize) {
        let slack = self.variable(NONNEGATIVE, 0.0);
        self.affine(
            sparse::Output::Constraint(row),
            0.0,
            vec![slack],
            vec![1.0],
            false,
        );
        self.affine(sparse::Output::Objective, 0.0, vec![slack], vec![1.0], true);
        self.slack.push((label, slack, row));
    }

    fn bounded(
        &mut self,
        id: &str,
        quantity: &str,
        variable: usize,
        scale: f64,
        bounds: [Option<f64>; 2],
    ) {
        for (bound, side, sign) in [(bounds[0], "minimum", 1.0), (bounds[1], "maximum", -1.0)] {
            if let Some(bound) = bound {
                let row = self.row(NONNEGATIVE);
                self.affine(
                    sparse::Output::Constraint(row),
                    -sign * bound / scale,
                    vec![variable],
                    vec![sign],
                    false,
                );
                self.soften(format!("{id}: {side} {quantity}"), row);
            }
        }
    }
}

pub(super) fn range<T: Copy>(b: &Bounds<T>, get: fn(T) -> f64) -> [Option<f64>; 2] {
    [b.min.map(get), b.max.map(get)]
}

fn seed_pressure(warm: &WarmStart, id: &str, reference: f64) -> f64 {
    warm.pressure_pa_abs.get(id).copied().unwrap_or(reference)
}

pub(super) struct Projection {
    pub(super) rates: BTreeMap<String, usize>,
    pub(super) retained: BTreeMap<usize, Range<usize>>,
    pub(super) contracted: BTreeMap<usize, usize>,
}

impl System<'_> {
    pub(super) fn build_optimizer(
        &self,
        nomination: &Nomination,
        defaults: &SimulationConditions,
        warm: &WarmStart,
        (domain_pressure, preferred_pressure_nodes): ([f64; 2], &[&str]),
        allowance: FuelAllowance,
        mass_tolerance_kg_s: f64,
    ) -> Result<(Builder, Projection), NlpError> {
        let mut builder = Builder {
            bounds: vec![FREE; self.dimension()],
            constraints: Vec::new(),
            start: vec![0.0; self.dimension()],
            blocks: Vec::new(),
            slack: Vec::new(),
            relaxations: Vec::new(),
        };
        let n = self.network.nodes.len();
        let meshes = self.points.len() - self.structure.groups.len();
        let exact_mass_rows: Vec<_> = (0..n + meshes).map(|_| builder.row([0.0, 0.0])).collect();
        let nodes: BTreeMap<_, _> = self
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        for id in preferred_pressure_nodes {
            let point = self.structure.node_group[nodes[id]];
            builder.blocks.push(sparse::Block {
                kernel: BlockKind::PressurePreference,
                columns: vec![self.points[point].column.unwrap()],
                rows: vec![sparse::Output::Objective],
            });
        }
        // Anchor allowance: rate - sum(fuel) <= nominated maximum, as a softened row. The row is
        // filled by the anchor below and by every station in service.
        let anchor_max = nomination
            .boundaries
            .get(&nomination.anchor_id)
            .and_then(|b| b.injection_kg_s.max)
            .map(MassFlow::kg_per_second);
        let covers = allowance == FuelAllowance::AnchorCoversFuel && anchor_max.is_some();
        // When every other boundary is fixed, the exact node balances give
        // rate = sum(fuel) - sum(others), so the row only restates the constant
        // max + sum(others) >= 0. It is then linearly dependent on the equalities and Ipopt
        // loses its constraint qualification: the row is left out, the bound being implied. The
        // replay still applies the explicit bound, so a nomination that is unbalanced beyond the
        // tolerance keeps the row and stays rejected.
        // The anchor covers the fuel drawn in its own component only, as the replay does.
        let zone = crate::nova::components::anchor_zone(self.network, &nomination.anchor_id, defaults);
        let fixed_others: Option<f64> = nomination
            .boundaries
            .iter()
            .filter(|(id, _)| **id != nomination.anchor_id)
            .filter(|(id, _)| zone.as_ref().is_none_or(|zone| zone.nodes.contains(id.as_str())))
            .map(|(_, b)| match (b.injection_kg_s.min, b.injection_kg_s.max) {
                (Some(lo), Some(hi)) if lo.kg_per_second() == hi.kg_per_second() => {
                    Some(lo.kg_per_second())
                }
                _ => None,
            })
            .sum();
        let implied = covers
            && fixed_others
                .zip(anchor_max)
                .is_some_and(|(others, max)| max + others >= -mass_tolerance_kg_s);
        let allowance_row = (covers && !implied)
            .then_some(anchor_max)
            .flatten()
            .map(|max| (builder.row(NONNEGATIVE), max));
        let mut projection = Projection {
            rates: BTreeMap::new(),
            retained: self.cell_ranges.iter().cloned().collect(),
            contracted: BTreeMap::new(),
        };
        for group in self.structure.parallel_station_sharing(self.network, defaults) {
            let columns: Vec<_> = group
                .iter()
                .map(|(edge, _)| self.pressure_count + projection.retained[edge].start)
                .collect();
            let weights: Vec<_> = group.iter().map(|(_, weight)| *weight).collect();
            for (index, fraction) in super::sharing::normalized_weights(&weights)
                .enumerate()
                .skip(1)
            {
                let mut coefficients = vec![-fraction; columns.len()];
                coefficients[index] += 1.0;
                let row = builder.row([0.0, 0.0]);
                builder.affine(
                    sparse::Output::Constraint(row),
                    0.0,
                    columns.clone(),
                    coefficients,
                    false,
                );
            }
        }
        for (i, p) in self.points.iter().enumerate() {
            let column = p
                .column
                .expect("the NLP owns all pressure degrees of freedom");
            let mut observed = seed_pressure(warm, &p.id, self.pressure_ref);
            if i >= self.structure.groups.len()
                && let Some((id, part)) = p.id.rsplit_once('[')
            {
                if let Some(sample) =
                    warm.pipe_internal_pressure_pa_abs
                        .get(id)
                        .and_then(|values| {
                            part.trim_end_matches(']')
                                .parse::<usize>()
                                .ok()
                                .and_then(|j| j.checked_sub(1))
                                .and_then(|j| values.get(j))
                        })
                {
                    observed = *sample;
                }
            }
            builder.bounds[column] = domain_pressure.map(|p| p / self.pressure_ref);
            builder.start[column] = (observed / self.pressure_ref)
                .clamp(builder.bounds[column][0], builder.bounds[column][1]);
        }
        for (i, node) in self.network.nodes.iter().enumerate() {
            let p = self.points[self.structure.node_group[i]].column.unwrap();
            let id = &node.id;
            let source = nomination.boundaries.get(id);
            builder.bounded(
                id,
                "node pressure",
                p,
                self.pressure_ref,
                range(&node.pressure_bounds_pa_abs, Pressure::pascals),
            );
            if let Some(source) = source {
                let mut bounds = range(&source.injection_kg_s, MassFlow::kg_per_second);
                if covers && *id == nomination.anchor_id {
                    // The fixed upper bound is replaced by the coupled row, or by the balance
                    // itself when the row would be redundant.
                    bounds[1] = None;
                }
                let initial = defaults
                    .mass_injection_kg_s
                    .get(id)
                    .map(|q| q.kg_per_second())
                    .or_else(|| bounds[0].zip(bounds[1]).map(|(a, b)| (a + b) / 2.0))
                    .or(bounds[0])
                    .or(bounds[1])
                    .unwrap_or(0.0);
                let rate = builder.variable(FREE, initial / self.flow_ref);
                projection.rates.insert(id.clone(), rate);
                if let Some((row, max)) = allowance_row
                    && *id == nomination.anchor_id
                {
                    builder.affine(
                        sparse::Output::Constraint(row),
                        max / self.flow_ref,
                        vec![rate],
                        vec![-1.0],
                        false,
                    );
                    builder.soften(
                        format!("{id}: maximum nominated flow with fuel allowance"),
                        row,
                    );
                }
                builder.affine(
                    sparse::Output::Constraint(exact_mass_rows[i]),
                    0.0,
                    vec![rate],
                    vec![-1.0],
                    false,
                );
                builder.bounded(id, "nominated flow", rate, self.flow_ref, bounds);
                builder.bounded(
                    id,
                    "node flow",
                    rate,
                    self.flow_ref,
                    range(&node.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
                );
                builder.bounded(
                    id,
                    "nominated pressure",
                    p,
                    self.pressure_ref,
                    range(&source.pressure_pa_abs, Pressure::pascals),
                );
            } else if !node.mass_flow_bounds_kg_s.is_empty() {
                let rate = builder.variable([0.0, 0.0], 0.0);
                builder.bounded(
                    id,
                    "unlisted node flow",
                    rate,
                    self.flow_ref,
                    range(&node.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
                );
            }
        }
        for &i in &self.structure.contracted {
            let link = self.network.elements[i].link();
            let a = nodes[link.from.as_str()];
            let b = nodes[link.to.as_str()];
            let circulation = self.structure.zero_circulation.contains(&i);
            let start = warm.mass_flow_kg_s.get(&link.id).copied().unwrap_or(0.0) / self.flow_ref;
            let bound = if circulation { [0.0, 0.0] } else { FREE };
            let flow = builder.variable(bound, if circulation { 0.0 } else { start });
            projection.contracted.insert(i, flow);
            for (row, sign) in [(a, 1.0), (b, -1.0)] {
                builder.affine(
                    sparse::Output::Constraint(exact_mass_rows[row]),
                    0.0,
                    vec![flow],
                    vec![sign],
                    false,
                );
            }
            builder.bounded(
                &link.id,
                "link flow",
                flow,
                self.flow_ref,
                range(&link.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
            );
            if let Some(RegulationControl::DirectedBypass { direction }) = defaults.regulation.get(&link.id) {
                let direction_bound = match direction {
                    crate::network::StationBypassDirection::Forward => [Some(0.0), None],
                    crate::network::StationBypassDirection::Backward => [None, Some(0.0)],
                };
                builder.bounded(&link.id, "bypass direction", flow, self.flow_ref, direction_bound);
            }
        }
        // Closed/contracted-off elements still certify their published bounds.
        for &i in self
            .structure
            .closed
            .iter()
            .chain(&self.structure.zero_active)
        {
            let link = self.network.elements[i].link();
            let flow = builder.variable([0.0, 0.0], 0.0);
            builder.bounded(
                &link.id,
                "link flow",
                flow,
                self.flow_ref,
                range(&link.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
            );
            // A closed valve holds back two pressure zones; its published differential cap
            // is still certified by the replay, so the search must respect it as well.
            if let Element::Valve {
                max_differential_pa: Some(cap),
                ..
            } = &self.network.elements[i]
                && self.structure.closed.contains(&i)
            {
                let column = |id: &str| {
                    self.points[self.structure.node_group[nodes[id]]]
                        .column
                        .unwrap()
                };
                let (p_from, p_to) = (column(link.from.as_str()), column(link.to.as_str()));
                if p_from != p_to {
                    for (side, sign) in [("positive", 1.0), ("negative", -1.0)] {
                        let row = builder.row(NONNEGATIVE);
                        builder.affine(
                            sparse::Output::Constraint(row),
                            cap / self.pressure_ref,
                            vec![p_from, p_to],
                            vec![-sign, sign],
                            false,
                        );
                        builder.soften(format!("{}: {side} valve differential", link.id), row);
                    }
                }
            }
        }
        for (index, cell) in self.cells.iter().enumerate() {
            let flow = self.pressure_count + index;
            let link = self.network.elements[cell.element].link();
            let reference = &projection.retained[&cell.element];
            let from_row = if index == reference.start {
                nodes[link.from.as_str()]
            } else {
                n + cell.from - self.structure.groups.len()
            };
            let to_row = if index + 1 == reference.end {
                nodes[link.to.as_str()]
            } else {
                n + cell.to - self.structure.groups.len()
            };
            let p_a = self.points[cell.from].column.unwrap();
            let p_b = self.points[cell.to].column.unwrap();
            builder.start[flow] =
                warm.mass_flow_kg_s.get(&link.id).copied().unwrap_or(0.0) / self.flow_ref;
            builder.bounded(
                &link.id,
                "link flow",
                flow,
                self.flow_ref,
                range(&link.mass_flow_bounds_kg_s, MassFlow::kg_per_second),
            );
            if let Element::Pipe {
                pressure_max_pa_abs: Some(limit),
                ..
            } = &self.network.elements[cell.element]
            {
                for p in [p_a, p_b] {
                    builder.bounded(
                        &link.id,
                        "pipe pressure",
                        p,
                        self.pressure_ref,
                        [None, Some(limit.pascals())],
                    );
                }
            }
            let mut inputs = vec![p_a, p_b, flow];
            let external = if let Law::Station(station) = &cell.law {
                if matches!(
                    defaults.stations.get(&link.id),
                    Some(StationControl::InService(_))
                ) {
                    builder.bounds[flow][0] = 0.0;
                    builder.start[flow] = builder.start[flow].max(1e-4);
                }
                inputs.extend(station.extra.clone());
                let ports = StationPorts {
                    p_in_pa_abs: builder.start[p_a] * self.pressure_ref,
                    p_out_pa_abs: builder.start[p_b] * self.pressure_ref,
                    m_in_kg_s: builder.start[flow] * self.flow_ref,
                };
                for ((i, unknown), value) in station
                    .extra
                    .clone()
                    .zip(station.law.unknowns())
                    .zip(station.law.initial_values(ports))
                {
                    let limits = if unknown.id.ends_with("/discharge_pressure") {
                        domain_pressure.map(|p| p / unknown.scale)
                    } else if unknown.id.ends_with("/speed") {
                        [1e-6, f64::INFINITY]
                    } else {
                        NONNEGATIVE
                    };
                    builder.bounds[i] = limits;
                    builder.start[i] = (value / unknown.scale).clamp(limits[0], limits[1]);
                }
                station.fuel_node
            } else {
                None
            };
            let local: Vec<_> = inputs.iter().map(|&i| builder.start[i]).collect();
            let mechanics = self.optimize_cell(index, &local, defaults)?;
            let mut rows = Vec::new();
            for (kind, _) in mechanics.rows {
                let row = match kind {
                    RowType::Equality => builder.row([0.0, 0.0]),
                    RowType::Nonnegative(soft) => {
                        let row = builder.row(NONNEGATIVE);
                        if let Some(label) = soft {
                            builder.soften(format!("{}: {label}", link.id), row);
                        }
                        row
                    }
                    RowType::ComplementarityProduct => {
                        let row = builder.row([f64::NEG_INFINITY, 0.0]);
                        builder.relaxations.push(row);
                        row
                    }
                };
                rows.push(sparse::Output::Constraint(row));
            }
            rows.extend(
                [from_row, to_row]
                    .into_iter()
                    .chain(external)
                    .map(|j| sparse::Output::Constraint(exact_mass_rows[j])),
            );
            let fuel_allowance = allowance_row.is_some()
                && matches!(cell.law, Law::Station(_))
                && matches!(
                    defaults.stations.get(&link.id),
                    Some(StationControl::InService(_))
                )
                && zone
                    .as_ref()
                    .is_none_or(|zone| zone.fuel_stations.contains(&link.id));
            if let (Some((row, _)), true) = (allowance_row, fuel_allowance) {
                rows.push(sparse::Output::Constraint(row));
            }
            rows.push(sparse::Output::Objective);
            let mut unique = inputs.clone();
            unique.sort_unstable();
            unique.dedup();
            let input = inputs
                .iter()
                .map(|i| unique.binary_search(i).unwrap())
                .collect();
            builder.blocks.push(sparse::Block {
                kernel: BlockKind::Cell {
                    index,
                    input,
                    fuel_external: external.is_some(),
                    fuel_allowance,
                },
                columns: unique,
                rows,
            });
        }
        Ok((builder, projection))
    }
}

pub(super) fn variable_domains(
    config: &SteadyConfig<'_>,
    network: &Network,
    conditions: &SimulationConditions,
) -> Result<[f64; 2], NlpError> {
    if let Some((table, _)) = config.table {
        if table.source_eos() != config.eos.specification() {
            return Err(NlpError::Input(
                "interpolant and direct EOS fingerprints differ".into(),
            ));
        }
        let specification = table.specification();
        if matches!(specification.temperature, TemperatureGrid::Isothermal(_))
            && network.elements.iter().any(|e| {
                let Element::CompressorStation {
                    link,
                    equipment: Some(equipment),
                    ..
                } = e
                else {
                    return false;
                };
                let Some(StationControl::InService(control)) = conditions.stations.get(&link.id)
                else {
                    return false;
                };
                equipment
                    .configurations
                    .iter()
                    .any(|c| c.id == control.configuration_id && c.stages.len() > 1)
            })
        {
            return Err(NlpError::Unsupported(
                "series compression or a parallel mixer requires a temperature-dependent EOS interpolant".into(),
            ));
        }
        Ok(specification.pressure.endpoints())
    } else if matches!(
        config.eos.specification(),
        Some(EosSpecification::IdealGas { .. })
    ) {
        // Absolute pressure must be positive. Using one pascal keeps every trial in the EOS domain.
        Ok([1.0, f64::INFINITY])
    } else {
        Err(NlpError::Unsupported(
            "direct nonideal gas properties do not expose exact second derivatives; supply a matched EOS interpolant".into(),
        ))
    }
}
