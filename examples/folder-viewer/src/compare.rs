//! The F-250 metadata comparison of two DICOM instances.
//!
//! [`compare_json`] is the only public entry. It parses both sides with
//! `parse_part10`, walks each parse through ocelli-dicom's parsed metadata
//! walk via `metadata_rows_parsed`, and compares the two walks row by row.
//! The pure equality rule is the named function `rule_equal`, never a
//! derived `PartialEq`. Ordinary values compare by row text, VR and VM.
//! Clipped or bulk values compare through the original dicom-object values,
//! which the clipped or noted cell text cannot fully show. Any row of kind
//! notice, either cap marker and a row path that cannot be resolved refuse
//! the whole comparison as [`CompareError::Incomplete`] before anything is
//! published, and nothing else does.
//!
//! The walk is one merged iteration over both sides' rows in ascending tag
//! order, one output row per tag with the path spelling the walk produces,
//! `prefix[index].tag`. Rows align on the frozen canonical private key, so
//! two instances reserving one creator in different blocks still compare
//! equal, and the left side's raw path is displayed. The key substitutes
//! the creator at every private path segment, so the descendants of a
//! private sequence align too. A sequence parent aggregates its aligned
//! descendants bottom-up. Present Pixel Data, on one side or both, emits
//! its byte-count note with a null result, because the walk shows only
//! its byte count and the value is not compared.

use std::collections::HashMap;

use dicom_core::{PrimitiveValue, Tag};
use dicom_object::mem::{InMemDicomObject, InMemElement};
use dicom_object::{DefaultDicomObject, StandardDataDictionary};
use ocelli_dicom::{MetadataRow, RowKind, metadata_rows_parsed, parse_part10};

use crate::preview::PreviewError;

/// The group of the file meta part, which the comparison excludes.
const FILE_META_GROUP: u16 = 0x0002;

/// Why a comparison publishes nothing.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompareError {
    /// The bytes are not a Part 10 object this build can read, the same
    /// refusal the headers route makes.
    #[error(transparent)]
    Parse(PreviewError),
    /// A side holds a notice row, a row-cap marker, a depth-cap marker or a
    /// row whose path cannot be resolved, so one side's metadata is not
    /// fully shown and no result is reported.
    #[error("the comparison is incomplete, so no rows are reported")]
    Incomplete,
}

/// The result of one compared row, in the wire spelling of the reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowResult {
    /// Both aligned rows are equal under the rule.
    Equal,
    /// The aligned rows differ, or a sequence parent has an absent or
    /// changed descendant or a different item count.
    Changed,
    /// Only the B side holds the tag.
    AbsentA,
    /// Only the A side holds the tag.
    AbsentB,
}

impl RowResult {
    /// The wire spelling of the result.
    fn as_str(self) -> &'static str {
        match self {
            RowResult::Equal => "equal",
            RowResult::Changed => "changed",
            RowResult::AbsentA => "absent-a",
            RowResult::AbsentB => "absent-b",
        }
    }
}

/// One side's cell of a compared row, straight from the walk's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareCell {
    /// The VR as its two-letter spelling.
    pub vr: String,
    /// The stored spelling, the clipped text or the byte-count note.
    pub value: String,
}

/// One compared tag, in the reply's array order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareRow {
    /// The displayed path. The A side's raw path when both sides hold the
    /// tag, B's raw path for a B-only row.
    pub tag: String,
    /// The dictionary alias of the displayed side's walk row.
    pub name: String,
    /// The row result, or nothing for a row reported as not compared: a
    /// Pixel Data row, and an otherwise equal sequence parent above a Pixel
    /// Data row both sides hold.
    pub result: Option<RowResult>,
    /// The A side's cell, or nothing when only B holds the tag.
    pub a: Option<CompareCell>,
    /// The B side's cell, or nothing when only A holds the tag.
    pub b: Option<CompareCell>,
}

/// The comparison of two Part 10 instances, as the reply's row JSON.
///
/// Both sides parse with `parse_part10` and walk with
/// `metadata_rows_parsed`, so an out-of-order or repeated-tag stream yields
/// its own notice row and the comparison is refused as
/// [`CompareError::Incomplete`] like any other notice.
///
/// The JSON carries both instances' metadata values, patient attributes
/// included, and must never be logged.
///
/// # Errors
///
/// Returns [`CompareError::Parse`] when either side is not a Part 10
/// object, and [`CompareError::Incomplete`] when either walk holds a notice
/// row, a cap marker or a row whose path cannot be resolved.
pub fn compare_json(a: &[u8], b: &[u8]) -> Result<String, CompareError> {
    // `ParseError` is non-exhaustive. Every refusal is the same answer the
    // headers route gives.
    let a_parsed = parse_part10(a).map_err(|_| CompareError::Parse(PreviewError::NotPart10))?;
    let b_parsed = parse_part10(b).map_err(|_| CompareError::Parse(PreviewError::NotPart10))?;
    let a_rows = metadata_rows_parsed(&a_parsed);
    let b_rows = metadata_rows_parsed(&b_parsed);
    let rows = compare_rows(&a_rows, a_parsed.object(), &b_rows, b_parsed.object())?;
    Ok(rows_json(&rows))
}

/// The comparison of two walked sides beside their objects.
///
/// The rows come from `metadata_rows_parsed` of each parse, or from
/// `metadata_rows` of an in-memory object, which holds no read order and so
/// is never out of order. Each side's object sits beside its rows because a
/// clipped or bulk pair compares the original stored values at the row's
/// own path.
///
/// # Errors
///
/// Returns [`CompareError::Incomplete`] when either side holds a row of
/// kind notice, a row-cap or depth-cap marker, or a row whose path cannot be
/// resolved.
pub fn compare_rows(
    a_rows: &[MetadataRow],
    a: &DefaultDicomObject,
    b_rows: &[MetadataRow],
    b: &DefaultDicomObject,
) -> Result<Vec<CompareRow>, CompareError> {
    // The refusal is on any row of kind notice, at any path, and on either
    // cap marker, on either side, before anything is published.
    let refuses = |rows: &[MetadataRow]| {
        rows.iter().any(|row| {
            matches!(
                row.kind,
                RowKind::Notice | RowKind::RowCap | RowKind::DepthCap
            )
        })
    };
    if refuses(a_rows) || refuses(b_rows) {
        return Err(CompareError::Incomplete);
    }

    // Each side's rows with their frozen canonical keys. The file meta part
    // is excluded from the comparison, and so is the section marker, the
    // only other non-element row left here.
    let a_side = index_side(a_rows)?;
    let b_side = index_side(b_rows)?;

    // B's rows indexed by key. A key names one row of one side, because a
    // creator reserved twice in a container keys by raw address. Should a
    // key still repeat, the first wins and the rest stay unmatched.
    let mut b_index: HashMap<&[Segment<'_>], usize> = HashMap::new();
    for (index, side_row) in b_side.iter().enumerate() {
        b_index.entry(side_row.key.as_slice()).or_insert(index);
    }

    // The union of both sides. A matched pair displays the A side's raw
    // path and keeps each side's raw row for original-value lookup. A
    // B-only row displays B's raw path and sorts beside its aligned parent,
    // so a B-only descendant of a private sequence reserved at another raw
    // address stays inside its parent's subtree. Parents precede their
    // descendants in walk order, so a parent's entry exists when its
    // child's sort key is built. Each sort segment carries the entry index
    // of the row it names, so two subtrees at one raw address, owned by
    // different creators, never interleave.
    let mut consumed = vec![false; b_side.len()];
    let mut entries: Vec<Entry<'_, '_>> = Vec::with_capacity(a_side.len() + b_side.len());
    let mut entry_of: HashMap<&[Segment<'_>], usize> = HashMap::new();
    for a_row in &a_side {
        let b_row = match b_index.get(a_row.key.as_slice()) {
            Some(&b_at) if !consumed.get(b_at).copied().unwrap_or(true) => {
                if let Some(flag) = consumed.get_mut(b_at) {
                    *flag = true;
                }
                b_side.get(b_at)
            }
            _ => None,
        };
        let sort = sort_key(a_row, entries.len(), &entries, &entry_of)?;
        entry_of
            .entry(a_row.key.as_slice())
            .or_insert(entries.len());
        entries.push(Entry {
            a: Some(a_row),
            b: b_row,
            key: a_row.key.as_slice(),
            sort,
        });
    }
    for (index, b_row) in b_side.iter().enumerate() {
        if consumed.get(index).copied().unwrap_or(true) {
            continue;
        }
        let sort = sort_key(b_row, entries.len(), &entries, &entry_of)?;
        entry_of
            .entry(b_row.key.as_slice())
            .or_insert(entries.len());
        entries.push(Entry {
            a: None,
            b: Some(b_row),
            key: b_row.key.as_slice(),
            sort,
        });
    }
    entries.sort_by(|left, right| left.sort.cmp(&right.sort));

    // One output row per aligned key, with the result of the named rule.
    let mut rows: Vec<CompareRow> = Vec::with_capacity(entries.len());
    for entry in &entries {
        let cell = |side: Option<&SideRow<'_>>| {
            side.map(|side| CompareCell {
                vr: side.row.vr.clone(),
                value: side.row.value.clone(),
            })
        };
        let (tag, name) = match (entry.a, entry.b) {
            (Some(side), _) | (None, Some(side)) => {
                (side.row.tag.clone(), side.row.keyword.clone())
            }
            (None, None) => (String::new(), String::new()),
        };
        let result = if is_pixel_path(&tag) {
            // Present Pixel Data, on both sides or on one, is the byte-count
            // note with a null result, because the walk records only a
            // length and the value is not compared.
            None
        } else {
            match (entry.a, entry.b) {
                (Some(a_side_row), Some(b_side_row)) => {
                    let (a_row, b_row) = (a_side_row.row, b_side_row.row);
                    let need_full = a_row.clipped || a_row.bulk || b_row.clipped || b_row.bulk;
                    let (a_full, b_full) = if need_full {
                        (
                            primitive_at(a, a_row.tag.as_str()),
                            primitive_at(b, b_row.tag.as_str()),
                        )
                    } else {
                        (None, None)
                    };
                    Some(if rule_equal(a_row, a_full, b_row, b_full) {
                        RowResult::Equal
                    } else {
                        RowResult::Changed
                    })
                }
                (Some(_), None) => Some(RowResult::AbsentB),
                (None, Some(_)) => Some(RowResult::AbsentA),
                (None, None) => None,
            }
        };
        rows.push(CompareRow {
            tag,
            name,
            result,
            a: cell(entry.a),
            b: cell(entry.b),
        });
    }

    // Sequence parents aggregate bottom-up over the canonical tree, deepest
    // keys first, so every descendant is final before its parent is read.
    // An absent or changed descendant makes the parent changed, and a
    // different item count is already the parent's own changed leaf text. A
    // pixel row held by one side only is a presence difference and counts
    // as absent. A pixel row held by both sides is not compared, so it can
    // make no parent equal: an otherwise equal parent above it is not
    // compared either, and a differing descendant still makes it changed.
    let mut parent_of: HashMap<&[Segment<'_>], usize> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        parent_of.entry(entry.key).or_insert(index);
    }
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&index| {
        std::cmp::Reverse(entries.get(index).map_or(0, |entry| entry.key.len()))
    });
    for index in order {
        let (Some(entry), Some(row)) = (entries.get(index), rows.get(index)) else {
            continue;
        };
        let differs = match row.result {
            Some(RowResult::Equal) => Some(false),
            Some(RowResult::Changed | RowResult::AbsentA | RowResult::AbsentB) => Some(true),
            None if entry.a.is_none() || entry.b.is_none() => Some(true),
            None => None,
        };
        if differs == Some(false) {
            continue;
        }
        let Some(parent_key) = parent_key(entry.key) else {
            continue;
        };
        let Some(&parent_at) = parent_of.get(parent_key.as_slice()) else {
            continue;
        };
        let Some(parent) = rows.get_mut(parent_at) else {
            continue;
        };
        if is_pixel_path(&parent.tag) {
            continue;
        }
        parent.result = match (differs, parent.result) {
            // An absent parent keeps its absent result, which its absent
            // descendants share.
            (Some(true), Some(RowResult::Equal) | None) => Some(RowResult::Changed),
            (None, Some(RowResult::Equal)) => None,
            (_, unchanged) => unchanged,
        };
    }
    Ok(rows)
}

