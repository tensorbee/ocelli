//! The borrowed CPU point-evaluation kernel and the owned-input query
//! entry, F-241 checkpoints C2b and C3.
//!
//! The point kernel is unchanged from C2a: a point's readValue is the
//! WHOLE RGB triple of the selected pixel, raw f32, and a nonfinite value
//! in ANY of the three refuses the point (22). NaN at a DIFFERENT pixel
//! never poisons it. The engine is three-channel, so a committed
//! MONOCHROME2 video's one-sample Y plane is refused by name before any
//! sample is read, slice D. C2b added the operation-local scratch owner
//! with
//! fallible, charged reservations, the region evaluator over the existing
//! geom providers, and one owned-input -> scalar binary-readback CPU
//! entry. C3 promotes this file beside the parser into the video worker's
//! shipping build: [`evaluate_query`] is the entry the video source's
//! Session adapter and the wasm export call. There is still no Session
//! adapter, no ticket handling and no export HERE: the caller owns the
//! ticket and the borrowed context, and this file owns the arithmetic and
//! the readback wire.
//!
//! Refusal precedence inside one record, first match wins: released
//! (17), absent or mismatching active epoch (16), absent or different
//! committed frame index (21), then the record's own frame-shape
//! outcome: a sample length of exactly one per pixel is a MONOCHROME2
//! video's committed Y plane, and the value and region queries are
//! unavailable for a MONOCHROME2 video (21, slice D, mpeg2-worker
//! build), a sample length that is not exactly the checked width times
//! height times three (21), and then the record's own numeric outcome:
//! a point outside the grid or a nonfinite selected sample (22), an
//! empty or invalid or self-crossing region (22), or a work or capacity
//! limit (23). Allocation refused is a global 24.
//!
//! Every numeric code here is [`VideoRefusal`]'s own stable code, read
//! through its const `code`, so this module introduces no competing
//! namespace and a catalogue change cannot drift from the wire.

use super::{KIND_POINT, QueryPoint, QueryRecord, parse_query_packet};
use crate::video::VideoRefusal;
use ocelli_core::{Index, Pt, Stored};
use ocelli_geom::{
    IndexBounds, RegionShape, RoiStats, ellipse, polygon_area, polygon_crosses_itself_with_scratch,
    rectangle, region_bounds, region_contains, roi_statistics,
};

/// Three interleaved samples per pixel, red, green, blue, row-major.
const SAMPLES_PER_PIXEL: usize = 3;

/// The typed refusal codes this entry writes, each one [`VideoRefusal`]'s
/// own stable number read through its const `code`, so the wire and the
/// catalogue cannot drift and no competing namespace exists. Codes 1..20
/// beyond these belong to the existing catalogue and are never produced
/// here.
const CODE_STALE_SOURCE: u32 = VideoRefusal::Superseded.code();
const CODE_RELEASED: u32 = VideoRefusal::Released.code();
const CODE_UNAVAILABLE: u32 = VideoRefusal::QueryUnavailable.code();
const CODE_INVALID_QUERY: u32 = VideoRefusal::InvalidQuery.code();
const CODE_QUERY_LIMIT: u32 = VideoRefusal::QueryLimit.code();
const CODE_ALLOCATION: u32 = VideoRefusal::QueryAllocation.code();

/// The readback prefix: version, global code, record count.
const READBACK_VERSION: u32 = 1;
const READBACK_PREFIX_BYTES: usize = 12;
/// Common row: the echoed 8-byte kind/viewport/payload header plus
/// requestId u64, ok u32, code u32, epoch u32, frame u32, revision u64.
const ROW_COMMON_BYTES: usize = 40;
/// A successful point row adds column u32, row u32 and three f32.
const POINT_ROW_BYTES: usize = ROW_COMMON_BYTES + 20;
/// A successful region row adds count u32, paddingExcluded u32 = 0,
/// areaPx2 f64 and mean/sd/min/max f64 for red, green, blue.
const REGION_ROW_BYTES: usize = ROW_COMMON_BYTES + 112;
/// Prefix + one point row + one region row, the normal maximum.
const READBACK_MAX_BYTES: usize = READBACK_PREFIX_BYTES + POINT_ROW_BYTES + REGION_ROW_BYTES;
/// A successful point row's payloadLength on the wire, which EXCLUDES
/// the 8-byte header: the 32-byte common payload plus the 20 outcome
/// bytes of column, row and three f32 samples, 52. With the header the
/// total row is 60, POINT_ROW_BYTES.
const POINT_ROW_PAYLOAD: u32 = 52;
/// A successful region row's payloadLength on the wire, which EXCLUDES
/// the 8-byte header: the 32-byte common payload plus the 112 outcome
/// bytes of count, paddingExcluded, areaPx2 and twelve f64 channel
/// statistics, 144. With the header the total row is 152,
/// REGION_ROW_BYTES.
const REGION_ROW_PAYLOAD: u32 = 144;
/// A refusal row's payloadLength on the wire, which EXCLUDES the
/// 8-byte header: the 32-byte common payload of requestId, ok, code,
/// epoch, frame and revision, with no outcome bytes. With the header
/// the total row is 40, ROW_COMMON_BYTES.
const REFUSAL_ROW_PAYLOAD: u32 = 32;

/// The query sub-limit of the existing 64MiB MAX_BULK_BYTES allowance.
/// It is a per-call payload bound, not a new cache, budget or high-water
/// claim. The external, non-native payload reserve covers the worker's
/// received wire buffer, up to two JS readback copies and the normalized
/// JS coordinate payload. The remainder is what actual native Vec
/// capacities may charge together.
const QUERY_SUBLIMIT_BYTES: usize = 1_048_576;
const EXTERNAL_PAYLOAD_RESERVE: usize = 128_544;
const NATIVE_ADMISSION_BYTES: usize = QUERY_SUBLIMIT_BYTES - EXTERNAL_PAYLOAD_RESERVE;

/// The largest converted image this entry admits, the existing 64MiB RGB
/// bound divided by three f32 samples per pixel. The membership bitset at
/// that maximum is 699,051 bytes.
const MAX_CONVERTED_PIXELS: usize = 5_592_405;
/// Work limit on the clipped bounding-box candidates of one region.
const MAX_BOUND_CANDIDATES: u64 = 4096 * 4096;
/// Work limit on polygon bounding-box candidates times vertices.
const MAX_POLYGON_WORK: u64 = 1 << 28;

/// The concrete immutable borrowed CPU query context. It borrows the
/// visible image's flat interleaved sample buffer and carries only the
/// release state: no resource owner, no ROI state, no revision counter.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PointQueryContext<'a> {
    /// The released flag. A released context refuses every point.
    pub released: bool,
    /// The active source epoch, an opaque equality identity. Absent or
    /// mismatching means the request's epoch is not the visible one.
    pub active_epoch: Option<u32>,
    /// The committed frame index inside the active epoch. Absent or
    /// different means the request's frame is not the committed one.
    pub committed_frame: Option<u32>,
    /// The visible image's width in pixels.
    pub width: u32,
    /// The visible image's height in pixels.
    pub height: u32,
    /// The flat interleaved row-major samples, three `Stored` entries
    /// per pixel, borrowed, never copied or decoded.
    pub samples: &'a [Stored],
}

/// The concrete point result: the selected pixel's raw RGB triple plus
/// the correlation and coordinate facts the reply echoes exactly. The
/// raw f32 values keep anything above 255 and below 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PointQueryResult {
    /// The record's requestId, echoed unchanged.
    pub request_id: u64,
    /// The record's epoch, echoed unchanged.
    pub epoch: u32,
    /// The record's frame, echoed unchanged.
    pub frame: u32,
    /// The record's revision, echoed unchanged. There is no native
    /// revision getter or counter anywhere in this module.
    pub revision: u64,
    /// The requested column, echoed unchanged.
    pub column: u32,
    /// The requested row, echoed unchanged.
    pub row: u32,
    /// The selected pixel's raw RGB triple, `[r, g, b]`, the three
    /// interleaved samples at that one coordinate.
    pub rgb: [f32; 3],
}

/// Why the point kernel refused. Every variant names the concrete
/// structure it found. The codes in the doc comments are this
/// checkpoint's private numbers and make no Session refusal claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointRefusal {
    /// A region record reached the point-specific evaluator. This is an
    /// explicit unsupported internal type: the region kernel is a later
    /// checkpoint and nothing here accepts or implements it.
    RegionUnsupported,
    /// The context is released, refusal code 17.
    Released,
    /// The active epoch is absent or differs from the record's, code 16.
    StaleEpoch,
    /// The active epoch matches but the committed frame index is absent
    /// or differs from the record's, code 21.
    FrameUnavailable,
    /// The committed frame's samples are one per pixel, a MONOCHROME2
    /// video's Y plane, slice D: the value and region queries are
    /// unavailable for a MONOCHROME2 video, code 21. Mpeg2-worker build
    /// only, the plain build never receives a one-sample commit.
    #[cfg(feature = "mpeg2-worker")]
    Monochrome,
    /// The sample length is not exactly the checked width times height
    /// times three, code 21.
    SampleShape,
    /// The point's column or row is outside the width and height grid,
    /// or ANY of the selected pixel's three raw samples is NaN or
    /// infinite, code 22. NaN at a different pixel is never looked at.
    InvalidPoint,
}

/// The lifecycle and shape facts both kernels validate identically, in
/// this order: released (17), absent or mismatching active epoch (16),
/// absent or different committed frame (21), then the exact checked
/// sample length (21), with the one-sample MONOCHROME2 shape named
/// before the generic shape refusal, slice D. Extracted once because the
/// point and region evaluators really do run the same checks; the
/// point's behaviour, precedence and codes are unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameRefusal {
    Released,
    StaleEpoch,
    FrameUnavailable,
    /// The sample length is exactly one per pixel, the shape only a
    /// MONOCHROME2 video's committed Y plane writes, slice D: the value
    /// and region queries are unavailable for a MONOCHROME2 video,
    /// because this engine reads whole RGB triples and a one-sample
    /// commit has none. Code 21, mpeg2-worker build only: the plain
    /// build never receives a one-sample commit.
    #[cfg(feature = "mpeg2-worker")]
    Monochrome,
    SampleShape,
}

/// Validate the borrowed context against one record's target identity.
fn validate_frame(
    record: &QueryRecord<'_>,
    context: &PointQueryContext<'_>,
) -> Result<(), FrameRefusal> {
    if context.released {
        return Err(FrameRefusal::Released);
    }
    if context.active_epoch != Some(record.epoch()) {
        return Err(FrameRefusal::StaleEpoch);
    }
    if context.committed_frame != Some(record.frame()) {
        return Err(FrameRefusal::FrameUnavailable);
    }
    // Exact checked sample length: width * height * 3, overflow-safe,
    // never an at-least comparison.
    let pixels = usize::try_from(context.width).ok().and_then(|w| {
        usize::try_from(context.height)
            .ok()
            .and_then(|h| w.checked_mul(h))
    });
    let Some(pixels) = pixels else {
        return Err(FrameRefusal::SampleShape);
    };
    let expected = match pixels.checked_mul(SAMPLES_PER_PIXEL) {
        Some(expected) => expected,
        None => return Err(FrameRefusal::SampleShape),
    };
    if context.samples.len() != expected {
        // Slice D, mpeg2-worker build only: a length of exactly one
        // sample per pixel is a MONOCHROME2 video's committed Y plane,
        // and the value and region queries are unavailable for a
        // MONOCHROME2 video, by name and before any sample is read. The
        // plain build compiles HEAD's three-sample refusal alone.
        #[cfg(feature = "mpeg2-worker")]
        if context.samples.len() == pixels {
            return Err(FrameRefusal::Monochrome);
        }
        return Err(FrameRefusal::SampleShape);
    }
    Ok(())
}

