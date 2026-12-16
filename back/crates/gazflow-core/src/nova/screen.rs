//! A necessary mass-flow condition for a fixed discrete configuration.

use super::{
    circulation::{self, Arc, Circulation, Cut},
    components,
    verify::{FuelAllowance, Nomination},
};
use crate::{
    network::{
        Bounds, DriveKind, Element, Network, RegulationControl, SimulationConditions,
        StationBypassCharacteristic, StationBypassDirection, StationControl,
    },
    units::MassFlow,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Flow {
    positive: Option<usize>,
    negative: Option<usize>,
}

fn interval(bounds: Bounds<MassFlow>, tolerance: f64) -> (f64, f64) {
    (
        bounds
            .min
            .map_or(f64::NEG_INFINITY, |m| m.kg_per_second() - tolerance),
        bounds
            .max
            .map_or(f64::INFINITY, |m| m.kg_per_second() + tolerance),
    )
}

/// Arcs of the flow problem and, for each, the link or node whose bound it carries.
#[derive(Default)]
struct Arcs {
    arcs: Vec<Arc>,
    owners: Vec<Owner>,
}

#[derive(Clone)]
pub(super) enum Owner {
    Link(String),
    Boundary(String),
    Fuel,
}

impl Arcs {
    fn signed(&mut self, owner: Owner, from: usize, to: usize, lower: f64, upper: f64) -> Flow {
        signed_arcs(&mut self.arcs, &mut self.owners, &owner, from, to, lower, upper)
    }
}

fn signed_arcs(
    arcs: &mut Vec<Arc>,
    owners: &mut Vec<Owner>,
    owner: &Owner,
    from: usize,
    to: usize,
    lower: f64,
    upper: f64,
) -> Flow {
    let mut add = |from, to, lower, upper| {
        let index = arcs.len();
        arcs.push(Arc {
            from,
            to,
            lower,
            upper,
        });
        owners.push(owner.clone());
        index
    };
    Flow {
        positive: (upper > 0.0).then(|| add(from, to, lower.max(0.0), upper)),
        negative: (lower < 0.0).then(|| add(to, from, (-upper).max(0.0), -lower)),
    }
}

/// Which side of the cut an arc is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// The arc enters the zone: its lower bound is a requirement.
    Required,
    /// The arc leaves the zone: its upper bound is a capacity.
    Capacity,
}

/// An arc of the violated cut with the bound the filter used (kg/s, tolerance included).
pub(super) struct CutArc {
    pub owner: Owner,
    /// Signed direction of the arc relative to the element or node orientation.
    pub from: usize,
    pub to: usize,
    pub side: Side,
    pub bound: f64,
}

pub(super) struct Rejection {
    pub reason: String,
    pub arcs: Vec<CutArc>,
}

pub(super) enum Screen {
    Flow(BTreeMap<String, f64>),
    Rejected(Rejection),
}

pub(super) fn is_closed(commands: &SimulationConditions, id: &str) -> bool {
    commands.closed_elements.contains(id)
        || matches!(
            commands.regulation.get(id),
            Some(RegulationControl::ForcedClosed | RegulationControl::EffectiveCv { cv: 0.0 })
        )
        || matches!(commands.stations.get(id), Some(StationControl::Stopped))
}

