//! Bounded hydraulic extrema and mass-balance sums over accepted transient steps.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

use thiserror::Error;

use super::{TimedSample, TransientState};
use crate::elements::station::law::{
    StationEquation, StationMargin, StationMarginUnit, StationMode, StationReport,
};
use crate::network::{Bounds, Element, Network};
use crate::units::Pressure;

/// Whether a quantity was available across the observations made so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageStatus {
    Complete,
    Partial,
    Unavailable,
}

/// Counts over accepted steps, or over the separate snapshot of the initial state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Coverage {
    /// Observations with all expected values.
    pub complete: usize,
    /// Observations with some expected values missing and at least one usable value.
    pub partial: usize,
    /// Observations with no usable value.
    pub missing: usize,
}

impl Coverage {
    /// Summarizes data availability independently of the requested simulation horizon.
    pub fn status(&self) -> CoverageStatus {
        if self.complete == 0 && self.partial == 0 {
            CoverageStatus::Unavailable
        } else if self.partial != 0 || self.missing != 0 {
            CoverageStatus::Partial
        } else {
            CoverageStatus::Complete
        }
    }

    fn record(&mut self, any_value: bool, all_values: bool) {
        if !any_value {
            self.missing += 1;
        } else if all_values {
            self.complete += 1;
        } else {
            self.partial += 1;
        }
    }
}

/// Stable object and location of an extremum.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    Node(String),
    ElementInlet(String),
    Station(String),
    StationLimit {
        station: String,
        configuration_id: Option<String>,
        equation: StationEquation,
        subject: Option<String>,
        unit: StationMarginUnit,
    },
    /// A zero-based point in the stored pipe orientation, including the endpoints.
    PipePoint {
        pipe_id: String,
        point_index: usize,
    },
    Network,
}

#[derive(Clone, Copy, PartialOrd, Ord, PartialEq, Eq)]
enum LocationRef<'a> {
    Node(&'a str),
    ElementInlet(&'a str),
    Station(&'a str),
    StationLimit(
        &'a str,
        Option<&'a str>,
        StationEquation,
        Option<&'a str>,
        StationMarginUnit,
    ),
    PipePoint(&'a str, usize),
    Network,
}

impl LocationRef<'_> {
    fn to_owned(self) -> Location {
        match self {
            Self::Node(id) => Location::Node(id.into()),
            Self::ElementInlet(id) => Location::ElementInlet(id.into()),
            Self::PipePoint(id, index) => Location::PipePoint {
                pipe_id: id.into(),
                point_index: index,
            },
            Self::Station(id) => Location::Station(id.into()),
            Self::StationLimit(id, config, equation, subject, unit) => Location::StationLimit {
                station: id.into(),
                configuration_id: config.map(str::to_owned),
                equation,
                subject: subject.map(str::to_owned),
                unit,
            },
            Self::Network => Location::Network,
        }
    }
}

/// An observed value and its location at one instant in the study timeline.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Extremum {
    pub value: f64,
    pub time_s: f64,
    pub location: Location,
}

/// Observed extrema of a quantity. Both extrema are absent when its coverage is unavailable.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct ObservedExtrema {
    pub min: Option<Extremum>,
    pub max: Option<Extremum>,
    pub coverage: Coverage,
}

