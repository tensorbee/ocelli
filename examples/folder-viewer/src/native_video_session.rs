//! macOS decoder handles and the borrowed-byte calls into their C owner.
use crate::held::InflightCharge;
use crate::native_video_abi::{
    NATIVE_VIDEO_ADAPTER, NativeVideoAdapter, NativeVideoConfig, NativeVideoCrop, NativeVideoTime,
    OutputBytes, VideoBytes, VideoParameterSets,
};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

/// Allocation failure, hardware exhaustion or unsupported data, as named by VideoToolbox.
/// CoreMedia errors only indicate a malformed packet after admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeDecodeError {
    Unavailable,
    Busy,
    // A submission already reached VideoToolbox. Its decode cursor is
    // no longer safe to reuse after a platform refusal.
    SubmitBusy,
    Invalid,
}

#[cfg(target_os = "macos")]
fn status(value: i32) -> Result<(), NativeDecodeError> {
    match value {
        0 => Ok(()),
        // VTErrors.h: allocation failed and decoder not available now.
        -12904 | -12913 => Err(NativeDecodeError::Busy),
        // VTErrors.h: decoder does not support the requested data format.
        -12910 => Err(NativeDecodeError::Unavailable),
        _ => Err(NativeDecodeError::Invalid),
    }
}

#[cfg(target_os = "linux")]
fn status(value: i32) -> Result<(), NativeDecodeError> {
    match value {
        0 => Ok(()),
        // VA_SHIM_BUSY and VA_SHIM_ALLOC: the reference pool or an allocation
        // is exhausted. The submitted session is retired for a fresh retry.
        -3 | -4 => Err(NativeDecodeError::Busy),
        // VA_SHIM_UNSUPPORTED and VA_SHIM_DEVICE: the driver, device or
        // profile is not usable. The portable producer takes over before
        // publication, or a fresh session is opened on the next request.
        -1 | -5 => Err(NativeDecodeError::Unavailable),
        // VA_SHIM_BAD_DATA and VA_SHIM_STALE.
        _ => Err(NativeDecodeError::Invalid),
    }
}

pub(crate) struct NativeVideoSession {
    adapter: &'static NativeVideoAdapter,
    handle: NonZeroUsize,
    config: NativeVideoConfig,
    surface_bound: NonZeroUsize,
}

impl NativeVideoSession {
    pub(crate) fn open(
        config: NativeVideoConfig,
        parameter_sets: &[&[u8]],
    ) -> Result<Self, NativeDecodeError> {
        let adapter = NATIVE_VIDEO_ADAPTER
            .get()
            .ok_or(NativeDecodeError::Unavailable)?;
        let mut sets = Vec::new();
        sets.try_reserve_exact(parameter_sets.len())
            .map_err(|_| NativeDecodeError::Busy)?;
        sets.extend(parameter_sets.iter().map(|set| VideoBytes {
            ptr: set.as_ptr(),
            len: set.len(),
        }));
        let opened = (adapter.open)(
            config,
            VideoParameterSets {
                ptr: sets.as_ptr(),
                len: sets.len(),
            },
        );
        status(opened.status)?;
        let handle = NonZeroUsize::new(opened.session).ok_or(NativeDecodeError::Invalid)?;
        let Some(surface_bound) = NonZeroUsize::new(opened.surface_bound) else {
            (adapter.close)(handle.get());
            return Err(NativeDecodeError::Invalid);
        };
        Ok(Self {
            adapter,
            handle,
            config,
            surface_bound,
        })
    }

    pub(crate) fn surface_bound(&self) -> usize {
        self.surface_bound.get()
    }

