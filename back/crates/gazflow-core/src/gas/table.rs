//! Cached cubic splines of gas properties and optional Bernstein interpolation on a source simplex.

use std::sync::Arc;

use serde::Serialize;
use thiserror::Error;

use super::composition::{COMPONENT_COUNT, Composition, MOLE_FRACTION_SUM_TOLERANCE};
use super::eos::{Eos, EosError, EosValues, Gerg2008};
use crate::real::{Dual, Dual2, Real};
use crate::result::EosEvaluation;
use crate::units::{Pressure, Temperature};

mod local;
mod simplex;
mod thermal;

use local::LocalSimplex;
use simplex::SimplexKernel;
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

    /// Caloric heat-capacity ratio and its first two pressure derivatives
    /// from the same interpolated cp and cv used in the published table state.
    pub(crate) fn caloric_ratio_pressure(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        source_fractions: &[f64],
    ) -> Result<[f64; 3], TableError> {
        let weights = self.check_point(temperature, source_fractions)?;
        let [(cp, dp), (cv, dv)] =
            self.interpolate_hydraulics(pressure.pascals(), temperature.kelvin(), weights, [2, 3]);
        if !(cp.is_finite() && cp > 0. && cv.is_finite() && cv > 0.) {
            return Err(TableError::InvalidState);
        }
        let ratio = cp / cv;
        let first = (dp.pressure - ratio * dv.pressure) / cv;
        let second =
            (dp.pressure_pressure - ratio * dv.pressure_pressure - 2. * first * dv.pressure) / cv;
        let result = [ratio, first, second];
        if result.into_iter().all(f64::is_finite) {
            Ok(result)
        } else {
            Err(TableError::InvalidState)
        }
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

/// On-demand cache of immutable tables for a single EOS instance.
pub struct GasTableCache<E> {
    eos: E,
    tables: Vec<Arc<GasTable>>,
}

impl<E: Eos> GasTableCache<E> {
    /// Constructs an empty cache. Every distinct specification is built at most once while cached.
    pub fn new(eos: E) -> Self {
        Self {
            eos,
            tables: Vec::new(),
        }
    }

    /// Looks up a table or captures a newly sampled immutable table.
    pub fn get_or_build(&mut self, spec: &TableSpec) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local.is_none() && table.local_thermal.is_none() && table.spec == *spec
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build(&self.eos, spec)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Selects direct evaluation before the study if more than three sources are active.
    /// A returned table stays fixed for the duration of a solve.
    pub fn for_study(&mut self, spec: &TableSpec) -> Result<Option<Arc<GasTable>>, TableError> {
        if spec.sources.len() > MAX_SOURCES {
            return Ok(None);
        }
        self.get_or_build(spec).map(Some)
    }

    /// Number of successfully constructed entries.
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// Whether this cache contains any entries.
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }
}

impl GasTableCache<Gerg2008> {
    /// Gets or builds the explicitly selected CH₄/H₂/N₂ table at this exact temperature.
    pub fn get_or_build_local_ternary_isothermal(
        &mut self,
        temperature: Temperature,
    ) -> Result<Arc<GasTable>, TableError> {
        self.get_or_build_local_isothermal(temperature, &LocalSimplex::reference_sources())
    }

    /// Gets or builds a calibrated local table by ordered source recipes and exact temperature.
    pub fn get_or_build_local_isothermal(
        &mut self,
        temperature: Temperature,
        sources: &[Composition],
    ) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local.is_some()
                && table.spec.temperature == TemperatureGrid::Isothermal(temperature)
                && table.spec.sources == sources
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build_local_isothermal(temperature, sources)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Gets or builds a calibrated local thermal table by ordered sources and temperature axis.
    pub fn get_or_build_local_thermal(
        &mut self,
        temperature: GridAxis,
        sources: &[Composition],
    ) -> Result<Arc<GasTable>, TableError> {
        if let Some(table) = self.tables.iter().find(|table| {
            table.local_thermal.is_some()
                && table.spec.temperature == TemperatureGrid::Thermal(temperature)
                && table.spec.sources == sources
        }) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(GasTable::build_local_thermal(temperature, sources)?);
        self.tables.push(Arc::clone(&table));
        Ok(table)
    }

