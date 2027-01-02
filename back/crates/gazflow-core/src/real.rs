//! Scalar arithmetic and forward automatic differentiation for local element equations.

use core::array::from_fn;
use core::fmt::Debug;
use core::ops::{Add, Div, Mul, Neg, Sub};

/// A scalar used to evaluate the same expression with or without derivatives.
///
/// Smooth functions propagate derivatives on their mathematical domains. For
/// piecewise functions the primal value alone selects the branch.
pub trait Real:
    Copy
    + Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// Highest derivative order represented by this scalar.
    const DERIVATIVE_ORDER: usize = 2;

    /// Injects a constant with zero derivatives.
    fn from_f64(value: f64) -> Self;

    /// Returns the primal value.
    fn value(self) -> f64;

    /// Can an identical deterministic update be skipped because the complete
    /// iterate (including all derivative lanes) is bitwise unchanged?
    /// The conservative default keeps every update for unknown scalar types.
    fn same_iteration_state(self, _other: Self) -> bool {
        false
    }

    /// Applies a unary function's value, first derivative and second derivative at `self`.
    fn map_unary(self, value: f64, first: f64, second: f64) -> Self;

    /// Lifts an external unary function whose curvature may require extra evaluations.
    ///
    /// The primal and first-order implementations skip the second derivative.
    fn try_map_unary_with_curvature<E>(
        self,
        value: f64,
        first: f64,
        curvature: impl FnOnce() -> Result<f64, E>,
    ) -> Result<Self, E> {
        Ok(self.map_unary(value, first, curvature()?))
    }

    /// Composes an external function using its local value and both orders of partial derivatives.
    fn compose_external<const M: usize>(
        value: f64,
        partials: &[f64; M],
        second_partials: &[[f64; M]; M],
        arguments: &[Self; M],
    ) -> Self;

    /// Absolute value. At zero, uses the derivative of the nonnegative branch.
    fn abs(self) -> Self {
        let x = self.value();
        self.map_unary(x.abs(), if x < 0.0 { -1.0 } else { 1.0 }, 0.0)
    }

    /// Multiplicative inverse.
    fn recip(self) -> Self {
        let value = self.value().recip();
        self.map_unary(value, -value * value, 2.0 * value * value * value)
    }

    /// Square root.
    fn sqrt(self) -> Self {
        let value = self.value().sqrt();
        let first = 0.5 / value;
        self.map_unary(value, first, -0.5 * first / self.value())
    }

    /// Natural exponential.
    fn exp(self) -> Self {
        let value = self.value().exp();
        self.map_unary(value, value, value)
    }

    /// Computes `exp(x) - 1` accurately close to zero.
    fn exp_m1(self) -> Self {
        let derivative = self.value().exp();
        self.map_unary(self.value().exp_m1(), derivative, derivative)
    }

    /// Natural logarithm.
    fn ln(self) -> Self {
        let inv = self.value().recip();
        self.map_unary(self.value().ln(), inv, -inv * inv)
    }

    /// Computes `ln(1 + x)` accurately close to zero.
    fn ln_1p(self) -> Self {
        let inv = (1.0 + self.value()).recip();
        self.map_unary(self.value().ln_1p(), inv, -inv * inv)
    }

    /// Base-ten logarithm.
    fn log10(self) -> Self {
        let inv = self.value().recip();
        let first = core::f64::consts::LOG10_E * inv;
        self.map_unary(self.value().log10(), first, -first * inv)
    }

    /// Sine of an angle in radians.
    fn sin(self) -> Self {
        let (sin, cos) = self.value().sin_cos();
        self.map_unary(sin, cos, -sin)
    }

    /// Cosine of an angle in radians.
    fn cos(self) -> Self {
        let (sin, cos) = self.value().sin_cos();
        self.map_unary(cos, -sin, -cos)
    }

    /// Integer power, including negative exponents where defined.
    fn powi(self, exponent: i32) -> Self {
        match exponent {
            0 => Self::from_f64(1.0),
            1 => self,
            2 => self * self,
            _ => {
                let x = self.value();
                let value = x.powi(exponent);
                let first_power = exponent
                    .checked_sub(1)
                    .map_or_else(|| value / x, |n| x.powi(n));
                let second_power = exponent
                    .checked_sub(2)
                    .map_or_else(|| first_power / x, |n| x.powi(n));
                let n = f64::from(exponent);
                self.map_unary(value, n * first_power, n * (n - 1.0) * second_power)
            }
        }
    }

    /// Power with a constant real exponent.
    fn powf(self, exponent: f64) -> Self {
        if exponent == 0.0 {
            return Self::from_f64(1.0);
        }
        if exponent == 1.0 {
            return self;
        }
        if exponent == 2.0 {
            return self * self;
        }
        let x = self.value();
        self.map_unary(
            x.powf(exponent),
            exponent * x.powf(exponent - 1.0),
            exponent * (exponent - 1.0) * x.powf(exponent - 2.0),
        )
    }

    /// Minimum by primal value. Equal values select `self`, a single NaN selects the other operand.
    fn min(self, other: Self) -> Self {
        if other.value() < self.value() || self.value().is_nan() {
            other
        } else {
            self
        }
    }

    /// Maximum by primal value. Equal values select `self`, a single NaN selects the other operand.
    fn max(self, other: Self) -> Self {
        if other.value() > self.value() || self.value().is_nan() {
            other
        } else {
            self
        }
    }

    /// Projects onto the closed interval `[lower, upper]` by primal value.
    /// The input branch is selected at either boundary, and a NaN input propagates.
    ///
    /// # Panics
    ///
    /// Panics if bounds are inverted or either bound is NaN.
    fn project(self, lower: Self, upper: Self) -> Self {
        assert!(lower.value() <= upper.value(), "invalid projection bounds");
        if self.value() < lower.value() {
            lower
        } else if self.value() > upper.value() {
            upper
        } else {
            self
        }
    }
}

