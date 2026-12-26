//! The staged remote decode route, F-202 Scope item 1.
//!
//! One WADO-RS instance body is staged into a ticketed slot, parsed exactly
//! once through the bounded [`DicomwebSource::consume_borrowed`] seam, and
//! then decoded frame by frame into pre-sized buffers. The three things the
//! slot, the samples and the record live in are separate by design, per the
//! plan's S9 answer: the body's ticket slot holds the encoded bytes from
//! [`StagedDecode::stage_body`] until [`StagedDecode::release_body`], the
//! sample buffer is pre-sized at stage time from the resolved sample kind,
//! and the 76-byte facts record lives in its own buffer. No route-owned
//! buffer is allocated per frame step.
//!
//! F-265 adds an exclusive waveform source variant. Its stage keeps only
//! the completed shared WFM1 record and proven UID triple. It releases the
//! parsed object, multipart body and boundary before publication, and never
//! prepares image dimensions, frame metadata or a codec for that variant.
//!
//! Pixel arithmetic exists once, in `ocelli-pixel` and the codec registry.
//! This module calls it: `StoredPixelDescription::unpack` unpacks,
//! `ModalityTransform::apply` is stage 1, `ColorTransform::map_into` is
//! stage 4 with the F-240 ICC subset attached, and the per-frame rescale,
//! window slots, function and both LUT Sequence items come from
//! `ocelli_dicom`'s shared frame-presentation resolvers. Nothing here
//! re-derives a LUT formula.
//!
//! F-300. A monochrome frame's Modality LUT Sequence item is stage 1,
//! built once at stage time into `ModalityTransform`, so its samples leave
//! this module already through the table and every window the record
//! carries is in the table's output units, PS3.3 C.11.1. A VOI LUT Sequence
//! item governs stage 2 over a pair, PS3.3 C.11.2, as `open_frame` decides.
//! It is not applied here: the record names it with `window_source` 5 and
//! the item travels beside the samples as the VOI LUT wire, which the
//! render session installs into its chain. A colour frame carrying either
//! item is still refused by name, because both stages are monochrome
//! stages on this route.
//!
//! The deliberate policy differences from `ocelli_dicom::open_frame` are
//! preserved, not merged away: the first position-paired slot holding
//! both a centre and a width is selected rather than slot 0, and empty
//! slots stay in place per PS3.3 C.11.2.1.2.2.
//!
//! Slot rules mirror `session.rs`'s bulk rules, which this build cannot
//! link because `session` is render-worker only: one outstanding slot, a
//! second `alloc` returns 0 and keeps the first, [`MAX_STAGED_BYTES`]
//! bounds the size, and the ticket, not the address, is the authorization.
//! The two constants carry the same 64 MiB value by declaration. The decode
//! build compiles neither file against the other, so the equality is pinned
//! by review and named here rather than by a shared constant.
//!
//! Stage 1 is a monochrome stage on this route, as it is in the local
//! colour recipe: colour and palette samples map to display RGB through
//! stage 4's own sample scale, and no modality transform is applied to
//! them. Per D-29 the colour surface applies no window, so a colour frame
//! whose file names no usable window pair is recorded with `window_source`
//! 1, zero centre and width and the automatic index, the record's
//! "no window applied" form. The page never applies a window to colour.
//! This row is documented here because the plan's record table does not
//! name a colour no-window case.
//!
//! A pair-less monochrome frame whose image's own automatic window
//! refuses, through a padding range that cannot be read, PS3.3
//! C.7.5.1.1.2, or an automatic window the pool refuses, is not a frame
//! refusal. F-300: it records the range window, `window_source` 3,
//! LINEAR_EXACT over the frame's post-modality minimum and maximum, and
//! every pair-less monochrome frame that the PET rule does not window
//! records it under the range rule of [`StagedDecode::set_window_rules`].
//! A frame whose post-modality values are all equal forms no window,
//! because LINEAR_EXACT needs `w > 0`, and is recorded with
//! `window_source` 2 and the no-window disposition, so the samples still
//! transfer and a series or request window the page sends can still draw
//! it. The folder viewer's workers admit codes 0 to 3 and 5, drawing a
//! code 5 frame through the VOI LUT wire its frame message carries, and
//! refuse 4, because they never turn the PET rule on.

// Tag and VR are ocelli-dicom's own public re-exports. Every pixel-chain
// type is ocelli-pixel's, because the LUT chain exists once, there. This
// crate names none of the raw dicom-rs value types: the object accessors it
// already publishes answer the byte and word questions.
use crate::decode_support::{self, EncodedFrames, PIXEL_DATA, SharedCodecError};
use crate::remote_waveform::{self, StagedWaveform};

use core::fmt::Write as _;

use ocelli_cache::{ContentId, compact_word};
use ocelli_codec::{
    DecodePhotometricInterpretation, DecodeSampleLayout, FrameDesc, FrameDescInput, PixelDataVr,
    Registry,
};
use ocelli_core::Stored;
use ocelli_dicom::{
    DefaultDicomObject, DicomwebSource, DispatchPath, DisplayAspectSource, DisplayAspectStatus,
    ExpectedInstanceIdentity, FrameDisplayAspect, FrameLutIndex, FrameMaskOutcome,
    FramePresentationError, FunctionalGroupSource, MetadataSet, MetadataValue, MultiframeMetadata,
    OverlayReason, ParsedDicom, PixelDataEdit, PixelValueLengths, RecordedPixel, SourceBatch,
    SourceError, SourceResponseKind, SourceResponseLimits, Tag, VR, first_usable_window_index,
    frame_display_aspect, frame_lut_tables, frame_presentation_mask, frame_rescale,
    frame_voi_function, frame_window_slots, has_icc_profile, icc_profile, instance_identity,
    metadata_rows_json_parsed_with_pixel_lengths, palette_color_lut, project_metadata,
    requested_instance_identity,
};
#[cfg(any(test, not(target_arch = "wasm32")))]
use ocelli_dicom::{
    ParseError, ParseLimits, check_conformance_json_bounded, parse_part10_with_limits,
};
use ocelli_pixel::{
    ByteOrder, ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, IccError,
    IccProfile, IccTransform, ImageDimensions, LutDescriptor, ModalityTransform, PercentileRule,
    PhotometricInterpretation, PixelDataEncoding, PixelRepresentation, PlanarConfiguration,
    PresentationMask, Rgb, SampleLayout, StoredBits, StoredPixelDescription, StoredRange,
    VoiFunction, WindowPreset, auto_window, modality, percentile_scratch_len,
    positive_percentile_window_samples, range_window,
};

/// 64 MiB, the same bound the render session's bulk slot applies. A larger
/// `alloc`, or a resolved sample buffer past it, is refused by name.
pub const MAX_STAGED_BYTES: u32 = 64 * 1024 * 1024;

// The facts record's length, offsets and `window_source` codes, F-300.
// They live in `crate::facts_record`, which every build compiles, so the
// shell's generated reader is written from them under default features.
// Code 2 is the no-window disposition, 3 the range window of
// [`StagedDecode::set_window_rules`], 4 the F-303 percentile window of a PT
// frame under that call's PET rule, and 5 the VOI LUT item that travels as
// the wire of [`StagedDecode::voi_lut_ptr`].
use crate::facts_record::offsets as facts;
pub use crate::facts_record::{
    AUTO_WINDOW_SOURCE, FACTS_BYTES, FILE_WINDOW_SOURCE, PERCENTILE_WINDOW_SOURCE,
    RANGE_WINDOW_SOURCE, REFUSED_AUTO_WINDOW_SOURCE, VOI_LUT_WINDOW_SOURCE,
};

/// The record's `window_index` when no stored pair was selected.
pub const AUTO_WINDOW_INDEX: u32 = 0xffff_ffff;

/// F-247. The facts record's presentation notice code, written to the
/// reserved u32 at offset 72. The closed vocabulary mirrors the local
/// route's `X-Ocelli-Shutter` tokens: the decode worker maps each code to
/// the token string the relayed facts object carries as its plain
/// `presentation` field, and the page's notice sentences consume only the
/// names that are problems. Nothing here is a mask byte.
/// 0: nothing to name. The frame carries no mask, or one that applied with
/// nothing wrong.
pub const PRESENTATION_NONE: u32 = 0;
/// 1: a shutter shape was present and no display value resolved,
/// C.7.6.11's undefined case. No pixel is neutralized and an overlay still
/// draws.
pub const PRESENTATION_ABSENT_VALUE: u32 = 1;
/// 2 to 7: the reader refused the frame's overlay attributes, F-193's
/// closed reasons in `OverlayReason::token` order.
pub const PRESENTATION_REFUSED_BASE: u32 = 2;
/// 8: the reader refused with a reason this vocabulary does not name yet.
/// `OverlayReason` is non exhaustive, so a future reason lands here instead
/// of breaking the wire.
pub const PRESENTATION_REFUSED_OTHER: u32 = 8;
/// 9: the builder refused the pixel extent, the wire's own packing bound
/// `u32::MAX / 8`, the local route's `mask-extent` token.
pub const PRESENTATION_REFUSED_EXTENT: u32 = 9;

/// The mask wire's header length: u32 columns, rows and flags, then two
/// fixed 16-byte display slots.
const MASK_HEADER_BYTES: usize = 44;

/// The mask wire's reserved maximum for one staged instance: the header
/// plus both packed planes at `ceil(pixels / 8)` each, checked arithmetic,
/// reserved at the first masked decode of the staged instance. At 8192 by 8192 that is 16,777,260 bytes.
fn mask_wire_max(pixels: usize) -> Option<usize> {
    let plane = pixels.checked_add(7)?.checked_div(8)?;
    let planes = plane.checked_mul(2)?;
    MASK_HEADER_BYTES.checked_add(planes)
}

/// F-300. The VOI LUT wire's header length: u32 declared entry count, i32
/// first mapped value, u32 bits per entry and u32 entry count `n`, then `n`
/// little-endian f32 entries.
pub const VOI_LUT_HEADER_BYTES: usize = 16;

/// F-300. The VOI LUT wire's length for an item of `entries` values,
/// checked. 65,536 entries, the most a descriptor can declare, is 262,160.
fn voi_wire_len(entries: usize) -> Option<usize> {
    VOI_LUT_HEADER_BYTES.checked_add(entries.checked_mul(4)?)
}

/// Why a stage or a decode wrote nothing.
///
/// `code` is the viewer's stable refusal vocabulary the plan fixes.
/// [`RemoteError::Staged`] is the one slot-state refusal that list does not
/// name: a second stage, a foreign ticket, or a length that is not the
/// outstanding allocation's, each preserving the staged body exactly as it
/// was. It is flagged in the slice handoff for review.
///
/// The refusal text is the code itself, through [`RemoteError::code`]. No
/// derive dependency is declared for the display strings, which the page
/// never reads raw: every consumer names the class through `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RemoteError {
    /// The requested or parsed identity triple disagrees, or, on
    /// [`StagedDecode::stage_part10`] with no requested triple, the file's
    /// own triple is not readable: a UID that is absent, not UI, multi-valued
    /// or not PS3.5 9.1 syntax after its one PS3.5 6.2 NULL pad.
    WrongUid,
    /// The body is not a readable bounded Part 10 instance response.
    NotPart10,
    /// The transfer syntax has no registered frame decoder.
    UnsupportedSyntax,
    /// The body or the resolved sample buffer exceeds a declared cap.
    TooLarge,
    /// The codec registry or the frame decode refused the pixels.
    Decode,
    /// All JPEG XL reconstruction workspaces are in use. Retry this frame.
    ReconstructionBusy,
    /// The requested frame index is outside the declared frame count.
    Frame,
    /// A colour frame carries a VOI LUT Sequence, PS3.3 C.11.2, which this
    /// route's colour surface cannot apply, F-300. A monochrome frame's item
    /// is applied by the render session instead.
    VoiLut,
    /// A colour frame carries a Modality LUT Sequence, PS3.3 C.11.1, which
    /// this route's colour surface cannot apply, F-300. A monochrome
    /// frame's item is stage 1 here.
    ModalityLut,
    /// An image attribute is missing, malformed, or unusable under this
    /// route's policy, including a half rescale pair and an unknown
    /// VOI LUT Function code.
    Attribute,
    /// The slot's state does not permit this call, and nothing was changed.
    Staged,
    /// F-249. A metadata request found no staged instance.
    NotStaged,
    /// F-249. A metadata request found a staged waveform, which keeps no
    /// parsed object, so its rows are not available.
    NotImage,
    /// Static code supplied by the shared waveform reader or writer.
    Waveform(&'static str),
    /// This route holds no waveform record.
    WaveformNone,
}

impl RemoteError {
    /// The stable refusal code the page's status sentence names.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::WrongUid => "wrong-uid",
            Self::NotPart10 => "not-part10",
            Self::UnsupportedSyntax => "unsupported-syntax",
            Self::TooLarge => "too-large",
            Self::Decode => "decode",
            Self::ReconstructionBusy => "reconstruction-busy",
            Self::Frame => "frame",
            Self::VoiLut => "voi-lut",
            Self::ModalityLut => "modality-lut",
            Self::Attribute => "attribute",
            Self::Staged => "staged",
            Self::NotStaged => "not-staged",
            Self::NotImage => "not-image",
            Self::Waveform(code) => code,
            Self::WaveformNone => "waveform-none",
        }
    }
}

impl From<FramePresentationError> for RemoteError {
    fn from(error: FramePresentationError) -> Self {
        match error {
            FramePresentationError::Attribute => Self::Attribute,
            FramePresentationError::Window => Self::Attribute,
            _ => Self::Attribute,
        }
    }
}

/// Refusals from the browser conformance report lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksError {
    /// An input or source refusal shared with the decode route.
    Source(RemoteError),
    /// The report exceeds its findings or output byte limit.
    ReportBudget,
}

impl ChecksError {
    /// The stable refusal code for a Checks request.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Source(error) => error.code(),
            Self::ReportBudget => "report-budget",
        }
    }
}

impl From<RemoteError> for ChecksError {
    fn from(error: RemoteError) -> Self {
        Self::Source(error)
    }
}

/// Which record layout the pre-sized sample buffer holds.
///
/// Kind 0 is one little-endian `f32` modality value per sample. Kind 1 is
/// interleaved display RGB, three little-endian `f32` per pixel, after
/// stage 4. The bound against [`MAX_STAGED_BYTES`] uses the resolved kind,
/// so a 2560 by 3328 monochrome frame pre-sizes 34,078,720 bytes and is
/// admitted, while the same frame in colour would need 102,236,160 bytes
/// and is refused `too-large`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleKind {
    /// One `f32` modality value per stored sample.
    Monochrome,
    /// Three `f32` display values per pixel, interleaved RGB.
    Colour,
}

impl SampleKind {
    /// The record's `kind` code.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Monochrome => 0,
            Self::Colour => 1,
        }
    }

    /// Bytes the record's samples occupy for `pixels` pixels.
    #[must_use]
    pub const fn sample_bytes(self, pixels: usize) -> Option<usize> {
        match self {
            Self::Monochrome => pixels.checked_mul(4),
            Self::Colour => pixels.checked_mul(12),
        }
    }
}

/// The VOI LUT Function codes the record carries: HLD section 18.4's
/// `fn_kind` comment and the viewport boundary constants, `0 LINEAR`,
/// `1 LINEAR_EXACT`, `2 SIGMOID`. Parity against cornerstone is claimed by
/// the value string, never the index.
const WINDOW_FN_LINEAR: u32 = 0;
const WINDOW_FN_LINEAR_EXACT: u32 = 1;
const WINDOW_FN_SIGMOID: u32 = 2;

/// The ICC record columns, numbered in the folder viewer's `read_profile`
/// order: the codes the facts record's `icc_kind` field carries when a
/// profile is present and not applied. The classification table is
/// restated here because the record is written on the decode side and the
/// example cannot be linked from this crate. A drift between the two
/// tables is a review defect, and the fixture pins the named classes.
mod icc_kinds {
    pub const LOOKUP_TABLE: u32 = 1;
    pub const PRINTER: u32 = 2;
    pub const DEVICE_LINK: u32 = 3;
    pub const COLOUR_SPACE: u32 = 4;
    pub const ABSTRACT: u32 = 5;
    pub const NAMED_COLOUR: u32 = 6;
    pub const UNSUPPORTED_CLASS: u32 = 7;
    pub const GREYSCALE: u32 = 8;
    pub const UNSUPPORTED_COLOUR_SPACE: u32 = 9;
    pub const LAB_PCS: u32 = 10;
    pub const UNSUPPORTED_PCS: u32 = 11;
    pub const INCOMPLETE: u32 = 12;
    pub const UNSUPPORTED_CURVE: u32 = 13;
    pub const MALFORMED: u32 = 14;
    pub const OVERSIZED: u32 = 15;
    pub const UNSUPPORTED_INTENT: u32 = 16;
}

/// The body slot: encoded bytes and their ticket, created by `alloc`.
#[derive(Debug)]
struct Slot {
    /// The encoded multipart body, exactly as written through the slot.
    body: Vec<u8>,
    /// The slot's authorization ticket.
    ticket: u32,
    /// The slot's write address.
    address: u32,
}

#[derive(Clone, Copy)]
struct CachedWindow {
    center: f32,
    width: f32,
    index: u32,
    function: Result<u32, RemoteError>,
}

#[derive(Clone, Copy)]
struct CachedFrameMetadata {
    /// F-300. The frame's Modality LUT Sequence item, as an index into
    /// [`FrameMetadataCache::modality_luts`], or the resolver's refusal.
    modality_lut: Result<Option<usize>, RemoteError>,
    /// F-300. The frame's VOI LUT Sequence item, as an index into
    /// [`FrameMetadataCache::voi_luts`], or the resolver's refusal.
    voi_lut: Result<Option<usize>, RemoteError>,
    window: Result<Option<CachedWindow>, RemoteError>,
    rescale: Result<(f32, f32), RemoteError>,
    aspect: Result<FrameDisplayAspect, RemoteError>,
}

struct FrameMetadataCache {
    common: CachedFrameMetadata,
    per_frame: Vec<CachedFrameMetadata>,
    /// F-300. Stage 1 for each distinct Modality LUT Sequence item, built
    /// once at stage time so a decode borrows it and clones no table.
    modality_luts: Vec<ModalityTransform>,
    /// F-300. Each distinct VOI LUT Sequence item, the wire's source.
    voi_luts: Vec<LutDescriptor>,
    /// F-300. The largest VOI LUT wire any frame of this instance writes,
    /// 0 when no frame carries an item.
    voi_wire_max: usize,
}

/// Resolve one frame's presentation attributes at stage time.
///
/// F-300. The frame's LUT Sequence items come from `ocelli_dicom`'s
/// `frame_lut_tables`, read once for the instance, as indexes into the
/// distinct tables it kept. A malformed item is the frame's own `attribute`
/// refusal.
fn resolve_frame_metadata(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    luts: Option<&FrameLutIndex>,
) -> CachedFrameMetadata {
    let (modality_lut, voi_lut) = luts.map_or((Ok(None), Ok(None)), |index| {
        (
            index.modality.map_err(map_frame_presentation),
            index.voi.map_err(map_frame_presentation),
        )
    });
    let window = (|| {
        let (centers, widths) = frame_window_slots(multi, frame).map_err(map_frame_presentation)?;
        if !centers.is_empty() && centers.len() != widths.len() {
            return Err(RemoteError::Attribute);
        }
        let selected = first_usable_window_index(&centers, &widths);
        match (centers.get(selected), widths.get(selected)) {
            (Some(Some(center)), Some(Some(width))) => Ok(Some(CachedWindow {
                center: *center,
                width: *width,
                index: u32::try_from(selected).unwrap_or(AUTO_WINDOW_INDEX),
                function: frame_voi_function(multi, frame)
                    .map(function_code)
                    .map_err(map_frame_presentation),
            })),
            _ => Ok(None),
        }
    })();
    CachedFrameMetadata {
        modality_lut,
        voi_lut,
        window,
        rescale: frame_rescale(multi, frame).map_err(map_frame_presentation),
        aspect: frame_display_aspect(multi, frame).map_err(map_frame_presentation),
    }
}

fn cache_frame_metadata(
    metadata: &MetadataSet,
    multi: &MultiframeMetadata<'_>,
    signed: bool,
) -> Result<FrameMetadataCache, RemoteError> {
    // Allocate from actual parsed items, never from an unbacked Number of
    // Frames declaration. Without per-frame items, every frame resolves
    // identically through the shared/top-level fallback.
    let count = match metadata
        .get(Tag(0x5200, 0x9230))
        .map(|element| element.value())
    {
        Some(MetadataValue::Sequence(items)) => items.len(),
        _ => 0,
    };
    // Include the inline common record in the combined bound. Actual parsed
    // items, not a declared frame count, determine the sole retained vector.
    let record_bytes = core::mem::size_of::<CachedFrameMetadata>();
    let limit = usize::try_from(MAX_STAGED_BYTES).map_err(|_| RemoteError::TooLarge)?;
    if count
        .checked_add(1)
        .and_then(|n| n.checked_mul(record_bytes))
        .is_none_or(|bytes| bytes > limit)
    {
        return Err(RemoteError::TooLarge);
    }
    let mut per_frame = Vec::new();
    per_frame
        .try_reserve_exact(count)
        .map_err(|_| RemoteError::TooLarge)?;
    if per_frame
        .capacity()
        .checked_add(1)
        .and_then(|n| n.checked_mul(record_bytes))
        .is_none_or(|bytes| bytes > limit)
    {
        return Err(RemoteError::TooLarge);
    }
    // F-300. Every frame's LUT items, each distinct table read once, the
    // tables bounded together by the staged byte bound. Frame 0 also
    // answers the common record.
    let luts =
        frame_lut_tables(multi, count.max(1), signed, limit).map_err(|_| RemoteError::TooLarge)?;
    let common = resolve_frame_metadata(multi, 0, luts.frames.first());
    for frame in 0..count {
        per_frame.push(resolve_frame_metadata(multi, frame, luts.frames.get(frame)));
    }
    let mut voi_wire_max = 0_usize;
    for lut in &luts.voi {
        voi_wire_max =
            voi_wire_max.max(voi_wire_len(lut.entry_count()).ok_or(RemoteError::TooLarge)?);
    }
    // PS3.3 C.11.1, the sequence wins over Rescale Slope and Rescale
    // Intercept, so no rescale is passed beside it.
    let mut modality_luts = Vec::new();
    for lut in luts.modality {
        modality_luts.push(
            ModalityTransform::new(Some(lut), None, None).map_err(|_| RemoteError::Attribute)?,
        );
    }
    Ok(FrameMetadataCache {
        common,
        per_frame,
        modality_luts,
        voi_luts: luts.voi,
        voi_wire_max,
    })
}

