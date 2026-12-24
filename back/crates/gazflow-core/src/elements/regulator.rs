//! Local regulator equation and constraints for service, forced bypass and forced closure.

use crate::real::Real;

use super::Constraint;
use super::complementarity::{NcpMethod, Region, Scales, finite, region, validate_tolerance};
use super::pipe::{ElementError, validate_positive, validate_state};

/// Declared measurement or benchmark matching a fixed pressure loss and a mass flow.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenLossReference {
    pressure_loss_pa: f64,
    flow_kg_s: f64,
    source: Box<str>,
}

impl OpenLossReference {
    /// Original fixed pressure loss, in Pa.
    pub fn pressure_loss_pa(&self) -> f64 {
        self.pressure_loss_pa
    }

    /// Mass flow at the documented reference point, in kg/s.
    pub fn flow_kg_s(&self) -> f64 {
        self.flow_kg_s
    }

    /// Source of the matching point.
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// Fully open pressure drop, with optional calibration provenance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpenLoss {
    coefficient: f64,
    fixed_pressure_loss_pa: f64,
    reference: Option<OpenLossReference>,
}

impl OpenLoss {
    /// Configures a native coefficient in Pa/(kg/s)². A zero coefficient is valid.
    pub fn quadratic(coefficient: f64) -> Result<Self, ElementError> {
        nonnegative(
            coefficient,
            "fully open pressure loss coefficient, Pa/(kg/s)²",
        )?;
        Ok(Self {
            coefficient,
            fixed_pressure_loss_pa: 0.0,
            reference: None,
        })
    }

    /// Adds the fixed terminal losses in Pa without a calibration reference.
    pub(crate) fn with_fixed_pressure_loss(
        mut self,
        pressure_loss_pa: f64,
    ) -> Result<Self, ElementError> {
        nonnegative(pressure_loss_pa, "fixed regulator pressure loss, Pa")?;
        self.fixed_pressure_loss_pa = pressure_loss_pa;
        Ok(self)
    }

    /// Matches a fixed loss at a documented positive mass flow. SI conversion
    /// of any normal-volume reference is the responsibility of the caller.
    pub fn from_fixed_loss(
        pressure_loss_pa: f64,
        flow_kg_s: f64,
        source: impl Into<Box<str>>,
    ) -> Result<Self, ElementError> {
        nonnegative(pressure_loss_pa, "reference pressure loss, Pa")?;
        validate_positive(flow_kg_s, "open loss reference flow, kg/s")?;
        let source = source.into();
        if source.trim().is_empty() {
            return Err(ElementError::InvalidParameter("open loss reference source"));
        }
        let mut loss = Self::quadratic(pressure_loss_pa / flow_kg_s / flow_kg_s)?;
        if pressure_loss_pa > 0.0 && loss.coefficient == 0.0 {
            return Err(ElementError::InvalidParameter(
                "open loss coefficient underflow",
            ));
        }
        loss.reference = Some(OpenLossReference {
            pressure_loss_pa,
            flow_kg_s,
            source,
        });
        Ok(loss)
    }

    pub(crate) fn coefficient(&self) -> f64 {
        self.coefficient
    }

    /// Calibration provenance if the coefficient came from a fixed loss.
    pub fn reference(&self) -> Option<&OpenLossReference> {
        self.reference.as_ref()
    }

    /// Quadratic part of the fully open pressure drop in Pa.
    /// Negative trial flow extends this part as zero.
    pub fn pressure_loss<R: Real>(&self, flow_kg_s: R) -> R {
        let forward = flow_kg_s.max(R::from_f64(0.0));
        R::from_f64(self.coefficient) * forward * forward
    }

    /// Fully open pressure drop of the service branch in Pa: the quadratic part plus the
    /// fixed terminal losses `Δp_in + Δp_out`.
    ///
    /// The anti-return law of the service command admits only `ṁ ≥ 0`, so the fixed losses
    /// are a constant of that branch: exact for every `ṁ > 0`, without any regularization of
    /// the flow sign. At `ṁ = 0` the complementarity closes the regulator whenever
    /// `p₂ ≥ min(setpoint, p₁ − Δp_in − Δp_out)`, the zero-flow limit of the set-valued loss.
    /// Negative trial flows keep the same constant (see `docs/science/model/03-elements.md`).
    fn service_pressure_loss<R: Real>(&self, flow_kg_s: R) -> R {
        self.pressure_loss(flow_kg_s) + R::from_f64(self.fixed_pressure_loss_pa)
    }
}