impl ObservedExtrema {
    fn observe<'a>(
        &mut self,
        time_s: f64,
        values: impl IntoIterator<Item = (LocationRef<'a>, f64)>,
        layout_complete: bool,
    ) {
        // A monotone pressure profile can have thousands of successive records.
        // Borrow locations during the scan and copy only the winning identifiers.
        let mut min: Option<(LocationRef<'a>, f64)> = None;
        let mut max: Option<(LocationRef<'a>, f64)> = None;
        let mut all_values = layout_complete;
        for (location, value) in values {
            if !value.is_finite() {
                all_values = false;
                continue;
            }
            if min.is_none_or(|(id, v)| value < v || (value == v && location < id)) {
                min = Some((location, value));
            }
            if max.is_none_or(|(id, v)| value > v || (value == v && location < id)) {
                max = Some((location, value));
            }
        }
        self.coverage.record(min.is_some(), all_values);
        // Observations are strictly ordered, so an equal value keeps the earlier instant.
        for (slot, candidate, direction) in [
            (&mut self.min, min, Ordering::Less),
            (&mut self.max, max, Ordering::Greater),
        ] {
            if let Some((location, value)) = candidate
                && slot
                    .as_ref()
                    .is_none_or(|old| value.partial_cmp(&old.value) == Some(direction))
            {
                *slot = Some(Extremum {
                    value,
                    time_s,
                    location: location.to_owned(),
                });
            }
        }
    }
}

/// Hydraulic quantities available from the transient state and mass in all pipes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct HydraulicExtrema {
    pub node_pressure_pa_abs: ObservedExtrema,
    pub element_inlet_flow_kg_s: ObservedExtrema,
    pub pipe_pressure_pa_abs: ObservedExtrema,
    pub pipe_flow_kg_s: ObservedExtrema,
    pub pipe_outlet_flow_kg_s: ObservedExtrema,
    pub linepack_kg: ObservedExtrema,
}

/// Expected state structure for a run on a fixed network and pipe mesh.
#[derive(Clone, Debug)]
struct StateLayout {
    nodes: BTreeMap<String, Bounds<Pressure>>,
    inlets: BTreeSet<String>,
    pipe_points: BTreeMap<String, usize>,
}

impl StateLayout {
    fn new(network: &Network, initial: &TransientState) -> Self {
        // Supplied initial states can have no element inlet map. Use the actual
        // topology as the expected set even when an initial value is missing.
        Self {
            nodes: network
                .nodes
                .iter()
                .map(|n| (n.id.clone(), n.pressure_bounds_pa_abs))
                .collect(),
            inlets: network
                .elements
                .iter()
                .map(|e| e.link().id.clone())
                .collect(),
            pipe_points: network
                .elements
                .iter()
                .filter_map(|element| {
                    let Element::Pipe { link, .. } = element else {
                        return None;
                    };
                    let count = initial.pipes.get(&link.id).map_or(0, Vec::len);
                    Some((link.id.clone(), count))
                })
                .collect(),
        }
    }
}

impl HydraulicExtrema {
    fn observe(
        &mut self,
        time_s: f64,
        state: &TransientState,
        linepack_kg: Option<f64>,
        layout: &StateLayout,
        limits: Option<&mut NodePressureLimits>,
    ) {
        let pressures = &state.pressure_pa_abs;
        let nodes_complete = layout.nodes.keys().eq(pressures.keys());
        if let Some(limits) = limits {
            // The common case uses the verified key order, without a tree lookup per node.
            if limits.bounded_nodes == 0 {
                limits.coverage.record(false, false);
            } else if nodes_complete {
                limits.observe(time_s, layout.nodes.iter().zip(pressures.values()));
            } else {
                let available = layout
                    .nodes
                    .iter()
                    .filter_map(|entry| pressures.get(entry.0).map(|p| (entry, p)));
                limits.observe(time_s, available);
            }
        }
        self.node_pressure_pa_abs.observe(
            time_s,
            pressures.iter().map(|(id, &p)| (LocationRef::Node(id), p)),
            nodes_complete,
        );
        self.element_inlet_flow_kg_s.observe(
            time_s,
            state
                .element_inlet_flow_kg_s
                .iter()
                .map(|(id, &q)| (LocationRef::ElementInlet(id), q)),
            layout
                .inlets
                .iter()
                .eq(state.element_inlet_flow_kg_s.keys()),
        );

        let profile_complete = layout.pipe_points.len() == state.pipes.len()
            && layout.pipe_points.iter().zip(&state.pipes).all(
                |((id, count), (actual, points))| {
                    id == actual && *count >= 2 && points.len() == *count
                },
            );
        let points = state.pipes.iter().flat_map(|(id, profile)| {
            profile
                .iter()
                .enumerate()
                .map(move |(index, point)| (LocationRef::PipePoint(id, index), point))
        });
        self.pipe_pressure_pa_abs.observe(
            time_s,
            points
                .clone()
                .map(|(location, point)| (location, point.pressure_pa_abs)),
            profile_complete,
        );
        self.pipe_flow_kg_s.observe(
            time_s,
            points.map(|(location, point)| (location, point.mass_flow_kg_s)),
            profile_complete,
        );
        self.pipe_outlet_flow_kg_s.observe(
            time_s,
            state.pipes.iter().filter_map(|(id, points)| {
                let count = points.len();
                // A shortened profile cannot identify its outlet from the remaining points.
                if count < 2
                    || layout
                        .pipe_points
                        .get(id)
                        .is_some_and(|expected| count != *expected)
                {
                    return None;
                }
                points
                    .last()
                    .map(|point| (LocationRef::PipePoint(id, count - 1), point.mass_flow_kg_s))
            }),
            profile_complete,
        );
        self.linepack_kg.observe(
            time_s,
            linepack_kg.map(|linepack| (LocationRef::Network, linepack)),
            true,
        );
    }
}

/// Side of a node's declared absolute pressure range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PressureBound {
    Min,
    Max,
}

/// Signed distance to a nodal pressure limit at an accepted endpoint.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PressureLimitObservation {
    pub node: String,
    pub bound: PressureBound,
    pub boundary_pa_abs: f64,
    pub pressure_pa_abs: f64,
    /// Pressure minus the lower limit, or upper limit minus pressure.
    pub margin_pa: f64,
    pub time_s: f64,
}

/// Pressure limits of the network nodes, excluding the separate initial state.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct NodePressureLimits {
    pub node_count: usize,
    pub bounded_nodes: usize,
    /// Per accepted step, considering only nodes with at least one declared limit.
    pub coverage: Coverage,
    /// Steps with a strictly negative observed margin, even if coverage was partial.
    pub violated_steps: usize,
    pub minimum: Option<PressureLimitObservation>,
    /// Lowest observed margin on the first step with a violation.
    pub first_violation: Option<PressureLimitObservation>,
}

