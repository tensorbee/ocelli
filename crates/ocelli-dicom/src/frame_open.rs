//! Frame-open inputs for one Part 10 object.
//!
//! F-191. The LUT chain stays in `ocelli-pixel`. This module only chooses the
//! inputs that chain already accepts, plus the padding mask, the lossy and
//! burned-in flags, the colour selection and the private creators.

use std::collections::BTreeSet;

use dicom_core::value::InMemFragment;
use dicom_core::{DicomValue, Tag, VR};
use dicom_object::{
    StandardDataDictionary,
    mem::{InMemDicomObject, InMemElement},
};
use ocelli_core::Display;
use ocelli_pixel::{
    LutChain, LutDescriptor, ModalityTransform, PaletteColorLut, PhotometricInterpretation,
    PixelError, PixelRepresentation, PlanarConfiguration, PresentationLutEvidence,
    PresentationLutShape, SampleLayout, StoredBits, VoiFunction, VoiTransform,
};

use crate::multiframe::parse_frame_count;
use crate::parse::parse_part10_with_limits;
use crate::{
    MetadataElement, MetadataSet, MetadataValue, MultiframeError, MultiframeMetadata, ParseLimits,
    ParsedDicom, TopLevelFallback,
};

const PHOTOMETRIC: Tag = Tag(0x0028, 0x0004);
const PIXEL_REPRESENTATION: Tag = Tag(0x0028, 0x0103);
const PIXEL_PADDING_VALUE: Tag = Tag(0x0028, 0x0120);
const PIXEL_PADDING_RANGE_LIMIT: Tag = Tag(0x0028, 0x0121);
const WINDOW_CENTER: Tag = Tag(0x0028, 0x1050);
const WINDOW_WIDTH: Tag = Tag(0x0028, 0x1051);
const RESCALE_INTERCEPT: Tag = Tag(0x0028, 0x1052);
const RESCALE_SLOPE: Tag = Tag(0x0028, 0x1053);
const VOI_LUT_FUNCTION: Tag = Tag(0x0028, 0x1056);
const LOSSY_IMAGE_COMPRESSION: Tag = Tag(0x0028, 0x2110);
const BURNED_IN_ANNOTATION: Tag = Tag(0x0028, 0x0301);
pub(crate) const MODALITY_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3000);
const SOP_CLASS_UID: Tag = Tag(0x0008, 0x0016);
const LUT_DESCRIPTOR: Tag = Tag(0x0028, 0x3002);
const LUT_DATA: Tag = Tag(0x0028, 0x3006);
pub(crate) const VOI_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3010);
const PRESENTATION_LUT_SEQUENCE: Tag = Tag(0x2050, 0x0010);
const PRESENTATION_LUT_SHAPE: Tag = Tag(0x2050, 0x0020);
const PIXEL_VALUE_TRANSFORMATION: Tag = Tag(0x0028, 0x9145);
const FRAME_VOI_LUT: Tag = Tag(0x0028, 0x9132);
const PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);
const FLOAT_PIXEL_DATA: Tag = Tag(0x7FE0, 0x0008);
const DOUBLE_FLOAT_PIXEL_DATA: Tag = Tag(0x7FE0, 0x0009);
const PER_FRAME_GROUPS: Tag = Tag(0x5200, 0x9230);
/// Encapsulated Pixel Data Value Total Length, PS3.5 A.4 note 2.
const TOTAL_LENGTH: Tag = Tag(0x7FE0, 0x0003);

/// Red, green and blue Palette Color Lookup Table Descriptor, PS3.3 C.7.6.3.1.5.
const PALETTE_DESCRIPTORS: [Tag; 3] = [
    Tag(0x0028, 0x1101),
    Tag(0x0028, 0x1102),
    Tag(0x0028, 0x1103),
];
/// Red, green and blue Palette Color Lookup Table Data, PS3.3 C.7.6.3.1.6.
const PALETTE_DATA: [Tag; 3] = [
    Tag(0x0028, 0x1201),
    Tag(0x0028, 0x1202),
    Tag(0x0028, 0x1203),
];
/// Red, green and blue Segmented Palette Color Lookup Table Data, PS3.3 C.7.9.2.
const SEGMENTED_PALETTE_DATA: [Tag; 3] = [
    Tag(0x0028, 0x1221),
    Tag(0x0028, 0x1222),
    Tag(0x0028, 0x1223),
];
const ICC_PROFILE: Tag = Tag(0x0028, 0x2000);

const DISPLAY_MIN: f32 = 0.0;
const DISPLAY_MAX: f32 = 255.0;

/// Why one frame could not be opened.
///
/// The error names a tag and a closed reason. It does not carry bytes, names
/// or pixel samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FrameOpenError {
    /// The requested frame is outside the declared frame count.
    #[error("the frame index is outside the object")]
    FrameOutOfRange,
    /// The attribute is present and cannot be read for this purpose.
    #[error("DICOM attribute ({group:#06x},{element:#06x}) cannot be read as frame-open input")]
    Attribute {
        /// Group number.
        group: u16,
        /// Element number.
        element: u16,
    },
    /// `(0028,2110)` is present and is neither `00` nor `01`.
    #[error("the lossy image compression code is not 00 or 01")]
    LossyCode,
    /// `(0028,0301)` is present and is neither `YES` nor `NO`.
    #[error("the burned in annotation code is not YES or NO")]
    BurnedInCode,
    /// The padding pair contradicts PS3.3 C.7.5.1.1.2 for this photometric interpretation.
    #[error("the pixel padding range contradicts the photometric interpretation")]
    PaddingOrder,
    /// `(0028,0121)` is present and `(0028,0120)` is not.
    #[error("a pixel padding range limit is present without a pixel padding value")]
    PaddingLimitWithoutValue,
    /// A colour conversion was requested for samples that are not colour, or twice.
    #[error("colour samples would be converted a second time")]
    SecondColourConversion,
    /// The existing modality or VOI constructor refused the inputs.
    #[error("the modality or VOI inputs are not a valid chain")]
    Chain,
    /// Photometric Interpretation is missing or not one of the known codes.
    #[error("the photometric interpretation is not one this reader knows")]
    Photometric,
    /// Pixel Data is absent or is not encapsulated, so there is no stream to
    /// extract.
    #[error("Pixel Data is absent or is not encapsulated")]
    NotEncapsulated,
    /// The transfer syntax is not one of the sixteen video ones, so there is
    /// no stream route for this object.
    #[error("the transfer syntax is not one of the video transfer syntaxes")]
    NotVideoTransferSyntax,
    /// The encapsulated Pixel Data holds no fragment bytes, so there is no
    /// stream in it.
    #[error("the encapsulated Pixel Data holds no fragment bytes")]
    EmptyStream,
    /// The Photometric Interpretation is not one PS3.5 8.2.5 to 8.2.11 names
    /// for a video object.
    #[error("the photometric interpretation is not one a video object carries")]
    NotVideoPhotometric,
    /// The Photometric Interpretation is one only a video object carries, so
    /// the frame route refuses it, PS3.5 8.2.
    #[error("the photometric interpretation is one only a video transfer syntax carries")]
    VideoOnlyPhotometric,
    /// The metadata projection refused the object.
    #[error("the object metadata could not be projected")]
    Metadata,
    /// The mask and the display buffer disagree in length.
    #[error("the padding mask and the display buffer disagree in length")]
    MaskLength,
    /// A Palette Color Lookup Table Descriptor's bits per entry is outside 8 to 16.
    #[error("a palette colour lookup table entry depth is outside 8 to 16 bits")]
    PaletteDepth,
    /// Segmented Palette Color Lookup Table Data is present, which this build does not expand.
    #[error("the palette colour lookup table is segmented")]
    SegmentedPalette,
    /// A `PALETTE COLOR` frame lacks one of its three descriptors or tables.
    #[error("a palette colour lookup table descriptor or table is missing")]
    MissingPalette,
}

/// Window inputs for the existing VOI stage.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowInput {
    /// A sequence or a validated window pair.
    Transform(VoiTransform),
    /// No sequence and no centre or width. Nothing is invented.
    Absent,
}

/// Which colour path the frame uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourSelection {
    /// `MONOCHROME1` or `MONOCHROME2`.
    Monochrome,
    /// `PALETTE COLOR`.
    Palette,
    /// RGB or a YBR family. `codec_already_rgb` means the codec already converted.
    Colour {
        /// The codec reported RGB output, so a second conversion is forbidden.
        codec_already_rgb: bool,
    },
}

/// `(0028,2110)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LossyFlag {
    /// The attribute is absent or zero-length.
    Absent,
    /// Code `00`.
    Lossless,
    /// Code `01`.
    Lossy,
}

/// `(0028,0301)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurnedInFlag {
    /// The attribute is absent or zero-length.
    Absent,
    /// Code `NO`.
    No,
    /// Code `YES`.
    Yes,
}

/// Inclusive stored-pixel padding from PS3.3 C.7.5.1.1.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddingRange {
    value: i32,
    limit: Option<i32>,
}

impl PaddingRange {
    /// The Pixel Padding Value, in stored space, before the modality stage.
    #[must_use]
    pub const fn value(self) -> i32 {
        self.value
    }

    /// The Pixel Padding Range Limit, when the file declared one.
    #[must_use]
    pub const fn limit(self) -> Option<i32> {
        self.limit
    }

    /// Whether one stored integer is inside the inclusive padding range.
    #[must_use]
    pub fn contains(self, stored: i32) -> bool {
        match self.limit {
            None => stored == self.value,
            Some(limit) => stored >= self.value.min(limit) && stored <= self.value.max(limit),
        }
    }
}

/// One private creator identifier, PS3.5 7.8.1.
///
/// The record is the creator string. It does not copy the private element values
/// that name this creator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateCreator {
    group: u16,
    slot: u8,
    creator: String,
}

impl PrivateCreator {
    /// The odd group that owns the creator.
    #[must_use]
    pub const fn group(&self) -> u16 {
        self.group
    }

    /// The element number of `(gggg,00xx)`, from `0x10` to `0xFF`.
    #[must_use]
    pub const fn slot(&self) -> u8 {
        self.slot
    }

    /// The creator identifier text.
    #[must_use]
    pub fn creator(&self) -> &str {
        &self.creator
    }
}

/// Chain inputs and the flags around one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedFrame {
    modality: ModalityTransform,
    window: WindowInput,
    photometric: PhotometricInterpretation,
    presentation: PresentationLutEvidence,
    colour: ColourSelection,
    padding: Option<PaddingRange>,
    lossy: LossyFlag,
    burned_in: BurnedInFlag,
    private_creators: Vec<PrivateCreator>,
}

