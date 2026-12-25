//! Grandeurs thermiques d'une table isotherme, tabulées en pression sur quelques lignes de
//! température autour de sa température de référence, pour le stockage à relaxation thermique
//! des conduites.
//!
//! Chaque ligne `j` est à `T_j = T_réf + j Δ` (`Δ = LINE_SPACING_K`, `|j| ≤ LINES`). À ses
//! nœuds de pression, l'EOS donne l'écart de masse volumique `D_j = ρ(p, T_j) − ρ(p, T_réf)`,
//! `(∂ρ/∂T)_p`, `(∂²ρ/∂T²)_p`, `κ_s = (∂T/∂p)_s` et `∂κ_s/∂T` à `T_j`, ainsi que leurs pentes
//! en pression.
//! Chaque grandeur est interpolée en pression par un polynôme cubique d'Hermite : valeur,
//! pente et courbure en pression sont celles d'un même polynôme. Entre deux lignes, chaque
//! paire (grandeur, dérivée en température) — `D` et `(∂ρ/∂T)_p`, `κ_s` et `∂κ_s/∂T` — est
//! interpolée par un polynôme cubique d'Hermite en température, continu avec sa dérivée. Une
//! ligne est calculée à sa première lecture, une fois par table.

use std::sync::OnceLock;

use super::composition::Composition;
use super::eos::{Eos, EosError, EosSpecification, EosState};
use super::table::GridAxis;
use crate::units::{Pressure, Temperature};

/// `D = ρ(p, T_j) − ρ(p, T_réf)`, en kg/m³ ; nul sur la ligne de référence.
pub(crate) const DENSITY_GAP: usize = 0;
/// `(∂ρ/∂T)_p`, en kg/(m³·K).
pub(crate) const RHO_T: usize = 1;
/// `(∂²ρ/∂T²)_p`, en kg/(m³·K²).
pub(crate) const RHO_TT: usize = 2;
/// `κ_s = (∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)`, en K/Pa.
pub(crate) const KAPPA: usize = 3;
/// `∂κ_s/∂T` à pression constante, en 1/Pa.
pub(crate) const KAPPA_T: usize = 4;
pub(crate) const QUANTITIES: usize = 5;

/// Écart de température entre deux lignes voisines, en K.
pub const LINE_SPACING_K: f64 = 1.0;
/// Nombre de lignes de chaque côté de la référence : les lignes couvrent
/// `|θ| ≤ LINES × LINE_SPACING_K`.
pub const LINES: usize = 6;

/// Valeur, pente et courbure en pression des grandeurs tabulées en un point d'une ligne.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThermalPoint {
    pub value: [f64; QUANTITIES],
    pub slope: [f64; QUANTITIES],
    pub curvature: [f64; QUANTITIES],
}

/// Une ligne de température : valeurs et pentes en pression aux nœuds de l'axe.
#[derive(Debug)]
struct ThermalLine {
    value: Vec<[f64; QUANTITIES]>,
    slope: Vec<[f64; QUANTITIES]>,
}

/// Lignes thermiques d'une table isotherme à source unique.
#[derive(Debug)]
pub(crate) struct ThermalRow {
    /// EOS, composition et température qui ont servi au calcul.
    pub source: Option<EosSpecification>,
    pub composition: Composition,
    pub temperature_k: f64,
    pressures: Vec<f64>,
    /// Lignes `j = −LINES..=LINES`, rangées à l'indice `j + LINES`.
    lines: Vec<OnceLock<Option<ThermalLine>>>,
}

/// Position d'une pression sur l'axe : intervalle, largeur et coordonnée réduite.
#[derive(Clone, Copy, Debug)]
struct AxisPosition {
    interval: usize,
    width: f64,
    s: f64,
}

impl ThermalRow {
    /// Prépare les lignes aux nœuds de l'axe de pression ; la ligne de référence est
    /// calculée tout de suite, les autres à leur première lecture.
    pub fn build(
        eos: &(impl Eos + ?Sized),
        composition: &Composition,
        temperature: Temperature,
        axis: GridAxis,
    ) -> Result<Self, EosError> {
        let row = Self {
            source: eos.specification(),
            composition: *composition,
            temperature_k: temperature.kelvin(),
            pressures: (0..axis.node_count()).map(|node| axis.node(node)).collect(),
            lines: (0..=2 * LINES).map(|_| OnceLock::new()).collect(),
        };
        row.line(eos, 0).ok_or(EosError::InvalidState)?;
        Ok(row)
    }

    /// Ligne `j`, calculée avec `eos` à sa première lecture. `None` hors des lignes ou si
    /// l'EOS a échoué à un nœud.
    fn line(&self, eos: &(impl Eos + ?Sized), j: i32) -> Option<&ThermalLine> {
        let index = usize::try_from(j + LINES as i32).ok()?;
        self.lines
            .get(index)?
            .get_or_init(|| self.compute_line(eos, j).ok())
            .as_ref()
    }

