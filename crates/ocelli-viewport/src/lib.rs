//! Viewport and scene model, camera, presentation state.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-045 fills the camera. F-046 fills presentation state. F-047 fills
//! stack scroll. F-049 fills measured spacing and the index shift.

#![doc(test(attr(forbid(unsafe_code))))]
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod boundary;
pub mod commands;
pub mod correlation;
pub mod link;
pub mod placement;
pub mod presentation;
pub mod ring;
pub mod scene;
pub mod scroll;
pub mod shared_annotations;
pub mod shared_presentation;
pub mod snapshot;
pub mod sync;
pub mod view;

/// The crate's own name. The scaffold test asserts it matches Cargo's, which
/// is the one mistake a copy-pasted crate skeleton actually makes.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }
}
