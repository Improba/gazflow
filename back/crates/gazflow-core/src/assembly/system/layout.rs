//! Reuse of the structural part of a transient system between stages.
//!
//! Between two stages of one study the boundary values, the previous state and the step change,
//! while the cells, the unknowns, their labels, the sparse pattern and the scatter slots depend
//! only on the topology and on the shape of the station laws. The first stage builds them; the
//! next ones reuse them after checking that every input of that construction is unchanged.

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use crate::{
    assembly::structure::PassiveStructure,
    elements::{
        active::ActiveDevice, passive::PassiveElement, pipe::PipeCell, station::law::StationLaw,
    },
    linalg::CscPattern,
    network::Network,
    options::FrictionLaw,
};

use super::{
    Cell, CellSlots, Law, Point, PreparationError, System,
    station::{StationBlock, StationShape},
    transient::BoxLayout,
};

/// Structural layout kept by a stepper from one stage to the next.
#[derive(Default)]
pub(crate) struct LayoutCache(Option<Skeleton>);

/// Everything the construction of the layout reads, other than the numerical boundary values.
pub(super) struct Inputs<'s> {
    pub structure: &'s PassiveStructure,
    pub friction: FrictionLaw,
    pub convective: bool,
    pub quasi_steady_below_m: Option<f64>,
    pub max_cell_length_m: Option<f64>,
    pub pipe_cells: Option<&'s BTreeMap<String, usize>>,
    pub quality: bool,
}

pub(super) struct Key {
    groups: Vec<Vec<usize>>,
    node_group: Vec<usize>,
    retained: Vec<usize>,
    fixed_groups: Vec<usize>,
    stations: Vec<(usize, Option<String>, Vec<String>)>,
    friction: FrictionLaw,
    convective: bool,
    quasi_steady_below_m: Option<u64>,
    max_cell_length_m: Option<u64>,
    pipe_cells: Option<BTreeMap<String, usize>>,
    quality: bool,
}

fn bits(value: Option<f64>) -> Option<u64> {
    value.map(f64::to_bits)
}

fn unknown_ids(law: &StationLaw) -> impl Iterator<Item = &str> {
    law.unknowns().iter().map(|unknown| unknown.id.as_str())
}

impl Key {
    pub(super) fn new(inputs: &Inputs<'_>, stations: &BTreeMap<usize, StationLaw>) -> Self {
        let structure = inputs.structure;
        Self {
            groups: structure.groups.clone(),
            node_group: structure.node_group.clone(),
            retained: structure.retained.clone(),
            fixed_groups: structure.fixed_pressure_pa.keys().copied().collect(),
            stations: stations
                .iter()
                .map(|(&element, law)| {
                    (
                        element,
                        law.fuel_node_id().map(str::to_owned),
                        unknown_ids(law).map(str::to_owned).collect(),
                    )
                })
                .collect(),
            friction: inputs.friction,
            convective: inputs.convective,
            quasi_steady_below_m: bits(inputs.quasi_steady_below_m),
            max_cell_length_m: bits(inputs.max_cell_length_m),
            pipe_cells: inputs.pipe_cells.cloned(),
            quality: inputs.quality,
        }
    }

    fn matches(&self, inputs: &Inputs<'_>, stations: &BTreeMap<usize, StationLaw>) -> bool {
        let structure = inputs.structure;
        self.groups == structure.groups
            && self.node_group == structure.node_group
            && self.retained == structure.retained
            && self
                .fixed_groups
                .iter()
                .copied()
                .eq(structure.fixed_pressure_pa.keys().copied())
            && self.stations.len() == stations.len()
            && self
                .stations
                .iter()
                .zip(stations)
                .all(|((element, fuel, ids), (other, law))| {
                    element == other
                        && fuel.as_deref() == law.fuel_node_id()
                        && ids.iter().map(String::as_str).eq(unknown_ids(law))
                })
            && self.friction == inputs.friction
            && self.convective == inputs.convective
            && self.quasi_steady_below_m == bits(inputs.quasi_steady_below_m)
            && self.max_cell_length_m == bits(inputs.max_cell_length_m)
            && self.pipe_cells.as_ref() == inputs.pipe_cells
            && self.quality == inputs.quality
    }
}

