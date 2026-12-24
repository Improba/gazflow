//! Compressor-station sentinels through the production network solver.

use gazflow_core::{
    elements::{
        friction::PipeFriction,
        station::law::{StationEquation, StationMode},
    },
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{SteadyConfig, SteadyResult, solve},
    units::Temperature,
};
use serde_json::{Value, json};

fn station(equipment: Value, bypass: bool) -> Value {
    json!({
        "kind": "compressor_station", "id": "station", "from": "a", "to": "b",
        "limits": {"internal_bypass_required": bypass},
        "equipment": equipment
    })
}

fn short_pipe() -> Value {
    json!({"kind": "short_pipe", "id": "outside", "from": "a", "to": "b"})
}

fn piston_equipment() -> Value {
    json!({
        "compressors": [{
            "kind": "piston", "id": "unit", "drive_id": "drive",
            "speed_bounds_per_s": {"min": 1.0, "max": 8.0},
            "operating_volume_m3": 0.1, "max_torque_nm": 1e6,
            "max_compression_ratio": 2.0, "adiabatic_efficiency": 0.8
        }],
        "drives": [{
            "kind": "electric_motor", "id": "drive",
            "max_power_coefficients": [1e4,0,0], "max_power_measurements": [], "energy_consumption_measurements": []
        }],
        "configurations": [{
            "id": "one",
            "stages": [{"number":1, "parallel_units": [{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
        }]
    })
}

fn service(discharge_pa: f64) -> Value {
    json!({
        "command": "in_service",
        "configuration_id": "one",
        "setpoint": {"quantity":"outlet_pressure_pa_abs","value":discharge_pa},
        "electric_efficiency": {"drive": 0.95}
    })
}

fn run(
    elements: Vec<Value>,
    pressures: Value,
    injections: Value,
    command: Value,
) -> Result<Solution<SteadyResult>, SolveError> {
    run_with_nodes(&["a", "b"], elements, pressures, injections, command)
}

fn run_with_nodes(
    nodes: &[&str],
    elements: Vec<Value>,
    pressures: Value,
    injections: Value,
    command: Value,
) -> Result<Solution<SteadyResult>, SolveError> {
    run_with_directions(nodes, elements, pressures, injections, command, json!({}))
}

fn run_with_directions(
    nodes: &[&str],
    elements: Vec<Value>,
    pressures: Value,
    injections: Value,
    command: Value,
    bypass_directions: Value,
) -> Result<Solution<SteadyResult>, SolveError> {
    run_configured(
        nodes,
        elements,
        pressures,
        injections,
        command,
        bypass_directions,
        None,
    )
}

fn run_configured(
    nodes: &[&str],
    elements: Vec<Value>,
    pressures: Value,
    injections: Value,
    command: Value,
    bypass_directions: Value,
    quality: Option<&QualityInput>,
) -> Result<Solution<SteadyResult>, SolveError> {
    let nodes: Vec<_> = nodes
        .iter()
        .map(|id| json!({"id":id, "kind":"interior", "elevation_m":0.0}))
        .collect();
    let n: Network = serde_json::from_value(json!({
        "nodes": nodes,
        "edges": elements
    }))
    .unwrap();
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": pressures,
        "mass_injection_kg_s": injections,
        "stations": {"station": command},
        "bypass_directions": bypass_directions
    }))
    .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            quality: quality.is_some(),
            ..ModelOptions::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(&c, quality)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    config.friction = Some(PipeFriction::Constant(0.02));
    config.quality = quality;
    solve(&n, &c, &config, None, stamp)
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-8 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

#[test]
fn stopped_station_keeps_both_network_pressures_and_zero_flow() {
    let solution = run(
        vec![station(Value::Null, false)],
        json!({"a":3e6,"b":4e6}),
        json!({}),
        json!({"command":"stopped"}),
    )
    .unwrap();
    let result = solution.values();
    close(result.pressure_pa_abs["a"], 3e6);
    close(result.pressure_pa_abs["b"], 4e6);
    close(result.mass_flow_kg_s["station"], 0.0);
    close(result.net_injection_kg_s["a"], 0.0);
    close(result.net_injection_kg_s["b"], 0.0);
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Stopped);
    close(station.m_in_kg_s, 0.0);
    close(station.m_out_kg_s, 0.0);
    close(station.fuel_kg_s, 0.0);
    assert!(station.machines.is_empty());
}

#[test]
fn forced_bypass_delivers_forward_at_equal_pressure() {
    let solution = run(
        vec![station(Value::Null, true)],
        json!({"a":3e6}),
        json!({"b":-2.0}),
        json!({"command":"forced_bypass"}),
    )
    .unwrap();
    let result = solution.values();
    close(result.pressure_pa_abs["b"], 3e6);
    close(result.mass_flow_kg_s["station"], 2.0);
    close(result.net_injection_kg_s["a"], 2.0);
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Bypass);
    assert_eq!(station.active_equation, StationEquation::BypassPressure);
    close(station.m_in_kg_s, 2.0);
    close(station.m_out_kg_s, 2.0);
    close(station.fuel_kg_s, 0.0);
}