impl OpenedFrame {
    /// Stage 1, already constructed.
    #[must_use]
    pub const fn modality(&self) -> &ModalityTransform {
        &self.modality
    }

    /// Stage 2, or [`WindowInput::Absent`] when the file declares neither a
    /// sequence nor a window.
    #[must_use]
    pub const fn window(&self) -> &WindowInput {
        &self.window
    }

    /// Photometric Interpretation.
    #[must_use]
    pub const fn photometric(&self) -> PhotometricInterpretation {
        self.photometric
    }

    /// Presentation LUT evidence for the caller that builds [`ocelli_pixel::LutChain`].
    #[must_use]
    pub const fn presentation(&self) -> PresentationLutEvidence {
        self.presentation
    }

    /// Colour path.
    #[must_use]
    pub const fn colour(&self) -> ColourSelection {
        self.colour
    }

    /// Stored padding range, when declared.
    #[must_use]
    pub const fn padding(&self) -> Option<PaddingRange> {
        self.padding
    }

    /// Lossy Image Compression.
    #[must_use]
    pub const fn lossy(&self) -> LossyFlag {
        self.lossy
    }

    /// Burned In Annotation.
    #[must_use]
    pub const fn burned_in(&self) -> BurnedInFlag {
        self.burned_in
    }

    /// Private creators in ascending tag order.
    #[must_use]
    pub fn private_creators(&self) -> &[PrivateCreator] {
        &self.private_creators
    }

    /// One boolean per stored sample. `true` means padding.
    #[must_use]
    pub fn padding_mask(&self, stored: &[i32]) -> Vec<bool> {
        let Some(range) = self.padding else {
            return vec![false; stored.len()];
        };
        stored
            .iter()
            .copied()
            .map(|sample| range.contains(sample))
            .collect()
    }

    /// The creator for one private element `(gggg,xxee)`, or nothing when the
    /// element is not private data or no creator was declared for that slot.
    ///
    /// PS3.5 7.8.1. The element value is not read.
    #[must_use]
    pub fn creator_for(&self, group: u16, element: u16) -> Option<&str> {
        if !private_data_element(group, element) {
            return None;
        }
        let Ok(slot) = u8::try_from(element >> 8) else {
            return None;
        };
        self.private_creators
            .iter()
            .find(|creator| creator.group == group && creator.slot == slot)
            .map(|creator| creator.creator.as_str())
    }

    /// Record that the codec already emitted RGB.
    ///
    /// # Errors
    ///
    /// [`FrameOpenError::SecondColourConversion`] when the frame is not colour,
    /// or when this was already recorded.
    pub fn with_codec_rgb(mut self, already_rgb: bool) -> Result<Self, FrameOpenError> {
        if !already_rgb {
            return Ok(self);
        }
        match self.colour {
            ColourSelection::Colour {
                codec_already_rgb: false,
            } => {
                self.colour = ColourSelection::Colour {
                    codec_already_rgb: true,
                };
                Ok(self)
            }
            ColourSelection::Colour {
                codec_already_rgb: true,
            }
            | ColourSelection::Monochrome
            | ColourSelection::Palette => Err(FrameOpenError::SecondColourConversion),
        }
    }
}

/// Open one frame of a parsed Part 10 object.
///
/// # Errors
///
/// See [`FrameOpenError`]. A missing window stays [`WindowInput::Absent`].
pub fn open_frame(parsed: &ParsedDicom, frame: u32) -> Result<OpenedFrame, FrameOpenError> {
    let metadata = project_metadata(parsed)?;
    let multi = MultiframeMetadata::new(&metadata).map_err(map_multi)?;
    let frame_index = usize::try_from(frame).map_err(|_| FrameOpenError::FrameOutOfRange)?;
    if frame_index >= multi.frame_count() {
        return Err(FrameOpenError::FrameOutOfRange);
    }
    let signed = pixel_representation(&metadata)?;
    let photometric = photometric_of(&metadata, syntax_route(parsed))?;
    let colour = colour_of(photometric);
    let modality = modality_of(&multi, frame_index, signed)?;
    let window = window_of(&multi, frame_index, signed)?;
    let presentation = presentation_of(&metadata)?;
    let padding = padding_of(&metadata, photometric, signed)?;
    let lossy = lossy_of(&metadata)?;
    let burned_in = burned_in_of(&metadata)?;
    let private_creators = private_creators_of(&metadata)?;
    Ok(OpenedFrame {
        modality,
        window,
        photometric,
        presentation,
        colour,
        padding,
        lossy,
        burned_in,
        private_creators,
    })
}

/// The three Palette Color Lookup Tables of a `PALETTE COLOR` frame.
///
/// F-239. PS3.3 C.7.9 and C.7.6.3.1.5, read from the top level:
/// `(0028,1101)` to `(0028,1103)` give each channel's entry count (0 means
/// 65,536), first stored value mapped and bits per entry, and `(0028,1201)` to
/// `(0028,1203)` hold the entries. The first stored value mapped is signed
/// when Pixel Representation is 1, as the descriptor's VR follows it.
///
/// An 8-bit table is "stored in a format equivalent to 8 bits allocated", one
/// byte per entry with OW's pad byte after an odd count. C.7.6.3.1.5's note
/// says some writers store 8-bit entries in 16 bits allocated instead and that
/// the value length tells the two apart, so a value of two bytes per entry is
/// read as words. Every other depth is one word per entry.
///
/// The scaling to the display's 8 bits is [`PaletteColorLut::with_entry_bits`]'s,
/// given each channel's declared depth.
///
/// # Errors
///
/// `Ok(None)` for any photometric interpretation other than `PALETTE COLOR`.
/// [`FrameOpenError::Photometric`] when it is missing or unknown.
/// [`FrameOpenError::SegmentedPalette`] when any of `(0028,1221)` to
/// `(0028,1223)` is present. [`FrameOpenError::MissingPalette`] when a
/// descriptor or a table is absent or empty. [`FrameOpenError::PaletteDepth`]
/// for bits per entry outside `8 ..= 16`. [`FrameOpenError::Attribute`] naming
/// the descriptor or table that cannot be read, including a table whose value
/// length matches neither container and an entry beyond its declared depth.
pub fn palette_color_lut(
    metadata: &MetadataSet,
) -> Result<Option<PaletteColorLut>, FrameOpenError> {
    if photometric_of(metadata, SyntaxRoute::Frame)? != PhotometricInterpretation::PaletteColor {
        return Ok(None);
    }
    reject_segmented_palette(metadata)?;
    read_palette(metadata, pixel_representation(metadata)?, false).map(Some)
}

pub(crate) fn optical_path_palette(
    metadata: &MetadataSet,
) -> Result<PaletteColorLut, FrameOpenError> {
    // PS3.3 C.8.12.4 admits only unsigned samples. The optical path item
    // owns the palette descriptors and data, while the pixel module owns
    // representation. InlineBinary is decoded with a per-table bound.
    reject_segmented_palette(metadata)?;
    let mut resolved = MetadataSet::new();
    for tag in PALETTE_DESCRIPTORS.into_iter().chain(PALETTE_DATA) {
        let Some(element) = metadata.get(tag) else {
            continue;
        };
        let vr = if PALETTE_DESCRIPTORS.contains(&tag) {
            VR::US
        } else {
            VR::OW
        };
        if element.vr() != vr {
            return Err(attribute(tag));
        }
        let value = match element.value() {
            MetadataValue::InlineBinary(binary) if PALETTE_DATA.contains(&tag) => {
                let bytes = binary
                    .decode_bounded(2 * 65_536)
                    .ok_or_else(|| attribute(tag))?;
                MetadataElement::from_primitive(
                    element.vr(),
                    &crate::PrimitiveValue::U8(bytes.into()),
                )
            }
            _ => element.clone(),
        };
        resolved.insert(tag, value).map_err(|_| attribute(tag))?;
    }
    read_palette(&resolved, false, true)
}

fn reject_segmented_palette(metadata: &MetadataSet) -> Result<(), FrameOpenError> {
    if SEGMENTED_PALETTE_DATA
        .iter()
        .any(|tag| metadata.get(*tag).is_some())
    {
        return Err(FrameOpenError::SegmentedPalette);
    }
    Ok(())
}

fn read_palette(
    metadata: &MetadataSet,
    signed: bool,
    strict_depth: bool,
) -> Result<PaletteColorLut, FrameOpenError> {
    let (red, red_bits) =
        palette_channel(metadata, PALETTE_DESCRIPTORS[0], PALETTE_DATA[0], signed)?;
    let (green, green_bits) =
        palette_channel(metadata, PALETTE_DESCRIPTORS[1], PALETTE_DATA[1], signed)?;
    let (blue, blue_bits) =
        palette_channel(metadata, PALETTE_DESCRIPTORS[2], PALETTE_DATA[2], signed)?;
    // Every per-channel refusal happened in `palette_channel`, where the
    // channel's own tags are known. What is left is the three channels
    // disagreeing, which names the first descriptor that differs from red's.
    let disagrees = |lut: &LutDescriptor| {
        lut.entry_count() != red.entry_count()
            || lut.first_mapped_input() != red.first_mapped_input()
    };
    let culprit = if disagrees(&green) {
        PALETTE_DESCRIPTORS[1]
    } else {
        PALETTE_DESCRIPTORS[2]
    };
    if strict_depth {
        if !matches!(red_bits, 8 | 16) || red_bits != green_bits || red_bits != blue_bits {
            return Err(FrameOpenError::PaletteDepth);
        }
        PaletteColorLut::with_strict_entry_bits(red, green, blue, [red_bits; 3])
    } else {
        PaletteColorLut::with_entry_bits(red, green, blue, [red_bits, green_bits, blue_bits])
    }
    .map_err(|_| attribute(culprit))
}

/// Whether ICC Profile `(0028,2000)` is present at the top level.
///
/// Deviation D-30. The presence test is the element alone, whatever its
/// length, because the claim it supports is "this file asked for colour
/// management and did not get it". An ICC Profile inside the Optical Path
/// Sequence is a whole-slide concern and is not this test's.
#[must_use]
pub fn has_icc_profile(metadata: &MetadataSet) -> bool {
    metadata.get(ICC_PROFILE).is_some()
}