/// The staged instance: the single parse and the pre-sized buffers.
struct Staged {
    /// The requested identity the parsed instance proved.
    expected: ExpectedInstanceIdentity,
    /// Bounded presentation/aspect values and deferred frame refusals.
    frame_metadata: FrameMetadataCache,
    /// The parsed instance itself, kept for every decode and for the
    /// metadata walk. F-249: its top-level Pixel Data keeps its header with
    /// an empty value, and the parse's out-of-order flag is unchanged. The
    /// decode reads the frame bytes from `native_words` and `encoded`, which
    /// staging filled before the value was emptied.
    parsed: ParsedDicom,
    /// F-249. What the emptied Pixel Data value held, recorded before the
    /// edit, so the metadata walk's row shows the original byte count and
    /// value multiplicity.
    pixel: RecordedPixel,
    /// The declared frame count, from the parsed Number of Frames.
    frames: u32,
    /// The resolved sample kind of the staged instance.
    kind: SampleKind,
    /// Actual source modality eligibility, captured during the one parse.
    is_ct: bool,
    /// F-303. Modality (0008,0060) is `PT`, compared ASCII
    /// case-insensitively after the CS value's spaces are trimmed, the
    /// incumbent's `trim().toUpperCase() === 'PT'`.
    is_pt: bool,
    /// The frame description the decoders read.
    desc: FrameDesc,
    /// The stored-sample description unpack reads through.
    description: StoredPixelDescription,
    /// Byte order the frame's containers travel in.
    byte_order: ByteOrder,
    /// Stage 4, built once for colour and palette frames. `None` for mono,
    /// whose stage 1 is built per decode from the frame's own rescale.
    colour: Option<ColorTransform>,
    /// The padding range for the automatic window, read once at staging,
    /// or the carried refusal the automatic window's decode turns into
    /// the record's refused automatic-window source.
    padding: Result<Option<StoredRange>, RemoteError>,
    /// The ICC record column: 0 absent, 1 applied, 2 present and not applied.
    icc: u32,
    /// The ICC kind code, 1 to 15 when `icc` is 2, in the record's order.
    icc_kind: u32,
    /// The registry, built once for an encapsulated syntax.
    registry: Option<Registry>,
    /// Pre-sized sample buffer, written per decode.
    samples: Vec<u8>,
    /// Pre-sized stored-value scratch, written per decode.
    stored_scratch: Vec<Stored>,
    /// Pre-sized RGB scratch for colour frames, written per decode.
    rgb_scratch: Vec<Rgb>,
    /// F-303. The percentile window's scratch, reserved to
    /// `percentile_scratch_len` while the PET rule is on and this instance
    /// is PT monochrome, and empty otherwise. A decode clears and refills
    /// it and never grows it. It holds the kept values' `u32` bit patterns,
    /// where the ordering is the values' own because every kept value is a
    /// positive finite `f32`.
    percentile_scratch: Vec<u32>,
    /// Pre-sized one-frame byte buffer, written per decode.
    frame_bytes: Vec<u8>,
    /// The native Pixel Data value serialized once at staging, OB bytes as
    /// stored and OW words in the syntax's own word order, with any former
    /// decode-time conversion refusal retained until decode. The kept parse
    /// no longer holds the value, so a native decode reads only this.
    native_words: Result<Vec<u8>, RemoteError>,
    /// Checked encoded frame spans, or the original deferred decode refusal.
    encoded: Result<Option<EncodedFrames>, RemoteError>,
    /// Pre-sized facts record, written per decode.
    facts: Box<[u8; FACTS_BYTES]>,
    /// F-247. The mask wire's buffer, reserved at this instance's first
    /// masked decode to the checked maximum 44 + 2*ceil(pixels/8) and
    /// written per decode, the review pass 1 ruling: an unmasked instance
    /// retains no mask buffer. The length is the written wire's, 0 when the
    /// frame has no mask, so an unmasked frame costs one probe and no
    /// buffer write.
    mask_wire: Vec<u8>,
    /// The mask buffer's write address, fixed when the buffer is reserved.
    mask_address: u32,
    /// The last decode's mask wire length, 0 when the frame has no mask.
    mask_len: u32,
    /// F-300. The VOI LUT wire's buffer, reserved at this instance's first
    /// decode of a frame that carries an item, to the largest item's wire
    /// length, and written per decode. An instance with no item retains no
    /// buffer, the F-247 mask wire's rule.
    voi_wire: Vec<u8>,
    /// The VOI LUT buffer's write address, fixed when it is reserved.
    voi_address: u32,
    /// The last decode's VOI LUT wire length, 0 when the frame has no item.
    voi_len: u32,
    /// F-325. The u16 wire's buffer, reserved at this instance's first
    /// decode whose samples are all exact unsigned integers in
    /// `0..=65535`, to one word per sample, and written per such decode.
    /// An instance that never sees one retains no buffer, the F-247 mask
    /// wire's rule.
    u16_wire: Vec<u8>,
    /// The u16 wire buffer's write address, fixed when it is reserved.
    u16_address: u32,
    /// The last decode's u16 wire length in bytes, 0 when a sample was not
    /// an exact unsigned integer in `0..=65535`.
    u16_len: u32,
    /// F-300. Modality (0008,0060) as stored, trimmed, or empty when absent
    /// or not one value, read once at stage time for [`StagedDecode::stage_modality`].
    modality: String,
    /// Private fixed wire, allocated once with this source.
    aspect_wire: Box<[u8; 32]>,
    aspect_address: u32,
    aspect_ready: bool,
    /// Bounded parses run for this staged instance. Incremented only inside
    /// the route's single parse helper and assigned nowhere else.
    parse_count: u32,
    /// The sample buffer's write address, fixed at stage time.
    samples_address: u32,
    /// The facts record's write address, fixed at stage time.
    facts_address: u32,
}

/// F-303. Size the staged instance's percentile scratch for `rule`.
///
/// A PT monochrome instance under a rule gets a scratch of
/// [`percentile_scratch_len`] over its per-frame stored count, every
/// decode's own sample count, reserved once here and kept while the rule
/// still fits it. Any other instance, or no rule, holds none. Called at
/// stage time and from [`StagedDecode::set_window_rules`], never from a
/// decode.
fn reserve_percentile_scratch(staged: &mut Staged, rule: Option<&PercentileRule>) {
    match rule {
        Some(rule) if staged.is_pt && staged.kind == SampleKind::Monochrome => {
            let needed = percentile_scratch_len(staged.stored_scratch.len(), rule);
            if staged.percentile_scratch.capacity() < needed {
                staged.percentile_scratch = Vec::with_capacity(needed);
            }
        }
        _ => staged.percentile_scratch = Vec::new(),
    }
}

// The waveform, headers, checks and frame requests name the same retained
// source identity. Keep one comparison so each route applies the same rule.
#[inline(never)]
pub(crate) fn matches_staged_identity(
    expected: &ExpectedInstanceIdentity,
    study: &str,
    series: &str,
    instance: &str,
) -> bool {
    expected.study_uid == study
        && expected.series_uid == series
        && expected.instance_uid == instance
}

/// Exactly one native source kind can be retained by this route.
enum StagedSource {
    Image(Box<Staged>),
    Waveform(StagedWaveform),
}

impl StagedSource {
    fn image(&self) -> Option<&Staged> {
        match self {
            Self::Image(image) => Some(image),
            Self::Waveform(_) => None,
        }
    }
    fn image_mut(&mut self) -> Option<&mut Staged> {
        match self {
            Self::Image(image) => Some(image),
            Self::Waveform(_) => None,
        }
    }
}

/// The one staged instance and its slot.
pub struct StagedDecode {
    /// The body slot. `None` when nothing is allocated.
    slot: Option<Slot>,
    /// The staged instance. `None` until `stage_body` succeeds.
    staged: Option<StagedSource>,
    /// Actual bounded parses for the currently held source, not a new parse.
    parse_count: u32,
    /// F-249. The row JSON of the last metadata request, held until
    /// [`Self::release_metadata`], a later request or a release.
    metadata_rows: Option<String>,
    /// The row JSON's address, 0 when none is held.
    metadata_address: u32,
    /// One diagnostic result independent of input, metadata and frame wire.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    check_report: Option<String>,
    #[cfg(any(test, not(target_arch = "wasm32")))]
    check_address: u32,
    /// Host-side address counter. On wasm32 the addresses are real.
    #[cfg(not(target_arch = "wasm32"))]
    next_address: u32,
    /// Ticket counter, never 0.
    next_ticket: u32,
    /// F-300. The default-window rule [`Self::set_window_rules`] stored, for
    /// every later decode of this route, whatever is staged.
    window_rule: WindowRule,
    /// F-303. The PET percentile rule [`Self::set_window_rules`] stored, or
    /// `None` when the rule is off, the default.
    pt_rule: Option<PercentileRule>,
}

/// F-300. Which computed window a pair-less monochrome frame records.
///
/// A frame's own Window Center and Window Width pair, and its VOI LUT
/// Sequence item, always win over either rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowRule {
    /// The automatic window, falling back to the range window when the
    /// automatic window refuses. The library default.
    Auto,
    /// The range window for every pair-less monochrome frame that the PET
    /// rule does not window.
    Range,
}

