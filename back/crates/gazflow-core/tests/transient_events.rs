//! Conditional events of the transient scenario (plan de parité, étape 4B).
//!
//! The network is the meshed case of `transient_imposed_step` with a valve `w` in series on the
//! branch `b -> f -> d` (pipe `bf`, valve `w`). A condition is a threshold crossing of a
//! computed quantity; an action is an existing command (close or open an element, regulate,
//! station command). The crossing is bracketed inside the step by bisection of the step, to the
//! declared time tolerance, and the command then applies as a declared discontinuity.
//!
//! Hypotheses named here, not measured on a real network: the demand profile of the day, the
//! pressure at `a` and the thresholds, all chosen for the test.

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, ConditionalEvent, EventAction, EventMonitoringStatus,
        TimedSample, TransientConfig, TransientSeries, TransientState, Transition, UnresolvedEventReason,
        initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::{Value, json};

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":30.0},
                 {"id":"c","kind":"exit","elevation_m":60.0},
                 {"id":"d","kind":"exit","elevation_m":10.0},
                 {"id":"f","kind":"interior","elevation_m":20.0}],
        "edges":[
            {"kind":"pipe","id":"ab","from":"a","to":"b","length_m":9_000.0,"diameter_m":0.6,"roughness_m":1e-4},
            {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":6_000.0,"diameter_m":0.5,"roughness_m":2e-4},
            {"kind":"pipe","id":"ad","from":"a","to":"d","length_m":11_000.0,"diameter_m":0.4,"roughness_m":1e-4},
            {"kind":"pipe","id":"bf","from":"b","to":"f","length_m":5_000.0,"diameter_m":0.3,"roughness_m":5e-5},
            {"kind":"valve","id":"w","from":"f","to":"d"},
            {"kind":"valve","id":"v","from":"c","to":"d"}
        ]
    }))
    .unwrap()
}

fn conditions(p_a: f64, demand_c: f64, closed: &[&str]) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":p_a},
        "mass_injection_kg_s":{"c":demand_c,"d":-4.0},
        "closed_elements":closed
    }))
    .unwrap()
}

fn knot(time_s: f64, conditions: &SimulationConditions, transition: Transition) -> BoundaryKnot {
    BoundaryKnot {
        time_s,
        conditions: conditions.clone(),
        transition,
    }
}

fn imposed(seconds: f64) -> StepControl {
    StepControl {
        adaptive: false,
        min_seconds: 0.5,
        max_seconds: seconds,
        max_step_ratio: 2.0,
        ..Default::default()
    }
}

fn adaptive() -> StepControl {
    StepControl {
        adaptive: true,
        min_seconds: 0.5,
        max_seconds: 100.0,
        relative_tolerance: 0.01,
        max_step_ratio: 4.0,
        ..Default::default()
    }
}

fn run(
    schedule: &BoundarySchedule,
    control: StepControl,
    duration_s: f64,
) -> Result<TransientSeries, gazflow_core::result::SolveError> {
    run_with_initial(schedule, control, duration_s, |_| {})
}

fn run_with_initial(
    schedule: &BoundarySchedule,
    control: StepControl,
    duration_s: f64,
    change: impl FnOnce(&mut TransientState),
) -> Result<TransientSeries, gazflow_core::result::SolveError> {
    let n = network();
    let start = schedule.sample(0.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic =
        SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.max_cell_length_m = Some(1_000.0);
    let config = TransientConfig::new(hydraulic);
    let stamp = |solver: SolverOptions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(schedule).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: control,
        ..Default::default()
    };
    let steady = solve(
        &n,
        &start,
        &config.hydraulic,
        None,
        stamp(SolverOptions::default()),
    )
    .unwrap();
    let mut initial = initial_state(&n, &config, &steady).unwrap();
    change(&mut initial);
    simulate(&n, schedule, &config, &initial, duration_s, stamp(solver))
}

fn at(series: &TransientSeries, time_s: f64) -> &TimedSample {
    series
        .samples
        .iter()
        .find(|sample| sample.time_s == time_s)
        .unwrap_or_else(|| panic!("no sample at {time_s} s"))
}

fn pressure(sample: &TimedSample, node: &str) -> f64 {
    sample.values.state.pressure_pa_abs[node]
}

