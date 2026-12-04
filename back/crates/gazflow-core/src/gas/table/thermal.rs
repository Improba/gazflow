//! Compact tensor splines of pressure, temperature and ordered mixture fractions.

mod build;
mod kernel;
mod validation;

use super::local::{FIELDS, FractionAxis, LocalSimplex, PRESSURE_CONTROLS};
use super::{
    Fields, GridAxis, LocalTableValidation, TableDerivatives, TableError, TableSpec,
    TemperatureGrid,
};
use crate::gas::composition::Composition;

const MAX_TEMPERATURE_NODES: usize = 51;
const MAX_RESIDENT_BYTES: usize = 2 * 1024 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct LocalThermal {
    fields: [Vec<f64>; FIELDS],
    row_starts: Vec<usize>,
    axis: FractionAxis,
    pressure: GridAxis,
    temperature: GridAxis,
    binary: bool,
}

impl LocalThermal {
    pub(super) fn spec(
        temperature: GridAxis,
        sources: &[Composition],
    ) -> Result<TableSpec, TableError> {
        if !(2..=3).contains(&sources.len()) {
            return Err(TableError::InvalidLocalSourceCount);
        }
        if temperature.low < 250.0
            || temperature.high > 350.0
            || temperature.nodes > MAX_TEMPERATURE_NODES
        {
            return Err(TableError::UnsupportedLocalThermalAxis);
        }
        Ok(TableSpec {
            pressure: LocalSimplex::pressure_axis(),
            temperature: TemperatureGrid::Thermal(temperature),
            sources: sources.to_vec(),
            simplex_degree: 0,
        })
    }

    pub(super) fn new(
        spec: &TableSpec,
        temperature: GridAxis,
    ) -> Result<(Self, LocalTableValidation), TableError> {
        let axis = FractionAxis::for_sources(&spec.sources);
        let binary = spec.sources.len() == 2;
        let (fields, row_starts) = build::controls(&spec.sources, temperature, axis, binary)?;
        let local = Self {
            fields,
            row_starts,
            axis,
            pressure: spec.pressure,
            temperature,
            binary,
        };
        let report = validation::check(&local, &spec.sources)?;
        Ok((local, report))
    }

    pub(super) fn fraction_cells(&self) -> usize {
        self.axis.cells()
    }

    pub(super) fn coefficient_bytes(&self) -> usize {
        self.fields
            .iter()
            .map(|field| field.len() * size_of::<f64>())
            .sum()
    }

    fn location<const Y: usize>(
        &self,
        pressure: f64,
        temperature: f64,
        fractions: [f64; 3],
    ) -> Location<Y> {
        let (pi, ps, p) = axis_stencil(self.pressure, pressure);
        let (ti, ts, t) = axis_stencil(self.temperature, temperature);
        let (xi, dx, dxx, x) = fraction_stencil(self.axis, fractions[1]);
        let (yi, dy, dyy, y) = if Y == 1 {
            (0, 0.0, 0.0, [[1.0, 0.0, 0.0]; 4])
        } else {
            fraction_stencil(self.axis, fractions[2])
        };
        let y = std::array::from_fn(|i| y[i]);
        let t_stride = PRESSURE_CONTROLS;
        let x_stride = (self.temperature.nodes + 2) * t_stride;
        let base = xi * x_stride + ti * t_stride + pi;
        Location {
            row: std::array::from_fn(|i| self.row_starts[yi + i] + base),
            x_stride,
            t_stride,
            p,
            t,
            x,
            y,
            ps,
            ts,
            dx,
            dxx,
            dy,
            dyy,
        }
    }

