use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Allocation tracker with total memory limit.
#[derive(Debug, Clone)]
pub struct AllocTracker {
    inner: TrackerOwner,
}

#[derive(Debug)]
struct AllocTrackerInner {
    bytes_left: AtomicUsize,
}

const RECONSTRUCTION_SLOTS: usize = 8;
const RECONSTRUCTION_COMPONENTS: usize = 5;
static RECONSTRUCTION_TRACKERS: [TrackerSlot; RECONSTRUCTION_SLOTS] =
    [const { TrackerSlot::new() }; RECONSTRUCTION_SLOTS];

#[derive(Debug)]
struct TrackerSlot {
    references: AtomicUsize,
    components: [AllocTrackerInner; RECONSTRUCTION_COMPONENTS],
    phase: AllocTrackerInner,
}

impl TrackerSlot {
    const fn new() -> Self {
        Self {
            references: AtomicUsize::new(0),
            components: [const { AllocTrackerInner::new(0) }; RECONSTRUCTION_COMPONENTS],
            phase: AllocTrackerInner::new(0),
        }
    }

    fn claim(slots: &'static [Self]) -> Result<&'static Self, ReconstructionTrackersBusy> {
        slots
            .iter()
            .find(|slot| {
                slot.references
                    .compare_exchange(
                        0,
                        RECONSTRUCTION_COMPONENTS,
                        Ordering::Acquire,
                        Ordering::Relaxed,
                    )
                    .is_ok()
            })
            .ok_or(ReconstructionTrackersBusy)
    }

    fn retain(&'static self) -> &'static Self {
        // A live owner keeps the slot claimed. Saturation in the event of
        // leaked owners prevents reuse rather than wrapping.
        let _ = self
            .references
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                Some(count.saturating_add(1))
            });
        self
    }

    fn release(&self) {
        let _ = self
            .references
            .fetch_update(Ordering::Release, Ordering::Relaxed, |count| {
                (count != usize::MAX).then(|| count.saturating_sub(1))
            });
    }
}

/// No process-local JPEG reconstruction phase slot was available to this claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconstructionTrackersBusy;

impl std::fmt::Display for ReconstructionTrackersBusy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("no JPEG reconstruction tracker pair is available")
    }
}

impl std::error::Error for ReconstructionTrackersBusy {}

#[derive(Debug)]
enum TrackerOwner {
    Shared(Arc<AllocTrackerInner>),
    Phase(&'static TrackerSlot, usize),
}

impl TrackerOwner {
    fn balance(&self) -> &AllocTrackerInner {
        match self {
            Self::Shared(inner) => inner,
            Self::Phase(slot, component) => &slot.components[*component],
        }
    }
    fn reserve(&self, bytes: usize) -> Result<(), crate::OutOfMemory> {
        let component = self.balance();
        component.reserve(bytes)?;
        if let Self::Phase(slot, _) = self
            && let Err(error) = slot.phase.reserve(bytes)
        {
            component.refund(bytes);
            return Err(error);
        }
        Ok(())
    }

    fn refund(&self, bytes: usize) {
        self.balance().refund(bytes);
        if let Self::Phase(slot, _) = self {
            slot.phase.refund(bytes);
        }
    }
}

impl Clone for TrackerOwner {
    fn clone(&self) -> Self {
        match self {
            Self::Shared(inner) => Self::Shared(Arc::clone(inner)),
            Self::Phase(slot, component) => Self::Phase(slot.retain(), *component),
        }
    }
}

impl Drop for TrackerOwner {
    fn drop(&mut self) {
        match self {
            Self::Shared(_) => {}
            Self::Phase(slot, _) => slot.release(),
        }
    }
}

impl AllocTracker {
    /// Creates a memory allocation tracker with allowed allocation limit.
    pub fn with_limit(bytes_left: usize) -> Self {
        Self {
            inner: TrackerOwner::Shared(Arc::new(AllocTrackerInner::new(bytes_left))),
        }
    }

    /// Claim one phase account shared by five independently capped owners.
    ///
    /// Every charged allocation debits its own component and the same live
    /// phase balance. The slot stays claimed until all trackers and handles drop.
    pub fn try_reconstruction_phase(
        phase: usize,
        components: [usize; RECONSTRUCTION_COMPONENTS],
    ) -> Result<[Self; RECONSTRUCTION_COMPONENTS], ReconstructionTrackersBusy> {
        Self::claim_phase(&RECONSTRUCTION_TRACKERS, phase, components)
    }

    fn claim_phase(
        slots: &'static [TrackerSlot],
        phase: usize,
        components: [usize; RECONSTRUCTION_COMPONENTS],
    ) -> Result<[Self; RECONSTRUCTION_COMPONENTS], ReconstructionTrackersBusy> {
        let slot = TrackerSlot::claim(slots)?;
        slot.phase.bytes_left.store(phase, Ordering::Relaxed);
        for (balance, bytes) in slot.components.iter().zip(components) {
            balance.bytes_left.store(bytes, Ordering::Relaxed);
        }
        Ok(std::array::from_fn(|component| Self {
            inner: TrackerOwner::Phase(slot, component),
        }))
    }

