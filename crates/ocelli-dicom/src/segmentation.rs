//! Native BINARY Segmentation Storage pixel and frame evidence.

use std::{iter::Peekable, num::NonZeroU32, str};

use dicom_core::{Tag, VR};
use dicom_encoding::text::{SpecificCharacterSet, TextCodec};

use crate::{
    DispatchPath, DuplicateSources, FrameGeometry, FrameGeometryError, FunctionalGroupSource,
    MultiframeError, ParsedDicom, is_valid_uid,
};

use crate::frame_geometry::GeometryValue;
use crate::multiframe::parse_frame_count_text;
use crate::parse::overlay;

mod carrier;
use carrier::{BorrowedItem, Field, Item, OwnedItem, PackedData};

const SEG_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.66.4";
const LABELMAP_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.66.7";
const SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const SOP_INSTANCE: Tag = Tag(0x0008, 0x0018);
const FRAME_OF_REFERENCE: Tag = Tag(0x0020, 0x0052);
const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);
const ROWS: Tag = Tag(0x0028, 0x0010);
const COLUMNS: Tag = Tag(0x0028, 0x0011);
const PIXEL_DATA: Tag = Tag(0x7fe0, 0x0010);
const SEGMENTATION_TYPE: Tag = Tag(0x0062, 0x0001);
const SEGMENT_SEQUENCE: Tag = Tag(0x0062, 0x0002);
const SEGMENT_NUMBER: Tag = Tag(0x0062, 0x0004);
const SEGMENT_LABEL: Tag = Tag(0x0062, 0x0005);
const SPECIFIC_CHARACTER_SET: Tag = Tag(0x0008, 0x0005);
const SEGMENT_IDENTIFICATION: Tag = Tag(0x0062, 0x000a);
const REFERENCED_SEGMENT: Tag = Tag(0x0062, 0x000b);
const RECOMMENDED_CIELAB: Tag = Tag(0x0062, 0x000d);
const SHARED_GROUPS: Tag = Tag(0x5200, 0x9229);
const PER_FRAME_GROUPS: Tag = Tag(0x5200, 0x9230);
const DERIVATION_IMAGE: Tag = Tag(0x0008, 0x9124);
const SOURCE_IMAGE: Tag = Tag(0x0008, 0x2112);
const REFERENCED_SOP_CLASS: Tag = Tag(0x0008, 0x1150);
const REFERENCED_SOP_INSTANCE: Tag = Tag(0x0008, 0x1155);
const REFERENCED_FRAMES: Tag = Tag(0x0008, 0x1160);

// The exact attributes FrameGeometry derives. The surrounding SEG
// functional groups and their source identities are read from the original.
const IMAGE_POSITION: Tag = Tag(0x0020, 0x0032);
const IMAGE_ORIENTATION: Tag = Tag(0x0020, 0x0037);
const PIXEL_SPACING: Tag = Tag(0x0028, 0x0030);
const SLICE_THICKNESS: Tag = Tag(0x0018, 0x0050);
const SPACING_BETWEEN_SLICES: Tag = Tag(0x0018, 0x0088);
const PLANE_POSITION: Tag = Tag(0x0020, 0x9113);
const PLANE_ORIENTATION: Tag = Tag(0x0020, 0x9116);
const PIXEL_MEASURES: Tag = Tag(0x0028, 0x9110);

/// One declared segment. CIELab words retain their original DICOM encoding.
#[derive(Debug, PartialEq, Eq)]
pub struct BinarySegSegment {
    pub number: u16,
    pub label: String,
    pub recommended_cielab: Option<[u16; 3]>,
}

/// One source image item and its optional, one-based frame numbers.
#[derive(Debug, PartialEq, Eq)]
pub struct BinarySegReference {
    pub sop_class_uid: String,
    pub sop_instance_uid: String,
    pub frame_numbers: Option<Vec<NonZeroU32>>,
}

/// The functional group which declared the source image items.
#[derive(Debug, PartialEq, Eq)]
pub struct BinarySegDerivation {
    pub source: FunctionalGroupSource,
    pub references: Vec<BinarySegReference>,
}

/// One stored SEG frame. A clear bit has label zero and a set bit has its
/// referenced segment number. Geometry and source references are independent.
#[derive(Debug, PartialEq)]
pub struct BinarySegFrame {
    pub geometry: FrameGeometry,
    pub segment_number: u16,
    pub segment_source: FunctionalGroupSource,
    pub derivation: Option<BinarySegDerivation>,
    pub labels: Vec<u16>,
}