#[test]
fn forced_bypass_blocks_reverse_pressure_difference() {
    let solution = run(
        vec![station(Value::Null, true)],
        json!({"a":3e6,"b":4e6}),
        json!({}),
        json!({"command":"forced_bypass"}),
    )
    .unwrap();
    let result = solution.values();
    close(result.pressure_pa_abs["b"], 4e6);
    close(result.mass_flow_kg_s["station"], 0.0);
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::BypassClosed);
    assert_eq!(station.active_equation, StationEquation::BypassClosed);
    close(station.m_in_kg_s, 0.0);
    close(station.m_out_kg_s, 0.0);
}

#[test]
fn external_lossless_path_reveals_indeterminate_bypass_circulation() {
    let result = run(
        vec![station(Value::Null, true), short_pipe()],
        json!({"a":3e6}),
        json!({"b":-2.0}),
        json!({"command":"forced_bypass"}),
    );
    let error = result.unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("circulation"),
        "{reason}"
    );
}

#[test]
fn external_lossless_path_prevents_compression_in_same_group() {
    let result = run(
        vec![station(piston_equipment(), false), short_pipe()],
        json!({"a":3e6}),
        json!({"b":-2.0}),
        service(4e6),
    );
    let error = result.unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("contracted"),
        "{reason}"
    );
}

#[test]
fn machine_candidate_enforces_discharge_setpoint_and_both_nodal_balances() {
    let discharge_pa = 3e6 * 1.1_f64.powf(3.5);
    let solution = run(
        vec![station(piston_equipment(), false)],
        json!({"a":3e6}),
        json!({"b":-8.0}),
        service(discharge_pa),
    )
    .unwrap();
    let result = solution.values();
    close(result.pressure_pa_abs["b"], discharge_pa);
    close(result.mass_flow_kg_s["station"], 8.0);
    close(result.net_injection_kg_s["a"], 8.0);
    close(result.net_injection_kg_s["b"], -8.0);
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Compression);
    assert_eq!(station.active_equation, StationEquation::Setpoint);
    close(station.m_in_kg_s, 8.0);
    close(station.m_out_kg_s, 8.0);
    close(station.fuel_kg_s, 0.0);
    let machine = &station.machines[0];
    close(machine.speed_per_s, 4.0);
    close(machine.head_j_kg, 52_500.0);
    close(machine.shaft_power_w, 525_000.0);
    close(machine.discharge_temperature_k, 337.5);
}

#[test]
fn equality_of_two_fixed_port_pressures_cannot_determine_a_lossless_bypass_flow() {
    let result = run(
        vec![station(Value::Null, true)],
        json!({"a":3e6,"b":3e6}),
        json!({}),
        json!({"command":"forced_bypass"}),
    );
    let error = result.unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("indeterminate"),
        "{reason}"
    );
}

