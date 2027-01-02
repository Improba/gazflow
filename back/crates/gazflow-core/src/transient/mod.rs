//! Implicit transient discretization with optional quality and thermal parcel transport.

pub mod adaptation;
pub use adaptation::posterior;
pub mod balance;
pub mod characteristic_network;
pub mod characteristic_pipe;
pub mod dispersion;
pub mod integrator;
pub mod mesh;
pub mod pipe;
pub mod precision;
pub(crate) mod quality;

#[cfg(feature = "c12-prefix")]
pub mod prefix;
mod events;
mod mode_change;
mod refinement;
mod schedule;
mod step_control;
mod study;
mod thermal;
mod windows;
pub use windows::{
    PostJump, StepWindow, maneuver_windows, pressure_refinement, validate as validate_step_windows,
};

/// Per-study Newton policy for the implicit solver. The tolerances,
/// Armijo condition and time-step controller stay unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewtonPolicy {
    /// Reassemble at convergence. A direction may reuse numerical factors.
    Reference,
    /// Try the Jacobian on the predicted last full update of a smooth TR-BDF2
    /// stage. Unsupported configurations automatically use the reference path.
    Predict,
    /// Learn whether full trials save assembly work on smooth tabulated
    /// TR-BDF2 stages. Revert to scalar trials on loss of contraction.
    /// Unsupported configurations follow Reference without learning a rank.
    #[default]
    Auto,
    /// Use current tangents and try one guarded endpoint correction for passive
    /// implicit solves. This can change rounded trajectories and increases work.
    /// Active systems and the C12 prefix path follow Reference.
    Refine,
    /// Check the full current Newton direction at each nonzero-residual
    /// passive implicit endpoint. Active systems and C12 prefixes use Reference.
    Verify,
    /// D14 experiment only. Refresh the tangent when extra corrections accumulate.
    #[cfg(any(test, feature = "d14-timings"))]
    Refresh,
}

pub use events::{
    ConditionalEvent, CrossingDirection, EventAction, EventMonitoring, EventMonitoringStatus,
    EventQuantity, EventRecord, UnresolvedEventInterval, UnresolvedEventReason,
};
pub use mode_change::counted_change;
pub use quality::{TransientQualityResult, TransientQualityState};
pub use schedule::{
    BoundaryKnot, BoundarySchedule, InjectionCompositionKnot, InjectionTemperatureKnot,
    ScheduleError, Transition,
};
#[cfg(feature = "c12-prefix")]
pub use step_control::{StockPrefix, StockReport, StockWork};
pub use step_control::front;
pub use step_control::{
    InterruptedTransient, StationSwitchInterval, StepReduction, TimedSample, TransientDiagnostics,
    TransientSeries, simulate, simulate_observed, simulate_observed_with_diagnostics,
    simulate_while,
};
pub use study::{
    CellBalance, CellPressureAudit, CouplingReplay, CouplingResidual, InitialEquilibrium,
    InverseCourantFloor, ModeSnapshot, PipePointState, StageCouplingAudit, TransientConfig,
    TransientResult, TransientState, TransientStepper, initial_state, step_euler, step_tr_bdf2,
};
pub use thermal::TransientThermalResult;

// Reserve extra work for requests within 64 spacings above 1.0. This selects arithmetic only, never the convergence criteria.
pub(crate) fn near_roundoff(tolerance: f64) -> bool {
    tolerance <= 64.0 * f64::EPSILON
}

// Neumaier summation. Keep the low parts separate when subtracting two prefixes.
#[derive(Clone, Copy, Default)]
pub(crate) struct CompensatedSum {
    main: f64,
    correction: f64,
}

impl CompensatedSum {
    pub(crate) fn add(&mut self, value: f64) {
        let next = self.main + value;
        self.correction += if self.main.abs() >= value.abs() {
            (self.main - next) + value
        } else {
            (value - next) + self.main
        };
        self.main = next;
    }

    pub(crate) fn value(self) -> f64 {
        self.main + self.correction
    }
}
