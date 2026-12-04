use std::{cell::OnceCell, hint::black_box, time::Instant};

use criterion::{Criterion, criterion_group, criterion_main};
use gazflow_core::gas::composition::{Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::table::{GasTable, GasTableCache, GridAxis, TableSpec, TemperatureGrid};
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

    let isothermal = TableSpec {
        pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
        temperature: TemperatureGrid::Isothermal(temperature),
        sources: vec![methane],
        simplex_degree: 0,
    };
    let thermal = TableSpec {
        temperature: TemperatureGrid::Thermal(GridAxis::new(250.0, 350.0, 51).unwrap()),
        ..isothermal.clone()
    };
    let simplex = TableSpec {
        sources: vec![
            methane,
            Composition::pure(Component::Hydrogen),
            Composition::pure(Component::Nitrogen),
        ],
        simplex_degree: 14,
        ..isothermal.clone()
    };
    let thermal_simplex = TableSpec {
        temperature: thermal.temperature,
        ..simplex.clone()
    };
    let thermal_binary = TableSpec {
        sources: vec![methane, Composition::pure(Component::Hydrogen)],
        ..thermal_simplex.clone()
    };
    for (name, spec) in [
        ("gerg_pressure_table", &isothermal),
        ("gerg_thermal_table", &thermal),
        ("gerg_simplex_table", &simplex),
        ("gerg_thermal_binary_table", &thermal_binary),
        ("gerg_thermal_ternary_table", &thermal_simplex),
    ] {
        let cached = OnceCell::new();
        let table = || cached.get_or_init(|| GasTable::build(&Gerg2008, spec).unwrap());
        let points = std::array::from_fn(|index| {
            let (ratio, pressure, mixture) = pressure_and_fractions(index);
            let temperature = match spec.temperature {
                TemperatureGrid::Isothermal(fixed) => fixed,
                TemperatureGrid::Thermal(_) => {
                    Temperature::from_kelvin(340.0 - 80.0 * ratio).unwrap()
                }
            };
            let fractions = match spec.sources.len() {
                1 => [1.0, 0.0, 0.0],
                2 => [mixture[0], 1.0 - mixture[0], 0.0],
                _ => mixture,
            };
            (pressure, temperature, fractions)
        });
        benchmark_table(c, name, table, &points, spec.sources.len());
    }

    let hydrogen = Composition::pure(Component::Hydrogen);
    let gas_h = Preset::GazH.composition();
    let gas_b = Preset::GazB.composition();
    let canonical = [
        Composition::pure(Component::Methane),
        hydrogen,
        Composition::pure(Component::Nitrogen),
    ];
    let binary = [gas_h, hydrogen];
    let natural = [gas_h, hydrogen, gas_b];
    let mut cache = GasTableCache::new(Gerg2008);
    for (name, sources) in [
        ("gerg_local_ternary_table", canonical.as_slice()),
        ("gerg_local_binary_gas_h_hydrogen", binary.as_slice()),
        (
            "gerg_local_ternary_gas_h_hydrogen_gas_b",
            natural.as_slice(),
        ),
    ] {
        let start = Instant::now();
        let table = cache
            .get_or_build_local_isothermal(temperature, sources)
            .unwrap();
        eprintln!(
            "{name} construction and calibration: {:?}, {:?}",
            start.elapsed(),
            table.local_validation().unwrap(),
        );
        let points = std::array::from_fn(|index| {
            let (_, pressure, mut fractions) = pressure_and_fractions(index);
            if sources.len() == 2 {
                fractions = [1.0 - fractions[1], fractions[1], 0.0];
            }
            (pressure, temperature, fractions)
        });
        benchmark_table(c, name, || &table, &points, sources.len());
        let mut group = c.benchmark_group(name);
        group.bench_function("cache_hit", |bencher| {
            bencher.iter(|| {
                black_box(
                    cache
                        .get_or_build_local_isothermal(black_box(temperature), black_box(sources))
                        .unwrap(),
                )
            });
        });
        group.finish();
    }
    let thermal_axis = GridAxis::new(250.0, 350.0, 31).unwrap();
    for (name, sources) in [
        ("gerg_local_thermal_binary", &canonical[..2]),
        ("gerg_local_thermal_ternary", canonical.as_slice()),
    ] {
        let cached = OnceCell::new();
        let table = || {
            cached
                .get_or_init(|| {
                    let start = Instant::now();
                    let table = GasTableCache::new(Gerg2008)
                        .get_or_build_local_thermal(thermal_axis, sources)
                        .unwrap();
                    eprintln!(
                        "{name} construction and calibration: {:?}, {} coefficient bytes, {:?}",
                        start.elapsed(),
                        table.local_thermal_coefficient_bytes().unwrap(),
                        table.local_validation().unwrap(),
                    );
                    table
                })
                .as_ref()
        };
        let points = std::array::from_fn(|index| {
            let (ratio, pressure, mixture) = pressure_and_fractions(index);
            let fractions = if sources.len() == 2 {
                [mixture[0], 1.0 - mixture[0], 0.0]
            } else {
                mixture
            };
            (
                pressure,
                Temperature::from_kelvin(340.0 - 80.0 * ratio).unwrap(),
                fractions,
            )
        });
        benchmark_table(c, name, table, &points, sources.len());
    }
}

fn pressure_and_fractions(index: usize) -> (f64, Pressure, [f64; 3]) {
    let ratio = ((29 * index) % 64) as f64 / 64.0;
    let pressure = Pressure::from_bar_abs(2.0 + 240.0 * ratio).unwrap();
    let hydrogen = 0.05 + 0.35 * ratio;
    let nitrogen = 0.12 - 0.10 * ratio;
    (
        ratio,
        pressure,
        [1.0 - hydrogen - nitrogen, hydrogen, nitrogen],
    )
}

fn benchmark_table<'a>(
    c: &mut Criterion,
    name: &str,
    table: impl Fn() -> &'a GasTable,
    points: &[(Pressure, Temperature, [f64; 3]); 64],
    source_count: usize,
) {
    let mut group = c.benchmark_group(name);
    let mut cursor = 0;
    let mut next = || {
        let (pressure, temperature, fractions) = &points[cursor];
        cursor = (cursor + 1) % points.len();
        black_box((*pressure, *temperature, &fractions[..source_count]))
    };
    group.bench_function("compressibility", |bencher| {
        let table = table();
        bencher.iter(|| {
            let (pressure, temperature, fractions) = next();
            black_box(
                table
                    .compressibility(pressure, temperature, fractions)
                    .unwrap(),
            )
        });
    });
    group.bench_function("compressibility_with_derivatives", |bencher| {
        let table = table();
        bencher.iter(|| {
            let (pressure, temperature, fractions) = next();
            black_box(
                table
                    .compressibility_with_derivatives(pressure, temperature, fractions)
                    .unwrap(),
            )
        });
    });
    group.bench_function("state_and_derivatives", |bencher| {
        let table = table();
        bencher.iter(|| {
            let (pressure, temperature, fractions) = next();
            black_box(table.evaluate(pressure, temperature, fractions).unwrap())
        });
    });
    group.finish();
}

criterion_group!(benches, benchmark_gas);
criterion_main!(benches);
