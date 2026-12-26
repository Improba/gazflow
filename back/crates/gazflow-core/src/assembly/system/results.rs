//! Physical results and convergence report read from a solved state.

use super::*;

impl<'a> System<'a> {
    /// Nodal part of the continuity check, excluding all internal pipe equations.
    /// A time-dependent profile need not solve the stationary pipe balances.
    pub(crate) fn node_imbalance(&self, evaluation: &Evaluation, group: usize) -> f64 {
        self.points[group].column.map_or(0.0, |row| {
            evaluation.physical_mass_residual[row].abs()
                / evaluation.throughflow[row].max(MASS_NORM_FLOOR)
        })
    }

    pub fn report(
        &self,
        evaluation: &Evaluation,
        iterations: u32,
        scaled_step: f64,
    ) -> ConvergenceReport {
        let mut worst: Option<(usize, bool, ResidualDiagnostic)> = None;
        let mut scaled_residual = 0.0_f64;
        let mut relative_mass_imbalance = 0.0_f64;
        for (index, value) in evaluation.residual.iter().copied().enumerate() {
            let box_balance = self
                .transient
                .as_ref()
                .is_some_and(|layout| layout.continuity_rows[index]);
            let (diagnostic, is_anchor) = if index < self.pressure_count || box_balance {
                let anchored = evaluation.anchored.get(index).copied().unwrap_or(false);
                let mass = if anchored {
                    evaluation.physical_mass_residual[index]
                } else {
                    value
                };
                let stock_scale = evaluation.throughflow[index].max(MASS_NORM_FLOOR);
                let mut relative = mass.abs() / stock_scale;
                if box_balance {
                    // Absolute floating-point uncertainty of differencing stored densities.
                    // It bounds only the part of the actual residual indistinguishable from rounding.
                    let roundoff = 8.0 * f64::EPSILON * stock_scale;
                    let dynamics = evaluation.dynamic_throughflow[index].max(MASS_NORM_FLOOR);
                    relative = relative.max((mass.abs() - roundoff).max(0.0) / dynamics);
                }
                relative_mass_imbalance = relative_mass_imbalance.max(relative);
                if anchored {
                    scaled_residual = scaled_residual.max(value.abs());
                }
                if anchored && value.abs() > relative {
                    (
                        residual_diagnostic(
                            value,
                            self.pressure_ref,
                            ResidualUnit::Pressure,
                            value.abs(),
                        ),
                        true,
                    )
                } else {
                    (
                        residual_diagnostic(mass, self.flow_ref, ResidualUnit::MassFlow, relative),
                        false,
                    )
                }
            } else {
                scaled_residual = scaled_residual.max(value.abs());
                let (scale, unit) = self.cells.get(index - self.pressure_count).map_or(
                    (1.0, ResidualUnit::Dimensionless),
                    |cell| {
                        (
                            cell.law.reference(self.pressure_ref, self.flow_ref),
                            cell.law.residual_unit(),
                        )
                    },
                );
                (residual_diagnostic(value, scale, unit, value.abs()), false)
            };
            let previous = worst.map_or(0.0, |(_, _, last)| last.scaled_magnitude);
            if diagnostic.scaled_magnitude > previous {
                worst = Some((index, is_anchor, diagnostic));
            }
        }
        let (worst_equation, worst_residual) = worst.map_or_else(
            || (String::new(), None),
            |(row, is_anchor, diagnostic)| {
                let label = if is_anchor {
                    self.labels[row].replacen("mass balance", "pressure anchor", 1)
                } else {
                    self.labels[row].clone()
                };
                (label, Some(diagnostic))
            },
        );
        ConvergenceReport {
            iterations,
            scaled_residual,
            relative_mass_imbalance,
            scaled_step,
            worst_equation,
            worst_residual,
        }
    }

    pub fn results(
        &self,
        state: &[f64],
        conditions: &SimulationConditions,
        config: &SteadyConfig<'_>,
        options: &ModelOptions,
        mode_tolerance: f64,
    ) -> Result<SteadyResult, String> {
        self.results_detailed(state, conditions, config, options, mode_tolerance, true)
    }

