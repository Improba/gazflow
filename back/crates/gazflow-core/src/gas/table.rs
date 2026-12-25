//! Cached cubic splines of gas properties and optional Bernstein interpolation on a source simplex.

use std::sync::Arc;

use serde::Serialize;
use thiserror::Error;

use super::composition::{COMPONENT_COUNT, Composition, MOLE_FRACTION_SUM_TOLERANCE};
use super::eos::{Eos, EosError, EosValues, Gerg2008};
use crate::real::{Dual, Dual2, Real};
use crate::result::EosEvaluation;
use crate::units::{Pressure, Temperature};

mod bernstein;
mod cache;
mod local;
mod simplex;
mod spline;
mod thermal;

pub use cache::GasTableCache;

use bernstein::*;
use local::LocalSimplex;
use simplex::SimplexKernel;
use spline::*;
use thermal::LocalThermal;

const MAX_SOURCES: usize = 3;
const MAX_DEGREE: u8 = 16;
const MAX_COEFFICIENTS: usize = 1_000_000;
type Fields = [f64; 8];

/// Errors that prevent construction or evaluation of a valid gas table.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum TableError {
    #[error("a spline axis needs at least five distinct positive finite points")]
    InvalidAxis,
    #[error(
        "a table supports one to three sources and a simplex degree from 1 through 16 for mixtures"
    )]
    InvalidSimplex,
    #[error("requested axes and simplex exceed the table memory limit")]
    TableTooLarge,
    #[error("requested source fractions are outside the table simplex")]
    InvalidFractions,
    #[error("temperature differs from the isothermal table reference")]
    TemperatureMismatch,
    #[error("the local isothermal table is available from 250 K through 350 K")]
    UnsupportedLocalTemperature,
    #[error("a local mixture table requires two or three ordered source recipes")]
    InvalidLocalSourceCount,
    #[error("the local thermal axis must lie within 250–350 K and have at most 51 nodes")]
    UnsupportedLocalThermalAxis,
    #[error(
        "GERG thermal table reference failed at {pressure_pa} Pa, {temperature_k} K, fractions {fractions:?}: {error}"
    )]
    LocalThermalReference {
        pressure_pa: f64,
        temperature_k: f64,
        fractions: [f64; 3],
        #[source]
        error: EosError,
    },
    #[error(
        "thermal table interpolated an unstable state at {pressure_pa} Pa, {temperature_k} K, fractions {fractions:?}"
    )]
    LocalThermalInterpolatedState {
        pressure_pa: f64,
        temperature_k: f64,
        fractions: [f64; 3],
    },
    #[error(
        "thermal table exceeded 1e-6 relative Z error at {pressure_pa} Pa, {temperature_k} K, fractions {fractions:?}: {relative_error}"
    )]
    LocalThermalAccuracy {
        pressure_pa: f64,
        temperature_k: f64,
        fractions: [f64; 3],
        relative_error: f64,
    },
    #[error("requested EOS evaluation regime does not match the source count and temperature mode")]
    IncompatibleEvaluationRegime,
    #[error(
        "GERG local table reference failed at {pressure_pa} Pa, fractions {fractions:?}: {error}"
    )]
    LocalReference {
        pressure_pa: f64,
        fractions: [f64; 3],
        #[source]
        error: EosError,
    },
    #[error(
        "local table interpolated an unstable state at {pressure_pa} Pa, fractions {fractions:?}"
    )]
    LocalInterpolatedState {
        pressure_pa: f64,
        fractions: [f64; 3],
    },
    #[error(
        "local table exceeded 1e-6 relative Z error at {pressure_pa} Pa, fractions {fractions:?}: {relative_error}"
    )]
    LocalAccuracy {
        pressure_pa: f64,
        fractions: [f64; 3],
        relative_error: f64,
    },
    #[error("the simplex collocation matrix is singular")]
    SingularSimplex,
    #[error("interpolated state has a nonfinite or unstable property")]
    InvalidState,
    #[error(transparent)]
    Eos(#[from] EosError),
}

/// Uniform sampling axis. Pressure is in Pa and temperature is in K.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GridAxis {
    low: f64,
    high: f64,
    nodes: usize,
}

