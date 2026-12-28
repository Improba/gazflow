//! Frozen trajectory of a meshed network under the adaptive TR-BDF2 controller.
//!
//! The isothermal constants were captured before the transient performance work; the default
//! constants, with the thermal relaxation storage, when it became the default law. Any change
//! of the scheme, the step control, the tolerances or the laws changes them; a pure
//! restructuring of the computation must keep them to the last bit.

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition, initial_state,
        simulate,
    },
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":30.0},
                 {"id":"c","kind":"exit","elevation_m":60.0},
                 {"id":"d","kind":"exit","elevation_m":10.0}],
        "edges":[
            {"kind":"pipe","id":"ab","from":"a","to":"b","length_m":9_000.0,"diameter_m":0.6,"roughness_m":1e-4},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":6_000.0,"diameter_m":0.5,"roughness_m":2e-4},
            {"kind":"pipe","id":"ad","from":"a","to":"d","length_m":11_000.0,"diameter_m":0.4,"roughness_m":1e-4},
            {"kind":"pipe","id":"bd","from":"b","to":"d","length_m":5_000.0,"diameter_m":0.3,"roughness_m":5e-5},
            {"kind":"valve","id":"v","from":"c","to":"d"}
        ]
    }))
    .unwrap()
}

fn conditions(demand_c: f64, demand_d: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":5e6},
        "mass_injection_kg_s":{"c":demand_c,"d":demand_d}
    }))
    .unwrap()
}

type Probe = (f64, f64, f64, f64, f64, f64);

#[test]
fn restart_ceiling_tracks_the_actual_jump_and_releases_after_the_front() {
    use gazflow_core::transient::PostJump;
    let net = network();
    let start = conditions(-6.0, -4.0);
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot { time_s: 0., conditions: start.clone(), transition: Transition::Hold },
        BoundaryKnot { time_s: 120., conditions: conditions(-6.01, -4.), transition: Transition::Hold },
    ]).unwrap();
    let gas = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(500.);
    let mut config = TransientConfig::new(hydraulic);
    for adaptive in [false, true] {
        let stamp = ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive, min_seconds: 1., max_seconds: 40., max_step_ratio: 2.,
                    relative_tolerance: 0.01, ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
            EosEvaluation::Direct,
        ).unwrap();
        let steady = solve(&net, &start, &config.hydraulic, None, stamp.clone()).unwrap();
        let initial = initial_state(&net, &config, &steady).unwrap();
        config.post_jump = Some(PostJump { span_s: 30., max_seconds: 10. });
        let series = simulate(&net, &schedule, &config, &initial, 240., stamp.clone()).unwrap();
        let mut previous = 0.;
        let mut crossed = false;
        let mut released = [false; 2];
        for sample in series.samples {
            let t = sample.time_s;
            crossed |= t == 120.;
            let phase = usize::from(previous >= 120.);
            if previous - 120. * (phase as f64) < 30. {
                assert!(t - previous <= 10. + 1e-12);
            } else {
                released[phase] |= t - previous > 10.;
            }
            previous = t;
        }
        assert!(crossed && released == [true, true] && previous == 240.);
        config.post_jump = Some(PostJump { span_s: 30., max_seconds: 0.5 });
        assert!(simulate(&net, &schedule, &config, &initial, 240., stamp).is_err());
    }
}

