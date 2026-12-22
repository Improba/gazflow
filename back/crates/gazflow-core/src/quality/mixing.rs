//! Upwind constituent molar balances at fixed hydraulic port flows.

use std::collections::{BTreeMap, VecDeque};

use crate::{
    gas::composition::{COMPONENT_COUNT, Composition},
    linalg::{CscPattern, FaerNumericLu, FaerSparseLu, SparseError, SparseSolver},
    network::Network,
    steady::SteadyResult,
};

#[derive(Clone, Copy)]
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
    continuity_tolerance: f64,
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
    // Gas that actually enters the network through its boundaries (positive injections): the
    // scale of the noise floor, never the transfers between inner nodes.
    let mut injected_kg_s = 0.0;

    for (i, node) in network.nodes.iter().enumerate() {
        let q = state.net_injection_kg_s[&node.id];
        if q > 0.0 {
            let recipe = input.get(&node.id).ok_or_else(|| {
                format!("{}: positive gas injection requires a composition", node.id)
            })?;
            source[i] = concentrations(recipe).map(|c| q * c);
            incoming[i] += q;
            injected_kg_s += q;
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
    let mixed = steady_mix(
        &node_ids,
        &flows,
        &incoming,
        &outgoing,
        &source,
        &previous_recipes,
        continuity_tolerance * injected_kg_s,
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
    let source_mol_s: f64 = source.iter().flatten().sum();
    let mut molar_in = source;
    for flow in &flows {
        for (inflow, &concentration) in molar_in[flow.to].iter_mut().zip(&actual[flow.from]) {
            *inflow += flow.received * concentration;
        }
    }
    // Scale of a node balance: its own molar flow, but never less than the rounding floor of
    // the hydraulic solve: the continuity tolerance times the molar flow injected at the
    // boundaries. A dead-end node whose mass balance closes only to the continuity tolerance has
    // no scale of its own: its residue would otherwise count as a relative imbalance of one.
    let floor = continuity_tolerance * source_mol_s;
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

/// Keep the fast solve and its diagnostics. Only a failed stationary solve
/// can retry with equivalent equations for directly traceable circulations.
fn steady_mix(
    node_ids: &[&str],
    flows: &[Transfer],
    incoming: &[f64],
    outgoing: &[f64],
    source: &[[f64; COMPONENT_COUNT]],
    previous: &[Composition],
    negligible_kg_s: f64,
) -> Result<MixedConcentrations, String> {
    let attempt = |terms: &[Transfer]| {
        let mixed = mix(
            node_ids,
            terms,
            incoming,
            outgoing,
            source,
            previous,
            negligible_kg_s,
        )?;
        for (node, row) in node_ids.iter().zip(&mixed.values) {
            let total: f64 = row.iter().sum();
            if !total.is_finite() || total <= 0.0 || row.iter().any(|c| *c < -1e-12 * total) {
                return Err(format!("{node}: invalid solved molar concentration"));
            }
        }
        Ok(mixed)
    };
    attempt(flows).or_else(|original| {
        let Some(terms) = single_inlet_equations(flows, incoming, source) else {
            return Err(original);
        };
        attempt(&terms).map_err(|why| format!("{original}; single-inlet retry: {why}"))
    })
}

/// On a strongly connected block without local feed and with just one
/// upstream node, the unique solution is that node's concentration. A
/// maximum or minimum propagates to all predecessors, including the inlet.
/// This avoids losing its weight when recycle + inlet rounds to recycle.
/// Only the linear system changes. Conservation uses the original rates.
fn single_inlet_equations(
    flows: &[Transfer],
    incoming: &[f64],
    source: &[[f64; COMPONENT_COUNT]],
) -> Option<Vec<Transfer>> {
    let n = incoming.len();
    let mut next = vec![vec![]; n];
    let mut prev = vec![vec![]; n];
    let mut received = vec![0.; n];
    for f in flows {
        received[f.to] += f.received;
        next[f.from].push(f.to);
        prev[f.to].push(f.from);
    }
    // Iterative Kosaraju, restricted to nodes reachable from actual feeds.
    let fed = |i: usize| source[i].iter().any(|&q| q > 0.);
    let mut reached = vec![false; n];
    let mut order = Vec::new();
    let mut stack = Vec::new();
    for root in (0..n).filter(|&i| fed(i)) {
        stack.push((root, false));
        while let Some((i, done)) = stack.pop() {
            if done {
                order.push(i);
            } else if !reached[i] {
                reached[i] = true;
                stack.push((i, true));
                stack.extend(next[i].iter().map(|&j| (j, false)));
            }
        }
    }
    let mut block = vec![None; n];
    let mut inlet = vec![None; n];
    for root in order.into_iter().rev() {
        if block[root].is_some() {
            continue;
        }
        let mut members = vec![root];
        block[root] = Some(root);
        let mut cursor = 0;
        while cursor < members.len() {
            let i = members[cursor];
            cursor += 1;
            for &j in &prev[i] {
                if reached[j] && block[j].is_none() {
                    block[j] = Some(root);
                    members.push(j);
                }
            }
        }
        // An equality row requires a pure convex combination of the
        // incoming transfers. Never mask a missing or invalid contribution.
        if members.len() == 1
            || members
                .iter()
                .any(|&i| fed(i) || !incoming[i].is_finite() || incoming[i] != received[i])
        {
            continue;
        }
        let mut external = members
            .iter()
            .flat_map(|&i| &prev[i])
            .copied()
            .filter(|&j| block[j] != Some(root));
        if let Some(parent) = external.next()
            && reached[parent]
            && external.all(|other| other == parent)
        {
            for i in members {
                inlet[i] = Some(parent);
            }
        }
    }
    if inlet.iter().all(Option::is_none) {
        return None;
    }
    // Use the row's own denominator for the single coefficient of one.
    let mut terms: Vec<_> = flows
        .iter()
        .copied()
        .filter(|f| inlet[f.to].is_none())
        .collect();
    for (to, from) in inlet.into_iter().enumerate() {
        if let Some(from) = from {
            terms.push(Transfer {
                from,
                to,
                received: incoming[to],
            });
        }
    }
    Some(terms)
}

/// Solve node molar-concentration balances. Positive known feeds anchor the
/// instantaneous transfers. A circulating inventory-free component needs an
/// upstream reference just as it does in the stationary problem. `negligible_kg_s` is the flow
/// under which a node without upstream reference is idle (continuity tolerance times the gas
/// injected at the boundaries): a flow under the imbalance the hydraulic solve accepts cannot be
/// told from no flow, and dead-end branches of a solved network carry such rounding residues.
pub(super) fn mix(
    node_ids: &[&str],
    flows: &[Transfer],
    incoming: &[f64],
    outgoing: &[f64],
    source: &[[f64; COMPONENT_COUNT]],
    previous: &[Composition],
    negligible_kg_s: f64,
) -> Result<MixedConcentrations, String> {
    FixedMixing::new(node_ids, flows, incoming, outgoing, negligible_kg_s).mix(source, previous)
}

/// The same linear upwind system applies to mass fractions of injection origins.
pub(super) fn mix_fields<T: AsRef<[f64]> + AsMut<[f64]> + Clone>(
    node_ids: &[&str],
    flows: &[Transfer],
    incoming: &[f64],
    outgoing: &[f64],
    source: &[T],
    previous: impl Fn(usize) -> T,
    negligible_kg_s: f64,
) -> Result<(Vec<T>, Vec<bool>), String> {
    FixedMixing::new(node_ids, flows, incoming, outgoing, negligible_kg_s)
        .mix_fields(source, previous)
}

/// The numerical matrix is valid only for these borrowed rates and the last
/// reachability mask. Neither the source terms nor idle-node values are cached.
pub(super) struct FixedMixing<'a> {
    node_ids: &'a [&'a str],
    flows: &'a [Transfer],
    incoming: &'a [f64],
    outgoing: &'a [f64],
    negligible_kg_s: f64,
    outgoing_arcs: Vec<Vec<usize>>,
    last: Option<(Vec<bool>, FaerNumericLu)>,
}

impl<'a> FixedMixing<'a> {
    pub(super) fn new(
        node_ids: &'a [&'a str],
        flows: &'a [Transfer],
        incoming: &'a [f64],
        outgoing: &'a [f64],
        negligible_kg_s: f64,
    ) -> Self {
        let n = node_ids.len();
        let mut outgoing_arcs = vec![vec![]; n];
        for transfer in flows {
            outgoing_arcs[transfer.from].push(transfer.to);
        }
        Self {
            node_ids,
            flows,
            incoming,
            outgoing,
            negligible_kg_s,
            outgoing_arcs,
            last: None,
        }
    }

    pub(super) fn mix(
        &mut self,
        source: &[[f64; COMPONENT_COUNT]],
        previous: &[Composition],
    ) -> Result<MixedConcentrations, String> {
        let (values, reached) =
            self.mix_fields(source, |i| previous[i].molar_concentrations_mol_kg())?;
        Ok(MixedConcentrations { values, reached })
    }

    fn mix_fields<T: AsRef<[f64]> + AsMut<[f64]> + Clone>(
        &mut self,
        source: &[T],
        previous: impl Fn(usize) -> T,
    ) -> Result<(Vec<T>, Vec<bool>), String> {
        let n = self.node_ids.len();
        let mut anchors: VecDeque<_> = source
            .iter()
            .enumerate()
            .filter(|(_, row)| row.as_ref().iter().any(|&value| value > 0.0))
            .map(|(index, _)| index)
            .collect();
        let mut reached = vec![false; n];
        while let Some(node) = anchors.pop_front() {
            if !reached[node] {
                reached[node] = true;
                anchors.extend(self.outgoing_arcs[node].iter().copied());
            }
        }
        let mut rhs = source.to_vec();
        for (i, node) in self.node_ids.iter().enumerate() {
            if !reached[i] {
                if self.incoming[i] > self.negligible_kg_s
                    || self.outgoing[i] > self.negligible_kg_s
                {
                    return Err(format!(
                        "{node}: flowing gas has no upstream composition reference (incoming {:e} kg/s, outgoing {:e} kg/s)",
                        self.incoming[i], self.outgoing[i]
                    ));
                }
                // This idle node transports no constituents. Retain the declared
                // initial/reference composition and expose the lack of identification.
                rhs[i] = previous(i);
            } else {
                for c in rhs[i].as_mut() {
                    *c /= self.incoming[i];
                }
            }
        }
        if self.flows.is_empty() {
            return Ok((rhs, reached));
        }

        let factor = match &mut self.last {
            Some((mask, factor)) if *mask == reached => factor,
            slot => {
                &mut slot
                    .insert((
                        reached.clone(),
                        factorize(self.flows, self.incoming, &reached)?,
                    ))
                    .1
            }
        };
        let count = rhs.first().map_or(0, |row| row.as_ref().len());
        for component in 0..count {
            let source_column: Vec<_> = rhs.iter().map(|row| row.as_ref()[component]).collect();
            if source_column.iter().any(|&value| value != 0.0) {
                let values = FaerSparseLu
                    .solve(factor, &source_column)
                    .map_err(|why| format!("mixing column {component}: {why}"))?;
                for (row, value) in rhs.iter_mut().zip(values) {
                    row.as_mut()[component] = value;
                }
            }
        }
        Ok((rhs, reached))
    }
}

