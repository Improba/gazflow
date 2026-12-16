use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::{Eos, IdealGas},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
    thermal::ThermalInput,
    units::{Pressure, Temperature},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}
fn settings() -> ThermalInput {
    ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(t(280.)),
        pipe_ground_temperature_k: Default::default(),
        default_heat_transfer_w_m2_k: Some(0.),
        pipe_heat_transfer_w_m2_k: Default::default(),
        injection_temperature_k: Default::default(),
        max_iterations: 100,
        damping: 0.75,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    }
}
fn solve(
    net: Value,
    conditions: Value,
    thermal: Option<&ThermalInput>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let network: Network = serde_json::from_value(net.clone()).unwrap();
    let demand: SimulationConditions = serde_json::from_value(conditions.clone()).unwrap();
    let gas = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, t(290.));
    hydraulic.friction = Some(PipeFriction::Constant(0.012));
    hydraulic.max_cell_length_m = Some(2500.);
    hydraulic.thermal = thermal;
    let stamp = ModelStamp::new(
        ModelOptions {
            thermal: thermal.is_some(),
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            relative_tolerance: 1e-11,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(conditions, thermal)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    steady::solve(&network, &demand, &hydraulic, None, stamp)
}
fn line() -> (Value, Value) {
    (
        json!({"nodes":[{"id":"s","kind":"entry","elevation_m":0},{"id":"out","kind":"exit","elevation_m":0},{"id":"end","kind":"interior","elevation_m":0}],
    "edges":[{"id":"main","kind":"pipe","from":"out","to":"s","length_m":10000,"diameter_m":0.5,"roughness_m":0.00001,"heat_transfer_w_m2_k":0.8},
    {"id":"idle","kind":"pipe","from":"out","to":"end","length_m":100,"diameter_m":0.5,"roughness_m":0.00001,"heat_transfer_w_m2_k":0.8}]}),
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"out":-10.0}}),
    )
}
#[test]
fn reverse_oriented_line_uses_spatial_mean_for_pressure_and_exponential_for_heat() {
    let (net, bc) = line();
    let mut input = settings();
    input.injection_temperature_k.insert("s".into(), t(320.));
    let case = solve(net.clone(), bc.clone(), Some(&input)).unwrap();
    let v = case.values();
    let field = v.thermal.as_ref().unwrap();
    let ntu = std::f64::consts::PI * 0.5 * 0.8 * 10000. / (10. * 2200.);
    let outlet = 280. + 40. * (-ntu).exp();
    let mean = 280. + 40. * (-(-ntu).exp_m1()) / ntu;
    assert!((field.node_temperature_k["out"].kelvin() - outlet).abs() < 1e-6);
    assert!((field.pipe_outlet_temperature_k["main"].kelvin() - outlet).abs() < 1e-6);
    assert!(
        field.cell_temperature_k["main"].first().unwrap()
            < field.cell_temperature_k["main"].last().unwrap()
    );
    assert!((field.cell_temperature_k["idle"][0].kelvin() - 280.).abs() < 1e-8);
    assert!(field.unconstrained_nodes.contains(&"end".to_owned()));
    let p = Pressure::from_pascals(5e6).unwrap();
    let gas = IdealGas::new(2200.).unwrap();
    let rho = gas
        .evaluate(p, t(mean), &Composition::pure(Component::Methane))
        .unwrap()
        .values
        .density_kg_m3;
    let area = std::f64::consts::PI * 0.5_f64.powi(2) / 4.;
    let expected =
        (5e6_f64.powi(2) - 0.012 * 10000. * 100. * p.pascals() / (rho * 0.5 * area.powi(2))).sqrt();
    assert!(
        (v.pressure_pa_abs["out"] - expected).abs() < 0.01,
        "measured {} expected {} (analytical mean T {}), field {:?}",
        v.pressure_pa_abs["out"],
        expected,
        mean,
        field
    );
    assert!(field.energy.residual_w.abs() < 1e-4, "{:?}", field.energy);
    assert!((field.energy.ground_to_gas_w - 10. * 2200. * (outlet - 320.)).abs() < 1e-4);
    let iso = solve(net, bc, None).unwrap();
    assert!(iso.values().thermal.is_none());
    assert!(iso.values().pressure_pa_abs["out"] > v.pressure_pa_abs["out"]);
}
#[test]
fn two_external_injections_mix_by_mass_enthalpy() {
    let net = json!({"nodes":[{"id":"hot","kind":"entry","elevation_m":0},{"id":"cold","kind":"entry","elevation_m":0},{"id":"junction","kind":"interior","elevation_m":0},{"id":"out","kind":"exit","elevation_m":0}],
      "edges":[{"id":"a","kind":"short_pipe","from":"hot","to":"junction"},{"id":"b","kind":"short_pipe","from":"cold","to":"junction"},{"id":"c","kind":"short_pipe","from":"junction","to":"out"}]});
    let bc = json!({"pressure_pa_abs":{"hot":5e6},"mass_injection_kg_s":{"out":-10.,"cold":7.}});
    let mut input = settings();
    input.injection_temperature_k =
        BTreeMap::from([("cold".into(), t(280.)), ("hot".into(), t(320.))]);
    let sol = solve(net, bc, Some(&input)).unwrap();
    let field = sol.values().thermal.as_ref().unwrap();
    assert!((field.node_temperature_k["out"].kelvin() - 292.).abs() < 1e-8);
    assert!(field.energy.residual_w.abs() / field.energy.injection_w < 1e-10);
}
#[test]
fn incomplete_inputs_and_exhausted_outer_budget_have_no_solution() {
    let (net, bc) = line();
    let mut input = settings();
    assert!(matches!(
        solve(net.clone(), bc.clone(), Some(&input)),
        Err(SolveError::IllPosed { .. })
    ));
    input.injection_temperature_k.insert("s".into(), t(320.));
    input.max_iterations = 1;
    assert!(matches!(
        solve(net, bc, Some(&input)),
        Err(SolveError::NotConverged { .. })
    ));
}

