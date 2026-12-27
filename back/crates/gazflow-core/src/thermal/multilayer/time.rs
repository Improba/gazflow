//! Thermal source steps within a frozen transport interval. The gas heat
//! capacities and the parcel contacts are fixed over a single source step.

use super::{Balance, Error, Model, State, Temperature, positive, temperature};
use crate::thermal::radial::GasContact;
use serde::Serialize;

/// Independent upper bound on the duration of a multilayer source step.
/// Each half-interval between material fronts is partitioned uniformly.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "scheme", rename_all = "snake_case")]
pub enum TimeIntegration {
    /// Historical scheme, with optional refinement of the source time grid.
    BackwardEuler { max_step_s: f64 },
    /// L-stable second-order scheme for the frozen thermal circuit.
    Sdirk2 { max_step_s: f64 },
}

impl TimeIntegration {
    fn maximum(self) -> f64 {
        match self {
            Self::BackwardEuler { max_step_s } | Self::Sdirk2 { max_step_s } => max_step_s,
        }
    }

    pub(crate) fn check(self) -> Result<(), String> {
        if !positive(self.maximum()) {
            return Err("multilayer maximum time step must be positive and finite".into());
        }
        Ok(())
    }

    pub(crate) fn steps(self, seconds: f64) -> Result<usize, String> {
        let count = (seconds / self.maximum()).ceil().max(1.0);
        if count > 1_000_000.0 || !positive(seconds / count) {
            return Err("multilayer time subdivision outside numerical budget".into());
        }
        Ok(count as usize)
    }
}

// For an affine autonomous system, SDIRK2 can be formed from two consecutive
// backward Euler steps of duration gamma*dt. Y = Y1 + BETA * (Y2 - Y1).
// Apply exactly the same combination to all integrated interface fluxes.
const GAMMA: f64 = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
const BETA: f64 = (1.0 - GAMMA) / GAMMA;

// On stationary walls a parcel approaches one equilibrium exponentially.
// Opposite parcel modes can cancel at the wall and evade a pipe-wide bound.
#[derive(Clone, Copy, Default)]
struct LocalBath {
    conductance_w_k: f64,
    weighted_wall_w: f64,
    moving: bool,
}

