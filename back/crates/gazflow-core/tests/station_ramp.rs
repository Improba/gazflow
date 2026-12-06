//! Start and stop of a compressor station by ramp (lot 3D of the Simone parity plan; section 5.3
//! and case C8 of `10-organes-pilotes.md`).
//!
//! The unit tests check the setpoint margin of the four pressure and flow setpoints at
//! `ramp_fraction` absent, one, one half and zero. The transient test runs C8 with the imposed
//! 60 s step, the reference mode for cases with a mode change.

use gazflow_core::{
    elements::{
        friction::PipeFriction,
        pipe::IsothermalGas,
        station::law::{
            StationEquation, StationLaw, StationMode, StationPorts, StationReport, StationScales,
        },
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network, SimulationConditions, StationControl},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::{Value, json};

const BAR: f64 = 1e5;
const CHI: f64 = 500.0 * 300.0;

// ---------------------------------------------------------------------------------------------
// Unit: setpoint margin at `ramp_fraction`
// ---------------------------------------------------------------------------------------------

fn element() -> Element {
    serde_json::from_value(json!({
        "kind":"compressor_station","id":"station","from":"a","to":"b",
        "gas_cooler_existing":false,"limits":{},
        "equipment":{"recycle_installed":false,
            "compressors":[{"kind":"piston","id":"u","drive_id":"d",
                "speed_bounds_per_s":{"min":1.0,"max":30.0},
                "operating_volume_m3":0.1,"max_torque_nm":1e7,
                "max_compression_ratio":4.0,"adiabatic_efficiency":0.8}],
            "drives":[{"id":"d","kind":"electric_motor","max_power_coefficients":[1e4,0.0,0.0],
                "max_power_measurements":[],"energy_consumption_measurements":[]}],
            "configurations":[{"id":"run","stages":[
                {"number":1,"parallel_units":[{"compressor_id":"u","nominal_speed_per_s":4.0}]}]}]}
    }))
    .unwrap()
}

fn command(setpoint: Value, ramp: Option<f64>) -> Value {
    let mut service = json!({
        "command":"in_service","configuration_id":"run","setpoint":setpoint,
        "electric_efficiency":{"d":1.0}
    });
    if let Some(w) = ramp {
        service["ramp_fraction"] = json!(w);
    }
    service
}

fn law(setpoint: Value, ramp: Option<f64>) -> StationLaw {
    let command: StationControl = serde_json::from_value(command(setpoint, ramp)).unwrap();
    StationLaw::prepare(&element(), &command, StationScales::new(1e6, 8.0).unwrap()).unwrap()
}

fn report(law: &StationLaw, ports: StationPorts<f64>) -> StationReport {
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    law.report(ports, &law.initial_values(ports), &gas, 1e-8).unwrap()
}

fn setpoint_margin(law: &StationLaw, ports: StationPorts<f64>) -> f64 {
    report(law, ports)
        .margins
        .iter()
        .find(|m| m.equation == StationEquation::Setpoint)
        .expect("setpoint margin")
        .value_si
}

fn ports(p_in: f64, p_out: f64, m: f64) -> StationPorts<f64> {
    StationPorts { p_in_pa_abs: p_in, p_out_pa_abs: p_out, m_in_kg_s: m }
}

/// The four setpoints with `p1 = 30 bar`, `p2 = 36 bar`, `m = 5 kg/s` and the margin the table of
/// section 5.3 gives at `w = 1/2` and `w = 0`.
fn table() -> Vec<(&'static str, Value, f64, f64)> {
    let (p1, p2) = (30.0 * BAR, 36.0 * BAR);
    vec![
        (
            "outlet",
            json!({"quantity":"outlet_pressure_pa_abs","value":40.0 * BAR}),
            p1 + 0.5 * (40.0 * BAR - p1) - p2,
            p1 - p2,
        ),
        (
            "ratio",
            json!({"quantity":"pressure_ratio","value":1.4}),
            (1.0 + 0.5 * 0.4) * p1 - p2,
            p1 - p2,
        ),
        (
            "inlet",
            json!({"quantity":"inlet_pressure_pa_abs","value":28.0 * BAR}),
            p1 - (p2 + 0.5 * (28.0 * BAR - p2)),
            p1 - p2,
        ),
        (
            "flow",
            json!({"quantity":"inlet_mass_flow_kg_s","value":12.0}),
            0.5 * 12.0 - 5.0,
            -5.0,
        ),
    ]
}

fn at(label: &str) -> StationPorts<f64> {
    let _ = label;
    ports(30.0 * BAR, 36.0 * BAR, 5.0)
}

#[test]
fn full_ramp_fraction_is_bit_identical_to_the_absent_field() {
    for (label, setpoint, ..) in table() {
        let absent = setpoint_margin(&law(setpoint.clone(), None), at(label));
        let one = setpoint_margin(&law(setpoint, Some(1.0)), at(label));
        assert_eq!(absent.to_bits(), one.to_bits(), "{label}: {absent} vs {one}");
    }
}

#[test]
fn half_ramp_gives_the_margins_of_the_table() {
    for (label, setpoint, half, _) in table() {
        let margin = setpoint_margin(&law(setpoint, Some(0.5)), at(label));
        assert!((margin - half).abs() <= 1e-9 * half.abs().max(1.0), "{label}: {margin} vs {half}");
    }
}

#[test]
fn zero_ramp_closes_the_station_cleanly_when_the_outlet_is_above_the_suction() {
    for (label, setpoint, _, zero) in table() {
        let margin = setpoint_margin(&law(setpoint.clone(), Some(0.0)), at(label));
        assert!((margin - zero).abs() <= 1e-9 * zero.abs().max(1.0), "{label}: {margin} vs {zero}");
        assert!(margin < 0.0, "{label}: the margin must be negative, got {margin}");
    }
    // No flow, outlet above the suction: complementarity gives a stopped station with the
    // setpoint (here the pressure-type one) named as the active equation.
    for (label, setpoint, ..) in table().into_iter().filter(|(l, ..)| *l != "flow") {
        let closed = report(&law(setpoint, Some(0.0)), ports(30.0 * BAR, 36.0 * BAR, 0.0));
        assert_eq!(closed.mode, StationMode::Stopped, "{label}");
        assert!(closed.violated_limits.is_empty(), "{label}: {:?}", closed.violated_limits);
    }
}

#[test]
fn zero_ramp_with_equal_pressures_is_a_boundary_not_a_closure() {
    // p2 = p1: the margin is exactly zero, the station neither closes nor is negative. Documented
    // in section 5.3: the point is a boundary of the closure rule.
    let setpoint = json!({"quantity":"outlet_pressure_pa_abs","value":40.0 * BAR});
    let margin = setpoint_margin(&law(setpoint, Some(0.0)), ports(30.0 * BAR, 30.0 * BAR, 0.0));
    assert_eq!(margin, 0.0);
}

#[test]
fn the_ramp_fraction_is_validated() {
    let validate = |setpoint: Value, ramp: Option<f64>| {
        let command: StationControl = serde_json::from_value(command(setpoint, None)).unwrap();
        let StationControl::InService(mut service) = command else { unreachable!() };
        service.ramp_fraction = ramp;
        StationControl::InService(service).validate("station", &element())
    };
    let outlet = json!({"quantity":"outlet_pressure_pa_abs","value":40.0 * BAR});
    for ok in [None, Some(0.0), Some(0.5), Some(1.0)] {
        assert!(validate(outlet.clone(), ok).is_ok(), "{ok:?}");
    }
    for bad in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
        let error = validate(outlet.clone(), Some(bad)).unwrap_err();
        assert!(error.to_string().contains("ramp_fraction"), "{bad}: {error}");
    }
    let speed = json!({"quantity":"speed_per_s","machine_id":"u","value":4.0});
    assert!(validate(speed.clone(), None).is_ok());
    for w in [0.0, 0.5, 1.0] {
        let error = validate(speed.clone(), Some(w)).unwrap_err();
        assert!(error.to_string().contains("ramp_fraction"), "{w}: {error}");
    }
}