fn flow(sample: &TimedSample, element: &str) -> f64 {
    sample.values.state.element_inlet_flow_kg_s[element]
}

/// The linepack bookkeeping closes to rounding: at most 1e-12 of the stored mass per step and 1e-11 in
/// cumulative over a day of 288 steps (measured: 5e-14 and 5e-12; the stored mass is 1.8e5 kg).
fn assert_mass_balance(series: &TransientSeries) {
    for sample in &series.samples {
        let scale = sample.values.linepack_kg;
        assert!(
            sample.values.linepack_balance_error_kg.abs() <= 1e-12 * scale,
            "step balance at {} s: {} kg of {scale} kg",
            sample.time_s,
            sample.values.linepack_balance_error_kg
        );
    }
    let last = series.samples.last().unwrap();
    assert!(
        last.values.state.cumulative_balance_error_kg.abs() <= 1e-11 * last.values.linepack_kg,
        "cumulative balance {} kg, linepack {} kg, boundary {} kg",
        last.values.state.cumulative_balance_error_kg,
        last.values.linepack_kg,
        last.values.state.cumulative_boundary_mass_kg
    );
}

fn event(value: Value) -> ConditionalEvent {
    serde_json::from_value(value).unwrap()
}

// ---------------------------------------------------------------------------------------------
// A day with three maneuvers, one of them conditional.
// ---------------------------------------------------------------------------------------------

const DAY_S: f64 = 86_400.0;
const P_A: f64 = 5.0e6;
const TOLERANCE_S: f64 = 10.0;

/// Maneuvers 1 and 2 are scheduled: close `w` at 02:00, reopen it at 06:00. The morning demand
/// at `c` ramps from 6 to 16 kg/s between 08:00 and 10:00 and returns between 18:00 and 20:00.
fn day(events: Vec<ConditionalEvent>) -> BoundarySchedule {
    let base = conditions(P_A, -6.0, &[]);
    let w_closed = conditions(P_A, -6.0, &["w"]);
    let peak = conditions(P_A, -16.0, &[]);
    BoundarySchedule::new(vec![
        knot(0.0, &base, Transition::Hold),
        knot(7_200.0, &w_closed, Transition::Hold),
        knot(21_600.0, &base, Transition::Hold),
        knot(28_800.0, &base, Transition::Hold),
        knot(36_000.0, &peak, Transition::Linear),
        knot(64_800.0, &peak, Transition::Hold),
        knot(72_000.0, &base, Transition::Linear),
    ])
    .unwrap()
    .with_conditional_events(events)
    .unwrap()
}

/// Hypothesis: the threshold sits half way between the pressure at `c` before the morning ramp
/// and at its peak, both read from the same day computed without event.
fn midway_threshold() -> (f64, f64) {
    let reference = run(&day(vec![]), imposed(300.0), DAY_S).unwrap();
    let before = pressure(at(&reference, 28_800.0), "c");
    let peak = pressure(at(&reference, 36_000.0), "c");
    assert!(peak < before - 1_000.0, "the ramp must lower p_c: {before} -> {peak}");
    (before - 0.5 * (before - peak), before)
}

fn close_v_below(threshold: f64, rearm: f64) -> ConditionalEvent {
    event(json!({
        "id": "low-c",
        "quantity": {"kind": "node_pressure", "node_id": "c"},
        "direction": "below",
        "threshold": threshold,
        "rearm_threshold": rearm,
        "time_tolerance_s": TOLERANCE_S,
        "action": {"kind": "close", "element_id": "v"}
    }))
}