/// The bytes of ICC Profile `(0028,2000)`, present at the top level.
///
/// F-240. Beside [`has_icc_profile`], which answers D-30's presence question
/// for a frame that has no profile route yet. This returns the element's
/// bytes for the caller that parses them, and `None` when the element is
/// absent, empty, or not a byte payload: the standard's VR for the attribute
/// is OB, so anything projected as words is not a profile and reads `None`
/// rather than being re-encoded. A profile only inside the Optical Path
/// Sequence is a whole-slide concern and reads `None` here too.
#[must_use]
pub fn icc_profile(metadata: &MetadataSet) -> Option<&[u8]> {
    match metadata.get(ICC_PROFILE)?.value() {
        MetadataValue::Bytes(bytes) => Some(bytes),
        _ => None,
    }
}

/// The ICC Profile `(0028,2000)` element itself, present at the top level.
///
/// F-279. Beside [`has_icc_profile`] and [`icc_profile`], for the caller
/// that classifies presence and value through one `(0028,2000)` lookup:
/// absence is the element's absence, and a present element is present under
/// D-30 whatever its value projects to, so a present non-byte payload stays
/// a present element for the caller's malformed reading rather than
/// collapsing into absent. A profile only inside the Optical Path Sequence
/// is a whole-slide concern and reads `None` here too.
#[must_use]
pub fn icc_profile_element(metadata: &MetadataSet) -> Option<&MetadataElement> {
    metadata.get(ICC_PROFILE)
}

/// One palette channel and its declared bits per entry.
fn palette_channel(
    metadata: &MetadataSet,
    descriptor_tag: Tag,
    data_tag: Tag,
    signed: bool,
) -> Result<(LutDescriptor, u16), FrameOpenError> {
    let descriptor = metadata
        .get(descriptor_tag)
        .ok_or(FrameOpenError::MissingPalette)?;
    let data = metadata
        .get(data_tag)
        .ok_or(FrameOpenError::MissingPalette)?;
    let [entry_count, first_raw, bits] =
        descriptor_words(descriptor).map_err(|_| attribute(descriptor_tag))?;
    if !(8..=16).contains(&bits) {
        return Err(FrameOpenError::PaletteDepth);
    }
    let entries = if entry_count == 0 {
        65_536
    } else {
        usize::from(entry_count)
    };
    let bytes = palette_bytes(data, data_tag)?;
    let (values, container) = palette_entries(&bytes, entries, bits).ok_or(attribute(data_tag))?;
    // An entry beyond the declared depth is refused here, naming this table.
    // `bits` is in `8 ..= 16`, so `2^bits - 1` is a `u16` and exact in `f32`.
    let largest = f32::from(u16::MAX >> (16 - bits));
    if values.iter().any(|value| *value > largest) {
        return Err(attribute(data_tag));
    }
    let first = stored_from_u16(first_raw, signed);
    let lut = LutDescriptor::new(entry_count, first, container, values)
        .map_err(|_| attribute(data_tag))?;
    Ok((lut, bits))
}

/// The table's value as the little-endian byte stream PS3.5 encodes OW in.
///
/// A parser that projected OW as words gave each word its value, so writing
/// each back little-endian recovers the bytes an 8-bit table packs.
fn palette_bytes(data: &MetadataElement, tag: Tag) -> Result<Vec<u8>, FrameOpenError> {
    match data.value() {
        MetadataValue::Empty => Err(FrameOpenError::MissingPalette),
        MetadataValue::Bytes(bytes) => Ok(bytes.clone()),
        MetadataValue::Unsigned16(words) => {
            Ok(words.iter().flat_map(|word| word.to_le_bytes()).collect())
        }
        _ => Err(attribute(tag)),
    }
}

/// Entries and the container [`LutDescriptor`] holds them in, or `None` when
/// the value length matches neither PS3.3 C.7.6.3.1.5 form.
fn palette_entries(bytes: &[u8], entries: usize, bits: u16) -> Option<(Vec<f32>, u8)> {
    let words = entries.checked_mul(2)?;
    let one_byte_each = bytes.len() == entries || (entries % 2 == 1 && bytes.len() == entries + 1);
    if bits == 8 && one_byte_each && bytes.len() != words {
        let values = bytes.iter().take(entries).copied().map(f32::from).collect();
        return Some((values, 8));
    }
    if bytes.len() != words {
        return None;
    }
    let values = bytes
        .chunks_exact(2)
        .map(|pair| match pair {
            [low, high] => f32::from(u16::from_le_bytes([*low, *high])),
            _ => 0.0,
        })
        .collect();
    // A word is held in a 16-bit container whatever the declared depth. An
    // entry beyond that depth, a word above 255 in an 8-bit table among them,
    // is refused by `palette_channel` naming this table, the one check.
    Some((values, 16))
}

/// Replace padding samples with the black display end of `chain`.
///
/// [`LutChain::inverts`] is the only inversion decision. `MONOCHROME1` black
/// is `ymin` when that flag is set and `ymax` when it is not. `MONOCHROME2`
/// black is the other end. Colour and palette samples use `ymin`. The range
/// is [`LutChain::voi`]'s output range, the same range stage 3 was built
/// with. The write is a constant. It is not a window function.
///
/// # Errors
///
/// [`FrameOpenError::MaskLength`] when the slices differ. Nothing is written
/// in that case.
pub fn fill_padding(
    display: &mut [Display],
    mask: &[bool],
    photometric: PhotometricInterpretation,
    chain: &LutChain,
) -> Result<(), FrameOpenError> {
    if display.len() != mask.len() {
        return Err(FrameOpenError::MaskLength);
    }
    let black = padding_black(photometric, chain);
    for (sample, padded) in display.iter_mut().zip(mask.iter().copied()) {
        if padded {
            *sample = Display(black);
        }
    }
    Ok(())
}

/// Black from the chain's resolved inversion, not a second presentation rule.
fn padding_black(photometric: PhotometricInterpretation, chain: &LutChain) -> f32 {
    let (ymin, ymax) = chain.voi().output_range();
    let monochrome1 = photometric == PhotometricInterpretation::Monochrome1;
    if !monochrome1 && photometric != PhotometricInterpretation::Monochrome2 {
        return ymin;
    }
    // MONOCHROME1 black starts at ymax and is ymin after inversion.
    // MONOCHROME2 black starts at ymin and is ymax after inversion.
    if monochrome1 == chain.inverts() {
        ymin
    } else {
        ymax
    }
}

fn map_multi(error: MultiframeError) -> FrameOpenError {
    match error {
        MultiframeError::FrameOutOfRange { .. } => FrameOpenError::FrameOutOfRange,
        MultiframeError::InvalidFunctionalGroup { tag, .. } => attribute(tag),
        MultiframeError::InvalidNumberOfFramesVr(_)
        | MultiframeError::EmptyNumberOfFrames
        | MultiframeError::MultipleNumberOfFrames(_)
        | MultiframeError::InvalidNumberOfFrames
        | MultiframeError::ZeroNumberOfFrames
        | MultiframeError::NumberOfFramesOverflow
        | MultiframeError::InvalidSharedFunctionalGroups
        | MultiframeError::SharedFunctionalGroupsCount(_)
        | MultiframeError::InvalidPerFrameFunctionalGroups
        | MultiframeError::PerFrameFunctionalGroupsCount { .. } => FrameOpenError::Attribute {
            group: 0x5200,
            element: 0x9230,
        },
    }
}

fn attribute(tag: Tag) -> FrameOpenError {
    FrameOpenError::Attribute {
        group: tag.0,
        element: tag.1,
    }
}

fn resolved<'a>(
    multi: &'a MultiframeMetadata<'a>,
    frame: usize,
    group: Tag,
    attribute_tag: Tag,
) -> Result<Option<&'a MetadataElement>, FrameOpenError> {
    match multi.resolve(frame, group, attribute_tag, TopLevelFallback::Allowed) {
        Ok(value) => Ok(value.map(|resolved| resolved.element())),
        Err(error) => Err(map_multi(error)),
    }
}

fn photometric_of(
    metadata: &MetadataSet,
    route: SyntaxRoute,
) -> Result<PhotometricInterpretation, FrameOpenError> {
    let Some(element) = metadata.get(PHOTOMETRIC) else {
        return Err(FrameOpenError::Photometric);
    };
    let Some(code) = one_code(element, PHOTOMETRIC)? else {
        return Err(FrameOpenError::Photometric);
    };
    let photometric = match code {
        "MONOCHROME1" => PhotometricInterpretation::Monochrome1,
        "MONOCHROME2" => PhotometricInterpretation::Monochrome2,
        "PALETTE COLOR" => PhotometricInterpretation::PaletteColor,
        "RGB" => PhotometricInterpretation::Rgb,
        "YBR_FULL" => PhotometricInterpretation::YbrFull,
        "YBR_FULL_422" => PhotometricInterpretation::YbrFull422,
        "YBR_PARTIAL_422" => PhotometricInterpretation::YbrPartial422,
        // PS3.5 8.2.5 to 8.2.11 put `YBR_PARTIAL_420` on the video transfer
        // syntaxes only, so the frame route refuses it by name and the video
        // route accepts it.
        "YBR_PARTIAL_420" if route.is_video() => PhotometricInterpretation::YbrPartial420,
        "YBR_ICT" => PhotometricInterpretation::YbrIct,
        "YBR_RCT" => PhotometricInterpretation::YbrRct,
        "XYB" => PhotometricInterpretation::Xyb,
        // The frame route knows the code but not for a video object, so the
        // refusal names the video-only code rather than an unknown one.
        "YBR_PARTIAL_420" => return Err(FrameOpenError::VideoOnlyPhotometric),
        _ => return Err(FrameOpenError::Photometric),
    };
    // A video object carries `YBR_PARTIAL_420`, or `MONOCHROME2` for a
    // single-component stream on the syntaxes whose section allows it, PS3.5
    // 8.2.5 and 8.2.6 for the MPEG-2 ones. 8.2.7 requires `YBR_PARTIAL_420`
    // and the plan transcribes no `MONOCHROME2` for the H.264 and HEVC
    // sections. Every other known code is refused by name on the video route.
    if let SyntaxRoute::Video { monochrome2 } = route {
        let allowed = match photometric {
            PhotometricInterpretation::YbrPartial420 => true,
            PhotometricInterpretation::Monochrome2 => monochrome2,
            _ => false,
        };
        if !allowed {
            return Err(FrameOpenError::NotVideoPhotometric);
        }
    }
    Ok(photometric)
}

