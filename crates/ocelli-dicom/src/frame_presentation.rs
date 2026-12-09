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
/// or at the top level through the same fallback. A zero-length element
/// counts as present. F-314: the sequence of an XA, XRF, Enhanced XA or
/// Enhanced XRF instance never stands, deviation D-39, through the one
/// resolver [`frame_modality_lut`] also reads.
///
/// # Errors
///
/// [`FramePresentationError::Attribute`] when the frame or a present group
/// cannot be read.
pub fn frame_has_modality_lut_sequence(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<bool, FramePresentationError> {
    crate::frame_open::modality_lut_element(multi, frame)
        .map(|element| element.is_some())
        .map_err(lut_refusal)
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

/// Every frame's LUT Sequence items, read once each, F-300.
///
/// `modality` and `voi` hold each distinct table once. `frames[i]` names
/// frame `i`'s tables by index into them, or carries the frame's own
/// refusal, the one [`frame_modality_lut`] or [`frame_voi_lut`] would give.
#[derive(Debug, Default)]
pub struct FrameLutTables {
    /// The distinct Modality LUT Sequence tables, PS3.3 C.11.1.
    pub modality: Vec<LutDescriptor>,
    /// The distinct VOI LUT Sequence tables, PS3.3 C.11.2.
    pub voi: Vec<LutDescriptor>,
    /// Per frame, the index of its Modality LUT table and of its VOI LUT
    /// table, `None` when it has none.
    pub frames: Vec<FrameLutIndex>,
}

/// One frame's entries in [`FrameLutTables`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameLutIndex {
    /// Index into [`FrameLutTables::modality`], or the frame's refusal.
    pub modality: Result<Option<usize>, FramePresentationError>,
    /// Index into [`FrameLutTables::voi`], or the frame's refusal.
    pub voi: Result<Option<usize>, FramePresentationError>,
}

/// The whole-instance refusal of [`frame_lut_tables`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameLutTablesError {
    /// The distinct tables would hold more than the caller's byte bound,
    /// two `f32` per entry, an input and a value.
    #[error("the frame LUT tables exceed the byte bound")]
    TooLarge,
}

/// Read frames `0..frames`' LUT Sequence items into [`FrameLutTables`].
///
/// A frame whose item equals an item already kept reuses that table without
/// reading it again. Kept items are indexed by descriptor signedness, LUT
/// Data entry count and an FNV-1a hash of the LUT Data, in an open-addressing
/// table that grows with the kept count. A shared or top-level item is the
/// same element for every frame that falls back to it, so its answer is
/// kept by identity and its LUT Data hashed once, and every per-frame item
/// is hashed once by its own frame, so the bytes hashed are at most twice
/// the LUT Data the body carries, once per signedness a shared item is read
/// with. A lookup probes at most 16 occupied slots,
/// each at most one comparison with a table of the frame's own length,
/// whatever the hash, even for LUT Data chosen to collide. Equality is
/// decided on the element itself, by identity or by value, never on the
/// hash. A table not found within the cap is read and kept again, which
/// costs only memory, and the byte bound still charges and refuses it.
/// Byte-identical per-frame items are equal values wherever they recur, so
/// an instance carrying one table, or a few alternating ones, reads each
/// once. The readings are [`frame_modality_lut`]'s and [`frame_voi_lut`]'s
/// own, including the VOI descriptor's signedness, PS3.3 C.11.2.1.1.
///
/// # Errors
///
/// [`FrameLutTablesError::TooLarge`] when the per-frame indexes, the kept
/// tables at 8 bytes per entry and the index slots together would hold more
/// than `max_bytes`, or an allocation for them fails. A frame's own refusal
/// is carried in its [`FrameLutIndex`] instead.
pub fn frame_lut_tables(
    multi: &MultiframeMetadata<'_>,
    frames: usize,
    signed: bool,
    max_bytes: usize,
) -> Result<FrameLutTables, FrameLutTablesError> {
    let mut stats = IndexStats::default();
    lut_tables_with(multi, frames, signed, max_bytes, fnv1a, &mut stats)
}

