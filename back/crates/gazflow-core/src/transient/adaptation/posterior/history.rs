//! Two views of the same accepted endpoints. Compact runs collect the
//! comparison fields directly in the solver callback, before sample eviction.

use std::{collections::BTreeSet, rc::Rc};

use crate::{
    network::{Element, Network},
    options::Integrator,
    transient::{ModeSnapshot, TimedSample, TransientState},
};

use super::Replay;

type Modes = (Option<ModeSnapshot>, BTreeSet<String>);
type ModesRef<'a> = (&'a Option<ModeSnapshot>, &'a BTreeSet<String>);

pub(super) fn modes(state: &TransientState) -> ModesRef<'_> {
    (&state.modes, &state.logic_stopped_stations)
}

/// Network order, with the pipe outlet immediately after its inlet.
/// Stop at the first missing value to preserve the order of failure checks.
fn values<'a>(network: &'a Network, state: &'a TransientState) -> impl Iterator<Item = f64> + 'a {
    let pressures = network
        .nodes
        .iter()
        .map(|n| state.pressure_pa_abs.get(&n.id));
    let flows = network.elements.iter().flat_map(|e| {
        let id = &e.link().id;
        let inlet = state.element_inlet_flow_kg_s.get(id);
        let outlet = matches!(e, Element::Pipe { .. })
            .then(|| state.pipes.get(id)?.last().map(|p| &p.mass_flow_kg_s));
        std::iter::once(inlet).chain(outlet)
    });
    pressures.chain(flows).map_while(|v| v.copied()).fuse()
}

pub(super) struct Frame {
    time_s: f64,
    integrator: Integrator,
    changed: bool,
    modes: Rc<Modes>,
    linepack_kg: f64,
    values: Box<[f64]>,
}

impl Frame {
    pub(super) fn record(network: &Network, sample: &TimedSample, history: &mut Vec<Self>) {
        let s = &sample.values.state;
        let current = modes(s);
        let shared = history
            .last()
            .map(|p| &p.modes)
            .filter(|m| (&m.0, &m.1) == current)
            .cloned()
            .unwrap_or_else(|| Rc::new((current.0.clone(), current.1.clone())));
        history.push(Self {
            time_s: sample.time_s,
            integrator: sample.integrator,
            changed: sample.values.active_mode_changed,
            modes: shared,
            linepack_kg: sample.values.linepack_kg,
            values: values(network, s).collect(),
        });
    }
}

pub(super) struct Attempt {
    pub replay: Replay,
    pub frames: Option<Vec<Frame>>,
}

pub(super) struct Point<'a> {
    pub time_s: f64,
    pub integrator: Integrator,
    pub changed: bool,
    pub modes: ModesRef<'a>,
    pub linepack_kg: f64,
    pub readings: Readings<'a>,
}

#[derive(Clone, Copy)]
pub(super) enum Readings<'a> {
    State(&'a TransientState),
    Packed(&'a [f64]),
}

impl<'a> Readings<'a> {
    pub fn iter(self, network: &'a Network) -> impl Iterator<Item = f64> + 'a {
        let (state, packed) = match self {
            Self::State(s) => (Some(s), &[][..]),
            Self::Packed(v) => (None, v),
        };
        state
            .into_iter()
            .flat_map(|s| values(network, s))
            .chain(packed.iter().copied())
    }
}

impl Attempt {
    pub fn samples(&self) -> impl ExactSizeIterator<Item = Point<'_>> + DoubleEndedIterator {
        let samples = &self.replay.series.samples;
        (0..self.frames.as_ref().map_or(samples.len(), Vec::len)).map(|i| {
            if let Some(frames) = &self.frames {
                let f = &frames[i];
                Point {
                    time_s: f.time_s,
                    integrator: f.integrator,
                    changed: f.changed,
                    modes: (&f.modes.0, &f.modes.1),
                    linepack_kg: f.linepack_kg,
                    readings: Readings::Packed(&f.values),
                }
            } else {
                let s = &samples[i];
                Point {
                    time_s: s.time_s,
                    integrator: s.integrator,
                    changed: s.values.active_mode_changed,
                    modes: modes(&s.values.state),
                    linepack_kg: s.values.linepack_kg,
                    readings: Readings::State(&s.values.state),
                }
            }
        })
    }
}