impl GridAxis {
    /// Constructs an axis from its endpoints and node count (endpoints included).
    pub fn new(low: f64, high: f64, nodes: usize) -> Result<Self, TableError> {
        if low.is_finite() && high.is_finite() && low > 0.0 && high > low && nodes >= 5 {
            let axis = Self { low, high, nodes };
            if axis.at(1) > low {
                return Ok(axis);
            }
        }
        Err(TableError::InvalidAxis)
    }

    /// Endpoints of the calibrated interpolation domain, in the axis units.
    pub fn endpoints(self) -> [f64; 2] {
        [self.low, self.high]
    }

    /// Number of nodes, endpoints included.
    pub(crate) fn node_count(self) -> usize {
        self.nodes
    }

    /// Coordinate of one node.
    pub(crate) fn node(self, node: usize) -> f64 {
        self.at(node)
    }

    fn width(self) -> f64 {
        (self.high - self.low) / (self.nodes - 1) as f64
    }

    fn at(self, node: usize) -> f64 {
        if node == self.nodes - 1 {
            self.high
        } else {
            self.low + node as f64 * self.width()
        }
    }

    /// Cubic B-spline basis, first and second physical derivatives; the
    /// affine continuation uses the boundary basis and its physical tangent.
    fn differentiated_stencil(self, coordinate: f64) -> (usize, [[f64; 3]; 4]) {
        let step = self.width();
        let scaled = (coordinate - self.low) / step;
        let segment = (scaled.floor() as usize).min(self.nodes - 2);
        let local = scaled - segment as f64;
        let u = local.clamp(0.0, 1.0);
        let extension = coordinate < self.low || coordinate > self.high;
        let w = spline_basis(u);
        let v = 1.0 - u;
        let first = [
            -v * v / 2.0,
            1.5 * u * u - 2.0 * u,
            -1.5 * u * u + u + 0.5,
            0.5 * u * u,
        ];
        let second = [v, 3.0 * u - 2.0, 1.0 - 3.0 * u, u];
        let weights = std::array::from_fn(|i| {
            [
                w[i] + (local - u) * first[i],
                first[i] / step,
                if extension {
                    0.0
                } else {
                    second[i] / (step * step)
                },
            ]
        });
        (segment, weights)
    }

    fn stencil<R: Real>(self, coordinate: R) -> Stencil<R> {
        let last = self.nodes - 2;
        let scaled = (coordinate - R::from_f64(self.low)) / R::from_f64(self.width());
        let segment = (scaled.value().floor() as usize).min(last);
        let local = scaled - R::from_f64(segment as f64);
        let weights = if coordinate.value() < self.low || coordinate.value() > self.high {
            let upper = coordinate.value() > self.high;
            let endpoint = usize::from(upper);
            let u = R::from_f64(endpoint as f64);
            let offset = local - u;
            let derivative = if upper {
                [0.0, -0.5, 0.0, 0.5]
            } else {
                [-0.5, 0.0, 0.5, 0.0]
            };
            let values = spline_basis(u);
            std::array::from_fn(|i| values[i] + offset * R::from_f64(derivative[i]))
        } else {
            spline_basis(local)
        };
        Stencil {
            start: segment,
            weights,
            count: 4,
        }
    }
}

/// Temperature dependence of a table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TemperatureGrid {
    /// One temperature, with no tabulated temperature derivative.
    Isothermal(Temperature),
    /// A cubic spline along a temperature axis in kelvin.
    Thermal(GridAxis),
}

/// Full construction and cache key for one EOS table.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TableSpec {
    pub pressure: GridAxis,
    pub temperature: TemperatureGrid,
    pub sources: Vec<Composition>,
    /// Bernstein polynomial degree. Degree zero denotes a single source for
    /// the standard builder and an unused degree for the separate local spline.
    pub simplex_degree: u8,
}

/// Derivatives of one interpolated property. The last two coordinates are the
/// independent fractions of sources 1 and 2, using source 0 as the balance.
/// Unused mixture coordinates are zero. Isothermal tables have no temperature derivatives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableDerivatives {
    pub pressure: f64,
    pub temperature: Option<f64>,
    pub mixture: [f64; 2],
    pub pressure_pressure: f64,
    pub pressure_temperature: Option<f64>,
    pub temperature_temperature: Option<f64>,
    pub pressure_mixture: [f64; 2],
    pub temperature_mixture: Option<[f64; 2]>,
    pub mixture_mixture: [[f64; 2]; 2],
}