/// At most this many occupied index slots are probed per lookup.
const PROBE_CAP: usize = 16;

/// What one reading cost the index, for a test to pin.
#[derive(Debug, Default, Clone, Copy)]
struct IndexStats {
    /// Occupied slots probed, over every lookup and insertion.
    probes: usize,
    /// Kept elements compared by value.
    compared: usize,
    /// The most occupied slots one lookup probed.
    longest: usize,
    /// LUT Data bytes hashed.
    hashed: usize,
    /// The most shared and top-level answers one sequence's memo held.
    memo: usize,
    /// The most index slots held at once, both indexes together.
    slots: usize,
}

/// [`frame_lut_tables`] with the index hash supplied and the index cost
/// recorded, so a test can force collisions and pin the cost.
fn lut_tables_with(
    multi: &MultiframeMetadata<'_>,
    frames: usize,
    signed: bool,
    max_bytes: usize,
    hash: fn(&[u16]) -> u64,
    stats: &mut IndexStats,
) -> Result<FrameLutTables, FrameLutTablesError> {
    let mut tables = FrameLutTables::default();
    // The per-frame indexes are charged first, so a frame count no instance
    // could carry refuses before anything is allocated for it.
    let mut bytes = frames
        .checked_mul(size_of::<FrameLutIndex>())
        .filter(|total| *total <= max_bytes)
        .ok_or(FrameLutTablesError::TooLarge)?;
    tables
        .frames
        .try_reserve_exact(frames)
        .map_err(|_| FrameLutTablesError::TooLarge)?;
    let mut modality = KeptItems::default();
    let mut voi = KeptItems::default();
    for frame in 0..frames {
        let modality_at = match crate::frame_open::modality_lut_element(multi, frame) {
            Err(error) => Err(lut_refusal(error)),
            Ok(None) => Ok(None),
            Ok(Some((element, recurs))) => modality.kept_or_read(
                element,
                signed,
                recurs,
                crate::frame_open::MODALITY_LUT_SEQUENCE,
                &mut tables.modality,
                Budget {
                    bytes: &mut bytes,
                    max_bytes,
                    hash,
                    stats,
                },
            )?,
        };
        let voi_at = match crate::frame_open::voi_lut_element(multi, frame, signed) {
            Err(error) => Err(lut_refusal(error)),
            Ok(None) => Ok(None),
            Ok(Some((element, second_is_signed, recurs))) => voi.kept_or_read(
                element,
                second_is_signed,
                recurs,
                crate::frame_open::VOI_LUT_SEQUENCE,
                &mut tables.voi,
                Budget {
                    bytes: &mut bytes,
                    max_bytes,
                    hash,
                    stats,
                },
            )?,
        };
        tables.frames.push(FrameLutIndex {
            modality: modality_at,
            voi: voi_at,
        });
        stats.slots = stats
            .slots
            .max(modality.slots.len().saturating_add(voi.slots.len()));
        stats.memo = stats
            .memo
            .max(modality.recurring.len())
            .max(voi.recurring.len());
    }
    Ok(tables)
}

/// FNV-1a over the LUT Data values' little-endian bytes. An index only: two
/// tables with equal hashes are still compared by value.
fn fnv1a(values: &[u16]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in values.iter().flat_map(|value| value.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The shared byte bound, the hash and the cost record one reading passes
/// down.
struct Budget<'b> {
    bytes: &'b mut usize,
    max_bytes: usize,
    hash: fn(&[u16]) -> u64,
    stats: &'b mut IndexStats,
}

impl Budget<'_> {
    /// Charge `more` bytes against the bound.
    fn charge(&mut self, more: usize) -> Result<(), FrameLutTablesError> {
        *self.bytes = more
            .checked_add(*self.bytes)
            .filter(|total| *total <= self.max_bytes)
            .ok_or(FrameLutTablesError::TooLarge)?;
        Ok(())
    }
}

/// One frame's answer: the kept table's index, none, or its own refusal.
type LookupResult = Result<Option<usize>, FramePresentationError>;

/// The index key: descriptor signedness, LUT Data entry count and hash.
type KeptKey = (bool, Option<usize>, u64);

