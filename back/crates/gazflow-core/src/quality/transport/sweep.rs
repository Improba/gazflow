//! Indexed isothermal transport. Only the column updates are independent:
//! mixing and all signed exchanges stay in their original order.
use super::*;

/// Execution policy for a fixed-flow interval. Only direct isothermal
/// mixing without a delivery audit admits the indexed sweep.
#[derive(Clone, Debug, Default)]
pub enum TransportExecution {
    /// Historical ordered-map traversal.
    #[default]
    Reference,
    /// Indexed traversal on the caller's thread.
    Serial,
    /// Use two independent blocks in a caller-supplied pool. The caller
    /// allocates the CPU budget. Fewer than 512 columns, a pool other than
    /// two workers or a nested Rayon invocation selects the serial sweep.
    Parallel(std::sync::Arc<rayon::ThreadPool>),
}

impl TransportExecution {
    pub(super) fn configured(&self, count: usize) -> Self {
        match self {
            Self::Parallel(pool)
                if count < 512
                    || pool.current_num_threads() != 2
                    || rayon::current_thread_index().is_some() =>
            {
                Self::Serial
            }
            _ => self.clone(),
        }
    }
}

struct Column<'a> {
    pipe: &'a PipeFlux<'a>,
    material: &'a mut BatchColumn,
    reduction: Option<&'a ParcelReduction>,
}

impl Column<'_> {
    fn next_front(&self) -> f64 {
        self.material.next_front_s(self.pipe.out_of_pipe)
    }

    fn move_gas(
        &mut self,
        dt: f64,
        nodes: &[Composition],
        constituents: &Constituents,
    ) -> Result<bool, String> {
        let pipe = self.pipe;
        let mut changed = self
            .material
            .withdraw_ports(pipe.out_of_pipe.map(|q| q * dt))?;
        for (port, end) in [End::Left, End::Right].into_iter().enumerate() {
            let mass = pipe.into_pipe[port] * dt;
            if mass != 0.0 {
                changed |= self.material.feed_isothermal(
                    end,
                    mass,
                    &nodes[pipe.nodes[port]],
                    MERGE_MOLE_FRACTION_TOLERANCE,
                    self.reduction,
                    constituents,
                )?;
            }
        }
        if self.material.at(End::Left).is_none() {
            return Err("transport would empty the pipe".into());
        }
        Ok(changed)
    }
}

struct Block<'a, 'b> {
    columns: &'b mut [Column<'a>],
    changed: Vec<usize>,
}

impl<'a, 'b> Block<'a, 'b> {
    fn new(columns: &'b mut [Column<'a>]) -> Self {
        Self {
            changed: Vec::new(),
            columns,
        }
    }

    fn advance(
        &mut self,
        dt: f64,
        nodes: &[Composition],
        constituents: &Constituents,
    ) -> Result<f64, String> {
        self.changed.clear();
        let mut next = f64::INFINITY;
        for (i, column) in self.columns.iter_mut().enumerate() {
            if column
                .move_gas(dt, nodes, constituents)
                .map_err(|why| format!("{}: {why}", column.pipe.id))?
            {
                self.changed.push(i);
            }
            next = next.min(column.next_front());
        }
        Ok(next)
    }

    fn invalidate(&self, cache: &mut forward::Forward) {
        for &i in &self.changed {
            cache.invalidate(self.columns[i].pipe);
        }
    }
}

pub(super) struct Sweep<'a> {
    pub(super) plan: &'a FluxPlan<'a>,
    pub(super) cache: &'a mut forward::Forward,
    pub(super) nodes: &'a mut [Composition],
    pub(super) balance: &'a mut TransportBalance,
    pub(super) defect: &'a mut HydraulicDefect,
}

impl Sweep<'_> {
    fn mix(&mut self, left: &Block<'_, '_>, right: &Block<'_, '_>) -> Result<(), String> {
        let split = left.columns.len();
        let column = |i: usize| {
            if i < split {
                &*left.columns[i].material
            } else {
                &*right.columns[i - split].material
            }
        };
        self.cache
            .update_columns::<true>(self.plan, column, self.nodes)
    }

    pub(super) fn run<'p>(
        &mut self,
        columns: &mut BTreeMap<String, BatchColumn>,
        reduction: impl Fn(usize) -> Option<&'p ParcelReduction>,
        duration: f64,
        execution: TransportExecution,
    ) -> Result<(), String> {
        let parallel = matches!(execution, TransportExecution::Parallel(_));
        #[cfg(feature = "d14-timings")]
        let _scope = crate::timings::scope(if parallel {
            "transport_two_blocks"
        } else {
            "transport_serial"
        });
        let mut indexed: Vec<_> = self
            .plan
            .pipes
            .iter()
            .zip(columns.values_mut())
            .enumerate()
            .map(|(i, (pipe, material))| Column {
                pipe,
                material,
                reduction: reduction(i),
            })
            .collect();
        let mut next = indexed
            .iter()
            .map(Column::next_front)
            .fold(f64::INFINITY, f64::min);
        let split = if parallel {
            indexed.len() / 2
        } else {
            indexed.len()
        };
        let (left, right) = indexed.split_at_mut(split);
        let mut left = Block::new(left);
        let mut right = Block::new(right);
        let mut run = || {
            integrate(duration, |remaining| {
                let dt = front_interval(next.min(remaining))?;
                self.mix(&left, &right)?;
                let concentration = |i: usize| self.cache.actual[i];
                self.plan.exchange(concentration, dt, self.balance);
                self.plan
                    .measure_hydraulic_defect(concentration, dt, self.defect);
                let basis = &self.plan.constituents;
                next = if parallel {
                    let (a, b) = rayon::join(
                        || left.advance(dt, self.nodes, basis),
                        || right.advance(dt, self.nodes, basis),
                    );
                    // Preserve the first refusal in pipe identifier order.
                    a?.min(b?)
                } else {
                    left.advance(dt, self.nodes, basis)?
                };
                left.invalidate(self.cache);
                right.invalidate(self.cache);
                Ok(dt)
            })?;
            self.mix(&left, &right)
        };
        // Enter the pool once per interval, not once per short-lived parcel.
        if let TransportExecution::Parallel(pool) = execution {
            pool.install(run)
        } else {
            run()
        }
    }
}
