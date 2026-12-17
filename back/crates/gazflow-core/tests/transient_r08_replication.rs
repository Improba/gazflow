//! R08. Solve all hydraulically independent copies in one implicit system.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, PipePointState, TransientConfig, TransientState,
        Transition, simulate_observed,
    },
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const HOUR: f64 = 3600.;
const BASE: f64 = 3_000_000.;

fn fixture(anchors: &[f64]) -> (Network, SimulationConditions, TransientState) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut start = SimulationConditions::default();
    let mut state: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs": {}, "element_inlet_flow_kg_s": {}, "pipes": {}
    }))
    .unwrap();
    for (i, &p) in anchors.iter().enumerate() {
        let (a, b, line) = (format!("a{i}"), format!("b{i}"), format!("line{i}"));
        nodes.push(json!({"id":a,"kind":"entry","elevation_m":0.0}));
        nodes.push(json!({"id":b,"kind":"exit","elevation_m":0.0}));
        edges.push(
            json!({"kind":"pipe","id":line,"from":a,"to":b,"length_m":3000.0,
            "diameter_m":std::f64::consts::FRAC_1_PI.sqrt(),"roughness_m":0.0}),
        );
        // The public topology stays connected. Each closed tie cuts the active graph.
        if i > 0 {
            let tie = format!("tie{i}");
            edges.push(json!({"kind":"valve","id":tie,"from":format!("b{}",i-1),"to":a}));
            start.closed_elements.insert(tie.clone());
            state.element_inlet_flow_kg_s.insert(tie, 0.);
        }
        start
            .pressure_pa_abs
            .insert(a.clone(), Pressure::from_pascals(p).unwrap());
        start
            .mass_injection_kg_s
            .insert(b.clone(), MassFlow::from_kg_per_second(-5.).unwrap());
        state.pressure_pa_abs.extend([(a, p), (b, p)]);
        state.element_inlet_flow_kg_s.insert(line.clone(), 4.975);
        state.pipes.insert(
            line,
            [4.975, 4.9875, 5.]
                .map(|mass_flow_kg_s| PipePointState {
                    pressure_pa_abs: p,
                    density_kg_m3: p / 150_000.,
                    mass_flow_kg_s,
                })
                .into(),
        );
    }
    let network = serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap();
    (network, start, state)
}

fn run(anchors: &[f64], hours: usize) -> Vec<f64> {
    let (network, start, initial) = fixture(anchors);
    network.validate().unwrap();
    network.validate_simulation(&start).unwrap();
    let duration = hours as f64 * HOUR;
    let mut end = start.clone();
    for p in end.pressure_pa_abs.values_mut() {
        *p = Pressure::from_pascals(p.pascals() - 5. * duration).unwrap();
    }
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.,
            conditions: start,
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: duration,
            conditions: end,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let gas = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mixture, Temperature::from_kelvin(300.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(1500.);
    let mut config = TransientConfig::new(hydraulic);
    config.retain_outputs_only = true;
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::ImplicitEuler,
            relative_tolerance: 1e-14,
            continuity_tolerance: 1e-12,
            step_control: StepControl {
                adaptive: false,
                max_seconds: HOUR,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let mut stocks = Vec::new();
    let n = anchors.len();
    let series = simulate_observed(
        &network,
        &schedule,
        &config,
        &initial,
        duration,
        stamp,
        |s| {
            assert_eq!(s.time_s, (stocks.len() + 1) as f64 * HOUR);
            assert!(s.detailed && s.integrator == Integrator::ImplicitEuler);
            let v = &s.values;
            assert_eq!(v.state.pipes.len(), n);
            assert_eq!(v.state.pressure_pa_abs.len(), 2 * n);
            assert_eq!(v.hydraulics.mass_flow_kg_s.len(), 2 * n - 1);
            for i in 1..n {
                assert_eq!(v.hydraulics.mass_flow_kg_s[&format!("tie{i}")], 0.);
            }
            let mut expected = 0.;
            for (i, &p) in anchors.iter().enumerate() {
                let pressure = p - 5. * s.time_s;
                expected += pressure / 200.;
                for id in [format!("a{i}"), format!("b{i}")] {
                    assert!((v.state.pressure_pa_abs[&id] - pressure).abs() <= 0.001);
                }
                let points = &v.state.pipes[&format!("line{i}")];
                assert_eq!(points.len(), 3);
                for (point, flow) in points.iter().zip([4.975, 4.9875, 5.]) {
                    assert!((point.pressure_pa_abs - pressure).abs() <= 0.001);
                    assert!((point.mass_flow_kg_s - flow).abs() <= 1e-9);
                }
            }
            assert!((v.linepack_kg - expected).abs() <= 1e-6);
            assert!((v.net_boundary_mass_kg + 90. * n as f64).abs() <= 1e-6);
            assert!(v.linepack_balance_error_kg.abs() <= 1e-8);
            assert!(v.state.cumulative_balance_error_kg.abs() <= 1e-7);
            stocks.push(v.linepack_kg);
        },
    )
    .unwrap();
    assert!(!series.initial_equilibrium.is_equilibrium);
    assert_eq!(stocks.len(), hours);
    assert_eq!(series.accepted_steps, hours);
    assert_eq!(series.implicit_stages as usize, hours);
    assert_eq!(series.rejected_steps, 0);
    assert!(series.step_reductions.is_empty());
    assert_eq!(series.samples.len(), 1);
    assert_eq!(series.samples[0].time_s, duration);
    stocks
}

#[test]
fn pressures_stay_local_while_inventory_scales_with_the_number_of_copies() {
    for hours in [2, 24] {
        let one = run(&[BASE], hours);
        for n in [2, 8] {
            let total = run(&vec![BASE; n], hours);
            for (mass, reference) in total.iter().zip(&one) {
                assert!((mass - n as f64 * reference).abs() <= 1e-6);
            }
        }
    }
}

#[test]
fn only_the_perturbed_copy_moves_and_a_missing_anchor_is_detected() {
    let pressures = [BASE, BASE + 20_000., BASE];
    let stocks = run(&pressures, 2);
    assert!((stocks[1] - (3. * 14_820. + 100.)).abs() <= 1e-6);
    let (mut network, mut conditions, _) = fixture(&pressures);
    conditions.pressure_pa_abs.remove("a1");
    // The stationary boundary contract requires a reference in each open component.
    let error = network.validate_simulation(&conditions).unwrap_err();
    assert_eq!(error.field, "pressure_pa_abs");
    assert_eq!(error.object, "a1");
    network.elements.retain(|e| e.link().id != "tie1");
    assert_eq!(network.validate().unwrap_err().field, "connectivity");
}
