//! Stationary sensible heat, real-gas pressure effects and gravity along a conduit cell.

use std::f64::consts::PI;

use crate::{
    gas::{composition::Composition, eos::Eos},
    units::{Pressure, Temperature},
};

use super::enthalpy::{caloric_state, temperature_at_enthalpy};

use crate::elements::pipe::STANDARD_GRAVITY_M_S2;

/// Geometry and constant external heat-transfer conditions for one conduit cell.
#[derive(Clone, Copy, Debug)]
pub struct HeatCell {
    pub length_m: f64,
    pub diameter_m: f64,
    /// Outlet elevation minus inlet elevation along the current flow.
    pub elevation_gain_m: f64,
    pub transfer_w_m2_k: f64,
    pub ground: Temperature,
}

/// Temperatures and independently integrated heat exchange for one cell.
#[derive(Clone, Copy, Debug)]
pub struct HeatStep {
    pub outlet: Temperature,
    /// Spatial mean temperature used in the next hydraulic iteration.
    pub mean_temperature: Temperature,
    /// Homogeneous transport factor exp(−NTU) for the frozen coefficients.
    pub retained_fraction: f64,
    /// Integrated heat-transfer rate, positive from ground to gas.
    pub ground_heat_w: f64,
}

/// Coefficients of the linear-source exponential profile on a unit interval.
pub(super) struct ExponentialProfile {
    retained: f64,
    pub(super) retained_mean: f64,
    pub(super) source_mean: f64,
    ground_fraction: f64,
    ground_source_fraction: f64,
}

impl ExponentialProfile {
    pub(super) fn new(ntu: f64) -> Self {
        let retained = (-ntu).exp();
        let ground_fraction = -(-ntu).exp_m1();
        // (1 − (1 − exp(−NTU))/NTU) / NTU has the limit 1/2.
        // Its Taylor form avoids losing the heat flux of an almost adiabatic cell.
        let (retained_mean, source_mean, ground_source_fraction) = if ntu < 1e-3 {
            let source_mean = 0.5 + ntu * (-1.0 / 6.0 + ntu * (1.0 / 24.0 - ntu / 120.0));
            let ground_source_fraction = ntu * source_mean;
            (
                1.0 - ground_source_fraction,
                source_mean,
                ground_source_fraction,
            )
        } else {
            let retained_mean = ground_fraction / ntu;
            let ground_source_fraction = 1.0 - retained_mean;
            (
                retained_mean,
                ground_source_fraction / ntu,
                ground_source_fraction,
            )
        };
        Self {
            retained,
            retained_mean,
            source_mean,
            ground_fraction,
            ground_source_fraction,
        }
    }
}

impl HeatCell {
    /// Integrates the thermal equation using the effective flow orientation.
    ///
    /// The EOS flash gives the adiabatic end-temperature change, including gravity.
    /// Its linear source profile is integrated with a constant heat capacity and a
    /// constant ground temperature. The outlet is then made consistent with the EOS
    /// energy change by updating the heat capacity to the outlet enthalpy secant.
    pub fn advance(
        &self,
        eos: &dyn Eos,
        mix: &Composition,
        flow_kg_s: f64,
        p_in: Pressure,
        p_out: Pressure,
        inlet: Temperature,
    ) -> Result<HeatStep, String> {
        if !(self.length_m.is_finite()
            && self.length_m > 0.0
            && self.diameter_m.is_finite()
            && self.diameter_m > 0.0
            && self.elevation_gain_m.is_finite()
            && self.transfer_w_m2_k.is_finite()
            && self.transfer_w_m2_k >= 0.0
            && flow_kg_s.is_finite()
            && flow_kg_s >= 0.0)
        {
            return Err("invalid heat cell geometry, transfer coefficient or flow".into());
        }
        if flow_kg_s == 0.0 {
            let adiabatic = self.transfer_w_m2_k == 0.;
            let representative = if adiabatic { inlet } else { self.ground };
            return Ok(HeatStep {
                outlet: representative,
                mean_temperature: representative,
                retained_fraction: if adiabatic { 1. } else { 0. },
                ground_heat_w: 0.0,
            });
        }
        let conductance = PI * self.diameter_m * self.length_m * self.transfer_w_m2_k;
        if !conductance.is_finite() {
            return Err("heat cell conductance is outside representable range".into());
        }
        let (h_in, _) = caloric_state(eos, mix, p_in, inlet)?;
        let adiabatic_h = h_in - STANDARD_GRAVITY_M_S2 * self.elevation_gain_m;
        let adiabatic = temperature_at_enthalpy(eos, mix, p_out, adiabatic_h, inlet)?;
        let adiabatic_span = adiabatic.kelvin() - inlet.kelvin();
        if conductance == 0.0 {
            return Ok(HeatStep {
                outlet: adiabatic,
                mean_temperature: checked_temperature(inlet.kelvin() + 0.5 * adiabatic_span)?,
                retained_fraction: 1.0,
                ground_heat_w: 0.0,
            });
        }

        let (h_ad_at_outlet, mut cp) = caloric_state(eos, mix, p_out, adiabatic)?;
        let ground = self.ground.kelvin();
        let initial_excess = inlet.kelvin() - ground;
        for _ in 0..48 {
            let capacity_rate = flow_kg_s * cp;
            if !capacity_rate.is_finite() {
                return Err("heat cell capacity rate is outside representable range".into());
            }
            let profile = ExponentialProfile::new(conductance / capacity_rate);
            let outlet = checked_temperature(
                ground + profile.retained * initial_excess + profile.retained_mean * adiabatic_span,
            )?;
            let mean_temperature = checked_temperature(
                ground
                    + profile.retained_mean * initial_excess
                    + profile.source_mean * adiabatic_span,
            )?;
            // This is −UπDL times the profile's mean excess temperature, written
            // with exp_m1 coefficients so that zero flow and small NTU are regular.
            let ground_heat_w = -capacity_rate
                * (profile.ground_fraction * initial_excess
                    + profile.ground_source_fraction * adiabatic_span);
            if !ground_heat_w.is_finite() {
                return Err("heat cell exchange is outside representable range".into());
            }
            let thermal_span = outlet.kelvin() - adiabatic.kelvin();
            let next_cp = if thermal_span.abs() < 1e-5 {
                // In the small-span limit use the heat capacity at the midpoint,
                // to avoid cancellation in h(outlet) − h(adiabatic).
                let midpoint = checked_temperature(adiabatic.kelvin() + 0.5 * thermal_span)?;
                caloric_state(eos, mix, p_out, midpoint)?.1
            } else {
                let (h_out, _) = caloric_state(eos, mix, p_out, outlet)?;
                (h_out - h_ad_at_outlet) / thermal_span
            };
            if !(next_cp.is_finite() && next_cp > 0.0) {
                return Err("heat cell requires a positive enthalpy secant".into());
            }
            let tolerance = if thermal_span.abs() < 1e-5 {
                2e-12 * cp
            } else {
                // A secant of a short span also amplifies the roundoff of both
                // endpoint enthalpies. Bound its effect in energy units.
                (2e-12 * cp).max(1e-8 / thermal_span.abs())
            };
            if (next_cp - cp).abs() <= tolerance {
                return Ok(HeatStep {
                    outlet,
                    mean_temperature,
                    retained_fraction: profile.retained,
                    ground_heat_w,
                });
            }
            cp = next_cp;
        }
        Err("heat cell enthalpy and ground exchange did not converge".into())
    }
}

fn checked_temperature(kelvin: f64) -> Result<Temperature, String> {
    Temperature::from_kelvin(kelvin).map_err(|why| why.to_string())
}
