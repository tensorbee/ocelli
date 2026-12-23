//! F-141 bounded bulk storage for ordered SR content trees.
//!
//! Version 1 uses a 20-byte envelope followed by length-framed subtrees.
//! Numeric values are stored as little-endian IEEE-754 or two's-complement
//! bits. Concepts use the same PS3.3 section 8.8 fields as the document API.

use crate::documents::{Concept, ContentItem, valid_item_fields};

const MAGIC: &[u8; 8] = b"OCABULK\0";
const VERSION: u16 = 1;
const NODE_COUNT_OFFSET: usize = 16;
const BULK_START: usize = 4_000;
const MAX_NODES: usize = 1_000_000;
const MAX_DEPTH: u8 = 64;
const MAX_BYTES: usize = 256 * 1024 * 1024;
const MAX_STRING_BYTES: usize = 1024 * 1024;

// The value type and concept tuple contribute four required string lengths.
const REQUIRED_STRING_BYTES: usize = 4 * size_of::<u32>();
const NODE_MIN_BYTES: usize = 4 + 4 + 2 + REQUIRED_STRING_BYTES;
const KNOWN_FIELDS: u16 = (1 << 14) - 1;

/// Why a bulk annotation collection could not be read or written.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BulkAnnotationError {
    /// A byte or count is incompatible with the v1 encoding.
    #[error("invalid bulk annotation framing")]
    Format,
    /// The input names a bulk format version this reader does not support.
    #[error("unsupported bulk annotation version")]
    Version,
    /// The collection is outside the bulk size, count or depth bounds.
    #[error("bulk annotation limit exceeded")]
    Limit,
    /// A node violates SR content rules or has invalid coordinates or numbers.
    #[error("invalid bulk annotation content item")]
    Item,
    /// Memory could not be reserved for the bounded operation.
    #[error("bulk annotation allocation failed")]
    Allocation,
}

type BulkResult<T> = Result<T, BulkAnnotationError>;

/// Encode an ordered collection of DICOM SR content trees as Ocelli bulk
/// annotations. The bulk tier starts at 4,000 content nodes including children.
///
/// # Errors
///
/// Refuses invalid content and collections outside the format's count, depth
/// and byte limits. The caller receives bytes only after successful encoding.
pub fn write_bulk_annotations(items: &[ContentItem]) -> Result<Vec<u8>, BulkAnnotationError> {
    if items.len() > MAX_NODES {
        return Err(BulkAnnotationError::Limit);
    }
    let mut writer = Writer {
        bytes: Vec::new(),
        nodes: 0,
    };
    writer.write(MAGIC)?;
    writer.write(&VERSION.to_le_bytes())?;
    writer.write(&0_u16.to_le_bytes())?;
    writer.count(items.len())?;
    writer.count(0)?;
    for root in items {
        writer.item(root, 1)?;
    }
    if writer.nodes < BULK_START {
        return Err(BulkAnnotationError::Limit);
    }
    writer.patch_count(NODE_COUNT_OFFSET, writer.nodes)?;
    Ok(writer.bytes)
}

/// Decode an Ocelli bulk annotation document into its ordered SR content trees.
///
/// # Errors
///
/// Refuses unsupported versions, invalid byte framing or content, and input
/// outside the format limits. A failed read returns no partial collection.
pub fn read_bulk_annotations(bytes: &[u8]) -> Result<Vec<ContentItem>, BulkAnnotationError> {
    if bytes.len() > MAX_BYTES {
        return Err(BulkAnnotationError::Limit);
    }
    let mut reader = Reader(bytes);
    if reader.take(MAGIC.len())? != MAGIC {
        return Err(BulkAnnotationError::Format);
    }
    if u16::from_le_bytes(reader.array()?) != VERSION {
        return Err(BulkAnnotationError::Version);
    }
    if u16::from_le_bytes(reader.array()?) != 0 {
        return Err(BulkAnnotationError::Format);
    }
    let roots = reader.count()?;
    let mut remaining = reader.count()?;
    if !(BULK_START..=MAX_NODES).contains(&remaining) {
        return Err(BulkAnnotationError::Limit);
    }
    if roots == 0 || remaining > reader.0.len() / NODE_MIN_BYTES {
        return Err(BulkAnnotationError::Format);
    }
    let items = reader.items(roots, 1, &mut remaining)?;
    if remaining != 0 || !reader.0.is_empty() {
        return Err(BulkAnnotationError::Format);
    }
    Ok(items)
}

struct Writer {
    bytes: Vec<u8>,
    nodes: usize,
}

impl Writer {
    fn write(&mut self, data: &[u8]) -> BulkResult<()> {
        let size = self
            .bytes
            .len()
            .checked_add(data.len())
            .filter(|&length| length <= MAX_BYTES)
            .ok_or(BulkAnnotationError::Limit)?;
        if size > self.bytes.capacity() {
            let capacity = size.max(self.bytes.capacity().saturating_mul(2).min(MAX_BYTES));
            self.bytes
                .try_reserve_exact(capacity - self.bytes.len())
                .map_err(|_| BulkAnnotationError::Allocation)?;
        }
        self.bytes.extend_from_slice(data);
        Ok(())
    }

