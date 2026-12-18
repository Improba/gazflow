//! Three independent cold starts. Each case constructs B plus exactly one extra control.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 isolated tests require GasLib-4197 and the archived A/B, C and D witnesses"]
fn isolated_additions() {
    for (case, device, pressure) in [
        ("E17", "controlValve_17", 476_325.0),
        ("E62", "controlValve_62", 276_325.0),
        ("E120", "controlValve_120", 301_325.0),
    ] {
        bench::measure(case, Some(bench::SETPOINT), &[(device, pressure)]);
    }
}
