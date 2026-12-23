//! WGSL compute kernels. Shares the renderer's device, never creates one.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-001 creates the crate. F-008 gives it the borrow side of the
//! device-sharing contract. F-125 adds checked dispatch and buffer pools.
//!
//! HLD section 31 is the whole specification for this crate, and its first
//! bullet is the one this file exists to enforce:
//!
//! > **Shares the renderer's device.** ocelli-compute never creates a
//! > wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot
//! > share textures, which would defeat the entire point.
//!
//! **This crate is not `no_std`**, unlike the other core crates, because wgpu
//! needs `std`. Deviation D-10.

#![doc(test(attr(forbid(unsafe_code))))]

use ocelli_render::{Caps, DeviceState, GpuContext, Tier, compute_available};
use wgpu::{Buffer, CommandEncoder, Limits};

mod filter;
#[cfg(not(target_arch = "wasm32"))]
mod frequency;
pub use filter::{FilterDispatchError, FilterKernel, filter_cpu};
#[cfg(not(target_arch = "wasm32"))]
pub use frequency::{FREQUENCY_SAMPLES, FREQUENCY_VALUES, FrequencyKernel};
pub use ocelli_render::filter::{Filter, FilterError, FilterKind};
mod pool;
mod region;
mod registration;
mod reslice;
mod volume_tensor;
pub use region::{GrowError, Region, RegionGrow, classify, grow_cpu};
pub use registration::{
    PreparedRegistration, RegistrationError, RegistrationRefinement, RegistrationRequest,
    RegistrationSource,
};
pub use reslice::{ResliceError, ResliceKernel, ReslicePlane, ResliceSource};
pub use volume_tensor::{VolumeTensorError, VolumeTensorPacker, VolumeTensorRegion};

pub use pool::{BufferPool, ComputeFrame, SizeClass};

/// What can go wrong in a dispatch.
///
/// Section 31 requires a kernel that cannot run to mark its feature **unavailable**,
/// and deviation D-07 generalises that: a feature that cannot run on the
/// resolved tier reports unavailable and never silently produces a different
/// answer. `Unavailable` is how that is said in a return type.
#[derive(Debug, thiserror::Error)]
pub enum ComputeError {
    /// The resolved tier cannot run this kernel and it declared no fallback.
    ///
    /// This is not an error path in the ordinary sense. It is the honest
    /// answer, and the caller's job is to report the feature unavailable
    /// rather than to substitute something that looks similar.
    #[error(
        "kernel requires tier {required:?}, session resolved tier {resolved:?}, and it declares no fallback"
    )]
    Unavailable {
        /// The tier the kernel asked for.
        required: Tier,
        /// The tier the session actually has.
        resolved: Tier,
    },

    /// The kernel asked for a workgroup the device cannot dispatch.
    ///
    /// Section 31: "Workgroup sizes come from `Caps`, never hardcoded. A
    /// hardcoded 256 is a portability bug waiting for a device that reports
    /// less."
    #[error("workgroup {requested:?} exceeds what this device allows")]
    Workgroup {
        /// What the kernel asked for.
        requested: [u32; 3],
    },
    /// The renderer reported loss of the device that owns these resources.
    #[error("the shared GPU device is lost")]
    DeviceLost,
    /// Prepared resources belong to a different renderer device.
    #[error("kernel resources belong to a different renderer device")]
    DeviceMismatch,
    /// The pool declaration has an empty, duplicate or unsupported size class.
    #[error("invalid compute buffer pool configuration")]
    InvalidPool,
    /// Preallocation would exceed the caller's byte budget.
    #[error("compute buffer pool needs {requested} bytes, budget is {budget}")]
    PoolBudget {
        /// Bytes required across all banks.
        requested: u64,
        /// Caller-supplied byte ceiling.
        budget: u64,
    },
    /// All reserved banks belong to outstanding command buffers.
    #[error("all compute buffer pool banks are busy")]
    PoolBusy,
    /// The frame has no unused scratch slot of the requested size.
    #[error("no compute scratch buffer can serve {bytes} bytes")]
    ScratchUnavailable {
        /// Requested logical bytes.
        bytes: u64,
    },
}

