//! Partial CDF restart from I. See scripts/r08-4197/cut.md.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 J requires the external GasLib corpus and the prepared hydraulic seed"]
fn cut_restart() {
    let bytes = std::fs::read("/evidence/sector.json").unwrap();
    let mut item: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let targets: std::collections::BTreeMap<String, f64> =
        serde_json::from_value(item["targets"].take()).unwrap();
    let controls: Vec<_> = targets.iter().map(|(k, &v)| (k.as_str(), v)).collect();
    bench::measure("J", Some(bench::SETPOINT), &controls);
}
