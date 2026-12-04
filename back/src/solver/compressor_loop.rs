use std::cell::RefCell;
use std::collections::HashMap;

use anyhow::{Result, anyhow, bail};
use serde::Serialize;

use crate::compressor::{
    CompressorCatalog, CompressorOperatingContext, effective_ratio_with_nominal_for_mode,
    downstream_bounded_sinks, estimated_map_flow_m3s,
};
use crate::gaslib::compressor_decision_variables_enabled;
use crate::graph::{ConnectionKind, GasNetwork, Pipe};
use crate::solver::gas_properties::DEFAULT_GAS_TEMPERATURE_K;

use super::config::SteadyStateConfig;
use super::steady_state::{
    SolverControl, SolverProgress, SolverResult, network_with_scaled_compressor_lift,
    solve_steady_state_with_progress,
};

const LEGACY_BLEND_STEPS: [f64; 8] = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 0.95, 1.0];
const DEFAULT_OUTER_MAX_ITERS: usize = 12;
const DEFAULT_RELAX: f64 = 0.5;
const MIN_COMPRESSOR_RATIO: f64 = 1.0;
const MAX_COMPRESSOR_RATIO: f64 = 5.0;
const RATIO_SETTLE_EPS: f64 = 1e-4;
const FLOW_UPDATE_THRESHOLD_M3S: f64 = 0.01;
const TRANSPORT_NOMINAL_THRESHOLD: f64 = 2.0;
const MAP_CONTINUATION_COUPLING_MIN_SCALE: f64 = 0.5;
const CONTINUATION_HANDOFF_RELAX: f64 = 1.0;
const MAP_REFINE_SCALES: &[f64] = &[0.92, 0.96, 1.0];
const HANDOFF_PREFER_ESTIMATED_RESIDUAL: f64 = 7.0;
const MAX_PLAUSIBLE_COMPRESSOR_FLOW_M3S: f64 = 250.0;
const STUCK_RESIDUAL_RATIO_THRESHOLD: f64 = 10.0;
const DECISION_MIN_FED_P_IN_BAR: f64 = 5.0;
const DECISION_SLACK_EPS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressorMapMode {
    Legacy,
    Measurement,
    Biquadratic,
}

impl CompressorMapMode {
    pub fn api_label(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Measurement => "measurement",
            Self::Biquadratic => "biquadratic",
        }
    }

    pub fn parse_api(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "legacy" => Some(Self::Legacy),
            "measurement" => Some(Self::Measurement),
            "biquadratic" => Some(Self::Biquadratic),
            _ => None,
        }
    }
}

thread_local! {
    static SESSION_COMPRESSOR_MAP_MODE: RefCell<Option<CompressorMapMode>> =
        const { RefCell::new(None) };
}

/// Override session pour `compressor_map_mode()` sans `set_var` sur l'environnement.
pub fn set_thread_compressor_map_mode_override(mode: Option<CompressorMapMode>) {
    SESSION_COMPRESSOR_MAP_MODE.with(|slot| *slot.borrow_mut() = mode);
}

pub fn thread_compressor_map_mode_override() -> Option<CompressorMapMode> {
    SESSION_COMPRESSOR_MAP_MODE.with(|slot| *slot.borrow())
}

pub fn compressor_map_mode_from_env() -> CompressorMapMode {
    let Some(raw) = std::env::var("GAZFLOW_COMPRESSOR_MAP_MODE").ok() else {
        return CompressorMapMode::Legacy;
    };
    CompressorMapMode::parse_api(&raw).unwrap_or_else(|| {
        tracing::warn!(
            mode = raw.as_str(),
            "unknown GAZFLOW_COMPRESSOR_MAP_MODE, falling back to legacy"
        );
        CompressorMapMode::Legacy
    })
}

pub fn compressor_map_mode() -> CompressorMapMode {
    if let Some(mode) = thread_compressor_map_mode_override() {
        return mode;
    }
    compressor_map_mode_from_env()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CompressorOperatingPoint {
    pub station_id: String,
    pub q_m3s: f64,
    pub ratio: f64,
    pub p_in_bar: f64,
    pub p_out_bar: f64,
}

/// Points de fonctionnement compresseur pour l'API (réseau + dernier résultat solveur).
pub fn compressor_operating_points(
    network: &GasNetwork,
    result: &SolverResult,
    demands: &HashMap<String, f64>,
    demand_scale: f64,
) -> Vec<CompressorOperatingPoint> {
    let prefer_estimated = prefer_estimated_flow_for_map(result, 1e-6);
    let mut points = Vec::new();
    for pipe in network.pipes() {
        if pipe.kind != ConnectionKind::CompressorStation || !pipe.hydraulically_active() {
            continue;
        }
        let q_m3s = effective_flow_for_map_update(
            network,
            result,
            network
                .pipes()
                .filter(|p| p.kind == ConnectionKind::CompressorStation && p.hydraulically_active())
                .count(),
            demands,
            pipe,
            demand_scale,
            prefer_estimated,
        );
        let p_in_bar = map_inlet_pressure_bar(pipe, result);
        let p_out_solved = result.pressures.get(&pipe.to).copied().unwrap_or(0.0);
        let ratio_coeff = pipe.compressor_ratio_max.unwrap_or(1.08);
        let p_out_bar = if p_out_solved > 1.0 {
            p_out_solved
        } else {
            p_in_bar * ratio_coeff
        };
        let ratio = if p_in_bar > 1e-6 {
            (p_out_bar / p_in_bar).clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO)
        } else {
            ratio_coeff
        };
        points.push(CompressorOperatingPoint {
            station_id: pipe.id.clone(),
            q_m3s,
            ratio,
            p_in_bar,
            p_out_bar,
        });
    }
    points.sort_by(|a, b| a.station_id.cmp(&b.station_id));
    points
}

