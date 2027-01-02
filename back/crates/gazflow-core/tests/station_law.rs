use gazflow_core::{
    elements::{
        complementarity::NcpMethod,
        pipe::IsothermalGas,
        station::law::{
            StationEquation, StationError, StationLaw, StationMode, StationPorts, StationReport,
            StationScales,
        },
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{
        BypassLaw, Element, StationBypassCharacteristic, StationBypassDirection, StationControl,
    },
    units::Temperature,
};
use serde_json::{Value, json};

fn piston(id: &str, drive: &str, displacement: f64) -> Value {
    json!({
        "kind":"piston", "id":id, "drive_id":drive,
        "speed_bounds_per_s":{"min":1.0,"max":30.0},
        "operating_volume_m3":displacement,"max_torque_nm":1e7,
        "max_compression_ratio":4.0,"adiabatic_efficiency":0.8
    })
}

fn drive(id: &str, capacity_kw: f64) -> Value {
    json!({
        "id":id,"kind":"electric_motor","max_power_coefficients":[capacity_kw,0.0,0.0],
        "max_power_measurements":[],"energy_consumption_measurements":[]
    })
}

fn station(
    machines: Vec<Value>,
    drives: Vec<Value>,
    stages: Value,
    limits: Value,
    recycle: bool,
) -> Value {
    json!({
        "kind":"compressor_station","id":"station","from":"a","to":"b",
        "gas_cooler_existing":recycle,"limits":limits,
        "equipment":{"recycle_installed":recycle,"compressors": machines,"drives":drives,
            "configurations":[{"id":"run","stages":stages}]}
    })
}

fn single(capacity_kw: f64, limits: Value, recycle: bool) -> Value {
    station(
        vec![piston("u", "d", 0.1)],
        vec![drive("d", capacity_kw)],
        json!([{"number":1,"parallel_units":[{"compressor_id":"u","nominal_speed_per_s":4.0}]}]),
        limits,
        recycle,
    )
}

fn service(target: f64, efficiency: Value, shaft_settings: Value) -> Value {
    json!({
        "command":"in_service","configuration_id":"run",
        "setpoint":{"quantity":"outlet_pressure_pa_abs","value":target},
        "electric_efficiency":efficiency,"fixed_machine_speed_per_s":shaft_settings
    })
}

fn prepare(element: Value, command: Value) -> Result<StationLaw, StationError> {
    let element: Element = serde_json::from_value(element).unwrap();
    let command: StationControl = serde_json::from_value(command).unwrap();
    StationLaw::prepare(&element, &command, StationScales::new(1e6, 8.0).unwrap())
}

fn ports(p2: f64, m: f64) -> StationPorts<f64> {
    StationPorts {
        p_in_pa_abs: 3e6,
        p_out_pa_abs: p2,
        m_in_kg_s: m,
    }
}

fn gas_report(
    law: &StationLaw,
    ports: StationPorts<f64>,
    partial: &[(&str, f64)],
) -> (Vec<f64>, StationReport) {
    let mut local = law.initial_values(ports);
    for &(id, value) in partial {
        let index = law.unknowns().iter().position(|u| u.id == id).unwrap();
        local[index] = value;
    }
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.0).unwrap();
    let gas = IsothermalGas::new(&eos, &composition, temperature);
    let report = law.report(ports, &local, &gas, 1e-8).unwrap();
    (local, report)
}

fn command_row(
    law: &StationLaw,
    ports: StationPorts<f64>,
    local: &[f64],
    method: NcpMethod,
) -> Vec<f64> {
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.0).unwrap();
    let gas = IsothermalGas::new(&eos, &composition, temperature);
    let mut rows = vec![0.0; local.len() + 1];
    law.evaluate(ports, local, &gas, method, &mut rows).unwrap();
    rows
}

