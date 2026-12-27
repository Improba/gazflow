use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

use gazflow_core::{
    elements::{
        active::ActiveMode,
        check_valve::CheckValveMode,
        regulator::RegulatorMode,
        station::law::{StationMode, StationReport},
    },
    network::{Bounds, Element, Network},
    result::{Fingerprint, ModelStamp, SolveStatus},
    steady::SteadyResult,
    transient::{TransientState, UnresolvedEventInterval, balance::CoverageStatus},
    units::{MassFlow, Pressure},
};
use serde::Serialize;

use super::{Request, nonnegative};
use crate::{
    PreparedTransient, Result, TransientInput, fingerprint,
    planning::{
        Margin,
        replay::{bound_margin, observe_margin},
    },
};

/// One cold run. A reason is present for every failed check, including a stock miss.
#[derive(Default, Debug, Serialize)]
pub struct Trial {
    pub values: Vec<f64>,
    pub stamp: Option<ModelStamp>,
    pub reason: Option<String>,
    /// Complete, within operating limits, with the required prefix and mass balances.
    /// Terminal inventory is checked separately.
    pub admissible: bool,
    pub accepted_steps: usize,
    pub max_step_s: f64,
    pub max_step_after_freeze_s: f64,
    pub last_accepted_time_s: Option<f64>,
    pub frozen_prefix_steps: usize,
    pub frozen_prefix_sha256: Option<Fingerprint>,
    pub trajectory_sha256: Option<Fingerprint>,
    pub opening_stock_kg: Option<f64>,
    pub target_stock_kg: Option<f64>,
    pub terminal_stock_kg: Option<f64>,
    pub stock_change_kg: Option<f64>,
    pub stock_error_kg: Option<f64>,
    pub max_balance_error_kg: f64,
    pub pressure_margin_pa: Option<Margin>,
    pub flow_margin_kg_s: Option<Margin>,
    pub power_margin_w: Option<Margin>,
    pub fuel_margin_kg_s: Option<Margin>,
    pub unresolved_events: Vec<UnresolvedEventInterval>,
}

impl Trial {
    pub(super) fn reject(&mut self, reason: impl Into<String>) {
        if self.admissible {
            self.reason = None;
        }
        self.admissible = false;
        self.reason.get_or_insert_with(|| reason.into());
    }

    fn supplied(&mut self, network: &Network, state: &TransientState) {
        // Only pipe profiles are known in a supplied start. Recover nodal injection
        // where every port is metered, fail closed for unavailable operating limits.
        let mut rates: BTreeMap<_, _> = network
            .nodes
            .iter()
            .filter(|node| !node.mass_flow_bounds_kg_s.is_empty())
            .map(|node| (&node.id, 0.0))
            .collect();
        for element in &network.elements {
            let link = element.link();
            if let Some(points) = state.pipes.get(&link.id).filter(|points| points.len() >= 2) {
                if let Some(rate) = rates.get_mut(&link.from) {
                    *rate += points[0].mass_flow_kg_s;
                }
                if let Some(rate) = rates.get_mut(&link.to) {
                    *rate -= points.last().unwrap().mass_flow_kg_s;
                }
            } else if rates.contains_key(&link.from)
                || rates.contains_key(&link.to)
                || !link.mass_flow_bounds_kg_s.is_empty()
                || matches!(
                    element,
                    Element::CompressorStation { .. } | Element::Regulator { .. }
                )
            {
                self.reject(format!(
                    "état initial incomplet pour {}, départ stationnaire requis",
                    link.id
                ));
            }
        }
        for node in &network.nodes {
            if let Some(rate) = rates.get(&node.id) {
                self.flow(&node.id, 0.0, &node.mass_flow_bounds_kg_s, *rate);
            }
        }
    }

    fn flow(&mut self, id: &str, time: f64, bounds: &Bounds<MassFlow>, flow: f64) {
        let margin = bound_margin(bounds, flow, MassFlow::kg_per_second);
        observe_margin(&mut self.flow_margin_kg_s, id, time, margin);
        if !flow.is_finite() || margin < 0.0 {
            self.reject(format!("débit hors limites pour {id} à {time} s"));
        }
    }

    fn pressure(&mut self, id: &str, time: f64, margin: f64) {
        observe_margin(&mut self.pressure_margin_pa, id, time, margin);
        if margin.is_nan() || margin < 0.0 {
            self.reject(format!("pression hors limites pour {id} à {time} s"));
        }
    }

