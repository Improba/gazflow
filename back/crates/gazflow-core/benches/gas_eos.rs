use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};
use gazflow_core::units::{Pressure, Temperature};

fn benchmark_gas(c: &mut Criterion) {
    let pressure = Pressure::from_bar_abs(70.0).unwrap();
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let methane = Composition::pure(Component::Methane);
    // Test input, deliberately 5 nonzero fractions for the cost measurement.
    let five_components = Composition::from_components([
        (Component::Methane, 0.83),
        (Component::Ethane, 0.07),
        (Component::Hydrogen, 0.06),
        (Component::CarbonDioxide, 0.03),
        (Component::Nitrogen, 0.01),
    ])
    .unwrap();
    // NIST AGA8 C GERG2008.cpp TEST_GERG main, reference mixture for all 21 species.
    let full = Composition::new([
        0.77824, 0.02, 0.06, 0.08, 0.03, 0.0015, 0.003, 0.0005, 0.00165, 0.00215, 0.00088, 0.00024,
        0.00015, 0.00009, 0.004, 0.005, 0.002, 0.0001, 0.0025, 0.007, 0.001,
    ])
    .unwrap();
    let mut group = c.benchmark_group("gerg_direct");
    for (name, composition) in [
        ("1_component", methane),
        ("5_components", five_components),
        ("21_components", full),
    ] {
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                black_box(
                    Gerg2008
                        .evaluate(
                            black_box(pressure),
                            black_box(temperature),
                            black_box(&composition),
                        )
                        .unwrap(),
                )
            });
        });
    }
    group.finish();

    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![methane],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut group = c.benchmark_group("gerg_pressure_table");
    group.bench_function("compressibility", |bencher| {
        bencher.iter(|| {
            black_box(
                table
                    .compressibility(black_box(pressure), temperature, &[1.0])
                    .unwrap(),
            )
        });
    });
    group.bench_function("state_and_derivatives", |bencher| {
        bencher.iter(|| {
            black_box(
                table
                    .evaluate(black_box(pressure), temperature, &[1.0])
                    .unwrap(),
            )
        });
    });
    group.finish();
}

criterion_group!(benches, benchmark_gas);
criterion_main!(benches);