/// Where the caller should execute a kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchRoute {
    /// Record work on the renderer's compute-capable device.
    Gpu,
    /// Invoke the fallback the caller declared.
    Fallback,
}

/// Choose a GPU or a declared fallback before allocating resources.
///
/// # Errors
/// Returns Unavailable when the GPU cannot run the kernel and the caller
/// supplies no fallback.
pub fn dispatch_route(
    caps: &Caps,
    required: Tier,
    has_fallback: bool,
) -> Result<DispatchRoute, ComputeError> {
    if compute_available(caps) && required != Tier::Cpu {
        Ok(DispatchRoute::Gpu)
    } else if has_fallback {
        Ok(DispatchRoute::Fallback)
    } else {
        Err(ComputeError::Unavailable {
            required,
            resolved: caps.tier,
        })
    }
}

/// The shader families with supported CPU consumers. The display family
/// covers denoise, smooth, sharpen and gradient. Histogram and ROI use
/// the same modality-frequency pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelFamily {
    /// Connected segmentation, via `grow_cpu`.
    RegionGrow,
    /// Windowed display filtering, via the shared Rust filter evaluator.
    DisplayFilter,
    /// Modality histogram and ROI metrics, via the native CPU reductions.
    ModalityFrequencies,
    /// Standalone named and oblique planes, via the existing Rust reslice.
    VolumeReslice,
}

impl KernelFamily {
    /// Resolve before creating a pipeline or allocating its resources.
    #[must_use]
    pub fn route(self, caps: &Caps) -> DispatchRoute {
        match self {
            Self::RegionGrow
            | Self::DisplayFilter
            | Self::ModalityFrequencies
            | Self::VolumeReslice => {
                dispatch_route(caps, Tier::A, true).unwrap_or(DispatchRoute::Fallback)
            }
        }
    }

    fn require_gpu(self, caps: &Caps) -> Result<(), ComputeError> {
        match self.route(caps) {
            DispatchRoute::Gpu => Ok(()),
            DispatchRoute::Fallback => Err(ComputeError::Unavailable {
                required: Tier::A,
                resolved: caps.tier,
            }),
        }
    }
}

fn workgroup_fits(size: [u32; 3], limits: &Limits) -> bool {
    let axes = [
        limits.max_compute_workgroup_size_x,
        limits.max_compute_workgroup_size_y,
        limits.max_compute_workgroup_size_z,
    ];
    size.into_iter().zip(axes).all(|(n, max)| n > 0 && n <= max)
        && size
            .into_iter()
            .try_fold(1_u32, u32::checked_mul)
            .is_some_and(|n| n <= limits.max_compute_invocations_per_workgroup)
}

/// Everything a kernel is given for one dispatch, and nothing more.
///
/// A `ComputeCtx` borrows the renderer's [`GpuContext`] and encoder.
/// The owner and its borrow cannot escape through this context. Kernel
/// implementations must also avoid retaining cloned wgpu handles or
/// submitting to the shared queue through its borrowed handle.
///
/// The encoder is borrowed for the same reason and one more. Section 22
/// requires **one `queue.submit()` per frame** across all viewports, and a
/// kernel that owned its encoder would submit its own work.
pub struct ComputeCtx<'a> {
    gpu: &'a GpuContext,
    encoder: &'a mut CommandEncoder,
    scratch: Option<&'a pool::Bank>,
}

impl<'a> ComputeCtx<'a> {
    /// Borrow a context and an encoder for one dispatch.
    #[must_use]
    pub fn new(gpu: &'a GpuContext, encoder: &'a mut CommandEncoder) -> Self {
        Self {
            gpu,
            encoder,
            scratch: None,
        }
    }

