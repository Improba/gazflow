//! Dimensionless steady residual and exact sparse Jacobian.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use rayon::prelude::*;

use crate::assembly::structure::{PassiveStructure, structural_rank};
use crate::elements::passive::PassiveElement;
use crate::elements::pipe::{ElementError, IsothermalGas, PipeCell, PipeFriction};
use crate::gas::eos::Eos;
use crate::linalg::CscPattern;
use crate::network::{Element, Network, SimulationConditions};
use crate::options::ModelOptions;
use crate::real::{Dual, Real};
use crate::result::ConvergenceReport;
use crate::steady::{
    AssemblyMode, PipeCellResult, SteadyClosure, SteadyConfig, SteadyResult, TableClosure,
};

const MIN_FLOW_SCALE_KG_S: f64 = 1.0;
const MASS_NORM_FLOOR: f64 = 1e-3;

#[derive(Debug)]
pub(crate) struct PreparationError {
    pub reason: String,
    pub objects: Vec<String>,
}

impl PreparationError {
    fn new(reason: impl ToString, objects: Vec<String>) -> Self {
        Self {
            reason: reason.to_string(),
            objects,
        }
    }
}

/// A previous normalized state is carried through the common assembly interface.
#[allow(dead_code)]
pub(crate) enum TimeTerm<'a> {
    Steady,
    Implicit { dt: f64, previous_state: &'a [f64] },
}

#[derive(Clone, Copy)]
pub(crate) struct PseudoTime<'a> {
    pub old: &'a [f64],
    pub inverse_step: f64,
}

type Gas<'a> = IsothermalGas<'a, dyn Eos + Sync + 'a>;

#[derive(Clone)]
enum Law {
    Pipe(PipeCell),
    Resistance(PassiveElement),
}

impl Law {
    fn residual<R: Real>(
        &self,
        state: &[R; 3],
        gas: &Gas<'_>,
        flow_ref: f64,
    ) -> Result<R, ElementError> {
        match self {
            Self::Pipe(pipe) => pipe.residual(state, gas),
            Self::Resistance(resistor) => resistor.residual(state, gas, flow_ref),
        }
    }

    fn is_fixed_loss(&self) -> bool {
        matches!(
            self,
            Self::Resistance(PassiveElement::Resistor(
                crate::network::Resistance::FixedLoss { .. }
            ))
        )
    }

    fn reference(&self, pressure_ref: f64) -> f64 {
        match self {
            Self::Pipe(_) => pressure_ref * pressure_ref,
            Self::Resistance(_) => pressure_ref,
        }
    }
}

pub(crate) struct Point {
    pub id: String,
    pub column: Option<usize>,
    pub pressure_fixed: f64,
    pub injection: f64,
}

struct Cell {
    element: usize,
    local_index: usize,
    from: usize,
    to: usize,
    law: Law,
    slots: CellSlots,
}

#[derive(Default)]
struct CellSlots {
    equation: [Option<usize>; 3],
    from_balance: Option<usize>,
    to_balance: Option<usize>,
}

pub(crate) struct System<'a> {
    pub network: &'a Network,
    pub structure: &'a PassiveStructure,
    gas: Gas<'a>,
    assembly: AssemblyMode,
    pub points: Vec<Point>,
    cells: Vec<Cell>,
    pub cell_ranges: Vec<(usize, Range<usize>)>,
    pub pressure_count: usize,
    labels: Vec<String>,
    pub pattern: Option<CscPattern>,
    storage_slots: Vec<usize>,
    pub pressure_ref: f64,
    pub flow_ref: f64,
}

#[derive(Clone, Copy, Default)]
struct Local {
    residual: f64,
    gradient: [f64; 3],
}

pub(crate) struct Evaluation {
    local: Vec<Result<Local, String>>,
    pub residual: Vec<f64>,
    pub jacobian: Vec<f64>,
    throughflow: Vec<f64>,
}