#[test]
fn a_day_with_a_conditional_maneuver_replays_and_the_trigger_time_survives_the_step() {
    let (threshold, before) = midway_threshold();
    let mut triggers = Vec::new();
    for step in [300.0, 150.0] {
        let series = run(
            &day(vec![close_v_below(threshold, before)]),
            imposed(step),
            DAY_S,
        )
        .unwrap();
        assert_eq!(series.events.len(), 1, "step {step}: {:?}", series.events);
        let record = &series.events[0];
        assert_eq!(record.event_id, "low-c");
        assert!((28_800.0..36_000.0).contains(&record.trigger_time_s), "{record:?}");
        // The crossing is framed by two accepted states, to the declared tolerance.
        assert!(record.tolerance_met, "{record:?}");
        assert!(record.trigger_time_s - record.bracket_start_s <= TOLERANCE_S, "{record:?}");
        assert!(pressure(at(&series, record.bracket_start_s), "c") > threshold);
        assert!(pressure(at(&series, record.trigger_time_s), "c") < threshold);
        // No delay: the command applies at the trigger instant, as a declared discontinuity.
        assert_eq!(record.action_time_s, record.trigger_time_s);
        let after = series
            .samples
            .iter()
            .find(|sample| sample.time_s > record.action_time_s)
            .unwrap();
        assert!(flow(at(&series, record.trigger_time_s), "v").abs() > 1e-3);
        assert!(flow(after, "v").abs() < 1e-9, "v is closed: {}", flow(after, "v"));
        // The scheduled maneuvers are replayed: `w` closed from 02:00 to 06:00.
        assert!(flow(at(&series, 10_800.0), "w").abs() < 1e-9);
        assert!(flow(at(&series, 28_800.0), "w").abs() > 1e-3);
        assert_mass_balance(&series);
        triggers.push(record.trigger_time_s);
    }
    assert!(
        (triggers[0] - triggers[1]).abs() <= TOLERANCE_S,
        "trigger instants {triggers:?} differ by more than the tolerance"
    );
}

// ---------------------------------------------------------------------------------------------
// Exact crossings: the pressure imposed at `a` is a known piecewise linear function of time.
// ---------------------------------------------------------------------------------------------

/// `a` follows 5.00 -> 4.94 -> 4.96 -> 4.94 -> 4.96 -> 4.94 -> 5.00 MPa, every 1 000 s.
/// The threshold of 4.95 MPa is crossed downward three times; 4.98 MPa is reached again only at
/// the end.
fn saw(events: Vec<ConditionalEvent>) -> BoundarySchedule {
    let values = [5.00e6, 4.94e6, 4.96e6, 4.94e6, 4.96e6, 4.94e6, 5.00e6];
    let knots = values
        .iter()
        .enumerate()
        .map(|(i, p)| {
            knot(
                i as f64 * 1_000.0,
                &conditions(*p, -6.0, &[]),
                if i == 0 { Transition::Hold } else { Transition::Linear },
            )
        })
        .collect();
    BoundarySchedule::new(knots)
        .unwrap()
        .with_conditional_events(events)
        .unwrap()
}

/// The inverse-CFL floor of the implicit stage (about 4.4 s on this mesh) bounds the finest bracket.
const SAW_TOLERANCE_S: f64 = 10.0;

fn close_v_when_a_below(rearm: Option<f64>, delay_s: f64) -> ConditionalEvent {
    let mut value = json!({
        "id": "low-a",
        "quantity": {"kind": "node_pressure", "node_id": "a"},
        "direction": "below",
        "threshold": 4.95e6,
        "time_tolerance_s": SAW_TOLERANCE_S,
        "delay_s": delay_s,
        "action": {"kind": "close", "element_id": "v"}
    });
    if let Some(rearm) = rearm {
        value["rearm_threshold"] = json!(rearm);
    }
    event(value)
}

#[test]
fn the_crossing_is_bracketed_around_the_exact_instant_for_two_imposed_steps() {
    // 5.00 -> 4.94 over 1 000 s crosses 4.95 at 5/6 of the segment.
    let exact = 1_000.0 * (5.00e6 - 4.95e6) / (5.00e6 - 4.94e6);
    for step in [250.0, 70.0] {
        let series = run(&saw(vec![close_v_when_a_below(Some(4.98e6), 0.0)]), imposed(step), 6_000.0)
            .unwrap();
        let record = &series.events[0];
        assert!(record.tolerance_met, "{record:?}");
        assert!(
            record.bracket_start_s <= exact + 1e-6 && exact <= record.trigger_time_s + 1e-6,
            "step {step}: [{}, {}] must contain {exact}",
            record.bracket_start_s,
            record.trigger_time_s
        );
        assert!(record.trigger_time_s - record.bracket_start_s <= SAW_TOLERANCE_S, "{record:?}");
        assert_mass_balance(&series);
    }
}

