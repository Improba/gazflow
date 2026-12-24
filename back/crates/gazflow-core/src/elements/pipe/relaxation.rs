//! Stockage à relaxation thermique des mailles de conduite en transitoire.
//!
//! Chaque côté de maille porte l'écart `θ = T_gaz − T_réf`. À faible Mach, l'énergie du gaz
//! se réduit, advection de `θ` négligée, à
//!
//! ```text
//! dθ/dt = κ_s dp/dt − θ/τ        κ_s = (∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)
//! ```
//!
//! où `τ` est le temps d'échange du gaz avec une paroi tenue à `T_réf`. La masse volumique
//! de stockage est `ρ(p, T_réf + θ)`. Sur un étage implicite de durée écoulée `Δt` depuis
//! l'état accepté `(p⁰, θ⁰)`, la solution exacte pour une rampe linéaire de pression donne
//!
//! ```text
//! E = exp(−Δt/τ)   G = (1 − E) τ/Δt
//! θ(p) = E θ⁰ + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
//! ```
//!
//! avec `κ`, `κ′ = dκ/dp` le long de l'isentrope et `τ` évalués une fois par étage à l'état
//! accepté. `τ → ∞` donne l'isentrope (célérité `c_s`), `τ → 0` l'isotherme (`c_T`).
//! Voir `docs/science/model/02-pipe.md` (stockage à relaxation thermique).

use super::isentropic::temperature_slope;
use super::{ElementError, IsothermalGas, PipeCell, STANDARD_GRAVITY_M_S2, cross_section};
use crate::{
    elements::friction::{darcy_mass_weight, reynolds},
    gas::eos::{Eos, EosState},
    real::Real,
};

/// Nombre de Prandtl du gaz, tenu constant. Pour le méthane à 288 K, il va de 0,72 à 1 bar
/// à 0,87 à 70 bar ; l'écart reste dans l'incertitude des corrélations d'échange (±30 %).
pub const GAS_PRANDTL: f64 = 0.8;
/// Convection libre turbulente, McAdams : `Nu_D = 0,13 Ra_D^(1/3)`.
pub const FREE_CONVECTION_COEFFICIENT: f64 = 0.13;
/// Conduction pure dans un cylindre à paroi isotherme, mode le plus lent : `Nu = j₀,₁² ≈ 2,405²`.
pub const CONDUCTION_NUSSELT: f64 = 5.783;
/// Fin du régime laminaire de la loi de frottement : en deçà, l'analogie de Chilton-Colburn
/// ne s'applique pas et seuls la conduction et la convection libre échangent.
const FORCED_CONVECTION_REYNOLDS: f64 = 2000.0;
/// Au-delà, l'écart de température sort du domaine du modèle (gaz loin de la paroi).
pub const MAX_TEMPERATURE_OFFSET_K: f64 = 200.0;

/// Réponse en température d'un côté de maille au cours d'un étage implicite :
/// `θ(p) = offset + linear (p − p⁰) + quadratic (p − p⁰)²`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalResponse {
    pressure_pa: f64,
    offset_k: f64,
    linear_k_pa: f64,
    quadratic_k_pa2: f64,
}

impl ThermalResponse {
    /// Écart figé `θ`, sans réponse à la pression : état accepté ou contrôle de reprise.
    pub(crate) fn frozen(pressure_pa: f64, offset_k: f64) -> Self {
        Self {
            pressure_pa,
            offset_k,
            linear_k_pa: 0.0,
            quadratic_k_pa2: 0.0,
        }
    }

    /// `θ(p)` en K et `dθ/dp` en K/Pa. À `p = p⁰`, rend `E θ⁰` au bit près.
    pub(crate) fn offset(&self, pressure_pa: f64) -> (f64, f64) {
        let dp = pressure_pa - self.pressure_pa;
        let theta = self.offset_k + dp * (self.linear_k_pa + self.quadratic_k_pa2 * dp);
        let slope = self.linear_k_pa + 2.0 * self.quadratic_k_pa2 * dp;
        (theta, slope)
    }
}

/// Poids `E = exp(−x)` et `G = (1 − E)/x` pour `x = Δt/τ`, avec leurs limites exactes :
/// `(1, 1)` pour `τ = ∞` et `(0, 0)` pour `τ = 0`.
pub(crate) fn relaxation_weights(elapsed_s: f64, tau_s: f64) -> (f64, f64) {
    let x = elapsed_s / tau_s;
    if x == 0.0 {
        return (1.0, 1.0);
    }
    if x.is_infinite() {
        return (0.0, 0.0);
    }
    ((-x).exp(), -(-x).exp_m1() / x)
}