/// Which route a Photometric Interpretation code is read for.
///
/// The frame route is the open path of every image transfer syntax. The video
/// route is the open path of the sixteen PS3.6 Table A-1 video syntaxes, the
/// only syntaxes that may carry `YBR_PARTIAL_420`. `monochrome2` records
/// whether the syntax's own section allows `MONOCHROME2` for a
/// single-component stream: PS3.5 8.2.5 and 8.2.6 do for the MPEG-2 ones,
/// 8.2.7 requires `YBR_PARTIAL_420`, and the plan transcribes no
/// `MONOCHROME2` for the other H.264 and HEVC sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SyntaxRoute {
    /// Every image transfer syntax, F-191.
    Frame,
    /// A video transfer syntax, F-241, whose section's `MONOCHROME2` rule is
    /// the flag.
    Video {
        /// Whether the syntax's section allows `MONOCHROME2` for a
        /// single-component stream.
        monochrome2: bool,
    },
}

impl SyntaxRoute {
    const fn is_video(self) -> bool {
        matches!(self, Self::Video { .. })
    }
}

/// The video transfer syntaxes of PS3.6 Table A-1, read at dicom.nema.org on
/// 2026-11-07. Both HEVC UIDs permit multiple fragments without a `.1` UID
/// (PS3.5 8.2.10 and 8.2.11). `YBR_PARTIAL_420` is accepted
/// only on these, and the codec registry reports the same sixteen as
/// `Capability::Stream`, which the unit test beside the gate keeps true.
const VIDEO_TRANSFER_SYNTAXES: [&str; 16] = [
    "1.2.840.10008.1.2.4.100",
    "1.2.840.10008.1.2.4.100.1",
    "1.2.840.10008.1.2.4.101",
    "1.2.840.10008.1.2.4.101.1",
    "1.2.840.10008.1.2.4.102",
    "1.2.840.10008.1.2.4.102.1",
    "1.2.840.10008.1.2.4.103",
    "1.2.840.10008.1.2.4.103.1",
    "1.2.840.10008.1.2.4.104",
    "1.2.840.10008.1.2.4.104.1",
    "1.2.840.10008.1.2.4.105",
    "1.2.840.10008.1.2.4.105.1",
    "1.2.840.10008.1.2.4.106",
    "1.2.840.10008.1.2.4.106.1",
    "1.2.840.10008.1.2.4.107",
    "1.2.840.10008.1.2.4.108",
];

/// The four MPEG-2 video syntaxes, PS3.5 8.2.5 and 8.2.6, the only sections
/// that allow `MONOCHROME2` for a single-component stream.
const MPEG2_VIDEO_SYNTAXES: [&str; 4] = [
    "1.2.840.10008.1.2.4.100",
    "1.2.840.10008.1.2.4.100.1",
    "1.2.840.10008.1.2.4.101",
    "1.2.840.10008.1.2.4.101.1",
];

/// Which route one transfer syntax opens.
fn syntax_route_of(uid: &str) -> SyntaxRoute {
    if MPEG2_VIDEO_SYNTAXES.contains(&uid) {
        SyntaxRoute::Video { monochrome2: true }
    } else if VIDEO_TRANSFER_SYNTAXES.contains(&uid) {
        SyntaxRoute::Video { monochrome2: false }
    } else {
        SyntaxRoute::Frame
    }
}

/// Which route the object's transfer syntax opens.
fn syntax_route(parsed: &ParsedDicom) -> SyntaxRoute {
    syntax_route_of(parsed.transfer_syntax().uid())
}

fn colour_of(photometric: PhotometricInterpretation) -> ColourSelection {
    match photometric {
        PhotometricInterpretation::Monochrome1 | PhotometricInterpretation::Monochrome2 => {
            ColourSelection::Monochrome
        }
        PhotometricInterpretation::PaletteColor => ColourSelection::Palette,
        PhotometricInterpretation::Rgb
        | PhotometricInterpretation::YbrFull
        | PhotometricInterpretation::YbrFull422
        | PhotometricInterpretation::YbrPartial422
        | PhotometricInterpretation::YbrPartial420
        | PhotometricInterpretation::YbrIct
        | PhotometricInterpretation::YbrRct
        | PhotometricInterpretation::Xyb => ColourSelection::Colour {
            codec_already_rgb: false,
        },
    }
}

fn pixel_representation(metadata: &MetadataSet) -> Result<bool, FrameOpenError> {
    let Some(element) = metadata.get(PIXEL_REPRESENTATION) else {
        return Ok(false);
    };
    let Some(values) = unsigned_list(element, PIXEL_REPRESENTATION)? else {
        return Ok(false);
    };
    match values {
        [0] => Ok(false),
        [1] => Ok(true),
        _ => Err(attribute(PIXEL_REPRESENTATION)),
    }
}

fn modality_of(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<ModalityTransform, FrameOpenError> {
    let lut = modality_lut_item(multi, frame, signed)?;
    let slope = optional_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_SLOPE)?;
    let intercept = optional_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_INTERCEPT)?;
    let slope = one_decimal(slope, RESCALE_SLOPE)?;
    let intercept = one_decimal(intercept, RESCALE_INTERCEPT)?;
    let (slope, intercept) = rescale_or_identity(lut.is_some(), slope, intercept)?;
    ModalityTransform::new(lut, slope, intercept).map_err(map_pixel)
}

/// PS3.3 C.11.1. An absent slope and intercept are the identity. A sequence
/// does not need them. One side of the pair without the other is an error.
fn rescale_or_identity(
    modality_lut: bool,
    slope: Option<f32>,
    intercept: Option<f32>,
) -> Result<(Option<f32>, Option<f32>), FrameOpenError> {
    if modality_lut {
        return Ok((slope, intercept));
    }
    match (slope, intercept) {
        (None, None) => Ok((Some(1.0), Some(0.0))),
        (Some(slope), Some(intercept)) => Ok((Some(slope), Some(intercept))),
        (None, Some(_)) => Err(attribute(RESCALE_SLOPE)),
        (Some(_), None) => Err(attribute(RESCALE_INTERCEPT)),
    }
}

/// The frame's Modality LUT Sequence item, PS3.3 C.11.1 and C.11.1.1.1.
///
/// The one reading of the item that [`open_frame`] and the public
/// `frame_modality_lut` share. `signed` is Pixel Representation 1: the
/// descriptor's second value is US or SS as the stored pixels are, PS3.3
/// C.11.1.1.1. The first item is the one read, as the module holds one item.
/// `Ok(None)` when the sequence is absent, or present with no value at all
/// (`MetadataValue::Empty`). The sequence is Type 1C, PS3.3 C.11.1, so a
/// present sequence with no item, which is how a zero-length SQ element in
/// a Part 10 file parses, refuses with [`FrameOpenError::Attribute`].
pub(crate) fn modality_lut_item(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<Option<LutDescriptor>, FrameOpenError> {
    let Some((element, _)) = modality_lut_element(multi, frame)? else {
        return Ok(None);
    };
    lut_of_element(element, MODALITY_LUT_SEQUENCE, signed)
}

/// The SOP classes whose Modality LUT Sequence is not applied, F-314 and
/// deviation D-39: X-Ray Angiographic, X-Ray Radiofluoroscopic, Enhanced XA
/// and Enhanced XRF Image Storage.
///
/// PS3.3 A.14.3, Table A.14-1, requires the XA Modality LUT module only
/// when Pixel Intensity Relationship is LOG, and PS3.3 C.8.7.1.1.2 says that
/// table scales the stored values back to values proportional to X-ray beam
/// intensity, a quantitative space, so the stored values are the display
/// ones. Enhanced XA, PS3.3 Table A.47-2, has no Pixel Value Transformation
/// functional group, and PS3.3 C.7.6.16.2.13.1 keeps its Pixel Intensity
/// Relationship LUT out of the display pipeline. cornerstone3D 5.8.2 skips
/// only the first and the last of these.
const MODALITY_LUT_SKIPPED_CLASSES: [&str; 4] = [
    "1.2.840.10008.5.1.4.1.1.12.1",
    "1.2.840.10008.5.1.4.1.1.12.2",
    "1.2.840.10008.5.1.4.1.1.12.1.1",
    "1.2.840.10008.5.1.4.1.1.12.2.1",
];

/// Whether the instance's SOP Class UID (0008,0016) is one of
/// [`MODALITY_LUT_SKIPPED_CLASSES`]. An absent, empty or multi-valued UID is
/// not, and the sequence applies as PS3.3 C.11.1 gives it.
fn modality_lut_skipped(metadata: &MetadataSet) -> bool {
    metadata
        .get(SOP_CLASS_UID)
        .and_then(MetadataElement::semantic_text)
        .is_some_and(|values| match values.as_slice() {
            [class] => MODALITY_LUT_SKIPPED_CLASSES.contains(class),
            _ => false,
        })
}

/// The frame's VOI LUT Sequence item, PS3.3 C.11.2 and C.11.2.1.1.
///
/// The one reading of the item that [`open_frame`] and the public
/// `frame_voi_lut` share, including the signedness of the descriptor's
/// second value, which follows the VOI input and not the stored pixels:
/// [`voi_input_is_signed`] over the frame's rescale and Modality LUT
/// Sequence. `signed` is Pixel Representation 1. The first item is the one
/// selected, as `open_frame` selects it. `Ok(None)` when the sequence is
/// absent, or present with no value at all (`MetadataValue::Empty`). The
/// sequence is Type 1C, PS3.3 C.11.2, so a present sequence with no item,
/// which is how a zero-length SQ element in a Part 10 file parses, refuses
/// with [`FrameOpenError::Attribute`].
pub(crate) fn voi_lut_item(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<Option<LutDescriptor>, FrameOpenError> {
    let second_is_signed = voi_second_is_signed(multi, frame, signed)?;
    optional_lut(
        multi,
        frame,
        FRAME_VOI_LUT,
        VOI_LUT_SEQUENCE,
        second_is_signed,
    )
}

/// Whether the frame's VOI LUT descriptor second value reads as SS, the
/// one rule [`voi_lut_item`] and [`voi_lut_item_key`] share.
fn voi_second_is_signed(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<bool, FrameOpenError> {
    let slope = one_decimal(
        optional_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_SLOPE)?,
        RESCALE_SLOPE,
    )?;
    let intercept = one_decimal(
        optional_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_INTERCEPT)?,
        RESCALE_INTERCEPT,
    )?;
    let modality_lut = match modality_lut_element(multi, frame)? {
        None => false,
        Some((element, _)) => sequence_present(element, MODALITY_LUT_SEQUENCE)?,
    };
    Ok(voi_input_is_signed(signed, modality_lut, slope, intercept))
}

/// The Modality LUT Sequence element [`modality_lut_item`] reads for
/// `frame`, F-300, without reading its table, and whether it recurs: a
/// Shared Functional Groups or top-level element is the same element for
/// every frame that falls back to it, a per-frame item is one frame's own.
///
/// The one resolver every reader of the sequence goes through. F-314: `None`
/// for an instance of [`MODALITY_LUT_SKIPPED_CLASSES`], wherever the
/// sequence stands and whatever it holds, so stage 1 is its rescale or the
/// identity, PS3.3 C.11.1, on every route.
pub(crate) fn modality_lut_element<'a>(
    multi: &'a MultiframeMetadata<'a>,
    frame: usize,
) -> Result<Option<(&'a MetadataElement, bool)>, FrameOpenError> {
    if modality_lut_skipped(multi.metadata()) {
        return Ok(None);
    }
    resolved_recurring(
        multi,
        frame,
        PIXEL_VALUE_TRANSFORMATION,
        MODALITY_LUT_SEQUENCE,
    )
}

