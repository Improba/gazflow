//! Exact first sensitivities of the stationary solve in logarithmic pipe parameters.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    assembly::structure::StationTransfer,
    calibration::{Parameter, ParameterQuantity},
    linalg::{FaerSparseLu, SparseSolver},
    network::SimulationConditions,
};

use super::*;

#[derive(Default)]
pub(crate) struct Tangent {
    pub pressures: BTreeMap<String, f64>,
    pub flows: BTreeMap<String, f64>,
}

impl System<'_> {
    pub(crate) fn calibration_tangents(
        &self,
        state: &[f64],
        floating: &FloatingState,
        conditions: &SimulationConditions,
        parameters: &[Parameter],
    ) -> Result<Vec<Tangent>, String> {
        if !floating.anchors.is_empty() {
            return Err(
                "calibration requires physical pressure references for each observation snapshot"
                    .into(),
            );
        }
        let mut evaluation = self.evaluation();
        self.assemble_with_modes(
            state,
            TimeTerm::Steady,
            None,
            true,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating,
            },
            &mut evaluation,
        )?;
        let linear = FaerSparseLu;
        let numeric = self
            .pattern
            .as_ref()
            .map(|pattern| {
                let symbolic = linear.analyze(pattern)?;
                linear.factorize(&symbolic, pattern, &evaluation.jacobian)
            })
            .transpose()
            .map_err(|why| why.to_string())?;
        let zero_boundaries = SimulationConditions {
            mass_injection_kg_s: BTreeMap::new(),
            ..conditions.clone()
        };
        parameters
            .iter()
            .map(|parameter| {
                let selected: BTreeSet<_> = parameter.pipe_ids.iter().map(String::as_str).collect();
                let mut rhs = vec![0.0; self.dimension()];
                for (index, cell) in self.cells.iter().enumerate() {
                    let Law::Pipe(pipe) = &cell.law else { continue };
                    if !selected.contains(self.network.elements[cell.element].link().id.as_str()) {
                        continue;
                    }
                    let constant = Dual::<1>::from_f64;
                    let gradient_log =
                        |value| constant(value) + constant(value) * Dual::<1>::variable(0.0, 0);
                    let (roughness, efficiency) = match parameter.quantity {
                        ParameterQuantity::RoughnessM => {
                            (gradient_log(pipe.roughness_m), constant(pipe.efficiency))
                        }
                        ParameterQuantity::PipeEfficiency => {
                            (constant(pipe.roughness_m), gradient_log(pipe.efficiency))
                        }
                    };
                    let [a, b, q] = self.local_state(index, cell, state);
                    let physical = [
                        constant(a * self.pressure_ref),
                        constant(b * self.pressure_ref),
                        constant(q * self.flow_ref),
                    ];
                    let derivative = pipe
                        .residual_with_parameters(&physical, &self.gas, roughness, efficiency)
                        .map_err(|why| why.to_string())?
                        .gradient()[0];
                    rhs[self.pressure_count + index] = -derivative / self.pressure_ref.powi(2);
                }
                // Implicit differentiation: F_x x_log = -F_log. All right-hand sides use
                // the same factorization of the converged stationary Jacobian.
                let state_tangent = numeric
                    .as_ref()
                    .map(|factors| linear.solve(factors, &rhs))
                    .transpose()
                    .map_err(|why| why.to_string())?
                    .unwrap_or(rhs);
                let mut transfers = BTreeMap::new();
                for cell in &self.cells {
                    if let Law::Station(station) = &cell.law {
                        let [discharge, fuel] = station
                            .balance_tangent(&evaluation.station[station.index], &state_tangent);
                        transfers.insert(
                            cell.element,
                            StationTransfer {
                                discharge: discharge * self.flow_ref,
                                external_fuel: station
                                    .fuel_node
                                    .map(|node| (node, fuel * self.flow_ref)),
                            },
                        );
                    }
                }
                let mut flows = vec![0.0; self.network.elements.len()];
                for (element, range) in &self.cell_ranges {
                    flows[*element] =
                        state_tangent[self.pressure_count + range.start] * self.flow_ref;
                }
                // Flow reconstruction on a contracted tree is linear in its fluxes;
                // prescribed boundary injections have zero derivative.
                self.structure
                    .recover_flows_with_stations(
                        self.network,
                        &zero_boundaries,
                        &mut flows,
                        &transfers,
                    )
                    .map_err(|why| why.to_string())?;
                let pressures = self
                    .network
                    .nodes
                    .iter()
                    .enumerate()
                    .map(|(i, node)| {
                        let tangent = self.points[self.structure.node_group[i]]
                            .column
                            .map_or(0.0, |column| state_tangent[column] * self.pressure_ref);
                        (node.id.clone(), tangent)
                    })
                    .collect();
                let flows = self
                    .network
                    .elements
                    .iter()
                    .zip(flows)
                    .map(|(edge, tangent)| (edge.link().id.clone(), tangent))
                    .collect();
                Ok(Tangent { pressures, flows })
            })
            .collect()
    }
}