impl NodePressureLimits {
    fn observe<'a>(
        &mut self,
        time_s: f64,
        nodes: impl Iterator<Item = ((&'a String, &'a Bounds<Pressure>), &'a f64)>,
    ) {
        let mut observed = 0;
        let mut margin_pa = f64::INFINITY;
        let mut worst = None;
        // Strict comparisons preserve the earliest time, then lexical node ID, then Min.
        for ((id, limits), &p) in nodes {
            if limits.is_empty() || !p.is_finite() || p <= 0.0 {
                continue;
            }
            observed += 1;
            if let Some(lo) = limits.min
                && p - lo.pascals() < margin_pa
            {
                margin_pa = p - lo.pascals();
                worst = Some((id, PressureBound::Min, lo, p));
            }
            if let Some(hi) = limits.max
                && hi.pascals() - p < margin_pa
            {
                margin_pa = hi.pascals() - p;
                worst = Some((id, PressureBound::Max, hi, p));
            }
        }
        self.coverage
            .record(observed > 0, observed == self.bounded_nodes);
        let Some((id, bound, boundary, pressure_pa_abs)) = worst else {
            return;
        };
        let observation = || PressureLimitObservation {
            node: id.clone(),
            bound,
            boundary_pa_abs: boundary.pascals(),
            pressure_pa_abs,
            margin_pa,
            time_s,
        };
        if margin_pa < 0.0 {
            self.violated_steps += 1;
            self.first_violation.get_or_insert_with(observation);
        }
        if self
            .minimum
            .as_ref()
            .is_none_or(|old| margin_pa < old.margin_pa)
        {
            self.minimum = Some(observation());
        }
    }
}

/// Sums of the signed residual and of its absolute value, once per accepted step.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct MassResidualSummary {
    pub signed_kg: Option<f64>,
    pub absolute_kg: Option<f64>,
    pub coverage: Coverage,
}

impl MassResidualSummary {
    fn observe(&mut self, residual_kg: f64) -> Result<(), BalanceError> {
        if !residual_kg.is_finite() {
            self.coverage.record(false, false);
            return Ok(());
        }
        let signed_kg = self.signed_kg.unwrap_or(0.0) + residual_kg;
        let absolute_kg = self.absolute_kg.unwrap_or(0.0) + residual_kg.abs();
        if !signed_kg.is_finite() || !absolute_kg.is_finite() {
            return Err(BalanceError::MassBalanceOverflow);
        }
        self.signed_kg = Some(signed_kg);
        self.absolute_kg = Some(absolute_kg);
        self.coverage.record(true, true);
        Ok(())
    }
}

/// Minimum signed physical slack of one specific constraint in one configuration.
/// Counts use the station law's tolerances, including its zero-flow closure rule.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct LimitSummary {
    pub configuration_id: Option<String>,
    pub equation: StationEquation,
    pub subject: Option<String>,
    pub unit: StationMarginUnit,
    pub min_si: f64,
    pub scale_si: f64,
    pub time_s: f64,
    pub observed_steps: usize,
    pub active_steps: usize,
    pub violated_steps: usize,
    pub first_violation_s: Option<f64>,
}

/// Storage is bounded by the number of modes and configured constraints, not the horizon.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct StationSummary {
    pub outlet_kg_s: ObservedExtrema,
    pub fuel_kg_s: ObservedExtrema,
    pub modes: BTreeMap<StationMode, usize>,
    pub margins: Vec<LimitSummary>,
}

fn normalized(m: &StationMargin) -> Option<f64> {
    let v = m.value_si / m.scale_si;
    (m.scale_si.is_finite() && m.scale_si > 0.0 && v.is_finite()).then_some(v)
}

impl StationSummary {
    fn observe(&mut self, time: f64, id: &str, station: Option<&StationReport>) {
        let location = LocationRef::Station(id);
        self.outlet_kg_s
            .observe(time, station.map(|s| (location, s.m_out_kg_s)), true);
        self.fuel_kg_s
            .observe(time, station.map(|s| (location, s.fuel_kg_s)), true);
        let Some(report) = station else { return };
        *self.modes.entry(report.mode).or_default() += 1;
        for m in &report.margins {
            if normalized(m).is_none() {
                continue;
            }
            let key = (
                report.configuration_id.as_deref(),
                m.equation,
                m.subject.as_deref(),
                m.unit,
            );
            let index = self
                .margins
                .binary_search_by(|other| {
                    (
                        other.configuration_id.as_deref(),
                        other.equation,
                        other.subject.as_deref(),
                        other.unit,
                    )
                        .cmp(&key)
                })
                .unwrap_or_else(|i| {
                    self.margins.insert(
                        i,
                        LimitSummary {
                            configuration_id: report.configuration_id.clone(),
                            equation: m.equation,
                            subject: m.subject.clone(),
                            unit: m.unit,
                            min_si: m.value_si,
                            scale_si: m.scale_si,
                            time_s: time,
                            observed_steps: 0,
                            active_steps: 0,
                            violated_steps: 0,
                            first_violation_s: None,
                        },
                    );
                    i
                });
            let item = &mut self.margins[index];
            if m.value_si < item.min_si {
                item.min_si = m.value_si;
                item.time_s = time;
                item.scale_si = m.scale_si;
            }
            let same = |other: &StationMargin| {
                other.equation == m.equation && other.subject == m.subject && other.unit == m.unit
            };
            item.observed_steps += 1;
            if report.active_limits.iter().any(same) {
                item.active_steps += 1;
            }
            if report.violated_limits.iter().any(same) {
                item.violated_steps += 1;
                item.first_violation_s.get_or_insert(time);
            }
        }
    }
}

