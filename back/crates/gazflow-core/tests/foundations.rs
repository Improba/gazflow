use gazflow_core::options::{ModelOptions, SolverOptions};
use gazflow_core::result::{
    ConvergenceReport, EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError, SolveStatus,
};
use gazflow_core::units::{
    Length, MassFlow, NormalVolumeFlow, Pressure, ReferenceConditions, Temperature,
};

#[test]
fn pressure_conversions_require_the_local_atmosphere() {
    let atmosphere = Pressure::from_bar_abs(0.82).unwrap();
    let p = Pressure::from_bar_gauge(2.5, atmosphere).unwrap();
    assert_eq!(p.pascals(), 332_000.0);
    assert_eq!(p.bar_gauge(atmosphere), 2.5);
    assert_eq!(p.bar_abs(), 3.32);
    assert_eq!(Pressure::from_pascals(p.pascals()).unwrap(), p);
    assert!(Pressure::from_bar_gauge(-1.0, atmosphere).is_err());
    assert!(Pressure::from_bar_abs(f64::MAX).is_err());
    assert!(serde_json::from_str::<Pressure>("-42").is_err());
}

#[test]
fn units_preserve_flow_direction_and_reference_conditions() {
    let reference = ReferenceConditions::default();
    assert_eq!(reference.temperature_k.kelvin(), 273.15);
    assert_eq!(reference.pressure_pa.pascals(), 101_325.0);
    let q = NormalVolumeFlow::from_cubic_metres_per_hour(-3600.0, reference).unwrap();
    assert_eq!(q.cubic_metres_per_second(), -1.0);
    assert_eq!(q.reference(), reference);
    assert_eq!(q.cubic_metres_per_hour(), -3600.0);
    assert_eq!(
        MassFlow::from_kg_per_second(-2.0).unwrap().kg_per_second(),
        -2.0
    );
    assert_eq!(Length::from_kilometres(0.25).unwrap().metres(), 250.0);
    assert_eq!(Temperature::from_celsius(15.0).unwrap().kelvin(), 288.15);
    assert!(Temperature::from_kelvin(0.0).is_err());
    assert!(Length::from_metres(-0.2).is_err());
    assert!(MassFlow::from_kg_per_second(f64::NAN).is_err());
}

#[test]
fn stamp_roundtrips_with_the_effective_options_and_distinct_input_hashes() {
    let model = ModelOptions::default();
    let solver = SolverOptions::default();
    let net = Fingerprint::from_bytes(b"network");
    let boundaries = Fingerprint::from_bytes(b"boundary conditions");
    assert_ne!(net, boundaries);
    let stamp = ModelStamp::new(model, solver, net, boundaries, EosEvaluation::Direct).unwrap();
    let encoded = serde_json::to_string(&stamp).unwrap();
    assert_eq!(serde_json::from_str::<ModelStamp>(&encoded).unwrap(), stamp);
    assert!(serde_json::from_str::<Fingerprint>("\"invalid\"").is_err());
    let report = ConvergenceReport {
        iterations: 3,
        worst_equation: "pipe:1".into(),
        worst_residual: None,
        scaled_residual: 0.0,
        relative_mass_imbalance: 0.0,
        scaled_step: 0.0,
    };
    let solution = Solution::checked((), stamp.clone(), report.clone()).unwrap();
    let bad = ConvergenceReport {
        scaled_residual: f64::NAN,
        ..report.clone()
    };
    assert_eq!(
        Solution::checked((), stamp.clone(), bad)
            .unwrap_err()
            .status(),
        SolveStatus::NotConverged
    );
    let partial = ConvergenceReport {
        relative_mass_imbalance: 0.1,
        ..report
    };
    assert!(Solution::checked((), stamp.clone(), partial).is_err());
    assert_eq!(solution.status(), SolveStatus::Converged);
    assert_eq!(solution.stamp(), &stamp);
    let error = SolveError::IllPosed {
        objects: vec!["boundary".into()],
        reason: "missing pressure".into(),
        model_stamp: Box::new(stamp),
    };
    assert_eq!(error.status(), SolveStatus::IllPosed);
}

#[test]
fn invalid_options_cannot_be_stamped_or_replayed() {
    let bad = SolverOptions { max_iterations: 0, ..SolverOptions::default() };
    let hash = Fingerprint::from_bytes(b"fixture");
    let stamp = |options| ModelStamp::new(ModelOptions::default(), options, hash.clone(), hash.clone(), EosEvaluation::Direct);
    assert_eq!(stamp(bad).unwrap_err().0, "max_iterations");
    let mut json = serde_json::to_value(stamp(SolverOptions::default()).unwrap()).unwrap();
    json["solver_options"]["step_control"]["min_seconds"] = 400.into();
    assert!(serde_json::from_value::<ModelStamp>(json).is_err());
    assert!(serde_json::from_str::<ModelOptions>(r#"{"unknown_flag":true}"#).is_err());
}

#[test]
fn documented_solver_defaults_match_the_wire_format() {
    let doc = include_str!("../../../../docs/science/model/00-conventions.md").replace("\r\n", "\n");
    let (_, block) = doc
        .split_once("<!-- solver-defaults -->\n```json\n")
        .expect("missing solver-defaults JSON in 00-conventions.md");
    let (json, _) = block.split_once("\n```").expect("unclosed solver-defaults block");
    let documented: SolverOptions = serde_json::from_str(json).unwrap();
    documented.validate().unwrap();
    assert_eq!(documented, SolverOptions::default());
    // Deserialization fills missing defaults. Also check every field actually emitted.
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(json).unwrap(),
        serde_json::to_value(SolverOptions::default()).unwrap()
    );
    assert_eq!(
        documented.step_control.error_estimator,
        gazflow_core::options::ErrorEstimator::StepDoubling
    );
}
