//! Stationary optimization blocks. Each nonlinear contribution is evaluated by the
//! simulation element law, with its discrete mode selected before optimization.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use crate::{
    assembly::structure,
    elements::{Constraint, station::law::StationPorts},
    gas::{eos::EosSpecification, table::TemperatureGrid},
    network::{
        Bounds, NodeKind, RegulationControl, StationControl, StationSetpoint,
        regulation::ServiceControl,
    },
    nova::{
        nlp::{
            Candidate, NlpError, NlpOptions, Objective, PhaseOnePoint, PhaseOneReport,
            SearchResult, Violation, ipopt, sparse,
        },
        verify::{FuelAllowance, Nomination, Tolerance},
    },
    result::ModelStamp,
    steady::{self, WarmStart},
    units::{MassFlow, Pressure},
};

use super::*;

mod problem;

use problem::*;

// A numerical power scale of 100 kJ/kg times the network flow reference.
const POWER_PER_FLOW_SCALE_J_KG: f64 = 100_000.0;

const FREE: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];
const NONNEGATIVE: [f64; 2] = [0.0, f64::INFINITY];

enum RowType {
    Equality,
    Nonnegative(Option<String>),
    ComplementarityProduct,
}

/// Each cell gives mechanics, port conservation and the station objective in one AD block.
struct Mechanics<R> {
    rows: Vec<(RowType, R)>,
    discharge: R,
    fuel: R,
    power: R,
}

fn constraint_rows<R: Real>(
    constraints: impl IntoIterator<Item = Constraint<R>>,
) -> Vec<(RowType, R)> {
    let mut rows = Vec::new();
    for constraint in constraints {
        match constraint {
            Constraint::Equality(value) => rows.push((RowType::Equality, value)),
            Constraint::NonNegative(value) => rows.push((RowType::Nonnegative(None), value)),
            Constraint::Complementarity { left, right } => rows.extend([
                (RowType::Nonnegative(None), left),
                (RowType::Nonnegative(None), right),
                (RowType::ComplementarityProduct, left * right),
            ]),
        }
    }
    rows
}

