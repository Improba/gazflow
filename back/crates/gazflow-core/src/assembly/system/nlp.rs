//! Stationary optimization blocks. Each nonlinear contribution is evaluated by the
//! simulation element law, with its discrete mode selected before optimization.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use crate::{
    assembly::structure,
    elements::{Constraint, station::law::StationPorts},
    gas::{eos::EosSpecification, table::TemperatureGrid},
    network::{
        Bounds, NodeKind, RegulationControl, StationControl, StationSetpoint,
        regulation::ServiceControl,
    },
    nova::{
        nlp::{
            Candidate, NlpError, NlpOptions, Objective, PhaseOnePoint, PhaseOneReport,
            SearchResult, Violation, ipopt, sparse,
        },
        verify::{FuelAllowance, Nomination, Tolerance},
    },
    result::ModelStamp,
    steady::{self, WarmStart},
    units::{MassFlow, Pressure},
};

use super::*;

// A numerical power scale of 100 kJ/kg times the network flow reference.
const POWER_PER_FLOW_SCALE_J_KG: f64 = 100_000.0;

const FREE: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];
const NONNEGATIVE: [f64; 2] = [0.0, f64::INFINITY];

enum RowType {
    Equality,
    Nonnegative(Option<String>),
    ComplementarityProduct,
}

/// Each cell gives mechanics, port conservation and the station objective in one AD block.
struct Mechanics<R> {
    rows: Vec<(RowType, R)>,
    discharge: R,
    fuel: R,
    power: R,
}

fn constraint_rows<R: Real>(
    constraints: impl IntoIterator<Item = Constraint<R>>,
) -> Vec<(RowType, R)> {
    let mut rows = Vec::new();
    for constraint in constraints {
        match constraint {
            Constraint::Equality(value) => rows.push((RowType::Equality, value)),
            Constraint::NonNegative(value) => rows.push((RowType::Nonnegative(None), value)),
            Constraint::Complementarity { left, right } => rows.extend([
                (RowType::Nonnegative(None), left),
                (RowType::Nonnegative(None), right),
                (RowType::ComplementarityProduct, left * right),
            ]),
        }
    }
    rows
}