/// Validated BINARY segmentation evidence in storage order.
#[derive(Debug, PartialEq)]
pub struct BinarySeg {
    pub sop_instance_uid: String,
    pub frame_of_reference_uid: String,
    pub rows: u16,
    pub columns: u16,
    pub segments: Vec<BinarySegSegment>,
    pub frames: Vec<BinarySegFrame>,
}

/// Named admission refusals. No input attribute values appear in errors.
#[derive(Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum BinarySegError {
    #[error("SEG SOP identity is absent or inconsistent")]
    Identity,
    #[error("the SOP class is not Segmentation Storage")]
    SopClass,
    #[error("LABELMAP segmentation is unavailable")]
    Labelmap,
    #[error("FRACTIONAL segmentation is unavailable")]
    Fractional,
    #[error("the segmentation type is unavailable")]
    SegmentationType,
    #[error("the segmentation transfer syntax is unavailable")]
    TransferSyntax,
    #[error("invalid SEG attribute {0}")]
    Attribute(Tag),
    #[error("invalid SEG sequence {0}")]
    Sequence(Tag),
    #[error("SEG segment numbers are not contiguous and unique from one")]
    SegmentNumbers,
    #[error("SEG frame {0} references an undeclared segment")]
    SegmentReference(usize),
    #[error("invalid SEG pixel data carrier")]
    PixelData,
    #[error("SEG pixel data length does not match the frame declaration")]
    PixelLength,
    #[error("SEG exceeds the available overlay workspace")]
    Budget,
    #[error("could not reserve SEG workspace")]
    Allocation,
    #[error("invalid SEG multiframe declaration: {0}")]
    Multiframe(#[from] MultiframeError),
    #[error("invalid SEG geometry in frame {frame}: {error}")]
    Geometry {
        frame: usize,
        error: FrameGeometryError,
    },
}

struct Budget(usize);

impl Budget {
    fn charge(&mut self, bytes: usize) -> Result<(), BinarySegError> {
        self.0 = self.0.checked_sub(bytes).ok_or(BinarySegError::Budget)?;
        Ok(())
    }

    fn charge_items<T>(&mut self, count: usize) -> Result<(), BinarySegError> {
        self.charge(
            count
                .checked_mul(size_of::<T>())
                .ok_or(BinarySegError::Budget)?,
        )
    }

    fn reserve<T>(&mut self, count: usize) -> Result<Vec<T>, BinarySegError> {
        self.charge_items::<T>(count)?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(count)
            .map_err(|_| BinarySegError::Allocation)?;
        self.charge_items::<T>(values.capacity() - count)?;
        Ok(values)
    }

    fn text(&mut self, size: usize) -> Result<String, BinarySegError> {
        self.charge(size)?;
        let mut text = String::new();
        text.try_reserve_exact(size)
            .map_err(|_| BinarySegError::Allocation)?;
        self.charge(text.capacity() - size)?;
        Ok(text)
    }

    fn copy(&mut self, value: &str) -> Result<String, BinarySegError> {
        let mut text = self.text(value.len())?;
        text.push_str(value);
        Ok(text)
    }
}

/// Read the native BINARY SEG subset from an already parsed Part 10 object.
/// The limit charges the packed pixel value and the normalized output.
/// The caller owns the original Part 10 parse and any concurrent overlay
/// lease, and passes the remaining allowance.
/// Source-frame matching, spatial registration, and composition are separate.
///
/// # Errors
/// Returns a named refusal for unsupported input, invalid evidence, or an
/// allocation outside the available overlay budget.
pub fn read_binary_seg(
    parsed: &ParsedDicom,
    available_bytes: usize,
) -> Result<BinarySeg, BinarySegError> {
    let object = parsed.object();
    read_binary(
        OwnedItem(object),
        object.meta().media_storage_sop_class_uid(),
        object.meta().media_storage_sop_instance_uid(),
        parsed.transfer_syntax().dispatch_path(),
        (),
        available_bytes,
    )
}