impl TableDerivatives {
    fn from_dual<const N: usize>(value: Dual2<N>, thermal: bool) -> (f64, Self) {
        let gradient = |i| value.gradient().get(i).copied().unwrap_or(0.0);
        let hessian = |i: usize, j: usize| {
            value
                .hessian()
                .get(i)
                .and_then(|row| row.get(j))
                .copied()
                .unwrap_or(0.0)
        };
        let derivatives = Self {
            pressure: gradient(0),
            temperature: thermal.then(|| gradient(1)),
            mixture: [gradient(2), gradient(3)],
            pressure_pressure: hessian(0, 0),
            pressure_temperature: thermal.then(|| hessian(0, 1)),
            temperature_temperature: thermal.then(|| hessian(1, 1)),
            pressure_mixture: [hessian(0, 2), hessian(0, 3)],
            temperature_mixture: thermal.then(|| [hessian(1, 2), hessian(1, 3)]),
            mixture_mixture: [
                [hessian(2, 2), hessian(2, 3)],
                [hessian(3, 2), hessian(3, 3)],
            ],
        };
        (value.value(), derivatives)
    }
}

/// One gas state and the pressure, temperature and composition derivatives of its hydraulic values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TablePoint {
    pub values: EosValues,
    pub compressibility: TableDerivatives,
    pub density: TableDerivatives,
}

/// Result of comparing a local table with GERG at independent states on its fitted domain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalTableValidation {
    pub probes: usize,
    pub max_relative_compressibility_error: f64,
}

/// An immutable gas table for one or more compositions.
#[derive(Debug)]
pub struct GasTable {
    source_eos: Option<super::eos::EosSpecification>,
    spec: TableSpec,
    #[cfg(test)]
    simplex: Vec<BernsteinTerm>,
    coefficients: Vec<Vec<Fields>>,
    mixture: Option<SimplexKernel>,
    local: Option<(LocalSimplex, LocalTableValidation)>,
    local_thermal: Option<(LocalThermal, LocalTableValidation)>,
    /// Thermal quantities at the reference temperature of a single-source isothermal table,
    /// built on first use by the thermal relaxation storage. Not part of the interpolant.
    thermal_row: std::sync::OnceLock<Option<super::thermal_row::ThermalRow>>,
}

/// A borrowed, single-source isothermal row. The gas closure validates
/// temperature and fractions before binding this immutable view.
#[derive(Clone, Copy)]
pub(crate) struct PressureSpline<'a> {
    axis: GridAxis,
    controls: &'a [Fields],
}

impl PressureSpline<'_> {
    /// Preserve the stencil and accumulation order of accumulate_grid.
    /// Both Dual and Dual2 use the same primal and first derivative rules.
    #[inline]
    fn density_row<R: Real>(self, pressure: R) -> R {
        let stencil = self.axis.stencil(pressure);
        let controls = &self.controls[stencil.start..stencil.start + 4];
        let mut rho = R::from_f64(0.0);
        for (weight, fields) in stencil.weights.into_iter().zip(controls) {
            let weight = R::from_f64(1.0) * weight;
            rho = rho + weight * R::from_f64(fields[1]);
        }
        rho
    }

    /// The caller requests at most one derivative. Compute the scalar slope
    /// before lifting it to the caller's lanes, just as in density_at_pressure.
    #[inline]
    pub(crate) fn density<R: Real>(self, pressure: R) -> Result<R, TableError> {
        debug_assert!(R::DERIVATIVE_ORDER < 2);
        let p = Pressure::from_pascals(pressure.value()).map_err(|_| TableError::InvalidState)?;
        let result = if R::DERIVATIVE_ORDER == 0 {
            R::from_f64(self.density_row(p.pascals()))
        } else {
            let rho = self.density_row(Dual::<1>::variable(p.pascals(), 0));
            pressure.map_unary(rho.value(), rho.gradient()[0], 0.0)
        };
        if !result.value().is_finite() || result.value() <= 0.0 {
            return Err(TableError::InvalidState);
        }
        Ok(result)
    }

    /// Diagnostics require all eight properties, including their stability
    /// checks. No derivative is consumed by a scalar diagnostic.
    #[inline]
    pub(crate) fn values(self, pressure: Pressure) -> Result<EosValues, TableError> {
        let stencil = self.axis.stencil(pressure.pascals());
        let controls = &self.controls[stencil.start..stencil.start + 4];
        let mut values = [0.0; 8];
        for (weight, fields) in stencil.weights.into_iter().zip(controls) {
            for (value, coefficient) in values.iter_mut().zip(fields) {
                *value += weight * coefficient;
            }
        }
        checked_values(values)
    }
}

