//! Counted mode changes of the transient step control.
//!
//! Each device is reduced to the set `S` of its active constraints, read on a resolved state
//! (`docs/science/model/10-organes-pilotes.md`, section 4.1). Two states differ in mode only
//! when neither set contains the other, or when a station changes class. Sliding along a
//! boundary (`{a}` to `{a, b}` to `{b}`) is therefore not a change; jumping from `{a}` to
//! `{b}` within one step is. The boundary acts as a hysteresis band of the width of the
//! reading tolerance.

use crate::elements::{
    active::ActiveMode,
    check_valve::CheckValveMode,
    regulator::{FlowLimit, PressureBranch, RegulatorMode},
    station::law::{StationEquation, StationMode},
};

use super::study::ModeSnapshot;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Constraint {
    Branch(PressureBranch),
    Cap(FlowLimit),
    Closed,
    Equality,
    NoFlow,
    Equation(StationEquation),
    /// A mode without decomposition: any change of it counts.
    Whole(ActiveMode),
}

fn branch(set: &mut Vec<Constraint>, value: PressureBranch) {
    if value == PressureBranch::Coincident {
        set.push(Constraint::Branch(PressureBranch::Regulating));
        set.push(Constraint::Branch(PressureBranch::WideOpen));
    } else {
        set.push(Constraint::Branch(value));
    }
}

fn cap(set: &mut Vec<Constraint>, value: FlowLimit) {
    if value == FlowLimit::Coincident {
        set.push(Constraint::Cap(FlowLimit::Maximum));
        set.push(Constraint::Cap(FlowLimit::Setpoint));
    } else {
        set.push(Constraint::Cap(value));
    }
}

fn element_set(mode: ActiveMode) -> Vec<Constraint> {
    let mut set = Vec::new();
    match mode {
        ActiveMode::Regulator(RegulatorMode::AutomaticClosed) => set.push(Constraint::Closed),
        ActiveMode::Regulator(RegulatorMode::ClosingBoundary(b)) => {
            set.push(Constraint::Closed);
            branch(&mut set, b);
        }
        ActiveMode::Regulator(RegulatorMode::Pressure(b)) => branch(&mut set, b),
        ActiveMode::Regulator(RegulatorMode::FlowAtLimit(l)) => cap(&mut set, l),
        ActiveMode::Regulator(RegulatorMode::FlowPressureBoundary(l, b)) => {
            cap(&mut set, l);
            branch(&mut set, b);
        }
        ActiveMode::CheckValve(CheckValveMode::Passing) => set.push(Constraint::Equality),
        ActiveMode::CheckValve(CheckValveMode::Blocked) => set.push(Constraint::NoFlow),
        ActiveMode::CheckValve(CheckValveMode::Coincident) => {
            set.push(Constraint::Equality);
            set.push(Constraint::NoFlow);
        }
        other => set.push(Constraint::Whole(other)),
    }
    set
}

fn contains_all(outer: &[Constraint], inner: &[Constraint]) -> bool {
    inner.iter().all(|c| outer.contains(c))
}

/// True when neither set contains the other.
fn sets_differ(before: &[Constraint], after: &[Constraint]) -> bool {
    !contains_all(before, after) && !contains_all(after, before)
}

/// Station classes: running, recycling, stopped, bypass; an operation outside the envelope is
/// kept apart, so that entering or leaving it still counts. A bypass outside its envelope stays
/// a bypass: its only margins are the link flow bounds, which enter no residual, so the law and
/// its Jacobian are those of the bypass on both sides of the bound (`10-organes-pilotes.md`,
/// section 4.1). Counting the verdict would refuse steps over the sign of a flow that no shorter
/// step can resolve.
fn station_class(mode: StationMode, equation: StationEquation) -> u8 {
    match mode {
        StationMode::Compression => 0,
        StationMode::Recycling => 1,
        StationMode::Stopped => 2,
        StationMode::Bypass | StationMode::BypassClosed | StationMode::BypassCoincident => 3,
        StationMode::OutsideEnvelope
            if matches!(
                equation,
                StationEquation::BypassPressure | StationEquation::BypassClosed
            ) =>
        {
            3
        }
        StationMode::OutsideEnvelope => 4,
    }
}

fn station_set(equation: StationEquation, limits: Option<&Vec<StationEquation>>) -> Vec<Constraint> {
    let mut set = vec![Constraint::Equation(equation)];
    set.extend(limits.into_iter().flatten().map(|e| Constraint::Equation(*e)));
    set
}

/// Whether the step from `before` to `after` crosses a mode boundary that must be resolved by a
/// shorter step. A change absent from `before` or `after` (different device sets) counts.
pub fn counted_change(before: &ModeSnapshot, after: &ModeSnapshot) -> bool {
    if before.elements.len() != after.elements.len()
        || before.stations.len() != after.stations.len()
    {
        return true;
    }
    for (id, old) in &before.elements {
        match after.elements.get(id) {
            Some(new) if !sets_differ(&element_set(*old), &element_set(*new)) => {}
            _ => return true,
        }
    }
    for (id, (old_mode, old_equation)) in &before.stations {
        let Some((new_mode, new_equation)) = after.stations.get(id) else {
            return true;
        };
        if station_class(*old_mode, *old_equation) != station_class(*new_mode, *new_equation) {
            return true;
        }
        let old = station_set(*old_equation, before.station_limits.get(id));
        let new = station_set(*new_equation, after.station_limits.get(id));
        if sets_differ(&old, &new) {
            return true;
        }
    }
    false
}