enum SkeletonLaw {
    Pipe(PipeCell),
    Resistance(PassiveElement),
    Active,
    Station(StationShape),
}

struct SkeletonCell {
    element: usize,
    local_index: usize,
    from: usize,
    to: usize,
    slots: CellSlots,
    law: SkeletonLaw,
}

// Pipe and resistance laws contain only immutable network data. Keep the
// bound cells (including scatter slots) when no device needs rebinding.
// Mixed layouts must still reconstruct the active laws on every stage.
enum CachedCells {
    Fixed(Arc<Vec<Cell>>),
    Rebind(Vec<SkeletonCell>),
}

struct Skeleton {
    key: Key,
    group_count: usize,
    internal_points: Vec<Point>,
    cells: CachedCells,
    cell_ranges: Vec<(usize, Range<usize>)>,
    labels: Arc<Vec<String>>,
    unknowns: Arc<Vec<String>>,
    pressure_count: usize,
    transient: Option<Arc<BoxLayout>>,
    pattern: CscPattern,
    storage_slots: Vec<usize>,
}

/// The reusable part of a prepared system.
pub(super) struct Layout {
    pub points: Vec<Point>,
    pub cells: Arc<Vec<Cell>>,
    pub has_retained_active: bool,
    pub cell_ranges: Vec<(usize, Range<usize>)>,
    pub labels: Arc<Vec<String>>,
    pub unknowns: Arc<Vec<String>>,
    pub pressure_count: usize,
    pub transient: Option<Arc<BoxLayout>>,
    pub pattern: CscPattern,
    pub storage_slots: Vec<usize>,
}

impl LayoutCache {
    /// Rebuilds the layout of the previous stage when its inputs are unchanged.
    ///
    /// `points` holds the pressure groups of the current stage and receives the others. Active
    /// devices and station laws are always the current stage's own.
    pub(super) fn reuse(
        &self,
        inputs: &Inputs<'_>,
        network: &Network,
        flow_ref: f64,
        points: &mut Vec<Point>,
        stations: &mut BTreeMap<usize, StationLaw>,
        active: &mut BTreeMap<usize, ActiveDevice>,
    ) -> Option<Result<Layout, PreparationError>> {
        let skeleton = self.0.as_ref()?;
        if !skeleton.key.matches(inputs, stations) || points.len() != skeleton.group_count {
            return None;
        }
        points.extend(skeleton.internal_points.iter().cloned());
        let cells = match &skeleton.cells {
            CachedCells::Fixed(cells) => Arc::clone(cells),
            CachedCells::Rebind(templates) => {
                let mut cells = Vec::with_capacity(templates.len());
                for cell in templates {
                    let law = match &cell.law {
                        SkeletonLaw::Pipe(pipe) => Law::Pipe(*pipe),
                        SkeletonLaw::Resistance(resistance) => Law::Resistance(*resistance),
                        SkeletonLaw::Active => {
                            let law = active
                                .remove(&cell.element)
                                .expect("prepared active device");
                            if matches!(law, ActiveDevice::Cv { effective_cv, .. } if effective_cv > 0.0)
                                && !flow_ref.powi(2).is_finite()
                            {
                                return Some(Err(PreparationError::new(
                                    "invalid Cv flow reference scale",
                                    vec![network.elements[cell.element].link().id.clone()],
                                )));
                            }
                            Law::Active(law)
                        }
                        SkeletonLaw::Station(shape) => {
                            let law = stations.remove(&cell.element).expect("prepared station");
                            Law::Station(Box::new(StationBlock::from_shape(law, shape)))
                        }
                    };
                    cells.push(Cell {
                        element: cell.element,
                        local_index: cell.local_index,
                        from: cell.from,
                        to: cell.to,
                        law,
                        slots: cell.slots.clone(),
                    });
                }
                Arc::new(cells)
            }
        };
        Some(Ok(Layout {
            points: std::mem::take(points),
            cells,
            has_retained_active: matches!(skeleton.cells, CachedCells::Rebind(_)),
            cell_ranges: skeleton.cell_ranges.clone(),
            labels: Arc::clone(&skeleton.labels),
            unknowns: Arc::clone(&skeleton.unknowns),
            pressure_count: skeleton.pressure_count,
            transient: skeleton.transient.clone(),
            pattern: skeleton.pattern.clone(),
            storage_slots: skeleton.storage_slots.clone(),
        }))
    }

