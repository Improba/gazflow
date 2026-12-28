//! Forward substitution at fixed flows. A storage-free DAG transports
//! concentrations along its edges. A pipe breaks the dependence until its
//! next outlet change. All cached quantities die with the hydraulic plan.
use super::*;

struct Inlet {
    pipe: usize,
    end: End,
    rate: f64,
}

pub(super) struct Forward {
    order: Vec<usize>,
    feeds: Vec<Vec<Inlet>>,
    upstream: Vec<Vec<(usize, f64)>>,
    children: Vec<Vec<usize>>,
    dirty: Vec<bool>,
    solved: Vec<Moles>,
    pub(super) actual: Vec<Moles>,
}

impl Forward {
    pub(super) fn new(plan: &FluxPlan<'_>, nodes: &[Composition]) -> Option<Self> {
        // The global mixer returns the original recipe verbatim for a
        // homogeneous system. Require permanent evidence of heterogeneity.
        let mut recipes = plan.injection.iter().flatten();
        let first = recipes.next()?;
        if !recipes.any(|recipe| recipe != first)
            || plan.external.iter().any(|q| *q > 0.0 && q.is_subnormal())
        {
            return None;
        }
        let n = nodes.len();
        let mut feeds: Vec<Vec<Inlet>> = (0..n).map(|_| Vec::new()).collect();
        for (i, pipe) in plan.pipes.iter().enumerate() {
            for (p, end) in [End::Left, End::Right].into_iter().enumerate() {
                let rate = pipe.out_of_pipe[p];
                // FixedMixing tests positivity after the multiplication by
                // concentration. An underflow can remove that anchor.
                if rate.is_subnormal() {
                    return None;
                }
                if rate > 0.0 {
                    feeds[pipe.nodes[p]].push(Inlet { pipe: i, end, rate });
                }
            }
        }
        let mut upstream = vec![vec![]; n];
        let mut children = vec![vec![]; n];
        for edge in &plan.direct {
            children[edge.from].push(edge.to);
            upstream[edge.to].push((edge.from, edge.received));
        }
        let mut pending: Vec<_> = upstream.iter().map(Vec::len).collect();
        let mut order = Vec::with_capacity(n);
        for (i, &count) in pending.iter().enumerate() {
            if count == 0 {
                order.push(i);
            }
        }
        let mut index = 0;
        while index < order.len() {
            for &child in &children[order[index]] {
                pending[child] -= 1;
                if pending[child] == 0 {
                    order.push(child);
                }
            }
            index += 1;
        }
        if order.len() != n {
            return None;
        }
        // A residual flow below the hydraulic tolerance can depart from
        // a node with no inlet. Match FixedMixing's idle identity row and
        // check its actual constituent balance independently, even here.
        let actual: Vec<_> = nodes
            .iter()
            .map(|recipe| plan.constituents.concentrations_mol_kg(recipe))
            .collect();
        let mut solved = vec![[0.0; COMPONENT_COUNT]; n];
        let mut reached = vec![false; n];
        for &i in &order {
            reached[i] = plan.injection[i].is_some()
                || !feeds[i].is_empty()
                || upstream[i].iter().any(|&(from, _)| reached[from]);
            if !reached[i] {
                if plan.incoming[i].max(plan.outgoing[i]) > plan.negligible_kg_s {
                    return None;
                }
                solved[i] = nodes[i].molar_concentrations_mol_kg();
                let mut known = [0.0; COMPONENT_COUNT];
                for &(from, rate) in &upstream[i] {
                    add_scaled(&mut known, actual[from], rate);
                }
                plan.check_mixture(i, known, actual[i]).ok()?;
            }
        }
        order.retain(|&i| reached[i]);
        Some(Self {
            order,
            feeds,
            upstream,
            children,
            dirty: vec![true; n],
            solved,
            actual,
        })
    }