/// The plan's named equality rule for one aligned pair of rows.
///
/// Ordinary values compare VR, VM and the trimmed text the walk ships.
/// Clipped and bulk values compare their full dicom-object stored values
/// instead, so an LT differing after the value cap and a same-length OB
/// differing at one byte read changed even when their cell texts match.
/// An original value that cannot be located is never equal.
fn rule_equal(
    a: &MetadataRow,
    a_full: Option<&PrimitiveValue>,
    b: &MetadataRow,
    b_full: Option<&PrimitiveValue>,
) -> bool {
    if a.vr != b.vr || a.vm != b.vm {
        return false;
    }
    if a.clipped || a.bulk || b.clipped || b.bulk {
        return match (a_full, b_full) {
            (Some(a_value), Some(b_value)) => primitive_equal(a_value, b_value),
            _ => false,
        };
    }
    a.value == b.value
}

/// The locked primitive-value equality of full stored values.
///
/// Two values of one named form compare as their vectors do, so for F32 and
/// F64, NaN is unequal even to the same payload and signed zeros are equal.
/// Text compares item by item under the row text's own PS3.5 6.2 padding
/// rule, each item's trailing spaces and NULs not significant, so a value
/// differing only in its pad past the value cap is equal, as its row text
/// would be were it shown whole. A single text item and a one-item list are
/// one form. Two values of other different forms are never equal, and a
/// form this build does not name is not comparable and is never equal.
fn primitive_equal(a: &PrimitiveValue, b: &PrimitiveValue) -> bool {
    match (a, b) {
        (PrimitiveValue::Empty, PrimitiveValue::Empty) => true,
        (
            PrimitiveValue::Str(_) | PrimitiveValue::Strs(_),
            PrimitiveValue::Str(_) | PrimitiveValue::Strs(_),
        ) => text_items_equal(text_items(a), text_items(b)),
        (PrimitiveValue::Tags(a_value), PrimitiveValue::Tags(b_value)) => a_value == b_value,
        (PrimitiveValue::U8(a_value), PrimitiveValue::U8(b_value)) => a_value == b_value,
        (PrimitiveValue::I16(a_value), PrimitiveValue::I16(b_value)) => a_value == b_value,
        (PrimitiveValue::U16(a_value), PrimitiveValue::U16(b_value)) => a_value == b_value,
        (PrimitiveValue::I32(a_value), PrimitiveValue::I32(b_value)) => a_value == b_value,
        (PrimitiveValue::U32(a_value), PrimitiveValue::U32(b_value)) => a_value == b_value,
        (PrimitiveValue::I64(a_value), PrimitiveValue::I64(b_value)) => a_value == b_value,
        (PrimitiveValue::U64(a_value), PrimitiveValue::U64(b_value)) => a_value == b_value,
        (PrimitiveValue::F32(a_value), PrimitiveValue::F32(b_value)) => a_value == b_value,
        (PrimitiveValue::F64(a_value), PrimitiveValue::F64(b_value)) => a_value == b_value,
        (PrimitiveValue::Date(a_value), PrimitiveValue::Date(b_value)) => a_value == b_value,
        (PrimitiveValue::DateTime(a_value), PrimitiveValue::DateTime(b_value)) => {
            a_value == b_value
        }
        (PrimitiveValue::Time(a_value), PrimitiveValue::Time(b_value)) => a_value == b_value,
        _ => false,
    }
}

/// The items of a text value, one for a single string.
fn text_items(value: &PrimitiveValue) -> &[String] {
    match value {
        PrimitiveValue::Str(item) => std::slice::from_ref(item),
        PrimitiveValue::Strs(items) => items.as_slice(),
        _ => &[],
    }
}

/// PS3.5 6.2, the trim F-249's row text applies to every text item: the
/// trailing spaces and NULs are padding, never part of the value.
fn text_items_equal(a: &[String], b: &[String]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a_item, b_item)| {
            a_item.trim_end_matches([' ', '\u{0}']) == b_item.trim_end_matches([' ', '\u{0}'])
        })
}

/// The original stored value at a row's own path, for clipped and bulk
/// equality.
fn primitive_at<'a>(object: &'a DefaultDicomObject, path: &str) -> Option<&'a PrimitiveValue> {
    element_at_path(object, path)?.value().primitive()
}

/// The element at a walk path, `prefix[index].tag`, through the containers.
fn element_at_path<'a>(
    object: &'a DefaultDicomObject,
    path: &str,
) -> Option<&'a InMemElement<StandardDataDictionary>> {
    let container: &InMemDicomObject<StandardDataDictionary> = object;
    let mut container = container;
    let mut rest = path;
    loop {
        let ((group, element), ordinal, after) = parse_segment(rest)?;
        let tag = Tag(group, element);
        let found = container.element(tag).ok()?;
        let Some(ordinal) = ordinal else {
            return if after.is_empty() { Some(found) } else { None };
        };
        // The segment descends into the ordinal's item of this sequence.
        if !after.starts_with('.') {
            return None;
        }
        let items = found.value().items()?;
        container = items.get(usize::try_from(ordinal).ok()?)?;
        rest = after.get(1..)?;
    }
}

/// One segment of a row's frozen canonical key.
///
/// A standard element keys by its full tag. A private row keys by the group
/// and its row creator, F-249's `creator_text`, the trimmed creator text
/// clipped at 64 characters. A Private Creator declaration's row creator is
/// that text of its own value, and a private data element's is that text
/// of its block's declaration in the same container. A declaration keys by
/// the group and its creator, so two declarations of one creator in
/// different reserved blocks are the same attribute. A private data element
/// keys by the group, its creator and the low byte of its element number,
/// because the reserved block number is not the attribute's identity. The
/// block identity is retained in the raw element number instead when the
/// row creator is empty, and when its creator is reserved more than once in
/// the row's own container and group, so such rows pair by raw address.
/// Every segment above a row's own carries the 0-based item ordinal it
/// descends into, so the key of a row inside a private sequence substitutes
/// that sequence's creator at its own path segment, and sequence items
/// align by position.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Segment<'a> {
    group: u16,
    role: Role,
    creator: &'a str,
    slot: u32,
    ordinal: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    Standard,
    Declaration,
    PrivateData,
}

/// One side's element row with its canonical key.
struct SideRow<'a> {
    row: &'a MetadataRow,
    key: Vec<Segment<'a>>,
}

/// One aligned key of the merged walk.
struct Entry<'s, 'a> {
    a: Option<&'s SideRow<'a>>,
    b: Option<&'s SideRow<'a>>,
    key: &'s [Segment<'a>],
    /// The walk-order key this entry sorts by: its own segment below its
    /// aligned parent's sort key.
    sort: Vec<SortSegment>,
}

