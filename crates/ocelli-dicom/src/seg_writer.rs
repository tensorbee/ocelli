//! Explicit VR Little Endian BINARY Segmentation Storage.
//!
//! The snapshot borrows the admitted label grids. The encoder counts into a
//! bounded sink, reserves the final output once and streams one continuous
//! native Pixel Data value into it (PS3.5 §8.2). Its plan, returned summaries
//! and output all debit the caller's available workspace.

use std::fmt::{self, Write as _};
use std::io::{self, Write as _};
use std::num::NonZeroU32;
use std::time::{SystemTime, UNIX_EPOCH};

use dicom_core::{DataElementHeader, Length, Tag, VR};
use dicom_encoding::encode::{Encode, explicit_le::ExplicitVRLittleEndianEncoder};
use ocelli_pixel::image_plane::ImagePlane;
use thiserror::Error;

use crate::{FrameGeometry, is_valid_uid};

const SEG_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.66.4";
const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";

/// Borrowed working labelmap and the source identity used for derivation.
pub struct BinarySegExport<'a> {
    pub study_instance_uid: &'a str,
    pub source_series_instance_uid: &'a str,
    pub sop_instance_uid: &'a str,
    pub series_instance_uid: &'a str,
    pub dimension_organization_uid: &'a str,
    pub content_created_at: SystemTime,
    pub source_lossy: bool,
    pub source_lossy_ratio: Option<&'a str>,
    pub source_lossy_method: Option<&'a str>,
    pub segments: &'a [BinarySegExportSegment<'a>],
    pub frames: &'a [BinarySegExportFrame<'a>],
}

/// Source object, one-based source frame when applicable, and working grid.
pub struct BinarySegExportFrame<'a> {
    pub geometry: &'a FrameGeometry,
    pub frame_of_reference_uid: &'a str,
    pub sop_class_uid: &'a str,
    pub sop_instance_uid: &'a str,
    pub frame_number: Option<NonZeroU32>,
    pub labels: &'a [u16],
}

/// User-visible segment label and the original unsigned PCS colour words.
pub struct BinarySegExportSegment<'a> {
    pub number: u16,
    pub label: &'a str,
    pub cielab: Option<[u16; 3]>,
}

/// Source-bound provenance for one prompted binary segment.
#[derive(Clone, Copy)]
pub struct PromptedSegProvenance<'a> {
    pub annotation: crate::AnnotationProvenance<'a>,
    pub model_sha256: &'a str,
    pub seed: [u32; 3],
    pub end: [u32; 2],
    pub seed_source_uid: &'a str,
    pub propagate: bool,
}

struct PromptedSegContent<'a> {
    model: &'a str,
    version: &'a str,
    operator: &'a str,
    parameters: FixedText<512>,
}

/// Encode a single prompted BINARY segment with source-bound provenance.
///
/// Supply the original inference frames in spatial order. For one-slice
/// prompts, pass a full label grid only for the seed and an empty label slice
/// for each other inference input. Volume prompts require every label grid.
///
/// # Errors
///
/// Rejects malformed or inconsistent provenance and the same invalid or
/// over-budget snapshots as [`write_binary_seg`].
pub fn write_prompted_binary_seg(
    input: &BinarySegExport<'_>,
    provenance: &PromptedSegProvenance<'_>,
    available_bytes: usize,
) -> Result<BinarySegWritten> {
    let content = prompt_content(input, provenance)?;
    write_seg(input, available_bytes, Some(&content))
}

fn prompt_content<'a>(
    input: &BinarySegExport<'_>,
    provenance: &PromptedSegProvenance<'a>,
) -> Result<PromptedSegContent<'a>> {
    let annotation = provenance.annotation;
    let algorithm = annotation.algorithm.ok_or(WriteError::Provenance)?;
    let version = algorithm.version.ok_or(WriteError::Provenance)?;
    let [x0, y0, z] = provenance.seed;
    let [x1, y1] = provenance.end;
    let dimensions = input
        .frames
        .first()
        .ok_or(WriteError::Empty)?
        .geometry
        .plane()
        .dimensions();
    let seed_index = usize::try_from(z).map_err(|_| WriteError::Provenance)?;
    let seed_frame = input.frames.get(seed_index).ok_or(WriteError::Provenance)?;
    if input.segments.len() != 1
        || !matches!(annotation.tool, "Point" | "Box")
        || !prompt_text(algorithm.name)
        || !prompt_text(version)
        || !prompt_text(annotation.operator)
        || annotation.operator.contains('=')
        || annotation.operator.split('^').count() > 5
        || !prompt_text(annotation.engine_version)
        || !annotation
            .engine_version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'+'))
        || provenance.model_sha256.len() != 64
        || !provenance
            .model_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || !is_valid_uid(provenance.seed_source_uid)
        || seed_frame.sop_instance_uid != provenance.seed_source_uid
        || input.frames.iter().enumerate().any(|(index, frame)| {
            frame.labels.is_empty() == (provenance.propagate || index == seed_index)
        })
        || x0 > x1
        || y0 > y1
        || x1 >= dimensions.columns()
        || y1 >= dimensions.rows()
        || (annotation.tool == "Point" && [x0, y0] != [x1, y1])
    {
        return Err(WriteError::Provenance);
    }
    let mut parameters = FixedText::default();
    write!(
        parameters,
        r#"{{"schema":1,"kind":"{}","seed":[{x0},{y0},{z}],"end":[{x1},{y1}],"seedSource":"{}","propagate":{},"engineVersion":"{}","modelSha256":"{}"}}"#,
        annotation.tool,
        provenance.seed_source_uid,
        provenance.propagate,
        annotation.engine_version,
        provenance.model_sha256,
    ).map_err(|_| WriteError::Provenance)?;
    Ok(PromptedSegContent {
        model: algorithm.name,
        version,
        operator: annotation.operator,
        parameters,
    })
}