/// Report of a point that satisfies every equation of the law.
fn evaluate(law: &StationLaw, ports: StationPorts<f64>, partial: &[(&str, f64)]) -> StationReport {
    let (local, report) = gas_report(law, ports, partial);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.0).unwrap();
    let gas = IsothermalGas::new(&eos, &composition, temperature);
    for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
        let mut rows = vec![0.0; local.len() + 1];
        let balance = law
            .evaluate(ports, &local, &gas, method, &mut rows)
            .unwrap();
        assert!(rows.iter().all(|v| v.abs() < 1e-8), "{rows:?}");
        close(balance.m_out_kg_s, report.m_out_kg_s);
        close(balance.fuel_kg_s, report.fuel_kg_s);
    }
    report
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-8 * b.abs().max(1.0), "{a} ≠ {b}");
}

#[test]
fn command_limits_keep_distinct_physical_margins_and_tied_caps() {
    let p2 = 3e6 * 1.1_f64.powf(3.5);
    let pressure_command = service(p2, json!({"d":0.95}), json!({}));
    let nominal = prepare(single(10000.0, json!({}), false), pressure_command).unwrap();
    let report = evaluate(&nominal, ports(p2, 8.0), &[]);
    assert_eq!(report.active_equation, StationEquation::Setpoint);
    close(report.machines[0].head_j_kg, 52500.0);
    close(report.machines[0].discharge_temperature_k, 337.5);
    close(report.drives[0].shaft_power_w, 525000.0);
    close(report.drives[0].electrical_input_w, 525000.0 / 0.95);

    let high = service(p2 + 250000.0, json!({"d":0.95}), json!({}));
    let limited = prepare(
        single(525.0, json!({"inlet_min_pressure_pa_abs":3e6}), false),
        high.clone(),
    )
    .unwrap();
    let report = evaluate(&limited, ports(p2, 8.0), &[]);
    assert_eq!(report.mode, StationMode::Compression);
    for limit in [
        StationEquation::MaximumPower,
        StationEquation::MinimumInletPressure,
    ] {
        assert!(report.active_limits.iter().any(|m| m.equation == limit));
    }
    let power = prepare(single(525.0, json!({}), false), high).unwrap();
    assert_eq!(
        evaluate(&power, ports(p2, 8.0), &[]).active_equation,
        StationEquation::MaximumPower
    );
}

#[test]
fn stage_series_propagates_outlet_pressure_and_temperature() {
    let p_mid = 3e6 * 1.1_f64.powf(3.5);
    let p2 = p_mid * 1.05_f64.powf(3.5);
    let t_mid = 337.5;
    let speed2 = 8.0 / (p_mid / (500.0 * t_mid) * 0.1);
    let element = station(
        vec![piston("u1", "d1", 0.1), piston("u2", "d2", 0.1)],
        vec![drive("d1", 10000.0), drive("d2", 10000.0)],
        // Deliberately reverse XML order to exercise the declared stage numbers.
        json!([{"number":2,"parallel_units":[{"compressor_id":"u2"}]},
               {"number":1,"parallel_units":[{"compressor_id":"u1"}]}]),
        json!({}),
        false,
    );
    let command = service(p2, json!({"d1":1.0,"d2":1.0}), json!({"u1":4.0}));
    let law = prepare(element, command).unwrap();
    let p = ports(p2, 8.0);
    let seeds = law.initial_values(p);
    let middle = law
        .unknowns()
        .iter()
        .position(|u| u.id == "stage/1/discharge_pressure")
        .unwrap();
    close(seeds[middle], (3e6 * p2).sqrt());
    let report = evaluate(
        &law,
        p,
        &[
            ("stage/1/discharge_pressure", p_mid),
            ("machine/u2/speed", speed2),
        ],
    );
    close(report.machines[0].outlet_pressure_pa_abs, p_mid);
    close(report.machines[1].inlet_pressure_pa_abs, p_mid);
    close(report.machines[1].inlet_temperature_k, t_mid);
    close(
        report.discharge_temperature_k.unwrap(),
        t_mid * (1.0 + 0.05 / 0.8),
    );
    close(report.m_out_kg_s, 8.0);
}

