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
//! l'état accepté `(p⁰, θ⁰)`, l'étage emploie
//!
//! ```text
//! E = exp(−Δt/τ)   G = (1 − E) τ/Δt
//! θ(p) = E θ⁰ + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
//! ```
//!
//! avec `κ`, `κ′ = dκ/dp` le long de l'isentrope et `τ` évalués une fois par étage à l'état
//! accepté. Pour une rampe linéaire de pression, `E θ⁰ + G κ (p − p⁰)` est exact à `κ`
//! constant ; le terme en `κ′` ne l'est que pour `Δt ≪ τ` (coefficient exact `(1 − G) τ/Δt`,
//! qui tend vers `τ/Δt` et non `½ τ/Δt` pour `Δt ≫ τ`), écart d'ordre deux en `Δp`. `τ → ∞` donne l'isentrope (célérité `c_s`), `τ → 0` l'isotherme (`c_T`).
//! Voir `docs/science/model/02-pipe.md` (stockage à relaxation thermique).

use super::isentropic::temperature_slope;
use super::{ElementError, IsothermalGas, PipeCell, STANDARD_GRAVITY_M_S2, cross_section};
use crate::{
    elements::friction::{darcy_mass_weight, reynolds},
    gas::{
        eos::{Eos, EosState},
        thermal_row::{
            DENSITY_GAP, KAPPA, KAPPA_T, LINE_SPACING_K, LINES, QUANTITIES, RHO_T, RHO_TT,
            ThermalRow,
        },
    },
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

/// Plus grand écart `|θ|` lu sur les lignes thermiques de la table liée, distantes de 1 K ;
/// au-delà, l'EOS est appelée. Entre deux lignes, la correction de stockage est l'interpolant
/// cubique d'Hermite en température de `D = ρ(p, T_j) − ρ(p, T_réf)` et de `(∂ρ/∂T)_p` ; près
/// d'une ligne, son développement d'ordre deux. Au méthane GERG de 20 à 100 bar, l'écart à la
/// forme exacte reste sous 5·10⁻⁹ de la masse volumique sur tout le domaine (essai
/// `tabulated_relaxation_against_the_eos`), sous la tolérance relative de Newton (10⁻⁸).
pub const TABULATED_OFFSET_LIMIT_K: f64 = LINES as f64 * LINE_SPACING_K;

/// Distance à la ligne thermique la plus proche en deçà de laquelle correction et réponse
/// sont développées autour de cette seule ligne (second ordre en `δ` pour la correction,
/// premier pour la réponse), au coût d'une ligne. Le reste d'ordre trois vaut environ
/// `6·10⁻⁷ (δ/1 K)³` de la masse volumique : 4,8·10⁻⁹ à cette distance.
pub const NEAR_LINE_K: f64 = 0.2;

/// Demi-largeur relative `|p − p⁰|/p⁰` du domaine où la correction de stockage d'un étage
/// est lue sur son développement ; au-delà, la forme exacte est évaluée. Le reste d'ordre
/// trois du développement vaut environ `0,3 (Δp/p⁰)³` de la masse volumique au méthane GERG
/// de 20 à 100 bar (essai `expansion_error_against_the_exact_correction`) : 8,5·10⁻⁹ à cette
/// distance, sous la tolérance relative de Newton (10⁻⁸), si bien que la forme développée
/// est indiscernable de la forme exacte à la précision de la résolution. Voir
/// `docs/science/model/02-pipe.md`.
pub const EXPANSION_RADIUS: f64 = 3e-3;

/// Développement d'ordre deux, autour de `p⁰`, de la correction de stockage d'un étage
/// `C(p) = ρ(p, T_réf + θ(p)) − ρ(p, T_réf)` lue par l'EOS : valeur et pente exactes en `p⁰`,
/// courbure par différence avant de la pente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CorrectionExpansion {
    value: f64,
    slope: f64,
    curvature: f64,
    radius_pa: f64,
}

impl CorrectionExpansion {
    const ZERO: Self = Self {
        value: 0.0,
        slope: 0.0,
        curvature: 0.0,
        radius_pa: f64::INFINITY,
    };

    /// Valeur, pente et courbure du polynôme à l'écart `dp = p − p⁰`, ou `None` hors du
    /// domaine de confiance.
    #[inline]
    fn at(&self, dp: f64) -> Option<(f64, f64, f64)> {
        (dp.abs() <= self.radius_pa).then_some((
            self.value + dp * (self.slope + 0.5 * self.curvature * dp),
            self.slope + self.curvature * dp,
            self.curvature,
        ))
    }
}

