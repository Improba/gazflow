use gazflow_core::{
    gas::calorific::{CombustionTemperature, MeteringTemperature},
    quality::delivery::{
        DeliveryAudit, DeliveryBasis, DeliveryMeasurement, HydrogenObservation, OriginMass,
        SourceMassBalance,
    },
};
use gazflow_study::cost::{CostUnavailable, TransportCost, TransportCostInput};
use serde_json::{Value, json};

const DAY_S: f64 = 86_400.0;

fn origin([initial_stock_kg, a, b]: [f64; 3]) -> OriginMass {
    OriginMass {
        initial_stock_kg,
        source_kg: [("A".into(), a), ("B".into(), b)].into(),
    }
}

fn withdrawal(masses: [f64; 3], gross_energy_j: f64) -> DeliveryMeasurement {
    DeliveryMeasurement {
        mass_kg: masses.iter().sum(),
        component_moles: Default::default(),
        gross_energy_j,
        gross_calorific_value_j_kg: 60e6,
        reference_volume_m3: None,
        gross_wobbe_j_m3: None,
        origin_mass_kg: origin(masses),
        hydrogen: HydrogenObservation {
            limits: Default::default(),
            flowing_seconds: DAY_S,
            minimum_hydrogen_mole_fraction: 0.0,
            maximum_hydrogen_mole_fraction: 0.0,
            hydrogen_below_minimum_s: 0.0,
            hydrogen_above_maximum_s: 0.0,
        },
    }
}

fn case() -> (TransportCostInput, DeliveryAudit) {
    // The test consumes the independently authored spreadsheet's recalculated values.
    // These are synthetic inputs, with every upstream and downstream mass nonzero.
    let tariffs = serde_json::from_value(json!({
        "rule": "source_mass_v1",
        "opening_stock_eur_per_kg": 0.40,
        "purchase_eur_per_kg": {"A": 0.50, "B": 0.75},
        "loss_nodes": ["loss_meter"],
        "electricity_energy_j": 54e6,
        "electricity_eur_per_mwh": 80.0,
        "operating_cost_eur": 8.60
    }))
    .unwrap();
    let audit = DeliveryAudit {
        basis: DeliveryBasis::new(CombustionTemperature::C25, MeteringTemperature::C15),
        duration_s: DAY_S,
        mixing: Default::default(),
        deliveries: [
            ("D1".into(), withdrawal([15.0, 45.0, 20.0], 4.8e9)),
            ("D2".into(), withdrawal([25.0, 35.0, 25.0], 5.1e9)),
            ("loss_meter".into(), withdrawal([2.0, 3.0, 5.0], 0.6e9)),
        ]
        .into(),
        source_mass_balance: SourceMassBalance {
            initial: origin([100.0, 0.0, 0.0]),
            final_stock: origin([53.0, 29.0, 28.0]),
            injected: origin([0.0, 120.0, 80.0]),
            withdrawn: origin([42.0, 83.0, 50.0]),
            fuel: origin([5.0, 8.0, 2.0]),
            max_absolute_residual_kg: 0.0,
        },
        gross_energy_balance: Default::default(),
    };
    (tariffs, audit)
}

#[test]
fn two_sources_two_deliveries_match_independent_workbook() {
    let (tariffs, audit) = case();
    let actual = serde_json::to_value(tariffs.evaluate(Some(&audit), DAY_S, true)).unwrap();
    assert_eq!(actual["status"], "allocated", "{actual}");
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/c09/reference-c09.json"
    ))
    .unwrap();
    for (report_pointer, expected) in expected.as_object().unwrap() {
        let path = format!("/report{report_pointer}");
        let actual = actual.pointer(&path).unwrap().as_f64().unwrap();
        let expected = expected.as_f64().unwrap();
        assert!(
            (actual - expected).abs() <= 1e-10,
            "{path}: {actual} != {expected}"
        );
    }
    assert!(actual["report"]["deliveries"].get("loss_meter").is_none());
}

#[test]
fn refuses_missing_coverage_invalid_rates_and_interrupted_horizons() {
    let (mut tariffs, mut audit) = case();
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S, false),
        TransportCost::Unavailable {
            reason: CostUnavailable::IncompleteHorizon,
            ..
        }
    ));
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S + 1.0, true),
        TransportCost::Unavailable {
            reason: CostUnavailable::IncompleteHorizon,
            ..
        }
    ));
    tariffs.purchase_eur_per_kg.insert("A".into(), -0.5);
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S, true),
        TransportCost::Unavailable {
            reason: CostUnavailable::InvalidLedger,
            ..
        }
    ));
    tariffs.purchase_eur_per_kg.remove("A");
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S, true),
        TransportCost::Unavailable {
            reason: CostUnavailable::UnpricedSource,
            ..
        }
    ));
    tariffs.purchase_eur_per_kg.insert("A".into(), 0.5);
    let loss = audit.deliveries.remove("loss_meter").unwrap();
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S, true),
        TransportCost::Unavailable {
            reason: CostUnavailable::UnclassifiedWithdrawal,
            ..
        }
    ));
    audit.deliveries.insert("loss_meter".into(), loss);
    audit
        .source_mass_balance
        .final_stock
        .source_kg
        .insert("B".into(), 27.0);
    assert!(matches!(
        tariffs.evaluate(Some(&audit), DAY_S, true),
        TransportCost::Unavailable {
            reason: CostUnavailable::UnbalancedMass,
            ..
        }
    ));
}

#[test]
fn zero_costs_are_explicit_and_never_require_dividing_by_absent_energy() {
    let (mut tariffs, mut audit) = case();
    tariffs.opening_stock_eur_per_kg = 0.0;
    tariffs
        .purchase_eur_per_kg
        .values_mut()
        .for_each(|rate| *rate = 0.0);
    tariffs.electricity_energy_j = 0.0;
    tariffs.operating_cost_eur = 0.0;
    audit.deliveries.get_mut("D1").unwrap().gross_energy_j = 0.0;
    let TransportCost::Allocated { report } = tariffs.evaluate(Some(&audit), DAY_S, true) else {
        panic!("zero costs must be available");
    };
    assert_eq!(report.total_input_eur, 0.0);
    assert_eq!(report.total_allocated_eur, 0.0);
    assert_eq!(report.deliveries["D1"].total_eur_per_mwh_gross, None);
    assert_eq!(report.deliveries["D2"].total_eur_per_mwh_gross, Some(0.0));
}