pub(crate) fn read_binary_seg_indexed(
    parsed: &overlay::Part10<'_>,
    workspace_remaining: usize,
) -> Result<BinarySeg, BinarySegError> {
    let meta = parsed.envelope();
    let available = workspace_remaining
        .checked_sub(parsed.retained_bytes())
        .ok_or(BinarySegError::Budget)?;
    read_binary(
        BorrowedItem(parsed.data_set(), parsed.byte_order()),
        meta.sop_class_uid(),
        meta.sop_instance_uid(),
        meta.transfer_syntax().dispatch_path(),
        Charsets::new(parsed.primitive_values(SPECIFIC_CHARACTER_SET)),
        available,
    )
}

fn read_binary<'a, I: Item<'a>>(
    object: I,
    meta_class: &str,
    meta_instance: &str,
    syntax: DispatchPath,
    mut charsets: I::Labels,
    available: usize,
) -> Result<BinarySeg, BinarySegError> {
    let sop_class = uid(object, SOP_CLASS).map_err(|_| BinarySegError::Identity)?;
    let sop_instance = uid(object, SOP_INSTANCE).map_err(|_| BinarySegError::Identity)?;
    if sop_class != meta_class || sop_instance != meta_instance {
        return Err(BinarySegError::Identity);
    }
    match sop_class {
        LABELMAP_STORAGE => return Err(BinarySegError::Labelmap),
        SEG_STORAGE => {}
        _ => return Err(BinarySegError::SopClass),
    }
    match one_text(object, SEGMENTATION_TYPE, VR::CS)?.trim_matches(' ') {
        "BINARY" => {}
        "FRACTIONAL" => return Err(BinarySegError::Fractional),
        "LABELMAP" => return Err(BinarySegError::Labelmap),
        _ => return Err(BinarySegError::SegmentationType),
    }
    if !matches!(
        syntax,
        DispatchPath::ImplicitVrLittleEndian
            | DispatchPath::ExplicitVrLittleEndian
            | DispatchPath::ExplicitVrBigEndian
    ) {
        return Err(BinarySegError::TransferSyntax);
    }
    let packed = packed_bits(object, syntax)?;
    let rows = one_us(object, ROWS)?;
    let columns = one_us(object, COLUMNS)?;
    for (tag, value) in [(ROWS, rows), (COLUMNS, columns)] {
        if value == 0 {
            return Err(BinarySegError::Attribute(tag));
        }
    }
    for (tag, want) in [
        (Tag(0x0028, 0x0002), 1), // Samples per Pixel
        (Tag(0x0028, 0x0100), 1), // Bits Allocated
        (Tag(0x0028, 0x0101), 1), // Bits Stored
        (Tag(0x0028, 0x0102), 0), // High Bit
        (Tag(0x0028, 0x0103), 0), // Pixel Representation
    ] {
        if one_us(object, tag)? != want {
            return Err(BinarySegError::Attribute(tag));
        }
    }
    let photometric = Tag(0x0028, 0x0004);
    if one_text(object, photometric, VR::CS)?.trim_matches(' ') != "MONOCHROME2" {
        return Err(BinarySegError::Attribute(photometric));
    }
    let frame_count = frame_count(object)?;
    let pixels_per_frame = usize::from(rows)
        .checked_mul(usize::from(columns))
        .ok_or(BinarySegError::Budget)?;
    let total_pixels = pixels_per_frame
        .checked_mul(frame_count)
        .ok_or(BinarySegError::Budget)?;
    packed.validate(total_pixels)?;

    let mut budget = Budget(available);
    if I::CHARGE_PACKED {
        budget.charge(packed.byte_len()?)?;
    }
    let frame_of_reference_uid = budget.copy(uid(object, FRAME_OF_REFERENCE)?)?;
    let sop_instance_uid = budget.copy(sop_instance)?;
    let shared = match sequence(object, SHARED_GROUPS)? {
        Some(items) => Some(only_item(items, SHARED_GROUPS)?),
        None => None,
    };
    let mut per_frame = sequence(object, PER_FRAME_GROUPS)?;
    if per_frame
        .as_ref()
        .is_some_and(|items| items.len() != frame_count)
    {
        return Err(BinarySegError::Sequence(PER_FRAME_GROUPS));
    }
    let segments = read_segments(object, &mut charsets, &mut budget)?;
    let mut frames = budget.reserve(frame_count)?;
    for (frame_index, start) in (0..total_pixels).step_by(pixels_per_frame).enumerate() {
        let current = per_frame.as_mut().and_then(Iterator::next);
        let context = FrameGroups {
            current,
            shared,
            frame_index,
        };
        let (identification, segment_source) = context
            .segment_group(SEGMENT_IDENTIFICATION)?
            .ok_or(BinarySegError::Sequence(SEGMENT_IDENTIFICATION))?;
        let identification = only_item(identification, SEGMENT_IDENTIFICATION)?;
        let segment_number = one_us(identification, REFERENCED_SEGMENT)?;
        if segments
            .binary_search_by_key(&segment_number, |segment| segment.number)
            .is_err()
        {
            return Err(BinarySegError::SegmentReference(frame_index));
        }
        let derivation = context
            .segment_group(DERIVATION_IMAGE)?
            .map(|(items, source)| read_derivation::<I>(items, source, &mut budget))
            .transpose()?;
        let geometry = context.geometry(rows, columns)?;
        let mut labels = budget.reserve(pixels_per_frame)?;
        for bit in start..start + pixels_per_frame {
            labels.push(if packed.bit(bit).ok_or(BinarySegError::PixelLength)? {
                segment_number
            } else {
                0
            });
        }
        frames.push(BinarySegFrame {
            geometry,
            segment_number,
            segment_source,
            derivation,
            labels,
        });
    }
    Ok(BinarySeg {
        sop_instance_uid,
        frame_of_reference_uid,
        rows,
        columns,
        segments,
        frames,
    })
}

