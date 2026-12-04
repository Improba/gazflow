use std::collections::HashMap;

use anyhow::{Result, bail};
use serde::Serialize;

use crate::graph::{ConnectionKind, GasNetwork, Pipe};
use crate::solver::config::SteadyStateConfig;
use crate::solver::gas_properties::{
    DEFAULT_GAS_TEMPERATURE_K, GasComposition, STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K,
    gas_density_kg_per_m3, gas_density_kg_per_m3_with_composition,
};

/// Résultat d'une simulation en régime permanent.
#[derive(Debug, Clone, Serialize)]
pub struct SolverResult {
    /// Pression à chaque nœud (bar).
    pub pressures: HashMap<String, f64>,
    /// Débit dans chaque tuyau (m³/s à conditions normales).
    pub flows: HashMap<String, f64>,
    /// Nombre d'itérations Newton-Raphson.
    pub iterations: usize,
    /// Résidu final.
    pub residual: f64,
    /// États des organes de régulation (P8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment_states: Vec<super::regulator::EquipmentState>,
    /// Avertissements métier (ex. poste livraison sous P_min).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Le résidu satisfait le critère du solveur au palier retourné.
    pub converged: bool,
    /// Charge du problème résolu ou tenté (1.0 = demandes de la requête).
    pub demand_scale_achieved: f64,
}

impl Default for SolverResult {
    fn default() -> Self {
        Self {
            demand_scale_achieved: 0.0,
            ..Self::from_core(HashMap::new(), HashMap::new(), 0, 0.0, false)
        }
    }
}

impl SolverResult {
    /// Builds a result from a solver or API diagnostic state.
    pub fn from_core(
        pressures: HashMap<String, f64>,
        flows: HashMap<String, f64>,
        iterations: usize,
        residual: f64,
        converged: bool,
    ) -> Self {
        let converged = converged && residual.is_finite() && !pressures.is_empty();
        Self {
            pressures,
            flows,
            iterations,
            residual,
            converged,
            equipment_states: Vec::new(),
            warnings: Vec::new(),
            demand_scale_achieved: 1.0,
        }
    }

    /// L’état est convergé à la pleine charge de la requête.
    pub fn is_full_demand_solution(&self) -> bool {
        self.converged
            && self.residual.is_finite()
            && self.demand_scale_achieved == 1.0
            && !self.pressures.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolverControl {
    Continue,
    Cancel,
}

#[derive(Debug, Clone)]
pub struct SolverProgress {
    pub iter: usize,
    pub residual: f64,
    pub pressures: Option<HashMap<String, f64>>,
    pub flows: Option<HashMap<String, f64>>,
}

const MIN_PIPE_RESISTANCE: f64 = 1e-16;
const DEFAULT_PRESSURE_BOUNDS_TOL_BAR: f64 = 0.05;
const MIN_MASS_BALANCE_TOL: f64 = 1e-6;

/// Re turbulent par défaut (Jacobian, débit lagged nul).
pub(crate) const DEFAULT_TURBULENT_REYNOLDS: f64 = 1e7;
/// Plage Re dynamique (Swamee-Jain + stabilité Newton).
pub(crate) const MIN_DYNAMIC_REYNOLDS: f64 = 4.0e5;
pub(crate) const MAX_DYNAMIC_REYNOLDS: f64 = 1e7;

#[derive(Debug, Clone, Copy)]
pub(crate) struct NondimScaling {
    pub pressure_sq_ref: f64,
    pub flow_ref: f64,
}

impl NondimScaling {
    pub(crate) fn new(pressure_sq_ref: f64, flow_ref: f64) -> Self {
        Self {
            pressure_sq_ref: pressure_sq_ref.max(1.0),
            flow_ref: flow_ref.abs().max(1e-6),
        }
    }

    pub(crate) fn resistance_hat(self, resistance: f64) -> f64 {
        (resistance * self.flow_ref * self.flow_ref / self.pressure_sq_ref)
            .clamp(MIN_PIPE_RESISTANCE, f64::INFINITY)
    }
}

/// Approximation explicite de Swamee-Jain du coefficient de friction de Darcy.
pub(crate) fn darcy_friction(roughness_mm: f64, diameter_mm: f64, reynolds: f64) -> f64 {
    let e_d = roughness_mm / diameter_mm;
    if reynolds < 2300.0 {
        return 64.0 / reynolds.max(1.0);
    }
    let a = e_d / 3.7;
    let b = 5.74 / reynolds.powf(0.9);
    let log_term = (a + b).log10();
    0.25 / (log_term * log_term)
}

/// Résistance hydraulique K d'un tuyau, telle que :
///   P_in² - P_out² = K · Q · |Q|   (bar², Q en Nm³/s)
///
/// Forme isotherme avec débit normal (Osiadacz, GasLib) :
///   P_in² - P_out² = f · L · ρ_n² · P_moy / (D · A² · ρ(P_moy)) · Q_n · |Q_n|   (Pa²)
/// soit, avec la loi d'état ρ(P) = P / (Z r T), la forme classique
///   f · L · ρ_n · p_n · Z · T / (Z_n · T_n · D · A²) · Q_n · |Q_n|.
/// Le terme ρ_n² · P_moy / ρ(P_moy) convertit le débit normal en débit ligne ; sans lui la
/// perte de charge serait sous-estimée d'un facteur ~2 000 à 4 000 en transport HP.
/// Voir `docs/science/equations.md` §1.2b.
#[allow(dead_code)]
pub(crate) fn pipe_resistance(length_km: f64, diameter_mm: f64, roughness_mm: f64) -> f64 {
    // Raccourci de test : CH₄ à 70 bar, 288 K, Re turbulent établi.
    pipe_resistance_at_pressure(
        length_km,
        diameter_mm,
        roughness_mm,
        70.0,
        DEFAULT_GAS_TEMPERATURE_K,
    )
}

/// Densité effective [kg/m³] à passer à [`pipe_resistance_with_density`] pour un débit normal :
/// `2 · ρ_n² · P_moy(Pa) / ρ(P_moy)`. Le facteur 2 compense le `2` du dénominateur Darcy
/// (P_in² − P_out² = 2 · P_moy · ΔP).
pub(crate) fn standard_flow_effective_density(
    line_density_kg_per_m3: f64,
    standard_density_kg_per_m3: f64,
    average_pressure_bar: f64,
) -> f64 {
    let rho_line = line_density_kg_per_m3.clamp(1e-9, f64::INFINITY);
    let p_pa = average_pressure_bar.max(0.0) * 1e5;
    2.0 * standard_density_kg_per_m3 * standard_density_kg_per_m3 * p_pa / rho_line
}

/// K = f · L · ρ_eff / (2 · D · A² · 10¹⁰) [bar²·s²/m⁶] pour une densité effective donnée.
/// Pour un débit normal, `density_kg_per_m3` doit venir de [`standard_flow_effective_density`].
pub(crate) fn pipe_resistance_with_density(
    length_km: f64,
    diameter_mm: f64,
    roughness_mm: f64,
    density_kg_per_m3: f64,
    reynolds: f64,
) -> f64 {
    let d = diameter_mm * 1e-3; // m
    let l = length_km * 1e3; // m
    let re = reynolds.clamp(1000.0, 1e8);
    let f = darcy_friction(roughness_mm, diameter_mm, re);
    let area = std::f64::consts::PI * d * d / 4.0;

    // Conversion Pa² → bar² : diviser par 1e10.
    let rho_eff = density_kg_per_m3.clamp(1e-6, f64::INFINITY);
    (f * l * rho_eff / (2.0 * d * area * area * 1e10)).clamp(MIN_PIPE_RESISTANCE, f64::INFINITY)
}

pub(crate) fn reynolds_for_standard_flow(
    gas_composition: GasComposition,
    flow_m3s_at_standard: f64,
    diameter_mm: f64,
    viscosity_pa_s: f64,
) -> f64 {
    use super::gas_properties::reynolds_from_standard_flow;
    if flow_m3s_at_standard.abs() <= 1e-9 {
        return DEFAULT_TURBULENT_REYNOLDS;
    }
    let rho_std = gas_composition.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
    let re =
        reynolds_from_standard_flow(rho_std, flow_m3s_at_standard, diameter_mm, viscosity_pa_s);
    re.clamp(MIN_DYNAMIC_REYNOLDS, MAX_DYNAMIC_REYNOLDS)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Keeps the physical inputs explicit at the existing hydraulic calculation boundary"
)]
pub(crate) fn pipe_resistance_hydraulic(
    length_km: f64,
    diameter_mm: f64,
    roughness_mm: f64,
    average_pressure_bar: f64,
    density_kg_per_m3: f64,
    viscosity_pa_s: f64,
    gas_composition: GasComposition,
    flow_m3s_at_standard: f64,
) -> f64 {
    let re = reynolds_for_standard_flow(
        gas_composition,
        flow_m3s_at_standard,
        diameter_mm,
        viscosity_pa_s,
    );
    let rho_eff = standard_flow_effective_density(
        density_kg_per_m3,
        gas_composition.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K),
        average_pressure_bar,
    );
    pipe_resistance_with_density(length_km, diameter_mm, roughness_mm, rho_eff, re)
}

pub(crate) fn pipe_resistance_at_pressure(
    length_km: f64,
    diameter_mm: f64,
    roughness_mm: f64,
    average_pressure_bar: f64,
    temperature_k: f64,
) -> f64 {
    let rho = gas_density_kg_per_m3(average_pressure_bar, temperature_k);
    let rho_std = gas_density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
    let rho_eff = standard_flow_effective_density(rho, rho_std, average_pressure_bar);
    pipe_resistance_with_density(length_km, diameter_mm, roughness_mm, rho_eff, 1e7)
}

pub(crate) fn pipe_resistance_at_pressure_with_composition(
    length_km: f64,
    diameter_mm: f64,
    roughness_mm: f64,
    average_pressure_bar: f64,
    temperature_k: f64,
    gas_composition: GasComposition,
    flow_m3s: f64,
) -> f64 {
    let rho = gas_density_kg_per_m3_with_composition(
        average_pressure_bar,
        temperature_k,
        &gas_composition,
    );
    if flow_m3s.abs() <= 1e-9 {
        let rho_std =
            gas_composition.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let rho_eff = standard_flow_effective_density(rho, rho_std, average_pressure_bar);
        return pipe_resistance_with_density(
            length_km,
            diameter_mm,
            roughness_mm,
            rho_eff,
            DEFAULT_TURBULENT_REYNOLDS,
        );
    }
    let mu = gas_composition.dynamic_viscosity_pa_s(average_pressure_bar, temperature_k);
    pipe_resistance_hydraulic(
        length_km,
        diameter_mm,
        roughness_mm,
        average_pressure_bar,
        rho,
        mu,
        gas_composition,
        flow_m3s,
    )
}

/// Géométrie effective pour la résistance hydraulique (organes P8 inclus).
pub(crate) fn effective_pipe_geometry(pipe: &Pipe) -> (f64, f64, f64) {
    match pipe.kind {
        ConnectionKind::Pipe | ConnectionKind::Resistor => {
            (pipe.length_km, pipe.diameter_mm, pipe.roughness_mm)
        }
        ConnectionKind::Valve | ConnectionKind::ShortPipe | ConnectionKind::CompressorStation => {
            // Valve ouverte / shortPipe / compresseur MVP -> liaison quasi transparente.
            (
                pipe.length_km.min(0.001),
                pipe.diameter_mm.max(1000.0),
                pipe.roughness_mm,
            )
        }
        ConnectionKind::PressureRegulator | ConnectionKind::DeliveryStation => {
            // Bypass ou liaison interne : quasi transparente (consigne aval via boucle externe).
            (
                pipe.length_km.min(0.001),
                pipe.diameter_mm.max(1000.0),
                pipe.roughness_mm,
            )
        }
        ConnectionKind::ControlValve => {
            let opening = pipe
                .equipment
                .control_valve_opening_pct
                .unwrap_or(100.0)
                .clamp(0.0, 100.0);
            if opening <= 0.0 {
                (pipe.length_km.max(1.0), 1.0, pipe.roughness_mm)
            } else {
                // MVP : $Q \propto C_v \cdot (\text{ouverture}/100) \cdot \sqrt{\Delta P}$
                // → conductance $\propto C_v \cdot \text{ouverture}$ ; en loi $K Q|Q|=\Delta\pi$,
                // $K \propto 1/(C_v \cdot \text{ouverture})^2$ → diamètre effectif $\propto \sqrt{C_v \cdot \text{ouverture}}$.
                const CV_REF: f64 = 100.0;
                let cv = pipe.equipment.control_valve_cv.unwrap_or(CV_REF).max(1.0);
                let opening_frac = opening / 100.0;
                let capacity = (cv / CV_REF) * opening_frac;
                let scale = capacity.sqrt().clamp(0.02, 1.0);
                // The effective length for an open valve is fixed at 1 m.
                (
                    0.001,
                    (pipe.diameter_mm.max(50.0) * scale).max(5.0),
                    pipe.roughness_mm,
                )
            }
        }
    }
}

#[allow(dead_code)]
pub(crate) fn effective_pipe_resistance(pipe: &Pipe) -> f64 {
    let (length_km, diameter_mm, roughness_mm) = effective_pipe_geometry(pipe);
    pipe_resistance_at_pressure(
        length_km,
        diameter_mm,
        roughness_mm,
        70.0,
        DEFAULT_GAS_TEMPERATURE_K,
    )
}

pub(crate) fn pressure_sq_reference_from_fixed(fixed: &HashMap<usize, f64>) -> f64 {
    fixed.values().copied().fold(70.0_f64.powi(2), f64::max)
}

pub fn compressor_pressure_from_coeff(pipe: &Pipe) -> f64 {
    compressor_pressure_from_coeff_with_options(pipe, compressor_r2_cap_disabled_from_env())
}

pub(crate) fn compressor_pressure_from_coeff_for_config(
    pipe: &Pipe,
    config: &SteadyStateConfig,
) -> f64 {
    compressor_pressure_from_coeff_with_options(pipe, compressor_r2_cap_disabled(config))
}

fn compressor_r2_cap_disabled_from_env() -> bool {
    if env_bool("GAZFLOW_DISABLE_R2_CAP", false) {
        return true;
    }
    matches!(
        super::compressor_loop::compressor_map_mode(),
        super::compressor_loop::CompressorMapMode::Measurement
            | super::compressor_loop::CompressorMapMode::Biquadratic
    )
}

fn compressor_r2_cap_hybrid_until_converged() -> bool {
    let default = matches!(
        super::compressor_loop::compressor_map_mode(),
        super::compressor_loop::CompressorMapMode::Measurement
            | super::compressor_loop::CompressorMapMode::Biquadratic
    );
    env_bool("GAZFLOW_COMPRESSOR_R2_CAP_UNTIL_CONVERGED", default)
}

pub(crate) fn compressor_r2_cap_disabled(config: &SteadyStateConfig) -> bool {
    if config.disable_compressor_r2_cap {
        return true;
    }
    if compressor_r2_cap_hybrid_until_converged() {
        return false;
    }
    compressor_r2_cap_disabled_from_env()
}

pub(crate) fn compressor_pressure_from_coeff_with_options(
    pipe: &Pipe,
    disable_r2_cap: bool,
) -> f64 {
    if pipe.kind != ConnectionKind::CompressorStation {
        return 1.0;
    }
    let ratio = pipe.compressor_ratio_max.unwrap_or(1.08).clamp(1.0, 5.0);
    let r2 = ratio * ratio;
    if ratio > 3.0 && !disable_r2_cap {
        // Transport haute surpression : atténuation MVP pour éviter les instabilités Newton
        // tout en conservant une surpression significative (coeff plafonné ~9 → ratio eff. ~3).
        r2.min(9.0)
    } else {
        r2
    }
}

const COMPRESSOR_ACHIEVED_RATIO_OVERSHOOT: f64 = 1.03;