impl System<'_> {
    fn optimize_cell<R: Real>(
        &self,
        index: usize,
        local: &[R],
        defaults: &SimulationConditions,
    ) -> Result<Mechanics<R>, NlpError> {
        let cell = &self.cells[index];
        let id = &self.network.elements[cell.element].link().id;
        let [a, b, q] = [local[0], local[1], local[2]];
        let pressure_scale = R::from_f64(self.pressure_ref);
        let flow_scale = R::from_f64(self.flow_ref);
        let y = [a * pressure_scale, b * pressure_scale, q * flow_scale];
        let zero = R::from_f64(0.);
        let error =
            |message: &dyn std::fmt::Display| NlpError::Assembly(format!("{id}: {message}"));
        let mut discharge = q;
        let mut fuel = zero;
        let mut power = zero;
        let rows = match &cell.law {
            Law::Station(station) => match defaults.stations.get(id) {
                Some(StationControl::InService(service)) => {
                    let internals: Vec<_> = station
                        .law
                        .unknowns()
                        .iter()
                        .zip(&local[3..])
                        .map(|(unknown, &value)| value * R::from_f64(unknown.scale))
                        .collect();
                    let point = station
                        .law
                        .compression_domain(
                            StationPorts {
                                p_in_pa_abs: y[0],
                                p_out_pa_abs: y[1],
                                m_in_kg_s: y[2],
                            },
                            &internals,
                            &self.gas,
                        )
                        .map_err(|why| error(&why))?;
                    discharge = point.balance.m_out_kg_s / flow_scale;
                    fuel = point.balance.fuel_kg_s / flow_scale;
                    power = point.mechanical_power_w
                        / R::from_f64(POWER_PER_FLOW_SCALE_J_KG * self.flow_ref);
                    let mut rows: Vec<_> = point
                        .equations
                        .into_iter()
                        .map(|value| (RowType::Equality, value))
                        .chain(point.margins.into_iter().map(|(quantity, value)| {
                            (RowType::Nonnegative(Some(format!("{quantity:?}"))), value)
                        }))
                        .collect();
                    if matches!(
                        service.setpoint,
                        StationSetpoint::OutletPressurePaAbs { .. }
                            | StationSetpoint::PressureRatio { .. }
                    ) {
                        rows.push((
                            RowType::Nonnegative(Some("forward pressure command".into())),
                            b - a,
                        ));
                    }
                    if let Some((left, right)) = point.recycle {
                        rows.extend(constraint_rows([Constraint::Complementarity {
                            left,
                            right,
                        }]));
                    }
                    rows
                }
                Some(StationControl::ForcedBypass) => {
                    let equality = station.law.bypass_characteristic()
                        == crate::network::StationBypassCharacteristic::GasLibOpenValve;
                    let headroom = b - a;
                    let mut rows = if equality {
                        vec![(RowType::Equality, headroom)]
                    } else {
                        constraint_rows([Constraint::Complementarity {
                            left: q,
                            right: headroom,
                        }])
                    };
                    let [min, max] = station.law.bypass_bounds_kg_s();
                    for (bound, signed, label) in [
                        (min, q, "minimum bypass flow"),
                        (max, -q, "maximum bypass flow"),
                    ] {
                        if let Some(value) = bound {
                            let s = if label.starts_with("minimum") {
                                1.0
                            } else {
                                -1.0
                            };
                            rows.push((
                                RowType::Nonnegative(Some(label.into())),
                                signed - R::from_f64(s * value / self.flow_ref),
                            ));
                        }
                    }
                    rows
                }
                _ => {
                    return Err(NlpError::Input(format!(
                        "missing active station command for {id}"
                    )));
                }
            },
            Law::Active(ActiveDevice::Check(valve)) => {
                constraint_rows(valve.constraints(&y).map_err(|why| error(&why))?)
            }
            Law::Active(ActiveDevice::Regulator { law, terminal_drag }) => {
                let domain = law
                    .adjustable_domain(
                        &y,
                        terminal_loss(&y, &self.gas, *terminal_drag).map_err(|why| error(&why))?,
                    )
                    .map_err(|why| error(&why))?;
                let mut rows = constraint_rows(domain.physics);
                rows.extend(
                    domain
                        .limits
                        .into_iter()
                        .map(|(label, value)| (RowType::Nonnegative(Some(label.into())), value)),
                );
                rows
            }
            // A fixed loss goes through the default branch: the simulation's regularized law
            // ξ·ṁ/√(ṁ²+ε²), with the same function and ε, so replay and NLP cannot diverge.
            _ => vec![(
                RowType::Equality,
                self.residual(cell, [a, b, q], NcpMethod::Min, R::DERIVATIVE_ORDER > 0)
                    .map_err(NlpError::Assembly)?,
            )],
        };
        Ok(Mechanics {
            rows,
            discharge,
            fuel,
            power,
        })
    }
}