#[test]
fn the_field_is_omitted_when_absent_and_read_back_when_declared() {
    let setpoint = json!({"quantity":"outlet_pressure_pa_abs","value":40.0 * BAR});
    let absent: StationControl = serde_json::from_value(command(setpoint.clone(), None)).unwrap();
    assert!(serde_json::to_value(&absent).unwrap().get("ramp_fraction").is_none());
    let declared: StationControl = serde_json::from_value(command(setpoint, Some(0.25))).unwrap();
    assert_eq!(serde_json::to_value(&declared).unwrap()["ramp_fraction"], json!(0.25));
}

// ---------------------------------------------------------------------------------------------
// Transient: C8
// ---------------------------------------------------------------------------------------------

/// `K = chi lambda L / (D A^2)` of the `b -> c` pipe, `p_b^2 - p_c^2 = K m^2`.
fn pipe_constant() -> f64 {
    let (length, diameter) = (10_000.0, 0.5);
    let area = std::f64::consts::PI * diameter * diameter / 4.0;
    CHI * 0.02 * length / (diameter * area * area)
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind": "compressor_station", "id": "station", "from": "a", "to": "b",
             "gas_cooler_existing": true,
             "limits": {"internal_bypass_required": false, "outlet_max_pressure_pa_abs": 45.0 * BAR},
             "equipment": {
                "recycle_installed": true,
                "compressors": [{
                    "kind": "piston", "id": "unit", "drive_id": "drive",
                    "speed_bounds_per_s": {"min": 0.5, "max": 8.0},
                    "operating_volume_m3": 0.5, "max_torque_nm": 1e7,
                    "max_compression_ratio": 2.0, "adiabatic_efficiency": 0.8
                }],
                "drives": [{
                    "kind": "electric_motor", "id": "drive",
                    "max_power_coefficients": [5e6, 0, 0],
                    "max_power_measurements": [], "energy_consumption_measurements": []
                }],
                "configurations": [{
                    "id": "one",
                    "stages": [{"number":1, "parallel_units": [{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]
                }]
             }},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":10_000.0,
             "diameter_m":0.5,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

/// `command`: `None` for the stopped station, `Some(w)` for the station in service at `w`.
fn conditions(command: Option<f64>) -> SimulationConditions {
    let station = match command {
        None => json!({"command": "stopped"}),
        Some(w) => json!({
            "command": "in_service", "configuration_id": "one",
            "setpoint": {"quantity":"outlet_pressure_pa_abs","value":40.0 * BAR},
            "electric_efficiency": {"drive": 1.0},
            "ramp_fraction": w
        }),
    };
    serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 30.0 * BAR, "c": 35.0 * BAR},
        "mass_injection_kg_s": {},
        "stations": {"station": station}
    }))
    .unwrap()
}

