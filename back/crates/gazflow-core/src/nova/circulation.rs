//! Lower-bounded circulation for the mass-flow relaxation.

use std::collections::VecDeque;

pub(super) struct Arc {
    pub from: usize,
    pub to: usize,
    pub lower: f64,
    pub upper: f64,
}

pub(super) struct Cut {
    pub reachable: Vec<bool>,
    pub required: f64,
    pub carried: f64,
}

pub(super) enum Circulation {
    Feasible(Vec<f64>),
    Infeasible(Cut),
}

#[derive(Clone, Copy)]
struct Edge {
    to: usize,
    reverse: usize,
    capacity: f64,
}

type Graph = Vec<Vec<Edge>>;

fn add(graph: &mut Graph, from: usize, to: usize, capacity: f64) -> usize {
    let index = graph[from].len();
    let reverse = graph[to].len();
    graph[from].push(Edge {
        to,
        reverse,
        capacity,
    });
    graph[to].push(Edge {
        to: from,
        reverse: index,
        capacity: 0.0,
    });
    index
}

fn levels(graph: &Graph, source: usize) -> Vec<usize> {
    let mut level = vec![usize::MAX; graph.len()];
    level[source] = 0;
    let mut queue = VecDeque::from([source]);
    while let Some(node) = queue.pop_front() {
        for edge in &graph[node] {
            if edge.capacity > 0.0 && level[edge.to] == usize::MAX {
                level[edge.to] = level[node] + 1;
                queue.push_back(edge.to);
            }
        }
    }
    level
}

fn augment(
    graph: &mut Graph,
    level: &[usize],
    next: &mut [usize],
    node: usize,
    sink: usize,
    available: f64,
) -> f64 {
    if node == sink {
        return available;
    }
    while let Some(&edge) = graph[node].get(next[node]) {
        if edge.capacity > 0.0 && level[edge.to] == level[node] + 1 {
            let flow = augment(
                graph,
                level,
                next,
                edge.to,
                sink,
                available.min(edge.capacity),
            );
            if flow > 0.0 {
                graph[node][next[node]].capacity -= flow;
                graph[edge.to][edge.reverse].capacity += flow;
                return flow;
            }
        }
        next[node] += 1;
    }
    0.0
}

/// Arc lower bounds are finite and nonnegative. Upper bounds may be infinite.
/// A feasible circulation returns the total flow on each input arc in its original order.
pub(super) fn solve(nodes: usize, arcs: &[Arc]) -> Option<Circulation> {
    let source = nodes;
    let sink = nodes + 1;
    let mut graph = vec![Vec::new(); nodes + 2];
    let mut balance = vec![0.0; nodes];
    let mut indices = Vec::with_capacity(arcs.len());
    let mut scale = 0.0_f64;
    for arc in arcs {
        if arc.from >= nodes
            || arc.to >= nodes
            || arc.from == arc.to
            || !arc.lower.is_finite()
            || arc.lower < 0.0
            || arc.upper.is_nan()
            || arc.upper < arc.lower
        {
            return None;
        }
        balance[arc.from] -= arc.lower;
        balance[arc.to] += arc.lower;
        scale += arc.lower;
        indices.push(add(&mut graph, arc.from, arc.to, arc.upper - arc.lower));
    }
    if !scale.is_finite() {
        return None;
    }
    let mut required = 0.0;
    for (node, net) in balance.into_iter().enumerate() {
        if net > 0.0 {
            add(&mut graph, source, node, net);
            required += net;
        } else if net < 0.0 {
            add(&mut graph, node, sink, -net);
        }
    }
    let roundoff = (nodes + arcs.len()) as f64 * f64::EPSILON * scale.max(1.0);
    if !required.is_finite() {
        return None;
    }
    let mut carried = 0.0;
    while required - carried > roundoff {
        let level = levels(&graph, source);
        if level[sink] == usize::MAX {
            return Some(Circulation::Infeasible(Cut {
                reachable: level
                    .into_iter()
                    .take(nodes)
                    .map(|d| d != usize::MAX)
                    .collect(),
                required,
                carried,
            }));
        }
        let mut next = vec![0; graph.len()];
        loop {
            let flow = augment(
                &mut graph,
                &level,
                &mut next,
                source,
                sink,
                required - carried,
            );
            if flow <= 0.0 {
                break;
            }
            carried += flow;
        }
    }
    Some(Circulation::Feasible(
        arcs.iter()
            .zip(indices)
            .map(|(arc, index)| {
                let edge = graph[arc.from][index];
                arc.lower + graph[edge.to][edge.reverse].capacity
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(from: usize, to: usize, lower: f64, upper: f64) -> Arc {
        Arc {
            from,
            to,
            lower,
            upper,
        }
    }

    #[test]
    fn recovers_a_circulation_with_lower_bounds() {
        let arcs = [
            arc(0, 1, 7.0, 7.0),
            arc(1, 2, 0.0, f64::INFINITY),
            arc(2, 0, 0.0, 10.0),
        ];
        let Some(Circulation::Feasible(flows)) = solve(3, &arcs) else {
            panic!("expected a feasible circulation");
        };
        assert_eq!(flows, [7.0, 7.0, 7.0]);
    }

    #[test]
    fn finds_the_cut_when_an_arc_cannot_carry_the_required_flow() {
        let arcs = [
            arc(0, 1, 7.0, 7.0),
            arc(1, 2, 0.0, 5.0),
            arc(2, 0, 0.0, 10.0),
        ];
        let Some(Circulation::Infeasible(cut)) = solve(3, &arcs) else {
            panic!("expected a capacity cut");
        };
        assert_eq!(cut.reachable, [false, true, false]);
        assert_eq!(cut.required - cut.carried, 2.0);
    }

    #[test]
    fn a_connection_in_the_wrong_direction_does_not_supply_the_demand() {
        let arcs = [
            arc(0, 1, 3.0, 3.0),
            arc(2, 1, 0.0, 10.0),
            arc(0, 2, 0.0, 10.0),
        ];
        let Some(Circulation::Infeasible(cut)) = solve(3, &arcs) else {
            panic!("expected a directional cut");
        };
        assert_eq!(cut.reachable, [false, true, false]);
        assert_eq!(cut.carried, 0.0);
    }
}
