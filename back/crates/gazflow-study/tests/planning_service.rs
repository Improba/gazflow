//! Two customers with the same aggregate withdrawal and opposite initial errors.
use gazflow_core::network::Network;
use gazflow_study::planning::{
    Choice, Dispatch, Offer, Period, PlanComparison, ReplayLimits, ReplayStatus, SearchBudget, Source,
    StockRange, SupplyTransition, compare_plans,
};
use serde_json::json;
use std::sync::Arc;

const LIMITS: ReplayLimits = ReplayLimits {
    pressure_pa: 1e-3, mass_flow_kg_s: 1e-8,
    mass_balance_kg: 1e-6, scheduled_mass_difference_kg: 1.,
};

fn two_customers(delta: f64, change: bool) -> PlanComparison {
    run(delta, change, false, "thermal_relaxation")
}

fn run(delta: f64, change: bool, connector: bool, storage: &str) -> PlanComparison {
    let pipe = |id, from, to| json!({
        "kind":"pipe","id":id,"from":from,"to":to,"length_m":1000,
        "diameter_m":0.5,"roughness_m":1e-5
    });
    let mut network = json!({
        "nodes":[
            {"id":"source","kind":"entry","elevation_m":0},
            {"id":"x","kind":"exit","elevation_m":0},
            {"id":"y","kind":"exit","elevation_m":0}
        ],
        "edges":[pipe("one","source","x"),pipe("two","y","source")]
    });
    let profile = |a, b| json!([
        {"position_m":0,"pressure_pa_abs":5e6,"mass_flow_kg_s":a},
        {"position_m":1000,"pressure_pa_abs":5e6,"mass_flow_kg_s":b}
    ]);
    let mut template = json!({
        "model_options":{"eos":"ideal_gas","pipe_storage":storage},
        "solver_options":{"integrator":"tr_bdf2","step_control":{"adaptive":false,"max_seconds":10}},
        "closure":{"temperature_k":300,"mole_fractions":{"CH4":1.0},"max_cell_length_m":1000,
            "eos":{"model":"ideal_gas","cp_j_kg_k":2200,"specific_gas_constant_j_kg_k":500}},
        "duration_s":120,"boundary_profiles":{},
        "initial":{"method":"supplied","pressure_pa_abs":{"source":5e6,"x":5e6,"y":5e6},
            "conditions":{"mass_injection_kg_s":{"source":2.1,"x":-1,"y":-1}},
            "pipe_profiles":{"one":profile(1.05,1.-delta),"two":profile(-1.-delta,-1.05)}}
    });
    if connector {
        network["nodes"].as_array_mut().unwrap().push(json!({
            "id":"meter", "kind":"interior", "elevation_m":0,
        }));
        network["edges"][0]["to"] = json!("meter");
        network["edges"].as_array_mut().unwrap().push(json!({
            "id":"tap","kind":"short_pipe","from":"meter","to":"x",
        }));
        template["initial"]["pressure_pa_abs"]["meter"] = json!(5e6);
    }
    let network: Network = serde_json::from_value(network).unwrap();
    let template = serde_json::from_value(template).unwrap();
    let opening = 2000. * std::f64::consts::PI * 0.25_f64.powi(2) * 5e6 / 150_000.;
    let periods = [1., if change { 0.75 } else { 1. }].into_iter().map(|x| Period {
        seconds: 60.,
        delivery_kg_s: [("x".into(), x), ("y".into(), 2.-x)].into(),
        offers: vec![Offer { maximum_kg_s: 3., eur_per_kg: 1. }],
        choices: vec![Choice {
            source_kg_s: vec![2.1], estimated_fuel_kg_s: 0., estimated_electricity_w: 0.,
        }],
        locked_choice: None, unavailable_elements: Default::default(),
        electricity_eur_per_mwh: 0., operating_cost_eur: 0.,
    }).collect();
    let dispatch = Dispatch {
        opening_stock_kg: opening,
        operating_stock_kg: StockRange { min_kg: opening - 5., max_kg: opening + 20. },
        terminal_stock_kg: StockRange { min_kg: opening, max_kg: opening + 20. },
        sources: vec![Source { node_id: "source".into(), initial_kg_s: 2.1, ramp_kg_s_per_s: None }],
        periods, transition: SupplyTransition::Linear,
    };
    compare_plans(Arc::new(network), &template, &dispatch, SearchBudget {
        transitions: 8, candidates: 1,
    }, LIMITS).unwrap()
}

#[test]
fn opposite_initial_port_errors_restart_before_the_first_delivery() {
    // At t=0 the pipe profiles carry 0.99 and 1.01 kg/s. Neither old rate
    // belongs in the quadrature of the new service, even though their sum is exact.
    for storage in ["isothermal", "thermal_relaxation"] {
        let report = run(0.01, false, false, storage);
        for arm in [&report.reference, &report.cost_guided] {
            let attempt = &arm.attempts[0];
            let proof = &attempt.evidence;
            assert!(proof.absolute_balance_error_kg.unwrap() < LIMITS.mass_balance_kg);
            assert!(proof.max_boundary_error_kg_s < LIMITS.mass_flow_kg_s);
            assert!(proof.scheduled_mass_balance_difference_kg.unwrap().abs() < 1e-6);
            assert_eq!(attempt.status, ReplayStatus::Verified);
            assert_eq!(arm.selected, Some(0));
            assert_eq!(proof.deliveries.len(), 4);
            for (row, (id, start)) in proof.deliveries.iter().zip([
                ("x", 0.), ("y", 0.), ("x", 60.), ("y", 60.),
            ]) {
                assert_eq!((row.customer.as_str(), row.start_s, row.end_s), (id, start, start + 60.));
                assert_eq!(row.nominated_kg, 60.);
                assert!((row.measured_kg.unwrap() - 60.).abs() <= LIMITS.mass_balance_kg);
                assert_eq!(proof.delivered_kg.as_ref().unwrap()[id], 120.);
            }
        }
        assert_eq!(report.comparison.unwrap().savings_eur, Some(0.));
    }
}

#[test]
fn changing_service_preserves_equal_comparison_on_reversed_pipe() {
    let run = two_customers(0., true);
    println!("{}", serde_json::to_string(&run).unwrap());
    for arm in [&run.reference, &run.cost_guided] {
        let proof = &arm.attempts[arm.selected.unwrap()].evidence;
        assert_eq!(proof.deliveries.len(), 4);
        for (row, expected) in proof.deliveries.iter().zip([60., 60., 45., 75.]) {
            assert_eq!(row.nominated_kg, expected);
            assert!((row.measured_kg.unwrap() - expected).abs() <= LIMITS.mass_balance_kg);
        }
    }
    assert_eq!(run.comparison.unwrap().savings_eur, Some(0.));
}

#[test]
fn unknown_port_history_withholds_savings_without_a_false_hydraulic_failure() {
    let report = run(0., false, true, "thermal_relaxation");
    for arm in [&report.reference, &report.cost_guided] {
        let attempt = &arm.attempts[arm.selected.unwrap()];
        assert_eq!(attempt.status, ReplayStatus::Verified);
        assert!(attempt.evidence.deliveries[0].measured_kg.is_none());
        assert!(attempt.evidence.deliveries[1].measured_kg.is_some());
        assert!(attempt.evidence.delivered_kg.is_none());
    }
    let comparison = report.comparison.unwrap();
    assert!(comparison.savings_eur.is_none());
    assert!(comparison.non_comparable_reason.unwrap().contains("non attribuable à x"));
}
