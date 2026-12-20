//! Quasi-steady pressure and flow reconstruction on a connected horizontal pipe network.
//! Signed external injections are observed or known zero except at one balancing node.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use gazflow_core::network::{Element, Network};
use serde::Serialize;

use super::{
    Anchor, EstimationMethod, EstimationOptions, Issue, Replay, Result, Sample, Unit, Value,
    invalid, linear_window, robust_anchor, sample, value,
};

/// Frozen configuration for a replay with fixed topology. Both sensor maps are node to sensor.
#[derive(Clone, Debug)]
pub struct MeshModel {
    pub slack_node: String,
    pub zero_injection_nodes: BTreeSet<String>,
    /// Positive measured injection enters the network, negative injection withdraws gas.
    pub injection_sensors: BTreeMap<String, String>,
    pub pressure_sensors: BTreeMap<String, String>,
    /// Whole-pipe K in Pa²/(kg/s)² for each pipe, including isolated pipes.
    pub pipe_coefficients: BTreeMap<String, f64>,
    pub out_of_service: BTreeSet<String>,
}

/// Reconstructed physical state. Flow signs follow the network's declared orientations.
#[derive(Debug, PartialEq, Serialize)]
pub struct MeshState {
    pub pressures_pa_abs: BTreeMap<String, Value>,
    pub flows_kg_s: BTreeMap<String, Value>,
    pub slack_injection_kg_s: Value,
    pub max_nodal_residual_kg_s: f64,
    pub max_pipe_residual_pa2: f64,
}

/// Complete state or explicit refusal, with the current observation and topology exclusions.
#[derive(Debug, PartialEq, Serialize)]
pub struct MeshEstimate {
    pub utc_ms: i64,
    pub method: EstimationMethod,
    pub pressure_age_ms: Option<u64>,
    pub issues: Vec<Issue>,
    pub excluded_sensors: Vec<String>,
    pub out_of_service: BTreeSet<String>,
    pub state: Option<MeshState>,
}

struct Pipe {
    id: String,
    from: usize,
    to: usize,
    k: f64,
}

impl Pipe {
    fn loss(&self, flow: f64) -> f64 {
        self.k * flow * flow.abs()
    }
}

#[derive(Clone, Copy)]
struct Step {
    parent: usize,
    child: usize,
    pipe: usize,
    sign: f64,
}

/// A chord and the return path through the tree. Sorted by pipe index so the
/// summation order does not depend on the input order of the pipes.
struct Cycle(Vec<(usize, f64)>);

impl Cycle {
    fn new(index: usize, chord: &Pipe, parents: &[Option<Step>], depth: &[usize]) -> Self {
        let mut edges = vec![(index, 1.0)];
        let (mut from, mut to) = (chord.from, chord.to);
        // Follow each endpoint to the common ancestor. The return path
        // ascends from the head and descends towards the tail of the chord.
        while from != to {
            if depth[from] >= depth[to] {
                let step = parents[from].expect("non-root tail");
                edges.push((step.pipe, step.sign));
                from = step.parent;
            } else {
                let step = parents[to].expect("non-root head");
                edges.push((step.pipe, -step.sign));
                to = step.parent;
            }
        }
        edges.sort_unstable_by_key(|&(i, _)| i);
        Self(edges)
    }

    /// Minimize the strictly convex pipe potential along this circulation.
    /// The two endpoints bracket the root even when a pipe reverses.
    fn adjust(&self, pipes: &[Pipe], flow: &mut [f64]) -> Option<()> {
        let mut hi = self
            .0
            .iter()
            .map(|&(i, _)| flow[i].abs())
            .fold(0.0, f64::max);
        let mut lo = -hi;
        for _ in 0..64 {
            let x = lo.midpoint(hi);
            if x == lo || x == hi {
                break;
            }
            let loss: f64 = self
                .0
                .iter()
                .map(|&(i, c)| c * pipes[i].loss(flow[i] + x * c))
                .sum();
            if !loss.is_finite() {
                return None;
            }
            if loss == 0.0 {
                lo = x;
                hi = x;
                break;
            }
            if loss > 0.0 { hi = x } else { lo = x }
        }
        let correction = lo.midpoint(hi);
        for &(i, c) in &self.0 {
            flow[i] += correction * c;
        }
        Some(())
    }

