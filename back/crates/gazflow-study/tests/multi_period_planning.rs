use std::{collections::BTreeMap, sync::Arc};

use gazflow_core::network::Network;
use gazflow_study::planning::{
    Choice, Dispatch, Offer, Period, ReplayLimits, ReplayStatus, SearchBudget, SearchOrder, Source,
    StockRange, SupplyTransition, compare_plans, search_reduced,
};
use serde_json::json;

fn small_r11() -> Dispatch {
    let periods = [1.0, 2.0, 1.0]
        .into_iter()
        .zip([1.0, 4.0, 2.0])
        .map(|(demand, price)| Period {
            seconds: 1.0,
            delivery_kg_s: BTreeMap::from([("exit".into(), demand)]),
            offers: vec![Offer {
                maximum_kg_s: 3.0,
                eur_per_kg: price,
            }],
            choices: (0..=3).map(|p| choice(&[f64::from(p)])).collect(),
            locked_choice: None,
            unavailable_elements: Default::default(),
            electricity_eur_per_mwh: 0.0,
            operating_cost_eur: 0.0,
        })
        .collect();
    Dispatch {
        opening_stock_kg: 0.0,
        operating_stock_kg: StockRange {
            min_kg: 0.0,
            max_kg: 2.0,
        },
        terminal_stock_kg: StockRange {
            min_kg: 0.0,
            max_kg: 0.0,
        },
        sources: vec![Source {
            node_id: "source".into(),
            initial_kg_s: 0.0,
            ramp_kg_s_per_s: None,
        }],
        periods,
        transition: SupplyTransition::Held,
    }
}

fn choice(rates: &[f64]) -> Choice {
    Choice {
        source_kg_s: rates.to_vec(),
        estimated_fuel_kg_s: 0.0,
        estimated_electricity_w: 0.0,
    }
}

#[test]
fn r11_matches_all_independently_enumerated_schedules_and_honours_the_prefix() {
    // Integer inequalities and accounting independently written from the R11 specification.
    let mut enumerated = 0;
    let mut oracle = BTreeMap::new();
    for first in 0..4 {
        for second in 0..4 {
            for last in 0..4 {
                enumerated += 1;
                if first >= 1 && (3..=5).contains(&(first + second)) && first + second + last == 4 {
                    oracle.insert(vec![first, second, last], first + 4 * second + 2 * last);
                }
            }
        }
    }
    assert_eq!(enumerated, 64);
    assert_eq!(oracle.len(), 6);
    assert_eq!(
        oracle
            .iter()
            .filter_map(|(plan, &cost)| (cost == 5).then_some(plan.clone()))
            .collect::<Vec<_>>(),
        [vec![3, 0, 1]]
    );
    let mut dispatch = small_r11();
    for order in [SearchOrder::Reference, SearchOrder::CostGuided] {
        let result = search_reduced(
            &dispatch,
            SearchBudget {
                transitions: 128,
                candidates: 64,
            },
            order,
        )
        .unwrap();
        assert!(result.coverage.exhausted);
        assert_eq!(result.candidates.len(), oracle.len());
        assert_eq!(
            result
                .candidates
                .iter()
                .map(|plan| plan.choices.as_slice())
                .collect::<std::collections::BTreeSet<_>>(),
            oracle.keys().map(Vec::as_slice).collect(),
        );
        for plan in result.candidates {
            let expected = oracle[&plan.choices];
            assert_eq!(plan.estimated_cost_eur, expected as f64);
            let [a, b, _] = plan.choices.as_slice() else {
                panic!("expected three periods");
            };
            assert_eq!(
                plan.closing_stock_kg,
                [(*a - 1) as f64, (*a + *b - 3) as f64, 0.0]
            );
        }
    }
    let budget = SearchBudget {
        transitions: 32,
        candidates: 1,
    };
    let reference = search_reduced(&dispatch, budget, SearchOrder::Reference).unwrap();
    let guided = search_reduced(&dispatch, budget, SearchOrder::CostGuided).unwrap();
    assert_eq!(reference.candidates[0].choices, [1, 2, 1]);
    assert_eq!(guided.candidates[0].choices, [3, 0, 1]);
    assert!(!guided.coverage.exhausted);
    dispatch.periods[0].locked_choice = Some(2);
    let result = search_reduced(&dispatch, budget, SearchOrder::CostGuided).unwrap();
    assert_eq!(result.candidates[0].choices, [2, 1, 1]);
    assert_eq!(result.candidates[0].estimated_cost_eur, 8.0);
}

