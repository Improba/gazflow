//! Coefficients and conservative stage rule of the TR-BDF2 method.

use super::TransientState;

/// Intermediate time fraction of the L-stable TR-BDF2 pair.
pub const TR_BDF2_GAMMA: f64 = 2.0 - std::f64::consts::SQRT_2;
pub(crate) const IMPLICIT_WEIGHT: f64 = TR_BDF2_GAMMA / 2.0;
pub(crate) const INITIAL_BDF_WEIGHT: f64 =
    -(1.0 - TR_BDF2_GAMMA) * (1.0 - TR_BDF2_GAMMA) / (TR_BDF2_GAMMA * (2.0 - TR_BDF2_GAMMA));

/// Boundary-flux weights corresponding to the initial, trapezoidal and final states.
pub fn tr_bdf2_mass_weights() -> [f64; 3] {
    let through_trapezoid = (1.0 - INITIAL_BDF_WEIGHT) * IMPLICIT_WEIGHT;
    [through_trapezoid, through_trapezoid, IMPLICIT_WEIGHT]
}

#[derive(Clone, Copy)]
pub(crate) enum StageScheme<'a> {
    Euler,
    Trapezoidal,
    Bdf { initial: &'a TransientState },
}

impl StageScheme<'_> {
    /// Physical time between the accepted state supplying the history of a stage and the
    /// instant of that stage, for a stage weight `seconds`. Euler: `Δt`. TR-BDF2 stages both
    /// receive `γΔt/2`: the trapezoid runs from `tⁿ` to `tⁿ + γΔt`, that is `2 × (γΔt/2)`;
    /// the BDF stage runs from the intermediate state to `tⁿ + Δt`, that is
    /// `(1 − γ)Δt = √2 × (γΔt/2)`.
    pub(crate) fn elapsed_seconds(self, seconds: f64) -> f64 {
        match self {
            Self::Euler => seconds,
            Self::Trapezoidal => 2.0 * seconds,
            Self::Bdf { .. } => seconds * ((1.0 - TR_BDF2_GAMMA) / IMPLICIT_WEIGHT),
        }
    }
}
