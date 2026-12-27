//! Radial heat storage of a pipe wall and one annulus of soil per hydraulic cell.
use std::{collections::BTreeMap, f64::consts::PI};

use serde::{Deserialize, Serialize};

use crate::{
    gas::{composition::Composition, eos::Eos},
    network::{Element, Network},
    result::Fingerprint,
    units::{Pressure, Temperature},
};

use super::{enthalpy::caloric_state, multilayer};

/// Opt-in heat storage on selected pipes and controlled external gas injection.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DynamicThermalInput {
    #[serde(default)]
    pub pipes: BTreeMap<String, RadialPipeInput>,
    /// Rust-only opt-in. The study JSON contract still rejects this input key.
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    pub multilayer: BTreeMap<String, multilayer::Input>,
    /// Optional Rust-only source integrator for the multilayer pipes. Omission
    /// retains one backward Euler solve per transport half-interval.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub multilayer_time: Option<multilayer::TimeIntegration>,
    #[serde(default)]
    pub conditioners: BTreeMap<String, InjectionConditioner>,
}

impl DynamicThermalInput {
    pub(crate) fn check_multilayer_time(&self) -> Result<(), String> {
        if let Some(time) = self.multilayer_time {
            if self.multilayer.is_empty() {
                return Err("multilayer time integration requires a multilayer pipe".into());
            }
            time.check()?;
        }
        Ok(())
    }

    pub(crate) fn check(&self, network: &Network) -> Result<(), String> {
        self.check_multilayer_time()?;
        let diameter = |id: &str| {
            network
                .elements
                .iter()
                .find_map(|element| match element {
                    Element::Pipe {
                        link, diameter_m, ..
                    } if link.id == id => Some(diameter_m.metres()),
                    _ => None,
                })
                .ok_or_else(|| format!("unknown radial thermal pipe {id}"))
        };
        for (id, model) in &self.pipes {
            model
                .geometry(diameter(id)?)
                .map_err(|why| format!("{id}: {why}"))?;
        }
        for (id, input) in &self.multilayer {
            if self.pipes.contains_key(id) {
                return Err(format!("{id}: select only one radial thermal model"));
            }
            input.build_for_pipe(diameter(id)?).map_err(|why| format!("{id}: {why}"))?;
        }
        for (id, device) in &self.conditioners {
            if !network.nodes.iter().any(|node| node.id == *id) {
                return Err(format!("unknown thermal conditioner node {id}"));
            }
            device.check().map_err(|why| format!("{id}: {why}"))?;
        }
        Ok(())
    }

    pub(crate) fn pipe_fingerprint(&self) -> Result<Fingerprint, String> {
        serde_json::to_vec(&self.pipes)
            .map(|bytes| Fingerprint::from_bytes(&bytes))
            .map_err(|why| why.to_string())
    }
}

/// SI material properties and radial geometry. Initial temperatures, if omitted,
/// come from steady radial conduction at the initial gas and far-field temperatures.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadialPipeInput {
    pub wall_thickness_m: f64,
    pub wall_conductivity_w_m_k: f64,
    pub wall_volumetric_capacity_j_m3_k: f64,
    pub soil_outer_radius_m: f64,
    pub soil_conductivity_w_m_k: f64,
    pub soil_volumetric_capacity_j_m3_k: f64,
    pub gas_film_w_m2_k: f64,
    pub initial_wall_temperature_k: Option<Temperature>,
    pub initial_soil_temperature_k: Option<Temperature>,
}

/// Lump temperatures at fixed position in the stored orientation of a pipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadialTemperature {
    pub wall_k: Temperature,
    pub soil_k: Temperature,
}

/// Thermostatic conditioning of incoming external gas, before nodal mixing.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InjectionConditioner {
    pub target_temperature_k: Temperature,
    pub max_heating_w: f64,
    pub max_cooling_w: f64,
}

impl InjectionConditioner {
    pub(crate) fn check(&self) -> Result<(), String> {
        if [self.max_heating_w, self.max_cooling_w]
            .into_iter()
            .any(|v| !v.is_finite() || v < 0.0)
        {
            return Err("conditioner power limits must be finite and nonnegative".into());
        }
        Ok(())
    }