#[test]
fn station_uses_bypass_when_discharge_setpoint_is_below_suction() {
    let solution = run(
        vec![station(piston_equipment(), true)],
        json!({"a":3e6}),
        json!({"b":-2.0}),
        service(2e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    close(result.pressure_pa_abs["b"], 3e6);
    close(station.m_in_kg_s, 2.0);
    close(station.m_out_kg_s, 2.0);
    assert_eq!(station.mode, StationMode::Bypass);
    assert!(station.machines.is_empty());
    assert!(station.drives.is_empty());
}

#[test]
fn drive_power_limit_replaces_unreachable_discharge_setpoint() {
    let mut recipe = piston_equipment();
    recipe["drives"][0]["max_power_coefficients"] = json!([250.0, 0, 0]);
    let solution = run(
        vec![station(recipe, false)],
        json!({"a":3e6}),
        json!({"b":-8.0}),
        service(4.5e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Compression);
    assert_eq!(station.active_equation, StationEquation::MaximumPower);
    close(station.machines[0].head_j_kg, 25_000.0);
    close(station.machines[0].shaft_power_w, 250_000.0);
    close(
        result.pressure_pa_abs["b"],
        3e6 * (1.0_f64 + 25_000.0 / 525_000.0).powf(3.5),
    );
}

#[test]
fn station_fuel_closes_both_port_balances_through_contracted_edges() {
    for external in [false, true] {
        let mut recipe = piston_equipment();
        recipe["drives"][0]["kind"] = json!("gas_driven_motor");
        recipe["drives"][0]["energy_rate_coefficients"] = json!([1_000.0, 0, 0]);
        let mut machine = station(recipe, false);
        if external {
            machine["fuel_gas_node"] = json!("f");
        }
        let mut command = service(3e6 * 1.1_f64.powf(3.5));
        command
            .as_object_mut()
            .unwrap()
            .remove("electric_efficiency");
        command["fuel_lhv_j_kg"] = json!(50e6);
        let solution = run_with_nodes(
            &["source", "a", "b", "delivery", "f"],
            vec![
                json!({"kind":"short_pipe","id":"feed","from":"source","to":"a"}),
                machine,
                json!({"kind":"short_pipe","id":"delivery_link","from":"b","to":"delivery"}),
            ],
            json!({"source":3e6,"f":3e6}),
            json!({"delivery":-8.0}),
            command,
        )
        .unwrap();
        let result = solution.values();
        let station = &result.compressor_stations["station"];
        let fuel = 1e6 / 50e6;
        close(station.fuel_kg_s, fuel);
        close(station.m_out_kg_s, 8.0);
        let expected_inlet = if external { 8.0 } else { 8.0 + fuel };
        close(station.m_in_kg_s, expected_inlet);
        close(result.mass_flow_kg_s["feed"], expected_inlet);
        close(result.mass_flow_kg_s["delivery_link"], 8.0);
        close(result.net_injection_kg_s["source"], expected_inlet);
        close(
            result.net_injection_kg_s["f"],
            if external { fuel } else { 0.0 },
        );
        close(result.net_injection_kg_s.values().sum::<f64>(), fuel);
    }
}

#[test]
fn external_path_can_carry_demand_when_compression_is_stopped_below_suction() {
    let solution = run(
        vec![station(piston_equipment(), false), short_pipe()],
        json!({"a":3e6}),
        json!({"b":-2.0}),
        service(2.5e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(station.active_equation, StationEquation::BelowSuction);
    assert_eq!(station.mode, StationMode::Stopped);
    close(result.pressure_pa_abs["b"], 3e6);
    close(station.m_in_kg_s, 0.0);
    close(station.m_out_kg_s, 0.0);
    close(result.mass_flow_kg_s["outside"], 2.0);
}

#[test]
fn series_parallel_station_solves_beyond_one_local_dual_block() {
    let mut recipe = piston_equipment();
    let unit = recipe["compressors"][0].clone();
    let drive = recipe["drives"][0].clone();
    let first_outlet_pressure = 3.3e6;
    let first_outlet_temperature = 300.0 * (1.0 + (1.1_f64.powf(2.0 / 7.0) - 1.0) / 0.8);
    let density_at_second_stage = first_outlet_pressure / (500.0 * first_outlet_temperature);
    let mut stages = [vec![], vec![]];
    let mut compressors = Vec::new();
    let mut drives = Vec::new();
    let mut efficiencies = serde_json::Map::new();
    for index in 0..6 {
        let id = format!("piston_{index}");
        let drive_id = format!("drive_{index}");
        let mut unit = unit.clone();
        let mut drive = drive.clone();
        unit["id"] = json!(id);
        unit["drive_id"] = json!(drive_id);
        unit["operating_volume_m3"] = json!(if index == 5 {
            8.0 / (4.0 * density_at_second_stage)
        } else {
            0.02
        });
        drive["id"] = json!(drive_id);
        stages[usize::from(index == 5)].push(json!({
            "compressor_id": id, "nominal_speed_per_s":4.0
        }));
        compressors.push(unit);
        drives.push(drive);
        efficiencies.insert(drive_id, json!(0.95));
    }
    recipe["compressors"] = json!(compressors);
    recipe["drives"] = json!(drives);
    recipe["configurations"][0]["stages"] = json!([
        {"number":1,"parallel_units":stages[0]},
        {"number":2,"parallel_units":stages[1]}
    ]);
    let mut command = service(3.9e6);
    command["fixed_machine_speed_per_s"] = json!({"piston_5":4.0});
    command["electric_efficiency"] = json!(efficiencies);
    let solution = run(
        vec![station(recipe, false)],
        json!({"a":3e6}),
        json!({"b":-8.0}),
        command,
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Compression);
    assert_eq!(station.active_equation, StationEquation::Setpoint);
    close(result.pressure_pa_abs["b"], 3.9e6);
    assert_eq!(station.machines.len(), 6);
    for unit in &station.machines[..5] {
        assert_eq!(unit.stage, 1);
        close(unit.mass_flow_kg_s, 1.6);
        close(unit.speed_per_s, 4.0);
        close(unit.outlet_pressure_pa_abs, first_outlet_pressure);
    }
    let final_stage = &station.machines[5];
    assert_eq!(final_stage.stage, 2);
    close(final_stage.mass_flow_kg_s, 8.0);
    close(final_stage.inlet_pressure_pa_abs, first_outlet_pressure);
    close(final_stage.inlet_temperature_k, first_outlet_temperature);
    close(final_stage.speed_per_s, 4.0);
}

#[test]
fn minimum_suction_pressure_sets_flow_through_an_upstream_pipe() {
    let source_pa = 4.5e6_f64;
    let minimum_suction_pa = 3.0e6_f64;
    let diameter_m = 0.25_f64;
    let area_m2 = std::f64::consts::FRAC_PI_4 * diameter_m.powi(2);
    // Horizontal isothermal ideal pipe: p0² - p1² = f L R T m²/(D A²).
    let length_m = (source_pa.powi(2) - minimum_suction_pa.powi(2)) * diameter_m * area_m2.powi(2)
        / (0.02 * 500.0 * 300.0 * 8.0_f64.powi(2));
    let mut machine = station(piston_equipment(), false);
    machine["limits"]["inlet_min_pressure_pa_abs"] = json!(minimum_suction_pa);
    let solution = run_with_nodes(
        &["source", "a", "b"],
        vec![
            json!({"kind":"pipe","id":"feed","from":"source","to":"a","length_m":length_m,
                   "diameter_m":diameter_m,"roughness_m":0.0}),
            machine,
        ],
        json!({"source":source_pa,"b":4e6}),
        json!({}),
        service(5e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(
        station.active_equation,
        StationEquation::MinimumInletPressure
    );
    assert_eq!(station.mode, StationMode::Compression);
    close(result.pressure_pa_abs["a"], minimum_suction_pa);
    close(result.mass_flow_kg_s["feed"], 8.0);
    close(station.m_in_kg_s, 8.0);
    close(station.m_out_kg_s, 8.0);
}

#[test]
fn coincident_opposing_check_paths_do_not_certify_an_arbitrary_zero_circulation() {
    let candidate = run(
        vec![
            station(Value::Null, true),
            json!({"kind":"check_valve","id":"return","from":"b","to":"a"}),
        ],
        json!({"a":3e6}),
        json!({}),
        json!({"command":"forced_bypass"}),
    );
    let error = candidate.unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("return") && reason.contains("circulation"),
        "{reason}"
    );
}

#[test]
fn single_bypass_at_zero_flow_and_equal_pressure_is_coincident() {
    let solution = run(
        vec![station(Value::Null, true)],
        json!({"a":3e6}),
        json!({}),
        json!({"command":"forced_bypass"}),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::BypassCoincident);
    close(station.m_in_kg_s, 0.0);
    close(station.m_out_kg_s, 0.0);
    close(result.pressure_pa_abs["b"], 3e6);
    assert!(result.floating_pressure_anchors_pa_abs.contains_key("b"));
}

fn gaslib_bypass(lower: f64) -> Value {
    let mut equipment = piston_equipment();
    equipment["bypass_characteristic"] = json!("gas_lib_open_valve");
    let mut element = station(equipment, true);
    element["mass_flow_bounds_kg_s"] = json!({"min":lower,"max":40.0});
    element
}

#[test]
fn gaslib_open_valve_carries_reverse_flow_in_forced_and_automatic_bypass() {
    for command in [json!({"command":"forced_bypass"}), service(2.5e6)] {
        let solution = run_with_directions(
            &["a", "b"],
            vec![gaslib_bypass(-30.0)],
            json!({"a":3e6}),
            json!({"b":23.31}),
            command,
            json!({"station":"backward"}),
        )
        .unwrap();
        let result = solution.values();
        let bypass = &result.compressor_stations["station"];
        assert_eq!(bypass.mode, StationMode::Bypass);
        close(result.pressure_pa_abs["b"], 3e6);
        close(bypass.m_in_kg_s, -23.31);
        close(bypass.m_out_kg_s, -23.31);
        close(bypass.fuel_kg_s, 0.0);
        close(result.net_injection_kg_s["a"], -23.31);
        assert!(bypass.machines.is_empty());
    }
}

#[test]
fn native_check_valve_still_refuses_reverse_flow_despite_signed_link_bounds() {
    let mut native = station(piston_equipment(), true);
    native["mass_flow_bounds_kg_s"] = json!({"min":-30.0,"max":40.0});
    let result = run(
        vec![native],
        json!({"a":3e6}),
        json!({"b":23.31}),
        json!({"command":"forced_bypass"}),
    );
    assert!(
        matches!(result, Err(SolveError::NotConverged { .. })),
        "{result:?}"
    );
}

#[test]
fn gaslib_bypass_direction_or_link_bound_can_disallow_reverse_flow() {
    for (lower, direction) in [(-30.0, "forward"), (-20.0, "backward")] {
        let candidate = run_with_directions(
            &["a", "b"],
            vec![gaslib_bypass(lower)],
            json!({"a":3e6}),
            json!({"b":23.31}),
            json!({"command":"forced_bypass"}),
            json!({"station":direction}),
        )
        .unwrap();
        let station = &candidate.values().compressor_stations["station"];
        assert_eq!(station.mode, StationMode::OutsideEnvelope);
        assert!(
            station
                .violated_limits
                .iter()
                .any(|m| m.equation == StationEquation::MinimumInletFlow)
        );
    }
}

#[test]
fn gaslib_bypass_with_conflicting_fixed_port_pressures_cannot_behave_as_a_clapet() {
    let result = run(
        vec![gaslib_bypass(-30.0)],
        json!({"a":3e6,"b":4e6}),
        json!({}),
        json!({"command":"forced_bypass"}),
    );
    let error = result.unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("equal port pressures"),
        "{reason}"
    );
}

#[test]
fn reverse_cdf_selection_does_not_reverse_the_compression_branch() {
    let discharge_pa = 3e6 * 1.1_f64.powf(3.5);
    let solution = run_with_directions(
        &["a", "b"],
        vec![gaslib_bypass(-30.0)],
        json!({"a":3e6}),
        json!({"b":-8.0}),
        service(discharge_pa),
        json!({"station":"backward"}),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Compression);
    close(result.pressure_pa_abs["b"], discharge_pa);
    close(station.m_in_kg_s, 8.0);
    close(station.m_out_kg_s, 8.0);
}

#[test]
fn signed_bypass_circulation_depends_on_actual_cdf_directions() {
    let candidate = |direction| {
        run_with_directions(
            &["a", "b"],
            vec![
                gaslib_bypass(-30.0),
                json!({"kind":"check_valve","id":"parallel","from":"a","to":"b"}),
            ],
            json!({"a":3e6}),
            json!({}),
            json!({"command":"forced_bypass"}),
            json!({"station":direction}),
        )
    };
    let forward = candidate("forward").unwrap();
    close(forward.values().mass_flow_kg_s["station"], 0.0);
    close(forward.values().mass_flow_kg_s["parallel"], 0.0);
    let error = candidate("backward").unwrap_err();
    assert!(matches!(error, SolveError::IllPosed { .. }), "{error:?}");
    let reason = error.to_string();
    assert!(
        reason.contains("station") && reason.contains("parallel") && reason.contains("circulation"),
        "{reason}"
    );
}

#[test]
fn compressor_and_outlet_cooler_deliver_measured_enthalpy_to_downstream_node() {
    let mut equipment = station(piston_equipment(), false);
    equipment["gas_cooler_existing"] = json!(true);
    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0.}, {"id":"b","kind":"exit","elevation_m":0.}],
        "edges": [equipment]
    })).unwrap();
    let temp = Temperature::from_kelvin(300.).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let input = serde_json::from_value(json!({"injection_temperature_k":{"a":300.},
        "max_iterations":60,"damping":0.8,"temperature_tolerance_k":1e-8,"pressure_tolerance_pa":1e-3})).unwrap();
    let mut config = SteadyConfig::new(&eos, &gas, temp);
    config.thermal = Some(&input);
    for (cooler, expected_out) in [(None, 337.5), (Some(310.), 310.)] {
        let mut command = service(3e6 * 1.1_f64.powf(3.5));
        command["cooler_setpoint_k"] = json!(cooler);
        let bc: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":3e6}, "mass_injection_kg_s":{"b":-8.},
            "stations":{"station":command}
        }))
        .unwrap();
        let stamp = ModelStamp::new(
            ModelOptions {
                thermal: true,
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&(&bc, &input)).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let result = solve(&network, &bc, &config, None, stamp).unwrap();
        let v = result.values();
        let thermal = v.thermal.as_ref().unwrap();
        close(thermal.node_temperature_k["b"].kelvin(), expected_out);
        close(
            v.compressor_stations["station"].machines[0].discharge_temperature_k,
            337.5,
        );
        close(
            thermal.energy.station_to_gas_w,
            8. * 1750. * (expected_out - 300.),
        );
        assert!(thermal.energy.residual_w.abs() < 1e-4);
    }
}