#[test]
fn parallel_equal_units_share_and_common_shaft_draws_power_once() {
    let p2 = 3e6 * 1.1_f64.powf(3.5);
    let stage =
        json!([{"number":1,"parallel_units":[{"compressor_id":"u1"},{"compressor_id":"u2"}]}]);
    let element = station(
        vec![piston("u1", "d1", 0.1), piston("u2", "d2", 0.1)],
        vec![drive("d1", 10000.0), drive("d2", 10000.0)],
        stage.clone(),
        json!({}),
        false,
    );
    let law = prepare(element, service(p2, json!({"d1":1.0,"d2":1.0}), json!({}))).unwrap();
    let report = evaluate(
        &law,
        ports(p2, 8.0),
        &[("machine/u1/speed", 2.0), ("machine/u2/speed", 2.0)],
    );
    close(report.machines[0].mass_flow_kg_s, 4.0);
    close(report.machines[1].mass_flow_kg_s, 4.0);
    close(report.discharge_temperature_k.unwrap(), 337.5);

    let element = station(
        vec![piston("u1", "d", 0.1), piston("u2", "d", 0.3)],
        vec![drive("d", 10000.0)],
        stage.clone(),
        json!({}),
        false,
    );
    let law = prepare(element, service(p2, json!({"d":0.95}), json!({}))).unwrap();
    let report = evaluate(
        &law,
        ports(p2, 8.0),
        &[
            ("machine/u1/mass_flow", 2.0),
            ("machine/u1/speed", 1.0),
            ("machine/u2/speed", 1.0),
        ],
    );
    close(report.machines[0].mass_flow_kg_s, 2.0);
    close(report.machines[1].mass_flow_kg_s, 6.0);
    assert_eq!(report.drives.len(), 1);
    close(report.drives[0].shaft_power_w, 525000.0);

    let twins = station(
        vec![piston("u1", "d", 0.1), piston("u2", "d", 0.1)],
        vec![drive("d", 10000.0)],
        stage.clone(),
        json!({}),
        false,
    );
    let law = prepare(twins, service(p2, json!({"d":1.0}), json!({}))).unwrap();
    let report = evaluate(
        &law,
        ports(p2, 8.0),
        &[("machine/u1/speed", 2.0), ("machine/u2/speed", 2.0)],
    );
    close(report.machines[0].mass_flow_kg_s, 4.0);
    close(report.machines[1].mass_flow_kg_s, 4.0);
    close(report.drives[0].shaft_power_w, 525000.0);

    let element = station(
        vec![piston("u1", "d1", 0.1), piston("u2", "d2", 0.3)],
        vec![drive("d1", 10000.0), drive("d2", 10000.0)],
        stage,
        json!({}),
        false,
    );
    assert!(matches!(
        prepare(element, service(p2, json!({"d1":1.0,"d2":1.0}), json!({}))),
        Err(StationError::UndeterminedLoadSharing(_))
    ));
}

#[test]
fn declared_recycle_adds_internal_flow_without_changing_the_ports() {
    let p2 = 3e6 * 1.1_f64.powf(3.5);
    let mut command = service(p2, json!({"d":1.0}), json!({}));
    command["cooler_setpoint_k"] = json!(300.0);
    let law = prepare(single(10000.0, json!({}), true), command).unwrap();
    let report = evaluate(
        &law,
        ports(p2, 1.0),
        &[
            ("machine/u/speed", 1.0),
            ("recycle/mass_flow", 1.0),
            ("recycle/suction_temperature", 300.0),
        ],
    );
    assert_eq!(report.mode, StationMode::Recycling);
    close(report.m_in_kg_s, 1.0);
    close(report.m_out_kg_s, 1.0);
    close(report.recycle_kg_s, 1.0);
    close(report.machines[0].mass_flow_kg_s, 2.0);
    close(report.drives[0].shaft_power_w, 131250.0);
    assert!(
        report
            .active_limits
            .iter()
            .any(|m| m.equation == StationEquation::MinimumSpeed)
    );

    let law = prepare(
        single(10000.0, json!({}), false),
        service(p2, json!({"d":1.0}), json!({})),
    )
    .unwrap();
    let report = evaluate(&law, ports(p2, 1.0), &[("machine/u/speed", 0.5)]);
    assert_eq!(report.mode, StationMode::OutsideEnvelope);
    assert!(
        report
            .violated_limits
            .iter()
            .any(|m| m.equation == StationEquation::MinimumSpeed)
    );
}

