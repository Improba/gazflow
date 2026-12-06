//! Report demand disconnected from pressure by the active branches at a failed iterate.

use crate::assembly::{structure::Partition, system::System};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn unreferenced_demand(
    system: &System<'_>,
    state: &[f64],
    tolerance: f64,
) -> Option<(String, Vec<String>)> {
    let links = system.active_connectivity(state, tolerance).ok()?;
    let points = &system.points;
    let mut partition = Partition::new(points.len());
    for link in &links {
        if link.passing {
            partition.join(link.from, link.to);
        }
    }
    let components: Vec<_> = (0..points.len()).map(|i| partition.root(i)).collect();
    let mut references = BTreeSet::new();
    let mut demand = BTreeSet::new();
    for (point, &component) in points.iter().zip(&components) {
        if point.column.is_none() {
            references.insert(component);
        }
        if point.injection < 0.0 {
            demand.insert(component);
        }
    }
    let mut blocked: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for link in &links {
        let from = components[link.from];
        let to = components[link.to];
        if link.upstream_pressure_anchor {
            references.insert(from);
        }
        if link.downstream_pressure_anchor {
            references.insert(to);
        }
        if from != to && !link.upstream_pressure_anchor && !link.downstream_pressure_anchor {
            blocked.entry(from).or_default().insert(&link.id);
            blocked.entry(to).or_default().insert(&link.id);
        }
    }
    let component = demand
        .difference(&references)
        .find(|id| blocked.contains_key(id))?;
    let zone: BTreeSet<_> = system
        .network
        .nodes
        .iter()
        .zip(&system.structure.node_group)
        .filter_map(|(node, &group)| (components[group] == *component).then_some(&node.id))
        .cloned()
        .collect();
    let blockers: Vec<_> = blocked[component].iter().map(|id| id.as_str()).collect();
    let nodes: Vec<_> = zone.iter().map(String::as_str).collect();
    let reason = format!(
        "zone [{}] carries a fixed flow without a pressure reference at the failed operating point; obstructing equipment [{}]",
        nodes.join(", "),
        blockers.join(", "),
    );
    let objects: BTreeSet<_> = zone
        .into_iter()
        .chain(blockers.into_iter().map(str::to_owned))
        .collect();
    Some((reason, objects.into_iter().collect()))
}
