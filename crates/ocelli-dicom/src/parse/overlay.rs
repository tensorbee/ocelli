//! Shared data set traversal and the borrowed Part 10 index for typed readers.

use std::{
    io::{Cursor, Read},
    mem::size_of,
};

use dicom_core::{Tag, VR, header::DataElementHeader};
use dicom_encoding::decode::{
    Decode, explicit_be::ExplicitVRBigEndianDecoder, explicit_le::ExplicitVRLittleEndianDecoder,
    implicit_le::ImplicitVRLittleEndianDecoder,
};

use super::{
    DataSetContainer, DispatchPath, MAX_SEQUENCE_DEPTH, PART10_PREFIX_END, PIXEL_DATA, ParseError,
    PixelItemKind, TransferSyntaxInfo, admit_data_element, check_part10_prefix, data_item,
    data_sequence, encapsulated_item_kind, map_data_set_error, note_tag, resolve_transfer_syntax,
    validate_container_end, validate_deflated_stream_end, validate_encapsulated_pixel_data_header,
};

const META_GROUP_LENGTH: Tag = Tag(0x0002, 0x0000);
const META_VERSION: Tag = Tag(0x0002, 0x0001);
const META_CLASS: Tag = Tag(0x0002, 0x0002);
const META_INSTANCE: Tag = Tag(0x0002, 0x0003);
const META_SYNTAX: Tag = Tag(0x0002, 0x0010);
const ITEM: Tag = Tag(0xfffe, 0xe000);
const END_ITEM: Tag = Tag(0xfffe, 0xe00d);
const END_SEQUENCE: Tag = Tag(0xfffe, 0xe0dd);

// Cargo.lock selects flate2 1.1.10 with miniz_oxide 0.9.1 on native and
// wasm32. The inflater holds one boxed state: a 32 KiB dictionary, three
// Huffman tables and less than 2 KiB of remaining state. This allowance
// also covers the 4 KiB counting buffer. Recheck it on a backend change.
const SOURCE_INFLATE_WORKSPACE: usize = 64 * 1024;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum IndexError {
    Part10(ParseError),
    Budget,
    Allocation,
}

impl From<ParseError> for IndexError {
    fn from(error: ParseError) -> Self {
        Self::Part10(error)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Envelope<'bytes> {
    data_set: &'bytes [u8],
    sop_class_uid: &'bytes str,
    sop_instance_uid: &'bytes str,
    syntax: TransferSyntaxInfo,
}

impl<'bytes> Envelope<'bytes> {
    pub(crate) fn read(bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        check_part10_prefix(bytes)?;
        let decoder = ExplicitVRLittleEndianDecoder::default();
        let data = bytes
            .get(PART10_PREFIX_END..)
            .ok_or(ParseError::TruncatedPart10)?;
        let mut source = Cursor::new(data);
        let (header, _) = decoder
            .decode_header(&mut source)
            .map_err(|_| ParseError::InvalidFileMeta)?;
        if header.tag != META_GROUP_LENGTH || header.len.get() != Some(4) {
            return Err(ParseError::InvalidFileMeta);
        }
        let len = borrow_value(&mut source, 4).map_err(|_| ParseError::InvalidFileMeta)?;
        let group_length =
            u32::from_le_bytes(len.try_into().map_err(|_| ParseError::InvalidFileMeta)?);
        let end = source.position() + u64::from(group_length);
        let mut sop_class_uid = "";
        let mut sop_instance_uid = "";
        let mut syntax = None;
        while source.position() < end {
            let (header, _) = decoder
                .decode_header(&mut source)
                .map_err(|_| ParseError::InvalidFileMeta)?;
            let length = header.len.get().ok_or(ParseError::InvalidFileMeta)?;
            let value =
                borrow_value(&mut source, length).map_err(|_| ParseError::InvalidFileMeta)?;
            match header.tag {
                META_VERSION if length != 2 => return Err(ParseError::InvalidFileMeta),
                META_CLASS => sop_class_uid = meta_uid(value).unwrap_or(""),
                META_INSTANCE => sop_instance_uid = meta_uid(value).unwrap_or(""),
                META_SYNTAX => syntax = Some(value),
                _ => {}
            }
        }
        let uid = meta_uid(syntax.ok_or(ParseError::MissingTransferSyntax)?)
            .ok_or(ParseError::UnknownTransferSyntax)?;
        let (_, syntax) = resolve_transfer_syntax(uid)?;
        let data_set = source
            .get_ref()
            .get(usize::try_from(source.position()).map_err(|_| ParseError::InvalidFileMeta)?..)
            .ok_or(ParseError::InvalidFileMeta)?;
        Ok(Self {
            data_set,
            sop_class_uid,
            sop_instance_uid,
            syntax,
        })
    }

    #[cfg(test)]
    pub(crate) fn borrowed_dataset_address(self) -> *const u8 {
        self.data_set.as_ptr()
    }

