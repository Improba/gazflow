//! Local element equations for simulation and constraints for nonlinear optimization.

pub mod active;
pub mod check_valve;
pub mod complementarity;
pub mod cv_valve;
pub mod friction;
pub mod passive;
pub mod pipe;
pub mod regulator;

use crate::real::Real;

/// One row of an element's constraint form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constraint<R> {
    /// The argument must equal zero.
    Equality(R),
    /// The argument must be nonnegative.
    NonNegative(R),
    /// Both arguments must be nonnegative and their product must be zero.
    Complementarity {
        /// First nonnegative expression.
        left: R,
        /// Second nonnegative expression.
        right: R,
    },
}

/// A network element with compile-time sizes for its local state and both output forms.
///
/// `N` is the number of local variables, `E` the number of simulation equations,
/// and `C` the number of NLP constraint rows. The element defines their ordering.
/// An empty form uses a zero-length array. The arrays let an assembler evaluate
/// the forms with stack-allocated derivatives and then scatter them into the network.
pub trait Element<const N: usize, const E: usize, const C: usize = 0> {
    /// Evaluates the simulation residual. A solution has zero residual in each row.
    fn residual<R: Real>(&self, state: &[R; N]) -> [R; E];

    /// Evaluates the constraints for the same local state in the NLP formulation.
    fn constraints<R: Real>(&self, state: &[R; N]) -> [Constraint<R>; C];
}

#[cfg(test)]
mod tests {
    use super::{Constraint, Element};
    use crate::real::{Dual, Dual2, Real};

    struct TestComplementarity;

    impl Element<2, 1, 1> for TestComplementarity {
        fn residual<R: Real>(&self, &[x, y]: &[R; 2]) -> [R; 1] {
            [x.min(y.powi(2))]
        }

        fn constraints<R: Real>(&self, &[x, y]: &[R; 2]) -> [Constraint<R>; 1] {
            [Constraint::Complementarity {
                left: x,
                right: y.powi(2),
            }]
        }
    }

    struct NoConstraints;

    impl Element<1, 1, 0> for NoConstraints {
        fn residual<R: Real>(&self, &[x]: &[R; 1]) -> [R; 1] {
            [x.powi(2)]
        }

        fn constraints<R: Real>(&self, _: &[R; 1]) -> [Constraint<R>; 0] {
            []
        }
    }

    #[test]
    fn generic_element_evaluates_both_forms_for_all_real_types() {
        fn evaluate<R: Real>(x: R, y: R) -> (R, Constraint<R>) {
            let state = [x, y];
            let element = TestComplementarity;
            (element.residual(&state)[0], element.constraints(&state)[0])
        }
        let (r, c) = evaluate(2.0, 1.0);
        assert_eq!(r, 1.0);
        assert_eq!(
            c,
            Constraint::Complementarity {
                left: 2.0,
                right: 1.0
            }
        );

        let (r, c) = evaluate(Dual::<2>::variable(2.0, 0), Dual::variable(1.0, 1));
        let Constraint::Complementarity { left, right } = c else {
            panic!("expected a pair")
        };
        assert_eq!(left.gradient(), &[1.0, 0.0]);
        assert_eq!(right.gradient(), &[0.0, 2.0]);
        assert_eq!(r.gradient(), right.gradient());

        let (r, c) = evaluate(Dual2::<2>::variable(2.0, 0), Dual2::variable(1.0, 1));
        let Constraint::Complementarity { left, right } = c else {
            panic!("expected a pair")
        };
        assert_eq!(left.hessian(), &[[0.0, 0.0], [0.0, 0.0]]);
        assert_eq!(right.hessian(), &[[0.0, 0.0], [0.0, 2.0]]);
        assert_eq!(r.hessian(), right.hessian());

        assert_eq!(NoConstraints.residual(&[3.0]), [9.0]);
        assert!(NoConstraints.constraints(&[3.0]).is_empty());
    }
}

pub mod station;