fn prompt_text(text: &str) -> bool {
    crate::annotation_provenance::valid_new_text(text)
        && text.chars().count() <= 64
        && !text.contains('\\')
}

/// Finished Part 10 object and its segment-number disposition.
#[derive(Debug)]
pub struct BinarySegWritten {
    pub bytes: Vec<u8>,
    pub skipped_segments: Vec<u16>,
    /// Original working number to on-wire number, sorted by working number.
    pub segment_numbers: Vec<(u16, u16)>,
}

/// Typed refusal, without exposing source identifiers or labels.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum BinarySegWriteError {
    #[error("seg-export-budget")]
    Budget,
    #[error("seg-export-empty")]
    Empty,
    #[error("seg-export-missing-colour")]
    MissingColour { skipped_segments: Vec<u16> },
    #[error("seg-export-source-identity")]
    Identity,
    #[error("seg-export-frame-of-reference")]
    FrameOfReference,
    #[error("seg-export-geometry")]
    Geometry,
    #[error("seg-export-segment")]
    Segment,
    #[error("seg-export-source-loss-history")]
    LossHistory,
    #[error("seg-export-content-time")]
    ContentTime,
    #[error("seg-export-provenance")]
    Provenance,
}

type WriteError = BinarySegWriteError;
type Result<T> = std::result::Result<T, WriteError>;

struct SegmentPlan<'a> {
    segment: &'a BinarySegExportSegment<'a>,
    last_frame: Option<usize>,
    output_number: u16,
}

#[derive(Clone, Copy)]
struct Constituent {
    source: usize,
    segment: u16,
    number: u16,
}

struct Plan<'a> {
    segments: Vec<SegmentPlan<'a>>,
    constituents: Vec<Constituent>,
    positions: Vec<usize>,
    references: Vec<usize>,
    frame_of_reference_uid: &'a str,
    rows: u16,
    columns: u16,
    pixel_length: usize,
    shared_orientation: bool,
    shared_measures: bool,
    distinct_parallel_planes: bool,
    skipped_segments: Vec<u16>,
    segment_numbers: Vec<(u16, u16)>,
}

/// Encode the snapshot or return a named refusal before handing off any bytes.
/// `available_bytes` covers all heap allocations the encoder keeps live.
pub fn write_binary_seg(
    input: &BinarySegExport<'_>,
    available_bytes: usize,
) -> Result<BinarySegWritten> {
    write_seg(input, available_bytes, None)
}

fn write_seg(
    input: &BinarySegExport<'_>,
    available_bytes: usize,
    prompted: Option<&PromptedSegContent<'_>>,
) -> Result<BinarySegWritten> {
    validate_identity(input)?;
    validate_loss_history(input)?;
    let (date, time) = content_time(input.content_created_at)?;
    let mut budget = available_bytes;
    let plan = plan(input, &mut budget, prompted.is_some())?;
    let mut size = Sink::measure(budget);
    encode(input, &plan, &date, &time, prompted, &mut size)?;
    let bytes = reserve(&mut budget, size.length)?;
    let mut output = Sink {
        bytes: Some(bytes),
        length: 0,
        limit: size.length,
    };
    encode(input, &plan, &date, &time, prompted, &mut output)?;
    let bytes = output.bytes.ok_or(WriteError::Budget)?;
    if bytes.len() != size.length {
        return Err(WriteError::Budget);
    }
    Ok(BinarySegWritten {
        bytes,
        skipped_segments: plan.skipped_segments,
        segment_numbers: plan.segment_numbers,
    })
}

fn validate_identity(input: &BinarySegExport<'_>) -> Result<()> {
    let uids = [
        input.study_instance_uid,
        input.source_series_instance_uid,
        input.sop_instance_uid,
        input.series_instance_uid,
        input.dimension_organization_uid,
    ];
    for (index, value) in uids.iter().enumerate() {
        if !is_valid_uid(value) || uids.iter().take(index).any(|other| other == value) {
            return Err(WriteError::Identity);
        }
    }
    Ok(())
}

fn validate_loss_history(input: &BinarySegExport<'_>) -> Result<()> {
    if !input.source_lossy
        && (input.source_lossy_ratio.is_some() || input.source_lossy_method.is_some())
    {
        return Err(WriteError::LossHistory);
    }
    if input.source_lossy_ratio.is_some_and(|text| {
        text.split('\\').any(|value| {
            value.len() > 16
                || !value.bytes().all(|byte| {
                    byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'E' | b'e' | b' ')
                })
                || value
                    .trim()
                    .parse::<f64>()
                    .map_or(true, |n| !n.is_finite() || n <= 0.0)
        })
    }) || input.source_lossy_method.is_some_and(|text| {
        text.split('\\').any(|value| {
            value.trim().is_empty()
                || value.len() > 16
                || !value
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_' || c == b' ')
        })
    }) {
        return Err(WriteError::LossHistory);
    }
    if let (Some(ratio), Some(method)) = (input.source_lossy_ratio, input.source_lossy_method)
        && ratio.split('\\').count() != method.split('\\').count()
    {
        return Err(WriteError::LossHistory);
    }
    Ok(())
}

