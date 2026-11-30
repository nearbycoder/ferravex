//! Allocation regression for pool inspection, iteration, and warmed reuse.
use ferravex_engine::pool::Pool;

#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;

fn allocation_count(action: impl FnOnce()) -> usize {
    ferravex_core::telemetry::count_thread_allocations(action).1
}

#[test]
fn inspection_iteration_and_warmed_reuse_do_not_allocate() {
    assert_eq!(
        allocation_count(|| {
            let pool = Pool::<u32>::new(usize::MAX);
            assert_eq!(pool.capacity(), usize::MAX);
            assert_eq!(pool.available(), usize::MAX);
            assert!(!pool.is_full());
        }),
        0
    );

    let mut pool = Pool::new(64);
    for value in 0..64 {
        pool.insert(value).unwrap();
    }
    // Even before warming the free-index storage, iteration and retaining all
    // entries must not allocate a temporary collection.
    assert_eq!(
        allocation_count(|| {
            for (_, value) in pool.iter_mut() {
                *value += 1;
            }
            pool.retain(|_, value| *value > 0);
            assert_eq!(pool.iter().count(), 64);
        }),
        0
    );

    // The first removal pass may grow the free-index vector, as before.
    pool.clear();
    assert_eq!(
        allocation_count(|| {
            for _ in 0..8 {
                for value in 0..64 {
                    pool.insert(value).unwrap();
                }
                assert!(pool.is_full());
                for (_, value) in pool.iter_mut() {
                    *value += 1;
                }
                pool.retain(|_, value| *value % 2 == 0);
                assert_eq!(pool.len(), 32);
                assert_eq!(pool.available(), 32);
                for value in 0..32 {
                    let handle = pool.insert(value).unwrap();
                    assert_eq!(pool.remove(handle), Some(value));
                }
                pool.clear();
                assert_eq!(pool.available(), 64);
                assert_eq!(pool.capacity(), 64);
            }
        }),
        0
    );
}
