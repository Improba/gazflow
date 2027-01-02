use super::*;
use crate::{
    assembly::structure,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    options::EosModel,
    transient::{
        integrator::{INITIAL_BDF_WEIGHT, StageScheme},
        pipe::PipeHistory,
    },
    units::{Pressure, Temperature},
};
use serde_json::json;

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|x| x.to_bits()).collect()
}

fn fixture() -> (Network, SimulationConditions, TransientState) {
    let (network, conditions): (Network, SimulationConditions) = serde_json::from_value(json!([{
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":2000.0,
             "diameter_m":0.8,"roughness_m":0.00001}
        ]
    },{"pressure_pa_abs":{"a":3e6}}]))
    .unwrap();
    // Fixed pressure has changed since both historical states. The densities
    // on either side of the internal pressure point deliberately differ.
    let latest: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3000001., "b":2999900.},
        "element_inlet_flow_kg_s":{"p":-1.},
        "pipes":{"p":[
            {"pressure_pa_abs":3000001.,"mass_flow_kg_s":-1.,"density_kg_m3":20.},
            {"pressure_pa_abs":3000002.,"mass_flow_kg_s":0.5,"density_kg_m3":20.},
            {"pressure_pa_abs":2999900.,"mass_flow_kg_s":1.,"density_kg_m3":20.}
        ]},
        "pipe_cell_density_kg_m3":{"p":[[20.,19.9],[20.1,19.8]]}
    }))
    .unwrap();
    (network, conditions, latest)
}

#[test]
fn same_layout_reuses_cells_and_work_arrays_but_reads_absolute_history() {
    let (network, conditions, latest) = fixture();
    let mut initial = latest.clone();
    initial.pipes.get_mut("p").unwrap()[0].pressure_pa_abs = 3000011.;
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic =
        SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(1000.);
    let config = TransientConfig::new(hydraulic);
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    let prepare = |cache: &mut LayoutCache| {
        System::prepare_transient(
            &network,
            &topology,
            &config,
            &options,
            &conditions,
            &latest,
            None,
            Some(cache),
        )
        .unwrap()
    };
    let mut layout = LayoutCache::default();
    let first = prepare(&mut layout);
    let next = prepare(&mut layout);
    let fresh = prepare(&mut LayoutCache::default());
    assert!(Arc::ptr_eq(&first.cells, &next.cells));
    assert!(!Arc::ptr_eq(&first.cells, &fresh.cells));
    let interior = topology.groups.len();
    assert!(Arc::ptr_eq(
        &first.points[interior].id,
        &next.points[interior].id
    ));
    // A changed boundary value must reach the new points without
    // invalidating immutable cells or modifying a previously bound system.
    let mut changed = conditions.clone();
    changed
        .pressure_pa_abs
        .insert("a".into(), Pressure::from_pascals(3.2e6).unwrap());
    let topology2 = structure::build_transient(&network, &changed, false).unwrap();
    let rebound = System::prepare_transient(
        &network,
        &topology2,
        &config,
        &options,
        &changed,
        &latest,
        None,
        Some(&mut layout),
    )
    .unwrap();
    assert!(Arc::ptr_eq(&first.cells, &rebound.cells));
    let anchor = topology.node_group[0];
    assert_eq!(
        first.points[anchor].pressure_fixed,
        3e6 / first.pressure_ref
    );
    assert_eq!(
        rebound.points[anchor].pressure_fixed,
        3.2e6 / rebound.pressure_ref
    );

    // An equal network with a different discretization needs a fresh binding.
    let mut refined = config.clone();
    refined.hydraulic.max_cell_length_m = Some(500.);
    let finer = System::prepare_transient(
        &network,
        &topology,
        &refined,
        &options,
        &conditions,
        &latest,
        None,
        Some(&mut layout),
    )
    .unwrap();
    assert_eq!(finer.cells.len(), 4);
    assert!(!Arc::ptr_eq(&first.cells, &finer.cells));
    // One interior pressure row and one extra outlet row, even on a cache hit.
    for system in [&first, &next, &fresh] {
        let mask = &system.transient.as_ref().unwrap().continuity_rows;
        assert_eq!(mask.len(), system.dimension());
        let rows: Vec<_> = mask
            .iter()
            .zip(system.labels.iter())
            .filter_map(|(&balance, label)| balance.then_some(label.as_str()))
            .collect();
        assert_eq!(rows, ["continuity in p[1]", "continuity in p[2]"]);
    }
    let mut pool = EvaluationBuffers::default();
    let mut dirty = first.evaluation();
    dirty.box_residuals.fill(Err("stale box error".into()));
    dirty.residual.fill(f64::NAN);
    dirty.jacobian.fill(f64::NAN);
    dirty.throughflow.fill(f64::NAN);
    dirty.physical_mass_residual.fill(f64::NAN);
    dirty.anchored.fill(true);
    let allocation = dirty.residual.as_ptr();
    pool.store(&first, [dirty, first.evaluation()]);
    let [mut reused, trial] = pool.take(&next).expect("same bound overlay");
    assert_eq!(reused.residual.as_ptr(), allocation);

    let (seed, history) = next.transient_seed(&latest).unwrap();
    let forcing = next
        .transient_forcing(&history, 60., StageScheme::Bdf { initial: &initial }, None)
        .unwrap();
    let expected: Vec<_> = (0..2)
        .map(|i| {
            let pressures = |state: &TransientState| {
                let p = &state.pipes["p"];
                [p[i].pressure_pa_abs, p[i + 1].pressure_pa_abs]
            };
            let old = PipeHistory {
                density_kg_m3: latest.pipe_cell_density_kg_m3["p"][i],
                mass_flow_kg_s: [[-1., 0.5], [0.5, 1.]][i],
            };
            PipeForcing::euler(old, Some(pressures(&latest)), 60.).with_earlier(
                old,
                pressures(&initial),
                INITIAL_BDF_WEIGHT,
            )
        })
        .collect();
    let mut reference = fresh.evaluation();
    for derivatives in [false, true, false] {
        compare(
            &seed,
            derivatives,
            (&next, &forcing, &mut reused),
            (&fresh, &expected, &mut reference),
        );
        assert!(!reused.has_spatial_terms(&next), "direct EOS");
    }
    pool.store(&next, [reused, trial]);
    assert!(pool.take(&fresh).is_none(), "equal size is insufficient");

    initial.pipes.get_mut("p").unwrap()[0].pressure_pa_abs = f64::NAN;
    let failure =
        next.transient_forcing(&history, 60., StageScheme::Bdf { initial: &initial }, None);
    assert_eq!(
        failure.err().as_deref(),
        Some("p[0]: invalid previous pipe point")
    );
}