fn hydraulic_case() -> (Arc<Network>, gazflow_study::TransientInput, Dispatch) {
    let limits = json!({"min": 4.9e6, "max": 5.1e6});
    let network = Arc::new(serde_json::from_value(json!({
        "nodes": [
            {"id":"a", "kind":"entry", "elevation_m":0, "pressure_bounds_pa_abs":limits},
            {"id":"b", "kind":"entry", "elevation_m":0, "pressure_bounds_pa_abs":limits},
            {"id":"d", "kind":"exit", "elevation_m":0, "pressure_bounds_pa_abs":limits}
        ],
        "edges":[
            {"id":"trunk", "kind":"pipe", "from":"a", "to":"d", "length_m":2000,
             "diameter_m":0.5, "roughness_m":1e-5, "mass_flow_bounds_kg_s":{"min":-10,"max":10}},
            {"id":"backup_valve", "kind":"valve", "from":"b", "to":"a"},
            {"id":"backup_pipe", "kind":"pipe", "from":"b", "to":"a", "length_m":500,
             "diameter_m":0.25, "roughness_m":1e-5}
        ]
    })).unwrap());
    let template = serde_json::from_value(json!({
        "model_options":{"eos":"ideal_gas"},
        "solver_options":{"integrator":"tr_bdf2", "step_control":{"adaptive":false,"max_seconds":10}},
        "closure":{
            "temperature_k":300.0, "mole_fractions":{"CH4":1.0},
            "eos":{"model":"ideal_gas","cp_j_kg_k":2200,"specific_gas_constant_j_kg_k":500},
            "max_cell_length_m":1000
        },
        "duration_s":180.0,
        "initial":{
            "method":"supplied", "pressure_pa_abs":{"a":5e6,"b":5e6,"d":5e6},
            "pipe_profiles":{
                "trunk":[
                    {"position_m":0,"pressure_pa_abs":5e6,"mass_flow_kg_s":2},
                    {"position_m":1000,"pressure_pa_abs":5e6,"mass_flow_kg_s":2},
                    {"position_m":2000,"pressure_pa_abs":5e6,"mass_flow_kg_s":2}
                ],
                "backup_pipe":[
                    {"position_m":0,"pressure_pa_abs":5e6,"mass_flow_kg_s":0},
                    {"position_m":500,"pressure_pa_abs":5e6,"mass_flow_kg_s":0}
                ]
            },
            "conditions":{"mass_injection_kg_s":{"a":1,"b":1,"d":-2}}
        },
        "boundary_profiles":{}
    })).unwrap();
    let opening_kg = (0.25_f64.powi(2) * 2000.0 + 0.125_f64.powi(2) * 500.0)
        * std::f64::consts::PI
        * (5e6 / 150_000.0);
    let mut periods: Vec<_> = [
        ([4.0, 2.0], [2.0, 3.0], 3.0),
        ([4.0, 2.0], [1.0, 2.0], 6.0),
        ([4.0, 0.0], [4.0, 2.0], 9.0),
    ]
    .into_iter()
    .map(|(caps, prices, operating_cost_eur)| Period {
        seconds: 60.0,
        delivery_kg_s: BTreeMap::from([("d".into(), 2.0)]),
        offers: caps
            .into_iter()
            .zip(prices)
            .map(|(maximum_kg_s, eur_per_kg)| Offer {
                maximum_kg_s,
                eur_per_kg,
            })
            .collect(),
        choices: Vec::new(),
        locked_choice: None,
        unavailable_elements: Default::default(),
        electricity_eur_per_mwh: 50.0,
        operating_cost_eur,
    })
    .collect();
    periods[0].choices = vec![choice(&[1.0, 1.0]), choice(&[3.0, 0.0])];
    periods[0].locked_choice = Some(0);
    periods[1].choices = [[2.0, 0.0], [3.0, 0.0], [1.0, 1.0], [4.0, 0.0]]
        .iter()
        .map(|rates| choice(rates))
        .collect();
    periods[2].choices = [[2.1, 0.0], [0.2, 0.0], [1.0, 0.1]]
        .iter()
        .map(|rates| choice(rates))
        .collect();
    periods[2]
        .unavailable_elements
        .insert("backup_valve".into());
    let dispatch = Dispatch {
        opening_stock_kg: opening_kg,
        operating_stock_kg: StockRange {
            min_kg: opening_kg - 15.0,
            max_kg: opening_kg + 100.0,
        },
        terminal_stock_kg: StockRange {
            min_kg: opening_kg,
            max_kg: opening_kg + 15.0,
        },
        sources: ["a", "b"]
            .into_iter()
            .map(|id| Source {
                node_id: id.into(),
                initial_kg_s: 1.0,
                ramp_kg_s_per_s: Some(0.048),
            })
            .collect(),
        periods,
        transition: SupplyTransition::Linear,
    };
    (network, template, dispatch)
}