    /// Charge one allocation whose owner supplies a matching refund callback.
    ///
    /// Prefer `alloc` when the owner can carry a handle. A failed charge
    /// reserves nothing. The owner must refund each successful charge once,
    /// before releasing this tracker.
    pub fn reserve_bytes(&self, bytes: usize) -> Result<(), crate::OutOfMemory> {
        self.inner.reserve(bytes)
    }

    /// Refund bytes from a successful matching `reserve_bytes` call.
    pub fn refund_bytes(&self, bytes: usize) {
        self.inner.refund(bytes);
    }

    /// Records an allocation of `count` number of `T`, and returns handle of the record.
    ///
    /// Returns an error if the allocation exceeds the current limit.
    pub fn alloc<T>(&self, count: usize) -> Result<AllocHandle, crate::OutOfMemory> {
        let bytes = count
            .checked_mul(std::mem::size_of::<T>())
            .ok_or_else(|| crate::OutOfMemory::new(usize::MAX))?;
        self.inner.reserve(bytes)?;
        Ok(AllocHandle {
            bytes,
            inner: self.inner.clone(),
        })
    }

    /// Expands the current limit by `by_bytes` bytes.
    pub fn expand_limit(&self, by_bytes: usize) {
        self.inner
            .balance()
            .bytes_left
            .fetch_add(by_bytes, Ordering::Relaxed);
    }

    /// Shrinks the current limit by `by_bytes` bytes.
    ///
    /// Returns an error if the total amount of current allocation doesn't allow shrinking the
    /// limit.
    pub fn shrink_limit(&self, by_bytes: usize) -> Result<(), crate::OutOfMemory> {
        let result = self.inner.balance().bytes_left.fetch_update(
            Ordering::Relaxed,
            Ordering::Relaxed,
            |bytes_left| bytes_left.checked_sub(by_bytes),
        );

        if result.is_ok() {
            Ok(())
        } else {
            Err(crate::OutOfMemory::new(by_bytes))
        }
    }
}

impl AllocTrackerInner {
    const fn new(bytes_left: usize) -> Self {
        Self {
            bytes_left: AtomicUsize::new(bytes_left),
        }
    }

    fn refund(&self, bytes: usize) {
        let previous = self.bytes_left.fetch_add(bytes, Ordering::Relaxed);
        tracing::trace!(bytes, left = previous + bytes, "Released allocation handle");
    }

    fn reserve(&self, bytes: usize) -> Result<(), crate::OutOfMemory> {
        let result =
            self.bytes_left
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |bytes_left| {
                    bytes_left.checked_sub(bytes)
                });
        match result {
            Ok(previous) => {
                tracing::trace!(bytes, left = previous - bytes, "Reserved allocation bytes");
                Ok(())
            }
            Err(left) => {
                tracing::trace!(bytes, left, "Allocation failed");
                Err(crate::OutOfMemory::new(bytes))
            }
        }
    }
}

/// Allocation handle.
#[derive(Debug)]
pub struct AllocHandle {
    bytes: usize,
    inner: TrackerOwner,
}

impl Drop for AllocHandle {
    fn drop(&mut self) {
        self.inner.refund(self.bytes);
        self.bytes = 0;
    }
}

impl AllocHandle {
    /// Extend a retained charge without allocating another handle.
    pub fn extend(&mut self, bytes: usize) -> Result<(), crate::OutOfMemory> {
        let total = self
            .bytes
            .checked_add(bytes)
            .ok_or_else(|| crate::OutOfMemory::new(usize::MAX))?;
        self.inner.reserve(bytes)?;
        self.bytes = total;
        Ok(())
    }