fn frame_count<'a>(object: impl Item<'a>) -> Result<usize, BinarySegError> {
    use MultiframeError::{
        EmptyNumberOfFrames, InvalidNumberOfFrames, InvalidNumberOfFramesVr, MultipleNumberOfFrames,
    };

    let element = object
        .get(NUMBER_OF_FRAMES)
        .ok_or(BinarySegError::Attribute(NUMBER_OF_FRAMES))?;
    if element.vr() != VR::IS {
        return Err(InvalidNumberOfFramesVr(element.vr()).into());
    }
    if element.is_empty() {
        return Err(EmptyNumberOfFrames.into());
    }
    let mut values = element
        .text(NUMBER_OF_FRAMES, VR::IS)
        .map_err(|_| InvalidNumberOfFrames)?;
    let count = values.clone().count();
    match count {
        0 => Err(EmptyNumberOfFrames.into()),
        1 => Ok(parse_frame_count_text(
            values.next().ok_or(EmptyNumberOfFrames)?,
        )?),
        _ => Err(MultipleNumberOfFrames(count).into()),
    }
}

fn read_segments<'a, I: Item<'a>>(
    object: I,
    charsets: &mut I::Labels,
    budget: &mut Budget,
) -> Result<Vec<BinarySegSegment>, BinarySegError> {
    let items = sequence(object, SEGMENT_SEQUENCE)?
        .filter(|items| items.len() > 0)
        .ok_or(BinarySegError::Sequence(SEGMENT_SEQUENCE))?;
    let mut segments = budget.reserve(items.len())?;
    for item in items {
        let number = one_us(item, SEGMENT_NUMBER)?;
        let label = item.label(charsets, budget)?;
        if label.is_empty() {
            return Err(BinarySegError::Attribute(SEGMENT_LABEL));
        }
        let recommended_cielab = item
            .get(RECOMMENDED_CIELAB)
            .map(|element| element.words(RECOMMENDED_CIELAB))
            .transpose()?;
        segments.push(BinarySegSegment {
            number,
            label,
            recommended_cielab,
        });
    }
    segments.sort_unstable_by_key(|segment| segment.number);
    if !segments
        .iter()
        .zip(1..)
        .all(|(segment, expected)| usize::from(segment.number) == expected)
    {
        return Err(BinarySegError::SegmentNumbers);
    }
    Ok(segments)
}