impl System<'_> {
    fn optimize_cell<R: Real>(
        &self,
        index: usize,
        local: &[R],
        defaults: &SimulationConditions,
    ) -> Result<Mechanics<R>, NlpError> {
        let cell = &self.cells[index];
        let id = &self.network.elements[cell.element].link().id;
        let [a, b, q] = [local[0], local[1], local[2]];
        let pressure_scale = R::from_f64(self.pressure_ref);
        let flow_scale = R::from_f64(self.flow_ref);
        let y = [a * pressure_scale, b * pressure_scale, q * flow_scale];
        let zero = R::from_f64(0.);
        let error =
            |message: &dyn std::fmt::Display| NlpError::Assembly(format!("{id}: {message}"));
        let mut discharge = q;
        let mut fuel = zero;
        let mut power = zero;
        let rows = match &cell.law {
            Law::Station(station) => match defaults.stations.get(id) {
                Some(StationControl::InService(service)) => {
                    let internals: Vec<_> = station
                        .law
                        .unknowns()
                        .iter()
                        .zip(&local[3..])
                        .map(|(unknown, &value)| value * R::from_f64(unknown.scale))
                        .collect();
                    let point = station
                        .law
                        .compression_domain(
                            StationPorts {
                                p_in_pa_abs: y[0],
                                p_out_pa_abs: y[1],
                                m_in_kg_s: y[2],
                            },
                            &internals,
                            &self.gas,
                        )
                        .map_err(|why| error(&why))?;
                    discharge = point.balance.m_out_kg_s / flow_scale;
                    fuel = point.balance.fuel_kg_s / flow_scale;
                    power = point.mechanical_power_w
                        / R::from_f64(POWER_PER_FLOW_SCALE_J_KG * self.flow_ref);
                    let mut rows: Vec<_> = point
                        .equations
                        .into_iter()
                        .map(|value| (RowType::Equality, value))
                        .chain(point.margins.into_iter().map(|(quantity, value)| {
                            (RowType::Nonnegative(Some(format!("{quantity:?}"))), value)
                        }))
                        .collect();
                    if matches!(
                        service.setpoint,
                        StationSetpoint::OutletPressurePaAbs { .. }
                            | StationSetpoint::PressureRatio { .. }
                    ) {
                        rows.push((
                            RowType::Nonnegative(Some("forward pressure command".into())),
                            b - a,
                        ));
                    }
                    if let Some((left, right)) = point.recycle {
                        rows.extend(constraint_rows([Constraint::Complementarity {
                            left,
                            right,
                        }]));
                    }
                    rows
                }
                Some(StationControl::ForcedBypass) => {
                    let equality = station.law.bypass_characteristic()
                        == crate::network::StationBypassCharacteristic::GasLibOpenValve;
                    let headroom = b - a;
                    let mut rows = if equality {
                        vec![(RowType::Equality, headroom)]
                    } else {
                        constraint_rows([Constraint::Complementarity {
                            left: q,
                            right: headroom,
                        }])
                    };
                    let [min, max] = station.law.bypass_bounds_kg_s();
                    for (bound, signed, label) in [
                        (min, q, "minimum bypass flow"),
                        (max, -q, "maximum bypass flow"),
                    ] {
                        if let Some(value) = bound {
                            let s = if label.starts_with("minimum") {
                                1.0
                            } else {
                                -1.0
                            };
                            rows.push((
                                RowType::Nonnegative(Some(label.into())),
                                signed - R::from_f64(s * value / self.flow_ref),
                            ));
                        }
                    }
                    rows
                }
                _ => {
                    return Err(NlpError::Input(format!(
                        "missing active station command for {id}"
                    )));
                }
            },
            Law::Active(ActiveDevice::Check(valve)) => {
                constraint_rows(valve.constraints(&y).map_err(|why| error(&why))?)
            }
            Law::Active(ActiveDevice::Regulator { law, terminal_drag }) => {
                let domain = law
                    .adjustable_domain(
                        &y,
                        terminal_loss(&y, &self.gas, *terminal_drag).map_err(|why| error(&why))?,
                    )
                    .map_err(|why| error(&why))?;
                let mut rows = constraint_rows(domain.physics);
                rows.extend(
                    domain
                        .limits
                        .into_iter()
                        .map(|(label, value)| (RowType::Nonnegative(Some(label.into())), value)),
                );
                rows
            }
            // A fixed loss goes through the default branch: the simulation's regularized law
            // ξ·ṁ/√(ṁ²+ε²), with the same function and ε, so replay and NLP cannot diverge.
            _ => vec![(
                RowType::Equality,
                self.residual(cell, [a, b, q], NcpMethod::Min, R::DERIVATIVE_ORDER > 0)
                    .map_err(NlpError::Assembly)?,
            )],
        };
        Ok(Mechanics {
            rows,
            discharge,
            fuel,
            power,
        })
    }
}


