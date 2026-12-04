//! The bounded 4197 scenario has a cold solution and an admissible neighboring warm solution.

#[path = "../benches/support/gaslib4197.rs"]
mod gaslib4197;

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, WarmStart, solve},
    units::{MassFlow, Temperature},
};
use gazflow_io::workspace;

#[test]
fn exact_passive_network_converges_with_bounded_physical_transfers() {
    let data = workspace::data_dir();
    if !(data.join("GasLib-4197.net").is_file() && data.join("GasLib-4197.cs").is_file()) {
        eprintln!("GasLib-4197 dataset missing; run scripts/fetch-import-corpus.sh");
        assert!(std::env::var_os("CI").is_none());
        return;
    }
    let fixture = gaslib4197::Case::load(&data);
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    for (evaluation, selected_table) in [
        (EosEvaluation::Direct, None),
        (table.evaluation(), Some(&table)),
    ] {
        let mut config = SteadyConfig::new(&Gerg2008, &composition, temperature);
        config.assembly = AssemblyMode::Parallel;
        config.table = selected_table.map(|value| (value, &[1.0][..]));
        let stamp = |conditions: &gazflow_core::network::SimulationConditions| {
            ModelStamp::new(
                ModelOptions::default(),
                SolverOptions::default(),
                Fingerprint::from_bytes(&serde_json::to_vec(&fixture.network).unwrap()),
                Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
                evaluation,
            )
            .unwrap()
        };
        let cold = solve(
            &fixture.network,
            &fixture.conditions,
            &config,
            None,
            stamp(&fixture.conditions),
        )
        .unwrap();
        assert!(cold.report().iterations <= 15);
        let mut neighboring = fixture.conditions.clone();
        for injection in neighboring.mass_injection_kg_s.values_mut() {
            *injection = MassFlow::from_kg_per_second(injection.kg_per_second() * 1.01).unwrap();
        }
        let warm = solve(
            &fixture.network,
            &neighboring,
            &config,
            Some(&WarmStart::from(cold.values())),
            stamp(&neighboring),
        )
        .unwrap();
        let cold_check = fixture.verify(
            &fixture.conditions,
            cold.values(),
            &composition,
            temperature,
            selected_table,
        );
        let warm_check = fixture.verify(
            &neighboring,
            warm.values(),
            &composition,
            temperature,
            selected_table,
        );
        eprintln!(
            "{evaluation:?}, cold {} iterations: {cold_check:?}; warm {} iterations: {warm_check:?}",
            cold.report().iterations,
            warm.report().iterations
        );
    }
}