/// Summary on the original study timeline, including the separate initial state.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct BalanceSummary {
    pub initial_time_s: f64,
    pub requested_end_s: f64,
    pub last_accepted_time_s: Option<f64>,
    pub accepted_steps: usize,
    pub initial: HydraulicExtrema,
    pub accepted: HydraulicExtrema,
    pub node_pressure_limits: NodePressureLimits,
    pub residual: MassResidualSummary,
    /// Actual discharge, including the station's fuel withdrawal convention.
    pub station_outlet_flow_kg_s: ObservedExtrema,
    /// Dimensionless signed margins (value_si / scale_si), on the station law's scales.
    pub station_margin: ObservedExtrema,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stations: BTreeMap<String, StationSummary>,
}

impl BalanceSummary {
    fn observe_stations(&mut self, time: f64, reports: &BTreeMap<String, StationReport>) {
        let mut complete = true;
        let mut limits_complete = true;
        for (id, station) in &mut self.stations {
            let report = reports.get(id);
            station.observe(time, id, report);
            complete &= report.is_some();
            limits_complete &= report.is_some_and(|s| {
                !s.margins.is_empty() && s.margins.iter().all(|m| normalized(m).is_some())
            });
        }
        let expected = self
            .stations
            .keys()
            .filter_map(|id| reports.get(id).map(|s| (id.as_str(), s)));
        self.station_outlet_flow_kg_s.observe(
            time,
            expected
                .clone()
                .map(|(id, s)| (LocationRef::Station(id), s.m_out_kg_s)),
            complete,
        );
        self.station_margin.observe(
            time,
            expected.flat_map(|(id, s)| {
                s.margins.iter().filter_map(move |m| {
                    let v = normalized(m)?;
                    Some((
                        LocationRef::StationLimit(
                            id,
                            s.configuration_id.as_deref(),
                            m.equation,
                            m.subject.as_deref(),
                            m.unit,
                        ),
                        v,
                    ))
                })
            }),
            limits_complete,
        );
    }

    /// Whether an accepted step reached the requested end of the study.
    pub fn reached_requested_end(&self) -> bool {
        self.last_accepted_time_s == Some(self.requested_end_s)
    }
}

/// Invalid timeline or mass-balance sum supplied to the accumulator.
#[derive(Debug, Error, PartialEq)]
pub enum BalanceError {
    #[error("invalid balance horizon from {initial_time_s} s to {requested_end_s} s")]
    InvalidHorizon {
        initial_time_s: f64,
        requested_end_s: f64,
    },
    #[error("nonfinite accepted step time {time_s}")]
    NonFiniteTime { time_s: f64 },
    #[error("accepted step at {time_s} s falls outside the balance horizon")]
    OutsideHorizon { time_s: f64 },
    #[error("accepted step time {time_s} s precedes the last accepted step at {previous_s} s")]
    DecreasingTime { time_s: f64, previous_s: f64 },
    #[error("repeated accepted step time {time_s} s")]
    DuplicateTime { time_s: f64 },
    #[error("mass residual sum exceeds the finite range")]
    MassBalanceOverflow,
}

/// Calculates hydraulic extrema using storage independent of the number of accepted steps.
#[derive(Clone, Debug)]
pub struct TransientBalance {
    summary: BalanceSummary,
    layout: StateLayout,
    allow_repeated_boundary: bool,
}

impl TransientBalance {
    /// Starts a balance with the initial state stored separately from accepted steps.
    /// Both times are in study seconds and the end must strictly follow the initial time.
    pub fn new(
        network: &Network,
        initial_time_s: f64,
        requested_end_s: f64,
        initial: &TransientState,
        initial_linepack_kg: Option<f64>,
    ) -> Result<Self, BalanceError> {
        if !initial_time_s.is_finite()
            || !requested_end_s.is_finite()
            || requested_end_s <= initial_time_s
        {
            return Err(BalanceError::InvalidHorizon {
                initial_time_s,
                requested_end_s,
            });
        }
        let layout = StateLayout::new(network, initial);
        let mut initial_extrema = HydraulicExtrema::default();
        initial_extrema.observe(initial_time_s, initial, initial_linepack_kg, &layout, None);
        Ok(Self {
            summary: BalanceSummary {
                initial_time_s,
                requested_end_s,
                last_accepted_time_s: None,
                accepted_steps: 0,
                initial: initial_extrema,
                accepted: HydraulicExtrema::default(),
                node_pressure_limits: NodePressureLimits {
                    node_count: layout.nodes.len(),
                    bounded_nodes: layout.nodes.values().filter(|b| !b.is_empty()).count(),
                    ..Default::default()
                },
                residual: MassResidualSummary::default(),
                station_outlet_flow_kg_s: ObservedExtrema::default(),
                station_margin: ObservedExtrema::default(),
                stations: network
                    .elements
                    .iter()
                    .filter_map(|e| match e {
                        Element::CompressorStation { link, .. } => {
                            Some((link.id.clone(), StationSummary::default()))
                        }
                        _ => None,
                    })
                    .collect(),
            },
            layout,
            allow_repeated_boundary: false,
        })
    }