fn imposed() -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: 1.0,
        max_seconds: 60.0,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn stamp(
    n: &Network,
    c: &SimulationConditions,
    integrator: Integrator,
    step_control: StepControl,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        SolverOptions { integrator, step_control, ..Default::default() },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn knot(time_s: f64, command: Option<f64>, transition: Transition) -> BoundaryKnot {
    BoundaryKnot { time_s, conditions: conditions(command), transition }
}

#[test]
fn c8_the_station_starts_by_ramp_at_900_s_and_closes_at_7500_s() {
    let n = network();
    let start = conditions(None);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.0);
    let config = TransientConfig::new(hydraulic);
    let step_control = imposed();
    let stationary = solve(
        &n,
        &start,
        &config.hydraulic,
        None,
        stamp(&n, &start, Integrator::ImplicitEuler, step_control),
    )
    .unwrap();
    let initial = initial_state(&n, &config, &stationary).unwrap();
    assert_eq!(stationary.values().pressure_pa_abs["b"], 35.0 * BAR);

    // Start at 600 s over 600 s (Hold to w = 0, Linear to w = 1), run, then stop over 600 s from
    // 7 200 s: the ramp ends at 7 800 s with the jump to `Stopped` at the same instant.
    let knots = vec![
        knot(0.0, None, Transition::Hold),
        knot(600.0, Some(0.0), Transition::Hold),
        knot(1_200.0, Some(1.0), Transition::Linear),
        knot(7_200.0, Some(1.0), Transition::Hold),
        knot(7_800.0, None, Transition::Linear),
    ];
    let left_limits = vec![
        conditions(None),
        conditions(Some(0.0)),
        conditions(Some(1.0)),
        conditions(Some(1.0)),
        conditions(Some(0.0)),
    ];
    let schedule = BoundarySchedule::with_left_limits(knots, left_limits).unwrap();
    let run_to = |duration: f64| {
        simulate(
            &n,
            &schedule,
            &config,
            &initial,
            duration,
            stamp(&n, &start, Integrator::TrBdf2, step_control),
        )
        .unwrap()
    };
    let series = run_to(8_400.0);
    // Mode rejections (all rejections that are not Newton step reductions) of the imposed-step
    // mode. Measured: one at the start of the station (between 600 s and 1 200 s), none from
    // 1 200 s to 7 200 s, seven in the closure window (11 rejected in all, 3 of them step
    // reductions).
    let opened = run_to(1_200.0);
    let held = run_to(7_200.0);
    let other = |s: &gazflow_core::transient::TransientSeries| {
        s.rejected_steps as usize - s.step_reductions.len()
    };
    eprintln!(
        "C8 mode rejections: to 1200 s {}, to 7200 s {}, to 8400 s {}; reductions {}",
        other(&opened),
        other(&held),
        other(&series),
        series.step_reductions.len()
    );
    assert_eq!(other(&opened), 1, "mode rejections at the start of the station");
    assert_eq!(other(&held), other(&opened), "no mode rejection from 1 200 s to 7 200 s");
    assert!(held.step_reductions.is_empty());
    assert!(other(&series) <= 8, "{} mode rejections in all", other(&series));
    assert!(series.step_reductions.len() <= 3, "{} step reductions", series.step_reductions.len());

    let expected_flow = ((40.0f64.powi(2) - 35.0f64.powi(2)) * 1e10 / pipe_constant()).sqrt();
    assert!(
        (expected_flow - 49.087_385).abs() <= 1e-4 * 49.087_385,
        "fiche value check: {expected_flow}"
    );
    let flow = |s: &gazflow_core::transient::TimedSample| {
        s.values.hydraulics.mass_flow_kg_s["station"]
    };
    let mode = |s: &gazflow_core::transient::TimedSample| {
        s.values.hydraulics.compressor_stations["station"].mode
    };
    let (opening, closing, step) = (900.0, 7_500.0, 60.0);
    for sample in &series.samples {
        let t = sample.time_s;
        let h = &sample.values.hydraulics;
        if t <= opening - step {
            assert_eq!(flow(sample), 0.0, "t = {t}");
            assert_eq!(mode(sample), StationMode::Stopped, "t = {t}");
            assert!((h.pressure_pa_abs["b"] - 35.0 * BAR).abs() <= 50.0, "t = {t}");
        }
        if (opening + step..=7_200.0).contains(&t) {
            assert!(flow(sample) > 0.0, "t = {t}: flow {}", flow(sample));
        }
        if t >= closing + step {
            assert_eq!(flow(sample), 0.0, "t = {t}");
            assert_eq!(mode(sample), StationMode::Stopped, "t = {t}");
        }
    }
    // The station closes by the law at `w = 1/2` (7 500 s on the way down), to one step.
    let closed = series
        .samples
        .iter()
        .find(|s| s.time_s > 7_200.0 && mode(s) == StationMode::Stopped)
        .expect("closure");
    assert!((closed.time_s - closing).abs() <= step, "closed at {} s", closed.time_s);
    // From 1 200 s to 7 200 s: no step reduction and no mode rejection (asserted above). The
    // step reductions are Newton failures at the closing kink, where the delivered flow reaches
    // zero, within two steps of the closure (7 440 s, 7 470 s twice); none at the jump to
    // `Stopped` at 7 800 s.
    for reduction in &series.step_reductions {
        assert!(
            (reduction.time_s - closing).abs() <= 2.0 * step,
            "step reduction away from the closure: {reduction:?}"
        );
    }
    let at = |t: f64| series.samples.iter().find(|s| s.time_s == t).expect("sample");
    // Held operating point at 7 200 s.
    let end = at(7_200.0);
    assert!(
        (end.values.hydraulics.pressure_pa_abs["b"] - 40.0 * BAR).abs() <= 50.0,
        "p_b = {}",
        end.values.hydraulics.pressure_pa_abs["b"]
    );
    assert!((flow(end) - expected_flow).abs() <= 1e-4 * expected_flow, "{}", flow(end));
    assert_eq!(flow(at(7_800.0)), 0.0);
}