#[test]
fn the_hysteresis_prevents_a_new_trigger_at_each_crossing() {
    let with = run(&saw(vec![close_v_when_a_below(Some(4.98e6), 0.0)]), imposed(100.0), 6_000.0)
        .unwrap();
    assert_eq!(with.events.len(), 1, "{:?}", with.events);
    // Without a distinct rearm threshold the event fires at each of the three downward crossings.
    let without = run(&saw(vec![close_v_when_a_below(None, 0.0)]), imposed(100.0), 6_000.0).unwrap();
    assert_eq!(without.events.len(), 3, "{:?}", without.events);
    let times: Vec<f64> = without.events.iter().map(|e| e.trigger_time_s).collect();
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
}

#[test]
fn the_delay_between_trigger_and_action_is_respected() {
    let delay = 600.0;
    let series = run(&saw(vec![close_v_when_a_below(Some(4.98e6), delay)]), imposed(100.0), 6_000.0)
        .unwrap();
    let record = &series.events[0];
    assert_eq!(record.action_time_s, record.trigger_time_s + delay);
    // The action instant is a step end, and the valve still carries flow at that instant.
    let at_action = at(&series, record.action_time_s);
    assert!(flow(at_action, "v").abs() > 1e-3, "still open at the instant of the action");
    assert!(flow(at(&series, record.trigger_time_s), "v").abs() > 1e-3);
    let after = series
        .samples
        .iter()
        .find(|sample| sample.time_s > record.action_time_s)
        .unwrap();
    assert!(flow(after, "v").abs() < 1e-9);
    assert_mass_balance(&series);
}

/// Reopening a valve that is open changes no command: no discontinuity follows the trigger.
fn open_v_when_a_below() -> ConditionalEvent {
    event(json!({
        "id": "low-a",
        "quantity": {"kind": "node_pressure", "node_id": "a"},
        "direction": "below",
        "threshold": 4.95e6,
        "rearm_threshold": 4.98e6,
        "time_tolerance_s": SAW_TOLERANCE_S,
        "action": {"kind": "open", "element_id": "v"}
    }))
}

/// A command that does change the flow is a declared discontinuity, and the adaptive controller
/// has the same limit after it as after a scheduled maneuver (`limitations.md`): this test
/// therefore checks the detection with a command that is a no-op.
#[test]
fn the_adaptive_controller_brackets_the_crossing_too() {
    // One ramp 5.00 -> 4.94 MPa over 1 000 s, then held: the crossing is at 5/6 of the ramp.
    let exact = 1_000.0 * (5.00e6 - 4.95e6) / (5.00e6 - 4.94e6);
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &conditions(5.00e6, -6.0, &[]), Transition::Hold),
        knot(1_000.0, &conditions(4.94e6, -6.0, &[]), Transition::Linear),
    ])
    .unwrap();
    let plain = run(&schedule, adaptive(), 1_500.0).unwrap();
    let series = run(
        &schedule
            .clone()
            .with_conditional_events(vec![open_v_when_a_below()])
            .unwrap(),
        adaptive(),
        1_500.0,
    )
    .unwrap();
    let record = &series.events[0];
    assert!(series.samples.len() > plain.samples.len(), "the bracketing adds steps");
    assert!(record.tolerance_met, "{record:?}");
    assert!(record.bracket_start_s <= exact + 1e-6 && exact <= record.trigger_time_s + 1e-6);
}

#[test]
fn an_event_on_a_flow_condition_closes_a_valve_when_the_flow_exceeds_the_threshold() {
    // The flow of `ab` rises with the demand ramp of the day; the event reads `ab` above the mid-point of its rise.
    let reference = run(&day(vec![]), imposed(300.0), DAY_S).unwrap();
    let low = flow(at(&reference, 28_800.0), "ab");
    let high = flow(at(&reference, 36_000.0), "ab");
    assert!(high > low + 1.0, "{low} -> {high}");
    let threshold = 0.5 * (low + high);
    let flow_event = event(json!({
        "id": "high-ab",
        "quantity": {"kind": "element_flow", "element_id": "ab"},
        "direction": "above",
        "threshold": threshold,
        "time_tolerance_s": TOLERANCE_S,
        "action": {"kind": "close", "element_id": "w"}
    }));
    let series = run(&day(vec![flow_event]), imposed(300.0), DAY_S).unwrap();
    let record = &series.events[0];
    assert!(record.tolerance_met, "{record:?}");
    assert!(flow(at(&series, record.bracket_start_s), "ab") < threshold);
    assert!(flow(at(&series, record.trigger_time_s), "ab") > threshold);
}