impl GasTable {
    /// Samples an EOS and builds an immutable interpolant before solving.
    pub fn build(eos: &(impl Eos + ?Sized), spec: &TableSpec) -> Result<Self, TableError> {
        let k = spec.sources.len();
        let d = spec.simplex_degree;
        if !(1..=MAX_SOURCES).contains(&k)
            || (k == 1 && d != 0)
            || (k > 1 && !(1..=MAX_DEGREE).contains(&d))
        {
            return Err(TableError::InvalidSimplex);
        }
        let simplex = simplex_indices(k, d);
        let temperature_controls = match spec.temperature {
            TemperatureGrid::Isothermal(_) => 1,
            TemperatureGrid::Thermal(axis) => axis.nodes.saturating_add(2),
        };
        if simplex
            .len()
            .saturating_mul(temperature_controls)
            .saturating_mul(spec.pressure.nodes.saturating_add(2))
            > MAX_COEFFICIENTS
        {
            return Err(TableError::TableTooLarge);
        }

        let mut samples = Vec::with_capacity(simplex.len());
        for &index in &simplex {
            let weights = coordinates(index, d);
            let composition = combined_composition(&spec.sources, weights)?;
            samples.push(sample_splines(eos, spec, &composition)?);
        }
        let simplex: Vec<_> = simplex
            .into_iter()
            .map(|index| BernsteinTerm::new(index, d))
            .collect();
        let coefficients = if k == 1 {
            samples
        } else {
            fit_simplex(&simplex, d, &samples)?
        };
        let mixture =
            (k > 1).then(|| SimplexKernel::new(k, d, spec.pressure.nodes + 2, &coefficients));
        // The packed kernel owns the mixture coefficients. Retain the former
        // grid layout only in tests, to compare against the original Dual2 oracle.
        #[cfg(not(test))]
        let coefficients = if mixture.is_some() {
            Vec::new()
        } else {
            coefficients
        };
        Ok(Self {
            source_eos: eos.specification(),
            spec: spec.clone(),
            #[cfg(test)]
            simplex,
            coefficients,
            mixture,
            local: None,
            local_thermal: None,
            thermal_row: Default::default(),
        })
    }

    /// EOS and parameters sampled during construction.
    pub fn source_eos(&self) -> Option<super::eos::EosSpecification> {
        self.source_eos
    }

    /// The immutable table specification, including its axes and source recipes.
    pub fn specification(&self) -> &TableSpec {
        &self.spec
    }

    /// Thermal row of a single-source isothermal table at its temperature, built once with
    /// `eos`. `None` for other tables, or if the EOS failed at a node.
    pub(crate) fn thermal_row(
        &self,
        eos: &(impl Eos + ?Sized),
    ) -> Option<&super::thermal_row::ThermalRow> {
        let TemperatureGrid::Isothermal(temperature) = self.spec.temperature else {
            return None;
        };
        self.pressure_spline()?;
        self.thermal_row
            .get_or_init(|| {
                super::thermal_row::ThermalRow::build(
                    eos,
                    &self.spec.sources[0],
                    temperature,
                    self.spec.pressure,
                )
                .ok()
            })
            .as_ref()
    }