/// Additional technical bounds on a regulator carrying positive flow in service.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ServiceLimits {
    /// Optional minimum absolute upstream pressure, in Pa.
    pub min_inlet_pressure_pa_abs: Option<f64>,
    /// Optional maximum absolute downstream pressure, in Pa.
    pub max_outlet_pressure_pa_abs: Option<f64>,
    /// Optional minimum pressure reduction of the valve, in Pa, measured as
    /// `p_open − p2 = (p1 − Δp_in − k·ṁ²) − (p2 + Δp_out)`. The native quadratic loss
    /// `k·ṁ²` of the open regulator is counted with the terminal losses, outside the
    /// controlled reduction (see `docs/science/model/03-elements.md`).
    pub min_pressure_drop_pa: Option<f64>,
    /// Optional maximum pressure reduction of the valve, in Pa, on the same definition.
    pub max_pressure_drop_pa: Option<f64>,
}

/// Command parameters for the automatic regulator.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegulatorService {
    /// Absolute downstream pressure setpoint, in Pa. Without it, use the open pressure target.
    pub pressure_setpoint_pa_abs: Option<f64>,
    /// Optional positive-direction mass-flow setpoint, in kg/s.
    pub flow_setpoint_kg_s: Option<f64>,
    /// Optional upper mass-flow bound, in kg/s.
    pub max_flow_kg_s: Option<f64>,
    /// Pressure setpoint decrease per unit of mass flow, in Pa/(kg/s).
    pub droop_pa_per_kg_s: f64,
    /// Optional absolute upstream pressure setpoint, in Pa: the regulator throttles its flow
    /// so that the upstream pressure does not fall below it.
    pub inlet_pressure_setpoint_pa_abs: Option<f64>,
    /// Optional active lower limit of the absolute upstream pressure, in Pa. Unlike
    /// [`ServiceLimits`], it replaces the command when reached.
    pub min_inlet_pressure_pa_abs: Option<f64>,
    /// Optional active upper limit of the absolute downstream pressure, in Pa. Unlike
    /// [`ServiceLimits`], it replaces the command when reached.
    pub max_outlet_pressure_pa_abs: Option<f64>,
    /// Terminal pressure loss for the wide-open branch in service.
    pub open_loss: OpenLoss,
    /// Bounds separate from the scalar command equation.
    pub limits: ServiceLimits,
}

/// The internal bypass command and its independently declared signed flow bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bypass {
    /// Whether the topology declares an internal bypass. A separate path must be commanded separately.
    pub internal_available: bool,
    /// Optional signed lower bound, in kg/s.
    pub min_flow_kg_s: Option<f64>,
    /// Optional signed upper bound, in kg/s.
    pub max_flow_kg_s: Option<f64>,
}

#[cfg(feature = "nlp-ipopt")]
pub(crate) struct AdjustableDomain<R> {
    pub physics: Vec<Constraint<R>>,
    pub limits: Vec<(&'static str, R)>,
}

/// External command for the local regulator law.
#[derive(Clone, Debug, PartialEq)]
pub enum RegulatorCommand {
    /// Automatic pressure or flow control with an anti-return law.
    InService(RegulatorService),
    /// Ideal pressure equality with a separately declared signed flow interval.
    ForcedBypass(Bypass),
    /// Zero flow with independent end pressures.
    ForcedClosed,
}

/// Pressure branch selected by the two pressure targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PressureBranch {
    /// The pressure setpoint, including any droop, is lower than the open pressure.
    Regulating,
    /// The fully open pressure is limiting, or no pressure setpoint is supplied.
    WideOpen,
    /// Both pressure targets coincide.
    Coincident,
    /// The upstream pressure setpoint is the most restrictive pressure condition.
    InletSetpoint,
    /// The active minimum upstream pressure is the most restrictive pressure condition.
    InletMinimum,
    /// The active maximum downstream pressure is the most restrictive pressure condition.
    OutletMaximum,
}

