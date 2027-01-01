//! Validate run inputs before observing or attempting a step.

use super::*;

pub(super) fn initial_boundary(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    duration_s: f64,
    stamp: &ModelStamp,
) -> Result<TransportBoundary, SolveError> {
    if !duration_s.is_finite() || duration_s <= 0.0 {
        return Err(ill_posed(stamp, "invalid series duration in s", vec![]));
    }

    validate_knots(network, schedule, stamp)?;
    let initial_conditions = schedule
        .sample(0.0)
        .map_err(|error| ill_posed(stamp, error, vec![]))?;

    TransientStepper::new(network, config).transport_boundary(&initial_conditions, stamp)
}

pub(super) fn validate_knots(
    network: &Network,
    schedule: &BoundarySchedule,
    stamp: &ModelStamp,
) -> Result<(), SolveError> {
    for knot in schedule.knots() {
        network
            .validate_transient(&knot.conditions)
            .map_err(|error| ill_posed(stamp, &error, vec![error.object.clone()]))?;
    }

    Ok(())
}

impl<'a, 'study> Controller<'a, 'study> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        network: &'a Network,
        schedule: &'a BoundarySchedule,
        config: &'a TransientConfig<'study>,
        initial: &TransientState,
        duration_s: f64,
        stamp: &'a ModelStamp,
        boundary: TransportBoundary,
        thermal_growth: ThermalGrowth,
        diagnostics: &'a mut TransientDiagnostics,
    ) -> Result<Self, SolveError> {
        let options = stamp.solver_options();
        let controls = options.step_control;
        let first_step = config.initial_step_s.unwrap_or(controls.max_seconds);
        if !(first_step >= controls.min_seconds && first_step <= controls.max_seconds) {
            return Err(ill_posed(
                stamp,
                "initial step outside study limits",
                vec![],
            ));
        }
        crate::transient::windows::validate(&config.step_windows, duration_s, controls)
            .map_err(|why| ill_posed(stamp, why, vec![]))?;
        if let Some(policy) = config.post_jump {
            policy
                .validate(controls)
                .map_err(|why| ill_posed(stamp, why, vec![]))?;
        }
        let algebraic_momentum = network
            .elements
            .iter()
            .filter_map(|element| {
                let Element::Pipe { link, length_m, .. } = element else {
                    return None;
                };
                (config
                    .quasi_steady_below_m
                    .is_some_and(|limit| length_m.metres() <= limit)
                    && initial
                        .pipes
                        .get(&link.id)
                        .is_some_and(|points| points.len() == 2))
                .then_some(link.id.as_str())
            })
            .collect();
        let stepper = TransientStepper::new(network, config);

        let lagged_transport = transport(schedule, config, initial, &boundary, stamp)?;
        let study = ScheduledStepper {
            network,
            stepper,
            half_stepper: TransientStepper::new(network, config),
            schedule: schedule.clone(),
            boundary,
            stamp,
            controls,
            lagged_transport,
            algebraic_momentum,
            fsal: None,
            stages: 0,
        };
        // Results on demand: only the output instants and the end get the detailed result.
        // Parcel and thermal transport read the detailed result of every stage, so they opt out.
        let on_demand = config.output_times_s.is_some()
            && initial.quality.is_none()
            && config.hydraulic.thermal.is_none();
        let mut output_times = config.output_times_s.clone().unwrap_or_default();
        output_times.sort_by(f64::total_cmp);
        let estimate_euler_recovery = controls.adaptive
            && options.integrator == Integrator::TrBdf2
            && initial.quality.is_none()
            && config.hydraulic.quality.is_none()
            && config.hydraulic.thermal.is_none()
            && controls.max_step_ratio > 1.0;

        let events = Events::new(network, schedule, initial, stamp, diagnostics)?;
        Ok(Self {
            study,
            config,
            duration_s,
            thermal_growth,
            thermal_doubling: controls.adaptive && config.hydraulic.thermal.is_some(),
            on_demand,
            output_times,
            estimate_euler_recovery,
            diagnostics,
            events,
            restart: Restart::default(),
            time: 0.0,
            proposed: first_step,
            last_seconds: None,
            accepted_steps: 0,
            rejected_steps: 0,
        })
    }
}

/// Validate scheduled recipes and decide whether the coupling lowers the order.
fn transport(
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    initial: &TransientState,
    boundary: &TransportBoundary,
    stamp: &ModelStamp,
) -> Result<bool, SolveError> {
    let scheduled_compositions = schedule.injection_composition_knots();
    if !scheduled_compositions.is_empty() && config.hydraulic.quality.is_none() {
        return Err(ill_posed(
            stamp,
            "scheduled injection compositions require quality tracking",
            vec![],
        ));
    }
    for id in scheduled_compositions
        .iter()
        .flat_map(|knot| knot.injection_composition.keys())
    {
        if !boundary.recipes.contains_key(id) {
            return Err(ill_posed(
                stamp,
                "unknown scheduled injection node",
                vec![id.clone()],
            ));
        }
    }
    let scheduled_temperatures = schedule.injection_temperature_knots();
    if !scheduled_temperatures.is_empty() && config.hydraulic.thermal.is_none() {
        return Err(ill_posed(
            stamp,
            "scheduled injection temperatures require thermal transport",
            vec![],
        ));
    }
    for id in scheduled_temperatures
        .iter()
        .flat_map(|knot| knot.injection_temperature_k.keys())
    {
        if !boundary.recipes.contains_key(id) {
            return Err(ill_posed(
                stamp,
                "unknown scheduled thermal injection node",
                vec![id.clone()],
            ));
        }
    }
    let lagged_transport = if config.hydraulic.thermal.is_some() {
        true
    } else if let Some(quality) = &initial.quality {
        let reference = config.hydraulic.composition;
        boundary
            .recipes
            .values()
            .chain(quality.transport.nodes().values())
            .chain(
                scheduled_compositions
                    .iter()
                    .flat_map(|knot| knot.injection_composition.values()),
            )
            .any(|x| x != reference)
            || quality.transport.columns().values().any(|column| {
                column
                    .parcels()
                    .any(|batch| &batch.composition != reference)
            })
    } else {
        false
    };

    Ok(lagged_transport)
}
