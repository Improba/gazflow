//! Masse volumique de stockage le long d'une isentrope du gaz réel.
//!
//! L'option `pipe_storage: isentropic` remplace, dans le seul terme de stockage d'une maille,
//! la masse volumique isotherme `ρ(p, T)` par la masse volumique sur l'isentrope issue de
//! l'état de départ `(p_réf, T)` du point de conduite. La température suit
//! `(∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)`, intégrée en `ln p` par Runge-Kutta d'ordre 4 avec
//! les dérivées de l'EOS. La pente `dρ/dp = (∂ρ/∂p)_T + (∂ρ/∂T)_p (∂T/∂p)_s` vaut `1/c_s²`.

use super::{ElementError, IsothermalGas, absolute_pressure};
use crate::{
    gas::eos::{Eos, EosState},
    real::Real,
    units::Temperature,
};

/// Plus grand pas en `ln p` d'une étape de Runge-Kutta sur l'isentrope. Pour un gaz parfait
/// de 70 à 40 bar, l'erreur relative de température est d'environ 5·10⁻¹³ (essais du module).
const LOG_PRESSURE_STEP: f64 = 0.02;
/// Au-delà, la détente ou la compression sort du domaine visé par l'option.
const MAX_STEPS: f64 = 4096.0;

/// Pente isentropique `(∂T/∂p)_s` en K/Pa.
pub(super) fn temperature_slope(state: &EosState, temperature_k: f64) -> f64 {
    let rho = state.values.density_kg_m3;
    -temperature_k * state.density_gradient.temperature / (rho * rho * state.values.cp_j_kg_k)
}

/// Pente de la masse volumique le long de l'isentrope, `1/c_s²`.
fn density_slope(state: &EosState, temperature_k: f64) -> f64 {
    state.density_gradient.pressure
        + state.density_gradient.temperature * temperature_slope(state, temperature_k)
}