    pub(crate) fn power_w(
        &self,
        eos: &dyn Eos,
        mixture: &Composition,
        pressure: Pressure,
        initial_h_j_kg: f64,
        injection_kg_s: f64,
    ) -> Result<f64, String> {
        self.check()?;
        let (target, _) = caloric_state(eos, mixture, pressure, self.target_temperature_k)?;
        let power = injection_kg_s * (target - initial_h_j_kg);
        if !power.is_finite() {
            return Err("nonfinite injection conditioning power".into());
        }
        Ok(power.clamp(-self.max_cooling_w, self.max_heating_w))
    }
}

/// Material capacities and resistances per unit pipe length.
#[derive(Clone, Copy)]
pub(crate) struct RadialGeometry {
    wall_capacity_j_m_k: f64,
    soil_capacity_j_m_k: f64,
    r_gas_wall_m_k_w: f64,
    r_wall_soil_m_k_w: f64,
    r_soil_far_m_k_w: f64,
}

impl RadialGeometry {
    /// Gas-wall conductance per unit inner surface, film and inner half of the wall in
    /// series, as in the transport of the parcels: `1/(π D R_gaz-paroi)`.
    pub(crate) fn gas_wall_transfer_w_m2_k(&self, diameter_m: f64) -> f64 {
        1.0 / (PI * diameter_m * self.r_gas_wall_m_k_w)
    }
}

impl RadialPipeInput {
    pub(crate) fn geometry(&self, diameter_m: f64) -> Result<RadialGeometry, String> {
        let ri = diameter_m / 2.0;
        let ro = ri + self.wall_thickness_m;
        let rf = self.soil_outer_radius_m;
        if !([
            ri,
            ro,
            rf,
            self.wall_thickness_m,
            self.wall_conductivity_w_m_k,
            self.wall_volumetric_capacity_j_m3_k,
            self.soil_conductivity_w_m_k,
            self.soil_volumetric_capacity_j_m3_k,
            self.gas_film_w_m2_k,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0)
            && ri < ro
            && ro < rf)
        {
            return Err("invalid radial geometry or material properties".into());
        }
        let rw = (ri * ro).sqrt();
        let rs = (ro * rf).sqrt();
        let resistance = |a: f64, b: f64, conductivity| (b / a).ln() / (2.0 * PI * conductivity);
        let value = RadialGeometry {
            wall_capacity_j_m_k: self.wall_volumetric_capacity_j_m3_k * PI * (ro - ri) * (ro + ri),
            soil_capacity_j_m_k: self.soil_volumetric_capacity_j_m3_k * PI * (rf - ro) * (rf + ro),
            r_gas_wall_m_k_w: 1.0 / (2.0 * PI * ri * self.gas_film_w_m2_k)
                + resistance(ri, rw, self.wall_conductivity_w_m_k),
            r_wall_soil_m_k_w: resistance(rw, ro, self.wall_conductivity_w_m_k)
                + resistance(ro, rs, self.soil_conductivity_w_m_k),
            r_soil_far_m_k_w: resistance(rs, rf, self.soil_conductivity_w_m_k),
        };
        if ![
            value.wall_capacity_j_m_k,
            value.soil_capacity_j_m_k,
            value.r_gas_wall_m_k_w,
            value.r_wall_soil_m_k_w,
            value.r_soil_far_m_k_w,
            value.total_resistance(),
        ]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0 && v.recip().is_finite())
        {
            return Err("radial resistance or capacity outside numeric range".into());
        }
        Ok(value)
    }

    pub(crate) fn initial(
        &self,
        diameter_m: f64,
        gas: Temperature,
        far: Temperature,
    ) -> Result<RadialTemperature, String> {
        let geometry = self.geometry(diameter_m)?;
        let gap = far.kelvin() - gas.kelvin();
        let layer = |position: f64| {
            Temperature::from_kelvin(gas.kelvin() + gap * position / geometry.total_resistance())
                .map_err(|why| why.to_string())
        };
        Ok(RadialTemperature {
            wall_k: self
                .initial_wall_temperature_k
                .map_or_else(|| layer(geometry.r_gas_wall_m_k_w), Ok)?,
            soil_k: self.initial_soil_temperature_k.map_or_else(
                || layer(geometry.r_gas_wall_m_k_w + geometry.r_wall_soil_m_k_w),
                Ok,
            )?,
        })
    }
}

