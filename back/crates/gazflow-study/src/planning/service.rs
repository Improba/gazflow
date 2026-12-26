//! Mass service by completed period, independently of purchase and linepack totals.
use std::{collections::BTreeMap, ops::Range};

use serde::Serialize;

use super::{Comparison, HydraulicEvidence, Period};

/// A named customer's nominated and metered mass over one dispatch interval.
#[derive(Clone, Debug, Serialize)]
pub struct PeriodDelivery {
    pub customer: String,
    pub start_s: f64,
    pub end_s: f64,
    pub nominated_kg: f64,
    /// Absent if any accepted stage cannot be attributed to this customer.
    pub measured_kg: Option<f64>,
}

#[derive(Default)]
pub(super) struct Ledger(BTreeMap<String, Option<f64>>);

impl Ledger {
    pub(super) fn observe(&mut self, period: &Period, masses: Option<&BTreeMap<String, f64>>) {
        if self.0.is_empty() {
            self.0 = period.delivery_kg_s.keys().map(|id| (id.clone(), Some(0.))).collect();
        }
        for (id, total) in &mut self.0 {
            let current = masses.and_then(|m| m.get(id));
            *total = total.zip(current).map(|(sum, kg)| sum + kg).filter(|kg| kg.is_finite());
        }
    }

    pub(super) fn close(
        &mut self,
        interval: Range<f64>,
        period: &Period,
        tolerance_kg: f64,
        evidence: &mut HydraulicEvidence,
        failure: &mut Option<String>,
    ) {
        let start_s = interval.start;
        let end_s = interval.end;
        for (customer, measured_kg) in std::mem::take(&mut self.0) {
            let nominated_kg = period.seconds * period.delivery_kg_s[&customer];
            match measured_kg {
                None => {
                    evidence.service_unavailable.get_or_insert_with(|| format!(
                        "masse livrée non attribuable à {customer} entre {start_s} et {end_s} s"
                    ));
                }
                Some(kg) if (kg - nominated_kg).abs() > tolerance_kg => {
                    failure.get_or_insert_with(|| format!(
                        "livraison à {customer} entre {start_s} et {end_s} s hors tolérance de masse"
                    ));
                }
                Some(_) => {}
            }
            evidence.deliveries.push(PeriodDelivery {
                customer, start_s, end_s, nominated_kg, measured_kg,
            });
        }
    }
}

fn service_gap(
    baseline: &HydraulicEvidence,
    guided: &HydraulicEvidence,
    tolerance_kg: f64,
) -> Option<String> {
    for evidence in [baseline, guided] {
        if let Some(reason) = &evidence.service_unavailable {
            return Some(reason.clone());
        }
        if evidence.delivered_kg.is_none() || evidence.deliveries.is_empty() {
            return Some("couverture des livraisons absente".into());
        }
    }
    if baseline.deliveries.len() != guided.deliveries.len() {
        return Some("couverture des livraisons différente".into());
    }
    for (a, b) in baseline.deliveries.iter().zip(&guided.deliveries) {
        if a.customer != b.customer || a.start_s != b.start_s || a.end_s != b.end_s
            || a.nominated_kg != b.nominated_kg
        {
            return Some("clients, créneaux ou nominations différents".into());
        }
        if !a.measured_kg.zip(b.measured_kg).is_some_and(|(x, y)| (x - y).abs() <= tolerance_kg) {
            return Some(format!(
                "livraisons non comparables à {} entre {} et {} s", a.customer, a.start_s, a.end_s
            ));
        }
    }
    None
}