    pub(super) fn invalidate(&mut self, pipe: &PipeFlux<'_>) {
        for (port, rate) in pipe.out_of_pipe.iter().enumerate() {
            if *rate > 0.0 {
                self.dirty[pipe.nodes[port]] = true;
            }
        }
    }

    pub(super) fn update(
        &mut self,
        plan: &FluxPlan<'_>,
        columns: &BTreeMap<String, BatchColumn>,
        nodes: &mut [Composition],
    ) -> Result<(), String> {
        let pipes: Vec<_> = columns.values().collect();
        self.update_columns::<false>(plan, |i| pipes[i], nodes)
    }

    pub(super) fn update_columns<'a, const INDEXED: bool>(
        &mut self,
        plan: &FluxPlan<'_>,
        column: impl Fn(usize) -> &'a BatchColumn,
        nodes: &mut [Composition],
    ) -> Result<(), String> {
        for &i in &self.order {
            if !self.dirty[i] {
                continue;
            }
            self.dirty[i] = false;
            // A single inlet transports its own fractions, with no division
            // by the flow and no repeated normalization of an unchanged gas.
            let single = match (
                plan.injection[i],
                self.feeds[i].as_slice(),
                self.upstream[i].as_slice(),
            ) {
                (Some(gas), [], []) => Some(gas),
                (None, [inlet], []) => column(inlet.pipe).at(inlet.end).map(|p| p.composition),
                (None, [], [(from, _)]) if plan.incoming[*from] > 0.0 => Some(nodes[*from]),
                _ => None,
            };
            if let Some(gas) = single {
                let c = if INDEXED && let [(from, _)] = self.upstream[i].as_slice() {
                    // The single direct predecessor has already converted
                    // these exact fractions in the same constituent basis.
                    self.actual[*from]
                } else {
                    plan.constituents.concentrations_mol_kg(&gas)
                };
                // On a single inlet, both sides of the balance are the same
                // product, component by component. A finite product has zero
                // residual. Preserve the full diagnostic on overflow.
                let rate = plan.incoming[i];
                if !INDEXED || !c.iter().all(|&value| (value * rate).is_finite()) {
                    plan.check_mixture(i, c.map(|value| value * rate), c)?;
                }
                nodes[i] = gas;
                self.actual[i] = c;
                if !INDEXED || !self.children[i].is_empty() {
                    self.solved[i] = c;
                }
                for &child in &self.children[i] {
                    self.dirty[child] = true;
                }
                continue;
            }
            let mut known = [0.0; COMPONENT_COUNT];
            if let Some(recipe) = plan.injection[i] {
                add_scaled(
                    &mut known,
                    plan.constituents.concentrations_mol_kg(&recipe),
                    plan.external[i],
                );
            }
            for inlet in &self.feeds[i] {
                let parcel = column(inlet.pipe).at(inlet.end).ok_or_else(|| {
                    format!("{}: no material at outflow port", plan.pipes[inlet.pipe].id)
                })?;
                add_scaled(
                    &mut known,
                    plan.constituents.concentrations_mol_kg(&parcel.composition),
                    inlet.rate,
                );
            }
            let mut values = known.map(|value| value / plan.incoming[i]);
            for &(from, rate) in &self.upstream[i] {
                // Solve using raw concentrations. Independently audit the
                // actual mixture after conversion back to mole fractions.
                add_scaled(&mut values, self.solved[from], rate / plan.incoming[i]);
                add_scaled(&mut known, self.actual[from], rate);
            }
            let composition = Composition::from_molar_concentrations(values).map_err(|why| {
                format!("{}: invalid nodal molar mixture: {why}", plan.node_ids[i])
            })?;
            if !INDEXED || !self.children[i].is_empty() {
                self.solved[i] = values;
            }
            self.actual[i] = plan.constituents.concentrations_mol_kg(&composition);
            plan.check_mixture(i, known, self.actual[i])?;
            nodes[i] = composition;
            for &child in &self.children[i] {
                self.dirty[child] = true;
            }
        }
        Ok(())
    }
}