#[test]
fn local_refinement_respects_a_ramp_without_inserting_boundary_knots() {
    use gazflow_core::transient::pressure_refinement;
    let net = network();
    let start = conditions(-6.0, -4.0);
    let ramp = BoundarySchedule::new(vec![
        BoundaryKnot { time_s: 0., conditions: start.clone(), transition: Transition::Hold },
        BoundaryKnot { time_s: 180., conditions: conditions(-7., -4.), transition: Transition::Linear },
    ]).unwrap();
    let gas = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.).unwrap());
    hydraulic.max_cell_length_m = Some(500.);
    let mut config = TransientConfig::new(hydraulic);
    for adaptive in [false, true] {
        let stamp = ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive, min_seconds: 1., max_seconds: 30., max_step_ratio: 2.,
                    relative_tolerance: 0.01, ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&start).unwrap()),
            EosEvaluation::Direct,
        ).unwrap();
        let steady = solve(&net, &start, &config.hydraulic, None, stamp.clone()).unwrap();
        let initial = initial_state(&net, &config, &steady).unwrap();
        config.step_windows = pressure_refinement(&[(60., 2.), (120., 6.), (180., 3.)], 5., 10.).unwrap();
        let series = simulate(&net, &ramp, &config, &initial, 180., stamp.clone()).unwrap();
        let mut previous = 0.;
        let mut outside_larger = false;
        let mut edges = 0;
        for sample in series.samples {
            let t = sample.time_s;
            if t == 60. || t == 120. { edges += 1; }
            if (60.0..120.0).contains(&previous) {
                assert!(t - previous <= 10. + 1e-12);
            } else {
                outside_larger |= t - previous > 10.;
            }
            assert!((sample.values.hydraulics.net_injection_kg_s["c"] + 6. + t / 180.).abs() < 1e-6);
            previous = t;
        }
        assert_eq!((edges, previous, outside_larger), (2, 180., true));
        config.step_windows[0].max_seconds = 0.5;
        assert!(simulate(&net, &ramp, &config, &initial, 180., stamp).is_err());
    }
}

// Keep the original probes (including the old summation order). Independently
// check the published total by summing the same rounded cell masses exactly.
// Each mass here is in [1, 2^20) kg, hence a multiple of 2^-52 kg. With 31
// cells the integer sum fits in 77 bits. Only its conversion back to f64 rounds.
fn inventories(network: &Network, state: &TransientState) -> (f64, f64) {
    const SCALE: f64 = (1_u64 << 52) as f64;
    let mut historical = 0.0;
    let mut exact = 0_u128;
    let mut cells = 0;
    // Assembly retains pipes in link identifier order.
    let mut elements: Vec<_> = network.elements.iter().collect();
    elements.sort_by_key(|element| &element.link().id);
    for element in elements {
        let Element::Pipe {
            link,
            length_m,
            diameter_m,
            ..
        } = element
        else {
            continue;
        };
        let points = &state.pipes[&link.id];
        let area = std::f64::consts::PI * diameter_m.metres().powi(2) / 4.0;
        let volume = area * (length_m.metres() / (points.len() - 1) as f64);
        for pair in points.windows(2) {
            let mass = volume * (0.5 * pair[0].density_kg_m3 + 0.5 * pair[1].density_kg_m3);
            assert!((1.0..1_048_576.0).contains(&mass));
            historical += mass;
            exact += (mass * SCALE) as u128;
            cells += 1;
        }
    }
    assert_eq!(cells, 31);
    (historical, exact as f64 / SCALE)
}

fn trajectory(assembly: AssemblyMode, pipe_storage: PipeStorage) -> (usize, u32, Vec<Probe>) {
    let n = network();
    let start = conditions(-6.0, -4.0);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.max_cell_length_m = Some(1_000.0);
    hydraulic.assembly = assembly;
    let config = TransientConfig::new(hydraulic);
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                pipe_storage,
                ..Default::default()
            },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive: true,
                    min_seconds: 1.0,
                    max_seconds: 40.0,
                    relative_tolerance: 0.01,
                    max_step_ratio: 4.0,
                    ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let steady = solve(&n, &start, &config.hydraulic, None, stamp(&start)).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let mut peak = conditions(-6.0, -4.0);
    peak.mass_injection_kg_s
        .insert("c".into(), MassFlow::from_kg_per_second(-14.0).unwrap());
    peak.mass_injection_kg_s
        .insert("d".into(), MassFlow::from_kg_per_second(-2.0).unwrap());
    let knot = |time_s, conditions: &SimulationConditions, transition| BoundaryKnot {
        time_s,
        conditions: conditions.clone(),
        transition,
    };
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &start, Transition::Hold),
        knot(300.0, &peak, Transition::Linear),
        knot(900.0, &start, Transition::Linear),
    ])
    .unwrap();
    let series = simulate(&n, &schedule, &config, &initial, 1_200.0, stamp(&start)).unwrap();
    let mut seen = Vec::new();
    for sample in &series.samples {
        let state = &sample.values.state;
        let (historical, exact) = inventories(&n, state);
        assert_eq!(sample.values.linepack_kg, exact);
        assert_eq!(state.linepack_kg(&n), Some(exact));
        seen.push((
            sample.time_s,
            state.pressure_pa_abs["c"],
            state.pressure_pa_abs["d"],
            state.pipes["ab"].last().unwrap().mass_flow_kg_s,
            state.pipes["bd"][1].mass_flow_kg_s,
            historical,
        ));
    }
    let probes = [seen.len() / 5, seen.len() / 2, seen.len() - 1];
    let captured: Vec<_> = probes.iter().map(|&i| seen[i]).collect();
    assert_eq!(
        series.samples.last().unwrap().time_s,
        1_200.0,
        "the run reaches its end"
    );
    (series.samples.len(), series.rejected_steps, captured)
}