/// Evaluate one validated point record against the borrowed context.
///
/// The record and context are borrowed, the evaluator allocates nothing
/// and mutates nothing, and the raw stored sample values pass through
/// unchanged: no clamp, no window, no invert, no frame copy, no new
/// image owner, no decode, no scroll, no cache. Refusal precedence is
/// the declared order: an unsupported region type first, then released,
/// stale epoch, frame unavailable, sample shape, and finally the point
/// grid and the selected pixel's three samples together. The reply's
/// revision echoes `record.revision` exactly.
pub(crate) fn evaluate_point(
    record: &QueryRecord<'_>,
    context: &PointQueryContext<'_>,
) -> Result<PointQueryResult, PointRefusal> {
    // A region reaching this point-specific evaluator is an explicit
    // unsupported internal type, never silently accepted. Only a point
    // record yields a point view; anything else refuses here.
    let QueryPoint { column, row } = match record.point() {
        Some(point) => point,
        None => return Err(PointRefusal::RegionUnsupported),
    };
    match validate_frame(record, context) {
        Ok(()) => {}
        Err(FrameRefusal::Released) => return Err(PointRefusal::Released),
        Err(FrameRefusal::StaleEpoch) => return Err(PointRefusal::StaleEpoch),
        Err(FrameRefusal::FrameUnavailable) => return Err(PointRefusal::FrameUnavailable),
        #[cfg(feature = "mpeg2-worker")]
        Err(FrameRefusal::Monochrome) => return Err(PointRefusal::Monochrome),
        Err(FrameRefusal::SampleShape) => return Err(PointRefusal::SampleShape),
    }
    // Grid bounds: indices are u32, so a column below width and a row
    // below height cannot overflow the pixel product.
    if column >= context.width || row >= context.height {
        return Err(PointRefusal::InvalidPoint);
    }
    let column_index = usize::try_from(column).unwrap_or(usize::MAX);
    let row_index = usize::try_from(row).unwrap_or(usize::MAX);
    // Already bounded above, so this cannot overflow.
    let pixel = column_index + row_index * usize::try_from(context.width).unwrap_or(usize::MAX);
    let base = match pixel.checked_mul(SAMPLES_PER_PIXEL) {
        Some(base) => base,
        None => return Err(PointRefusal::InvalidPoint),
    };
    // The length check above makes these three reads in bounds, but
    // the strict lint denies indexing; the get-range slice stays
    // panic-free anyway.
    let triple = context.samples.get(base..base + SAMPLES_PER_PIXEL);
    let Some([red, green, blue]) = triple.map(|triple| match triple {
        [red, green, blue] => [red.0, green.0, blue.0],
        _ => [f32::NAN, f32::NAN, f32::NAN],
    }) else {
        return Err(PointRefusal::InvalidPoint);
    };
    let rgb = [red, green, blue];
    // All three components of the selected pixel are validated
    // together: NaN or infinity in any one refuses the whole point. A
    // nonfinite value at any OTHER pixel is never touched here.
    if !rgb.iter().all(|value| value.is_finite()) {
        return Err(PointRefusal::InvalidPoint);
    }
    Ok(PointQueryResult {
        request_id: record.request_id(),
        epoch: record.epoch(),
        frame: record.frame(),
        revision: record.revision(),
        column,
        row,
        rgb,
    })
}

/// A private, deterministic, honestly INJECTED reservation-failure seam
/// for this file's own tests. It is a plain parameter threaded through the
/// private call graph, never a global, never an allocator replacement and
/// never an OOM measurement. Production callers always pass `None`
/// through [`evaluate_query`], the enum is private to this module chain
/// and no export can name it, and it is not part of any public test API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InjectedFailure {
    /// The funded 224-byte result reservation itself fails: the entry
    /// returns an empty Vec with no error buffer.
    Result,
    /// The typed polygon point reservation fails.
    Points,
    /// The staged polygon edge reservation fails.
    Edges,
    /// The membership bitset reservation fails, after the edges are gone.
    Mask,
}

/// One synchronous query call's private scratch. It owns the consumed
/// native input, the typed polygon points, the staged edge workspace, the
/// membership bitset and the pre-reserved result Vec, and it retains
/// nothing: the value lives for exactly one entry call and every field's
/// allocation is released on every return path, error or success. There
/// is no per-frame reuse, no cache, no channel sample vectors and no
/// frame copies.
struct QueryScratch {
    /// Typed polygon vertices, at most 4,000, reserved fallibly and
    /// exactly.
    points: Vec<Pt<Index>>,
    /// The staged polygon edge workspace, reserved fallibly and DROPPED,
    /// never merely cleared, before the membership bitset is reserved.
    edges: Vec<(Pt<Index>, Pt<Index>)>,
    /// The one membership bitset all three channels share.
    mask: Vec<u8>,
    /// The pre-reserved readback, funded FIRST so later failures can
    /// still serialize a refusal without a new allocation.
    result: Vec<u8>,
}

impl QueryScratch {
    /// Fund the result buffer first, EXACTLY, with its actual capacity
    /// charged. Even this small reservation can fail: the caller then
    /// returns an empty Vec and lets the bridge reject honestly, without
    /// allocating an error buffer.
    fn funded(inject: Option<InjectedFailure>) -> Option<Self> {
        if inject == Some(InjectedFailure::Result) {
            return None;
        }
        let mut result = Vec::new();
        result.try_reserve_exact(READBACK_MAX_BYTES).ok()?;
        Some(Self {
            points: Vec::new(),
            edges: Vec::new(),
            mask: Vec::new(),
            result,
        })
    }

    /// The actual native bytes this scratch charges right now: each
    /// Vec's REAL capacity times its real element size, plus the consumed
    /// input's actual capacity, summed with checked arithmetic. The
    /// packet's input allocation is charged here, never duplicated: the
    /// packet is one owned value that the entry moves through and drops.
    fn native_bytes(&self, input_capacity: usize) -> Option<usize> {
        let points = self
            .points
            .capacity()
            .checked_mul(core::mem::size_of::<Pt<Index>>())?;
        let edges = self
            .edges
            .capacity()
            .checked_mul(core::mem::size_of::<(Pt<Index>, Pt<Index>)>())?;
        let mask = self.mask.capacity();
        let result = self.result.capacity();
        input_capacity
            .checked_add(points)?
            .checked_add(edges)?
            .checked_add(mask)?
            .checked_add(result)
    }

    /// Whether the charged native bytes stay inside the native admission
    /// bound of the 1MiB query sub-limit after the fixed external payload
    /// reserve.
    fn admits(&self, input_capacity: usize) -> bool {
        match self.native_bytes(input_capacity) {
            Some(charged) => charged <= NATIVE_ADMISSION_BYTES,
            None => false,
        }
    }

    /// Release every allocation except the funded result. Oversized or
    /// refused inputs are dropped here BEFORE a global refusal is
    /// serialized, and the geometry and mask go with them.
    fn release_buffers(&mut self) {
        self.points = Vec::new();
        self.edges = Vec::new();
        self.mask = Vec::new();
    }
}

/// One channel's filtered view over the immutable interleaved samples and
/// the immutable membership bitset, promoted f32 -> f64 per sample with
/// `f64::from`. The iterator yields exactly the included pixels in
/// row-major order, so an unselected nonfinite sample is never read.
///
/// `Clone` copies only independent cursor state: a clone holds the same
/// immutable buffer and mask references and its own cursor, so the
/// two-pass replay in `roi_statistics` reads the same ordered values.
/// There is no mutable traversal state anywhere behind the references,
/// which is the provider's cloneable-replay contract.
#[derive(Clone)]
struct ChannelView<'a> {
    samples: &'a [Stored],
    mask: &'a [u8],
    /// The image's pixel count, already validated against the sample
    /// length and the converted-pixel cap.
    pixels: usize,
    /// The channel offset inside one pixel, 0 red, 1 green, 2 blue.
    channel: usize,
    /// The next pixel index this cursor has not considered yet.
    cursor: usize,
}

impl Iterator for ChannelView<'_> {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        loop {
            let index = self.cursor;
            if index >= self.pixels {
                return None;
            }
            // index < pixels <= 5,592,405, so the increment cannot
            // overflow and the division and modulo below are bounded.
            self.cursor = index + 1;
            // The bitset covers every pixel index, and the shape check
            // makes the sample read in bounds, so both `?` are
            // unreachable panic-free fallbacks, never silent truncation
            // of a valid selection.
            let byte = self.mask.get(index / 8)?;
            if byte & (1_u8 << (index % 8)) == 0 {
                continue;
            }
            let offset = index
                .checked_mul(SAMPLES_PER_PIXEL)?
                .checked_add(self.channel)?;
            let sample = self.samples.get(offset)?;
            return Some(f64::from(sample.0));
        }
    }
}

/// Set one pixel's membership bit. Panic-free bounds fallback.
fn mask_set(mask: &mut [u8], pixel: usize) {
    if let Some(byte) = mask.get_mut(pixel / 8) {
        *byte |= 1_u8 << (pixel % 8);
    }
}

/// Why a region evaluation did not produce numbers. The first four are
/// the shared lifecycle and shape outcomes; the rest are the region's
/// own numeric outcomes. `Allocation` is never a per-record refusal: it
/// aborts the whole call into a global 24.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegionStop {
    Released,
    StaleEpoch,
    FrameUnavailable,
    /// The committed frame's samples are one per pixel, a MONOCHROME2
    /// video's Y plane, slice D: the value and region queries are
    /// unavailable for a MONOCHROME2 video, code 21. Mpeg2-worker build
    /// only, the plain build never receives a one-sample commit.
    #[cfg(feature = "mpeg2-worker")]
    Monochrome,
    SampleShape,
    /// A self-crossing or degenerate ring, an empty sample selection,
    /// a nonfinite included sample, or geometry the providers refuse,
    /// code 22.
    InvalidRegion,
    /// Work or capacity limit, code 23.
    WorkLimit,
    /// A fallible reservation failed, global code 24.
    Allocation,
}

/// The scalar region outcome: per-channel statistics over the one shared
/// membership, the FULL drawn continuous area in px^2, and the echoed
/// identity. Everything here is `Copy`, so a completed record keeps its
/// result without holding any scratch allocation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RegionSuccess {
    request_id: u64,
    epoch: u32,
    frame: u32,
    revision: u64,
    count: u32,
    area: f64,
    stats: [RoiStats; 3],
}

/// Reserve `count` typed points EXACTLY, then verify the ACTUAL capacity
/// after the grow against the charged total before the caller uses it.
/// A projected overflow or over-limit is the query-limit code; a failed
/// exact reservation is the global allocation code. Returns the new
/// charged native total.
fn reserve_points(
    points: &mut Vec<Pt<Index>>,
    count: usize,
    charged_native: usize,
    inject: Option<InjectedFailure>,
) -> Result<usize, RegionStop> {
    if inject == Some(InjectedFailure::Points) {
        return Err(RegionStop::Allocation);
    }
    let bytes = count
        .checked_mul(core::mem::size_of::<Pt<Index>>())
        .ok_or(RegionStop::WorkLimit)?;
    let projected = charged_native
        .checked_add(bytes)
        .ok_or(RegionStop::WorkLimit)?;
    if projected > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    if points.try_reserve_exact(count).is_err() {
        return Err(RegionStop::Allocation);
    }
    let actual = points
        .capacity()
        .checked_mul(core::mem::size_of::<Pt<Index>>())
        .ok_or(RegionStop::WorkLimit)?;
    let charged = charged_native
        .checked_add(actual)
        .ok_or(RegionStop::WorkLimit)?;
    if charged > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    Ok(charged)
}

/// Reserve the staged edge workspace the same exact way, before any edge
/// is built. At most `points.len()` edges are ever written. Returns the
/// new charged native total.
fn reserve_edges(
    edges: &mut Vec<(Pt<Index>, Pt<Index>)>,
    count: usize,
    charged_native: usize,
    inject: Option<InjectedFailure>,
) -> Result<usize, RegionStop> {
    if inject == Some(InjectedFailure::Edges) {
        return Err(RegionStop::Allocation);
    }
    let bytes = count
        .checked_mul(core::mem::size_of::<(Pt<Index>, Pt<Index>)>())
        .ok_or(RegionStop::WorkLimit)?;
    let projected = charged_native
        .checked_add(bytes)
        .ok_or(RegionStop::WorkLimit)?;
    if projected > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    if edges.try_reserve_exact(count).is_err() {
        return Err(RegionStop::Allocation);
    }
    let actual = edges
        .capacity()
        .checked_mul(core::mem::size_of::<(Pt<Index>, Pt<Index>)>())
        .ok_or(RegionStop::WorkLimit)?;
    let charged = charged_native
        .checked_add(actual)
        .ok_or(RegionStop::WorkLimit)?;
    if charged > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    Ok(charged)
}