enum BlockKind {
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

struct Equations<'a, 'b> {
    system: &'b System<'a>,
    defaults: &'b SimulationConditions,
    objective: Option<Objective>,
    pressure_preference: bool,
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

struct Builder {
    bounds: Vec<[f64; 2]>,
    constraints: Vec<[f64; 2]>,
    start: Vec<f64>,
    blocks: Vec<sparse::Block<BlockKind>>,
    slack: Vec<(String, usize, usize)>,
    relaxations: Vec<usize>,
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

fn range<T: Copy>(b: &Bounds<T>, get: fn(T) -> f64) -> [Option<f64>; 2] {
    [b.min.map(get), b.max.map(get)]
}

fn seed_pressure(warm: &WarmStart, id: &str, reference: f64) -> f64 {
    warm.pressure_pa_abs.get(id).copied().unwrap_or(reference)
}

struct Projection {
    rates: BTreeMap<String, usize>,
    retained: BTreeMap<usize, Range<usize>>,
    contracted: BTreeMap<usize, usize>,
}

impl System<'_> {
    fn build_optimizer(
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

impl Projection {
    /// Retained regulators in parallel between the same two pressure zones, without droop and
    /// without a flow setpoint from the user, would all receive the same outlet setpoint: the
    /// replay refuses such a command as an indeterminate flow sharing. The first of each group
    /// (by identifier) keeps the pressure setpoint; the identifiers returned here are the
    /// others, which take a flow setpoint instead.
    fn flow_sharing_regulators(
        &self,
        system: &System<'_>,
        commands: &SimulationConditions,
    ) -> BTreeSet<String> {
        let nodes: BTreeMap<_, _> = system
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let mut groups = BTreeMap::<(usize, usize), Vec<&str>>::new();
        for (i, element) in system.network.elements.iter().enumerate() {
            if !matches!(element, Element::Regulator { .. }) || !self.retained.contains_key(&i) {
                continue;
            }
            let link = element.link();
            let free = match commands.regulation.get(&link.id) {
                Some(RegulationControl::InService(service)) => {
                    service.flow_setpoint_kg_s.is_none() && service.droop_pa_per_kg_s == 0.0
                }
                _ => true,
            };
            if free {
                groups
                    .entry((
                        system.structure.node_group[nodes[link.from.as_str()]],
                        system.structure.node_group[nodes[link.to.as_str()]],
                    ))
                    .or_default()
                    .push(&link.id);
            }
        }
        groups
            .into_values()
            .flat_map(|mut ids| {
                ids.sort_unstable();
                ids.into_iter().skip(1).map(str::to_owned).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Keep the common pressure command of one group between each pair of pressure zones.
    /// Other commands would otherwise become incompatible with it after the NLP moves the pressures.
    fn flow_sharing_stations(
        &self,
        system: &System<'_>,
        commands: &SimulationConditions,
    ) -> BTreeSet<String> {
        let nodes: BTreeMap<_, _> = system
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (i, element) in system.network.elements.iter().enumerate() {
            if !matches!(element, Element::CompressorStation { .. })
                || !self.retained.contains_key(&i)
            {
                continue;
            }
            let link = element.link();
            if let Some(StationControl::InService(service)) = commands.stations.get(&link.id)
                && let Some(setpoint) = service.setpoint.pressure_group()
            {
                groups
                    .entry((
                        system.structure.node_group[nodes[link.from.as_str()]],
                        system.structure.node_group[nodes[link.to.as_str()]],
                    ))
                    .or_default()
                    .push((link.id.as_str(), setpoint));
            }
        }
        groups
            .into_values()
            .flat_map(|mut members| {
                members.sort_unstable();
                let leader = members[0].1;
                members
                    .into_iter()
                    .filter(move |(_, setpoint)| *setpoint != leader)
                    .map(|(id, _)| id.to_owned())
            })
            .collect()
    }

    fn candidate(
        &self,
        system: &System<'_>,
        defaults: &SimulationConditions,
        nomination: &Nomination,
        x: &[f64],
    ) -> Result<(SimulationConditions, WarmStart), NlpError> {
        let as_pressure = |value| {
            Pressure::from_pascals(value).map_err(|why| NlpError::Assembly(why.to_string()))
        };
        let as_rate = |value| {
            MassFlow::from_kg_per_second(value).map_err(|why| NlpError::Assembly(why.to_string()))
        };
        let p = |i| system.pressure(i, x) * system.pressure_ref;
        let mut state = WarmStart::default();
        for (i, node) in system.network.nodes.iter().enumerate() {
            state
                .pressure_pa_abs
                .insert(node.id.clone(), p(system.structure.node_group[i]));
        }
        let mut commands = defaults.clone();
        commands.pressure_pa_abs.clear();
        commands.mass_injection_kg_s.clear();
        let anchor = &nomination.anchor_id;
        commands
            .pressure_pa_abs
            .insert(anchor.clone(), as_pressure(state.pressure_pa_abs[anchor])?);
        for (id, &column) in &self.rates {
            if id != anchor {
                commands
                    .mass_injection_kg_s
                    .insert(id.clone(), as_rate(x[column] * system.flow_ref)?);
            }
        }
        let flow_sharing = self.flow_sharing_regulators(system, &commands);
        let sharing_stations = self.flow_sharing_stations(system, &commands);
        for (i, element) in system.network.elements.iter().enumerate() {
            let link = element.link();
            let id = &link.id;
            let retained = self.retained.get(&i);
            let value = retained
                .map(|r| x[system.pressure_count + r.start] * system.flow_ref)
                .or_else(|| self.contracted.get(&i).map(|&j| x[j] * system.flow_ref))
                .unwrap_or(0.0);
            state.mass_flow_kg_s.insert(id.clone(), value);
            if let Some(r) = retained {
                if r.len() > 1 {
                    let internal = system.cells[r.start..r.end - 1]
                        .iter()
                        .map(|cell| p(cell.to))
                        .collect();
                    state
                        .pipe_internal_pressure_pa_abs
                        .insert(id.clone(), internal);
                }
                if let Law::Station(station) = &system.cells[r.start].law
                    && let Some(StationControl::InService(service)) = commands.stations.get_mut(id)
                {
                    service.setpoint = match &service.setpoint {
                        // The pressure is held by another station of the parallel group;
                        // this one carries the flow of the point.
                        StationSetpoint::OutletPressurePaAbs { .. }
                        | StationSetpoint::InletPressurePaAbs { .. }
                        | StationSetpoint::PressureRatio { .. }
                            if sharing_stations.contains(id) =>
                        {
                            service.load_sharing = None;
                            StationSetpoint::InletMassFlowKgS {
                                value: as_rate(value.max(0.0))?,
                            }
                        }
                        StationSetpoint::OutletPressurePaAbs { .. } => {
                            StationSetpoint::OutletPressurePaAbs {
                                value: as_pressure(state.pressure_pa_abs[&link.to])?,
                            }
                        }
                        StationSetpoint::InletPressurePaAbs { .. } => {
                            StationSetpoint::InletPressurePaAbs {
                                value: as_pressure(state.pressure_pa_abs[&link.from])?,
                            }
                        }
                        StationSetpoint::InletMassFlowKgS { .. } => {
                            StationSetpoint::InletMassFlowKgS {
                                value: as_rate(value)?,
                            }
                        }
                        StationSetpoint::PressureRatio { .. } => StationSetpoint::PressureRatio {
                            value: (state.pressure_pa_abs[&link.to]
                                / state.pressure_pa_abs[&link.from])
                                .max(1.),
                        },
                        StationSetpoint::SpeedPerS { machine_id, .. } => {
                            let name = format!("machine/{machine_id}/speed");
                            let (j, unknown) = station
                                .law
                                .unknowns()
                                .iter()
                                .enumerate()
                                .find(|(_, u)| u.id == name)
                                .ok_or_else(|| {
                                    NlpError::Assembly(format!(
                                        "missing optimized shaft: {id}/{machine_id}"
                                    ))
                                })?;
                            StationSetpoint::SpeedPerS {
                                machine_id: machine_id.clone(),
                                value: x[station.extra.start + j] * unknown.scale,
                            }
                        }
                    };
                }
                if matches!(element, Element::Regulator { .. }) {
                    let command = match commands.regulation.get(id) {
                        Some(RegulationControl::InService(command)) => *command,
                        _ => ServiceControl::default(),
                    };
                    let at_flow =
                        state.pressure_pa_abs[&link.to] + command.droop_pa_per_kg_s * value;
                    let service = if flow_sharing.contains(id) {
                        // The pressure is held by another regulator of the parallel group;
                        // this one carries the flow of the point.
                        ServiceControl {
                            pressure_setpoint_pa_abs: None,
                            flow_setpoint_kg_s: Some(as_rate(value.max(0.0))?),
                            ..command
                        }
                    } else {
                        ServiceControl {
                            pressure_setpoint_pa_abs: Some(as_pressure(at_flow)?),
                            flow_setpoint_kg_s: None,
                            ..command
                        }
                    };
                    commands
                        .regulation
                        .insert(id.clone(), RegulationControl::InService(service));
                }
            }
        }
        Ok((commands, state))
    }
}

fn variable_domains(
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

pub(crate) fn validate_nomination(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
) -> Result<f64, NlpError> {
    if !defaults.normal_volume_flow.is_empty() {
        return Err(NlpError::Input(
            "normal-volume boundaries are supported only in stationary quality simulations".into(),
        ));
    }
    let anchor = &nomination.anchor_id;
    if defaults.pressure_pa_abs.len() != 1 || !nomination.boundaries.contains_key(anchor) {
        return Err(NlpError::Input(
            "the default study must have exactly the declared pressure anchor".into(),
        ));
    }
    let reference = defaults.pressure_pa_abs.get(anchor).ok_or_else(|| {
        NlpError::Input("the default study does not contain its declared pressure anchor".into())
    })?;
    for (id, interval) in &nomination.boundaries {
        if !network
            .nodes
            .iter()
            .any(|node| node.id == *id && node.kind != NodeKind::Interior)
            || interval.injection_kg_s.is_empty()
            || matches!(range(&interval.injection_kg_s,MassFlow::kg_per_second),[Some(a),Some(b)] if a>b)
            || matches!(range(&interval.pressure_pa_abs,Pressure::pascals),[Some(a),Some(b)] if a>b)
        {
            return Err(NlpError::Input(format!("invalid nominated boundary {id}")));
        }
    }
    if defaults.mass_injection_kg_s.iter().any(|(id, rate)| {
        (id == anchor || !nomination.boundaries.contains_key(id)) && rate.kg_per_second() != 0.0
    }) {
        return Err(NlpError::Input(
            "a default injection is imposed outside the declared non-anchor nomination".into(),
        ));
    }
    Ok(reference.pascals())
}

fn information(
    slack: &[(String, usize, usize)],
    x: &[f64],
    values: &[f64],
) -> (f64, Vec<Violation>) {
    let mut violations: Vec<_> = slack
        .iter()
        .filter_map(|(label, column, row)| {
            let normalized = (x[*column] - values[*row]).max(0.0);
            (normalized > 0.0).then(|| Violation {
                label: label.clone(),
                normalized,
            })
        })
        .collect();
    let sum = violations.iter().map(|r| r.normalized).sum();
    violations.sort_by(|a, b| {
        b.normalized
            .total_cmp(&a.normalized)
            .then_with(|| a.label.cmp(&b.label))
    });
    (sum, violations)
}

fn perturb(state: &mut [f64], bounds: &[[f64; 2]], seed: &mut u64) {
    for (value, bounds) in state.iter_mut().zip(bounds) {
        *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut word = *seed;
        word = (word ^ (word >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let u = ((word ^ (word >> 31)) >> 11) as f64 / (1_u64 << 53) as f64;
        *value = (*value * (0.9 + 0.2 * u)).clamp(bounds[0], bounds[1]);
    }
}

/// Acceptance of a point on the constraint rows. Every row but the relaxed products is judged
/// against `acceptance` (so a complementarity factor may be negative by at most `acceptance`).
/// A product row `a·b ≤ τ` is judged against its own level τ, the bound it carries, with only
/// the constraint tolerance given to the solver (`product_slack`) as allowance: judging it with
/// `acceptance` would admit `a·b` up to `acceptance`, although τ_target is `acceptance²`.
/// Returns the largest violation (a product counts for its excess over τ beyond the allowance)
/// and whether the point is acceptable.
fn judge_rows(
    values: &[f64],
    bounds: &[[f64; 2]],
    relaxations: &[usize],
    acceptance: f64,
    product_slack: f64,
) -> (f64, bool) {
    let mut residual = 0.0_f64;
    let mut excess = 0.0_f64;
    for (row, (&value, &[lo, hi])) in values.iter().zip(bounds).enumerate() {
        if !value.is_finite() {
            return (f64::INFINITY, false);
        }
        if relaxations.contains(&row) {
            excess = excess.max(value - hi - product_slack);
        } else {
            residual = residual.max(lo - value).max(value - hi);
        }
    }
    let residual = residual.max(excess);
    (residual, residual <= acceptance && excess <= 0.0)
}

/// Relaxation levels `a·b ≤ τ`, solved in order: strictly decreasing, the target last, no level
/// below the target. Without complementarity the single level is the target.
pub(crate) fn relaxation_schedule(target_tau: f64, has_relaxations: bool) -> Vec<f64> {
    let mut schedule = Vec::new();
    if has_relaxations {
        for tau in [1e-3, 1e-5, 1e-7, 1e-9] {
            if tau > target_tau {
                schedule.push(tau)
            }
        }
    }
    schedule.push(target_tau);
    schedule
}

/// Normalized violation the search tolerates on a constraint row. The replay judges machine and
/// regulator envelopes with the solver's relative tolerance (`active_mode`, station margins), so
/// the search never accepts a point looser than that, whatever the declared tolerances say.
pub(crate) fn acceptance_level(
    tolerance: Tolerance,
    flow_ref: f64,
    pressure_ref: f64,
    replay_mode_tolerance: f64,
) -> f64 {
    (tolerance.mass_kg_s / flow_ref)
        .min(tolerance.pressure_pa / pressure_ref)
        .min(tolerance.replay_relative)
        .min(replay_mode_tolerance)
}

pub(crate) fn optimize(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    options: &NlpOptions,
    preferred_pressure_nodes: &[&str],
) -> Result<SearchResult, NlpError> {
    use ipopt::Evaluate;
    config
        .validate(stamp.model_options(), stamp.eos_evaluation())
        .map_err(|why| NlpError::Input(why.into()))?;
    let reference = validate_nomination(network, nomination, defaults)?;
    let pressure_domain = variable_domains(config, network, defaults)?;
    let warm = steady::solve(network, defaults, config, None, stamp.clone())
        .ok()
        .map_or_else(WarmStart::default, |solution| {
            WarmStart::from(solution.values())
        });
    let mut structure = structure::build_for_optimization(network, defaults)
        .map_err(|why| NlpError::Assembly(why.to_string()))?;
    // The pressure in the default simulation is an initialization and scale only. All
    // terminal injections, including the nominated anchor, are explicit NLP unknowns.
    structure.fixed_pressure_pa.clear();
    let system = System::prepare_with_pressure_reference(
        network,
        &structure,
        config,
        stamp.model_options(),
        defaults,
        reference,
        None,
    )
    .map_err(|why| NlpError::Assembly(format!("{} ({:?})", why.reason, why.objects)))?;
    let (builder, projection) =
        system.build_optimizer(
            nomination,
            defaults,
            &warm,
            (pressure_domain, preferred_pressure_nodes),
            options.fuel,
            options.tolerance.mass_kg_s,
        )?;
    let Builder {
        bounds,
        constraints,
        start,
        blocks,
        slack,
        relaxations,
    } = builder;
    let (tape, mut definition) =
        sparse::Sparse::prepare(blocks, bounds, constraints).map_err(NlpError::Assembly)?;
    let first_equations = Equations {
        system: &system,
        defaults,
        objective: None,
        pressure_preference: false,
    };
    let first = tape.evaluator(&first_equations);
    let acceptance = acceptance_level(
        options.tolerance,
        system.flow_ref,
        system.pressure_ref,
        stamp.solver_options().relative_tolerance,
    );
    let ipopt_tolerance = (acceptance * 0.1).clamp(1e-12, 1e-8);
    let target_tau = acceptance.powi(2);
    let schedule = relaxation_schedule(target_tau, !relaxations.is_empty());
    let mut values = vec![0.0; definition.constraint_bounds.len()];
    let mut chosen = None;
    let mut report = PhaseOneReport {
        starts_completed: 0,
        solver_status: None,
        normalized_sum: None,
        maximum_constraint_residual: None,
        largest_violations: Vec::new(),
        all_violations: Vec::new(),
        flow_reference_kg_s: system.flow_ref,
        best_point: None,
        diagnostic: None,
    };
    let mut seed = options.seed;
    for attempt in 0..options.starts {
        let mut x = start.clone();
        if attempt != 0 {
            perturb(&mut x, &definition.variable_bounds, &mut seed);
        }
        if first.constraints(&x, &mut values).is_ok() {
            for (_, column, row) in &slack {
                x[*column] = (-values[*row]).max(0.0);
            }
        }
        let mut last_status = None;
        let mut diagnostic = None;
        for &tau in &schedule {
            for &row in &relaxations {
                definition.constraint_bounds[row][1] = tau;
            }
            let step = ipopt::solve(
                &definition,
                &first,
                &mut x,
                options.max_iterations,
                ipopt_tolerance,
            )
            .map_err(NlpError::Ipopt)?;
            last_status = Some(step.status);
            diagnostic = step.last_callback_error;
        }
        report.starts_completed += 1;
        if let Err(why) = first.constraints(&x, &mut values) {
            if report.best_point.is_none() {
                report.solver_status = last_status;
                report.diagnostic = Some(why);
            }
            continue;
        }
        let (sum, violations) = information(&slack, &x, &values);
        let (residual, feasible) = judge_rows(
            &values,
            &definition.constraint_bounds,
            &relaxations,
            acceptance,
            ipopt_tolerance,
        );
        let improves = match (report.maximum_constraint_residual, report.normalized_sum) {
            (Some(old_residual), Some(old_sum)) => match (feasible, old_residual <= acceptance) {
                (true, false) => true,
                (false, true) => false,
                (true, true) => sum < old_sum,
                (false, false) => (residual, sum) < (old_residual, old_sum),
            },
            _ => true,
        };
        if improves {
            report.normalized_sum = Some(sum);
            report.maximum_constraint_residual = Some(residual);
            report.largest_violations = violations.iter().take(8).cloned().collect();
            report.all_violations = violations;
            report.solver_status = last_status;
            report.diagnostic = diagnostic;
            report.best_point = projection
                .candidate(&system, defaults, nomination, &x)
                .ok()
                .map(|(replay_commands, state)| Box::new(PhaseOnePoint {
                    pressure_pa_abs: state.pressure_pa_abs,
                    mass_flow_kg_s: state.mass_flow_kg_s,
                    boundary_injection_kg_s: projection
                        .rates
                        .iter()
                        .map(|(id, &column)| (id.clone(), x[column] * system.flow_ref))
                        .collect(),
                    replay_commands,
                }));
        }
        if sum <= acceptance && feasible {
            chosen = Some(x);
            break;
        }
    }
    let Some(mut x) = chosen else {
        return Ok(SearchResult::NotFound(report));
    };
    let phase_one_point = x.clone();
    for (_, col, _) in &slack {
        definition.variable_bounds[*col] = [0.0, 0.0];
        x[*col] = 0.0;
    }
    let phase_two_equations = Equations {
        system: &system,
        defaults,
        objective: Some(options.objective),
        pressure_preference: !preferred_pressure_nodes.is_empty(),
    };
    let second = tape.evaluator(&phase_two_equations);
    let result = ipopt::solve(
        &definition,
        &second,
        &mut x,
        options.max_iterations,
        ipopt_tolerance,
    )
    .map_err(NlpError::Ipopt)?;
    let objective_scale = match options.objective {
        Objective::ShaftPower => POWER_PER_FLOW_SCALE_J_KG * system.flow_ref,
        Objective::GasFuel => system.flow_ref,
    };
    let phase_two_objective_si = if matches!(result.status, 0 | 1 | 6)
        && second.constraints(&x, &mut values).is_ok()
        && judge_rows(
            &values,
            &definition.constraint_bounds,
            &relaxations,
            acceptance,
            ipopt_tolerance,
        )
        .1
    {
        let objective = if phase_two_equations.pressure_preference {
            let physical_equations = Equations {
                pressure_preference: false,
                ..phase_two_equations
            };
            tape.evaluator(&physical_equations)
                .objective(&x)
                .map_err(NlpError::Assembly)?
        } else {
            result.objective
        };
        Some(objective * objective_scale)
    } else {
        x = phase_one_point;
        None
    };
    let (conditions, state) = projection.candidate(&system, defaults, nomination, &x)?;
    Ok(SearchResult::Candidate(Box::new(Candidate {
        conditions,
        state,
        phase_one: report,
        phase_two_objective_si,
        phase_two_solver_status: result.status,
        phase_two_diagnostic: result.last_callback_error,
        optimization_stamp: stamp,
        interpolant: config.table.map(|(table, _)| table.specification().clone()),
        interpolant_source_fractions: config.table.map(|(_, fractions)| fractions.to_vec()),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressure_preference_leaves_phase_one_and_the_physical_objective_unchanged() {
        use crate::gas::{
            composition::{Component, Composition},
            eos::IdealGas,
        };
        use crate::options::{EosModel, ModelOptions, SolverOptions};
        use crate::result::{EosEvaluation, Fingerprint};
        use crate::units::Temperature;
        use serde_json::json;

        let network: Network = serde_json::from_value(json!({
            "nodes": [{"id":"a","kind":"entry","elevation_m":0},
                      {"id":"b","kind":"exit","elevation_m":0},
                      {"id":"c","kind":"entry","elevation_m":0},
                      {"id":"d","kind":"exit","elevation_m":0}],
            "edges": [{"id":"ab","kind":"short_pipe","from":"a","to":"b"},
                      {"id":"cd","kind":"short_pipe","from":"c","to":"d"},
                      {"id":"bc","kind":"valve","from":"b","to":"c"}]
        }))
        .unwrap();
        let defaults: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":4e6},
            "mass_injection_kg_s":{"b":-2.0,"c":3.0,"d":-3.0},
            "closed_elements":["bc"]
        }))
        .unwrap();
        let nomination = Nomination {
            anchor_id: "a".into(),
            boundaries: [("a", 2.0), ("b", -2.0), ("c", 3.0), ("d", -3.0)]
                .into_iter()
                .map(|(id, q)| {
                    let q = Some(MassFlow::from_kg_per_second(q).unwrap());
                    (
                        id.into(),
                        crate::nova::verify::NominatedBoundary {
                            injection_kg_s: Bounds { min: q, max: q },
                            pressure_pa_abs: Bounds::default(),
                        },
                    )
                })
                .collect(),
        };
        let model = ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        };
        let stamp = ModelStamp::new(
            model,
            SolverOptions::default(),
            Fingerprint::from_bytes(b"detached run"),
            Fingerprint::from_bytes(b"detached controls"),
            EosEvaluation::Direct,
        )
        .unwrap();
        let eos = IdealGas::new(2200.0).unwrap();
        let gas = Composition::pure(Component::Methane);
        let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(288.0).unwrap());
        let options = NlpOptions {
            starts: 1,
            ..Default::default()
        };
        let run = |preference: &[&str]| {
            let result = optimize(
                &network,
                &nomination,
                &defaults,
                &config,
                stamp.clone(),
                &options,
                preference,
            )
            .unwrap();
            let SearchResult::Candidate(candidate) = result else {
                panic!("could not optimize balanced components: {result:?}");
            };
            candidate
        };
        let without = run(&[]);
        let preferred = run(&["c"]);
        assert_eq!(
            preferred.phase_one.normalized_sum,
            without.phase_one.normalized_sum
        );
        assert_eq!(preferred.phase_two_objective_si, Some(0.0));
        for (id, flow) in &without.conditions.mass_injection_kg_s {
            let actual = preferred.conditions.mass_injection_kg_s[id].kg_per_second();
            assert!((actual - flow.kg_per_second()).abs() <= options.tolerance.mass_kg_s);
        }
    }

    #[test]
    fn acceptance_is_never_looser_than_the_replay_envelope_tolerance() {
        let loose = Tolerance {
            mass_kg_s: 1e-3,
            pressure_pa: 1e3,
            replay_relative: 1e-3,
        };
        assert_eq!(acceptance_level(loose, 10.0, 1e6, 1e-8), 1e-8);
        // A declared tolerance already stricter than the replay's keeps governing.
        let strict = Tolerance {
            mass_kg_s: 1e-12,
            pressure_pa: 1e-3,
            replay_relative: 1e-6,
        };
        assert_eq!(acceptance_level(strict, 1.0, 1e6, 1e-8), 1e-12);
    }

    #[test]
    fn relaxation_levels_decrease_to_the_target() {
        for target in [1e-12, 1e-8, 5e-6, 1e-3, 1e-2] {
            let schedule = relaxation_schedule(target, true);
            assert_eq!(*schedule.last().unwrap(), target);
            assert!(schedule.windows(2).all(|w| w[0] > w[1]), "{schedule:?}");
            assert!(schedule.iter().all(|&tau| tau >= target), "{schedule:?}");
        }
        assert_eq!(
            relaxation_schedule(1e-12, true),
            vec![1e-3, 1e-5, 1e-7, 1e-9, 1e-12]
        );
        assert_eq!(relaxation_schedule(1e-12, false), vec![1e-12]);
    }

    #[test]
    fn relaxed_products_are_judged_against_their_own_level() {
        let acceptance = 1e-6;
        let slack = 1e-7;
        let tau = acceptance * acceptance;
        // rows: factor a, factor b, product a*b <= tau
        let bounds = [
            [0.0, f64::INFINITY],
            [0.0, f64::INFINITY],
            [f64::NEG_INFINITY, tau],
        ];
        let judge = |a: f64, b: f64, product: f64| {
            judge_rows(&[a, b, product], &bounds, &[2], acceptance, slack).1
        };
        assert!(judge(0.0, 0.3, 0.0));
        assert!(judge(1e-3, 1e-9, tau));
        // a product below `acceptance` but far above tau, once accepted, is now refused
        assert!(!judge(1e-3, 9e-4, 9e-7));
        // a negative factor within the acceptance is tolerated, beyond it is not
        assert!(judge(-0.5e-6, 0.3, 0.0));
        assert!(!judge(-2e-6, 0.3, 0.0));
        assert!(!judge(0.0, f64::NAN, 0.0));
    }
}
