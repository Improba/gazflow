//! Fixed sparse scatter plan for the local station equations and separate port balances.

use std::{
    collections::{BTreeSet, VecDeque},
    ops::Range,
};

use crate::{
    elements::{
        complementarity::NcpMethod,
        station::law::{Sharing, StationBalance, StationLaw, StationPorts},
    },
    real::{Dual, Real},
};

use super::{Evaluation, Gas};

const AD_WIDTH: usize = 8;
const PORT_COUNT: usize = 3;

pub(super) struct StationBlock {
    pub law: StationLaw,
    pub index: usize,
    pub fuel_node: Option<usize>,
    pub extra: Range<usize>,
    columns: Vec<Option<usize>>,
    equation_rows: Vec<usize>,
    port_balance_rows: [Option<usize>; 3],
    equation_slots: Vec<Option<usize>>,
    balance_slots: [Vec<Option<usize>>; 3],
}

/// Scatter plan of a station block, without its law.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StationShape {
    index: usize,
    fuel_node: Option<usize>,
    extra: Range<usize>,
    columns: Vec<Option<usize>>,
    equation_rows: Vec<usize>,
    port_balance_rows: [Option<usize>; 3],
    equation_slots: Vec<Option<usize>>,
    balance_slots: [Vec<Option<usize>>; 3],
}

impl StationBlock {
    /// Copies the scatter plan so that a later stage can rebuild the block around its own law.
    pub fn shape(&self) -> StationShape {
        StationShape {
            index: self.index,
            fuel_node: self.fuel_node,
            extra: self.extra.clone(),
            columns: self.columns.clone(),
            equation_rows: self.equation_rows.clone(),
            port_balance_rows: self.port_balance_rows,
            equation_slots: self.equation_slots.clone(),
            balance_slots: self.balance_slots.clone(),
        }
    }

    pub fn from_shape(law: StationLaw, shape: &StationShape) -> Self {
        Self {
            law,
            index: shape.index,
            fuel_node: shape.fuel_node,
            extra: shape.extra.clone(),
            columns: shape.columns.clone(),
            equation_rows: shape.equation_rows.clone(),
            port_balance_rows: shape.port_balance_rows,
            equation_slots: shape.equation_slots.clone(),
            balance_slots: shape.balance_slots.clone(),
        }
    }

    pub fn new(law: StationLaw, fuel_node: Option<usize>) -> Self {
        Self {
            law,
            index: 0,
            fuel_node,
            extra: 0..0,
            columns: vec![],
            equation_rows: vec![],
            port_balance_rows: [None; 3],
            equation_slots: vec![],
            balance_slots: Default::default(),
        }
    }

    pub fn configure(
        &mut self,
        pressures: [Option<usize>; 2],
        flow: usize,
        fuel_balance_row: Option<usize>,
        labels: &mut Vec<String>,
        unknowns: &mut Vec<String>,
        id: &str,
    ) {
        let start = labels.len();
        for unknown in self.law.unknowns() {
            labels.push(format!("station equation at {id}/{}", unknown.id));
            unknowns.push(format!("station unknown at {id}/{}", unknown.id));
        }
        self.extra = start..labels.len();
        let [from, to] = pressures;
        self.columns = vec![from, to, Some(flow)];
        self.columns.extend(self.extra.clone().map(Some));
        self.equation_rows = vec![flow];
        self.equation_rows.extend(self.extra.clone());
        self.port_balance_rows = [from, to, fuel_balance_row];
    }

    pub fn add_dependencies(&self, rows: &mut [BTreeSet<usize>]) {
        for &row in self
            .equation_rows
            .iter()
            .chain(self.port_balance_rows[1..].iter().flatten())
        {
            rows[row].extend(self.columns.iter().flatten().copied());
        }
        if let (Some(row), Some(flow)) = (self.port_balance_rows[0], self.columns[2]) {
            rows[row].insert(flow);
        }
    }

