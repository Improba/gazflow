//! Hydraulic and control checks against prescribed ramps and an active station.
use std::sync::Arc;

use gazflow_core::network::Network;
use gazflow_study::{
    PreparedTransient, TransientInput,
    planning::pilotage::{Request, check, optimize, replan},
};
use serde_json::{Value, json};

fn case() -> (Arc<Network>, TransientInput, Request) {
    let v: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/planning/stock59/case.json"
    ))
    .unwrap();
    (
        Arc::new(serde_json::from_value(v["network"].clone()).unwrap()),
        serde_json::from_value(v["template"].clone()).unwrap(),
        serde_json::from_value(v["request"].clone()).unwrap(),
    )
}

fn withdrawal(input: &TransientInput, index: usize, value: f64) -> TransientInput {
    let mut study = json!(input);
    study["boundary_profiles"]["mass_injection_kg_s"]["C"]["points"][index]["value"] = json!(value);
    serde_json::from_value(study).unwrap()
}

#[test]
fn explicit_target_saturates_the_cheaper_source_and_preserves_history() {
    let (network, input, mut request) = case();
    // Two 1000 m, 0.5 m pipes at 5 MPa, with R=500 and T=300. The initial
    // mass can be fixed independently of the optimizer and hydraulic solver.
    let opening = 2000.0 * std::f64::consts::PI * 0.25_f64.powi(2) * 5e6 / 150_000.0;
    request.target_stock_kg = Some(opening + 120.0);
    // Last 120 s: q_A + q_B must end at 5 kg/s. The weighted unconstrained
    // correction would be (+2.25, +0.75), but q_A cannot exceed 3 kg/s.
    let report = optimize(network.clone(), &input, &request).unwrap();
    let result = &report.trials[report
        .verified
        .unwrap_or_else(|| panic!("{}", json!(report)))];
    assert!((result.values[0] - 3.0).abs() < 1e-6);
    assert!((result.values[1] - 2.0).abs() < 1e-6);
    assert!((result.stock_change_kg.unwrap() - 120.).abs() < request.stock_tolerance_kg);
    assert!(result.stock_error_kg.unwrap().abs() < request.stock_tolerance_kg);
    assert!(result.max_balance_error_kg <= request.balance_tolerance_kg);
    assert!(
        report
            .trials
            .iter()
            .all(|trial| trial.frozen_prefix_sha256 == result.frozen_prefix_sha256)
    );
    for slope in &report.iterations[0].sensitivity_kg_per_si {
        assert!((slope.unwrap() - 60.0).abs() < 1e-5);
    }
    let frozen = report.program.unwrap();
    let mut revised = withdrawal(&frozen, 2, -3.25);
    let next = replan(network.clone(), &frozen, &revised, &request).unwrap();
    let confirmed = &next.trials[next.verified.unwrap_or_else(|| panic!("{}", json!(next)))];
    assert!((confirmed.values[1] - 2.25).abs() < 1e-6);
    assert_eq!(confirmed.frozen_prefix_sha256, result.frozen_prefix_sha256);

    revised = withdrawal(&frozen, 1, -2.25);
    assert!(replan(network.clone(), &frozen, &revised, &request).is_err());
    let prepared = PreparedTransient::prepare(network.clone(), frozen.clone()).unwrap();
    assert!(prepared.with_max_seconds(0.0).is_err());
    let new_grid = prepared.with_max_seconds(5.0).unwrap();
    assert!(replan(network, &frozen, &new_grid, &request).is_err());
}

#[test]
fn unreachable_target_never_exports_the_best_failed_attempt() {
    let (network, input, request) = case();
    let high_demand = withdrawal(&input, 2, -7.0);
    let report = optimize(network, &high_demand, &request).unwrap();
    assert!(report.program.is_none() && report.verified.is_none());
    assert!(report.reason.is_some());
    assert!(
        report
            .trials
            .iter()
            .all(|trial| trial.values.iter().all(|q| *q <= 3.))
    );
    assert!(
        report
            .trials
            .iter()
            .all(|trial| trial.stock_error_kg.is_none_or(|error| error < -59.9))
    );
}

