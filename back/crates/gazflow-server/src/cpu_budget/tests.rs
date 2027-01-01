use super::*;

fn maximum(n: usize) -> Option<NonZeroUsize> {
    NonZeroUsize::new(n)
}

#[test]
fn local_workers_use_at_most_half_and_never_more_than_four() {
    for (available, expected) in [
        (0, 1),
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 2),
        (7, 3),
        (8, 4),
        (22, 4),
        (32, 4),
    ] {
        assert_eq!(local_plan(available, None, 2, None).workers, expected);
    }
}

#[test]
fn a_requested_maximum_can_only_reduce_the_reservation() {
    for (available, requested, expected) in
        [(32, 32, 4), (22, 32, 4), (22, 2, 2), (4, 64, 2), (1, 3, 1)]
    {
        let plan = local_plan(available, maximum(requested), 2, None);
        assert_eq!(plan.workers, expected);
    }
}

#[test]
fn the_shared_pool_and_the_other_studies_never_exceed_the_workers() {
    for available in 1..=64 {
        for slots in 1..=8 {
            for rayon in [None, Some(1), Some(4), Some(128)] {
                let p = local_plan(available, None, slots, rayon);
                assert!(p.slots >= 1 && p.rayon >= 1);
                assert!(p.rayon * p.slots <= p.workers);
                assert!(p.rayon + p.slots - 1 <= p.workers);
                assert!(p.workers <= 4 && p.workers <= (available / 2).max(1));
            }
        }
    }
    let default = local_plan(22, None, 2, None);
    assert_eq!((default.slots, default.rayon), (2, 2));
    assert_eq!(local_plan(22, None, 1, Some(4)).rayon, 4);
    let p = local_plan(32, maximum(32), 32, Some(32));
    assert_eq!((p.workers, p.slots, p.rayon), (4, 4, 1));
}

#[test]
fn an_unset_maximum_differs_from_an_invalid_one() {
    assert_eq!(thread_limit(None).unwrap(), None);
    assert_eq!(thread_limit(Some("  ")).unwrap(), None);
    assert_eq!(thread_limit(Some(" 6 ")).unwrap(), maximum(6));
    for invalid in ["0", "-1", "2.5", "tous"] {
        assert!(thread_limit(Some(invalid)).is_err());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_verified_quota_does_not_need_a_matching_affinity_mask() {
    for (count, quota, host, expected) in [
        (22, 4.0, 22.0, (4, 2, 2)),
        (22, 2.0, 22.0, (2, 2, 1)),
        (22, 1.5, 22.0, (1, 1, 1)),
        (22, 0.75, 1.5, (1, 1, 1)),
        (4, 4.0, 22.0, (4, 2, 2)),
        (1, 4.0, 22.0, (1, 1, 1)),
    ] {
        let p = managed_plan(count, Some(quota), host, None, 2, 32).unwrap();
        assert_eq!((p.workers, p.slots, p.rayon), expected);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_maximum_still_applies_inside_a_quota() {
    let p = managed_plan(22, Some(4.0), 22.0, maximum(1), 2, 4).unwrap();
    assert_eq!((p.workers, p.slots, p.rayon), (1, 1, 1));
}

#[cfg(target_os = "linux")]
#[test]
fn a_host_declaration_cannot_replace_or_raise_the_quota() {
    assert!(managed_plan(0, Some(4.0), 22.0, None, 2, 4).is_err());
    assert!(managed_plan(1, Some(0.76), 1.5, None, 2, 4).is_err());
    assert!(managed_plan(4, None, 22.0, None, 2, 4).is_err());
    assert!(managed_plan(22, Some(4.01), 22.0, None, 2, 4).is_err());
    assert!(managed_plan(22, Some(3.5), 7.5, None, 2, 4).is_err());
    assert!(managed_plan(4, Some(4.0), 4.0, None, 2, 4).is_err());
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(managed_plan(22, Some(4.0), invalid, None, 2, 4).is_err());
        assert!(managed_plan(22, Some(invalid), 22.0, None, 2, 4).is_err());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn inherited_quota_survives_an_unlimited_child_and_rejects_bad_readings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let child = root.join("parent/child");
    std::fs::create_dir_all(&child).unwrap();
    std::fs::write(root.join("parent/cpu.max"), "150000 100000").unwrap();
    std::fs::write(child.join("cpu.max"), "max 100000").unwrap();
    let inherited = quota(root, &child).unwrap();
    assert_eq!(inherited, Some(1.5));
    assert_eq!(
        managed_plan(22, inherited, 22.0, None, 2, 4)
            .unwrap()
            .workers,
        1
    );
    std::fs::write(child.join("cpu.max"), "75000 100000").unwrap();
    assert_eq!(quota(root, &child).unwrap(), Some(0.75));
    for malformed in ["75000 0", "max", "0 100000", "NaN 1000", "700 1000 2"] {
        std::fs::write(child.join("cpu.max"), malformed).unwrap();
        assert!(quota(root, &child).is_err());
    }
}
