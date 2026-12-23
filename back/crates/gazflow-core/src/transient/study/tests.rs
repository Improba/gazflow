use super::*;

#[test]
fn either_tolerance_selects_precise_boundary_exchange_at_the_threshold() {
    use crate::options::SolverOptions;

    assert!(!precise_exchange(&SolverOptions::default()));
    for (residual, continuity, expected) in [
        (65., 65., false),
        (64., 65., true),
        (65., 64., true),
        (64., 64., true),
    ] {
        let options = SolverOptions {
            relative_tolerance: residual * f64::EPSILON,
            continuity_tolerance: continuity * f64::EPSILON,
            ..Default::default()
        };
        assert_eq!(precise_exchange(&options), expected);
        // The exact dyadic balance is -3 eps. Ordinary addition loses
        // the small injection before the two large ones cancel.
        let nodes = [24.0, f64::EPSILON, -24.0];
        let fuel = [4.0 * f64::EPSILON];
        let flow = boundary_exchange(nodes.into_iter(), fuel.into_iter(), &options);
        assert_eq!(flow, (if expected { -3.0 } else { -4.0 }) * f64::EPSILON);
    }
}

#[test]
fn compensation_preserves_small_withdrawals_between_opposite_flows() {
    let residual = -f64::EPSILON;
    let terms = [24.0, residual, -24.0];
    assert_eq!(terms.iter().sum::<f64>(), 0.0);
    assert_eq!(compensated(terms), residual);
}