impl StagedDecode {
    /// A fresh route with no staged body.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slot: None,
            staged: None,
            parse_count: 0,
            metadata_rows: None,
            metadata_address: 0,
            #[cfg(any(test, not(target_arch = "wasm32")))]
            check_report: None,
            #[cfg(any(test, not(target_arch = "wasm32")))]
            check_address: 0,
            #[cfg(not(target_arch = "wasm32"))]
            next_address: 0,
            next_ticket: 0,
            window_rule: WindowRule::Auto,
            pt_rule: None,
        }
    }

    /// Allocate the body slot. The staged body only.
    ///
    /// `0` means refused and no slot was created. A second call while one
    /// allocation is outstanding returns `0` and keeps the first. The
    /// authorization for the slot is [`Self::bulk_ticket`], not this address.
    #[must_use]
    pub fn alloc(&mut self, len: u32) -> u32 {
        if self.slot.is_some() || self.staged.is_some() || len > MAX_STAGED_BYTES {
            return 0;
        }
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        let body = vec![0_u8; size];
        let address = self.address_for(&body);
        if address == 0 {
            return 0;
        }
        self.next_ticket = next_nonzero(self.next_ticket);
        let ticket = self.next_ticket;
        self.slot = Some(Slot {
            body,
            ticket,
            address,
        });
        address
    }

    /// Lifetime ticket for the outstanding allocation. `0` when there is
    /// none. The ticket stays current from `alloc` until `release_body`.
    #[must_use]
    pub const fn bulk_ticket(&self) -> u32 {
        match &self.slot {
            Some(slot) => slot.ticket,
            None => 0,
        }
    }

    /// The outstanding bytes at `address`, so a native test can fill them.
    /// Wasm fills the same bytes through the write address.
    pub fn bulk_mut(&mut self, address: u32) -> Option<&mut [u8]> {
        let slot = self.slot.as_mut()?;
        if address == 0 || slot.address != address {
            return None;
        }
        Some(slot.body.as_mut_slice())
    }

    /// Drop the outstanding slot when `ticket` is current and no instance is
    /// staged. The staged body's ticket stays current until
    /// [`Self::release_body`], so this returns `false` and keeps the slot
    /// while one is. A foreign ticket keeps the slot. Nothing is published.
    #[must_use]
    pub fn release_bulk(&mut self, ticket: u32) -> bool {
        let Some(slot) = self.slot.as_ref() else {
            return false;
        };
        if self.staged.is_some() {
            return false;
        }
        if ticket == 0 || ticket != slot.ticket {
            return false;
        }
        self.slot = None;
        true
    }

    /// Parse the outstanding body once and stage the instance.
    ///
    /// The identity triple is proven against the requested UIDs, the bounded
    /// parse runs exactly once through the route's single parse helper, and
    /// the sample, scratch and record buffers are pre-sized from the resolved
    /// sample kind. A second call while an instance is staged, a ticket that
    /// is not the outstanding one, or a length that is not the allocated one
    /// is refused and changes nothing.
    ///
    /// Returns the image declared frame count, or1 for a kept waveform.
    ///
    /// # Errors
    ///
    /// [`RemoteError::Staged`] for the slot-state refusals,
    /// [`RemoteError::WrongUid`] for an identity mismatch,
    /// [`RemoteError::NotPart10`] for a body that is not a readable bounded
    /// Part 10 instance response, [`RemoteError::TooLarge`] past a declared
    /// cap, and [`RemoteError::Attribute`] for image attributes this route
    /// cannot resolve.
    pub fn stage_body(
        &mut self,
        ticket: u32,
        len: u32,
        boundary: &str,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        if let Some(staged) = self.staged.as_mut().and_then(StagedSource::image_mut) {
            staged.aspect_ready = false;
        }
        let expected = ExpectedInstanceIdentity::try_new(study, series, instance)
            .map_err(|_| RemoteError::WrongUid)?;
        let body = self.admitted_body(ticket, len)?;
        let kind = SourceResponseKind::WadoRsInstances {
            boundary: boundary.to_owned(),
        };
        let mut parse_count = 0_u32;
        let parsed = parse_bounded(body, &kind, &mut parse_count)?;
        requested_instance_identity(parsed.object(), &expected)
            .map_err(|_| RemoteError::WrongUid)?;
        self.stage_parsed(parsed, expected, parse_count)
    }

    /// F-299. Parse the outstanding body once as one WADO-URI Part 10
    /// object, PS3.10 7.1, and stage the instance.
    ///
    /// The body is the whole file, preamble and `DICM` included, with no
    /// multipart wrapper, so this is a second entry point beside
    /// [`Self::stage_body`] and neither sniffs the other's shape. Three empty
    /// strings take the identity triple from the file through
    /// [`instance_identity`], the one reading rule. Three non-empty strings
    /// are proven equal to the file's triple, as `stage_body` proves them.
    /// Any other mix is refused before the parse. Every line after the
    /// identity is [`Self::stage_parsed`], shared with `stage_body`.
    ///
    /// Returns the image declared frame count, or 1 for a kept waveform.
    ///
    /// # Errors
    ///
    /// [`RemoteError::Staged`] for the slot-state refusals,
    /// [`RemoteError::WrongUid`] for a partial or malformed requested
    /// triple, an identity mismatch, or a file whose own triple is not
    /// readable, [`RemoteError::NotPart10`] for a body that is not one
    /// readable bounded Part 10 object, [`RemoteError::TooLarge`] past a
    /// declared cap, and [`RemoteError::Attribute`] for image attributes this
    /// route cannot resolve.
    pub fn stage_part10(
        &mut self,
        ticket: u32,
        len: u32,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        if let Some(staged) = self.staged.as_mut().and_then(StagedSource::image_mut) {
            staged.aspect_ready = false;
        }
        let requested = match (study.is_empty(), series.is_empty(), instance.is_empty()) {
            (true, true, true) => None,
            (false, false, false) => Some(
                ExpectedInstanceIdentity::try_new(study, series, instance)
                    .map_err(|_| RemoteError::WrongUid)?,
            ),
            _ => return Err(RemoteError::WrongUid),
        };
        let body = self.admitted_body(ticket, len)?;
        let mut parse_count = 0_u32;
        let parsed = parse_bounded(body, &SourceResponseKind::WadoUriPart10, &mut parse_count)?;
        let expected = match requested {
            Some(requested) => requested_instance_identity(parsed.object(), &requested),
            None => instance_identity(parsed.object()),
        }
        .map_err(|_| RemoteError::WrongUid)?;
        self.stage_parsed(parsed, expected, parse_count)
    }

    /// F-299. The staged source's identity triple, the file's own when
    /// [`Self::stage_part10`] read it from the file.
    ///
    /// # Errors
    ///
    /// [`RemoteError::NotStaged`] when no source is staged.
    pub fn staged_identity(&self) -> Result<&ExpectedInstanceIdentity, RemoteError> {
        match &self.staged {
            Some(StagedSource::Image(image)) => Ok(&image.expected),
            Some(StagedSource::Waveform(waveform)) => Ok(&waveform.expected),
            None => Err(RemoteError::NotStaged),
        }
    }

    /// The outstanding body, when `ticket` and `len` name it and nothing is
    /// staged. The slot-state refusals of both stage entry points, which
    /// change nothing.
    fn admitted_body(&self, ticket: u32, len: u32) -> Result<&[u8], RemoteError> {
        let declared_len = usize::try_from(len).map_err(|_| RemoteError::Staged)?;
        if self.staged.is_some() {
            return Err(RemoteError::Staged);
        }
        let slot = self.slot.as_ref().ok_or(RemoteError::Staged)?;
        if ticket == 0 || ticket != slot.ticket || declared_len != slot.body.len() {
            return Err(RemoteError::Staged);
        }
        Ok(slot.body.as_slice())
    }

    /// Stage one parsed instance whose identity is already proven.
    ///
    /// The post-parse tail both stage entry points share, so the two routes
    /// resolve, pre-size and keep an instance identically. A waveform keeps
    /// its record and releases the slot. An image resolves its attributes,
    /// copies its frame bytes out and empties the kept parse's Pixel Data.
    /// A refusal here leaves any previous state exactly as it was.
    fn stage_parsed(
        &mut self,
        mut parsed: ParsedDicom,
        expected: ExpectedInstanceIdentity,
        parse_count: u32,
    ) -> Result<u32, RemoteError> {
        let object = parsed.object();
        if remote_waveform::is_waveform(object) {
            #[cfg(not(target_arch = "wasm32"))]
            let waveform = remote_waveform::prepare(object, expected, parse_count);
            #[cfg(target_arch = "wasm32")]
            let waveform = StagedWaveform {
                parsed: Some(Box::new(parsed)),
                expected,
            };
            self.slot = None;
            #[cfg(not(target_arch = "wasm32"))]
            let waveform = waveform?;
            self.parse_count = parse_count;
            self.staged = Some(StagedSource::Waveform(waveform));
            return Ok(1);
        }
        let metadata = project_metadata(&parsed).map_err(|_| RemoteError::Attribute)?;
        let multi = MultiframeMetadata::new(&metadata).map_err(|_| RemoteError::Attribute)?;
        let frames = u32::try_from(multi.frame_count()).map_err(|_| RemoteError::Attribute)?;
        let path = parsed.transfer_syntax().dispatch_path();
        // Not copied. `TransferSyntaxInfo::uid` returns `&'static str`, the
        // registry constant the syntax resolved to, so this borrows no part
        // of `parsed` and allocates no UID owner per staged slice.
        let uid = parsed.transfer_syntax().uid();

        let modality = metadata
            .get(Tag(0x0008, 0x0060))
            .and_then(|element| element.semantic_text())
            .and_then(|values| match values.as_slice() {
                [value] => Some((*value).to_owned()),
                _ => None,
            })
            .unwrap_or_default();
        let is_ct = modality == "CT";
        // F-303. `semantic_text` has already trimmed the CS value's leading
        // and trailing spaces, PS3.5 6.2, so the incumbent's trim is done.
        let is_pt = modality.eq_ignore_ascii_case("PT");
        let prepared = prepare_instance(&metadata, object, path, uid)?;
        let signed =
            prepared.description.bits.pixel_representation() == PixelRepresentation::Signed;
        let frame_metadata = cache_frame_metadata(&metadata, &multi, signed)?;
        let encoded = decode_support::cache_encoded_frames(&parsed, multi.frame_count())
            .map_err(map_codec_support);
        let native_words =
            decode_support::cache_native_words(&parsed, prepared.byte_order, prepared.native_words)
                .map_err(map_codec_support);
        let sample_len = prepared
            .kind
            .sample_bytes(prepared.pixels)
            .ok_or(RemoteError::TooLarge)?;
        if u32::try_from(sample_len).map_or(true, |bound| bound > MAX_STAGED_BYTES) {
            return Err(RemoteError::TooLarge);
        }
        // F-249, the stage-time edit. Every frame byte the decode reads was
        // copied out above, so the kept parse drops the Pixel Data value and
        // keeps its header, with the record taken before the value went.
        let pixel = match parsed.empty_pixel_data() {
            PixelDataEdit::Emptied(recorded) => recorded,
            // Unreachable after `prepare_instance`, which admitted a top-level
            // OB or OW Pixel Data inside the 64 MiB body: its byte count can
            // neither overflow nor be omitted. Named `attribute` if reached.
            PixelDataEdit::Unrecorded => return Err(RemoteError::Attribute),
            _ => return Err(RemoteError::Attribute),
        };

        // Everything below this line only fills the new staged instance. A
        // refusal above left any previous state exactly as it was.
        let mut staged = Staged {
            expected,
            frame_metadata,
            parsed,
            pixel,
            frames,
            kind: prepared.kind,
            is_ct,
            is_pt,
            desc: prepared.desc,
            description: prepared.description,
            byte_order: prepared.byte_order,
            colour: prepared.colour,
            padding: prepared.padding,
            icc: prepared.icc,
            icc_kind: prepared.icc_kind,
            registry: prepared.registry,
            samples: vec![0_u8; sample_len],
            stored_scratch: vec![Stored(0.0); prepared.stored_count],
            rgb_scratch: if prepared.kind == SampleKind::Colour {
                vec![Rgb::BLACK; prepared.pixels]
            } else {
                Vec::new()
            },
            percentile_scratch: Vec::new(),
            frame_bytes: vec![0_u8; prepared.frame_bytes],
            native_words,
            encoded,
            facts: Box::new([0; FACTS_BYTES]),
            mask_wire: Vec::new(),
            mask_address: 0,
            mask_len: 0,
            voi_wire: Vec::new(),
            voi_address: 0,
            voi_len: 0,
            u16_wire: Vec::new(),
            u16_address: 0,
            u16_len: 0,
            modality,
            aspect_wire: Box::new([0; 32]),
            aspect_address: 0,
            aspect_ready: false,
            parse_count,
            samples_address: 0,
            facts_address: 0,
        };
        staged.samples_address = self.address_for(&staged.samples);
        staged.facts_address = self.address_for(staged.facts.as_slice());
        staged.aspect_address = self.address_for(staged.aspect_wire.as_slice());
        reserve_percentile_scratch(&mut staged, self.pt_rule.as_ref());
        // F-247, the review pass 1 ruling. An unmasked instance retains no
        // mask buffer: the wire's maximum is reserved at the first masked
        // decode of this instance, outside the render loop, and the address
        // is taken then. The stage answers no mask address, so a masked
        // 8192 by 8192 instance's 16,777,260 zeroed bytes are never paid
        // for an unmasked one.
        self.parse_count = parse_count;
        self.staged = Some(StagedSource::Image(Box::new(staged)));
        Ok(frames)
    }

    /// Read one cached display disposition from the current staged source.
    ///
    /// This allocates and parses nothing. It does not apply geometry, alter
    /// selected samples or extend the fixed76 facts ABI.
    ///
    /// # Errors
    /// [`RemoteError::Staged`] without a source, [`RemoteError::Frame`] outside
    /// its range, or the cached attribute refusal for malformed structure.
    pub fn frame_display_aspect(&self, frame: u32) -> Result<FrameDisplayAspect, RemoteError> {
        let staged = self
            .staged
            .as_ref()
            .and_then(StagedSource::image)
            .ok_or(RemoteError::Staged)?;
        if frame >= staged.frames {
            return Err(RemoteError::Frame);
        }
        let index = usize::try_from(frame).map_err(|_| RemoteError::Frame)?;
        let cached = if staged.frame_metadata.per_frame.is_empty() {
            &staged.frame_metadata.common
        } else {
            staged
                .frame_metadata
                .per_frame
                .get(index)
                .ok_or(RemoteError::Frame)?
        };
        cached.aspect
    }

    /// Populate the private32 wire for one source-owned frame.
    ///
    /// # Errors
    /// The typed reader's staged/frame/attribute refusals. Every failed read
    /// invalidates the pointer, without exposing a preceding frame's wire.
    pub fn display_aspect_staged(&mut self, frame: u32) -> Result<u32, RemoteError> {
        if let Some(staged) = self.staged.as_mut().and_then(StagedSource::image_mut) {
            staged.aspect_ready = false;
        }
        let aspect = self.frame_display_aspect(frame)?;
        let staged = self
            .staged
            .as_mut()
            .and_then(StagedSource::image_mut)
            .ok_or(RemoteError::Staged)?;
        write_display_aspect(&mut staged.aspect_wire, aspect)?;
        staged.aspect_ready = true;
        Ok(32)
    }

    /// Address of the last successful private32 read, otherwise0.
    #[must_use]
    pub fn display_aspect_ptr(&self) -> u32 {
        self.staged
            .as_ref()
            .and_then(StagedSource::image)
            .filter(|staged| staged.aspect_ready)
            .map_or(0, |staged| staged.aspect_address)
    }

    /// Bounded source-owned preset metadata, separate from the fixed facts ABI.
    ///
    /// Only a staged monochrome CT source is eligible. All strings are
    /// constant labels/tokens, and numbers come from the shared Pixel provider.
    /// This reads captured eligibility, never parses the source again.
    ///
    /// # Errors
    /// [`RemoteError::Staged`] when no instance is staged.
    pub fn stage_presets_json(&self) -> Result<String, RemoteError> {
        if matches!(self.staged, Some(StagedSource::Waveform(_))) {
            return Ok("[]".to_owned());
        }
        let staged = self
            .staged
            .as_ref()
            .and_then(StagedSource::image)
            .ok_or(RemoteError::Staged)?;
        if !staged.is_ct || staged.kind != SampleKind::Monochrome {
            return Ok("[]".to_owned());
        }
        let mut json = String::with_capacity(320);
        json.push('[');
        for (index, (preset, id, label)) in [
            (WindowPreset::SoftTissue, "soft_tissue", "Soft tissue"),
            (WindowPreset::Lung, "lung", "Lung"),
            (WindowPreset::Bone, "bone", "Bone"),
        ]
        .into_iter()
        .enumerate()
        {
            if index != 0 {
                json.push(',');
            }
            // The enum's finite const values and closed ASCII strings keep
            // this at most three rows and below the worker's 1024-byte cap.
            // Written straight into the one output buffer: a `format!`
            // temporary per row is a String built per slice that the
            // caller never sees, and `write!` into a String cannot fail.
            let _ = write!(
                json,
                "{{\"id\":\"{id}\",\"label\":\"{label}\",\"center\":{},\"width\":{},\"function\":\"linear\"}}",
                preset.center(),
                preset.width()
            );
        }
        json.push(']');
        Ok(json)
    }

    /// Drop the staged body, boundary, parse and pre-sized buffers.
    ///
    /// `1` when a body was held and dropped, `0` when there was none.
    #[must_use]
    pub fn release_body(&mut self) -> u32 {
        let staged = self.staged.take();
        self.parse_count = 0;
        let _ = self.release_metadata();
        #[cfg(any(test, not(target_arch = "wasm32")))]
        let _ = self.release_checks();
        let slot = self.slot.take();
        let dropped = staged.is_some() || slot.is_some();
        u32::from(dropped)
    }

    /// Consume the matching input slot and check its Part 10 data set.
    ///
    /// This local job is independent of any staged remote source. A valid
    /// reservation is consumed even when parsing or report creation refuses.
    ///
    /// # Errors
    ///
    /// Returns a named slot, parse, or report budget refusal.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn checks_part10(&mut self, ticket: u32, len: u32) -> Result<u32, ChecksError> {
        if self.staged.is_some() || self.check_report.is_some() {
            return Err(RemoteError::Staged.into());
        }
        let size = usize::try_from(len).map_err(|_| RemoteError::Staged)?;
        match self.slot.as_ref() {
            Some(slot) if ticket != 0 && slot.ticket == ticket && slot.body.len() == size => {}
            _ => return Err(RemoteError::Staged.into()),
        }
        let slot = self.slot.take().ok_or(RemoteError::Staged)?;
        let parsed = parse_part10_with_limits(
            &slot.body,
            &ParseLimits {
                decoded_dataset_max: usize::try_from(MAX_STAGED_BYTES).unwrap_or(usize::MAX),
            },
        )
        .map_err(|error| {
            if error == ParseError::SizeLimit {
                RemoteError::TooLarge
            } else {
                RemoteError::NotPart10
            }
        })?;
        drop(slot);
        let report =
            check_conformance_json_bounded(&parsed, None).map_err(|_| ChecksError::ReportBudget)?;
        self.store_checks(report)
    }

    /// Check the retained parse after proving the exact staged identity.
    ///
    /// # Errors
    ///
    /// Returns a named source, identity, or report budget refusal.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn checks_staged(
        &mut self,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, ChecksError> {
        let staged = match self.staged.as_ref() {
            Some(StagedSource::Image(staged)) => staged,
            Some(StagedSource::Waveform(_)) => return Err(RemoteError::NotImage.into()),
            None => return Err(RemoteError::NotStaged.into()),
        };
        if !matches_staged_identity(&staged.expected, study, series, instance) {
            return Err(RemoteError::WrongUid.into());
        }
        if self.check_report.is_some() {
            return Err(RemoteError::Staged.into());
        }
        let report = check_conformance_json_bounded(&staged.parsed, Some(staged.pixel))
            .map_err(|_| ChecksError::ReportBudget)?;
        self.store_checks(report)
    }

    /// Export the bounded DICOM provenance for one exact staged image frame.
    /// Only an explicit capture asks for this, and no pixel bytes enter the reply.
    pub fn capture_provenance(
        &self,
        study: &str,
        series: &str,
        instance: &str,
        frame: u32,
    ) -> Result<String, RemoteError> {
        let staged = match self.staged.as_ref() {
            Some(StagedSource::Image(staged)) => staged,
            Some(StagedSource::Waveform(_)) => return Err(RemoteError::NotImage),
            None => return Err(RemoteError::NotStaged),
        };
        if staged.expected.study_uid != study
            || staged.expected.series_uid != series
            || staged.expected.instance_uid != instance
        {
            return Err(RemoteError::WrongUid);
        }
        if frame >= staged.frames {
            return Err(RemoteError::Frame);
        }
        ocelli_dicom::rendered_capture_provenance_json(
            &staged.parsed,
            &staged.expected,
            frame,
            staged.frames,
        )
        .ok_or(RemoteError::Attribute)
    }

    #[cfg(any(test, not(target_arch = "wasm32")))]
    fn store_checks(&mut self, report: String) -> Result<u32, ChecksError> {
        let len = u32::try_from(report.len()).map_err(|_| ChecksError::ReportBudget)?;
        self.check_address = self.address_for(report.as_bytes());
        self.check_report = Some(report);
        Ok(len)
    }

    /// The report bytes' address, or zero when no report is held.
    #[must_use]
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub const fn checks_ptr(&self) -> u32 {
        self.check_address
    }

    /// Retire the report after copying it out. A repeated release returns zero.
    #[must_use]
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn release_checks(&mut self) -> u32 {
        self.check_address = 0;
        u32::from(self.check_report.take().is_some())
    }

    /// F-249. Walk the staged instance's kept object into the row JSON.
    ///
    /// The walk is `ocelli_dicom`'s one walker over the kept parse, with the
    /// recorded Pixel Data value beside it, so the rows are the local
    /// route's rows for the same instance, the out-of-order notice included.
    /// No parse runs here: the kept parse is the stage's. The identity triple
    /// is checked before the walk, and a refusal leaves no row buffer held.
    /// After the walk the facts record's parse count at offset 68 is
    /// refreshed from the live counter, so the page reads the count of the
    /// parses this instance has had, before any decode as after one. The
    /// rows stay held until [`Self::release_metadata`], a later request or
    /// [`Self::release_body`].
    ///
    /// Returns the row JSON's byte length.
    ///
    /// # Errors
    ///
    /// [`RemoteError::NotStaged`] with no staged instance,
    /// [`RemoteError::NotImage`] for a staged waveform,
    /// [`RemoteError::WrongUid`] for a triple that is not the staged one, and
    /// [`RemoteError::TooLarge`] for rows past the u32 range.
    pub fn metadata(
        &mut self,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        let _ = self.release_metadata();
        let staged = match self.staged.as_ref() {
            Some(StagedSource::Image(staged)) => staged,
            Some(StagedSource::Waveform(_)) => return Err(RemoteError::NotImage),
            None => return Err(RemoteError::NotStaged),
        };
        if !matches_staged_identity(&staged.expected, study, series, instance) {
            return Err(RemoteError::WrongUid);
        }
        let lengths = PixelValueLengths {
            pixel: Some(staged.pixel),
            float: None,
            double: None,
        };
        let rows = metadata_rows_json_parsed_with_pixel_lengths(&staged.parsed, &lengths);
        let len = u32::try_from(rows.len()).map_err(|_| RemoteError::TooLarge)?;
        let parse_count = self.parse_count;
        if let Some(staged) = self.staged.as_mut().and_then(StagedSource::image_mut) {
            put_parse_count(&mut staged.facts, parse_count);
        }
        self.metadata_address = self.address_for(rows.as_bytes());
        self.metadata_rows = Some(rows);
        Ok(len)
    }

    /// The row JSON's address, or 0 when none is held.
    #[must_use]
    pub const fn metadata_ptr(&self) -> u32 {
        match &self.metadata_rows {
            Some(_) => self.metadata_address,
            None => 0,
        }
    }

    /// The held row JSON, for a native test. Empty when none is held.
    #[must_use]
    pub fn metadata_rows(&self) -> &str {
        self.metadata_rows.as_deref().unwrap_or("")
    }

    /// Free the row JSON after the worker's copy out.
    ///
    /// `1` when a buffer was held and freed, `0` when there was none.
    #[must_use]
    pub fn release_metadata(&mut self) -> u32 {
        self.metadata_address = 0;
        u32::from(self.metadata_rows.take().is_some())
    }

    /// Decode one named frame into the pre-sized buffers.
    ///
    /// The kept identity is re-checked against the requested triple before
    /// the codec runs, the frame index is checked against the kept frame
    /// count, a colour frame carrying a LUT sequence is refused by name,
    /// and the frame is decoded, unpacked and mapped into the pre-sized
    /// sample buffer. The facts record is written bytewise at the approved
    /// offsets, and a frame's VOI LUT item into the VOI LUT wire. No
    /// route-owned buffer is allocated here except three one-time
    /// reservations: the mask wire at the first masked decode, the VOI LUT
    /// wire at the first decode of a frame that carries an item, and the u16
    /// wire at the first decode whose samples are all exact.
    ///
    /// Returns the sample byte length.
    ///
    /// # Errors
    ///
    /// [`RemoteError::WrongUid`], [`RemoteError::Frame`],
    /// [`RemoteError::VoiLut`] and [`RemoteError::ModalityLut`] for a
    /// colour frame,
    /// [`RemoteError::UnsupportedSyntax`], [`RemoteError::Decode`], or
    /// [`RemoteError::Attribute`], each preserving the staged instance.
    /// [`RemoteError::ReconstructionBusy`] also preserves the last decoded
    /// facts, samples, mask and display aspect for a retry.
    pub fn decode_staged(
        &mut self,
        frame: u32,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        let aspect_ready = self
            .staged
            .as_mut()
            .and_then(StagedSource::image_mut)
            .is_some_and(|staged| std::mem::take(&mut staged.aspect_ready));
        {
            let staged = self
                .staged
                .as_mut()
                .and_then(StagedSource::image_mut)
                .ok_or(RemoteError::WrongUid)?;
            // F-325. A decode that refuses before its samples are written
            // must not leave the previous frame's u16 wire answering for
            // this one. The length is zeroed here and set only once the
            // decode has succeeded, beside the mask and VOI LUT lengths, so
            // after any refusal the accessor answers zero rather than a
            // length.
            staged.u16_len = 0;
            // The retained triple was validated before staging. Exact
            // comparison also refuses malformed foreign strings, without
            // allocating three new UID owners for every frame step.
            if !matches_staged_identity(&staged.expected, study, series, instance) {
                return Err(RemoteError::WrongUid);
            }
            if frame >= staged.frames {
                return Err(RemoteError::Frame);
            }
        }
        let frame_index = usize::try_from(frame).map_err(|_| RemoteError::Frame)?;

        let staged = self
            .staged
            .as_mut()
            .and_then(StagedSource::image_mut)
            .ok_or(RemoteError::WrongUid)?;
        let frames = usize::try_from(staged.frames).map_err(|_| RemoteError::Frame)?;
        let presentation = if staged.frame_metadata.per_frame.is_empty() {
            staged.frame_metadata.common
        } else {
            *staged
                .frame_metadata
                .per_frame
                .get(frame_index)
                .ok_or(RemoteError::Frame)?
        };
        // The LUT items resolved at stage time. A malformed item refuses
        // before any decode, the order the by-name refusals had. Stage 1 and
        // stage 2 are monochrome stages on this route and a colour frame has
        // no window, D-29, so a colour frame that carries either item is
        // still refused by name rather than drawn without it.
        let modality_lut = presentation.modality_lut?;
        let voi_lut = presentation.voi_lut?;
        if staged.kind == SampleKind::Colour {
            if voi_lut.is_some() {
                return Err(RemoteError::VoiLut);
            }
            if modality_lut.is_some() {
                return Err(RemoteError::ModalityLut);
            }
        }
        let window_rule = self.window_rule;
        let pt_rule = self.pt_rule;
        let encoded = staged.encoded.as_ref().map_err(|error| *error)?;

        // Decode the named frame into the pre-sized one-frame buffer.
        let content = decode_frame(
            &staged.parsed,
            &staged.desc,
            staged.registry.as_ref(),
            staged.expected.instance_uid.as_str(),
            frames,
            frame_index,
            staged.byte_order,
            encoded.as_ref(),
            staged.native_words.as_deref().map_err(|error| *error)?,
            &mut staged.frame_bytes,
        )
        .inspect_err(|&error| {
            if error == RemoteError::ReconstructionBusy {
                staged.aspect_ready = aspect_ready;
            }
        })?;

        // Unpack through the library's one mask-and-sign-extend reader,
        // PS3.3 C.7.6.3.
        staged
            .description
            .unpack(
                staged.frame_bytes.as_slice(),
                // Every registry and native decoder emits canonical LE
                // containers. The transfer syntax order belongs only to
                // input reconstruction and the encoded identity.
                ByteOrder::LittleEndian,
                &mut staged.stored_scratch,
            )
            .map_err(|_| RemoteError::Decode)?;

        let kind = staged.kind;
        let rows_u = usize::try_from(staged.description.dimensions.rows())
            .map_err(|_| RemoteError::Attribute)?;
        let columns_u = usize::try_from(staged.description.dimensions.columns())
            .map_err(|_| RemoteError::Attribute)?;
        let pixels = rows_u
            .checked_mul(columns_u)
            .ok_or(RemoteError::Attribute)?;
        let columns = columns_u;
        let sample_len = kind.sample_bytes(pixels).ok_or(RemoteError::Attribute)?;

        // A VOI LUT item governs stage 2 over any pair, PS3.3 C.11.2 and
        // `open_frame`'s own rule, so the pair is not read for that frame.
        let window = if voi_lut.is_some() {
            None
        } else {
            presentation.window?
        };

        // Stage 1 for a monochrome frame, PS3.3 C.11.1: the frame's Modality
        // LUT Sequence item when it has one, built once at stage time, which
        // wins over Rescale Slope and Rescale Intercept, otherwise the
        // frame's own rescale. `None` for colour.
        let rescaled;
        let modality: Option<&ModalityTransform> = match (kind, modality_lut) {
            (SampleKind::Monochrome, Some(at)) => Some(
                staged
                    .frame_metadata
                    .modality_luts
                    .get(at)
                    .ok_or(RemoteError::Attribute)?,
            ),
            (SampleKind::Monochrome, None) => {
                let (slope, intercept) = presentation.rescale?;
                rescaled = ModalityTransform::new(None, Some(slope), Some(intercept))
                    .map_err(|_| RemoteError::Attribute)?;
                Some(&rescaled)
            }
            (SampleKind::Colour, _) => None,
        };

        match (kind, modality) {
            (SampleKind::Monochrome, Some(transform)) => {
                write_modality_samples(
                    staged.stored_scratch.as_slice(),
                    transform,
                    &mut staged.samples,
                )?;
            }
            (SampleKind::Monochrome, None) => return Err(RemoteError::Attribute),
            (SampleKind::Colour, _) => {
                // Stage 4, built once at stage time with the F-240 ICC
                // subset attached. No modality transform is applied to
                // colour samples.
                let transform = staged.colour.as_ref().ok_or(RemoteError::Attribute)?;
                transform
                    .map_into(
                        staged.stored_scratch.as_slice(),
                        &mut staged.rgb_scratch,
                        columns,
                    )
                    .map_err(|_| RemoteError::Decode)?;
                write_rgb_samples(staged.rgb_scratch.as_slice(), &mut staged.samples)?;
            }
        }

        // F-303. A pair whose VOI LUT Function cannot be read, an
        // unrecognised value among them, PS3.3 C.11.2.1.3, is refused here,
        // before the percentile is consulted, as a pair whose centre and
        // width counts disagree already is above. So a malformed attribute
        // is refused whatever the rule and the pixels.
        if let Some(window) = window {
            window.function?;
        }

        // F-303. The PET percentile window, for a PT monochrome frame while
        // the rule is on, over the values stage 1 wrote above, PS3.3 C.11.1,
        // so it ranks exactly what is drawn and applies the modality
        // transform only once. It is computed only when no VOI LUT item
        // governs stage 2: the incumbent replaces the viewport's window and
        // keeps its VOI LUT, which its renderer applies over any window. Any
        // refusal, too few positive values among them, falls through to
        // F-300's order below.
        let percentile = match (pt_rule.as_ref(), modality) {
            (Some(rule), Some(_)) if staged.is_pt && voi_lut.is_none() => {
                // The fused reader derives its stride from the slice length,
                // so it must see exactly one four-byte slot per stored
                // sample. A buffer carrying whole extra slots is refused
                // rather than ranked with a different stride.
                let stored_count = staged
                    .description
                    .sample_count()
                    .map_err(|_| RemoteError::Attribute)?;
                let stored_bytes = stored_count.checked_mul(4).ok_or(RemoteError::Attribute)?;
                if staged.samples.len() != stored_bytes {
                    return Err(RemoteError::Decode);
                }
                let samples = staged
                    .samples
                    .get(..stored_bytes)
                    .ok_or(RemoteError::Decode)?;
                positive_percentile_window_samples(samples, rule, &mut staged.percentile_scratch)
                    .ok()
            }
            _ => None,
        };

        // F-325. The samples just written: when every one is an exact
        // unsigned integer in `0..=65535` the same frame travels as one
        // little-endian word per sample, and the render worker builds its
        // compact cache entry from the words with no eligibility pass of its
        // own. The buffer belongs to the staged instance, so it is reserved
        // once per staged body and dropped with it. Until that body's first
        // eligible decode the probe runs on every decode, because the guard is
        // the reserved buffer's address. That first eligible decode scans the
        // samples twice, once to admit them and once to write the words, and
        // reserves the half-frame buffer. Later frames of the same body write
        // in one pass into it. A stack of single-frame instances therefore
        // pays the two scans and one half-frame reservation per slice. A frame that is not all
        // exact reports 0 and leaves the f32 wire the only one it can send.
        let u16_len = if staged.u16_address == 0 {
            if !samples_all_exact(staged.samples.as_slice()) {
                0
            } else {
                staged.u16_wire = vec![0_u8; staged.samples.len() / 2];
                // The address is taken while the buffer is at its full
                // length, as the mask wire's is.
                #[cfg(target_arch = "wasm32")]
                {
                    staged.u16_address = buffer_address(staged.u16_wire.as_slice());
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.next_address = next_nonzero(self.next_address);
                    staged.u16_address = self.next_address;
                }
                let written =
                    write_u16_wire(staged.samples.as_slice(), staged.u16_wire.as_mut_slice());
                match written {
                    Some(len) => u32::try_from(len).map_err(|_| RemoteError::Attribute)?,
                    None => 0,
                }
            }
        } else {
            match write_u16_wire(staged.samples.as_slice(), staged.u16_wire.as_mut_slice()) {
                Some(len) => u32::try_from(len).map_err(|_| RemoteError::Attribute)?,
                None => 0,
            }
        };

        // The window the record carries: the frame's VOI LUT item, the PET
        // percentile window, the frame's own usable pair, a computed window
        // over this frame's own samples, or the colour no-window form
        // documented at the top of this module.
        let (center, width, fn_code, window_source, window_index) = if voi_lut.is_some() {
            // F-300. The item travels as the VOI LUT wire below and the
            // record carries no window, PS3.3 C.11.2.
            (
                0.0,
                0.0,
                WINDOW_FN_LINEAR,
                VOI_LUT_WINDOW_SOURCE,
                AUTO_WINDOW_INDEX,
            )
        } else if let Some(percentile) = percentile {
            // F-303. Drawn LINEAR_EXACT, PS3.3 C.11.2.1.3.2, the operator's
            // decision 2 of 2026-12-03, and recorded over the file's pair,
            // as the incumbent's `withPetWindow` replaces the default VOI.
            (
                percentile.center,
                percentile.width,
                WINDOW_FN_LINEAR_EXACT,
                PERCENTILE_WINDOW_SOURCE,
                AUTO_WINDOW_INDEX,
            )
        } else if let Some(window) = window {
            (
                window.center,
                window.width,
                window.function?,
                FILE_WINDOW_SOURCE,
                window.index,
            )
        } else if let Some(transform) = modality {
            // F-300. The range window, `window_source` 3, LINEAR_EXACT,
            // PS3.3 C.11.2.1.3.2, over the values stage 1 wrote. A frame
            // whose values are all equal forms no window, because
            // LINEAR_EXACT needs `w > 0`, and records the no-window
            // disposition, `window_source` 2.
            let ranged = || match range_window(&staged.stored_scratch, transform) {
                Ok(range) => (
                    range.center,
                    range.width,
                    WINDOW_FN_LINEAR_EXACT,
                    RANGE_WINDOW_SOURCE,
                    AUTO_WINDOW_INDEX,
                ),
                Err(_) => (
                    0.0,
                    0.0,
                    WINDOW_FN_LINEAR,
                    REFUSED_AUTO_WINDOW_SOURCE,
                    AUTO_WINDOW_INDEX,
                ),
            };
            match window_rule {
                WindowRule::Range => ranged(),
                // PS3.3 C.11.2.1.3.2, the automatic window over this
                // frame's own samples, `window_fn` LINEAR_EXACT and
                // `window_source` 1. The stored scratch is already unpacked
                // for the samples, so the window reads it and materialises
                // only the histogram route's fixed counts or, when a sample
                // is not an exact integer in -65,536 through 65,535, its own
                // pool of at most 2^20 values, nothing proportional to the
                // frame. The padding range is left out, PS3.3 C.7.5.1.1.2, exactly as the local route's
                // automatic window leaves it out. A padding range that
                // cannot be read, or an automatic window the pool refuses,
                // refuses only this image's own automatic window, and the
                // frame falls back to the range window.
                WindowRule::Auto => match staged.padding.and_then(|padding| {
                    auto_window(&staged.stored_scratch, transform, padding)
                        .map_err(|_| RemoteError::Attribute)
                }) {
                    Ok(auto) => (
                        auto.center,
                        auto.width,
                        WINDOW_FN_LINEAR_EXACT,
                        AUTO_WINDOW_SOURCE,
                        AUTO_WINDOW_INDEX,
                    ),
                    Err(_) => ranged(),
                },
            }
        } else {
            (
                0.0,
                0.0,
                WINDOW_FN_LINEAR,
                AUTO_WINDOW_SOURCE,
                AUTO_WINDOW_INDEX,
            )
        };

        // The record, written bytewise at the approved offsets. The
        // reserved u32 at offset 72 carries the presentation notice code,
        // F-247.
        let invert = u32::from(
            staged.description.layout.photometric_interpretation()
                == PhotometricInterpretation::Monochrome1,
        );
        // F-247. The frame's own mask, built from the kept parse with the
        // same reader and builder the local route calls, then written into
        // the pre-sized wire buffer. An unmasked frame leaves the length 0
        // and costs one probe.
        let (mask, presentation_code) = {
            let colour_frame = kind == SampleKind::Colour;
            build_frame_mask(&staged.parsed, frame, colour_frame)
        };
        let mask_len = match &mask {
            Some(mask) => {
                // F-247, the review pass 1 ruling. The wire's checked
                // maximum is reserved at this instance's first masked
                // decode and never resized, so no per-frame decode
                // allocation belongs to it. The address is taken while the
                // buffer is at its full length, and a decode never grows
                // the Vec past that capacity, so the address stays the
                // write address. An unmasked frame on the same instance
                // after a masked one reuses the reserved buffer and never
                // grows it.
                if staged.mask_address == 0 {
                    let max = mask_wire_max(pixels).ok_or(RemoteError::Attribute)?;
                    staged.mask_wire = vec![0_u8; max];
                    // The address is taken while the buffer is at its full
                    // length. On wasm32 it is the allocation's own address.
                    // On a 64-bit host the session's counter names it, and
                    // the direct field access stays disjoint from the
                    // staged borrow.
                    #[cfg(target_arch = "wasm32")]
                    {
                        staged.mask_address = buffer_address(staged.mask_wire.as_slice());
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.next_address = next_nonzero(self.next_address);
                        staged.mask_address = self.next_address;
                    }
                }
                staged.mask_wire.clear();
                mask.encode(&mut staged.mask_wire);
                u32::try_from(staged.mask_wire.len()).map_err(|_| RemoteError::Attribute)?
            }
            None => 0_u32,
        };
        // F-300. The frame's VOI LUT item as the wire, written into the
        // buffer reserved at this instance's first decode of a frame that
        // carries one, to the largest item's length, and never grown, so
        // the address taken at the reservation stays the write address.
        let voi_len = match voi_lut {
            Some(at) => {
                let lut = staged
                    .frame_metadata
                    .voi_luts
                    .get(at)
                    .ok_or(RemoteError::Attribute)?;
                if staged.voi_address == 0 {
                    staged.voi_wire = vec![0_u8; staged.frame_metadata.voi_wire_max];
                    #[cfg(target_arch = "wasm32")]
                    {
                        staged.voi_address = buffer_address(staged.voi_wire.as_slice());
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.next_address = next_nonzero(self.next_address);
                        staged.voi_address = self.next_address;
                    }
                }
                let written = write_voi_wire(lut, &mut staged.voi_wire)?;
                u32::try_from(written).map_err(|_| RemoteError::Attribute)?
            }
            None => 0_u32,
        };
        let series_id = ContentId::of(staged.expected.series_uid.as_bytes(), &[], &[]).0;
        let columns_u32 = staged.description.dimensions.columns();
        let rows_u32 = staged.description.dimensions.rows();
        let sample_len_u32 = u32::try_from(sample_len).map_err(|_| RemoteError::Attribute)?;
        let icc = staged.icc;
        let icc_kind = staged.icc_kind;
        let record_frames = staged.frames;
        let parse_count = staged.parse_count;
        write_facts(
            &mut staged.facts,
            kind,
            columns_u32,
            rows_u32,
            record_frames,
            sample_len_u32,
            center,
            width,
            fn_code,
            invert,
            window_source,
            window_index,
            icc,
            icc_kind,
            content,
            series_id,
            parse_count,
            presentation_code,
        );
        staged.mask_len = mask_len;
        staged.voi_len = voi_len;
        staged.u16_len = u16_len;
        Ok(sample_len_u32)
    }

    /// F-300. Store the window rules for every later decode on this route,
    /// whatever is staged then.
    ///
    /// `default_rule` 0 is the automatic window, falling back to the range
    /// window when it refuses, the library default. 1 is the range window
    /// for every pair-less monochrome frame that the PET rule below does not
    /// window. A frame's own pair and its VOI LUT item always win over
    /// either rule.
    ///
    /// F-303. `pt_enabled` 1 turns on the PET percentile window, the rule
    /// `PercentileRule::new(pt_upper, pt_sample_target, pt_min_count)`
    /// builds, for every PT monochrome frame without a VOI LUT item. It wins
    /// over the frame's pair, and a frame it forms no window for falls
    /// through to the order above. `pt_enabled` 0 turns it off and the three
    /// `pt_` values are then not read. The scratch a staged PT instance
    /// needs is reserved here, so no decode allocates it.
    ///
    /// Returns 1 when the rules are stored, and 0, with the previous rules
    /// kept whole, for a `default_rule` other than 0 or 1, a `pt_enabled`
    /// other than 0 or 1, or a PET rule `PercentileRule::new` refuses. A
    /// repeated identical call answers 1 and changes nothing.
    #[must_use]
    pub fn set_window_rules(
        &mut self,
        default_rule: u32,
        pt_enabled: u32,
        pt_upper: f64,
        pt_sample_target: u32,
        pt_min_count: u32,
    ) -> u32 {
        let rule = match default_rule {
            0 => WindowRule::Auto,
            1 => WindowRule::Range,
            _ => return 0,
        };
        let pt_rule = match pt_enabled {
            0 => None,
            1 => match PercentileRule::new(pt_upper, pt_sample_target, pt_min_count) {
                Ok(pt_rule) => Some(pt_rule),
                Err(_) => return 0,
            },
            _ => return 0,
        };
        self.window_rule = rule;
        self.pt_rule = pt_rule;
        if let Some(staged) = self.staged.as_mut().and_then(StagedSource::image_mut) {
            reserve_percentile_scratch(staged, pt_rule.as_ref());
        }
        1
    }

    /// F-300. The staged image's Modality (0008,0060), trimmed of its
    /// padding, PS3.5 6.2, or the empty string when it is absent or not
    /// exactly one value.
    ///
    /// # Errors
    ///
    /// [`RemoteError::NotStaged`] when nothing is staged and
    /// [`RemoteError::NotImage`] for a staged waveform.
    pub fn stage_modality(&self) -> Result<&str, RemoteError> {
        match &self.staged {
            Some(StagedSource::Image(staged)) => Ok(staged.modality.as_str()),
            Some(StagedSource::Waveform(_)) => Err(RemoteError::NotImage),
            None => Err(RemoteError::NotStaged),
        }
    }

    /// F-300. The write address of the reserved VOI LUT wire, 0 until a
    /// decode of a frame that carries an item reserves it, or when nothing
    /// is staged. The length is [`Self::voi_lut_len`].
    #[must_use]
    pub const fn voi_lut_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.voi_address,
            _ => 0,
        }
    }

    /// F-300. The last decode's VOI LUT wire length, 0 when that frame has
    /// no item.
    #[must_use]
    pub const fn voi_lut_len(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.voi_len,
            _ => 0,
        }
    }

    /// F-300. The last decode's VOI LUT wire, or an empty slice when that
    /// frame has no item, for a native test.
    #[must_use]
    pub fn voi_lut(&self) -> &[u8] {
        match self.staged.as_ref().and_then(StagedSource::image) {
            Some(staged) if staged.voi_len > 0 => {
                let end = usize::try_from(staged.voi_len).unwrap_or(0);
                staged.voi_wire.get(..end).unwrap_or(&[])
            }
            _ => &[],
        }
    }

    /// The write address of the pre-sized sample buffer, or 0 when none.
    #[must_use]
    pub const fn sample_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.samples_address,
            _ => 0,
        }
    }

    /// F-325. The write address of the u16 wire buffer, 0 until this
    /// instance's first decode whose samples are all exact, or when nothing
    /// is staged. The length is [`Self::sample_bytes_u16`].
    #[must_use]
    pub const fn sample_u16_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.u16_address,
            _ => 0,
        }
    }

    /// F-325. The last decode's u16 wire length in bytes, 0 when a sample
    /// was not an exact unsigned integer in `0..=65535`, so the caller sends
    /// the f32 samples `decode_staged` returned the length of.
    #[must_use]
    pub const fn sample_bytes_u16(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.u16_len,
            _ => 0,
        }
    }

    /// F-325. The last decode's u16 wire, or an empty slice when a sample
    /// was not exact, for a native test.
    #[must_use]
    pub fn u16_wire(&self) -> &[u8] {
        match self.staged.as_ref().and_then(StagedSource::image) {
            Some(staged) if staged.u16_len > 0 => {
                let end = usize::try_from(staged.u16_len).unwrap_or(0);
                staged.u16_wire.get(..end).unwrap_or(&[])
            }
            _ => &[],
        }
    }

    /// The write address of the facts record, or 0 when nothing is staged.
    #[must_use]
    pub const fn facts_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.facts_address,
            _ => 0,
        }
    }

    /// The write address of the reserved mask wire buffer, 0 until a masked
    /// decode reserves it, or when nothing is staged, F-247.
    #[must_use]
    pub const fn mask_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.mask_address,
            _ => 0,
        }
    }

    /// The decoded samples of the last decode, for a native test.
    #[must_use]
    pub fn samples(&self) -> &[u8] {
        self.staged
            .as_ref()
            .and_then(StagedSource::image)
            .map_or(&[], |staged| staged.samples.as_slice())
    }

    /// The facts record of the last decode, for a native test.
    #[must_use]
    pub fn facts(&self) -> &[u8] {
        self.staged
            .as_ref()
            .and_then(StagedSource::image)
            .map_or(&[], |staged| staged.facts.as_slice())
    }

    /// The mask wire of the last decode, or an empty slice when the frame
    /// has no mask, F-247, for a native test.
    #[must_use]
    pub fn mask(&self) -> &[u8] {
        match self.staged.as_ref().and_then(StagedSource::image) {
            Some(staged) if staged.mask_len > 0 => {
                let end = usize::try_from(staged.mask_len).unwrap_or(0);
                staged.mask_wire.get(..end).unwrap_or(&[])
            }
            _ => &[],
        }
    }

    /// The mask wire's length of the last decode, 0 when the frame has no
    /// mask, F-247, for a native test.
    #[must_use]
    pub const fn mask_len(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Image(staged)) => staged.mask_len,
            _ => 0,
        }
    }

    /// The resolved sample kind of the staged instance.
    #[must_use]
    pub const fn sample_kind(&self) -> Option<SampleKind> {
        match &self.staged {
            Some(StagedSource::Image(staged)) => Some(staged.kind),
            _ => None,
        }
    }

    /// Bounded parses run for the staged instance, for a native test.
    #[must_use]
    pub const fn parse_count(&self) -> u32 {
        if self.staged.is_some() {
            self.parse_count
        } else {
            0
        }
    }

    /// Native classification after a successful stage: image0, waveform1.
    /// # Errors
    /// Returns staged when no source is held.
    pub fn stage_kind(&self) -> Result<u32, RemoteError> {
        match &self.staged {
            Some(StagedSource::Image(_)) => Ok(0),
            Some(StagedSource::Waveform(_)) => Ok(1),
            None => Err(RemoteError::Staged),
        }
    }

    /// Requalify the held waveform's identity and return its existing length.
    /// # Errors
    /// waveform-none without a waveform, wrong-uid for a different identity.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waveform_staged(
        &self,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        match &self.staged {
            Some(StagedSource::Waveform(waveform)) => waveform.len_for(study, series, instance),
            _ => Err(RemoteError::WaveformNone),
        }
    }

    /// Address of the current waveform, otherwise0. Native hosts use a token.
    #[must_use]
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waveform_ptr(&self) -> u32 {
        match &self.staged {
            Some(StagedSource::Waveform(waveform)) => waveform.address(),
            _ => 0,
        }
    }

    /// Borrow the exact retained wire for a native consumer, without a copy.
    #[must_use]
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waveform_record(&self) -> &[u8] {
        match &self.staged {
            Some(StagedSource::Waveform(waveform)) => &waveform.record,
            _ => &[],
        }
    }

    fn address_for(&mut self, bytes: &[u8]) -> u32 {
        #[cfg(target_arch = "wasm32")]
        {
            buffer_address(bytes)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = bytes;
            self.next_address = next_nonzero(self.next_address);
            self.next_address
        }
    }
}