    /// Returns the tracker the handle belongs to.
    pub fn tracker(&self) -> AllocTracker {
        AllocTracker {
            inner: self.inner.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AllocTracker, RECONSTRUCTION_SLOTS, ReconstructionTrackersBusy, TrackerSlot};

    #[test]
    fn failed_extension_preserves_the_previous_charge() {
        let tracker = AllocTracker::with_limit(5);
        let mut charge = tracker.alloc::<u8>(2).unwrap();
        assert!(charge.extend(4).is_err());
        assert!(tracker.alloc::<u8>(3).is_ok());
        charge.extend(3).unwrap();
        assert!(tracker.alloc::<u8>(1).is_err());
        drop(charge);
        assert!(tracker.alloc::<u8>(5).is_ok());
    }

    #[test]
    fn phase_component_and_aggregate_refusals_keep_held_charges_and_refund() {
        static SLOTS: [TrackerSlot; 1] = [const { TrackerSlot::new() }];
        let [one, two, three, four, five] =
            AllocTracker::claim_phase(&SLOTS, 23, [6, 5, 5, 6, 7]).unwrap();
        let mut grow = one.alloc::<u8>(3).unwrap();
        let held_two = two.alloc::<u8>(5).unwrap();
        let held_three = three.alloc::<u8>(4).unwrap();
        four.reserve_bytes(5).unwrap();
        let held_five = five.alloc::<u8>(6).unwrap();
        assert!(grow.extend(1).is_err());
        assert!(five.alloc::<u8>(1).is_err());
        assert!(two.alloc::<u8>(1).is_err());
        drop(held_three);
        grow.extend(3).unwrap();
        assert!(grow.extend(1).is_err());
        assert!(five.alloc::<u8>(1).is_ok());
        four.refund_bytes(5);
        let took_refund = three.alloc::<u8>(5).unwrap();
        drop((grow, held_two, held_five, one, two, three, four, five));
        assert!(matches!(
            AllocTracker::claim_phase(&SLOTS, 15, [3; 5]),
            Err(ReconstructionTrackersBusy)
        ));
        drop(took_refund);
        for cap in [14, 15] {
            let trackers = AllocTracker::claim_phase(&SLOTS, cap, [3; 5]).unwrap();
            let charges = trackers.each_ref().map(|tracker| tracker.alloc::<u8>(3));
            assert!(charges[..4].iter().all(Result::is_ok));
            assert_eq!(charges[4].is_ok(), cap == 15);
        }
    }

    #[test]
    fn held_handles_keep_every_phase_slot_busy_until_its_last_owner_drops() {
        let phases: [_; RECONSTRUCTION_SLOTS] =
            std::array::from_fn(|_| AllocTracker::try_reconstruction_phase(10, [2; 5]).unwrap());
        assert!(matches!(
            AllocTracker::try_reconstruction_phase(15, [3; 5]),
            Err(ReconstructionTrackersBusy)
        ));
        let held = phases.map(|trackers| {
            let [one, two, three, four, five] = trackers
                .each_ref()
                .map(|tracker| tracker.alloc::<u8>(2).unwrap());
            for tracker in trackers {
                assert!(tracker.alloc::<u8>(1).is_err());
            }
            drop((one, two, three, four));
            five
        });
        assert!(matches!(
            AllocTracker::try_reconstruction_phase(15, [3; 5]),
            Err(ReconstructionTrackersBusy)
        ));
        drop(held);
        let reused = AllocTracker::try_reconstruction_phase(15, [3; 5]).unwrap();
        for tracker in &reused {
            assert!(tracker.alloc::<u8>(4).is_err());
        }
        let _full = reused.map(|tracker| tracker.alloc::<u8>(3).unwrap());
    }

    #[test]
    fn concurrent_phases_have_independent_balances_and_hold_live_clones() {
        static SLOTS: [TrackerSlot; 2] = [const { TrackerSlot::new() }; 2];
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|workers| {
            let barrier = &barrier;
            for quota in [5, 9] {
                workers.spawn(move || {
                    let owners = AllocTracker::claim_phase(&SLOTS, 5 * quota, [quota + 1; 5])
                        .ok()
                        .and_then(|mut trackers| {
                            let held = trackers[4].alloc::<u8>(quota).ok()?;
                            trackers[4] = held.tracker();
                            Some(trackers.each_ref().map(Clone::clone))
                        });
                    barrier.wait();
                    let charges = owners.as_ref().map(|trackers| {
                        trackers
                            .each_ref()
                            .map(|tracker| tracker.alloc::<u8>(quota))
                    });
                    let closed = AllocTracker::claim_phase(&SLOTS, 5, [1; 5]);
                    barrier.wait();
                    let charges = charges.unwrap();
                    assert!(charges.iter().all(Result::is_ok));
                    let owners = owners.unwrap();
                    assert!(owners[0].alloc::<u8>(1).is_err());
                    assert!(matches!(closed, Err(ReconstructionTrackersBusy)));
                });
            }
        });
        assert!(AllocTracker::claim_phase(&SLOTS, 5, [1; 5]).is_ok());
    }

    #[test]
    fn a_handle_moved_to_another_thread_keeps_the_phase_claimed() {
        static SLOTS: [TrackerSlot; 1] = [TrackerSlot::new()];
        let owners = AllocTracker::claim_phase(&SLOTS, 9, [1, 1, 1, 1, 5]).unwrap();
        let held = owners[4].alloc::<u8>(5).unwrap();
        drop(owners);
        let (release, released) = std::sync::mpsc::sync_channel(0);
        let closed = std::thread::scope(|workers| {
            workers.spawn(move || {
                released.recv().unwrap();
                drop(held);
            });
            let closed = AllocTracker::claim_phase(&SLOTS, 14, [3; 5]);
            release.send(()).unwrap();
            closed
        });
        assert!(matches!(closed, Err(ReconstructionTrackersBusy)));
        let reused = AllocTracker::claim_phase(&SLOTS, 14, [3; 5]).unwrap();
        let held = reused.each_ref().map(|tracker| tracker.alloc::<u8>(3));
        assert!(held[..4].iter().all(Result::is_ok));
        assert!(held[4].is_err());
        drop(held);
        assert!(reused[4].alloc::<u8>(3).is_ok());
    }
}