#[test]
fn the_calendar_interpolates_the_ramp_fraction_with_absent_equal_to_one() {
    // Hold from `None` to `Some(w)`, then Linear: the interpolated command carries the lerp of
    // the two ends, absent counted as one; equal ends stay exact and two absent ends stay absent.
    let service = |c: &SimulationConditions| match &c.stations["station"] {
        StationControl::InService(s) => s.ramp_fraction,
        _ => panic!("not in service"),
    };
    let schedule = |ends: [Option<f64>; 2]| {
        BoundarySchedule::new(vec![
            knot_with(0.0, ends[0], Transition::Hold),
            knot_with(100.0, ends[1], Transition::Linear),
        ])
        .unwrap()
    };
    let half = schedule([Some(0.0), Some(1.0)]).sample(50.0).unwrap();
    assert_eq!(service(&half), Some(0.5));
    let from_absent = schedule([None, Some(0.0)]).sample(25.0).unwrap();
    assert_eq!(service(&from_absent), Some(0.75));
    let exact = schedule([Some(1.0), None]).sample(30.0).unwrap();
    assert_eq!(service(&exact), Some(1.0));
    let absent = schedule([None, None]).sample(30.0).unwrap();
    assert_eq!(service(&absent), None);
    // A linear ramp between a stopped station and one in service stays refused: the start is a
    // Hold node.
    let refused = BoundarySchedule::new(vec![
        knot(0.0, None, Transition::Hold),
        knot(100.0, Some(0.0), Transition::Linear),
    ]);
    assert!(refused.is_err());
}

fn knot_with(time_s: f64, ramp: Option<f64>, transition: Transition) -> BoundaryKnot {
    let mut conditions = conditions(Some(1.0));
    let Some(StationControl::InService(service)) = conditions.stations.get_mut("station") else {
        unreachable!()
    };
    service.ramp_fraction = ramp;
    BoundaryKnot { time_s, conditions, transition }
}