#[test]
fn an_event_on_an_unknown_node_or_element_is_refused() {
    let unknown_node = event(json!({
        "id": "x", "quantity": {"kind": "node_pressure", "node_id": "zz"},
        "direction": "below", "threshold": 1.0e6, "time_tolerance_s": 1.0,
        "action": {"kind": "close", "element_id": "v"}
    }));
    let error = run(&saw(vec![unknown_node]), imposed(100.0), 2_000.0).unwrap_err();
    assert!(format!("{error:?}").contains("zz"), "{error}");
    let unknown_element = event(json!({
        "id": "x", "quantity": {"kind": "node_pressure", "node_id": "c"},
        "direction": "below", "threshold": 1.0e6, "time_tolerance_s": 1.0,
        "action": {"kind": "close", "element_id": "nope"}
    }));
    let error = run(&saw(vec![unknown_element]), imposed(100.0), 2_000.0).unwrap_err();
    assert!(format!("{error:?}").contains("nope"), "{error}");
}

#[test]
fn an_inconsistent_declaration_is_refused_when_the_schedule_is_built() {
    let bad_rearm = json!({
        "id": "x", "quantity": {"kind": "node_pressure", "node_id": "a"},
        "direction": "below", "threshold": 4.95e6, "rearm_threshold": 4.90e6,
        "time_tolerance_s": 1.0, "action": {"kind": "close", "element_id": "v"}
    });
    let bad_tolerance = json!({
        "id": "x", "quantity": {"kind": "node_pressure", "node_id": "a"},
        "direction": "below", "threshold": 4.95e6, "time_tolerance_s": 0.0,
        "action": {"kind": "close", "element_id": "v"}
    });
    for bad in [bad_rearm, bad_tolerance] {
        let schedule = BoundarySchedule::new(vec![knot(
            0.0,
            &conditions(P_A, -6.0, &[]),
            Transition::Hold,
        )])
        .unwrap();
        assert!(schedule.with_conditional_events(vec![event(bad)]).is_err());
    }
}

/// 5.00 -> 4.94 -> 5.00 MPa in two 30 s ramps. The time below 4.95 MPa is
/// exactly the interval (145, 155) s, shorter than the imposed nominal step.
fn brief_excursion(event: ConditionalEvent) -> BoundarySchedule {
    let high = conditions(5.00e6, -6.0, &[]);
    let low = conditions(4.94e6, -6.0, &[]);
    BoundarySchedule::new(vec![
        knot(0.0, &high, Transition::Hold),
        knot(120.0, &high, Transition::Hold),
        knot(150.0, &low, Transition::Linear),
        knot(180.0, &high, Transition::Linear),
    ])
    .unwrap()
    .with_conditional_events(vec![event])
    .unwrap()
}

#[test]
fn the_brief_excursion_is_bracketed_and_rearms_only_after_the_safe_level() {
    let series = run(&brief_excursion(open_v_when_a_below()), imposed(100.0), 300.0).unwrap();
    assert_eq!(series.events.len(), 1);
    let event = &series.events[0];
    assert!(event.bracket_start_s <= 145.0);
    assert!((145.0..155.0).contains(&event.trigger_time_s));
    assert!(event.tolerance_met);
    let monitoring = series.conditional_monitoring.unwrap();
    assert_eq!(monitoring.status, EventMonitoringStatus::Sampled);
    assert!(monitoring.unresolved_intervals.is_empty());
}

#[test]
fn the_same_excursion_cannot_certify_a_bracket_below_the_courant_floor() {
    let mut event = open_v_when_a_below();
    event.time_tolerance_s = 1.0;
    let series = run(&brief_excursion(event), imposed(100.0), 300.0).unwrap();
    assert_eq!(series.events.len(), 1);
    let event = &series.events[0];
    assert!(!event.tolerance_met);
    let monitoring = series.conditional_monitoring.unwrap();
    assert_eq!(monitoring.status, EventMonitoringStatus::Unresolved);
    assert_eq!(monitoring.unresolved_intervals.len(), 1);
    let unresolved = &monitoring.unresolved_intervals[0];
    assert_eq!(unresolved.reason, UnresolvedEventReason::TimeTolerance);
    assert_eq!(unresolved.event_id, event.event_id);
    assert_eq!(unresolved.start_time_s, event.bracket_start_s);
    assert_eq!(unresolved.end_time_s, event.trigger_time_s);
    assert!(unresolved.start_time_s <= 145.0 && 145.0 < unresolved.end_time_s);
    assert!(unresolved.end_time_s - unresolved.start_time_s > 1.0);
}

