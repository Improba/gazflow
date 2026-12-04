//! Build prototype controls from GERG samples inside a ternary source simplex.

use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::units::{Pressure, Temperature};

use super::local_simplex::PRESSURE_CELLS;

pub const PRESSURE_MIN: f64 = 1e5;
pub const PRESSURE_MAX: f64 = 25e6;
const GHOST_ORDER: usize = 4;

pub fn reference(pressure: Pressure, temperature: Temperature, fractions: [f64; 3]) -> (f64, f64) {
    let c = Composition::from_components(
        [Component::Methane, Component::Hydrogen, Component::Nitrogen]
            .into_iter()
            .zip(fractions),
    )
    .expect("only physical ternary states reach the EOS");
    let state = Gerg2008.evaluate(pressure, temperature, &c).unwrap();
    (
        state.values.compressibility,
        state.compressibility_gradient.pressure,
    )
}

/// Quotes one three-dimensional control array with pressure as the fastest axis.
pub fn build_controls(fraction_cells: usize, temperature: Temperature) -> Vec<f64> {
    let n = fraction_cells;
    assert!(n >= 12, "quartic continuation needs five physical samples");
    let nxy = n + 1;
    let np = PRESSURE_CELLS + 1;
    let mut samples = vec![0.0; nxy * nxy * np];
    for j in 0..=n {
        for i in 0..=n - j {
            let fractions = [n - i - j, i, j].map(|count| count as f64 / n as f64);
            for k in 0..np {
                let pressure =
                    PRESSURE_MIN + (PRESSURE_MAX - PRESSURE_MIN) * k as f64 / PRESSURE_CELLS as f64;
                samples[(j * nxy + i) * np + k] = reference(
                    Pressure::from_pascals(pressure).unwrap(),
                    temperature,
                    fractions,
                )
                .0;
            }
        }
    }
    for j in 0..=n {
        for i in (n - j + 1)..=n {
            let (origin, step, distance) = extension_ray(n, i, j);
            let line_starts = std::array::from_fn::<_, { GHOST_ORDER + 1 }, _>(|q| {
                let x = origin.0 - q * step.0;
                let y = origin.1 - q * step.1;
                debug_assert!(x + y <= n);
                (y * nxy + x) * np
            });
            for k in 0..np {
                let values = line_starts.map(|start| samples[start + k]);
                samples[(j * nxy + i) * np + k] = continue_quartic(values, distance);
            }
        }
    }
    let p_fit = SplineFit::new(np);
    let xy_fit = SplineFit::new(nxy);
    let np_control = np + 2;
    let nxy_control = nxy + 2;

    let mut along_p = vec![0.0; nxy * nxy * np_control];
    for (input, controls) in samples
        .chunks_exact(np)
        .zip(along_p.chunks_exact_mut(np_control))
    {
        p_fit.apply(input, controls);
    }
    drop(samples);

    let mut along_px = vec![0.0; nxy * nxy_control * np_control];
    let mut line = vec![0.0; nxy];
    let mut fitted = vec![0.0; nxy_control];
    for y in 0..nxy {
        for p in 0..np_control {
            for x in 0..nxy {
                line[x] = along_p[(y * nxy + x) * np_control + p];
            }
            xy_fit.apply(&line, &mut fitted);
            for x in 0..nxy_control {
                along_px[(y * nxy_control + x) * np_control + p] = fitted[x];
            }
        }
    }
    drop(along_p);

    let mut controls = vec![0.0; nxy_control * nxy_control * np_control];
    for x in 0..nxy_control {
        for p in 0..np_control {
            for y in 0..nxy {
                line[y] = along_px[(y * nxy_control + x) * np_control + p];
            }
            xy_fit.apply(&line, &mut fitted);
            for y in 0..nxy_control {
                controls[(y * nxy_control + x) * np_control + p] = fitted[y];
            }
        }
    }
    controls
}

// Continue outwards along the longest available Cartesian chord. At the distant
// corner where neither chord has five samples, move back on the diagonal instead.
fn extension_ray(n: usize, x: usize, y: usize) -> ((usize, usize), (usize, usize), usize) {
    let excess = x + y - n;
    if y <= x && n - y >= GHOST_ORDER {
        ((n - y, y), (1, 0), excess)
    } else if x < y && n - x >= GHOST_ORDER {
        ((x, n - x), (0, 1), excess)
    } else {
        let steps = excess.div_ceil(2);
        ((x - steps, y - steps), (1, 1), steps)
    }
}

fn continue_quartic(mut values: [f64; GHOST_ORDER + 1], distance: usize) -> f64 {
    let mut sum = values[0];
    let mut weight = 1.0;
    for order in 1..=GHOST_ORDER {
        for i in 0..=GHOST_ORDER - order {
            values[i] -= values[i + 1];
        }
        weight *= (distance + order - 1) as f64 / order as f64;
        sum += weight * values[0];
    }
    sum
}

struct SplineFit {
    upper: Vec<f64>,
    inverse_diagonal: Vec<f64>,
}

impl SplineFit {
    fn new(nodes: usize) -> Self {
        let mut upper = vec![0.0; nodes];
        let mut inverse_diagonal = vec![0.0; nodes];
        for i in 0..nodes {
            let lower = if i == nodes - 1 { 2.0 } else { 1.0 };
            let diagonal = if i == 0 {
                4.0
            } else {
                4.0 - lower * upper[i - 1]
            };
            inverse_diagonal[i] = 1.0 / diagonal;
            upper[i] = (if i == 0 { 2.0 } else { 1.0 }) * inverse_diagonal[i];
        }
        Self {
            upper,
            inverse_diagonal,
        }
    }

    fn apply(&self, values: &[f64], controls: &mut [f64]) {
        let n = values.len();
        // Endpoint slopes from the same five-point formula as the existing spline (Fornberg 1988).
        let slope_weights = [-25.0, 48.0, -36.0, 16.0, -3.0];
        let start = slope_weights
            .iter()
            .zip(values)
            .map(|(w, f)| w * f)
            .sum::<f64>()
            / 6.0;
        let end = -slope_weights
            .iter()
            .zip(values.iter().rev())
            .map(|(w, f)| w * f)
            .sum::<f64>()
            / 6.0;
        controls[0] = 0.0;
        for (i, &f) in values.iter().enumerate() {
            let lower = if i == n - 1 { 2.0 } else { 1.0 };
            let rhs = 6.0 * f
                + if i == 0 {
                    start
                } else if i == n - 1 {
                    -end
                } else {
                    0.0
                };
            controls[i + 1] = (rhs - lower * controls[i]) * self.inverse_diagonal[i];
        }
        for i in (0..n - 1).rev() {
            controls[i + 1] -= self.upper[i] * controls[i + 2];
        }
        controls[0] = controls[2] - start;
        controls[n + 1] = controls[n - 1] + end;
    }
}
