//! LUT chain, photometric interpretation, frame model.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-018 keeps image-plane evidence, stored-value extraction and the modality
//! and VOI stages together here so pixel arithmetic has one implementation.
//! F-029 added the presentation stage and F-030 added the colour stage, so all
//! four of PS3.3 C.11's stages now live in this crate and nowhere else.
//! F-247 adds the presentation mask beside them, PS3.3 C.9.2, C.7.6.11 and
//! C.7.6.15, raw values only, with the final display encoding left to the
//! rendering consumers.

#![doc(test(attr(forbid(unsafe_code))))]
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod auto_window;
pub mod color;
pub mod error;
pub mod icc;
pub mod image_plane;
pub mod lut;
pub mod mask;
pub mod percentile_window;
pub mod range_window;
pub mod stored_pixel;

pub use auto_window::{
    AUTO_WINDOW_SAMPLE_CAP, AUTO_WINDOW_SERIES_FRAMES, AutoWindow, AutoWindowBasis,
    AutoWindowError, AutoWindowPool, StoredRange, auto_window, auto_window_frame, series_sample,
};

pub use color::{
    ColorTransform, ColourWindow, DecodedLayout, DecodedPhotometric, DisplayScale, PaletteColorLut,
    PixelDataEncoding, Rgb, VideoColour, VideoPlaneFormat, VideoPlaneLayout, VideoPlaneRange,
    VideoPlanes, video_plane_layout, video_planes_from_copy,
};
pub use error::PixelError;
pub use icc::{
    IccError, IccProfile, IccTransform, MAX_LOOKUP_PROFILE_BYTES, RenderingIntent,
    cie_lab_to_linear_srgb, encode_srgb,
};
pub use image_plane::{
    DIRECTION_COSINE_TOLERANCE, ImageDimensions, ImageOrientationPatient, ImagePlane,
    ImagePositionPatient, PixelSpacing,
};
pub use lut::{
    LutChain, LutDescriptor, ModalityTransform, PresentationLutEvidence, PresentationLutShape,
    PresentationTransform, StoredSampleTable, VoiFunction, VoiTransform, WindowPreset,
    lut_descriptor_clones, modality,
};
pub use mask::{MaskDisplay, MaskError, MaskHit, PresentationMask};
pub use percentile_window::{
    INCUMBENT_PET_RULE, PercentileRule, PercentileRuleError, PercentileWindow,
    PercentileWindowError, percentile_scratch_len, positive_percentile_window,
    positive_percentile_window_samples,
};
pub use range_window::{RangeWindow, RangeWindowError, range_window};
pub use stored_pixel::{
    ByteOrder, PhotometricInterpretation, PixelRepresentation, PlanarConfiguration, SampleLayout,
    StoredBits, StoredPixelDescription,
};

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