impl Model {
    /// Iterate the secant heat capacity against EOS enthalpy. The gas heat
    /// returned to the caller excludes the prescribed pressure work.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sdirk2(
        &self,
        states: &mut [State],
        length_m: f64,
        gas: &mut [(Temperature, f64)],
        work_j: &[f64],
        contacts: &[GasContact],
        far: Temperature,
        seconds: f64,
        balance: &mut Balance,
        enthalpy_change_j: impl Fn(usize, Temperature) -> Result<f64, String>,
    ) -> Result<Vec<f64>, String> {
        let origin = states.to_vec();
        let mut work_k = vec![0.0; gas.len()];
        for _ in 0..16 {
            for (i, (_, capacity)) in gas.iter().enumerate() {
                work_k[i] = work_j[i] / capacity;
            }
            let mut ledger = balance.clone();
            let heat = self
                .linear_step(
                    states,
                    length_m,
                    gas,
                    &work_k,
                    contacts,
                    far,
                    seconds,
                    &mut ledger,
                )
                .map_err(|why| why.to_string())?;
            let mut converged = true;
            for (i, (initial, capacity)) in gas.iter_mut().enumerate() {
                let expected = heat[i] + work_j[i];
                let delta = expected / *capacity;
                let end = temperature(initial.kelvin() + delta).map_err(|why| why.to_string())?;
                let actual = enthalpy_change_j(i, end)?;
                if (actual - expected).abs() <= 1e-10 * *capacity {
                    continue;
                }
                *capacity = actual / delta;
                if !positive(*capacity) {
                    return Err("invalid multilayer secant heat capacity".into());
                }
                converged = false;
            }
            if converged {
                *balance = ledger;
                return Ok(heat);
            }
            // A caloric iteration must not advance any physical history.
            states.clone_from_slice(&origin);
        }
        Err("multilayer secant heat capacity did not converge".into())
    }

    #[allow(clippy::too_many_arguments)]
    fn linear_step(
        &self,
        states: &mut [State],
        length_m: f64,
        gas: &[(Temperature, f64)],
        work_k: &[f64],
        contacts: &[GasContact],
        far: Temperature,
        seconds: f64,
        balance: &mut Balance,
    ) -> Result<Vec<f64>, Error> {
        let mut low = far.kelvin();
        let mut high = low;
        for t in states
            .iter()
            .flat_map(State::temperatures_k)
            .chain(gas.iter().map(|(t, _)| t))
        {
            low = low.min(t.kelvin());
            high = high.max(t.kelvin());
        }
        low += work_k.iter().copied().fold(0.0, f64::min);
        high += work_k.iter().copied().fold(0.0, f64::max);
        let tolerance = 32.0 * f64::EPSILON * high;
        let bounded = |t: f64| t > 0.0 && t >= low - tolerance && t <= high + tolerance;

        let wall_start: Vec<_> = states
            .iter()
            .map(|s| s.temperatures_k()[0].kelvin())
            .collect();
        let mut offsets: Vec<_> = work_k.iter().map(|w| GAMMA * w).collect();
        let mut heat = self.exchange(
            states,
            length_m,
            gas,
            Some(&offsets),
            contacts,
            far,
            GAMMA * seconds,
            balance,
        )?;
        // Keep the first increment separately from the absolute temperature.
        // This also avoids treating a stage right-hand side as an EOS state.
        for ((offset, q), (_, capacity)) in offsets.iter_mut().zip(&heat).zip(gas) {
            *offset = 2.0 * *offset + q / capacity;
        }
        let mut trial = states.to_vec();
        let mut ledger = Balance::default();
        let mut second = self.exchange(
            &mut trial,
            length_m,
            gas,
            Some(&offsets),
            contacts,
            far,
            GAMMA * seconds,
            &mut ledger,
        )?;
        let extrapolate =
            |a: &Temperature, b: &Temperature| a.kelvin() + BETA * (b.kelvin() - a.kelvin());
        let mut baths = vec![LocalBath::default(); gas.len()];
        for contact in contacts {
            let j = contact.wall;
            let bath = &mut baths[contact.parcel];
            let first = &states[j].temperatures_k()[0];
            let second = &trial[j].temperatures_k()[0];
            let wall = wall_start[j];
            bath.moving |= (first.kelvin() - wall).abs() > tolerance
                || (second.kelvin() - wall).abs() > tolerance
                || (extrapolate(first, second) - wall).abs() > tolerance;
            let g = length_m * contact.fraction / self.resistance[0];
            bath.conductance_w_k += g;
            bath.weighted_wall_w += g * wall;
        }
        let admissible = gas.iter().enumerate().all(|(i, (t, c))| {
            let start = t.kelvin();
            let end = start + work_k[i] + (heat[i] + BETA * second[i]) / c;
            let bath = baths[i];
            if !bounded(end) {
                return false;
            }
            if bath.moving || bath.conductance_w_k == 0.0 {
                return true;
            }
            // Pressure work can legitimately carry the gas past the wall
            // temperature. Bound the motion relative to the forced fixed point.
            let equilibrium =
                (bath.weighted_wall_w + c * work_k[i] / seconds) / bath.conductance_w_k;
            end >= start.min(equilibrium) - tolerance && end <= start.max(equilibrium) + tolerance
        }) && states.iter().zip(&trial).all(|(a, b)| {
            a.temperatures_k()
                .iter()
                .zip(b.temperatures_k())
                .all(|(a, b)| bounded(extrapolate(a, b)))
        });
        let weight = if admissible {
            for (state, candidate) in states.iter_mut().zip(trial) {
                for (a, b) in state
                    .temperatures_k
                    .iter_mut()
                    .zip(candidate.temperatures_k())
                {
                    *a = temperature(extrapolate(a, b))?;
                }
            }
            balance.add_fluxes(&ledger, BETA);
            BETA
        } else {
            // Stiff modes can reverse sign under SDIRK2. Finish the remaining
            // interval by backward Euler instead of clipping temperatures.
            balance.limited_substeps += 1;
            for (i, offset) in offsets.iter_mut().enumerate() {
                *offset = work_k[i] + heat[i] / gas[i].1;
            }
            second = self.exchange(
                states,
                length_m,
                gas,
                Some(&offsets),
                contacts,
                far,
                (1.0 - GAMMA) * seconds,
                balance,
            )?;
            1.0
        };
        for (total, q) in heat.iter_mut().zip(second) {
            *total += weight * q;
        }
        Ok(heat)
    }
}