/// Source of the effective upper flow bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowLimit {
    /// Upper technical or command bound below the requested flow, or no requested flow.
    Maximum,
    /// Flow setpoint below any upper bound.
    Setpoint,
    /// The two declared bounds are equal.
    Coincident,
}

/// Mode read from a candidate regulator state with a supplied scaled tolerance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegulatorMode {
    /// The automatic regulator blocks flow with a positive pressure margin.
    AutomaticClosed,
    /// The automatic regulator is at zero flow and on the pressure target.
    ClosingBoundary(PressureBranch),
    /// Positive flow controlled by the reported pressure branch.
    Pressure(PressureBranch),
    /// Flow is limited with unused pressure margin.
    FlowAtLimit(FlowLimit),
    /// The flow limit and pressure target hold simultaneously.
    FlowPressureBoundary(FlowLimit, PressureBranch),
    /// Zero-width flow interval, hence zero flow and no restriction from the command margin.
    ZeroFlowLimit,
    /// The forced closure command is satisfied.
    ForcedClosed,
    /// Forced bypass carries flow in the declared positive direction.
    BypassForward,
    /// Forced bypass carries zero flow.
    BypassStill,
    /// Forced bypass carries reverse flow permitted by the declared interval.
    BypassReverse,
    /// The command law is not satisfied.
    OutOfLaw,
    /// The command law is satisfied, but at least one separate technical bound is violated.
    OutsideTechnicalLimits,
}

/// Local regulator law with independent pressure and mass-flow scales.
#[derive(Clone, Debug, PartialEq)]
pub struct Regulator {
    scales: Scales,
    command: RegulatorCommand,
}

struct ServiceMargins<R> {
    flow: R,
    /// Largest normalized pressure excess `b`, over the open pressure, the downstream
    /// setpoint and the active upstream and downstream pressure conditions.
    pressure: R,
    /// The part of `pressure` that comes from the open pressure and the downstream setpoint.
    base_pressure: R,
    /// Excess of each active pressure condition, in the order of [`PressureBranch`]:
    /// upstream setpoint, minimum upstream pressure, maximum downstream pressure.
    active: [Option<(R, PressureBranch)>; 3],
    target_difference: Option<R>,
    upper: Option<(R, FlowLimit)>,
    technical: [Option<R>; 4],
}

impl RegulatorService {
    fn validate(&self) -> Result<(), ElementError> {
        optional(
            self.pressure_setpoint_pa_abs,
            "pressure setpoint, Pa abs",
            validate_positive,
        )?;
        optional(
            self.inlet_pressure_setpoint_pa_abs,
            "inlet pressure setpoint, Pa abs",
            validate_positive,
        )?;
        optional(
            self.min_inlet_pressure_pa_abs,
            "active minimum inlet pressure, Pa abs",
            validate_positive,
        )?;
        optional(
            self.max_outlet_pressure_pa_abs,
            "active maximum outlet pressure, Pa abs",
            validate_positive,
        )?;
        optional(self.flow_setpoint_kg_s, "flow setpoint, kg/s", nonnegative)?;
        optional(self.max_flow_kg_s, "maximum flow, kg/s", nonnegative)?;
        nonnegative(self.droop_pa_per_kg_s, "pressure droop, Pa/(kg/s)")?;
        let limits = self.limits;
        optional(
            limits.min_inlet_pressure_pa_abs,
            "minimum inlet pressure, Pa abs",
            validate_positive,
        )?;
        optional(
            limits.max_outlet_pressure_pa_abs,
            "maximum outlet pressure, Pa abs",
            validate_positive,
        )?;
        optional(
            limits.min_pressure_drop_pa,
            "minimum pressure reduction, Pa",
            nonnegative,
        )?;
        optional(
            limits.max_pressure_drop_pa,
            "maximum pressure reduction, Pa",
            nonnegative,
        )?;
        if inverted(limits.min_pressure_drop_pa, limits.max_pressure_drop_pa) {
            return Err(ElementError::InvalidParameter(
                "inverted service pressure-reduction bounds",
            ));
        }
        Ok(())
    }

