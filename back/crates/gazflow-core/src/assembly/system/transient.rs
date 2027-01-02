//! Sparse overlay for endpoint flows and implicit pipe continuity equations.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use rayon::prelude::*;

use crate::{
    elements::pipe::PipeCell,
    network::Network,
    real::{Dual, Real},
    steady::{AssemblyMode, SteadyResult},
    transient::{
        CellBalance, PipePointState, TransientState,
        integrator::{INITIAL_BDF_WEIGHT, StageScheme},
        pipe::{
            CellStorage, CflSweep, MomentumModel, PipeForcing, PipeHistory, PipePorts,
            PipeSpatial, StorageLaw, box_with_inlet, inverse_cfl_bound_seconds,
            inverse_cfl_bound_with_storage, previous_momentum_rate, storage_density,
        },
    },
};

use super::{Cell, Evaluation, Law, Point, System};

#[derive(Clone, Copy)]
pub(super) struct TransientPreparation<'a> {
    pub previous_pressure_ref: f64,
    pub quasi_steady_below_m: Option<f64>,
    pub convective: bool,
    pub quality: Option<&'a crate::transient::quality::GasField<'a>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct BoxLayout {
    pub cells: Vec<Option<BoxCell>>,
    pub count: usize,
    /// Indexed by equation, including the outlet rows appended after station controls.
    pub continuity_rows: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct BoxCell {
    pub outlet: usize,
    pub(super) old_index: usize,
    columns: [Option<usize>; 4],
    rows: [usize; 2],
    terminal: [Option<usize>; 2],
    slots: [[Option<usize>; 4]; 2],
    terminal_slots: [Option<usize>; 2],
    model: MomentumModel,
}

impl BoxLayout {
    pub fn prepare(
        cells: &[Cell],
        ranges: &[(usize, Range<usize>)],
        points: &[Point],
        network: &Network,
        columns: (&mut Vec<String>, &mut Vec<String>),
        pressure_count: usize,
        preparation: TransientPreparation<'_>,
    ) -> Self {
        let (labels, unknowns) = columns;
        let mut storage: Vec<_> = (0..cells.len()).map(|_| None).collect();
        let mut count = 0;
        let mut continuity_rows = vec![false; labels.len()];
        for (element, range) in ranges {
            let Law::Pipe(pipe) = &cells[range.start].law else {
                continue;
            };
            let name = &network.elements[*element].link().id;
            let outlet = labels.len();
            continuity_rows.push(false);
            unknowns.push(format!("outlet flow in {name}"));
            labels.push(format!("continuity in {name}[{}]", range.len()));
            let model = if range.len() == 1
                && preparation
                    .quasi_steady_below_m
                    .is_some_and(|limit| pipe.length_m <= limit)
            {
                MomentumModel::QuasiSteady
            } else {
                MomentumModel::Inertial {
                    convective: preparation.convective,
                }
            };
            for index in range.clone() {
                let cell = &cells[index];
                let momentum = pressure_count + index;
                let is_last = index + 1 == range.end;
                let start = points[cell.from].column;
                let end = points[cell.to].column;
                let (continuity, right_flow) = if is_last {
                    (outlet, outlet)
                } else {
                    let interior = end.expect("internal pipe pressure is free");
                    labels[interior] = format!("continuity in {name}[{}]", cell.local_index + 1);
                    (interior, momentum + 1)
                };
                continuity_rows[continuity] = true;
                storage[index] = Some(BoxCell {
                    outlet: right_flow,
                    old_index: count,
                    columns: [start, end, Some(momentum), Some(right_flow)],
                    rows: [momentum, continuity],
                    terminal: [
                        (index == range.start).then_some(start).flatten(),
                        is_last.then_some(end).flatten(),
                    ],
                    slots: [[None; 4]; 2],
                    terminal_slots: [None; 2],
                    model,
                });
                count += 1;
            }
        }
        Self {
            cells: storage,
            count,
            continuity_rows,
        }
    }
}

impl BoxCell {
    pub fn add_dependencies(&self, rows: &mut [BTreeSet<usize>]) {
        for row in self.rows {
            rows[row].extend(self.columns.iter().flatten().copied());
        }
        for (row, column) in self.terminal.into_iter().zip([self.rows[0], self.outlet]) {
            if let Some(row) = row {
                rows[row].insert(column);
            }
        }
    }

    pub fn bind_slots(&mut self, slot: &impl Fn(usize, usize) -> usize) {
        self.slots = self
            .rows
            .map(|row| self.columns.map(|col| col.map(|col| slot(row, col))));
        self.terminal_slots = std::array::from_fn(|i| {
            self.terminal[i].map(|row| slot(row, [self.rows[0], self.outlet][i]))
        });
    }

    pub fn evaluate(
        &self,
        system: &System<'_>,
        cell: &Cell,
        state: &[f64],
        forcing: &PipeForcing,
        work: BoxWork<'_>,
        inlet_density: Option<Dual<4>>,
    ) -> Result<(BoxResidual, Dual<4>), String> {
        let Law::Pipe(pipe) = &cell.law else {
            unreachable!("box must belong to a pipe");
        };
        let [a, b] = [
            system.pressure(cell.from, state),
            system.pressure(cell.to, state),
        ];
        let [l, r] = [state[self.rows[0]], state[self.outlet]];
        let input = [a, b, l, r];
        let compute = |result| {
            format!(
                "{}[{}]: {result}",
                system.network.elements[cell.element].link().id,
                cell.local_index + 1
            )
        };
        let gas = system.gas_at(cell.element, cell.local_index);
        let p2 = system.pressure_ref.powi(2);
        let q = system.flow_ref;
        match work {
            BoxWork::Differentiate(target) => {
                let dual: [Dual<4>; 4] = std::array::from_fn(|i| Dual::variable(input[i], i));
                let ports = scaled_ports(dual, system.pressure_ref, q);
                // The preceding outlet was seeded in pressure lane 1. This
                // inlet uses lane 0. Preserve even signed zeros in the other lanes.
                let (result, terms, outlet) = box_with_inlet(
                    pipe,
                    ports,
                    forcing,
                    gas,
                    self.model,
                    None,
                    inlet_density.map(|rho| rho.swap_lanes(0, 1)),
                )
                .map_err(compute)?;
                let normalized = [
                    result.momentum_pa_squared / Dual::from_f64(p2),
                    result.continuity_kg_s / Dual::from_f64(q),
                ];
                let gradient = normalized.map(|x| *x.gradient());
                for (row, entries) in self.rows.into_iter().zip(gradient) {
                    if entries
                        .into_iter()
                        .any(|coefficient| !coefficient.is_finite())
                    {
                        return Err(format!("nonfinite derivative of {}", system.labels[row]));
                    }
                }
                *target = BoxEvaluation {
                    gradient,
                    spatial: Some(terms),
                };
                Ok((
                    BoxResidual {
                        residual: normalized.map(Real::value),
                        continuity_scale: result.continuity_scale_kg_s / q,
                        dynamic_scale: result.dynamic_scale_kg_s / q,
                    },
                    outlet,
                ))
            }
            BoxWork::Residual(previous) => {
                let (result, _, outlet) = box_with_inlet(
                    pipe,
                    scaled_ports(input, system.pressure_ref, q),
                    forcing,
                    gas,
                    self.model,
                    previous.and_then(|value| value.spatial.as_ref()),
                    inlet_density.map(Real::value),
                )
                .map_err(compute)?;
                Ok((
                    BoxResidual {
                        residual: [result.momentum_pa_squared / p2, result.continuity_kg_s / q],
                        continuity_scale: result.continuity_scale_kg_s / q,
                        dynamic_scale: result.dynamic_scale_kg_s / q,
                    },
                    Dual::from_f64(outlet),
                ))
            }
        }
    }

    pub fn scatter(
        &self,
        index: usize,
        value: BoxResidual,
        state: &[f64],
        evaluation: &mut Evaluation,
        derivatives: bool,
    ) {
        evaluation.throughflow[self.rows[1]] = value.continuity_scale;
        evaluation.dynamic_throughflow[self.rows[1]] = value.dynamic_scale;
        evaluation.residual[self.rows[0]] = value.residual[0];
        evaluation.residual[self.rows[1]] = value.residual[1];
        for ((row, column), sign) in self
            .terminal
            .into_iter()
            .zip([self.rows[0], self.outlet])
            .zip([1.0, -1.0])
        {
            if let Some(row) = row {
                let flux = sign * state[column];
                evaluation.residual[row] += flux;
                evaluation.throughflow[row] += flux.abs();
            }
        }
        if derivatives {
            let gradient = evaluation.box_evaluations[index].gradient;
            for (slots, entries) in self.slots.iter().zip(gradient) {
                for (location, coefficient) in slots.iter().zip(entries) {
                    if let Some(location) = location {
                        evaluation.jacobian[*location] += coefficient;
                    }
                }
            }
            for (slot, sign) in self.terminal_slots.into_iter().zip([1.0, -1.0]) {
                if let Some(slot) = slot {
                    evaluation.jacobian[slot] += sign;
                }
            }
        }
    }
}

/// A trial only writes the two residuals and their two mass scales. Neither
/// the gradient nor the SI history needs to cross the parallel join again.
#[derive(Clone, Copy, Default)]
pub(super) struct BoxResidual {
    residual: [f64; 2],
    continuity_scale: f64,
    dynamic_scale: f64,
}

pub(super) enum BoxWork<'a> {
    Differentiate(&'a mut BoxEvaluation),
    Residual(Option<&'a BoxEvaluation>),
}

#[derive(Clone, Copy, Default)]
pub(super) struct BoxEvaluation {
    gradient: [[f64; 4]; 2],
    spatial: Option<PipeSpatial>,
}

impl BoxEvaluation {
    /// Certifies the pressure block after eliminating the two local port flows.
    pub(super) fn certifies_pressure_rank(self) -> bool {
        let [u, v, r, s] = self.gradient[0];
        let [a, b, inlet, outlet] = self.gradient[1];
        let flow_sum = r + s;
        if !(outlet > 0.0 && inlet == -outlet && flow_sum.is_finite() && flow_sum < 0.0) {
            return false;
        }
        let [a, b] = [a / outlet, b / outlet];
        let inlet_column = [u - s * a, u + r * a];
        let outlet_column = [v - s * b, v + r * b];
        // The off-diagonal entries are inlet_column[1]/flow_sum and
        // -outlet_column[0]/flow_sum. The column sums are a and b.
        // Leave the LU check in place if rounding could erase strict dominance.
        let guard = |column: [f64; 2]| 64.0 * f64::EPSILON * (column[0].abs() + column[1].abs());
        let inlet_guard = guard(inlet_column);
        let outlet_guard = guard(outlet_column);
        inlet_column[1] > inlet_guard
            && outlet_column[0] < -outlet_guard
            && -flow_sum * a > inlet_guard
            && -flow_sum * b > outlet_guard
    }
}

fn scaled_ports<R: Real>([a, b, l, r]: [R; 4], pressure: f64, flow: f64) -> PipePorts<R> {
    let (pressure, flow) = (R::from_f64(pressure), R::from_f64(flow));
    PipePorts {
        pressure_pa_abs: [a * pressure, b * pressure],
        mass_flow_kg_s: [l * flow, r * flow],
    }
}

/// Gas-wall exchange of the coupled thermal model over a stage, by pipe identifier.
#[derive(Clone, Debug, Default)]
pub struct CoupledExchange {
    pub pipes: BTreeMap<String, PipeWallExchange>,
}

/// Exchange of one pipe: coefficient on the inner surface and wall or ground temperature of
/// each cell (a single value for the whole pipe with the global coefficient).
#[derive(Clone, Debug)]
pub struct PipeWallExchange {
    pub transfer_w_m2_k: f64,
    pub wall_k: Vec<f64>,
}

/// Refusal of an implicit stage by the inverse-CFL control.
#[derive(Clone, Debug)]
pub struct InverseCflRefusal {
    pub reason: String,
    /// Floor over the received stage, when the stage was refused for being at or under the floor.
    pub required_ratio: Option<f64>,
}

/// Absolute SI values collected together while validating the previous state.
/// The seed itself is scaled and may already contain new fixed pressures.
#[derive(Clone, Copy)]
pub(crate) struct CellHistory {
    pub state: PipeHistory,
    pressure_pa_abs: [f64; 2],
    mass_defect_kg: f64,
    /// Loi de stockage enregistrée des deux côtés (`model_options.pipe_storage`).
    storage: CellStorage,
}

impl CellHistory {
    fn forcing(self, seconds: f64) -> PipeForcing {
        PipeForcing::euler(self.state, Some(self.pressure_pa_abs), seconds)
            .carrying(self.mass_defect_kg)
            .with_storage(self.frozen_laws())
    }

    /// Lois des deux ports figées à l'état accepté. La relaxation thermique remplace la sienne
    /// par la réponse de l'étage dans [`System::relax_storage`].
    fn frozen_laws(self) -> [StorageLaw; 2] {
        [0, 1].map(|side| self.storage.frozen(side, self.pressure_pa_abs[side]))
    }

    /// Forcing of the initial equilibrium check, with the stored storage law.
    pub(crate) fn equilibrium_forcing(self) -> PipeForcing {
        PipeForcing::equilibrium(self.state).with_storage(self.frozen_laws())
    }
}

impl System<'_> {
    pub fn transient_forcing(
        &self,
        old: &[CellHistory],
        seconds: f64,
        scheme: StageScheme<'_>,
        previous: Option<&Evaluation>,
    ) -> Result<Vec<PipeForcing>, String> {
        let layout = self.transient.as_ref().expect("transient system");
        debug_assert_eq!(old.len(), layout.count);
        match scheme {
            StageScheme::Euler => Ok(old.iter().map(|h| h.forcing(seconds)).collect()),
            StageScheme::Bdf { initial } => {
                // Validate the earlier state against this stage's mesh and boundary groups.
                let (_, earlier) = self.transient_seed(initial)?;
                Ok(old
                    .iter()
                    .zip(earlier)
                    .map(|(h, start)| {
                        h.forcing(seconds).with_earlier(
                            start.state,
                            start.pressure_pa_abs,
                            INITIAL_BDF_WEIGHT,
                        )
                        // The defect is part of the stored mass and follows the same combination.
                        .carrying(
                            h.mass_defect_kg
                                + INITIAL_BDF_WEIGHT * (start.mass_defect_kg - h.mass_defect_kg),
                        )
                    })
                    .collect())
            }
            StageScheme::Trapezoidal => {
                // Only this scheme requires gas evaluations. Transfer one scalar per cell
                // out of the parallel loop, preserving the original first-error order.
                let rates = self.map_cells(|index| {
                    let box_cell = layout.cells[index].as_ref()?;
                    let cell = &self.cells[index];
                    let Law::Pipe(pipe) = &cell.law else {
                        unreachable!("pipe box");
                    };
                    let h = old[box_cell.old_index];
                    Some(
                        previous_momentum_rate(
                            pipe,
                            PipePorts {
                                pressure_pa_abs: h.pressure_pa_abs,
                                mass_flow_kg_s: h.state.mass_flow_kg_s,
                            },
                            h.state,
                            self.gas_at(cell.element, cell.local_index),
                            box_cell.model,
                            previous.and_then(|last| last.box_evaluations[index].spatial.as_ref()),
                        )
                        .map_err(|error| {
                            let id = &self.network.elements[cell.element].link().id;
                            format!("{id}[{}]: {error}", cell.local_index + 1)
                        }),
                    )
                });
                let mut forcing = Vec::with_capacity(layout.count);
                for (h, rate) in old.iter().zip(rates.into_iter().flatten()) {
                    forcing.push(h.forcing(seconds).trapezoid(rate?));
                }
                Ok(forcing)
            }
        }
    }

    /// Replaces the frozen law of every relaxing port by its thermal response over a stage
    /// whose instant lies `elapsed_s` after the accepted state of `old`. The exchange time,
    /// `κ_s` and its pressure slope are evaluated once per pipe point and stage at that
    /// state, with the expansion of the storage correction unless `exact` is set. For a
    /// uniform gas, the outlet of a cell and the inlet of the next one share the point, its
    /// pressure, offset, flow and pipe: the inlet then takes the outlet's law.
    ///
    /// With `coupled`, the coupled thermal model gives each pipe its own exchange: the offsets
    /// are relative to the cell gas, the gas of the stage parcels, and relax towards the wall or
    /// ground temperature of the cell with the exchange coefficient of the study
    /// ([`crate::elements::pipe::IsothermalGas::coupled_response`]). They are zero after an
    /// accepted step, whose parcels already carry its work and exchange.
    pub fn relax_storage(
        &self,
        old: &[CellHistory],
        forcing: &mut [PipeForcing],
        elapsed_s: f64,
        time_factor: f64,
        exact: bool,
        coupled: Option<&CoupledExchange>,
    ) -> Result<(), String> {
        if !old
            .iter()
            .any(|h| matches!(h.storage, CellStorage::Relaxation(_)))
        {
            return Ok(());
        }
        let layout = self.transient.as_ref().expect("transient system");
        let history = |index: usize| {
            let box_cell = layout.cells[index].as_ref()?;
            let h = old[box_cell.old_index];
            let CellStorage::Relaxation(offsets) = h.storage else {
                return None;
            };
            Some((box_cell.old_index, h, offsets))
        };
        // Exchange coefficient and wall temperature of a cell in the coupled thermal model.
        let wall = |index: usize| -> Result<Option<(f64, f64)>, String> {
            let Some(coupled) = coupled else {
                return Ok(None);
            };
            let cell = &self.cells[index];
            let id = &self.network.elements[cell.element].link().id;
            coupled
                .pipes
                .get(id)
                .and_then(|pipe| {
                    let wall_k = pipe.wall_k.get(cell.local_index).or(pipe.wall_k.first())?;
                    Some((pipe.transfer_w_m2_k, *wall_k))
                })
                .map(Some)
                .ok_or_else(|| format!("{id}: missing coupled gas-wall exchange"))
        };
        // The inlet of `index` is the outlet of `index − 1`, with the same law.
        let shared_inlet = |index: usize, h: &CellHistory, offsets: [f64; 2]| {
            let cell = &self.cells[index];
            if cell.local_index == 0 || index == 0 {
                return false;
            }
            let before = &self.cells[index - 1];
            let Some((_, last, last_offsets)) = history(index - 1) else {
                return false;
            };
            before.element == cell.element
                && before.local_index + 1 == cell.local_index
                && std::ptr::eq(
                    self.gas_at(before.element, before.local_index),
                    self.gas_at(cell.element, cell.local_index),
                )
                && last.pressure_pa_abs[1].to_bits() == h.pressure_pa_abs[0].to_bits()
                && last_offsets[1].to_bits() == offsets[0].to_bits()
                && last.state.mass_flow_kg_s[1].to_bits() == h.state.mass_flow_kg_s[0].to_bits()
                && matches!(
                    (wall(index - 1), wall(index)),
                    (Ok(a), Ok(b)) if a.map(|(u, t)| (u.to_bits(), t.to_bits()))
                        == b.map(|(u, t)| (u.to_bits(), t.to_bits()))
                )
        };
        let laws = self.map_cells(|index| {
            let (old_index, h, offsets) = history(index)?;
            let cell = &self.cells[index];
            let Law::Pipe(pipe) = &cell.law else {
                unreachable!("pipe box");
            };
            let gas = self.gas_at(cell.element, cell.local_index);
            let exchange = wall(index);
            let response = |side: usize| {
                let exchange = exchange.clone()?;
                let fail = |error: crate::elements::pipe::ElementError| {
                    let id = &self.network.elements[cell.element].link().id;
                    format!("{id}[{}]: {error}", cell.local_index + 1)
                };
                if let Some((transfer_w_m2_k, wall_k)) = exchange {
                    return gas
                        .coupled_response(
                            pipe,
                            h.pressure_pa_abs[side],
                            offsets[side],
                            wall_k - gas.storage_temperature().kelvin(),
                            transfer_w_m2_k,
                            elapsed_s,
                        )
                        .and_then(|(response, _)| {
                            if exact { Ok(response) } else { gas.expand_correction(response) }
                        })
                        .map(StorageLaw::Relaxation)
                        .map_err(fail);
                }
                let state = (
                    h.pressure_pa_abs[side],
                    offsets[side],
                    h.state.mass_flow_kg_s[side],
                );
                let tabulated = if exact {
                    Ok(None)
                } else {
                    gas.tabulated_response(pipe, state.0, state.1, state.2, elapsed_s, time_factor)
                };
                tabulated
                    .and_then(|tabulated| match tabulated {
                        Some((response, _)) => Ok(response),
                        None => gas
                            .thermal_response(
                                pipe,
                                state.0,
                                state.1,
                                state.2,
                                elapsed_s,
                                time_factor,
                            )
                            .and_then(|(response, _)| {
                                if exact {
                                    Ok(response)
                                } else {
                                    gas.expand_correction(response)
                                }
                            }),
                    })
                    .map(StorageLaw::Relaxation)
                    .map_err(fail)
            };
            let inlet = if shared_inlet(index, &h, offsets) {
                None
            } else {
                Some(response(0))
            };
            Some((old_index, inlet, response(1)))
        });
        let mut outlet = None;
        for (index, inlet, law) in laws.into_iter().flatten() {
            let inlet = match inlet {
                Some(inlet) => inlet?,
                None => outlet.expect("shared inlet follows its outlet"),
            };
            let law = law?;
            outlet = Some(law);
            forcing[index] = forcing[index].with_storage([inlet, law]);
        }
        Ok(())
    }

    pub fn transient_cell_balance(&self, evaluation: &Evaluation) -> CellBalance {
        let layout = self.transient.as_ref().expect("transient system");
        let mut report = CellBalance::default();
        for (row, &continuity) in layout.continuity_rows.iter().enumerate() {
            if !continuity {
                continue;
            }
            let error = evaluation.residual[row].abs();
            let dynamic_scale = evaluation.dynamic_throughflow[row].max(super::MASS_NORM_FLOOR);
            report.max_error_kg_s = report.max_error_kg_s.max(error * self.flow_ref);
            report.max_relative_to_dynamic_terms = report
                .max_relative_to_dynamic_terms
                .max(error / dynamic_scale);
        }
        report
    }

    pub fn check_inverse_cfl(
        &self,
        state: &[f64],
        history: &[CellHistory],
        seconds: f64,
    ) -> Result<Option<crate::transient::InverseCourantFloor>, InverseCflRefusal> {
        let floor = self
            .inverse_cfl_floor(state, history)
            .map_err(|reason| InverseCflRefusal {
                reason,
                required_ratio: None,
            })?;
        if let Some(floor) = &floor
            && seconds <= floor.seconds
        {
            return Err(InverseCflRefusal {
                reason: format!(
                    "{}: inverse CFL requires a step above {:.9} s, received {seconds:.9} s",
                    floor.pipe_cell, floor.seconds
                ),
                required_ratio: Some(floor.seconds / seconds),
            });
        }
        Ok(floor)
    }

    /// `history` porte les origines isentropiques éventuelles des ports, dont dépend la célérité.
    pub fn inverse_cfl_floor(
        &self,
        state: &[f64],
        history: &[CellHistory],
    ) -> Result<Option<crate::transient::InverseCourantFloor>, String> {
        let layout = self.transient.as_ref().expect("transient system");
        let isentropic = history
            .iter()
            .any(|h| matches!(h.storage, CellStorage::Isentropic(_)));
        // The thermal relaxation bounds the step with the fastest possible speed, c_s.
        let adiabatic = history
            .iter()
            .any(|h| matches!(h.storage, CellStorage::Relaxation(_)));
        let inputs = |index: usize| {
            let box_cell = layout.cells[index].as_ref()?;
            let cell = &self.cells[index];
            let Law::Pipe(pipe) = &cell.law else {
                unreachable!("pipe box");
            };
            let ports = scaled_ports(
                [
                    self.pressure(cell.from, state),
                    self.pressure(cell.to, state),
                    state[box_cell.rows[0]],
                    state[box_cell.outlet],
                ],
                self.pressure_ref,
                self.flow_ref,
            );
            Some((pipe, ports, box_cell.model))
        };
        // A shared endpoint has the same absolute pressure on both sides.
        // Keep the last gas evaluation local to this scan and each Rayon job.
        // Indexed collection preserves the first error and first equal maximum.
        let bounds = if !isentropic && self.cell_gases.is_empty() && self.gas.has_pressure_spline()
        {
            let law = if adiabatic {
                CellStorage::Relaxation([0.0; 2]).frozen(0, self.pressure_ref)
            } else {
                StorageLaw::Isothermal
            };
            let init = || CflSweep::with_law(&self.gas, law);
            let bound = |sweep: &mut CflSweep<'_, '_, _>, index| {
                let (pipe, ports, model) = inputs(index)?;
                Some(sweep.bound(pipe, ports, model))
            };
            let indices = 0..self.cells.len();
            match self.assembly {
                AssemblyMode::Sequential => {
                    let mut sweep = init();
                    indices.map(|index| bound(&mut sweep, index)).collect()
                }
                AssemblyMode::Parallel => indices.into_par_iter().map_init(init, bound).collect(),
            }
        } else {
            self.map_cells(|index| {
                let (pipe, ports, model) = inputs(index)?;
                let cell = &self.cells[index];
                let gas = self.gas_at(cell.element, cell.local_index);
                if !(isentropic || adiabatic) {
                    return Some(inverse_cfl_bound_seconds(pipe, ports, gas, model));
                }
                let box_cell = layout.cells[index].as_ref()?;
                let laws = history[box_cell.old_index].frozen_laws();
                Some(inverse_cfl_bound_with_storage(pipe, ports, gas, model, laws))
            })
        };
        let mut worst = None;
        for (index, bound) in bounds.into_iter().enumerate() {
            let Some(bound) = bound else {
                continue;
            };
            let cell = &self.cells[index];
            let name = || {
                format!(
                    "{}[{}]",
                    self.network.elements[cell.element].link().id,
                    cell.local_index + 1
                )
            };
            let minimum = bound.map_err(|error| format!("{}: {error}", name()))?;
            if minimum > 0.0 && worst.as_ref().is_none_or(|(last, _)| minimum > *last) {
                worst = Some((minimum, name()));
            }
        }
        Ok(worst.map(
            |(seconds, pipe_cell)| crate::transient::InverseCourantFloor { pipe_cell, seconds },
        ))
    }

    pub fn transient_history_mismatch(
        &self,
        seed: &[f64],
        previous: &TransientState,
    ) -> Result<(f64, f64), String> {
        let mut pressure: f64 = 0.0;
        let mut density: f64 = 0.0;
        let relative = |a: f64, b: f64| (a - b).abs() / a.abs().max(b.abs());
        for (i, node) in self.network.nodes.iter().enumerate() {
            let expected = self.pressure(self.structure.node_group[i], seed) * self.pressure_ref;
            let stored = previous
                .pressure_pa_abs
                .get(&node.id)
                .copied()
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or_else(|| format!("{}: missing valid previous pressure", node.id))?;
            pressure = pressure.max(relative(expected, stored));
        }
        let layout = self.transient.as_ref().expect("transient system");
        for (edge, range) in &self.cell_ranges {
            if layout.cells[range.start].is_none() {
                continue;
            }
            let id = &self.network.elements[*edge].link().id;
            for (index, pair) in range.clone().zip(previous.pipes[id].windows(2)) {
                let cell = &self.cells[index];
                let storage = previous.cell_storage(id, cell.local_index);
                for (((port, point), stored_density), side) in [cell.from, cell.to]
                    .into_iter()
                    .zip(pair)
                    .zip(previous.cell_densities(id, cell.local_index, pair))
                    .zip(0..)
                {
                    let expected = self.pressure(port, seed) * self.pressure_ref;
                    pressure = pressure.max(relative(expected, point.pressure_pa_abs));
                    let expected = storage_density(
                        self.gas_at(*edge, cell.local_index),
                        point.pressure_pa_abs,
                        &storage.frozen(side, point.pressure_pa_abs),
                    )
                    .map_err(|error| format!("{id}: {error}"))?;
                    density = density.max(relative(expected, stored_density));
                }
            }
        }
        Ok((pressure, density))
    }

    /// The Newton guess uses nominal speeds and zero suction fuel. Check the
    /// resolved physical point instead, without changing any step's starting guess.
    pub(crate) fn restore_equilibrium_stations(
        &self,
        seed: &mut [f64],
        previous: &TransientState,
        conditions: &crate::network::SimulationConditions,
    ) -> Result<bool, String> {
        use crate::network::StationControl;

        let saved = &previous.stationary_station_values;
        if saved.is_empty() {
            return Ok(true); // Legacy restart, profile input or no equipped stations.
        }
        for (id, point) in saved {
            if point.configuration_id.is_empty()
                || point.unknowns_si.is_empty()
                || point
                    .unknowns_si
                    .iter()
                    .any(|(name, x)| name.is_empty() || !x.is_finite())
            {
                return Err(format!("{id}: invalid steady station variables"));
            }
        }
        // A station may have stopped or entered a contracted bypass at time zero.
        let mut visited = self
            .stations_without_cells
            .keys()
            .filter(|&&edge| saved.contains_key(&self.network.elements[edge].link().id))
            .count();
        let mut compatible = visited == 0;
        for (edge, range) in &self.cell_ranges {
            let id = &self.network.elements[*edge].link().id;
            let Law::Station(station) = &self.cells[range.start].law else {
                continue;
            };
            let unknowns = station.law.unknowns();
            let Some(point) = saved.get(id) else {
                compatible &= unknowns.is_empty();
                continue;
            };
            visited += 1;
            if !matches!(
                conditions.stations.get(id),
                Some(StationControl::InService(service))
                    if service.configuration_id == point.configuration_id
            ) {
                // A new configuration may be a deliberate jump at zero.
                compatible = false;
                continue;
            }
            if point.unknowns_si.len() != unknowns.len() {
                return Err(format!("{id}: wrong steady station variable count"));
            }
            for ((target, unknown), (name, value)) in seed[station.extra.clone()]
                .iter_mut()
                .zip(unknowns)
                .zip(&point.unknowns_si)
            {
                let scaled = *value / unknown.scale;
                if *name != unknown.id || !scaled.is_finite() {
                    return Err(format!("{id}: invalid steady station variable {name}"));
                }
                *target = scaled;
            }
        }
        if visited != saved.len() {
            return Err("unknown station in steady departure".into());
        }
        Ok(compatible)
    }

    pub fn transient_seed(
        &self,
        previous: &TransientState,
    ) -> Result<(Vec<f64>, Vec<CellHistory>), String> {
        let layout = self.transient.as_ref().expect("transient system");
        let mut state = vec![0.0; self.dimension()];
        state[..self.pressure_count].fill(1.0);
        for (group, nodes) in self.structure.groups.iter().enumerate() {
            if let Some(column) = self.points[group].column {
                let id = nodes
                    .iter()
                    .map(|&n| &self.network.nodes[n].id)
                    .min()
                    .expect("pressure group");
                let p = previous
                    .pressure_pa_abs
                    .get(id)
                    .copied()
                    .filter(|&p| p.is_finite() && p > 0.0)
                    .ok_or_else(|| format!("{id}: missing valid previous pressure"))?;
                state[column] = p / self.pressure_ref;
            }
        }

        let mut history = Vec::with_capacity(layout.count);
        for (edge, range) in &self.cell_ranges {
            let id = &self.network.elements[*edge].link().id;
            if layout.cells[range.start].is_none() {
                let q = previous
                    .element_inlet_flow_kg_s
                    .get(id)
                    .copied()
                    .unwrap_or_default();
                if !q.is_finite() {
                    return Err(format!("{id}: invalid previous element inlet flow"));
                }
                state[self.pressure_count + range.start] = q / self.flow_ref;
                continue;
            }
            let points = previous
                .pipes
                .get(id)
                .filter(|points| points.len() == range.len() + 1)
                .ok_or_else(|| format!("{id}: previous pipe points do not match the mesh"))?;
            let defects = previous.pipe_mass_defect_kg.get(id);
            if previous
                .pipe_isentropic_reference_pa_abs
                .get(id)
                .is_some_and(|values| {
                    values.len() != range.len() + 1
                        || values
                            .iter()
                            .any(|value| !(value.is_finite() && *value > 0.0))
                })
            {
                return Err(format!("{id}: invalid isentropic storage reference"));
            }
            if previous
                .pipe_cell_temperature_offset_k
                .get(id)
                .is_some_and(|values| {
                    values.len() != range.len()
                        || values.iter().flatten().any(|value| {
                            !(value.is_finite()
                                && value.abs()
                                    <= crate::elements::pipe::MAX_TEMPERATURE_OFFSET_K)
                        })
                })
            {
                return Err(format!("{id}: invalid gas temperature offsets"));
            }
            if defects.is_some_and(|values| {
                values.len() != range.len() || values.iter().any(|value| !value.is_finite())
            }) {
                return Err(format!("{id}: invalid previous mass defects"));
            }
            for ((index, pair), position) in range.clone().zip(points.windows(2)).zip(0..) {
                let [first, second] = [pair[0], pair[1]];
                let [left, right] = [first.pressure_pa_abs, second.pressure_pa_abs];
                let densities = previous.cell_densities(id, position, pair);
                let flows = [first.mass_flow_kg_s, second.mass_flow_kg_s];
                if ![left, right]
                    .into_iter()
                    .chain(densities)
                    .all(|value| value.is_finite() && value > 0.0)
                    || !flows.iter().all(|value| value.is_finite())
                {
                    return Err(format!("{id}[{position}]: invalid previous pipe point"));
                }
                let pipe = layout.cells[index].as_ref().expect("pipe box");
                state[pipe.rows[0]] = flows[0] / self.flow_ref;
                state[pipe.outlet] = flows[1] / self.flow_ref;
                if index + 1 < range.end {
                    let column = self.points[self.cells[index].to]
                        .column
                        .expect("internal pressure column");
                    state[column] = right / self.pressure_ref;
                }
                debug_assert_eq!(history.len(), pipe.old_index);
                history.push(CellHistory {
                    state: PipeHistory {
                        density_kg_m3: densities,
                        mass_flow_kg_s: flows,
                    },
                    pressure_pa_abs: [left, right],
                    mass_defect_kg: defects.map_or(0.0, |values| values[position]),
                    storage: previous.cell_storage(id, position),
                });
            }
        }
        if !previous.pipe_isentropic_reference_pa_abs.is_empty()
            && previous.pipe_isentropic_reference_pa_abs.len() != previous.pipes.len()
        {
            return Err("isentropic storage references do not cover every pipe".into());
        }
        if !previous.pipe_cell_temperature_offset_k.is_empty()
            && (previous.pipe_cell_temperature_offset_k.len() != previous.pipes.len()
                || !previous.pipe_isentropic_reference_pa_abs.is_empty())
        {
            return Err("gas temperature offsets do not cover every pipe".into());
        }
        if previous.pipes.len()
            != self
                .cell_ranges
                .iter()
                .filter(|(_, r)| layout.cells[r.start].is_some())
                .count()
        {
            return Err("previous state contains pipes outside the current mesh".into());
        }
        self.seed_stations(&mut state);
        Ok((state, history))
    }

    /// Euler's trapezoidal quadrature defect, filtered by the endpoint implicit tangent.
    /// The right-hand side has zero entries for algebraic equations.
    pub(crate) fn euler_step_error(
        &self,
        end: &[f64],
        previous: &TransientState,
        seconds: f64,
        forcing: &[PipeForcing],
        control: crate::options::StepControl,
        solve: impl FnOnce(&[f64]) -> Result<Vec<f64>, String>,
    ) -> Result<f64, String> {
        let layout = self.transient.as_ref().expect("transient system");
        let mut rhs = vec![0.0; end.len()];
        let mut differential_cells = Vec::with_capacity(layout.count);
        let average = |[left, right]: [f64; 2]| 0.5 * (left + right);
        let mass_scale = seconds * self.flow_ref;
        let momentum_scale = seconds * self.pressure_ref.powi(2);
        for (box_cell, cell) in layout.cells.iter().zip(self.cells.iter()) {
            let (Some(box_cell), Law::Pipe(pipe)) = (box_cell, &cell.law) else {
                continue;
            };
            let id = &self.network.elements[cell.element].link().id;
            let index = cell.local_index;
            let old = &previous.pipes[id][index..=index + 1];
            let gas = self.gas_at(cell.element, index);
            let area = crate::elements::pipe::cross_section(pipe.diameter_m);
            let volume = area * pipe.length_m;
            let old_ports = PipePorts {
                pressure_pa_abs: [old[0].pressure_pa_abs, old[1].pressure_pa_abs],
                mass_flow_kg_s: [old[0].mass_flow_kg_s, old[1].mass_flow_kg_s],
            };
            let old = PipeHistory {
                density_kg_m3: previous.cell_densities(id, index, old),
                mass_flow_kg_s: old_ports.mass_flow_kg_s,
            };
            let pressure =
                [cell.from, cell.to].map(|point| self.pressure(point, end) * self.pressure_ref);
            let laws = forcing[box_cell.old_index].storage();
            let [left, right] = [0, 1].map(|side| {
                storage_density(gas, Dual::<1>::variable(pressure[side], 0), &laws[side])
            });
            let left = left.map_err(|error| error.to_string())?;
            let right = right.map_err(|error| error.to_string())?;
            let density = average([left.value(), right.value()]);
            let density_rate = (old.mass_flow_kg_s[0] - old.mass_flow_kg_s[1]) / volume;
            let density_defect =
                0.5 * (density - average(old.density_kg_m3) - seconds * density_rate);
            rhs[box_cell.rows[1]] = volume * density_defect / mass_scale;

            let flows = [box_cell.rows[0], box_cell.outlet].map(|i| end[i] * self.flow_ref);
            let flow = average(flows);
            let inertial = box_cell.model != MomentumModel::QuasiSteady;
            if inertial {
                let rate = previous_momentum_rate(pipe, old_ports, old, gas, box_cell.model, None)
                    .map_err(|error| error.to_string())?;
                let flow_defect = 0.5 * (flow - average(old.mass_flow_kg_s) - 0.5 * seconds * rate);
                let inertia = pipe
                    .fitted_momentum(pressure, flows[0], Some(flows[1]), gas)
                    .map_err(|error| error.to_string())?
                    .inertia_factor(pressure);
                rhs[box_cell.rows[0]] = -2.0 * inertia * flow_defect / momentum_scale;
            }
            differential_cells.push((
                box_cell,
                [left.gradient()[0], right.gradient()[0]],
                density,
                inertial.then_some(flow),
            ));
        }

        if differential_cells.is_empty() {
            return Ok(0.0);
        }
        if rhs.iter().any(|value| !value.is_finite()) {
            return Err("nonfinite Euler defect".into());
        }
        let correction = solve(&rhs)?;
        if correction.iter().any(|value| !value.is_finite()) {
            return Err("nonfinite correction of the Euler defect".into());
        }
        let scale = |absolute, value: f64| absolute + control.relative_tolerance * value.abs();
        let mut error = 0.0_f64;
        for (cell, density_gradient, density, flow) in differential_cells {
            let pressure_error = [cell.columns[0], cell.columns[1]]
                .map(|column| column.map_or(0.0, |i| correction[i]) * self.pressure_ref);
            let density_error = average([
                pressure_error[0] * density_gradient[0],
                pressure_error[1] * density_gradient[1],
            ]);
            error = error.max(density_error.abs() / scale(control.absolute_density_kg_m3, density));
            if let Some(flow) = flow {
                let flow_error =
                    average([correction[cell.rows[0]], correction[cell.outlet]]) * self.flow_ref;
                error = error.max(flow_error.abs() / scale(control.absolute_flow_kg_s, flow));
            }
        }
        Ok(error)
    }

    pub fn transient_result(
        &self,
        state: &[f64],
        old: &[CellHistory],
        forcing: &[PipeForcing],
        carry_defect: bool,
        hydraulics: &SteadyResult,
    ) -> Result<(TransientState, f64, f64), String> {
        let layout = self.transient.as_ref().expect("transient system");
        let mut pipes: BTreeMap<String, Vec<PipePointState>> = BTreeMap::new();
        let mut pipe_cell_density_kg_m3 = BTreeMap::new();
        let mut pipe_mass_defect_kg = BTreeMap::new();
        let mut pipe_cell_temperature_offset_k = BTreeMap::new();
        // Match TransientState::linepack_kg when comparing large inventories.
        let mut total = crate::transient::CompensatedSum::default();
        let mut change = 0.0;
        for (element, range) in &self.cell_ranges {
            if layout.cells[range.start].is_none() {
                continue;
            }
            let id = &self.network.elements[*element].link().id;
            let mut points = Vec::with_capacity(range.len() + 1);
            let mut cell_densities = Vec::new();
            let mut defects = Vec::new();
            let mut offsets: Vec<[f64; 2]> = Vec::new();
            for index in range.clone() {
                let cell = &self.cells[index];
                let Law::Pipe(pipe) = &cell.law else {
                    unreachable!("pipe box");
                };
                let layout = layout.cells[index].as_ref().expect("prepared box");
                let gas = self.gas_at(*element, cell.local_index);
                let laws = forcing[layout.old_index].storage();
                let at = |point, column: usize, side: usize| -> Result<_, String> {
                    let pressure_pa_abs = self.pressure(point, state) * self.pressure_ref;
                    let law = &laws[side];
                    let density_kg_m3 = storage_density(gas, pressure_pa_abs, law)
                        .map_err(|error| format!("{id}: {error}"))?;
                    // The accepted offset θ(pⁿ⁺¹) is the history of the next stage.
                    let offset = match law {
                        StorageLaw::Relaxation(response) => Some(response.offset(pressure_pa_abs).0),
                        _ => None,
                    };
                    Ok((
                        PipePointState {
                            pressure_pa_abs,
                            density_kg_m3,
                            mass_flow_kg_s: state[column] * self.flow_ref,
                        },
                        offset,
                    ))
                };
                // A uniform gas shares the point, its density and its offset with the
                // previous cell: both sides have the same history, flow and law.
                let shared = if self.node_composition.is_none() {
                    points.last().copied().map(|point| {
                        (point, offsets.last().map(|pair: &[f64; 2]| pair[1]))
                    })
                } else {
                    None
                };
                let (first, first_offset) =
                    shared.map_or_else(|| at(cell.from, layout.rows[0], 0), Ok)?;
                let (second, second_offset) = at(cell.to, layout.outlet, 1)?;
                if let (Some(left), Some(right)) = (first_offset, second_offset) {
                    if !(left.is_finite() && right.is_finite()) {
                        return Err(format!("{id}: nonfinite gas temperature offset"));
                    }
                    offsets.push([left, right]);
                }
                if points.is_empty() {
                    points.push(first);
                }
                points.push(second);
                let current = PipeHistory {
                    density_kg_m3: [first.density_kg_m3, second.density_kg_m3],
                    mass_flow_kg_s: [first.mass_flow_kg_s, second.mass_flow_kg_s],
                };
                if self.node_composition.is_some() {
                    cell_densities.push(current.density_kg_m3);
                }
                if carry_defect {
                    let left = forcing[layout.old_index].remaining_defect_kg(pipe, current);
                    if !left.is_finite() {
                        return Err(format!("{id}: nonfinite cell mass defect"));
                    }
                    defects.push(left);
                }
                let past = old[layout.old_index].state;
                total.add(linepack(pipe, current)?);
                // Sum each density difference before applying the half-volume.
                change += 0.5
                    * crate::elements::pipe::cross_section(pipe.diameter_m)
                    * pipe.length_m
                    * ((current.density_kg_m3[0] - past.density_kg_m3[0])
                        + (current.density_kg_m3[1] - past.density_kg_m3[1]));
            }
            pipes.insert(id.clone(), points);
            if !defects.is_empty() {
                pipe_mass_defect_kg.insert(id.clone(), defects);
            }
            if !cell_densities.is_empty() {
                pipe_cell_density_kg_m3.insert(id.clone(), cell_densities);
            }
            if !offsets.is_empty() {
                pipe_cell_temperature_offset_k.insert(id.clone(), offsets);
            }
        }
        let total = total.value();
        if !total.is_finite() || !change.is_finite() {
            return Err("nonfinite network linepack".into());
        }
        Ok((
            TransientState {
                pressure_pa_abs: hydraulics.pressure_pa_abs.clone(),
                element_inlet_flow_kg_s: hydraulics.mass_flow_kg_s.clone(),
                stationary_station_values: Default::default(),
                modes: Some(crate::transient::ModeSnapshot::from_hydraulics(hydraulics)),
                logic_stopped_stations: Default::default(),
                cumulative_boundary_mass_kg: 0.0,
                cumulative_balance_error_kg: 0.0,
                pipes,
                pipe_cell_density_kg_m3,
                pipe_mass_defect_kg,
                pipe_isentropic_reference_pa_abs: Default::default(),
                pipe_cell_temperature_offset_k,
                quality: None,
            },
            total,
            change,
        ))
    }
}

fn linepack(pipe: &PipeCell, history: PipeHistory) -> Result<f64, String> {
    history.linepack_kg(pipe).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::BoxEvaluation;

    #[test]
    fn inverse_cfl_keeps_first_tie_first_error_and_local_gases() {
        use super::{AssemblyMode, Law, PipePorts, System, inverse_cfl_bound_seconds};
        use crate::{
            assembly::structure,
            elements::pipe::IsothermalGas,
            gas::{
                composition::{Component, Composition},
                eos::Gerg2008,
                table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
            },
            network::{Network, SimulationConditions},
            options::ModelOptions,
            steady::SteadyConfig,
            transient::{TransientConfig, TransientState},
            units::Temperature,
        };
        use serde_json::json;

        let (network, conditions, previous): (Network, SimulationConditions, TransientState) =
            serde_json::from_value(json!([{
                "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                         {"id":"b","kind":"exit","elevation_m":0.0}],
                "edges":[{"kind":"pipe","id":"p","from":"a","to":"b","length_m":2000.0,
                          "diameter_m":0.8,"roughness_m":0.00001}]
            },{"pressure_pa_abs":{"a":3e6}},
            {"pressure_pa_abs":{},"pipes":{},"element_inlet_flow_kg_s":{}}]))
            .unwrap();
        let mix = Composition::pure(Component::Methane);
        let t = Temperature::from_kelvin(288.15).unwrap();
        let table = GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
                temperature: TemperatureGrid::Isothermal(t),
                sources: vec![mix],
                simplex_degree: 0,
            },
        )
        .unwrap();
        let mut hydraulic = SteadyConfig::new(&Gerg2008, &mix, t);
        hydraulic.max_cell_length_m = Some(1000.);
        hydraulic.table = Some((&table, &[1.]));
        let config = TransientConfig::new(hydraulic);
        let topology = structure::build_transient(&network, &conditions, false).unwrap();
        let mut system = System::prepare_transient(
            &network,
            &topology,
            &config,
            &ModelOptions::default(),
            &conditions,
            &previous,
            None,
            None,
        )
        .unwrap();
        let state = vec![1.; system.dimension()];
        let mut invalid = state.clone();
        invalid[system.pressure_count..].fill(1e12);
        assert!(system.gas.has_pressure_spline());
        for local in [false, true] {
            if local {
                let cold = Temperature::from_kelvin(250.).unwrap();
                system.cell_gases = vec![vec![
                    IsothermalGas::new(&Gerg2008, &mix, t),
                    IsothermalGas::new(&Gerg2008, &mix, cold),
                ]];
            }
            let expected = if local { 1 } else { 0 };
            let Law::Pipe(pipe) = &system.cells[expected].law else {
                panic!("expected pipe");
            };
            let reference = inverse_cfl_bound_seconds(
                pipe,
                PipePorts {
                    pressure_pa_abs: [system.pressure_ref; 2],
                    mass_flow_kg_s: [system.flow_ref; 2],
                },
                system.gas_at(0, expected),
                system.transient.as_ref().unwrap().cells[expected]
                    .as_ref()
                    .unwrap()
                    .model,
            )
            .unwrap();
            for mode in [AssemblyMode::Sequential, AssemblyMode::Parallel] {
                system.assembly = mode;
                let floor = system.inverse_cfl_floor(&state, &[]).unwrap().unwrap();
                assert_eq!(floor.pipe_cell, format!("p[{}]", expected + 1));
                assert_eq!(floor.seconds.to_bits(), reference.to_bits());
                let refusal = system
                    .check_inverse_cfl(&state, &[], reference)
                    .unwrap_err();
                assert_eq!(refusal.required_ratio, Some(1.));
                assert!(
                    system
                        .check_inverse_cfl(&state, &[], reference.next_up())
                        .is_ok()
                );
                let error = system.inverse_cfl_floor(&invalid, &[]).unwrap_err();
                assert!(error.starts_with("p[1]:"), "{error}");
            }
        }
    }

    #[test]
    fn sufficient_rank_test_rejects_a_positive_pressure_off_diagonal() {
        let mut cell = BoxEvaluation {
            gradient: [[2.0, -2.0, -1.0, -1.0], [0.2, 0.2, -1.0, 1.0]],
            ..Default::default()
        };
        assert!(cell.certifies_pressure_rank());
        cell.gradient[0][1] = -0.1;
        assert!(!cell.certifies_pressure_rank());
    }
}
