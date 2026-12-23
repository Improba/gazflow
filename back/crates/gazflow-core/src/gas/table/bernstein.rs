//! Bernstein polynomials on the simplex of source gases.

use super::*;

pub(super) fn simplex_indices(k: usize, degree: u8) -> Vec<[u8; MAX_SOURCES]> {
    match k {
        1 => vec![[0, 0, 0]],
        2 => (0..=degree).map(|i| [degree - i, i, 0]).collect(),
        _ => (0..=degree)
            .flat_map(|i| (0..=degree - i).map(move |j| [degree - i - j, i, j]))
            .collect(),
    }
}

pub(super) fn coordinates(index: [u8; MAX_SOURCES], degree: u8) -> [f64; MAX_SOURCES] {
    if degree == 0 {
        [1.0, 0.0, 0.0]
    } else {
        index.map(|i| f64::from(i) / f64::from(degree))
    }
}

pub(super) fn combined_composition(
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
pub(super) struct BernsteinTerm {
    pub(super) index: [u8; MAX_SOURCES],
    pub(super) coefficient: f64,
}

impl BernsteinTerm {
    pub(super) fn new(index: [u8; MAX_SOURCES], degree: u8) -> Self {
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

pub(super) fn fit_simplex(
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