/// `counted_change` on optional snapshots: a snapshot present on one side only counts.
pub(crate) fn counted_change_between(
    before: Option<&ModeSnapshot>,
    after: Option<&ModeSnapshot>,
) -> bool {
    match (before, after) {
        (None, None) => false,
        (Some(before), Some(after)) => counted_change(before, after),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn regulator(mode: RegulatorMode) -> ModeSnapshot {
        ModeSnapshot {
            elements: BTreeMap::from([("r".into(), ActiveMode::Regulator(mode))]),
            ..Default::default()
        }
    }

    fn station(
        mode: StationMode,
        equation: StationEquation,
        limits: &[StationEquation],
    ) -> ModeSnapshot {
        ModeSnapshot {
            stations: BTreeMap::from([("s".into(), (mode, equation))]),
            station_limits: BTreeMap::from([("s".into(), limits.to_vec())]),
            ..Default::default()
        }
    }

    #[test]
    fn a_regulator_sliding_through_the_boundary_is_not_counted() {
        use FlowLimit::Setpoint;
        use PressureBranch::Regulating;
        let flow = regulator(RegulatorMode::FlowAtLimit(Setpoint));
        let boundary = regulator(RegulatorMode::FlowPressureBoundary(Setpoint, Regulating));
        let pressure = regulator(RegulatorMode::Pressure(Regulating));
        for (a, b) in [(&flow, &boundary), (&boundary, &pressure)] {
            assert!(!counted_change(a, b));
            assert!(!counted_change(b, a));
        }
        // The same slide in one step is a jump.
        assert!(counted_change(&flow, &pressure));
        assert!(counted_change(&pressure, &flow));
        assert!(!counted_change(&flow, &flow));
    }

    #[test]
    fn closing_boundaries_and_coincident_branches_follow_the_table() {
        use PressureBranch::{Coincident, Regulating, WideOpen};
        let closed = regulator(RegulatorMode::AutomaticClosed);
        let closing = regulator(RegulatorMode::ClosingBoundary(Regulating));
        let regulating = regulator(RegulatorMode::Pressure(Regulating));
        assert!(!counted_change(&closed, &closing));
        assert!(!counted_change(&closing, &regulating));
        assert!(counted_change(&closed, &regulating));
        let coincident = regulator(RegulatorMode::Pressure(Coincident));
        let wide = regulator(RegulatorMode::Pressure(WideOpen));
        assert!(!counted_change(&coincident, &regulating));
        assert!(!counted_change(&wide, &coincident));
        assert!(counted_change(&wide, &regulating));
        // Modes without decomposition count on any change.
        let forced = regulator(RegulatorMode::ForcedClosed);
        assert!(counted_change(&forced, &closed));
        assert!(!counted_change(&forced, &forced));
    }

    #[test]
    fn check_valve_boundaries_slide_and_jumps_count() {
        let valve = |mode| ModeSnapshot {
            elements: BTreeMap::from([("v".into(), ActiveMode::CheckValve(mode))]),
            ..Default::default()
        };
        let passing = valve(CheckValveMode::Passing);
        let blocked = valve(CheckValveMode::Blocked);
        let coincident = valve(CheckValveMode::Coincident);
        assert!(!counted_change(&passing, &coincident));
        assert!(!counted_change(&coincident, &blocked));
        assert!(counted_change(&passing, &blocked));
        assert!(counted_change(&passing, &valve(CheckValveMode::OutOfLaw)));
    }

    #[test]
    fn station_limits_slide_and_class_changes_count() {
        use StationEquation::{MaximumOutletPressure as Max, Setpoint};
        use StationMode::{Compression, Recycling};
        let setpoint = station(Compression, Setpoint, &[]);
        let boundary = station(Compression, Setpoint, &[Max]);
        let limited = station(Compression, Max, &[]);
        assert!(!counted_change(&setpoint, &boundary));
        assert!(!counted_change(&boundary, &limited));
        assert!(counted_change(&setpoint, &limited));
        // Same equations, other class.
        assert!(counted_change(&setpoint, &station(Recycling, Setpoint, &[])));
        // A restart file without `station_limits` reads as empty sets.
        let old = ModeSnapshot {
            station_limits: BTreeMap::new(),
            ..setpoint.clone()
        };
        assert!(!counted_change(&old, &boundary));
    }

    #[test]
    fn a_bypass_crossing_its_link_flow_bound_keeps_its_class() {
        use StationEquation::{BypassClosed, BypassPressure, MinimumInletFlow, Setpoint};
        use StationMode::{Bypass, BypassClosed as Closed, Compression, OutsideEnvelope};
        let inside = station(Bypass, BypassPressure, &[]);
        let boundary = station(Bypass, BypassPressure, &[MinimumInletFlow]);
        let outside = station(OutsideEnvelope, BypassPressure, &[]);
        for (a, b) in [(&inside, &outside), (&boundary, &outside), (&inside, &boundary)] {
            assert!(!counted_change(a, b));
            assert!(!counted_change(b, a));
        }
        let closed = station(Closed, BypassClosed, &[]);
        assert!(!counted_change(
            &closed,
            &station(OutsideEnvelope, BypassClosed, &[])
        ));
        // Leaving the envelope of a running station still counts, and so does a bypass that
        // starts compressing outside its envelope.
        let running = station(Compression, Setpoint, &[]);
        assert!(counted_change(
            &running,
            &station(OutsideEnvelope, Setpoint, &[])
        ));
        assert!(counted_change(
            &outside,
            &station(OutsideEnvelope, Setpoint, &[])
        ));
    }

    #[test]
    fn different_device_sets_count() {
        let one = regulator(RegulatorMode::Pressure(PressureBranch::Regulating));
        assert!(counted_change(&one, &ModeSnapshot::default()));
        assert!(counted_change_between(Some(&one), None));
        assert!(!counted_change_between(None, None));
    }
}
