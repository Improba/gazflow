//! Grandeurs thermiques à la température de référence d'une table isotherme, tabulées en
//! pression pour le stockage à relaxation thermique des conduites.
//!
//! Aux nœuds de pression de la table, l'EOS donne `(∂ρ/∂T)_p`, `(∂²ρ/∂T²)_p`,
//! `κ_s = (∂T/∂p)_s` et `∂κ_s/∂T` à `T_réf`, ainsi que leurs pentes en pression. Chaque
//! grandeur est ensuite interpolée par un polynôme cubique d'Hermite sur chaque intervalle :
//! valeur, pente et courbure en pression sont celles d'un même polynôme.

use super::composition::Composition;
use super::eos::{Eos, EosError, EosSpecification, EosState};
use super::table::GridAxis;
use crate::units::{Pressure, Temperature};

/// `(∂ρ/∂T)_p`, en kg/(m³·K).
pub(crate) const RHO_T: usize = 0;
/// `(∂²ρ/∂T²)_p`, en kg/(m³·K²).
pub(crate) const RHO_TT: usize = 1;
/// `κ_s = (∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)`, en K/Pa.
pub(crate) const KAPPA: usize = 2;
/// `∂κ_s/∂T` à pression constante, en 1/Pa.
pub(crate) const KAPPA_T: usize = 3;
const QUANTITIES: usize = 4;

/// Valeur, pente et courbure en pression des grandeurs tabulées en un point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThermalPoint {
    pub value: [f64; QUANTITIES],
    pub slope: [f64; QUANTITIES],
    pub curvature: [f64; QUANTITIES],
}

/// Ligne thermique d'une table isotherme à source unique.
#[derive(Debug)]
pub(crate) struct ThermalRow {
    /// EOS, composition et température qui ont servi au calcul.
    pub source: Option<EosSpecification>,
    pub composition: Composition,
    pub temperature_k: f64,
    pressures: Vec<f64>,
    value: Vec<[f64; QUANTITIES]>,
    slope: Vec<[f64; QUANTITIES]>,
}

impl ThermalRow {
    /// Échantillonne l'EOS aux nœuds de l'axe de pression. Les dérivées en température sont
    /// des différences centrées des dérivées analytiques de l'EOS, avec le pas
    /// `T ε^(1/3)` ; les pentes en pression des différences centrées au pas `p ε^(1/3)`.
    /// Neuf états de l'EOS par nœud, une fois par table.
    pub fn build(
        eos: &(impl Eos + ?Sized),
        composition: &Composition,
        temperature: Temperature,
        axis: GridAxis,
    ) -> Result<Self, EosError> {
        let t = temperature.kelvin();
        let step_t = t * f64::EPSILON.cbrt();
        let state = |p: f64, t: f64| -> Result<EosState, EosError> {
            eos.evaluate(
                Pressure::from_pascals(p).map_err(|_| EosError::InvalidParameter("pressure"))?,
                Temperature::from_kelvin(t).map_err(|_| EosError::InvalidParameter("temperature"))?,
                composition,
            )
        };
        let kappa = |s: &EosState, t: f64| {
            let rho = s.values.density_kg_m3;
            -t * s.density_gradient.temperature / (rho * rho * s.values.cp_j_kg_k)
        };
        // ρ_T, ρ_TT, κ, κ_T at one pressure.
        let quantities = |p: f64| -> Result<[f64; QUANTITIES], EosError> {
            let cold = state(p, t - step_t)?;
            let mid = state(p, t)?;
            let warm = state(p, t + step_t)?;
            let central = |a: f64, b: f64| (b - a) / (2.0 * step_t);
            Ok([
                mid.density_gradient.temperature,
                central(
                    cold.density_gradient.temperature,
                    warm.density_gradient.temperature,
                ),
                kappa(&mid, t),
                central(kappa(&cold, t - step_t), kappa(&warm, t + step_t)),
            ])
        };
        let nodes = axis.node_count();
        let mut pressures = Vec::with_capacity(nodes);
        let mut value = Vec::with_capacity(nodes);
        let mut slope = Vec::with_capacity(nodes);
        for node in 0..nodes {
            let p = axis.node(node);
            let h = p * f64::EPSILON.cbrt();
            let (low, high) = (quantities(p - h)?, quantities(p + h)?);
            pressures.push(p);
            value.push(quantities(p)?);
            slope.push(std::array::from_fn(|q| (high[q] - low[q]) / (2.0 * h)));
        }
        if value.iter().chain(&slope).flatten().any(|x| !x.is_finite()) {
            return Err(EosError::InvalidState);
        }
        Ok(Self {
            source: eos.specification(),
            composition: *composition,
            temperature_k: t,
            pressures,
            value,
            slope,
        })
    }

    /// Interpolant d'Hermite au point `p`, ou `None` hors de l'axe.
    #[inline]
    pub fn at(&self, pressure_pa: f64) -> Option<ThermalPoint> {
        let (first, last) = (self.pressures[0], *self.pressures.last()?);
        if !(first..=last).contains(&pressure_pa) {
            return None;
        }
        let n = self.pressures.len();
        let width = (last - first) / (n - 1) as f64;
        let i = (((pressure_pa - first) / width).floor() as usize).min(n - 2);
        let (p0, p1) = (self.pressures[i], self.pressures[i + 1]);
        let h = p1 - p0;
        let s = (pressure_pa - p0) / h;
        let (s2, s3) = (s * s, s * s * s);
        // Hermite basis, its first and second derivatives in s.
        let basis = [
            2.0 * s3 - 3.0 * s2 + 1.0,
            s3 - 2.0 * s2 + s,
            -2.0 * s3 + 3.0 * s2,
            s3 - s2,
        ];
        let first = [
            6.0 * s2 - 6.0 * s,
            3.0 * s2 - 4.0 * s + 1.0,
            -6.0 * s2 + 6.0 * s,
            3.0 * s2 - 2.0 * s,
        ];
        let second = [
            12.0 * s - 6.0,
            6.0 * s - 4.0,
            -12.0 * s + 6.0,
            6.0 * s - 2.0,
        ];
        let combine = |weights: [f64; 4], q: usize| {
            weights[0] * self.value[i][q]
                + weights[1] * h * self.slope[i][q]
                + weights[2] * self.value[i + 1][q]
                + weights[3] * h * self.slope[i + 1][q]
        };
        Some(ThermalPoint {
            value: std::array::from_fn(|q| combine(basis, q)),
            slope: std::array::from_fn(|q| combine(first, q) / h),
            curvature: std::array::from_fn(|q| combine(second, q) / (h * h)),
        })
    }
}