#[test]
fn operating_constraints_are_checked_even_on_unpublished_steps_and_supplied_departures() {
    let (mut network, input, request) = case();
    let mut template = json!(input);
    template["output_mode"] = json!("requested");
    let requested = serde_json::from_value(template).unwrap();
    let reference = check(network.clone(), &requested, &request).unwrap();
    assert!(reference.admissible);
    assert_eq!(reference.accepted_steps, 18);
    assert_eq!(reference.frozen_prefix_steps, 6);
    Arc::make_mut(&mut network).nodes[0]
        .mass_flow_bounds_kg_s
        .min = Some(gazflow_core::units::MassFlow::from_kg_per_second(0.1).unwrap());
    let denied = check(network.clone(), &requested, &request).unwrap();
    assert!(!denied.admissible);
    assert_eq!(denied.flow_margin_kg_s.unwrap().time_s, 0.);
    Arc::make_mut(&mut network).nodes[0]
        .mass_flow_bounds_kg_s
        .min = None;
    Arc::make_mut(&mut network).nodes[2]
        .pressure_bounds_pa_abs
        .min = Some(gazflow_core::units::Pressure::from_pascals(4_999_999.).unwrap());
    let denied = check(network, &requested, &request).unwrap();
    assert!(!denied.admissible);
    let margin = denied.pressure_margin_pa.unwrap();
    assert!(margin.time_s > 0. && margin.value_si < 0.);
}

#[test]
fn stale_and_ambiguous_controls_fail_before_evaluation() {
    let (network, input, mut request) = case();
    assert!(request.program(&input, &[1., f64::NAN]).is_err());
    assert!(request.program(&input, &[]).is_err());
    request.frozen_until_s = 61.;
    assert!(check(network.clone(), &input, &request).is_err());
    request.frozen_until_s = 60.;
    request.controls[1] = request.controls[0].clone();
    assert!(check(network, &input, &request).is_err());
}

fn station_case() -> (Arc<Network>, TransientInput, Request) {
    let network = Arc::new(
        serde_json::from_value(json!({
            "nodes":[
                {"id":"a","kind":"entry","elevation_m":0},
                {"id":"b","kind":"interior","elevation_m":0},
                {"id":"c","kind":"exit","elevation_m":0}
            ],
            "edges":[
                {"kind":"compressor_station","id":"station","from":"a","to":"b"},
                {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":1000,
                 "diameter_m":0.5,"roughness_m":1e-5}
            ]
        }))
        .unwrap(),
    );
    let mut v = json!(case().1);
    v["initial"] = json!({"method":"steady","conditions":{
        "pressure_pa_abs":{"a":5e6},"mass_injection_kg_s":{"c":-2},
        "stations":{"station":{"command":"simplified","configuration_id":"test",
            "model":{"kind":"free"}, "setpoint":{"quantity":"pressure_ratio","value":1.05}}}
    }});
    v["boundary_profiles"] = json!({"pressure_pa_abs":{"a":{"interpolation":"linear","points":[
        {"time_s":0,"value":5e6},{"time_s":60,"value":5e6},{"time_s":180,"value":5001000}
    ]}}});
    let input = serde_json::from_value(v).unwrap();
    let request: Request = serde_json::from_value(json!({
        "frozen_until_s":60, "stock_tolerance_kg":0.001, "balance_tolerance_kg":1e-7, "max_iterations":6,
        "controls":[{"quantity":"pressure_pa_abs","node_id":"a","time_s":180,"min":4.99e6,"max":5.01e6,"weight":1}],
        "station_limits":{"station":{"maximum_power_w":1e5}}
    })).unwrap();
    (network, input, request)
}

#[test]
fn pressure_control_with_active_station_rejects_power_and_unknown_fuel() {
    let (network, input, mut request) = station_case();
    let report = optimize(network.clone(), &input, &request).unwrap();
    let result = &report.trials[report
        .verified
        .unwrap_or_else(|| panic!("{}", json!(report)))];
    assert!((result.values[0] - 5e6).abs() < 1.);
    assert!(result.power_margin_w.as_ref().unwrap().value_si > 0.);
    let program = report.program.unwrap();
    request
        .station_limits
        .get_mut("station")
        .unwrap()
        .maximum_power_w = 100.;
    let low = check(network.clone(), &program, &request).unwrap();
    assert!(!low.admissible && low.power_margin_w.unwrap().value_si < 0.);
    let limit = request.station_limits.get_mut("station").unwrap();
    limit.maximum_power_w = 1e5;
    limit.maximum_fuel_kg_s = Some(0.01);
    let unmodeled = check(network, &program, &request).unwrap();
    assert!(!unmodeled.admissible && unmodeled.reason.unwrap().contains("combustible"));
}