    fn upper(&self) -> Option<(f64, FlowLimit)> {
        match (self.flow_setpoint_kg_s, self.max_flow_kg_s) {
            (Some(q), Some(max)) if q == max => Some((q, FlowLimit::Coincident)),
            (Some(q), Some(max)) if q > max => Some((max, FlowLimit::Maximum)),
            (Some(q), _) => Some((q, FlowLimit::Setpoint)),
            (None, Some(max)) => Some((max, FlowLimit::Maximum)),
            (None, None) => None,
        }
    }

    fn margins<R: Real>(
        &self,
        state: &[R; 3],
        scales: Scales,
        terminal_loss_pa: R,
    ) -> Result<ServiceMargins<R>, ElementError> {
        let [p1, p2, mass] = *state;
        nonnegative(
            terminal_loss_pa.value(),
            "regulator terminal pressure loss, Pa",
        )?;
        let open_target =
            finite(p1 - self.open_loss.service_pressure_loss(mass) - terminal_loss_pa)?;
        let setpoint = self
            .pressure_setpoint_pa_abs
            .map(|p| {
                finite(
                    R::from_f64(p)
                        - R::from_f64(self.droop_pa_per_kg_s) * mass.max(R::from_f64(0.0)),
                )
            })
            .transpose()?;
        let target = setpoint.map_or(open_target, |p| open_target.min(p));
        let target_difference = setpoint
            .map(|p| finite(scales.pressure(p - open_target)))
            .transpose()?;
        let flow = finite(scales.flow(mass))?;
        let base_pressure = finite(scales.pressure(p2 - target))?;
        // Each excess is positive when its condition is violated. The open pressure and the
        // downstream setpoint come first, so that on equality the former derivation stands.
        let mut pressure = base_pressure;
        let mut active = [None; 3];
        for (slot, excess) in active.iter_mut().zip([
            self.inlet_pressure_setpoint_pa_abs
                .map(|bound| (R::from_f64(bound) - p1, PressureBranch::InletSetpoint)),
            self.min_inlet_pressure_pa_abs
                .map(|bound| (R::from_f64(bound) - p1, PressureBranch::InletMinimum)),
            self.max_outlet_pressure_pa_abs
                .map(|bound| (p2 - R::from_f64(bound), PressureBranch::OutletMaximum)),
        ]) {
            if let Some((excess, branch)) = excess {
                let excess = finite(scales.pressure(excess))?;
                pressure = pressure.max(excess);
                *slot = Some((excess, branch));
            }
        }
        let upper = self
            .upper()
            .map(|(bound, source)| {
                finite(scales.flow(R::from_f64(bound))).map(|value| (value, source))
            })
            .transpose()?;
        // The pressure-reduction bounds belong to the controlled valve, between the internal
        // pressures (p1 - inlet loss) and (p2 + outlet loss), after the native quadratic
        // loss k·ṁ², which counts as a loss of the open path. The inlet and outlet pressure
        // limits stay on the end pressures p1 and p2, as declared at the flanges.
        let drop = open_target - p2;
        let limits = self.limits;
        let mut technical = [None; 4];
        for (slot, (bound, lhs, from_lower)) in technical.iter_mut().zip([
            (limits.min_inlet_pressure_pa_abs, p1, true),
            (limits.max_outlet_pressure_pa_abs, p2, false),
            (limits.min_pressure_drop_pa, drop, true),
            (limits.max_pressure_drop_pa, drop, false),
        ]) {
            if let Some(bound) = bound {
                let margin = lhs - R::from_f64(bound);
                *slot = Some(finite(scales.pressure(if from_lower {
                    margin
                } else {
                    -margin
                }))?);
            }
        }
        Ok(ServiceMargins {
            flow,
            pressure,
            base_pressure,
            active,
            target_difference,
            upper,
            technical,
        })
    }
}