#[test]
fn tabulated_spatial_terms_match_cold_assembly_across_stages() {
    use crate::gas::{
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    };

    let (network, conditions, mut previous) = fixture();
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mix = Composition::pure(Component::Methane);
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![mix],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &mix, t);
    hydraulic.max_cell_length_m = Some(1000.);
    hydraulic.table = Some((&table, &[1.]));
    let config = TransientConfig::new(hydraulic);
    let options = ModelOptions {
        convective_term: true,
        ..Default::default()
    };
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    previous.pipe_cell_density_kg_m3.clear();
    previous.pipes.get_mut("p").unwrap()[0].pressure_pa_abs = 3e6;
    for point in previous.pipes.get_mut("p").unwrap() {
        point.pressure_pa_abs = (point.pressure_pa_abs / 3e6) * 3e6;
        point.density_kg_m3 = table
            .evaluate(
                crate::units::Pressure::from_pascals(point.pressure_pa_abs).unwrap(),
                t,
                &[1.],
            )
            .unwrap()
            .values
            .density_kg_m3;
    }
    let prepare = |cache: &mut LayoutCache| {
        System::prepare_transient(
            &network,
            &topology,
            &config,
            &options,
            &conditions,
            &previous,
            None,
            Some(cache),
        )
        .unwrap()
    };
    let mut layout = LayoutCache::default();
    let first = prepare(&mut layout);
    let mut next = prepare(&mut layout);
    next.assembly = AssemblyMode::Parallel;
    let fresh = prepare(&mut LayoutCache::default());
    let (seed, history) = first.transient_seed(&previous).unwrap();
    let start = first
        .transient_forcing(&history, 30., StageScheme::Euler, None)
        .unwrap();
    let mut changed = history.clone();
    changed[0].state.density_kg_m3[1] *= 1.01;
    let mut pool = EvaluationBuffers::default();
    for (past, perturb) in [(&history, None), (&changed, None)]
        .into_iter()
        .chain((0..seed.len()).map(|i| (&history, Some(i))))
    {
        let mut last = first.evaluation();
        first
            .assemble_with_modes(
                &seed,
                TimeTerm::Implicit { forcing: &start },
                None,
                true,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &FloatingState::default(),
                },
                &mut last,
            )
            .unwrap();
        pool.store(&first, [last, first.evaluation()]);
        assert!(pool.previous(&next).is_some());
        assert!(pool.previous(&fresh).is_none());
        let warm = next
            .transient_forcing(past, 75., StageScheme::Trapezoidal, pool.previous(&next))
            .unwrap();
        let cold = fresh
            .transient_forcing(past, 75., StageScheme::Trapezoidal, None)
            .unwrap();
        let [mut reused, _] = pool.take(&next).unwrap();
        let mut reference = fresh.evaluation();
        let mut trial = seed.clone();
        if let Some(i) = perturb {
            trial[i] = trial[i].next_up();
        }
        compare(
            &trial,
            false,
            (&next, &warm, &mut reused),
            (&fresh, &cold, &mut reference),
        );
        assert!(!reused.has_spatial_terms(&next));
        assert!(!reused.box_jacobian_ready);
        assert!(reused.jacobian.iter().all(|v| v.to_bits() == 0));
        let scalar = [
            bits(&reused.residual),
            bits(&reused.throughflow),
            bits(&reused.dynamic_throughflow),
        ];
        compare(
            &trial,
            true,
            (&next, &warm, &mut reused),
            (&fresh, &cold, &mut reference),
        );
        assert!(reused.has_spatial_terms(&next));
        assert!(reused.box_jacobian_ready);
        assert_eq!(
            scalar,
            [
                bits(&reused.residual),
                bits(&reused.throughflow),
                bits(&reused.dynamic_throughflow),
            ]
        );

        // Both boxes fail. A partial write must not authorize the old Jacobian
        // or the SI cache, and the reported error must be the first in mesh order.
        let mut invalid = trial;
        invalid.fill(f64::NAN);
        let reason = next
            .assemble(
                &invalid,
                TimeTerm::Implicit { forcing: &warm },
                None,
                true,
                &mut reused,
            )
            .unwrap_err();
        assert!(reason.starts_with("p[1]:"), "{reason}");
        assert!(!reused.has_spatial_terms(&next));
        assert!(!reused.box_jacobian_ready);
    }
}

