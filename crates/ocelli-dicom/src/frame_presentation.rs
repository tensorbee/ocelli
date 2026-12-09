//! Shared per-frame presentation resolvers over [`MultiframeMetadata`].
//!
//! PS3.3 C.7.6.16.2.9 (Pixel Value Transformation Sequence) and
//! C.7.6.16.2.10 (Frame VOI LUT Sequence) let an enhanced instance declare
//! rescale and window values per frame. Resolution follows PS3.3 C.7.6.16:
//! the frame's own functional group answers first, then the Shared
//! Functional Groups item, then a top-level attribute where the owning
//! module permits the fallback, which is [`TopLevelFallback::Allowed`] for
//! every function here, the same fallback the folder viewer's preview and
//! value readers apply.
//!
//! This module holds the one copy of the resolution and policy the decode
//! route and the local preview and value readers share. Its window and
//! rescale readers deliberately do not unify with `ocelli_dicom::open_frame`,
//! whose reading differs by policy and not by arithmetic: `open_frame` reads
//! its window at slot 0 and refuses a partly empty multi-value where the
//! position-paired slots here keep empty values in place per PS3.3
//! C.11.2.1.2.2. The two LUT item readers, [`frame_modality_lut`] and
//! [`frame_voi_lut`], are the exception since F-300: they return
//! `open_frame`'s own reading of a Modality LUT Sequence and a VOI LUT
//! Sequence item, shared rather than copied, so the remote route and the
//! local route build the same stage 1 and stage 2 tables.
//! [`frame_has_modality_lut_sequence`] still reports presence alone for a
//! caller that refuses the sequence by name. The agreement fixture in
//! `crates/ocelli-dicom/tests/frame_presentation.rs` pins the two readings
//! to each other on the complete-group case their policies share.

use dicom_core::Tag;

use crate::{
    MetadataValue, MultiframeError, MultiframeMetadata, TopLevelFallback, parse_decimal_string,
};
use ocelli_pixel::{LutDescriptor, VoiFunction};

/// A per-frame presentation resolution or policy refusal.
///
/// Attribute-level refusals, a frame or group that cannot be read and a
/// value that is not usable text or a decimal representable as finite `f32`,
/// are [`Self::Attribute`].
/// Policy refusals over readable values, a half rescale pair and a VOI LUT
/// Function code that is not one
/// of the three, are [`Self::Window`]. A caller maps them onto its own
/// refusal vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FramePresentationError {
    /// The frame, group or attribute is missing or not usable.
    #[error("the functional-group attribute is missing or not usable")]
    Attribute,
    /// The resolved values are readable and the policy refuses them.
    #[error("the window or presentation policy refuses these values")]
    Window,
}

impl From<MultiframeError> for FramePresentationError {
    fn from(_: MultiframeError) -> Self {
        Self::Attribute
    }
}

/// Narrow one parsed Decimal String to `f32`.
///
/// PS3.5 6.2's grammar keeps only finite decimals, so the input is finite.
/// For a finite `f64` this cast is the IEEE round-ties-to-even narrowing
/// with a signed infinity past the finite `f32` range, the same narrowing
/// the folder viewer's preview applies through its own helper. The policy
/// functions refuse a non-finite narrowed result as an attribute error. A
/// finite decimal such as `3.5E38` can overflow the narrower `f32` range.
#[allow(clippy::cast_possible_truncation)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Resolve one attribute to its winning element, PS3.3 C.7.6.16.
///
/// The one lookup every resolver here goes through: the frame's own
/// functional group answers first, then the shared item, then the
/// top-level fallback the local callers permit. Structural failures are
/// attribute refusals.
fn resolve_element<'a>(
    multi: &'a MultiframeMetadata<'a>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<Option<&'a crate::MetadataElement>, FramePresentationError> {
    let found = multi
        .resolve(frame, group, attribute, TopLevelFallback::Allowed)
        .map_err(FramePresentationError::from)?;
    Ok(found.map(|resolved| resolved.element()))
}