const LIMITS: ReplayLimits = ReplayLimits {
    pressure_pa: 1e-3,
    mass_flow_kg_s: 1e-8,
    mass_balance_kg: 1e-6,
    scheduled_mass_difference_kg: 1.0,
};

#[test]
fn comparing_costs_requires_the_scheduled_mass_to_be_accounted_for() {
    let (network, template, dispatch) = hydraulic_case();
    let budget = SearchBudget { transitions: 32, candidates: 1 };
    let limits = ReplayLimits { scheduled_mass_difference_kg: 0.1, ..LIMITS };
    let run = compare_plans(network, &template, &dispatch, budget, limits).unwrap();
    assert!(run.reference.selected.is_some());
    assert!(run.cost_guided.selected.is_none());
    assert!(run.comparison.is_none());
    let rejected = &run.cost_guided.attempts[0];
    assert_eq!(rejected.status, ReplayStatus::Rejected);
    assert!(rejected.evidence.scheduled_mass_balance_difference_kg.unwrap().abs() > 0.1);
    assert!(rejected.evidence.absolute_balance_error_kg.unwrap() < limits.mass_balance_kg);
}

#[test]
fn detailed_replay_keeps_past_service_and_terminal_stock_with_an_outage() {
    let (network, template, dispatch) = hydraulic_case();
    let budget = SearchBudget {
        transitions: 32,
        candidates: 1,
    };
    let run = compare_plans(network, &template, &dispatch, budget, LIMITS).unwrap();
    println!("{}", serde_json::to_string(&run).unwrap());
    assert_eq!(run.frozen_until_s, 60.0);
    let reference = &run.reference.attempts[run.reference.selected.unwrap()];
    let guided = &run.cost_guided.attempts[run.cost_guided.selected.unwrap()];
    assert_eq!(reference.plan.choices, [0, 0, 0]);
    assert_eq!(guided.plan.choices, [0, 1, 1]);
    for attempt in [reference, guided] {
        assert_eq!(attempt.status, ReplayStatus::Verified);
        let evidence = &attempt.evidence;
        assert_eq!(evidence.last_accepted_time_s, Some(180.0));
        assert!(evidence.frozen_prefix_steps >= 6);
        assert_eq!(evidence.delivered_kg.as_ref().unwrap()["d"], 360.0);
        assert!(evidence.terminal_minimum_margin_kg.unwrap() > 0.0);
        assert!(evidence.outage_observations >= 6);
        assert!(evidence.max_outage_flow_kg_s < 1e-10);
        assert!(evidence.absolute_balance_error_kg.unwrap() <= LIMITS.mass_balance_kg);
        assert!(evidence.pressure_margin_pa.as_ref().unwrap().value_si > 0.0);
        assert!(evidence.capacity_margin_kg_s.as_ref().unwrap().value_si >= -LIMITS.mass_flow_kg_s);
        assert!(evidence.ramp_margin_kg_s_per_s.as_ref().unwrap().value_si > 0.0);
        assert!(evidence.scheduled_mass_balance_difference_kg.unwrap().abs() < 1.0);
    }
    assert_eq!(reference.evidence.cost.as_ref().unwrap().total_eur, 960.0);
    assert_eq!(guided.evidence.cost.as_ref().unwrap().total_eur, 882.0);
    let comparison = run.comparison.unwrap();
    assert!(comparison.frozen_prefix_matches);
    assert!(comparison.terminal_stock_difference_kg > 0.0);
    assert_eq!(comparison.savings_eur, Some(78.0));
    let (network, template, _) = hydraulic_case();
    let same = compare_plans(network, &template, &dispatch, budget, LIMITS).unwrap();
    assert_eq!(
        serde_json::to_vec(&run.reference).unwrap(),
        serde_json::to_vec(&same.reference).unwrap()
    );
    assert_eq!(
        serde_json::to_vec(&run.cost_guided).unwrap(),
        serde_json::to_vec(&same.cost_guided).unwrap()
    );
}