    /// Selects and builds the GERG regime before a study starts, on the 1–250 bar axis.
    ///
    /// The default follows source count and temperature mode. Local calibration errors
    /// propagate to the caller, which can explicitly select another regime before solving.
    /// `None` on success denotes direct GERG evaluation.
    pub fn for_gerg_study(
        &mut self,
        sources: &[Composition],
        temperature: TemperatureGrid,
        requested: Option<EosEvaluation>,
    ) -> Result<Option<Arc<GasTable>>, TableError> {
        use EosEvaluation::*;
        let default = match (sources.len(), temperature) {
            (1, TemperatureGrid::Isothermal(_)) => PressureTable,
            (1, TemperatureGrid::Thermal(_)) => PressureTemperatureTable,
            (2, TemperatureGrid::Isothermal(_)) => LocalBinaryIsothermalTable,
            (3, TemperatureGrid::Isothermal(_)) => LocalTernaryIsothermalTable,
            (2..=3, TemperatureGrid::Thermal(_)) => CompositionTable,
            (4.., _) => Direct,
            _ => return Err(TableError::InvalidSimplex),
        };
        match (requested.unwrap_or(default), sources.len(), temperature) {
            (Direct, _, _) => Ok(None),
            (LocalBinaryIsothermalTable, 2, TemperatureGrid::Isothermal(t))
            | (LocalTernaryIsothermalTable, 3, TemperatureGrid::Isothermal(t)) => {
                self.get_or_build_local_isothermal(t, sources).map(Some)
            }
            (LocalBinaryThermalTable, 2, TemperatureGrid::Thermal(axis))
            | (LocalTernaryThermalTable, 3, TemperatureGrid::Thermal(axis)) => {
                self.get_or_build_local_thermal(axis, sources).map(Some)
            }
            (PressureTable, 1, TemperatureGrid::Isothermal(_))
            | (PressureTemperatureTable, 1, TemperatureGrid::Thermal(_))
            | (CompositionTable, 2..=3, _) => self
                .get_or_build(&TableSpec {
                    pressure: LocalSimplex::pressure_axis(),
                    temperature,
                    sources: sources.to_vec(),
                    simplex_degree: if sources.len() == 1 { 0 } else { 14 },
                })
                .map(Some),
            _ => Err(TableError::IncompatibleEvaluationRegime),
        }
    }
}

struct Stencil<R> {
    start: usize,
    weights: [R; 4],
    count: usize,
}

fn spline_basis<R: Real>(u: R) -> [R; 4] {
    let one = R::from_f64(1.0);
    let three = R::from_f64(3.0);
    let four = R::from_f64(4.0);
    let six = R::from_f64(6.0);
    let u2 = u * u;
    let u3 = u2 * u;
    [
        (one - u).powi(3) / six,
        (three * u3 - six * u2 + four) / six,
        (-three * u3 + three * u2 + three * u + one) / six,
        u3 / six,
    ]
}

fn sample_splines(
    eos: &(impl Eos + ?Sized),
    spec: &TableSpec,
    composition: &Composition,
) -> Result<Vec<Fields>, TableError> {
    let p = spec.pressure;
    let (nt, thermal) = match spec.temperature {
        TemperatureGrid::Isothermal(fixed) => (1, Err(fixed)),
        TemperatureGrid::Thermal(axis) => (axis.nodes, Ok(axis)),
    };
    let row_width = p.nodes + 2;
    let mut along_p = Vec::with_capacity(nt * row_width);
    for i in 0..nt {
        let temperature = match thermal {
            Ok(axis) => {
                Temperature::from_kelvin(axis.at(i)).map_err(|_| TableError::InvalidAxis)?
            }
            Err(fixed) => fixed,
        };
        let mut line = Vec::with_capacity(p.nodes);
        for j in 0..p.nodes {
            let pressure = Pressure::from_pascals(p.at(j)).map_err(|_| TableError::InvalidAxis)?;
            let v = eos.evaluate(pressure, temperature, composition)?.values;
            line.push([
                v.compressibility,
                v.density_kg_m3,
                v.cp_j_kg_k,
                v.cv_j_kg_k,
                v.joule_thomson_k_pa,
                v.speed_of_sound_m_s,
                v.isentrope_exponent,
                v.enthalpy_j_kg,
            ]);
        }
        along_p.extend(spline_controls(&line));
    }
    if thermal.is_err() {
        return Ok(along_p);
    }
    let mut along_t = vec![[0.0; 8]; (nt + 2) * row_width];
    for j in 0..row_width {
        let line: Vec<_> = (0..nt).map(|i| along_p[i * row_width + j]).collect();
        for (i, coefficient) in spline_controls(&line).into_iter().enumerate() {
            along_t[i * row_width + j] = coefficient;
        }
    }
    Ok(along_t)
}

