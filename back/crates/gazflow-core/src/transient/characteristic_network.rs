//! Opt-in linear isothermal acoustics on horizontal pipe networks.
//! Propagates both time limits of a front. There is no interpolation across
//! a discontinuity, empirical smoothing or rounding of pipe travel times.

use super::{BoundarySchedule, CompensatedSum as Sum};
use crate::{
    elements::pipe::cross_section,
    network::{Element, Network, SimulationConditions},
};
use std::collections::VecDeque;

/// Solve from uniform rest. The caller supplies both memory and time budgets.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub rest_pa: f64,
    pub speed_m_s: f64,
    pub tick_s: f64,
    /// Sum of travel times in ticks across all pipes.
    pub max_cells: usize,
    /// Number of ticks after t=0.
    pub max_steps: usize,
}

/// The value at a point in the temporal limit from either side.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub pressure_pa: f64,
    /// Positive along the pipe orientation.
    pub flow_kg_s: f64,
}

/// Borrowed output for one tick, including the initial state.
pub struct Sample<'a> {
    pub time_s: f64,
    pub linepack_kg: f64,
    /// Spatial inventory change minus the time integral of external injections.
    pub balance_error_kg: f64,
    rest: f64,
    pipes: &'a [Pipe],
}

impl Sample<'_> {
    /// Travel time in ticks. Indices follow the input network element order.
    pub fn cells(&self, pipe: usize) -> Option<usize> {
        self.pipes.get(pipe).map(|p| p.history.len() - 1)
    }

    /// Left and right time limits at a grid point, including both ends.
    /// The right limit is the value at the stated time.
    pub fn point(&self, pipe: usize, offset: usize) -> Option<[Point; 2]> {
        let p = self.pipes.get(pipe)?;
        let forward = p.history.get(offset)?[0];
        let reverse = p.history[p.history.len() - 1 - offset][1];
        Some(std::array::from_fn(|s| Point {
            pressure_pa: self.rest + (forward[s] + reverse[s]),
            flow_kg_s: p.y * (forward[s] - reverse[s]),
        }))
    }
}

type Limits = [f64; 2];

struct Pipe {
    ends: [usize; 2],
    y: f64,
    // At age k, outgoing pressure waves launched at the two ends k ticks ago.
    history: VecDeque<[Limits; 2]>,
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.
}

fn ticks(time: f64, dt: f64, limit: usize) -> Result<usize, String> {
    let n = time / dt;
    if !n.is_finite()
        || n < 0.
        || n.fract() != 0.
        || n >= (1_u64 << 53) as f64
        || n >= usize::MAX as f64
        || n as usize > limit
        || n * dt != time
    {
        return Err(format!("duration {time} s is off grid or exceeds budget"));
    }
    Ok(n as usize)
}

struct Node {
    y: Sum,
    incoming: [Sum; 2],
    pressure: bool,
    x: Limits,
}

impl Node {
    fn scatter(&mut self, drive: Limits, rates: &mut [Sum; 2]) {
        for side in 0..2 {
            let incident = self.incoming[side].value();
            let y = self.y.value();
            self.x[side] = if self.pressure {
                rates[side].add(y * drive[side] - incident);
                drive[side]
            } else {
                rates[side].add(drive[side]);
                (drive[side] + incident) / y
            };
        }
    }
}

impl Pipe {
    fn gather(&self, nodes: &mut [Node]) {
        // Prior age N-1 reaches the opposite port on this tick.
        let last = self.history[self.history.len() - 2];
        for (d, &node) in self.ends.iter().enumerate() {
            for side in 0..2 {
                nodes[node].incoming[side].add(2. * self.y * last[1 - d][side]);
            }
        }
    }

    fn advance(
        &mut self,
        nodes: &[Node],
        p0: f64,
        dt: f64,
        change: &mut Sum,
    ) -> Result<(), &'static str> {
        self.history.pop_back();
        let last = *self.history.back().unwrap();
        let departures = std::array::from_fn(|d| {
            std::array::from_fn(|s| nodes[self.ends[d]].x[s] - last[1 - d][s])
        });
        self.history.push_front(departures);
        let count = self.history.len() - 1;
        // When two fronts meet, the temporal limits can differ from
        // both spatial limits. Check coincident arrivals explicitly.
        for j in 1..count {
            let u = self.history[j][0];
            let v = self.history[count - j][1];
            for side in 0..2 {
                if !positive(p0 + (u[side] + v[side]))
                    || !(self.y * (u[side] - v[side])).is_finite()
                {
                    return Err("invalid wave intersection");
                }
            }
        }
        // At a jump, each cell sees the limits from its own interior.
        for j in 0..count {
            let l = self.history[j][0][0] + self.history[count - j][1][1];
            let r = self.history[j + 1][0][1] + self.history[count - j - 1][1][0];
            if !positive(p0 + l) || !positive(p0 + r) {
                return Err("invalid interior pressure");
            }
            change.add(0.5 * dt * self.y * (l + r));
        }

        Ok(())
    }
}

fn commands(
    net: &Network,
    c: &SimulationConditions,
    nodes: &[Node],
    rest: f64,
) -> Result<Vec<f64>, String> {
    net.validate_simulation(c).map_err(|e| e.to_string())?;
    if !c.closed_elements.is_empty()
        || !c.normal_volume_flow.is_empty()
        || !c.regulation.is_empty()
        || !c.stations.is_empty()
        || !c.bypass_directions.is_empty()
    {
        return Err("only pressure and mass-flow commands are supported".into());
    }
    net.nodes
        .iter()
        .zip(nodes)
        .map(|(node, state)| {
            let pressure = c.pressure_pa_abs.get(&node.id);
            let flow = c.mass_injection_kg_s.get(&node.id);
            if pressure.is_some() != state.pressure || (state.pressure && flow.is_some()) {
                return Err(format!("inconsistent pressure port {}", node.id));
            }
            Ok(match pressure {
                Some(p) => p.pascals() - rest,
                None => flow.map_or(0., |q| q.kg_per_second()),
            })
        })
        .collect()
}

