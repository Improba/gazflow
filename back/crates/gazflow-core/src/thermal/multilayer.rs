//! Optional cylindrical conduction per metre of pipe, independent of the historical
//! two-temperature network model. The caller owns the time grid and boundary history.

use std::{f64::consts::TAU, fmt};

use serde::{Deserialize, Deserializer, Serialize, de};
use thiserror::Error;

use crate::{result::Fingerprint, units::Temperature};

mod contacts;
mod time;
pub use contacts::Balance;
pub use time::TimeIntegration;

/// Maximum number of solid cells, summed over all materials, including on restart.
pub const MAX_CELLS: usize = 512;

/// Homogeneous annulus. Its inner radius is the previous material's outer radius.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annulus {
    pub outer_radius_m: f64,
    pub conductivity_w_m_k: f64,
    pub volumetric_capacity_j_m3_k: f64,
    pub cells: usize,
}

/// Material and mesh data. Each contact resistance is referred to its own interface area.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub inner_radius_m: f64,
    pub gas_film_w_m2_k: f64,
    pub wall: Annulus,
    pub wall_coating_contact_m2_k_w: f64,
    pub coating: Annulus,
    pub coating_soil_contact_m2_k_w: f64,
    pub soil: Annulus,
}

/// The prescribed gas is a thermostat. A finite, well-mixed charge instead exchanges
/// heat with the wall at constant heat capacity and without other energy sources.
#[derive(Clone, Copy, Debug)]
pub enum Gas {
    Prescribed(Temperature),
    Finite {
        initial_k: Temperature,
        capacity_j_m_k: f64,
    },
}

/// Errors leave the supplied thermal history unchanged.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("invalid radii, material properties, gas capacity or contact resistance")]
    InvalidProperties,
    #[error("each layer needs cells and their total must be at most {MAX_CELLS}")]
    InvalidMesh,
    #[error("solid temperatures do not match the multilayer model and mesh")]
    IncompatibleState,
    #[error("time step must be positive and finite")]
    InvalidDuration,
    #[error("multilayer thermal calculation outside numerical range")]
    NumericalRange,
}

/// Per-metre geometry reusable at every step.
#[derive(Clone, Debug)]
pub struct Model {
    fingerprint: Fingerprint,
    capacity: Vec<f64>,
    // From gas to first cell, between centres, and from last cell to far field.
    resistance: Vec<f64>,
    faces: [usize; 4],
}

/// Checkpoint in order of increasing radius. Boundary histories belong to the caller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    model_sha256: Fingerprint,
    #[serde(deserialize_with = "bounded_profile")]
    temperatures_k: Vec<Temperature>,
}

impl State {
    /// Temperatures of the wall, coating and soil cells in radial order.
    pub fn temperatures_k(&self) -> &[Temperature] {
        &self.temperatures_k
    }
}

// Enforce the budget while reading, before allocating an arbitrary input array.
fn bounded_profile<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Temperature>, D::Error> {
    struct Profile;
    impl<'de> de::Visitor<'de> for Profile {
        type Value = Vec<Temperature>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "at most {MAX_CELLS} temperatures")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut profile = Vec::new();
            while let Some(t) = seq.next_element()? {
                if profile.len() == MAX_CELLS {
                    return Err(de::Error::invalid_length(MAX_CELLS + 1, &self));
                }
                profile.push(t);
            }
            Ok(profile)
        }
    }
    d.deserialize_seq(Profile)
}

/// One implicit step. Transfers are positive towards increasing radii.
/// For a finite gas charge its energy change is minus `gas_to_wall_j_m`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub state: State,
    pub gas_k: Temperature,
    pub gas_to_wall_j_m: f64,
    pub wall_to_coating_j_m: f64,
    pub coating_to_soil_j_m: f64,
    pub soil_to_far_j_m: f64,
    /// Storage changes over the step, ordered wall, coating, soil.
    pub storage_change_j_m: [f64; 3],
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

fn checked(v: f64) -> Result<f64, Error> {
    if positive(v) && v.recip().is_finite() {
        Ok(v)
    } else {
        Err(Error::NumericalRange)
    }
}

fn temperature(v: f64) -> Result<Temperature, Error> {
    Temperature::from_kelvin(v).map_err(|_| Error::NumericalRange)
}

impl Input {
    pub(crate) fn build_for_pipe(&self, diameter_m: f64) -> Result<Model, String> {
        if self.inner_radius_m != 0.5 * diameter_m {
            return Err("multilayer inner radius differs from the pipe bore".into());
        }
        self.build().map_err(|why| why.to_string())
    }

