//! Isothermal Euler discretization, sharing pipe closures with the steady solver.

pub mod integrator;
pub mod mesh;
pub mod pipe;
pub(crate) mod quality;

mod schedule;
mod step_control;
mod study;

pub use quality::{TransientQualityResult, TransientQualityState};
pub use schedule::{
    BoundaryKnot, BoundarySchedule, InjectionCompositionKnot, ScheduleError, Transition,
};
pub use step_control::{TimedSample, TransientSeries, simulate, simulate_observed};
pub use study::{
    CellBalance, InitialEquilibrium, InverseCourantFloor, ModeSnapshot, PipePointState,
    TransientConfig, TransientResult, TransientState, TransientStepper, initial_state, step_euler,
    step_tr_bdf2,
};
