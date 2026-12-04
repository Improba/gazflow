use gazflow_legacy::solver::GasComposition;

fn reference(point: &str) -> f64 {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/science/validation/cases/gerg-nist-grid/oracle.json"
    )))
    .unwrap();
    oracle["results"]["points"][point]["compressibility"]
        .as_f64()
        .unwrap()
}

#[test]
fn a_c8_legacy_pr78_band_matches_the_reference_eos() {
    let blend = GasComposition {
        ch4: 0.8,
        h2: 0.2,
        ..GasComposition::pure_ch4()
    };
    let got = blend.compressibility(70.0, 288.0);
    let expected = reference("h20-p70-t288");
    assert!(
        (got / expected - 1.0).abs() <= 1e-6,
        "legacy {got} vs NIST {expected}"
    );
}

#[test]
fn a_m9_legacy_methane_default_matches_gerg() {
    let got = GasComposition::pure_ch4().compressibility(70.0, 288.0);
    let expected = reference("methane-p70-t288");
    assert!(
        (got / expected - 1.0).abs() <= 1e-6,
        "legacy {got} vs NIST {expected}"
    );
}

#[test]
fn a_m8_legacy_g20_is_pure_methane() {
    assert_eq!(GasComposition::g20_nominal(), GasComposition::pure_ch4());
}
