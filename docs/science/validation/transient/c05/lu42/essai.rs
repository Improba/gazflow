//! Reproducible fixed-flow transport comparison. This never solves the hydraulics.
use std::{collections::BTreeMap, env, fs, time::Instant};

use gazflow_core::{
    gas::composition::{Component, Composition},
    network::Network,
    quality::{
        batches::{Batch, BatchColumn},
        transport::{TransportFlows, TransportState},
    },
    result::Fingerprint,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    network: Network,
    flows: TransportFlows,
    mass: BTreeMap<String, f64>,
    selected: String,
}

#[test]
fn transport_4197() {
    let path = env::var("CASE").unwrap();
    let data = fs::read(path).unwrap();
    let case: Case = serde_json::from_slice(&data).unwrap();
    let methane = Composition::pure(Component::Methane);
    let rich =
        Composition::from_components([(Component::Methane, 0.9), (Component::Hydrogen, 0.1)])
            .unwrap();
    let injection: BTreeMap<_, _> = case
        .flows
        .external_kg_s
        .iter()
        .filter(|&(_, q)| *q > 0.)
        .map(|(n, _)| (n.clone(), methane))
        .collect();
    for count in [0, 24] {
        let mut columns: BTreeMap<_, _> = case
            .mass
            .iter()
            .map(|(k, &kg)| (k.clone(), BatchColumn::uniform(kg, methane).unwrap()))
            .collect();
        if count > 0 {
            let id = &case.selected;
            let unit = 6. * case.flows.element_ports_kg_s[id][0];
            let rest = case.mass[id] - f64::from(count) * unit;
            let parcels = std::iter::once(Batch::isothermal(rest, methane)).chain(
                (0..count)
                    .map(|k| Batch::isothermal(unit, if k % 2 == 0 { rich } else { methane })),
            );
            columns.insert(id.clone(), BatchColumn::from_batches(parcels).unwrap());
        }
        let nodes = case
            .network
            .nodes
            .iter()
            .map(|n| (n.id.clone(), methane))
            .collect();
        let mut state = TransportState::new(&case.network, columns, nodes).unwrap();
        let start = Instant::now();
        let balance = state.advance(&case.flows, &injection, 150.).unwrap();
        let micros = start.elapsed().as_micros();
        let residual = balance.mass_residual_kg();
        let mol = balance
            .component_residual_moles()
            .into_iter()
            .map(f64::abs)
            .fold(0., f64::max);
        let bytes = serde_json::to_vec(&(state, balance)).unwrap();
        let hash = Fingerprint::from_bytes(&bytes);
        println!(
            "RESULT {count} {micros} {} {residual:e} {mol:e}",
            hash.as_str()
        );
        if let Ok(out) = env::var("SAVE") {
            fs::write(format!("{out}-{count}.json"), bytes).unwrap();
        }
    }
}
