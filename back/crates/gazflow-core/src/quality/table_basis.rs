//! Coordinates of a transported composition in a declared EOS source simplex.

use crate::gas::composition::{COMPONENT_COUNT, Composition, MOLE_FRACTION_SUM_TOLERANCE};

type Direction = [f64; COMPONENT_COUNT];

fn difference(a: &Composition, b: &Composition) -> Direction {
    std::array::from_fn(|i| a.fractions()[i] - b.fractions()[i])
}

fn dot(a: &Direction, b: &Direction) -> f64 {
    a.iter().zip(b).map(|(&x, &y)| x * y).sum()
}

fn verified(
    sources: &[Composition],
    target: &Composition,
    mut point: Vec<f64>,
) -> Option<Vec<f64>> {
    const ROUND_OFF: f64 = MOLE_FRACTION_SUM_TOLERANCE;
    if point
        .iter()
        .any(|&v| !(-ROUND_OFF..=1.0 + ROUND_OFF).contains(&v))
    {
        return None;
    }
    point.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
    let norm: f64 = point.iter().sum();
    point.iter_mut().for_each(|v| *v /= norm);
    let matches = target.fractions().iter().enumerate().all(|(i, &expected)| {
        let value: f64 = sources
            .iter()
            .zip(&point)
            .map(|(s, &w)| w * s.fractions()[i])
            .sum();
        (value - expected).abs() <= ROUND_OFF
    });
    matches.then_some(point)
}

pub(super) fn fractions(
    sources: &[Composition],
    target: &Composition,
) -> Result<Vec<f64>, &'static str> {
    let n = sources.len();
    if !(1..=3).contains(&n) {
        return Err("EOS table requires one to three source compositions");
    }
    for i in 0..n {
        let mut vertex = vec![0.0; n];
        vertex[i] = 1.0;
        if let Some(point) = verified(sources, target, vertex) {
            return Ok(point);
        }
        let offset = difference(target, &sources[i]);
        for j in i + 1..n {
            let axis = difference(&sources[j], &sources[i]);
            let along = dot(&axis, &offset) / dot(&axis, &axis);
            let mut segment = vec![0.0; n];
            segment[i] = 1.0 - along;
            segment[j] = along;
            if let Some(point) = verified(sources, target, segment) {
                return Ok(point);
            }
        }
    }
    if let [base, one, two] = sources {
        let axis = difference(one, base);
        let other = difference(two, base);
        let offset = difference(target, base);
        // Orthogonalize first, avoiding cancellation in the Gram determinant.
        let axis_sq = dot(&axis, &axis);
        let projection = dot(&other, &axis) / axis_sq;
        let orthogonal: Direction = std::array::from_fn(|i| other[i] - projection * axis[i]);
        let second = dot(&orthogonal, &offset) / dot(&orthogonal, &orthogonal);
        let first = dot(&axis, &offset) / axis_sq - projection * second;
        if let Some(point) = verified(sources, target, vec![1.0 - first - second, first, second]) {
            return Ok(point);
        }
    }
    Err("local composition lies outside the declared EOS source simplex")
}