fn read_derivation<'a, I: Item<'a>>(
    items: I::Items,
    source: FunctionalGroupSource,
    budget: &mut Budget,
) -> Result<BinarySegDerivation, BinarySegError> {
    let mut count = 0usize;
    for item in items.clone() {
        let images = sequence(item, SOURCE_IMAGE)?.ok_or(BinarySegError::Sequence(SOURCE_IMAGE))?;
        count = count
            .checked_add(images.len())
            .ok_or(BinarySegError::Budget)?;
    }
    let mut references = budget.reserve(count)?;
    for item in items {
        let images = sequence(item, SOURCE_IMAGE)?.ok_or(BinarySegError::Sequence(SOURCE_IMAGE))?;
        for image in images {
            let sop_class_uid = budget.copy(uid(image, REFERENCED_SOP_CLASS)?)?;
            let sop_instance_uid = budget.copy(uid(image, REFERENCED_SOP_INSTANCE)?)?;
            let frame_numbers = image
                .get(REFERENCED_FRAMES)
                .map(|element| read_frame_numbers(element, budget))
                .transpose()?;
            references.push(BinarySegReference {
                sop_class_uid,
                sop_instance_uid,
                frame_numbers,
            });
        }
    }
    Ok(BinarySegDerivation { source, references })
}

fn read_frame_numbers<'a>(
    element: impl Field<'a>,
    budget: &mut Budget,
) -> Result<Vec<NonZeroU32>, BinarySegError> {
    let values = element.text(REFERENCED_FRAMES, VR::IS)?;
    let count = values.clone().count();
    if count == 0 {
        return Err(BinarySegError::Attribute(REFERENCED_FRAMES));
    }
    let mut numbers = budget.reserve(count)?;
    for raw in values {
        if raw.len() > 12 {
            return Err(BinarySegError::Attribute(REFERENCED_FRAMES));
        }
        let number = raw
            .trim_matches(' ')
            .parse::<i32>()
            .ok()
            .and_then(|value| u32::try_from(value).ok())
            .and_then(NonZeroU32::new)
            .ok_or(BinarySegError::Attribute(REFERENCED_FRAMES))?;
        numbers.push(number);
    }
    Ok(numbers)
}

struct FrameGroups<I> {
    current: Option<I>,
    shared: Option<I>,
    frame_index: usize,
}

impl<'a, I: Item<'a>> FrameGroups<I> {
    fn segment_group(
        &self,
        tag: Tag,
    ) -> Result<Option<(I::Items, FunctionalGroupSource)>, BinarySegError> {
        let local = optional_sequence(self.current, tag)?;
        let shared = optional_sequence(self.shared, tag)?;
        match (local, shared) {
            (Some(_), Some(_)) => Err(BinarySegError::Sequence(tag)),
            (Some(items), None) => Ok(Some((
                items,
                FunctionalGroupSource::PerFrame(self.frame_index),
            ))),
            (None, Some(items)) => Ok(Some((items, FunctionalGroupSource::Shared))),
            (None, None) => Ok(None),
        }
    }

    fn geometry(&self, rows: u16, columns: u16) -> Result<FrameGeometry, BinarySegError> {
        // Resolve macros independently. SEG geometry deliberately omits a
        // top-level fallback and preserves per-frame source precedence.
        let position = self.geometry_group(PLANE_POSITION)?;
        let orientation = self.geometry_group(PLANE_ORIENTATION)?;
        let measures = self.geometry_group(PIXEL_MEASURES)?;
        let geometry = (|| {
            let position = position
                .scalar(IMAGE_POSITION)?
                .ok_or(FrameGeometryError::MissingImagePosition)?;
            let orientation = orientation
                .scalar(IMAGE_ORIENTATION)?
                .ok_or(FrameGeometryError::MissingImageOrientation)?;
            let spacing = measures
                .scalar(PIXEL_SPACING)?
                .ok_or(FrameGeometryError::MissingPixelSpacing)?;
            let mut geometry = FrameGeometry::from_native_geometry(
                rows,
                columns,
                position,
                orientation,
                spacing,
                None,
            )?;
            let thickness = measures.scalar::<1>(SLICE_THICKNESS)?.map(|value| {
                let [value] = value.values;
                value
            });
            let between = measures.scalar::<1>(SPACING_BETWEEN_SLICES)?.map(|value| {
                let [value] = value.values;
                value
            });
            geometry = geometry.with_native_slice_spacing(thickness, between);
            Ok(geometry)
        })();
        geometry.map_err(|error| BinarySegError::Geometry {
            frame: self.frame_index,
            error,
        })
    }

    fn geometry_group(&self, tag: Tag) -> Result<GeometryGroup<I>, BinarySegError> {
        let group = |item| {
            optional_sequence(item, tag)?
                .map(|items| only_item(items, tag))
                .transpose()
        };
        Ok(GeometryGroup {
            local: group(self.current)?,
            shared: group(self.shared)?,
            frame_index: self.frame_index,
        })
    }
}

