//! Pressure-bound score at a flow of the mass relaxation. This never certifies a verdict.

use super::{screen, verify::Nomination};
use crate::{
    elements::{
        friction::{PipeFriction, darcy_mass_weight},
        pipe::STANDARD_GRAVITY_M_S2,
    },
    gas::transport::ViscosityModel,
    network::{
        CompressorKind, Element, Network, RegulationControl, SimulationConditions,
        StationBypassCharacteristic, StationControl,
    },
    options::FrictionLaw,
    steady::SteadyConfig,
    units::Pressure,
};
use std::{collections::BTreeMap, f64::consts::PI};

struct LowerBound {
    from: usize,
    to: usize,
    ratio: f64,
    difference: f64,
}

fn pressure_score(
    mut pressure_sq: Vec<f64>,
    upper: &[f64],
    constraints: &[LowerBound],
) -> Option<f64> {
    // At fixed flow these are affine, monotone lower bounds on squared pressure.
    // Their least fixed point minimizes the sum of upper-bound violations.
    for _ in 0..=pressure_sq.len() {
        let mut changed = false;
        for bound in constraints {
            let required = bound.ratio * pressure_sq[bound.from] + bound.difference;
            if required > pressure_sq[bound.to] + 1e-10 {
                if !required.is_finite() {
                    return None;
                }
                pressure_sq[bound.to] = required;
                changed = true;
            }
        }
        if !changed {
            let score: f64 = pressure_sq
                .iter()
                .zip(upper)
                .map(|(&actual, &max)| (actual.sqrt() - max.sqrt()).max(0.0))
                .sum();
            return score.is_finite().then_some(score);
        }
    }
    // Nonsettling cycles and unavailable gas properties leave a missing ranking hint.
    None
}

pub(super) fn score(
    network: &Network,
    nomination: &Nomination,
    commands: &SimulationConditions,
    flows: &BTreeMap<String, f64>,
    hydraulic: &SteadyConfig<'_>,
    friction: FrictionLaw,
    mass_tolerance: f64,
) -> Option<f64> {
    let reference = *commands.pressure_pa_abs.get(&nomination.anchor_id)?;
    let reference_pa = reference.pascals();
    let density = hydraulic
        .eos
        .evaluate(reference, hydraulic.temperature, hydraulic.composition)
        .ok()?
        .values
        .density_kg_m3;
    let mu = match hydraulic.constant_viscosity_pa_s {
        Some(mu) => mu,
        None => ViscosityModel::from_composition(hydraulic.composition)
            .evaluate(hydraulic.temperature, density, hydraulic.composition)
            .ok()?,
    };
    let chi = reference_pa / density;
    let normalize = |p: Pressure| (p.pascals() / reference_pa).powi(2);
    let nodes = network.node_index();
    let mut lower = vec![0.0_f64; nodes.len()];
    let mut upper = vec![f64::INFINITY; nodes.len()];
    for (i, node) in network.nodes.iter().enumerate() {
        let nominated = nomination
            .boundaries
            .get(&node.id)
            .map(|b| b.pressure_pa_abs);
        for bounds in [Some(node.pressure_bounds_pa_abs), nominated]
            .into_iter()
            .flatten()
        {
            if let Some(min) = bounds.min {
                lower[i] = lower[i].max(normalize(min));
            }
            if let Some(max) = bounds.max {
                upper[i] = upper[i].min(normalize(max));
            }
        }
    }
    let mut constraints = Vec::new();
    let mut add = |from, to, ratio, difference| {
        constraints.push(LowerBound {
            from,
            to,
            ratio,
            difference,
        });
    };
    for element in &network.elements {
        let link = element.link();
        if screen::is_closed(commands, &link.id) {
            continue;
        }
        let from = *nodes.get(link.from.as_str())?;
        let to = *nodes.get(link.to.as_str())?;
        let flow = *flows.get(&link.id)?;
        match element {
            Element::Pipe {
                length_m,
                diameter_m,
                roughness_m,
                pressure_max_pa_abs,
                ..
            } => {
                if let Some(max) = pressure_max_pa_abs {
                    upper[from] = upper[from].min(normalize(*max));
                    upper[to] = upper[to].min(normalize(*max));
                }
                if flow.abs() <= mass_tolerance {
                    continue;
                }
                let (upstream, downstream) = if flow > 0.0 { (from, to) } else { (to, from) };
                let slope = 2.0
                    * STANDARD_GRAVITY_M_S2
                    * (network.nodes[downstream].elevation_m - network.nodes[upstream].elevation_m)
                    / chi;
                let slope_ratio = slope.exp();
                let exprel = if slope == 0.0 {
                    1.0
                } else {
                    slope.exp_m1() / slope
                };
                let adjustment = hydraulic.pipe_adjustments.and_then(|m| m.get(&link.id));
                let diameter = diameter_m.metres();
                let area = PI * diameter.powi(2) / 4.0;
                let efficiency = adjustment.and_then(|a| a.efficiency).unwrap_or(1.0);
                let roughness = adjustment
                    .and_then(|a| a.roughness_m)
                    .unwrap_or(roughness_m.metres());
                let weight = darcy_mass_weight(
                    flow.abs(),
                    diameter,
                    roughness,
                    mu,
                    hydraulic
                        .friction
                        .unwrap_or(PipeFriction::Dynamic(friction)),
                )
                .ok()?;
                let loss = chi * length_m.metres() * exprel * weight * flow.abs()
                    / (diameter * (area * efficiency * reference_pa).powi(2));
                add(downstream, upstream, slope_ratio, loss);
            }
            Element::ShortPipe { .. } | Element::Valve { .. } => {
                add(from, to, 1.0, 0.0);
                add(to, from, 1.0, 0.0);
            }
            Element::Regulator { .. } => match commands.regulation.get(&link.id) {
                Some(
                    RegulationControl::ForcedBypass | RegulationControl::DirectedBypass { .. },
                ) => {
                    add(from, to, 1.0, 0.0);
                    add(to, from, 1.0, 0.0);
                }
                _ if flow > mass_tolerance => add(to, from, 1.0, 0.0),
                _ => {}
            },
            Element::CompressorStation {
                equipment, limits, ..
            } => match commands.stations.get(&link.id)? {
                StationControl::InService(service) => {
                    if let Some(min) = limits.inlet_min_pressure_pa_abs {
                        lower[from] = lower[from].max(normalize(min));
                    }
                    if let Some(max) = limits.outlet_max_pressure_pa_abs {
                        upper[to] = upper[to].min(normalize(max));
                    }
                    if flow > mass_tolerance {
                        add(from, to, 1.0, 0.0);
                    }
                    if let Some(equipment) = equipment
                        && let Some(max_ratio) = piston_ratio(equipment, &service.configuration_id)
                    {
                        add(to, from, max_ratio.powi(-2), 0.0);
                    }
                }
                StationControl::ForcedBypass
                    if equipment.as_ref().is_some_and(|e| {
                        e.bypass_characteristic == StationBypassCharacteristic::GasLibOpenValve
                    }) =>
                {
                    add(from, to, 1.0, 0.0);
                    add(to, from, 1.0, 0.0);
                }
                StationControl::ForcedBypass if flow.abs() > mass_tolerance => {
                    let (up, down) = if flow > 0.0 { (from, to) } else { (to, from) };
                    add(down, up, 1.0, 0.0);
                }
                _ => {}
            },
            Element::CheckValve { .. } | Element::CvValve { .. } | Element::Resistor { .. }
                if flow.abs() > mass_tolerance =>
            {
                let (up, down) = if flow > 0.0 { (from, to) } else { (to, from) };
                add(down, up, 1.0, 0.0);
            }
            _ => {}
        }
    }
    pressure_score(lower, &upper, &constraints)
}