    pub(super) fn values<const N: usize>(
        &self,
        p: f64,
        t: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [f64; N] {
        if self.binary {
            self.values_at(self.location::<1>(p, t, fractions), fields)
        } else {
            self.values_at(self.location::<4>(p, t, fractions), fields)
        }
    }

    fn values_at<const Y: usize, const N: usize>(
        &self,
        at: Location<Y>,
        fields: [usize; N],
    ) -> [f64; N] {
        let mut stencil = at.stencil(&[]);
        fields.map(|i| {
            stencil.coefficients = &self.fields[i];
            kernel::value(&stencil)
        })
    }

    pub(super) fn hydraulics<const N: usize>(
        &self,
        p: f64,
        t: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [(f64, TableDerivatives); N] {
        if self.binary {
            let at = self.location::<1>(p, t, fractions);
            fields.map(|i| at.derivatives(&self.fields[i]))
        } else {
            let at = self.location::<4>(p, t, fractions);
            fields.map(|i| at.derivatives(&self.fields[i]))
        }
    }

    pub(super) fn state(
        &self,
        p: f64,
        t: f64,
        fractions: [f64; 3],
    ) -> (Fields, TableDerivatives, TableDerivatives) {
        if self.binary {
            self.complete(self.location::<1>(p, t, fractions))
        } else {
            self.complete(self.location::<4>(p, t, fractions))
        }
    }

    fn complete<const Y: usize>(
        &self,
        at: Location<Y>,
    ) -> (Fields, TableDerivatives, TableDerivatives) {
        let mut stencil = at.stencil(&self.fields[0]);
        let (z, dz) = at.scale(kernel::evaluate(&stencil));
        stencil.coefficients = &self.fields[1];
        let (rho, drho) = at.scale(kernel::evaluate(&stencil));
        let fields = std::array::from_fn(|i| match i {
            0 => z,
            1 => rho,
            _ => {
                stencil.coefficients = &self.fields[i];
                kernel::value(&stencil)
            }
        });
        (fields, dz, drho)
    }
}

struct Location<const Y: usize> {
    row: [usize; Y],
    x_stride: usize,
    t_stride: usize,
    p: kernel::AxisWeights,
    t: kernel::AxisWeights,
    x: kernel::AxisWeights,
    y: [[f64; 3]; Y],
    ps: f64,
    ts: f64,
    dx: f64,
    dxx: f64,
    dy: f64,
    dyy: f64,
}

impl<const Y: usize> Location<Y> {
    #[inline]
    fn stencil<'a>(&self, coefficients: &'a [f64]) -> kernel::Stencil<'a, Y> {
        kernel::Stencil {
            coefficients,
            row: self.row,
            x_stride: self.x_stride,
            t_stride: self.t_stride,
            p: self.p,
            t: self.t,
            x: self.x,
            y: self.y,
        }
    }

    fn derivatives(&self, coefficients: &[f64]) -> (f64, TableDerivatives) {
        self.scale(kernel::evaluate(&self.stencil(coefficients)))
    }

    fn scale(
        &self,
        [z, p, t, x, y, pp, pt, px, py, tt, tx, ty, xx, xy, yy]: kernel::Jet,
    ) -> (f64, TableDerivatives) {
        let (ps, ts, dx, dy) = (self.ps, self.ts, self.dx, self.dy);
        let xy = xy * dx * dy;
        (
            z,
            TableDerivatives {
                pressure: p * ps,
                temperature: Some(t * ts),
                mixture: [x * dx, y * dy],
                pressure_pressure: pp * ps * ps,
                pressure_temperature: Some(pt * ps * ts),
                temperature_temperature: Some(tt * ts * ts),
                pressure_mixture: [px * ps * dx, py * ps * dy],
                temperature_mixture: Some([tx * ts * dx, ty * ts * dy]),
                mixture_mixture: [
                    [xx * dx * dx + x * self.dxx, xy],
                    [xy, yy * dy * dy + y * self.dyy],
                ],
            },
        )
    }
}

#[inline]
fn axis_stencil(axis: GridAxis, value: f64) -> (usize, f64, kernel::AxisWeights) {
    let last = axis.nodes - 2;
    let scale = (axis.nodes - 1) as f64 / (axis.high - axis.low);
    let scaled = (value - axis.low) * scale;
    let cell = (scaled as usize).min(last);
    let local = scaled - cell as f64;
    let fraction = local.clamp(0.0, 1.0);
    let weights = if value < axis.low || value > axis.high {
        kernel::cubic(fraction, local - fraction).map(|[value, first, _]| [value, first, 0.0])
    } else {
        kernel::cubic(fraction, 0.0)
    };
    (cell, scale, weights)
}

#[inline]
fn fraction_stencil(axis: FractionAxis, fraction: f64) -> (usize, f64, f64, kernel::AxisWeights) {
    let [scaled, first, second] = axis.grid_coordinates(fraction);
    let cell = (scaled as usize).min(axis.cells() - 1);
    let fraction = scaled - cell as f64;
    (cell, first, second, kernel::cubic(fraction, 0.0))
}
