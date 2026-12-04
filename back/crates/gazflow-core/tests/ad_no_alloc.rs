use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use gazflow_core::real::{Dual2, Real, lift};

thread_local! {
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

fn record_allocation() {
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get().map(|n| n + 1)));
}

struct CountingAllocator;

// SAFETY: Each request is forwarded unchanged to System. The thread-local counter
// uses constant initialization and performs no allocation.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record_allocation();
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn second_order_element_and_external_lift_do_not_allocate() {
    const N: usize = 12;
    ALLOCATIONS.set(Some(0));
    let x = std::array::from_fn::<_, N, _>(|i| Dual2::<N>::variable(black_box(2.0), i));
    let sum = x.into_iter().fold(Dual2::from_f64(0.0), |sum, x| sum + x);
    let a = sum.powi(2);
    let b = x[0] * x[N - 1];
    // External function F(a,b) = ab at the local point, including its mixed second partial.
    let result = black_box(lift(
        a.value() * b.value(),
        &[b.value(), a.value()],
        &[[0.0, 1.0], [1.0, 0.0]],
        &[a, b],
    ));
    let count = ALLOCATIONS.replace(None);
    assert_eq!(count, Some(0));
    // (ab)_{0,11} = a_{0,11}b + a_0 b_11 + a_11 b_0 + a b_{0,11}.
    assert_eq!(result.hessian()[0][N - 1], 776.0);
}
