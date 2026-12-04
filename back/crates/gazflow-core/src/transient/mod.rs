//! Isothermal Euler discretization, sharing pipe closures with the steady solver.

pub mod integrator;
pub mod mesh;
pub mod pipe;

mod study;

pub use study::{
    CellBalance, PipePointState, TransientConfig, TransientResult, TransientState,
    TransientStepper, initial_state, step_euler, step_tr_bdf2,
};
