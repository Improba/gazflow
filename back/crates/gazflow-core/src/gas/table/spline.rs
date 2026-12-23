//! Cubic spline basis, sampling of its nodes and its control values.

use super::*;

pub(super) struct Stencil<R> {
    pub(super) start: usize,
    pub(super) weights: [R; 4],
    pub(super) count: usize,
}

pub(super) fn spline_basis<R: Real>(u: R) -> [R; 4] {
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

pub(super) fn sample_splines(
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

pub(super) fn spline_controls(values: &[Fields]) -> Vec<Fields> {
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
