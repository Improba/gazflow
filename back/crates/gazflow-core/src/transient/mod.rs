//! Implicit transient discretization with optional quality and thermal parcel transport.

pub mod balance;
pub mod characteristic_pipe;
pub mod integrator;
pub mod mesh;
pub mod pipe;
pub(crate) mod quality;

#[cfg(feature = "c12-prefix")]
pub mod prefix;
mod events;
mod mode_change;
mod schedule;
mod step_control;
mod study;
mod thermal;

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
pub use step_control::{
    InterruptedTransient, StepReduction, TimedSample, TransientDiagnostics, TransientSeries,
    simulate, simulate_observed, simulate_observed_with_diagnostics, simulate_while,
};
pub use study::{
    CellBalance, InitialEquilibrium, InverseCourantFloor, ModeSnapshot, PipePointState,
    TransientConfig, TransientResult, TransientState, TransientStepper, initial_state, step_euler,
    step_tr_bdf2,
};
pub use thermal::TransientThermalResult;