impl Projection {
    /// Retained regulators in parallel between the same two pressure zones, without droop and
    /// without a flow setpoint from the user, would all receive the same outlet setpoint: the
    /// replay refuses such a command as an indeterminate flow sharing. The first of each group
    /// (by identifier) keeps the pressure setpoint; the identifiers returned here are the
    /// others, which take a flow setpoint instead.
    fn flow_sharing_regulators(
        &self,
        system: &System<'_>,
        commands: &SimulationConditions,
    ) -> BTreeSet<String> {
        let nodes: BTreeMap<_, _> = system
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let mut groups = BTreeMap::<(usize, usize), Vec<&str>>::new();
        for (i, element) in system.network.elements.iter().enumerate() {
            if !matches!(element, Element::Regulator { .. }) || !self.retained.contains_key(&i) {
                continue;
            }
            let link = element.link();
            let free = match commands.regulation.get(&link.id) {
                Some(RegulationControl::InService(service)) => {
                    service.flow_setpoint_kg_s.is_none() && service.droop_pa_per_kg_s == 0.0
                }
                _ => true,
            };
            if free {
                groups
                    .entry((
                        system.structure.node_group[nodes[link.from.as_str()]],
                        system.structure.node_group[nodes[link.to.as_str()]],
                    ))
                    .or_default()
                    .push(&link.id);
            }
        }
        groups
            .into_values()
            .flat_map(|mut ids| {
                ids.sort_unstable();
                ids.into_iter().skip(1).map(str::to_owned).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Keep the common pressure command of one group between each pair of pressure zones.
    /// Other commands would otherwise become incompatible with it after the NLP moves the pressures.
    fn flow_sharing_stations(
        &self,
        system: &System<'_>,
        commands: &SimulationConditions,
    ) -> BTreeSet<String> {
        let nodes: BTreeMap<_, _> = system
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (i, element) in system.network.elements.iter().enumerate() {
            if !matches!(element, Element::CompressorStation { .. })
                || !self.retained.contains_key(&i)
            {
                continue;
            }
            let link = element.link();
            if let Some(StationControl::InService(service)) = commands.stations.get(&link.id)
                && let Some(setpoint) = service.setpoint.pressure_group()
            {
                groups
                    .entry((
                        system.structure.node_group[nodes[link.from.as_str()]],
                        system.structure.node_group[nodes[link.to.as_str()]],
                    ))
                    .or_default()
                    .push((link.id.as_str(), setpoint));
            }
        }
        groups
            .into_values()
            .flat_map(|mut members| {
                members.sort_unstable();
                let leader = members[0].1;
                members
                    .into_iter()
                    .filter(move |(_, setpoint)| *setpoint != leader)
                    .map(|(id, _)| id.to_owned())
            })
            .collect()
    }

    fn candidate(
        &self,
        system: &System<'_>,
        defaults: &SimulationConditions,
        nomination: &Nomination,
        x: &[f64],
    ) -> Result<(SimulationConditions, WarmStart), NlpError> {
        let as_pressure = |value| {
            Pressure::from_pascals(value).map_err(|why| NlpError::Assembly(why.to_string()))
        };
        let as_rate = |value| {
            MassFlow::from_kg_per_second(value).map_err(|why| NlpError::Assembly(why.to_string()))
        };
        let p = |i| system.pressure(i, x) * system.pressure_ref;
        let mut state = WarmStart::default();
        for (i, node) in system.network.nodes.iter().enumerate() {
            state
                .pressure_pa_abs
                .insert(node.id.clone(), p(system.structure.node_group[i]));
        }
        let mut commands = defaults.clone();
        commands.pressure_pa_abs.clear();
        commands.mass_injection_kg_s.clear();
        let anchor = &nomination.anchor_id;
        commands
            .pressure_pa_abs
            .insert(anchor.clone(), as_pressure(state.pressure_pa_abs[anchor])?);
        for (id, &column) in &self.rates {
            if id != anchor {
                commands
                    .mass_injection_kg_s
                    .insert(id.clone(), as_rate(x[column] * system.flow_ref)?);
            }
        }
        let flow_sharing = self.flow_sharing_regulators(system, &commands);
        let sharing_stations = self.flow_sharing_stations(system, &commands);
        for (i, element) in system.network.elements.iter().enumerate() {
            let link = element.link();
            let id = &link.id;
            let retained = self.retained.get(&i);
            let value = retained
                .map(|r| x[system.pressure_count + r.start] * system.flow_ref)
                .or_else(|| self.contracted.get(&i).map(|&j| x[j] * system.flow_ref))
                .unwrap_or(0.0);
            state.mass_flow_kg_s.insert(id.clone(), value);
            if let Some(r) = retained {
                if r.len() > 1 {
                    let internal = system.cells[r.start..r.end - 1]
                        .iter()
                        .map(|cell| p(cell.to))
                        .collect();
                    state
                        .pipe_internal_pressure_pa_abs
                        .insert(id.clone(), internal);
                }
                if let Law::Station(station) = &system.cells[r.start].law
                    && let Some(StationControl::InService(service)) = commands.stations.get_mut(id)
                {
                    service.setpoint = match &service.setpoint {
                        // The pressure is held by another station of the parallel group;
                        // this one carries the flow of the point.
                        StationSetpoint::OutletPressurePaAbs { .. }
                        | StationSetpoint::InletPressurePaAbs { .. }
                        | StationSetpoint::PressureRatio { .. }
                            if sharing_stations.contains(id) =>
                        {
                            service.load_sharing = None;
                            StationSetpoint::InletMassFlowKgS {
                                value: as_rate(value.max(0.0))?,
                            }
                        }
                        StationSetpoint::OutletPressurePaAbs { .. } => {
                            StationSetpoint::OutletPressurePaAbs {
                                value: as_pressure(state.pressure_pa_abs[&link.to])?,
                            }
                        }
                        StationSetpoint::InletPressurePaAbs { .. } => {
                            StationSetpoint::InletPressurePaAbs {
                                value: as_pressure(state.pressure_pa_abs[&link.from])?,
                            }
                        }
                        StationSetpoint::InletMassFlowKgS { .. } => {
                            StationSetpoint::InletMassFlowKgS {
                                value: as_rate(value)?,
                            }
                        }
                        StationSetpoint::PressureRatio { .. } => StationSetpoint::PressureRatio {
                            value: (state.pressure_pa_abs[&link.to]
                                / state.pressure_pa_abs[&link.from])
                                .max(1.),
                        },
                        StationSetpoint::SpeedPerS { machine_id, .. } => {
                            let name = format!("machine/{machine_id}/speed");
                            let (j, unknown) = station
                                .law
                                .unknowns()
                                .iter()
                                .enumerate()
                                .find(|(_, u)| u.id == name)
                                .ok_or_else(|| {
                                    NlpError::Assembly(format!(
                                        "missing optimized shaft: {id}/{machine_id}"
                                    ))
                                })?;
                            StationSetpoint::SpeedPerS {
                                machine_id: machine_id.clone(),
                                value: x[station.extra.start + j] * unknown.scale,
                            }
                        }
                    };
                }
                if matches!(element, Element::Regulator { .. }) {
                    let command = match commands.regulation.get(id) {
                        Some(RegulationControl::InService(command)) => *command,
                        _ => ServiceControl::default(),
                    };
                    let at_flow =
                        state.pressure_pa_abs[&link.to] + command.droop_pa_per_kg_s * value;
                    let service = if flow_sharing.contains(id) {
                        // The pressure is held by another regulator of the parallel group;
                        // this one carries the flow of the point.
                        ServiceControl {
                            pressure_setpoint_pa_abs: None,
                            flow_setpoint_kg_s: Some(as_rate(value.max(0.0))?),
                            ..command
                        }
                    } else {
                        ServiceControl {
                            pressure_setpoint_pa_abs: Some(as_pressure(at_flow)?),
                            flow_setpoint_kg_s: None,
                            ..command
                        }
                    };
                    commands
                        .regulation
                        .insert(id.clone(), RegulationControl::InService(service));
                }
            }
        }
        Ok((commands, state))
    }
}

pub(crate) fn validate_nomination(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
) -> Result<f64, NlpError> {
    if !defaults.normal_volume_flow.is_empty() {
        return Err(NlpError::Input(
            "normal-volume boundaries are supported only in stationary quality simulations".into(),
        ));
    }
    let anchor = &nomination.anchor_id;
    if defaults.pressure_pa_abs.len() != 1 || !nomination.boundaries.contains_key(anchor) {
        return Err(NlpError::Input(
            "the default study must have exactly the declared pressure anchor".into(),
        ));
    }
    let reference = defaults.pressure_pa_abs.get(anchor).ok_or_else(|| {
        NlpError::Input("the default study does not contain its declared pressure anchor".into())
    })?;
    for (id, interval) in &nomination.boundaries {
        if !network
            .nodes
            .iter()
            .any(|node| node.id == *id && node.kind != NodeKind::Interior)
            || interval.injection_kg_s.is_empty()
            || matches!(range(&interval.injection_kg_s,MassFlow::kg_per_second),[Some(a),Some(b)] if a>b)
            || matches!(range(&interval.pressure_pa_abs,Pressure::pascals),[Some(a),Some(b)] if a>b)
        {
            return Err(NlpError::Input(format!("invalid nominated boundary {id}")));
        }
    }
    if defaults.mass_injection_kg_s.iter().any(|(id, rate)| {
        (id == anchor || !nomination.boundaries.contains_key(id)) && rate.kg_per_second() != 0.0
    }) {
        return Err(NlpError::Input(
            "a default injection is imposed outside the declared non-anchor nomination".into(),
        ));
    }
    Ok(reference.pascals())
}

fn information(
    slack: &[(String, usize, usize)],
    x: &[f64],
    values: &[f64],
) -> (f64, Vec<Violation>) {
    let mut violations: Vec<_> = slack
        .iter()
        .filter_map(|(label, column, row)| {
            let normalized = (x[*column] - values[*row]).max(0.0);
            (normalized > 0.0).then(|| Violation {
                label: label.clone(),
                normalized,
            })
        })
        .collect();
    let sum = violations.iter().map(|r| r.normalized).sum();
    violations.sort_by(|a, b| {
        b.normalized
            .total_cmp(&a.normalized)
            .then_with(|| a.label.cmp(&b.label))
    });
    (sum, violations)
}

fn perturb(state: &mut [f64], bounds: &[[f64; 2]], seed: &mut u64) {
    for (value, bounds) in state.iter_mut().zip(bounds) {
        *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut word = *seed;
        word = (word ^ (word >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let u = ((word ^ (word >> 31)) >> 11) as f64 / (1_u64 << 53) as f64;
        *value = (*value * (0.9 + 0.2 * u)).clamp(bounds[0], bounds[1]);
    }
}

/// Acceptance of a point on the constraint rows. Every row but the relaxed products is judged
/// against `acceptance` (so a complementarity factor may be negative by at most `acceptance`).
/// A product row `a·b ≤ τ` is judged against its own level τ, the bound it carries, with only
/// the constraint tolerance given to the solver (`product_slack`) as allowance: judging it with
/// `acceptance` would admit `a·b` up to `acceptance`, although τ_target is `acceptance²`.
/// Returns the largest violation (a product counts for its excess over τ beyond the allowance)
/// and whether the point is acceptable.
fn judge_rows(
    values: &[f64],
    bounds: &[[f64; 2]],
    relaxations: &[usize],
    acceptance: f64,
    product_slack: f64,
) -> (f64, bool) {
    let mut residual = 0.0_f64;
    let mut excess = 0.0_f64;
    for (row, (&value, &[lo, hi])) in values.iter().zip(bounds).enumerate() {
        if !value.is_finite() {
            return (f64::INFINITY, false);
        }
        if relaxations.contains(&row) {
            excess = excess.max(value - hi - product_slack);
        } else {
            residual = residual.max(lo - value).max(value - hi);
        }
    }
    let residual = residual.max(excess);
    (residual, residual <= acceptance && excess <= 0.0)
}

/// Relaxation levels `a·b ≤ τ`, solved in order: strictly decreasing, the target last, no level
/// below the target. Without complementarity the single level is the target.
pub(crate) fn relaxation_schedule(target_tau: f64, has_relaxations: bool) -> Vec<f64> {
    let mut schedule = Vec::new();
    if has_relaxations {
        for tau in [1e-3, 1e-5, 1e-7, 1e-9] {
            if tau > target_tau {
                schedule.push(tau)
            }
        }
    }
    schedule.push(target_tau);
    schedule
}

/// Normalized violation the search tolerates on a constraint row. The replay judges machine and
/// regulator envelopes with the solver's relative tolerance (`active_mode`, station margins), so
/// the search never accepts a point looser than that, whatever the declared tolerances say.
pub(crate) fn acceptance_level(
    tolerance: Tolerance,
    flow_ref: f64,
    pressure_ref: f64,
    replay_mode_tolerance: f64,
) -> f64 {
    (tolerance.mass_kg_s / flow_ref)
        .min(tolerance.pressure_pa / pressure_ref)
        .min(tolerance.replay_relative)
        .min(replay_mode_tolerance)
}

pub(crate) fn optimize(
    network: &Network,
    nomination: &Nomination,
    defaults: &SimulationConditions,
    config: &SteadyConfig<'_>,
    stamp: ModelStamp,
    options: &NlpOptions,
    preferred_pressure_nodes: &[&str],
) -> Result<SearchResult, NlpError> {
    use ipopt::Evaluate;
    config
        .validate(stamp.model_options(), stamp.eos_evaluation())
        .map_err(|why| NlpError::Input(why.into()))?;
    let reference = validate_nomination(network, nomination, defaults)?;
    let pressure_domain = variable_domains(config, network, defaults)?;
    let warm = steady::solve(network, defaults, config, None, stamp.clone())
        .ok()
        .map_or_else(WarmStart::default, |solution| {
            WarmStart::from(solution.values())
        });
    let mut structure = structure::build_for_optimization(network, defaults)
        .map_err(|why| NlpError::Assembly(why.to_string()))?;
    // The pressure in the default simulation is an initialization and scale only. All
    // terminal injections, including the nominated anchor, are explicit NLP unknowns.
    structure.fixed_pressure_pa.clear();
    let system = System::prepare_with_pressure_reference(
        network,
        &structure,
        config,
        stamp.model_options(),
        defaults,
        reference,
        None,
    )
    .map_err(|why| NlpError::Assembly(format!("{} ({:?})", why.reason, why.objects)))?;
    let (builder, projection) =
        system.build_optimizer(
            nomination,
            defaults,
            &warm,
            (pressure_domain, preferred_pressure_nodes),
            options.fuel,
            options.tolerance.mass_kg_s,
        )?;
    let Builder {
        bounds,
        constraints,
        start,
        blocks,
        slack,
        relaxations,
    } = builder;
    let (tape, mut definition) =
        sparse::Sparse::prepare(blocks, bounds, constraints).map_err(NlpError::Assembly)?;
    let first_equations = Equations {
        system: &system,
        defaults,
        objective: None,
        pressure_preference: false,
    };
    let first = tape.evaluator(&first_equations);
    let acceptance = acceptance_level(
        options.tolerance,
        system.flow_ref,
        system.pressure_ref,
        stamp.solver_options().relative_tolerance,
    );
    let ipopt_tolerance = (acceptance * 0.1).clamp(1e-12, 1e-8);
    let target_tau = acceptance.powi(2);
    let schedule = relaxation_schedule(target_tau, !relaxations.is_empty());
    let mut values = vec![0.0; definition.constraint_bounds.len()];
    let mut chosen = None;
    let mut report = PhaseOneReport {
        starts_completed: 0,
        solver_status: None,
        normalized_sum: None,
        maximum_constraint_residual: None,
        largest_violations: Vec::new(),
        all_violations: Vec::new(),
        flow_reference_kg_s: system.flow_ref,
        best_point: None,
        diagnostic: None,
    };
    let mut seed = options.seed;
    for attempt in 0..options.starts {
        let mut x = start.clone();
        if attempt != 0 {
            perturb(&mut x, &definition.variable_bounds, &mut seed);
        }
        if first.constraints(&x, &mut values).is_ok() {
            for (_, column, row) in &slack {
                x[*column] = (-values[*row]).max(0.0);
            }
        }
        let mut last_status = None;
        let mut diagnostic = None;
        for &tau in &schedule {
            for &row in &relaxations {
                definition.constraint_bounds[row][1] = tau;
            }
            let step = ipopt::solve(
                &definition,
                &first,
                &mut x,
                options.max_iterations,
                ipopt_tolerance,
            )
            .map_err(NlpError::Ipopt)?;
            last_status = Some(step.status);
            diagnostic = step.last_callback_error;
        }
        report.starts_completed += 1;
        if let Err(why) = first.constraints(&x, &mut values) {
            if report.best_point.is_none() {
                report.solver_status = last_status;
                report.diagnostic = Some(why);
            }
            continue;
        }
        let (sum, violations) = information(&slack, &x, &values);
        let (residual, feasible) = judge_rows(
            &values,
            &definition.constraint_bounds,
            &relaxations,
            acceptance,
            ipopt_tolerance,
        );
        let improves = match (report.maximum_constraint_residual, report.normalized_sum) {
            (Some(old_residual), Some(old_sum)) => match (feasible, old_residual <= acceptance) {
                (true, false) => true,
                (false, true) => false,
                (true, true) => sum < old_sum,
                (false, false) => (residual, sum) < (old_residual, old_sum),
            },
            _ => true,
        };
        if improves {
            report.normalized_sum = Some(sum);
            report.maximum_constraint_residual = Some(residual);
            report.largest_violations = violations.iter().take(8).cloned().collect();
            report.all_violations = violations;
            report.solver_status = last_status;
            report.diagnostic = diagnostic;
            report.best_point = projection
                .candidate(&system, defaults, nomination, &x)
                .ok()
                .map(|(replay_commands, state)| Box::new(PhaseOnePoint {
                    pressure_pa_abs: state.pressure_pa_abs,
                    mass_flow_kg_s: state.mass_flow_kg_s,
                    boundary_injection_kg_s: projection
                        .rates
                        .iter()
                        .map(|(id, &column)| (id.clone(), x[column] * system.flow_ref))
                        .collect(),
                    replay_commands,
                }));
        }
        if sum <= acceptance && feasible {
            chosen = Some(x);
            break;
        }
    }
    let Some(mut x) = chosen else {
        return Ok(SearchResult::NotFound(report));
    };
    let phase_one_point = x.clone();
    for (_, col, _) in &slack {
        definition.variable_bounds[*col] = [0.0, 0.0];
        x[*col] = 0.0;
    }
    let phase_two_equations = Equations {
        system: &system,
        defaults,
        objective: Some(options.objective),
        pressure_preference: !preferred_pressure_nodes.is_empty(),
    };
    let second = tape.evaluator(&phase_two_equations);
    let result = ipopt::solve(
        &definition,
        &second,
        &mut x,
        options.max_iterations,
        ipopt_tolerance,
    )
    .map_err(NlpError::Ipopt)?;
    let objective_scale = match options.objective {
        Objective::ShaftPower => POWER_PER_FLOW_SCALE_J_KG * system.flow_ref,
        Objective::GasFuel => system.flow_ref,
    };
    let phase_two_objective_si = if matches!(result.status, 0 | 1 | 6)
        && second.constraints(&x, &mut values).is_ok()
        && judge_rows(
            &values,
            &definition.constraint_bounds,
            &relaxations,
            acceptance,
            ipopt_tolerance,
        )
        .1
    {
        let objective = if phase_two_equations.pressure_preference {
            let physical_equations = Equations {
                pressure_preference: false,
                ..phase_two_equations
            };
            tape.evaluator(&physical_equations)
                .objective(&x)
                .map_err(NlpError::Assembly)?
        } else {
            result.objective
        };
        Some(objective * objective_scale)
    } else {
        x = phase_one_point;
        None
    };
    let (conditions, state) = projection.candidate(&system, defaults, nomination, &x)?;
    Ok(SearchResult::Candidate(Box::new(Candidate {
        conditions,
        state,
        phase_one: report,
        phase_two_objective_si,
        phase_two_solver_status: result.status,
        phase_two_diagnostic: result.last_callback_error,
        optimization_stamp: stamp,
        interpolant: config.table.map(|(table, _)| table.specification().clone()),
        interpolant_source_fractions: config.table.map(|(_, fractions)| fractions.to_vec()),
    })))
}

#[cfg(test)]
mod tests;
