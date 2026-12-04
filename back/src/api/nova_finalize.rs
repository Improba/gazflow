//! Point d'entrée API pour la finalisation du verdict NoVa (Newton post-hoc, escalade IPOPT).

use std::collections::HashMap;

use crate::gaslib::ScenarioDemands;
use crate::graph::GasNetwork;
use crate::solver::{
    self, GasComposition, NovaCause, NovaDiagnostics, NovaSolverSignature, NovaVerdict,
    SolverResult,
};

/// Mode d'escalade IPOPT piloté par `GAZFLOW_NOVA_IPOPT_ESCALATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IpoptEscalationMode {
    Off,
    /// `1`, `true`, `on` — escalade si signature Unresolved.
    On,
    /// `on-notsolved` — escalade si signature Unresolved et cause `NotSolvedLocal`.
    OnNotSolved,
}

fn default_ipopt_escalation_mode() -> IpoptEscalationMode {
    #[cfg(feature = "nlp-ipopt")]
    {
        IpoptEscalationMode::OnNotSolved
    }
    #[cfg(not(feature = "nlp-ipopt"))]
    {
        IpoptEscalationMode::Off
    }
}

/// Lit le mode d'escalade depuis l'environnement.
/// Avec le feature `nlp-ipopt` : `on-notsolved` par défaut (IPOPT est le chercheur NoVa
/// quand Newton n'établit pas de point). Sans le feature : `off`.
/// `off` / `0` / `false` désactive même si le feature est compilé.
pub(crate) fn ipopt_escalation_mode() -> IpoptEscalationMode {
    #[cfg(not(feature = "nlp-ipopt"))]
    static IPOPT_ENV_WITHOUT_FEATURE: std::sync::Once = std::sync::Once::new();
    match std::env::var("GAZFLOW_NOVA_IPOPT_ESCALATION")
        .ok()
        .as_deref()
        .map(str::trim)
    {
        None | Some("") => default_ipopt_escalation_mode(),
        Some(v) if matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "off") => {
            IpoptEscalationMode::Off
        }
        Some(v) if matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "on") => {
            #[cfg(not(feature = "nlp-ipopt"))]
            IPOPT_ENV_WITHOUT_FEATURE.call_once(|| {
                eprintln!(
                    "warning: GAZFLOW_NOVA_IPOPT_ESCALATION is set but binary was built without nlp-ipopt feature"
                );
            });
            IpoptEscalationMode::On
        }
        Some(v) if v.eq_ignore_ascii_case("on-notsolved") || v.eq_ignore_ascii_case("maybe") => {
            #[cfg(not(feature = "nlp-ipopt"))]
            IPOPT_ENV_WITHOUT_FEATURE.call_once(|| {
                eprintln!(
                    "warning: GAZFLOW_NOVA_IPOPT_ESCALATION is set but binary was built without nlp-ipopt feature"
                );
            });
            IpoptEscalationMode::OnNotSolved
        }
        Some(_) => IpoptEscalationMode::Off,
    }
}

fn should_attempt_ipopt_escalation(verdict: &NovaVerdict, mode: IpoptEscalationMode) -> bool {
    if verdict.solver_signature != NovaSolverSignature::Unresolved {
        return false;
    }
    match mode {
        IpoptEscalationMode::Off => false,
        IpoptEscalationMode::On => true,
        IpoptEscalationMode::OnNotSolved => verdict.cause == NovaCause::NotSolvedLocal,
    }
}

#[cfg(any(test, feature = "nlp-ipopt"))]
const IPOPT_POINT_WARNING: &str = "Point établi par IPOPT (modèle in-repo).";

#[cfg(any(test, feature = "nlp-ipopt"))]
fn solver_result_from_ipopt_pressures(
    network: &GasNetwork,
    demands: &HashMap<String, f64>,
    gas: GasComposition,
    pressures_bar: &HashMap<String, f64>,
    base: &SolverResult,
    residual_inf: f64,
    iterations: i32,
    tol_m3s: f64,
) -> SolverResult {
    let mut working = match crate::solver::newton::solver_result_from_pressures(
        network,
        demands,
        gas,
        pressures_bar,
        iterations.max(0) as usize,
    ) {
        Ok(mut reconstructed) => {
            reconstructed.converged = residual_inf.is_finite()
                && residual_inf <= tol_m3s
                && !reconstructed.pressures.is_empty()
                && reconstructed.pressures.values().all(|p| p.is_finite())
                && reconstructed.flows.values().all(|q| q.is_finite());
            reconstructed
        }
        Err(error) => {
            tracing::debug!(%error, "could not reconstruct hydraulic state from IPOPT pressures");
            SolverResult::from_core(
                pressures_bar.clone(),
                HashMap::new(),
                iterations.max(0) as usize,
                residual_inf,
                false,
            )
        }
    };
    working.equipment_states = base.equipment_states.clone();
    working.warnings = base.warnings.clone();
    let warning = if working.converged {
        IPOPT_POINT_WARNING
    } else {
        "État IPOPT disponible pour diagnostic, sans convergence établie."
    };
    if !working.warnings.iter().any(|item| item == warning) {
        working.warnings.push(warning.to_string());
    }
    if residual_inf.is_finite() {
        working.residual = residual_inf.min(working.residual);
    }
    working
}