    fn station(&mut self, request: &Request, id: &str, time: f64, station: &StationReport) {
        if station.mode == StationMode::OutsideEnvelope || !station.violated_limits.is_empty() {
            self.reject(format!("enveloppe dépassée pour {id} à {time} s"));
        }
        let Some(limit) = request.station_limits.get(id) else {
            return;
        };
        let active = matches!(
            station.mode,
            StationMode::Compression | StationMode::Recycling
        );
        let power = station.simplified_point.map_or_else(
            || station.drives.iter().map(|d| d.shaft_power_w).sum::<f64>(),
            |point| point.shaft_power_w,
        );
        let margin = limit.maximum_power_w - power;
        observe_margin(&mut self.power_margin_w, id, time, margin);
        if !nonnegative(power)
            || margin < 0.0
            || (active && station.simplified_point.is_none() && station.drives.is_empty())
        {
            self.reject(format!(
                "puissance absente ou excessive pour {id} à {time} s"
            ));
        }
        if let Some(maximum) = limit.maximum_fuel_kg_s {
            if active && station.drives.is_empty() {
                self.reject(format!("combustible non modélisé pour {id} à {time} s"));
                return;
            }
            let margin = maximum - station.fuel_kg_s;
            observe_margin(&mut self.fuel_margin_kg_s, id, time, margin);
            if !nonnegative(station.fuel_kg_s) || margin < 0.0 {
                self.reject(format!("combustible hors limites pour {id} à {time} s"));
            }
        }
    }

    fn inspect(
        &mut self,
        network: &Network,
        request: &Request,
        time: f64,
        state: &TransientState,
        hydraulics: Option<&SteadyResult>,
    ) {
        for node in &network.nodes {
            let id = &node.id;
            let p = state.pressure_pa_abs.get(id).copied().unwrap_or(f64::NAN);
            let margin = bound_margin(&node.pressure_bounds_pa_abs, p, Pressure::pascals);
            self.pressure(id, time, margin);
            if !p.is_finite() || p <= 0.0 {
                self.reject(format!("pression hors limites pour {id} à {time} s"));
            }
            if let Some(h) = hydraulics {
                self.flow(
                    id,
                    time,
                    &node.mass_flow_bounds_kg_s,
                    h.net_injection_kg_s.get(id).copied().unwrap_or(f64::NAN),
                );
            }
        }
        for element in &network.elements {
            let link = element.link();
            let id = &link.id;
            if let Element::Pipe {
                pressure_max_pa_abs,
                ..
            } = element
            {
                if let Some(points) = state.pipes.get(id).filter(|points| points.len() >= 2) {
                    for point in points {
                        self.flow(id, time, &link.mass_flow_bounds_kg_s, point.mass_flow_kg_s);
                        let p = point.pressure_pa_abs;
                        if !p.is_finite() || p <= 0.0 {
                            self.reject(format!("pression invalide dans {id} à {time} s"));
                        }
                        if let Some(cap) = pressure_max_pa_abs {
                            self.pressure(id, time, cap.pascals() - p);
                        }
                    }
                } else {
                    self.reject(format!("profil absent pour {id} à {time} s"));
                }
            } else if let Element::Valve {
                max_differential_pa: Some(cap),
                ..
            } = element
            {
                let port =
                    |node: &str| state.pressure_pa_abs.get(node).copied().unwrap_or(f64::NAN);
                self.pressure(id, time, cap - (port(&link.from) - port(&link.to)).abs());
            }
            if let Some(h) = hydraulics {
                self.flow(
                    id,
                    time,
                    &link.mass_flow_bounds_kg_s,
                    h.mass_flow_kg_s.get(id).copied().unwrap_or(f64::NAN),
                );
                if matches!(element, Element::CompressorStation { .. }) {
                    if let Some(station) = h.compressor_stations.get(id) {
                        self.station(request, id, time, station);
                    } else {
                        self.reject(format!("état de station absent pour {id} à {time} s"));
                    }
                }
                if matches!(
                    h.element_modes.get(id),
                    Some(
                        ActiveMode::Regulator(
                            RegulatorMode::OutsideTechnicalLimits | RegulatorMode::OutOfLaw
                        ) | ActiveMode::CheckValve(CheckValveMode::OutOfLaw)
                    )
                ) {
                    self.reject(format!(
                        "limite technique ou loi non vérifiée pour {id} à {time} s"
                    ));
                }
            }
        }
    }
}

/// Replay an immutable programme without any optimizer state or adaptively changing controls.
/// Use a separately prepared input with a finer time-step ceiling to test transfer across grids.
pub fn check(network: Arc<Network>, program: &TransientInput, request: &Request) -> Result<Trial> {
    run(
        network,
        program,
        request,
        #[cfg(feature = "c12-prefix")]
        None,
    )
}