#[test]
fn adaptive_tr_bdf2_on_a_meshed_network_follows_the_frozen_trajectory() {
    let (samples, rejected, captured) =
        trajectory(AssemblyMode::Sequential, PipeStorage::default());
    eprintln!("FROZEN samples={samples} rejected={rejected} {captured:?}");
    assert_eq!(samples, FROZEN_SAMPLES);
    assert_eq!(rejected, FROZEN_REJECTED);
    assert_eq!(captured.as_slice(), FROZEN.as_slice());
}

/// The isothermal storage still follows the trajectory frozen before the thermal relaxation
/// became the default: only the storage law moves the default constants.
#[test]
fn the_isothermal_storage_keeps_the_trajectory_frozen_before_the_relaxation() {
    let (samples, rejected, captured) =
        trajectory(AssemblyMode::Sequential, PipeStorage::Isothermal);
    assert_eq!(samples, FROZEN_ISOTHERMAL_SAMPLES);
    assert_eq!(rejected, FROZEN_ISOTHERMAL_REJECTED);
    assert_eq!(captured.as_slice(), FROZEN_ISOTHERMAL.as_slice());
}

#[test]
fn the_parallel_assembly_follows_the_same_frozen_trajectory_bit_for_bit() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build()
        .unwrap();
    let (samples, rejected, captured) = pool.install(|| trajectory(AssemblyMode::Parallel, PipeStorage::default()));
    assert_eq!(samples, FROZEN_SAMPLES);
    assert_eq!(rejected, FROZEN_REJECTED);
    assert_eq!(captured.as_slice(), FROZEN.as_slice());
}

const FROZEN_SAMPLES: usize = 34;
const FROZEN_REJECTED: u32 = 7;
/// Default storage (thermal relaxation). Time, pressure at c, pressure at d, flow leaving `ab`,
/// flow in the second point of `bd`, linepack.
const FROZEN: [(f64, f64, f64, f64, f64, f64); 3] = [
    (
        158.9266519091306,
        4977827.2779606255,
        4977827.2779606255,
        6.094415809649405,
        4.911177461919602,
        181581.3121354212,
    ),
    (
        580.0,
        4979024.246116271,
        4979024.246116271,
        6.507338606008895,
        4.83108758836495,
        181591.09503627042,
    ),
    (
        1200.0,
        4980081.064732683,
        4980081.064732683,
        3.4609466658182115,
        4.8055974911653605,
        181616.56866109467,
    ),
];

const FROZEN_ISOTHERMAL_SAMPLES: usize = 33;
const FROZEN_ISOTHERMAL_REJECTED: u32 = 4;
/// Isothermal storage. Time, pressure at c, pressure at d, flow leaving `ab`, flow in the second point of `bd`, linepack.
const FROZEN_ISOTHERMAL: [(f64, f64, f64, f64, f64, f64); 3] = [
    (
        208.5994626834225,
        4977167.19395288,
        4977167.19395288,
        6.920857249383368,
        4.933521522496064,
        181563.17720172604,
    ),
    (
        580.0,
        4979051.80706085,
        4979051.80706085,
        6.50276790297164,
        4.8289917482889875,
        181594.66766346325,
    ),
    (
        1200.0,
        4980084.88347229,
        4980084.88347229,
        3.4701714590715365,
        4.807087510446133,
        181617.34688702048,
    ),
];