/// Verdict NoVa pour une escalade IPOPT en `BoundViolation` (testable sans IPOPT réel).
#[cfg(any(test, feature = "nlp-ipopt"))]
#[expect(
    clippy::too_many_arguments,
    reason = "Keeps the existing IPOPT state and diagnostic inputs explicit"
)]
fn ipopt_bound_violation_verdict(
    network: &GasNetwork,
    scenario: Option<&ScenarioDemands>,
    demands: &HashMap<String, f64>,
    gas: GasComposition,
    pressures_bar: HashMap<String, f64>,
    base_result: &SolverResult,
    tol_m3s: f64,
    residual_inf: f64,
    iterations: i32,
) -> (NovaVerdict, SolverResult) {
    let ipopt_result = solver_result_from_ipopt_pressures(
        network,
        demands,
        gas,
        &pressures_bar,
        base_result,
        residual_inf,
        iterations,
        tol_m3s,
    );

    let verdict = match scenario {
        Some(sc) => {
            let diagnostics = solver::compute_nova_diagnostics(network, sc, &ipopt_result);
            let converged = residual_inf <= tol_m3s;
            let mut verdict =
                solver::nova_verdict(&diagnostics, converged, tol_m3s, &ipopt_result);
            verdict.solver_signature = NovaSolverSignature::IpoptEscalation;
            verdict.iterations = iterations.max(0) as usize;
            verdict
        }
        None => NovaVerdict {
            feasible: false,
            deficit_sinks: Vec::new(),
            cause: if ipopt_result.converged {
                NovaCause::PressureDeficit
            } else {
                NovaCause::NotSolvedLocal
            },
            converged: ipopt_result.converged,
            demand_scale_achieved: Some(ipopt_result.demand_scale_achieved),
            residual_m3s: residual_inf,
            iterations: iterations.max(0) as usize,
            solver_signature: NovaSolverSignature::IpoptEscalation,
        },
    };
    (verdict, ipopt_result)
}

/// Dérive le verdict NoVa à partir des diagnostics et du résultat solveur local.
/// Peut tenter des redémarrages locaux (pressions scalées) puis escalader vers IPOPT.
/// Retourne le verdict **et** l'état (pressions/débits) à publier : après IPOPT
/// c'est le point IPOPT, pas l'itéré Newton non convergé.
#[expect(
    clippy::too_many_arguments,
    reason = "Keeps the existing NoVa solver and diagnostics boundary stable"
)]
pub(crate) fn finalize_nova_verdict(
    network: &GasNetwork,
    scenario: Option<&ScenarioDemands>,
    demands: &HashMap<String, f64>,
    gas: GasComposition,
    diagnostics: &NovaDiagnostics,
    converged: bool,
    tol_m3s: f64,
    result: &SolverResult,
) -> (NovaVerdict, SolverResult) {
    let mut verdict = solver::nova_verdict(diagnostics, converged, tol_m3s, result);
    let mut working = result.clone();

    if verdict.cause == NovaCause::NotSolvedLocal
        && let Some((improved_verdict, improved_result)) =
            try_local_pressure_restarts(network, scenario, demands, gas, tol_m3s, &working)
    {
        verdict = improved_verdict;
        working = improved_result;
    }

    let mode = ipopt_escalation_mode();
    if !should_attempt_ipopt_escalation(&verdict, mode) {
        return (verdict, working);
    }

    #[cfg(feature = "nlp-ipopt")]
    {
        if let Some(escalated) =
            try_ipopt_escalation(network, scenario, demands, gas, &working, tol_m3s)
        {
            return escalated;
        }
    }

    #[cfg(not(feature = "nlp-ipopt"))]
    {
        let _ = (network, scenario, demands, gas, &working);
        if mode != IpoptEscalationMode::Off {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                eprintln!(
                    "warning: NoVa IPOPT escalation requested but nlp-ipopt feature is not enabled"
                );
            });
        }
    }

    (verdict, working)
}