fn piston_ratio(equipment: &crate::network::StationEquipment, id: &str) -> Option<f64> {
    let configuration = equipment.configurations.iter().find(|c| c.id == id)?;
    let mut ratio = 1.0;
    for stage in &configuration.stages {
        let mut maximum = 1.0_f64;
        for parallel in &stage.parallel_units {
            let unit = equipment
                .compressors
                .iter()
                .find(|u| u.id == parallel.compressor_id)?;
            let CompressorKind::Piston {
                max_compression_ratio: Some(max_ratio),
                ..
            } = unit.machine
            else {
                return None;
            };
            if !max_ratio.is_finite() || max_ratio < 1.0 {
                return None;
            }
            maximum = maximum.max(max_ratio);
        }
        ratio *= maximum;
    }
    ratio.is_finite().then_some(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_only_pressure_feasible_alternative_has_the_best_score() {
        let trials = [2.0, 0.0, 1.25, 4.0].map(|difference| {
            pressure_score(
                vec![1.0, 1.0],
                &[1.0, 1.0],
                &[LowerBound {
                    from: 0,
                    to: 1,
                    ratio: 1.0,
                    difference,
                }],
            )
            .unwrap()
        });
        assert_eq!(trials[1], 0.0);
        assert!(trials[1] < trials[2] && trials[2] < trials[0] && trials[0] < trials[3]);
    }

    #[test]
    fn a_positive_cycle_leaves_the_relaxation_inconclusive() {
        assert_eq!(
            pressure_score(
                vec![1.0, 1.0],
                &[4.0, 4.0],
                &[
                    LowerBound {
                        from: 0,
                        to: 1,
                        ratio: 1.0,
                        difference: 1.0
                    },
                    LowerBound {
                        from: 1,
                        to: 0,
                        ratio: 1.0,
                        difference: 0.0
                    },
                ],
            ),
            None
        );
    }
}
