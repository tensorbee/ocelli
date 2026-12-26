//! Parsing, transfer-syntax dispatch, metadata model and providers.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-016 adds the Part 10 parser and observable transfer-syntax dispatch.
//! F-225 checks a parsed data set against the listed DICOM value and presence rules.
//! F-017 adds lossless metadata projection and ordered providers.
//! F-022 adds direct NIfTI-1.1 header, affine, and payload validation.
//! F-020 derives per-frame geometry, stack shear and calibrated spacing.
//! F-192 orders a bag of frames into display groups and reads cine timing.
//! F-193 reads overlay planes and display shutters.
//! F-247 builds the frame's presentation mask beside that reader.
//! F-265 begins the bounded native waveform reader, PS3.3 C.10.9.

#![doc(test(attr(forbid(unsafe_code))))]

mod annotation_provenance;
mod bulk_annotations;
mod conformance;
mod dicomweb;
mod display_aspect;
pub mod documents;
mod frame_geometry;
mod frame_index;
mod frame_open;
mod frame_presentation;
mod grayscale_presentation_state;
mod measurement_codes;
mod metadata;
mod metadata_rows;
mod multiframe;
mod nifti;
mod overlay;
mod overlay_part10;
mod parse;
mod provider;
mod rendered_capture;
mod rt_structure_set;
mod seg_registration;
mod seg_writer;
mod segmentation;
mod series_open;
mod slide_pyramid;
mod source_geometry;
mod surface_segmentation;
mod temporal;
mod waveform;

