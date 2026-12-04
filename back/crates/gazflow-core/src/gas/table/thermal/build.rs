//! Fit one in-domain pressure/composition slice per temperature node. Only the
//! control lanes a physical mixture can address survive in the thermal table.

use super::{
    FIELDS, FractionAxis, GridAxis, LocalSimplex, MAX_RESIDENT_BYTES, PRESSURE_CONTROLS, TableError,
};
use crate::gas::composition::Composition;
use crate::units::Temperature;

pub(super) fn controls(
    sources: &[Composition],
    temperature: GridAxis,
    axis: FractionAxis,
    binary: bool,
) -> Result<([Vec<f64>; FIELDS], Vec<usize>), TableError> {
    let n = axis.cells();
    let width = n + 3;
    let temps = temperature.nodes;
    let rows = if binary { 1 } else { width };
    let stride = PRESSURE_CONTROLS * (temps + 2);
    let mut along_y = Vec::with_capacity(rows + 1);
    let mut size = 0;
    for y in 0..rows {
        along_y.push(size);
        // Given control row y, the smallest possible lower index of a physical
        // y stencil is max(0,y−3). Since floor(xn)+floor(yn) ≤ n, this fixes
        // the largest x control index a composition can ever access.
        let physical_width = (n - 1).min(n - y.saturating_sub(3)) + 4;
        size += physical_width * stride;
    }
    along_y.push(size);
    if size * FIELDS * size_of::<f64>() > MAX_RESIDENT_BYTES {
        return Err(TableError::TableTooLarge);
    }

    let mut fields = std::array::from_fn(|_| vec![0.0; size]);
    for t in 0..temps {
        let temp =
            Temperature::from_kelvin(temperature.at(t)).map_err(|_| TableError::InvalidAxis)?;
        let slice = LocalSimplex::fit_isothermal_slice(sources, temp, axis)?;
        for (field, sampled) in fields.iter_mut().zip(slice) {
            for (y, band) in along_y.windows(2).enumerate() {
                let x_controls = (band[1] - band[0]) / stride;
                for x in 0..x_controls {
                    let write = band[0] + x * stride + (t + 1) * PRESSURE_CONTROLS;
                    let read = (y * width + x) * PRESSURE_CONTROLS;
                    field[write..write + PRESSURE_CONTROLS]
                        .copy_from_slice(&sampled[read..read + PRESSURE_CONTROLS]);
                }
            }
        }
    }

    let fit = ClampedSpline::new(temps);
    for field in &mut fields {
        for line in field.chunks_exact_mut(stride) {
            fit.solve(line, PRESSURE_CONTROLS);
        }
    }
    along_y.pop();
    Ok((fields, along_y))
}

/// The cubic system is independent of the property and mixture. Keep the
/// tridiagonal factors and solve the strided temperatures in their output slots.
struct ClampedSpline {
    upper: Vec<f64>,
    divisor: Vec<f64>,
}

impl ClampedSpline {
    fn new(nodes: usize) -> Self {
        let mut upper = vec![0.0; nodes];
        let mut divisor = vec![0.0; nodes];
        for i in 0..nodes {
            let previous = if i == 0 { 0.0 } else { upper[i - 1] };
            let lower = if i + 1 == nodes { 2.0 } else { 1.0 };
            divisor[i] = 4.0 - lower * previous;
            upper[i] = if i == 0 {
                2.0 / divisor[i]
            } else {
                1.0 / divisor[i]
            };
        }
        Self { upper, divisor }
    }

    fn solve(&self, line: &mut [f64], width: usize) {
        let n = self.upper.len();
        let weights = [-25.0, 48.0, -36.0, 16.0, -3.0];
        let slope = |first: usize, direction: i8| -> Vec<f64> {
            (0..width)
                .map(|p| {
                    let mut out = 0.0;
                    for (i, w) in weights.into_iter().enumerate() {
                        let index = if direction > 0 { first + i } else { first - i };
                        let w = if direction > 0 { w } else { -w };
                        out += w * line[index * width + p];
                    }
                    out / 6.0
                })
                .collect()
        };
        let start = slope(1, 1);
        let end = slope(n, -1);
        for p in 0..width {
            for i in 0..n {
                let index = (i + 1) * width + p;
                let bound = if i == 0 {
                    start[p]
                } else if i + 1 == n {
                    -end[p]
                } else {
                    0.0
                };
                let lower = if i + 1 == n { 2.0 } else { 1.0 };
                line[index] =
                    (6.0 * line[index] + bound - lower * line[index - width]) / self.divisor[i];
            }
            for i in (0..n - 1).rev() {
                let index = (i + 1) * width + p;
                line[index] -= self.upper[i] * line[index + width];
            }
            line[p] = line[2 * width + p] - start[p];
            line[(n + 1) * width + p] = line[(n - 1) * width + p] + end[p];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::table::spline_controls;

    #[test]
    fn strided_solver_reproduces_the_standard_spline_controls() {
        let values: Vec<_> = (0..27)
            .map(|i| std::array::from_fn(|j| (1.3 * (i + j) as f64).sin()))
            .collect();
        let mut strided = vec![0.0; (values.len() + 2) * 8];
        for (i, v) in values.iter().enumerate() {
            strided[8 * (i + 1)..8 * (i + 2)].copy_from_slice(v);
        }
        ClampedSpline::new(values.len()).solve(&mut strided, 8);
        assert!(
            strided
                .into_iter()
                .zip(spline_controls(&values).into_iter().flatten())
                .all(|(a, b)| a == b)
        );
    }
}