impl<'a> System<'a> {
    pub fn prepare(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
    ) -> Result<Self, PreparationError> {
        let pressure_ref = structure
            .fixed_pressure_pa
            .values()
            .copied()
            .fold(0.0, f64::max);
        let flow_ref = structure
            .injection_kg_s
            .iter()
            .copied()
            .map(f64::abs)
            .fold(MIN_FLOW_SCALE_KG_S, f64::max);
        if pressure_ref <= 0.0 || !pressure_ref.powi(2).is_finite() || !flow_ref.is_finite() {
            return Err(PreparationError::new(
                "invalid network reference scales",
                vec![],
            ));
        }
        let mut gas = IsothermalGas::new(config.eos, config.composition, config.temperature);
        if let Some(viscosity) = config.constant_viscosity_pa_s {
            gas = gas
                .with_constant_viscosity(viscosity)
                .map_err(|error| PreparationError::new(error, vec![]))?;
        }

        if let Some((table, fractions)) = config.table {
            gas = gas
                .with_table(table, fractions)
                .map_err(|error| PreparationError::new(error, vec![]))?;
        }

        let nodes: BTreeMap<_, _> = network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.as_str(), index))
            .collect();
        let mut points = Vec::new();
        let mut labels = Vec::new();
        for (group, members) in structure.groups.iter().enumerate() {
            let id = members
                .iter()
                .map(|&node| &network.nodes[node].id)
                .min()
                .unwrap()
                .clone();
            let fixed = structure.fixed_pressure_pa.get(&group).copied();
            let column = fixed.is_none().then_some(labels.len());
            if fixed.is_none() {
                labels.push(format!("mass balance at {id}"));
            }
            points.push(Point {
                id,
                column,
                pressure_fixed: fixed.unwrap_or(pressure_ref) / pressure_ref,
                injection: structure.injection_kg_s[group] / flow_ref,
            });
        }

        let mut cells = Vec::new();
        let mut cell_ranges = Vec::new();
        for &element in &structure.retained {
            let topology = &network.elements[element];
            let link = topology.link();
            let a = nodes[link.from.as_str()];
            let b = nodes[link.to.as_str()];
            let start = structure.node_group[a];
            let end = structure.node_group[b];
            let first = cells.len();
            match topology {
                Element::Pipe {
                    length_m,
                    diameter_m,
                    roughness_m,
                    ..
                } => {
                    let length = length_m.metres();
                    let count = config
                        .max_cell_length_m
                        .map_or(1, |limit| (length / limit).ceil() as usize);
                    let count = count.max(1);
                    cells
                        .try_reserve(count)
                        .and_then(|()| points.try_reserve(count - 1))
                        .and_then(|()| labels.try_reserve(count - 1))
                        .map_err(|error| PreparationError::new(error, vec![link.id.clone()]))?;
                    let mut from = start;
                    for index in 0..count {
                        let to = if index + 1 == count {
                            end
                        } else {
                            let point = points.len();
                            let id = format!("{}[{}]", link.id, index + 1);
                            points.push(Point {
                                id: id.clone(),
                                column: Some(labels.len()),
                                pressure_fixed: 1.0,
                                injection: 0.0,
                            });
                            labels.push(format!("mass balance at {id}"));
                            point
                        };
                        cells.push(Cell {
                            element,
                            local_index: index,
                            from,
                            to,
                            law: Law::Pipe(PipeCell {
                                length_m: length / count as f64,
                                diameter_m: diameter_m.metres(),
                                roughness_m: roughness_m.metres(),
                                elevation_change_m: (network.nodes[b].elevation_m
                                    - network.nodes[a].elevation_m)
                                    / count as f64,
                                efficiency: 1.0,
                                friction: config
                                    .friction
                                    .unwrap_or(PipeFriction::Dynamic(options.friction)),
                            }),
                            slots: CellSlots::default(),
                        });
                        from = to;
                    }
                }
                Element::Resistor { resistance, .. } => cells.push(Cell {
                    element,
                    local_index: 0,
                    from: start,
                    to: end,
                    law: Law::Resistance(PassiveElement::Resistor(*resistance)),
                    slots: CellSlots::default(),
                }),
                _ => {
                    return Err(PreparationError::new(
                        "unsupported retained element",
                        vec![link.id.clone()],
                    ));
                }
            }
            cell_ranges.push((element, first..cells.len()));
        }
        let pressure_count = labels.len();
        let columns = pressure_count + cells.len();
        let mut rows = vec![BTreeSet::new(); columns];
        let unknowns: Vec<_> = points
            .iter()
            .filter_map(|point| point.column.map(|_| format!("pressure at {}", point.id)))
            .chain(cells.iter().map(|cell| {
                format!(
                    "flow in {}[{}]",
                    network.elements[cell.element].link().id,
                    cell.local_index + 1
                )
            }))
            .collect();
        for (index, cell) in cells.iter().enumerate() {
            let flow = pressure_count + index;
            let name = &network.elements[cell.element].link().id;
            labels.push(format!("momentum at {name}[{}]", cell.local_index + 1));
            // The prescribed fixed-loss branch has no stationary derivative with respect to flow.
            if !cell.law.is_fixed_loss() {
                rows[flow].insert(flow);
            }
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            for column in [from, to].into_iter().flatten() {
                rows[flow].insert(column);
            }
            if cell.from != cell.to {
                for row in [from, to].into_iter().flatten() {
                    rows[row].insert(flow);
                }
            }
        }
        let row_lists: Vec<_> = rows
            .iter()
            .map(|row| row.iter().copied().collect())
            .collect();
        let rank = structural_rank(&row_lists, columns);
        if rank.rank < columns {
            let objects = rank
                .underdetermined_columns
                .iter()
                .chain(&rank.free_columns)
                .map(|&col| unknowns[col].clone())
                .chain(
                    rank.overdetermined_rows
                        .iter()
                        .chain(&rank.excess_rows)
                        .map(|&row| labels[row].clone()),
                )
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            return Err(PreparationError::new(
                "rank-deficient steady hydraulic system",
                objects,
            ));
        }
        if columns == 0 {
            return Ok(Self {
                network,
                structure,
                gas,
                assembly: config.assembly,
                points,
                cells,
                cell_ranges,
                pressure_count,
                labels,
                pattern: None,
                storage_slots: Vec::new(),
                pressure_ref,
                flow_ref,
            });
        }

        // Add numerical slots for the internal pseudo-capacity and for the linear initializer.
        for (index, row) in rows.iter_mut().enumerate() {
            row.insert(index);
        }
        let mut column_rows = vec![Vec::new(); columns];
        for (row, entries) in rows.iter().enumerate() {
            for &column in entries {
                column_rows[column].push(row);
            }
        }
        let mut offsets = vec![0];
        let mut row_indices = Vec::new();
        for entries in column_rows {
            row_indices.extend(entries);
            offsets.push(row_indices.len());
        }
        let slot = |row: usize, column: usize| {
            let start = offsets[column];
            start
                + row_indices[start..offsets[column + 1]]
                    .binary_search(&row)
                    .unwrap()
        };
        let storage_slots = (0..pressure_count).map(|row| slot(row, row)).collect();
        for (index, cell) in cells.iter_mut().enumerate() {
            let row = pressure_count + index;
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            cell.slots = CellSlots {
                equation: [
                    from.map(|col| slot(row, col)),
                    to.map(|col| slot(row, col)),
                    Some(slot(row, row)),
                ],
                from_balance: (cell.from != cell.to)
                    .then(|| from.map(|col| slot(col, row)))
                    .flatten(),
                to_balance: (cell.from != cell.to)
                    .then(|| to.map(|col| slot(col, row)))
                    .flatten(),
            };
        }
        let pattern = CscPattern::try_new(columns, offsets, row_indices)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        Ok(Self {
            network,
            structure,
            gas,
            assembly: config.assembly,
            points,
            cells,
            cell_ranges,
            pressure_count,
            labels,
            pattern: Some(pattern),
            storage_slots,
            pressure_ref,
            flow_ref,
        })
    }

    pub fn dimension(&self) -> usize {
        self.labels.len()
    }

    pub fn evaluation(&self) -> Evaluation {
        Evaluation {
            local: (0..self.cells.len())
                .map(|_| Ok(Local::default()))
                .collect(),
            residual: vec![0.0; self.dimension()],
            jacobian: vec![0.0; self.pattern.as_ref().map_or(0, CscPattern::nnz)],
            throughflow: vec![0.0; self.pressure_count],
        }
    }

    fn pressure(&self, point: usize, state: &[f64]) -> f64 {
        let point = &self.points[point];
        point
            .column
            .map_or(point.pressure_fixed, |column| state[column])
    }

    fn local_state(&self, cell_index: usize, cell: &Cell, state: &[f64]) -> [f64; 3] {
        [
            self.pressure(cell.from, state),
            self.pressure(cell.to, state),
            state[self.pressure_count + cell_index],
        ]
    }

    fn residual<R: Real>(&self, cell: &Cell, state: [R; 3]) -> Result<R, String> {
        let [a, b, q] = state;
        let inputs = [
            a * R::from_f64(self.pressure_ref),
            b * R::from_f64(self.pressure_ref),
            q * R::from_f64(self.flow_ref),
        ];
        cell.law
            .residual(&inputs, &self.gas, self.flow_ref)
            .map(|value| value / R::from_f64(cell.law.reference(self.pressure_ref)))
            .map_err(|error| {
                format!(
                    "{}[{}]: {error}",
                    self.network.elements[cell.element].link().id,
                    cell.local_index + 1
                )
            })
    }

    fn local(&self, index: usize, state: &[f64], derivatives: bool) -> Result<Local, String> {
        let cell = &self.cells[index];
        let input = self.local_state(index, cell, state);
        let local = if derivatives {
            let dual = std::array::from_fn(|lane| Dual::<3>::variable(input[lane], lane));
            let result = self.residual(cell, dual)?;
            Local {
                residual: result.value(),
                gradient: *result.gradient(),
            }
        } else {
            Local {
                residual: self.residual(cell, input)?,
                ..Local::default()
            }
        };
        if !local.residual.is_finite() || local.gradient.iter().any(|value| !value.is_finite()) {
            return Err(format!(
                "nonfinite {}",
                self.labels[self.pressure_count + index]
            ));
        }
        Ok(local)
    }

    pub fn assemble(
        &self,
        state: &[f64],
        time: TimeTerm<'_>,
        pseudo: Option<PseudoTime<'_>>,
        derivatives: bool,
        output: &mut Evaluation,
    ) -> Result<(), String> {
        if let TimeTerm::Implicit { dt, previous_state } = time {
            return Err(format!(
                "implicit physical time term is unavailable (dt={dt}, {} previous variables)",
                previous_state.len()
            ));
        }
        output.residual.fill(0.0);
        output.jacobian.fill(0.0);
        output.throughflow.fill(0.0);
        let solve_cell = |(index, value): (usize, &mut Result<Local, String>)| {
            *value = self.local(index, state, derivatives);
        };
        match self.assembly {
            AssemblyMode::Sequential => output.local.iter_mut().enumerate().for_each(solve_cell),
            AssemblyMode::Parallel => output.local.par_iter_mut().enumerate().for_each(solve_cell),
        }
        for point in &self.points {
            if let Some(row) = point.column {
                output.residual[row] = -point.injection;
                output.throughflow[row] = point.injection.abs();
            }
        }
        for (index, cell) in self.cells.iter().enumerate() {
            let row = self.pressure_count + index;
            let local = output.local[index].as_ref().map_err(Clone::clone)?;
            output.residual[row] = local.residual;
            if derivatives {
                for (location, derivative) in cell.slots.equation.iter().zip(local.gradient) {
                    if let Some(location) = location {
                        output.jacobian[*location] += derivative;
                    }
                }
            }
            if cell.from != cell.to {
                let flow = state[row];
                for (point, location, sign) in [
                    (cell.from, cell.slots.from_balance, 1.0),
                    (cell.to, cell.slots.to_balance, -1.0),
                ] {
                    if let Some(balance) = self.points[point].column {
                        output.residual[balance] += sign * flow;
                        output.throughflow[balance] += flow.abs();
                    }
                    if derivatives && let Some(location) = location {
                        output.jacobian[location] += sign;
                    }
                }
            }
        }
        if let Some(pseudo) = pseudo {
            for (row, &location) in self.storage_slots.iter().enumerate() {
                output.residual[row] += pseudo.inverse_step * (state[row] - pseudo.old[row]);
                if derivatives {
                    output.jacobian[location] += pseudo.inverse_step;
                }
            }
        }
        Ok(())
    }

    pub fn initializer_system(&self, seed: &[f64], output: &mut Evaluation) -> Result<(), String> {
        self.assemble(seed, TimeTerm::Steady, None, true, output)?;
        for (index, cell) in self.cells.iter().enumerate() {
            let row = self.pressure_count + index;
            let [a, b, flow] = self.local_state(index, cell, seed);
            // Work in p² and use a symmetric flow secant about zero for a finite
            // linear resistance even when the constitutive law is purely quadratic.
            let probe = self.residual(cell, [a, b, 1.0]);
            let reversed = self.residual(cell, [a, b, -1.0]);
            let local = output.local[index].as_ref().map_err(Clone::clone)?;
            let fallback = local.gradient[2].min(-1e-8);
            let slope = probe
                .ok()
                .zip(reversed.ok())
                .map_or(fallback, |(positive, negative)| {
                    let secant = 0.5 * (positive - negative);
                    if secant.is_finite() {
                        secant.min(-1e-8)
                    } else {
                        fallback
                    }
                });
            let zero_flow_residual = if cell.law.is_fixed_loss() {
                // Use the secant through the origin for the initializer only. Picking
                // either exact offset at q = Δp = 0 would create a spurious pressure source.
                a - b
            } else {
                self.residual(cell, [a, b, 0.0])?
            };
            output.residual[row] = zero_flow_residual + slope * flow;
            let mut locations = cell.slots.equation[..2].iter().flatten();
            if let Some(first) = locations.next() {
                output.jacobian[*first] = 0.0;
            }
            if let Some(second) = locations.next() {
                output.jacobian[*second] = 0.0;
            }
            for (location, pressure, derivative) in [
                (cell.slots.equation[0], a, local.gradient[0]),
                (cell.slots.equation[1], b, local.gradient[1]),
            ] {
                if let Some(location) = location {
                    output.jacobian[location] += 0.5 * derivative / pressure;
                }
            }
            output.jacobian[cell.slots.equation[2].unwrap()] = slope;
        }
        Ok(())
    }

    pub fn report(
        &self,
        evaluation: &Evaluation,
        iterations: u32,
        scaled_step: f64,
    ) -> ConvergenceReport {
        let mut worst = ("", 0.0_f64);
        let mut scaled_residual = 0.0_f64;
        let mut relative_mass_imbalance = 0.0_f64;
        for (index, value) in evaluation.residual.iter().copied().enumerate() {
            let scaled = if index < self.pressure_count {
                let relative = value.abs() / evaluation.throughflow[index].max(MASS_NORM_FLOOR);
                relative_mass_imbalance = relative_mass_imbalance.max(relative);
                relative
            } else {
                scaled_residual = scaled_residual.max(value.abs());
                value.abs()
            };
            if scaled > worst.1 {
                worst = (&self.labels[index], scaled);
            }
        }
        ConvergenceReport {
            iterations,
            scaled_residual,
            relative_mass_imbalance,
            scaled_step,
            worst_equation: worst.0.into(),
        }
    }

    pub fn results(
        &self,
        state: &[f64],
        conditions: &SimulationConditions,
        config: &SteadyConfig<'_>,
        options: &ModelOptions,
    ) -> Result<SteadyResult, String> {
        let pressure_pa_abs = self
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let group = self.structure.node_group[index];
                let pressure = self
                    .structure
                    .fixed_pressure_pa
                    .get(&group)
                    .copied()
                    .unwrap_or_else(|| self.pressure(group, state) * self.pressure_ref);
                (node.id.clone(), pressure)
            })
            .collect();
        let mut flows = vec![0.0; self.network.elements.len()];
        let mut pipe_cells = BTreeMap::new();
        let mut pipe_internal_pressure_pa_abs = BTreeMap::new();
        let mut warnings = Vec::new();
        for &index in &self.structure.zero_circulation {
            warnings.push(format!(
                "{}: indeterminate lossless circulation set to zero",
                self.network.elements[index].link().id
            ));
        }
        for (element, range) in &self.cell_ranges {
            let id = &self.network.elements[*element].link().id;
            flows[*element] = state[self.pressure_count + range.start] * self.flow_ref;
            let mut diagnostics = Vec::new();
            let mut internal = Vec::new();
            for index in range.clone() {
                let cell = &self.cells[index];
                let Law::Pipe(pipe) = &cell.law else {
                    continue;
                };
                let [a, b, q] = self.local_state(index, cell, state);
                let result = pipe
                    .diagnostics(
                        &[
                            a * self.pressure_ref,
                            b * self.pressure_ref,
                            q * self.flow_ref,
                        ],
                        &self.gas,
                    )
                    .map_err(|error| format!("{id}[{}]: {error}", cell.local_index + 1))?;
                if result.mach > 0.2 {
                    warnings.push(format!(
                        "{id}[{}]: Mach {:.4} exceeds 0.2",
                        cell.local_index + 1,
                        result.mach
                    ));
                }
                if let Some(threshold) = config.velocity_warning_m_s
                    && result.velocity_m_s.abs() > threshold
                {
                    warnings.push(format!(
                        "{id}[{}]: speed {:.4} m/s exceeds {threshold} m/s",
                        cell.local_index + 1,
                        result.velocity_m_s.abs()
                    ));
                }
                if index + 1 < range.end {
                    internal.push(b * self.pressure_ref);
                }
                diagnostics.push(PipeCellResult {
                    mean_pressure_pa: result.mean_pressure_pa,
                    density_kg_m3: result.density_kg_m3,
                    viscosity_pa_s: result.viscosity_pa_s,
                    velocity_m_s: result.velocity_m_s,
                    reynolds: result.reynolds,
                    darcy_factor: result.darcy_factor,
                    mach: result.mach,
                });
            }
            if !diagnostics.is_empty() {
                pipe_cells.insert(id.clone(), diagnostics);
                pipe_internal_pressure_pa_abs.insert(id.clone(), internal);
            }
        }
        let injections = self
            .structure
            .recover_flows(self.network, conditions, &mut flows)
            .map_err(|error| error.to_string())?;
        let reference = options.reference_conditions;
        let rho_normal = config
            .eos
            .evaluate(
                reference.pressure_pa,
                reference.temperature_k,
                config.composition,
            )
            .map_err(|error| format!("normal-volume reference density: {error}"))?
            .values
            .density_kg_m3;
        let normal_flow_m3_s = self
            .network
            .elements
            .iter()
            .zip(&flows)
            .map(|(element, flow)| (element.link().id.clone(), flow / rho_normal))
            .collect();
        let mass_flow_kg_s = self
            .network
            .elements
            .iter()
            .zip(flows)
            .map(|(element, flow)| (element.link().id.clone(), flow))
            .collect();
        let net_injection_kg_s = self
            .network
            .nodes
            .iter()
            .zip(injections)
            .map(|(node, injection)| (node.id.clone(), injection))
            .collect();
        let closure = SteadyClosure {
            eos: config
                .eos
                .specification()
                .ok_or("EOS specification missing at publication")?,
            temperature_k: config.temperature,
            composition: *config.composition,
            friction: config
                .friction
                .unwrap_or(PipeFriction::Dynamic(options.friction)),
            constant_viscosity_pa_s: config.constant_viscosity_pa_s,
            max_cell_length_m: config.max_cell_length_m,
            velocity_warning_m_s: config.velocity_warning_m_s,
            assembly: config.assembly,
            table: config.table.map(|(table, source_fractions)| TableClosure {
                local_fraction_cells: table.local_fraction_cells(),
                specification: table.specification().clone(),
                source_fractions: source_fractions.to_vec(),
            }),
        };
        Ok(SteadyResult {
            closure,
            pressure_pa_abs,
            mass_flow_kg_s,
            net_injection_kg_s,
            normal_flow_m3_s,
            pipe_internal_pressure_pa_abs,
            floating_pressure_anchors_pa_abs: BTreeMap::new(),
            pipe_cells,
            warnings,
        })
    }

    pub fn pressure_floor(&self) -> f64 {
        // Keep the interior strictly positive even for low-pressure controlled fixtures.
        let minimum = self
            .structure
            .fixed_pressure_pa
            .values()
            .copied()
            .fold(f64::INFINITY, f64::min);
        minimum.min(10.0) * 0.1 / self.pressure_ref
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::assembly::structure;
    use crate::gas::composition::{Component, Composition};
    use crate::gas::eos::IdealGas;
    use crate::units::Temperature;

    #[test]
    fn initializer_has_no_arbitrary_fixed_loss_at_equal_reference_pressures() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"exit", "kind":"exit", "elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"resistor", "id":"a", "from":"source", "to":"exit",
                     "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"exit":-1.0}
            }]))
            .unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system =
            System::prepare(&network, &structure, &config, &ModelOptions::default()).unwrap();
        let mut linear = system.evaluation();
        system.initializer_system(&[1.0, 0.0], &mut linear).unwrap();
        assert_eq!(linear.residual[1], 0.0);
    }

    #[test]
    fn stationary_and_pseudo_time_csc_match_finite_differences() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"joint", "kind":"interior", "elevation_m":100.0},
                    {"id":"exit", "kind":"exit", "elevation_m":100.0}
                ],
                "edges": [
                    {"kind":"pipe", "id":"pipe", "from":"source", "to":"joint", "length_m":25000.0,
                     "diameter_m":0.75, "roughness_m":0.0001},
                    {"kind":"resistor", "id":"resistor", "from":"joint", "to":"exit",
                     "resistance":{"model":"drag","zeta":4.0,"diameter_m":0.75}}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"exit":-50.0}
            }]))
            .unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system =
            System::prepare(&network, &structure, &config, &ModelOptions::default()).unwrap();
        let pattern = system.pattern.as_ref().unwrap();
        let state = [0.98, 0.95, 0.83, 0.91];
        for pseudo in [
            None,
            Some(PseudoTime {
                old: &[1.0, 1.0, 1.0, 1.0],
                inverse_step: 2.0,
            }),
        ] {
            let mut exact = system.evaluation();
            let mut low = system.evaluation();
            let mut high = system.evaluation();
            system
                .assemble(&state, TimeTerm::Steady, pseudo, true, &mut exact)
                .unwrap();
            let h = 1e-5;
            for column in 0..pattern.dimension() {
                let mut from = state;
                let mut to = state;
                from[column] -= h;
                to[column] += h;
                system
                    .assemble(&from, TimeTerm::Steady, pseudo, false, &mut low)
                    .unwrap();
                system
                    .assemble(&to, TimeTerm::Steady, pseudo, false, &mut high)
                    .unwrap();
                let start = pattern.col_offsets()[column];
                let end = pattern.col_offsets()[column + 1];
                for row in 0..pattern.dimension() {
                    let actual = pattern.row_indices()[start..end]
                        .binary_search(&row)
                        .map_or(0.0, |i| exact.jacobian[start + i]);
                    let expected = (high.residual[row] - low.residual[row]) / (2.0 * h);
                    assert!(
                        (actual - expected).abs() < 1e-7,
                        "J[{row},{column}]: {actual} != {expected}"
                    );
                }
            }
        }
    }
}