/// The VOI LUT Sequence element [`voi_lut_item`] reads for `frame`, the
/// descriptor signedness it reads it with, and whether it recurs, as
/// [`modality_lut_element`], F-300, without reading its table.
pub(crate) fn voi_lut_element<'a>(
    multi: &'a MultiframeMetadata<'a>,
    frame: usize,
    signed: bool,
) -> Result<Option<(&'a MetadataElement, bool, bool)>, FrameOpenError> {
    let Some((element, recurs)) =
        resolved_recurring(multi, frame, FRAME_VOI_LUT, VOI_LUT_SEQUENCE)?
    else {
        return Ok(None);
    };
    Ok(Some((
        element,
        voi_second_is_signed(multi, frame, signed)?,
        recurs,
    )))
}

/// [`resolved`], with whether the element is shared by every frame that
/// resolves to it rather than one frame's own item.
fn resolved_recurring<'a>(
    multi: &'a MultiframeMetadata<'a>,
    frame: usize,
    group: Tag,
    attribute_tag: Tag,
) -> Result<Option<(&'a MetadataElement, bool)>, FrameOpenError> {
    match multi.resolve(frame, group, attribute_tag, TopLevelFallback::Allowed) {
        Ok(value) => Ok(value.map(|resolved| {
            (
                resolved.element(),
                !matches!(resolved.source(), crate::FunctionalGroupSource::PerFrame(_)),
            )
        })),
        Err(error) => Err(map_multi(error)),
    }
}

fn window_of(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<WindowInput, FrameOpenError> {
    if let Some(lut) = voi_lut_item(multi, frame, signed)? {
        let voi = VoiTransform::new(
            Some(lut),
            &[],
            &[],
            0,
            VoiFunction::Linear,
            DISPLAY_MIN,
            DISPLAY_MAX,
        )
        .map_err(map_pixel)?;
        return Ok(WindowInput::Transform(voi));
    }
    let centers = optional_decimals(multi, frame, FRAME_VOI_LUT, WINDOW_CENTER)?;
    let widths = optional_decimals(multi, frame, FRAME_VOI_LUT, WINDOW_WIDTH)?;
    match (centers, widths) {
        (None, None) => Ok(WindowInput::Absent),
        (Some(centers), Some(widths)) => {
            let function = voi_function(multi, frame)?;
            let voi = VoiTransform::new(
                None,
                &centers,
                &widths,
                0,
                function,
                DISPLAY_MIN,
                DISPLAY_MAX,
            )
            .map_err(map_pixel)?;
            Ok(WindowInput::Transform(voi))
        }
        (Some(_), None) => Err(attribute(WINDOW_WIDTH)),
        (None, Some(_)) => Err(attribute(WINDOW_CENTER)),
    }
}

fn voi_function(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<VoiFunction, FrameOpenError> {
    let Some(element) = resolved(multi, frame, FRAME_VOI_LUT, VOI_LUT_FUNCTION)? else {
        return Ok(VoiFunction::Linear);
    };
    let Some(code) = one_code(element, VOI_LUT_FUNCTION)? else {
        return Ok(VoiFunction::Linear);
    };
    match code {
        "LINEAR" => Ok(VoiFunction::Linear),
        "LINEAR_EXACT" => Ok(VoiFunction::LinearExact),
        "SIGMOID" => Ok(VoiFunction::Sigmoid),
        _ => Err(attribute(VOI_LUT_FUNCTION)),
    }
}

fn presentation_of(metadata: &MetadataSet) -> Result<PresentationLutEvidence, FrameOpenError> {
    if let Some(element) = metadata.get(PRESENTATION_LUT_SEQUENCE)
        && !matches!(element.value(), MetadataValue::Empty)
    {
        return Ok(PresentationLutEvidence::Sequence);
    }
    let Some(element) = metadata.get(PRESENTATION_LUT_SHAPE) else {
        return Ok(PresentationLutEvidence::Absent);
    };
    let Some(code) = one_code(element, PRESENTATION_LUT_SHAPE)? else {
        return Ok(PresentationLutEvidence::Absent);
    };
    match code {
        "IDENTITY" => Ok(PresentationLutEvidence::Shape(
            PresentationLutShape::Identity,
        )),
        "INVERSE" => Ok(PresentationLutEvidence::Shape(
            PresentationLutShape::Inverse,
        )),
        _ => Err(attribute(PRESENTATION_LUT_SHAPE)),
    }
}

/// The concatenated Pixel Data fragments of one video stream, PS3.5 8.2 and
/// A.4.
///
/// The stream is every Fragment Item Value after the Basic Offset Table,
/// concatenated in order. MPEG-2 and AVC define separate fragmentable
/// `.1` UIDs. Both HEVC UIDs allow multiple Fragments under 8.2.10 and
/// 8.2.11. The Basic Offset Table's own bytes
/// are never part of the stream, and a populated table is accepted, A.4 note
/// 2. The frame-to-fragment indexing of [`crate::EncapsulatedFrameIndex`]
/// does not apply, because the frames of a video are inside the stream
/// rather than at Fragment boundaries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoStreamBytes {
    bytes: Vec<u8>,
}

impl VideoStreamBytes {
    /// The stream bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Consume the stream and return its bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Extract the video stream of a parsed video object, PS3.5 8.2.
///
/// `metadata` is the projection [`project_metadata`] returns, `pixel_data` is
/// the Pixel Data element's value of the same object, and `transfer_syntax`
/// is the transfer syntax UID of that same object, as
/// [`crate::ParsedDicom::transfer_syntax`] reports it. The gate reads this
/// free argument rather than the parsed object, so the caller owns passing
/// the object's own UID and not another file's. The Photometric
/// Interpretation must be one PS3.5 8.2.5 to 8.2.11 names for a video object,
/// `YBR_PARTIAL_420` or single-component `MONOCHROME2` on the syntaxes whose
/// section allows it, so a scan that calls this on a still image is refused
/// by name rather than handed a still image's bytes. The transfer syntax must
/// be one of the sixteen video ones, because the gate is the syntax's and not
/// the photometric code's alone.
///
/// When Encapsulated Pixel Data Value Total Length (7FE0,0003) is present
/// with a value, that value must account for the whole stream, the byte
/// count or the byte count without the one trailing zero pad byte an
/// odd-length stream carries, and in the latter case the stream is
/// truncated to it, PS3.5 A.4. Any other value is refused naming the tag
/// rather than silently cutting or ignoring bytes. When the element is
/// absent the pad byte stays in the bytes, and an empty value is the
/// absent element rather than a refusal, because PS3.3 C.7.6.6 and
/// C.7.6.16 give the element Type 3 and PS3.5 7.4.5 says a zero length
/// Type 3 Data Element means precisely the same as the element being
/// absent from the Data Set. The MP4 and transport stream demuxers accept
/// exactly one trailing zero byte after their last complete box or packet
/// and refuse any other remainder, and a start-code stream's trailing zero
/// bytes are outside its last NAL unit, so the Annex B and MPEG-2 demuxers
/// accept the pad byte without a new rule.
///
/// # Errors
///
/// [`FrameOpenError::NotVideoTransferSyntax`] when the transfer syntax is not
/// a video one, [`FrameOpenError::NotEncapsulated`] when Pixel Data is absent
/// or native, [`FrameOpenError::EmptyStream`] when the encapsulated Pixel
/// Data holds no fragment bytes, [`FrameOpenError::NotVideoPhotometric`] when
/// the Photometric Interpretation is a known code no video object carries,
/// and [`FrameOpenError::Photometric`] when it is missing or unknown.
/// [`FrameOpenError::Attribute`] for (0028,0004) when its value is
/// multi-valued or not text, and for (7FE0,0003) when its value is neither
/// empty nor one Unsigned64 value, when that value does not fit this
/// platform's `usize`, or when the length does not account for the whole
/// stream with or without its one trailing pad byte. An empty (7FE0,0003)
/// is not an error but the absent element, PS3.5 7.4.5.
pub fn video_stream(
    metadata: &MetadataSet,
    pixel_data: &DicomValue<InMemDicomObject, InMemFragment>,
    transfer_syntax: &str,
) -> Result<VideoStreamBytes, FrameOpenError> {
    if !VIDEO_TRANSFER_SYNTAXES.contains(&transfer_syntax) {
        return Err(FrameOpenError::NotVideoTransferSyntax);
    }
    photometric_of(metadata, syntax_route_of(transfer_syntax))?;
    let Some(fragments) = pixel_data.fragments() else {
        return Err(FrameOpenError::NotEncapsulated);
    };
    // One allocation, sized once from the fragments themselves, so the
    // concatenation never regrows per Fragment. A stream of no bytes, zero
    // fragments or empty ones, holds nothing to demux and is refused by name.
    let total = fragments.iter().fold(0usize, |total, fragment| {
        total.saturating_add(fragment.len())
    });
    if total == 0 {
        return Err(FrameOpenError::EmptyStream);
    }
    let mut bytes = Vec::with_capacity(total);
    for fragment in fragments {
        bytes.extend_from_slice(fragment);
    }
    if let Some(element) = metadata.get(TOTAL_LENGTH) {
        // PS3.5 A.4 note 2. The VR is UV, the dictionary's row for the tag,
        // so a conformant value projects as one Unsigned64 and the UL the
        // draft read is refused. The one value must account for the whole
        // stream, the byte count or the byte count without the one trailing
        // zero pad byte an odd-length stream carries, so any other length is
        // refused naming the tag rather than cutting the bytes or ignoring
        // the element. An empty value maps to `None` exactly as a missing
        // element does, because PS3.3 C.7.6.6 and C.7.6.16 give the element
        // Type 3 and PS3.5 7.4.5 says a zero length Type 3 Data Element
        // means precisely the same as the element being absent.
        let length = match element.value() {
            MetadataValue::Empty => None,
            MetadataValue::Unsigned64(values) => match values.as_slice() {
                [length] => Some(usize::try_from(*length).map_err(|_| attribute(TOTAL_LENGTH))?),
                _ => return Err(attribute(TOTAL_LENGTH)),
            },
            _ => return Err(attribute(TOTAL_LENGTH)),
        };
        if let Some(length) = length {
            match bytes.len().checked_sub(length) {
                Some(0) => {}
                Some(1) if bytes.last() == Some(&0) => bytes.truncate(length),
                _ => return Err(attribute(TOTAL_LENGTH)),
            }
        }
    }
    Ok(VideoStreamBytes { bytes })
}

/// Read Pixel Padding Value and Pixel Padding Range Limit, and nothing else.
///
/// PS3.3 C.7.5.1.1.2. This is the reader [`open_frame`] uses, for a caller
/// that needs the stored padding range without the window, presentation,
/// lossy, burned-in and private creator attributes that `open_frame` also
/// reads and can refuse. `signed` is Pixel Representation 1.
///
/// # Errors
///
/// [`FrameOpenError::PaddingLimitWithoutValue`] for a limit with no value,
/// [`FrameOpenError::PaddingOrder`] for a range in the wrong order for the
/// photometric interpretation, and an attribute error for a value that is
/// not one US or SS.
pub fn read_padding(
    metadata: &MetadataSet,
    photometric: PhotometricInterpretation,
    signed: bool,
) -> Result<Option<PaddingRange>, FrameOpenError> {
    padding_of(metadata, photometric, signed)
}

fn padding_of(
    metadata: &MetadataSet,
    photometric: PhotometricInterpretation,
    signed: bool,
) -> Result<Option<PaddingRange>, FrameOpenError> {
    let value = match metadata.get(PIXEL_PADDING_VALUE) {
        Some(element) => one_stored(element, PIXEL_PADDING_VALUE, signed)?,
        None => None,
    };
    let limit = match metadata.get(PIXEL_PADDING_RANGE_LIMIT) {
        Some(element) => one_stored(element, PIXEL_PADDING_RANGE_LIMIT, signed)?,
        None => None,
    };
    let Some(value) = value else {
        if limit.is_some() {
            return Err(FrameOpenError::PaddingLimitWithoutValue);
        }
        return Ok(None);
    };
    if let Some(limit) = limit {
        let ordered = match photometric {
            PhotometricInterpretation::Monochrome1 => value >= limit,
            PhotometricInterpretation::Monochrome2
            | PhotometricInterpretation::PaletteColor
            | PhotometricInterpretation::Rgb
            | PhotometricInterpretation::YbrFull
            | PhotometricInterpretation::YbrFull422
            | PhotometricInterpretation::YbrPartial422
            | PhotometricInterpretation::YbrPartial420
            | PhotometricInterpretation::YbrIct
            | PhotometricInterpretation::YbrRct
            | PhotometricInterpretation::Xyb => value <= limit,
        };
        if !ordered {
            return Err(FrameOpenError::PaddingOrder);
        }
    }
    Ok(Some(PaddingRange { value, limit }))
}

fn lossy_of(metadata: &MetadataSet) -> Result<LossyFlag, FrameOpenError> {
    let Some(element) = metadata.get(LOSSY_IMAGE_COMPRESSION) else {
        return Ok(LossyFlag::Absent);
    };
    let Some(code) = one_code(element, LOSSY_IMAGE_COMPRESSION)? else {
        return Ok(LossyFlag::Absent);
    };
    match code {
        "00" => Ok(LossyFlag::Lossless),
        "01" => Ok(LossyFlag::Lossy),
        _ => Err(FrameOpenError::LossyCode),
    }
}

fn burned_in_of(metadata: &MetadataSet) -> Result<BurnedInFlag, FrameOpenError> {
    let Some(element) = metadata.get(BURNED_IN_ANNOTATION) else {
        return Ok(BurnedInFlag::Absent);
    };
    let Some(code) = one_code(element, BURNED_IN_ANNOTATION)? else {
        return Ok(BurnedInFlag::Absent);
    };
    match code {
        "NO" => Ok(BurnedInFlag::No),
        "YES" => Ok(BurnedInFlag::Yes),
        _ => Err(FrameOpenError::BurnedInCode),
    }
}

fn private_creators_of(metadata: &MetadataSet) -> Result<Vec<PrivateCreator>, FrameOpenError> {
    let mut creators = Vec::new();
    for (tag, element) in metadata.iter() {
        if !private_creator_element(tag) {
            continue;
        }
        let MetadataValue::Text(_) = element.value() else {
            continue;
        };
        let Some(text) = one_code(element, tag)? else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let Ok(slot) = u8::try_from(tag.1) else {
            continue;
        };
        creators.push(PrivateCreator {
            group: tag.0,
            slot,
            creator: text.to_owned(),
        });
    }
    Ok(creators)
}

/// PS3.5 7.8.1. Groups 0001, 0003, 0005, 0007 and FFFF are not private slots.
fn private_creator_element(tag: Tag) -> bool {
    if !odd_private_group(tag.0) {
        return false;
    }
    (0x0010..=0x00FF).contains(&tag.1)
}

fn private_data_element(group: u16, element: u16) -> bool {
    if !odd_private_group(group) || element < 0x1000 {
        return false;
    }
    let slot = element >> 8;
    (0x10..=0xFF).contains(&slot)
}

fn odd_private_group(group: u16) -> bool {
    group % 2 == 1
        && group != 0x0001
        && group != 0x0003
        && group != 0x0005
        && group != 0x0007
        && group != 0xFFFF
}

/// PS3.3 C.11.2.1.1. The second descriptor value is signed when the VOI input
/// may be negative. A Modality LUT makes that value unsigned. Absent rescale
/// follows Pixel Representation. Specified rescale is signed when the stored
/// pixels are signed or either rescale term is negative.
fn voi_input_is_signed(
    pixel_signed: bool,
    modality_lut: bool,
    slope: Option<f32>,
    intercept: Option<f32>,
) -> bool {
    if modality_lut {
        return false;
    }
    if slope.is_none() && intercept.is_none() {
        return pixel_signed;
    }
    pixel_signed
        || slope.is_some_and(|value| value < 0.0)
        || intercept.is_some_and(|value| value < 0.0)
}

fn optional_lut(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    sequence_tag: Tag,
    signed: bool,
) -> Result<Option<LutDescriptor>, FrameOpenError> {
    let Some(element) = resolved(multi, frame, group, sequence_tag)? else {
        return Ok(None);
    };
    lut_of_element(element, sequence_tag, signed)
}

/// The first item of a present LUT Sequence `element` read as a table, or
/// `None` for an element with no value, the reading [`optional_lut`] makes.
pub(crate) fn lut_of_element(
    element: &MetadataElement,
    sequence_tag: Tag,
    signed: bool,
) -> Result<Option<LutDescriptor>, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(None),
        MetadataValue::Sequence(items) => {
            let Some(item) = items.first() else {
                return Err(attribute(sequence_tag));
            };
            let descriptor = item
                .get(LUT_DESCRIPTOR)
                .ok_or_else(|| attribute(LUT_DESCRIPTOR))?;
            let data = item.get(LUT_DATA).ok_or_else(|| attribute(LUT_DATA))?;
            Ok(Some(lut_descriptor(descriptor, data, signed)?))
        }
        _ => Err(attribute(sequence_tag)),
    }
}