#[test]
fn real_gas_station_gives_the_gas_its_shaft_power() {
    // Station audit, point 1: 50 → 70 bar at 15 °C, η = 0.8, natural gas, GERG-2008.
    // The energy handed to the thermal transport must equal the shaft power.
    use gazflow_core::gas::eos::Gerg2008;
    let equipment = station(piston_equipment(), false);
    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0.}, {"id":"b","kind":"exit","elevation_m":0.}],
        "edges": [equipment]
    }))
    .unwrap();
    let t1 = 288.15;
    let temp = Temperature::from_kelvin(t1).unwrap();
    let gas = {
        use Component::*;
        Composition::from_components([
            (Methane, 0.89),
            (Nitrogen, 0.02),
            (CarbonDioxide, 0.015),
            (Ethane, 0.065),
            (Propane, 0.01),
        ])
        .unwrap()
    };
    let input = serde_json::from_value(json!({"injection_temperature_k":{"a":t1},
        "max_iterations":60,"damping":0.8,"temperature_tolerance_k":1e-8,"pressure_tolerance_pa":1e-3}))
    .unwrap();
    let mut config = SteadyConfig::new(&Gerg2008, &gas, temp);
    config.thermal = Some(&input);
    let bc: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":5e6}, "mass_injection_kg_s":{"b":-8.},
        "stations":{"station":service(7e6)}
    }))
    .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            thermal: true,
            eos: EosModel::Gerg2008,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(&bc, &input)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let result = solve(&network, &bc, &config, None, stamp).unwrap();
    let v = result.values();
    let thermal = v.thermal.as_ref().unwrap();
    let machine = &v.compressor_stations["station"].machines[0];
    // The former closed form T₁[1 + (rᵉ − 1)/η] gave 319.95 K and 13.8 % more energy.
    assert!(
        (machine.discharge_temperature_k - 317.17).abs() < 0.1,
        "{}",
        machine.discharge_temperature_k
    );
    let shaft = machine.shaft_power_w;
    assert!(
        (thermal.energy.station_to_gas_w / shaft - 1.).abs() < 5e-3,
        "{} {shaft}",
        thermal.energy.station_to_gas_w
    );
    assert!(thermal.energy.residual_w.abs() < 1e-3 * shaft);
}

