//! Thermal boundary data and discrete pressure work for parcel transport.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    elements::pipe::cross_section,
    network::{Element, Network},
    quality::transport::{
        PipeThermalCell, PipeThermalForcing, ThermalPhase, ThermalTransportBalance,
    },
    steady::{SteadyConfig, SteadyResult},
    thermal::{ThermalInput, radial::RadialTemperature},
    units::{Pressure, Temperature},
};

use super::{PipePointState, TransientState, quality::cell_stocks};

/// Temperatures and energy ledger over an accepted physical interval.
#[derive(Clone, Debug, Serialize)]
pub struct TransientThermalResult {
    pub node_temperature_k: BTreeMap<String, Temperature>,
    pub cell_temperature_k: BTreeMap<String, Vec<Temperature>>,
    pub balance: ThermalTransportBalance,
    /// Change of the Eulerian integral of pressure over the pipe volumes.
    pub pressure_integral_change_j: f64,
    pub internal_energy_residual_j: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub radial_temperature_k: BTreeMap<String, Vec<RadialTemperature>>,
    /// Defect of the combined gas, wall and soil budget.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coupled_internal_energy_residual_j: Option<f64>,
}

impl TransientThermalResult {
    pub(super) fn prepend(&mut self, earlier: Self) {
        let mut balance = earlier.balance;
        balance.accumulate(std::mem::take(&mut self.balance));
        self.balance = balance;
        self.pressure_integral_change_j += earlier.pressure_integral_change_j;
        self.internal_energy_residual_j = self
            .balance
            .internal_energy_residual_j(self.pressure_integral_change_j);
        self.coupled_internal_energy_residual_j = self
            .balance
            .radial
            .as_ref()
            .map(|radial| self.internal_energy_residual_j + radial.residual_j());
    }
}

pub(super) fn station_temperatures(
    hydraulics: &SteadyResult,
) -> Result<BTreeMap<String, Temperature>, String> {
    hydraulics
        .compressor_stations
        .iter()
        .filter_map(|(id, station)| {
            station.discharge_temperature_k.map(|t| {
                Temperature::from_kelvin(t)
                    .map(|temperature| (id.clone(), temperature))
                    .map_err(|why| format!("{id}: invalid discharge temperature: {why}"))
            })
        })
        .collect()
}

pub(super) fn elevations(network: &Network) -> BTreeMap<&str, f64> {
    network
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.elevation_m))
        .collect()
}

pub(super) fn cell_elevation(start: f64, end: f64, index: usize, count: usize) -> f64 {
    start + (end - start) * (index as f64 + 0.5) / count as f64
}

pub(super) fn mean_pressure(pair: &[PipePointState]) -> f64 {
    0.5 * (pair[0].pressure_pa_abs + pair[1].pressure_pa_abs)
}