fn reserve<T>(remaining: &mut usize, count: usize) -> Result<Vec<T>> {
    let bytes = count
        .checked_mul(size_of::<T>())
        .ok_or(WriteError::Budget)?;
    if bytes > *remaining {
        return Err(WriteError::Budget);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(count)
        .map_err(|_| WriteError::Budget)?;
    let actual = out
        .capacity()
        .checked_mul(size_of::<T>())
        .ok_or(WriteError::Budget)?;
    *remaining = remaining.checked_sub(actual).ok_or(WriteError::Budget)?;
    Ok(out)
}

fn plan<'a>(
    input: &'a BinarySegExport<'a>,
    budget: &mut usize,
    prompted: bool,
) -> Result<Plan<'a>> {
    let first = input.frames.first().ok_or(WriteError::Empty)?;
    let dimensions = first.geometry.plane().dimensions();
    let rows = u16::try_from(dimensions.rows()).map_err(|_| WriteError::Geometry)?;
    let columns = u16::try_from(dimensions.columns()).map_err(|_| WriteError::Geometry)?;
    let samples = usize::from(rows)
        .checked_mul(usize::from(columns))
        .ok_or(WriteError::Budget)?;
    let frame_of_reference_uid = first.frame_of_reference_uid;
    let mut segments = reserve(budget, input.segments.len())?;
    for segment in input.segments {
        if segment.number == 0
            || segment.label.trim().is_empty()
            || segment.label.chars().count() > 64
            || segment.label.contains('\\')
            || segment.label.chars().any(char::is_control)
        {
            return Err(WriteError::Segment);
        }
        segments.push(SegmentPlan {
            segment,
            last_frame: None,
            output_number: 0,
        });
    }
    segments.sort_unstable_by_key(|entry| entry.segment.number);
    if segments
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if a.segment.number == b.segment.number))
    {
        return Err(WriteError::Segment);
    }

    let mut positions = reserve(budget, input.frames.len())?;
    let mut references = reserve(budget, input.frames.len())?;
    let mut count = 0usize;
    let mut shared_orientation = true;
    let mut shared_measures = true;
    let mut geometry = None;
    for (index, frame) in input.frames.iter().enumerate() {
        validate_frame(input, frame, frame_of_reference_uid, dimensions)?;
        if frame.labels.len() != samples && !(prompted && frame.labels.is_empty()) {
            return Err(WriteError::Geometry);
        }
        references.push(index);
        let mut has_mask = false;
        for number in frame.labels.iter().copied().filter(|number| *number != 0) {
            let entry = segment_for(&mut segments, number)?;
            if entry.last_frame == Some(index) {
                continue;
            }
            entry.last_frame = Some(index);
            if entry.segment.cielab.is_some() {
                has_mask = true;
                count = count.checked_add(1).ok_or(WriteError::Budget)?;
            }
        }
        if has_mask {
            frame
                .geometry
                .slice_thickness_mm()
                .ok_or(WriteError::Geometry)?;
            let reference = *geometry.get_or_insert(frame.geometry);
            shared_orientation &= same_orientation(reference, frame.geometry);
            shared_measures &= same_measures(reference, frame.geometry);
        }
        positions.push(usize::from(has_mask));
    }
    let skipped_count = segments
        .iter()
        .filter(|entry| entry.last_frame.is_some() && entry.segment.cielab.is_none())
        .count();
    let mut skipped = reserve(budget, skipped_count)?;
    skipped.extend(
        segments
            .iter()
            .filter(|entry| entry.last_frame.is_some() && entry.segment.cielab.is_none())
            .map(|entry| entry.segment.number),
    );
    if count == 0 {
        return if skipped.is_empty() {
            Err(WriteError::Empty)
        } else {
            Err(WriteError::MissingColour {
                skipped_segments: skipped,
            })
        };
    }
    let present = segments
        .iter()
        .filter(|entry| entry.last_frame.is_some() && entry.segment.cielab.is_some())
        .count();
    let mut numbers = reserve(budget, present)?;
    for entry in &mut segments {
        if entry.last_frame.take().is_some() && entry.segment.cielab.is_some() {
            entry.output_number =
                u16::try_from(numbers.len() + 1).map_err(|_| WriteError::Segment)?;
            numbers.push((entry.segment.number, entry.output_number));
        }
    }
    let mut constituents = reserve(budget, count)?;
    for (source, frame) in input.frames.iter().enumerate() {
        for segment in frame.labels.iter().copied().filter(|number| *number != 0) {
            let entry = segment_for(&mut segments, segment)?;
            if entry.output_number != 0 && entry.last_frame != Some(source) {
                entry.last_frame = Some(source);
                constituents.push(Constituent {
                    source,
                    segment,
                    number: entry.output_number,
                });
            }
        }
    }
    constituents.sort_unstable_by_key(|entry| (entry.number, entry.source));
    order_positions(input.frames, &mut references, &mut positions)?;
    let distinct_parallel_planes = geometry.is_some_and(|reference| {
        shared_orientation && distinct_planes(input.frames, &mut references, &positions, reference)
    });
    order_references(
        input.frames,
        &mut references,
        (!prompted).then_some(&positions),
    )?;
    let unpadded = samples
        .checked_mul(count)
        .ok_or(WriteError::Budget)?
        .div_ceil(8);
    let pixel_length = unpadded
        .checked_add(unpadded % 2)
        .ok_or(WriteError::Budget)?;
    Ok(Plan {
        segments,
        constituents,
        positions,
        references,
        frame_of_reference_uid,
        rows,
        columns,
        pixel_length,
        shared_orientation,
        shared_measures,
        distinct_parallel_planes,
        skipped_segments: skipped,
        segment_numbers: numbers,
    })
}