impl ServiceMargins<f64> {
    /// The most restrictive pressure condition. An active condition replaces the open pressure
    /// and the downstream setpoint only when it is more restrictive beyond the tolerance, so
    /// that on equality the former reading stands; among active conditions the first of the
    /// enumeration wins.
    fn pressure_branch(&self, tolerance: f64) -> PressureBranch {
        let mut best: Option<(f64, PressureBranch)> = None;
        for (excess, branch) in self.active.into_iter().flatten() {
            if best.is_none_or(|(value, _)| excess > value) {
                best = Some((excess, branch));
            }
        }
        match best {
            Some((excess, branch)) if excess > self.base_pressure + tolerance => branch,
            _ => match self.target_difference {
                Some(gap) if gap < -tolerance => PressureBranch::Regulating,
                Some(gap) if gap <= tolerance => PressureBranch::Coincident,
                _ => PressureBranch::WideOpen,
            },
        }
    }

    fn mode(&self, tolerance: f64) -> RegulatorMode {
        let branch = self.pressure_branch(tolerance);
        let mode = match region(
            self.flow,
            self.pressure,
            self.upper.map(|(cap, _)| cap),
            tolerance,
        ) {
            Region::Lower if self.pressure > tolerance => RegulatorMode::AutomaticClosed,
            Region::Lower => RegulatorMode::ClosingBoundary(branch),
            Region::Interior => RegulatorMode::Pressure(branch),
            Region::Upper => {
                let (_, limit) = self.upper.expect("upper region requires a bound");
                if self.pressure < -tolerance {
                    RegulatorMode::FlowAtLimit(limit)
                } else {
                    RegulatorMode::FlowPressureBoundary(limit, branch)
                }
            }
            Region::Degenerate => RegulatorMode::ZeroFlowLimit,
            Region::Invalid => RegulatorMode::OutOfLaw,
        };
        if mode != RegulatorMode::OutOfLaw
            && self.flow > tolerance
            && self
                .technical
                .into_iter()
                .flatten()
                .any(|margin| margin < -tolerance)
        {
            RegulatorMode::OutsideTechnicalLimits
        } else {
            mode
        }
    }
}

impl Regulator {
    /// Validates the command and binds it to the supplied positive scales.
    pub fn new(scales: Scales, command: RegulatorCommand) -> Result<Self, ElementError> {
        match &command {
            RegulatorCommand::InService(service) => service.validate()?,
            RegulatorCommand::ForcedBypass(bypass) => {
                if !bypass.internal_available {
                    return Err(ElementError::InvalidParameter(
                        "regulator internal bypass is unavailable",
                    ));
                }
                if inverted(bypass.min_flow_kg_s, bypass.max_flow_kg_s)
                    || [bypass.min_flow_kg_s, bypass.max_flow_kg_s]
                        .into_iter()
                        .flatten()
                        .any(|q| !q.is_finite())
                {
                    return Err(ElementError::InvalidParameter(
                        "bypass signed flow bounds, kg/s",
                    ));
                }
            }
            RegulatorCommand::ForcedClosed => {}
        }
        Ok(Self { scales, command })
    }

    /// Evaluates the dimensionless command equation with state `[p1 Pa abs, p2 Pa abs, ṁ kg/s]`.
    /// Separate technical constraints still apply to a state with zero residual.
    pub fn residual<R: Real>(&self, state: &[R; 3], method: NcpMethod) -> Result<R, ElementError> {
        self.residual_with_open_loss(state, method, R::from_f64(0.0))
    }

    /// Command equation with an additional state-dependent terminal loss in Pa.
    /// The loss is used by the wide-open service branch.
    pub fn residual_with_open_loss<R: Real>(
        &self,
        state: &[R; 3],
        method: NcpMethod,
        terminal_loss_pa: R,
    ) -> Result<R, ElementError> {
        validate_state(state)?;
        let [p1, p2, q] = *state;
        finite(match &self.command {
            RegulatorCommand::InService(service) => {
                let margins = service.margins(state, self.scales, terminal_loss_pa)?;
                match margins.upper {
                    Some((cap, _)) => method.box_bound(margins.flow, margins.pressure, cap),
                    None => method.lower_bound(margins.flow, margins.pressure),
                }
            }
            RegulatorCommand::ForcedBypass(_) => self.scales.pressure(p2 - p1),
            RegulatorCommand::ForcedClosed => self.scales.flow(q),
        })
    }