/// The write address of an owned buffer on wasm32: the allocation's own
/// address, taken while the buffer is at its full length. A later
/// allocation may reuse that address. A free function, so a caller that
/// holds a staged buffer's borrow can take a lazily reserved buffer's
/// address without a second borrow of the route.
#[cfg(target_arch = "wasm32")]
fn buffer_address(bytes: &[u8]) -> u32 {
    let addr = match bytes.first() {
        Some(byte) => core::ptr::from_ref(byte).addr(),
        None => 0,
    };
    u32::try_from(addr).unwrap_or(0)
}

impl Default for StagedDecode {
    fn default() -> Self {
        Self::new()
    }
}

/// The prepared facts of one staged instance, before the buffers are filled.
struct Prepared {
    kind: SampleKind,
    pixels: usize,
    stored_count: usize,
    desc: FrameDesc,
    description: StoredPixelDescription,
    byte_order: ByteOrder,
    colour: Option<ColorTransform>,
    icc: u32,
    icc_kind: u32,
    /// The padding range for the automatic window, read once at staging.
    /// The refusal is carried, not raised, so only the decode that needs it
    /// is blocked, exactly as the local route carries it.
    padding: Result<Option<StoredRange>, RemoteError>,
    registry: Option<Registry>,
    frame_bytes: usize,
    native_words: usize,
}