impl Real for f64 {
    const DERIVATIVE_ORDER: usize = 0;
    fn from_f64(value: f64) -> Self {
        value
    }

    fn value(self) -> f64 {
        self
    }

    #[inline]
    fn same_iteration_state(self, other: Self) -> bool {
        self.to_bits() == other.to_bits()
    }

    fn map_unary(self, value: f64, _first: f64, _second: f64) -> Self {
        value
    }

    fn try_map_unary_with_curvature<E>(
        self,
        value: f64,
        _first: f64,
        _curvature: impl FnOnce() -> Result<f64, E>,
    ) -> Result<Self, E> {
        Ok(value)
    }

    fn compose_external<const M: usize>(
        value: f64,
        _partials: &[f64; M],
        _second_partials: &[[f64; M]; M],
        _arguments: &[Self; M],
    ) -> Self {
        value
    }
}

/// Injects an external function evaluated at the primal values of `arguments`.
///
/// Pass the true partial derivatives in argument order. `second_partials[i][j]`
/// is the mixed second partial with respect to arguments `i` and `j`.
/// A Hessian is required so higher-order evaluation retains external curvature.
pub fn lift<R: Real, const M: usize>(
    value: f64,
    partials: &[f64; M],
    second_partials: &[[f64; M]; M],
    arguments: &[R; M],
) -> R {
    R::compose_external(value, partials, second_partials, arguments)
}

/// First-order dual number with `N` derivative lanes stored inline.
#[derive(Clone, Copy, Debug)]
pub struct Dual<const N: usize> {
    value: f64,
    gradient: [f64; N],
}

impl<const N: usize> Dual<N> {
    /// Seeds one independent variable, with unit derivative at `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index >= N`.
    pub fn variable(value: f64, index: usize) -> Self {
        let mut result = Self::from_f64(value);
        result.gradient[index] = 1.0;
        result
    }

    /// First partial derivatives in seed order.
    pub fn gradient(&self) -> &[f64; N] {
        &self.gradient
    }

    /// Relabel two independent variables without arithmetic on their derivatives.
    pub(crate) fn swap_lanes(mut self, a: usize, b: usize) -> Self {
        self.gradient.swap(a, b);
        self
    }

    fn product(self, rhs: Self) -> Self {
        Self {
            value: self.value * rhs.value,
            gradient: from_fn(|i| self.gradient[i] * rhs.value + self.value * rhs.gradient[i]),
        }
    }

    fn quotient(self, rhs: Self) -> Self {
        let value = self.value / rhs.value;
        Self {
            value,
            gradient: from_fn(|i| (self.gradient[i] - value * rhs.gradient[i]) / rhs.value),
        }
    }
}

