//! Stationary isothermal simulation of passive gas networks.

mod init;
mod isolation;
pub(crate) mod newton;
mod ptc;
pub(crate) mod station_modes;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::assembly::structure;
use crate::assembly::system::System;
use crate::elements::pipe::PipeFriction;
use crate::gas::composition::Composition;
use crate::gas::eos::Eos;
use crate::gas::table::{GasTable, TableSpec};
use crate::network::{Network, SimulationConditions};
use crate::options::ModelOptions;
use crate::result::{EosEvaluation, ModelStamp, Solution, SolveError};
use crate::units::Temperature;

/// Local equation evaluation policy. Sparse scattering order is identical in both modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssemblyMode {
    #[default]
    Sequential,
    Parallel,
}

/// Explicit local model parameters, in SI where dimensional.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct PipeAdjustment {
    /// Absolute roughness in metres. None uses the network value.
    pub roughness_m: Option<f64>,
    /// Hydraulic efficiency in (0, 1]. None uses unity.
    pub efficiency: Option<f64>,
}

/// Isothermal gas input and optional passive discretization and benchmark closures.
#[derive(Clone)]
pub struct SteadyConfig<'a> {
    pub quality: Option<&'a crate::quality::QualityInput>,
    /// Gaz décrit par grandeurs globales, requis en transitoire (voir `with_source_gas`).
    pub source_gas: Option<&'a crate::quality::SourceGas>,
    /// Exact partitions used only during a complete adaptive replay.
    pub(crate) pipe_cells: Option<&'a BTreeMap<String, usize>>,
    pub(crate) quality_field: Option<&'a crate::quality::QualityField<'a>>,
    pub thermal: Option<&'a crate::thermal::ThermalInput>,
    pub(crate) cell_temperature: Option<&'a BTreeMap<String, Vec<Temperature>>>,
    pub eos: &'a (dyn Eos + Sync),
    pub composition: &'a Composition,
    pub temperature: Temperature,
    pub friction: Option<PipeFriction>,
    pub constant_viscosity_pa_s: Option<f64>,
    pub max_cell_length_m: Option<f64>,
    pub velocity_warning_m_s: Option<f64>,
    pub table: Option<(&'a GasTable, &'a [f64])>,
    /// Optional per-pipe parameters for reproducible calibrated simulations.
    pub pipe_adjustments: Option<&'a BTreeMap<String, PipeAdjustment>>,
    pub assembly: AssemblyMode,
}

impl<'a> SteadyConfig<'a> {
    /// Build a one-cell-per-pipe configuration with the transport correlation of the mixture.
    pub fn new(
        eos: &'a (dyn Eos + Sync),
        composition: &'a Composition,
        temperature: Temperature,
    ) -> Self {
        Self {
            quality: None,
            source_gas: None,
            pipe_cells: None,
            quality_field: None,
            thermal: None,
            cell_temperature: None,
            eos,
            composition,
            temperature,
            friction: None,
            constant_viscosity_pa_s: None,
            max_cell_length_m: None,
            velocity_warning_m_s: None,
            table: None,
            pipe_adjustments: None,
            assembly: AssemblyMode::default(),
        }
    }

    /// Décrit le gaz par grandeurs globales : `gas` devient l'équation d'état de la configuration
    /// et porte les masses molaires des pseudo-constituants du transport de qualité.
    #[must_use]
    pub fn with_source_gas(mut self, gas: &'a crate::quality::SourceGas) -> Self {
        self.eos = gas;
        self.source_gas = Some(gas);
        self
    }