/// Réponse en température d'un côté de maille au cours d'un étage implicite :
/// `θ(p) = offset + linear (p − p⁰) + quadratic (p − p⁰)²`, avec, pour une table isotherme
/// liée, le développement de la correction de stockage qu'elle entraîne.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalResponse {
    pressure_pa: f64,
    offset_k: f64,
    linear_k_pa: f64,
    quadratic_k_pa2: f64,
    expansion: Option<CorrectionExpansion>,
    /// La correction de stockage se lit sur la ligne thermique de la table liée.
    tabulated: bool,
}

impl ThermalResponse {
    /// Écart figé `θ`, sans réponse à la pression : état accepté ou contrôle de reprise.
    pub(crate) fn frozen(pressure_pa: f64, offset_k: f64) -> Self {
        Self {
            pressure_pa,
            offset_k,
            linear_k_pa: 0.0,
            quadratic_k_pa2: 0.0,
            expansion: None,
            tabulated: false,
        }
    }

    /// Equal tabulated pressure responses, including the signs of zero coefficients.
    /// Keep exact and expanded EOS corrections on their own evaluation path.
    pub(crate) fn same_tabulated_response(&self, other: &Self) -> bool {
        self.tabulated
            && other.tabulated
            && self.expansion.is_none()
            && other.expansion.is_none()
            && self.pressure_pa.to_bits() == other.pressure_pa.to_bits()
            && self.offset_k.to_bits() == other.offset_k.to_bits()
            && self.linear_k_pa.to_bits() == other.linear_k_pa.to_bits()
            && self.quadratic_k_pa2.to_bits() == other.quadratic_k_pa2.to_bits()
    }

    /// Vrai si `θ(p)` est identiquement nul : la masse volumique est alors l'isotherme.
    fn vanishes(&self) -> bool {
        self.offset_k == 0.0 && self.linear_k_pa == 0.0 && self.quadratic_k_pa2 == 0.0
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
        self.exchange_rates_at(
            cell,
            state.values.density_kg_m3,
            state.density_gradient.temperature,
            offset_k,
            mass_flow_kg_s,
        )
    }

    /// Même calcul à partir de `ρ` et `(∂ρ/∂T)_p`.
    fn exchange_rates_at(
        &self,
        cell: &PipeCell,
        rho: f64,
        rho_t: f64,
        offset_k: f64,
        mass_flow_kg_s: f64,
    ) -> Result<ExchangeRates, ElementError> {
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
        let beta = (rho_t / rho).abs();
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
        let rates = self.exchange_rates(cell, &state, offset_k, mass_flow_kg_s)?;
        stage_response(
            pressure_pa,
            offset_k,
            0.0,
            kappa,
            kappa_slope,
            time_factor / rates.inverse_time(),
            elapsed_s,
            false,
        )
    }