fn env_bool(name: &str, default: bool) -> bool {
    std::env::var(name)
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(default)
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

fn compressor_outer_max_iters() -> usize {
    env_usize(
        "GAZFLOW_COMPRESSOR_OUTER_MAX_ITERS",
        DEFAULT_OUTER_MAX_ITERS,
    )
    .clamp(1, 128)
}

fn compressor_relax() -> f64 {
    env_f64("GAZFLOW_COMPRESSOR_RELAX", DEFAULT_RELAX).clamp(0.0, 1.0)
}

fn compressor_strict_newton() -> bool {
    env_bool("GAZFLOW_COMPRESSOR_STRICT_NEWTON", false)
}

/// Partial accept dans l'outer loop / continuation finale (désactivé si strict Newton).
pub fn compressor_accept_partial_enabled() -> bool {
    !compressor_strict_newton()
}

fn compressor_accept_partial() -> bool {
    compressor_accept_partial_enabled()
}

fn steady_config_for_outer_iter(
    base: SteadyStateConfig,
    mode: CompressorMapMode,
    _residual: f64,
) -> SteadyStateConfig {
    let mut config = base;
    if matches!(
        mode,
        CompressorMapMode::Measurement | CompressorMapMode::Biquadratic
    ) {
        config.disable_compressor_r2_cap = true;
    }
    config
}

#[derive(Debug, Clone, Copy)]
struct RatioUpdateContext {
    q_m3s_norm: f64,
    residual: f64,
    tolerance: f64,
    nominal_ratio: f64,
    pressure_cap_ratio: f64,
    relax: f64,
    allow_map_target: bool,
}

/// Pure guard for one compressor ratio relaxation step (unit-tested).
fn guarded_compressor_ratio_step(
    current: f64,
    map_target: f64,
    ctx: RatioUpdateContext,
) -> Option<f64> {
    if ctx.q_m3s_norm < FLOW_UPDATE_THRESHOLD_M3S {
        return None;
    }

    let converged = ctx.residual <= ctx.tolerance;
    let is_transport = ctx.pressure_cap_ratio >= TRANSPORT_NOMINAL_THRESHOLD;

    if !ctx.allow_map_target {
        if !converged && is_transport && current < ctx.nominal_ratio {
            let next = (current + ctx.relax * (ctx.nominal_ratio - current))
                .clamp(current, MAX_COMPRESSOR_RATIO);
            return ratio_step_if_changed(current, next);
        }
        return None;
    }

    if !converged {
        if !is_transport {
            return None;
        }
        let cap = ctx.pressure_cap_ratio.min(MAX_COMPRESSOR_RATIO);
        if ctx.allow_map_target && ctx.residual > ctx.tolerance * STUCK_RESIDUAL_RATIO_THRESHOLD {
            let goal = map_target.clamp(ctx.nominal_ratio, cap);
            let next =
                (current + ctx.relax * (goal - current)).clamp(MIN_COMPRESSOR_RATIO, cap);
            return ratio_step_if_changed(current, next);
        }
        // Au nominal (allow_map_target), monter vers max(nominal, carte) sans jamais baisser.
        let upward_goal = map_target.max(ctx.nominal_ratio);
        if current >= upward_goal {
            return None;
        }
        let next = (current + ctx.relax * (upward_goal - current)).clamp(current, cap);
        return ratio_step_if_changed(current, next);
    }

    let next = (current + ctx.relax * (map_target - current))
        .clamp(MIN_COMPRESSOR_RATIO, ctx.pressure_cap_ratio.min(MAX_COMPRESSOR_RATIO));
    ratio_step_if_changed(current, next)
}

fn ratio_step_if_changed(current: f64, next: f64) -> Option<f64> {
    if (next - current).abs() > 1e-6 {
        Some(next)
    } else {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct DecisionSinkDeficit {
    pub sink_id: String,
    pub lower_bar: f64,
    pub p_resolved_bar: f64,
    pub deficit_bar: f64,
}

#[derive(Debug, Clone, Default)]
pub struct CompressorDecisionUpdate {
    pub cs_id: String,
    pub from_node: String,
    pub to_node: String,
    pub ratio_before: f64,
    pub ratio_after: f64,
    pub p_in_bar: f64,
    pub downstream_deficits: Vec<DecisionSinkDeficit>,
}

#[derive(Debug, Clone, Default)]
pub struct CompressorDecisionUpdateStats {
    pub updated: usize,
    pub max_delta: f64,
    pub total_slack_before: f64,
    pub total_slack_after: f64,
    pub updates: Vec<CompressorDecisionUpdate>,
}

/// Cible de ratio en mode "variables de décision" (NoVa NLP relaxé).
fn decision_ratio_target(
    current_ratio: f64,
    p_in_bar: f64,
    deficit_bar: f64,
    cap_ratio: f64,
    min_fed_p_in_bar: f64,
) -> Option<f64> {
    if !current_ratio.is_finite()
        || !p_in_bar.is_finite()
        || !deficit_bar.is_finite()
        || !cap_ratio.is_finite()
    {
        return None;
    }
    if p_in_bar < min_fed_p_in_bar || p_in_bar <= 0.0 {
        return None;
    }
    if deficit_bar <= 0.0 {
        return None;
    }
    let upper = cap_ratio.max(current_ratio);
    let r_target = ((p_in_bar + deficit_bar) / p_in_bar)
        .max(1.0)
        .clamp(current_ratio, upper);
    if r_target <= current_ratio + 1e-6 {
        None
    } else {
        Some(r_target)
    }
}

/// Débit normal total livré (somme des sinks) au palier de continuation courant.
pub(crate) fn estimate_total_delivery_flow_m3s(
    demands: &HashMap<String, f64>,
    demand_scale: f64,
) -> f64 {
    demands
        .values()
        .filter(|d| **d < 0.0)
        .map(|d| d.abs())
        .sum::<f64>()
        * demand_scale.max(0.0)
}

/// Estimation de débit normal par station quand le Newton n'a pas encore convergé (Q≈0).
pub fn estimate_station_norm_flow(
    active_compressors: usize,
    demands: &HashMap<String, f64>,
    demand_scale: f64,
) -> f64 {
    if active_compressors == 0 {
        return 0.0;
    }
    estimate_total_delivery_flow_m3s(demands, demand_scale) / active_compressors as f64
}

/// Débit normal estimé pour l'évaluation carte (topologie hub/branche + split distribution).
pub fn estimated_compressor_map_flow_m3s(
    network: &GasNetwork,
    pipe: &Pipe,
    demands: &HashMap<String, f64>,
    demand_scale: f64,
) -> f64 {
    let active = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation && p.hydraulically_active())
        .count();
    let total = estimate_total_delivery_flow_m3s(demands, demand_scale);
    estimated_map_flow_m3s(network, pipe, total, active, Some(demands), demand_scale)
}

fn prefer_estimated_flow_for_map(result: &SolverResult, tolerance: f64) -> bool {
    result.residual > tolerance.max(HANDOFF_PREFER_ESTIMATED_RESIDUAL)
}

fn plausible_solver_flow(q_m3s: f64) -> bool {
    (FLOW_UPDATE_THRESHOLD_M3S..=MAX_PLAUSIBLE_COMPRESSOR_FLOW_M3S).contains(&q_m3s)
}

fn effective_flow_for_map_update(
    network: &GasNetwork,
    result: &SolverResult,
    active_compressors: usize,
    demands: &HashMap<String, f64>,
    pipe: &Pipe,
    demand_scale: f64,
    prefer_estimated: bool,
) -> f64 {
    let total = estimate_total_delivery_flow_m3s(demands, demand_scale);
    let estimated = estimated_map_flow_m3s(
        network,
        pipe,
        total,
        active_compressors,
        Some(demands),
        demand_scale,
    );
    if prefer_estimated && estimated >= FLOW_UPDATE_THRESHOLD_M3S {
        return estimated;
    }
    let solver_q = result.flows.get(&pipe.id).copied().unwrap_or(0.0).abs();
    if plausible_solver_flow(solver_q) {
        return solver_q;
    }
    if estimated >= FLOW_UPDATE_THRESHOLD_M3S {
        estimated
    } else {
        solver_q
    }
}

fn map_inlet_pressure_bar(pipe: &Pipe, result: &SolverResult) -> f64 {
    let transport = pipe
        .equipment
        .compressor_pressure_cap_ratio
        .unwrap_or(1.0)
        >= TRANSPORT_NOMINAL_THRESHOLD;
    let p_in = result
        .pressures
        .get(&pipe.from)
        .copied()
        .unwrap_or(0.0);
    if p_in > 1.5 {
        p_in
    } else if transport {
        40.0
    } else {
        1.01325
    }
}

/// Pression inlet résolue réelle (sans fallback de régime). Sert au cap
/// dynamique `pressureOutMax / P_in` (Phase VI) : on ne cap que sur une
/// mesure physique valide, jamais sur une hypothèse de régime.
fn actual_inlet_pressure_bar(pipe: &Pipe, result: &SolverResult) -> f64 {
    result.pressures.get(&pipe.from).copied().unwrap_or(0.0)
}

/// Cap dynamique de ratio imposé par la limite physique outlet
/// `pressureOutMax` (Phase VI). Pour un couplage dur `P_out = r·P_in`, la
/// contrainte `P_out ≤ pressureOutMax` se réécrit `r ≤ pressureOutMax / P_in`.
/// Retourne `None` si la limite n'est pas définie ou si `p_in_bar` est
/// invalide/non résolu (auquel cas le cap statique `.net` reste seul en jeu).
fn dynamic_outlet_pressure_cap_ratio(pipe: &Pipe, p_in_bar: f64) -> Option<f64> {
    let p_out_max = pipe.equipment.compressor_pressure_out_max_bar?;
    if !p_in_bar.is_finite() || p_in_bar <= 1.0 {
        return None;
    }
    Some((p_out_max / p_in_bar).clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO))
}

fn network_has_transport_compressors(network: &GasNetwork) -> bool {
    network.pipes().any(|pipe| {
        if pipe.kind != ConnectionKind::CompressorStation || !pipe.hydraulically_active() {
            return false;
        }
        pipe.equipment.compressor_nominal_ratio.is_some()
            || pipe.compressor_ratio_max.unwrap_or(1.0) > 1.5
    })
}

fn should_try_compressor_outer_fallback(network: &GasNetwork) -> bool {
    if env_bool("GAZFLOW_SKIP_COMPRESSOR_OUTER", false) {
        return false;
    }
    if !network_has_transport_compressors(network) {
        return false;
    }
    env_bool("GAZFLOW_COMPRESSOR_OUTER", false) || network.node_count() >= 200
}

fn apply_compressor_blend(network: &GasNetwork, blend: f64) -> GasNetwork {
    let mut net = network.clone();
    let blend = blend.clamp(0.0, 1.0);
    for pipe in net.pipes_mut() {
        if pipe.kind != ConnectionKind::CompressorStation || !pipe.hydraulically_active() {
            continue;
        }
        let nominal = pipe
            .equipment
            .compressor_nominal_ratio
            .or(pipe.compressor_ratio_max)
            .unwrap_or(1.08)
            .max(1.0);
        pipe.compressor_ratio_max = Some(1.0 + (nominal - 1.0) * blend);
    }
    net
}

fn legacy_blend_schedule(max_iters: usize) -> Vec<f64> {
    let mut schedule = Vec::with_capacity(max_iters.max(1));
    for i in 0..max_iters.max(1) {
        let blend = LEGACY_BLEND_STEPS.get(i).copied().unwrap_or(1.0);
        schedule.push(blend);
    }
    schedule
}

fn solve_legacy_blend_sequence<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    on_progress: &mut F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    if let Ok(result) = solve_steady_state_with_progress(
        network,
        demands,
        initial_pressures,
        config,
        &mut *on_progress,
    ) && result.converged
        && result.residual <= config.tolerance
    {
        return Ok(result);
    }

    let mut warm_start = initial_pressures.cloned();
    let mut total_iterations = 0usize;
    let mut last_error: Option<anyhow::Error> = None;
    for blend in legacy_blend_schedule(compressor_outer_max_iters()) {
        let blended = apply_compressor_blend(network, blend);
        match solve_steady_state_with_progress(
            &blended,
            demands,
            warm_start.as_ref(),
            config,
            &mut *on_progress,
        ) {
            Ok(mut result) => {
                total_iterations += result.iterations;
                warm_start = Some(result.pressures.clone());
                result.iterations = total_iterations;
                if result.converged && result.residual <= config.tolerance {
                    result.converged = blend == 1.0;
                    return Ok(result);
                }
                last_error = Some(anyhow!(
                    "compressor outer stage blend={blend:.2} residual={:.3e}",
                    result.residual
                ));
            }
            Err(err) => {
                tracing::warn!(blend, error = %err, "compressor outer stage failed");
                last_error = Some(err);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("compressor outer loop exhausted all blends")))
}

fn target_ratio_from_catalog(
    catalog: &CompressorCatalog,
    pipe: &Pipe,
    ctx: &CompressorOperatingContext,
    mode: CompressorMapMode,
) -> Option<f64> {
    let station = catalog.station(&pipe.id)?;
    let operating = pipe
        .equipment
        .compressor_nominal_ratio
        .or(pipe.compressor_ratio_max);
    let cap = pipe.equipment.compressor_pressure_cap_ratio;
    let ratio = effective_ratio_with_nominal_for_mode(
        station,
        ctx,
        operating,
        cap,
        mode == CompressorMapMode::Biquadratic,
    );
    Some(ratio.clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RatioUpdateStats {
    updated: usize,
    max_delta: f64,
}

pub fn apply_compressor_decision_updates(
    network: &mut GasNetwork,
    result: &SolverResult,
    relax: f64,
    min_fed_p_in_bar: f64,
) -> CompressorDecisionUpdateStats {
    let downstream_by_cs: HashMap<String, Vec<(String, f64)>> = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation && p.hydraulically_active())
        .map(|pipe| {
            (
                pipe.id.clone(),
                downstream_bounded_sinks(network, &pipe.to),
            )
        })
        .collect();

    let mut stats = CompressorDecisionUpdateStats::default();
    let mut sink_slack_before: HashMap<String, f64> = HashMap::new();
    let mut sink_slack_after: HashMap<String, f64> = HashMap::new();

    for pipe in network.pipes_mut() {
        if pipe.kind != ConnectionKind::CompressorStation || !pipe.hydraulically_active() {
            continue;
        }

        let current = pipe
            .compressor_ratio_max
            .or(pipe.equipment.compressor_nominal_ratio)
            .unwrap_or(1.08)
            .clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO);
        let static_cap = pipe
            .equipment
            .compressor_pressure_cap_ratio
            .unwrap_or(MAX_COMPRESSOR_RATIO)
            .clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO);
        let p_in_bar = result.pressures.get(&pipe.from).copied().unwrap_or(0.0);
        let dynamic_cap =
            dynamic_outlet_pressure_cap_ratio(pipe, p_in_bar).unwrap_or(MAX_COMPRESSOR_RATIO);
        let cap = static_cap.min(dynamic_cap);

        let mut deficits = Vec::new();
        let mut max_deficit = 0.0_f64;
        for (sink_id, lower_bar) in downstream_by_cs.get(&pipe.id).cloned().unwrap_or_default() {
            let p_resolved_bar = result.pressures.get(&sink_id).copied().unwrap_or(0.0);
            let deficit_bar = (lower_bar - p_resolved_bar).max(0.0);
            max_deficit = max_deficit.max(deficit_bar);
            deficits.push(DecisionSinkDeficit {
                sink_id: sink_id.clone(),
                lower_bar,
                p_resolved_bar,
                deficit_bar,
            });
            sink_slack_before.entry(sink_id.clone()).or_insert(deficit_bar);
            sink_slack_after
                .entry(sink_id)
                .and_modify(|v| *v = v.min(deficit_bar))
                .or_insert(deficit_bar);
        }

        let ratio_after = if let Some(target) =
            decision_ratio_target(current, p_in_bar, max_deficit, cap, min_fed_p_in_bar)
        {
            (current + relax * (target - current)).clamp(current, cap)
        } else {
            current
        };
        let delta = (ratio_after - current).abs();
        if delta > 1e-6 {
            pipe.compressor_ratio_max = Some(ratio_after);
            stats.updated += 1;
            stats.max_delta = stats.max_delta.max(delta);
        }

        // Projection "one pass": la hausse de ratio lève ~p_in*(dr) sur les sinks aval.
        let projected_lift = (p_in_bar * (ratio_after - current)).max(0.0);
        for d in &deficits {
            let projected = (d.deficit_bar - projected_lift).max(0.0);
            sink_slack_after
                .entry(d.sink_id.clone())
                .and_modify(|v| *v = v.min(projected))
                .or_insert(projected);
        }

        stats.updates.push(CompressorDecisionUpdate {
            cs_id: pipe.id.clone(),
            from_node: pipe.from.clone(),
            to_node: pipe.to.clone(),
            ratio_before: current,
            ratio_after,
            p_in_bar,
            downstream_deficits: deficits,
        });
    }

    stats.total_slack_before = sink_slack_before.values().sum::<f64>();
    stats.total_slack_after = sink_slack_after.values().sum::<f64>();
    stats
}