#[test]
fn station_fuel_uses_the_local_suction_or_external_recipe_without_an_override() {
    // ISO 6976:2016 Annex D, PCS of pure gases and latent heat of water at 0 °C.
    // CH4 makes two water molecules per molecule of fuel; H2 makes one.
    let methane_pci = (892.92 - 2.0 * 45.064) * 1e3;
    let hydrogen_pci = (286.64 - 45.064) * 1e3;
    let (methane_m, hydrogen_m) = (0.016_042_46, 0.002_015_88);
    let suction_h2 = 0.20;
    let suction_pci = ((1.0 - suction_h2) * methane_pci + suction_h2 * hydrogen_pci)
        / ((1.0 - suction_h2) * methane_m + suction_h2 * hydrogen_m);
    let source = Composition::methane_hydrogen(suction_h2).unwrap();
    let pure_hydrogen = Composition::pure(Component::Hydrogen);

    for external in [false, true] {
        let mut recipe = piston_equipment();
        recipe["drives"][0]["kind"] = json!("gas_driven_motor");
        recipe["drives"][0]["energy_rate_coefficients"] = json!([1_000.0, 0, 0]);
        let mut machine = station(recipe, false);
        if external {
            machine["fuel_gas_node"] = json!("f");
        }
        let mut command = service(3e6 * 1.1_f64.powf(3.5));
        command
            .as_object_mut()
            .unwrap()
            .remove("electric_efficiency");
        let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
        quality.injection_composition =
            [("source".into(), source), ("f".into(), pure_hydrogen)].into();
        let solution = run_configured(
            &["source", "a", "b", "delivery", "f"],
            vec![
                json!({"kind":"short_pipe","id":"feed","from":"source","to":"a"}),
                machine,
                json!({"kind":"short_pipe","id":"delivery_link","from":"b","to":"delivery"}),
            ],
            json!({"source":3e6,"f":3e6}),
            json!({"delivery":-8.0}),
            command,
            json!({}),
            Some(&quality),
        )
        .unwrap();
        let result = solution.values();
        let station = &result.compressor_stations["station"];
        let pci = if external {
            hydrogen_pci / hydrogen_m
        } else {
            suction_pci
        };
        let fuel = 1e6 / pci;
        assert!((station.fuel_kg_s / fuel - 1.0).abs() < 1e-10);
        close(station.m_out_kg_s, 8.0);
        close(station.m_in_kg_s, if external { 8.0 } else { 8.0 + fuel });
        close(
            result.net_injection_kg_s["f"],
            if external { fuel } else { 0.0 },
        );
        assert_eq!(station.fuel_node_id.as_deref(), external.then_some("f"));
        let field = result.quality.as_ref().unwrap();
        close(
            field.node_properties["delivery"].hydrogen_mole_fraction,
            suction_h2,
        );
        assert!(field.max_relative_component_imbalance <= 1e-10);
    }
}