    /// Réponse d'un côté de maille en thermique couplée, avec l'échange du modèle thermique
    /// de l'étude. L'écart `θ⁰` est rapporté à la température de ce gaz, celle des lots de
    /// l'étage : nul après un pas accepté, dont le transport a déjà porté le travail et
    /// l'échange, celui de l'étage intermédiaire pour l'étage BDF. Le gaz relaxe vers la paroi
    /// ou le sol, d'écart `wall_offset_k`, avec le coefficient `transfer_w_m2_k` rapporté à la
    /// surface interne : `τ = ρ c_p D/(4 U)`, `ρ` et `c_p` à `(p⁰, T + θ⁰)`. `U = 0` donne
    /// l'adiabatique (`E = G = 1`). Rend aussi le temps d'échange retenu, en s.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn coupled_response(
        &self,
        cell: &PipeCell,
        pressure_pa: f64,
        offset_k: f64,
        wall_offset_k: f64,
        transfer_w_m2_k: f64,
        elapsed_s: f64,
    ) -> Result<(ThermalResponse, f64), ElementError> {
        if !(transfer_w_m2_k.is_finite() && transfer_w_m2_k >= 0.0 && wall_offset_k.is_finite())
        {
            return Err(ElementError::InvalidParameter("coupled gas-wall exchange"));
        }
        let t = self.storage_temperature().kelvin() + offset_k;
        let state = self.isentropic_state(pressure_pa, t)?;
        let kappa = temperature_slope(&state, t);
        let h = pressure_pa * f64::EPSILON.cbrt();
        let shifted = t + kappa * h;
        let next = self.isentropic_state(pressure_pa + h, shifted)?;
        let kappa_slope = (temperature_slope(&next, shifted) - kappa) / h;
        let tau = if transfer_w_m2_k == 0.0 {
            f64::INFINITY
        } else {
            state.values.density_kg_m3 * state.values.cp_j_kg_k * cell.diameter_m
                / (4.0 * transfer_w_m2_k)
        };
        stage_response(
            pressure_pa,
            offset_k,
            wall_offset_k,
            kappa,
            kappa_slope,
            tau,
            elapsed_s,
            false,
        )
    }

    /// Ligne thermique de la table liée, si elle a été calculée avec la même EOS, la même
    /// composition et la même température que ce gaz.
    fn thermal_row(&self) -> Option<&ThermalRow> {
        let (table, _) = self.table?;
        let row = table.thermal_row(self.eos)?;
        (row.source.is_some()
            && row.source == self.eos.specification()
            && row.composition == *self.composition
            && row.temperature_k == self.temperature().kelvin())
        .then_some(row)
    }

    /// Réponse de l'étage lue sur les lignes thermiques, sans EOS. À moins de
    /// `NEAR_LINE_K` de la ligne `j` la plus proche, développement au premier ordre en
    /// `δ = θ⁰ − θ_j` : `κ = κ_j(p⁰) + κ_T δ`, `κ′ = ∂κ/∂p + κ ∂κ/∂T` avec
    /// `∂κ/∂p = κ_p + κ_pT δ`, `ρ = ρ_table + D_j + ρ_T δ + ½ ρ_TT δ²` et
    /// `(∂ρ/∂T)_p = ρ_T + ρ_TT δ` pour le temps d'échange. Plus loin, `κ`, `∂κ/∂T`, `∂κ/∂p`,
    /// `D` et `(∂ρ/∂T)_p` sont interpolés en température entre les deux lignes qui encadrent
    /// `θ⁰` par des polynômes cubiques d'Hermite. `None` sans ligne, hors de son axe ou pour
    /// `|θ⁰| > TABULATED_OFFSET_LIMIT_K`.
    pub(crate) fn tabulated_response(
        &self,
        cell: &PipeCell,
        pressure_pa: f64,
        offset_k: f64,
        mass_flow_kg_s: f64,
        elapsed_s: f64,
        time_factor: f64,
    ) -> Result<Option<(ThermalResponse, f64)>, ElementError> {
        if offset_k.is_nan() || offset_k.abs() > TABULATED_OFFSET_LIMIT_K {
            return Ok(None);
        }
        let Some((row, position)) = self
            .thermal_row()
            .and_then(|row| Some((row, row.hermite(pressure_pa)?)))
        else {
            return Ok(None);
        };
        let (j, delta) = nearest_line(offset_k);
        let all = [DENSITY_GAP, RHO_T, RHO_TT, KAPPA, KAPPA_T];
        let (kappa, kappa_slope, rho_gap, rho_t) = if delta.abs() <= NEAR_LINE_K {
            let Some(point) = row.at(self.eos, j, &position, &all) else {
                return Ok(None);
            };
            let [v, d] = [point.value, point.slope];
            let kappa = v[KAPPA] + v[KAPPA_T] * delta;
            (
                kappa,
                d[KAPPA] + d[KAPPA_T] * delta + kappa * v[KAPPA_T],
                v[DENSITY_GAP] + delta * (v[RHO_T] + 0.5 * v[RHO_TT] * delta),
                v[RHO_T] + v[RHO_TT] * delta,
            )
        } else {
            let (k, s) = bracketing_lines(offset_k);
            let (Some(low), Some(high)) = (
                row.at(self.eos, k, &position, &all),
                row.at(self.eos, k + 1, &position, &all),
            ) else {
                return Ok(None);
            };
            let weights = TemperatureHermite::new(s);
            let across = |a: [f64; QUANTITIES], b: [f64; QUANTITIES], q: usize, dq: usize| {
                weights.interpolate([a[q], a[dq]], [b[q], b[dq]])
            };
            let (kappa, kappa_t) = across(low.value, high.value, KAPPA, KAPPA_T);
            let (kappa_p, _) = across(low.slope, high.slope, KAPPA, KAPPA_T);
            let (gap, rho_t) = across(low.value, high.value, DENSITY_GAP, RHO_T);
            (kappa, kappa_p + kappa * kappa_t, gap, rho_t)
        };
        let rho = self.density_only(pressure_pa)? + rho_gap;
        let rates = self.exchange_rates_at(cell, rho, rho_t, offset_k, mass_flow_kg_s)?;
        stage_response(
            pressure_pa,
            offset_k,
            0.0,
            kappa,
            kappa_slope,
            time_factor / rates.inverse_time(),
            elapsed_s,
            true,
        )
        .map(Some)
    }

    /// Correction de stockage `C(p) = ρ(p, T_réf + θ(p)) − ρ(p, T_réf)` lue sur les lignes
    /// thermiques, avec ses dérivées totales en `p`. À moins de `NEAR_LINE_K` de la ligne `j`
    /// la plus proche, `C = D_j + ρ_T δ + ½ ρ_TT δ²`, `δ = θ − θ_j` ; plus loin, interpolant
    /// cubique d'Hermite en température de `D` et `(∂ρ/∂T)_p` entre les deux lignes qui
    /// encadrent `θ`. `None` hors de l'axe ou pour `|θ(p)| > TABULATED_OFFSET_LIMIT_K`.
    fn tabulated_correction(
        &self,
        response: &ThermalResponse,
        pressure_pa: f64,
    ) -> Option<(f64, f64, f64)> {
        let (theta, theta_slope) = response.offset(pressure_pa);
        if theta.is_nan() || theta.abs() > TABULATED_OFFSET_LIMIT_K {
            return None;
        }
        let row = self.table?.0.thermal_row(self.eos)?;
        let position = row.hermite(pressure_pa)?;
        let theta_curvature = 2.0 * response.quadratic_k_pa2;
        let (j, delta) = nearest_line(theta);
        if delta.abs() <= NEAR_LINE_K {
            // The reference line has D = 0: its density gap is not read.
            let point = if j == 0 {
                row.at(self.eos, j, &position, &[RHO_T, RHO_TT])?
            } else {
                row.at(self.eos, j, &position, &[DENSITY_GAP, RHO_T, RHO_TT])?
            };
            let [v, d, c] = [point.value, point.slope, point.curvature];
            let (a, a1, a2) = (v[RHO_T], d[RHO_T], c[RHO_T]);
            let (b, b1, b2) = (0.5 * v[RHO_TT], 0.5 * d[RHO_TT], 0.5 * c[RHO_TT]);
            // C = D + δ (a + b δ), with D, a and b functions of p and δ′ = θ′.
            return Some((
                v[DENSITY_GAP] + delta * (a + b * delta),
                d[DENSITY_GAP]
                    + a1 * delta
                    + a * theta_slope
                    + b1 * delta * delta
                    + 2.0 * b * delta * theta_slope,
                c[DENSITY_GAP]
                    + a2 * delta
                    + 2.0 * a1 * theta_slope
                    + a * theta_curvature
                    + b2 * delta * delta
                    + 4.0 * b1 * delta * theta_slope
                    + 2.0 * b * (theta_slope * theta_slope + delta * theta_curvature),
            ));
        }
        let (k, s) = bracketing_lines(theta);
        let pair = [DENSITY_GAP, RHO_T];
        let low = row.at(self.eos, k, &position, &pair)?;
        let high = row.at(self.eos, k + 1, &position, &pair)?;
        let weights = TemperatureHermite::new(s);
        // H(p, θ) interpolates D and (∂ρ/∂T)_p across the two lines, each a function of p.
        let across = |a: [f64; QUANTITIES], b: [f64; QUANTITIES]| {
            weights.interpolate([a[DENSITY_GAP], a[RHO_T]], [b[DENSITY_GAP], b[RHO_T]])
        };
        let (h, h_t) = across(low.value, high.value);
        let (h_p, h_pt) = across(low.slope, high.slope);
        let (h_pp, _) = across(low.curvature, high.curvature);
        let h_tt = weights.second(
            [low.value[DENSITY_GAP], low.value[RHO_T]],
            [high.value[DENSITY_GAP], high.value[RHO_T]],
        );
        Some((
            h,
            h_p + h_t * theta_slope,
            h_pp + 2.0 * h_pt * theta_slope
                + h_tt * theta_slope * theta_slope
                + h_t * theta_curvature,
        ))
    }
}