impl<const N: usize> Real for Dual<N> {
    const DERIVATIVE_ORDER: usize = 1;
    fn from_f64(value: f64) -> Self {
        Self {
            value,
            gradient: [0.0; N],
        }
    }

    fn value(self) -> f64 {
        self.value
    }

    #[inline]
    fn same_iteration_state(self, other: Self) -> bool {
        self.value.to_bits() == other.value.to_bits()
            && self.gradient.map(f64::to_bits) == other.gradient.map(f64::to_bits)
    }

    fn map_unary(self, value: f64, first: f64, _second: f64) -> Self {
        Self {
            value,
            gradient: self.gradient.map(|entry| first * entry),
        }
    }

    fn try_map_unary_with_curvature<E>(
        self,
        value: f64,
        first: f64,
        _curvature: impl FnOnce() -> Result<f64, E>,
    ) -> Result<Self, E> {
        Ok(self.map_unary(value, first, 0.0))
    }

    fn compose_external<const M: usize>(
        value: f64,
        partials: &[f64; M],
        _second_partials: &[[f64; M]; M],
        arguments: &[Self; M],
    ) -> Self {
        let gradient = from_fn(|i| (0..M).map(|k| partials[k] * arguments[k].gradient[i]).sum());
        Self { value, gradient }
    }
}

impl<const N: usize> Add for Dual<N> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value + rhs.value,
            gradient: from_fn(|i| self.gradient[i] + rhs.gradient[i]),
        }
    }
}

impl<const N: usize> Sub for Dual<N> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            value: self.value - rhs.value,
            gradient: from_fn(|i| self.gradient[i] - rhs.gradient[i]),
        }
    }
}

impl<const N: usize> Mul for Dual<N> {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        self.product(rhs)
    }
}

impl<const N: usize> Div for Dual<N> {
    type Output = Self;

    fn div(self, rhs: Self) -> Self {
        self.quotient(rhs)
    }
}

impl<const N: usize> Neg for Dual<N> {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            value: -self.value,
            gradient: self.gradient.map(|entry| -entry),
        }
    }
}

/// Second-order dual number with a gradient and a dense Hessian stored inline.
#[derive(Clone, Copy, Debug)]
pub struct Dual2<const N: usize> {
    value: f64,
    gradient: [f64; N],
    hessian: [[f64; N]; N],
}

impl<const N: usize> Dual2<N> {
    /// Seeds one independent variable, with unit derivative at `index` and zero Hessian.
    ///
    /// # Panics
    ///
    /// Panics if `index >= N`.
    pub fn variable(value: f64, index: usize) -> Self {
        let mut result = Self::from_f64(value);
        result.gradient[index] = 1.0;
        result
    }

    /// First partial derivatives in seed order.
    pub fn gradient(&self) -> &[f64; N] {
        &self.gradient
    }

    /// Second partial derivatives. Entry `[i][j]` differentiates first in lane `i` and then `j`.
    pub fn hessian(&self) -> &[[f64; N]; N] {
        &self.hessian
    }

    fn product(self, rhs: Self) -> Self {
        Self {
            value: self.value * rhs.value,
            gradient: from_fn(|i| self.gradient[i] * rhs.value + self.value * rhs.gradient[i]),
            hessian: from_fn(|i| {
                from_fn(|j| {
                    self.hessian[i][j] * rhs.value
                        + self.value * rhs.hessian[i][j]
                        + self.gradient[i] * rhs.gradient[j]
                        + rhs.gradient[i] * self.gradient[j]
                })
            }),
        }
    }

    fn quotient(self, rhs: Self) -> Self {
        // Differentiate the identity self = quotient * rhs, using the computed quotient.
        let value = self.value / rhs.value;
        let gradient = from_fn(|i| (self.gradient[i] - value * rhs.gradient[i]) / rhs.value);
        let hessian = from_fn(|i| {
            from_fn(|j| {
                (self.hessian[i][j]
                    - value * rhs.hessian[i][j]
                    - gradient[i] * rhs.gradient[j]
                    - rhs.gradient[i] * gradient[j])
                    / rhs.value
            })
        });
        Self {
            value,
            gradient,
            hessian,
        }
    }
}

impl<const N: usize> Real for Dual2<N> {
    fn from_f64(value: f64) -> Self {
        Self {
            value,
            gradient: [0.0; N],
            hessian: [[0.0; N]; N],
        }
    }

