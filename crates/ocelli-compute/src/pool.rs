//! Preallocated storage and copy buffers grouped by frame lifetime.

use std::cell::Cell;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use ocelli_render::{DeviceState, GpuContext, Tier};
use wgpu::{Buffer, BufferDescriptor, BufferUsages, CommandBuffer, CommandEncoder};

use crate::{ComputeCtx, ComputeError, dispatch_route};

/// Per-frame capacity for scratch buffers of a particular size.
#[derive(Debug, Clone, Copy)]
pub struct SizeClass {
    /// Minimum bytes in each buffer, rounded up to a power of two.
    pub bytes: u64,
    /// Number of buffers of this class available within each frame.
    pub slots: usize,
}

struct Slot {
    buffer: Buffer,
    used: Cell<bool>,
}

pub(super) struct Bank {
    slots: Vec<Slot>,
    busy: Arc<AtomicBool>,
}

impl Bank {
    pub(super) fn take(&self, bytes: u64) -> Option<&Buffer> {
        if bytes == 0 {
            return None;
        }
        self.slots
            .iter()
            .find(|slot| slot.buffer.size() >= bytes && !slot.used.get())
            .map(|slot| {
                slot.used.set(true);
                &slot.buffer
            })
    }
}

struct Retire(Arc<AtomicBool>);

impl Drop for Retire {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Bounded scratch for one renderer device. Recreate it after device recovery.
pub struct BufferPool<'gpu> {
    gpu: &'gpu GpuContext,
    banks: Vec<Bank>,
}

impl<'gpu> BufferPool<'gpu> {
    /// Allocate banks before entering the frame loop. All scratch buffers
    /// support storage binding and GPU copy in both directions.
    ///
    /// # Errors
    /// Refuses unsupported tiers and lost devices, invalid classes, budget
    /// overruns and declarations too large to represent.
    pub fn new(
        gpu: &'gpu GpuContext,
        frames: usize,
        classes: &[SizeClass],
        budget: u64,
    ) -> Result<Self, ComputeError> {
        dispatch_route(gpu.caps(), Tier::A, false)?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost);
        }
        let limits = gpu.device().limits();
        let ceiling = limits
            .max_buffer_size
            .min(gpu.caps().max_buffer)
            .min(limits.max_storage_buffer_binding_size);
        let (classes, slots) = layout(frames, classes, ceiling, budget)?;
        let mut banks = Vec::new();
        banks
            .try_reserve_exact(frames)
            .map_err(|_| ComputeError::InvalidPool)?;
        for _ in 0..frames {
            let mut buffers = Vec::new();
            buffers
                .try_reserve_exact(slots)
                .map_err(|_| ComputeError::InvalidPool)?;
            for class in &classes {
                for _ in 0..class.slots {
                    buffers.push(Slot {
                        buffer: gpu.device().create_buffer(&BufferDescriptor {
                            label: Some("ocelli compute scratch"),
                            size: class.bytes,
                            usage: BufferUsages::STORAGE
                                | BufferUsages::COPY_SRC
                                | BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        }),
                        used: Cell::new(false),
                    });
                }
            }
            banks.push(Bank {
                slots: buffers,
                busy: Arc::new(AtomicBool::new(false)),
            });
        }
        Ok(Self { gpu, banks })
    }

    /// Start encoding in an available bank, without waiting for the GPU.
    ///
    /// # Errors
    /// Refuses when every bank is still outstanding or the device was lost.
    pub fn begin_frame(&mut self) -> Result<ComputeFrame<'_>, ComputeError> {
        if self.gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost);
        }
        let bank = self
            .banks
            .iter()
            .find(|bank| !bank.busy.load(Ordering::Acquire))
            .ok_or(ComputeError::PoolBusy)?;
        for slot in &bank.slots {
            slot.used.set(false);
        }
        let encoder = self
            .gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ocelli compute frame"),
            });
        Ok(ComputeFrame {
            gpu: self.gpu,
            bank,
            encoder,
        })
    }
}

/// An encoder and its exclusive scratch bank for one frame.
pub struct ComputeFrame<'a> {
    gpu: &'a GpuContext,
    bank: &'a Bank,
    encoder: CommandEncoder,
}