    pub(crate) const fn sop_class_uid(self) -> &'bytes str {
        self.sop_class_uid
    }

    pub(crate) const fn sop_instance_uid(self) -> &'bytes str {
        self.sop_instance_uid
    }

    pub(crate) const fn transfer_syntax(self) -> TransferSyntaxInfo {
        self.syntax
    }

    pub(crate) fn index(self, workspace_remaining: usize) -> Result<Part10<'bytes>, IndexError> {
        let syntax = self.syntax.dispatch_path();
        if !matches!(
            syntax,
            DispatchPath::ImplicitVrLittleEndian
                | DispatchPath::ExplicitVrLittleEndian
                | DispatchPath::ExplicitVrBigEndian
        ) {
            return Err(ParseError::UnsupportedDataSetTransferSyntax.into());
        }
        self.build_index(workspace_remaining, None)
    }

    pub(crate) fn index_source(
        self,
        workspace_remaining: usize,
    ) -> Result<Part10<'bytes>, IndexError> {
        match self.syntax.dispatch_path() {
            DispatchPath::Encapsulated => self.build_index(workspace_remaining, None),
            DispatchPath::DeflatedExplicitVrLittleEndian => {
                let decoded = inflate_source(self.data_set, workspace_remaining)?;
                self.build_index(workspace_remaining, Some(decoded))
            }
            _ => self.index(workspace_remaining),
        }
    }

    fn build_index(
        self,
        workspace_remaining: usize,
        decoded: Option<Vec<u8>>,
    ) -> Result<Part10<'bytes>, IndexError> {
        let syntax = self.syntax.dispatch_path();
        let data_set = decoded.as_deref().unwrap_or(self.data_set);
        let decoded_capacity = decoded.as_ref().map_or(0, Vec::capacity);
        let available = workspace_remaining
            .checked_sub(decoded_capacity)
            .and_then(|left| left.checked_sub(size_of::<Traversal>()))
            .ok_or(IndexError::Budget)?;
        let shape = walk(data_set, syntax, IndexMode::Count)?;
        if entry_bytes(shape.entries)? > available {
            return Err(IndexError::Budget);
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(shape.entries)
            .map_err(|_| IndexError::Allocation)?;
        let retained_bytes = entry_bytes(entries.capacity())?;
        if retained_bytes > available {
            return Err(IndexError::Budget);
        }
        if walk(data_set, syntax, IndexMode::Fill(&mut entries))? != shape {
            return Err(ParseError::InvalidDataSet.into());
        }
        Ok(Part10 {
            envelope: self,
            decoded,
            entries,
            retained_bytes: retained_bytes
                .checked_add(decoded_capacity)
                .ok_or(IndexError::Budget)?,
            tags_out_of_order: shape.tags_out_of_order,
        })
    }
}

fn inflate_source(encoded: &[u8], workspace: usize) -> Result<Vec<u8>, IndexError> {
    use flate2::bufread::DeflateDecoder;

    let available = workspace
        .checked_sub(SOURCE_INFLATE_WORKSPACE)
        .ok_or(IndexError::Budget)?;
    let mut decoder = DeflateDecoder::new(encoded);
    // Determine the exact output size before allocating its one durable
    // buffer. The borrowed compressed slice needs no input copy.
    let mut scratch = [0_u8; 4096];
    loop {
        if decoder.read(&mut scratch).map_err(deflate_read_error)? == 0 {
            break;
        }
        if decoder.total_out() > available as u64 {
            return Err(IndexError::Budget);
        }
    }
    validate_deflated_stream_end(encoded, decoder.total_in())?;
    let length = usize::try_from(decoder.total_out()).map_err(|_| IndexError::Budget)?;
    let mut decoded = Vec::new();
    decoded
        .try_reserve_exact(length)
        .map_err(|_| IndexError::Allocation)?;
    if decoded.capacity() > available {
        return Err(IndexError::Budget);
    }
    decoded.resize(length, 0);
    decoder.reset(encoded);
    decoder
        .read_exact(&mut decoded)
        .map_err(deflate_read_error)?;
    if decoder.read(&mut scratch).map_err(deflate_read_error)? != 0 {
        return Err(ParseError::InvalidDataSet.into());
    }
    validate_deflated_stream_end(encoded, decoder.total_in())?;
    Ok(decoded)
}

fn deflate_read_error(error: std::io::Error) -> ParseError {
    if error.kind() == std::io::ErrorKind::UnexpectedEof {
        ParseError::TruncatedDataSet
    } else {
        ParseError::InvalidDataSet
    }
}

fn meta_uid(bytes: &[u8]) -> Option<&str> {
    // Recognized transfer syntaxes and valid overlay identities only
    // need the DICOM UID alphabet. No text allocation is needed.
    std::str::from_utf8(bytes)
        .ok()
        .map(|value| value.trim_end_matches(|ch: char| ch == '\0' || ch.is_whitespace()))
}

