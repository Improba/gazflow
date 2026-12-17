//! Journée de 24 h en transitoire sur GasLib-4197 « tout ouvert », gaz décrit par grandeurs
//! globales, à pas imposé de 300 s, sorties horaires.
//!
//! HYPOTHÈSES D'ÉTUDE (jamais des données publiées) : celles de `steady_gaslib4197_global.rs`
//! (commandes tout ouvert, pression de référence par composante, gaz des injections hors sources
//! emprunté à la source la plus proche) et le profil de `support/day_profile.rs` : tous les
//! soutirages, massiques ou en volume normal, sont modulés de ±10 % sur la journée. Les sorties de
//! la nomination restent en volume normal : chaque pas les convertit avec la masse volumique
//! normale du mélange local. Le gaz suit un pseudo-constituant par source. Le bilan de masse
//! cumulé est asserté à la tolérance de `transient_network.rs` (1e-7 kg) ; pas, réductions de
//! pas et temps sont publiés (`--nocapture`) sans assertion de temps.

#[path = "support/day_profile.rs"]
#[allow(dead_code)]
mod day_profile;

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    options::{EosModel, ModelOptions},
    quality::{QualityInput, SourceGas},
    result::Fingerprint,
    steady::SteadyConfig,
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};

/// Lancer dans deux processus distincts pour attribuer la mémoire à chaque politique.
/// Le diagnostic historique et la recette sont dans docs/science/validation/transient/c05/.
#[test]
#[ignore = "long GasLib-4197 baseline, run the C05 audit with explicit memory limits"]
fn gaslib4197_global_gas_day_integrates_without_stopping() {
    global_day(false);
}

#[test]
#[ignore = "long GasLib-4197 reduced run, run the C05 audit with explicit memory limits"]
fn gaslib4197_global_gas_day_with_parcel_reduction() {
    global_day(true);
}

fn global_day(reduced: bool) {
    let dir = workspace::data_dir();
    let policy = reduced.then(|| gazflow_core::quality::transport::ParcelReduction {
        max_parcels_per_pipe: 256,
        mole_fraction_bin_width: 0.01,
        protected_mole_fractions: Default::default(),
    });
    let scn = "Nominations-4197-v1-20220119/nomination_hot_2476.scn";
    let mut inputs = std::collections::BTreeMap::new();
    for name in ["GasLib-4197.net", "GasLib-4197.cs", scn] {
        let path = dir.join(name);
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("C05 input {}: {error}", path.display()));
        inputs.insert(name, Fingerprint::from_bytes(&bytes));
    }
    eprintln!(
        "C05-BEGIN {}",
        serde_json::json!({"inputs": inputs, "policy": policy})
    );
    let study = all_open_global_gas_case(
        &dir.join("GasLib-4197.net"),
        &dir.join("GasLib-4197.cs"),
        &dir.join(scn),
    )
    .unwrap();
    // The nominal pseudo-critical EOS only selects the Papay form.
    let nominal = PseudoCritical::new(
        Pressure::from_bar_abs(46.8).unwrap(),
        Temperature::from_kelvin(188.8).unwrap(),
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.injection_gas = study.injection_gas.clone();
    let gas = SourceGas::for_network(&study.network, &input, &nominal)
        .unwrap()
        .expect("GasLib-4197 sources carry global properties");
    let mut hydraulic =
        SteadyConfig::new(&nominal, &composition, study.temperature).with_source_gas(&gas);
    hydraulic.constant_viscosity_pa_s = Some(1.1e-5);
    hydraulic.quality = Some(&input);
    assert_eq!(study.network.nodes.len(), 4197);
    let mut step = 0_usize;
    let started = std::time::Instant::now();
    let report = day_profile::run_observed_day(
        "GasLib-4197 (gaz global)",
        &study.network,
        &study.conditions,
        hydraulic,
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        policy.clone(),
        |sample| {
            step += 1;
            let state = &sample.values.state;
            let transport = &state
                .quality
                .as_ref()
                .expect("missing gas history")
                .transport;
            assert_eq!(transport.parcel_reduction(), policy.as_ref());
            let mut max_per_pipe = 0;
            let mut parcels = 0;
            for column in transport.columns().values() {
                let count = column.parcels().count();
                max_per_pipe = max_per_pipe.max(count);
                parcels += count;
            }
            let mut outside = Vec::new();
            let mut min_pa = f64::INFINITY;
            let mut max_pa = 0.0_f64;
            let mut worst = 0.0_f64;
            for node in &study.network.nodes {
                let p = state.pressure_pa_abs[&node.id];
                assert!(p.is_finite() && p > 0.0);
                min_pa = min_pa.min(p);
                max_pa = max_pa.max(p);
                let limits = node.pressure_bounds_pa_abs;
                let margin = limits
                    .min
                    .map_or(f64::INFINITY, |b| p - b.pascals())
                    .min(limits.max.map_or(f64::INFINITY, |b| b.pascals() - p));
                if margin < 0.0 {
                    let below_min = limits.min.is_some_and(|b| p < b.pascals());
                    outside.push((&node.id, below_min));
                    worst = worst.min(margin);
                }
            }
            let rss_peak_kib =
                std::fs::read_to_string("/proc/self/status")
                    .ok()
                    .and_then(|status| {
                        status
                            .lines()
                            .find(|line| line.starts_with("VmHWM:"))?
                            .split_whitespace()
                            .nth(1)?
                            .parse::<u64>()
                            .ok()
                    });
            eprintln!(
                "C05 {}",
                serde_json::json!({
                    "t_s": sample.time_s, "step_kg": sample.values.linepack_balance_error_kg,
                    "cumulative_kg": state.cumulative_balance_error_kg, "parcels": parcels,
                    "max_per_pipe": max_per_pipe, "node_count": state.pressure_pa_abs.len(),
                    "step": step, "linepack_kg": sample.values.linepack_kg,
                    "min_pa": min_pa, "max_pa": max_pa, "outside": outside.len(),
                    "outside_sha256": Fingerprint::from_bytes(&serde_json::to_vec(&outside).unwrap()),
                    "worst_pa": worst, "rss_peak_kib": rss_peak_kib,
                    "elapsed_s": started.elapsed().as_secs_f64(), "reduced": reduced,
                    "detailed": sample.detailed,
                })
            );
        },
    );
    assert_eq!(report.accepted_steps, step);
    assert_eq!(report.detailed_samples, 24);
    eprintln!(
        "C05-END {}",
        serde_json::json!({
            "accepted": report.accepted_steps, "hours": report.detailed_samples,
            "rejected": report.rejected_steps, "reductions": report.step_reductions,
            "stages": report.implicit_stages, "cells": report.cells,
            "initializer_s": report.initializer_s, "integration_s": report.integration_s,
            "cumulative_kg": report.cumulative_balance_error_kg, "peak_parcels": report.peak_parcels,
        })
    );
}
