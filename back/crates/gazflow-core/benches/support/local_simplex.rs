//! Experimental C² tensor-product spline, kept outside the production gas API.

use gazflow_core::gas::composition::MOLE_FRACTION_SUM_TOLERANCE;
use gazflow_core::units::Pressure;

const SUPPORT: usize = 4;
pub const PRESSURE_CELLS: usize = 120;

#[derive(Clone, Copy, Debug)]
pub struct Jet {
    pub z: f64,
    pub gradient: [f64; 3],
    pub hessian: [[f64; 3]; 3],
}

#[derive(Clone, Copy)]
struct Axis {
    lower: f64,
    inverse_step: f64,
    cells: usize,
}

impl Axis {
    fn new(lower: f64, upper: f64, cells: usize) -> Self {
        Self {
            lower,
            inverse_step: cells as f64 / (upper - lower),
            cells,
        }
    }

    fn stencil<const EXTEND: bool>(self, x: f64) -> (usize, [[f64; 3]; SUPPORT]) {
        let x = (x - self.lower) * self.inverse_step;
        let cell = (x as usize).min(self.cells - 1);
        let local = x - cell as f64;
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
}

/// Isothermal prototype with Z and its derivatives in pressure and two source fractions.
pub struct LocalSimplex<const PACKED: bool> {
    pressure: Axis,
    composition: Axis,
    coefficients: Vec<f64>,
}

impl<const PACKED: bool> LocalSimplex<PACKED> {
    pub fn from_controls(
        pressure_min: f64,
        pressure_max: f64,
        pressure_cells: usize,
        fraction_cells: usize,
        controls: Vec<f64>,
    ) -> Self {
        let pressure = Axis::new(pressure_min, pressure_max, pressure_cells);
        let composition = Axis::new(0.0, 1.0, fraction_cells);
        let p_count = pressure_cells + 3;
        let x_count = fraction_cells + 3;
        assert_eq!(controls.len(), p_count * x_count * x_count);
        let coefficients = if PACKED {
            let mut cells = Vec::with_capacity(fraction_cells.pow(2) * pressure_cells * 64);
            for y in 0..fraction_cells {
                for x in 0..fraction_cells {
                    for p in 0..pressure_cells {
                        for iy in y..y + SUPPORT {
                            for ix in x..x + SUPPORT {
                                let start = (iy * x_count + ix) * p_count + p;
                                cells.extend_from_slice(&controls[start..start + SUPPORT]);
                            }
                        }
                    }
                }
            }
            cells
        } else {
            controls
        };
        Self {
            pressure,
            composition,
            coefficients,
        }
    }

    pub fn evaluate(&self, pressure: Pressure, fractions: [f64; 3]) -> Option<Jet> {
        let [w0, x, y] = fractions;
        if !(0.0..=1.0).contains(&w0)
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&y)
            || (w0 + x + y - 1.0).abs() > MOLE_FRACTION_SUM_TOLERANCE
        {
            return None;
        }
        let (p0, bp) = self.pressure.stencil::<true>(pressure.pascals());
        let (x0, bx) = self.composition.stencil::<false>(x);
        let (y0, by) = self.composition.stencil::<false>(y);
        let p_count = self.pressure.cells + 3;
        let x_count = self.composition.cells + 3;
        let (start, x_stride, y_stride) = if PACKED {
            (
                ((y0 * self.composition.cells + x0) * self.pressure.cells + p0) * 64,
                4,
                16,
            )
        } else {
            (
                (y0 * x_count + x0) * p_count + p0,
                p_count,
                x_count * p_count,
            )
        };
        let coefficients = &self.coefficients;
        let mut out = [0.0; 10];
        for (iy, wy) in by.iter().enumerate() {
            let offset = start + iy * y_stride;
            let mut plane = [0.0; 6];
            for (ix, wx) in bx.iter().enumerate() {
                let offset = offset + ix * x_stride;
                let row = &coefficients[offset..offset + SUPPORT];
                let mut moment = [0.0; 3];
                for (value, wp) in row.iter().zip(bp) {
                    for d in 0..3 {
                        moment[d] += value * wp[d];
                    }
                }
                plane[0] += wx[0] * moment[0];
                plane[1] += wx[0] * moment[1];
                plane[2] += wx[1] * moment[0];
                plane[3] += wx[0] * moment[2];
                plane[4] += wx[1] * moment[1];
                plane[5] += wx[2] * moment[0];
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
        let [z, p, x, y, pp, px, py, xx, xy, yy] = out;
        let pressure_scale = self.pressure.inverse_step;
        let fraction_scale = self.composition.inverse_step;
        let cross = pressure_scale * fraction_scale;
        let pressure_square = pressure_scale * pressure_scale;
        let fraction_square = fraction_scale * fraction_scale;
        let (px, py, xy) = (px * cross, py * cross, xy * fraction_square);
        Some(Jet {
            z,
            gradient: [p * pressure_scale, x * fraction_scale, y * fraction_scale],
            hessian: [
                [pp * pressure_square, px, py],
                [px, xx * fraction_square, xy],
                [py, xy, yy * fraction_square],
            ],
        })
    }

    pub fn bytes(&self) -> usize {
        self.coefficients.len() * size_of::<f64>()
    }
}

pub fn bench_points() -> [(Pressure, [f64; 3]); 64] {
    std::array::from_fn(|index| {
        let ratio = ((29 * index) % 64) as f64 / 64.0;
        let pressure = Pressure::from_bar_abs(2.0 + 240.0 * ratio).unwrap();
        let hydrogen = 0.05 + 0.35 * ratio;
        let nitrogen = 0.12 - 0.10 * ratio;
        (pressure, [1.0 - hydrogen - nitrogen, hydrogen, nitrogen])
    })
}