    pub(crate) fn validate(
        &self,
        options: &ModelOptions,
        evaluation: EosEvaluation,
    ) -> Result<(), &'static str> {
        if options.thermal || self.thermal.is_some() {
            return Err("this solve requires isothermal inputs");
        }
        if options.quality || self.quality.is_some() {
            return Err("this solve requires homogeneous gas inputs");
        }
        self.validate_steady(options, evaluation)
    }

    pub(crate) fn validate_steady(
        &self,
        options: &ModelOptions,
        evaluation: EosEvaluation,
    ) -> Result<(), &'static str> {
        if options.thermal != self.thermal.is_some() {
            return Err("thermal model flag must agree with the declared thermal inputs");
        }
        if options.thermal
            && self.table.is_some_and(|(t, _)| {
                matches!(
                    t.specification().temperature,
                    crate::gas::table::TemperatureGrid::Isothermal(_)
                )
            })
        {
            return Err("thermal coupling requires a temperature-dependent table or direct EOS");
        }
        if options.quality != self.quality.is_some() {
            return Err("quality model flag must agree with the declared quality inputs");
        }
        let identity = self
            .eos
            .specification()
            .ok_or("EOS specification required for a stamped solve")?;
        if identity.model() != options.eos {
            return Err("supplied EOS differs from the model stamp");
        }
        if self
            .table
            .is_some_and(|(table, _)| table.source_eos() != Some(identity))
        {
            return Err("tabulated EOS or parameters differ from direct reference EOS");
        }
        let actual = self
            .table
            .map_or(EosEvaluation::Direct, |(table, _)| table.evaluation());
        if evaluation != actual {
            return Err("the model stamp must describe the selected EOS evaluation regime");
        }
        for (value, name) in [
            (self.max_cell_length_m, "maximum pipe cell length"),
            (self.constant_viscosity_pa_s, "constant dynamic viscosity"),
            (self.velocity_warning_m_s, "velocity warning threshold"),
        ] {
            if value.is_some_and(|v| !v.is_finite() || v <= 0.0) {
                return Err(name);
            }
        }
        Ok(())
    }
}

/// Pressures and mass flows from a prior solve. Missing entries use the cold initializer.
#[derive(Clone, Debug, Default)]
pub struct WarmStart {
    pub pressure_pa_abs: BTreeMap<String, f64>,
    pub mass_flow_kg_s: BTreeMap<String, f64>,
    pub pipe_internal_pressure_pa_abs: BTreeMap<String, Vec<f64>>,
}

impl From<&SteadyResult> for WarmStart {
    fn from(solution: &SteadyResult) -> Self {
        Self {
            pressure_pa_abs: solution.pressure_pa_abs.clone(),
            mass_flow_kg_s: solution.mass_flow_kg_s.clone(),
            pipe_internal_pressure_pa_abs: solution.pipe_internal_pressure_pa_abs.clone(),
        }
    }
}

/// Diagnostics at a pipe cell's isothermal reference state.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PipeCellResult {
    pub mean_pressure_pa: f64,
    pub density_kg_m3: f64,
    pub viscosity_pa_s: f64,
    pub velocity_m_s: f64,
    pub reynolds: f64,
    pub darcy_factor: Option<f64>,
    pub mach: f64,
}

/// Selected isothermal closure and refinement settings that supplement the model stamp.
#[derive(Clone, Debug, Serialize)]
pub struct SteadyClosure {
    pub eos: crate::gas::eos::EosSpecification,
    pub temperature_k: Temperature,
    pub composition: Composition,
    pub friction: PipeFriction,
    pub constant_viscosity_pa_s: Option<f64>,
    pub max_cell_length_m: Option<f64>,
    pub velocity_warning_m_s: Option<f64>,
    pub table: Option<TableClosure>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pipe_adjustments: BTreeMap<String, PipeAdjustment>,
    pub assembly: AssemblyMode,
}

/// Grid and fixed source weights used for table interpolation throughout the solve.
#[derive(Clone, Debug, Serialize)]
pub struct TableClosure {
    pub local_fraction_cells: Option<usize>,
    pub specification: TableSpec,
    pub source_fractions: Vec<f64>,
}

/// Flow allocation between stations with a common pressure command.
#[derive(Clone, Debug, Serialize)]
pub struct StationLoadSharing {
    /// Station which supplies the pressure command.
    pub leader: String,
    /// Normalized shares of the inlet flow of participating stations, by identifier.
    pub weights: BTreeMap<String, f64>,
}

