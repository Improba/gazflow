//! Transient state built from a stationary solution, and the proof of its initial equilibrium.

use super::*;

/// Residuals of the initial state with the physical time derivatives set to zero.
#[derive(Clone, Debug, Serialize)]
pub struct InitialEquilibrium {
    pub is_equilibrium: bool,
    pub report: ConvergenceReport,
    pub max_relative_pressure_mismatch: f64,
    pub max_relative_density_mismatch: f64,
    pub inverse_cfl: Option<InverseCourantFloor>,
}

/// A short-lived observation only. The scale is the one used to encode the
/// checked initial seed. Accepted stages already carry dimensional rates.
pub(in crate::transient) type InitialStations = (BTreeMap<String, StationReport>, f64);

#[derive(Clone, Copy)]
pub(in crate::transient) struct ExitOrigin<'a> {
    pub state: &'a TransientState,
    reports: Option<(&'a BTreeMap<String, StationReport>, f64)>,
}

impl<'a> ExitOrigin<'a> {
    pub fn initial(state: &'a TransientState, proof: Option<&'a InitialStations>) -> Self {
        Self { state, reports: proof.map(|(reports, scale)| (reports, *scale)) }
    }

    pub fn accepted(step: &'a TransientResult) -> Self {
        Self { state: &step.state, reports: Some((&step.hydraulics.compressor_stations, 1.0)) }
    }

    pub(super) fn bypass_rate(self, id: &str) -> Option<f64> {
        let (reports, scale) = self.reports?;
        let report = reports.get(id)?;
        let q = *self.state.element_inlet_flow_kg_s.get(id)?;
        // Compare in exactly the same SI round trip as transient_seed and
        // results_detailed. Never synthesize a missing device flow from demand.
        let mode = (StationMode::Bypass, StationEquation::BypassPressure);
        (q.is_finite()
            && self.state.modes.as_ref()?.stations.get(id) == Some(&mode)
            && !self.state.logic_stopped_stations.contains(id)
            && (report.mode, report.active_equation) == mode
            && report.m_in_kg_s == (q / scale) * scale
            && report.m_out_kg_s == report.m_in_kg_s
            && report.fuel_kg_s == 0.0)
            .then_some(q)
    }
}

