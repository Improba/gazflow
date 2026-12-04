//! Shared synthetic network fixtures for core integration tests.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pipe,
    Station,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Network {
    pub node_count: usize,
    pub edges: Vec<Edge>,
}

fn pipe(from: usize, to: usize) -> Edge {
    Edge {
        from,
        to,
        kind: Kind::Pipe,
    }
}

pub fn line() -> Network {
    Network {
        node_count: 3,
        edges: vec![pipe(0, 1), pipe(1, 2)],
    }
}

pub fn y() -> Network {
    Network {
        node_count: 4,
        edges: vec![pipe(0, 1), pipe(1, 2), pipe(1, 3)],
    }
}

pub fn cycle() -> Network {
    let mut network = line();
    network.edges.push(pipe(2, 0));
    network
}

pub fn station_on_line() -> Network {
    let mut network = line();
    network.edges[0].kind = Kind::Station;
    network
}

/// Each non-root vertex chooses a parent among the preceding vertices.
pub fn tree_from_parent_choices(choices: &[usize]) -> Network {
    let edges = choices
        .iter()
        .enumerate()
        .map(|(i, choice)| pipe(*choice % (i + 1), i + 1))
        .collect();
    Network {
        node_count: choices.len() + 1,
        edges,
    }
}

/// Converts edge flows to signed injections expected at the nodes.
pub fn injections(network: &Network, flows: &[i64]) -> Vec<i64> {
    assert_eq!(network.edges.len(), flows.len());
    let mut result = vec![0; network.node_count];
    for (edge, flow) in network.edges.iter().zip(flows) {
        result[edge.from] += flow;
        result[edge.to] -= flow;
    }
    result
}
