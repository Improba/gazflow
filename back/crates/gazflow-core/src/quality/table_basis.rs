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

/// Smallest accepted squared sine between the two edges of a three-source simplex, and
/// smallest squared distance between two sources, relative to the squared edge length scale.
const DEGENERACY_TOLERANCE: f64 = 1e-10;

/// Error returned for sources that do not span a simplex of their own dimension.
const DEGENERATE_SOURCES: &str = "EOS table sources are affinely dependent: two coincide or the third is a mixture of the others";

/// Refuses duplicate sources, and a third source that is a mixture of the first two:
/// barycentric coordinates off their segment are then undefined.
fn check_independent(sources: &[Composition]) -> Result<(), &'static str> {
    let Some((base, others)) = sources.split_first() else {
        return Ok(());
    };
    // Mole fractions are O(1), so an absolute squared distance scale of one applies.
    for (i, a) in sources.iter().enumerate() {
        for b in &sources[i + 1..] {
            let edge = difference(a, b);
            if dot(&edge, &edge) <= DEGENERACY_TOLERANCE {
                return Err(DEGENERATE_SOURCES);
            }
        }
    }
    if let [one, two] = others {
        let axis = difference(one, base);
        let other = difference(two, base);
        let (axis_sq, other_sq) = (dot(&axis, &axis), dot(&other, &other));
        let cross = dot(&axis, &other);
        // Relative Gram determinant: squared sine of the angle between both edges.
        let sine_sq = (axis_sq * other_sq - cross * cross) / (axis_sq * other_sq);
        if sine_sq.is_nan() || sine_sq <= DEGENERACY_TOLERANCE {
            return Err(DEGENERATE_SOURCES);
        }
    }
    Ok(())
}

pub(crate) fn fractions(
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
    // Coinciding or collinear sources leave the coordinates undefined: name that cause
    // instead of reporting a point outside the simplex. A target on a degenerate set
    // was already matched above by a vertex or an edge.
    check_independent(sources)?;
    Err("local composition lies outside the declared EOS source simplex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Component;

    #[test]
    fn dependent_sources_are_refused_with_a_clear_error() {
        let methane = Composition::pure(Component::Methane);
        let hydrogen = Composition::pure(Component::Hydrogen);
        let nitrogen = Composition::pure(Component::Nitrogen);
        let blend = Composition::methane_hydrogen(0.3).unwrap();
        // Ternary target outside the segment spanned by the dependent sources.
        let target = Composition::from_components([
            (Component::Methane, 0.6),
            (Component::Hydrogen, 0.2),
            (Component::Nitrogen, 0.2),
        ])
        .unwrap();
        let dependent = [methane, hydrogen, blend];
        assert_eq!(fractions(&dependent, &target), Err(DEGENERATE_SOURCES));
        // A target on the degenerate set keeps its coordinates.
        assert!(fractions(&dependent, &blend).is_ok());
        assert_eq!(
            fractions(&[methane, methane], &hydrogen),
            Err(DEGENERATE_SOURCES)
        );
        let independent = [methane, hydrogen, nitrogen];
        let point = fractions(&independent, &target).unwrap();
        for (value, expected) in point.iter().zip([0.6, 0.2, 0.2]) {
            assert!((value - expected).abs() < 1e-12, "{point:?}");
        }
    }
}