    pub fn bind_slots(&mut self, slot: &impl Fn(usize, usize) -> usize) {
        self.equation_slots = self
            .equation_rows
            .iter()
            .flat_map(|&row| {
                self.columns
                    .iter()
                    .map(move |col| col.map(|col| slot(row, col)))
            })
            .collect();
        self.balance_slots = std::array::from_fn(|port| {
            self.columns
                .iter()
                .enumerate()
                .map(|(lane, col)| {
                    if port == 0 && lane != 2 {
                        return None;
                    }
                    self.port_balance_rows[port]
                        .zip(*col)
                        .map(|(row, col)| slot(row, col))
                })
                .collect()
        });
    }

    pub fn command_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.equation_slots[..self.columns.len()]
            .iter()
            .flatten()
            .copied()
    }

    pub fn input(
        &self,
        ports: [f64; PORT_COUNT],
        state: &[f64],
        pressure_ref: f64,
        flow_ref: f64,
    ) -> Vec<f64> {
        let mut input = vec![
            ports[0] * pressure_ref,
            ports[1] * pressure_ref,
            ports[2] * flow_ref,
        ];
        input.extend(
            state[self.extra.clone()]
                .iter()
                .zip(self.law.unknowns())
                .map(|(&x, u)| x * u.scale),
        );
        input
    }

    pub fn evaluate(
        &self,
        input: &[f64],
        gas: &Gas<'_>,
        method: NcpMethod,
        references: [f64; 2],
        derivatives: bool,
        output: &mut StationEvaluation,
    ) -> Result<(), String> {
        if !derivatives {
            let (balance, sharing) = self
                .law
                .evaluate_sharing(
                    ports(input),
                    &input[PORT_COUNT..],
                    gas,
                    method,
                    &mut output.residual,
                )
                .map_err(|error| error.to_string())?;
            output.discharge = balance.m_out_kg_s / references[1];
            output.fuel = balance.fuel_kg_s / references[1];
            output.sharing = sharing;
        } else {
            self.differentiate(input, gas, method, references, output)?;
        }
        if !output.is_finite(derivatives) {
            return Err("nonfinite station equation, flux or gradient".into());
        }
        Ok(())
    }

    fn differentiate(
        &self,
        input: &[f64],
        gas: &Gas<'_>,
        method: NcpMethod,
        [pressure_ref, flow_ref]: [f64; 2],
        output: &mut StationEvaluation,
    ) -> Result<(), String> {
        let mut variables = vec![Dual::<AD_WIDTH>::from_f64(0.0); input.len()];
        let mut residual = vec![Dual::<AD_WIDTH>::from_f64(0.0); self.equation_rows.len()];
        for start in (0..input.len()).step_by(AD_WIDTH) {
            let lanes = (input.len() - start).min(AD_WIDTH);
            for (index, (&value, seed)) in input.iter().zip(&mut variables).enumerate() {
                *seed = if (start..start + lanes).contains(&index) {
                    let scale = match index {
                        0 | 1 => pressure_ref,
                        2 => flow_ref,
                        _ => self.law.unknowns()[index - PORT_COUNT].scale,
                    };
                    // Seed the derivative in normalized coordinates while keeping the SI value.
                    Dual::from_f64(value)
                        + Dual::variable(0.0, index - start) * Dual::from_f64(scale)
                } else {
                    Dual::from_f64(value)
                };
            }
            let (
                StationBalance {
                    m_out_kg_s,
                    fuel_kg_s,
                    ..
                },
                sharing,
            ) = self
                .law
                .evaluate_sharing(
                    ports(&variables),
                    &variables[PORT_COUNT..],
                    gas,
                    method,
                    &mut residual,
                )
                .map_err(|error| error.to_string())?;
            let discharge = m_out_kg_s / Dual::from_f64(flow_ref);
            let fuel = fuel_kg_s / Dual::from_f64(flow_ref);
            output.discharge = discharge.value();
            output.fuel = fuel.value();
            output.sharing = sharing;
            for ((row, grad), value) in output
                .residual
                .iter_mut()
                .zip(output.equation_derivatives.chunks_exact_mut(input.len()))
                .zip(&residual)
            {
                *row = value.value();
                grad[start..start + lanes].copy_from_slice(&value.gradient()[..lanes]);
            }
            output.discharge_gradient[start..start + lanes]
                .copy_from_slice(&discharge.gradient()[..lanes]);
            output.fuel_gradient[start..start + lanes].copy_from_slice(&fuel.gradient()[..lanes]);
        }
        Ok(())
    }

    pub(super) fn balance_tangent(
        &self,
        evaluation: &StationEvaluation,
        state_tangent: &[f64],
    ) -> [f64; 2] {
        let project = |gradient: &[f64]| -> f64 {
            self.columns
                .iter()
                .zip(gradient)
                .filter_map(|(column, &coefficient)| column.map(|i| coefficient * state_tangent[i]))
                .sum()
        };
        [
            project(&evaluation.discharge_gradient),
            project(&evaluation.fuel_gradient),
        ]
    }

    pub fn scatter(
        &self,
        evaluation: &StationEvaluation,
        inlet: f64,
        derivatives: bool,
        residual: &mut [f64],
        jacobian: &mut [f64],
        throughflow: &mut [f64],
    ) {
        for (&row, &value) in self.equation_rows.iter().zip(&evaluation.residual) {
            residual[row] = value;
        }
        if derivatives {
            scatter_gradients(
                jacobian,
                &self.equation_slots,
                &evaluation.equation_derivatives,
                1.0,
            );
        }
        let port_flux = [inlet, -evaluation.discharge, evaluation.fuel];
        for (port, row) in self.port_balance_rows.into_iter().enumerate() {
            if let Some(row) = row {
                residual[row] += port_flux[port];
                throughflow[row] += port_flux[port].abs();
            }
        }
        if derivatives {
            if let Some(slot) = self.balance_slots[0][2] {
                jacobian[slot] += 1.0;
            }
            scatter_gradients(
                jacobian,
                &self.balance_slots[1],
                &evaluation.discharge_gradient,
                -1.0,
            );
            scatter_gradients(
                jacobian,
                &self.balance_slots[2],
                &evaluation.fuel_gradient,
                1.0,
            );
        }
    }

    /// Transparent hydraulic approximation followed by independent local seeds.
    pub fn initialize_linear(&self, [a, b, q]: [f64; 3], evaluation: &mut Evaluation) {
        let flow = self.equation_rows[0];
        let width = self.columns.len();
        evaluation.residual[flow] = a - b - q;
        for (location, derivative) in
            self.equation_slots[..width]
                .iter()
                .zip([0.5 / a, -0.5 / b, -1.0])
        {
            if let Some(location) = location {
                evaluation.jacobian[*location] += derivative;
            }
        }
        for (&row, slots) in self.equation_rows[1..]
            .iter()
            .zip(self.equation_slots[width..].chunks_exact(width))
        {
            evaluation.jacobian[slots[row - self.extra.start + PORT_COUNT].unwrap()] = 1.0;
        }
    }

    pub fn seed(&self, [a, b, q]: [f64; 3], references: [f64; 2], state: &mut [f64]) {
        let si = [a * references[0], b * references[0], q * references[1]];
        let initial = self.law.initial_values(ports(&si));
        for ((target, unknown), value) in state[self.extra.clone()]
            .iter_mut()
            .zip(self.law.unknowns())
            .zip(initial)
        {
            *target = value / unknown.scale;
        }
    }
}