fn spline_controls(values: &[Fields]) -> Vec<Fields> {
    let n = values.len();
    // The clamped end slopes below use the fourth-order five-point one-sided formula
    // (B. Fornberg, Math. Comput. 51, 1988, DOI 10.1090/S0025-5718-1988-0935077-0).
    // Slopes are multiplied by twice the grid step, as required by the end equations.
    let weights = [-25.0, 48.0, -36.0, 16.0, -3.0];
    let start: Fields = std::array::from_fn(|j| {
        weights
            .iter()
            .enumerate()
            .map(|(i, w)| w * values[i][j])
            .sum::<f64>()
            / 6.0
    });
    let end: Fields = std::array::from_fn(|j| {
        -weights
            .iter()
            .enumerate()
            .map(|(i, w)| w * values[n - 1 - i][j])
            .sum::<f64>()
            / 6.0
    });
    // f_i = (c_(i-1) + 4c_i + c_(i+1))/6, with ghost controls eliminated using the slopes.
    let mut upper = vec![0.0; n];
    let mut controls = vec![[0.0; 8]; n + 2];
    for i in 0..n {
        let lower = if i == n - 1 { 2.0 } else { 1.0 };
        let diagonal = if i == 0 {
            4.0
        } else {
            4.0 - lower * upper[i - 1]
        };
        upper[i] = if i == 0 {
            2.0 / diagonal
        } else {
            1.0 / diagonal
        };
        for j in 0..8 {
            let rhs = 6.0 * values[i][j]
                + if i == 0 {
                    start[j]
                } else if i == n - 1 {
                    -end[j]
                } else {
                    0.0
                };
            controls[i + 1][j] = (rhs - lower * controls[i][j]) / diagonal;
        }
    }
    for i in (0..n - 1).rev() {
        for j in 0..8 {
            controls[i + 1][j] -= upper[i] * controls[i + 2][j];
        }
    }
    for j in 0..8 {
        controls[0][j] = controls[2][j] - start[j];
        controls[n + 1][j] = controls[n - 1][j] + end[j];
    }
    controls
}

fn simplex_indices(k: usize, degree: u8) -> Vec<[u8; MAX_SOURCES]> {
    match k {
        1 => vec![[0, 0, 0]],
        2 => (0..=degree).map(|i| [degree - i, i, 0]).collect(),
        _ => (0..=degree)
            .flat_map(|i| (0..=degree - i).map(move |j| [degree - i - j, i, j]))
            .collect(),
    }
}

fn coordinates(index: [u8; MAX_SOURCES], degree: u8) -> [f64; MAX_SOURCES] {
    if degree == 0 {
        [1.0, 0.0, 0.0]
    } else {
        index.map(|i| f64::from(i) / f64::from(degree))
    }
}

fn combined_composition(
    sources: &[Composition],
    fractions: [f64; MAX_SOURCES],
) -> Result<Composition, TableError> {
    let fractions: [f64; COMPONENT_COUNT] = std::array::from_fn(|i| {
        sources
            .iter()
            .zip(fractions)
            .map(|(source, weight)| source.fractions()[i] * weight)
            .sum()
    });
    Composition::new(fractions).map_err(|_| TableError::InvalidFractions)
}

#[derive(Debug)]
struct BernsteinTerm {
    index: [u8; MAX_SOURCES],
    coefficient: f64,
}

impl BernsteinTerm {
    fn new(index: [u8; MAX_SOURCES], degree: u8) -> Self {
        fn factorial(value: u8) -> f64 {
            (1..=value).map(f64::from).product()
        }
        let coefficient = factorial(degree) / index.into_iter().map(factorial).product::<f64>();
        Self { index, coefficient }
    }

    fn evaluate(&self, coordinates: [f64; MAX_SOURCES]) -> f64 {
        self.index
            .into_iter()
            .zip(coordinates)
            .fold(self.coefficient, |value, (i, x)| {
                value * x.powi(i32::from(i))
            })
    }
}