#[test]
fn terminal_resistors_apply_only_to_the_compression_path() {
    let limits = json!({"internal_bypass_required":true,
        "inlet_loss":{"pressure_loss_pa":200000.0},"outlet_loss":{"pressure_loss_pa":100000.0}});
    let element = single(10000.0, limits, false);
    let bypass = prepare(element.clone(), json!({"command":"forced_bypass"})).unwrap();
    let report = evaluate(&bypass, ports(3e6, 8.0), &[]);
    assert_eq!(report.mode, StationMode::Bypass);
    assert!(report.machines.is_empty());
    assert_eq!(
        evaluate(&bypass, ports(3e6, 0.0), &[]).mode,
        StationMode::BypassCoincident
    );
    let p2 = 2.8e6 * 1.1_f64.powf(3.5) - 100000.0;
    let law = prepare(element, service(p2, json!({"d":1.0}), json!({}))).unwrap();
    let report = evaluate(
        &law,
        ports(p2, 8.0),
        &[("machine/u/speed", 8.0 / (2.8e6 / 150000.0 * 0.1))],
    );
    close(report.machines[0].inlet_pressure_pa_abs, 2.8e6);
    close(report.machines[0].outlet_pressure_pa_abs, p2 + 100000.0);
}

fn synthetic_turbo() -> Value {
    // At 240 rpm the synthetic map yields 10 + 0.01·240 kJ/kg.
    json!({
        "kind":"turbo","id":"u","drive_id":"d",
        "speed_bounds_per_s":{"min":1.0,"max":20.0},
        "head_coefficients":[10.0,0.01,0.0,0.0,0.0,0.0,0.0,0.0,0.0],
        "efficiency_coefficients":[0.8,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0],
        "surge_coefficients":[100.0,0.0,0.0],"choke_coefficients":[0.0,0.0,0.0],
        "characteristic":[],"surge_line":[]
    })
}

#[test]
fn turbo_speed_and_chart_head_close_the_station_row() {
    let element = station(
        vec![synthetic_turbo()],
        vec![drive("d", 10000.0)],
        json!([{"number":1,"parallel_units":[{"compressor_id":"u","nominal_speed_per_s":4.0}]}]),
        json!({}),
        false,
    );
    let exponent = 500.0 / 1750.0;
    let p2 = 3e6 * (1.0_f64 + exponent * 12400.0 / 150000.0).powf(1.0 / exponent);
    let law = prepare(element, service(p2, json!({"d":1.0}), json!({}))).unwrap();
    let report = evaluate(&law, ports(p2, 8.0), &[]);
    assert_eq!(report.active_equation, StationEquation::Setpoint);
    close(report.machines[0].head_j_kg, 12400.0);
    close(report.machines[0].speed_per_s, 4.0);
    close(report.drives[0].shaft_power_w, 124000.0);
}

#[test]
fn bypass_law_is_independent_of_catalogue_and_preserves_wire_names() {
    for (relation, wire, min, zero_mode) in [
        (
            BypassLaw::CheckValve,
            "native_check_valve",
            0.0,
            StationMode::BypassCoincident,
        ),
        (
            BypassLaw::OpenValve,
            "gas_lib_open_valve",
            -50.0,
            StationMode::Bypass,
        ),
    ] {
        let characteristic = StationBypassCharacteristic::from(relation);
        assert_eq!(json!(characteristic), json!(wire));
        let stored: StationBypassCharacteristic = serde_json::from_value(json!(wire)).unwrap();
        assert_eq!(stored.law(), relation);
        let mut element = single(10000.0, json!({"internal_bypass_required":true}), false);
        element["mass_flow_bounds_kg_s"] = json!({"min": -50.0, "max": 80.0});
        element["equipment"]["bypass_characteristic"] = json!(characteristic);
        let law = prepare(element, json!({"command":"forced_bypass"})).unwrap();
        assert_eq!(law.bypass_bounds_kg_s(), [Some(min), Some(80.0)]);
        assert_eq!(evaluate(&law, ports(3e6, 0.0), &[]).mode, zero_mode);
        assert_eq!(
            evaluate(&law, ports(3e6, 3.0), &[]).mode,
            StationMode::Bypass
        );
    }
}

