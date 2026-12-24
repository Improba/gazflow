use std::sync::Arc;

use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, EosError, Gerg2008};
use gazflow_core::gas::table::{GasTableCache, GridAxis, TableError, TemperatureGrid};
use gazflow_core::result::EosEvaluation;
use gazflow_core::units::{Pressure, Temperature};

#[test]
fn calibrated_binary_uses_the_ordered_source_recipes() {
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let mut cache = GasTableCache::new(Gerg2008);
    let sources = [
        Preset::GazH.composition(),
        Composition::pure(Component::Hydrogen),
    ];
    assert_eq!(
        cache
            .get_or_build_local_isothermal(temperature, &sources[..1])
            .unwrap_err(),
        TableError::InvalidLocalSourceCount,
    );
    let isothermal = TemperatureGrid::Isothermal(temperature);
    let table = cache
        .for_gerg_study(&sources, isothermal, None)
        .unwrap()
        .unwrap();
    assert_eq!(
        cache
            .for_gerg_study(
                &sources,
                isothermal,
                Some(EosEvaluation::LocalTernaryIsothermalTable)
            )
            .unwrap_err(),
        TableError::IncompatibleEvaluationRegime,
    );
    assert!(
        cache
            .for_gerg_study(&sources, isothermal, Some(EosEvaluation::Direct))
            .unwrap()
            .is_none()
    );
    assert!(Arc::ptr_eq(
        &table,
        &cache
            .get_or_build_local_isothermal(temperature, &sources)
            .unwrap()
    ));
    assert_eq!(
        table.evaluation(),
        EosEvaluation::LocalBinaryIsothermalTable
    );
    assert!(
        table
            .local_validation()
            .unwrap()
            .max_relative_compressibility_error
            < 1e-6
    );
    let pressure = Pressure::from_pascals(7_853_421.0).unwrap();
    let x = 0.21439;
    let composition = Composition::new(std::array::from_fn(|i| {
        (1.0 - x) * sources[0].fractions()[i] + x * sources[1].fractions()[i]
    }))
    .unwrap();
    let direct = Gerg2008
        .evaluate(pressure, temperature, &composition)
        .unwrap();
    let actual = table
        .evaluate(pressure, temperature, &[1.0 - x, x])
        .unwrap();
    assert!((actual.values.compressibility / direct.values.compressibility - 1.0).abs() < 1e-6);
    assert_eq!(actual.compressibility.mixture[1], 0.0);
    assert_eq!(actual.compressibility.pressure_mixture[1], 0.0);
    assert_eq!(actual.compressibility.mixture_mixture[1], [0.0; 2]);

    let h = 2e-5;
    let jet = |x| {
        table
            .compressibility_with_derivatives(pressure, temperature, &[1.0 - x, x])
            .unwrap()
            .1
    };
    let mixed = (jet(x + h).pressure - jet(x - h).pressure) / (2.0 * h);
    assert!((mixed - actual.compressibility.pressure_mixture[0]).abs() < 1e-14);

    let reversed = [sources[1], sources[0]];
    let reverse = cache
        .get_or_build_local_isothermal(temperature, &reversed)
        .unwrap();
    assert!(!Arc::ptr_eq(&table, &reverse));
    assert_eq!(cache.len(), 2);
    let back = reverse
        .evaluate(pressure, temperature, &[x, 1.0 - x])
        .unwrap();
    assert!((actual.values.compressibility - back.values.compressibility).abs() < 1e-12);
    assert!((actual.compressibility.mixture[0] + back.compressibility.mixture[0]).abs() < 1e-10);
    let at_other_temperature = cache
        .get_or_build_local_isothermal(Temperature::from_kelvin(298.15).unwrap(), &sources)
        .unwrap();
    assert!(!Arc::ptr_eq(&table, &at_other_temperature));
    let bernstein = cache
        .for_gerg_study(&sources, isothermal, Some(EosEvaluation::CompositionTable))
        .unwrap()
        .unwrap();
    assert_eq!(bernstein.evaluation(), EosEvaluation::CompositionTable);
    assert!(!Arc::ptr_eq(&table, &bernstein));
    assert_eq!(cache.len(), 4);
}

#[test]
fn study_selects_the_thermal_and_many_source_regimes_before_solving() {
    use Component::*;
    let methane = Composition::pure(Methane);
    let hydrogen = Composition::pure(Hydrogen);
    let sources = [
        methane,
        hydrogen,
        Composition::pure(Nitrogen),
        Composition::pure(Helium),
    ];
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let thermal = TemperatureGrid::Thermal(GridAxis::new(280.0, 320.0, 5).unwrap());
    let isothermal = TemperatureGrid::Isothermal(temperature);
    let mut cache = GasTableCache::new(Gerg2008);
    for (count, t, expected) in [
        (1, isothermal, EosEvaluation::PressureTable),
        (1, thermal, EosEvaluation::PressureTemperatureTable),
        (2, thermal, EosEvaluation::CompositionTable),
    ] {
        let table = cache
            .for_gerg_study(&sources[..count], t, None)
            .unwrap()
            .unwrap();
        assert_eq!(table.evaluation(), expected);
    }
    assert!(
        cache
            .for_gerg_study(&sources, thermal, None)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        cache
            .for_gerg_study(&sources, thermal, Some(EosEvaluation::CompositionTable))
            .unwrap_err(),
        TableError::IncompatibleEvaluationRegime,
    );
}

#[test]
fn failed_calibration_diagnoses_the_probe_without_caching_or_substitution() {
    let sources = [
        Composition::pure(Component::CarbonDioxide),
        Composition::pure(Component::Hydrogen),
    ];
    // At 250 K, CO₂ is liquid above 17.9 bar: GERG refuses the liquid-like reference root.
    let cold = TemperatureGrid::Isothermal(Temperature::from_kelvin(250.0).unwrap());
    let mut cache = GasTableCache::new(Gerg2008);
    let error = cache.for_gerg_study(&sources, cold, None).unwrap_err();
    assert!(
        matches!(
            error,
            TableError::LocalReference {
                fractions: [1.0, 0.0, 0.0],
                error: EosError::LiquidLikeRoot,
                ..
            }
        ),
        "{error}"
    );
    assert!(cache.is_empty());
    // Supercritical CO₂ near its critical point: the calibration probe fails instead.
    let temperature = TemperatureGrid::Isothermal(Temperature::from_kelvin(310.0).unwrap());
    let error = cache
        .for_gerg_study(&sources, temperature, None)
        .unwrap_err();
    let TableError::LocalAccuracy {
        pressure_pa,
        fractions,
        relative_error,
    } = error
    else {
        panic!("expected failed calibration with a physical probe, got {error}");
    };
    assert_eq!(pressure_pa, 7_258_750.0);
    assert_eq!(fractions, [1.0, 0.0, 0.0]);
    assert!(relative_error >= 1e-6);
    assert!(cache.is_empty());
    assert!(
        cache
            .for_gerg_study(&sources, temperature, Some(EosEvaluation::Direct))
            .unwrap()
            .is_none()
    );
}