/// Reserve the membership bitset, all `pixels` bits, one shared set for
/// all three channels, EXACTLY, then verify the ACTUAL capacity. This
/// runs only after the edge allocation has been DROPPED, so the two
/// phases never overlap. Returns the new charged native total.
fn reserve_mask(
    mask: &mut Vec<u8>,
    bytes: usize,
    charged_native: usize,
    inject: Option<InjectedFailure>,
) -> Result<usize, RegionStop> {
    if inject == Some(InjectedFailure::Mask) {
        return Err(RegionStop::Allocation);
    }
    let projected = charged_native
        .checked_add(bytes)
        .ok_or(RegionStop::WorkLimit)?;
    if projected > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    if mask.try_reserve_exact(bytes).is_err() {
        return Err(RegionStop::Allocation);
    }
    let charged = charged_native
        .checked_add(mask.capacity())
        .ok_or(RegionStop::WorkLimit)?;
    if charged > NATIVE_ADMISSION_BYTES {
        return Err(RegionStop::WorkLimit);
    }
    // The reservation above guarantees capacity for all `bytes`, so this
    // length-setting write never grows the allocation: it is zero
    // initialization inside the reserved buffer, not child growth.
    mask.resize(bytes, 0);
    Ok(charged)
}

/// Decode one validated region's wire pairs into the shape the existing
/// geom providers take, with its FULL drawn continuous area in px^2.
/// Only a polygon builds typed points, because the polygon providers
/// require contiguous `Pt<Index>`; a rectangle or ellipse is two `Copy`
/// points with no allocation. The polygon phase reserves the typed
/// points, then the edge workspace, checks self-intersection ONCE into
/// that caller-owned workspace, and DROPS the edge allocation before
/// returning, so the membership phase never overlaps it.
/// The actual capacity bytes of one Vec, checked.
fn vec_bytes<T>(vec: &Vec<T>) -> Result<usize, RegionStop> {
    vec.capacity()
        .checked_mul(core::mem::size_of::<T>())
        .ok_or(RegionStop::WorkLimit)
}

fn decode_region<'p>(
    region: &super::QueryRegion<'_>,
    points: &'p mut Vec<Pt<Index>>,
    edges: &mut Vec<(Pt<Index>, Pt<Index>)>,
    charged_native: usize,
    inject: Option<InjectedFailure>,
) -> Result<(RegionShape<'p>, f64, usize), RegionStop> {
    let count = usize::try_from(region.count()).map_err(|_| RegionStop::InvalidRegion)?;
    match region.shape() {
        super::SHAPE_RECTANGLE => {
            let corner = Pt::new(
                region.x(0).ok_or(RegionStop::InvalidRegion)?,
                region.y(0).ok_or(RegionStop::InvalidRegion)?,
                0.0,
            );
            let opposite = Pt::new(
                region.x(1).ok_or(RegionStop::InvalidRegion)?,
                region.y(1).ok_or(RegionStop::InvalidRegion)?,
                0.0,
            );
            let area = rectangle(corner, opposite)
                .map_err(|_| RegionStop::InvalidRegion)?
                .area;
            // Rectangle and ellipse allocate nothing: the live extra is
            // whatever the caller's Vec fields actually hold.
            let live = vec_bytes(points)?
                .checked_add(vec_bytes(edges)?)
                .ok_or(RegionStop::WorkLimit)?;
            Ok((RegionShape::Rectangle { corner, opposite }, area, live))
        }
        super::SHAPE_ELLIPSE => {
            let center = Pt::new(
                region.x(0).ok_or(RegionStop::InvalidRegion)?,
                region.y(0).ok_or(RegionStop::InvalidRegion)?,
                0.0,
            );
            let rx = region.x(1).ok_or(RegionStop::InvalidRegion)?;
            let ry = region.y(1).ok_or(RegionStop::InvalidRegion)?;
            let area = ellipse(rx, ry).map_err(|_| RegionStop::InvalidRegion)?;
            let live = vec_bytes(points)?
                .checked_add(vec_bytes(edges)?)
                .ok_or(RegionStop::WorkLimit)?;
            Ok((RegionShape::Ellipse { center, rx, ry }, area, live))
        }
        super::SHAPE_POLYGON => {
            let charged = reserve_points(points, count, charged_native, inject)?;
            // The edges' actual capacity is not charged forward: the
            // workspace is dropped below and the mask phase re-derives
            // its charge from the ACTUAL live capacities.
            let _reserved = reserve_edges(edges, count, charged, inject)?;
            for index in 0..count {
                let x = region.x(index).ok_or(RegionStop::InvalidRegion)?;
                let y = region.y(index).ok_or(RegionStop::InvalidRegion)?;
                // The parser bounds the count at 4,000, so this push
                // lands inside the exact reserved capacity and the Vec
                // never grows.
                points.push(Pt::new(x, y, 0.0));
            }
            let crosses = polygon_crosses_itself_with_scratch(points, edges)
                .map_err(|_| RegionStop::InvalidRegion)?;
            if crosses {
                return Err(RegionStop::InvalidRegion);
            }
            // The edge phase ends here: the allocation is DROPPED, not
            // merely cleared, before the membership phase. Nothing
            // retains it and there is no edge cache. The live charge is
            // read from the ACTUAL capacities after the drop, so a
            // merely cleared workspace would still be counted.
            *edges = Vec::new();
            let live = vec_bytes(points)?
                .checked_add(vec_bytes(edges)?)
                .ok_or(RegionStop::WorkLimit)?;
            let area = polygon_area(points).map_err(|_| RegionStop::InvalidRegion)?;
            Ok((
                RegionShape::Polygon {
                    points: points.as_slice(),
                },
                area,
                live,
            ))
        }
        _ => Err(RegionStop::InvalidRegion),
    }
}

/// Fill the one shared membership bitset over the clipped bounds and
/// summarise all three channels through the EXISTING providers. Sample
/// centres are index points, boundaries are inclusive, and the area is
/// the full drawn shape, never a count and never calibrated mm^2.
fn membership_and_stats(
    shape: &RegionShape<'_>,
    context: &PointQueryContext<'_>,
    mask: &mut Vec<u8>,
    pixels: usize,
    bounds: IndexBounds,
    area: f64,
) -> Result<[RoiStats; 3], RegionStop> {
    let width = usize::try_from(context.width).map_err(|_| RegionStop::WorkLimit)?;
    for row in bounds.first_row..=bounds.last_row {
        let row_index = usize::try_from(row).map_err(|_| RegionStop::WorkLimit)?;
        for column in bounds.first_column..=bounds.last_column {
            let column_index = usize::try_from(column).map_err(|_| RegionStop::WorkLimit)?;
            // row < height and column < width, so the pixel index stays
            // below `pixels` and cannot overflow.
            let pixel = column_index + row_index * width;
            if region_contains(shape, column, row).map_err(|_| RegionStop::InvalidRegion)? {
                mask_set(mask, pixel);
            }
        }
    }
    let mask_bits: &[u8] = mask;
    let red = roi_statistics(
        ChannelView {
            samples: context.samples,
            mask: mask_bits,
            pixels,
            channel: 0,
            cursor: 0,
        },
        area,
    )
    .map_err(|_| RegionStop::InvalidRegion)?;
    let green = roi_statistics(
        ChannelView {
            samples: context.samples,
            mask: mask_bits,
            pixels,
            channel: 1,
            cursor: 0,
        },
        area,
    )
    .map_err(|_| RegionStop::InvalidRegion)?;
    let blue = roi_statistics(
        ChannelView {
            samples: context.samples,
            mask: mask_bits,
            pixels,
            channel: 2,
            cursor: 0,
        },
        area,
    )
    .map_err(|_| RegionStop::InvalidRegion)?;
    Ok([red, green, blue])
}

/// Evaluate one validated region record against the borrowed context,
/// using the caller's scratch fields. The borrows are field-split: the
/// record borrows the scratch input, while points, edges and mask are
/// passed through individually. Lifecycle and shape validation runs
/// before any allocation, so a refused record never funds geometry.
fn evaluate_region(
    record: &QueryRecord<'_>,
    context: &PointQueryContext<'_>,
    points: &mut Vec<Pt<Index>>,
    edges: &mut Vec<(Pt<Index>, Pt<Index>)>,
    mask: &mut Vec<u8>,
    fixed_native: usize,
    inject: Option<InjectedFailure>,
) -> Result<RegionSuccess, RegionStop> {
    match validate_frame(record, context) {
        Ok(()) => {}
        Err(FrameRefusal::Released) => return Err(RegionStop::Released),
        Err(FrameRefusal::StaleEpoch) => return Err(RegionStop::StaleEpoch),
        Err(FrameRefusal::FrameUnavailable) => return Err(RegionStop::FrameUnavailable),
        #[cfg(feature = "mpeg2-worker")]
        Err(FrameRefusal::Monochrome) => return Err(RegionStop::Monochrome),
        Err(FrameRefusal::SampleShape) => return Err(RegionStop::SampleShape),
    }
    let region = record.region().ok_or(RegionStop::InvalidRegion)?;
    let (shape, area, live_extra) = decode_region(&region, points, edges, fixed_native, inject)?;
    // The live charge: the fixed base (consumed input plus funded
    // result) plus the ACTUAL point and edge capacities decode reports,
    // read after the edge drop. A merely cleared edge workspace would
    // still be counted here and refuse the mask phase.
    let live = fixed_native
        .checked_add(live_extra)
        .ok_or(RegionStop::WorkLimit)?;
    // The converted-pixel cap: the actual admitted converted video is at
    // most 5,592,405 pixels, and the bitset follows that bound.
    let width = usize::try_from(context.width).map_err(|_| RegionStop::WorkLimit)?;
    let height = usize::try_from(context.height).map_err(|_| RegionStop::WorkLimit)?;
    let pixels = width.checked_mul(height).ok_or(RegionStop::WorkLimit)?;
    if pixels > MAX_CONVERTED_PIXELS {
        return Err(RegionStop::WorkLimit);
    }
    let Some(bounds) = region_bounds(&shape, context.width, context.height)
        .map_err(|_| RegionStop::InvalidRegion)?
    else {
        return Err(RegionStop::InvalidRegion);
    };
    // Work limits on the clipped bounding-box candidates, before any
    // bitset is reserved. A polygon also pays candidates times vertices.
    let columns = u64::from(bounds.last_column)
        .checked_sub(u64::from(bounds.first_column))
        .and_then(|span| span.checked_add(1))
        .ok_or(RegionStop::WorkLimit)?;
    let rows = u64::from(bounds.last_row)
        .checked_sub(u64::from(bounds.first_row))
        .and_then(|span| span.checked_add(1))
        .ok_or(RegionStop::WorkLimit)?;
    let candidates = columns.checked_mul(rows).ok_or(RegionStop::WorkLimit)?;
    if candidates > MAX_BOUND_CANDIDATES {
        return Err(RegionStop::WorkLimit);
    }
    if let RegionShape::Polygon { points: vertices } = &shape {
        let vertices = u64::try_from(vertices.len()).map_err(|_| RegionStop::WorkLimit)?;
        let work = candidates
            .checked_mul(vertices)
            .ok_or(RegionStop::WorkLimit)?;
        if work > MAX_POLYGON_WORK {
            return Err(RegionStop::WorkLimit);
        }
    }
    reserve_mask(mask, pixels.div_ceil(8), live, inject)?;
    let stats = membership_and_stats(&shape, context, mask, pixels, bounds, area)?;
    Ok(RegionSuccess {
        request_id: record.request_id(),
        epoch: record.epoch(),
        frame: record.frame(),
        revision: record.revision(),
        count: stats[0].count,
        area,
        stats,
    })
}

/// One evaluated record's scalar outcome. Success keeps only `Copy`
/// numbers, so a completed record never holds scratch allocation.
enum RecordSuccess {
    Point(PointQueryResult),
    Region(RegionSuccess),
}

/// One evaluated record's refusal, from either kernel.
enum RecordStop {
    Point(PointRefusal),
    Region(RegionStop),
}