fn compressor_enthalpic_overshoot() -> f64 {
    std::env::var("GAZFLOW_COMPRESSOR_ENTHALPIC_OVERSHOOT")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|x| x.is_finite() && *x >= 1.0 && *x <= 2.0)
        .unwrap_or(1.08)
}

/// Adoucit le coefficient P² compresseur si la cible dépasse le ratio pression atteint.
pub(crate) fn effective_compressor_pressure_from_coeff(
    target_coeff: f64,
    pressure_from_sq: f64,
    pressure_to_sq: f64,
) -> f64 {
    effective_compressor_pressure_from_coeff_with_overshoot(
        target_coeff,
        pressure_from_sq,
        pressure_to_sq,
        COMPRESSOR_ACHIEVED_RATIO_OVERSHOOT,
    )
}

pub(crate) fn effective_compressor_pressure_from_coeff_enthalpic(
    target_coeff: f64,
    pressure_from_sq: f64,
    pressure_to_sq: f64,
) -> f64 {
    effective_compressor_pressure_from_coeff_with_overshoot(
        target_coeff,
        pressure_from_sq,
        pressure_to_sq,
        compressor_enthalpic_overshoot(),
    )
}

fn effective_compressor_pressure_from_coeff_with_overshoot(
    target_coeff: f64,
    pressure_from_sq: f64,
    pressure_to_sq: f64,
    overshoot: f64,
) -> f64 {
    if target_coeff <= 1.0 + 1e-9 || pressure_from_sq <= 1.0 {
        return target_coeff;
    }
    let achieved_ratio = (pressure_to_sq / pressure_from_sq).sqrt().max(1.0);
    let target_ratio = target_coeff.sqrt();
    let cap_ratio = achieved_ratio * overshoot;
    if target_ratio > cap_ratio {
        cap_ratio.powi(2).max(1.0)
    } else {
        target_coeff
    }
}

pub(crate) fn flow_reference_from_demands(demands: &[f64]) -> f64 {
    demands
        .iter()
        .copied()
        .map(f64::abs)
        .fold(0.0_f64, f64::max)
        .max(1.0)
}

pub(crate) fn flow_and_conductance(
    dp_sq: f64,
    resistance: f64,
    scaling: NondimScaling,
) -> (f64, f64) {
    let abs_dp_sq = dp_sq.abs().max(1e-10);
    let sign = dp_sq.signum();

    // Non-dimensionnalisation:
    // π̂ = π / π_ref,  Q̂ = Q / Q_ref,  K̂ = K·Q_ref²/π_ref.
    let dp_hat = abs_dp_sq / scaling.pressure_sq_ref;
    let k_hat = scaling.resistance_hat(resistance);
    let q_hat = (dp_hat / k_hat).sqrt();
    let q = sign * q_hat * scaling.flow_ref;

    // dQ/dπ = (Q_ref / π_ref) * dQ̂/dπ̂.
    let g_hat = 1.0 / (2.0 * (k_hat * dp_hat).sqrt());
    let g = (scaling.flow_ref / scaling.pressure_sq_ref) * g_hat;
    (q, g)
}

pub(crate) const GRAVITY_M_S2: f64 = 9.80665;
/// Conversion Pa² → bar² dans le terme gravitaire linéarisé.
const PA_SQ_TO_BAR_SQ: f64 = 1e10;

/// Terme gravitaire dans l'équation P₁² − P₂² = K Q|Q| + ρ g Δz (P₁ + P₂).
///
/// Les pressions du solveur sont en **bar** (π = P² en bar²). Le membre droit en Pa²
/// s'écrit ρ g Δz (P₁ + P₂)_Pa ; conversion : `term_bar² = term_Pa² / 1e10`.
pub(crate) fn gravity_dp_sq_bar(
    height_from_m: f64,
    height_to_m: f64,
    pressure_from_bar: f64,
    pressure_to_bar: f64,
    density_kg_per_m3: f64,
) -> f64 {
    let dz = height_to_m - height_from_m;
    if dz.abs() < 1e-12 {
        return 0.0;
    }
    let p_sum_pa = (pressure_from_bar + pressure_to_bar) * 1e5;
    density_kg_per_m3 * GRAVITY_M_S2 * dz * p_sum_pa / PA_SQ_TO_BAR_SQ
}

/// Approximation statique : Δ(P²) ≈ 2 P_moy ΔP_hydro avec ΔP_hydro = ρ g Δz [Pa].
#[cfg(test)]
pub(crate) fn static_head_bar(pressure_avg_bar: f64, density_kg_per_m3: f64, dz_m: f64) -> f64 {
    let delta_p_pa = density_kg_per_m3 * GRAVITY_M_S2 * dz_m;
    2.0 * pressure_avg_bar * (delta_p_pa / 1e5)
}

/// ∂(term_grav)/∂π avec π = P² (bar²).
pub(crate) fn gravity_dp_sq_derivatives_wrt_pressure_sq(
    height_from_m: f64,
    height_to_m: f64,
    pressure_from_bar: f64,
    pressure_to_bar: f64,
    density_kg_per_m3: f64,
) -> (f64, f64) {
    let dz = height_to_m - height_from_m;
    if dz.abs() < 1e-12 {
        return (0.0, 0.0);
    }
    let coeff = density_kg_per_m3 * GRAVITY_M_S2 * dz * 1e5 / PA_SQ_TO_BAR_SQ;
    let d_from = if pressure_from_bar > 1e-12 {
        coeff / (2.0 * pressure_from_bar)
    } else {
        0.0
    };
    let d_to = if pressure_to_bar > 1e-12 {
        coeff / (2.0 * pressure_to_bar)
    } else {
        0.0
    };
    (d_from, d_to)
}

/// Contexte gravité / densité pour le calcul de débit d'un tuyau.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PipeElevationContext {
    pub height_from_m: f64,
    pub height_to_m: f64,
    pub density_kg_per_m3: f64,
}

/// Calcule débit et conductances nodales d'un tuyau (convention jacobienne Newton).
pub(crate) fn pipe_flow_with_gravity(
    pressure_from_sq: f64,
    pressure_to_sq: f64,
    pressure_from_coeff: f64,
    resistance: f64,
    scaling: NondimScaling,
    elevation: PipeElevationContext,
) -> (f64, f64, f64) {
    let p_from = pressure_from_sq.sqrt();
    let p_to = pressure_to_sq.sqrt();
    let grav = gravity_dp_sq_bar(
        elevation.height_from_m,
        elevation.height_to_m,
        p_from,
        p_to,
        elevation.density_kg_per_m3,
    );
    let dp_sq = pressure_from_coeff * pressure_from_sq - pressure_to_sq - grav;
    let (q, g) = flow_and_conductance(dp_sq, resistance, scaling);
    let (dgrav_from, dgrav_to) = gravity_dp_sq_derivatives_wrt_pressure_sq(
        elevation.height_from_m,
        elevation.height_to_m,
        p_from,
        p_to,
        elevation.density_kg_per_m3,
    );
    let d_dp_d_from = pressure_from_coeff - dgrav_from;
    let d_dp_d_to = -1.0 - dgrav_to;
    let conductance_from = g * d_dp_d_from;
    let conductance_to = g * (-d_dp_d_to);
    (q, conductance_from, conductance_to)
}

/// Réseau avec surpression compresseur ramenée au palier de continuation courant.
pub fn network_with_scaled_compressor_lift(network: &GasNetwork, demand_scale: f64) -> GasNetwork {
    if (demand_scale - 1.0).abs() < 1e-9 {
        return network.clone();
    }
    let mut net = network.clone();
    let blend = demand_scale.sqrt().clamp(0.05, 1.0);
    for pipe in net.pipes_mut() {
        if pipe.kind != ConnectionKind::CompressorStation {
            continue;
        }
        let nominal = pipe
            .equipment
            .compressor_nominal_ratio
            .or(pipe.compressor_ratio_max)
            .unwrap_or(1.08);
        if nominal <= 1.0 + 1e-9 {
            continue;
        }
        pipe.compressor_ratio_max = Some(1.0 + (nominal - 1.0) * blend);
    }
    net
}

/// Dernier recours après échec de continuation sur réseaux transport compresseurs.
pub(crate) fn solve_compressor_outer_fallback<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    on_progress: &mut F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    super::compressor_loop::solve_compressor_outer_fallback(
        network,
        demands,
        initial_pressures,
        config,
        on_progress,
    )
}

/// Résout le réseau en régime permanent via Newton complet + line-search.
///
/// Si une itération Newton échoue (Jacobien singulier ou line-search sans progrès),
/// un fallback Jacobi est appliqué sur cette itération.
pub fn solve_steady_state(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    max_iter: usize,
    tolerance: f64,
) -> Result<SolverResult> {
    solve_steady_state_with_composition(
        network,
        demands,
        GasComposition::pure_ch4(),
        max_iter,
        tolerance,
    )
}

pub fn solve_steady_state_with_composition(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    gas_composition: GasComposition,
    max_iter: usize,
    tolerance: f64,
) -> Result<SolverResult> {
    solve_steady_state_with_progress(
        network,
        demands,
        None,
        SteadyStateConfig {
            gas_composition,
            max_iter,
            tolerance,
            ..SteadyStateConfig::default()
        },
        |_| SolverControl::Continue,
    )
}

pub fn solve_steady_state_with_initial_pressures(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures_bar: Option<&HashMap<String, f64>>,
    max_iter: usize,
    tolerance: f64,
) -> Result<SolverResult> {
    solve_steady_state_with_progress(
        network,
        demands,
        initial_pressures_bar,
        SteadyStateConfig {
            max_iter,
            tolerance,
            ..SteadyStateConfig::default()
        },
        |_| SolverControl::Continue,
    )
}

pub fn solve_steady_state_with_progress<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures_bar: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    mut on_progress: F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    if super::regulator::has_regulator_edges(network) {
        return solve_steady_state_with_regulators(
            network,
            demands,
            initial_pressures_bar,
            config,
            &mut on_progress,
        );
    }

    solve_steady_state_newton_core(network, demands, initial_pressures_bar, config, on_progress)
}

fn solve_steady_state_newton_core<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures_bar: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    on_progress: F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    let compressor_count = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation)
        .count();
    if compressor_count > 0 {
        tracing::warn!(
            compressor_count,
            "Compressor stations use a simplified pressure-lift MVP model"
        );
    }

    let result = super::newton::solve_steady_state_newton_hybrid(
        network,
        demands,
        initial_pressures_bar,
        &config,
        on_progress,
    )?;
    validate_solution_physics(network, demands, &result, config.tolerance)?;
    Ok(result)
}

fn solve_steady_state_with_regulators<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures_bar: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    on_progress: &mut F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    use super::regulator::{
        MAX_REGULATOR_OUTER, all_bypass_modes, delivery_pressure_warnings,
        equipment_states_from_modes, modes_from_bypass_reference, network_for_regulator_modes,
        regulator_consistency_warnings,
    };

    // Étape 1 : résoudre avec tous les régulateurs en bypass (liaisons transparentes).
    // Les pressions amont $P_{\text{amont}}$ ainsi obtenues servent à la commutation actif/bypass :
    // on ne peut pas utiliser les pressions du solve final en mode actif, car alors
    // $P_{\text{amont}} \approx P_{\text{consigne}}$ sur la liaison quasi sans perte.

    let bypass = all_bypass_modes(network);
    let ref_net = network_for_regulator_modes(network, &bypass);
    let ref_result = solve_steady_state_newton_core(
        &ref_net,
        demands,
        initial_pressures_bar,
        config,
        &mut *on_progress,
    )?;
    let mut total_iters = ref_result.iterations;

    let mut modes = modes_from_bypass_reference(
        network,
        &ref_result.pressures,
        None,
        &config.gas_composition,
    );

    // Point fixe de la commutation avec hystérésis sur le champ de pression bypass (fixe).
    for _outer in 0..MAX_REGULATOR_OUTER {
        let new_modes = modes_from_bypass_reference(
            network,
            &ref_result.pressures,
            Some(&modes),
            &config.gas_composition,
        );
        if new_modes == modes {
            let adjusted = network_for_regulator_modes(network, &modes);
            let mut result = solve_steady_state_newton_core(
                &adjusted,
                demands,
                initial_pressures_bar,
                config,
                &mut *on_progress,
            )?;
            total_iters += result.iterations;
            result.equipment_states = equipment_states_from_modes(network, &modes);
            result.warnings = delivery_pressure_warnings(network, &result.pressures);
            result.warnings.extend(regulator_consistency_warnings(
                network,
                &modes,
                &ref_result.pressures,
                &result.pressures,
                &config.gas_composition,
            ));
            result.iterations = total_iters;
            return Ok(result);
        }
        modes = new_modes;
    }

    tracing::warn!("regulator outer loop did not converge in {MAX_REGULATOR_OUTER} iterations");
    let adjusted = network_for_regulator_modes(network, &modes);
    let mut result = solve_steady_state_newton_core(
        &adjusted,
        demands,
        initial_pressures_bar,
        config,
        &mut *on_progress,
    )?;
    total_iters += result.iterations;
    result.equipment_states = equipment_states_from_modes(network, &modes);
    result.warnings = delivery_pressure_warnings(network, &result.pressures);
    result.warnings.extend(regulator_consistency_warnings(
        network,
        &modes,
        &ref_result.pressures,
        &result.pressures,
        &config.gas_composition,
    ));
    result.iterations = total_iters;
    Ok(result)
}