    /// Preserves the accumulated values and permits one repetition of the last accepted boundary
    /// as the first observation of a resumed run.
    pub fn resume(mut self) -> Self {
        self.allow_repeated_boundary = self.summary.last_accepted_time_s.is_some();
        self
    }

    /// Adds a sample from the accepted-step observer on the original study timeline.
    pub fn observe_accepted(&mut self, sample: &TimedSample) -> Result<(), BalanceError> {
        self.observe_accepted_at(sample.time_s, sample)
    }

    /// Adds an accepted sample with its time expressed in the original study timeline.
    /// This also accepts a resumed solver's samples after translating its segment-local times.
    pub fn observe_accepted_at(
        &mut self,
        time_s: f64,
        sample: &TimedSample,
    ) -> Result<(), BalanceError> {
        if !time_s.is_finite() {
            return Err(BalanceError::NonFiniteTime { time_s });
        }
        if time_s < self.summary.initial_time_s || time_s > self.summary.requested_end_s {
            return Err(BalanceError::OutsideHorizon { time_s });
        }
        let previous_s = self
            .summary
            .last_accepted_time_s
            .unwrap_or(self.summary.initial_time_s);
        if time_s < previous_s {
            return Err(BalanceError::DecreasingTime { time_s, previous_s });
        }
        if time_s == previous_s {
            if self.allow_repeated_boundary {
                self.allow_repeated_boundary = false;
                return Ok(());
            }
            return Err(BalanceError::DuplicateTime { time_s });
        }

        let values = &sample.values;
        self.summary
            .residual
            .observe(values.linepack_balance_error_kg)?;
        self.summary.accepted.observe(
            time_s,
            &values.state,
            Some(values.linepack_kg),
            &self.layout,
            Some(&mut self.summary.node_pressure_limits),
        );
        self.summary
            .observe_stations(time_s, &values.hydraulics.compressor_stations);
        self.summary.last_accepted_time_s = Some(time_s);
        self.summary.accepted_steps += 1;
        self.allow_repeated_boundary = false;
        Ok(())
    }

    /// Returns the accumulated summary through the last accepted step.
    pub fn summary(&self) -> &BalanceSummary {
        &self.summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        elements::pipe::PipeFriction,
        gas::{
            composition::{Component, Composition},
            eos::EosSpecification,
        },
        options::Integrator,
        steady::{SteadyClosure, SteadyResult},
        transient::{PipePointState, TransientResult},
        units::Temperature,
    };

    fn state(pressure: f64, inlet: f64, outlet: f64) -> TransientState {
        let point = |pressure_pa_abs, mass_flow_kg_s| PipePointState {
            pressure_pa_abs,
            density_kg_m3: 1.0,
            mass_flow_kg_s,
        };
        TransientState {
            pressure_pa_abs: [("b".into(), pressure), ("a".into(), pressure)].into(),
            pipes: [(
                "pipe".into(),
                vec![point(pressure, inlet), point(pressure - 1.0, outlet)],
            )]
            .into(),
            element_inlet_flow_kg_s: [("pipe".into(), inlet), ("station".into(), 5.0)].into(),
            pipe_cell_density_kg_m3: Default::default(),
            pipe_mass_defect_kg: Default::default(),
            stationary_station_values: Default::default(),
            quality: None,
            modes: None,
            logic_stopped_stations: Default::default(),
            cumulative_boundary_mass_kg: 0.0,
            // The accumulator must read the residual of each step, independent of this total.
            cumulative_balance_error_kg: 500.0,
        }
    }

    fn hydraulics(state: &TransientState, detailed: bool) -> SteadyResult {
        SteadyResult {
            quality: None,
            thermal: None,
            temperature_k: None,
            energy_flow_w: None,
            element_modes: Default::default(),
            compressor_stations: Default::default(),
            station_load_sharing: Vec::new(),
            closure: SteadyClosure {
                eos: EosSpecification::IdealGas {
                    cp_j_kg_k: 1750.0,
                    specific_gas_constant_j_kg_k: Some(500.0),
                },
                temperature_k: Temperature::from_kelvin(300.0).unwrap(),
                composition: Composition::pure(Component::Methane),
                friction: PipeFriction::Frictionless,
                constant_viscosity_pa_s: None,
                max_cell_length_m: None,
                velocity_warning_m_s: None,
                table: None,
                pipe_adjustments: Default::default(),
                assembly: Default::default(),
            },
            pressure_pa_abs: if detailed {
                state.pressure_pa_abs.clone()
            } else {
                Default::default()
            },
            mass_flow_kg_s: if detailed {
                state.element_inlet_flow_kg_s.clone()
            } else {
                Default::default()
            },
            net_injection_kg_s: Default::default(),
            normal_flow_m3_s: Default::default(),
            normal_density_kg_m3: Default::default(),
            pipe_internal_pressure_pa_abs: Default::default(),
            floating_pressure_anchors_pa_abs: Default::default(),
            pipe_cells: Default::default(),
            warnings: Vec::new(),
        }
    }

