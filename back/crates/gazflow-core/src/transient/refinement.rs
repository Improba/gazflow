//! A priori parcel resolution based on a stationary hydraulic state.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

use crate::{network::Network, quality::transport::ParcelRefinement};

use super::TransientState;

#[derive(Clone, Copy, PartialEq)]
struct Arrival<'a>(f64, &'a str);

// Only finite nonnegative travel times are inserted.
impl Eq for Arrival<'_> {}
impl Ord for Arrival<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then_with(|| self.1.cmp(other.1))
    }
}
impl PartialOrd for Arrival<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Edge<'a> {
    upstream: &'a str,
    pipe: Option<&'a str>,
    seconds: f64,
}

fn upstream<'a>(
    graph: &BTreeMap<&'a str, Vec<Edge<'a>>>,
    outlets: impl Iterator<Item = &'a str>,
    horizon: f64,
) -> BTreeSet<String> {
    let mut times = BTreeMap::new();
    let mut queue = BinaryHeap::new();
    for target in outlets {
        if times.insert(target, 0.).is_none() {
            queue.push(Arrival(0., target));
        }
    }
    let mut selected = BTreeSet::new();
    while let Some(Arrival(time, node)) = queue.pop() {
        if time > times[node] {
            continue;
        }
        for edge in graph.get(node).into_iter().flatten() {
            if let Some(id) = edge.pipe {
                selected.insert(id.to_owned());
            }
            let next = time + edge.seconds;
            if next < horizon && times.get(edge.upstream).is_none_or(|&known| next < known) {
                times.insert(edge.upstream, next);
                queue.push(Arrival(next, edge.upstream));
            }
        }
    }
    selected
}

impl ParcelRefinement {
    /// Select upstream storage pipes before the first step, using the initial
    /// direction of flow. Rank by |Δp| × |mass flow| (a proxy, not power).
    /// Walk back from the highest ranked outlets for at most `horizon_s`.
    /// Include the last pipe in full. Ties are broken by element identifier.
    /// Returns None when no storage pipe carries flow. Flow reversals later
    /// in the day may invalidate the ranking. Check against a finer run.
    pub fn from_stationary(
        network: &Network,
        initial: &TransientState,
        outlet_count: usize,
        horizon_s: f64,
        subdivisions: u32,
    ) -> Result<Option<Self>, String> {
        if outlet_count == 0 || !horizon_s.is_finite() || horizon_s <= 0.0 || subdivisions < 2 {
            return Err("invalid upstream selection controls".into());
        }
        let transport = &initial
            .quality
            .as_ref()
            .ok_or("missing parcel inventory")?
            .transport;
        transport.validate(network)?;
        let mut graph: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut ranked = Vec::new();
        let pressure = |id: &str| {
            initial
                .pressure_pa_abs
                .get(id)
                .copied()
                .filter(|p| p.is_finite() && *p > 0.)
                .ok_or_else(|| format!("{id}: missing or invalid pressure"))
        };
        for element in &network.elements {
            let link = element.link();
            let id = link.id.as_str();
            let q = initial
                .element_inlet_flow_kg_s
                .get(id)
                .copied()
                .filter(|q| q.is_finite())
                .ok_or_else(|| format!("{id}: missing or invalid flow"))?;
            if q == 0. {
                continue;
            }
            let (mut from, mut to) = (link.from.as_str(), link.to.as_str());
            if q < 0. {
                std::mem::swap(&mut from, &mut to);
            }
            let mut edge = Edge {
                upstream: from,
                pipe: None,
                seconds: 0.,
            };
            if let Some(column) = transport.columns().get(id) {
                let score = (pressure(from)? - pressure(to)?).abs() * q.abs();
                if !score.is_finite() {
                    return Err(format!("{id}: selection score overflow"));
                }
                ranked.push((score, id, to));
                edge.pipe = Some(id);
                edge.seconds = column.mass_kg() / q.abs();
            }
            graph.entry(to).or_default().push(edge);
        }
        ranked.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let outlets = ranked.into_iter().take(outlet_count).map(|(_, _, to)| to);
        let pipes = upstream(&graph, outlets, horizon_s);
        Ok((!pipes.is_empty()).then_some(Self {
            pipes,
            subdivisions,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortest_route_keeps_last_pipe_and_terminates_zero_time_cycles() {
        let edge = |upstream, pipe, seconds| Edge {
            upstream,
            pipe,
            seconds,
        };
        let graph = BTreeMap::from([
            (
                "out",
                vec![edge("b", Some("slow"), 9.), edge("a", Some("fast"), 1.)],
            ),
            ("a", vec![edge("b", None, 0.), edge("out", None, 0.)]),
            ("b", vec![edge("c", Some("last"), 3.)]),
            ("c", vec![edge("d", Some("far"), 2.)]),
        ]);
        let visit = |h| upstream(&graph, std::iter::once("out"), h);
        assert_eq!(visit(4.), ["fast", "last", "slow"].map(String::from).into());
        assert!(visit(4.1).contains("far"));
    }
}