#[test]
fn simultaneous_events_read_one_state_and_later_commands_win_in_declaration_order() {
    let mut close = open_v_when_a_below();
    close.id = "z_close".into();
    close.action = EventAction::Close { element_id: "v".into() };
    let mut open = open_v_when_a_below();
    open.id = "a_open".into();
    for (events, final_open) in [
        (vec![close.clone(), open.clone()], true),
        (vec![open, close], false),
    ] {
        let ids: Vec<_> = events.iter().map(|event| event.id.clone()).collect();
        let series = run(&saw(events), imposed(100.0), 1_200.0).unwrap();
        assert_eq!(series.events.len(), 2);
        let [first, second] = &series.events[..] else { unreachable!() };
        assert_eq!([&first.event_id, &second.event_id], [&ids[0], &ids[1]]);
        assert_eq!(first.trigger_time_s, second.trigger_time_s);
        assert_eq!(first.trigger_value, second.trigger_value);
        assert_eq!(first.action_time_s, second.action_time_s);
        let final_flow = flow(series.samples.last().unwrap(), "v").abs();
        if final_open {
            assert!(final_flow > 1e-3);
        } else {
            assert!(final_flow < 1e-9);
        }
    }
}

#[test]
fn an_interior_witness_with_two_safe_endpoints_is_unresolved_and_does_not_command() {
    // At a 60 s step, TR-BDF2's stage at 95.147 s reads about 4 963 500 Pa
    // at b, below accepted values of about 4 966 216 Pa and 4 981 031 Pa.
    let threshold = 4_965_000.0;
    let base = conditions(5.00e6, -6.0, &[]);
    let peak = conditions(5.00e6, -40.0, &[]);
    let mut event = close_v_when_a_below(None, 0.0);
    event.id = "low-b".into();
    event.quantity = gazflow_core::transient::EventQuantity::NodePressure { node_id: "b".into() };
    event.threshold = threshold;
    let schedule = BoundarySchedule::new(vec![
        knot(0.0, &base, Transition::Hold),
        knot(60.0, &peak, Transition::Linear),
        knot(120.0, &base, Transition::Linear),
    ])
    .unwrap()
    .with_conditional_events(vec![event])
    .unwrap();
    let series = run(&schedule, StepControl { min_seconds: 60.0, ..imposed(60.0) }, 180.0).unwrap();
    assert!(series.samples.iter().all(|sample| pressure(sample, "b") > threshold));
    assert!(series.events.is_empty());
    assert!(flow(at(&series, 180.0), "v").abs() > 1e-3);
    let monitor = series.conditional_monitoring.unwrap();
    assert_eq!(monitor.status, EventMonitoringStatus::Unresolved);
    let [interval] = &monitor.unresolved_intervals[..] else { unreachable!() };
    assert_eq!(interval.event_id, "low-b");
    assert_eq!(interval.reason, UnresolvedEventReason::InteriorWitness);
    assert_eq!((interval.start_time_s, interval.end_time_s), (60.0, 120.0));

    let retried = run(&schedule, imposed(60.0), 180.0).unwrap();
    assert!(retried.samples.iter().any(|sample| (60.0..120.0).contains(&sample.time_s)
        && sample.time_s > 60.0));
    for event in &retried.events {
        assert!(pressure(at(&retried, event.bracket_start_s), "b") >= threshold);
        assert!(pressure(at(&retried, event.trigger_time_s), "b") < threshold);
    }
}

