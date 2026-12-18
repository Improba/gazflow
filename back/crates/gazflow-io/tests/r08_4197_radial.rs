//! One stationary trial for every pressure-controlled terminal pipe tree.
//! radial.py independently reconstructs all targets from raw XML, including the retained 116.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 G requires GasLib-4197 and the original A/B journal at /evidence/r08.log"]
fn g_radial_sectors() {
    bench::measure(
        "G",
        Some(bench::SETPOINT),
        &[
            ("controlValve_17", 476_325.0),
            ("controlValve_27", 1_251_325.0),
            ("controlValve_28", 1_201_325.0),
            ("controlValve_47", 203_325.0),
            ("controlValve_62", 276_325.0),
            ("controlValve_64", 801_325.0),
            ("controlValve_67", 651_325.0),
            ("controlValve_82", 1_401_325.0),
            ("controlValve_113", 801_325.0),
            ("controlValve_115", 391_325.0),
            ("controlValve_120", 301_325.0),
        ],
    );
}
