//! One attempt at the unchanged C controls, supplied with the archived B hydraulic state.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 D requires the GasLib-4197 corpus and /evidence/r08.log"]
fn d_from_b() {
    bench::measure(
        "D",
        Some(bench::SETPOINT),
        &[
            ("controlValve_17", 476_325.0),
            ("controlValve_62", 276_325.0),
            ("controlValve_120", 301_325.0),
        ],
    );
}