    pub(crate) fn submit(
        &mut self,
        packet: &[u8],
        time: NativeVideoTime,
        counter: Arc<AtomicUsize>,
    ) -> Result<NativeVideoSurface, NativeDecodeError> {
        let bound = self.surface_bound();
        let charge = InflightCharge::new(counter, bound).map_err(|_| NativeDecodeError::Busy)?;
        let output = (self.adapter.submit)(
            self.handle.get(),
            VideoBytes {
                ptr: packet.as_ptr(),
                len: packet.len(),
            },
            time,
        );
        status(output.status).map_err(|error| {
            if error == NativeDecodeError::Busy {
                NativeDecodeError::SubmitBusy
            } else {
                error
            }
        })?;
        let handle = NonZeroUsize::new(output.surface).ok_or(NativeDecodeError::Invalid)?;
        if output.allocated == 0 || output.allocated > bound {
            (self.adapter.release_surface)(handle.get());
            return Err(NativeDecodeError::Invalid);
        }
        let mut surface = NativeVideoSurface {
            adapter: self.adapter,
            handle,
            config: self.config,
            time: output.time,
            charge,
        };
        surface
            .charge
            .resize(output.allocated)
            .map_err(|_| NativeDecodeError::Busy)?;
        Ok(surface)
    }
}

impl Drop for NativeVideoSession {
    fn drop(&mut self) {
        (self.adapter.close)(self.handle.get());
    }
}

pub(crate) struct NativeVideoSurface {
    adapter: &'static NativeVideoAdapter,
    handle: NonZeroUsize,
    config: NativeVideoConfig,
    time: NativeVideoTime,
    charge: InflightCharge,
}

impl NativeVideoSurface {
    #[cfg(test)]
    pub(crate) fn allocated(&self) -> usize {
        self.charge.bytes()
    }

    pub(crate) fn matches_time(&self, time: NativeVideoTime) -> bool {
        self.time.scale > 0
            && time.scale > 0
            && i128::from(self.time.ticks) * i128::from(time.scale)
                == i128::from(time.ticks) * i128::from(self.time.scale)
    }

    pub(crate) fn copy_crop(
        &self,
        crop: NativeVideoCrop,
        destination: &mut [u8],
    ) -> Result<(), NativeDecodeError> {
        let result = (self.adapter.copy_crop)(
            self.handle.get(),
            self.config,
            crop,
            OutputBytes {
                ptr: destination.as_mut_ptr(),
                len: destination.len(),
            },
        );
        if result == 1 {
            Ok(())
        } else {
            Err(NativeDecodeError::Invalid)
        }
    }
}

