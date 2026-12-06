//! GasLib-4197, réseau complet, nomination publiée `hot_2476`, gaz décrit par grandeurs globales.
//!
//! Point de fonctionnement « tout ouvert » : toutes les commandes, la pression de référence de
//! la composante et le gaz des injections hors sources sont des HYPOTHÈSES D'ÉTUDE construites
//! par `gazflow_io::v2::gaslib::study`, pas des données publiées. Des pressions hors des bornes
//! publiées sont attendues et ne sont pas masquées : le test les compte.

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    options::{EosModel, ModelOptions, SolverOptions},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, solve},
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};

#[test]
fn full_network_all_open_converges_and_closes_the_mass_balance() {
    let dir = workspace::data_dir();
    let scn = dir.join("Nominations-4197-v1-20220119/nomination_hot_2476.scn");
    if !(dir.join("GasLib-4197.net").is_file() && scn.is_file()) {
        eprintln!("GasLib-4197 dataset missing; run scripts/fetch-import-corpus.sh");
        assert!(std::env::var_os("CI").is_none());
        return;
    }
    let study = all_open_global_gas_case(
        &dir.join("GasLib-4197.net"),
        &dir.join("GasLib-4197.cs"),
        &scn,
    )
    .unwrap();
    for line in &study.assumptions {
        eprintln!("{line}");
    }
    // The study declares what it assumed: the 32 injecting exits of the nomination keep their
    // nominated flow and borrow the gas of a source.
    assert_eq!(study.injection_gas.len(), 32);
    assert!(
        study
            .injection_gas
            .values()
            .all(|source| study.network.gas_sources.contains_key(source))
    );
    assert_eq!(study.anchors.len(), 1);
    for id in study.injection_gas.keys() {
        assert!(
            study.conditions.normal_volume_flow.contains_key(id)
                || study.conditions.mass_injection_kg_s.contains_key(id),
            "{id}: nominated injection must not be cancelled"
        );
    }

    // The nominal pseudo-critical EOS only selects the Papay form; the local mixture's
    // constants replace its own.
    let nominal = PseudoCritical::new(
        Pressure::from_bar_abs(46.8).unwrap(),
        Temperature::from_kelvin(188.8).unwrap(),
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&nominal, &composition, study.temperature);
    config.assembly = AssemblyMode::Parallel;
    config.constant_viscosity_pa_s = Some(1.1e-5);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.injection_gas = study.injection_gas.clone();
    config.quality = Some(&input);
    let solver = SolverOptions::default();
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(&study.network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(&study.conditions, &input)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let started = std::time::Instant::now();
    let solution = solve(&study.network, &study.conditions, &config, None, stamp)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let elapsed = started.elapsed();
    let state = solution.values();
    let quality = state.quality.as_ref().unwrap();

    // Mass balance, recomputed from the signed element flows and the net injections.
    let mut residual: std::collections::BTreeMap<&str, f64> = state
        .net_injection_kg_s
        .iter()
        .map(|(id, q)| (id.as_str(), *q))
        .collect();
    for element in &study.network.elements {
        let link = element.link();
        let q = state.mass_flow_kg_s[&link.id];
        *residual.get_mut(link.from.as_str()).unwrap() -= q;
        *residual.get_mut(link.to.as_str()).unwrap() += q;
    }
    let throughput: f64 = state
        .net_injection_kg_s
        .values()
        .filter(|q| **q > 0.0)
        .sum();
    let worst = residual.values().fold(0.0_f64, |a, r| a.max(r.abs()));
    assert!(
        worst <= solver.continuity_tolerance * throughput,
        "nodal mass balance {worst:e} kg/s for a throughput of {throughput:e} kg/s"
    );
    assert!(
        solution.report().relative_mass_imbalance <= solver.continuity_tolerance,
        "{:e}",
        solution.report().relative_mass_imbalance
    );
    let net: f64 = state.net_injection_kg_s.values().sum();
    assert!(net.abs() <= solver.continuity_tolerance * throughput, "{net:e}");

    // The nominated flow removed from each anchor against the flow the solve finds there: the
    // gap is the imbalance of the nomination of its component, which the anchor absorbs. It
    // must stay within what the global balance closes to.
    for (id, nominated) in &study.anchor_nominated_kg_s {
        let computed = state.net_injection_kg_s[id];
        let gap = computed - nominated;
        eprintln!(
            "anchor {id}: nominated {nominated:.6} kg/s removed, computed {computed:.6} kg/s, gap {gap:e} kg/s ({:e} of the throughput)",
            gap / throughput
        );
        assert!(
            gap.abs() <= solver.continuity_tolerance * throughput,
            "{id}: gap {gap:e} kg/s between nominated and computed anchor flow"
        );
    }

    // Pressures outside the published bounds are expected at this operating point.
    let (mut below, mut above) = (0, 0);
    for node in &study.network.nodes {
        let p = state.pressure_pa_abs[&node.id];
        below += usize::from(node.pressure_bounds_pa_abs.min.is_some_and(|b| p < b.pascals()));
        above += usize::from(node.pressure_bounds_pa_abs.max.is_some_and(|b| p > b.pascals()));
    }
    eprintln!(
        "converged in {elapsed:?}: {} quality iterations, {below} nodes below and {above} above their published pressure bounds out of {}",
        quality.iterations,
        study.network.nodes.len()
    );
    assert!(quality.global_gas.is_some());
}