    /// Keeps the layout of a freshly prepared system for the next stage.
    pub(super) fn store(&mut self, key: Key, system: &System<'_>) {
        let Some(pattern) = &system.pattern else {
            return;
        };
        let group_count = key.groups.len();
        self.0 = Some(Skeleton {
            key,
            group_count,
            internal_points: system.points[group_count..].to_vec(),
            cells: if system.has_retained_active {
                CachedCells::Rebind(
                    system
                        .cells
                        .iter()
                        .map(|cell| SkeletonCell {
                            element: cell.element,
                            local_index: cell.local_index,
                            from: cell.from,
                            to: cell.to,
                            slots: cell.slots.clone(),
                            law: match &cell.law {
                                Law::Pipe(pipe) => SkeletonLaw::Pipe(*pipe),
                                Law::Resistance(resistance) => SkeletonLaw::Resistance(*resistance),
                                Law::Active(_) => SkeletonLaw::Active,
                                Law::Station(block) => SkeletonLaw::Station(block.shape()),
                            },
                        })
                        .collect(),
                )
            } else {
                CachedCells::Fixed(Arc::clone(&system.cells))
            },
            cell_ranges: system.cell_ranges.clone(),
            labels: Arc::clone(&system.labels),
            unknowns: Arc::clone(&system.unknowns),
            pressure_count: system.pressure_count,
            transient: system.transient.clone(),
            pattern: pattern.clone(),
            storage_slots: system.storage_slots.clone(),
        });
    }
}

/// Debug check that a reused layout is exactly the layout a fresh preparation would build.
#[cfg(debug_assertions)]
pub(super) fn assert_same_layout(reused: &System<'_>, fresh: &System<'_>) {
    assert_eq!(reused.labels, fresh.labels);
    assert_eq!(reused.unknowns, fresh.unknowns);
    assert_eq!(reused.pressure_count, fresh.pressure_count);
    assert_eq!(reused.has_retained_active, fresh.has_retained_active);
    assert_eq!(reused.cell_ranges, fresh.cell_ranges);
    assert_eq!(reused.storage_slots, fresh.storage_slots);
    assert_eq!(reused.transient, fresh.transient);
    assert_eq!(
        reused.pattern.as_ref().map(CscPattern::col_offsets),
        fresh.pattern.as_ref().map(CscPattern::col_offsets)
    );
    assert_eq!(
        reused.pattern.as_ref().map(CscPattern::row_indices),
        fresh.pattern.as_ref().map(CscPattern::row_indices)
    );
    assert_eq!(reused.points.len(), fresh.points.len());
    for (a, b) in reused.points.iter().zip(&fresh.points) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.column, b.column);
        assert_eq!(a.pressure_fixed.to_bits(), b.pressure_fixed.to_bits());
        assert_eq!(a.injection.to_bits(), b.injection.to_bits());
    }
    assert_eq!(reused.cells.len(), fresh.cells.len());
    for (a, b) in reused.cells.iter().zip(fresh.cells.iter()) {
        assert_eq!(
            (a.element, a.local_index, a.from, a.to),
            (b.element, b.local_index, b.from, b.to)
        );
        assert_eq!(a.slots, b.slots);
        match (&a.law, &b.law) {
            (Law::Pipe(x), Law::Pipe(y)) => assert_eq!(x, y),
            (Law::Resistance(x), Law::Resistance(y)) => assert_eq!(x, y),
            (Law::Active(_), Law::Active(_)) => {}
            (Law::Station(x), Law::Station(y)) => assert_eq!(x.shape(), y.shape()),
            _ => panic!("reused cell law differs from the fresh one"),
        }
    }
}