#[test]
fn shared_storage_relabels_the_pressure_lane_and_checks_each_response() {
    use crate::{
        elements::pipe::ThermalResponse,
        gas::{
            eos::Gerg2008,
            table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
        },
        transient::pipe::{STORAGE_EVALUATIONS, StorageLaw},
    };

    let (network, conditions, previous) = fixture();
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mix = Composition::pure(Component::Methane);
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![mix],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &mix, t);
    hydraulic.max_cell_length_m = Some(1000.);
    hydraulic.table = Some((&table, &[1.]));
    hydraulic.assembly = AssemblyMode::Parallel;
    let config = TransientConfig::new(hydraulic);
    let options = ModelOptions {
        convective_term: true,
        ..Default::default()
    };
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    let system = System::prepare_transient(
        &network,
        &topology,
        &config,
        &options,
        &conditions,
        &previous,
        None,
        None,
    )
    .unwrap();
    let (state, history) = system.transient_seed(&previous).unwrap();
    let base = system
        .transient_forcing(&history, 60., StageScheme::Euler, None)
        .unwrap();
    let Law::Pipe(pipe) = &system.cells[0].law else {
        unreachable!()
    };
    let relaxed = |offset, elapsed| {
        let (response, _) = system
            .gas
            .tabulated_response(pipe, 3e6, offset, 0.5, elapsed, 1.)
            .unwrap()
            .unwrap();
        StorageLaw::Relaxation(response)
    };
    let iso = StorageLaw::Isothermal;
    let near = relaxed(-0.1, 60.);
    let between = relaxed(0.55, 60.);
    let invalid = StorageLaw::Relaxation(ThermalResponse::frozen(3e6, 1e6));
    let workers = |n| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap()
    };
    let (one, two) = (workers(1), workers(2));
    for (outlet, inlet, calls) in [
        (iso, iso, 3),
        (near, near, 3),
        (between, between, 3),
        (near, between, 4),
        (iso, near, 4),
        // Same offset at the reference pressure, different pressure slopes.
        (relaxed(0., 5.), relaxed(0., 90.), 4),
        (near, invalid, 3),
    ] {
        let forcing = [
            base[0].with_storage([iso, outlet]),
            base[1].with_storage([inlet, iso]),
        ];
        let time = TimeTerm::Implicit { forcing: &forcing };
        for derivatives in [false, true] {
            let mut direct = system.evaluation();
            let mut split = system.evaluation();
            let result = one.install(|| {
                STORAGE_EVALUATIONS.set(0);
                let result = system.assemble(&state, time, None, derivatives, &mut direct);
                assert_eq!(STORAGE_EVALUATIONS.get(), calls);
                result
            });
            let expected =
                two.install(|| system.assemble(&state, time, None, derivatives, &mut split));
            assert_eq!(result, expected);
            if inlet == invalid {
                assert!(result.unwrap_err().starts_with("p[2]:"));
            } else {
                result.unwrap();
                assert_same_outputs(&direct, &split);
            }
        }
    }
}