/// Resolve the instance's image attributes, sample kind and pre-sizes.
fn prepare_instance(
    metadata: &MetadataSet,
    object: &DefaultDicomObject,
    path: DispatchPath,
    uid: &str,
) -> Result<Prepared, RemoteError> {
    let photometric = photometric_of(metadata)?;
    let samples_per_pixel = required_u16(metadata, Tag(0x0028, 0x0002))?;
    let rows = required_u16(metadata, Tag(0x0028, 0x0010))?;
    let columns = required_u16(metadata, Tag(0x0028, 0x0011))?;
    let bits_allocated = required_u16(metadata, Tag(0x0028, 0x0100))?;
    let bits_stored = required_u16(metadata, Tag(0x0028, 0x0101))?;
    let high_bit = required_u16(metadata, Tag(0x0028, 0x0102))?;
    let representation = match required_u16(metadata, Tag(0x0028, 0x0103))? {
        0 => PixelRepresentation::Unsigned,
        1 => PixelRepresentation::Signed,
        _ => return Err(RemoteError::Attribute),
    };
    let mono = matches!(
        photometric,
        PhotometricInterpretation::Monochrome1 | PhotometricInterpretation::Monochrome2
    );
    let kind = if mono {
        SampleKind::Monochrome
    } else {
        SampleKind::Colour
    };
    // The colour sample constraint the local route applies: unsigned 8 to
    // 16 stored bits, PS3.3 C.7.6.3.1.3.
    if !mono
        && (representation != PixelRepresentation::Unsigned || !(8..=16).contains(&bits_stored))
    {
        return Err(RemoteError::Attribute);
    }
    let planar = if samples_per_pixel == 3 {
        Some(if path == DispatchPath::Encapsulated {
            PlanarConfiguration::Interleaved
        } else {
            match required_u16(metadata, Tag(0x0028, 0x0006))? {
                0 => PlanarConfiguration::Interleaved,
                1 => PlanarConfiguration::Planar,
                _ => return Err(RemoteError::Attribute),
            }
        })
    } else {
        None
    };
    let layout = SampleLayout::new(
        u8::try_from(samples_per_pixel).map_err(|_| RemoteError::Attribute)?,
        photometric,
        planar,
    )
    .map_err(|_| RemoteError::Attribute)?;
    let dimensions = ImageDimensions::new(u32::from(rows), u32::from(columns))
        .map_err(|_| RemoteError::Attribute)?;
    let stored_bits = StoredBits::new(
        u8::try_from(bits_allocated).map_err(|_| RemoteError::Attribute)?,
        u8::try_from(bits_stored).map_err(|_| RemoteError::Attribute)?,
        u8::try_from(high_bit).map_err(|_| RemoteError::Attribute)?,
        representation,
    )
    .map_err(|_| RemoteError::Attribute)?;
    let pixels = usize::from(rows)
        .checked_mul(usize::from(columns))
        .ok_or(RemoteError::Attribute)?;
    if pixels == 0 {
        return Err(RemoteError::Attribute);
    }

    // The padding range for the automatic window, PS3.3 C.7.5.1.1.2, read
    // through the shared reader both decode routes use, exactly as the
    // local route's `stored_padding` reads it: one US or SS value and
    // optional limit, refused when declared above 24 stored bits, where
    // an f32 comparison could be inexact. The Result is carried onto
    // the staged instance, so the refusal reaches only the automatic
    // window, as the record's refused source, and a stored window still
    // applies.
    let padding = decode_support::padding_stored_range(
        metadata,
        photometric,
        representation == PixelRepresentation::Signed,
        bits_stored,
    )
    .map_err(|_| RemoteError::Attribute);

    let Some(pixel_element) = object.get(PIXEL_DATA) else {
        return Err(RemoteError::Attribute);
    };
    let pixel_vr = match pixel_element.vr() {
        VR::OB => PixelDataVr::Ob,
        VR::OW => PixelDataVr::Ow,
        _ => return Err(RemoteError::Attribute),
    };
    let codec_representation = match representation {
        PixelRepresentation::Unsigned => ocelli_codec::PixelRepresentation::Unsigned,
        PixelRepresentation::Signed => ocelli_codec::PixelRepresentation::Signed,
    };
    let desc = FrameDesc::new(FrameDescInput {
        rows,
        columns,
        samples_per_pixel,
        bits_allocated,
        bits_stored,
        high_bit,
        pixel_representation: codec_representation,
        photometric_interpretation: decode_support::photometric_name(photometric).to_owned(),
        pixel_data_vr: pixel_vr,
    })
    .map_err(|_| RemoteError::Attribute)?;

    let encoding = if path == DispatchPath::Encapsulated {
        PixelDataEncoding::Encapsulated
    } else {
        PixelDataEncoding::Native
    };

    // The decoded shape the registry reports, or the preserved native shape.
    let mut registry = None;
    let (decoded_photometric, decoded_layout) = if path == DispatchPath::Encapsulated {
        let built = decode_support::build_registry().map_err(map_codec_support)?;
        let decoder = built
            .decoder(uid)
            .map_err(|_| RemoteError::UnsupportedSyntax)?;
        let decoded_photometric = match decoder.decode_photometric_interpretation(&desc) {
            DecodePhotometricInterpretation::Preserved => DecodedPhotometric::Preserved,
            DecodePhotometricInterpretation::Rgb => DecodedPhotometric::Rgb,
        };
        let decoded_layout = match decoder.decode_sample_layout(&desc) {
            DecodeSampleLayout::Preserved => DecodedLayout::Preserved,
            DecodeSampleLayout::Interleaved => DecodedLayout::Interleaved,
        };
        registry = Some(built);
        (decoded_photometric, decoded_layout)
    } else {
        (DecodedPhotometric::Preserved, DecodedLayout::Preserved)
    };

    // Native 4:2:2 counts stored pairs. For compressed colour that the
    // decoder expands to RGB, count the dense output, including odd widths.
    // Keep the source layout for colour resolution below.
    let unpack_layout = if decoded_photometric == DecodedPhotometric::Rgb
        && photometric != PhotometricInterpretation::Rgb
    {
        SampleLayout::new(
            3,
            PhotometricInterpretation::Rgb,
            Some(PlanarConfiguration::Interleaved),
        )
        .map_err(|_| RemoteError::Attribute)?
    } else {
        layout
    };
    let description = StoredPixelDescription::new(dimensions, unpack_layout, stored_bits);
    let stored_count = description
        .sample_count()
        .map_err(|_| RemoteError::Attribute)?;

    // Stage 4 for colour and palette, built once: the palette LUT, the
    // resolved colour space, the display scale, and the F-240 ICC subset.
    let (colour, icc, icc_kind) = if mono {
        (None, 0_u32, 0_u32)
    } else {
        let palette = palette_color_lut(metadata).map_err(|_| RemoteError::Attribute)?;
        let mut transform = ColorTransform::resolve(
            layout,
            encoding,
            decoded_photometric,
            decoded_layout,
            palette,
        )
        .map_err(|_| RemoteError::Attribute)?;
        if transform.palette().is_none() {
            let scale = DisplayScale::from_bits(bits_stored).map_err(|_| RemoteError::Attribute)?;
            transform = transform
                .with_sample_scale(scale)
                .map_err(|_| RemoteError::Attribute)?;
        }
        match icc_outcome(metadata) {
            (status, kind_code, Some(profile)) => {
                transform = transform.with_icc(IccTransform::from(profile));
                (Some(transform), status, kind_code)
            }
            (status, kind_code, None) => (Some(transform), status, kind_code),
        }
    };

    let frame_bytes = desc.output_len();
    // OB or OW is the complete Pixel Data value, including all frames and
    // its padding. Bound the scratch by that actual parsed value, never by
    // an untrusted declared frame count or one frame's sample count.
    let native_words = if path == DispatchPath::Encapsulated {
        0
    } else if pixel_vr == PixelDataVr::Ow {
        pixel_element
            .value()
            .to_bytes()
            .map_err(|_| RemoteError::Attribute)?
            .len()
    } else {
        // An OB value with no byte form keeps its refusal at decode, where
        // the empty retained value fails the native frame index as before.
        pixel_element
            .value()
            .to_bytes()
            .map_or(0, |bytes| bytes.len())
    };

    Ok(Prepared {
        kind,
        pixels,
        stored_count,
        desc,
        description,
        byte_order: decode_support::byte_order_for(path),
        colour,
        icc,
        icc_kind,
        padding,
        registry,
        frame_bytes,
        native_words,
    })
}

/// The route's single bounded parse, counted.
///
/// `counter` is incremented here and assigned nowhere else, so a second
/// parse anywhere in the route shows up in every later record.
fn parse_bounded(
    body: &[u8],
    kind: &SourceResponseKind,
    counter: &mut u32,
) -> Result<ParsedDicom, RemoteError> {
    *counter += 1;
    let limits = SourceResponseLimits {
        encoded_body_max: usize::try_from(MAX_STAGED_BYTES).unwrap_or(usize::MAX),
        decoded_max: usize::try_from(MAX_STAGED_BYTES).unwrap_or(usize::MAX),
        max_parts: 1,
        max_rows: 0,
    };
    let batch = DicomwebSource
        .consume_borrowed(body, kind, &limits)
        .map_err(map_source)?;
    match batch {
        SourceBatch::Instances(mut instances) => match instances.pop() {
            Some(parsed) if instances.is_empty() => Ok(parsed),
            _ => Err(RemoteError::NotPart10),
        },
        _ => Err(RemoteError::NotPart10),
    }
}

/// Decode the named frame's bytes into the pre-sized one-frame buffer.
///
/// Route-owned output buffers and encoded spans were prepared at staging.
/// Codec-internal working storage remains owned by the decoder library.
#[allow(clippy::too_many_arguments)]
fn decode_frame(
    parsed: &ParsedDicom,
    desc: &FrameDesc,
    registry: Option<&Registry>,
    instance_uid: &str,
    frames: usize,
    frame_index: usize,
    byte_order: ByteOrder,
    encoded_frames: Option<&EncodedFrames>,
    native_words: &[u8],
    frame_bytes: &mut [u8],
) -> Result<u64, RemoteError> {
    let path = parsed.transfer_syntax().dispatch_path();
    if path == DispatchPath::Encapsulated {
        let registry = registry.ok_or(RemoteError::Decode)?;
        let uid = parsed.transfer_syntax().uid();
        let frames = encoded_frames.ok_or(RemoteError::Decode)?;
        let range = frames.ranges.get(frame_index).ok_or(RemoteError::Frame)?;
        let encoded = frames.bytes.get(range.clone()).ok_or(RemoteError::Decode)?;
        registry
            .decode_with_status(uid, encoded, desc, frame_bytes)
            .map_err(|error| {
                if error == ocelli_codec::DecodeRefusal::ReconstructionBusy {
                    RemoteError::ReconstructionBusy
                } else {
                    RemoteError::Decode
                }
            })?;
        Ok(ContentId::of(instance_uid.as_bytes(), uid.as_bytes(), encoded).0)
    } else {
        // PS3.5 8.1.1 and 8.1.2: the declared Pixel Data VR discriminates the
        // container, OB one byte per sample and OW two. The parser has
        // already byte-swapped the words into host order. Staging serialized
        // them once into the syntax's own word order, and OB bytes as stored.
        // This branch borrows that retained value, with no per-step
        // conversion vector. The kept parse holds the header alone.
        let decoder = decode_support::native_decoder(path).map_err(map_codec_support)?;
        let Some(element) = parsed.object().get(PIXEL_DATA) else {
            return Err(RemoteError::Attribute);
        };
        let bytes: &[u8] = match element.vr() {
            VR::OB | VR::OW => native_words,
            _ => return Err(RemoteError::Decode),
        };
        let index = decoder
            .index_native_value(bytes, frames, desc)
            .map_err(|_| RemoteError::Decode)?;
        index
            .decode_frame(frame_index, frame_bytes)
            .map_err(|_| RemoteError::Decode)?;
        // Native BE word containers have different encoded bytes from
        // the canonical LE decoder output. Their multi-byte sample frame starts and lengths
        // are word aligned. Native 8-bit cells retain their byte values,
        // including OW physical pair ordering resolved by the frame index.
        let encoded = if byte_order == ByteOrder::BigEndian && desc.bits_allocated() >= 16 {
            let start = frame_index
                .checked_mul(frame_bytes.len())
                .ok_or(RemoteError::Decode)?;
            let end = start
                .checked_add(frame_bytes.len())
                .ok_or(RemoteError::Decode)?;
            bytes.get(start..end).ok_or(RemoteError::Decode)?
        } else {
            frame_bytes
        };
        Ok(ContentId::of(
            instance_uid.as_bytes(),
            parsed.transfer_syntax().uid().as_bytes(),
            encoded,
        )
        .0)
    }
}

fn photometric_of(metadata: &MetadataSet) -> Result<PhotometricInterpretation, RemoteError> {
    let Some(element) = metadata.get(Tag(0x0028, 0x0004)) else {
        return Err(RemoteError::Attribute);
    };
    let Some(parts) = element.semantic_text() else {
        return Err(RemoteError::Attribute);
    };
    let Some(code) = parts.into_iter().find(|part| !part.is_empty()) else {
        return Err(RemoteError::Attribute);
    };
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
        _ => Err(RemoteError::Attribute),
    }
}

fn required_u16(metadata: &MetadataSet, tag: Tag) -> Result<u16, RemoteError> {
    let element = metadata.get(tag).ok_or(RemoteError::Attribute)?;
    match element.value() {
        MetadataValue::Unsigned16(values) => match values.first() {
            Some(value) => Ok(*value),
            None => Err(RemoteError::Attribute),
        },
        _ => Err(RemoteError::Attribute),
    }
}

/// F-325. Whether every sample in `samples` is an exact unsigned integer in
/// `0..=65535`, the rule [`compact_word`] states.
///
/// A slice that is not a whole number of four-byte slots answers false,
/// which the caller treats as "not exact": the sample buffer is written
/// whole, so this is a self check rather than a refusal path.
fn samples_all_exact(samples: &[u8]) -> bool {
    let (slots, remainder) = samples.as_chunks::<4>();
    remainder.is_empty()
        && slots
            .iter()
            .all(|slot| compact_word(f32::from_le_bytes(*slot)).is_some())
}

/// F-325. `samples` as the u16 wire, one little-endian word per exact
/// unsigned integer in `0..=65535`, or `None` when one sample is not.
///
/// `wire` must be exactly `samples.len() / 2` bytes. Every sample is read
/// once and its word written once, so the eligible frame pays one pass.
fn write_u16_wire(samples: &[u8], wire: &mut [u8]) -> Option<usize> {
    let (slots, remainder) = samples.as_chunks::<4>();
    if !remainder.is_empty() {
        return None;
    }
    let (words, tail) = wire.as_chunks_mut::<2>();
    if !tail.is_empty() || words.len() != slots.len() {
        return None;
    }
    for (slot, word) in slots.iter().zip(words.iter_mut()) {
        *word = compact_word(f32::from_le_bytes(*slot))?.to_le_bytes();
    }
    Some(wire.len())
}

/// Count of [`write_modality_samples`] calls that took the hoisted rescale
/// branch. Test only, so stage 1 carries no counter and no atomic operation.
#[cfg(test)]
static RESCALE_WRITES: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// Stage 1 into the pre-sized sample buffer: one little-endian `f32`
/// modality value per stored sample, PS3.3 C.11.1.
///
/// The rescale selection, the common CT shape, hoists its slope and
/// intercept out of the loop and applies `stored * slope + intercept` in the
/// one order [`ocelli_pixel::modality`] fixes, the function
/// [`ModalityTransform::apply`] calls for that selection. A Modality LUT
/// Sequence item still goes through `ModalityTransform::apply`, which looks
/// the value up in its table.
///
/// The destination splits into four-byte slots once, [`ColorTransform`]'s
/// `as_chunks` shape, so each sample writes its slot as one array store with
/// no per-iteration `Option` and no dynamic-length copy.
///
/// The length rule is the previous body's, and
/// `the_sample_buffer_length_rule_matches_the_one_value_at_a_time_body`
/// compares the two over a grid of length pairs. The destination must hold a
/// whole number of four-byte slots and at least one slot per stored sample.
/// Whole slots beyond the stored samples are accepted and left untouched,
/// which the previous body accepted too. A destination with a trailing
/// partial slot, or with fewer slots than stored samples, is refused with
/// [`RemoteError::Decode`], and the slots written before that refusal are
/// exactly the ones the previous body wrote.
fn write_modality_samples(
    stored: &[Stored],
    transform: &ModalityTransform,
    samples: &mut [u8],
) -> Result<(), RemoteError> {
    let (slots, remainder) = samples.as_chunks_mut::<4>();
    match transform.rescale() {
        Some((slope, intercept)) => {
            #[cfg(test)]
            RESCALE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            for (value, slot) in stored.iter().zip(slots.iter_mut()) {
                *slot = modality(*value, slope, intercept).0.to_le_bytes();
            }
        }
        None => {
            for (value, slot) in stored.iter().zip(slots.iter_mut()) {
                *slot = transform.apply(*value).0.to_le_bytes();
            }
        }
    }
    if !remainder.is_empty() || stored.len() > slots.len() {
        return Err(RemoteError::Decode);
    }
    Ok(())
}

/// Stage 4's output into the pre-sized sample buffer: three little-endian
/// `f32` display values per pixel.
fn write_rgb_samples(rgb: &[Rgb], samples: &mut [u8]) -> Result<(), RemoteError> {
    let mut chunks = samples.chunks_exact_mut(12);
    for pixel in rgb {
        let Some(slot) = chunks.next() else {
            return Err(RemoteError::Decode);
        };
        slot.get_mut(..4)
            .ok_or(RemoteError::Decode)?
            .copy_from_slice(&pixel.r.to_le_bytes());
        slot.get_mut(4..8)
            .ok_or(RemoteError::Decode)?
            .copy_from_slice(&pixel.g.to_le_bytes());
        slot.get_mut(8..12)
            .ok_or(RemoteError::Decode)?
            .copy_from_slice(&pixel.b.to_le_bytes());
    }
    if !chunks.into_remainder().is_empty() {
        return Err(RemoteError::Decode);
    }
    Ok(())
}

/// F-300. Write one VOI LUT item as the wire into the reserved buffer and
/// return the written length.
///
/// Little-endian `[u32 declared_entry_count][i32 first_mapped][u32 bits]
/// [u32 n][f32; n]`. The declared count is the descriptor's first value as
/// stored, where 0 means 65,536, PS3.3 C.11.2.1.1, and the entries are
/// [`LutDescriptor::values`], so the render session rebuilds the item
/// through `LutDescriptor::new` with no integer cast on either side.
fn write_voi_wire(lut: &LutDescriptor, wire: &mut [u8]) -> Result<usize, RemoteError> {
    let values = lut.values();
    let len = voi_wire_len(values.len()).ok_or(RemoteError::Attribute)?;
    let count = u32::try_from(values.len()).map_err(|_| RemoteError::Attribute)?;
    let out = wire.get_mut(..len).ok_or(RemoteError::Attribute)?;
    let (header, entries) = out.split_at_mut(VOI_LUT_HEADER_BYTES);
    let fields = [
        u32::from(lut.declared_entry_count()).to_le_bytes(),
        lut.first_mapped_input().to_le_bytes(),
        u32::from(lut.bits_per_entry()).to_le_bytes(),
        count.to_le_bytes(),
    ];
    for (slot, field) in header.chunks_exact_mut(4).zip(fields) {
        slot.copy_from_slice(&field);
    }
    for (slot, value) in entries.chunks_exact_mut(4).zip(values) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    Ok(len)
}

/// The VOI LUT Function's record code.
const fn function_code(function: VoiFunction) -> u32 {
    match function {
        VoiFunction::Linear => WINDOW_FN_LINEAR,
        VoiFunction::LinearExact => WINDOW_FN_LINEAR_EXACT,
        VoiFunction::Sigmoid => WINDOW_FN_SIGMOID,
    }
}

/// Map a source parse refusal onto the route's vocabulary.
fn map_source(error: SourceError) -> RemoteError {
    match error {
        SourceError::SizeLimit => RemoteError::TooLarge,
        _ => RemoteError::NotPart10,
    }
}

/// Map the shared resolvers' refusals onto the route's vocabulary.
///
/// The decode vocabulary has no window code, so a policy refusal over
/// readable values, a half rescale pair or an unknown function code, lands
/// on `attribute`, whose page text names an unusable attribute.
fn map_frame_presentation(error: FramePresentationError) -> RemoteError {
    match error {
        FramePresentationError::Attribute => RemoteError::Attribute,
        FramePresentationError::Window => RemoteError::Attribute,
        _ => RemoteError::Attribute,
    }
}

/// Map the shared codec helpers' refusals onto the route's vocabulary.
fn map_codec_support(error: SharedCodecError) -> RemoteError {
    match error {
        SharedCodecError::Decode => RemoteError::Decode,
        SharedCodecError::Attribute => RemoteError::Attribute,
        SharedCodecError::TooLarge => RemoteError::TooLarge,
    }
}

/// The ICC record columns of the staged instance's profile,
/// PS3.3 C.7.6.3.1.6 and deviation D-30.
///
/// `(0, 0, None)` for an absent profile, `(1, 0, Some)` for one in the
/// F-240 subset, `(2, kind, None)` for one present and refused, with the
/// kind numbered in `read_profile`'s order.
fn icc_outcome(metadata: &MetadataSet) -> (u32, u32, Option<IccProfile>) {
    if !has_icc_profile(metadata) {
        return (0, 0, None);
    }
    let Some(bytes) = icc_profile(metadata) else {
        return (2, icc_kinds::MALFORMED, None);
    };
    match IccProfile::parse(bytes) {
        Ok(profile) => (1, 0, Some(profile)),
        Err(error) => (2, icc_kind_of(&error, bytes), None),
    }
}

/// `read_profile`'s 15-kind table, numbered, over the parse error and the
/// profile bytes the named cases read.
fn icc_kind_of(error: &IccError, bytes: &[u8]) -> u32 {
    match error {
        IccError::LookupTableProfile => icc_kinds::LOOKUP_TABLE,
        IccError::UnsupportedClass => match bytes.get(12..16) {
            Some(b"prtr") => icc_kinds::PRINTER,
            Some(b"link") => icc_kinds::DEVICE_LINK,
            Some(b"spac") => icc_kinds::COLOUR_SPACE,
            Some(b"abst") => icc_kinds::ABSTRACT,
            Some(b"nmcl") => icc_kinds::NAMED_COLOUR,
            _ => icc_kinds::UNSUPPORTED_CLASS,
        },
        IccError::UnsupportedColourSpace => match bytes.get(16..20) {
            Some(b"GRAY") => icc_kinds::GREYSCALE,
            _ => icc_kinds::UNSUPPORTED_COLOUR_SPACE,
        },
        IccError::UnsupportedPcs => match bytes.get(20..24) {
            Some(b"Lab ") => icc_kinds::LAB_PCS,
            _ => icc_kinds::UNSUPPORTED_PCS,
        },
        IccError::MissingTag => icc_kinds::INCOMPLETE,
        IccError::UnsupportedCurve => icc_kinds::UNSUPPORTED_CURVE,
        IccError::Malformed => icc_kinds::MALFORMED,
        IccError::TooLarge => icc_kinds::OVERSIZED,
        IccError::UnsupportedIntent => icc_kinds::UNSUPPORTED_INTENT,
    }
}