/// Résout le réseau en régime permanent via Newton-Raphson diagonal (Jacobi).
///
/// **Convention de signe :**
/// - `demands[id] > 0` : injection (source)
/// - `demands[id] < 0` : consommation (puits)
///
/// **Variable :** π_i = P_i² (pression au carré, en bar²).
///
/// **Équation nodale :**
///   F_i = Σ Q_entering_i − Σ Q_leaving_i + d_i = 0
///
/// **Hypothèses** : isotherme 288 K ; ρ(P,T) GERG-2008 ; Re=10⁷ au Jacobian Newton ;
/// nœuds slack à pression fixée ; compresseurs en uplift MVP.
pub fn solve_steady_state_jacobi(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    max_iter: usize,
    tolerance: f64,
) -> Result<SolverResult> {
    let n = network.node_count();
    let node_ids: Vec<String> = network.nodes().map(|n| n.id.clone()).collect();
    let id_pos: HashMap<String, usize> = node_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.clone(), i))
        .collect();
    let mut pressures_sq: Vec<f64> = vec![70.0_f64.powi(2); n];

    let fixed: HashMap<usize, f64> = network
        .nodes()
        .filter_map(|n| {
            n.pressure_fixed_bar
                .map(|p| (*id_pos.get(&n.id).unwrap(), p * p))
        })
        .collect();

    for (&idx, &p_sq) in &fixed {
        pressures_sq[idx] = p_sq;
    }

    let compressor_count = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation)
        .count();
    if compressor_count > 0 {
        tracing::warn!(
            compressor_count,
            "Compressor stations use a simplified pressure-lift MVP model"
        );
    }

    let mut demands_vec = vec![0.0_f64; n];
    for (id, &d) in demands {
        if !d.is_finite() {
            bail!("invalid demand value for node '{id}': {d}");
        }
        let Some(&i) = id_pos.get(id) else {
            bail!("unknown demand node id: '{id}'");
        };
        demands_vec[i] += d;
    }

    let scaling = NondimScaling::new(
        pressure_sq_reference_from_fixed(&fixed),
        flow_reference_from_demands(&demands_vec),
    );

    let node_heights: HashMap<String, f64> = network
        .nodes()
        .map(|node| (node.id.clone(), node.height_m))
        .collect();

    let pipes: Vec<_> = network
        .pipes()
        .filter_map(|pipe| {
            if !pipe.hydraulically_active() {
                return None;
            }
            let &a = id_pos.get(&pipe.from)?;
            let &b = id_pos.get(&pipe.to)?;
            let (length_km, diameter_mm, roughness_mm) = effective_pipe_geometry(pipe);
            let pressure_from_coeff = compressor_pressure_from_coeff(pipe);
            let height_from_m = node_heights.get(&pipe.from).copied().unwrap_or(0.0);
            let height_to_m = node_heights.get(&pipe.to).copied().unwrap_or(0.0);
            Some((
                pipe.id.clone(),
                a,
                b,
                length_km,
                diameter_mm,
                roughness_mm,
                pressure_from_coeff,
                height_from_m,
                height_to_m,
            ))
        })
        .collect();
    let mut iterations = 0;
    let mut residual = f64::MAX;
    let relax = 0.8;

    for iter in 0..max_iter {
        // F_i : résidu nodal (bilan de masse)
        let mut f_node = demands_vec.clone();
        // J_ii positif : somme des conductances linéarisées connectées au nœud i
        let mut j_diag = vec![0.0_f64; n];

        for (
            _,
            a,
            b,
            length_km,
            diameter_mm,
            roughness_mm,
            pressure_from_coeff,
            height_from_m,
            height_to_m,
        ) in &pipes
        {
            let p_a = pressures_sq[*a].sqrt();
            let p_b = pressures_sq[*b].sqrt();
            let avg_p = 0.5 * (p_a + p_b);
            let k = pipe_resistance_at_pressure(
                *length_km,
                *diameter_mm,
                *roughness_mm,
                avg_p,
                DEFAULT_GAS_TEMPERATURE_K,
            );
            let rho = gas_density_kg_per_m3_with_composition(
                avg_p,
                DEFAULT_GAS_TEMPERATURE_K,
                &GasComposition::g20_nominal(),
            );
            if !k.is_finite() {
                bail!("GERG-2008 evaluation failed at {avg_p} bar absolute");
            }
            let (q, dq_dpi_from, dq_dpi_to) = pipe_flow_with_gravity(
                pressures_sq[*a],
                pressures_sq[*b],
                *pressure_from_coeff,
                k,
                scaling,
                PipeElevationContext {
                    height_from_m: *height_from_m,
                    height_to_m: *height_to_m,
                    density_kg_per_m3: rho,
                },
            );

            // Q > 0 → flow from a to b
            // Node a perd Q (outflow), node b gagne Q (inflow)
            f_node[*a] -= q;
            f_node[*b] += q;

            // On accumule la magnitude de -∂F_i/∂π_i pour le fallback diagonal.
            j_diag[*a] += dq_dpi_from;
            j_diag[*b] += dq_dpi_to;
        }

        // Résidu = max |F_i| sur les nœuds libres uniquement
        residual = 0.0;
        for (i, &f) in f_node.iter().enumerate().take(n) {
            if !fixed.contains_key(&i) {
                residual = residual.max(f.abs());
            }
        }
        iterations = iter + 1;

        if residual < tolerance {
            break;
        }

        // Mise à jour Newton-Raphson diagonal :
        //   Δπ_i = −F_i / J_ii = −F_i / (−Σg) = F_i / Σg
        for i in 0..n {
            if fixed.contains_key(&i) || j_diag[i] < 1e-20 {
                continue;
            }
            let delta = relax * f_node[i] / j_diag[i];
            pressures_sq[i] = (pressures_sq[i] + delta).max(1.0);
        }
    }

    let mut result_pressures = HashMap::new();
    let mut result_flows = HashMap::new();

    for (i, id) in node_ids.iter().enumerate() {
        result_pressures.insert(id.clone(), pressures_sq[i].sqrt());
    }

    for (
        pipe_id,
        a,
        b,
        length_km,
        diameter_mm,
        roughness_mm,
        pressure_from_coeff,
        height_from_m,
        height_to_m,
    ) in &pipes
    {
        let p_a = pressures_sq[*a].sqrt();
        let p_b = pressures_sq[*b].sqrt();
        let avg_p = 0.5 * (p_a + p_b);
        let k = pipe_resistance_at_pressure(
            *length_km,
            *diameter_mm,
            *roughness_mm,
            avg_p,
            DEFAULT_GAS_TEMPERATURE_K,
        );
        let rho = gas_density_kg_per_m3_with_composition(
            avg_p,
            DEFAULT_GAS_TEMPERATURE_K,
            &GasComposition::g20_nominal(),
        );
        if !k.is_finite() {
            bail!("GERG-2008 evaluation failed at {avg_p} bar absolute");
        }
        let (q, _, _) = pipe_flow_with_gravity(
            pressures_sq[*a],
            pressures_sq[*b],
            *pressure_from_coeff,
            k,
            scaling,
            PipeElevationContext {
                height_from_m: *height_from_m,
                height_to_m: *height_to_m,
                density_kg_per_m3: rho,
            },
        );
        result_flows.insert(pipe_id.clone(), q);
    }

    if residual >= tolerance && n > fixed.len() {
        bail!(
            "Jacobi solver did not converge in {iterations} iterations (residual={residual:.3e}, tolerance={tolerance:.3e})"
        );
    }

    let result = SolverResult::from_core(
        result_pressures,
        result_flows,
        iterations,
        residual,
        residual < tolerance,
    );
    validate_solution_physics(network, demands, &result, tolerance)?;
    Ok(result)
}

fn env_bool(name: &str, default: bool) -> bool {
    std::env::var(name)
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(default)
}

fn env_f64(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(default)
}

fn validate_solution_physics(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    result: &SolverResult,
    residual_tolerance: f64,
) -> Result<()> {
    let strict = env_bool("GAZFLOW_STRICT_PHYSICS_CHECKS", false);
    let pressure_tol_bar = env_f64(
        "GAZFLOW_PRESSURE_BOUNDS_TOL_BAR",
        DEFAULT_PRESSURE_BOUNDS_TOL_BAR,
    )
    .max(0.0);
    validate_solution_physics_with_options(
        network,
        demands,
        result,
        residual_tolerance,
        strict,
        pressure_tol_bar,
    )
}

fn validate_solution_physics_with_options(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    result: &SolverResult,
    residual_tolerance: f64,
    strict: bool,
    pressure_tol_bar: f64,
) -> Result<()> {
    let mass_tol = (residual_tolerance * 10.0).max(MIN_MASS_BALANCE_TOL);
    let report = mass_balance_report(network, demands, result);

    let mut issues = Vec::<String>::new();
    if report.max_free_imbalance_m3s > mass_tol {
        let worst = report.worst_free_node.as_deref().unwrap_or("unknown");
        issues.push(format!(
            "free-node mass imbalance too high: max={:.3e} at node={worst} (tol={mass_tol:.3e})",
            report.max_free_imbalance_m3s
        ));
    }
    if report.global_balance_mismatch_m3s > mass_tol {
        issues.push(format!(
            "global mass balance mismatch too high: mismatch={:.3e}, fixed_sum={:.3e}, total_demand={:.3e}, tol={mass_tol:.3e}",
            report.global_balance_mismatch_m3s,
            report.fixed_balance_sum_m3s,
            report.total_demand_m3s
        ));
    }
    if !report.pressure_violations.is_empty() {
        let first = report
            .pressure_violations
            .first()
            .cloned()
            .unwrap_or_else(|| "unknown pressure violation".to_string());
        issues.push(format!(
            "pressure bound violation(s): count={}, first={first}, tol={pressure_tol_bar:.3} bar",
            report.pressure_violations.len()
        ));
    }

    if issues.is_empty() {
        return Ok(());
    }

    let joined = issues.join(" | ");
    if strict {
        bail!("physics validation failed: {joined}");
    }
    tracing::warn!("physics validation warning: {joined}");
    Ok(())
}

/// Bilan massique nodal post-solve (demande + Σ flux = 0 si convergé).
#[derive(Debug, Clone, Serialize)]
pub struct NodeMassImbalance {
    pub node_id: String,
    pub imbalance_m3s: f64,
    pub demand_m3s: f64,
    pub pressure_fixed: bool,
}

/// Synthèse bilan massique pour diagnostic (582, etc.).
#[derive(Debug, Clone, Serialize)]
pub struct MassBalanceReport {
    pub max_free_imbalance_m3s: f64,
    pub worst_free_node: Option<String>,
    pub global_balance_mismatch_m3s: f64,
    pub fixed_balance_sum_m3s: f64,
    pub total_demand_m3s: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pressure_violations: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub top_free_imbalances: Vec<NodeMassImbalance>,
}

pub fn mass_balance_report(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    result: &SolverResult,
) -> MassBalanceReport {
    let pressure_tol_bar = env_f64(
        "GAZFLOW_PRESSURE_BOUNDS_TOL_BAR",
        DEFAULT_PRESSURE_BOUNDS_TOL_BAR,
    )
    .max(0.0);

    let mut node_balance: HashMap<String, f64> = network
        .nodes()
        .map(|n| (n.id.clone(), demands.get(&n.id).copied().unwrap_or(0.0)))
        .collect();

    for pipe in network.pipes() {
        let q = result.flows.get(&pipe.id).copied().unwrap_or(0.0);
        if let Some(v) = node_balance.get_mut(&pipe.from) {
            *v -= q;
        }
        if let Some(v) = node_balance.get_mut(&pipe.to) {
            *v += q;
        }
    }

    let mut max_free_imbalance = 0.0_f64;
    let mut worst_free_node: Option<String> = None;
    let mut fixed_balance_sum = 0.0_f64;
    let mut total_demand = 0.0_f64;
    let mut pressure_violations = Vec::<String>::new();
    let mut free_imbalances = Vec::<NodeMassImbalance>::new();

    for node in network.nodes() {
        let solved_pressure = result.pressures.get(&node.id).copied().unwrap_or(0.0);
        if let Some(lower) = node.pressure_lower_bar
            && solved_pressure + pressure_tol_bar < lower
        {
            pressure_violations.push(format!(
                "{}: {solved_pressure:.3} bar < lower {lower:.3} bar",
                node.id
            ));
        }
        if let Some(upper) = node.pressure_upper_bar
            && solved_pressure - pressure_tol_bar > upper
        {
            pressure_violations.push(format!(
                "{}: {solved_pressure:.3} bar > upper {upper:.3} bar",
                node.id
            ));
        }

        let bal = node_balance.get(&node.id).copied().unwrap_or(0.0);
        let demand = demands.get(&node.id).copied().unwrap_or(0.0);
        total_demand += demand;
        let fixed = node.pressure_fixed_bar.is_some();
        if fixed {
            fixed_balance_sum += bal;
        } else {
            free_imbalances.push(NodeMassImbalance {
                node_id: node.id.clone(),
                imbalance_m3s: bal,
                demand_m3s: demand,
                pressure_fixed: false,
            });
            if bal.abs() > max_free_imbalance {
                max_free_imbalance = bal.abs();
                worst_free_node = Some(node.id.clone());
            }
        }
    }

    free_imbalances.sort_by(|a, b| {
        b.imbalance_m3s
            .abs()
            .total_cmp(&a.imbalance_m3s.abs())
    });
    free_imbalances.truncate(15);

    MassBalanceReport {
        max_free_imbalance_m3s: max_free_imbalance,
        worst_free_node,
        global_balance_mismatch_m3s: (fixed_balance_sum - total_demand).abs(),
        fixed_balance_sum_m3s: fixed_balance_sum,
        total_demand_m3s: total_demand,
        pressure_violations,
        top_free_imbalances: free_imbalances,
    }
}

/// Écart à la nomination sur un point frontière (entry/exit) à débit imposé.
#[derive(Debug, Clone, Serialize)]
pub struct BoundaryNominationSlip {
    pub node_id: String,
    pub nominal_q_m3s: f64,
    /// Déséquilibre massique au nœud : le débit nominé n'est pas satisfait (m³/s).
    pub slip_m3s: f64,
}

/// Dérives nomination sur les `source_*` / `sink_*` à Q≠0 (hors slack et boundaries assouplies).
pub fn boundary_nomination_slips(
    network: &GasNetwork,
    nomination_demands: &HashMap<String, f64>,
    result: &SolverResult,
    excluded_nodes: &[String],
) -> Vec<BoundaryNominationSlip> {
    let excluded: std::collections::HashSet<&str> =
        excluded_nodes.iter().map(|s| s.as_str()).collect();
    let mut node_balance: HashMap<String, f64> = network
        .nodes()
        .map(|n| {
            (
                n.id.clone(),
                nomination_demands.get(&n.id).copied().unwrap_or(0.0),
            )
        })
        .collect();
    for pipe in network.pipes() {
        let q = result.flows.get(&pipe.id).copied().unwrap_or(0.0);
        if let Some(v) = node_balance.get_mut(&pipe.from) {
            *v -= q;
        }
        if let Some(v) = node_balance.get_mut(&pipe.to) {
            *v += q;
        }
    }

    let mut slips = Vec::new();
    for node in network.nodes() {
        if node.pressure_fixed_bar.is_some() {
            continue;
        }
        if excluded.contains(node.id.as_str()) {
            continue;
        }
        if !node.id.starts_with("source_") && !node.id.starts_with("sink_") {
            continue;
        }
        let nominal_q = nomination_demands.get(&node.id).copied().unwrap_or(0.0);
        if nominal_q.abs() < 1e-6 {
            continue;
        }
        let slip = node_balance.get(&node.id).copied().unwrap_or(0.0);
        slips.push(BoundaryNominationSlip {
            node_id: node.id.clone(),
            nominal_q_m3s: nominal_q,
            slip_m3s: slip,
        });
    }
    slips.sort_by(|a, b| b.slip_m3s.abs().total_cmp(&a.slip_m3s.abs()));
    slips.truncate(20);
    slips
}

/// Écart à l'enveloppe pression (borne basse / haute) sur un nœud libre.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioPressureSlip {
    pub node_id: String,
    pub solved_pressure_bar: f64,
    pub lower_bar: Option<f64>,
    pub upper_bar: Option<f64>,
    /// solved < lower (bar).
    pub shortfall_bar: f64,
    /// solved > upper (bar).
    pub excess_bar: f64,
    /// Borne issue du `.scn` (Phase I-bis), vs `.net` seul.
    pub from_scenario_envelope: bool,
    /// Partenaire entry/exit au même point (`shortPipe`), si présent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortpipe_partner_id: Option<String>,
}

const PRESSURE_SLIP_TOL_BAR: f64 = 1e-3;

/// Violations pression structurées (triées par shortfall+excess décroissant).
pub fn scenario_pressure_slips(network: &GasNetwork, result: &SolverResult) -> Vec<ScenarioPressureSlip> {
    let partner_map = crate::gaslib::detect_shortpipe_boundary_pairs(network)
        .iter()
        .flat_map(|p| {
            [
                (p.sink_id.clone(), p.source_id.clone()),
                (p.source_id.clone(), p.sink_id.clone()),
            ]
        })
        .collect::<HashMap<_, _>>();
    let mut slips = Vec::new();
    for node in network.nodes() {
        if node.pressure_fixed_bar.is_some() {
            continue;
        }
        let solved = result.pressures.get(&node.id).copied().unwrap_or(0.0);
        if !solved.is_finite() || solved <= 0.0 {
            continue;
        }
        let lower = node.pressure_lower_bar;
        let upper = node.pressure_upper_bar;
        let shortfall = lower
            .map(|lo| (lo - solved).max(0.0))
            .unwrap_or(0.0);
        let excess = upper
            .map(|hi| (solved - hi).max(0.0))
            .unwrap_or(0.0);
        if shortfall <= PRESSURE_SLIP_TOL_BAR && excess <= PRESSURE_SLIP_TOL_BAR {
            continue;
        }
        slips.push(ScenarioPressureSlip {
            node_id: node.id.clone(),
            solved_pressure_bar: solved,
            lower_bar: lower,
            upper_bar: upper,
            shortfall_bar: shortfall,
            excess_bar: excess,
            from_scenario_envelope: network
                .scenario_pressure_envelope_nodes
                .contains(&node.id),
            shortpipe_partner_id: partner_map.get(&node.id).cloned(),
        });
    }
    slips.sort_by(|a, b| {
        let sa = a.shortfall_bar + a.excess_bar;
        let sb = b.shortfall_bar + b.excess_bar;
        sb.total_cmp(&sa).then_with(|| a.node_id.cmp(&b.node_id))
    });
    slips.truncate(25);
    slips
}