    /// Like [`Self::results`]. With `detail` false, the fields that only a published state needs
    /// (cell diagnostics, warnings, normal volume flows) stay empty. Every computation that can
    /// fail still runs in the same order, so the same errors are reported.
    pub fn results_detailed(
        &self,
        state: &[f64],
        conditions: &SimulationConditions,
        config: &SteadyConfig<'_>,
        options: &ModelOptions,
        mode_tolerance: f64,
        detail: bool,
    ) -> Result<SteadyResult, String> {
        let pressure_pa_abs: BTreeMap<_, _> = self
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let group = self.structure.node_group[index];
                let pressure = self
                    .structure
                    .fixed_pressure_pa
                    .get(&group)
                    .copied()
                    .unwrap_or_else(|| self.pressure(group, state) * self.pressure_ref);
                (node.id.clone(), pressure)
            })
            .collect();
        let diagnose = |index: usize| {
            let cell = &self.cells[index];
            let Law::Pipe(pipe) = &cell.law else {
                return None;
            };
            let [a, b, mut q] = self.local_state(index, cell, state);
            if let Some(layout) = &self.transient
                && let Some(box_cell) = &layout.cells[index]
            {
                q = 0.5 * (q + state[box_cell.outlet]);
            }
            Some(pipe.diagnostics(
                &[
                    a * self.pressure_ref,
                    b * self.pressure_ref,
                    q * self.flow_ref,
                ],
                self.gas_at(cell.element, cell.local_index),
            ))
        };
        // The cells are independent: a transient study evaluates them together and the loop below
        // consumes the outcomes in its own order, so the first error and the warnings are unchanged.
        let mut precomputed = self.transient.is_some().then(|| self.map_cells(diagnose));
        let mut flows = vec![0.0; self.network.elements.len()];
        let mut compressor_stations = BTreeMap::new();
        let mut port_transfers = BTreeMap::new();
        let mut pipe_cells = BTreeMap::new();
        let mut pipe_internal_pressure_pa_abs = BTreeMap::new();
        let mut warnings = Vec::new();
        for &index in &self.structure.zero_circulation {
            if detail {
                warnings.push(format!(
                    "{}: indeterminate lossless circulation set to zero",
                    self.network.elements[index].link().id
                ));
            }
        }
        for (element, range) in &self.cell_ranges {
            let id = &self.network.elements[*element].link().id;
            flows[*element] = state[self.pressure_count + range.start] * self.flow_ref;
            let cell = &self.cells[range.start];
            if let Law::Station(station) = &cell.law {
                let inputs = station.input(
                    self.local_state(range.start, cell, state),
                    state,
                    self.pressure_ref,
                    self.flow_ref,
                );
                let mut report = station
                    .law
                    .report(
                        station::ports(&inputs),
                        &inputs[3..],
                        self.gas_at(cell.element, cell.local_index),
                        mode_tolerance,
                    )
                    .map_err(|error| format!("{id}: {error}"))?;
                if self.transient.is_none() && !station.law.unknowns().is_empty() {
                    use crate::elements::station::law::StationEquilibriumSeed;
                    let configuration_id = report
                        .configuration_id
                        .clone()
                        .ok_or_else(|| format!("{id}: missing station configuration"))?;
                    let unknowns_si = station
                        .law
                        .unknowns()
                        .iter()
                        .zip(&inputs[3..])
                        .map(|(unknown, &value)| (unknown.id.clone(), value))
                        .collect();
                    report.equilibrium_seed = Some(StationEquilibriumSeed {
                        configuration_id,
                        unknowns_si,
                    });
                }
                port_transfers.insert(
                    *element,
                    PortTransfer {
                        discharge: report.m_out_kg_s,
                        external_fuel: station.fuel_node.map(|node| (node, report.fuel_kg_s)),
                    },
                );
                compressor_stations.insert(id.clone(), report);
                continue;
            }
            if let Some(layout) = &self.transient
                && let Some(pipe) = &layout.cells[range.end - 1]
            {
                port_transfers.insert(
                    *element,
                    PortTransfer {
                        discharge: state[pipe.outlet] * self.flow_ref,
                        external_fuel: None,
                    },
                );
            }
            let mut diagnostics = Vec::new();
            let mut internal = Vec::new();
            for index in range.clone() {
                let cell = &self.cells[index];
                if !matches!(cell.law, Law::Pipe(_)) {
                    continue;
                }
                let [_, b, _] = self.local_state(index, cell, state);
                let outcome = match &mut precomputed {
                    Some(outcomes) => outcomes[index].take(),
                    None => diagnose(index),
                };
                let result = outcome
                    .expect("pipe cell diagnostics")
                    .map_err(|error| format!("{id}[{}]: {error}", cell.local_index + 1))?;
                if !detail {
                    continue;
                }
                // Warnings use the low-pressure end of the cell, where velocity is largest;
                // the published cell fields stay at the mean pressure.
                if result.maximum_mach > 0.2 {
                    warnings.push(format!(
                        "{id}[{}]: Mach {:.4} exceeds 0.2",
                        cell.local_index + 1,
                        result.maximum_mach
                    ));
                }
                if let Some(threshold) = config.velocity_warning_m_s
                    && result.maximum_velocity_m_s > threshold
                {
                    warnings.push(format!(
                        "{id}[{}]: speed {:.4} m/s exceeds {threshold} m/s",
                        cell.local_index + 1,
                        result.maximum_velocity_m_s
                    ));
                }
                if index + 1 < range.end {
                    internal.push(b * self.pressure_ref);
                }
                diagnostics.push(PipeCellResult {
                    mean_pressure_pa: result.mean_pressure_pa,
                    density_kg_m3: result.density_kg_m3,
                    viscosity_pa_s: result.viscosity_pa_s,
                    velocity_m_s: result.velocity_m_s,
                    reynolds: result.reynolds,
                    darcy_factor: result.darcy_factor,
                    mach: result.mach,
                });
            }
            if !diagnostics.is_empty() {
                pipe_cells.insert(id.clone(), diagnostics);
                pipe_internal_pressure_pa_abs.insert(id.clone(), internal);
            }
        }
        let injections = self
            .structure
            .recover_flows_with_ports(self.network, conditions, &mut flows, &port_transfers)
            .map_err(|error| error.to_string())?;
        for (&index, law) in &self.stations_without_cells {
            let link = self.network.elements[index].link();
            let ports = station::ports(&[
                pressure_pa_abs[&link.from],
                pressure_pa_abs[&link.to],
                flows[index],
            ]);
            let result = law
                .report(ports, &[], self.gas_at(index, 0), mode_tolerance)
                .map_err(|error| format!("{}: {error}", link.id))?;
            compressor_stations.insert(link.id.clone(), result);
        }
        for &index in &self.structure.zero_active {
            if detail {
                warnings.push(format!(
                    "{}: both ports in the same contracted point, flow set to zero",
                    self.network.elements[index].link().id
                ));
            }
        }
        let mut element_modes = BTreeMap::new();
        let retained_active = self.cell_ranges.iter().filter_map(|(index, range)| {
            match &self.cells[range.start].law {
                Law::Active(law) => Some((index, law)),
                _ => None,
            }
        });
        for (&index, law) in retained_active.chain(&self.active_without_cells) {
            let link = self.network.elements[index].link();
            let inputs = [
                pressure_pa_abs[&link.from],
                pressure_pa_abs[&link.to],
                flows[index],
            ];
            let mode = active_mode(law, &inputs, self.gas_at(index, 0), mode_tolerance)
                .map_err(|error| format!("{}: {error}", link.id))?;
            if matches!(
                mode,
                ActiveMode::CheckValve(CheckValveMode::OutOfLaw)
                    | ActiveMode::Regulator(RegulatorMode::OutOfLaw)
            ) {
                return Err(format!("{}: {mode:?}", link.id));
            }
            if mode == ActiveMode::Regulator(RegulatorMode::OutsideTechnicalLimits)
                && let ActiveDevice::Regulator { law, terminal_drag } = law
            {
                let limits = terminal_loss(&inputs, self.gas_at(index, 0), *terminal_drag)
                    .and_then(|loss| law.violated_limits(&inputs, mode_tolerance, loss))
                    .map_err(|error| format!("{}: {error}", link.id))?;
                if detail {
                    warnings.push(format!(
                        "{}: outside technical limits: {}",
                        link.id,
                        limits.join(", ")
                    ));
                }
            }
            element_modes.insert(link.id.clone(), mode);
        }
        let reference = options.reference_conditions;
        let normal_density = |mix| {
            config
                .eos
                .evaluate(reference.pressure_pa, reference.temperature_k, mix)
                .map(|point| point.values.density_kg_m3)
                .map_err(|error| format!("normal-volume reference density: {error}"))
        };
        let rho_normal = normal_density(config.composition)?;
        let local_density = self
            .node_composition
            .map(|nodes| {
                nodes
                    .iter()
                    .map(|(id, mix)| normal_density(mix).map(|rho| (id, rho)))
                    .collect::<Result<BTreeMap<_, _>, _>>()
            })
            .transpose()?;
        // Per-element densities depend on the parcel composition when quality is tracked, and
        // their evaluation can then fail at any state: keep it for every stage.
        let normal_needed = detail || (options.quality && self.transient.is_some());
        let normal_flow_m3_s = self
            .network
            .elements
            .iter()
            .filter(|_| normal_needed)
            .zip(&flows)
            .enumerate()
            .map(|(index, (element, flow))| {
                let link = element.link();
                let upstream = if *flow < 0.0 { &link.to } else { &link.from };
                let density = local_density
                    .as_ref()
                    .map_or(rho_normal, |density| density[upstream]);
                let density = if options.quality
                    && self.transient.is_some()
                    && matches!(element, Element::Pipe { .. })
                {
                    normal_density(self.gas_at(index, 0).composition())?
                } else {
                    density
                };
                Ok((link.id.clone(), flow / density))
            })
            .collect::<Result<_, String>>()?;
        let mass_flow_kg_s = self
            .network
            .elements
            .iter()
            .zip(flows)
            .map(|(element, flow)| (element.link().id.clone(), flow))
            .collect();
        let net_injection_kg_s = self
            .network
            .nodes
            .iter()
            .zip(injections)
            .map(|(node, injection)| (node.id.clone(), injection))
            .collect();
        let closure = SteadyClosure {
            eos: config
                .eos
                .specification()
                .ok_or("EOS specification missing at publication")?,
            temperature_k: config.temperature,
            composition: *config.composition,
            friction: config
                .friction
                .unwrap_or(PipeFriction::Dynamic(options.friction)),
            constant_viscosity_pa_s: config.constant_viscosity_pa_s,
            max_cell_length_m: config.max_cell_length_m,
            velocity_warning_m_s: config.velocity_warning_m_s,
            assembly: config.assembly,
            pipe_adjustments: config.pipe_adjustments.cloned().unwrap_or_default(),
            table: config.table.map(|(table, source_fractions)| TableClosure {
                local_fraction_cells: table.local_fraction_cells(),
                specification: table.specification().clone(),
                source_fractions: source_fractions.to_vec(),
            }),
        };
        if let Some((table, _)) = config.table.filter(|_| detail) {
            // The table continues affinely beyond its specification (gas/table.rs): the solution
            // stays published, but any node, cell boundary or cell mean pressure outside the
            // calibrated range is named.
            let [low, high] = table.specification().pressure.endpoints();
            let outside = |pressure: f64| pressure < low || pressure > high;
            let mut named = |what: &str, name: &str, pressure: f64| {
                warnings.push(format!(
                    "{what} {name}: pressure {pressure:.1} Pa outside the EOS table range \
                     [{low:.1}, {high:.1}] Pa, tangent extension used"
                ));
            };
            for (node, &pressure) in &pressure_pa_abs {
                if outside(pressure) {
                    named("node", node, pressure);
                }
            }
            for (pipe, cells) in &pipe_cells {
                let boundaries = pipe_internal_pressure_pa_abs[pipe].iter().copied();
                let means = cells.iter().map(|cell| cell.mean_pressure_pa);
                if let Some(pressure) = boundaries.chain(means).find(|&value| outside(value)) {
                    named("pipe", pipe, pressure);
                }
            }
        }
        let station_load_sharing = self
            .station_sharing
            .iter()
            .filter_map(|group| group.report(self.network, &self.cells, &compressor_stations))
            .collect();
        Ok(SteadyResult {
            quality: None,
            thermal: None,
            temperature_k: None,
            energy_flow_w: None,
            closure,
            pressure_pa_abs,
            mass_flow_kg_s,
            net_injection_kg_s,
            normal_flow_m3_s,
            normal_density_kg_m3: BTreeMap::new(),
            pipe_internal_pressure_pa_abs,
            floating_pressure_anchors_pa_abs: BTreeMap::new(),
            element_modes,
            compressor_stations,
            station_load_sharing,
            pipe_cells,
            warnings,
        })
    }
}
