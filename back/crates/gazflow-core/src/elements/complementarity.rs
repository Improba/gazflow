//! Scaled nonlinear complementarity operators for local element laws.

use crate::real::Real;

use super::pipe::ElementError;

/// Form used to evaluate a nonlinear complementarity or box residual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NcpMethod {
    /// Active branch selection by minimum or by projection onto flow bounds.
    #[default]
    Min,
    /// Fischer-Burmeister form, with a symmetric generalized derivative at the origin.
    FischerBurmeister,
}

/// Independent positive scales for mass flow and pressure difference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scales {
    flow_kg_s: f64,
    pressure_pa: f64,
}

impl Scales {
    /// Creates scales in kg/s and Pa.
    pub fn new(flow_kg_s: f64, pressure_pa: f64) -> Result<Self, ElementError> {
        super::pipe::validate_positive(flow_kg_s, "complementarity flow scale, kg/s")?;
        super::pipe::validate_positive(pressure_pa, "complementarity pressure scale, Pa")?;
        Ok(Self {
            flow_kg_s,
            pressure_pa,
        })
    }

    pub(super) fn flow<R: Real>(self, flow: R) -> R {
        flow / R::from_f64(self.flow_kg_s)
    }

    pub(super) fn flow_reference_kg_s(self) -> f64 {
        self.flow_kg_s
    }

    pub(super) fn pressure<R: Real>(self, pressure: R) -> R {
        pressure / R::from_f64(self.pressure_pa)
    }
}

/// The minimum of the two dimensionless margins. At equality the first argument is active.
pub fn ncp_min<R: Real>(left: R, right: R) -> R {
    left.min(right)
}

/// Closed interval projection. For a nondegenerate interval the argument branch
/// is active at a boundary. A degenerate interval always returns its lower endpoint.
pub fn project_interval<R: Real>(argument: R, lower: R, upper: R) -> R {
    if lower.value() == upper.value() {
        lower
    } else {
        argument.project(lower, upper)
    }
}

/// Scaled Fischer-Burmeister function `a + b - hypot(a,b)`.
///
/// At `(0,0)` the norm uses a symmetric supporting gradient, and there is no classical Hessian.
pub fn fischer_burmeister<R: Real>(left: R, right: R) -> R {
    let (left_value, right_value) = (left.value(), right.value());
    let scale = left_value.abs().max(right_value.abs());
    if scale == 0.0 {
        return R::from_f64(1.0 - std::f64::consts::FRAC_1_SQRT_2) * (left + right);
    }
    let a = left_value / scale;
    let b = right_value / scale;
    let norm = a.hypot(b);
    let sum = a + b;
    let value = if left_value > 0.0 && right_value > 0.0 {
        // Rationalized difference. Multiplying by the smaller original input
        // also preserves positive residuals when its scaled value underflows.
        left_value.min(right_value) * (2.0 / (sum + norm))
    } else {
        scale * (sum - norm)
    };
    let u = a / norm;
    let v = b / norm;
    let derivative = |x: f64, y: f64| {
        if x > 0.0 {
            y.powi(2) / (1.0 + x)
        } else {
            1.0 - x
        }
    };
    let curvature = |x: f64| (x / norm) / scale;
    let mixed = curvature(u * v);
    R::compose_external(
        value,
        &[derivative(u, v), derivative(v, u)],
        &[
            [-curvature(v.powi(2)), mixed],
            [mixed, -curvature(u.powi(2))],
        ],
        &[left, right],
    )
}

impl NcpMethod {
    pub(super) fn lower_bound<R: Real>(self, a: R, b: R) -> R {
        match self {
            Self::Min => ncp_min(a, b),
            Self::FischerBurmeister => fischer_burmeister(a, b),
        }
    }

    pub(super) fn box_bound<R: Real>(self, a: R, b: R, upper: R) -> R {
        if upper.value() == 0.0 {
            return a;
        }
        match self {
            Self::Min => a - project_interval(a - b, R::from_f64(0.0), upper),
            Self::FischerBurmeister => fischer_burmeister(a, -fischer_burmeister(upper - a, -b)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Region {
    Lower,
    Interior,
    Upper,
    Degenerate,
    Invalid,
}

pub(super) fn region(a: f64, b: f64, upper: Option<f64>, tolerance: f64) -> Region {
    if a < -tolerance || upper.is_some_and(|upper| a - upper > tolerance) {
        return Region::Invalid;
    }
    if upper == Some(0.0) {
        return Region::Degenerate;
    }
    let at_lower = a <= tolerance;
    let at_upper = upper.is_some_and(|upper| upper - a <= tolerance);
    if at_lower && b >= -tolerance {
        Region::Lower
    } else if at_upper && b <= tolerance {
        Region::Upper
    } else if !at_lower && !at_upper && b.abs() <= tolerance {
        Region::Interior
    } else {
        Region::Invalid
    }
}

pub(super) fn validate_tolerance(tolerance: f64) -> Result<(), ElementError> {
    if tolerance.is_finite() && tolerance >= 0.0 {
        Ok(())
    } else {
        Err(ElementError::InvalidParameter(
            "dimensionless mode tolerance",
        ))
    }
}

pub(super) fn finite<R: Real>(value: R) -> Result<R, ElementError> {
    if value.value().is_finite() {
        Ok(value)
    } else {
        Err(ElementError::InvalidParameter(
            "nonfinite complementarity margin",
        ))
    }
}
