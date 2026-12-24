//! IEC 60534-2-1 §7 compressible turbulent sizing at a known effective Cv.
use crate::elements::Constraint;
use crate::real::Real;
use thiserror::Error;

/// Installed characteristics at the specified travel and in one flow direction.
#[derive(Clone, Copy, Debug)]
pub struct InstalledFactors {
    x_tp: f64,
    piping_factor: f64,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CvError {
    #[error("invalid Cv model parameter or port state: {0}")]
    Parameter(&'static str),
    #[error("reverse flow requires installed reverse-direction characteristics")]
    ReverseCharacteristics,
}

impl InstalledFactors {
    /// xT characterizes the bare valve; xTP and Fp include attached fittings.
    pub fn new(x_t: f64, x_tp: f64, piping_factor: f64) -> Result<Self, CvError> {
        // IEC 60534-2-1:2011 §1. xT, rather than the installation correction, has the 0.84 limit.
        if !(x_t > 0.0 && x_t <= 0.84) {
            return Err(CvError::Parameter("x_t"));
        }
        if !x_tp.is_finite() || x_tp <= 0.0 {
            return Err(CvError::Parameter("x_tp"));
        }
        if !piping_factor.is_finite() || piping_factor <= 0.0 {
            return Err(CvError::Parameter("piping_factor"));
        }
        Ok(Self {
            x_tp,
            piping_factor,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CvValve {
    rated_cv: f64,
    forward: InstalledFactors,
    reverse: Option<InstalledFactors>,
}

#[derive(Clone, Copy, Debug)]
pub struct PortState<R> {
    pub pressure_pa_abs: R,
    pub density_kg_m3: R,
    /// Isentropic exponent κ = ρc²/p at the port, equal to cp/cv for a perfect gas.
    pub isentropic_exponent: R,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CvMode {
    Closed,
    EqualPressure,
    Subcritical,
    CriticalBoundary,
    Choked,
}

#[derive(Clone, Copy, Debug)]
pub struct CvResult<R> {
    pub mode: CvMode,
    /// kg/s in the explicitly closed mode, (kg/s)^2 otherwise.
    pub residual: R,
    /// Predicted flow in kg/s, signed from the first to the second port.
    pub mass_flow_capacity_kg_s: f64,
}

impl CvValve {
    pub fn new(
        rated_cv: f64,
        diameter_mm: f64,
        forward: InstalledFactors,
        reverse: Option<InstalledFactors>,
    ) -> Result<Self, CvError> {
        // IEC 60534-2-1:2011 §1 and table 1: N18 = 1 for Cv with d in mm.
        if !rated_cv.is_finite()
            || rated_cv <= 0.0
            || !diameter_mm.is_finite()
            || diameter_mm <= 0.0
            || rated_cv / diameter_mm.powi(2) >= 0.047
        {
            return Err(CvError::Parameter("rated Cv or nominal diameter"));
        }
        Ok(Self {
            rated_cv,
            forward,
            reverse,
        })
    }

    /// Prescribed effective Cv. A shut valve decouples the two port pressures.
    pub fn evaluate<R: Real>(
        &self,
        first: PortState<R>,
        second: PortState<R>,
        mass_flow: R,
        cv: R,
    ) -> Result<CvResult<R>, CvError> {
        if !cv.value().is_finite() || cv.value() < 0.0 || cv.value() > self.rated_cv {
            return Err(CvError::Parameter("effective Cv"));
        }
        if !mass_flow.value().is_finite() {
            return Err(CvError::Parameter("mass flow"));
        }
        if cv.value() == 0.0 {
            return Ok(CvResult {
                mode: CvMode::Closed,
                residual: mass_flow,
                mass_flow_capacity_kg_s: 0.0,
            });
        }
        let (mode, square) = self.signed_capacity_squared(first, second, cv)?;
        Ok(CvResult {
            mode,
            residual: mass_flow * mass_flow.abs() - square,
            mass_flow_capacity_kg_s: square.value().abs().sqrt().copysign(square.value()),
        })
    }

    /// Free-command constraints for an NLP. At zero Cv the equality still enforces zero flow.
    pub fn constraints<R: Real>(
        &self,
        first: PortState<R>,
        second: PortState<R>,
        mass_flow: R,
        cv: R,
    ) -> Result<[Constraint<R>; 3], CvError> {
        if !cv.value().is_finite() || !mass_flow.value().is_finite() {
            return Err(CvError::Parameter("nonfinite NLP trial"));
        }
        let (_, square) = self.signed_capacity_squared(first, second, cv)?;
        Ok([
            Constraint::Equality(mass_flow * mass_flow.abs() - square),
            Constraint::NonNegative(cv),
            Constraint::NonNegative(R::from_f64(self.rated_cv) - cv),
        ])
    }

    fn signed_capacity_squared<R: Real>(
        &self,
        first: PortState<R>,
        second: PortState<R>,
        cv: R,
    ) -> Result<(CvMode, R), CvError> {
        for p in [first.pressure_pa_abs, second.pressure_pa_abs] {
            if !p.value().is_finite() || p.value() <= 0.0 {
                return Err(CvError::Parameter("absolute port pressure"));
            }
        }
        let (up, down, factors, sign) =
            if first.pressure_pa_abs.value() >= second.pressure_pa_abs.value() {
                (first, second, self.forward, 1.0)
            } else {
                (
                    second,
                    first,
                    self.reverse.ok_or(CvError::ReverseCharacteristics)?,
                    -1.0,
                )
            };
        // IEC 60534-2-1 writes γ for a perfect gas; the real-gas expansion uses κ.
        let gamma = up.isentropic_exponent.value();
        if !(1.08 < gamma && gamma < 1.65) {
            return Err(CvError::Parameter(
                "upstream isentropic exponent outside IEC domain",
            ));
        }
        if !up.density_kg_m3.value().is_finite() || up.density_kg_m3.value() <= 0.0 {
            return Err(CvError::Parameter("upstream density"));
        }
        // IEC 60534-2-1:2011 §7, equations 5, 9 to 12. N6=27.3 when p is in bar,
        // rho in kg/m³, W in kg/h and the valve coefficient is US Cv.
        let x = (up.pressure_pa_abs - down.pressure_pa_abs) / up.pressure_pa_abs;
        let critical = up.isentropic_exponent * R::from_f64(factors.x_tp / 1.4);
        let mode = if x.value() == 0.0 {
            CvMode::EqualPressure
        } else if x.value() < critical.value() {
            CvMode::Subcritical
        } else if x.value() == critical.value() {
            CvMode::CriticalBoundary
        } else {
            CvMode::Choked
        };
        let u = x.min(critical);
        let y = R::from_f64(1.0) - u / (R::from_f64(3.0) * critical);
        let coefficient = cv * y * R::from_f64(factors.piping_factor * 27.3 / 3600.0);
        let square = R::from_f64(sign / 100_000.0)
            * coefficient.powi(2)
            * up.pressure_pa_abs
            * up.density_kg_m3
            * u;
        if !square.value().is_finite() {
            return Err(CvError::Parameter("nonfinite capacity"));
        }
        Ok((mode, square))
    }
}