#[expect(
    clippy::too_many_arguments,
    reason = "Keeps the existing compressor update inputs and mutable outputs explicit"
)]
fn apply_compressor_map_updates(
    network: &mut GasNetwork,
    result: &SolverResult,
    catalog: &CompressorCatalog,
    mode: CompressorMapMode,
    relax: f64,
    t_in_k: f64,
    tolerance: f64,
    demands: &HashMap<String, f64>,
    demand_scale: f64,
    allow_map_target: bool,
    prefer_estimated_flow: bool,
) -> RatioUpdateStats {
    let active_compressors = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation && p.hydraulically_active())
        .count();
    let map_flow_by_id: HashMap<String, f64> = network
        .pipes()
        .filter(|p| p.kind == ConnectionKind::CompressorStation && p.hydraulically_active())
        .map(|pipe| {
            (
                pipe.id.clone(),
                effective_flow_for_map_update(
                    network,
                    result,
                    active_compressors,
                    demands,
                    pipe,
                    demand_scale,
                    prefer_estimated_flow,
                ),
            )
        })
        .collect();
    let mut stats = RatioUpdateStats::default();
    for pipe in network.pipes_mut() {
        if pipe.kind != ConnectionKind::CompressorStation || !pipe.hydraulically_active() {
            continue;
        }
        let q_m3s_norm = map_flow_by_id.get(&pipe.id).copied().unwrap_or(0.0);
        let ctx_op = CompressorOperatingContext {
            q_m3s_norm,
            p_in_bar: map_inlet_pressure_bar(pipe, result).max(1e-3),
            t_in_k: t_in_k.max(1.0),
        };
        let nominal = pipe
            .equipment
            .compressor_nominal_ratio
            .or(pipe.compressor_ratio_max)
            .unwrap_or(1.08)
            .clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO);
        let current = pipe
            .compressor_ratio_max
            .or(pipe.equipment.compressor_nominal_ratio)
            .unwrap_or(1.08)
            .clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO);
        let map_target = target_ratio_from_catalog(catalog, pipe, &ctx_op, mode).unwrap_or(current);
        let static_cap = pipe
            .equipment
            .compressor_pressure_cap_ratio
            .unwrap_or(MAX_COMPRESSOR_RATIO)
            .clamp(MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO);
        let p_in_actual = actual_inlet_pressure_bar(pipe, result);
        let dynamic_cap =
            dynamic_outlet_pressure_cap_ratio(pipe, p_in_actual).unwrap_or(MAX_COMPRESSOR_RATIO);
        let pressure_cap = static_cap.min(dynamic_cap);
        let update_ctx = RatioUpdateContext {
            q_m3s_norm,
            residual: result.residual,
            tolerance,
            nominal_ratio: nominal,
            pressure_cap_ratio: pressure_cap,
            relax,
            allow_map_target,
        };
        let Some(next) = guarded_compressor_ratio_step(current, map_target.min(pressure_cap), update_ctx) else {
            continue;
        };
        let delta = (next - current).abs();
        pipe.compressor_ratio_max = Some(next);
        stats.updated += 1;
        stats.max_delta = stats.max_delta.max(delta);
    }
    stats
}