fn with_gaslib_bypass(mut element: Value) -> Value {
    element["equipment"]["bypass_characteristic"] = json!("gas_lib_open_valve");
    element["mass_flow_bounds_kg_s"] = json!({"min": -50.0, "max": 80.0});
    element
}

#[test]
fn gaslib_bypass_reports_the_signed_flow_and_obeys_explicit_direction() {
    let element = with_gaslib_bypass(single(
        10000.0,
        json!({"internal_bypass_required":true}),
        false,
    ));
    let command = json!({"command":"forced_bypass"});
    let law = prepare(element.clone(), command.clone()).unwrap();
    assert_eq!(law.bypass_bounds_kg_s(), [Some(-50.0), Some(80.0)]);
    for flow in [-23.31, 0.0, 50.0] {
        let report = evaluate(&law, ports(3e6, flow), &[]);
        assert_eq!(
            report.bypass_characteristic,
            StationBypassCharacteristic::GasLibOpenValve
        );
        assert_eq!(report.mode, StationMode::Bypass);
        assert_eq!(report.active_equation, StationEquation::BypassPressure);
        close(report.m_in_kg_s, flow);
        close(report.m_out_kg_s, flow);
        close(report.fuel_kg_s, 0.0);
        assert!(report.drives.is_empty());
    }
    let limit = evaluate(&law, ports(3e6, -51.0), &[]);
    assert_eq!(limit.mode, StationMode::OutsideEnvelope);
    assert_eq!(
        limit.violated_limits[0].equation,
        StationEquation::MinimumInletFlow
    );
    close(limit.violated_limits[0].value_si, -1.0);

    let forward = prepare(element.clone(), command.clone())
        .unwrap()
        .with_bypass_direction(Some(StationBypassDirection::Forward));
    assert_eq!(forward.bypass_bounds_kg_s(), [Some(0.0), Some(80.0)]);
    let reverse = evaluate(&forward, ports(3e6, -23.31), &[]);
    assert_eq!(reverse.mode, StationMode::OutsideEnvelope);
    assert_eq!(
        reverse.bypass_direction,
        Some(StationBypassDirection::Forward)
    );
    assert_eq!(
        reverse.violated_limits[0].equation,
        StationEquation::MinimumInletFlow
    );
    close(reverse.violated_limits[0].value_si, -23.31);
    assert_eq!(
        evaluate(&forward, ports(3e6, 0.0), &[]).mode,
        StationMode::Bypass
    );

    let backward = prepare(element.clone(), command)
        .unwrap()
        .with_bypass_direction(Some(StationBypassDirection::Backward));
    assert_eq!(backward.bypass_bounds_kg_s(), [Some(-50.0), Some(0.0)]);
    let positive = evaluate(&backward, ports(3e6, 1.0), &[]);
    assert_eq!(positive.mode, StationMode::OutsideEnvelope);
    assert_eq!(
        positive.violated_limits[0].equation,
        StationEquation::MaximumInletFlow
    );

    let below_suction = service(2.9e6, json!({"d":1.0}), json!({}));
    let automatic = prepare(element, below_suction).unwrap();
    let reverse = evaluate(&automatic, ports(3e6, -23.31), &[]);
    assert_eq!(reverse.mode, StationMode::Bypass);
    close(reverse.m_out_kg_s, -23.31);
    assert!(reverse.drives.is_empty());
}

