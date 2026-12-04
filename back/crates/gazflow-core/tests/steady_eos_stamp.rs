use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::IdealGas;
use gazflow_core::network::{Network, SimulationConditions};
use gazflow_core::options::{EosModel, ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp};
use gazflow_core::steady::{SteadyConfig, solve};
use gazflow_core::units::Temperature;
use serde_json::json;

fn fixture() -> (Network, SimulationConditions) {
    serde_json::from_value(
        json!([{"nodes":[{"id":"a","kind":"entry","elevation_m":0}],"edges":[]},
                                 {"pressure_pa_abs":{"a":1e5}}]),
    )
    .unwrap()
}
fn stamp(eos: EosModel, regime: EosEvaluation) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(b"n"),
        Fingerprint::from_bytes(b"b"),
        regime,
    )
    .unwrap()
}

#[test]
fn ideal_gas_cannot_be_published_as_gerg() {
    let (n, c) = fixture();
    let ideal = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&ideal, &mixture, Temperature::from_kelvin(298.0).unwrap());
    assert!(
        solve(
            &n,
            &c,
            &config,
            None,
            stamp(EosModel::Gerg2008, EosEvaluation::Direct)
        )
        .is_err()
    );
}

#[test]
fn same_eos_name_and_regime_do_not_hide_different_table_parameters() {
    use gazflow_core::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};
    let (n, c) = fixture();
    let t = Temperature::from_kelvin(298.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let source = IdealGas::with_specific_gas_constant(2200.0, 480.0).unwrap();
    let different = IdealGas::with_specific_gas_constant(2200.0, 500.0).unwrap();
    let table = GasTable::build(
        &source,
        &TableSpec {
            pressure: GridAxis::new(1e5, 2e5, 6).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![mixture],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut config = SteadyConfig::new(&different, &mixture, t);
    config.table = Some((&table, &[1.0]));
    assert!(
        solve(
            &n,
            &c,
            &config,
            None,
            stamp(EosModel::IdealGas, EosEvaluation::PressureTable)
        )
        .is_err()
    );
    config.eos = &source;
    let answer = solve(
        &n,
        &c,
        &config,
        None,
        stamp(EosModel::IdealGas, EosEvaluation::PressureTable),
    )
    .unwrap();
    let closure = serde_json::to_value(&answer.values().closure).unwrap();
    assert_eq!(closure["eos"]["specific_gas_constant_j_kg_k"], 480.0);
}
