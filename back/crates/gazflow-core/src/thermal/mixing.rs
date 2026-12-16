//! Upwind enthalpy system at fixed port flows and pressures.

use super::{EnergyBalance, ThermalInput, enthalpy::temperature_at_enthalpy, pipe::HeatCell};
use crate::{
    elements::pipe::STANDARD_GRAVITY_M_S2,
    gas::composition::Composition,
    linalg::{CscPattern, FaerSparseLu, SparseSolver},
    network::{Element, Network},
    steady::{SteadyConfig, SteadyResult},
    units::{Pressure, Temperature},
};
use std::collections::BTreeMap;

pub(super) struct Transport {
    pub nodes: BTreeMap<String, Temperature>,
    pub cells: BTreeMap<String, Vec<Temperature>>,
    pub outlets: BTreeMap<String, Temperature>,
    pub undetermined: Vec<String>,
    pub undetermined_pipes: Vec<String>,
    pub energy: EnergyBalance,
}

pub(crate) struct Balance {
    diag: Vec<f64>,
    columns: Vec<BTreeMap<usize, f64>>,
    rhs: Vec<f64>,
}

impl Balance {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            diag: vec![0.; n],
            columns: vec![BTreeMap::new(); n],
            rhs: vec![0.; n],
        }
    }

    pub(crate) fn inject(&mut self, to: usize, rate: f64, enthalpy: f64) {
        self.diag[to] += rate;
        self.rhs[to] += rate * enthalpy;
    }

    /// h_arrival = gain * h_departure + offset in this thermal iteration.
    pub(crate) fn transfer(&mut self, from: usize, to: usize, rate: f64, gain: f64, offset: f64) {
        self.inject(to, rate, offset);
        if gain != 0. && rate != 0. {
            *self.columns[from].entry(to).or_default() -= rate * gain;
        }
    }

    pub(crate) fn solve(mut self, previous: &[f64]) -> Result<(Vec<f64>, Vec<usize>), String> {
        let n = self.rhs.len();
        let mut undetermined = Vec::new();
        for (i, col) in self.columns.iter_mut().enumerate() {
            if self.diag[i] == 0. {
                undetermined.push(i);
                self.diag[i] = 1.;
                self.rhs[i] = previous[i];
            }
            *col.entry(i).or_default() += self.diag[i];
            self.rhs[i] /= self.diag[i];
        }
        let mut offsets = vec![0];
        let mut rows = Vec::new();
        let mut coeff = Vec::new();
        for col in self.columns {
            for (row, value) in col {
                rows.push(row);
                coeff.push(value / self.diag[row]);
            }
            offsets.push(rows.len());
        }
        let answer = (|| {
            let pattern = CscPattern::try_new(n, offsets, rows)?;
            let symbolic = FaerSparseLu.analyze(&pattern)?;
            let numeric = FaerSparseLu.factorize(&symbolic, &pattern, &coeff)?;
            FaerSparseLu.solve(&numeric, &self.rhs)
        })()
        .map_err(|e: crate::linalg::SparseError| format!("enthalpy mixing system: {e}"))?;
        Ok((answer, undetermined))
    }
}

struct Field<'a> {
    network: &'a Network,
    gas: &'a SteadyConfig<'a>,
    input: &'a ThermalInput,
    hydraulic: &'a SteadyResult,
    prior: &'a BTreeMap<String, Temperature>,
    indices: BTreeMap<&'a str, usize>,
}