/// Relax pressure, equipment equations and fuel demand. Keep only signed mass bounds and
/// directions imposed structurally by this particular choice of discrete controls.
/// A malformed input still goes through the normal study validation.
pub(super) fn check(
    network: &Network,
    nomination: &Nomination,
    commands: &SimulationConditions,
    fuel: FuelAllowance,
    tolerance: f64,
) -> Option<Screen> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return None;
    }
    let nodes = network.node_index();
    let outside = network.nodes.len();
    let mut arcs = Arcs::default();
    let mut edges = BTreeMap::new();
    let mut fuel_nodes = Vec::new();
    for element in &network.elements {
        let link = element.link();
        let from = *nodes.get(link.from.as_str())?;
        let to = *nodes.get(link.to.as_str())?;
        let id = &link.id;
        if is_closed(commands, id) {
            edges.insert(id, Flow::default());
            continue;
        }
        let (mut lower, mut upper) = interval(link.mass_flow_bounds_kg_s, tolerance);
        match element {
            Element::CheckValve { .. } => lower = lower.max(-tolerance),
            Element::Regulator { .. } => match commands.regulation.get(id) {
                Some(RegulationControl::ForcedBypass) => {}
                Some(RegulationControl::DirectedBypass {
                    direction: StationBypassDirection::Backward,
                }) => upper = upper.min(tolerance),
                _ => lower = lower.max(-tolerance),
            },
            Element::CompressorStation {
                equipment,
                fuel_gas_node,
                limits,
                ..
            } => {
                match commands.stations.get(id)? {
                    StationControl::Simplified(_) => return None,
                    StationControl::InService(_) => {
                        let potentially_burns_fuel = equipment.as_ref().is_none_or(|equipment| {
                            equipment
                                .drives
                                .iter()
                                .any(|d| d.kind != DriveKind::ElectricMotor)
                        });
                        if potentially_burns_fuel {
                            let fuel_node = fuel_gas_node.as_deref().unwrap_or(&link.from);
                            fuel_nodes.push(*nodes.get(fuel_node)?);
                            // The link flow is the net transported flow, which omits the fuel
                            // drawn at the inlet: a positive lower bound of the link does not
                            // bound what the screen sees at the inlet. The assignment is not
                            // dead, the sign condition below restores only the direction.
                            if fuel_node == link.from {
                                lower = f64::NEG_INFINITY;
                            }
                        }
                        // A GasLib station whose target falls below the suction pressure (known
                        // only with the pressures) passes the gas through its open internal
                        // bypass, in either direction, as the replay law does. The flow stays
                        // nonnegative only when compressing or when the bypass is forward.
                        let open_bypass = limits.internal_bypass_required == Some(true)
                            && equipment.as_ref().is_some_and(|equipment| {
                                equipment.bypass_characteristic
                                    == StationBypassCharacteristic::GasLibOpenValve
                            });
                        if !open_bypass
                            || commands.bypass_directions.get(id)
                                == Some(&StationBypassDirection::Forward)
                        {
                            lower = lower.max(-tolerance);
                        }
                    }
                    StationControl::ForcedBypass => match commands.bypass_directions.get(id) {
                        Some(StationBypassDirection::Forward) => lower = lower.max(-tolerance),
                        Some(StationBypassDirection::Backward) => upper = upper.min(tolerance),
                        None => {}
                    },
                    StationControl::Stopped => unreachable!("stopped links were omitted"),
                }
            }
            _ => {}
        }
        if upper < lower {
            return None;
        }
        edges.insert(id, arcs.signed(Owner::Link(id.clone()), from, to, lower, upper));
    }
    for id in nomination.boundaries.keys() {
        nodes.get(id.as_str())?;
    }
    // The anchor covers the fuel drawn in its own component only, as the replay does.
    let anchor_fuel = components::anchor_zone(network, &nomination.anchor_id, commands)
        .map_or(!fuel_nodes.is_empty(), |zone| {
            fuel_nodes
                .iter()
                .any(|&node| zone.nodes.contains(&network.nodes[node].id))
        });
    for (node, item) in network.nodes.iter().enumerate() {
        let (mut min, mut max) = nomination.boundaries.get(&item.id).map_or_else(
            || (-tolerance, tolerance),
            |boundary| interval(boundary.injection_kg_s, tolerance),
        );
        if item.id == nomination.anchor_id
            && fuel == FuelAllowance::AnchorCoversFuel
            && anchor_fuel
        {
            // A safe upper bound on the burn is not necessarily published by every drive.
            max = f64::INFINITY;
        }
        let (node_min, node_max) = interval(item.mass_flow_bounds_kg_s, tolerance);
        min = min.max(node_min);
        max = max.min(node_max);
        if max < min {
            return None;
        }
        arcs.signed(Owner::Boundary(item.id.clone()), outside, node, min, max);
    }
    for node in fuel_nodes {
        arcs.signed(Owner::Fuel, node, outside, 0.0, f64::INFINITY);
    }
    match circulation::solve(outside + 1, &arcs.arcs)? {
        Circulation::Feasible(flows) => Some(Screen::Flow(
            edges
                .into_iter()
                .map(|(id, f)| {
                    (
                        id.clone(),
                        f.positive.map_or(0.0, |i| flows[i]) - f.negative.map_or(0.0, |i| flows[i]),
                    )
                })
                .collect(),
        )),
        Circulation::Infeasible(cut) => Some(Screen::Rejected(describe(network, &arcs, &cut))),
    }
}