    /// Validate the geometry and split each layer uniformly in log radius.
    pub fn build(&self) -> Result<Model, Error> {
        let layers = [
            (self.wall, self.wall_coating_contact_m2_k_w),
            (self.coating, self.coating_soil_contact_m2_k_w),
            (self.soil, 0.0),
        ];
        let mut inner = self.inner_radius_m;
        if !positive(inner) || !positive(self.gas_film_w_m2_k) {
            return Err(Error::InvalidProperties);
        }
        let mut n = 0;
        for (layer, contact) in layers {
            if layer.cells == 0 || layer.cells > MAX_CELLS - n {
                return Err(Error::InvalidMesh);
            }
            if !(layer.outer_radius_m.is_finite()
                && layer.outer_radius_m > inner
                && positive(layer.conductivity_w_m_k)
                && positive(layer.volumetric_capacity_j_m3_k)
                && contact.is_finite()
                && contact >= 0.0)
            {
                return Err(Error::InvalidProperties);
            }
            n += layer.cells;
            inner = layer.outer_radius_m;
        }

        let mut capacity = Vec::with_capacity(n);
        let mut resistance = Vec::with_capacity(n + 1);
        let mut a = self.inner_radius_m;
        let mut previous = checked(1.0 / (TAU * a * self.gas_film_w_m2_k))?;
        for (layer, contact) in layers {
            let inner = a;
            let outer = layer.outer_radius_m;
            let log_step = ((outer - inner) / inner).ln_1p() / layer.cells as f64;
            for j in 1..=layer.cells {
                let b = if j == layer.cells {
                    outer
                } else {
                    inner * (log_step * j as f64).exp()
                };
                let half = checked(((b - a) / a).ln_1p() / (2.0 * TAU * layer.conductivity_w_m_k))?;
                resistance.push(checked(previous + half)?);
                capacity.push(checked(
                    0.5 * TAU * (b - a) * (b + a) * layer.volumetric_capacity_j_m3_k,
                )?);
                previous = half;
                a = b;
            }
            previous += contact / (TAU * outer);
        }
        resistance.push(checked(previous)?);
        checked(resistance.iter().sum())?;
        checked(capacity.iter().sum())?;
        let data =
            serde_json::to_vec(&("multilayer-v1", self)).map_err(|_| Error::NumericalRange)?;
        Ok(Model {
            fingerprint: Fingerprint::from_bytes(&data),
            capacity,
            resistance,
            faces: [0, self.wall.cells, self.wall.cells + self.coating.cells, n],
        })
    }
}

// Shared by the axial cells of one pipe, for one implicit solve only.
// Temperatures and parcel contacts belong to each right hand side.
struct RadialFactor {
    exterior_weight: f64,
    resistance: f64,
    inward_resistance: f64,
}

impl Model {
    pub(crate) fn gas_wall_transfer_w_m2_k(&self, diameter_m: f64) -> f64 {
        1.0 / (std::f64::consts::PI * diameter_m * self.resistance[0])
    }

    pub(crate) fn check_state(&self, state: &State) -> Result<(), Error> {
        if state.model_sha256 != self.fingerprint || state.temperatures_k.len() != self.capacity.len() {
            return Err(Error::IncompatibleState);
        }
        Ok(())
    }

    /// Gas to far-field resistance per metre, including both contacts and the film.
    pub fn resistance_m_k_w(&self) -> f64 {
        self.resistance.iter().sum()
    }

    /// Per-cell heat capacities per metre, in the order of the stored temperatures.
    pub fn capacities_j_m_k(&self) -> &[f64] {
        &self.capacity
    }

    /// Initial profile from stationary conduction. Equal boundaries give uniform rest.
    pub fn steady(&self, gas: Temperature, far: Temperature) -> Result<State, Error> {
        let total = self.resistance_m_k_w();
        let mut cumulative = 0.0;
        let mut temperatures_k = Vec::with_capacity(self.capacity.len());
        for r in &self.resistance[..self.capacity.len()] {
            cumulative += r;
            temperatures_k.push(temperature(
                gas.kelvin() + (far.kelvin() - gas.kelvin()) * (cumulative / total),
            )?);
        }
        Ok(State {
            model_sha256: self.fingerprint.clone(),
            temperatures_k,
        })
    }