impl Field<'_> {
    fn node_composition(&self, id: &str) -> &Composition {
        self.gas
            .quality_field
            .map_or(self.gas.composition, |field| &field.nodes[id])
    }

    fn h(&self, p: f64, t: Temperature, composition: &Composition) -> Result<f64, String> {
        let p = Pressure::from_pascals(p).map_err(|e| e.to_string())?;
        self.gas
            .eos
            .evaluate(p, t, composition)
            .map(|s| s.values.enthalpy_j_kg)
            .map_err(|e| e.to_string())
    }

    fn pipe(
        &self,
        element: &Element,
        flow: f64,
        up: usize,
        down: usize,
        energy: &mut EnergyBalance,
    ) -> Result<(Temperature, Vec<Temperature>, f64), String> {
        let Element::Pipe {
            link,
            length_m,
            diameter_m,
            heat_transfer_w_m2_k,
            ..
        } = element
        else {
            unreachable!()
        };
        let id = &link.id;
        let pressure = &self.hydraulic.pressure_pa_abs;
        let mut p = vec![pressure[&link.from]];
        if let Some(internal) = self.hydraulic.pipe_internal_pressure_pa_abs.get(id) {
            p.extend(internal);
        }
        p.push(pressure[&link.to]);
        if flow < 0. {
            p.reverse();
        }
        let count = p.len() - 1;
        let up = &self.network.nodes[up];
        let down = &self.network.nodes[down];
        let dz = down.elevation_m - up.elevation_m;
        let (transfer, ground) = self.input.pipe_exchange(
            id,
            *heat_transfer_w_m2_k,
            diameter_m.metres(),
            self.prior[&up.id],
        )?;
        let cell = HeatCell {
            length_m: length_m.metres() / count as f64,
            diameter_m: diameter_m.metres(),
            elevation_gain_m: dz / count as f64,
            transfer_w_m2_k: transfer,
            ground,
        };
        let mut temperature = self.prior[&up.id];
        let mut means = Vec::with_capacity(count);
        let mut gain = 1.;
        for ends in p.windows(2) {
            let p_in = Pressure::from_pascals(ends[0]).map_err(|e| e.to_string())?;
            let p_out = Pressure::from_pascals(ends[1]).map_err(|e| e.to_string())?;
            let result = cell
                .advance(
                    self.gas.eos,
                    self.node_composition(&up.id),
                    flow.abs(),
                    p_in,
                    p_out,
                    temperature,
                )
                .map_err(|e| format!("{id}: {e}"))?;
            gain *= result.retained_fraction;
            energy.ground_to_gas_w += result.ground_heat_w;
            temperature = result.outlet;
            means.push(result.mean_temperature);
        }
        energy.elevation_gain_w += flow.abs() * STANDARD_GRAVITY_M_S2 * dz;
        if flow < 0. {
            means.reverse();
        }
        Ok((temperature, means, gain))
    }

    fn transport(&self) -> Result<Transport, String> {
        let net = self.network;
        let state = self.hydraulic;
        let p = &state.pressure_pa_abs;
        let mut eq = Balance::new(net.nodes.len());
        let mut energy = EnergyBalance::default();
        let mut enthalpies = Vec::new();
        for (i, node) in net.nodes.iter().enumerate() {
            enthalpies.push(self.h(
                p[&node.id],
                self.prior[&node.id],
                self.node_composition(&node.id),
            )?);
            let injection = state.net_injection_kg_s[&node.id];
            if injection > 0. {
                let t = self
                    .input
                    .injection_temperature_k
                    .get(&node.id)
                    .copied()
                    .or_else(|| net.gas_sources.get(&node.id)?.temperature_k)
                    .ok_or_else(|| {
                        format!(
                            "{}: positive external gas injection requires a temperature",
                            node.id
                        )
                    })?;
                let source = self
                    .gas
                    .quality_field
                    .and_then(|field| field.injections.get(&node.id))
                    .unwrap_or(self.gas.composition);
                let h = self.h(p[&node.id], t, source)?;
                let power = self
                    .input
                    .dynamic
                    .as_ref()
                    .and_then(|model| model.conditioners.get(&node.id))
                    .map(|device| {
                        device.power_w(
                            self.gas.eos,
                            source,
                            Pressure::from_pascals(p[&node.id]).map_err(|why| why.to_string())?,
                            h,
                            injection,
                        )
                    })
                    .transpose()?
                    .unwrap_or(0.0);
                eq.inject(i, injection, h + power / injection);
                energy.injection_w += injection * h;
                energy.conditioner_to_gas_w += power;
            }
        }
        let mut cells = BTreeMap::new();
        let mut outlets = BTreeMap::new();
        let mut undetermined_pipes = Vec::new();
        for element in &net.elements {
            let l = element.link();
            let flow = state.mass_flow_kg_s[&l.id];
            let (mut up, mut down) = (self.indices[l.from.as_str()], self.indices[l.to.as_str()]);
            if flow < 0. {
                std::mem::swap(&mut up, &mut down);
            }
            let h_in = enthalpies[up];
            let composition = self.node_composition(&net.nodes[up].id);
            let inlet = self.prior[&net.nodes[up].id];
            let p_out = p[&net.nodes[down].id];
            let mut rate = flow.abs();
            let (gain, h_out, field) = if matches!(element, Element::Pipe { .. }) {
                let (out, means, gain) = self.pipe(element, flow, up, down, &mut energy)?;
                if flow == 0. && gain == 1. {
                    undetermined_pipes.push(l.id.clone());
                } else {
                    outlets.insert(l.id.clone(), out);
                }
                (gain, self.h(p_out, out, composition)?, means)
            } else if let Some(station) = state.compressor_stations.get(&l.id) {
                if flow >= 0. {
                    rate = station.m_out_kg_s;
                }
                if station.fuel_kg_s > 0. {
                    let fuel = station
                        .fuel_node_id
                        .as_ref()
                        .map_or(up, |id| self.indices[id.as_str()]);
                    energy.fuel_enthalpy_w += station.fuel_kg_s * enthalpies[fuel];
                }
                let h_out = if let Some(t) = station.discharge_temperature_k {
                    self.h(
                        p_out,
                        Temperature::from_kelvin(t).map_err(|e| e.to_string())?,
                        composition,
                    )?
                } else {
                    h_in
                };
                energy.station_to_gas_w += rate * (h_out - h_in);
                (1., h_out, vec![inlet])
            } else {
                // Adiabatic throttles, open valves and hydraulic contractions transport h.
                (1., h_in, vec![inlet])
            };
            cells.insert(l.id.clone(), field);
            eq.transfer(up, down, rate, gain, h_out - gain * h_in);
        }
        let (mixed, isolated) = eq.solve(&enthalpies)?;
        let mut nodes = BTreeMap::new();
        for (i, node) in net.nodes.iter().enumerate() {
            let pressure = Pressure::from_pascals(p[&node.id]).map_err(|e| e.to_string())?;
            let t = temperature_at_enthalpy(
                self.gas.eos,
                self.node_composition(&node.id),
                pressure,
                mixed[i],
                self.prior[&node.id],
            )?;
            nodes.insert(node.id.clone(), t);
            let withdrawal = (-state.net_injection_kg_s[&node.id]).max(0.);
            energy.withdrawal_w += withdrawal * mixed[i];
        }
        energy.residual_w = energy.injection_w - energy.withdrawal_w + energy.ground_to_gas_w
            - energy.elevation_gain_w
            + energy.station_to_gas_w
            + energy.conditioner_to_gas_w
            - energy.fuel_enthalpy_w;
        Ok(Transport {
            nodes,
            cells,
            outlets,
            undetermined_pipes,
            undetermined: isolated
                .into_iter()
                .map(|i| net.nodes[i].id.clone())
                .collect(),
            energy,
        })
    }
}

pub(super) fn solve(
    net: &Network,
    gas: &SteadyConfig<'_>,
    input: &ThermalInput,
    hydraulic: &SteadyResult,
    prior: &BTreeMap<String, Temperature>,
) -> Result<Transport, String> {
    let field = Field {
        network: net,
        gas,
        input,
        hydraulic,
        prior,
        indices: net
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect(),
    };
    field.transport()
}