    pub(crate) fn pressure_spline(&self) -> Option<PressureSpline<'_>> {
        if self.spec.sources.len() != 1
            || !matches!(self.spec.temperature, TemperatureGrid::Isothermal(_))
            || self.local.is_some()
            || self.local_thermal.is_some()
            || self.mixture.is_some()
        {
            return None;
        }
        Some(PressureSpline {
            axis: self.spec.pressure,
            controls: &self.coefficients[0],
        })
    }

    /// Validated gas composition that the table evaluates at these source fractions.
    pub fn composition_at(
        &self,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<Composition, TableError> {
        let weights = self.check_point(temperature, source_fractions)?;
        combined_composition(&self.spec.sources, weights)
    }

    /// Explicit local GERG table for an isothermal CH₄/H₂/N₂ study.
    ///
    /// The query fractions follow that order. The grid has 64 cells per
    /// independent fraction and 120 pressure cells from 1 through 250 bar.
    /// A temperature outside 250–350 K is an error; this call never chooses
    /// a different representation on behalf of the caller.
    pub fn build_local_ternary_isothermal(temperature: Temperature) -> Result<Self, TableError> {
        Self::build_local_isothermal(temperature, &LocalSimplex::reference_sources())
    }

    /// Builds a local GERG table for two or three ordered source recipes at one temperature.
    ///
    /// The mesh covers 1 through 250 bar and accepts 250 through 350 K. Before returning
    /// the table, independent in-domain probes check the eight-property state and the
    /// relative error of Z against GERG. A failed probe is an error.
    pub fn build_local_isothermal(
        temperature: Temperature,
        sources: &[Composition],
    ) -> Result<Self, TableError> {
        let spec = LocalSimplex::spec(temperature, sources)?;
        Self::build_local(spec, temperature)
    }

    fn build_local(spec: TableSpec, temperature: Temperature) -> Result<Self, TableError> {
        let local = LocalSimplex::new(&spec, temperature)?;
        Ok(Self {
            source_eos: Gerg2008.specification(),
            spec,
            #[cfg(test)]
            simplex: Vec::new(),
            coefficients: Vec::new(),
            mixture: None,
            local: Some(local),
            local_thermal: None,
            thermal_row: Default::default(),
        })
    }

    /// Builds a local thermal table for two or three ordered GERG source recipes.
    ///
    /// The temperature axis must lie within 250–350 K. Construction rejects a
    /// failed off-node calibration without changing representation.
    pub fn build_local_thermal(
        temperature: GridAxis,
        sources: &[Composition],
    ) -> Result<Self, TableError> {
        let spec = LocalThermal::spec(temperature, sources)?;
        let local_thermal = LocalThermal::new(&spec, temperature)?;
        Ok(Self {
            source_eos: Gerg2008.specification(),
            spec,
            #[cfg(test)]
            simplex: Vec::new(),
            coefficients: Vec::new(),
            mixture: None,
            local: None,
            local_thermal: Some(local_thermal),
            thermal_row: Default::default(),
        })
    }

    /// The number of cells per fraction axis of the explicitly selected local table.
    pub fn local_fraction_cells(&self) -> Option<usize> {
        self.local
            .as_ref()
            .map(|(table, _)| table.fraction_cells())
            .or_else(|| {
                self.local_thermal
                    .as_ref()
                    .map(|(table, _)| table.fraction_cells())
            })
    }

    /// Number of resident spline coefficient bytes in a local thermal table.
    pub fn local_thermal_coefficient_bytes(&self) -> Option<usize> {
        self.local_thermal
            .as_ref()
            .map(|(table, _)| table.coefficient_bytes())
    }

    /// Independent, in-domain calibration of a successfully built local table.
    pub fn local_validation(&self) -> Option<LocalTableValidation> {
        self.local
            .as_ref()
            .map(|(_, report)| *report)
            .or_else(|| self.local_thermal.as_ref().map(|(_, report)| *report))
    }

    /// Table regime for `ModelStamp`.
    pub fn evaluation(&self) -> EosEvaluation {
        if self.local_thermal.is_some() {
            if self.spec.sources.len() == 2 {
                EosEvaluation::LocalBinaryThermalTable
            } else {
                EosEvaluation::LocalTernaryThermalTable
            }
        } else if self.local.is_some() {
            if self.spec.sources.len() == 2 {
                EosEvaluation::LocalBinaryIsothermalTable
            } else {
                EosEvaluation::LocalTernaryIsothermalTable
            }
        } else if self.spec.sources.len() > 1 {
            EosEvaluation::CompositionTable
        } else if matches!(self.spec.temperature, TemperatureGrid::Thermal(_)) {
            EosEvaluation::PressureTemperatureTable
        } else {
            EosEvaluation::PressureTable
        }
    }

    /// Evaluates properties and analytic derivatives of the interpolant at this point.
    /// The table is extended with the tangent along each thermal axis outside its fitted range.
    pub fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<TablePoint, TableError> {
        let weights = self.check_point(temperature, source_fractions)?;
        let pressure = pressure.pascals();
        let temperature = temperature.kelvin();
        if let Some((local, _)) = &self.local {
            let (fields, compressibility, density) = local.state(pressure, weights);
            return Ok(TablePoint {
                values: checked_values(fields)?,
                compressibility,
                density,
            });
        }
        if let Some((local, _)) = &self.local_thermal {
            let (fields, compressibility, density) = local.state(pressure, temperature, weights);
            return Ok(TablePoint {
                values: checked_values(fields)?,
                compressibility,
                density,
            });
        }
        let fields =
            self.interpolate_values(pressure, temperature, weights, [0, 1, 2, 3, 4, 5, 6, 7]);
        let values = checked_values(fields)?;
        let [(_, compressibility), (_, density)] =
            self.interpolate_hydraulics(pressure, temperature, weights, [0, 1]);
        Ok(TablePoint {
            values,
            compressibility,
            density,
        })
    }

    /// The interpolated density and its pressure derivatives, without evaluating caloric fields.
    pub(crate) fn density_at_pressure<R: Real>(
        &self,
        pressure: R,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<R, TableError> {
        let p = Pressure::from_pascals(pressure.value()).map_err(|_| TableError::InvalidState)?;
        let weights = self.check_point(temperature, source_fractions)?;
        let (p, t) = (p.pascals(), temperature.kelvin());
        let local = self.local.is_some() || self.local_thermal.is_some();
        let hydraulic = (local || R::DERIVATIVE_ORDER > 0)
            .then(|| self.interpolate_hydraulics(p, t, weights, [1])[0]);
        let density = if local {
            hydraulic.expect("local table density").0
        } else {
            self.interpolate_values(p, t, weights, [1])[0]
        };
        if !density.is_finite() || density <= 0.0 {
            return Err(TableError::InvalidState);
        }
        Ok(hydraulic.map_or_else(
            || R::from_f64(density),
            |(_, slope)| pressure.map_unary(density, slope.pressure, slope.pressure_pressure),
        ))
    }

    /// Density, isentropic exponent and enthalpy with derivatives of this interpolant.
    pub(crate) fn station_properties<R: Real>(
        &self,
        pressure: R,
        temperature: R,
        source_fractions: &[f64],
    ) -> Result<[R; 3], TableError> {
        let t =
            Temperature::from_kelvin(temperature.value()).map_err(|_| TableError::InvalidState)?;
        let weights = self.check_point(t, source_fractions)?;
        let (p, t) = (pressure.value(), t.kelvin());
        let points = self.interpolate_hydraulics(p, t, weights, [1, 6, 7]);
        if !(points[0].0 > 0.
            && points[1].0 > 0.
            && points.iter().all(|(value, _)| value.is_finite()))
        {
            return Err(TableError::InvalidState);
        }
        Ok(points.map(|(value, d)| {
            let pt = d.pressure_temperature.unwrap_or(0.);
            R::compose_external(
                value,
                &[d.pressure, d.temperature.unwrap_or(0.)],
                &[
                    [d.pressure_pressure, pt],
                    [pt, d.temperature_temperature.unwrap_or(0.)],
                ],
                &[pressure, temperature],
            )
        }))
    }

    fn interpolate_hydraulics<const N: usize>(
        &self,
        pressure: f64,
        temperature: f64,
        weights: [f64; MAX_SOURCES],
        fields: [usize; N],
    ) -> [(f64, TableDerivatives); N] {
        if let Some((local, _)) = &self.local {
            return local.hydraulics(pressure, weights, fields);
        }
        if let Some((local, _)) = &self.local_thermal {
            return local.hydraulics(pressure, temperature, weights, fields);
        }
        let thermal = matches!(self.spec.temperature, TemperatureGrid::Thermal(_));
        if self.spec.sources.len() == 1 {
            if thermal {
                let TemperatureGrid::Thermal(t_axis) = self.spec.temperature else {
                    unreachable!()
                };
                let (p0, bp) = self.spec.pressure.differentiated_stencil(pressure);
                let (t0, bt) = t_axis.differentiated_stencil(temperature);
                let stride = self.spec.pressure.nodes + 2;
                return fields.map(|field| {
                    let mut values = [0.0; 6];
                    for (i, t) in bt.iter().enumerate() {
                        let offset = (t0 + i) * stride + p0;
                        let mut row = [0.0; 3];
                        for (j, p) in bp.iter().enumerate() {
                            let coefficient = self.coefficients[0][offset + j][field];
                            for k in 0..3 {
                                row[k] += p[k] * coefficient;
                            }
                        }
                        values[0] += t[0] * row[0];
                        values[1] += t[0] * row[1];
                        values[2] += t[1] * row[0];
                        values[3] += t[0] * row[2];
                        values[4] += t[1] * row[1];
                        values[5] += t[2] * row[0];
                    }
                    let [z, dp, dt, dpp, dpt, dtt] = values;
                    (
                        z,
                        TableDerivatives {
                            pressure: dp,
                            temperature: Some(dt),
                            pressure_pressure: dpp,
                            pressure_temperature: Some(dpt),
                            temperature_temperature: Some(dtt),
                            mixture: [0.0; 2],
                            pressure_mixture: [0.0; 2],
                            temperature_mixture: Some([0.0; 2]),
                            mixture_mixture: [[0.0; 2]; 2],
                        },
                    )
                });
            }
            return self
                .interpolate(
                    Dual2::<1>::variable(pressure, 0),
                    Dual2::from_f64(temperature),
                    weights.map(Dual2::from_f64),
                    fields,
                )
                .map(|value| TableDerivatives::from_dual(value, false));
        }

        self.mixture.as_ref().unwrap().hydraulics(
            self.spec.pressure,
            self.thermal_axis(),
            pressure,
            temperature,
            weights,
            fields,
        )
    }

    fn interpolate_values<const N: usize>(
        &self,
        pressure: f64,
        temperature: f64,
        fractions: [f64; MAX_SOURCES],
        fields: [usize; N],
    ) -> [f64; N] {
        if let Some((local, _)) = &self.local {
            local.values(pressure, fractions, fields)
        } else if let Some((local, _)) = &self.local_thermal {
            local.values(pressure, temperature, fractions, fields)
        } else if let Some(mixture) = &self.mixture {
            mixture.values(
                self.spec.pressure,
                self.thermal_axis(),
                pressure,
                temperature,
                fractions,
                fields,
            )
        } else {
            self.interpolate(pressure, temperature, fractions, fields)
        }
    }

    fn thermal_axis(&self) -> Option<GridAxis> {
        match self.spec.temperature {
            TemperatureGrid::Isothermal(_) => None,
            TemperatureGrid::Thermal(axis) => Some(axis),
        }
    }

    /// Evaluates compressibility and the exact gradient and Hessian of its table interpolant.
    pub fn compressibility_with_derivatives(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<(f64, TableDerivatives), TableError> {
        let weights = self.check_point(temperature, source_fractions)?;
        let [(z, derivatives)] =
            self.interpolate_hydraulics(pressure.pascals(), temperature.kelvin(), weights, [0]);
        if !z.is_finite() || z <= 0.0 {
            return Err(TableError::InvalidState);
        }
        Ok((z, derivatives))
    }

    /// Evaluates the table's compressibility alone without constructing derivative lanes.
    pub fn compressibility(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<f64, TableError> {
        let weights = self.check_point(temperature, source_fractions)?;
        let [z] = self.interpolate_values(pressure.pascals(), temperature.kelvin(), weights, [0]);
        if !z.is_finite() || z <= 0.0 {
            return Err(TableError::InvalidState);
        }
        Ok(z)
    }

    fn check_point(
        &self,
        temperature: Temperature,
        fractions: &[f64],
    ) -> Result<[f64; MAX_SOURCES], TableError> {
        if let TemperatureGrid::Isothermal(fixed) = self.spec.temperature
            && fixed != temperature
        {
            return Err(TableError::TemperatureMismatch);
        }
        if fractions.len() != self.spec.sources.len()
            || fractions.iter().any(|x| !(0.0..=1.0).contains(x))
            || (fractions.iter().sum::<f64>() - 1.0).abs() > MOLE_FRACTION_SUM_TOLERANCE
        {
            return Err(TableError::InvalidFractions);
        }
        let mut result = [0.0; MAX_SOURCES];
        result[..fractions.len()].copy_from_slice(fractions);
        Ok(result)
    }

    fn interpolate<R: Real, const N: usize>(
        &self,
        pressure: R,
        temperature: R,
        _fractions: [R; MAX_SOURCES],
        fields: [usize; N],
    ) -> [R; N] {
        let zero = R::from_f64(0.0);
        let p = self.spec.pressure.stencil(pressure);
        let t = match self.spec.temperature {
            TemperatureGrid::Isothermal(_) => Stencil {
                start: 0,
                weights: [R::from_f64(1.0), zero, zero, zero],
                count: 1,
            },
            TemperatureGrid::Thermal(axis) => axis.stencil(temperature),
        };
        let mut result = [zero; N];
        #[cfg(test)]
        if self.spec.simplex_degree > 0 {
            let degree = usize::from(self.spec.simplex_degree);
            // Powers are shared by all basis terms and stay defined at simplex faces.
            let powers = _fractions.map(|fraction| {
                let mut powers = [R::from_f64(1.0); MAX_DEGREE as usize + 1];
                for exponent in 1..=degree {
                    powers[exponent] = powers[exponent - 1] * fraction;
                }
                powers
            });
            for (term, grid) in self.simplex.iter().zip(&self.coefficients) {
                let [a, b, c] = term.index.map(usize::from);
                let weight = powers[0][a] * powers[1][b] * powers[2][c];
                let weight = weight * R::from_f64(term.coefficient);
                self.accumulate_grid(&mut result, fields, &p, &t, weight, grid);
            }
            return result;
        }
        self.accumulate_grid(
            &mut result,
            fields,
            &p,
            &t,
            R::from_f64(1.0),
            &self.coefficients[0],
        );
        result
    }

    fn accumulate_grid<R: Real, const N: usize>(
        &self,
        result: &mut [R; N],
        fields: [usize; N],
        pressure: &Stencil<R>,
        temperature: &Stencil<R>,
        fraction_weight: R,
        grid: &[Fields],
    ) {
        let row_width = self.spec.pressure.nodes + 2;
        for i in 0..temperature.count {
            let offset = (temperature.start + i) * row_width + pressure.start;
            let thermal_weight = fraction_weight * temperature.weights[i];
            for j in 0..pressure.count {
                let weight = thermal_weight * pressure.weights[j];
                for (value, field) in result.iter_mut().zip(fields) {
                    *value = *value + weight * R::from_f64(grid[offset + j][field]);
                }
            }
        }
    }
}

fn checked_values(fields: Fields) -> Result<EosValues, TableError> {
    let [
        compressibility,
        density_kg_m3,
        cp_j_kg_k,
        cv_j_kg_k,
        joule_thomson_k_pa,
        speed_of_sound_m_s,
        isentrope_exponent,
        enthalpy_j_kg,
    ] = fields;
    if !fields.into_iter().all(f64::is_finite)
        || [
            compressibility,
            density_kg_m3,
            cp_j_kg_k,
            cv_j_kg_k,
            speed_of_sound_m_s,
            isentrope_exponent,
        ]
        .into_iter()
        .any(|value| value <= 0.0)
    {
        return Err(TableError::InvalidState);
    }
    Ok(EosValues {
        compressibility,
        density_kg_m3,
        cp_j_kg_k,
        cv_j_kg_k,
        joule_thomson_k_pa,
        speed_of_sound_m_s,
        isentrope_exponent,
        enthalpy_j_kg,
    })
}

#[cfg(test)]
mod derivative_kernel_tests;
