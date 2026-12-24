//! Optional wall-clock scopes, aggregated on the calling thread only.
//! A parallel assembly measures the whole join once, without summing worker times.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

/// Direct GERG-2008 evaluations on every thread, workers included.
static EOS_EVALUATIONS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn count_eos_evaluation() {
    EOS_EVALUATIONS.fetch_add(1, Ordering::Relaxed);
}

/// Retrieve and reset the number of direct GERG-2008 evaluations.
pub fn take_eos_evaluations() -> u64 {
    EOS_EVALUATIONS.swap(0, Ordering::Relaxed)
}

thread_local! {
    static COST: RefCell<BTreeMap<&'static str, (u64, u64)>> = const { RefCell::new(BTreeMap::new()) };
}

/// Retrieve and reset phase costs as (calls, elapsed nanoseconds).
pub fn take() -> BTreeMap<&'static str, (u64, u64)> {
    COST.with(|data| data.take())
}

pub(crate) struct Scope(&'static str, Instant);

pub(crate) fn scope(name: &'static str) -> Scope {
    Scope(name, Instant::now())
}

impl Drop for Scope {
    fn drop(&mut self) {
        let ns = self.1.elapsed().as_nanos() as u64;
        COST.with_borrow_mut(|d| {
            let (count, total) = d.entry(self.0).or_default();
            *count += 1;
            *total += ns;
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn totals_reset_and_exclude_other_threads() {
        super::take();
        drop(super::scope("control"));
        std::thread::spawn(|| drop(super::scope("other")))
            .join()
            .unwrap();
        let data = super::take();
        assert_eq!(data.len(), 1);
        assert_eq!(data["control"].0, 1);
        assert!(super::take().is_empty());
    }
}
