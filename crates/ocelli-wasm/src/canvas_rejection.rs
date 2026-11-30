//! Why the canvas table refused a resize, the typed form of the rejection
//! strings the canvas module's exports answer.
//!
//! S1's lead ruling after slice D review pass 6, narrowed by pass 7: the
//! canvas module compiles only for wasm32 with render-worker, so the
//! volume module's host map test cannot name a type from it. The type
//! lives here instead, under the same render-worker gate with a test arm,
//! and the volume module's host map test reads it from this module, so the
//! host pins the refusal name map only. Which variant each canvas-table
//! site builds compiles for wasm32 alone and is watched by the browser
//! rows. The
//! `Display` text is the table's own rejection text, the exact strings the
//! `resizeOffscreenCanvas` export always answered, so a direct page caller
//! sees no change.

use ocelli_render::{ExtentError, SurfaceError};

/// Why the canvas table refused a resize.
///
/// Only the surface extent's [`SurfaceError::ExtentUnavailable`] is the
/// oversize surface. Every other cause is named for what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(feature = "volume-worker")),
    allow(dead_code)
)]
pub(crate) enum ResizeRejection {
    /// `device_extent` refused the CSS box or the ratio, the same cause the
    /// volume glue names `device-scale` before the table is touched.
    Extent(ExtentError),
    /// The viewport index is not a row of the table.
    ViewportRange,
    /// The table's cell is borrowed, a re-entrant resize.
    TableBusy,
    /// Tier C holds no device, so no surface was ever attached.
    TierCNoDevice,
    /// The viewport has no row, or the surface reconfigure found no surface
    /// attached, `SurfaceError::NotAttached`'s own cause.
    NoSurface,
    /// The surface attach or reconfigure refused, each `SurfaceError` its
    /// own refusal.
    Surface(SurfaceError),
}

impl std::fmt::Display for ResizeRejection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Extent(error) => write!(formatter, "{error}"),
            Self::ViewportRange => formatter.write_str("viewport index is outside the table"),
            Self::TableBusy => formatter.write_str("viewport table is busy"),
            Self::TierCNoDevice => {
                formatter.write_str("tier C opens no device, so no surface was attached")
            }
            Self::NoSurface => formatter.write_str("this viewport has no surface"),
            Self::Surface(error) => write!(formatter, "{error}"),
        }
    }
}
