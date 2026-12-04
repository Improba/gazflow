//! Compact-support cubic splines of pressure and two or three isothermal source recipes.

mod build;
mod validation;

use crate::gas::composition::{Component, Composition};
use crate::units::Temperature;

use super::{
    Fields, GridAxis, LocalTableValidation, TableDerivatives, TableError, TableSpec,
    TemperatureGrid,
};

pub(super) const PRESSURE_MIN: f64 = 1e5;
pub(super) const PRESSURE_MAX: f64 = 25e6;
pub(super) const PRESSURE_CELLS: usize = 120;
const CANONICAL_CELLS: usize = 64;
const REFINED_CELLS: usize = 96;
pub(super) const PRESSURE_SCALE: f64 = PRESSURE_CELLS as f64 / (PRESSURE_MAX - PRESSURE_MIN);
pub(super) const PRESSURE_CONTROLS: usize = PRESSURE_CELLS + 3;
const SUPPORT: usize = 4;
pub(super) const FIELDS: usize = 8;

#[derive(Debug)]
pub(super) struct LocalSimplex {
    // At fixed composition a spline stencil reads consecutive pressure controls.
    // Property-major storage keeps the fast Z query local to its own coefficients.
    controls: [Vec<f64>; FIELDS],
    binary: bool,
    fraction_axis: FractionAxis,
}

impl LocalSimplex {
    pub(super) fn pressure_axis() -> GridAxis {
        GridAxis {
            low: PRESSURE_MIN,
            high: PRESSURE_MAX,
            nodes: PRESSURE_CELLS + 1,
        }
    }

    pub(super) fn reference_sources() -> [Composition; 3] {
        [Component::Methane, Component::Hydrogen, Component::Nitrogen].map(Composition::pure)
    }