#[test]
fn hydraulic_rejections_and_reduced_ramp_failures_do_not_become_solutions() {
    let (network, template, mut dispatch) = hydraulic_case();
    let budget = SearchBudget {
        transitions: 64,
        candidates: 8,
    };
    let reduced = search_reduced(&dispatch, budget, SearchOrder::CostGuided).unwrap();
    assert!(reduced.coverage.exhausted);
    assert_eq!(
        reduced
            .candidates
            .iter()
            .map(|candidate| candidate.choices.clone())
            .collect::<Vec<_>>(),
        [vec![0, 1, 1], vec![0, 0, 0]]
    );
    let mut tight = Arc::unwrap_or_clone(network);
    tight.nodes[2].pressure_bounds_pa_abs.max =
        Some(gazflow_core::units::Pressure::from_pascals(4.99e6).unwrap());
    let report = compare_plans(Arc::new(tight), &template, &dispatch, budget, LIMITS).unwrap();
    assert!(report.reference.selected.is_none());
    assert!(report.cost_guided.selected.is_none());
    assert!(report.comparison.is_none());
    assert!(report.cost_guided.attempts.iter().all(|attempt| {
        attempt.status == ReplayStatus::Rejected
            && attempt
                .evidence
                .pressure_margin_pa
                .as_ref()
                .is_some_and(|margin| margin.value_si < 0.0)
    }));
    dispatch.periods[1].locked_choice = Some(2); // B stays at 1 kg/s when the next outage starts.
    let result = search_reduced(&dispatch, budget, SearchOrder::CostGuided).unwrap();
    assert!(result.candidates.is_empty());
    dispatch.terminal_stock_kg.min_kg -= 1.0;
    assert!(search_reduced(&dispatch, budget, SearchOrder::CostGuided).is_err());
}