fn downstream_pipe(length_m: f64) -> Value {
    json!({"kind":"pipe","id":"downstream","from":"b","to":"c","length_m":length_m,
           "diameter_m":0.25,"roughness_m":0.0})
}

#[test]
fn reachable_discharge_setpoint_keeps_pressures_and_power_through_a_downstream_pipe() {
    // Non-regression of the in-service branch of the closing law. Horizontal isothermal
    // ideal pipe: p_b² - p_c² = f L R T m²/(D A²). L is sized so that m = 8 kg/s with
    // p_b = 4 MPa (the setpoint) and p_c = 3.6 MPa.
    let (discharge_pa, delivery_pa) = (4e6_f64, 3.6e6_f64);
    let area_m2 = std::f64::consts::FRAC_PI_4 * 0.25_f64.powi(2);
    let length_m = (discharge_pa.powi(2) - delivery_pa.powi(2)) * 0.25 * area_m2.powi(2)
        / (0.02 * 500.0 * 300.0 * 8.0_f64.powi(2));
    let solution = run_with_nodes(
        &["a", "b", "c"],
        vec![station(piston_equipment(), false), downstream_pipe(length_m)],
        json!({"a":3e6,"c":delivery_pa}),
        json!({}),
        service(discharge_pa),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    close(result.pressure_pa_abs["b"], discharge_pa);
    close(result.mass_flow_kg_s["downstream"], 8.0);
    close(station.m_in_kg_s, 8.0);
    assert_eq!(station.mode, StationMode::Compression);
    assert_eq!(station.active_equation, StationEquation::Setpoint);
    // H = 3.5 R T [(p2/p1)^(2/7) - 1], P = m H / eta with eta = 0.8.
    let head = 3.5 * 500.0 * 300.0 * ((4.0_f64 / 3.0).powf(2.0 / 7.0) - 1.0);
    close(station.machines[0].head_j_kg, head);
    close(station.machines[0].shaft_power_w, 8.0 * head / 0.8);
    close(station.machines[0].speed_per_s, 4.0);
}

#[test]
fn unreachable_discharge_setpoint_closes_the_station_instead_of_reversing_the_flow() {
    // a is held at 3 MPa, the setpoint asks 4 MPa at b, but c holds b at 5 MPa through a pipe.
    // Compression cannot lower p_b. In service the old law gave p_b = 4 MPa and a flow
    // c -> b -> a through the station. The only root now is the closed station: no flow,
    // p_b = p_c = 5 MPa, setpoint margin 4 - 5 = -1 MPa named as the limit in cause.
    let solution = run_with_nodes(
        &["a", "b", "c"],
        vec![station(piston_equipment(), false), downstream_pipe(1000.0)],
        json!({"a":3e6,"c":5e6}),
        json!({}),
        service(4e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert!(result.mass_flow_kg_s["station"].abs() < 1e-9);
    assert!(result.mass_flow_kg_s["downstream"].abs() < 1e-9);
    close(result.pressure_pa_abs["a"], 3e6);
    close(result.pressure_pa_abs["b"], 5e6);
    assert_eq!(station.mode, StationMode::Stopped);
    assert_eq!(station.active_equation, StationEquation::Setpoint);
    assert!(station.violated_limits.is_empty(), "{:?}", station.violated_limits);
    assert!(
        station
            .active_limits
            .iter()
            .any(|m| m.equation == StationEquation::Setpoint && m.value_si < 0.0)
    );
    assert!(station.machines.is_empty() && station.drives.is_empty());
    close(station.fuel_kg_s, 0.0);
    close(station.m_out_kg_s, 0.0);
}

#[test]
fn suction_pressure_below_its_minimum_closes_the_station_with_a_named_limit() {
    // p_a = 2.5 MPa is under the 3 MPa minimum suction pressure: the margin p_a - 3 MPa is
    // a negative constant, no operating point has a zero margin. The station is closed and
    // p_b follows c (4 MPa) with no flow, instead of a failed convergence.
    let mut machine = station(piston_equipment(), false);
    machine["limits"]["inlet_min_pressure_pa_abs"] = json!(3e6);
    let solution = run_with_nodes(
        &["a", "b", "c"],
        vec![machine, downstream_pipe(1000.0)],
        json!({"a":2.5e6,"c":4e6}),
        json!({}),
        service(5e6),
    )
    .unwrap();
    let result = solution.values();
    let station = &result.compressor_stations["station"];
    assert!(result.mass_flow_kg_s["station"].abs() < 1e-9);
    close(result.pressure_pa_abs["b"], 4e6);
    assert_eq!(station.mode, StationMode::Stopped);
    assert_eq!(station.active_equation, StationEquation::MinimumInletPressure);
    let limit = station
        .active_limits
        .iter()
        .find(|m| m.equation == StationEquation::MinimumInletPressure)
        .unwrap();
    close(limit.value_si, -0.5e6);
}

#[test]
fn maximum_discharge_below_suction_never_throttles_with_a_negative_head() {
    // The maximum discharge pressure (2 MPa) is below the suction (3 MPa): any in-service
    // point would throttle with a negative head. Without bypass the station is closed and
    // p_b = p_c = 1.5 MPa. With a native bypass it passes the flow without loss: p_b = p_a.
    let build = |bypass| {
        let mut machine = station(piston_equipment(), bypass);
        machine["limits"]["outlet_max_pressure_pa_abs"] = json!(2e6);
        run_with_nodes(
            &["a", "b", "c"],
            vec![machine, downstream_pipe(1000.0)],
            json!({"a":3e6,"c":1.5e6}),
            json!({}),
            service(5e6),
        )
        .unwrap()
    };
    let closed = build(false);
    let station = &closed.values().compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Stopped);
    assert_eq!(station.active_equation, StationEquation::BelowSuction);
    assert!(closed.values().mass_flow_kg_s["station"].abs() < 1e-9);
    // The merit function stops at a relative 1e-8 on p², i.e. about 1e-8 on p_b.
    assert!((closed.values().pressure_pa_abs["b"] - 1.5e6).abs() <= 1e-7 * 1.5e6);
    let bypassed = build(true);
    let station = &bypassed.values().compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Bypass);
    close(bypassed.values().pressure_pa_abs["b"], 3e6);
    assert!(bypassed.values().mass_flow_kg_s["station"] > 0.0);
}

#[test]
fn drive_power_limit_is_not_evaluated_on_a_closed_piston_at_zero_speed() {
    // With Q1 = V n, zero flow means n = 0, where the maximum shaft power curve is not
    // defined. A closed station must not turn this into a hard parameter error.
    let mut recipe = piston_equipment();
    recipe["drives"][0]["kind"] = json!("gas_driven_motor");
    recipe["drives"][0]["energy_rate_coefficients"] = json!([1_000.0, 0, 0]);
    let mut command = service(4e6);
    command.as_object_mut().unwrap().remove("electric_efficiency");
    command["fuel_lhv_j_kg"] = json!(50e6);
    let solution = run_with_nodes(
        &["a", "b", "c"],
        vec![station(recipe, false), downstream_pipe(1000.0)],
        json!({"a":3e6,"c":5e6}),
        json!({}),
        command,
    )
    .unwrap();
    let station = &solution.values().compressor_stations["station"];
    assert_eq!(station.mode, StationMode::Stopped);
    close(station.fuel_kg_s, 0.0);
    close(station.m_in_kg_s, 0.0);
}