fn scatter_gradients(jacobian: &mut [f64], slots: &[Option<usize>], gradient: &[f64], sign: f64) {
    for (&slot, &value) in slots.iter().zip(gradient) {
        if let Some(slot) = slot {
            jacobian[slot] += sign * value;
        }
    }
}

pub(super) fn ports<R: Real>(state: &[R]) -> StationPorts<R> {
    StationPorts {
        p_in_pa_abs: state[0],
        p_out_pa_abs: state[1],
        m_in_kg_s: state[2],
    }
}

pub(super) struct StationEvaluation {
    residual: Vec<f64>,
    equation_derivatives: Vec<f64>,
    pub discharge: f64,
    discharge_gradient: Vec<f64>,
    pub fuel: f64,
    fuel_gradient: Vec<f64>,
    pub sharing: Sharing,
}

impl StationEvaluation {
    pub fn new(block: &StationBlock) -> Self {
        let width = block.columns.len();
        let rows = block.equation_rows.len();
        Self {
            residual: vec![0.0; rows],
            equation_derivatives: vec![0.0; rows * width],
            discharge: 0.0,
            discharge_gradient: vec![0.0; width],
            fuel: 0.0,
            fuel_gradient: vec![0.0; width],
            sharing: Sharing::Independent,
        }
    }

