use std::sync::Arc;

use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{
    GasTableCache, GridAxis, TableDerivatives, TableError, TemperatureGrid,
};
use gazflow_core::result::EosEvaluation;
use gazflow_core::units::{Pressure, Temperature};

fn p(value: f64) -> Pressure {
    Pressure::from_pascals(value).unwrap()
}
fn t(value: f64) -> Temperature {
    Temperature::from_kelvin(value).unwrap()
}

#[test]
fn calibrated_thermal_binary_exposes_its_complete_state_and_exact_derivatives() {
    let sources = [Component::Methane, Component::Hydrogen].map(Composition::pure);
    let mut cache = GasTableCache::new(Gerg2008);
    assert_eq!(
        cache
            .get_or_build_local_thermal(GridAxis::new(240., 260., 5).unwrap(), &sources)
            .unwrap_err(),
        TableError::UnsupportedLocalThermalAxis
    );
    let dense = GridAxis::new(250., 350., 51).unwrap();
    let natural = [
        Preset::GazH.composition(),
        sources[1],
        Preset::GazB.composition(),
    ];
    assert_eq!(
        cache
            .get_or_build_local_thermal(dense, &natural)
            .unwrap_err(),
        TableError::TableTooLarge
    );
    let coarse = GridAxis::new(250., 350., 5).unwrap();
    assert!(matches!(
        cache.get_or_build_local_thermal(coarse, &sources),
        Err(TableError::LocalThermalAccuracy { .. })
    ));
    assert!(cache.is_empty());
    let axis = GridAxis::new(286., 290., 5).unwrap();
    let table = cache
        .for_gerg_study(
            &sources,
            TemperatureGrid::Thermal(axis),
            Some(EosEvaluation::LocalBinaryThermalTable),
        )
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(
        &table,
        &cache.get_or_build_local_thermal(axis, &sources).unwrap()
    ));
    assert_eq!(table.evaluation(), EosEvaluation::LocalBinaryThermalTable);
    assert_eq!(
        serde_json::to_value(table.evaluation()).unwrap(),
        "local_binary_thermal_table"
    );
    assert_eq!(
        table.local_thermal_coefficient_bytes(),
        Some(99 * 7 * 123 * 8 * 8)
    );
    assert!(
        table
            .local_validation()
            .unwrap()
            .max_relative_compressibility_error
            < 1e-6
    );

    let point = [7_827_234., 287.613, 0.23141];
    let state = |[p0, t0, x]: [f64; 3]| table.evaluate(p(p0), t(t0), &[1.0 - x, x]).unwrap();
    let at = state(point);
    let [p0, t0, x] = point;
    let gas = Composition::methane_hydrogen(x).unwrap();
    let direct = Gerg2008.evaluate(p(p0), t(t0), &gas).unwrap().values;
    assert!((at.values.compressibility / direct.compressibility - 1.0).abs() < 1e-6);
    assert!((at.values.density_kg_m3 / direct.density_kg_m3 - 1.0).abs() < 1e-6);
    assert!(
        (table.compressibility(p(p0), t(t0), &[1.0 - x, x]).unwrap() - at.values.compressibility)
            .abs()
            < 1e-14
    );
    assert_eq!(
        table
            .compressibility_with_derivatives(p(p0), t(t0), &[1.0 - x, x])
            .unwrap(),
        (at.values.compressibility, at.compressibility),
    );
    let d = at.compressibility;
    let gradient = |d: TableDerivatives| [d.pressure, d.temperature.unwrap(), d.mixture[0]];
    let pt = d.pressure_temperature.unwrap();
    let tx = d.temperature_mixture.unwrap()[0];
    let px = d.pressure_mixture[0];
    let hessian = [
        [d.pressure_pressure, pt, px],
        [pt, d.temperature_temperature.unwrap(), tx],
        [px, tx, d.mixture_mixture[0][0]],
    ];
    let scales = [1e6, 10.0, 1.0];
    for (i, h) in [5.0, 1e-3, 1e-5].into_iter().enumerate() {
        let mut hi = point;
        let mut lo = point;
        hi[i] += h;
        lo[i] -= h;
        let a = state(hi);
        let b = state(lo);
        let slope = (a.values.compressibility - b.values.compressibility) / (2.0 * h);
        assert!(((slope - gradient(d)[i]) * scales[i]).abs() < 2e-7);
        for j in 0..3 {
            let curvature =
                (gradient(a.compressibility)[j] - gradient(b.compressibility)[j]) / (2.0 * h);
            assert!(((curvature - hessian[j][i]) * scales[j] * scales[i]).abs() < 2e-7);
        }
    }

    let edge = table.evaluate(p(p0), t(290.0), &[1.0 - x, x]).unwrap();
    let continuation = table.evaluate(p(p0), t(290.5), &[1.0 - x, x]).unwrap();
    assert!(
        (continuation.values.compressibility
            - edge.values.compressibility
            - 0.5 * edge.compressibility.temperature.unwrap())
        .abs()
            < 1e-12
    );
    assert_eq!(
        continuation.compressibility.temperature_temperature,
        Some(0.0)
    );
}
