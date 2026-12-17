//! Separate C05 bounded-capacity experiment. The original raw and 256 tests stay unchanged.
//! See docs/science/validation/transient/c05/reserve/protocol.json.
use std::collections::BTreeMap;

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

const PIPES: usize = 3537;
const BASE: usize = 256;
const SHARED: usize = 128;
const TRACKED: &str = "pipe_1213";
const PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/science/validation/transient/c05/reserve/protocol.json");
const SHA: &str = "41f962378c741a5b6a2fc7f5e310e5c7f9e001b8d1aa12241a818824d9c4a2b7";

const SPLIT_PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/science/validation/transient/c05/reserve/split_protocol.json");
const SPLIT_SHA: &str = "7550025ef7ad3a37ca57aeaf96aa3bca279086c61f8a6bbd4504ef710a6b53fb";
const EXTRA: [f64; 2] = [81_150.0, 81_225.0];

#[test]
fn split_calendar_preserves_ramps_and_all_hourly_outputs() {
    use gazflow_core::{network::SimulationConditions, units::MassFlow};
    let mut base = SimulationConditions::default();
    base.mass_injection_kg_s
        .insert("exit".into(), MassFlow::from_kg_per_second(-17.3).unwrap());
    let (original, hours) = day_profile::day_schedule(&base);
    let (scheduled, outputs) = day_profile::quality_output_grid(&base, &EXTRA);
    assert_eq!(outputs.len(), 26);
    assert!(hours.iter().all(|t| outputs.contains(t)));
    assert!(EXTRA.iter().all(|t| outputs.contains(t)));
    for t in hours.into_iter().chain([
        0., 80_999., 81_000., 81_087.123, EXTRA[0], EXTRA[1], 81_300., 82_000.,
    ]) {
        assert_eq!(original.sample(t).unwrap(), scheduled.sample(t).unwrap());
        assert!(
            scheduled
                .sample_injection_composition(t)
                .unwrap()
                .is_none_or(|map| map.is_empty())
        );
    }
    let plain = serde_json::to_value(original).unwrap();
    let mut marked = serde_json::to_value(scheduled).unwrap();
    let knots = marked
        .as_object_mut()
        .unwrap()
        .remove("injection_composition_knots");
    assert_eq!(marked, plain);
    assert_eq!(
        knots.unwrap(),
        serde_json::json!([
            {"time_s": EXTRA[0], "injection_composition": {}},
            {"time_s": EXTRA[1], "injection_composition": {}}
        ])
    );
}

#[test]
fn shared_capacity_does_not_grant_each_pipe_a_second_budget() {
    let count = |a, b| {
        let mut inventory = Inventory::default();
        inventory.observe(TRACKED, a);
        inventory.observe("pipe_1", b);
        for _ in 2..PIPES {
            inventory.observe("other", 1);
        }
        inventory.allowed()
    };
    assert!(count(384, 256));
    assert!(count(300, 340));
    assert!(!count(384, 257));
    assert!(!count(385, 1));
    let mut crowded = Inventory::default();
    for _ in 0..PIPES {
        crowded.observe("other", 4);
    }
    assert!(!crowded.allowed());
}

#[derive(Default)]
struct Inventory<'a> {
    columns: BTreeMap<usize, usize>,
    extra: BTreeMap<&'a str, usize>,
    parcels: usize,
    shared: usize,
    max_per_pipe: usize,
}

impl<'a> Inventory<'a> {
    fn observe(&mut self, id: &'a str, size: usize) {
        assert!(size > 0);
        *self.columns.entry(size).or_default() += 1;
        self.parcels += size;
        self.max_per_pipe = self.max_per_pipe.max(size);
        if size > BASE {
            self.extra.insert(id, size);
            self.shared += size - BASE;
        }
    }

    fn allowed(&self) -> bool {
        self.columns.values().sum::<usize>() == PIPES
            && self.shared <= SHARED
            && self.parcels <= 3 * PIPES
    }
}

#[test]
#[ignore = "long GasLib-4197 bounded experiment, use the C05 reserve audit"]
fn gaslib4197_shared_reserve() {
    run_reserve(false);
}