/// `OutsideEnvelope` of a bypass is a verdict on its link flow bound, not another law: on
/// either side of the bound the residuals and their derivatives with respect to both port
/// pressures and the inlet flow are identical (`10-organes-pilotes.md`, section 4.1).
#[test]
fn a_gaslib_bypass_has_the_same_residual_and_jacobian_on_both_sides_of_its_flow_bound() {
    use gazflow_core::real::{Dual, Real};
    let element = with_gaslib_bypass(single(
        10000.0,
        json!({"internal_bypass_required":true}),
        false,
    ));
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(300.0).unwrap();
    let gas = IsothermalGas::new(&eos, &composition, temperature);
    for direction in [Some(StationBypassDirection::Forward), None] {
        let law = prepare(element.clone(), json!({"command":"forced_bypass"}))
            .unwrap()
            .with_bypass_direction(direction);
        let lower = law.bypass_bounds_kg_s()[0].unwrap();
        let rows = |m: f64, p_out: f64, method: NcpMethod| {
            let ports = StationPorts {
                p_in_pa_abs: Dual::<3>::variable(3e6, 0),
                p_out_pa_abs: Dual::<3>::variable(p_out, 1),
                m_in_kg_s: Dual::<3>::variable(m, 2),
            };
            let local: Vec<_> = law
                .initial_values(StationPorts {
                    p_in_pa_abs: 3e6,
                    p_out_pa_abs: p_out,
                    m_in_kg_s: m,
                })
                .into_iter()
                .map(Dual::<3>::from_f64)
                .collect();
            let mut rows = vec![Dual::<3>::from_f64(0.0); local.len() + 1];
            law.evaluate(ports, &local, &gas, method, &mut rows).unwrap();
            rows.iter()
                .map(|r| (r.value(), *r.gradient()))
                .collect::<Vec<_>>()
        };
        for (p_out, step) in [(3e6, 1e-6), (3e6 + 50.0, 1e-6), (3e6, 1.0)] {
            for method in [NcpMethod::Min, NcpMethod::FischerBurmeister] {
                let below = rows(lower - step, p_out, method);
                let above = rows(lower + step, p_out, method);
                assert_eq!(below, above, "{direction:?} {p_out} {step} {method:?}");
            }
            let (_, inside) = gas_report(&law, ports(3e6, lower + step), &[]);
            let (_, outside) = gas_report(&law, ports(3e6, lower - step), &[]);
            assert_eq!(inside.mode, StationMode::Bypass);
            assert_eq!(outside.mode, StationMode::OutsideEnvelope);
            assert_eq!(inside.active_equation, outside.active_equation);
            assert_eq!(
                outside.violated_limits[0].equation,
                StationEquation::MinimumInletFlow
            );
        }
    }
}

#[test]
fn gaslib_active_compression_still_refuses_reverse_flow() {
    let element = with_gaslib_bypass(station(
        vec![synthetic_turbo()],
        vec![drive("d", 10000.0)],
        json!([{"number":1,"parallel_units":[{"compressor_id":"u","nominal_speed_per_s":4.0}]}]),
        json!({"internal_bypass_required":true}),
        false,
    ));
    let exponent = 500.0 / 1750.0;
    let p2 = 3e6 * (1.0_f64 + exponent * 12400.0 / 150000.0).powf(1.0 / exponent);
    let law = prepare(element, service(p2, json!({"d":1.0}), json!({})))
        .unwrap()
        .with_bypass_direction(Some(StationBypassDirection::Backward));
    let forward = evaluate(&law, ports(p2, 8.0), &[]);
    assert_eq!(forward.mode, StationMode::Compression);
    // A reverse flow is reported outside the envelope and is no longer a root of the
    // command row 0 <= m ⟂ -c >= 0: the row is max(c, -m) = 23.31 / 8 > 0 with c = 0.
    let reverse_ports = ports(p2, -23.31);
    let (local, reverse) = gas_report(&law, reverse_ports, &[]);
    assert_eq!(reverse.mode, StationMode::OutsideEnvelope);
    assert!(
        reverse
            .violated_limits
            .iter()
            .any(|m| m.equation == StationEquation::NonnegativeMachineFlow)
    );
    let row = command_row(&law, reverse_ports, &local, NcpMethod::Min);
    close(row[0], 23.31 / 8.0);
    assert!(command_row(&law, reverse_ports, &local, NcpMethod::FischerBurmeister)[0] > 1.0);
}