fn borrow_value<'bytes>(
    source: &mut Cursor<&'bytes [u8]>,
    length: u32,
) -> Result<&'bytes [u8], ParseError> {
    let start = usize::try_from(source.position()).map_err(|_| ParseError::InvalidDataSet)?;
    let end = start
        .checked_add(usize::try_from(length).map_err(|_| ParseError::InvalidDataSet)?)
        .ok_or(ParseError::InvalidDataSet)?;
    let value = source
        .get_ref()
        .get(start..end)
        .ok_or(ParseError::TruncatedDataSet)?;
    source.set_position(u64::try_from(end).map_err(|_| ParseError::InvalidDataSet)?);
    Ok(value)
}

pub(crate) struct Part10<'bytes> {
    envelope: Envelope<'bytes>,
    decoded: Option<Vec<u8>>,
    entries: Vec<Entry>,
    retained_bytes: usize,
    tags_out_of_order: bool,
}

impl Part10<'_> {
    pub(crate) const fn envelope(&self) -> Envelope<'_> {
        self.envelope
    }

    pub(crate) const fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    pub(crate) const fn tags_out_of_order(&self) -> bool {
        self.tags_out_of_order
    }

    pub(crate) fn data_set(&self) -> DataSet<'_> {
        DataSet {
            bytes: self.decoded.as_deref().unwrap_or(self.envelope.data_set),
            entries: &self.entries,
            first: 0,
            end: self.entries.len(),
        }
    }

    pub(crate) fn primitive_values(&self, tag: Tag) -> Values<'_> {
        Values {
            data: self.data_set(),
            tag,
            next: 0,
        }
    }

    pub(crate) const fn byte_order(&self) -> ByteOrder {
        match self.envelope.syntax.dispatch_path() {
            DispatchPath::ExplicitVrBigEndian => ByteOrder::Big,
            _ => ByteOrder::Little,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ByteOrder {
    Little,
    Big,
}

impl ByteOrder {
    pub(crate) fn u16(self, bytes: &[u8]) -> Option<u16> {
        let lane = bytes.try_into().ok()?;
        Some(match self {
            Self::Little => u16::from_le_bytes(lane),
            Self::Big => u16::from_be_bytes(lane),
        })
    }

    pub(crate) fn u32(self, bytes: &[u8]) -> Option<u32> {
        let lane = bytes.try_into().ok()?;
        Some(match self {
            Self::Little => u32::from_le_bytes(lane),
            Self::Big => u32::from_be_bytes(lane),
        })
    }
}

// For a primitive, offset_or_items is the beginning of its value.
// For a sequence, it is the number of its direct items. Subtrees stop at
// the next index so lookup needs no separate map or child array.
#[derive(Clone, Copy)]
struct Entry {
    tag: Tag,
    vr: VR,
    offset_or_items: u32,
    length: u32,
    next: u32,
}

fn entry_bytes(count: usize) -> Result<usize, IndexError> {
    count
        .checked_mul(size_of::<Entry>())
        .ok_or(IndexError::Budget)
}

#[derive(Clone, Copy)]
pub(crate) struct DataSet<'a> {
    bytes: &'a [u8],
    entries: &'a [Entry],
    first: usize,
    end: usize,
}

impl<'a> DataSet<'a> {
    pub(crate) fn get(self, tag: Tag) -> Option<Element<'a>> {
        self.select(tag, false)
    }

    pub(crate) fn get_unique(self, tag: Tag) -> Option<Element<'a>> {
        self.select(tag, true)
    }

    fn select(self, tag: Tag, unique: bool) -> Option<Element<'a>> {
        let mut index = self.first;
        let mut selected = None;
        while index < self.end {
            let entry = self.entries.get(index)?;
            if entry.tag == tag {
                if unique && selected.is_some() {
                    return None;
                }
                selected = Some(Element {
                    data: self,
                    index,
                    entry,
                });
            }
            index = entry.next as usize;
        }
        selected
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Element<'a> {
    data: DataSet<'a>,
    index: usize,
    entry: &'a Entry,
}

impl<'a> Element<'a> {
    pub(crate) const fn encounter_index(self) -> usize {
        self.index
    }

    pub(crate) fn vr(self) -> VR {
        self.entry.vr
    }

    pub(crate) fn declared_length(self) -> Option<u32> {
        let length = self.entry.length;
        (length != u32::MAX).then_some(length)
    }

    pub(crate) fn value(self) -> Option<&'a [u8]> {
        let entry = self.entry;
        if entry.vr == VR::SQ {
            return None;
        }
        let at = entry.offset_or_items as usize;
        self.data
            .bytes
            .get(at..at.checked_add(self.declared_length()? as usize)?)
    }

    pub(crate) fn items(self) -> Option<Items<'a>> {
        let entry = self.entry;
        (entry.vr == VR::SQ).then(|| Items {
            data: self.data,
            current: self.index + 1,
            remaining: entry.offset_or_items as usize,
        })
    }
}