/// The private code a record refusal serializes into its row.
fn record_stop_code(stop: &RecordStop) -> u32 {
    match stop {
        RecordStop::Point(PointRefusal::Released) => CODE_RELEASED,
        RecordStop::Point(PointRefusal::StaleEpoch) => CODE_STALE_SOURCE,
        RecordStop::Point(PointRefusal::FrameUnavailable) => CODE_UNAVAILABLE,
        // A MONOCHROME2 video's one-sample commit refuses by its own
        // named arm, slice D, still the QueryUnavailable code.
        #[cfg(feature = "mpeg2-worker")]
        RecordStop::Point(PointRefusal::Monochrome) => CODE_UNAVAILABLE,
        RecordStop::Point(PointRefusal::SampleShape) => CODE_UNAVAILABLE,
        // A region record can never reach the point kernel through the
        // dispatching entry, so this unreachable arm keeps the match
        // total with the invalid-query code.
        RecordStop::Point(PointRefusal::RegionUnsupported | PointRefusal::InvalidPoint) => {
            CODE_INVALID_QUERY
        }
        RecordStop::Region(RegionStop::Released) => CODE_RELEASED,
        RecordStop::Region(RegionStop::StaleEpoch) => CODE_STALE_SOURCE,
        RecordStop::Region(RegionStop::FrameUnavailable) => CODE_UNAVAILABLE,
        #[cfg(feature = "mpeg2-worker")]
        RecordStop::Region(RegionStop::Monochrome) => CODE_UNAVAILABLE,
        RecordStop::Region(RegionStop::SampleShape) => CODE_UNAVAILABLE,
        RecordStop::Region(RegionStop::InvalidRegion) => CODE_INVALID_QUERY,
        RecordStop::Region(RegionStop::WorkLimit) => CODE_QUERY_LIMIT,
        // An allocation failure never becomes a row: the entry aborts
        // into a global 24 before any serialization. Total-match arm.
        RecordStop::Region(RegionStop::Allocation) => CODE_ALLOCATION,
    }
}