/// The LUT Data values in a LUT Sequence element's first item, read without
/// building the table, F-300. `None` when the element is not that shape,
/// which the full reading then refuses by name.
pub(crate) fn lut_data(element: &MetadataElement) -> Option<&[u16]> {
    let MetadataValue::Sequence(items) = element.value() else {
        return None;
    };
    match items.first()?.get(LUT_DATA)?.value() {
        MetadataValue::Unsigned16(values) => Some(values),
        _ => None,
    }
}

/// Whether a present LUT Sequence element holds an item. A zero-length
/// element is absent, a sequence with no item refuses, PS3.3 C.11.1 and
/// C.11.2 make both Type 1C.
fn sequence_present(element: &MetadataElement, sequence_tag: Tag) -> Result<bool, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(false),
        MetadataValue::Sequence(items) if items.is_empty() => Err(attribute(sequence_tag)),
        MetadataValue::Sequence(_) => Ok(true),
        _ => Err(attribute(sequence_tag)),
    }
}

fn lut_descriptor(
    descriptor: &MetadataElement,
    data: &MetadataElement,
    second_is_signed: bool,
) -> Result<LutDescriptor, FrameOpenError> {
    let [entry_count, first_raw, bits_raw] = descriptor_words(descriptor)?;
    let values = unsigned_list(data, LUT_DATA)?.ok_or_else(|| attribute(LUT_DATA))?;
    let mut mapped = Vec::with_capacity(values.len());
    for value in values {
        mapped.push(f32::from(*value));
    }
    let bits = u8::try_from(bits_raw).map_err(|_| attribute(LUT_DESCRIPTOR))?;
    // PS3.3 C.11.1.1.1 and C.11.2.1.1. The first and third values stay unsigned
    // even when Explicit VR stores the whole descriptor as SS.
    let first = stored_from_u16(first_raw, second_is_signed);
    LutDescriptor::new(entry_count, first, bits, mapped).map_err(map_pixel)
}

fn descriptor_words(element: &MetadataElement) -> Result<[u16; 3], FrameOpenError> {
    match element.value() {
        MetadataValue::Unsigned16(values) => three_words(values),
        MetadataValue::Signed16(values) => match values.as_slice() {
            [entry_count, first_raw, bits_raw] => Ok([
                u16::from_le_bytes(entry_count.to_le_bytes()),
                u16::from_le_bytes(first_raw.to_le_bytes()),
                u16::from_le_bytes(bits_raw.to_le_bytes()),
            ]),
            _ => Err(attribute(LUT_DESCRIPTOR)),
        },
        _ => Err(attribute(LUT_DESCRIPTOR)),
    }
}

fn three_words(words: &[u16]) -> Result<[u16; 3], FrameOpenError> {
    match words {
        [entry_count, first_raw, bits_raw] => Ok([*entry_count, *first_raw, *bits_raw]),
        _ => Err(attribute(LUT_DESCRIPTOR)),
    }
}

fn optional_decimals(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    tag: Tag,
) -> Result<Option<Vec<f32>>, FrameOpenError> {
    let Some(element) = resolved(multi, frame, group, tag)? else {
        return Ok(None);
    };
    decimal_list(element, tag)
}