impl Grid {
    /// Solve through the last hydraulic knot. Pressure port identities must
    /// be constant. Other nodes have signed mass injections (zero by default).
    /// Boundaries start at rest. The observer may receive a prefix on error.
    /// Gas properties and operating limits are not inferred from catalogue data.
    pub fn solve(
        &self,
        net: &Network,
        schedule: &BoundarySchedule,
        mut observe: impl FnMut(Sample<'_>),
    ) -> Result<(), String> {
        net.validate().map_err(|e| e.to_string())?;
        let (p0, c, dt) = (self.rest_pa, self.speed_m_s, self.tick_s);
        let dx = c * dt;
        if ![p0, c, dt, dx].into_iter().all(positive)
            || net.elements.is_empty()
            || !schedule.conditional_events().is_empty()
            || !schedule.injection_composition_knots().is_empty()
            || !schedule.injection_temperature_knots().is_empty()
        {
            return Err(
                "expected positive grid parameters, pipes and purely hydraulic commands".into(),
            );
        }
        let knots = schedule.knots();
        let initial = &knots[0].conditions;
        let mut nodes: Vec<_> = net
            .nodes
            .iter()
            .map(|n| Node {
                y: Sum::default(),
                incoming: Default::default(),
                pressure: initial.pressure_pa_abs.contains_key(&n.id),
                x: [0.; 2],
            })
            .collect();
        let mut times = Vec::new();
        for knot in knots {
            let time = knot.time_s;
            let tick = ticks(time, dt, self.max_steps)?;
            let left = schedule.interval_end(time).map_err(|e| e.to_string())?;
            for conditions in [&left, &knot.conditions] {
                let v = commands(net, conditions, &nodes, p0)?;
                if tick == 0 && v.iter().any(|&v| v != 0.) {
                    return Err("initial commands must match uniform rest".into());
                }
            }
            times.push(tick);
        }
        let ids = net.node_index();
        let mut budget = self.max_cells;
        let mut initial_mass = Sum::default();
        let mut pipes = Vec::new();
        for edge in &net.elements {
            let Element::Pipe {
                link,
                length_m,
                diameter_m,
                ..
            } = edge
            else {
                return Err("non-pipe element".into());
            };
            let ends = [ids[link.from.as_str()], ids[link.to.as_str()]];
            if net.nodes[ends[0]].elevation_m != net.nodes[ends[1]].elevation_m {
                return Err("a horizontal network is required".into());
            }
            let cells = ticks(length_m.metres(), dx, budget)?;
            let y = cross_section(diameter_m.metres()) / c;
            let mass = p0 * y * dt * cells as f64;
            if cells == 0 || !positive(y) || !positive(mass) {
                return Err("invalid travel time, admittance or mass".into());
            }
            budget -= cells;
            initial_mass.add(mass);
            for end in ends {
                nodes[end].y.add(y);
            }
            let mut history = VecDeque::new();
            history
                .try_reserve_exact(cells + 1)
                .map_err(|e| e.to_string())?;
            history.resize(cells + 1, [[0.; 2]; 2]);
            pipes.push(Pipe { ends, y, history });
        }
        if nodes.iter().any(|n| !positive(n.y.value())) || !positive(initial_mass.value()) {
            return Err("invalid total admittance or mass".into());
        }

        let mut prior_rate = 0.;
        let mut transfer = Sum::default();
        let mut segment = 0;
        let mut start = vec![0.; nodes.len()];
        let mut end = start.clone();
        let mut right = start.clone();
        for k in 0..=*times.last().unwrap() {
            let at_knot = k == times[segment];
            if at_knot {
                right = commands(net, &knots[segment].conditions, &nodes, p0)?;
            }
            for n in &mut nodes {
                n.incoming = Default::default();
            }
            for p in &pipes {
                p.gather(&mut nodes);
            }
            let mut rates = [Sum::default(); 2];
            for (i, n) in nodes.iter_mut().enumerate() {
                let drive = if at_knot {
                    [end[i], right[i]]
                } else {
                    let t = times[segment - 1];
                    let w = (k - t) as f64 / (times[segment] - t) as f64;
                    [start[i] + w * (end[i] - start[i]); 2]
                };
                n.scatter(drive, &mut rates);
            }
            if k > 0 {
                transfer.add(0.5 * dt * (prior_rate + rates[0].value()));
            }
            prior_rate = rates[1].value();
            let mut change = Sum::default();
            for p in &mut pipes {
                p.advance(&nodes, p0, dt, &mut change)
                    .map_err(|why| format!("{why} at tick {k}"))?;
            }
            let linepack = initial_mass.value() + change.value();
            let error = change.value() - transfer.value();
            if !positive(linepack)
                || !error.is_finite()
                || !prior_rate.is_finite()
                || nodes.iter().any(|n| n.x.iter().any(|&x| !positive(p0 + x)))
            {
                return Err(format!("invalid acoustic state at tick {k}"));
            }
            observe(Sample {
                time_s: k as f64 * dt,
                linepack_kg: linepack,
                balance_error_kg: error,
                rest: p0,
                pipes: &pipes,
            });
            if at_knot && segment + 1 < times.len() {
                start.clone_from(&right);
                segment += 1;
                let left = schedule
                    .interval_end(knots[segment].time_s)
                    .map_err(|e| e.to_string())?;
                end = commands(net, &left, &nodes, p0)?;
            }
        }
        Ok(())
    }
}