#[test]
fn active_power_limit_row_differentiates_the_actual_pressure_response() {
    use gazflow_core::real::{Dual, Real};
    let p2 = 3e6 * (1. + 25_000. / 525_000_f64).powf(3.5);
    let law = prepare(
        single(250., json!({}), false),
        service(4.5e6, json!({"d":0.95}), json!({})),
    )
    .unwrap();
    let at = ports(p2, 8.);
    let local = law.initial_values(at);
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.).unwrap());
    assert_eq!(
        law.report(at, &local, &gas, 1e-8).unwrap().active_equation,
        StationEquation::MaximumPower
    );
    let seed = StationPorts {
        p_in_pa_abs: Dual::<1>::from_f64(at.p_in_pa_abs),
        p_out_pa_abs: Dual::variable(p2, 0),
        m_in_kg_s: Dual::from_f64(8.),
    };
    let dual_local: Vec<_> = local.iter().map(|&v| Dual::from_f64(v)).collect();
    let mut jac = vec![Dual::from_f64(0.); local.len() + 1];
    law.evaluate(seed, &dual_local, &gas, NcpMethod::Min, &mut jac)
        .unwrap();
    let row = |p| {
        let mut residual = vec![0.; local.len() + 1];
        law.evaluate(ports(p, 8.), &local, &gas, NcpMethod::Min, &mut residual)
            .unwrap();
        residual[0]
    };
    let slope = (row(p2 + 1.) - row(p2 - 1.)) / 2.;
    assert!(slope.abs() > 1e-10);
    assert!((jac[0].gradient()[0] / slope - 1.).abs() < 1e-6);
}

#[test]
fn command_row_is_a_complementarity_between_delivered_flow_and_the_smallest_margin() {
    // Setpoint 4 MPa on a 3 MPa suction. Scales: 1 MPa and 8 kg/s.
    let law = prepare(
        single(10000.0, json!({"inlet_min_pressure_pa_abs":2e6}), false),
        service(4e6, json!({"d":1.0}), json!({})),
    )
    .unwrap();
    // Network holds b at 5 MPa: margin -1 MPa. No flow: closed, limit named, no violation.
    let closed = evaluate(&law, ports(5e6, 0.0), &[]);
    assert_eq!(closed.mode, StationMode::Stopped);
    assert_eq!(closed.active_equation, StationEquation::Setpoint);
    assert!(closed.violated_limits.is_empty(), "{:?}", closed.violated_limits);
    assert!(closed.machines.is_empty() && closed.drives.is_empty());
    close(closed.active_limits[0].value_si, -1e6);
    // Positive flow against the same margin is not a root: row = -min(m, -c) = -0.25.
    let (local, positive) = gas_report(&law, ports(5e6, 2.0), &[]);
    assert_eq!(positive.mode, StationMode::OutsideEnvelope);
    close(command_row(&law, ports(5e6, 2.0), &local, NcpMethod::Min)[0], -0.25);
    // Reachable setpoint with no flow is not a root either: the station does not close.
    let (local, idle) = gas_report(&law, ports(3.5e6, 0.0), &[]);
    assert_ne!(idle.mode, StationMode::Stopped);
    close(command_row(&law, ports(3.5e6, 0.0), &local, NcpMethod::Min)[0], 0.5);
}

