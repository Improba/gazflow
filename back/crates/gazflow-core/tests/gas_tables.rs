use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GasTableCache, GridAxis, TableSpec, TemperatureGrid};
use gazflow_core::result::EosEvaluation;
use gazflow_core::units::{Pressure, Temperature};

fn p(pa: f64) -> Pressure {
    Pressure::from_pascals(pa).unwrap()
}
fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn same(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual:.16e} vs {expected:.16e}, tolerance {tolerance:.3e}"
    );
}

fn pure_spec(temperature: TemperatureGrid) -> TableSpec {
    TableSpec {
        pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
        temperature,
        sources: vec![Composition::pure(Component::Methane)],
        simplex_degree: 0,
    }
}

#[test]
fn one_dimensional_table_is_cached_and_differentiates_its_own_interpolant() {
    let spec = pure_spec(TemperatureGrid::Isothermal(t(288.15)));
    let mut cache = GasTableCache::new(Gerg2008);
    assert_eq!(cache.len(), 0);
    let first = cache.get_or_build(&spec).unwrap();
    let second = cache.get_or_build(&spec).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(cache.len(), 1);
    assert_eq!(first.evaluation(), EosEvaluation::PressureTable);
    let stamp = gazflow_core::result::ModelStamp::new(
        Default::default(),
        Default::default(),
        gazflow_core::result::Fingerprint::from_bytes(b"network"),
        gazflow_core::result::Fingerprint::from_bytes(b"boundaries"),
        first.evaluation(),
    )
    .unwrap();
    assert_eq!(stamp.eos_evaluation(), EosEvaluation::PressureTable);
    let mut beyond_simplex = spec.clone();
    beyond_simplex.sources.resize(4, spec.sources[0]);
    assert!(cache.for_study(&beyond_simplex).unwrap().is_none());
    let mixture = spec.sources[0];
    let mut max_error: f64 = 0.0;
    for i in 0..=1200 {
        let pressure = 1e5 + f64::from(i) / 1200.0 * 24.9e6;
        let exact = Gerg2008
            .evaluate(p(pressure), t(288.15), &mixture)
            .unwrap()
            .values
            .compressibility;
        let sampled = first.evaluate(p(pressure), t(288.15), &[1.0]).unwrap();
        max_error = max_error.max((sampled.values.compressibility / exact - 1.0).abs());
        assert!(sampled.compressibility.temperature.is_none());
    }
    println!("Maximum relative pressure-table error: {max_error:.6e}");
    assert!(max_error < 1e-6, "maximum relative Z error {max_error}");
    let (value, derivatives) = first
        .compressibility_with_derivatives(p(8.53e6), t(288.15), &[1.0])
        .unwrap();
    let state = first.evaluate(p(8.53e6), t(288.15), &[1.0]).unwrap();
    same(value, state.values.compressibility, 1e-14);
    assert_eq!(derivatives, state.compressibility);
    let z = |pressure| first.evaluate(p(pressure), t(288.15), &[1.0]).unwrap();
    // Use the finite differences of the table, not a differentiation of GERG.
    let center = 8.53e6;
    let step = 100.0;
    same(
        z(center).compressibility.pressure,
        (z(center + step).values.compressibility - z(center - step).values.compressibility)
            / (2.0 * step),
        1e-12,
    );
    same(
        z(center).compressibility.pressure_pressure,
        (z(center + step).compressibility.pressure - z(center - step).compressibility.pressure)
            / (2.0 * step),
        1e-18,
    );
    let interior_knot = 1e5 + 41.0 / 120.0 * 24.9e6;
    same(
        z(interior_knot - 1.0).compressibility.pressure_pressure,
        z(interior_knot + 1.0).compressibility.pressure_pressure,
        1e-18,
    );
    same(
        z(25e6).compressibility.pressure,
        z(26e6).compressibility.pressure,
        1e-13,
    );
    same(z(26e6).compressibility.pressure_pressure, 0.0, 1e-20);
}