/// Ligne `j` la plus proche de l'écart `θ` et la distance `δ = θ − j Δ` à cette ligne.
fn nearest_line(offset_k: f64) -> (i32, f64) {
    let j = (offset_k / LINE_SPACING_K).round() as i32;
    (j, offset_k - f64::from(j) * LINE_SPACING_K)
}

/// Lignes `k` et `k + 1` qui encadrent l'écart `θ = (k + s) Δ`, `s ∈ [0, 1]`.
fn bracketing_lines(offset_k: f64) -> (i32, f64) {
    let k = ((offset_k / LINE_SPACING_K).floor() as i32).clamp(-(LINES as i32), LINES as i32 - 1);
    (k, offset_k / LINE_SPACING_K - f64::from(k))
}

/// Polynôme cubique d'Hermite en température entre deux lignes distantes de `Δ`, à la
/// coordonnée réduite `s` : valeur et dérivées à partir des valeurs et des dérivées en
/// température aux deux lignes.
struct TemperatureHermite {
    basis: [f64; 4],
    first: [f64; 4],
    second: [f64; 4],
}

impl TemperatureHermite {
    fn new(s: f64) -> Self {
        let (s2, s3) = (s * s, s * s * s);
        Self {
            basis: [2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, -2.0 * s3 + 3.0 * s2, s3 - s2],
            first: [
                6.0 * s2 - 6.0 * s,
                3.0 * s2 - 4.0 * s + 1.0,
                -6.0 * s2 + 6.0 * s,
                3.0 * s2 - 2.0 * s,
            ],
            second: [12.0 * s - 6.0, 6.0 * s - 4.0, -12.0 * s + 6.0, 6.0 * s - 2.0],
        }
    }