pub(super) fn phase<'a>(
    network: &Network,
    config: &'a SteadyConfig<'_>,
    hydraulic: &TransientState,
    station_discharge_temperature_k: &BTreeMap<String, Temperature>,
    injection_temperature_k: &BTreeMap<String, Temperature>,
    pressure_rates: &BTreeMap<String, Vec<f64>>,
    merge_temperature_tolerance_k: f64,
) -> Result<ThermalPhase<'a>, String> {
    let thermal = config.thermal.expect("active thermal input");
    let node_pressure_pa_abs = hydraulic
        .pressure_pa_abs
        .iter()
        .map(|(id, &p)| {
            Pressure::from_pascals(p)
                .map(|pressure| (id.clone(), pressure))
                .map_err(|why| format!("{id}: {why}"))
        })
        .collect::<Result<_, _>>()?;
    let pipes = network
        .elements
        .iter()
        .filter_map(|element| {
            let Element::Pipe {
                link,
                length_m,
                diameter_m,
                heat_transfer_w_m2_k,
                ..
            } = element
            else {
                return None;
            };
            let build = || {
                let id = &link.id;
                let (transfer, ground) = thermal.pipe_exchange(
                    id,
                    *heat_transfer_w_m2_k,
                    diameter_m.metres(),
                    config.temperature,
                )?;
                let masses = cell_stocks(hydraulic, element)?;
                let points = &hydraulic.pipes[id];
                let cells = points
                    .windows(2)
                    .zip(masses)
                    .zip(&pressure_rates[id])
                    .map(|((pair, mass_kg), &pressure_rate_pa_s)| {
                        let pressure_pa_abs = Pressure::from_pascals(mean_pressure(pair))
                            .map_err(|why| format!("{id}: {why}"))?;
                        Ok(PipeThermalCell {
                            mass_kg,
                            pressure_pa_abs,
                            pressure_rate_pa_s,
                        })
                    })
                    .collect::<Result<_, String>>()?;
                Ok((
                    id.clone(),
                    PipeThermalForcing {
                        length_m: length_m.metres(),
                        diameter_m: diameter_m.metres(),
                        transfer_w_m2_k: transfer,
                        ground,
                        cells,
                    },
                ))
            };
            Some(build())
        })
        .collect::<Result<_, String>>()?;
    Ok(ThermalPhase {
        eos: config.eos,
        node_pressure_pa_abs,
        injection_temperature_k: injection_temperature_k.clone(),
        station_discharge_temperature_k: station_discharge_temperature_k.clone(),
        pipes,
        merge_temperature_tolerance_k,
    })
}

pub(super) fn initial_radial(
    network: &Network,
    thermal: &ThermalInput,
    state: &TransientState,
    temperature: impl Fn(&str, usize) -> Temperature,
) -> Result<BTreeMap<String, Vec<RadialTemperature>>, String> {
    let Some(dynamic) = &thermal.dynamic else {
        return Ok(BTreeMap::new());
    };
    network
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Pipe {
                link, diameter_m, ..
            } => {
                let id = &link.id;
                let radial = dynamic.pipes.get(id)?;
                Some(thermal.far_field_temperature(id).and_then(|far| {
                    let cells = (0..state.pipes[id].len() - 1)
                        .map(|index| {
                            radial
                                .initial(diameter_m.metres(), temperature(id, index), far)
                                .map_err(|why| format!("{id}: {why}"))
                        })
                        .collect::<Result<_, _>>()?;
                    Ok((id.clone(), cells))
                }))
            }
            _ => None,
        })
        .collect()
}

pub(super) struct PressureWork {
    pub rates_pa_s: BTreeMap<String, Vec<f64>>,
    pub integral_change_j: f64,
}

pub(super) fn pressure_work(
    network: &Network,
    old: &TransientState,
    new: &TransientState,
    seconds: f64,
) -> Result<PressureWork, String> {
    let mut total = 0.0;
    let mut field = BTreeMap::new();
    for element in &network.elements {
        let Element::Pipe {
            link,
            length_m,
            diameter_m,
            ..
        } = element
        else {
            continue;
        };
        let points = &new.pipes[&link.id];
        let volume =
            cross_section(diameter_m.metres()) * (length_m.metres() / (points.len() - 1) as f64);
        let mut rates = Vec::with_capacity(points.len() - 1);
        for (now, before) in points.windows(2).zip(old.pipes[&link.id].windows(2)) {
            let dp = 0.5
                * ((now[0].pressure_pa_abs - before[0].pressure_pa_abs)
                    + (now[1].pressure_pa_abs - before[1].pressure_pa_abs));
            total += volume * dp;
            let rate = dp / seconds;
            if !rate.is_finite() {
                return Err(format!("{}: nonfinite Eulerian pressure rate", link.id));
            }
            rates.push(rate);
        }
        field.insert(link.id.clone(), rates);
    }
    if !total.is_finite() {
        return Err("nonfinite pressure integral over pipe volume".into());
    }
    Ok(PressureWork {
        rates_pa_s: field,
        integral_change_j: total,
    })
}