    /// Domain of an adjustable regulator in its declared service state.
    #[cfg(feature = "nlp-ipopt")]
    pub(crate) fn adjustable_domain<R: Real>(
        &self,
        state: &[R; 3],
        terminal_loss_pa: R,
    ) -> Result<AdjustableDomain<R>, ElementError> {
        let RegulatorCommand::InService(service) = &self.command else {
            return Ok(AdjustableDomain {
                physics: self
                    .constraints_with_open_loss(state, terminal_loss_pa)?
                    .into_iter()
                    .flatten()
                    .collect(),
                limits: Vec::new(),
            });
        };
        validate_state(state)?;
        let [p1, p2, mass] = *state;
        let open_pressure =
            p1 - service.open_loss.service_pressure_loss(mass) - terminal_loss_pa;
        let flow = self.scales.flow(mass);
        let physics = vec![
            Constraint::NonNegative(flow),
            Constraint::NonNegative(self.scales.pressure(open_pressure - p2)),
        ];
        let margins = service.margins(state, self.scales, terminal_loss_pa)?;
        let labels = [
            "minimum inlet pressure",
            "maximum outlet pressure",
            "minimum pressure reduction",
            "maximum pressure reduction",
        ];
        let mut limits: Vec<_> = labels
            .into_iter()
            .zip(margins.technical)
            .filter_map(|(label, margin)| margin.map(|v| (label, v)))
            .collect();
        if let Some(maximum) = service.max_flow_kg_s {
            limits.push((
                "maximum commanded flow",
                self.scales.flow(R::from_f64(maximum)) - flow,
            ));
        }
        Ok(AdjustableDomain { physics, limits })
    }

    /// Returns dimensionless command and technical constraint rows on the same state.
    /// Empty slots correspond to rows absent in the supplied command or configuration.
    pub fn constraints<R: Real>(
        &self,
        state: &[R; 3],
    ) -> Result<[Option<Constraint<R>>; 8], ElementError> {
        self.constraints_with_open_loss(state, R::from_f64(0.0))
    }

    /// Constraint form using the same additional terminal loss as the command equation.
    pub fn constraints_with_open_loss<R: Real>(
        &self,
        state: &[R; 3],
        terminal_loss_pa: R,
    ) -> Result<[Option<Constraint<R>>; 8], ElementError> {
        validate_state(state)?;
        let [p1, p2, q] = *state;
        let mut rows = [None; 8];
        match &self.command {
            RegulatorCommand::InService(service) => {
                let margins = service.margins(state, self.scales, terminal_loss_pa)?;
                let (a, b) = (margins.flow, margins.pressure);
                match margins.upper {
                    None => rows[0] = Some(Constraint::Complementarity { left: a, right: b }),
                    Some((cap, _)) if cap.value() == 0.0 => rows[0] = Some(Constraint::Equality(a)),
                    Some((cap, _)) => {
                        let headroom = cap - a;
                        rows[..4].copy_from_slice(&[
                            Some(Constraint::NonNegative(a)),
                            Some(Constraint::NonNegative(headroom)),
                            Some(Constraint::NonNegative(finite(-a * b)?)),
                            Some(Constraint::NonNegative(finite(headroom * b)?)),
                        ]);
                    }
                }
                for (row, margin) in rows[4..].iter_mut().zip(margins.technical) {
                    if let Some(margin) = margin {
                        *row = Some(Constraint::NonNegative(finite(a * margin)?));
                    }
                }
            }
            RegulatorCommand::ForcedBypass(bypass) => {
                rows[0] = Some(Constraint::Equality(finite(self.scales.pressure(p2 - p1))?));
                for (row, margin) in rows[1..3].iter_mut().zip(self.bypass_margins(*bypass, q)?) {
                    *row = margin.map(Constraint::NonNegative);
                }
            }
            RegulatorCommand::ForcedClosed => {
                rows[0] = Some(Constraint::Equality(finite(self.scales.flow(q))?));
            }
        }
        Ok(rows)
    }