/// Couplage Q–ratio après un palier de continuation réussi (scale ≥ 0.5).
pub fn apply_map_ratios_after_continuation_step(
    network: &mut GasNetwork,
    demands: &HashMap<String, f64>,
    demand_scale: f64,
    result: &SolverResult,
    mode: CompressorMapMode,
    tolerance: f64,
) -> RatioUpdateStats {
    if demand_scale < MAP_CONTINUATION_COUPLING_MIN_SCALE {
        return RatioUpdateStats::default();
    }
    let Some(catalog) = network.compressor_catalog.clone() else {
        return RatioUpdateStats::default();
    };
    if catalog.stations.is_empty() {
        return RatioUpdateStats::default();
    }
    let prefer_estimated = prefer_estimated_flow_for_map(result, tolerance);
    apply_compressor_map_updates(
        network,
        result,
        &catalog,
        mode,
        CONTINUATION_HANDOFF_RELAX,
        DEFAULT_GAS_TEMPERATURE_K,
        tolerance,
        demands,
        demand_scale,
        true,
        prefer_estimated,
    )
}

fn refine_map_with_demand_continuation<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    warm_start: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    mode: CompressorMapMode,
    on_progress: &mut F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    let mut warm = warm_start.cloned();
    let mut total_iterations = 0usize;
    let mut nominal_result: Option<SolverResult> = None;
    for &scale in MAP_REFINE_SCALES {
        let scaled_demands: HashMap<String, f64> = demands
            .iter()
            .map(|(id, q)| (id.clone(), q * scale))
            .collect();
        let step_network = network_with_scaled_compressor_lift(network, scale);
        let mut step_config = steady_config_for_outer_iter(config, mode, f64::INFINITY);
        step_config.accept_partial_solution = compressor_accept_partial();
        let mut result = solve_steady_state_with_progress(
            &step_network,
            &scaled_demands,
            warm.as_ref(),
            step_config,
            &mut *on_progress,
        )?;
        total_iterations += result.iterations;
        result.iterations = total_iterations;
        warm = Some(result.pressures.clone());
        if (scale - 1.0).abs() < 1e-9 {
            nominal_result = Some(result);
        }
    }
    nominal_result.ok_or_else(|| anyhow!("map refinement continuation produced no result"))
}

