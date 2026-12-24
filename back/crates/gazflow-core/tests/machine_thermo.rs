use gazflow_core::{
    elements::station::thermo::Suction,
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
    },
    units::{Pressure, Temperature},
};

#[test]
fn gaslib_11_head_predicts_the_independent_nist_working_point() {
    let p = Pressure::from_pascals(2_500_000.0).unwrap();
    let t = Temperature::from_kelvin(300.0).unwrap();
    let state = Suction::evaluate(&Gerg2008, p, t, &Composition::pure(Component::Methane)).unwrap();
    // docs/science/model/04-stations.md, decimal calculation independent of this evaluation.
    let p2 = state.outlet_pressure(39_220.170_56).unwrap();
    assert!((p2.pascals() - 3_226_574.514_298_237).abs() < 1e-5);
    let point = state
        .compression(p2, 67.094_526_188_435_06, 0.840_431_167_36)
        .unwrap();
    assert!((point.inlet_volume_flow_m3_s - 4.0).abs() < 1e-10);
    assert!((point.adiabatic_head_j_kg - 39_220.170_56).abs() < 1e-8);
    assert!((point.shaft_power_w - 3_131_081.833_886_368).abs() < 1e-5);
    // First law with the GERG enthalpy, against the exact s-then-h value 322.068_857_773_648_9 K below.
    assert!((point.outlet_temperature_k.kelvin() - 322.069_326_018_4).abs() < 1e-6);
    let ideal_drive = state.compression(p2, 67.094_526_188_435_06, 1.0).unwrap();
    assert_eq!(ideal_drive.adiabatic_head_j_kg, point.adiabatic_head_j_kg);
    assert!(ideal_drive.shaft_power_w < point.shaft_power_w);
}

#[test]
fn pressure_ratio_one_has_zero_compression_work() {
    let p = Pressure::from_pascals(2_500_000.0).unwrap();
    let t = Temperature::from_kelvin(300.0).unwrap();
    let state = Suction::evaluate(&Gerg2008, p, t, &Composition::pure(Component::Methane)).unwrap();
    assert_eq!(state.outlet_pressure(0.0).unwrap(), p);
    let idle = state.compression(p, 4.0, 0.8).unwrap();
    assert_eq!(idle.adiabatic_head_j_kg, 0.0);
    assert_eq!(idle.shaft_power_w, 0.0);
    assert_eq!(idle.outlet_temperature_k, t);
    assert!(
        state
            .compression(Pressure::from_pascals(2e6).unwrap(), 2.0, 1.0)
            .is_err()
    );
    assert!(state.compression(p, -0.1, 1.0).is_err());
    assert!(state.compression(p, 1.0, 0.0).is_err());
}

#[test]
fn exact_gerg_reproduces_nist_entropy_and_enthalpy_inversions() {
    use gazflow_core::elements::station::thermo::exact_gerg_compression;
    let t = |k| Temperature::from_kelvin(k).unwrap();
    let point = |bracket| {
        exact_gerg_compression(
            Pressure::from_pascals(2_500_000.).unwrap(),
            t(300.0),
            Pressure::from_pascals(3_226_574.514_298_237).unwrap(),
            67.094_526_188_435_06,
            0.840_431_167_36,
            &Composition::pure(Component::Methane),
            bracket,
        )
    };
    // Independent NIST C++ reference from back/oracles/nist-gerg/compression.cpp.
    let actual = point([t(300.0), t(350.0)]).unwrap();
    assert!((actual.adiabatic_head_j_kg - 39_219.205_297_916_07).abs() < 1e-6, "{actual:?}");
    assert!((actual.outlet_temperature_k.kelvin() - 322.068_857_773_648_9).abs() < 1e-9);
    assert!(point([t(300.0), t(310.0)]).is_err());
}