pub use annotation_provenance::{
    AnnotationAlgorithm, AnnotationProvenance, AnnotationProvenanceError,
    read_annotation_provenance, set_annotation_provenance,
};
pub use bulk_annotations::{BulkAnnotationError, read_bulk_annotations, write_bulk_annotations};
pub use conformance::{
    CONFORMANCE_EDITION, CONFORMANCE_SCOPE, CharacterClass, ConformanceFinding,
    ConformanceProjectionError, ConformanceReport, ConformanceReportLimit, ConformanceRule,
    MAX_CONFORMANCE_FRAGMENT_BYTES, MAX_CONFORMANCE_INPUT_BYTES, Measure, ModuleScope, PathStep,
    ProjectedConformance, SOP_CLASS_NOTES, VmEntry, VmVr, check_conformance,
    check_conformance_json_bounded, project_conformance, vm_entries,
};
pub use dicom_core::VR;
// The parsed value's own variants. A caller that must know which primitive
// the parser stored, not only its byte form, names this one type. The
// decode route's native-word copy is the first such caller.
pub use dicom_core::PrimitiveValue;
pub use dicom_object::{DefaultDicomObject, Tag};
pub use dicomweb::{
    DicomwebSource, EncodedFramePart, EncodedFrames, ExpectedIdentityError,
    ExpectedInstanceIdentity, RemoteOverlayEnvelopeError, SeriesSource, SourceBatch, SourceError,
    SourceResponse, SourceResponseKind, SourceResponseLimits, VIDEO_INSTANCE_LIMITS,
    VIDEO_RESPONSE_DECODED_MAX, VIDEO_RESPONSE_ENCODED_MAX, VideoComposeError,
    VideoInstanceRequest, VideoResponseRepresentation, compose_video_instance, instance_identity,
    is_valid_uid, native_slide_frame, native_slide_profile, requested_instance_identity,
    slide_profile_url,
};
pub use display_aspect::{
    DisplayAspectSource, DisplayAspectStatus, FrameDisplayAspect, frame_display_aspect,
};
pub use documents::{
    CaptureSource, Concept, ContentItem, DocumentReference, KeyObjectDocument, KeyObjectRequest,
    KeyObjects, KeyReference, RenderedSecondaryCapture, ReportSource, SecondaryCaptureRequest,
    StudyIdentity, TidGroups, TidSource, dicom_uid, read_key_object, read_key_objects,
    read_secondary_capture, read_tid1500, read_tid1500_groups, write_key_object, write_key_objects,
    write_rendered_secondary_capture, write_secondary_capture, write_tid1500, write_tid1500_groups,
};
pub use frame_geometry::{
    FrameGeometry, FrameGeometryError, FrameGeometrySources, SpacingEvidence, SpacingRelationship,
    StackGeometry, StackShear, parse_decimal_string, positions_coincide,
};
pub use frame_index::{EncapsulatedFrameIndex, FrameDelimiter, FrameIndexError};
pub use frame_open::{
    BurnedInFlag, ColourSelection, FrameOpenError, LossyFlag, OpenedFrame, PaddingRange,
    PreparedVideoError, PreparedVideoInstance, PrivateCreator, VideoInstanceDeclarations,
    VideoStreamBytes, WindowInput, fill_padding, has_icc_profile, icc_profile, icc_profile_element,
    open_frame, palette_color_lut, prepare_parsed_video_instance, prepare_video_instance,
    project_metadata, project_selected_frame_metadata, read_padding, video_stream,
};
pub use frame_presentation::{
    FrameLutIndex, FrameLutTables, FrameLutTablesError, FramePresentationError, decimal_slots,
    first_usable_window_index, frame_has_modality_lut_sequence, frame_lut_tables,
    frame_modality_lut, frame_rescale, frame_voi_function, frame_voi_lut, frame_window_slots,
    group_has, resolved_decimals, resolved_slots, resolved_text,
};
pub use grayscale_presentation_state::{
    GrayscalePresentationState, GspsWriteRequest, PresentationArea, PresentationGraphic,
    PresentationStateError, PresentationTarget, presentation_pixel_aspect_ratio,
    read_grayscale_presentation_state, write_grayscale_presentation_state,
};
pub use measurement_codes::{MeasurementConcept, MeasurementUnit, measurement_item};
pub use metadata::{
    BulkDataUri, InlineBinary, MetadataElement, MetadataError, MetadataSet, MetadataValue,
    NullSlots, PersonName,
};
pub use metadata_rows::{
    BULK_TEXT_CAP, MAX_HEADER_ROWS, MetadataRow, PixelValueLengths, RecordedPixel, RowKind,
    VALUE_CAP, metadata_rows, metadata_rows_json, metadata_rows_json_parsed,
    metadata_rows_json_parsed_with_pixel_lengths, metadata_rows_json_parsed_with_recorded_order,
    metadata_rows_json_with_pixel_lengths, metadata_rows_parsed,
    metadata_rows_parsed_with_pixel_lengths, metadata_rows_with_pixel_lengths,
};
pub use multiframe::{
    DuplicateSources, FunctionalGroupSource, MultiframeError, MultiframeMetadata,
    ResolvedFunctionalGroup, TopLevelFallback,
};
pub use nifti::{
    NiftiAffineSource, NiftiByteOrder, NiftiDataType, NiftiError, NiftiHeader, NiftiQForm,
    NiftiSForm, NiftiScaling, NiftiSpatialUnits, ParsedNifti, parse_nifti,
};
pub use overlay::{
    FrameMaskOutcome, OverlayError, OverlayPlane, OverlayReason, OverlaySet, OverlayType, Shutter,
    ShutterShape, frame_presentation_mask, has_presentation_mask, presentation_mask, read_overlays,
};
pub use overlay_part10::{NormalizedOverlay, OverlayPart10, OverlayPart10Error};
pub use parse::{
    DispatchPath, MAX_SEQUENCE_DEPTH, ParseError, ParseLimits, ParsedDicom, PixelDataEdit,
    TransferSyntaxInfo, parse_part10, parse_part10_with_limits,
};
pub use provider::{
    MetadataRequest, ProviderAnswer, ProviderFn, ProviderId, ProviderRegistry,
    ProviderRegistryError, data_set_provider, file_meta_provider,
};
pub use rendered_capture::{VolumeCaptureSources, rendered_capture_provenance_json};
pub use rt_structure_set::{
    RtContour, RtContourKind, RtRoi, RtStructureSet, RtStructureSetError,
    is_rt_structure_set_storage, read_rt_structure_set,
};
pub use seg_registration::{
    BinarySegRegistrationError, BinarySegSourceFrame, resolve_binary_seg_sources,
};
pub use seg_writer::{
    BinarySegExport, BinarySegExportFrame, BinarySegExportSegment, BinarySegWriteError,
    BinarySegWritten, PromptedSegProvenance, write_binary_seg, write_prompted_binary_seg,
};
pub use segmentation::{
    BinarySeg, BinarySegDerivation, BinarySegError, BinarySegFrame, BinarySegReference,
    BinarySegSegment, read_binary_seg,
};
pub use series_open::{
    CineTiming, DisplaySeries, FramePlace, ParsedFrame, Playback, SeriesOpenError,
    SeriesOpenReason, SpatialOrder, assemble_display, cine_timing, declared_frame_count,
};
pub use slide_pyramid::{
    SLIDE_NATIVE_SYNTAX, SlideFocalPlane, SlideIdentity, SlideInstance, SlideLevel, SlidePyramid,
    SlidePyramidError, SlideSamples, SlideTile, discover_slide_pyramid,
    discover_slide_pyramid_json, slide_optical_palette,
};
pub use source_geometry::{SourceExportMetadata, SourceGeometry};
pub use surface_segmentation::{
    SurfacePatientBounds, SurfacePresentation, SurfaceSegError, SurfaceSegMesh,
    SurfaceSegmentation, is_surface_segmentation_storage, read_surface_segmentation,
};
#[doc(hidden)]
pub use temporal::{
    TemporalError, TemporalFrame, TemporalSlot, TimeGroups, classic_temporal_position,
    enhanced_temporal_position, group_time_frames, temporal_count,
};
pub use waveform::{ProjectedWaveform, project_waveform};
pub use waveform::{
    WAVEFORM_MAX_SAMPLES, Waveform, WaveformChannel, WaveformError, WaveformHeader,
    is_waveform_storage, read_waveform, write_waveform_record,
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