/// Nombre de redémarrages locaux (pressions scalées) si `NotSolvedLocal`.
/// `GAZFLOW_NOVA_LOCAL_RESTARTS` : entier ≥ 0 (défaut **2**).
fn local_restart_count() -> usize {
    std::env::var("GAZFLOW_NOVA_LOCAL_RESTARTS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(2)
}

fn try_local_pressure_restarts(
    network: &GasNetwork,
    scenario: Option<&ScenarioDemands>,
    demands: &HashMap<String, f64>,
    gas: GasComposition,
    tol_m3s: f64,
    base: &SolverResult,
) -> Option<(NovaVerdict, SolverResult)> {
    let n_restarts = local_restart_count();
    if n_restarts == 0 || base.pressures.is_empty() {
        return None;
    }

    let scales: Vec<f64> = match n_restarts {
        1 => vec![0.92],
        2 => vec![0.90, 1.10],
        _ => {
            let mut s = vec![0.85, 0.92, 1.08, 1.15];
            s.truncate(n_restarts);
            s
        }
    };

    let cfg = solver::SteadyStateConfig {
        gas_composition: gas,
        max_iter: 800,
        tolerance: tol_m3s,
        ..solver::SteadyStateConfig::default()
    };

    for scale in scales {
        let mut init = HashMap::new();
        for (id, &p) in &base.pressures {
            init.insert(id.clone(), (p * scale).clamp(5.0, 150.0));
        }
        let Ok(candidate) = solver::solve_steady_state_with_progress(
            network,
            demands,
            Some(&init),
            cfg,
            |_| solver::SolverControl::Continue,
        ) else {
            continue;
        };
        if !candidate.is_full_demand_solution() || candidate.residual > tol_m3s {
            continue;
        }
        let Some(sc) = scenario else {
            continue;
        };
        let diagnostics = solver::compute_nova_diagnostics(network, sc, &candidate);
        let mut v = solver::nova_verdict(&diagnostics, true, tol_m3s, &candidate);
        if v.feasible || v.cause != NovaCause::NotSolvedLocal {
            v.solver_signature = NovaSolverSignature::NewtonPosthoc;
            return Some((v, candidate));
        }
    }
    None
}

#[cfg(feature = "nlp-ipopt")]
fn try_ipopt_escalation(
    network: &GasNetwork,
    scenario: Option<&ScenarioDemands>,
    demands: &HashMap<String, f64>,
    gas: GasComposition,
    result: &SolverResult,
    tol_m3s: f64,
) -> Option<(NovaVerdict, SolverResult)> {
    use solver::{NovaIpoptOptions, NovaIpoptVerdict, solve_nova_with_ipopt};

    let starts: Vec<Option<HashMap<String, f64>>> = vec![
        Some(result.pressures.clone()),
        None, // cold uniform start inside IPOPT defaults
        {
            let mut uniform = HashMap::new();
            for id in result.pressures.keys() {
                uniform.insert(id.clone(), 70.0);
            }
            Some(uniform)
        },
    ];

    for initial in starts {
        let opts = NovaIpoptOptions {
            initial_pressures_bar: initial,
            ..NovaIpoptOptions::default()
        };
        let Ok(ipopt) = solve_nova_with_ipopt(network, demands, gas, &opts) else {
            continue;
        };
        match ipopt {
            NovaIpoptVerdict::Feasible {
                pressures_bar,
                residual_inf,
                iterations,
                ..
            } => {
                let working = solver_result_from_ipopt_pressures(
                    network,
                    demands,
                    gas,
                    &pressures_bar,
                    result,
                    residual_inf,
                    iterations,
                    tol_m3s,
                );
                let mut verdict = match scenario {
                    Some(sc) => {
                        let diagnostics =
                            solver::compute_nova_diagnostics(network, sc, &working);
                        let converged = residual_inf <= tol_m3s;
                        solver::nova_verdict(&diagnostics, converged, tol_m3s, &working)
                    }
                    None => NovaVerdict {
                        feasible: working.converged,
                        deficit_sinks: Vec::new(),
                        cause: if working.converged {
                            NovaCause::Feasible
                        } else {
                            NovaCause::NotSolvedLocal
                        },
                        converged: working.converged,
                        demand_scale_achieved: Some(1.0),
                        residual_m3s: residual_inf,
                        iterations: iterations.max(0) as usize,
                        solver_signature: NovaSolverSignature::IpoptEscalation,
                    },
                };
                verdict.solver_signature = NovaSolverSignature::IpoptEscalation;
                verdict.iterations = iterations.max(0) as usize;
                verdict.residual_m3s = residual_inf;
                verdict.demand_scale_achieved = Some(1.0);
                return Some((verdict, working));
            }
            NovaIpoptVerdict::BoundViolation {
                pressures_bar,
                residual_inf,
                iterations,
                ..
            } => {
                return Some(ipopt_bound_violation_verdict(
                    network,
                    scenario,
                    demands,
                    gas,
                    pressures_bar,
                    result,
                    tol_m3s,
                    residual_inf,
                    iterations,
                ));
            }
            NovaIpoptVerdict::NotSolvedLocal { .. } | NovaIpoptVerdict::Error { .. } => continue,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    fn unresolved_verdict(cause: NovaCause) -> NovaVerdict {
        NovaVerdict {
            feasible: false,
            deficit_sinks: vec![],
            cause,
            converged: false,
            demand_scale_achieved: None,
            residual_m3s: 1.0,
            iterations: 10,
            solver_signature: NovaSolverSignature::Unresolved,
        }
    }

    #[test]
    #[serial]
    fn ipopt_escalation_mode_default_depends_on_feature() {
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
        #[cfg(feature = "nlp-ipopt")]
        assert_eq!(ipopt_escalation_mode(), IpoptEscalationMode::OnNotSolved);
        #[cfg(not(feature = "nlp-ipopt"))]
        assert_eq!(ipopt_escalation_mode(), IpoptEscalationMode::Off);
    }

    #[test]
    #[serial]
    fn ipopt_escalation_mode_off_values() {
        for value in ["0", "false", "off", "OFF", "False"] {
            unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", value) };
            assert_eq!(
                ipopt_escalation_mode(),
                IpoptEscalationMode::Off,
                "expected Off for {value}"
            );
        }
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
    }

    #[test]
    #[serial]
    fn ipopt_escalation_mode_parses_enabled_values() {
        for value in ["1", "true", "on", "ON", "True"] {
            unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", value) };
            assert_eq!(
                ipopt_escalation_mode(),
                IpoptEscalationMode::On,
                "expected On for {value}"
            );
        }
        unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", "on-notsolved") };
        assert_eq!(ipopt_escalation_mode(), IpoptEscalationMode::OnNotSolved);
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
    }

    #[test]
    #[serial]
    fn ipopt_escalation_mode_maybe_is_on_notsolved() {
        unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", "maybe") };
        assert_eq!(ipopt_escalation_mode(), IpoptEscalationMode::OnNotSolved);
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
    }

    #[test]
    #[serial]
    fn ipopt_escalation_mode_unknown_value_is_off() {
        unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", "whatever") };
        assert_eq!(ipopt_escalation_mode(), IpoptEscalationMode::Off);
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
    }

    #[test]
    fn should_not_escalate_when_mode_off() {
        let verdict = unresolved_verdict(NovaCause::NotSolvedLocal);
        assert!(!should_attempt_ipopt_escalation(
            &verdict,
            IpoptEscalationMode::Off
        ));
    }

    #[test]
    fn on_notsolved_only_escalates_not_solved_local() {
        let not_solved = unresolved_verdict(NovaCause::NotSolvedLocal);
        let deficit = unresolved_verdict(NovaCause::PressureDeficit);
        assert!(should_attempt_ipopt_escalation(
            &not_solved,
            IpoptEscalationMode::OnNotSolved
        ));
        assert!(!should_attempt_ipopt_escalation(
            &deficit,
            IpoptEscalationMode::OnNotSolved
        ));
    }

    #[test]
    fn on_escalates_any_unresolved() {
        let verdict = unresolved_verdict(NovaCause::PressureDeficit);
        assert!(should_attempt_ipopt_escalation(&verdict, IpoptEscalationMode::On));
    }

    #[test]
    fn never_escalate_when_signature_not_unresolved() {
        let mut verdict = unresolved_verdict(NovaCause::NotSolvedLocal);
        verdict.solver_signature = NovaSolverSignature::NewtonPosthoc;
        assert!(!should_attempt_ipopt_escalation(&verdict, IpoptEscalationMode::On));
    }

    #[test]
    #[serial]
    fn finalize_skips_escalation_when_mode_off() {
        unsafe { std::env::set_var("GAZFLOW_NOVA_IPOPT_ESCALATION", "off") };
        let network = GasNetwork::new();
        let demands = HashMap::new();
        let gas = GasComposition::default();
        let diagnostics = NovaDiagnostics::default();
        let result = SolverResult::from_core(HashMap::new(), HashMap::new(), 5, 1.0, false);
        let (verdict, working) = finalize_nova_verdict(
            &network,
            None,
            &demands,
            gas,
            &diagnostics,
            false,
            1e-3,
            &result,
        );
        assert_eq!(verdict.solver_signature, NovaSolverSignature::Unresolved);
        assert_eq!(verdict.cause, NovaCause::NotSolvedLocal);
        assert_eq!(working.residual, 1.0);
        unsafe { std::env::remove_var("GAZFLOW_NOVA_IPOPT_ESCALATION") };
    }

    #[test]
    fn ipopt_pressure_without_reconstructed_flows_is_unresolved() {
        let network = GasNetwork::new();
        let result = SolverResult::from_core(
            HashMap::new(),
            HashMap::from([("old-flow".into(), 10.0)]),
            5,
            1.0,
            false,
        );
        let pressures = HashMap::from([("n1".to_string(), 10.0)]);
        let (verdict, working) = ipopt_bound_violation_verdict(
            &network,
            None,
            &HashMap::new(),
            GasComposition::default(),
            pressures,
            &result,
            1e-3,
            1e-6,
            42,
        );
        assert_eq!(verdict.solver_signature, NovaSolverSignature::IpoptEscalation);
        assert_eq!(verdict.cause, NovaCause::NotSolvedLocal);
        assert!(!verdict.feasible);
        assert!(!working.converged);
        assert!(working.flows.is_empty());
        assert!(verdict.deficit_sinks.is_empty());
        assert_eq!(verdict.iterations, 42);
        assert_eq!(working.pressures.get("n1").copied(), Some(10.0));
        assert!(
            working
                .warnings
                .iter()
                .any(|item| item.contains("IPOPT")),
            "IPOPT point must be labelled on the published state"
        );
    }

    #[test]
    fn ipopt_bound_violation_with_scenario_uses_ipopt_pressures() {
        use crate::gaslib::ScenarioDemands;
        use crate::graph::{ConnectionKind, EquipmentSpec, GasNetwork, Node, Pipe};

        let mut net = GasNetwork::new();
        net.add_node(Node {
            id: "S".into(),
            x: 0.0,
            y: 0.0,
            lon: None,
            lat: None,
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: Some(70.0),
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_node(Node {
            id: "T".into(),
            x: 1.0,
            y: 0.0,
            lon: None,
            lat: None,
            height_m: 0.0,
            pressure_lower_bar: None,
            pressure_upper_bar: None,
            pressure_fixed_bar: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
        });
        net.add_pipe(Pipe {
            id: "P".into(),
            from: "S".into(),
            to: "T".into(),
            kind: ConnectionKind::Pipe,
            is_open: true,
            length_km: 5.0,
            diameter_mm: 500.0,
            roughness_mm: 0.05,
            compressor_ratio_max: None,
            flow_min_m3s: None,
            flow_max_m3s: None,
            equipment: EquipmentSpec::default(),
        });
        let scenario = ScenarioDemands {
            scenario_id: None,
            demands: HashMap::from([("T".to_string(), -3.0)]),
            pressure_slack: None,
            balance_hubs: Vec::new(),
            junction_anchors: Vec::new(),
            boundary_spine_anchors: Vec::new(),
            mass_balance_anchors: Vec::new(),
            zero_flow_boundary_anchors: Vec::new(),
            contract_flow_relaxed: Vec::new(),
            contract_pressure_anchors: Vec::new(),
            entry_ids: Vec::new(),
            pressure_envelopes: vec![crate::gaslib::ScenarioPressureEnvelope {
                node_id: "T".to_string(),
                lower_bar: Some(80.0),
                upper_bar: Some(120.0),
            }],
        };
        let newton_result = SolverResult::from_core(
            HashMap::from([("S".to_string(), 70.0), ("T".to_string(), 75.0)]),
            HashMap::new(),
            5,
            1.0,
            false,
        );
        let ipopt_pressures = HashMap::from([
            ("S".to_string(), 70.0),
            ("T".to_string(), 50.0),
        ]);
        let (verdict, working) = ipopt_bound_violation_verdict(
            &net,
            Some(&scenario),
            &HashMap::from([("T".to_string(), -3.0)]),
            GasComposition::default(),
            ipopt_pressures,
            &newton_result,
            1e-3,
            1e-6,
            17,
        );
        assert_eq!(verdict.solver_signature, NovaSolverSignature::IpoptEscalation);
        assert!(!verdict.feasible);
        assert!(verdict.deficit_sinks.contains(&"T".to_string()));
        assert_eq!(verdict.iterations, 17);
        assert_eq!(working.pressures.get("T").copied(), Some(50.0));
        assert!(
            working.flows.contains_key("P"),
            "IPOPT point must recompute pipe flows, not keep Newton flows"
        );
    }
}