/// Whether the attribute is present for the frame, wherever it stands.
///
/// PS3.3 C.7.6.16. The frame's own group, then the shared item, then the
/// top-level fallback. A zero-length element counts as present, the same
/// answer the local caller's sequence refusals read.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read.
pub fn group_has(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<bool, FramePresentationError> {
    Ok(resolve_element(multi, frame, group, attribute)?.is_some())
}

/// Every stored value of a multi-valued attribute, empty ones included.
///
/// PS3.3 C.11.2.1.2.2 pairs Window Center, Window Width and Window Center
/// and Width Explanation by position, so a reader that dropped an empty
/// value would move every later pair onto the wrong label. Absent and
/// zero-length give no slot. A value that is not text is refused.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read, or when the resolved value is not text.
pub fn resolved_slots(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<Vec<String>, FramePresentationError> {
    let Some(element) = resolve_element(multi, frame, group, attribute)? else {
        return Ok(Vec::new());
    };
    if matches!(element.value(), MetadataValue::Empty) {
        return Ok(Vec::new());
    }
    let Some(parts) = element.semantic_text() else {
        return Err(FramePresentationError::Attribute);
    };
    Ok(parts.into_iter().map(str::to_owned).collect())
}

/// The attribute's stored values as decimals, empty parts skipped.
///
/// A zero-length element is present and carries no number, which means the
/// same as an absent attribute. Any other non-text value is refused.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read, when the resolved value is not text, or when a stored
/// part is not a finite PS3.5 6.2 Decimal String.
pub fn resolved_decimals(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<Vec<f32>, FramePresentationError> {
    let Some(element) = resolve_element(multi, frame, group, attribute)? else {
        return Ok(Vec::new());
    };
    // A zero-length element is present and carries no number. It means the
    // same as an absent attribute. Any other non-text value is refused.
    if matches!(element.value(), MetadataValue::Empty) {
        return Ok(Vec::new());
    }
    let Some(parts) = element.semantic_text() else {
        return Err(FramePresentationError::Attribute);
    };
    let mut values = Vec::new();
    for part in parts {
        if part.is_empty() {
            continue;
        }
        let parsed = parse_decimal_string(part).ok_or(FramePresentationError::Attribute)?;
        let value = narrow(parsed);
        if !value.is_finite() {
            return Err(FramePresentationError::Attribute);
        }
        values.push(value);
    }
    Ok(values)
}

/// [`resolved_slots`] read as decimals. An empty value is `None` in its
/// slot. Any other value that is not a finite decimal is refused.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read, when the resolved value is not text, or when a stored
/// slot is neither empty nor a finite PS3.5 6.2 Decimal String.
pub fn decimal_slots(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<Vec<Option<f32>>, FramePresentationError> {
    let mut slots = Vec::new();
    for part in resolved_slots(multi, frame, group, attribute)? {
        if part.is_empty() {
            slots.push(None);
            continue;
        }
        let parsed = parse_decimal_string(&part).ok_or(FramePresentationError::Attribute)?;
        let value = narrow(parsed);
        if !value.is_finite() {
            return Err(FramePresentationError::Attribute);
        }
        slots.push(Some(value));
    }
    Ok(slots)
}

/// The first non-empty stored text of the attribute, or `None`.
///
/// A zero-length element is present and carries no token, which means the
/// same as an absent attribute. Any other non-text value is refused.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read, or when the resolved value is not text.
pub fn resolved_text(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    group: Tag,
    attribute: Tag,
) -> Result<Option<String>, FramePresentationError> {
    let Some(element) = resolve_element(multi, frame, group, attribute)? else {
        return Ok(None);
    };
    // A zero-length element is present and carries no token. It means the
    // same as an absent attribute. Any other non-text value is refused.
    if matches!(element.value(), MetadataValue::Empty) {
        return Ok(None);
    }
    let Some(parts) = element.semantic_text() else {
        return Err(FramePresentationError::Attribute);
    };
    Ok(parts
        .into_iter()
        .find(|part| !part.is_empty())
        .map(str::to_owned))
}

/// The frame's rescale slope and intercept, PS3.3 C.7.6.16.2.9 and C.11.1.
///
/// The frame's own Pixel Value Transformation Sequence answers first and
/// the top level is the fallback. An absent slope and intercept are the
/// identity, one side of the pair without the other is refused, and a
/// non-finite value is refused.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read or a value is not a usable decimal.
/// [`FramePresentationError::Window`] for a half pair.
/// [`FramePresentationError::Attribute`] for a decimal outside finite `f32`.
pub fn frame_rescale(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<(f32, f32), FramePresentationError> {
    let slope = resolved_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_SLOPE)?;
    let intercept = resolved_decimals(multi, frame, PIXEL_VALUE_TRANSFORMATION, RESCALE_INTERCEPT)?;
    match (slope.first().copied(), intercept.first().copied()) {
        (None, None) => Ok((1.0, 0.0)),
        (Some(slope), Some(intercept)) => {
            if slope.is_finite() && intercept.is_finite() {
                Ok((slope, intercept))
            } else {
                Err(FramePresentationError::Window)
            }
        }
        _ => Err(FramePresentationError::Window),
    }
}

/// One frame's position-paired window centres and widths, empty slots kept
/// in place as `None`.
pub type WindowSlots = (Vec<Option<f32>>, Vec<Option<f32>>);

/// The frame's position-paired window centres and widths.
///
/// PS3.3 C.7.6.16.2.10 and C.11.2.1.2.2. The frame's own Frame VOI LUT
/// Sequence answers first and the top-level Window Center and Window Width
/// are the fallback. Empty slots stay in place as `None`, so the position
/// pairing survives.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read or a stored slot is not a usable decimal.
pub fn frame_window_slots(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<WindowSlots, FramePresentationError> {
    let centers = decimal_slots(multi, frame, FRAME_VOI_LUT_SEQUENCE, WINDOW_CENTER)?;
    let widths = decimal_slots(multi, frame, FRAME_VOI_LUT_SEQUENCE, WINDOW_WIDTH)?;
    Ok((centers, widths))
}

/// The frame's VOI LUT Function, PS3.3 C.7.6.16.2.10 and C.11.2.1.2.2.
///
/// A missing function is the LINEAR default. A present code that is not one
/// of the three is refused, never silently defaulted.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read. [`FramePresentationError::Window`] for an unknown code.
pub fn frame_voi_function(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<VoiFunction, FramePresentationError> {
    match resolved_text(multi, frame, FRAME_VOI_LUT_SEQUENCE, VOI_FUNCTION)? {
        None => Ok(VoiFunction::Linear),
        Some(text) if text == "LINEAR" => Ok(VoiFunction::Linear),
        Some(text) if text == "LINEAR_EXACT" => Ok(VoiFunction::LinearExact),
        Some(text) if text == "SIGMOID" => Ok(VoiFunction::Sigmoid),
        Some(_) => Err(FramePresentationError::Window),
    }
}

/// Whether the frame's Modality LUT Sequence stands, PS3.3 C.11.1.
///
/// A Modality LUT Sequence replaces rescale, so identity slope is wrong.
/// The caller refuses the frame when this answers `true`, wherever the
/// sequence stands: in the frame's own Pixel Value Transformation Sequence
/// or at the top level through the same fallback.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read.
pub fn frame_has_modality_lut_sequence(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<bool, FramePresentationError> {
    group_has(
        multi,
        frame,
        PIXEL_VALUE_TRANSFORMATION,
        MODALITY_LUT_SEQUENCE,
    )
}

/// The frame's Modality LUT Sequence item, PS3.3 C.11.1 and C.11.1.1.1.
///
/// The item a Modality LUT Sequence carries wins over Rescale Slope and
/// Rescale Intercept, so a caller builds stage 1 as
/// `ModalityTransform::new(Some(lut), ..)` and the rescale it ignores never
/// reaches the samples. The reading is `open_frame`'s own, shared rather than
/// copied: per-frame Pixel Value Transformation Sequence first, then the
/// shared item, then the top level, PS3.3 C.7.6.16, the first item of the
/// sequence, and the descriptor's second value read as SS when `signed`,
/// Pixel Representation 1, and as US otherwise, PS3.3 C.11.1.1.1.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read, when a present sequence holds no item, when the item
/// lacks its LUT Descriptor or LUT Data, or when they do not form a valid
/// descriptor (an entry count that disagrees with the data, bits per entry
/// other than 8 or 16, or an entry outside its declared bits).
pub fn frame_modality_lut(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<Option<LutDescriptor>, FramePresentationError> {
    crate::frame_open::modality_lut_item(multi, frame, signed).map_err(lut_refusal)
}

/// The frame's selected VOI LUT Sequence item, PS3.3 C.11.2 and C.11.2.1.1.
///
/// An item governs stage 2 over a Window Center and Window Width pair, the
/// rule `open_frame` already applies. The reading is `open_frame`'s own:
/// per-frame Frame VOI LUT Sequence first, then the shared item, then the
/// top level, PS3.3 C.7.6.16, and the first item selected. `signed` is Pixel
/// Representation 1. The descriptor's second value is read as SS when the
/// VOI input can be negative, PS3.3 C.11.2.1.1: unsigned after a Modality
/// LUT Sequence, the pixel representation when no rescale is declared, and
/// signed when the pixels are signed or either rescale term is negative.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] for [`frame_modality_lut`]'s
/// reasons, and when a present Rescale Slope or Rescale Intercept is not one
/// usable decimal.
pub fn frame_voi_lut(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
    signed: bool,
) -> Result<Option<LutDescriptor>, FramePresentationError> {
    crate::frame_open::voi_lut_item(multi, frame, signed).map_err(lut_refusal)
}

/// Every refusal of the shared LUT item reading is an attribute that is not
/// usable for this purpose: a frame or group that cannot be read, a missing
/// item or member, or a descriptor `ocelli-pixel` refuses. None is a policy
/// over readable values, which is what [`FramePresentationError::Window`]
/// names.
fn lut_refusal(_: crate::FrameOpenError) -> FramePresentationError {
    FramePresentationError::Attribute
}

/// The first slot holding both a centre and a width, or 0.
///
/// PS3.3 C.11.2.1.2.2. With no index the local caller's default is the
/// first slot holding both values, so a file whose first value is empty
/// still opens drawn at a later pair. When no slot holds both, the answer
/// is 0 and the caller refuses the empty selected slot itself.
#[must_use]
pub fn first_usable_window_index(centers: &[Option<f32>], widths: &[Option<f32>]) -> usize {
    (0..centers.len())
        .find(|at| {
            matches!(
                (centers.get(*at), widths.get(*at)),
                (Some(Some(_)), Some(Some(_)))
            )
        })
        .unwrap_or(0)
}

const RESCALE_SLOPE: Tag = Tag(0x0028, 0x1053);
const RESCALE_INTERCEPT: Tag = Tag(0x0028, 0x1052);
const WINDOW_CENTER: Tag = Tag(0x0028, 0x1050);
const WINDOW_WIDTH: Tag = Tag(0x0028, 0x1051);
const VOI_FUNCTION: Tag = Tag(0x0028, 0x1056);
const MODALITY_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3000);
const FRAME_VOI_LUT_SEQUENCE: Tag = Tag(0x0028, 0x9132);
const PIXEL_VALUE_TRANSFORMATION: Tag = Tag(0x0028, 0x9145);