#[test]
fn single_worker_skips_staging_and_matches_ordered_parallel_scatter() {
    let (mut network, conditions, mut previous) = fixture();
    // Three contributions to the same free pressure. Reordering the tiny
    // third outlet ahead of cancellation would lose its entire contribution.
    for (name, outlet) in [("q", -1.0), ("r", 1e-18)] {
        let mut edge = network.elements[0].clone();
        let Element::Pipe { link, .. } = &mut edge else {
            unreachable!()
        };
        link.id = name.into();
        network.elements.push(edge);
        let mut points = previous.pipes["p"].clone();
        points.last_mut().unwrap().mass_flow_kg_s = outlet;
        previous.pipes.insert(name.into(), points);
    }
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(1000.);
    hydraulic.assembly = AssemblyMode::Parallel;
    let config = TransientConfig::new(hydraulic);
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        convective_term: true,
        ..Default::default()
    };
    let topology = structure::build_transient(&network, &conditions, false).unwrap();
    let system = System::prepare_transient(
        &network,
        &topology,
        &config,
        &options,
        &conditions,
        &previous,
        None,
        None,
    )
    .unwrap();
    let (state, mut history) = system.transient_seed(&previous).unwrap();
    let workers = |n| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap()
    };
    let (one, two) = (workers(1), workers(2));
    let mut direct = system.evaluation();
    let mut split = system.evaluation();
    let outlet_row = system.points[topology.node_group[1]].column.unwrap();
    for derivatives in [true, false, true] {
        history[1].state.density_kg_m3[0] += 0.125;
        let forcing = system
            .transient_forcing(&history, 60., StageScheme::Euler, None)
            .unwrap();
        let time = TimeTerm::Implicit { forcing: &forcing };
        for (pool, target) in [(&one, &mut direct), (&two, &mut split)] {
            let mut invalid = state.clone();
            invalid[system.pressure_count + 2] = f64::NAN;
            invalid[system.pressure_count + 4] = f64::NAN;
            let failure = pool
                .install(|| system.assemble(&invalid, time, None, derivatives, target))
                .unwrap_err();
            assert!(failure.starts_with("q[1]:"), "{failure}");
            assert!(!target.box_jacobian_ready);
            target.box_residuals.fill(Err("stale".into()));
            pool.install(|| system.assemble(&state, time, None, derivatives, target))
                .unwrap();
            assert_eq!(target.box_jacobian_ready, derivatives);
        }
        assert!(direct.box_residuals.iter().all(Result::is_err));
        assert!(split.box_residuals.iter().all(Result::is_ok));
        assert_eq!(direct.residual[outlet_row], -1e-18 / system.flow_ref);
        assert_same_outputs(&direct, &split);
    }
}

fn compare(
    seed: &[f64],
    derivatives: bool,
    (next, warm, reused): (&System<'_>, &[PipeForcing], &mut Evaluation),
    (fresh, cold, reference): (&System<'_>, &[PipeForcing], &mut Evaluation),
) {
    for (system, data, target) in [(next, warm, &mut *reused), (fresh, cold, &mut *reference)] {
        system
            .assemble_with_modes(
                seed,
                TimeTerm::Implicit { forcing: data },
                None,
                derivatives,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &FloatingState::default(),
                },
                target,
            )
            .unwrap();
    }
    assert_same_outputs(reused, reference);
}

fn assert_same_outputs(reused: &Evaluation, reference: &Evaluation) {
    assert_eq!(bits(&reference.residual), bits(&reused.residual));
    assert_eq!(bits(&reference.jacobian), bits(&reused.jacobian));
    assert_eq!(bits(&reference.throughflow), bits(&reused.throughflow));
    assert_eq!(
        bits(&reference.dynamic_throughflow),
        bits(&reused.dynamic_throughflow)
    );
    assert_eq!(
        bits(&reference.physical_mass_residual),
        bits(&reused.physical_mass_residual)
    );
    assert_eq!(reference.anchored, reused.anchored);
}