fn describe(network: &Network, all: &Arcs, cut: &Cut) -> Rejection {
    let arcs = &all.arcs;
    // Keep the node set on the network side if the external node is in the cut.
    let inverted = cut.reachable[network.nodes.len()];
    let mut zone = network
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, node)| (cut.reachable[i] != inverted).then_some(node.id.as_str()))
        .collect::<Vec<_>>();
    zone.sort_unstable();
    let direction = if inverted { "incoming" } else { "outgoing" };
    let mut links = network
        .elements
        .iter()
        .filter_map(|element| {
            let link = element.link();
            let from_inside = zone.binary_search(&link.from.as_str()).is_ok();
            let to_inside = zone.binary_search(&link.to.as_str()).is_ok();
            (from_inside != to_inside).then_some(link.id.as_str())
        })
        .collect::<Vec<_>>();
    links.sort_unstable();
    let required: f64 = arcs
        .iter()
        .filter(|arc| !cut.reachable[arc.from] && cut.reachable[arc.to])
        .map(|arc| arc.lower)
        .sum();
    let capacity: f64 = arcs
        .iter()
        .filter(|arc| cut.reachable[arc.from] && !cut.reachable[arc.to])
        .map(|arc| arc.upper)
        .sum();
    let crossing = arcs
        .iter()
        .zip(&all.owners)
        .filter_map(|(arc, owner)| {
            let (side, bound) = match (cut.reachable[arc.from], cut.reachable[arc.to]) {
                (false, true) => (Side::Required, arc.lower),
                (true, false) => (Side::Capacity, arc.upper),
                _ => return None,
            };
            Some(CutArc {
                owner: owner.clone(),
                from: arc.from,
                to: arc.to,
                side,
                bound,
            })
        })
        .collect();
    let reason = format!(
        "mass balance cut: zone [{}] needs {required:.9} kg/s of {direction} capacity across [{}], at most {capacity:.9} kg/s available (deficit {:.9} kg/s)",
        zone.join(", "),
        links.join(", "),
        cut.required - cut.carried,
    );
    Rejection { reason, arcs: crossing }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{nova::verify::NominatedBoundary, units::MassFlow};
    use serde_json::json;

    fn fixed(rate: f64) -> NominatedBoundary {
        let flow = Some(MassFlow::from_kg_per_second(rate).unwrap());
        NominatedBoundary {
            injection_kg_s: Bounds {
                min: flow,
                max: flow,
            },
            pressure_pa_abs: Default::default(),
        }
    }

    /// Entry `b` feeds exit `a` through a station oriented from `a` to `b`: the station
    /// carries a negative flow.
    fn reversed_station(bypass: &str, internal_bypass: bool) -> Network {
        serde_json::from_value(json!({
            "nodes":[{"id":"a","kind":"exit","elevation_m":0},
                     {"id":"b","kind":"entry","elevation_m":0}],
            "edges":[{"kind":"compressor_station","id":"station","from":"a","to":"b",
                "limits":{"internal_bypass_required":internal_bypass},
                "equipment":{"bypass_characteristic":bypass,
                  "compressors":[{"kind":"piston","id":"unit","drive_id":"motor",
                    "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
                    "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                  "drives":[{"kind":"electric_motor","id":"motor","max_power_coefficients":[1e4,0,0],
                    "max_power_measurements":[],"energy_consumption_measurements":[]}],
                  "configurations":[{"id":"one","stages":[{"number":1,
                    "parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]}}]
        }))
        .unwrap()
    }

    fn screen(network: &Network, direction: Option<&str>) -> Option<Screen> {
        let mut commands = json!({
            "stations":{"station":{"command":"in_service","configuration_id":"one",
                "setpoint":{"quantity":"outlet_pressure_pa_abs","value":3.5e6}}}
        });
        if let Some(direction) = direction {
            commands["bypass_directions"] = json!({"station": direction});
        }
        let commands: SimulationConditions = serde_json::from_value(commands).unwrap();
        let nomination = Nomination {
            anchor_id: "b".into(),
            boundaries: [("a".into(), fixed(-5.)), ("b".into(), fixed(5.))].into(),
        };
        check(network, &nomination, &commands, FuelAllowance::Fixed, 1e-6)
    }

    #[test]
    fn a_service_station_with_an_open_gaslib_bypass_may_carry_a_backward_flow() {
        // The replay law passes the flow through the open bypass when the target is below the suction.
        let open = reversed_station("gas_lib_open_valve", true);
        assert!(matches!(screen(&open, None), Some(Screen::Flow(_))));
        assert!(matches!(screen(&open, Some("backward")), Some(Screen::Flow(_))));
        // A forward bypass imposes the same direction as the compression.
        assert!(matches!(screen(&open, Some("forward")), Some(Screen::Rejected(_))));
    }

    #[test]
    fn a_service_station_without_an_open_gaslib_bypass_only_carries_a_forward_flow() {
        for network in [
            reversed_station("native_check_valve", true),
            reversed_station("gas_lib_open_valve", false),
        ] {
            assert!(matches!(screen(&network, None), Some(Screen::Rejected(_))));
        }
    }

    fn fuel_burning_chain(drive: &str) -> Network {
        serde_json::from_value(json!({
            "nodes":[{"id":"source","kind":"entry","elevation_m":0},
                     {"id":"a","kind":"interior","elevation_m":0},
                     {"id":"b","kind":"interior","elevation_m":0},
                     {"id":"delivery","kind":"exit","elevation_m":0}],
            "edges":[{"kind":"short_pipe","id":"feed","from":"source","to":"a"},
                     {"kind":"compressor_station","id":"station","from":"a","to":"b",
                      "limits":{"internal_bypass_required":false},
                      "equipment":{
                        "compressors":[{"kind":"piston","id":"unit","drive_id":"drive",
                           "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
                           "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                        "drives":[{"kind":drive,"id":"drive","max_power_coefficients":[1e4,0,0],
                           "max_power_measurements":[],"energy_consumption_measurements":[],
                           "energy_rate_coefficients":[1000.0,0,0]}],
                        "configurations":[{"id":"one","stages":[{"number":1,
                           "parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]}},
                     {"kind":"short_pipe","id":"out","from":"b","to":"delivery"}]
        }))
        .unwrap()
    }

    #[test]
    fn the_anchor_may_exceed_its_nomination_only_for_a_station_that_burns_gas() {
        // The anchor supplies 8 kg/s and the exit takes 8.01: the 0.01 kg/s gap is fuel only
        // if a drive of the station can burn gas.
        let nomination = Nomination {
            anchor_id: "source".into(),
            boundaries: [("source".into(), fixed(8.)), ("delivery".into(), fixed(-8.01))].into(),
        };
        let commands: SimulationConditions = serde_json::from_value(json!({
            "stations":{"station":{"command":"in_service","configuration_id":"one",
                "setpoint":{"quantity":"outlet_pressure_pa_abs","value":3.5e6}}}
        }))
        .unwrap();
        let run = |drive, fuel| {
            check(&fuel_burning_chain(drive), &nomination, &commands, fuel, 1e-6)
        };
        assert!(matches!(
            run("gas_driven_motor", FuelAllowance::Fixed),
            Some(Screen::Rejected(_))
        ));
        assert!(matches!(
            run("gas_driven_motor", FuelAllowance::AnchorCoversFuel),
            Some(Screen::Flow(_))
        ));
        assert!(matches!(
            run("electric_motor", FuelAllowance::AnchorCoversFuel),
            Some(Screen::Rejected(_))
        ));
    }
}