    /// The shared context. Borrowed from a borrow, so still not ownable.
    #[must_use]
    pub fn gpu(&self) -> &GpuContext {
        self.gpu
    }

    /// The capabilities a kernel sizes its workgroup from.
    #[must_use]
    pub fn caps(&self) -> &Caps {
        self.gpu.caps()
    }

    /// The encoder this dispatch records into.
    pub fn encoder(&mut self) -> &mut CommandEncoder {
        self.encoder
    }

    /// Clamp a preferred one-dimensional workgroup to this device's limits.
    /// Zero means the requested width is zero or compute is unavailable.
    #[must_use]
    pub fn workgroup_1d(&self, preferred: u32) -> u32 {
        if !compute_available(self.caps()) {
            return 0;
        }
        let limits = self.gpu.device().limits();
        preferred
            .min(limits.max_compute_workgroup_size_x)
            .min(limits.max_compute_invocations_per_workgroup)
    }

    /// Validate a kernel and record its work into the current encoder.
    ///
    /// # Errors
    /// Returns a tier, lost device or workgroup refusal before calling the
    /// kernel. An error from the kernel itself is returned to the frame owner,
    /// which may discard the encoder if the kernel recorded partial work.
    pub fn dispatch(&mut self, kernel: &dyn Kernel) -> Result<(), ComputeError> {
        dispatch_route(self.caps(), kernel.tier(), false)?;
        if self.gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost);
        }
        let requested = kernel.workgroup(self.caps());
        if !workgroup_fits(requested, &self.gpu.device().limits()) {
            return Err(ComputeError::Workgroup { requested });
        }
        kernel.dispatch(self)
    }

    /// Reserve a scratch buffer from the current frame's smallest free class.
    /// Initialize any bytes the kernel reads. Keep bindings within this frame.
    ///
    /// # Errors
    /// Returns DeviceLost or ScratchUnavailable for an invalid or exhausted
    /// request or a context constructed without a pool.
    pub fn scratch(&self, bytes: u64) -> Result<&'a Buffer, ComputeError> {
        if self.gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost);
        }
        self.scratch
            .and_then(|bank| bank.take(bytes))
            .ok_or(ComputeError::ScratchUnavailable { bytes })
    }
}

/// HLD section 31's trait, with its signature as the specification gives it.
///
/// ```text
/// pub trait Kernel {
///     fn tier(&self) -> Tier; // A = WebGPU only, B = has fallback
///     fn workgroup(&self, caps: &Caps) -> [u32; 3];
///     fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
/// }
/// ```
///
/// F-125 provides the checked dispatch path. F-126 and later stories
/// supply product kernels and their declared fallbacks.
pub trait Kernel {
    /// The tier this kernel needs. Tier A means WebGPU only.
    fn tier(&self) -> Tier;

    /// The workgroup size, derived from `Caps` and never hardcoded.
    fn workgroup(&self, caps: &Caps) -> [u32; 3];

    /// Record this kernel's work into the borrowed encoder.
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
}

