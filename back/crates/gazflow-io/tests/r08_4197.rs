//! Two independent stationary C05 initializers. A solver refusal is a measured outcome.
//! Only scripts/r08-4197/read.py classifies the result. No transient, fallback or warm start.

#[path = "support/r08_4197.rs"]
mod bench;
use bench::{SETPOINT, measure};

#[test]
#[ignore = "R08, requires external GasLib-4197 corpus and both audit records"]
fn a_open() {
    measure("A", None, &[]);
}

#[test]
#[ignore = "R08, requires external GasLib-4197 corpus and both audit records"]
fn b_setpoint() {
    measure("B", Some(SETPOINT), &[]);
}