/// One segment of an entry's sort key. The derived order compares the
/// fields in declaration order: the raw tag ascending, then the entry index
/// of the row this segment names, then the item ordinal, a row before its
/// own items. The entry index sits before the ordinal so every row at one
/// raw tag is followed by its whole subtree before the next row at that
/// tag, which only two different creators reserving one raw address in one
/// container can produce.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SortSegment {
    tag: u32,
    entry: usize,
    ordinal: Option<u32>,
}

/// The element rows of one side outside the file meta part, each with its
/// canonical key. A nested row's key extends its parent's, which the walk
/// emits first. A path whose parent row is missing or that does not parse
/// cannot be aligned, and the comparison is refused rather than publish a
/// table that silently lacks it.
///
/// PS3.5 7.8.1 lets one container reserve one creator in more than one
/// block, and F-249 shows it with no notice. Such a creator keys like a
/// creator-less block, its declarations and data elements keeping their
/// raw element as the slot, so they pair by raw address and an identical
/// pair reads equal.
fn index_side(rows: &[MetadataRow]) -> Result<Vec<SideRow<'_>>, CompareError> {
    let reserved = reservations(rows);
    let mut out: Vec<SideRow<'_>> = Vec::new();
    let mut by_path: HashMap<&str, usize> = HashMap::new();
    for row in rows.iter().filter(|row| row.kind == RowKind::Element) {
        let path = row.tag.as_str();
        let ((first_group, _), _, _) = parse_segment(path).ok_or(CompareError::Incomplete)?;
        if first_group == FILE_META_GROUP {
            continue;
        }
        let (parent, last) = split_path(path).ok_or(CompareError::Incomplete)?;
        let ((group, element), None, "") = parse_segment(last).ok_or(CompareError::Incomplete)?
        else {
            return Err(CompareError::Incomplete);
        };
        let container = container_of(path);
        let twice = |creator: &str| {
            reserved
                .get(&(container, group, creator))
                .is_some_and(|&count| count > 1)
        };
        let own = own_segment(group, element, row, twice);
        let key = match parent {
            None => vec![own],
            Some((parent_path, ordinal)) => {
                let parent_at = by_path
                    .get(parent_path)
                    .copied()
                    .ok_or(CompareError::Incomplete)?;
                let parent_row = out.get(parent_at).ok_or(CompareError::Incomplete)?;
                let mut key = parent_row.key.clone();
                let last_segment = key.last_mut().ok_or(CompareError::Incomplete)?;
                last_segment.ordinal = Some(ordinal);
                key.push(own);
                key
            }
        };
        by_path.entry(path).or_insert(out.len());
        out.push(SideRow { row, key });
    }
    Ok(out)
}

/// The number of declarations of each creator in each container and group,
/// a container named by its path prefix up to the row's own segment, empty
/// at the top level. Creators come from F-249's row creator, so two
/// declarations F-249 shows as one creator count as one creator twice.
fn reservations(rows: &[MetadataRow]) -> HashMap<(&str, u16, &str), u32> {
    let mut counts: HashMap<(&str, u16, &str), u32> = HashMap::new();
    for row in rows.iter().filter(|row| row.kind == RowKind::Element) {
        let path = row.tag.as_str();
        let Some((_, last)) = split_path(path) else {
            continue;
        };
        let Some(((group, element), None, "")) = parse_segment(last) else {
            continue;
        };
        if is_private_group(group)
            && (0x0010_u16..=0x00FF_u16).contains(&element)
            && !row.creator.is_empty()
        {
            let count = counts
                .entry((container_of(path), group, row.creator.as_str()))
                .or_insert(0);
            *count = count.saturating_add(1);
        }
    }
    counts
}

/// The container prefix of a walk path, `prefix[index]`, or empty at the
/// top level.
fn container_of(path: &str) -> &str {
    path.rfind('.')
        .and_then(|dot| path.get(..dot))
        .unwrap_or_default()
}

/// PS3.5 7.8.1, an odd group other than the five that carry no creator
/// machinery.
fn is_private_group(group: u16) -> bool {
    group % 2 == 1 && !matches!(group, 0x0001 | 0x0003 | 0x0005 | 0x0007 | 0xFFFF)
}

/// A walk path split into its parent, the parent sequence's own path and
/// the item ordinal, and its own last segment. A top-level path has no
/// parent.
fn split_path(path: &str) -> Option<(Option<(&str, u32)>, &str)> {
    let Some(dot) = path.rfind('.') else {
        return Some((None, path));
    };
    let container = path.get(..dot)?;
    let last = path.get(dot + 1..)?;
    let open = container.rfind('[')?;
    let parent = container.get(..open)?;
    let digits = container.get(open + 1..)?.strip_suffix(']')?;
    Some((Some((parent, parse_ordinal(digits)?)), last))
}

/// The canonical segment of a row's own tag, with no item ordinal. `twice`
/// says whether a creator is reserved more than once in the row's own
/// container, which keeps the raw element as the slot.
fn own_segment(
    group: u16,
    element: u16,
    row: &MetadataRow,
    twice: impl Fn(&str) -> bool,
) -> Segment<'_> {
    let standard = Segment {
        group,
        role: Role::Standard,
        creator: "",
        slot: u32::from(element),
        ordinal: None,
    };
    if !is_private_group(group) {
        return standard;
    }
    if (0x0010_u16..=0x00FF_u16).contains(&element) {
        // A declaration's row creator is F-249's `creator_text` of its own
        // value, the trimmed text clipped at 64 characters, the same text
        // the creator of its data elements carries, so the two agree.
        let creator = row.creator.as_str();
        return Segment {
            role: Role::Declaration,
            creator,
            slot: if creator.is_empty() || twice(creator) {
                u32::from(element)
            } else {
                0
            },
            ..standard
        };
    }
    if (0x10_u16..=0xFF_u16).contains(&(element >> 8)) {
        let creator = row.creator.as_str();
        return Segment {
            role: Role::PrivateData,
            creator,
            slot: if creator.is_empty() || twice(creator) {
                u32::from(element)
            } else {
                u32::from(element & 0x00FF)
            },
            ..standard
        };
    }
    standard
}

/// The key of a row's parent sequence, the row's key without its own
/// segment and with the parent's item ordinal cleared. A top-level row has
/// none.
fn parent_key<'a>(key: &[Segment<'a>]) -> Option<Vec<Segment<'a>>> {
    let (_, above) = key.split_last()?;
    let mut parent = above.to_vec();
    parent.last_mut()?.ordinal = None;
    Some(parent)
}