pub(in crate::transient) fn initial_equilibrium(
    network: &Network,
    schedule: &crate::transient::BoundarySchedule,
    config: &TransientConfig<'_>,
    state: &TransientState,
    base: &TransportBoundary,
    stamp: &ModelStamp,
) -> Result<(InitialEquilibrium, Option<InitialStations>, bool), SolveError> {
    let report_error = |reason| ill_posed(stamp, reason, vec![]);
    validate_config(config, stamp, false)?;
    // At fixed normal volume the new recipe can change the prescribed mass
    // flow. Use the same gas at 0+ as the first stage, on every replay.
    let change = schedule.initial_transport_change(base);
    let right = change.as_ref().unwrap_or(base);
    let conditions = &schedule.knots()[0].conditions;
    let nodes = state.quality.as_ref().map(|quality| quality.transport.nodes());
    let conditions = resolve_normal_volumes(config, conditions, nodes, &right.recipes)
        .map_err(report_error)?;
    let conditions = conditions.as_ref();
    let quality = quality::field(network, &config.hydraulic, state, None, false).map_err(report_error)?;
    let topology = structure::build_transient(network, conditions, false)
        .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
    let system = System::prepare_transient(
        network,
        &topology,
        config,
        stamp.model_options(),
        conditions,
        state,
        quality.as_ref(),
        None,
    )
    .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
    let (mut seed, old) = system.transient_seed(state).map_err(report_error)?;
    let compatible_stations = system
        .restore_equilibrium_stations(&mut seed, state, conditions)
        .map_err(report_error)?;
    let forcing: Vec<_> = old.iter().map(|h| h.equilibrium_forcing()).collect();
    let mut evaluation = system.evaluation();
    system
        .assemble_with_modes(
            &seed,
            TimeTerm::Implicit { forcing: &forcing },
            None,
            false,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &structure::FloatingState::default(),
            },
            &mut evaluation,
        )
        .map_err(report_error)?;
    let report = system.report(&evaluation, 0, 0.0);
    let (pressure, density) = system
        .transient_history_mismatch(&seed, state)
        .map_err(report_error)?;
    // The first step anchors the selected storage law at this state: its sound speed sets the floor.
    let floor_history = match state
        .anchored_storage(pipe_storage(config, stamp))
        .map_err(report_error)?
    {
        Some(anchored) => system.transient_seed(&anchored).map_err(report_error)?.1,
        None => old,
    };
    let options = stamp.solver_options();
    let equilibrium = InitialEquilibrium {
        is_equilibrium: compatible_stations
            && report.scaled_residual <= options.relative_tolerance
            && report.relative_mass_imbalance <= options.continuity_tolerance
            && pressure <= options.relative_tolerance
            && density <= options.relative_tolerance,
        report,
        max_relative_pressure_mismatch: pressure,
        max_relative_density_mismatch: density,
        inverse_cfl: system
            .inverse_cfl_floor(&seed, &floor_history)
            .map_err(report_error)?,
    };
    // Re-read the checked seed only when an outlet observation may use a
    // bypass. Failure to establish provenance never affects the physical run.
    let stations = if config.measure_exit_masses && equilibrium.is_equilibrium
        && state.modes.as_ref().is_some_and(|m| m.stations.values().any(|&(mode, _)| mode == StationMode::Bypass))
    {
        system.results_detailed(
            &seed, conditions, &config.hydraulic, stamp.model_options(), options.relative_tolerance, false,
        ).ok().filter(|h| {
            system.station_bypass_circulation(&seed, h, options).is_none()
                && topology.check_solution_parallel_sharing(
                    network, conditions, &h.element_modes, &h.mass_flow_kg_s,
                ).is_ok()
        }).map(|h| (h.compressor_stations, system.flow_ref))
    } else {
        None
    };
    // At a prescribed rate next to a stored pipe, the old pipe fluxes must
    // satisfy the new nodal equation before they may enter a trapezoid.
    // Check each such group independently: opposite changes can sum to zero.
    // A device-only group can instead lack a saved bypass or station flow.
    let flow_jump = equilibrium.report.relative_mass_imbalance > options.continuity_tolerance && {
        let nodes = network.node_index();
        network.elements.iter().any(|element| {
            let Element::Pipe { link, .. } = element else {
                return false;
            };
            [&link.from, &link.to].into_iter().any(|id| {
                let group = topology.node_group[nodes[id.as_str()]];
                system.node_imbalance(&evaluation, group) > options.continuity_tolerance
                    && topology.groups[group].iter().any(|&i| {
                        let node = &network.nodes[i];
                        node.kind != NodeKind::Interior
                            || conditions.mass_injection_kg_s.contains_key(&node.id)
                    })
            })
        })
    };
    Ok((equilibrium, stations, flow_jump || change.is_some()))
}