fn fit_simplex(
    terms: &[BernsteinTerm],
    degree: u8,
    samples: &[Vec<Fields>],
) -> Result<Vec<Vec<Fields>>, TableError> {
    let n = terms.len();
    let mut augmented: Vec<Vec<f64>> = terms
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let weights = coordinates(point.index, degree);
            terms
                .iter()
                .map(|term| term.evaluate(weights))
                .chain((0..n).map(|j| if i == j { 1.0 } else { 0.0 }))
                .collect()
        })
        .collect();
    // Invert the small Bernstein collocation matrix once per table using partial pivoting.
    for c in 0..n {
        let pivot = (c..n)
            .max_by(|&i, &j| augmented[i][c].abs().total_cmp(&augmented[j][c].abs()))
            .unwrap();
        augmented.swap(c, pivot);
        let diagonal = augmented[c][c];
        if diagonal.abs() <= f64::EPSILON {
            return Err(TableError::SingularSimplex);
        }
        for v in &mut augmented[c][c..] {
            *v /= diagonal;
        }
        let pivot = augmented[c].clone();
        for (i, row) in augmented.iter_mut().enumerate() {
            if i == c {
                continue;
            }
            let factor = row[c];
            for (value, basis) in row[c..].iter_mut().zip(&pivot[c..]) {
                *value -= factor * basis;
            }
        }
    }
    let mut result = vec![vec![[0.0; 8]; samples[0].len()]; n];
    for (row, inverse) in result.iter_mut().zip(augmented) {
        for (&weight, source) in inverse[n..].iter().zip(samples) {
            for (coefficients, sample) in row.iter_mut().zip(source) {
                for (value, input) in coefficients.iter_mut().zip(sample) {
                    *value += weight * input;
                }
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod derivative_kernel_tests {
    use super::*;
    use crate::gas::composition::Component;
    use crate::gas::eos::Gerg2008;

    #[test]
    fn mixture_kernel_matches_dual_values_and_every_derivative_on_the_simplex() {
        let sources = [
            Composition::pure(Component::Methane),
            Composition::pure(Component::Hydrogen),
            Composition::pure(Component::Nitrogen),
        ];
        let iso = Temperature::from_kelvin(288.15).unwrap();
        let p_axis = GridAxis::new(1e5, 9e6, 6).unwrap();
        let t_axis = GridAxis::new(255.0, 340.0, 5).unwrap();
        for (n, degree, thermal) in [(2, 1, false), (2, 5, true), (3, 5, false), (3, 14, true)] {
            let table = GasTable::build(
                &Gerg2008,
                &TableSpec {
                    pressure: p_axis,
                    temperature: if thermal {
                        TemperatureGrid::Thermal(t_axis)
                    } else {
                        TemperatureGrid::Isothermal(iso)
                    },
                    sources: sources[..n].to_vec(),
                    simplex_degree: degree,
                },
            )
            .unwrap();
            let mixtures: &[[f64; 3]] = if n == 2 {
                &[
                    [1.0, 0.0, 0.0],
                    [1e-14, 1.0 - 1e-14, 0.0],
                    [0.17, 0.83, 0.0],
                    [0.0, 1.0, 0.0],
                ]
            } else {
                &[
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.37, 0.63],
                    [0.26, 0.0, 0.74],
                    [0.79, 0.21, 0.0],
                    [1e-14, 0.73, 0.27 - 1e-14],
                    [0.42, 0.23, 0.35],
                ]
            };
            for &fractions in mixtures {
                for (p, t) in [
                    (0.8e5, 254.0),
                    (1e5, 255.0),
                    (4.39e6, 302.5),
                    (9e6, 340.0),
                    (9.5e6, 351.0),
                ] {
                    let t = if thermal { t } else { iso.kelvin() };
                    let pressure = Dual2::<4>::variable(p, 0);
                    let temperature = Dual2::<4>::variable(t, 1);
                    let x1 = Dual2::variable(fractions[1], 2);
                    let x2 = if n == 3 {
                        Dual2::variable(fractions[2], 3)
                    } else {
                        Dual2::from_f64(0.0)
                    };
                    let x0 = Dual2::from_f64(fractions[0])
                        - (x1 - Dual2::from_f64(fractions[1]))
                        - (x2 - Dual2::from_f64(fractions[2]));
                    let expected = table.interpolate(pressure, temperature, [x0, x1, x2], [0, 1]);
                    let actual = table.interpolate_hydraulics(p, t, fractions, [0, 1]);
                    let scales = [1e6, 100.0, 1.0, 1.0];
                    let equal = |a: f64, b: f64, scale: f64| {
                        assert!(
                            ((a - b) * scale).abs() <= 2e-10 * (b * scale).abs().max(1.0),
                            "n={n} d={degree} x={fractions:?} p={p} t={t}: {a} vs {b} (scale {scale})"
                        );
                    };
                    for ((value, d), oracle) in actual.into_iter().zip(expected) {
                        equal(value, oracle.value(), 1.0);
                        let gradient = [
                            d.pressure,
                            d.temperature.unwrap_or(0.0),
                            d.mixture[0],
                            d.mixture[1],
                        ];
                        let tx = d.temperature_mixture.unwrap_or([0.0; 2]);
                        let hessian = [
                            [
                                d.pressure_pressure,
                                d.pressure_temperature.unwrap_or(0.0),
                                d.pressure_mixture[0],
                                d.pressure_mixture[1],
                            ],
                            [
                                d.pressure_temperature.unwrap_or(0.0),
                                d.temperature_temperature.unwrap_or(0.0),
                                tx[0],
                                tx[1],
                            ],
                            [
                                d.pressure_mixture[0],
                                tx[0],
                                d.mixture_mixture[0][0],
                                d.mixture_mixture[0][1],
                            ],
                            [
                                d.pressure_mixture[1],
                                tx[1],
                                d.mixture_mixture[1][0],
                                d.mixture_mixture[1][1],
                            ],
                        ];
                        assert_eq!(d.temperature.is_some(), thermal);
                        assert_eq!(d.pressure_temperature.is_some(), thermal);
                        assert_eq!(d.temperature_temperature.is_some(), thermal);
                        assert_eq!(d.temperature_mixture.is_some(), thermal);
                        for (i, &scale) in scales.iter().enumerate() {
                            equal(gradient[i], oracle.gradient()[i], scale);
                            for (j, &other_scale) in scales.iter().enumerate() {
                                equal(hessian[i][j], oracle.hessian()[i][j], scale * other_scale);
                            }
                        }
                    }
                    // Exercise the standalone scalar kernel for all eight properties.
                    let fields = [0, 1, 2, 3, 4, 5, 6, 7];
                    let primal = table.interpolate_values(p, t, fractions, fields);
                    for (value, oracle) in primal
                        .into_iter()
                        .zip(table.interpolate(p, t, fractions, fields))
                    {
                        equal(value, oracle, 1.0);
                    }
                }
            }
        }
    }

    #[test]
    fn hydraulic_density_preserves_the_full_tabulated_state_and_its_pressure_derivatives() {
        let t = Temperature::from_kelvin(288.15).unwrap();
        let spec = TableSpec {
            pressure: GridAxis::new(1e5, 1e7, 11).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![Composition::pure(Component::Methane)],
            simplex_degree: 0,
        };
        let table = GasTable::build(&Gerg2008, &spec).unwrap();
        for p in [1e5, 2.08e6, 3.456e6, 1e7] {
            let full = table
                .evaluate(Pressure::from_pascals(p).unwrap(), t, &[1.0])
                .unwrap();
            let value = table.density_at_pressure(p, t, &[1.0]).unwrap();
            let actual = table
                .density_at_pressure(Dual2::<1>::variable(p, 0), t, &[1.0])
                .unwrap();
            assert_eq!(actual.value(), full.values.density_kg_m3);
            assert_eq!(value, full.values.density_kg_m3);
            assert_eq!(actual.gradient()[0], full.density.pressure);
            assert_eq!(actual.hessian()[0][0], full.density.pressure_pressure);
        }
    }

    #[test]
    fn bicubic_tensor_derivatives_match_independent_dual_evaluation() {
        let spec = TableSpec {
            pressure: GridAxis::new(1e5, 1e7, 11).unwrap(),
            temperature: TemperatureGrid::Thermal(GridAxis::new(250.0, 350.0, 11).unwrap()),
            sources: vec![Composition::pure(Component::Methane)],
            simplex_degree: 0,
        };
        let table = GasTable::build(&Gerg2008, &spec).unwrap();
        for p in [5e4, 1e5, 2.08e6, 3.456e6, 1e7, 1.1e7] {
            for t in [240.0, 250.0, 275.32, 300.0, 350.0, 360.0] {
                let [dual] = table.interpolate(
                    Dual2::<2>::variable(p, 0),
                    Dual2::variable(t, 1),
                    [1.0, 0.0, 0.0].map(Dual2::from_f64),
                    [0],
                );
                let [(value, d)] = table.interpolate_hydraulics(p, t, [1.0, 0.0, 0.0], [0]);
                // Compare dimensionless derivatives in local coordinates to avoid
                // concealing small physical Hessians expressed per pascal squared.
                let dp = spec.pressure.width();
                let dt = 10.0;
                let calc = [
                    value,
                    d.pressure * dp,
                    d.temperature.unwrap() * dt,
                    d.pressure_pressure * dp * dp,
                    d.pressure_temperature.unwrap() * dp * dt,
                    d.temperature_temperature.unwrap() * dt * dt,
                ];
                let known = [
                    dual.value(),
                    dual.gradient()[0] * dp,
                    dual.gradient()[1] * dt,
                    dual.hessian()[0][0] * dp * dp,
                    dual.hessian()[0][1] * dp * dt,
                    dual.hessian()[1][1] * dt * dt,
                ];
                for (a, b) in calc.into_iter().zip(known) {
                    assert!((a - b).abs() < 2e-14, "{p} Pa {t} K: {a} versus {b}");
                }
            }
        }
    }
}
