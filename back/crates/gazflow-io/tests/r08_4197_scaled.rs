//! Retry E120 once, preserving its controls and changing only the initial guess.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 F120 requires GasLib-4197 and the original A/B journal at /evidence/r08.log"]
fn f120_local_guess() {
    bench::measure(
        "F120",
        Some(bench::SETPOINT),
        &[("controlValve_120", 301_325.0)],
    );
}
