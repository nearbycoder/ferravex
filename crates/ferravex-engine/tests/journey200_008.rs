use ferravex_engine::bitset::BitSet;
use std::hint::black_box;

#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;

#[test]
fn bitset_updates_and_lazy_algebra_allocate_nothing_after_construction() {
    let mut a = BitSet::new(1025);
    let mut b = BitSet::new(1025);
    let mut scratch = BitSet::new(1025);
    let mismatch = BitSet::new(1026);
    let empty = BitSet::new(0);
    for index in [0, 63, 64, 127, 1024] {
        a.set(index, true);
    }
    for index in [1, 63, 128, 1024] {
        b.set(index, true);
    }

    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for _ in 0..128 {
        let a = black_box(&a);
        let b = black_box(&b);
        assert_eq!(a.bit_len(), 1025);
        assert!(a.iter().eq([0, 63, 64, 127, 1024]));
        assert!(a.union(b).unwrap().eq([0, 1, 63, 64, 127, 128, 1024]));
        assert!(a.intersection(b).unwrap().eq([63, 1024]));
        assert!(a.difference(b).unwrap().eq([0, 64, 127]));
        assert!(a.union(&mismatch).is_none());
        assert!(a.intersection(&mismatch).is_none());
        assert!(a.difference(&mismatch).is_none());
        assert!(empty.union(&empty).unwrap().next().is_none());
        assert!(empty.intersection(&empty).unwrap().next().is_none());
        assert!(empty.difference(&empty).unwrap().next().is_none());

        scratch.clear();
        assert!(scratch.union_with(a));
        assert!(scratch.union_with(b));
        assert_eq!(scratch.count(), 7);
        assert!(scratch.intersection_with(a));
        assert!(scratch.difference_with(b));
        assert!(scratch.iter().eq([0, 64, 127]));
        assert!(scratch.set(1024, true));
        assert!(scratch.contains(1024));
        assert!(scratch.set(1024, false));
        assert!(!scratch.contains(1024));
        assert!(!scratch.set(1025, true));
        assert!(!scratch.union_with(&mismatch));
        assert!(!scratch.intersection_with(&mismatch));
        assert!(!scratch.difference_with(&mismatch));
        assert!(scratch.iter().eq([0, 64, 127]));
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
}