fn factorize(
    flows: &[Transfer],
    incoming: &[f64],
    reached: &[bool],
) -> Result<FaerNumericLu, String> {
    let n = reached.len();
    let mut columns = vec![BTreeMap::new(); n];
    for (i, column) in columns.iter_mut().enumerate() {
        column.insert(i, 1.0);
    }
    for flow in flows {
        // An idle node keeps its reference composition: its rounding residues do not couple it.
        if reached[flow.to] {
            *columns[flow.from].entry(flow.to).or_insert(0.0) -= flow.received / incoming[flow.to];
        }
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
    (|| {
        let matrix = CscPattern::try_new(n, offsets, rows)?;
        let symbolic = FaerSparseLu.analyze(&matrix)?;
        FaerSparseLu.factorize(&symbolic, &matrix, &coefficients)
    })()
    .map_err(|why: SparseError| format!("mixing matrix: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composition() -> Composition {
        Composition::pure(crate::gas::composition::Component::Methane)
    }

    #[test]
    fn traceable_recycle_keeps_its_single_upstream_mixture() {
        let tiny = f64::EPSILON / 8.;
        assert_eq!(1. + tiny, 1.);
        let edges = [
            Transfer {
                from: 0,
                to: 1,
                received: tiny,
            },
            Transfer {
                from: 1,
                to: 2,
                received: 1.,
            },
            Transfer {
                from: 2,
                to: 1,
                received: 1.,
            },
            Transfer {
                from: 2,
                to: 3,
                received: tiny,
            },
        ];
        let mut feed = [[0.; COMPONENT_COUNT]; 4];
        feed[0][0] = 3. * tiny;
        feed[0][1] = 4. * tiny;
        let rates = [tiny, 1., 1., tiny];
        let ids = ["entry", "a", "b", "exit"];
        // The unmodified matrix has a rank-one 2x2 block.
        let previous = [composition(); 4];
        assert!(mix(&ids, &edges, &rates, &rates, &feed, &previous, 0.).is_err());
        let mixed = steady_mix(&ids, &edges, &rates, &rates, &feed, &previous, 0.).unwrap();
        assert_eq!(mixed.reached, [true; 4]);
        for row in mixed.values {
            assert_eq!(row[0], 3.);
            assert_eq!(row[1], 4.);
        }
    }

    #[test]
    fn ambiguous_and_unfed_circulations_are_never_rewritten() {
        let mut feed = [[0.; COMPONENT_COUNT]; 4];
        feed[0][0] = 1.;
        feed[3][1] = 1.;
        let mut edges = vec![
            Transfer {
                from: 1,
                to: 2,
                received: 1.,
            },
            Transfer {
                from: 2,
                to: 1,
                received: 1.,
            },
        ];
        let ids = ["a", "b", "c", "d"];
        let rates = [1.; 4];
        let previous = [composition(); 4];
        assert!(single_inlet_equations(&edges, &rates, &feed).is_none());
        assert!(steady_mix(&ids, &edges, &rates, &rates, &feed, &previous, 0.).is_err());
        edges.push(Transfer {
            from: 0,
            to: 1,
            received: 1e-25,
        });
        feed[2][1] = 1e-25;
        assert!(single_inlet_equations(&edges, &rates, &feed).is_none());
        feed[2][1] = 0.;
        edges.push(Transfer {
            from: 3,
            to: 2,
            received: 1e-25,
        });
        assert!(single_inlet_equations(&edges, &rates, &feed).is_none());
        assert!(steady_mix(&ids, &edges, &rates, &rates, &feed, &previous, 0.).is_err());
    }

    #[test]
    fn fixed_rates_refresh_feed_and_idle_reference_at_each_front() {
        let edges = [Transfer {
            from: 0,
            to: 1,
            received: 2.,
        }];
        let mut fixed =
            FixedMixing::new(&["a", "b", "c"], &edges, &[2., 3., 0.], &[2., 3., 0.], 0.);
        for i in [0., 1., 0.25] {
            let feed = [[2. * i, 2. * (1. - i)], [1., 0.], [0., 0.]];
            let previous = |_| [1. - i, i];
            let cached = fixed.mix_fields(&feed, previous).unwrap();
            let fresh = mix_fields(
                &["a", "b", "c"],
                &edges,
                &[2., 3., 0.],
                &[2., 3., 0.],
                &feed,
                previous,
                0.,
            )
            .unwrap();
            assert_eq!(cached.1, [true, true, false]);
            for (a, b) in cached.0.iter().zip(fresh.0) {
                assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
            }
            assert_eq!(cached.0[2], previous(2));
        }
        let missing = fixed.mix_fields(&[[0., 0.]; 3], |_| [1., 0.]).unwrap_err();
        assert!(missing.starts_with("a: flowing gas has no upstream"));
    }

    #[test]
    fn mask_change_drops_the_old_matrix_even_at_roundoff_flows() {
        let eps = 1e-14;
        let edges = [Transfer {
            from: 0,
            to: 1,
            received: eps,
        }];
        let q = [eps, eps];
        let mut fixed = FixedMixing::new(&["a", "b"], &edges, &q, &q, 1e-12);
        for active in [true, false, true] {
            let feed = [[if active { eps } else { 0. }], [0.]];
            let (mixed, reached) = fixed.mix_fields(&feed, |_| [0.25]).unwrap();
            assert_eq!(reached, [active, active]);
            assert_eq!(
                mixed,
                if active {
                    vec![[1.]; 2]
                } else {
                    vec![[0.25]; 2]
                }
            );
        }
    }

    #[test]
    fn a_new_plan_changes_coefficients_even_with_the_same_mask() {
        for rate in [1., 3.] {
            let edges = [Transfer {
                from: 0,
                to: 1,
                received: rate,
            }];
            let q = [rate, 4.];
            let mut fixed = FixedMixing::new(&["a", "b"], &edges, &q, &q, 0.);
            let source = [[rate, 0.], [0., 4. - rate]];
            let (mixed, _) = fixed.mix_fields(&source, |_| unreachable!()).unwrap();
            assert_eq!(mixed[1], [rate / 4., 1. - rate / 4.]);
        }
    }

    /// Source 0 feeds sink 1; node 2 only carries a rounding residue and has no reference.
    fn run(residue: f64) -> Result<MixedConcentrations, String> {
        let mut source = vec![[0.0; COMPONENT_COUNT]; 3];
        source[0][0] = 10.0;
        let flows = [
            Transfer {
                from: 0,
                to: 1,
                received: 10.0,
            },
            Transfer {
                from: 2,
                to: 1,
                received: residue,
            },
        ];
        mix(
            &["a", "b", "c"],
            &flows,
            &[10.0, 10.0 + residue, 0.0],
            &[10.0, 10.0 + residue, residue],
            &source,
            &[composition(); 3],
            1e-12 * 10.0,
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
            Transfer {
                from: 1,
                to: 2,
                received: 1e-25,
            },
            Transfer {
                from: 2,
                to: 1,
                received: 1e-25,
            },
        ];
        let mixed = mix(
            &["a", "b", "c"],
            &flows,
            &[10.0, 1e-25, 1e-25],
            &[10.0, 1e-25, 1e-25],
            &source,
            &[composition(); 3],
            1e-12 * 10.0,
        )
        .unwrap();
        assert_eq!(mixed.reached, [true, false, false]);
    }

    /// The threshold is the continuity tolerance times the injected flow (10 kg/s here, so
    /// 1e-11 kg/s): noise just under it is ignored, a flow just above it is refused.
    #[test]
    fn the_noise_threshold_is_the_tolerance_times_the_injected_flow() {
        assert_eq!(run(0.5e-11).unwrap().reached, [true, true, false]);
        let error = run(2e-11).err().unwrap();
        assert!(error.contains("c: flowing gas has no upstream composition reference"));
    }

    #[test]
    fn a_real_flow_without_reference_is_still_refused() {
        let error = run(1e-6).err().unwrap();
        assert!(error.contains("c: flowing gas has no upstream composition reference"));
    }
}
