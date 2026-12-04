//! Compact-support cubic spline for the fixed GERG methane/hydrogen/nitrogen ternary.

mod build;

use crate::gas::composition::{Component, Composition};
use crate::units::Temperature;

use super::{Fields, GridAxis, TableDerivatives, TableError, TableSpec, TemperatureGrid};

const PRESSURE_MIN: f64 = 1e5;
const PRESSURE_MAX: f64 = 25e6;
const PRESSURE_CELLS: usize = 120;
pub(super) const FRACTION_CELLS: usize = 64;
const PRESSURE_SCALE: f64 = PRESSURE_CELLS as f64 / (PRESSURE_MAX - PRESSURE_MIN);
const FRACTION_SCALE: f64 = FRACTION_CELLS as f64;
const PRESSURE_CONTROLS: usize = PRESSURE_CELLS + 3;
const FRACTION_CONTROLS: usize = FRACTION_CELLS + 3;
const SUPPORT: usize = 4;
const FIELDS: usize = 8;

#[derive(Debug)]
pub(super) struct LocalSimplex {
    // At fixed composition a spline stencil reads consecutive pressure controls.
    // Property-major storage keeps the fast Z query local to its own coefficients.
    controls: [Vec<f64>; FIELDS],
}

impl LocalSimplex {
    pub(super) fn spec(temperature: Temperature) -> Result<TableSpec, TableError> {
        if !(250.0..=350.0).contains(&temperature.kelvin()) {
            return Err(TableError::UnsupportedLocalTemperature);
        }
        Ok(TableSpec {
            pressure: GridAxis {
                low: PRESSURE_MIN,
                high: PRESSURE_MAX,
                nodes: PRESSURE_CELLS + 1,
            },
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: [Component::Methane, Component::Hydrogen, Component::Nitrogen]
                .into_iter()
                .map(Composition::pure)
                .collect(),
            // The local representation has no Bernstein degree.
            simplex_degree: 0,
        })
    }

    pub(super) fn new(spec: &TableSpec, temperature: Temperature) -> Result<Self, TableError> {
        Ok(Self {
            controls: build::controls(&spec.sources, temperature)?,
        })
    }

    pub(super) fn values<const N: usize>(
        &self,
        pressure: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [f64; N] {
        let location = Location::new(pressure, fractions);
        fields.map(|field| self.value_at(&location, field))
    }

    pub(super) fn hydraulics<const N: usize>(
        &self,
        pressure: f64,
        fractions: [f64; 3],
        fields: [usize; N],
    ) -> [(f64, TableDerivatives); N] {
        let location = Location::new(pressure, fractions);
        fields.map(|field| self.hydraulic_at(&location, field))
    }

    pub(super) fn state(
        &self,
        pressure: f64,
        fractions: [f64; 3],
    ) -> (Fields, TableDerivatives, TableDerivatives) {
        let location = Location::new(pressure, fractions);
        let (z, dz) = self.hydraulic_at(&location, 0);
        let (rho, drho) = self.hydraulic_at(&location, 1);
        let fields = std::array::from_fn(|field| match field {
            0 => z,
            1 => rho,
            _ => self.value_at(&location, field),
        });
        (fields, dz, drho)
    }

    fn value_at(&self, location: &Location, field: usize) -> f64 {
        let controls = &self.controls[field];
        let mut value = 0.0;
        for (iy, wy) in location.y.iter().enumerate() {
            let start = location.start + iy * FRACTION_CONTROLS * PRESSURE_CONTROLS;
            let mut plane = 0.0;
            for (ix, wx) in location.x.iter().enumerate() {
                let offset = start + ix * PRESSURE_CONTROLS;
                let mut row = 0.0;
                for (value, wp) in controls[offset..offset + SUPPORT].iter().zip(location.p) {
                    row += value * wp[0];
                }
                plane += wx[0] * row;
            }
            value += wy[0] * plane;
        }
        value
    }

    fn hydraulic_at(&self, location: &Location, field: usize) -> (f64, TableDerivatives) {
        let controls = &self.controls[field];
        let mut out = [0.0; 10];
        for (iy, wy) in location.y.iter().enumerate() {
            let start = location.start + iy * FRACTION_CONTROLS * PRESSURE_CONTROLS;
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
        let cross = PRESSURE_SCALE * FRACTION_SCALE;
        let fraction_square = FRACTION_SCALE * FRACTION_SCALE;
        let xy = xy * fraction_square;
        (
            value,
            TableDerivatives {
                pressure: p * PRESSURE_SCALE,
                temperature: None,
                mixture: [x * FRACTION_SCALE, y * FRACTION_SCALE],
                pressure_pressure: pp * (PRESSURE_SCALE * PRESSURE_SCALE),
                pressure_temperature: None,
                temperature_temperature: None,
                pressure_mixture: [px * cross, py * cross],
                temperature_mixture: None,
                mixture_mixture: [[xx * fraction_square, xy], [xy, yy * fraction_square]],
            },
        )
    }
}

struct Location {
    start: usize,
    p: [[f64; 3]; SUPPORT],
    x: [[f64; 3]; SUPPORT],
    y: [[f64; 3]; SUPPORT],
}

impl Location {
    fn new(pressure: f64, fractions: [f64; 3]) -> Self {
        let (p0, p) = stencil::<true>((pressure - PRESSURE_MIN) * PRESSURE_SCALE, PRESSURE_CELLS);
        let (x0, x) = stencil::<false>(fractions[1] * FRACTION_SCALE, FRACTION_CELLS);
        let (y0, y) = stencil::<false>(fractions[2] * FRACTION_SCALE, FRACTION_CELLS);
        Self {
            start: (y0 * FRACTION_CONTROLS + x0) * PRESSURE_CONTROLS + p0,
            p,
            x,
            y,
        }
    }
}

/// Cardinal cubic weights and their first and second derivatives in grid units.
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