    /// Reads the local mode and admissibility using a dimensionless tolerance.
    pub fn mode_of(&self, state: &[f64; 3], tolerance: f64) -> Result<RegulatorMode, ElementError> {
        self.mode_of_with_open_loss(state, tolerance, 0.0)
    }

    /// Reads the mode with an additional terminal pressure loss in Pa.
    pub fn mode_of_with_open_loss(
        &self,
        state: &[f64; 3],
        tolerance: f64,
        terminal_loss_pa: f64,
    ) -> Result<RegulatorMode, ElementError> {
        validate_state(state)?;
        validate_tolerance(tolerance)?;
        let [p1, p2, q] = *state;
        Ok(match &self.command {
            RegulatorCommand::InService(service) => service
                .margins(state, self.scales, terminal_loss_pa)?
                .mode(tolerance),
            RegulatorCommand::ForcedBypass(bypass) => {
                let flow = finite(self.scales.flow(q))?;
                let gap = finite(self.scales.pressure(p2 - p1))?;
                if gap.abs() > tolerance {
                    RegulatorMode::OutOfLaw
                } else if self
                    .bypass_margins(*bypass, q)?
                    .into_iter()
                    .flatten()
                    .any(|margin| margin < -tolerance)
                {
                    RegulatorMode::OutsideTechnicalLimits
                } else if flow > tolerance {
                    RegulatorMode::BypassForward
                } else if flow < -tolerance {
                    RegulatorMode::BypassReverse
                } else {
                    RegulatorMode::BypassStill
                }
            }
            RegulatorCommand::ForcedClosed => {
                if finite(self.scales.flow(q))?.abs() <= tolerance {
                    RegulatorMode::ForcedClosed
                } else {
                    RegulatorMode::OutOfLaw
                }
            }
        })
    }

    /// Names violated technical bounds without replacing the command equation.
    pub(crate) fn violated_limits(
        &self,
        state: &[f64; 3],
        tolerance: f64,
        terminal_loss_pa: f64,
    ) -> Result<Vec<&'static str>, ElementError> {
        validate_state(state)?;
        validate_tolerance(tolerance)?;
        match &self.command {
            RegulatorCommand::InService(service) => {
                let margins = service.margins(state, self.scales, terminal_loss_pa)?;
                if margins.flow <= tolerance {
                    return Ok(Vec::new());
                }
                Ok(violations(
                    margins.technical,
                    [
                        "minimum inlet pressure",
                        "maximum outlet pressure",
                        "minimum pressure reduction",
                        "maximum pressure reduction",
                    ],
                    tolerance,
                ))
            }
            RegulatorCommand::ForcedBypass(bypass) => Ok(violations(
                self.bypass_margins(*bypass, state[2])?,
                ["minimum signed bypass flow", "maximum signed bypass flow"],
                tolerance,
            )),
            RegulatorCommand::ForcedClosed => Ok(Vec::new()),
        }
    }

    fn bypass_margins<R: Real>(
        &self,
        bypass: Bypass,
        flow: R,
    ) -> Result<[Option<R>; 2], ElementError> {
        let lower = bypass
            .min_flow_kg_s
            .map(|min| finite(self.scales.flow(flow - R::from_f64(min))))
            .transpose()?;
        let upper = bypass
            .max_flow_kg_s
            .map(|max| finite(self.scales.flow(R::from_f64(max) - flow)))
            .transpose()?;
        Ok([lower, upper])
    }
}

fn violations<const N: usize>(
    margins: [Option<f64>; N],
    labels: [&'static str; N],
    tolerance: f64,
) -> Vec<&'static str> {
    margins
        .into_iter()
        .zip(labels)
        .filter_map(|(margin, label)| {
            margin
                .is_some_and(|value| value < -tolerance)
                .then_some(label)
        })
        .collect()
}

fn inverted(lower: Option<f64>, upper: Option<f64>) -> bool {
    lower.zip(upper).is_some_and(|(lo, hi)| lo > hi)
}

fn nonnegative(value: f64, parameter: &'static str) -> Result<(), ElementError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(ElementError::InvalidParameter(parameter))
    }
}