    pub(super) fn spec(
        temperature: Temperature,
        sources: &[Composition],
    ) -> Result<TableSpec, TableError> {
        if !(2..=3).contains(&sources.len()) {
            return Err(TableError::InvalidLocalSourceCount);
        }
        if !(250.0..=350.0).contains(&temperature.kelvin()) {
            return Err(TableError::UnsupportedLocalTemperature);
        }
        Ok(TableSpec {
            pressure: Self::pressure_axis(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: sources.to_vec(),
            // The local representation has no Bernstein degree.
            simplex_degree: 0,
        })
    }

    pub(super) fn new(
        spec: &TableSpec,
        temperature: Temperature,
    ) -> Result<(Self, LocalTableValidation), TableError> {
        let fraction_axis = FractionAxis::for_sources(&spec.sources);
        let local = Self {
            controls: build::controls(&spec.sources, temperature, fraction_axis)?,
            binary: spec.sources.len() == 2,
            fraction_axis,
        };
        let report = validation::check(&local, &spec.sources, temperature)?;
        Ok((local, report))
    }

    pub(super) fn fit_isothermal_slice(
        sources: &[Composition],
        temperature: Temperature,
        axis: FractionAxis,
    ) -> Result<[Vec<f64>; FIELDS], TableError> {
        build::controls(sources, temperature, axis)
    }

    pub(super) fn fraction_cells(&self) -> usize {
        self.fraction_axis.cells()
    }

    pub(super) fn values<const N: usize>(
        &self,
        pressure: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [f64; N] {
        if self.binary {
            let at = Location::<1, REFINED_CELLS>::new(pressure, fractions);
            fields.map(|field| self.value_at(&at, field))
        } else if matches!(self.fraction_axis, FractionAxis::Uniform) {
            let at = Location::<SUPPORT, CANONICAL_CELLS>::new(pressure, fractions);
            fields.map(|field| self.value_at(&at, field))
        } else {
            let at = Location::<SUPPORT, REFINED_CELLS>::new(pressure, fractions);
            fields.map(|field| self.value_at(&at, field))
        }
    }

    pub(super) fn hydraulics<const N: usize>(
        &self,
        pressure: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [(f64, TableDerivatives); N] {
        if self.binary {
            let at = Location::<1, REFINED_CELLS>::new(pressure, fractions);
            fields.map(|field| self.hydraulic_at(&at, field))
        } else if matches!(self.fraction_axis, FractionAxis::Uniform) {
            let at = Location::<SUPPORT, CANONICAL_CELLS>::new(pressure, fractions);
            fields.map(|field| self.hydraulic_at(&at, field))
        } else {
            let at = Location::<SUPPORT, REFINED_CELLS>::new(pressure, fractions);
            fields.map(|field| self.hydraulic_at(&at, field))
        }
    }

    pub(super) fn state(
        &self,
        pressure: f64,
        fractions: [f64; 3],
    ) -> (Fields, TableDerivatives, TableDerivatives) {
        if self.binary {
            self.state_at(Location::<1, REFINED_CELLS>::new(pressure, fractions))
        } else if matches!(self.fraction_axis, FractionAxis::Uniform) {
            self.state_at(Location::<SUPPORT, CANONICAL_CELLS>::new(
                pressure, fractions,
            ))
        } else {
            self.state_at(Location::<SUPPORT, REFINED_CELLS>::new(pressure, fractions))
        }
    }

    fn state_at<const Y: usize, const CELLS: usize>(
        &self,
        location: Location<Y, CELLS>,
    ) -> (Fields, TableDerivatives, TableDerivatives) {
        let (z, dz) = self.hydraulic_at(&location, 0);
        let (rho, drho) = self.hydraulic_at(&location, 1);
        let fields = std::array::from_fn(|field| match field {
            0 => z,
            1 => rho,
            _ => self.value_at(&location, field),
        });
        (fields, dz, drho)
    }

    #[inline]
    fn value_at<const Y: usize, const CELLS: usize>(
        &self,
        location: &Location<Y, CELLS>,
        field: usize,
    ) -> f64 {
        let controls = &self.controls[field];
        let [p0, p1, p2, p3] = location.p.map(|weights| weights[0]);
        let mut value = 0.0;
        for (iy, wy) in location.y.iter().enumerate() {
            let start = location.start + iy * (CELLS + 3) * PRESSURE_CONTROLS;
            let mut plane = 0.0;
            for (ix, wx) in location.x.iter().enumerate() {
                let offset = start + ix * PRESSURE_CONTROLS;
                let [a, b, c, d] = controls[offset..offset + SUPPORT] else {
                    unreachable!("a cubic stencil has four controls")
                };
                let row = a * p0 + b * p1 + c * p2 + d * p3;
                plane += wx[0] * row;
            }
            value += wy[0] * plane;
        }
        value
    }

    fn hydraulic_at<const Y: usize, const CELLS: usize>(
        &self,
        location: &Location<Y, CELLS>,
        field: usize,
    ) -> (f64, TableDerivatives) {
        let controls = &self.controls[field];
        let mut out = [0.0; 10];
        for (iy, wy) in location.y.iter().enumerate() {
            let start = location.start + iy * (CELLS + 3) * PRESSURE_CONTROLS;
            let mut plane = [0.0; 6];
            for (ix, wx) in location.x.iter().enumerate() {
                let offset = start + ix * PRESSURE_CONTROLS;
                let mut row = [0.0; 3];
                for (value, wp) in controls[offset..offset + SUPPORT].iter().zip(location.p) {
                    for d in 0..3 {
                        row[d] += value * wp[d];
                    }
                }
                plane[0] += wx[0] * row[0];
                plane[1] += wx[0] * row[1];
                plane[2] += wx[1] * row[0];
                plane[3] += wx[0] * row[2];
                plane[4] += wx[1] * row[1];
                plane[5] += wx[2] * row[0];
            }
            out[0] += wy[0] * plane[0];
            out[1] += wy[0] * plane[1];
            out[2] += wy[0] * plane[2];
            out[3] += wy[1] * plane[0];
            out[4] += wy[0] * plane[3];
            out[5] += wy[0] * plane[4];
            out[6] += wy[1] * plane[1];
            out[7] += wy[0] * plane[5];
            out[8] += wy[1] * plane[2];
            out[9] += wy[2] * plane[0];
        }
        let [value, p, x, y, pp, px, py, xx, xy, yy] = out;
        let [dx, dy] = if CELLS == CANONICAL_CELLS {
            [CELLS as f64; 2]
        } else {
            location.first
        };
        let [dxx, dyy] = if CELLS == CANONICAL_CELLS {
            [0.0; 2]
        } else {
            location.second
        };
        let xy = xy * dx * dy;
        (
            value,
            TableDerivatives {
                pressure: p * PRESSURE_SCALE,
                temperature: None,
                mixture: [x * dx, y * dy],
                pressure_pressure: pp * (PRESSURE_SCALE * PRESSURE_SCALE),
                pressure_temperature: None,
                temperature_temperature: None,
                pressure_mixture: [px * PRESSURE_SCALE * dx, py * PRESSURE_SCALE * dy],
                temperature_mixture: None,
                mixture_mixture: [[xx * dx * dx + x * dxx, xy], [xy, yy * dy * dy + y * dyy]],
            },
        )
    }
}

struct Location<const Y: usize, const CELLS: usize> {
    start: usize,
    p: [[f64; 3]; SUPPORT],
    x: [[f64; 3]; SUPPORT],
    y: [[f64; 3]; Y],
    first: [f64; 2],
    second: [f64; 2],
}

impl<const Y: usize, const CELLS: usize> Location<Y, CELLS> {
    #[inline]
    fn new(pressure: f64, fractions: [f64; 3]) -> Self {
        let (p0, p) = stencil::<true>((pressure - PRESSURE_MIN) * PRESSURE_SCALE, PRESSURE_CELLS);
        let [u, dx, dxx] = grid_derivatives::<CELLS>(fractions[1]);
        let [v, dy, dyy] = if Y == 1 {
            [0.0; 3]
        } else {
            grid_derivatives::<CELLS>(fractions[2])
        };
        let (x0, x) = stencil::<false>(u, CELLS);
        let (y0, weights) = if Y == 1 {
            (0, [[1.0, 0.0, 0.0]; SUPPORT])
        } else {
            stencil::<false>(v, CELLS)
        };
        let y = std::array::from_fn(|i| weights[i]);
        Self {
            start: (y0 * (CELLS + 3) + x0) * PRESSURE_CONTROLS + p0,
            p,
            x,
            y,
            first: [dx, dy],
            second: [dxx, dyy],
        }
    }
}

#[inline]
fn grid_derivatives<const CELLS: usize>(x: f64) -> [f64; 3] {
    let scale = CELLS as f64;
    if CELLS == CANONICAL_CELLS {
        [x * scale, scale, 0.0]
    } else {
        [
            FractionAxis::refined(x) * scale,
            (2.0 - 6.0 * x * (1.0 - x)) * scale,
            (12.0 * x - 6.0) * scale,
        ]
    }
}

/// A symmetric map from physical fractions to the normalized spline coordinate.
#[derive(Clone, Copy, Debug)]
pub(super) enum FractionAxis {
    Uniform,
    RefinedEdges,
}

impl FractionAxis {
    pub(super) fn for_sources(sources: &[Composition]) -> Self {
        if sources == LocalSimplex::reference_sources() {
            Self::Uniform
        } else {
            Self::RefinedEdges
        }
    }

    // Derivatives in units of spline cells per physical fraction.
    pub(super) fn grid_coordinates(self, fraction: f64) -> [f64; 3] {
        match self {
            Self::Uniform => grid_derivatives::<CANONICAL_CELLS>(fraction),
            Self::RefinedEdges => grid_derivatives::<REFINED_CELLS>(fraction),
        }
    }

    fn refined(fraction: f64) -> f64 {
        fraction + fraction * (1.0 - fraction) * (1.0 - 2.0 * fraction)
    }

    pub(super) fn cells(self) -> usize {
        match self {
            Self::Uniform => CANONICAL_CELLS,
            Self::RefinedEdges => REFINED_CELLS,
        }
    }

    pub(super) fn physical(self, coordinate: f64) -> f64 {
        if matches!(self, Self::Uniform) || coordinate == 0.0 || coordinate == 1.0 {
            return coordinate;
        }
        // Refinement is monotone and symmetric: f(1 - x) = 1 - f(x).
        let upper_half = coordinate > 0.5;
        let target = if upper_half {
            1.0 - coordinate
        } else {
            coordinate
        };
        let (mut lo, mut hi) = (0.0, 0.5);
        for _ in 0..53 {
            let mid = 0.5 * (lo + hi);
            if Self::refined(mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let fraction = 0.5 * (lo + hi);
        if upper_half { 1.0 - fraction } else { fraction }
    }
}

/// Cardinal cubic weights and their first and second derivatives in grid units.
#[inline]
fn stencil<const EXTEND: bool>(coordinate: f64, cells: usize) -> (usize, [[f64; 3]; SUPPORT]) {
    let cell = (coordinate as usize).min(cells - 1);
    let local = coordinate - cell as f64;
    let u = if EXTEND { local.clamp(0.0, 1.0) } else { local };
    let v = 1.0 - u;
    let u2 = u * u;
    let v2 = v * v;
    let mut basis = [
        [v2 * v / 6.0, -0.5 * v2, v],
        [
            (4.0 - 6.0 * u2 + 3.0 * u2 * u) / 6.0,
            1.5 * u2 - 2.0 * u,
            3.0 * u - 2.0,
        ],
        [
            (1.0 + 3.0 * u + 3.0 * u2 - 3.0 * u2 * u) / 6.0,
            -1.5 * u2 + u + 0.5,
            1.0 - 3.0 * u,
        ],
        [u2 * u / 6.0, 0.5 * u2, u],
    ];
    if EXTEND && local != u {
        let extension = local - u;
        for weights in &mut basis {
            weights[0] += extension * weights[1];
            weights[2] = 0.0;
        }
    }
    (cell, basis)
}
