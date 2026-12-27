//! Simultaneous implicit exchange between moving parcels and fixed radial profiles.

use super::{Error, Model, State, Temperature, checked};
use crate::thermal::radial::GasContact;
use serde::{Deserialize, Serialize};

/// Network energy in J, in the order wall, coating, soil. Stocks use a 273.15 K datum.
/// Storage changes use temperature increments before rounding the new absolute state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub initial_j: [f64; 3],
    pub final_j: [f64; 3],
    pub storage_change_j: [f64; 3],
    pub gas_to_wall_j: f64,
    pub wall_to_coating_j: f64,
    pub coating_to_soil_j: f64,
    pub soil_to_far_j: f64,
    /// Source steps summed over pipes when an explicit time policy is selected.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub substeps: u64,
    /// Steps on which the SDIRK2 extrapolation violated the diffusion bounds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub limited_substeps: u64,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Balance {
    /// Defects computed independently from the rounded checkpoint inventories.
    pub fn layer_residuals_j(&self) -> [f64; 3] {
        let q = self.transfers();
        std::array::from_fn(|i| (self.final_j[i] - self.initial_j[i]) - (q[i] - q[i + 1]))
    }

    /// Total defect of the solids, to be added to the gas energy defect.
    pub fn residual_j(&self) -> f64 {
        self.layer_residuals_j().iter().sum()
    }

    fn transfers(&self) -> [f64; 4] {
        [
            self.gas_to_wall_j,
            self.wall_to_coating_j,
            self.coating_to_soil_j,
            self.soil_to_far_j,
        ]
    }

    pub(crate) fn accumulate(&mut self, next: Self) {
        self.final_j = next.final_j;
        self.substeps += next.substeps;
        self.limited_substeps += next.limited_substeps;
        self.add_fluxes(&next, 1.0);
    }

    pub(super) fn add_fluxes(&mut self, next: &Self, factor: f64) {
        self.gas_to_wall_j += factor * next.gas_to_wall_j;
        self.wall_to_coating_j += factor * next.wall_to_coating_j;
        self.coating_to_soil_j += factor * next.coating_to_soil_j;
        self.soil_to_far_j += factor * next.soil_to_far_j;
        for (total, change) in self.storage_change_j.iter_mut().zip(next.storage_change_j) {
            *total += factor * change;
        }
    }

    pub(crate) fn check(&self, roundoff_j: [f64; 3]) -> Result<(), String> {
        let q = self.transfers();
        for (i, residual) in self.layer_residuals_j().into_iter().enumerate() {
            let flux_scale = q[i].abs() + q[i + 1].abs();
            let flux_error = self.storage_change_j[i] - (q[i] - q[i + 1]);
            let budget = 1e-10 * (flux_scale + self.initial_j[i].abs() + self.final_j[i].abs())
                + roundoff_j[i]
                + 1e-7;
            if !(budget.is_finite()
                && residual.abs() <= budget
                && flux_error.abs() <= 1e-10 * flux_scale + 1e-7)
            {
                return Err(format!("multilayer energy ledger does not close in layer {i}: {residual} J, flux defect {flux_error} J"));
            }
        }
        Ok(())
    }
}

// A reduced branch has a positive resistance (K/W) to a temperature base + delta.
// Retain the increment to resolve small fluxes between nearly equal temperatures.
#[derive(Clone, Copy)]
struct Branch {
    base: f64,
    delta: f64,
    r: f64,
}

impl Branch {
    fn gap(self, other: Self) -> f64 {
        (self.base - other.base) + (self.delta - other.delta)
    }
}

struct Link {
    parent: usize,
    child: usize,
    resistance: f64,
}