#[test]
fn replay_prices_metered_electricity_and_does_not_count_purchased_fuel_twice() {
    const SECONDS: f64 = 120.0;
    const SUPPLY: f64 = 2.1;
    const DEMAND: f64 = 2.0;
    const RATIO: f64 = 1.1;
    const LHV: f64 = 50e6;
    const EFFICIENCY: f64 = 0.9;
    let shaft_j_kg = (2200.0 * 300.0) * (RATIO.powf(500.0 / 2200.0) - 1.0) / 0.8;
    let shaft_w = SUPPLY * shaft_j_kg;
    let initial_stock = std::f64::consts::PI * 0.25_f64.powi(2) * 1000.0 * 5e6 / 150_000.0;
    for gas_motor in [false, true] {
        let fuel_kg_s = if gas_motor {
            // Fuel comes from suction. Only the remaining gas is compressed.
            (100_000.0 + 2.5 * shaft_w) / (LHV + 2.5 * shaft_j_kg)
        } else {
            0.0
        };
        let input_w = if gas_motor { 0.0 } else { shaft_w / EFFICIENCY };
        let mut drive = json!({
            "id":"drive", "kind":"electric_motor", "max_power_coefficients":[5e6,0,0],
            "max_power_measurements":[], "energy_consumption_measurements":[]
        });
        let mut command = json!({
            "command":"in_service", "configuration_id":"one",
            "setpoint":{"quantity":"pressure_ratio","value":RATIO}
        });
        if gas_motor {
            drive["kind"] = json!("gas_driven_motor");
            drive["energy_rate_coefficients"] = json!([100.0, 2.5, 0.0]);
            command["fuel_lhv_j_kg"] = json!(LHV);
        } else {
            command["electric_efficiency"] = json!({"drive": EFFICIENCY});
        }
        let network = Arc::new(serde_json::from_value(json!({
            "nodes":[
                {"id":"a","kind":"entry","elevation_m":0},
                {"id":"s","kind":"interior","elevation_m":0},
                {"id":"d","kind":"exit","elevation_m":0}
            ],
            "edges":[
                {"id":"station","kind":"compressor_station","from":"a","to":"s",
                 "equipment":{
                    "compressors":[{"id":"unit","kind":"piston","drive_id":"drive",
                        "speed_bounds_per_s":{"min":0.1,"max":5.0}, "operating_volume_m3":0.1,
                        "max_torque_nm":1e7,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                    "drives":[drive],
                    "configurations":[{"id":"one","stages":[{
                        "number":1,"parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":0.7}]
                    }]}]
                 }},
                {"id":"pipe","kind":"pipe","from":"s","to":"d","length_m":1000,"diameter_m":0.5,"roughness_m":1e-5}
            ]
        })).unwrap());
        let template = serde_json::from_value(json!({
            "model_options":{"eos":"ideal_gas"},
            "solver_options":{"integrator":"tr_bdf2","step_control":{"adaptive":false,"max_seconds":10}},
            "closure":{"temperature_k":300,"mole_fractions":{"CH4":1.0},"max_cell_length_m":1000,
                "eos":{"model":"ideal_gas","cp_j_kg_k":2200,"specific_gas_constant_j_kg_k":500}},
            "duration_s":SECONDS, "boundary_profiles":{},
            "initial":{"method":"supplied", "pressure_pa_abs":{"a":5e6/RATIO,"s":5e6,"d":5e6},
                "conditions":{"stations":{"station":command},"mass_injection_kg_s":{"a":SUPPLY,"d":-DEMAND}},
                "pipe_profiles":{"pipe":[
                    {"position_m":0,"pressure_pa_abs":5e6,"mass_flow_kg_s":SUPPLY-fuel_kg_s},
                    {"position_m":1000,"pressure_pa_abs":5e6,"mass_flow_kg_s":DEMAND}
                ]}}
        })).unwrap();
        let periods = [(1.0, 50.0), (4.0, 100.0)]
            .into_iter()
            .map(|(price, power_price)| Period {
                seconds: SECONDS / 2.0,
                delivery_kg_s: BTreeMap::from([("d".into(), DEMAND)]),
                offers: vec![Offer {
                    maximum_kg_s: 4.0,
                    eur_per_kg: price,
                }],
                choices: vec![Choice {
                    estimated_fuel_kg_s: fuel_kg_s,
                    ..choice(&[SUPPLY])
                }],
                locked_choice: None,
                unavailable_elements: Default::default(),
                electricity_eur_per_mwh: power_price,
                operating_cost_eur: 1.0,
            })
            .collect();
        let dispatch = Dispatch {
            opening_stock_kg: initial_stock,
            operating_stock_kg: StockRange {
                min_kg: initial_stock - 1.0,
                max_kg: initial_stock + 20.0,
            },
            terminal_stock_kg: StockRange {
                min_kg: initial_stock,
                max_kg: initial_stock + 20.0,
            },
            sources: vec![Source {
                node_id: "a".into(),
                initial_kg_s: SUPPLY,
                ramp_kg_s_per_s: None,
            }],
            periods,
            transition: SupplyTransition::Linear,
        };
        let report = compare_plans(
            network,
            &template,
            &dispatch,
            SearchBudget {
                transitions: 4,
                candidates: 1,
            },
            LIMITS,
        )
        .unwrap();
        let attempt = &report.cost_guided.attempts[0];
        assert_eq!(attempt.status, ReplayStatus::Verified, "{attempt:?}");
        let evidence = &attempt.evidence;
        let expected_electricity_eur = input_w * SECONDS / 2.0 * (50.0 + 100.0) / 3.6e9;
        assert!(
            (evidence.fuel_kg - fuel_kg_s * SECONDS).abs() < 1e-6,
            "{evidence:?}"
        );
        assert!(
            (evidence.electricity_j - input_w * SECONDS).abs() < 1e-3,
            "{evidence:?}"
        );
        assert!(evidence.station_margin_normalized.is_some());
        assert!(evidence.scheduled_mass_balance_difference_kg.unwrap().abs() < 1e-6);
        let bill = evidence.cost.as_ref().unwrap();
        assert!((bill.electricity_eur - expected_electricity_eur).abs() < 1e-9);
        assert!((bill.total_eur - (632.0 + expected_electricity_eur)).abs() < 1e-9);
        println!(
            "gas_motor={gas_motor}, fuel_kg={}, electricity_j={}, total_eur={}",
            evidence.fuel_kg, evidence.electricity_j, bill.total_eur
        );
    }
}