#[test]
fn heating_one_side_of_a_loop_reverses_the_bridge_during_coupling() {
    let edge = |id, from, to, length| {
        json!({"id":id,"kind":"pipe","from":from,"to":to,
        "length_m":length,"diameter_m":0.5,"roughness_m":0.00001,"heat_transfer_w_m2_k":0.})
    };
    let net = json!({"nodes":[{"id":"s","kind":"entry","elevation_m":0.},{"id":"a","kind":"interior","elevation_m":0.},
        {"id":"b","kind":"interior","elevation_m":0.},{"id":"d","kind":"exit","elevation_m":0.}],
        "edges":[edge("sa","s","a",8500.),edge("ad","a","d",10000.),edge("sb","s","b",10000.),
                 edge("bd","b","d",10000.),edge("ab","a","b",25000.)]});
    let bc = json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.}});
    let initial = solve(net.clone(), bc.clone(), None).unwrap();
    let mut input = settings();
    input.damping = 0.5;
    input.injection_temperature_k.insert("s".into(), t(300.));
    for (id, ground) in [("sa", 380.), ("ad", 250.)] {
        input.pipe_heat_transfer_w_m2_k.insert(id.into(), 100.);
        input.pipe_ground_temperature_k.insert(id.into(), t(ground));
    }
    let final_point = solve(net, bc, Some(&input)).unwrap();
    assert!(initial.values().mass_flow_kg_s["ab"] > 0.);
    assert!(final_point.values().mass_flow_kg_s["ab"] < 0.);
    let field = final_point.values().thermal.as_ref().unwrap();
    assert!(
        field.energy.residual_w.abs() / field.energy.injection_w < 1e-8,
        "{:?}",
        field.energy
    );
}

#[test]
fn stagnant_adiabatic_pipe_has_no_outlet_temperature_constraint() {
    let (mut net, bc) = line();
    for edge in net["edges"].as_array_mut().unwrap() {
        edge["heat_transfer_w_m2_k"] = json!(0.);
    }
    let mut input = settings();
    input.ground_temperature_k = None;
    input.injection_temperature_k.insert("s".into(), t(320.));
    let case = solve(net, bc, Some(&input)).unwrap();
    let field = case.values().thermal.as_ref().unwrap();
    assert_eq!(field.unconstrained_pipes, ["idle"]);
    assert!(!field.pipe_outlet_temperature_k.contains_key("idle"));
    assert!((field.node_temperature_k["out"].kelvin() - 320.).abs() < 1e-8);
    assert_eq!(field.energy.ground_to_gas_w, 0.);
}

#[test]
fn active_regulator_at_measured_pressures_reproduces_coolprop_outlet() {
    let n: Network = serde_json::from_value(json!({"nodes":[
        {"id":"s","kind":"entry","elevation_m":0.}, {"id":"out","kind":"exit","elevation_m":0.}],
        "edges":[{"id":"reg","kind":"regulator","from":"s","to":"out","pressure_set_pa_abs":3e6}]}))
    .unwrap();
    let bc: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"s":6e6}, "mass_injection_kg_s":{"out":-1.}
    }))
    .unwrap();
    let mut input = settings();
    input.injection_temperature_k.insert("s".into(), t(300.));
    let eos = gazflow_core::gas::eos::Gerg2008;
    for (component, heos) in [
        (Component::Methane, 287.477023846952),
        (Component::Hydrogen, 300.9778125319734),
    ] {
        let gas = Composition::pure(component);
        let mut config = SteadyConfig::new(&eos, &gas, t(300.));
        config.thermal = Some(&input);
        let stamp = ModelStamp::new(
            ModelOptions {
                thermal: true,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&(&bc, &input, &gas)).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let solution = steady::solve(&n, &bc, &config, None, stamp).unwrap();
        let state = solution.values();
        assert!((state.pressure_pa_abs["out"] - 3e6).abs() < 0.1);
        assert!((state.mass_flow_kg_s["reg"] - 1.).abs() < 1e-8);
        let field = state.thermal.as_ref().unwrap();
        assert!((field.node_temperature_k["out"].kelvin() - heos).abs() < 0.1);
        assert!(field.energy.residual_w.abs() < 1e-6);
    }
}