    fn value(self) -> f64 {
        self.value
    }

    fn map_unary(self, value: f64, first: f64, second: f64) -> Self {
        Self {
            value,
            gradient: self.gradient.map(|entry| first * entry),
            hessian: from_fn(|i| {
                from_fn(|j| {
                    first * self.hessian[i][j] + second * self.gradient[i] * self.gradient[j]
                })
            }),
        }
    }

    fn compose_external<const M: usize>(
        value: f64,
        partials: &[f64; M],
        second_partials: &[[f64; M]; M],
        arguments: &[Self; M],
    ) -> Self {
        let gradient = from_fn(|i| (0..M).map(|k| partials[k] * arguments[k].gradient[i]).sum());
        // Compute H_ext * J once. The result Hessian is Jᵀ * (H_ext * J) + Σ ∂_k F * H_k.
        let projected: [[f64; N]; M] = from_fn(|k| {
            from_fn(|j| {
                (0..M)
                    .map(|l| second_partials[k][l] * arguments[l].gradient[j])
                    .sum()
            })
        });
        let hessian = from_fn(|i| {
            from_fn(|j| {
                (0..M)
                    .map(|k| {
                        partials[k] * arguments[k].hessian[i][j]
                            + arguments[k].gradient[i] * projected[k][j]
                    })
                    .sum()
            })
        });
        Self {
            value,
            gradient,
            hessian,
        }
    }
}

impl<const N: usize> Add for Dual2<N> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value + rhs.value,
            gradient: from_fn(|i| self.gradient[i] + rhs.gradient[i]),
            hessian: from_fn(|i| from_fn(|j| self.hessian[i][j] + rhs.hessian[i][j])),
        }
    }
}

impl<const N: usize> Sub for Dual2<N> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            value: self.value - rhs.value,
            gradient: from_fn(|i| self.gradient[i] - rhs.gradient[i]),
            hessian: from_fn(|i| from_fn(|j| self.hessian[i][j] - rhs.hessian[i][j])),
        }
    }
}

impl<const N: usize> Mul for Dual2<N> {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        self.product(rhs)
    }
}

impl<const N: usize> Div for Dual2<N> {
    type Output = Self;

    fn div(self, rhs: Self) -> Self {
        self.quotient(rhs)
    }
}