#[test]
fn a_missing_initial_observation_cannot_arm_a_flow_event() {
    let base = conditions(5.00e6, -6.0, &[]);
    let schedule = BoundarySchedule::new(vec![knot(0.0, &base, Transition::Hold)])
        .unwrap()
        .with_conditional_events(vec![event(json!({
            "id": "forward-ab",
            "quantity": {"kind": "element_flow", "element_id": "ab"},
            "direction": "above", "threshold": 0.0, "time_tolerance_s": 10.0,
            "action": {"kind": "close", "element_id": "v"}
        }))])
        .unwrap();
    let series = run_with_initial(&schedule, imposed(60.0), 180.0, |state| {
        state.element_inlet_flow_kg_s.remove("ab");
    }).unwrap();
    assert!(series.samples.iter().all(|sample| flow(sample, "ab") > 0.0));
    assert!(series.events.is_empty());
    assert!(flow(at(&series, 180.0), "v").abs() > 1e-3);
    let monitor = series.conditional_monitoring.unwrap();
    assert_eq!(monitor.status, EventMonitoringStatus::Unresolved);
    let [interval] = &monitor.unresolved_intervals[..] else { unreachable!() };
    assert_eq!(interval.event_id, "forward-ab");
    assert_eq!(interval.reason, UnresolvedEventReason::MissingObservation);
    assert_eq!((interval.start_time_s, interval.end_time_s), (0.0, 60.0));
}

/// Pressure step at 12 s that closes the valve, with a tolerance of one second.
fn jump_at_twelve_seconds() -> BoundarySchedule {
    let mut event = close_v_when_a_below(None, 0.0);
    event.time_tolerance_s = 1.0;
    BoundarySchedule::new(vec![
        knot(0.0, &conditions(5e6, -6.0, &[]), Transition::Hold),
        knot(12.0, &conditions(4.94e6, -6.0, &[]), Transition::Hold),
    ])
    .unwrap()
    .with_conditional_events(vec![event])
    .unwrap()
}

// Inverse-CFL floors of the 1 000 m cells at the adiabatic speed of the thermal relaxation
// storage, c_s = √(1,4 × 500 × 300) = 458,3 m/s: 1,0911 s for the Euler restart and
// 1,0911 / (γ/2) = 7,4503 s for the adaptive TR-BDF2 step that follows (γ = 2 − √2).

#[test]
fn restart_cannot_bisect_when_the_next_tr_step_would_not_fit() {
    // At 12 s the command jumps. The remaining 8 s fit a single Euler restart, but not that
    // restart plus the reserve for the next adaptive TR-BDF2 step (1,0911 + 7,4503 = 8,54 s).
    let series = run(&jump_at_twelve_seconds(), adaptive(), 20.0).unwrap();
    assert_eq!(series.events.len(), 1);
    let observed = &series.events[0];
    assert_eq!(observed.bracket_start_s, 12.0);
    assert_eq!(observed.trigger_time_s, 20.0);
    assert!(!observed.tolerance_met);
    let monitor = series.conditional_monitoring.unwrap();
    assert_eq!(monitor.unresolved_intervals.len(), 1);
    let interval = &monitor.unresolved_intervals[0];
    assert_eq!(interval.reason, UnresolvedEventReason::TimeTolerance);
    assert_eq!(interval.event_id, observed.event_id);
    assert_eq!(interval.start_time_s, observed.bracket_start_s);
    assert_eq!(interval.end_time_s, observed.trigger_time_s);
}

#[test]
fn a_restart_bisection_leaves_a_tail_that_the_next_tr_step_reaches() {
    // With 9,5 s left, the bisection toward the crossing would stop at the Euler floor and
    // leave 8,41 s: beyond the reach of the next TR-BDF2 step (four times 1,09 s, raised to its
    // own floor of 7,45 s) and short of two such steps. The restart step is lengthened to
    // 9,5 / 5 = 1,9 s so that the tail is reached in one step.
    let series = run(&jump_at_twelve_seconds(), adaptive(), 21.5).unwrap();
    let times: Vec<_> = series.samples.iter().map(|sample| sample.time_s).collect();
    let [observed] = &series.events[..] else { unreachable!() };
    assert_eq!(observed.bracket_start_s, 12.0);
    assert!((observed.trigger_time_s - 13.9).abs() < 1e-9, "{times:?}");
    assert!(!observed.tolerance_met);
    assert_eq!(times.last(), Some(&21.5));
    let monitor = series.conditional_monitoring.unwrap();
    let [interval] = &monitor.unresolved_intervals[..] else { unreachable!() };
    assert_eq!(interval.reason, UnresolvedEventReason::TimeTolerance);
    assert_eq!(interval.end_time_s, observed.trigger_time_s);
}
