//! Pressure-controlled transit and downstream restart. See scripts/r08-4197/transit.md.
#[path = "support/r08_4197.rs"]
mod bench;

#[test]
#[ignore = "R08 L/M requires the external GasLib corpus and the prepared hydraulic seed"]
fn transit_restart() {
    let bytes = std::fs::read("/evidence/sector.json").unwrap();
    let mut item: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let targets: std::collections::BTreeMap<String, f64> =
        serde_json::from_value(item["targets"].take()).unwrap();
    let controls: Vec<_> = targets.iter().map(|(k, &v)| (k.as_str(), v)).collect();
    let case = item["case"].as_str().unwrap();
    assert!(matches!(case, "L" | "M"));
    bench::measure(case, Some(bench::SETPOINT), &controls);
}