/// Write the private fixed32 scalar companion, with no heap allocation.
fn write_display_aspect(
    wire: &mut [u8; 32],
    aspect: FrameDisplayAspect,
) -> Result<(), RemoteError> {
    let (source, frame) = match aspect.source {
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::TopLevel) => (0_u32, 0),
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::Shared) => (1, 0),
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::PerFrame(frame)) => {
            (2, u32::try_from(frame).map_err(|_| RemoteError::Frame)?)
        }
        DisplayAspectSource::ImagerPixelSpacing => (3, 0),
        DisplayAspectSource::AssumedSquare => (4, 0),
    };
    let status = match aspect.status {
        DisplayAspectStatus::Usable => 0_u32,
        DisplayAspectStatus::Unavailable => 1,
        DisplayAspectStatus::SingletonUnavailable => 2,
        DisplayAspectStatus::AssumedSquare => 3,
    };
    let mut duplicates = 0_u32;
    for (source, bit) in [
        (FunctionalGroupSource::TopLevel, 1),
        (FunctionalGroupSource::Shared, 2),
        (FunctionalGroupSource::PerFrame(0), 4),
    ] {
        if aspect.duplicates.contains(source) {
            duplicates |= bit;
        }
    }
    wire.get_mut(0..8)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&aspect.row_step.to_le_bytes());
    wire.get_mut(8..16)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&aspect.column_step.to_le_bytes());
    wire.get_mut(16..20)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&source.to_le_bytes());
    wire.get_mut(20..24)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&status.to_le_bytes());
    wire.get_mut(24..28)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&frame.to_le_bytes());
    wire.get_mut(28..32)
        .ok_or(RemoteError::Attribute)?
        .copy_from_slice(&duplicates.to_le_bytes());
    Ok(())
}

/// Write the facts record bytewise at the approved offsets.
///
/// No `repr(C)` cast: the two `u64` fields at 52 and 60 are not 8-aligned.
#[allow(clippy::too_many_arguments)]
fn write_facts(
    facts: &mut [u8; FACTS_BYTES],
    kind: SampleKind,
    columns: u32,
    rows: u32,
    frames: u32,
    sample_len: u32,
    center: f32,
    width: f32,
    fn_code: u32,
    invert: u32,
    window_source: u32,
    window_index: u32,
    icc: u32,
    icc_kind: u32,
    content: u64,
    series: u64,
    parse_count: u32,
    presentation: u32,
) {
    put_u32(facts, facts::KIND, kind.code());
    put_u32(facts, facts::COLUMNS, columns);
    put_u32(facts, facts::ROWS, rows);
    put_u32(facts, facts::FRAMES, frames);
    put_u32(facts, facts::SAMPLE_LEN, sample_len);
    put_u32(facts, facts::WINDOW_CENTER, center.to_bits());
    put_u32(facts, facts::WINDOW_WIDTH, width.to_bits());
    put_u32(facts, facts::WINDOW_FN, fn_code);
    put_u32(facts, facts::INVERT, invert);
    put_u32(facts, facts::WINDOW_SOURCE, window_source);
    put_u32(facts, facts::WINDOW_INDEX, window_index);
    put_u32(facts, facts::ICC, icc);
    put_u32(facts, facts::ICC_KIND, icc_kind);
    if let Some(slot) = facts.get_mut(facts::CONTENT..facts::CONTENT + 8) {
        slot.copy_from_slice(&content.to_le_bytes());
    }
    if let Some(slot) = facts.get_mut(facts::SERIES..facts::SERIES + 8) {
        slot.copy_from_slice(&series.to_le_bytes());
    }
    put_parse_count(facts, parse_count);
    // F-247. The reserved u32 carries the presentation notice code. The
    // record's length is unchanged and the field is no longer always zero.
    put_u32(facts, facts::RESERVED, presentation);
}

/// One little-endian `u32` field of the facts record, written bytewise.
fn put_u32(facts: &mut [u8; FACTS_BYTES], at: usize, value: u32) {
    if let Some(slot) = facts.get_mut(at..at + 4) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}

/// The frame's presentation mask and its notice code, built once at decode
/// from the kept parse, F-247, PS3.3 C.9.2 and C.7.6.11.
///
/// The decision itself is the one shared builder
/// `frame_presentation_mask` in `ocelli-dicom`, which the local route's
/// `build_mask` also calls, so neither route keeps a copy of it. This
/// wrapper maps that builder's outcome onto the record's closed notice
/// codes. The reader's reasons are F-193's closed vocabulary in
/// `OverlayReason::token` order, and a reason this vocabulary does not
/// name yet lands on the other code instead of breaking the wire.
fn build_frame_mask(
    parsed: &ParsedDicom,
    frame: u32,
    colour_frame: bool,
) -> (Option<PresentationMask>, u32) {
    match frame_presentation_mask(parsed, frame, colour_frame) {
        (mask, FrameMaskOutcome::None) => (mask, PRESENTATION_NONE),
        (mask, FrameMaskOutcome::AbsentValue) => (mask, PRESENTATION_ABSENT_VALUE),
        (None, FrameMaskOutcome::Reader(reason)) => {
            let offset = match reason {
                OverlayReason::Metadata => 0,
                OverlayReason::FrameOutOfRange => 1,
                OverlayReason::FrameOverlayUnsupported => 2,
                OverlayReason::BitsAllocated => 3,
                OverlayReason::Polygon => 4,
                OverlayReason::Shutter => 5,
                // A future reason still refuses by name instead of breaking
                // the wire's closed vocabulary.
                _ => return (None, PRESENTATION_REFUSED_OTHER),
            };
            (None, PRESENTATION_REFUSED_BASE + offset)
        }
        (None, FrameMaskOutcome::Extent) => (None, PRESENTATION_REFUSED_EXTENT),
        // The builder answers a mask only beside the two applied outcomes.
        (Some(_), FrameMaskOutcome::Reader(_) | FrameMaskOutcome::Extent) => {
            unreachable!("the shared builder names no mask on a refusal")
        }
    }
}

/// The facts record's parse count at offset 68. The one writer of that
/// field, called by a decode's record and by the metadata walk's refresh.
fn put_parse_count(facts: &mut [u8; FACTS_BYTES], parse_count: u32) {
    put_u32(facts, facts::PARSE_COUNT, parse_count);
}

/// F-299. One staged identity on the wire: study, series and instance
/// joined by `\`, PS3.5 6.2's value delimiter, which PS3.5 9.1 keeps out
/// of every UID, so the three split back unambiguously.
///
/// Written into one pre-sized buffer rather than through `format!`. This
/// runs once per staged slice, and `format!` into a fresh `String` grows
/// as it writes, so a triple of two 12-byte UIDs and one 15-byte UID reserves
/// 12 bytes and then regrows to 24 and 48, copying the bytes already written
/// twice, on the pinned toolchain. One exact reservation and five
/// pushes write the same bytes with no regrowth and no `format!` temporary.
#[cfg(any(test, target_arch = "wasm32"))]
fn identity_wire(identity: &ExpectedInstanceIdentity) -> String {
    let mut out = String::with_capacity(
        identity.study_uid.len() + identity.series_uid.len() + identity.instance_uid.len() + 2,
    );
    out.push_str(&identity.study_uid);
    out.push('\\');
    out.push_str(&identity.series_uid);
    out.push('\\');
    out.push_str(&identity.instance_uid);
    out
}

const fn next_nonzero(current: u32) -> u32 {
    let next = current.wrapping_add(1);
    if next == 0 { 1 } else { next }
}

// Wasm exports. Native tests and later slices call `StagedDecode` directly.
//
// `alloc`, `bulk_ticket` and `release_bulk` are the render session's export
// names, so they are conditional on the decode-worker build alone: a build
// with both features emits the session's exports and never these, so no
// feature combination emits two exports of one name.
#[cfg(target_arch = "wasm32")]
mod exports {
    use std::cell::RefCell;

    use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

    use super::{RemoteError, StagedDecode};

    thread_local! {
        static STAGED: RefCell<Option<StagedDecode>> = const { RefCell::new(None) };
    }

    fn with<T>(body: impl FnOnce(&mut StagedDecode) -> T) -> Option<T> {
        STAGED.with(|slot| {
            let Ok(mut staged) = slot.try_borrow_mut() else {
                return None;
            };
            Some(body(route(&mut staged)))
        })
    }

    /// The route, created on first use. One out-of-line copy, so the
    /// route's initialiser is not repeated inside every export's `with`,
    /// which keeps the decode module's growth down, F-300.
    #[inline(never)]
    fn route(staged: &mut Option<StagedDecode>) -> &mut StagedDecode {
        staged.get_or_insert_with(StagedDecode::new)
    }

    fn refused(error: RemoteError) -> String {
        error.code().to_owned()
    }

    #[cfg(not(feature = "render-worker"))]
    #[wasm_bindgen(js_name = alloc)]
    pub fn alloc(len: u32) -> u32 {
        with(|staged| staged.alloc(len)).unwrap_or(0)
    }

    #[cfg(not(feature = "render-worker"))]
    #[wasm_bindgen(js_name = bulk_ticket)]
    pub fn bulk_ticket() -> u32 {
        with(|staged| staged.bulk_ticket()).unwrap_or(0)
    }

    #[cfg(not(feature = "render-worker"))]
    #[wasm_bindgen(js_name = release_bulk)]
    pub fn release_bulk(ticket: u32) -> u32 {
        let released = with(|staged| staged.release_bulk(ticket)).unwrap_or(false);
        u32::from(released)
    }