/// Builds the conservative pipe history from a checked stationary result on the common mesh.
pub fn initial_state(
    network: &Network,
    config: &TransientConfig<'_>,
    solution: &Solution<SteadyResult>,
) -> Result<TransientState, SolveError> {
    let stationary = solution.values();
    let stamp = solution.stamp();
    network
        .validate_fields()
        .map_err(|error| ill_posed(stamp, &error, vec![error.object.clone()]))?;
    let track_parcels = quality::tracks_parcels(&config.hydraulic);
    if stamp.model_options().quality && config.hydraulic.quality.is_none() {
        return Err(ill_posed(
            stamp,
            "a stationary quality result requires transient quality inputs",
            vec![],
        ));
    }
    if stamp.model_options().thermal && config.hydraulic.thermal.is_none() {
        return Err(ill_posed(
            stamp,
            "a stationary thermal result requires transient thermal inputs",
            vec![],
        ));
    }
    let stationary_global = stationary
        .quality
        .as_ref()
        .is_some_and(|quality| quality.global_gas.is_some());
    if stationary_global != config.hydraulic.source_gas.is_some() {
        return Err(ill_posed(
            stamp,
            "a gas described by global properties requires SteadyConfig::with_source_gas in the transient configuration, and only then",
            vec![],
        ));
    }
    validate_config(config, stamp, true)?;
    if let Some(thermal) = config.hydraulic.thermal {
        thermal
            .check(network)
            .map_err(|why| ill_posed(stamp, why, vec![]))?;
    }
    let mut gas = IsothermalGas::new(
        config.hydraulic.eos,
        config.hydraulic.composition,
        config.hydraulic.temperature,
    );
    if let Some((table, fractions)) = config.hydraulic.table {
        gas = gas
            .with_table(table, fractions)
            .map_err(|error| ill_posed(stamp, error, vec![]))?;
    }
    let elevations: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|node| (&node.id, node.elevation_m))
        .collect();
    let mut pipes = BTreeMap::new();
    let mut pipe_cell_density_kg_m3 = BTreeMap::new();
    for element in &network.elements {
        let Element::Pipe { link, length_m, .. } = element else {
            continue;
        };
        let report_error = |error| ill_posed(stamp, error, vec![link.id.clone()]);
        let mesh = PipeMesh::for_pipe(
            length_m.metres(),
            elevations[&link.to] - elevations[&link.from],
            &config.hydraulic,
            &link.id,
        )
        .map_err(|error| ill_posed(stamp, error, vec![link.id.clone()]))?;
        let missing = || report_error("missing stationary pipe state");
        let density_error = |error| ill_posed(stamp, error, vec![link.id.clone()]);
        let from = *stationary
            .pressure_pa_abs
            .get(&link.from)
            .ok_or_else(missing)?;
        let to = *stationary
            .pressure_pa_abs
            .get(&link.to)
            .ok_or_else(missing)?;
        let inside = stationary
            .pipe_internal_pressure_pa_abs
            .get(&link.id)
            .ok_or_else(missing)?;
        let flow = *stationary
            .mass_flow_kg_s
            .get(&link.id)
            .ok_or_else(missing)?;
        if inside.len() + 2 != mesh.point_count() {
            return Err(report_error("stationary and transient pipe meshes differ"));
        }
        let pressures: Vec<_> = std::iter::once(from)
            .chain(inside.iter().copied())
            .chain(std::iter::once(to))
            .collect();
        let point = |pressure_pa_abs, density_kg_m3| PipePointState {
            pressure_pa_abs,
            density_kg_m3,
            mass_flow_kg_s: flow,
        };
        let points = if track_parcels {
            let mixture = quality::stationary_pipe_mixture(&config.hydraulic, stationary, &link.id)
                .map_err(|why| ill_posed(stamp, why, vec![link.id.clone()]))?;
            let mut sides = Vec::with_capacity(mesh.cell_count());
            let mut points = Vec::with_capacity(mesh.point_count());
            for (index, pair) in pressures.windows(2).enumerate() {
                let t = quality::stationary_cell_temperature(
                    &config.hydraulic,
                    stationary,
                    &link.id,
                    index,
                );
                let local = quality::initial_pipe_gas(&config.hydraulic, &mixture, t)
                    .map_err(|why| ill_posed(stamp, why, vec![link.id.clone()]))?;
                let [left, right] = [pair[0], pair[1]];
                let [rho_left, rho_right] = [left, right].map(|p| local.density_only(p));
                let rho_left = rho_left.map_err(density_error)?;
                let rho_right = rho_right.map_err(density_error)?;
                if points.is_empty() {
                    points.push(point(left, rho_left));
                }
                points.push(point(right, rho_right));
                sides.push([rho_left, rho_right]);
            }
            pipe_cell_density_kg_m3.insert(link.id.clone(), sides);
            points
        } else {
            pressures
                .into_iter()
                .map(|p| {
                    gas.density_only(p)
                        .map(|rho| point(p, rho))
                        .map_err(density_error)
                })
                .collect::<Result<Vec<_>, SolveError>>()?
        };
        pipes.insert(link.id.clone(), points);
    }
    let mut state = TransientState {
        pressure_pa_abs: stationary.pressure_pa_abs.clone(),
        pipes,
        element_inlet_flow_kg_s: stationary.mass_flow_kg_s.clone(),
        stationary_station_values: stationary
            .compressor_stations
            .iter()
            .filter_map(|(id, station)| Some((id.clone(), station.equilibrium_seed.clone()?)))
            .collect(),
        modes: Some(ModeSnapshot::from_hydraulics(stationary)),
        logic_stopped_stations: stationary
            .compressor_stations
            .iter()
            .filter(|(_, station)| station.active_equation == StationEquation::BelowSuction)
            .map(|(id, _)| id.clone())
            .collect(),
        cumulative_boundary_mass_kg: 0.0,
        cumulative_balance_error_kg: 0.0,
        pipe_cell_density_kg_m3,
        pipe_mass_defect_kg: BTreeMap::new(),
        pipe_isentropic_reference_pa_abs: BTreeMap::new(),
        pipe_cell_temperature_offset_k: BTreeMap::new(),
        quality: None,
    };
    if track_parcels {
        state.quality = Some(
            quality::initialize(
                network,
                &config.hydraulic,
                &state,
                stationary,
                stamp.solver_options(),
            )
            .map_err(|why| ill_posed(stamp, why, vec![]))?,
        );
    }
    Ok(state)
}
