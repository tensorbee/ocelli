//! The only crate that may import wasm-bindgen. Boundary, commands, event ring.
//!
//! Targets: wasm32 yes, native no. See `docs/hld/03-architecture-and-crates.md`.
//!
//! Three channels cross this boundary and nothing else, per
//! `docs/hld/04-boundary-and-data-path.md`:
//!
//! - Control, typed commands downward, one call per user intent and never one
//!   per pointer move.
//! - Bulk, raw bytes into linear memory downward. Never cache a view across a
//!   call that might allocate.
//! - Events, a fixed-stride ring buffer upward, drained once per frame.
//!
//! `src/ring.rs` is one of the two files in the repository permitted to
//! contain `unsafe` (HLD section 27.2 R5). The other is
//! `ocelli-core/src/cast.rs`. `scripts/unsafe_allowlist_check.py` enforces it.
//! F-101 does not create that file. The ring is safe and lives in
//! `ocelli-viewport`. This crate checks tokens against an owned `Vec`.
//!
//! F-005 adds `src/panic.rs`, which is section 23's panic path. It contains no
//! `unsafe`: the fixed record is written through atomics, which need only a
//! shared reference. The allow-list is unchanged and still names two files
//! that do not exist.
//!
//! F-039 adds `canvas`, compiled only for wasm32 and only with
//! `render-worker`. It names the offscreen canvas and calls into
//! `ocelli-render`, which owns the device. The decode-worker build does not
//! compile `canvas` or `session`.
//! F-101's session is `session`. `coreAvailable()` in the package stays false
//! until a built module is loaded.
//!
//! F-202 adds `src/remote`, compiled only with `decode-worker`. It stages one
//! bounded WADO-RS instance body, parses it once, and decodes named frames
//! into pre-sized sample and facts buffers. The decode-worker build compiles
//! neither `canvas` nor `session`, so the route mirrors the session's slot
//! rules rather than linking them.

#![doc(test(attr(forbid(unsafe_code))))]

// F-110. The canvas and the session are the render worker. `decode-worker`
// does not compile them, so that build does not link the renderer.
#[cfg(all(target_arch = "wasm32", feature = "render-worker"))]
mod canvas;

#[cfg(all(target_arch = "wasm32", feature = "presentation-worker"))]
mod display_replica;

#[cfg(all(target_arch = "wasm32", feature = "presentation-worker"))]
mod annotation_replica;

// F-265. Pure future-extent preview belongs only to the render module.
// The separate video/decode modules do not acquire this export or record.
// F-203. The volume module does not either: `volume-worker` implies
// `render-worker` and not `video-worker`, so without this arm the cfg
// would silently acquire the F-265 export into the volume module.
#[cfg(all(
    feature = "render-worker",
    not(feature = "video-worker"),
    not(feature = "volume-worker"),
    any(test, target_arch = "wasm32")
))]
mod cpu_resize;

// Host clippy does not compile `canvas`, so the label helpers would be dead
// there. Keep them with `render-worker`, for its tests and for wasm32.
// `decode-worker` does not link `ocelli-render`.
#[cfg(all(feature = "render-worker", any(test, target_arch = "wasm32")))]
mod tier_label;

// S1, review pass 6, narrowed by pass 7. The canvas table's typed resize
// rejection. The canvas module compiles only for wasm32 with render-worker
// and cannot be named from the host, so the type lives in a module of its
// own under the same gate with a test arm: the volume module's host map
// test reads the same type the wasm32 canvas module writes, so the host
// pins the refusal name map only. Which variant each canvas-table site
// builds compiles for wasm32 alone and is watched by the browser rows. A
// host test build without volume-worker uses nothing, hence the dead-code
// arm the type carries.
#[cfg(all(feature = "render-worker", any(test, target_arch = "wasm32")))]
mod canvas_rejection;

