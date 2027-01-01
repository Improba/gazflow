//! Shared by the engine and the desktop settings, without a workspace dependency.

/// CPU time available to GazFlow across managed commands, before partitioning.
pub(super) fn quota(capacity: f64) -> f64 {
    if capacity < 2.0 {
        capacity / 2.0
    } else {
        (capacity / 2.0).floor().min(4.0)
    }
}

/// A local process can size a pool but cannot enforce fractional CPU time.
pub(super) fn local_workers(available: usize) -> usize {
    (quota(available as f64) as usize).max(1)
}
