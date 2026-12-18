//! Synchronous C ABI used by the folder viewer's platform video decoders.
use safer_ffi::prelude::*;
use std::sync::OnceLock;

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct VideoBytes {
    pub(crate) ptr: *const u8,
    pub(crate) len: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct OutputBytes {
    pub(crate) ptr: *mut u8,
    pub(crate) len: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct VideoParameterSets {
    pub(crate) ptr: *const VideoBytes,
    pub(crate) len: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoConfig {
    pub(crate) codec: u8,
    pub(crate) chroma_depth: u8,
    pub(crate) full_range: u8,
    pub(crate) nal_length_size: u8,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoTime {
    pub(crate) ticks: i64,
    pub(crate) scale: i32,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoCrop {
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) coded_width: usize,
    pub(crate) coded_height: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoOpened {
    pub(crate) status: i32,
    pub(crate) session: usize,
    pub(crate) surface_bound: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoOutput {
    pub(crate) status: i32,
    pub(crate) surface: usize,
    pub(crate) time: NativeVideoTime,
    pub(crate) allocated: usize,
}

#[derive_ReprC]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeVideoAdapter {
    pub(crate) open: extern "C" fn(NativeVideoConfig, VideoParameterSets) -> NativeVideoOpened,
    pub(crate) submit: extern "C" fn(usize, VideoBytes, NativeVideoTime) -> NativeVideoOutput,
    pub(crate) copy_crop:
        extern "C" fn(usize, NativeVideoConfig, NativeVideoCrop, OutputBytes) -> u8,
    pub(crate) release_surface: extern "C" fn(usize),
    pub(crate) close: extern "C" fn(usize),
}

pub(crate) static NATIVE_VIDEO_ADAPTER: OnceLock<NativeVideoAdapter> = OnceLock::new();

#[ffi_export]
fn ocelli_folder_register_native_video(adapter: NativeVideoAdapter) -> u8 {
    u8::from(NATIVE_VIDEO_ADAPTER.set(adapter).is_ok())
}
