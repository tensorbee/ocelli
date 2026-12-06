//! The volume worker's staging, construction and residency, F-203 slice C2a.
//!
//! One thread-local [`VolumeWorker`] holds the ticketed bulk slot, the
//! staged sets keyed by the page's series key, the reference-counted
//! residencies and the event ring. The page posts each instance's encoded
//! bytes into linear memory through the bulk channel, one `alloc` and one
//! ticketed `stage` per instance, and the worker parses, decodes, converts,
//! groups and constructs with `ocelli-volume`, so slice spacing comes from
//! projected IPPs and Pixel Spacing is applied as PS3.3 C.7.6.2.1.1 states,
//! in Rust only.
//!
//! The module split is the plan's: the exports that touch no canvas compile
//! beside the host tests here, so the native tests drive the exports
//! directly, and the canvas accessor, the OffscreenCanvas calls and the
//! recovery driver join the wasm32-only submodule slice C2b adds. Slice C2b
//! also adds `volume_plane`, `volume_window`, `volume_probe`, the facts
//! post-pass, the per-viewport CPU canvas table, the GPU upload and
//! `recovery_action`, none of which exist here.
//!
//! Pixel and geometry arithmetic exists once, in `ocelli-pixel` and
//! `ocelli-volume`: [`ocelli_volume::frame_plane`] validates the extracted
//! geometry, [`ocelli_volume::group_planes`] runs the header-only size
//! check and the modality agreement checks,
//! [`ocelli_volume::Volume::assemble_planes`] assembles, and
//! [`ocelli_pixel::StoredPixelDescription::unpack`] is the one
//! mask-and-sign-extend reader, PS3.3 C.7.6.3. Nothing here re-derives a
//! formula. Pixels never leave the worker: bytes go in through the bulk
//! channel, and no export returns pixel bytes.
//!
//! The decode reads every Pixel Data through the one codec edge in
//! [`crate::decode_support`]: native containers through the registry's
//! `RawDecoder`, chosen per dispatch path, and encapsulated frames through
//! `Registry::decode`. A transfer syntax the registry does not register
//! refuses [`VolumeRefusal::UnsupportedSyntax`] by name, so the limit is
//! visible and never a silent wrong value.
//!
//! Refusals keep the last plane. Every construct refusal is answered by
//! name in a status reply (the message layer is slice D) and lands a
//! refused event on the ring, and the resident state is untouched:
//! eviction chooses its victims before removing anything, so a refused
//! construct evicts nothing and the refused event is the only event
//! about it.

use std::cell::RefCell;

use crate::decode_support;
use ocelli_cache::{KIND_EVICTED, KIND_REFUSED, KIND_RELEASED, RingEvent};
use ocelli_codec::{Capability, FrameDesc, FrameDescInput, PixelDataVr, Registry};
use ocelli_core::{Pt, Stored, World};
use ocelli_dicom::{
    DicomwebSource, DispatchPath, ExpectedInstanceIdentity, MetadataElement, MetadataSet,
    MetadataValue, ParsedDicom, SourceBatch, SourceResponseKind, SourceResponseLimits, Tag, VR,
    parse_part10, project_metadata, requested_instance_identity,
};
use ocelli_pixel::{
    AutoWindowError, AutoWindowPool, ByteOrder, ImageDimensions, LutChain, ModalityTransform,
    PhotometricInterpretation, PixelRepresentation, PlanarConfiguration, PresentationLutEvidence,
    PresentationLutShape, SampleLayout, StoredBits, StoredPixelDescription, VoiFunction,
    VoiTransform, series_sample,
};
use ocelli_render::{
    Background, BlendMode, CpuRaster, DeviceState, FrameOutcome, GpuContext, OrthoError, Pass,
    PlaneStamp, RasterError, RasterQuality, Recovered, RenderGraph, ResolvedAdapter, StackPass,
    StoredRoute, ViewportId, VoiParams, present_cpu_plane, recovers_from,
};
use ocelli_viewport::boundary::{EVENT_HEADER_BYTES, EVENT_STRIDE};
use ocelli_viewport::link::same_frame_of_reference;
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::ring::{EventRing, RING_CAPACITY};
use ocelli_viewport::view::View;
use ocelli_volume::{
    Follow, FollowRefusal, FrameOfReferenceUid, HeldPlane, ModalityLutKind, ObliquePlane,
    OrthoImage, PlaneName, PlaneRecord, PlaneSample, SlabImage, SlabPlane, Volume, VolumeError,
    VoxelKind, frame_plane, group_planes, named_hold, named_plane, named_slab_frame,
    named_slab_reach, oblique_plane, oblique_slab_frame, page_from_index, page_inside,
    within_display_threshold,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg(target_arch = "wasm32")]
use web_sys::OffscreenCanvas;

#[cfg(target_arch = "wasm32")]
mod ray;
mod ray_appearance;

/// The worker's residency budget, in bytes of assembled volume.
///
/// The largest volume-eligible series in the corpus measured 6,242,400
/// stored bytes on 2026-11-25: `corpus/data/real/ct_cmb_mml`, 27
/// instances of 340 by 340, 16-bit, summed over Rows * Columns *
/// NumberOfFrames * SamplesPerPixel * BitsAllocated / 8 with pydicom 3.0.2
/// stop-before-pixels, grouped by SeriesInstanceUID, video modalities
/// excluded. 256 MiB holds that series more than forty times over, holds
/// the staged copy beside the assembled volume inside one wasm worker's
/// linear memory, and refuses a series that cannot fit before any decode
/// runs. The pin test holds the measured figure.
///
/// The budget bounds the resident set, not the worker's peak. The
/// coordinator ruling on slice C2a review N3: eviction runs after the new
/// volume decodes, so one construct can hold the resident set, its staged
/// bytes and the new volume beside each other, a peak of about twice this
/// budget. No sentence claims a peak equal to the budget.
pub const VOLUME_RESIDENCY_BYTES: u64 = 256 * 1024 * 1024;

/// Modality LUT Sequence, PS3.3 C.11.1. Its presence refuses the series.
const MODALITY_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3010);
/// Number of Frames, PS3.3 C.7.6.6. Above one the source is multiframe.
const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);

/// Why a construct or a stage answer is a refusal.
///
/// The status reply carries the refusal's name and the refused ring event
/// carries [`VolumeRefusal::code`] at payload bytes 8..12, so the two
/// vocabularies live in this one table. The codes are the volume worker's
/// own, defined by the plan's 32-byte payload layout, and 0 is never a
/// code, because payload bytes 0..8 hold the residency id, which is 0 on a
/// refusal before any volume exists.
#[derive(Clone, Debug, PartialEq)]
pub enum VolumeRefusal {
    /// No staged set exists for the series key yet.
    NotStaged,
    /// A staged body is not a readable Part 10 instance response, raw or
    /// multipart.
    Parse,
    /// A staged instance declares more than one frame, PS3.3 C.7.6.6.
    Multiframe,
    /// Image pixel attributes this route cannot resolve.
    Attribute,
    /// A Pixel Data whose transfer syntax the registry does not register,
    /// PS3.5 8.2 and PS3.6 Table A-1. A video stream syntax is one of
    /// these: no frame of a video decodes alone.
    UnsupportedSyntax,
    /// A slice failed to decode, convert or place.
    Decode,
    /// Every named [`VolumeError`] the crate refuses, with its own code.
    Volume(VolumeError),
    /// No cell is bound for the viewport, AC23's ninth included.
    NoCell,
    /// The residency handle names no residency.
    UnknownResidency,
    /// The cell's residency is not the handle's, a stale plane request.
    WrongResidency,
    /// The GPU device is lost. Plane draws refuse by name and keep each
    /// cell's last plane until the recovery driver rebuilds, AC22.
    DeviceLost,
    /// The orientation mode is not 0 acquired, 1 axial, 2 sagittal,
    /// 3 coronal or 4 oblique.
    PlaneMode,
    /// The ninth cell of the worker's own table, AC23: the bind refuses
    /// before any canvas bind on every tier.
    Capacity,
    /// The window the request named is outside the VOI domain, PS3.3
    /// C.11.2, or no window exists to draw the plane with yet.
    Window,
    /// The probed pixel is outside the plane's grid or reads an absent
    /// sample, so no modality value exists for it.
    NoSample,
    /// A named plane somehow carries an absent sample, AC16's named-plane
    /// guard. `named_plane` never produces one, so this refuses the draw
    /// and keeps the last plane.
    PlaneIncomplete,
    /// The plane is wider or taller than the device's
    /// `max_texture_dimension_2d` through `Upload::from_extent`, AC12.
    /// The last plane stays and nothing is downsampled.
    OversizePlane,
    /// The raster refused the frame or the bind's CSS box.
    Raster(RasterError),
    /// The viewport is sampling linearly. The reslice is not blended
    /// again, and the refusal comes before the image is read.
    SecondInterpolant,
    /// Tier C holds no device image. F-253's slab route reaches this
    /// variant on every tier C cell at a thickness above 0, Q2's ruling,
    /// where F-203's own routes dispatch by tier before any present. Named
    /// so a new variant asks for its own code instead of inheriting
    /// silently.
    TierCUnavailable,
    /// The render graph refused a call the plane or window path made, the
    /// graph's own error text carried for the status reply's detail.
    Graph(String),
    /// The staged set's stack positions are not exactly `0..dims[2]` once
    /// each, S3's lead ruling after slice C2b review pass 3. The positions
    /// are the automatic window's sample set's addresses, PS3.3
    /// C.11.2.1.3.2, so a duplicate or an out-of-range position silently
    /// changes the pooled set: a duplicate pushes more frames than the
    /// pool declared and an out-of-range position drops its slice. The
    /// construct refuses before any decode runs.
    StackPositions,
    /// The window message's file window index, the worker's own refusal on
    /// its own message path, S4's lead ruling after slice C2b review pass
    /// 3. The module's table carries the name and code so the two
    /// vocabularies cannot collide, review pass 3 S3: the next module-side
    /// code takes 45, not 44. No Rust path constructs it, the message
    /// layer refuses before any export runs, so the host check names this
    /// dead.
    #[allow(dead_code)]
    FileWindowIndex,
    /// The canvas bind's device-open failure, review pass 3 D2: the
    /// canvas table's own rejection text, the browser's consumed-adapter
    /// error among it, never crosses to the page. The bind refuses this
    /// fixed name with its own nonzero code, and the raw text behind it
    /// is wgpu's or the browser's own and is never echoed. The glue's
    /// bind is its only constructor, and the wasm32 target alone compiles
    /// the glue, so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    DeviceOpen,
    /// The surface extent is longer than the device texture limit, S1's
    /// lead ruling after slice D review pass 6: the one canvas-table
    /// rejection that is an oversize surface names itself. Every other
    /// rejection the resize can raise names its own cause beside it. The
    /// glue's resize arm is this variant's only constructor, through
    /// [`resize_surface_refusal`], and the wasm32 target alone compiles
    /// the glue, so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    OversizeSurface,
    /// The tiers A and B resize's refused device scale, S1: a backing-store
    /// input the resize cannot carry, the zero ratio among it, names its
    /// own cause before the canvas table is touched, instead of the bind's
    /// `device-open`. The glue's resize arm is this variant's only
    /// constructor, through [`resize_scale_refusal`], so the host check
    /// names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    DeviceScale,
    /// The tier C resize's refused extent, S1: the tier C arm computes the
    /// backing-store extent before any device work, and its failure names
    /// its own cause instead of the bind's `device-open`. The glue's tier C
    /// resize arm is this variant's only constructor, through
    /// [`tier_c_extent_refusal`], so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    TierCExtent,
    /// The canvas table's viewport index is outside the table, S1's lead
    /// ruling after slice D review pass 6: every canvas-table rejection the
    /// resize can raise names its own cause, and this one is a caller
    /// address error, not a surface state. The glue's resize arm is this
    /// variant's only constructor, through [`resize_surface_refusal`], so
    /// the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    ViewportRange,
    /// The canvas table's cell is borrowed, a re-entrant resize, S1's pass
    /// 6 ruling. The glue's resize arm is this variant's only constructor,
    /// through [`resize_surface_refusal`], so the host check names this
    /// dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    TableBusy,
    /// The viewport has no row, or the surface reconfigure found no surface
    /// attached, S1's pass 6 ruling. The glue's resize arm is this
    /// variant's only constructor, through [`resize_surface_refusal`], so
    /// the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    NoSurface,
    /// Tier C opens no device, so no surface was attached, S1's pass 6
    /// ruling. The glue's resize arm is this variant's only constructor,
    /// through [`resize_surface_refusal`], so the host check names this
    /// dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    TierCNoDevice,
    /// A surface extent of zero on one axis, S1's pass 6 ruling. The glue's
    /// resize arm is this variant's only constructor, through
    /// [`resize_surface_refusal`], so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    EmptyExtent,
    /// The surface reported no format that can be a render attachment, S1's
    /// pass 6 ruling. The glue's resize arm is this variant's only
    /// constructor, through [`resize_surface_refusal`], so the host check
    /// names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    NoRenderAttachment,
    /// The surface reported no present mode, S1's pass 6 ruling. The glue's
    /// resize arm is this variant's only constructor, through
    /// [`resize_surface_refusal`], so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    NoPresentMode,
    /// The surface reported no alpha mode, S1's pass 6 ruling. The glue's
    /// resize arm is this variant's only constructor, through
    /// [`resize_surface_refusal`], so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    NoAlphaMode,
    /// The surface format is not the format the graph was compiled for,
    /// S1's pass 6 ruling. The glue's resize arm is this variant's only
    /// constructor, through [`resize_surface_refusal`], so the host check
    /// names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    SurfaceFormat,
    /// The surface could not be created, S1's pass 6 ruling. The glue's
    /// resize arm is this variant's only constructor, through
    /// [`resize_surface_refusal`], so the host check names this dead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    SurfaceCreate,
    /// The cursor point source's Frame of Reference UID is longer than the
    /// 64 bytes the header carries, N2's lead ruling after slice D review
    /// pass 1. PS3.5 Table 6.2-1 bounds UI at 64 characters, so a longer
    /// text is not a UID this worker can echo: truncating it would answer
    /// a different UID that links the wrong Frame of Reference, so the
    /// call is refused `cursor-uid-too-long`.
    CursorFrameTooLong,
    /// The slab plane is wider or taller than the adapter's
    /// `max_texture_dimension_3d`, or the thickness counts more samples
    /// than it, F-253's ceiling, ruling Q4. Nothing is allocated and the
    /// cell keeps its drawn record.
    SlabExtent,
    /// The request's host bytes do not fit beside the bytes the graph's
    /// slab bindings still hold, F-253's `held + request` rule, the
    /// redesign's ruling on review D5. Nothing is allocated.
    SlabBudget,
    /// The blend wire code is not 0 composite, 1 MIP, 2 MinIP or 3
    /// average, the shader's own codes.
    SlabBlend,
    /// The graph has no free slot for the cell's second render row, the
    /// ruling on Q3. The capacity is the same limit F-203 already holds
    /// and the cell keeps its plane.
    SlabCapacity,
    /// A named slab's half thickness reaches past the volume's first or
    /// last index, where every pixel would be absent, ruling OQ2. The
    /// reply carries the in-volume maximum beside the drawn record.
    SlabIncomplete,
    /// The probe ran against a cell that holds a slab, the ruling on Q5:
    /// the probe refuses by name on a slab cell, as F-203 refuses
    /// per-frame tools on an MPR cell.
    SlabProbe,
    /// A remote part's Study, Series or SOP Instance UID disagrees with the requested member.
    RemoteIdentity,
    /// Another viewport owns the fused view or its pending pair.
    FusionActive,
    /// The two source volumes have no shared Frame of Reference.
    FusionFrame,
    /// The requested pair no longer belongs to this viewport generation.
    FusionStale,
    /// The fusion opacity or preset is outside the supported controls.
    FusionControls,
    /// The requested fusion frame did not reach the matching surface.
    FusionNotPresented,
    /// The fusion provider cannot use the GPU formats or resources.
    FusionUnavailable,
    /// The fusion draw cannot stage its working set within the worker budget.
    FusionBudget,
    /// Pending remote bodies would exceed the encoded staging budget.
    RemoteStageBudget,
    /// The volume's fitted camera cannot be represented at the target.
    RayCamera,
    /// The complete set exceeds the adapter's brick slots or graph rows.
    RayCapacity,
    /// The source has no admitted integer volume representation.
    RayVoxel,
    /// The candidate ray was not acquired and presented.
    RayNotPresented,
    /// A ray appearance tag, preset or shade weight was refused.
    RayAppearance,
    /// More clip planes were supplied than one ray admits.
    RayClipCount,
    /// A patient clip point or normal is not representable.
    RayClipNotFinite,
    /// A patient clip normal has no direction.
    RayClipZeroNormal,
}

impl VolumeRefusal {
    /// The refusal code the refused ring event carries at bytes 8..12.
    ///
    /// Code 1 was `RepeatedIndex`, retired when a stage of an index a
    /// series already holds became a replacement of that slot instead of a
    /// refusal. Code 6 was `Encapsulated`, whose name widened to
    /// `UnsupportedSyntax` when the decode grew the registry edge, and the
    /// number stayed. The plane path's own renumber, 26 and 27 named out
    /// of the lump they shared and the level, brick and slab errors moved
    /// from 26 to 28, happened before any page read these codes: no volume
    /// worker script exists yet, so no page's event vocabulary could
    /// shift underneath it.
    #[must_use]
    pub fn code(self) -> u32 {
        match self {
            Self::NotStaged => 2,
            Self::Parse => 3,
            Self::Multiframe => 4,
            Self::Attribute => 5,
            Self::UnsupportedSyntax => 6,
            Self::Decode => 7,
            Self::Volume(error) => match error {
                VolumeError::TooFewSlices => 8,
                VolumeError::DuplicatePosition { .. } => 9,
                VolumeError::NonUniformSpacing { .. } => 10,
                VolumeError::ShearedVolume { .. } => 11,
                VolumeError::InconsistentShear { .. } => 12,
                VolumeError::OrthogonalStack => 13,
                VolumeError::NotOneVolume => 14,
                VolumeError::InconsistentDimensions => 15,
                VolumeError::InconsistentSpacing => 16,
                VolumeError::UnsupportedVoxelKind { .. } => 17,
                VolumeError::SliceOutOfRange { .. } => 18,
                VolumeError::SliceSizeMismatch { .. } => 19,
                VolumeError::ModalityDisagreement => 20,
                VolumeError::ModalityLutSequence => 21,
                VolumeError::ResidencyExceeded { .. } => 22,
                VolumeError::FrameAttributes(_) => 23,
                VolumeError::MissingFrameOfReference => 24,
                VolumeError::DescriptionMismatch { .. } => 25,
                // 26 and 27 are the plane path's own refusals, named out
                // of the lump they shared when the plane path could not
                // produce them.
                VolumeError::PlaneOutOfRange { .. } => 26,
                VolumeError::ObliquePlane => 27,
                // The level and brick refusals are the level story's own
                // exports on this module and cannot arise on the construct
                // or plane paths, which assemble and reslice level 0 only.
                // F-253 moved the slab thickness and normal out of this
                // lump onto their own codes 60 and 61, so 28 names the
                // level lump alone. Named here so a new variant asks for
                // its own code instead of inheriting silently.
                VolumeError::LevelAbsent { .. }
                | VolumeError::LevelShape
                | VolumeError::BrickNotReady { .. }
                | VolumeError::SliceNotPresent { .. }
                | VolumeError::BrickCut { .. } => 28,
                VolumeError::SlabThickness => 60,
                VolumeError::SlabNormal => 61,
            },
            Self::NoCell => 29,
            Self::UnknownResidency => 30,
            Self::WrongResidency => 31,
            Self::DeviceLost => 32,
            Self::PlaneMode => 33,
            Self::Capacity => 34,
            Self::Window => 35,
            Self::NoSample => 36,
            Self::PlaneIncomplete => 37,
            Self::OversizePlane => 38,
            Self::Raster(_) => 39,
            Self::SecondInterpolant => 40,
            Self::TierCUnavailable => 41,
            Self::Graph(_) => 42,
            Self::StackPositions => 43,
            Self::FileWindowIndex => 44,
            Self::DeviceOpen => 45,
            Self::OversizeSurface => 46,
            Self::DeviceScale => 47,
            Self::TierCExtent => 48,
            // S1, review pass 6: every canvas-table rejection the resize
            // can raise carries its own code, so a busy table, an absent
            // surface, tier C with no device and each surface cause answer
            // distinctly and never 0.
            Self::ViewportRange => 49,
            Self::TableBusy => 50,
            Self::NoSurface => 51,
            Self::TierCNoDevice => 52,
            Self::EmptyExtent => 53,
            Self::NoRenderAttachment => 54,
            Self::NoPresentMode => 55,
            Self::NoAlphaMode => 56,
            Self::SurfaceFormat => 57,
            Self::SurfaceCreate => 58,
            Self::CursorFrameTooLong => 59,
            // F-253's slab refusals, from 60 after the cursor UID's 59: the
            // thickness and normal leave the level lump's 28 for their own
            // codes, and each admission refusal answers for itself.
            Self::SlabExtent => 62,
            Self::SlabBudget => 63,
            Self::SlabBlend => 64,
            Self::SlabCapacity => 65,
            Self::SlabIncomplete => 66,
            Self::SlabProbe => 67,
            Self::RemoteIdentity => 68,
            Self::FusionActive => 76,
            Self::FusionFrame => 77,
            Self::FusionStale => 78,
            Self::FusionControls => 79,
            Self::FusionNotPresented => 80,
            Self::FusionUnavailable => 81,
            Self::FusionBudget => 82,
            Self::RemoteStageBudget => 69,
            Self::RayCamera => 70,
            Self::RayCapacity => 71,
            Self::RayVoxel => 72,
            Self::RayNotPresented => 73,
            Self::RayAppearance => 83,
            Self::RayClipCount => 84,
            Self::RayClipNotFinite => 85,
            Self::RayClipZeroNormal => 86,
        }
    }

    /// The refusal name the status reply carries.
    ///
    /// The status reply names the refusal and the refused ring event
    /// carries [`VolumeRefusal::code`], so the two vocabularies live in
    /// this one table and neither can drift from the other.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::NotStaged => "not-staged",
            Self::Parse => "parse",
            Self::Multiframe => "multiframe",
            Self::Attribute => "attribute",
            Self::UnsupportedSyntax => "unsupported-syntax",
            Self::Decode => "decode",
            Self::Volume(error) => match error {
                VolumeError::TooFewSlices => "too-few-slices",
                VolumeError::DuplicatePosition { .. } => "duplicate-position",
                VolumeError::NonUniformSpacing { .. } => "non-uniform-spacing",
                VolumeError::ShearedVolume { .. } => "sheared-volume",
                VolumeError::InconsistentShear { .. } => "inconsistent-shear",
                VolumeError::OrthogonalStack => "orthogonal-stack",
                VolumeError::NotOneVolume => "not-one-volume",
                VolumeError::InconsistentDimensions => "inconsistent-dimensions",
                VolumeError::InconsistentSpacing => "inconsistent-spacing",
                VolumeError::UnsupportedVoxelKind { .. } => "unsupported-voxel-kind",
                VolumeError::SliceOutOfRange { .. } => "slice-out-of-range",
                VolumeError::SliceSizeMismatch { .. } => "slice-size-mismatch",
                VolumeError::ModalityDisagreement => "modality-disagreement",
                VolumeError::ModalityLutSequence => "modality-lut-sequence",
                VolumeError::ResidencyExceeded { .. } => "residency-exceeded",
                VolumeError::FrameAttributes(_) => "frame-attributes",
                VolumeError::MissingFrameOfReference => "missing-frame-of-reference",
                VolumeError::DescriptionMismatch { .. } => "description-mismatch",
                VolumeError::PlaneOutOfRange { .. } => "plane-out-of-range",
                VolumeError::ObliquePlane => "oblique-plane",
                VolumeError::LevelAbsent { .. } => "level-absent",
                VolumeError::LevelShape => "level-shape",
                VolumeError::BrickNotReady { .. } => "brick-not-ready",
                VolumeError::SliceNotPresent { .. } => "slice-not-present",
                VolumeError::BrickCut { .. } => "brick-cut",
                VolumeError::SlabThickness => "slab-thickness",
                VolumeError::SlabNormal => "slab-normal",
            },
            Self::NoCell => "no-cell",
            Self::UnknownResidency => "unknown-residency",
            Self::WrongResidency => "wrong-residency",
            Self::DeviceLost => "device-lost",
            Self::PlaneMode => "plane-mode",
            Self::Capacity => "capacity",
            Self::Window => "window",
            Self::NoSample => "no-sample",
            Self::PlaneIncomplete => "plane-incomplete",
            Self::OversizePlane => "oversize-plane",
            Self::Raster(_) => "raster-refused",
            Self::SecondInterpolant => "second-interpolant",
            Self::TierCUnavailable => "tier-c-unavailable",
            Self::Graph(_) => "graph-refused",
            Self::StackPositions => "stack-positions",
            Self::FileWindowIndex => "file-window-index",
            Self::DeviceOpen => "device-open",
            Self::OversizeSurface => "oversize-surface",
            Self::DeviceScale => "device-scale",
            Self::TierCExtent => "tier-c-extent",
            // S1, review pass 6: each name is the cause's own word, so a
            // busy table or an outdated surface never reads as an oversize
            // surface to the reader.
            Self::ViewportRange => "viewport-out-of-range",
            Self::TableBusy => "table-busy",
            Self::NoSurface => "no-surface",
            Self::TierCNoDevice => "tier-c-no-device",
            Self::EmptyExtent => "empty-extent",
            Self::NoRenderAttachment => "no-render-attachment",
            Self::NoPresentMode => "no-present-mode",
            Self::NoAlphaMode => "no-alpha-mode",
            Self::SurfaceFormat => "surface-format",
            Self::SurfaceCreate => "surface-create",
            Self::CursorFrameTooLong => "cursor-uid-too-long",
            Self::SlabExtent => "slab-extent",
            Self::SlabBudget => "slab-budget",
            Self::SlabBlend => "slab-blend",
            Self::SlabCapacity => "slab-capacity",
            Self::SlabIncomplete => "slab-incomplete",
            Self::SlabProbe => "slab-probe",
            Self::RemoteIdentity => "remote-identity",
            Self::FusionActive => "fusion-active",
            Self::FusionFrame => "fusion-frame-mismatch",
            Self::FusionStale => "fusion-stale",
            Self::FusionControls => "fusion-controls",
            Self::FusionNotPresented => "fusion-not-presented",
            Self::FusionUnavailable => "fusion-unavailable",
            Self::FusionBudget => "fusion-budget",
            Self::RemoteStageBudget => "remote-stage-budget",
            Self::RayCamera => "ray-camera",
            Self::RayCapacity => "ray-capacity",
            Self::RayVoxel => "ray-voxel",
            Self::RayNotPresented => "ray-not-presented",
            Self::RayAppearance => "ray-appearance",
            Self::RayClipCount => "ray-clip-count",
            Self::RayClipNotFinite => "ray-clip-not-finite",
            Self::RayClipZeroNormal => "ray-clip-zero-normal",
        }
    }
}

/// The tiers A and B resize's canvas-table rejection as its own refusal, S1's
/// lead ruling after slice D review pass 6: every cause the canvas table can
/// raise names itself, and only the surface extent's `ExtentUnavailable` is
/// the oversize surface. A busy table, an absent surface, tier C with no
/// device and each surface cause are named for what they are. The
/// rejection's own text, the surface reconfigure's wgpu wording among it,
/// is never echoed.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn resize_surface_refusal(rejection: crate::canvas_rejection::ResizeRejection) -> String {
    resize_surface_reason(rejection).name().to_owned()
}

fn resize_surface_reason(rejection: crate::canvas_rejection::ResizeRejection) -> VolumeRefusal {
    use crate::canvas_rejection::ResizeRejection;
    match rejection {
        ResizeRejection::Extent(_) => VolumeRefusal::DeviceScale,
        ResizeRejection::ViewportRange => VolumeRefusal::ViewportRange,
        ResizeRejection::TableBusy => VolumeRefusal::TableBusy,
        ResizeRejection::NoSurface => VolumeRefusal::NoSurface,
        ResizeRejection::TierCNoDevice => VolumeRefusal::TierCNoDevice,
        ResizeRejection::Surface(error) => match error {
            ocelli_render::SurfaceError::ExtentUnavailable => VolumeRefusal::OversizeSurface,
            ocelli_render::SurfaceError::NotAttached => VolumeRefusal::NoSurface,
            ocelli_render::SurfaceError::EmptyExtent => VolumeRefusal::EmptyExtent,
            ocelli_render::SurfaceError::NoRenderAttachment => VolumeRefusal::NoRenderAttachment,
            ocelli_render::SurfaceError::NoPresentMode => VolumeRefusal::NoPresentMode,
            ocelli_render::SurfaceError::NoAlphaMode => VolumeRefusal::NoAlphaMode,
            ocelli_render::SurfaceError::FormatDiffers => VolumeRefusal::SurfaceFormat,
            ocelli_render::SurfaceError::Create(_) => VolumeRefusal::SurfaceCreate,
        },
    }
}

/// The tiers A and B resize's refused device scale as its own refusal, S1:
/// a backing-store input the resize cannot carry, the zero ratio among it,
/// names itself, not the bind's `device-open`. The error's own text is
/// never echoed.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn resize_scale_refusal(_error: ocelli_render::ExtentError) -> String {
    VolumeRefusal::DeviceScale.name().to_owned()
}

/// The tier C resize's refused extent as its own refusal, S1: the tier C
/// arm computes the backing-store extent before any device work, and its
/// failure names itself, not the bind's `device-open`. The error's own
/// text is never echoed.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn tier_c_extent_refusal(_error: ocelli_render::ExtentError) -> String {
    VolumeRefusal::TierCExtent.name().to_owned()
}

/// One staged instance's bytes and the framing its parse needs.
struct StagedBody {
    bytes: Vec<u8>,
    /// 0 raw local file bytes, 1 a multipart WADO-RS instance body.
    kind: u32,
    /// The multipart boundary, empty for kind 0.
    boundary: String,
    expected: Option<ExpectedInstanceIdentity>,
}

struct StagingFraming<'a> {
    kind: u32,
    boundary: &'a str,
    expected: Option<ExpectedInstanceIdentity>,
    local_claim: u64,
}

/// One staged instance's slot: its index key, its position in the page's
/// stack order, and the body. The stack position is the slice's index in
/// the order the page posts a series in, Instance Number, then file name,
/// then frame, the order S3's lead ruling after slice C2b review pass 2
/// names the stack order. The page half of computing it is slice D's, so
/// the volume route takes it as a staging argument.
struct StagedInstance {
    index: u32,
    stack: u32,
    body: StagedBody,
}

/// The staged set of one series key, in arrival order.
struct StagedSeries {
    series: u32,
    instances: Vec<StagedInstance>,
}

impl StagedSeries {
    fn is_remote(&self) -> bool {
        self.instances
            .first()
            .is_some_and(|slot| slot.body.expected.is_some())
    }
}

/// One constructed volume, held by the viewports that asked for it.
struct Residency {
    series: u32,
    /// The id every reply and ring event about this volume carries. Ids are
    /// u32-ranged so the construct export can return one, and the ring
    /// payload still carries each as a `u64` at bytes 0..8.
    id: u64,
    volume: Volume,
    /// The viewports holding this residency, one entry per viewport, so a
    /// second construct from the same viewport does not count twice.
    holds: Vec<u32>,
    /// The assembled volume's byte size, the summed residency budget's
    /// unit, read from the store's own allocation length.
    bytes: u64,
    /// The last-use stamp the least-recently-used eviction orders by.
    last_used: u64,
    /// The series' agreed modality transform, slope and intercept, PS3.3
    /// C.11.1. The chain the worker builds owns it on every tier and the
    /// probe applies it once, so the host never applies it itself.
    modality: ModalityTransform,
    /// The photometric interpretation the chain's presentation stage
    /// resolves from, PS3.3 C.7.6.3.1.2 and C.11.6.
    photometric: PhotometricInterpretation,
    /// The plane's initial window: sorted slice 0's file window with its
    /// VOI LUT Function when present, LINEAR when that element is absent,
    /// otherwise the automatic window under LINEAR_EXACT, PS3.3 C.11.2,
    /// the pooled sampled slices' values with each slice's own padding
    /// range left out, PS3.3 C.7.5.1.1.2.
    initial_window: Option<CellWindow>,
    /// The assembled volume's extents, columns, rows and slices, D8's
    /// reply: a named plane's still index runs over that plane's own axis
    /// and the page learns each axis's extent from the construct reply.
    dims: [u32; 3],
    /// The volume slice that holds each staged stack position, D6's
    /// ruling: the volume's slices are in spatial order and the page's
    /// staged positions are in stack order, so the acquired plane's index
    /// is always mapped from the stack position to the spatial slice,
    /// never sent as the stack position. Entry `p` is the sorted slice
    /// that holds stack position `p`, `u32::MAX` where no slice holds it.
    stack_slice: Vec<u32>,
    /// The series' Frame of Reference UID, PS3.3 C.7.4.1.1.1, from the
    /// grouped candidate. A missing UID already refuses the construct, so
    /// a residency always carries one, and the cursor's UID rule compares
    /// it with each target's.
    frame_of_reference: FrameOfReferenceUid,
    /// The automatic window's sample set, the stack route's own
    /// `series_sample` over the slice count, PS3.3 C.11.2.1.3.2, S3's lead
    /// ruling after slice C2b review pass 2. Kept so the pooled window's
    /// provenance is readable instead of recomputed. Compiled out of the
    /// shipped module, which reads it nowhere: the set names no reply the
    /// page consumes.
    #[cfg(test)]
    sampled: Vec<usize>,
}

/// The outstanding bulk slot. The ticket, not the address, is the
/// authorization, in the session's shape. The address is not stored: the
/// alloc export already returned it, and the page writes through it in
/// linear memory.
struct Bulk {
    ticket: u32,
    bytes: Vec<u8>,
}

/// The worker's own per-cell capacity, AC23. The ninth cell refuses before
/// any canvas bind, on every tier. On tiers A and B the canvas table's
/// `row_index` refusal at the same bound stands behind this one as the
/// second line of defence.
const CAPACITY: usize = 8;

/// The orientation mode one plane request names: 0 acquired, 1 axial,
/// 2 sagittal, 3 coronal, 4 oblique.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PlaneRequest {
    /// One of the named patient planes at an integral still index.
    Named(PlaneName, u32),
    /// The user oblique at two angles in degrees, built over the cell's
    /// current named plane.
    Oblique { horizontal: f64, vertical: f64 },
}

/// The mode byte a presented event carries when the worker cannot name the
/// plane it presented, the window tick's present before any plane drew. No
/// plane request carries it, the modes are 0 to 4, so the page's
/// transcription forwards no plane fields for it.
const NO_PLANE_MODE: u32 = u32::MAX;

// The plane identity type is the render crate's `PlaneStamp`, D2's lead
// ruling after slice D review pass 9: the graph stores the identity beside
// the texture it uploads, so the type lives where the upload runs. The
// fields are the plane message's own, the request the cell committed, in
// the page's terms.

/// The plane the canvas table's graph last presented, with the draw attempt
/// that presented it, D2's lead ruling after slice D review pass 7. The GPU
/// arm's draw runs inside `plane_draw`'s worker borrow, so the arm cannot
/// reach the worker's ring or cells and the record is the handoff back. It
/// is written after the tick from the graph's `held_plane` accessor, D2's
/// pass 9 ruling, so the report names the plane the graph holds and a
/// skipped `show_ortho` writes the previous upload's identity, never the
/// request.
struct GraphDrawn {
    draw: u64,
    stamp: PlaneStamp,
    /// The thickness the graph's `held_slab` names for the row the tick
    /// drew, F-253 slice 3b's payload rule: `None` on a plane row, so a
    /// plane draw's payload thickness is 0.0. Read after the tick, never
    /// from the request.
    slab_thickness: Option<f32>,
}

thread_local! {
    static GRAPH_DRAWN: std::cell::Cell<Option<GraphDrawn>> =
        const { std::cell::Cell::new(None) };
}

/// Record the plane one GPU tick presented, under the draw attempt's nonce,
/// with the drawn slab's thickness the graph's `held_slab` names, F-253
/// slice 3b's payload rule.
fn record_graph_drawn(draw: u64, stamp: PlaneStamp, slab_thickness: Option<f32>) {
    GRAPH_DRAWN.with(|slot| {
        slot.set(Some(GraphDrawn {
            draw,
            stamp,
            slab_thickness,
        }))
    });
}

/// The graph's own held identity one GPU tick reported, D1's pass 10
/// pattern with F-253's thickness added: the plane or slab stamp the row
/// holds, and the drawn slab's thickness when the tick drew a slab row,
/// read from the graph's `held_slab` after the tick, never from the
/// request. `stamp` `None` is the unmatched frame, the no-plane event.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GpuFrame {
    stamp: Option<PlaneStamp>,
    slab_thickness: Option<f32>,
}

/// Take the recorded frame back, and only when it names this draw's nonce:
/// a draw whose tick never ran takes the unmatched frame, D2.
fn take_graph_drawn(draw: u64) -> GpuFrame {
    GRAPH_DRAWN.with(|slot| {
        let record = slot.take();
        record.filter(|taken| taken.draw == draw).map_or(
            GpuFrame {
                stamp: None,
                slab_thickness: None,
            },
            |taken| GpuFrame {
                stamp: Some(taken.stamp),
                slab_thickness: taken.slab_thickness,
            },
        )
    })
}

/// The inputs of one drawn frame's push decision, S1's lead ruling after
/// slice D review pass 10: the caller passes what the draw produced, never
/// a report it could filter, so the push decision is `report_drawn`'s alone
/// and gating the caller's single call on the event's presence has nothing
/// to read. Every drawn frame lands a presented event, so the page's
/// readout re-ask runs on each draw and a draw path that forgets its
/// record is reported, not silent.
enum DrawnFrame {
    /// A tier C slot's own present. The event names the request the slot
    /// drew, the frame's own stamp, and no slab, because tier C never
    /// draws one.
    Slot(PlaneStamp),
    /// A GPU tick, the plane draw's or a redraw's. The event names the
    /// record the tick answered, the graph's own held identity read inside
    /// the tick's closure, D1's pass 10 ruling, and a record that does not
    /// answer reports the frame as unmatched, the [`NO_PLANE_MODE`] event.
    /// The thickness is the graph's `held_slab` after the tick, F-253
    /// slice 3b's payload rule, never the request.
    Gpu(GpuFrame),
}

/// One cell's window: the numeric centre, width, invert flag and VOI LUT
/// Function the window message carries, PS3.3 C.11.2.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CellWindow {
    centre: f32,
    width: f32,
    invert: bool,
    function: VoiFunction,
}

/// One cell's held plane: the geometry the probe's patient point and the
/// facts' edge letters read, the image the tier C re-present draws without
/// a re-reslice, the background choice the worker made,
/// [`Background::Refuse`] for a named plane and [`Background::Mask`] for
/// an oblique, and the plane stamp naming that image, D1's lead ruling
/// after slice D review pass 10: the stamp lives in `CellPlane` beside the
/// image it names, so a re-show draws and reports the same plane and the
/// graph's held identity never labels an image it does not hold. The
/// presence mask itself is the image's own absent samples, which
/// `present_cpu_plane` and the plane shader apply after the LUT.
struct CellPlane {
    geometry: ObliquePlane,
    image: OrthoImage,
    background: Background,
    /// The page fields of the request the image answers, the identity
    /// `show_ortho` stores beside the texture it uploads.
    stamp: PlaneStamp,
}

/// The plane draw's prepare half, S1's lead ruling after slice 4 review
/// pass 2: the request, the plane, the chain, the camera and the
/// `needs_chain` read are one host-compiled answer, as
/// `commit_plane_drawn` was lifted, and both the draw's dispatch and the
/// GPU rows' helper consume it, so the rows stop replaying the read. The
/// chain builds for a GPU cell only, raising the same Window and chain
/// refusals the wasm32 glue raised, and `needs_chain` is the cell's own
/// read, `cell.cpu.is_none() && cell.needs_chain`, the value the draw
/// order's `set_voi` acts on.
struct PlanePrep {
    request: PlaneRequest,
    cell_index: usize,
    cell_plane: CellPlane,
    facts: PlaneFacts,
    modality: ModalityTransform,
    photometric: PhotometricInterpretation,
    window: Option<CellWindow>,
    chain: Option<LutChain>,
    needs_chain: bool,
    camera: [f32; 16],
    dpr: f64,
}

/// The host bytes one held slab sample costs in the graph's `SlabStamp`:
/// one `SlabSampleStamp` entry per sample. The entry is ocelli-render's
/// own private enum of a `u32` payload and a discriminant, so the value is
/// the size ocelli-render exposes for that type, never a stand-in,
/// ruling S1. Ocelli-render's compile-time assert ties its constant to
/// the type's real size, ruling N1, and the per-sample host term's pin
/// here ties this constant to `PlaneSample`'s measured size, so a change
/// to either enum moves a pin instead of drifting.
const SLAB_STAMP_SAMPLE_BYTES: u64 = ocelli_render::graph::SLAB_STAMP_SAMPLE_BYTES;

/// The host bytes one requested slab sample costs outside the device
/// upload: the resident [`SlabImage`] sample (one [`PlaneSample`]),
/// `pre_apply_slab`'s clone (a second `PlaneSample` run) and the incoming
/// stamp's per-sample entry (the [`SLAB_STAMP_SAMPLE_BYTES`] shape), three
/// enum entries of the same 8-byte shape. The upload's own terms are per
/// row, not per sample, and `slab_row_bytes` states them, ruling S1.
const SLAB_SAMPLE_HOST_BYTES: u64 = 3 * SLAB_STAMP_SAMPLE_BYTES;

/// The host bytes one re-shown slab sample costs outside the device
/// upload, D1's lead ruling after slice 3b review pass 1: the recovery
/// re-show reuses the retained [`SlabImage`] and `held` already counts
/// it, pass 3's S1 ruling, so the re-show's per-sample term drops the
/// image sample the first draw allocated and keeps `pre_apply_slab`'s
/// clone and the incoming stamp's per-sample entry, two enum entries of
/// the same 8-byte shape. The staging's own terms are per row, not per
/// sample, and `slab_row_bytes` states them.
const SLAB_RESHOW_SAMPLE_BYTES: u64 = 2 * SLAB_STAMP_SAMPLE_BYTES;

/// The host bytes one retained `SlabImage` sample costs, the worker's own
/// copy of a held slab's grid, one [`PlaneSample`] per sample, ruling S2.
/// The value is measured from the type in
/// `the_slab_byte_constants_are_pinned`, never written from memory here.
/// Production reads it through `cell_held_bytes`, `slab_state_bytes` and
/// `slab_image_bytes`, the held sum both admissions and every maximum
/// read take.
const SLAB_IMAGE_SAMPLE_BYTES: u64 = 8;

/// The widest texel the stored-value format selection can return. The
/// stored-value texture's format is the first preserving candidate
/// `selected_stored_format` can sample, one of `R32Float`, `Rg32Float` or
/// `Rgba32Float`, so the texel is at most `Rgba32Float`'s 16 bytes. The
/// value is pinned from the format's own block copy size in
/// `the_slab_byte_constants_are_pinned`, never written here, ruling S1.
const SLAB_VALUE_TEXEL_BYTES: u64 = 16;

/// The bytes one slab value row costs as the upload stages it: the row's
/// texels at the widest candidate texel, padded to
/// `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`, the `bytes_per_row` the queue
/// copy requires, graph.rs `aligned_row_bytes`. The alignment is monotone
/// in the unpadded width, so the selected format's row is never longer
/// than this row, and a ceiling computed at this row bounds every format
/// an adapter selects. That makes the never-undercuts claim true for
/// narrow planes too, ruling S1: width 4 of `Rgba32Float` stages one
/// 256-byte row where the unpadded texels are 64 bytes.
fn slab_row_bytes(width: u32) -> u64 {
    let unpadded = u64::from(width).saturating_mul(SLAB_VALUE_TEXEL_BYTES);
    let align = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    unpadded.div_ceil(align).saturating_mul(align)
}

/// The worker's slab host budget, in bytes, the `held + request` rule's
/// ceiling, ruling Q4. Measured against the largest corpus series, 27
/// instances of 340 by 340: a full-thickness slab over it holds
/// 340 * 340 * 27 = 3,121,200 samples, a request of 128,525,440 bytes as
/// the upload stages them (the per-sample host runs, the 27 padded value
/// row sets and the mask), and one held slab of 2 * 3,121,200 * 8 =
/// 49,939,200 bytes at the real cost, the graph's stamp and the worker's
/// retained `SlabImage` alike, ruling S2. Three concurrent full-thickness
/// slabs fit: the third's request fits beside two held slabs,
/// 2 * 49,939,200 + 128,525,440 = 228,403,840 bytes, inside the budget,
/// and a fourth's request beside three held slabs, 149,817,600 +
/// 128,525,440 = 278,343,040 bytes, exceeds it, so the budget holds three
/// full slabs of the largest corpus series and no more. Pinned by that
/// derivation in `the_slab_byte_constants_are_pinned`, ruling S2.
const SLAB_HOST_BYTES: u64 = 268_435_456;

/// One cell's held slab, F-253 slice 3a: the admitted request's frame, the
/// sample grid computed in the worker's linear memory, the wire blend, the
/// thickness and the page fields of the request. Slice 4 reads it for the
/// GPU upload and draw, so no sample crosses to JavaScript from here.
struct CellSlab {
    plane: SlabPlane,
    /// The plane the slab is centred on, the request's own still frame as
    /// a patient plane. The cursor reads this on a slab cell, D1's lead
    /// ruling after the sprint merge review: an admitted slab draw moves
    /// it in step, a refused one leaves it where the last admitted draw
    /// put it, and the next plane request clears the slab and the cursor
    /// falls back to the held plane.
    centre: ObliquePlane,
    image: SlabImage,
    blend: u32,
    thickness_mm: f64,
    /// The request's own page fields, compared bit for bit by the blend
    /// change and staged beside the upload as the slab stamp's identity,
    /// slice 4's draw.
    mode: u32,
    index: f64,
    horizontal: f64,
    vertical: f64,
    /// The patient row and column cosines the facts letters read, PS3.3
    /// C.7.6.1.1.1.
    row_patient: [f64; 3],
    column_patient: [f64; 3],
}

/// The dimensions of the slab stamp the graph still holds for one cell,
/// ruling D5: the clone term `commit_slab` takes when the cell's slab row
/// next stages. A plane request moves the surface back to the plane row
/// without dropping the graph's slab binding, so this survives a plane
/// request, the same lifetime as the graph's `slot.slab`, and clears only
/// where the graph drops the binding, slice 4's recovery rebind.
#[derive(Clone, Copy)]
struct CellSlabStamp {
    width: u32,
    height: u32,
    sample_count: u32,
}

/// The host bytes of one staged slab stamp, the graph's half of the clone
/// term, rulings D5 and S2: the stamp's width times height times count
/// times [`SLAB_STAMP_SAMPLE_BYTES`].
fn slab_stamp_bytes(width: u32, height: u32, sample_count: u32) -> u64 {
    u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(u64::from(sample_count)))
        .map(|samples| samples.saturating_mul(SLAB_STAMP_SAMPLE_BYTES))
        .unwrap_or(u64::MAX)
}

/// The host bytes of one retained [`SlabImage`], the worker's own copy of
/// a held slab's grid, ruling S2: the stamp's width times height times
/// count times [`SLAB_IMAGE_SAMPLE_BYTES`].
fn slab_image_bytes(width: u32, height: u32, sample_count: u32) -> u64 {
    u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(u64::from(sample_count)))
        .map(|samples| samples.saturating_mul(SLAB_IMAGE_SAMPLE_BYTES))
        .unwrap_or(u64::MAX)
}

/// The host bytes one slab state's own stamp and retained image keep
/// alive, the charge ruling N3's review note after slice 3b review pass 5
/// wants written once: [`cell_held_bytes`] reads it off a cell, the one
/// caller since S3's lead ruling after slice 3b review pass 7 removed the
/// admitted fold.
fn slab_state_bytes(stamp: Option<(u32, u32, u32)>, image: Option<(u32, u32, u32)>) -> u64 {
    let stamp = stamp
        .map(|(width, height, count)| slab_stamp_bytes(width, height, count))
        .unwrap_or(0);
    let image = image
        .map(|(width, height, count)| slab_image_bytes(width, height, count))
        .unwrap_or(0);
    stamp.saturating_add(image)
}

/// The host bytes one cell's held slab keeps alive, the byte rule's
/// per-cell `held` term, rulings S2 and S1: the graph's stamp, read from
/// the cell's `slab_stamp` mirror, [`slab_stamp_bytes`], plus the
/// [`SlabImage`] the worker's `CellSlab` retains for the same grid,
/// [`slab_image_bytes`], read from the cell's `slab`. Both stay resident
/// from the admitted draw until the cell's next plane request. `held`
/// covers every cell's held slab, the requesting cell included, so a
/// re-request's peak charges the old image here and nowhere else: the
/// clone term is the stamp [`commit_slab`] clones alone, because the new
/// image replaces the old one rather than living beside a copy. The
/// admission and the read both sum this function over every worker cell
/// for their `held`, S2's lead ruling after slice 3b review pass 7: one
/// source, computed from the cells, the read taking the state as it
/// stands since S3's lead ruling after slice 3b review pass 7 removed the
/// admitted fold. A sum over the graph's held slab
/// rows would charge a cell not yet re-shown nothing and drop its
/// retained image, and a sum over `cell.slab` alone would charge a stamp
/// the recovered graph does not hold, so the mirror is the stamp's
/// source and `slab` the image's.
fn cell_held_bytes(cell: &Cell) -> u64 {
    slab_state_bytes(
        cell.slab_stamp
            .map(|stamp| (stamp.width, stamp.height, stamp.sample_count)),
        cell.slab
            .as_ref()
            .map(|held| (held.image.width, held.image.height, held.image.sample_count)),
    )
}

/// The tier C draw slot of one cell: the pre-sized raster, the output
/// bytes the wasm32 glue blits into the cell's canvas, and the
/// presentation a window or residency change rebuilds before the next
/// present. Host-compiled, so the native tests drive the whole tier C
/// path.
struct CpuSlot {
    raster: CpuRaster,
    bytes: Vec<u8>,
    presentation: Option<Presentation>,
    presentation_stale: bool,
}

/// The plane facts one successful plane leaves behind for its reply, the
/// post-pass's own spacing from the `OrthoImage` and the edge letters from
/// the plane's own display cosines. D9 adds the window the plane was drawn
/// under, the reply the page's shown-window record adopts.
#[derive(Clone, Debug, PartialEq)]
struct PlaneFacts {
    residency: u64,
    viewport: u32,
    width: u32,
    height: u32,
    column_mm: f64,
    row_mm: f64,
    absent: u32,
    /// Left, right, top, bottom, PS3.3 C.7.6.1.1.1's letters.
    letters: [&'static str; 4],
    /// The window the worker applied to the plane, D9: the centre, the
    /// width and the VOI LUT Function the drawn pixels name, `None` only
    /// when no window was applied at all.
    window: Option<(f32, f32, VoiFunction)>,
}

/// The probe reply's fixed record, copied out in the `copy_state` pattern:
/// the residency id as a `u64` at 0..8, the modality value as an `f32` at
/// 8..12, and the patient point of the pixel as three `f64` at 12..36.
struct ProbeRecord {
    residency: u64,
    value: f32,
    patient: [f64; 3],
}

/// The slab request one cell's recovery re-shows, F-253 slice 3b, AC18:
/// the page fields of the cell's held slab, carried in the [`ReshowEntry`]
/// beside the plane the fallback draws. The recovery re-shows from the
/// retained [`SlabImage`], pass 2's S2 ruling, so the entry carries the
/// request's identity and no samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SlabRequest {
    pub(crate) mode: u32,
    pub(crate) index: f64,
    pub(crate) horizontal: f64,
    pub(crate) vertical: f64,
    pub(crate) thickness_mm: f64,
    pub(crate) blend: u32,
}

/// What the recovery planner re-shows, AC22: one cell's held plane with a
/// bumped generation, computed from the residency table alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReshowEntry {
    pub(crate) viewport: u32,
    pub(crate) residency: u64,
    pub(crate) request: PlaneRequest,
    /// The named plane an oblique entry rotates over.
    pub(crate) base: PlaneName,
    pub(crate) generation: u32,
    /// The page fields of the plane the entry's request draws, the stamp
    /// beside the cell's held image, D1's lead ruling after slice D review
    /// pass 10: the re-show draws and reports the same plane, so the graph's
    /// held identity never labels the image the re-show uploads with the
    /// last plane that presented.
    pub(crate) stamp: PlaneStamp,
    /// The cell's held slab request, F-253 slice 3b, AC18: `Some` when the
    /// cell holds a slab, so the recovery re-shows the slab the controls
    /// name, and the plane beside it is the fallback a re-show the rebuilt
    /// device refuses draws. `None` on a plane cell.
    pub(crate) slab: Option<SlabRequest>,
}

/// What the recovery driver draws for one entry, the re-resliced plane
/// from the still-resident host volume and the chain to set before it.
/// Host-compiled so the recovery rows drive the fallback's worker half,
/// the S1 and S5 lead rulings after slice 4 review pass 1.
pub(crate) struct ReshowDraw {
    pub viewport: u32,
    pub residency: u64,
    pub image: OrthoImage,
    pub background: Background,
    pub chain: LutChain,
    /// The cell draws on tier C, whose slot the host path already
    /// presented.
    pub(crate) cpu: bool,
    /// The cell's CSS box and device pixel ratio at the re-show, D4's fit
    /// input for the GPU arm's camera.
    pub(crate) css_width: f64,
    pub(crate) css_height: f64,
    pub(crate) dpr: f64,
    /// The page fields of the plane the re-show presents, the stamp beside
    /// the held image it uploads, what its presented event names, D1's lead
    /// ruling after slice D review pass 10.
    pub(crate) stamp: PlaneStamp,
}

/// The recovery decision over the device state, AC22.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryAction {
    /// No loss was reported.
    Live,
    /// A recoverable loss, `caps::recovers_from`: rebuild and re-show the
    /// cells' planes from the still-resident host volume.
    Rebuild,
    /// A deliberate destroy, which the worker does not rebuild from.
    Unavailable,
}

/// One step of the recovery driver's order, AC22, host-testable because
/// none of it touches the canvas table, review D3.
#[derive(Clone, Debug)]
pub(crate) enum RecoveryStep {
    /// `install_recovered` with the rebuilt device's `Recovered`, gpu.rs
    /// recover's contract line "The caller reinstalls the pipelines".
    Install,
    /// Re-attach one GPU cell's surface on the rebuilt device:
    /// `install_recovered` dropped every surface and every GPU slot.
    Reattach(u32),
    /// Re-show one entry's plane from the still-resident host volume.
    Reshow(ReshowEntry),
    /// Re-show one slab entry's slab, F-253 slice 3b, AC18: the driver
    /// re-admits the entry's slab request through the same admission, and
    /// a re-show the rebuilt device refuses draws the entry's plane with
    /// the refusal named, the fallback the driver's slab arm owns.
    ReshowSlab(ReshowEntry),
}

/// The recovery driver's order, AC22 and review D3: the recovered
/// resources install first, then each GPU cell's surface re-attaches, then
/// the re-show list's planes and slabs draw in the list's order. No
/// re-show draw runs ahead of the install, so none meets the dead
/// device's pipelines, and a GPU cell's surface is back before its own
/// re-show reconfigures it. The wasm32 driver runs exactly these steps.
pub(crate) fn recovery_steps(
    entries: Vec<ReshowEntry>,
    gpu_viewports: Vec<u32>,
) -> Vec<RecoveryStep> {
    let mut steps = vec![RecoveryStep::Install];
    for viewport in gpu_viewports {
        steps.push(RecoveryStep::Reattach(viewport));
    }
    for entry in entries {
        if entry.slab.is_some() {
            steps.push(RecoveryStep::ReshowSlab(entry));
        } else {
            steps.push(RecoveryStep::Reshow(entry));
        }
    }
    steps
}

/// One step of the slab re-show's order, F-253 slice 3b, AC18, D2's lead
/// ruling after this slice's review pass 1, host-testable because none of
/// it touches the canvas table. The list `slab_reshow_steps` returns
/// starts at what follows the admission's answer, which the caller
/// already holds, S3's lead ruling after slice 3b review pass 2, so the
/// admission itself is the caller's step and no list member. The wasm32
/// driver in volume.rs's recovery arm consumes the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlabReshowStep {
    /// The cell's one surface moves to the slab row through
    /// `move_surface`, ruling OQ1, only after the admission answered Ok,
    /// so a refused re-show leaves the surface on the plane row the
    /// fallback's plane draws on.
    MoveToSlab,
    /// The retained slab shows on the slab row the surface now owns,
    /// slice 4's wiring.
    ShowSlab,
}

/// The slab re-show's order, D2's lead ruling after slice 3b review pass
/// 1: the surface moves to the slab row only once the admission succeeds.
/// The caller already holds the admission's answer, so the list starts at
/// what follows it, S3's lead ruling after slice 3b review pass 2: an
/// admitted re-show's list is the surface move and the slab draw, and a
/// refused re-show's list is empty, no surface move and no slab draw, the
/// fallback plane drawing with the surface still on the plane row, the
/// plan's ownership rule's "a refusal after the surface move and before a
/// successful upload moves the surface back" never reaching a move at
/// all. A driver that iterates the list admits once, the caller's own
/// admission, never twice and never by skipping a first step by
/// convention. The wasm32 driver consumes these steps, slice 4's wiring.
pub(crate) fn slab_reshow_steps(admitted: bool) -> Vec<SlabReshowStep> {
    if admitted {
        vec![SlabReshowStep::MoveToSlab, SlabReshowStep::ShowSlab]
    } else {
        Vec::new()
    }
}

/// One step of the re-attach driver's order, N3's review note after slice
/// C2b review pass 3, host-testable because none of it touches the canvas
/// table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RebindStep {
    /// The surface configures at the cell's extent before the graph binds
    /// it, `bind_surface`'s documented contract, D2's ruling after slice
    /// C2b review pass 2, and the configured format is checked against the
    /// graph's.
    Configure,
    /// The graph binds the configured surface.
    Bind,
    /// The row's GPU slot is recreated through `rebind_stored`, D1's
    /// ruling, because `rebind` refuses `StoredNeedsRebind` for every
    /// viewport that owns a stored texture, and the recreated slot holds a
    /// zero texture the caller uploads again through the re-show's
    /// `show_ortho`.
    RebindStored,
    /// The cell's slab row rebinds through the graph's `rebind`, F-253
    /// slice 3b, AC18: the slab row owns no stored texture, so `rebind`
    /// does not refuse, and the recreated slot clears the row's
    /// `held_slab` with it, slice 2b's D3 ruling. The slab re-show then
    /// re-stages the binding beside the retained image, and the surface
    /// moves to the row only once that admission succeeds, D2's lead
    /// ruling after this slice's review pass 1, `slab_reshow_steps`'s
    /// plan, never here in the re-attach.
    RebindSlabRow,
}

/// The re-attach driver's order, N3: the surface configures, then the
/// graph binds it, then the stored slot is recreated. A cell that holds a
/// slab row, F-253 slice 3b, then rebinds that row and stops: the surface
/// moves nowhere in the re-attach, D2's lead ruling after slice 3b review
/// pass 1, the move being the slab re-show's own step after its
/// admission. The wasm32 driver in `canvas.rs` runs exactly these steps in
/// this order, slice 4's loop: configure, bind, the stored rebind
/// through `rebind_stored`, and, when the table tracks a slab row for the
/// cell, the slab row's rebind through `rebind`, which recreates the
/// row's slot and clears its `held_slab`, slice 2b's D3 ruling, before the
/// function returns and the re-show list runs. A cell with no slab row
/// stops after the stored rebind. The order is pinned here and consumed
/// there instead of checked by reading.
pub(crate) fn rebind_steps(held_slab: bool) -> Vec<RebindStep> {
    let mut steps = vec![
        RebindStep::Configure,
        RebindStep::Bind,
        RebindStep::RebindStored,
    ];
    if held_slab {
        steps.push(RebindStep::RebindSlabRow);
    }
    steps
}

// S2's lead ruling after slice 4 review pass 3, S1's after pass 4: the
// steps where canvas.rs and the recovery driver apply the state machine's
// answers are host-compiled, the wasm32 code supplying its steps as
// closures and never deciding a placement of its own, so the placements
// the wasm32 builds alone cannot show are pinned by rows.

/// The flag one rebind step leaves the cell's `surface_on_slab` at,
/// S2's lead ruling after slice 4 review pass 3: the step that applies the
/// state machine's answer is this host-compiled function, the
/// host-compiled [`rebind_loop`] calling it as it runs [`rebind_steps`],
/// canvas.rs supplying that loop its wasm32 steps, so the reset sits
/// where the bind happens and a rebind step failing after it leaves
/// through its own error with the flag already false, the re-show's move
/// then acting on the row the bind bound. The `Bind` step answers the
/// machine's `after_rebind`, the surface binding to the plane row
/// whatever the flag said at the loss, and every other step answers
/// `None`, the flag standing where it was.
pub(crate) fn rebind_flag_step(step: RebindStep, on_slab: bool, has_slab: bool) -> Option<bool> {
    match step {
        RebindStep::Bind => Some(
            crate::surface_state::SurfaceState::new(on_slab, has_slab)
                .after_rebind()
                .on_slab(),
        ),
        RebindStep::Configure | RebindStep::RebindStored | RebindStep::RebindSlabRow => None,
    }
}

/// The re-attach loop itself, S1's lead ruling after slice 4 review pass
/// 4: the wasm32 loop in `canvas.rs` is lifted here, host-compiled, and
/// runs [`rebind_steps`] over a step closure the wasm32 code supplies,
/// placing the flag reset itself. The flag the table keeps follows the
/// machine's `Bind` step inside the loop, [`rebind_flag_step`] answering
/// there and nowhere else, so a rebind step failing after the bind, the
/// stored rebind or the slab row's, leaves through its own error with
/// the flag already false, the re-show's move then acting on the row the
/// bind bound, and no later step running. The row that pins the
/// placement is `the_rebind_flag_resets_at_the_bind_step_inside_the_loop`.
///
/// # Errors
///
/// The first failing step's own error text.
pub(crate) fn rebind_loop(
    on_slab: bool,
    held_slab: bool,
    mut run_step: impl FnMut(RebindStep) -> Result<(), String>,
    mut apply_flag: impl FnMut(bool),
) -> Result<(), String> {
    for step in rebind_steps(held_slab) {
        run_step(step)?;
        if let Some(flag) = rebind_flag_step(step, on_slab, held_slab) {
            apply_flag(flag);
        }
    }
    Ok(())
}

/// The recovery driver's move back after a refused slab re-show draw,
/// S2's lead ruling after slice 4 review pass 3: the step that applies the
/// state machine's answer is this host-compiled function, the
/// host-compiled [`reshow_failure_arm`] calling it with
/// `volume_move_surface` as the seam, so a row pins the arm's shape. The
/// machine's `refusal_restores` decides whether a move back runs, and
/// the move is best effort, S3's ruling: a refused move back still
/// leaves the refusal push and the plane fallback to run, so the
/// function answers whether the move back landed and never propagates
/// the move's own refusal.
pub(crate) fn reshow_move_back(
    moved: crate::surface_state::MovePlan,
    move_surface: impl FnOnce(bool) -> Result<crate::surface_state::MovePlan, VolumeRefusal>,
) -> bool {
    if moved.refusal_restores().is_none() {
        return false;
    }
    move_surface(false).is_ok()
}

/// The recovery driver's failure arm itself, S1's lead ruling after
/// slice 4 review pass 4: the move back, the refusal push and the plane
/// fallback run in this one host-compiled function, the wasm32 glue
/// calling it with its three steps as closures, so a row pins the arm's
/// shape and not only the move back's answer. The move back is the
/// host-compiled [`reshow_move_back`], best effort, S3's ruling: a
/// refused move back still leaves the refusal push and the plane
/// fallback to run. The arm's answer is the fallback's, the glue's `?`
/// propagating it, never the move's own refusal. The row that pins the
/// arm is `the_failure_arm_keeps_going_after_a_refused_move_back`.
pub(crate) async fn reshow_failure_arm<F, Fut>(
    moved: crate::surface_state::MovePlan,
    move_back: impl FnOnce(bool) -> Result<crate::surface_state::MovePlan, VolumeRefusal>,
    refusal_push: impl FnOnce(),
    plane_fallback: F,
) -> Result<(), String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let _ = reshow_move_back(moved, move_back);
    refusal_push();
    plane_fallback().await
}

/// One step of the tier C resize driver's order, N2's review note after
/// slice C2b review pass 3, host-testable because none of it touches the
/// publications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TierCResizeStep {
    /// The worker's own resize re-presents the held plane at the new
    /// extent. The canvas clears only after this check passes, N2: a
    /// worker refusal, `NoCell` among them, leaves the canvas as it was.
    WorkerResize,
    /// The canvas bitmap takes the new extent, which clears it.
    ResizeBitmap,
    /// The publication rebuilds at this extent before the blit reads it,
    /// D3's ruling after slice C2b review pass 2. The step is absent when
    /// the extent did not move, `publication_rebuild_extent`'s answer.
    Rebuild([u32; 2]),
    /// The blit presents the publication's bytes after the publish step
    /// re-presented the held plane into the worker's bytes, D2.
    Blit,
}

/// The tier C resize driver's order, N2: the worker's resize check passes
/// first, then the bitmap clears, then a moved extent rebuilds the
/// publication at the new extent, then the blit. The wasm32 branch runs
/// exactly these steps in this order, so removing the rebuild's `retain`
/// call there leaves a step the branch no longer performs, and the step
/// list itself is pinned by the host test.
pub(crate) fn tier_c_resize_steps(
    recorded: Option<[u32; 2]>,
    extent: [u32; 2],
) -> Vec<TierCResizeStep> {
    let mut steps = vec![TierCResizeStep::WorkerResize, TierCResizeStep::ResizeBitmap];
    if let Some(rebuild) = publication_rebuild_extent(recorded, extent) {
        steps.push(TierCResizeStep::Rebuild(rebuild));
    }
    steps.push(TierCResizeStep::Blit);
    steps
}

mod fusion;

use self::fusion::FusionPairs;

/// The volume worker's state. One worker, one wasm instance, one thread.
struct VolumeWorker {
    bulk: Option<Bulk>,
    staged: Vec<StagedSeries>,
    residencies: Vec<Residency>,
    fusion: FusionPairs,
    /// The worker's own per-cell table, `CAPACITY` slots indexed by
    /// viewport, AC23.
    cells: Vec<Option<Cell>>,
    ring: EventRing,
    next_ticket: u32,
    next_residency_id: u32,
    /// The summed residency budget eviction enforces, in bytes. The
    /// production value is [`VOLUME_RESIDENCY_BYTES`], and the per-series
    /// `ResidencyExceeded` check reads the same field, so the size refusal
    /// and the eviction agree on what fits. A native test has no fixture
    /// large enough to move tiny volumes near 256 MiB, so the eviction
    /// tests shrink the field through `set_residency_budget`.
    residency_budget: u64,
    /// The code of the refusal the most recent construct, plane, slab or
    /// window call answered, 0 after a call that drew, S2's reply the worker names
    /// without a ring read, S3: the ring drains once per animation frame,
    /// never after each message.
    last_refusal: u32,
    /// The next last-use stamp the least-recently-used eviction orders by.
    next_use: u64,
    /// The next draw attempt's nonce, D2: the GPU arm's tick writes the
    /// graph-drawn record under it, so a draw whose tick never ran takes
    /// nothing, D2's pass 9 ruling keeps the record's contents the graph's
    /// own held identity.
    draw_nonce: u64,
    /// The adapter's `max_texture_dimension_3d`, F-253's sample-count
    /// ceiling, ruling Q4. The wasm32 glue sets it from the resolved
    /// context's caps at the bind, slice 4's wiring, and again after
    /// every recovery, S4's amendment to slice 4, with a row each. Until
    /// then the field holds the HLD section 7 tier B floor of 256, the
    /// conservative bound, so a ceiling computed before the glue's set
    /// cannot overpromise. The page does not show the field until
    /// slice 5, so no page path in this slice acts on a maximum computed
    /// from the placeholder.
    slab_max_tex_3d: u32,
    /// The slab host budget, [`SLAB_HOST_BYTES`] in production and the
    /// tests' seam value after `set_slab_host_budget`, the residency
    /// budget's pattern.
    slab_host_budget: u64,
    /// The last slab refusal's own maximum, the value the refusal record
    /// names, D1 and S1's lead ruling after slice 3b review pass 6: the
    /// refusal reply carries it in its own field and it is never written
    /// into the cell. `None` when the refused request's frame did not
    /// resolve. Its lifetime is exactly [`Self::last_refusal`]'s, S1's
    /// lead ruling after slice 3b review pass 7: [`Self::record_refusal`]
    /// writes both together, so a slab refusal whose frame resolved sets
    /// it and any other refusal and any admitted request clear it.
    slab_refusal_max: Option<f64>,
    /// The number of `slab_samples` calls the worker has made, F-253's
    /// counter, read by the host tests of AC11, AC12 and AC16. A ceiling
    /// refusal never moves it, because the admission runs before the grid
    /// is computed.
    slab_sample_calls: u64,
    #[cfg(not(target_arch = "wasm32"))]
    next_address: u32,
    /// Each GPU cell's retained canvas, one slot per viewport, AC22 and
    /// review D3: the recovery driver re-attaches each GPU cell's surface
    /// from it, and `attach_offscreen_canvas` consumes the canvas, so the
    /// worker keeps its own reference. wasm32 only, because web-sys is.
    #[cfg(target_arch = "wasm32")]
    gpu_canvases: Vec<Option<web_sys::OffscreenCanvas>>,
}

/// One MPR cell's state: the residency it draws from, its orientation
/// request and window, the plane it holds, and its tier C slot when the
/// worker drew it on the CPU surface.
struct Cell {
    viewport: u32,
    /// The residency id the cell draws from, 0 until a construct links one.
    residency: u64,
    /// The cell's current named plane, the base an oblique request rotates
    /// over, axial by default.
    base: PlaneName,
    /// The cell's current orientation request, the re-show list's held
    /// plane, None until the first drawn plane.
    request: Option<PlaneRequest>,
    /// The cell's current window, initialised from the residency's initial
    /// window when the construct links.
    window: Option<CellWindow>,
    /// The last drawn plane, what a refused request keeps and a window
    /// change re-presents without a re-reslice.
    held: Option<CellPlane>,
    /// The page fields of the plane the cell's canvas last presented, what
    /// the presented event names. `None` until a draw landed: every drawn
    /// frame's own report records it through the one push decision, the
    /// tier C slot's request stamp or the graph's own held identity, D1's
    /// lead ruling after slice D review pass 10, so a skipped `show_ortho`
    /// leaves the previous plane's stamp standing.
    drawn: Option<PlaneStamp>,
    /// The last plane's facts, the reply the page's aspect path consumes.
    facts: Option<PlaneFacts>,
    /// The cell's held slab, F-253 slice 3a, `None` until an admitted slab
    /// request and cleared by the next plane request, which moves the cell
    /// back to its plane row.
    slab: Option<CellSlab>,
    #[cfg(target_arch = "wasm32")]
    ray: Option<ray::AppliedRay>,
    #[cfg(target_arch = "wasm32")]
    ray_appearance: ray_appearance::RayAppearance,
    /// The dimensions of the slab stamp the graph still holds for the
    /// cell, ruling D5, `None` until an admitted slab request. A plane
    /// request does not clear it, the same lifetime as the graph's
    /// `slot.slab` binding, so a slab, plane, slab sequence charges the
    /// real peak. Through recovery the mirror follows the graph on all
    /// three paths, S5's lead ruling after slice 3b review pass 1:
    /// `reshow_entries` clears it, the device's bindings having died with
    /// the device, an admitted re-show sets it beside the admission, a
    /// refused one clears it with the slab state, and a slab-then-plane
    /// cell's stays cleared because the recovery re-shows no slab for it.
    slab_stamp: Option<CellSlabStamp>,
    /// The generation the recovery planner bumps. No export returns it
    /// and no path compares it yet: the page replies that carry it are
    /// slice D's, so the stale-against-the-re-show rule describes nothing
    /// a page can read today, review N5.
    generation: u32,
    /// The CSS box the cell presents at, the view's fit input.
    css_width: f64,
    css_height: f64,
    dpr: f64,
    /// The tier C slot, present exactly when the cell drew on the CPU
    /// surface. A cell without one draws through the canvas table's graph
    /// on tiers A and B, wasm32 only.
    cpu: Option<CpuSlot>,
    /// True until `set_voi` has run for the current residency's chain, the
    /// stale rule that puts the series pair ahead of the first
    /// `show_ortho` of a viewport and of the first one after a series
    /// replace, `graph.rs:2825-2834`. Host-compiled so the window path's
    /// stale mark, D1's lead ruling after slice 4 review pass 1, is one
    /// field the host rows read and the wasm32 glue's plane draw applies.
    needs_chain: bool,
}

impl VolumeWorker {
    fn new() -> Self {
        Self {
            bulk: None,
            staged: Vec::new(),
            residencies: Vec::new(),
            fusion: FusionPairs::default(),
            cells: {
                let mut cells = Vec::new();
                cells.resize_with(CAPACITY, || None);
                cells
            },
            ring: EventRing::new(),
            next_ticket: 1,
            next_residency_id: 1,
            residency_budget: VOLUME_RESIDENCY_BYTES,
            last_refusal: 0,
            next_use: 0,
            draw_nonce: 0,
            slab_max_tex_3d: 256,
            slab_host_budget: SLAB_HOST_BYTES,
            slab_refusal_max: None,
            slab_sample_calls: 0,
            #[cfg(not(target_arch = "wasm32"))]
            next_address: 1,
            #[cfg(target_arch = "wasm32")]
            gpu_canvases: (0..CAPACITY).map(|_| None).collect(),
        }
    }

    /// Point the residency budget at a test value. The production value is
    /// the named constant the construct export reads; this seam exists so
    /// the eviction tests can exceed the summed bytes with tiny fixtures.
    #[cfg(test)]
    fn set_residency_budget(&mut self, budget: u64) {
        self.residency_budget = budget;
    }

    /// Point the slab sample-count ceiling at the value the caller names:
    /// production sets it from the opened or rebuilt device's adapter
    /// limit, S4's amendment to slice 4, and the AC12 rows set it at a
    /// test value, the residency budget seam's pattern.
    fn set_slab_max_tex_3d(&mut self, max_tex_3d: u32) {
        self.slab_max_tex_3d = max_tex_3d;
    }

    /// Point the slab host budget at a test value, the residency budget
    /// seam's pattern, F-253's AC12 rows.
    #[cfg(test)]
    fn set_slab_host_budget(&mut self, budget: u64) {
        self.slab_host_budget = budget;
    }

    /// One cell's shown slab maximum, computed at read, D1 and S1's lead
    /// ruling after slice 3b review pass 6: no cell field caches it, so a
    /// refusal at another frame leaves nothing behind and another cell's
    /// draw cannot leave a read stale. `None` for an unbound viewport, so
    /// a host test can tell an absent cell from a reported 0.
    #[cfg(test)]
    fn cell_slab_max_mm(&self, viewport: u32) -> Option<f64> {
        let index = usize::try_from(viewport).ok()?;
        self.cells
            .get(index)
            .and_then(Option::as_ref)
            .map(|cell| self.shown_max_mm(cell))
    }

    /// One cell's shown maximum, computed from the current state each
    /// read, D1 and S1's lead ruling after slice 3b review pass 6: no cell
    /// field caches it, so a refusal at another frame cannot leave a value
    /// behind and another cell's draw cannot leave one stale, and every
    /// reply carrying a maximum reads through this method and the one
    /// function, [`slab_shown_max`]. `held` is every held cell's
    /// [`cell_held_bytes`] as they stand, the same sum the admission
    /// takes, S2's lead ruling after slice 3b review pass 7, so a read
    /// reflects any cell's draw the
    /// moment it lands. A cell that holds a slab reads at its own held
    /// frame through the direct call, S3's lead ruling after slice 3b
    /// review pass 7: the admitted fold was the identity over the same
    /// expression [`cell_held_bytes`] prices, so the read takes the state
    /// as it stands, the clone the mirror's stamp, and the clamp is the
    /// held thickness,
    /// an equal request short-circuiting. A plane cell reads at the plane
    /// it holds, the clone the staged stamp, and the clamp's input 0.0,
    /// the plane path having cleared the held slab's worker state, the
    /// same rule the plane draw's reply always named. Tier C draws no
    /// slab and reads 0.0.
    fn shown_max_mm(&self, cell: &Cell) -> f64 {
        if cell.cpu.is_some() {
            return 0.0;
        }
        let held = self.cells.iter().flatten().map(cell_held_bytes).sum();
        let own_stamp = cell
            .slab_stamp
            .map(|stamp| slab_stamp_bytes(stamp.width, stamp.height, stamp.sample_count))
            .unwrap_or(0);
        let Some(residency) = self
            .residencies
            .iter()
            .find(|residency| residency.id == cell.residency)
        else {
            return 0.0;
        };
        match cell.slab.as_ref() {
            Some(held_slab) => {
                let Ok(request) = mapped_request(
                    residency,
                    held_slab.mode,
                    held_slab.index,
                    held_slab.horizontal,
                    held_slab.vertical,
                ) else {
                    return 0.0;
                };
                // The direct call, S3's lead ruling after slice 3b review
                // pass 7: the admitted fold removed `own` and joined
                // `own_committed`, the same expression [`cell_held_bytes`]
                // prices, so the fold was the identity `held - own +
                // own_committed == held` and the read prices the state as
                // it stands.
                slab_shown_max(
                    &residency.volume,
                    cell.base,
                    request,
                    self.slab_max_tex_3d,
                    held,
                    own_stamp,
                    self.slab_host_budget,
                    held_slab.thickness_mm,
                )
            }
            None => {
                let Some(request) = cell.request else {
                    return 0.0;
                };
                slab_shown_max(
                    &residency.volume,
                    cell.base,
                    request,
                    self.slab_max_tex_3d,
                    held,
                    own_stamp,
                    self.slab_host_budget,
                    0.0,
                )
            }
        }
    }

    /// Advance and return the last-use stamp counter, never through 0.
    fn next_use_stamp(&mut self) -> u64 {
        self.next_use = if self.next_use == u64::MAX {
            1
        } else {
            self.next_use + 1
        };
        self.next_use
    }

    fn fresh_ticket(&mut self) -> u32 {
        let ticket = self.next_ticket;
        self.next_ticket = next_nonzero(self.next_ticket);
        ticket
    }

    /// Reserve `len` bytes and return the write address.
    ///
    /// `0` means refused and no slot was created. A second call while one
    /// allocation is outstanding returns `0` and keeps the first. An
    /// instance larger than the residency budget can never construct, so
    /// the slot refuses it here.
    fn alloc(&mut self, len: u32) -> u32 {
        if self.bulk.is_some() || u64::from(len) > VOLUME_RESIDENCY_BYTES {
            return 0;
        }
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        let bytes = vec![0_u8; size];
        let address = self.address_for(&bytes);
        if address == 0 {
            return 0;
        }
        let ticket = self.fresh_ticket();
        self.bulk = Some(Bulk { ticket, bytes });
        address
    }

    /// Lifetime ticket for the outstanding allocation. `0` when there is none.
    const fn bulk_ticket(&self) -> u32 {
        match &self.bulk {
            Some(bulk) => bulk.ticket,
            None => 0,
        }
    }

    /// Drop the outstanding slot when `ticket` is current. A foreign ticket
    /// leaves the slot.
    fn release_bulk(&mut self, ticket: u32) -> bool {
        match &self.bulk {
            Some(bulk) if ticket != 0 && ticket == bulk.ticket => self.bulk = None,
            _ => return false,
        }
        true
    }

    /// Copy test bytes into the outstanding allocation.
    ///
    /// Wasm writes the same bytes through the address `alloc` returned,
    /// which a native test has no view of, so the tests copy through this
    /// seam instead.
    #[cfg(test)]
    fn write_bulk(&mut self, ticket: u32, bytes: &[u8]) -> bool {
        let Some(bulk) = self.bulk.as_mut() else {
            return false;
        };
        if bulk.ticket != ticket || bulk.bytes.len() != bytes.len() {
            return false;
        }
        bulk.bytes.copy_from_slice(bytes);
        true
    }

    /// Stage the outstanding bytes as one instance of one series key.
    ///
    /// `kind` is 0 for raw local file bytes and 1 for a multipart WADO-RS
    /// instance body, whose boundary is required. `stack` is the slice's
    /// position in the page's stack order, Instance Number, then file name,
    /// then frame, S3's lead ruling after slice C2b review pass 2: the
    /// automatic window's sample set is chosen over these positions, the
    /// stack route's own selection rule, not over the spatial order along
    /// the slice normal. The slot is consumed on success and left in place
    /// on every refusal, the foreign-ticket rule the session's release
    /// export states. A later stage of the same index replaces that slot,
    /// the legitimate-replacement rule of decode's stage, so a series'
    /// staged set never holds a repeated index and the set cannot refuse
    /// one at construct.
    fn stage(
        &mut self,
        ticket: u32,
        len: u32,
        series: u32,
        instance: u32,
        stack: u32,
        framing: StagingFraming<'_>,
    ) -> bool {
        let StagingFraming {
            kind,
            boundary,
            expected,
            local_claim,
        } = framing;
        if kind > 1 || (kind == 1 && boundary.is_empty()) {
            return false;
        }
        {
            let Some(bulk) = self.bulk.as_ref() else {
                return false;
            };
            if ticket == 0 || ticket != bulk.ticket {
                return false;
            }
            if bulk.bytes.len() != usize::try_from(len).unwrap_or(usize::MAX) {
                return false;
            }
        }
        let is_remote = expected.is_some();
        if let Err(refusal) = self.check_local_fusion_stage(series, instance, len, local_claim) {
            self.last_refusal = refusal.code();
            return false;
        }
        if let Some(set) = self.staged.iter().find(|set| set.series == series)
            && set.is_remote() != is_remote
        {
            self.last_refusal = VolumeRefusal::RemoteIdentity.code();
            return false;
        }
        if is_remote && !self.remote_stage_fits(series, instance, len) {
            self.last_refusal = VolumeRefusal::RemoteStageBudget.code();
            return false;
        }
        let bulk = match self.bulk.take() {
            Some(bulk) => bulk,
            None => return false,
        };
        self.last_refusal = 0;
        let body = StagedBody {
            bytes: bulk.bytes,
            kind,
            boundary: boundary.to_owned(),
            expected,
        };
        match self.staged.iter_mut().find(|set| set.series == series) {
            Some(set) => match set
                .instances
                .iter_mut()
                .find(|staged| staged.index == instance)
            {
                Some(slot) => {
                    slot.stack = stack;
                    slot.body = body;
                }
                None => set.instances.push(StagedInstance {
                    index: instance,
                    stack,
                    body,
                }),
            },
            None => self.staged.push(StagedSeries {
                series,
                instances: vec![StagedInstance {
                    index: instance,
                    stack,
                    body,
                }],
            }),
        }
        true
    }

    fn remote_stage_fits(&self, series: u32, instance: u32, len: u32) -> bool {
        let other_bytes = self
            .staged
            .iter()
            .filter(|set| set.is_remote())
            .flat_map(|set| {
                set.instances
                    .iter()
                    .filter(move |slot| set.series != series || slot.index != instance)
            })
            .map(|slot| u64::try_from(slot.body.bytes.len()).unwrap_or(u64::MAX))
            .fold(u64::from(len), u64::saturating_add);
        other_bytes <= self.residency_budget
    }

    fn discard_remote_stage(&mut self, series: u32) -> bool {
        let before = self.staged.len();
        self.staged
            .retain(|set| set.series != series || !set.is_remote());
        self.staged.len() != before
    }

    /// Construct the staged set of one series key, or refuse by name.
    ///
    /// A construct for a series whose residency already exists adopts that
    /// residency and adds the calling viewport's hold, a second construct
    /// from the same viewport not counting twice, because three cells
    /// asking for one series key serialize in the single-threaded worker
    /// and one construction runs. Otherwise the staged set is parsed,
    /// decoded, converted, grouped and constructed: the header-only
    /// grouping runs the size check over the plane records before any
    /// decode, the volume is assembled, and slices decode one at a time
    /// and are placed in the public order, so the decoded series is never
    /// held whole. A refusal keeps the staged set, so the retry AC16 asks
    /// for can construct it unchanged. A successful construct drops the
    /// series' staged slots, the plan's ownership ruling, on the build
    /// path and on the adopt path alike, so the bytes are not held
    /// resident beside the volume and the same indices can be staged
    /// again after a release or an eviction.
    fn construct(&mut self, series: u32, viewport: u32) -> Result<u32, VolumeRefusal> {
        if self.owns_local_fusion_stage(series) {
            return Err(VolumeRefusal::FusionStale);
        }
        // A construct is a use of the series' residency, whichever path
        // answers, so the stamp is drawn once here and the eviction reads
        // it least-recently-used first.
        let stamp = self.next_use_stamp();
        if let Some(residency) = self
            .residencies
            .iter_mut()
            .find(|residency| residency.series == series)
        {
            residency.last_used = stamp;
            if !residency.holds.contains(&viewport) {
                residency.holds.push(viewport);
            }
            // An adopt is a successful construct of the series, so its
            // staged slots drop here too. A residency exists only after a
            // construct already consumed a staged set, so anything staged
            // since is superseded and never held beside the volume.
            self.staged.retain(|set| set.series != series);
            let id = residency.id;
            self.link_cell(viewport, id);
            return Ok(u32::try_from(id).unwrap_or(0));
        }
        let built = self.build_residency(series, self.residency_budget)?;
        // Choose all victims before dropping any. Refusal keeps the old
        // residency and the staged bodies available for retry.
        self.evict_for(built.bytes, viewport)
            .map_err(VolumeRefusal::Volume)?;
        let id = self.install_residency(built, stamp, Some(viewport));
        self.link_cell(viewport, id);
        Ok(u32::try_from(id).unwrap_or(0))
    }

    fn build_residency(&self, series: u32, budget: u64) -> Result<Residency, VolumeRefusal> {
        let staged = self
            .staged
            .iter()
            .find(|set| set.series == series)
            .ok_or(VolumeRefusal::NotStaged)?;
        // Pass 1, headers only, one instance at a time: parse, project,
        // refuse a multiframe source, refuse a syntax the registry does
        // not register, and extract the plane record. No samples exist
        // yet, so no decode has run.
        let mut records = Vec::new();
        let mut registry: Option<Registry> = None;
        for staged in &staged.instances {
            let body = &staged.body;
            let parsed = parse_body(body)?;
            if parsed.transfer_syntax().dispatch_path() == DispatchPath::Encapsulated {
                // The coordinator ruling on D2: volume_construct decodes
                // compressed transfer syntaxes, parsing and decoding as the
                // plan says. The registry is built once per construct, and
                // only when an encapsulated instance needs it, and a
                // syntax it does not register refuses by name before any
                // decode.
                if registry.is_none() {
                    registry = Some(decode_support::build_registry().map_err(map_codec_support)?);
                }
                let built = registry.as_ref().ok_or(VolumeRefusal::Decode)?;
                if built.capability(parsed.transfer_syntax().uid()) != Capability::Available {
                    return Err(VolumeRefusal::UnsupportedSyntax);
                }
            }
            let metadata = project_metadata(&parsed).map_err(|_| VolumeRefusal::Attribute)?;
            refuse_multiframe(&metadata)?;
            records.push(plane_record(&metadata)?);
        }
        // The header-computed size check runs here, over the plane-only
        // records, and refuses ResidencyExceeded before any decode runs.
        // Ordinary construction allows the full per-series budget here.
        // A fusion candidate reserves only the room left by its owners.
        let candidate = group_planes(records, budget).map_err(VolumeRefusal::Volume)?;
        let mut volume =
            Volume::assemble_planes(candidate.clone()).map_err(VolumeRefusal::Volume)?;
        // S3, the lead ruling after slice C2b review pass 3: the staged
        // stack positions are the automatic window's sample set's
        // addresses, PS3.3 C.11.2.1.3.2, so the set is refused by name
        // unless it is exactly `0..dims[2]` once each. A duplicate pushes
        // more frames than the pool declared and an out-of-range position
        // drops its slice, and either changes the pooled sample set
        // silently, which is the quietly wrong pixel. Slice D is the
        // caller that computes the positions, so the check belongs at this
        // boundary before any decode runs.
        let slices = usize::try_from(volume.dims[2]).map_err(|_| VolumeRefusal::Decode)?;
        let mut seen = vec![false; slices];
        for instance in &staged.instances {
            let position =
                usize::try_from(instance.stack).map_err(|_| VolumeRefusal::StackPositions)?;
            match seen.get_mut(position) {
                Some(slot) if !*slot => *slot = true,
                _ => return Err(VolumeRefusal::StackPositions),
            }
        }
        if seen.iter().any(|seen| !seen) {
            return Err(VolumeRefusal::StackPositions);
        }
        // D6's ruling: the page stages each slice at its stack position
        // and the volume's slices sit in spatial order, so the residency
        // records which sorted slice holds each stack position. The check
        // above refuses unless the positions are exactly 0..slices once
        // each, so every entry is written. `volume.order[n]` is the
        // arrival index of the slice at sorted position n, and the
        // arrivals index the staged set's own slots.
        let mut stack_slice = vec![u32::MAX; slices];
        for (sorted, arrival) in volume.order.iter().enumerate() {
            let Some(entry) = staged.instances.get(*arrival) else {
                return Err(VolumeRefusal::Decode);
            };
            let position =
                usize::try_from(entry.stack).map_err(|_| VolumeRefusal::StackPositions)?;
            let Some(slot) = stack_slice.get_mut(position) else {
                return Err(VolumeRefusal::StackPositions);
            };
            *slot = u32::try_from(sorted).map_err(|_| VolumeRefusal::Decode)?;
        }
        // The series' agreed modality transform and photometric
        // interpretation, from the grouped records' first slice. The
        // grouping refuses a Modality LUT Sequence and a disagreement, so
        // the rescale pair is one and the same on every slice. The chain
        // the worker builds owns this transform on every tier and the
        // probe applies it once, so the host never applies it itself.
        let first = candidate.records.first().ok_or(VolumeRefusal::Decode)?;
        let series_modality = ModalityTransform::new(
            None,
            Some(first.rescale_slope),
            Some(first.rescale_intercept),
        )
        .map_err(|_| VolumeRefusal::Decode)?;
        let series_photometric = first.description.layout.photometric_interpretation();
        // The automatic window's sampled slices, the stack route's own
        // series_sample over the staged stack positions, S3's lead ruling
        // after slice C2b review pass 2, PS3.3 C.11.2.1.3.2. Each slice
        // carries its position in the page's stack order, Instance Number,
        // then file name, then frame, so the sample set is the same set of
        // slices the stack route pools, whatever the spatial order along
        // the slice normal is.
        let sampled = series_sample(usize::try_from(volume.dims[2]).unwrap_or(0))
            .map_err(|_| VolumeRefusal::Decode)?;
        let mut slice_zero_window: Option<(f32, f32)> = None;
        let mut slice_zero_function: Option<VoiFunction> = None;
        // The pool exists only when sorted slice 0 carries no file window,
        // the branch that needs it. A failed frame leaves the pool
        // unchanged, the pool's own contract, and is skipped.
        let mut auto_pool: Option<AutoWindowPool> = None;
        // Pass 2, one slice at a time in the public order: parse again for
        // the Pixel Data, decode the frame through the one codec edge,
        // native or encapsulated, unpack through the library's one reader,
        // convert to the volume's kind, and place.
        for (sorted, arrival) in volume.order.clone().into_iter().enumerate() {
            let body = staged
                .instances
                .get(arrival)
                .map(|entry| &entry.body)
                .ok_or(VolumeRefusal::Decode)?;
            let parsed = parse_body(body)?;
            // The plane's initial window reads sorted slice 0's file window
            // and its VOI LUT Function, PS3.3 C.11.2, from the projected
            // headers the plane records came from.
            if sorted == 0 {
                let metadata = project_metadata(&parsed).map_err(|_| VolumeRefusal::Attribute)?;
                slice_zero_window = window_pair_of(&metadata);
                slice_zero_function = voi_function_of(&metadata);
            }
            let description = candidate
                .records
                .get(arrival)
                .map(|record| record.description)
                .ok_or(VolumeRefusal::Decode)?;
            let containers = decode_slice_frame(&parsed, &description, registry.as_ref())?;
            let count = description
                .sample_count()
                .map_err(|_| VolumeRefusal::Attribute)?;
            let mut stored = vec![Stored(0.0); count];
            description
                .unpack(&containers, ByteOrder::LittleEndian, &mut stored)
                .map_err(|_| VolumeRefusal::Decode)?;
            // The automatic window branch: sorted slice 0 carried no file
            // window, so the sampled slices' stored samples pool through
            // the stack route's own pool, PS3.3 C.11.2.1.3.2. The sampled
            // positions are stack-order positions, S3's ruling, so the
            // slice's own staged position decides, not its spatial rank.
            // The pool is created at the first sampled slice and a failed
            // frame leaves it unchanged and is skipped. Each sampled
            // slice's own padding range, PS3.3 C.7.5.1.1.2, feeds the pool
            // through the remote route's reader shared in decode_support,
            // so a padded series windows identically in MPR and in its
            // stack view. A slice whose padding cannot be read is skipped,
            // the local route's fold rule, so a malformed padding element
            // costs that slice's samples, not the series' window.
            let stack_position = staged
                .instances
                .get(arrival)
                .map(|entry| entry.stack)
                .unwrap_or(u32::MAX);
            if sampled.contains(&usize::try_from(stack_position).unwrap_or(usize::MAX))
                && slice_zero_window.is_none()
            {
                if auto_pool.is_none()
                    && let Ok(pool) = AutoWindowPool::new(sampled.len())
                {
                    auto_pool = Some(pool);
                }
                if let Some(pool) = auto_pool.as_mut() {
                    let metadata =
                        project_metadata(&parsed).map_err(|_| VolumeRefusal::Attribute)?;
                    let padding = decode_support::padding_stored_range(
                        &metadata,
                        description.layout.photometric_interpretation(),
                        description.bits.pixel_representation() == PixelRepresentation::Signed,
                        u16::from(description.bits.bits_stored()),
                    );
                    if let Ok(padding) = padding {
                        // The pool's own contract: a refused frame leaves
                        // the pool unchanged and is skipped, the local
                        // route's fold rule. The declared count is the
                        // sampled set's, and the staged positions are a
                        // permutation of `0..dims[2]`, S3's ruling, so
                        // `TooManyFrames` cannot name a frame the set
                        // legitimately holds. It is refused, not skipped,
                        // because swallowing it would pool the first
                        // frames in spatial order and silently change the
                        // window.
                        match pool.add_frame(&stored, &series_modality, padding) {
                            Ok(()) => {}
                            Err(AutoWindowError::TooManyFrames) => {
                                return Err(VolumeRefusal::StackPositions);
                            }
                            Err(_) => {}
                        }
                    }
                }
            }
            let bytes = voxel_bytes(volume.voxel, &stored)?;
            let index = u32::try_from(sorted).map_err(|_| VolumeRefusal::Decode)?;
            volume.place(index, &bytes).map_err(VolumeRefusal::Volume)?;
        }
        let bytes = u64::try_from(volume.data.len()).map_err(|_| VolumeRefusal::Decode)?;
        let dims = volume.dims;
        // The plane's initial window, PS3.3 C.11.2: sorted slice 0's file
        // window with its VOI LUT Function when present, LINEAR when that
        // element is absent, otherwise the automatic window under
        // LINEAR_EXACT.
        let initial_window = match slice_zero_window {
            Some((centre, width)) => Some(CellWindow {
                centre,
                width,
                invert: false,
                function: slice_zero_function.unwrap_or(VoiFunction::Linear),
            }),
            // A pool the finish refuses leaves the initial window None,
            // review N2: the stderr sink on wasm32 is a no-op, so a print
            // would name nothing, and a failed automatic window is the
            // same no-window disposition a series without one has: every
            // first plane draw refuses `window` by name until the page
            // sends one.
            None => auto_pool
                .and_then(|pool| pool.finish().ok())
                .map(|auto| CellWindow {
                    centre: auto.center,
                    width: auto.width,
                    invert: false,
                    function: VoiFunction::LinearExact,
                }),
        };
        Ok(Residency {
            series,
            id: 0,
            volume,
            holds: Vec::new(),
            bytes,
            last_used: 0,
            modality: series_modality,
            photometric: series_photometric,
            initial_window,
            dims,
            stack_slice,
            // The series' Frame of Reference UID, from the grouped
            // candidate the construct already refuses a missing UID of.
            frame_of_reference: candidate.frame_of_reference.clone(),
            #[cfg(test)]
            sampled,
        })
    }

    fn install_residency(
        &mut self,
        mut residency: Residency,
        stamp: u64,
        viewport: Option<u32>,
    ) -> u64 {
        let id = u64::from(self.next_residency_id);
        self.next_residency_id = next_nonzero(self.next_residency_id);
        residency.id = id;
        residency.last_used = stamp;
        residency.holds = viewport.map_or_else(Vec::new, |viewport| vec![viewport]);
        self.staged.retain(|set| set.series != residency.series);
        self.residencies.push(residency);
        id
    }

    /// Construct, and land a refused event on the ring when the construct
    /// refuses. The handle or 0, the export's own answer.
    fn construct_or_refuse(&mut self, series: u32, viewport: u32) -> u32 {
        let outcome = self.construct(series, viewport);
        match outcome {
            Ok(handle) => {
                self.record_refusal(None, None);
                handle
            }
            Err(refusal) => {
                self.record_refusal(Some(refusal.clone()), None);
                // A construct refusal names no volume, so the residency id
                // at 0..8 stays 0.
                self.push_refused(viewport, refusal, 0);
                0
            }
        }
    }

    /// Record the refusal code the most recent construct, plane, window or
    /// slab call answered, or clear the record when the call drew, S3: the
    /// ring drains once per animation frame, never after each message, so
    /// a refusal reply names itself from this record, never from a ring
    /// event read. The slab refusal maximum is written here too, S1's
    /// lead ruling after slice 3b review pass 7, so the two records share
    /// one lifetime: `slab_max` is `Some` only for a slab refusal whose
    /// frame resolved, and every other recorded call, admitted or
    /// refused, clears it.
    fn record_refusal(&mut self, refusal: Option<VolumeRefusal>, slab_max: Option<f64>) {
        self.last_refusal = refusal.map_or(0, VolumeRefusal::code);
        self.slab_refusal_max = slab_max;
    }

    /// The recorded code, 0 when the last call drew.
    pub(crate) fn refusal_code(&self) -> u32 {
        self.last_refusal
    }

    /// Release one viewport's hold on one series' residency.
    ///
    /// A release from a viewport that holds nothing changes nothing. The
    /// residency drops only when the last holding viewport releases, so
    /// replacing the series in one preset cell never pulls the volume out
    /// from under the other two. Every hold release lands a released event
    /// on the ring, not only the last one: the plan's ruling is that
    /// residency is reference-counted per viewport and released per
    /// viewport, so kind 7 names one viewport's hold release and never
    /// means the volume is gone. The payload's residency id is what ties
    /// the event to the volume that may still be resident.
    fn release(&mut self, series: u32, viewport: u32) -> bool {
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.series == series)
        else {
            return false;
        };
        let Some(residency) = self.residencies.get_mut(position) else {
            return false;
        };
        let Some(hold) = residency.holds.iter().position(|held| *held == viewport) else {
            return false;
        };
        let id = residency.id;
        #[cfg(target_arch = "wasm32")]
        if let Some(cell) = self
            .cells
            .get_mut(usize::try_from(viewport).unwrap_or(usize::MAX))
            .and_then(Option::as_mut)
            && cell.residency == id
        {
            if cell.ray.is_some() && crate::canvas::volume_release_ray_row(viewport).is_err() {
                return false;
            }
            cell.ray = None;
            cell.ray_appearance = ray_appearance::RayAppearance::default();
        }
        residency.holds.remove(hold);
        let last = residency.holds.is_empty();
        if last && !self.fusion.pins(id) {
            self.residencies.remove(position);
        }
        if self.cell_residency(viewport) == Some(id) {
            self.retire_fusion_viewport(viewport);
        }
        self.push_released(viewport, id);
        true
    }

    /// Copy the ring the same way `EventRing::copy_pending` does.
    fn drain_events(&mut self, out: &mut [u8]) -> usize {
        self.ring.copy_pending(out)
    }

    /// A refusal lands a refused event on the ring, with the residency id
    /// of the volume it describes at 0..8, which is 0 when no volume
    /// exists to name, and the refusal code at 8..12. Both ranges sit
    /// inside the fixed 32-byte layout, so the `get_mut` guards cannot
    /// skip a write. A construct refusal names no volume, so its id is 0.
    fn push_refused(&mut self, viewport: u32, refusal: VolumeRefusal, residency: u64) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(0..8) {
            slot.copy_from_slice(&residency.to_le_bytes());
        }
        if let Some(slot) = payload.get_mut(8..12) {
            slot.copy_from_slice(&refusal.code().to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: KIND_REFUSED,
            viewport,
            seq,
            payload,
        });
    }

    /// A release lands a released event on the ring, with the residency id
    /// at 0..8.
    fn push_released(&mut self, viewport: u32, id: u64) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(0..8) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: KIND_RELEASED,
            viewport,
            seq,
            payload,
        });
    }

    fn resident_bytes(&self) -> u64 {
        self.residencies
            .iter()
            .map(|residency| residency.bytes)
            .fold(0, u64::saturating_add)
    }

    /// Make room for `needed` bytes among the residencies, evicting the
    /// least recently used first until the summed residency bytes plus
    /// `needed` fit the budget.
    ///
    /// The coordinator ruling on slice C2a review D1: eviction is a cost
    /// the asking cell pays and never one it imposes on another cell, so
    /// the only evictable residencies are the ones no viewport holds and
    /// the ones only the constructing viewport holds. Each eviction drops
    /// the residency and lands an evicted event on the ring carrying the
    /// residency id at payload bytes 0..8. When no evictable residency
    /// frees enough, the construct refuses `ResidencyExceeded` against
    /// the summed budget instead: the refused event lands from the
    /// construct's own refusal path, the cell keeps drawing its last
    /// plane, and the resident state is untouched.
    ///
    /// Fix round 4, the same review's measured defect: the victims are
    /// chosen before anything is removed. The evictable residencies are
    /// walked least recently used first and summed until they free
    /// enough, and when even all of them together free too little the
    /// refusal returns with the residency table and the ring untouched,
    /// so a construct that is then refused has evicted nothing and the
    /// refused event is the only event about it.
    fn evict_for(&mut self, needed: u64, viewport: u32) -> Result<(), VolumeError> {
        let resident = self.resident_bytes();
        if resident.saturating_add(needed) <= self.residency_budget {
            return Ok(());
        }
        // The candidates, least recently used first. A stable sort keeps
        // the table's order between equal stamps, the order the removed
        // one-at-a-time sweep read them in.
        let mut candidates: Vec<(usize, u64, u64, u64)> = self
            .residencies
            .iter()
            .enumerate()
            // `all` over an empty `holds` is true, so a residency no
            // viewport holds is a candidate beside one only the
            // constructing viewport holds.
            .filter(|(_, residency)| {
                !self.fusion.pins(residency.id)
                    && residency.holds.iter().all(|held| *held == viewport)
            })
            .map(|(position, residency)| {
                (position, residency.id, residency.bytes, residency.last_used)
            })
            .collect();
        candidates.sort_by_key(|&(.., last_used)| last_used);
        // Sum the candidates until they free enough. If they run out
        // first, refuse with the table untouched, so nothing has been
        // removed and no evicted event has landed.
        let mut freed = 0_u64;
        let mut chosen = 0_usize;
        for (index, &(_, _, bytes, _)) in candidates.iter().enumerate() {
            freed = freed.saturating_add(bytes);
            chosen = index + 1;
            if resident.saturating_sub(freed).saturating_add(needed) <= self.residency_budget {
                break;
            }
        }
        if resident.saturating_sub(freed).saturating_add(needed) > self.residency_budget {
            return Err(VolumeError::ResidencyExceeded {
                bytes: resident.saturating_add(needed),
                budget: self.residency_budget,
            });
        }
        candidates.truncate(chosen);
        // Remove the chosen victims highest position first, so every
        // remaining position still addresses the table, then land one
        // evicted event each.
        candidates.sort_by_key(|&(position, ..)| core::cmp::Reverse(position));
        for &(position, id, _, _) in &candidates {
            self.residencies.remove(position);
            self.push_evicted(id);
        }
        Ok(())
    }

    /// An eviction lands an evicted event on the ring, with the residency
    /// id at 0..8. The event belongs to no viewport, so the viewport field
    /// carries `u32::MAX`, the cache event's own rule: zero is a valid
    /// viewport id.
    fn push_evicted(&mut self, id: u64) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(0..8) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: KIND_EVICTED,
            viewport: u32::MAX,
            seq,
            payload,
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn address_for(&self, bytes: &[u8]) -> u32 {
        let addr = match bytes.first() {
            Some(byte) => core::ptr::from_ref(byte).addr(),
            None => 0,
        };
        u32::try_from(addr).unwrap_or(0)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn address_for(&mut self, bytes: &[u8]) -> u32 {
        let _ = bytes;
        let address = self.next_address;
        self.next_address = next_nonzero(self.next_address);
        address
    }
}

impl VolumeWorker {
    /// The cell slot index for `viewport`, or the named refusal.
    fn cell_index(&self, viewport: u32) -> Result<usize, VolumeRefusal> {
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::NoCell)?;
        if index >= CAPACITY {
            return Err(VolumeRefusal::NoCell);
        }
        if self.cells.get(index).and_then(Option::as_ref).is_none() {
            return Err(VolumeRefusal::NoCell);
        }
        Ok(index)
    }

    /// Bind the cell to the tier C surface: the per-viewport CPU canvas
    /// table's slot, pre-sized at bind, AC23's capacity guard first.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::Capacity`] for the ninth cell, [`VolumeRefusal::Raster`]
    /// for a CSS box the raster refuses.
    pub(crate) fn bind_cpu_cell(
        &mut self,
        viewport: u32,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<(), VolumeRefusal> {
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::Capacity)?;
        if index >= CAPACITY {
            return Err(VolumeRefusal::Capacity);
        }
        if self.cells.get(index).and_then(Option::as_ref).is_some() {
            return Err(VolumeRefusal::Capacity);
        }
        let raster = CpuRaster::open(css_width, css_height, dpr).map_err(VolumeRefusal::Raster)?;
        let cell = Cell {
            viewport,
            residency: 0,
            base: PlaneName::Axial,
            request: None,
            window: None,
            held: None,
            drawn: None,
            facts: None,
            slab: None,
            #[cfg(target_arch = "wasm32")]
            ray: None,
            #[cfg(target_arch = "wasm32")]
            ray_appearance: ray_appearance::RayAppearance::default(),
            slab_stamp: None,
            generation: 0,
            css_width,
            css_height,
            dpr,
            cpu: Some(CpuSlot {
                raster,
                bytes: Vec::new(),
                presentation: None,
                presentation_stale: false,
            }),
            needs_chain: false,
        };
        if let Some(slot) = self.cells.get_mut(index) {
            *slot = Some(cell);
        }
        Ok(())
    }

    /// The GPU bind's own guards, run before any canvas-table change so a
    /// refused bind, AC23's ninth cell or a double bind, replaces no
    /// surface, review N3. The bind itself repeats them.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::Capacity`] for the ninth cell or a double bind.
    pub(crate) fn ensure_gpu_bindable(&self, viewport: u32) -> Result<(), VolumeRefusal> {
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::Capacity)?;
        if index >= CAPACITY {
            return Err(VolumeRefusal::Capacity);
        }
        if self.cells.get(index).and_then(Option::as_ref).is_some() {
            return Err(VolumeRefusal::Capacity);
        }
        Ok(())
    }

    /// Bind the cell to the GPU surface, tiers A and B. The canvas itself
    /// binds through the canvas table; this records the cell the volume
    /// plane path draws from. A double bind refuses, the one canvas bind
    /// per cell. Host tests bind GPU cells to drive the worker half of the
    /// resize and the bind guards, which never touch a canvas.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::Capacity`] for the ninth cell or a double bind.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn bind_gpu_cell(
        &mut self,
        viewport: u32,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<(), VolumeRefusal> {
        self.ensure_gpu_bindable(viewport)?;
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::Capacity)?;
        let cell = Cell {
            viewport,
            residency: 0,
            base: PlaneName::Axial,
            request: None,
            window: None,
            held: None,
            drawn: None,
            facts: None,
            slab: None,
            #[cfg(target_arch = "wasm32")]
            ray: None,
            #[cfg(target_arch = "wasm32")]
            ray_appearance: ray_appearance::RayAppearance::default(),
            slab_stamp: None,
            generation: 0,
            css_width,
            css_height,
            dpr,
            cpu: None,
            needs_chain: false,
        };
        if let Some(slot) = self.cells.get_mut(index) {
            *slot = Some(cell);
        }
        Ok(())
    }

    /// One cell's residency id, `None` for an unbound viewport. The
    /// resize tick's presented event carries it.
    pub(crate) fn cell_residency(&self, viewport: u32) -> Option<u64> {
        let index = usize::try_from(viewport).ok()?;
        self.cells
            .get(index)
            .and_then(Option::as_ref)
            .map(|cell| cell.residency)
    }

    /// The page fields of the plane the cell's canvas last presented, what
    /// a tier C re-present or a tier C resize blit reports. The GPU ticks
    /// read the graph's `held_plane` instead, D1's lead ruling after slice
    /// D review pass 10. `None` before any plane drew.
    pub(crate) fn cell_drawn(&self, viewport: u32) -> Option<PlaneStamp> {
        let index = usize::try_from(viewport).ok()?;
        self.cells
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|cell| cell.drawn)
    }

    /// One residency's extents, columns, rows and slices, D8's reply the
    /// construct status carries: a named plane's still index runs over that
    /// plane's own axis, and the page learns each axis's extent from the
    /// construct reply, never by computing it. Unknown handle, no extents.
    pub(crate) fn extents(&self, handle: u32) -> Vec<u32> {
        self.residencies
            .iter()
            .find(|residency| residency.id == u64::from(handle))
            .map(|residency| residency.dims.to_vec())
            .unwrap_or_default()
    }

    /// One series' residency handle, the conformed contract's own
    /// resolution for the plane, window and probe messages, S2. An unknown
    /// series answers 0.
    pub(crate) fn residency_of_series(&self, series: u32) -> u32 {
        self.residencies
            .iter()
            .find(|residency| residency.series == series)
            .and_then(|residency| u32::try_from(residency.id).ok())
            .unwrap_or(0)
    }

    /// Retain one GPU cell's canvas for the recovery driver's surface
    /// re-attach, AC22 and review D3. wasm32 only, because web-sys is.
    #[cfg(target_arch = "wasm32")]
    fn retain_gpu_canvas(&mut self, viewport: u32, canvas: OffscreenCanvas) {
        if let Ok(index) = usize::try_from(viewport)
            && index < CAPACITY
            && let Some(slot) = self.gpu_canvases.get_mut(index)
        {
            *slot = Some(canvas);
        }
    }

    /// Each GPU cell's retained canvas as `(viewport, canvas)`, the
    /// recovery driver's re-attach list, AC22 and review D3. wasm32 only,
    /// because web-sys is.
    #[cfg(target_arch = "wasm32")]
    fn gpu_surfaces(&self) -> Vec<(u32, OffscreenCanvas)> {
        self.gpu_canvases
            .iter()
            .zip(self.cells.iter())
            .filter_map(|(canvas, cell)| {
                let cell = cell.as_ref()?;
                if cell.cpu.is_some() {
                    return None;
                }
                let canvas = canvas.as_ref()?;
                Some((cell.viewport, canvas.clone()))
            })
            .collect()
    }

    /// Resize one cell's surface. The tier C slot resizes its raster and
    /// re-presents the held plane at the new device extent without a
    /// re-reslice, AC24. A GPU cell reconfigures through the canvas table,
    /// wasm32 only, and records the new box.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::NoCell`] for an unbound viewport,
    /// [`VolumeRefusal::Raster`] for a box the raster refuses.
    pub(crate) fn resize_cell(
        &mut self,
        viewport: u32,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<(), VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        cell.css_width = css_width;
        cell.css_height = css_height;
        cell.dpr = dpr;
        match cell.cpu.as_mut() {
            Some(slot) => {
                slot.raster
                    .resize(css_width, css_height, dpr)
                    .map_err(VolumeRefusal::Raster)?;
            }
            // No tier C slot: the GPU surface reconfigures through the
            // canvas table, wasm32 only.
            None => return Ok(()),
        }
        // D2: the worker's step publishes nothing. The publication still
        // holds the attach extent, so a blit here would refuse
        // `Raster(Length)` and strand the resize; the seam's Blit step
        // presents the held plane after the rebuild and blits then.
        Ok(())
    }

    /// The seam's tier C publish step, D2: re-present the held plane into
    /// the slot's bytes at the raster's current extent and answer whether a
    /// plane was drawn. The resize's worker step resizes the raster and
    /// publishes nothing; this step runs after the publication rebuild, and
    /// the blit takes the bytes after it.
    pub(crate) fn present_held_plane(&mut self, viewport: u32) -> Result<bool, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        self.re_present(index)
    }

    /// Link one cell to a residency: the construct's own answer. The
    /// cell's window initialises from the residency's initial window and
    /// the previous volume's plane, facts and presentation go, so no stale
    /// plane of the old source survives the replace.
    fn link_cell(&mut self, viewport: u32, id: u64) {
        let Ok(index) = usize::try_from(viewport) else {
            return;
        };
        if index >= CAPACITY {
            return;
        }
        if self.cell_residency(viewport).is_some_and(|held| held != id) {
            self.retire_fusion_viewport(viewport);
        }
        let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        if cell.residency == id {
            return;
        }
        let initial = self
            .residencies
            .iter()
            .find(|residency| residency.id == id)
            .and_then(|residency| residency.initial_window);
        cell.residency = id;
        cell.window = initial;
        cell.request = None;
        cell.held = None;
        cell.facts = None;
        // D5's lead ruling after slice 4 review pass 1: a series replace
        // clears the old series' slab and its stamp mirror, so the old
        // blend is refused or recomputed on the new series and never
        // retags the old binding, the state table's "No stale slab is
        // drawn or adopted".
        cell.slab = None;
        cell.slab_stamp = None;
        if let Some(slot) = cell.cpu.as_mut() {
            slot.presentation = None;
            slot.presentation_stale = false;
        }
        cell.needs_chain = true;
        // D5's graph half: the replace drops the graph's held slab for the
        // cell, the old series' staged slab dying with its row, so a later
        // tick can never redraw the old series' slab. The canvas release
        // moves the surface back to the plane row first when the slab row
        // holds it, the machine's own plan, and registers nothing when the
        // cell has no slab row. A busy table releases nothing here: the
        // construct's own answer already replaced the residency, the next
        // slab interaction re-registering or restaging, so the release is
        // best effort and its refusal is discarded by name.
        #[cfg(target_arch = "wasm32")]
        {
            #[allow(
                unused_must_use,
                reason = "the construct has already replaced the residency, so a busy table's release refusal leaves the state the next slab interaction repairs, and the construct's own answer carries no second error channel"
            )]
            crate::canvas::volume_release_slab_row(viewport);
            cell.ray = None;
            cell.ray_appearance = ray_appearance::RayAppearance::default();
            let _ = crate::canvas::volume_release_ray_row(viewport);
        }
    }

    /// Request one plane: resolve, draw, and land the presented event. A
    /// refusal lands a refused event carrying the refusal code and the
    /// residency id, and the cell keeps its last drawn plane.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named.
    pub(crate) fn plane(
        &mut self,
        handle: u32,
        viewport: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
    ) -> Result<(), VolumeRefusal> {
        match self.plane_draw(handle, viewport, mode, index, horizontal, vertical) {
            Ok(()) => Ok(()),
            Err((refusal, residency)) => {
                self.push_refused(viewport, refusal.clone(), residency);
                Err(refusal)
            }
        }
    }

    /// The plane draw's prepare half, host-callable so the GPU rows'
    /// helper consumes the same answer the dispatch does, S1's lead ruling
    /// after slice 4 review pass 2. The residency and cell checks, the
    /// request, the resolved plane, the facts, the stamp, the modality
    /// pair, the chain a GPU cell builds, and the `needs_chain` read the
    /// draw order's `set_voi` acts on. Device loss refuses by name before
    /// any draw runs, AC22, the check reading the canvas table's device
    /// state, wasm32 only.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named: the residency, cell or request the draw
    /// needs being gone, a GPU cell's missing window or unbuildable chain,
    /// or the device being lost.
    fn prepare_plane_draw(
        &self,
        handle: u32,
        viewport: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
    ) -> Result<PlanePrep, VolumeRefusal> {
        let id = u64::from(handle);
        if handle == 0 {
            return Err(VolumeRefusal::UnknownResidency);
        }
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.id == id)
        else {
            return Err(VolumeRefusal::UnknownResidency);
        };
        let cell_index = self.cell_index(viewport)?;
        {
            let cell = self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .ok_or(VolumeRefusal::NoCell)?;
            if cell.residency != id {
                return Err(VolumeRefusal::WrongResidency);
            }
            #[cfg(target_arch = "wasm32")]
            if cell.cpu.is_none() && glue::device_lost() {
                return Err(VolumeRefusal::DeviceLost);
            }
        }
        let base = self
            .cells
            .get(cell_index)
            .and_then(Option::as_ref)
            .map(|cell| cell.base)
            .unwrap_or(PlaneName::Axial);
        let residency = self
            .residencies
            .get(position)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let request = mapped_request(residency, mode, index, horizontal, vertical)?;
        let (geometry, image, background) = {
            let volume = self
                .residencies
                .get(position)
                .map(|residency| &residency.volume)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            resolve_plane(volume, base, request)?
        };
        // Ruling S3's maximum is the read's own, D1 and S1's lead ruling
        // after slice 3b review pass 6: the facts record computes it from
        // the current state each time a reply is built, through
        // `shown_max_mm` and the one function, so the reply carries the
        // maximum before the first slab draw, it follows the still index,
        // and another cell's draw cannot leave it stale. No copy is
        // stored here.
        let window = self
            .cells
            .get(cell_index)
            .and_then(Option::as_ref)
            .and_then(|cell| cell.window);
        let facts = plane_facts(id, viewport, &geometry, &image, window.as_ref());
        let (needs_chain, css_width, css_height, dpr) = {
            let cell = self.cells.get(cell_index).and_then(Option::as_ref);
            let needs_chain = cell
                .map(|cell| cell.cpu.is_none() && cell.needs_chain)
                .unwrap_or(false);
            let (css_width, css_height, dpr) = cell
                .map(|cell| (cell.css_width, cell.css_height, cell.dpr))
                .unwrap_or((0.0, 0.0, 1.0));
            (needs_chain, css_width, css_height, dpr)
        };
        // The stamp is the request's own page fields and rides as the
        // identity `show_ortho` stores beside the texture, D1's pass 10
        // ruling: it lives in `CellPlane` beside the image it names, so a
        // re-show draws and reports the same plane.
        let camera = plane_camera(css_width, css_height, &image);
        let stamp = PlaneStamp::new(mode, index, horizontal, vertical);
        let cell_plane = CellPlane {
            geometry,
            image,
            background,
            stamp,
        };
        let modality = residency.modality.clone();
        let photometric = residency.photometric;
        // The chain builds for a GPU cell only, the same Window and chain
        // refusals the wasm32 glue raised, and always for one, the glue
        // having built it whatever the stale mark said, S1's lead ruling
        // after slice 4 review pass 2.
        let is_gpu = self
            .cells
            .get(cell_index)
            .and_then(Option::as_ref)
            .map(|cell| cell.cpu.is_none())
            .unwrap_or(false);
        let chain = if is_gpu {
            let window = window.as_ref().ok_or(VolumeRefusal::Window)?;
            Some(chain_of(&modality, photometric, window)?)
        } else {
            None
        };
        Ok(PlanePrep {
            request,
            cell_index,
            cell_plane,
            facts,
            modality,
            photometric,
            window,
            chain,
            needs_chain,
            camera,
            dpr,
        })
    }

    fn plane_draw(
        &mut self,
        handle: u32,
        viewport: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
    ) -> Result<(), (VolumeRefusal, u64)> {
        let id = u64::from(handle);
        // S1's lead ruling after slice 4 review pass 2: the draw's prepare
        // half is one host-compiled answer, and the GPU rows' helper
        // consumes the same answer, so the rows stop replaying the read.
        // An unknown residency names no volume, so its refusal carries the
        // zero id, the old arm's own payload.
        let prep =
            match self.prepare_plane_draw(handle, viewport, mode, index, horizontal, vertical) {
                Ok(prep) => prep,
                Err(VolumeRefusal::UnknownResidency) => {
                    return Err((VolumeRefusal::UnknownResidency, 0));
                }
                Err(refusal) => return Err((refusal, id)),
            };
        // D2's lead ruling after slice D review pass 7, pass 9's own: the
        // draw tick reports the plane the graph holds. The nonce marks this
        // draw attempt, so the record answers only the draw whose tick ran.
        self.draw_nonce = self.draw_nonce.wrapping_add(1);
        let draw = self.draw_nonce;
        let outcome = {
            let Some(cell) = self.cells.get_mut(prep.cell_index).and_then(Option::as_mut) else {
                return Err((VolumeRefusal::NoCell, id));
            };
            match cell.cpu.as_mut() {
                Some(slot) => {
                    let css_width = cell.css_width;
                    let css_height = cell.css_height;
                    let presented = present_cpu_slot(
                        slot,
                        css_width,
                        css_height,
                        prep.window.as_ref(),
                        &prep.modality,
                        prep.photometric,
                        &prep.cell_plane,
                    );
                    match presented {
                        Ok(()) => {
                            #[cfg(target_arch = "wasm32")]
                            glue::blit(viewport, &slot.bytes).map_err(|r| (r, id))?;
                            // The tier C slot presented its plane; the
                            // tick rule is the GPU arm's, S1's ruling.
                            Ok(true)
                        }
                        Err(error) => Err(error),
                    }
                }
                None => {
                    #[cfg(target_arch = "wasm32")]
                    {
                        glue::show_plane(
                            viewport,
                            &prep.cell_plane.image,
                            prep.cell_plane.background,
                            prep.chain,
                            prep.needs_chain,
                            prep.camera,
                            prep.dpr,
                            draw,
                            prep.cell_plane.stamp,
                        )
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let _ = (
                            &prep.modality,
                            prep.photometric,
                            &prep.cell_plane,
                            prep.needs_chain,
                        );
                        let _ = (draw, prep.cell_plane.stamp);
                        unreachable!(
                            "a cell without a tier C slot is bound only by the wasm32 glue"
                        )
                    }
                }
            }
        };
        match outcome {
            Ok(drew) => self.commit_plane_drawn(
                viewport,
                id,
                prep.cell_index,
                prep.request,
                prep.cell_plane,
                prep.facts,
                drew,
                draw,
            ),
            Err(refusal) => Err((refusal, id)),
        }
    }

    /// The plane draw's success arm, the cell state the draw commits and
    /// the presented event it lands. Lifted host-callable, as
    /// `commit_reshow_slab_stamp` was, so the amendment 2 rows drive the
    /// real commit the wasm32 glue's draw lands, D4's lead ruling after
    /// slice 4 review pass 1, rather than building the state by hand: a
    /// mutation that clears the preserved stamp here, or drops the clone
    /// term the read prices, goes red on the rows that drive this commit.
    /// The facts record is the draw's own `PlaneFacts`, encoded when a
    /// reply reads it, the record the reply's read computes the maximum
    /// into. The eight arguments are the draw's own decision inputs, the
    /// request, the plane and the facts beside the frame's identity and
    /// its nonce, so the commit rebuilds the success arm's state from
    /// what the draw resolved, never a second source.
    #[allow(
        clippy::too_many_arguments,
        reason = "the success arm's own state and its event's inputs ride together, the draw's eight decision inputs, and splitting them into a struct would move the arm's one call site onto a type with one user"
    )]
    fn commit_plane_drawn(
        &mut self,
        viewport: u32,
        id: u64,
        cell_index: usize,
        request: PlaneRequest,
        cell_plane: CellPlane,
        facts: PlaneFacts,
        drew: bool,
        draw: u64,
    ) -> Result<(), (VolumeRefusal, u64)> {
        let stamp = cell_plane.stamp;
        {
            let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
                return Err((VolumeRefusal::NoCell, id));
            };
            cell.request = Some(request);
            if let PlaneRequest::Named(name, _) = request {
                cell.base = name;
            }
            cell.held = Some(cell_plane);
            cell.facts = Some(facts);
            // A plane request moves the cell back to its plane row,
            // F-253's mode switching: the held slab's worker state
            // clears, while the staged stamp's dimensions stay, the
            // same lifetime as the graph's `slot.slab` binding, which
            // the surface handover does not drop, ruling D5, so a
            // slab over this plane still charges the clone. The
            // surface handover itself is slice 4's `move_surface`.
            cell.slab = None;
            #[cfg(target_arch = "wasm32")]
            if cell.ray.take().is_some() {
                let _ = crate::canvas::volume_release_ray_row(viewport);
            }
            if cell.cpu.is_none() {
                cell.needs_chain = false;
            }
        }
        // The presented event follows a drawn frame, S1's pass 8
        // ruling: every drawn frame lands one, and a draw whose
        // record does not answer reports itself as unmatched, the
        // no-plane stamp, so a forgotten record is reported and the
        // page's readout re-ask runs on it, not silent. The tier C
        // arm answers true on its own successful present, and its
        // event names the plane the slot presented, D2. The GPU
        // arm's event names the plane the graph holds, D2's lead
        // ruling after slice D review pass 9: the tick's record is
        // the identity `show_ortho` stored beside the texture, read
        // back through `held_plane`, so a skipped `show_ortho`
        // reports the plane the graph still holds, never the
        // request, and the row waiting for the committed angle's
        // report never sees it. The caller passes the decision's
        // inputs, never a report it could filter, S1's pass 10
        // ruling, and the push is `report_drawn`'s alone.
        if drew {
            let frame = if self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .map(|cell| cell.cpu.is_some())
                .unwrap_or(false)
            {
                DrawnFrame::Slot(stamp)
            } else {
                DrawnFrame::Gpu(take_graph_drawn(draw))
            };
            self.report_drawn(viewport, id, Some(cell_index), frame);
        }
        Ok(())
    }

    /// The blend change's commit, the arm the blend path runs once the
    /// glue answered, host-callable so the S4 row drives the real commit:
    /// the held blend takes the wire value, and a tick that drew lands
    /// its presented event through the one push decision every drawn
    /// frame shares, S4's lead ruling after slice 4 review pass 1. A tick
    /// that drew nothing lands nothing, the change having redrawn no
    /// frame.
    fn commit_slab_blend(
        &mut self,
        viewport: u32,
        id: u64,
        cell_index: usize,
        blend: u32,
        drew: bool,
        report: GpuFrame,
    ) -> Result<(), (VolumeRefusal, u64, Option<f64>)> {
        let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
            return Err((VolumeRefusal::NoCell, id, None));
        };
        if let Some(held) = cell.slab.as_mut() {
            held.blend = blend;
        }
        if drew {
            self.report_redraw(viewport, id, DrawnFrame::Gpu(report));
        }
        Ok(())
    }

    /// The window change's stale mark, the worker half the wasm32 window
    /// path runs when the machine's `marks_plane_chain_stale` answered
    /// true, D1's lead ruling after slice 4 review pass 1: while the slab
    /// row holds the surface the window change reached the slab row only,
    /// the plane row's chain is still the old window's, and the mark makes
    /// the next plane draw apply the new chain before its show. A tier C
    /// slot applies its own presentation, so its cell takes no mark.
    /// Host-callable so the D1 GPU row drives the real mark the window
    /// path runs.
    pub(crate) fn mark_plane_chain_stale(&mut self, viewport: u32) {
        let Ok(index) = usize::try_from(viewport) else {
            return;
        };
        let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        if cell.cpu.is_none() {
            cell.needs_chain = true;
        }
    }

    /// Set one cell's window without a re-reslice, the `window` message's
    /// worker side. On tier C the slot's presentation is rebuilt and the
    /// held plane re-presented; on tiers A and B the uniform updates
    /// through `set_voi` and redraws on the next tick, the call never
    /// changing the rescale pair, `graph.rs:2825-2834`.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named.
    pub(crate) fn window(
        &mut self,
        handle: u32,
        viewport: u32,
        centre: f64,
        width: f64,
        invert: u32,
        function: u32,
    ) -> Result<(), VolumeRefusal> {
        match self.window_draw(handle, viewport, centre, width, invert, function) {
            Ok(()) => Ok(()),
            Err((refusal, residency)) => {
                self.push_refused(viewport, refusal.clone(), residency);
                Err(refusal)
            }
        }
    }

    fn window_draw(
        &mut self,
        handle: u32,
        viewport: u32,
        centre: f64,
        width: f64,
        invert: u32,
        function: u32,
    ) -> Result<(), (VolumeRefusal, u64)> {
        let id = u64::from(handle);
        if handle == 0 {
            return Err((VolumeRefusal::UnknownResidency, 0));
        }
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.id == id)
        else {
            return Err((VolumeRefusal::UnknownResidency, 0));
        };
        let cell_index = self.cell_index(viewport).map_err(|refusal| (refusal, id))?;
        {
            let cell = self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .ok_or((VolumeRefusal::NoCell, id))?;
            if cell.residency != id {
                return Err((VolumeRefusal::WrongResidency, id));
            }
        }
        let window = parse_window(centre, width, invert, function).map_err(|r| (r, id))?;
        let residency = self
            .residencies
            .get(position)
            .ok_or((VolumeRefusal::UnknownResidency, id))?;
        // The window is validated against the VOI domain before the cell's
        // window moves, so a refused window keeps the last one beside the
        // last plane, the refusal rule the presentation layer states.
        chain_of(&residency.modality, residency.photometric, &window)
            .map_err(|refusal| (refusal, id))?;
        let modality = residency.modality.clone();
        let photometric = residency.photometric;
        // The window moves now, because the tier C re-present rebuilds the
        // slot's presentation from it, and a refused present restores the
        // previous one, review N4: a refused window never sits beside the
        // old drawn bytes.
        let previous = {
            let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
                return Err((VolumeRefusal::NoCell, id));
            };
            let previous = cell.window;
            cell.window = Some(window);
            if let Some(slot) = cell.cpu.as_mut() {
                slot.presentation_stale = true;
            }
            (previous, cell.cpu.is_some())
        };
        let (previous, cpu) = previous;
        if cpu {
            // The tier C slot re-presents its held plane with the new
            // presentation, no re-reslice. A cell with no plane yet only
            // stores the window, so nothing is presented and no presented
            // event lands.
            let drew = match self.re_present(cell_index) {
                Ok(drew) => drew,
                Err(refusal) => {
                    self.restore_cell_window(cell_index, previous);
                    return Err((refusal, id));
                }
            };
            if drew {
                // The slot re-presented the held plane, and the event names
                // the plane the cell's canvas last presented, D2's lead
                // ruling after slice D review pass 7. Tier C never draws a
                // slab, so the payload thickness is 0.0, F-253's rule.
                let drawn = self.cell_drawn(viewport);
                self.push_presented(viewport, id, drawn, None);
            }
        } else {
            #[cfg(target_arch = "wasm32")]
            match glue::set_window(viewport, &modality, photometric, &window) {
                Ok((drew, report, state)) => {
                    // The uniform updated and the tick ran. The presented
                    // event follows a tick that drew this viewport's frame,
                    // S1's ruling, and the event names the plane the graph
                    // holds, the identity its own tick read inside the
                    // closure, D1's lead ruling after slice D review pass
                    // 10, routed through the one push decision every drawn
                    // frame shares, S1's pass 10 ruling.
                    if drew && state.holds() != crate::surface_state::SurfaceRow::Ray {
                        self.report_drawn(viewport, id, Some(cell_index), DrawnFrame::Gpu(report));
                    }
                    // D1's lead ruling after slice 4 review pass 1: while
                    // the slab row holds the surface the change reached the
                    // slab row only, so the machine's stale mark puts the
                    // plane row's chain behind and the next plane draw
                    // applies the new window before its show. A plane
                    // cell's change reached the plane row itself, and the
                    // machine answers false.
                    if state.marks_plane_chain_stale() {
                        self.mark_plane_chain_stale(viewport);
                    }
                }
                Err(refusal) => {
                    self.restore_cell_window(cell_index, previous);
                    return Err((refusal, id));
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (&modality, photometric, &window);
            }
        }
        Ok(())
    }

    /// The `slab` message's worker side, F-253 slice 3a: admit the request
    /// through the pure admission, compute the sample grid in the worker's
    /// linear memory, and hold the cell's slab state. The GPU upload and
    /// draw are slice 4's seam. A thickness of 0 or negative zero refuses
    /// `slab-thickness` as AC14 says, D1's ruling after slice 3a review
    /// pass 1: Q1's thickness-0 rule is the page's, which sends `plane`
    /// at 0 and never `slab`.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named, with the residency id and the refused
    /// request's own maximum, S1's lead ruling after slice 3b review pass
    /// 7: the caller records it beside the refusal code, so the maximum's
    /// lifetime is the refusal record's own. `None` for a refusal whose
    /// frame did not resolve.
    // The message's own eight fields plus the worker, the plane draw's
    // shape with the thickness and the blend added.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn slab(
        &mut self,
        handle: u32,
        viewport: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
        thickness_mm: f64,
        blend: u32,
    ) -> Result<(), (VolumeRefusal, u64, Option<f64>)> {
        match self.slab_draw(
            handle,
            viewport,
            mode,
            index,
            horizontal,
            vertical,
            thickness_mm,
            blend,
        ) {
            Ok(()) => Ok(()),
            Err((refusal, residency, slab_max)) => {
                self.push_refused(viewport, refusal.clone(), residency);
                Err((refusal, residency, slab_max))
            }
        }
    }

    // The message's own eight fields plus the worker, the plane draw's
    // shape with the thickness and the blend added.
    #[allow(clippy::too_many_arguments)]
    fn slab_draw(
        &mut self,
        handle: u32,
        viewport: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
        thickness_mm: f64,
        blend: u32,
    ) -> Result<(), (VolumeRefusal, u64, Option<f64>)> {
        let id = u64::from(handle);
        if handle == 0 {
            return Err((VolumeRefusal::UnknownResidency, 0, None));
        }
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.id == id)
        else {
            return Err((VolumeRefusal::UnknownResidency, 0, None));
        };
        let cell_index = self
            .cell_index(viewport)
            .map_err(|refusal| (refusal, id, None))?;
        let base = {
            let cell = self.cells.get(cell_index).and_then(Option::as_ref).ok_or((
                VolumeRefusal::NoCell,
                id,
                None,
            ))?;
            if cell.residency != id {
                return Err((VolumeRefusal::WrongResidency, id, None));
            }
            // AC11 and Q2: a tier C cell holds no device image, so every
            // blend at a thickness above 0 refuses by name and the cell
            // keeps its plane. The cell check runs first, the admission
            // order's own first step, so a tier C cell at thickness 0
            // answers tier-c-unavailable too. AC14 as ruled, D1: below
            // here a thickness of 0 or negative zero refuses
            // slab-thickness in the admission, it never draws the plane.
            if cell.cpu.is_some() {
                return Err((VolumeRefusal::TierCUnavailable, id, None));
            }
            cell.base
        };
        // AC16's blend change on the held slab: the same request with
        // another blend updates the blend and never re-runs the grid or
        // the admission. The request fields compare by bits, not by
        // margin: a different wire value is a different request, and two
        // identical wire values resolve to the same frame, so a re-request
        // that would resolve differently never takes this path.
        let blend_change = {
            let cell = self.cells.get(cell_index).and_then(Option::as_ref);
            match cell.and_then(|cell| cell.slab.as_ref()) {
                Some(held)
                    if blend <= 3
                        && held.mode == mode
                        && held.index.to_bits() == index.to_bits()
                        && held.horizontal.to_bits() == horizontal.to_bits()
                        && held.vertical.to_bits() == vertical.to_bits()
                        && held.thickness_mm.to_bits() == thickness_mm.to_bits() =>
                {
                    Some(blend != held.blend)
                }
                _ => None,
            }
        };
        if blend_change == Some(true) {
            // AC16's blend change on the held slab: `set_slab_blend` and
            // one tick, no re-stage and no host recompute. The graph
            // accepts before the mirror moves, so a refusal leaves the
            // drawn blend standing. The GPU call is the wasm32 glue's,
            // and its answer is whether the tick drew and the identity
            // the graph holds, S4's lead ruling after slice 4 review
            // pass 1.
            let (drew, report) = {
                #[cfg(target_arch = "wasm32")]
                {
                    glue::set_slab_blend_gpu(viewport, blend)
                        .map_err(|refusal| (refusal, id, None))?
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = viewport;
                    (
                        false,
                        GpuFrame {
                            stamp: None,
                            slab_thickness: None,
                        },
                    )
                }
            };
            self.commit_slab_blend(viewport, id, cell_index, blend, drew, report)?;
        }
        if blend_change.is_some() {
            return Ok(());
        }
        let (request, own_stamp, held_thickness) = {
            let cell = self.cells.get(cell_index).and_then(Option::as_ref).ok_or((
                VolumeRefusal::NoCell,
                id,
                None,
            ))?;
            let residency = self.residencies.get(position).ok_or((
                VolumeRefusal::UnknownResidency,
                id,
                None,
            ))?;
            let request = mapped_request(residency, mode, index, horizontal, vertical)
                .map_err(|r| (r, id, None))?;
            // The clone of the requesting cell's own held slab that
            // `commit_slab` takes, rulings D5 and S1: the graph's stamp,
            // which the plane path's move back to the plane row does not
            // clear. The worker's retained image is not part of the clone:
            // `held` covers every held slab, the requesting cell's
            // included, so the old image is charged there and the new
            // image replaces it rather than living beside a copy. The
            // term is the stamp alone for a cell that still holds its
            // slab and for one the plane path moved back to its plane
            // row alike.
            let own_stamp = match cell.slab_stamp {
                Some(stamp) => slab_stamp_bytes(stamp.width, stamp.height, stamp.sample_count),
                None => 0,
            };
            // The clamp's input, D1's lead ruling after slice 3b review
            // pass 5: the thickness the cell holds, but only when the
            // requested frame bitwise equals the held one, because only
            // then does an equal request short-circuit and admit, the
            // blend-change return's own comparison. At any other frame
            // the input is 0.0 and a refusal names the requested frame's
            // own maximum, unclamped, as slice 3a's refusal record does.
            let held_thickness = match cell.slab.as_ref() {
                Some(held)
                    if held.mode == mode
                        && held.index.to_bits() == index.to_bits()
                        && held.horizontal.to_bits() == horizontal.to_bits()
                        && held.vertical.to_bits() == vertical.to_bits() =>
                {
                    held.thickness_mm
                }
                _ => 0.0,
            };
            (request, own_stamp, held_thickness)
        };
        let admission = {
            let residency = self.residencies.get(position).ok_or((
                VolumeRefusal::UnknownResidency,
                id,
                None,
            ))?;
            // `held` is the sum of [`cell_held_bytes`] over every cell,
            // S2's lead ruling after slice 3b review pass 7: one source,
            // computed from the cells, the read's own sum, so another
            // cell's draw is visible the moment it lands and slice 4's
            // glue has no held sum to keep in step.
            let held = self.cells.iter().flatten().map(cell_held_bytes).sum();
            admit_slab(
                &residency.volume,
                request,
                base,
                thickness_mm,
                blend,
                self.slab_max_tex_3d,
                held,
                own_stamp,
                self.slab_host_budget,
                SLAB_SAMPLE_HOST_BYTES,
                held_thickness,
            )
        };
        let admission = match admission {
            Ok(admitted) => admitted,
            Err(refused) => {
                // The refusal reply carries the requested frame's maximum
                // in its own field, the value the refusal record names,
                // ruling S3 and AC21, and the value is never written into
                // the cell, D1 and S1's lead ruling after slice 3b review
                // pass 6: the cell's reads compute from the current state,
                // which a refusal leaves standing, so nothing lands here.
                // The value rides the error out, S1's lead ruling after
                // slice 3b review pass 7, and the caller records it beside
                // the refusal code, so the two records share one lifetime.
                return Err((refused.refusal, id, refused.max_thickness_mm));
            }
        };
        // The admission passed every ceiling, so the grid is computed now,
        // the one `slab_samples` call an admitted request makes.
        let image = {
            let residency = self.residencies.get(position).ok_or((
                VolumeRefusal::UnknownResidency,
                id,
                None,
            ))?;
            residency
                .volume
                .slab_samples(admission.plane, thickness_mm)
                .map_err(|error| (VolumeRefusal::Volume(error), id, None))?
        };
        self.slab_sample_calls = self.slab_sample_calls.saturating_add(1);
        let absent = slab_absent_columns(&image);
        let sample_count = image.sample_count;
        // The GPU draw arm, slice 4's seam filled: the row registration,
        // the surface move to the slab row, `set_voi` with the cell's
        // chain, the fitted camera, `show_slab` and one tick, the plan's
        // order, before the state commits, so a refusal at any of them
        // keeps the last drawn slab, the state table's rule, and a refusal
        // after the surface move moves the surface back, the ownership
        // rule. The draw tick reports the identity the graph holds, the
        // plane path's shape, under this draw attempt's nonce.
        self.draw_nonce = self.draw_nonce.wrapping_add(1);
        let draw = self.draw_nonce;
        let stamp = PlaneStamp::new(mode, index, horizontal, vertical);
        let outcome = {
            let Some(cell) = self.cells.get(cell_index).and_then(Option::as_ref) else {
                return Err((VolumeRefusal::NoCell, id, None));
            };
            let css_width = cell.css_width;
            let css_height = cell.css_height;
            let dpr = cell.dpr;
            let residency = self.residencies.get(position).ok_or((
                VolumeRefusal::UnknownResidency,
                id,
                None,
            ))?;
            let modality = residency.modality.clone();
            let photometric = residency.photometric;
            #[cfg(target_arch = "wasm32")]
            {
                let window = cell
                    .window
                    .as_ref()
                    .ok_or((VolumeRefusal::Window, id, None))?;
                let chain = chain_of(&modality, photometric, window)
                    .map_err(|refusal| (refusal, id, None))?;
                let camera = fitted_camera(
                    css_width,
                    css_height,
                    admission.plane.width,
                    admission.plane.height,
                    admission.plane.column_mm,
                    admission.plane.row_mm,
                );
                glue::show_slab(viewport, &image, blend, &chain, camera, dpr, draw, stamp)
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                // The host rows drive the state the draw's success arm
                // leaves, the GPU half being the wasm32 glue's, so no
                // presented event and no tick record exist here.
                let _ = (
                    modality,
                    photometric,
                    css_width,
                    css_height,
                    dpr,
                    draw,
                    stamp,
                );
                Ok(false)
            }
        };
        let drew = match outcome {
            Ok(drew) => drew,
            Err(refusal) => return Err((refusal, id, None)),
        };
        {
            let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
                return Err((VolumeRefusal::NoCell, id, None));
            };
            let letters = edge_letters(admission.row_patient, admission.column_patient);
            cell.slab = Some(CellSlab {
                plane: admission.plane,
                centre: admission.centre,
                image,
                blend,
                thickness_mm,
                mode,
                index,
                horizontal,
                vertical,
                row_patient: admission.row_patient,
                column_patient: admission.column_patient,
            });
            #[cfg(target_arch = "wasm32")]
            if cell.ray.take().is_some() {
                let _ = crate::canvas::volume_release_ray_row(viewport);
            }
            // The staged stamp's dimensions, what the next admission's
            // clone term reads and what the graph's `slot.slab` now holds,
            // ruling D5.
            cell.slab_stamp = Some(CellSlabStamp {
                width: admission.plane.width,
                height: admission.plane.height,
                sample_count,
            });
            // In slab mode the cell's facts record names the slab's grid
            // and its absent column count, so the page's layout path reads
            // one shape, and the applied window is the cell's own, the
            // window the slab draws under. The record's trailing maximum
            // is the read's own, computed when a reply is built, D1 and
            // S1's lead ruling after slice 3b review pass 6, never stored.
            cell.facts = Some(PlaneFacts {
                residency: id,
                viewport,
                width: admission.plane.width,
                height: admission.plane.height,
                column_mm: admission.plane.column_mm,
                row_mm: admission.plane.row_mm,
                absent,
                letters,
                window: cell
                    .window
                    .map(|applied| (applied.centre, applied.width, applied.function)),
            });
        }
        // The presented event follows a drawn frame, the plane path's rule:
        // the GPU arm's event names the identity the graph holds, read
        // through the tick's record, and the host arm drew nothing.
        if drew {
            let frame = DrawnFrame::Gpu(take_graph_drawn(draw));
            self.report_drawn(viewport, id, Some(cell_index), frame);
        }
        Ok(())
    }

    /// One cell's held slab's facts record, the `slabFacts` reply's fixed
    /// 96 bytes, F-253 slice 3a. Empty when the viewport names no cell or
    /// the cell holds no slab. The record's trailing maximum is computed
    /// at read from the current state, D1 and S1's lead ruling after
    /// slice 3b review pass 6: after a refusal at another frame the read
    /// still names the held frame's clamped maximum, and after another
    /// cell's draw it reflects that draw.
    pub(crate) fn slab_facts(&self, viewport: u32, drawn_index: Option<f64>) -> Option<Vec<u8>> {
        let index = usize::try_from(viewport).ok()?;
        let cell = self.cells.get(index).and_then(Option::as_ref)?;
        let held = cell.slab.as_ref()?;
        let letters = edge_letters(held.row_patient, held.column_patient);
        let max_thickness_mm = self.shown_max_mm(cell);
        Some(SlabFacts {
            facts: PlaneFacts {
                residency: cell.residency,
                viewport,
                width: held.plane.width,
                height: held.plane.height,
                column_mm: held.plane.column_mm,
                row_mm: held.plane.row_mm,
                absent: slab_absent_columns(&held.image),
                letters,
                window: cell
                    .window
                    .map(|applied| (applied.centre, applied.width, applied.function)),
            },
            sample_count: held.image.sample_count,
            step_mm: held.image.step_mm,
            thickness_mm: held.thickness_mm,
            blend: held.blend,
            // S3's lead ruling after slice 4 review pass 1: the drawn still
            // index is the graph's held stamp's own, the identity the draw
            // staged beside the textures, never the request a skipped
            // stage or a refused re-show left unanswered. The caller reads
            // it from the canvas table's slab row, the wasm32 export's
            // seam. When the graph names no stamp, the recovery window
            // between a device loss and the re-show, the record names the
            // request's index, the frame the controls name and nothing is
            // drawn to disagree with.
            index: drawn_index.unwrap_or(held.index),
        })
        .map(|facts| facts.encode(max_thickness_mm))
    }

    /// Put one cell's window back after a refused present or tick, review
    /// N4, and mark the tier C slot's presentation stale so its next
    /// present rebuilds from the restored window.
    fn restore_cell_window(&mut self, cell_index: usize, previous: Option<CellWindow>) {
        if let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) {
            cell.window = previous;
            if let Some(slot) = cell.cpu.as_mut() {
                slot.presentation_stale = true;
            }
        }
    }

    /// Re-present one cell's held plane into its tier C slot, the path a
    /// window change and a resize share. No re-reslice: the held image is
    /// drawn as it stands. Returns whether a plane was presented, so the
    /// caller lands the presented event only on a real draw.
    fn re_present(&mut self, cell_index: usize) -> Result<bool, VolumeRefusal> {
        let (modality, photometric) = {
            let residency_id = self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .map(|cell| cell.residency)
                .ok_or(VolumeRefusal::NoCell)?;
            let residency = self
                .residencies
                .iter()
                .find(|residency| residency.id == residency_id)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            (residency.modality.clone(), residency.photometric)
        };
        let drew = {
            let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
                return Err(VolumeRefusal::NoCell);
            };
            let css_width = cell.css_width;
            let css_height = cell.css_height;
            #[cfg(target_arch = "wasm32")]
            let viewport = cell.viewport;
            let Cell {
                cpu, held, window, ..
            } = cell;
            match (cpu.as_mut(), held.as_ref()) {
                (Some(slot), Some(plane)) => {
                    present_cpu_slot(
                        slot,
                        css_width,
                        css_height,
                        window.as_ref(),
                        &modality,
                        photometric,
                        plane,
                    )?;
                    #[cfg(target_arch = "wasm32")]
                    glue::blit(viewport, &slot.bytes)?;
                    true
                }
                // No held plane yet: the window is stored and the next
                // plane draws with it.
                _ => false,
            }
        };
        Ok(drew)
    }

    /// Probe one pixel of the cell's held plane: the modality value, the
    /// series' `ModalityTransform` applied once, and the patient point
    /// from the plane equation, AC8. The record is copied out, never a JS
    /// object graph. A probe refusal answers in the probe's own 32-byte
    /// refusal record, the code, the name and the residency id the request
    /// named, and lands no ring event: the pointer's batched moves would
    /// flood the ring the plan caps at 256 events.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named.
    pub(crate) fn probe(
        &self,
        handle: u32,
        viewport: u32,
        column: u32,
        row: u32,
    ) -> Result<Vec<u8>, VolumeRefusal> {
        let id = u64::from(handle);
        let residency = self
            .residencies
            .iter()
            .find(|residency| residency.id == id)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::NoCell)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.residency != id {
            return Err(VolumeRefusal::WrongResidency);
        }
        // Q5's ruling: on a slab cell at a thickness above 0 the probe
        // refuses by name, as F-203 refuses per-frame tools on an MPR
        // cell. The refusal lands no value and adds no mark.
        if cell.slab.is_some() {
            return Err(VolumeRefusal::SlabProbe);
        }
        let held = cell.held.as_ref().ok_or(VolumeRefusal::NoSample)?;
        if column >= held.image.width || row >= held.image.height {
            return Err(VolumeRefusal::NoSample);
        }
        let width = usize::try_from(held.image.width).unwrap_or(0);
        let offset = usize::try_from(row)
            .unwrap_or(0)
            .saturating_mul(width)
            .saturating_add(usize::try_from(column).unwrap_or(0));
        let sample = match held.image.samples.get(offset) {
            Some(PlaneSample::Present(value)) => *value,
            Some(PlaneSample::Absent) | None => return Err(VolumeRefusal::NoSample),
        };
        let patient = held.geometry.pixel_world(column, row);
        let record = ProbeRecord {
            residency: id,
            value: residency.modality.apply(ocelli_core::Stored(sample)).0,
            patient: [patient.x, patient.y, patient.z],
        };
        Ok(record.encode())
    }

    /// The cursor's one worker method, both cursor exports' body. The
    /// source names the patient point and the source UID, `None` linking
    /// nothing, PS3.3 C.7.4.1.1.1, and each target viewport answers one
    /// fixed record, in the plan's per-target order: the
    /// frame-of-reference check, `locate` on the target's held geometry,
    /// the follow, then the draw against the plane the answer names. The
    /// cursor rules are slice A's own, called and never restated, and no
    /// record carries a pixel. The call lands no ring event, because a
    /// pointer's batched moves would flood it.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::UnknownResidency`] when the source handle or a
    /// target's residency is not resident, [`VolumeRefusal::NoCell`] when
    /// a viewport names no cell, [`VolumeRefusal::WrongResidency`] when
    /// the source cell holds another residency, and
    /// [`VolumeRefusal::NoSample`] when the source cell holds no plane or
    /// slab, or the pixel is off the geometry the cell holds.
    fn cursor(&self, source: CursorSource, targets: &[u32]) -> Result<Vec<u8>, VolumeRefusal> {
        let (point, frame) = match source {
            CursorSource::Cell {
                handle,
                viewport,
                column,
                row,
            } => {
                let id = u64::from(handle);
                if handle == 0 {
                    return Err(VolumeRefusal::UnknownResidency);
                }
                let residency = self
                    .residencies
                    .iter()
                    .find(|residency| residency.id == id)
                    .ok_or(VolumeRefusal::UnknownResidency)?;
                let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::NoCell)?;
                let cell = self
                    .cells
                    .get(index)
                    .and_then(Option::as_ref)
                    .ok_or(VolumeRefusal::NoCell)?;
                if cell.residency != id {
                    return Err(VolumeRefusal::WrongResidency);
                }
                // D1's lead ruling after the sprint merge review: on a
                // slab cell the source point is the slab's centre plane's,
                // not the plane a draw before the slab left in `held`.
                let hold = cursor_hold(cell).ok_or(VolumeRefusal::NoSample)?;
                if column >= hold.width || row >= hold.height {
                    return Err(VolumeRefusal::NoSample);
                }
                let uid = residency.frame_of_reference.clone();
                (hold.geometry.pixel_world(column, row), Some(uid))
            }
            CursorSource::Point { point, frame } => (point, frame),
        };
        let mut out = Vec::with_capacity(CURSOR_HEADER_BYTES + targets.len() * CURSOR_TARGET_BYTES);
        out.extend_from_slice(&point.x.to_le_bytes());
        out.extend_from_slice(&point.y.to_le_bytes());
        out.extend_from_slice(&point.z.to_le_bytes());
        let frame_text = frame.as_ref().map_or("", |uid| uid.0.as_str());
        let frame_bytes = frame_text.as_bytes();
        let carried = frame_bytes.len().min(CURSOR_FRAME_BYTES);
        out.extend_from_slice(frame_bytes.get(..carried).unwrap_or(&[]));
        out.resize(CURSOR_HEADER_BYTES, 0);
        for target in targets {
            let record = self.cursor_target(*target, point, frame.as_ref())?;
            out.extend_from_slice(&record.encode());
        }
        Ok(out)
    }

    /// One target viewport's cursor answer. The frame-of-reference check
    /// runs first and names no move, then `locate` on the geometry the
    /// cell holds, the slab's centre plane on a slab cell, D1's lead
    /// ruling after the sprint merge review, then the follow: a named or
    /// acquired cell holds through `named_hold` at its held spatial index
    /// and follows, an oblique cell answers `oblique-fixed-centre`
    /// because `oblique_plane` is centred on the volume whatever the
    /// request. The draw distance is the hold's own signed offset of the
    /// point, at the moved index after a move and at the held index
    /// otherwise, so the dead zone and the threshold read one quantity.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal::NoCell`] when the viewport names no cell and
    /// [`VolumeRefusal::UnknownResidency`] when the cell's residency is
    /// not resident.
    fn cursor_target(
        &self,
        viewport: u32,
        point: Pt<World>,
        frame: Option<&FrameOfReferenceUid>,
    ) -> Result<CursorTargetRecord, VolumeRefusal> {
        let index = usize::try_from(viewport).map_err(|_| VolumeRefusal::NoCell)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let residency = self
            .residencies
            .iter()
            .find(|residency| residency.id == cell.residency)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let read = cursor_hold(cell);
        let stamp = read.as_ref().map(|read| read.stamp);
        if !same_frame_of_reference(frame, Some(&residency.frame_of_reference)) {
            return Ok(CursorTargetRecord::refused(
                cell.residency,
                stamp,
                CursorStatus::FrameOfReference,
            ));
        }
        let Some(read) = read else {
            return Ok(CursorTargetRecord::refused(
                cell.residency,
                None,
                CursorStatus::Degenerate,
            ));
        };
        let Some(location) = read.geometry.locate(point) else {
            return Ok(CursorTargetRecord::refused(
                cell.residency,
                Some(read.stamp),
                CursorStatus::Degenerate,
            ));
        };
        let page = [
            page_from_index(location.column),
            page_from_index(location.row),
        ];
        let outside = !page_inside(page[0], page[1], read.width, read.height);
        // The stamp's mode and index go through the one parse the plane
        // message itself went through, so the cursor names the plane the
        // page drew and no second mode table or index domain can drift
        // from `parse_request`'s. A stamp outside that domain names a
        // defect the cursor answers with a degenerate target.
        let request = match parse_request(
            read.stamp.mode(),
            read.stamp.index(),
            f64::from(read.stamp.horizontal()),
            f64::from(read.stamp.vertical()),
        ) {
            Ok(request) => request,
            Err(_) => {
                return Ok(CursorTargetRecord::refused(
                    cell.residency,
                    Some(read.stamp),
                    CursorStatus::Degenerate,
                ));
            }
        };
        let (name, spatial) = match request {
            PlaneRequest::Oblique { .. } => {
                return Ok(CursorTargetRecord {
                    residency: cell.residency,
                    stamp: Some(read.stamp),
                    status: CursorStatus::ObliqueFixedCentre,
                    moved_index: 0.0,
                    distance_mm: location.distance_mm,
                    page,
                    threshold: !within_display_threshold(location.distance_mm),
                    outside,
                });
            }
            PlaneRequest::Named(name, spatial) => (name, spatial),
        };
        let Some(spatial) = cursor_held_index(residency, name, spatial) else {
            return Ok(CursorTargetRecord::refused(
                cell.residency,
                Some(read.stamp),
                CursorStatus::Degenerate,
            ));
        };
        let (hold, extent) = match named_hold(&residency.volume, name, spatial) {
            Ok(hold) => hold,
            Err(_) => {
                return Ok(CursorTargetRecord::refused(
                    cell.residency,
                    Some(read.stamp),
                    CursorStatus::Degenerate,
                ));
            }
        };
        let (status, moved_index, index) = match hold.follow(point, extent) {
            Err(FollowRefusal::Unavailable) => {
                return Ok(CursorTargetRecord::refused(
                    cell.residency,
                    Some(read.stamp),
                    CursorStatus::Degenerate,
                ));
            }
            Err(FollowRefusal::Edge) => (CursorStatus::Edge, 0.0, hold.index),
            Ok(Follow::Kept) => (CursorStatus::Kept, 0.0, hold.index),
            Ok(Follow::Moved(k)) => {
                // The moved index in the page's terms: the named planes'
                // page index is the spatial index, the acquired plane's
                // page index is a stack position, D6's mapping read
                // backwards.
                let page_index = match name {
                    PlaneName::Acquired => stack_position_of_slice(&residency.stack_slice, k),
                    _ => Some(k),
                };
                match page_index {
                    Some(page_index) => (CursorStatus::Moved, f64::from(page_index), f64::from(k)),
                    None => {
                        return Ok(CursorTargetRecord::refused(
                            cell.residency,
                            Some(read.stamp),
                            CursorStatus::Degenerate,
                        ));
                    }
                }
            }
        };
        let Some(distance_mm) = cursor_distance(&hold, point, index) else {
            return Ok(CursorTargetRecord::refused(
                cell.residency,
                Some(read.stamp),
                CursorStatus::Degenerate,
            ));
        };
        Ok(CursorTargetRecord {
            residency: cell.residency,
            stamp: Some(read.stamp),
            status,
            moved_index,
            distance_mm,
            page,
            threshold: !within_display_threshold(distance_mm),
            outside,
        })
    }

    /// One cell's plane facts record, the reply the page's aspect path
    /// consumes, its trailing maximum computed at read from the current
    /// state, D1 and S1's lead ruling after slice 3b review pass 6.
    pub(crate) fn facts(&self, viewport: u32) -> Option<Vec<u8>> {
        let index = usize::try_from(viewport).ok()?;
        let cell = self.cells.get(index).and_then(Option::as_ref)?;
        let facts = cell.facts.as_ref()?;
        let max_thickness_mm = self.shown_max_mm(cell);
        Some(facts.encode(max_thickness_mm))
    }

    /// One tier C cell's presented bytes, the wasm32 blit's source.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn cpu_bytes(&self, viewport: u32) -> Vec<u8> {
        usize::try_from(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .and_then(|cell| cell.cpu.as_ref())
            .map(|slot| slot.bytes.clone())
            .unwrap_or_default()
    }

    /// One cell's device extent, the recovery reconfigure's input and the
    /// resize's. Host tests read it to pin the extent the canvas table's
    /// reconfigure consumes.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn gpu_extent(&self, viewport: u32) -> Option<(u32, u32)> {
        let index = usize::try_from(viewport).ok()?;
        let cell = self.cells.get(index).and_then(Option::as_ref)?;
        ocelli_render::device_extent(cell.css_width, cell.css_height, cell.dpr).ok()
    }

    /// The fitted camera of the view the cell's surface shows, the resize
    /// refit's input: a cell that holds a slab fits the slab's own grid,
    /// F-253's one-fit rule through `fitted_camera`, and a plane cell fits
    /// its plane. `None` when the cell holds neither, the resize then
    /// moving no camera. Host-callable because it is pure, so the one-fit
    /// row drives it beside `plane_camera`.
    pub(crate) fn held_surface_camera(
        &self,
        viewport: u32,
        css_width: f64,
        css_height: f64,
    ) -> Option<[f32; 16]> {
        let index = usize::try_from(viewport).ok()?;
        let cell = self.cells.get(index).and_then(Option::as_ref)?;
        if let Some(slab) = cell.slab.as_ref() {
            return Some(fitted_camera(
                css_width,
                css_height,
                slab.plane.width,
                slab.plane.height,
                slab.plane.column_mm,
                slab.plane.row_mm,
            ));
        }
        let image = &cell.held.as_ref()?.image;
        Some(plane_camera(css_width, css_height, image))
    }

    /// The re-show list, AC22: one entry per cell the residency table
    /// still holds that has a drawn plane, each with a bumped generation.
    /// Computed from the residency table alone, so a cell whose residency
    /// left the table is not named. The entry's stamp is the held plane's
    /// own, D1's pass 10 ruling, so the re-show draws and reports the same
    /// plane.
    pub(crate) fn reshow_entries(&mut self) -> Vec<ReshowEntry> {
        self.retire_unapplied_fusion_for_recovery();
        let live: Vec<u64> = self.residencies.iter().map(|r| r.id).collect();
        let mut entries = Vec::new();
        for index in 0..CAPACITY {
            let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) else {
                continue;
            };
            // S5's lead ruling after slice 3b review pass 1: the device's
            // slab bindings died with it, so the mirror clears here, the
            // one place the recovery names the cells, and the re-show
            // itself decides what the rebuilt graph holds beside the
            // retained image: an admitted re-show sets it, a refused one
            // leaves it cleared, and a slab-then-plane cell re-shows no
            // slab, so it stays cleared.
            cell.slab_stamp = None;
            let Some(request) = cell.request else {
                continue;
            };
            if !live.contains(&cell.residency) {
                continue;
            }
            // The request and the held plane move together: every draw sets
            // both and every clear clears both, so the held plane's own
            // stamp is the request's identity, D1's pass 10 ruling. The
            // entry names it, never the last plane that presented.
            let Some(plane) = cell.held.as_ref() else {
                continue;
            };
            let stamp = plane.stamp;
            // The held slab's request rides beside the plane, F-253 slice
            // 3b: the recovery re-shows the slab the controls name, and a
            // plane cell's entry names no slab.
            let slab = cell.slab.as_ref().map(|held| SlabRequest {
                mode: held.mode,
                index: held.index,
                horizontal: held.horizontal,
                vertical: held.vertical,
                thickness_mm: held.thickness_mm,
                blend: held.blend,
            });
            cell.generation = cell.generation.wrapping_add(1);
            entries.push(ReshowEntry {
                viewport: cell.viewport,
                residency: cell.residency,
                request,
                base: cell.base,
                generation: cell.generation,
                stamp,
                slab,
            });
        }
        entries
    }

    /// Re-show one entry's plane from the still-resident host volume, the
    /// recovery driver's host half, AC22. The plane re-resolves from the
    /// residency, the cell's held plane and facts refresh, and a tier C
    /// cell re-presents through its slot. The GPU draw is the driver's own
    /// half. Host-callable so the recovery rows drive the fallback's
    /// worker half, the S1 and S5 lead rulings after slice 4 review
    /// pass 1.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named.
    pub(crate) fn reshow_draw(&mut self, entry: &ReshowEntry) -> Result<ReshowDraw, VolumeRefusal> {
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.id == entry.residency)
        else {
            return Err(VolumeRefusal::UnknownResidency);
        };
        let index = self.cell_index(entry.viewport)?;
        // The residency was found by `position` above, so the `get` always
        // answers, but the workspace denies `indexing_slicing`, so the read
        // goes through `get` and names the refusal it cannot reach.
        let Some(residency) = self.residencies.get(position) else {
            return Err(VolumeRefusal::UnknownResidency);
        };
        let (geometry, image, background) =
            resolve_plane(&residency.volume, entry.base, entry.request)?;
        let window = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|cell| cell.window)
            .ok_or(VolumeRefusal::Window)?;
        let chain = chain_of(&residency.modality, residency.photometric, &window)?;
        let cpu = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .map(|cell| cell.cpu.is_some())
            .unwrap_or(false);
        // Ruling S3's maximum is the read's own, D1 and S1's lead ruling
        // after slice 3b review pass 6: the re-showed facts record
        // computes it when a reply is built, the same rule the plane draw
        // applies, and nothing is stored here.
        let facts = plane_facts(
            entry.residency,
            entry.viewport,
            &geometry,
            &image,
            Some(&window),
        );
        {
            let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) else {
                return Err(VolumeRefusal::NoCell);
            };
            cell.request = Some(entry.request);
            cell.held = Some(CellPlane {
                geometry,
                image: image.clone(),
                background,
                // The re-show draws the entry's request, whose identity is
                // the entry's own stamp, D1's pass 10 ruling: the held
                // stamp names the image it rides beside.
                stamp: entry.stamp,
            });
            cell.facts = Some(facts);
        }
        if cpu {
            self.re_present(index)?;
        }
        let (css_width, css_height, dpr) = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .map(|cell| (cell.css_width, cell.css_height, cell.dpr))
            .unwrap_or((0.0, 0.0, 1.0));
        Ok(ReshowDraw {
            viewport: entry.viewport,
            residency: entry.residency,
            image,
            background,
            chain,
            cpu,
            css_width,
            css_height,
            dpr,
            stamp: entry.stamp,
        })
    }

    /// Re-admit one slab entry's request against the current ceilings, the
    /// recovery re-show's worker half, F-253 slice 3b, AC18. The rebuilt
    /// device's limits are the admission's inputs, so a slab the rebuilt
    /// device refuses refuses here: the cell's slab state clears, the
    /// refusal is pushed named, and the caller draws the entry's plane,
    /// the fallback AC18 names. An admitted re-show computes no grid: the
    /// retained [`SlabImage`] is what the recovery re-shows from, pass 2's
    /// S2 ruling, and the reported maximum is what the cell's next
    /// request admits on the rebuilt device, ruling S3 and D1's lead
    /// ruling after slice 3b review pass 3. The clone term is 0: the
    /// recovery dropped
    /// every graph slab binding before the re-show, slice 2b's D3 ruling,
    /// and the slab row's rebind recreates the slot empty, S1's row's
    /// pin. The byte rule charges what the rebuilt device allocates, D1's
    /// lead ruling after slice 3b review pass 1: the per-sample term is
    /// [`SLAB_RESHOW_SAMPLE_BYTES`], the retained [`SlabImage`] never
    /// charged twice, because `held` covers the surviving cells, each its
    /// re-staged stamp plus retained image, and the re-showing cell's
    /// retained image alone, its stamp having died with the device, pass
    /// 3's S1 ruling, and the re-show reuses that image
    /// rather than allocating a second one.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named: the admission's own refusal on the
    /// rebuilt device, or the residency or cell the entry names being
    /// gone.
    pub(crate) fn reshow_slab(
        &mut self,
        entry: &ReshowEntry,
        slab: SlabRequest,
    ) -> Result<(), VolumeRefusal> {
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.id == entry.residency)
        else {
            return Err(VolumeRefusal::UnknownResidency);
        };
        let cell_index = self.cell_index(entry.viewport)?;
        let (request, base) = {
            let cell = self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .ok_or(VolumeRefusal::NoCell)?;
            let residency = self
                .residencies
                .get(position)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            let request = mapped_request(
                residency,
                slab.mode,
                slab.index,
                slab.horizontal,
                slab.vertical,
            )?;
            (request, cell.base)
        };
        let admission = {
            let residency = self
                .residencies
                .get(position)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            // `held` is the sum of [`cell_held_bytes`] over every cell,
            // S2's lead ruling after slice 3b review pass 7: one source,
            // computed from the cells, the read's own sum. The entries
            // cleared the requesting cell's mirror, so its term is the
            // retained image alone, the state the admission prices.
            let held = self.cells.iter().flatten().map(cell_held_bytes).sum();
            admit_slab(
                &residency.volume,
                request,
                base,
                slab.thickness_mm,
                slab.blend,
                self.slab_max_tex_3d,
                held,
                // The recovery dropped every graph slab binding, slice 2b's
                // D3 ruling, so the clone term `commit_slab` would take is
                // nothing, S1's row's pin.
                0,
                self.slab_host_budget,
                // D1's lead ruling after slice 3b review pass 1: the
                // re-show reuses the retained image, so its request
                // charges the clone and the stamp, never a second image.
                SLAB_RESHOW_SAMPLE_BYTES,
                // The clamp's input is 0.0 because no value here can
                // show, N2's review note after slice 3b review pass 5:
                // the refusal arm clears the cell's slab state and never
                // reads the refusal's maximum, and the admitted path
                // clamps at the request's own thickness, which is the
                // value this argument used to carry.
                0.0,
            )
        };
        // The admitted arm reads no copy of the maximum off the
        // admission, D1 and S1's lead ruling after slice 3b review pass
        // 6: the record's trailing maximum is the read's own, computed
        // when a reply is built.
        if let Err(refused) = admission {
            // AC18's fallback: the cell keeps the plane and the refusal
            // is pushed named. The slab state clears because a cell
            // that shows its plane is a plane cell, the probe is
            // F-203's again, and the staged stamp clears with the
            // binding the recovery already dropped, the mirror in step
            // with the graph's held_slab. The fallback plane's own
            // re-show recomputes the facts record the reply reads.
            if let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) {
                cell.slab = None;
                cell.slab_stamp = None;
            }
            self.push_refused(entry.viewport, refused.refusal.clone(), entry.residency);
            return Err(refused.refusal);
        }
        // The admitted arm sets no mirror, the pass 2 nitpick after slice
        // 3b review pass 2: the mirror stays in step with the graph's
        // `held_slab`, and the graph holds the re-staged binding only once
        // the re-show's show has succeeded, which is after this answer.
        // The wasm32 driver commits through
        // [`VolumeWorker::commit_reshow_slab_stamp`] at that point, and the
        // host rows call the same commit, the show half being the driver's.
        Ok(())
    }

    /// Commit the re-show's stamp mirror, the wasm32 driver's call once the
    /// re-show's show has succeeded, S5's lead ruling after slice 3b
    /// review pass 1 with the pass 2 nitpick's timing: the mirror takes the
    /// retained grid's own dimensions back, the state the graph's
    /// re-staged binding now names, so the next admission's clone term
    /// reads what the graph holds. Host-callable so the rows drive the
    /// commit the driver runs.
    pub(crate) fn commit_reshow_slab_stamp(&mut self, viewport: u32) {
        let Ok(index) = usize::try_from(viewport) else {
            return;
        };
        if let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut)
            && let Some(held) = cell.slab.as_ref()
        {
            cell.slab_stamp = Some(CellSlabStamp {
                width: held.image.width,
                height: held.image.height,
                sample_count: held.image.sample_count,
            });
        }
    }

    /// The admitted slab re-show's draw failure, the worker half of S5's
    /// lead ruling after slice 4 review pass 1: the cell keeps the plane,
    /// so its held slab's worker state clears, the admission having
    /// staged nothing the draw then failed to show, and the failure lands
    /// named on the ring. The surface move back and the plane fallback
    /// are the driver's own halves, the machine's `refusal_restores`
    /// naming the move back for a move the driver's own `MoveToSlab` ran.
    /// Host-callable so the S5 row drives the real worker half the driver
    /// runs.
    pub(crate) fn reshow_slab_draw_failed(
        &mut self,
        viewport: u32,
        error: VolumeRefusal,
        residency: u64,
    ) {
        let Ok(index) = usize::try_from(viewport) else {
            return;
        };
        if let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) {
            cell.slab = None;
            cell.slab_stamp = None;
        }
        self.push_refused(viewport, error, residency);
    }

    /// The admitted slab re-show's GPU half, the `ShowSlab` step's own
    /// path: the retained slab shows on the slab row the driver's
    /// `MoveToSlab` step has already moved the surface to, under the
    /// cell's chain and the fitted camera, and one tick draws it. The
    /// mirror commits once the show has succeeded, the pass 2 nitpick
    /// after slice 3b review pass 2, and the presented event follows a
    /// tick that drew this viewport's frame, the plane re-show's rule.
    /// Wasm32 only: the retained image is the worker's own, and the draw
    /// needs the canvas table's graph.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named: the cell or window the draw needs being
    /// gone, or the draw's own refusal.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn reshow_slab_gpu_draw(&mut self, viewport: u32) -> Result<bool, VolumeRefusal> {
        let cell_index = self.cell_index(viewport)?;
        let (residency_id, css_width, css_height, dpr) = {
            let cell = self
                .cells
                .get(cell_index)
                .and_then(Option::as_ref)
                .ok_or(VolumeRefusal::NoCell)?;
            let residency_id = cell.residency;
            (residency_id, cell.css_width, cell.css_height, cell.dpr)
        };
        let (modality, photometric) = {
            let residency = self
                .residencies
                .iter()
                .find(|residency| residency.id == residency_id)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            (residency.modality.clone(), residency.photometric)
        };
        self.draw_nonce = self.draw_nonce.wrapping_add(1);
        let draw = self.draw_nonce;
        let drew = {
            let Some(cell) = self.cells.get_mut(cell_index).and_then(Option::as_mut) else {
                return Err(VolumeRefusal::NoCell);
            };
            let window = cell.window.as_ref().ok_or(VolumeRefusal::Window)?;
            let chain = chain_of(&modality, photometric, window)?;
            let held = cell.slab.as_ref().ok_or(VolumeRefusal::NoCell)?;
            let camera = fitted_camera(
                css_width,
                css_height,
                held.plane.width,
                held.plane.height,
                held.plane.column_mm,
                held.plane.row_mm,
            );
            let stamp = PlaneStamp::new(held.mode, held.index, held.horizontal, held.vertical);
            glue::show_slab(
                viewport,
                &held.image,
                held.blend,
                &chain,
                camera,
                dpr,
                draw,
                stamp,
            )?
        };
        // The show succeeded, so the graph holds the re-staged binding and
        // the mirror takes the retained grid's dimensions back.
        self.commit_reshow_slab_stamp(viewport);
        if drew {
            let frame = DrawnFrame::Gpu(take_graph_drawn(draw));
            self.report_redraw(viewport, residency_id, frame);
        }
        Ok(drew)
    }

    /// One drawn frame's report and its presented event, S1's lead ruling
    /// after slice D review pass 9 and pass 10's own: the push decision is
    /// this method's alone, built from the frame's inputs in the same
    /// function that pushes, and it pushes on every drawn frame, matched or
    /// not, so a draw whose record does not answer lands the no-plane event
    /// and the page's readout re-ask runs on it, never silence. A matched
    /// report also becomes the cell's drawn plane, what a refused request
    /// keeps and a redraw reports. The cell index is the viewport's own,
    /// and a cell the table no longer holds still lands its event.
    fn report_drawn(
        &mut self,
        viewport: u32,
        id: u64,
        cell_index: Option<usize>,
        frame: DrawnFrame,
    ) {
        let (report, slab_thickness) = match frame {
            DrawnFrame::Slot(request) => (Some(request), None),
            DrawnFrame::Gpu(answered) => (answered.stamp, answered.slab_thickness),
        };
        if let Some(index) = cell_index
            && let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut)
            && let Some(reported) = report
        {
            cell.drawn = Some(reported);
        }
        self.push_presented(viewport, id, report, slab_thickness);
    }

    /// A GPU redraw's report and its presented event, D1's lead ruling
    /// after slice D review pass 10: the resize's tick reports the graph's
    /// held identity through the same push decision every drawn frame
    /// shares, S1's. The cell index is the viewport's own, and a cell the
    /// table no longer holds still lands its event, what the redraw pushed
    /// before it.
    pub(crate) fn report_redraw(&mut self, viewport: u32, id: u64, frame: DrawnFrame) {
        let cell_index = self.cell_index(viewport).ok();
        self.report_drawn(viewport, id, cell_index, frame);
    }

    /// A presented event on the ring, with the residency id at payload
    /// bytes 0..8, the presented plane's page fields at 8..28 and the
    /// drawn slab's thickness as an `f32` at 28..32, published after a
    /// successful present or tick. D2's lead ruling after slice D review
    /// pass 7: the draw tick reports the plane it drew, so the event names
    /// the plane's mode, index and two oblique angles. F-253 slice 3b's
    /// payload rule: the thickness is what the graph's `held_slab` names
    /// after the tick, never the request, and 0.0 on a plane draw, which
    /// names no slab. The held thickness is the staged span, the sample
    /// count's span, `(count - 1)` times the step, N3's review note after
    /// slice 3b review pass 1, not the requested thickness, so slice 5's
    /// page never compares it with the control's value. A present whose
    /// plane the worker cannot name, the
    /// window tick's present before any plane drew, names none: the mode
    /// reads [`NO_PLANE_MODE`], which no plane request carries, and the
    /// page's transcription forwards no plane fields for it.
    fn push_presented(
        &mut self,
        viewport: u32,
        id: u64,
        plane: Option<PlaneStamp>,
        slab_thickness: Option<f32>,
    ) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(0..8) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        let mode = plane.map_or(NO_PLANE_MODE, PlaneStamp::mode);
        if let Some(slot) = payload.get_mut(8..12) {
            slot.copy_from_slice(&mode.to_le_bytes());
        }
        if let Some(stamp) = plane {
            let mut bytes = [0_u8; 16];
            bytes[0..8].copy_from_slice(&stamp.index().to_le_bytes());
            bytes[8..12].copy_from_slice(&stamp.horizontal().to_le_bytes());
            bytes[12..16].copy_from_slice(&stamp.vertical().to_le_bytes());
            if let Some(slot) = payload.get_mut(12..28) {
                slot.copy_from_slice(&bytes);
            }
        }
        let thickness = slab_thickness.unwrap_or(0.0_f32);
        if let Some(slot) = payload.get_mut(28..32) {
            slot.copy_from_slice(&thickness.to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: ocelli_viewport::boundary::KIND_PRESENTED,
            viewport,
            seq,
            payload,
        });
    }
}

/// Parse the plane request's mode and index, PS3.3 C.7.6.2.1-1: an index
/// is an integral slice count, so a fractional, negative or non-finite
/// index is not representable and refuses
/// [`VolumeError::PlaneOutOfRange`]. The synthetic error names the
/// acquired plane's axis; the code is what the page reads, and
/// `named_plane` remains the range authority.
fn parse_request(
    mode: u32,
    index: f64,
    horizontal: f64,
    vertical: f64,
) -> Result<PlaneRequest, VolumeRefusal> {
    let named = |name| match plane_index(index) {
        Ok(index) => Ok(PlaneRequest::Named(name, index)),
        Err(error) => Err(error),
    };
    match mode {
        0 => named(PlaneName::Acquired),
        1 => named(PlaneName::Axial),
        2 => named(PlaneName::Sagittal),
        3 => named(PlaneName::Coronal),
        4 => Ok(PlaneRequest::Oblique {
            horizontal,
            vertical,
        }),
        _ => Err(VolumeRefusal::PlaneMode),
    }
}

/// The request one draw resolves: the parsed request with the acquired
/// plane's index mapped from the stack position to the spatial slice,
/// D6's ruling. The volume's slices are in spatial order and the page's
/// staged positions are in stack order, so the acquired plane's index is
/// mapped through the residency's stack positions, never sent as the
/// stack position. The named patient planes take spatial indices directly
/// and pass through unmapped.
fn mapped_request(
    residency: &Residency,
    mode: u32,
    index: f64,
    horizontal: f64,
    vertical: f64,
) -> Result<PlaneRequest, VolumeRefusal> {
    let request = parse_request(mode, index, horizontal, vertical)?;
    match request {
        PlaneRequest::Named(PlaneName::Acquired, stack) => {
            let out_of_range =
                || VolumeRefusal::Volume(VolumeError::PlaneOutOfRange { axis: 2, index });
            let mapped = staged_slice(&residency.stack_slice, stack).ok_or_else(out_of_range)?;
            Ok(PlaneRequest::Named(PlaneName::Acquired, mapped))
        }
        other => Ok(other),
    }
}

fn plane_index(index: f64) -> Result<u32, VolumeRefusal> {
    let refused = || VolumeRefusal::Volume(VolumeError::PlaneOutOfRange { axis: 2, index });
    if !index.is_finite() || index < 0.0 || index.fract() != 0.0 || index > f64::from(u32::MAX) {
        return Err(refused());
    }
    // The index is checked finite, non-negative, integral and inside the
    // u32 range above, so the conversion is exact.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the index is checked finite, non-negative, integral and inside the u32 range above, so the cast is exact"
    )]
    Ok(index as u32)
}

/// Resolve one plane from the resident volume: the named planes through
/// `named_plane`, the user oblique through `oblique_plane` and
/// `reslice_oblique`, with the background choice the worker makes,
/// [`Background::Refuse`] for a named plane and [`Background::Mask`] for
/// an oblique. The geometry is the plane equation's own, the one home of
/// the probe's patient point.
fn resolve_plane(
    volume: &Volume,
    base: PlaneName,
    request: PlaneRequest,
) -> Result<(ObliquePlane, OrthoImage, Background), VolumeRefusal> {
    match request {
        PlaneRequest::Named(name, index) => {
            let plane = named_plane(volume, name, index).map_err(VolumeRefusal::Volume)?;
            let geometry = ObliquePlane {
                origin: plane.origin,
                row: plane.row,
                column: plane.column,
                columns: plane.image.width,
                rows: plane.image.height,
                column_mm: plane.image.column_mm,
                row_mm: plane.image.row_mm,
            };
            Ok((geometry, plane.image, Background::Refuse))
        }
        PlaneRequest::Oblique {
            horizontal,
            vertical,
        } => {
            let geometry =
                oblique_plane(volume, base, horizontal, vertical).map_err(VolumeRefusal::Volume)?;
            let image = volume
                .reslice_oblique(geometry)
                .map_err(VolumeRefusal::Volume)?;
            Ok((geometry, image, Background::Mask))
        }
    }
}

// ---------------------------------------------------------------------------
// F-253 slice 3a, the slab admission. Parse and admission are pure: the
// ceilings run before `slab_samples` allocates, and the only inputs the
// caller supplies beyond the request are the adapter's `max_tex_3d`, the
// held bytes and the budget.
// ---------------------------------------------------------------------------

/// Why a slab request was refused, with the reported maximum the reply
/// carries when the frame and the step resolved for the requested frame.
/// A refusal before the frame carries none, and the reply keeps the drawn
/// record's maximum.
#[derive(Debug)]
struct SlabRefusal {
    refusal: VolumeRefusal,
    max_thickness_mm: Option<f64>,
}

/// What a successful admission admits: the resolved frame with the patient
/// cosines the facts letters read, ruling S3. The sample count, the step
/// and the ceiling are the host tests' hand-computed pins, AC12 and AC13,
/// so the three ride under `cfg(test)` and the production build reads
/// none of them, review N3: the drawn slab's own `SlabImage` carries the
/// count and the step slice 4 reads. The admission carries no maximum
/// since S3's lead ruling after slice 3b review pass 7: every maximum row
/// reads through `slab_facts` or the refusal export, the read computing
/// from the state the draw leaves.
struct SlabAdmission {
    plane: SlabPlane,
    /// The plane the slab is centred on, the request's own still frame as
    /// a patient plane, what the cursor reads on a slab cell, D1's lead
    /// ruling after the sprint merge review.
    centre: ObliquePlane,
    row_patient: [f64; 3],
    column_patient: [f64; 3],
    #[cfg(test)]
    sample_count: u32,
    #[cfg(test)]
    step_mm: f64,
    #[cfg(test)]
    ceiling: u32,
}

/// The largest sample count the plane's extent and the host byte budget
/// admit for one plane grid, saturating at 0. A plane whose width or
/// height is 0 or above `max_tex_3d` admits nothing. Otherwise the count
/// is the least of `max_tex_3d` and the largest count whose
/// `held + request` fits the budget, the request being the plane's pixels
/// times the count times the caller's per-sample host term plus the value
/// rows the upload stages, one padded row set per slice, plus the mask the
/// upload stages once, plus the requesting cell's own clone, the stamp
/// [`commit_slab`] clones, rulings S1, D5 and S2. The worker's retained
/// image is not part of the clone: `held` covers every held slab, the
/// requesting cell's included, and the new image replaces the old one
/// rather than living beside a copy. The per-sample term is the caller's,
/// D1's lead ruling after slice 3b review pass 1: a first draw charges
/// [`SLAB_SAMPLE_HOST_BYTES`], the image sample included, and a recovery
/// re-show charges [`SLAB_RESHOW_SAMPLE_BYTES`], the retained image
/// already in `held`.
/// `held` is every held cell's [`cell_held_bytes`], and the room is
/// what stays of the budget beside `held` and `own_stamp`.
fn slab_ceiling(
    width: u32,
    height: u32,
    max_tex_3d: u32,
    held: u64,
    own_stamp: u64,
    budget: u64,
    request_sample_bytes: u64,
) -> u32 {
    if width == 0 || height == 0 || width > max_tex_3d || height > max_tex_3d {
        return 0;
    }
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    let row_bytes = slab_row_bytes(width);
    let rows = u64::from(height).saturating_mul(row_bytes);
    // One padded value row set per slice, and the mask layer once.
    let per_count = pixels
        .saturating_mul(request_sample_bytes)
        .saturating_add(rows);
    let mask_bytes = rows;
    let room = budget
        .checked_sub(held)
        .and_then(|rest| rest.checked_sub(own_stamp))
        .unwrap_or(0);
    let count = room
        .checked_sub(mask_bytes)
        .map(|rest| rest / per_count)
        .unwrap_or(0);
    u32::try_from(count).unwrap_or(u32::MAX).min(max_tex_3d)
}

/// The absent column count of one slab grid: the number of pixels whose
/// sample column holds at least one absent sample, the LLD's column rule,
/// docs/lld/volumes.md. Absence is never a stored zero and never a
/// reduction, so the count is the page's shape for the blanked columns.
fn slab_absent_columns(image: &SlabImage) -> u32 {
    let count = usize::try_from(image.sample_count).unwrap_or(0);
    let absent = image
        .samples
        .chunks(count.max(1))
        .filter(|column| {
            column
                .iter()
                .any(|sample| matches!(sample, PlaneSample::Absent))
        })
        .count();
    u32::try_from(absent).unwrap_or(u32::MAX)
}

/// What one slab request resolves to, the slab analogue of
/// [`resolve_plane`]'s answer: the frame the slab samples with, the plane
/// it is centred on as a patient plane, the patient cosines the facts
/// letters read, PS3.3 C.7.6.1.1.1, and F-203's background choice.
struct ResolvedSlab {
    frame: SlabPlane,
    centre: ObliquePlane,
    row_patient: [f64; 3],
    column_patient: [f64; 3],
    background: Background,
}

/// Resolve one slab request from the resident volume, the slab analogue of
/// [`resolve_plane`]: the named planes through `named_slab_frame`, the
/// user oblique through `oblique_plane` and `oblique_slab_frame`, with
/// F-203's background choice, the patient cosines the facts letters read,
/// PS3.3 C.7.6.1.1.1, and the plane the slab is centred on as its centre
/// geometry, the patient plane the cursor reads on a slab cell, D1's lead
/// ruling after the sprint merge review.
fn resolve_slab(
    volume: &Volume,
    base: PlaneName,
    request: PlaneRequest,
) -> Result<ResolvedSlab, VolumeRefusal> {
    match request {
        PlaneRequest::Named(name, index) => {
            let plane = named_plane(volume, name, index).map_err(VolumeRefusal::Volume)?;
            let frame = named_slab_frame(volume, name, index).map_err(VolumeRefusal::Volume)?;
            // The plane the slab is centred on, the request's own still
            // frame, the same patient equation `resolve_plane` names for
            // the named plane, PS3.3 C.7.6.2.1.1. The cursor reads it, D1's
            // lead ruling after the sprint merge review, so the slab
            // carries its centre plane beside its own frame.
            let centre = ObliquePlane {
                origin: plane.origin,
                row: plane.row,
                column: plane.column,
                columns: plane.image.width,
                rows: plane.image.height,
                column_mm: plane.image.column_mm,
                row_mm: plane.image.row_mm,
            };
            Ok(ResolvedSlab {
                frame,
                centre,
                row_patient: [plane.row.x, plane.row.y, plane.row.z],
                column_patient: [plane.column.x, plane.column.y, plane.column.z],
                background: Background::Refuse,
            })
        }
        PlaneRequest::Oblique {
            horizontal,
            vertical,
        } => {
            let geometry =
                oblique_plane(volume, base, horizontal, vertical).map_err(VolumeRefusal::Volume)?;
            let frame = oblique_slab_frame(volume, &geometry).map_err(VolumeRefusal::Volume)?;
            Ok(ResolvedSlab {
                frame,
                centre: geometry,
                row_patient: [geometry.row.x, geometry.row.y, geometry.row.z],
                column_patient: [geometry.column.x, geometry.column.y, geometry.column.z],
                background: Background::Mask,
            })
        }
    }
}

/// Admit one slab request, F-253's admission order, every step before
/// `slab_samples` allocates: the thickness is finite and above 0, the
/// blend wire code is 0 to 3, the frame resolves, the count comes from
/// `slab_sample_count`, width, height and count are each at most
/// `max_tex_3d`, a named plane's steps are at most `named_slab_reach`,
/// and the count is at most the extent and byte ceiling's own, which is
/// where the `held + request <= budget` rule lives once, ruling S1. The
/// request's per-sample term is the caller's, D1's lead ruling after
/// slice 3b review pass 1: a first draw charges
/// [`SLAB_SAMPLE_HOST_BYTES`], a recovery re-show charges
/// [`SLAB_RESHOW_SAMPLE_BYTES`], the retained image never charged twice.
/// The reported maximum is the shared rule's, D1 and S1's lead ruling
/// after slice 3b review pass 4: [`slab_shown_max`] computes it for both
/// outcomes, so the steps, the reach and the thickness logic exist once.
/// On a refusal the state is
/// unchanged, so the maximum is [`slab_shown_max`] at `held` and
/// `own_stamp` as they stand, with no fold of the refused request's own
/// charge. The admitted path computes no maximum since S3's lead ruling
/// after slice 3b review pass 7: the fold was the identity over the same
/// expression [`cell_held_bytes`] prices, so every maximum row reads
/// through `slab_facts` or the refusal export. `held_thickness` is the clamp's input, D1's lead ruling after
/// slice 3b review pass 5: the thickness the cell holds when the
/// requested frame bitwise equals the held one, because only then does an
/// equal request short-circuit and admit, and 0.0 at any other frame, the
/// refusal naming the requested frame's own maximum, which can sit below
/// the held thickness. The maximum
/// is computed for the requested frame on every refusal
/// whose frame and step resolved, so the reply carries it beside the
/// drawn record, ruling S3 and AC21. A thickness of 0 or negative zero
/// refuses here by name, AC14 as ruled after slice 3a review pass 1, D1:
/// the tier C check runs first in the caller, the plan's own order, so a
/// tier C cell at thickness 0 answers tier-c-unavailable, and Q1's
/// thickness-0 rule is the page's, which sends `plane` at 0 and never
/// `slab`.
// The request's own fields plus the five ceilings the caller supplies,
// the admission's declared inputs.
#[allow(clippy::too_many_arguments)]
fn admit_slab(
    volume: &Volume,
    request: PlaneRequest,
    base: PlaneName,
    thickness_mm: f64,
    blend: u32,
    max_tex_3d: u32,
    held: u64,
    own_stamp: u64,
    budget: u64,
    request_sample_bytes: u64,
    held_thickness: f64,
) -> Result<SlabAdmission, SlabRefusal> {
    let refused = |refusal: VolumeRefusal, max_thickness_mm: Option<f64>| SlabRefusal {
        refusal,
        max_thickness_mm,
    };
    if !thickness_mm.is_finite() || thickness_mm <= 0.0 {
        return Err(refused(
            VolumeRefusal::Volume(VolumeError::SlabThickness),
            None,
        ));
    }
    if blend > 3 {
        return Err(refused(VolumeRefusal::SlabBlend, None));
    }
    let resolved = resolve_slab(volume, base, request).map_err(|refusal| refused(refusal, None))?;
    let ResolvedSlab {
        frame: plane,
        centre,
        row_patient,
        column_patient,
        background: _background,
    } = resolved;
    // The step is the host tests' pin, review N3: the drawn slab's own
    // `SlabImage` carries the step slice 4 reads, so the production build
    // computes no step here.
    #[cfg(test)]
    let step_mm = volume
        .slab_step_mm(plane)
        .map_err(|error| refused(VolumeRefusal::Volume(error), None))?;
    let sample_count = volume
        .slab_sample_count(plane, thickness_mm)
        .map_err(|error| refused(VolumeRefusal::Volume(error), None))?;
    let ceiling = slab_ceiling(
        plane.width,
        plane.height,
        max_tex_3d,
        held,
        own_stamp,
        budget,
        request_sample_bytes,
    );
    // The reach the request's own check folds in, ruling OQ2's shape: a
    // named request cannot step past its still index's reach.
    let reach = match request {
        PlaneRequest::Named(name, index) => {
            let reach = named_slab_reach(volume, name, index)
                .map_err(|error| refused(VolumeRefusal::Volume(error), None))?;
            Some(reach)
        }
        PlaneRequest::Oblique { .. } => None,
    };
    // The refusal's maximum, computed before the checks that carry it,
    // D1's lead ruling after slice 3b review pass 4: a refusal leaves the
    // cell's state unchanged, so the maximum the refusal reports is the
    // state's own, `held` and `own_stamp` as they stand, with no fold of
    // the refused request's own charge. The clamp's input is the caller's,
    // D1's lead ruling after slice 3b review pass 5: the thickness the
    // cell holds when the requested frame bitwise equals the held one,
    // because only then does an equal request short-circuit and admit,
    // and 0.0 at any other frame, the refusal naming the requested
    // frame's own maximum. The shared rule prices it so the steps, reach
    // and thickness logic exist once.
    let refusal_max = slab_shown_max(
        volume,
        base,
        request,
        max_tex_3d,
        held,
        own_stamp,
        budget,
        held_thickness,
    );
    if plane.width == 0
        || plane.height == 0
        || plane.width > max_tex_3d
        || plane.height > max_tex_3d
        || sample_count > max_tex_3d
    {
        return Err(refused(VolumeRefusal::SlabExtent, Some(refusal_max)));
    }
    if let Some(reach) = reach {
        let request_steps = sample_count.saturating_sub(1) / 2;
        if request_steps > reach {
            return Err(refused(VolumeRefusal::SlabIncomplete, Some(refusal_max)));
        }
    }
    // The byte rule exists once, in the ceiling above: the request bytes
    // are monotone in the count, so the sample count fits the budget
    // exactly when it is at most the ceiling the extent and byte rule
    // computed for the requested frame, own stamp charged. A count above
    // the ceiling refuses slab-budget with the requested frame's maximum.
    if sample_count > ceiling {
        return Err(refused(VolumeRefusal::SlabBudget, Some(refusal_max)));
    }
    // The admitted maximum is the state the draw leaves, read at reply
    // time, S3's lead ruling after slice 3b review pass 7: the admission
    // carries no maximum, the read's own fold having been an identity
    // over the same expression, `held - own + own_committed == held`, so
    // the field, its inputs and the fold leave with it. The `admit_of`
    // rows pin this function's decision and its sample count, and every
    // maximum row reads through `slab_facts` or the refusal export.
    Ok(SlabAdmission {
        plane,
        centre,
        row_patient,
        column_patient,
        #[cfg(test)]
        sample_count,
        #[cfg(test)]
        step_mm,
        #[cfg(test)]
        ceiling,
    })
}

/// The shown maximum, D1 and S1's lead ruling after slice 3b review pass
/// 4: one function computes it for every outcome that sets the control,
/// admitted, refused, re-shown or a first draw, and `admit_slab` and this
/// function share the charge, so the steps, the reach and the thickness
/// logic exist once. The inputs are the state the request's outcome
/// leaves: `held` every held cell's [`cell_held_bytes`] in that state,
/// the state's own charge and never a re-derivation from the plane's
/// dimensions, and `own_stamp` the clone the cell's next request takes.
/// The value is the largest thickness the admission rule would admit for
/// that next request: the ceiling at the first-draw term, S as
/// `(C - 1) / 2` folded with a named request's still reach, and the
/// thickness [`Volume::slab_thickness_for`] reports at S, 0.0 when the
/// frame or the step cannot resolve. A refusal leaves the cell's state
/// unchanged, so a refusal's maximum is this function at the state as it
/// stands, with no fold of the refused request's own charge. At the held
/// frame the clamp makes it the maximum that state already showed, and at
/// any other frame it is the requested frame's own, unclamped, which can
/// sit below the held thickness: the refusal reply carries it in its own
/// field and never writes it into the cell, D1 and S1's lead ruling after
/// slice 3b review pass 6. For a plane cell the state is
/// the plane the cell just drew, and the clone term is the requesting
/// cell's own, ruling D5: the graph keeps the slab binding across the
/// move back to the plane row, so a slab over this plane clones it, the
/// same term the admission takes. The term is the stamp `commit_slab`
/// clones alone, ruling S1: the retained image is `held`'s charge, never
/// the clone's. `held_thickness` is the clamp's input, D1's lead ruling
/// after slice 3b review pass 5: the thickness the cell holds when the
/// requested frame bitwise equals the held one, because only then does an
/// equal request short-circuit and admit, `slab_draw`'s blend-change
/// return, so the maximum covers the held one there, and 0.0 at any other
/// frame, a refusal naming the requested frame's own maximum as slice
/// 3a's refusal record does. N2's review note names the consequence the
/// clamp removes at the held frame, a control that would clamp a range
/// input below the held value.
// The state's own fields plus the clamp's input, the shared rule's
// declared inputs.
#[allow(clippy::too_many_arguments)]
fn slab_shown_max(
    volume: &Volume,
    base: PlaneName,
    request: PlaneRequest,
    max_tex_3d: u32,
    held: u64,
    own_stamp: u64,
    budget: u64,
    held_thickness: f64,
) -> f64 {
    let plane = match resolve_slab(volume, base, request) {
        Ok(resolved) => resolved.frame,
        Err(_) => return 0.0,
    };
    let ceiling = slab_ceiling(
        plane.width,
        plane.height,
        max_tex_3d,
        held,
        own_stamp,
        budget,
        SLAB_SAMPLE_HOST_BYTES,
    );
    // The clamp covers the no-room return too: at the held frame a cell
    // that holds a slab keeps an admitting request at the held thickness
    // whatever the room, the short-circuit admitting it.
    if ceiling == 0 {
        return held_thickness;
    }
    let steps_pre = ceiling.saturating_sub(1) / 2;
    let steps = match request {
        PlaneRequest::Named(name, index) => match named_slab_reach(volume, name, index) {
            Ok(reach) => steps_pre.min(reach),
            Err(_) => return 0.0,
        },
        PlaneRequest::Oblique { .. } => steps_pre,
    };
    let computed = volume.slab_thickness_for(plane, steps).unwrap_or(0.0);
    computed.max(held_thickness)
}

/// The VOI LUT Function's wire code, 0 LINEAR, 1 LINEAR_EXACT, 2 SIGMOID,
/// the inverse of `parse_window`'s match and the facts record's own byte,
/// D9's applied window's function field.
fn function_wire(function: VoiFunction) -> u32 {
    match function {
        VoiFunction::Linear => 0,
        VoiFunction::LinearExact => 1,
        VoiFunction::Sigmoid => 2,
    }
}

/// The window the request named, PS3.3 C.11.2: a finite centre and width,
/// the invert flag, and the VOI LUT Function, wire code 0 LINEAR,
/// 1 LINEAR_EXACT, 2 SIGMOID, the three functions
/// `function_label` spells.
fn parse_window(
    centre: f64,
    width: f64,
    invert: u32,
    function: u32,
) -> Result<CellWindow, VolumeRefusal> {
    let function = match function {
        0 => VoiFunction::Linear,
        1 => VoiFunction::LinearExact,
        2 => VoiFunction::Sigmoid,
        _ => return Err(VolumeRefusal::Window),
    };
    let invert = match invert {
        0 => false,
        1 => true,
        _ => return Err(VolumeRefusal::Window),
    };
    if !centre.is_finite() || !width.is_finite() {
        return Err(VolumeRefusal::Window);
    }
    // The VOI domain's own width rule is the chain's to enforce; a width
    // it refuses surfaces as the same named window refusal at chain build.
    // The f32 narrowing is the domain the VOI transform and the uniform
    // work in, the same precision the session's window path keeps.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the window centre and width are display parameters whose domain, the VOI transform and the graph uniform, is f32"
    )]
    let centre = centre as f32;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the window centre and width are display parameters whose domain, the VOI transform and the graph uniform, is f32"
    )]
    let width = width as f32;
    Ok(CellWindow {
        centre,
        width,
        invert,
        function,
    })
}

/// The presentation evidence the invert flag names, PS3.3 C.11.6: an
/// explicit inverse shape, or the absent evidence the photometric
/// interpretation resolves alone.
fn evidence_of(invert: bool) -> PresentationLutEvidence {
    if invert {
        PresentationLutEvidence::Shape(PresentationLutShape::Inverse)
    } else {
        PresentationLutEvidence::Absent
    }
}

/// The `LutChain` the worker builds: the series' `ModalityTransform` into
/// stage 1, the requested window into stage 2, the photometric
/// interpretation and the inversion into stage 3. The chain owns the
/// transform on every tier and the host never applies it itself, PS3.3
/// C.11.1, C.11.2 and C.11.6.
fn chain_of(
    modality: &ModalityTransform,
    photometric: PhotometricInterpretation,
    window: &CellWindow,
) -> Result<LutChain, VolumeRefusal> {
    let voi = VoiTransform::new(
        None,
        &[window.centre],
        &[window.width],
        0,
        window.function,
        0.0,
        255.0,
    )
    .map_err(|_| VolumeRefusal::Window)?;
    LutChain::new(
        modality.clone(),
        voi,
        photometric,
        evidence_of(window.invert),
    )
    .map_err(|_| VolumeRefusal::Window)
}

/// The GPU plane's fitted camera, the presentation rule the tier C slot
/// runs applied to the GPU path's own camera uniform, D4: the plane draws
/// at its own spacing, letterboxed into the cell's CSS box, never at its
/// grid size in the surface's corner. `View::camera_matrix` is the
/// column-major canvas-to-image matrix `set_view` uploads, so the GPU path
/// and the CPU raster cannot disagree about the fit, and the page
/// re-implements none of it.
/// The fit one plane grid gets in one cell's CSS box, the camera arithmetic
/// existing once: `plane_camera` calls it with the plane image's own grid,
/// and the slab draw calls it with the slab plane's, F-253's one-fit rule.
pub(crate) fn fitted_camera(
    css_width: f64,
    css_height: f64,
    width: u32,
    height: u32,
    column_mm: f64,
    row_mm: f64,
) -> [f32; 16] {
    let mut view = View::new();
    view.set_spacing(column_mm, row_mm);
    view.fit(css_width, css_height, width, height);
    view.camera_matrix(width, height)
}

pub(crate) fn plane_camera(css_width: f64, css_height: f64, image: &OrthoImage) -> [f32; 16] {
    fitted_camera(
        css_width,
        css_height,
        image.width,
        image.height,
        image.column_mm,
        image.row_mm,
    )
}

/// Present one plane into a tier C slot: rebuild the presentation when the
/// window or the residency changed, fit the view to the cell's box at the
/// plane's own spacing, and run `present_cpu_plane` at the plane's
/// background choice. No re-reslice: the image is drawn as it stands.
fn present_cpu_slot(
    slot: &mut CpuSlot,
    css_width: f64,
    css_height: f64,
    window: Option<&CellWindow>,
    modality: &ModalityTransform,
    photometric: PhotometricInterpretation,
    plane: &CellPlane,
) -> Result<(), VolumeRefusal> {
    let Some(window) = window else {
        return Err(VolumeRefusal::Window);
    };
    if slot.presentation.is_none() || slot.presentation_stale {
        let chain = chain_of(modality, photometric, window)?;
        slot.presentation = Some(Presentation::new(
            chain,
            photometric,
            evidence_of(window.invert),
            Colormap::Grey,
        ));
        slot.presentation_stale = false;
    }
    let presentation = slot.presentation.as_ref().ok_or(VolumeRefusal::Window)?;
    let mut view = View::new();
    view.set_spacing(plane.image.column_mm, plane.image.row_mm);
    view.fit(css_width, css_height, plane.image.width, plane.image.height);
    slot.raster.invalidate();
    let quality = RasterQuality::Settled {
        generation: slot.raster.generation(),
    };
    // The output is the raster's device extent, the target the gate
    // checks, not the plane's own grid.
    let device = slot.raster.device();
    let expected = usize::try_from(device[0])
        .unwrap_or(0)
        .saturating_mul(usize::try_from(device[1]).unwrap_or(0))
        .saturating_mul(4);
    if slot.bytes.len() != expected {
        slot.bytes.resize(expected, 0);
    }
    present_cpu_plane(
        &mut slot.raster,
        &view,
        presentation,
        &plane.image,
        plane.background,
        quality,
        &mut slot.bytes,
    )
    .map_err(map_ortho)?;
    Ok(())
}

/// The plane facts one successful plane leaves behind, the post-pass's
/// own: width, height and the two millimetre steps from the `OrthoImage`
/// itself, the absent count, and the edge letters from the plane's own
/// display row and column cosines with the direction-to-letter rule and
/// left, right, top, bottom order, PS3.3 C.7.6.2.1-1 and C.7.6.1.1.1. D9
/// adds the window the plane was drawn under, the applied window the page
/// holds as the cell's shown window.
/// The four edge letters of one plane's patient cosines, PS3.3
/// C.7.6.1.1.1: the strongest component of each cosine names the axis and
/// its sign the letter, left, right, top, bottom order. The plane draw and
/// the slab draw share it, so the letters exist once.
fn edge_letters(row_patient: [f64; 3], column_patient: [f64; 3]) -> [&'static str; 4] {
    let right = direction_letter(row_patient[0], row_patient[1], row_patient[2]);
    let bottom = direction_letter(column_patient[0], column_patient[1], column_patient[2]);
    [
        opposite_letter(right),
        right,
        opposite_letter(bottom),
        bottom,
    ]
}

fn plane_facts(
    residency: u64,
    viewport: u32,
    geometry: &ObliquePlane,
    image: &OrthoImage,
    window: Option<&CellWindow>,
) -> PlaneFacts {
    let absent = image
        .samples
        .iter()
        .filter(|sample| matches!(sample, PlaneSample::Absent))
        .count();
    PlaneFacts {
        residency,
        viewport,
        width: image.width,
        height: image.height,
        column_mm: image.column_mm,
        row_mm: image.row_mm,
        absent: u32::try_from(absent).unwrap_or(u32::MAX),
        letters: edge_letters(
            [geometry.row.x, geometry.row.y, geometry.row.z],
            [geometry.column.x, geometry.column.y, geometry.column.z],
        ),
        window: window.map(|applied| (applied.centre, applied.width, applied.function)),
    }
}

/// The letter of one patient direction, PS3.3 C.7.6.1.1.1: +x toward the
/// patient's left, +y toward the posterior, +z toward the head, the
/// strongest component naming the axis and its sign the letter. The native
/// preview's rule, re-derived here because the preview crate is
/// native-only and cannot cross the boundary. The components arrive
/// separately, so this file never names the volume crate's vector type.
#[must_use]
pub(crate) fn direction_letter(x: f64, y: f64, z: f64) -> &'static str {
    let ax = x.abs();
    let ay = y.abs();
    let az = z.abs();
    if ax >= ay && ax >= az {
        if x.is_sign_negative() { "R" } else { "L" }
    } else if ay >= az {
        if y.is_sign_negative() { "A" } else { "P" }
    } else if z.is_sign_negative() {
        "F"
    } else {
        "H"
    }
}

/// The opposite patient letter, the pairs C.7.6.1.1.1 names: L and R, A
/// and P, H and F.
#[must_use]
pub(crate) fn opposite_letter(letter: &str) -> &'static str {
    match letter {
        "L" => "R",
        "R" => "L",
        "A" => "P",
        "P" => "A",
        "H" => "F",
        _ => "H",
    }
}

/// The slab draw's refusal mapping, the named slab refusals keeping their
/// own codes at the draw the way the admission's do: the tier and blend
/// refusals name themselves, the draw-time extent refusal is
/// `slab-extent`, and the upload error is the graph-refused text it always
/// was, the review's S4 wire-code rule. Host-reachable because it is pure.
pub(crate) fn map_slab(error: ocelli_render::SlabError) -> VolumeRefusal {
    match error {
        ocelli_render::SlabError::TierCUnavailable => VolumeRefusal::TierCUnavailable,
        ocelli_render::SlabError::BlendUnavailable => VolumeRefusal::SlabBlend,
        ocelli_render::SlabError::ExtentUnavailable => VolumeRefusal::SlabExtent,
        ocelli_render::SlabError::Upload(error) => VolumeRefusal::Graph(error.to_string()),
    }
}

/// The blend wire code's shader mode, 0 composite, 1 MIP, 2 MinIP,
/// 3 average, the inverse of the admission's own wire check and
/// `slab_blend_code`'s table, `crates/ocelli-render/src/slab.rs:37-45`.
/// The admission refuses a code above 3, so the draw arm's `None` arm is
/// unreachable through the worker's own path.
pub(crate) fn blend_of(blend: u32) -> Option<ocelli_render::BlendMode> {
    match blend {
        0 => Some(ocelli_render::BlendMode::Composite),
        1 => Some(ocelli_render::BlendMode::Mip),
        2 => Some(ocelli_render::BlendMode::MinIp),
        3 => Some(ocelli_render::BlendMode::Average),
        _ => None,
    }
}

/// The ortho draw's refusal mapping, the plane draw's named codes, AC12
/// and review D4: the oversize refusal is `ExtentUnavailable` alone, the
/// upload error the oversize case is, and every other named ortho refusal
/// keeps its own name and code, so the ring never carries a flattened
/// graph-refused for a refusal the table names. Host-reachable because it
/// is pure, so the AC12 worker-half test pins it beside the code table.
pub(crate) fn map_ortho(error: OrthoError) -> VolumeRefusal {
    match error {
        OrthoError::SecondInterpolant => VolumeRefusal::SecondInterpolant,
        OrthoError::PlaneIncomplete => VolumeRefusal::PlaneIncomplete,
        OrthoError::Upload(error) => match error {
            ocelli_render::UploadError::ExtentUnavailable => VolumeRefusal::OversizePlane,
            other => VolumeRefusal::Graph(other.to_string()),
        },
        OrthoError::Raster(error) => VolumeRefusal::Raster(error),
        OrthoError::TierCUnavailable => VolumeRefusal::TierCUnavailable,
    }
}

/// The pure recovery decision over the device state, AC22. A live device
/// needs nothing, a loss `caps::recovers_from` accepts rebuilds, and a
/// deliberate destroy falls to [`RecoveryAction::Unavailable`].
#[must_use]
pub(crate) fn recovery_action(state: &DeviceState) -> RecoveryAction {
    match state {
        DeviceState::Live => RecoveryAction::Live,
        DeviceState::Lost(loss) => {
            if recovers_from(loss.reason) {
                RecoveryAction::Rebuild
            } else {
                RecoveryAction::Unavailable
            }
        }
    }
}

/// The file window pair of one parsed instance, PS3.3 C.11.2.1.2: the
/// first Window Center and Window Width values when both parse. A missing
/// or malformed element leaves `None` and the automatic window branch
/// answers instead.
fn window_pair_of(metadata: &MetadataSet) -> Option<(f32, f32)> {
    let centre = first_decimal_of(metadata, Tag(0x0028, 0x1050))?;
    let width = first_decimal_of(metadata, Tag(0x0028, 0x1051))?;
    Some((centre, width))
}

/// The file's VOI LUT Function, PS3.3 C.11.2.1.3, one of the three tokens
/// `function_label` spells. An absent or unrecognised element leaves
/// `None` and the caller's LINEAR default holds, the function PS3.3
/// C.11.2.1.2 names when VOI LUT Function is unspecified.
fn voi_function_of(metadata: &MetadataSet) -> Option<VoiFunction> {
    let text = metadata.get(Tag(0x0028, 0x1056))?.semantic_text()?;
    let token = text.first()?.trim();
    match token {
        "LINEAR" => Some(VoiFunction::Linear),
        "LINEAR_EXACT" => Some(VoiFunction::LinearExact),
        "SIGMOID" => Some(VoiFunction::Sigmoid),
        _ => None,
    }
}

fn first_decimal_of(metadata: &MetadataSet, tag: Tag) -> Option<f32> {
    let text = metadata.get(tag)?.semantic_text()?;
    text.first()
        .and_then(|value| value.trim().parse::<f32>().ok())
}

impl ProbeRecord {
    /// The fixed record's bytes: the residency id as a `u64` at 0..8, the
    /// modality value as an `f32` at 8..12, and the patient point as three
    /// `f64` at 12..36, little-endian throughout.
    fn encode(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(36);
        out.extend_from_slice(&self.residency.to_le_bytes());
        out.extend_from_slice(&self.value.to_le_bytes());
        for axis in self.patient {
            out.extend_from_slice(&axis.to_le_bytes());
        }
        out
    }
}

/// The refused probe's fixed record, the lead ruling after slice C2b
/// review pass 1: the handle the request named as a `u64` at 0..8, the
/// refusal's code as a `u32` at 8..12, and the refusal's name as ASCII,
/// NUL-padded to 20 bytes, at 12..32, little-endian throughout. The
/// 36-byte value record and this 32-byte refusal record are told apart by
/// length, so the page can tell an absent sample, where it shows no
/// value, from a stale residency, where it discards the reply.
struct ProbeRefusal {
    residency: u64,
    refusal: VolumeRefusal,
}

impl ProbeRefusal {
    /// The refusal record's 32 bytes. The name field is 20 bytes; the
    /// longest name the probe can answer is `unknown-residency`, 17
    /// bytes, and the test pins each probe-reachable name inside it.
    fn encode(self) -> Vec<u8> {
        // `code` and `name` both take the refusal by value, so the
        // callers that need both read them off one clone, the refusal's
        // own `Clone`.
        let code = self.refusal.clone().code();
        let name = self.refusal.name();
        debug_assert!(
            name.len() <= 20,
            "the probe's refusal names fit the 20-byte field"
        );
        let mut out = Vec::with_capacity(32);
        out.extend_from_slice(&self.residency.to_le_bytes());
        out.extend_from_slice(&code.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.resize(32, 0);
        out
    }
}

/// The cursor reply's fixed header, in bytes: the source point as three
/// `f64` at 0..24 and the source's Frame of Reference UID as at most 64
/// bytes, NUL-padded, at 24..88. The 64-byte bound is PS3.5 Table 6.2-1's
/// UI maximum, the page's own `UID_MAX_CHARS`. A source without a UID, the
/// `-` or empty text, pads the field with zeros.
const CURSOR_HEADER_BYTES: usize = 88;

/// The most UID bytes the cursor header's frame field carries, PS3.5
/// Table 6.2-1.
const CURSOR_FRAME_BYTES: usize = 64;

/// One target viewport's fixed cursor record, in bytes: the target's
/// residency id as a `u64` at 0..8, the held plane's stamp mode as a
/// `u32` at 8..12, the stamp's still index as an `f64` at 12..20, the two
/// oblique angles as `f32` at 20..28, the status as a `u32` at 28..32,
/// the moved index in the page's terms as an `f64` at 32..40, the signed
/// distance in millimetres as an `f64` at 40..48, the page point as two
/// `f64` at 48..64, the threshold flag as a `u8` at 64 and the outside
/// flag as a `u8` at 65, little-endian throughout. No record carries a
/// pixel.
const CURSOR_TARGET_BYTES: usize = 68;

/// The source one cursor export names: an MPR cell's pixel or a patient
/// point a stack source produced.
enum CursorSource {
    /// The cell's held plane pixel at (`column`, `row`), whose patient
    /// point the plane equation names and whose residency carries the
    /// source UID.
    Cell {
        handle: u32,
        viewport: u32,
        column: u32,
        row: u32,
    },
    /// The point, with the source's Frame of Reference UID, `None` when
    /// the text was `-` or empty.
    Point {
        point: Pt<World>,
        frame: Option<FrameOfReferenceUid>,
    },
}

/// One target's cursor status, the record's own word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CursorStatus {
    /// The follow kept the held index, inside the dead zone or already
    /// there.
    Kept,
    /// The follow moved the plane to a whole index, named in the page's
    /// terms.
    Moved,
    /// The follow refused the edge and the plane stays where it is.
    Edge,
    /// An oblique target names no follow: `oblique_plane` is centred on
    /// the volume whatever the request.
    ObliqueFixedCentre,
    /// The source and the target hold different Frame of Reference UIDs,
    /// or the source names none, PS3.3 C.7.4.1.1.1, so nothing links.
    FrameOfReference,
    /// The held geometry, the hold or the spacing cannot locate or follow
    /// the point.
    Degenerate,
}

impl CursorStatus {
    /// The record's status word.
    const fn code(self) -> u32 {
        match self {
            Self::Kept => 0,
            Self::Moved => 1,
            Self::Edge => 2,
            Self::ObliqueFixedCentre => 3,
            Self::FrameOfReference => 4,
            Self::Degenerate => 5,
        }
    }
}

/// One target viewport's cursor answer, the fixed record's fields.
struct CursorTargetRecord {
    residency: u64,
    /// The stamp of the geometry the cell holds, the slab's still frame on
    /// a slab cell and the held plane's otherwise, in the page's terms,
    /// `None` when the cell holds neither.
    stamp: Option<PlaneStamp>,
    status: CursorStatus,
    /// The index the move names in the page's terms, 0.0 when the status
    /// names no move.
    moved_index: f64,
    /// Signed millimetres against the plane the answer names, 0.0 for a
    /// frame-of-reference or degenerate answer. A threshold, edge or
    /// outside answer draws nothing and still carries the distance, for
    /// example 16 in the k 2, z 20 row.
    distance_mm: f64,
    /// The page point of the locate, (0.0, 0.0) when there is none.
    page: [f64; 2],
    /// The distance is not within the display threshold, so the page
    /// draws nothing.
    threshold: bool,
    /// The page point is off the held image, edges included, so the page
    /// draws nothing.
    outside: bool,
}

impl CursorTargetRecord {
    /// The answer that names no move and draws nothing, for a target the
    /// frame-of-reference check or a degenerate hold refuses.
    fn refused(residency: u64, stamp: Option<PlaneStamp>, status: CursorStatus) -> Self {
        Self {
            residency,
            stamp,
            status,
            moved_index: 0.0,
            distance_mm: 0.0,
            page: [0.0; 2],
            threshold: false,
            outside: false,
        }
    }

    /// The fixed record's bytes, little-endian throughout. A stampless
    /// answer names no plane, the mode the presented event's own
    /// `NO_PLANE_MODE` spells.
    fn encode(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(CURSOR_TARGET_BYTES);
        out.extend_from_slice(&self.residency.to_le_bytes());
        let stamp = self
            .stamp
            .unwrap_or_else(|| PlaneStamp::new(NO_PLANE_MODE, 0.0, 0.0, 0.0));
        out.extend_from_slice(&stamp.mode().to_le_bytes());
        out.extend_from_slice(&stamp.index().to_le_bytes());
        out.extend_from_slice(&stamp.horizontal().to_le_bytes());
        out.extend_from_slice(&stamp.vertical().to_le_bytes());
        out.extend_from_slice(&self.status.code().to_le_bytes());
        out.extend_from_slice(&self.moved_index.to_le_bytes());
        out.extend_from_slice(&self.distance_mm.to_le_bytes());
        out.extend_from_slice(&self.page[0].to_le_bytes());
        out.extend_from_slice(&self.page[1].to_le_bytes());
        out.push(u8::from(self.threshold));
        out.push(u8::from(self.outside));
        out.resize(CURSOR_TARGET_BYTES, 0);
        out
    }
}

impl PlaneFacts {
    /// The fixed record's bytes: the residency id as a `u64` at 0..8, the
    /// viewport as a `u32` at 8..12, width and height as `u32` at 12..20,
    /// the two millimetre steps as `f64` at 20..36, the absent count as a
    /// `u32` at 36..40, the four letters as single ASCII bytes at 40..44 in
    /// left, right, top, bottom order, D9's applied window: the centre
    /// as an `f32` at 44..48, the width as an `f32` at 48..52, the VOI LUT
    /// Function wire code as a `u8` at 52, and three zero bytes at 53..56,
    /// and F-253's trailing maximum: the thickness a slab over this plane
    /// admits as an `f64` at 56..64, 0 on tier C. The maximum is the
    /// caller's, computed at read from the current state, D1 and S1's lead
    /// ruling after slice 3b review pass 6: no record stores it.
    fn encode(&self, max_thickness_mm: f64) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&self.residency.to_le_bytes());
        out.extend_from_slice(&self.viewport.to_le_bytes());
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.column_mm.to_le_bytes());
        out.extend_from_slice(&self.row_mm.to_le_bytes());
        out.extend_from_slice(&self.absent.to_le_bytes());
        for letter in self.letters {
            let bytes = letter.as_bytes();
            out.push(bytes.first().copied().unwrap_or(b'?'));
        }
        let (centre, width, function) = self
            .window
            .map(|(centre, width, function)| (centre, width, function_wire(function)))
            .unwrap_or((0.0, 0.0, 0_u32));
        out.extend_from_slice(&centre.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.push(u8::try_from(function).unwrap_or(0));
        out.extend_from_slice(&[0_u8; 3]);
        out.extend_from_slice(&max_thickness_mm.to_le_bytes());
        out
    }
}

/// One cell's held slab's facts, the `slabFacts` reply's fixed record,
/// F-253 slice 3a: the plane facts record's 64 bytes, then the sample
/// count as a `u32` at 64..68, the blend wire code as a `u32` at 68..72,
/// the step as an `f64` at 72..80, the thickness as an `f64` at 80..88 and
/// the drawn still index as an `f64` at 88..96, little-endian throughout.
/// The layout is pinned in `the_slab_facts_record_layout_is_fixed`.
#[derive(Clone, Debug, PartialEq)]
struct SlabFacts {
    /// The plane facts fields with the slab's own grid, absent column
    /// count and applied window. The trailing maximum is the read's own,
    /// never stored.
    facts: PlaneFacts,
    sample_count: u32,
    step_mm: f64,
    thickness_mm: f64,
    blend: u32,
    /// The drawn still index, read from the graph's held stamp, S3's lead
    /// ruling after slice 4 review pass 1: the caller supplies the canvas
    /// table's read of the slab row's `held_slab` tag, and the worker
    /// falls back to the request's index only when the graph names no
    /// stamp, the recovery window between a device loss and the re-show.
    index: f64,
}

impl SlabFacts {
    /// The fixed record's 96 bytes, the plane facts record's 64 then the
    /// slab's own fields. The trailing maximum is the caller's, computed
    /// at read from the current state, D1 and S1's lead ruling after
    /// slice 3b review pass 6.
    fn encode(&self, max_thickness_mm: f64) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        out.extend_from_slice(&self.facts.encode(max_thickness_mm));
        out.extend_from_slice(&self.sample_count.to_le_bytes());
        out.extend_from_slice(&self.blend.to_le_bytes());
        out.extend_from_slice(&self.step_mm.to_le_bytes());
        out.extend_from_slice(&self.thickness_mm.to_le_bytes());
        out.extend_from_slice(&self.index.to_le_bytes());
        out
    }
}

/// Advance a ticket or id counter, never through 0.
const fn next_nonzero(value: u32) -> u32 {
    if value == u32::MAX { 1 } else { value + 1 }
}

/// The geometry, extent and stamp the cursor reads on one cell, D1's lead
/// ruling after the sprint merge review, 2026-12-02: a cell that holds a
/// slab is read at the plane the slab is centred on, the slab's still
/// frame, never at a plane the cell drew earlier. An admitted slab draw
/// moves the read in step, because it writes the slab, and a refused one
/// leaves it where the last admitted draw put it. A plane-only cell is
/// read at its held plane as before, and the probe keeps its own refusal
/// on a slab cell, Q5's ruling, so this read is the cursor's alone.
struct CursorHold<'a> {
    geometry: &'a ObliquePlane,
    width: u32,
    height: u32,
    stamp: PlaneStamp,
}

/// One cell's cursor read, [`CursorHold`]'s slab-versus-plane choice, the
/// one place that choice exists.
fn cursor_hold(cell: &Cell) -> Option<CursorHold<'_>> {
    if let Some(slab) = cell.slab.as_ref() {
        return Some(CursorHold {
            geometry: &slab.centre,
            width: slab.plane.width,
            height: slab.plane.height,
            // The slab's own page fields through the one constructor the
            // draw itself used, so the stamp is the still frame the slab
            // drew under.
            stamp: PlaneStamp::new(slab.mode, slab.index, slab.horizontal, slab.vertical),
        });
    }
    let held = cell.held.as_ref()?;
    Some(CursorHold {
        geometry: &held.geometry,
        width: held.image.width,
        height: held.image.height,
        stamp: held.stamp,
    })
}

/// The held spatial index a named or acquired request carries: the named
/// planes' page index is the spatial index, and the acquired plane's page
/// index is a stack position mapped through the residency's staged
/// positions, D6's mapping. `None` names a request the volume cannot
/// hold.
fn cursor_held_index(residency: &Residency, name: PlaneName, index: u32) -> Option<u32> {
    match name {
        PlaneName::Acquired => staged_slice(&residency.stack_slice, index),
        _ => Some(index),
    }
}

/// The spatial slice one staged stack position holds, D6's mapping: the
/// residency's `stack_slice` read at the position, `None` for a position
/// the residency does not stage. `plane_draw` and the cursor share this
/// one lookup, so a change to the staged mapping cannot land in one and
/// not the other.
fn staged_slice(stack_slice: &[u32], position: u32) -> Option<u32> {
    let position = usize::try_from(position).ok()?;
    let held = *stack_slice.get(position)?;
    if held == u32::MAX { None } else { Some(held) }
}

/// The stack position whose staged slot holds spatial slice `spatial`,
/// the residency's `stack_slice` map read backwards, D6's mapping. The
/// construct refuses staged positions that are not exactly `0..slices`
/// once each, so the map is a bijection and the position always exists:
/// `None` names a defect.
fn stack_position_of_slice(stack_slice: &[u32], spatial: u32) -> Option<u32> {
    let position = stack_slice.iter().position(|held| *held == spatial)?;
    u32::try_from(position).ok()
}

/// The signed offset of `point` from the hold's plane moved to `index`,
/// read through the hold's own [`HeldPlane::offset_from_plane`], the same
/// helper `follow` compares against the dead zone. The draw distance, the
/// dead zone and the threshold therefore read one quantity, the hold's
/// own, and no product rebuilt from an index stands between them.
fn cursor_distance(hold: &HeldPlane, point: Pt<World>, index: f64) -> Option<f64> {
    let moved = HeldPlane { index, ..*hold };
    moved.offset_from_plane(point).ok()
}

thread_local! {
    static WORKER: RefCell<VolumeWorker> = RefCell::new(VolumeWorker::new());
}

fn with_worker<T>(body: impl FnOnce(&mut VolumeWorker) -> T) -> Option<T> {
    WORKER.with(|slot| {
        let Ok(mut worker) = slot.try_borrow_mut() else {
            return None;
        };
        Some(body(&mut worker))
    })
}

/// Set the slab admission's 3D-texture ceiling from the opened or rebuilt
/// device, S4's amendment to slice 4: the canvas table calls this when the
/// device opens and again after every recovery, the value the adapter's
/// `max_texture_dimension_3d` reports through the context's caps, and the
/// 256 floor stays only as the value before a device opens.
pub(crate) fn set_slab_max_from_context(max_tex_3d: u32) {
    with_worker(|worker| worker.set_slab_max_tex_3d(max_tex_3d));
}

/// The recovery install's graph half with S4's amendment folded in: the
/// recovered resources install, then the rebuilt device's own
/// 3D-texture limit sets the slab admission's ceiling again, the same set
/// the device open runs. The value is the `Recovered` caps' own, the
/// rebuilt device's report the recovery carries, N3's ruling after slice
/// 4 review pass 1, the one source the install consumes. Host-callable so
/// the recovery row drives the real site, the canvas table's install
/// being its only caller.
pub(crate) fn install_recovered_sets_slab_max(
    graph: &mut RenderGraph,
    context: &GpuContext,
    recovered: &Recovered,
) {
    graph.install_recovered(context, recovered);
    set_slab_max_from_context(recovered.caps.max_tex_3d);
}

/// The worker's slab ceiling, the canvas rows' read.
#[cfg(test)]
pub(crate) fn worker_slab_max_tex_3d() -> u32 {
    with_worker(|worker| worker.slab_max_tex_3d).unwrap_or(0)
}

/// Parse one staged body exactly as its kind names: kind 0 a raw Part 10
/// file, kind 1 a multipart WADO-RS instance body parsed through the
/// bounded `DicomwebSource` seam with the staged boundary, one part.
fn parse_body(body: &StagedBody) -> Result<ParsedDicom, VolumeRefusal> {
    match body.kind {
        0 => parse_part10(&body.bytes).map_err(|_| VolumeRefusal::Parse),
        1 => {
            let limits = SourceResponseLimits {
                encoded_body_max: usize::try_from(VOLUME_RESIDENCY_BYTES).unwrap_or(usize::MAX),
                decoded_max: usize::try_from(VOLUME_RESIDENCY_BYTES).unwrap_or(usize::MAX),
                max_parts: 1,
                max_rows: 0,
            };
            let kind = SourceResponseKind::WadoRsInstances {
                boundary: body.boundary.clone(),
            };
            match DicomwebSource.consume_borrowed(&body.bytes, &kind, &limits) {
                Ok(SourceBatch::Instances(mut instances)) => match instances.pop() {
                    Some(parsed) if instances.is_empty() => {
                        if let Some(expected) = &body.expected {
                            requested_instance_identity(parsed.object(), expected)
                                .map_err(|_| VolumeRefusal::RemoteIdentity)?;
                        }
                        Ok(parsed)
                    }
                    _ => Err(VolumeRefusal::Parse),
                },
                _ => Err(VolumeRefusal::Parse),
            }
        }
        // Stage refused every other kind, so no staged body carries one.
        _ => Err(VolumeRefusal::Parse),
    }
}

/// Refuse a multiframe source by name, PS3.3 C.7.6.6, before any
/// attribute extraction. A present NumberOfFrames of 1 is a single frame.
fn refuse_multiframe(metadata: &MetadataSet) -> Result<(), VolumeRefusal> {
    let Some(element) = metadata.get(NUMBER_OF_FRAMES) else {
        return Ok(());
    };
    let text = element.semantic_text().ok_or(VolumeRefusal::Attribute)?;
    let frames = text
        .first()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .ok_or(VolumeRefusal::Attribute)?;
    if frames > 1 {
        return Err(VolumeRefusal::Multiframe);
    }
    Ok(())
}

/// One unsigned 16-bit value out of the projected metadata.
fn unsigned_value(metadata: &MetadataSet, tag: Tag) -> Result<u16, VolumeRefusal> {
    match metadata.get(tag).map(|element| element.value()) {
        Some(MetadataValue::Unsigned16(values)) => {
            values.first().copied().ok_or(VolumeRefusal::Attribute)
        }
        _ => Err(VolumeRefusal::Attribute),
    }
}

/// `N` decimal string values out of one DS element, PS3.5 6.2.
///
/// A missing element, a wrong value count or an unparseable value refuses
/// with the attribute error a non-finite value produces in `frame_plane`,
/// so missing and malformed geometry share one named refusal. The values
/// come back as a fixed array, so no caller slices them apart.
fn fixed_decimals<const N: usize>(
    metadata: &MetadataSet,
    tag: Tag,
    malformed: ocelli_pixel::PixelError,
) -> Result<[f64; N], VolumeRefusal> {
    let refused = VolumeRefusal::Volume(VolumeError::FrameAttributes(malformed));
    let Some(element) = metadata.get(tag) else {
        return Err(refused);
    };
    let Some(text) = element.semantic_text() else {
        return Err(refused);
    };
    if text.len() != N {
        return Err(refused);
    }
    let mut values = [0.0_f64; N];
    for (slot, piece) in values.iter_mut().zip(text) {
        match piece.trim().parse::<f64>() {
            Ok(value) => *slot = value,
            Err(_) => return Err(refused),
        }
    }
    Ok(values)
}

/// One optional decimal f32, or the default PS3.3 C.11.1 gives an absent
/// rescale: slope 1, intercept 0, no transform.
fn optional_rescale(metadata: &MetadataSet, tag: Tag, default: f32) -> Result<f32, VolumeRefusal> {
    let Some(element) = metadata.get(tag) else {
        return Ok(default);
    };
    let Some(text) = element.semantic_text() else {
        return Err(VolumeRefusal::Attribute);
    };
    text.first()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .ok_or(VolumeRefusal::Attribute)
}

/// The Photometric Interpretation the layout needs, PS3.3 C.7.6.3.1.2.
fn photometric_of(metadata: &MetadataSet) -> Result<PhotometricInterpretation, VolumeRefusal> {
    let element = metadata
        .get(Tag(0x0028, 0x0004))
        .ok_or(VolumeRefusal::Attribute)?;
    let parts = element.semantic_text().ok_or(VolumeRefusal::Attribute)?;
    let code = parts
        .into_iter()
        .find(|part| !part.is_empty())
        .ok_or(VolumeRefusal::Attribute)?;
    match code {
        "MONOCHROME1" => Ok(PhotometricInterpretation::Monochrome1),
        "MONOCHROME2" => Ok(PhotometricInterpretation::Monochrome2),
        "PALETTE COLOR" => Ok(PhotometricInterpretation::PaletteColor),
        "RGB" => Ok(PhotometricInterpretation::Rgb),
        "YBR_FULL" => Ok(PhotometricInterpretation::YbrFull),
        "YBR_FULL_422" => Ok(PhotometricInterpretation::YbrFull422),
        "YBR_PARTIAL_422" => Ok(PhotometricInterpretation::YbrPartial422),
        "YBR_ICT" => Ok(PhotometricInterpretation::YbrIct),
        "YBR_RCT" => Ok(PhotometricInterpretation::YbrRct),
        _ => Err(VolumeRefusal::Attribute),
    }
}

const FRAME_OF_REFERENCE_UID: Tag = Tag(0x0020, 0x0052);

fn semantic_frame_uid(element: &MetadataElement) -> Option<&str> {
    element.semantic_text()?.into_iter().next()
}

/// Extract one instance's header-only plane record from its projection.
///
/// The geometry, the modality transform attributes and the duplicate-index
/// evidence all come from the parsed headers alone, and the attribute
/// refusals are the named ones `frame_plane` produces: a missing or
/// non-finite IPP, IOP or PixelSpacing, a zero spacing on a non-singleton
/// dimension, and a missing Frame of Reference UID.
fn plane_record(metadata: &MetadataSet) -> Result<PlaneRecord, VolumeRefusal> {
    let rows = unsigned_value(metadata, Tag(0x0028, 0x0010))?;
    let columns = unsigned_value(metadata, Tag(0x0028, 0x0011))?;
    let samples = unsigned_value(metadata, Tag(0x0028, 0x0002))?;
    let photometric = photometric_of(metadata)?;
    let planar = if samples == 3 {
        Some(match unsigned_value(metadata, Tag(0x0028, 0x0006))? {
            0 => PlanarConfiguration::Interleaved,
            1 => PlanarConfiguration::Planar,
            _ => return Err(VolumeRefusal::Attribute),
        })
    } else {
        None
    };
    let bits_allocated = unsigned_value(metadata, Tag(0x0028, 0x0100))?;
    let bits_stored = unsigned_value(metadata, Tag(0x0028, 0x0101))?;
    let high_bit = unsigned_value(metadata, Tag(0x0028, 0x0102))?;
    let representation = match unsigned_value(metadata, Tag(0x0028, 0x0103))? {
        0 => PixelRepresentation::Unsigned,
        1 => PixelRepresentation::Signed,
        _ => return Err(VolumeRefusal::Attribute),
    };
    let dimensions = ImageDimensions::new(u32::from(rows), u32::from(columns))
        .map_err(|_| VolumeRefusal::Attribute)?;
    let layout = SampleLayout::new(
        u8::try_from(samples).map_err(|_| VolumeRefusal::Attribute)?,
        photometric,
        planar,
    )
    .map_err(|_| VolumeRefusal::Attribute)?;
    let bits = StoredBits::new(
        u8::try_from(bits_allocated).map_err(|_| VolumeRefusal::Attribute)?,
        u8::try_from(bits_stored).map_err(|_| VolumeRefusal::Attribute)?,
        u8::try_from(high_bit).map_err(|_| VolumeRefusal::Attribute)?,
        representation,
    )
    .map_err(|_| VolumeRefusal::Attribute)?;
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    // PS3.3 C.7.6.2.1-1: Image Position (Patient), then Image Orientation
    // (Patient) as the row cosine triplet then the column cosine triplet,
    // and PixelSpacing as Table C.7-10 words it, the spacing between
    // adjacent rows, then the spacing between adjacent columns, the order
    // `frame_plane` keeps.
    let position = fixed_decimals::<3>(
        metadata,
        Tag(0x0020, 0x0032),
        ocelli_pixel::PixelError::InvalidImagePosition,
    )?;
    let [row0, row1, row2, col0, col1, col2] = fixed_decimals::<6>(
        metadata,
        Tag(0x0020, 0x0037),
        ocelli_pixel::PixelError::InvalidImageOrientation,
    )?;
    let spacing = fixed_decimals::<2>(
        metadata,
        Tag(0x0028, 0x0030),
        ocelli_pixel::PixelError::InvalidPixelSpacing,
    )?;
    let frame_of_reference = metadata
        .get(FRAME_OF_REFERENCE_UID)
        .and_then(semantic_frame_uid)
        .unwrap_or_default();
    let modality_lut = if metadata.get(MODALITY_LUT_SEQUENCE).is_some() {
        ModalityLutKind::Sequence
    } else {
        ModalityLutKind::Rescale
    };
    let rescale_slope = optional_rescale(metadata, Tag(0x0028, 0x1053), 1.0)?;
    let rescale_intercept = optional_rescale(metadata, Tag(0x0028, 0x1052), 0.0)?;
    let plane = frame_plane(
        position,
        [row0, row1, row2],
        [col0, col1, col2],
        spacing,
        u32::from(rows),
        u32::from(columns),
        frame_of_reference,
        &description,
    )
    .map_err(VolumeRefusal::Volume)?;
    Ok(PlaneRecord {
        frame_of_reference: FrameOfReferenceUid(frame_of_reference.to_owned()),
        plane,
        description,
        rescale_slope,
        rescale_intercept,
        modality_lut,
    })
}

/// Map the shared codec helpers' refusals onto this route's vocabulary.
fn map_codec_support(error: decode_support::SharedCodecError) -> VolumeRefusal {
    match error {
        decode_support::SharedCodecError::Attribute => VolumeRefusal::Attribute,
        decode_support::SharedCodecError::Decode | decode_support::SharedCodecError::TooLarge => {
            VolumeRefusal::Decode
        }
    }
}

/// One codec frame description out of the stored pixel description the
/// headers produced and the Pixel Data VR the parse kept, PS3.5 8.2.
fn frame_desc(
    description: &StoredPixelDescription,
    pixel_vr: VR,
) -> Result<FrameDesc, VolumeRefusal> {
    let pixel_data_vr = match pixel_vr {
        VR::OB => PixelDataVr::Ob,
        VR::OW => PixelDataVr::Ow,
        _ => return Err(VolumeRefusal::Attribute),
    };
    let representation = match description.bits.pixel_representation() {
        PixelRepresentation::Unsigned => ocelli_codec::PixelRepresentation::Unsigned,
        PixelRepresentation::Signed => ocelli_codec::PixelRepresentation::Signed,
    };
    FrameDesc::new(FrameDescInput {
        rows: u16::try_from(description.dimensions.rows()).map_err(|_| VolumeRefusal::Attribute)?,
        columns: u16::try_from(description.dimensions.columns())
            .map_err(|_| VolumeRefusal::Attribute)?,
        samples_per_pixel: u16::from(description.layout.samples_per_pixel()),
        bits_allocated: u16::from(description.bits.bits_allocated()),
        bits_stored: u16::from(description.bits.bits_stored()),
        high_bit: u16::from(description.bits.high_bit()),
        pixel_representation: representation,
        photometric_interpretation: decode_support::photometric_name(
            description.layout.photometric_interpretation(),
        )
        .to_owned(),
        pixel_data_vr,
    })
    .map_err(|_| VolumeRefusal::Attribute)
}

/// Decode one slice's frame into canonical little-endian containers
/// through the one codec edge the remote route also uses.
///
/// Every registry and native decoder emits canonical LE containers, so the
/// unpack reader always reads little-endian, the rule `remote.rs` states.
/// A native slice re-serializes the parsed value into the syntax's own
/// word order through `decode_support::cache_native_words` and reads it
/// through the registry's `RawDecoder`, which resolves an 8-bit OW pair's
/// ordering, so Explicit VR Big Endian behaves as the remote route does.
/// An encapsulated slice decodes its one frame through `Registry::decode`
/// with the frame description the headers describe.
fn decode_slice_frame(
    parsed: &ParsedDicom,
    description: &StoredPixelDescription,
    registry: Option<&Registry>,
) -> Result<Vec<u8>, VolumeRefusal> {
    let element = parsed
        .object()
        .get(decode_support::PIXEL_DATA)
        .ok_or(VolumeRefusal::Attribute)?;
    let desc = frame_desc(description, element.vr())?;
    match parsed.transfer_syntax().dispatch_path() {
        DispatchPath::Encapsulated => {
            let registry = registry.ok_or(VolumeRefusal::Decode)?;
            let uid = parsed.transfer_syntax().uid();
            let encoded = decode_support::cache_encoded_frames(parsed, 1)
                .map_err(map_codec_support)?
                .ok_or(VolumeRefusal::Decode)?;
            let range = encoded.ranges.first().ok_or(VolumeRefusal::Decode)?;
            let encoded = encoded
                .bytes
                .get(range.clone())
                .ok_or(VolumeRefusal::Decode)?;
            let mut frame = vec![0_u8; desc.output_len()];
            registry
                .decode(uid, encoded, &desc, &mut frame)
                .map_err(|_| VolumeRefusal::Decode)?;
            Ok(frame)
        }
        path => {
            let decoder = decode_support::native_decoder(path).map_err(map_codec_support)?;
            let native = decode_support::cache_native_words(
                parsed,
                decode_support::byte_order_for(path),
                usize::try_from(VOLUME_RESIDENCY_BYTES).unwrap_or(usize::MAX),
            )
            .map_err(map_codec_support)?;
            let index = decoder
                .index_native_value(&native, 1, &desc)
                .map_err(|_| VolumeRefusal::Decode)?;
            let mut frame = vec![0_u8; desc.output_len()];
            index
                .decode_frame(0, &mut frame)
                .map_err(|_| VolumeRefusal::Decode)?;
            Ok(frame)
        }
    }
}

/// Convert one slice's stored samples into the volume's voxel bytes.
///
/// The unpack reader masked every stored sample to Bits Stored and
/// sign-extended it, PS3.3 C.7.6.3, so each value is inside its kind's
/// range: an 8-bit unsigned description masks to 0..=255, a 16-bit one to
/// 0..=65535 or -32768..=32767. `std` has no `f32` to integer conversion
/// that refuses an out-of-range value, and that masked derivation is what
/// justifies the casts below, in `narrow`'s pattern. The float kind is
/// unreachable, because `assemble_planes` refuses any description whose
/// kind `VoxelKind` cannot name before this runs.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the unpack reader masked each stored sample to Bits Stored and sign-extended it, so the value is inside its kind's range and the cast is exact"
)]
fn voxel_bytes(kind: VoxelKind, stored: &[Stored]) -> Result<Vec<u8>, VolumeRefusal> {
    let mut out = Vec::new();
    match kind {
        VoxelKind::U8 => {
            out.try_reserve(stored.len())
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.push(sample.0 as u8);
            }
        }
        VoxelKind::I16 => {
            out.try_reserve(stored.len() * 2)
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.extend_from_slice(&(sample.0 as i16).to_le_bytes());
            }
        }
        VoxelKind::U16 => {
            out.try_reserve(stored.len() * 2)
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.extend_from_slice(&(sample.0 as u16).to_le_bytes());
            }
        }
        VoxelKind::F32 => return Err(VolumeRefusal::Decode),
    }
    Ok(out)
}

/// Reserve `len` bytes in linear memory and return the write address.
/// `0` means refused and no slot was created.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_alloc))]
#[must_use]
pub fn volume_alloc(len: u32) -> u32 {
    with_worker(|worker| worker.alloc(len)).unwrap_or(0)
}

/// Lifetime ticket for the outstanding allocation. `0` when there is none.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_bulk_ticket))]
#[must_use]
pub fn volume_bulk_ticket() -> u32 {
    with_worker(|worker| worker.bulk_ticket()).unwrap_or(0)
}

/// Drop the outstanding slot when `ticket` is current. A foreign ticket
/// returns 0 and leaves the slot.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_release_bulk))]
#[must_use]
pub fn volume_release_bulk(ticket: u32) -> u32 {
    let released = with_worker(|worker| worker.release_bulk(ticket)).unwrap_or(false);
    u32::from(released)
}

/// Stage the outstanding bytes as one instance of one series key.
///
/// `kind` is 0 for raw local file bytes and 1 for a multipart WADO-RS
/// instance body, whose boundary is `boundary`. `stack` is the slice's
/// position in the page's stack order, Instance Number, then file name,
/// then frame, S3's lead ruling after slice C2b review pass 2: the volume
/// route's automatic window samples the positions the stack route's own
/// rule names over this order, so the two routes pool the same slices. The
/// page half of computing the position is slice D's. Returns 1 on success
/// and 0 on a refusal, which leaves the slot in place.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_stage))]
#[must_use]
pub fn volume_stage(
    ticket: u32,
    len: u32,
    series: u32,
    instance: u32,
    stack: u32,
    kind: u32,
    boundary: &str,
) -> u32 {
    let framing = StagingFraming {
        kind,
        boundary,
        expected: None,
        local_claim: 0,
    };
    let staged = with_worker(|worker| worker.stage(ticket, len, series, instance, stack, framing))
        .unwrap_or(false);
    u32::from(staged)
}

/// Stage a remote multipart response, with a requested identity consisting of
/// study, series and SOP Instance UID separated by line feeds. A refusal
/// records its own status and keeps the write ticket for the caller.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_stage_remote))]
#[must_use]
pub fn volume_stage_remote(
    ticket: u32,
    len: u32,
    series: u32,
    instance: u32,
    stack: u32,
    boundary: &str,
    identity: &str,
) -> u32 {
    let mut parts = identity.splitn(4, '\n');
    let expected = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(study), Some(series_uid), Some(sop), None) => {
            ExpectedInstanceIdentity::try_new(study, series_uid, sop).ok()
        }
        _ => None,
    };
    let staged = with_worker(|worker| {
        let Some(expected) = expected else {
            worker.record_refusal(Some(VolumeRefusal::RemoteIdentity), None);
            return false;
        };
        let framing = StagingFraming {
            kind: 1,
            boundary,
            expected: Some(expected),
            local_claim: 0,
        };
        // A framing or ticket refusal belongs to this request. Stage can
        // override this default when it checks a cohort or its budget.
        worker.record_refusal(Some(VolumeRefusal::Parse), None);
        worker.stage(ticket, len, series, instance, stack, framing)
    })
    .unwrap_or(false);
    u32::from(staged)
}

/// Discard only the pending remote bodies for this series cohort.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_discard_remote_stage))]
#[must_use]
pub fn volume_discard_remote_stage(series: u32) -> u32 {
    u32::from(with_worker(|worker| worker.discard_remote_stage(series)).unwrap_or(false))
}

/// Construct the staged set of one series key and add the calling
/// viewport's hold on the residency.
///
/// Returns the residency handle, or 0 on a refusal, which lands a refused
/// event on the ring and leaves the resident state untouched: the victims
/// are chosen before anything is removed, so the refused event is the only
/// event a refusal lands.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_construct))]
#[must_use]
pub fn volume_construct(series: u32, viewport: u32) -> u32 {
    with_worker(|worker| worker.construct_or_refuse(series, viewport)).unwrap_or(0)
}

/// Release one viewport's hold on one series' residency. Returns 1 when a
/// hold was released, 0 when there was nothing to release.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_release))]
#[must_use]
pub fn volume_release(series: u32, viewport: u32) -> u32 {
    let released = with_worker(|worker| worker.release(series, viewport)).unwrap_or(false);
    u32::from(released)
}

/// One residency's extents as columns, rows and slices, D8's reply the
/// construct status carries: a named plane's still index runs over that
/// plane's own axis, the 2026-11-24 ruling on `named_plane`, and the page
/// learns each axis's extent from the construct reply. An unknown handle
/// answers no extents.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_extents))]
#[must_use]
pub fn volume_extents(handle: u32) -> Vec<u32> {
    with_worker(|worker| worker.extents(handle)).unwrap_or_default()
}

/// One series' residency handle, S2's reply the conformed contract's
/// plane, window and probe messages resolve: those messages carry
/// `series`, and the worker names the volume they ask for from it. An
/// unknown series answers 0.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_residency))]
#[must_use]
pub fn volume_residency(series: u32) -> u32 {
    with_worker(|worker| worker.residency_of_series(series)).unwrap_or(0)
}

/// The code of the refusal the most recent construct, plane or window call
/// answered, 0 after a call that drew, S3: the ring drains once per
/// animation frame, never after each message, so a refusal reply names
/// itself from this record instead of reading a refused ring event.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_refusal_code))]
#[must_use]
pub fn volume_refusal_code() -> u32 {
    with_worker(|worker| worker.refusal_code()).unwrap_or(0)
}

/// The maximum the most recent slab refusal carries in its own field, the
/// value the refusal record names, D1 and S1's lead ruling after slice 3b
/// review pass 6. Its lifetime is exactly [`volume_refusal_code`]'s
/// record's, S1's lead ruling after slice 3b review pass 7: a slab refusal
/// whose frame resolved sets it, and an admitted request, a slab refusal
/// whose frame did not resolve, and any other refusal clear it. The reply
/// then keeps the drawn record's read. The value is never written into
/// the cell, whose reads compute from the current state.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_refusal_max))]
#[must_use]
pub fn volume_refusal_max() -> Option<f64> {
    with_worker(|worker| worker.slab_refusal_max).unwrap_or(None)
}

/// Header plus pending events, already copied out of the ring. There is no
/// `ring_ptr`. A pointer would be a view over linear memory.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_drain_events))]
#[must_use]
pub fn volume_drain_events() -> Vec<u8> {
    let capacity = usize::try_from(RING_CAPACITY).unwrap_or(0);
    let mut out =
        vec![0_u8; EVENT_HEADER_BYTES.saturating_add(capacity.saturating_mul(EVENT_STRIDE))];
    let copied = with_worker(|worker| worker.drain_events(&mut out)).unwrap_or(0);
    out.truncate(copied);
    out
}

/// Copy test bytes into the outstanding allocation. Wasm writes the same
/// bytes through the address `volume_alloc` returned, which a native test
/// has no view of, so the native tests copy through this seam instead.
#[cfg(test)]
fn volume_write_bulk(ticket: u32, bytes: &[u8]) -> bool {
    with_worker(|worker| worker.write_bulk(ticket, bytes)).unwrap_or(false)
}

/// Request one plane of the residency `handle` for one cell: mode 0
/// acquired, 1 axial, 2 sagittal, 3 coronal, 4 oblique, the still index or
/// the two oblique angles in degrees as `f64`. Returns 1 on a drawn plane
/// and 0 on a refusal, which lands a refused event carrying the refusal
/// code and the residency id, and keeps the cell's last drawn plane. The
/// facts reply rides `volume_facts`.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_plane))]
#[must_use]
pub fn volume_plane(
    handle: u32,
    viewport: u32,
    mode: u32,
    index: f64,
    horizontal: f64,
    vertical: f64,
) -> u32 {
    let drawn = with_worker(|worker| {
        let outcome = worker.plane(handle, viewport, mode, index, horizontal, vertical);
        let ok = outcome.is_ok();
        worker.record_refusal(outcome.err(), None);
        ok
    })
    .unwrap_or(false);
    u32::from(drawn)
}

/// Draw one thick slab into one MPR cell, F-253 slice 3a: the thickness in
/// millimetres, never derived from `SpacingBetweenSlices` or
/// `SliceThickness`, and the blend wire code, 0 composite, 1 MIP, 2 MinIP,
/// 3 average, the shader's own codes. The admission runs every ceiling
/// before anything allocates, the sample grid is computed in the worker's
/// linear memory from the resident volume, and the refusal is recorded for
/// `volume_refusal_code`, its own maximum beside it for
/// `volume_refusal_max`, never written into the cell. A thickness of
/// exactly 0 refuses here by name, AC14 as ruled after slice 3a review
/// pass 1: the page sends `plane` at 0 and never `slab`, Q1's ruling, the
/// plane draw being the page's own choice at thickness 0. The GPU upload
/// and draw are slice 4's seam. Returns 1 on an admitted request and 0 on
/// a refusal, which keeps the cell's drawn record.
// The message's own eight fields, the plane export's shape with the
// thickness and the blend added.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_slab))]
#[must_use]
pub fn volume_slab(
    handle: u32,
    viewport: u32,
    mode: u32,
    index: f64,
    horizontal: f64,
    vertical: f64,
    thickness_mm: f64,
    blend: u32,
) -> u32 {
    let drawn = with_worker(|worker| {
        let outcome = worker.slab(
            handle,
            viewport,
            mode,
            index,
            horizontal,
            vertical,
            thickness_mm,
            blend,
        );
        let ok = outcome.is_ok();
        // The refused request's own maximum rides the error out, S1's lead
        // ruling after slice 3b review pass 7, and `record_refusal` writes
        // it beside the refusal code, so the two records share one
        // lifetime: a slab refusal whose frame resolved sets both, and an
        // admitted request, a refusal whose frame did not resolve, and any
        // other refusal clear both.
        let (refusal, slab_max) = match outcome.err() {
            Some((refusal, _, slab_max)) => (Some(refusal), slab_max),
            None => (None, None),
        };
        worker.record_refusal(refusal, slab_max);
        ok
    })
    .unwrap_or(false);
    u32::from(drawn)
}

/// One cell's held slab's facts, the `slabFacts` reply's fixed 96-byte
/// record, F-253 slice 3a: the plane facts fields with the slab's grid,
/// absent column count, applied window and reported maximum, then the
/// sample count, the blend wire code, the step, the thickness and the
/// drawn still index. Empty when the cell holds no slab. The drawn index
/// is the graph's held stamp's own, read off the canvas table's slab row,
/// S3's lead ruling after slice 4 review pass 1, the request's index only
/// when the graph names no stamp, the recovery window.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_slab_facts))]
#[must_use]
pub fn volume_slab_facts(viewport: u32) -> Vec<u8> {
    #[cfg(target_arch = "wasm32")]
    let drawn_index = crate::canvas::volume_held_slab_index(viewport);
    #[cfg(not(target_arch = "wasm32"))]
    let drawn_index = None;
    with_worker(|worker| worker.slab_facts(viewport, drawn_index))
        .unwrap_or(None)
        .unwrap_or_default()
}

/// Set one cell's window without a re-reslice: the numeric centre, width,
/// invert flag and VOI LUT Function, wire code 0 LINEAR, 1 LINEAR_EXACT,
/// 2 SIGMOID. On tiers A and B the uniform updates through `set_voi` and
/// redraws on the next tick; on tier C the slot's presentation rebuilds
/// and the held plane re-presents. Returns 1 on an updated window and 0 on
/// a refusal, which keeps the last drawn plane.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_window))]
#[must_use]
pub fn volume_window(
    handle: u32,
    viewport: u32,
    centre: f64,
    width: f64,
    invert: u32,
    function: u32,
) -> u32 {
    let updated = with_worker(|worker| {
        let outcome = worker.window(handle, viewport, centre, width, invert, function);
        let ok = outcome.is_ok();
        worker.record_refusal(outcome.err(), None);
        ok
    })
    .unwrap_or(false);
    u32::from(updated)
}

/// Probe one pixel of the cell's held plane, AC8: the modality value, the
/// series' `ModalityTransform` applied once, and the patient point of the
/// plane pixel from the plane equation, PS3.3 C.7.6.2.1-1 and C.11.1. The
/// reply is the fixed 36-byte record; a refused probe answers the fixed
/// 32-byte refusal record carrying the refusal's code, its name and the
/// residency id the request named, the lead ruling after slice C2b review
/// pass 1, and is empty only when the worker itself is unreachable. One
/// value and one patient point, never a pixel buffer.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_probe))]
#[must_use]
pub fn volume_probe(handle: u32, viewport: u32, column: u32, row: u32) -> Vec<u8> {
    match with_worker(|worker| worker.probe(handle, viewport, column, row)) {
        Some(Ok(record)) => record,
        Some(Err(refusal)) => ProbeRefusal {
            residency: u64::from(handle),
            refusal,
        }
        .encode(),
        None => Vec::new(),
    }
}

/// The cursor from an MPR source pixel: the patient point of the cell's
/// held plane pixel, or on a slab cell the slab's centre plane's pixel,
/// its residency's Frame of Reference UID, and one
/// fixed answer per target viewport. The reply is the fixed 88-byte
/// header plus one fixed 68-byte record per target, and a refused call is
/// the probe refusal's own 32-byte record. One patient point and one UID,
/// never a pixel buffer, and the call lands no ring event.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_cursor_cell))]
#[must_use]
pub fn volume_cursor_cell(
    handle: u32,
    viewport: u32,
    column: u32,
    row: u32,
    targets: &[u32],
) -> Vec<u8> {
    match with_worker(|worker| {
        worker.cursor(
            CursorSource::Cell {
                handle,
                viewport,
                column,
                row,
            },
            targets,
        )
    }) {
        Some(Ok(record)) => record,
        Some(Err(refusal)) => ProbeRefusal {
            residency: u64::from(handle),
            refusal,
        }
        .encode(),
        None => Vec::new(),
    }
}

/// The cursor from a patient point a stack source produced, with the
/// source's Frame of Reference UID as text, `-` when missing. The reply
/// is the fixed 88-byte header plus one fixed 68-byte record per target,
/// and a refused call is the probe refusal's own 32-byte record, the
/// residency field 0 because a point source names no handle. A frame text
/// longer than the 64 bytes PS3.5 Table 6.2-1 allows a UI is refused
/// `cursor-uid-too-long` rather than truncated into a different UID.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_cursor_point))]
#[must_use]
pub fn volume_cursor_point(x: f64, y: f64, z: f64, frame: &str, targets: &[u32]) -> Vec<u8> {
    // The stack route's missing-UID spellings are `-` and the empty text,
    // and `None` links nothing, PS3.3 C.7.4.1.1.1.
    let frame = match frame {
        "-" | "" => None,
        text => {
            if text.len() > CURSOR_FRAME_BYTES {
                return ProbeRefusal {
                    residency: 0,
                    refusal: VolumeRefusal::CursorFrameTooLong,
                }
                .encode();
            }
            Some(FrameOfReferenceUid(text.to_string()))
        }
    };
    match with_worker(|worker| {
        worker.cursor(
            CursorSource::Point {
                point: Pt::<World>::new(x, y, z),
                frame,
            },
            targets,
        )
    }) {
        Some(Ok(record)) => record,
        Some(Err(refusal)) => ProbeRefusal {
            residency: 0,
            refusal,
        }
        .encode(),
        None => Vec::new(),
    }
}

/// One cell's last plane's facts, the post-pass's own spacing from the
/// plane and the edge letters from its own cosines, PS3.3 C.7.6.2.1-1 and
/// C.7.6.1.1.1. The fixed 44-byte record, empty when the cell holds no
/// plane.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_facts))]
#[must_use]
pub fn volume_facts(viewport: u32) -> Vec<u8> {
    with_worker(|worker| worker.facts(viewport))
        .unwrap_or(None)
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// The canvas table's graph-side volume row, host-compiled so the native tests
// drive the exact functions the wasm32 canvas paths call. The surface half of
// these paths stays in the canvas module, because the browser type is named
// there and nowhere else.
// ---------------------------------------------------------------------------

/// The volume row's pass: one stack pass with the neutral VOI, the pass
/// `show_plane`'s chain overwrites when the first draw needs it, and the
/// route the canvas table registered rows with before the stored ruling.
fn volume_row_pass() -> Pass {
    Pass::Stack(StackPass {
        voi: VoiParams {
            center: 0.0,
            width: 1.0,
            slope: 1.0,
            intercept: 0.0,
            ymin: 0.0,
            ymax: 255.0,
            fn_kind: 0,
            invert: 0,
        },
        blend: BlendMode::Composite,
    })
}

/// The placeholder target view a volume row registers and rebinds with: one
/// 1 by 1 render-attachment texture in the graph's colour format, the
/// stand-in for the surface texture the row draws into until its first
/// frame, and the view `bind_surface_configured` and the re-show replace.
pub(crate) fn placeholder_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli canvas placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    target.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Register one canvas-table row at `extent`, the attach path's
/// registration, D1's ruling after slice C2b review pass 2: the row
/// registers as a stored texture, so `show_ortho`'s upload finds a stored
/// extent and the volume plane draws, and the recovery's `rebind_stored`
/// finds the row it recreates.
///
/// # Errors
///
/// The registration refusal's own text, the same error the graph's
/// registration answers.
pub(crate) fn register_volume_row(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    extent: (u32, u32),
) -> Result<ViewportId, String> {
    let target = placeholder_target(context.device(), graph.color_format());
    graph
        .register_stored(
            context,
            adapter,
            target,
            extent.0,
            extent.1,
            volume_row_pass(),
            StoredRoute::PreApplied,
        )
        .map_err(|error| error.to_string())
}

/// The slab row's pass payload, the cell's second render row: the neutral
/// window the registration compiles, the chain `set_voi` replaces at the
/// draw, and composite, the blend `show_slab` stages beside the image.
fn slab_row_pass() -> Pass {
    Pass::Slab(ocelli_render::SlabPass {
        voi: VoiParams {
            center: 0.0,
            width: 1.0,
            slope: 1.0,
            intercept: 0.0,
            ymin: 0.0,
            ymax: 255.0,
            fn_kind: 0,
            invert: 0,
        },
        blend: BlendMode::Composite,
    })
}

/// The placeholder source view a slab row registers and rebinds with: one
/// 1 by 1 samplable texture, the stand-in for the sample source the slab
/// pass never reads, its value and mask textures being its own staging,
/// `stage_slab`'s bind groups. The slot's source is never bound by the
/// slab pipeline, so the placeholder only satisfies the slot's shape.
/// The descriptor is canvas.rs's `placeholder_source_view`, the one copy
/// N2's ruling after slice 4 review pass 1 names, which the wasm32 build
/// reaches directly. The host keeps its own body, the canvas module
/// compiling only for wasm32 and the host GPU rows registering real slab
/// rows, so the two bodies are the module gate's, never a second
/// descriptor in one build.
pub(crate) fn placeholder_source(device: &wgpu::Device) -> wgpu::TextureView {
    #[cfg(target_arch = "wasm32")]
    return crate::canvas::placeholder_source_view(device);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let source = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli slab row placeholder source"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        source.create_view(&wgpu::TextureViewDescriptor::default())
    }
}

/// Register one cell's slab row, the canvas table's call at the cell's
/// first slab request, AC15: the row registers with `Pass::Slab` through
/// `register`, the plan's own seam, over a placeholder target and source,
/// because the slab row owns no stored texture, its samples staging beside
/// the draw, and the recovery's `rebind` therefore accepts it where the
/// plane row's `rebind_stored` runs. The caller tracks the answer beside
/// the plane row's id in the canvas table and never calls again for the
/// cell, so one registration is one row, the reuse the table's own check.
///
/// # Errors
///
/// [`VolumeRefusal::SlabCapacity`] when the graph has no free slot, the
/// ruling on Q3, and the graph refusal's own text otherwise.
pub(crate) fn register_volume_slab_row(
    graph: &mut RenderGraph,
    context: &GpuContext,
) -> Result<ViewportId, VolumeRefusal> {
    let target = placeholder_target(context.device(), graph.color_format());
    let source = placeholder_source(context.device());
    graph
        .register(
            context,
            target,
            source,
            slab_row_pass(),
            StoredRoute::PreApplied,
        )
        .map_err(|error| match error {
            ocelli_render::GraphError::CapacityExhausted => VolumeRefusal::SlabCapacity,
            other => VolumeRefusal::Graph(other.to_string()),
        })
}

/// Recreate one stored row's GPU slot after `install_recovered`, the
/// recovery re-attach's graph half, D1's ruling: the rebind goes through
/// `rebind_stored`, because `rebind` refuses
/// [`ocelli_render::GraphError::StoredNeedsRebind`] for every viewport that
/// owns a stored texture, which is the first GPU cell that ever drew, the
/// case recovery exists for. `rebind_stored` leaves the caller to upload
/// again, and `reshow_gpu`'s `show_ortho` is that upload.
///
/// # Errors
///
/// The rebind refusal's own text, the same error the graph's rebind
/// answers.
pub(crate) fn rebind_volume_row(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    id: ViewportId,
) -> Result<(), String> {
    let target = placeholder_target(context.device(), graph.color_format());
    graph
        .rebind_stored(context, adapter, id, target)
        .map_err(|error| error.to_string())
}

/// Whether one tick's outcome drew this viewport's frame, S1's ruling after
/// slice C2b review pass 2: a presented event is pushed only when the tick
/// reports a drawn frame. `Submitted` alone is not enough, because a dirty
/// surface viewport whose surface yields no texture keeps its dirt while
/// other viewports submit, so the decision also reads the viewport's own
/// dirt: a drawn frame cleared it. A lost device, an undrawn tick and an
/// unavailable pass all answer false.
pub(crate) fn tick_presented(graph: &RenderGraph, id: ViewportId, outcome: FrameOutcome) -> bool {
    if !matches!(outcome, FrameOutcome::Submitted { .. }) {
        return false;
    }
    // A drawn frame cleared this viewport's dirt. A dirty surface viewport
    // whose surface yielded no texture keeps its dirt while other viewports
    // submit, so `Submitted` alone does not name this viewport's frame.
    graph.dirty(id).is_ok_and(|dirty| !dirty.any())
}

/// One render-graph error as the graph refusal it is, the name and
/// code the status reply and the ring carry, review D4's own arm.
/// Host-compiled, so the shared draw-order functions map the same errors
/// the wasm32 glue does, S1's lead ruling after slice 4 review pass 2.
pub(crate) fn graph_refusal<E: core::fmt::Display>(error: E) -> VolumeRefusal {
    VolumeRefusal::Graph(error.to_string())
}

/// The slab draw's order, one host-compiled function the wasm32 glue
/// calls and the GPU rows call, S1's lead ruling after slice 4 review
/// pass 2, so the rows stop replaying it. D2's lead ruling after the
/// same pass: the request's camera reaches the graph only when its
/// draw is admitted. `set_voi` with the cell's chain runs first, the
/// admission `show_slab` stages beside the stamp, and only a successful
/// staging is followed by `set_view` with the request's camera, so a
/// refused request leaves the held binding its own camera and the
/// canvas keeps showing the held slab at the held geometry. One tick
/// follows, and the tick's record is the identity the graph holds, read
/// inside the closure, under this draw attempt's nonce, the plane
/// path's shape. The answer says whether the tick drew this viewport's
/// frame.
#[allow(
    clippy::too_many_arguments,
    reason = "the order's own inputs ride together, the graph, its context and adapter, the image and its identity, the chain, camera and nonce, and splitting them into a struct would move the one order onto a type with one caller per target"
)]
fn draw_slab_order(
    graph: &mut RenderGraph,
    ctx: &GpuContext,
    adapter: &ResolvedAdapter,
    id: ViewportId,
    image: &SlabImage,
    blend: BlendMode,
    stamp: PlaneStamp,
    voi: Option<&LutChain>,
    camera: [f32; 16],
    dpr: f64,
    draw: u64,
) -> Result<bool, VolumeRefusal> {
    if let Some(chain) = voi {
        graph.set_voi(ctx, id, chain).map_err(graph_refusal)?;
    }
    // The admission: the staging refuses before any camera is written,
    // D2's lead ruling after slice 4 review pass 2.
    graph
        .show_slab(ctx, adapter, id, image, blend, Some(stamp))
        .map_err(map_slab)?;
    graph
        .set_view(ctx, id, camera, dpr)
        .map_err(graph_refusal)?;
    let outcome = graph.tick(ctx);
    if outcome == FrameOutcome::DeviceLost {
        return Err(VolumeRefusal::DeviceLost);
    }
    let presented = tick_presented(graph, id, outcome);
    if presented {
        let held = held_frame(graph, id);
        if let Some(stamp) = held.stamp {
            record_graph_drawn(draw, stamp, held.slab_thickness);
        }
    }
    Ok(presented)
}

/// The plane draw's order, the twin of [`draw_slab_order`]: one
/// host-compiled function the wasm32 glue calls and the GPU rows call,
/// S1's lead ruling after slice 4 review pass 2, so the rows stop
/// replaying it. `set_voi` when the prepare's chain is named, the
/// `show_ortho` admission, the fitted camera, one tick, and the tick's
/// record is the identity the graph holds, read inside the closure, under
/// this draw attempt's nonce, D2's lead ruling after slice D review pass
/// 9. The admission runs before the camera, D1's lead ruling after slice
/// 4 review pass 3, the rule pass 2 set for the slab path: a request's
/// camera reaches the graph only when its draw is admitted, so a refused
/// plane leaves the held plane at the held geometry, AC12, the tick's
/// pixels the held ones. The answer says whether the tick drew this
/// viewport's frame.
#[allow(
    clippy::too_many_arguments,
    reason = "the order's own inputs ride together, the graph, its context and adapter, the image and its identity, the chain, camera and nonce, and splitting them into a struct would move the one order onto a type with one caller per target"
)]
fn draw_plane_order(
    graph: &mut RenderGraph,
    ctx: &GpuContext,
    adapter: &ResolvedAdapter,
    id: ViewportId,
    image: &OrthoImage,
    background: Background,
    voi: Option<&LutChain>,
    camera: [f32; 16],
    dpr: f64,
    draw: u64,
    stamp: PlaneStamp,
) -> Result<bool, VolumeRefusal> {
    if let Some(chain) = voi {
        graph.set_voi(ctx, id, chain).map_err(graph_refusal)?;
    }
    // The admission: the staging refuses before any camera is written,
    // D1's lead ruling after slice 4 review pass 3, the rule pass 2 set
    // for the slab path. `upload_stored_present` writes the stored and
    // data lanes only, so a refusal here leaves the camera lane the held
    // draw's own.
    graph
        .show_ortho(ctx, adapter, id, image, background, Some(stamp))
        .map_err(map_ortho)?;
    graph
        .set_view(ctx, id, camera, dpr)
        .map_err(graph_refusal)?;
    let outcome = graph.tick(ctx);
    if outcome == FrameOutcome::DeviceLost {
        return Err(VolumeRefusal::DeviceLost);
    }
    let presented = tick_presented(graph, id, outcome);
    if presented {
        let held = held_frame(graph, id);
        if let Some(stamp) = held.stamp {
            record_graph_drawn(draw, stamp, held.slab_thickness);
        }
    }
    Ok(presented)
}

/// The blend change's graph half, S1's lead ruling after slice 4 review
/// pass 2: one host-compiled function the wasm32 glue calls and the S4
/// row calls, so the row stops replaying it. `set_slab_blend` retags the
/// held slab's blend, one tick draws it, and the answer is whether the
/// tick drew this viewport's frame beside the graph's own held identity
/// read after it, never the request.
fn blend_row_tick(
    graph: &mut RenderGraph,
    ctx: &GpuContext,
    id: ViewportId,
    blend: BlendMode,
) -> Result<(bool, GpuFrame), VolumeRefusal> {
    graph.set_slab_blend(id, blend).map_err(map_slab)?;
    let outcome = graph.tick(ctx);
    if outcome == FrameOutcome::DeviceLost {
        return Err(VolumeRefusal::DeviceLost);
    }
    let drew = tick_presented(graph, id, outcome);
    let report = if drew {
        held_frame(graph, id)
    } else {
        GpuFrame {
            stamp: None,
            slab_thickness: None,
        }
    };
    Ok((drew, report))
}

/// The tier C resize's publication decision, D3's ruling after slice C2b
/// review pass 2: the canvas bitmap resize clears the 2d bitmap, so a
/// publication still holding the attach extent's image data refuses the
/// blit with `Raster(Length)` and leaves the canvas cleared. The
/// publication rebuilds its image data at the new extent before the blit,
/// and only then: a resize that keeps the extent, an idempotent repeat,
/// rebuilds nothing.
///
/// The answer is the extent to rebuild at, or `None` to keep the
/// publication as it is.
pub(crate) fn publication_rebuild_extent(
    recorded: Option<[u32; 2]>,
    extent: [u32; 2],
) -> Option<[u32; 2]> {
    if recorded == Some(extent) {
        return None;
    }
    Some(extent)
}

/// The graph's own held identity after one tick, D1's pass 10 ruling
/// with F-253 slice 3b's thickness added: the plane the row holds, or,
/// on the row a slab's surface is moved to, the slab's stamp and the
/// drawn thickness, read from the graph's `held_slab` after the tick,
/// never from the request. The plane row never names a slab, so its
/// thickness is `None` and the payload writes 0.0. Host-compiled and
/// host-callable, S4's lead ruling after slice 3b review pass 1: the row
/// drives the choice against a real staged slab, and the wasm32 glue only
/// calls it with the tick's own graph and id, so the request the cell
/// holds has no path into this function at all.
fn held_frame(graph: &RenderGraph, id: ViewportId) -> GpuFrame {
    if let Some(stamp) = graph.held_plane(id) {
        return GpuFrame {
            stamp: Some(stamp),
            slab_thickness: None,
        };
    }
    let slab = graph.held_slab(id);
    GpuFrame {
        stamp: slab.map(ocelli_render::graph::SlabTag::plane),
        slab_thickness: slab.map(ocelli_render::graph::SlabTag::thickness_mm),
    }
}

// ---------------------------------------------------------------------------
// The wasm32-only canvas edge: the OffscreenCanvas binds, the GPU plane
// draw through the canvas table's graph, and the recovery driver. Everything
// above this line is host-compiled and native-testable; nothing below
// compiles on the host, and the real-device path is open evidence, AC11,
// AC12 and AC22.
// ---------------------------------------------------------------------------
#[cfg(target_arch = "wasm32")]
mod glue {
    use super::{
        CAPACITY, CellWindow, DrawnFrame, ModalityTransform, PhotometricInterpretation, PlaneStamp,
        RecoveryAction, RecoveryStep, SlabReshowStep, TierCResizeStep, VolumeRefusal,
        blend_row_tick, chain_of, draw_plane_order, draw_slab_order, graph_refusal,
        recovery_action, recovery_steps, reshow_failure_arm, resize_scale_refusal,
        resize_surface_refusal, slab_reshow_steps, tier_c_extent_refusal, tier_c_resize_steps,
        with_worker,
    };
    use js_sys::Uint8ClampedArray;
    use ocelli_pixel::LutChain;
    use ocelli_render::{Background, DeviceState, FrameOutcome};
    use ocelli_volume::OrthoImage;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::wasm_bindgen;
    use web_sys::{ImageData, OffscreenCanvas, OffscreenCanvasRenderingContext2d};

    /// One worker call with the String error the async exports answer in,
    /// the named refusal's own word.
    fn worker_result<T>(
        body: impl FnOnce(&mut super::VolumeWorker) -> Result<T, VolumeRefusal>,
    ) -> Result<T, String> {
        match with_worker(body) {
            Some(Ok(value)) => Ok(value),
            Some(Err(error)) => Err(error.name().to_owned()),
            None => Err("the volume worker is busy".to_owned()),
        }
    }

    fn refusal_string(error: VolumeRefusal) -> String {
        error.name().to_owned()
    }

    fn resize_ray_canvas(
        viewport: u32,
        canvas: &OffscreenCanvas,
        [width, height, dpr]: [f64; 3],
        extent: (u32, u32),
        handle: u32,
        request: [f64; 5],
    ) -> Result<(), String> {
        if device_lost() {
            return Err(refusal_string(VolumeRefusal::DeviceLost));
        }
        let target = [extent.0, extent.1];
        let configure = |width, height, dpr| {
            crate::canvas::resize_offscreen_canvas_checked(viewport, canvas, width, height, dpr)
                .map_err(resize_surface_refusal)
        };
        with_worker(|worker| {
            let index = worker.cell_index(viewport).map_err(refusal_string)?;
            let cell = worker
                .cells
                .get(index)
                .and_then(Option::as_ref)
                .ok_or_else(|| refusal_string(VolumeRefusal::NoCell))?;
            let (old_width, old_height, old_dpr) = (cell.css_width, cell.css_height, cell.dpr);
            if worker.gpu_extent(viewport) == Some(extent)
                && crate::canvas::with_volume_named_row(
                    viewport,
                    crate::surface_state::SurfaceRow::Ray,
                    |graph, _ctx, _adapter, row| Ok(graph.volume_ray_surface_settled(row, target)),
                )
                .map_err(refusal_string)?
            {
                return worker
                    .resize_cell(viewport, width, height, dpr)
                    .map_err(refusal_string);
            }
            worker
                .preflight_ray_resize(viewport, target)
                .map_err(refusal_string)?;
            configure(width, height, dpr)?;
            worker
                .resize_cell(viewport, width, height, dpr)
                .map_err(refusal_string)?;
            let drawn = worker.reshow_ray(viewport, handle, request);
            if drawn.is_err() {
                // A valid extent can still fail to acquire or publish. Restore
                // the old box even on device loss so recovery fits the last
                // applied camera. A live device can redraw that bitmap now.
                worker
                    .resize_cell(viewport, old_width, old_height, old_dpr)
                    .map_err(refusal_string)?;
                if !device_lost() && configure(old_width, old_height, old_dpr).is_ok() {
                    let _ = worker.reshow_ray(viewport, handle, request);
                }
            }
            drawn.map_err(refusal_string)
        })
        .ok_or_else(|| "the volume worker is busy".to_owned())?
    }

    /// One recovery step's plane re-show, the Reshow step's own path and
    /// the slab step's fallback, AC18: the entry's plane re-resolves and
    /// draws, and the presented event follows a tick that drew this
    /// viewport's frame, S1's ruling. A tier C re-show's blit drew, and
    /// its event names the held plane's own stamp, the plane the slot
    /// presented, D1's pass 10 ruling. A GPU re-show's tick answers, and
    /// its report is the graph's own held identity read inside the tick's
    /// closure.
    ///
    /// # Errors
    ///
    /// The re-show's own error text.
    async fn reshow_plane_step(entry: &super::ReshowEntry) -> Result<(), String> {
        let draw = with_worker(|worker| worker.reshow_draw(entry));
        match draw {
            Some(Ok(draw)) => {
                let (drew, report) = if draw.cpu {
                    let bytes = with_worker(|worker| Some(worker.cpu_bytes(draw.viewport)))
                        .unwrap_or(None)
                        .unwrap_or_default();
                    blit(draw.viewport, &bytes).map_err(refusal_string)?;
                    (
                        true,
                        super::GpuFrame {
                            stamp: Some(draw.stamp),
                            slab_thickness: None,
                        },
                    )
                } else {
                    reshow_gpu(&draw).await.map_err(refusal_string)?
                };
                if drew {
                    // The re-show redrew the cell's own held plane, and the
                    // event names that plane, routed through the one push
                    // decision every drawn frame shares, S1's pass 10
                    // ruling.
                    with_worker(|worker| {
                        let frame = if draw.cpu {
                            DrawnFrame::Slot(draw.stamp)
                        } else {
                            DrawnFrame::Gpu(report)
                        };
                        worker.report_redraw(draw.viewport, draw.residency, frame);
                    });
                }
                Ok(())
            }
            _ => Err("a re-show entry refused, the cell keeps its last plane".to_owned()),
        }
    }

    /// One tier C cell's retained publication: the 2d context, the image
    /// and its clamped pixels, the blit target the presented bytes copy
    /// into. One per cell, never one shared slot, AC13.
    struct Publication {
        context: OffscreenCanvasRenderingContext2d,
        image: ImageData,
        pixels: Uint8ClampedArray,
        extent: [u32; 2],
    }

    thread_local! {
        static PUBLICATIONS: std::cell::RefCell<Vec<Option<Publication>>> =
            std::cell::RefCell::new((0..CAPACITY).map(|_| None).collect());
    }

    /// Resolve the tier once at startup and bind the cell's canvas: tier C
    /// holds the canvas in the worker's own publication table and binds a
    /// CPU slot, tiers A and B attach through the canvas table and bind a
    /// GPU cell, whose canvas the worker retains for the recovery driver's
    /// re-attach, AC22. Returns 1 for a GPU surface and 0 for tier C, so
    /// the message layer knows which path the cell draws on.
    ///
    /// # Errors
    ///
    /// A named [`VolumeRefusal`] for a refused bind: the bind's own guards
    /// name themselves, and every canvas-table rejection answers
    /// `device-open`, review pass 3 D2.
    #[wasm_bindgen(js_name = attachVolumeCanvas)]
    pub async fn attach_volume_canvas(
        viewport: u32,
        canvas: OffscreenCanvas,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<u32, String> {
        let tier = crate::canvas::resolved_tier().await;
        if tier == "C" {
            let extent = ocelli_render::device_extent(css_width, css_height, dpr)
                .map_err(|error| error.to_string())?;
            canvas.set_width(extent.0);
            canvas.set_height(extent.1);
            bind_cpu(viewport, css_width, css_height, dpr)?;
            retain(viewport, &canvas, [extent.0, extent.1])?;
            Ok(0)
        } else {
            // Review N3: the bind's own guards run before any canvas-table
            // change, so a refused bind, the ninth cell or a double bind,
            // replaces no surface.
            worker_result(|worker| worker.ensure_gpu_bindable(viewport))?;
            crate::canvas::attach_offscreen_canvas(
                viewport,
                canvas.clone(),
                css_width,
                css_height,
                dpr,
            )
            .await
            // D2, review pass 3: the canvas table's own rejection text, the
            // browser's consumed-adapter error among it, is never echoed.
            // Every canvas-table rejection answers `device-open`, the fixed
            // name and nonzero code the worker's transcription shares,
            // because the bind's own guards above have already named every
            // refusal the vocabulary names.
            .map_err(|_| VolumeRefusal::DeviceOpen.name().to_owned())?;
            bind_gpu(viewport, css_width, css_height, dpr)?;
            // The canvas is retained for the recovery driver's re-attach,
            // AC22 and review D3, because `attach_offscreen_canvas`
            // consumed its own reference.
            with_worker(|worker| worker.retain_gpu_canvas(viewport, canvas));
            Ok(1)
        }
    }

    /// Resize one cell's canvas: the tier C publication re-presents at the
    /// new device extent through the worker's own resize, tiers A and B
    /// resize the bitmap through the same four numbers, reconfigure the
    /// canvas table's surface and redraw the held plane on the tick, AC24
    /// and review D2. Returns 1 for a GPU surface and 0 for tier C.
    ///
    /// # Errors
    ///
    /// A named [`VolumeRefusal`] for a refused resize. The canvas table's
    /// own rejection text is never echoed, D1's review pass 4 ruling, and
    /// each resize refusal names its own cause, S1's review pass 5 ruling:
    /// the canvas-table rejection answers `oversize-surface`, a refused
    /// device scale `device-scale` on tiers A and B, the tier C extent
    /// step `tier-c-extent`, each with its own nonzero code, distinct from
    /// the bind's `device-open`.
    #[wasm_bindgen(js_name = resizeVolumeCanvas)]
    pub async fn resize_volume_canvas(
        viewport: u32,
        canvas: OffscreenCanvas,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<u32, String> {
        let tier = crate::canvas::resolved_tier().await;
        if tier == "C" {
            // S1, review pass 5: the tier C resize's extent step names its
            // own failure, not the bind's device-open the worker guard
            // answered for the free text this map_err used to produce.
            let extent = ocelli_render::device_extent(css_width, css_height, dpr)
                .map_err(tier_c_extent_refusal)?;
            // N2, the lead ruling after slice C2b review pass 3: the
            // branch runs exactly the seam's steps in the seam's order, so
            // the canvas bitmap clears only after the worker's resize
            // check passes, and a moved extent rebuilds the publication
            // before the blit, D3's ruling. The publication extent is read
            // before the steps, which the worker's resize does not move.
            let recorded = publication_extent(viewport);
            for step in tier_c_resize_steps(recorded, [extent.0, extent.1]) {
                match step {
                    TierCResizeStep::WorkerResize => {
                        worker_result(|worker| {
                            worker.resize_cell(viewport, css_width, css_height, dpr)
                        })?;
                    }
                    TierCResizeStep::ResizeBitmap => {
                        canvas.set_width(extent.0);
                        canvas.set_height(extent.1);
                    }
                    TierCResizeStep::Rebuild(rebuild) => {
                        retain(viewport, &canvas, rebuild)?;
                    }
                    TierCResizeStep::Blit => {
                        // D2: the publish step presents the held plane into
                        // the worker's bytes at the rebuilt publication's
                        // extent, and only a presented plane blits. The
                        // presented event follows a publish that drew.
                        let drew = worker_result(|worker| worker.present_held_plane(viewport))?;
                        if drew {
                            let bytes = with_worker(|worker| Some(worker.cpu_bytes(viewport)))
                                .unwrap_or(None)
                                .unwrap_or_default();
                            blit(viewport, &bytes).map_err(refusal_string)?;
                            let id = with_worker(|worker| worker.cell_residency(viewport))
                                .unwrap_or(None)
                                .unwrap_or(0);
                            if id != 0 {
                                // The slot presented the held plane, and the
                                // event names the plane the cell's canvas
                                // last presented, D2's lead ruling after
                                // slice D review pass 7. Tier C never draws
                                // a slab, so the payload thickness is 0.0,
                                // F-253's rule.
                                let drawn = with_worker(|worker| worker.cell_drawn(viewport))
                                    .unwrap_or(None);
                                with_worker(|worker| {
                                    worker.push_presented(viewport, id, drawn, None)
                                });
                            }
                        }
                    }
                }
            }
            Ok(0)
        } else {
            // AC24's tiers A and B row, review D2: the bitmap resizes, the
            // canvas table's surface reconfigures at the new extent, and
            // the tick redraws the held plane in it. Review N3: the
            // worker's own resize runs first, so a worker refusal, `NoCell`
            // among them, reconfigures no surface. The presented event
            // follows the tick, S1's ruling: only a tick that drew this
            // viewport's frame presents, and a lost device refuses by
            // name.
            // S1, review pass 5: a device scale the resize cannot carry
            // names its own cause before anything is touched, so a zero or
            // negative ratio does not borrow the bind's device-open, and
            // neither the worker's cell nor the canvas table's bitmap is
            // moved by a resize that cannot carry its input.
            let extent = ocelli_render::device_extent(css_width, css_height, dpr)
                .map_err(resize_scale_refusal)?;
            // D1, review pass 4, and S1, review pass 6: the canvas table's
            // own rejection text, the surface reconfigure's wgpu text among
            // it, is never echoed. Each cause names itself through the
            // typed rejection the export shares, and only the surface
            // extent's ExtentUnavailable answers `oversize-surface`, its
            // own fixed name and nonzero code the worker's transcription
            // shares, distinct from the bind's device-open one message
            // earlier.
            let resize_surface = || {
                crate::canvas::resize_offscreen_canvas_checked(
                    viewport, &canvas, css_width, css_height, dpr,
                )
                .map_err(resize_surface_refusal)
            };
            let ray_request = with_worker(|worker| worker.active_ray_request(viewport)).flatten();
            if let Some((handle, request)) = ray_request {
                resize_ray_canvas(
                    viewport,
                    &canvas,
                    [css_width, css_height, dpr],
                    extent,
                    handle,
                    request,
                )?;
                return Ok(1);
            }
            if tier == "B" {
                // Validate the cell before admitting its shared layout. A
                // refused layout must also retain the worker's old box.
                with_worker(|worker| {
                    let index = worker.cell_index(viewport).map_err(refusal_string)?;
                    if worker.cells.get(index).and_then(Option::as_ref).is_none() {
                        return Err(refusal_string(VolumeRefusal::NoCell));
                    }
                    resize_surface()?;
                    worker
                        .resize_cell(viewport, css_width, css_height, dpr)
                        .map_err(refusal_string)
                })
                .ok_or_else(|| "the volume worker is busy".to_owned())??;
            } else {
                worker_result(|worker| worker.resize_cell(viewport, css_width, css_height, dpr))?;
                resize_surface()?;
            }
            // D4: the refit runs before the tick, so the held view redraws
            // fitted to the cell's new box, not stretched by the old
            // camera. A cell that holds a slab fits the slab's own grid,
            // F-253's rule, and the tick draws the row the surface holds.
            // A cell with no held view yet has no camera to move.
            let camera =
                with_worker(|worker| worker.held_surface_camera(viewport, css_width, css_height))
                    .unwrap_or(None);
            let (drew, report) = crate::canvas::with_volume_surface_row(
                viewport,
                crate::canvas::SurfacePublication::Ordinary,
                |graph, ctx, _adapter, id, _state| {
                    if let Some(camera) = camera {
                        graph
                            .set_view(ctx, id, camera, dpr)
                            .map_err(graph_refusal)?;
                    }
                    let outcome = graph.tick(ctx);
                    if outcome == FrameOutcome::DeviceLost {
                        return Err(VolumeRefusal::DeviceLost);
                    }
                    let drew = super::tick_presented(graph, id, outcome);
                    let report = if drew {
                        // The tick redrew the identity the graph holds, the
                        // plane's or the slab's, so the report reads the
                        // graph's held identity, never the cell's last
                        // presented copy, D1's lead ruling after slice D
                        // review pass 10, with F-253's thickness read from
                        // `held_slab` after the tick.
                        super::held_frame(graph, id)
                    } else {
                        super::GpuFrame {
                            stamp: None,
                            slab_thickness: None,
                        }
                    };
                    Ok((drew, report))
                },
            )
            .map_err(refusal_string)?;
            let id = with_worker(|worker| worker.cell_residency(viewport))
                .unwrap_or(None)
                .unwrap_or(0);
            if id != 0 && drew {
                // The resize's tick redrew the plane the graph holds, and
                // the event names that plane, the graph's own held identity,
                // routed through the one push decision every drawn frame
                // shares, S1's pass 10 ruling.
                with_worker(|worker| worker.report_redraw(viewport, id, DrawnFrame::Gpu(report)));
            }
            Ok(1)
        }
    }

    /// The recovery driver, AC22: read the device state, decide, and on a
    /// rebuild run the driver plan's steps, review D3: the recovered
    /// resources install, each GPU cell's surface re-attaches from the
    /// canvas the worker retained, then the re-show list's planes draw
    /// from the still-resident host volume. Returns 0 for a live device,
    /// 1 after a rebuild, and refuses by name for a deliberate destroy.
    ///
    /// # Errors
    ///
    /// The rebuild's, an install or re-attach's, or a re-show's own error
    /// text.
    #[wasm_bindgen(js_name = volumeRecover)]
    pub async fn volume_recover() -> Result<u32, String> {
        let state = crate::canvas::volume_device_state();
        match recovery_action(&state) {
            RecoveryAction::Live => Ok(0),
            RecoveryAction::Unavailable => Err(
                "the device loss is a deliberate destroy, which this worker \
                 does not rebuild from, see caps::recovers_from"
                    .to_owned(),
            ),
            RecoveryAction::Rebuild => {
                let recovered = crate::canvas::volume_recover_device().await?;
                let rays = with_worker(|worker| worker.take_active_rays()).unwrap_or_default();
                let entries = with_worker(|worker| {
                    let mut entries = worker.reshow_entries();
                    if let Some(fused) = worker.fusion_recovery_viewport() {
                        entries.retain(|entry| entry.viewport != fused);
                    }
                    entries
                })
                .unwrap_or_default();
                let surfaces = with_worker(|worker| Some(worker.gpu_surfaces()))
                    .unwrap_or(None)
                    .unwrap_or_default();
                for step in recovery_steps(
                    entries,
                    surfaces.iter().map(|(viewport, _)| *viewport).collect(),
                ) {
                    match step {
                        RecoveryStep::Install => {
                            crate::canvas::volume_install_recovered(&recovered)?;
                        }
                        RecoveryStep::Reattach(viewport) => {
                            let canvas = surfaces
                                .iter()
                                .find(|(cell_viewport, _)| *cell_viewport == viewport)
                                .map(|(_, canvas)| canvas)
                                .ok_or_else(|| {
                                    "the re-attach names no retained canvas".to_owned()
                                })?;
                            let extent = with_worker(|worker| worker.gpu_extent(viewport))
                                .unwrap_or(None)
                                .unwrap_or((0, 0));
                            crate::canvas::volume_rebind_surface(viewport, canvas, extent)?;
                        }
                        RecoveryStep::Reshow(entry) => {
                            reshow_plane_step(&entry).await?;
                        }
                        RecoveryStep::ReshowSlab(entry) => {
                            // AC18: the slab re-show re-admits the entry's
                            // request against the rebuilt device's ceilings
                            // and never recomputes the grid, the retained
                            // image being the re-show's source, pass 2's S2
                            // ruling. A refusal clears the cell's slab
                            // state, pushes the refusal named, and falls
                            // back to the entry's plane, the plane path the
                            // Reshow step runs, the surface never having
                            // left the plane row, D2's lead ruling after
                            // slice 3b review pass 1. An admitted re-show
                            // runs `slab_reshow_steps`' plan: the surface
                            // moves to the slab row, then the retained
                            // slab shows there, the mirror committing once
                            // the show has succeeded, the pass 2 nitpick
                            // after slice 3b review pass 2, and the tick's
                            // record names the drawn thickness.
                            let Some(slab) = entry.slab else {
                                return Err("a slab re-show entry names no slab request".to_owned());
                            };
                            match with_worker(|worker| worker.reshow_slab(&entry, slab)) {
                                Some(Ok(())) => {
                                    // S3's lead ruling after slice 4 review
                                    // pass 2: the failure arm asks the plan
                                    // the driver's own MoveToSlab step gave,
                                    // kept here, never a second decision.
                                    let mut moved = crate::surface_state::MovePlan::Stay;
                                    for step in slab_reshow_steps(true) {
                                        match step {
                                            SlabReshowStep::MoveToSlab => {
                                                moved = crate::canvas::volume_move_surface(
                                                    entry.viewport,
                                                    true,
                                                )
                                                .map_err(refusal_string)?;
                                            }
                                            SlabReshowStep::ShowSlab => {
                                                let drew = with_worker(|worker| {
                                                    worker.reshow_slab_gpu_draw(entry.viewport)
                                                });
                                                match drew {
                                                    Some(Ok(true)) => {}
                                                    Some(Ok(false)) => {}
                                                    Some(Err(error)) => {
                                                        // S5's lead ruling after
                                                        // slice 4 review pass 1: an
                                                        // admitted re-show whose
                                                        // draw fails falls back to
                                                        // the plane with the
                                                        // failure named. S3's lead
                                                        // ruling after pass 2: the
                                                        // move back is the machine's
                                                        // answer to the plan the
                                                        // driver's own MoveToSlab
                                                        // kept, and it is best
                                                        // effort, a refused move
                                                        // back still leaving the
                                                        // refusal push and the
                                                        // plane fallback to run, the
                                                        // fallback drawing the
                                                        // entry's plane on the
                                                        // plane row the recovery
                                                        // rebind bound. S1's lead
                                                        // ruling after slice 4
                                                        // review pass 4: the arm is
                                                        // one host-compiled
                                                        // function, the move back,
                                                        // the refusal push and the
                                                        // plane fallback its three
                                                        // steps, so the arm's shape
                                                        // is a row's and not this
                                                        // loop's own reading.
                                                        reshow_failure_arm(
                                                            moved,
                                                            |to| {
                                                                crate::canvas::volume_move_surface(
                                                                    entry.viewport,
                                                                    to,
                                                                )
                                                            },
                                                            || {
                                                                with_worker(|worker| {
                                                                    worker.reshow_slab_draw_failed(
                                                                        entry.viewport,
                                                                        error.clone(),
                                                                        entry.residency,
                                                                    )
                                                                });
                                                            },
                                                            || reshow_plane_step(&entry),
                                                        )
                                                        .await?;
                                                    }
                                                    None => {
                                                        return Err(
                                                            "the volume worker is busy".to_owned()
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Some(Err(_)) => reshow_plane_step(&entry).await?,
                                None => return Err("the volume worker is busy".to_owned()),
                            }
                        }
                    }
                }
                for (viewport, handle, request) in rays {
                    with_worker(|worker| {
                        if let Err(refusal) = worker.reshow_ray(viewport, handle, request) {
                            worker.push_refused(viewport, refusal, u64::from(handle));
                        }
                    });
                }
                worker_result(super::VolumeWorker::reshow_fusion)?;
                Ok(1)
            }
        }
    }

    /// Whether the device behind the canvas table is lost. The plane draw
    /// refuses by name before any draw when it is, AC22.
    pub(crate) fn device_lost() -> bool {
        crate::canvas::volume_device_state() != DeviceState::Live
    }

    fn bind_cpu(viewport: u32, css_width: f64, css_height: f64, dpr: f64) -> Result<(), String> {
        worker_result(|worker| worker.bind_cpu_cell(viewport, css_width, css_height, dpr))
    }

    fn bind_gpu(viewport: u32, css_width: f64, css_height: f64, dpr: f64) -> Result<(), String> {
        worker_result(|worker| worker.bind_gpu_cell(viewport, css_width, css_height, dpr))
    }

    /// Copy the presented bytes into one cell's retained image and blit.
    /// There is no pixel getter and no readback.
    pub(crate) fn blit(viewport: u32, bytes: &[u8]) -> Result<(), VolumeRefusal> {
        let index = usize::try_from(viewport).unwrap_or(CAPACITY);
        PUBLICATIONS.with(|table| {
            let Ok(mut table) = table.try_borrow_mut() else {
                return Err(VolumeRefusal::Raster(
                    ocelli_render::RasterError::Unavailable,
                ));
            };
            let Some(publication) = table.get_mut(index).and_then(|slot| slot.as_ref()) else {
                return Err(VolumeRefusal::Raster(
                    ocelli_render::RasterError::Unavailable,
                ));
            };
            if publication.pixels.length() as usize != bytes.len() {
                return Err(VolumeRefusal::Raster(ocelli_render::RasterError::Length));
            }
            publication.pixels.copy_from(bytes);
            // The `web_sys_unstable_apis` cfg resolves `put_image_data` to
            // the integer form; the render build compiles the float form.
            #[cfg(not(web_sys_unstable_apis))]
            let blitted = publication
                .context
                .put_image_data(&publication.image, 0.0, 0.0)
                .map_err(|_| VolumeRefusal::Raster(ocelli_render::RasterError::Unavailable));
            #[cfg(web_sys_unstable_apis)]
            let blitted = publication
                .context
                .put_image_data(&publication.image, 0, 0)
                .map_err(|_| VolumeRefusal::Raster(ocelli_render::RasterError::Unavailable));
            blitted
        })
    }

    /// One publication's recorded extent, the tier C resize's rebuild
    /// guard, D3: the publication rebuilds its image data only when the
    /// resize moved the extent it was sized at.
    fn publication_extent(viewport: u32) -> Option<[u32; 2]> {
        let index = usize::try_from(viewport).ok()?;
        PUBLICATIONS.with(|table| {
            let Ok(table) = table.try_borrow() else {
                return None;
            };
            table
                .get(index)
                .and_then(Option::as_ref)
                .map(|publication| publication.extent)
        })
    }

    fn retain(viewport: u32, canvas: &OffscreenCanvas, extent: [u32; 2]) -> Result<(), String> {
        if extent[0] == 0 || extent[1] == 0 {
            return Err("the volume canvas extent is zero".to_owned());
        }
        let context_value = canvas
            .get_context("2d")
            .map_err(js_error)?
            .ok_or_else(|| "the volume canvas has no 2d context".to_owned())?;
        let context: OffscreenCanvasRenderingContext2d =
            context_value.dyn_into().map_err(|_| {
                "the volume canvas context is not an OffscreenCanvas 2d context".to_owned()
            })?;
        let image = ImageData::new_with_sw(extent[0], extent[1]).map_err(js_error)?;
        let value = js_sys::Reflect::get(image.as_ref(), &wasm_bindgen::JsValue::from_str("data"))
            .map_err(js_error)?;
        let pixels = value
            .dyn_into::<Uint8ClampedArray>()
            .map_err(|_| "the volume image data is not a clamped array".to_owned())?;
        PUBLICATIONS.with(|table| {
            let Ok(mut table) = table.try_borrow_mut() else {
                return Err("the volume publication table is busy".to_owned());
            };
            let Some(slot) = usize::try_from(viewport)
                .ok()
                .filter(|index| *index < CAPACITY)
                .and_then(|index| table.get_mut(index))
            else {
                return Err("the viewport index is outside the table".to_owned());
            };
            *slot = Some(Publication {
                context,
                image,
                pixels,
                extent,
            });
            Ok(())
        })
    }

    fn js_error(value: wasm_bindgen::JsValue) -> String {
        value
            .as_string()
            .unwrap_or_else(|| "an unnamed JavaScript error".to_owned())
    }

    /// The tiers A and B plane draw: `set_voi` with the series' chain
    /// before the first `show_ortho` of a viewport and of the first one
    /// after a series replace, the plane's fitted camera, D4, then
    /// `show_ortho`, then one tick. The answer says whether the tick drew
    /// this viewport's frame, S1's ruling, the caller's presented event
    /// follows it, and a lost device refuses by name. Each named ortho
    /// refusal keeps its own code on the ring, review D4. The cell's CSS
    /// box and ratio ride as flat numbers beside the image, D4's fit
    /// input, which is why the argument count passes the lint's default.
    /// The draw attempt's nonce and the plane's page fields ride with it,
    /// D2's lead ruling after slice D review pass 7, pass 9's own: the
    /// plane's identity goes into `show_ortho` and the graph stores it with
    /// the texture it uploads, and after the tick the record reads the
    /// graph's `held_plane` accessor, so the report names what the graph
    /// holds and never the request. A skipped `show_ortho` with the tick
    /// kept leaves the previous upload's identity standing, and the row
    /// waiting for the committed angle's report never sees it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn show_plane(
        viewport: u32,
        image: &OrthoImage,
        background: Background,
        chain: Option<LutChain>,
        needs_chain: bool,
        camera: [f32; 16],
        dpr: f64,
        draw: u64,
        stamp: PlaneStamp,
    ) -> Result<bool, VolumeRefusal> {
        // The chain is the prepare's answer, the Window refusal it raised
        // for a GPU cell with no window, S1's lead ruling after slice 4
        // review pass 2.
        let chain = chain.ok_or(VolumeRefusal::Window)?;
        // F-253's mode switching: a plane request on a slab cell moves the
        // cell's one surface back to its plane row and draws F-203's plane
        // through `show_ortho` unchanged. A cell already on its plane row
        // moves nothing, the table's own check, so this is a no-op on the
        // plane path that never held a slab.
        let plan = crate::canvas::volume_move_surface(viewport, false)?;
        let drawn = crate::canvas::with_volume_graph(viewport, |graph, ctx, adapter, id| {
            // S1's lead ruling after slice 4 review pass 2: the draw order
            // is the one host-compiled function, here and in the GPU rows.
            draw_plane_order(
                graph,
                ctx,
                adapter,
                id,
                image,
                background,
                needs_chain.then_some(&chain),
                camera,
                dpr,
                draw,
                stamp,
            )
        });
        if plan.refusal_restores() == Some(crate::surface_state::SurfaceRow::Ray)
            && !matches!(drawn, Ok(true))
        {
            let _ = crate::canvas::volume_move_surface_to(
                viewport,
                crate::surface_state::SurfaceRow::Ray,
            );
            return drawn.and(Err(VolumeRefusal::RayNotPresented));
        }
        drawn
    }

    /// The tiers A and B window change: the uniform updates through
    /// `set_voi` and redraws on the next tick, no re-reslice and no
    /// rescale-pair change, `graph.rs:2825-2834`. A window change during a
    /// device loss refuses `DeviceLost` by name before any draw, review
    /// D4, so the cell keeps its last window and its last plane and never
    /// meets the dead device. The answer says whether the tick drew this
    /// viewport's frame, S1's ruling, the report the event names is the
    /// graph's own held identity read inside the tick's closure, D1's lead
    /// ruling after slice D review pass 10, `None` when the tick drew
    /// nothing or the graph names no plane, and the host state machine's
    /// state for the cell, which the caller asks its stale-mark question,
    /// D1's lead ruling after slice 4 review pass 1.
    pub(crate) fn set_window(
        viewport: u32,
        modality: &ModalityTransform,
        photometric: PhotometricInterpretation,
        window: &CellWindow,
    ) -> Result<(bool, super::GpuFrame, crate::surface_state::SurfaceState), VolumeRefusal> {
        let chain = chain_of(modality, photometric, window)?;
        if device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        // F-253: a window change on a slab cell calls `set_voi` on the row
        // holding the surface, the slab row, and ticks. A plane cell's
        // surface row is its plane row, the accessor's own answer.
        crate::canvas::with_volume_surface_row(
            viewport,
            crate::canvas::SurfacePublication::Ordinary,
            |graph, ctx, _adapter, id, state| {
                graph.set_voi(ctx, id, &chain).map_err(graph_refusal)?;
                let outcome = graph.tick(ctx);
                if outcome == FrameOutcome::DeviceLost {
                    return Err(VolumeRefusal::DeviceLost);
                }
                let drew = super::tick_presented(graph, id, outcome);
                let report = if drew {
                    // The tick redrew the identity the row the surface holds
                    // carries, the plane's or the slab's, so the report reads
                    // the graph's held identity, never the cell's last
                    // presented copy, D1's pass 10 ruling, with F-253's
                    // thickness read from `held_slab` after the tick.
                    super::held_frame(graph, id)
                } else {
                    super::GpuFrame {
                        stamp: None,
                        slab_thickness: None,
                    }
                };
                Ok((drew, report, state))
            },
        )
    }

    /// The slab draw's GPU arm, slice 4's seam: the cell's slab row
    /// registers at the first request, the cell's one surface moves to it
    /// through `move_surface`, then `set_voi` with the cell's chain,
    /// `show_slab` with the staged image, `set_view` with the fitted
    /// camera, and one tick, the plan's order, the admission before the
    /// camera, D2's lead ruling after slice 4 review pass 2. A refusal at
    /// any step after
    /// the surface move moves the surface back to the plane row only when
    /// this request moved it, D3's lead ruling after slice 4 review pass
    /// 1, the state machine's `refusal_restores`, so a refusal on a cell
    /// already showing its slab leaves the slab showing, the state
    /// table's "Refusal keeps the last drawn slab", and the worker, the
    /// controls and the canvas agree. The presented event follows a tick
    /// that drew this viewport's frame, and the draw's record reads the
    /// graph's held identity, the thickness `held_slab` names, never the
    /// request.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named: the registration's `slab-capacity`, the
    /// move's graph refusal, or the draw's own.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn show_slab(
        viewport: u32,
        image: &ocelli_volume::SlabImage,
        blend: u32,
        chain: &LutChain,
        camera: [f32; 16],
        dpr: f64,
        draw: u64,
        stamp: PlaneStamp,
    ) -> Result<bool, VolumeRefusal> {
        // AC15: the slab row registers at the cell's first slab request
        // and the table reuses it after, the registration refusal
        // `slab-capacity` keeping the cell's plane. The answer is the
        // machine's plan that ran, which the error arm below asks its
        // `refusal_restores` question.
        crate::canvas::volume_slab_row(viewport)?;
        let plan = crate::canvas::volume_move_surface(viewport, true)?;
        let drawn = crate::canvas::with_volume_slab_row(viewport, |graph, ctx, adapter, id| {
            let blend = super::blend_of(blend).ok_or(VolumeRefusal::SlabBlend)?;
            // S1's lead ruling after slice 4 review pass 2: the draw order
            // is the one host-compiled function, here and in the GPU rows.
            draw_slab_order(
                graph,
                ctx,
                adapter,
                id,
                image,
                blend,
                stamp,
                Some(chain),
                camera,
                dpr,
                draw,
            )
        });
        match drawn {
            Ok(false) if plan.refusal_restores() == Some(crate::surface_state::SurfaceRow::Ray) => {
                let _ = crate::canvas::volume_move_surface_to(
                    viewport,
                    crate::surface_state::SurfaceRow::Ray,
                );
                Err(VolumeRefusal::RayNotPresented)
            }
            Ok(presented) => Ok(presented),
            Err(refusal) => {
                // D3's lead ruling after slice 4 review pass 1: the move
                // back asks the machine's `refusal_restores`, which names
                // the plane row only when this request moved the surface.
                // A refusal on a cell already showing its slab reads
                // `None` and leaves the surface on the slab row, the
                // state table's "Refusal keeps the last drawn slab", so
                // the canvas keeps the drawn slab instead of ticking a
                // stale plane.
                if let Some(restore) = plan.refusal_restores() {
                    let _ = crate::canvas::volume_move_surface_to(viewport, restore);
                }
                Err(refusal)
            }
        }
    }

    /// AC16's blend change on the held slab: `set_slab_blend` and one
    /// tick, no re-stage and no host recompute. The row is the slab row
    /// the surface holds, the cell's held slab being the binding the
    /// change retags. The answer says whether the tick drew this
    /// viewport's frame and the identity the graph holds, S4's lead
    /// ruling after slice 4 review pass 1: a blend change that drew lands
    /// its presented event, the event the caller pushes through the one
    /// push decision every drawn frame shares.
    ///
    /// # Errors
    ///
    /// [`VolumeRefusal`], named: the blend change's own refusal.
    pub(crate) fn set_slab_blend_gpu(
        viewport: u32,
        blend: u32,
    ) -> Result<(bool, super::GpuFrame), VolumeRefusal> {
        let blend = super::blend_of(blend).ok_or(VolumeRefusal::SlabBlend)?;
        crate::canvas::with_volume_slab_row(viewport, |graph, ctx, _adapter, id| {
            // S1's lead ruling after slice 4 review pass 2: the blend
            // change's graph half is the one host-compiled function the
            // S4 row calls.
            blend_row_tick(graph, ctx, id, blend)
        })
    }

    /// The recovery driver's GPU half: reconfigure the cell's surface on
    /// the rebuilt device at the cell's extent, then re-show the plane
    /// through `draw_plane_order`, S1's lead ruling after slice 4 review
    /// pass 3: the recovery holds no copy of the order, the reconfigure
    /// staying outside it, the driver plan's own step. The upload rides
    /// under the held plane's own
    /// stamp, the identity the entry carries beside the image it names,
    /// D1's lead ruling after slice D review pass 10, and the report the
    /// driver's event names is the graph's own held identity read inside
    /// the tick's closure, never the caller's stamp. The graph's recovered
    /// resources are
    /// installed and the surface re-attached before this runs, the driver
    /// plan's order, review D3. The answer says whether the tick drew this
    /// viewport's frame, S1's ruling, the driver's presented event follows
    /// it. Open evidence on a real device, AC22.
    async fn reshow_gpu(
        draw: &super::ReshowDraw,
    ) -> Result<(bool, super::GpuFrame), VolumeRefusal> {
        let extent = with_worker(|worker| worker.gpu_extent(draw.viewport))
            .unwrap_or(None)
            .unwrap_or((0, 0));
        crate::canvas::with_volume_graph(draw.viewport, |graph, ctx, adapter, id| {
            graph
                .reconfigure_surface(ctx, adapter, id, extent)
                .map_err(graph_refusal)?;
            let drew = draw_plane_order(
                graph,
                ctx,
                adapter,
                id,
                &draw.image,
                draw.background,
                Some(&draw.chain),
                // D4: the re-shown plane draws fitted to the cell, the
                // same camera the live draw ran.
                super::plane_camera(draw.css_width, draw.css_height, &draw.image),
                draw.dpr,
                // The re-show reports through its own held read below, so
                // the order's nonce record rides under 0, a nonce no live
                // draw attempt takes, the live path's nonces
                // pre-incrementing from zero.
                0,
                draw.stamp,
            )?;
            let report = if drew {
                // The tick redrew the identity the graph holds, so the
                // report reads the graph's held identity, never the entry's
                // stamp, D1's pass 10 ruling: a reshow draws and reports
                // the same plane, with F-253's thickness read from
                // `held_slab` after the tick.
                super::held_frame(graph, id)
            } else {
                super::GpuFrame {
                    stamp: None,
                    slab_thickness: None,
                }
            };
            Ok((drew, report))
        })
    }

    // One render-graph error as the graph refusal it is, the name and
    // code the status reply and the ring carry, review D4's own arm.
    // Lifted to the module's host-compiled half, S1's lead ruling after
    // slice 4 review pass 2, and imported above.
}

#[cfg(test)]
mod tests {
    use super::*;
    use ocelli_render::DeviceLoss;

    /// D4's fit rule, hand-computed. The browser fixture's coronal plane is
    /// 48 columns at 1 mm and 20 rows at 5 mm, PS3.3 C.7.6.2.1-1 for the
    /// plane elements and the 5 mm slice step the IPP line carries. In a
    /// 272 by 709 css cell the fit scale is min(272 / 48, 709 / 100) = 272
    /// / 48, so the plane spans the full width and is letterboxed top and
    /// bottom. The camera maps a canvas css pixel to an image coordinate:
    /// the x coefficient is 48 / 272 and the constant is 24 - 136 * 48 /
    /// 272 = 0, so image x 0 and 48 land on canvas x 0 and 272. The y
    /// coefficient is 1 / (272 / 48 * 5) and the constant 10 - 354.5 times
    /// it, so image y 20 lands on canvas y 637.83, the letterbox's bottom
    /// edge, and image y 0 on 71.17, its top edge: the plane is 566.67
    /// tall in the 709 cell, so each margin is 709/2 - 566.67/2 = 71.17
    /// and the bottom edge sits at 709 - 71.17 = 637.83.
    #[test]
    fn the_gpu_plane_camera_fits_the_plane_to_the_cell() {
        let image = OrthoImage {
            width: 48,
            height: 20,
            column_mm: 1.0,
            row_mm: 5.0,
            samples: Vec::new(),
        };
        let camera = plane_camera(272.0, 709.0, &image);
        let a = f64::from(camera[0]);
        let e = f64::from(camera[5]);
        let c = f64::from(camera[12]);
        let f = f64::from(camera[13]);
        assert!(
            (a - 48.0 / 272.0).abs() < 1e-6,
            "the x coefficient is the fit scale's reciprocal 48 / 272, got {a}"
        );
        assert!(c.abs() < 1e-3, "image x 0 lands on canvas x 0, got {c}");
        assert!(
            (e - 1.0 / (272.0 / 48.0 * 5.0)).abs() < 1e-6,
            "the y coefficient follows the plane's own 5 mm rows, got {e}"
        );
        let expected_f = 10.0 - 354.5 / (272.0 / 48.0 * 5.0);
        assert!(
            (f - expected_f).abs() < 1e-3,
            "the rows centre on the canvas, got {f}, expected {expected_f}"
        );
        assert!(
            (a * 272.0 + c - 48.0).abs() < 1e-3,
            "image x 48 lands on canvas x 272, the full width, got {}",
            a * 272.0 + c
        );
        assert!(
            (e * 638.0 + f - 20.0).abs() < 1e-2,
            "image y 20 lands on canvas y 638, the letterbox's bottom edge, got {}",
            e * 638.0 + f
        );
    }

    /// F-253's one-fit rule at the worker's camera accessor: the plane
    /// camera is `fitted_camera` at the image's own grid, and a cell that
    /// holds a slab fits the slab plane's grid through the same function,
    /// the resize refit's input on the row holding the surface. The
    /// fixture is the coronal row's 48 by 20 at 1 mm and 5 mm, PS3.3
    /// C.7.6.2.1-1: the plane camera's x coefficient is 48 / 272 and the
    /// slab's 48 by 20 grid at the same spacings fits identically, while
    /// a slab grid of 24 by 20 fits at min(272 / 24, 709 / 100) = 272 /
    /// 24, a different x coefficient, so a camera that ignored the slab
    /// plane's own grid goes red.
    #[test]
    fn the_surface_camera_fits_the_held_slab_s_own_grid() {
        let image = OrthoImage {
            width: 48,
            height: 20,
            column_mm: 1.0,
            row_mm: 5.0,
            samples: Vec::new(),
        };
        assert_eq!(
            plane_camera(272.0, 709.0, &image).map(f32::to_bits),
            fitted_camera(272.0, 709.0, 48, 20, 1.0, 5.0).map(f32::to_bits),
            "the plane camera is the one fit at the image's own grid"
        );
        reset();
        let handle = slab_residency(147, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        // The held slab's grid is the 4 by 3 axial plane at column_mm 1.6
        // and row_mm 0.8, PS3.3 C.7.6.2 Table C.7-10, so its fit is the
        // one fit at those numbers.
        let held =
            with_worker(|worker| worker.held_surface_camera(0, 272.0, 709.0)).unwrap_or(None);
        assert_eq!(
            held,
            Some(fitted_camera(272.0, 709.0, 4, 3, 1.6, 0.8)),
            "the surface camera fits the slab plane's own grid"
        );
        // The sagittal state moves the cell to a different frame: the
        // surface camera fits that frame's own grid, 3 wide by 9 high at
        // column_mm 0.8 and row_mm 1.0, PS3.3 C.7.6.2 Table C.7-10.
        held_named_plane_state(handle, 2, 2.0);
        let held =
            with_worker(|worker| worker.held_surface_camera(0, 272.0, 709.0)).unwrap_or(None);
        assert_eq!(
            held.map(|camera| camera.map(f32::to_bits)),
            Some(fitted_camera(272.0, 709.0, 3, 9, 0.8, 1.0).map(f32::to_bits)),
            "the surface camera fits the held plane's own grid"
        );
    }

    use ocelli_viewport::boundary::{
        EVENT_KIND_OFFSET, EVENT_PAYLOAD_OFFSET, EVENT_RING_PENDING_OFFSET, EVENT_VIEWPORT_OFFSET,
    };

    /// The largest volume-eligible corpus series, measured on 2026-11-25
    /// with pydicom 3.0.2 stop-before-pixels over `corpus/data`, grouped by
    /// SeriesInstanceUID with the video modalities excluded. The largest is
    /// `corpus/data/real/ct_cmb_mml`, 27 instances of 340 by 340,
    /// 16-bit. The budget holds it more than forty times over.
    const CORPUS_LARGEST_SERIES_BYTES: u64 = 6_242_400;

    const FRAME_OF_REFERENCE: &str = "2.25.203";
    const CT_IMAGE_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.2";
    const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
    const EXPLICIT_BE: &str = "1.2.840.10008.1.2.2";
    const RLE: &str = "1.2.840.10008.1.2.5";
    /// MPEG-2 Main Profile / Main Level, PS3.6 Table A-1. A stream syntax
    /// the registry does not register.
    const MPEG2: &str = "1.2.840.10008.1.2.4.100";
    const BOUNDARY: &str = "ocelli-f203-volume";
    /// Rows 2 by Columns 3, one 8-bit sample per pixel, PS3.3 C.7.6.2.
    const PIXELS: usize = 6;

    fn reset() {
        WORKER.with(|slot| *slot.borrow_mut() = VolumeWorker::new());
    }

    fn el(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr.as_bytes());
        if ["OB", "OW", "SQ"].contains(&vr) {
            out.extend([0, 0]);
            let len = u32::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_le_bytes());
        } else {
            let len = u16::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_le_bytes());
        }
        out.extend(value);
        out
    }

    fn text(group: u16, element: u16, vr: &str, value: &str) -> Vec<u8> {
        let mut bytes = value.as_bytes().to_vec();
        if !bytes.len().is_multiple_of(2) {
            bytes.push(if vr == "UI" { 0 } else { b' ' });
        }
        el(group, element, vr, &bytes)
    }

    fn us(group: u16, element: u16, value: u16) -> Vec<u8> {
        el(group, element, "US", &value.to_le_bytes())
    }

    /// Big-endian forms of the fixture writers, for the retired Explicit
    /// VR Big Endian data set, PS3.5 7.1: tags, lengths and US values
    /// encode big-endian while text values stay byte strings.
    fn el_be(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_be_bytes());
        out.extend(element.to_be_bytes());
        out.extend(vr.as_bytes());
        if ["OB", "OW", "SQ"].contains(&vr) {
            out.extend([0, 0]);
            let len = u32::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_be_bytes());
        } else {
            let len = u16::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_be_bytes());
        }
        out.extend(value);
        out
    }

    fn text_be(group: u16, element: u16, vr: &str, value: &str) -> Vec<u8> {
        let mut bytes = value.as_bytes().to_vec();
        if !bytes.len().is_multiple_of(2) {
            bytes.push(if vr == "UI" { 0 } else { b' ' });
        }
        el_be(group, element, vr, &bytes)
    }

    fn us_be(group: u16, element: u16, value: u16) -> Vec<u8> {
        el_be(group, element, "US", &value.to_be_bytes())
    }

    /// One multipart WADO-RS instance body carrying one Part 10 part,
    /// PS3.18 F.4's framing with its three part headers, in the dicomweb
    /// test helper's shape.
    fn multipart(boundary: &str, payload: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend(b"--");
        body.extend(boundary.as_bytes());
        body.extend(b"\r\nContent-Type: application/dicom\r\n");
        body.extend(b"Content-Location: /studies/1/series/1/instances/1\r\n");
        body.extend(b"Content-Length: ");
        body.extend(payload.len().to_string().as_bytes());
        body.extend(b"\r\n\r\n");
        body.extend(payload);
        body.extend(b"\r\n");
        body.extend(b"--");
        body.extend(boundary.as_bytes());
        body.extend(b"--");
        body
    }

    /// One synthetic axial slice, PS3.3 C.7.6.2.1-1 geometry: IOP
    /// `1\0\0\0\1\0`, PixelSpacing `0.8\1.6`, so the spacing between
    /// adjacent rows is 0.8 and between adjacent columns is 1.6,
    /// Table C.7-10's row-then-column order.
    struct SliceSpec {
        instance: u32,
        ipp: [f64; 3],
        pixel: Vec<u8>,
        rows: u16,
        columns: u16,
        bits_allocated: u16,
        bits_stored: u16,
        high_bit: u16,
        signed: bool,
        pixel_vr: &'static str,
        syntax: &'static str,
        encapsulated_pixel: bool,
        spacing_between_slices: Option<&'static str>,
        slope: &'static str,
        intercept: &'static str,
        number_of_frames: Option<&'static str>,
        frame_of_reference: &'static str,
        modality_lut_sequence: bool,
        drop_frame_of_reference: bool,
        /// Image Orientation (Patient), PS3.3 C.7.6.2.1-1, the row cosine
        /// triplet then the column cosine triplet.
        iop: &'static str,
        /// Pixel Spacing, PS3.3 Table C.7-10, between rows then columns.
        spacing: &'static str,
        /// The file's Window Center and Window Width, PS3.3 C.11.2.1.2,
        /// when the fixture plants them.
        window: Option<(&'static str, &'static str)>,
        /// The file's VOI LUT Function, PS3.3 C.11.2.1.3.
        voi_function: Option<&'static str>,
        /// Pixel Padding Value, PS3.3 C.7.5.1.1.2, VR US, when the fixture
        /// plants it.
        padding_value: Option<u16>,
        /// Pixel Padding Range Limit, PS3.3 C.7.5.1.1.2, VR US, when the
        /// fixture plants it.
        padding_limit: Option<u16>,
    }

    impl Default for SliceSpec {
        fn default() -> Self {
            Self {
                instance: 0,
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![10, 11, 12, 13, 14, 15],
                rows: 2,
                columns: 3,
                bits_allocated: 8,
                bits_stored: 8,
                high_bit: 7,
                signed: false,
                pixel_vr: "OB",
                syntax: EXPLICIT_LE,
                encapsulated_pixel: false,
                spacing_between_slices: None,
                slope: "1",
                intercept: "0",
                number_of_frames: None,
                frame_of_reference: FRAME_OF_REFERENCE,
                modality_lut_sequence: false,
                drop_frame_of_reference: false,
                iop: "1\\0\\0\\0\\1\\0",
                spacing: "0.8\\1.6",
                window: None,
                voi_function: None,
                padding_value: None,
                padding_limit: None,
            }
        }
    }

    fn slice_file(spec: &SliceSpec) -> Vec<u8> {
        let ipp_text = format!("{}\\{}\\{}", spec.ipp[0], spec.ipp[1], spec.ipp[2]);
        let instance_uid = format!("2.25.203.{}", spec.instance);
        let meta = [
            el(0x0002, 0x0001, "OB", &[0, 1]),
            text(0x0002, 0x0002, "UI", CT_IMAGE_STORAGE),
            text(0x0002, 0x0003, "UI", &instance_uid),
            text(0x0002, 0x0010, "UI", spec.syntax),
            text(0x0002, 0x0012, "UI", "2.25.249099"),
        ]
        .concat();
        let mut file = vec![0_u8; 128];
        file.extend(b"DICM");
        file.extend(el(
            0x0002,
            0x0000,
            "UL",
            &u32::try_from(meta.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        ));
        file.extend(meta);
        // The data set follows its transfer syntax's byte order, PS3.5
        // 7.1: the retired Explicit VR Big Endian encodes every tag,
        // length and US value big-endian, while text values stay byte
        // strings. File Meta Information stays little-endian, PS3.10 7.1,
        // which the block above already wrote.
        let be = spec.syntax == EXPLICIT_BE;
        let el = |group: u16, element: u16, vr: &str, value: &[u8]| {
            if be {
                el_be(group, element, vr, value)
            } else {
                el(group, element, vr, value)
            }
        };
        let text = |group: u16, element: u16, vr: &str, value: &str| {
            if be {
                text_be(group, element, vr, value)
            } else {
                text(group, element, vr, value)
            }
        };
        let us = |group: u16, element: u16, value: u16| {
            if be {
                us_be(group, element, value)
            } else {
                us(group, element, value)
            }
        };
        file.extend(text(0x0008, 0x0016, "UI", CT_IMAGE_STORAGE));
        file.extend(text(0x0008, 0x0018, "UI", &instance_uid));
        file.extend(text(0x0020, 0x000D, "UI", "2.25.20301"));
        file.extend(text(0x0020, 0x000E, "UI", "2.25.20302"));
        file.extend(text(0x0020, 0x0032, "DS", &ipp_text));
        file.extend(text(0x0020, 0x0037, "DS", spec.iop));
        if !spec.drop_frame_of_reference {
            file.extend(text(0x0020, 0x0052, "UI", spec.frame_of_reference));
        }
        file.extend(us(0x0028, 0x0002, 1));
        file.extend(text(0x0028, 0x0004, "CS", "MONOCHROME2"));
        if let Some(frames) = spec.number_of_frames {
            // Number of Frames, PS3.3 C.7.6.6, VR IS.
            file.extend(text(0x0028, 0x0008, "IS", frames));
        }
        file.extend(us(0x0028, 0x0010, spec.rows));
        file.extend(us(0x0028, 0x0011, spec.columns));
        file.extend(text(0x0028, 0x0030, "DS", spec.spacing));
        if let Some((center, width)) = spec.window {
            // Window Center and Window Width, PS3.3 C.11.2.1.2, VR DS.
            file.extend(text(0x0028, 0x1050, "DS", center));
            file.extend(text(0x0028, 0x1051, "DS", width));
        }
        if let Some(function) = spec.voi_function {
            // VOI LUT Function, PS3.3 C.11.2.1.3, VR CS.
            file.extend(text(0x0028, 0x1056, "CS", function));
        }
        if let Some(value) = spec.padding_value {
            // Pixel Padding Value, PS3.3 C.7.5.1.1.2, VR US.
            file.extend(us(0x0028, 0x0120, value));
        }
        if let Some(limit) = spec.padding_limit {
            // Pixel Padding Range Limit, PS3.3 C.7.5.1.1.2, VR US.
            file.extend(us(0x0028, 0x0121, limit));
        }
        if let Some(gap) = spec.spacing_between_slices {
            file.extend(text(0x0018, 0x0088, "DS", gap));
        }
        file.extend(us(0x0028, 0x0100, spec.bits_allocated));
        file.extend(us(0x0028, 0x0101, spec.bits_stored));
        file.extend(us(0x0028, 0x0102, spec.high_bit));
        file.extend(us(0x0028, 0x0103, u16::from(spec.signed)));
        file.extend(text(0x0028, 0x1052, "DS", spec.intercept));
        file.extend(text(0x0028, 0x1053, "DS", spec.slope));
        if spec.modality_lut_sequence {
            file.extend(el(0x0028, 0x3010, "SQ", &[]));
        }
        if spec.encapsulated_pixel {
            file.extend(encapsulated_pixel(&spec.pixel));
        } else {
            file.extend(el(0x7FE0, 0x0010, spec.pixel_vr, &spec.pixel));
        }
        file
    }

    /// Encapsulated Pixel Data, PS3.5 8.2: an OB element of undefined
    /// length, an empty Basic Offset Table item, one fragment item, and the
    /// Sequence Delimiter.
    fn encapsulated_pixel(fragment: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(0x7FE0_u16.to_le_bytes());
        out.extend(0x0010_u16.to_le_bytes());
        out.extend(b"OB");
        out.extend([0, 0]);
        out.extend(0xFFFF_FFFF_u32.to_le_bytes());
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE000_u16.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE000_u16.to_le_bytes());
        out.extend(
            u32::try_from(fragment.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(fragment);
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE0DD_u16.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out
    }

    /// One RLE Lossless fragment, PS3.5 Annex G: the 64-byte header of the
    /// little-endian segment count followed by fifteen little-endian
    /// segment offsets, then the segments. One segment starts at the
    /// header's end, offset 64, and the fourteen unused offsets are 0 as
    /// Annex G's unused-entry rule reads.
    fn rle_fragment(segment: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(1_u32.to_le_bytes());
        out.extend(64_u32.to_le_bytes());
        for _ in 1..15 {
            out.extend(0_u32.to_le_bytes());
        }
        out.extend_from_slice(segment);
        out
    }

    /// Two RLE segments in one fragment, PS3.5 Annex G: the 64-byte header
    /// declares two segments, the first at offset 64 and the second directly
    /// after it, and the thirteen unused offsets are 0. The offsets and both
    /// segment lengths stay even, which Annex G's padding rule and the
    /// codec's own header check require.
    fn rle_two_segment_fragment(first: &[u8], second: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(2_u32.to_le_bytes());
        out.extend(64_u32.to_le_bytes());
        let second_offset = 64_u32 + u32::try_from(first.len()).unwrap_or(u32::MAX);
        out.extend(second_offset.to_le_bytes());
        for _ in 2..15 {
            out.extend(0_u32.to_le_bytes());
        }
        out.extend_from_slice(first);
        out.extend_from_slice(second);
        out
    }

    /// Stage one instance's bytes through the exported surface, the way
    /// the page's bulk channel does: one `volume_alloc`, the bytes written
    /// at the returned address, one ticketed `volume_stage`. `stack` is the
    /// slice's position in the page's stack order, S3's staging argument.
    fn stage(series: u32, instance: u32, stack: u32, bytes: &[u8], kind: u32, boundary: &str) {
        let address = volume_alloc(u32::try_from(bytes.len()).unwrap_or(u32::MAX));
        assert_ne!(address, 0, "the allocation was refused");
        let ticket = volume_bulk_ticket();
        assert_ne!(ticket, 0, "the ticket was refused");
        assert!(volume_write_bulk(ticket, bytes), "the write was refused");
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        assert_eq!(
            volume_stage(ticket, len, series, instance, stack, kind, boundary),
            1,
            "the stage was refused"
        );
    }

    /// Stage one slice with the stack order the instance numbers give, the
    /// helper fixtures' own order: the instance number is the slice's
    /// position in the page's stack order, which for every fixture whose
    /// instance numbers run in the page's order is the stack order itself.
    /// The S3 tests stage explicit stack positions through `stage` instead.
    fn stage_slice(series: u32, instance: u32, spec: &SliceSpec) {
        stage(series, instance, instance, &slice_file(spec), 0, "");
    }

    /// The plan's AC1 fixture, Tests row 1: three axial slices, IOP
    /// `1\0\0\0\1\0`, PixelSpacing `0.8\1.6` (adjacent rows 0.8, adjacent
    /// columns 1.6, PS3.3 Table C.7-10), IPP of slice k `(0, 0, 10k)`,
    /// rows 3 by columns 4, the stored value of voxel `(i, j, k)`
    /// `100k + 10j + i`, PS3.3 C.7.6.2.1-1. Expected volume dims
    /// `[4, 3, 3]`, spacing `[1.6, 0.8, 10.0]`, origin `(0, 0, 0)`.
    fn stage_ac1(series: u32, slope: &'static str, intercept: &'static str) {
        for k in 0..3_u32 {
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 10.0],
                    rows: 3,
                    columns: 4,
                    pixel: ac1_pixels(k),
                    slope,
                    intercept,
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// One AC1 slice's pixel bytes, row-major: row j then column i, the
    /// stored value `100k + 10j + i`.
    fn ac1_pixels(k: u32) -> Vec<u8> {
        let mut pixel = Vec::new();
        for j in 0..3_u32 {
            for i in 0..4_u32 {
                let value = 100 * k + 10 * j + i;
                pixel.push(
                    u8::try_from(value).unwrap_or_else(|_| {
                        unreachable!("the fixture value {value} is at most 223")
                    }),
                );
            }
        }
        pixel
    }

    /// The plan's Fixture P, Tests row 6: a coronally acquired stack, IOP
    /// `1\0\0\0\0\-1`, three slices with IPP `(0, 10k, 0)`, the same
    /// PixelSpacing. Voxel `(i, j, k)` sits at `(1.6i, 10k, -0.8j)` and
    /// holds `100k + 10j + i`.
    fn stage_fixture_p(series: u32) {
        for k in 0..3_u32 {
            let mut pixel = Vec::new();
            for j in 0..3_u32 {
                for i in 0..4_u32 {
                    let value = 100 * k + 10 * j + i;
                    pixel.push(u8::try_from(value).unwrap_or_else(|_| {
                        unreachable!("the fixture value {value} is at most 223")
                    }));
                }
            }
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, f64::from(k) * 10.0, 0.0],
                    rows: 3,
                    columns: 4,
                    pixel,
                    iop: "1\\0\\0\\0\\0\\-1",
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// The plan's volume V, staged through the worker's own construct
    /// route: five axial slices, Rows 4 by Columns 4, IOP `1\0\0\0\1\0`,
    /// Pixel Spacing `0.5\0.5` (PS3.3 10.7.1.3's adjacent-row spacing
    /// first, then adjacent-column, both 0.5 mm) and IPP of slice k
    /// `(0, 0, 2k)`, so Equation C.7.6.2.1-1 places voxel `(i, j, k)` at
    /// `(0.5 i, 0.5 j, 2 k)` and the assembled volume is dims `(4, 4, 5)`
    /// at spacing `(0.5, 0.5, 2)` mm, origin `(0, 0, 0)`, identity
    /// direction. Every spacing is a power of two, so every cursor value
    /// below is exact in binary `f64`.
    fn stage_v_uid(series: u32, frame: &'static str) {
        for k in 0..5_u32 {
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 2.0],
                    rows: 4,
                    columns: 4,
                    pixel: vec![0_u8; 16],
                    spacing: "0.5\\0.5",
                    frame_of_reference: frame,
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// Volume V under the fixture's own Frame of Reference UID.
    fn stage_v(series: u32) {
        stage_v_uid(series, FRAME_OF_REFERENCE);
    }

    fn fusion_source(series: u32, handle: u32) -> super::fusion::FusionSource {
        super::fusion::FusionSource {
            series,
            handle,
            claim: 0,
        }
    }

    #[test]
    fn fusion_point_samples_each_decoded_source_at_one_held_patient_location()
    -> Result<(), VolumeRefusal> {
        reset();
        // PS3.3 C.7.6.2.1.1. Pixel (1,0) on the acquired base plane is
        // (1,0,2), halfway in both overlay column and slice coordinates.
        for (series, spacing, step, slices) in [
            (
                11,
                "0.5\\1",
                2.0,
                vec![[5; 4], [1, 1, 3, 4], [5; 4], [5; 4], [5; 4], [5; 4]],
            ),
            (
                12,
                "1\\2",
                4.0,
                vec![[10, 20, 30, 40], [50, 60, 70, 80], [90, 100, 110, 120]],
            ),
        ] {
            for (instance, pixel) in (0_u32..).zip(slices) {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * step],
                        pixel: pixel.to_vec(),
                        rows: 2,
                        columns: 2,
                        spacing,
                        spacing_between_slices: Some("5"),
                        slope: "2",
                        intercept: "100",
                        ..SliceSpec::default()
                    },
                );
            }
        }
        with_worker(|worker| {
            worker.bind_gpu_cell(0, 4.0, 4.0, 1.0)?;
            let base = worker.construct(11, 0)?;
            let ticket =
                worker.prepare_fusion(0, 1, [fusion_source(11, base), fusion_source(12, 0)])?;
            worker.commit_fusion(ticket)?;
            let base = worker
                .residencies
                .iter()
                .find(|source| source.series == 11)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            let plane = ocelli_volume::plane_from_named(&base.volume, PlaneName::Acquired, 1)
                .map_err(VolumeRefusal::Volume)?;
            for (pixel, point, values) in [
                ([0, 0], Pt::new(0.0, 0.0, 2.0), [1.0_f32, 30.0_f32]),
                ([1, 0], Pt::new(1.0, 0.0, 2.0), [1.0, 35.0]),
                ([0, 1], Pt::new(0.0, 0.5, 2.0), [3.0, 40.0]),
                ([1, 1], Pt::new(1.0, 0.5, 2.0), [4.0, 45.0]),
            ] {
                let result = worker.sample_fusion_point(ticket, &plane, pixel)?;
                assert_eq!(result.patient, point);
                assert_eq!(
                    result
                        .stored
                        .map(|value| value.map(|stored| stored.0.to_bits())),
                    values.map(|value| Some(value.to_bits()))
                );
            }
            for outside in [[2, 0], [0, 2]] {
                assert!(matches!(
                    worker.sample_fusion_point(ticket, &plane, outside),
                    Err(VolumeRefusal::NoSample)
                ));
            }
            let plane = ocelli_volume::plane_from_named(&base.volume, PlaneName::Acquired, 5)
                .map_err(VolumeRefusal::Volume)?;
            let result = worker.sample_fusion_point(ticket, &plane, [1, 0])?;
            assert_eq!(result.patient, Pt::new(1.0, 0.0, 10.0));
            assert_eq!(
                result
                    .stored
                    .map(|value| value.map(|stored| stored.0.to_bits())),
                [Some(5.0_f32.to_bits()), None]
            );
            Ok(())
        })
        .ok_or(VolumeRefusal::TableBusy)?
    }

    #[test]
    fn fusion_frame_identity_precedes_detached_geometry() -> Result<(), VolumeRefusal> {
        use super::fusion::stage::{
            volume_fusion_cancel_local, volume_fusion_claim_local, volume_fusion_stage_local,
        };

        for remote in [false, true] {
            reset();
            stage_v(11);
            stage_v(15);
            with_worker(|worker| {
                worker.bind_gpu_cell(0, 4.0, 4.0, 1.0)?;
                worker.bind_gpu_cell(1, 4.0, 4.0, 1.0)
            })
            .ok_or(VolumeRefusal::TableBusy)??;
            let base = volume_construct(11, 0);
            let peer = volume_construct(15, 1);
            assert_ne!(base, 0);
            assert_ne!(peer, 0);
            let back = fusion_source(11, base);
            for (series, frame, missing_tail) in [
                (12, "2.25.777", false),
                (13, FRAME_OF_REFERENCE, true),
                (14, FRAME_OF_REFERENCE, false),
            ] {
                let claim = if remote {
                    0
                } else {
                    let claim = volume_fusion_claim_local(0, 7, series);
                    assert_ne!(claim, 0);
                    claim
                };
                for index in 0..2_u32 {
                    let file = slice_file(&SliceSpec {
                        instance: index,
                        ipp: [0.0, 0.0, f64::from(index) * 2.0],
                        frame_of_reference: frame,
                        drop_frame_of_reference: missing_tail && index == 1,
                        // PS3.3 C.7.6.2.1.1. Two individually valid
                        // orientations, but a mixed axial/coronal volume.
                        iop: if index == 0 {
                            "1\\0\\0\\0\\1\\0"
                        } else {
                            "1\\0\\0\\0\\0\\1"
                        },
                        ..SliceSpec::default()
                    });
                    let body = if remote {
                        multipart(BOUNDARY, &file)
                    } else {
                        file
                    };
                    let len = u32::try_from(body.len()).map_err(|_| VolumeRefusal::Decode)?;
                    assert_ne!(volume_alloc(len), 0);
                    let bulk = volume_bulk_ticket();
                    assert!(volume_write_bulk(bulk, &body));
                    let staged = if remote {
                        let identity = format!("2.25.20301\n2.25.20302\n2.25.203.{index}");
                        volume_stage_remote(bulk, len, series, index, index, BOUNDARY, &identity)
                    } else {
                        volume_fusion_stage_local(bulk, len, series, index, index, claim)
                    };
                    assert_eq!(staged, 1);
                }
                let front = super::fusion::FusionSource {
                    series,
                    handle: 0,
                    claim,
                };
                let actual = with_worker(|worker| worker.prepare_fusion(0, 7, [back, front]))
                    .ok_or(VolumeRefusal::TableBusy)?;
                if series == 14 {
                    assert!(
                        matches!(
                            actual,
                            Err(VolumeRefusal::Volume(VolumeError::NotOneVolume))
                        ),
                        "same-frame control must reach the geometry refusal: {actual:?}"
                    );
                } else {
                    assert!(
                        matches!(actual, Err(VolumeRefusal::FusionFrame)),
                        "remote={remote} series={series} wrong refusal: {actual:?}"
                    );
                }
                assert_eq!(volume_residency(series), 0);
                assert_eq!(volume_residency(11), base);
                assert_eq!(volume_residency(15), peer);
                assert_eq!(staged_count(series), Some(2));
                if remote {
                    assert_eq!(volume_discard_remote_stage(series), 1);
                } else {
                    assert!(volume_fusion_cancel_local(0, 7, series, claim));
                }
                assert_eq!(staged_count(series), None);
            }
        }
        Ok(())
    }

    #[test]
    fn fusion_local_stage_requires_exact_claim_without_affecting_ordinary_or_remote_bytes()
    -> Result<(), VolumeRefusal> {
        use super::fusion::stage::{
            volume_fusion_cancel_local, volume_fusion_claim_local, volume_fusion_stage_local,
        };

        reset();
        stage_v(11);
        stage_v(12);
        let remote_len = 5;
        assert_ne!(volume_alloc(remote_len), 0);
        let remote_ticket = volume_bulk_ticket();
        let remote_identity = "2.25.20301\n2.25.20302\n2.25.203.0";
        assert_eq!(
            volume_stage_remote(
                remote_ticket,
                remote_len,
                13,
                0,
                0,
                BOUNDARY,
                remote_identity
            ),
            1
        );
        with_worker(|worker| {
            worker.bind_gpu_cell(0, 4.0, 4.0, 1.0)?;
            worker.bind_gpu_cell(1, 4.0, 4.0, 1.0)
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        let base = volume_construct(11, 0);
        assert_ne!(base, 0);
        for used in [0, 11, 12, 13] {
            assert_eq!(volume_fusion_claim_local(0, 3, used), 0);
            assert_eq!(volume_refusal_code(), VolumeRefusal::WrongResidency.code());
        }
        let claim = volume_fusion_claim_local(0, 3, 14);
        assert_ne!(claim, 0);
        assert_eq!(volume_fusion_claim_local(1, 3, 15), 0);
        assert_eq!(volume_fusion_claim_local(0, 2, 15), 0);
        for index in 0..3_u32 {
            let file = slice_file(&SliceSpec {
                instance: index,
                ipp: [0.0, 0.0, f64::from(index) * 2.0],
                ..SliceSpec::default()
            });
            let len = u32::try_from(file.len()).unwrap_or(u32::MAX);
            assert_ne!(volume_alloc(len), 0);
            let bulk = volume_bulk_ticket();
            assert!(volume_write_bulk(bulk, &file));
            assert_eq!(volume_stage(bulk, len, 14, index, index, 0, ""), 0);
            assert_eq!(
                volume_stage_remote(bulk, len, 14, index, index, BOUNDARY, remote_identity),
                0
            );
            assert_eq!(
                volume_fusion_stage_local(bulk, len, 14, index, index, claim + 1),
                0
            );
            assert_eq!(volume_bulk_ticket(), bulk);
            assert_eq!(
                volume_fusion_stage_local(bulk, len, 14, index, index, claim),
                1
            );
        }
        assert_eq!(volume_construct(14, 0), 0);
        assert_eq!(volume_refusal_code(), VolumeRefusal::FusionStale.code());
        assert_eq!(volume_discard_remote_stage(14), 0);
        assert!(!volume_fusion_cancel_local(1, 3, 14, claim));
        assert!(!volume_fusion_cancel_local(0, 2, 14, claim));
        let back = fusion_source(11, base);
        let front = super::fusion::FusionSource {
            series: 14,
            handle: 0,
            claim,
        };
        with_worker(|worker| {
            assert!(matches!(
                worker.prepare_fusion(0, 3, [back, fusion_source(14, 0)]),
                Err(VolumeRefusal::FusionStale)
            ));
            assert!(matches!(
                worker.prepare_fusion(0, 2, [back, front]),
                Err(VolumeRefusal::FusionStale)
            ));
            let ticket = worker.prepare_fusion(0, 3, [back, front])?;
            worker.commit_fusion(ticket)
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        assert_ne!(volume_residency(14), 0);
        assert!(!volume_fusion_cancel_local(0, 3, 14, claim));
        let abandoned = volume_fusion_claim_local(0, 3, 15);
        assert_ne!(abandoned, 0);
        assert_ne!(volume_alloc(1), 0);
        assert_eq!(
            volume_fusion_stage_local(volume_bulk_ticket(), 1, 15, 0, 0, abandoned),
            1
        );
        assert!(volume_fusion_cancel_local(0, 3, 15, abandoned));
        assert!(!volume_fusion_cancel_local(0, 3, 15, abandoned));
        assert_eq!(volume_construct(15, 0), 0);
        assert_eq!(volume_refusal_code(), VolumeRefusal::NotStaged.code());
        assert_eq!(volume_residency(11), base);
        assert_ne!(volume_residency(14), 0);
        assert_ne!(volume_construct(12, 1), 0);
        assert_eq!(volume_discard_remote_stage(13), 1);
        Ok(())
    }

    #[test]
    fn fusion_local_stage_replacement_refunds_bytes_and_stale_claim_cannot_cancel_retry()
    -> Result<(), VolumeRefusal> {
        use super::fusion::stage::{
            volume_fusion_cancel_local, volume_fusion_claim_local, volume_fusion_stage_local,
        };

        reset();
        with_worker(|worker| {
            worker.residency_budget = 4;
            worker.bind_gpu_cell(0, 4.0, 4.0, 1.0)
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        let abandoned = volume_fusion_claim_local(0, 1, 20);
        let peer = volume_fusion_claim_local(0, 1, 21);
        assert_ne!(abandoned, 0);
        assert_ne!(peer, 0);
        assert_ne!(volume_alloc(4), 0);
        assert_eq!(
            volume_fusion_stage_local(volume_bulk_ticket(), 4, 20, 0, 0, abandoned),
            1
        );
        assert_ne!(volume_alloc(1), 0);
        let held_bulk = volume_bulk_ticket();
        assert_eq!(volume_fusion_stage_local(held_bulk, 1, 21, 0, 0, peer), 0);
        assert_eq!(volume_refusal_code(), VolumeRefusal::FusionBudget.code());
        let newer = volume_fusion_claim_local(0, 2, 22);
        assert_ne!(newer, 0);
        assert_eq!(volume_fusion_stage_local(held_bulk, 1, 22, 0, 0, newer), 1);
        let retry = volume_fusion_claim_local(0, 2, 20);
        assert_ne!(retry, abandoned);
        assert_ne!(retry, 0);
        assert!(!volume_fusion_cancel_local(0, 2, 20, abandoned));
        with_worker(|worker| worker.retire_fusion_viewport(0)).ok_or(VolumeRefusal::TableBusy)?;
        assert!(!volume_fusion_cancel_local(0, 2, 20, retry));
        assert_eq!(volume_construct(22, 0), 0);
        assert_eq!(volume_refusal_code(), VolumeRefusal::NotStaged.code());
        Ok(())
    }

    #[test]
    fn recovery_retires_encoded_fusion_leases_before_any_cell_is_reshown()
    -> Result<(), VolumeRefusal> {
        use super::fusion::stage::{
            volume_fusion_cancel_local, volume_fusion_claim_local, volume_fusion_stage_local,
        };

        reset();
        for series in [11, 12, 15] {
            stage_v(series);
        }
        let remote_len = 5;
        assert_ne!(volume_alloc(remote_len), 0);
        assert_eq!(
            volume_stage_remote(
                volume_bulk_ticket(),
                remote_len,
                16,
                0,
                0,
                BOUNDARY,
                "2.25.20301\n2.25.20302\n2.25.203.0"
            ),
            1
        );
        let base = with_worker(|worker| {
            worker.bind_gpu_cell(0, 4.0, 4.0, 1.0)?;
            let base = worker.construct(11, 0)?;
            let ticket =
                worker.prepare_fusion(0, 7, [fusion_source(11, base), fusion_source(12, 0)])?;
            worker.commit_fusion(ticket)?;
            Ok(base)
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        let front = volume_residency(12);
        assert_ne!(front, 0);
        let claims = [13, 14].map(|series| {
            let claim = volume_fusion_claim_local(0, 7, series);
            assert_ne!(claim, 0);
            assert_ne!(volume_alloc(1), 0);
            assert_eq!(
                volume_fusion_stage_local(volume_bulk_ticket(), 1, series, 0, 0, claim),
                1
            );
            (series, claim)
        });
        with_worker(|worker| {
            assert!(
                worker.reshow_entries().is_empty(),
                "the bound cell has no ordinary held plane yet"
            );
            assert!(worker.fusion.pins(u64::from(base)));
            assert!(worker.fusion.pins(u64::from(front)));
            assert_eq!(worker.cell_residency(0), Some(u64::from(base)));
        })
        .ok_or(VolumeRefusal::TableBusy)?;
        for (series, claim) in claims {
            assert!(!volume_fusion_cancel_local(0, 7, series, claim));
            assert_eq!(volume_construct(series, 1), 0);
            assert_eq!(volume_refusal_code(), VolumeRefusal::NotStaged.code());
            assert_ne!(volume_alloc(1), 0);
            let bulk = volume_bulk_ticket();
            assert_eq!(volume_fusion_stage_local(bulk, 1, series, 0, 0, claim), 0);
            assert_eq!(volume_refusal_code(), VolumeRefusal::FusionStale.code());
            assert_eq!(volume_release_bulk(bulk), 1);
            let retry = volume_fusion_claim_local(0, 7, series);
            assert_ne!(retry, 0);
            assert_ne!(retry, claim);
            with_worker(|worker| {
                let retired = super::fusion::FusionSource {
                    series,
                    handle: 0,
                    claim,
                };
                assert!(matches!(
                    worker.prepare_fusion(0, 7, [fusion_source(11, base), retired]),
                    Err(VolumeRefusal::FusionStale)
                ));
            })
            .ok_or(VolumeRefusal::TableBusy)?;
            assert!(volume_fusion_cancel_local(0, 7, series, retry));
        }
        assert_eq!(volume_residency(11), base);
        assert_eq!(volume_residency(12), front);
        assert_ne!(volume_construct(15, 1), 0);
        assert_eq!(volume_discard_remote_stage(16), 1);
        Ok(())
    }

    #[test]
    fn fusion_recovery_releases_pending_pair_and_preserves_committed_pins()
    -> Result<(), VolumeRefusal> {
        reset();
        for series in [17, 18, 19] {
            stage_v(series);
        }
        with_worker(|worker| -> Result<(), VolumeRefusal> {
            worker.bind_gpu_cell(0, 640.0, 480.0, 1.0)?;
            let base = worker.construct(17, 0)?;
            let back = fusion_source(17, base);
            let active = worker.prepare_fusion(0, 8, [back, fusion_source(18, 0)])?;
            worker.commit_fusion(active)?;
            let held = worker.residency_of_series(18);
            assert_ne!(held, 0);
            let pending = worker.prepare_fusion(0, 9, [back, fusion_source(19, 0)])?;
            assert_ne!(worker.residency_of_series(19), 0);

            worker.reshow_entries();
            assert_eq!(worker.residency_of_series(19), 0);
            assert!(!worker.cancel_fusion(pending));
            assert_eq!(worker.residency_of_series(17), base);
            assert_eq!(worker.residency_of_series(18), held);
            assert_eq!(worker.cell_residency(0), Some(u64::from(base)));
            assert!(worker.cancel_fusion(active));
            assert_eq!(worker.residency_of_series(18), 0);
            Ok(())
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        Ok(())
    }

    #[test]
    fn fusion_pair_pins_both_sources_without_taking_an_ordinary_cell() -> Result<(), VolumeRefusal>
    {
        reset();
        stage_v(11);
        stage_v(12);
        stage_v(13);
        let base = volume_construct(11, 0);
        let overlay = volume_construct(12, 1);
        assert_ne!(base, 0);
        assert_ne!(overlay, 0);

        with_worker(|worker| -> Result<(), VolumeRefusal> {
            worker.bind_gpu_cell(0, 640.0, 480.0, 1.0)?;
            worker.bind_gpu_cell(1, 640.0, 480.0, 1.0)?;
            // A usual adopt sets the linked cell from that exact resident.
            worker.construct(11, 0)?;
            worker.construct(12, 1)?;
            worker.set_residency_budget(160);
            let sources = [fusion_source(11, base), fusion_source(12, overlay)];
            let pending = worker.prepare_fusion(0, 5, sources)?;
            assert_eq!(worker.cell_residency(0), Some(u64::from(base)));
            assert_eq!(worker.cell_residency(1), Some(u64::from(overlay)));
            assert_eq!(
                worker.prepare_fusion(1, 9, sources),
                Err(VolumeRefusal::FusionActive)
            );
            worker.commit_fusion(pending)?;
            assert!(worker.release(12, 1));
            assert_eq!(worker.residency_of_series(12), overlay);
            assert!(matches!(
                worker.construct(13, 0),
                Err(VolumeRefusal::Volume(VolumeError::ResidencyExceeded { .. }))
            ));
            assert_eq!(worker.residency_of_series(11), base);
            assert!(worker.cancel_fusion(pending));
            assert_eq!(worker.residency_of_series(12), 0);
            assert_eq!(worker.residency_of_series(11), base);
            assert!(!worker.cancel_fusion(pending));
            assert!(worker.construct(13, 0).is_ok());
            Ok(())
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        Ok(())
    }

    #[test]
    fn fusion_detached_replacement_refuses_atomically_and_releases_exact_tickets()
    -> Result<(), VolumeRefusal> {
        reset();
        stage_v(21);
        stage_v(22);
        stage_v_uid(23, "2.25.9876");
        stage_v(24);
        stage_v(25);
        with_worker(|worker| -> Result<(), VolumeRefusal> {
            worker.bind_gpu_cell(0, 640.0, 480.0, 1.0)?;
            let base = worker.construct(21, 0)?;
            worker.set_residency_budget(160);
            let staged = [fusion_source(21, base), fusion_source(22, 0)];
            let first = worker.prepare_fusion(0, 11, staged)?;
            worker.commit_fusion(first)?;
            let overlay = worker.residency_of_series(22);

            assert!(matches!(
                worker.prepare_fusion(0, 12, [staged[0], fusion_source(24, 0)]),
                Err(VolumeRefusal::Volume(VolumeError::ResidencyExceeded { .. }))
            ));
            assert_eq!(worker.residency_of_series(24), 0);
            assert_eq!(worker.residency_of_series(22), overlay);
            assert_eq!(worker.cell_residency(0), Some(u64::from(base)));

            worker.set_residency_budget(400);
            assert_eq!(
                worker.prepare_fusion(0, 12, [staged[0], fusion_source(23, 0)]),
                Err(VolumeRefusal::FusionFrame)
            );
            assert_eq!(worker.residency_of_series(23), 0);
            assert_eq!(
                worker.prepare_fusion(0, 12, [staged[0], fusion_source(22, base)]),
                Err(VolumeRefusal::WrongResidency)
            );
            let pending = worker.prepare_fusion(0, 12, [staged[0], fusion_source(24, 0)])?;
            let cancelled = worker.residency_of_series(24);
            assert_ne!(cancelled, 0);
            assert_ne!(cancelled, overlay);
            assert_eq!(worker.commit_fusion(first), Err(VolumeRefusal::FusionStale));
            assert!(worker.cancel_fusion(pending));
            assert_eq!(worker.residency_of_series(24), 0);
            assert_eq!(worker.residency_of_series(22), overlay);
            assert_eq!(
                worker.prepare_fusion(0, 11, staged),
                Err(VolumeRefusal::FusionStale)
            );
            assert_eq!(
                worker.commit_fusion(pending),
                Err(VolumeRefusal::FusionStale)
            );

            let replacement = worker.prepare_fusion(0, 12, [staged[0], fusion_source(25, 0)])?;
            worker.commit_fusion(replacement)?;
            assert_eq!(worker.residency_of_series(22), 0);
            assert_ne!(worker.residency_of_series(25), 0);
            assert!(worker.release(21, 0));
            assert_eq!(worker.residency_of_series(21), 0);
            assert_eq!(worker.residency_of_series(25), 0);
            assert!(!worker.cancel_fusion(replacement));
            Ok(())
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        Ok(())
    }

    #[test]
    fn fusion_pair_budgets_two_detached_sources_and_deduplicates_shared_storage()
    -> Result<(), VolumeRefusal> {
        reset();
        stage_v(31);
        stage_v(32);
        stage_v(33);
        with_worker(|worker| -> Result<(), VolumeRefusal> {
            worker.bind_gpu_cell(0, 640.0, 480.0, 1.0)?;
            worker.bind_cpu_cell(1, 640.0, 480.0, 1.0)?;
            let both = [fusion_source(31, 0), fusion_source(32, 0)];
            assert_eq!(
                worker.prepare_fusion(1, 1, both),
                Err(VolumeRefusal::TierCUnavailable)
            );
            worker.set_residency_budget(159);
            assert!(matches!(
                worker.prepare_fusion(0, 1, both),
                Err(VolumeRefusal::Volume(VolumeError::ResidencyExceeded { .. }))
            ));
            assert_eq!(worker.residency_of_series(31), 0);
            assert_eq!(worker.residency_of_series(32), 0);
            worker.set_residency_budget(160);
            let exact = worker.prepare_fusion(0, 1, both)?;
            assert_ne!(worker.residency_of_series(31), 0);
            assert_ne!(worker.residency_of_series(32), 0);
            assert_eq!(worker.cell_residency(0), Some(0));
            assert!(worker.cancel_fusion(exact));
            assert_eq!(worker.residency_of_series(31), 0);
            assert_eq!(worker.residency_of_series(32), 0);

            worker.set_residency_budget(80);
            let shared = worker.prepare_fusion(0, 2, [fusion_source(33, 0); 2])?;
            worker.commit_fusion(shared)?;
            assert_ne!(worker.residency_of_series(33), 0);
            worker.retire_fusion_viewport(0);
            assert_eq!(worker.residency_of_series(33), 0);
            Ok(())
        })
        .ok_or(VolumeRefusal::TableBusy)??;
        Ok(())
    }

    /// The same volume with the page's stack order reversed: the slice at
    /// stack position p carries IPP `(0, 0, 2 (4 - p))`, so Equation
    /// C.7.6.2.1-1 sorts it to spatial slice `4 - p` and the residency's
    /// `stack_slice` maps stack position p to spatial slice `4 - p`.
    fn stage_v_reverse(series: u32) {
        for p in 0..5_u32 {
            stage_slice(
                series,
                p,
                &SliceSpec {
                    instance: p,
                    ipp: [0.0, 0.0, f64::from(4 - p) * 2.0],
                    rows: 4,
                    columns: 4,
                    pixel: vec![0_u8; 16],
                    spacing: "0.5\\0.5",
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// A three-millimetre eight-slice axial series, Rows 4 by Columns 4,
    /// IOP `1\0\0\0\1\0`, Pixel Spacing `0.5\0.5` and IPP of slice k
    /// `(0, 0, 3k)`, so Equation C.7.6.2.1-1 places voxel `(i, j, k)` at
    /// `(0.5 i, 0.5 j, 3 k)`. The 3 mm slice spacing is the spacing the D1
    /// lead ruling needs: a 5 mm offset at k = 7 reads exactly through the
    /// hold's own offset and not exactly through a product rebuilt from
    /// the index.
    fn stage_spacing3(series: u32) {
        for k in 0..8_u32 {
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 3.0],
                    rows: 4,
                    columns: 4,
                    pixel: vec![0_u8; 16],
                    spacing: "0.5\\0.5",
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// One little-endian `f64` read back out of a byte run, without
    /// indexing, the `le_u32` pattern.
    fn le_f64(bytes: &[u8], offset: usize) -> f64 {
        bytes
            .get(offset..offset + 8)
            .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
            .map_or(0.0, f64::from_le_bytes)
    }

    /// The cursor record's fixed layout, F-252 slice D: one fixed header,
    /// the source point as three `f64` at 0..24 and the source's Frame of
    /// Reference UID as at most 64 bytes, NUL-padded, at 24..88, then one
    /// fixed record per target, the residency id `u64` at 0..8, the held
    /// plane's stamp mode `u32` at 8..12, the stamp's still index `f64` at
    /// 12..20, the two oblique angles `f32` at 20..28, the status `u32` at
    /// 28..32, the moved index in the page's terms `f64` at 32..40, the
    /// signed distance in millimetres `f64` at 40..48, the page point as
    /// two `f64` at 48..64, the threshold flag `u8` at 64 and the outside
    /// flag `u8` at 65, little-endian throughout.
    const CURSOR_HEADER_BYTES: usize = 88;
    const CURSOR_TARGET_BYTES: usize = 68;

    /// One target record's fields, read back through the pinned offsets,
    /// the workspace denying `indexing_slicing` so every read goes
    /// through the `le_*` helpers.
    struct CursorView {
        residency: u64,
        mode: u32,
        index: f64,
        status: u32,
        moved_index: f64,
        distance_mm: f64,
        page: [f64; 2],
        threshold: u8,
        outside: u8,
    }

    /// One target record by index, or a zero record the assertions
    /// refuse.
    fn cursor_target(record: &[u8], index: usize) -> CursorView {
        let start = CURSOR_HEADER_BYTES + index * CURSOR_TARGET_BYTES;
        CursorView {
            residency: bytes_to_u64(record, start),
            mode: le_u32(record, start + 8),
            index: le_f64(record, start + 12),
            status: le_u32(record, start + 28),
            moved_index: le_f64(record, start + 32),
            distance_mm: le_f64(record, start + 40),
            page: [le_f64(record, start + 48), le_f64(record, start + 56)],
            threshold: record.get(start + 64).copied().unwrap_or(0),
            outside: record.get(start + 65).copied().unwrap_or(0),
        }
    }

    /// The cursor reply's header: the source point and the source UID
    /// text, the frame field stopping at its first NUL, the record's own
    /// padding.
    fn cursor_header(record: &[u8]) -> ([f64; 3], String) {
        let point = [le_f64(record, 0), le_f64(record, 8), le_f64(record, 16)];
        let frame = record
            .get(24..CURSOR_HEADER_BYTES)
            .unwrap_or(&[])
            .split(|byte| *byte == 0)
            .next()
            .unwrap_or(&[]);
        (point, String::from_utf8_lossy(frame).into_owned())
    }

    /// The exact-equality form the fixture rows use: every hand value is
    /// a power of two or an exact binary sum, so only a wrong result
    /// fails, and a signed zero reads through its own bits.
    fn assert_exact(actual: f64, expected: f64, label: &str) {
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{label}: got {actual}, expected {expected}"
        );
    }

    /// One little-endian `u32` read back out of a byte run, without
    /// indexing. The workspace runs clippy with `-D warnings` and
    /// `indexing_slicing` is a warning, so a test that indexes is a test
    /// that fails the gate.
    fn le_u32(bytes: &[u8], offset: usize) -> u32 {
        bytes
            .get(offset..offset + 4)
            .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
            .map_or(0, u32::from_le_bytes)
    }

    /// `N` bytes read back out of one event's 32-byte payload.
    fn payload_bytes<const N: usize>(payload: &[u8; 32], offset: usize) -> [u8; N] {
        payload
            .get(offset..offset + N)
            .and_then(|slot| <[u8; N]>::try_from(slot).ok())
            .unwrap_or([0; N])
    }

    /// One event by index, or a zero event the assertions refuse. The
    /// test's own reads go through `get`, the workspace denying
    /// `indexing_slicing`.
    fn event(events: &[(u32, u32, [u8; 32])], index: usize) -> (u32, u32, [u8; 32]) {
        events.get(index).copied().unwrap_or((0, 0, [0; 32]))
    }

    /// The refusal code at one event's payload bytes 8..12.
    fn refusal_code(events: &[(u32, u32, [u8; 32])], index: usize) -> u32 {
        u32::from_le_bytes(payload_bytes::<4>(&event(events, index).2, 8))
    }

    /// The pending events as `(kind, viewport, payload)` triples.
    fn drained_events() -> Vec<(u32, u32, [u8; 32])> {
        let drained = volume_drain_events();
        // The copy's head field is the pending count, so the reader walks
        // a linear prefix of `pending` events after the 16-byte header.
        let pending = le_u32(&drained, EVENT_RING_PENDING_OFFSET);
        let mut events = Vec::new();
        for index in 0..usize::try_from(pending).unwrap_or(0) {
            let start = EVENT_HEADER_BYTES + index * EVENT_STRIDE;
            let kind = le_u32(&drained, start + EVENT_KIND_OFFSET);
            let viewport = le_u32(&drained, start + EVENT_VIEWPORT_OFFSET);
            let payload: [u8; 32] = drained
                .get(start + EVENT_PAYLOAD_OFFSET..start + EVENT_PAYLOAD_OFFSET + 32)
                .and_then(|slot| <[u8; 32]>::try_from(slot).ok())
                .unwrap_or([0; 32]);
            events.push((kind, viewport, payload));
        }
        events
    }

    /// One residency's id and holds by series key, or empty evidence the
    /// assertions refuse. The reads go through `iter().find()`, the
    /// workspace denying `indexing_slicing`.
    fn residency_holds(series: u32) -> (u64, Vec<u32>) {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .map(|residency| (residency.id, residency.holds.clone()))
        })
        .unwrap_or(None)
        .unwrap_or((0, Vec::new()))
    }

    /// How many residencies the table holds.
    fn residency_count() -> usize {
        with_worker(|worker| Some(worker.residencies.len()))
            .unwrap_or(Some(0))
            .unwrap_or(0)
    }

    /// One residency's initial window as `(centre, width, function)`, or
    /// `None` the assertions refuse.
    fn residency_window(handle: u64) -> Option<(f32, f32, VoiFunction)> {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.id == handle)
                .and_then(|residency| residency.initial_window)
                .map(|window| (window.centre, window.width, window.function))
        })
        .unwrap_or(None)
    }

    /// One residency's own sample set, the set the construct pooled, or
    /// empty evidence the assertions refuse. N1: the set is read from the
    /// residency, never recomputed beside the window it explains.
    fn residency_sampled(handle: u64) -> Vec<usize> {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.id == handle)
                .map(|residency| residency.sampled.clone())
        })
        .unwrap_or(None)
        .unwrap_or_default()
    }

    /// One residency's volume geometry by series key, or zero evidence the
    /// assertions refuse.
    fn residency_geometry(series: u32) -> ([u32; 3], [f64; 3], [f64; 3]) {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .map(|residency| {
                    (
                        residency.volume.dims,
                        residency.volume.spacing,
                        [
                            residency.volume.origin.x,
                            residency.volume.origin.y,
                            residency.volume.origin.z,
                        ],
                    )
                })
        })
        .unwrap_or(None)
        .unwrap_or(([0; 3], [0.0; 3], [0.0; 3]))
    }

    /// One residency's slice bytes by series key and sorted slice index, or
    /// None the assertions refuse. The reads go through `iter().find()`,
    /// the workspace denying `indexing_slicing`.
    fn residency_slice(series: u32, index: usize) -> Option<Vec<u8>> {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .and_then(|residency| {
                    let index = u32::try_from(index).ok()?;
                    residency
                        .volume
                        .data
                        .slice(index)
                        .map(|slice| slice.to_vec())
                })
        })
        .unwrap_or(None)
    }

    /// One series' staged instance count, or None when nothing is staged.
    /// The reads go through `iter().find()`, the workspace denying
    /// `indexing_slicing`.
    fn staged_count(series: u32) -> Option<usize> {
        with_worker(|worker| {
            worker
                .staged
                .iter()
                .find(|set| set.series == series)
                .map(|set| set.instances.len())
        })
        .unwrap_or(None)
    }

    /// One viewport's facts as the cell holds them, the test's own view.
    #[derive(Clone, Debug, PartialEq)]
    struct FactsView {
        residency: u64,
        width: u32,
        height: u32,
        column_mm: f64,
        row_mm: f64,
        absent: u32,
        letters: [char; 4],
    }

    /// One viewport's facts, or evidence the assertions refuse. The reads
    /// go through `get` and `iter().find()`, the workspace denying
    /// `indexing_slicing`.
    fn cell_facts(viewport: u32) -> Option<FactsView> {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            let cell = worker.cells.get(index).and_then(Option::as_ref)?;
            let facts = cell.facts.as_ref()?;
            let letter = |at: usize| facts.letters.get(at).and_then(|l| l.chars().next());
            Some(FactsView {
                residency: facts.residency,
                width: facts.width,
                height: facts.height,
                column_mm: facts.column_mm,
                row_mm: facts.row_mm,
                absent: facts.absent,
                letters: match (letter(0), letter(1), letter(2), letter(3)) {
                    (Some(a), Some(b), Some(c), Some(d)) => [a, b, c, d],
                    _ => return None,
                },
            })
        })
        .unwrap_or(None)
    }

    /// Unwrap an `Option` the assertions have already argued for, the
    /// test module's one escape hatch, the workspace denying
    /// `expect_used`.
    fn require<T>(value: Option<T>, label: &str) -> T {
        match value {
            Some(value) => value,
            None => unreachable!("{label}"),
        }
    }

    /// One viewport's presented RGBA bytes, the tier C slot's output.
    fn cell_bytes(viewport: u32) -> Vec<u8> {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            let cell = worker.cells.get(index).and_then(Option::as_ref)?;
            let slot = cell.cpu.as_ref()?;
            Some(slot.bytes.clone())
        })
        .unwrap_or(None)
        .unwrap_or_default()
    }

    /// One viewport's held plane's sample bits, the evidence a window
    /// change did not re-reslice. The samples are f32 bits, x-fastest.
    fn cell_sample_bits(viewport: u32) -> Vec<u32> {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            let cell = worker.cells.get(index).and_then(Option::as_ref)?;
            let held = cell.held.as_ref()?;
            Some(
                held.image
                    .samples
                    .iter()
                    .map(|sample| match *sample {
                        PlaneSample::Present(value) => value.to_bits(),
                        PlaneSample::Absent => 0,
                    })
                    .collect(),
            )
        })
        .unwrap_or(None)
        .unwrap_or_default()
    }

    /// One viewport's cell generation.
    fn cell_generation(viewport: u32) -> u32 {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            worker
                .cells
                .get(index)
                .and_then(Option::as_ref)
                .map(|cell| cell.generation)
        })
        .unwrap_or(None)
        .unwrap_or(0)
    }

    /// One cell's recorded CSS box as `(css_width, css_height, dpr)`, the
    /// evidence the worker half of a resize leaves behind.
    fn cell_css_box(viewport: u32) -> Option<(f64, f64, f64)> {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            let cell = worker.cells.get(index).and_then(Option::as_ref)?;
            Some((cell.css_width, cell.css_height, cell.dpr))
        })
        .unwrap_or(None)
    }

    /// The probe record decoded: residency id, modality value, patient
    /// point. The offsets are the fixed record's own.
    fn decoded_probe(record: &[u8]) -> (u64, f32, [f64; 3]) {
        let residency = bytes_to_u64(record, 0);
        let value = f32::from_le_bytes(
            record
                .get(8..12)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        let x = f64::from_le_bytes(
            record
                .get(12..20)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        let y = f64::from_le_bytes(
            record
                .get(20..28)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        let z = f64::from_le_bytes(
            record
                .get(28..36)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        (residency, value, [x, y, z])
    }

    fn bytes_to_u64(record: &[u8], offset: usize) -> u64 {
        u64::from_le_bytes(
            record
                .get(offset..offset + 8)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        )
    }

    /// Bind `count` tier C cells at one CSS box, the host test's way.
    fn bind_cpu_cells(count: u32, css_width: f64, css_height: f64) {
        for viewport in 0..count {
            let bound = with_worker(|worker| {
                worker
                    .bind_cpu_cell(viewport, css_width, css_height, 1.0)
                    .is_ok()
            })
            .unwrap_or(false);
            assert!(bound, "the cell bind was refused");
        }
    }

    /// One viewport's held plane image, the direct reference's input.
    fn cell_held_image(viewport: u32) -> OrthoImage {
        with_worker(|worker| {
            let index = usize::try_from(viewport).ok()?;
            let cell = worker.cells.get(index).and_then(Option::as_ref)?;
            Some(cell.held.as_ref()?.image.clone())
        })
        .unwrap_or(None)
        .unwrap_or(OrthoImage {
            width: 0,
            height: 0,
            column_mm: 0.0,
            row_mm: 0.0,
            samples: Vec::new(),
        })
    }

    /// The identity-modality presentation under one hand-computed window,
    /// PS3.3 C.11.1 and C.11.2.1.2, the reference chain of the fixtures
    /// whose slices carry no rescale.
    fn identity_presentation(centre: f32, width: f32) -> Presentation {
        let modality = match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
            Ok(value) => value,
            Err(_) => unreachable!("the identity rescale is in domain"),
        };
        let window = match VoiTransform::new(
            None,
            &[centre],
            &[width],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        ) {
            Ok(value) => value,
            Err(_) => unreachable!("the fixture window is in domain"),
        };
        let chain = match LutChain::new(
            modality,
            window,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        ) {
            Ok(value) => value,
            Err(_) => unreachable!("the monochrome chain is in domain"),
        };
        Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        )
    }

    #[test]
    fn the_residency_budget_is_pinned_and_holds_the_largest_corpus_series() {
        // The plan's residency ruling: the value is chosen by the
        // implementer from the largest corpus series the worker must hold,
        // recorded with its reason beside the constant and pinned by a
        // test. 256 MiB against the measured 6,242,400 bytes. The pins are
        // const, so they hold at compile time and the test names them.
        const BUDGET_IS_256_MIB: () = assert!(VOLUME_RESIDENCY_BYTES == 268_435_456);
        const BUDGET_HOLDS_THE_CORPUS_SERIES: () =
            assert!(VOLUME_RESIDENCY_BYTES > CORPUS_LARGEST_SERIES_BYTES);
        let () = BUDGET_IS_256_MIB;
        let () = BUDGET_HOLDS_THE_CORPUS_SERIES;
    }

    #[test]
    fn staging_takes_a_ticketed_slot_and_a_foreign_ticket_is_refused() {
        reset();
        let bytes = [10_u8, 11, 12, 13, 14, 15];
        let address = volume_alloc(u32::try_from(bytes.len()).unwrap_or(0));
        assert_ne!(address, 0);
        let ticket = volume_bulk_ticket();
        assert_ne!(ticket, 0);
        assert!(volume_write_bulk(ticket, &bytes));

        // A second allocation while one is outstanding is refused and
        // keeps the first, in the session's shape.
        assert_eq!(volume_alloc(6), 0);

        // A foreign ticket is refused by 0 and leaves the slot, the
        // session's release_bulk rule. Ticket 0 is never current.
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        assert_eq!(volume_stage(ticket.wrapping_add(1), len, 9, 0, 0, 0, ""), 0);
        assert_eq!(volume_stage(0, len, 9, 0, 0, 0, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // A length that is not the allocated one is refused.
        assert_eq!(volume_stage(ticket, 5, 9, 0, 0, 0, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // A kind that is neither 0 nor 1 is refused, and a multipart body
        // without its boundary is refused.
        assert_eq!(volume_stage(ticket, 6, 9, 0, 0, 2, ""), 0);
        assert_eq!(volume_stage(ticket, 6, 9, 0, 0, 1, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // The current ticket stages the bytes and consumes the slot.
        assert_eq!(volume_stage(ticket, 6, 9, 0, 0, 0, ""), 1);
        assert_eq!(volume_bulk_ticket(), 0);

        // The consumed slot frees the next allocation.
        assert_ne!(volume_alloc(1), 0);
        assert_ne!(volume_bulk_ticket(), 0);
        assert_eq!(volume_release_bulk(0), 0);
    }

    #[test]
    fn construct_refuses_an_empty_staged_set_by_name() {
        reset();
        assert_eq!(volume_construct(42, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, 3, "the refused kind");
        assert_eq!(event(&events, 0).1, 1, "the asking viewport");
        assert_eq!(refusal_code(&events, 0), 2, "NotStaged");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn restaging_an_index_replaces_its_slot() {
        // The plan's ownership row: a later stage of the same index
        // replaces the slot, the legitimate-replacement rule of decode's
        // stage, so the constructed volume holds the second bytes. A
        // refusal that kept both copies would answer RepeatedIndex, and a
        // replacement that kept the first bytes would fail the assertion.
        reset();
        stage_slice(
            3,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                ..SliceSpec::default()
            },
        );
        stage_slice(
            3,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: vec![20, 21, 22, 23, 24, 25],
                ..SliceSpec::default()
            },
        );
        // The second stage of index 0 replaces the first: same geometry,
        // different bytes.
        stage_slice(
            3,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![50, 51, 52, 53, 54, 55],
                ..SliceSpec::default()
            },
        );
        assert_ne!(volume_construct(3, 1), 0);
        // Sorted position 0 is the z = 0 slice, arrival index 0, the
        // replaced slot.
        assert_eq!(
            residency_slice(3, 0),
            Some(vec![50, 51, 52, 53, 54, 55]),
            "the replaced bytes"
        );
    }

    #[test]
    fn staged_slots_drop_after_each_successful_construct() {
        // The plan's ownership row: the series' staged slots drop after its
        // successful construct, so the evicted cell that re-stages and
        // re-constructs, the retry after a transient refusal and the
        // re-entry after the last release can all stage the same indices
        // again. A construct that kept the set would answer RepeatedIndex
        // on the second pass, and a refusal must keep the set for that
        // retry.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None, "the staged set dropped");
        // Release the only hold, re-stage the same indices, construct
        // again.
        assert_eq!(volume_release(16, 1), 1);
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None);
        // A construct that adopts the still-resident residency is a
        // successful construct of the series too, so staging before it
        // drops the staged slots at the adopt as well.
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None);
    }

    #[test]
    fn a_single_slice_refuses_too_few_slices() {
        reset();
        stage_slice(
            4,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                ..SliceSpec::default()
            },
        );
        assert_eq!(volume_construct(4, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 8, "TooFewSlices");
    }

    #[test]
    fn two_instances_of_one_file_refuse_duplicate_position() {
        // Two staged instances of one file's bytes hold two slices at one
        // position, and `Volume::assemble_planes` refuses DuplicatePosition
        // at the 1e-9 mm bound.
        reset();
        let file = slice_file(&SliceSpec {
            ipp: [0.0, 0.0, 0.0],
            ..SliceSpec::default()
        });
        stage(5, 0, 0, &file, 0, "");
        stage(5, 1, 1, &file, 0, "");
        assert_eq!(volume_construct(5, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 9, "DuplicatePosition");
    }

    #[test]
    fn a_sheared_stack_refuses_sheared_volume() {
        // A lateral step of 0.5 mm per slice is millimetres of shear, far
        // above the crate's 1e-6 mm bound, so the inter-slice vector is not
        // parallel to the slice normal.
        reset();
        for instance in 0_u32..3 {
            stage_slice(
                6,
                instance,
                &SliceSpec {
                    ipp: [0.5 * f64::from(instance), 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(6, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 11, "ShearedVolume");
    }

    #[test]
    fn a_modality_lut_sequence_refuses_by_name() {
        // PS3.3 C.11.1.1: a Modality LUT Sequence table would floor a
        // fractional sample onto a table step, so the series refuses before
        // construction.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                7,
                instance,
                &SliceSpec {
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    modality_lut_sequence: instance == 1,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(7, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 21, "ModalityLutSequence");
    }

    #[test]
    fn a_modality_disagreement_refuses_by_name() {
        // Slice 1 carries Rescale Slope 2 while slices 0 and 2 carry 1, so
        // no one modality transform exists for the series.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                8,
                instance,
                &SliceSpec {
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    slope: if instance == 1 { "2" } else { "1" },
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(8, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 20, "ModalityDisagreement");
    }

    #[test]
    fn signed_sixteen_bit_samples_convert_with_their_stored_sign() {
        // PS3.3 C.7.6.3.1: Pixel Data is interpreted through Bits
        // Allocated, Bits Stored, High Bit and Pixel Representation. With
        // Bits Stored 16 and High Bit 15 every bit is a stored bit, so
        // each little-endian word is its own two's-complement signed
        // value. The stored slice-0 values, hand-computed:
        //   -1000  = 0xFC18 -> bytes 24, 252
        //   1000   = 0x03E8 -> bytes 232, 3
        //   -1     = 0xFFFF -> bytes 255, 255
        //   0      = 0x0000 -> bytes 0, 0
        //   32767  = 0x7FFF -> bytes 255, 127
        //   -32768 = 0x8000 -> bytes 0, 128
        // The OW containers carry those same little-endian words, and the
        // volume's I16 bytes are the same values re-emitted. A conversion
        // that clamped negatives to zero would turn 24, 252 into 0, 0 and
        // this test would see it.
        reset();
        let pixels: Vec<u8> = [24_u8, 252, 232, 3, 255, 255, 0, 0, 255, 127, 0, 128].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                17,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    signed: true,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(17, 1), 0);
        assert_eq!(
            residency_slice(17, 0),
            Some(vec![24, 252, 232, 3, 255, 255, 0, 0, 255, 127, 0, 128]),
            "the signed bytes as stored"
        );
    }

    #[test]
    fn signed_twelve_bit_samples_sign_extend_from_bit_eleven() {
        // PS3.3 C.7.6.3.1: with Bits Stored 12 and High Bit 11 the stored
        // value is the twelve bits ending at High Bit, so a signed sample
        // with bit 11 set is negative and the bits above 11 are not part
        // of the value. The stored slice-0 words, hand-computed with the
        // mask to 12 bits and the sign extension from bit 11:
        //   0x0FFF  twelve set bits, bit 11 set  -> -1    -> 255, 255
        //   0x0800  only bit 11 set              -> -2048 -> 0, 248
        //   0xF7FF  garbage 0xF000 above bit 11, masked to 0x07FF
        //                                         -> 2047  -> 255, 7
        //   0x0001  bit 11 clear                 -> 1     -> 1, 0
        //   0x1000  garbage bit 12, masked to 0x0000
        //                                         -> 0     -> 0, 0
        //   0x07FF  bit 11 clear                 -> 2047  -> 255, 7
        // A conversion that read the whole word, or that shifted the sign
        // from bit 15, would answer 4095, -2048, -2049, 1, 4096, 2047 and
        // this test would see it.
        reset();
        let pixels: Vec<u8> = [255_u8, 15, 0, 8, 255, 247, 1, 0, 0, 16, 255, 7].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                18,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 12,
                    high_bit: 11,
                    signed: true,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(18, 1), 0);
        assert_eq!(
            residency_slice(18, 0),
            Some(vec![255, 255, 0, 248, 255, 7, 1, 0, 0, 0, 255, 7]),
            "masked to 12 bits, sign-extended from bit 11"
        );
    }

    #[test]
    fn unsigned_sixteen_bit_samples_above_32767_keep_their_stored_value() {
        // PS3.3 C.7.6.3.1: Pixel Representation 0 is unsigned, so a sample
        // above 32767 is its own large value and never a negative
        // two's-complement one. The stored slice-0 values, hand-computed:
        //   40000 = 0x9C40 -> bytes 64, 156
        //   65535 = 0xFFFF -> bytes 255, 255
        //   0     = 0x0000 -> bytes 0, 0
        //   1     = 0x0001 -> bytes 1, 0
        //   32768 = 0x8000 -> bytes 0, 128
        //   1000  = 0x03E8 -> bytes 232, 3
        // A conversion that shifted the unsigned range down by 32768 would
        // turn 64, 156 into 64, 28 and this test would see it.
        reset();
        let pixels: Vec<u8> = [64_u8, 156, 255, 255, 0, 0, 1, 0, 0, 128, 232, 3].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                19,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    signed: false,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(19, 1), 0);
        assert_eq!(
            residency_slice(19, 0),
            Some(vec![64, 156, 255, 255, 0, 0, 1, 0, 0, 128, 232, 3]),
            "the unsigned bytes as stored"
        );
    }

    #[test]
    fn the_volume_holds_stored_values_and_not_the_rescaled_ones() {
        // AC7, PS3.3 C.11.1. The volume holds stored values and the worker
        // applies no modality transform: C2b's LutChain applies the series
        // transform once at draw time, so an application here would be the
        // double application AC7 names. Rescale Slope 2 and Intercept
        // -1024 turn the stored 10 into 2 * 10 - 1024 = -1004, so bytes
        // converted from rescaled values would not be 10, 11, 12, 13, 14,
        // 15 and this test would see it.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                20,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    slope: "2",
                    intercept: "-1024",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(20, 1), 0);
        assert_eq!(
            residency_slice(20, 0),
            Some(vec![10, 11, 12, 13, 14, 15]),
            "the stored bytes, not the rescaled ones"
        );
    }

    #[test]
    fn a_multiframe_source_refuses_by_name() {
        // PS3.3 C.7.6.6: NumberOfFrames above one is an enhanced multiframe
        // source, refused by name in this story.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                21,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    number_of_frames: Some("2"),
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(21, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 4, "Multiframe");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn a_missing_frame_of_reference_refuses_by_name() {
        // PS3.3 C.7.6.2.1-1: a slice without its Frame of Reference UID
        // cannot be grouped into a patient-space volume, so the construct
        // refuses by name.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                22,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    drop_frame_of_reference: true,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(22, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 24, "MissingFrameOfReference");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn two_frame_of_reference_uids_refuse_not_one_volume() {
        // PS3.3 C.7.6.2.1-1: two slices under two Frame of Reference UIDs
        // are two volumes' evidence, so the grouping refuses by name
        // instead of assembling one volume out of both.
        reset();
        stage_slice(
            23,
            0,
            &SliceSpec {
                instance: 0,
                ipp: [0.0, 0.0, 0.0],
                frame_of_reference: "2.25.203",
                ..SliceSpec::default()
            },
        );
        stage_slice(
            23,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                frame_of_reference: "2.25.777",
                ..SliceSpec::default()
            },
        );
        assert_eq!(volume_construct(23, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 14, "NotOneVolume");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn a_series_over_the_residency_budget_refuses_from_the_headers_before_any_decode() {
        // Three 8192 by 8192 unsigned 16-bit slices need 8192 * 8192 * 2
        // bytes * 3 slices = 402,653,184 bytes, over the 268,435,456 byte
        // budget and under twice it, so the fixture pins the constant
        // itself and not merely any larger budget. The staged Pixel Data
        // is 2 bytes, so a construct that reached decode would answer
        // SliceSizeMismatch, code 19, and this test would see it: the
        // refusal must come from the header-computed size alone.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                9,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![0, 1],
                    rows: 8192,
                    columns: 8192,
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(9, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 22, "ResidencyExceeded");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn slice_spacing_comes_from_projected_ipps_and_not_spacing_between_slices() {
        // AC3. Three axial slices with IPP gaps of 10.0 and a
        // SpacingBetweenSlices element of 5.0 in the bytes. PS3.3
        // C.7.6.2.1.1: spacing between slices comes from the projected
        // Image Position (Patient) values, and reading (0018,0088) would
        // produce 5.0. PixelSpacing `0.8\1.6` is row millimetres 0.8 then
        // column millimetres 1.6, PS3.3 Table C.7-10, so the volume
        // spacing is between columns 1.6, between rows 0.8, between
        // slices 10.0, and the dimensions are columns 3, rows 2, slices 3.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                10,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    spacing_between_slices: Some("5"),
                    ..SliceSpec::default()
                },
            );
        }
        let handle = volume_construct(10, 1);
        assert_ne!(handle, 0);
        let (id, holds) = residency_holds(10);
        assert_eq!(u32::try_from(id).unwrap_or(0), handle);
        assert_eq!(holds, vec![1]);
        let (dims, spacing, origin) = residency_geometry(10);
        assert_eq!(dims, [3, 2, 3]);
        // Hand-computed from PS3.3 Table C.7-10 and the projected IPP gaps,
        // compared within 1e-12 as the crate's own construct test does.
        assert!(
            spacing
                .iter()
                .zip([1.6, 0.8, 10.0])
                .all(|(held, want)| (held - want).abs() < 1e-12)
        );
        assert_eq!((origin[0], origin[1], origin[2]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_reversed_arrival_still_places_slice_zero_first() {
        // AC4. The files arrive in order slice 2, 1, 0. The assembled
        // volume has origin (0, 0, 0) and sorted position 0 holds slice
        // 0's values, `order[0]` being arrival index 2.
        reset();
        let pixels: [u8; PIXELS] = [30, 31, 32, 33, 34, 35];
        stage_slice(
            11,
            0,
            &SliceSpec {
                instance: 0,
                ipp: [0.0, 0.0, 20.0],
                pixel: pixels.to_vec(),
                ..SliceSpec::default()
            },
        );
        stage_slice(
            11,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: vec![20, 21, 22, 23, 24, 25],
                ..SliceSpec::default()
            },
        );
        stage_slice(
            11,
            2,
            &SliceSpec {
                instance: 2,
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![10, 11, 12, 13, 14, 15],
                ..SliceSpec::default()
            },
        );
        let handle = volume_construct(11, 1);
        assert_ne!(handle, 0);
        let (_, _, origin) = residency_geometry(11);
        assert_eq!((origin[0], origin[1], origin[2]), (0.0, 0.0, 0.0));
        let (order, slice_zero) = with_worker(|worker| {
            worker.residencies.first().map(|residency| {
                (
                    residency.volume.order.clone(),
                    residency.volume.data.slice(0).map(|slice| slice.to_vec()),
                )
            })
        })
        .unwrap_or(None)
        .unwrap_or((Vec::new(), None));
        assert_eq!(order, vec![2, 1, 0]);
        assert_eq!(slice_zero, Some(vec![10, 11, 12, 13, 14, 15]));
    }

    #[test]
    fn a_multipart_body_stages_through_its_boundary() {
        // The remote route's framing: one multipart WADO-RS instance body
        // staged as kind 1 with its boundary parses at construct the way
        // the raw kind does.
        reset();
        stage(
            12,
            0,
            0,
            &multipart(
                BOUNDARY,
                &slice_file(&SliceSpec {
                    ipp: [0.0, 0.0, 0.0],
                    ..SliceSpec::default()
                }),
            ),
            1,
            BOUNDARY,
        );
        stage(
            12,
            1,
            1,
            &multipart(
                BOUNDARY,
                &slice_file(&SliceSpec {
                    instance: 1,
                    ipp: [0.0, 0.0, 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                }),
            ),
            1,
            BOUNDARY,
        );
        assert_ne!(volume_construct(12, 1), 0);
        assert!(drained_events().is_empty());
    }

    #[test]
    fn remote_stage_names_each_refusal_and_keeps_the_write_ticket() {
        reset();
        assert_eq!(volume_construct(12, 1), 0);
        assert_eq!(volume_refusal_code(), VolumeRefusal::NotStaged.code());
        let len = 5;
        assert_ne!(volume_alloc(len), 0);
        let ticket = volume_bulk_ticket();
        let expected = "2.25.20301\n2.25.20302\n2.25.203.0";
        for malformed in ["2..25.1\n2.25.20302\n2.25.203.0", "2.25.20301\n2.25.20302"] {
            assert_eq!(
                volume_stage_remote(ticket, len, 12, 0, 0, BOUNDARY, malformed),
                0
            );
            assert_eq!(volume_refusal_code(), VolumeRefusal::RemoteIdentity.code());
            assert_eq!(volume_bulk_ticket(), ticket);
        }
        for (size, boundary) in [(len, ""), (len - 1, BOUNDARY)] {
            assert_eq!(
                volume_stage_remote(ticket, size, 12, 0, 0, boundary, expected),
                0
            );
            assert_eq!(volume_refusal_code(), VolumeRefusal::Parse.code());
            assert_eq!(volume_bulk_ticket(), ticket);
        }
        assert_eq!(
            volume_stage_remote(ticket, len, 12, 0, 0, BOUNDARY, expected),
            1
        );
        assert_eq!(volume_refusal_code(), 0);
        assert_eq!(volume_bulk_ticket(), 0);
    }

    #[test]
    fn a_remote_slice_with_another_sop_uid_cannot_build_the_requested_volume() {
        // PS3.5 9.1 and PS3.3 C.12.1. The second complete slice has the
        // same dimensions and spacing, but its SOP UID ends in .2 while
        // the request is for .1. Geometry alone would admit it.
        reset();
        for (index, actual) in [(0, 0), (1, 2)] {
            let bytes = multipart(
                BOUNDARY,
                &slice_file(&SliceSpec {
                    instance: actual,
                    ipp: [0.0, 0.0, 10.0 * f64::from(index)],
                    ..SliceSpec::default()
                }),
            );
            let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            assert_ne!(volume_alloc(len), 0);
            let ticket = volume_bulk_ticket();
            assert!(volume_write_bulk(ticket, &bytes));
            let expected = format!("2.25.20301\n2.25.20302\n2.25.203.{index}");
            assert_eq!(
                volume_stage_remote(ticket, len, 12, index, index, BOUNDARY, &expected),
                1
            );
        }
        assert_eq!(volume_construct(12, 1), 0, "wrong SOP UID built a volume");
        assert_eq!(volume_refusal_code(), VolumeRefusal::RemoteIdentity.code());
        assert_eq!(volume_residency(12), 0);
        assert_eq!(volume_discard_remote_stage(12), 1);
        assert_eq!(volume_discard_remote_stage(12), 0);
    }

    #[test]
    fn remote_parent_identity_and_boundary_refusals_allow_a_valid_retry() {
        // PS3.3 C.12.1 and C.7.3.1 identify the requested study, series
        // and SOP independently of the compatible plane geometry.
        for (study, series_uid, supplied_boundary, refusal) in [
            (
                "2.25.999",
                "2.25.20302",
                BOUNDARY,
                VolumeRefusal::RemoteIdentity,
            ),
            (
                "2.25.20301",
                "2.25.999",
                BOUNDARY,
                VolumeRefusal::RemoteIdentity,
            ),
            (
                "2.25.20301",
                "2.25.20302",
                "wrong-boundary",
                VolumeRefusal::Parse,
            ),
        ] {
            reset();
            for index in 0..2 {
                let bytes = multipart(
                    BOUNDARY,
                    &slice_file(&SliceSpec {
                        instance: index,
                        ipp: [0.0, 0.0, 10.0 * f64::from(index)],
                        ..SliceSpec::default()
                    }),
                );
                let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
                assert_ne!(volume_alloc(len), 0);
                let ticket = volume_bulk_ticket();
                assert!(volume_write_bulk(ticket, &bytes));
                let expected = format!("{study}\n{series_uid}\n2.25.203.{index}");
                assert_eq!(
                    volume_stage_remote(
                        ticket,
                        len,
                        12,
                        index,
                        index,
                        supplied_boundary,
                        &expected
                    ),
                    1
                );
            }
            assert_eq!(volume_construct(12, 1), 0);
            assert_eq!(volume_refusal_code(), refusal.code());
            assert_eq!(volume_residency(12), 0);
            assert_eq!(volume_discard_remote_stage(12), 1);
            for index in 0..2 {
                let bytes = multipart(
                    BOUNDARY,
                    &slice_file(&SliceSpec {
                        instance: index,
                        ipp: [0.0, 0.0, 10.0 * f64::from(index)],
                        ..SliceSpec::default()
                    }),
                );
                let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
                assert_ne!(volume_alloc(len), 0);
                let ticket = volume_bulk_ticket();
                assert!(volume_write_bulk(ticket, &bytes));
                let expected = format!("2.25.20301\n2.25.20302\n2.25.203.{index}");
                assert_eq!(
                    volume_stage_remote(ticket, len, 12, index, index, BOUNDARY, &expected),
                    1
                );
            }
            assert_ne!(volume_construct(12, 1), 0);
            assert_eq!(volume_discard_remote_stage(12), 0);
            assert_ne!(volume_residency(12), 0);
        }
    }

    #[test]
    fn remote_staging_budget_is_aggregate_and_discard_preserves_local_bytes() {
        reset();
        with_worker(|worker| worker.set_residency_budget(8));
        stage(90, 0, 0, &[1, 2], 0, "");
        let stage_remote = |series, index| {
            let bytes = [3, 4, 5, 6];
            assert_ne!(volume_alloc(4), 0);
            let ticket = volume_bulk_ticket();
            assert!(volume_write_bulk(ticket, &bytes));
            let expected = format!("2.25.20301\n2.25.20302\n2.25.203.{index}");
            volume_stage_remote(ticket, 4, series, index, index, BOUNDARY, &expected)
        };
        assert_eq!(stage_remote(91, 0), 1);
        assert_eq!(stage_remote(92, 0), 1);
        // Replacement charges only its new bytes. A distinct cohort
        // would need twelve bytes and must leave the current bulk owned.
        assert_eq!(stage_remote(91, 0), 1);
        assert_eq!(stage_remote(93, 0), 0);
        assert_eq!(
            volume_refusal_code(),
            VolumeRefusal::RemoteStageBudget.code()
        );
        let rejected = volume_bulk_ticket();
        assert_ne!(rejected, 0);
        assert_eq!(volume_release_bulk(rejected), 1);
        assert_eq!(volume_discard_remote_stage(90), 0);
        assert_eq!(volume_discard_remote_stage(91), 1);
        assert_eq!(volume_discard_remote_stage(91), 0);
        assert_eq!(stage_remote(93, 0), 1);
        assert_eq!(
            with_worker(|worker| worker
                .staged
                .iter()
                .map(|set| set.series)
                .collect::<Vec<_>>()),
            Some(vec![90, 92, 93])
        );
    }

    #[test]
    fn an_rle_lossless_series_decodes_its_hand_computed_voxels() {
        // D2, the coordinator ruling: volume_construct decodes compressed
        // transfer syntaxes through the registry, so an RLE Lossless
        // series, PS3.5 Annex G, decodes instead of refusing. Each
        // fragment is one RLE segment hand-computed against Annex G's
        // control bytes, where a control of 0 to 127 copies that many
        // literals plus one and 129 to 255 repeats 257 minus the control.
        //
        // Slice 0's segment [255, 10, 0, 11, 2, 13, 14, 15] walks two rows
        // of three columns. Control 255 repeats 257 - 255 = 2 times the
        // value 10, so row 0 starts 10, 10. Control 0 copies 1 literal,
        // 11, so row 0 is 10, 10, 11. Control 2 copies 3 literals,
        // 13, 14, 15, so row 1 is 13, 14, 15 and the frame is
        // 10, 10, 11, 13, 14, 15.
        //
        // Slice 1's segment [2, 20, 21, 22, 255, 23, 0, 24] is the literal
        // run 20, 21, 22 for row 0, then the repeat 2 of 23 and the
        // literal 24, so row 1 is 23, 23, 24 and the frame is
        // 20, 21, 22, 23, 23, 24.
        reset();
        stage_slice(
            16,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                pixel: rle_fragment(&[255, 10, 0, 11, 2, 13, 14, 15]),
                syntax: RLE,
                encapsulated_pixel: true,
                ..SliceSpec::default()
            },
        );
        stage_slice(
            16,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: rle_fragment(&[2, 20, 21, 22, 255, 23, 0, 24]),
                syntax: RLE,
                encapsulated_pixel: true,
                ..SliceSpec::default()
            },
        );
        assert_ne!(volume_construct(16, 1), 0, "the RLE series decodes");
        assert_eq!(
            residency_slice(16, 0),
            Some(vec![10, 10, 11, 13, 14, 15]),
            "slice 0's hand-computed voxels"
        );
        assert_eq!(
            residency_slice(16, 1),
            Some(vec![20, 21, 22, 23, 23, 24]),
            "slice 1's hand-computed voxels"
        );
        assert!(drained_events().is_empty());
    }

    #[test]
    fn a_sixteen_bit_rle_series_decodes_its_two_byte_planes_most_significant_first() {
        // Slice C2a review N1, PS3.5 Annex G.2: a 16-bit RLE frame carries
        // two byte planes per sample, the most significant byte plane in
        // the first segment and the least significant in the second, so
        // the volume route exercises the plane order that the 8-bit
        // fixture's one segment cannot. The header is G.5's, two segments
        // with the first at offset 64 and the second directly after it.
        // Each row is PackBits encoded separately, G.3.1, where a control
        // of 0 to 127 copies that many literals plus one and 129 to 255
        // repeats 257 minus the control.
        //
        // Slice 0's segments, hand-computed:
        //   high plane [2, 1, 3, 5, 254, 9]: control 2 copies the three
        //     literals 1, 3, 5 for row 0, then control 254 repeats 9,
        //     257 - 254 = 3 times, for row 1.
        //   low plane  [2, 2, 4, 6, 254, 10]: row 0 is the literals 2, 4,
        //     6 and row 1 is 10 repeated three times.
        //   The voxels are high plane shifted over low plane: row 0 is
        //   (1<<8)|2 = 258, (3<<8)|4 = 772 and (5<<8)|6 = 1286, and row 1
        //   is (9<<8)|10 = 2314 three times.
        //
        // Slice 1's segments [2, 16, 32, 127, 2, 128, 0, 255] and
        // [2, 0, 0, 255, 2, 0, 1, 255] give row 0 as (16<<8)|0 = 4096,
        // (32<<8)|0 = 8192 and (127<<8)|255 = 32767, and row 1 as
        // (128<<8)|0 = 32768, (0<<8)|1 = 1 and (255<<8)|255 = 65535, the
        // values above 255 and past 32767 that a swapped plane order
        // would answer wrongly.
        reset();
        stage_slice(
            44,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                pixel: rle_two_segment_fragment(&[2, 1, 3, 5, 254, 9], &[2, 2, 4, 6, 254, 10]),
                bits_allocated: 16,
                bits_stored: 16,
                high_bit: 15,
                pixel_vr: "OW",
                syntax: RLE,
                encapsulated_pixel: true,
                ..SliceSpec::default()
            },
        );
        stage_slice(
            44,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: rle_two_segment_fragment(
                    &[2, 16, 32, 127, 2, 128, 0, 255],
                    &[2, 0, 0, 255, 2, 0, 1, 255],
                ),
                bits_allocated: 16,
                bits_stored: 16,
                high_bit: 15,
                pixel_vr: "OW",
                syntax: RLE,
                encapsulated_pixel: true,
                ..SliceSpec::default()
            },
        );
        assert_ne!(volume_construct(44, 1), 0, "the 16-bit RLE series decodes");
        assert_eq!(
            residency_slice(44, 0),
            Some(vec![2, 1, 4, 3, 6, 5, 10, 9, 10, 9, 10, 9]),
            "slice 0's hand-computed voxels as little-endian u16 bytes"
        );
        assert_eq!(
            residency_slice(44, 1),
            Some(vec![0, 16, 0, 32, 255, 127, 0, 128, 1, 0, 255, 255]),
            "slice 1's hand-computed voxels as little-endian u16 bytes"
        );
        assert!(drained_events().is_empty());
    }

    #[test]
    fn eight_bit_ow_under_explicit_big_endian_decodes_hand_computed_voxels() {
        // S4: native slices read through the registry's `RawDecoder`, the
        // same reader the remote route uses, so the pair ordering of
        // 8-bit cells in OW under Explicit VR Big Endian is the codec
        // frame index's answer and not a second reader's. PS3.5 8.1.1 and
        // 8.2: the 16-bit words follow the transfer syntax's byte order,
        // so the word holding the adjacent samples s and s + 1 stores the
        // high byte first, which exchanges each pair, and a Value whose
        // sample bytes are odd in count pads to the even word with one
        // trailing 0x00 that fills the last word's first byte. One row of
        // three columns makes each frame three sample bytes, one padded
        // word. The canonical samples are 10, 11, 12 on slice 0 and
        // 20, 21, 22 on slice 1, so the Value's physical bytes are
        // 11, 10, 0, 12 and 21, 20, 0, 22, and the decoded voxels come
        // back in the canonical order, the pad dropped with the word.
        reset();
        for instance in 0..2_u32 {
            let pixel = if instance == 0 {
                vec![11, 10, 0, 12]
            } else {
                vec![21, 20, 0, 22]
            };
            stage_slice(
                18,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel,
                    rows: 1,
                    columns: 3,
                    pixel_vr: "OW",
                    syntax: EXPLICIT_BE,
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(18, 1), 0, "the big-endian series decodes");
        assert_eq!(
            residency_slice(18, 0),
            Some(vec![10, 11, 12]),
            "slice 0's canonical sample order"
        );
        assert_eq!(
            residency_slice(18, 1),
            Some(vec![20, 21, 22]),
            "slice 1's canonical sample order"
        );
        assert!(drained_events().is_empty());
    }

    #[test]
    fn a_third_series_exceeding_the_summed_budget_evicts_the_least_recently_used() {
        // S3, the plan's residency ruling at F-203-design.md 640-641 and
        // the ownership row at 1065: resident volumes evict
        // least-recently-used under the summed VOLUME_RESIDENCY_BYTES, and
        // eviction lands an evicted event on the ring. Three 12-byte
        // series against a 30-byte budget: two fit, the third exceeds the
        // sum and evicts series 21, the least recently used of the two
        // residents. The budget is shrunk through the test seam; the rule
        // it exercises is the constant's own in production.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for series in [21_u32, 22, 23] {
            for instance in 0..2_u32 {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                        ..SliceSpec::default()
                    },
                );
            }
        }
        let first = volume_construct(21, 1);
        assert_ne!(first, 0);
        let second = volume_construct(22, 1);
        assert_ne!(second, 0);
        let first_id = residency_holds(21).0;
        assert!(drained_events().is_empty(), "no events before the pressure");
        let third = volume_construct(23, 1);
        assert_ne!(third, 0, "the third series fits after the eviction");
        assert_eq!(
            residency_holds(21),
            (0, Vec::new()),
            "the least recently used residency was evicted"
        );
        assert_ne!(residency_holds(22).0, 0, "the newer residency stays");
        let events = drained_events();
        assert_eq!(events.len(), 1, "one evicted event");
        assert_eq!(event(&events, 0).0, KIND_EVICTED, "the evicted kind");
        assert_eq!(
            event(&events, 0).1,
            u32::MAX,
            "an eviction belongs to no viewport, the cache event's rule"
        );
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            first_id.to_le_bytes(),
            "the evicted residency id"
        );
        // The size refusal reads the same shrunk budget field: a series
        // whose header-computed size exceeds it refuses ResidencyExceeded
        // from the headers before any decode, exactly as the 256 MiB
        // constant refuses in production.
        for instance in 0..2_u32 {
            stage_slice(
                24,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    rows: u16::MAX,
                    columns: u16::MAX,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(24, 1), 0, "over the shrunk budget");
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 22, "ResidencyExceeded");
        // The refusal keeps the resident state untouched: the two residents
        // stay, and the refused series' staged set stays for the retry.
        assert_eq!(
            with_worker(|worker| worker.residencies.len()).unwrap_or(0),
            2
        );
        assert_ne!(residency_holds(22).0, 0);
        assert_ne!(residency_holds(23).0, 0);
        assert_eq!(staged_count(24), Some(2));
    }

    #[test]
    fn a_volume_other_cells_hold_survives_a_refused_over_budget_construct() {
        // Slice C2a review D1, the coordinator ruling: eviction is a cost
        // the asking cell pays and never one it imposes on another cell,
        // so a construct that needs room evicts only residencies no
        // viewport holds or only the constructing viewport holds. Three
        // cells hold series A and cell 1 constructs series B over the
        // summed budget: A's every hold is another cell's, so A is not
        // evictable and the construct refuses ResidencyExceeded by name
        // instead, landing the refused event, keeping every holder's
        // residency and evicting nothing.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for instance in 0..2_u32 {
            stage_slice(
                51,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        for instance in 0..2_u32 {
            stage_slice(
                52,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21],
                    rows: 3,
                    columns: 4,
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(51, 1), 0);
        assert_ne!(volume_construct(51, 2), 0);
        assert_ne!(volume_construct(51, 3), 0);
        assert_eq!(residency_holds(51).1, vec![1, 2, 3], "three cells hold A");
        assert!(drained_events().is_empty(), "no events before the pressure");
        // B's 24 bytes plus A's 12 exceed the 30-byte budget, and no
        // residency is evictable by the constructing viewport 1.
        assert_eq!(volume_construct(52, 1), 0, "over the summed budget");
        let events = drained_events();
        assert_eq!(events.len(), 1, "one refused event, no evicted event");
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refused kind");
        assert_eq!(event(&events, 0).1, 1, "the asking viewport");
        assert_eq!(refusal_code(&events, 0), 22, "ResidencyExceeded");
        // Every holder keeps its residency, so each cell keeps its last
        // plane, and the refused series' staged set stays for the retry.
        let (id, holds) = residency_holds(51);
        assert_ne!(id, 0, "series A stays resident");
        assert_eq!(holds, vec![1, 2, 3], "every holder keeps it");
        assert_eq!(
            with_worker(|worker| worker.residencies.len()).unwrap_or(0),
            1
        );
        assert_eq!(staged_count(52), Some(2));
    }

    #[test]
    fn a_volume_only_the_constructing_viewport_holds_is_evicted_for_its_own_construct() {
        // Slice C2a review D1, the ruling's replace case: a residency only
        // the constructing viewport holds is the volume that viewport is
        // about to stop drawing, so its own construct evicts it least
        // recently used first. Series 60 is stamped earlier than series
        // 61 but held by viewport 2, so the unfiltered least-recently-used
        // sweep this ruling replaces would evict 60 out from under
        // viewport 2 and this test would see it.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for series in [60_u32, 61] {
            for instance in 0..2_u32 {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                        ..SliceSpec::default()
                    },
                );
            }
        }
        assert_ne!(volume_construct(60, 2), 0);
        assert_ne!(volume_construct(61, 1), 0);
        assert_eq!(residency_holds(60).1, vec![2], "viewport 2 holds 60");
        assert_eq!(residency_holds(61).1, vec![1], "viewport 1 holds 61 alone");
        let evicted_id = residency_holds(61).0;
        for instance in 0..2_u32 {
            stage_slice(
                62,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        // B's 12 bytes plus the 24 resident exceed the 30-byte budget, and
        // the constructing viewport's own residency is the only candidate:
        // evicting it frees exactly the room the construct needs, while
        // viewport 2's 12 bytes stay beyond reach.
        assert_ne!(
            volume_construct(62, 1),
            0,
            "the construct evicts its own residency and fits"
        );
        let (kept_id, kept_holds) = residency_holds(60);
        assert_ne!(kept_id, 0, "the other cell's volume stays resident");
        assert_eq!(kept_holds, vec![2]);
        assert_eq!(
            residency_holds(61),
            (0, Vec::new()),
            "the constructing viewport's own residency was evicted"
        );
        assert_eq!(residency_holds(62).1, vec![1]);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, KIND_EVICTED);
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            evicted_id.to_le_bytes(),
            "the evicted residency id is the constructing viewport's own"
        );
    }

    #[test]
    fn a_construct_whose_evictable_residencies_free_too_little_refuses_without_evicting() {
        // Slice C2a review D1, fix round 4: the victims are chosen before
        // anything is removed, so when every evictable residency together
        // still frees too little the construct refuses ResidencyExceeded
        // with the residency table and the ring untouched: no evicted
        // event lands, then the construct's own refusal path lands the
        // refused event. Budget 30: viewport 1 holds series 80 at 8 bytes
        // and viewport 2 holds series 81 at 16. Viewport 1 constructs
        // series 82 at 16, which is 24 + 16 = 40 over 30, and the only
        // evictable residency, series 80, frees 8, which leaves
        // 16 + 16 = 32, still over 30. The construct refuses and viewport
        // 1's volume must still be resident with its id. The three
        // fixtures are native 8-bit OB, one sample per pixel, so each
        // slice's bytes are Rows times Columns, PS3.3 C.7.6.3, and the
        // series' residency bytes are that summed over the two instances.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for instance in 0..2_u32 {
            stage_slice(
                80,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![10, 11, 12, 13],
                    rows: 2,
                    columns: 2,
                    ..SliceSpec::default()
                },
            );
        }
        for instance in 0..2_u32 {
            stage_slice(
                81,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![10, 11, 12, 13, 14, 15, 16, 17],
                    rows: 2,
                    columns: 4,
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(80, 1), 0);
        assert_ne!(volume_construct(81, 2), 0);
        let own_id = residency_holds(80).0;
        let other_id = residency_holds(81).0;
        assert_eq!(residency_holds(80).1, vec![1], "viewport 1 holds its own");
        assert_eq!(residency_holds(81).1, vec![2], "viewport 2 holds its own");
        assert!(drained_events().is_empty(), "no events before the pressure");
        for instance in 0..2_u32 {
            stage_slice(
                82,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![10, 11, 12, 13, 14, 15, 16, 17],
                    rows: 2,
                    columns: 4,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(
            volume_construct(82, 1),
            0,
            "the evictable residencies free too little, so the refusal"
        );
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "only the refused event, never an evicted event first"
        );
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refused kind");
        assert_eq!(event(&events, 0).1, 1, "the asking viewport");
        assert_eq!(refusal_code(&events, 0), 22, "ResidencyExceeded");
        // The refused construct keeps the resident state untouched: the
        // constructing viewport's own volume is still resident under the
        // id it carried before, and so is the other cell's.
        assert_eq!(
            residency_holds(80),
            (own_id, vec![1]),
            "viewport 1's volume survives its own refused construct"
        );
        assert_eq!(
            residency_holds(81),
            (other_id, vec![2]),
            "viewport 2's volume was never a candidate"
        );
        assert_eq!(
            staged_count(82),
            Some(2),
            "the staged set stays for the retry"
        );
    }

    #[test]
    fn a_residency_held_by_nobody_is_evicted_first() {
        // Slice C2a review D1, the ruling's first arm: a residency no
        // viewport holds is evictable, least recently used first. No
        // public surface leaves one in the table, the last release drops
        // the residency outright, so this test plants the state the
        // ruling names through the same seam the budget uses and pins
        // the arm against a reading that would evict only the
        // constructing viewport's own volume.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for series in [71_u32, 72] {
            for instance in 0..2_u32 {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                        ..SliceSpec::default()
                    },
                );
            }
        }
        assert_ne!(volume_construct(71, 1), 0);
        assert_ne!(volume_construct(72, 1), 0);
        let kept_id = residency_holds(71).0;
        let evicted_id = residency_holds(72).0;
        // The planted hold-free residency is stamped below every construct
        // stamp, so it is the least recently used candidate too.
        with_worker(|worker| {
            if let Some(residency) = worker
                .residencies
                .iter_mut()
                .find(|residency| residency.series == 72)
            {
                residency.holds.clear();
                residency.last_used = 0;
            }
        });
        for instance in 0..2_u32 {
            stage_slice(
                73,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(
            volume_construct(73, 1),
            0,
            "the hold-free residency made room"
        );
        assert_eq!(
            residency_holds(72),
            (0, Vec::new()),
            "the residency held by nobody was evicted first"
        );
        assert_eq!(residency_holds(71).0, kept_id, "the held residency stays");
        assert_eq!(residency_holds(73).1, vec![1]);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, KIND_EVICTED);
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            evicted_id.to_le_bytes(),
            "the evicted residency id is the hold-free one"
        );
    }

    #[test]
    fn an_adopt_refreshes_the_recency_the_eviction_reads() {
        // S3: a construct for a resident series is a use of that residency,
        // so the adopt refreshes its recency and the next pressure evicts
        // the other resident, not the adopted one. The ruling's filter
        // holds alongside it: the constructing viewport holds both
        // residents alone, so both are evictable and the refreshed
        // recency is what decides between them.
        reset();
        with_worker(|worker| worker.set_residency_budget(30));
        for series in [41_u32, 42, 43] {
            for instance in 0..2_u32 {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                        ..SliceSpec::default()
                    },
                );
            }
        }
        let first = volume_construct(41, 1);
        assert_ne!(first, 0);
        let second = volume_construct(42, 1);
        assert_ne!(second, 0);
        assert_eq!(residency_holds(41).1, vec![1]);
        assert_eq!(residency_holds(42).1, vec![1]);
        // The adopt from the holding viewport itself refreshes 41's stamp.
        assert_eq!(volume_construct(41, 1), first);
        let third = volume_construct(43, 1);
        assert_ne!(third, 0);
        assert_ne!(residency_holds(41).0, 0, "the refreshed residency stays");
        assert_eq!(
            residency_holds(42),
            (0, Vec::new()),
            "the unrefreshed residency was evicted"
        );
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, KIND_EVICTED);
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(second).to_le_bytes(),
            "the evicted residency id is the second series'"
        );
    }

    #[test]
    fn one_construct_evicts_exactly_the_two_least_recently_used_residencies() {
        // Slice C2a review pass 4 S1. Two victims in one construct, with a
        // non-victim residency placed after the victims in the table. The
        // victims are chosen before anything is removed, so the removal
        // must run highest table position first: an ascending removal
        // would shift every later position and evict the non-victim while
        // the events still name the victims. Budget 36. Viewport 1
        // constructs series 30, 31 and 32, 12 bytes each, residency ids 1,
        // 2 and 3, the table holding them in that order. Series 34 is 24
        // bytes, so two victims free exactly enough, and they are 30 and
        // 31, the two least recently used. PS3.3 C.7.6.2.1.1 geometry, the
        // shared slice fixture.
        reset();
        with_worker(|worker| worker.set_residency_budget(36));
        for series in [30_u32, 31, 32] {
            for instance in 0..2_u32 {
                stage_slice(
                    series,
                    instance,
                    &SliceSpec {
                        instance,
                        ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                        ..SliceSpec::default()
                    },
                );
            }
        }
        assert_eq!(volume_construct(30, 1), 1, "the first residency id");
        assert_eq!(volume_construct(31, 1), 2, "the second residency id");
        assert_eq!(volume_construct(32, 1), 3, "the third residency id");
        assert!(drained_events().is_empty(), "no events before the pressure");
        for instance in 0..4_u32 {
            stage_slice(
                34,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(
            volume_construct(34, 1),
            0,
            "the construct fits after two evictions"
        );
        // The two victims are gone, each by id, and the non-victim that
        // the table placed after them keeps its residency and its hold.
        assert_eq!(
            residency_holds(30),
            (0, Vec::new()),
            "the least recently used residency was evicted"
        );
        assert_eq!(
            residency_holds(31),
            (0, Vec::new()),
            "the second least recently used residency was evicted"
        );
        assert_eq!(
            residency_holds(32),
            (3, vec![1]),
            "the non-victim stays with its id and its hold"
        );
        // Exactly two evicted events, naming exactly the two victims' ids.
        // The plan fixes no event order, so the pair is compared as a set.
        let events = drained_events();
        assert_eq!(events.len(), 2, "one evicted event per victim");
        assert_eq!(event(&events, 0).0, KIND_EVICTED, "the evicted kind");
        assert_eq!(event(&events, 1).0, KIND_EVICTED, "the evicted kind");
        let mut evicted = [
            u64::from_le_bytes(payload_bytes::<8>(&event(&events, 0).2, 0)),
            u64::from_le_bytes(payload_bytes::<8>(&event(&events, 1).2, 0)),
        ];
        evicted.sort_unstable();
        assert_eq!(
            evicted,
            [1, 2],
            "the events name the two victims and not the non-victim"
        );
        assert_eq!(
            residency_count(),
            2,
            "the two survivors are the non-victim and the new volume"
        );
    }

    #[test]
    fn a_syntax_the_registry_does_not_register_refuses_by_name() {
        // D2, the named refusal: the registry registers the image syntaxes
        // only, so an encapsulated Pixel Data whose transfer syntax it
        // does not register refuses by name during the header pass
        // instead of decoding or drawing a wrong value. MPEG-2 MP@ML,
        // PS3.6 Table A-1, is a stream syntax no frame decoder covers,
        // PS3.5 8.2. The refusal keeps the staged set, so the retry AC16
        // asks for can construct it unchanged.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                17,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    syntax: MPEG2,
                    encapsulated_pixel: true,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(17, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 6, "UnsupportedSyntax");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
        assert_eq!(
            staged_count(17),
            Some(2),
            "the refusal keeps the staged set"
        );
    }

    #[test]
    fn a_residency_reference_counts_viewports_and_frees_on_the_last_release() {
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                13,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        // The first construct builds and holds for viewport 1.
        let first = volume_construct(13, 1);
        assert_ne!(first, 0);
        // A construct from a second viewport adopts the same residency and
        // adds its hold.
        assert_eq!(volume_construct(13, 2), first);
        assert_eq!(residency_holds(13), (u64::from(first), vec![1, 2]));
        // A second construct from the same viewport does not count twice.
        assert_eq!(volume_construct(13, 1), first);
        assert_eq!(residency_holds(13).1, vec![1, 2]);

        // Releasing a holding viewport leaves the residency for the other,
        // and the release still lands its released event: kind 7 is a
        // per-viewport hold release, the plan's released-per-viewport
        // ruling, never a statement that the volume is gone.
        assert_eq!(volume_release(13, 1), 1);
        assert_eq!(residency_holds(13).1, vec![2]);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, 7, "the released kind");
        assert_eq!(event(&events, 0).1, 1, "the releasing viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(first).to_le_bytes(),
            "the still-resident residency id"
        );
        // The residency survives the non-last release.
        assert_ne!(residency_holds(13).0, 0);
        // Releasing a viewport that holds nothing changes nothing.
        assert_eq!(volume_release(13, 1), 0);
        // The last hold frees the volume.
        assert_eq!(volume_release(13, 2), 1);
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
        // Nothing is left to release.
        assert_eq!(volume_release(13, 2), 0);
    }

    #[test]
    fn ring_events_carry_the_residency_id_payload() {
        // The ring payload is the volume worker's own 32-byte layout: the
        // residency id is a u64 at bytes 0..8 on every kind, and the
        // refused kind 3 adds the refusal code as a u32 at bytes 8..12.
        reset();
        // One refusal with no residency: id bytes all zero, code NotStaged.
        assert_eq!(volume_construct(14, 3), 0);
        // One construct and one release with residency id 1.
        for instance in 0..2_u32 {
            stage_slice(
                14,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(14, 3), 1);
        assert_eq!(volume_release(14, 3), 1);
        let events = drained_events();
        assert_eq!(events.len(), 2);
        assert_eq!(event(&events, 0).0, 3, "the refused kind");
        assert_eq!(event(&events, 0).1, 3, "the asking viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            [0_u8; 8],
            "no residency exists"
        );
        assert_eq!(refusal_code(&events, 0), 2, "NotStaged");
        assert_eq!(
            payload_bytes::<20>(&event(&events, 0).2, 12),
            [0_u8; 20],
            "the rest stays zero"
        );
        assert_eq!(event(&events, 1).0, 7, "the released kind");
        assert_eq!(event(&events, 1).1, 3, "the releasing viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 1).2, 0),
            1_u64.to_le_bytes(),
            "the residency id"
        );
        assert_eq!(
            payload_bytes::<24>(&event(&events, 1).2, 8),
            [0_u8; 24],
            "the rest stays zero"
        );
    }

    #[test]
    fn volume_write_bulk_refuses_a_foreign_ticket_and_a_wrong_length() {
        reset();
        assert_ne!(volume_alloc(6), 0);
        let ticket = volume_bulk_ticket();
        assert!(!volume_write_bulk(ticket.wrapping_add(1), &[0; 6]));
        assert!(!volume_write_bulk(ticket, &[0; 5]));
        assert!(volume_write_bulk(ticket, &[1, 2, 3, 4, 5, 6]));
        // The staged bytes are the written ones, read back through the
        // slot the construct will parse.
        let staged = with_worker(|worker| worker.bulk.as_ref().map(|bulk| bulk.bytes.clone()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(staged, vec![1, 2, 3, 4, 5, 6]);
    }

    // ------------------------------------------------------------------
    // Slice C2b: the plane, window, probe and recovery. Every expected
    // value below is hand-computed from the plan's fixtures and cites its
    // DICOM section, never read from the implementation.
    // ------------------------------------------------------------------

    /// The reference chain of AC7's fixture: the worker builds the series'
    /// ModalityTransform, slope 2 and intercept -1024, into stage 1 and the
    /// requested window into stage 2, PS3.3 C.11.1 and C.11.2. The hand
    /// computations: stored 100.5 arrives as `100.5 * 2 - 1024` = -823;
    /// LINEAR, PS3.3 C.11.2.1.2.1, `c' = c - 0.5` = -823.5 and
    /// `w' = w - 1` = 3, `y = ((x - c')/w' + 0.5) * 255` puts -823 at
    /// 170.0 and `display_index` at 170; under invert the presentation
    /// reflects it to 85; LINEAR_EXACT, PS3.3 C.11.2.1.3.2,
    /// `y = ((x - c)/w + 0.5) * 255` puts -823 at 127.5 and the byte at
    /// 128.
    fn fixture_chain(centre: f32, width: f32, invert: bool, function: VoiFunction) -> Presentation {
        let modality = ModalityTransform::new(None, Some(2.0), Some(-1024.0));
        let Ok(modality) = modality else {
            unreachable!("slope 2 and intercept -1024 are finite")
        };
        let voi = VoiTransform::new(None, &[centre], &[width], 0, function, 0.0, 255.0);
        let Ok(voi) = voi else {
            unreachable!("the fixture window is inside the VOI domain")
        };
        let evidence = if invert {
            PresentationLutEvidence::Shape(PresentationLutShape::Inverse)
        } else {
            PresentationLutEvidence::Absent
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            evidence,
        );
        let Ok(chain) = chain else {
            unreachable!("the monochrome chain is in domain")
        };
        Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            evidence,
            Colormap::Grey,
        )
    }

    /// One direct `present_cpu_plane` reference at a 1:1 texel box, the
    /// expected tier C frame for `image` under the named window.
    fn direct_frame(
        css_width: f64,
        css_height: f64,
        column_mm: f64,
        row_mm: f64,
        presentation: &Presentation,
        image: &OrthoImage,
        background: Background,
    ) -> Vec<u8> {
        let mut raster = match CpuRaster::open(css_width, css_height, 1.0) {
            Ok(raster) => raster,
            Err(_) => unreachable!("the reference box is finite and positive"),
        };
        let mut view = View::new();
        view.set_spacing(column_mm, row_mm);
        view.fit(css_width, css_height, image.width, image.height);
        raster.invalidate();
        let quality = RasterQuality::Settled {
            generation: raster.generation(),
        };
        let device = raster.device();
        let mut out = vec![
            9_u8;
            usize::try_from(device[0])
                .unwrap_or(0)
                .saturating_mul(usize::try_from(device[1]).unwrap_or(0))
                .saturating_mul(4)
        ];
        let drawn = present_cpu_plane(
            &mut raster,
            &view,
            presentation,
            image,
            background,
            quality,
            &mut out,
        );
        match drawn {
            Ok(result) => assert!(result.wrote, "the reference frame was written"),
            Err(_) => unreachable!("the reference present was asserted ok"),
        }
        out
    }

    /// The AC2 first plane's fractional sample, Tests row 2 and AC7's
    /// second plane: pixel (0, 0) of a plane with origin `(0.8, 0, 10)`
    /// sits at index `(0.5, 0, 1)` and trilinear-reads `(100 + 101) / 2` =
    /// 100.5 stored, PS3.3 C.7.6.2.1-1. The one-texel pin carries exactly
    /// that sample.
    fn fractional_sample() -> OrthoImage {
        OrthoImage {
            width: 1,
            height: 1,
            column_mm: 1.0,
            row_mm: 1.0,
            samples: vec![PlaneSample::Present(100.5)],
        }
    }

    #[test]
    fn direction_letter_follows_the_patient_axes() {
        // PS3.3 C.7.6.1.1.1's patient axes: +x is toward the patient's
        // left, +y toward the posterior, +z toward the head. The
        // direction-to-letter rule names the letter of the direction
        // itself, and the edges take the opposites in left, right, top,
        // bottom order, the native preview's rule re-derived here.
        let cases: [(f64, f64, f64, &str); 6] = [
            (1.0, 0.0, 0.0, "L"),
            (-1.0, 0.0, 0.0, "R"),
            (0.0, 1.0, 0.0, "P"),
            (0.0, -1.0, 0.0, "A"),
            (0.0, 0.0, 1.0, "H"),
            (0.0, 0.0, -1.0, "F"),
        ];
        for (x, y, z, want) in cases {
            assert_eq!(direction_letter(x, y, z), want);
        }
        for (letter, opposite) in [
            ("L", "R"),
            ("R", "L"),
            ("A", "P"),
            ("P", "A"),
            ("H", "F"),
            ("F", "H"),
        ] {
            assert_eq!(opposite_letter(letter), opposite);
        }
    }

    #[test]
    fn the_plane_refusal_vocabulary_keeps_one_code_per_name() {
        // The ring event carries the code at payload bytes 8..12 and the
        // status reply the name, so the two vocabularies live in one table.
        // 26 and 27 are the plane path's own VolumeError refusals, moved
        // out of the unreachable lump they shared, and 29 upward are the
        // plane, window, probe and recovery refusals this slice adds.
        assert_eq!(VolumeRefusal::NotStaged.code(), 2);
        assert_eq!(VolumeRefusal::Decode.code(), 7);
        assert_eq!(
            VolumeRefusal::Volume(VolumeError::PlaneOutOfRange {
                axis: 2,
                index: 9.0
            })
            .code(),
            26
        );
        assert_eq!(VolumeRefusal::Volume(VolumeError::ObliquePlane).code(), 27);
        assert_eq!(VolumeRefusal::NoCell.code(), 29);
        assert_eq!(VolumeRefusal::UnknownResidency.code(), 30);
        assert_eq!(VolumeRefusal::WrongResidency.code(), 31);
        assert_eq!(VolumeRefusal::DeviceLost.code(), 32);
        assert_eq!(VolumeRefusal::PlaneMode.code(), 33);
        assert_eq!(VolumeRefusal::Capacity.code(), 34);
        assert_eq!(VolumeRefusal::Window.code(), 35);
        assert_eq!(VolumeRefusal::NoSample.code(), 36);
        assert_eq!(VolumeRefusal::PlaneIncomplete.code(), 37);
        assert_eq!(VolumeRefusal::OversizePlane.code(), 38);
        assert_eq!(
            VolumeRefusal::Raster(ocelli_render::RasterError::Length).code(),
            39
        );
        assert_eq!(VolumeRefusal::SecondInterpolant.code(), 40);
        assert_eq!(VolumeRefusal::TierCUnavailable.code(), 41);
        assert_eq!(
            VolumeRefusal::Graph("the graph refused".to_owned()).code(),
            42
        );
        // N2, review pass 4: 43 to 45 stand in the same table, so a
        // renumber in Rust cannot pass every row silent.
        assert_eq!(VolumeRefusal::StackPositions.code(), 43);
        assert_eq!(VolumeRefusal::FileWindowIndex.code(), 44);
        assert_eq!(VolumeRefusal::DeviceOpen.code(), 45);
        // Every name is non-empty, so the status reply never carries a
        // blank refusal name.
        let named: [&str; 6] = [
            VolumeRefusal::NoCell.name(),
            VolumeRefusal::UnknownResidency.name(),
            VolumeRefusal::DeviceLost.name(),
            VolumeRefusal::PlaneMode.name(),
            VolumeRefusal::NoSample.name(),
            VolumeRefusal::Graph("the graph refused".to_owned()).name(),
        ];
        assert!(named.iter().all(|name| !name.is_empty()));
    }

    #[test]
    fn the_resize_refusals_name_their_own_cause_not_the_binds_device_open() {
        // S1, review pass 5 and the pass 6 lead ruling: the resize's own
        // refusals answer their own nonzero code and fixed name, distinct
        // from the bind's device-open, and every canvas-table rejection the
        // resize can raise is mapped on its own. The map function the
        // glue's resize arm calls is the half the worker guard cannot
        // produce: the rejection's own text is never echoed, and the name
        // string it answers is the vocabulary's own word, so the worker's
        // transcription resolves it to the code. Only the surface extent's
        // ExtentUnavailable is the oversize surface, pass 6 S1: a busy
        // table, an absent surface, tier C with no device and each surface
        // cause are named for what they are.
        let map = super::resize_surface_refusal;
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::ViewportRange),
            VolumeRefusal::ViewportRange.name()
        );
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::ViewportRange),
            "viewport-out-of-range"
        );
        assert_eq!(VolumeRefusal::ViewportRange.code(), 49);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::TableBusy),
            "table-busy"
        );
        assert_eq!(VolumeRefusal::TableBusy.code(), 50);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::NoSurface),
            "no-surface"
        );
        assert_eq!(VolumeRefusal::NoSurface.code(), 51);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::TierCNoDevice),
            "tier-c-no-device"
        );
        assert_eq!(VolumeRefusal::TierCNoDevice.code(), 52);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::ExtentUnavailable
            )),
            "oversize-surface"
        );
        assert_eq!(VolumeRefusal::OversizeSurface.code(), 46);
        assert_eq!(VolumeRefusal::OversizeSurface.name(), "oversize-surface");
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::NotAttached
            )),
            "no-surface"
        );
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::EmptyExtent
            )),
            "empty-extent"
        );
        assert_eq!(VolumeRefusal::EmptyExtent.code(), 53);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::NoRenderAttachment
            )),
            "no-render-attachment"
        );
        assert_eq!(VolumeRefusal::NoRenderAttachment.code(), 54);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::NoPresentMode
            )),
            "no-present-mode"
        );
        assert_eq!(VolumeRefusal::NoPresentMode.code(), 55);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::NoAlphaMode
            )),
            "no-alpha-mode"
        );
        assert_eq!(VolumeRefusal::NoAlphaMode.code(), 56);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::FormatDiffers
            )),
            "surface-format"
        );
        assert_eq!(VolumeRefusal::SurfaceFormat.code(), 57);
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Surface(
                ocelli_render::SurfaceError::Create(
                    "wgpu surface reconfigure failed: the surface is outdated".to_owned()
                )
            )),
            "surface-create"
        );
        assert_eq!(VolumeRefusal::SurfaceCreate.code(), 58);
        // The extent cause is the scale refusal's, the same backing-store
        // input the glue names device-scale before the table is touched.
        assert_eq!(
            map(crate::canvas_rejection::ResizeRejection::Extent(
                ocelli_render::ExtentError::NonPositiveRatio
            )),
            "device-scale"
        );
        let scale = super::resize_scale_refusal(ocelli_render::ExtentError::NonPositiveRatio);
        assert_eq!(scale, "device-scale");
        assert_eq!(VolumeRefusal::DeviceScale.code(), 47);
        assert_eq!(VolumeRefusal::DeviceScale.name(), "device-scale");
        let extent = super::tier_c_extent_refusal(ocelli_render::ExtentError::NonFinite);
        assert_eq!(extent, "tier-c-extent");
        assert_eq!(VolumeRefusal::TierCExtent.code(), 48);
        assert_eq!(VolumeRefusal::TierCExtent.name(), "tier-c-extent");
        // Distinct from the bind's device-open, and never code 0.
        assert_eq!(VolumeRefusal::DeviceOpen.code(), 45);
        for refusal in [
            VolumeRefusal::OversizeSurface,
            VolumeRefusal::DeviceScale,
            VolumeRefusal::TierCExtent,
            VolumeRefusal::ViewportRange,
            VolumeRefusal::TableBusy,
            VolumeRefusal::NoSurface,
            VolumeRefusal::TierCNoDevice,
            VolumeRefusal::EmptyExtent,
            VolumeRefusal::NoRenderAttachment,
            VolumeRefusal::NoPresentMode,
            VolumeRefusal::NoAlphaMode,
            VolumeRefusal::SurfaceFormat,
            VolumeRefusal::SurfaceCreate,
        ] {
            let name = refusal.clone().name();
            assert_ne!(
                refusal.clone().code(),
                45,
                "{} is not the bind's device-open",
                name
            );
            assert_ne!(refusal.clone().code(), 0, "{} is never code 0", name);
            assert!(!name.is_empty(), "{} is never a blank name", name);
        }
        // The rejection's own text is never echoed: the wgpu wording behind
        // a surface create never reaches the name, and the mapped names are
        // the vocabulary's own words.
        let surface = map(crate::canvas_rejection::ResizeRejection::Surface(
            ocelli_render::SurfaceError::Create(
                "wgpu surface reconfigure failed: the surface is outdated".to_owned(),
            ),
        ));
        assert!(!surface.contains("wgpu"));
        assert!(!surface.contains("outdated"));
    }

    #[test]
    fn named_planes_report_their_own_spacing_facts_and_edge_letters() {
        // AC6 on the AC1 fixture. The sagittal plane of the volume holds
        // axis 0 still and steps axis 1 along the display row and axis 2
        // down the display column: width 3, height 3, `column_mm` 0.8 and
        // `row_mm` 10.0 from the OrthoImage itself, not the acquired
        // slice's 0.8 and 1.6, PS3.3 C.7.6.2.1-1. The letters come from
        // the plane's own cosines: display row (0,1,0) names P on the
        // right and A on the left, display column (0,0,-1) names F at the
        // bottom and H at the top, the plan's left A, right P, top H,
        // bottom F. Superior is at the top: row 0 is the largest patient
        // z of the two ends. Every named plane has zero absent samples.
        // The coronal plane at j = 1 pixel (3, 0) holds voxel (3, 1, 2) =
        // 213, the plan's far-corner value.
        reset();
        stage_ac1(10, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(10, 0);
        assert_ne!(handle, 0, "the AC1 volume constructs");
        // Acquired.
        assert_eq!(volume_plane(handle, 0, 0, 1.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the acquired plane's facts");
        assert_eq!((facts.width, facts.height), (4, 3));
        assert!((facts.column_mm - 1.6).abs() < 1e-12);
        assert!((facts.row_mm - 0.8).abs() < 1e-12);
        assert_eq!(facts.absent, 0, "the acquired plane is complete");
        assert_eq!(facts.letters, ['R', 'L', 'A', 'P']);
        // Patient axial, the same plane under its patient name.
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the axial plane's facts");
        assert_eq!((facts.width, facts.height), (4, 3));
        assert!((facts.column_mm - 1.6).abs() < 1e-12);
        assert!((facts.row_mm - 0.8).abs() < 1e-12);
        assert_eq!(facts.absent, 0);
        assert_eq!(facts.letters, ['R', 'L', 'A', 'P']);
        // Patient sagittal at i = 2.
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the sagittal plane's facts");
        assert_eq!(facts.residency, u64::from(handle));
        assert_eq!((facts.width, facts.height), (3, 3));
        assert!((facts.column_mm - 0.8).abs() < 1e-12);
        assert!((facts.row_mm - 10.0).abs() < 1e-12);
        assert_eq!(facts.absent, 0, "the sagittal plane is complete");
        assert_eq!(facts.letters, ['A', 'P', 'H', 'F']);
        // The sagittal reply's aspect through the page's greyAspect is
        // aspectX 1 and aspectY 12.5: row_mm over column_mm.
        assert!((facts.row_mm / facts.column_mm - 12.5).abs() < 1e-9);
        // Superior at the top: pixel (0, 0) is at patient z 20, the larger
        // end, and pixel (0, 2) at z 0.
        let record = volume_probe(handle, 0, 0, 0);
        let (_, _, patient) = decoded_probe(&record);
        assert!((patient[2] - 20.0).abs() < 1e-9, "row 0 is superior");
        let record = volume_probe(handle, 0, 0, 2);
        let (_, _, patient) = decoded_probe(&record);
        assert!(patient[2].abs() < 1e-9, "row 2 is inferior");
        // The sagittal readout of the AC8 cross-check: pixel (1, 0) is
        // voxel (2, 1, 2) = 212 at (3.2, 0.8, 20.0).
        let record = volume_probe(handle, 0, 1, 0);
        let (id, value, patient) = decoded_probe(&record);
        assert_eq!(id, u64::from(handle));
        assert!((value - 212.0).abs() < 1e-4);
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 20.0).abs() < 1e-9);
        // Patient coronal at j = 1: width 4, height 3, `column_mm` 1.6,
        // `row_mm` 10.0, the letters left R, right L, top H, bottom F, and
        // the far corner pixel (3, 0) holds voxel (3, 1, 2) = 213 at
        // (4.8, 0.8, 20.0).
        assert_eq!(volume_plane(handle, 0, 3, 1.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the coronal plane's facts");
        assert_eq!((facts.width, facts.height), (4, 3));
        assert!((facts.column_mm - 1.6).abs() < 1e-12);
        assert!((facts.row_mm - 10.0).abs() < 1e-12);
        assert_eq!(facts.absent, 0, "the coronal plane is complete");
        assert_eq!(facts.letters, ['R', 'L', 'H', 'F']);
        let record = volume_probe(handle, 0, 3, 0);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value - 213.0).abs() < 1e-4);
        assert!((patient[0] - 4.8).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_coronally_acquired_volume_shows_its_own_plane_under_acquired() {
        // AC6 on Fixture P. IOP `1\0\0\0\0\-1`, IPP `(0, 10k, 0)`, so the
        // slice normal is `(1,0,0) x (0,0,-1)` = `(0,1,0)` and the IPP step
        // lies along it, PS3.3 C.7.6.2.1-1. Voxel (i, j, k) sits at
        // (1.6i, 10k, -0.8j) and holds 100k + 10j + i. "Acquired" at k = 1
        // reads voxel (2, 0, 1) = 102 at pixel (2, 0); the patient
        // sagittal at i = 2 reads voxel (2, 1, 2) = 212 at pixel (2, 1),
        // which a volume-axis sagittal would answer 122; the patient axial
        // at j = 1 reads voxel (2, 1, 0) = 12 at pixel (2, 0). Every
        // named plane is complete.
        reset();
        stage_fixture_p(11);
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(11, 0);
        assert_ne!(handle, 0, "Fixture P constructs");
        // Acquired at k = 1: the acquisition's own plane.
        assert_eq!(volume_plane(handle, 0, 0, 1.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the acquired plane's facts");
        assert_eq!((facts.width, facts.height), (4, 3));
        assert!((facts.column_mm - 1.6).abs() < 1e-12);
        assert!((facts.row_mm - 0.8).abs() < 1e-12);
        assert_eq!(facts.absent, 0);
        assert_eq!(facts.letters, ['R', 'L', 'H', 'F']);
        let record = volume_probe(handle, 0, 2, 0);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value - 102.0).abs() < 1e-4, "voxel (2, 0, 1) = 102");
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 10.0).abs() < 1e-9);
        assert!(patient[2].abs() < 1e-9);
        // Patient sagittal at i = 2: display row along the normal (0,1,0),
        // display column along the column cosine (0,0,-1), width 3,
        // height 3, `column_mm` 10, `row_mm` 0.8, pixel (2, 1) = voxel
        // (2, 1, 2) = 212 at (3.2, 20, -0.8).
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the sagittal plane's facts");
        assert_eq!((facts.width, facts.height), (3, 3));
        assert!((facts.column_mm - 10.0).abs() < 1e-12);
        assert!((facts.row_mm - 0.8).abs() < 1e-12);
        assert_eq!(facts.absent, 0);
        assert_eq!(facts.letters, ['A', 'P', 'H', 'F']);
        let record = volume_probe(handle, 0, 2, 1);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value - 212.0).abs() < 1e-4, "voxel (2, 1, 2) = 212");
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 20.0).abs() < 1e-9);
        assert!((patient[2] + 0.8).abs() < 1e-9);
        // Patient axial at j = 1: width 4, height 3, `column_mm` 1.6,
        // `row_mm` 10, pixel (2, 0) = voxel (2, 1, 0) = 12.
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the axial plane's facts");
        assert_eq!((facts.width, facts.height), (4, 3));
        assert!((facts.column_mm - 1.6).abs() < 1e-12);
        assert!((facts.row_mm - 10.0).abs() < 1e-12);
        assert_eq!(facts.absent, 0);
        let record = volume_probe(handle, 0, 2, 0);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value - 12.0).abs() < 1e-4, "voxel (2, 1, 0) = 12");
        // Voxel (2, 1, 0) sits at (1.6 * 2, 10 * 0, -0.8 * 1), the plan's
        // fixture P placement, PS3.3 C.7.6.2.1-1.
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!(patient[1].abs() < 1e-9);
        assert!((patient[2] + 0.8).abs() < 1e-9);
    }

    #[test]
    fn the_acquired_index_is_mapped_from_the_stack_position_to_the_spatial_slice() {
        // D6's ruling, the reversed series: four axial slices whose
        // Instance Numbers ascend while z descends, PS3.3 C.7.6.2.1-1.
        // Slice k carries IPP z (3-k)*5, so the stack position k and the
        // spatial slice 3-k name different slices, and the voxel value
        // 10k + i names its own slice. The acquired plane at the stack
        // position p must draw the slice that holds k=p, whose probe at
        // column 0 reads 10p at patient z (3-p)*5, never the spatial
        // slice at the same index.
        reset();
        for k in 0..4_u32 {
            let mut pixel = Vec::new();
            for _j in 0..2_u32 {
                for i in 0..3_u32 {
                    pixel.push(
                        u8::try_from(10 * k + i)
                            .unwrap_or_else(|_| unreachable!("the fixture value is at most 32")),
                    );
                }
            }
            stage(
                20,
                k,
                k,
                &slice_file(&SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(3 - k) * 5.0],
                    pixel,
                    rows: 2,
                    columns: 3,
                    iop: "1\\0\\0\\0\\1\\0",
                    spacing: "1.0\\1.0",
                    ..SliceSpec::default()
                }),
                0,
                "",
            );
        }
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(20, 0);
        assert_ne!(handle, 0, "the reversed volume constructs");
        // The acquired plane at stack position 1 draws k=1: the probe at
        // column 0 reads 10 and the patient z is 5. The stack position
        // sent as the spatial index would draw sorted slice 1, k=2, value
        // 20 at z 10, the quietly wrong slice.
        assert_eq!(volume_plane(handle, 0, 0, 1.0, 0.0, 0.0), 1);
        let record = volume_probe(handle, 0, 0, 0);
        let (_, value, patient) = decoded_probe(&record);
        assert!(
            (value - 10.0).abs() < 1e-4,
            "stack position 1 holds k=1, probe {value}"
        );
        assert!(
            (patient[2] - 10.0).abs() < 1e-9,
            "k=1 sits at z (3-1)*5 = 10, got z {}",
            patient[2]
        );
        // Every stack position maps, in both directions of the reversal.
        for p in 0..4_u32 {
            assert_eq!(volume_plane(handle, 0, 0, f64::from(p), 0.0, 0.0), 1);
            let record = volume_probe(handle, 0, 0, 0);
            let (_, value, patient) = decoded_probe(&record);
            assert!(
                (f64::from(value) - f64::from(10 * p)).abs() < 1e-4,
                "stack position {p} holds k={p}, probe {value}"
            );
            assert!(
                (patient[2] - f64::from((3 - p) * 5)).abs() < 1e-9,
                "k={p} sits at z {}, got z {}",
                (3 - p) * 5,
                patient[2]
            );
        }
        // The named patient planes take spatial indices directly: axial
        // slice 0 is the sorted first slice, k=3, whose probe reads 30.
        assert_eq!(volume_plane(handle, 0, 1, 0.0, 0.0, 0.0), 1);
        let record = volume_probe(handle, 0, 0, 0);
        let (_, value, _) = decoded_probe(&record);
        assert!(
            (value - 30.0).abs() < 1e-4,
            "axial slice 0 is k=3, probe {value}"
        );
        // A stack position past the staged count refuses by the plane
        // index's own name, code 26, and keeps the last plane.
        let _ = drained_events();
        let facts_before = cell_facts(0);
        assert_eq!(volume_plane(handle, 0, 0, 4.0, 0.0, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 26, "PlaneOutOfRange");
        assert_eq!(cell_facts(0), facts_before, "the last plane stays");
    }

    #[test]
    fn the_oblique_constructor_matches_the_hand_computed_thirty_degree_table() {
        // AC2's constructor fixture, Tests row: `oblique_plane` on the AC1
        // volume with base axial, 30 and 30 degrees. The first rotation
        // turns axial viewUp (0,-1,0) about viewRight (1,0,0) by 30
        // degrees to (0, -0.866025, -0.5), so the display column is
        // (0, 0.866025, 0.5), and the second turns the display row
        // (1,0,0) about that rotated viewUp to (0.866025, -0.25,
        // 0.433013). Output spacing 0.8, half extents 6.6086 mm along the
        // row and 5.6928 mm along the column, so 19 columns and 17 rows,
        // PS3.3 C.7.6.2.1-1. The centre pixel (9, 8) is the volume centre
        // (2.4, 0.8, 10.0) and holds 111.5, pixel (10, 8) holds 112.8971,
        // pixel (9, 9) holds 124.1603, the stored value being linear in
        // the index as 100k + 10j + i. Every grid corner is outside the
        // volume and reads absent.
        reset();
        stage_ac1(12, "1", "0");
        bind_cpu_cells(1, 24.0, 24.0);
        let handle = volume_construct(12, 0);
        assert_ne!(handle, 0);
        // The base plane is the cell's current named plane, axial by
        // default, so request axial first.
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 0, 4, 0.0, 30.0, 30.0), 1);
        let facts = require(cell_facts(0), "the oblique plane's facts");
        assert_eq!(
            (facts.width, facts.height),
            (19, 17),
            "the projected bounding box"
        );
        assert!(
            (facts.column_mm - 0.8).abs() < 1e-12,
            "the smallest spacing"
        );
        assert!((facts.row_mm - 0.8).abs() < 1e-12);
        assert!(facts.absent >= 4, "the grid corners are outside the volume");
        let record = volume_probe(handle, 0, 9, 8);
        let (_, value, patient) = decoded_probe(&record);
        assert!(
            (value - 111.5).abs() < 1e-3,
            "the centre pixel, got {value}"
        );
        assert!((patient[0] - 2.4).abs() < 1e-6);
        assert!((patient[1] - 0.8).abs() < 1e-6);
        assert!((patient[2] - 10.0).abs() < 1e-6);
        let record = volume_probe(handle, 0, 10, 8);
        let (_, value, patient) = decoded_probe(&record);
        assert!(
            (value - 112.8971).abs() < 1e-3,
            "the plan's pixel (10, 8), got {value}"
        );
        assert!((patient[0] - 3.092820).abs() < 1e-6);
        assert!((patient[1] - 0.6).abs() < 1e-6);
        assert!((patient[2] - 10.346410).abs() < 1e-6);
        let record = volume_probe(handle, 0, 9, 9);
        let (_, value, patient) = decoded_probe(&record);
        assert!(
            (value - 124.1603).abs() < 1e-3,
            "the plan's pixel (9, 9), got {value}"
        );
        assert!((patient[0] - 2.4).abs() < 1e-6);
        assert!((patient[1] - 1.492820).abs() < 1e-6);
        assert!((patient[2] - 10.4).abs() < 1e-6);
        // The corners read absent: the probe refuses them by name in the
        // 32-byte refusal record, NoSample with the handle the request
        // named, the lead ruling after slice C2b review pass 1.
        for (column, row) in [(0_u32, 0_u32), (18, 0), (0, 16), (18, 16)] {
            let record = volume_probe(handle, 0, column, row);
            assert_eq!(
                record.len(),
                32,
                "the corner pixel ({column}, {row}) refuses in the fixed record"
            );
            assert_eq!(le_u32(&record, 8), 36, "NoSample");
        }
    }

    #[test]
    fn the_cursor_follow_answers_edge_and_moved_on_an_axial_target() {
        // AC9, the axial rows over the plan's volume V. The target cell
        // holds the axial plane at k = 2, whose origin Equation
        // C.7.6.2.1-1 places at (0, 0, 4) with row cosine (1, 0, 0),
        // column cosine (0, 1, 0) and both in-plane steps 0.5 mm, so the
        // point (0.5, 1.5, z) reads column (0.5 - 0) / 0.5 = 1 and row
        // 1.5 / 0.5 = 3 on it, page (1.5, 3.5), whatever z is. The hold
        // `named_hold` builds from the same volume has anchor (0, 0, 0),
        // normal (0, 0, 1), spacing 2 mm and index 2, so the signed
        // offset of (0.5, 1.5, z) is z - 4 and the fractional index is
        // 2 + (z - 4) / 2.
        reset();
        stage_v(80);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(80, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 2.0, 0.0, 0.0), 1);
        // Point (0.5, 1.5, 20): offset 20 - 4 = 16, f = 2 + 16 / 2 = 10,
        // above the extent's 4.5 face, so the follow refuses Edge and
        // the plane is kept. The draw distance is the hold's own signed
        // offset at the held index, 16 mm, past the 5 mm display
        // threshold, and the page point (1.5, 3.5) is inside the 4 by 4
        // plane.
        let record = volume_cursor_point(0.5, 1.5, 20.0, FRAME_OF_REFERENCE, &[0]);
        assert_eq!(
            record.len(),
            CURSOR_HEADER_BYTES + CURSOR_TARGET_BYTES,
            "one fixed header plus one fixed record"
        );
        let (point, frame) = cursor_header(&record);
        assert_exact(point[0], 0.5, "the source point's x");
        assert_exact(point[1], 1.5, "the source point's y");
        assert_exact(point[2], 20.0, "the source point's z");
        assert_eq!(frame, FRAME_OF_REFERENCE, "the source UID echo");
        let view = cursor_target(&record, 0);
        assert_eq!(
            view.residency,
            u64::from(handle),
            "the target's residency id"
        );
        assert_eq!(view.mode, 1, "the held plane's stamp mode, axial");
        assert_exact(view.index, 2.0, "the held plane's stamp index");
        assert_eq!(view.status, CursorStatus::Edge.code());
        assert_exact(view.moved_index, 0.0, "an edge names no move");
        assert_exact(view.distance_mm, 16.0, "the held plane's signed offset");
        assert_exact(view.page[0], 1.5, "the page column of x 0.5");
        assert_exact(view.page[1], 3.5, "the page row of y 1.5");
        assert_eq!(view.threshold, 1, "16 mm is past the 5 mm threshold");
        assert_eq!(view.outside, 0, "page (1.5, 3.5) is inside 4 by 4");
        // Point (0.5, 1.5, 9): offset 5, f = 4.5, the upper edge tie,
        // which resolves inward to index 4, the plane at z = 8. The
        // distance is signed against the moved plane, 9 - 8 = 1 mm.
        let record = volume_cursor_point(0.5, 1.5, 9.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(view.moved_index, 4.0, "the inward edge tie");
        assert_exact(view.distance_mm, 1.0, "the moved plane's signed offset");
        assert_eq!(view.threshold, 0, "1 mm is inside the threshold");
        // AC9: the moved row draws at page (1.5, 3.5), the held plane's
        // own page point, whose origin Equation C.7.6.2.1-1 places at
        // (0, 0, 4) with both in-plane steps 0.5 mm.
        assert_exact(view.page[0], 1.5, "the held plane's page column");
        assert_exact(view.page[1], 3.5, "the held plane's page row");
        assert_eq!(view.outside, 0, "page (1.5, 3.5) is inside 4 by 4");
    }

    #[test]
    fn the_cursor_threshold_reads_the_plane_the_answer_names() {
        // AC9, the threshold rows. Axial held at k = 0, the plane at
        // z = 0, so the offset of (0.5, 1.5, z) is z and the fractional
        // index is z / 2.
        reset();
        stage_v(81);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(81, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 0.0, 0.0, 0.0), 1);
        // Point (0.5, 1.5, -5): offset -5, f = -2.5, below the -0.5
        // face, so Edge and kept. The signed distance is exactly -5 mm,
        // whose magnitude meets the 5 mm display threshold without going
        // under it, so the record answers threshold.
        let record = volume_cursor_point(0.5, 1.5, -5.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Edge.code());
        assert_exact(view.distance_mm, -5.0, "the held plane's signed offset");
        assert_eq!(view.threshold, 1, "exactly 5 mm is not within 5 mm");
        // Point (0.5, 1.5, 6): offset 6, f = 3, so the plane moves to
        // index 3, the plane at z = 6. The distance is signed against
        // the moved plane, 0 mm, inside the threshold. Against the held
        // plane it would be 6 mm and the record would answer threshold,
        // so this record alone tells the two distances apart.
        let record = volume_cursor_point(0.5, 1.5, 6.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(view.moved_index, 3.0, "the moved index, page terms");
        assert_exact(view.distance_mm, 0.0, "the moved plane's signed offset");
        assert_eq!(view.threshold, 0);
        assert_exact(view.page[0], 1.5, "the held plane's page column");
        assert_exact(view.page[1], 3.5, "the held plane's page row");
        // Axial held at k = 4, the plane at z = 8: the offset of
        // (0.5, 1.5, 12.75) is 12.75 - 8 = 4.75, f = 4 + 2.375 = 6.375,
        // above the 4.5 face, so Edge and kept, the distance 4.75 mm,
        // inside the threshold, page (1.5, 3.5) inside.
        assert_eq!(volume_plane(handle, 0, 1, 4.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(0.5, 1.5, 12.75, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Edge.code());
        assert_exact(view.distance_mm, 4.75, "the held plane's signed offset");
        assert_eq!(view.threshold, 0, "4.75 mm is inside the threshold");
        assert_exact(view.page[0], 1.5, "the page column");
        assert_exact(view.page[1], 3.5, "the page row");
        assert_eq!(view.outside, 0);
    }

    #[test]
    fn the_cursor_threshold_reads_the_holds_own_offset() {
        // D1, the lead ruling after slice D review pass 1. The series is
        // eight axial slices with IPP of slice k (0, 0, 3k), so Equation
        // C.7.6.2.1-1 places voxel (i, j, k) at (0.5 i, 0.5 j, 3 k) and
        // the hold `named_hold` builds at k = 7 has anchor (0, 0, 0),
        // normal (0, 0, 1), spacing 3 mm and index 7, the plane at
        // z = 21. The point (0.5, 1.5, 26) has the signed offset
        // 26 - 21 = 5 mm along the normal, the hold's own, which `follow`
        // reads for the dead zone and the rounding: the fractional index
        // 7 + 5 / 3 is past the extent 8's 7.5 face, so the follow
        // refuses Edge and the plane is kept. The draw distance is that
        // same offset, 5 mm, and cornerstone3D 5.8.2's `displayThreshold`
        // keeps the cursor only when the distance is under 5 mm
        // (`ReferenceCursors.js:275`), so exactly 5 mm answers threshold.
        // The distance rebuilt from the index instead,
        // (7 + 5/3 - 7) * 3, is not exactly 5 in binary f64, so a worker
        // that recomputes it answers drawn here.
        reset();
        stage_spacing3(89);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(89, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 7.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(0.5, 1.5, 26.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Edge.code());
        assert_exact(view.moved_index, 0.0, "an edge names no move");
        assert_eq!(view.mode, 1, "the held plane's stamp mode, axial");
        assert_exact(view.index, 7.0, "the held plane's stamp index");
        assert_exact(view.distance_mm, 5.0, "the hold's own signed offset");
        assert_eq!(view.threshold, 1, "exactly 5 mm is not within 5 mm");
        assert_exact(view.page[0], 1.5, "the page column of x 0.5");
        assert_exact(view.page[1], 3.5, "the page row of y 1.5");
        assert_eq!(view.outside, 0, "page (1.5, 3.5) is inside 4 by 4");
    }

    #[test]
    fn the_cursor_page_rules_on_a_sagittal_target() {
        // AC9, the sagittal rows. The sagittal plane at i = 2 holds x
        // index 2, so Equation C.7.6.2.1-1 places its origin at voxel
        // (2, 0, 4), the world point (1, 0, 8), with the display row
        // along y at 0.5 mm and the display column along -z at 2 mm.
        // The point (1, 1.75, 4) reads column 1.75 / 0.5 = 3.5 and row
        // (8 - 4) / 2 = 2 on it, so its page point is (4.0, 2.5): page x
        // exactly the 4-column plane's width, inside because the edges
        // belong to the last cell. The hold runs along x at 0.5 mm from
        // index 2, so the offset of x = 1 is 1 - 1 = 0, inside the
        // 0.5 mm dead zone, and the distance is 0.
        reset();
        stage_v(82);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(82, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(1.0, 1.75, 4.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code());
        assert_exact(view.distance_mm, 0.0, "inside the dead zone");
        assert_exact(view.page[0], 4.0, "page x exactly the width");
        assert_exact(view.page[1], 2.5, "the page row");
        assert_eq!(view.threshold, 0);
        assert_eq!(view.outside, 0, "the width's edge is inside");
        assert_eq!(view.mode, 2, "the held plane's stamp mode, sagittal");
        assert_exact(view.index, 2.0, "the held plane's stamp index");
        // Point (1, 2.0, 4): column 2.0 / 0.5 = 4.0, page x 4.5, half a
        // pixel past the width, outside.
        let record = volume_cursor_point(1.0, 2.0, 4.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code());
        assert_exact(view.page[0], 4.5, "half a pixel past the width");
        assert_eq!(view.outside, 1);
        // AC9, the moved row the review's pass 1 S4 names, the one row
        // that pins a negative distance against a moved plane. The point
        // x 0.25 has the signed offset 0.25 - 1 = -0.75 from the held
        // plane at x = 1, past the 0.5 mm dead zone, and the fractional
        // index 2 - 1.5 = 0.5 ties 0 and 1, which the stack rule's
        // direction resolves to the higher index 1, the plane at x = 0.5.
        // The distance is signed against the moved plane, 0.25 - 0.5 =
        // -0.25 mm, absolute 0.25, inside the 5 mm threshold, and the
        // moved index in the page's terms is the spatial index 1. The
        // page point stays the held plane's own, column 3.5, row 2, so
        // page (4.0, 2.5) inside.
        let record = volume_cursor_point(0.25, 1.75, 4.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(
            view.moved_index,
            1.0,
            "the interior tie to the higher index",
        );
        assert_exact(view.distance_mm, -0.25, "signed against the moved plane");
        assert_eq!(view.threshold, 0, "0.25 mm is inside the threshold");
        assert_exact(view.page[0], 4.0, "the held plane's page column");
        assert_exact(view.page[1], 2.5, "the held plane's page row");
        assert_eq!(view.outside, 0);
    }

    #[test]
    fn the_cursor_oblique_target_keeps_its_centre_and_draws() {
        // AC10, the oblique target. On V the oblique 0, 0 over axial is
        // centred on the volume index (1.5, 1.5, 2), the world point
        // (0.75, 0.75, 4), with 0.5 mm steps and origin (-0.25, -0.25,
        // 4), so the point (0.75, 0.75, 6) reads column
        // (0.75 - -0.25) / 0.5 = 2, row 2 and signed distance 6 - 4 = 2
        // mm on it, page (2.5, 2.5). An oblique cell names no follow:
        // `oblique_plane` is centred on the volume whatever the request,
        // so the follow answer is oblique-fixed-centre, the plane is
        // unchanged and the draw distance is locate's own.
        reset();
        stage_v(83);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(83, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 4, 0.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(0.75, 0.75, 6.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::ObliqueFixedCentre.code());
        assert_exact(view.moved_index, 0.0, "an oblique names no move");
        assert_exact(view.distance_mm, 2.0, "locate's own distance");
        assert_exact(view.page[0], 2.5, "the page column of 0.75");
        assert_exact(view.page[1], 2.5, "the page row of 0.75");
        assert_eq!(view.threshold, 0, "2 mm is inside the threshold");
        assert_eq!(view.mode, 4, "the held plane's stamp mode, oblique");
    }

    #[test]
    fn the_cursor_cell_source_carries_the_pixel_point_and_draws_the_target() {
        // AC10, the oblique source. The source cell holds the oblique
        // 0, 0 over axial, whose pixel (2, 2) sits at origin + 2 * 0.5 *
        // (1, 0, 0) + 2 * 0.5 * (0, 1, 0) = (0.75, 0.75, 4), Equation
        // C.7.6.2.1-1, and the header carries that point and the source
        // residency's UID. The target cell holds the axial plane at
        // k = 1, z = 2, which reads column 0.75 / 0.5 = 1.5 and row 1.5
        // on it, page (2.0, 2.0). The hold along z at 2 mm from index 1
        // gives offset 4 - 2 = 2 and f = 1 + 2 / 2 = 2, so the follow
        // moves to index 2 and the distance against the moved plane
        // z = 4 is 0.
        reset();
        stage_v(84);
        bind_cpu_cells(2, 32.0, 32.0);
        let handle = volume_construct(84, 0);
        assert_ne!(handle, 0);
        // The second cell holds the same residency through the adopt
        // construct, the path a constructing viewport links its cell by.
        assert_eq!(
            volume_construct(84, 1),
            handle,
            "the adopt returns the same id"
        );
        assert_eq!(volume_plane(handle, 0, 4, 0.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 1, 1, 1.0, 0.0, 0.0), 1);
        let record = volume_cursor_cell(handle, 0, 2, 2, &[1]);
        assert_eq!(record.len(), CURSOR_HEADER_BYTES + CURSOR_TARGET_BYTES);
        let (point, frame) = cursor_header(&record);
        assert_exact(point[0], 0.75, "pixel (2, 2)'s x");
        assert_exact(point[1], 0.75, "pixel (2, 2)'s y");
        assert_exact(point[2], 4.0, "pixel (2, 2)'s z");
        assert_eq!(frame, FRAME_OF_REFERENCE, "the source residency's UID");
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(view.moved_index, 2.0, "the moved index");
        assert_exact(view.distance_mm, 0.0, "the moved plane's signed offset");
        assert_exact(view.page[0], 2.0, "the page column");
        assert_exact(view.page[1], 2.0, "the page row");
        assert_eq!(view.mode, 1, "the axial target's stamp mode");
        assert_exact(view.index, 1.0, "the axial target's stamp index");
    }

    /// The cursor-on-a-slab fixture series: nine axial slices, Rows 4 by
    /// Columns 4, IOP `1\0\0\0\1\0`, Pixel Spacing `0.5\1.0`, PS3.3 Table
    /// C.7-10, and IPP of slice k `(0, 0, k)`, so Equation C.7.6.2.1-1
    /// places voxel `(i, j, k)` at `(1.0 i, 0.5 j, 1.0 k)`. Every spacing
    /// is a power of two, so the rows' hand values read exact.
    fn stage_cursor_slab_series(series: u32) {
        for k in 0..9_u32 {
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k)],
                    rows: 4,
                    columns: 4,
                    pixel: vec![0_u8; 16],
                    spacing: "0.5\\1.0",
                    ..SliceSpec::default()
                },
            );
        }
    }

    #[test]
    fn the_cursor_on_a_slab_cell_answers_at_the_slabs_centre_plane() {
        // D1's lead ruling after the sprint merge review, 2026-12-02. The
        // cell draws the axial plane at k = 2, then an admitted slab at
        // k = 5, and the cursor exchange after it reads the plane the slab
        // is centred on, the slab's still frame, never the plane the cell
        // drew earlier. The slab's centre plane is the axial plane at
        // k = 5, whose origin is voxel (0, 0, 5) at (0, 0, 5) and whose
        // grid steps 1.0 mm per column along x and 0.5 mm per row along y,
        // Equation C.7.6.2.1-1. The source pixel (1, 2) sits at origin +
        // 1 * 1.0 * (1, 0, 0) + 2 * 0.5 * (0, 1, 0) = (1.0, 1.0, 5.0). The
        // target is the same cell, so the answer's stamp names the slab's
        // still frame, axial at 5, and the point sits on the plane it
        // names: locate reads column 1.0 / 1.0 = 1.0 and row 1.0 / 0.5 =
        // 2.0, page (1.5, 2.5) inside the 4 by 4 grid, the hold along z at
        // 0 mm from index 5 keeps, and the distance against the held plane
        // is 0.
        reset();
        stage_cursor_slab_series(90);
        let bound =
            with_worker(|worker| worker.bind_gpu_cell(0, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the gpu-shaped cell bind was refused");
        let handle = volume_construct(90, 0);
        assert_ne!(handle, 0);
        // The plane leg is the real host path, `prepare_plane_draw` then
        // `commit_plane_drawn` with `drew` false, what
        // `draw_and_commit_plane` runs without its GPU half: only the GPU
        // half, the graph's draw order and its blit, needs a device. The
        // commit lands the state a drawn axial plane at k = 2 leaves.
        draw_plane_leg(handle, 1, 2.0);
        assert_eq!(volume_slab(handle, 0, 1, 5.0, 0.0, 0.0, 2.0, 0), 1);
        let record = volume_cursor_cell(handle, 0, 1, 2, &[0]);
        assert_eq!(record.len(), CURSOR_HEADER_BYTES + CURSOR_TARGET_BYTES);
        let (point, frame) = cursor_header(&record);
        assert_exact(point[0], 1.0, "pixel (1, 2)'s x on the centre plane");
        assert_exact(point[1], 1.0, "pixel (1, 2)'s y on the centre plane");
        assert_exact(point[2], 5.0, "pixel (1, 2)'s z on the centre plane");
        assert_eq!(frame, FRAME_OF_REFERENCE, "the source residency's UID");
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code(), "the point is on it");
        assert_exact(view.moved_index, 0.0, "the follow kept the index");
        assert_exact(view.distance_mm, 0.0, "the held plane's signed offset");
        assert_exact(view.page[0], 1.5, "the page column");
        assert_exact(view.page[1], 2.5, "the page row");
        assert_eq!(view.mode, 1, "the slab's stamp mode");
        assert_exact(view.index, 5.0, "the slab's still index");
        assert_eq!(view.threshold, 0, "the 0 mm offset is inside the threshold");
        assert_eq!(view.outside, 0, "the page point is inside the slab grid");
    }

    #[test]
    fn a_refused_slab_leaves_the_cursor_on_the_geometry_the_cell_holds() {
        // D1's lead ruling after the sprint merge review. The same fixture
        // and the same exchange as the row above: the admitted slab at
        // k = 5 moves the geometry the cursor reads to the slab's centre
        // plane, and a refused slab at k = 7, its blend wire code 4 above
        // the 0 to 3 the codes name, moves nothing. Both cursors answer
        // the source pixel (1, 2) at (1.0, 1.0, 5.0), Equation
        // C.7.6.2.1-1 as the row above computes it, and both stamps name
        // the still frame the admitted slab drew, axial at 5.
        reset();
        stage_cursor_slab_series(91);
        let bound =
            with_worker(|worker| worker.bind_gpu_cell(0, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the gpu-shaped cell bind was refused");
        let handle = volume_construct(91, 0);
        assert_ne!(handle, 0);
        // The plane leg as the row above drives it: `prepare_plane_draw`
        // then `commit_plane_drawn` with `drew` false, the real host path
        // whose only device half is the graph's draw order and its blit.
        draw_plane_leg(handle, 1, 2.0);
        assert_eq!(volume_slab(handle, 0, 1, 5.0, 0.0, 0.0, 2.0, 0), 1);
        let record = volume_cursor_cell(handle, 0, 1, 2, &[0]);
        let view = cursor_target(&record, 0);
        assert_exact(view.index, 5.0, "the admitted slab's still frame");
        assert_eq!(volume_slab(handle, 0, 1, 7.0, 0.0, 0.0, 2.0, 4), 0);
        assert_eq!(volume_refusal_code(), 64, "slab-blend");
        let record = volume_cursor_cell(handle, 0, 1, 2, &[0]);
        let (point, _) = cursor_header(&record);
        assert_exact(point[2], 5.0, "the refused slab moved nothing");
        let view = cursor_target(&record, 0);
        assert_exact(view.index, 5.0, "the stamp stays on the admitted slab");
    }

    #[test]
    fn the_cursor_on_a_coronal_slab_answers_inside_a_4_by_9_grid() {
        // S1 of the cursor slab review, the same fixture and the same
        // plane leg as the row above: the cell draws the axial plane at
        // k = 2 through `prepare_plane_draw` and `commit_plane_drawn`,
        // then an admitted coronal slab at index 1 with thickness 1.0.
        // PS3.3 C.7.6.2.1.1, Equation C.7.6.2.1-1 with Table C.7-10: the
        // voxels sit at (1.0 i, 0.5 j, 1.0 k), so the coronal still frame
        // at index 1 is the plane y = 1 * 0.5 = 0.5, the row spacing's
        // own step. In LPS the coronal display's right is +x and its down
        // is -z, so the still frame's grid runs 4 columns of 1.0 mm along
        // +x and 9 rows of 1.0 mm along -z from the slice at k = 8: a 4
        // by 9 grid. The source pixel (1, 5) sits at (1 * 1.0, 0.5,
        // 8 - 5) = (1.0, 0.5, 3.0), and the page point is (1.5, 5.5),
        // inside the grid. A 4 by 4 axial grid is square, so only this
        // row pins `cursor_hold`'s width and height apart: the axial rows
        // above survive the two swapped. The stamp names the slab's still
        // frame, coronal at 1.
        reset();
        stage_cursor_slab_series(93);
        let bound =
            with_worker(|worker| worker.bind_gpu_cell(0, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the gpu-shaped cell bind was refused");
        let handle = volume_construct(93, 0);
        assert_ne!(handle, 0);
        draw_plane_leg(handle, 1, 2.0);
        assert_eq!(volume_slab(handle, 0, 3, 1.0, 0.0, 0.0, 1.0, 0), 1);
        let record = volume_cursor_cell(handle, 0, 1, 5, &[0]);
        assert_eq!(record.len(), CURSOR_HEADER_BYTES + CURSOR_TARGET_BYTES);
        let (point, frame) = cursor_header(&record);
        assert_exact(point[0], 1.0, "pixel (1, 5)'s x on the centre plane");
        assert_exact(point[1], 0.5, "pixel (1, 5)'s y on the centre plane");
        assert_exact(point[2], 3.0, "pixel (1, 5)'s z on the centre plane");
        assert_eq!(frame, FRAME_OF_REFERENCE, "the source residency's UID");
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code(), "the point is on it");
        assert_exact(view.moved_index, 0.0, "the follow kept the index");
        assert_exact(view.distance_mm, 0.0, "the held plane's signed offset");
        assert_exact(view.page[0], 1.5, "the page column");
        assert_exact(view.page[1], 5.5, "the page row");
        assert_eq!(view.mode, 3, "the slab's stamp mode");
        assert_exact(view.index, 1.0, "the slab's still index");
        assert_eq!(view.threshold, 0, "the 0 mm offset is inside the threshold");
        assert_eq!(view.outside, 0, "the page point is inside the slab grid");
    }

    #[test]
    fn the_cursor_moves_an_acquired_target_in_stack_terms() {
        // AC11, the acquired mapping. The series is staged in reverse:
        // the slice at stack position p carries IPP (0, 0, 2 (4 - p)), so
        // the residency's stack_slice maps position p to spatial slice
        // 4 - p. The target cell holds the acquired plane at stack
        // position 2, so its held spatial index is 2 and its stamp index
        // is the stack position 2 the page sent, D6's mapping. The point
        // (0.5, 1.5, 2) has offset 2 - 4 = -2 from the held plane and
        // f = 2 - 2 / 2 = 1, so the hold moves to spatial slice 1, whose
        // stack position is 3. The record names 3, the page's terms, not
        // the spatial 1: sent as the acquired index 1, the page would
        // draw spatial slice 4 - 1 = 3, the wrong plane.
        reset();
        stage_v_reverse(85);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(85, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 0, 2.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(0.5, 1.5, 2.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(view.moved_index, 3.0, "the moved stack position");
        assert_eq!(view.mode, 0, "the acquired stamp mode");
        assert_exact(view.index, 2.0, "the stamp's stack position");
        assert_exact(view.distance_mm, 0.0, "the moved plane's signed offset");
    }

    #[test]
    fn the_cursor_holds_an_acquired_target_at_its_own_spatial_slice() {
        // D2, the lead ruling after slice D review pass 1. The series is
        // staged in reverse, so the slice at stack position p carries IPP
        // (0, 0, 2 (4 - p)) and Equation C.7.6.2.1-1 sorts it to spatial
        // slice 4 - p: stack position 1 is spatial slice 3, the plane at
        // z = 6. The target cell holds the acquired plane at stack
        // position 1, so the cursor must build its hold from spatial
        // slice 3 through `stack_slice`, not from the stamp's own index.
        // The point (0.5, 1.5, 6) sits on that plane, offset 6 - 6 = 0,
        // inside the 0.5 mm dead zone, so the follow answers Kept and the
        // distance is 0. The point (0.5, 1.5, 2) has offset 2 - 6 = -4
        // and f = 3 - 4 / 2 = 1, so the follow moves to spatial slice 1,
        // whose stack position is 3, and the distance against the moved
        // plane z = 2 is 0. A hold built from the stamp index instead
        // would sit at spatial slice 1, z = 2, and answer the first point
        // Moved and the second Kept.
        reset();
        stage_v_reverse(90);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(90, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 0, 1.0, 0.0, 0.0), 1);
        let record = volume_cursor_point(0.5, 1.5, 6.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code());
        assert_exact(view.distance_mm, 0.0, "the point sits on the held plane");
        assert_eq!(view.mode, 0, "the acquired stamp mode");
        assert_exact(view.index, 1.0, "the stamp's stack position");
        // The point two slices below moves the plane to spatial slice 1,
        // named back in the page's terms as stack position 3.
        let record = volume_cursor_point(0.5, 1.5, 2.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Moved.code());
        assert_exact(view.moved_index, 3.0, "the moved stack position");
        assert_exact(view.distance_mm, 0.0, "the moved plane's signed offset");
    }

    #[test]
    fn the_cursor_refuses_a_foreign_or_missing_frame_of_reference() {
        // AC11, the UID rule. The target residency's UID is 2.25.203. A
        // cell source of UID 2.25.777 links nothing, PS3.3 C.7.4.1.1.1:
        // the Frame of Reference UID identifies the Frame of Reference,
        // and different UIDs are different Frames of Reference. So do
        // the point source's missing-UID spellings, `-` and the empty
        // text, which are None and link nothing, not even to another
        // missing one.
        reset();
        stage_v(86);
        stage_v_uid(87, "2.25.777");
        bind_cpu_cells(2, 32.0, 32.0);
        let target = volume_construct(86, 0);
        let source = volume_construct(87, 1);
        assert_ne!(target, 0);
        assert_ne!(source, 0);
        assert_eq!(volume_plane(target, 0, 1, 0.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(source, 1, 1, 0.0, 0.0, 0.0), 1);
        // A cell source of the other UID answers frame-of-reference: no
        // move, no draw, the zero distance. The refusal still echoes the
        // target's residency id and the held plane's stamp, AC11, so the
        // page's commit rule can tell a refusal about the plane it was
        // computed on from one about no plane at all.
        let record = volume_cursor_cell(source, 1, 1, 1, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::FrameOfReference.code());
        assert_eq!(
            view.residency,
            u64::from(target),
            "the refusal echoes the target's residency id"
        );
        assert_eq!(view.mode, 1, "the held plane's stamp mode, axial");
        assert_exact(view.index, 0.0, "the held plane's stamp index");
        assert_exact(view.distance_mm, 0.0, "a refusal names no draw");
        assert_exact(view.moved_index, 0.0, "a refusal names no move");
        // So do the point source's missing-UID spellings, and each
        // refusal carries the same echo.
        for frame in ["-", ""] {
            let record = volume_cursor_point(0.5, 1.5, 4.0, frame, &[0]);
            let view = cursor_target(&record, 0);
            assert_eq!(
                view.status,
                CursorStatus::FrameOfReference.code(),
                "the missing UID {frame} links nothing"
            );
            assert_eq!(
                view.residency,
                u64::from(target),
                "the refusal echoes the target's residency id"
            );
            assert_eq!(view.mode, 1, "the held plane's stamp mode, axial");
            assert_exact(view.index, 0.0, "the held plane's stamp index");
        }
        // The same UID links: the point source of the target's own UID
        // reaches the follow and answers the dead zone's kept.
        let record = volume_cursor_point(0.5, 1.5, 0.0, FRAME_OF_REFERENCE, &[0]);
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code());
    }

    #[test]
    fn the_cursor_refuses_a_frame_of_reference_over_its_64_bytes() {
        // N2, the lead ruling after slice D review pass 1. PS3.5 Table
        // 6.2-1 bounds UI at 64 characters, the bound the header's frame
        // field carries. A point source whose frame text is longer is not
        // a UID this worker can echo: truncating it would answer a
        // different UID that links the wrong Frame of Reference, so the
        // call is refused by name instead, the residency field 0 because
        // a point source names no handle. The target's own Frame of
        // Reference UID is exactly 64 bytes here, so the boundary itself
        // is exercised on both sides: the same UID at 64 bytes links, and
        // one byte past it refuses.
        let long_uid: &'static str =
            Box::leak(format!("2.25.203.{}", "1".repeat(55)).into_boxed_str());
        reset();
        stage_v_uid(91, long_uid);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(91, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 0.0, 0.0, 0.0), 1);
        assert_eq!(long_uid.len(), 64, "exactly the bound a UI carries");
        let over = format!("{long_uid}1");
        assert_eq!(over.len(), 65, "one byte past the 64 a UI carries");
        let record = volume_cursor_point(0.5, 1.5, 4.0, &over, &[0]);
        assert_eq!(record.len(), 32, "the fixed refusal record");
        assert_eq!(
            bytes_to_u64(&record, 0),
            0,
            "a point source names no handle"
        );
        assert_eq!(
            le_u32(&record, 8),
            VolumeRefusal::CursorFrameTooLong.code(),
            "the refusal's own code"
        );
        let name = b"cursor-uid-too-long";
        for (at, byte) in name.iter().enumerate() {
            assert_eq!(record.get(12 + at), Some(byte), "the refusal's name");
        }
        assert_eq!(
            record.get(12 + name.len()),
            Some(&0),
            "the name is NUL-padded"
        );
        // The 64-byte boundary itself still links: the header carries the
        // UID whole and the follow answers the dead zone's kept.
        let record = volume_cursor_point(0.5, 1.5, 0.0, long_uid, &[0]);
        let (point, frame) = cursor_header(&record);
        assert_eq!(frame, long_uid, "the source UID echo, untruncated");
        assert_exact(point[2], 0.0, "the source point's z");
        let view = cursor_target(&record, 0);
        assert_eq!(view.status, CursorStatus::Kept.code(), "the dead zone");
    }

    #[test]
    fn the_cursor_record_length_is_fixed_and_pin_the_refusals() {
        // AC11, the fixed record and the refusal vocabulary. The reply
        // is one fixed header plus one fixed record per target, 88 + 68n
        // bytes for n targets, and never grows with the volume, the UID
        // or the point. A handle no residency holds refuses the call in
        // the probe refusal's own 32-byte record, and so does a source
        // viewport that names no cell.
        reset();
        stage_v(88);
        bind_cpu_cells(1, 32.0, 32.0);
        let handle = volume_construct(88, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 2.0, 0.0, 0.0), 1);
        let empty = volume_cursor_point(0.5, 1.5, 4.0, FRAME_OF_REFERENCE, &[]);
        assert_eq!(empty.len(), CURSOR_HEADER_BYTES);
        let one = volume_cursor_point(0.5, 1.5, 4.0, FRAME_OF_REFERENCE, &[0]);
        assert_eq!(one.len(), CURSOR_HEADER_BYTES + CURSOR_TARGET_BYTES);
        let two = volume_cursor_point(0.5, 1.5, 4.0, FRAME_OF_REFERENCE, &[0, 0]);
        assert_eq!(two.len(), CURSOR_HEADER_BYTES + 2 * CURSOR_TARGET_BYTES);
        let unknown = volume_cursor_cell(0, 0, 0, 0, &[]);
        assert_eq!(unknown.len(), 32, "the fixed refusal record");
        assert_eq!(
            le_u32(&unknown, 8),
            VolumeRefusal::UnknownResidency.code(),
            "handle 0 names no residency"
        );
        let no_cell = volume_cursor_cell(handle, 5, 0, 0, &[]);
        assert_eq!(no_cell.len(), 32, "the fixed refusal record");
        assert_eq!(le_u32(&no_cell, 8), VolumeRefusal::NoCell.code());
        // A pixel off the held plane refuses the call, the probe's own
        // NoSample answer.
        let off_plane = volume_cursor_cell(handle, 0, 4, 0, &[]);
        assert_eq!(le_u32(&off_plane, 8), VolumeRefusal::NoSample.code());
    }

    #[test]
    fn the_probe_replies_the_modality_value_and_the_patient_point() {
        // AC8. The probe applies the series' ModalityTransform once, slope
        // 2 and intercept -1024, so stored 112 reads -800 and stored 212
        // reads -600, and answers the patient point of plane pixel (c, r)
        // from the plane equation, PS3.3 C.7.6.2.1-1 and PS3.3 C.11.1.
        // The three planes meet at voxel (2, 1, 1): the axial plane at
        // k = 1 pixel (2, 1), the sagittal plane at i = 2 pixel (1, 1) and
        // the coronal plane at j = 1 pixel (2, 1) all read (3.2, 0.8,
        // 10.0) and -800. A probe that replied the stored number would
        // answer 112 and 212.
        reset();
        stage_ac1(13, "2", "-1024");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(13, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        let record = volume_probe(handle, 0, 2, 1);
        let (id, value, patient) = decoded_probe(&record);
        assert_eq!(id, u64::from(handle));
        assert!((value + 800.0).abs() < 1e-3, "stored 112 reads -800");
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 10.0).abs() < 1e-9);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let record = volume_probe(handle, 0, 1, 0);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value + 600.0).abs() < 1e-3, "stored 212 reads -600");
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 20.0).abs() < 1e-9);
        let record = volume_probe(handle, 0, 1, 1);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value + 800.0).abs() < 1e-3);
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 10.0).abs() < 1e-9);
        assert_eq!(volume_plane(handle, 0, 3, 1.0, 0.0, 0.0), 1);
        let record = volume_probe(handle, 0, 2, 1);
        let (_, value, patient) = decoded_probe(&record);
        assert!((value + 800.0).abs() < 1e-3);
        assert!((patient[0] - 3.2).abs() < 1e-9);
        assert!((patient[1] - 0.8).abs() < 1e-9);
        assert!((patient[2] - 10.0).abs() < 1e-9);
        // A pixel outside the grid refuses the probe. The record carries
        // the refusal instead of being empty, the lead ruling after slice
        // C2b review pass 1: the handle the request named as a u64 at
        // 0..8, the refusal's code as a u32 at 8..12 and its name
        // NUL-padded to 20 bytes at 12..32, so the page can tell an
        // absent sample, where it shows no value, from a stale residency,
        // where it discards the reply. The 36-byte value record and this
        // 32-byte refusal record are told apart by length.
        let refused = volume_probe(handle, 0, 99, 99);
        assert_eq!(refused.len(), 32, "the fixed refusal record's length");
        assert_eq!(bytes_to_u64(&refused, 0), u64::from(handle));
        assert_eq!(le_u32(&refused, 8), 36, "NoSample");
        let name = b"no-sample";
        for (at, byte) in name.iter().enumerate() {
            assert_eq!(refused.get(12 + at), Some(byte), "the refusal's name");
        }
        assert_eq!(
            refused.get(12 + name.len()),
            Some(&0),
            "the name is NUL-padded"
        );
        // A stale residency answers wrong-residency and carries the
        // handle the request named, not the cell's own: the second
        // series' construct binds cell 0 to no residency of its own, so
        // probing cell 0 with its handle is stale.
        stage_ac1(16, "1", "0");
        let stale = volume_construct(16, 1);
        assert_ne!(stale, 0);
        assert_ne!(stale, handle, "the second series is its own residency");
        let record = volume_probe(stale, 0, 2, 1);
        assert_eq!(record.len(), 32, "the stale reply is a refusal record too");
        assert_eq!(bytes_to_u64(&record, 0), u64::from(stale));
        assert_eq!(le_u32(&record, 8), 31, "WrongResidency");
        let stale_name = b"wrong-residency";
        for (at, byte) in stale_name.iter().enumerate() {
            assert_eq!(record.get(12 + at), Some(byte), "the refusal's name");
        }
        assert_eq!(record.get(12 + stale_name.len()), Some(&0));
        // A handle of 0 names no residency, the longest name the probe can
        // answer, 17 bytes, inside the 20-byte field, and the residency id
        // stays 0 because no residency exists to name.
        let unknown = volume_probe(0, 0, 0, 0);
        assert_eq!(unknown.len(), 32);
        assert_eq!(bytes_to_u64(&unknown, 0), 0);
        assert_eq!(le_u32(&unknown, 8), 30, "UnknownResidency");
        let unknown_name = b"unknown-residency";
        for (at, byte) in unknown_name.iter().enumerate() {
            assert_eq!(unknown.get(12 + at), Some(byte), "the refusal's name");
        }
        assert_eq!(unknown.get(12 + unknown_name.len()), Some(&0));
        // The value record beside them stays 36 bytes and answers the
        // modality value, so the two shapes cannot be confused.
        let value_record = volume_probe(handle, 0, 2, 1);
        assert_eq!(value_record.len(), 36);
        assert_eq!(bytes_to_u64(&value_record, 0), u64::from(handle));
    }

    #[test]
    fn tier_c_window_bytes_follow_the_chain_and_the_function() {
        // AC7's tier C rows. The 0-degree oblique over the AC1 volume is
        // built by the constructor at the smallest spacing 0.8, its
        // display row the axial view right and its display column the
        // axial view up negated, PS3.3 C.7.6.2.1-1. The half extent along
        // the row is |1.6 * 3 - 1.6 * 1.5| = 2.4000000000000004 in the
        // fixture's own floating point, the extent 4.800000000000001, so
        // the sample count is the ceiling of 4.800000000000001 / 0.8 + 1 =
        // 7.000000000000002 rounded up to an odd count, 9 columns, and
        // along the column |0.8 * 2 - 0.8 * 1| = 0.8 gives 1.6 / 0.8 + 1 =
        // 3 rows exactly. Column 0 sits at patient x about -0.8 and
        // column 8 at about 5.6, both outside the 0..4.8 volume, so their
        // samples read absent; column 2 sits at about 0.8 and samples
        // index i about 0.5, the fractional trilinear read
        // (100 + 101) / 2 = 100.5 stored. With the fixture chain, slope 2
        // and intercept -1024, the modality value is -823, and the
        // hand-computed window bytes are 170 under LINEAR, 85 under
        // invert and 128 under LINEAR_EXACT, PS3.3 C.11.2.1.2.1 and
        // C.11.2.1.3.2. A window message changes the bytes without a
        // re-reslice: the held samples' bits are identical before and
        // after.
        reset();
        stage_ac1(14, "2", "-1024");
        bind_cpu_cells(1, 9.0, 3.0);
        let handle = volume_construct(14, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 4, 0.0, 0.0, 0.0), 1);
        // The fixture window, set before the byte rows so the frame is the
        // hand-computed one.
        assert_eq!(volume_window(handle, 0, -823.0, 4.0, 0, 0), 1);
        let facts = require(cell_facts(0), "the oblique facts");
        assert_eq!((facts.width, facts.height), (9, 3));
        assert!(facts.absent >= 6, "columns 0 and 8 are outside the volume");
        let before = cell_sample_bits(0);
        assert_eq!(before.len(), 27);
        // The centre pixel (4, 1) is the volume centre and reads stored
        // 100 * 1 + 10 * 1 + 1.5 = 111.5, the modality value
        // 111.5 * 2 - 1024 = -801 through the fixture chain, PS3.3 C.11.1.
        let record = volume_probe(handle, 0, 4, 1);
        let (_, value, patient) = decoded_probe(&record);
        assert!(
            (value + 801.0).abs() < 1e-3,
            "the centre pixel, got {value}"
        );
        assert!((patient[0] - 2.4).abs() < 1e-6);
        assert!((patient[1] - 0.8).abs() < 1e-6);
        assert!((patient[2] - 10.0).abs() < 1e-6);
        // The 1x1 pins, each the hand computation itself through
        // present_cpu_plane at a one-texel box.
        let one = fractional_sample();
        let linear = fixture_chain(-823.0, 4.0, false, VoiFunction::Linear);
        let mut raster = match CpuRaster::open(1.0, 1.0, 1.0) {
            Ok(raster) => raster,
            Err(_) => unreachable!("the one-texel box is finite"),
        };
        raster.invalidate();
        let mut pinned = vec![9_u8; 4];
        let quality = RasterQuality::Settled {
            generation: raster.generation(),
        };
        let drawn = present_cpu_plane(
            &mut raster,
            &View::new(),
            &linear,
            &one,
            Background::Mask,
            quality,
            &mut pinned,
        );
        assert!(matches!(drawn, Ok(result) if result.wrote));
        assert_eq!(
            pinned.first().copied(),
            Some(170_u8),
            "PS3.3 C.11.2.1.2.1: y 170.0 at the modality value -823"
        );
        let inverted = fixture_chain(-823.0, 4.0, true, VoiFunction::Linear);
        let mut raster = match CpuRaster::open(1.0, 1.0, 1.0) {
            Ok(raster) => raster,
            Err(_) => unreachable!("the one-texel box is finite"),
        };
        raster.invalidate();
        let mut inverted_pin = vec![9_u8; 4];
        let quality = RasterQuality::Settled {
            generation: raster.generation(),
        };
        let drawn = present_cpu_plane(
            &mut raster,
            &View::new(),
            &inverted,
            &one,
            Background::Mask,
            quality,
            &mut inverted_pin,
        );
        assert!(matches!(drawn, Ok(result) if result.wrote));
        assert_eq!(
            inverted_pin.first().copied(),
            Some(85_u8),
            "the inverted window reflects 170 to 85"
        );
        let exact = fixture_chain(-823.0, 4.0, false, VoiFunction::LinearExact);
        let mut raster = match CpuRaster::open(1.0, 1.0, 1.0) {
            Ok(raster) => raster,
            Err(_) => unreachable!("the one-texel box is finite"),
        };
        raster.invalidate();
        let mut exact_pin = vec![9_u8; 4];
        let quality = RasterQuality::Settled {
            generation: raster.generation(),
        };
        let drawn = present_cpu_plane(
            &mut raster,
            &View::new(),
            &exact,
            &one,
            Background::Mask,
            quality,
            &mut exact_pin,
        );
        assert!(matches!(drawn, Ok(result) if result.wrote));
        assert_eq!(
            exact_pin.first().copied(),
            Some(128_u8),
            "PS3.3 C.11.2.1.3.2: y 127.5 and the byte 128"
        );
        // The worker's own frame at the same box equals the direct
        // reference built from the same hand-computed chain, and it
        // carries the pinned byte.
        let reference = direct_frame(
            9.0,
            3.0,
            0.8,
            0.8,
            &linear,
            &cell_held_image(0),
            Background::Mask,
        );
        let drawn = cell_bytes(0);
        assert_eq!(drawn.len(), reference.len());
        assert_eq!(
            drawn, reference,
            "the worker handed the chain to the raster"
        );
        assert!(
            drawn.contains(&170),
            "the pinned LINEAR byte is in the frame"
        );
        // The window message: invert, no re-reslice, byte 85.
        assert_eq!(volume_window(handle, 0, -823.0, 4.0, 1, 0), 1);
        assert_eq!(cell_sample_bits(0), before, "no re-reslice happened");
        let reference = direct_frame(
            9.0,
            3.0,
            0.8,
            0.8,
            &inverted,
            &cell_held_image(0),
            Background::Mask,
        );
        let drawn = cell_bytes(0);
        assert_eq!(drawn, reference, "the inverted chain reached the raster");
        assert!(
            drawn.contains(&85),
            "the pinned inverted byte is in the frame"
        );
        // LINEAR_EXACT, byte 128.
        assert_eq!(volume_window(handle, 0, -823.0, 4.0, 0, 1), 1);
        assert_eq!(cell_sample_bits(0), before, "still no re-reslice");
        let reference = direct_frame(
            9.0,
            3.0,
            0.8,
            0.8,
            &exact,
            &cell_held_image(0),
            Background::Mask,
        );
        let drawn = cell_bytes(0);
        assert_eq!(
            drawn, reference,
            "the LINEAR_EXACT chain reached the raster"
        );
        assert!(
            drawn.contains(&128),
            "the pinned LINEAR_EXACT byte is in the frame"
        );
    }

    #[test]
    fn an_oblique_draws_byte_zero_at_its_out_of_volume_corners() {
        // AC7's background rows on tier C. The 30-degree oblique's grid
        // corners are outside the volume. Under the window centre -900 and
        // width 400 the centre pixel's modality value -801 sits at
        // y = ((-801 + 900.5)/399 + 0.5) * 255 = 191.09 and the byte 191,
        // reflected to 64 under invert, while the background rule draws
        // every absent texel display byte 0 under both windows, applied
        // after the LUT. The worker chose Background::Mask for the
        // oblique: a Refuse present would have refused the whole plane.
        reset();
        stage_ac1(15, "2", "-1024");
        bind_cpu_cells(1, 19.0, 17.0);
        let handle = volume_construct(15, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 0, 4, 0.0, 30.0, 30.0), 1);
        assert_eq!(volume_window(handle, 0, -900.0, 400.0, 0, 0), 1);
        let drawn = cell_bytes(0);
        assert!(
            drawn.chunks(4).any(|pixel| pixel == [0, 0, 0, 255]),
            "the background byte 0 reached the frame"
        );
        assert!(
            drawn.chunks(4).any(|pixel| pixel != [0, 0, 0, 255]),
            "the present samples are not the background"
        );
        let reference = direct_frame(
            19.0,
            17.0,
            0.8,
            0.8,
            &fixture_chain(-900.0, 400.0, false, VoiFunction::Linear),
            &cell_held_image(0),
            Background::Mask,
        );
        assert_eq!(drawn, reference);
        // Under invert the corners stay byte 0 and the present samples
        // reflect: the centre pixel's byte 64, not 0.
        assert_eq!(volume_window(handle, 0, -900.0, 400.0, 1, 0), 1);
        let drawn = cell_bytes(0);
        assert!(
            drawn.chunks(4).any(|pixel| pixel == [0, 0, 0, 255]),
            "the background byte 0 survives invert"
        );
        assert!(
            drawn.contains(&64),
            "the reflected present byte 64 is in the frame"
        );
        let reference = direct_frame(
            19.0,
            17.0,
            0.8,
            0.8,
            &fixture_chain(-900.0, 400.0, true, VoiFunction::Linear),
            &cell_held_image(0),
            Background::Mask,
        );
        assert_eq!(drawn, reference);
    }

    #[test]
    fn the_plane_request_default_window_is_sorted_slice_zero_s_file_window() {
        // AC4's worker twin and AC7's initial-window row. The slices
        // arrive in order 2, 1, 0 and carry different window pairs: slice
        // 0's file window is centre 11, width 4, LINEAR, slice 2's is
        // centre 211, width 4. With the identity transform, stored 11
        // under centre 11 width 4 LINEAR sits at y = ((11 - 10.5)/3 +
        // 0.5) * 255 = 170, and under centre 211 every slice-0 value
        // falls below the window and reads byte 0. The plane request's
        // default window is sorted slice 0's file window, which rejects
        // reading the first slice in arrival order.
        reset();
        stage_slice(
            16,
            0,
            &SliceSpec {
                instance: 0,
                ipp: [0.0, 0.0, 20.0],
                rows: 3,
                columns: 4,
                pixel: ac1_pixels(2),
                window: Some(("211", "4")),
                ..SliceSpec::default()
            },
        );
        stage_slice(
            16,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                rows: 3,
                columns: 4,
                pixel: ac1_pixels(1),
                window: Some(("111", "4")),
                ..SliceSpec::default()
            },
        );
        stage_slice(
            16,
            2,
            &SliceSpec {
                instance: 2,
                ipp: [0.0, 0.0, 0.0],
                rows: 3,
                columns: 4,
                pixel: ac1_pixels(0),
                window: Some(("11", "4")),
                voi_function: Some("LINEAR"),
                ..SliceSpec::default()
            },
        );
        bind_cpu_cells(1, 4.0, 3.0);
        let handle = volume_construct(16, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 0.0, 0.0, 0.0), 1);
        let drawn = cell_bytes(0);
        // The identity transform: the reference chain is stage 1 identity
        // and stage 2 the file window of sorted slice 0.
        let identity = Presentation::new(
            match LutChain::new(
                match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
                    Ok(value) => value,
                    Err(_) => unreachable!("identity rescale"),
                },
                match VoiTransform::new(None, &[11.0], &[4.0], 0, VoiFunction::Linear, 0.0, 255.0) {
                    Ok(value) => value,
                    Err(_) => unreachable!("the file window is in domain"),
                },
                PhotometricInterpretation::Monochrome2,
                PresentationLutEvidence::Absent,
            ) {
                Ok(value) => value,
                Err(_) => unreachable!("the monochrome chain is in domain"),
            },
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let image = cell_held_image(0);
        let reference = direct_frame(4.0, 3.0, 1.6, 0.8, &identity, &image, Background::Refuse);
        assert_eq!(drawn, reference, "the default window is slice 0's");
        assert!(drawn.contains(&170), "stored 11 sits at byte 170");
        // The wrong window, slice 2's, draws nothing above byte 0.
        let wrong = Presentation::new(
            match LutChain::new(
                match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
                    Ok(value) => value,
                    Err(_) => unreachable!("identity rescale"),
                },
                match VoiTransform::new(None, &[211.0], &[4.0], 0, VoiFunction::Linear, 0.0, 255.0)
                {
                    Ok(value) => value,
                    Err(_) => unreachable!("the file window is in domain"),
                },
                PhotometricInterpretation::Monochrome2,
                PresentationLutEvidence::Absent,
            ) {
                Ok(value) => value,
                Err(_) => unreachable!("the monochrome chain is in domain"),
            },
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let wrong_frame = direct_frame(4.0, 3.0, 1.6, 0.8, &wrong, &image, Background::Refuse);
        assert_ne!(drawn, wrong_frame, "slice 2's window is not the default");
    }

    #[test]
    fn the_plane_request_default_window_is_the_automatic_window_without_a_file_window() {
        // AC7's initial-window row, the automatic branch: no slice carries
        // a window pair, so the plane's initial window is the automatic
        // window under LINEAR_EXACT, PS3.3 C.11.2.1.3.2, the window the
        // stack route computes through the same pool over the series'
        // stored samples. The expected window here is that pool over the
        // fixture's hand-known stored slices, identity rescale, PS3.3
        // C.11.1. The slices arrive in reverse order, and the pool still
        // pools the sorted slices' values.
        reset();
        for (instance, k) in [(0_u32, 2_u32), (1, 1), (2, 0)] {
            stage_slice(
                24,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(k) * 10.0],
                    rows: 3,
                    columns: 4,
                    pixel: ac1_pixels(k),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 4.0, 3.0);
        let handle = volume_construct(24, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 0.0, 0.0, 0.0), 1);
        // The expected window: the stack route's own pool over the three
        // sorted slices' stored values.
        let modality = match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
            Ok(value) => value,
            Err(_) => unreachable!("the identity rescale is in domain"),
        };
        let mut pool = match AutoWindowPool::new(3) {
            Ok(pool) => pool,
            Err(_) => unreachable!("three frames are inside the pool's bound"),
        };
        for k in 0..3_u32 {
            let stored: Vec<ocelli_core::Stored> = ac1_pixels(k)
                .iter()
                .map(|value| Stored(f32::from(*value)))
                .collect();
            match pool.add_frame(&stored, &modality, None) {
                Ok(()) => {}
                Err(_) => unreachable!("the fixture slices pool cleanly"),
            }
        }
        let auto = match pool.finish() {
            Ok(auto) => auto,
            Err(_) => unreachable!("the fixture pool finishes"),
        };
        let presentation = Presentation::new(
            match LutChain::new(
                modality,
                match auto.transform(0.0, 255.0) {
                    Ok(value) => value,
                    Err(_) => unreachable!("the automatic window is in domain"),
                },
                PhotometricInterpretation::Monochrome2,
                PresentationLutEvidence::Absent,
            ) {
                Ok(value) => value,
                Err(_) => unreachable!("the monochrome chain is in domain"),
            },
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let reference = direct_frame(
            4.0,
            3.0,
            1.6,
            0.8,
            &presentation,
            &cell_held_image(0),
            Background::Refuse,
        );
        let drawn = cell_bytes(0);
        assert_eq!(drawn, reference, "the initial window is the automatic one");
        assert!(
            drawn.iter().any(|byte| *byte != 0 && *byte != 255),
            "the automatic window draws a gradient, not a saturated frame"
        );
    }

    #[test]
    fn the_volume_automatic_window_reads_the_padding_range() {
        // D1, the lead ruling after slice C2b review pass 1: the volume
        // route's automatic window reads Pixel Padding Value and Pixel
        // Padding Range Limit, PS3.3 C.7.5.1.1.2, through the remote
        // route's padding reader shared with this module, so a padded
        // series windows identically in MPR and in its stack view. The
        // fixture: three axial slices of 4 by 9, 16-bit stored, identity
        // rescale, no file window. Each slice carries two padding samples
        // of stored 4095 and the slices carry the counted stored values
        // 1024 to 1121 with two extra 2048 samples, 100 counted values in
        // all. The nearest-rank ranks are 100.div_ceil(100) = 1 and
        // (99 * 100).div_ceil(100) = 99, so the percentiles are 1024 and
        // 2048, PS3.3 C.11.2.1.3.2. The margin moves each 16 f32 units
        // toward the other, one next_up or next_down at a time:
        // 1024 + 16 * 2^-13 = 1024.001953125 and
        // 2048 - 16 * 2^-13 = 2047.998046875, because the spacing below
        // the power of two 2048 is the binade [1024, 2048)'s own 2^-13.
        // The first width is the moved pair's difference, 1023.99609375,
        // and the centre is low_moved + width / 2 = 1536.0, every value
        // f32-exact, so the LINEAR_EXACT transform draws the moved pair
        // exactly on the output minimum and maximum and the search
        // accepts the first width. A window computed over the padding
        // would count 108 values, whose ranks land on 1025 and 4095, so a
        // route that ignored the padding cannot answer these values. The
        // series has three slices, all sampled, so the projected-IPP
        // order the volume route samples in and the page's image order
        // the stack route samples in pick the same slices.
        reset();
        let counted: [Vec<u16>; 3] = [
            (1024..=1057).collect::<Vec<_>>(),
            (1058..=1091).collect::<Vec<_>>(),
            (1092..=1121).chain([2048_u16, 2048]).collect::<Vec<_>>(),
        ];
        // Each slice is 36 samples: the counted values above plus padding
        // samples, four on the third slice, so the grid stays square with
        // Rows and Columns while the counted total stays 100.
        let padding: [Vec<u16>; 3] = [
            vec![4095_u16, 4095],
            vec![4095_u16, 4095],
            vec![4095_u16, 4095, 4095, 4095],
        ];
        for (instance, (values, padding)) in counted.iter().zip(padding.iter()).enumerate() {
            let mut pixel = Vec::new();
            for value in values.iter().chain(padding.iter()) {
                pixel.extend_from_slice(&value.to_le_bytes());
            }
            let instance = u32::try_from(instance).unwrap_or(u32::MAX);
            stage_slice(
                27,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    rows: 4,
                    columns: 9,
                    pixel,
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    pixel_vr: "OW",
                    padding_value: Some(4095),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 9.0, 4.0);
        let handle = volume_construct(27, 0);
        assert_ne!(handle, 0);
        // The hand-computed window, PS3.3 C.11.2.1.3.2 over the
        // non-padding values.
        let window = require(
            residency_window(u64::from(handle)),
            "the residency's initial window",
        );
        assert_eq!(
            window,
            (1536.0_f32, 1023.9961_f32, VoiFunction::LinearExact),
            "the automatic window leaves the padding out"
        );
        // The window the plane drew with: the axial plane's bytes are the
        // direct reference through the same hand-computed window, so the
        // pair above is not a record nobody reads.
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        let modality = match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
            Ok(value) => value,
            Err(_) => unreachable!("the identity rescale is in domain"),
        };
        let voi = match VoiTransform::new(
            None,
            &[1536.0_f32],
            &[1023.9961_f32],
            0,
            VoiFunction::LinearExact,
            0.0,
            255.0,
        ) {
            Ok(value) => value,
            Err(_) => unreachable!("the hand window is in domain"),
        };
        let chain = match LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        ) {
            Ok(value) => value,
            Err(_) => unreachable!("the monochrome chain is in domain"),
        };
        let presentation = Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let reference = direct_frame(
            9.0,
            4.0,
            1.6,
            0.8,
            &presentation,
            &cell_held_image(0),
            Background::Refuse,
        );
        assert_eq!(
            cell_bytes(0),
            reference,
            "the plane drew the padded series at the padding-aware window"
        );
    }

    #[test]
    fn the_volume_automatic_window_reads_the_padding_range_limit() {
        // S2, the lead ruling after slice C2b review pass 2: the volume
        // call site's two watched-by-nothing arguments get a fixture that
        // goes red when either moves. The counted values are the padding
        // fixture's own, whose hand window the pass 2 review recomputed:
        // 100 counted values, ranks 1 and 99 over 100, percentiles 1024
        // and 2048, margin pair 1024.001953125 and 2047.998046875, width
        // 1023.99609375, centre 1536.0, PS3.3 C.11.2.1.3.2. The padding
        // differs: Pixel Padding Value 63000 with Pixel Padding Range
        // Limit 63536, PS3.3 C.7.5.1.1.2, and the padding samples hold
        // 63200, inside the declared range and outside the value-only
        // range. So a reader that drops the limit counts the padding, and
        // a reader that flips the signed flag at the call site reinterprets
        // the US pair as i16, -2536 and -2000, a range the 63200 samples
        // are outside, and counts them too. Either way the 99th percentile
        // lands on a padding sample and the window is not these values.
        // The signed flag is the call site's own argument,
        // Pixel Representation, PS3.3 C.7.6.3.1.1: the fixture declares
        // unsigned and plants US elements, VR US, PS3.6 6.2.
        reset();
        let counted: [Vec<u16>; 3] = [
            (1024..=1057).collect::<Vec<_>>(),
            (1058..=1091).collect::<Vec<_>>(),
            (1092..=1121).chain([2048_u16, 2048]).collect::<Vec<_>>(),
        ];
        // Each slice is 36 samples: the counted values above plus padding
        // samples, four on the third slice, so the grid stays square with
        // Rows and Columns while the counted total stays 100.
        let padding: [Vec<u16>; 3] = [
            vec![63200_u16, 63200],
            vec![63200_u16, 63200],
            vec![63200_u16, 63200, 63200, 63200],
        ];
        for (instance, (values, padding)) in counted.iter().zip(padding.iter()).enumerate() {
            let mut pixel = Vec::new();
            for value in values.iter().chain(padding.iter()) {
                pixel.extend_from_slice(&value.to_le_bytes());
            }
            let instance = u32::try_from(instance).unwrap_or(u32::MAX);
            stage_slice(
                28,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    rows: 4,
                    columns: 9,
                    pixel,
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    pixel_vr: "OW",
                    padding_value: Some(63000),
                    padding_limit: Some(63536),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 9.0, 4.0);
        let handle = volume_construct(28, 0);
        assert_ne!(handle, 0);
        // The hand-computed window, PS3.3 C.11.2.1.3.2 over the
        // non-padding values, the same values the pass 2 review recomputed
        // for the padding fixture's counted set.
        let window = require(
            residency_window(u64::from(handle)),
            "the residency's initial window",
        );
        assert_eq!(
            window,
            (1536.0_f32, 1023.9961_f32, VoiFunction::LinearExact),
            "the automatic window leaves the declared padding range out"
        );
    }

    /// The S3 fixture's slice values: spatial slice `s` holds `s + 1`
    /// everywhere, except the slice named by `peak`, which holds 255, and
    /// the slice named by `second`, which holds 254, the two 8-bit
    /// extremes. The automatic window's percentiles read the pooled set's
    /// minimum and maximum, so a set change moves a window only through an
    /// extreme, which is what makes the two orders' windows
    /// distinguishable and what pins both ends: the peak and the second
    /// value sit on opposite sides of the two orders' difference, so
    /// dropping either one from either route's set moves that route's
    /// window.
    fn stack_slice_value(s: u32, peak: u32, second: u32) -> u8 {
        if s == peak {
            255
        } else if s == second {
            254
        } else {
            u8::try_from(s + 1).unwrap_or_else(|_| unreachable!("17 slices stay inside u8"))
        }
    }

    /// Stage the S3 fixture: `stack_of` names each spatial slice's position
    /// in the page's stack order, S3's staging argument. The slices are 2
    /// by 2, 8-bit, identity rescale, no file window, IPP of slice s
    /// `(0, 0, 10s)`, PS3.3 C.7.6.2.1-1 geometry, one sample value per
    /// slice, so the pooled set's minimum and maximum name the sample set's
    /// extreme slices.
    fn stage_stack_series(series: u32, peak: u32, second: u32, stack_of: &[u32]) {
        for (s, stack) in stack_of.iter().enumerate() {
            let s = u32::try_from(s).unwrap_or_else(|_| unreachable!("17 slices fit u32"));
            let value = stack_slice_value(s, peak, second);
            stage(
                series,
                s,
                *stack,
                &slice_file(&SliceSpec {
                    instance: s,
                    ipp: [0.0, 0.0, f64::from(s) * 10.0],
                    rows: 2,
                    columns: 2,
                    pixel: vec![value; 4],
                    ..SliceSpec::default()
                }),
                0,
                "",
            );
        }
    }

    /// The stack route's own automatic window, the shape
    /// `examples/folder-viewer/src/series_window.rs` runs and nothing
    /// reimplemented: `series_sample` names the positions, PS3.3
    /// C.11.2.1.3.2, `AutoWindowPool` folds each named slice's frame
    /// through its own modality stage, PS3.3 C.11.1, and the pool finishes
    /// once. `stack_of[s]` is spatial slice `s`'s stack position and
    /// `values[s]` its frame, so the same fixture serves both routes: the
    /// stack route pools the frames the staged positions name and the
    /// spatial route is the same call over the identity stack order.
    fn pooled_window(stack_of: &[u32], values: &[Vec<u8>]) -> (f32, f32, VoiFunction) {
        let sampled = series_sample(values.len()).unwrap_or_default();
        let modality = match ModalityTransform::new(None, Some(1.0), Some(0.0)) {
            Ok(value) => value,
            Err(_) => unreachable!("the identity rescale is in domain"),
        };
        let mut pool = match AutoWindowPool::new(sampled.len()) {
            Ok(pool) => pool,
            Err(_) => unreachable!("the fixture's sampled count is inside the pool's bound"),
        };
        for (s, stack) in stack_of.iter().enumerate() {
            let position = usize::try_from(*stack).unwrap_or(usize::MAX);
            if !sampled.contains(&position) {
                continue;
            }
            let frame = values
                .get(s)
                .unwrap_or_else(|| unreachable!("the fixture stages one frame per spatial slice"));
            let stored: Vec<ocelli_core::Stored> = frame
                .iter()
                .map(|value| ocelli_core::Stored(f32::from(*value)))
                .collect();
            match pool.add_frame(&stored, &modality, None) {
                Ok(()) => {}
                Err(_) => unreachable!("the fixture frames pool cleanly"),
            }
        }
        match pool.finish() {
            Ok(auto) => (auto.center, auto.width, VoiFunction::LinearExact),
            Err(_) => unreachable!("the fixture pool finishes"),
        }
    }

    #[test]
    fn the_volume_route_samples_the_stack_order_when_it_reverses_the_spatial_order() {
        // S3, the lead ruling after slice C2b review pass 2, N1 of pass 3:
        // for a series of more than 16 slices whose stack order reverses
        // its spatial order, the volume route's automatic window samples
        // the slices the stack route's own selection rule names over the
        // staged stack positions, not the positions the spatial order
        // along the slice normal gives. series_sample(17) is, by its
        // documented rule i_k = k * (M - 1) / (K - 1) with M = 17 and
        // K = 16, the positions 0 to 14 and 16, so position 15 is left
        // out. The fixture's stack order reverses the spatial order,
        // stack(s) = 16 - s, so the left-out position is spatial slice 1,
        // the fixture's peak. The spatial order's own selection would
        // leave out spatial slice 15, which holds the fixture's second
        // extreme, so the two routes' pooled maxima differ through both
        // ends: the stack route pools 254 and not 255, the spatial route
        // pools 255 and not 254.
        reset();
        const SLICES: usize = 17;
        let stack_of: Vec<u32> = (0..SLICES)
            .map(|s| u32::try_from(SLICES - 1 - s).unwrap_or_else(|_| unreachable!("u32")))
            .collect();
        stage_stack_series(31, 1, 15, &stack_of);
        bind_cpu_cells(1, 2.0, 2.0);
        let handle = volume_construct(31, 0);
        assert_ne!(handle, 0);
        // The stack route's sample set, hand-derived from series_sample's
        // documented rule and asserted so the rule's own output is pinned.
        let sampled = series_sample(SLICES).unwrap_or_default();
        assert_eq!(
            sampled,
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16],
            "series_sample(17) leaves out stack position 15"
        );
        // The residency's sample set is stack positions, the same
        // `series_sample` call the stack route makes, so this equality
        // only pins that the residency records it. The evidence that the
        // positions name the same slices is the two windows below, whose
        // extremes sit at slices only the stack order pools.
        assert_eq!(
            residency_sampled(u64::from(handle)),
            sampled,
            "the volume route's own sample set is the stack route's"
        );
        // The two routes' windows, both through the stack route's own
        // window function: the stack route pools the frames the staged
        // stack positions name, the spatial route the same call over the
        // identity stack order.
        let frames: Vec<Vec<u8>> = (0..SLICES)
            .map(|s| {
                let s = u32::try_from(s).unwrap_or_else(|_| unreachable!("u32"));
                vec![stack_slice_value(s, 1, 15); 4]
            })
            .collect();
        let expected = pooled_window(&stack_of, &frames);
        let spatial_stack_of: Vec<u32> = (0..SLICES)
            .map(|s| u32::try_from(s).unwrap_or_else(|_| unreachable!("u32")))
            .collect();
        let spatial = pooled_window(&spatial_stack_of, &frames);
        assert_ne!(
            expected, spatial,
            "the two orders pool different extremes, or the fixture proves nothing"
        );
        let window = require(
            residency_window(u64::from(handle)),
            "the residency's initial window",
        );
        assert_eq!(
            window, expected,
            "the volume route sampled the stack order's slices"
        );
        assert_ne!(
            window, spatial,
            "the volume route did not sample the spatial order's slices"
        );
    }

    #[test]
    fn the_volume_route_samples_a_non_monotonic_stack_order() {
        // S3's second series: the stack order is a non-monotonic
        // permutation of the spatial order, stack(s) = (7s + 3) mod 17,
        // a bijection because 7 and 17 share no factor. The left-out stack
        // position 15 names spatial slice 9, the fixture's peak, so the
        // stack route's pooled maximum is slice 16's value of 17 with the
        // second extreme's 254, while the spatial order's own selection
        // leaves out spatial slice 15, the second extreme, and pools the
        // peak's 255.
        reset();
        const SLICES: usize = 17;
        let stack_of: Vec<u32> = (0..SLICES)
            .map(|s| u32::try_from((7 * s + 3) % SLICES).unwrap_or_else(|_| unreachable!("u32")))
            .collect();
        stage_stack_series(32, 9, 15, &stack_of);
        bind_cpu_cells(1, 2.0, 2.0);
        let handle = volume_construct(32, 0);
        assert_ne!(handle, 0);
        // As in the reversed case, this equality only pins that the
        // residency records the stack-position sample, and the windows
        // below are the evidence.
        let sampled = series_sample(SLICES).unwrap_or_default();
        assert_eq!(
            residency_sampled(u64::from(handle)),
            sampled,
            "the volume route's own sample set is the stack route's"
        );
        let frames: Vec<Vec<u8>> = (0..SLICES)
            .map(|s| {
                let s = u32::try_from(s).unwrap_or_else(|_| unreachable!("u32"));
                vec![stack_slice_value(s, 9, 15); 4]
            })
            .collect();
        let expected = pooled_window(&stack_of, &frames);
        let spatial_stack_of: Vec<u32> = (0..SLICES)
            .map(|s| u32::try_from(s).unwrap_or_else(|_| unreachable!("u32")))
            .collect();
        let spatial = pooled_window(&spatial_stack_of, &frames);
        assert_ne!(
            expected, spatial,
            "the two orders pool different extremes, or the fixture proves nothing"
        );
        let window = require(
            residency_window(u64::from(handle)),
            "the residency's initial window",
        );
        assert_eq!(
            window, expected,
            "the volume route sampled the stack order's slices"
        );
        assert_ne!(
            window, spatial,
            "the volume route did not sample the spatial order's slices"
        );
    }

    /// The S3 refusal fixtures' staging: `slices` 2 by 2, 8-bit, identity
    /// rescale, no file window, IPP of slice s `(0, 0, 10s)`, PS3.3
    /// C.7.6.2.1-1 geometry, one value per slice, each staged at the stack
    /// position `stack_of` names.
    fn stage_position_series(series: u32, stack_of: &[u32]) {
        for (s, stack) in stack_of.iter().enumerate() {
            let s = u32::try_from(s).unwrap_or_else(|_| unreachable!("3 slices fit u32"));
            stage(
                series,
                s,
                *stack,
                &slice_file(&SliceSpec {
                    instance: s,
                    ipp: [0.0, 0.0, f64::from(s) * 10.0],
                    rows: 2,
                    columns: 2,
                    pixel: vec![
                        u8::try_from(s + 1)
                            .unwrap_or_else(|_| unreachable!("3 slices stay inside u8"));
                        4
                    ],
                    ..SliceSpec::default()
                }),
                0,
                "",
            );
        }
    }

    #[test]
    fn a_duplicate_stack_position_refuses_the_construct_by_name() {
        // S3, the lead ruling after slice C2b review pass 3: the staged
        // stack positions are the automatic window's sample set's
        // addresses, PS3.3 C.11.2.1.3.2. A duplicate pushes more frames
        // than the pool declared, the extra `add_frame` used to answer
        // `TooManyFrames` into a discarded `let _ =`, and the first frames
        // in spatial order won, a different pooled set with no refusal.
        // The construct refuses by name before any decode runs, keeps the
        // staged set for the retry, and lands one refused event carrying
        // the new code.
        reset();
        stage_position_series(33, &[0, 0, 2]);
        bind_cpu_cells(1, 2.0, 2.0);
        assert_eq!(
            volume_construct(33, 0),
            0,
            "a duplicated stack position refuses the construct"
        );
        let events = drained_events();
        assert_eq!(events.len(), 1, "one refused event, nothing else");
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refused kind");
        assert_eq!(event(&events, 0).1, 0, "the asking viewport");
        assert_eq!(
            refusal_code(&events, 0),
            VolumeRefusal::StackPositions.code(),
            "the refusal is StackPositions by name"
        );
        assert_eq!(residency_count(), 0, "no residency exists");
        assert_eq!(
            staged_count(33),
            Some(3),
            "the staged set stays for the retry"
        );
    }

    #[test]
    fn an_out_of_range_stack_position_refuses_the_construct_by_name() {
        // S3's second case: stack position 3 for a 3-slice series is out
        // of range, so the slice it names drops from the pooled set
        // silently, `sampled.contains` never matching it. The construct
        // refuses by name for the same reason the duplicate does.
        reset();
        stage_position_series(34, &[0, 1, 3]);
        bind_cpu_cells(1, 2.0, 2.0);
        assert_eq!(
            volume_construct(34, 0),
            0,
            "an out-of-range stack position refuses the construct"
        );
        let events = drained_events();
        assert_eq!(events.len(), 1, "one refused event, nothing else");
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refused kind");
        assert_eq!(
            refusal_code(&events, 0),
            VolumeRefusal::StackPositions.code(),
            "the refusal is StackPositions by name"
        );
        assert_eq!(residency_count(), 0, "no residency exists");
        assert_eq!(
            staged_count(34),
            Some(3),
            "the staged set stays for the retry"
        );
    }

    /// One 1 by 1 `Rgba8Unorm` target's bytes, the S4 GPU row's readback:
    /// copy into a map-read buffer, wait for the map, and read the first
    /// four bytes. Zero-initialised bytes are the render graph's black
    /// clear.
    fn read_target_bytes(context: &GpuContext, target: &wgpu::Texture) -> [u8; 4] {
        let device = context.device();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocelli volume plane-less cell readback"),
            size: 256,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ocelli volume plane-less cell readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        context.queue().submit(std::iter::once(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        let _ = receiver.recv();
        let Ok(data) = slice.get_mapped_range() else {
            return [0; 4];
        };
        let Some(row) = data
            .get(0..4)
            .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
        else {
            return [0; 4];
        };
        row
    }

    /// One real adapter and device, the render tests' own session shape.
    /// `None` on a machine that resolves tier C, which the GPU rows print
    /// and pass on, D-04.
    fn gpu_session() -> Option<(ResolvedAdapter, GpuContext)> {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let adapter = pollster::block_on(ocelli_render::resolve_adapter(
            ocelli_render::TierRequest::Auto,
            &mut clock,
        ))?;
        let context = pollster::block_on(adapter.open()).ok()?;
        Some((adapter, context))
    }

    /// One seam answer or the assertion's own refusal, the test module's
    /// `require` shape for a Result.
    fn require_row<T>(value: Result<T, String>, label: &str) -> T {
        match value {
            Ok(value) => value,
            Err(error) => unreachable!("{label}: {error}"),
        }
    }

    /// One 2 by 2 plane image, the plane `show_plane` draws through
    /// `show_ortho`, identity-modality stored samples.
    fn plane_image() -> OrthoImage {
        OrthoImage {
            width: 2,
            height: 2,
            column_mm: 1.0,
            row_mm: 1.0,
            samples: vec![
                PlaneSample::Present(100.0),
                PlaneSample::Present(200.0),
                PlaneSample::Present(300.0),
                PlaneSample::Present(400.0),
            ],
        }
    }

    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_registered_volume_row_reaches_the_draw_path_without_not_stored() {
        // D1, the lead ruling after slice C2b review pass 2: the canvas
        // table's row registers as a stored texture at the cell's extent,
        // because `show_ortho` uploads through the stored extent and
        // refuses `NotStored` for a viewport with none, which refused every
        // tier A and B volume plane draw before the ruling. The
        // registration here is the function the wasm32 attach path calls.
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        let uploaded = graph.show_ortho(
            &context,
            &adapter,
            id,
            &plane_image(),
            Background::Refuse,
            None,
        );
        assert!(uploaded.is_ok(), "the plane upload refused: {uploaded:?}");
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the registered row drew the volume plane"
        );
    }

    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_recovery_rebind_does_not_refuse_stored_needs_rebind() {
        // D1's recovery half: after `install_recovered` drops the stored
        // texture with the rest of the slot, the re-attach's graph half
        // goes through `rebind_stored`, because `rebind` refuses
        // `StoredNeedsRebind` for every viewport that owns a stored extent,
        // which is the first GPU cell that ever drew. `rebind_stored` then
        // leaves the caller to upload again, and `show_ortho` is that
        // upload, the plan's AC22 sentence.
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    None
                )
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        // The recovery install's graph half, the graph tests' own synthetic
        // rebuild: install_recovered drops every per-viewport object and
        // keeps the registry's stored extent.
        let recovered = ocelli_render::Recovered {
            caps: *context.caps(),
            graph: Some(ocelli_render::GraphResources {
                pipelines_restored: 1,
                cache_generation: 2,
            }),
        };
        graph.install_recovered(&context, &recovered);
        require_row(
            rebind_volume_row(&mut graph, &context, &adapter, id),
            "the recovery rebind refused",
        );
        // S4 after recovery: the rebound stored texture is zero-initialised
        // and holds no upload, so the row is not scheduled for the LUT pass
        // until the re-show uploads, and the cell never shows the neutral
        // window's white in between.
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Unavailable { viewport: id },
            "the rebound row was drawn before its upload"
        );
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    None
                )
                .is_ok(),
            "the re-show's upload after the stored rebind"
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the recovered row drew again"
        );
    }

    /// D2's lead ruling after slice D review pass 10, on the real upload
    /// path: `held_plane` is cleared wherever `stored_uploaded` is, so the
    /// accessor never names a plane the stored texture does not hold. The
    /// recovery recreates the stored texture zero-initialised twice, the
    /// install's drop and the rebind's recreation, and both leave the
    /// accessor silent until the next upload names a plane again.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_recovered_graph_names_no_plane_until_the_next_upload() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        let first = PlaneStamp::new(4, 16.0, 0.0, 0.0);
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    Some(first)
                )
                .is_ok()
        );
        assert_eq!(
            graph.held_plane(id),
            Some(first),
            "the upload's own identity stands before the recovery"
        );
        let recovered = ocelli_render::Recovered {
            caps: *context.caps(),
            graph: Some(ocelli_render::GraphResources {
                pipelines_restored: 1,
                cache_generation: 2,
            }),
        };
        graph.install_recovered(&context, &recovered);
        assert_eq!(
            graph.held_plane(id),
            None,
            "the recovery dropped the stored texture, so the accessor names \
             no plane, D2"
        );
        require_row(
            rebind_volume_row(&mut graph, &context, &adapter, id),
            "the recovery rebind refused",
        );
        assert_eq!(
            graph.held_plane(id),
            None,
            "the rebind recreated the stored texture zero-initialised, so \
             the accessor still names no plane, D2"
        );
        let second = PlaneStamp::new(4, 16.0, -30.0, 15.0);
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    Some(second)
                )
                .is_ok(),
            "the next upload after the recovery"
        );
        assert_eq!(
            graph.held_plane(id),
            Some(second),
            "the next upload's own identity stands, what a draw report reads"
        );
    }

    /// S1's ruling after slice D review pass 11, on the real upload path:
    /// the rebind clears the graph's held plane on a live graph too, with
    /// no recovery in between. `rebind_stored` has no precondition that the
    /// slot was dropped; it recreates the stored texture zero-initialised
    /// on a live graph as well, so the accessor must not keep naming the
    /// previous upload's plane against the zeroed texture, D2's pass 10
    /// ruling.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_live_rebind_after_an_upload_clears_the_held_plane() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        let first = PlaneStamp::new(4, 16.0, 0.0, 0.0);
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    Some(first)
                )
                .is_ok()
        );
        assert_eq!(
            graph.held_plane(id),
            Some(first),
            "the upload's own identity stands before the rebind"
        );
        require_row(
            rebind_volume_row(&mut graph, &context, &adapter, id),
            "the live rebind refused",
        );
        assert_eq!(
            graph.held_plane(id),
            None,
            "the rebind on a live graph recreated the stored texture \
             zero-initialised, so the accessor names no plane, S1"
        );
    }

    #[test]
    fn a_tier_c_resize_rebuilds_the_publication_at_the_new_extent() {
        // D3, the lead ruling after slice C2b review pass 2: the tier C
        // resize sets the canvas bitmap's width and height, which clears
        // the bitmap, and the worker's own resize re-presents the held
        // plane at the new device extent, so the presented bytes have the
        // new length. The publication's pixel array was sized once at
        // attach, so the blit compared the new length with the old array
        // and refused `Raster(Length)`, leaving the canvas cleared. The
        // decision the resize runs therefore rebuilds the publication at
        // the new extent, and keeps it when the extent did not move.
        assert_eq!(
            publication_rebuild_extent(Some([8, 6]), [12, 9]),
            Some([12, 9]),
            "a resize to a new extent rebuilds the publication"
        );
        assert_eq!(
            publication_rebuild_extent(None, [12, 9]),
            Some([12, 9]),
            "a missing publication rebuilds at the new extent"
        );
        assert_eq!(
            publication_rebuild_extent(Some([12, 9]), [12, 9]),
            None,
            "an idempotent resize rebuilds nothing"
        );
    }

    #[test]
    fn the_reattach_driver_configures_then_binds_then_rebinds_stored() {
        // N3, the lead ruling after slice C2b review pass 3: the
        // re-attach's order is pinned at a seam the way `recovery_steps`
        // pins AC22's, and the wasm32 driver in `canvas.rs` consumes
        // exactly this list in a match that must name every step, so the
        // configure, bind and stored-rebind order is checked here instead
        // of by reading. A cell that holds no slab row runs the plane
        // order alone, which is every cell until F-253 slice 4 registers
        // the second row.
        assert_eq!(
            rebind_steps(false),
            vec![
                RebindStep::Configure,
                RebindStep::Bind,
                RebindStep::RebindStored,
            ],
            "the surface configures, the graph binds it, then the stored slot is recreated"
        );
    }

    #[test]
    fn the_rebind_steps_rebind_the_slab_row_and_move_no_surface() {
        // AC18's re-attach half, F-253 slice 3b, D2's lead ruling after
        // this slice's review pass 1: a cell that holds a slab row
        // re-attaches in the plane order and then rebinds the slab row
        // with the graph's `rebind`, which recreates the row's GPU slot
        // and clears its `held_slab` with it, slice 2b's D3 ruling. The
        // surface moves nowhere in the re-attach: the cell's one surface
        // moves to the slab row only once the re-show's admission
        // succeeds, so a refused re-show leaves the surface on the plane
        // row the fallback's plane draws on, the move being the slab
        // re-show's own step, `slab_reshow_steps`'s plan.
        assert_eq!(
            rebind_steps(true),
            vec![
                RebindStep::Configure,
                RebindStep::Bind,
                RebindStep::RebindStored,
                RebindStep::RebindSlabRow,
            ],
            "the plane row re-attaches, the slab row rebinds, and no \
             surface moves ahead of the re-show's admission"
        );
    }

    /// S2's lead ruling after slice 4 review pass 3 and S1's after pass
    /// 4: the rebind's flag reset sits at the machine's `Bind` step
    /// inside the loop, never after it. The loop is the host-compiled
    /// `rebind_loop`, which canvas.rs calls with its wasm32 steps, so the
    /// placement this row drives is the placement the production rebind
    /// has. The row runs that function over a step closure whose stored
    /// rebind fails after the bind, and reads the flag that step saw
    /// when it ran. Red when the reset moves after the rebind loop, the
    /// failing step then reading the flag still true where the bind
    /// happened, and when a later step runs after the failing one, the
    /// loop then continuing after a failure that the `rebind_loop` doc's
    /// "no later step running" promises never happens.
    #[test]
    fn the_rebind_flag_resets_at_the_bind_step_inside_the_loop() {
        for has_slab in [false, true] {
            // A cell that showed its slab at the loss, the flag stale
            // until the rebind lands, D2's lead ruling after slice 4
            // review pass 1.
            let flag = std::cell::Cell::new(true);
            // The flag the step after the bind saw when it ran, true
            // until the bind step's own reset proves otherwise.
            let seen_after_bind = std::cell::Cell::new(true);
            let applied = std::cell::Cell::new(0);
            // Steps the loop ran after the failing one, which must stay 0.
            let failed = std::cell::Cell::new(false);
            let ran_after_failure = std::cell::Cell::new(0);
            let answer = rebind_loop(
                flag.get(),
                has_slab,
                |step| {
                    if failed.get() {
                        ran_after_failure.set(ran_after_failure.get() + 1);
                    }
                    // The stored rebind fails after the bind, the arm
                    // leaving through its own error with the flag
                    // already reset and a slab row's rebind never
                    // reached.
                    if step == RebindStep::RebindStored {
                        seen_after_bind.set(flag.get());
                        failed.set(true);
                        return Err("the stored rebind is refused".to_owned());
                    }
                    Ok(())
                },
                |next| {
                    flag.set(next);
                    applied.set(applied.get() + 1);
                },
            );
            assert!(
                answer.is_err(),
                "the failing stored rebind is the loop's own error"
            );
            assert_eq!(
                applied.get(),
                1,
                "exactly the bind step applies the machine's answer"
            );
            assert!(
                !flag.get(),
                "the loop leaves the flag false, the re-show's move \
                 acting on the row the bind bound"
            );
            assert!(
                !seen_after_bind.get(),
                "the step after the bind read the flag already false, \
                 the reset sitting at the bind step inside the loop"
            );
            assert_eq!(
                ran_after_failure.get(),
                0,
                "no step runs after the failing one, the loop stopping at \
                 its first error"
            );
        }
    }

    /// S2's lead ruling after slice 4 review pass 3: the re-show failure
    /// arm's move back is the host-compiled `reshow_move_back`, the
    /// machine's `refusal_restores` deciding whether it runs and the move
    /// best effort inside it, S3's ruling: a refused move back still
    /// leaves the refusal push and the plane fallback to run. Red when
    /// the move back becomes fatal, the function propagating the move's
    /// own refusal instead of answering whether it landed, and when the
    /// machine's answer is dropped, a plan that restores nothing running
    /// the move.
    #[test]
    fn the_reshow_move_back_is_best_effort_over_the_machines_answer() {
        // A moved plan runs the move back against the plane row and
        // answers whether it landed.
        let ran = std::cell::Cell::new(false);
        let landed = reshow_move_back(
            crate::surface_state::MovePlan::Move {
                to: crate::surface_state::SurfaceRow::Slab,
            },
            |to| {
                ran.set(true);
                assert!(!to, "the move back asks for the plane row");
                Ok(crate::surface_state::MovePlan::Move {
                    to: crate::surface_state::SurfaceRow::Plane,
                })
            },
        );
        assert!(
            ran.get(),
            "the machine's answer names the move back, so it runs"
        );
        assert!(landed, "the move back landed, the arm's answer");
        // A refused move back still answers, never propagating the move's
        // own refusal: the refusal push and the plane fallback still run.
        let refused = reshow_move_back(
            crate::surface_state::MovePlan::Move {
                to: crate::surface_state::SurfaceRow::Slab,
            },
            |_| Err(VolumeRefusal::Graph("the move back is refused".to_owned())),
        );
        assert!(
            !refused,
            "a refused move back answers false and keeps going, the \
             arm's best effort"
        );
        // A plan the machine answers with no restoration moves nothing.
        let ran = std::cell::Cell::new(false);
        let stayed = reshow_move_back(crate::surface_state::MovePlan::Stay, |_| {
            ran.set(true);
            Ok(crate::surface_state::MovePlan::Stay)
        });
        assert!(
            !ran.get(),
            "the machine's answer names no move back, so none runs"
        );
        assert!(!stayed, "no move back ran, so none landed");
    }

    /// S1's lead ruling after slice 4 review pass 4: the recovery
    /// driver's failure arm is one host-compiled function, the glue
    /// calling it with its wasm32 steps, so the arm's shape is pinned
    /// here and not by reading the glue. The arm's order is the move
    /// back, the refusal push, the plane fallback, and the move back is
    /// best effort inside `reshow_move_back`, S3's ruling: a refused
    /// move back still leaves the refusal push and the plane fallback to
    /// run, the arm answering the fallback's result, never the move's
    /// own refusal. Red when the arm returns early on a failed move
    /// back, the push and the fallback then never running, and when the
    /// fallback runs before the push, the arm's order then naming the
    /// fallback first.
    #[test]
    fn the_failure_arm_keeps_going_after_a_refused_move_back() {
        // A refused move back: the push and the fallback still run, the
        // push before the fallback, and the arm answers the fallback's
        // Ok.
        let pushed = std::cell::Cell::new(false);
        let fell_back = std::cell::Cell::new(false);
        let order = std::cell::Cell::new(0);
        let fallback_saw = std::cell::Cell::new(usize::MAX);
        let answer = pollster::block_on(reshow_failure_arm(
            crate::surface_state::MovePlan::Move {
                to: crate::surface_state::SurfaceRow::Slab,
            },
            |_| Err(VolumeRefusal::Graph("the move back is refused".to_owned())),
            || {
                pushed.set(true);
                order.set(order.get() + 1);
            },
            || {
                // The push has already run when the fallback starts, so a
                // swapped order reads 0 here and the row goes red.
                fallback_saw.set(order.get());
                fell_back.set(true);
                order.set(order.get() + 1);
                std::future::ready(Ok::<(), String>(()))
            },
        ));
        assert!(
            pushed.get(),
            "a refused move back still leaves the refusal push to run"
        );
        assert!(
            fell_back.get(),
            "a refused move back still leaves the plane fallback to run"
        );
        assert_eq!(order.get(), 2, "the push and the fallback each ran once");
        assert_eq!(
            fallback_saw.get(),
            1,
            "the push runs before the fallback, the arm's order"
        );
        assert!(
            answer.is_ok(),
            "the arm answers the fallback's result, never the move's \
             own refusal"
        );
        // A landed move back changes none of that.
        let pushed = std::cell::Cell::new(false);
        let fell_back = std::cell::Cell::new(false);
        let answer = pollster::block_on(reshow_failure_arm(
            crate::surface_state::MovePlan::Move {
                to: crate::surface_state::SurfaceRow::Slab,
            },
            |to| {
                assert!(!to, "the move back asks for the plane row");
                Ok(crate::surface_state::MovePlan::Move {
                    to: crate::surface_state::SurfaceRow::Plane,
                })
            },
            || pushed.set(true),
            || {
                fell_back.set(true);
                std::future::ready(Ok::<(), String>(()))
            },
        ));
        assert!(pushed.get(), "the landed arm's refusal push still runs");
        assert!(
            fell_back.get(),
            "the landed arm's plane fallback still runs"
        );
        assert!(answer.is_ok(), "the landed arm answers the fallback's Ok");
        // The fallback's own error is the arm's answer, the glue's `?`
        // propagating it.
        let answer = pollster::block_on(reshow_failure_arm(
            crate::surface_state::MovePlan::Stay,
            |_| Ok(crate::surface_state::MovePlan::Stay),
            || {},
            || std::future::ready(Err::<(), String>("the fallback refused".to_owned())),
        ));
        assert_eq!(
            answer,
            Err("the fallback refused".to_owned()),
            "the arm answers the fallback's error, the glue's `?` \
             propagating it"
        );
    }

    #[test]
    fn the_slab_reshow_moves_the_surface_only_after_its_admission() {
        // D2's lead ruling after slice 3b review pass 1, the slab
        // re-show's own plan: an admitted re-show admits, then moves the
        // cell's one surface to the slab row through `move_surface`,
        // ruling OQ1, then shows the retained slab on the row that owns
        // the canvas, slice 4's wiring. A refused re-show's list is
        // empty, so the surface never leaves the plane row and the
        // fallback plane draws on the surfaced row, the plan's ownership
        // rule "a refusal after the surface move and before a successful
        // upload moves the surface back" never reaching a move at all.
        // The list starts at what follows the admission's answer, which
        // the caller already holds, S3's lead ruling after slice 3b
        // review pass 2, so a driver that iterates it admits once and
        // never skips a first step by convention.
        assert_eq!(
            slab_reshow_steps(true),
            vec![SlabReshowStep::MoveToSlab, SlabReshowStep::ShowSlab],
            "the list starts after the admission's answer, the surface \
             moving and the retained slab drawing on the row the surface \
             moved to"
        );
        assert_eq!(
            slab_reshow_steps(false),
            Vec::<SlabReshowStep>::new(),
            "a refused re-show moves no surface, so the fallback plane \
             draws on the plane row the surface never left"
        );
        // The driven half: the refused re-show leaves the fallback's
        // plane standing on the plane row. The host has no canvas table,
        // so the driven half cannot see a surface: it pins the request,
        // the held plane and the cleared slab after a refusal, and slice
        // 4's `gate gpu` rows read the plane drawn on the surfaced row.
        // The fixture is the 4 by 3, step 1.0
        // volume with 9 slices, PS3.3 C.7.6.2.1-1, the slab at axial index
        // 4. The rebuilt device's 3D texture limit shrank below the
        // plane's 4 columns, so the admission refuses slab-extent before
        // anything is allocated.
        reset();
        let handle = slab_residency(122, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(2));
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_err()).unwrap_or(true),
            "the rebuilt device refuses the slab"
        );
        let (request_stands, plane_stands, slab_gone) = with_worker(|worker| {
            let cell = worker.cells.first().and_then(Option::as_ref);
            (
                cell.map(|cell| {
                    matches!(cell.request, Some(PlaneRequest::Named(PlaneName::Axial, 4)))
                }),
                cell.map(|cell| cell.held.is_some()),
                cell.map(|cell| cell.slab.is_none()),
            )
        })
        .unwrap_or((None, None, None));
        assert_eq!(
            request_stands,
            Some(true),
            "the entry's plane request stands, the plane the fallback \
             draws on the surfaced row"
        );
        assert_eq!(
            plane_stands,
            Some(true),
            "the held plane stands for the fallback's draw"
        );
        assert_eq!(
            slab_gone,
            Some(true),
            "the refused re-show leaves the cell a plane cell"
        );
    }

    #[test]
    fn the_tier_c_resize_checks_the_worker_before_it_clears_the_canvas() {
        // N2, the lead ruling after slice C2b review pass 3: the tier C
        // branch runs exactly the seam's steps in the seam's order, so the
        // canvas bitmap clears only after the worker's resize check passes,
        // and a moved extent rebuilds the publication before the blit,
        // D3's ruling. A worker refusal at the first step leaves every
        // later step unrun, the canvas as it was.
        assert_eq!(
            tier_c_resize_steps(Some([8, 6]), [12, 9]),
            vec![
                TierCResizeStep::WorkerResize,
                TierCResizeStep::ResizeBitmap,
                TierCResizeStep::Rebuild([12, 9]),
                TierCResizeStep::Blit,
            ],
            "a moved extent rebuilds the publication between the clear and the blit"
        );
        assert_eq!(
            tier_c_resize_steps(None, [12, 9]),
            vec![
                TierCResizeStep::WorkerResize,
                TierCResizeStep::ResizeBitmap,
                TierCResizeStep::Rebuild([12, 9]),
                TierCResizeStep::Blit,
            ],
            "a missing publication rebuilds at the new extent"
        );
        assert_eq!(
            tier_c_resize_steps(Some([12, 9]), [12, 9]),
            vec![
                TierCResizeStep::WorkerResize,
                TierCResizeStep::ResizeBitmap,
                TierCResizeStep::Blit,
            ],
            "an idempotent resize rebuilds nothing"
        );
    }

    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_presented_event_follows_only_a_drawn_tick() {
        // S1, the lead ruling after slice C2b review pass 2: the presented
        // event is pushed only when the tick reports that a frame was
        // drawn. The decision the glue's four push sites run is this
        // function, so the ruling's three answers are pinned here: a
        // submitted frame that drew, an undrawn tick, and a lost device.
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    None
                )
                .is_ok()
        );
        let outcome = graph.tick(&context);
        assert_eq!(
            outcome,
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        assert!(
            tick_presented(&graph, id, outcome),
            "a submitted frame that drew this viewport presents"
        );
        // Nothing is dirty now, so the next tick draws nothing.
        let outcome = graph.tick(&context);
        assert_eq!(outcome, FrameOutcome::Noop);
        assert!(
            !tick_presented(&graph, id, outcome),
            "an undrawn tick pushes no presented event"
        );
        assert!(
            !tick_presented(&graph, id, FrameOutcome::DeviceLost),
            "a lost device pushes no presented event"
        );
    }

    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_submitted_tick_that_drew_only_the_other_row_presents_nothing_here() {
        // S2, the lead ruling after slice C2b review pass 3: the dirt half
        // of `tick_presented` is watched by a row that keeps its dirt under
        // a `Submitted` outcome. Two rows register, and only the second
        // uploads a plane, so the S4 ruling leaves the first unencodable
        // and its dirt stays. The tick submits the frame the second row
        // drew, and the decision answers false for the row whose dirt
        // remains: a surface that yields no texture keeps its dirt while
        // other viewports submit, and that viewport presents nothing.
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let planeless = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the plane-less row registration was refused",
        );
        let drawn = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the drawn row registration was refused",
        );
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    drawn,
                    &plane_image(),
                    Background::Refuse,
                    None
                )
                .is_ok()
        );
        let outcome = graph.tick(&context);
        assert_eq!(
            outcome,
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "only the uploaded row encodes, the S4 ruling's skip"
        );
        assert!(
            !tick_presented(&graph, planeless, outcome),
            "a submitted frame that drew only the other row presents nothing here"
        );
        assert!(
            tick_presented(&graph, drawn, outcome),
            "the row the submitted frame drew presents"
        );
    }

    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_plane_less_row_is_never_drawn_and_its_target_stays_untouched() {
        // S4, the lead ruling after slice C2b review pass 3: a bound row
        // that holds no plane is never drawn through the LUT pass, so it
        // never paints the neutral window over a zero texture, and its
        // target stays untouched, so the cell shows the page's own cell
        // background, until a plane is stored. The row is
        // registered exactly as the canvas table's attach path registers
        // one, through `volume_row_pass` and `StoredRoute::PreApplied`,
        // with the one difference that the target texture is the test's,
        // so the readback reads the cell's own bytes.
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli volume plane-less cell target"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let id = require_row(
            graph
                .register_stored(
                    &context,
                    &adapter,
                    view,
                    2,
                    2,
                    volume_row_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string()),
            "the plane-less row registration was refused",
        );
        // The row is fully dirty but holds no upload, so the tick does not
        // schedule it: no frame submits, and the refusal names the row.
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Unavailable { viewport: id },
            "the plane-less row is not scheduled for the LUT pass"
        );
        // Nothing touches the target, so it keeps the zero the device
        // initialised it with, transparent, and the page's cell background
        // shows through, never the neutral window's white.
        assert_eq!(
            read_target_bytes(&context, &target),
            [0, 0, 0, 0],
            "a plane-less cell's target is left untouched"
        );
        // A plane arrives, the upload lands, and the row draws.
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    id,
                    &plane_image(),
                    Background::Refuse,
                    None
                )
                .is_ok(),
            "the plane upload after the S4 skip"
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the row draws once a plane is stored"
        );
        let drawn = read_target_bytes(&context, &target);
        let [red, green, blue, _alpha] = drawn;
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the stored plane's samples all map to ymax under the neutral window"
        );
        // S4 after a live-device rebind, with no recovery in between: the
        // recreated stored texture is zero-initialised and holds no upload,
        // so the row is unavailable again until the caller uploads, and the
        // drawn white is never repainted from a zero texture.
        let rebound = graph.rebind_stored(
            &context,
            &adapter,
            id,
            target.create_view(&wgpu::TextureViewDescriptor::default()),
        );
        assert!(
            rebound.is_ok(),
            "the live-device stored rebind refused: {rebound:?}"
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Unavailable { viewport: id },
            "the rebound row was drawn before its upload"
        );
    }

    #[test]
    fn the_facts_record_layout_is_fixed() {
        // The facts reply's fixed record: the residency id as a u64 at
        // 0..8, the viewport as a u32 at 8..12, width and height as u32 at
        // 12..20, the two millimetre steps as f64 at 20..36, the absent
        // count as a u32 at 36..40, the four letters as single ASCII bytes
        // at 40..44 in left, right, top, bottom order, D9's applied
        // window: the centre as an f32 at 44..48, the width as an f32 at
        // 48..52, the VOI LUT Function wire code as a u8 at 52, 0 LINEAR,
        // 1 LINEAR_EXACT, 2 SIGMOID, three zero bytes at 53..56, and
        // F-253's trailing maximum: the thickness a slab over this plane
        // admits as an f64 at 56..64. The AC1 sagittal plane's facts are
        // the hand-computed ones: width 3, height 3, column_mm 0.8, row_mm
        // 10.0, no absent sample, letters A, P, H, F, PS3.3 C.7.6.2.1-1
        // and C.7.6.1.1.1. The window is the one the worker applied to the
        // drawn plane, D9: the file window the construct set, centre 11
        // and width 4 under LINEAR, PS3.3 C.11.2. The maximum is 0 on tier
        // C, ruling S3: the cell can never draw a slab.
        reset();
        for k in 0..3_u32 {
            stage_slice(
                25,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 10.0],
                    rows: 3,
                    columns: 4,
                    pixel: ac1_pixels(k),
                    window: Some(("11", "4")),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(25, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let record = volume_facts(0);
        assert_eq!(record.len(), 64, "the fixed record's length");
        let residency = bytes_to_u64(&record, 0);
        assert_eq!(residency, u64::from(handle));
        let viewport = le_u32(&record, 8);
        assert_eq!(viewport, 0);
        let width = le_u32(&record, 12);
        let height = le_u32(&record, 16);
        assert_eq!((width, height), (3, 3));
        let column_mm = f64::from_le_bytes(
            record
                .get(20..28)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        let row_mm = f64::from_le_bytes(
            record
                .get(28..36)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert!((column_mm - 0.8).abs() < 1e-12);
        assert!((row_mm - 10.0).abs() < 1e-12);
        let absent = le_u32(&record, 36);
        assert_eq!(absent, 0);
        let letters: Vec<u8> = record
            .get(40..44)
            .map(|slot| slot.to_vec())
            .unwrap_or_default();
        assert_eq!(letters, b"APHF".to_vec(), "left, right, top, bottom");
        // D9's applied window, the window the plane was drawn under.
        let centre = f32::from_le_bytes(
            record
                .get(44..48)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        let width = f32::from_le_bytes(
            record
                .get(48..52)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        assert!((centre - 11.0).abs() < 1e-6, "the applied centre");
        assert!((width - 4.0).abs() < 1e-6, "the applied width");
        assert_eq!(record.get(52), Some(&0_u8), "the applied function, LINEAR");
        assert!(
            record
                .get(53..56)
                .unwrap_or(&[1, 1, 1])
                .iter()
                .all(|byte| *byte == 0),
            "the reserved bytes are zero"
        );
        // F-253's trailing maximum, 0 on tier C, ruling S3.
        let maximum = f64::from_le_bytes(
            record
                .get(56..64)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert_eq!(
            maximum.to_bits(),
            0.0_f64.to_bits(),
            "tier C reports no slab maximum"
        );
        // A window the reader set answers as the applied window: the same
        // values the next plane would draw under, D9.
        assert_eq!(volume_window(handle, 0, 40.0, 400.0, 0, 2), 1);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let record = volume_facts(0);
        let centre = f32::from_le_bytes(
            record
                .get(44..48)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        let width = f32::from_le_bytes(
            record
                .get(48..52)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        assert!(
            (centre - 40.0).abs() < 1e-6,
            "the reader's centre is applied"
        );
        assert!(
            (width - 400.0).abs() < 1e-6,
            "the reader's width is applied"
        );
        assert_eq!(
            record.get(52),
            Some(&2_u8),
            "the reader's function, SIGMOID"
        );
        // An unbound viewport answers an empty record.
        assert!(volume_facts(5).is_empty());
    }

    #[test]
    fn the_construct_reply_names_the_volume_s_axis_extents() {
        // D8's reply half. A named plane's still index runs over that
        // plane's own axis, the 2026-11-24 ruling on `named_plane`, so the
        // page learns each axis's extent from the construct reply and never
        // wraps a still index by the slice count. The AC1 volume's extents
        // are its dims: columns 4, rows 3, slices 3, so a sagittal plane's
        // still axis holds 3 positions and a coronal one 3, while a wider
        // fixture's sagittal axis holds its column count, not its slice
        // count.
        reset();
        stage_ac1(63, "1", "0");
        let handle = volume_construct(63, 0);
        assert_ne!(handle, 0, "the AC1 volume constructs");
        assert_eq!(
            volume_extents(handle),
            vec![4, 3, 3],
            "columns, rows, slices"
        );
        // An unknown handle answers no extents.
        assert!(volume_extents(9999).is_empty());
    }

    #[test]
    fn the_series_resolves_to_its_residency_and_a_refusal_names_its_code() {
        // S2's reply halves. The conformed contract's plane, window and
        // probe messages carry `series`, not a residency handle, so the
        // worker resolves the series' residency by name, and S3's one-drain
        // ruling means a refusal's name comes from the record the failed
        // call left, not from a ring event read: the code the last failed
        // construct, plane or window answered, 0 after a drawn one.
        reset();
        stage_ac1(64, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        assert_eq!(volume_residency(64), 0, "no residency before the construct");
        let handle = volume_construct(64, 0);
        assert_ne!(handle, 0);
        assert_eq!(
            volume_residency(64),
            handle,
            "the series resolves to its handle"
        );
        assert_eq!(
            volume_residency(65),
            0,
            "an unknown series names no residency"
        );
        // A failed plane leaves its code; a drawn one clears it.
        assert_eq!(volume_plane(9999, 0, 1, 0.0, 0.0, 0.0), 0);
        assert_eq!(volume_refusal_code(), 30, "unknown-residency's code");
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_refusal_code(), 0, "a drawn call clears the record");
    }

    #[test]
    fn a_refused_plane_request_keeps_the_last_drawn_plane() {
        // AC16's plane-path rows: an out-of-range index, a non-finite
        // oblique angle, an unknown mode, an unknown residency handle, an
        // unbound viewport and a window the VOI domain refuses all answer
        // by name, land a refused event on the ring and keep the last
        // drawn plane.
        reset();
        stage_ac1(17, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(17, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        drained_events();
        let facts_before = cell_facts(0);
        let samples_before = cell_sample_bits(0);
        // Out of range: the volume has 4 columns, so sagittal index 9
        // refuses PlaneOutOfRange, code 26.
        assert_eq!(volume_plane(handle, 0, 2, 9.0, 0.0, 0.0), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, 3, "the refused kind");
        assert_eq!(event(&events, 0).1, 0, "the asking viewport");
        assert_eq!(refusal_code(&events, 0), 26, "PlaneOutOfRange");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(handle).to_le_bytes(),
            "the residency id the refusal describes"
        );
        assert_eq!(cell_facts(0), facts_before, "the last plane stays");
        assert_eq!(cell_sample_bits(0), samples_before);
        // A fractional index is not representable and refuses the same
        // way, PS3.3 C.7.6.2.1-1: an index is an integral slice count.
        assert_eq!(volume_plane(handle, 0, 2, 1.5, 0.0, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 26);
        // A non-finite angle refuses ObliquePlane, code 27.
        assert_eq!(volume_plane(handle, 0, 4, 0.0, f64::NAN, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 27);
        assert_eq!(cell_facts(0), facts_before);
        // An unknown mode refuses by name, code 33.
        assert_eq!(volume_plane(handle, 0, 7, 0.0, 0.0, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 33);
        // An unknown residency handle refuses by name, code 30, with no
        // residency id to name.
        assert_eq!(volume_plane(999, 0, 1, 0.0, 0.0, 0.0), 0);
        let events = drained_events();
        assert_eq!(refusal_code(&events, 0), 30);
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            [0; 8],
            "no volume exists to name"
        );
        // An unbound viewport refuses NoCell, code 29.
        assert_eq!(volume_plane(handle, 5, 1, 0.0, 0.0, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 29);
        // A window the VOI domain refuses keeps the last plane too: width
        // zero is outside the function rule, PS3.3 C.11.2.1.2.
        assert_eq!(volume_window(handle, 0, 0.0, 0.0, 0, 0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 35);
        assert_eq!(cell_facts(0), facts_before);
        // The last plane still answers its probe.
        let record = volume_probe(handle, 0, 1, 0);
        let (_, value, _) = decoded_probe(&record);
        assert!((value - 212.0).abs() < 1e-4);
        // A retry after the transient refusals draws: the sagittal plane
        // at its valid index comes back and the facts follow it.
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let facts = require(cell_facts(0), "the retried plane's facts");
        assert_eq!((facts.width, facts.height), (3, 3));
        assert_eq!(facts.letters, ['A', 'P', 'H', 'F']);
        drained_events();
    }

    #[test]
    fn three_cpu_cells_draw_their_own_planes_from_one_residency() {
        // AC13. Three CPU cells of the preset share one resident volume
        // and each holds its own presented bytes: the axial, sagittal and
        // coronal frames differ, and no cell's bytes are another's. The
        // presented event lands per cell with the residency id at 0..8.
        reset();
        stage_ac1(18, "1", "0");
        bind_cpu_cells(3, 8.0, 8.0);
        let handle = volume_construct(18, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_construct(18, 1), handle, "the adopt");
        assert_eq!(volume_construct(18, 2), handle);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 1, 2, 2.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 2, 3, 1.0, 0.0, 0.0), 1);
        let axial = cell_bytes(0);
        let sagittal = cell_bytes(1);
        let coronal = cell_bytes(2);
        assert!(!axial.is_empty() && !sagittal.is_empty() && !coronal.is_empty());
        assert_ne!(axial, sagittal, "each cell drew its own plane");
        assert_ne!(sagittal, coronal);
        assert_ne!(axial, coronal);
        let events = drained_events();
        assert_eq!(events.len(), 3, "one presented event per cell");
        for (index, expected_viewport) in [0_u32, 1, 2].iter().enumerate() {
            assert_eq!(event(&events, index).0, 6, "the presented kind");
            assert_eq!(event(&events, index).1, *expected_viewport);
            assert_eq!(
                payload_bytes::<8>(&event(&events, index).2, 0),
                u64::from(handle).to_le_bytes(),
                "the residency id"
            );
        }
    }

    #[test]
    fn a_linear_raster_refuses_the_plane_before_the_image_is_read() {
        // AC13's refusal row. A linear raster refuses
        // OrthoError::SecondInterpolant before the image is read and the
        // cell keeps its last plane.
        reset();
        stage_ac1(19, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(19, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        drained_events();
        let facts_before = cell_facts(0);
        with_worker(|worker| {
            let index = usize::try_from(0).unwrap_or(0);
            if let Some(Some(cell)) = worker.cells.get_mut(index)
                && let Some(slot) = cell.cpu.as_mut()
            {
                let _ = slot.raster.set_interpolation(1);
            }
        });
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 40, "SecondInterpolant");
        assert_eq!(cell_facts(0), facts_before, "the last plane stays");
    }

    #[test]
    fn the_ninth_cell_refuses_before_any_bind() {
        // AC23. The worker's own per-cell table holds CAPACITY 8 and
        // refuses the ninth cell before any bind, on every tier. The
        // canvas table's row_index refusal stands behind it as the second
        // line of defence.
        reset();
        bind_cpu_cells(8, 4.0, 4.0);
        let ninth =
            with_worker(|worker| worker.bind_cpu_cell(8, 4.0, 4.0, 1.0).is_ok()).unwrap_or(false);
        assert!(!ninth, "the ninth cell was refused");
        // The ninth cell has no answer: a plane request for it refuses
        // NoCell, and no residency hold was created for it.
        stage_ac1(20, "1", "0");
        let handle = volume_construct(20, 0);
        assert_ne!(handle, 0);
        assert_eq!(residency_holds(20).1, vec![0], "only the bound cell holds");
        assert_eq!(volume_plane(handle, 8, 1, 0.0, 0.0, 0.0), 0);
        assert_eq!(refusal_code(&drained_events(), 0), 29, "NoCell");
    }

    #[test]
    fn a_resize_presents_the_held_plane_at_the_new_device_extent() {
        // AC24. The resize message resizes the tier C table's cell: the
        // raster's device extent follows the new CSS box and the held
        // plane re-presents at it, without a re-reslice, the facts aspect
        // preserved through the view's spacing. D2's ruling: the worker's
        // own resize step publishes nothing, because the publication still
        // holds the attach extent and a blit into it would refuse
        // `Raster(Length)` and strand the resize. The bytes move only when
        // the seam's Blit step presents them after the rebuild, so the
        // worker step leaves the old extent's bytes and the publish step
        // writes the new extent's.
        reset();
        // The fixture carries one file window pair per slice, centre 11
        // and width 4, PS3.3 C.11.2.1.2, so the initial window and the
        // reference chain are hand-computed.
        for k in 0..3_u32 {
            stage_slice(
                21,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 10.0],
                    rows: 3,
                    columns: 4,
                    pixel: ac1_pixels(k),
                    window: Some(("11", "4")),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 4.0, 3.0);
        let handle = volume_construct(21, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        let before = cell_sample_bits(0);
        let facts_before = cell_facts(0);
        let resized =
            with_worker(|worker| worker.resize_cell(0, 8.0, 6.0, 1.0).is_ok()).unwrap_or(false);
        assert!(resized, "the resize was refused");
        let after = cell_sample_bits(0);
        assert_eq!(after, before, "the resize did not re-reslice");
        assert_eq!(cell_facts(0), facts_before, "the plane facts are unchanged");
        // D2: the worker's step published nothing, so the bytes are still
        // the bind extent's, and the seam's Blit step writes the new
        // extent's after the rebuild.
        assert_eq!(
            cell_bytes(0).len(),
            4 * 3 * 4,
            "the worker step published no bytes"
        );
        let drew = with_worker(|worker| worker.present_held_plane(0))
            .unwrap_or(Err(VolumeRefusal::NoCell))
            .unwrap_or(false);
        assert!(drew, "the publish step presented the held plane");
        let bytes = cell_bytes(0);
        assert_eq!(bytes.len(), 8 * 6 * 4, "the new device extent's bytes");
        let reference = direct_frame(
            8.0,
            6.0,
            1.6,
            0.8,
            &identity_presentation(11.0, 4.0),
            &cell_held_image(0),
            Background::Refuse,
        );
        assert_eq!(bytes, reference, "the plane re-presented at the new extent");
    }

    #[test]
    fn the_named_ortho_refusals_keep_their_own_codes() {
        // D4, AC12's worker half: the oversize refusal is code 38 for
        // `ExtentUnavailable` alone, an `Upload` error that is not the
        // oversize case keeps its own name in the graph refusal's text,
        // and the other named ortho refusals keep their own codes, so the
        // ring never carries a flattened graph-refused for a refusal the
        // table names. The seam is the mapping the tiers A and B plane
        // draw applies to the ortho error. The status reply naming it, the
        // refused event and the unchanged held plane on a real tier A or B
        // cell are what only the browser row of AC12 can show, because a
        // GPU cell binds through the wasm32-only canvas table and no host
        // fixture can drive one.
        assert_eq!(
            map_ortho(OrthoError::Upload(
                ocelli_render::UploadError::ExtentUnavailable
            )),
            VolumeRefusal::OversizePlane,
            "the oversize case is ExtentUnavailable alone"
        );
        assert_eq!(VolumeRefusal::OversizePlane.code(), 38);
        assert_eq!(VolumeRefusal::OversizePlane.name(), "oversize-plane");
        let wrong = map_ortho(OrthoError::Upload(ocelli_render::UploadError::WrongLength));
        assert!(
            matches!(wrong, VolumeRefusal::Graph(_)),
            "a non-oversize upload error keeps its own name"
        );
        assert_eq!(wrong.code(), 42);
        assert_eq!(
            map_ortho(OrthoError::SecondInterpolant),
            VolumeRefusal::SecondInterpolant
        );
        assert_eq!(VolumeRefusal::SecondInterpolant.code(), 40);
        assert_eq!(
            VolumeRefusal::SecondInterpolant.name(),
            "second-interpolant"
        );
        assert_eq!(
            map_ortho(OrthoError::PlaneIncomplete),
            VolumeRefusal::PlaneIncomplete
        );
        assert_eq!(VolumeRefusal::PlaneIncomplete.code(), 37);
        assert_eq!(VolumeRefusal::PlaneIncomplete.name(), "plane-incomplete");
    }

    #[test]
    fn recovery_action_and_the_reshow_list_come_from_the_residency_table() {
        // AC22. The pure decision over a fabricated DeviceLoss: reason
        // Unknown recovers, caps::recovers_from, so the answer is Rebuild,
        // and a deliberate destroy is Unavailable. The re-show list is
        // computed from the residency table alone and names each holding
        // cell's plane with a bumped generation; a cell whose residency
        // the table no longer holds is not named.
        let unknown = DeviceState::Lost(DeviceLoss {
            reason: wgpu::DeviceLostReason::Unknown,
            message: "fabricated".to_owned(),
        });
        let destroyed = DeviceState::Lost(DeviceLoss {
            reason: wgpu::DeviceLostReason::Destroyed,
            message: "fabricated".to_owned(),
        });
        assert_eq!(recovery_action(&DeviceState::Live), RecoveryAction::Live);
        assert_eq!(recovery_action(&unknown), RecoveryAction::Rebuild);
        assert_eq!(recovery_action(&destroyed), RecoveryAction::Unavailable);
        reset();
        stage_ac1(22, "1", "0");
        bind_cpu_cells(3, 8.0, 8.0);
        let handle = volume_construct(22, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_construct(22, 1), handle);
        assert_eq!(volume_construct(22, 2), handle);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 1, 2, 2.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 2, 3, 1.0, 0.0, 0.0), 1);
        let generations = [cell_generation(0), cell_generation(1), cell_generation(2)];
        // A cell whose residency the table no longer holds is not named:
        // cell 3 holds a residency of its own series, and releasing its
        // only hold drops that residency.
        let bound =
            with_worker(|worker| worker.bind_cpu_cell(3, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the fourth cell bind was refused");
        stage_ac1(23, "1", "0");
        let other = volume_construct(23, 3);
        assert_ne!(other, 0);
        assert_eq!(volume_plane(other, 3, 1, 0.0, 0.0, 0.0), 1);
        assert_eq!(volume_release(23, 3), 1);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(entries.len(), 3, "only the cells the table still holds");
        let named: Vec<u32> = entries.iter().map(|entry| entry.viewport).collect();
        assert_eq!(named, vec![0, 1, 2]);
        let first = require(entries.first().copied(), "the first entry");
        let second = require(entries.get(1).copied(), "the second entry");
        let third = require(entries.get(2).copied(), "the third entry");
        assert_eq!(first.residency, u64::from(handle));
        assert_eq!(second.residency, u64::from(handle));
        assert_eq!(third.residency, u64::from(handle));
        assert_eq!(
            first.generation,
            generations.first().copied().unwrap_or(0) + 1,
            "each entry's generation is bumped"
        );
        assert_eq!(
            second.generation,
            generations.get(1).copied().unwrap_or(0) + 1
        );
        assert_eq!(
            cell_generation(0),
            generations.first().copied().unwrap_or(0) + 1
        );
        // The entries name the held planes and each one's base: the axial
        // and the sagittal requests the cells drew, over the axial base
        // the named requests leave.
        assert!(matches!(
            first.request,
            PlaneRequest::Named(PlaneName::Axial, 1)
        ));
        assert!(matches!(
            second.request,
            PlaneRequest::Named(PlaneName::Sagittal, 2)
        ));
        assert_eq!(first.base, PlaneName::Axial);
        assert_eq!(second.base, PlaneName::Sagittal);
    }

    #[test]
    fn a_gpu_cell_resize_records_the_box_the_surface_path_consumes() {
        // AC24's tiers A and B row, the host-reachable half, review D2:
        // the worker half of `resizeVolumeCanvas` records the new CSS box
        // for a GPU cell, and the extent the canvas table's reconfigure
        // and the recovery's reconfigure consume follows it, `device_extent`
        // of the recorded box, and the bind's own guards refuse a double
        // bind before any canvas-table change, review N3. The bitmap
        // resize, the surface reconfigure and the tick's redraw at the new
        // extent run in the wasm32 glue against a real device, which is
        // what only the browser row of AC24 can show.
        reset();
        let bindable = with_worker(|worker| worker.ensure_gpu_bindable(0).is_ok()).unwrap_or(false);
        assert!(bindable, "the first GPU bind is inside the capacity");
        let bound =
            with_worker(|worker| worker.bind_gpu_cell(0, 4.0, 3.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the GPU cell bind was refused");
        let bindable = with_worker(|worker| worker.ensure_gpu_bindable(0).is_ok()).unwrap_or(false);
        assert!(
            !bindable,
            "a double bind refuses before any canvas-table change"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_residency(0)).unwrap_or(None),
            Some(0),
            "the cell holds no residency before a construct links one"
        );
        let resized =
            with_worker(|worker| worker.resize_cell(0, 8.0, 6.0, 2.0).is_ok()).unwrap_or(false);
        assert!(resized, "the resize was refused");
        let box_after = require(cell_css_box(0), "the GPU cell's recorded box");
        assert_eq!(box_after, (8.0, 6.0, 2.0), "the resize records the new box");
        assert_eq!(
            with_worker(|worker| worker.gpu_extent(0)).unwrap_or(None),
            ocelli_render::device_extent(8.0, 6.0, 2.0).ok(),
            "the reconfigure's extent follows the recorded box"
        );
    }

    #[test]
    fn the_recovery_order_installs_and_reattaches_before_any_reshow() {
        // D3, AC22's driver order, the host-reachable half: the steps the
        // wasm32 driver runs put `install_recovered` first, then each GPU
        // cell's surface re-attach, then the re-show list's planes in the
        // list's order, so no re-show draw meets the dead device's
        // pipelines, gpu.rs recover's contract line "The caller reinstalls
        // the pipelines". The decision that a recoverable loss rebuilds is
        // pinned in the recovery-action test beside this one. The rebuilt
        // device, the installed pipelines and a re-shown pixel are what
        // only the browser row of AC22 can show.
        reset();
        stage_ac1(26, "1", "0");
        bind_cpu_cells(2, 8.0, 8.0);
        let handle = volume_construct(26, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_construct(26, 1), handle, "the second cell adopts");
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        assert_eq!(volume_plane(handle, 1, 2, 2.0, 0.0, 0.0), 1);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(entries.len(), 2, "both holding cells are named");
        let viewports: Vec<u32> = entries.iter().map(|entry| entry.viewport).collect();
        let steps = recovery_steps(entries, vec![0_u32, 1]);
        assert!(
            matches!(steps.first(), Some(RecoveryStep::Install)),
            "the install is the first step"
        );
        let first_reshow = steps
            .iter()
            .position(|step| matches!(step, RecoveryStep::Reshow(_)));
        let last_reattach = steps
            .iter()
            .rposition(|step| matches!(step, RecoveryStep::Reattach(_)));
        let (Some(first_reshow), Some(last_reattach)) = (first_reshow, last_reattach) else {
            unreachable!("the plan carries both a re-attach and a re-show");
        };
        assert!(
            last_reattach < first_reshow,
            "every surface re-attaches before any re-show draw"
        );
        // The re-attaches name exactly the GPU viewports the driver holds,
        // and the re-shows keep the list's order.
        let reattached: Vec<u32> = steps
            .iter()
            .filter_map(|step| match step {
                RecoveryStep::Reattach(viewport) => Some(*viewport),
                _ => None,
            })
            .collect();
        assert_eq!(reattached, vec![0_u32, 1]);
        let reshown: Vec<u32> = steps
            .iter()
            .filter_map(|step| match step {
                RecoveryStep::Reshow(entry) => Some(entry.viewport),
                _ => None,
            })
            .collect();
        assert_eq!(reshown, viewports, "the re-shows keep the list's order");
    }

    #[test]
    fn a_recovery_re_attach_covers_a_gpu_cell_that_holds_no_plane() {
        // D2, the lead ruling after slice C2b review pass 2, the
        // host-reachable half: the driver's re-attach list is every GPU
        // cell, the cell that holds no plane included, because after the
        // ruling the re-attach itself configures the surface, `bind_surface`'s
        // documented contract, and a plane-less cell is in no re-show list,
        // so its re-attach is the one path that ever configures it. A
        // re-attach step missing for a plane-less cell would leave it
        // unconfigured, and the next tick by any cell would reach it. The
        // configure-before-bind order inside the re-attach is the wasm32
        // glue's, which no host row can run: a native `wgpu::Surface` needs
        // a live window handle, and the render graph's own surface grouping
        // fixture records why that is not fabricable.
        let steps = recovery_steps(Vec::new(), vec![7_u32]);
        assert_eq!(steps.len(), 2, "an install and the plane-less re-attach");
        assert!(matches!(steps.first(), Some(RecoveryStep::Install)));
        assert!(
            matches!(steps.get(1), Some(RecoveryStep::Reattach(7))),
            "the plane-less GPU cell is re-attached, so its surface is configured"
        );
        // A cell with a plane and a cell without one re-attach in the same
        // pass, before either re-show.
        let steps = recovery_steps(
            vec![ReshowEntry {
                viewport: 3,
                residency: 9,
                request: PlaneRequest::Named(PlaneName::Axial, 0),
                base: PlaneName::Axial,
                generation: 1,
                stamp: PlaneStamp::new(1, 0.0, 0.0, 0.0),
                slab: None,
            }],
            vec![7_u32, 3],
        );
        let last_reattach = steps
            .iter()
            .rposition(|step| matches!(step, RecoveryStep::Reattach(_)));
        let first_reshow = steps
            .iter()
            .position(|step| matches!(step, RecoveryStep::Reshow(_)));
        assert!(
            matches!(last_reattach, Some(at) if matches!(first_reshow, Some(first) if at < first)),
            "both cells' surfaces are configured before any re-show"
        );
    }

    /// D1's lead ruling after slice D review pass 10, the host-reachable
    /// half: the re-show entry names the plane the cell holds, the stamp
    /// beside the image its request resolves to, never the last plane that
    /// presented. The drift the row simulates is the review's own: a draw
    /// whose tick presented no texture leaves the cell's drawn copy at the
    /// previous plane while the held image is the new request's, and a
    /// reshow after it draws and reports the same plane.
    #[test]
    fn the_reshow_entry_names_the_plane_the_cell_holds_not_the_last_presented() {
        reset();
        stage_ac1(21, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(21, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 1, 1.0, 0.0, 0.0), 1);
        drained_events();
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        // The unpresented draw: the second draw's report never landed, so
        // the cell's drawn copy stays at the first plane.
        with_worker(|worker| {
            if let Some(Some(cell)) = worker.cells.get_mut(0) {
                cell.drawn = Some(PlaneStamp::new(1, 1.0, 0.0, 0.0));
            }
        });
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(entries.len(), 1, "the one cell the table still holds");
        let entry = require(entries.first().copied(), "the re-show entry");
        assert!(
            matches!(entry.request, PlaneRequest::Named(PlaneName::Sagittal, 2)),
            "the entry's request is the cell's newest one"
        );
        assert_eq!(
            entry.stamp,
            PlaneStamp::new(2, 2.0, 0.0, 0.0),
            "the entry names the held plane's own stamp, the plane the \
             re-show draws, never the last plane that presented, D1"
        );
    }

    /// D1's lead ruling after slice D review pass 10, the routing row: a
    /// GPU redraw's report goes through the one push decision every drawn
    /// frame shares, S1's pass 10 ruling, so the event lands with the
    /// report's plane and the cell's drawn copy moves with it, and a redraw
    /// whose cell the table no longer holds still lands its event.
    #[test]
    fn a_redraw_reports_through_the_one_push_decision() {
        reset();
        let bound =
            with_worker(|worker| worker.bind_cpu_cell(0, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the cell bind was refused");
        let redrawn = PlaneStamp::new(4, 16.0, -30.0, 15.0);
        with_worker(|worker| {
            worker.report_redraw(
                0,
                9,
                DrawnFrame::Gpu(GpuFrame {
                    stamp: Some(redrawn),
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(events.len(), 1, "the redraw lands its one event");
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            4,
            "the redraw's event names the report's plane"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_drawn(0)).unwrap_or(None),
            Some(redrawn),
            "the redraw's report became the cell's drawn plane"
        );
        with_worker(|worker| {
            worker.report_redraw(
                5,
                9,
                DrawnFrame::Gpu(GpuFrame {
                    stamp: None,
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "a redraw whose cell left the table still lands its event"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            NO_PLANE_MODE,
            "the unnamed redraw's event reads the no-plane sentinel"
        );
    }

    /// D2's lead ruling after slice D review pass 7, the payload
    /// hand-computed: a presented event carries the residency id at 0..8
    /// and the drawn plane's page fields at 8..28, the mode as a `u32`, the
    /// index as an `f64` and the two oblique angles as `f32`s, all little
    /// endian. The stamp here is the angle row's own commit, the oblique
    /// plane at index 16 turned 30 degrees against horizontal and 15
    /// against vertical.
    #[test]
    fn the_presented_event_names_the_plane_it_drew() {
        with_worker(|worker| {
            worker.push_presented(2, 9, Some(PlaneStamp::new(4, 16.0, -30.0, 15.0)), None);
        });
        let events = drained_events();
        assert_eq!(
            event(&events, 0).0,
            ocelli_viewport::boundary::KIND_PRESENTED,
            "the one event is a presented one"
        );
        assert_eq!(event(&events, 0).1, 2, "the event names its viewport");
        let payload = event(&events, 0).2;
        assert_eq!(le_u32(&payload, 0), 9, "the residency id rides bytes 0..8");
        assert_eq!(
            le_u32(&payload, 4),
            0,
            "the residency id is a u64, bytes 4..8 stay zero"
        );
        assert_eq!(
            le_u32(&payload, 8),
            4,
            "the mode rides bytes 8..12, 4 oblique"
        );
        assert_eq!(
            f64::from_le_bytes(payload_bytes::<8>(&payload, 12)).to_bits(),
            16.0f64.to_bits(),
            "the still index rides bytes 12..20 as an f64"
        );
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 20)).to_bits(),
            (-30.0f32).to_bits(),
            "the horizontal angle rides bytes 20..24 as an f32"
        );
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 24)).to_bits(),
            15.0f32.to_bits(),
            "the vertical angle rides bytes 24..28 as an f32"
        );
        // F-253's payload rule: bytes 28..32 carry the drawn slab's
        // thickness as an f32, 0.0 on a plane draw, which names no slab.
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 28)).to_bits(),
            0.0_f32.to_bits(),
            "a plane draw's payload thickness is 0.0"
        );
    }

    /// A present whose plane the worker cannot name, the window tick's
    /// present before any plane drew, names no plane: the mode reads
    /// [`NO_PLANE_MODE`], which no plane request carries, D2's payload rule.
    #[test]
    fn a_presented_event_without_a_plane_names_no_plane() {
        with_worker(|worker| {
            worker.push_presented(2, 9, None, None);
        });
        let events = drained_events();
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            NO_PLANE_MODE,
            "the mode reads the no-plane sentinel, never a real plane's mode"
        );
    }

    /// S1's lead ruling after slice D review pass 9 and pass 10's own: the
    /// push decision is `report_drawn`'s alone and it pushes on every drawn
    /// frame, matched or not, so an unmatched draw lands its own no-plane
    /// event and the page's readout re-ask runs on it. A push keyed on the
    /// event's presence is red here: the unmatched draw pushes nothing and
    /// the ring stays empty.
    #[test]
    fn an_unmatched_drawn_frame_still_pushes_its_no_plane_event() {
        with_worker(|worker| {
            worker.report_drawn(
                2,
                9,
                Some(0),
                DrawnFrame::Gpu(GpuFrame {
                    stamp: None,
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "the unmatched drawn frame pushed its one event, never silence"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            NO_PLANE_MODE,
            "the unmatched draw's event names no plane, the no-plane sentinel"
        );
    }

    /// S1's lead ruling after slice D review pass 9, the matched arm: a
    /// drawn frame whose record answers names that record's plane, the
    /// angle row's own commit, mode 4 oblique at index 16 turned -30
    /// against horizontal, and the event carries the page fields.
    #[test]
    fn a_matched_drawn_frame_pushes_the_plane_its_report_names() {
        with_worker(|worker| {
            worker.report_drawn(
                2,
                9,
                Some(0),
                DrawnFrame::Gpu(GpuFrame {
                    stamp: Some(PlaneStamp::new(4, 16.0, -30.0, 15.0)),
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "the matched drawn frame pushed its one event"
        );
        let payload = event(&events, 0).2;
        assert_eq!(
            le_u32(&payload, 8),
            4,
            "the mode rides bytes 8..12, 4 oblique"
        );
        assert_eq!(
            f64::from_le_bytes(payload_bytes::<8>(&payload, 12)).to_bits(),
            16.0f64.to_bits(),
            "the still index rides bytes 12..20 as an f64"
        );
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 20)).to_bits(),
            (-30.0f32).to_bits(),
            "the horizontal angle rides bytes 20..24 as an f32"
        );
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 24)).to_bits(),
            15.0f32.to_bits(),
            "the vertical angle rides bytes 24..28 as an f32"
        );
        // F-253's payload rule: bytes 28..32 carry the drawn slab's
        // thickness as an f32, 0.0 on a plane draw, which names no slab.
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 28)).to_bits(),
            0.0_f32.to_bits(),
            "a plane draw's payload thickness is 0.0"
        );
    }

    /// The graph-drawn record is the GPU arm's handoff back to the plane
    /// request, D2: it answers only its own draw's nonce, and a taken
    /// record stays taken, so a draw whose tick never ran takes nothing.
    /// F-253 adds the drawn slab's thickness to the same record, read from
    /// the graph's `held_slab` after the tick, so the record is the one
    /// handoff the presented payload's thickness rides.
    #[test]
    fn the_graph_drawn_record_answers_only_its_own_nonce() {
        record_graph_drawn(7, PlaneStamp::new(4, 16.0, -30.0, 0.0), None);
        assert_eq!(
            take_graph_drawn(8),
            GpuFrame {
                stamp: None,
                slab_thickness: None
            },
            "a foreign nonce takes nothing"
        );
        assert_eq!(
            take_graph_drawn(8),
            GpuFrame {
                stamp: None,
                slab_thickness: None
            },
            "a foreign nonce takes nothing twice"
        );
        record_graph_drawn(9, PlaneStamp::new(4, 16.0, -30.0, 15.0), None);
        assert_eq!(
            take_graph_drawn(9),
            GpuFrame {
                stamp: Some(PlaneStamp::new(4, 16.0, -30.0, 15.0)),
                slab_thickness: None
            },
            "the record answers its own nonce with the plane it names"
        );
        assert_eq!(
            take_graph_drawn(9),
            GpuFrame {
                stamp: None,
                slab_thickness: None
            },
            "a taken record stays taken"
        );
        // The slab tick's record carries the drawn thickness beside the
        // stamp, and a foreign nonce takes neither.
        record_graph_drawn(11, PlaneStamp::new(1, 4.0, 0.0, 0.0), Some(6.0_f32));
        assert_eq!(
            take_graph_drawn(11),
            GpuFrame {
                stamp: Some(PlaneStamp::new(1, 4.0, 0.0, 0.0)),
                slab_thickness: Some(6.0_f32)
            },
            "the slab tick's record names the stamp and the thickness"
        );
    }

    /// S4's lead ruling after slice 3b review pass 1: the choice
    /// `held_frame` makes, the thickness from `held_slab` after the tick,
    /// is host-callable, and this row drives it against a real staged
    /// slab. The graph stages a 5-sample slab at the 1.0 mm step, so the
    /// tag's thickness is the staged span, (5 - 1) * 1.0 = 4.0 mm, N3's
    /// span rule, PS3.3 C.7.6.2.1-1, while the request that asked for
    /// 5.0 mm names the thickness the controls asked for, the value a
    /// request-shaped read would produce. The row that also holds a
    /// plane, the state ruling D5 leaves behind a slab cell's plane draw,
    /// answers the plane first with no thickness, and a row that holds
    /// neither answers empty.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_held_frame_reads_the_held_slab_after_the_tick() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float)
        else {
            return;
        };
        let voi = VoiParams {
            center: 0.0,
            width: 1.0,
            slope: 1.0,
            intercept: 0.0,
            ymin: 0.0,
            ymax: 255.0,
            fn_kind: 0,
            invert: 0,
        };
        let slab_row = {
            let view = placeholder_target(context.device(), graph.color_format());
            match graph.register_stored(
                &context,
                &adapter,
                view,
                1,
                1,
                Pass::Slab(ocelli_render::SlabPass {
                    blend: BlendMode::Average,
                    voi,
                }),
                StoredRoute::PreApplied,
            ) {
                Ok(id) => id,
                Err(_) => unreachable!("the slab row fits"),
            }
        };
        let empty_row = {
            let view = placeholder_target(context.device(), graph.color_format());
            match graph.register_stored(
                &context,
                &adapter,
                view,
                1,
                1,
                Pass::Slab(ocelli_render::SlabPass {
                    blend: BlendMode::Average,
                    voi,
                }),
                StoredRoute::PreApplied,
            ) {
                Ok(id) => id,
                Err(_) => unreachable!("the second slab row fits"),
            }
        };
        // One 1 by 1 slab of 5 samples at the 1.0 mm step, so the staged
        // span is (5 - 1) * 1.0 = 4.0 mm.
        let image = SlabImage {
            width: 1,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 5,
            samples: vec![PlaneSample::Present(100.0); 5],
        };
        let slab_stamp = PlaneStamp::new(1, 4.0, 0.0, 0.0);
        assert!(
            graph
                .show_slab(
                    &context,
                    &adapter,
                    slab_row,
                    &image,
                    BlendMode::Average,
                    Some(slab_stamp)
                )
                .is_ok(),
            "the slab stages"
        );
        // The slab-only row: the tag's stamp and the staged span, never
        // the request's 5.0 mm.
        let frame = held_frame(&graph, slab_row);
        assert_eq!(
            frame.stamp,
            Some(slab_stamp),
            "the held frame names the staged slab's stamp"
        );
        assert_eq!(
            frame.slab_thickness.map(f32::to_bits),
            Some(4.0_f32.to_bits()),
            "the thickness is the staged span, 4.0 mm, never the \
             request's 5.0 mm"
        );
        // The state ruling D5 leaves behind a slab cell's plane draw: the
        // row now holds the plane beside the slab binding, and the plane
        // answers first with no thickness, the payload's plane draw
        // reading 0.0 even on the cell that holds a slab.
        let plane_image = OrthoImage {
            width: 1,
            height: 1,
            column_mm: 1.0,
            row_mm: 1.0,
            samples: vec![PlaneSample::Present(100.0)],
        };
        let plane_stamp = PlaneStamp::new(1, 1.0, 0.0, 0.0);
        assert!(
            graph
                .show_ortho(
                    &context,
                    &adapter,
                    slab_row,
                    &plane_image,
                    Background::Refuse,
                    Some(plane_stamp)
                )
                .is_ok(),
            "the plane uploads beside the slab binding"
        );
        let frame = held_frame(&graph, slab_row);
        assert_eq!(
            frame.stamp,
            Some(plane_stamp),
            "the held plane answers first, D5's state"
        );
        assert_eq!(
            frame.slab_thickness, None,
            "a plane draw's held frame names no slab, whatever the row \
             still holds"
        );
        // A row that holds neither answers empty.
        assert_eq!(
            held_frame(&graph, empty_row),
            GpuFrame {
                stamp: None,
                slab_thickness: None
            },
            "a row with no held identity answers empty"
        );
    }

    /// S1's lead ruling after slice D review pass 8 and pass 10's own,
    /// hand-read: every drawn frame lands a presented event, so a draw path
    /// that forgets its record is reported, not silent. The caller passes
    /// the decision's inputs and `report_drawn` builds the event and pushes
    /// it in one function: a tier C slot's present names the plane the
    /// request drew, a GPU tick's answering record names the plane the
    /// graph presented, and a GPU draw whose record does not answer reports
    /// itself as unmatched, the [`NO_PLANE_MODE`] event on which the page's
    /// readout re-ask still runs.
    #[test]
    fn every_drawn_frame_reports_and_an_unmatched_one_reports_no_plane() {
        let request = PlaneStamp::new(4, 16.0, -30.0, 15.0);
        with_worker(|worker| worker.report_drawn(2, 9, Some(0), DrawnFrame::Slot(request)));
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "a tier C slot's present lands its one event"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            4,
            "a tier C slot's present names the plane the request drew"
        );
        let drawn = PlaneStamp::new(4, 16.0, -29.0, 0.0);
        with_worker(|worker| {
            worker.report_drawn(
                2,
                9,
                Some(0),
                DrawnFrame::Gpu(GpuFrame {
                    stamp: Some(drawn),
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "a GPU draw whose record answers lands its one event"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            4,
            "a GPU draw whose record answers names the plane its tick presented"
        );
        with_worker(|worker| {
            worker.report_drawn(
                2,
                9,
                Some(0),
                DrawnFrame::Gpu(GpuFrame {
                    stamp: None,
                    slab_thickness: None,
                }),
            );
        });
        let events = drained_events();
        assert_eq!(
            events.len(),
            1,
            "a GPU draw whose record does not answer lands its one event, \
             never silence"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            NO_PLANE_MODE,
            "a GPU draw whose record does not answer reports itself as \
             unmatched, the no-plane stamp"
        );
    }

    /// D2's lead ruling after slice D review pass 9, on the real upload
    /// path: `show_ortho` stores the plane's identity beside the texture it
    /// uploads, and the graph's `held_plane` accessor answers the last
    /// upload's own identity, so two uploads leave the second one's
    /// identity standing and a draw report reads the graph, never the
    /// request. The stamps are the angle row's own commits, the 0-degree
    /// baseline and the oblique at -30 degrees against horizontal.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_held_plane_identity_is_the_last_upload_s_own() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let built = RenderGraph::new(&mut context, 4, wgpu::TextureFormat::Rgba8Unorm);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };
        let id = require_row(
            register_volume_row(&mut graph, &context, &adapter, (2, 2)),
            "the volume row registration was refused",
        );
        assert_eq!(
            graph.held_plane(id),
            None,
            "no upload, no held plane identity"
        );
        let first = PlaneStamp::new(4, 16.0, 0.0, 0.0);
        let first_shown = graph.show_ortho(
            &context,
            &adapter,
            id,
            &plane_image(),
            Background::Refuse,
            Some(first),
        );
        assert!(
            first_shown.is_ok(),
            "the first plane upload refused: {first_shown:?}"
        );
        assert_eq!(
            graph.held_plane(id),
            Some(first),
            "the held identity is the first upload's own"
        );
        let second = PlaneStamp::new(4, 16.0, -30.0, 15.0);
        let second_shown = graph.show_ortho(
            &context,
            &adapter,
            id,
            &plane_image(),
            Background::Refuse,
            Some(second),
        );
        assert!(
            second_shown.is_ok(),
            "the second plane upload refused: {second_shown:?}"
        );
        assert_eq!(
            graph.held_plane(id),
            Some(second),
            "the held identity after two uploads is the second one's, what a \
             draw report reads back"
        );
    }

    // -------------------------------------------------------------------
    // F-253 slice 3a, the worker's admission, codes, facts and exports
    // -------------------------------------------------------------------

    /// One slab fixture slice's pixel bytes, row-major: row j then column
    /// i, the stored value `k + 10j + i`, which fits a byte for every
    /// slice count the slab fixtures use. The slab fixtures pin geometry,
    /// never stored values, so the rule only has to stay in domain.
    fn slab_pixels(k: u32) -> Vec<u8> {
        let mut pixel = Vec::new();
        for j in 0..3_u32 {
            for i in 0..4_u32 {
                let value = k + 10 * j + i;
                pixel.push(
                    u8::try_from(value).unwrap_or_else(|_| {
                        unreachable!("the fixture value {value} is at most 49")
                    }),
                );
            }
        }
        pixel
    }

    /// A slab fixture series: `slices` axial slices, IOP `1\0\0\0\1\0`,
    /// PixelSpacing `0.8\1.6` so adjacent columns are 1.6 mm and adjacent
    /// rows 0.8 mm, PS3.3 Table C.7-10, IPP of slice k `(0, 0, k * step_mm)`
    /// so the step along the axial normal is `step_mm`, PS3.3
    /// C.7.6.2.1-1, rows 3 by columns 4, the stored value of voxel
    /// `(i, j, k)` `k + 10j + i`, the rule `slab_pixels` computes.
    fn stage_slab_series(series: u32, slices: u32, step_mm: f64) {
        for k in 0..slices {
            stage_slice(
                series,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * step_mm],
                    rows: 3,
                    columns: 4,
                    pixel: slab_pixels(k),
                    ..SliceSpec::default()
                },
            );
        }
    }

    /// Stage one slab series, bind a GPU-shaped cell at viewport 0 and
    /// construct, the host test's slab cell. The value is the residency
    /// handle. A GPU-shaped cell has no tier C slot, so the slab path's
    /// tier check passes and the host tests drive the admission and the
    /// linear-memory grid without a device.
    fn slab_residency(series: u32, slices: u32, step_mm: f64) -> u32 {
        stage_slab_series(series, slices, step_mm);
        let bound =
            with_worker(|worker| worker.bind_gpu_cell(0, 8.0, 8.0, 1.0).is_ok()).unwrap_or(false);
        assert!(bound, "the gpu-shaped cell bind was refused");
        let handle = volume_construct(series, 0);
        assert_ne!(handle, 0, "the slab fixture constructs");
        handle
    }

    /// One admission decision against the fixture residency, the pure
    /// function `slab_draw` runs after the tier check, with the ceilings
    /// the caller supplies so each row pins its own hand-computed inputs.
    // The request's own fields plus the six ceilings each row pins.
    #[allow(clippy::too_many_arguments)]
    fn admit_of(
        handle: u32,
        mode: u32,
        index: f64,
        horizontal: f64,
        vertical: f64,
        thickness_mm: f64,
        blend: u32,
        max_tex_3d: u32,
        held: u64,
        own_stamp: u64,
        budget: u64,
    ) -> Result<SlabAdmission, SlabRefusal> {
        with_worker(|worker| {
            let id = u64::from(handle);
            let Some(residency) = worker.residencies.iter().find(|r| r.id == id) else {
                unreachable!("the fixture handle names a residency");
            };
            let request = match mapped_request(residency, mode, index, horizontal, vertical) {
                Ok(request) => request,
                Err(refusal) => {
                    return Err(SlabRefusal {
                        refusal,
                        max_thickness_mm: None,
                    });
                }
            };
            admit_slab(
                &residency.volume,
                request,
                PlaneName::Axial,
                thickness_mm,
                blend,
                max_tex_3d,
                held,
                own_stamp,
                budget,
                // The rows drive a first draw's admission, the image
                // sample included, D1's lead ruling after slice 3b review
                // pass 1.
                SLAB_SAMPLE_HOST_BYTES,
                // The clamp's input is 0.0: the ceilings rows decide
                // against a cell that holds no slab, so no request names
                // a frame the cell's held slab covers.
                0.0,
            )
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"))
    }

    #[test]
    fn the_slab_byte_constants_are_pinned() {
        // Bs is the stamp bytes per sample, ocelli-render's own constant
        // for its private SlabSampleStamp entry, the type the graph stores
        // one of per sample and the type commit_slab clones. A
        // volume-local restatement compared with its source pins nothing,
        // ruling N1, so ocelli-render's compile-time assert ties its
        // constant to the type's real size, and the pin here is the
        // per-sample host term's: three equal 8-byte entries, two measured
        // from PlaneSample and one the constant, which fails at 16 and at
        // 4.
        assert_eq!(
            SLAB_SAMPLE_HOST_BYTES,
            2 * u64::try_from(size_of::<PlaneSample>()).unwrap_or(0) + SLAB_STAMP_SAMPLE_BYTES,
            "the host runs are two PlaneSample runs and one stamp entry"
        );
        // The retained image sample is PlaneSample's own size, measured,
        // ruling S2.
        assert_eq!(
            SLAB_IMAGE_SAMPLE_BYTES,
            u64::try_from(size_of::<PlaneSample>()).unwrap_or(0),
            "the retained image sample is PlaneSample's own size"
        );
        // The value texel is the widest candidate the stored-format
        // selection can return, read from Rgba32Float's own block copy
        // size, never written here, ruling S1.
        assert_eq!(
            SLAB_VALUE_TEXEL_BYTES,
            u64::from(
                wgpu::TextureFormat::Rgba32Float
                    .block_copy_size(None)
                    .unwrap_or(0)
            ),
            "the widest staged texel is Rgba32Float's block copy size"
        );
        // The staged row is the upload's bytes_per_row: the row's texels
        // at the widest texel, padded to wgpu::COPY_BYTES_PER_ROW_ALIGNMENT.
        // Width 4 of Rgba32Float is 64 unpadded, so one 256-byte row is
        // staged, which is the narrow-plane case the old per-sample texel
        // term undercounted, ruling S1.
        assert_eq!(
            slab_row_bytes(4),
            256,
            "width 4 of 16-byte texels stages one 256-byte row"
        );
        assert_eq!(
            slab_row_bytes(16),
            256,
            "width 16 of 16-byte texels is exactly one alignment unit"
        );
        assert_eq!(
            slab_row_bytes(17),
            512,
            "width 17 spills into a second staged row"
        );
        // The host budget, derived by its reason, ruling S2: the largest
        // corpus series is 27 instances of 340 by 340, so a
        // full-thickness slab over it holds 340 * 340 * 27 = 3,121,200
        // samples. One held stamp is the sample count times Bs, one
        // retained image is the count times the PlaneSample size, the
        // staged rows of one slice are the padded 340-texel row times the
        // 340 rows, the value upload is that row set 27 times, and the
        // mask is one row set more.
        let samples = u64::from(340_u32) * u64::from(340_u32) * 27;
        let stamp = samples.saturating_mul(SLAB_STAMP_SAMPLE_BYTES);
        let image = samples.saturating_mul(SLAB_IMAGE_SAMPLE_BYTES);
        let held_cell = stamp.saturating_add(image);
        let rows = slab_row_bytes(340).saturating_mul(u64::from(340_u32));
        let request = samples
            .saturating_mul(SLAB_SAMPLE_HOST_BYTES)
            .saturating_add(u64::from(27_u32).saturating_mul(rows))
            .saturating_add(rows);
        assert_eq!(samples, 3_121_200, "the full-thickness sample count");
        assert_eq!(stamp, 24_969_600, "one held stamp");
        assert_eq!(image, 24_969_600, "one retained image");
        assert_eq!(held_cell, 49_939_200, "one held slab at the real cost");
        assert_eq!(
            slab_row_bytes(340),
            5_632,
            "340 texels of 16 bytes pad to 5,632"
        );
        assert_eq!(rows, 1_914_880, "the staged rows of one slice");
        assert_eq!(request, 128_525_440, "one request's peak as staged");
        assert_eq!(
            SLAB_HOST_BYTES,
            u64::from(256_u32) * 1024 * 1024,
            "256 MiB, the round budget the measurement chose"
        );
        // Three concurrent full-thickness slabs fit, ruling S2: the
        // third's request beside two held slabs is inside the budget, and
        // a fourth's request beside three held slabs exceeds it, so the
        // budget holds three full slabs of the largest corpus series and
        // no more.
        assert!(
            2 * held_cell + request <= SLAB_HOST_BYTES,
            "the third slab's request fits beside two held slabs"
        );
        assert!(
            SLAB_HOST_BYTES < 3 * held_cell + request,
            "a fourth's request exceeds the budget beside three held slabs"
        );
    }

    #[test]
    fn the_slab_ceilings_are_hand_computed_before_any_grid() {
        // AC12, hand-computed with step 1.0 and a 4 by 3 plane. The
        // fixture's dims are [4, 3, 9], the axial plane at index 4, so the
        // named reach is 4 and never folds in, PS3.3 C.7.6.2.1-1 for the
        // geometry.
        reset();
        let handle = slab_residency(91, 9, 1.0);
        // Row 1, max_tex_3d 7 and an unbounded budget: C is 7, S is
        // (7 - 1) / 2 = 3 and the maximum is 2 * 3 * 1.0 = 6.0. Thickness
        // 6.0 counts |t| <= 3.0, 7 samples, and admits. Thickness 7.9
        // counts |t| <= 3.95, still 7, and admits. Thickness 8.0 counts
        // |t| <= 4.0, 9 samples, above C, and refuses slab-extent.
        let admitted = admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 7, 0, 0, u64::MAX)
            .unwrap_or_else(|refused| {
                unreachable!("thickness 6.0 admits under the extent ceiling: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 7, "thickness 6.0 counts 7");
        assert_eq!(admitted.ceiling, 7, "C is max_tex_3d's 7");
        assert_eq!(
            admitted.step_mm.to_bits(),
            1.0_f64.to_bits(),
            "the axial step is the IPP spacing"
        );
        let admitted = admit_of(handle, 1, 4.0, 0.0, 0.0, 7.9, 0, 7, 0, 0, u64::MAX)
            .unwrap_or_else(|refused| {
                unreachable!("thickness 7.9 admits under the extent ceiling: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 7, "thickness 7.9 counts 7");
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 8.0, 0, 7, 0, 0, u64::MAX) {
            Ok(_) => unreachable!("thickness 8.0 counts 9, above C"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabExtent, "slab-extent");
        assert_eq!(
            refused.max_thickness_mm,
            Some(6.0),
            "the extent refusal carries the maximum 6.0"
        );
        // The ruled byte terms, S1: the staged rows of one slice are the
        // padded 4-texel row, 256 bytes, times the 3 rows, and the mask
        // the upload stages once is one row set more. One count costs the
        // plane's 12 pixels times the 24-byte host term plus one row set,
        // 12 * 24 + 768 = 1,056 bytes.
        let row_set = slab_row_bytes(4) * u64::from(3_u32);
        let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
        assert_eq!(slab_row_bytes(4), 256, "the pinned staged row");
        assert_eq!(per_count, 1_056, "one count's staged cost");
        // Row 2, nothing held and a budget of one mask row set plus five
        // counts, 768 + 5 * 1,056 = 6,048 bytes: the request's own C is
        // 5. Thickness 4.0 counts |t| <= 2.0, 5 samples, whose request is
        // exactly the budget, and admits. Thickness 6.0 counts 7, whose
        // request 7 * 1,056 + 768 = 8,160 bytes is above the budget, and
        // refuses slab-budget. The maximum is what the cell's next
        // request admits, D1's lead ruling after slice 3b review pass 3:
        // once the count-5 draw lands, the cell's own stamp and image,
        // 480 + 480 = 960 bytes, join held and the next request clones
        // the 480 stamp, so the maximum's room is 6,048 - 960 - 480 =
        // 4,608 bytes, C is floor((4,608 - 768) / 1,056) = 3, S is 1 and
        // the computed maximum is 2.0, which the clamp on the shown
        // maximum, D1's lead ruling after slice 3b review pass 4, raises
        // to the held 4.0, the drawn slab's own thickness.
        let budget = row_set + 5 * per_count;
        let admitted =
            admit_of(handle, 1, 4.0, 0.0, 0.0, 4.0, 0, 7, 0, 0, budget).unwrap_or_else(|refused| {
                unreachable!("thickness 4.0 fits the 5-count budget: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 5, "thickness 4.0 counts 5");
        assert_eq!(admitted.ceiling, 5, "C is the budget's 5");
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 7, 0, 0, budget) {
            Ok(_) => unreachable!("thickness 6.0 counts 7, above the budget"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabBudget, "slab-budget");
        // The refusal's maximum is the state the refusal leaves, D1's lead
        // ruling after slice 3b review pass 4: nothing held and no stamp
        // to clone, so the room is the budget's 6,048 bytes, the ceiling
        // floor((6,048 - 768) / 1,056) = 5 counts, S is (5 - 1) / 2 = 2,
        // and the thickness is 2 * 2 * 1.0 = 4.0. The refused request's
        // own charge is never folded into the state it leaves.
        assert_eq!(
            refused.max_thickness_mm,
            Some(4.0),
            "the budget refusal carries the state's own maximum 4.0"
        );
        // Row 3, a budget below one mask row set plus one count, C is 0,
        // every thickness refuses slab-budget and the maximum is 0.
        let small = row_set + per_count;
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 0.5, 0, 7, 0, 0, small - 1) {
            Ok(_) => unreachable!("count 1 does not fit the smaller budget"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabBudget, "slab-budget");
        assert_eq!(
            refused.max_thickness_mm,
            Some(0.0),
            "a zero ceiling reports no maximum"
        );
        // Row 4, the two-cell row. Both cells hold 4 by 3 planes. Cell 1
        // holds a slab of count 5, so the held input is 12 * 5 * Bs = 480.
        // The budget is held plus count 7's request, 480 + 8,160 = 8,640
        // bytes. max_tex_3d is 9, above every count this row names, so
        // the extent ceiling never folds in and the request's own C is
        // the byte rule's own. Cell 2's first request has no stamp of its
        // own to clone, so count 7's request is exactly the room beside
        // held and admits, C is 7. The maximum is what cell 2's next
        // request admits, D1's lead ruling after slice 3b review pass 3:
        // once the draw lands, cell 2's own stamp and image,
        // 672 + 672 = 1,344 bytes, join held and the next request clones
        // the 672 stamp, so the maximum's room is 8,640 - 480 - 1,344 -
        // 672 = 6,144 bytes, C is floor((6,144 - 768) / 1,056) = 5, S is
        // 2 and the computed maximum is 4.0, which the clamp on the shown
        // maximum, D1's lead ruling after slice 3b review pass 4, raises
        // to the 6.0 the draw leaves the cell holding. Count 9's request
        // 10,272 bytes is above the room and refuses slab-budget. The
        // ceiling is pinned at 7, and the row where held itself changes
        // the answer is row 6, D4's ruling: the mask row set absorbs a
        // held of 480 in this row's division.
        let held = u64::from(4_u32) * u64::from(3_u32) * 5 * SLAB_STAMP_SAMPLE_BYTES;
        let budget = held + 7 * per_count + row_set;
        let admitted = admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 9, held, 0, budget)
            .unwrap_or_else(|refused| {
                unreachable!("count 7 is exactly at the two-cell budget: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 7, "count 7 admits");
        assert_eq!(admitted.ceiling, 7, "the room buys exactly seven");
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 8.0, 0, 9, held, 0, budget) {
            Ok(_) => unreachable!("count 9 is above the two-cell budget"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabBudget, "slab-budget");
        // Row 5, width 4 above a max_tex_3d of 3: every thickness refuses
        // slab-extent and the maximum is 0.
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 3, 0, 0, u64::MAX) {
            Ok(_) => unreachable!("width 4 is above max_tex_3d 3"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabExtent, "slab-extent");
        assert_eq!(
            refused.max_thickness_mm,
            Some(0.0),
            "an over-extent plane reports no maximum"
        );
        // Row 6, ruling D4: held changes the answer. The count-7 request,
        // 7 * 1,056 + 768 = 8,160 bytes, fits a budget of
        // 480 + 8,160 - 1 = 8,639 bytes when nothing is held, and does
        // not fit beside a held count-5 stamp of 480 bytes, which leaves
        // 8,639 - 480 - 768 = 7,391 bytes of room and buys six counts.
        // The same budget, the same request, two answers, and the row
        // goes red when held is dropped from the one ceiling function the
        // admission's byte verdict derives from.
        let budget = held + 7 * per_count + row_set - 1;
        let admitted = admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 9, 0, 0, budget)
            .unwrap_or_else(|refused| unreachable!("count 7 fits alone: {refused:?}"));
        assert_eq!(admitted.sample_count, 7, "count 7 fits the budget alone");
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 9, held, 0, budget) {
            Ok(_) => unreachable!("count 7 does not fit beside the held stamps"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabBudget, "slab-budget");
        assert_eq!(
            refused.max_thickness_mm,
            Some(4.0),
            "the byte ceiling folds to S 2, 4.0"
        );
        // Row 7, ruling D4: the own stamp clone term. The requesting
        // cell's own held count-5 stamp, 480 bytes, is what commit_slab
        // clones while it stages the next slab. A budget of count 7's
        // request plus that stamp, 8,640 bytes, admits, and one byte less
        // refuses, which goes red when the clone term is dropped from the
        // ceiling.
        let own = u64::from(4_u32) * u64::from(3_u32) * 5 * SLAB_STAMP_SAMPLE_BYTES;
        assert_eq!(own, held, "the same 480 bytes, one cell's own stamp");
        let budget = 7 * per_count + row_set + own;
        let admitted = admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 9, 0, own, budget)
            .unwrap_or_else(|refused| {
                unreachable!("count 7 fits beside its own clone: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 7, "count 7 admits at the budget");
        let refused = match admit_of(handle, 1, 4.0, 0.0, 0.0, 6.0, 0, 9, 0, own, budget - 1) {
            Ok(_) => unreachable!("count 7 does not fit one byte short"),
            Err(refused) => refused,
        };
        assert_eq!(refused.refusal, VolumeRefusal::SlabBudget, "slab-budget");
    }

    #[test]
    fn the_slab_thickness_round_trips_through_the_count() {
        // AC13. Step 0.8, S 3: slab_thickness_for is f64 6 * 0.8, which is
        // 4.800000000000001, and that thickness counts 7, because
        // |3 * 0.8| = 2.4000000000000004 is at most half of it. A typed
        // 4.8 counts 5, because 2.4000000000000004 is above 2.4. The
        // maximum the reply names is the true 4.800000000000001 in both
        // cases, PS3.3 C.7.6.2.1-1 for the 0.8 step the IPPs carry. The
        // fixture holds 8 slices, because the volume's slice spacing is
        // the median of the projected gaps and 8 slices' median gap is
        // exactly the f64 0.8, which the pinned literal needs.
        reset();
        let handle = slab_residency(92, 8, 0.8);
        let admitted = admit_of(
            handle,
            1,
            3.0,
            0.0,
            0.0,
            4.800_000_000_000_001,
            0,
            7,
            0,
            0,
            u64::MAX,
        )
        .unwrap_or_else(|refused| unreachable!("the true maximum counts 7: {refused:?}"));
        assert_eq!(admitted.sample_count, 7, "the true maximum counts 7");
        let admitted = admit_of(handle, 1, 3.0, 0.0, 0.0, 4.8, 0, 7, 0, 0, u64::MAX)
            .unwrap_or_else(|refused| unreachable!("a typed 4.8 counts 5: {refused:?}"));
        assert_eq!(admitted.sample_count, 5, "a typed 4.8 counts 5");
        // The reply names the count the admission admitted, never a count
        // the page or the worker derives from the thickness. The typed 4.8
        // is sent, the grid is computed once, and the slab facts name 5
        // beside the true maximum.
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_slab(handle, 0, 1, 3.0, 0.0, 0.0, 4.8, 0), 1);
        let record = volume_slab_facts(0);
        assert_eq!(record.len(), 96, "the fixed slab facts record's length");
        assert_eq!(le_u32(&record, 64), 5, "the reply names the count 5");
        let thickness = f64::from_le_bytes(
            record
                .get(80..88)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert_eq!(
            thickness.to_bits(),
            4.8_f64.to_bits(),
            "the reply names the typed thickness"
        );
        let maximum = f64::from_le_bytes(
            record
                .get(56..64)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert_eq!(
            maximum.to_bits(),
            4.800_000_000_000_001_f64.to_bits(),
            "the reply names the true maximum"
        );
    }

    #[test]
    fn the_named_slab_reach_refuses_the_past_end_request() {
        // AC21, ruling OQ2. Dims [4, 3, 5], named sagittal, whose still
        // axis is the volume's 4-column axis: named_slab_reach is
        // min(index, 3 - index), 1 at index 2 and 0 at index 0. The step
        // along the sagittal normal is the volume's 1.6 mm column spacing,
        // PS3.3 C.7.6.2.1-1. At index 2, thickness 5.0 counts
        // |t| <= 2.5 / 1.6, one step, 3 samples, within the reach, and
        // admits. Thickness 6.4 counts two steps, past the reach, and
        // refuses slab-incomplete, its refusal carrying the maximum 3.2,
        // slab_thickness_for at one step. At index 0 the reach is 0, so
        // the one-step thickness refuses too and the folded maximum is 0.
        reset();
        let handle = slab_residency(93, 5, 1.6);
        with_worker(|worker| {
            let id = u64::from(handle);
            let Some(residency) = worker.residencies.iter().find(|r| r.id == id) else {
                unreachable!("the fixture handle names a residency");
            };
            assert_eq!(
                named_slab_reach(&residency.volume, PlaneName::Sagittal, 2).unwrap_or(0),
                1,
                "the reach at index 2 of a 4-slice axis is 1"
            );
            assert_eq!(
                named_slab_reach(&residency.volume, PlaneName::Sagittal, 0).unwrap_or(0),
                0,
                "the reach at index 0 is 0"
            );
        });
        let admitted = admit_of(handle, 2, 2.0, 0.0, 0.0, 5.0, 0, 7, 0, 0, u64::MAX)
            .unwrap_or_else(|refused| {
                unreachable!("one step at index 2 is inside the reach: {refused:?}")
            });
        assert_eq!(admitted.sample_count, 3, "thickness 5.0 counts 3");
        let refused = match admit_of(handle, 2, 2.0, 0.0, 0.0, 6.4, 0, 7, 0, 0, u64::MAX) {
            Ok(_) => unreachable!("two steps at index 2 leave the volume"),
            Err(refused) => refused,
        };
        assert_eq!(
            refused.refusal,
            VolumeRefusal::SlabIncomplete,
            "slab-incomplete"
        );
        assert_eq!(
            refused.max_thickness_mm,
            Some(3.2),
            "the refusal carries the maximum 3.2"
        );
        let refused = match admit_of(handle, 2, 0.0, 0.0, 0.0, 5.0, 0, 7, 0, 0, u64::MAX) {
            Ok(_) => unreachable!("one step at index 0 leaves the volume"),
            Err(refused) => refused,
        };
        assert_eq!(
            refused.refusal,
            VolumeRefusal::SlabIncomplete,
            "slab-incomplete at the first index"
        );
        assert_eq!(
            refused.max_thickness_mm,
            Some(0.0),
            "a reach of 0 folds the maximum to 0"
        );
        // The worker's own refusal names the code, keeps the counter, and
        // carries the requested frame's maximum in its own field. The
        // cell's read computes from the current state, D1 and S1's lead
        // ruling after slice 3b review pass 6: the held frame's computed
        // 3.2 raised by the clamp to the held 5.0.
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1
        );
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 6.4, 0), 0);
        assert_eq!(volume_refusal_code(), 66, "slab-incomplete's code");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "a refusal computes no grid"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(5.0)),
            "the read computes the held state's maximum, the clamp over \
             the requested frame's 3.2"
        );
    }

    #[test]
    fn the_slab_refusals_carry_their_own_codes() {
        // AC23. Each slab refusal has its own code and name, and code 28
        // no longer covers the slab variants. The codes run from 60, after
        // the cursor UID's 59.
        let rows = [
            (
                VolumeRefusal::Volume(VolumeError::SlabThickness),
                60,
                "slab-thickness",
            ),
            (
                VolumeRefusal::Volume(VolumeError::SlabNormal),
                61,
                "slab-normal",
            ),
            (VolumeRefusal::SlabExtent, 62, "slab-extent"),
            (VolumeRefusal::SlabBudget, 63, "slab-budget"),
            (VolumeRefusal::SlabBlend, 64, "slab-blend"),
            (VolumeRefusal::SlabCapacity, 65, "slab-capacity"),
            (VolumeRefusal::SlabIncomplete, 66, "slab-incomplete"),
            (VolumeRefusal::SlabProbe, 67, "slab-probe"),
        ];
        let mut codes = Vec::new();
        for (refusal, code, name) in rows {
            // `code` and `name` both take the refusal by value, so the
            // row's one clone carries both reads, the probe's own pattern.
            assert_eq!(refusal.clone().code(), code, "{name}'s code");
            assert_eq!(refusal.name(), name, "code {code}'s name");
            codes.push(code);
        }
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 8, "no two slab refusals share a code");
        assert_eq!(
            VolumeRefusal::Volume(VolumeError::LevelShape).code(),
            28,
            "code 28 is the level lump's alone now"
        );
    }

    /// The uniqueness row's outer half, S1's lead ruling after the sprint
    /// merge review, 2026-12-02: one arm per `VolumeRefusal` variant and
    /// no wildcard arm, so a variant the enum gains without an arm here
    /// is a compile error and the row cannot pass a code the vocabulary
    /// never named. Each arm pushes its variant's own representative,
    /// except `Volume`, whose payload is the inner half's enumeration: it
    /// names no code, every [`VolumeError`] code being pushed there. The
    /// row drives the helper once per variant through the token list
    /// beneath it, the same list read twice, and a variant armed here but
    /// missing from that list would still compile: the match is the
    /// guard, and the list sits directly beneath it in this file.
    fn push_outer_code(codes: &mut Vec<u32>, token: &VolumeRefusal) {
        match token {
            VolumeRefusal::NotStaged => codes.push(VolumeRefusal::NotStaged.code()),
            VolumeRefusal::Parse => codes.push(VolumeRefusal::Parse.code()),
            VolumeRefusal::Multiframe => codes.push(VolumeRefusal::Multiframe.code()),
            VolumeRefusal::Attribute => codes.push(VolumeRefusal::Attribute.code()),
            VolumeRefusal::UnsupportedSyntax => {
                codes.push(VolumeRefusal::UnsupportedSyntax.code());
            }
            VolumeRefusal::Decode => codes.push(VolumeRefusal::Decode.code()),
            VolumeRefusal::NoCell => codes.push(VolumeRefusal::NoCell.code()),
            VolumeRefusal::UnknownResidency => {
                codes.push(VolumeRefusal::UnknownResidency.code());
            }
            VolumeRefusal::WrongResidency => codes.push(VolumeRefusal::WrongResidency.code()),
            VolumeRefusal::DeviceLost => codes.push(VolumeRefusal::DeviceLost.code()),
            VolumeRefusal::PlaneMode => codes.push(VolumeRefusal::PlaneMode.code()),
            VolumeRefusal::Capacity => codes.push(VolumeRefusal::Capacity.code()),
            VolumeRefusal::Window => codes.push(VolumeRefusal::Window.code()),
            VolumeRefusal::NoSample => codes.push(VolumeRefusal::NoSample.code()),
            VolumeRefusal::PlaneIncomplete => {
                codes.push(VolumeRefusal::PlaneIncomplete.code());
            }
            VolumeRefusal::OversizePlane => codes.push(VolumeRefusal::OversizePlane.code()),
            VolumeRefusal::Raster(error) => {
                codes.push(VolumeRefusal::Raster(*error).code());
            }
            VolumeRefusal::SecondInterpolant => {
                codes.push(VolumeRefusal::SecondInterpolant.code());
            }
            VolumeRefusal::TierCUnavailable => {
                codes.push(VolumeRefusal::TierCUnavailable.code());
            }
            VolumeRefusal::Graph(text) => {
                codes.push(VolumeRefusal::Graph(text.clone()).code());
            }
            VolumeRefusal::StackPositions => codes.push(VolumeRefusal::StackPositions.code()),
            VolumeRefusal::FileWindowIndex => codes.push(VolumeRefusal::FileWindowIndex.code()),
            VolumeRefusal::DeviceOpen => codes.push(VolumeRefusal::DeviceOpen.code()),
            VolumeRefusal::OversizeSurface => codes.push(VolumeRefusal::OversizeSurface.code()),
            VolumeRefusal::DeviceScale => codes.push(VolumeRefusal::DeviceScale.code()),
            VolumeRefusal::TierCExtent => codes.push(VolumeRefusal::TierCExtent.code()),
            VolumeRefusal::ViewportRange => codes.push(VolumeRefusal::ViewportRange.code()),
            VolumeRefusal::TableBusy => codes.push(VolumeRefusal::TableBusy.code()),
            VolumeRefusal::NoSurface => codes.push(VolumeRefusal::NoSurface.code()),
            VolumeRefusal::TierCNoDevice => codes.push(VolumeRefusal::TierCNoDevice.code()),
            VolumeRefusal::EmptyExtent => codes.push(VolumeRefusal::EmptyExtent.code()),
            VolumeRefusal::NoRenderAttachment => {
                codes.push(VolumeRefusal::NoRenderAttachment.code());
            }
            VolumeRefusal::NoPresentMode => codes.push(VolumeRefusal::NoPresentMode.code()),
            VolumeRefusal::NoAlphaMode => codes.push(VolumeRefusal::NoAlphaMode.code()),
            VolumeRefusal::SurfaceFormat => codes.push(VolumeRefusal::SurfaceFormat.code()),
            VolumeRefusal::SurfaceCreate => codes.push(VolumeRefusal::SurfaceCreate.code()),
            VolumeRefusal::CursorFrameTooLong => {
                codes.push(VolumeRefusal::CursorFrameTooLong.code());
            }
            VolumeRefusal::SlabExtent => codes.push(VolumeRefusal::SlabExtent.code()),
            VolumeRefusal::SlabBudget => codes.push(VolumeRefusal::SlabBudget.code()),
            VolumeRefusal::SlabBlend => codes.push(VolumeRefusal::SlabBlend.code()),
            VolumeRefusal::SlabCapacity => codes.push(VolumeRefusal::SlabCapacity.code()),
            VolumeRefusal::SlabIncomplete => codes.push(VolumeRefusal::SlabIncomplete.code()),
            VolumeRefusal::SlabProbe => codes.push(VolumeRefusal::SlabProbe.code()),
            VolumeRefusal::RemoteIdentity => codes.push(VolumeRefusal::RemoteIdentity.code()),
            VolumeRefusal::FusionActive => codes.push(VolumeRefusal::FusionActive.code()),
            VolumeRefusal::FusionFrame => codes.push(VolumeRefusal::FusionFrame.code()),
            VolumeRefusal::FusionStale => codes.push(VolumeRefusal::FusionStale.code()),
            VolumeRefusal::FusionControls => codes.push(VolumeRefusal::FusionControls.code()),
            VolumeRefusal::FusionNotPresented => {
                codes.push(VolumeRefusal::FusionNotPresented.code())
            }
            VolumeRefusal::FusionUnavailable => codes.push(VolumeRefusal::FusionUnavailable.code()),
            VolumeRefusal::FusionBudget => codes.push(VolumeRefusal::FusionBudget.code()),
            VolumeRefusal::RemoteStageBudget => codes.push(VolumeRefusal::RemoteStageBudget.code()),
            VolumeRefusal::RayCamera => codes.push(VolumeRefusal::RayCamera.code()),
            VolumeRefusal::RayCapacity => codes.push(VolumeRefusal::RayCapacity.code()),
            VolumeRefusal::RayVoxel => codes.push(VolumeRefusal::RayVoxel.code()),
            VolumeRefusal::RayNotPresented => codes.push(VolumeRefusal::RayNotPresented.code()),
            VolumeRefusal::RayAppearance => codes.push(VolumeRefusal::RayAppearance.code()),
            VolumeRefusal::RayClipCount => codes.push(VolumeRefusal::RayClipCount.code()),
            VolumeRefusal::RayClipNotFinite => codes.push(VolumeRefusal::RayClipNotFinite.code()),
            VolumeRefusal::RayClipZeroNormal => codes.push(VolumeRefusal::RayClipZeroNormal.code()),
            VolumeRefusal::Volume(_) => {}
        }
    }

    /// The uniqueness row's inner half, the same guard over the crate's
    /// own error vocabulary: one arm per [`VolumeError`] variant and no
    /// wildcard, each arm pushing the code its variant answers through
    /// [`VolumeRefusal::Volume`].
    fn push_inner_code(codes: &mut Vec<u32>, token: &VolumeError) {
        match token {
            VolumeError::TooFewSlices => {
                codes.push(VolumeRefusal::Volume(VolumeError::TooFewSlices).code());
            }
            VolumeError::DuplicatePosition { .. } => {
                codes
                    .push(VolumeRefusal::Volume(VolumeError::DuplicatePosition { at: 4.0 }).code());
            }
            VolumeError::NonUniformSpacing { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::NonUniformSpacing {
                    median: 1.0,
                    worst: 2.0,
                    index: 3,
                })
                .code(),
            ),
            VolumeError::ShearedVolume { .. } => {
                codes.push(VolumeRefusal::Volume(VolumeError::ShearedVolume { cosine: 0.5 }).code())
            }
            VolumeError::InconsistentShear { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::InconsistentShear { millimetres: 0.5 }).code(),
            ),
            VolumeError::OrthogonalStack => {
                codes.push(VolumeRefusal::Volume(VolumeError::OrthogonalStack).code());
            }
            VolumeError::NotOneVolume => {
                codes.push(VolumeRefusal::Volume(VolumeError::NotOneVolume).code());
            }
            VolumeError::InconsistentDimensions => {
                codes.push(VolumeRefusal::Volume(VolumeError::InconsistentDimensions).code());
            }
            VolumeError::InconsistentSpacing => {
                codes.push(VolumeRefusal::Volume(VolumeError::InconsistentSpacing).code());
            }
            VolumeError::UnsupportedVoxelKind { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::UnsupportedVoxelKind {
                    allocated: 16,
                    signed: false,
                })
                .code(),
            ),
            VolumeError::SliceOutOfRange { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::SliceOutOfRange { index: 9, count: 4 }).code(),
            ),
            VolumeError::SliceSizeMismatch { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::SliceSizeMismatch {
                    expected: 8,
                    actual: 4,
                })
                .code(),
            ),
            VolumeError::ModalityDisagreement => {
                codes.push(VolumeRefusal::Volume(VolumeError::ModalityDisagreement).code());
            }
            VolumeError::ModalityLutSequence => {
                codes.push(VolumeRefusal::Volume(VolumeError::ModalityLutSequence).code());
            }
            VolumeError::ResidencyExceeded { .. } => {
                codes.push(
                    VolumeRefusal::Volume(VolumeError::ResidencyExceeded {
                        bytes: 8,
                        budget: 4,
                    })
                    .code(),
                );
            }
            VolumeError::FrameAttributes(_) => codes.push(
                VolumeRefusal::Volume(VolumeError::FrameAttributes(
                    ocelli_pixel::PixelError::InvalidImagePosition,
                ))
                .code(),
            ),
            VolumeError::MissingFrameOfReference => {
                codes.push(VolumeRefusal::Volume(VolumeError::MissingFrameOfReference).code());
            }
            VolumeError::PlaneOutOfRange { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::PlaneOutOfRange {
                    axis: 2,
                    index: 9.0,
                })
                .code(),
            ),
            VolumeError::ObliquePlane => {
                codes.push(VolumeRefusal::Volume(VolumeError::ObliquePlane).code());
            }
            VolumeError::LevelAbsent { .. } => {
                codes.push(VolumeRefusal::Volume(VolumeError::LevelAbsent { index: 2 }).code());
            }
            VolumeError::LevelShape => {
                codes.push(VolumeRefusal::Volume(VolumeError::LevelShape).code());
            }
            VolumeError::BrickNotReady { .. } => codes.push(
                VolumeRefusal::Volume(VolumeError::BrickNotReady { brick: [0, 0, 1] }).code(),
            ),
            VolumeError::SliceNotPresent { .. } => {
                codes.push(VolumeRefusal::Volume(VolumeError::SliceNotPresent { index: 2 }).code())
            }
            VolumeError::BrickCut { .. } => {
                codes.push(
                    VolumeRefusal::Volume(VolumeError::BrickCut { axis: 0, value: 9 }).code(),
                );
            }
            VolumeError::SlabThickness => {
                codes.push(VolumeRefusal::Volume(VolumeError::SlabThickness).code());
            }
            VolumeError::SlabNormal => {
                codes.push(VolumeRefusal::Volume(VolumeError::SlabNormal).code());
            }
            VolumeError::DescriptionMismatch { .. } => {
                // The description row's own 3 by 4 is nonzero, so the
                // constructor answers here and the row joins the table.
                // Checked and not forced, because the panic lints deny a
                // forced construction in a test too.
                if let Ok(dimensions) = ImageDimensions::new(3, 4) {
                    codes.push(
                        VolumeRefusal::Volume(VolumeError::DescriptionMismatch {
                            rows: 4,
                            columns: 3,
                            description: dimensions,
                        })
                        .code(),
                    );
                }
            }
        }
    }

    #[test]
    fn every_refusal_code_the_worker_answers_is_distinct() {
        // The ring event carries the code at bytes 8..12 and the status
        // reply carries the name from the one table, so two features
        // claiming one code would answer a mixed vocabulary to whichever
        // reader arrives second. Every `VolumeRefusal` variant and every
        // `VolumeError` variant stands in this row, the enumeration read
        // through the two matches above, one arm per variant and no
        // wildcard, so a variant missing from the row is a compile error.
        // The documented exception is the level lump's five variants,
        // which share 28 by the naming ruling in `code`'s own comment, so
        // the row counts that lump exactly and refuses any other
        // duplicate.
        let mut codes: Vec<u32> = Vec::new();
        for token in [
            VolumeRefusal::NotStaged,
            VolumeRefusal::Parse,
            VolumeRefusal::Multiframe,
            VolumeRefusal::Attribute,
            VolumeRefusal::UnsupportedSyntax,
            VolumeRefusal::Decode,
            VolumeRefusal::NoCell,
            VolumeRefusal::UnknownResidency,
            VolumeRefusal::WrongResidency,
            VolumeRefusal::DeviceLost,
            VolumeRefusal::PlaneMode,
            VolumeRefusal::Capacity,
            VolumeRefusal::Window,
            VolumeRefusal::NoSample,
            VolumeRefusal::PlaneIncomplete,
            VolumeRefusal::OversizePlane,
            VolumeRefusal::Raster(ocelli_render::RasterError::Length),
            VolumeRefusal::SecondInterpolant,
            VolumeRefusal::TierCUnavailable,
            VolumeRefusal::Graph("the graph refused".to_owned()),
            VolumeRefusal::StackPositions,
            VolumeRefusal::FileWindowIndex,
            VolumeRefusal::DeviceOpen,
            VolumeRefusal::OversizeSurface,
            VolumeRefusal::DeviceScale,
            VolumeRefusal::TierCExtent,
            VolumeRefusal::ViewportRange,
            VolumeRefusal::TableBusy,
            VolumeRefusal::NoSurface,
            VolumeRefusal::TierCNoDevice,
            VolumeRefusal::EmptyExtent,
            VolumeRefusal::NoRenderAttachment,
            VolumeRefusal::NoPresentMode,
            VolumeRefusal::NoAlphaMode,
            VolumeRefusal::SurfaceFormat,
            VolumeRefusal::SurfaceCreate,
            VolumeRefusal::CursorFrameTooLong,
            VolumeRefusal::SlabExtent,
            VolumeRefusal::SlabBudget,
            VolumeRefusal::SlabBlend,
            VolumeRefusal::SlabCapacity,
            VolumeRefusal::SlabIncomplete,
            VolumeRefusal::SlabProbe,
            VolumeRefusal::RemoteIdentity,
            VolumeRefusal::FusionActive,
            VolumeRefusal::FusionFrame,
            VolumeRefusal::FusionStale,
            VolumeRefusal::FusionControls,
            VolumeRefusal::FusionNotPresented,
            VolumeRefusal::FusionUnavailable,
            VolumeRefusal::FusionBudget,
            VolumeRefusal::RemoteStageBudget,
            VolumeRefusal::RayCamera,
            VolumeRefusal::RayCapacity,
            VolumeRefusal::RayVoxel,
            VolumeRefusal::RayNotPresented,
            VolumeRefusal::RayAppearance,
            VolumeRefusal::RayClipCount,
            VolumeRefusal::RayClipNotFinite,
            VolumeRefusal::RayClipZeroNormal,
        ] {
            push_outer_code(&mut codes, &token);
        }
        for token in [
            VolumeError::TooFewSlices,
            VolumeError::DuplicatePosition { at: 4.0 },
            VolumeError::NonUniformSpacing {
                median: 1.0,
                worst: 2.0,
                index: 3,
            },
            VolumeError::ShearedVolume { cosine: 0.5 },
            VolumeError::InconsistentShear { millimetres: 0.5 },
            VolumeError::OrthogonalStack,
            VolumeError::NotOneVolume,
            VolumeError::InconsistentDimensions,
            VolumeError::InconsistentSpacing,
            VolumeError::UnsupportedVoxelKind {
                allocated: 16,
                signed: false,
            },
            VolumeError::SliceOutOfRange { index: 9, count: 4 },
            VolumeError::SliceSizeMismatch {
                expected: 8,
                actual: 4,
            },
            VolumeError::ModalityDisagreement,
            VolumeError::ModalityLutSequence,
            VolumeError::ResidencyExceeded {
                bytes: 8,
                budget: 4,
            },
            VolumeError::FrameAttributes(ocelli_pixel::PixelError::InvalidImagePosition),
            VolumeError::MissingFrameOfReference,
            VolumeError::PlaneOutOfRange {
                axis: 2,
                index: 9.0,
            },
            VolumeError::ObliquePlane,
            VolumeError::LevelAbsent { index: 2 },
            VolumeError::LevelShape,
            VolumeError::BrickNotReady { brick: [0, 0, 1] },
            VolumeError::SliceNotPresent { index: 2 },
            VolumeError::BrickCut { axis: 0, value: 9 },
            VolumeError::SlabThickness,
            VolumeError::SlabNormal,
        ] {
            push_inner_code(&mut codes, &token);
        }
        // The description row's own 3 by 4 is nonzero, so the constructor
        // answers here and the row joins the table. Checked and not forced,
        // because the panic lints deny a forced construction in a test too,
        // and the arm in `push_inner_code` carries the same check to stay
        // total for every caller.
        if let Ok(dimensions) = ImageDimensions::new(3, 4) {
            push_inner_code(
                &mut codes,
                &VolumeError::DescriptionMismatch {
                    rows: 4,
                    columns: 3,
                    description: dimensions,
                },
            );
        }
        assert!(
            codes.iter().all(|code| *code != 0),
            "no refusal answers the drawn call's 0"
        );
        let lump = codes.iter().filter(|code| **code == 28).count();
        assert_eq!(
            lump, 5,
            "the level lump's five variants share 28 and nothing else does"
        );
        codes.retain(|code| *code != 28);
        let distinct = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(
            codes.len(),
            distinct,
            "every other code the volume worker can answer is distinct"
        );
    }

    #[test]
    fn tier_c_refuses_a_slab_by_name_and_keeps_the_plane() {
        // AC11 and Q2. A tier C cell holds no device image, so a thickness
        // above 0 refuses tier-c-unavailable on every blend, the plane
        // stays, and the counter never moves. A thickness of 0 answers
        // the tier check's own refusal, because the tier check runs
        // first, the plan's admission order, D1's ruling, and it never
        // draws the plane.
        reset();
        for k in 0..3_u32 {
            stage_slice(
                25,
                k,
                &SliceSpec {
                    instance: k,
                    ipp: [0.0, 0.0, f64::from(k) * 10.0],
                    rows: 3,
                    columns: 4,
                    pixel: ac1_pixels(k),
                    ..SliceSpec::default()
                },
            );
        }
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(25, 0);
        assert_ne!(handle, 0);
        assert_eq!(volume_plane(handle, 0, 2, 2.0, 0.0, 0.0), 1);
        let held_before = cell_held_image(0);
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 0), 0);
        assert_eq!(volume_refusal_code(), 41, "tier-c-unavailable");
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 3), 0);
        assert_eq!(volume_refusal_code(), 41, "every blend, Q2");
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 4), 0);
        assert_eq!(
            volume_refusal_code(),
            41,
            "the cell check runs before the blend's own, the admission order"
        );
        assert_eq!(
            cell_held_image(0).samples,
            held_before.samples,
            "the plane stays beside every refusal"
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            0,
            "tier C computes no grid"
        );
        // A thickness of 0 on the tier C cell answers the tier check's
        // own refusal, the plan's admission order, D1's ruling: the tier
        // check runs first, so thickness 0 never reaches the thickness
        // check on this cell, and it never draws the plane.
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 0.0, 0), 0);
        assert_eq!(volume_refusal_code(), 41, "the tier check runs first");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            0,
            "thickness 0 computes no grid on tier C"
        );
    }

    #[test]
    fn the_slab_byte_rule_refuses_before_the_grid_is_computed() {
        // AC12's counter row and AC16's worker half. The budget seam puts
        // the two-cell row's arithmetic on the worker's own path: cell 2's
        // request counts 7, whose request is above the small budget's
        // room, so the refusal lands before slab_samples and the counter
        // never moves. The budget is one mask row set plus five counts,
        // 768 + 5 * 1,056 = 6,048 bytes, the ruled terms of row 2. An
        // admitted request moves it exactly once, and a blend change and
        // a window change on the held slab never move it again.
        reset();
        let handle = slab_residency(94, 9, 1.0);
        with_worker(|worker| {
            worker.set_slab_max_tex_3d(7);
            let row_set = slab_row_bytes(4) * u64::from(3_u32);
            let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
            worker.set_slab_host_budget(row_set + 5 * per_count);
        });
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget's code");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            0,
            "a ceiling refusal computes no grid"
        );
        with_worker(|worker| worker.set_slab_host_budget(SLAB_HOST_BYTES));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the admitted request computed one grid"
        );
        // The blend change rides the same request: no admission, no grid.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 1), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "a blend change never re-runs the grid"
        );
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 1), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "equal arguments stage nothing"
        );
        // A window change on a slab cell is a uniform update, never a
        // re-grid.
        assert_eq!(volume_window(handle, 0, 40.0, 400.0, 0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "a window change never re-runs the grid"
        );
        // A different thickness re-admits and computes a new grid.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 4.0, 1), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            2,
            "a new thickness computes a new grid"
        );
    }

    #[test]
    fn the_slab_thickness_and_blend_refusals_run_before_any_grid() {
        // AC14's worker rows, ruling D3. A GPU-shaped cell sends a
        // non-finite, negative, 0 and negative-zero thickness and blend 4,
        // each refusal names its own code, and the counter never moves.
        // Removing the admission's thickness check turns the 0.0 and
        // -0.0 parts red, because they fall through to a one-sample slab
        // draw, and widening the blend check turns the blend parts red,
        // because blend 4 admits and computes a grid. The non-finite and
        // negative parts keep their code under that mutation too, backed
        // by `slab_sample_count`'s own guard, so the depth is real.
        reset();
        let handle = slab_residency(96, 9, 1.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        for thickness in [f64::NAN, f64::INFINITY, -1.0, 0.0, -0.0] {
            assert_eq!(
                volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, thickness, 0),
                0,
                "thickness {thickness} refuses"
            );
            assert_eq!(volume_refusal_code(), 60, "slab-thickness");
            assert_eq!(
                with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
                0,
                "a thickness refusal computes no grid"
            );
        }
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 4), 0);
        assert_eq!(volume_refusal_code(), 64, "slab-blend");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            0,
            "a blend refusal computes no grid"
        );
        // The same cell admits above 0 under the wire codes, and blend 4
        // refuses again on the held slab, where the blend-change path
        // never takes it.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the admitted request computed one grid"
        );
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 4), 0);
        assert_eq!(
            volume_refusal_code(),
            64,
            "blend 4 refuses on the held slab too"
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the blend refusal never re-runs the grid"
        );
    }

    #[test]
    fn the_refusal_record_carries_the_requested_frames_maximum() {
        // Ruling D2, and D1 and S1's lead ruling after slice 3b review
        // pass 6: the refusal reply carries the requested frame's maximum
        // in its own field, the value the refusal record names, and that
        // value is never written into the cell. The AC21 fixture, dims
        // [4, 3, 5] and step 1.6, PS3.3 C.7.6.2.1-1: the slab drawn at
        // sagittal index 2 leaves the held state's maximum at 5.0, the
        // computed 3.2 raised by the clamp on the shown maximum, D1's
        // lead ruling after slice 3b review pass 4, to the thickness the
        // cell holds, because a request equal to the held one
        // short-circuits and admits. Then a request at index 0, whose
        // reach is 0, refuses slab-incomplete. The refusal's own field
        // names the requested frame: at index 0 the reach folds the steps
        // to 0 and the thickness to 0.0, and the clamp does not apply,
        // the requested frame differing bitwise from the held one, so
        // only an equal request would short-circuit and the field names
        // 0.0. The cell carries no copy: the facts record computes its
        // maximum at read from the current state, so it keeps the held
        // frame's 5.0 across the refusal. The row goes red when the
        // refusal stops naming the requested frame, when its value is
        // written into the cell, or when the read stops computing from
        // the state.
        reset();
        let handle = slab_residency(97, 5, 1.6);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 0), 1);
        let record = volume_facts(0);
        assert_eq!(record.len(), 64, "the drawn record's length");
        let maximum = |record: &[u8]| {
            f64::from_le_bytes(
                record
                    .get(56..64)
                    .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                    .unwrap_or([0; 8]),
            )
        };
        assert_eq!(
            maximum(&record).to_bits(),
            5.0_f64.to_bits(),
            "the drawn record's read carries the held frame's maximum, \
             clamped to the held 5.0"
        );
        assert_eq!(volume_slab(handle, 0, 2, 0.0, 0.0, 0.0, 5.0, 0), 0);
        assert_eq!(volume_refusal_code(), 66, "slab-incomplete");
        assert_eq!(
            volume_refusal_max(),
            Some(0.0),
            "the refusal's own field names the requested frame's own \
             maximum, unclamped at another frame"
        );
        let record = volume_facts(0);
        assert_eq!(
            maximum(&record).to_bits(),
            5.0_f64.to_bits(),
            "the record computes at read: it keeps the held frame's \
             clamped maximum, the refusal writing nothing into the cell"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(5.0)),
            "the cell's read computes the held state's maximum"
        );
        // D2's property at the requested frame, through the helper: at
        // index 0 the maximum is 0.0, no step admits there, so the
        // request at the maximum is the count-one thickness, 0.8 at the
        // fixture's 1.6 mm step, half a control step, and it admits, and
        // one control step above, 3.2 at that step, counts one step past
        // the 0 reach and refuses slab-incomplete.
        the_maximum_admits_and_a_step_above_refuses(handle, 2, 0.0, 0.0, 3.2, 0.8, 66);
    }

    /// D1 and S1's lead ruling after slice 3b review pass 6, the row the
    /// review's probe drove: a refusal at another frame leaves nothing in
    /// the cell, so the reads keep naming the held frame's clamped
    /// maximum and the property holds there. The AC21 fixture, dims
    /// [4, 3, 5] and step 1.6, PS3.3 C.7.6.2.1-1: the slab drawn at
    /// sagittal index 2 holds 96 * 3 = 288 stamp and image bytes each,
    /// and the request at sagittal index 0, whose reach is 0, refuses
    /// slab-incomplete and writes nothing. The reads compute at the held
    /// frame: the held sum 288 + 288 = 576 bytes, the clone 288, the
    /// computed thickness at one step 3.2, raised by the clamp to the
    /// held 5.0 because a request equal to the held one short-circuits
    /// and admits. Under the withdrawn cache the record named 0.0 after
    /// the refusal, a maximum below its own held thickness, and a
    /// request one control step above it admitted.
    #[test]
    fn after_a_refusal_at_another_frame_the_read_names_the_held_frame() {
        reset();
        let handle = slab_residency(136, 5, 1.6);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 0), 1);
        assert_eq!(volume_slab(handle, 0, 2, 0.0, 0.0, 0.0, 5.0, 0), 0);
        assert_eq!(volume_refusal_code(), 66, "slab-incomplete");
        let record = volume_slab_facts(0);
        assert_eq!(record.len(), 96, "the held slab's record answers");
        let maximum = f64::from_le_bytes(
            record
                .get(56..64)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert_eq!(
            maximum.to_bits(),
            5.0_f64.to_bits(),
            "the slab facts read names the held frame's clamped maximum"
        );
        the_maximum_admits_and_a_step_above_refuses(handle, 2, 2.0, 5.0, 5.0 + 3.2, 0.8, 66);
    }

    /// S1's lead ruling after slice 3b review pass 7: the refusal maximum
    /// has exactly `last_refusal`'s lifetime, set by a slab refusal whose
    /// frame resolved and cleared by any other refusal and by any admitted
    /// request. The AC21 fixture, dims [4, 3, 5] and step 1.6, PS3.3
    /// C.7.6.2.1-1: the slab drawn at sagittal index 2 holds 96 * 3 = 288
    /// stamp and image bytes each, and the request at sagittal index 0,
    /// whose reach is 0, refuses slab-incomplete and names the requested
    /// frame's own maximum 0.0, the steps folding to 0 there. A following
    /// plane request at mode 9 refuses plane-mode, code 33, and the
    /// maximum clears with the refusal code, so the read answers none.
    #[test]
    fn after_a_plane_refusal_the_slab_refusal_maximum_reads_none() {
        reset();
        let handle = slab_residency(141, 5, 1.6);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_slab(handle, 0, 2, 2.0, 0.0, 0.0, 5.0, 0), 1);
        assert_eq!(volume_slab(handle, 0, 2, 0.0, 0.0, 0.0, 5.0, 0), 0);
        assert_eq!(volume_refusal_code(), 66, "slab-incomplete");
        assert_eq!(
            volume_refusal_max(),
            Some(0.0),
            "the slab refusal whose frame resolved sets its own maximum"
        );
        assert_eq!(volume_plane(handle, 0, 9, 0.0, 0.0, 0.0), 0);
        assert_eq!(volume_refusal_code(), 33, "plane-mode");
        assert_eq!(
            volume_refusal_max(),
            None,
            "the plane refusal clears the record, the maximum sharing \
             `last_refusal`'s lifetime"
        );
    }

    /// The two thin slabs the frame test's three rows decide against, the
    /// zero-ceiling row's state: the 4 by 3, step 1.0 volume with 9
    /// slices, PS3.3 C.7.6.2.1-1, the budget 2,200 bytes, both cells
    /// holding a count-1 slab at axial index 4, the held sum 192 + 192 =
    /// 384 bytes. One count costs 12 * 24 + 768 = 1,056 bytes, the mask
    /// row set is 768, and one count's stamp and retained image are 96
    /// bytes each, so any further request's room is 2,200 - 384 - 96 =
    /// 1,720 bytes and its ceiling floor((1,720 - 768) / 1,056) = 0.
    fn two_thin_slab_cells(series: u32) -> u32 {
        reset();
        let handle = slab_residency(series, 9, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
        });
        assert_ne!(volume_construct(series, 1), 0, "cell 1 links");
        with_worker(|worker| worker.set_slab_host_budget(2_200));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 0.5, 0), 1);
        assert_eq!(volume_slab(handle, 1, 1, 4.0, 0.0, 0.0, 0.5, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 384, "the two count-1 slabs' own held cost");
        });
        handle
    }

    /// S2's lead ruling after slice 3b review pass 6, the mode row: the
    /// clamp applies only when the requested frame bitwise equals the
    /// held one, the frame test's own comparison, so a request differing
    /// only in mode refuses with the requested frame's own maximum, and
    /// the held 0.5 never clamps it. The request names the acquired plane
    /// at the held frame's own index, so the mode wire code is the only
    /// term that differs and the resolved frame is the same physical one.
    /// The shared state leaves any further request a zero ceiling, so the
    /// requested frame's own maximum is the zero-ceiling return at the
    /// clamp's input, 0.0, and the count-one request's zero steps are
    /// inside the acquired index's reach, min(4, 8 - 4) = 4, so the
    /// refusal is slab-budget. With the mode comparison dropped the
    /// clamp's input is the held 0.5 and the zero-ceiling return names
    /// 0.5, red against the pin.
    #[test]
    fn the_frame_test_pins_the_mode_term() {
        let handle = two_thin_slab_cells(137);
        assert_eq!(volume_slab(handle, 0, 0, 4.0, 0.0, 0.0, 0.5, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            volume_refusal_max(),
            Some(0.0),
            "a mode-only difference refuses unclamped"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(0.5)),
            "the refusal leaves the held state standing"
        );
    }

    /// S2's lead ruling after slice 3b review pass 6, the horizontal row:
    /// a named request whose horizontal angle differs names the same
    /// physical frame but is not bitwise the held one, so it does not
    /// short-circuit and its refusal is unclamped, 0.0 at the shared
    /// state's zero ceiling. With the horizontal comparison dropped the
    /// clamp's input is the held 0.5 and the zero-ceiling return names
    /// 0.5, red against the pin.
    #[test]
    fn the_frame_test_pins_the_horizontal_term() {
        let handle = two_thin_slab_cells(139);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.5, 0.0, 0.5, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            volume_refusal_max(),
            Some(0.0),
            "a horizontal-only difference refuses unclamped"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(0.5)),
            "the refusal leaves the held state standing"
        );
    }

    /// S2's lead ruling after slice 3b review pass 6, the vertical row:
    /// the horizontal row's own shape with the vertical angle differing,
    /// the same unclamped 0.0 and the same red under the dropped
    /// comparison.
    #[test]
    fn the_frame_test_pins_the_vertical_term() {
        let handle = two_thin_slab_cells(140);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.5, 0.5, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            volume_refusal_max(),
            Some(0.0),
            "a vertical-only difference refuses unclamped"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(0.5)),
            "the refusal leaves the held state standing"
        );
    }

    #[test]
    fn the_clone_term_survives_the_plane_request() {
        // Ruling D5. A slab, plane, slab sequence on one cell charges the
        // real peak: the graph's slab binding survives the plane request,
        // so the second slab's admission charges the clone of the staged
        // stamp. The budget is count 7's request plus count 7's own
        // stamp, 8,160 + 672 - 1 = 8,831 bytes, so the first slab admits
        // and the second, whose peak is the request plus the clone,
        // refuses slab-budget one byte over. The row goes red when the
        // clone term reads worker state the plane request clears. The
        // plane request's draw on a GPU cell is the wasm32 glue's, so the
        // host row drives the sequence at the state the plane path's
        // success arm leaves behind: the held slab's worker state clears
        // and the staged stamp stays, which is the preservation the fix
        // requires.
        reset();
        let handle = slab_residency(98, 9, 1.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        let row_set = slab_row_bytes(4) * u64::from(3_u32);
        let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
        let stamp = u64::from(4_u32) * u64::from(3_u32) * 7 * SLAB_STAMP_SAMPLE_BYTES;
        with_worker(|worker| worker.set_slab_host_budget(7 * per_count + row_set + stamp - 1));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the first slab admits"
        );
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            assert!(cell.slab.is_some(), "the first slab is held");
            assert!(cell.slab_stamp.is_some(), "the staged stamp is held");
            // The plane path's success arm on a GPU cell, plane_draw:
            // the surface moves back to the plane row and the held
            // slab's worker state clears, while the graph's binding and
            // the staged stamp stay.
            cell.slab = None;
        });
        // The same request again: the admission charges the staged
        // stamp's clone, 672 bytes, and the peak exceeds the budget.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the charged re-request computes no grid"
        );
        // The same term in the plane draw's reported maximum, ruling D5:
        // the ceiling folds to 6 under the clone term, S 2, so the
        // maximum is 4.0 at the fixture's 1.0 step, PS3.3 C.7.6.2.1-1.
        // Without the term the ceiling is 7 and the maximum 6.0, which is
        // the mutation the row kills.
        let maximum = with_worker(|worker| {
            let id = u64::from(handle);
            let Some(residency) = worker.residencies.iter().find(|r| r.id == id) else {
                unreachable!("the fixture handle names a residency");
            };
            let request = mapped_request(residency, 1, 4.0, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the axial request resolves: {r:?}"));
            slab_shown_max(
                &residency.volume,
                PlaneName::Axial,
                request,
                7,
                0,
                stamp,
                7 * per_count + row_set + stamp - 1,
                // The clamp's input is 0: the row decides against a cell
                // that holds no slab, so no request names a frame the
                // cell's held slab covers.
                0.0,
            )
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        assert_eq!(
            maximum.to_bits(),
            4.0_f64.to_bits(),
            "the plane draw's maximum charges the clone term"
        );
    }

    /// The state a GPU-shaped cell's held plane stands in for, the camera
    /// row's fixture: the request and the held plane carry the named
    /// frame, the state `held_surface_camera` reads. The camera row reads
    /// no facts record and drives no draw, so the stand-in stops there.
    /// The amendment 2 rows drive the real draw and commit instead, D4's
    /// lead ruling after slice 4 review pass 1, through
    /// [`draw_and_commit_plane`].
    fn held_named_plane_state(handle: u32, mode: u32, index: f64) {
        let name = match mode {
            1 => PlaneName::Axial,
            2 => PlaneName::Sagittal,
            3 => PlaneName::Coronal,
            _ => unreachable!("the rows drive the named planes only"),
        };
        let (request, geometry, image, background) = with_worker(|worker| {
            let id = u64::from(handle);
            let residency = worker
                .residencies
                .iter()
                .find(|residency| residency.id == id)
                .unwrap_or_else(|| unreachable!("the fixture handle names a residency"));
            let request = mapped_request(residency, mode, index, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the named request resolves: {r:?}"));
            let (geometry, image, background) = resolve_plane(&residency.volume, name, request)
                .unwrap_or_else(|r| unreachable!("the named plane resolves: {r:?}"));
            (request, geometry, image, background)
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            cell.request = Some(request);
            cell.held = Some(CellPlane {
                geometry,
                image,
                background,
                stamp: PlaneStamp::new(mode, index, 0.0, 0.0),
            });
            // The camera row reads the plane cell's fit, the state the
            // draw's success arm leaves: the held slab's worker state
            // clears, the surface back on the plane row.
            cell.slab = None;
        });
    }

    /// The cursor rows' plane leg, the real host path the wasm32 glue's
    /// `show_plane` runs without its GPU half: the draw's own
    /// `prepare_plane_draw`, then the success arm's own
    /// `commit_plane_drawn` with `drew` false, because no record exists
    /// to take and no event lands on the host. Only the GPU half, the
    /// graph's draw order and its blit, needs a device, D4's lead ruling
    /// after slice 4 review pass 1. The commit lands the cell state a
    /// drawn plane leaves, never state built by hand.
    fn draw_plane_leg(handle: u32, mode: u32, index: f64) {
        with_worker(|worker| {
            let prep = worker
                .prepare_plane_draw(handle, 0, mode, index, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the named draw prepares: {r:?}"));
            worker
                .commit_plane_drawn(
                    0,
                    u64::from(handle),
                    prep.cell_index,
                    prep.request,
                    prep.cell_plane,
                    prep.facts,
                    false,
                    0,
                )
                .unwrap_or_else(|(r, _)| unreachable!("the drawn plane commits: {r:?}"));
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
    }

    /// The amendment 2 rows' plane draw, the real path the wasm32 glue's
    /// `show_plane` runs, on the host: the request and the plane resolve
    /// through the draw's own functions, the graph half runs the draw's
    /// own order (`set_voi` when the cell's chain is stale, the fitted
    /// camera, `show_ortho`, one tick), and the success arm's own commit,
    /// `commit_plane_drawn`, lands the cell state, D4's lead ruling after
    /// slice 4 review pass 1, never state built by hand. The glue's blit
    /// and the tick's record are the halves no host row can run, so the
    /// row passes the commit `drew` false: no record exists to take, and
    /// no event lands on the host.
    fn draw_and_commit_plane(
        graph: &mut RenderGraph,
        context: &GpuContext,
        adapter: &ResolvedAdapter,
        plane_row: ViewportId,
        handle: u32,
        mode: u32,
        index: f64,
    ) {
        // S1's lead ruling after slice 4 review pass 2: the rows consume
        // the prepare half the dispatch consumes, the `needs_chain` read
        // and the camera included, and drive the draw order through the
        // one host-compiled function the wasm32 glue calls.
        let prep = with_worker(|worker| {
            worker
                .prepare_plane_draw(handle, 0, mode, index, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the named draw prepares: {r:?}"))
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        let stamp = prep.cell_plane.stamp;
        let presented = draw_plane_order(
            graph,
            context,
            adapter,
            plane_row,
            &prep.cell_plane.image,
            prep.cell_plane.background,
            prep.needs_chain.then(|| {
                prep.chain
                    .as_ref()
                    .unwrap_or_else(|| unreachable!("a gpu cell's prepare built its chain"))
            }),
            prep.camera,
            prep.dpr,
            0,
            stamp,
        )
        .unwrap_or_else(|error| unreachable!("the plane draw draws: {error:?}"));
        assert!(presented, "the plane draw ticks");
        let facts = prep.facts;
        let request = prep.request;
        let cell_plane = prep.cell_plane;
        with_worker(|worker| {
            worker
                .commit_plane_drawn(
                    0,
                    u64::from(handle),
                    0,
                    request,
                    cell_plane,
                    facts,
                    false,
                    0,
                )
                .unwrap_or_else(|r| unreachable!("the draw's commit lands: {r:?}"));
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
    }

    /// The f64 at `offset` in one facts record, the rows' read of the
    /// trailing maximum at 56..64.
    fn facts_f64(record: &[u8], offset: usize) -> f64 {
        f64::from_le_bytes(
            record
                .get(offset..offset + 8)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        )
    }

    /// S1's amendment to slice 4, pass 2's ruling on the pass 3a D5
    /// fixture, read through the current rule the pass 4 to pass 7
    /// rulings settled: the shown maximum is computed on every read and
    /// the plane path's stamp preservation and clone term are what it
    /// prices. A slab admits, then the real plane draw runs, D4's lead
    /// ruling after slice 4 review pass 1: the row opens a device,
    /// registers the plane row at the plane's own 4 by 3 extent, drives
    /// the draw's own order and the success arm's own commit, and the
    /// facts record's trailing maximum at bytes 56..64 is 4.0 mm. The
    /// same slab sent again refuses slab-budget, code 63, and an admitted
    /// request then clears the refusal maximum, the slice 3b pass 8
    /// review's N3. The fixture is the D5 row's: 4 by 3 axial at the
    /// 1.0 mm step, 9 slices, PS3.3 C.7.6.2.1-1, `max_tex_3d` 7, the
    /// budget 9,216 bytes, chosen so the read's clone term moves the
    /// step. Count 7's request is 7 * 1,056 + 768 = 8,160 bytes and
    /// admits: the room 9,216 - 768 = 8,448 buys 8 counts, capped at
    /// `max_tex_3d` 7. After the plane draw the cell's held cost is the
    /// staged stamp alone, 4 * 3 * 7 * 8 = 672 bytes, and the next
    /// request's clone is the same 672: the room is 9,216 - 672 - 672 =
    /// 7,872, which buys (7,872 - 768) / 1,056 = 6 counts, S (6 - 1) / 2
    /// = 2, and the thickness 2 * 2 * 1.0 = 4.0 mm, PS3.3 C.7.6.2 Table
    /// C.7-10 and C.7.6.2.1-1. With the read's clone term dropped the
    /// room is 9,216 - 672 = 8,544, which buys (8,544 - 768) / 1,056 = 7
    /// counts, S 3, and the maximum 6.0, red, which is the mutation the
    /// row kills, and the real commit clearing the preserved stamp prices
    /// the same 6.0, red the same way. The same slab sent again refuses
    /// slab-budget, code 63, the admission's own clone term charging the
    /// same 672 into a 6-count ceiling the 7-count request exceeds. An
    /// admitted request then clears the refusal maximum, the slice 3b
    /// pass 8 review's N3. The count-3 request at 2.0 mm asks 3 * 1,056 +
    /// 768 = 3,936 bytes, inside the 6-count ceiling, and admits.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_slab_then_a_plane_names_the_current_maximum_and_the_same_slab_refuses() {
        reset();
        let handle = slab_residency(148, 9, 1.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        let row_set = slab_row_bytes(4) * u64::from(3_u32);
        let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
        with_worker(|worker| worker.set_slab_host_budget(8 * per_count + row_set));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        let plane_row = require_row(
            register_volume_row(&mut graph, &context, &adapter, (4, 3)),
            "the plane row registration was refused",
        );
        draw_and_commit_plane(&mut graph, &context, &adapter, plane_row, handle, 1, 4.0);
        let record = with_worker(|worker| worker.facts(0))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(record.len(), 64, "the fixed record's length");
        assert_eq!(
            facts_f64(&record, 56).to_bits(),
            4.0_f64.to_bits(),
            "the facts record's maximum prices the preserved stamp and \
             the clone term"
        );
        // The same slab sent again: the peak charges the staged stamp's
        // clone, 672 bytes, and refuses slab-budget, code 63.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        // An admitted request clears the refusal maximum, S1's ruling
        // after slice 3b review pass 7: the record shares one lifetime
        // with the refusal code.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 2.0, 0), 1);
        assert_eq!(
            volume_refusal_max(),
            None,
            "an admitted request clears the refusal maximum"
        );
    }

    /// S4's lead ruling after slice 4 review pass 2, replacing the
    /// sagittal row pass 5's D1 case added: a frame other than the held
    /// one still reads the requested frame's own maximum and the plane
    /// path's maximum still follows the still index, and the row now goes
    /// red when the real plane commit clears the preserved stamp, which
    /// the sagittal reads alone could not show, their reach-capped
    /// maxima pricing no count. The row opens a device and drives the
    /// planes' own draws and the success arm's own commit through the
    /// prepare half and the draw order the dispatch runs.
    ///
    /// The hand values. The fixture is 4 columns at 1.6 mm, 3 rows at
    /// 0.8 mm and 9 slices at 1.0 mm, PS3.3 C.7.6.2 Table C.7-10 and
    /// C.7.6.2.1-1. The budget is 11,160 bytes. The sagittal planes draw
    /// first, the cell holding no slab: the sagittal plane, 3 by 9, costs
    /// 27 pixels * 24 bytes + 9 * 256 bytes of rows = 2,952 bytes per
    /// count, so (11,160 - 2,304) / 2,952 = 3 counts, S (3 - 1) / 2 = 1,
    /// capped by the reach min(2, 4 - 1 - 2) = 1, and the thickness at
    /// index 2 is 2 * 1 * 1.6 = 3.2 mm, the sagittal step being the x
    /// spacing. At index 0 the reach is 0, so the thickness is 0.0. The
    /// axial slab at index 4.0 and 4.0 mm then folds 2 steps and stages
    /// count 2 * 2 + 1 = 5, its stamp pricing 4 * 3 * 5 * 8 = 480 bytes,
    /// and the admission's own ceiling, (11,160 - 768) / 1,056 = 9 counts
    /// of the axial per-count 12 * 24 + 3 * 256 = 1,056 bytes, admits it.
    /// The axial plane at index 4 then commits, and its read prices the
    /// preserved stamp, 480 bytes, and its clone, the same 480: the room
    /// is 11,160 - 960 = 10,200, so (10,200 - 768) / 1,056 = 8 counts,
    /// S (8 - 1) / 2 = 3, under the reach min(4, 9 - 1 - 4) = 4, and the
    /// thickness is 2 * 3 * 1.0 = 6.0 mm. When the commit clears the
    /// stamp, the room is the whole 11,160 and the read buys (11,160 -
    /// 768) / 1,056 = 9 counts, S 4, 8.0 mm, red.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn sagittal_planes_read_their_frames_and_the_stamp_prices_the_axial_read() {
        reset();
        let handle = slab_residency(149, 9, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(11_160));
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // Each plane draws on the row its own extent registers.
        let sagittal_row = require_row(
            register_volume_row(&mut graph, &context, &adapter, (3, 9)),
            "the sagittal row registration was refused",
        );
        let axial_row = require_row(
            register_volume_row(&mut graph, &context, &adapter, (4, 3)),
            "the axial row registration was refused",
        );
        draw_and_commit_plane(&mut graph, &context, &adapter, sagittal_row, handle, 2, 2.0);
        let record = with_worker(|worker| worker.facts(0))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(record.len(), 64, "the fixed record's length");
        assert_eq!(
            facts_f64(&record, 56).to_bits(),
            3.2_f64.to_bits(),
            "the sagittal plane's maximum folds the index 2 reach"
        );
        draw_and_commit_plane(&mut graph, &context, &adapter, sagittal_row, handle, 2, 0.0);
        let record = with_worker(|worker| worker.facts(0))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(
            facts_f64(&record, 56).to_bits(),
            0.0_f64.to_bits(),
            "the sagittal plane's maximum at index 0 is the 0-reach fold"
        );
        // The axial slab admits, then the axial plane commits beside it.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 4.0, 0), 1);
        draw_and_commit_plane(&mut graph, &context, &adapter, axial_row, handle, 1, 4.0);
        let record = with_worker(|worker| worker.facts(0))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(
            facts_f64(&record, 56).to_bits(),
            6.0_f64.to_bits(),
            "the axial plane's maximum prices the preserved stamp's \
             clone, 3 counts of room bought past it"
        );
    }

    /// S4's lead ruling after slice 4 review pass 2, the `is_cpu` gate's
    /// own row: on a GPU cell the commit's frame decision takes the GPU
    /// branch, the event naming the identity the graph holds, never the
    /// request the commit carries, D2's lead ruling after slice D review
    /// pass 9. The row opens a device, draws the axial plane at index 4.0
    /// through the prepare half and the draw order the dispatch runs, the
    /// tick's record landing under the draw's nonce, then drives the
    /// success arm's own commit with drew true and a request naming index
    /// 2.0, the state a skipped `show_ortho` with the tick kept leaves.
    /// The event names 4.0. Red with the gate forced true, the commit
    /// then naming the request's 2.0.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_gpu_cell_s_commit_names_the_graph_s_held_plane_never_the_request() {
        reset();
        let handle = slab_residency(157, 9, 1.0);
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        let plane_row = require_row(
            register_volume_row(&mut graph, &context, &adapter, (4, 3)),
            "the plane row registration was refused",
        );
        draw_and_commit_plane(&mut graph, &context, &adapter, plane_row, handle, 1, 4.0);
        drained_events();
        // The commit the success arm runs on a request the graph never
        // staged: the tick's record answers the draw's nonce, so the GPU
        // branch reads the graph's held plane.
        with_worker(|worker| {
            let residency = worker
                .residencies
                .iter()
                .find(|residency| residency.id == u64::from(handle))
                .unwrap_or_else(|| unreachable!("the fixture handle names a residency"));
            let request = mapped_request(residency, 1, 2.0, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the named request resolves: {r:?}"));
            let (geometry, image, background) =
                resolve_plane(&residency.volume, PlaneName::Axial, request)
                    .unwrap_or_else(|r| unreachable!("the named plane resolves: {r:?}"));
            let facts = plane_facts(u64::from(handle), 0, &geometry, &image, None);
            worker
                .commit_plane_drawn(
                    0,
                    u64::from(handle),
                    0,
                    request,
                    CellPlane {
                        geometry,
                        image,
                        background,
                        stamp: PlaneStamp::new(1, 2.0, 0.0, 0.0),
                    },
                    facts,
                    true,
                    0,
                )
                .unwrap_or_else(|r| unreachable!("the commit lands: {r:?}"));
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        let events = drained_events();
        assert_eq!(events.len(), 1, "the drawn frame lands its one event");
        assert_eq!(
            event(&events, 0).0,
            ocelli_viewport::boundary::KIND_PRESENTED,
            "the presented kind"
        );
        let index = f64::from_le_bytes(payload_bytes::<8>(&event(&events, 0).2, 12));
        assert_eq!(
            index.to_bits(),
            4.0_f64.to_bits(),
            "the event names the graph's held plane's index, never the \
             request's 2.0"
        );
    }

    /// S3's lead ruling after slice 4 review pass 1: the slab facts
    /// record's drawn still index is the graph's held stamp's own, read
    /// off the slab row, never the request the worker holds. The row
    /// stages a real slab whose stamp names index 2.0 while the worker's
    /// request names 4.0, the state a re-show or a stale request leaves,
    /// and the record the real read builds names 2.0. Red when the read
    /// reads the request, the rule before the ruling. The graph's stamp
    /// is what `show_slab` stored beside the textures, the identity
    /// `SlabTag`'s private fields make unforgeable, and the read's
    /// fallback, the request's index when the graph names no stamp, is
    /// the recovery window's rule, pinned by the host rows that read
    /// through the export.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_slab_facts_index_reads_the_graph_s_held_stamp() {
        reset();
        let handle = slab_residency(154, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        let slab_row = require(
            crate::volume::register_volume_slab_row(&mut graph, &context).ok(),
            "the slab row registration was refused",
        );
        // One 1 by 1 slab of 5 samples at the 1.0 mm step, staged at a
        // stamp whose index is 2.0, not the request's 4.0: the staged span
        // is (5 - 1) * 1.0 = 4.0 mm, PS3.3 C.7.6.2 Table C.7-10.
        let image = SlabImage {
            width: 1,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 5,
            samples: vec![PlaneSample::Present(100.0); 5],
        };
        let staged = PlaneStamp::new(1, 2.0, 0.0, 0.0);
        assert!(
            graph
                .show_slab(
                    &context,
                    &adapter,
                    slab_row,
                    &image,
                    BlendMode::Average,
                    Some(staged),
                )
                .is_ok(),
            "the slab stages at the stamp the row names"
        );
        // The real read the export runs, the graph's held stamp feeding
        // the record's index field.
        let drawn_index = graph.held_slab(slab_row).map(|tag| tag.plane().index());
        assert_eq!(drawn_index, Some(2.0), "the graph holds the staged stamp");
        let record = with_worker(|worker| worker.slab_facts(0, drawn_index))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(record.len(), 96, "the fixed slab facts record's length");
        assert_eq!(
            facts_f64(&record, 88).to_bits(),
            2.0_f64.to_bits(),
            "the record's index is the graph's held stamp's own, never \
             the request's 4.0"
        );
        // The fallback, the recovery window: the graph naming no stamp,
        // the record names the request's index.
        let record = with_worker(|worker| worker.slab_facts(0, None))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(
            facts_f64(&record, 88).to_bits(),
            4.0_f64.to_bits(),
            "the record falls back to the request's index when the graph \
             names no stamp"
        );
    }

    /// S4's lead ruling after slice 4 review pass 1: a blend change that
    /// drew a frame lands its presented event, the rule every drawn frame
    /// keeps and the blend change alone dropped. The row drives the real
    /// graph half the blend change runs (`set_slab_blend`, one tick) over
    /// a real staged slab, then the commit the blend path runs, and the
    /// ring lands one presented event naming the graph's held stamp and
    /// the staged span. The worker's own slab is the 2.0 mm draw, count
    /// 3, whose staged span is (3 - 1) * 1.0 = 2.0 mm, while the graph's
    /// staged slab is one 1 by 1 slab of 5 samples at the 1.0 mm step,
    /// the span (5 - 1) * 1.0 = 4.0 mm, PS3.3 C.7.6.2 Table C.7-10, so an
    /// event naming 4.0 reads the graph and never the request. The
    /// glue's discard of the tick's answer is the wasm32 arm no host row
    /// can run, so the row drives the commit the arm's answer feeds.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_blend_change_lands_its_presented_event() {
        reset();
        let handle = slab_residency(155, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 2.0, 0), 1);
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        let slab_row = require(
            crate::volume::register_volume_slab_row(&mut graph, &context).ok(),
            "the slab row registration was refused",
        );
        // One 1 by 1 slab of 5 samples at the 1.0 mm step, staged at the
        // index 2.0 stamp, the span (5 - 1) * 1.0 = 4.0 mm.
        let image = SlabImage {
            width: 1,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 5,
            samples: vec![PlaneSample::Present(100.0); 5],
        };
        let stamp = PlaneStamp::new(1, 2.0, 0.0, 0.0);
        assert!(
            graph
                .show_slab(
                    &context,
                    &adapter,
                    slab_row,
                    &image,
                    BlendMode::Average,
                    Some(stamp),
                )
                .is_ok(),
            "the slab stages"
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the staged slab draws"
        );
        // The graph half the blend change runs, the one host-compiled
        // function the wasm32 glue calls, S1's lead ruling after slice 4
        // review pass 2: retag the blend, one tick.
        let (drew, report) = blend_row_tick(&mut graph, &context, slab_row, BlendMode::Mip)
            .unwrap_or_else(|error| unreachable!("the blend retags: {error:?}"));
        assert!(drew, "the blend change's tick drew this row's frame");
        // The commit the blend path runs on that answer.
        with_worker(|worker| {
            worker
                .commit_slab_blend(0, u64::from(handle), 0, 3, drew, report)
                .unwrap_or_else(|r| unreachable!("the blend commit lands: {r:?}"));
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        with_worker(|worker| {
            let blend = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .and_then(|cell| cell.slab.as_ref())
                .map(|held| held.blend);
            assert_eq!(blend, Some(3), "the held blend took the wire value");
        });
        // One presented event, naming the graph's held stamp and span.
        let events = drained_events();
        assert_eq!(events.len(), 1, "the drawn frame lands its one event");
        assert_eq!(
            event(&events, 0).0,
            ocelli_viewport::boundary::KIND_PRESENTED,
            "the presented kind"
        );
        assert_eq!(
            le_u32(&event(&events, 0).2, 8),
            1,
            "the event names the graph's held stamp's mode"
        );
        let index = f64::from_le_bytes(payload_bytes::<8>(&event(&events, 0).2, 12));
        assert_eq!(
            index.to_bits(),
            2.0_f64.to_bits(),
            "the event names the graph's held stamp's index"
        );
        let thickness = f32::from_le_bytes(payload_bytes::<4>(&event(&events, 0).2, 28));
        assert_eq!(
            thickness.to_bits(),
            4.0_f32.to_bits(),
            "the event names the staged span 4.0, never the request's 2.0"
        );
    }

    /// S5's lead ruling after slice 4 review pass 1: an admitted re-show
    /// whose draw fails falls back to the plane with the failure named.
    /// The row drives the real worker halves: the admission re-admits the
    /// entry's slab against the rebuilt ceilings, the plan moves the
    /// surface to the slab row and shows there, the draw fails, and the
    /// worker half the failure runs clears the cell's slab state and
    /// lands the refusal named on the ring, before the fallback's own
    /// worker half re-resolves the entry's plane. The surface move back
    /// and the plane's GPU draw are the driver's wasm32 halves, which no
    /// host row can run, so the row pins the worker state and the named
    /// refusal, the machine rows pinning the move back.
    #[test]
    fn an_admitted_reshow_whose_draw_fails_falls_back_to_the_plane() {
        reset();
        let handle = slab_residency(156, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The admission succeeds on the rebuilt device's ceilings.
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the rebuilt device admits the re-show"
        );
        // The plan the admission runs: the surface moves to the slab row,
        // then the retained slab shows there.
        assert_eq!(
            slab_reshow_steps(true)
                .into_iter()
                .map(|step| match step {
                    SlabReshowStep::MoveToSlab => 0,
                    SlabReshowStep::ShowSlab => 1,
                })
                .collect::<Vec<u32>>(),
            vec![0, 1],
            "the admitted re-show moves to the slab row, then shows"
        );
        // The draw fails. The worker half the driver runs: the cell keeps
        // the plane, the held slab's state clears, and the failure lands
        // named.
        with_worker(|worker| {
            worker.reshow_slab_draw_failed(0, VolumeRefusal::SlabExtent, u64::from(handle));
        });
        with_worker(|worker| {
            let cell = worker.cells.first().and_then(Option::as_ref);
            assert!(
                cell.map(|cell| cell.slab.is_none() && cell.slab_stamp.is_none())
                    .unwrap_or(false),
                "the failed draw leaves the cell a plane cell"
            );
        });
        let events = drained_events();
        assert_eq!(events.len(), 1, "the failure lands its one event");
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refused kind");
        assert_eq!(
            refusal_code(&events, 0),
            VolumeRefusal::SlabExtent.code(),
            "the failure is named by its own code"
        );
        // The fallback's worker half: the entry's plane re-resolves and
        // refreshes the cell, the plane the driver's plane step draws.
        let draw = with_worker(|worker| worker.reshow_draw(&entry))
            .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        assert!(
            draw.is_ok(),
            "the fallback's plane re-resolves, the refusal's own name on \
             a failure: {:?}",
            draw.err().map(|error| error.name())
        );
    }

    /// D5's lead ruling after slice 4 review pass 1: replacing a cell's
    /// series clears its slab, its stamp mirror and the graph's held slab
    /// for the cell, so the old blend sent on the new series is refused
    /// or recomputed, never retagged. The row is probe P1's skeleton: a
    /// slab admits on series A, series B constructs into the cell, and
    /// the same slab with another blend on B computes B's own grid. Red
    /// on today's code, which kept the old series' held slab: the blend
    /// change short-circuited on it, computed no grid and would have
    /// retagged the old binding on wasm32. The graph half, the slab row's
    /// release, is the wasm32 construct path's, which no host row can
    /// drive, so the row pins the worker half the replace runs.
    #[test]
    fn a_series_replace_clears_the_held_slab_and_the_old_blend_is_recomputed() {
        reset();
        let handle_a = slab_residency(152, 9, 1.0);
        assert_eq!(volume_slab(handle_a, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the first slab admits with its own grid"
        );
        // Series B replaces the cell's residency: stage and construct into
        // the same cell.
        stage_slab_series(153, 9, 1.0);
        let handle_b = volume_construct(153, 0);
        assert_ne!(handle_b, 0, "the replacement constructs");
        assert_ne!(handle_a, handle_b, "the replacement is a new residency");
        // The replace cleared the held slab's worker state, D5, so no
        // stale slab is adopted: the cell holds none and the facts reply
        // is empty.
        with_worker(|worker| {
            let cell = worker.cells.first().and_then(Option::as_ref);
            assert!(
                cell.map(|cell| cell.slab.is_none() && cell.slab_stamp.is_none())
                    .unwrap_or(false),
                "the replace clears the old series' slab and its stamp \
                 mirror"
            );
        });
        assert!(
            volume_slab_facts(0).is_empty(),
            "no stale slab is adopted, the state table's replace row"
        );
        // The old blend on the new series: recomputed, never retagged.
        assert_eq!(volume_slab(handle_b, 0, 1, 4.0, 0.0, 0.0, 6.0, 3), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            2,
            "the old blend recomputed the new series' grid, never \
             retagged the old binding"
        );
    }

    /// D1's lead ruling after slice 4 review pass 1, the wrong pixel the
    /// review found: a window change while the slab row holds the surface
    /// reaches the slab row only, so the plane row's chain is marked
    /// stale and the next plane draw applies the new window before its
    /// show. The row drives the real path on a real device: the plane
    /// draws at window W1 through the draw's own order and commit, the
    /// slab admits, the window changes to W2, the machine's stale mark
    /// runs, and the thickness-0 plane draw's pixels read under W2. The
    /// cell binds at the 8 by 3 css box the 4 by 3 plane fills exactly:
    /// the plane spans 4 * 1.6 = 6.4 mm by 3 * 0.8 = 2.4 mm, PS3.3
    /// C.7.6.2 Table C.7-10 for the fixture's spacings, and the fit
    /// min(8 / 6.4, 3 / 2.4) = 1.25 fills the box, so every target pixel
    /// centre lands on an image texel centre and no letterbox background
    /// is sampled. The read pixel is the plane's texel (0, 0), the
    /// modality value 4 at slope 1 and intercept 0. Under W1, centre 5
    /// and width 2, LINEAR_EXACT, PS3.3 C.11.2.1.3.2: x = 4 sits at the
    /// function's lower edge, x <= c - w/2 = 4, so the value maps to
    /// ymin, 0. Under W2, centre 3 and width 2, LINEAR_EXACT, PS3.3
    /// C.11.2.1.3.2: x = 4 is inside, not above c + w/2 = 4, so y = ((4 -
    /// 3) / 2 + 0.5) * 255 = 255, ymax. The two windows therefore
    /// disagree on the pixel, and a plane draw that skips its chain
    /// because the mark never landed reads W1's 0, red. The slab draw's
    /// GPU half and the surface move are the wasm32 glue's, which no host
    /// row can run, so the row drives the worker's admission and names
    /// the state the slab draw's move leaves, the machine rows pinning
    /// the move itself.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_window_change_while_the_slab_holds_the_surface_reaches_the_next_plane_draw() {
        reset();
        stage_slab_series(151, 9, 1.0);
        assert!(
            with_worker(|worker| worker.bind_gpu_cell(0, 8.0, 3.0, 1.0).is_ok()).unwrap_or(false),
            "the gpu-shaped cell bind was refused"
        );
        let handle = volume_construct(151, 0);
        assert_ne!(handle, 0, "the slab fixture constructs");
        // W1, the plane's first window: centre 5, width 2, LINEAR_EXACT.
        assert_eq!(volume_window(handle, 0, 5.0, 2.0, 0, 1), 1);
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // The plane row registers over a readback target, the row the
        // thickness-0 plane draw applies its chain on.
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli window stale plane row target"),
            size: wgpu::Extent3d {
                width: 4,
                height: 3,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let plane_row = require_row(
            graph
                .register_stored(
                    &context,
                    &adapter,
                    target.create_view(&wgpu::TextureViewDescriptor::default()),
                    4,
                    3,
                    volume_row_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string()),
            "the plane row registration was refused",
        );
        // The plane draws at W1, the cell's chain stale from the
        // construct, the draw's own order and commit.
        draw_and_commit_plane(&mut graph, &context, &adapter, plane_row, handle, 1, 4.0);
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [0, 0, 0],
            "W1 maps the modality value 4 to ymin, PS3.3 C.11.2.1.3.2"
        );
        // The slab admits: the surface moves to the slab row, the state
        // the machine rows pin, and the worker holds the slab.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        // The window changes to W2 while the slab row holds the surface.
        assert_eq!(volume_window(handle, 0, 3.0, 2.0, 0, 1), 1);
        // The machine's stale mark, the answer the wasm32 window path
        // asks and the worker half it runs.
        let state = crate::surface_state::SurfaceState::new(true, true);
        assert!(
            state.marks_plane_chain_stale(),
            "the change reached the slab row, so the plane row's chain is \
             stale"
        );
        with_worker(|worker| worker.mark_plane_chain_stale(0));
        // Thickness 0: the plane draws again, the stale mark making its
        // chain apply, and the pixel reads under W2.
        draw_and_commit_plane(&mut graph, &context, &adapter, plane_row, handle, 1, 4.0);
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "W2 maps the modality value 4 to ymax, PS3.3 C.11.2.1.3.2, \
             the stale mark having made the draw apply the new window"
        );
    }

    /// D2's lead ruling after slice 4 review pass 2, the wrong pixel the
    /// review found: a request's camera reaches the graph only when its
    /// draw is admitted, so a refused mode change leaves the canvas
    /// showing the held slab at the held geometry. The row opens a device
    /// and registers the slab row over a 4 by 2 readback target, draws the
    /// held slab under the held fit through `draw_slab_order`, the order
    /// function the wasm32 glue runs, then sends the refused request
    /// through the same function: the coronal fit's camera over a 2 by 4
    /// grid, and a slab the extent check refuses before any staging, the
    /// refusal class AC14 names, a failed draw keeping the last binding.
    /// The refused request's `set_voi` with the
    /// cell's chain marks the row dirty, so the next tick really redraws,
    /// and pixel (0,0) is the held draw's white again, never the coronal
    /// fit's letterbox background. Red with the camera applied before the
    /// admission, the order the glue ran before the ruling: the coronal
    /// camera then survives the refusal, and the tick redraws the held
    /// slab under it, letterboxed.
    ///
    /// The hand values. The held slab is 4 columns by 2 rows at the 1.0 mm
    /// step, PS3.3 C.7.6.2 Table C.7-10, one sample per pixel, and the
    /// held fit is the grid's own: 4.0 mm by 2.0 mm into the 4 by 2 target
    /// is the min(4 / 4, 2 / 2) = 1 fit, so target pixel centre (0.5, 0.5)
    /// samples texel (0, 0), whose value 255 maps to ymax 255 under the
    /// pass's neutral window, PS3.3 C.11.2.1.2.1: the window is LINEAR,
    /// fn_kind 0, and 255 is above the upper threshold
    /// c - 0.5 + (w - 1)/2 = -0.5. The refused request's grid is 2 columns
    /// by 4 rows, 2.0 mm by
    /// 4.0 mm, whose fit min(4 / 2, 2 / 4) = 0.5 letterboxes the 4 by 2
    /// target left and right, so pixel (0,0) is the clear colour. The
    /// refused request's `set_voi` writes the fixture's automatic window
    /// over the fixture's stored range 0 to 31, PS3.3 C.11.2, and 255 is
    /// above c + w/2 for any window over that range, so the redrawn held
    /// texel stays ymax 255, PS3.3 C.11.2.1.3.2 for the fixture's
    /// LINEAR_EXACT function.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_refused_slab_request_leaves_the_next_tick_s_pixels_the_held_ones() {
        reset();
        let handle = slab_residency(159, 9, 1.0);
        let chain = with_worker(|worker| {
            let residency = worker
                .residencies
                .iter()
                .find(|residency| residency.id == u64::from(handle))?;
            let window = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .and_then(|cell| cell.window)?;
            chain_of(&residency.modality, residency.photometric, &window).ok()
        })
        .flatten();
        let chain = require(chain, "the fixture cell's window builds its chain");
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // The slab row over a 4 by 2 readback target.
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli refused request held slab target"),
            size: wgpu::Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let slab_row = require_row(
            graph
                .register(
                    &context,
                    target.create_view(&wgpu::TextureViewDescriptor::default()),
                    placeholder_source(context.device()),
                    slab_row_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string()),
            "the slab row registration was refused",
        );
        // The held slab: texel (0, 0) holds 255, the rest 0, one sample
        // per pixel.
        let held_image = SlabImage {
            width: 4,
            height: 2,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 1,
            samples: vec![
                PlaneSample::Present(255.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
                PlaneSample::Present(0.0),
            ],
        };
        let held_camera = fitted_camera(4.0, 2.0, 4, 2, 1.0, 1.0);
        let held = draw_slab_order(
            &mut graph,
            &context,
            &adapter,
            slab_row,
            &held_image,
            BlendMode::Composite,
            PlaneStamp::new(1, 2.0, 0.0, 0.0),
            None,
            held_camera,
            1.0,
            1,
        );
        assert!(matches!(held, Ok(true)), "the held slab draws: {held:?}");
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the held slab's texel (0, 0), value 255, maps to ymax under \
             the pass's neutral window, PS3.3 C.11.2.1.2.1"
        );
        // The refused request: the coronal fit's camera, and a slab the
        // extent check refuses before any staging.
        let refused_camera = fitted_camera(4.0, 2.0, 2, 4, 1.0, 1.0);
        let refused_image = SlabImage {
            width: 0,
            height: 2,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 1,
            samples: vec![PlaneSample::Present(255.0); 2],
        };
        let refused = draw_slab_order(
            &mut graph,
            &context,
            &adapter,
            slab_row,
            &refused_image,
            BlendMode::Composite,
            PlaneStamp::new(3, 0.0, 0.0, 0.0),
            Some(&chain),
            refused_camera,
            1.0,
            2,
        );
        assert!(
            matches!(refused, Err(VolumeRefusal::SlabExtent)),
            "the coronal request refuses by name: {refused:?}"
        );
        // One tick, the next tick of the graph: the held slab redraws.
        let outcome = graph.tick(&context);
        assert_eq!(
            outcome,
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the refused request's set_voi marks the row, so the tick \
             redraws the held slab"
        );
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the next tick's pixel is the held slab's own under the held \
             fit, never the refused request's letterbox background"
        );
    }

    /// D1's lead ruling after slice 4 review pass 3, the plane path of the
    /// rule pass 2 set for the slab path: a request's camera reaches the
    /// graph only when its draw is admitted, so a refused plane leaves the
    /// held plane at the held geometry, AC12's "the last plane stays and
    /// nothing is downsampled". The row opens a device and registers the
    /// plane row over a 4 by 2 readback target, draws the held plane under
    /// its own fit through `draw_plane_order`, then sends a refused plane
    /// of other geometry through the same function: a 2 by 4 grid of
    /// absent samples the admission refuses `PlaneIncomplete`, the
    /// refusal class AC12 names, keeping the last texture. One tick, the
    /// next tick of the graph: pixel (0,0) is the held draw's white again,
    /// never the refused request's letterbox background. Red with
    /// `set_view` first, the order the plane path ran before the ruling:
    /// the refused request's camera then survives the refusal, and the
    /// tick redraws the held plane under it, letterboxed.
    ///
    /// The hand values. The held plane is 4 columns by 2 rows at the 1.0
    /// mm step, PS3.3 C.7.6.2 Table C.7-10, every sample 255, and the held
    /// fit is the grid's own: 4.0 mm by 2.0 mm into the 4 by 2 target is
    /// the min(4 / 4, 2 / 2) = 1 fit, so target pixel centre (0.5, 0.5)
    /// samples texel (0, 0), whose value 255 maps to ymax 255 under the
    /// pass's neutral window, PS3.3 C.11.2.1.2.1: the window is LINEAR,
    /// and 255 is above the upper threshold c - 0.5 + (w - 1)/2 = -0.5.
    /// The refused request's grid is 2 columns by 4 rows at the 1.0 mm
    /// step, whose fit min(4 / 2, 2 / 4) = 0.5 would letterbox the 4 by 2
    /// target left and right, so a tick under it draws the clear colour at
    /// pixel (0,0), probe P1's [0, 0, 0, 255].
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_refused_plane_request_leaves_the_next_tick_s_pixels_the_held_ones() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // The plane row over a 4 by 2 readback target.
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli refused request held plane target"),
            size: wgpu::Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let plane_row = require_row(
            graph
                .register_stored(
                    &context,
                    &adapter,
                    target.create_view(&wgpu::TextureViewDescriptor::default()),
                    4,
                    2,
                    volume_row_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string()),
            "the plane row registration was refused",
        );
        // The held plane: every texel holds 255, one sample per pixel.
        let held_image = OrthoImage {
            width: 4,
            height: 2,
            column_mm: 1.0,
            row_mm: 1.0,
            samples: vec![PlaneSample::Present(255.0); 8],
        };
        let held = draw_plane_order(
            &mut graph,
            &context,
            &adapter,
            plane_row,
            &held_image,
            Background::Refuse,
            None,
            fitted_camera(4.0, 2.0, 4, 2, 1.0, 1.0),
            1.0,
            1,
            PlaneStamp::new(1, 2.0, 0.0, 0.0),
        );
        assert!(matches!(held, Ok(true)), "the held plane draws: {held:?}");
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the held plane's texel (0, 0), value 255, maps to ymax under \
             the pass's neutral window, PS3.3 C.11.2.1.2.1"
        );
        // The refused request: a plane of other geometry, a 2 by 4 grid
        // the admission refuses, every sample absent over the refuse
        // background.
        let refused_image = OrthoImage {
            width: 2,
            height: 4,
            column_mm: 1.0,
            row_mm: 1.0,
            samples: vec![PlaneSample::Absent; 8],
        };
        let refused = draw_plane_order(
            &mut graph,
            &context,
            &adapter,
            plane_row,
            &refused_image,
            Background::Refuse,
            None,
            fitted_camera(4.0, 2.0, 2, 4, 1.0, 1.0),
            1.0,
            2,
            PlaneStamp::new(3, 0.0, 0.0, 0.0),
        );
        assert!(
            matches!(refused, Err(VolumeRefusal::PlaneIncomplete)),
            "the refused request refuses by name: {refused:?}"
        );
        // One tick, the next tick of the graph: the held plane stays at
        // the held geometry, the camera the refusal never wrote.
        let _outcome = graph.tick(&context);
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the next tick's pixel is the held plane's own under the held \
             fit, never the refused request's letterbox background"
        );
        assert_eq!(
            graph.held_plane(plane_row),
            Some(PlaneStamp::new(1, 2.0, 0.0, 0.0)),
            "the graph still names the held plane, axial 2.0"
        );
    }

    /// The slab draw refusals keep their own names at the draw, the wire
    /// codes the review's S4 rule gave the slab family, and the blend
    /// wire code's shader mode is the inverse of the admission's own
    /// check: 0 composite, 1 MIP, 2 MinIP, 3 average, 4 refused. The
    /// seam is the mapping the wasm32 slab draw and the blend change
    /// apply, host-reachable because it is pure, the map_ortho row's
    /// shape.
    #[test]
    fn the_slab_draw_refusals_keep_their_own_names() {
        assert_eq!(
            map_slab(ocelli_render::SlabError::TierCUnavailable),
            VolumeRefusal::TierCUnavailable,
            "tier C keeps its own name at the draw"
        );
        assert_eq!(
            map_slab(ocelli_render::SlabError::BlendUnavailable),
            VolumeRefusal::SlabBlend,
            "the draw-time blend refusal keeps its own name"
        );
        assert_eq!(
            map_slab(ocelli_render::SlabError::ExtentUnavailable),
            VolumeRefusal::SlabExtent,
            "the draw-time extent refusal keeps its own name"
        );
        let upload = map_slab(ocelli_render::SlabError::Upload(
            ocelli_render::UploadError::WrongLength,
        ));
        assert!(
            matches!(upload, VolumeRefusal::Graph(_)),
            "the upload error is the graph-refused text it always was"
        );
        assert_eq!(upload.code(), 42, "graph-refused");
        assert_eq!(blend_of(0), Some(ocelli_render::BlendMode::Composite));
        assert_eq!(blend_of(1), Some(ocelli_render::BlendMode::Mip));
        assert_eq!(blend_of(2), Some(ocelli_render::BlendMode::MinIp));
        assert_eq!(blend_of(3), Some(ocelli_render::BlendMode::Average));
        assert_eq!(blend_of(4), None, "the admission refuses the code first");
    }

    /// S4's amendment to slice 4, the value row: the slab admission's
    /// 3D-texture ceiling is the adapter's `max_texture_dimension_3d`,
    /// reported through the opened context's caps, and the 256 floor is
    /// only the value before a device opens. The row opens a real session,
    /// leaves the worker at the floor, and drives the exact expression the
    /// device-open site in canvas.rs's `ensure_device` runs, so a ceiling
    /// read from anywhere but the adapter's caps goes red. The call site
    /// itself is the wasm32 table's, whose open path no host row can
    /// drive, so the row pins the value path and the floor rule and the
    /// site is the seam's caller. A machine that resolves tier C opens no
    /// device, and the row reports that and passes, D-07's honesty rule.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_slab_ceiling_follows_the_adapters_3d_limit() {
        reset();
        assert_eq!(
            worker_slab_max_tex_3d(),
            256,
            "the floor before a device opens"
        );
        let Some((_, context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let max_tex_3d = context.caps().max_tex_3d;
        set_slab_max_from_context(max_tex_3d);
        assert_eq!(
            worker_slab_max_tex_3d(),
            max_tex_3d,
            "the ceiling is the adapter's max_texture_dimension_3d, the \
             value the device-open and recovery sites both set"
        );
    }

    /// S4's amendment to slice 4, the recovery row: the recovery install
    /// sets the ceiling again from the rebuilt device's caps, the same
    /// expression the device open runs, so a recovery on a rebuilt device
    /// whose limit differs from the stale value cannot leave the floor
    /// behind. The row drives the real install function the canvas
    /// table's recovery calls, over a real graph, with the worker first
    /// left at the 256 floor, so removing the set from
    /// `install_recovered_sets_slab_max` leaves the floor and goes red.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_recovery_sets_slab_max_tex_3d_from_the_adapter_again() {
        reset();
        let Some((_, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // The stale value stands at the floor, the pre-device value the
        // rebuilt device's set must replace.
        set_slab_max_from_context(256);
        assert_eq!(
            worker_slab_max_tex_3d(),
            256,
            "the stale value is the floor"
        );
        let caps = *context.caps();
        let recovered = Recovered {
            caps,
            graph: Some(ocelli_render::GraphResources {
                pipelines_restored: 1,
                cache_generation: 2,
            }),
        };
        install_recovered_sets_slab_max(&mut graph, &context, &recovered);
        assert_eq!(
            worker_slab_max_tex_3d(),
            caps.max_tex_3d,
            "the recovery install sets the ceiling from the rebuilt \
             device's caps again"
        );
    }

    /// S3's lead ruling after slice 3b review pass 2, the row slice 4
    /// owns: after a refused re-show the plane draws on the plane row the
    /// surface never left. The rebuilt device's 3D-texture limit shrank
    /// below the plane's 4 columns, so the re-show refuses, the driver's
    /// fallback runs, and the fallback's draw is F-203's plane through
    /// `draw_plane_order` on the plane row, read off the row's target as
    /// the neutral window's white over the identity samples. S1's lead
    /// ruling after slice 4 review pass 1: the row drives the recovery
    /// driver's own fallback, the worker half `reshow_draw` re-resolving
    /// and refreshing the cell, the graph half the driver's `reshow_gpu`
    /// running `draw_plane_order`, S1's lead ruling after pass 3: the row
    /// calls the shipping order, never the graph directly, and the
    /// driver's push lands the presented event, no hand-built state. A
    /// native
    /// `wgpu::Surface` cannot be fabricated, the note
    /// `surface_handover_tests` records, so the row reads the plane row's
    /// own target: the row the flag-level registry says the surface is
    /// on, whose move the registry seam's rows of slice 2b pin and whose
    /// step the refused list omits, `slab_reshow_steps(false)` being
    /// empty, asserted here beside the pixel read. The re-show refusal
    /// also clears the cell's slab state and the staged stamp, AC18's
    /// fallback state, asserted on the worker.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_refused_reshow_leaves_the_plane_drawn_on_the_plane_row() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        // The plane row registers over a readback target, the row the
        // fallback draws on.
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli refused re-show plane row target"),
            size: wgpu::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let plane_row = require_row(
            graph
                .register_stored(
                    &context,
                    &adapter,
                    target.create_view(&wgpu::TextureViewDescriptor::default()),
                    2,
                    2,
                    volume_row_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string()),
            "the plane row registration was refused",
        );
        // The cell's slab row, the seam the canvas table calls.
        require(
            crate::volume::register_volume_slab_row(&mut graph, &context).ok(),
            "the slab row registration was refused",
        );
        // The worker's slab cell, the D5 fixture at the production
        // ceilings.
        reset();
        let handle = slab_residency(150, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device's limit shrank below the plane's 4 columns,
        // so the re-show's admission refuses slab-extent.
        with_worker(|worker| worker.set_slab_max_tex_3d(2));
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_err()).unwrap_or(true),
            "the rebuilt device refuses the re-show"
        );
        assert_eq!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab.is_none() && cell.slab_stamp.is_none())),
            Some(Some(true)),
            "the refused re-show clears the cell's slab state, AC18"
        );
        // The refused list moves no surface: no step follows the
        // admission's answer, D2's lead ruling after slice 3b review pass
        // 1.
        assert!(
            slab_reshow_steps(false).is_empty(),
            "a refused re-show moves no surface"
        );
        // S1's lead ruling after slice 4 review pass 1: the row drives the
        // recovery driver's own fallback, the worker half first. The
        // entry's plane re-resolves from the residency and refreshes the
        // cell's held plane, the driver's `reshow_draw`.
        let draw = with_worker(|worker| worker.reshow_draw(&entry))
            .unwrap_or_else(|| unreachable!("the worker thread local is always present"))
            .map_err(|error| error.name().to_owned());
        let draw = require_row(draw, "the fallback's plane re-resolves");
        assert_eq!(
            draw.stamp, entry.stamp,
            "the fallback draws the entry's own plane, its stamp riding \
             the identity"
        );
        // The fallback's own decision inputs: a GPU cell's fallback draws
        // through the GPU arm, not a tier C blit, at the cell's CSS box,
        // compared by bits, the box being the bind's own exact values,
        // and the chain the GPU arm sets before its draw is the cell's
        // own window's chain, the window the entry re-resolved under.
        assert!(
            !draw.cpu,
            "the GPU cell's fallback draws through the GPU arm"
        );
        assert_eq!(
            draw.css_width.to_bits(),
            8.0_f64.to_bits(),
            "the fallback rides the cell's CSS box"
        );
        assert_eq!(
            draw.css_height.to_bits(),
            8.0_f64.to_bits(),
            "the fallback rides the cell's CSS box"
        );
        assert_eq!(
            draw.dpr.to_bits(),
            1.0_f64.to_bits(),
            "the fallback rides the cell's ratio"
        );
        let window = with_worker(|worker| {
            worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .and_then(|cell| cell.window)
        })
        .unwrap_or(None)
        .unwrap_or_else(|| unreachable!("the re-resolved draw carried a window"));
        let chain_window = draw
            .chain
            .voi()
            .window()
            .unwrap_or_else(|| unreachable!("the fallback chain reads"));
        assert_eq!(
            chain_window.0.to_bits(),
            window.centre.to_bits(),
            "the fallback's chain is the cell's window's chain"
        );
        assert_eq!(
            chain_window.1.to_bits(),
            window.width.to_bits(),
            "the fallback's chain is the cell's window's chain"
        );
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .and_then(|cell| cell.held.as_ref())
                .map(|plane| plane.stamp);
            assert_eq!(
                held,
                Some(entry.stamp),
                "the fallback's worker half refreshed the cell's held plane"
            );
        });
        // The fallback's draw: F-203's plane on the plane row, the row
        // the surface never left, the graph half the driver's `reshow_gpu`
        // runs through `draw_plane_order`, S1's lead ruling after slice 4
        // review pass 3: the row calls the shipping order, never the
        // graph directly, and the recovery holds no copy of it. The
        // driver's camera step is the D4 fit rows' pin and the row's 2 by
        // 2 target is not the cell's 8 by 8 css box, so the row draws at
        // the registration's own camera, the column-major identity
        // `set_view` writes, and reads the neutral window's white over
        // the identity samples, the chain staying the pass's own.
        let presented = draw_plane_order(
            &mut graph,
            &context,
            &adapter,
            plane_row,
            &draw.image,
            draw.background,
            None,
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
            1.0,
            1,
            draw.stamp,
        );
        assert!(
            matches!(presented, Ok(true)),
            "the fallback plane draws on the plane row: {presented:?}"
        );
        // The driver's push: a tick that drew lands the presented event
        // naming the graph's held identity, the one push decision every
        // drawn frame shares.
        let report = held_frame(&graph, plane_row);
        with_worker(|worker| {
            worker.report_redraw(
                draw.viewport,
                draw.residency,
                DrawnFrame::Gpu(GpuFrame {
                    stamp: report.stamp,
                    slab_thickness: report.slab_thickness,
                }),
            );
        });
        let events = drained_events();
        // Two events: the refused re-show's own refusal, then the
        // fallback's presented event, both the ring's own order.
        assert_eq!(events.len(), 2, "the refusal and the fallback land");
        assert_eq!(event(&events, 0).0, KIND_REFUSED, "the refusal first");
        assert_eq!(
            event(&events, 1).0,
            ocelli_viewport::boundary::KIND_PRESENTED,
            "the fallback's presented event second"
        );
        assert_eq!(
            le_u32(&event(&events, 1).2, 8),
            1,
            "the event names the fallback's plane"
        );
        let [red, green, blue, _alpha] = read_target_bytes(&context, &target);
        assert_eq!(
            [red, green, blue],
            [255, 255, 255],
            "the neutral window maps the identity plane to ymax, PS3.3 \
             C.11.2.1.2.1"
        );
    }

    /// AC15's worker row, the registration and the capacity refusal: the
    /// seam the canvas table calls at the cell's first slab request
    /// registers a drawable `Pass::Slab` row, and a graph with no free
    /// slot refuses `slab-capacity`, the ruling on Q3, registering
    /// nothing. The row is registered through `register` over placeholder
    /// views, so `show_slab` stages beside it and one tick draws, which
    /// is what makes the first registration a slab row and not a
    /// placeholder. The reuse of the row on later requests is the
    /// table's own check, the `Option<ViewportId>` beside the plane row's
    /// id the canvas table holds, so no second registration can be
    /// observed from the seam alone: the seam's caller is the only
    /// registration site.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_slab_row_registers_and_a_full_graph_refuses_capacity() {
        let Some((adapter, mut context)) = gpu_session() else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let Ok(mut graph) = RenderGraph::new(&mut context, 8, wgpu::TextureFormat::Rgba8Unorm)
        else {
            return;
        };
        let slab_row = require(
            crate::volume::register_volume_slab_row(&mut graph, &context).ok(),
            "the first slab row registration was refused",
        );
        // One 1 by 1 slab of 5 samples at the 1.0 mm step, the held-frame
        // row's fixture, PS3.3 C.7.6.2 Table C.7-10: the thickness the 5
        // samples span is (5 - 1) * 1.0 = 4.0 mm.
        let image = SlabImage {
            width: 1,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 5,
            samples: vec![PlaneSample::Present(100.0); 5],
        };
        assert!(
            graph
                .show_slab(
                    &context,
                    &adapter,
                    slab_row,
                    &image,
                    BlendMode::Average,
                    Some(PlaneStamp::new(1, 4.0, 0.0, 0.0))
                )
                .is_ok(),
            "the registered slab row stages beside the seam's registration"
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "the registered slab row draws"
        );
        // The graph fills to its capacity of 8, one row at a time, and
        // the ninth registration refuses slab-capacity.
        for _ in 0..7 {
            require(
                crate::volume::register_volume_slab_row(&mut graph, &context).ok(),
                "the filler slab row registration was refused",
            );
        }
        assert_eq!(
            crate::volume::register_volume_slab_row(&mut graph, &context),
            Err(VolumeRefusal::SlabCapacity),
            "a full graph refuses slab-capacity, the ruling on Q3"
        );
    }

    #[test]
    fn the_clone_term_leaves_the_retained_image_to_held() {
        // Ruling S1, the pass 2 ruling corrected. The clone term is the
        // stamp `commit_slab` clones and nothing more: `held` covers every
        // held slab, the requesting cell's included, and charges each one's
        // stamp and retained `SlabImage`, so the requesting cell's old
        // image is charged once, in `held`, and the new image replaces the
        // old one rather than living beside a copy. The row drives the
        // real path, no state set by hand, the admission summing the
        // cells' own [`cell_held_bytes`]: the cell holds a count-5 slab
        // and re-requests at another
        // thickness, so the blend-change short-circuit never fires and the
        // admission runs beside the held slab. The fixture is 4 by 3 at
        // step 1.0, PS3.3 C.7.6.2.1-1. One count costs 12 * 24 + 768 =
        // 1,056 bytes and the mask row set is 3 * 256 = 768, so count 7's
        // request is 7 * 1,056 + 768 = 8,160 bytes and count 5's is
        // 5 * 1,056 + 768 = 6,048. The requesting cell's own held cost is
        // the stamp, 12 * 5 * 8 = 480, plus the retained image, 480 more,
        // 960 bytes, and the clone is the stamp alone, 480. The budget is
        // 9,647 bytes: the first slab's room is 9,647, which buys
        // (9,647 - 768) / 1,056 = 8 counts and admits. The re-request
        // leaves 9,647 - 960 - 480 = 8,207 bytes of room, which buys
        // (8,207 - 768) / 1,056 = 7 counts and admits. Under the
        // withdrawn accounting, the image added back to the clone, the
        // room is 9,647 - 960 - 960 = 7,727 bytes, which buys
        // (7,727 - 768) / 1,056 = 6 counts, and the request that fits
        // would refuse slab-budget. The row goes red under that mutation.
        reset();
        let handle = slab_residency(100, 9, 1.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        with_worker(|worker| worker.set_slab_host_budget(9_647));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 4.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the first slab admits with no clone of its own"
        );
        with_worker(|worker| {
            // The per-cell term the admission and the read both sum over
            // every worker cell, [`cell_held_bytes`], S2's lead ruling
            // after slice 3b review pass 7, over the one cell that holds a
            // slab, the requesting cell itself. The hand value is
            // 480 + 480 = 960.
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 960, "the requesting cell's own held cost");
        });
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            2,
            "the re-request the double count would refuse draws"
        );
    }

    #[test]
    fn the_held_term_charges_the_retained_image() {
        // Ruling S2. `held` charges the `SlabImage` each held `CellSlab`
        // retains as well as the graph's stamp. Two cells hold count-5
        // slabs on the 4 by 3, step 1.0 fixture, PS3.3 C.7.6.2.1-1, and a
        // third cell requests count 7. One count costs 12 * 24 + 768 =
        // 1,056 bytes and the mask row set is 3 * 256 = 768, so count 7's
        // request is 7 * 1,056 + 768 = 8,160 bytes. Each held cell keeps
        // the count-5 stamp, 12 * 5 * 8 = 480 bytes, plus the retained
        // image, 480 more, 960 bytes, so two held cells keep
        // 2 * 960 = 1,920 bytes. The budget is two held cells plus count
        // 7's request, one byte short, 1,920 + 8,160 - 1 = 10,079, so the
        // third cell's request leaves 10,079 - 1,920 = 8,159 bytes of
        // room, which buys (8,159 - 768) / 1,056 = 6 counts and refuses
        // slab-budget. Under the old stamp-only accounting the two cells
        // would keep 2 * 480 = 960 bytes, the room would be 10,079 - 960
        // = 9,119 bytes, which buys (9,119 - 768) / 1,056 = 7 counts, and
        // the request the old accounting admitted would draw again. The
        // row goes red when the worker image term is dropped from the
        // held term.
        reset();
        let handle = slab_residency(101, 9, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
            assert!(
                worker.bind_gpu_cell(2, 8.0, 8.0, 1.0).is_ok(),
                "cell 2 binds"
            );
        });
        assert_ne!(volume_construct(101, 1), 0, "cell 1 links");
        assert_ne!(volume_construct(101, 2), 0, "cell 2 links");
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        with_worker(|worker| worker.set_slab_host_budget(10_079));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 4.0, 0), 1);
        assert_eq!(volume_slab(handle, 1, 1, 4.0, 0.0, 0.0, 4.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            2,
            "both held slabs draw"
        );
        with_worker(|worker| {
            // The per-cell term the admission and the read both sum over
            // every worker cell, [`cell_held_bytes`], S2's lead ruling
            // after slice 3b review pass 7, over the two cells that hold
            // slabs. The hand value is 2 * (480 + 480) = 1,920.
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 1_920, "two held cells at the real cost");
        });
        assert_eq!(volume_slab(handle, 2, 1, 4.0, 0.0, 0.0, 6.0, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            2,
            "the refused request computes no grid"
        );
    }

    #[test]
    fn the_plane_draw_reported_maximum_follows_the_still_index() {
        // Ruling S3, the read's own shape, D1 and S1's lead ruling after
        // slice 3b review pass 6: the facts record's trailing field
        // carries the maximum a slab over the held plane admits, computed
        // at read by `slab_shown_max`, the unit every reply builds
        // through. The plane draw's GPU arm is the wasm32
        // glue's, so the host rows pin the reported value at that unit.
        // The AC21 fixture, dims [4, 3, 5] and step 1.6, PS3.3
        // C.7.6.2.1-1: max_tex_3d 7 gives C 7, S is (7 - 1) / 2 = 3, and
        // the named reach at index 2 folds it to 1, so the maximum is
        // 2 * 1 * 1.6 = 3.2. At index 0 the reach is 0 and the maximum
        // folds to 0.0, so the field follows the still index.
        reset();
        let handle = slab_residency(99, 5, 1.6);
        let sagittal = |index: f64| {
            with_worker(|worker| {
                let id = u64::from(handle);
                let Some(residency) = worker.residencies.iter().find(|r| r.id == id) else {
                    unreachable!("the fixture handle names a residency");
                };
                let request = mapped_request(residency, 2, index, 0.0, 0.0)
                    .unwrap_or_else(|r| unreachable!("the sagittal request resolves: {r:?}"));
                slab_shown_max(
                    &residency.volume,
                    PlaneName::Sagittal,
                    request,
                    7,
                    0,
                    0,
                    SLAB_HOST_BYTES,
                    // The clamp's input is 0: the row decides against a
                    // cell that holds no slab, so no request
                    // short-circuits.
                    0.0,
                )
            })
            .unwrap_or_else(|| unreachable!("the worker thread local is always present"))
        };
        assert_eq!(
            sagittal(2.0).to_bits(),
            3.2_f64.to_bits(),
            "the reach folds the maximum to one step"
        );
        assert_eq!(
            sagittal(0.0).to_bits(),
            0.0_f64.to_bits(),
            "the maximum follows the still index to 0"
        );
    }

    #[test]
    fn the_slab_facts_record_layout_is_fixed() {
        // The slab facts reply's fixed record: the plane facts record's 64
        // bytes, then the sample count as a u32 at 64..68, the blend wire
        // code as a u32 at 68..72, the step as an f64 at 72..80, the
        // thickness as an f64 at 80..88 and the drawn still index as an
        // f64 at 88..96, little-endian throughout. The fixture is the
        // 3-slice axial volume at 10.0 mm steps, the slab drawn at index 1
        // with thickness 20.0, which counts |t| <= 10.0 / 10.0, one step,
        // 3 samples, PS3.3 C.7.6.2.1-1. max_tex_3d 7 gives C 7 and S 3,
        // and the named reach at index 1 of 3 slices is 1, so the maximum
        // folds to 2 * 1 * 10.0 = 20.0. The letters come from the axial
        // plane's own cosines, row (1, 0, 0) toward the patient's left and
        // column (0, 1, 0) toward the posterior, PS3.3 C.7.6.1.1.1, so the
        // edges read R, L, A, P. The window is the one the reader set,
        // centre 40 and width 400 under SIGMOID.
        reset();
        let handle = slab_residency(95, 3, 10.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert_eq!(volume_window(handle, 0, 40.0, 400.0, 0, 2), 1);
        assert_eq!(volume_slab(handle, 0, 1, 1.0, 0.0, 0.0, 20.0, 2), 1);
        let record = volume_slab_facts(0);
        assert_eq!(record.len(), 96, "the fixed record's length");
        assert_eq!(bytes_to_u64(&record, 0), u64::from(handle), "residency");
        assert_eq!(le_u32(&record, 8), 0, "viewport");
        assert_eq!(le_u32(&record, 12), 4, "the slab grid's width");
        assert_eq!(le_u32(&record, 16), 3, "the slab grid's height");
        let column_mm = f64::from_le_bytes(
            record
                .get(20..28)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        let row_mm = f64::from_le_bytes(
            record
                .get(28..36)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert!((column_mm - 1.6).abs() < 1e-12, "the column step");
        assert!((row_mm - 0.8).abs() < 1e-12, "the row step");
        assert_eq!(le_u32(&record, 36), 0, "no absent column");
        let letters: Vec<u8> = record
            .get(40..44)
            .map(|slot| slot.to_vec())
            .unwrap_or_default();
        assert_eq!(letters, b"RLAP".to_vec(), "left, right, top, bottom");
        let centre = f32::from_le_bytes(
            record
                .get(44..48)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        let width = f32::from_le_bytes(
            record
                .get(48..52)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        assert!((centre - 40.0).abs() < 1e-6, "the applied centre");
        assert!((width - 400.0).abs() < 1e-6, "the applied width");
        assert_eq!(record.get(52), Some(&2_u8), "the applied function");
        let maximum = f64::from_le_bytes(
            record
                .get(56..64)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert_eq!(
            maximum.to_bits(),
            20.0_f64.to_bits(),
            "the reach folds the maximum to one step"
        );
        assert_eq!(le_u32(&record, 64), 3, "the sample count");
        assert_eq!(le_u32(&record, 68), 2, "the blend wire code");
        let step = f64::from_le_bytes(
            record
                .get(72..80)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert!((step - 10.0).abs() < 1e-12, "the step along the normal");
        let thickness = f64::from_le_bytes(
            record
                .get(80..88)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert!((thickness - 20.0).abs() < 1e-12, "the thickness");
        let index = f64::from_le_bytes(
            record
                .get(88..96)
                .and_then(|slot| <[u8; 8]>::try_from(slot).ok())
                .unwrap_or([0; 8]),
        );
        assert!((index - 1.0).abs() < 1e-12, "the drawn still index");
        // A viewport whose cell holds no slab answers an empty record.
        assert_eq!(volume_slab_facts(5), Vec::<u8>::new());
        assert!(!volume_slab_facts(0).is_empty(), "the held slab answers");
    }

    #[test]
    fn the_absent_column_count_counts_pixels_with_an_absent_sample() {
        // The LLD's column rule, docs/lld/volumes.md: a pixel with any
        // absent sample is absent in every slot of its column, so the
        // facts record's absent field counts pixels, not samples. The
        // hand-built image has two pixels of three samples, the second
        // pixel's middle slot absent, so one column is absent.
        let image = SlabImage {
            width: 2,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 3,
            samples: vec![
                PlaneSample::Present(1.0),
                PlaneSample::Present(2.0),
                PlaneSample::Present(3.0),
                PlaneSample::Present(4.0),
                PlaneSample::Absent,
                PlaneSample::Present(6.0),
            ],
        };
        assert_eq!(slab_absent_columns(&image), 1, "one absent pixel column");
        let complete = SlabImage {
            width: 2,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 3,
            samples: vec![
                PlaneSample::Present(1.0),
                PlaneSample::Present(2.0),
                PlaneSample::Present(3.0),
                PlaneSample::Present(4.0),
                PlaneSample::Present(5.0),
                PlaneSample::Present(6.0),
            ],
        };
        assert_eq!(slab_absent_columns(&complete), 0, "no absent column");
    }

    #[test]
    fn a_slab_cell_refuses_the_probe_by_name() {
        // Q5's ruling: on a slab cell at a thickness above 0 the probe
        // refuses by name, as F-203 refuses per-frame tools on an MPR
        // cell. The refusal record carries the code and the name.
        reset();
        let handle = slab_residency(96, 3, 10.0);
        assert_eq!(volume_slab(handle, 0, 1, 1.0, 0.0, 0.0, 20.0, 0), 1);
        let record = volume_probe(handle, 0, 0, 0);
        assert_eq!(record.len(), 32, "the refused probe's fixed record");
        assert_eq!(le_u32(&record, 8), 67, "slab-probe's code");
        let name: Vec<u8> = record
            .get(12..22)
            .map(|slot| slot.to_vec())
            .unwrap_or_default();
        assert_eq!(
            name,
            b"slab-probe".to_vec(),
            "the refusal's own name, NUL-padded"
        );
    }

    // -------------------------------------------------------------------
    // F-253 slice 3b, the worker's recovery, probe and presented payload.
    // The GPU draw is slice 4's seam, so the recovery rows drive the
    // worker's own half: the entries, the step lists and the re-show's
    // admission against the rebuilt device's ceilings.
    // -------------------------------------------------------------------

    /// The plane state one cell's slab path keeps, the plane the cell drew
    /// before the slab and the plane AC18's fallback keeps. On the host the
    /// plane draw is the wasm32 glue's, so the row sets the state the
    /// plane path's success arm leaves behind, the clone-term row's own
    /// pattern (ruling D5's row).
    fn held_plane_state(handle: u32, mode: u32, index: f64) {
        let (request, geometry, image, background) = with_worker(|worker| {
            let id = u64::from(handle);
            let residency = worker
                .residencies
                .iter()
                .find(|residency| residency.id == id)
                .unwrap_or_else(|| unreachable!("the fixture handle names a residency"));
            let request = mapped_request(residency, mode, index, 0.0, 0.0)
                .unwrap_or_else(|r| unreachable!("the axial request resolves: {r:?}"));
            let (geometry, image, background) =
                resolve_plane(&residency.volume, PlaneName::Axial, request)
                    .unwrap_or_else(|r| unreachable!("the axial plane resolves: {r:?}"));
            (request, geometry, image, background)
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            cell.request = Some(request);
            cell.held = Some(CellPlane {
                geometry,
                image,
                background,
                stamp: PlaneStamp::new(mode, index, 0.0, 0.0),
            });
        });
    }

    /// AC18's list half: a slab cell's recovery entry names the held slab's
    /// request, so the recovery re-shows the slab the controls name, and
    /// keeps the plane beside it, the fallback a refused re-show draws. A
    /// cell the plane path moved back to its plane row names no slab
    /// request, so the next recovery re-shows the plane alone.
    #[test]
    fn a_slab_cells_recovery_entry_names_the_slab_request() {
        reset();
        let handle = slab_residency(110, 9, 1.0);
        // The slab admits: 9 axial slices at the 1.0 mm step, PS3.3
        // C.7.6.2.1-1, a 4 by 3 axial plane at slice index 4, thickness
        // 6.0 mm counting 7 samples, blend 1 MIP.
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 1), 1);
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(entries.len(), 1, "the holding cell is named");
        let entry = require(entries.first().copied(), "the slab cell's entry");
        assert_eq!(
            entry.slab,
            Some(SlabRequest {
                mode: 1,
                index: 4.0,
                horizontal: 0.0,
                vertical: 0.0,
                thickness_mm: 6.0,
                blend: 1,
            }),
            "the entry names the held slab's request, so the recovery \
             re-shows the slab the controls name"
        );
        assert!(
            matches!(entry.request, PlaneRequest::Named(PlaneName::Axial, 4)),
            "the entry keeps the cell's plane, the fallback a refused \
             re-show draws"
        );
        // The plane path's success arm moves the cell back: the held
        // slab's worker state clears and the staged stamp stays, ruling
        // D5, so the next recovery re-shows the plane alone.
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            cell.slab = None;
        });
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the moved-back cell's entry");
        assert_eq!(
            entry.slab, None,
            "a plane cell's entry names no slab request"
        );
    }

    /// AC18's order half: the recovery step list puts the slab re-show
    /// where the entry stands, after every re-attach, and a plane cell's
    /// entry keeps the plane step, so one recovery drives both cell kinds
    /// in the list's order.
    #[test]
    fn the_recovery_steps_order_the_slab_reshow_with_the_planes() {
        let slab_entry = ReshowEntry {
            viewport: 0,
            residency: 5,
            request: PlaneRequest::Named(PlaneName::Axial, 1),
            base: PlaneName::Axial,
            generation: 1,
            stamp: PlaneStamp::new(1, 1.0, 0.0, 0.0),
            slab: Some(SlabRequest {
                mode: 1,
                index: 1.0,
                horizontal: 0.0,
                vertical: 0.0,
                thickness_mm: 6.0,
                blend: 0,
            }),
        };
        let plane_entry = ReshowEntry {
            viewport: 1,
            residency: 5,
            request: PlaneRequest::Named(PlaneName::Sagittal, 2),
            base: PlaneName::Sagittal,
            generation: 1,
            stamp: PlaneStamp::new(2, 2.0, 0.0, 0.0),
            slab: None,
        };
        let steps = recovery_steps(vec![slab_entry, plane_entry], vec![0_u32, 1]);
        assert!(
            matches!(steps.first(), Some(RecoveryStep::Install)),
            "the install is the first step"
        );
        let last_reattach = steps
            .iter()
            .rposition(|step| matches!(step, RecoveryStep::Reattach(_)));
        let first_reshow = steps
            .iter()
            .position(|step| matches!(step, RecoveryStep::Reshow(_) | RecoveryStep::ReshowSlab(_)));
        assert!(
            matches!(last_reattach, Some(at) if matches!(first_reshow, Some(first) if at < first)),
            "every surface re-attaches before any re-show, the slab re-show \
             counted as one"
        );
        match (steps.get(3), steps.get(4)) {
            (Some(RecoveryStep::ReshowSlab(entry)), Some(RecoveryStep::Reshow(plane))) => {
                assert_eq!(entry.viewport, 0, "the slab entry's own step");
                assert!(
                    entry.slab.is_some(),
                    "the slab step carries the request the driver re-admits"
                );
                assert_eq!(plane.viewport, 1, "the plane entry's own step");
            }
            _ => unreachable!("the steps run in the list's order"),
        }
    }

    /// AC18's refusal half: the recovery re-show re-admits the held slab's
    /// request against the rebuilt device's ceilings and never recomputes
    /// the grid, because the retained image is what the recovery re-shows
    /// from, pass 2's S2 ruling. An admitted re-show follows the rebuilt
    /// device's own maximum, and a re-show the rebuilt device refuses
    /// clears the cell's slab state, pushes the refusal named, and leaves
    /// the plane standing, the fallback the driver draws.
    #[test]
    fn a_slab_reshow_readmits_and_a_refused_one_names_the_refusal() {
        reset();
        let handle = slab_residency(111, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the first slab admits and computes one grid"
        );
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        drained_events();
        // The admitted re-show: the retained image re-shows, so the grid
        // counter never moves.
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the admitted re-show re-admits"
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the re-show re-admits the retained image, pass 2's S2 ruling, \
             it never recomputes the grid"
        );
        assert!(
            with_worker(|worker| {
                worker
                    .cells
                    .first()
                    .and_then(Option::as_ref)
                    .map(|cell| cell.slab.is_some())
            })
            .unwrap_or(None)
            .unwrap_or(false),
            "the retained slab stays the re-show's source"
        );
        // The first draw's maximum at the placeholder 256 ceiling: the
        // named reach is 4 steps, index 4 of 9 slices, so 8.0 mm at the
        // fixture's 1.0 mm step, PS3.3 C.7.6.2.1-1 and the LLD's S rule,
        // docs/lld/volumes.md.
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(8.0))
        );
        // The rebuilt device is smaller: its 3D texture limit caps the
        // sample count at 7, so S is (7 - 1) / 2 = 3 steps and the
        // maximum is 2 * 3 * 1.0 = 6.0 mm, the same rule at the rebuilt
        // device's own ceiling. The request's 7 samples still admit.
        with_worker(|worker| worker.set_slab_max_tex_3d(7));
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the rebuilt device still admits the held slab"
        );
        assert_eq!(
            with_worker(|worker| worker.cell_slab_max_mm(0)),
            Some(Some(6.0)),
            "the re-show's maximum follows the rebuilt device's ceilings"
        );
        // The rebuilt device refuses: its 3D texture limit shrank below
        // the plane's 4 columns, so the admission refuses slab-extent
        // before anything is allocated.
        with_worker(|worker| worker.set_slab_max_tex_3d(2));
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_err()).unwrap_or(true),
            "the rebuilt device refuses the slab"
        );
        let events = drained_events();
        assert_eq!(events.len(), 1, "the refused re-show names its refusal");
        assert_eq!(event(&events, 0).1, 0, "the refusal names its viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(handle).to_le_bytes(),
            "the refusal names the residency the entry drew from"
        );
        assert_eq!(
            u32::from_le_bytes(payload_bytes::<4>(&event(&events, 0).2, 8)),
            62,
            "slab-extent's code"
        );
        // The fallback state: the cell shows the plane, so the probe is
        // F-203's again, and the staged stamp clears with the binding the
        // recovery already dropped, the mirror in step with the graph's
        // held_slab.
        let (slab_gone, stamp_gone, calls) = with_worker(|worker| {
            let cell = worker.cells.first().and_then(Option::as_ref);
            (
                cell.map(|cell| cell.slab.is_none()),
                cell.map(|cell| cell.slab_stamp.is_none()),
                worker.slab_sample_calls,
            )
        })
        .unwrap_or((None, None, 0));
        assert_eq!(
            slab_gone,
            Some(true),
            "the refused re-show falls back to the plane"
        );
        assert_eq!(
            stamp_gone,
            Some(true),
            "the staged stamp clears with the graph's dropped binding"
        );
        assert_eq!(calls, 1, "the refused re-show computed no grid");
    }

    /// D1's lead ruling after slice 3b review pass 1: the re-show charges
    /// what the rebuilt device actually allocates, the stamp and the
    /// staging, never a second image, because the retained [`SlabImage`]
    /// is what the re-show reuses and `held` already counts it, pass 3's
    /// S1 ruling. The fixture is the 4 by 3, step 1.0 volume with 9
    /// slices, PS3.3 C.7.6.2.1-1. One count costs 12 samples times the
    /// 24-byte per-sample host term plus one padded row set,
    /// 4 * 3 * 24 + 768 = 1,056 bytes, and the mask row set is 3 * 256 =
    /// 768 once, so a 4 by 3 by 7 slab's request is 7 * 1,056 + 768 =
    /// 8,160 bytes, and the budget is exactly that. The slab admits. The
    /// rebuilt device is identical, so the ceilings are, but the graph's
    /// stamp died with the old device: the retained image alone is the
    /// re-show's held term, 4 * 3 * 7 * 8 = 672 bytes. The re-show's
    /// request drops the image sample its per-sample term, 12 * 16 per
    /// count, so count 7 costs 7 * (12 * 16 + 768) + 768 = 7,488 bytes
    /// and 672 + 7,488 = 8,160 fits exactly. With the second image
    /// charged the request is 8,160 bytes again, and 672 + 8,160 = 8,832
    /// is 672 bytes over the 8,160 budget, the retained image's own
    /// bytes, and the re-show refuses slab-budget: the identical rebuilt
    /// device refusing the slab it drew before the loss, AC18's wrong
    /// outcome.
    #[test]
    fn a_slab_reshow_at_the_exact_budget_readmits_the_retained_image() {
        reset();
        let handle = slab_residency(120, 9, 1.0);
        let row_set = slab_row_bytes(4) * u64::from(3_u32);
        let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
        with_worker(|worker| worker.set_slab_host_budget(7 * per_count + row_set));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the slab admits at the exact budget"
        );
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device is identical, so the ceilings are, and the
        // graph's stamp died with the old device: `held` is the cell's
        // `slab_stamp` mirror, cleared, plus the image from `cell.slab`,
        // S2's rule, the retained image's own bytes alone.
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the identical rebuilt device readmits the slab it drew, the \
             re-show charging no second image"
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            1,
            "the re-show recomputed no grid, the retained image being its \
             source"
        );
    }

    /// D2's lead ruling after slice 3b review pass 4: the property is the
    /// test. Given a state and its shown maximum, this drives two requests
    /// against that same state: one a control step above the maximum,
    /// which refuses, and one at the maximum, which admits or
    /// short-circuits. A refusal writes nothing into the cell, D1 and S1's
    /// lead ruling after slice 3b review pass 6, so the at-maximum request
    /// meets the same held state the step-above refusal left, and the
    /// helper puts nothing back. The helper prices the frame the caller
    /// names, D1's lead ruling after slice 3b review pass 5: the mode and
    /// the index are the priced frame's own, the step above is the
    /// caller's control step at that frame's slice step, and the refusal
    /// code is the one that step meets there, slab-budget at the held
    /// frames and slab-incomplete at the reach-0 index the refusal-record
    /// row prices. At a priced maximum of 0.0 no step admits at that
    /// frame, so the request at the maximum is a thickness of 0, which
    /// refuses slab-thickness in the admission before the maximum is
    /// consulted, AC14 as ruled, and that half would pass for any shown
    /// value, N2's review note after slice 3b review pass 6. The
    /// at-maximum request is then the caller's count-one thickness, half a
    /// control step inside the bin, which admits and is a real
    /// at-maximum half. Every step is exact in f64 at the rows' slice
    /// steps.
    fn the_maximum_admits_and_a_step_above_refuses(
        handle: u32,
        mode: u32,
        index: f64,
        maximum: f64,
        step_above: f64,
        count_one: f64,
        refusal_code: u32,
    ) {
        assert_eq!(
            volume_slab(handle, 0, mode, index, 0.0, 0.0, step_above, 0),
            0,
            "a request one control step above the shown maximum refuses"
        );
        assert_eq!(volume_refusal_code(), refusal_code, "the step above's code");
        let at_maximum_thickness = if maximum.to_bits() == 0.0_f64.to_bits() {
            count_one
        } else {
            maximum
        };
        assert_eq!(
            volume_slab(handle, 0, mode, index, 0.0, 0.0, at_maximum_thickness, 0),
            1,
            "a request at the shown maximum admits or short-circuits"
        );
    }

    /// D2's lead ruling after slice 3b review pass 4, the draw from a
    /// cell that already holds a slab: the shown maximum after such a
    /// draw is the next request's own rule at the state the draw leaves,
    /// the read pricing the state as it stands, S3's lead ruling after
    /// slice 3b review pass 7. The fixture is the 4 by 3, step 1.0 volume
    /// with 30 slices, PS3.3
    /// C.7.6.2.1-1, the slab at axial index 14 so the named reach,
    /// min(14, 29 - 14) = 14, never caps the folded step count. One count
    /// costs 12 * 24 + 768 = 1,056 bytes, one mask row set is 768 bytes,
    /// and one count's stamp and retained image are 96 bytes each. The
    /// budget is 18,400 bytes, tuned so the correct ceiling sits at an
    /// even count with its residue deep in the bin, which is what lets
    /// the row see a single 96-byte-per-count term move the step. The
    /// 6.0 mm draw counts 7, requests 7 * 1,056 + 768 = 8,160 bytes at
    /// held 0 and clone 0, and admits, the held sum 96 * 7 * 2 = 1,344
    /// bytes. The 8.0 mm draw counts 9, requests 10,272 bytes beside the
    /// 1,344 bytes of held and the 672-byte clone, room
    /// 18,400 - 1,344 - 672 = 16,384, ceiling floor((16,384 - 768) /
    /// 1,056) = 14, and admits, the held sum 96 * 9 * 2 = 1,728 bytes. The
    /// shown maximum prices the state the draw leaves, the read's `held`
    /// the cells' own sum: room
    /// 18,400 - 1,728 - 864 = 15,808 bytes, ceiling
    /// floor((15,808 - 768) / 1,056) = 14 counts, steps 6, 12.0 mm, above
    /// the held 8.0 so the clamp is silent. Under one of the read's own
    /// terms dropped the room buys 15 counts,
    /// steps 7, 14.0 mm, red. The helper drives the state's
    /// two requests: the request at 12.0 counts 13, inside the 14-count
    /// ceiling, and admits, and the request one step above, 14.0 mm,
    /// counts 15 and refuses slab-budget.
    #[test]
    fn a_draw_from_a_cell_that_already_holds_a_slab_shows_the_next_rule() {
        reset();
        let handle = slab_residency(131, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(18_400));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        // The admission and the read both sum the cells' own
        // [`cell_held_bytes`], S2's lead ruling after slice 3b review pass
        // 7: 96 * 7 * 2 = 1,344.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_344, "the count-7 slab's own held cost");
        });
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 8.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_728, "96 * 9 * 2 after the 8.0 mm draw");
        });
        let shown = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            shown.to_bits(),
            12.0_f64.to_bits(),
            "the shown maximum is the next request's rule at the state \
             the draw leaves"
        );
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 14.0, shown, shown + 2.0, 1.0, 63);
    }

    /// D2's lead ruling after slice 3b review pass 4, the two-cell row:
    /// the other cell's held slab moves the shown maximum by a step, so
    /// the read's `held` sum is pinned from someone other
    /// than the requesting cell. The fixture is the 4 by 3, step 1.0
    /// volume with 9 slices, PS3.3 C.7.6.2.1-1, the slabs at axial index
    /// 4 so the named reach, min(4, 8 - 4) = 4, never caps the step
    /// count. One count costs 12 * 24 + 768 = 1,056 bytes, one mask
    /// row set is 768 bytes, and one count's stamp and retained image are
    /// 96 bytes each. The budget is 7,700 bytes, tuned so the correct
    /// ceiling sits at an even count with its residue deep in the bin,
    /// which is what lets the row see the other cell's 960 bytes and the
    /// clone term move the step. Cell 1 draws 4.0 mm,
    /// count 5, whose request 6,048 bytes admits, and holds 480 + 480 =
    /// 960 bytes of its own. Cell 0 then draws 2.0 mm, count 3, whose
    /// request 3 * 1,056 + 768 = 3,936 bytes fits beside the 960 bytes of
    /// held, room 6,740, ceiling floor((6,740 - 768) / 1,056) = 5, and
    /// admits, holding 96 * 3 = 288 stamp and image bytes of its own, the
    /// held sum 960 + 576 = 1,536. Cell 0's shown maximum prices the
    /// state as it stands, the held sum 1,536 the two cells' own and the
    /// clone the mirror's stamp 288, and the other cell's 960 bytes stay
    /// in the sum: room
    /// 7,700 - 1,536 - 288 = 5,876 bytes, ceiling floor((5,876 - 768) /
    /// 1,056) = 4 counts, steps 1, 2.0 mm, the held thickness, so the
    /// clamp is silent. With the other cell's held dropped the room is
    /// 7,700 - 576 - 288 = 6,836 bytes, ceiling 5, steps 2, 4.0 mm, one
    /// step above, and the row goes red, and with the clone term dropped
    /// the room is 7,700 - 1,536 = 6,164 bytes,
    /// ceiling 5, red the same way. The helper drives the state's
    /// two requests: the request at 2.0 is the held request returned
    /// unchanged, the short-circuit admitting without a grid, and the
    /// request one step above, 4.0 mm, counts 5 above the 4-count ceiling
    /// and refuses slab-budget.
    #[test]
    fn the_other_cells_held_slab_moves_the_shown_maximum_a_step() {
        reset();
        let handle = slab_residency(132, 9, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
        });
        assert_ne!(volume_construct(132, 1), 0, "cell 1 links");
        with_worker(|worker| worker.set_slab_host_budget(7_700));
        assert_eq!(volume_slab(handle, 1, 1, 4.0, 0.0, 0.0, 4.0, 0), 1);
        // The admission and the read both sum every cell's own
        // [`cell_held_bytes`], S2's lead ruling after slice 3b review pass
        // 7: cell 1's 480 + 480 = 960.
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 960, "the other cell's own held cost");
        });
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 2.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 1_536, "the other cell's 960 beside the 576");
        });
        let shown = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            shown.to_bits(),
            2.0_f64.to_bits(),
            "the other cell's held slab holds the ceiling at 4 counts"
        );
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 4.0, shown, shown + 2.0, 1.0, 63);
    }

    /// S1's lead ruling after slice 3b review pass 6: the maximum is
    /// read, never stored, so another cell's draw moves the first cell's
    /// next read the moment it lands, and the property holds at the moved
    /// value. The fixture is the 4 by 3, step 1.0 volume with 30 slices,
    /// PS3.3 C.7.6.2.1-1, the budget 20,000 bytes of the review's probe,
    /// one count costing 12 * 24 + 768 = 1,056 bytes and the mask row set
    /// 768. Cell 0 draws 6.0 mm, count 7, and its read is 14.0: the room
    /// 20,000 - 1,344 - 672 = 17,984 bytes buys floor((17,984 - 768) /
    /// 1,056) = 16 counts, S 7, 2 * 7 * 1.0 = 14.0, above the held 6.0 so
    /// the clamp is silent. Cell 1 then draws 10.0 mm, count 11, whose
    /// request 11 * 1,056 + 768 = 12,384 bytes fits beside the 1,344
    /// under the ceiling floor((18,656 - 768) / 1,056) = 16, and holds
    /// 96 * 11 * 2 = 2,112 bytes of its own, the held sum 1,344 + 2,112 =
    /// 3,456. Cell 0's next read reflects it: the room 20,000 - 3,456 -
    /// 672 = 15,872 bytes buys floor((15,872 - 768) / 1,056) = 14 counts,
    /// S 6, 12.0, the clamp at the held 6.0 silent again. Under the
    /// withdrawn cache the read kept 14.0, the value another cell's draw
    /// left stale. The helper drives the moved state's two requests: the
    /// request at 12.0 counts 13, inside the 14-count ceiling, and admits
    /// with its own grid, and the request one step above, 14.0 mm, counts
    /// 15 above that ceiling and refuses slab-budget.
    #[test]
    fn after_another_cell_draws_the_first_cell_s_read_reflects_it() {
        reset();
        let handle = slab_residency(138, 30, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
        });
        assert_ne!(volume_construct(138, 1), 0, "cell 1 links");
        with_worker(|worker| worker.set_slab_host_budget(20_000));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 1_344, "the count-7 slab's own held cost");
        });
        let before = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            before.to_bits(),
            14.0_f64.to_bits(),
            "the first cell's read before the other cell draws"
        );
        assert_eq!(volume_slab(handle, 1, 1, 14.0, 0.0, 0.0, 10.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 3_456, "the other cell's 2,112 beside the 1,344");
        });
        let after = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            after.to_bits(),
            12.0_f64.to_bits(),
            "the first cell's next read reflects the other cell's draw"
        );
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 14.0, after, after + 2.0, 1.0, 63);
    }

    /// D1's lead ruling after slice 3b review pass 3, option b: the
    /// control's maximum is what the cell's next request admits, on a
    /// first draw and after a re-show alike, derived from the same
    /// admission rule the request meets, so the two cannot drift. The
    /// fixture is the 4 by 3, step 1.0 volume with 30 slices, PS3.3
    /// C.7.6.2.1-1, the slab at axial index 14 so the named reach,
    /// min(14, 29 - 14) = 14, never caps the folded step count. One count
    /// costs 12 * 24 + 768 = 1,056 bytes at the first-draw term and
    /// 12 * 16 + 768 = 960 at the re-show term, one mask row set is
    /// 3 * 256 = 768 bytes, and one count's stamp and retained image are
    /// 12 * 8 = 96 bytes each. The sample count is the inclusive half
    /// window of PS3.3 C.7.6.2.1-1: thickness 6.0 at step 1.0 counts
    /// |t| <= 3.0, 7 samples, and one control step adds two counts.
    ///
    /// This row's budget is 20,000 bytes. The first draw at 6.0 mm
    /// requests 7 * 1,056 + 768 = 8,160 bytes at `held` 0 and clone 0,
    /// under the ceiling floor((20,000 - 768) / 1,056) = 18, so it
    /// admits, and the held sum then holds the cell's own stamp and image,
    /// 96 * 7 + 96 * 7 = 1,344 bytes. The shown maximum is what a fresh
    /// request meets beside that state: room 20,000 - 1,344 - 672 =
    /// 17,984 bytes, ceiling floor((17,984 - 768) / 1,056) = 16 counts,
    /// steps (16 - 1) / 2 = 7, 2 * 7 * 1.0 = 14.0 mm. A fresh request one
    /// step above, 16.0 mm, counts 17 above the 16-count ceiling and
    /// refuses slab-budget. The request at 14.0 counts 15, admits, and
    /// the held sum rises to 96 * 15 * 2 = 2,880 bytes. After the loss the
    /// mirror is cleared and the held sum is the retained image alone,
    /// 1,440 bytes, so the re-show's own ceiling at the re-show term is
    /// floor((20,000 - 1,440 - 768) / 960) = 18 and count 15 fits. The
    /// admitted re-show re-stages the stamp, the held sum returns to 2,880,
    /// and the shown maximum is the same rule at the new state: room
    /// 20,000 - 2,880 - 1,440 = 15,680 bytes, ceiling
    /// floor((15,680 - 768) / 1,056) = 14 counts, steps 6, 12.0 mm. The
    /// clamp on the shown maximum, D1's lead ruling after slice 3b
    /// review pass 4, raises it to the thickness the cell holds: the
    /// re-showed slab is 14.0 mm and a request equal to the held one
    /// short-circuits and admits, so the control shows 14.0 mm. The
    /// helper drives the re-show state's two requests: the request at
    /// 14.0 is the held request returned unchanged, the short-circuit
    /// admitting without a grid, and the request one step above, 16.0 mm,
    /// counts 17 above the ceiling floor((20,000 - 2,880 - 1,440 - 768) /
    /// 1,056) = 14 and refuses slab-budget.
    #[test]
    fn a_shown_maximum_admits_the_cells_next_request_at_20000() {
        reset();
        let handle = slab_residency(128, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(20_000));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        let before = with_worker(|worker| {
            worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| worker.shown_max_mm(cell))
        })
        .unwrap_or(None);
        assert_eq!(
            before.map(f64::to_bits),
            Some(14.0_f64.to_bits()),
            "the control's maximum is what the cell's next request \
             admits, hand-computed above"
        );
        // D2's property on the first-draw state, through the helper: the
        // request at the shown maximum admits and draws its own grid, and
        // the request one control step above refuses, both against the
        // same first-draw state, a refusal writing nothing into the cell.
        the_maximum_admits_and_a_step_above_refuses(
            handle,
            1,
            14.0,
            before.unwrap_or(0.0),
            before.unwrap_or(0.0) + 2.0,
            1.0,
            63,
        );
        // The re-show half needs the cell to hold the 14.0 mm slab the
        // maximum named. The helper's own at-maximum request has already
        // admitted 14.0 and moved the cell, so this request at 14.0 is
        // the bitwise short-circuit, returned unchanged without a grid,
        // and it is what leaves the 14.0 mm slab the re-show half needs
        // in the cell, N1's review note after slice 3b review pass 5.
        assert_eq!(
            volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, before.unwrap_or(0.0), 0),
            1,
            "the request at the shown maximum sets the re-show half up"
        );
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 2_880, "96 * 15 * 2 after the 14.0 mm draw");
        });
        held_plane_state(handle, 1, 14.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device holds the retained image alone, the stamp
        // having died with the device: the held sum is the cell's own
        // [`cell_held_bytes`], the mirror cleared, 1,440 bytes.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_440, "the retained image alone");
        });
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the identical rebuilt device readmits the slab at the \
             re-show's own term"
        );
        // The commit the wasm32 driver runs once the show has succeeded:
        // the state the rows below read is the post-show one.
        with_worker(|worker| worker.commit_reshow_slab_stamp(0));
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn,
            "the re-show recomputed no grid, the retained image being \
             its source"
        );
        // The admitted re-show re-staged the stamp, so the held sum is back
        // at 2,880 and the shown maximum is the next request's own rule
        // at that state, 12.0 mm, raised by the clamp on the shown
        // maximum, D1's lead ruling after slice 3b review pass 4, to the
        // thickness the cell holds: the re-showed slab is 14.0 mm, and a
        // request equal to the held one short-circuits and admits, so the
        // control shows 14.0 mm.
        let after = with_worker(|worker| worker.cell_slab_max_mm(0)).unwrap_or(None);
        assert_eq!(
            after.map(f64::to_bits),
            Some(14.0_f64.to_bits()),
            "the shown maximum after the re-show is what the cell's \
             next request admits, hand-computed above"
        );
        // D2's property on the re-show state, through the helper: the
        // request at the shown maximum is the held request returned
        // unchanged, the short-circuit admitting without a grid, and the
        // request one step above, 16.0 mm, counts 17 above the ceiling
        // floor((20,000 - 2,880 - 1,440 - 768) / 1,056) = 14 and refuses
        // slab-budget.
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        the_maximum_admits_and_a_step_above_refuses(
            handle,
            1,
            14.0,
            after.unwrap_or(0.0),
            after.unwrap_or(0.0) + 2.0,
            1.0,
            63,
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn,
            "neither request of the re-show state's property computed a \
             grid, the at-maximum one short-circuiting"
        );
    }

    /// D1's lead ruling after slice 3b review pass 3, option b, the
    /// review's second budget, where the correct ceilings and the
    /// pre-pass-3 ones fall in different step bins. The fixture and the
    /// byte terms are the 20,000 row's, PS3.3 C.7.6.2.1-1. The first draw
    /// at 6.0 mm requests 8,160 bytes under the ceiling
    /// floor((21,000 - 768) / 1,056) = 19 and admits, and the held sum holds
    /// the cell's own 1,344 bytes. The shown maximum: room
    /// 21,000 - 1,344 - 672 = 18,984 bytes, ceiling
    /// floor((18,984 - 768) / 1,056) = 17 counts, steps 8, 16.0 mm. The
    /// pre-pass-3 code showed 18.0 before the loss here and 16.0 after
    /// the re-show, pass 3's throwaway run printed before 18 after 16,
    /// so the 16.0 before pin is the pass 3 rule's own figure, N1's
    /// review note after slice 3b review pass 4. A fresh request one
    /// step above, 18.0 mm, counts 19 above 17 and refuses. The request
    /// at 16.0 counts 17, admits exactly at the ceiling, and the held sum
    /// rises to 96 * 17 * 2 = 3,264 bytes. After the loss the held sum is
    /// the retained image alone, 1,632 bytes, so the re-show's own
    /// ceiling at the re-show term is floor((21,000 - 1,632 - 768) / 960)
    /// = 19 and count 17 fits. The admitted re-show re-stages the stamp,
    /// the held sum returns to 3,264, and the shown maximum: room
    /// 21,000 - 3,264 - 1,632 = 16,104 bytes, ceiling
    /// floor((16,104 - 768) / 1,056) = 14 counts, steps 6, 12.0 mm,
    /// raised by the clamp on the shown maximum, D1's lead ruling after
    /// slice 3b review pass 4, to the thickness the cell holds: the
    /// re-showed slab is 16.0 mm and a request equal to the held one
    /// short-circuits and admits, so the control shows 16.0 mm. The
    /// helper drives the re-show state's two requests: the request at
    /// 16.0 is the held request returned unchanged, the short-circuit
    /// admitting without a grid, and the request one step above, 18.0 mm,
    /// counts 19 above the ceiling floor((21,000 - 3,264 - 1,632 - 768) /
    /// 1,056) = 14 and refuses slab-budget.
    #[test]
    fn a_shown_maximum_admits_the_cells_next_request_at_21000() {
        reset();
        let handle = slab_residency(129, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(21_000));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        let before = with_worker(|worker| worker.cell_slab_max_mm(0)).unwrap_or(None);
        assert_eq!(
            before.map(f64::to_bits),
            Some(16.0_f64.to_bits()),
            "the control's maximum is what the cell's next request \
             admits, hand-computed above"
        );
        assert_eq!(
            volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, before.unwrap_or(0.0) + 2.0, 0),
            0,
            "18.0 mm counts 19 above the 17-count ceiling"
        );
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        assert_eq!(
            volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, before.unwrap_or(0.0), 0),
            1,
            "a fresh request at the shown maximum admits"
        );
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 3_264, "96 * 17 * 2 after the 16.0 mm draw");
        });
        held_plane_state(handle, 1, 14.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device holds the retained image alone, the stamp
        // having died with the device: the held sum is the cell's own
        // [`cell_held_bytes`], the mirror cleared, 1,632 bytes.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_632, "the retained image alone");
        });
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the identical rebuilt device readmits the slab at the \
             re-show's own term"
        );
        // The commit the wasm32 driver runs once the show has succeeded:
        // the state the rows below read is the post-show one.
        with_worker(|worker| worker.commit_reshow_slab_stamp(0));
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn,
            "the re-show recomputed no grid, the retained image being \
             its source"
        );
        // The admitted re-show re-staged the stamp, so the held sum is back
        // at 3,264 and the shown maximum is the next request's own rule
        // at that state, 12.0 mm, raised by the clamp on the shown
        // maximum, D1's lead ruling after slice 3b review pass 4, to the
        // thickness the cell holds: the re-showed slab is 16.0 mm, and a
        // request equal to the held one short-circuits and admits, so the
        // control shows 16.0 mm.
        let after = with_worker(|worker| worker.cell_slab_max_mm(0)).unwrap_or(None);
        assert_eq!(
            after.map(f64::to_bits),
            Some(16.0_f64.to_bits()),
            "the shown maximum after the re-show is what the cell's \
             next request admits, hand-computed above"
        );
        // D2's property on the re-show state, through the helper: the
        // request at the shown maximum is the held request returned
        // unchanged, the short-circuit admitting without a grid, and the
        // request one step above, 18.0 mm, counts 19 above the 14-count
        // ceiling and refuses slab-budget.
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        the_maximum_admits_and_a_step_above_refuses(
            handle,
            1,
            14.0,
            after.unwrap_or(0.0),
            after.unwrap_or(0.0) + 2.0,
            1.0,
            63,
        );
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn,
            "neither request of the re-show state's property computed a \
             grid, the at-maximum one short-circuiting"
        );
    }

    /// D1's lead ruling after slice 3b review pass 4, the refusal scenario
    /// the review drove: a refusal leaves the cell's state unchanged, so
    /// the maximum the refusal reports is the maximum the state already
    /// showed, and a fresh request at that maximum admits. The fixture and
    /// the byte terms are the 20,000 row's, PS3.3 C.7.6.2.1-1: one count
    /// costs 12 * 24 + 768 = 1,056 bytes and the mask row set is 768. The
    /// 6.0 mm draw admits and the shown maximum is 14.0: the fold charges
    /// count 7's own stamp and image, 672 + 672 = 1,344 bytes, beside the
    /// 672 clone, so the room is 20,000 - 1,344 - 672 = 17,984 bytes, the
    /// ceiling floor((17,984 - 768) / 1,056) = 16 counts, S 7, and
    /// 2 * 7 * 1.0 = 14.0. The 16.0 mm request counts 17 above that
    /// ceiling and refuses, and the refusal must not fold its own count
    /// 17 stamp and image into the state it leaves: the maximum it reports
    /// stays 14.0, and the fresh request at 14.0 counts 15, inside the
    /// 16-count ceiling, and admits.
    #[test]
    fn a_refusal_reports_the_maximum_the_state_already_showed() {
        reset();
        let handle = slab_residency(130, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(20_000));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        let before = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            before.to_bits(),
            14.0_f64.to_bits(),
            "the control's maximum after the 6.0 mm draw"
        );
        // One step above the shown maximum refuses, and the refusal must
        // leave the shown maximum where the state left it.
        assert_eq!(
            volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, before + 2.0, 0),
            0,
            "16.0 mm counts 17 above the 16-count ceiling"
        );
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        let after = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            after.to_bits(),
            before.to_bits(),
            "the refusal reports the maximum the state already showed"
        );
        // D2's property on the refusal state, through the helper: the
        // request at the shown maximum is a real admission, the 14.0 mm
        // request differing from the held 6.0 mm slab, so the
        // blend-change short-circuit never fires and the grid is computed
        // once more, and the request one step above refuses.
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 14.0, before, before + 2.0, 1.0, 63);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn + 1,
            "the request at the shown maximum draws its own grid, the \
             step above computing none"
        );
    }

    #[test]
    fn the_refusals_maximum_prices_the_own_stamp() {
        // S2's lead ruling after slice 3b review pass 5: the refusal's
        // maximum prices the requesting cell's own stamp clone, the term
        // the next request takes, and a budget where that 672-byte term
        // moves the refusal's own step goes red when the refusal call
        // drops it. The fixture and the byte terms are the 20,000 row's,
        // PS3.3 C.7.6.2.1-1: one count costs 12 * 24 + 768 = 1,056 bytes,
        // one mask row set is 768, and one count's stamp and retained
        // image are 96 bytes each. The budget is 17,984 bytes. The 6.0 mm
        // draw counts 7, requests 8,160 bytes under the ceiling
        // floor((17,984 - 768) / 1,056) = 16, and admits, the held sum 672 +
        // 672 = 1,344 bytes, and the shown maximum is 12.0: room
        // 17,984 - 1,344 - 672 = 15,968 bytes, ceiling
        // floor((15,968 - 768) / 1,056) = 14, S 6, 2 * 6 * 1.0 = 12.0.
        // The 16.0 mm request counts 17 above that ceiling and refuses
        // slab-budget, and the refusal's maximum prices the same state
        // the refusal leaves, the clone charged: 12.0 again, the request
        // naming the held frame so the clamp's input is the held 6.0 and
        // stays silent. With the clone dropped from the refusal's call
        // the room is 17,984 - 1,344 = 16,640 bytes, the ceiling
        // floor((16,640 - 768) / 1,056) = 15, S 7, and the refusal
        // reports 14.0, red against the pin. The helper drives the
        // refusal state's two requests: the request at 12.0 counts 13,
        // inside the 14-count ceiling, and admits with its own grid, and
        // the request one step above, 14.0 mm, counts 15 and refuses
        // slab-budget.
        reset();
        let handle = slab_residency(134, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(17_984));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        // The admission and the read both sum the cells' own
        // [`cell_held_bytes`], S2's lead ruling after slice 3b review pass
        // 7: 672 + 672 = 1,344.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_344, "the count-7 slab's own held cost");
        });
        let before = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            before.to_bits(),
            12.0_f64.to_bits(),
            "the shown maximum after the 6.0 mm draw"
        );
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 16.0, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        // The refusal's own field, the reply's own copy, D1 and S1's lead
        // ruling after slice 3b review pass 6: the same 12.0 the state's
        // read computes, the clone charged.
        assert_eq!(
            volume_refusal_max(),
            Some(12.0),
            "the refusal's own field prices the state's own stamp clone"
        );
        let after = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            after.to_bits(),
            12.0_f64.to_bits(),
            "the refusal's maximum prices the state's own stamp clone"
        );
        // D2's property on the refusal state, through the helper: the
        // request at the shown maximum admits with its own grid, and the
        // request one step above refuses.
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 14.0, after, after + 2.0, 1.0, 63);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn + 1,
            "the request at the shown maximum draws its own grid, the \
             step above computing none"
        );
    }

    #[test]
    fn a_thin_slab_s_reshow_shows_the_next_rule_at_its_own_fold() {
        // S1's lead ruling after slice 3b review pass 5: the re-show
        // prices the state as it stands, the re-showing cell's own term
        // the retained image alone after the loss, its stamp having died
        // with the device, and a re-show of a slab thinner than the shown
        // maximum is where that term moves the step, the clamp staying
        // silent. The fixture and
        // the byte terms are the 20,000 row's, PS3.3 C.7.6.2.1-1: one
        // count costs 12 * 24 + 768 = 1,056 bytes at the first-draw term
        // and 12 * 16 + 768 = 960 at the re-show term, one mask row set
        // is 3 * 256 = 768 bytes, and one count's stamp and retained
        // image are 12 * 8 = 96 bytes each. The sample count is the
        // inclusive half window: thickness 6.0 at the 1.0 mm step counts
        // |t| <= 3.0, 7 samples. The budget is 18,624 bytes, tuned so the
        // correct post-reshow ceiling sits a full count above the mutated
        // one. The 6.0 mm draw requests 7 * 1,056 + 768 = 8,160 bytes and
        // admits, the held sum 672 + 672 = 1,344 bytes, and the shown maximum
        // is 14.0: room 18,624 - 1,344 - 672 = 16,608 bytes, ceiling
        // floor((16,608 - 768) / 1,056) = 15, S (15 - 1) / 2 = 7,
        // 2 * 7 * 1.0 = 14.0, above the held 6.0 so the clamp is silent.
        // After the loss the entries clear the stamp mirror and the held
        // sum is the retained image alone, 96 * 7 = 672 bytes, and the
        // re-show admits at the re-show term, count 7's request
        // 7 * 960 + 768 = 7,488 bytes under the ceiling
        // floor((18,624 - 672 - 768) / 960) = 17. The shown maximum
        // prices the state the re-show leaves: the held sum is
        // 96 * 7 * 2 = 1,344 bytes,
        // the room 18,624 - 1,344 - 672 = 16,608, the ceiling 15, S 7,
        // and the shown maximum 14.0, above the re-shown 6.0 slab so the
        // clamp is silent again. The helper drives the
        // re-show state's two requests: the request one step above,
        // 16.0 mm, counts 17 above the 15-count ceiling and refuses
        // slab-budget, and the request at 14.0 counts 15, admits exactly
        // at the ceiling with its own grid, the re-shown request being
        // the held 6.0 slab and no short-circuit firing.
        reset();
        let handle = slab_residency(133, 30, 1.0);
        with_worker(|worker| worker.set_slab_host_budget(18_624));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        // The admission and the read both sum the cells' own
        // [`cell_held_bytes`], S2's lead ruling after slice 3b review pass
        // 7: 672 + 672 = 1,344.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_344, "the count-7 slab's own held cost");
        });
        let before = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            before.to_bits(),
            14.0_f64.to_bits(),
            "the shown maximum after the 6.0 mm draw"
        );
        held_plane_state(handle, 1, 14.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device holds the retained image alone, the stamp
        // having died with the device: the held sum is the cell's own
        // [`cell_held_bytes`], the mirror cleared, 672 bytes.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 672, "the retained image alone");
        });
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the identical rebuilt device readmits the thin slab at the \
             re-show's own term"
        );
        // The commit the wasm32 driver runs once the show has succeeded:
        // the state the rows below read is the post-show one.
        with_worker(|worker| worker.commit_reshow_slab_stamp(0));
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn,
            "the re-show recomputed no grid, the retained image being \
             its source"
        );
        // The admitted re-show re-staged the stamp, so the held sum is back
        // at 1,344 and the shown maximum is the next request's own rule
        // at that state, the re-staged stamp back in the sum making the
        // count.
        with_worker(|worker| {
            let held = worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(cell_held_bytes)
                .unwrap_or(0);
            assert_eq!(held, 1_344, "the re-staged stamp beside the image");
        });
        let after = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            after.to_bits(),
            14.0_f64.to_bits(),
            "the thin slab's re-show prices its own term at the retained \
             image alone"
        );
        // D2's property on the re-show state, through the helper: the
        // request at the shown maximum admits with its own grid, and the
        // request one step above refuses.
        let drawn = with_worker(|worker| worker.slab_sample_calls).unwrap_or(0);
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 14.0, after, after + 2.0, 1.0, 63);
        assert_eq!(
            with_worker(|worker| worker.slab_sample_calls).unwrap_or(0),
            drawn + 1,
            "the request at the shown maximum draws its own grid, the \
             step above computing none"
        );
    }

    /// The re-show admission's `held` against a non-zero sum, the
    /// coverage gap fix round 7 reported: setting the re-show admission's
    /// `held` to 0 left every row green, because no row pinned the
    /// re-show against another cell's held bytes. The fixture is the
    /// 4 by 3, step 1.0 volume with 30 slices, PS3.3 C.7.6.2.1-1, the
    /// slabs at axial index 14 so the named reach, min(14, 29 - 14) = 14,
    /// never caps the step count. One count costs 12 * 24 + 768 = 1,056
    /// bytes at the first-draw term and 12 * 16 + 768 = 960 at the
    /// re-show term, one mask row set is 3 * 256 = 768 bytes, and one
    /// count's stamp and retained image are 12 * 8 = 96 bytes each. The
    /// budget is 12,384 bytes. Cell 0 draws 10.0 mm, count 11
    /// (|t| <= 5.0), whose request 11 * 1,056 + 768 = 12,384 bytes
    /// admits exactly at the ceiling floor((12,384 - 768) / 1,056) = 11,
    /// and holds 96 * 11 * 2 = 2,112 bytes. Cell 1 draws 6.0 mm, count 7,
    /// whose request 7 * 1,056 + 768 = 8,160 bytes fits beside the 2,112
    /// under the ceiling floor((12,384 - 2,112 - 768) / 1,056) = 9, and
    /// holds 96 * 7 * 2 = 1,344 more, the held sum 2,112 + 1,344 = 3,456.
    /// After the loss both stamp mirrors are cleared and the held sum is the
    /// retained images alone, 1,056 + 672 = 1,728 bytes. The re-show of
    /// cell 0's count-11 slab charges the re-show term beside the sum:
    /// the ceiling floor((12,384 - 1,728 - 768) / 960) = 10 counts, one
    /// short of the 11 the request names, so the re-show refuses
    /// slab-budget and the fallback clears the cell's slab state. With
    /// the admission's `held` 0 the ceiling
    /// floor((12,384 - 0 - 768) / 960) = 12 covers the count, so the
    /// re-show admits and the row goes red. The other cell's 672 held
    /// bytes are the whole margin.
    #[test]
    fn the_reshow_s_held_sum_prices_the_other_cell_s_slab() {
        reset();
        let handle = slab_residency(139, 30, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
        });
        assert_ne!(volume_construct(139, 1), 0, "cell 1 links");
        with_worker(|worker| worker.set_slab_host_budget(12_384));
        assert_eq!(volume_slab(handle, 0, 1, 14.0, 0.0, 0.0, 10.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 2_112, "the count-11 slab's own held cost");
        });
        assert_eq!(volume_slab(handle, 1, 1, 14.0, 0.0, 0.0, 6.0, 0), 1);
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 3_456, "the other cell's 1,344 beside the 2,112");
        });
        held_plane_state(handle, 1, 14.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(
            entries.iter().copied().find(|entry| entry.viewport == 0),
            "the first cell's entry",
        );
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device holds the retained images alone, the stamps
        // having died with it: 1,056 + 672 = 1,728 bytes.
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 1_728, "the retained images alone");
        });
        drained_events();
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_err()).unwrap_or(true),
            "the other cell's 672 held bytes push the count-11 re-show \
             one count over the budget"
        );
        let events = drained_events();
        assert_eq!(events.len(), 1, "the refused re-show names its refusal");
        assert_eq!(event(&events, 0).1, 0, "the refusal names its viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(handle).to_le_bytes(),
            "the refusal names the residency the entry drew from"
        );
        assert_eq!(refusal_code(&events, 0), 63, "slab-budget's code");
        // The fallback state: the cell shows the plane, so the slab state
        // clears, the mirror with it.
        let (slab_gone, stamp_gone) = with_worker(|worker| {
            let cell = worker.cells.first().and_then(Option::as_ref);
            (
                cell.map(|cell| cell.slab.is_none()),
                cell.map(|cell| cell.slab_stamp.is_none()),
            )
        })
        .unwrap_or((None, None));
        assert_eq!(
            slab_gone,
            Some(true),
            "the refused re-show falls back to the plane"
        );
        assert_eq!(
            stamp_gone,
            Some(true),
            "the staged stamp clears with the graph's dropped binding"
        );
    }

    #[test]
    fn the_zero_ceiling_return_names_the_held_thickness() {
        // S2's lead ruling after slice 3b review pass 5: the shared
        // rule's zero-ceiling return is reachable on the refusal path,
        // for a cell that holds a slab once another cell's held slab
        // leaves
        // no room for one count, and it must name the held thickness,
        // the short-circuit still admitting the held request at the held
        // frame. The fixture is 4 by 3 at the 1.0 mm step with 9 slices,
        // PS3.3 C.7.6.2.1-1, the slabs at axial index 4 so the named
        // reach, min(4, 8 - 4) = 4, never caps the step count. One count
        // costs 12 * 24 + 768 = 1,056 bytes, one mask row set is 768, and
        // one count's stamp and retained image are 96 bytes each. The
        // budget is 2,200 bytes. Cell 0 draws thickness 0.5, count 1
        // (|0| <= 0.25, the centre sample alone), whose request
        // 1 * 1,056 + 768 = 1,824 bytes admits under the ceiling
        // floor((2,200 - 768) / 1,056) = 1, and holds 96 + 96 = 192
        // bytes, its shown maximum 0.5: the fold buys one count, S 0,
        // the computed 0.0 raised by the clamp to the held 0.5. Cell 1
        // draws 0.5 too, whose request 1,824 bytes fits beside the 192,
        // room 2,008, ceiling floor((2,008 - 768) / 1,056) = 1, and
        // holds 192 more, the held sum 384 bytes. A request at cell 0's held
        // frame, thickness 2.5, counts 3 (|1 * 1.0| = 1.0 <= 1.25, one
        // step), whose one step is inside the reach, but whose room is
        // 2,200 - 384 - 96 = 1,720 bytes: the ceiling
        // floor((1,720 - 768) / 1,056) = 0, no count fits beside the
        // other cell's held slab, so the request refuses slab-budget and the
        // zero-ceiling return names the held thickness, 0.5, the value
        // the state already showed. With the return 0.0 the refusal
        // writes a maximum below the held slab and the row goes red. The
        // helper drives the refusal state's two requests at the held
        // frame: the request at 0.5 is the held request returned
        // unchanged, the short-circuit admitting without a grid, and the
        // request one step above, 2.5 mm, refuses slab-budget again.
        reset();
        let handle = slab_residency(135, 9, 1.0);
        with_worker(|worker| {
            assert!(
                worker.bind_gpu_cell(1, 8.0, 8.0, 1.0).is_ok(),
                "cell 1 binds"
            );
        });
        assert_ne!(volume_construct(135, 1), 0, "cell 1 links");
        with_worker(|worker| worker.set_slab_host_budget(2_200));
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 0.5, 0), 1);
        assert_eq!(volume_slab(handle, 1, 1, 4.0, 0.0, 0.0, 0.5, 0), 1);
        // The admission and the read both sum every cell's own
        // [`cell_held_bytes`], S2's lead ruling after slice 3b review pass
        // 7: 192 + 192 = 384.
        with_worker(|worker| {
            let held = worker
                .cells
                .iter()
                .flatten()
                .map(cell_held_bytes)
                .sum::<u64>();
            assert_eq!(held, 384, "the two count-1 slabs' own held cost");
        });
        let before = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            before.to_bits(),
            0.5_f64.to_bits(),
            "the clamp raises the one-count state's computed 0.0 to the \
             held 0.5"
        );
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 2.5, 0), 0);
        assert_eq!(volume_refusal_code(), 63, "slab-budget");
        // The refusal's own field, the reply's own copy, D1 and S1's lead
        // ruling after slice 3b review pass 6: the zero-ceiling return
        // names the held 0.5 at the held frame, the clamp's input.
        assert_eq!(
            volume_refusal_max(),
            Some(0.5),
            "the refusal's own field names the held thickness at the \
             zero ceiling"
        );
        let after = with_worker(|worker| worker.cell_slab_max_mm(0))
            .unwrap_or(None)
            .unwrap_or(-1.0);
        assert_eq!(
            after.to_bits(),
            0.5_f64.to_bits(),
            "the zero-ceiling return names the held thickness"
        );
        the_maximum_admits_and_a_step_above_refuses(handle, 1, 4.0, after, after + 2.0, 1.0, 63);
    }

    /// S1's lead ruling after slice 3b review pass 1: the re-show's clone
    /// term is 0, the recovery having dropped every graph slab binding
    /// before it, slice 2b's D3 ruling. The fixture and the byte rule are
    /// the exact-budget row's, PS3.3 C.7.6.2.1-1, with the budget one byte
    /// above the re-show's own peak: the retained image in `held`,
    /// 4 * 3 * 7 * 8 = 672 bytes, plus count 7's re-show request at the
    /// image-free per-sample term, 7 * (12 * 16 + 768) + 768 = 7,488
    /// bytes, plus the stamp the mutation would clone, 672 bytes, is
    /// 8,832, so the budget is 8,831. The re-show admits with the clone
    /// term 0. With the cell's own stamp charged as the clone the room
    /// buys 6 counts and the re-show refuses slab-budget, so the row goes
    /// red under a non-zero clone.
    #[test]
    fn the_slab_reshows_clone_term_is_the_nothing_the_recovery_left() {
        reset();
        let handle = slab_residency(121, 9, 1.0);
        let row_set = slab_row_bytes(4) * u64::from(3_u32);
        let per_count = u64::from(4_u32) * u64::from(3_u32) * SLAB_SAMPLE_HOST_BYTES + row_set;
        let stamp = u64::from(4_u32) * u64::from(3_u32) * 7 * SLAB_STAMP_SAMPLE_BYTES;
        with_worker(|worker| {
            worker.set_slab_host_budget(7 * per_count + row_set + stamp - 1);
        });
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        // The rebuilt device holds the retained image alone, the stamp
        // having died with the old device: `held` is the cell's
        // `slab_stamp` mirror, cleared, plus the image from `cell.slab`,
        // S2's rule.
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the re-show admits with the clone term the recovery left, \
             nothing"
        );
    }

    /// S5's lead ruling after slice 3b review pass 1, the admitted path:
    /// the mirror follows the graph through recovery, and the admitted
    /// re-show sets it beside the admission. `reshow_entries` clears the
    /// mirror, the device's slab bindings having died with the device,
    /// and the admitted re-show re-stages the retained grid, so the
    /// mirror takes the retained grid's own dimensions back, 4 by 3 with
    /// 7 samples for the fixture's 6.0 mm at the 1.0 mm step, PS3.3
    /// C.7.6.2.1-1. Slice 4's timing, the pass 2 nitpick after slice 3b
    /// review pass 2: the admission sets no mirror, the graph holding no
    /// binding until the re-show's show succeeds, so the row reads the
    /// mirror `None` after the admitted admission and `Some` only after
    /// the commit the wasm32 driver runs at that point, the commit being
    /// host-callable. The row goes red with the commit's set moved back
    /// into the admission, the mirror naming a binding the graph does
    /// not hold.
    #[test]
    fn an_admitted_slab_reshow_sets_the_stamp_mirror() {
        reset();
        let handle = slab_residency(123, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        let entry = require(entries.first().copied(), "the slab cell's entry");
        let slab = require(entry.slab, "the entry's slab request");
        assert_eq!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab_stamp.is_none())),
            Some(Some(true)),
            "the device's bindings died with it, so the entries clear the \
             mirror"
        );
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_ok()).unwrap_or(false),
            "the re-show admits"
        );
        assert_eq!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab_stamp.is_none())),
            Some(Some(true)),
            "the admission sets no mirror, the graph holding no binding \
             until the show succeeds"
        );
        // The commit the wasm32 driver runs once the re-show's show has
        // succeeded: the mirror takes the retained grid's own dimensions
        // back.
        with_worker(|worker| worker.commit_reshow_slab_stamp(0));
        let stamp = with_worker(|worker| {
            worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .and_then(|cell| cell.slab_stamp)
        });
        assert_eq!(
            stamp.flatten().map(|s| (s.width, s.height, s.sample_count)),
            Some((4, 3, 7)),
            "the committed re-show sets the mirror to the retained grid's \
             own dimensions"
        );
    }

    /// S5's lead ruling after slice 3b review pass 1, the refused path:
    /// the mirror clears with the cell's slab state, so the next slab
    /// request charges no clone the graph does not hold. The entry is
    /// hand-built, the driver's own shape, because the refusal's clear is
    /// the re-show's own update and the row drives it without the
    /// entries' blanket clear. The rebuilt device's 3D texture limit
    /// shrank below the plane's 4 columns, so the admission refuses
    /// slab-extent, and the mirror goes from the drawn stamp to None.
    #[test]
    fn a_refused_slab_reshow_clears_the_stamp_mirror() {
        reset();
        let handle = slab_residency(124, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        with_worker(|worker| worker.set_slab_max_tex_3d(2));
        let entry = ReshowEntry {
            viewport: 0,
            residency: u64::from(handle),
            request: PlaneRequest::Named(PlaneName::Axial, 4),
            base: PlaneName::Axial,
            generation: 1,
            stamp: PlaneStamp::new(1, 4.0, 0.0, 0.0),
            slab: Some(SlabRequest {
                mode: 1,
                index: 4.0,
                horizontal: 0.0,
                vertical: 0.0,
                thickness_mm: 6.0,
                blend: 0,
            }),
        };
        let slab = require(entry.slab, "the entry's slab request");
        assert!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab_stamp.is_some()))
            .unwrap_or(None)
            .unwrap_or(false),
            "the drawn slab's mirror stands before the refusal"
        );
        assert!(
            with_worker(|worker| worker.reshow_slab(&entry, slab).is_err()).unwrap_or(true),
            "the rebuilt device refuses the slab"
        );
        assert_eq!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab_stamp.is_none())),
            Some(Some(true)),
            "the refused re-show clears the mirror with the slab state"
        );
    }

    /// S5's lead ruling after slice 3b review pass 1, the slab-then-plane
    /// cell: the recovery re-shows no slab for it, so the mirror clears
    /// with the entries, the graph's binding having died with the device
    /// and nothing re-staging it. The plane path's success arm leaves the
    /// mirror standing, ruling D5, which is the state the entries clear.
    /// The row goes red with the entries' clear removed.
    #[test]
    fn the_entries_clear_a_slab_then_plane_cells_stamp_mirror() {
        reset();
        let handle = slab_residency(125, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        held_plane_state(handle, 1, 4.0);
        // The plane path's success arm on a GPU cell: the held slab's
        // worker state clears and the staged stamp stays, ruling D5.
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            cell.slab = None;
            assert!(
                cell.slab_stamp.is_some(),
                "the plane path leaves the mirror standing, ruling D5"
            );
        });
        let entries = with_worker(|worker| Some(worker.reshow_entries()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(entries.len(), 1, "the plane cell still re-shows");
        assert!(
            entries
                .first()
                .map(|entry| entry.slab.is_none())
                .unwrap_or(false),
            "the plane cell's entry names no slab"
        );
        assert_eq!(
            with_worker(|worker| worker
                .cells
                .first()
                .and_then(Option::as_ref)
                .map(|cell| cell.slab_stamp.is_none())),
            Some(Some(true)),
            "the entries clear the mirror the recovery will not re-stage"
        );
    }

    /// AC20's second half: the slab refusal is the slab cell's own. A cell
    /// at thickness 0 holds no slab, so the probe is F-203's value record.
    /// The held plane is the fixture's axial plane at slice index 1, whose
    /// pixel `(0, 0)` is voxel `(i = 0, j = 0, k = 1)`, stored value
    /// `k + 10j + i` = 1 by the fixture's own rule, and the fixture's
    /// rescale is the identity, so the modality value is 1.0, PS3.3
    /// C.7.6.2.1-1 and C.11.1.
    #[test]
    fn the_probe_at_thickness_zero_is_f_203s() {
        reset();
        let handle = slab_residency(113, 9, 1.0);
        held_plane_state(handle, 1, 1.0);
        let record = volume_probe(handle, 0, 0, 0);
        assert_eq!(record.len(), 36, "the probe's fixed value record");
        assert_eq!(
            record
                .get(0..8)
                .map(|slot| slot.to_vec())
                .unwrap_or_default(),
            u64::from(handle).to_le_bytes().to_vec(),
            "the value record names the residency"
        );
        assert_eq!(
            record
                .get(8..12)
                .map(|slot| f32::from_le_bytes(slot.try_into().unwrap_or([0_u8; 4])).to_bits())
                .unwrap_or(0),
            1.0_f32.to_bits(),
            "the probe answers the held plane's own value, never a refusal"
        );
    }

    /// N4's lead ruling after slice 3b review pass 1: the probe answers
    /// F-203's value record for a cell that held a slab and then a plane,
    /// the sequence the AC means, driven at the state the plane path's
    /// success arm leaves behind on a GPU cell, the clone-term row's own
    /// pattern. The staged stamp's mirror stays, ruling D5, and the probe
    /// keys on the held slab state, not the mirror, so the record is the
    /// plane's own value and not a slab-probe refusal.
    #[test]
    fn the_probe_after_slab_then_plane_is_f_203s() {
        reset();
        let handle = slab_residency(126, 9, 1.0);
        assert_eq!(volume_slab(handle, 0, 1, 4.0, 0.0, 0.0, 6.0, 0), 1);
        // The plane path's success arm on a GPU cell, the plane the
        // controls re-ask at thickness 0: the held slab's worker state
        // clears and the staged stamp stays, ruling D5.
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the gpu-shaped cell is bound");
            };
            cell.slab = None;
            assert!(
                cell.slab_stamp.is_some(),
                "the plane path leaves the mirror standing, ruling D5"
            );
        });
        held_plane_state(handle, 1, 4.0);
        let record = volume_probe(handle, 0, 0, 0);
        assert_eq!(record.len(), 36, "the probe's fixed value record");
        // The held plane is the fixture's axial plane at slice index 4,
        // whose pixel `(0, 0)` is voxel `(i = 0, j = 0, k = 4)`, stored
        // value `k + 10j + i` = 4 by the fixture's own rule, and the
        // fixture's rescale is the identity, so the modality value is
        // 4.0, PS3.3 C.7.6.2.1-1 and C.11.1.
        assert_eq!(
            record
                .get(8..12)
                .map(|slot| f32::from_le_bytes(slot.try_into().unwrap_or([0_u8; 4])).to_bits())
                .unwrap_or(0),
            4.0_f32.to_bits(),
            "the probe answers the plane's own value after the slab, then \
             plane sequence"
        );
    }

    /// F-253's payload rule: the presented event's bytes 28..32 carry the
    /// drawn slab's thickness as an f32, read from the graph's held_slab
    /// after the tick, never from the request. The cell here holds a
    /// request for 3.0 mm while the tick's record names the slab the
    /// graph actually staged, 5.0 mm, so a payload written from the
    /// request reads 3.0 and this row is red. The row's second half is
    /// the tier C present, a `DrawnFrame::Slot` carrying the plane stamp
    /// the slot presented and no slab, and its payload thickness is 0.0
    /// even on the cell that holds the slab request, because the frame
    /// names no slab.
    #[test]
    fn the_presented_thickness_is_the_held_slabs_after_the_tick() {
        reset();
        stage_ac1(112, "1", "0");
        bind_cpu_cells(1, 8.0, 8.0);
        let handle = volume_construct(112, 0);
        assert_ne!(handle, 0);
        let centre = with_worker(|worker| {
            let id = u64::from(handle);
            let residency = worker
                .residencies
                .iter()
                .find(|residency| residency.id == id)
                .unwrap_or_else(|| unreachable!("the fixture handle names a residency"));
            // The centre plane the slab's own still frame names, read
            // through the one resolution the named plane answers, the
            // stand-in's read being the cursor's, D1's lead ruling after
            // the sprint merge review.
            let plane = named_plane(&residency.volume, PlaneName::Axial, 1)
                .unwrap_or_else(|error| unreachable!("the axial centre resolves: {error:?}"));
            ObliquePlane {
                origin: plane.origin,
                row: plane.row,
                column: plane.column,
                columns: plane.image.width,
                rows: plane.image.height,
                column_mm: plane.image.column_mm,
                row_mm: plane.image.row_mm,
            }
        })
        .unwrap_or_else(|| unreachable!("the worker thread local is always present"));
        with_worker(|worker| {
            let Some(Some(cell)) = worker.cells.get_mut(0) else {
                unreachable!("the cpu cell is bound");
            };
            cell.slab = Some(CellSlab {
                plane: SlabPlane {
                    origin_index: [0.0, 0.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    column: [1.0, 0.0, 0.0],
                    row: [0.0, 1.0, 0.0],
                    width: 4,
                    height: 3,
                    column_mm: 1.0,
                    row_mm: 1.0,
                },
                centre,
                image: SlabImage {
                    width: 4,
                    height: 3,
                    step_mm: 1.0,
                    index_step: [0.0, 0.0, 1.0],
                    sample_count: 3,
                    samples: vec![PlaneSample::Present(1.0); 36],
                },
                blend: 0,
                thickness_mm: 3.0,
                mode: 1,
                index: 1.0,
                horizontal: 0.0,
                vertical: 0.0,
                row_patient: [1.0, 0.0, 0.0],
                column_patient: [0.0, 1.0, 0.0],
            });
        });
        with_worker(|worker| {
            worker.report_drawn(
                0,
                u64::from(handle),
                Some(0),
                DrawnFrame::Gpu(GpuFrame {
                    stamp: Some(PlaneStamp::new(1, 1.0, 0.0, 0.0)),
                    slab_thickness: Some(5.0_f32),
                }),
            );
        });
        let events = drained_events();
        assert_eq!(events.len(), 1, "the drawn frame landed its one event");
        let payload = event(&events, 0).2;
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&payload, 28)).to_bits(),
            5.0_f32.to_bits(),
            "the thickness is the tick's held_slab record, never the \
             request's 3.0 mm"
        );
        with_worker(|worker| {
            worker.report_drawn(
                0,
                u64::from(handle),
                Some(0),
                DrawnFrame::Slot(PlaneStamp::new(1, 1.0, 0.0, 0.0)),
            );
        });
        let events = drained_events();
        assert_eq!(
            f32::from_le_bytes(payload_bytes::<4>(&event(&events, 0).2, 28)).to_bits(),
            0.0_f32.to_bits(),
            "a plane draw's payload thickness is 0.0"
        );
    }
}