/// Only called on complete hydraulic witnesses with a terminal inventory and cost.
pub(super) fn compare(
    a: &HydraulicEvidence,
    b: &HydraulicEvidence,
    frozen: bool,
    tolerance_kg: f64,
) -> Comparison {
    let frozen_prefix_matches = a.frozen_prefix_steps == b.frozen_prefix_steps
        && a.frozen_prefix_sha256 == b.frozen_prefix_sha256
        && (!frozen || (a.frozen_prefix_steps > 0 && a.frozen_prefix_sha256.is_some()));
    let terminal_stock_difference_kg = b.terminal_stock_kg.expect("verified terminal stock")
        - a.terminal_stock_kg.expect("verified terminal stock");
    let non_comparable_reason = if !frozen_prefix_matches {
        Some("passé gelé différent ou non documenté".into())
    } else if terminal_stock_difference_kg < 0.0 {
        Some("stock terminal inférieur à celui de la référence".into())
    } else {
        service_gap(a, b, tolerance_kg)
    };
    let savings_eur = non_comparable_reason.is_none().then(|| {
        a.cost.as_ref().expect("verified cost").total_eur
            - b.cost.as_ref().expect("verified cost").total_eur
    });
    Comparison {
        frozen_prefix_matches,
        terminal_stock_difference_kg,
        savings_eur,
        non_comparable_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planning::CashCost;
    use gazflow_core::result::Fingerprint;

    fn witness(total_eur: f64) -> HydraulicEvidence {
        let mut deliveries = Vec::new();
        for start_s in [0., 60.] {
            for id in ["x", "y"] {
                deliveries.push(PeriodDelivery {
                    customer: id.into(), start_s, end_s: start_s + 60.,
                    nominated_kg: 60., measured_kg: Some(60.),
                });
            }
        }
        HydraulicEvidence {
            frozen_prefix_steps: 6,
            frozen_prefix_sha256: Some(Fingerprint::from_bytes(b"same history")),
            terminal_stock_kg: Some(100.),
            delivered_kg: Some([("x".into(), 120.), ("y".into(), 120.)].into()),
            deliveries,
            cost: Some(CashCost {
                total_eur, purchased_kg: BTreeMap::new(), purchases_eur: total_eur,
                electricity_eur: 0., operating_cost_eur: 0.,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn opposite_customer_deficits_fail_the_ledger_even_when_the_total_is_exact() {
        let period = Period {
            seconds: 60.,
            delivery_kg_s: [("x".into(), 1.), ("y".into(), 1.)].into(),
            offers: vec![], choices: vec![], locked_choice: None,
            unavailable_elements: Default::default(),
            electricity_eur_per_mwh: 0., operating_cost_eur: 0.,
        };
        // Feed the old TR-BDF2 first-stage error directly to the service guard.
        // This negative witness is independent of the hydraulic restart policy.
        let delta = 0.01 * 10. / (2. * 2_f64.sqrt());
        for sign in [1., -1.] {
            let mut evidence = HydraulicEvidence::default();
            let mut ledger = Ledger::default();
            let mut failure = None;
            for i in 0..6 {
                let offset = if i == 0 { sign * delta } else { 0. };
                let masses = [("x".into(), 10. - offset), ("y".into(), 10. + offset)].into();
                ledger.observe(&period, Some(&masses));
            }
            ledger.close(0.0..60., &period, 1e-6, &mut evidence, &mut failure);
            assert!(failure.unwrap().contains("livraison à x"));
            assert_eq!(evidence.deliveries.len(), 2);
            let x = evidence.deliveries[0].measured_kg.unwrap();
            let y = evidence.deliveries[1].measured_kg.unwrap();
            assert!((x + y - 120.).abs() < 1e-12);
            assert!((x - (60. - sign * delta)).abs() < 1e-12);
            assert!((y - (60. + sign * delta)).abs() < 1e-12);
        }
    }

    #[test]
    fn cancellation_across_customers_and_periods_cannot_finance_a_gain() {
        let mut a = witness(100.);
        let mut b = witness(50.);
        assert_eq!(compare(&a, &b, true, 1e-6).savings_eur, Some(50.));
        // Each delivery is individually within 1e-6 kg. Both customer totals,
        // both period totals and the aggregate are unchanged, but the pair differs.
        for (i, sign) in [1., -1., -1., 1.].into_iter().enumerate() {
            a.deliveries[i].measured_kg = Some(60. + sign * 0.75e-6);
            b.deliveries[i].measured_kg = Some(60. - sign * 0.75e-6);
        }
        let result = compare(&a, &b, true, 1e-6);
        assert!(result.savings_eur.is_none());
        assert!(result.non_comparable_reason.unwrap().contains("x"));
    }

    #[test]
    fn lower_stock_missing_evidence_and_changed_history_are_not_savings() {
        let a = witness(100.);
        let blocked = |b: HydraulicEvidence, message: &str| {
            let result = compare(&a, &b, true, 1e-6);
            assert!(result.savings_eur.is_none());
            assert!(result.non_comparable_reason.unwrap().contains(message));
        };
        let mut b = witness(50.);
        b.terminal_stock_kg = Some(99.);
        blocked(b, "stock terminal");
        let mut b = witness(50.);
        b.frozen_prefix_sha256 = Some(Fingerprint::from_bytes(b"different"));
        blocked(b, "passé gelé");
        let mut b = witness(50.);
        b.deliveries[2].measured_kg = None;
        blocked(b, "livraisons");
        let mut b = witness(50.);
        b.service_unavailable = Some("qualité inconnue".into());
        blocked(b, "qualité");
    }
}