/// Checked little-endian writers. The result Vec is pre-reserved at its
/// exact 224-byte maximum before anything is written, so no push below
/// can grow the allocation: there is no infallible child growth and no
/// per-record heap copy.
fn push_u16(result: &mut Vec<u8>, value: u16) {
    result.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(result: &mut Vec<u8>, value: u32) {
    result.extend_from_slice(&value.to_le_bytes());
}

fn push_u64(result: &mut Vec<u8>, value: u64) {
    result.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(result: &mut Vec<u8>, value: f32) {
    result.extend_from_slice(&value.to_le_bytes());
}

fn push_f64(result: &mut Vec<u8>, value: f64) {
    result.extend_from_slice(&value.to_le_bytes());
}

/// The 12-byte prefix, also the whole body of a global refusal: version
/// 1, the global code, and a row count of zero.
fn write_prefix(result: &mut Vec<u8>, global_code: u32, record_count: usize) {
    push_u32(result, READBACK_VERSION);
    push_u32(result, global_code);
    push_u32(result, u32::try_from(record_count).unwrap_or(0));
}

/// The one global refusal envelope, the shape every pre-parse refusal
/// takes: version 1, the global code, zero rows, 12 bytes. The small
/// reservation is funded fallibly, so even this cannot allocate an error
/// buffer on failure: a refused reservation returns the empty Vec and the
/// bridge rejects honestly. Used by this file's own global 22 and 24 and
/// by the Session adapter's pre-parse ticket and busy refusals.
pub(crate) fn global_refusal(global_code: u32) -> Vec<u8> {
    let mut out = Vec::new();
    if out.try_reserve_exact(READBACK_PREFIX_BYTES).is_err() {
        return out;
    }
    write_prefix(&mut out, global_code, 0);
    out
}

/// The success code inside a row: ok is true and the code is zero.
const CODE_OK: u32 = 0;

/// The global code for a malformed or empty owned input packet: nonzero,
/// with no rows. It is the private invalid-query number, because the
/// packet itself is the invalid query; per-record codes never appear.
const CODE_GLOBAL_MALFORMED: u32 = CODE_INVALID_QUERY;

/// The scalar header facts one row echoes, captured before evaluation so
/// the record's borrow of the consumed packet ends before any scratch
/// mutation or serialization.
#[derive(Debug, Clone, Copy)]
struct RowEcho {
    kind: u16,
    viewport: u16,
    request_id: u64,
    epoch: u32,
    frame: u32,
    revision: u64,
}

impl RowEcho {
    fn of(record: &QueryRecord<'_>) -> Self {
        Self {
            kind: record.kind(),
            viewport: record.viewport(),
            request_id: record.request_id(),
            epoch: record.epoch(),
            frame: record.frame(),
            revision: record.revision(),
        }
    }

    /// Write the row's common header. The payloadLength field describes
    /// THIS output row's own payload, never the input record's declared
    /// length: the caller passes the row layout it is about to append.
    fn write_common(&self, result: &mut Vec<u8>, payload_len: u32, ok: bool, code: u32) {
        push_u16(result, self.kind);
        push_u16(result, self.viewport);
        push_u32(result, payload_len);
        push_u64(result, self.request_id);
        push_u32(result, u32::from(ok));
        push_u32(result, code);
        push_u32(result, self.epoch);
        push_u32(result, self.frame);
        push_u64(result, self.revision);
    }
}

/// The complete owned-input -> scalar binary-readback CPU entry.
///
/// The caller owns the packet input and hands it over; the entry consumes
/// it through the ACTUAL parser and returns the owned readback Vec. The
/// context is the same temporary immutable borrowed context the point
/// kernel takes, with caller-asserted source epoch, committed frame,
/// dimensions and the actual interleaved sample reference; the real
/// Session adapter is a later checkpoint and nothing here claims one.
///
/// Allocation order: the 224-byte result is funded fallibly FIRST, so a
/// failure there returns an empty Vec with no error buffer, and every
/// later failure can still serialize into the funded buffer. The result
/// is exact-reserved at its maximum, so no push below ever grows it.
/// Ownership: the packet is one owned value, consumed and dropped inside
/// this call; its input's ACTUAL capacity is charged together with every
/// scratch buffer under the native admission bound, and there is no
/// clone, second parse or duplicate input anywhere.
pub(crate) fn evaluate_query(
    input: Vec<u8>,
    context: &PointQueryContext<'_>,
    inject: Option<InjectedFailure>,
) -> Vec<u8> {
    let Some(mut scratch) = QueryScratch::funded(inject) else {
        return Vec::new();
    };
    let Ok(packet) = parse_query_packet(input) else {
        // Malformed owned input: the parser already released the input
        // allocation. Global nonzero code, no rows, no per-record heap
        // copy, no new error buffer.
        write_prefix(&mut scratch.result, CODE_GLOBAL_MALFORMED, 0);
        return core::mem::take(&mut scratch.result);
    };
    // The consumed input's actual capacity joins the charge.
    let input_capacity = packet.input().capacity();
    if !scratch.admits(input_capacity) {
        drop(packet);
        scratch.release_buffers();
        write_prefix(&mut scratch.result, CODE_ALLOCATION, 0);
        return core::mem::take(&mut scratch.result);
    }
    let Some(base) = input_capacity.checked_add(scratch.result.capacity()) else {
        drop(packet);
        scratch.release_buffers();
        write_prefix(&mut scratch.result, CODE_ALLOCATION, 0);
        return core::mem::take(&mut scratch.result);
    };
    if packet.record_count() == 0 {
        // An empty numeric query is invalid, a global refusal with no
        // rows.
        drop(packet);
        scratch.release_buffers();
        write_prefix(&mut scratch.result, CODE_GLOBAL_MALFORMED, 0);
        return core::mem::take(&mut scratch.result);
    }
    let record_count = packet.record_count();
    // The prefix is written first and the row count patched at the end,
    // so each record appends exactly one complete row or aborts the
    // whole call. Every row writes into the exact pre-reserved buffer.
    write_prefix(&mut scratch.result, CODE_OK, 0);
    let mut written = 0_usize;
    for index in 0..record_count {
        let Some(record) = packet.record(index) else {
            break;
        };
        let echo = RowEcho::of(&record);
        // One dispatch per kind. A region reaching the point kernel is
        // impossible here, so its RegionUnsupported arm keeps the match
        // total with the invalid-query code.
        let outcome = if record.kind() == KIND_POINT {
            evaluate_point(&record, context)
                .map(RecordSuccess::Point)
                .map_err(RecordStop::Point)
        } else {
            evaluate_region(
                &record,
                context,
                &mut scratch.points,
                &mut scratch.edges,
                &mut scratch.mask,
                base,
                inject,
            )
            .map(RecordSuccess::Region)
            .map_err(RecordStop::Region)
        };
        match outcome {
            Ok(RecordSuccess::Point(point)) => {
                echo.write_common(&mut scratch.result, POINT_ROW_PAYLOAD, true, CODE_OK);
                push_u32(&mut scratch.result, point.column);
                push_u32(&mut scratch.result, point.row);
                push_f32(&mut scratch.result, point.rgb[0]);
                push_f32(&mut scratch.result, point.rgb[1]);
                push_f32(&mut scratch.result, point.rgb[2]);
                written += 1;
            }
            Ok(RecordSuccess::Region(region)) => {
                echo.write_common(&mut scratch.result, REGION_ROW_PAYLOAD, true, CODE_OK);
                push_u32(&mut scratch.result, region.count);
                // paddingExcluded is always exactly zero: there is no
                // grayscale padding channel and no rendered-alpha mask.
                push_u32(&mut scratch.result, 0);
                push_f64(&mut scratch.result, region.area);
                for stats in &region.stats {
                    push_f64(&mut scratch.result, stats.mean);
                    push_f64(&mut scratch.result, stats.sd);
                    push_f64(&mut scratch.result, stats.min);
                    push_f64(&mut scratch.result, stats.max);
                }
                written += 1;
            }
            Err(RecordStop::Region(RegionStop::Allocation)) => {
                // The global allocation refusal: release the consumed
                // input and all geometry and mask FIRST, then serialize
                // the small refusal into the funded buffer. Global code
                // 24, no rows, no new allocation. The provisional
                // success prefix is cleared, never appended to: the
                // refusal replaces it inside the same reservation.
                drop(packet);
                scratch.release_buffers();
                scratch.result.clear();
                write_prefix(&mut scratch.result, CODE_ALLOCATION, 0);
                return core::mem::take(&mut scratch.result);
            }
            Err(stop) => {
                echo.write_common(
                    &mut scratch.result,
                    REFUSAL_ROW_PAYLOAD,
                    false,
                    record_stop_code(&stop),
                );
                written += 1;
            }
        }
    }
    // Every return releases all owned scratch except the result itself.
    drop(packet);
    scratch.release_buffers();
    // Patch the row count in place, no reallocation.
    let count_offset = 8_usize;
    if let Some(slot) = scratch.result.get_mut(count_offset..count_offset + 4) {
        slot.copy_from_slice(&u32::try_from(written).unwrap_or(0).to_le_bytes());
    }
    core::mem::take(&mut scratch.result)
}

#[cfg(test)]
mod tests {
    use super::super::parse_query_packet;
    use super::{InjectedFailure, PointQueryContext, PointRefusal, evaluate_point, evaluate_query};
    // Slice D, D3: the catalogue read is the mpeg2-worker tests' alone,
    // so the plain video-worker build's `--all-targets` clippy stays
    // clean and the import is not named unused there.
    #[cfg(feature = "mpeg2-worker")]
    use crate::video::VideoRefusal;
    use ocelli_core::Stored;

    /// The shared target identity. The epoch and frame the visible
    /// context carries below are exactly these.
    const REQUEST_ID: u64 = 7;
    const EPOCH: u32 = 3;
    const FRAME: u32 = 977;
    const REVISION: u64 = 1 << 40;

    /// The largest u64 a JavaScript Number holds exactly, echoed
    /// unchanged by the kernel.
    const SAFE_MAX: u64 = 9_007_199_254_740_991;

    /// The private point kind and the private query viewport, the only
    /// header values the parser admits for a point.
    const KIND_POINT: u16 = 1;
    const QUERY_VIEWPORT: u16 = 1;

    /// A complete valid point record on the wire, 40 bytes.
    fn point_wire(
        request_id: u64,
        epoch: u32,
        frame: u32,
        revision: u64,
        column: u32,
        row: u32,
    ) -> Vec<u8> {
        let mut raw = Vec::new();
        raw.extend_from_slice(&KIND_POINT.to_le_bytes());
        raw.extend_from_slice(&QUERY_VIEWPORT.to_le_bytes());
        raw.extend_from_slice(&32u32.to_le_bytes());
        raw.extend_from_slice(&request_id.to_le_bytes());
        raw.extend_from_slice(&epoch.to_le_bytes());
        raw.extend_from_slice(&frame.to_le_bytes());
        raw.extend_from_slice(&revision.to_le_bytes());
        raw.extend_from_slice(&column.to_le_bytes());
        raw.extend_from_slice(&row.to_le_bytes());
        raw
    }

    /// Parse a point wire through the ACTUAL parser and evaluate it
    /// against a context, so every exercise runs the real record path.
    /// Setup failures become static strings; the strict lint forbids
    /// expect, unwrap and panic even in tests.
    fn evaluate(
        raw: Vec<u8>,
        context: &PointQueryContext<'_>,
    ) -> Result<Result<super::PointQueryResult, PointRefusal>, &'static str> {
        let packet = parse_query_packet(raw).map_err(|_| "the point packet refused")?;
        let record = packet.record(0).ok_or("the record is missing")?;
        Ok(evaluate_point(&record, context))
    }

    /// Exact raw-f32 comparison without a float comparison: bits
    /// against bits, so -3.5 and 300 are compared exactly and no
    /// tolerance is introduced.
    fn assert_rgb_eq(
        result: &super::PointQueryResult,
        expected: [f32; 3],
    ) -> Result<(), &'static str> {
        let got = result.rgb.map(f32::to_bits);
        let want = expected.map(f32::to_bits);
        if got != want {
            return Err("the rgb triple is not the exact expected f32 bits");
        }
        Ok(())
    }

    /// The 3x2 RGB fixture, row-major, index centres at (0,0). The
    /// stored values are the prewindow raw f32 samples, PS3.3
    /// C.7.6.3.1.2/D.9 arithmetic input, so 300 and -3.5 stay exact.
    fn fixture() -> Vec<Stored> {
        [
            10.0f32, 20.0, 300.0, 20.0, 40.0, -3.5, 30.0, 60.0, 9.0, 40.0, 80.0, 12.0, 50.0, 100.0,
            15.0, 60.0, 120.0, 18.0,
        ]
        .into_iter()
        .map(Stored)
        .collect()
    }

    /// The visible 3x2 context over the fixture.
    fn visible_context() -> PointQueryContext<'static> {
        PointQueryContext {
            released: false,
            active_epoch: Some(EPOCH),
            committed_frame: Some(FRAME),
            width: 3,
            height: 2,
            samples: Box::leak(Box::new(fixture().into_boxed_slice())),
        }
    }

    /// A region record on the wire: header, common fields, shape, count
    /// and `count` f64 pairs, encoded exactly as the parser expects.
    fn region_wire(
        request_id: u64,
        epoch: u32,
        frame: u32,
        revision: u64,
        shape: u32,
        pairs: &[(f64, f64)],
    ) -> Vec<u8> {
        let mut raw = Vec::new();
        raw.extend_from_slice(&2u16.to_le_bytes());
        raw.extend_from_slice(&QUERY_VIEWPORT.to_le_bytes());
        let payload = 32usize.saturating_add(pairs.len().saturating_mul(16));
        raw.extend_from_slice(&u32::try_from(payload).unwrap_or(u32::MAX).to_le_bytes());
        raw.extend_from_slice(&request_id.to_le_bytes());
        raw.extend_from_slice(&epoch.to_le_bytes());
        raw.extend_from_slice(&frame.to_le_bytes());
        raw.extend_from_slice(&revision.to_le_bytes());
        raw.extend_from_slice(&shape.to_le_bytes());
        raw.extend_from_slice(&(u32::try_from(pairs.len()).unwrap_or(u32::MAX)).to_le_bytes());
        for (x, y) in pairs {
            raw.extend_from_slice(&x.to_le_bytes());
            raw.extend_from_slice(&y.to_le_bytes());
        }
        raw
    }

    /// The private region shapes.
    const SHAPE_RECTANGLE: u32 = 1;
    const SHAPE_ELLIPSE: u32 = 2;
    const SHAPE_POLYGON: u32 = 3;

    /// Run the complete entry over concatenated wire records. Setup
    /// failures are static strings, never panics.
    fn run_entry(raws: Vec<Vec<u8>>) -> Result<Vec<u8>, &'static str> {
        let input = raws.into_iter().flatten().collect::<Vec<u8>>();
        Ok(evaluate_query(input, &visible_context(), None))
    }

    /// LE readers over the readback, panic-free with static errors.
    fn u32_at(bytes: &[u8], at: usize) -> Result<u32, &'static str> {
        let slot = bytes.get(at..at + 4).ok_or("the readback is short")?;
        let mut raw = [0u8; 4];
        raw.copy_from_slice(slot);
        Ok(u32::from_le_bytes(raw))
    }

    fn u64_at(bytes: &[u8], at: usize) -> Result<u64, &'static str> {
        let slot = bytes.get(at..at + 8).ok_or("the readback is short")?;
        let mut raw = [0u8; 8];
        raw.copy_from_slice(slot);
        Ok(u64::from_le_bytes(raw))
    }

    fn f32_at(bytes: &[u8], at: usize) -> Result<f32, &'static str> {
        Ok(f32::from_bits(u32_at(bytes, at)?))
    }

    fn f64_at(bytes: &[u8], at: usize) -> Result<f64, &'static str> {
        Ok(f64::from_bits(u64_at(bytes, at)?))
    }

    /// Exact f64 comparison by bit pattern, no tolerance.
    fn assert_f64_eq(got: f64, want: f64, what: &'static str) -> Result<(), &'static str> {
        if got.to_bits() != want.to_bits() {
            return Err(what);
        }
        Ok(())
    }

    /// The prefix fields: version, global code, row count.
    fn prefix(bytes: &[u8]) -> Result<(u32, u32, u32), &'static str> {
        Ok((u32_at(bytes, 0)?, u32_at(bytes, 4)?, u32_at(bytes, 8)?))
    }

    #[test]
    fn point_1_0_reads_its_whole_rgb_triple() -> Result<(), &'static str> {
        let context = visible_context();
        let result = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            &context,
        )?
        .map_err(|_| "the visible in-grid point refused")?;
        assert_eq!(result.request_id, REQUEST_ID);
        assert_eq!(result.epoch, EPOCH);
        assert_eq!(result.frame, FRAME);
        assert_eq!(result.revision, REVISION, "the revision echoes the record");
        assert_eq!(result.column, 1);
        assert_eq!(result.row, 0);
        assert_rgb_eq(&result, [20.0f32, 40.0, -3.5])?;
        Ok(())
    }

    #[test]
    fn point_2_1_reads_its_whole_rgb_triple() -> Result<(), &'static str> {
        let context = visible_context();
        let result = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 2, 1),
            &context,
        )?
        .map_err(|_| "the visible in-grid point refused")?;
        assert_rgb_eq(&result, [60.0f32, 120.0, 18.0])?;
        Ok(())
    }

    #[test]
    fn raw_values_above_255_and_below_0_are_retained_unclamped() -> Result<(), &'static str> {
        let context = visible_context();
        let result = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0),
            &context,
        )?
        .map_err(|_| "the visible in-grid point refused")?;
        assert_rgb_eq(&result, [10.0f32, 20.0, 300.0])?;
        Ok(())
    }

    #[test]
    fn a_point_at_the_origin_and_the_last_pixel_both_read() -> Result<(), &'static str> {
        let context = visible_context();
        let first = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0),
            &context,
        )?
        .map_err(|_| "the origin is inside the grid")?;
        assert_rgb_eq(&first, [10.0f32, 20.0, 300.0])?;
        let last = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 2, 1),
            &context,
        )?
        .map_err(|_| "the last pixel is inside the grid")?;
        assert_rgb_eq(&last, [60.0f32, 120.0, 18.0])?;
        Ok(())
    }

    #[test]
    fn safe_u64_id_and_revision_are_echoed_exactly() -> Result<(), &'static str> {
        let context = visible_context();
        let result = evaluate(point_wire(SAFE_MAX, EPOCH, FRAME, SAFE_MAX, 1, 0), &context)?
            .map_err(|_| "the visible in-grid point refused")?;
        assert_eq!(result.request_id, SAFE_MAX);
        assert_eq!(result.revision, SAFE_MAX);
        Ok(())
    }

    #[test]
    fn a_released_context_refuses_17_before_everything() -> Result<(), &'static str> {
        let mut context = visible_context();
        context.released = true;
        // Released wins even when the epoch is stale too.
        let stale = point_wire(REQUEST_ID, EPOCH + 1, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(stale, &context)?, Err(PointRefusal::Released));
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(good, &context)?, Err(PointRefusal::Released));
        Ok(())
    }

    #[test]
    fn an_absent_or_mismatching_active_epoch_refuses_16() -> Result<(), &'static str> {
        let context = visible_context();
        let absent = point_wire(REQUEST_ID, EPOCH + 5, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(absent, &context)?, Err(PointRefusal::StaleEpoch));
        let mut no_epoch = visible_context();
        no_epoch.active_epoch = None;
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(good, &no_epoch)?, Err(PointRefusal::StaleEpoch));
        Ok(())
    }

    #[test]
    fn a_matching_epoch_with_an_absent_or_wrong_frame_refuses_21() -> Result<(), &'static str> {
        let context = visible_context();
        let wrong_frame = point_wire(REQUEST_ID, EPOCH, FRAME + 1, REVISION, 1, 0);
        assert_eq!(
            evaluate(wrong_frame, &context)?,
            Err(PointRefusal::FrameUnavailable)
        );
        let mut no_frame = visible_context();
        no_frame.committed_frame = None;
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(
            evaluate(good, &no_frame)?,
            Err(PointRefusal::FrameUnavailable)
        );
        Ok(())
    }

    #[test]
    fn a_sample_length_that_is_not_exactly_width_times_height_times_3_refuses_21()
    -> Result<(), &'static str> {
        let mut short = visible_context();
        let mut shorter = fixture();
        shorter.pop();
        short.samples = Box::leak(shorter.into_boxed_slice());
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(good, &short)?, Err(PointRefusal::SampleShape));
        let mut long = visible_context();
        long.samples = Box::leak(Box::new(
            fixture()
                .into_iter()
                .chain([Stored(0.0)])
                .collect::<Vec<_>>(),
        ));
        let long_wire = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(long_wire, &long)?, Err(PointRefusal::SampleShape));
        Ok(())
    }

    #[test]
    fn a_column_or_row_outside_the_grid_refuses_22() -> Result<(), &'static str> {
        let context = visible_context();
        let wrong_row = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 2);
        assert_eq!(
            evaluate(wrong_row, &context)?,
            Err(PointRefusal::InvalidPoint)
        );
        let out = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 3, 1);
        assert_eq!(evaluate(out, &context)?, Err(PointRefusal::InvalidPoint));
        let u32_max = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, u32::MAX, 0);
        assert_eq!(
            evaluate(u32_max, &context)?,
            Err(PointRefusal::InvalidPoint)
        );
        Ok(())
    }

    #[test]
    fn nonfinite_in_any_component_of_the_selected_pixel_refuses_22() -> Result<(), &'static str> {
        let mut context = visible_context();
        // Pixel (1,1) is samples 12..15 in row-major. Put NaN, +inf
        // and -inf in its three components in turn; each refuses the
        // whole point.
        let poisons = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        for (slot, poison) in poisons.iter().enumerate() {
            let mut poisoned = fixture();
            if poisoned.get_mut(12 + slot).is_none() {
                return Err("the fixture lacks the selected pixel");
            }
            if let Some(cell) = poisoned.get_mut(12 + slot) {
                *cell = Stored(*poison);
            }
            context.samples = Box::leak(poisoned.into_boxed_slice());
            let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 1);
            let outcome = evaluate(good, &context)?;
            assert_eq!(outcome, Err(PointRefusal::InvalidPoint));
        }
        Ok(())
    }

    #[test]
    fn nonfinite_at_a_different_pixel_never_poisons_the_requested_point() -> Result<(), &'static str>
    {
        let mut context = visible_context();
        // Pixel (0,0) turns entirely NaN; the requested pixel (2,1) is
        // untouched and must still evaluate exactly.
        let mut distant = fixture();
        for sample in distant.iter_mut().take(3) {
            *sample = Stored(f32::NAN);
        }
        context.samples = Box::leak(distant.into_boxed_slice());
        let result = evaluate(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 2, 1),
            &context,
        )?
        .map_err(|_| "the distant NaN poisoned the requested point")?;
        assert_eq!(result.request_id, REQUEST_ID);
        assert_eq!(result.epoch, EPOCH);
        assert_eq!(result.frame, FRAME);
        assert_eq!(result.revision, REVISION);
        assert_eq!(result.column, 2);
        assert_eq!(result.row, 1);
        assert_rgb_eq(&result, [60.0f32, 120.0, 18.0])?;
        Ok(())
    }

    #[test]
    fn a_stride_of_4_samples_per_pixel_shifts_every_read() -> Result<(), &'static str> {
        // A context that wrongly carries 4 entries per pixel: the exact
        // length check refuses it as a shape mismatch rather than
        // silently reading shifted pixels.
        let mut context = visible_context();
        let strided: Vec<Stored> = fixture()
            .into_iter()
            .enumerate()
            .flat_map(|(index, sample)| {
                if index % 3 == 2 {
                    vec![sample, Stored(0.0)]
                } else {
                    vec![sample]
                }
            })
            .collect();
        context.samples = Box::leak(strided.into_boxed_slice());
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0);
        assert_eq!(evaluate(good, &context)?, Err(PointRefusal::SampleShape));
        Ok(())
    }

    #[test]
    fn zero_or_mismatching_dimensions_refuse_21() -> Result<(), &'static str> {
        let good = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0);
        let mut zero_width = visible_context();
        zero_width.width = 0;
        assert_eq!(evaluate(good, &zero_width)?, Err(PointRefusal::SampleShape));
        let mut zero_height = visible_context();
        zero_height.height = 0;
        let zero_wire = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0);
        assert_eq!(
            evaluate(zero_wire, &zero_height)?,
            Err(PointRefusal::SampleShape)
        );
        // 4x2 pixels against 3x2's 18 samples is not the checked length.
        let mut wider = visible_context();
        wider.width = 4;
        let wider_wire = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0);
        assert_eq!(
            evaluate(wider_wire, &wider)?,
            Err(PointRefusal::SampleShape)
        );
        Ok(())
    }

    #[test]
    fn a_region_record_is_an_explicit_unsupported_internal_type() -> Result<(), &'static str> {
        // A valid 2-corner rectangle on the wire, parsed by the ACTUAL
        // parser, passed to the point-specific evaluator. It refuses
        // the record's type; it does not accept or implement it.
        let mut region = Vec::new();
        region.extend_from_slice(&2u16.to_le_bytes());
        region.extend_from_slice(&QUERY_VIEWPORT.to_le_bytes());
        region.extend_from_slice(&64u32.to_le_bytes());
        region.extend_from_slice(&REQUEST_ID.to_le_bytes());
        region.extend_from_slice(&EPOCH.to_le_bytes());
        region.extend_from_slice(&FRAME.to_le_bytes());
        region.extend_from_slice(&REVISION.to_le_bytes());
        region.extend_from_slice(&1u32.to_le_bytes());
        region.extend_from_slice(&2u32.to_le_bytes());
        region.extend_from_slice(&(-0.5f64).to_le_bytes());
        region.extend_from_slice(&(-0.5f64).to_le_bytes());
        region.extend_from_slice(&1.5f64.to_le_bytes());
        region.extend_from_slice(&0.5f64.to_le_bytes());
        let packet = parse_query_packet(region).map_err(|_| "the region packet refused")?;
        let record = packet.record(0).ok_or("the region record is missing")?;
        let context = visible_context();
        assert_eq!(
            evaluate_point(&record, &context),
            Err(PointRefusal::RegionUnsupported)
        );
        Ok(())
    }

    /// The exact oracle literals for the first two cells, per channel:
    /// (mean, sd, min, max) from
    /// `/private/tmp/S48-F241-readout-statistics-oracle.json`.
    const ORACLE: [(f64, f64, f64, f64); 3] = [
        (15.0, 5.0, 10.0, 20.0),
        (30.0, 10.0, 20.0, 40.0),
        (148.25, 151.75, -3.5, 300.0),
    ];

    /// Assert a successful region row's statistics against the oracle,
    /// at the row's explicit start offset.
    fn assert_oracle_row(bytes: &[u8], base: usize, area: f64) -> Result<(), &'static str> {
        if u32_at(bytes, base + 16)? != 1 {
            return Err("ok is not true");
        }
        if u32_at(bytes, base + 20)? != 0 {
            return Err("the success code is not zero");
        }
        if u32_at(bytes, base + 40)? != 2 {
            return Err("the count is not 2");
        }
        if u32_at(bytes, base + 44)? != 0 {
            return Err("paddingExcluded is not exactly 0");
        }
        assert_f64_eq(f64_at(bytes, base + 48)?, area, "the area differs")?;
        for (channel, (mean, sd, min, max)) in ORACLE.iter().enumerate() {
            let stats_base = base + 56 + channel * 32;
            assert_f64_eq(f64_at(bytes, stats_base)?, *mean, "the mean differs")?;
            assert_f64_eq(f64_at(bytes, stats_base + 8)?, *sd, "the sd differs")?;
            assert_f64_eq(f64_at(bytes, stats_base + 16)?, *min, "the min differs")?;
            assert_f64_eq(f64_at(bytes, stats_base + 24)?, *max, "the max differs")?;
        }
        Ok(())
    }

    #[test]
    fn the_oracle_rectangle_selects_the_first_two_cells() -> Result<(), &'static str> {
        let bytes = run_entry(vec![region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(-0.5, -0.5), (1.5, 0.5)],
        )])?;
        let (version, global, count) = prefix(&bytes)?;
        assert_eq!(version, 1);
        assert_eq!(global, 0);
        assert_eq!(count, 1);
        assert_eq!(bytes.len(), 164);
        assert_oracle_row(&bytes, 12, 2.0)?;
        Ok(())
    }

    #[test]
    fn the_oracle_ellipse_includes_boundary_centres() -> Result<(), &'static str> {
        // Centre (0.5, 0), radii (0.5, 0.5): the sample centres (0,0) and
        // (1,0) sit exactly on the rim, and boundaries are inclusive.
        let bytes = run_entry(vec![region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(0.5, 0.0), (0.5, 0.5)],
        )])?;
        assert_eq!(prefix(&bytes)?.2, 1);
        assert_oracle_row(&bytes, 12, core::f64::consts::PI / 4.0)?;
        Ok(())
    }

    #[test]
    fn the_oracle_triangle_selects_the_same_cells() -> Result<(), &'static str> {
        // (-0.5,-0.5), (1.5,-0.5), (0.5,0.5): area 1, the same two cells.
        let bytes = run_entry(vec![region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_POLYGON,
            &[(-0.5, -0.5), (1.5, -0.5), (0.5, 0.5)],
        )])?;
        assert_eq!(prefix(&bytes)?.2, 1);
        assert_oracle_row(&bytes, 12, 1.0)?;
        Ok(())
    }

    #[test]
    fn a_partly_outside_rectangle_keeps_its_full_drawn_area() -> Result<(), &'static str> {
        // (-1,-1)..(1,0.5): clipped to columns 0..=1, row 0, so 2 cells,
        // while the area stays the FULL drawn 3 px^2, not a count.
        let bytes = run_entry(vec![region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(-1.0, -1.0), (1.0, 0.5)],
        )])?;
        assert_oracle_row(&bytes, 12, 3.0)?;
        Ok(())
    }

    #[test]
    fn a_zero_height_rectangle_keeps_its_boundary_cells() -> Result<(), &'static str> {
        // (0,0)..(1,0): area 0, yet the two centres on the edge belong.
        let bytes = run_entry(vec![region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(0.0, 0.0), (1.0, 0.0)],
        )])?;
        assert_oracle_row(&bytes, 12, 0.0)?;
        Ok(())
    }

    /// The refusal code of one row, at its explicit start offset.
    fn row_code(bytes: &[u8], row_start: usize) -> Result<u32, &'static str> {
        u32_at(bytes, row_start + 20)
    }

    /// The ok flag of one row, at its explicit start offset.
    fn row_ok(bytes: &[u8], row_start: usize) -> Result<u32, &'static str> {
        u32_at(bytes, row_start + 16)
    }

    /// A refusal row's byte size, and a successful region row's.
    const REFUSAL_ROW: usize = 40;
    const REGION_SUCCESS_ROW: usize = 152;
    /// A successful point row's byte size: common 40 plus column, row
    /// and the three f32 samples.
    const POINT_SUCCESS_ROW: usize = 60;

    #[test]
    fn lifecycle_refusals_serialize_their_codes_per_row() -> Result<(), &'static str> {
        // A released context refuses BOTH records with 17.
        let mut released = visible_context();
        released.released = true;
        let input = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(input, &released, None);
        assert_eq!(prefix(&bytes)?, (1, 0, 2));
        assert_eq!(bytes.len(), 92);
        assert_eq!(row_ok(&bytes, 12)?, 0);
        assert_eq!(row_code(&bytes, 12)?, 17);
        assert_eq!(row_code(&bytes, 12 + REFUSAL_ROW)?, 17);
        Ok(())
    }

    /// A one-sample-per-pixel commit shape, the MONOCHROME2 video frame
    /// the mpeg2 build's luma landing writes, slice D: the engine is
    /// three-channel only, so readValue and regionStatistics are both
    /// refused per row by the QueryUnavailable code, read through the
    /// catalogue and never a literal.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_one_sample_per_pixel_commit_shape_refuses_both_kinds_as_query_unavailable()
    -> Result<(), &'static str> {
        let mut mono = visible_context();
        // Two by two, one stored sample per pixel, row-major: the studio
        // levels the identity fixture codes.
        mono.width = 2;
        mono.height = 2;
        mono.samples = Box::leak(Box::new(
            [16.0f32, 89.0, 162.0, 235.0]
                .into_iter()
                .map(Stored)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ));
        let input = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(input, &mono, None);
        let unavailable = VideoRefusal::QueryUnavailable.code();
        assert_eq!(prefix(&bytes)?, (1, 0, 2));
        assert_eq!(row_ok(&bytes, 12)?, 0);
        assert_eq!(row_code(&bytes, 12)?, unavailable);
        assert_eq!(row_code(&bytes, 12 + REFUSAL_ROW)?, unavailable);
        Ok(())
    }

    /// Slice D, S2: the named Monochrome refusal is pinned by variant at
    /// the engine level, because the generic SampleShape refusal shares
    /// its wire code 21 and a code assertion cannot tell the two apart. A
    /// one-sample context refuses the point and the region with the
    /// `Monochrome` variant, a two-sample context and a context shorter
    /// than one sample per pixel with the generic `SampleShape`, so
    /// deleting the one-sample check in `validate_frame` cannot stay
    /// green, and neither can admitting a shorter buffer as monochrome.
    /// The exact sentence lives in the module and variant docs, and this
    /// test is its executable form.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_one_sample_context_refuses_by_the_monochrome_variant_and_a_two_sample_one_by_sample_shape()
    -> Result<(), &'static str> {
        use super::RegionStop;
        use super::evaluate_region;
        use ocelli_core::{Index, Pt};
        let mut mono = visible_context();
        // Two by two, one stored sample per pixel, row-major: the studio
        // levels the identity fixture codes.
        mono.width = 2;
        mono.height = 2;
        mono.samples = Box::leak(Box::new(
            [16.0f32, 89.0, 162.0, 235.0]
                .into_iter()
                .map(Stored)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ));
        let point_packet = parse_query_packet(point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0))
            .map_err(|_| "the point record parses")?;
        let point = point_packet
            .record(0)
            .ok_or("the packet holds its one point record")?;
        assert_eq!(
            evaluate_point(&point, &mono),
            Err(PointRefusal::Monochrome),
            "the one-sample context is refused by the named Monochrome variant"
        );
        let region_packet = parse_query_packet(region_wire(
            REQUEST_ID + 1,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(-0.5, -0.5), (1.5, 0.5)],
        ))
        .map_err(|_| "the region record parses")?;
        let region = region_packet
            .record(0)
            .ok_or("the packet holds its one region record")?;
        let mut points: Vec<Pt<Index>> = Vec::new();
        let mut edges: Vec<(Pt<Index>, Pt<Index>)> = Vec::new();
        let mut mask = Vec::new();
        assert_eq!(
            evaluate_region(&region, &mono, &mut points, &mut edges, &mut mask, 0, None),
            Err(RegionStop::Monochrome),
            "the one-sample context is refused by the named region Monochrome variant"
        );
        // Two stored samples per pixel: a wrong shape that is not a
        // MONOCHROME2 video's Y plane, refused by the generic variant the
        // wire code 21 is shared with.
        let mut doubled = visible_context();
        doubled.width = 2;
        doubled.height = 2;
        doubled.samples = Box::leak(Box::new(
            [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]
                .into_iter()
                .map(Stored)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ));
        assert_eq!(
            evaluate_point(&point, &doubled),
            Err(PointRefusal::SampleShape),
            "the two-sample context is refused by the generic SampleShape variant"
        );
        assert_eq!(
            evaluate_region(
                &region,
                &doubled,
                &mut points,
                &mut edges,
                &mut mask,
                0,
                None
            ),
            Err(RegionStop::SampleShape),
            "the two-sample context is refused by the generic region SampleShape variant"
        );
        // Three stored samples against four pixels: shorter than one
        // sample per pixel, so not a MONOCHROME2 video's Y plane either,
        // refused by the generic variant and not by the named one.
        let mut short = visible_context();
        short.width = 2;
        short.height = 2;
        short.samples = Box::leak(Box::new(
            [1.0f32, 2.0, 3.0]
                .into_iter()
                .map(Stored)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ));
        assert_eq!(
            evaluate_point(&point, &short),
            Err(PointRefusal::SampleShape),
            "the below-one-sample context is refused by the generic SampleShape variant"
        );
        assert_eq!(
            evaluate_region(
                &region,
                &short,
                &mut points,
                &mut edges,
                &mut mask,
                0,
                None
            ),
            Err(RegionStop::SampleShape),
            "the below-one-sample context is refused by the generic region SampleShape variant"
        );
        Ok(())
    }

    #[test]
    fn a_stale_epoch_refuses_16_and_a_missing_frame_refuses_21() -> Result<(), &'static str> {
        let stale = [
            point_wire(REQUEST_ID, EPOCH + 1, FRAME, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH + 1,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(stale, &visible_context(), None);
        assert_eq!(row_code(&bytes, 12)?, 16);
        assert_eq!(row_code(&bytes, 12 + REFUSAL_ROW)?, 16);
        let missing_frame = [
            point_wire(REQUEST_ID, EPOCH, FRAME + 1, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME + 1,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(missing_frame, &visible_context(), None);
        assert_eq!(row_code(&bytes, 12)?, 21);
        assert_eq!(row_code(&bytes, 12 + REFUSAL_ROW)?, 21);
        Ok(())
    }

    #[test]
    fn a_short_sample_buffer_refuses_21_without_reading_pixels() -> Result<(), &'static str> {
        let mut short = visible_context();
        let mut shorter = fixture();
        shorter.pop();
        short.samples = Box::leak(shorter.into_boxed_slice());
        let input = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(input, &short, None);
        assert_eq!(row_code(&bytes, 12)?, 21);
        assert_eq!(row_code(&bytes, 12 + REFUSAL_ROW)?, 21);
        Ok(())
    }

    #[test]
    fn point_and_region_keep_independent_outcomes() -> Result<(), &'static str> {
        // The point asks for a column outside the grid (22) while the
        // region succeeds: each valid record keeps its own result even
        // when the other's numeric request fails, in wire order.
        let input = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 9, 9),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(input, &visible_context(), None);
        assert_eq!(prefix(&bytes)?, (1, 0, 2));
        assert_eq!(row_code(&bytes, 12)?, 22);
        assert_oracle_row(&bytes, 12 + REFUSAL_ROW, 2.0)?;
        // Reversed: the point succeeds and the empty region refuses 22.
        let reversed = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(10.0, 10.0), (11.0, 11.0)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(reversed, &visible_context(), None);
        assert_eq!(row_ok(&bytes, 12)?, 1);
        assert_eq!(row_code(&bytes, 12 + POINT_SUCCESS_ROW)?, 22);
        Ok(())
    }

    #[test]
    fn an_unselected_nonfinite_sample_cannot_poison_the_region() -> Result<(), &'static str> {
        // Cell (2,1) turns NaN; it is outside every fixture region, so
        // the rectangle still succeeds with exact oracle statistics and
        // the distant point at (2,1) refuses 22 on its own.
        let mut poisoned = fixture();
        for slot in poisoned.iter_mut().skip(15) {
            *slot = Stored(f32::NAN);
        }
        let mut context = visible_context();
        context.samples = Box::leak(poisoned.into_boxed_slice());
        let input = [
            region_wire(
                REQUEST_ID,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
            point_wire(REQUEST_ID + 1, EPOCH, FRAME, REVISION, 2, 1),
        ]
        .concat();
        let bytes = evaluate_query(input, &context, None);
        assert_oracle_row(&bytes, 12, 2.0)?;
        assert_eq!(row_code(&bytes, 12 + REGION_SUCCESS_ROW)?, 22);
        Ok(())
    }

    #[test]
    fn an_included_nonfinite_sample_refuses_the_whole_region() -> Result<(), &'static str> {
        // Cell (1,0)'s blue sample turns NaN. The rectangle includes that
        // cell, so the whole region refuses 22, while the point at the
        // still-finite (0,0) keeps its own success.
        let mut poisoned = fixture();
        if let Some(cell) = poisoned.get_mut(5) {
            *cell = Stored(f32::NAN);
        }
        let mut context = visible_context();
        context.samples = Box::leak(poisoned.into_boxed_slice());
        let input = [
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0),
            region_wire(
                REQUEST_ID + 1,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
        ]
        .concat();
        let bytes = evaluate_query(input, &context, None);
        assert_eq!(row_ok(&bytes, 12)?, 1);
        assert_eq!(row_code(&bytes, 12 + POINT_SUCCESS_ROW)?, 22);
        Ok(())
    }

    #[test]
    fn wire_order_and_high_safe_ids_are_preserved_in_the_rows() -> Result<(), &'static str> {
        // Region first, point second, ids and revision at 2^53-1: the
        // rows follow wire order and the full u64 values echo exactly,
        // never truncated to u32.
        let high = SAFE_MAX;
        let input = [
            region_wire(
                high,
                EPOCH,
                FRAME,
                high,
                SHAPE_RECTANGLE,
                &[(-0.5, -0.5), (1.5, 0.5)],
            ),
            point_wire(high - 1, EPOCH, FRAME, high, 2, 1),
        ]
        .concat();
        let bytes = evaluate_query(input, &visible_context(), None);
        assert_eq!(bytes.len(), 12 + REGION_SUCCESS_ROW + POINT_SUCCESS_ROW);
        // Row 0: the region, kind 2, id 2^53-1.
        assert_eq!(u16_at(&bytes, 12)?, 2);
        assert_eq!(u64_at(&bytes, 12 + 8)?, high);
        assert_eq!(u64_at(&bytes, 12 + 32)?, high);
        assert_oracle_row(&bytes, 12, 2.0)?;
        // Row 1: the point, kind 1, id 2^53-1 - 1, same target tuple.
        let point_row = 12 + REGION_SUCCESS_ROW;
        assert_eq!(u16_at(&bytes, point_row)?, 1);
        assert_eq!(u64_at(&bytes, point_row + 8)?, high - 1);
        assert_eq!(u64_at(&bytes, point_row + 32)?, high);
        if u32_at(&bytes, point_row + 16)? != 1 {
            return Err("the point row is not ok");
        }
        Ok(())
    }

    #[test]
    fn a_point_through_the_entry_serializes_its_exact_rgb() -> Result<(), &'static str> {
        // The whole-RGB point semantics ride the entry unchanged: row 60
        // bytes, column/row echoed, and the three f32 samples compared
        // by bit pattern, 300 and -3.5 retained unclamped.
        let bytes = run_entry(vec![point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 0, 0)])?;
        assert_eq!(prefix(&bytes)?, (1, 0, 1));
        assert_eq!(bytes.len(), 12 + POINT_SUCCESS_ROW);
        let row = 12;
        assert_eq!(u16_at(&bytes, row)?, 1);
        assert_eq!(u32_at(&bytes, row + 40)?, 0);
        assert_eq!(u32_at(&bytes, row + 44)?, 0);
        if f32_at(&bytes, row + 48)?.to_bits() != 10.0_f32.to_bits() {
            return Err("the red sample is not exactly 10.0");
        }
        if f32_at(&bytes, row + 52)?.to_bits() != 20.0_f32.to_bits() {
            return Err("the green sample is not exactly 20.0");
        }
        if f32_at(&bytes, row + 56)?.to_bits() != 300.0_f32.to_bits() {
            return Err("the blue sample is not exactly 300.0");
        }
        Ok(())
    }

    #[test]
    fn malformed_and_empty_inputs_produce_global_refusals() -> Result<(), &'static str> {
        // An empty packet parses to zero records: an invalid, empty
        // numeric query. Global nonzero, no rows.
        let bytes = evaluate_query(Vec::new(), &visible_context(), None);
        assert_eq!(prefix(&bytes)?, (1, 22, 0));
        assert_eq!(bytes.len(), 12);
        // A truncated record: the parser refuses, same global shape.
        let truncated = point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0)
            .into_iter()
            .take(30)
            .collect::<Vec<u8>>();
        let bytes = evaluate_query(truncated, &visible_context(), None);
        assert_eq!(prefix(&bytes)?, (1, 22, 0));
        assert_eq!(bytes.len(), 12);
        // Over the 65,536-byte ceiling: refused before any geometry.
        let oversized = vec![0u8; 65_537];
        let bytes = evaluate_query(oversized, &visible_context(), None);
        assert_eq!(prefix(&bytes)?, (1, 22, 0));
        assert_eq!(bytes.len(), 12);
        Ok(())
    }

    #[test]
    fn an_injected_result_failure_returns_an_empty_vec() -> Result<(), &'static str> {
        // The INJECTED seam, private to this module and honestly named:
        // when even the funded 224-byte result reservation fails, the
        // entry returns an empty Vec with no error buffer. This is a
        // parameterized seam, not an allocator experiment or an OOM
        // measurement.
        let bytes = evaluate_query(
            point_wire(REQUEST_ID, EPOCH, FRAME, REVISION, 1, 0),
            &visible_context(),
            Some(InjectedFailure::Result),
        );
        assert!(bytes.is_empty());
        Ok(())
    }

    #[test]
    fn injected_phase_failures_abort_into_a_global_24() -> Result<(), &'static str> {
        // Each geometry phase's injected reservation failure aborts the
        // whole call: the funded buffer serializes global code 24 with
        // no rows, and no partial per-record data escapes.
        let region = region_wire(
            REQUEST_ID,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_POLYGON,
            &[(-0.5, -0.5), (1.5, -0.5), (0.5, 0.5)],
        );
        let points = evaluate_query(
            region.clone(),
            &visible_context(),
            Some(InjectedFailure::Points),
        );
        assert_eq!(prefix(&points)?, (1, 24, 0));
        assert_eq!(points.len(), 12);
        let edges = evaluate_query(
            region.clone(),
            &visible_context(),
            Some(InjectedFailure::Edges),
        );
        assert_eq!(prefix(&edges)?, (1, 24, 0));
        assert_eq!(edges.len(), 12);
        let mask = evaluate_query(region, &visible_context(), Some(InjectedFailure::Mask));
        assert_eq!(prefix(&mask)?, (1, 24, 0));
        assert_eq!(mask.len(), 12);
        Ok(())
    }

    #[test]
    fn polygon_candidate_work_over_2_pow_28_refuses_23() -> Result<(), &'static str> {
        // A 2350x2350 grid is inside the converted-pixel cap, and a
        // 50-vertex strip covering it gives 5,522,500 candidates times
        // 50 vertices, above the 2^28 work bound. The refusal happens
        // before any membership bitset is reserved.
        let side = 2350_usize;
        let cycle = [0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let samples = (0..side * side * 3)
            .map(|index| Stored(*cycle.get(index % 7).unwrap_or(&0.0)))
            .collect::<Vec<Stored>>();
        let mut context = visible_context();
        context.width = u32::try_from(side).map_err(|_| "side exceeds u32")?;
        context.height = u32::try_from(side).map_err(|_| "side exceeds u32")?;
        context.samples = Box::leak(samples.into_boxed_slice());
        let mut pairs = Vec::new();
        for index in 0..25_u32 {
            pairs.push((f64::from(index) * 100.0, 0.0));
        }
        for index in 0..25_u32 {
            pairs.push((f64::from(24 - index) * 100.0, 2400.0));
        }
        let bytes = evaluate_query(
            region_wire(REQUEST_ID, EPOCH, FRAME, REVISION, SHAPE_POLYGON, &pairs),
            &context,
            None,
        );
        assert_eq!(prefix(&bytes)?, (1, 0, 1));
        assert_eq!(bytes.len(), 12 + REFUSAL_ROW);
        assert_eq!(row_code(&bytes, 12)?, 23);
        Ok(())
    }

    #[test]
    fn a_maximum_polygon_fits_the_mask_phase_only_when_edges_drop() -> Result<(), &'static str> {
        // 4,000 vertices on a convex circle (bounds columns and rows
        // 2..=18, far under the 2^28 work bound) inside a 2200x2100
        // grid: 4,620,000 pixels, a 577,500-byte mask, and edge-phase
        // payload 64,040 + 96,000 + 192,000 + 224 = 352,264. With the
        // edges really DROPPED, the mask phase charges 160,264 +
        // 577,500 = 737,764, inside the 920,032 native bound, so the
        // query succeeds. If the edge allocation were merely cleared,
        // the charge would be 929,764 and this exact query would
        // refuse 23.
        let width = 2200_usize;
        let height = 2100_usize;
        let cycle = [0.0f32, 1.0, 2.0, 3.0, 4.0];
        let samples = (0..width * height * 3)
            .map(|index| Stored(*cycle.get(index % 5).unwrap_or(&0.0)))
            .collect::<Vec<Stored>>();
        let mut context = visible_context();
        context.width = u32::try_from(width).map_err(|_| "width exceeds u32")?;
        context.height = u32::try_from(height).map_err(|_| "height exceeds u32")?;
        context.samples = Box::leak(samples.into_boxed_slice());
        const VERTICES: u32 = 4_000;
        let mut pairs = Vec::new();
        for index in 0..VERTICES {
            let angle = core::f64::consts::TAU * f64::from(index) / f64::from(VERTICES);
            pairs.push((10.0 + 8.0 * angle.cos(), 10.0 + 8.0 * angle.sin()));
        }
        let bytes = evaluate_query(
            region_wire(REQUEST_ID, EPOCH, FRAME, REVISION, SHAPE_POLYGON, &pairs),
            &context,
            None,
        );
        assert_eq!(prefix(&bytes)?, (1, 0, 1));
        assert_eq!(bytes.len(), 12 + REGION_SUCCESS_ROW);
        assert_eq!(row_ok(&bytes, 12)?, 1);
        let count = u32_at(&bytes, 12 + 40)?;
        if count == 0 {
            return Err("the circle selected no samples");
        }
        Ok(())
    }

    /// The LE u16 at `at`, panic-free.
    fn u16_at(bytes: &[u8], at: usize) -> Result<u16, &'static str> {
        let slot = bytes.get(at..at + 2).ok_or("the readback is short")?;
        let mut raw = [0u8; 2];
        raw.copy_from_slice(slot);
        Ok(u16::from_le_bytes(raw))
    }

    /// An independent reply walker. It reads a success envelope's rows
    /// using ONLY each row header's declared payloadLength to advance,
    /// exactly as a sequential consumer would, and requires the walk
    /// to land exactly on the end of the readback. It returns each
    /// row's kind, declared payloadLength and ok flag.
    fn walk_declared_rows(bytes: &[u8]) -> Result<Vec<(u16, u32, u32)>, &'static str> {
        let (version, global, count) = prefix(bytes)?;
        if version != 1 {
            return Err("the readback version is not 1");
        }
        if global != 0 {
            return Err("the envelope is not a success envelope");
        }
        let mut at = super::READBACK_PREFIX_BYTES;
        let mut rows = Vec::new();
        for _ in 0..count {
            let kind = u16_at(bytes, at)?;
            let payload = u32_at(bytes, at + 4)?;
            let step = usize::try_from(payload)
                .ok()
                .and_then(|payload| payload.checked_add(8))
                .ok_or("the declared payload length overflows the walk")?;
            rows.push((kind, payload, ok_at(bytes, at)?));
            at = at.checked_add(step).ok_or("the walk offset overflows")?;
        }
        if at != bytes.len() {
            return Err("the declared payload lengths do not reach exact end");
        }
        Ok(rows)
    }

    /// The ok flag of one row at its explicit start offset.
    fn ok_at(bytes: &[u8], at: usize) -> Result<u32, &'static str> {
        u32_at(bytes, at + 16)
    }

    #[test]
    fn declared_row_payload_lengths_walk_both_wire_orders_to_exact_end() -> Result<(), &'static str>
    {
        // Every packet here is the legal maximum of two records, one of
        // each kind, with distinct request ids on a shared target tuple.
        // The point wire carries id 1 and the region wire id 2.
        // Success and success, point first: headers 52 then 144.
        let bytes = run_entry(vec![
            point_wire(1, EPOCH, FRAME, REVISION, 0, 1),
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(1.5, -0.5), (2.5, 1.5)],
            ),
        ])?;
        assert_eq!(bytes.len(), 12 + POINT_SUCCESS_ROW + REGION_SUCCESS_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(1, 52, 1), (2, 144, 1)] {
            return Err("the point-then-region success headers are not (1,52)/(2,144)");
        }
        // Success and success, region first: the same literals in the
        // other wire order.
        let bytes = run_entry(vec![
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(1.5, -0.5), (2.5, 1.5)],
            ),
            point_wire(1, EPOCH, FRAME, REVISION, 0, 1),
        ])?;
        assert_eq!(bytes.len(), 12 + REGION_SUCCESS_ROW + POINT_SUCCESS_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(2, 144, 1), (1, 52, 1)] {
            return Err("the region-then-point success headers are not (2,144)/(1,52)");
        }
        // Region success with an out-of-grid point refusal, region
        // first: 144 then 32, never the inputs' 64 and 32.
        let bytes = run_entry(vec![
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(1.5, -0.5), (2.5, 1.5)],
            ),
            point_wire(1, EPOCH, FRAME, REVISION, 99, 99),
        ])?;
        assert_eq!(bytes.len(), 12 + REGION_SUCCESS_ROW + REFUSAL_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(2, 144, 1), (1, 32, 0)] {
            return Err("the region-success point-refusal headers are not (2,144)/(1,32)");
        }
        // The same pair, point first: 32 then 144, and the walk still
        // reaches exact end.
        let bytes = run_entry(vec![
            point_wire(1, EPOCH, FRAME, REVISION, 99, 99),
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(1.5, -0.5), (2.5, 1.5)],
            ),
        ])?;
        assert_eq!(bytes.len(), 12 + REFUSAL_ROW + REGION_SUCCESS_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(1, 32, 0), (2, 144, 1)] {
            return Err("the point-refusal region-success headers are not (1,32)/(2,144)");
        }
        // Point success with an empty-selection region refusal, point
        // first: the rectangle lies wholly outside the frame, so the
        // region refuses with an empty membership. Headers 52 then 32.
        let bytes = run_entry(vec![
            point_wire(1, EPOCH, FRAME, REVISION, 0, 1),
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(10.0, 10.0), (11.0, 11.0)],
            ),
        ])?;
        assert_eq!(bytes.len(), 12 + POINT_SUCCESS_ROW + REFUSAL_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(1, 52, 1), (2, 32, 0)] {
            return Err("the point-success region-refusal headers are not (1,52)/(2,32)");
        }
        // The same pair, region first: 32 then 52.
        let bytes = run_entry(vec![
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(10.0, 10.0), (11.0, 11.0)],
            ),
            point_wire(1, EPOCH, FRAME, REVISION, 0, 1),
        ])?;
        assert_eq!(bytes.len(), 12 + REFUSAL_ROW + POINT_SUCCESS_ROW);
        let rows = walk_declared_rows(&bytes)?;
        if rows != vec![(2, 32, 0), (1, 52, 1)] {
            return Err("the region-refusal point-success headers are not (2,32)/(1,52)");
        }
        Ok(())
    }

    #[test]
    fn a_last_column_rectangle_pairs_its_channel_stats_with_a_point_row() -> Result<(), &'static str>
    {
        // The rectangle (1.5,-0.5)..(2.5,1.5) selects the last column,
        // flat pixels 2 and 5, area 2 and count 2. Hand-computed
        // channel statistics over the raw f32 samples: R[30,60]
        // 45/15/30/60, G[60,120] 90/30/60/120, B[9,18] 13.5/4.5/9/18.
        // Paired region-first with the point (0,1), whose exact rgb
        // triple is [40,80,12], so the declared lengths must place the
        // point row after the region's 152 bytes and reach exact end.
        let bytes = run_entry(vec![
            region_wire(
                2,
                EPOCH,
                FRAME,
                REVISION,
                SHAPE_RECTANGLE,
                &[(1.5, -0.5), (2.5, 1.5)],
            ),
            point_wire(1, EPOCH, FRAME, REVISION, 0, 1),
        ])?;
        assert_eq!(bytes.len(), 12 + REGION_SUCCESS_ROW + POINT_SUCCESS_ROW);
        let region_row = 12;
        if u32_at(&bytes, region_row + 16)? != 1 {
            return Err("the region row is not ok");
        }
        if u32_at(&bytes, region_row + 40)? != 2 {
            return Err("the count is not 2");
        }
        if u32_at(&bytes, region_row + 44)? != 0 {
            return Err("paddingExcluded is not exactly 0");
        }
        assert_f64_eq(f64_at(&bytes, region_row + 48)?, 2.0, "the area differs")?;
        let channels = [
            (45.0, 15.0, 30.0, 60.0),
            (90.0, 30.0, 60.0, 120.0),
            (13.5, 4.5, 9.0, 18.0),
        ];
        for (channel, (mean, sd, min, max)) in channels.iter().enumerate() {
            let stats_base = region_row + 56 + channel * 32;
            assert_f64_eq(f64_at(&bytes, stats_base)?, *mean, "the mean differs")?;
            assert_f64_eq(f64_at(&bytes, stats_base + 8)?, *sd, "the sd differs")?;
            assert_f64_eq(f64_at(&bytes, stats_base + 16)?, *min, "the min differs")?;
            assert_f64_eq(f64_at(&bytes, stats_base + 24)?, *max, "the max differs")?;
        }
        let point_row = 12 + REGION_SUCCESS_ROW;
        if u32_at(&bytes, point_row + 16)? != 1 {
            return Err("the point row is not ok");
        }
        if u32_at(&bytes, point_row + 40)? != 0 {
            return Err("the point column is not 0");
        }
        if u32_at(&bytes, point_row + 44)? != 1 {
            return Err("the point row index is not 1");
        }
        if f32_at(&bytes, point_row + 48)?.to_bits() != 40.0_f32.to_bits() {
            return Err("the red sample is not exactly 40.0");
        }
        if f32_at(&bytes, point_row + 52)?.to_bits() != 80.0_f32.to_bits() {
            return Err("the green sample is not exactly 80.0");
        }
        if f32_at(&bytes, point_row + 56)?.to_bits() != 12.0_f32.to_bits() {
            return Err("the blue sample is not exactly 12.0");
        }
        let rows = walk_declared_rows(&bytes)?;
        if rows.len() != 2 {
            return Err("the walk did not visit two rows");
        }
        Ok(())
    }
}