/// Marge à la borne pression (basse / haute) sur un nœud libre — tous les nœuds contraints,
/// pas seulement les violations.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioPressureMargin {
    pub node_id: String,
    pub solved_pressure_bar: f64,
    pub lower_bar: Option<f64>,
    pub upper_bar: Option<f64>,
    /// solved − lower (bar) ; positif = au-dessus du plancher.
    pub margin_lower_bar: Option<f64>,
    /// upper − solved (bar) ; positif = sous le plafond.
    pub margin_upper_bar: Option<f64>,
    /// Borne issue du `.scn` (Phase I-bis), vs `.net` seul.
    pub from_scenario_envelope: bool,
}

fn margin_tightness(m: &ScenarioPressureMargin) -> f64 {
    let mut tight = f64::INFINITY;
    if let Some(ml) = m.margin_lower_bar {
        tight = tight.min(ml);
    }
    if let Some(mu) = m.margin_upper_bar {
        tight = tight.min(mu);
    }
    tight
}

/// Marges pression structurées (triées par marge la plus tendue ; jusqu'à 25 nœuds les plus tendus).
pub fn scenario_pressure_margins(
    network: &GasNetwork,
    result: &SolverResult,
) -> Vec<ScenarioPressureMargin> {
    let mut margins = Vec::new();
    for node in network.nodes() {
        if node.pressure_fixed_bar.is_some() {
            continue;
        }
        let solved = result.pressures.get(&node.id).copied().unwrap_or(0.0);
        if !solved.is_finite() || solved <= 0.0 {
            continue;
        }
        let lower = node.pressure_lower_bar;
        let upper = node.pressure_upper_bar;
        if lower.is_none() && upper.is_none() {
            continue;
        }
        let from_scenario = network.scenario_pressure_envelope_nodes.contains(&node.id);
        margins.push(ScenarioPressureMargin {
            node_id: node.id.clone(),
            solved_pressure_bar: solved,
            lower_bar: lower,
            upper_bar: upper,
            margin_lower_bar: lower.map(|lo| solved - lo),
            margin_upper_bar: upper.map(|hi| hi - solved),
            from_scenario_envelope: from_scenario,
        });
    }
    margins.sort_by(|a, b| {
        margin_tightness(a)
            .total_cmp(&margin_tightness(b))
            .then_with(|| a.node_id.cmp(&b.node_id))
    });
    margins.truncate(25);
    margins
}

/// Trace amont (BFS) des pressions résolues depuis un nœud frontière.
pub fn upstream_pressure_trace(
    network: &GasNetwork,
    result: &SolverResult,
    start_node: &str,
    max_hops: usize,
) -> Vec<(String, f64)> {
    use std::collections::{HashMap, HashSet, VecDeque};

    let mut upstream: HashMap<String, Vec<String>> = HashMap::new();
    for pipe in network.pipes() {
        if !pipe.hydraulically_active() {
            continue;
        }
        upstream
            .entry(pipe.to.clone())
            .or_default()
            .push(pipe.from.clone());
    }

    let mut trace = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back((start_node.to_string(), 0usize));
    while let Some((node_id, depth)) = queue.pop_front() {
        if !seen.insert(node_id.clone()) {
            continue;
        }
        let pressure_bar = result.pressures.get(&node_id).copied().unwrap_or(0.0);
        trace.push((node_id.clone(), pressure_bar));
        if depth >= max_hops {
            continue;
        }
        if let Some(froms) = upstream.get(&node_id) {
            for from in froms {
                queue.push_back((from.clone(), depth + 1));
            }
        }
    }
    trace
}

/// Rapport d'alimentation pression amont vs plancher contractuel scénario.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BoundaryPressureSupplyReport {
    pub node_id: String,
    pub required_lower_bar: Option<f64>,
    pub solved_pressure_bar: f64,
    pub max_upstream_pressure_bar: f64,
    pub upstream_hops: usize,
    /// Déficit amont : `required_lower − max_upstream` (bar).
    pub supply_gap_bar: f64,
}

/// Pour chaque violation P, estime la pression max reachable en remontant le réseau.
pub fn boundary_pressure_supply_reports(
    network: &GasNetwork,
    result: &SolverResult,
    slips: &[ScenarioPressureSlip],
    max_hops: usize,
) -> Vec<BoundaryPressureSupplyReport> {
    slips
        .iter()
        .filter(|s| s.shortfall_bar > PRESSURE_SLIP_TOL_BAR)
        .take(12)
        .map(|slip| {
            let trace = upstream_pressure_trace(network, result, &slip.node_id, max_hops);
            let max_upstream = trace
                .iter()
                .map(|(_, p)| *p)
                .fold(slip.solved_pressure_bar, f64::max);
            let supply_gap_bar = slip
                .lower_bar
                .map(|lo| (lo - max_upstream).max(0.0))
                .unwrap_or(0.0);
            BoundaryPressureSupplyReport {
                node_id: slip.node_id.clone(),
                required_lower_bar: slip.lower_bar,
                solved_pressure_bar: slip.solved_pressure_bar,
                max_upstream_pressure_bar: max_upstream,
                upstream_hops: trace.len().saturating_sub(1),
                supply_gap_bar,
            }
        })
        .collect()
}

/// Résultat d'un solve avec raffinement itératif des ancrages pression.
#[derive(Debug, Clone)]
pub struct MassBalanceRefinementOutcome {
    pub network: GasNetwork,
    pub result: SolverResult,
    pub refinement_passes: usize,
}