/// Results by original network identifier. Positive mass flow follows edge orientation.
#[derive(Clone, Debug, Serialize)]
pub struct SteadyResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<crate::quality::QualityResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thermal: Option<crate::thermal::ThermalResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_k: Option<BTreeMap<String, Temperature>>,
    /// Signed gross heating power with the converged upstream composition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy_flow_w: Option<BTreeMap<String, f64>>,
    pub element_modes: BTreeMap<String, crate::elements::active::ActiveMode>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub compressor_stations: BTreeMap<String, crate::elements::station::law::StationReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub station_load_sharing: Vec<StationLoadSharing>,
    pub closure: SteadyClosure,
    pub pressure_pa_abs: BTreeMap<String, f64>,
    pub mass_flow_kg_s: BTreeMap<String, f64>,
    pub net_injection_kg_s: BTreeMap<String, f64>,
    pub normal_flow_m3_s: BTreeMap<String, f64>,
    /// Normal reference density used to convert each volume-based exit to mass.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub normal_density_kg_m3: BTreeMap<String, f64>,
    pub pipe_internal_pressure_pa_abs: BTreeMap<String, Vec<f64>>,
    pub floating_pressure_anchors_pa_abs: BTreeMap<String, f64>,
    pub pipe_cells: BTreeMap<String, Vec<PipeCellResult>>,
    pub warnings: Vec<String>,
}

/// Solve a passive network and publish values only after the convergence criteria are checked.
pub fn solve(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
) -> Result<Solution<SteadyResult>, SolveError> {
    solve_impl(
        network,
        conditions,
        config,
        warm_start,
        stamp,
        EventData::default(),
    )
}