fn segment_for<'a, 'b>(
    segments: &'b mut [SegmentPlan<'a>],
    number: u16,
) -> Result<&'b mut SegmentPlan<'a>> {
    let index = segments
        .binary_search_by_key(&number, |entry| entry.segment.number)
        .map_err(|_| WriteError::Segment)?;
    segments.get_mut(index).ok_or(WriteError::Segment)
}

fn validate_frame(
    input: &BinarySegExport<'_>,
    frame: &BinarySegExportFrame<'_>,
    frame_of_reference_uid: &str,
    dimensions: ocelli_pixel::image_plane::ImageDimensions,
) -> Result<()> {
    if !is_valid_uid(frame.frame_of_reference_uid)
        || frame.frame_of_reference_uid != frame_of_reference_uid
    {
        return Err(WriteError::FrameOfReference);
    }
    if !is_valid_uid(frame.sop_class_uid)
        || !is_valid_uid(frame.sop_instance_uid)
        || frame.sop_instance_uid == input.sop_instance_uid
        || frame
            .frame_number
            .is_some_and(|number| i32::try_from(number.get()).is_err())
    {
        return Err(WriteError::Identity);
    }
    if frame.geometry.plane().dimensions() != dimensions {
        return Err(WriteError::Geometry);
    }
    Ok(())
}

fn same_orientation(a: &FrameGeometry, b: &FrameGeometry) -> bool {
    a.plane().orientation() == b.plane().orientation()
}
fn same_measures(a: &FrameGeometry, b: &FrameGeometry) -> bool {
    a.plane().spacing() == b.plane().spacing() && a.slice_thickness_mm() == b.slice_thickness_mm()
}

fn position_value(frame: &BinarySegExportFrame<'_>) -> [f64; 3] {
    frame.geometry.plane().position_vector().to_array()
}

// Absolute IPP equality supplies a dimension grouping, not a geometric
// fit. Normalize the two spellings of zero before comparing exact bits.
fn position_key(frame: &BinarySegExportFrame<'_>) -> [u64; 3] {
    position_value(frame).map(|value| {
        if value.classify() == std::num::FpCategory::Zero {
            0
        } else {
            value.to_bits()
        }
    })
}

