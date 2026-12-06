//! Local equations of passive links.

use crate::gas::eos::Eos;
use crate::network::Resistance;
use crate::real::Real;

use super::pipe::{ElementError, IsothermalGas, cross_section, validate_positive, validate_state};

// Plan L4: at |ṁ| ≥ 10⁻⁶ ṁ_ref, this perturbs |ṁ| by at most 5 × 10⁻⁹ relative.
const RELATIVE_DRAG_SMOOTHING: f64 = 1e-10;

/// Signed drop from a fixed loss, using the drag smoothing scale and vanishing at zero flow.
pub(super) fn fixed_pressure_drop<R: Real>(
    pressure_loss_pa: f64,
    mass: R,
    flow_reference_kg_s: f64,
) -> Result<R, ElementError> {
    if !pressure_loss_pa.is_finite() || pressure_loss_pa < 0.0 {
        return Err(ElementError::InvalidParameter("fixed pressure loss"));
    }
    // GasLib §2.3 and Tasseff et al., equations (10a,b): the loss follows the flow direction.
    // Scaling the sign formula avoids overflow when the flow is large.
    let epsilon = flow_reference_kg_s * RELATIVE_DRAG_SMOOTHING;
    validate_positive(epsilon, "resistor regularization scale")?;
    let scale = mass.value().abs().max(epsilon);
    let ratio = mass / R::from_f64(scale);
    let sign = ratio / (ratio.powi(2) + R::from_f64((epsilon / scale).powi(2))).sqrt();
    Ok(R::from_f64(pressure_loss_pa) * sign)
}

/// A short pipe, a valve with a fixed state, or a resistive element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PassiveElement {
    /// Equal absolute pressure at both ends.
    ShortPipe,
    /// Equal end pressures when open and zero through-flow when closed.
    Valve { open: bool },
    /// A dimensionless local loss or a prescribed pressure loss.
    Resistor(Resistance),
}

impl PassiveElement {
    /// Evaluates a local residual in Pa, or kg/s for a closed valve.
    ///
    /// The state order is initial absolute pressure (Pa), terminal absolute
    /// pressure (Pa), and signed mass flow (kg/s). Drag uses a positive mass
    /// flow reference in kg/s to set its regularization scale.
    pub fn residual<R: Real, E: Eos + ?Sized>(
        &self,
        state: &[R; 3],
        gas: &IsothermalGas<'_, E>,
        flow_reference_kg_s: f64,
    ) -> Result<R, ElementError> {
        validate_state(state)?;
        let [p_from, p_to, mass] = *state;
        let delta_p = p_from - p_to;
        let r = match *self {
            Self::ShortPipe | Self::Valve { open: true } => delta_p,
            Self::Valve { open: false } => mass,
            Self::Resistor(Resistance::FixedLoss { pressure_loss_pa }) => {
                delta_p - fixed_pressure_drop(pressure_loss_pa, mass, flow_reference_kg_s)?
            }
            Self::Resistor(Resistance::Drag { zeta, diameter_m }) => {
                if !zeta.is_finite() || zeta < 0.0 {
                    return Err(ElementError::InvalidParameter("dimensionless drag factor"));
                }
                let diameter = diameter_m.metres();
                validate_positive(diameter, "resistor diameter")?;
                let epsilon = flow_reference_kg_s * RELATIVE_DRAG_SMOOTHING;
                validate_positive(epsilon, "resistor regularization scale")?;
                let upstream = if mass.value() < 0.0 { p_to } else { p_from };
                let (rho, _) = gas.density(upstream)?;
                let area = cross_section(diameter);
                let scale = mass.value().abs().max(epsilon);
                let magnitude = R::from_f64(scale)
                    * ((mass / R::from_f64(scale)).powi(2)
                        + R::from_f64((epsilon / scale).powi(2)))
                    .sqrt();
                delta_p - R::from_f64(zeta / (2.0 * area * area)) * mass * magnitude / rho
            }
        };
        if !r.value().is_finite() {
            return Err(ElementError::InvalidParameter("nonfinite passive residual"));
        }
        Ok(r)
    }
}