/// Inverses des temps d'échange gaz-paroi des trois mécanismes, en 1/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExchangeRates {
    pub forced: f64,
    pub free: f64,
    pub conduction: f64,
}

impl ExchangeRates {
    /// `1/τ = 4 h/(ρ c_p D)` avec `h = max(h_forcé, h_libre, h_conduction)`.
    pub fn inverse_time(&self) -> f64 {
        self.forced.max(self.free).max(self.conduction)
    }
}

impl<E: Eos + ?Sized> IsothermalGas<'_, E> {
    /// Inverses des temps d'échange d'un côté de maille à l'état `state` (pression `p⁰`,
    /// température `T_réf + θ⁰`) avec le débit `ṁ⁰` du port.
    ///
    /// - forcé, analogie de Chilton-Colburn avec le frottement du noyau `St = (λ/8) Pr^(−2/3)` :
    ///   `1/τ = g(ṁ) Pr^(−2/3) / (2 A ρ D)`, `g = λ|ṁ|/η²` ;
    /// - convection libre turbulente, McAdams : `Nu = 0,13 Ra^(1/3)`,
    ///   `Ra = g₀ β |θ⁰| D³ Pr / ν²` ;
    /// - conduction pure, `Nu = 5,783`.
    ///
    /// Pour les deux derniers, `1/τ = 4 Nu k/(ρ c_p D²)` avec `k = μ c_p / Pr`.
    pub fn exchange_rates(
        &self,
        cell: &PipeCell,
        state: &EosState,
        offset_k: f64,
        mass_flow_kg_s: f64,
    ) -> Result<ExchangeRates, ElementError> {
        let rho = state.values.density_kg_m3;
        let mu: f64 = self.dynamic_viscosity(rho)?;
        let d = cell.diameter_m;
        let area = cross_section(d);
        let forced = if reynolds(mass_flow_kg_s, d, mu) > FORCED_CONVECTION_REYNOLDS {
            let weight = darcy_mass_weight(mass_flow_kg_s, d, cell.roughness_m, mu, cell.friction)?
                / cell.efficiency.powi(2);
            weight * GAS_PRANDTL.powf(-2.0 / 3.0) / (2.0 * area * rho * d)
        } else {
            0.0
        };
        let nusselt_rate = 4.0 * mu / (GAS_PRANDTL * rho * d * d);
        let beta = (state.density_gradient.temperature / rho).abs();
        let nu = mu / rho;
        let rayleigh =
            STANDARD_GRAVITY_M_S2 * beta * offset_k.abs() * d.powi(3) * GAS_PRANDTL / (nu * nu);
        let rates = ExchangeRates {
            forced,
            free: FREE_CONVECTION_COEFFICIENT * rayleigh.cbrt() * nusselt_rate,
            conduction: CONDUCTION_NUSSELT * nusselt_rate,
        };
        if ![rates.forced, rates.free, rates.conduction]
            .into_iter()
            .all(|rate| rate.is_finite() && rate >= 0.0)
            || rates.inverse_time() <= 0.0
        {
            return Err(ElementError::InvalidParameter("gas-wall exchange time"));
        }
        Ok(rates)
    }

    /// Réponse en température d'un côté de maille sur un étage de durée écoulée `elapsed_s`
    /// depuis l'état accepté `(pressure_pa, θ⁰)`. `time_factor` multiplie le temps d'échange
    /// calculé (essais de sensibilité ; 1 par défaut, `∞` adiabatique, 0 isotherme).
    /// Rend aussi le temps d'échange retenu, en s.
    pub(crate) fn thermal_response(
        &self,
        cell: &PipeCell,
        pressure_pa: f64,
        offset_k: f64,
        mass_flow_kg_s: f64,
        elapsed_s: f64,
        time_factor: f64,
    ) -> Result<(ThermalResponse, f64), ElementError> {
        let t = self.temperature().kelvin() + offset_k;
        let state = self.isentropic_state(pressure_pa, t)?;
        let kappa = temperature_slope(&state, t);
        // κ′ along the isentrope by a forward difference: one more EOS state per stage.
        let h = pressure_pa * f64::EPSILON.cbrt();
        let shifted = t + kappa * h;
        let next = self.isentropic_state(pressure_pa + h, shifted)?;
        let kappa_slope = (temperature_slope(&next, shifted) - kappa) / h;
        let tau = time_factor
            / self
                .exchange_rates(cell, &state, offset_k, mass_flow_kg_s)?
                .inverse_time();
        let (e, g) = relaxation_weights(elapsed_s, tau);
        let response = ThermalResponse {
            pressure_pa,
            offset_k: e * offset_k,
            linear_k_pa: g * kappa,
            quadratic_k_pa2: 0.5 * g * kappa_slope,
        };
        if ![
            response.offset_k,
            response.linear_k_pa,
            response.quadratic_k_pa2,
        ]
        .into_iter()
        .all(f64::is_finite)
            || tau.is_nan()
        {
            return Err(ElementError::InvalidParameter(
                "thermal relaxation response",
            ));
        }
        Ok((response, tau))
    }

    /// Masse volumique de stockage `ρ(p, T_réf + θ(p))`.
    ///
    /// Avec une table isotherme liée, la valeur est `ρ_table(p) + [ρ(p, T_réf + θ) − ρ(p, T_réf)]`
    /// (deux états de l'EOS) ; sans table, un seul état. Lorsque `θ(p)` vaut exactement zéro,
    /// la valeur est au bit près celle du stockage isotherme. La pente est
    /// `(∂ρ/∂p)_T + (∂ρ/∂T)_p dθ/dp` ; la courbure, demandée seulement au second ordre,
    /// est une différence centrée de cette pente.
    pub(crate) fn relaxed_density<R: Real>(
        &self,
        pressure: R,
        response: &ThermalResponse,
    ) -> Result<R, ElementError> {
        let tabulated = self.table.is_some();
        let reference = self.temperature().kelvin();
        // Value and slope of ρ(p, T_réf + θ(p)), less ρ(p, T_réf) with a table.
        let correction = |pa: f64| -> Result<(f64, f64), ElementError> {
            let (theta, theta_slope) = response.offset(pa);
            if !(theta.is_finite() && theta.abs() <= MAX_TEMPERATURE_OFFSET_K) {
                return Err(ElementError::InvalidParameter(
                    "gas temperature offset outside the storage model",
                ));
            }
            let warm = self.isentropic_state(pa, reference + theta)?;
            let gradient = warm.density_gradient;
            if !tabulated {
                return Ok((
                    warm.values.density_kg_m3,
                    gradient.pressure + gradient.temperature * theta_slope,
                ));
            }
            if theta == 0.0 {
                return Ok((0.0, gradient.temperature * theta_slope));
            }
            let cold = self.isentropic_state(pa, reference)?;
            Ok((
                warm.values.density_kg_m3 - cold.values.density_kg_m3,
                (gradient.pressure - cold.density_gradient.pressure)
                    + gradient.temperature * theta_slope,
            ))
        };
        let p = pressure.value();
        let (value, slope) = correction(p)?;
        let lifted = pressure.try_map_unary_with_curvature(value, slope, || {
            let h = p * f64::EPSILON.cbrt();
            Ok::<f64, ElementError>((correction(p + h)?.1 - correction(p - h)?.1) / (2.0 * h))
        })?;
        let density = if tabulated {
            self.density_only(pressure)? + lifted
        } else {
            lifted
        };
        let check = density.value();
        if !(check.is_finite() && check > 0.0) {
            return Err(ElementError::InvalidParameter("relaxed storage density"));
        }
        Ok(density)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        elements::pipe::PipeFriction,
        gas::{
            composition::{Component, Composition},
            eos::{Gerg2008, IdealGas},
            table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
        },
        options::FrictionLaw,
        real::Dual,
        units::Temperature,
    };

    fn line() -> PipeCell {
        PipeCell {
            length_m: 50.0,
            diameter_m: 0.5,
            roughness_m: 1e-5,
            elevation_change_m: 0.0,
            efficiency: 1.0,
            friction: PipeFriction::Dynamic(FrictionLaw::ColebrookWhite),
        }
    }

    #[test]
    fn weights_reach_both_limits() {
        assert_eq!(relaxation_weights(1.0, f64::INFINITY), (1.0, 1.0));
        assert_eq!(relaxation_weights(1.0, 0.0), (0.0, 0.0));
        let (e, g) = relaxation_weights(1e-9, 1.0);
        assert!((e - (1.0 - 1e-9)).abs() < 1e-15 && (g - (1.0 - 0.5e-9)).abs() < 1e-15);
        let (e, g) = relaxation_weights(100.0, 1.0);
        assert!(e < 1e-40 && (g - 0.01).abs() < 1e-15);
    }

    #[test]
    fn methane_exchange_times_at_70_bar() {
        let methane = Composition::pure(Component::Methane);
        let t = Temperature::from_kelvin(288.15).unwrap();
        let gas = IsothermalGas::new(&Gerg2008, &methane, t);
        let state = gas.isentropic_state(70e5, t.kelvin()).unwrap();
        let rho = state.values.density_kg_m3;
        let cp = state.values.cp_j_kg_k;
        let cell = line();
        let tau = |flow: f64, offset: f64| {
            let rates = gas.exchange_rates(&cell, &state, offset, flow).unwrap();
            (rates.inverse_time().recip(), rates)
        };
        let (flowing, rates) = tau(20.0, 0.0);
        let (still, _) = tau(0.0, 0.0);
        let (natural, _) = tau(0.0, 1.0);
        eprintln!(
            "CH₄ 70 bar DN500: ρ = {rho:.2}, cp = {cp:.1}; τ forcé 20 kg/s = {flowing:.1} s \
             (h = {:.0} W/m²K), τ libre θ = 1 K = {natural:.0} s, τ conduction = {still:.0} s",
            rates.forced * rho * cp * cell.diameter_m / 4.0
        );
        // Forced convection: tens of seconds; free convection: about ten minutes;
        // conduction alone: about ten hours.
        assert!((20.0..120.0).contains(&flowing), "{flowing}");
        assert!((300.0..3000.0).contains(&natural), "{natural}");
        assert!((2e4..1e5).contains(&still), "{still}");
    }

    #[test]
    fn relaxed_density_matches_the_isothermal_one_at_zero_offset_and_differentiates() {
        let methane = Composition::pure(Component::Methane);
        let t = Temperature::from_kelvin(288.15).unwrap();
        let table = GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: GridAxis::new(1e5, 25e6, 241).unwrap(),
                temperature: TemperatureGrid::Isothermal(t),
                sources: vec![methane],
                simplex_degree: 0,
            },
        )
        .unwrap();
        let direct = IsothermalGas::new(&Gerg2008, &methane, t);
        let tabulated = IsothermalGas::new(&Gerg2008, &methane, t)
            .with_table(&table, &[1.0])
            .unwrap();
        let p0 = 70e5;
        for gas in [&direct, &tabulated] {
            let (response, _) = gas
                .thermal_response(&line(), p0, 0.0, 20.0, 1.0, f64::INFINITY)
                .unwrap();
            // A steady point stays steady, bit for bit.
            let at_rest: f64 = gas.relaxed_density(p0, &response).unwrap();
            assert_eq!(at_rest.to_bits(), gas.density_only(p0).unwrap().to_bits());
            // Adiabatic limit: slope 1/c_s².
            let rho = gas
                .relaxed_density(Dual::<1>::variable(p0, 0), &response)
                .unwrap();
            let c_s = gas
                .isentropic_state(p0, t.kelvin())
                .unwrap()
                .values
                .speed_of_sound_m_s;
            assert!((rho.gradient()[0] * c_s * c_s - 1.0).abs() < 1e-8);
            // Analytic slope against the value.
            let p = 72e5;
            let h = 50.0;
            let value = |x: f64| -> f64 { gas.relaxed_density(x, &response).unwrap() };
            let fd = (value(p + h) - value(p - h)) / (2.0 * h);
            let ad = gas
                .relaxed_density(Dual::<1>::variable(p, 0), &response)
                .unwrap()
                .gradient()[0];
            assert!((fd / ad - 1.0).abs() < 1e-6, "{fd} vs {ad}");
        }
        // Isothermal limit: τ = 0 leaves θ = 0 and the isothermal slope.
        let (response, _) = direct
            .thermal_response(&line(), p0, 3.0, 20.0, 1.0, 0.0)
            .unwrap();
        let rho = direct
            .relaxed_density(Dual::<1>::variable(71e5, 0), &response)
            .unwrap();
        let iso = direct.density_only(Dual::<1>::variable(71e5, 0)).unwrap();
        assert_eq!(rho.value().to_bits(), iso.value().to_bits());
        assert_eq!(rho.gradient()[0].to_bits(), iso.gradient()[0].to_bits());
    }

    #[test]
    fn ideal_gas_quadratic_response_follows_the_power_law_isentrope() {
        let methane = Composition::pure(Component::Methane);
        let (cp, r) = (2_200.0, 500.0);
        let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
        let t0 = 288.15;
        let gas = IsothermalGas::new(&eos, &methane, Temperature::from_kelvin(t0).unwrap());
        let p0 = 70e5;
        let (response, _) = gas
            .thermal_response(&line(), p0, 0.0, 20.0, 1.0, f64::INFINITY)
            .unwrap();
        for p in [69e5, 71e5] {
            let exact = t0 * (p / p0).powf(r / cp) - t0;
            let (theta, _) = response.offset(p);
            // Second order in Δp/p: the third-order remainder a(a−1)(a−2)x³/6, a = R/c_p,
            // x = 1/70, is 4.7·10⁻⁵ of θ at 1 bar.
            assert!((theta / exact - 1.0).abs() < 6e-5, "{theta} vs {exact}");
        }
    }
}
