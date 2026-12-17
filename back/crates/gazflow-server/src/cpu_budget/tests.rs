use super::*;

#[test]
fn affinity_quota_and_parent_limits_apply_before_the_reserve() {
    for (count, quota, expected) in [
        (1, None, 0),
        (2, None, 1),
        (4, None, 2),
        (22, None, 4),
        (22, Some(7.5), 3),
        (22, Some(4.0), 2),
        (22, Some(1.75), 0),
    ] {
        let plan = plan(count, quota, None, 32, 32).unwrap();
        assert_eq!(plan.workers, expected);
        assert!(plan.slots * plan.rayon <= expected);
    }
    let one = plan(22, None, None, 1, 32).unwrap();
    assert_eq!((one.slots, one.rayon), (1, 4));
    let two = plan(22, None, None, 2, 32).unwrap();
    assert_eq!((two.slots, two.rayon), (2, 2));
}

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
        let p = plan(count, Some(quota), Some(host), 2, 32).unwrap();
        assert_eq!((p.workers, p.slots, p.rayon), expected);
    }
}

#[test]
fn a_host_declaration_cannot_replace_or_raise_the_quota() {
    assert!(plan(0, Some(4.0), Some(22.0), 2, 4).is_err());
    assert!(plan(1, Some(0.76), Some(1.5), 2, 4).is_err());
    assert!(plan(4, None, Some(22.0), 2, 4).is_err());
    assert!(plan(22, Some(4.01), Some(22.0), 2, 4).is_err());
    assert!(plan(22, Some(3.5), Some(7.5), 2, 4).is_err());
    assert!(plan(4, Some(4.0), Some(4.0), 2, 4).is_err());
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(plan(22, Some(4.0), Some(invalid), 2, 4).is_err());
        assert!(plan(22, Some(invalid), Some(22.0), 2, 4).is_err());
        assert!(plan(22, Some(invalid), None, 2, 4).is_err());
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
    assert_eq!(plan(22, inherited, Some(22.0), 2, 4).unwrap().workers, 1);
    assert_eq!(plan(22, inherited, None, 2, 4).unwrap().workers, 0);
    std::fs::write(child.join("cpu.max"), "75000 100000").unwrap();
    assert_eq!(quota(root, &child).unwrap(), Some(0.75));
    for malformed in ["75000 0", "max", "0 100000", "NaN 1000", "700 1000 2"] {
        std::fs::write(child.join("cpu.max"), malformed).unwrap();
        assert!(quota(root, &child).is_err());
    }
}