fn one_decimal(values: Option<Vec<f32>>, tag: Tag) -> Result<Option<f32>, FrameOpenError> {
    match values {
        None => Ok(None),
        Some(values) => match values.as_slice() {
            [value] => Ok(Some(*value)),
            _ => Err(attribute(tag)),
        },
    }
}

fn decimal_list(element: &MetadataElement, tag: Tag) -> Result<Option<Vec<f32>>, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(None),
        MetadataValue::Text(_) => {
            let texts = element.semantic_text().ok_or_else(|| attribute(tag))?;
            if texts.iter().all(|text| text.is_empty()) {
                return Ok(None);
            }
            let mut values = Vec::with_capacity(texts.len());
            for text in texts {
                if text.is_empty() {
                    return Err(attribute(tag));
                }
                let value = text.parse::<f32>().map_err(|_| attribute(tag))?;
                if !value.is_finite() {
                    return Err(attribute(tag));
                }
                values.push(value);
            }
            Ok(Some(values))
        }
        _ => Err(attribute(tag)),
    }
}

fn one_code(element: &MetadataElement, tag: Tag) -> Result<Option<&str>, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(None),
        MetadataValue::Text(_) => {
            let texts = element.semantic_text().ok_or_else(|| attribute(tag))?;
            match texts.as_slice() {
                [] | [""] => Ok(None),
                [text] => Ok(Some(*text)),
                _ => Err(attribute(tag)),
            }
        }
        _ => Err(attribute(tag)),
    }
}

fn unsigned_list(element: &MetadataElement, tag: Tag) -> Result<Option<&[u16]>, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(None),
        MetadataValue::Unsigned16(values) => Ok(Some(values)),
        _ => Err(attribute(tag)),
    }
}

fn one_stored(
    element: &MetadataElement,
    tag: Tag,
    signed: bool,
) -> Result<Option<i32>, FrameOpenError> {
    match element.value() {
        MetadataValue::Empty => Ok(None),
        MetadataValue::Unsigned16(values) => match values.as_slice() {
            [value] => Ok(Some(stored_from_u16(*value, signed))),
            _ => Err(attribute(tag)),
        },
        MetadataValue::Signed16(values) => match values.as_slice() {
            [value] => Ok(Some(i32::from(*value))),
            _ => Err(attribute(tag)),
        },
        _ => Err(attribute(tag)),
    }
}

fn stored_from_u16(value: u16, signed: bool) -> i32 {
    if signed {
        i32::from(i16::from_le_bytes(value.to_le_bytes()))
    } else {
        i32::from(value)
    }
}

fn map_pixel(_error: PixelError) -> FrameOpenError {
    FrameOpenError::Chain
}

/// The narrow declarations one prepared video instance carries, PS3.3
/// C.7.6.3.3 and C.7.6.6. These are the pixel description's scalars and the
/// Number of Frames, read with exact VR and VM1, and nothing else: no DICOM
/// identity, no metadata mirror and no attribute value beyond these numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoInstanceDeclarations {
    /// Rows (0028,0010), US, nonzero.
    pub rows: u16,
    /// Columns (0028,0011), US, nonzero.
    pub columns: u16,
    /// Number of Frames (0028,0008), IS, one positive value in the signed32
    /// range, required for the Multi-frame Module, C.7.6.6.
    pub number_of_frames: u32,
    /// Planar Configuration (0028,0006), US, present when the pixel
    /// description requires it. `None` when the object carries one sample,
    /// whose sections declare no Planar Configuration rule.
    pub planar_configuration: Option<u16>,
    /// Bits Allocated (0028,0100), US.
    pub bits_allocated: u16,
    /// Samples per Pixel (0028,0002), US.
    pub samples_per_pixel: u16,
}

/// A patient-safe failure of one Part 10 video instance preparation.
///
/// No variant retains input bytes, attribute values, instance identifiers or
/// upstream tokens. An attribute or layout refusal names its tag, a parse
/// failure names the parser's own class, and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PreparedVideoError {
    /// The Part 10 envelope or data set did not parse.
    #[error("the Part 10 body did not parse: {0}")]
    Parse(#[from] crate::ParseError),
    /// A required attribute is absent, malformed, or failed its layout
    /// validation, named by tag. C.7.6.3.3's pixel description and C.7.6.6's
    /// Number of Frames.
    #[error("DICOM attribute ({group:#06x},{element:#06x}) is not a usable video declaration")]
    Attribute {
        /// Group number.
        group: u16,
        /// Element number.
        element: u16,
    },
    /// The object's attributes could not be projected.
    #[error("the object metadata could not be projected")]
    Projection,
    /// Pixel Data is absent or is not encapsulated, so there is no stream.
    #[error("Pixel Data is absent or is not encapsulated")]
    NotEncapsulated,
    /// The encapsulated Pixel Data holds no fragment bytes.
    #[error("the encapsulated Pixel Data holds no fragment bytes")]
    EmptyStream,
    /// The transfer syntax is not one of the sixteen video ones.
    #[error("the transfer syntax is not one of the video transfer syntaxes")]
    NotVideoTransferSyntax,
    /// The Photometric Interpretation was refused by the existing video
    /// policy, `video_stream`'s own gate.
    #[error("the photometric interpretation was refused by the video policy")]
    Photometric,
}

/// One prepared video instance: the owned extracted stream, the parsed
/// object's own transfer syntax UID and Bits Stored, and the narrow
/// declarations the stream disagreement checks read.
///
/// The UID is the one [`ParsedDicom::transfer_syntax`] resolved, so a caller
/// cannot open this stream under another file's identity. The stream is the
/// same bytes [`video_stream`] extracts, through the same A.4 and fragment
/// concatenation policy.
#[derive(Debug)]
pub struct PreparedVideoInstance {
    stream: VideoStreamBytes,
    transfer_syntax_uid: &'static str,
    bits_stored: u16,
    declarations: VideoInstanceDeclarations,
}

impl PreparedVideoInstance {
    /// The extracted stream bytes.
    #[must_use]
    pub fn stream(&self) -> &VideoStreamBytes {
        &self.stream
    }

    /// Consume the instance and return the stream bytes.
    #[must_use]
    pub fn into_stream(self) -> Vec<u8> {
        self.stream.into_bytes()
    }

    /// The parsed object's own transfer syntax UID, one of the sixteen.
    #[must_use]
    pub const fn transfer_syntax_uid(&self) -> &'static str {
        self.transfer_syntax_uid
    }

    /// Bits Stored (0028,0101), the depth the open checks, PS3.5 8.2.8.
    #[must_use]
    pub const fn bits_stored(&self) -> u16 {
        self.bits_stored
    }

    /// The narrow declarations the disagreement checks read.
    #[must_use]
    pub const fn declarations(&self) -> VideoInstanceDeclarations {
        self.declarations
    }
}

const ROWS: Tag = Tag(0x0028, 0x0010);
const COLUMNS: Tag = Tag(0x0028, 0x0011);
const SAMPLES_PER_PIXEL: Tag = Tag(0x0028, 0x0002);
const PLANAR_CONFIGURATION: Tag = Tag(0x0028, 0x0006);
const BITS_ALLOCATED: Tag = Tag(0x0028, 0x0100);
const BITS_STORED: Tag = Tag(0x0028, 0x0101);
const HIGH_BIT: Tag = Tag(0x0028, 0x0102);
const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);

/// One required unsigned scalar, exact VR and VM1, C.7.6.3.3.
fn one_unsigned_scalar(metadata: &MetadataSet, tag: Tag) -> Result<u16, PreparedVideoError> {
    let Some(element) = metadata.get(tag) else {
        return Err(attribute_error(tag));
    };
    if element.vr() != dicom_core::VR::US {
        return Err(attribute_error(tag));
    }
    match element.value() {
        MetadataValue::Unsigned16(values) => match values.as_slice() {
            [value] => Ok(*value),
            _ => Err(attribute_error(tag)),
        },
        _ => Err(attribute_error(tag)),
    }
}

/// Prepare one encoded Part 10 video instance for the stream route.
///
/// This is the whole native composition of the local Part 10 input seam:
/// [`parse_part10_with_limits`] with the caller's own decoded data-set cap,
/// [`project_metadata`], and [`video_stream`] with the top-level Pixel Data
/// and UID of the SAME parsed object, so the sixteen-UID gate, the
/// photometric policy, the fragment concatenation and the A.4 Total Length
/// behaviour are this provider's own and are never re-derived by a caller.
/// No JS attribute or UID can override what is parsed here.
///
/// The declarations are then validated once: the pixel description's
/// required scalars with exact VR and VM1, Rows and Columns nonzero, a
/// present usable Number of Frames IS with one positive value in the
/// signed32 range, [`StoredBits`] over the bit layout and [`SampleLayout`]
/// over the channel and photometric combination. A signed-colour
/// declaration is an unsupported-layout refusal, because the video
/// conversion accepts unsigned input. Preparation performs no pixel
/// conversion and retains no metadata beyond [`VideoInstanceDeclarations`].
///
/// The parsed object and its projection are dropped before this returns.
///
/// # Errors
///
/// [`PreparedVideoError::Parse`] for a malformed Part 10 body,
/// [`PreparedVideoError::Attribute`] for a required declaration that is
/// absent, malformed or fails [`StoredBits`] or [`SampleLayout`],
/// [`PreparedVideoError::NotEncapsulated`] and
/// [`PreparedVideoError::EmptyStream`] for a Pixel Data with no extractable
/// stream, and [`PreparedVideoError::NotVideoTransferSyntax`] and
/// [`PreparedVideoError::Photometric`] from [`video_stream`]'s own gate,
/// which name a recognised still image and a refused photometric code
/// respectively.
pub fn prepare_video_instance(
    bytes: &[u8],
    decoded_dataset_max: usize,
) -> Result<PreparedVideoInstance, PreparedVideoError> {
    let limits = ParseLimits {
        decoded_dataset_max,
    };
    let parsed = parse_part10_with_limits(bytes, &limits)?;
    prepare_parsed_video_instance(&parsed)
}