fn solve_with_compressor_map<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    mode: CompressorMapMode,
    on_progress: &mut F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    let Some(catalog) = network.compressor_catalog.as_ref() else {
        tracing::debug!(
            ?mode,
            "compressor map mode enabled but no .cs catalog on network, running nominal solve"
        );
        return solve_steady_state_with_progress(
            network,
            demands,
            initial_pressures,
            config,
            &mut *on_progress,
        );
    };

    if catalog.stations.is_empty() {
        return solve_steady_state_with_progress(
            network,
            demands,
            initial_pressures,
            config,
            &mut *on_progress,
        );
    }

    let relax = compressor_relax();
    let max_iters = compressor_outer_max_iters();
    let t_in_k = DEFAULT_GAS_TEMPERATURE_K;
    let mut warm_start = initial_pressures.cloned();
    let mut adjusted_network = network.clone();
    let mut total_iterations = 0usize;
    let mut last_result: Option<SolverResult> = None;
    let mut best_result: Option<SolverResult> = None;
    let decision_mode = compressor_decision_variables_enabled();
    let mut best_slack_result: Option<SolverResult> = None;
    let mut best_slack_network: Option<GasNetwork> = None;
    let mut best_slack = f64::INFINITY;
    let mut previous_slack: Option<f64> = None;

    for outer in 0..max_iters {
        let mut steady_config = if outer == 0 {
            steady_config_for_outer_iter(config, mode, f64::INFINITY)
        } else {
            steady_config_for_outer_iter(
                config,
                mode,
                last_result
                    .as_ref()
                    .map(|r| r.residual)
                    .unwrap_or(f64::INFINITY),
            )
        };
        steady_config.accept_partial_solution = compressor_accept_partial();
        let result = solve_steady_state_with_progress(
            &adjusted_network,
            demands,
            warm_start.as_ref(),
            steady_config,
            &mut *on_progress,
        )?;
        total_iterations += result.iterations;
        let mut result = result;
        result.iterations = total_iterations;
        warm_start = Some(result.pressures.clone());
        last_result = Some(result.clone());
        if best_result
            .as_ref()
            .is_none_or(|best| result.residual < best.residual)
        {
            best_result = Some(result.clone());
        }

        let network_before_update = if decision_mode {
            Some(adjusted_network.clone())
        } else {
            None
        };
        let (updated, max_delta) = if decision_mode {
            let updates = apply_compressor_decision_updates(
                &mut adjusted_network,
                &result,
                relax,
                DECISION_MIN_FED_P_IN_BAR,
            );
            let slack = updates.total_slack_before;
            if slack + DECISION_SLACK_EPS < best_slack {
                best_slack = slack;
                best_slack_result = Some(result.clone());
                best_slack_network = network_before_update;
            }
            if let Some(prev) = previous_slack
                && slack >= prev - DECISION_SLACK_EPS
            {
                if slack > best_slack + DECISION_SLACK_EPS
                    && let (Some(best_net), Some(best_res)) =
                        (best_slack_network.as_ref(), best_slack_result.as_ref())
                {
                    adjusted_network = best_net.clone();
                    warm_start = Some(best_res.pressures.clone());
                }
                tracing::debug!(
                    outer = outer + 1,
                    slack,
                    prev_slack = prev,
                    "compressor decision outer loop: slack stopped decreasing, stopping"
                );
                break;
            }
            previous_slack = Some(slack);
            tracing::debug!(
                outer = outer + 1,
                updated = updates.updated,
                max_delta = updates.max_delta,
                residual = result.residual,
                slack_before = updates.total_slack_before,
                slack_after = updates.total_slack_after,
                "compressor decision outer iteration updated ratios"
            );
            (updates.updated, updates.max_delta)
        } else {
            let updates = apply_compressor_map_updates(
                &mut adjusted_network,
                &result,
                catalog,
                mode,
                relax,
                t_in_k,
                config.tolerance,
                demands,
                1.0,
                true,
                prefer_estimated_flow_for_map(&result, config.tolerance),
            );
            tracing::debug!(
                outer = outer + 1,
                updated = updates.updated,
                max_delta = updates.max_delta,
                residual = result.residual,
                "compressor map outer iteration updated ratios"
            );
            (updates.updated, updates.max_delta)
        };

        if result.converged
            && result.residual <= config.tolerance
            && (updated == 0 || max_delta <= RATIO_SETTLE_EPS)
        {
            return Ok(result);
        }

        if updated == 0 {
            tracing::debug!(
                outer = outer + 1,
                residual = result.residual,
                "compressor map outer loop: ratios settled, stopping"
            );
            break;
        }
    }

    if decision_mode
        && let Some(best) = best_slack_result.clone()
    {
        best_result = Some(best.clone());
        if let Some(best_net) = best_slack_network {
            adjusted_network = best_net;
        }
        warm_start = Some(best.pressures.clone());
    }

    if let Some(mut result) = best_result {
        // Le meilleur état hydraulique seul ne démontre pas la convergence des ratios.
        let hydraulically_converged = result.converged && result.residual <= config.tolerance;
        result.converged = false;
        if hydraulically_converged {
            return Ok(result);
        }
        if let Ok(mut blended) = solve_legacy_blend_sequence(
            &adjusted_network,
            demands,
            warm_start.as_ref(),
            config,
            &mut *on_progress,
        ) && blended.residual < result.residual
        {
            tracing::info!(
                before = result.residual,
                after = blended.residual,
                "compressor map outer loop improved via legacy ratio blend polish"
            );
            blended.converged = false;
            return Ok(blended);
        }
        if let Ok(mut refined) = refine_map_with_demand_continuation(
            &adjusted_network,
            demands,
            warm_start.as_ref(),
            config,
            mode,
            &mut *on_progress,
        ) && refined.residual < result.residual
        {
            tracing::info!(
                before = result.residual,
                after = refined.residual,
                "compressor map outer loop improved via demand continuation refine"
            );
            refined.converged = false;
            return Ok(refined);
        }
        tracing::info!(
            residual = result.residual,
            tolerance = config.tolerance,
            "compressor map outer loop returning best partial hydraulic state"
        );
        return Ok(result);
    }

    Err(anyhow!(
        "compressor map outer loop exhausted ({max_iters} iterations) without hydraulic convergence"
    ))
}

