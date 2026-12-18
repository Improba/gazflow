//! One cold stationary run. Compare to the original A/B witness with group.py.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 grouped trial requires the external GasLib-4197 corpus and archived A/B log"]
fn c_group() {
    bench::measure(
        "C",
        Some(bench::SETPOINT),
        &[
            ("controlValve_17", 476_325.0),
            ("controlValve_62", 276_325.0),
            ("controlValve_120", 301_325.0),
        ],
    );
}
