use std::sync::Arc;

use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{
    GasTableCache, GridAxis, TableDerivatives, TableError, TableSpec, TemperatureGrid,
};
use gazflow_core::options::{ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp};
use gazflow_core::units::{Pressure, Temperature};

fn p(pa: f64) -> Pressure {
    Pressure::from_pascals(pa).unwrap()
}

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn gas([a, b, c]: [f64; 3]) -> Composition {
    Composition::from_components([
        (Component::Methane, a),
        (Component::Hydrogen, b),
        (Component::Nitrogen, c),
    ])
    .unwrap()
}

#[test]
fn explicit_local_table_is_cached_and_stamped_and_keeps_the_complete_state() {
    let temperature = t(250.0);
    let mut cache = GasTableCache::new(Gerg2008);
    assert_eq!(
        cache
            .get_or_build_local_ternary_isothermal(t(249.9))
            .unwrap_err(),
        TableError::UnsupportedLocalTemperature,
    );
    assert!(cache.is_empty());
    let table = cache
        .get_or_build_local_ternary_isothermal(temperature)
        .unwrap();
    let again = cache
        .get_or_build_local_ternary_isothermal(temperature)
        .unwrap();
    assert!(Arc::ptr_eq(&table, &again));

    let old = cache
        .for_study(&TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 9).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: [Component::Methane, Component::Hydrogen, Component::Nitrogen]
                .map(Composition::pure)
                .to_vec(),
            simplex_degree: 2,
        })
        .unwrap()
        .unwrap();
    assert_eq!(old.evaluation(), EosEvaluation::CompositionTable);
    assert_eq!(cache.len(), 2);

    let stamp = ModelStamp::new(
        ModelOptions::default(),
        SolverOptions::default(),
        Fingerprint::from_bytes(b"network"),
        Fingerprint::from_bytes(b"boundaries"),
        table.evaluation(),
    )
    .unwrap();
    let serialized = serde_json::to_value(&stamp).unwrap();
    assert_eq!(
        serialized["eos_evaluation"],
        "local_ternary_isothermal_table"
    );
    assert_eq!(
        serde_json::from_value::<ModelStamp>(serialized)
            .unwrap()
            .eos_evaluation(),
        EosEvaluation::LocalTernaryIsothermalTable
    );

    let pressure = p(1e5 + 37.0 * (25e6 - 1e5) / 120.0);
    let fractions = [33.0 / 64.0, 10.0 / 64.0, 21.0 / 64.0];
    let direct = Gerg2008
        .evaluate(pressure, temperature, &gas(fractions))
        .unwrap()
        .values;
    let tabulated = table.evaluate(pressure, temperature, &fractions).unwrap();
    let a = serde_json::to_value(direct).unwrap();
    let b = serde_json::to_value(tabulated.values).unwrap();
    for (field, reference) in a.as_object().unwrap() {
        let expected = reference.as_f64().unwrap();
        let actual = b[field].as_f64().unwrap();
        assert!(
            (actual - expected).abs() <= 5e-12 * expected.abs().max(1.0),
            "{field}: {actual} vs {expected}"
        );
    }
    assert_eq!(
        table
            .compressibility_with_derivatives(pressure, temperature, &fractions)
            .unwrap(),
        (tabulated.values.compressibility, tabulated.compressibility)
    );
    assert!(
        (table
            .compressibility(pressure, temperature, &fractions)
            .unwrap()
            - tabulated.values.compressibility)
            .abs()
            < 1e-13
    );
    let density = |[pressure, x, y]: [f64; 3]| {
        table
            .evaluate(p(pressure), temperature, &[1.0 - x - y, x, y])
            .unwrap()
    };
    let point = [7_827_234.0, 0.23141, 0.37013];
    let actual = density(point);
    let [p0, x, y] = point;
    let direct = Gerg2008
        .evaluate(p(p0), temperature, &gas([1.0 - x - y, x, y]))
        .unwrap()
        .values;
    assert!((actual.values.compressibility / direct.compressibility - 1.0).abs() < 1e-6);
    assert!((actual.values.density_kg_m3 / direct.density_kg_m3 - 1.0).abs() < 1e-6);
    let d = actual.density;
    assert_eq!(d.temperature, None);
    let gradient = |d: TableDerivatives| [d.pressure, d.mixture[0], d.mixture[1]];
    let [px, py] = d.pressure_mixture;
    let [[xx, xy], [yx, yy]] = d.mixture_mixture;
    let hessian = [[d.pressure_pressure, px, py], [px, xx, xy], [py, yx, yy]];
    let scale = [1e6, 1.0, 1.0];
    for (axis, h) in [5.0, 1e-5, 1e-5].into_iter().enumerate() {
        let mut hi = point;
        let mut lo = point;
        hi[axis] += h;
        lo[axis] -= h;
        let hi = density(hi);
        let lo = density(lo);
        let slope = (hi.values.density_kg_m3 - lo.values.density_kg_m3) / (2.0 * h);
        assert!(((slope - gradient(d)[axis]) * scale[axis]).abs() < 1e-6);
        for (i, factor) in scale.into_iter().enumerate() {
            let curvature = (gradient(hi.density)[i] - gradient(lo.density)[i]) / (2.0 * h);
            assert!(((curvature - hessian[i][axis]) * factor * scale[axis]).abs() < 1e-6);
        }
    }

    assert_eq!(
        table.evaluate(pressure, t(250.1), &fractions).unwrap_err(),
        TableError::TemperatureMismatch
    );
    assert_eq!(
        table
            .evaluate(pressure, temperature, &[0.2, 0.6, 0.9])
            .unwrap_err(),
        TableError::InvalidFractions
    );
}