fn optional(
    value: Option<f64>,
    parameter: &'static str,
    check: fn(f64, &'static str) -> Result<(), ElementError>,
) -> Result<(), ElementError> {
    value.map_or(Ok(()), |value| check(value, parameter))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The residual before the upstream setpoint and the active pressure limits existed,
    /// copied here as the reference of the special case.
    fn legacy_residual(
        service: &RegulatorService,
        scales: Scales,
        method: NcpMethod,
        [p1, p2, mass]: [f64; 3],
    ) -> f64 {
        let open_target = p1 - service.open_loss.service_pressure_loss(mass);
        let setpoint = service
            .pressure_setpoint_pa_abs
            .map(|p| p - service.droop_pa_per_kg_s * mass.max(0.0));
        let target = setpoint.map_or(open_target, |p| open_target.min(p));
        let flow = scales.flow(mass);
        let pressure = scales.pressure(p2 - target);
        match service.upper() {
            Some((cap, _)) => method.box_bound(flow, pressure, scales.flow(cap)),
            None => method.lower_bound(flow, pressure),
        }
    }

    /// Without any new field the law is the former one, bit for bit, including where the
    /// regulation pressure equals the open pressure.
    #[test]
    fn without_new_fields_the_residual_is_the_legacy_formula_bit_for_bit() {
        let scales = Scales::new(2.0, 1e5).unwrap();
        let open_loss = OpenLoss::quadratic(1_000.0).unwrap();
        for (setpoint, droop, flow_setpoint, max_flow) in [
            (None, 0.0, None, None),
            (Some(3.9e6), 0.0, None, None),
            (Some(3.9e6), 250.0, Some(5.0), None),
            (Some(3.9e6), 0.0, Some(5.0), Some(3.0)),
            (None, 0.0, None, Some(4.0)),
            // regulation pressure equal to the open pressure at p1 = 4e6, ṁ = 2
            (Some(4e6 - 1_000.0 * 4.0), 0.0, Some(8.0), None),
        ] {
            let service = RegulatorService {
                pressure_setpoint_pa_abs: setpoint,
                flow_setpoint_kg_s: flow_setpoint,
                max_flow_kg_s: max_flow,
                droop_pa_per_kg_s: droop,
                open_loss: open_loss.clone(),
                ..Default::default()
            };
            let regulator =
                Regulator::new(scales, RegulatorCommand::InService(service.clone())).unwrap();
            for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
                for p1 in [3.5e6, 4e6, 4.5e6] {
                    for p2 in [3.0e6, 3.9e6, 3.996e6, 4e6] {
                        for mass in [0.0, 1e-9, 1.0, 2.0, 3.0, 7.5] {
                            let expected = legacy_residual(&service, scales, method, [p1, p2, mass]);
                            let actual = regulator
                                .residual_with_open_loss(&[p1, p2, mass], method, 0.0)
                                .unwrap();
                            assert_eq!(
                                actual.to_bits(),
                                expected.to_bits(),
                                "{method:?} p1 {p1} p2 {p2} ṁ {mass} command {service:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Bound published in docs/science/model/03-elements.md: the fixed terminal losses of the
    /// service branch carry no regularization error. At `p₂ = p₁ − Δp_in − Δp_out` the
    /// wide-open margin is exactly zero for every positive flow, down to 10⁻¹² kg/s.
    #[test]
    fn fixed_terminal_losses_are_exact_at_every_positive_flow() {
        let scales = Scales::new(2.0, 1e5).unwrap();
        let service = RegulatorService {
            pressure_setpoint_pa_abs: Some(4.1e6),
            open_loss: OpenLoss::quadratic(0.0)
                .unwrap()
                .with_fixed_pressure_loss(80_000.0)
                .unwrap(),
            ..Default::default()
        };
        let p1 = 4e6;
        let p2 = p1 - 80_000.0;
        for flow in [1e-12, 1e-10, 1e-6, 1.0, 1e3] {
            let margins = service.margins(&[p1, p2, flow], scales, 0.0).unwrap();
            assert_eq!(margins.pressure, 0.0, "flow {flow}");
        }
    }
}