    #[wasm_bindgen(js_name = stage_body)]
    pub fn stage_body(
        ticket: u32,
        len: u32,
        boundary: &str,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, String> {
        with(|staged| staged.stage_body(ticket, len, boundary, study, series, instance))
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    /// F-299. Stage the outstanding body as one WADO-URI Part 10 object.
    /// Three empty strings take the identity from the file.
    #[wasm_bindgen(js_name = stage_part10)]
    pub fn stage_part10(
        ticket: u32,
        len: u32,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, String> {
        with(|staged| staged.stage_part10(ticket, len, study, series, instance))
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    /// F-299. The staged triple, study, series and instance joined by `\`.
    #[wasm_bindgen(js_name = staged_identity)]
    pub fn staged_identity() -> Result<String, String> {
        with(|staged| staged.staged_identity().map(super::identity_wire))
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    #[wasm_bindgen(js_name = stage_kind)]
    pub fn stage_kind() -> Result<u32, String> {
        with(|staged| staged.stage_kind())
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    #[wasm_bindgen]
    pub fn waveform_project_staged(
        study: &str,
        series: &str,
        instance: &str,
        receive: &js_sys::Function,
    ) -> Result<u32, JsValue> {
        with(|route| {
            let Some(super::StagedSource::Waveform(source)) = route.staged.as_mut() else {
                return Err(JsValue::from_str("waveform-none"));
            };
            if !super::matches_staged_identity(&source.expected, study, series, instance) {
                return Err(JsValue::from_str("wrong-uid"));
            }
            let parsed = source
                .parsed
                .take()
                .ok_or_else(|| JsValue::from_str("waveform-none"))?;
            let mut error = None;
            let completed = ocelli_dicom::project_waveform(parsed.object(), |kind, tag, part| {
                let address = super::buffer_address(part);
                let length = u32::try_from(part.len()).unwrap_or(0);
                match receive.call4(
                    &JsValue::UNDEFINED,
                    &kind.into(),
                    &tag.into(),
                    &address.into(),
                    &length.into(),
                ) {
                    Ok(value) => value.as_bool() == Some(true),
                    Err(thrown) => {
                        error = Some(thrown);
                        false
                    }
                }
            });
            if let Some(error) = error {
                return Err(error);
            }
            if !completed {
                return Err(JsValue::from_str("waveform-record"));
            }
            let parse_count = route.parse_count;
            if parse_count != 1 {
                return Err(JsValue::from_str("waveform-record"));
            }
            let big_endian = parsed.transfer_syntax().dispatch_path()
                == ocelli_dicom::DispatchPath::ExplicitVrBigEndian;
            Ok((parse_count << 1) | u32::from(big_endian))
        })
        .ok_or_else(|| JsValue::from_str("waveform-none"))?
    }

    #[wasm_bindgen(js_name = stage_presets_json)]
    pub fn stage_presets_json() -> Result<String, String> {
        with(|staged| staged.stage_presets_json())
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    #[wasm_bindgen(js_name = display_aspect_staged)]
    pub fn display_aspect_staged(frame: u32) -> Result<u32, String> {
        with(|staged| staged.display_aspect_staged(frame))
            .ok_or_else(|| refused(RemoteError::Staged))?
            .map_err(refused)
    }

    #[wasm_bindgen(js_name = display_aspect_ptr)]
    pub fn display_aspect_ptr() -> u32 {
        with(|staged| staged.display_aspect_ptr()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = release_body)]
    pub fn release_body() -> u32 {
        with(|staged| staged.release_body()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = decode_staged)]
    pub fn decode_staged(
        frame: u32,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, String> {
        with(|staged| staged.decode_staged(frame, study, series, instance))
            .ok_or_else(|| refused(RemoteError::WrongUid))?
            .map_err(refused)
    }

    /// F-300. 1 when the rules are stored, 0 when refused with the previous
    /// rules kept. F-303: `pt_enabled` 1 turns on the PET percentile window
    /// with the three `pt_` values as its rule.
    #[wasm_bindgen(js_name = set_window_rules)]
    pub fn set_window_rules(
        default_rule: u32,
        pt_enabled: u32,
        pt_upper: f64,
        pt_sample_target: u32,
        pt_min_count: u32,
    ) -> u32 {
        with(|staged| {
            staged.set_window_rules(
                default_rule,
                pt_enabled,
                pt_upper,
                pt_sample_target,
                pt_min_count,
            )
        })
        .unwrap_or(0)
    }

    /// The render side receives modality samples. Only the decoder
    /// can certify that no stored-space padding exclusion is necessary.
    #[wasm_bindgen(js_name = filter_without_padding)]
    pub fn filter_without_padding() -> bool {
        with(|route| {
            matches!(&route.staged, Some(super::StagedSource::Image(image)) if matches!(image.padding, Ok(None)))
        })
        .unwrap_or(false)
    }

    /// F-300. The staged image's Modality as trimmed text, empty when absent.
    #[wasm_bindgen(js_name = stage_modality)]
    pub fn stage_modality() -> Result<String, String> {
        with(|staged| staged.stage_modality().map(str::to_owned))
            .ok_or_else(|| refused(RemoteError::NotStaged))?
            .map_err(refused)
    }

    /// F-300. The VOI LUT wire's write address, 0 before any decode of a
    /// frame that carries an item.
    #[wasm_bindgen(js_name = voi_lut_ptr)]
    pub fn voi_lut_ptr() -> u32 {
        with(|staged| staged.voi_lut_ptr()).unwrap_or(0)
    }

    /// F-300. The last decode's VOI LUT wire length, 0 without an item.
    #[wasm_bindgen(js_name = voi_lut_len)]
    pub fn voi_lut_len() -> u32 {
        with(|staged| staged.voi_lut_len()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = sample_ptr)]
    pub fn sample_ptr() -> u32 {
        with(|staged| staged.sample_ptr()).unwrap_or(0)
    }

    /// F-325. The u16 wire's write address, 0 before any decode of an
    /// all-exact frame.
    #[wasm_bindgen(js_name = sample_u16_ptr)]
    pub fn sample_u16_ptr() -> u32 {
        with(|staged| staged.sample_u16_ptr()).unwrap_or(0)
    }

    /// F-325. The last decode's u16 wire length in bytes, 0 when a sample
    /// was not an exact unsigned integer, so the decode worker sends the f32
    /// samples instead.
    #[wasm_bindgen(js_name = sample_bytes_u16)]
    pub fn sample_bytes_u16() -> u32 {
        with(|staged| staged.sample_bytes_u16()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = facts_ptr)]
    pub fn facts_ptr() -> u32 {
        with(|staged| staged.facts_ptr()).unwrap_or(0)
    }

    /// F-247. The write address of the mask wire buffer, reserved at the
    /// first masked decode of the staged instance, or 0 before any masked
    /// decode or when nothing is staged. The length is `mask_len`, 0 for an unmasked
    /// frame, so the copy-out runs only when there are bytes to copy.
    #[cfg(not(feature = "render-worker"))]
    #[wasm_bindgen(js_name = mask_ptr)]
    pub fn mask_ptr() -> u32 {
        with(|staged| staged.mask_ptr()).unwrap_or(0)
    }

    /// F-247. The last decode's mask wire length, 0 when the frame has no
    /// mask.
    #[cfg(not(feature = "render-worker"))]
    #[wasm_bindgen(js_name = mask_len)]
    pub fn mask_len() -> u32 {
        with(|staged| staged.mask_len()).unwrap_or(0)
    }

    #[wasm_bindgen]
    pub fn checks_project_staged(
        study: &str,
        series: &str,
        instance: &str,
        receive: &js_sys::Function,
    ) -> Result<(), JsValue> {
        with(|route| {
            let image = match route.staged.as_ref() {
                Some(super::StagedSource::Image(image)) => image,
                Some(super::StagedSource::Waveform(_)) => {
                    return Err(refused(RemoteError::NotImage).into());
                }
                None => return Err(refused(RemoteError::NotStaged).into()),
            };
            if !super::matches_staged_identity(&image.expected, study, series, instance) {
                return Err(refused(RemoteError::WrongUid).into());
            }
            let mut thrown = None;
            ocelli_dicom::project_conformance(&image.parsed, image.pixel, |kind, packet| {
                let pointer = super::buffer_address(packet);
                let Ok(length) = u32::try_from(packet.len()) else {
                    return false;
                };
                match receive.call3(
                    &JsValue::UNDEFINED,
                    &kind.into(),
                    &pointer.into(),
                    &length.into(),
                ) {
                    Ok(value) => value.as_bool() == Some(true),
                    Err(error) => {
                        thrown = Some(error);
                        false
                    }
                }
            })
            .map_err(|_| JsValue::from_str("report-budget"))?;
            if let Some(error) = thrown {
                Err(error)
            } else {
                Ok(())
            }
        })
        .ok_or_else(|| JsValue::from_str("not-staged"))?
    }

    #[wasm_bindgen(js_name = capture_provenance)]
    pub fn capture_provenance(
        study: &str,
        series: &str,
        instance: &str,
        frame: u32,
    ) -> Result<String, String> {
        with(|staged| staged.capture_provenance(study, series, instance, frame))
            .ok_or_else(|| refused(RemoteError::NotStaged))?
            .map_err(refused)
    }

    #[wasm_bindgen(js_name = metadata)]
    pub fn metadata(study: &str, series: &str, instance: &str) -> Result<u32, String> {
        with(|staged| staged.metadata(study, series, instance))
            .ok_or_else(|| refused(RemoteError::NotStaged))?
            .map_err(refused)
    }

    #[wasm_bindgen(js_name = metadata_ptr)]
    pub fn metadata_ptr() -> u32 {
        with(|staged| staged.metadata_ptr()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = release_metadata)]
    pub fn release_metadata() -> u32 {
        with(|staged| staged.release_metadata()).unwrap_or(0)
    }
}

#[cfg(test)]
mod identity_wire_tests {
    use super::*;

    /// F-299. PS3.5 6.2: the backslash is the value delimiter and no UID,
    /// PS3.5 9.1, contains one, so the wire splits into exactly the triple.
    #[test]
    fn the_staged_identity_wire_is_the_triple_joined_by_backslash() {
        let identity = ExpectedInstanceIdentity::try_new("2.25.1", "2.25.22", "2.25.333");
        assert!(identity.is_ok(), "a well-formed triple");
        let Ok(identity) = identity else {
            return;
        };
        let wire = identity_wire(&identity);
        assert_eq!(wire, "2.25.1\\2.25.22\\2.25.333");
        assert_eq!(
            wire.split('\\').collect::<Vec<_>>(),
            ["2.25.1", "2.25.22", "2.25.333"]
        );
    }
}

#[cfg(test)]
mod modality_samples_tests {
    use super::*;

    /// Stage 1's previous body: one value at a time through
    /// [`ModalityTransform::apply`], which the tightened loop must reproduce
    /// byte for byte.
    fn one_value_at_a_time(
        stored: &[Stored],
        transform: &ModalityTransform,
        samples: &mut [u8],
    ) -> Result<(), RemoteError> {
        let mut chunks = samples.chunks_exact_mut(4);
        for value in stored {
            let Some(slot) = chunks.next() else {
                return Err(RemoteError::Decode);
            };
            let modality = transform.apply(*value);
            slot.copy_from_slice(&modality.0.to_le_bytes());
        }
        if !chunks.into_remainder().is_empty() {
            return Err(RemoteError::Decode);
        }
        Ok(())
    }

    /// A rescale, the common CT stage 1, and a Modality LUT Sequence item,
    /// PS3.3 C.11.1: the tightened loop writes the same bytes as the
    /// one-value-at-a-time body over the same values.
    #[test]
    fn the_tightened_modality_write_matches_the_one_value_at_a_time_body() {
        let stored: Vec<Stored> = (0..=2000_i16)
            .map(|index| Stored(f32::from(index - 1024)))
            .collect();
        let rescale = ModalityTransform::new(None, Some(1.25), Some(-1024.0));
        assert!(rescale.is_ok());
        let Ok(rescale) = rescale else { return };
        let lut = LutDescriptor::new(
            2001,
            -1024,
            16,
            (0..=2000_u16).map(|index| f32::from(index) * 2.0).collect(),
        );
        assert!(lut.is_ok());
        let Ok(lut) = lut else { return };
        let sequence = ModalityTransform::new(Some(lut), None, None);
        assert!(sequence.is_ok());
        let Ok(sequence) = sequence else { return };

        for (name, transform) in [("rescale", &rescale), ("sequence", &sequence)] {
            let mut tightened = vec![0_u8; stored.len() * 4];
            let mut reference = vec![0_u8; stored.len() * 4];
            assert_eq!(
                write_modality_samples(&stored, transform, &mut tightened),
                Ok(())
            );
            assert_eq!(
                one_value_at_a_time(&stored, transform, &mut reference),
                Ok(())
            );
            assert_eq!(
                tightened, reference,
                "the {name} stage 1 bytes are unchanged"
            );
        }
    }

    /// The length rule the tightened loop keeps is the previous body's, over
    /// every pair of lengths and not only the exact match. For each stored
    /// count and each destination length the two bodies must agree on the
    /// outcome and on every byte, including the slots a refused call wrote
    /// before it refused.
    #[test]
    fn the_sample_buffer_length_rule_matches_the_one_value_at_a_time_body() {
        let stored: Vec<Stored> = (0..=3_i16).map(|index| Stored(f32::from(index))).collect();
        let transform = ModalityTransform::new(None, Some(1.5), Some(-2.0));
        assert!(transform.is_ok());
        let Ok(transform) = transform else { return };
        for stored_len in 0..=stored.len() {
            let values = stored
                .get(..stored_len)
                .unwrap_or_else(|| unreachable!("the stored count is in range"));
            // 0 to 32 bytes covers a short destination, the exact length, a
            // trailing partial slot and whole slots beyond the samples: one,
            // three, four and eight bytes longer are all in this range.
            for samples_len in 0..=stored.len() * 4 + 16 {
                let mut tightened = vec![0xa5_u8; samples_len];
                let mut reference = vec![0xa5_u8; samples_len];
                let tightened_result = write_modality_samples(values, &transform, &mut tightened);
                let reference_result = one_value_at_a_time(values, &transform, &mut reference);
                assert_eq!(
                    tightened_result, reference_result,
                    "{stored_len} stored samples into {samples_len} bytes"
                );
                assert_eq!(
                    tightened, reference,
                    "{stored_len} stored samples into {samples_len} bytes"
                );
            }
        }
    }

    /// The rescale selection takes the hoisted branch, not the generic
    /// `ModalityTransform::apply` one. A test-only counter records every call
    /// that enters it, so a guard forced false fails here by name while the
    /// equivalence test above would still pass, because both branches write
    /// the same bytes for a rescale.
    #[test]
    fn the_rescale_selection_takes_the_hoisted_branch() {
        let stored = [Stored(1.0), Stored(2.0), Stored(3.0)];
        let transform = ModalityTransform::new(None, Some(2.0), Some(-1.0));
        assert!(transform.is_ok());
        let Ok(transform) = transform else { return };
        assert!(
            transform.rescale().is_some(),
            "a rescale selection is a slope and an intercept"
        );
        let before = RESCALE_WRITES.load(core::sync::atomic::Ordering::Relaxed);
        let mut samples = [0_u8; 12];
        assert_eq!(
            write_modality_samples(&stored, &transform, &mut samples),
            Ok(())
        );
        assert!(
            RESCALE_WRITES.load(core::sync::atomic::Ordering::Relaxed) > before,
            "a rescale selection must enter the hoisted branch"
        );
    }
}

#[cfg(test)]
mod aspect_wire_tests {
    use super::*;
    use ocelli_dicom::{
        DisplayAspectSource, DisplayAspectStatus, MetadataElement, TopLevelFallback,
    };

    #[test]
    fn private32_gold_has_no_facts_tail_or_native_alignment_dependency() {
        let mut top = MetadataSet::new();
        assert!(
            top.insert(Tag(0x0028, 0x0030), MetadataElement::empty(VR::DS))
                .is_ok()
        );
        let mut measures = MetadataSet::new();
        assert!(
            measures
                .insert(Tag(0x0028, 0x0030), MetadataElement::empty(VR::DS))
                .is_ok()
        );
        let mut frame = MetadataSet::new();
        assert!(
            frame
                .insert(
                    Tag(0x0028, 0x9110),
                    MetadataElement::sequence(vec![measures])
                )
                .is_ok()
        );
        assert!(
            top.insert(Tag(0x5200, 0x9230), MetadataElement::sequence(vec![frame]))
                .is_ok()
        );
        let multi =
            MultiframeMetadata::new(&top).unwrap_or_else(|_| unreachable!("one actual frame"));
        let found = multi
            .resolve(
                0,
                Tag(0x0028, 0x9110),
                Tag(0x0028, 0x0030),
                TopLevelFallback::Allowed,
            )
            .unwrap_or_else(|_| unreachable!("structurally valid group"))
            .unwrap_or_else(|| unreachable!("present pixel evidence"));
        let aspect = FrameDisplayAspect {
            row_step: 2.0,
            column_step: 1.0,
            source: DisplayAspectSource::PixelSpacing(FunctionalGroupSource::PerFrame(0)),
            status: DisplayAspectStatus::Usable,
            duplicates: found.duplicate_sources(),
        };
        let mut wire = [255; 32];
        assert_eq!(write_display_aspect(&mut wire, aspect), Ok(()));
        // Literal LE gold supplied by the independently approved wire contract.
        assert_eq!(
            wire,
            [
                0, 0, 0, 0, 0, 0, 0, 64, 0, 0, 0, 0, 0, 0, 240, 63, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 1, 0, 0, 0
            ]
        );
    }
}

/// F-249's remote half, against plan AC9, AC10, AC16 and AC17. Every input is
/// synthetic and built here, and every expected value is computed from the
/// plan's contract rather than read from the route: the local route's JSON
/// of the same Part 10 file is the oracle for AC17, the original Pixel Data
/// length for AC16, and one bounded parse per stage for AC9.
#[cfg(test)]
mod metadata_tests {
    use super::*;
    use ocelli_dicom::{metadata_rows_json_parsed, parse_part10};

    const STUDY: &str = "2.25.249001";
    const SERIES: &str = "2.25.249002";
    const INSTANCE: &str = "2.25.2490003";
    const BOUNDARY: &str = "ocelli-f249-remote";
    const CT: &str = "1.2.840.10008.5.1.4.1.1.2";
    const SOP: &str = "1.2.840.10008.5.1.4.1.1.7";
    const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
    const RLE: &str = "1.2.840.10008.1.2.5";
    /// A planted patient value, AC18's sentinel shape.
    const SENTINEL: &str = "SENTINEL^F249";
    const OUT_OF_ORDER: &str = "elements are out of tag order or repeated";

    fn el(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr.as_bytes());
        let len = |n: usize| u32::try_from(n).unwrap_or_else(|_| unreachable!("tiny fixture"));
        if ["OB", "OW", "SQ"].contains(&vr) {
            out.extend([0, 0]);
            out.extend(len(value.len()).to_le_bytes());
        } else {
            let short = u16::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(short.to_le_bytes());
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

    fn us(element: u16, value: u16) -> Vec<u8> {
        el(0x0028, element, "US", &value.to_le_bytes())
    }

    fn item(value: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(0xfffe_u16.to_le_bytes());
        bytes.extend(0xe000_u16.to_le_bytes());
        let len = u32::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
        bytes.extend(len.to_le_bytes());
        bytes.extend(value);
        bytes
    }

    fn part10_header(sop: &str, syntax: &str, out_of_order: bool) -> Vec<u8> {
        let meta = [
            el(2, 1, "OB", &[0, 1]),
            text(2, 2, "UI", sop),
            text(2, 3, "UI", INSTANCE),
            text(2, 0x10, "UI", syntax),
            text(2, 0x12, "UI", "2.25.249099"),
        ]
        .concat();
        let mut file = vec![0; 128];
        file.extend(b"DICM");
        let meta_len = u32::try_from(meta.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
        file.extend(el(2, 0, "UL", &meta_len.to_le_bytes()));
        file.extend(meta);
        file.extend(text(8, 0x16, "UI", sop));
        file.extend(text(8, 0x18, "UI", INSTANCE));
        file.extend(text(8, 0x60, "CS", "OT"));
        if !out_of_order {
            file.extend(text(0x10, 0x10, "PN", SENTINEL));
        }
        file.extend(text(0x20, 0x0d, "UI", STUDY));
        file.extend(text(0x20, 0x0e, "UI", SERIES));
        file
    }

    /// A 1 by 2, 8-bit MONOCHROME2 Part 10 file. `pixel` is the complete
    /// encoded Pixel Data element. With `out_of_order` the patient name
    /// follows the image pixel module, so the data set is not in ascending
    /// tag order, PS3.5 7.1.
    fn part10(sop: &str, syntax: &str, out_of_order: bool, pixel: &[u8]) -> Vec<u8> {
        let mut file = part10_header(sop, syntax, out_of_order);
        file.extend(us(2, 1));
        file.extend(text(0x28, 4, "CS", "MONOCHROME2"));
        file.extend(us(0x10, 1));
        file.extend(us(0x11, 2));
        file.extend(us(0x100, 8));
        file.extend(us(0x101, 8));
        file.extend(us(0x102, 7));
        file.extend(us(0x103, 0));
        file.extend(text(0x28, 0x1050, "DS", "10"));
        file.extend(text(0x28, 0x1051, "DS", "20"));
        file.extend(text(0x28, 0x1056, "CS", "LINEAR_EXACT"));
        if out_of_order {
            file.extend(text(0x10, 0x10, "PN", SENTINEL));
        }
        file.extend(pixel);
        file
    }

    /// Native OB, the two stored samples 3 and 7, PS3.5 8.1.1.
    fn native_file(out_of_order: bool) -> Vec<u8> {
        part10(
            SOP,
            EXPLICIT_LE,
            out_of_order,
            &el(0x7fe0, 0x10, "OB", &[3, 7]),
        )
    }

    /// RLE Lossless, PS3.5 G.5's single-segment header and G.3's two-byte
    /// repeat run, decoding to the samples 10 and 10. The Basic Offset
    /// Table item is empty and the one fragment is 66 bytes.
    fn encapsulated_file(out_of_order: bool) -> Vec<u8> {
        let mut fragment = Vec::new();
        fragment.extend(1_u32.to_le_bytes());
        fragment.extend(64_u32.to_le_bytes());
        fragment.extend([0; 56]);
        fragment.extend([255, 10]);
        let mut pixel = vec![0xe0, 0x7f, 0x10, 0, b'O', b'B', 0, 0, 255, 255, 255, 255];
        pixel.extend(item(&[]));
        pixel.extend(item(&fragment));
        pixel.extend([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0]);
        part10(SOP, RLE, out_of_order, &pixel)
    }

    fn multipart(file: &[u8]) -> Vec<u8> {
        let mut body = format!(
            "--{BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: https://synthetic.invalid/instances/{INSTANCE}\r\nContent-Length: {}\r\n\r\n",
            file.len()
        )
        .into_bytes();
        body.extend(file);
        body.extend(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
        body
    }

    #[test]
    fn capture_provenance_is_bounded_to_exact_retained_image_and_frame()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut staged = stage(&native_file(false));
        let json = staged
            .capture_provenance(STUDY, SERIES, INSTANCE, 0)
            .map_err(RemoteError::code)?;
        assert!(json.contains(&format!(r#""sourceStudy":"{STUDY}""#)));
        assert!(json.contains(&format!(r#""instance":"{INSTANCE}""#)));
        assert!(json.contains(&format!(r#""patientName":"{SENTINEL}""#)));
        assert!(json.contains(r#""patientBirthDate":"""#));
        assert!(!json.contains("referencedFrame"));
        assert_eq!(
            staged.capture_provenance(STUDY, SERIES, "2.25.100", 0),
            Err(RemoteError::WrongUid)
        );
        assert_eq!(
            staged.capture_provenance(STUDY, SERIES, INSTANCE, 1),
            Err(RemoteError::Frame)
        );
        assert!(staged.release_body() > 0);
        assert_eq!(
            staged.capture_provenance(STUDY, SERIES, INSTANCE, 0),
            Err(RemoteError::NotStaged)
        );
        Ok(())
    }

    fn stage(file: &[u8]) -> StagedDecode {
        stage_frames(file, 1)
    }

    /// Stage a body whose instance reports `frames` frames.
    fn stage_frames(file: &[u8], frames: u32) -> StagedDecode {
        let body = multipart(file);
        let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny body"));
        let mut route = StagedDecode::new();
        let address = route.alloc(len);
        assert_ne!(address, 0);
        let ticket = route.bulk_ticket();
        route
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("admitted slot"))
            .copy_from_slice(&body);
        assert_eq!(
            route
                .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
                .map_err(RemoteError::code),
            Ok(frames)
        );
        route
    }

    const JPEG_BASELINE: &str = "1.2.840.10008.1.2.4.50";

    fn compressed_colour_file(
        syntax: &str,
        photometric: &str,
        rows: u16,
        columns: u16,
        encoded: &[u8],
    ) -> Vec<u8> {
        let mut file = part10_header(SOP, syntax, false);
        file.extend(us(2, 3));
        file.extend(text(0x28, 4, "CS", photometric));
        file.extend(us(6, 0));
        file.extend(us(0x10, rows));
        file.extend(us(0x11, columns));
        file.extend(us(0x100, 8));
        file.extend(us(0x101, 8));
        file.extend(us(0x102, 7));
        file.extend(us(0x103, 0));
        file.extend([0xe0, 0x7f, 0x10, 0, b'O', b'B', 0, 0, 255, 255, 255, 255]);
        file.extend(item(&[]));
        file.extend(item(encoded));
        file.extend([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0]);
        file
    }

    #[test]
    fn encapsulated_ybr_full_422_unpacks_the_decoders_interleaved_rgb() {
        const JPEG: &[u8] =
            include_bytes!("../../ocelli-codec/tests/fixtures/jpeg_baseline_rgb.jpg");
        const SIZE: u32 = 64 * 96 * 3 * 4;

        // PS3.3 C.7.6.3.1.2 describes the subsampled source. The baseline
        // decoder has already returned three interleaved RGB samples per pixel.
        let mut rgb = stage(&compressed_colour_file(JPEG_BASELINE, "RGB", 64, 96, JPEG));
        let mut ybr = stage(&compressed_colour_file(
            JPEG_BASELINE,
            "YBR_FULL_422",
            64,
            96,
            JPEG,
        ));
        assert_eq!(rgb.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(SIZE));
        assert_eq!(ybr.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(SIZE));
        assert_eq!(ybr.samples(), rgb.samples());
        assert_eq!(ybr.parse_count(), 1);
        assert!(ybr.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert!(ybr.metadata_rows().contains("YBR_FULL_422"));
        assert_eq!(ybr.release_body(), 1);
        assert_eq!(ybr.release_body(), 0);
    }

    #[test]
    fn encapsulated_ybr_full_422_resolves_odd_widths_for_baseline_and_recompression() {
        const JPEG_RECOMPRESSION: &str = "1.2.840.10008.1.2.4.111";
        const JPEG: &[u8] =
            include_bytes!("../../ocelli-codec/tests/fixtures/synthetic-odd-ybr-422.jpg");
        const JXL: &[u8] =
            include_bytes!("../../ocelli-codec/tests/fixtures/synthetic-odd-ybr-422.jxl");
        const SIZE: u32 = 3 * 7 * 3 * 4;

        // PS3.3 C.7.6.3.1.2 and PS3.5 Table 8.2.15-1. The original
        // baseline JPEG is genuinely 4:2:2. Both codecs expand every pixel.
        let mut baseline = stage(&compressed_colour_file(
            JPEG_BASELINE,
            "YBR_FULL_422",
            3,
            7,
            JPEG,
        ));
        let mut restored = stage(&compressed_colour_file(
            JPEG_RECOMPRESSION,
            "YBR_FULL_422",
            3,
            7,
            JXL,
        ));
        assert_eq!(baseline.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(SIZE));
        assert_eq!(restored.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(SIZE));
        assert_eq!(restored.samples(), baseline.samples());
        assert_eq!(restored.parse_count(), 1);
        assert!(restored.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert!(restored.metadata_rows().contains("YBR_FULL_422"));
        assert_eq!(restored.release_body(), 1);
    }

    #[test]
    fn checks_part10_consumes_only_its_own_reservation_and_reuses_the_route() {
        let mut route = StagedDecode::new();
        // Malformed Part 10 bytes refuse without entering WADO or frame decode.
        let address = route.alloc(4);
        assert_ne!(address, 0);
        let ticket = route.bulk_ticket();
        assert_eq!(
            route.checks_part10(ticket.saturating_add(1), 4),
            Err(RemoteError::Staged.into())
        );
        assert_eq!(
            route.checks_part10(ticket, 3),
            Err(RemoteError::Staged.into())
        );
        assert_eq!(route.bulk_ticket(), ticket);
        assert_eq!(
            route.checks_part10(ticket, 4),
            Err(RemoteError::NotPart10.into())
        );
        assert_eq!(route.bulk_ticket(), 0);
        assert_eq!(route.checks_ptr(), 0);

        let file = native_file(false);
        let len = u32::try_from(file.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
        let address = route.alloc(len);
        assert_ne!(address, 0);
        let ticket = route.bulk_ticket();
        route
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("admitted slot"))
            .copy_from_slice(&file);
        let report_len = route
            .checks_part10(ticket, len)
            .unwrap_or_else(|_| unreachable!("valid report"));
        assert_eq!(route.bulk_ticket(), 0);
        assert_ne!(route.checks_ptr(), 0);
        assert!(route.staged.is_none());
        let report = route
            .check_report
            .as_ref()
            .unwrap_or_else(|| unreachable!("accepted report"));
        let parsed = parse_part10(&file).unwrap_or_else(|_| unreachable!("valid fixture"));
        assert_eq!(report_len, u32::try_from(report.len()).unwrap_or(0));
        assert_eq!(report, &ocelli_dicom::check_conformance(&parsed).to_json());
        assert_eq!(route.release_checks(), 1);
        assert_eq!(route.release_checks(), 0);
        assert_eq!(route.checks_ptr(), 0);
    }

    #[test]
    fn checks_staged_preserves_the_file_report_and_independent_metadata() {
        // An acquired CT frame with native OB pixels. PS3.3 C.7.6.3's
        // Pixel Data is still present after staging retains only its record.
        let file = part10(CT, EXPLICIT_LE, false, &el(0x7fe0, 0x10, "OB", &[3, 7]));
        let parsed = parse_part10(&file).unwrap_or_else(|_| unreachable!("valid fixture"));
        let expected = ocelli_dicom::check_conformance(&parsed).to_json();
        let mut route = stage(&file);
        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        let meta_address = route.metadata_ptr();
        let rows = route.metadata_rows().to_owned();
        let original_facts = kept(&route).facts.clone();
        for (study, series, instance) in [
            ("2.25.9", SERIES, INSTANCE),
            (STUDY, "2.25.9", INSTANCE),
            (STUDY, SERIES, "2.25.9"),
        ] {
            assert_eq!(
                route.checks_staged(study, series, instance),
                Err(RemoteError::WrongUid.into())
            );
            assert_eq!(route.checks_ptr(), 0);
        }
        for _ in 0..2 {
            assert!(route.checks_staged(STUDY, SERIES, INSTANCE).is_ok());
            assert_ne!(route.checks_ptr(), 0);
            assert_eq!(route.check_report.as_deref(), Some(expected.as_str()));
            assert_eq!(route.metadata_ptr(), meta_address);
            assert_eq!(route.metadata_rows(), rows);
            assert_eq!(kept(&route).facts, original_facts);
            assert_eq!(route.parse_count, 1);
            assert_eq!(route.release_checks(), 1);
        }
        assert_eq!(route.release_body(), 1);
        assert_eq!(
            route.checks_staged(STUDY, SERIES, INSTANCE),
            Err(RemoteError::NotStaged.into())
        );
        assert_eq!(route.checks_ptr(), 0);
    }

    fn kept(route: &StagedDecode) -> &Staged {
        route
            .staged
            .as_ref()
            .and_then(StagedSource::image)
            .unwrap_or_else(|| unreachable!("an image is staged"))
    }

    fn local_json(file: &[u8]) -> String {
        let parsed = parse_part10(file).unwrap_or_else(|_| unreachable!("valid fixture"));
        metadata_rows_json_parsed(&parsed)
    }

    fn parse_count_field(route: &StagedDecode) -> u32 {
        let field: [u8; 4] = route
            .facts()
            .get(68..72)
            .unwrap_or_else(|| unreachable!("fixed record"))
            .try_into()
            .unwrap_or_else(|_| unreachable!("fixed field"));
        u32::from_le_bytes(field)
    }

    /// AC17. For one instance, the local route's row JSON of the full parse
    /// and the decode route's row JSON of the kept object are byte
    /// identical, native and encapsulated, ascending and out of order, and
    /// the out-of-order notice is in both strings exactly when the stream
    /// is out of order. The Pixel Data row reads the original byte count:
    /// 2 for the native value, 66 for the fragment sum without the empty
    /// Basic Offset Table, PS3.5 A.4.
    #[test]
    fn local_and_decode_route_rows_are_byte_identical_with_the_flag_carried() {
        for (file, bytes) in [
            (native_file(false), 2),
            (native_file(true), 2),
            (encapsulated_file(false), 66),
            (encapsulated_file(true), 66),
        ] {
            let local = local_json(&file);
            let mut route = stage(&file);
            let len = route
                .metadata(STUDY, SERIES, INSTANCE)
                .unwrap_or_else(|_| unreachable!("staged instance"));
            let decode = route.metadata_rows();
            assert_eq!(decode, local);
            assert_eq!(usize::try_from(len).ok(), Some(decode.len()));
            let flagged = parse_part10(&file)
                .unwrap_or_else(|_| unreachable!("valid fixture"))
                .tags_out_of_order();
            assert_eq!(decode.contains(OUT_OF_ORDER), flagged);
            let pixel_row = format!(
                "{{\"tag\":\"(7FE0,0010)\",\"vr\":\"OB\",\"name\":\"PixelData\",\"value\":\"{bytes} bytes\",\"vm\":1,"
            );
            assert!(decode.contains(&pixel_row), "{pixel_row}");
        }
        assert!(local_json(&native_file(true)).contains(OUT_OF_ORDER));
        assert!(!local_json(&native_file(false)).contains(OUT_OF_ORDER));
    }

    /// The row buffer is one allocation of exactly its own length, the
    /// counting pass of the plan's bound.
    #[test]
    fn the_row_buffer_is_one_exact_allocation() {
        let mut route = stage(&native_file(false));
        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        let rows = route
            .metadata_rows
            .as_ref()
            .unwrap_or_else(|| unreachable!("held rows"));
        assert_eq!(rows.capacity(), rows.len());
    }

    /// AC16. The kept object keeps the Pixel Data header, its tag and VR,
    /// with an empty value, and the record is the length before removal.
    /// The decode still reads the frame: native 3 and 7, RLE 10 and 10, as
    /// little-endian f32 modality samples.
    #[test]
    fn the_kept_object_keeps_the_pixel_header_with_an_empty_value() {
        for (file, recorded, samples) in [
            (
                native_file(false),
                RecordedPixel::Value { bytes: 2 },
                [3.0_f32.to_le_bytes(), 7.0_f32.to_le_bytes()],
            ),
            (
                encapsulated_file(false),
                RecordedPixel::Value { bytes: 66 },
                [10.0_f32.to_le_bytes(), 10.0_f32.to_le_bytes()],
            ),
        ] {
            let mut route = stage(&file);
            let staged = kept(&route);
            assert_eq!(staged.pixel, recorded);
            let element = staged
                .parsed
                .object()
                .get(PIXEL_DATA)
                .unwrap_or_else(|| unreachable!("the header is kept"));
            assert_eq!(element.vr(), VR::OB);
            assert!(element.value().fragments().is_none());
            assert_eq!(element.value().to_bytes().map(|b| b.len()).ok(), Some(0));
            assert_eq!(
                route
                    .decode_staged(0, STUDY, SERIES, INSTANCE)
                    .map_err(RemoteError::code),
                Ok(8)
            );
            assert_eq!(route.samples(), samples.concat());
        }
    }

    /// AC10. Before any stage the request is refused `not-staged`, a triple
    /// that is not the staged one is refused `wrong-uid` before the walk,
    /// and neither leaves a row buffer, while the route stays usable for a
    /// following valid request. A refusal after a held buffer drops it.
    #[test]
    fn refusals_name_their_code_and_leave_no_row_buffer() {
        let mut route = StagedDecode::new();
        assert_eq!(
            route.metadata(STUDY, SERIES, INSTANCE),
            Err(RemoteError::NotStaged)
        );
        assert_eq!(RemoteError::NotStaged.code(), "not-staged");
        assert_eq!(route.metadata_ptr(), 0);
        assert!(route.metadata_rows.is_none());

        let mut route = stage(&native_file(false));
        for (study, series, instance) in [
            ("2.25.9", SERIES, INSTANCE),
            (STUDY, "2.25.9", INSTANCE),
            (STUDY, SERIES, "2.25.9"),
        ] {
            assert_eq!(
                route.metadata(study, series, instance),
                Err(RemoteError::WrongUid)
            );
            assert_eq!(route.metadata_ptr(), 0);
            assert!(route.metadata_rows.is_none());
        }
        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert_ne!(route.metadata_ptr(), 0);
        assert_eq!(
            route.metadata(STUDY, SERIES, "2.25.9"),
            Err(RemoteError::WrongUid)
        );
        assert_eq!(route.metadata_ptr(), 0);
        assert!(route.metadata_rows.is_none());
        assert_eq!(route.release_body(), 1);
        assert_eq!(
            route.metadata(STUDY, SERIES, INSTANCE),
            Err(RemoteError::NotStaged)
        );
    }

    /// The buffer is freed by `release_metadata` after the copy out, once,
    /// and a release of the body frees it too.
    #[test]
    fn release_metadata_frees_the_row_buffer_once() {
        let mut route = stage(&native_file(false));
        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert_ne!(route.metadata_ptr(), 0);
        assert_eq!(route.release_metadata(), 1);
        assert_eq!(route.metadata_ptr(), 0);
        assert!(route.metadata_rows.is_none());
        assert_eq!(route.metadata_rows(), "");
        assert_eq!(route.release_metadata(), 0);

        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert_eq!(route.release_body(), 1);
        assert!(route.metadata_rows.is_none());
        assert_eq!(route.metadata_ptr(), 0);
    }

    /// AC9. A request answered after `stage_body` alone, with no decode,
    /// reads one parse from the live counter, and so does every later
    /// request: the walk runs no parse. The facts record's parse count at
    /// offset 68 is refreshed after the walk, so it reads 1 before any
    /// decode wrote the record, and stays 1 after a decode and another walk.
    #[test]
    fn the_walk_runs_no_parse_and_refreshes_the_live_count() {
        let mut route = stage(&native_file(false));
        assert_eq!(route.parse_count, 1);
        assert_eq!(parse_count_field(&route), 0, "no decode has written it");
        for _ in 0..2 {
            assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
            assert_eq!(route.parse_count, 1);
            assert_eq!(parse_count_field(&route), 1);
        }
        assert!(route.decode_staged(0, STUDY, SERIES, INSTANCE).is_ok());
        assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
        assert_eq!(parse_count_field(&route), 1);
        assert_eq!(route.parse_count(), 1);
    }

    /// AC9's source half: the metadata export calls no parse helper.
    #[test]
    fn the_metadata_export_names_no_parse_helper() {
        let source = include_str!("remote.rs");
        let start = source
            .find("pub fn metadata(&mut self")
            .unwrap_or_else(|| unreachable!("the export exists"));
        let end = source
            .get(start..)
            .and_then(|rest| rest.find("pub const fn metadata_ptr"))
            .unwrap_or_else(|| unreachable!("the pointer export follows"));
        let body = source
            .get(start..start + end)
            .unwrap_or_else(|| unreachable!("in range"));
        for forbidden in [
            "parse_bounded",
            "consume_borrowed",
            "parse_part10",
            "stage_body",
        ] {
            assert!(!body.contains(forbidden), "{forbidden}");
        }
    }

    /// A 2 by 2, 16-bit unsigned MONOCHROME2 Part 10 file whose stored
    /// samples are `pixels`, with `intercept` as its Rescale Intercept and
    /// slope 1, so stage 1 writes `pixel + intercept` exactly.
    fn part10_u16(intercept: &str, pixels: &[u16]) -> Vec<u8> {
        part10_u16_rescale(intercept, "1", pixels)
    }

    /// A multi-frame 2 by 2 file: `frames` frames of `pixels` in order.
    fn part10_u16_frames(intercept: &str, frames: u16, pixels: &[u16]) -> Vec<u8> {
        let mut file = part10_header(SOP, EXPLICIT_LE, false);
        file.extend(us(2, 1));
        file.extend(text(0x28, 4, "CS", "MONOCHROME2"));
        file.extend(text(0x28, 8, "IS", &frames.to_string()));
        file.extend(us(0x10, 2));
        file.extend(us(0x11, 2));
        file.extend(us(0x100, 16));
        file.extend(us(0x101, 16));
        file.extend(us(0x102, 15));
        file.extend(us(0x103, 0));
        file.extend(text(0x28, 0x1050, "DS", "10"));
        file.extend(text(0x28, 0x1051, "DS", "20"));
        file.extend(text(0x28, 0x1052, "DS", intercept));
        file.extend(text(0x28, 0x1053, "DS", "1"));
        let mut raw = Vec::new();
        for pixel in pixels {
            raw.extend_from_slice(&pixel.to_le_bytes());
        }
        file.extend(el(0x7fe0, 0x10, "OW", &raw));
        file
    }

    /// The same file with a named Rescale Slope, so a fixture can write a
    /// negative zero from slope `-1` and intercept `-0`.
    fn part10_u16_rescale(intercept: &str, slope: &str, pixels: &[u16]) -> Vec<u8> {
        let mut file = part10_header(SOP, EXPLICIT_LE, false);
        file.extend(us(2, 1));
        file.extend(text(0x28, 4, "CS", "MONOCHROME2"));
        file.extend(us(0x10, 2));
        file.extend(us(0x11, 2));
        file.extend(us(0x100, 16));
        file.extend(us(0x101, 16));
        file.extend(us(0x102, 15));
        file.extend(us(0x103, 0));
        file.extend(text(0x28, 0x1050, "DS", "10"));
        file.extend(text(0x28, 0x1051, "DS", "20"));
        // PS3.3 C.11.1.1: Rescale Intercept is (0028,1052) and Rescale Slope
        // is (0028,1053).
        file.extend(text(0x28, 0x1052, "DS", intercept));
        file.extend(text(0x28, 0x1053, "DS", slope));
        let mut raw = Vec::new();
        for pixel in pixels {
            raw.extend_from_slice(&pixel.to_le_bytes());
        }
        file.extend(el(0x7fe0, 0x10, "OW", &raw));
        file
    }

    /// F-325. The u16 wire the decode route reports, and its four refusals.
    ///
    /// The admission rule is `compact_word`'s, the one `new_compact` applies,
    /// so this module proves the decode route applies that same rule to the
    /// samples it just wrote: a frame with one sample above the range, one
    /// negative, or one fraction reports no u16 wire, and the f32 wire is
    /// the only one it can send. Negative zero does arise from integer Pixel
    /// Data: Rescale Slope `-1` with Rescale Intercept `-0` writes
    /// `0.0 * -1.0 + (-0.0)`, which is `-0.0`, for every stored zero, under
    /// PS3.3 C.11.1.1 and IEEE 754. The refusal is proved here by
    /// `decode_reports_no_u16_wire_for_a_negative_zero_sample` and at the
    /// rule itself in `ocelli-cache`'s
    /// `compact_word_admits_exactly_the_u16_range`.
    #[test]
    fn decode_reports_the_u16_wire_only_for_exact_samples() {
        // Every value in the range, and the words are the samples.
        let mut exact = stage(&part10_u16("0", &[0, 1, 65_535, 7]));
        assert_eq!(exact.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(exact.sample_bytes_u16(), 8);
        assert_ne!(exact.sample_u16_ptr(), 0);
        let words = exact.u16_wire().to_vec();
        assert_eq!(words, vec![0_u8, 0, 1, 0, 255, 255, 7, 0]);
        let samples = exact.samples().to_vec();
        for (slot, word) in samples.chunks_exact(4).zip(words.chunks_exact(2)) {
            let value = f32::from_le_bytes(
                slot.try_into()
                    .unwrap_or_else(|_| unreachable!("four-byte slot")),
            );
            let compact = u16::from_le_bytes(
                word.try_into()
                    .unwrap_or_else(|_| unreachable!("two-byte word")),
            );
            // Both sides are exact integers, so the bit patterns are the
            // comparison that clippy's float rule asks for.
            assert_eq!(value.to_bits(), f32::from(compact).to_bits());
        }
        // A second decode of the same frame reuses the reserved buffer and
        // reports the same wire, the one-pass branch.
        assert_eq!(exact.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(exact.sample_bytes_u16(), 8);
        assert_eq!(exact.u16_wire(), words.as_slice());
        assert_eq!(exact.release_body(), 1);

        // Two frames of one body: frame 0 is exact, 20 - 10 = 10, and
        // reserves the buffer. Frame 1 has one negative sample, 3 - 10 = -7,
        // and reports no u16 wire, so frame 0's words left in the reserved
        // buffer never travel as frame 1's.
        let mut frames = stage_frames(
            &part10_u16_frames("-10", 2, &[20, 20, 20, 20, 20, 20, 20, 3]),
            2,
        );
        assert_eq!(frames.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(frames.sample_bytes_u16(), 8);
        assert_ne!(frames.sample_u16_ptr(), 0);
        assert_eq!(frames.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(16));
        assert_ne!(frames.sample_u16_ptr(), 0, "the buffer stays reserved");
        assert_eq!(frames.sample_bytes_u16(), 0);
        assert_eq!(frames.release_body(), 1);

        // Two exact frames of one body: frame 0 reserves the half-frame
        // buffer and frame 1 writes into the same one, the one-pass branch,
        // so a multi-frame cine allocates once per body and not per frame.
        let mut both = stage_frames(&part10_u16_frames("0", 2, &[1, 2, 3, 4, 5, 6, 7, 8]), 2);
        assert_eq!(both.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        let reserved = both.sample_u16_ptr();
        assert_ne!(reserved, 0);
        assert_eq!(both.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(
            both.sample_u16_ptr(),
            reserved,
            "frame 1 reuses frame 0's buffer"
        );
        assert_eq!(both.sample_bytes_u16(), 8);
        assert_eq!(both.u16_wire(), [5, 0, 6, 0, 7, 0, 8, 0].as_slice());
        assert_eq!(both.release_body(), 1);

        // One sample above the range: 3 + 65_533 = 65_536.
        let mut above = stage(&part10_u16("65533", &[0, 0, 0, 3]));
        assert_eq!(above.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(above.sample_bytes_u16(), 0);
        // An instance that has seen no exact frame reserves no buffer.
        assert_eq!(above.sample_u16_ptr(), 0);
        assert!(above.u16_wire().is_empty());
        assert_eq!(above.release_body(), 1);

        // One negative sample: 3 - 10 = -7.
        let mut negative = stage(&part10_u16("-10", &[20, 20, 20, 3]));
        assert_eq!(negative.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(negative.sample_bytes_u16(), 0);
        // An instance that has seen no exact frame reserves no buffer.
        assert_eq!(negative.sample_u16_ptr(), 0);
        assert!(negative.u16_wire().is_empty());
        assert_eq!(negative.release_body(), 1);

        // One fraction: 3 + 0.5 = 3.5.
        let mut fraction = stage(&part10_u16("0.5", &[0, 0, 0, 3]));
        assert_eq!(fraction.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(fraction.sample_bytes_u16(), 0);
        // An instance that has seen no exact frame reserves no buffer.
        assert_eq!(fraction.sample_u16_ptr(), 0);
        assert!(fraction.u16_wire().is_empty());
        assert_eq!(fraction.release_body(), 1);
    }

    /// F-325. Negative zero is reachable from integer Pixel Data, so the
    /// decode route's refusal of it is a live branch, not a rule proved only
    /// in `ocelli-cache`. Rescale Slope `-1` with Rescale Intercept `-0`
    /// writes `0.0 * -1.0 + (-0.0)`, which is `-0.0`, for every stored zero,
    /// PS3.3 C.11.1.1 and IEEE 754. The first sample's bits are the
    /// negative-zero pattern and no u16 wire is reported, because a word
    /// cannot stand for a bit pattern it does not carry.
    #[test]
    fn decode_reports_no_u16_wire_for_a_negative_zero_sample() {
        let mut route = stage(&part10_u16_rescale("-0", "-1", &[0, 0, 0, 0]));
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        let first = route
            .samples()
            .get(..4)
            .unwrap_or_else(|| unreachable!("a four-byte first sample"));
        let bits = u32::from_le_bytes(
            first
                .try_into()
                .unwrap_or_else(|_| unreachable!("four-byte slot")),
        );
        assert_eq!(bits, 0x8000_0000);
        assert_eq!(route.sample_bytes_u16(), 0);
        assert!(route.u16_wire().is_empty());
        assert_eq!(route.release_body(), 1);
    }

    /// F-325. A decode that refuses before its samples are written must not
    /// leave the previous frame's u16 wire length answering for the refused
    /// one. The length is read after a successful decode, then both named
    /// refusals run and the length reads zero again.
    #[test]
    fn a_refused_decode_leaves_no_wire_length_answering() {
        let mut route = stage(&part10_u16("0", &[0, 1, 65_535, 7]));
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
        assert_eq!(route.sample_bytes_u16(), 8);

        // A frame index past the kept frames is refused by name.
        assert_eq!(
            route.decode_staged(9, STUDY, SERIES, INSTANCE),
            Err(RemoteError::Frame)
        );
        assert_eq!(route.sample_bytes_u16(), 0);

        // A wrong identity is refused by name and the instance stays staged.
        assert_eq!(
            route.decode_staged(0, STUDY, SERIES, "2.25.2490099"),
            Err(RemoteError::WrongUid)
        );
        assert_eq!(route.sample_bytes_u16(), 0);
    }

    /// F-325. The one-pass writer refuses a frame whose first samples pass
    /// and whose last one does not, so a reserved buffer is never reported
    /// as a whole wire.
    #[test]
    fn the_u16_wire_writer_refuses_a_partial_frame() {
        let mut samples = Vec::new();
        for value in [1.0_f32, 2.0, 3.0, 65_536.0] {
            samples.extend_from_slice(&value.to_le_bytes());
        }
        let mut wire = [0_u8; 8];
        assert_eq!(write_u16_wire(&samples, &mut wire), None);
        assert!(!samples_all_exact(&samples));
        let mut good = Vec::new();
        for value in [1.0_f32, 2.0, 3.0, 4.0] {
            good.extend_from_slice(&value.to_le_bytes());
        }
        assert!(samples_all_exact(&good));
        assert_eq!(write_u16_wire(&good, &mut wire), Some(8));
        assert_eq!(wire, [1, 0, 2, 0, 3, 0, 4, 0]);
        // A wire of the wrong length is refused rather than truncated.
        let mut short = [0_u8; 6];
        assert_eq!(write_u16_wire(&good, &mut short), None);
        // The writer is the only admission check on a later decode into the
        // reserved buffer, so it refuses negative zero itself: word 0 would
        // answer +0.0 for a stored -0.0.
        let mut signed_zero = Vec::new();
        for value in [1.0_f32, -0.0, 3.0, 4.0] {
            signed_zero.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(write_u16_wire(&signed_zero, &mut wire), None);
    }

    /// F-325's decode-side timing, ignored by default.
    ///
    /// Run in release with `cargo test --release -p ocelli-wasm
    /// --no-default-features --features decode-worker --lib -- --ignored
    /// --nocapture u16_admission_timing`. Both arms turn the same eligible
    /// 512 by 512 f32 wire into the form the render worker accepts: the f32
    /// arm expands the bytes and runs `new_compact`'s eligibility pass, the
    /// u16 arm runs the decode route's one-pass writer into a pre-sized
    /// buffer. The medians are one frame's decode-side conversion.
    #[test]
    #[ignore = "timing measurement, run explicitly in release"]
    fn u16_admission_timing() {
        use std::hint::black_box;
        use std::time::Instant;

        use ocelli_cache::CommittedFrame;
        use ocelli_core::Stored;

        const SIDE: usize = 512;
        const ROUNDS: usize = 200;
        let values: Vec<u16> = (0..SIDE * SIDE)
            .map(|index| u16::try_from(index % 65_536).unwrap_or(0))
            .collect();
        let mut samples = Vec::with_capacity(values.len() * 4);
        for value in &values {
            samples.extend_from_slice(&f32::from(*value).to_le_bytes());
        }
        let mut wire = vec![0_u8; samples.len() / 2];
        let mut f32_ns = Vec::with_capacity(ROUNDS);
        let mut u16_ns = Vec::with_capacity(ROUNDS);
        for _ in 0..ROUNDS {
            let start = Instant::now();
            let stored: Vec<Stored> = samples
                .chunks_exact(4)
                .map(|slot| {
                    let mut word = [0_u8; 4];
                    word.copy_from_slice(slot);
                    Stored(f32::from_le_bytes(word))
                })
                .collect();
            let frame = CommittedFrame::new_compact(
                u32::try_from(SIDE).unwrap_or(0),
                u32::try_from(SIDE).unwrap_or(0),
                stored,
            );
            black_box(&frame);
            f32_ns.push(start.elapsed().as_nanos());
            let start = Instant::now();
            black_box(write_u16_wire(samples.as_slice(), wire.as_mut_slice()));
            u16_ns.push(start.elapsed().as_nanos());
        }
        f32_ns.sort_unstable();
        u16_ns.sort_unstable();
        let median = |ns: &[u128]| ns.get(ROUNDS / 2).copied().unwrap_or(0);
        println!(
            "512x512 decode-side conversion: f32 wire to entry {} ns, u16 wire {} ns",
            median(&f32_ns),
            median(&u16_ns)
        );
        assert_eq!(
            write_u16_wire(samples.as_slice(), wire.as_mut_slice()),
            Some(wire.len())
        );
    }

    /// AC24's positive control. The route's one counted parse helper is
    /// `parse_bounded`, whose counter is incremented at entry and assigned
    /// nowhere else. Driving it twice over one body reads 2, so a counter
    /// that never accumulated, one assigned a fresh 1 at entry, would read
    /// 1 here and be red. This test calls `parse_bounded` directly, so it
    /// pins that helper's own counter and nothing about which helpers
    /// elsewhere call it: the read-1 assertions elsewhere in this file and
    /// in the fixture file are the ones a second counted helper beside it
    /// would have to satisfy, and the walk test above is what refuses a
    /// re-parse on a later request.
    #[test]
    fn the_parse_helper_driven_twice_reads_two() {
        let body = multipart(&native_file(false));
        let kind = SourceResponseKind::WadoRsInstances {
            boundary: BOUNDARY.to_owned(),
        };
        let mut count = 0_u32;
        assert!(parse_bounded(&body, &kind, &mut count).is_ok());
        assert_eq!(count, 1, "one stage, one bounded parse");
        assert!(parse_bounded(&body, &kind, &mut count).is_ok());
        assert_eq!(count, 2, "two driven parses, the count of 2");
    }
}
