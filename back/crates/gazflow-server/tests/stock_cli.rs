//! Exercise the real offline command, including both refusal classes.
use gazflow_core::result::Fingerprint;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

const CASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/planning/stock59/case.json"
);

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gazflow-back"));
    command.arg("stock").env("GAZFLOW_MAX_THREADS", "1");
    command
}

fn stdin(case: &Value, code: i32) -> Value {
    let bytes = serde_json::to_vec(case).unwrap();
    let mut child = command()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&bytes).unwrap();
    let output = child.wait_with_output().unwrap();
    if code == 2 {
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
        return Value::Null;
    }
    let body = report(output, code);
    assert_eq!(body["input_sha256"], Fingerprint::from_bytes(&bytes).as_str());
    body
}

fn report(output: Output, code: i32) -> Value {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(body["accepted"], code == 0);
    assert_eq!(body["reason"].is_null(), code == 0);
    body
}

fn fixture() -> Value {
    serde_json::from_slice(&std::fs::read(CASE).unwrap()).unwrap()
}

#[test]
fn replan_from_a_file_then_stdin_on_a_finer_grid() {
    let first = report(command().arg(CASE).output().unwrap(), 0);
    let mut case = fixture();
    let program = &first["planning"]["program"];
    case["previous_program"] = program.clone();
    case["template"] = program.clone();
    case["template"]["boundary_profiles"]["mass_injection_kg_s"]["C"]["points"][2]["value"] =
        json!(-3.5);
    let next = stdin(&case, 0);
    for result in [&first, &next] {
        let detail = &result["planning"];
        let coarse = &detail["trials"][detail["verified"].as_u64().unwrap() as usize];
        assert_eq!(coarse["accepted_steps"], 18);
        let fine = &result["verification"];
        assert_eq!(fine["accepted_steps"], 36);
        assert_eq!(coarse["values"], fine["values"]);
        assert!(fine["stock_error_kg"].as_f64().unwrap().abs() < 0.01);
    }
    assert_ne!(
        first["verification"]["values"],
        next["verification"]["values"]
    );
    assert!(first["verification"]["frozen_prefix_sha256"].is_string());
    assert_eq!(
        first["verification"]["frozen_prefix_sha256"],
        next["verification"]["frozen_prefix_sha256"]
    );
    case["template"]["boundary_profiles"]["mass_injection_kg_s"]["C"]["points"][1]["value"] =
        json!(-2.2);
    stdin(&case, 2);
}

#[test]
fn a_smaller_requested_step_must_actually_refine_the_replay() {
    let mut case = fixture();
    case["template"]["output_times_s"] = json!((1..36).map(|i| i * 5).collect::<Vec<_>>());
    let body = stdin(&case, 3);
    assert!(body["planning"]["verified"].is_number());
    assert!(body["verification"]["reason"].is_null());
    assert_eq!(body["verification"]["accepted_steps"], 36);
}

#[test]
fn no_verified_plan_with_insufficient_capacity() {
    let mut case = fixture();
    for control in case["request"]["controls"].as_array_mut().unwrap() {
        control["max"] = json!(1.1);
    }
    let report = stdin(&case, 3);
    assert!(report["planning"]["verified"].is_null());
    assert!(report["verification"].is_null());
}

#[test]
fn invalid_grid_tolerance_and_unknown_option_are_input_errors() {
    let mut case = fixture();
    case["verification_max_seconds"] = json!(10);
    stdin(&case, 2);
    let mut case = fixture();
    case["request"]["stock_tolerance_kg"] = json!(0);
    stdin(&case, 2);
    let mut case = fixture();
    case["accept_unverified"] = json!(true);
    stdin(&case, 2);
}

#[test]
fn at_constant_commands_the_finer_grid_can_veto_the_coarse_solution() {
    // Implicit Euler right rectangles. At 10 s the net mass is -45 + 65 q,
    // where q is the terminal net injection. At 5 s it is -45 + 62.5 q.
    let mut case = fixture();
    case["template"]["solver_options"]["integrator"] = json!("implicit_euler");
    case["template"]["boundary_profiles"]["mass_injection_kg_s"]["C"]["points"][1]["value"] =
        json!(-2.5);
    let result = stdin(&case, 3);
    let planning = &result["planning"];
    let coarse = &planning["trials"][planning["verified"].as_u64().unwrap() as usize];
    let fine = &result["verification"];
    assert_eq!(coarse["values"], fine["values"]);
    assert!(coarse["stock_error_kg"].as_f64().unwrap().abs() < 0.01);
    assert!((fine["stock_error_kg"].as_f64().unwrap() + 45.0 / 26.0).abs() < 0.01);
}

#[test]
fn explicit_target_saturates_one_source_and_moves_the_rest_to_the_other() {
    let mut case = fixture();
    let opening = 2000.0 * std::f64::consts::PI * 0.25_f64.powi(2) * 5e6 / 150_000.0;
    case["request"]["target_stock_kg"] = json!(opening + 12.0);
    case["request"]["stock_tolerance_kg"] = json!(0.001);
    // Keep the 3:1 ratio of the free solution after halving A's declared range.
    case["request"]["controls"][0]["max"] = json!(1.5);
    case["request"]["controls"][1]["weight"] = json!(12);
    let result = stdin(&case, 0);
    let trial = &result["verification"];
    assert_eq!(trial["values"][0], 1.5);
    assert!((trial["values"][1].as_f64().unwrap() - 1.7).abs() < 0.00002);
    assert!((trial["terminal_stock_kg"].as_f64().unwrap() - opening - 12.0).abs() < 0.001);
    assert!(trial["stock_error_kg"].as_f64().unwrap().abs() < 0.001);
}

#[test]
fn refining_only_the_frozen_past_cannot_verify_future_controls() {
    let mut case = fixture();
    case["template"]["solver_options"]["integrator"] = json!("implicit_euler");
    case["template"]["solver_options"]["step_control"]["max_seconds"] = json!(20);
    case["template"]["output_times_s"] = json!((7..18).map(|i| i * 10).collect::<Vec<_>>());
    case["verification_max_seconds"] = json!(10);
    let result = stdin(&case, 3);
    let planning = &result["planning"];
    let coarse = &planning["trials"][planning["verified"].as_u64().unwrap() as usize];
    let fine = &result["verification"];
    assert_eq!(coarse["max_step_s"], 20.0);
    assert_eq!(fine["max_step_s"], 10.0);
    assert_eq!(coarse["max_step_after_freeze_s"], 10.0);
    assert_eq!(fine["max_step_after_freeze_s"], 10.0);
    assert!(fine["reason"].is_null());
    assert!(result["reason"].as_str().unwrap().contains("gel"));
}

#[test]
fn misspelled_network_constraints_are_never_silently_discarded() {
    let mut case = fixture();
    case["network"]["nodes"][0]["mass_flow_bounds_kg_s"] = json!({"minimum":0, "maximum":1.1});
    stdin(&case, 2);
    let mut case = fixture();
    case["network"]["nodes"][0]["mass_flow_bounds_kg_s"] = json!({"min":0, "maximum":1.1});
    stdin(&case, 2);
    let mut case = fixture();
    case["network"]["nodes"][0]["pressure_bound_pa_abs"] = json!({"max":5_000_000});
    stdin(&case, 2);
    let mut case = fixture();
    case["network"]["edges"][0]["mass_flow_bounds_kg_s"] = json!({"maximum":1.1});
    stdin(&case, 2);
    let mut case = fixture();
    case["network"]["edges"][0]["pressure_max_pa"] = json!(4_999_999);
    stdin(&case, 2);
}