impl Model {
    pub(crate) fn add_stock(
        &self,
        states: &[State],
        length_m: f64,
        stock_j: &mut [f64; 3],
        roundoff_j: &mut [f64; 3],
    ) {
        for state in states {
            for (layer, faces) in self.faces.windows(2).enumerate() {
                for i in faces[0]..faces[1] {
                    let t = state.temperatures_k[i].kelvin();
                    let capacity = length_m * self.capacity[i];
                    stock_j[layer] += capacity * (t - 273.15);
                    roundoff_j[layer] += 8.0 * f64::EPSILON * capacity * t;
                }
            }
        }
    }

    /// Mutates trial profiles only. Gas entries contain temperature and heat
    /// capacity in J/K. Optional offsets shift the right-hand side of a stage.
    /// The returned heat is credited once to parcel enthalpy.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn exchange(
        &self,
        states: &mut [State],
        length_m: f64,
        gas: &[(Temperature, f64)],
        offsets_k: Option<&[f64]>,
        contacts: &[GasContact],
        far: Temperature,
        seconds: f64,
        balance: &mut Balance,
    ) -> Result<Vec<f64>, Error> {
        let mut nodes = Vec::with_capacity(gas.len() + states.len());
        for (i, &(temperature, capacity)) in gas.iter().enumerate() {
            nodes.push(Branch {
                base: temperature.kelvin(),
                delta: offsets_k.map_or(0.0, |offsets| offsets[i]),
                r: checked(seconds / checked(capacity)?)?,
            });
        }
        let factors = self.factor(seconds)?;
        let mut profiles = Vec::with_capacity(states.len() * factors.len());
        for state in states.iter() {
            self.check_state(state)?;
            let first = profiles.len();
            Self::reduce(&factors, state, far, &mut profiles);
            nodes.push(Branch {
                base: state.temperatures_k[0].kelvin(),
                delta: profiles[first],
                r: checked(factors[0].resistance / length_m)?,
            });
        }

        // Two ordered partitions of one mass interval form a forest. Each intersection
        // introduces a new wall, a new parcel, or both (start of a new tree). Eliminate
        // leaves in reverse order, then traverse each contact once from root to leaf.
        let mut links = Vec::with_capacity(contacts.len());
        let mut previous_wall = None;
        for c in contacts {
            let pair = (c.parcel, gas.len() + c.wall);
            let (parent, child) = if previous_wall == Some(c.wall) {
                (pair.1, pair.0)
            } else {
                pair
            };
            previous_wall = Some(c.wall);
            links.push(Link {
                parent,
                child,
                resistance: checked(self.resistance[0] / (length_m * c.fraction))?,
            });
        }
        for link in links.iter().rev() {
            let child = nodes[link.child];
            let parent = &mut nodes[link.parent];
            let g = checked(link.resistance + child.r)?.recip();
            parent.r = checked(g + parent.r.recip())?.recip();
            parent.delta += child.gap(*parent) * (g * parent.r);
        }
        let mut heat_j = vec![0.0; gas.len()];
        let mut wall_w = vec![0.0; states.len()];
        for (link, c) in links.iter().zip(contacts) {
            let parent = nodes[link.parent];
            let child = &mut nodes[link.child];
            let flux = parent.gap(*child) / (link.resistance + child.r);
            child.delta += flux * child.r;
            let to_wall = if link.parent == c.parcel { flux } else { -flux };
            heat_j[c.parcel] -= to_wall * seconds;
            wall_w[c.wall] += to_wall;
        }

        let profiles = profiles.chunks_exact(factors.len());
        for ((state, reduced), flux) in states.iter_mut().zip(profiles).zip(wall_w) {
            let (q, storage) = self.recover(state, &factors, reduced, far, seconds, flux / length_m)?;
            balance.wall_to_coating_j += length_m * q[1];
            balance.coating_to_soil_j += length_m * q[2];
            balance.soil_to_far_j += length_m * q[3];
            for (total, change) in balance.storage_change_j.iter_mut().zip(storage) {
                *total += length_m * change;
            }
        }
        for q in &heat_j {
            balance.gas_to_wall_j -= q;
        }
        Ok(heat_j)
    }
}