    fn closed(&self, pipes: &[Pipe], flow: &[f64]) -> bool {
        let mut signed = 0.0;
        let mut scale = 0.0;
        for &(i, c) in &self.0 {
            let loss = pipes[i].loss(flow[i]);
            signed += c * loss;
            scale += loss.abs();
        }
        scale.is_finite() && signed.abs() <= 64.0 * f64::EPSILON * scale.max(1.0)
    }
}

/// Indexed topology and observation contract, independent of the replay and its clock.
pub struct MeshEstimator {
    model: MeshModel,
    options: EstimationOptions,
    index: BTreeMap<String, usize>,
    pipes: Vec<Pipe>,
    tree: Vec<Step>,
    cycles: Vec<Cycle>,
}

// Relative squared pressure loss from slack to each node and oriented pipe flow.
struct Solution {
    drop: Vec<f64>,
    flow: Vec<f64>,
}

struct Frame {
    injections: Vec<f64>,
    slack_sigma: f64,
    solution: Solution,
    scale: Solution,
    suspect: bool,
}

impl MeshEstimator {
    /// Validate every nodal role and build a spanning tree after removing declared outages.
    pub fn new(network: &Network, model: MeshModel, options: EstimationOptions) -> Result<Self> {
        network.validate().map_err(|why| invalid(why.to_string()))?;
        let index: BTreeMap<_, _> = network
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.clone(), i))
            .collect();
        let mut sensors = BTreeSet::new();
        if model.pressure_sensors.is_empty()
            || !index.contains_key(&model.slack_node)
            || model
                .zero_injection_nodes
                .iter()
                .chain(model.pressure_sensors.keys())
                .chain(model.injection_sensors.keys())
                .any(|id| !index.contains_key(id))
            || model
                .pressure_sensors
                .values()
                .chain(model.injection_sensors.values())
                .any(|id| id.trim().is_empty() || !sensors.insert(id))
            || !options.max_pressure_half_width_pa.is_finite()
            || options.max_pressure_half_width_pa <= 0.0
            || !options.pressure_process_stddev_pa_per_minute.is_finite()
            || options.pressure_process_stddev_pa_per_minute < 0.0
        {
            return Err(invalid(
                "référence, capteurs ou limites d’incertitude invalides",
            ));
        }
        for node in &network.nodes {
            let roles = usize::from(node.id == model.slack_node)
                + usize::from(model.zero_injection_nodes.contains(&node.id))
                + usize::from(model.injection_sensors.contains_key(&node.id));
            if roles != 1 || node.elevation_m != network.nodes[0].elevation_m {
                return Err(invalid(format!(
                    "rôle d’injection ou altitude incorrects pour {}",
                    node.id
                )));
            }
        }
        if model.pipe_coefficients.len() != network.elements.len()
            || model
                .out_of_service
                .iter()
                .any(|id| !model.pipe_coefficients.contains_key(id))
        {
            return Err(invalid("inventaire des conduites incompatible"));
        }
        let mut pipes = Vec::new();
        for element in &network.elements {
            let Element::Pipe { link, .. } = element else {
                return Err(invalid("seules les conduites passives sont admises"));
            };
            let k = model
                .pipe_coefficients
                .get(&link.id)
                .copied()
                .filter(|k| k.is_finite() && *k > 0.0)
                .ok_or_else(|| {
                    invalid(format!("coefficient absent ou invalide pour {}", link.id))
                })?;
            if !model.out_of_service.contains(&link.id) {
                pipes.push(Pipe {
                    id: link.id.clone(),
                    from: index[&link.from],
                    to: index[&link.to],
                    k,
                });
            }
        }
        pipes.sort_by(|a, b| a.id.cmp(&b.id));
        let mut estimator = Self {
            model,
            options,
            index,
            pipes,
            tree: Vec::new(),
            cycles: Vec::new(),
        };
        estimator.build_tree()?;
        Ok(estimator)
    }

    fn build_tree(&mut self) -> Result<()> {
        let n = self.index.len();
        let root = self.index[&self.model.slack_node];
        let mut adjacency = vec![vec![]; n];
        for (i, p) in self.pipes.iter().enumerate() {
            adjacency[p.from].push((i, p.to, 1.0));
            adjacency[p.to].push((i, p.from, -1.0));
        }
        let mut visited = vec![false; n];
        let mut used = vec![false; self.pipes.len()];
        let mut parents = vec![None; n];
        let mut depth = vec![0; n];
        let mut queue = VecDeque::from([root]);
        visited[root] = true;
        while let Some(parent) = queue.pop_front() {
            for &(pipe, child, sign) in &adjacency[parent] {
                if !visited[child] {
                    visited[child] = true;
                    used[pipe] = true;
                    queue.push_back(child);
                    let step = Step {
                        parent,
                        child,
                        pipe,
                        sign,
                    };
                    parents[child] = Some(step);
                    depth[child] = depth[parent] + 1;
                    self.tree.push(step);
                }
            }
        }
        for (id, &i) in &self.index {
            if !visited[i] {
                return Err(invalid(format!(
                    "îlot inobservable hors référence au nœud {id}"
                )));
            }
        }
        if n < 2 {
            return Err(invalid("au moins deux nœuds requis"));
        }
        for (i, in_tree) in used.into_iter().enumerate() {
            if !in_tree {
                self.cycles
                    .push(Cycle::new(i, &self.pipes[i], &parents, &depth));
            }
        }
        Ok(())
    }

    fn tree_flows(&self, mut injections: Vec<f64>) -> Vec<f64> {
        let mut flow = vec![0.0; self.pipes.len()];
        for step in self.tree.iter().rev() {
            let net = injections[step.child];
            flow[step.pipe] = -step.sign * net;
            injections[step.parent] += net;
        }
        flow
    }

    fn solve(&self, injections: &[f64]) -> Option<Solution> {
        let mut flow = self.tree_flows(injections.to_vec());
        if !self.cycles.is_empty() {
            // A later chord can disturb a loop already visited in this sweep.
            // Check every loop on the same final state, also for ±sigma solves.
            let mut closed = false;
            for _ in 0..256 {
                for cycle in &self.cycles {
                    cycle.adjust(&self.pipes, &mut flow)?;
                }
                if self.cycles.iter().all(|c| c.closed(&self.pipes, &flow)) {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return None;
            }
        }
        let mut drop = vec![0.0; injections.len()];
        for s in &self.tree {
            drop[s.child] = drop[s.parent] + s.sign * self.pipes[s.pipe].loss(flow[s.pipe]);
        }
        drop.iter()
            .chain(&flow)
            .all(|x| x.is_finite())
            .then_some(Solution { flow, drop })
    }

    fn frame(
        &self,
        replay: &Replay,
        at: i64,
        excluded: &mut Vec<String>,
    ) -> std::result::Result<Frame, Issue> {
        let mut injections = vec![0.0; self.index.len()];
        let mut errors = Vec::new();
        let mut suspect = false;
        for (node, id) in &self.model.injection_sensors {
            if let Some(obs) = sample(replay.reading(id, at), 0.0) {
                let i = self.index[node];
                injections[i] = obs.value;
                errors.push((i, obs.sigma));
                suspect |= obs.suspect;
            } else {
                excluded.push(id.clone());
            }
        }
        if errors.len() != self.model.injection_sensors.len() {
            return Err(Issue::FlowMissing);
        }
        let slack = self.index[&self.model.slack_node];
        injections[slack] = -injections.iter().sum::<f64>();
        let solution = self
            .solve(&injections)
            .ok_or(Issue::InvalidHydraulicState)?;
        let mut scale = Solution {
            flow: vec![0.0; self.pipes.len()],
            drop: vec![0.0; self.index.len()],
        };
        let mut slack_sigma = 0.0;
        // Local deterministic sensitivity, taking the larger of ±sigma for each input.
        for (i, sigma) in errors {
            slack_sigma += sigma;
            let perturb = |dx: f64| {
                let mut rhs = injections.clone();
                rhs[i] += dx;
                rhs[slack] -= dx;
                self.solve(&rhs).ok_or(Issue::InvalidHydraulicState)
            };
            let plus = perturb(sigma)?;
            let minus = perturb(-sigma)?;
            let accumulate = |scale: &mut [f64], base: &[f64], a: &[f64], b: &[f64]| {
                for (j, total) in scale.iter_mut().enumerate() {
                    *total += (a[j] - base[j]).abs().max((b[j] - base[j]).abs());
                }
            };
            accumulate(&mut scale.flow, &solution.flow, &plus.flow, &minus.flow);
            accumulate(&mut scale.drop, &solution.drop, &plus.drop, &minus.drop);
        }
        Ok(Frame {
            injections,
            slack_sigma,
            solution,
            scale,
            suspect,
        })
    }

    fn anchor(
        &self,
        replay: &Replay,
        at: i64,
        frame: Option<&Frame>,
        excluded: &mut Vec<String>,
    ) -> Option<Anchor> {
        let mut samples = Vec::new();
        for (node, id) in &self.model.pressure_sensors {
            let Some(obs) = sample(replay.reading(id, at), 0.0).filter(|s| s.sigma > 0.0) else {
                excluded.push(id.clone());
                continue;
            };
            let Some(frame) = frame else { continue };
            let i = self.index[node];
            let root = (obs.value.powi(2) + frame.solution.drop[i]).sqrt();
            let sigma = (obs.value * obs.sigma + 0.5 * frame.scale.drop[i]) / root;
            if root > 0.0 && sigma > 0.0 && value(root, sigma).is_some() {
                samples.push(Sample {
                    value: root,
                    sigma,
                    suspect: obs.suspect || frame.suspect,
                });
            } else {
                excluded.push(id.clone());
            }
        }
        robust_anchor(at, &samples)
    }

    fn state(&self, frame: &Frame, root: f64, sigma: f64) -> Option<MeshState> {
        if root <= 0.0 || sigma < 0.0 {
            return None;
        }
        let mut pressures_pa_abs = BTreeMap::new();
        let mut pressures = vec![0.0; self.index.len()];
        for (node, &i) in &self.index {
            let p = (root.powi(2) - frame.solution.drop[i]).sqrt();
            if p <= 0.0 {
                return None;
            }
            pressures[i] = p;
            let uncertainty = (root * sigma + 0.5 * frame.scale.drop[i]) / p;
            pressures_pa_abs.insert(node.clone(), value(p, uncertainty)?);
        }
        let mut flows_kg_s = BTreeMap::new();
        let mut residuals = frame.injections.clone();
        let mut max_pipe_residual_pa2 = 0.0_f64;
        for (i, p) in self.pipes.iter().enumerate() {
            let q = frame.solution.flow[i];
            flows_kg_s.insert(p.id.clone(), value(q, frame.scale.flow[i])?);
            residuals[p.from] -= q;
            residuals[p.to] += q;
            let loss = pressures[p.from].powi(2) - pressures[p.to].powi(2) - p.loss(q);
            if !loss.is_finite() {
                return None;
            }
            max_pipe_residual_pa2 = max_pipe_residual_pa2.max(loss.abs());
        }
        if residuals.iter().any(|e| !e.is_finite()) {
            return None;
        }
        let max_nodal_residual_kg_s = residuals.into_iter().map(f64::abs).fold(0.0, f64::max);
        let slack_injection_kg_s = value(
            frame.injections[self.index[&self.model.slack_node]],
            frame.slack_sigma,
        )?;
        Some(MeshState {
            pressures_pa_abs,
            flows_kg_s,
            slack_injection_kg_s,
            max_nodal_residual_kg_s,
            max_pipe_residual_pa2,
        })
    }

    fn times(&self, replay: &Replay, method: EstimationMethod) -> Result<BTreeSet<i64>> {
        let now = replay.now_utc_ms();
        let mut times = BTreeSet::from([now]);
        for (sensors, unit) in [
            (&self.model.injection_sensors, Unit::KgS),
            (&self.model.pressure_sensors, Unit::PaAbs),
        ] {
            for (node, id) in sensors {
                if !replay
                    .sensor(id)
                    .is_some_and(|s| s.unit.canonical() == unit && s.location == *node)
                {
                    return Err(invalid(format!(
                        "registre incompatible pour {id} au nœud {node}"
                    )));
                }
            }
        }
        if let EstimationMethod::Window { lookback_ms } = method {
            if lookback_ms == 0 || lookback_ms < self.options.max_pressure_age_ms {
                return Err(invalid(
                    "fenêtre temporelle inférieure à l’âge admis ou vide",
                ));
            }
            let start = now.saturating_sub_unsigned(lookback_ms);
            for id in self.model.pressure_sensors.values() {
                times.extend(replay.readings(id, start..now)?.map(|s| s.measured_utc_ms));
            }
        }
        Ok(times)
    }

    /// Reconstruct only from already delivered measurements. A historical pressure
    /// can bridge a short gap but never replaces a missing current injection.
    pub fn estimate(&self, replay: &Replay, method: EstimationMethod) -> Result<MeshEstimate> {
        let now = replay.now_utc_ms();
        let mut issues = BTreeSet::new();
        let mut anchors = Vec::new();
        let mut current = None;
        let mut excluded_sensors = Vec::new();
        for at in self.times(replay, method)? {
            let mut excluded = Vec::new();
            let frame = self.frame(replay, at, &mut excluded);
            if let Some(anchor) = self.anchor(replay, at, frame.as_ref().ok(), &mut excluded) {
                anchors.push(anchor);
            }
            if at == now {
                excluded_sensors = excluded;
                match frame {
                    Ok(f) => {
                        if f.suspect {
                            issues.insert(Issue::FlowSuspect);
                        }
                        current = Some(f);
                    }
                    Err(reason) => {
                        issues.insert(reason);
                    }
                }
            }
        }
        let pressure_age_ms = anchors.last().map(|anchor| now.abs_diff(anchor.utc_ms));
        let state = match (pressure_age_ms, current) {
            (_, None) => None,
            (None, _) => {
                issues.insert(Issue::PressureAnchorMissing);
                None
            }
            (Some(age), _) if age > self.options.max_pressure_age_ms => {
                issues.insert(Issue::PressureStale);
                None
            }
            (Some(age), Some(frame)) => {
                if age > 0 {
                    issues.insert(Issue::HistoricalPressure);
                }
                if anchors.iter().any(|a| a.conflict) {
                    issues.insert(Issue::PressureConflict);
                }
                if anchors.iter().any(|a| a.suspect) {
                    issues.insert(Issue::PressureSuspect);
                }
                let (root, sigma) = match method {
                    EstimationMethod::Snapshot => (anchors[0].pressure, anchors[0].sigma),
                    EstimationMethod::Window { lookback_ms } => {
                        linear_window(&anchors, now, lookback_ms)
                    }
                };
                let sigma = sigma
                    + self.options.pressure_process_stddev_pa_per_minute * age as f64 / 60_000.0;
                let state = self.state(&frame, root, sigma);
                if let Some(s) = &state {
                    if s.pressures_pa_abs
                        .values()
                        .any(|p| p.nominal_95_half_width > self.options.max_pressure_half_width_pa)
                    {
                        issues.insert(Issue::WideInterval);
                    }
                } else {
                    issues.insert(Issue::InvalidHydraulicState);
                }
                state
            }
        };
        Ok(MeshEstimate {
            utc_ms: now,
            method,
            pressure_age_ms,
            state,
            issues: issues.into_iter().collect(),
            excluded_sensors,
            out_of_service: self.model.out_of_service.clone(),
        })
    }
}