/// No kept item in this slot of [`KeptItems::slots`].
const EMPTY_SLOT: u32 = u32::MAX;

/// The items already read, in an open-addressing index keyed by
/// [`KeptKey`]. `slots` holds positions in `kept`, probed linearly from the
/// key's hash. It is empty until a first table is kept, and doubles with a
/// rehash whenever the kept items would pass half its length.
#[derive(Default)]
struct KeptItems<'a> {
    kept: Vec<(KeptKey, &'a crate::MetadataElement, usize)>,
    slots: Vec<u32>,
    /// The shared and top-level elements already resolved, with their
    /// signedness and answer. At most two elements recur per sequence, so
    /// this holds at most four, and each is hashed once.
    recurring: Vec<(&'a crate::MetadataElement, bool, LookupResult)>,
}

impl<'a> KeptItems<'a> {
    /// The index of a kept table equal to `element`, or the table read,
    /// charged and kept. A frame's own reading refusal is the inner `Err`.
    fn kept_or_read(
        &mut self,
        element: &'a crate::MetadataElement,
        second_is_signed: bool,
        recurs: bool,
        sequence_tag: Tag,
        luts: &mut Vec<LutDescriptor>,
        budget: Budget<'_>,
    ) -> Result<LookupResult, FrameLutTablesError> {
        // A shared or top-level element is the same element for every frame
        // that falls back to it, so its answer is kept by identity and its
        // data is hashed once, however the frames between interleave.
        if recurs
            && let Some(&(_, _, answer)) = self.recurring.iter().find(|(kept, signed, _)| {
                *signed == second_is_signed && core::ptr::eq(*kept, element)
            })
        {
            return Ok(answer);
        }
        let answer = self.indexed_or_read(element, second_is_signed, sequence_tag, luts, budget)?;
        if recurs {
            self.recurring
                .try_reserve(1)
                .map_err(|_| FrameLutTablesError::TooLarge)?;
            self.recurring.push((element, second_is_signed, answer));
        }
        Ok(answer)
    }

    /// [`Self::kept_or_read`] through the hashed index.
    fn indexed_or_read(
        &mut self,
        element: &'a crate::MetadataElement,
        second_is_signed: bool,
        sequence_tag: Tag,
        luts: &mut Vec<LutDescriptor>,
        mut budget: Budget<'_>,
    ) -> Result<LookupResult, FrameLutTablesError> {
        let data = crate::frame_open::lut_data(element);
        budget.stats.hashed = budget
            .stats
            .hashed
            .saturating_add(data.map_or(0, <[u16]>::len).saturating_mul(2));
        let key = (
            second_is_signed,
            data.map(<[u16]>::len),
            (budget.hash)(data.unwrap_or(&[])),
        );
        let mut found = None;
        let mut probe = self.probe(key, budget.stats);
        while let Some(position) = probe.next_occupied() {
            if let Some(&(kept_key, kept, at)) = self.kept.get(position)
                && kept_key == key
            {
                probe.stats.compared += 1;
                if core::ptr::eq(kept, element) || kept == element {
                    found = Some(at);
                    break;
                }
            }
        }
        let probe_len = probe.probed;
        budget.stats.longest = budget.stats.longest.max(probe_len);
        if let Some(at) = found {
            return Ok(Ok(Some(at)));
        }
        let lut = match crate::frame_open::lut_of_element(element, sequence_tag, second_is_signed) {
            Err(error) => return Ok(Err(lut_refusal(error))),
            Ok(None) => return Ok(Ok(None)),
            Ok(Some(lut)) => lut,
        };
        budget.charge(
            lut.entry_count()
                .checked_mul(8)
                .ok_or(FrameLutTablesError::TooLarge)?,
        )?;
        luts.push(lut);
        let at = luts.len() - 1;
        self.grow(&mut budget)?;
        self.kept
            .try_reserve(1)
            .map_err(|_| FrameLutTablesError::TooLarge)?;
        self.kept.push((key, element, at));
        self.index(self.kept.len() - 1, budget.stats);
        Ok(Ok(Some(at)))
    }

    /// Double the slots, charged against the bound, when one more kept item
    /// would pass half of them, and index every kept item again.
    fn grow(&mut self, budget: &mut Budget<'_>) -> Result<(), FrameLutTablesError> {
        let wanted = self.kept.len().saturating_add(1).saturating_mul(2);
        if wanted <= self.slots.len() {
            return Ok(());
        }
        let size = self
            .slots
            .len()
            .max(8)
            .checked_mul(2)
            .ok_or(FrameLutTablesError::TooLarge)?;
        budget.charge(
            (size - self.slots.len())
                .checked_mul(size_of::<u32>())
                .ok_or(FrameLutTablesError::TooLarge)?,
        )?;
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(size)
            .map_err(|_| FrameLutTablesError::TooLarge)?;
        slots.resize(size, EMPTY_SLOT);
        self.slots = slots;
        for position in 0..self.kept.len() {
            self.index(position, budget.stats);
        }
        Ok(())
    }

    /// Put kept item `position` in the first free slot within the probe
    /// cap. Past the cap it stays unindexed: a later equal table is read
    /// and kept again, which costs memory and never a wrong table.
    fn index(&mut self, position: usize, stats: &mut IndexStats) {
        let Some(&(key, _, _)) = self.kept.get(position) else {
            return;
        };
        let Ok(held) = u32::try_from(position) else {
            return;
        };
        let mut probe = self.probe(key, stats);
        while probe.next_occupied().is_some() {}
        if let Some(slot) = probe.free
            && let Some(entry) = self.slots.get_mut(slot)
        {
            *entry = held;
        }
    }

    fn probe<'s>(&'s self, key: KeptKey, stats: &'s mut IndexStats) -> Probe<'s> {
        let mask = self.slots.len().wrapping_sub(1);
        // The slot is the hash's low bits under the power-of-two mask, and
        // the mask is below 2^32, so the low 32 bits decide it.
        let start = usize::try_from(key.2 & u64::from(u32::MAX)).unwrap_or(0) & mask;
        Probe {
            slots: &self.slots,
            slot: start,
            mask,
            probed: 0,
            free: None,
            stats,
        }
    }
}

/// One capped linear probe over [`KeptItems::slots`].
struct Probe<'s> {
    slots: &'s [u32],
    slot: usize,
    mask: usize,
    probed: usize,
    /// The empty slot the probe stopped at, if it stopped at one.
    free: Option<usize>,
    stats: &'s mut IndexStats,
}