#[test]
fn a_numeric_interruption_keeps_the_attempt_and_never_grants_full_service() {
    let (network, template, dispatch) = hydraulic_case();
    let mut template = serde_json::to_value(template).unwrap();
    // The TR-BDF2 stage becomes shorter than the inverse Courant floor of the 1 km cells.
    template["solver_options"]["step_control"]["max_seconds"] = json!(2.0);
    let template = serde_json::from_value(template).unwrap();
    let budget = SearchBudget {
        transitions: 32,
        candidates: 1,
    };
    let run = compare_plans(network, &template, &dispatch, budget, LIMITS).unwrap();
    for result in [run.reference, run.cost_guided] {
        assert!(result.selected.is_none());
        let attempt = &result.attempts[0];
        assert_eq!(attempt.status, ReplayStatus::Incomplete);
        assert!(attempt.reason.is_some());
        assert!(attempt.evidence.delivered_kg.is_none());
        assert!(attempt.evidence.terminal_stock_kg.is_none());
        assert!(attempt.evidence.cost.is_none());
    }
    assert!(run.comparison.is_none());
}

#[cfg(feature = "c12-prefix")]
#[test]
fn c12_prefix_preserves_the_full_report_and_rejects_changed_inputs() {
    use gazflow_study::planning::prefix::Family;

    let (network, template, dispatch) = hydraulic_case();
    let budget = SearchBudget { transitions: 32, candidates: 1 };
    let strict = ReplayLimits { scheduled_mass_difference_kg: 0.1, ..LIMITS };
    for limits in [LIMITS, strict] {
        let expected = compare_plans(network.clone(), &template, &dispatch, budget, limits).unwrap();
        let mut witness = None;
        for reuse in [false, true] {
            let family = Family::new(reuse, &network, &template, &dispatch, budget, limits).unwrap();
            let actual = family.compare(network.clone(), &template, &dispatch, budget, limits).unwrap();
            assert_eq!(serde_json::to_vec(&expected).unwrap(), serde_json::to_vec(&actual).unwrap());
            let data = family.evidence().unwrap();
            let first = &data["work"][0];
            let next = &data["work"][1];
            assert_eq!(first["reused_steps"], 0);
            assert_eq!(next["reused_steps"], if reuse { 6 } else { 0 });
            assert_eq!(first["checkpoint_sha256"], next["checkpoint_sha256"]);
            assert_eq!(data["traces"][0]["prefix_balance_sha256"], data["traces"][1]["prefix_balance_sha256"]);
            let trace = data["traces"].clone();
            assert_eq!(&*witness.get_or_insert_with(|| trace.clone()), &trace);
            let mut changed = dispatch.clone();
            changed.periods[0].offers[0].eur_per_kg += 0.1;
            assert!(family.compare(network.clone(), &template, &changed, budget, limits).is_err());
            let mut changed = limits;
            changed.mass_balance_kg *= 0.5;
            assert!(family.compare(network.clone(), &template, &dispatch, budget, changed).is_err());
            let mut changed = serde_json::to_value(&template).unwrap();
            changed["initial"]["pipe_profiles"]["trunk"][1]["pressure_pa_abs"] = json!(5_000_001);
            let changed = serde_json::from_value(changed).unwrap();
            assert!(family.compare(network.clone(), &changed, &dispatch, budget, limits).is_err());
            assert_eq!(family.evidence().unwrap(), data);
        }
    }
}