pub(super) fn run(
    network: Arc<Network>,
    program: &TransientInput,
    request: &Request,
    #[cfg(feature = "c12-prefix")] prefix: Option<
        &std::sync::Mutex<gazflow_core::transient::prefix::C12Prefix>,
    >,
) -> Result<Trial> {
    request.validate(&network)?;
    let mut study = program.clone();
    let values = request.edit(&mut study, None)?;
    study.all_steps();
    let prepared = PreparedTransient::prepare(network.clone(), study)?;
    let trial = RefCell::new(Trial {
        values,
        stamp: Some(prepared.stamp().clone()),
        ..Trial::default()
    });
    let mut observation = Ok(());
    let mut frozen_end = 0.0;
    let mut stock = None;
    let mut integral = 0.0;
    let mut rounding = 0.0;
    let execution = prepared.run_inspected(
        false,
        #[cfg(feature = "c12-prefix")]
        prefix,
        |state, hydraulics| {
            let mut t = trial.borrow_mut();
            if hydraulics.is_none() {
                t.supplied(&network, state);
            }
            t.inspect(&network, request, 0.0, state, hydraulics);
            t.opening_stock_kg = state.linepack_kg(&network);
            t.target_stock_kg = request.target_stock_kg.or(t.opening_stock_kg);
            if !t.opening_stock_kg.is_some_and(|s| s > 0.0) {
                t.reject("stock initial indisponible ou nul");
            }
            t.trajectory_sha256 = Some(fingerprint(&(state, hydraulics))?);
            t.frozen_prefix_sha256 = t.trajectory_sha256.clone();
            Ok(())
        },
        |sample, _, _, diagnostics, balance| {
            let mut t = trial.borrow_mut();
            let time = sample.time_s;
            let v = &sample.values;
            let dt = time - t.last_accepted_time_s.unwrap_or(0.0);
            t.max_step_s = t.max_step_s.max(dt);
            if time > request.frozen_until_s {
                t.max_step_after_freeze_s = t.max_step_after_freeze_s.max(dt);
            }
            t.last_accepted_time_s = Some(time);
            t.accepted_steps += 1;
            t.inspect(&network, request, time, &v.state, Some(&v.hydraulics));
            stock = Some(v.linepack_kg);
            // Recompute the signed cumulative discrepancy from the stock and boundary integral.
            let increment = v.net_boundary_mass_kg - rounding;
            let total = integral + increment;
            rounding = (total - integral) - increment;
            integral = total;
            let change = v.linepack_kg - t.opening_stock_kg.unwrap_or(f64::NAN);
            for error in [
                change - integral,
                v.linepack_balance_error_kg,
                v.state.cumulative_balance_error_kg,
            ] {
                if !error.is_finite() || error.abs() > request.balance_tolerance_kg {
                    t.reject(format!("défaut de bilan à {time} s"));
                }
                t.max_balance_error_kg = t.max_balance_error_kg.max(error.abs());
            }
            if !sample.detailed || balance.residual.coverage.status() != CoverageStatus::Complete {
                t.reject(format!("observation incomplète à {time} s"));
            }
            observation =
                fingerprint(&(&t.trajectory_sha256, sample, diagnostics, balance)).map(|digest| {
                    t.trajectory_sha256 = Some(digest);
                    if time <= request.frozen_until_s {
                        frozen_end = time;
                        t.frozen_prefix_steps += 1;
                        t.frozen_prefix_sha256 = t.trajectory_sha256.clone();
                    }
                });
            observation.is_ok()
        },
    )?;
    observation?;
    let execution = execution.expect("only an observation error cancels inspection");
    let mut t = trial.into_inner();
    if execution.status != SolveStatus::Converged
        || !execution
            .summary
            .as_ref()
            .is_some_and(|s| s.reached_requested_end() && s.accepted_steps == t.accepted_steps)
    {
        t.reject(
            execution
                .reason
                .unwrap_or_else(|| "intégration incomplète".into()),
        );
        return Ok(t);
    }
    t.terminal_stock_kg = stock;
    t.stock_change_kg = stock
        .zip(t.opening_stock_kg)
        .map(|(end, start)| end - start);
    t.stock_error_kg = stock
        .zip(t.target_stock_kg)
        .map(|(end, target)| end - target);
    if frozen_end != request.frozen_until_s {
        t.reject("fin du préfixe absente de la grille acceptée");
    }
    if let Some(monitoring) = execution.conditional_monitoring {
        t.unresolved_events = monitoring.unresolved_intervals;
        if !t.unresolved_events.is_empty() {
            t.reject("événement conditionnel non résolu");
        }
    }
    if !t.stock_error_kg.is_some_and(f64::is_finite) {
        t.reject("écart de stock indisponible");
    }
    t.admissible = t.reason.is_none();
    if t.admissible && t.stock_error_kg.unwrap().abs() >= request.stock_tolerance_kg {
        t.reason = Some("stock final hors cible".into());
    }
    Ok(t)
}
