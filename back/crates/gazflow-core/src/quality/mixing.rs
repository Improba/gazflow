//! Upwind constituent molar balances at fixed hydraulic port flows.

use std::collections::{BTreeMap, VecDeque};

use crate::{
    gas::composition::{COMPONENT_COUNT, Composition},
    linalg::{CscPattern, FaerSparseLu, SparseError, SparseSolver},
    network::Network,
    steady::SteadyResult,
};

/// Flow below which a node without upstream composition reference is idle, relative to the
/// total flow received by the network. It equals the default continuity tolerance (plan §4.3):
/// a flow under the mass imbalance the hydraulic solve accepts cannot be told from no flow, and
/// dead-end branches of a solved network carry such rounding residues.
pub(super) const NEGLIGIBLE_RELATIVE_FLOW: f64 = 1e-12;

pub(super) struct Transfer {
    pub from: usize,
    pub to: usize,
    pub received: f64,
}

pub(super) struct Transport {
    pub nodes: BTreeMap<String, Composition>,
    pub undetermined: Vec<String>,
    pub max_relative_component_imbalance: f64,
}

pub(super) fn solve(
    network: &Network,
    state: &SteadyResult,
    input: &BTreeMap<String, Composition>,
    previous: &BTreeMap<String, Composition>,
    concentrations: &dyn Fn(&Composition) -> [f64; COMPONENT_COUNT],
) -> Result<Transport, String> {
    let indices: BTreeMap<_, _> = network
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let n = network.nodes.len();
    let mut flows = Vec::new();
    let mut outgoing = vec![0.0; n];
    let mut incoming = vec![0.0; n];
    let mut source = vec![[0.0; COMPONENT_COUNT]; n];

    for (i, node) in network.nodes.iter().enumerate() {
        let q = state.net_injection_kg_s[&node.id];
        if q > 0.0 {
            let recipe = input.get(&node.id).ok_or_else(|| {
                format!("{}: positive gas injection requires a composition", node.id)
            })?;
            source[i] = concentrations(recipe).map(|c| q * c);
            incoming[i] += q;
        } else {
            outgoing[i] -= q;
        }
    }

    for element in &network.elements {
        let link = element.link();
        let q = state.mass_flow_kg_s[&link.id];
        let (from, to) = if q >= 0.0 {
            (indices[link.from.as_str()], indices[link.to.as_str()])
        } else {
            (indices[link.to.as_str()], indices[link.from.as_str()])
        };
        let sent = q.abs();
        let mut received = sent;
        if let Some(station) = state.compressor_stations.get(&link.id) {
            if let Some(fuel_node) = &station.fuel_node_id {
                outgoing[indices[fuel_node.as_str()]] += station.fuel_kg_s;
            }
            if q >= 0.0 {
                received = station.m_out_kg_s;
            }
        }
        outgoing[from] += sent;
        incoming[to] += received;
        if received > 0.0 {
            flows.push(Transfer { from, to, received });
        }
    }

    let node_ids: Vec<_> = network.nodes.iter().map(|node| node.id.as_str()).collect();
    let previous_recipes: Vec<_> = node_ids.iter().map(|&id| previous[id]).collect();
    let mixed = mix(
        &node_ids,
        &flows,
        &incoming,
        &outgoing,
        &source,
        &previous_recipes,
    )?;
    let undetermined = node_ids
        .into_iter()
        .zip(mixed.reached.iter().copied())
        .filter(|&(_, reached)| !reached)
        .map(|(id, _)| id.to_owned())
        .collect();
    let nodes = network
        .nodes
        .iter()
        .zip(mixed.values)
        .map(|(node, concentrations)| {
            let total: f64 = concentrations.into_iter().sum();
            if !total.is_finite()
                || total <= 0.0
                || concentrations.iter().any(|c| *c < -1e-12 * total)
            {
                return Err(format!("{}: invalid solved molar concentration", node.id));
            }
            let nonnegative = concentrations.map(|value| value.max(0.0));
            let composition = Composition::from_molar_concentrations(nonnegative)
                .map_err(|why| format!("{}: {why}", node.id))?;
            Ok((node.id.clone(), composition))
        })
        .collect::<Result<_, String>>()?;

    // Check the state that is actually transported, using both physical port rates.
    // The outlet composition is the node composition and never enters a source term.
    let actual: Vec<_> = network
        .nodes
        .iter()
        .map(|node| concentrations(&previous[&node.id]))
        .collect();
    let mut molar_in = source;
    for flow in &flows {
        for (inflow, &concentration) in molar_in[flow.to].iter_mut().zip(&actual[flow.from]) {
            *inflow += flow.received * concentration;
        }
    }
    // Scale of a node balance: its own molar flow, but never less than the rounding floor of
    // the hydraulic solve (NEGLIGIBLE_RELATIVE_FLOW of the molar flow of the whole network). A
    // dead-end node whose mass balance closes only to the continuity tolerance has no scale of
    // its own: its residue would otherwise count as a relative imbalance of one.
    let floor = NEGLIGIBLE_RELATIVE_FLOW * molar_in.iter().flatten().sum::<f64>();
    let max_relative_component_imbalance = molar_in
        .iter()
        .zip(actual.iter().zip(outgoing))
        .map(|(n_in, (c, q))| {
            let n_out = c.map(|value| q * value);
            let scale = n_in.iter().sum::<f64>().max(n_out.iter().sum()).max(floor);
            if scale == 0.0 {
                0.0
            } else {
                n_in.iter()
                    .zip(n_out)
                    .map(|(&a, b)| (a - b).abs() / scale)
                    .fold(0.0, f64::max)
            }
        })
        .fold(0.0, f64::max);
    Ok(Transport {
        nodes,
        undetermined,
        max_relative_component_imbalance,
    })
}