// F-253 slice 4, fix round 1. Where a GPU cell's surface sits and what
// each request does to it, the host-compiled state machine the lead ruling
// names. The wasm32 canvas module applies its answers, so it compiles
// beside the canvas module's gate with a test arm, the canvas_rejection
// pattern. The `any(test, wasm32)` half of the gate keeps the host lib
// build, which would use none of it, out entirely, so the module needs no
// dead-code arm: its users are the host rows and the wasm32 glue, and
// nothing else compiles it.
#[cfg(all(feature = "render-worker", any(test, target_arch = "wasm32")))]
mod surface_state;

// F-241. The video source of the video worker, AC21's third module. The
// pure state machine is testable on the host, the web-sys glue is wasm32
// only. The render and decode workers compile neither, because the bridge
// lives in the video worker only.
#[cfg(all(feature = "video-worker", any(test, target_arch = "wasm32")))]
mod video;

// F-203 slice C2a. The volume worker's staging, construction and residency.
// The exports that touch no canvas compile beside the host tests in the
// video module's pattern, so the native tests drive the exports directly.
// The canvas accessor, the OffscreenCanvas calls and the recovery driver
// are the wasm32-only submodule slice C2b adds, as the plan's module split
// states.
#[cfg(all(feature = "volume-worker", any(test, target_arch = "wasm32")))]
mod volume;

#[cfg(all(feature = "volume-worker", any(test, target_arch = "wasm32")))]
mod volume_inference;

pub mod panic;

// F-300. The decode module's facts record layout. Every build compiles it,
// so the shell's generated reader is checked under default features.
pub mod facts_record;

#[cfg(all(feature = "conformance-worker", target_arch = "wasm32"))]
mod checks;

#[cfg(feature = "render-worker")]
mod session;

#[cfg(feature = "render-worker")]
pub use session::{FrameMeta, FramePayloadIdentity, MAX_BULK_BYTES, Session, SessionError};

// F-203 slice C2a fix round 2, review D2 and S4. The codec helpers both the
// decode worker's remote route and the volume worker's construct route
// share, so native and encapsulated Pixel Data are read through the one
// codec edge and pixel reading exists once. The `decode-worker` build
// compiles it with `remote`, which uses it unconditionally. The
// `volume-worker` build compiles it beside `volume`'s own gating, so the
// host lib build of the volume module, which compiles neither, links no
// dead helpers.
#[cfg(any(
    feature = "decode-worker",
    all(feature = "volume-worker", any(test, target_arch = "wasm32"))
))]
mod decode_support;
#[cfg(all(
    target_arch = "wasm32",
    any(feature = "volume-worker", feature = "decode-worker")
))]
mod volume_decode_bridge;

// F-202. The staged remote decode route. Pure Rust, host-testable without
// the wasm exports, exactly like the video module's state machine.
#[cfg(feature = "decode-worker")]
pub mod remote;
#[cfg(feature = "decode-worker")]
mod remote_waveform;
#[cfg(all(target_arch = "wasm32", feature = "waveform-worker"))]
mod waveform;

// F-330. The synchronous document module. It carries the document codec and
// the bounded Part 10 reader alone, so the TypeScript document functions
// never reach dcmjs and never need the render worker.
#[cfg(all(target_arch = "wasm32", feature = "document-worker"))]
mod document;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

/// The crate's own name. The scaffold test asserts it matches Cargo's, which
/// is the one mistake a copy-pasted crate skeleton actually makes.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// The built core's version, as the shell sees it.
///
/// A wasm module with no export measures nothing. HLD section 15.2's release
/// profile is `lto = "fat"` with `strip = true`, and a linker given no
/// reachable root is free to discard the world. The size budget of
/// `ci/wasm-size-budget.json` would then be recording the size of nothing.
///
/// `packages/core/src/index.ts` carries `VERSION` as `0.1.1`.
/// `coreAvailable()` stays false until `loadCore` resolves true. This function
/// returns `CARGO_PKG_VERSION`, the same text.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[must_use]
pub fn ocelli_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Install the panic hook. HLD section 23.
///
/// **A worker calls this once, before any other call.** Everything after it
/// depends on the hook already being installed, because a panic before it is
/// a panic nobody recorded.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn install_panic_hook() {
    panic::install();
}