    fn sample(time_s: f64, pressure: f64, residual: f64, detailed: bool) -> TimedSample {
        let state = state(pressure, 9.0, time_s);
        TimedSample {
            time_s,
            integrator: Integrator::ImplicitEuler,
            normalized_error: None,
            detailed,
            values: TransientResult {
                hydraulics: hydraulics(&state, detailed),
                state,
                linepack_kg: 40.0 + time_s,
                linepack_change_kg: 0.0,
                net_boundary_mass_kg: -residual,
                exit_mass_kg: None,
                linepack_balance_error_kg: residual,
                linepack_relative_imbalance: 0.0,
                cell_balance: Default::default(),
                numeric_factorizations: 0,
                inverse_cfl: None,
                quality: None,
                thermal: None,
                active_mode_changed: false,
                stage_state: None,
            },
        }
    }

    fn network() -> Network {
        serde_json::from_value(serde_json::json!({
            "nodes": [{"id":"a","kind":"entry","elevation_m":0.0},
                      {"id":"b","kind":"exit","elevation_m":0.0}],
            "edges": [{"kind":"pipe","id":"pipe","from":"a","to":"b","length_m":1.0,
                       "diameter_m":0.5,"roughness_m":0.0},
                      {"kind":"valve","id":"station","from":"a","to":"b"}]
        }))
        .unwrap()
    }

    #[test]
    fn opening_stock_integrates_half_cells_and_distinct_mixture_sides() {
        let n = network();
        let mut initial = state(110.0, 9.0, 0.0);
        let volume = std::f64::consts::PI / 16.0;
        assert_eq!(initial.linepack_kg(&n), Some(volume));
        let points = initial.pipes.get_mut("pipe").unwrap();
        points.push(points[1]);
        points[1].density_kg_m3 = 3.0;
        assert_eq!(initial.linepack_kg(&n), Some(2.0 * volume));
        initial
            .pipe_cell_density_kg_m3
            .insert("pipe".into(), vec![[1.0, 3.0], [7.0, 1.0]]);
        assert_eq!(initial.linepack_kg(&n), Some(3.0 * volume));
        let sides = initial.pipe_cell_density_kg_m3.get_mut("pipe").unwrap();
        sides[1][0] = f64::NAN;
        assert_eq!(initial.linepack_kg(&n), None);
        initial
            .pipe_cell_density_kg_m3
            .get_mut("pipe")
            .unwrap()
            .pop();
        assert_eq!(initial.linepack_kg(&n), None);
        initial.pipe_cell_density_kg_m3.clear();
        initial.pipes.clear();
        assert_eq!(initial.linepack_kg(&n), None);
    }

    #[test]
    fn supplied_state_without_inlet_flows_does_not_hide_missing_elements() {
        let mut initial = state(110.0, 9.0, 0.0);
        initial.element_inlet_flow_kg_s.clear();
        let mut balance = TransientBalance::new(&network(), 0.0, 6.0, &initial, None).unwrap();
        let mut partial = sample(1.0, 100.0, 0.0, false);
        partial
            .values
            .state
            .element_inlet_flow_kg_s
            .remove("station");
        balance.observe_accepted(&partial).unwrap();
        assert_eq!(
            balance
                .summary()
                .initial
                .element_inlet_flow_kg_s
                .coverage
                .missing,
            1
        );
        assert_eq!(
            balance
                .summary()
                .accepted
                .element_inlet_flow_kg_s
                .coverage
                .partial,
            1
        );
    }

    fn new_balance() -> TransientBalance {
        TransientBalance::new(&network(), 0.0, 6.0, &state(110.0, 9.0, 0.0), Some(40.0)).unwrap()
    }

    fn maximum(series: &ObservedExtrema) -> &Extremum {
        series.max.as_ref().unwrap()
    }

    fn bounded_balance() -> TransientBalance {
        let mut n = network();
        n.nodes[0].pressure_bounds_pa_abs = Bounds {
            min: Some(Pressure::from_pascals(90.0).unwrap()),
            max: Some(Pressure::from_pascals(110.0).unwrap()),
        };
        n.nodes[1].pressure_bounds_pa_abs.max = Some(Pressure::from_pascals(100.0).unwrap());
        n.nodes.reverse();
        TransientBalance::new(&n, 0.0, 6.0, &state(200.0, 9.0, 0.0), None).unwrap()
    }