impl Drop for NativeVideoSurface {
    fn drop(&mut self) {
        (self.adapter.release_surface)(self.handle.get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::native_video_abi::{NativeVideoOpened, NativeVideoOutput};
    use std::sync::atomic::Ordering;

    static SUBMISSIONS: AtomicUsize = AtomicUsize::new(0);
    static RELEASES: AtomicUsize = AtomicUsize::new(0);

    // The platform's own "decoder not available now" status. The adapter maps
    // it to Busy, and a submission that already reached the device becomes
    // SubmitBusy.
    #[cfg(target_os = "macos")]
    const BUSY_STATUS: i32 = -12913;
    #[cfg(target_os = "linux")]
    const BUSY_STATUS: i32 = -3;
    #[cfg(target_os = "macos")]
    const UNSUPPORTED_STATUS: i32 = -12910;
    #[cfg(target_os = "linux")]
    const UNSUPPORTED_STATUS: i32 = -1;

    static TEST_ADAPTER: NativeVideoAdapter = NativeVideoAdapter {
        open: test_open,
        submit: test_submit,
        copy_crop: test_copy,
        release_surface: test_release,
        close: test_close,
    };

    extern "C" fn test_submit(
        _: usize,
        packet: VideoBytes,
        time: NativeVideoTime,
    ) -> NativeVideoOutput {
        SUBMISSIONS.fetch_add(1, Ordering::Relaxed);
        if packet.len == 2 {
            return NativeVideoOutput {
                status: BUSY_STATUS,
                surface: 0,
                time,
                allocated: 0,
            };
        }
        NativeVideoOutput {
            status: 0,
            surface: 2,
            time,
            allocated: 60,
        }
    }

    extern "C" fn test_copy(
        _: usize,
        _: NativeVideoConfig,
        _: NativeVideoCrop,
        _: OutputBytes,
    ) -> u8 {
        0
    }

    extern "C" fn test_release(_: usize) {
        RELEASES.fetch_add(1, Ordering::Relaxed);
    }

    extern "C" fn test_close(_: usize) {}

    extern "C" fn test_open(_: NativeVideoConfig, _: VideoParameterSets) -> NativeVideoOpened {
        NativeVideoOpened {
            status: UNSUPPORTED_STATUS,
            session: 0,
            surface_bound: 0,
        }
    }

    #[test]
    fn a_surface_must_be_charged_before_submission_and_until_release()
    -> Result<(), NativeDecodeError> {
        let mut session = NativeVideoSession {
            adapter: &TEST_ADAPTER,
            handle: NonZeroUsize::MIN,
            config: NativeVideoConfig {
                codec: 1,
                chroma_depth: 8,
                full_range: 0,
                nal_length_size: 4,
            },
            surface_bound: NonZeroUsize::new(80).ok_or(NativeDecodeError::Invalid)?,
        };
        let time = NativeVideoTime { ticks: 3, scale: 2 };
        let full = Arc::new(AtomicUsize::new(usize::MAX - 70));
        assert!(matches!(
            session.submit(&[1], time, Arc::clone(&full)),
            Err(NativeDecodeError::Busy)
        ));
        assert_eq!(
            SUBMISSIONS.load(Ordering::Relaxed),
            0,
            "no packet without sufficient reservation"
        );
        assert_eq!(full.load(Ordering::Relaxed), usize::MAX - 70);

        let available = Arc::new(AtomicUsize::new(0));
        let surface = session.submit(&[1], time, Arc::clone(&available))?;
        assert_eq!(SUBMISSIONS.load(Ordering::Relaxed), 1);
        assert_eq!(surface.allocated(), 60);
        assert_eq!(
            available.load(Ordering::Relaxed),
            60,
            "charge reconciles to actual bytes"
        );
        assert_eq!(RELEASES.load(Ordering::Relaxed), 0);

        drop(surface);
        assert_eq!(RELEASES.load(Ordering::Relaxed), 1);
        assert_eq!(
            available.load(Ordering::Relaxed),
            0,
            "release retires the full charge"
        );
        assert!(
            matches!(
                session.submit(&[1, 2], time, Arc::clone(&available)),
                Err(NativeDecodeError::SubmitBusy)
            ),
            "a device-side busy result must retire the submitted session"
        );
        assert_eq!(available.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn normal_entry_registers_the_macos_adapter() {
        assert!(
            NATIVE_VIDEO_ADAPTER.get().is_some(),
            "the normal Rust target must link and run the C registration constructor"
        );
        let config = NativeVideoConfig {
            codec: 0,
            chroma_depth: 8,
            full_range: 0,
            nal_length_size: 4,
        };
        assert!(matches!(
            NativeVideoSession::open(config, &[]),
            Err(NativeDecodeError::Unavailable)
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn va_statuses_map_to_named_refusals() {
        assert_eq!(status(0), Ok(()));
        assert_eq!(status(-1), Err(NativeDecodeError::Unavailable));
        assert_eq!(status(-2), Err(NativeDecodeError::Invalid));
        assert_eq!(status(-3), Err(NativeDecodeError::Busy));
        assert_eq!(status(-4), Err(NativeDecodeError::Busy));
        assert_eq!(status(-5), Err(NativeDecodeError::Unavailable));
        assert_eq!(status(-6), Err(NativeDecodeError::Invalid));
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires the Linux VA-API device and driver"]
    fn the_qualified_linux_build_registers_the_vaapi_adapter() {
        assert!(
            NATIVE_VIDEO_ADAPTER.get().is_some(),
            "the qualified Linux build must link and run the VA registration constructor"
        );
        let config = NativeVideoConfig {
            codec: 0,
            chroma_depth: 8,
            full_range: 0,
            nal_length_size: 4,
        };
        assert!(matches!(
            NativeVideoSession::open(config, &[]),
            Err(NativeDecodeError::Invalid)
        ));
    }
}