pub(crate) fn solve_with_compressor_loop<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    mut on_progress: F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    if !network_has_transport_compressors(network) {
        return solve_steady_state_with_progress(
            network,
            demands,
            initial_pressures,
            config,
            on_progress,
        );
    }
    let mode = compressor_map_mode();
    match mode {
        CompressorMapMode::Legacy => solve_legacy_blend_sequence(
            network,
            demands,
            initial_pressures,
            config,
            &mut on_progress,
        ),
        CompressorMapMode::Measurement | CompressorMapMode::Biquadratic => {
            solve_with_compressor_map(
                network,
                demands,
                initial_pressures,
                config,
                mode,
                &mut on_progress,
            )
        }
    }
}

pub(crate) fn solve_compressor_outer_fallback<F>(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    initial_pressures: Option<&HashMap<String, f64>>,
    config: SteadyStateConfig,
    mut on_progress: F,
) -> Result<SolverResult>
where
    F: FnMut(SolverProgress) -> SolverControl,
{
    if !should_try_compressor_outer_fallback(network) {
        bail!("compressor outer fallback not applicable");
    }
    tracing::info!("trying compressor outer loop after continuation failure");
    solve_legacy_blend_sequence(
        network,
        demands,
        initial_pressures,
        config,
        &mut on_progress,
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::CompressorMapMode;
    use super::{
        FLOW_UPDATE_THRESHOLD_M3S, RatioUpdateContext, decision_ratio_target,
        guarded_compressor_ratio_step,
    };
    use serial_test::serial;

    fn ctx(q: f64, residual: f64, tolerance: f64, nominal: f64, relax: f64) -> RatioUpdateContext {
        RatioUpdateContext {
            q_m3s_norm: q,
            residual,
            tolerance,
            nominal_ratio: nominal,
            pressure_cap_ratio: 4.09,
            relax,
            allow_map_target: true,
        }
    }

    #[test]
    #[serial]
    fn compressor_map_mode_parses_measurement() {
        super::set_thread_compressor_map_mode_override(None);
        unsafe { std::env::set_var("GAZFLOW_COMPRESSOR_MAP_MODE", "measurement") };
        assert_eq!(super::compressor_map_mode(), CompressorMapMode::Measurement);
        unsafe { std::env::remove_var("GAZFLOW_COMPRESSOR_MAP_MODE") };
    }

    #[test]
    fn compressor_map_mode_parse_api_labels() {
        assert_eq!(
            CompressorMapMode::parse_api("biquadratic"),
            Some(CompressorMapMode::Biquadratic)
        );
        assert_eq!(CompressorMapMode::parse_api("unknown"), None);
        assert_eq!(
            CompressorMapMode::Legacy.api_label(),
            "legacy"
        );
    }

    #[test]
    #[serial]
    fn compressor_map_mode_session_override_takes_precedence() {
        unsafe { std::env::set_var("GAZFLOW_COMPRESSOR_MAP_MODE", "legacy") };
        super::set_thread_compressor_map_mode_override(Some(CompressorMapMode::Measurement));
        assert_eq!(super::compressor_map_mode(), CompressorMapMode::Measurement);
        super::set_thread_compressor_map_mode_override(None);
        unsafe { std::env::remove_var("GAZFLOW_COMPRESSOR_MAP_MODE") };
    }

    #[test]
    fn guarded_ratio_skips_low_flow() {
        let update = guarded_compressor_ratio_step(2.0, 1.5, ctx(0.005, 1e-7, 1e-6, 4.0, 0.5));
        assert!(update.is_none());
        assert!(0.005 < FLOW_UPDATE_THRESHOLD_M3S);
    }

    #[test]
    fn decision_ratio_target_skips_not_fed() {
        let target = decision_ratio_target(1.2, 4.9, 8.0, 3.0, 5.0);
        assert!(target.is_none());
    }

    #[test]
    fn decision_ratio_target_skips_zero_deficit() {
        let target = decision_ratio_target(1.2, 50.0, 0.0, 3.0, 5.0);
        assert!(target.is_none());
    }

    #[test]
    fn decision_ratio_target_bumps_normally() {
        let target = decision_ratio_target(1.1, 50.0, 10.0, 3.0, 5.0).expect("target");
        assert!((target - 1.2).abs() < 1e-9);
    }

    #[test]
    fn decision_ratio_target_clamps_to_cap() {
        let target = decision_ratio_target(1.1, 50.0, 200.0, 2.0, 5.0).expect("target");
        assert!((target - 2.0).abs() < 1e-9);
    }

    #[test]
    fn decision_ratio_target_never_lowers_current() {
        let target = decision_ratio_target(1.4, 50.0, 2.0, 1.2, 5.0);
        assert!(target.is_none());
    }

    #[test]
    fn guarded_ratio_skips_non_transport_before_convergence() {
        let ctx = RatioUpdateContext {
            q_m3s_norm: 1.0,
            residual: 0.1,
            tolerance: 1e-6,
            nominal_ratio: 1.08,
            pressure_cap_ratio: 1.5,
            relax: 0.5,
            allow_map_target: true,
        };
        let update = guarded_compressor_ratio_step(1.2, 1.5, ctx);
        assert!(update.is_none());
    }

    #[test]
    fn guarded_ratio_transport_moves_upward_toward_nominal_before_convergence() {
        let update = guarded_compressor_ratio_step(2.5, 1.5, ctx(1.0, 0.01, 1e-6, 4.09, 0.5))
            .expect("transport should update upward");
        assert!(update > 2.5);
        assert!(update <= 4.09);
    }

    #[test]
    fn guarded_ratio_transport_blocks_downward_before_convergence() {
        let update =
            guarded_compressor_ratio_step(4.2, 1.5, ctx(1.0, 5e-6, 1e-6, 4.09, 0.5));
        assert!(update.is_none());
    }

    #[test]
    fn guarded_ratio_stuck_allows_bidirectional_toward_map_target() {
        let update = guarded_compressor_ratio_step(1.5, 1.1, ctx(1.0, 0.05, 1e-3, 1.08, 0.5))
            .expect("stuck residual should relax toward map target");
        assert!(update < 1.5);
        assert!((update - 1.3).abs() < 1e-9);
    }

    #[test]
    fn guarded_ratio_uses_map_target_when_converged() {
        let update = guarded_compressor_ratio_step(3.0, 2.0, ctx(1.0, 1e-7, 1e-6, 4.09, 0.5))
            .expect("converged update");
        assert!(update < 3.0);
        assert!((update - 2.5).abs() < 1e-9);
    }

    #[test]
    fn guarded_ratio_blocks_map_target_before_nominal() {
        let mut ctx = ctx(1.0, 1e-7, 1e-6, 4.09, 0.5);
        ctx.allow_map_target = false;
        let update = guarded_compressor_ratio_step(3.0, 2.0, ctx);
        assert!(update.is_none());
    }

    #[test]
    fn guarded_ratio_transport_moves_upward_toward_map_target_before_convergence() {
        let update = guarded_compressor_ratio_step(1.08, 1.11, ctx(18.0, 8.0, 3e-3, 1.08, 0.5))
            .expect("map target above nominal should update upward");
        assert!(update > 1.08);
        assert!(update <= 1.11);
    }

    #[test]
    fn guarded_ratio_stuck_relaxes_downward_toward_map_before_convergence() {
        let update = guarded_compressor_ratio_step(1.2, 1.11, ctx(18.0, 8.0, 3e-3, 1.08, 0.5))
            .expect("stuck transport should relax toward map target");
        assert!(update < 1.2);
        assert!((update - 1.155).abs() < 1e-9);
    }

    #[test]
    fn estimated_flow_splits_total_delivery_across_compressors() {
        let active = 2usize;
        let mut demands = HashMap::new();
        demands.insert("sink".into(), -120.0);
        let per_station = super::estimate_station_norm_flow(active, &demands, 1.0);
        assert!((per_station - 60.0).abs() < 1e-9);
    }

    fn pipe_with_outlet_limit(p_out_max: Option<f64>) -> crate::graph::Pipe {
        use crate::graph::{ConnectionKind, EquipmentSpec, Pipe};
        Pipe {
            id: "cs".into(),
            from: "in".into(),
            to: "out".into(),
            kind: ConnectionKind::CompressorStation,
            equipment: EquipmentSpec {
                compressor_pressure_out_max_bar: p_out_max,
                compressor_pressure_cap_ratio: Some(4.09),
                compressor_nominal_ratio: Some(1.08),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn dynamic_outlet_cap_none_without_limit() {
        let pipe = pipe_with_outlet_limit(None);
        assert!(super::dynamic_outlet_pressure_cap_ratio(&pipe, 79.0).is_none());
    }

    #[test]
    fn dynamic_outlet_cap_none_for_unresolved_p_in() {
        let pipe = pipe_with_outlet_limit(Some(86.0));
        // P_in non résolu (≤1 bar) : on ne cap pas sur une hypothèse, le cap
        // statique `.net` reste seul en jeu.
        assert!(super::dynamic_outlet_pressure_cap_ratio(&pipe, 0.0).is_none());
        assert!(super::dynamic_outlet_pressure_cap_ratio(&pipe, 1.0).is_none());
    }

    #[test]
    fn dynamic_outlet_cap_caps_map_target_to_pressure_out_max() {
        // CS1 GasLib-582 : pressureOutMax=86 bar, P_in résolu ≈ 79 bar.
        // Cible carte 1,487 · 79 = 117 bar > 86 → cap dynamique = 86/79 ≈ 1,089.
        let pipe = pipe_with_outlet_limit(Some(86.0));
        let cap = super::dynamic_outlet_pressure_cap_ratio(&pipe, 79.0).expect("cap");
        assert!((cap - (86.0 / 79.0)).abs() < 1e-9);
        assert!(cap < 1.487);
        // P_out couplé = cap · P_in ≤ pressureOutMax.
        assert!(cap * 79.0 <= 86.0 + 1e-9);
    }
}
