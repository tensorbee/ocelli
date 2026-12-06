mod subgrids;

use crate::{AlignedGrid, AllocTracker};

#[test]
fn aligned_grid_charges_padding_and_refunds_both_live_allocations() {
    // 12 i32 samples take 48 bytes. A 32-byte alignment needs room for
    // at most seven more i32 samples, giving 76 bytes per reservation.
    let bytes = 76;
    let tracker = AllocTracker::with_limit(2 * bytes);
    let mut grid = AlignedGrid::<i32>::with_alloc_tracker(3, 4, Some(&tracker)).unwrap();
    assert_eq!(grid.buf(), &[0; 12]);
    assert_eq!(grid.buf().as_ptr().addr() % 32, 0);
    grid.buf_mut()[11] = 13;
    let cloned = grid.try_clone().unwrap();
    assert_eq!(cloned.buf(), grid.buf());
    assert!(grid.try_clone().is_err());
    drop(cloned);
    assert!(grid.try_clone().is_ok());
    drop(grid);
    assert!(tracker.alloc::<u8>(2 * bytes).is_ok());

    let short = AllocTracker::with_limit(bytes - 1);
    let error = AlignedGrid::<i32>::with_alloc_tracker(3, 4, Some(&short)).unwrap_err();
    assert_eq!(error.bytes(), bytes);
    assert!(short.alloc::<u8>(bytes - 1).is_ok());
}

#[test]
fn allocation_capacity_refusal_refunds_the_charge() {
    let tracker = AllocTracker::with_limit(usize::MAX);
    let width = usize::MAX / 2;
    // The alignment padding moves this u8 allocation over Vec's isize::MAX
    // capacity limit, so it fails without a request to the actual allocator.
    let error = AlignedGrid::<u8>::with_alloc_tracker(width, 1, Some(&tracker)).unwrap_err();
    assert_eq!(error.bytes(), width + 31);
    assert!(tracker.alloc::<u8>(usize::MAX).is_ok());
}

#[test]
fn dimension_and_byte_count_overflow_are_refusals() {
    assert!(AlignedGrid::<u8>::with_alloc_tracker(usize::MAX, 2, None).is_err());
    assert!(AlignedGrid::<u8>::with_alloc_tracker(usize::MAX, 1, None).is_err());
    assert!(AlignedGrid::<u32>::with_alloc_tracker(usize::MAX / 2, 1, None).is_err());
    assert!(AlignedGrid::<()>::with_alloc_tracker(1, 1, None).is_err());
    let tracker = AllocTracker::with_limit(32);
    assert!(tracker.alloc::<u32>(usize::MAX).is_err());
    assert!(tracker.alloc::<u8>(32).is_ok());
}