impl ComputeFrame<'_> {
    /// Borrow this frame to encode kernels and downstream commands.
    pub fn context(&mut self) -> ComputeCtx<'_> {
        ComputeCtx {
            gpu: self.gpu,
            encoder: &mut self.encoder,
            scratch: Some(self.bank),
        }
    }

    /// Finish encoding for the frame owner to submit with any rendering.
    ///
    /// Keeps the scratch bank reserved until the submitted commands complete,
    /// or until the command buffer is dropped without submission.
    ///
    /// # Errors
    /// Refuses if loss was observed before finishing.
    pub fn finish(self) -> Result<CommandBuffer, ComputeError> {
        if self.gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost);
        }
        self.bank.busy.store(true, Ordering::Release);
        let retirement = Retire(Arc::clone(&self.bank.busy));
        self.encoder
            .on_submitted_work_done(move || drop(retirement));
        Ok(self.encoder.finish())
    }
}

fn layout(
    frames: usize,
    sizes: &[SizeClass],
    class_limit: u64,
    budget: u64,
) -> Result<(Vec<SizeClass>, usize), ComputeError> {
    if frames == 0 || sizes.is_empty() {
        return Err(ComputeError::InvalidPool);
    }
    let mut classes = Vec::new();
    classes
        .try_reserve_exact(sizes.len())
        .map_err(|_| ComputeError::InvalidPool)?;
    for size in sizes {
        if size.bytes == 0 || size.slots == 0 {
            return Err(ComputeError::InvalidPool);
        }
        let bytes = size
            .bytes
            .max(4)
            .checked_next_power_of_two()
            .ok_or(ComputeError::InvalidPool)?;
        if bytes > class_limit {
            return Err(ComputeError::InvalidPool);
        }
        classes.push(SizeClass {
            bytes,
            slots: size.slots,
        });
    }
    classes.sort_unstable_by_key(|class| class.bytes);
    if classes
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left.bytes == right.bytes))
    {
        return Err(ComputeError::InvalidPool);
    }

    let mut count = 0_usize;
    let mut bytes = 0_u64;
    for class in &classes {
        count = count
            .checked_add(class.slots)
            .ok_or(ComputeError::InvalidPool)?;
        let slots = u64::try_from(class.slots).map_err(|_| ComputeError::InvalidPool)?;
        let charge = class
            .bytes
            .checked_mul(slots)
            .ok_or(ComputeError::InvalidPool)?;
        bytes = bytes.checked_add(charge).ok_or(ComputeError::InvalidPool)?;
    }
    let frames = u64::try_from(frames).map_err(|_| ComputeError::InvalidPool)?;
    let requested = bytes.checked_mul(frames).ok_or(ComputeError::InvalidPool)?;
    if requested > budget {
        return Err(ComputeError::PoolBudget { requested, budget });
    }
    Ok((classes, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_classes_round_up_and_charge_every_bank() -> Result<(), ComputeError> {
        let sizes = [
            SizeClass { bytes: 9, slots: 2 },
            SizeClass { bytes: 1, slots: 1 },
        ];
        let (sized, count) = layout(2, &sizes, 16, 72)?;
        assert_eq!(count, 3);
        assert_eq!(
            sized.iter().map(|class| class.bytes).collect::<Vec<_>>(),
            [4, 16]
        );
        assert!(matches!(
            layout(2, &sizes, 16, 71),
            Err(ComputeError::PoolBudget {
                requested: 72,
                budget: 71
            })
        ));
        assert!(matches!(
            layout(2, &sizes, 15, 72),
            Err(ComputeError::InvalidPool)
        ));
        Ok(())
    }

    #[test]
    fn invalid_or_overflowing_pool_declarations_refuse() {
        let valid = SizeClass { bytes: 4, slots: 1 };
        for (frames, classes) in [
            (0, vec![valid]),
            (1, vec![]),
            (1, vec![SizeClass { bytes: 0, slots: 1 }]),
            (1, vec![SizeClass { bytes: 4, slots: 0 }]),
            (1, vec![valid, SizeClass { bytes: 3, slots: 1 }]),
            (
                1,
                vec![SizeClass {
                    bytes: u64::MAX,
                    slots: 1,
                }],
            ),
            (
                32,
                vec![SizeClass {
                    bytes: 1 << 62,
                    slots: 1,
                }],
            ),
        ] {
            assert!(matches!(
                layout(frames, &classes, u64::MAX, u64::MAX),
                Err(ComputeError::InvalidPool)
            ));
        }
    }
}
