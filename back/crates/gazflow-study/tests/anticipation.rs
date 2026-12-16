use std::time::Duration;

use gazflow_study::anticipation::{CyclePolicy, Freshness, cycle_due, freshness};

#[test]
fn freshness_is_inclusive_and_missing_is_explicit() {
    assert_eq!(freshness(Some(60_000), 60_000), Freshness::Fresh);
    assert_eq!(freshness(Some(60_001), 60_000), Freshness::Expired);
    assert_eq!(freshness(None, 60_000), Freshness::Missing);
}

#[test]
fn catch_up_lists_every_missed_instant_but_only_recent_ones_are_eligible() {
    let policy = CyclePolicy {
        max_state_age_ms: 60_000,
        max_catch_up_age_ms: 60_000,
        cadence_ms: 60_000,
        budget: Duration::from_millis(500),
    };
    assert_eq!(
        cycle_due(180_000, 360_000, policy)
            .unwrap()
            .collect::<Vec<_>>(),
        [
            (180_000, false),
            (240_000, false),
            (300_000, true),
            (360_000, true)
        ]
    );
    assert!(
        cycle_due(180_000, 179_000, policy)
            .unwrap()
            .next()
            .is_none()
    );
    assert!(
        cycle_due(
            180_000,
            360_000,
            CyclePolicy {
                cadence_ms: 0,
                ..policy
            }
        )
        .is_err()
    );
}
