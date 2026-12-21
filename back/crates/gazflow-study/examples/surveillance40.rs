//! Emit detailed observations, actual decisions and a separate evaluation in JSON.
#[path = "surveillance40/scenario.rs"]
mod scenario;

use gazflow_study::measurement_replay::Disposition;
use gazflow_study::surveillance::{Collector, Plan, Surveillance, Verdict};
use scenario::{MIN, N, at};
use serde_json::json;

fn score(service: &Surveillance, recipient: &Collector) -> serde_json::Value {
    let records = service.records();
    let receipts = recipient.receipts();
    assert_eq!(receipts.len(), N as usize);
    let truth = [
        (2, 4, "up"),
        (10, 12, "down"),
        (14, 16, "up"),
        (23, 26, "up"),
    ];
    let positives = |i: usize| matches!(records[i].verdict, Verdict::Alarm | Verdict::Ambiguous);
    let outcomes: Vec<_> = truth
        .iter()
        .map(|&(start, end, section)| {
            let first = (start..=end).map(|m| m as usize).find(|&i| positives(i));
            let detection = first.map(|i| {
                let decision = records[i].cycle.processed_at_utc_ms;
                let reception = receipts[i].received_utc_ms;
                json!({
                    "minute": i,
                    "verdict":records[i].verdict,
                    "detection_ms":decision-at(start),
                    "publication_ms":reception-decision,
                    "total_ms":reception-at(start),
                    "from_interval_start_ms":reception-at(start)+MIN,
                    "within_120s_at_recipient":reception-at(start)<=120_000
                })
            });
            json!({"start":start,"end":end,"section":section,"first":detection})
        })
        .collect();
    let negatives: Vec<_> = (0..N)
        .filter(|m| !truth.iter().any(|(a, b, _)| (a..=b).contains(&m)))
        .collect();
    let false_positives: Vec<_> = negatives
        .iter()
        .copied()
        .filter(|&m| positives(m as usize))
        .collect();
    let errors: Vec<_> = records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let target = if i == 12 { 13.0_f64 } else { 10.0_f64 };
            let expected = (6_000_000_f64.powi(2) - 220_000_000.0 * target.powi(2)).sqrt();
            Some((r.cycle.estimate.as_ref()?.outlet?.value - expected).abs())
        })
        .collect();
    let one_step: Vec<_> = records
        .iter()
        .take(records.len() - 1)
        .enumerate()
        .filter_map(|(i, r)| {
            let target = if i + 1 == 12 { 13.0 } else { 10.0 };
            let nominal = r.cycle.forecast.first()?.withdrawal_kg_s;
            let persistence = r.cycle.estimate.as_ref()?.flow?.value;
            Some((i, (nominal - target).abs(), (persistence - target).abs()))
        })
        .collect();
    let journal = service.arrivals();
    json!({
        "ticks": records.len(),
        "receipts":receipts.len(),
        "duplicates":journal.iter().filter(|a| matches!(a.disposition,Disposition::Duplicate{..})).count(),
        "corrections":journal.iter().filter(|a| matches!(a.disposition,Disposition::Corrected{..})).count(),
        "late_over_5s":journal.iter().filter(|a| a.delay_ms>5000).count(),
        "max_data_delay_ms":journal.iter().map(|a| a.delay_ms).max(),
        "one_minute_errors_kg_s":one_step,
        "pressure_estimates":errors.len(),
        "max_abs_outlet_error_pa":errors.into_iter().reduce(f64::max),
        "reduced_minutes":records.iter().enumerate().filter_map(|(i,r)| (r.plan==Plan::Reduced).then_some(i)).collect::<Vec<_>>(),
        "expired_on_arrival":receipts.iter().filter(|r| r.plan_at_reception==Plan::Expired).count(),
        "verdicts":records.iter().map(|r| r.verdict).collect::<Vec<_>>(),
        "losses":outcomes,"negative_ticks":negatives.len(),"false_positive_ticks":false_positives,
        "max_cycle_wall_ms":records.iter().map(|r|r.cycle.elapsed_ms).reduce(f64::max)
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (service, recipient, _) = scenario::run(false)?;
    let (checked, primary, mirror) = scenario::run(true)?;
    let counter = scenario::counter()?;
    serde_json::to_writer(
        std::io::stdout().lock(),
        &json!({
            "summary":score(&service,&recipient),"records":service.records(),"receipts":recipient.receipts(),"arrivals":service.arrivals(),
            "checked":{
                "primary":score(&checked,&primary),
                "mirror":score(&checked,&mirror),
                "records":checked.records(),
                "arrivals":checked.arrivals(),
                "primary_receipts":primary.receipts(),
                "mirror_receipts":mirror.receipts()
            },
            "counter":counter.records()
        }),
    )?;
    Ok(())
}
