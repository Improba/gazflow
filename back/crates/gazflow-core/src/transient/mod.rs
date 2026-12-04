//! Isothermal Euler discretization, sharing pipe closures with the steady solver.

pub mod mesh;
pub mod pipe;

mod study;

pub use study::{
    PipePointState, TransientConfig, TransientResult, TransientState, initial_state, step_euler,
};