impl RadialGeometry {
    fn total_resistance(self) -> f64 {
        self.r_gas_wall_m_k_w + self.r_wall_soil_m_k_w + self.r_soil_far_m_k_w
    }

    pub(crate) fn steady_u_w_m2_k(self, diameter_m: f64) -> f64 {
        1.0 / (PI * diameter_m * self.total_resistance())
    }

    pub(crate) fn cell(self, length_m: f64) -> Result<RadialCell, String> {
        let value = RadialCell {
            wall_capacity_j_k: self.wall_capacity_j_m_k * length_m,
            soil_capacity_j_k: self.soil_capacity_j_m_k * length_m,
            gas_wall_w_k: length_m / self.r_gas_wall_m_k_w,
            wall_soil_w_k: length_m / self.r_wall_soil_m_k_w,
            soil_far_w_k: length_m / self.r_soil_far_m_k_w,
        };
        if ![
            value.wall_capacity_j_k,
            value.soil_capacity_j_k,
            value.gas_wall_w_k,
            value.wall_soil_w_k,
            value.soil_far_w_k,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0 && v.recip().is_finite())
        {
            return Err("radial cell capacity or conductance outside numeric range".into());
        }
        Ok(value)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RadialCell {
    wall_capacity_j_k: f64,
    soil_capacity_j_k: f64,
    gas_wall_w_k: f64,
    wall_soil_w_k: f64,
    soil_far_w_k: f64,
}

/// Integrated solid and exterior energy terms. The two solid stocks use 273.15 K
/// as their datum. The signs in transfers follow the names of the fields.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadialBalance {
    pub initial_wall_j: f64,
    pub final_wall_j: f64,
    pub initial_soil_j: f64,
    pub final_soil_j: f64,
    pub wall_to_gas_j: f64,
    pub wall_to_soil_j: f64,
    pub far_field_to_soil_j: f64,
}

impl RadialBalance {
    pub fn wall_residual_j(&self) -> f64 {
        (self.final_wall_j - self.initial_wall_j) + self.wall_to_gas_j + self.wall_to_soil_j
    }

    pub fn soil_residual_j(&self) -> f64 {
        (self.final_soil_j - self.initial_soil_j) - self.wall_to_soil_j - self.far_field_to_soil_j
    }

    pub fn residual_j(&self) -> f64 {
        self.wall_residual_j() + self.soil_residual_j()
    }

    pub(crate) fn accumulate(&mut self, next: Self) {
        self.final_wall_j = next.final_wall_j;
        self.final_soil_j = next.final_soil_j;
        self.wall_to_gas_j += next.wall_to_gas_j;
        self.wall_to_soil_j += next.wall_to_soil_j;
        self.far_field_to_soil_j += next.far_field_to_soil_j;
    }
}

fn exchanged_j(delta_k: f64, conductance_w_k: f64, reciprocal_capacity: f64, seconds: f64) -> f64 {
    let fraction = -(-seconds * conductance_w_k * reciprocal_capacity).exp_m1();
    delta_k * (fraction / reciprocal_capacity)
}

/// Intersection on the mass coordinate, as a fraction of the wall cell.
pub(crate) struct GasContact {
    pub parcel: usize,
    pub wall: usize,
    pub fraction: f64,
}

// For X ~ Poisson(x), return Pr(X > k) in increasing order of k. Sum
// backwards to avoid subtracting the CDF from one for weak exchanges.
// x <= 16 by subdivision, so the first neglected term beyond 96 terms
// is smaller than 1e-40. Stop earlier when the tail is negligible.
fn poisson_tails(x: f64) -> Vec<f64> {
    let mut tails = Vec::new();
    let mut probability = (-x).exp();
    for k in 1..=96 {
        probability *= x / f64::from(k);
        tails.push(probability);
        if f64::from(k) > x && probability < 1e-18 {
            break;
        }
    }
    let mut sum = 0.0;
    for term in tails.iter_mut().rev() {
        sum += *term;
        *term = sum;
    }
    tails
}

impl RadialCell {
    pub(crate) fn stock_j(self, temperature: &RadialTemperature) -> [f64; 2] {
        [
            self.wall_capacity_j_k * (temperature.wall_k.kelvin() - 273.15),
            self.soil_capacity_j_k * (temperature.soil_k.kelvin() - 273.15),
        ]
    }