/// The crate's own name. The scaffold test asserts it matches Cargo's, which
/// is the one mistake a copy-pasted crate skeleton actually makes.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::{ComputeError, DispatchRoute, dispatch_route, workgroup_fits};
    use ocelli_render::{Caps, Tier};

    #[test]
    fn chooses_fallback_only_when_compute_is_unavailable() {
        for (tier, feature, gpu) in [
            (Tier::A, true, true),
            (Tier::A, false, false),
            (Tier::B, true, false),
            (Tier::Cpu, false, false),
        ] {
            let caps = Caps {
                tier,
                compute: feature,
                max_buffer: 64,
                max_tex_3d: 1,
            };
            let expected = if gpu {
                DispatchRoute::Gpu
            } else {
                DispatchRoute::Fallback
            };
            assert!(matches!(dispatch_route(&caps, Tier::A, true), Ok(route) if route == expected));
            assert_eq!(dispatch_route(&caps, Tier::A, false).is_ok(), gpu);
            assert!(matches!(
                dispatch_route(&caps, Tier::Cpu, true),
                Ok(DispatchRoute::Fallback)
            ));
        }
    }

    #[test]
    fn workgroups_check_each_axis_and_total_invocations() {
        let limits = wgpu::Limits {
            max_compute_workgroup_size_x: 32,
            max_compute_workgroup_size_y: 16,
            max_compute_workgroup_size_z: 8,
            max_compute_invocations_per_workgroup: 64,
            ..wgpu::Limits::default()
        };
        assert!(workgroup_fits([16, 4, 1], &limits));
        for bad in [[0, 1, 1], [33, 1, 1], [1, 17, 1], [1, 1, 9], [16, 8, 1]] {
            assert!(!workgroup_fits(bad, &limits), "{bad:?}");
        }
        let wide = wgpu::Limits {
            max_compute_workgroup_size_x: u32::MAX,
            max_compute_workgroup_size_y: u32::MAX,
            max_compute_invocations_per_workgroup: u32::MAX,
            ..limits
        };
        assert!(!workgroup_fits([u32::MAX, 2, 1], &wide));
    }

    #[test]
    fn scaffold_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }

    /// `Unavailable` names both tiers, because "unavailable" without the two
    /// tiers is a message nobody can act on.
    ///
    /// **Each tier is asserted with the role it plays, not on its own.**
    /// Deviation D-07's rule is that a feature which cannot run on the resolved
    /// tier reports that honestly, and a message naming the wrong side as the
    /// deficient one is that report inverted: a tier C session refusing a tier
    /// A kernel would say "kernel requires tier Cpu, session resolved tier A",
    /// which sends a reader looking for a broken kernel instead of a machine
    /// without a GPU. Asserting `contains("tier A")` and `contains("tier Cpu")`
    /// separately holds either way round, so the substrings below carry the
    /// noun that binds each tier to its side.
    #[test]
    fn unavailable_names_the_required_and_resolved_tiers() {
        let error = ComputeError::Unavailable {
            required: Tier::A,
            resolved: Tier::Cpu,
        };
        let text = error.to_string();
        assert!(text.contains("requires tier A"), "{text}");
        assert!(text.contains("resolved tier Cpu"), "{text}");
        assert!(text.contains("no fallback"), "{text}");
    }

    /// The same message with the tiers the other way round, so neither
    /// direction can be satisfied by a formatter that prints one tier twice.
    #[test]
    fn unavailable_does_not_read_the_same_with_the_tiers_swapped() {
        let one = ComputeError::Unavailable {
            required: Tier::A,
            resolved: Tier::Cpu,
        }
        .to_string();
        let other = ComputeError::Unavailable {
            required: Tier::Cpu,
            resolved: Tier::A,
        }
        .to_string();
        assert_ne!(one, other);
        assert!(other.contains("requires tier Cpu"), "{other}");
        assert!(other.contains("resolved tier A"), "{other}");
    }

    /// `Workgroup` names the workgroup it refused.
    ///
    /// Its sibling above has a test and this variant's `Display` was executed
    /// by nothing, so blanking its `#[error(...)]` string left this crate
    /// green. HLD section 31 makes the workgroup the one number that must never
    /// be hardcoded, which is precisely why the refusal has to print the number
    /// that was asked for. The sibling's reason applies unchanged: a message
    /// without its operands is a message nobody can act on.
    #[test]
    fn workgroup_names_the_size_it_refused() {
        let text = ComputeError::Workgroup {
            requested: [512, 2, 1],
        }
        .to_string();
        assert!(text.contains("workgroup"), "{text}");
        assert!(text.contains("[512, 2, 1]"), "{text}");
    }
}