#[derive(Clone)]
pub(crate) struct Items<'a> {
    data: DataSet<'a>,
    current: usize,
    remaining: usize,
}

impl<'a> Iterator for Items<'a> {
    type Item = DataSet<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let first = self.current + 1;
        let end = self.data.entries.get(self.current)?.next as usize;
        self.current = end;
        self.remaining -= 1;
        Some(DataSet {
            first,
            end,
            ..self.data
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for Items<'_> {}

pub(crate) struct Values<'a> {
    data: DataSet<'a>,
    tag: Tag,
    next: usize,
}

impl<'a> Iterator for Values<'a> {
    type Item = Element<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(entry) = self.data.entries.get(self.next) {
            let index = self.next;
            self.next += 1;
            if entry.tag == self.tag && entry.vr != VR::SQ {
                return Some(Element {
                    data: self.data,
                    index,
                    entry,
                });
            }
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    entries: usize,
    tags_out_of_order: bool,
}

enum IndexMode<'a> {
    Validate,
    Count,
    Fill(&'a mut Vec<Entry>),
}

struct Traversal {
    containers: [DataSetContainer; MAX_SEQUENCE_DEPTH * 2],
    entry_index: [u32; MAX_SEQUENCE_DEPTH * 2],
    depth: usize,
    sequences: usize,
    last_tag: Option<Tag>,
    tags_out_of_order: bool,
    entries: u32,
}

impl Traversal {
    fn new() -> Self {
        Self {
            containers: [DataSetContainer::Sequence { end: None }; MAX_SEQUENCE_DEPTH * 2],
            entry_index: [0; MAX_SEQUENCE_DEPTH * 2],
            depth: 0,
            sequences: 0,
            last_tag: None,
            tags_out_of_order: false,
            entries: 0,
        }
    }

    fn active(&self) -> Result<&[DataSetContainer], ParseError> {
        self.containers
            .get(..self.depth)
            .ok_or(ParseError::InvalidDataSet)
    }

    fn record(&mut self, index: &mut IndexMode, mut entry: Entry) -> Result<(), IndexError> {
        if matches!(index, IndexMode::Validate) {
            return Ok(());
        }
        self.entries = self.entries.checked_add(1).ok_or(IndexError::Budget)?;
        if let IndexMode::Fill(entries) = index {
            if entries.len() == entries.capacity() {
                return Err(IndexError::Budget);
            }
            entry.next = self.entries;
            entries.push(entry);
        }
        Ok(())
    }

    fn open(
        &mut self,
        container: DataSetContainer,
        index: &mut IndexMode,
        entry: Entry,
    ) -> Result<(), IndexError> {
        let Some(slot) = self.containers.get_mut(self.depth) else {
            return Err(ParseError::SequenceTooDeep.into());
        };
        if matches!(container, DataSetContainer::Sequence { .. }) {
            self.sequences += 1;
        } else if let IndexMode::Fill(entries) = index {
            let parent = self
                .depth
                .checked_sub(1)
                .ok_or(ParseError::InvalidDataSet)?;
            let sequence = *self
                .entry_index
                .get(parent)
                .ok_or(ParseError::InvalidDataSet)?;
            let entry = entries
                .get_mut(sequence as usize)
                .ok_or(ParseError::InvalidDataSet)?;
            entry.offset_or_items = entry
                .offset_or_items
                .checked_add(1)
                .ok_or(IndexError::Budget)?;
        }
        *slot = container;
        if matches!(index, IndexMode::Fill(_)) {
            *self
                .entry_index
                .get_mut(self.depth)
                .ok_or(ParseError::InvalidDataSet)? = self.entries;
        }
        self.depth += 1;
        self.record(index, entry)
    }

    fn close(&mut self, index: &mut IndexMode) -> Result<(), ParseError> {
        self.depth = self
            .depth
            .checked_sub(1)
            .ok_or(ParseError::InvalidDataSet)?;
        if matches!(
            self.containers.get(self.depth),
            Some(DataSetContainer::Sequence { .. })
        ) {
            self.sequences -= 1;
        }
        if let IndexMode::Fill(entries) = index {
            let closed = *self
                .entry_index
                .get(self.depth)
                .ok_or(ParseError::InvalidDataSet)?;
            entries
                .get_mut(closed as usize)
                .ok_or(ParseError::InvalidDataSet)?
                .next = self.entries;
        }
        Ok(())
    }

    fn note_tag(&mut self, tag: Tag) -> Result<(), ParseError> {
        let containers = self
            .containers
            .get_mut(..self.depth)
            .ok_or(ParseError::InvalidDataSet)?;
        self.tags_out_of_order |= note_tag(containers, &mut self.last_tag, tag);
        Ok(())
    }
}

fn decode_header(
    source: &mut Cursor<&[u8]>,
    syntax: DispatchPath,
) -> Result<DataElementHeader, ParseError> {
    let decoded = match syntax {
        DispatchPath::ImplicitVrLittleEndian => {
            ImplicitVRLittleEndianDecoder::default().decode_header(source)
        }
        DispatchPath::ExplicitVrLittleEndian
        | DispatchPath::DeflatedExplicitVrLittleEndian
        | DispatchPath::Encapsulated => {
            ExplicitVRLittleEndianDecoder::default().decode_header(source)
        }
        DispatchPath::ExplicitVrBigEndian => {
            ExplicitVRBigEndianDecoder::default().decode_header(source)
        }
    };
    decoded
        .map(|(header, _)| header)
        .map_err(|error| map_data_set_error(&error))
}

// The posted source readers use geometry only. Keep one Pixel Data entry
// so tag presence and order survive without retaining an entry per fragment.
fn skip_encapsulated(source: &mut Cursor<&[u8]>) -> Result<(), ParseError> {
    let mut has_basic_offset_table = false;
    let mut has_fragment = false;
    loop {
        let before = source.position();
        let header = decode_header(source, DispatchPath::Encapsulated)?;
        let start = source.position();
        match header.tag {
            ITEM => {
                let kind = encapsulated_item_kind(has_basic_offset_table, header.len.0)?;
                borrow_value(source, header.len.0)?;
                match kind {
                    PixelItemKind::BasicOffsetTable => has_basic_offset_table = true,
                    PixelItemKind::Fragment => has_fragment = true,
                }
            }
            END_SEQUENCE if has_fragment => {
                return validate_container_end(source.get_ref(), None, before, start);
            }
            _ => return Err(ParseError::InvalidDataSet),
        }
    }
}

/// Validate the conventional parser's adapted data set before its completion
/// marker is appended. The marker uses a group 0002 element, which the walk
/// already excludes from a top-level data set. The reported order evidence
/// includes the root and each sequence item.
pub(super) fn validate_data_set(bytes: &[u8], syntax: DispatchPath) -> Result<bool, ParseError> {
    match walk(bytes, syntax, IndexMode::Validate) {
        Ok(shape) => Ok(shape.tags_out_of_order),
        Err(IndexError::Part10(error)) => Err(error),
        // No descriptor allocation or index limit belongs to this route.
        Err(IndexError::Budget | IndexError::Allocation) => Err(ParseError::InvalidDataSet),
    }
}

#[inline(never)]
fn walk(bytes: &[u8], syntax: DispatchPath, mut index: IndexMode) -> Result<Shape, IndexError> {
    let mut source = Cursor::new(bytes);
    let mut traversal = Traversal::new();
    loop {
        let before = source.position();
        let head = traversal.active()?.last().copied();
        let explicit_end = match head {
            Some(DataSetContainer::Sequence { end } | DataSetContainer::Item { end, .. }) => end,
            _ => None,
        };
        if explicit_end == Some(before) {
            validate_container_end(bytes, explicit_end, before, before)?;
            traversal.close(&mut index)?;
            continue;
        }
        if explicit_end.is_some_and(|end| before > end) {
            return Err(ParseError::InvalidDataSet.into());
        }
        if before == bytes.len() as u64 {
            return if head.is_none() {
                Ok(Shape {
                    entries: traversal.entries as usize,
                    tags_out_of_order: traversal.tags_out_of_order,
                })
            } else {
                Err(ParseError::TruncatedDataSet.into())
            };
        }
        let header = decode_header(&mut source, syntax)?;
        let start = source.position();
        if let Some(length) = header.len.get()
            && !length.is_multiple_of(2)
        {
            return Err(ParseError::InvalidDataSet.into());
        }
        let mut entry = Entry {
            tag: header.tag,
            vr: header.vr,
            offset_or_items: 0,
            length: header.len.0,
            next: 0,
        };
        match (header.tag, head) {
            (END_ITEM, Some(DataSetContainer::Item { end, .. }))
            | (END_SEQUENCE, Some(DataSetContainer::Sequence { end })) => {
                validate_container_end(bytes, end, before, start)?;
                traversal.close(&mut index)?;
            }
            (ITEM, Some(DataSetContainer::Sequence { .. })) => {
                let item = data_item(start, header.len.0)?;
                traversal.open(item, &mut index, entry)?;
            }
            (PIXEL_DATA, _)
                if syntax == DispatchPath::Encapsulated && header.len.is_undefined() =>
            {
                if matches!(head, Some(DataSetContainer::Sequence { .. })) {
                    return Err(ParseError::InvalidDataSet.into());
                }
                validate_encapsulated_pixel_data_header(bytes, before, start)?;
                skip_encapsulated(&mut source)?;
                traversal.note_tag(header.tag)?;
                traversal.record(&mut index, entry)?;
            }
            _ if header.vr == VR::SQ || header.len.is_undefined() => {
                let sequence = data_sequence(
                    traversal.active()?,
                    traversal.sequences,
                    header.tag,
                    start,
                    header.len.0,
                )?;
                traversal.note_tag(header.tag)?;
                entry.vr = VR::SQ;
                traversal.open(sequence, &mut index, entry)?;
            }
            _ => {
                admit_data_element(
                    traversal.active()?,
                    header.tag,
                    header.vr,
                    syntax == DispatchPath::Encapsulated,
                )?;
                traversal.note_tag(header.tag)?;
                if !matches!(index, IndexMode::Validate) {
                    entry.offset_or_items = u32::try_from(start).map_err(|_| IndexError::Budget)?;
                }
                borrow_value(&mut source, header.len.0)?;
                traversal.record(&mut index, entry)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dicom_core::{
        DataElement, DicomValue, Length, PrimitiveValue, value::PixelFragmentSequence,
    };
    use dicom_object::{FileMetaTableBuilder, InMemDicomObject};

    use super::{Envelope, IndexError, PIXEL_DATA, SOURCE_INFLATE_WORKSPACE, Traversal, size_of};
    use crate::{Tag, VR, parse_part10};

    const CLASS: &str = "1.2.840.10008.5.1.4.1.1.66.5";
    const INSTANCE: &str = "2.25.2516601";
    const SURFACE_SEQUENCE: Tag = Tag(0x0066, 2);
    const SURFACE_NUMBER: Tag = Tag(0x0066, 3);
    const GRAYSCALE: Tag = Tag(0x0062, 0x000c);
    const SERIES_DESCRIPTION: Tag = Tag(0x0008, 0x103e);

    fn surface_number(number: u32, grayscale: u16) -> InMemDicomObject {
        let mut item = InMemDicomObject::new_empty();
        item.put(DataElement::new(
            SURFACE_NUMBER,
            VR::UL,
            PrimitiveValue::from(number),
        ));
        item.put(DataElement::new(
            GRAYSCALE,
            VR::US,
            PrimitiveValue::from(grayscale),
        ));
        item
    }

    #[test]
    fn native_overlay_index_matches_owned_syntax_order_and_value_lanes()
    -> Result<(), Box<dyn std::error::Error>> {
        for syntax in [
            "1.2.840.10008.1.2",
            "1.2.840.10008.1.2.1",
            "1.2.840.10008.1.2.2",
        ] {
            let mut object = InMemDicomObject::new_empty();
            for (tag, uid) in [(Tag(8, 0x16), CLASS), (Tag(8, 0x18), INSTANCE)] {
                object.put(DataElement::new(tag, VR::UI, PrimitiveValue::from(uid)));
            }
            object.put(DataElement::new(
                SERIES_DESCRIPTION,
                VR::LO,
                PrimitiveValue::Empty,
            ));
            object.put(DataElement::new(
                SURFACE_SEQUENCE,
                VR::SQ,
                DicomValue::new_sequence(
                    vec![surface_number(1, 32_896), surface_number(2, 40_000)],
                    Length::UNDEFINED,
                ),
            ));
            let object = object.with_meta(
                FileMetaTableBuilder::new()
                    .transfer_syntax(syntax)
                    .media_storage_sop_class_uid(CLASS)
                    .media_storage_sop_instance_uid(INSTANCE),
            )?;
            let mut bytes = Vec::new();
            object.write_all(&mut bytes)?;
            let conventional = parse_part10(&bytes)?;
            let envelope = Envelope::read(&bytes)?;
            assert_eq!(
                envelope.sop_class_uid(),
                conventional.object().meta().media_storage_sop_class_uid()
            );
            assert_eq!(
                envelope.sop_instance_uid(),
                conventional
                    .object()
                    .meta()
                    .media_storage_sop_instance_uid()
            );
            assert_eq!(envelope.transfer_syntax(), conventional.transfer_syntax());
            let carrier = envelope
                .index(64 * 1024)
                .map_err(|error| format!("{error:?}"))?;
            assert_eq!(
                carrier.tags_out_of_order(),
                conventional.tags_out_of_order()
            );
            let peak = carrier.retained_bytes() + size_of::<Traversal>();
            drop(carrier);
            assert!(matches!(envelope.index(peak - 1), Err(IndexError::Budget)));
            let carrier = envelope.index(peak).map_err(|error| format!("{error:?}"))?;
            let sequence = carrier
                .data_set()
                .get(SURFACE_SEQUENCE)
                .ok_or("surface sequence")?;
            assert_eq!(sequence.vr(), VR::SQ);
            assert_eq!(sequence.declared_length(), None);
            assert!(sequence.value().is_none());
            assert!(carrier.data_set().get(SURFACE_NUMBER).is_none());
            let empty = carrier
                .data_set()
                .get(SERIES_DESCRIPTION)
                .ok_or("present empty series description")?;
            assert_eq!(empty.declared_length(), Some(0));
            assert_eq!(empty.value(), Some([].as_slice()));

            let mut items = sequence.items().ok_or("surface items")?;
            assert_eq!(items.len(), 2);
            for (number, gray) in [(1, 32_896), (2, 40_000)] {
                let item = items.next().ok_or("surface item")?;
                let count = item.get(SURFACE_NUMBER).ok_or("surface number")?;
                let grayscale = item.get(GRAYSCALE).ok_or("recommended grayscale")?;
                assert_eq!(count.vr(), VR::UL);
                assert_eq!(count.declared_length(), Some(4));
                assert_eq!(
                    carrier.byte_order().u32(count.value().ok_or("UL")?),
                    Some(number)
                );
                assert_eq!(grayscale.vr(), VR::US);
                assert_eq!(
                    carrier.byte_order().u16(grayscale.value().ok_or("US")?),
                    Some(gray)
                );
            }
            assert!(items.next().is_none());
        }
        Ok(())
    }
    #[test]
    fn posted_rle_indexes_metadata_with_empty_and_populated_basic_offset_tables()
    -> Result<(), Box<dyn std::error::Error>> {
        const RLE: &str = "1.2.840.10008.1.2.5";
        const BYTE_MULTIFRAME_SC: &str = "1.2.840.10008.5.1.4.1.1.7.2";
        const ROWS: Tag = Tag(0x0028, 0x0010);
        const COLUMNS: Tag = Tag(0x0028, 0x0011);
        const TRAILING_PADDING: Tag = Tag(0xfffc, 0xfffc);
        let mut retained = None;
        for offsets in [vec![], vec![0, 74]] {
            let mut object = InMemDicomObject::new_empty();
            for (tag, uid) in [(Tag(8, 0x16), BYTE_MULTIFRAME_SC), (Tag(8, 0x18), INSTANCE)] {
                object.put(DataElement::new(tag, VR::UI, PrimitiveValue::from(uid)));
            }
            for (tag, value) in [
                (Tag(0x0028, 0x0002), 1_u16),
                (ROWS, 1),
                (COLUMNS, 4),
                (Tag(0x0028, 0x0100), 8),
                (Tag(0x0028, 0x0101), 8),
                (Tag(0x0028, 0x0102), 7),
                (Tag(0x0028, 0x0103), 0),
            ] {
                object.put(DataElement::new(tag, VR::US, PrimitiveValue::from(value)));
            }
            object.put(DataElement::new(
                Tag(0x0028, 0x0004),
                VR::CS,
                PrimitiveValue::from("MONOCHROME2"),
            ));
            object.put(DataElement::new(
                Tag(0x0028, 0x0008),
                VR::IS,
                PrimitiveValue::from("2"),
            ));
            // Each frame is one segment and one fragment. Its PackBits
            // command emits four equal eight-bit grayscale samples.
            let fragments: Vec<_> = [15_u8, 90]
                .into_iter()
                .map(|sample| {
                    let mut frame = Vec::new();
                    frame.extend_from_slice(&1_u32.to_le_bytes());
                    frame.extend_from_slice(&64_u32.to_le_bytes());
                    frame.extend_from_slice(&[0; 56]);
                    frame.extend_from_slice(&[0xfd, sample]);
                    frame
                })
                .collect();
            object.put(DataElement::new(
                PIXEL_DATA,
                VR::OB,
                DicomValue::PixelSequence(PixelFragmentSequence::new(offsets.clone(), fragments)),
            ));
            object.put(DataElement::new(
                TRAILING_PADDING,
                VR::OB,
                PrimitiveValue::U8(vec![0, 0].into()),
            ));
            let file = object.with_meta(
                FileMetaTableBuilder::new()
                    .transfer_syntax(RLE)
                    .media_storage_sop_class_uid(BYTE_MULTIFRAME_SC)
                    .media_storage_sop_instance_uid(INSTANCE),
            )?;
            let mut bytes = Vec::new();
            file.write_all(&mut bytes)?;
            let ordinary = parse_part10(&bytes)?;
            let envelope = Envelope::read(&bytes)?;
            let shared = envelope
                .index_source(64 * 1024)
                .map_err(|error| format!("source index: {error:?}"))?;

            assert_eq!(
                shared.envelope().transfer_syntax(),
                ordinary.transfer_syntax()
            );
            assert_eq!(shared.tags_out_of_order(), ordinary.tags_out_of_order());
            let source = shared.data_set();
            let ordinary_rows = ordinary.object().element(ROWS)?.to_int::<u16>()?;
            let ordinary_columns = ordinary.object().element(COLUMNS)?.to_int::<u16>()?;
            assert_eq!(
                source.get(ROWS).and_then(|rows| rows.value()),
                Some(ordinary_rows.to_le_bytes().as_slice())
            );
            assert_eq!(
                source.get(COLUMNS).and_then(|columns| columns.value()),
                Some(ordinary_columns.to_le_bytes().as_slice())
            );
            let pixel = source
                .get(PIXEL_DATA)
                .ok_or("present encapsulated Pixel Data")?;
            assert_eq!(pixel.vr(), VR::OB);
            assert_eq!(pixel.declared_length(), None);
            assert!(pixel.value().is_none());
            assert!(pixel.items().is_none());
            let DicomValue::PixelSequence(pixel) = ordinary.object().element(PIXEL_DATA)?.value()
            else {
                return Err("ordinary encapsulated Pixel Data".into());
            };
            assert_eq!(pixel.offset_table(), offsets.as_slice());
            assert_eq!(pixel.fragments().len(), 2);
            assert_eq!(
                source
                    .get(TRAILING_PADDING)
                    .and_then(|padding| padding.value()),
                Some([0, 0].as_slice())
            );
            assert!(matches!(
                envelope.index(64 * 1024),
                Err(IndexError::Part10(
                    crate::ParseError::UnsupportedDataSetTransferSyntax
                ))
            ));
            if let Some(retained) = retained {
                assert_eq!(shared.retained_bytes(), retained);
            }
            retained = Some(shared.retained_bytes());
        }
        Ok(())
    }
    #[test]
    fn posted_deflated_metadata_keeps_one_charged_data_set_owner()
    -> Result<(), Box<dyn std::error::Error>> {
        const DEFLATED: &str = "1.2.840.10008.1.2.1.99";
        const ROWS: Tag = Tag(0x0028, 0x0010);
        const TRAILING_PADDING: Tag = Tag(0xfffc, 0xfffc);
        let mut object = InMemDicomObject::new_empty();
        for (tag, uid) in [(Tag(8, 0x16), CLASS), (Tag(8, 0x18), INSTANCE)] {
            object.put(DataElement::new(tag, VR::UI, PrimitiveValue::from(uid)));
        }
        object.put(DataElement::new(ROWS, VR::US, PrimitiveValue::from(9_u16)));
        object.put(DataElement::new(
            TRAILING_PADDING,
            VR::OB,
            PrimitiveValue::U8(vec![0; 16 * 1024].into()),
        ));
        let file = object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax(DEFLATED)
                .media_storage_sop_class_uid(CLASS)
                .media_storage_sop_instance_uid(INSTANCE),
        )?;
        let mut bytes = Vec::new();
        file.write_all(&mut bytes)?;
        if !bytes.len().is_multiple_of(2) {
            bytes.push(0);
        }

        let ordinary = parse_part10(&bytes)?;
        let envelope = Envelope::read(&bytes)?;
        let shared = envelope
            .index_source(128 * 1024)
            .map_err(|error| format!("deflated index: {error:?}"))?;
        assert_eq!(
            shared.envelope().transfer_syntax(),
            ordinary.transfer_syntax()
        );
        assert_eq!(shared.tags_out_of_order(), ordinary.tags_out_of_order());
        let source = shared.data_set();
        let ordinary_rows = ordinary.object().element(ROWS)?.to_int::<u16>()?;
        assert_eq!(
            source.get(ROWS).and_then(|rows| rows.value()),
            Some(ordinary_rows.to_le_bytes().as_slice())
        );
        assert_eq!(
            source
                .get(TRAILING_PADDING)
                .and_then(|padding| padding.value())
                .map(<[u8]>::len),
            Some(16 * 1024)
        );
        let decoded = shared.decoded.as_ref().ok_or("one decoded data set")?;
        assert_eq!(
            shared.retained_bytes(),
            decoded.capacity()
                + super::entry_bytes(shared.entries.capacity())
                    .map_err(|error| format!("index bytes: {error:?}"))?
        );
        let peak = (SOURCE_INFLATE_WORKSPACE + decoded.capacity())
            .max(shared.retained_bytes() + size_of::<Traversal>());
        drop(shared);
        assert!(matches!(
            envelope.index_source(peak - 1),
            Err(IndexError::Budget)
        ));
        let shared = envelope
            .index_source(peak)
            .map_err(|error| format!("deflated index at exact peak: {error:?}"))?;
        assert_eq!(
            shared.data_set().get(ROWS).and_then(|rows| rows.value()),
            Some(9_u16.to_le_bytes().as_slice())
        );
        assert!(matches!(
            envelope.index(peak),
            Err(IndexError::Part10(
                crate::ParseError::UnsupportedDataSetTransferSyntax
            ))
        ));
        Ok(())
    }
}