impl<const N: usize> Neg for Dual2<N> {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            value: -self.value,
            gradient: self.gradient.map(|entry| -entry),
            hessian: self.hessian.map(|row| row.map(|entry| -entry)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Dual, Dual2, Real, lift};

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= 1e-12, "{actual} != {expected}");
    }

    fn mixed_polynomial<R: Real, const N: usize>(x: &[R; N]) -> R {
        let mut result = x[0] * x[5] * x[11];
        for (i, &xi) in x.iter().enumerate() {
            result = result + R::from_f64(0.5 * (i + 1) as f64) * xi.powi(2);
        }
        for (i, pair) in x.windows(2).enumerate() {
            result = result + R::from_f64((i + 2) as f64) * pair[0] * pair[1];
        }
        result
    }

    #[test]
    fn gradient_and_mixed_hessian_for_twelve_variables() {
        const N: usize = 12;
        let x = std::array::from_fn::<_, N, _>(|i| (i + 1) as f64);
        let first = mixed_polynomial(&std::array::from_fn::<_, N, _>(|i| Dual::variable(x[i], i)));
        let second = mixed_polynomial(&std::array::from_fn::<_, N, _>(|i| {
            Dual2::variable(x[i], i)
        }));
        // Closed-form gradient from the quadratic and the three-variable product.
        let expected = [
            77.0, 15.0, 31.0, 53.0, 81.0, 127.0, 155.0, 201.0, 253.0, 311.0, 375.0, 282.0,
        ];
        close(first.value(), mixed_polynomial(&x));
        close(second.value(), mixed_polynomial(&x));
        assert_eq!(first.gradient(), &expected);
        assert_eq!(second.gradient(), &expected);
        let expected_hessian = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let a = i.min(j);
                let b = i.max(j);
                match (a, b) {
                    _ if a == b => (a + 1) as f64,
                    _ if a + 1 == b => (a + 2) as f64,
                    (0, 5) => x[11],
                    (0, 11) => x[5],
                    (5, 11) => x[0],
                    _ => 0.0,
                }
            })
        });
        assert_eq!(second.hessian(), &expected_hessian);
    }

    #[test]
    fn lift_applies_both_second_order_chain_rule_terms() {
        // F(a,b) = a² + ab + 3b², a = x², b = xy + y², at (x,y) = (2,3).
        fn evaluate<R: Real>(x: R, y: R) -> R {
            lift(
                751.0,
                &[23.0, 94.0],
                &[[2.0, 1.0], [1.0, 6.0]],
                &[x * x, x * y + y * y],
            )
        }
        assert_eq!(evaluate(2.0, 3.0), 751.0);
        let first = evaluate(Dual::<2>::variable(2.0, 0), Dual::variable(3.0, 1));
        let second = evaluate(Dual2::<2>::variable(2.0, 0), Dual2::variable(3.0, 1));
        assert_eq!(first.value(), 751.0);
        assert_eq!(second.value(), 751.0);
        assert_eq!(first.gradient(), &[374.0, 752.0]);
        assert_eq!(second.gradient(), &[374.0, 752.0]);
        assert_eq!(second.hessian(), &[[156.0, 270.0], [270.0, 572.0]]);
    }

    #[test]
    fn quotient_has_the_analytic_mixed_curvature() {
        let q = Dual2::<2>::variable(6.0, 0) / Dual2::variable(2.0, 1);
        assert_eq!(q.value(), 3.0);
        assert_eq!(q.gradient(), &[0.5, -1.5]);
        assert_eq!(q.hessian(), &[[0.0, -0.25], [-0.25, 1.5]]);
    }

    #[test]
    fn smooth_intrinsics_and_powers() {
        fn f<R: Real>(x: R) -> R {
            x.ln() + x.sqrt() + x.exp() + x.sin() + x.cos() + x.powf(3.5) + x.powi(-2)
        }
        let x = 1.5_f64;
        let first = f(Dual::<1>::variable(x, 0));
        let second = f(Dual2::<1>::variable(x, 0));
        let gradient = 1.0 / x + 0.5 / x.sqrt() + x.exp() + x.cos() - x.sin() + 3.5 * x.powf(2.5)
            - 2.0 * x.powi(-3);
        let hessian = -1.0 / x.powi(2) - 0.25 * x.powf(-1.5) + x.exp() - x.sin() - x.cos()
            + 8.75 * x.powf(1.5)
            + 6.0 * x.powi(-4);
        close(first.value(), f(x));
        close(second.value(), f(x));
        close(first.gradient()[0], gradient);
        close(second.gradient()[0], gradient);
        close(second.hessian()[0][0], hessian);

        let zero = Dual2::<1>::variable(0.0, 0);
        assert_eq!(zero.powi(0).gradient(), &[0.0]);
        assert_eq!(zero.powi(1).gradient(), &[1.0]);
        assert_eq!(zero.powi(2).hessian(), &[[2.0]]);
        assert_eq!(zero.powf(2.0).hessian(), &[[2.0]]);
        assert_eq!(Dual2::<1>::from_f64(1.0).powi(i32::MIN).value(), 1.0);
    }

    #[test]
    fn active_branches_follow_only_the_primal_value() {
        let lower = Dual2::<3>::variable(1.0, 0);
        let upper = Dual2::<3>::variable(3.0, 2);
        let same_primal = Dual2::<3>::variable(1.0, 1);
        assert_eq!(lower.min(same_primal).gradient(), &[1.0, 0.0, 0.0]);
        assert_eq!(same_primal.max(lower).gradient(), &[0.0, 1.0, 0.0]);
        for (x, expected) in [(0.0, lower), (1.0, same_primal), (4.0, upper)] {
            let result = Dual2::<3>::variable(x, 1).project(lower, upper);
            assert_eq!(result.value(), expected.value());
            assert_eq!(result.gradient(), expected.gradient());
            assert_eq!(result.hessian(), expected.hessian());
        }
        let tied = Dual2::<3>::variable(3.0, 1).project(lower, upper);
        assert_eq!(tied.gradient(), &[0.0, 1.0, 0.0]);
        let curved = lower.powi(2);
        assert_eq!((-curved).abs().hessian(), curved.hessian());
    }
}
