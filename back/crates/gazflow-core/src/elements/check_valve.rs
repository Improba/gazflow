//! Ideal check valve in the declared positive mass-flow direction.

use crate::real::Real;

use super::Constraint;
use super::complementarity::{NcpMethod, Region, Scales, finite, region, validate_tolerance};
use super::pipe::{ElementError, validate_state};

/// Mode read from the two complementary margins of an ideal check valve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckValveMode {
    /// A positive flow at equal pressures.
    Passing,
    /// Zero flow against a strictly adverse pressure difference.
    Blocked,
    /// Equal pressures and zero flow.
    Coincident,
    /// A state outside the local law.
    OutOfLaw,
}

/// Ideal anti-return law without cracking pressure or loss when open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckValve {
    scales: Scales,
}

impl CheckValve {
    /// Constructs a local check valve with positive mass-flow and pressure scales.
    pub fn new(scales: Scales) -> Self {
        Self { scales }
    }

    fn pair<R: Real>(&self, state: &[R; 3]) -> Result<(R, R), ElementError> {
        validate_state(state)?;
        let [p1, p2, flow] = *state;
        Ok((
            finite(self.scales.flow(flow))?,
            finite(self.scales.pressure(p2 - p1))?,
        ))
    }

    /// Evaluates the dimensionless equation with state `[p1 Pa abs, p2 Pa abs, ṁ kg/s]`.
    pub fn residual<R: Real>(&self, state: &[R; 3], method: NcpMethod) -> Result<R, ElementError> {
        let (a, b) = self.pair(state)?;
        finite(method.lower_bound(a, b))
    }

    /// Returns the dimensionless flow/pressure complementarity pair for nonlinear optimization.
    pub fn constraints<R: Real>(&self, state: &[R; 3]) -> Result<[Constraint<R>; 1], ElementError> {
        let (left, right) = self.pair(state)?;
        Ok([Constraint::Complementarity { left, right }])
    }

    /// Classifies a point with a dimensionless tolerance applied to each scaled margin.
    pub fn mode_of(
        &self,
        state: &[f64; 3],
        tolerance: f64,
    ) -> Result<CheckValveMode, ElementError> {
        validate_tolerance(tolerance)?;
        let (a, b) = self.pair(state)?;
        Ok(match region(a, b, None, tolerance) {
            Region::Lower if b > tolerance => CheckValveMode::Blocked,
            Region::Lower => CheckValveMode::Coincident,
            Region::Interior => CheckValveMode::Passing,
            _ => CheckValveMode::OutOfLaw,
        })
    }
}