struct GeometryGroup<I> {
    local: Option<I>,
    shared: Option<I>,
    frame_index: usize,
}

impl<'a, I: Item<'a>> GeometryGroup<I> {
    fn scalar<const N: usize>(
        &self,
        tag: Tag,
    ) -> Result<Option<GeometryValue<N>>, FrameGeometryError> {
        let shared = self.shared.and_then(|item| item.get(tag));
        let local = self.local.and_then(|item| item.get(tag));
        let (field, source, duplicates) = if let Some(field) = local {
            let mut duplicates = DuplicateSources::default();
            if shared.is_some() {
                duplicates = duplicates.with(FunctionalGroupSource::Shared);
            }
            (
                field,
                FunctionalGroupSource::PerFrame(self.frame_index),
                duplicates,
            )
        } else if let Some(field) = shared {
            (
                field,
                FunctionalGroupSource::Shared,
                DuplicateSources::default(),
            )
        } else {
            return Ok(None);
        };
        if field.vr() != VR::DS {
            return Err(FrameGeometryError::InvalidVr {
                tag,
                found: field.vr(),
            });
        }
        let values = field
            .text(tag, VR::DS)
            .map_err(|_| FrameGeometryError::InvalidDecimalString { tag })?;
        let values = crate::frame_geometry::parse_decimal_components(values, tag)?;
        Ok(Some(GeometryValue {
            values,
            source,
            duplicates,
        }))
    }
}

fn sequence<'a, I: Item<'a>>(object: I, tag: Tag) -> Result<Option<I::Items>, BinarySegError> {
    let Some(element) = object.get(tag) else {
        return Ok(None);
    };
    element
        .items()
        .map(Some)
        .ok_or(BinarySegError::Sequence(tag))
}

fn optional_sequence<'a, I: Item<'a>>(
    object: Option<I>,
    tag: Tag,
) -> Result<Option<I::Items>, BinarySegError> {
    object
        .map(|item| sequence(item, tag))
        .transpose()
        .map(Option::flatten)
}

fn only_item<I>(
    mut items: impl ExactSizeIterator<Item = I>,
    tag: Tag,
) -> Result<I, BinarySegError> {
    if items.len() != 1 {
        return Err(BinarySegError::Sequence(tag));
    }
    items.next().ok_or(BinarySegError::Sequence(tag))
}

fn one_us<'a>(object: impl Item<'a>, tag: Tag) -> Result<u16, BinarySegError> {
    let [value] = object
        .get(tag)
        .ok_or(BinarySegError::Attribute(tag))?
        .words(tag)?;
    Ok(value)
}

fn one_text<'a>(object: impl Item<'a>, tag: Tag, vr: VR) -> Result<&'a str, BinarySegError> {
    let mut values = object
        .get(tag)
        .ok_or(BinarySegError::Attribute(tag))?
        .text(tag, vr)?;
    let value = values.next().ok_or(BinarySegError::Attribute(tag))?;
    if values.next().is_some() {
        return Err(BinarySegError::Attribute(tag));
    }
    Ok(value)
}

fn uid<'a>(object: impl Item<'a>, tag: Tag) -> Result<&'a str, BinarySegError> {
    let raw = one_text(object, tag, VR::UI)?;
    let value = raw.strip_suffix('\0').unwrap_or(raw);
    if !is_valid_uid(value) {
        return Err(BinarySegError::Attribute(tag));
    }
    Ok(value)
}

/// The owning parser applies each recognized designation in encounter order.
/// Advance once through the index while segment labels are read in wire order.
struct Charsets<'a> {
    designations: Peekable<overlay::Values<'a>>,
    active: SpecificCharacterSet,
}

impl<'a> Charsets<'a> {
    fn new(designations: overlay::Values<'a>) -> Self {
        Self {
            designations: designations.peekable(),
            active: SpecificCharacterSet::default(),
        }
    }