fn order_positions(
    frames: &[BinarySegExportFrame<'_>],
    indices: &mut [usize],
    positions: &mut [usize],
) -> Result<()> {
    indices.sort_unstable_by_key(|&source| {
        frames
            .get(source)
            .map(|frame| (position_key(frame), source))
    });
    let mut group = None;
    for &source in indices.iter() {
        let pos = positions.get_mut(source).ok_or(WriteError::Geometry)?;
        if *pos != 0 {
            let point = position_key(frames.get(source).ok_or(WriteError::Geometry)?);
            let representative = match group {
                Some((key, rep)) if key == point => rep,
                _ => source + 1,
            };
            group = Some((point, representative));
            *pos = representative;
        }
    }
    let mut ordinal = 0usize;
    for source in 0..positions.len() {
        let representative = *positions.get(source).ok_or(WriteError::Geometry)?;
        if representative == 0 {
            continue;
        }
        let position = if representative == source + 1 {
            ordinal += 1;
            ordinal
        } else {
            *positions
                .get(representative - 1)
                .ok_or(WriteError::Geometry)?
        };
        *positions.get_mut(source).ok_or(WriteError::Geometry)? = position;
    }
    Ok(())
}

// Label-grid exclusivity guarantees no overlap per source. Physical planes
// must also be distinct before the SEG can claim the same across sources.
fn distinct_planes(
    frames: &[BinarySegExportFrame<'_>],
    indices: &mut [usize],
    positions: &[usize],
    reference: &FrameGeometry,
) -> bool {
    let normal = reference.plane().slice_normal();
    let projected = |source: usize| {
        let frame = frames.get(source)?;
        let position = positions.get(source)?;
        (*position != 0).then(|| frame.geometry.plane().position_vector().dot(normal))
    };
    indices.sort_unstable_by(|&a, &b| match (projected(a), projected(b)) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Greater,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    });
    !indices.windows(2).any(|pair| {
        matches!(pair, [a,b] if projected(*a).zip(projected(*b)).is_some_and(|(a,b)| crate::positions_coincide(a,b)))
    })
}

fn order_references(
    frames: &[BinarySegExportFrame<'_>],
    indices: &mut Vec<usize>,
    positions: Option<&[usize]>,
) -> Result<()> {
    indices.sort_unstable_by_key(|&i| {
        frames
            .get(i)
            .map(|frame| (frame.sop_instance_uid, frame.frame_number))
    });
    let mut previous: Option<&BinarySegExportFrame<'_>> = None;
    for &index in indices.iter() {
        let current = frames.get(index).ok_or(WriteError::Identity)?;
        if let Some(last) = previous
            && last.sop_instance_uid == current.sop_instance_uid
            && (last.sop_class_uid != current.sop_class_uid
                || last.frame_number == current.frame_number
                || last.frame_number.is_none()
                || current.frame_number.is_none())
        {
            return Err(WriteError::Identity);
        }
        previous = Some(current);
    }
    if let Some(positions) = positions {
        indices.retain(|&i| positions.get(i).is_some_and(|number| *number != 0));
    }
    indices.dedup_by_key(|i| frames.get(*i).map(|frame| frame.sop_instance_uid));
    Ok(())
}

fn encode(
    input: &BinarySegExport<'_>,
    plan: &Plan<'_>,
    date: &FixedText<8>,
    time: &FixedText<6>,
    prompted: Option<&PromptedSegContent<'_>>,
    out: &mut Sink,
) -> Result<()> {
    out.append(&[0; 128])?;
    out.append(b"DICM")?;
    let mut meta_size = Sink::measure(usize::MAX);
    file_meta(input, &mut meta_size)?;
    out.ul(
        (2, 0),
        u32::try_from(meta_size.length).map_err(|_| WriteError::Budget)?,
    )?;
    file_meta(input, out)?;

    out.text((0x0008, 0x0005), VR::CS, b"ISO_IR 192")?;
    out.text((0x0008, 0x0008), VR::CS, b"DERIVED\\PRIMARY")?;
    out.ui((0x0008, 0x0016), SEG_STORAGE)?;
    out.ui((0x0008, 0x0018), input.sop_instance_uid)?;
    out.text((0x0008, 0x0020), VR::DA, b"")?;
    out.text((0x0008, 0x0023), VR::DA, date.as_bytes())?;
    out.text((0x0008, 0x0030), VR::TM, b"")?;
    out.text((0x0008, 0x0033), VR::TM, time.as_bytes())?;
    out.text((0x0008, 0x0050), VR::SH, b"")?;
    out.text((0x0008, 0x0060), VR::CS, b"SEG")?;
    out.text((0x0008, 0x0070), VR::LO, b"Ocelli")?;
    out.text((0x0008, 0x0090), VR::PN, b"")?;
    out.text((0x0008, 0x0201), VR::SH, b"+0000")?;
    out.text((0x0008, 0x1090), VR::LO, b"Ocelli Folder Viewer")?;
    out.one((0x0008, 0x1115), |out| {
        out.sequence((0x0008, 0x114a), |out| {
            for &source in &plan.references {
                let frame = input.frames.get(source).ok_or(WriteError::Identity)?;
                out.item(|out| sop_reference(out, frame))?;
            }
            Ok(())
        })?;
        out.ui((0x0020, 0x000e), input.source_series_instance_uid)
    })?;
    out.text((0x0010, 0x0010), VR::PN, b"")?;
    out.text((0x0010, 0x0020), VR::LO, b"")?;
    out.text((0x0010, 0x0030), VR::DA, b"")?;
    out.text((0x0010, 0x0040), VR::CS, b"")?;
    out.text((0x0018, 0x1000), VR::LO, b"OCELLI")?;
    out.text(
        (0x0018, 0x1020),
        VR::LO,
        env!("CARGO_PKG_VERSION").as_bytes(),
    )?;
    out.ui((0x0020, 0x000d), input.study_instance_uid)?;
    out.ui((0x0020, 0x000e), input.series_instance_uid)?;
    out.text((0x0020, 0x0010), VR::SH, b"")?;
    out.text((0x0020, 0x0011), VR::IS, b"1")?;
    out.text((0x0020, 0x0013), VR::IS, b"1")?;
    out.text((0x0020, 0x0020), VR::CS, b"")?;
    out.ui((0x0020, 0x0052), plan.frame_of_reference_uid)?;
    out.text((0x0020, 0x1040), VR::LO, b"")?;
    out.one((0x0020, 0x9221), |out| {
        out.ui((0x0020, 0x9164), input.dimension_organization_uid)
    })?;
    out.sequence((0x0020, 0x9222), |out| {
        out.item(|out| dimension(out, input, (0x0062, 0x000b), (0x0062, 0x000a), b"Segment"))?;
        out.item(|out| dimension(out, input, (0x0020, 0x0032), (0x0020, 0x9113), b"Position"))
    })?;

    out.us((0x0028, 0x0002), 1)?;
    out.text((0x0028, 0x0004), VR::CS, b"MONOCHROME2")?;
    out.integer(
        (0x0028, 0x0008),
        u32::try_from(plan.constituents.len()).map_err(|_| WriteError::Budget)?,
    )?;
    out.us((0x0028, 0x0010), plan.rows)?;
    out.us((0x0028, 0x0011), plan.columns)?;
    out.us((0x0028, 0x0100), 1)?;
    out.us((0x0028, 0x0101), 1)?;
    out.us((0x0028, 0x0102), 0)?;
    out.us((0x0028, 0x0103), 0)?;
    out.text((0x0028, 0x0301), VR::CS, b"NO")?;
    out.text(
        (0x0028, 0x2110),
        VR::CS,
        if input.source_lossy { b"01" } else { b"00" },
    )?;
    if let Some(ratio) = input.source_lossy_ratio {
        out.text((0x0028, 0x2112), VR::DS, ratio.as_bytes())?;
    }
    if let Some(method) = input.source_lossy_method {
        out.text((0x0028, 0x2114), VR::CS, method.as_bytes())?;
    }
    out.text((0x0062, 0x0001), VR::CS, b"BINARY")?;
    out.sequence((0x0062, 0x0002), |out| {
        for entry in plan
            .segments
            .iter()
            .filter(|entry| entry.output_number != 0)
        {
            out.item(|out| write_segment(out, entry, prompted))?;
        }
        Ok(())
    })?;
    out.text(
        (0x0062, 0x0013),
        VR::CS,
        if plan.distinct_parallel_planes {
            b"NO"
        } else {
            b"UNDEFINED"
        },
    )?;
    out.text((0x0070, 0x0080), VR::CS, b"OCELLI_SEG")?;
    out.text((0x0070, 0x0081), VR::LO, b"")?;
    out.text(
        (0x0070, 0x0084),
        VR::PN,
        prompted.map_or("", |content| content.operator).as_bytes(),
    )?;

    let first = plan
        .constituents
        .first()
        .and_then(|entry| input.frames.get(entry.source))
        .ok_or(WriteError::Empty)?;
    out.one((0x5200, 0x9229), |out| {
        if plan.shared_orientation {
            orientation(out, first.geometry.plane())?;
        }
        if plan.shared_measures {
            measures(out, first.geometry)?;
        }
        Ok(())
    })?;
    out.sequence((0x5200, 0x9230), |out| {
        for entry in &plan.constituents {
            let frame = input.frames.get(entry.source).ok_or(WriteError::Geometry)?;
            let index = *plan
                .positions
                .get(entry.source)
                .ok_or(WriteError::Geometry)?;
            let position = u32::try_from(index).map_err(|_| WriteError::Budget)?;
            out.item(|out| functional_groups(out, frame, entry.number, position, plan))?;
        }
        Ok(())
    })?;
    pixel_data(out, input.frames, plan)
}

fn file_meta(input: &BinarySegExport<'_>, out: &mut Sink) -> Result<()> {
    out.element((2, 1), VR::OB, &[0, 1])?;
    out.ui((2, 2), SEG_STORAGE)?;
    out.ui((2, 3), input.sop_instance_uid)?;
    out.ui((2, 0x10), EXPLICIT_LE)?;
    out.ui((2, 0x12), dicom_object::IMPLEMENTATION_CLASS_UID)?;
    out.text((2, 0x13), VR::SH, b"OCELLI")
}

fn dimension(
    out: &mut Sink,
    input: &BinarySegExport<'_>,
    pointer: (u16, u16),
    group: (u16, u16),
    label: &[u8],
) -> Result<()> {
    out.ui((0x0020, 0x9164), input.dimension_organization_uid)?;
    out.attribute_tag((0x0020, 0x9165), pointer)?;
    out.attribute_tag((0x0020, 0x9167), group)?;
    out.text((0x0020, 0x9421), VR::LO, label)
}

fn write_segment(
    out: &mut Sink,
    entry: &SegmentPlan<'_>,
    prompted: Option<&PromptedSegContent<'_>>,
) -> Result<()> {
    // CID 7150/7151 are extensible. An unclassified working label does not
    // assert a medical property. Use neutral local category and type codes.
    coded(
        out,
        (0x0062, 0x0003),
        b"USER_REGION",
        b"99OCELLI",
        b"User-defined region",
    )?;
    out.us((0x0062, 0x0004), entry.output_number)?;
    out.text((0x0062, 0x0005), VR::LO, entry.segment.label.as_bytes())?;
    if let Some(content) = prompted {
        out.one((0x0062, 0x0007), |out| {
            coded(
                out,
                (0x0066, 0x002f),
                b"123110",
                b"DCM",
                b"Artificial Intelligence",
            )?;
            out.text((0x0066, 0x0031), VR::LO, content.version.as_bytes())?;
            out.text((0x0066, 0x0032), VR::LT, content.parameters.as_bytes())?;
            out.text((0x0066, 0x0036), VR::LO, content.model.as_bytes())
        })?;
    }
    out.text((0x0062, 0x0008), VR::CS, b"SEMIAUTOMATIC")?;
    let algorithm = prompted.map_or("Ocelli segmentation tools", |content| content.model);
    out.text((0x0062, 0x0009), VR::LO, algorithm.as_bytes())?;
    let [l, a, b] = entry.segment.cielab.ok_or(WriteError::Segment)?;
    let [l0, l1] = l.to_le_bytes();
    let [a0, a1] = a.to_le_bytes();
    let [b0, b1] = b.to_le_bytes();
    out.element((0x0062, 0x000d), VR::US, &[l0, l1, a0, a1, b0, b1])?;
    coded(
        out,
        (0x0062, 0x000f),
        b"USER_SEGMENT",
        b"99OCELLI",
        b"User-defined segment",
    )
}

fn coded(
    out: &mut Sink,
    tag: (u16, u16),
    value: &[u8],
    scheme: &[u8],
    meaning: &[u8],
) -> Result<()> {
    out.one(tag, |out| {
        out.text((0x0008, 0x0100), VR::SH, value)?;
        out.text((0x0008, 0x0102), VR::SH, scheme)?;
        out.text((0x0008, 0x0104), VR::LO, meaning)
    })
}

fn sop_reference(out: &mut Sink, frame: &BinarySegExportFrame<'_>) -> Result<()> {
    out.ui((0x0008, 0x1150), frame.sop_class_uid)?;
    out.ui((0x0008, 0x1155), frame.sop_instance_uid)
}

fn functional_groups(
    out: &mut Sink,
    frame: &BinarySegExportFrame<'_>,
    segment: u16,
    position: u32,
    plan: &Plan<'_>,
) -> Result<()> {
    out.one((0x0008, 0x9124), |out| {
        out.one((0x0008, 0x2112), |out| {
            sop_reference(out, frame)?;
            if let Some(number) = frame.frame_number {
                out.integer((0x0008, 0x1160), number.get())?;
            }
            out.text((0x0028, 0x135a), VR::CS, b"YES")?;
            coded(
                out,
                (0x0040, 0xa170),
                b"121322",
                b"DCM",
                b"Source Image for Image Processing Operation",
            )
        })?;
        coded(out, (0x0008, 0x9215), b"113076", b"DCM", b"Segmentation")
    })?;
    out.one((0x0020, 0x9111), |out| {
        let [s0, s1, s2, s3] = u32::from(segment).to_le_bytes();
        let [p0, p1, p2, p3] = position.to_le_bytes();
        out.element((0x0020, 0x9157), VR::UL, &[s0, s1, s2, s3, p0, p1, p2, p3])
    })?;
    out.one((0x0020, 0x9113), |out| {
        out.decimals((0x0020, 0x0032), position_value(frame), false)
    })?;
    if !plan.shared_orientation {
        orientation(out, frame.geometry.plane())?;
    }
    if !plan.shared_measures {
        measures(out, frame.geometry)?;
    }
    out.one((0x0062, 0x000a), |out| out.us((0x0062, 0x000b), segment))
}

fn orientation(out: &mut Sink, plane: ImagePlane) -> Result<()> {
    let orientation = plane.orientation();
    let [rx, ry, rz] = orientation.row().to_array();
    let [cx, cy, cz] = orientation.column().to_array();
    out.one((0x0020, 0x9116), |out| {
        out.decimals((0x0020, 0x0037), [rx, ry, rz, cx, cy, cz], true)
    })
}

fn measures(out: &mut Sink, geometry: &FrameGeometry) -> Result<()> {
    let spacing = geometry.plane().spacing();
    let thickness = geometry.slice_thickness_mm().ok_or(WriteError::Geometry)?;
    out.one((0x0028, 0x9110), |out| {
        out.decimals((0x0018, 0x0050), [thickness], false)?;
        out.decimals(
            (0x0028, 0x0030),
            [spacing.row_mm(), spacing.column_mm()],
            false,
        )
    })
}

fn pixel_data(out: &mut Sink, frames: &[BinarySegExportFrame<'_>], plan: &Plan<'_>) -> Result<()> {
    out.header((0x7fe0, 0x0010), VR::OB, even_length(plan.pixel_length)?)?;
    if out.bytes.is_none() {
        return out.advance(plan.pixel_length);
    }
    let start = out.length;
    let mut byte = 0u8;
    let mut bit = 0;
    for entry in &plan.constituents {
        let frame = frames.get(entry.source).ok_or(WriteError::Geometry)?;
        for &label in frame.labels {
            byte |= u8::from(label == entry.segment) << bit;
            bit += 1;
            if bit == 8 {
                out.append(&[byte])?;
                bit = 0;
                byte = 0;
            }
        }
    }
    if bit != 0 {
        out.append(&[byte])?;
    }
    if !(out.length - start).is_multiple_of(2) {
        out.append(&[0])?;
    }
    if out.length - start != plan.pixel_length {
        return Err(WriteError::Budget);
    }
    Ok(())
}

fn even_length(length: usize) -> Result<Length> {
    let value = u32::try_from(length).map_err(|_| WriteError::Budget)?;
    if value == u32::MAX {
        return Err(WriteError::Budget);
    }
    Ok(Length(value))
}

struct Sink {
    bytes: Option<Vec<u8>>,
    length: usize,
    limit: usize,
}

impl Sink {
    fn measure(limit: usize) -> Self {
        Self {
            bytes: None,
            length: 0,
            limit,
        }
    }

    fn advance(&mut self, n: usize) -> Result<()> {
        self.length = self
            .length
            .checked_add(n)
            .filter(|&size| size <= self.limit)
            .ok_or(WriteError::Budget)?;
        Ok(())
    }

    fn append(&mut self, bytes: &[u8]) -> Result<()> {
        self.write_all(bytes).map_err(|_| WriteError::Budget)
    }

    fn header(&mut self, tag: (u16, u16), vr: VR, length: Length) -> Result<()> {
        ExplicitVRLittleEndianEncoder::default()
            .encode_element_header(self, DataElementHeader::new(Tag(tag.0, tag.1), vr, length))
            .map_err(|_| WriteError::Budget)?;
        Ok(())
    }

    fn item(&mut self, body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let encoder = ExplicitVRLittleEndianEncoder::default();
        encoder
            .encode_item_header(&mut *self, u32::MAX)
            .map_err(|_| WriteError::Budget)?;
        body(self)?;
        encoder
            .encode_item_delimiter(self)
            .map_err(|_| WriteError::Budget)
    }

    fn sequence(
        &mut self,
        tag: (u16, u16),
        items: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.header(tag, VR::SQ, Length::UNDEFINED)?;
        items(self)?;
        ExplicitVRLittleEndianEncoder::default()
            .encode_sequence_delimiter(self)
            .map_err(|_| WriteError::Budget)
    }

    fn one(&mut self, tag: (u16, u16), body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.sequence(tag, |out| out.item(body))
    }

    fn element(&mut self, tag: (u16, u16), vr: VR, value: &[u8]) -> Result<()> {
        debug_assert!(value.len().is_multiple_of(2));
        self.header(tag, vr, even_length(value.len())?)?;
        self.append(value)
    }

    fn text(&mut self, tag: (u16, u16), vr: VR, value: &[u8]) -> Result<()> {
        let odd = value.len() % 2;
        let length = value.len().checked_add(odd).ok_or(WriteError::Budget)?;
        let length = u16::try_from(length).map_err(|_| WriteError::Budget)?;
        self.header(tag, vr, Length(u32::from(length)))?;
        self.append(value)?;
        if odd != 0 {
            self.append(&[if vr == VR::UI { 0 } else { b' ' }])?;
        }
        Ok(())
    }

    fn ui(&mut self, tag: (u16, u16), uid: &str) -> Result<()> {
        self.text(tag, VR::UI, uid.as_bytes())
    }
    fn us(&mut self, tag: (u16, u16), value: u16) -> Result<()> {
        self.element(tag, VR::US, &value.to_le_bytes())
    }
    fn ul(&mut self, tag: (u16, u16), value: u32) -> Result<()> {
        self.element(tag, VR::UL, &value.to_le_bytes())
    }

    fn attribute_tag(&mut self, tag: (u16, u16), value: (u16, u16)) -> Result<()> {
        let [g0, g1] = value.0.to_le_bytes();
        let [e0, e1] = value.1.to_le_bytes();
        self.element(tag, VR::AT, &[g0, g1, e0, e1])
    }

    fn integer(&mut self, tag: (u16, u16), value: u32) -> Result<()> {
        let mut text = FixedText::<12>::default();
        let value = i32::try_from(value).map_err(|_| WriteError::Budget)?;
        write!(text, "{value}").map_err(|_| WriteError::Budget)?;
        self.text(tag, VR::IS, text.as_bytes())
    }

    fn decimals(
        &mut self,
        tag: (u16, u16),
        values: impl IntoIterator<Item = f64>,
        orientation: bool,
    ) -> Result<()> {
        let mut text = FixedText::<101>::default();
        for (index, value) in values.into_iter().enumerate() {
            if index != 0 {
                text.write_str("\\").map_err(|_| WriteError::Geometry)?;
            }
            let decimal = decimal(value, orientation)?;
            text.write_str(decimal.as_str()?)
                .map_err(|_| WriteError::Geometry)?;
        }
        self.text(tag, VR::DS, text.as_bytes())
    }
}

impl io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.advance(bytes.len())
            .map_err(|_| io::ErrorKind::WriteZero)?;
        if let Some(output) = &mut self.bytes {
            output.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FixedText<const N: usize> {
    bytes: [u8; N],
    len: usize,
}
impl<const N: usize> Default for FixedText<N> {
    fn default() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }
}
impl<const N: usize> FixedText<N> {
    fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }
    fn as_str(&self) -> Result<&str> {
        std::str::from_utf8(self.as_bytes()).map_err(|_| WriteError::Geometry)
    }
}
impl<const N: usize> fmt::Write for FixedText<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len.checked_add(s.len()).ok_or(fmt::Error)?;
        let destination = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        destination.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn decimal(value: f64, orientation: bool) -> Result<FixedText<16>> {
    if !value.is_finite() {
        return Err(WriteError::Geometry);
    }
    let mut exact = FixedText::<16>::default();
    if write!(exact, "{value}").is_ok() {
        return Ok(exact);
    }
    exact.len = 0;
    if write!(exact, "{value:e}").is_ok() {
        return Ok(exact);
    }
    if orientation {
        // ImagePlane orthonormalizes already validated direction cosines.
        // Serialize that representation to 12 fractional places when a
        // round-trip representation needs more than DS's 16 bytes.
        exact.len = 0;
        write!(exact, "{value:.12}").map_err(|_| WriteError::Geometry)?;
        return Ok(exact);
    }
    Err(WriteError::Geometry)
}

fn content_time(instant: SystemTime) -> Result<(FixedText<8>, FixedText<6>)> {
    const DAY: u64 = 24 * 60 * 60;
    let seconds = instant
        .duration_since(UNIX_EPOCH)
        .map_err(|_| WriteError::ContentTime)?
        .as_secs();
    let mut days = seconds / DAY;
    // DICOM DA has a four-digit year. Bound work before converting.
    if days >= (10_000 - 1970) * 366 {
        return Err(WriteError::ContentTime);
    }
    let mut year = 1970u64;
    let leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    if year > 9999 {
        return Err(WriteError::ContentTime);
    }
    let month_lengths = [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1;
    for length in month_lengths {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let day = days + 1;
    let hour = (seconds % DAY) / 3600;
    let minute = (seconds % 3600) / 60;
    let second = seconds % 60;
    let mut date = FixedText::default();
    let mut time = FixedText::default();
    write!(date, "{year:04}{month:02}{day:02}").map_err(|_| WriteError::ContentTime)?;
    write!(time, "{hour:02}{minute:02}{second:02}").map_err(|_| WriteError::ContentTime)?;
    Ok((date, time))
}

#[cfg(test)]
mod tests;