impl<E: Eos + ?Sized> IsothermalGas<'_, E> {
    pub(super) fn isentropic_state(
        &self,
        pressure_pa: f64,
        temperature_k: f64,
    ) -> Result<EosState, ElementError> {
        let temperature = Temperature::from_kelvin(temperature_k)
            .map_err(|_| ElementError::InvalidParameter("isentropic temperature"))?;
        Ok(self.eos.evaluate(
            absolute_pressure(pressure_pa)?,
            temperature,
            self.composition,
        )?)
    }

    /// Température sur l'isentrope issue de `(reference_pa, T)`, à la pression `pressure_pa`.
    /// À la pression de référence, elle vaut exactement `T`.
    pub(crate) fn isentropic_temperature(
        &self,
        reference_pa: f64,
        pressure_pa: f64,
    ) -> Result<f64, ElementError> {
        let origin = self.temperature.kelvin();
        if pressure_pa == reference_pa {
            return Ok(origin);
        }
        let start = absolute_pressure(reference_pa)?.pascals().ln();
        let span = absolute_pressure(pressure_pa)?.pascals().ln() - start;
        let steps = (span.abs() / LOG_PRESSURE_STEP).ceil().max(1.0);
        if !steps.is_finite() || steps > MAX_STEPS {
            return Err(ElementError::InvalidParameter(
                "isentropic pressure ratio outside the storage model",
            ));
        }
        let h = span / steps;
        // d T / d ln p = p (∂T/∂p)_s
        let slope = |x: f64, t: f64| -> Result<f64, ElementError> {
            let p = x.exp();
            let state = self.isentropic_state(p, t)?;
            Ok(p * temperature_slope(&state, t))
        };
        let mut t = origin;
        for i in 0..steps as usize {
            let x = start + i as f64 * h;
            let k1 = slope(x, t)?;
            let k2 = slope(x + 0.5 * h, t + 0.5 * h * k1)?;
            let k3 = slope(x + 0.5 * h, t + 0.5 * h * k2)?;
            let k4 = slope(x + h, t + h * k3)?;
            t += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        }
        if !(t.is_finite() && t > 0.0) {
            return Err(ElementError::InvalidParameter("isentropic temperature"));
        }
        Ok(t)
    }

    /// Masse volumique de stockage sur l'isentrope issue de `(reference_pa, T)`.
    ///
    /// La valeur est la masse volumique isotherme de référence, lue comme `density_only`,
    /// augmentée de l'accroissement isentropique de l'EOS. À `p = reference_pa`, elle rend
    /// donc au bit près la masse volumique isotherme d'un état de départ. La dérivée est
    /// `1/c_s²` ; la courbure, demandée seulement au second ordre, est une différence centrée.
    pub(crate) fn isentropic_density<R: Real>(
        &self,
        pressure: R,
        reference_pa: f64,
    ) -> Result<R, ElementError> {
        let p = absolute_pressure(pressure.value())?.pascals();
        let base: f64 = self.density_only(reference_pa)?;
        let origin = self.isentropic_state(reference_pa, self.temperature.kelvin())?;
        let slope_at = |pa: f64| -> Result<(f64, f64), ElementError> {
            let t = self.isentropic_temperature(reference_pa, pa)?;
            let state = self.isentropic_state(pa, t)?;
            Ok((state.values.density_kg_m3, density_slope(&state, t)))
        };
        let (rho, slope) = slope_at(p)?;
        let value = base + (rho - origin.values.density_kg_m3);
        if !(value.is_finite() && value > 0.0 && slope.is_finite() && slope > 0.0) {
            return Err(ElementError::InvalidParameter("isentropic storage density"));
        }
        pressure.try_map_unary_with_curvature(value, slope, || {
            let h = p * f64::EPSILON.cbrt();
            Ok::<f64, ElementError>((slope_at(p + h)?.1 - slope_at(p - h)?.1) / (2.0 * h))
        })
    }

    /// Célérité adiabatique de stockage à l'état de référence `(pressure_pa, T)`.
    pub(crate) fn isentropic_sound_speed(&self, pressure_pa: f64) -> Result<f64, ElementError> {
        let t = self.temperature.kelvin();
        let state = self.isentropic_state(pressure_pa, t)?;
        Ok(density_slope(&state, t).recip().sqrt())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        elements::pipe::IsothermalGas,
        gas::{
            composition::{Component, Composition},
            eos::{Eos, Gerg2008, IdealGas, gerg_caloric},
        },
        real::{Dual, Real},
        units::{Pressure, Temperature},
    };

    #[test]
    fn ideal_gas_isentrope_matches_the_power_law() {
        let methane = Composition::pure(Component::Methane);
        let (cp, r) = (2_200.0, 500.0);
        let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
        let t0 = 288.15;
        let gas = IsothermalGas::new(&eos, &methane, Temperature::from_kelvin(t0).unwrap());
        let (p0, p) = (70e5, 40e5);
        let t = gas.isentropic_temperature(p0, p).unwrap();
        let exact = t0 * (p / p0).powf(r / cp);
        // Runge-Kutta truncation over ln(70/40)/0.02 = 28 steps: about 5·10⁻¹³ relative.
        assert!((t / exact - 1.0).abs() < 1e-12, "{t} vs {exact}");
        let rho = gas
            .isentropic_density(Dual::<1>::variable(p, 0), p0)
            .unwrap();
        let exact_rho = p / (r * exact);
        assert!((rho.value() / exact_rho - 1.0).abs() < 1e-12);
        // dρ/dp = 1/c_s² with c_s² = γ r T.
        let gamma = cp / (cp - r);
        let c2 = gamma * r * exact;
        assert!((rho.gradient()[0] * c2 - 1.0).abs() < 1e-12);
        assert_eq!(gas.isentropic_temperature(p0, p0).unwrap(), t0);
    }

    #[test]
    fn real_gas_storage_slope_is_the_adiabatic_sound_speed() {
        let methane = Composition::pure(Component::Methane);
        let t0 = Temperature::from_kelvin(288.15).unwrap();
        let gas = IsothermalGas::new(&Gerg2008, &methane, t0);
        let p0 = 70e5;
        // At the reference point the storage density is the isothermal one, bit for bit.
        let at_reference: f64 = gas.isentropic_density(p0, p0).unwrap();
        assert_eq!(
            at_reference.to_bits(),
            gas.density_only(p0).unwrap().to_bits()
        );
        let rho = gas
            .isentropic_density(Dual::<1>::variable(p0, 0), p0)
            .unwrap();
        let w = Gerg2008
            .evaluate(Pressure::from_pascals(p0).unwrap(), t0, &methane)
            .unwrap()
            .values
            .speed_of_sound_m_s;
        let c_s = rho.gradient()[0].recip().sqrt();
        assert!((c_s / w - 1.0).abs() < 1e-8, "{c_s} vs GERG w = {w}");
        // The slope is the derivative of the value: central difference along the isentrope.
        let p = 65e5;
        let h = 50.0;
        let value = |x: f64| -> f64 { gas.isentropic_density(x, p0).unwrap() };
        let fd = (value(p + h) - value(p - h)) / (2.0 * h);
        let ad = gas
            .isentropic_density(Dual::<1>::variable(p, 0), p0)
            .unwrap()
            .gradient()[0];
        assert!((fd / ad - 1.0).abs() < 1e-7, "{fd} vs {ad}");
        // Independent check: the GERG entropy is conserved along the integrated path.
        let (_, s0) = gerg_caloric(Pressure::from_pascals(p0).unwrap(), t0, &methane).unwrap();
        for p in [20e5, 60e5, 80e5, 120e5] {
            let t = gas.isentropic_temperature(p0, p).unwrap();
            let (_, s) = gerg_caloric(
                Pressure::from_pascals(p).unwrap(),
                Temperature::from_kelvin(t).unwrap(),
                &methane,
            )
            .unwrap();
            assert!(
                (s - s0).abs() < 1e-6,
                "{p} Pa: {t} K, Δs = {} J/kg/K",
                s - s0
            );
        }
        assert!(gas.isentropic_temperature(p0, 20e5).unwrap() < t0.kelvin() - 20.0);
        for bar in [40.0, 70.0, 100.0] {
            let p = bar * 1e5;
            let c_t = gas.density_only(Dual::<1>::variable(p, 0)).unwrap().gradient()[0];
            let c_s = gas.isentropic_sound_speed(p).unwrap();
            let rise = gas.isentropic_temperature(p, p + 1e5).unwrap() - t0.kelvin();
            eprintln!(
                "CH₄ {bar} bar: c_T = {:.2} m/s, c_s = {c_s:.2} m/s, c_s/c_T = {:.4}, \
                 (∂T/∂p)_s ≈ {rise:.3} K/bar",
                c_t.recip().sqrt(),
                c_s * c_t.sqrt()
            );
        }
    }
}