#[test]
fn active_gas_drive_has_a_distinct_fuel_constraint() {
    let (network, input, mut request) = station_case();
    let mut graph = json!(&*network);
    graph["edges"][0]["equipment"] = json!({
        "compressors":[{"id":"unit","kind":"piston","drive_id":"drive",
            "speed_bounds_per_s":{"min":0.1,"max":5.0},"operating_volume_m3":0.1,
            "max_torque_nm":1e7,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
        "drives":[{"id":"drive","kind":"gas_driven_motor","max_power_coefficients":[5e6,0,0],
            "energy_rate_coefficients":[100,2.5,0],"max_power_measurements":[],
            "energy_consumption_measurements":[]}],
        "configurations":[{"id":"one","stages":[{"number":1,"parallel_units":[
            {"compressor_id":"unit","nominal_speed_per_s":0.7}
        ]}]}]
    });
    let network: Arc<Network> = Arc::new(serde_json::from_value(graph).unwrap());
    let mut v = json!(input);
    v["initial"]["conditions"]["stations"]["station"] = json!({
        "command":"in_service","configuration_id":"one","fuel_lhv_j_kg":50e6,
        "setpoint":{"quantity":"pressure_ratio","value":1.1}
    });
    // At steady demand the suction supplies compressor fuel as well as 2 kg/s of product.
    let program = request
        .program(&serde_json::from_value(v).unwrap(), &[5e6])
        .unwrap();
    let shaft_w = 2. * 2200. * 300. * (1.1_f64.powf(500. / 2200.) - 1.) / 0.8;
    let fuel = (100_000. + 2.5 * shaft_w) / 50e6;
    request
        .station_limits
        .get_mut("station")
        .unwrap()
        .maximum_fuel_kg_s = Some(0.01);
    let good = check(network.clone(), &program, &request).unwrap();
    assert!(good.reason.is_none(), "{good:?}");
    assert!((good.fuel_margin_kg_s.unwrap().value_si - (0.01 - fuel)).abs() < 1e-8);
    assert!((good.power_margin_w.unwrap().value_si - (1e5 - shaft_w)).abs() < 0.1);
    request
        .station_limits
        .get_mut("station")
        .unwrap()
        .maximum_fuel_kg_s = Some(0.5 * fuel);
    let denied = check(network, &program, &request).unwrap();
    assert!(!denied.admissible && denied.fuel_margin_kg_s.unwrap().value_si < 0.);
    assert!(denied.power_margin_w.unwrap().value_si > 0.);
}

#[cfg(feature = "c12-prefix")]
#[test]
fn eligible_c12_probes_reuse_six_steps_and_confirmation_is_cold() {
    let (network, input, request) = case();
    let mut graph = json!(&*network);
    graph["edges"].as_array_mut().unwrap().push(json!({
        "kind":"pipe","id":"AB","from":"A","to":"B","length_m":1000,
        "diameter_m":0.5,"roughness_m":1e-5
    }));
    let network: Arc<Network> = Arc::new(serde_json::from_value(graph).unwrap());
    let mut v = json!(input);
    v["initial"]["pipe_profiles"]["AB"] = v["initial"]["pipe_profiles"]["AC"].clone();
    let input = serde_json::from_value(v).unwrap();
    let report = optimize(network.clone(), &input, &request).unwrap();
    let confirmed = &report.trials[report
        .verified
        .unwrap_or_else(|| panic!("{}", json!(report)))];
    assert_eq!(report.prefix_fallbacks, 0);
    // Baseline, first probe and confirmation each perform their own integration.
    assert_eq!(report.prefix_reused_steps, (report.trials.len() - 3) * 6);
    assert!(report.prefix_reused_steps > 0);
    let cold = check(network.clone(), report.program.as_ref().unwrap(), &request).unwrap();
    assert_eq!(cold.trajectory_sha256, confirmed.trajectory_sha256);

    let different = PreparedTransient::prepare(network.clone(), input)
        .unwrap()
        .with_max_seconds(5.)
        .unwrap();
    let finer = optimize(network.clone(), &different, &request).unwrap();
    assert!(finer.verified.is_some());
    assert_eq!(finer.prefix_fallbacks, 0);
    assert_eq!(finer.prefix_reused_steps, (finer.trials.len() - 3) * 12);
    let cold = check(network.clone(), finer.program.as_ref().unwrap(), &request).unwrap();
    assert_eq!(
        cold.trajectory_sha256,
        finer.trials[finer.verified.unwrap()].trajectory_sha256
    );

    // A cold integration happens to land at 50 s. That instant is not a
    // hydraulic knot and the controller must never introduce a new stop.
    let mut unaligned = request;
    unaligned.frozen_until_s = 50.;
    let fallback = optimize(network, &different, &unaligned).unwrap();
    assert!(fallback.verified.is_some());
    assert_eq!(
        (fallback.prefix_reused_steps, fallback.prefix_fallbacks),
        (0, 1)
    );
}

#[test]
fn pressure_caps_on_all_pipe_points_apply_at_departure_and_afterwards() {
    let (network, input, request) = case();
    let mut graph = json!(&*network);
    graph["edges"][0]["pressure_max_pa_abs"] = json!(4.9e6);
    let net = Arc::new(serde_json::from_value(graph.clone()).unwrap());
    let refused = check(net, &input, &request).unwrap();
    assert!(!refused.admissible);
    assert!(refused.reason.unwrap().contains("AC à 0 s"));

    // Only the interior point violates the pipe limit at the supplied departure.
    graph["edges"][0]["pressure_max_pa_abs"] = json!(5.01e6);
    let net = Arc::new(serde_json::from_value(graph).unwrap());
    let mut v = json!(input);
    v["closure"]["max_cell_length_m"] = json!(500.);
    for (id, p) in [("AC", 5.02e6), ("BC", 5e6)] {
        v["initial"]["pipe_profiles"][id]
            .as_array_mut()
            .unwrap()
            .insert(
                1,
                json!({"position_m":500,"pressure_pa_abs":p,"mass_flow_kg_s":0.}),
            );
    }
    let interior = check(net, &serde_json::from_value(v).unwrap(), &request).unwrap();
    assert!(!interior.admissible);
    assert!(interior.reason.unwrap().contains("AC à 0 s"));

    // Only the charging trajectory exceeds this ceiling.
    let mut graph = json!(&*network);
    graph["edges"][0]["pressure_max_pa_abs"] = json!(5.01e6);
    let net = Arc::new(serde_json::from_value(graph).unwrap());
    let charging = request.program(&input, &[2., 2.]).unwrap();
    let after = check(net, &charging, &request).unwrap();
    assert!(!after.admissible);
    let margin = after.pressure_margin_pa.unwrap();
    assert_eq!(margin.object, "AC");
    assert!(margin.time_s > 60. && margin.value_si < 0.);
}

#[test]
fn closed_valve_across_a_station_still_has_a_differential_limit() {
    let (network, input, request) = station_case();
    let mut graph = json!(&*network);
    graph["edges"].as_array_mut().unwrap().push(json!({
        "kind":"valve","id":"isolation","from":"a","to":"b","max_differential_pa":100_000.
    }));
    let mut v = json!(input);
    v["initial"]["conditions"]["closed_elements"] = json!(["isolation"]);
    let net = Arc::new(serde_json::from_value(graph).unwrap());
    let trial = check(net, &serde_json::from_value(v).unwrap(), &request).unwrap();
    assert!(!trial.admissible && trial.reason.unwrap().contains("isolation à 0 s"));
    let margin = trial.pressure_margin_pa.unwrap();
    assert_eq!(margin.object, "isolation");
    assert!(margin.value_si < -149_000.);
}

#[test]
fn converged_regulator_outside_technical_limits_is_rejected() {
    let (network, input, mut request) = station_case();
    request.station_limits.clear();
    let mut graph = json!(&*network);
    graph["edges"][0] = json!({
        "kind":"regulator","id":"reg","from":"a","to":"b",
        "pressure_set_pa_abs":4e6,"limits":{"inlet_min_pressure_pa_abs":6e6}
    });
    let mut v = json!(input);
    v["initial"]["conditions"]["stations"] = json!({});
    let net = Arc::new(serde_json::from_value(graph).unwrap());
    let trial = check(net, &serde_json::from_value(v).unwrap(), &request).unwrap();
    assert!(!trial.admissible, "{trial:?}");
    assert!(trial.reason.unwrap().contains("reg à 0 s"));
}

#[cfg(feature = "c12-prefix")]
#[test]
fn two_pipe_optimization_replays_an_irregular_cut_and_confirms_from_zero() {
    let (network, input, mut request) = case();
    let mut model = json!(input);
    model["duration_s"] = json!(195);
    model["solver_options"]["step_control"]["max_seconds"] = json!(12);
    let profiles = model["boundary_profiles"]["mass_injection_kg_s"]
        .as_object_mut()
        .unwrap();
    for series in profiles.values_mut() {
        series["points"][1]["time_s"] = json!(75);
        series["points"][2]["time_s"] = json!(195);
    }
    request.frozen_until_s = 75.;
    for command in &mut request.controls {
        command.time_s = 195.;
    }
    let input = serde_json::from_value(model).unwrap();
    let report = optimize(network.clone(), &input, &request).unwrap();
    let confirmed = &report.trials[report
        .verified
        .unwrap_or_else(|| panic!("{}", json!(report)))];
    assert_eq!(report.prefix_fallbacks, 0);
    assert_eq!(confirmed.frozen_prefix_steps, 7);
    assert_eq!(report.prefix_reused_steps, (report.trials.len() - 3) * 7);
    assert!(report.prefix_reused_steps > 0);
    let cold = check(network, report.program.as_ref().unwrap(), &request).unwrap();
    assert_eq!(json!(cold), json!(confirmed));
}