pub(super) struct MixedConcentrations {
    pub values: Vec<[f64; COMPONENT_COUNT]>,
    pub reached: Vec<bool>,
}

/// Solve node molar-concentration balances. Positive known feeds anchor the
/// instantaneous transfers. A circulating inventory-free component needs an
/// upstream reference just as it does in the stationary problem.
pub(super) fn mix(
    node_ids: &[&str],
    flows: &[Transfer],
    incoming: &[f64],
    outgoing: &[f64],
    source: &[[f64; COMPONENT_COUNT]],
    previous: &[Composition],
) -> Result<MixedConcentrations, String> {
    let n = node_ids.len();
    let mut outgoing_arcs = vec![vec![]; n];
    for transfer in flows {
        outgoing_arcs[transfer.from].push(transfer.to);
    }
    let mut anchors: VecDeque<_> = source
        .iter()
        .enumerate()
        .filter(|(_, row)| row.iter().any(|&value| value > 0.0))
        .map(|(index, _)| index)
        .collect();
    let mut reached = vec![false; n];
    while let Some(node) = anchors.pop_front() {
        if !reached[node] {
            reached[node] = true;
            anchors.extend(outgoing_arcs[node].iter().copied());
        }
    }
    let mut columns = vec![BTreeMap::new(); n];
    let mut rhs = source.to_vec();
    let negligible = NEGLIGIBLE_RELATIVE_FLOW * incoming.iter().sum::<f64>();
    for (i, node) in node_ids.iter().enumerate() {
        columns[i].insert(i, 1.0);
        if !reached[i] {
            if incoming[i] > negligible || outgoing[i] > negligible {
                return Err(format!(
                    "{node}: flowing gas has no upstream composition reference (incoming {:e} kg/s, outgoing {:e} kg/s)",
                    incoming[i], outgoing[i]
                ));
            }
            // This idle node transports no constituents. Retain the declared
            // initial/reference composition and expose the lack of identification.
            rhs[i] = previous[i].molar_concentrations_mol_kg();
        } else {
            for c in &mut rhs[i] {
                *c /= incoming[i];
            }
        }
    }
    for flow in flows {
        // An idle node keeps its reference composition: its rounding residues do not couple it.
        if reached[flow.to] {
            *columns[flow.from].entry(flow.to).or_insert(0.0) -= flow.received / incoming[flow.to];
        }
    }

    if flows.is_empty() {
        return Ok(MixedConcentrations {
            values: rhs,
            reached,
        });
    }

    let mut offsets = vec![0];
    let mut rows = Vec::new();
    let mut coefficients = Vec::new();
    for column in columns {
        for (row, value) in column {
            rows.push(row);
            coefficients.push(value);
        }
        offsets.push(rows.len());
    }
    let factor = (|| {
        let matrix = CscPattern::try_new(n, offsets, rows)?;
        let symbolic = FaerSparseLu.analyze(&matrix)?;
        FaerSparseLu.factorize(&symbolic, &matrix, &coefficients)
    })()
    .map_err(|why: SparseError| format!("molar mixing matrix: {why}"))?;
    let mut answer = vec![[0.0; COMPONENT_COUNT]; n];
    for component in 0..COMPONENT_COUNT {
        let source_column: Vec<_> = rhs.iter().map(|row| row[component]).collect();
        if source_column.iter().any(|&value| value != 0.0) {
            let values = FaerSparseLu
                .solve(&factor, &source_column)
                .map_err(|why| format!("molar mixing column {component}: {why}"))?;
            for (row, c) in answer.iter_mut().zip(values) {
                row[component] = c;
            }
        }
    }
    Ok(MixedConcentrations {
        values: answer,
        reached,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composition() -> Composition {
        Composition::pure(crate::gas::composition::Component::Methane)
    }

    /// Source 0 feeds sink 1; node 2 only carries a rounding residue and has no reference.
    fn run(residue: f64) -> Result<MixedConcentrations, String> {
        let mut source = vec![[0.0; COMPONENT_COUNT]; 3];
        source[0][0] = 10.0;
        let flows = [
            Transfer { from: 0, to: 1, received: 10.0 },
            Transfer { from: 2, to: 1, received: residue },
        ];
        mix(
            &["a", "b", "c"],
            &flows,
            &[10.0, 10.0 + residue, 0.0],
            &[10.0, 10.0 + residue, residue],
            &source,
            &[composition(); 3],
        )
    }

    #[test]
    fn a_rounding_residue_without_reference_leaves_the_node_idle() {
        let mixed = run(1e-20).unwrap();
        assert_eq!(mixed.reached, [true, true, false]);
    }

    /// A circulation of rounding residues between idle nodes must not make the system singular.
    #[test]
    fn a_residue_loop_between_idle_nodes_is_not_a_singular_system() {
        let mut source = vec![[0.0; COMPONENT_COUNT]; 3];
        source[0][0] = 10.0;
        let flows = [
            Transfer { from: 1, to: 2, received: 1e-25 },
            Transfer { from: 2, to: 1, received: 1e-25 },
        ];
        let mixed = mix(
            &["a", "b", "c"],
            &flows,
            &[10.0, 1e-25, 1e-25],
            &[10.0, 1e-25, 1e-25],
            &source,
            &[composition(); 3],
        )
        .unwrap();
        assert_eq!(mixed.reached, [true, false, false]);
    }

    #[test]
    fn a_real_flow_without_reference_is_still_refused() {
        let error = run(1e-6).err().unwrap();
        assert!(error.contains("c: flowing gas has no upstream composition reference"));
    }
}