    /// Échantillonne l'EOS sur la ligne `j`. Les dérivées en température sont des différences
    /// centrées des dérivées analytiques de l'EOS, au pas `T ε^(1/3)` ; les pentes en pression
    /// des différences centrées au pas `p ε^(1/3)`. Douze états de l'EOS par nœud, neuf sur la
    /// ligne de référence.
    fn compute_line(&self, eos: &(impl Eos + ?Sized), j: i32) -> Result<ThermalLine, EosError> {
        let reference = self.temperature_k;
        let t = reference + f64::from(j) * LINE_SPACING_K;
        let step_t = t * f64::EPSILON.cbrt();
        let state = |p: f64, t: f64| -> Result<EosState, EosError> {
            eos.evaluate(
                Pressure::from_pascals(p).map_err(|_| EosError::InvalidParameter("pressure"))?,
                Temperature::from_kelvin(t)
                    .map_err(|_| EosError::InvalidParameter("temperature"))?,
                &self.composition,
            )
        };
        let kappa = |s: &EosState, t: f64| {
            let rho = s.values.density_kg_m3;
            -t * s.density_gradient.temperature / (rho * rho * s.values.cp_j_kg_k)
        };
        // D, ρ_T, ρ_TT, κ, κ_T at one pressure.
        let quantities = |p: f64| -> Result<[f64; QUANTITIES], EosError> {
            let cold = state(p, t - step_t)?;
            let mid = state(p, t)?;
            let warm = state(p, t + step_t)?;
            let central = |a: f64, b: f64| (b - a) / (2.0 * step_t);
            let gap = if j == 0 {
                0.0
            } else {
                mid.values.density_kg_m3 - state(p, reference)?.values.density_kg_m3
            };
            Ok([
                gap,
                mid.density_gradient.temperature,
                central(
                    cold.density_gradient.temperature,
                    warm.density_gradient.temperature,
                ),
                kappa(&mid, t),
                central(kappa(&cold, t - step_t), kappa(&warm, t + step_t)),
            ])
        };
        let mut value = Vec::with_capacity(self.pressures.len());
        let mut slope = Vec::with_capacity(self.pressures.len());
        for &p in &self.pressures {
            let h = p * f64::EPSILON.cbrt();
            let (low, high) = (quantities(p - h)?, quantities(p + h)?);
            value.push(quantities(p)?);
            slope.push(std::array::from_fn(|q| (high[q] - low[q]) / (2.0 * h)));
        }
        if value.iter().chain(&slope).flatten().any(|x| !x.is_finite()) {
            return Err(EosError::InvalidState);
        }
        Ok(ThermalLine { value, slope })
    }

    /// Intervalle de l'axe qui contient `p`, ou `None` hors de l'axe.
    #[inline]
    fn locate(&self, pressure_pa: f64) -> Option<AxisPosition> {
        let (first, last) = (self.pressures[0], *self.pressures.last()?);
        if !(first..=last).contains(&pressure_pa) {
            return None;
        }
        let n = self.pressures.len();
        let width = (last - first) / (n - 1) as f64;
        let i = (((pressure_pa - first) / width).floor() as usize).min(n - 2);
        let h = self.pressures[i + 1] - self.pressures[i];
        Some(AxisPosition {
            interval: i,
            width: h,
            s: (pressure_pa - self.pressures[i]) / h,
        })
    }

    /// Interpolant d'Hermite de la ligne `j` à une position repérée, pour les grandeurs
    /// `quantities` (les autres restent nulles). `None` hors des lignes.
    #[inline]
    pub fn at(
        &self,
        eos: &(impl Eos + ?Sized),
        j: i32,
        position: &PressureHermite,
        quantities: &[usize],
    ) -> Option<ThermalPoint> {
        Some(self.line(eos, j)?.at(position, quantities))
    }
}

/// Base cubique d'Hermite en pression à une position de l'axe, calculée une fois pour
/// toutes les lignes et grandeurs lues en ce point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PressureHermite {
    interval: usize,
    width: f64,
    basis: [f64; 4],
    first: [f64; 4],
    second: [f64; 4],
}

impl PressureHermite {
    fn new(position: AxisPosition) -> Self {
        let AxisPosition { interval, width, s } = position;
        let (s2, s3) = (s * s, s * s * s);
        Self {
            interval,
            width,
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
}

impl ThermalRow {
    /// Base d'Hermite au point `p`, ou `None` hors de l'axe.
    #[inline]
    pub fn hermite(&self, pressure_pa: f64) -> Option<PressureHermite> {
        self.locate(pressure_pa).map(PressureHermite::new)
    }
}

impl ThermalLine {
    /// Valeur, pente et courbure en pression des grandeurs `quantities` ; les autres sont
    /// laissées nulles.
    #[inline]
    fn at(&self, position: &PressureHermite, quantities: &[usize]) -> ThermalPoint {
        let (i, h) = (position.interval, position.width);
        let (left, right) = (&self.value[i], &self.value[i + 1]);
        let (left_slope, right_slope) = (&self.slope[i], &self.slope[i + 1]);
        let combine = |weights: &[f64; 4], q: usize| {
            weights[0] * left[q]
                + weights[1] * h * left_slope[q]
                + weights[2] * right[q]
                + weights[3] * h * right_slope[q]
        };
        let mut point = ThermalPoint {
            value: [0.0; QUANTITIES],
            slope: [0.0; QUANTITIES],
            curvature: [0.0; QUANTITIES],
        };
        for &q in quantities {
            point.value[q] = combine(&position.basis, q);
            point.slope[q] = combine(&position.first, q) / h;
            point.curvature[q] = combine(&position.second, q) / (h * h);
        }
        point
    }
}