#[cfg(feature = "c12-prefix")]
#[test]
fn c12_prefix_refuses_to_guess_an_adaptive_controller_history() {
    use gazflow_study::planning::prefix::Family;

    let (network, template, dispatch) = hydraulic_case();
    let budget = SearchBudget { transitions: 32, candidates: 1 };
    let mut changed = serde_json::to_value(template).unwrap();
    changed["solver_options"]["step_control"]["adaptive"] = json!(true);
    let adaptive = serde_json::from_value(changed).unwrap();
    let family = Family::new(true, &network, &adaptive, &dispatch, budget, LIMITS).unwrap();
    let error = family.compare(network, &adaptive, &dispatch, budget, LIMITS).unwrap_err();
    assert!(error.to_string().contains("not an eligible C12 fixed hydraulic run"), "{error}");
    assert_eq!(family.evidence().unwrap()["work"], json!([]));
}

#[cfg(feature = "c12-prefix")]
#[test]
fn two_locked_periods_replay_both_searches_on_a_finer_grid() {
    use gazflow_study::planning::prefix::Family;

    let (network, template, mut dispatch) = hydraulic_case();
    let mut template = json!(template);
    template["solver_options"]["step_control"]["max_seconds"] = json!(5);
    let template = serde_json::from_value(template).unwrap();
    dispatch.periods[1].locked_choice = Some(0);
    let budget = SearchBudget {
        transitions: 64,
        candidates: 2,
    };
    let expected = compare_plans(network.clone(), &template, &dispatch, budget, LIMITS).unwrap();
    let family = Family::new(true, &network, &template, &dispatch, budget, LIMITS).unwrap();
    let actual = family
        .compare(network.clone(), &template, &dispatch, budget, LIMITS)
        .unwrap();
    assert_eq!(actual.frozen_until_s, 120.);
    assert_eq!(
        serde_json::to_vec(&expected).unwrap(),
        serde_json::to_vec(&actual).unwrap()
    );
    let data = family.evidence().unwrap();
    assert_eq!(data["work"][0]["reused_steps"], 0);
    assert_eq!(data["work"][1]["reused_steps"], 24);
    assert_eq!(
        data["traces"][0]["prefix_samples_sha256"],
        data["traces"][1]["prefix_samples_sha256"]
    );
    dispatch.periods[1].offers[0].eur_per_kg += 0.1;
    assert!(
        family
            .compare(network, &template, &dispatch, budget, LIMITS)
            .is_err()
    );
    assert_eq!(family.evidence().unwrap(), data);
}