/// Prepare one already parsed object, the same composition as
/// [`prepare_video_instance`] past the parse.
///
/// # Errors
///
/// The same errors as [`prepare_video_instance`], past
/// [`PreparedVideoError::Parse`].
pub fn prepare_parsed_video_instance(
    parsed: &ParsedDicom,
) -> Result<PreparedVideoInstance, PreparedVideoError> {
    let transfer_syntax_uid = parsed.transfer_syntax().uid();
    let metadata = project_metadata(parsed).map_err(|_| PreparedVideoError::Projection)?;
    let element = parsed
        .object()
        .get(PIXEL_DATA)
        .ok_or(PreparedVideoError::NotEncapsulated)?;
    let stream = video_stream(&metadata, element.value(), transfer_syntax_uid)
        .map_err(map_video_stream_error)?;

    // The pixel description's required scalars, C.7.6.3.3, exact VR and VM1.
    let rows = one_unsigned_scalar(&metadata, ROWS)?;
    let columns = one_unsigned_scalar(&metadata, COLUMNS)?;
    let samples_per_pixel = one_unsigned_scalar(&metadata, SAMPLES_PER_PIXEL)?;
    let bits_allocated = one_unsigned_scalar(&metadata, BITS_ALLOCATED)?;
    let bits_stored = one_unsigned_scalar(&metadata, BITS_STORED)?;
    let high_bit = one_unsigned_scalar(&metadata, HIGH_BIT)?;
    let pixel_representation = one_unsigned_scalar(&metadata, PIXEL_REPRESENTATION)?;
    // Planar Configuration is conditional on more than one sample,
    // C.7.6.3.3. A usable scalar is read when required; a single-component
    // stream's sections declare no rule for it, so an absent one is `None`.
    let planar_configuration = if samples_per_pixel > 1 {
        Some(one_unsigned_scalar(&metadata, PLANAR_CONFIGURATION)?)
    } else {
        None
    };
    if rows == 0 || columns == 0 {
        return Err(PreparedVideoError::Attribute {
            group: if rows == 0 { ROWS.0 } else { COLUMNS.0 },
            element: if rows == 0 { ROWS.1 } else { COLUMNS.1 },
        });
    }
    // Number of Frames is required for the Multi-frame Module and positive,
    // C.7.6.6. Presence is this provider's own requirement, checked before
    // the shared value parser, whose absent default of one stays the
    // still-image caller's policy and never stands in for a missing
    // declaration here.
    if metadata.get(NUMBER_OF_FRAMES).is_none() {
        return Err(PreparedVideoError::Attribute {
            group: NUMBER_OF_FRAMES.0,
            element: NUMBER_OF_FRAMES.1,
        });
    }
    let number_of_frames = parse_frame_count(&metadata)
        .ok()
        .and_then(|count| u32::try_from(count).ok())
        .ok_or(PreparedVideoError::Attribute {
            group: NUMBER_OF_FRAMES.0,
            element: NUMBER_OF_FRAMES.1,
        })?;
    // The bit layout and the channel combination, validated by the shared
    // validators whose contracts apply, not by a copied check block. A
    // signed-colour declaration is an unsupported layout, because the
    // current video conversion accepts unsigned input, and that is a named
    // refusal rather than a new signed conversion.
    let representation = match pixel_representation {
        0 => PixelRepresentation::Unsigned,
        _ => {
            return Err(PreparedVideoError::Attribute {
                group: PIXEL_REPRESENTATION.0,
                element: PIXEL_REPRESENTATION.1,
            });
        }
    };
    StoredBits::new(
        u8::try_from(bits_allocated).map_err(|_| attribute_error(BITS_ALLOCATED))?,
        u8::try_from(bits_stored).map_err(|_| attribute_error(BITS_STORED))?,
        u8::try_from(high_bit).map_err(|_| attribute_error(HIGH_BIT))?,
        representation,
    )
    .map_err(stored_bits_tag)?;
    let photometric =
        photometric_of(&metadata, syntax_route(parsed)).map_err(map_video_stream_error)?;
    // The declared Planar Configuration is recorded for the disagreement
    // checks and never reinterprets the encapsulated stream, whose component
    // layout its own section specifies, PS3.5 8.2.7. The conversion's own
    // layout is the interleaved stream layout for a three-sample object, and
    // a single-component object carries no planar layout at all.
    let planar_layout = if samples_per_pixel == 1 {
        None
    } else {
        Some(PlanarConfiguration::Interleaved)
    };
    SampleLayout::new(
        u8::try_from(samples_per_pixel).map_err(|_| attribute_error(SAMPLES_PER_PIXEL))?,
        photometric,
        planar_layout,
    )
    .map_err(|_| attribute_error(SAMPLES_PER_PIXEL))?;
    Ok(PreparedVideoInstance {
        stream,
        transfer_syntax_uid,
        bits_stored,
        declarations: VideoInstanceDeclarations {
            rows,
            columns,
            number_of_frames,
            planar_configuration,
            bits_allocated,
            samples_per_pixel,
        },
    })
}

fn attribute_error(tag: Tag) -> PreparedVideoError {
    PreparedVideoError::Attribute {
        group: tag.0,
        element: tag.1,
    }
}

/// The tag one shared [`StoredBits`] validation class names, PS3.3
/// C.7.6.3.3. The shared constructor's own contract returns exactly the
/// three named classes, so each names the attribute it actually read: the
/// container width names Bits Allocated, the meaningful-bit width names
/// Bits Stored, and the most-significant-bit position names High Bit. The
/// fallthrough arm is unreachable from that constructor and exists only
/// because [`PixelError`] is wider than it, naming the container attribute
/// as the bit layout's own anchor rather than inventing a class.
fn stored_bits_tag(error: PixelError) -> PreparedVideoError {
    match error {
        PixelError::UnsupportedBitsAllocated => attribute_error(BITS_ALLOCATED),
        PixelError::InvalidBitsStored => attribute_error(BITS_STORED),
        PixelError::InvalidHighBit => attribute_error(HIGH_BIT),
        _ => attribute_error(BITS_ALLOCATED),
    }
}

fn map_video_stream_error(error: FrameOpenError) -> PreparedVideoError {
    match error {
        FrameOpenError::NotVideoTransferSyntax => PreparedVideoError::NotVideoTransferSyntax,
        FrameOpenError::NotVideoPhotometric
        | FrameOpenError::Photometric
        | FrameOpenError::VideoOnlyPhotometric => PreparedVideoError::Photometric,
        FrameOpenError::NotEncapsulated => PreparedVideoError::NotEncapsulated,
        FrameOpenError::EmptyStream => PreparedVideoError::EmptyStream,
        FrameOpenError::Attribute { group, element } => {
            PreparedVideoError::Attribute { group, element }
        }
        _ => PreparedVideoError::Projection,
    }
}

/// Project every element except Pixel Data.
///
/// `MetadataSet::from_object` keeps an explicit OW payload and refuses an
/// encapsulated Pixel Sequence. Frame open skips Pixel Data and the float
/// pixel data elements, so those bytes are not copied into this projection.
/// Series assembly uses the same projection, and so does the video route,
/// whose `video_stream` takes it beside the Pixel Data element itself.
///
/// # Errors
///
/// [`FrameOpenError::Metadata`] when a projected element cannot insert.
pub fn project_metadata(parsed: &ParsedDicom) -> Result<MetadataSet, FrameOpenError> {
    project_elements(parsed.object().iter(), None)
}

/// Project the top-level and shared metadata plus only the addressed per-frame groups.
///
/// The original sequence cardinality and frame indices remain available for
/// validation. Unselected items are empty and must never be used as evidence.
///
/// # Errors
///
/// Returns a metadata error when one of the selected elements cannot insert.
pub fn project_selected_frame_metadata(
    parsed: &ParsedDicom,
    frames: impl IntoIterator<Item = u32>,
) -> Result<MetadataSet, FrameOpenError> {
    let selected = frames.into_iter().collect::<BTreeSet<_>>();
    project_elements(parsed.object().iter(), Some(&selected))
}

fn project_item(
    item: &InMemDicomObject<StandardDataDictionary>,
) -> Result<MetadataSet, FrameOpenError> {
    project_elements(item.iter(), None)
}

fn project_elements<'a>(
    elements: impl Iterator<Item = &'a InMemElement<StandardDataDictionary>>,
    selected: Option<&BTreeSet<u32>>,
) -> Result<MetadataSet, FrameOpenError> {
    let mut metadata = MetadataSet::new();
    for element in elements {
        let tag = element.header().tag;
        if tag == PIXEL_DATA || tag == FLOAT_PIXEL_DATA || tag == DOUBLE_FLOAT_PIXEL_DATA {
            continue;
        }
        let projected = match element.value() {
            DicomValue::Primitive(value) => MetadataElement::from_primitive(element.vr(), value),
            DicomValue::Sequence(sequence) => {
                let mut items = Vec::with_capacity(sequence.items().len());
                let selection = selected.filter(|_| tag == PER_FRAME_GROUPS);
                for (frame, item) in sequence.items().iter().enumerate() {
                    let include = selection.is_none_or(|set| {
                        u32::try_from(frame).is_ok_and(|index| set.contains(&index))
                    });
                    items.push(if include {
                        project_item(item)?
                    } else {
                        MetadataSet::new()
                    });
                }
                MetadataElement::sequence(items)
            }
            DicomValue::PixelSequence(_) => continue,
        };
        metadata
            .insert(tag, projected)
            .map_err(|_| FrameOpenError::Metadata)?;
    }
    Ok(metadata)
}

#[cfg(test)]
mod tests {
    use super::{MPEG2_VIDEO_SYNTAXES, VIDEO_TRANSFER_SYNTAXES};

    /// The gate's list and the codec registry's catalogue must agree, over
    /// every UID either knows. The registry is the authority on what is
    /// known: a video UID reports `Capability::Stream` exactly when this
    /// reader's gate opens `YBR_PARTIAL_420` for it. The dev dependency is
    /// the link, so the two lists cannot drift apart silently. The `all`
    /// assertion closes the reverse direction, a gate UID the registry does
    /// not know at all, and the last two keep the `MONOCHROME2` subset
    /// inside the gate.
    #[test]
    fn the_video_syntax_gate_matches_the_codec_registry() {
        let registry = ocelli_codec::Registry::new();
        for uid in ocelli_codec::KNOWN_TRANSFER_SYNTAXES {
            let gated = VIDEO_TRANSFER_SYNTAXES.contains(uid);
            assert_eq!(
                gated,
                registry.capability(uid) == ocelli_codec::Capability::Stream,
                "{uid}"
            );
        }
        assert_eq!(VIDEO_TRANSFER_SYNTAXES.len(), 16);
        assert!(
            VIDEO_TRANSFER_SYNTAXES
                .iter()
                .all(|uid| registry.capability(uid) == ocelli_codec::Capability::Stream)
        );
        assert!(MPEG2_VIDEO_SYNTAXES.len() == 4);
        assert!(
            MPEG2_VIDEO_SYNTAXES
                .iter()
                .all(|uid| VIDEO_TRANSFER_SYNTAXES.contains(uid))
        );
    }
}
