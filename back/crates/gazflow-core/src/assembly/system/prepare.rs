//! Builds the equations, their unknowns and the sparse pattern of a network.

use super::*;

impl<'a> System<'a> {
    pub fn prepare(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
    ) -> Result<Self, PreparationError> {
        Self::prepare_layout(network, structure, config, options, conditions, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_transient(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a TransientConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        previous: &TransientState,
        quality: Option<&'a GasField<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let previous_pressure_ref = previous
            .pressure_pa_abs
            .values()
            .copied()
            .filter(|value| value.is_finite())
            .fold(0.0, f64::max);
        Self::prepare_layout(
            network,
            structure,
            &config.hydraulic,
            options,
            conditions,
            Some(TransientPreparation {
                previous_pressure_ref,
                quasi_steady_below_m: config.quasi_steady_below_m,
                convective: options.convective_term,
                quality,
            }),
            layout,
        )
    }

    pub(super) fn prepare_layout(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        transient_setup: Option<TransientPreparation<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let pressure_ref = structure
            .fixed_pressure_pa
            .values()
            .copied()
            .fold(0.0, f64::max);
        let pressure_ref = if pressure_ref == 0.0 {
            transient_setup.map_or(0.0, |setup| setup.previous_pressure_ref)
        } else {
            pressure_ref
        };
        Self::prepare_reusing_layout(
            network,
            structure,
            config,
            options,
            conditions,
            pressure_ref,
            transient_setup,
            layout,
        )
    }

    // En profil optimisé sans IPOPT, seul le contrôle sous `debug_assertions` l'appelle.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    pub(super) fn prepare_with_pressure_reference(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        pressure_ref: f64,
        transient_setup: Option<TransientPreparation<'a>>,
    ) -> Result<Self, PreparationError> {
        Self::prepare_reusing_layout(
            network,
            structure,
            config,
            options,
            conditions,
            pressure_ref,
            transient_setup,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_reusing_layout(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        pressure_ref: f64,
        transient_setup: Option<TransientPreparation<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let flow_ref = structure
            .injection_kg_s
            .iter()
            .copied()
            .map(f64::abs)
            .fold(MIN_FLOW_SCALE_KG_S, f64::max);
        if pressure_ref <= 0.0 || !pressure_ref.powi(2).is_finite() || !flow_ref.is_finite() {
            return Err(PreparationError::new(
                "invalid network reference scales",
                vec![],
            ));
        }
        let gas_at = |temperature, local: Option<&'a crate::quality::LocalComposition>| {
            let composition = local.map_or(config.composition, |v| &v.mixture);
            let mut gas = IsothermalGas::new(config.eos, composition, temperature)
                .with_stationary_convection(options.convective_term && transient_setup.is_none());
            if let Some(mu) = config.constant_viscosity_pa_s {
                gas = gas.with_constant_viscosity(mu)?;
            }
            if let Some((table, fractions)) = config.table {
                let fractions = local
                    .and_then(|v| v.table_fractions.as_deref())
                    .unwrap_or(fractions);
                gas = gas.with_table(table, fractions)?;
            }
            Ok::<_, ElementError>(gas)
        };
        let gas = gas_at(config.temperature, None)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let transient_quality = transient_setup.and_then(|setup| setup.quality);
        let node_composition = transient_quality
            .map(|field| field.nodes)
            .or_else(|| config.quality_field.map(|field| field.nodes));
        let mut cell_gases = Vec::new();
        if config.cell_temperature.is_some()
            || config.quality_field.is_some()
            || transient_quality.is_some()
        {
            for element in &network.elements {
                let id = &element.link().id;
                if let Some(field) = transient_quality {
                    let gases = field.elements[id]
                        .iter()
                        .map(|local| {
                            gas_at(local.temperature, Some(&local.composition)).map(|mut gas| {
                                gas.volume_temperature = local.volume_temperature;
                                gas
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                    cell_gases.push(gases);
                    continue;
                }
                let local = config.quality_field.map(|field| &field.elements[id]);
                let fallback = [config.temperature];
                let temperatures = if let Some(field) = config.cell_temperature {
                    field.get(id).ok_or_else(|| {
                        PreparationError::new("missing local gas temperature", vec![id.clone()])
                    })?
                } else {
                    fallback.as_slice()
                };
                let gases = temperatures
                    .iter()
                    .copied()
                    .map(|t| gas_at(t, local))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                cell_gases.push(gases);
            }
        }

        #[cfg(feature = "nlp-ipopt")]
        let gas = if transient_setup.is_none() && structure.fixed_pressure_pa.is_empty() {
            gas.calibrated_domain_only()
        } else {
            gas
        };
        let nodes: BTreeMap<_, _> = network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.as_str(), index))
            .collect();
        let mut adjustments = BTreeMap::new();
        if let Some(spec) = config.pipe_adjustments {
            for (id, value) in spec {
                let Some(Element::Pipe { diameter_m, .. }) =
                    network.elements.iter().find(|e| e.link().id == *id)
                else {
                    return Err(PreparationError::new(
                        "pipe adjustment refers to an unknown or non-pipe element",
                        vec![id.clone()],
                    ));
                };
                if value
                    .roughness_m
                    .is_some_and(|r| !(0.0..diameter_m.metres()).contains(&r))
                    || value
                        .efficiency
                        .is_some_and(|eta| !(eta > 0.0 && eta <= 1.0))
                {
                    return Err(PreparationError::new(
                        "invalid calibrated roughness or efficiency",
                        vec![id.clone()],
                    ));
                }
                adjustments.insert(id.as_str(), *value);
            }
        }
        let mut points = Vec::with_capacity(structure.groups.len());
        let mut free_groups = 0;
        for (group, members) in structure.groups.iter().enumerate() {
            let id = members
                .iter()
                .map(|&node| &network.nodes[node].id)
                .min()
                .unwrap()
                .as_str();
            let fixed = structure.fixed_pressure_pa.get(&group).copied();
            let column = fixed.is_none().then_some(free_groups);
            free_groups += usize::from(column.is_some());
            points.push(Point {
                id: id.into(),
                column,
                pressure_fixed: fixed.unwrap_or(pressure_ref) / pressure_ref,
                injection: structure.injection_kg_s[group] / flow_ref,
            });
        }

        let mut cells = Vec::new();
        let mut cell_ranges = Vec::new();
        let scales = Scales::new(flow_ref, pressure_ref)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let mut active_without_cells = BTreeMap::new();
        let mut stations_without_cells = BTreeMap::new();
        let mut station_laws = BTreeMap::new();
        for (index, element) in network.elements.iter().enumerate() {
            if matches!(
                element,
                Element::CheckValve { .. } | Element::Regulator { .. } | Element::CvValve { .. }
            ) {
                let id = &element.link().id;
                let law = prepare_active(element, conditions.regulation.get(id), scales)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                active_without_cells.insert(index, law);
            } else if matches!(element, Element::CompressorStation { .. }) {
                let id = &element.link().id;
                let control = if structure.closed.contains(&index) {
                    &StationControl::Stopped
                } else {
                    conditions.stations.get(id).ok_or_else(|| {
                        PreparationError::new("missing station command", vec![id.clone()])
                    })?
                };
                let station_scales = StationScales::new(pressure_ref, flow_ref)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                let mut law = StationLaw::prepare(element, control, station_scales)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?
                    .with_bypass_direction(conditions.bypass_directions.get(id).copied());
                if let Some(fuel_mix) = node_composition
                    .and_then(|nodes| law.fuel_node_id().map(|fuel_node| &nodes[fuel_node]))
                {
                    law.set_local_fuel_composition(fuel_mix);
                }
                if matches!(control, StationControl::Stopped)
                    || structure.contracted.contains(&index)
                {
                    stations_without_cells.insert(index, law);
                } else {
                    station_laws.insert(index, law);
                }
            }
        }
        let check_cell_gases = |cells: &[Cell]| {
            if config.cell_temperature.is_some() || transient_quality.is_some() {
                for cell in cells {
                    if cell.local_index >= cell_gases[cell.element].len() {
                        return Err(PreparationError::new(
                            "missing local gas properties for cell",
                            vec![network.elements[cell.element].link().id.clone()],
                        ));
                    }
                }
            }
            Ok(())
        };
        let sharing_groups = structure.parallel_station_sharing(network, conditions);
        // Sharing dependencies depend on the command groups as well as the station shapes.
        let layout = layout.filter(|_| sharing_groups.is_empty());
        let shape = layout::Inputs {
            structure,
            friction: options.friction,
            convective: options.convective_term,
            quasi_steady_below_m: transient_setup.and_then(|setup| setup.quasi_steady_below_m),
            max_cell_length_m: config.max_cell_length_m,
            pipe_cells: config.pipe_cells,
            quality: transient_quality.is_some(),
        };
        if let Some(reused) = layout.as_deref().and_then(|cache| {
            cache.reuse(
                &shape,
                network,
                flow_ref,
                &mut points,
                &mut station_laws,
                &mut active_without_cells,
            )
        }) {
            let reused = reused?;
            check_cell_gases(&reused.cells)?;
            let system = Self {
                network,
                structure,
                gas,
                cell_gases,
                node_composition,
                assembly: config.assembly,
                points: reused.points,
                cells: reused.cells,
                cell_ranges: reused.cell_ranges,
                transient: reused.transient,
                active_without_cells,
                stations_without_cells,
                station_sharing: Vec::new(),
                has_retained_active: reused.has_retained_active,
                pressure_count: reused.pressure_count,
                labels: reused.labels,
                unknowns: reused.unknowns,
                pattern: Some(reused.pattern),
                storage_slots: reused.storage_slots,
                pressure_ref,
                flow_ref,
            };
            #[cfg(debug_assertions)]
            {
                let fresh = Self::prepare_with_pressure_reference(
                    network,
                    structure,
                    config,
                    options,
                    conditions,
                    pressure_ref,
                    transient_setup,
                )?;
                layout::assert_same_layout(&system, &fresh);
            }
            return Ok(system);
        }
        // The reused layout already owns all equation labels.
        let mut labels = Vec::with_capacity(free_groups);
        for point in &points {
            if point.column.is_some() {
                labels.push(format!("mass balance at {}", point.id));
            }
        }
        let pending = layout
            .as_ref()
            .map(|_| layout::Key::new(&shape, &station_laws));
        for &element in &structure.retained {
            let topology = &network.elements[element];
            let link = topology.link();
            let a = nodes[link.from.as_str()];
            let b = nodes[link.to.as_str()];
            let start = structure.node_group[a];
            let end = structure.node_group[b];
            let first = cells.len();
            match topology {
                Element::Pipe {
                    length_m,
                    diameter_m,
                    roughness_m,
                    ..
                } => {
                    let adjustment = adjustments
                        .get(link.id.as_str())
                        .copied()
                        .unwrap_or_default();
                    let mesh = PipeMesh::for_pipe(
                        length_m.metres(),
                        network.nodes[b].elevation_m - network.nodes[a].elevation_m,
                        config,
                        &link.id,
                    )
                    .map_err(|error| PreparationError::new(error, vec![link.id.clone()]))?;
                    let count = mesh.cell_count();
                    cells
                        .try_reserve(count)
                        .and_then(|()| points.try_reserve(count - 1))
                        .and_then(|()| labels.try_reserve(count - 1))
                        .map_err(|error| PreparationError::new(error, vec![link.id.clone()]))?;
                    let mut from = start;
                    for index in 0..count {
                        let to = if index + 1 == count {
                            end
                        } else {
                            let point = points.len();
                            let id = format!("{}[{}]", link.id, index + 1);
                            points.push(Point {
                                id: Arc::from(id.as_str()),
                                column: Some(labels.len()),
                                pressure_fixed: 1.0,
                                injection: 0.0,
                            });
                            labels.push(format!("mass balance at {id}"));
                            point
                        };
                        cells.push(Cell {
                            element,
                            local_index: index,
                            from,
                            to,
                            law: Law::Pipe(PipeCell {
                                length_m: mesh.cell_length_m(),
                                diameter_m: diameter_m.metres(),
                                roughness_m: adjustment
                                    .roughness_m
                                    .unwrap_or_else(|| roughness_m.metres()),
                                elevation_change_m: mesh.cell_elevation_change_m(),
                                efficiency: adjustment.efficiency.unwrap_or(1.0),
                                friction: config
                                    .friction
                                    .unwrap_or(PipeFriction::Dynamic(options.friction)),
                            }),
                            slots: CellSlots::default(),
                        });
                        from = to;
                    }
                }
                Element::Resistor { resistance, .. } => cells.push(Cell {
                    element,
                    local_index: 0,
                    from: start,
                    to: end,
                    law: Law::Resistance(PassiveElement::Resistor(*resistance)),
                    slots: CellSlots::default(),
                }),
                Element::CheckValve { .. }
                | Element::Regulator { .. }
                | Element::CvValve { .. } => {
                    let law = active_without_cells
                        .remove(&element)
                        .expect("prepared active device");
                    if matches!(law, ActiveDevice::Cv { effective_cv, .. } if effective_cv > 0.0)
                        && !flow_ref.powi(2).is_finite()
                    {
                        return Err(PreparationError::new(
                            "invalid Cv flow reference scale",
                            vec![link.id.clone()],
                        ));
                    }
                    cells.push(Cell {
                        element,
                        local_index: 0,
                        from: start,
                        to: end,
                        law: Law::Active(law),
                        slots: CellSlots::default(),
                    });
                }
                Element::CompressorStation { .. } => {
                    let law = station_laws.remove(&element).expect("prepared station");
                    let fuel_node = law.fuel_node_id().map(|id| nodes[id]);
                    cells.push(Cell {
                        element,
                        local_index: 0,
                        from: start,
                        to: end,
                        law: Law::Station(Box::new(StationBlock::new(law, fuel_node))),
                        slots: CellSlots::default(),
                    });
                }
                _ => {
                    return Err(PreparationError::new(
                        "unsupported retained element",
                        vec![link.id.clone()],
                    ));
                }
            }
            cell_ranges.push((element, first..cells.len()));
        }
        let has_retained_active = cells
            .iter()
            .any(|cell| matches!(cell.law, Law::Active(_) | Law::Station(_)));
        let pressure_count = labels.len();
        let mut unknowns: Vec<_> = points
            .iter()
            .filter_map(|point| point.column.map(|_| format!("pressure at {}", point.id)))
            .collect();
        for cell in &cells {
            let name = &network.elements[cell.element].link().id;
            unknowns.push(format!("flow in {name}[{}]", cell.local_index + 1));
            labels.push(match cell.law {
                Law::Station(_) => format!("station command at {name}"),
                _ => format!("momentum at {name}[{}]", cell.local_index + 1),
            });
        }
        let mut station_index = 0;
        for (index, cell) in cells.iter_mut().enumerate() {
            if let Law::Station(station) = &mut cell.law {
                let name = &network.elements[cell.element].link().id;
                station.index = station_index;
                station_index += 1;
                station.configure(
                    [points[cell.from].column, points[cell.to].column],
                    pressure_count + index,
                    station
                        .fuel_node
                        .and_then(|node| points[structure.node_group[node]].column),
                    &mut labels,
                    &mut unknowns,
                    name,
                );
            }
        }
        let mut station_sharing = if sharing_groups.is_empty() {
            Vec::new()
        } else {
            let cell_by_element = cell_ranges
                .iter()
                .map(|(edge, range)| (*edge, range.start))
                .collect();
            sharing_groups
                .into_iter()
                .map(|group| {
                    sharing::StationSharing::prepare(
                        group,
                        &cells,
                        &cell_by_element,
                        pressure_count,
                    )
                })
                .collect()
        };
        let mut transient = transient_setup.map(|setup| {
            BoxLayout::prepare(
                &cells,
                &cell_ranges,
                &points,
                network,
                (&mut labels, &mut unknowns),
                pressure_count,
                setup,
            )
        });
        let columns = labels.len();
        let mut rows = vec![BTreeSet::new(); columns];
        for (index, cell) in cells.iter().enumerate() {
            if let Some(pipe) = transient
                .as_ref()
                .and_then(|layout| layout.cells[index].as_ref())
            {
                pipe.add_dependencies(&mut rows);
                continue;
            }
            if let Law::Station(station) = &cell.law {
                station.add_dependencies(&mut rows);
                continue;
            }
            let flow = pressure_count + index;
            // Structural rank only: away from zero flow the prescribed fixed loss does not depend
            // on the flow, so a loss between two pressure boundaries leaves the flow undetermined
            // and must stay reported as ill-posed. The regularized law has a nonzero flow
            // derivative near zero; its slot is always in the numerical pattern (diagonal
            // slots added below) and carries that derivative.
            if !cell.law.is_fixed_loss() {
                rows[flow].insert(flow);
            }
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            for column in [from, to].into_iter().flatten() {
                rows[flow].insert(column);
            }
            if cell.from != cell.to {
                for row in [from, to].into_iter().flatten() {
                    rows[row].insert(flow);
                }
            }
        }
        for group in &station_sharing {
            group.add_dependencies(&mut rows);
        }
        let row_lists: Vec<_> = rows
            .iter()
            .map(|row| row.iter().copied().collect())
            .collect();
        let rank = structural_rank(&row_lists, columns);
        if !structure.fixed_pressure_pa.is_empty() && rank.rank < columns {
            let objects = rank
                .underdetermined_columns
                .iter()
                .chain(&rank.free_columns)
                .map(|&col| unknowns[col].clone())
                .chain(
                    rank.overdetermined_rows
                        .iter()
                        .chain(&rank.excess_rows)
                        .map(|&row| labels[row].clone()),
                )
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            return Err(PreparationError::new(
                "rank-deficient steady hydraulic system",
                objects,
            ));
        }
        check_cell_gases(&cells)?;
        if columns == 0 {
            return Ok(Self {
                network,
                structure,
                gas,
                cell_gases,
                node_composition,
                assembly: config.assembly,
                points,
                cells: Arc::new(cells),
                cell_ranges,
                transient: transient.map(Arc::new),
                active_without_cells,
                stations_without_cells,
                station_sharing,
                has_retained_active,
                pressure_count,
                labels: Arc::new(labels),
                unknowns: Arc::new(unknowns),
                pattern: None,
                storage_slots: Vec::new(),
                pressure_ref,
                flow_ref,
            });
        }

        // Add numerical slots for the internal pseudo-capacity and for the linear initializer.
        for (index, row) in rows.iter_mut().enumerate() {
            row.insert(index);
        }
        let mut column_rows = vec![Vec::new(); columns];
        for (row, entries) in rows.iter().enumerate() {
            for &column in entries {
                column_rows[column].push(row);
            }
        }
        let mut offsets = vec![0];
        let mut row_indices = Vec::new();
        for entries in column_rows {
            row_indices.extend(entries);
            offsets.push(row_indices.len());
        }
        let slot = |row: usize, column: usize| {
            let start = offsets[column];
            start
                + row_indices[start..offsets[column + 1]]
                    .binary_search(&row)
                    .unwrap()
        };
        let storage_slots = (0..pressure_count).map(|row| slot(row, row)).collect();
        for (index, cell) in cells.iter_mut().enumerate() {
            if let Some(pipe) = transient
                .as_mut()
                .and_then(|layout| layout.cells[index].as_mut())
            {
                pipe.bind_slots(&slot);
                continue;
            }
            if let Law::Station(station) = &mut cell.law {
                station.bind_slots(&slot);
                continue;
            }
            let row = pressure_count + index;
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            cell.slots = CellSlots {
                equation: [
                    from.map(|col| slot(row, col)),
                    to.map(|col| slot(row, col)),
                    Some(slot(row, row)),
                ],
                from_balance: (cell.from != cell.to)
                    .then(|| from.map(|col| slot(col, row)))
                    .flatten(),
                to_balance: (cell.from != cell.to)
                    .then(|| to.map(|col| slot(col, row)))
                    .flatten(),
            };
        }
        for group in &mut station_sharing {
            group.bind_slots(&slot);
        }
        let pattern = CscPattern::try_new(columns, offsets, row_indices)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let system = Self {
            network,
            structure,
            gas,
            cell_gases,
            node_composition,
            assembly: config.assembly,
            points,
            cells: Arc::new(cells),
            cell_ranges,
            transient: transient.map(Arc::new),
            active_without_cells,
            stations_without_cells,
            station_sharing,
            has_retained_active,
            pressure_count,
            labels: Arc::new(labels),
            unknowns: Arc::new(unknowns),
            pattern: Some(pattern),
            storage_slots,
            pressure_ref,
            flow_ref,
        };
        if let Some((cache, key)) = layout.zip(pending) {
            cache.store(key, &system);
        }
        Ok(system)
    }
}