impl Probe<'_> {
    /// The next occupied slot's kept position, or `None` at an empty slot,
    /// past [`PROBE_CAP`] occupied slots, or with no slots at all.
    fn next_occupied(&mut self) -> Option<usize> {
        if self.probed >= PROBE_CAP || self.free.is_some() {
            return None;
        }
        let held = *self.slots.get(self.slot)?;
        if held == EMPTY_SLOT {
            self.free = Some(self.slot);
            return None;
        }
        self.probed += 1;
        self.stats.probes += 1;
        self.slot = (self.slot + 1) & self.mask;
        usize::try_from(held).ok()
    }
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
const FRAME_VOI_LUT_SEQUENCE: Tag = Tag(0x0028, 0x9132);
const PIXEL_VALUE_TRANSFORMATION: Tag = Tag(0x0028, 0x9145);

#[cfg(test)]
mod lut_table_tests {
    use dicom_core::{PrimitiveValue, Tag, VR};

    use super::{
        FrameLutIndex, FrameLutTables, FrameLutTablesError, IndexStats, fnv1a, lut_tables_with,
    };
    use crate::{MetadataElement, MetadataSet, MultiframeMetadata};

    fn insert(set: &mut MetadataSet, tag: Tag, element: MetadataElement) {
        assert!(set.insert(tag, element).is_ok());
    }

    fn words(values: &[u16]) -> MetadataElement {
        MetadataElement::from_primitive(VR::US, &PrimitiveValue::U16(values.to_vec().into()))
    }