/// The sort key of one side's row, about to become entry `entry`: its own
/// segment at the top level, and its own segment below its aligned
/// parent's sort key otherwise, with the parent's segment carrying the item
/// ordinal the row descends into.
fn sort_key(
    side: &SideRow<'_>,
    entry: usize,
    entries: &[Entry<'_, '_>],
    entry_of: &HashMap<&[Segment<'_>], usize>,
) -> Result<Vec<SortSegment>, CompareError> {
    let (parent, last) = split_path(side.row.tag.as_str()).ok_or(CompareError::Incomplete)?;
    let ((group, element), None, "") = parse_segment(last).ok_or(CompareError::Incomplete)? else {
        return Err(CompareError::Incomplete);
    };
    let own = SortSegment {
        tag: (u32::from(group) << 16) | u32::from(element),
        entry,
        ordinal: None,
    };
    let Some((_, ordinal)) = parent else {
        return Ok(vec![own]);
    };
    let parent_key = parent_key(&side.key).ok_or(CompareError::Incomplete)?;
    let parent_entry = entry_of
        .get(parent_key.as_slice())
        .and_then(|&at| entries.get(at))
        .ok_or(CompareError::Incomplete)?;
    let mut sort = parent_entry.sort.clone();
    sort.last_mut().ok_or(CompareError::Incomplete)?.ordinal = Some(ordinal);
    sort.push(own);
    Ok(sort)
}

/// True when a path's own tag is one of the three pixel tags, whose values
/// are emptied with a recorded length and reported as not compared.
fn is_pixel_path(path: &str) -> bool {
    let last = match path.rfind('.') {
        Some(at) => path.get(at + 1..).unwrap_or_default(),
        None => path,
    };
    matches!(
        parse_segment(last),
        Some(((0x7FE0, 0x0008 | 0x0009 | 0x0010), None, ""))
    )
}

/// The next path segment, `(gggg,eeee)` with an optional `[n]` item
/// ordinal, and the rest of the path after it.
fn parse_segment(path: &str) -> Option<((u16, u16), Option<u32>, &str)> {
    let after_open = path.strip_prefix('(')?;
    let comma = after_open.find(',')?;
    let group = u16::from_str_radix(after_open.get(..comma)?, 16).ok()?;
    let after_comma = after_open.get(comma + 1..)?;
    let close = after_comma.find(')')?;
    let element = u16::from_str_radix(after_comma.get(..close)?, 16).ok()?;
    let after = after_comma.get(close + 1..)?;
    let Some(open) = after.strip_prefix('[') else {
        return Some(((group, element), None, after));
    };
    let close = open.find(']')?;
    let ordinal = parse_ordinal(open.get(..close)?)?;
    Some(((group, element), Some(ordinal), open.get(close + 1..)?))
}

/// A 0-based item ordinal, decimal digits only, at least one.
fn parse_ordinal(digits: &str) -> Option<u32> {
    let mut ordinal: u32 = 0;
    let mut any = false;
    for character in digits.chars() {
        let digit = character.to_digit(10)?;
        ordinal = ordinal.checked_mul(10)?.checked_add(digit)?;
        any = true;
    }
    any.then_some(ordinal)
}

/// The reply's row JSON, an array in the rows' order with the wire shape
/// tag, name, result, a, b.
fn rows_json(rows: &[CompareRow]) -> String {
    let mut out = String::from("[");
    let mut first = true;
    for row in rows {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str("{\"tag\":");
        json_string(&mut out, &row.tag);
        out.push_str(",\"name\":");
        json_string(&mut out, &row.name);
        out.push_str(",\"result\":");
        match row.result {
            Some(result) => json_string(&mut out, result.as_str()),
            None => out.push_str("null"),
        }
        out.push_str(",\"a\":");
        cell_json(&mut out, row.a.as_ref());
        out.push_str(",\"b\":");
        cell_json(&mut out, row.b.as_ref());
        out.push('}');
    }
    out.push(']');
    out
}

fn cell_json(out: &mut String, cell: Option<&CompareCell>) {
    match cell {
        Some(cell) => {
            out.push_str("{\"vr\":");
            json_string(out, &cell.vr);
            out.push_str(",\"value\":");
            json_string(out, &cell.value);
            out.push('}');
        }
        None => out.push_str("null"),
    }
}

/// The JSON string escaper this module owns. Backslash first, then the
/// quote and the named controls, then every other control character as its
/// lowercase four-digit escape.
fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                let code = u32::from(control);
                out.push_str(&format!("\\u{code:04x}"));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use dicom_core::header::DataElement;
    use dicom_core::{DicomValue, Length, VR};
    use dicom_object::mem::InMemDicomObject;
    use dicom_object::{FileMetaTableBuilder, StandardDataDictionary};
    use ocelli_dicom::metadata_rows;

    fn with_meta(object: InMemDicomObject<StandardDataDictionary>) -> DefaultDicomObject {
        object
            .with_meta(FileMetaTableBuilder::new().transfer_syntax("1.2.840.10008.1.2.1"))
            .unwrap_or_else(|_| unreachable!("the synthetic meta table builds"))
    }

    fn fixture_u16(value: usize) -> u16 {
        u16::try_from(value).unwrap_or(u16::MAX)
    }

    fn text_object(values: &[(u16, u16, VR, &str)]) -> DefaultDicomObject {
        let mut object = InMemDicomObject::new_empty();
        for (group, element, vr, value) in values {
            // PS3.5 6.4: a zero-length value is VM 0. An in-memory empty
            // string is one value, so a present-empty element is built as
            // the empty primitive, the form the parse gives it.
            let primitive = if value.is_empty() {
                PrimitiveValue::Empty
            } else {
                PrimitiveValue::from(*value)
            };
            object.put(DataElement::new(Tag(*group, *element), *vr, primitive));
        }
        with_meta(object)
    }

    fn rows_of_pair(a: &DefaultDicomObject, b: &DefaultDicomObject) -> Vec<CompareRow> {
        let a_rows = metadata_rows(a);
        let b_rows = metadata_rows(b);
        compare_rows(&a_rows, a, &b_rows, b)
            .unwrap_or_else(|error| unreachable!("the pair compares: {error:?}"))
    }

    fn result_at<'a>(rows: &'a [CompareRow], tag: &str) -> &'a CompareRow {
        let found = rows.iter().find(|row| row.tag == tag);
        assert!(found.is_some(), "no compare row at {tag}");
        found.unwrap_or_else(|| unreachable!("asserted immediately above"))
    }

    /// PS3.5 6.2. The pad is not part of the value, so 400 plus one space
    /// and 400 plus three spaces are one shown text, while 40 against 40.0
    /// stays changed with no numeric DS equivalence.
    #[test]
    fn trimmed_text_is_the_ordinary_rule() {
        let a = text_object(&[(0x0028, 0x1051, VR::DS, "400 ")]);
        let b = text_object(&[(0x0028, 0x1051, VR::DS, "400   ")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows.first().and_then(|row| row.result),
            Some(RowResult::Equal)
        );

        let b = text_object(&[(0x0028, 0x1051, VR::DS, "40.0")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            rows.first().and_then(|row| row.result),
            Some(RowResult::Changed)
        );
    }

    /// A present-empty row is equal to itself and distinct from an absent
    /// one, and a pad-only PN is VM 1 with an empty text, so it differs
    /// from the VM 0 present-empty row.
    #[test]
    fn present_empty_and_absent_are_separate_lifecycle_controls() {
        let a = text_object(&[(0x0008, 0x0090, VR::PN, "")]);
        let b = text_object(&[(0x0008, 0x0090, VR::PN, "")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            rows.first().and_then(|row| row.result),
            Some(RowResult::Equal)
        );

        let b = text_object(&[]);
        let rows = rows_of_pair(&a, &b);
        let row = result_at(&rows, "(0008,0090)");
        assert_eq!(row.result, Some(RowResult::AbsentB));
        assert!(row.b.is_none());
        assert_eq!(row.a.as_ref().map(|cell| cell.value.as_str()), Some(""));

        let a = text_object(&[(0x0010, 0x0010, VR::PN, "  ")]);
        let b = text_object(&[(0x0010, 0x0010, VR::PN, "")]);
        let rows = rows_of_pair(&a, &b);
        let row = result_at(&rows, "(0010,0010)");
        assert_eq!(row.result, Some(RowResult::Changed));
        assert_eq!(row.a.as_ref().map(|cell| cell.value.as_str()), Some(""));
        assert_eq!(row.b.as_ref().map(|cell| cell.value.as_str()), Some(""));
    }

    /// A VR mismatch, including an implicit UN against an explicit VR, is
    /// changed with both VRs shown.
    #[test]
    fn a_vr_mismatch_is_changed_with_both_vrs_shown() {
        let a = text_object(&[(0x0008, 0x0060, VR::CS, "CT")]);
        let b = text_object(&[(0x0008, 0x0060, VR::LO, "CT")]);
        let rows = rows_of_pair(&a, &b);
        let row = result_at(&rows, "(0008,0060)");
        assert_eq!(row.result, Some(RowResult::Changed));
        assert_eq!(row.a.as_ref().map(|cell| cell.vr.as_str()), Some("CS"));
        assert_eq!(row.b.as_ref().map(|cell| cell.vr.as_str()), Some("LO"));
    }

    /// A clipped pair compares its full stored values, so a difference at
    /// character 1025 reads changed even though both clipped cells show the
    /// same first 1024 characters. Two identical clipped values stay equal.
    #[test]
    fn a_clipped_pair_compares_its_full_stored_values() {
        let long = |tail: &str| {
            let mut value = "x".repeat(1024);
            value.push_str(tail);
            text_object(&[(0x0010, 0x4000, VR::LT, value.as_str())])
        };
        let a = long("A ");
        let b = long("B ");
        let rows = rows_of_pair(&a, &b);
        let row = result_at(&rows, "(0010,4000)");
        assert_eq!(row.result, Some(RowResult::Changed));
        // F-249's clip keeps the first 1024 characters and appends the
        // suffix, so both cells read the same text.
        let mut shown = "x".repeat(1024);
        shown.push_str(" [truncated]");
        assert_eq!(
            row.a.as_ref().map(|cell| cell.value.as_str()),
            Some(shown.as_str())
        );
        assert_eq!(
            row.b.as_ref().map(|cell| cell.value.as_str()),
            Some(shown.as_str())
        );

        let rows = rows_of_pair(&a, &long("A "));
        assert_eq!(
            result_at(&rows, "(0010,4000)").result,
            Some(RowResult::Equal)
        );
    }

    /// A bulk pair compares its full stored values, so a same-length OB of
    /// 66 bytes differing at one byte reads changed despite equal byte
    /// notes.
    #[test]
    fn a_bulk_pair_compares_its_full_stored_values() {
        let ob = |marker: u8| {
            let mut bytes = vec![0_u8; 66];
            if let Some(last) = bytes.last_mut() {
                *last = marker;
            }
            let mut object = InMemDicomObject::new_empty();
            object.put(DataElement::new(
                Tag(0x2050, 0x0020),
                VR::OB,
                PrimitiveValue::from(bytes),
            ));
            with_meta(object)
        };
        let rows = rows_of_pair(&ob(7), &ob(7));
        let row = result_at(&rows, "(2050,0020)");
        assert_eq!(row.result, Some(RowResult::Equal));
        assert_eq!(
            row.a.as_ref().map(|cell| cell.value.as_str()),
            Some("66 bytes")
        );

        let rows = rows_of_pair(&ob(7), &ob(9));
        assert_eq!(
            result_at(&rows, "(2050,0020)").result,
            Some(RowResult::Changed)
        );
    }

    /// The locked primitive-value vector equality of the float arm. NaN is
    /// unequal even to the same payload, and signed zeros are equal. The
    /// values sit over the bulk cap, so the full-value path decides and the
    /// byte notes cannot.
    #[test]
    fn the_float_arm_is_the_locked_vector_equality() {
        let of = |values: Vec<f32>| {
            let mut object = InMemDicomObject::new_empty();
            object.put(DataElement::new(
                Tag(0x0028, 0x1401),
                VR::OF,
                PrimitiveValue::F32(dicom_core::smallvec::SmallVec::from_vec(values)),
            ));
            with_meta(object)
        };
        let mut nan = vec![1.0_f32; 19];
        nan.push(f32::NAN);
        let mut negative = vec![1.0_f32; 19];
        negative.push(-0.0);
        let mut positive = vec![1.0_f32; 19];
        positive.push(0.0);
        let plain = vec![1.0_f32; 20];

        let rows = rows_of_pair(&of(nan.clone()), &of(nan));
        assert_eq!(
            result_at(&rows, "(0028,1401)").result,
            Some(RowResult::Changed)
        );
        let rows = rows_of_pair(&of(negative), &of(positive));
        assert_eq!(
            result_at(&rows, "(0028,1401)").result,
            Some(RowResult::Equal)
        );
        let rows = rows_of_pair(&of(plain.clone()), &of(plain));
        assert_eq!(
            result_at(&rows, "(0028,1401)").result,
            Some(RowResult::Equal)
        );
    }

    /// PS3.5 7.8.1. Two creators reserved in swapped blocks align on the
    /// canonical key of group, creator and low byte, read equal, and
    /// display the A side's raw path.
    #[test]
    fn swapped_private_blocks_align_on_the_canonical_key() {
        let a = text_object(&[
            (0x0009, 0x0010, VR::LO, "AAA"),
            (0x0009, 0x0020, VR::LO, "BBB"),
            (0x0009, 0x1001, VR::LO, "ONE"),
            (0x0009, 0x2001, VR::LO, "TWO"),
        ]);
        let b = text_object(&[
            (0x0009, 0x0010, VR::LO, "BBB"),
            (0x0009, 0x0020, VR::LO, "AAA"),
            (0x0009, 0x1001, VR::LO, "TWO"),
            (0x0009, 0x2001, VR::LO, "ONE"),
        ]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
        let declaration = result_at(&rows, "(0009,0010)");
        assert_eq!(declaration.name, "PrivateCreator");
        assert_eq!(
            declaration.b.as_ref().map(|cell| cell.value.as_str()),
            Some("AAA")
        );
        let data = result_at(&rows, "(0009,1001)");
        assert_eq!(data.name, "");
        assert_eq!(data.a.as_ref().map(|cell| cell.value.as_str()), Some("ONE"));
        assert_eq!(data.b.as_ref().map(|cell| cell.value.as_str()), Some("ONE"));
        let data = result_at(&rows, "(0009,2001)");
        assert_eq!(data.a.as_ref().map(|cell| cell.value.as_str()), Some("TWO"));
        assert_eq!(data.b.as_ref().map(|cell| cell.value.as_str()), Some("TWO"));
    }

    /// PS3.5 7.5. A sequence parent is equal only when its item count and
    /// every aligned descendant are equal, computed bottom-up, and a
    /// different item count or an absent descendant makes it changed. The
    /// child paths carry the walk's own spelling.
    #[test]
    fn sequence_parents_aggregate_their_descendants_bottom_up() {
        let leaf = |value: &str| {
            let mut item = InMemDicomObject::new_empty();
            item.put(DataElement::new(
                Tag(0x0008, 0x103E),
                VR::LO,
                PrimitiveValue::from(value),
            ));
            item
        };
        let sequence = |items: Vec<InMemDicomObject<StandardDataDictionary>>| {
            let mut object = InMemDicomObject::new_empty();
            object.put(DataElement::new(
                Tag(0x0040, 0xA730),
                VR::SQ,
                DicomValue::new_sequence(items, Length::UNDEFINED),
            ));
            with_meta(object)
        };

        let a = sequence(vec![leaf("LEAF")]);
        let b = sequence(vec![leaf("LEAF")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            result_at(&rows, "(0040,A730)").result,
            Some(RowResult::Equal)
        );
        assert_eq!(
            result_at(&rows, "(0040,A730)[0].(0008,103E)").result,
            Some(RowResult::Equal)
        );

        let b = sequence(vec![leaf("LEAF2")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            result_at(&rows, "(0040,A730)").result,
            Some(RowResult::Changed)
        );
        assert_eq!(
            result_at(&rows, "(0040,A730)[0].(0008,103E)").result,
            Some(RowResult::Changed)
        );

        let b = sequence(vec![leaf("LEAF"), leaf("OTHER")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            result_at(&rows, "(0040,A730)").result,
            Some(RowResult::Changed)
        );
        assert_eq!(
            result_at(&rows, "(0040,A730)[0].(0008,103E)").result,
            Some(RowResult::Equal)
        );
        assert_eq!(
            result_at(&rows, "(0040,A730)[1].(0008,103E)").result,
            Some(RowResult::AbsentA)
        );

        let a = sequence(vec![]);
        let b = sequence(vec![]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            result_at(&rows, "(0040,A730)").result,
            Some(RowResult::Equal)
        );
    }

    /// A row of kind notice on either side refuses the comparison as
    /// Incomplete. A UI value is limited to the default repertoire by
    /// PS3.5 6.2, so one non-ASCII character is named by the walk and no
    /// result is published.
    #[test]
    fn a_notice_row_refuses_the_comparison() {
        let plain = text_object(&[(0x0008, 0x0060, VR::CS, "CT")]);
        let named = text_object(&[(0x0008, 0x0018, VR::UI, "1.2.3\u{00D6}4")]);

        let a_rows = metadata_rows(&plain);
        let b_rows = metadata_rows(&named);
        let refused = compare_rows(&a_rows, &plain, &b_rows, &named);
        assert_eq!(refused, Err(CompareError::Incomplete));
        let refused = compare_rows(&b_rows, &named, &a_rows, &plain);
        assert_eq!(refused, Err(CompareError::Incomplete));
    }

    /// The row cap is inherited. A walk that reached it carries the marker,
    /// and the comparison is refused before publication.
    #[test]
    fn a_row_cap_marker_refuses_the_comparison() {
        let filled = |extra: usize| {
            let mut object = InMemDicomObject::new_empty();
            for index in 1..=extra {
                object.put(DataElement::new(
                    Tag(0x1000, fixture_u16(index)),
                    VR::LO,
                    PrimitiveValue::from("X"),
                ));
            }
            with_meta(object)
        };
        let small = text_object(&[(0x0008, 0x0060, VR::CS, "CT")]);
        let over = filled(4095);
        let a_rows = metadata_rows(&over);
        let b_rows = metadata_rows(&small);
        assert_eq!(
            compare_rows(&a_rows, &over, &b_rows, &small),
            Err(CompareError::Incomplete)
        );

        // One element short of the cap with room for the meta rows to
        // spare, so an identical pair at that size still publishes, and
        // every one of its 4000 rows is equal.
        let under = filled(4000);
        let again = filled(4000);
        let a_rows = metadata_rows(&under);
        let b_rows = metadata_rows(&again);
        let rows = compare_rows(&a_rows, &under, &b_rows, &again)
            .unwrap_or_else(|error| unreachable!("the pair under the cap compares: {error:?}"));
        assert_eq!(rows.len(), 4000);
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// The depth cap is inherited the same way, through the marker the walk
    /// appends after the deepest element it walked.
    #[test]
    fn a_depth_cap_marker_refuses_the_comparison() {
        let nested = |levels: usize| {
            let mut leaf = InMemDicomObject::new_empty();
            leaf.put(DataElement::new(
                Tag(0x0008, 0x103E),
                VR::LO,
                PrimitiveValue::from("LEAF"),
            ));
            let mut current = leaf;
            for _ in 0..levels {
                let mut parent = InMemDicomObject::new_empty();
                parent.put(DataElement::new(
                    Tag(0x0040, 0xA730),
                    VR::SQ,
                    DicomValue::new_sequence(vec![current], Length::UNDEFINED),
                ));
                current = parent;
            }
            with_meta(current)
        };
        let too_deep = nested(65);
        let a_rows = metadata_rows(&too_deep);
        let small = text_object(&[(0x0008, 0x0060, VR::CS, "CT")]);
        let b_rows = metadata_rows(&small);
        assert_eq!(
            compare_rows(&a_rows, &too_deep, &b_rows, &small),
            Err(CompareError::Incomplete)
        );

        // Exactly the parse's own limit walks in full with no marker, and
        // two identical deep trees compare equal through every level.
        let at_limit = nested(64);
        let again = nested(64);
        let a_rows = metadata_rows(&at_limit);
        let b_rows = metadata_rows(&again);
        let rows = compare_rows(&a_rows, &at_limit, &b_rows, &again)
            .unwrap_or_else(|error| unreachable!("the pair at the limit compares: {error:?}"));
        assert_eq!(rows.len(), 65);
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// A single text item and a one-item list are one stored form. The
    /// parse holds a text value as a list while an in-memory build may hold
    /// one string, so an LT of 1030 x's held as each compares its full
    /// values item by item and is equal, past the value cap.
    #[test]
    fn a_single_text_item_and_a_one_item_list_are_one_form() {
        let value = "x".repeat(1030);
        let lt = |primitive: PrimitiveValue| {
            let mut object = InMemDicomObject::new_empty();
            object.put(DataElement::new(Tag(0x0010, 0x4000), VR::LT, primitive));
            with_meta(object)
        };
        let single = lt(PrimitiveValue::Str(value.clone()));
        let list = lt(PrimitiveValue::Strs(
            dicom_core::smallvec::SmallVec::from_vec(vec![value]),
        ));
        let rows = rows_of_pair(&single, &list);
        let row = result_at(&rows, "(0010,4000)");
        assert_eq!(row.result, Some(RowResult::Equal));
    }

    /// PS3.5 6.2, the row text's own padding rule applied to the full
    /// value. Two LT values of 1030 characters that differ only in two
    /// trailing spaces past the value cap are one value, so the clipped pair
    /// is equal. A leading space is significant for LT, so a value shifted
    /// by one leading space past the cap is changed.
    #[test]
    fn a_clipped_pair_ignores_a_pad_only_difference_past_the_cap() {
        let long = |head: &str, tail: &str| {
            let mut value = head.to_owned();
            value.push_str(&"x".repeat(1030));
            value.push_str(tail);
            text_object(&[(0x0010, 0x4000, VR::LT, value.as_str())])
        };
        let rows = rows_of_pair(&long("", ""), &long("", "  "));
        let row = result_at(&rows, "(0010,4000)");
        assert_eq!(row.result, Some(RowResult::Equal));
        assert_eq!(row.a, row.b);

        let rows = rows_of_pair(&long("", ""), &long("", "\0\0"));
        assert_eq!(
            result_at(&rows, "(0010,4000)").result,
            Some(RowResult::Equal)
        );

        let rows = rows_of_pair(&long("", ""), &long(" ", ""));
        assert_eq!(
            result_at(&rows, "(0010,4000)").result,
            Some(RowResult::Changed)
        );
    }

    fn private_sequence(
        creator_at: u16,
        sequence_at: u16,
        items: Vec<InMemDicomObject<StandardDataDictionary>>,
    ) -> DefaultDicomObject {
        let mut object = InMemDicomObject::new_empty();
        object.put(DataElement::new(
            Tag(0x0009, creator_at),
            VR::LO,
            PrimitiveValue::from("AAA"),
        ));
        object.put(DataElement::new(
            Tag(0x0009, sequence_at),
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
        // The creator's next element, which follows the sequence's subtree
        // in walk order on both sides.
        object.put(DataElement::new(
            Tag(0x0009, sequence_at + 1),
            VR::LO,
            PrimitiveValue::from("TAIL"),
        ));
        with_meta(object)
    }

    fn uid_item(values: &[(u16, &str)]) -> InMemDicomObject<StandardDataDictionary> {
        let mut item = InMemDicomObject::new_empty();
        for (element, value) in values {
            item.put(DataElement::new(
                Tag(0x0008, *element),
                VR::UI,
                PrimitiveValue::from(*value),
            ));
        }
        item
    }

    /// PS3.5 7.8.1. One creator reserved in block 10 by A and block 20 by B
    /// owns a private sequence at (0009,1001) and (0009,2001). The canonical
    /// key substitutes the creator at the sequence's own path segment, so
    /// its descendants align by item position under it, display A's raw
    /// path, and the parent aggregates them.
    #[test]
    fn paired_private_sequences_at_different_raw_addresses_aggregate() {
        let same_a = private_sequence(0x0010, 0x1001, vec![uid_item(&[(0x1150, "1.2.3")])]);
        let same_b = private_sequence(0x0020, 0x2001, vec![uid_item(&[(0x1150, "1.2.3")])]);
        let rows = rows_of_pair(&same_a, &same_b);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0009,0010)",
                "(0009,1001)",
                "(0009,1001)[0].(0008,1150)",
                "(0009,1002)",
            ]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));

        // One changed descendant makes the paired parent changed.
        let changed_b = private_sequence(0x0020, 0x2001, vec![uid_item(&[(0x1150, "1.2.4")])]);
        let rows = rows_of_pair(&same_a, &changed_b);
        let child = result_at(&rows, "(0009,1001)[0].(0008,1150)");
        assert_eq!(child.result, Some(RowResult::Changed));
        assert_eq!(
            child.b.as_ref().map(|cell| cell.value.as_str()),
            Some("1.2.4")
        );
        assert_eq!(
            result_at(&rows, "(0009,1001)").result,
            Some(RowResult::Changed)
        );

        // A descendant only B holds displays B's raw path, sorts inside the
        // aligned parent's subtree, before the creator's next element, and
        // makes the parent changed.
        let extra_b = private_sequence(
            0x0020,
            0x2001,
            vec![uid_item(&[(0x1150, "1.2.3"), (0x1155, "1.2.9")])],
        );
        let rows = rows_of_pair(&same_a, &extra_b);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0009,0010)",
                "(0009,1001)",
                "(0009,1001)[0].(0008,1150)",
                "(0009,2001)[0].(0008,1155)",
                "(0009,1002)",
            ]
        );
        assert_eq!(
            result_at(&rows, "(0009,2001)[0].(0008,1155)").result,
            Some(RowResult::AbsentA)
        );
        assert_eq!(
            result_at(&rows, "(0009,1001)[0].(0008,1150)").result,
            Some(RowResult::Equal)
        );
        assert_eq!(
            result_at(&rows, "(0009,1001)").result,
            Some(RowResult::Changed)
        );
    }

    fn icon_sequence(pixels: Option<Vec<u8>>, rows_value: &str) -> DefaultDicomObject {
        let mut item = InMemDicomObject::new_empty();
        item.put(DataElement::new(
            Tag(0x0028, 0x0004),
            VR::CS,
            PrimitiveValue::from(rows_value),
        ));
        if let Some(pixels) = pixels {
            item.put(DataElement::new(
                Tag(0x7FE0, 0x0010),
                VR::OB,
                PrimitiveValue::from(pixels),
            ));
        }
        let mut object = InMemDicomObject::new_empty();
        object.put(DataElement::new(
            Tag(0x0088, 0x0200),
            VR::SQ,
            DicomValue::new_sequence(vec![item], Length::UNDEFINED),
        ));
        with_meta(object)
    }

    /// A Pixel Data row inside an Icon Image Sequence item is not compared.
    /// Held by one side only it is a presence difference, so the parent is
    /// changed. Held by both it says nothing either way, so an otherwise
    /// equal parent is not compared rather than equal, and a changed sibling
    /// still makes the parent changed.
    #[test]
    fn a_nested_pixel_row_is_never_counted_as_equal() {
        let with_pixels = icon_sequence(Some(vec![1_u8; 8]), "MONOCHROME2");
        let other_pixels = icon_sequence(Some(vec![2_u8; 8]), "MONOCHROME2");
        let without = icon_sequence(None, "MONOCHROME2");

        let rows = rows_of_pair(&with_pixels, &without);
        let pixel = result_at(&rows, "(0088,0200)[0].(7FE0,0010)");
        assert_eq!(pixel.result, None);
        assert!(pixel.b.is_none());
        assert_eq!(
            result_at(&rows, "(0088,0200)").result,
            Some(RowResult::Changed)
        );

        let rows = rows_of_pair(&with_pixels, &other_pixels);
        assert_eq!(result_at(&rows, "(0088,0200)[0].(7FE0,0010)").result, None);
        assert_eq!(
            result_at(&rows, "(0088,0200)[0].(0028,0004)").result,
            Some(RowResult::Equal)
        );
        assert_eq!(result_at(&rows, "(0088,0200)").result, None);

        let changed = icon_sequence(Some(vec![1_u8; 8]), "RGB");
        let rows = rows_of_pair(&with_pixels, &changed);
        assert_eq!(
            result_at(&rows, "(0088,0200)").result,
            Some(RowResult::Changed)
        );
    }

    /// A sequence only one side holds keeps its absent result, and so do its
    /// descendants, rather than reading changed.
    #[test]
    fn an_absent_parent_keeps_its_absent_result() {
        let a = private_sequence(0x0010, 0x1001, vec![uid_item(&[(0x1150, "1.2.3")])]);
        let b = text_object(&[(0x0009, 0x0010, VR::LO, "AAA")]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(
            result_at(&rows, "(0009,1001)").result,
            Some(RowResult::AbsentB)
        );
        assert_eq!(
            result_at(&rows, "(0009,1001)[0].(0008,1150)").result,
            Some(RowResult::AbsentB)
        );
    }

    /// PS3.5 7.8.1 lets one container reserve AAA twice, at (0009,0010)
    /// and (0009,0011), with ONE at (0009,1001) and TWO at (0009,1101).
    /// Such a creator keys like a creator-less block, by raw element, so
    /// the identical pair is four equal rows, and a B whose second block
    /// reads TWX instead of TWO is changed at (0009,1101) only.
    ///
    /// Against a B reserving AAA once at (0009,0010) with ONE at
    /// (0009,1001), B's rows key by creator and low byte, A's by raw
    /// element, so nothing aligns. A's four rows are entries 0 to 3 and
    /// B's two are entries 4 and 5, so each raw tag lists A's row first.
    #[test]
    fn a_creator_reserved_twice_keys_by_raw_address() {
        let twice = |second: &str| {
            text_object(&[
                (0x0009, 0x0010, VR::LO, "AAA"),
                (0x0009, 0x0011, VR::LO, "AAA"),
                (0x0009, 0x1001, VR::LO, "ONE"),
                (0x0009, 0x1101, VR::LO, second),
            ])
        };
        let shown = |rows: &[CompareRow]| -> Vec<(String, Option<RowResult>)> {
            rows.iter()
                .map(|row| (row.tag.clone(), row.result))
                .collect()
        };
        let expect = |pairs: &[(&str, RowResult)]| -> Vec<(String, Option<RowResult>)> {
            pairs
                .iter()
                .map(|(tag, result)| ((*tag).to_owned(), Some(*result)))
                .collect()
        };

        let rows = rows_of_pair(&twice("TWO"), &twice("TWO"));
        assert_eq!(
            shown(&rows),
            expect(&[
                ("(0009,0010)", RowResult::Equal),
                ("(0009,0011)", RowResult::Equal),
                ("(0009,1001)", RowResult::Equal),
                ("(0009,1101)", RowResult::Equal),
            ])
        );

        let rows = rows_of_pair(&twice("TWO"), &twice("TWX"));
        assert_eq!(
            shown(&rows),
            expect(&[
                ("(0009,0010)", RowResult::Equal),
                ("(0009,0011)", RowResult::Equal),
                ("(0009,1001)", RowResult::Equal),
                ("(0009,1101)", RowResult::Changed),
            ])
        );

        let once = text_object(&[
            (0x0009, 0x0010, VR::LO, "AAA"),
            (0x0009, 0x1001, VR::LO, "ONE"),
        ]);
        let rows = rows_of_pair(&twice("TWO"), &once);
        assert_eq!(
            shown(&rows),
            expect(&[
                ("(0009,0010)", RowResult::AbsentB),
                ("(0009,0010)", RowResult::AbsentA),
                ("(0009,0011)", RowResult::AbsentB),
                ("(0009,1001)", RowResult::AbsentB),
                ("(0009,1001)", RowResult::AbsentA),
                ("(0009,1101)", RowResult::AbsentB),
            ])
        );
    }

    /// The twice-reserved rule is per container. Each side's Content
    /// Sequence (0040,A730) item reserves AAA twice, at (0009,0010) and
    /// (0009,0011) with ONE at (0009,1001) and TWO at (0009,1101), so the
    /// item's rows key by raw element. At the top level A reserves AAA once
    /// at (0009,0010) with TOP at (0009,1001), and B once at (0009,0020)
    /// with TOP at (0009,2001), so the top-level rows key by creator and
    /// low byte and align across the blocks. Every row is equal, the top
    /// level showing A's raw paths.
    #[test]
    fn a_creator_reserved_twice_in_a_nested_item_keys_by_raw_address() {
        let side = |block: u16| {
            let mut item = InMemDicomObject::new_empty();
            for (element, value) in [
                (0x0010, "AAA"),
                (0x0011, "AAA"),
                (0x1001, "ONE"),
                (0x1101, "TWO"),
            ] {
                item.put(DataElement::new(
                    Tag(0x0009, element),
                    VR::LO,
                    PrimitiveValue::from(value),
                ));
            }
            let mut object = nested_sequence((0x0040, 0xA730), vec![item]);
            object.put(DataElement::new(
                Tag(0x0009, block),
                VR::LO,
                PrimitiveValue::from("AAA"),
            ));
            object.put(DataElement::new(
                Tag(0x0009, (block << 8) | 0x0001),
                VR::LO,
                PrimitiveValue::from("TOP"),
            ));
            with_meta(object)
        };
        let rows = rows_of_pair(&side(0x0010), &side(0x0020));
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0009,0010)",
                "(0009,1001)",
                "(0040,A730)",
                "(0040,A730)[0].(0009,0010)",
                "(0040,A730)[0].(0009,0011)",
                "(0040,A730)[0].(0009,1001)",
                "(0040,A730)[0].(0009,1101)",
            ]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// The twice-reserved rule is per item. Each side's Content Sequence
    /// (0040,A730) holds two items, and each item reserves AAA once, A at
    /// (0009,0010) in both items and B at (0009,0020) in item [0] and
    /// (0009,0030) in item [1], with ONE and TWO at the block's 01 element.
    /// Each item is its own container holding AAA once, so every row keys
    /// by creator and low byte, the items align by position, and all five
    /// rows are equal with A's raw paths.
    #[test]
    fn a_creator_reserved_once_in_each_of_two_items_aligns() {
        let reserved = |block: u16, value: &str| {
            let mut item = InMemDicomObject::new_empty();
            item.put(DataElement::new(
                Tag(0x0009, block),
                VR::LO,
                PrimitiveValue::from("AAA"),
            ));
            item.put(DataElement::new(
                Tag(0x0009, (block << 8) | 0x0001),
                VR::LO,
                PrimitiveValue::from(value),
            ));
            item
        };
        let side = |first: u16, second: u16| {
            with_meta(nested_sequence(
                (0x0040, 0xA730),
                vec![reserved(first, "ONE"), reserved(second, "TWO")],
            ))
        };
        let rows = rows_of_pair(&side(0x0010, 0x0010), &side(0x0020, 0x0030));
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0040,A730)",
                "(0040,A730)[0].(0009,0010)",
                "(0040,A730)[0].(0009,1001)",
                "(0040,A730)[1].(0009,0010)",
                "(0040,A730)[1].(0009,1001)",
            ]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// PS3.5 7.8.1 gives the declarations (gggg,0010) to (gggg,00FF), so a
    /// reservation in the last block counts too. One file reserves AAA at
    /// (0009,0010) and (0009,00FF), with ONE at (0009,1001) and TWO at
    /// (0009,FF01). AAA is reserved twice, so every row keys by raw element,
    /// and against itself the file is four equal rows.
    #[test]
    fn a_reservation_in_the_last_block_counts() {
        let object = text_object(&[
            (0x0009, 0x0010, VR::LO, "AAA"),
            (0x0009, 0x00FF, VR::LO, "AAA"),
            (0x0009, 0x1001, VR::LO, "ONE"),
            (0x0009, 0xFF01, VR::LO, "TWO"),
        ]);
        let rows = rows_of_pair(&object, &object);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            ["(0009,0010)", "(0009,00FF)", "(0009,1001)", "(0009,FF01)"]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// Reservations count by row creator, not by shown value. One file
    /// declares 64 x's and A at (0009,0010) and 64 x's and B at (0009,0011),
    /// with ONE at (0009,1001) and TWO at (0009,1101). Both row creators
    /// are the clipped 64 x's, so that creator is reserved twice and every
    /// row keys by raw element. Against itself the file is four equal rows,
    /// each declaration paired with its own raw address.
    #[test]
    fn reservations_count_by_the_clipped_row_creator() {
        let creator = |last: &str| {
            let mut value = "x".repeat(64);
            value.push_str(last);
            value
        };
        let (first, second) = (creator("A"), creator("B"));
        let object = text_object(&[
            (0x0009, 0x0010, VR::LO, first.as_str()),
            (0x0009, 0x0011, VR::LO, second.as_str()),
            (0x0009, 0x1001, VR::LO, "ONE"),
            (0x0009, 0x1101, VR::LO, "TWO"),
        ]);
        let rows = rows_of_pair(&object, &object);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            ["(0009,0010)", "(0009,0011)", "(0009,1001)", "(0009,1101)"]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
        let declaration = result_at(&rows, "(0009,0011)");
        assert_eq!(
            declaration.b.as_ref().map(|cell| cell.value.as_str()),
            Some(second.as_str())
        );
    }

    /// The twice-reserved rule is per group. A reserves AAA once in group
    /// 0009 and once in group 0011, each at block 10 with one element, ONE
    /// and TWO. B does the same at block 20. Each group holds AAA once, so
    /// every row keys by creator and low byte, the blocks align across the
    /// two sides, and all four rows are equal with A's raw paths.
    #[test]
    fn a_creator_reserved_once_in_each_of_two_groups_aligns() {
        let side = |block: u16| {
            text_object(&[
                (0x0009, block, VR::LO, "AAA"),
                (0x0009, (block << 8) | 0x0001, VR::LO, "ONE"),
                (0x0011, block, VR::LO, "AAA"),
                (0x0011, (block << 8) | 0x0001, VR::LO, "TWO"),
            ])
        };
        let rows = rows_of_pair(&side(0x0010), &side(0x0020));
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            ["(0009,0010)", "(0009,1001)", "(0011,0010)", "(0011,1001)"]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// PS3.5 6.2, LO trailing spaces are padding, and F-249's
    /// `creator_text` trims them, so a declaration AAA and a declaration
    /// AAA plus one space are one creator. A reserves AAA at (0009,0010)
    /// with ONE at (0009,1001), B reserves AAA plus a space at (0009,0020)
    /// with ONE at (0009,2001). Both rows align on creator AAA and are
    /// equal, showing A's raw paths and the trimmed text on both sides.
    #[test]
    fn a_pad_only_creator_difference_is_one_creator() {
        let a = text_object(&[
            (0x0009, 0x0010, VR::LO, "AAA"),
            (0x0009, 0x1001, VR::LO, "ONE"),
        ]);
        let b = text_object(&[
            (0x0009, 0x0020, VR::LO, "AAA "),
            (0x0009, 0x2001, VR::LO, "ONE"),
        ]);
        let rows = rows_of_pair(&a, &b);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(tags, ["(0009,0010)", "(0009,1001)"]);
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
        let declaration = result_at(&rows, "(0009,0010)");
        assert_eq!(declaration.a, declaration.b);
        assert_eq!(
            declaration.b.as_ref().map(|cell| cell.value.as_str()),
            Some("AAA")
        );
    }

    /// Items stay depth-first. A Referenced Study Sequence (0008,1110) of
    /// two items, each holding (0008,1150) and (0008,1155), lists item [0]'s
    /// two children before item [1]'s, never the two (0008,1150) rows
    /// together.
    #[test]
    fn items_stay_depth_first_with_two_children_each() {
        let child = || uid_item(&[(0x1150, "1.2"), (0x1155, "1.2")]);
        let object = with_meta(nested_sequence((0x0008, 0x1110), vec![child(), child()]));
        let rows = rows_of_pair(&object, &object);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0008,1110)",
                "(0008,1110)[0].(0008,1150)",
                "(0008,1110)[0].(0008,1155)",
                "(0008,1110)[1].(0008,1150)",
                "(0008,1110)[1].(0008,1155)",
            ]
        );
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    fn nested_sequence(
        tag: (u16, u16),
        items: Vec<InMemDicomObject<StandardDataDictionary>>,
    ) -> InMemDicomObject<StandardDataDictionary> {
        let mut object = InMemDicomObject::new_empty();
        object.put(DataElement::new(
            Tag(tag.0, tag.1),
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
        object
    }

    /// PS3.5 7.5, a change two levels down. Referenced Series Sequence
    /// (0008,1115) holds one item with Referenced Image Sequence (0008,1140),
    /// whose one item holds Referenced SOP Instance UID (0008,1155). The
    /// leaf 1.2.3 against 1.2.4 is changed, so its parent (0008,1140) is
    /// changed, and so is the grandparent (0008,1115), because the parent
    /// is final before the grandparent reads it.
    #[test]
    fn a_change_two_levels_down_reaches_the_grandparent() {
        let tree = |uid: &str| {
            let leaf = uid_item(&[(0x1155, uid)]);
            let middle = nested_sequence((0x0008, 0x1140), vec![leaf]);
            with_meta(nested_sequence((0x0008, 0x1115), vec![middle]))
        };
        let rows = rows_of_pair(&tree("1.2.3"), &tree("1.2.4"));
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0008,1115)",
                "(0008,1115)[0].(0008,1140)",
                "(0008,1115)[0].(0008,1140)[0].(0008,1155)",
            ]
        );
        assert!(
            rows.iter()
                .all(|row| row.result == Some(RowResult::Changed))
        );

        let rows = rows_of_pair(&tree("1.2.3"), &tree("1.2.3"));
        assert!(rows.iter().all(|row| row.result == Some(RowResult::Equal)));
    }

    /// An icon item holding Pixel Data on both sides, followed in tag order
    /// by a changed sibling. The pixel row is not compared and is read
    /// first, which leaves the parent not compared. The private sibling
    /// (7FE1,1001) of creator ICON sorts after (7FE0,0010), reads X against
    /// Y, is changed, and so makes the parent changed over its null.
    #[test]
    fn a_changed_sibling_after_compared_pixels_makes_the_parent_changed() {
        let icon = |value: &str| {
            let mut item = InMemDicomObject::new_empty();
            item.put(DataElement::new(
                Tag(0x7FE0, 0x0010),
                VR::OB,
                PrimitiveValue::from(vec![1_u8; 8]),
            ));
            item.put(DataElement::new(
                Tag(0x7FE1, 0x0010),
                VR::LO,
                PrimitiveValue::from("ICON"),
            ));
            item.put(DataElement::new(
                Tag(0x7FE1, 0x1001),
                VR::LO,
                PrimitiveValue::from(value),
            ));
            with_meta(nested_sequence((0x0088, 0x0200), vec![item]))
        };
        let rows = rows_of_pair(&icon("X"), &icon("Y"));
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "(0088,0200)",
                "(0088,0200)[0].(7FE0,0010)",
                "(0088,0200)[0].(7FE1,0010)",
                "(0088,0200)[0].(7FE1,1001)",
            ]
        );
        assert_eq!(result_at(&rows, "(0088,0200)[0].(7FE0,0010)").result, None);
        assert_eq!(
            result_at(&rows, "(0088,0200)[0].(7FE1,1001)").result,
            Some(RowResult::Changed)
        );
        assert_eq!(
            result_at(&rows, "(0088,0200)").result,
            Some(RowResult::Changed)
        );

        // The control: the same pair with an equal sibling is not compared.
        let rows = rows_of_pair(&icon("X"), &icon("X"));
        assert_eq!(result_at(&rows, "(0088,0200)").result, None);
    }

    /// A clipped difference in item [1]. Each side's sequence holds two
    /// items of one LT (0010,4000) of 1025 characters. Item [0] is equal.
    /// Item [1] differs at character 1025, past the 1024-character cap, so
    /// its cells read alike and only the full stored value of item [1],
    /// located through its own ordinal, shows the change.
    #[test]
    fn a_clipped_difference_in_a_later_item_is_found_at_its_own_item() {
        let long = |tail: &str| {
            let mut value = "x".repeat(1024);
            value.push_str(tail);
            let mut item = InMemDicomObject::new_empty();
            item.put(DataElement::new(
                Tag(0x0010, 0x4000),
                VR::LT,
                PrimitiveValue::from(value),
            ));
            item
        };
        let a = with_meta(nested_sequence(
            (0x0040, 0xA730),
            vec![long("A"), long("A")],
        ));
        let b = with_meta(nested_sequence(
            (0x0040, 0xA730),
            vec![long("A"), long("B")],
        ));
        let rows = rows_of_pair(&a, &b);
        let later = result_at(&rows, "(0040,A730)[1].(0010,4000)");
        assert_eq!(later.result, Some(RowResult::Changed));
        assert_eq!(later.a, later.b);
        assert_eq!(
            result_at(&rows, "(0040,A730)[0].(0010,4000)").result,
            Some(RowResult::Equal)
        );
        assert_eq!(
            result_at(&rows, "(0040,A730)").result,
            Some(RowResult::Changed)
        );
    }

    /// PS3.5 7.8.1 with no creator to name a block. A holds an empty
    /// declaration at (0009,0010) and X at (0009,1001), B the same at
    /// (0009,0020) and (0009,2001). An empty declaration keeps its raw
    /// element, 0010 against 0020, and so does a creator-less data element,
    /// 1001 against 2001, so nothing aligns and all four rows are absent.
    #[test]
    fn creator_less_blocks_at_different_raw_addresses_do_not_align() {
        let a = text_object(&[(0x0009, 0x0010, VR::LO, ""), (0x0009, 0x1001, VR::LO, "X")]);
        let b = text_object(&[(0x0009, 0x0020, VR::LO, ""), (0x0009, 0x2001, VR::LO, "X")]);
        let rows = rows_of_pair(&a, &b);
        let shown: Vec<(&str, Option<RowResult>)> = rows
            .iter()
            .map(|row| (row.tag.as_str(), row.result))
            .collect();
        assert_eq!(
            shown,
            [
                ("(0009,0010)", Some(RowResult::AbsentB)),
                ("(0009,0020)", Some(RowResult::AbsentA)),
                ("(0009,1001)", Some(RowResult::AbsentB)),
                ("(0009,2001)", Some(RowResult::AbsentA)),
            ]
        );
    }

    /// PS3.5 6.2 gives LO 64 characters at most, and F-249's row creator of
    /// a declaration and of its data elements is the first 64 characters of
    /// the declaration's value. A declares 64 x's and A, B declares 64 x's
    /// and B, each at (0009,0010) with ONE at (0009,1001). Both
    /// declarations key on the 64 x's, so they align as one changed row
    /// with their full shown values, and the data element under them is
    /// equal.
    #[test]
    fn a_declaration_keys_on_its_first_64_characters() {
        let creator = |last: &str| {
            let mut value = "x".repeat(64);
            value.push_str(last);
            value
        };
        let (a_creator, b_creator) = (creator("A"), creator("B"));
        let a = text_object(&[
            (0x0009, 0x0010, VR::LO, a_creator.as_str()),
            (0x0009, 0x1001, VR::LO, "ONE"),
        ]);
        let b = text_object(&[
            (0x0009, 0x0010, VR::LO, b_creator.as_str()),
            (0x0009, 0x1001, VR::LO, "ONE"),
        ]);
        let rows = rows_of_pair(&a, &b);
        assert_eq!(rows.len(), 2);
        let declaration = result_at(&rows, "(0009,0010)");
        assert_eq!(declaration.result, Some(RowResult::Changed));
        assert_eq!(
            declaration.a.as_ref().map(|cell| cell.value.as_str()),
            Some(a_creator.as_str())
        );
        assert_eq!(
            declaration.b.as_ref().map(|cell| cell.value.as_str()),
            Some(b_creator.as_str())
        );
        assert_eq!(
            result_at(&rows, "(0009,1001)").result,
            Some(RowResult::Equal)
        );
    }

    /// The value field F-249's row JSON writes for the first row at `tag`.
    /// Its keys run tag, vr, name, value, vm, so the escaped value runs from
    /// the value key to the vm key, which an escaped quote cannot fake.
    fn f249_escaped_value(json: &str, tag: &str) -> Option<String> {
        let row = json.get(json.find(&format!("{{\"tag\":\"{tag}\""))?..)?;
        let value = row.get(row.find(",\"value\":")? + ",\"value\":".len()..)?;
        Some(value.get(..value.find(",\"vm\":")?)?.to_owned())
    }

    /// The compare reply's escaper is a copy of F-249's, so the two must
    /// not drift. Each tricky text sits in an LT (0010,4000), which PS3.5
    /// 6.2 gives no value delimiter, and the walk's shown text of it is
    /// escaped by compare's own escaper and read back from F-249's row JSON
    /// of the same object. The two escaped forms are identical. The set
    /// holds the quote, the backslash, the three named controls, C0 and C1
    /// controls on both sides of the named ones, DEL, and non-control
    /// characters beyond ASCII.
    #[test]
    fn the_escaper_matches_f249s_row_json() {
        let tricky = [
            "quote \" here",
            "back \\ slash",
            "line\nfeed",
            "carriage\rreturn",
            "tab\there",
            "soh \u{1} x",
            "unit \u{1f} x",
            "backspace \u{8} x",
            "del \u{7f} x",
            "next line \u{85} x",
            "line separator \u{2028} x",
            "\u{c9}l\u{e9}ment \u{fffd}",
        ];
        for text in tricky {
            let object = text_object(&[(0x0010, 0x4000, VR::LT, text)]);
            let rows = metadata_rows(&object);
            let row = rows.iter().find(|row| row.tag == "(0010,4000)");
            assert!(row.is_some(), "the LT row of {text:?}");
            let shown = row.map(|row| row.value.as_str()).unwrap_or_default();
            assert_eq!(shown, text, "the walk shows {text:?} whole");
            let mut ours = String::new();
            json_string(&mut ours, shown);
            let theirs =
                f249_escaped_value(&ocelli_dicom::metadata_rows_json(&object), "(0010,4000)");
            assert_eq!(Some(ours), theirs, "the escaped form of {text:?}");
        }
    }
}