    fn count(&mut self, count: usize) -> BulkResult<()> {
        let count = u32::try_from(count).map_err(|_| BulkAnnotationError::Limit)?;
        self.write(&count.to_le_bytes())
    }

    fn patch_count(&mut self, at: usize, count: usize) -> BulkResult<()> {
        let count = u32::try_from(count).map_err(|_| BulkAnnotationError::Limit)?;
        self.bytes
            .get_mut(at..at + size_of::<u32>())
            .ok_or(BulkAnnotationError::Format)?
            .copy_from_slice(&count.to_le_bytes());
        Ok(())
    }

    fn string(&mut self, value: &str) -> BulkResult<()> {
        if value.len() > MAX_STRING_BYTES {
            return Err(BulkAnnotationError::Limit);
        }
        self.count(value.len())?;
        self.write(value.as_bytes())
    }

    fn optional_string(&mut self, value: Option<&str>) -> BulkResult<()> {
        if let Some(value) = value {
            self.string(value)?;
        }
        Ok(())
    }

    fn concept(&mut self, concept: &Concept) -> BulkResult<()> {
        self.string(&concept.scheme)?;
        self.string(&concept.value)?;
        self.string(&concept.meaning)
    }

    fn number(&mut self, value: f64) -> BulkResult<()> {
        if !value.is_finite() {
            return Err(BulkAnnotationError::Item);
        }
        self.write(&value.to_le_bytes())
    }

    fn points(&mut self, points: &[Vec<f64>]) -> BulkResult<()> {
        self.count(points.len())?;
        for point in points {
            if !(2..=3).contains(&point.len()) {
                return Err(BulkAnnotationError::Item);
            }
            self.count(point.len())?;
            for &coordinate in point {
                self.number(coordinate)?;
            }
        }
        Ok(())
    }

    fn item(&mut self, item: &ContentItem, depth: u8) -> BulkResult<()> {
        if depth > MAX_DEPTH || self.nodes == MAX_NODES {
            return Err(BulkAnnotationError::Limit);
        }
        if !valid_item_fields(item, depth == 1, f64::is_finite) {
            return Err(BulkAnnotationError::Item);
        }
        self.nodes += 1;
        let start = self.bytes.len();
        self.count(0)?;
        self.count(item.children.len())?;
        let presence = [
            item.relationship.is_some(),
            item.text.is_some(),
            item.number.is_some(),
            item.unit.is_some(),
            item.unit_meaning.is_some(),
            item.unit_version.is_some(),
            item.code.is_some(),
            item.uid.is_some(),
            item.sop_class.is_some(),
            item.sop_instance.is_some(),
            item.frame.is_some(),
            item.graphic.is_some(),
            item.points.is_some(),
            item.frame_of_reference.is_some(),
        ]
        .into_iter()
        .rev()
        .fold(0_u16, |word, present| (word << 1) | u16::from(present));
        self.write(&presence.to_le_bytes())?;
        self.string(&item.value_type)?;
        self.concept(&item.concept)?;
        self.optional_string(item.relationship.as_deref())?;
        self.optional_string(item.text.as_deref())?;
        if let Some(value) = item.number {
            self.number(value)?;
        }
        self.optional_string(item.unit.as_deref())?;
        self.optional_string(item.unit_meaning.as_deref())?;
        self.optional_string(item.unit_version.as_deref())?;
        if let Some(code) = &item.code {
            self.concept(code)?;
        }
        self.optional_string(item.uid.as_deref())?;
        self.optional_string(item.sop_class.as_deref())?;
        self.optional_string(item.sop_instance.as_deref())?;
        if let Some(frame) = item.frame {
            self.write(&frame.to_le_bytes())?;
        }
        self.optional_string(item.graphic.as_deref())?;
        if let Some(points) = &item.points {
            self.points(points)?;
        }
        self.optional_string(item.frame_of_reference.as_deref())?;
        for child in &item.children {
            self.item(child, depth + 1)?;
        }
        self.patch_count(start, self.bytes.len() - start - size_of::<u32>())
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> BulkResult<&'a [u8]> {
        let (value, tail) = self
            .0
            .split_at_checked(length)
            .ok_or(BulkAnnotationError::Format)?;
        self.0 = tail;
        Ok(value)
    }

    fn array<const N: usize>(&mut self) -> BulkResult<[u8; N]> {
        self.take(N)?
            .try_into()
            .map_err(|_| BulkAnnotationError::Format)
    }

    fn count(&mut self) -> BulkResult<usize> {
        usize::try_from(u32::from_le_bytes(self.array()?)).map_err(|_| BulkAnnotationError::Limit)
    }