    /// One frame item whose Frame VOI LUT Sequence group holds an 8-bit
    /// VOI LUT item, PS3.3 C.7.6.16.2.10 and C.11.2.1.1, first mapped 0.
    fn voi_frame(data: &[u16]) -> MetadataSet {
        let mut lut = MetadataSet::new();
        let entries = u16::try_from(data.len()).unwrap_or(0);
        insert(&mut lut, Tag(0x0028, 0x3002), words(&[entries, 0, 8]));
        insert(&mut lut, Tag(0x0028, 0x3006), words(data));
        let mut group = MetadataSet::new();
        insert(
            &mut group,
            Tag(0x0028, 0x3010),
            MetadataElement::sequence(vec![lut]),
        );
        let mut frame = MetadataSet::new();
        insert(
            &mut frame,
            Tag(0x0028, 0x9132),
            MetadataElement::sequence(vec![group]),
        );
        frame
    }

    fn enhanced(frames: Vec<MetadataSet>) -> MetadataSet {
        let mut metadata = MetadataSet::new();
        insert(
            &mut metadata,
            Tag(0x0028, 0x0008),
            MetadataElement::from_primitive(VR::IS, &PrimitiveValue::Str(frames.len().to_string())),
        );
        insert(
            &mut metadata,
            Tag(0x5200, 0x9230),
            MetadataElement::sequence(frames),
        );
        metadata
    }

    /// A table distinct per `at`: its two entries are `at`'s two bytes.
    fn distinct(at: usize) -> [u16; 4] {
        let at = u16::try_from(at).unwrap_or(u16::MAX);
        [at & 0xff, at >> 8, 0, 0]
    }

    fn read(
        metadata: &MetadataSet,
        frames: usize,
        max_bytes: usize,
        hash: fn(&[u16]) -> u64,
    ) -> (Result<FrameLutTables, FrameLutTablesError>, IndexStats) {
        let mut stats = IndexStats::default();
        let multi = MultiframeMetadata::new(metadata);
        assert!(multi.is_ok());
        let Ok(multi) = multi else {
            return (Err(FrameLutTablesError::TooLarge), stats);
        };
        let tables = lut_tables_with(&multi, frames, false, max_bytes, hash, &mut stats);
        (tables, stats)
    }

    /// F-300 review pass 4, D1, and pass 5, D1. 16,000 frames carrying
    /// 8,000 distinct 4-entry tables twice over are 8,000 tables read, every
    /// repeat found through the index, and no lookup probes more than the
    /// cap. The same table on every frame is read once and found by one
    /// comparison on every repeated frame.
    #[test]
    fn the_kept_index_compares_linearly_in_the_frames() {
        let metadata = enhanced(
            (0..16_000)
                .map(|at| voi_frame(&distinct(at % 8_000)))
                .collect(),
        );
        let (tables, stats) = read(&metadata, 16_000, usize::MAX, fnv1a);
        assert!(tables.is_ok());
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 8_000);
        assert!(stats.longest <= 16, "{stats:?}");
        // Per-frame items never enter the recurring memo.
        assert_eq!(stats.memo, 0, "{stats:?}");