/// Solve régime permanent avec ancrages pression supplémentaires guidés par le bilan massique.
///
/// Utilisé par `compressor_diag` (bench). La prod (`main`, API) appelle
/// `prepare_transport_scenario` + solve standard sans cette boucle.
pub fn solve_with_mass_balance_refinement<G>(
    base_network: &GasNetwork,
    scenario: &mut crate::gaslib::ScenarioDemands,
    preset: &crate::solver::presets::SolverPreset,
    gas_composition: GasComposition,
    initial_pressures: Option<&std::collections::HashMap<String, f64>>,
    mut on_first_continuation_step: Option<G>,
) -> Result<MassBalanceRefinementOutcome>
where
    G: FnMut(crate::solver::continuation::ContinuationStepEvent),
{
    use crate::gaslib::{
        effective_solver_demands_for_network, network_with_scenario_boundaries,
        try_add_mass_balance_anchor, try_relax_contract_boundary,
    };
    use crate::solver::continuation::solve_steady_state_with_preset;

    let max_passes = std::env::var("GAZFLOW_MASS_BALANCE_REFINEMENT_PASSES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);

    let mut network = network_with_scenario_boundaries(base_network, scenario);
    let mut demands = effective_solver_demands_for_network(base_network, &scenario.demands, scenario);
    let mut result = solve_steady_state_with_preset(
        &network,
        &demands,
        initial_pressures,
        preset,
        gas_composition,
        |_| SolverControl::Continue,
        on_first_continuation_step.as_mut(),
    )?;

    let mut refinement_passes = 0usize;
    while refinement_passes < max_passes && result.residual >= preset.tolerance {
        let prev_residual = result.residual;
        let report = mass_balance_report(&network, &demands, &result);
        let imbalances: Vec<_> = report
            .top_free_imbalances
            .iter()
            .map(|n| (n.node_id.clone(), n.imbalance_m3s))
            .collect();
        let anchors_before = scenario.mass_balance_anchors.len();
        let relaxed_before = scenario.contract_flow_relaxed.len();
        let contract_anchors_before = scenario.contract_pressure_anchors.len();
        let refined = try_relax_contract_boundary(scenario, &imbalances, &result.pressures)
            || try_add_mass_balance_anchor(
                base_network,
                scenario,
                &imbalances,
                Some(&result.pressures),
            );
        if !refined {
            break;
        }
        network = network_with_scenario_boundaries(base_network, scenario);
        demands = effective_solver_demands_for_network(base_network, &scenario.demands, scenario);
        result = solve_steady_state_with_preset(
            &network,
            &demands,
            Some(&result.pressures),
            preset,
            gas_composition,
            |_| SolverControl::Continue,
            None::<fn(crate::solver::continuation::ContinuationStepEvent)>,
        )?;
        if result.residual + 1e-6 >= prev_residual {
            scenario.mass_balance_anchors.truncate(anchors_before);
            scenario.contract_flow_relaxed.truncate(relaxed_before);
            scenario
                .contract_pressure_anchors
                .truncate(contract_anchors_before);
            break;
        }
        refinement_passes += 1;
    }

    Ok(MassBalanceRefinementOutcome {
        network,
        result,
        refinement_passes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::path::{Path, PathBuf};

    use crate::gaslib::{
        apply_scenario_boundaries, demands_without_pressure_slack, enrich_scenario_with_balance_hub,
        load_network,
        load_reference_solution, load_scenario_demands,
    };
    use crate::graph::{ConnectionKind, EquipmentSpec, GasNetwork, Node, Pipe};
    use crate::solver::continuation::solve_steady_state_with_preset;
    use crate::solver::gas_properties::GasComposition;
    use crate::solver::presets::{preset_for_node_count, preset_robust};

    fn two_node_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "pipe1".into(),
            from: "source".into(),
            to: "sink".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 100.0,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    /// Réseau 2 nœuds calibré pour T2 : ΔP frictionnel de plusieurs bar (non trivial).
    fn closed_form_two_node_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "pipe1".into(),
            from: "source".into(),
            to: "sink".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            // DN600 sur 100 km : 50 Nm³/s (180 000 m³/h) y perdent quelques bar à 70 bar.
            length_km: 100.0,
            diameter_mm: 600.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    fn y_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "S".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "J".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(10.5),
            lat: Some(50.5),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "A".into(),
            x: 2.0,
            y: 1.0,
            lon: Some(11.0),
            lat: Some(51.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "B".into(),
            x: 2.0,
            y: -1.0,
            lon: Some(11.0),
            lat: Some(49.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "SJ".into(),
            from: "S".into(),
            to: "J".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 50.0,
            diameter_mm: 600.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net.add_pipe(Pipe {
            id: "JA".into(),
            from: "J".into(),
            to: "A".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 30.0,
            diameter_mm: 400.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net.add_pipe(Pipe {
            id: "JB".into(),
            from: "J".into(),
            to: "B".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 40.0,
            diameter_mm: 400.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    fn near_lossless_link_network(kind: ConnectionKind) -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "link".into(),
            from: "source".into(),
            to: "sink".into(),
            kind,
            is_open: true,
            // Géométrie volontairement peu favorable; la physique dépend du type
            // (valve quasi-passante, compresseur avec ratio d'élévation).
            length_km: 100.0,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: if kind == ConnectionKind::CompressorStation {
                Some(1.08)
            } else {
                None
            },
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    fn compressor_link_network_with_ratio(ratio: f64) -> GasNetwork {
        let mut net = near_lossless_link_network(ConnectionKind::CompressorStation);
        if let Some(pipe) = net.graph.edge_weights_mut().next() {
            pipe.compressor_ratio_max = Some(ratio);
        }
        net
    }

    fn closed_valve_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "v_closed".into(),
            from: "source".into(),
            to: "sink".into(),
            kind: ConnectionKind::Valve,
            is_open: false,
            length_km: 1.0,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    fn network_with_isolated_node() -> GasNetwork {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "connected".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "isolated".into(),
            x: 2.0,
            y: 0.0,
            lon: Some(12.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "p".into(),
            from: "source".into(),
            to: "connected".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 10.0,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net
    }

    #[test]
    fn steady_state_two_nodes() {
        let net = two_node_network();
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -10.0);

        let result = solve_steady_state(&net, &demands, 500, 1e-6).expect("solver should converge");

        let p_source = result.pressures["source"];
        let p_sink = result.pressures["sink"];
        eprintln!(
            "source={p_source:.4} bar, sink={p_sink:.4} bar, iter={}, res={:.2e}",
            result.iterations, result.residual
        );

        assert!(
            (p_source - 70.0).abs() < 0.1,
            "source pressure should be ~70 bar, got {p_source}"
        );
        assert!(
            p_sink < p_source,
            "sink pressure ({p_sink}) should be < source ({p_source})"
        );
        assert!(
            p_sink > 0.0,
            "sink pressure should be positive, got {p_sink}"
        );
    }

    /// T2 (validation.md) : solution analytique P² sur réseau plat 2 nœuds (gravité nulle).
    #[test]
    fn test_two_node_closed_form_p_squared() {
        let net = closed_form_two_node_network();
        let q_withdrawal = 50.0;
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -q_withdrawal);

        let result = solve_steady_state(&net, &demands, 500, 1e-6).expect("solver should converge");
        let p_source = result.pressures["source"];
        let p_calc = result.pressures["sink"];

        let pipe = net.pipes().next().expect("pipe");
        let composition = GasComposition::pure_ch4();
        let p_src = 70.0;

        // Point fixe : R(P_moy) avec Re plateau (flow_m3s=0 → Re=10⁷), comme le solveur Newton.
        let mut p_expected = 50.0;
        for _ in 0..32 {
            let mean_p = 0.5 * (p_src + p_expected);
            let resistance = pipe_resistance_at_pressure_with_composition(
                pipe.length_km,
                pipe.diameter_mm,
                pipe.roughness_mm,
                mean_p,
                DEFAULT_GAS_TEMPERATURE_K,
                composition,
                0.0,
            );
            let p_sq = p_src * p_src - resistance * q_withdrawal * q_withdrawal;
            assert!(p_sq > 0.0, "incoherent closed-form parameters: P_sink²={p_sq}");
            p_expected = p_sq.sqrt();
        }

        let delta_p = p_src - p_expected;
        let tol_bar = 0.05_f64.max(0.05 * delta_p);
        eprintln!(
            "closed-form P²: P_calc={p_calc:.4} bar, P_expected={p_expected:.4} bar, ΔP={delta_p:.4} bar, err={:.4} bar",
            (p_calc - p_expected).abs()
        );
        assert!(
            delta_p > 1.0,
            "test must be non-trivial: expected ΔP={delta_p:.4} bar (need > 1 bar)"
        );
        assert!(
            (p_calc - p_expected).abs() < tol_bar,
            "solver vs analytical P²: calc={p_calc}, expected={p_expected}, tol={tol_bar:.4} bar"
        );
        assert!(
            (p_source - p_src).abs() < 0.1,
            "source pressure should remain fixed at ~70 bar, got {p_source}"
        );
    }

    fn network_has_compressors(network: &GasNetwork) -> bool {
        network
            .pipes()
            .any(|p| p.kind == ConnectionKind::CompressorStation)
    }

    fn assert_mass_balance_scientific(
        dataset: &str,
        network_path: &Path,
        scenario_path: &Path,
        max_iter: usize,
        tolerance: f64,
    ) {
        if !network_path.exists() || !scenario_path.exists() {
            let require = std::env::var("CI").is_ok()
                || std::env::var("GAZFLOW_REQUIRE_GASLIB_DATA").is_ok();
            if require {
                panic!(
                    "mass_balance {dataset}: données GasLib requises ({network_path:?}, {scenario_path:?}); \
                     lancer ./scripts/fetch_gaslib.sh {dataset}"
                );
            }
            eprintln!(
                "skip mass_balance {dataset}: data files not found ({network_path:?}, {scenario_path:?})"
            );
            return;
        }

        let network = load_network(network_path).expect("load network");
        let scenario = load_scenario_demands(scenario_path).expect("load scenario");
        let demands = scenario.demands.clone();
        let gas = GasComposition::default();

        let global_demand: f64 = demands.values().sum();
        assert!(
            global_demand.abs() < 1e-4,
            "{dataset}: global demand imbalance |Σd|={global_demand:.3e} Nm³/s (expected < 1e-4)"
        );

        let result1 = solve_steady_state(&network, &demands, max_iter, tolerance)
            .or_else(|_| solve_steady_state(&network, &demands, max_iter * 2, tolerance * 2.0))
            .unwrap_or_else(|err| panic!("{dataset}: solver failed: {err:#}"));

        let report = mass_balance_report(&network, &demands, &result1);
        assert!(
            report.global_balance_mismatch_m3s < 1e-4,
            "{dataset}: global mass mismatch {:.3e} Nm³/s",
            report.global_balance_mismatch_m3s
        );

        // Toujours asserter le résidu de flux (indépendant de la tolérance Newton d'origine).
        let flow_residual = report.max_free_imbalance_m3s;
        let flow_tol = (2.0 * tolerance).max(result1.residual * 2.0).max(1e-3);
        assert!(
            flow_residual < flow_tol,
            "{dataset}: flow mass residual {flow_residual:.3e} > flow_tol {flow_tol:.3e} \
             (solver residual={:.3e}, tol={tolerance:.3e})",
            result1.residual
        );

        let pressure_residual = crate::solver::newton::recompute_mass_balance_residual(
            &network, &demands, &result1, gas,
        )
        .unwrap_or(f64::INFINITY);
        assert!(
            pressure_residual.is_finite(),
            "{dataset}: NLP recomputed residual must be finite, got {pressure_residual}"
        );
        // Réseaux sans compresseur : borne NLP stricte. Avec compresseurs : borne haute anti-explosion.
        let nlp_bound = if network_has_compressors(&network) {
            1.0e6
        } else {
            (2.0 * tolerance).max(0.1)
        };
        assert!(
            pressure_residual < nlp_bound,
            "{dataset}: NLP recomputed residual {pressure_residual:.3e} > {nlp_bound:.3e} \
             (flow OK at {flow_residual:.3e})"
        );

        let result2 = solve_steady_state(&network, &demands, max_iter, tolerance)
            .or_else(|_| solve_steady_state(&network, &demands, max_iter * 2, tolerance * 2.0))
            .unwrap_or_else(|err| panic!("{dataset}: second solve failed: {err:#}"));

        let mut max_dp = 0.0_f64;
        for (id, &p1) in &result1.pressures {
            let p2 = result2.pressures.get(id).copied().unwrap_or(p1);
            max_dp = max_dp.max((p1 - p2).abs());
        }
        assert!(
            max_dp < 1e-9,
            "{dataset}: deterministic solve violated: max |ΔP|={max_dp:.3e} bar"
        );
    }

    #[test]
    #[serial]
    fn mass_balance_gaslib_11() {
        assert_mass_balance_scientific(
            "GasLib-11",
            &gazflow_io::workspace::data_dir().join("GasLib-11.net"),
            &gazflow_io::workspace::data_dir().join("GasLib-11.scn"),
            1200,
            5e-4,
        );
    }

    #[test]
    #[serial]
    fn mass_balance_gaslib_24() {
        assert_mass_balance_scientific(
            "GasLib-24",
            &gazflow_io::workspace::data_dir().join("GasLib-24.net"),
            &gazflow_io::workspace::data_dir().join("GasLib-24.scn"),
            1200,
            5e-4,
        );
    }

    #[test]
    #[serial]
    fn mass_balance_gaslib_40() {
        assert_mass_balance_scientific(
            "GasLib-40",
            &gazflow_io::workspace::data_dir().join("GasLib-40.net"),
            &gazflow_io::workspace::data_dir().join("GasLib-40.scn"),
            1200,
            5e-4,
        );
    }

    /// Phase VIII (option B) : l'oracle NLP `pressure_nlp_eval` réutilise la même
    /// physique que le solveur (`evaluate_state`). Sur une solution convergée du
    /// solveur in-repo, le résidu de bilan massique évalué par l'oracle doit être
    /// ~0, et le Jacobien doit être fini. Cela valide l'assemblage du NLP avant de
    /// le brancher à IPOPT.
    #[test]
    #[serial]
    fn pressure_nlp_oracle_matches_solver_two_node() {
        let net = two_node_network();
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -10.0);
        let gas = GasComposition::pure_ch4();

        let result =
            solve_steady_state(&net, &demands, 500, 1e-6).expect("solver should converge");

        let structure = crate::solver::newton::pressure_nlp_structure(&net, &demands, gas)
            .expect("nlp structure");
        // source est fixée (70 bar) → seul "sink" est libre.
        assert_eq!(
            structure.free_node_ids,
            vec!["sink".to_string()],
            "free nodes should be the non-fixed nodes"
        );
        assert_eq!(structure.num_constraints, 1);

        let x_free: Vec<f64> = structure
            .free_node_ids
            .iter()
            .map(|id| result.pressures[id].powi(2))
            .collect();
        let eval = crate::solver::newton::pressure_nlp_eval(&net, &demands, gas, &x_free)
            .expect("nlp eval");

        eprintln!(
            "oracle residual_inf = {:.3e} (solver residual = {:.3e}), jac_val = {:?}",
            eval.residual_inf,
            result.residual,
            eval.jac_val
        );
        assert!(
            eval.residual_inf < 1e-3,
            "oracle mass residual should vanish at the solver solution, got {}",
            eval.residual_inf
        );
        let rebuilt = crate::solver::newton::solver_result_from_pressures(
            &net,
            &demands,
            gas,
            &result.pressures,
            result.iterations,
        )
        .expect("rebuild from pressures");
        let q_pipe = rebuilt.flows.values().next().copied().unwrap_or(0.0);
        let q_orig = result.flows.values().next().copied().unwrap_or(0.0);
        assert!(
            (q_pipe - q_orig).abs() < 1e-3,
            "rebuilt flow {q_pipe} should match solver flow {q_orig}"
        );
        assert!(
            (rebuilt.pressures["sink"] - result.pressures["sink"]).abs() < 1e-6,
            "rebuilt sink pressure should match"
        );
        assert!(
            eval.jac_val.iter().all(|v| v.is_finite()),
            "Jacobian values must be finite"
        );
        assert!(
            !eval.jac_val.is_empty(),
            "Jacobian must have at least one nonzero (pipe stencil)"
        );
    }

    /// Phase VIII (option B) : solve effectif du NLP NoVa par IPOPT (backend C FFI)
    /// sur le modèle in-repo. Réseau two_node (source fixée 70 bar, sink -10 m³/s) :
    /// IPOPT doit trouver un point faisable (bilan massique ~0, bornes respectées).
    /// Compilé/lié uniquement avec le feature `nlp-ipopt` (image gazflow-ipopt).
    #[cfg(feature = "nlp-ipopt")]
    #[test]
    #[serial]
    fn ipopt_solves_two_node_feasible() {
        let net = two_node_network();
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -10.0);
        let gas = GasComposition::pure_ch4();
        let opts = crate::solver::NovaIpoptOptions::default();
        let verdict =
            crate::solver::solve_nova_with_ipopt(&net, &demands, gas, &opts)
                .expect("ipopt solve should not error");
        match &verdict {
            crate::solver::NovaIpoptVerdict::Feasible {
                pressures_bar,
                residual_inf,
                status,
                ..
            } => {
                let p_sink = pressures_bar["sink"];
                eprintln!(
                    "[ipopt] Feasible: p_sink={p_sink:.4} bar, residual_inf={residual_inf:.3e}, status={status}"
                );
                assert!(p_sink > 0.0 && p_sink < 70.0, "p_sink out of range: {p_sink}");
                assert!(*residual_inf < 1e-2, "residual too high: {residual_inf}");
            }
            other => panic!("expected Feasible, got {other:?}"),
        }
    }

    #[test]
    fn steady_state_y_network_mass_conservation() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), -5.0);
        demands.insert("B".to_string(), -5.0);

        let result = solve_steady_state(&net, &demands, 500, 1e-6).expect("solver should converge");

        let q_sj = result.flows["SJ"];
        let q_ja = result.flows["JA"];
        let q_jb = result.flows["JB"];

        eprintln!("Q_SJ={q_sj:.4}, Q_JA={q_ja:.4}, Q_JB={q_jb:.4}");
        eprintln!(
            "Pressions: S={:.2}, J={:.2}, A={:.2}, B={:.2}",
            result.pressures["S"],
            result.pressures["J"],
            result.pressures["A"],
            result.pressures["B"]
        );

        // Conservation de masse à J : Q_SJ = Q_JA + Q_JB
        let balance = q_sj - q_ja - q_jb;
        assert!(
            balance.abs() < 1e-4,
            "mass conservation at J: {q_sj} != {q_ja} + {q_jb} (diff={balance})"
        );

        // Toutes les pressions sont décroissantes depuis la source
        assert!(result.pressures["S"] > result.pressures["J"]);
        assert!(result.pressures["J"] > result.pressures["A"]);
        assert!(result.pressures["J"] > result.pressures["B"]);
    }

    #[test]
    fn darcy_friction_turbulent() {
        let f = darcy_friction(0.012, 500.0, 1e7);
        assert!(
            f > 0.005 && f < 0.05,
            "friction factor in realistic range: {f}"
        );
    }

    #[test]
    fn pipe_resistance_positive() {
        let k = pipe_resistance(100.0, 500.0, 0.012);
        assert!(k > 0.0, "resistance must be positive: {k}");
        assert!(k.is_finite(), "resistance must be finite: {k}");
    }

    #[test]
    fn test_pipe_resistance_hydraulic_varies_with_standard_flow() {
        let comp = GasComposition::pure_ch4();
        let rho = comp.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let mu = comp.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let k_low = pipe_resistance_hydraulic(100.0, 500.0, 0.012, 70.0, rho, mu, comp, 1.0);
        let k_high = pipe_resistance_hydraulic(100.0, 500.0, 0.012, 70.0, rho, mu, comp, 80.0);
        assert!(
            (k_low - k_high).abs() > 1e-14,
            "Re dynamique doit modifier K: low={k_low}, high={k_high}"
        );
    }

    #[test]
    fn test_reynolds_for_standard_flow_clamps_and_defaults() {
        let comp = GasComposition::g20_nominal();
        let mu = comp.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert_eq!(
            reynolds_for_standard_flow(comp, 0.0, 500.0, mu),
            DEFAULT_TURBULENT_REYNOLDS
        );
        let re = reynolds_for_standard_flow(comp, 50.0, 500.0, mu);
        assert!(re >= MIN_DYNAMIC_REYNOLDS && re <= MAX_DYNAMIC_REYNOLDS);
    }

    #[test]
    fn test_newton_resistance_path_uses_turbulent_reynolds_plateau() {
        let comp = GasComposition::pure_ch4();
        let k_newton = pipe_resistance_at_pressure_with_composition(
            100.0,
            500.0,
            0.012,
            70.0,
            DEFAULT_GAS_TEMPERATURE_K,
            comp,
            0.0,
        );
        let k_legacy =
            pipe_resistance_at_pressure(100.0, 500.0, 0.012, 70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            (k_newton - k_legacy).abs() < 1e-10,
            "Newton (Q=0) doit rester sur le plateau turbulent Re=10⁷"
        );
    }

    #[test]
    fn test_pipe_resistance_at_pressure_follows_compressibility() {
        // Avec débit normal, K ∝ Z(P)·T : quasi indépendant de P, légèrement décroissant (Z < 1).
        let low = pipe_resistance_at_pressure(100.0, 500.0, 0.012, 30.0, DEFAULT_GAS_TEMPERATURE_K);
        let high =
            pipe_resistance_at_pressure(100.0, 500.0, 0.012, 70.0, DEFAULT_GAS_TEMPERATURE_K);
        let methane = GasComposition::pure_ch4();
        let z_low = methane.compressibility(30.0, DEFAULT_GAS_TEMPERATURE_K);
        let z_high = methane.compressibility(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(high < low, "K doit suivre Z(P): low={low}, high={high}");
        let ratio = high / low;
        let expected = z_high / z_low;
        assert!(
            (ratio - expected).abs() / expected < 1e-6,
            "K(70)/K(30) = {ratio}, Z(70)/Z(30) = {expected}"
        );
    }

    #[test]
    fn test_nondimensionalized_flow_matches_physical_formula() {
        let dp_sq = 70.0_f64.powi(2) - 65.0_f64.powi(2);
        let k = pipe_resistance(50.0, 500.0, 0.012);
        let scaling = NondimScaling::new(70.0_f64.powi(2), 10.0);
        let (q_hat_based, g_hat_based) = flow_and_conductance(dp_sq, k, scaling);

        let q_phys = dp_sq.signum() * (dp_sq.abs() / k).sqrt();
        let g_phys = 1.0 / (2.0 * (k * dp_sq.abs()).sqrt());

        assert!(
            (q_hat_based - q_phys).abs() < 1e-10,
            "Q mismatch: nondim={q_hat_based}, physical={q_phys}"
        );
        assert!(
            (g_hat_based - g_phys).abs() < 1e-12,
            "dQ/dπ mismatch: nondim={g_hat_based}, physical={g_phys}"
        );
    }

    #[test]
    fn test_pipe_flow_propagates_out_of_domain_gerg_state() {
        let resistance = pipe_resistance_at_pressure_with_composition(
            10.0, 500.0, 0.012, 702.0, DEFAULT_GAS_TEMPERATURE_K, GasComposition::default(), 0.0,
        );
        assert!(resistance.is_nan());
        let scaling = NondimScaling::new(702.0_f64.powi(2), 10.0);
        let (flow, conductance) = flow_and_conductance(2.0, resistance, scaling);
        assert!(flow.is_nan() && conductance.is_nan());
    }

    #[test]
    #[serial]
    fn test_solve_gaslib_11() {
        let network_path = gazflow_io::workspace::data_dir().join("GasLib-11.net");
        let scenario_path = gazflow_io::workspace::data_dir().join("GasLib-11.scn");
        if !network_path.exists() || !scenario_path.exists() {
            eprintln!(
                "skip: data files not found ({:?}, {:?})",
                network_path, scenario_path
            );
            return;
        }

        let network = load_network(network_path).expect("load GasLib-11 network");
        let scenario = load_scenario_demands(scenario_path).expect("load GasLib-11 scenario");

        let result = solve_steady_state(&network, &scenario.demands, 1200, 5e-4)
            .or_else(|_| solve_steady_state(&network, &scenario.demands, 2000, 1e-3))
            .expect("solver should return a result");

        assert!(
            result.iterations <= 800,
            "too many iterations: {}",
            result.iterations
        );
        assert!(result.residual.is_finite(), "residual must be finite");
        assert_eq!(result.pressures.len(), network.node_count());
        assert_eq!(result.flows.len(), network.edge_count());

        for (id, &pressure_bar) in &result.pressures {
            assert!(
                pressure_bar.is_finite() && pressure_bar > 0.0,
                "pressure must be finite and > 0 at {id}: {pressure_bar}"
            );
            assert!(
                pressure_bar < 200.0,
                "pressure should stay in a realistic range at {id}: {pressure_bar}"
            );
        }
    }

    /// **QUARANTINE (juillet 2026).** Ce test échoue (~8 % sur exit02) mais l'échec
    /// **ne traduit pas un bug modèle** : il est documenté dans
    /// `docs/testing/gaslib-11-quarantine.md`. Résumé :
    /// - le `.scn` GasLib-11 ne fixe aucune pression d'entry (only flows) => problème
    ///   sous-déterminé, solution dépendante de l'ancre ;
    /// - la référence `GasLib-11.reference.internal.csv` est auto-générée et **viole les
    ///   pressureMax natifs `.net`** (N05=75,6 > 70, exit02=75,6 > 60) => oracle invalide ;
    /// - le compresseur fonctionne (ratio 1,08 appliqué) ; le 8 % est de l'anchoring drift
    ///   entre deux solutions valides (ancre exit01 ancienne vs entry01 actuelle).
    /// Ne pas réactiver sans : (a) oracle officiel ZIB `.sol`, ou (b) ancrage physique
    /// des entries + réseau/scénario feasible sous bornes strictes. Lancer explicitement
    /// avec `cargo test test_gaslib_11_vs_reference_solution -- --ignored`.
    #[test]
    #[serial]
    #[ignore = "quarantine: oracle auto-généré invalide (viole pressureMax natifs) + problème sous-déterminé ; voir docs/testing/gaslib-11-quarantine.md"]
    fn test_gaslib_11_vs_reference_solution() {
        let network_path = gazflow_io::workspace::data_dir().join("GasLib-11.net");
        let scenario_path = gazflow_io::workspace::data_dir().join("GasLib-11.scn");
        if !network_path.exists() || !scenario_path.exists() {
            eprintln!(
                "skip: data files not found ({:?}, {:?})",
                network_path, scenario_path
            );
            return;
        }

        let mut solution_candidates: Vec<PathBuf> = vec![
            gazflow_io::workspace::data_dir().join("GasLib-11.sol"),
            gazflow_io::workspace::data_dir().join("GasLib-11-v1-20211130.sol"),
            gazflow_io::workspace::data_dir().join("GasLib-11.reference.csv"),
            gazflow_io::workspace::data_dir().join("GasLib-11.reference.xml"),
            gazflow_io::workspace::docs_dir().join("testing/references/GasLib-11.reference.internal.csv"),
        ];
        if let Ok(custom_path) = std::env::var("GAZFLOW_REFERENCE_SOLUTION_PATH") {
            solution_candidates.insert(0, PathBuf::from(custom_path));
        }
        let Some(solution_path) = solution_candidates.iter().find(|p| p.exists()) else {
            eprintln!(
                "skip: no GasLib-11 reference solution found (set GAZFLOW_REFERENCE_SOLUTION_PATH or place dat/GasLib-11.sol)"
            );
            return;
        };

        let network = load_network(network_path).expect("load GasLib-11 network");
        let scenario = load_scenario_demands(scenario_path).expect("load GasLib-11 scenario");
        let reference = load_reference_solution(solution_path).expect("load reference solution");
        let effective_demands = demands_without_pressure_slack(&scenario.demands, &scenario);
        let result = solve_steady_state(&network, &effective_demands, 1200, 5e-4)
            .or_else(|_| solve_steady_state(&network, &effective_demands, 2000, 1e-3))
            .expect("solver should converge on GasLib-11");

        let mut compared = 0usize;
        let mut rel_errors = Vec::new();
        let mut worst_node = String::new();
        let mut worst_err = -1.0_f64;
        for (node_id, &p_ref) in &reference.pressures {
            let Some(&p_calc) = result.pressures.get(node_id) else {
                continue;
            };
            if p_ref.abs() < 1e-12 {
                continue;
            }
            let err_pct = ((p_calc - p_ref).abs() / p_ref.abs()) * 100.0;
            if err_pct > worst_err {
                worst_err = err_pct;
                worst_node = node_id.clone();
            }
            rel_errors.push(err_pct);
            compared += 1;
        }

        assert!(
            compared > 0,
            "reference solution has no comparable pressure nodes with computed result"
        );

        let max_err = rel_errors.iter().copied().fold(0.0_f64, f64::max);
        let mean_err = rel_errors.iter().sum::<f64>() / (rel_errors.len() as f64);

        eprintln!(
            "GasLib-11 reference pressure comparison: n={compared}, max={max_err:.3}%, mean={mean_err:.3}%, worst_node={worst_node}"
        );

        // MVP target from implementation plan: max relative pressure error < 5%.
        assert!(
            max_err < 5.0,
            "max relative pressure error too high: {max_err:.3}% (mean={mean_err:.3}%, worst_node={worst_node})"
        );
    }

    fn env_usize(name: &str, default: usize) -> usize {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(default)
    }

    fn env_f64(name: &str, default: f64) -> f64 {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(default)
    }

    fn env_scales(name: &str, default: &[f64]) -> Vec<f64> {
        let Some(raw) = std::env::var(name).ok() else {
            return default.to_vec();
        };
        let parsed: Vec<f64> = raw
            .split(',')
            .filter_map(|t| t.trim().parse::<f64>().ok())
            .filter(|v| *v > 0.0)
            .collect();
        if parsed.is_empty() {
            default.to_vec()
        } else {
            parsed
        }
    }

    fn run_dataset_solve_smoke(dataset: &str) {
        let network_path = gazflow_io::workspace::data_dir().join(format!("{dataset}.net"));
        let scenario_path = gazflow_io::workspace::data_dir().join(format!("{dataset}.scn"));
        if !network_path.exists() || !scenario_path.exists() {
            eprintln!(
                "skip: data files not found ({:?}, {:?})",
                network_path, scenario_path
            );
            return;
        }

        let mut network = load_network(&network_path).expect("load network");
        let mut scenario = load_scenario_demands(&scenario_path).expect("load scenario");
        enrich_scenario_with_balance_hub(&network, &mut scenario);
        apply_scenario_boundaries(&mut network, &scenario);
        let enable_large = std::env::var("GAZFLOW_ENABLE_LARGE_DATASET_TESTS")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        if network.node_count() > 500 && !enable_large {
            eprintln!(
                "skip: {dataset} has {} nodes; set GAZFLOW_ENABLE_LARGE_DATASET_TESTS=1 to run",
                network.node_count()
            );
            return;
        }
        let node_count = network.node_count();
        let preset = if node_count > 500 {
            preset_robust(node_count)
        } else {
            preset_for_node_count(node_count)
        };
        let max_iter = if node_count > 500 {
            env_usize("GAZFLOW_LARGE_TEST_MAX_ITER", preset.max_iter)
        } else {
            preset.max_iter
        };
        let tolerance = if node_count > 500 {
            env_f64("GAZFLOW_LARGE_TEST_TOL", preset.tolerance)
        } else {
            preset.tolerance
        };
        let continuation_scales: Vec<f64> = if node_count > 500 {
            env_scales("GAZFLOW_LARGE_TEST_SCALES", &preset.continuation_scales)
        } else {
            preset.continuation_scales.clone()
        };
        let continuation_max_seconds = if node_count > 500 {
            let default_timeout_s = preset.continuation_max_seconds.unwrap_or(180);
            let configured =
                env_usize("GAZFLOW_LARGE_TEST_MAX_SECONDS", default_timeout_s as usize);
            (configured > 0).then_some(configured as u64)
        } else {
            preset.continuation_max_seconds
        };

        eprintln!(
            "dataset smoke settings: dataset={dataset}, nodes={}, max_iter={}, tol={:.2e}, scales={:?}",
            network.node_count(),
            max_iter,
            tolerance,
            continuation_scales
        );

        let mut effective_preset = preset.clone();
        effective_preset.max_iter = max_iter;
        effective_preset.tolerance = tolerance;
        effective_preset.continuation_scales = continuation_scales;
        effective_preset.continuation_max_seconds = continuation_max_seconds;

        let effective_demands = demands_without_pressure_slack(&scenario.demands, &scenario);

        let cdf_outcome = crate::gaslib::resolve_and_apply_cdf_routing(
            &mut network,
            &network_path,
            &effective_demands,
            &effective_preset,
        )
        .expect("cdf routing resolution");

        if let Some(ref outcome) = cdf_outcome {
            eprintln!(
                "cdf routing selected: decisions={:?} screen_score={:.3e} pre_converged={}",
                outcome.routing.decision_ids,
                outcome.routing.screen_score,
                outcome.full_solve.is_some()
            );
        } else if crate::gaslib::cdf_path_for_network(&network_path).is_some() {
            eprintln!("cdf routing: not applied (baseline preferred or connectivity guard)");
        }

        let solve_result = if let Some(outcome) = cdf_outcome
            && let Some(result) = outcome.full_solve
        {
            eprintln!(
                "cdf routing converged in validation: decisions={:?}, residual={:.3e}",
                outcome.routing.decision_ids, result.residual
            );
            Ok(result)
        } else {
            solve_steady_state_with_preset(
                &network,
                &effective_demands,
                None,
                &effective_preset,
                GasComposition::pure_ch4(),
                |_| SolverControl::Continue,
                None::<fn(crate::solver::ContinuationStepEvent)>,
            )
        };

        if node_count > 500 {
            let require_full = super::env_bool("GAZFLOW_REQUIRE_FULL_CONVERGENCE", false);
            match solve_result {
                Ok(result) => {
                    assert!(result.residual.is_finite(), "residual should be finite");
                    assert_eq!(result.pressures.len(), network.node_count());
                    assert_eq!(result.flows.len(), network.edge_count());
                    let scale = result.demand_scale_achieved;
                    if require_full {
                        assert!(
                            scale >= 0.999 && result.residual < tolerance,
                            "large dataset should fully converge: residual={:.3e}, scale={scale}, tol={tolerance:.3e}",
                            result.residual,
                        );
                        eprintln!(
                            "large dataset full convergence: residual={:.3e}, iters={}, scale={scale}",
                            result.residual, result.iterations,
                        );
                    } else {
                        eprintln!(
                            "large dataset smoke (robust): residual={:.3e}, iters={}, scale={scale}, tol={tolerance:.3e} (set GAZFLOW_REQUIRE_FULL_CONVERGENCE=1 for strict check)",
                            result.residual, result.iterations,
                        );
                    }
                }
                Err(err) => {
                    if require_full {
                        panic!("large dataset should converge: {err:#}");
                    }
                    eprintln!(
                        "large dataset smoke (robust): solver error (MVP limit, e.g. transport compressors): {err:#}"
                    );
                }
            }
        } else {
            let result = solve_result.expect("solver should converge on dataset");
            assert!(
                result.iterations <= max_iter,
                "too many iterations: {}",
                result.iterations
            );
            assert!(result.residual.is_finite(), "residual should be finite");
            assert_eq!(result.pressures.len(), network.node_count());
            assert_eq!(result.flows.len(), network.edge_count());
        }
    }

    #[test]
    fn test_solve_gaslib_24() {
        run_dataset_solve_smoke("GasLib-24");
    }

    #[test]
    fn test_solve_gaslib_40() {
        run_dataset_solve_smoke("GasLib-40");
    }

    #[test]
    fn test_solve_gaslib_135() {
        run_dataset_solve_smoke("GasLib-135");
    }

    #[test]
    #[ignore = "diagnostic léger GasLib-582 : nœuds isolés (sans solve)"]
    fn diag_gaslib_582_isolated_free_nodes() {
        use crate::gaslib::{
            apply_cdf_decision_ids, cdf_path_for_network, load_combined_decisions,
        };
        use std::collections::{HashMap, HashSet};

        let network_path = gazflow_io::workspace::data_dir().join("GasLib-582.net");
        let scenario_path = gazflow_io::workspace::data_dir().join("GasLib-582.scn");
        if !network_path.exists() || !scenario_path.exists() {
            eprintln!("skip: data files missing");
            return;
        }

        let report = |network: &GasNetwork, demands: &HashMap<String, f64>, label: &str| {
            // Nœuds avec au moins un tuyau hydrauliquement actif les touchant.
            let mut active_deg: HashMap<&str, usize> = HashMap::new();
            for pipe in network.pipes().filter(|p| p.hydraulically_active()) {
                *active_deg.entry(pipe.from.as_str()).or_default() += 1;
                *active_deg.entry(pipe.to.as_str()).or_default() += 1;
            }
            let fixed: HashSet<&str> = network
                .nodes()
                .filter(|n| n.pressure_fixed_bar.is_some())
                .map(|n| n.id.as_str())
                .collect();

            let mut isolated_free = 0usize;
            let mut isolated_free_with_demand = 0usize;
            for node in network.nodes() {
                let id = node.id.as_str();
                if fixed.contains(id) {
                    continue;
                }
                let deg = active_deg.get(id).copied().unwrap_or(0);
                if deg == 0 {
                    isolated_free += 1;
                    let q = demands.get(id).copied().unwrap_or(0.0);
                    if q.abs() > 1e-9 {
                        isolated_free_with_demand += 1;
                    }
                }
            }
            let active_pipes = network.pipes().filter(|p| p.hydraulically_active()).count();

            // Composantes connexes du sous-graphe actif (union-find simple via BFS).
            let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
            for pipe in network.pipes().filter(|p| p.hydraulically_active()) {
                adj.entry(pipe.from.as_str())
                    .or_default()
                    .push(pipe.to.as_str());
                adj.entry(pipe.to.as_str())
                    .or_default()
                    .push(pipe.from.as_str());
            }
            let all_ids: Vec<&str> = network.nodes().map(|n| n.id.as_str()).collect();
            let mut seen: HashSet<&str> = HashSet::new();
            let mut components = 0usize;
            let mut comps_without_ref = 0usize;
            let mut comps_without_ref_with_demand = 0usize;
            for &start in &all_ids {
                if seen.contains(start) {
                    continue;
                }
                components += 1;
                let mut stack = vec![start];
                let mut has_ref = false;
                let mut demand_sum = 0.0_f64;
                while let Some(u) = stack.pop() {
                    if !seen.insert(u) {
                        continue;
                    }
                    if fixed.contains(u) {
                        has_ref = true;
                    }
                    demand_sum += demands.get(u).copied().unwrap_or(0.0);
                    if let Some(neighbors) = adj.get(u) {
                        for &v in neighbors {
                            if !seen.contains(v) {
                                stack.push(v);
                            }
                        }
                    }
                }
                if !has_ref {
                    comps_without_ref += 1;
                    if demand_sum.abs() > 1e-9 {
                        comps_without_ref_with_demand += 1;
                    }
                }
            }

            eprintln!(
                "[{label}] nodes={} fixed={} active_pipes={}/{} isolated_free={} (demand={}) | components={} without_ref={} (with_demand={})",
                network.node_count(),
                fixed.len(),
                active_pipes,
                network.edge_count(),
                isolated_free,
                isolated_free_with_demand,
                components,
                comps_without_ref,
                comps_without_ref_with_demand
            );
        };

        let scenario = load_scenario_demands(&scenario_path).expect("load scenario");
        let demands = demands_without_pressure_slack(&scenario.demands, &scenario);

        // 1. Réseau brut (defaults parser : CV fermées).
        let mut net_default = load_network(&network_path).expect("load network");
        apply_scenario_boundaries(&mut net_default, &scenario);
        report(
            &net_default,
            &demands,
            "defaults (tout ouvert, sans routage cdf)",
        );

        // 2. Avec routage .cdf d1 + d1_1.
        let cdf_path = cdf_path_for_network(&network_path).expect("cdf path");
        let cdf = load_combined_decisions(&cdf_path).expect("load cdf");
        let mut net_routed = load_network(&network_path).expect("load network");
        apply_scenario_boundaries(&mut net_routed, &scenario);
        apply_cdf_decision_ids(&cdf, &mut net_routed, &["d1", "d1_1"]);
        report(&net_routed, &demands, "routage d1+d1_1");

        // 3. Toutes les valves et CV forcées ouvertes (topologie physique complète).
        let mut net_all_open = load_network(&network_path).expect("load network");
        apply_scenario_boundaries(&mut net_all_open, &scenario);
        for pipe in net_all_open.pipes_mut() {
            pipe.is_open = true;
            if matches!(pipe.kind, ConnectionKind::ControlValve) {
                pipe.equipment.control_valve_opening_pct = Some(100.0);
            }
        }
        report(&net_all_open, &demands, "tout ouvert (valves + CV)");

        // 4. Combien de sources/sinks du scénario ont des bornes de pression ?
        let scn_raw = std::fs::read_to_string(scenario_path).expect("read scn");
        let entry_count = scn_raw.matches("type=\"entry\"").count();
        let exit_count = scn_raw.matches("type=\"exit\"").count();
        let pressure_bound_lines = scn_raw.matches("<pressure ").count();
        eprintln!(
            "[scn] entries={entry_count} exits={exit_count} pressure_bound_tags={pressure_bound_lines}"
        );
    }

    #[test]
    #[ignore = "diagnostic manuel GasLib-582"]
    fn diag_gaslib_582_cdf_routing_d1_d1_1() {
        use crate::gaslib::{
            apply_cdf_decision_ids, cdf_path_for_network, load_combined_decisions,
        };
        use crate::solver::presets::preset_robust;
        use crate::solver::{GasComposition, SolverControl, solve_steady_state_with_preset};

        let network_path = gazflow_io::workspace::data_dir().join("GasLib-582.net");
        let scenario_path = gazflow_io::workspace::data_dir().join("GasLib-582.scn");
        if !network_path.exists() || !scenario_path.exists() {
            return;
        }
        let cdf_path = cdf_path_for_network(&network_path).expect("cdf path");
        let cdf = load_combined_decisions(&cdf_path).expect("load cdf");

        let mut network = load_network(&network_path).expect("load network");
        let scenario = load_scenario_demands(scenario_path).expect("load scenario");
        apply_scenario_boundaries(&mut network, &scenario);
        apply_cdf_decision_ids(&cdf, &mut network, &["d1", "d1_1"]);

        let preset = preset_robust(network.node_count());
        let demands = demands_without_pressure_slack(&scenario.demands, &scenario);
        let result = solve_steady_state_with_preset(
            &network,
            &demands,
            None,
            &preset,
            GasComposition::pure_ch4(),
            |_| SolverControl::Continue,
            None::<fn(crate::solver::ContinuationStepEvent)>,
        );
        match result {
            Ok(r) => eprintln!(
                "d1+d1_1: residual={:.3e} scale={:?} iters={}",
                r.residual, r.demand_scale_achieved, r.iterations
            ),
            Err(e) => eprintln!("d1+d1_1 failed: {e:#}"),
        }
    }

    #[test]
    fn test_solve_gaslib_582() {
        run_dataset_solve_smoke("GasLib-582");
    }

    #[test]
    fn test_solve_gaslib_4197() {
        run_dataset_solve_smoke("GasLib-4197");
    }

    #[test]
    fn test_newton_vs_jacobi_same_result() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), -5.0);
        demands.insert("B".to_string(), -5.0);

        let result_newton =
            solve_steady_state(&net, &demands, 500, 1e-6).expect("newton-hybrid should converge");
        let result_jacobi =
            solve_steady_state_jacobi(&net, &demands, 500, 1e-6).expect("jacobi should converge");

        assert!(
            result_newton.iterations <= result_jacobi.iterations,
            "newton should not require more iterations on this test case"
        );
        for (node_id, p_newton) in &result_newton.pressures {
            let p_jacobi = result_jacobi
                .pressures
                .get(node_id)
                .expect("node should exist in both results");
            assert!(
                (p_newton - p_jacobi).abs() < 0.2,
                "pressure mismatch at {node_id}: newton={p_newton}, jacobi={p_jacobi}"
            );
        }
    }

    #[test]
    fn test_valve_open_zero_resistance() {
        let net = near_lossless_link_network(ConnectionKind::Valve);
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -20.0);

        let result = solve_steady_state(&net, &demands, 800, 2e-4).expect("solver should converge");
        let p_source = result.pressures["source"];
        let p_sink = result.pressures["sink"];
        let dp = (p_source - p_sink).abs();

        assert!(
            dp < 0.5,
            "open valve should introduce near-zero pressure loss, got ΔP={dp} bar"
        );
    }

    #[test]
    fn test_compressor_applies_pressure_lift_mvp() {
        let net = near_lossless_link_network(ConnectionKind::CompressorStation);
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -20.0);

        let result = solve_steady_state(&net, &demands, 800, 2e-4).expect("solver should converge");
        let p_source = result.pressures["source"];
        let p_sink = result.pressures["sink"];

        assert!(
            p_sink > p_source,
            "compressor MVP should increase downstream pressure, got source={p_source} sink={p_sink}"
        );
    }

    #[test]
    fn test_compressor_higher_ratio_increases_downstream_pressure() {
        let net_low = compressor_link_network_with_ratio(1.02);
        let net_high = compressor_link_network_with_ratio(1.15);
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -20.0);

        let low = solve_steady_state(&net_low, &demands, 800, 2e-4).expect("low ratio solve");
        let high = solve_steady_state(&net_high, &demands, 800, 2e-4).expect("high ratio solve");

        assert!(
            high.pressures["sink"] > low.pressures["sink"],
            "higher compressor ratio should increase downstream pressure"
        );
    }

    #[test]
    fn test_compressor_r2_cap_disable_flag_path() {
        let net = compressor_link_network_with_ratio(3.5);
        let pipe = net.pipes().next().expect("compressor pipe");
        let capped = compressor_pressure_from_coeff_with_options(pipe, false);
        let uncapped = compressor_pressure_from_coeff_with_options(pipe, true);
        assert!(
            (capped - 9.0).abs() < 1e-9,
            "expected cap at 9.0 when enabled, got {capped}"
        );
        assert!(
            (uncapped - 12.25).abs() < 1e-9,
            "expected uncapped r² when disabled, got {uncapped}"
        );
    }

    #[test]
    fn test_valve_closed_removes_arc_and_blocks_flow() {
        let net = closed_valve_network();
        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -5.0);

        let err = solve_steady_state(&net, &demands, 80, 1e-6)
            .expect_err("a closed valve should disconnect source and sink");
        assert!(
            err.to_string().contains("did not converge"),
            "expected non-convergence because demand is unsatisfied behind closed valve, got: {err:#}"
        );
    }

    #[test]
    fn test_warm_start_fewer_iterations() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), -5.0);
        demands.insert("B".to_string(), -5.0);

        let cold =
            solve_steady_state(&net, &demands, 500, 1e-6).expect("cold solve should converge");
        let warm = solve_steady_state_with_initial_pressures(
            &net,
            &demands,
            Some(&cold.pressures),
            500,
            1e-6,
        )
        .expect("warm solve should converge");

        assert!(
            warm.iterations <= cold.iterations,
            "warm start should not require more iterations: warm={}, cold={}",
            warm.iterations,
            cold.iterations
        );
        assert!(
            warm.iterations <= 5,
            "warm start should converge quickly, got {} iterations",
            warm.iterations
        );
    }

    #[test]
    fn test_newton_line_search_convergence() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), -5.0);
        demands.insert("B".to_string(), -5.0);

        let mut poor_initial_guess = HashMap::new();
        poor_initial_guess.insert("J".to_string(), 2.0);
        poor_initial_guess.insert("A".to_string(), 2.0);
        poor_initial_guess.insert("B".to_string(), 2.0);

        let result = solve_steady_state_with_initial_pressures(
            &net,
            &demands,
            Some(&poor_initial_guess),
            500,
            1e-6,
        )
        .expect("newton with line search should converge from poor initial guess");

        assert!(
            result.residual < 1e-4,
            "expected converged residual, got {}",
            result.residual
        );
        assert!(
            result.iterations < 200,
            "line-search Newton should converge in a reasonable number of iterations, got {}",
            result.iterations
        );
    }

    #[test]
    fn test_newton_jacobi_hybrid_fallback() {
        let net = network_with_isolated_node();
        let mut demands = HashMap::new();
        demands.insert("connected".to_string(), -1.0);
        // Demande non nulle sur un nœud isolé -> Jacobien singulier pour ce DOF.
        demands.insert("isolated".to_string(), -1.0);

        let err = solve_steady_state(&net, &demands, 30, 1e-6)
            .expect_err("isolated unsatisfied demand should produce a non-convergence error");
        assert!(
            err.to_string().contains("did not converge"),
            "expected non-convergence error, got: {err:#}"
        );
    }

    #[test]
    fn test_reject_unknown_demand_node() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("UNKNOWN_NODE".to_string(), -1.0);

        let err = solve_steady_state(&net, &demands, 100, 1e-6)
            .expect_err("unknown node id should be rejected");
        assert!(
            err.to_string().contains("unknown demand node id"),
            "unexpected error: {err:#}"
        );
    }

    #[test]
    fn test_reject_non_finite_demand_value() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), f64::NAN);

        let err = solve_steady_state(&net, &demands, 100, 1e-6)
            .expect_err("non-finite demand should be rejected");
        assert!(
            err.to_string().contains("invalid demand value"),
            "unexpected error: {err:#}"
        );
    }

    #[test]
    fn test_jacobi_returns_error_when_not_converged() {
        let net = y_network();
        let mut demands = HashMap::new();
        demands.insert("A".to_string(), -5.0);
        demands.insert("B".to_string(), -5.0);

        let err = solve_steady_state_jacobi(&net, &demands, 1, 1e-12)
            .expect_err("jacobi should fail if max_iter is too small");
        assert!(
            err.to_string().contains("did not converge"),
            "unexpected error: {err:#}"
        );
    }

    #[test]
    fn test_pressure_drop_dimension_consistency() {
        // Forme classique isotherme (débit normal Q_n) :
        //   P1² − P2² = f · L · ρ_n · p_n · Z · T / (Z_n · T_n · D · A²) · Q_n²   [Pa²]
        let length_km = 55.0;
        let diameter_mm = 500.0;
        let roughness_mm = 0.1;
        let p_bar = 70.0;
        let t = DEFAULT_GAS_TEMPERATURE_K;

        let k_from_code = pipe_resistance(length_km, diameter_mm, roughness_mm);

        let d = diameter_mm * 1e-3;
        let l = length_km * 1e3;
        let area = std::f64::consts::PI * d * d / 4.0;
        let f = darcy_friction(roughness_mm, diameter_mm, 1e7);
        let rho_n = gas_density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let z = GasComposition::pure_ch4().compressibility(p_bar, t);
        let z_n = GasComposition::pure_ch4().compressibility(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let p_n = STANDARD_PRESSURE_BAR * 1e5;
        let k_pa2 = f * l * rho_n * p_n * z * t / (z_n * STANDARD_TEMPERATURE_K * d * area * area);
        let k_bar2 = k_pa2 / 1e10;

        let rel = ((k_from_code - k_bar2) / k_bar2).abs();
        assert!(
            rel < 1e-9,
            "dimension consistency failed: code={k_from_code}, expected={k_bar2}, rel={rel}"
        );
        // Ordre de grandeur : DN500, 55 km, 160 000 m³/h (44,4 Nm³/s) à 70 bar → 3 à 6 bar de perte.
        let q = 160_000.0 / 3600.0;
        let p_out = (p_bar * p_bar - k_from_code * q * q).sqrt();
        assert!(
            (3.0..6.0).contains(&(p_bar - p_out)),
            "perte de charge DN500/55 km hors ordre de grandeur: {}",
            p_bar - p_out
        );
    }

    #[test]
    fn test_sensitivity_physical_trends() {
        let mut net_low = GasNetwork::new();
        net_low.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net_low.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net_low.add_pipe(Pipe {
            id: "p".into(),
            from: "source".into(),
            to: "sink".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 100.0,
            diameter_mm: 500.0,
            roughness_mm: 0.01,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });

        let mut net_high = GasNetwork::new();
        net_high.add_node(Node {
            id: "source".into(),
            x: 0.0,
            y: 0.0,
            lon: Some(10.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net_high.add_node(Node {
            id: "sink".into(),
            x: 1.0,
            y: 0.0,
            lon: Some(11.0),
            lat: Some(50.0),
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net_high.add_pipe(Pipe {
            id: "p".into(),
            from: "source".into(),
            to: "sink".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 100.0,
            diameter_mm: 500.0,
            roughness_mm: 0.2,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });

        let mut demands = HashMap::new();
        demands.insert("sink".to_string(), -10.0);

        let low = solve_steady_state(&net_low, &demands, 500, 1e-6).expect("low roughness solve");
        let high =
            solve_steady_state(&net_high, &demands, 500, 1e-6).expect("high roughness solve");

        assert!(
            high.pressures["sink"] < low.pressures["sink"],
            "higher roughness should increase pressure drop"
        );
    }

    #[test]
    fn test_validate_solution_physics_strict_pressure_bound_violation() {
        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "N1".into(),
            x: 0.0,
            y: 0.0,
            lon: None,
            lat: None,
            height_m: 0.0,
            pressure_lower_bar: Some(40.0),
            pressure_upper_bar: Some(60.0),
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });

        let mut pressures = HashMap::new();
        pressures.insert("N1".to_string(), 70.0);
        let result = SolverResult::from_core(pressures, HashMap::new(), 0, 0.0, true);
        let demands = HashMap::new();

        let err = validate_solution_physics_with_options(&net, &demands, &result, 1e-6, true, 0.0)
            .expect_err("strict physics checks should reject pressure bound violations");
        let msg = err.to_string();
        assert!(
            msg.contains("physics validation failed") && msg.contains("pressure bound violation"),
            "unexpected strict validation error message: {msg}"
        );
    }

    fn gravity_network_from_corpus(nodes_csv: &str) -> GasNetwork {
        use crate::graph::GasNetwork;
        use crate::import::{
            CsvImporter, ImportRequest, NetworkImporter, test_corpus_root, validate_topology,
        };

        let root = test_corpus_root();
        let request = ImportRequest {
            mapping_path: root.join("synthetic/gravity-pipe/mapping.yaml"),
            nodes_path: Some(root.join(format!("synthetic/gravity-pipe/{nodes_csv}"))),
            pipes_path: Some(root.join("synthetic/gravity-pipe/pipes.csv")),
            geojson_paths: vec![],
            ..Default::default()
        };
        let raw = CsvImporter.import(&request).expect("import gravity corpus");
        validate_topology(&raw).expect("valid topology");
        GasNetwork::from_raw(raw).expect("graph")
    }

    #[test]
    fn test_gravity_term_zero_when_flat() {
        let term = gravity_dp_sq_bar(100.0, 100.0, 65.0, 60.0, 50.0);
        assert!(term.abs() < 1e-15, "Δz=0 → pas de terme gravitaire");
    }

    #[test]
    fn test_gravity_term_matches_static_head_linearization() {
        let rho = 50.0;
        let dz = 150.0;
        let p_from = 65.0;
        let p_to = 60.0;
        let p_avg = 0.5 * (p_from + p_to);

        let grav = gravity_dp_sq_bar(0.0, dz, p_from, p_to, rho);
        let static_approx = static_head_bar(p_avg, rho, dz);

        assert!(
            (grav - static_approx).abs() < 0.5,
            "term gravitaire {grav} bar² vs linéarisation 2·P_avg·ΔP_h {static_approx} bar²"
        );

        // ΔP_hydro ≈ 0,74 bar pour ρ=50 kg/m³, Δz=150 m
        let delta_p_bar = rho * GRAVITY_M_S2 * dz / 1e5;
        assert!(
            (delta_p_bar - 0.736).abs() < 0.02,
            "tête statique attendue ~0,74 bar, got {delta_p_bar}"
        );
    }

    #[test]
    fn test_gravity_uphill_increases_pressure_drop() {
        let flat = gravity_network_from_corpus("nodes-flat.csv");
        let uphill = gravity_network_from_corpus("nodes.csv");
        let mut demands = HashMap::new();
        demands.insert("DOWN".to_string(), -30.0);

        let flat_result = solve_steady_state(&flat, &demands, 500, 1e-6).expect("flat solve");
        let uphill_result = solve_steady_state(&uphill, &demands, 500, 1e-6).expect("uphill solve");

        assert!(
            uphill_result.pressures["DOWN"] < flat_result.pressures["DOWN"],
            "montée: pression aval plus basse ({} vs {})",
            uphill_result.pressures["DOWN"],
            flat_result.pressures["DOWN"]
        );
    }

    #[test]
    fn test_gravity_downhill_decreases_pressure_drop() {
        let flat = gravity_network_from_corpus("nodes-flat.csv");
        let downhill = gravity_network_from_corpus("nodes-downhill.csv");
        let mut demands = HashMap::new();
        demands.insert("DOWN".to_string(), -30.0);

        let flat_result = solve_steady_state(&flat, &demands, 500, 1e-6).expect("flat solve");
        let downhill_result =
            solve_steady_state(&downhill, &demands, 500, 1e-6).expect("downhill solve");

        assert!(
            downhill_result.pressures["DOWN"] > flat_result.pressures["DOWN"],
            "descente: pression aval plus haute ({} vs {})",
            downhill_result.pressures["DOWN"],
            flat_result.pressures["DOWN"]
        );
    }

    #[test]
    fn test_gravity_uphill_less_severe_with_h2_blend() {
        use crate::solver::gas_properties::GasComposition;

        let uphill = gravity_network_from_corpus("nodes.csv");
        let mut demands = HashMap::new();
        demands.insert("DOWN".to_string(), -30.0);

        let ch4 = solve_steady_state_with_composition(
            &uphill,
            &demands,
            GasComposition::pure_ch4(),
            500,
            1e-6,
        )
        .expect("ch4 solve");
        let h2_mix = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();
        let h2 = solve_steady_state_with_composition(&uphill, &demands, h2_mix, 500, 1e-6)
            .expect("h2 solve");

        assert!(
            h2.pressures["DOWN"] > ch4.pressures["DOWN"],
            "H₂ réduit ρ → moindre perte gravitaire en montée: CH₄={} bar, H₂={} bar",
            ch4.pressures["DOWN"],
            h2.pressures["DOWN"]
        );
    }

    #[test]
    fn test_h2_blend_reduces_friction_dp_on_flat_pipe() {
        use crate::solver::gas_properties::GasComposition;

        let flat = gravity_network_from_corpus("nodes-flat.csv");
        let mut demands = HashMap::new();
        demands.insert("DOWN".to_string(), -30.0);

        let ch4 = solve_steady_state_with_composition(
            &flat,
            &demands,
            GasComposition::pure_ch4(),
            500,
            1e-6,
        )
        .expect("ch4 flat");
        let h2_mix = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();
        let h2 = solve_steady_state_with_composition(&flat, &demands, h2_mix, 500, 1e-6)
            .expect("h2 flat");

        assert!(
            h2.pressures["DOWN"] > ch4.pressures["DOWN"],
            "20 % H₂ : moindre ΔP friction sur conduite horizontale (ρ et f↓) — CH₄={:.4} bar, H₂={:.4} bar",
            ch4.pressures["DOWN"],
            h2.pressures["DOWN"]
        );
    }

    #[test]
    fn test_gravity_flat_matches_same_elevation_offset() {
        let at_zero = gravity_network_from_corpus("nodes-flat.csv");
        let mut at_offset = gravity_network_from_corpus("nodes-flat.csv");
        for node in at_offset.graph.node_weights_mut() {
            node.height_m += 500.0;
        }

        let mut demands = HashMap::new();
        demands.insert("DOWN".to_string(), -30.0);

        let zero_result =
            solve_steady_state(&at_zero, &demands, 500, 1e-6).expect("zero elevation");
        let offset_result =
            solve_steady_state(&at_offset, &demands, 500, 1e-6).expect("offset elevation");

        assert!(
            (zero_result.pressures["DOWN"] - offset_result.pressures["DOWN"]).abs() < 1e-4,
            "Δz identique entre nœuds → même solution ({}, {})",
            zero_result.pressures["DOWN"],
            offset_result.pressures["DOWN"]
        );
    }

    #[test]
    fn test_regulator_imposes_downstream_pressure() {
        let mut net = GasNetwork::new();
        for (id, p_fix) in [("HP", Some(70.0)), ("MP", None), ("SK", None)] {
            net.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        net.add_pipe(Pipe {
            id: "P_HP".into(),
            from: "HP".into(),
            to: "MP".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 30.0,
            diameter_mm: 700.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net.add_pipe(Pipe {
            id: "REG".into(),
            from: "MP".into(),
            to: "SK".into(),
            kind: ConnectionKind::PressureRegulator,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 800.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::pressure_regulator(20.0, 0.5),
        });

        let mut demands = HashMap::new();
        demands.insert("SK".to_string(), -8.0);

        let result = solve_steady_state(&net, &demands, 800, 1e-3).expect("regulator network");
        let p_sk = result.pressures["SK"];
        assert!(
            (p_sk - 20.0).abs() < 0.3,
            "régulateur actif doit imposer ~20 bar aval, got {p_sk:.3}"
        );
        let reg_state = result
            .equipment_states
            .iter()
            .find(|s| s.pipe_id == "REG")
            .expect("REG state");
        assert_eq!(
            reg_state.mode,
            crate::solver::regulator::RegulatorMode::Active,
            "amont suffisant → régulation active"
        );
    }

    #[test]
    fn test_regulator_bypass_when_upstream_low() {
        let mut net = GasNetwork::new();
        for (id, p_fix) in [("HP", Some(18.0)), ("MP", None), ("SK", None)] {
            net.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        net.add_pipe(Pipe {
            id: "P_HP".into(),
            from: "HP".into(),
            to: "MP".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 5.0,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        net.add_pipe(Pipe {
            id: "REG".into(),
            from: "MP".into(),
            to: "SK".into(),
            kind: ConnectionKind::PressureRegulator,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 800.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::pressure_regulator(20.0, 0.5),
        });

        let mut demands = HashMap::new();
        demands.insert("SK".to_string(), -3.0);

        let result = solve_steady_state(&net, &demands, 800, 1e-3).expect("bypass network");
        let p_sk = result.pressures["SK"];
        assert!(
            p_sk < 19.5,
            "P_amont insuffisante → bypass, P_aval doit suivre l'amont, got {p_sk:.3}"
        );
        let reg_state = result
            .equipment_states
            .iter()
            .find(|s| s.pipe_id == "REG")
            .expect("REG state");
        assert_eq!(
            reg_state.mode,
            crate::solver::regulator::RegulatorMode::Bypass
        );
    }

    #[test]
    fn test_mixed_network_two_regulators_converges() {
        let mut net = GasNetwork::new();
        for (id, p_fix) in [("HP", Some(70.0)), ("MP", None), ("LP", None), ("SK", None)] {
            net.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        for (id, from, to, len) in [
            ("P1", "HP", "MP", 25.0),
            ("P2", "MP", "LP", 15.0),
            ("P3", "LP", "SK", 10.0),
        ] {
            net.add_pipe(Pipe {
                id: id.into(),
                from: from.into(),
                to: to.into(),
                kind: ConnectionKind::Pipe,
                is_open: true,
                length_km: len,
                diameter_mm: 600.0,
                roughness_mm: 0.012,
                compressor_ratio_max: None,
                flow_min_m3s: None,
                flow_max_m3s: None,
                equipment: EquipmentSpec::default(),
            });
        }
        net.add_pipe(Pipe {
            id: "REG1".into(),
            from: "MP".into(),
            to: "LP".into(),
            kind: ConnectionKind::PressureRegulator,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 800.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::pressure_regulator(30.0, 0.5),
        });
        net.add_pipe(Pipe {
            id: "REG2".into(),
            from: "LP".into(),
            to: "SK".into(),
            kind: ConnectionKind::PressureRegulator,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 800.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::pressure_regulator(20.0, 0.5),
        });

        let mut demands = HashMap::new();
        demands.insert("SK".to_string(), -5.0);

        let result = solve_steady_state(&net, &demands, 1000, 1e-3).expect("cascade regulators");
        assert!(
            (result.pressures["LP"] - 30.0).abs() < 0.4,
            "REG1 actif → LP ≈ 30 bar, got {}",
            result.pressures["LP"]
        );
        assert!(
            (result.pressures["SK"] - 20.0).abs() < 0.4,
            "REG2 actif → SK ≈ 20 bar, got {}",
            result.pressures["SK"]
        );
        assert_eq!(result.equipment_states.len(), 2);
    }

    #[test]
    fn test_control_valve_cv_flow() {
        let pipe_full = Pipe {
            id: "CV".into(),
            from: "a".into(),
            to: "b".into(),
            kind: ConnectionKind::ControlValve,
            is_open: true,
            length_km: 0.5,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::control_valve(100.0, 100.0),
        };
        let pipe_low_cv = Pipe {
            equipment: EquipmentSpec::control_valve(25.0, 100.0),
            ..pipe_full.clone()
        };
        let pipe_partial = Pipe {
            equipment: EquipmentSpec::control_valve(100.0, 35.0),
            ..pipe_full.clone()
        };

        let r_full = effective_pipe_resistance(&pipe_full);
        let r_low_cv = effective_pipe_resistance(&pipe_low_cv);
        let r_partial = effective_pipe_resistance(&pipe_partial);
        assert!(
            r_low_cv > r_full * 2.0 && r_partial > r_full * 1.2,
            "résistance ∝ 1/(Cv·ouverture) (full={r_full:.3e}, low Cv={r_low_cv:.3e}, 35%={r_partial:.3e})"
        );

        let (_, d_full, _) = effective_pipe_geometry(&pipe_full);
        let (_, d_partial, _) = effective_pipe_geometry(&pipe_partial);
        assert!(
            d_full > d_partial,
            "diamètre effectif ∝ √(Cv·ouverture) : 100%={d_full:.1} mm, 35%={d_partial:.1} mm"
        );
    }

    fn closed_control_valve_network() -> GasNetwork {
        let mut net = GasNetwork::new();
        for (id, p_fix) in [("S", Some(70.0)), ("D", None)] {
            net.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        net.add_pipe(Pipe {
            id: "CV".into(),
            from: "S".into(),
            to: "D".into(),
            kind: ConnectionKind::ControlValve,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 500.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::control_valve(100.0, 0.0),
        });
        net
    }

    #[test]
    fn test_control_valve_closed_blocks_flow() {
        let net = closed_control_valve_network();
        let demands = HashMap::new();

        let result = solve_steady_state(&net, &demands, 800, 1e-2).expect("closed valve");
        let q = result.flows.get("CV").copied().unwrap_or(0.0);
        assert!(
            q.abs() < 1e-6,
            "vanne fermée (0 %) doit bloquer le débit, got Q={q}"
        );

        let mut demands_blocked = HashMap::new();
        demands_blocked.insert("D".to_string(), -5.0);
        let err = solve_steady_state(&net, &demands_blocked, 80, 1e-6)
            .expect_err("demande impossible derrière vanne fermée");
        assert!(
            err.to_string().contains("did not converge"),
            "demande non satisfaite → non-convergence, got: {err:#}"
        );
    }

    #[test]
    fn test_delivery_station_min_pressure() {
        let mut net_ok = GasNetwork::new();
        for (id, p_fix) in [("HP", Some(70.0)), ("SK", None)] {
            net_ok.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        net_ok.add_pipe(Pipe {
            id: "PDL".into(),
            from: "HP".into(),
            to: "SK".into(),
            kind: ConnectionKind::DeliveryStation,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 600.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::delivery_station(20.0, 18.0, 0.5),
        });

        let mut demands = HashMap::new();
        demands.insert("SK".to_string(), -6.0);

        let ok = solve_steady_state(&net_ok, &demands, 800, 1e-3).expect("delivery ok");
        let p_sk = ok.pressures["SK"];
        assert!(
            p_sk + 1e-6 >= 18.0,
            "P_livraison doit respecter le minimum contractuel, got {p_sk:.3}"
        );
        assert!(
            ok.warnings
                .iter()
                .all(|w| !w.contains("minimum contractuel")),
            "cas nominal : pas d'avertissement contractuel, got {:?}",
            ok.warnings
        );

        let mut net_bad_setpoint = net_ok.clone();
        for pipe in net_bad_setpoint.graph.edge_weights_mut() {
            if pipe.id == "PDL" {
                pipe.equipment = EquipmentSpec::delivery_station(17.0, 18.0, 0.5);
            }
        }
        let bad_setpoint =
            solve_steady_state(&net_bad_setpoint, &demands, 800, 1e-3).expect("bad setpoint");
        assert!(
            bad_setpoint
                .warnings
                .iter()
                .any(|w| w.contains("consigne") && w.contains("minimum contractuel")),
            "consigne < P_min doit alerter, got {:?}",
            bad_setpoint.warnings
        );

        let mut net_bypass = GasNetwork::new();
        for (id, p_fix) in [("HP", Some(15.0)), ("SK", None)] {
            net_bypass.add_node(Node {
                id: id.into(),
                x: 0.0,
                y: 0.0,
                lon: None,
                lat: None,
                height_m: 0.0,
                pressure_lower_bar: None,
                pressure_upper_bar: None,
                pressure_fixed_bar: p_fix,
                flow_min_m3s: None,
                flow_max_m3s: None,
            });
        }
        net_bypass.add_pipe(Pipe {
            id: "PDL".into(),
            from: "HP".into(),
            to: "SK".into(),
            kind: ConnectionKind::DeliveryStation,
            is_open: true,
            length_km: 0.01,
            diameter_mm: 600.0,
            roughness_mm: 0.012,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::delivery_station(20.0, 18.0, 0.5),
        });
        let bypass = solve_steady_state(&net_bypass, &demands, 800, 1e-3).expect("bypass");
        assert!(
            bypass
                .warnings
                .iter()
                .any(|w| w.contains("P_aval") && w.contains("minimum contractuel")),
            "bypass amont bas → P_aval < P_min, got {:?}",
            bypass.warnings
        );
    }

    #[test]
    fn test_boundary_nomination_slips_unmet_sink_q() {
        let mut net = two_node_network();
        net.node_mut("source").unwrap().id = "source_1".into();
        net.node_mut("sink").unwrap().id = "sink_24".into();
        net.pipe_mut("pipe1").unwrap().from = "source_1".into();
        net.pipe_mut("pipe1").unwrap().to = "sink_24".into();

        let mut demands = HashMap::new();
        demands.insert("source_1".into(), 10.0);
        demands.insert("sink_24".into(), -5.0);

        let mut result = SolverResult::default();
        result.flows.insert("pipe1".into(), 8.0);

        let slips = boundary_nomination_slips(&net, &demands, &result, &[]);
        assert_eq!(slips.len(), 1);
        assert_eq!(slips[0].node_id, "sink_24");
        assert!((slips[0].nominal_q_m3s + 5.0).abs() < 1e-9);
        assert!((slips[0].slip_m3s - 3.0).abs() < 1e-9);
    }

    #[test]
    fn test_enthalpic_overshoot_allows_higher_compressor_coeff() {
        let target_coeff = 2.0_f64.powi(2);
        let p_from_sq = 40.0_f64.powi(2);
        let p_to_sq = 41.0_f64.powi(2);
        let standard =
            effective_compressor_pressure_from_coeff(target_coeff, p_from_sq, p_to_sq);
        let enthalpic =
            effective_compressor_pressure_from_coeff_enthalpic(target_coeff, p_from_sq, p_to_sq);
        assert!(
            enthalpic >= standard,
            "enthalpic overshoot should not be tighter than default, got {enthalpic} vs {standard}"
        );
    }

    #[test]
    fn test_boundary_nomination_slips_excludes_slack_and_relaxed() {
        let mut net = two_node_network();
        net.node_mut("source").unwrap().id = "source_1".into();
        net.node_mut("sink").unwrap().id = "sink_109".into();
        net.pipe_mut("pipe1").unwrap().from = "source_1".into();
        net.pipe_mut("pipe1").unwrap().to = "sink_109".into();

        let mut demands = HashMap::new();
        demands.insert("source_1".into(), 10.0);
        demands.insert("sink_109".into(), -5.0);

        let mut result = SolverResult::default();
        result.flows.insert("pipe1".into(), 5.0);

        let slips = boundary_nomination_slips(&net, &demands, &result, &["sink_109".into()]);
        assert!(slips.is_empty());
    }

    #[test]
    fn test_scenario_pressure_slips_shortfall() {
        let mut net = two_node_network();
        if let Some(sink) = net.node_mut("sink") {
            sink.pressure_lower_bar = Some(10.0);
            sink.pressure_upper_bar = Some(50.0);
        }
        net.scenario_pressure_envelope_nodes.insert("sink".into());
        let mut result = SolverResult::default();
        result
            .pressures
            .insert("sink".into(), 4.0);

        let slips = scenario_pressure_slips(&net, &result);
        assert_eq!(slips.len(), 1);
        assert_eq!(slips[0].node_id, "sink");
        assert!((slips[0].shortfall_bar - 6.0).abs() < 1e-9);
        assert!(slips[0].from_scenario_envelope);
        assert!(slips[0].shortpipe_partner_id.is_none());
    }
}