/// The address of the panic record in linear memory.
///
/// Called once, straight after instantiation, and cached. **Never called
/// again**, and in particular never after a trap: section 23 says a poisoned
/// instance must not be reused, and asking a poisoned instance why it was
/// poisoned is reusing it. See `crates/ocelli-wasm/src/panic.rs`.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[must_use]
pub fn panic_record_ptr() -> u32 {
    panic::record_ptr()
}

/// The length of the panic record in bytes. Cached alongside the pointer.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[must_use]
pub fn panic_record_len() -> u32 {
    panic::record_len()
}

/// Trap this instance on purpose, so `scripts/panic_probe.mjs` can watch what
/// happens next.
///
/// **Behind the `panic-probe` feature, which the shipped artefact does not
/// carry.** `bin/ocelli.sh wasm` builds without it, so the module measured
/// against `ci/wasm-size-budget.json` and published to npm has no way to be
/// asked to panic. `bin/ocelli.sh gate panic` builds a second module with it,
/// into its own out-dir, and probes that.
///
/// AGENTS.md forbids a feature flag without a named user. The named user is
/// `scripts/panic_probe.mjs`, and the property it establishes is the one this
/// whole story rests on: that the hook runs at all under `panic = "abort"` on
/// wasm32, and that linear memory is still readable from JavaScript after the
/// trap.
///
/// **No lint is switched off to write this and no `#[allow]` is added.** The
/// workspace denies `clippy::panic`, which covers `panic!` and
/// `std::panic::panic_any`, and that denial is right. So the panic arrives the
/// way a real one will: an assertion that does not hold. That is also the
/// most representative shape available, because the likeliest panic in this
/// system is a decode worker asserting something about untrusted bytes.
#[cfg(feature = "panic-probe")]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn panic_probe_trigger() {
    assert!(probe_invariant_holds(), "ocelli panic probe, F-005");
}

/// Always false, computed at runtime so it is not a constant.
///
/// `core::hint::black_box` is the documented way to say "treat this value as
/// opaque", and it is what makes the assertion above a runtime check rather
/// than `assert!(false)`.
#[cfg(feature = "panic-probe")]
fn probe_invariant_holds() -> bool {
    core::hint::black_box(false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }

    /// The exported version is the workspace version, written out.
    ///
    /// **The literal is deliberate and the obvious form is a bug.** Asserting
    /// `ocelli_version() == env!("CARGO_PKG_VERSION")` restates the function
    /// body, so it passes whatever the body returns and is not a test. HLD
    /// 27.2 R2 is exactly this failure: a test that asserts the
    /// implementation is itself.
    ///
    /// The cost is that a version bump has to update this string too, next to
    /// `[workspace.package].version` and `packages/core/src/index.ts`'s
    /// `VERSION`. `/release` does not do that, deliberately: `docs/RELEASE.md`
    /// says the bump lands earlier through its own F-ID and that `/release`
    /// never edits a version.
    ///
    /// **That cost is the mechanism, not a price paid for one.** No separate
    /// guard asserts the three agree, because this test already does: bump
    /// the workspace version without touching this literal and it goes red
    /// immediately, naming both values.
    #[test]
    fn exported_version_is_the_workspace_version() {
        assert_eq!(super::ocelli_version(), "0.1.1");
    }

    /// The two integers the shell caches at startup are readable before
    /// anything can panic.
    ///
    /// `panic_record_len` is asserted as a literal, not as
    /// `PANIC_RECORD_BYTES`, because it is a wire contract with
    /// `packages/core/src/panic.ts`, which asserts the same 528. Restating the
    /// constant would restate the implementation, which HLD 27.2 R2 says is
    /// not a test.
    ///
    /// `panic_record_ptr` is not asserted nonzero here. On a 64-bit host the
    /// address does not fit a `u32` and 0 is the correct answer, and the
    /// wasm32 answer is `scripts/panic_probe.mjs`'s to check.
    #[test]
    fn the_panic_record_length_is_readable_before_any_panic() {
        assert_eq!(super::panic_record_len(), 528);
        assert_ne!(crate::panic::record_address(), 0);
    }
}
