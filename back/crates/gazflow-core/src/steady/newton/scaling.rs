//! Componentwise work trigger for the optional passive endpoint correction.

use crate::linalg::CscPattern;

const CORRECTION_ROUNDOFF: f64 = 8.0 * f64::EPSILON;

/// A relative perturbation of at most ε per state coordinate changes the i-th
/// linearized equation by at most ε (|J| |x|)_i. Use eight such spacings as
/// a work heuristic, never as an acceptance threshold or forward error bound.
/// Comparing products avoids division by zero at rest.
pub(super) fn above_roundoff(
    pattern: &CscPattern,
    jacobian: &[f64],
    state: &[f64],
    residual: &[f64],
) -> bool {
    let mut scales = vec![0.0; pattern.dimension()];
    for (bounds, &x) in pattern.col_offsets().windows(2).zip(state) {
        let slots = bounds[0]..bounds[1];
        for (&row, &coefficient) in pattern.row_indices()[slots.clone()]
            .iter()
            .zip(&jacobian[slots])
        {
            scales[row] += (coefficient * x).abs();
        }
    }
    scales.iter().all(|s| s.is_finite())
        && residual
            .iter()
            .zip(scales)
            .any(|(r, s)| r.abs() > CORRECTION_ROUNDOFF * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_and_coordinate_scales_preserve_the_trigger() {
        // The first row cancels at x = (1, -2). Absolute contributions
        // give scale 4, even at exact cancellation. Row 2 has scale 8.
        let pattern = CscPattern::try_new(2, vec![0, 1, 3], vec![0, 0, 1]).unwrap();
        let eps = f64::EPSILON;
        for (f, g, p, q) in [(1., 1., 1., 1.), (0.25, 16., 1024., -0.5)] {
            // J' = diag(f, g) J diag(1/p, 1/q), x' = diag(p, q) x.
            let test = |a: f64, b: f64| {
                above_roundoff(
                    &pattern,
                    &[2. * f / p, f / q, 4. * g / q],
                    &[p, -2. * q],
                    &[a * f * eps, b * g * eps],
                )
            };
            assert!(!test(32., -64.));
            assert!(test(-33., 0.));
            assert!(test(0., 65.));
        }
    }

    #[test]
    fn zero_coordinates_and_overflow_do_not_create_spurious_work() {
        let pattern = CscPattern::try_new(1, vec![0, 1], vec![0]).unwrap();
        assert!(!above_roundoff(&pattern, &[2.], &[0.], &[0.]));
        assert!(above_roundoff(&pattern, &[2.], &[0.], &[1e-20]));
        assert!(!above_roundoff(&pattern, &[2.], &[f64::MAX], &[1.]));
    }
}