    pub(crate) fn solid_step(
        self,
        state: &mut RadialTemperature,
        far: Temperature,
        seconds: f64,
        balance: &mut RadialBalance,
    ) -> Result<(), String> {
        let soil_inverse = self.soil_capacity_j_k.recip();
        let wall_inverse = self.wall_capacity_j_k.recip();
        let wall = state.wall_k.kelvin();
        let soil = state.soil_k.kelvin();
        let far_gap = far.kelvin() - soil;
        let far_exchange = |gap| exchanged_j(gap, self.soil_far_w_k, soil_inverse, 0.5 * seconds);
        let before = far_exchange(far_gap);
        let wall_to_soil = exchanged_j(
            (wall - soil) - before * soil_inverse,
            self.wall_soil_w_k,
            wall_inverse + soil_inverse,
            seconds,
        );
        let into_soil = before + wall_to_soil;
        let after = far_exchange(far_gap - into_soil * soil_inverse);
        // Accumulate energy before rounding increments to absolute temperature.
        state.wall_k = Temperature::from_kelvin(wall - wall_to_soil * wall_inverse)
            .map_err(|why| why.to_string())?;
        state.soil_k = Temperature::from_kelvin(soil + (into_soil + after) * soil_inverse)
            .map_err(|why| why.to_string())?;
        balance.wall_to_soil_j += wall_to_soil;
        balance.far_field_to_soil_j += before + after;
        Ok(())
    }

    /// Simultaneous wall contacts at frozen gas capacities. The returned heat
    /// is credited to each parcel's enthalpy by the transport operator.
    pub(crate) fn gas_contacts(
        self,
        walls: &mut [RadialTemperature],
        gas: &[(Temperature, f64)],
        contacts: &[GasContact],
        seconds: f64,
    ) -> Result<Vec<f64>, String> {
        // Preserve the analytic two-capacity solution on aligned meshes.
        if gas.len() == walls.len()
            && gas.len() == contacts.len()
            && contacts
                .iter()
                .enumerate()
                .all(|(i, c)| c.parcel == i && c.wall == i)
        {
            return contacts
                .iter()
                .map(|c| {
                    let (t, capacity) = gas[c.parcel];
                    self.gas_step(&mut walls[c.wall], t, capacity, c.fraction, seconds)
                })
                .collect();
        }

        // Index the sparse bipartite graph by gas parcels, then wall cells.
        let mut initial = Vec::with_capacity(gas.len() + walls.len());
        let mut inverse = Vec::with_capacity(initial.capacity());
        for &(temperature, capacity) in gas {
            if !(capacity.is_finite() && capacity > 0.0 && capacity.recip().is_finite()) {
                return Err("gas heat capacity outside numeric range".into());
            }
            initial.push(temperature.kelvin());
            inverse.push(capacity.recip());
        }
        for state in walls.iter() {
            initial.push(state.wall_k.kelvin());
            inverse.push(self.wall_capacity_j_k.recip());
        }
        let mut increment = vec![0.0; initial.len()];
        for c in contacts {
            let conductance = self.gas_wall_w_k * c.fraction;
            increment[c.parcel] += conductance;
            increment[gas.len() + c.wall] += conductance;
        }
        let rate = increment
            .iter()
            .zip(&inverse)
            .map(|(g, inv)| g * inv)
            .fold(0.0_f64, f64::max);
        let x = seconds * rate;
        let slices = (x / 16.0).ceil().max(1.0);
        if !(rate.is_finite() && rate > 0.0 && x.is_finite() && slices <= 1024.0) {
            return Err("gas-wall exchange outside numerical range, reduce the time step".into());
        }
        let tails = poisson_tails(x / slices);
        let mut heat = vec![0.0; initial.len()];
        let mut temperature = initial.clone();
        for _ in 0..slices as usize {
            // Uniformization of dT/dt = A T. P = I + A/rate has nonnegative
            // rows of sum one. The Poisson average of P^k T is exp(A dt) T.
            // Sum its successive increments in joules, counting each contact
            // once with opposite signs. Never recover heat by subtracting
            // nearly equal absolute temperatures.
            for &weight in &tails {
                increment.fill(0.0);
                for c in contacts {
                    let wall = gas.len() + c.wall;
                    let delta = temperature[wall] - temperature[c.parcel];
                    let transfer = (self.gas_wall_w_k * c.fraction / rate) * delta;
                    increment[c.parcel] += transfer;
                    increment[wall] -= transfer;
                }
                for i in 0..temperature.len() {
                    temperature[i] += increment[i] * inverse[i];
                    heat[i] += weight * increment[i];
                }
            }
            for i in 0..temperature.len() {
                temperature[i] = initial[i] + heat[i] * inverse[i];
            }
        }
        for (wall, &kelvin) in walls.iter_mut().zip(&temperature[gas.len()..]) {
            wall.wall_k = Temperature::from_kelvin(kelvin).map_err(|why| why.to_string())?;
        }
        heat.truncate(gas.len());
        Ok(heat)
    }