    fn copy_label(
        &mut self,
        element: overlay::Element<'_>,
        budget: &mut Budget,
    ) -> Result<String, BinarySegError> {
        let position = element.encounter_index();
        while self
            .designations
            .peek()
            .is_some_and(|value| value.encounter_index() < position)
        {
            let Some(designation) = self.designations.next() else {
                break;
            };
            if designation.vr() != VR::CS {
                continue;
            }
            let code = designation
                .value()
                .and_then(|bytes| bytes.split(|&byte| byte == b'\\').next())
                .and_then(|bytes| str::from_utf8(bytes).ok());
            if let Some(charset) = code.and_then(SpecificCharacterSet::from_code) {
                self.active = charset;
            }
        }
        if element.vr() != VR::LO {
            return Err(BinarySegError::Attribute(SEGMENT_LABEL));
        }
        let bytes = element
            .value()
            .ok_or(BinarySegError::Attribute(SEGMENT_LABEL))?;
        if bytes.contains(&b'\\') {
            return Err(BinarySegError::Attribute(SEGMENT_LABEL));
        }
        let first = bytes
            .iter()
            .position(|&byte| byte != b' ')
            .unwrap_or(bytes.len());
        let end = bytes
            .iter()
            .rposition(|&byte| byte != b' ')
            .map_or(first, |position| position + 1);
        let raw = bytes
            .get(first..end)
            .ok_or(BinarySegError::Attribute(SEGMENT_LABEL))?;
        match self.active.name().as_ref() {
            "ISO_IR 6" | "ISO_IR 100" => {
                // Both pinned codecs use ISO-8859-1 for these designations.
                let bytes = raw
                    .iter()
                    .try_fold(0usize, |total, &byte| {
                        total.checked_add(char::from(byte).len_utf8())
                    })
                    .ok_or(BinarySegError::Budget)?;
                let mut label = budget.text(bytes)?;
                label.extend(raw.iter().copied().map(char::from));
                Ok(label)
            }
            "ISO_IR 192" => match str::from_utf8(raw) {
                Ok(label) => budget.copy(label),
                Err(_) => copy_codec_label(&self.active, bytes, budget),
            },
            _ => copy_codec_label(&self.active, bytes, budget),
        }
    }
}

fn copy_codec_label(
    charset: &SpecificCharacterSet,
    bytes: &[u8],
    budget: &mut Budget,
) -> Result<String, BinarySegError> {
    // dicom-encoding 0.10.0 delegates to encoding 0.2.33. Its pinned
    // decoders own one boxed pointer or fixed state machine and emit at
    // most four UTF-8 bytes per input byte. The DICOM replacement trap
    // emits four ASCII bytes. Four words conservatively price decoder
    // state on native and wasm32. Rust 1.97.1 RawVec growth for bytes is
    // max(2 * old, required, 8). During growth old is below required, so
    // reserve for both buffers and the decoder before the opaque call.
    let output = bytes
        .len()
        .checked_mul(4)
        .ok_or(BinarySegError::Budget)?
        .max(8);
    let peak = output
        .checked_mul(3)
        .and_then(|bytes| bytes.checked_add(size_of::<[usize; 4]>()))
        .ok_or(BinarySegError::Budget)?;
    if peak > budget.0 {
        return Err(BinarySegError::Budget);
    }
    let mut label = charset
        .decode(bytes)
        .map_err(|_| BinarySegError::Attribute(SEGMENT_LABEL))?;
    if label.capacity() > output * 2 {
        return Err(BinarySegError::Budget);
    }
    // The codec has retired its transient state. Keep its exact exposed
    // capacity charged while trimming on the same owned String.
    budget.charge(label.capacity())?;
    let left = label.len() - label.trim_start_matches(' ').len();
    label.truncate(left + label.trim_matches(' ').len());
    label.replace_range(..left, "");
    Ok(label)
}

fn packed_bits<'a, I: Item<'a>>(
    object: I,
    syntax: DispatchPath,
) -> Result<I::Bits, BinarySegError> {
    if [
        Tag(0x7fe0, 0x0008),
        Tag(0x7fe0, 0x0009),
        Tag(0x0028, 0x7fe0),
    ]
    .iter()
    .any(|&tag| object.get(tag).is_some())
    {
        return Err(BinarySegError::PixelData);
    }
    object
        .get(PIXEL_DATA)
        .ok_or(BinarySegError::PixelData)?
        .packed(syntax != DispatchPath::ImplicitVrLittleEndian)
}

#[cfg(test)]
#[path = "segmentation/tests.rs"]
mod tests;