#[test]
fn drive_power_curve_is_not_evaluated_at_zero_piston_speed() {
    // Q1 = V n: zero flow gives n = 0, where the maximum shaft power curve is undefined.
    let p2 = 3e6 * 1.1_f64.powf(3.5);
    let law = prepare(
        single(10000.0, json!({}), false),
        service(p2, json!({"d":1.0}), json!({})),
    )
    .unwrap();
    let (_, report) = gas_report(&law, ports(p2, 0.0), &[("machine/u/speed", 0.0)]);
    assert_eq!(report.drives[0].shaft_power_w, 0.0);
    assert_eq!(report.drives[0].maximum_shaft_power_w, None);
}

fn simplified_generic() -> Value {
    json!({
        "command": "simplified", "configuration_id": "curve",
        "model": {"kind": "generic", "adiabatic_efficiency": 0.8, "envelope": [
            {"ratio": 1.0, "min_kg_s": 1., "max_kg_s": 16., "max_power_w": 2e6},
            {"ratio": 2.0, "min_kg_s": 3., "max_kg_s": 8., "max_power_w": 1e6}
        ]},
        "setpoint": {"quantity":"outlet_pressure_pa_abs", "value": 4.5e6}
    })
}

fn bare_station() -> Value {
    json!({"kind":"compressor_station", "id":"cs", "from":"a", "to":"b"})
}

#[test]
fn b06_generic_envelope_interpolates_flow_and_shaft_power_without_a_catalogue() {
    let law = prepare(bare_station(), simplified_generic()).unwrap();
    let report = evaluate(&law, ports(4.5e6, 10.), &[]);
    let head = 1750. * 300. * (1.5_f64.powf(500. / 1750.) - 1.);
    let power = 10. * head / 0.8;
    let margin = |eq| {
        report
            .margins
            .iter()
            .find(|m| m.equation == eq)
            .unwrap()
            .value_si
    };
    close(margin(StationEquation::MaximumInletFlow), 2.);
    close(margin(StationEquation::MinimumInletFlow), 8.);
    close(margin(StationEquation::MaximumPower), 1.5e6 - power);
    close(
        report.discharge_temperature_k.unwrap(),
        300. + head / (0.8 * 1750.),
    );
    close(
        json!(report)["simplified_point"]["shaft_power_w"]
            .as_f64()
            .unwrap(),
        power,
    );
    assert!(report.machines.is_empty() && report.drives.is_empty());
    assert_eq!(report.mode, StationMode::Compression);
    let mut over = simplified_generic();
    over["setpoint"]["value"] = json!(6.6e6);
    let capped = prepare(bare_station(), over).unwrap();
    let saturated = evaluate(&capped, ports(6e6, 5.), &[]);
    assert_eq!(saturated.active_equation, StationEquation::MaximumRatio);
    let (_, outside) = gas_report(&capped, ports(6.6e6, 5.), &[]);
    assert_eq!(outside.mode, StationMode::OutsideEnvelope);
    assert!(
        outside
            .violated_limits
            .iter()
            .any(|m| m.equation == StationEquation::MaximumRatio)
    );
    assert_eq!(
        gas_report(&law, ports(4.5e6, 1.), &[]).1.mode,
        StationMode::OutsideEnvelope
    );
}

#[test]
fn b06_generic_refuses_bad_tables_and_unsupported_commands() {
    for (pointer, value) in [
        ("/model/adiabatic_efficiency", json!(1.01)),
        ("/model/adiabatic_efficiency", json!(0.)),
        ("/model/envelope/0/ratio", json!(1.1)),
        ("/model/envelope/1/ratio", json!(1.0)),
        ("/model/envelope/0/min_kg_s", json!(-0.1)),
        ("/model/envelope/1/max_kg_s", json!(2.9)),
        ("/model/envelope/0/max_power_w", json!(0.)),
        ("/model/envelope", json!([])),
        (
            "/setpoint",
            json!({"quantity":"speed_per_s","machine_id":"X","value":2.}),
        ),
    ] {
        let mut command = simplified_generic();
        *command.pointer_mut(pointer).unwrap() = value;
        assert!(prepare(bare_station(), command).is_err(), "{pointer}");
    }
}
