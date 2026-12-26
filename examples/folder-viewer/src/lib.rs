//! Local series viewer for DICOM Part 10 files.
//!
//! The page chooses the folder. This crate parses with `parse_part10`,
//! decodes with the codec registry, and maps samples with `LutChain`.
//! The only paths it reads are the built `@ocelli/core` modules, which
//! `GET /lib/` serves by an allowlist of names from fixed directories of the
//! repository it was built in, for the page's region window. It reads no
//! path a request names.

#![doc(test(attr(forbid(unsafe_code))))]

mod colour;
mod compare;
mod corners;
mod cursor;
mod dicomweb;
#[cfg(not(target_arch = "wasm32"))]
mod display;
mod link;
mod measure;
mod native_video_capability;
mod preview;
mod statistics;
mod synthetic;
mod value;

#[cfg(not(target_arch = "wasm32"))]
mod correlation;
#[cfg(not(target_arch = "wasm32"))]
mod held;
#[cfg(not(target_arch = "wasm32"))]
mod seg_edit;
#[cfg(not(target_arch = "wasm32"))]
mod segmentation;
#[cfg(not(target_arch = "wasm32"))]
mod series_window;
#[cfg(not(target_arch = "wasm32"))]
mod serve;
mod slide;
#[cfg(not(target_arch = "wasm32"))]
mod study_results;
#[cfg(not(target_arch = "wasm32"))]
mod time_groups;
#[cfg(not(target_arch = "wasm32"))]
mod video_source;
#[cfg(not(target_arch = "wasm32"))]
mod video_upload;
#[cfg(not(target_arch = "wasm32"))]
mod waveform;

#[cfg(not(target_arch = "wasm32"))]
mod csp;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native_video;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native_video_abi;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native_video_packet;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native_video_session;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native_video_timeline;

pub use colour::ColourUnavailableReason;
pub use compare::{CompareError, compare_json};
pub use corners::{
    age_text, dicom_date_text, dicom_time_text, exposure_mas, fd_text, patient_orientation_letters,
    person_name_text,
};
pub use cursor::CURSOR_NUMBER_CHARS;
pub use link::{LINK_SOURCES, plane_from_token};
pub use measure::{
    FREEFORM_POINT_CAP, HistogramRefusal, LivewireBody, LivewireFunction, LivewireRefusal,
    MeasureShape, RegionExtent, SplineBody, histogram_frame, histogram_region_frame,
    livewire_frame, measure_frame, parse_livewire_body, parse_spline_body, region_extent_frame,
    spline_frame,
};
pub use native_video_capability::{NATIVE_VIDEO_CAPABILITY_SCHEMA, native_video_capability};
pub use ocelli_geom::SplineType;
pub use preview::{
    AutoSource, CornerTokens, FRAME_LIST_CAP, FrameFacts, FrameRequest, Preview, PreviewError,
    ShutterState, conformance_json, headers_json, inspect_json, plane_token, preview_first_frame,
    preview_frame, window_function_from_token, window_preset_from_token,
};
pub use synthetic::{SLICES, slice};
pub use value::{ImagePoint, value_frame};

#[cfg(not(target_arch = "wasm32"))]
pub use display::{DisplayPreview, DisplayRequest, DisplayRequestError, preview_display_frame};
#[cfg(not(target_arch = "wasm32"))]
pub use held::{Viewer, ViewerConfig};
#[cfg(not(target_arch = "wasm32"))]
pub use serve::{CURSOR_BODY_CAP, handle_connection, handle_connection_with, serve, serve_on};