    #[test]
    fn nodal_margins_distinguish_first_and_worst_violations_across_a_restart() {
        let mut balance = bounded_balance();
        assert_eq!(balance.summary().node_pressure_limits.minimum, None);
        // Equality is admissible. A non-published step then violates both nodes.
        balance
            .observe_accepted(&sample(1., 100., 0., true))
            .unwrap();
        let limits = &balance.summary().node_pressure_limits;
        assert_eq!(limits.minimum.as_ref().unwrap().margin_pa, 0.);
        assert_eq!(limits.first_violation, None);
        let mut first = sample(2., 105., 0., false);
        first.values.state.pressure_pa_abs.insert("a".into(), 89.);
        balance.observe_accepted(&first).unwrap();
        let mut balance = balance.resume();
        balance
            .observe_accepted_at(2., &sample(0., 999., 0., true))
            .unwrap();
        let mut worst = sample(1., 100., 0., false);
        worst.values.state.pressure_pa_abs.insert("a".into(), 80.);
        balance.observe_accepted_at(3., &worst).unwrap();
        balance.observe_accepted_at(4., &worst).unwrap();
        assert!(
            balance
                .observe_accepted(&sample(3., 999., 0., true))
                .is_err()
        );
        let limits = &balance.summary().node_pressure_limits;
        assert_eq!(limits.node_count, 2);
        assert_eq!(limits.bounded_nodes, 2);
        assert_eq!(limits.coverage.complete, 4);
        assert_eq!(limits.violated_steps, 3);
        assert_eq!(
            limits.first_violation,
            Some(PressureLimitObservation {
                node: "b".into(),
                bound: PressureBound::Max,
                boundary_pa_abs: 100.,
                pressure_pa_abs: 105.,
                margin_pa: -5.,
                time_s: 2.,
            })
        );
        assert_eq!(
            limits.minimum,
            Some(PressureLimitObservation {
                node: "a".into(),
                bound: PressureBound::Min,
                boundary_pa_abs: 90.,
                pressure_pa_abs: 80.,
                margin_pa: -10.,
                time_s: 3.,
            })
        );
    }

    #[test]
    fn nodal_limit_coverage_matches_ids_and_counts_partial_violations() {
        let mut balance = bounded_balance();
        let mut partial = sample(1., 102., 0., false);
        let values = &mut partial.values.state.pressure_pa_abs;
        values.remove("a");
        values.insert("unknown".into(), 999.);
        balance.observe_accepted(&partial).unwrap();
        let mut missing = sample(2., f64::NAN, 0., false);
        missing.values.state.pressure_pa_abs.insert("a".into(), 0.);
        balance.observe_accepted(&missing).unwrap();
        let mut tied = sample(3., 104., 0., true);
        tied.values.state.pressure_pa_abs.insert("a".into(), 86.);
        balance.observe_accepted(&tied).unwrap();
        let limits = &balance.summary().node_pressure_limits;
        assert_eq!(limits.coverage.complete, 1);
        assert_eq!(limits.coverage.partial, 1);
        assert_eq!(limits.coverage.missing, 1);
        assert_eq!(limits.violated_steps, 2);
        assert_eq!(limits.first_violation.as_ref().unwrap().node, "b");
        assert_eq!(limits.minimum.as_ref().unwrap().node, "a");
        assert_eq!(limits.minimum.as_ref().unwrap().margin_pa, -4.);
    }