        let metadata = enhanced((0..1_000).map(|_| voi_frame(&[1, 2, 3, 4])).collect());
        let (tables, stats) = read(&metadata, 1_000, usize::MAX, fnv1a);
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 1);
        assert_eq!(stats.compared, 999);
    }

    /// F-300 review pass 5, D1. A hash that sends every table to one slot,
    /// as LUT Data solved backwards through FNV-1a can, still probes at
    /// most 16 occupied slots per lookup and compares at most
    /// that many kept items per frame. Uncapped, this is 16,000 * 15,999 /
    /// 2 probes. Every frame still names its own table, PS3.3 C.11.2.1.1.
    #[test]
    fn a_colliding_hash_probes_at_most_the_cap_per_frame() {
        let metadata = enhanced((0..16_000).map(|at| voi_frame(&distinct(at))).collect());
        let (tables, stats) = read(&metadata, 16_000, usize::MAX, |_| 0);
        assert!(tables.is_ok());
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 16_000);
        // The literal 16 is the intended cap, so raising the constant fails
        // here. Probes are at most 16 for each of the 16,000 lookups, each
        // of the 16,000 insertions and each of the fewer than 32,000 items
        // indexed again as the slots double.
        assert!(stats.longest <= 16, "{stats:?}");
        assert!(stats.compared <= 16 * 16_000, "{stats:?}");
        assert!(stats.probes <= 16 * (16_000 + 16_000 + 32_000), "{stats:?}");
        for (at, frame) in tables.frames.iter().enumerate() {
            let want = distinct(at).map(f32::from);
            let got = match frame.voi {
                Ok(Some(index)) => tables.voi.get(index).map(|lut| lut.values()),
                _ => None,
            };
            assert_eq!(got, Some(want.as_slice()), "frame {at}");
        }
    }

    /// F-300 review pass 6, D1. Frames alternating a small per-frame VOI
    /// LUT item with an empty one that falls back to a 65,536-entry
    /// top-level VOI LUT Sequence item, PS3.3 C.7.6.16.2.10 and C.11.2.1.1,
    /// hash the top-level table once. The bytes hashed are the per-frame
    /// tables' 8 bytes each plus the top-level table's 131,072 once, never
    /// the frames times the table.
    #[test]
    fn a_recurring_table_is_hashed_once_however_the_frames_interleave() {
        let frames: Vec<MetadataSet> = (0..2_000)
            .map(|at| {
                if at % 2 == 0 {
                    voi_frame(&distinct(at))
                } else {
                    MetadataSet::new()
                }
            })
            .collect();
        let mut metadata = enhanced(frames);
        let mut lut = MetadataSet::new();
        insert(&mut lut, Tag(0x0028, 0x3002), words(&[0, 0, 16]));
        let wide: Vec<u16> = (0..=u16::MAX).collect();
        insert(&mut lut, Tag(0x0028, 0x3006), words(&wide));
        insert(
            &mut metadata,
            Tag(0x0028, 0x3010),
            MetadataElement::sequence(vec![lut]),
        );
        let (tables, stats) = read(&metadata, 2_000, usize::MAX, fnv1a);
        assert!(tables.is_ok());
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 1_001);
        assert_eq!(stats.hashed, 1_000 * 8 + 65_536 * 2, "{stats:?}");
        // Only the top-level item recurs, read with one signedness, so the
        // memo holds one answer and never a per-frame item.
        assert!(stats.memo <= 2, "{stats:?}");
        let wide_at = tables.frames.get(1).map(|frame| frame.voi);
        assert!(matches!(wide_at, Some(Ok(Some(_)))));
        for (at, frame) in tables.frames.iter().enumerate() {
            if at % 2 == 1 {
                assert_eq!(Some(frame.voi), wide_at, "frame {at}");
            }
        }
    }

    /// F-300 review pass 7, N1. One top-level 65,536-entry VOI LUT item
    /// read by frames whose own Pixel Value Transformation intercepts
    /// alternate 0 and -1,000 is read unsigned and signed, PS3.3
    /// C.11.2.1.1, so the memo holds two answers and the item's 131,072
    /// bytes are hashed twice, the bound the documentation states.
    #[test]
    fn a_shared_item_is_hashed_once_per_signedness() {
        let frames: Vec<MetadataSet> = (0..2_000)
            .map(|at| {
                let intercept = if at % 2 == 0 { "0" } else { "-1000" };
                let mut transform = MetadataSet::new();
                insert(
                    &mut transform,
                    Tag(0x0028, 0x1052),
                    MetadataElement::from_primitive(
                        VR::DS,
                        &PrimitiveValue::Str(intercept.to_owned()),
                    ),
                );
                insert(
                    &mut transform,
                    Tag(0x0028, 0x1053),
                    MetadataElement::from_primitive(VR::DS, &PrimitiveValue::Str("1".to_owned())),
                );
                let mut frame = MetadataSet::new();
                insert(
                    &mut frame,
                    Tag(0x0028, 0x9145),
                    MetadataElement::sequence(vec![transform]),
                );
                frame
            })
            .collect();
        let mut metadata = enhanced(frames);
        let mut lut = MetadataSet::new();
        insert(&mut lut, Tag(0x0028, 0x3002), words(&[0, 0, 16]));
        let wide: Vec<u16> = (0..=u16::MAX).collect();
        insert(&mut lut, Tag(0x0028, 0x3006), words(&wide));
        insert(
            &mut metadata,
            Tag(0x0028, 0x3010),
            MetadataElement::sequence(vec![lut]),
        );
        let (tables, stats) = read(&metadata, 2_000, usize::MAX, fnv1a);
        assert!(tables.is_ok());
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 2);
        assert_eq!(stats.hashed, 2 * 65_536 * 2, "{stats:?}");
        assert_eq!(stats.memo, 2, "{stats:?}");
    }

    /// F-300 review pass 5, S1. A frame count no instance could carry
    /// refuses before anything is allocated for it, whether the per-frame
    /// indexes pass the bound or their size overflows.
    #[test]
    fn a_frame_count_past_the_bound_refuses_without_allocating() {
        let metadata = enhanced(vec![voi_frame(&[1, 2])]);
        for frames in [1_usize << 26, usize::MAX] {
            let (tables, stats) = read(&metadata, frames, 64 << 20, fnv1a);
            assert!(
                matches!(tables, Err(FrameLutTablesError::TooLarge)),
                "{frames}"
            );
            assert_eq!(stats.slots, 0);
        }
        let (tables, _) = read(&metadata, usize::MAX, usize::MAX, fnv1a);
        assert!(matches!(tables, Err(FrameLutTablesError::TooLarge)));
    }

    /// F-300 review pass 5, S1. With no LUT on any frame no index slot is
    /// allocated, and the slots grow with the kept tables, not the frames.
    #[test]
    fn the_index_grows_with_the_kept_tables() {
        let metadata = enhanced((0..1_000).map(|_| MetadataSet::new()).collect());
        let (tables, stats) = read(&metadata, 1_000, usize::MAX, fnv1a);
        assert!(tables.is_ok());
        assert_eq!(stats.slots, 0);

        let metadata = enhanced((0..1_000).map(|_| voi_frame(&[1, 2])).collect());
        let (tables, stats) = read(&metadata, 1_000, usize::MAX, fnv1a);
        assert!(tables.is_ok());
        assert_eq!(stats.slots, 16);
    }

    /// F-300 review pass 5, S1. The index slots are charged against the
    /// bound with the tables they index.
    #[test]
    fn the_index_slots_are_charged() {
        let metadata = enhanced(vec![voi_frame(&[1, 2])]);
        let lut = 2 * 8;
        let index = size_of::<FrameLutIndex>();
        let slots = 16 * size_of::<u32>();
        let (tables, _) = read(&metadata, 1, index + lut + slots, fnv1a);
        assert!(tables.is_ok());
        let (tables, _) = read(&metadata, 1, index + lut + slots - 1, fnv1a);
        assert!(matches!(tables, Err(FrameLutTablesError::TooLarge)));
    }

    /// F-300 review pass 4, D1. The hash only indexes. Forced to collide on
    /// every input, two different tables of the same length are compared
    /// by value, kept apart, and each frame names its own, PS3.3 C.11.2.1.1.
    #[test]
    fn a_hash_collision_never_merges_different_tables() {
        let metadata = enhanced(vec![
            voi_frame(&[10, 20]),
            voi_frame(&[30, 40]),
            voi_frame(&[10, 20]),
        ]);
        let (tables, stats) = read(&metadata, 3, usize::MAX, |_| 0);
        assert!(tables.is_ok());
        let Ok(tables) = tables else { return };
        assert_eq!(tables.voi.len(), 2);
        let values: Vec<&[f32]> = tables.voi.iter().map(|lut| lut.values()).collect();
        assert_eq!(
            values,
            [[10.0_f32, 20.0].as_slice(), [30.0, 40.0].as_slice()]
        );
        let indexes: Vec<_> = tables.frames.iter().map(|frame| frame.voi).collect();
        assert_eq!(indexes, [Ok(Some(0)), Ok(Some(1)), Ok(Some(0))]);
        assert!(stats.compared >= 2);
    }
}