/// Runs the public hydraulic equations and exposes their converged linearization internally.
pub(crate) fn solve_observed(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
    observe: impl FnOnce(&System<'_>, &[f64], &structure::FloatingState) -> Result<(), String>,
) -> Result<Solution<SteadyResult>, SolveError> {
    config
        .validate(stamp.model_options(), stamp.eos_evaluation())
        .map_err(|why| SolveError::IllPosed {
            reason: why.into(),
            objects: vec![],
            model_stamp: Box::new(stamp.clone()),
        })?;
    solve_hydraulic(
        network,
        conditions,
        config,
        warm_start,
        stamp,
        &EventData::default(),
        observe,
    )
}

/// Continue after an explicit topology event, holding demand-free isolated zones at prior pressure.
///
/// New anchors are documented with the result. A normal cold or warm solve still requires a
/// prescribed pressure in every connected component.
pub fn solve_after_event(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    prior: &SteadyResult,
    stamp: ModelStamp,
) -> Result<Solution<SteadyResult>, SolveError> {
    let (effective, warnings) =
        structure::continue_after_event(network, conditions, &prior.pressure_pa_abs).map_err(
            |error| SolveError::IllPosed {
                reason: error.to_string(),
                objects: error.objects(),
                model_stamp: Box::new(stamp.clone()),
            },
        )?;
    let anchors = effective
        .pressure_pa_abs
        .iter()
        .filter(|(id, _)| !conditions.pressure_pa_abs.contains_key(*id))
        .map(|(id, pressure)| (id.clone(), pressure.pascals()))
        .collect();
    let warm = WarmStart::from(prior);
    solve_impl(
        network,
        &effective,
        config,
        Some(&warm),
        stamp,
        EventData { anchors, warnings },
    )
}

#[derive(Default)]
struct EventData {
    anchors: BTreeMap<String, f64>,
    warnings: Vec<String>,
}

fn solve_impl(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
    event: EventData,
) -> Result<Solution<SteadyResult>, SolveError> {
    if let Some(quality) = config.quality {
        return crate::quality::couple(
            network,
            conditions,
            quality,
            config,
            warm_start,
            &stamp,
            |boundary, local, warm| {
                solve_fixed_quality(network, boundary, local, warm, stamp.clone(), &event)
            },
        );
    }
    solve_fixed_quality(network, conditions, config, warm_start, stamp, &event)
}

fn solve_fixed_quality(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
    event: &EventData,
) -> Result<Solution<SteadyResult>, SolveError> {
    station_modes::solve(network, conditions, warm_start, &stamp, |effective, warm| {
        solve_fixed_station_modes(network, effective, config, warm, stamp.clone(), event)
    })
}

fn solve_fixed_station_modes(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
    event: &EventData,
) -> Result<Solution<SteadyResult>, SolveError> {
    if let Some(thermal) = config.thermal {
        return crate::thermal::couple(
            network,
            config,
            thermal,
            warm_start,
            &stamp,
            |inner, warm| {
                solve_hydraulic(
                    network,
                    conditions,
                    inner,
                    warm,
                    stamp.clone(),
                    event,
                    |_, _, _| Ok(()),
                )
            },
        );
    }
    solve_hydraulic(
        network,
        conditions,
        config,
        warm_start,
        stamp,
        event,
        |_, _, _| Ok(()),
    )
}

fn solve_hydraulic(
    network: &Network,
    conditions: &SimulationConditions,
    config: &SteadyConfig<'_>,
    warm_start: Option<&WarmStart>,
    stamp: ModelStamp,
    event: &EventData,
    observe: impl FnOnce(&System<'_>, &[f64], &structure::FloatingState) -> Result<(), String>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let ill_posed = |reason: String, objects: Vec<String>| SolveError::IllPosed {
        reason,
        objects,
        model_stamp: Box::new(stamp.clone()),
    };
    if stamp.uses_parcel_volumes() {
        return Err(ill_posed(
            "parcel volumes require a transient step".into(),
            vec![],
        ));
    }
    config
        .validate_steady(stamp.model_options(), stamp.eos_evaluation())
        .map_err(|reason| ill_posed(reason.into(), vec![]))?;
    if let Some((id, _)) = conditions.normal_volume_flow.first_key_value() {
        return Err(ill_posed(
            "normal-volume boundaries require a stationary gas-quality solve".into(),
            vec![id.clone()],
        ));
    }
    let structure = structure::build(network, conditions)
        .map_err(|error| ill_posed(error.to_string(), error.objects()))?;
    let system = System::prepare(
        network,
        &structure,
        config,
        stamp.model_options(),
        conditions,
    )
    .map_err(|error| ill_posed(error.reason, error.objects))?;
    let (state, report, floating) = newton::solve(&system, warm_start, stamp.solver_options())
        .map_err(|newton::StationaryFailure { failure, state }| {
            if let Some((reason, objects)) = state
                .as_deref()
                .and_then(|state| isolation::unreferenced_demand(
                    &system,
                    state,
                    stamp.solver_options().continuity_tolerance,
                ))
            {
                return ill_posed(reason, objects);
            }
            SolveError::NotConverged {
                reason: failure.reason.to_string(),
                report: failure.report,
                model_stamp: Box::new(stamp.clone()),
            }
        })?;
    let mut values = system
        .results(
            &state,
            conditions,
            config,
            stamp.model_options(),
            stamp.solver_options().relative_tolerance,
        )
        .map_err(|reason| SolveError::NotConverged {
            reason,
            report: report.clone(),
            model_stamp: Box::new(stamp.clone()),
        })?;
    if let Some(objects) =
        system.station_bypass_circulation(&state, &values, stamp.solver_options())
    {
        return Err(ill_posed(
            format!(
                "indeterminate circulation through station bypass and check paths: {}",
                objects.join(", ")
            ),
            objects,
        ));
    }
    structure
        .check_solution_parallel_sharing(
            network,
            conditions,
            &values.element_modes,
            &values.mass_flow_kg_s,
        )
        .map_err(|error| ill_posed(error.to_string(), error.objects()))?;
    values.floating_pressure_anchors_pa_abs = event.anchors.clone();
    values.warnings.extend_from_slice(&event.warnings);
    for point in &system.points {
        if let Some(normalized) = point
            .column
            .and_then(|column| floating.anchors.get(&column))
        {
            let pressure_pa = normalized * system.pressure_ref;
            values
                .floating_pressure_anchors_pa_abs
                .insert(point.id.to_string(), pressure_pa);
            values.warnings.push(format!(
                "{}: floating pressure held at {} Pa abs",
                point.id, pressure_pa
            ));
        }
    }
    observe(&system, &state, &floating).map_err(|reason| ill_posed(reason, vec![]))?;
    Solution::checked(values, stamp, report)
}