    #[test]
    fn accepted_extrema_and_residuals_agree_in_detailed_and_reduced_runs() {
        let mut complete = new_balance();
        let mut reduced = new_balance();
        // This provisional rejection is visible to the fixture and never reaches the accepted
        // observer. Only the 2 s sample reaches the separate publication consumer.
        let trials = [
            (false, false, 1.0, 120.0, 100.0),
            (true, true, 2.0, 100.0, 2.0),
            (true, false, 3.0, 105.0, -3.0),
            (true, false, 4.0, 105.0, 1.0),
        ];
        let mut published = Vec::new();
        let mut accepted_pressures = Vec::new();
        for (accepted, publish, time, pressure, residual) in trials {
            let full = sample(time, pressure, residual, true);
            let on_demand = sample(time, pressure, residual, publish);
            if accepted {
                complete.observe_accepted(&full).unwrap();
                reduced.observe_accepted(&on_demand).unwrap();
                accepted_pressures.push(pressure);
            }
            if publish {
                published.push(time);
            }
        }

        let report = reduced.summary();
        assert_eq!(report, complete.summary());
        assert_eq!(published, [2.0]);
        assert_eq!(report.initial_time_s, 0.0);
        assert_eq!(report.requested_end_s, 6.0);
        assert_eq!(report.last_accepted_time_s, Some(4.0));
        assert!(!report.reached_requested_end());
        assert_eq!(report.accepted_steps, 3);
        assert_eq!(report.node_pressure_limits.bounded_nodes, 0);
        assert_eq!(report.node_pressure_limits.coverage.missing, 3);
        assert_eq!(report.node_pressure_limits.minimum, None);
        assert_eq!(maximum(&report.initial.node_pressure_pa_abs).value, 110.0);
        assert_eq!(maximum(&report.initial.linepack_kg).value, 40.0);
        assert_eq!(
            report
                .accepted
                .node_pressure_pa_abs
                .min
                .as_ref()
                .unwrap()
                .value,
            100.0
        );
        let pressure_max = maximum(&report.accepted.node_pressure_pa_abs);
        assert_eq!(
            pressure_max.value,
            accepted_pressures
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max)
        );
        assert_eq!(pressure_max.time_s, 3.0);
        assert_eq!(pressure_max.location, Location::Node("a".into()));
        assert_eq!(maximum(&report.accepted.element_inlet_flow_kg_s).value, 9.0);
        assert_eq!(maximum(&report.accepted.pipe_pressure_pa_abs).value, 105.0);
        assert_eq!(maximum(&report.accepted.pipe_flow_kg_s).value, 9.0);
        let outlet_max = maximum(&report.accepted.pipe_outlet_flow_kg_s);
        assert_eq!(outlet_max.value, 4.0);
        assert_eq!(
            outlet_max.location,
            Location::PipePoint {
                pipe_id: "pipe".into(),
                point_index: 1
            }
        );
        assert_eq!(maximum(&report.accepted.linepack_kg).value, 44.0);
        assert_eq!(report.accepted.node_pressure_pa_abs.coverage.complete, 3);
        assert_eq!(
            report.accepted.node_pressure_pa_abs.coverage.status(),
            CoverageStatus::Complete
        );
        assert_eq!(report.residual.coverage.complete, 3);
        assert_eq!(report.residual.signed_kg, Some(0.0));
        assert_eq!(report.residual.absolute_kg, Some(6.0));
        for series in [&report.station_margin, &report.station_outlet_flow_kg_s] {
            assert_eq!(series.coverage.status(), CoverageStatus::Unavailable);
            assert_eq!(series.coverage.missing, 3);
            assert_eq!(series.min, None);
            assert_eq!(series.max, None);
        }
    }

    #[test]
    fn restart_preserves_history_and_may_repeat_only_its_boundary() {
        let first = sample(2.0, 100.0, 2.0, true);
        let boundary = sample(3.0, 105.0, -3.0, false);
        let last = sample(4.0, 105.0, 1.0, false);
        let mut before_restart = new_balance();
        before_restart.observe_accepted(&first).unwrap();
        before_restart.observe_accepted(&boundary).unwrap();
        let mut continuous = before_restart.clone();
        continuous.observe_accepted(&last).unwrap();

        let mut resumed = before_restart.resume();
        // The restarted solver reports local times. In study time this is the same boundary.
        resumed
            .observe_accepted_at(3.0, &sample(0.0, 999.0, 200.0, true))
            .unwrap();
        assert!(matches!(
            resumed.observe_accepted(&boundary),
            Err(BalanceError::DuplicateTime { .. })
        ));
        resumed.observe_accepted_at(4.0, &last).unwrap();
        assert_eq!(resumed.summary(), continuous.summary());
    }

    #[test]
    fn absent_or_incomplete_series_are_reported_by_step() {
        let mut balance = new_balance();
        let complete = sample(2.0, 100.0, 2.0, true);
        let mut partial = sample(3.0, 105.0, -3.0, false);
        partial.values.state.pressure_pa_abs.remove("b");
        partial.values.state.pipes.get_mut("pipe").unwrap().pop();
        partial.values.linepack_balance_error_kg = f64::NAN;
        let mut missing = sample(4.0, 105.0, 1.0, false);
        missing.values.state.pressure_pa_abs.clear();
        missing.values.state.pipes.clear();
        for step in [&complete, &partial, &missing] {
            balance.observe_accepted(step).unwrap();
        }
        let report = balance.summary();
        assert_eq!(
            report.accepted.node_pressure_pa_abs.coverage,
            Coverage {
                complete: 1,
                partial: 1,
                missing: 1
            }
        );
        assert_eq!(
            report.accepted.node_pressure_pa_abs.coverage.status(),
            CoverageStatus::Partial
        );
        assert_eq!(report.accepted.pipe_pressure_pa_abs.coverage.partial, 1);
        assert_eq!(report.accepted.pipe_outlet_flow_kg_s.coverage.missing, 2);
        assert_eq!(maximum(&report.accepted.pipe_outlet_flow_kg_s).value, 2.0);
        assert_eq!(report.residual.coverage.missing, 1);
        assert_eq!(report.residual.signed_kg, Some(3.0));
        assert_eq!(report.residual.absolute_kg, Some(3.0));
    }

    #[test]
    fn empty_and_invalid_steps_leave_the_summary_unchanged() {
        assert!(matches!(
            TransientBalance::new(&network(), 6.0, 6.0, &state(110.0, 9.0, 0.0), None),
            Err(BalanceError::InvalidHorizon { .. })
        ));
        let mut balance = new_balance();
        assert_eq!(balance.summary().accepted_steps, 0);
        assert_eq!(balance.summary().last_accepted_time_s, None);
        assert_eq!(balance.summary().residual.signed_kg, None);
        assert_eq!(balance.summary().accepted.node_pressure_pa_abs.max, None);
        assert_eq!(
            balance
                .summary()
                .accepted
                .node_pressure_pa_abs
                .coverage
                .status(),
            CoverageStatus::Unavailable
        );
        balance
            .observe_accepted(&sample(2.0, 100.0, 2.0, false))
            .unwrap();
        let before = balance.summary().clone();
        for time in [f64::NAN, f64::INFINITY, -1.0, 1.0, 2.0, 7.0] {
            let result = balance.observe_accepted(&sample(time, 1000.0, 1000.0, false));
            assert!(result.is_err(), "unexpected acceptance at {time}");
            assert_eq!(balance.summary(), &before);
        }
        balance
            .observe_accepted(&sample(6.0, 100.0, 0.0, false))
            .unwrap();
        assert!(balance.summary().reached_requested_end());
    }
}