    pub fn transparent(&mut self, inlet: f64) {
        self.residual.fill(0.0);
        self.equation_derivatives.fill(0.0);
        self.discharge = inlet;
        self.fuel = 0.0;
        self.sharing = Sharing::Independent;
        self.discharge_gradient.fill(0.0);
        self.discharge_gradient[2] = 1.0;
        self.fuel_gradient.fill(0.0);
    }

    fn is_finite(&self, derivatives: bool) -> bool {
        self.discharge.is_finite()
            && self.fuel.is_finite()
            && self.residual.iter().all(|v| v.is_finite())
            && (!derivatives
                || self
                    .equation_derivatives
                    .iter()
                    .chain(&self.discharge_gradient)
                    .chain(&self.fuel_gradient)
                    .all(|v| v.is_finite()))
    }

    /// Pressure dependence of the command after eliminating the local equations.
    pub fn pressure_dependencies(&self) -> [f64; 2] {
        let width = self.discharge_gradient.len();
        let mut result = [self.equation_derivatives[0], self.equation_derivatives[1]];
        if self.equation_derivatives[PORT_COUNT..width]
            .iter()
            .all(|&x| x == 0.0)
        {
            return result;
        }

        // Eliminate local columns in all rows, with pivots taken only from the
        // physical local rows. The command row then acts on the external ports.
        let mut work = self.equation_derivatives.clone();
        let rows = self.residual.len();
        for k in 1..rows {
            let col = PORT_COUNT + k - 1;
            let pivot = (k..rows)
                .max_by(|&a, &b| {
                    work[a * width + col]
                        .abs()
                        .total_cmp(&work[b * width + col].abs())
                })
                .unwrap();
            let scale = work[pivot * width + col];
            if scale == 0.0 {
                return result;
            }
            for j in 0..width {
                work.swap(k * width + j, pivot * width + j);
            }
            for row in (k + 1..rows).chain(std::iter::once(0)) {
                let factor = work[row * width + col] / scale;
                for j in 0..width {
                    work[row * width + j] -= factor * work[k * width + j];
                }
            }
        }
        result.copy_from_slice(&work[..2]);
        result
    }
}

#[derive(Clone, Copy)]
struct Arc {
    to: usize,
    element: usize,
}

/// Directions in which a lossless flow may vary while preserving its end pressures.
pub(super) struct CirculationGraph {
    connections: Vec<Vec<Arc>>,
    station_arcs: Vec<(usize, Arc)>,
}

impl CirculationGraph {
    pub fn new(points: usize) -> Self {
        Self {
            connections: vec![Vec::new(); points],
            station_arcs: Vec::new(),
        }
    }

    pub fn add(&mut self, from: usize, to: usize, element: usize, station: bool) {
        let arc = Arc { to, element };
        self.connections[from].push(arc);
        if station {
            self.station_arcs.push((from, arc));
        }
    }

    /// The return path cannot use the opposite variation of the same physical edge.
    pub fn cycle(&self) -> Option<Vec<usize>> {
        for &(from, arc) in &self.station_arcs {
            let mut queue = VecDeque::from([arc.to]);
            let mut predecessor = vec![None; self.connections.len()];
            predecessor[arc.to] = Some((arc.to, arc.element));
            while let Some(at) = queue.pop_front() {
                if at == from {
                    let mut cycle = vec![arc.element];
                    let mut point = at;
                    while point != arc.to {
                        let (prior, element) = predecessor[point].expect("visited return path");
                        cycle.push(element);
                        point = prior;
                    }
                    return Some(cycle);
                }
                for &next in &self.connections[at] {
                    if next.element != arc.element && predecessor[next.to].is_none() {
                        predecessor[next.to] = Some((at, next.element));
                        queue.push_back(next.to);
                    }
                }
            }
        }
        None
    }
}