    fn combine(weights: [f64; 4], [f0, d0]: [f64; 2], [f1, d1]: [f64; 2]) -> f64 {
        let step = LINE_SPACING_K;
        weights[0] * f0 + weights[1] * step * d0 + weights[2] * f1 + weights[3] * step * d1
    }

    /// Valeur et dérivée en température.
    fn interpolate(&self, low: [f64; 2], high: [f64; 2]) -> (f64, f64) {
        (
            Self::combine(self.basis, low, high),
            Self::combine(self.first, low, high) / LINE_SPACING_K,
        )
    }

    /// Dérivée seconde en température.
    fn second(&self, low: [f64; 2], high: [f64; 2]) -> f64 {
        Self::combine(self.second, low, high) / (LINE_SPACING_K * LINE_SPACING_K)
    }
}

/// Réponse d'un étage à partir de `κ`, `κ′` et `τ` évalués à l'état accepté.
///
/// `wall_offset_k` est l'écart de la température vers laquelle le gaz relaxe, nul pour une
/// paroi tenue à la température du gaz de référence : `θ(p⁰) = E θ⁰ + (1 − E) θ_paroi`.
#[allow(clippy::too_many_arguments)]
fn stage_response(
    pressure_pa: f64,
    offset_k: f64,
    wall_offset_k: f64,
    kappa: f64,
    kappa_slope: f64,
    tau: f64,
    elapsed_s: f64,
    tabulated: bool,
) -> Result<(ThermalResponse, f64), ElementError> {
    let (e, g) = relaxation_weights(elapsed_s, tau);
    let relaxed = if wall_offset_k == 0.0 {
        e * offset_k
    } else {
        e * offset_k + (1.0 - e) * wall_offset_k
    };
    let response = ThermalResponse {
        pressure_pa,
        offset_k: relaxed,
        linear_k_pa: g * kappa,
        quadratic_k_pa2: 0.5 * g * kappa_slope,
        expansion: None,
        tabulated,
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

impl<E: Eos + ?Sized> IsothermalGas<'_, E> {
    /// Masse volumique de stockage `ρ(p, T_réf + θ(p))`.
    ///
    /// Avec une table isotherme liée, la valeur est `ρ_table(p) + [ρ(p, T_réf + θ) − ρ(p, T_réf)]`
    /// (deux états de l'EOS) ; sans table, un seul état. Lorsque `θ(p)` vaut exactement zéro,
    /// la valeur est au bit près celle du stockage isotherme. La pente est
    /// `(∂ρ/∂p)_T + (∂ρ/∂T)_p dθ/dp` ; la courbure, demandée seulement au second ordre,
    /// est une différence centrée de cette pente.
    ///
    /// Une réponse munie d'un développement ([`Self::expand_correction`]) lit la correction sur
    /// celui-ci, sans EOS, tant que `|p − p⁰| ≤ EXPANSION_RADIUS p⁰`, et la forme exacte
    /// au-delà. Valeur, pente et courbure sont alors celles du même polynôme.
    pub(crate) fn relaxed_density<R: Real>(
        &self,
        pressure: R,
        response: &ThermalResponse,
    ) -> Result<R, ElementError> {
        let tabulated = self.table.is_some();
        let p = pressure.value();
        let expanded = response
            .expansion
            .and_then(|expansion| expansion.at(p - response.pressure_pa));
        let from_row = response
            .tabulated
            .then(|| self.tabulated_correction(response, p))
            .flatten();
        let lifted = if let Some((value, slope, curvature)) = from_row.or(expanded) {
            // Same admissible offsets as the exact form.
            self.checked_offset(response, p)?;
            if value == 0.0 && slope == 0.0 && curvature == 0.0 {
                return self.checked_density(self.density_only(pressure)?);
            }
            pressure.map_unary(value, slope, curvature)
        } else {
            let (value, slope) = self.exact_correction(response, p)?;
            pressure.try_map_unary_with_curvature(value, slope, || {
                let h = p * f64::EPSILON.cbrt();
                Ok::<f64, ElementError>(
                    (self.exact_correction(response, p + h)?.1
                        - self.exact_correction(response, p - h)?.1)
                        / (2.0 * h),
                )
            })?
        };
        let density = if tabulated {
            self.density_only(pressure)? + lifted
        } else {
            lifted
        };
        self.checked_density(density)
    }

    fn checked_density<R: Real>(&self, density: R) -> Result<R, ElementError> {
        let check = density.value();
        if !(check.is_finite() && check > 0.0) {
            return Err(ElementError::InvalidParameter("relaxed storage density"));
        }
        Ok(density)
    }

    /// `θ(p)` et `dθ/dp`, refusés hors du domaine du modèle de stockage.
    fn checked_offset(
        &self,
        response: &ThermalResponse,
        pressure_pa: f64,
    ) -> Result<(f64, f64), ElementError> {
        let (theta, theta_slope) = response.offset(pressure_pa);
        if !(theta.is_finite() && theta.abs() <= MAX_TEMPERATURE_OFFSET_K) {
            return Err(ElementError::InvalidParameter(
                "gas temperature offset outside the storage model",
            ));
        }
        Ok((theta, theta_slope))
    }

    /// Valeur et pente exactes de `ρ(p, T_réf + θ(p))`, moins `ρ(p, T_réf)` avec une table :
    /// un état de l'EOS, deux avec une table lorsque `θ(p) ≠ 0`.
    fn exact_correction(
        &self,
        response: &ThermalResponse,
        pressure_pa: f64,
    ) -> Result<(f64, f64), ElementError> {
        let (theta, theta_slope) = self.checked_offset(response, pressure_pa)?;
        let reference = self.storage_temperature().kelvin();
        let warm = self.isentropic_state(pressure_pa, reference + theta)?;
        let gradient = warm.density_gradient;
        if self.table.is_none() {
            return Ok((
                warm.values.density_kg_m3,
                gradient.pressure + gradient.temperature * theta_slope,
            ));
        }
        if theta == 0.0 {
            return Ok((0.0, gradient.temperature * theta_slope));
        }
        let cold = self.isentropic_state(pressure_pa, reference)?;
        Ok((
            warm.values.density_kg_m3 - cold.values.density_kg_m3,
            (gradient.pressure - cold.density_gradient.pressure)
                + gradient.temperature * theta_slope,
        ))
    }

    /// Munit la réponse d'un étage du développement de sa correction de stockage, avec une
    /// table isotherme liée. Valeur et pente sont exactes en `p⁰` ; la courbure est la
    /// différence avant des pentes exactes en `p⁰` et `p⁰ + h`, `h = p⁰ ε^(1/3)`. Trois ou
    /// quatre états de l'EOS par réponse, aucun si `θ(p)` est identiquement nul. Sans table,
    /// la forme exacte ne demande qu'un état par évaluation, autant que la masse volumique
    /// isotherme elle-même : la réponse est rendue telle quelle.
    pub(crate) fn expand_correction(
        &self,
        mut response: ThermalResponse,
    ) -> Result<ThermalResponse, ElementError> {
        if self.table.is_none() {
            return Ok(response);
        }
        if response.vanishes() {
            response.expansion = Some(CorrectionExpansion::ZERO);
            return Ok(response);
        }
        let p0 = response.pressure_pa;
        let (value, slope) = self.exact_correction(&response, p0)?;
        let h = p0 * f64::EPSILON.cbrt();
        let curvature = (self.exact_correction(&response, p0 + h)?.1 - slope) / h;
        let expansion = CorrectionExpansion {
            value,
            slope,
            curvature,
            radius_pa: EXPANSION_RADIUS * p0,
        };
        if ![value, slope, curvature, expansion.radius_pa]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(ElementError::InvalidParameter(
                "thermal relaxation storage expansion",
            ));
        }
        response.expansion = Some(expansion);
        Ok(response)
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

    fn methane_table(t: Temperature) -> GasTable {
        GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: GridAxis::new(1e5, 25e6, 241).unwrap(),
                temperature: TemperatureGrid::Isothermal(t),
                sources: vec![Composition::pure(Component::Methane)],
                simplex_degree: 0,
            },
        )
        .unwrap()
    }

    /// Écart relatif de masse volumique entre la correction développée et la forme exacte,
    /// et reste d'ordre trois de `θ(p)` quadratique le long de l'isentrope (τ = ∞, θ⁰ = 0).
    #[test]
    fn expansion_error_against_the_exact_correction() {
        let methane = Composition::pure(Component::Methane);
        let t = Temperature::from_kelvin(288.15).unwrap();
        let table = methane_table(t);
        let gas = IsothermalGas::new(&Gerg2008, &methane, t)
            .with_table(&table, &[1.0])
            .unwrap();
        let ratios = [1e-3, 2e-3, 3e-3, 5e-3, 1e-2, 2e-2, 5e-2];
        let mut worst = [0.0_f64; 7];
        let mut same = [0.0_f64; 7];
        let mut truncation = [0.0_f64; 7];
        for p0 in [20e5, 40e5, 70e5, 100e5] {
            for offset in [0.0, 2.0, 10.0, 30.0] {
                // Adiabatic stage, then a stage of one exchange time.
                for (elapsed, factor) in [(1.0, f64::INFINITY), (45.0, 1.0)] {
                    let (response, _) = gas
                        .thermal_response(&line(), p0, offset, 20.0, elapsed, factor)
                        .unwrap();
                    let expanded = gas.expand_correction(response).unwrap();
                    let at_rest: f64 = gas.relaxed_density(p0, &expanded).unwrap();
                    let exact_at_rest: f64 = gas.relaxed_density(p0, &response).unwrap();
                    assert_eq!(at_rest.to_bits(), exact_at_rest.to_bits());
                    // The duals differentiate the polynomial that is evaluated.
                    let p = p0 * (1.0 + 1e-3);
                    let value = |x: f64| -> f64 { gas.relaxed_density(x, &expanded).unwrap() };
                    let fd = (value(p + 50.0) - value(p - 50.0)) / 100.0;
                    let ad = gas
                        .relaxed_density(Dual::<1>::variable(p, 0), &expanded)
                        .unwrap()
                        .gradient()[0];
                    assert!((fd / ad - 1.0).abs() < 1e-7, "{fd} vs {ad}");
                    for (i, ratio) in ratios.into_iter().enumerate() {
                        for p in [p0 * (1.0 - ratio), p0 * (1.0 + ratio)] {
                            let exact: f64 = gas.relaxed_density(p, &response).unwrap();
                            let mut unbounded = expanded;
                            if let Some(e) = unbounded.expansion.as_mut() {
                                e.radius_pa = f64::INFINITY;
                            }
                            let approx: f64 = gas.relaxed_density(p, &unbounded).unwrap();
                            worst[i] = worst[i].max((approx / exact - 1.0).abs());
                            if offset == 0.0 && factor.is_infinite() {
                                same[i] = same[i].max((approx / exact - 1.0).abs());
                                let isentrope = gas.isentropic_temperature(p0, p).unwrap();
                                let on_isentrope = gas
                                    .isentropic_state(p, isentrope)
                                    .unwrap()
                                    .values
                                    .density_kg_m3;
                                let reference = gas
                                    .isentropic_state(p, t.kelvin())
                                    .unwrap()
                                    .values
                                    .density_kg_m3;
                                let quadratic = exact - gas.density_only(p).unwrap() + reference;
                                truncation[i] =
                                    truncation[i].max((quadratic / on_isentrope - 1.0).abs());
                            }
                        }
                    }
                }
            }
        }
        for (i, ratio) in ratios.iter().enumerate() {
            eprintln!(
                "|Δp|/p⁰ = {ratio:.0e}: développement {:.2e} (θ⁰ = 0, τ = ∞ : {:.2e}), \
                 θ quadratique {:.2e}",
                worst[i], same[i], truncation[i]
            );
        }
        let at_radius = ratios
            .iter()
            .position(|&r| r == EXPANSION_RADIUS)
            .unwrap();
        assert!(worst[at_radius] < 1e-8, "{}", worst[at_radius]);
    }

    /// Lignes thermiques contre l'EOS : correction de stockage `C(p, θ)` (relative à `ρ`), sa
    /// pente totale et coefficients de la réponse de l'étage, pour des écarts `θ` croissants,
    /// entre les nœuds de pression et entre les lignes.
    #[test]
    fn tabulated_relaxation_against_the_eos() {
        let methane = Composition::pure(Component::Methane);
        let t = Temperature::from_kelvin(288.15).unwrap();
        let table = methane_table(t);
        let gas = IsothermalGas::new(&Gerg2008, &methane, t)
            .with_table(&table, &[1.0])
            .unwrap();
        let offsets = [0.01, 0.1, 0.2, 0.21, 0.5, 1.0, 1.2, 1.5, 2.5, 3.3, 4.5, 5.0, 5.5, 6.0];
        let n = offsets.len();
        let (mut density, mut slope, mut response) = (vec![0.0_f64; n], vec![0.0_f64; n], vec![0.0_f64; n]);
        for p0 in [20.3e5, 40.7e5, 70e5, 100.45e5] {
            for (i, theta) in offsets.into_iter().enumerate() {
                for theta in [theta, -theta] {
                    // θ(p) rising along the isentrope from θ at p0: slope 1 K/bar.
                    let mut ramp = ThermalResponse::frozen(p0, theta);
                    ramp.tabulated = true;
                    ramp.linear_k_pa = 1e-5;
                    let (value, total, _) = gas.tabulated_correction(&ramp, p0).unwrap();
                    let (exact, exact_slope) = gas.exact_correction(&ramp, p0).unwrap();
                    let rho: f64 = gas.density_only(p0).unwrap();
                    density[i] = density[i].max((value - exact).abs() / rho);
                    slope[i] = slope[i].max((total - exact_slope).abs() / exact_slope.abs());
                    for (elapsed, factor) in [(1.0, f64::INFINITY), (45.0, 1.0)] {
                        let (row, _) = gas
                            .tabulated_response(&line(), p0, theta, 20.0, elapsed, factor)
                            .unwrap()
                            .unwrap();
                        let (eos, _) = gas
                            .thermal_response(&line(), p0, theta, 20.0, elapsed, factor)
                            .unwrap();
                        // Temperature reached after 1 bar along each response.
                        let dp = 1e5;
                        let reach = |r: &ThermalResponse| r.offset(p0 + dp).0 - r.offset(p0).0;
                        response[i] = response[i].max((reach(&row) / reach(&eos) - 1.0).abs());
                    }
                }
            }
        }
        for (i, theta) in offsets.iter().enumerate() {
            eprintln!(
                "|θ| = {theta} K : correction tabulée {:.2e} de ρ, pente {:.2e}, montée de θ sur \
                 1 bar {:.2e}",
                density[i], slope[i], response[i]
            );
        }
        assert_eq!(offsets[n - 1], TABULATED_OFFSET_LIMIT_K);
        assert!(density.iter().all(|&e| e < 1e-8), "{density:?}");
        // Near a line, the slope of the second-order expansion keeps a second-order remainder
        // (1,1·10⁻⁵ of C′ at δ = 0,2 K); Newton differentiates the polynomial it evaluates.
        assert!(slope.iter().all(|&e| e < 2e-5), "{slope:?}");
        assert!(response.iter().all(|&e| e < 1e-4), "{response:?}");
        // Past the lines, the EOS takes over.
        let past = TABULATED_OFFSET_LIMIT_K + 0.1;
        assert!(gas.tabulated_response(&line(), 70e5, past, 20.0, 1.0, 1.0).unwrap().is_none());
        let mut frozen = ThermalResponse::frozen(70e5, past);
        frozen.tabulated = true;
        assert!(gas.tabulated_correction(&frozen, 70e5).is_none());
        // θ = 0 gives a strictly zero correction and the isothermal density, without EOS.
        let (zero, _) = gas
            .tabulated_response(&line(), 70e5, 0.0, 20.0, 1.0, 0.0)
            .unwrap()
            .unwrap();
        let rho: f64 = gas.relaxed_density(71e5, &zero).unwrap();
        assert_eq!(rho.to_bits(), gas.density_only(71e5).unwrap().to_bits());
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
