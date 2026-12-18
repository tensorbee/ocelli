//! `--native-video-capability`, the viewer's report of its native video
//! backend, printed once without opening a listener.
//!
//! Verification reads this line from the same binary it hashes, so whether
//! a host runs the native Scrubber is observed from the product rather than
//! declared by whoever runs the gate. F-310.

/// The closed schema name the verification harness checks.
pub const NATIVE_VIDEO_CAPABILITY_SCHEMA: &str = "ocelli-native-video-capability-v1";

/// One JSON object naming the compiled backend, whether its adapter
/// registered, and whether it decoded the priming clip.
///
/// `primed` is `null` when no adapter registered, because there was nothing
/// to prime.
#[must_use]
pub fn native_video_capability() -> String {
    let (backend, registered, primed) = observe();
    let primed = match primed {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    };
    format!(
        "{{\"schema\":\"{NATIVE_VIDEO_CAPABILITY_SCHEMA}\",\"backend\":\"{backend}\",\
         \"registered\":{registered},\"primed\":{primed}}}"
    )
}

#[cfg(target_os = "macos")]
fn observe() -> (&'static str, bool, Option<bool>) {
    // The C registration constructor sets the adapter when the binary loads,
    // so this reads registration rather than assuming it from the cfg.
    let registered = crate::native_video_abi::NATIVE_VIDEO_ADAPTER
        .get()
        .is_some();
    let primed = registered.then(|| crate::native_video::prime().is_ok());
    ("videotoolbox", registered, primed)
}

#[cfg(target_os = "linux")]
fn observe() -> (&'static str, bool, Option<bool>) {
    // build.rs links the VA-API backend only when the libva development files
    // are present. The registration constructor is the truth, so an ordinary
    // build without libva reports none rather than claiming a backend from the
    // target name.
    let registered = crate::native_video_abi::NATIVE_VIDEO_ADAPTER
        .get()
        .is_some();
    let primed = registered.then(|| crate::native_video::prime().is_ok());
    (
        if registered { "vaapi" } else { "none" },
        registered,
        primed,
    )
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn observe() -> (&'static str, bool, Option<bool>) {
    // No native video backend is compiled for this target, see build.rs.
    ("none", false, None)
}
