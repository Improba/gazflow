//! Enthalpy transport coupled to the pressure and flow solvers.

pub mod enthalpy;
pub(crate) mod mixing;
pub mod multilayer;
pub(crate) mod parcel;
pub mod pipe;
pub mod radial;

use crate::{
    network::{Element, Network},
    result::{ModelStamp, Solution, SolveError},
    steady::{SteadyConfig, SteadyResult, WarmStart},
    units::Temperature,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThermalInput {
    pub ground_temperature_k: Option<Temperature>,
    #[serde(default)]
    pub pipe_ground_temperature_k: BTreeMap<String, Temperature>,
    /// Applied when a pipe has no individual value.
    pub default_heat_transfer_w_m2_k: Option<f64>,
    #[serde(default)]
    pub pipe_heat_transfer_w_m2_k: BTreeMap<String, f64>,
    #[serde(default)]
    pub injection_temperature_k: BTreeMap<String, Temperature>,
    /// Per-pipe wall and soil memory and optional conditioning of incoming gas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<radial::DynamicThermalInput>,
    pub max_iterations: u32,
    pub damping: f64,
    pub temperature_tolerance_k: f64,
    pub pressure_tolerance_pa: f64,
}

impl ThermalInput {
    pub(crate) fn pipe_exchange(
        &self,
        id: &str,
        imported_u: Option<f64>,
        diameter_m: f64,
        adiabatic_reference: Temperature,
    ) -> Result<(f64, Temperature), String> {
        if let Some(input) = self.dynamic.as_ref().and_then(|model| model.multilayer.get(id)) {
            let model = input.build_for_pipe(diameter_m).map_err(|why| format!("{id}: {why}"))?;
            return Ok((
                1.0 / (std::f64::consts::PI * diameter_m * model.resistance_m_k_w()),
                self.far_field_temperature(id)?,
            ));
        }
        if let Some(radial) = self.dynamic.as_ref().and_then(|model| model.pipes.get(id)) {
            let geometry = radial
                .geometry(diameter_m)
                .map_err(|why| format!("{id}: {why}"))?;
            return Ok((
                geometry.steady_u_w_m2_k(diameter_m),
                self.far_field_temperature(id)?,
            ));
        }
        let transfer = self
            .pipe_heat_transfer_w_m2_k
            .get(id)
            .copied()
            .or(imported_u)
            .or(self.default_heat_transfer_w_m2_k)
            .ok_or_else(|| format!("{id}: missing heat-transfer coefficient"))?;
        let ground = if transfer == 0.0 {
            adiabatic_reference
        } else {
            self.far_field_temperature(id)?
        };
        Ok((transfer, ground))
    }

    pub(crate) fn far_field_temperature(&self, id: &str) -> Result<Temperature, String> {
        self.pipe_ground_temperature_k
            .get(id)
            .copied()
            .or(self.ground_temperature_k)
            .ok_or_else(|| format!("{id}: missing ground temperature"))
    }

    pub(crate) fn check(&self, network: &Network) -> Result<(), String> {
        if self.max_iterations == 0
            || !self.damping.is_finite()
            || !(0.0 < self.damping && self.damping <= 1.0)
            || [self.temperature_tolerance_k, self.pressure_tolerance_pa]
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.)
        {
            return Err("invalid thermal iteration budget, damping or tolerance".into());
        }
        if self
            .pipe_heat_transfer_w_m2_k
            .values()
            .copied()
            .chain(self.default_heat_transfer_w_m2_k)
            .any(|v| !v.is_finite() || v < 0.)
        {
            return Err("heat transfer must be finite and nonnegative".into());
        }
        for id in self
            .pipe_heat_transfer_w_m2_k
            .keys()
            .chain(self.pipe_ground_temperature_k.keys())
        {
            if !network
                .elements
                .iter()
                .any(|e| matches!(e, Element::Pipe {link,..} if link.id == *id))
            {
                return Err(format!("unknown thermal pipe {id}"));
            }
        }
        if let Some(dynamic) = &self.dynamic {
            dynamic.check(network)?;
            for id in dynamic.pipes.keys().chain(dynamic.multilayer.keys()) {
                self.far_field_temperature(id)?;
            }
        }
        for id in self.injection_temperature_k.keys() {
            if !network.nodes.iter().any(|node| node.id == *id) {
                return Err(format!("unknown injection node {id}"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ThermalResult {
    pub input: ThermalInput,
    pub iterations: u32,
    pub max_temperature_update_k: f64,
    pub max_pressure_update_pa: f64,
    pub node_temperature_k: BTreeMap<String, Temperature>,
    /// Mean cell temperatures in the original pipe orientation. For other elements the single value is the inlet.
    pub cell_temperature_k: BTreeMap<String, Vec<Temperature>>,
    pub pipe_outlet_temperature_k: BTreeMap<String, Temperature>,
    pub unconstrained_nodes: Vec<String>,
    /// Stagnant adiabatic pipes have no stationary temperature constraint.
    pub unconstrained_pipes: Vec<String>,
    pub energy: EnergyBalance,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct EnergyBalance {
    pub injection_w: f64,
    pub withdrawal_w: f64,
    pub ground_to_gas_w: f64,
    pub elevation_gain_w: f64,
    pub station_to_gas_w: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub conditioner_to_gas_w: f64,
    pub fuel_enthalpy_w: f64,
    pub residual_w: f64,
}

pub(crate) fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

pub(crate) fn couple(
    network: &Network,
    config: &SteadyConfig<'_>,
    input: &ThermalInput,
    warm: Option<&WarmStart>,
    stamp: &ModelStamp,
    hydraulic: impl Fn(
        &SteadyConfig<'_>,
        Option<&WarmStart>,
    ) -> Result<Solution<SteadyResult>, SolveError>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let invalid = |reason| SolveError::IllPosed {
        reason,
        objects: vec![],
        model_stamp: Box::new(stamp.clone()),
    };
    input.check(network).map_err(invalid)?;
    let mut previous = hydraulic(config, warm)?;
    let mut nodes: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|n| (n.id.clone(), config.temperature))
        .collect();
    let mut cells: BTreeMap<String, Vec<Temperature>> = BTreeMap::new();
    for element in &network.elements {
        let id = &element.link().id;
        let count = previous.values().pipe_cells.get(id).map_or(1, Vec::len);
        cells.insert(id.clone(), vec![config.temperature; count]);
    }
    let damp = |old: Temperature, target: Temperature| {
        Temperature::from_kelvin(old.kelvin() + input.damping * (target.kelvin() - old.kelvin()))
            .expect("convex combination of finite positive temperatures")
    };
    for iterations in 1..=input.max_iterations {
        let transport =
            mixing::solve(network, config, input, previous.values(), &nodes).map_err(invalid)?;
        let mut dt = 0.0_f64;
        for (id, current) in &mut nodes {
            let target = transport.nodes[id];
            dt = dt.max((target.kelvin() - current.kelvin()).abs());
            *current = damp(*current, target);
        }
        for (id, current) in &mut cells {
            let target = &transport.cells[id];
            if current.len() != target.len() {
                return Err(invalid(format!(
                    "mesh changed during thermal iteration: {id}"
                )));
            }
            for (v, w) in current.iter_mut().zip(target) {
                dt = dt.max((w.kelvin() - v.kelvin()).abs());
                *v = damp(*v, *w);
            }
        }
        let mut inner = config.clone();
        inner.cell_temperature = Some(&cells);
        let guess = WarmStart::from(previous.values());
        let next = hydraulic(&inner, Some(&guess))?;
        let dp = next
            .values()
            .pressure_pa_abs
            .iter()
            .map(|(id, p)| (p - previous.values().pressure_pa_abs[id]).abs())
            .chain(
                next.values()
                    .pipe_internal_pressure_pa_abs
                    .iter()
                    .flat_map(|(id, ps)| {
                        ps.iter()
                            .zip(&previous.values().pipe_internal_pressure_pa_abs[id])
                            .map(|(a, b)| (a - b).abs())
                    }),
            )
            .fold(0., f64::max);
        if dp <= input.pressure_tolerance_pa && dt <= input.temperature_tolerance_k {
            let final_transport =
                mixing::solve(network, config, input, next.values(), &nodes).map_err(invalid)?;
            let final_delta = final_transport
                .nodes
                .iter()
                .map(|(id, v)| (nodes[id].kelvin() - v.kelvin()).abs())
                .chain(final_transport.cells.iter().flat_map(|(id, ts)| {
                    ts.iter()
                        .zip(&cells[id])
                        .map(|(a, b)| (a.kelvin() - b.kelvin()).abs())
                }))
                .fold(0., f64::max);
            if final_delta <= input.temperature_tolerance_k {
                let report = next.report().clone();
                let mut values = next.into_values();
                values.temperature_k = Some(final_transport.nodes.clone());
                values.thermal = Some(ThermalResult {
                    input: input.clone(),
                    iterations,
                    max_temperature_update_k: final_delta.max(dt),
                    max_pressure_update_pa: dp,
                    node_temperature_k: final_transport.nodes,
                    cell_temperature_k: cells,
                    pipe_outlet_temperature_k: final_transport.outlets,
                    unconstrained_nodes: final_transport.undetermined,
                    unconstrained_pipes: final_transport.undetermined_pipes,
                    energy: final_transport.energy,
                });
                return Solution::checked(values, stamp.clone(), report);
            }
        }
        if iterations == input.max_iterations {
            return Err(SolveError::NotConverged {
                reason: format!(
                    "thermal fixed point after {iterations} iterations: temperature update {dt} K, pressure update {dp} Pa"
                ),
                report: next.report().clone(),
                model_stamp: Box::new(stamp.clone()),
            });
        }
        previous = next;
    }
    unreachable!("positive iteration count validated")
}