#[test]
fn bicubic_table_is_c2_and_accurate_on_a_fine_grid() {
    let spec = pure_spec(TemperatureGrid::Thermal(
        GridAxis::new(250.0, 350.0, 51).unwrap(),
    ));
    let table = GasTable::build(&Gerg2008, &spec).unwrap();
    assert_eq!(table.evaluation(), EosEvaluation::PressureTemperatureTable);
    let mut max_error: f64 = 0.0;
    for i in 0..31 {
        for j in 0..23 {
            let pressure = 1e5 + (f64::from(i) / 30.0) * 24.9e6;
            let temperature = 250.0 + (f64::from(j) / 22.0) * 100.0;
            let exact = Gerg2008
                .evaluate(p(pressure), t(temperature), &spec.sources[0])
                .unwrap()
                .values
                .compressibility;
            let interpolated = table.evaluate(p(pressure), t(temperature), &[1.0]).unwrap();
            max_error = max_error.max((interpolated.values.compressibility / exact - 1.0).abs());
        }
    }
    println!("Maximum relative bicubic error: {max_error:.6e}");
    assert!(
        max_error < 1e-6,
        "maximum relative bicubic Z error {max_error}"
    );
    let z = |temperature| {
        table
            .evaluate(p(11.25e6), t(temperature), &[1.0])
            .unwrap()
            .compressibility
    };
    same(
        z(300.0 - 1e-4).temperature_temperature.unwrap(),
        z(300.0 + 1e-4).temperature_temperature.unwrap(),
        1e-8,
    );
    same(
        z(300.2).pressure_temperature.unwrap(),
        (z(300.21).pressure - z(300.19).pressure) / 0.02,
        1e-12,
    );
}

#[test]
fn three_source_table_interpolates_the_mixing_simplex() {
    let spec = TableSpec {
        pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
        temperature: TemperatureGrid::Isothermal(t(300.0)),
        sources: vec![
            Composition::pure(Component::Methane),
            Composition::pure(Component::Hydrogen),
            Composition::pure(Component::Nitrogen),
        ],
        simplex_degree: 14,
    };
    let table = GasTable::build(&Gerg2008, &spec).unwrap();
    assert_eq!(table.evaluation(), EosEvaluation::CompositionTable);
    let mut max_error: f64 = 0.0;
    for i in 0..=15 {
        for j in 0..=(15 - i) {
            let h = f64::from(i) / 15.0;
            let n = f64::from(j) / 15.0;
            let m = f64::from(15 - i - j) / 15.0;
            let fractions = Composition::from_components([
                (Component::Methane, m),
                (Component::Hydrogen, h),
                (Component::Nitrogen, n),
            ])
            .unwrap();
            for pressure in [1.71e6, 7.25e6, 19.2e6, 24.9e6] {
                let expected = Gerg2008
                    .evaluate(p(pressure), t(300.0), &fractions)
                    .unwrap()
                    .values
                    .compressibility;
                let value = table
                    .evaluate(p(pressure), t(300.0), &[m, h, n])
                    .unwrap()
                    .values
                    .compressibility;
                max_error = max_error.max((value / expected - 1.0).abs());
                assert!(
                    (value / expected - 1.0).abs() < 1e-6,
                    "relative simplex error {} at {pressure} for {m}, {h}, {n}",
                    value / expected - 1.0
                );
            }
        }
    }
    let weights = &[0.8, 0.1, 0.1];
    let (value, derivatives) = table
        .compressibility_with_derivatives(p(8.53e6), t(300.0), weights)
        .unwrap();
    let state = table.evaluate(p(8.53e6), t(300.0), weights).unwrap();
    same(value, state.values.compressibility, 1e-14);
    assert_eq!(derivatives, state.compressibility);
    println!("Maximum relative simplex error: {max_error:.6e}");
    assert!(table.evaluate(p(7e6), t(300.0), &[0.3, 0.7, 0.1]).is_err());
    let z = |h: f64| {
        table
            .evaluate(p(7e6), t(300.0), &[0.8 - h, h, 0.2])
            .unwrap()
    };
    let step = 1e-5;
    same(
        z(0.3).compressibility.mixture[0],
        (z(0.3 + step).values.compressibility - z(0.3 - step).values.compressibility)
            / (2.0 * step),
        1e-8,
    );
    same(
        z(0.3).compressibility.mixture_mixture[0][0],
        (z(0.3 + step).compressibility.mixture[0] - z(0.3 - step).compressibility.mixture[0])
            / (2.0 * step),
        1e-8,
    );
}