    fn gas_step(
        self,
        state: &mut RadialTemperature,
        gas: Temperature,
        gas_capacity_j_k: f64,
        overlap: f64,
        seconds: f64,
    ) -> Result<f64, String> {
        if !gas_capacity_j_k.is_finite()
            || gas_capacity_j_k <= 0.0
            || !gas_capacity_j_k.recip().is_finite()
        {
            return Err("gas heat capacity outside numeric range".into());
        }
        let wall_inverse = self.wall_capacity_j_k.recip();
        let heat = exchanged_j(
            state.wall_k.kelvin() - gas.kelvin(),
            self.gas_wall_w_k * overlap,
            wall_inverse + gas_capacity_j_k.recip(),
            seconds,
        );
        state.wall_k = Temperature::from_kelvin(state.wall_k.kelvin() - heat * wall_inverse)
            .map_err(|why| why.to_string())?;
        Ok(heat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_pair_has_the_exact_relaxation_including_a_large_step() {
        let cell = RadialCell {
            wall_capacity_j_k: 4000.0,
            soil_capacity_j_k: 1.0,
            gas_wall_w_k: 1.0,
            wall_soil_w_k: 1.0,
            soil_far_w_k: 1.0,
        };
        let initial = Temperature::from_kelvin(310.0).unwrap();
        let cold = Temperature::from_kelvin(290.0).unwrap();
        let gas_capacity = 1200.0;
        for duration in [1200.0, 100_000.0] {
            let mut radial = RadialTemperature {
                wall_k: cold,
                soil_k: cold,
            };
            let q = cell
                .gas_step(&mut radial, initial, gas_capacity, 1.0, duration)
                .unwrap();
            let gas = initial.kelvin() + q / gas_capacity;
            let equilibrium = (4000.0 * 290.0 + gas_capacity * 310.0) / (4000.0 + gas_capacity);
            let analytical = equilibrium
                + (310.0 - equilibrium) * (-duration * (1.0 / 4000.0 + 1.0 / gas_capacity)).exp();
            assert!((gas - analytical).abs() < 1e-12);
            assert!((q + 4000.0 * (radial.wall_k.kelvin() - 290.0)).abs() < 2e-10);
        }
    }
    #[test]
    fn limiting_reservoir_matches_the_r07_relaxation() {
        let c = RadialCell {
            wall_capacity_j_k: 1e16,
            soil_capacity_j_k: 1.0,
            gas_wall_w_k: 1.0,
            wall_soil_w_k: 1.0,
            soil_far_w_k: 1.0,
        };
        let temperature = |kelvin| Temperature::from_kelvin(kelvin).unwrap();
        let mut radial = RadialTemperature {
            wall_k: temperature(290.0),
            soil_k: temperature(290.0),
        };
        let heat = c
            .gas_step(&mut radial, temperature(310.0), 1200.0, 1.0, 1200.0)
            .unwrap();
        assert!((310.0 + heat / 1200.0 - 297.357_588_823_428_85).abs() < 1e-10);
    }

    #[test]
    fn shared_contacts_follow_the_four_modes_of_a_five_capacity_chain() {
        // Gas, wall, gas, wall, gas. Four equal 1 W/K contacts and five
        // capacities of 100 J/K give the path Laplacian with insulated ends.
        let cell = RadialCell {
            wall_capacity_j_k: 100.0,
            soil_capacity_j_k: 1.0,
            gas_wall_w_k: 2.0,
            wall_soil_w_k: 1.0,
            soil_far_w_k: 1.0,
        };
        let contacts = [(0, 0), (1, 0), (1, 1), (2, 1)].map(|(parcel, wall)| GasContact {
            parcel,
            wall,
            fraction: 0.5,
        });
        let solution = |node: usize, time: f64| {
            let mut value = 300.0;
            for (k, amplitude) in [6.0, -3.0, 2.0, 1.0].into_iter().enumerate() {
                let angle = (k + 1) as f64 * PI / 5.0;
                let decay = 2.0 * (1.0 - angle.cos()) / 100.0;
                value += amplitude * ((node as f64 + 0.5) * angle).cos() * (-decay * time).exp();
            }
            value
        };
        let initial = |node| Temperature::from_kelvin(solution(node, 0.0)).unwrap();
        let gas = [0, 2, 4].map(|i| (initial(i), 100.0));
        let walls = [1, 3].map(|i| RadialTemperature {
            wall_k: initial(i),
            soil_k: initial(i),
        });
        for seconds in [1e-6, 25.0, 150.0, 1000.0] {
            let mut state = walls.clone();
            let heat = cell
                .gas_contacts(&mut state, &gas, &contacts, seconds)
                .unwrap();
            let mut residual = heat.iter().sum::<f64>();
            for (i, q) in heat.iter().enumerate() {
                let expected = solution(2 * i, seconds);
                assert!((gas[i].0.kelvin() + q / 100.0 - expected).abs() < 1e-11);
            }
            for (i, wall) in state.iter().enumerate() {
                let expected = solution(2 * i + 1, seconds);
                assert!((wall.wall_k.kelvin() - expected).abs() < 1e-11);
                residual += 100.0 * (wall.wall_k.kelvin() - walls[i].wall_k.kelvin());
            }
            assert!(residual.abs() < 1e-9);
        }
        let mut state = walls.clone();
        let error = cell
            .gas_contacts(&mut state, &gas, &contacts, 1e6)
            .unwrap_err();
        assert!(error.contains("reduce the time step"));
        assert_eq!(state, walls);
    }

    #[test]
    fn thermostat_limits_both_signs_of_power() {
        use crate::gas::{composition::Component, eos::IdealGas};
        let eos = IdealGas::new(2200.0).unwrap();
        let methane = Composition::pure(Component::Methane);
        let pressure = Pressure::from_pascals(3e6).unwrap();
        let temp = |kelvin| Temperature::from_kelvin(kelvin).unwrap();
        let conditioning = InjectionConditioner {
            target_temperature_k: temp(300.0),
            max_heating_w: 80.0,
            max_cooling_w: 90.0,
        };
        for (inlet_k, rate, expected_w) in [
            (290.0, 1.0, 80.0),
            (310.0, 1.0, -90.0),
            (290.0, 0.001, 22.0),
        ] {
            let (h, _) = caloric_state(&eos, &methane, pressure, temp(inlet_k)).unwrap();
            assert!(
                (conditioning
                    .power_w(&eos, &methane, pressure, h, rate)
                    .unwrap()
                    - expected_w)
                    .abs()
                    < 1e-10
            );
        }
    }
}