#[test]
#[ignore = "distinct C05S proof, run audit_split.py against the original 256 and raw logs"]
fn gaslib4197_split_outputs() {
    run_reserve(true);
}

fn run_reserve(split: bool) {
    let dir = workspace::data_dir();
    assert_eq!(Fingerprint::from_bytes(PROTOCOL).as_str(), SHA);
    let (tag, protocol, extra): (&str, &str, &[f64]) = if split {
        assert_eq!(Fingerprint::from_bytes(SPLIT_PROTOCOL).as_str(), SPLIT_SHA);
        ("C05S", SPLIT_SHA, &EXTRA)
    } else {
        ("C05R", SHA, &[])
    };
    let policy = Some(gazflow_core::quality::transport::ParcelReduction {
        max_parcels_per_pipe: BASE + SHARED,
        mole_fraction_bin_width: 0.01,
        protected_mole_fractions: Default::default(),
    });
    let scn = "Nominations-4197-v1-20220119/nomination_hot_2476.scn";
    let mut inputs = std::collections::BTreeMap::new();
    for name in ["GasLib-4197.net", "GasLib-4197.cs", scn] {
        let path = dir.join(name);
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("{tag} input {}: {error}", path.display()));
        inputs.insert(name, Fingerprint::from_bytes(&bytes));
    }
    let mut header =
        serde_json::json!({"inputs": inputs, "policy": policy, "protocol_sha256": protocol});
    if split {
        header["required_endpoints_s"] = serde_json::json!(extra);
    }
    eprintln!("{tag}-BEGIN {header}");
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
    let report = day_profile::run_observed_day_at(
        "GasLib-4197 (gaz global)",
        &study.network,
        (&study.conditions, extra),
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

            let mut inventory = Inventory::default();
            let columns = transport.columns();
            for (id, column) in columns {
                inventory.observe(id, column.parcels().count());
            }
            let tracked = &columns[TRACKED];
            let material = &sample
                .values
                .quality
                .as_ref()
                .expect("material balance")
                .balance;
            let stored: f64 = columns.values().map(|column| column.mass_kg()).sum();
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
                "{tag} {}",
                serde_json::json!({
                    "t_s": sample.time_s, "step_kg": sample.values.linepack_balance_error_kg,
                    "cumulative_kg": state.cumulative_balance_error_kg, "parcels": inventory.parcels,
                    "columns": inventory.columns, "extra": inventory.extra,
                    "tracked": tracked.parcels().count(), "tracked_kg": tracked.mass_kg(),
                    "balance": material, "stored_kg": stored,
                    "max_per_pipe": inventory.max_per_pipe, "node_count": state.pressure_pa_abs.len(),
                    "step": step, "linepack_kg": sample.values.linepack_kg,
                    "min_pa": min_pa, "max_pa": max_pa, "outside": outside.len(),
                    "outside_sha256": Fingerprint::from_bytes(&serde_json::to_vec(&outside).unwrap()),
                    "worst_pa": worst, "rss_peak_kib": rss_peak_kib,
                    "elapsed_s": started.elapsed().as_secs_f64(), "reduced": true,
                    "detailed": sample.detailed,
                })
            );
            assert!(
                inventory.allowed(),
                "reserve exceeded at {} s, {} extra parcels, {} active parcels",
                sample.time_s,
                inventory.shared,
                inventory.parcels
            );
        },
    );
    assert_eq!(report.accepted_steps, step);
    assert_eq!(report.detailed_samples, 24 + extra.len());
    let mut end = serde_json::json!({
        "accepted": report.accepted_steps, "hours": report.detailed_samples - extra.len(),
        "rejected": report.rejected_steps, "reductions": report.step_reductions,
        "stages": report.implicit_stages, "cells": report.cells,
        "initializer_s": report.initializer_s, "integration_s": report.integration_s,
        "cumulative_kg": report.cumulative_balance_error_kg, "peak_parcels": report.peak_parcels,
    });
    if split {
        end["retained"] = serde_json::json!(report.detailed_samples);
    }
    eprintln!("{tag}-END {end}");
}