    /// Backward Euler with a prescribed temperature at the external soil radius.
    /// The immutable origin may be reused after a rejected trial. Validate a restart
    /// against all material, geometric and mesh data before doing any arithmetic.
    pub fn step(
        &self,
        origin: &State,
        gas: Gas,
        far: Temperature,
        seconds: f64,
    ) -> Result<Step, Error> {
        self.check_state(origin)?;
        let factors = self.factor(seconds)?;
        let mut reduced = Vec::with_capacity(factors.len());
        Self::reduce(&factors, origin, far, &mut reduced);
        let (gas, gas_r) = match gas {
            Gas::Prescribed(t) => (t, 0.0),
            Gas::Finite {
                initial_k,
                capacity_j_m_k,
            } => {
                if !positive(capacity_j_m_k) {
                    return Err(Error::InvalidProperties);
                }
                (initial_k, checked(seconds / capacity_j_m_k)?)
            }
        };

        let (delta, r) = (reduced[0], factors[0].resistance);
        let flux = ((gas.kelvin() - origin.temperatures_k[0].kelvin()) - delta)
            / checked(gas_r + self.resistance[0] + r)?;
        let mut state = origin.clone();
        let (transfers, stored) = self.recover(&mut state, &factors, &reduced, far, seconds, flux)?;
        Ok(Step {
            state,
            gas_k: temperature(gas.kelvin() - gas_r * (transfers[0] / seconds))?,
            gas_to_wall_j_m: transfers[0],
            wall_to_coating_j_m: transfers[1],
            coating_to_soil_j_m: transfers[2],
            soil_to_far_j_m: transfers[3],
            storage_change_j_m: stored,
        })
    }

    fn factor(&self, seconds: f64) -> Result<Vec<RadialFactor>, Error> {
        if !positive(seconds) {
            return Err(Error::InvalidDuration);
        }
        let mut factors = Vec::with_capacity(self.capacity.len());
        let mut r = 0.0;
        for i in (0..self.capacity.len()).rev() {
            let g = checked(self.resistance[i + 1] + r)?.recip();
            r = checked(g + checked(self.capacity[i] / seconds)?)?.recip();
            factors.push(RadialFactor {
                exterior_weight: g * r,
                resistance: r,
                // On the first cell the gas flux is prescribed by the contact solve.
                inward_resistance: if i == 0 { 0.0 } else { checked(self.resistance[i] + r)? },
            });
        }
        factors.reverse();
        Ok(factors)
    }

    fn reduce(factors: &[RadialFactor], origin: &State, far: Temperature, buffer: &mut Vec<f64>) {
        // Eliminate from the far boundary. Store an increment relative to the
        // old temperature to avoid subtracting large stocks in the recovery.
        let old = origin.temperatures_k();
        let start = buffer.len();
        buffer.resize(start + old.len(), 0.0);
        let (mut outside, mut delta) = (far.kelvin(), 0.0);
        for i in (0..old.len()).rev() {
            delta = ((outside - old[i].kelvin()) + delta) * factors[i].exterior_weight;
            buffer[start + i] = delta;
            outside = old[i].kelvin();
        }
    }

    // Apply the net gas flux once, even when several parcels share this wall.
    fn recover(
        &self,
        state: &mut State,
        factors: &[RadialFactor],
        reduced: &[f64],
        far: Temperature,
        seconds: f64,
        gas_flux_w_m: f64,
    ) -> Result<([f64; 4], [f64; 3]), Error> {
        let mut stored = [0.0; 3];
        let mut transfers = [0.0; 4];
        let mut inside = 0.0;
        let mut change = 0.0;
        for layer in 0..3 {
            let range = self.faces[layer]..self.faces[layer + 1];
            for (i, &equilibrium) in range.zip(&reduced[self.faces[layer]..]) {
                let t = state.temperatures_k[i].kelvin();
                let flux = if i == 0 {
                    gas_flux_w_m
                } else {
                    ((inside - t) + change - equilibrium) / factors[i].inward_resistance
                };
                if i == self.faces[layer] {
                    transfers[layer] = seconds * flux;
                }
                change = equilibrium + factors[i].resistance * flux;
                stored[layer] += self.capacity[i] * change;
                state.temperatures_k[i] = temperature(t + change)?;
                inside = t;
            }
        }
        transfers[3] = ((inside - far.kelvin()) + change) / self.resistance[self.faces[3]] * seconds;
        if !transfers.iter().chain(&stored).all(|v| v.is_finite()) {
            return Err(Error::NumericalRange);
        }
        Ok((transfers, stored))
    }
}