    fn string(&mut self) -> BulkResult<String> {
        let length = self.count()?;
        if length > MAX_STRING_BYTES {
            return Err(BulkAnnotationError::Limit);
        }
        let text = str::from_utf8(self.take(length)?).map_err(|_| BulkAnnotationError::Format)?;
        let mut value = String::new();
        value
            .try_reserve_exact(length)
            .map_err(|_| BulkAnnotationError::Allocation)?;
        value.push_str(text);
        Ok(value)
    }

    fn optional<T>(
        &mut self,
        presence: u16,
        bit: u32,
        read: impl FnOnce(&mut Self) -> BulkResult<T>,
    ) -> BulkResult<Option<T>> {
        (presence & (1 << bit) != 0).then(|| read(self)).transpose()
    }

    fn concept(&mut self) -> BulkResult<Concept> {
        Ok(Concept {
            scheme: self.string()?,
            value: self.string()?,
            meaning: self.string()?,
        })
    }

    fn number(&mut self) -> BulkResult<f64> {
        let value = f64::from_le_bytes(self.array()?);
        if !value.is_finite() {
            return Err(BulkAnnotationError::Item);
        }
        Ok(value)
    }

    fn frame(&mut self) -> BulkResult<i64> {
        Ok(i64::from_le_bytes(self.array()?))
    }

    fn points(&mut self) -> BulkResult<Vec<Vec<f64>>> {
        let count = self.count()?;
        let point_min_bytes = size_of::<u32>() + 2 * size_of::<f64>();
        if count > self.0.len() / point_min_bytes {
            return Err(BulkAnnotationError::Format);
        }
        let mut points = Vec::new();
        for _ in 0..count {
            let width = self.count()?;
            if !(2..=3).contains(&width) {
                return Err(BulkAnnotationError::Item);
            }
            if width > self.0.len() / size_of::<f64>() {
                return Err(BulkAnnotationError::Format);
            }
            let mut point = Vec::new();
            point
                .try_reserve_exact(width)
                .map_err(|_| BulkAnnotationError::Allocation)?;
            for _ in 0..width {
                point.push(self.number()?);
            }
            points
                .try_reserve(1)
                .map_err(|_| BulkAnnotationError::Allocation)?;
            points.push(point);
        }
        Ok(points)
    }

    fn items(
        &mut self,
        count: usize,
        depth: u8,
        remaining: &mut usize,
    ) -> BulkResult<Vec<ContentItem>> {
        if count > *remaining || count > self.0.len() / NODE_MIN_BYTES {
            return Err(BulkAnnotationError::Format);
        }
        let mut items = Vec::new();
        for _ in 0..count {
            let item = self.item(depth, remaining)?;
            items
                .try_reserve(1)
                .map_err(|_| BulkAnnotationError::Allocation)?;
            items.push(item);
        }
        Ok(items)
    }

    fn item(&mut self, depth: u8, remaining: &mut usize) -> BulkResult<ContentItem> {
        if depth > MAX_DEPTH {
            return Err(BulkAnnotationError::Limit);
        }
        *remaining = remaining
            .checked_sub(1)
            .ok_or(BulkAnnotationError::Format)?;
        let length = self.count()?;
        let mut record = Reader(self.take(length)?);
        let child_count = record.count()?;
        let presence = u16::from_le_bytes(record.array()?);
        let available_child_bytes = record
            .0
            .len()
            .checked_sub(REQUIRED_STRING_BYTES)
            .ok_or(BulkAnnotationError::Format)?;
        if presence & !KNOWN_FIELDS != 0
            || child_count > *remaining
            || child_count > available_child_bytes / NODE_MIN_BYTES
        {
            return Err(BulkAnnotationError::Format);
        }

        let mut item = ContentItem {
            value_type: record.string()?,
            concept: record.concept()?,
            relationship: record.optional(presence, 0, Self::string)?,
            text: record.optional(presence, 1, Self::string)?,
            number: record.optional(presence, 2, Self::number)?,
            unit: record.optional(presence, 3, Self::string)?,
            unit_meaning: record.optional(presence, 4, Self::string)?,
            unit_version: record.optional(presence, 5, Self::string)?,
            code: record.optional(presence, 6, Self::concept)?,
            uid: record.optional(presence, 7, Self::string)?,
            sop_class: record.optional(presence, 8, Self::string)?,
            sop_instance: record.optional(presence, 9, Self::string)?,
            frame: record.optional(presence, 10, Self::frame)?,
            graphic: record.optional(presence, 11, Self::string)?,
            points: record.optional(presence, 12, Self::points)?,
            frame_of_reference: record.optional(presence, 13, Self::string)?,
            children: Vec::new(),
        };
        if !valid_item_fields(&item, depth == 1, f64::is_finite) {
            return Err(BulkAnnotationError::Item);
        }
        item.children = record.items(child_count, depth + 1, remaining)?;
        if !record.0.is_empty() {
            return Err(BulkAnnotationError::Format);
        }
        Ok(item)
    }
}
