use gazflow_core::gas::{
    calorific::{CombustionTemperature as Burn, MeteringTemperature as Meter, calculate},
    composition::{COMPONENT_COUNT, Component, Composition},
};

// Reference data: the ISO 6976:2016 Annex D workbook, Summary G9:S9.
// Values below use the units of the original sheet for independent SI conversion checks.
fn annex_case(fractions: &[(usize, f64)], burn: Burn, meter: Meter, expected: [f64; 11]) {
    let mut x = [0.0; COMPONENT_COUNT];
    for &(slot, fraction) in fractions {
        x[slot] = fraction;
    }
    let result = calculate(&Composition::new(x).unwrap(), burn, meter);
    let volume = result.volume.unwrap();
    let actual = [
        result.gross_j_mol / 1e3,
        result.net_j_mol / 1e3,
        result.gross_j_kg / 1e6,
        result.net_j_kg / 1e6,
        volume.gross_j_m3 / 1e6,
        volume.net_j_m3 / 1e6,
        volume.density_kg_m3,
        volume.relative_density,
        volume.gross_wobbe_j_m3 / 1e6,
        volume.net_wobbe_j_m3 / 1e6,
        result.compression_factor,
    ];
    for (a, e) in actual.into_iter().zip(expected) {
        assert!((a - e).abs() <= 2e-12 * e, "{a} vs {e}");
    }
}
#[test]
fn annex_d_dry_and_wet_gases() {
    annex_case(
        &[
            (0, 0.933212),
            (3, 0.025656),
            (4, 0.015368),
            (1, 0.010350),
            (2, 0.015414),
        ],
        Burn::C25,
        Meter::C0,
        [
            905.24521016,
            817.005130928,
            52.06020358612986,
            46.98556034282321,
            40.49660057214625,
            36.54913616912417,
            0.7778801806863382,
            0.6015872572472051,
            52.21187075337606,
            47.12244353473931,
            0.9973071131343638,
        ],
    );
    annex_case(
        &[
            (0, 0.931819),
            (3, 0.025618),
            (1, 0.010335),
            (2, 0.015391),
            (17, 0.016837),
        ],
        Burn::C15,
        Meter::C15,
        [
            871.492943957,
            784.526859158,
            51.296970991719874,
            46.178057797836495,
            36.948134986057056,
            33.26108890881322,
            0.7202790783109018,
            0.5877337290500662,
            48.195025475572024,
            43.38565472683379,
            0.9975511740387139,
        ],
    );
}
#[test]
fn volume_domain_does_not_invalidate_molar_results() {
    let heavy = Composition::pure(Component::ALL[13]); // n-decane
    let result = calculate(&heavy, Burn::C0, Meter::C0);
    assert!(result.gross_j_mol.is_finite() && result.gross_j_mol > 0.0);
    assert!(result.compression_factor <= 0.9 && result.volume.is_none());
}
