//! The recursive metadata row walk of one parsed object, F-249.
//!
//! One walk over an already parsed object produces the Headers sheet's rows.
//! The local route calls it from the folder viewer's `headers_json`, and the
//! decode route calls it after F-202 lands. The walk is infallible: every
//! element yields a row, the caps become marker rows, and pixel data becomes
//! a byte-count note, never bytes.
//!
//! The rules the rows follow, each cited at its site: value multiplicity per
//! PS3.5 6.4 and 7.5, stored text per PS3.5 6.2, private creators per
//! PS3.5 7.8.1, the Specific Character Set per PS3.5 6.1, and the sequence
//! nesting per PS3.5 7.5. Item ordinals in a row's path are 0-based.

use std::fmt;
use std::fmt::Write as _;

use dicom_core::dictionary::{DataDictionary, DataDictionaryEntry};
use dicom_core::header::{DataElement, EmptyObject, Header};
use dicom_core::value::{DicomDate, DicomDateTime, DicomTime};
use dicom_core::{DicomValue, PrimitiveValue, Tag, VR};
use dicom_encoding::text::{SpecificCharacterSet, TextCodec};
use dicom_object::mem::{InMemDicomObject, InMemElement};
use dicom_object::{DefaultDicomObject, StandardDataDictionary};

use crate::parse::{MAX_SEQUENCE_DEPTH, ParsedDicom};

/// The most rows one walk emits, the row-cap marker included. This is the
/// folder viewer's presentation bound, moved here so the local and decode
/// routes share it.
pub const MAX_HEADER_ROWS: usize = 4096;

/// The most characters of stored text one row keeps before the
/// ` [truncated]` suffix. PS3.5 6.2 counts characters, not bytes.
pub const VALUE_CAP: usize = 1024;

/// A binary VR at or under this many bytes keeps its stored spelling. Over
/// it, the row becomes a byte-count note.
pub const BULK_TEXT_CAP: usize = 64;

const PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);
const FLOAT_PIXEL_DATA: Tag = Tag(0x7FE0, 0x0008);
const DOUBLE_FLOAT_PIXEL_DATA: Tag = Tag(0x7FE0, 0x0009);
const SPECIFIC_CHARACTER_SET: Tag = Tag(0x0008, 0x0005);
const PRIVATE_CREATOR: &str = "PrivateCreator";

/// One pixel tag's value as the stage-time edit found it before emptying
/// it. Its value multiplicity is derived, 0 for an originally empty value
/// and 1 for any other, so a record cannot disagree with itself. A producer
/// records `Value` with `bytes` equal to the count `pixel_note` gives for
/// the original element: the value length of a native value, and the sum of
/// the fragment payloads, without the Basic Offset Table, of an
/// encapsulated one. An encapsulated value whose fragments total zero bytes
/// is `Value { bytes: 0 }`, one value, not `Empty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedPixel {
    /// The element was present with a zero-length value.
    Empty,
    /// The element held one value, native or encapsulated, of this many bytes.
    Value {
        /// The byte count the note shows.
        bytes: usize,
    },
}

impl RecordedPixel {
    /// PS3.5 6.4: an empty value is VM 0 and any other binary value is VM 1.
    #[must_use]
    pub fn vm(self) -> u32 {
        match self {
            RecordedPixel::Empty => 0,
            RecordedPixel::Value { .. } => 1,
        }
    }

    /// The byte count the note shows.
    #[must_use]
    pub fn bytes(self) -> usize {
        match self {
            RecordedPixel::Empty => 0,
            RecordedPixel::Value { bytes } => bytes,
        }
    }
}

/// The recorded values of the three pixel tags emptied at stage time by the
/// decode route. Each applies only at its own tag and only at the top level
/// of the data set, where the stage-time edit found it. A pixel tag inside a
/// sequence item, an icon image among them, is never emptied and keeps its
/// own value. The all-None default computes every note from the object,
/// which is the local route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PixelValueLengths {
    /// Pixel Data (7FE0,0010).
    pub pixel: Option<RecordedPixel>,
    /// Float Pixel Data (7FE0,0008).
    pub float: Option<RecordedPixel>,
    /// Double Float Pixel Data (7FE0,0009).
    pub double: Option<RecordedPixel>,
}

/// What a row is. Markers and notices are detected by kind, never by value
/// equality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// One element of the file meta part or the data set.
    Element,
    /// The one marker that precedes the file meta rows.
    Section,
    /// The marker after the deepest element whose children were dropped at
    /// the depth cap.
    DepthCap,
    /// The one marker appended when the walk reached the row cap.
    RowCap,
    /// A notice: after a Specific Character Set declaration that was not
    /// applied as declared, at the declaration's own path, after an element
    /// whose stored text holds a byte the set in force cannot decode, or a
    /// character outside the repertoire of the character set in force, or,
    /// for the ten VRs PS3.5 6.2 limits to the default repertoire, a
    /// character outside that repertoire, each at the element's own path, or
    /// the one notice with an empty tag before the
    /// data set's first row when the parse found tags out of order or
    /// repeated.
    Notice,
}

impl RowKind {
    fn as_str(self) -> &'static str {
        match self {
            RowKind::Element => "element",
            RowKind::Section => "section",
            RowKind::DepthCap => "depth-cap",
            RowKind::RowCap => "row-cap",
            RowKind::Notice => "notice",
        }
    }
}

/// One row of the metadata walk. The first four fields are the folder
/// viewer's original four keys with their names, meanings and order kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataRow {
    /// The path for nested rows, the bare tag otherwise. The path shape is
    /// `(gggg,eeee)[i].(gggg,eeee)[j]. ...` with 0-based item ordinals.
    pub tag: String,
    /// The VR as its two-letter spelling.
    pub vr: String,
    /// The dictionary alias, empty when the dictionary has no entry or the
    /// element is private.
    pub keyword: String,
    /// The stored spelling, clipped at the value cap, or a byte-count note.
    pub value: String,
    /// The per-VR value multiplicity of PS3.5 6.4 and 7.5, or no count for
    /// marker and notice rows.
    pub vm: Option<u32>,
    /// The nesting depth, 0 at the top level.
    pub depth: u32,
    /// The private creator of an odd-group element, empty elsewhere.
    pub creator: String,
    /// The value was clipped at the value cap.
    pub clipped: bool,
    /// The value is a byte-count note, not stored text.
    pub bulk: bool,
    /// What the row is.
    pub kind: RowKind,
}

/// Every row of the file meta part and the data set, in walk order.
///
/// An object carries no record of the order its elements were read in, so
/// this entry point cannot emit the out-of-order notice. A caller holding
/// the parse uses [`metadata_rows_parsed`].
pub fn metadata_rows(object: &DefaultDicomObject) -> Vec<MetadataRow> {
    metadata_rows_with_pixel_lengths(object, &PixelValueLengths::default())
}

/// [`metadata_rows`] of a parse, with the out-of-order notice row when
/// [`ParsedDicom::tags_out_of_order`] is true.
pub fn metadata_rows_parsed(parsed: &ParsedDicom) -> Vec<MetadataRow> {
    let mut sink = VecSink::default();
    run(
        parsed.object(),
        &PixelValueLengths::default(),
        parsed.tags_out_of_order(),
        &mut sink,
    );
    sink.rows
}

/// [`metadata_rows`] with the stage-time pixel lengths of the decode route.
///
/// Like [`metadata_rows`], this never emits the out-of-order notice. A
/// caller holding the parse uses [`metadata_rows_parsed_with_pixel_lengths`].
pub fn metadata_rows_with_pixel_lengths(
    object: &DefaultDicomObject,
    lengths: &PixelValueLengths,
) -> Vec<MetadataRow> {
    let mut sink = VecSink::default();
    run(object, lengths, false, &mut sink);
    sink.rows
}

/// [`metadata_rows_with_pixel_lengths`] of a parse, with the out-of-order
/// notice row when [`ParsedDicom::tags_out_of_order`] is true. With the
/// all-None lengths it is [`metadata_rows_parsed`].
pub fn metadata_rows_parsed_with_pixel_lengths(
    parsed: &ParsedDicom,
    lengths: &PixelValueLengths,
) -> Vec<MetadataRow> {
    let mut sink = VecSink::default();
    run(
        parsed.object(),
        lengths,
        parsed.tags_out_of_order(),
        &mut sink,
    );
    sink.rows
}

/// The rows as the JSON array the Headers sheet reads.
///
/// The keys, in order, are `tag`, `vr`, `name`, `value`, `vm`, `depth`,
/// `creator`, `clipped`, `bulk`, `kind`. The first four keep the folder
/// viewer's original names, meanings and order. `keyword` serialises as
/// `name`, `vm` as a number or `null`, and `kind` as one of `element`,
/// `section`, `depth-cap`, `row-cap`, `notice`.
///
/// The caller must not write the JSON to a log.
pub fn metadata_rows_json(object: &DefaultDicomObject) -> String {
    metadata_rows_json_with_pixel_lengths(object, &PixelValueLengths::default())
}

/// [`metadata_rows_json`] of a parse, which is [`metadata_rows_parsed`] as
/// JSON. The folder viewer's `headers_json` calls this.
///
/// The caller must not write the JSON to a log.
pub fn metadata_rows_json_parsed(parsed: &ParsedDicom) -> String {
    json_of(
        parsed.object(),
        &PixelValueLengths::default(),
        parsed.tags_out_of_order(),
    )
}

/// [`metadata_rows_json`] with the stage-time pixel lengths of the decode
/// route. The walk streams each row into one string as it yields it, so no
/// row vector is built.
///
/// Like [`metadata_rows_json`], this never emits the out-of-order notice. A
/// caller holding the parse uses
/// [`metadata_rows_json_parsed_with_pixel_lengths`].
///
/// The caller must not write the JSON to a log.
pub fn metadata_rows_json_with_pixel_lengths(
    object: &DefaultDicomObject,
    lengths: &PixelValueLengths,
) -> String {
    json_of(object, lengths, false)
}

/// [`metadata_rows_json_with_pixel_lengths`] of a parse, which is
/// [`metadata_rows_parsed_with_pixel_lengths`] as JSON. With the all-None
/// lengths it is [`metadata_rows_json_parsed`].
///
/// The caller must not write the JSON to a log.
pub fn metadata_rows_json_parsed_with_pixel_lengths(
    parsed: &ParsedDicom,
    lengths: &PixelValueLengths,
) -> String {
    json_of(parsed.object(), lengths, parsed.tags_out_of_order())
}

/// [`metadata_rows_json_parsed`] with the flag a video source's preparation
/// recorded. A prepared source's metadata Part 10 is rewritten in tag order,
/// so a parse of it cannot raise the out-of-order notice on its own. A caller
/// whose bytes were rewritten in tag order passes the flag recorded from the
/// original stream, and the notice names the original stream's order. A
/// caller whose bytes are the original stream passes false, which is
/// [`metadata_rows_json_parsed`].
///
/// The caller must not write the JSON to a log.
pub fn metadata_rows_json_parsed_with_recorded_order(
    parsed: &ParsedDicom,
    recorded_out_of_order: bool,
) -> String {
    json_of(
        parsed.object(),
        &PixelValueLengths::default(),
        parsed.tags_out_of_order() || recorded_out_of_order,
    )
}

fn json_of(object: &DefaultDicomObject, lengths: &PixelValueLengths, out_of_order: bool) -> String {
    // The same walk runs twice: first into a byte-counting sink, then into
    // one `String` of exactly that many bytes, so the row buffer is one
    // allocation of its own length with no regrowth. The two brackets are
    // counted in the seed. The array opens before the first row and closes
    // after the last, and the first row takes no leading comma.
    let mut sizing = JsonSink {
        out: ByteCount(2),
        first: true,
    };
    run(object, lengths, out_of_order, &mut sizing);
    let mut sink = JsonSink {
        out: String::with_capacity(sizing.out.0),
        first: true,
    };
    sink.out.push('[');
    run(object, lengths, out_of_order, &mut sink);
    sink.out.push(']');
    sink.out
}

/// Where the JSON writer's characters go: the row `String`, or the byte
/// count of the pass that sizes it.
trait JsonOut {
    fn push(&mut self, ch: char);
    fn push_str(&mut self, text: &str);
}

impl JsonOut for String {
    fn push(&mut self, ch: char) {
        String::push(self, ch);
    }
    fn push_str(&mut self, text: &str) {
        String::push_str(self, text);
    }
}

/// The counting pass: UTF-8 bytes the writer would emit, saturating, so an
/// impossible overflow sizes a short buffer that then grows rather than
/// wrapping.
struct ByteCount(usize);

impl JsonOut for ByteCount {
    fn push(&mut self, ch: char) {
        self.0 = self.0.saturating_add(ch.len_utf8());
    }
    fn push_str(&mut self, text: &str) {
        self.0 = self.0.saturating_add(text.len());
    }
}

/// One walk over a sink, instantiated as the row collector and the JSON
/// writer.
trait RowSink {
    fn push_row(&mut self, row: MetadataRow);
}

#[derive(Default)]
struct VecSink {
    rows: Vec<MetadataRow>,
}

impl RowSink for VecSink {
    fn push_row(&mut self, row: MetadataRow) {
        self.rows.push(row);
    }
}

struct JsonSink<O: JsonOut> {
    out: O,
    first: bool,
}

impl<O: JsonOut> RowSink for JsonSink<O> {
    fn push_row(&mut self, row: MetadataRow) {
        if self.first {
            self.first = false;
        } else {
            self.out.push(',');
        }
        self.out.push_str("{\"tag\":");
        json_string(&mut self.out, &row.tag);
        self.out.push_str(",\"vr\":");
        json_string(&mut self.out, &row.vr);
        self.out.push_str(",\"name\":");
        json_string(&mut self.out, &row.keyword);
        self.out.push_str(",\"value\":");
        json_string(&mut self.out, &row.value);
        self.out.push_str(",\"vm\":");
        match row.vm {
            Some(vm) => self.out.push_str(&vm.to_string()),
            None => self.out.push_str("null"),
        }
        self.out.push_str(",\"depth\":");
        self.out.push_str(&row.depth.to_string());
        self.out.push_str(",\"creator\":");
        json_string(&mut self.out, &row.creator);
        self.out.push_str(",\"clipped\":");
        self.out
            .push_str(if row.clipped { "true" } else { "false" });
        self.out.push_str(",\"bulk\":");
        self.out.push_str(if row.bulk { "true" } else { "false" });
        self.out.push_str(",\"kind\":");
        json_string(&mut self.out, row.kind.as_str());
        self.out.push('}');
    }
}

struct Walk<'a, S: RowSink> {
    sink: &'a mut S,
    lengths: &'a PixelValueLengths,
    /// The character set dicom-rs has in force at this point of its read,
    /// which this walk follows element by element in the same order for a
    /// data set in ascending tag order.
    charset: SpecificCharacterSet,
    /// The repertoire the declaration behind `charset` names, which the
    /// decoder's codec for that set may exceed.
    repertoire: Repertoire,
    /// Each distinct set in force at a data set element the decoder decodes
    /// with its text codec and whose stored bytes another set could decode
    /// differently, so far in the walk.
    read_under: Vec<SpecificCharacterSet>,
    count: usize,
    last: Option<RowKind>,
}

impl<S: RowSink> Walk<'_, S> {
    /// The row-cap guard. True when the walk may emit another row. At the
    /// cap the marker is appended once as the final row, which is the
    /// observable shape of the row cap: the data rows fill their slots and
    /// the marker follows. Marker rows are rows, so they are counted by
    /// this same guard and can bring the walk to the cap.
    fn room(&mut self) -> bool {
        if self.count < MAX_HEADER_ROWS {
            return true;
        }
        if self.last != Some(RowKind::RowCap) {
            let marker = MetadataRow {
                tag: String::new(),
                vr: String::new(),
                keyword: String::new(),
                value: "further elements omitted".to_owned(),
                vm: None,
                depth: 0,
                creator: String::new(),
                clipped: false,
                bulk: false,
                kind: RowKind::RowCap,
            };
            self.count += 1;
            self.last = Some(RowKind::RowCap);
            self.sink.push_row(marker);
        }
        false
    }

    fn emit(&mut self, row: MetadataRow) {
        if self.room() {
            self.count += 1;
            self.last = Some(row.kind);
            self.sink.push_row(row);
        }
    }
}

fn run<S: RowSink>(
    object: &DefaultDicomObject,
    lengths: &PixelValueLengths,
    out_of_order: bool,
    sink: &mut S,
) {
    let mut walk = Walk {
        sink,
        lengths,
        charset: SpecificCharacterSet::default(),
        repertoire: Repertoire::Default,
        read_under: Vec::new(),
        count: 0,
        last: None,
    };
    let mut meta = object.meta().to_element_iter().peekable();
    // The section marker is emitted once, first, only when the file meta
    // part holds at least one element.
    if meta.peek().is_some() {
        walk.emit(MetadataRow {
            tag: String::new(),
            vr: String::new(),
            keyword: String::new(),
            value: "File Meta Information".to_owned(),
            vm: None,
            depth: 0,
            creator: String::new(),
            clipped: false,
            bulk: false,
            kind: RowKind::Section,
        });
    }
    for element in meta {
        if !walk.room() {
            break;
        }
        walk.emit(meta_row(&element));
    }
    if out_of_order {
        // One notice between the file meta rows and the data set's first
        // row. The object holds each container in tag order with the last of
        // a repeated tag, so the walk cannot follow the order dicom-rs read
        // the stream in, and the character set notices below may not match
        // what it decoded.
        walk.emit(MetadataRow {
            tag: String::new(),
            vr: String::new(),
            keyword: String::new(),
            value: "elements are out of tag order or repeated, so they are shown in tag order \
                    with the last of a repeated element, and text may be decoded under another \
                    character set"
                .to_owned(),
            vm: None,
            depth: 0,
            creator: String::new(),
            clipped: false,
            bulk: false,
            kind: RowKind::Notice,
        });
    }
    let container: &InMemDicomObject<StandardDataDictionary> = object;
    for element in container.iter() {
        walk_element(&mut walk, element, container, "", 0);
    }
}

fn meta_row(element: &DataElement<EmptyObject, [u8; 0]>) -> MetadataRow {
    let tag = element.tag();
    let vr = element.vr();
    let (value, clipped, bulk) = meta_text(element);
    let vm = match element.value() {
        DicomValue::Primitive(primitive) => Some(primitive_vm(vr, primitive)),
        // The file meta part holds primitive values only, so this arm is
        // unreachable. One encapsulated value would be VM 1 per PS3.5 6.4.
        _ => Some(1),
    };
    MetadataRow {
        tag: tag_text(tag),
        vr: VR::to_string(vr).to_owned(),
        keyword: StandardDataDictionary
            .by_tag(tag)
            .map(|entry| entry.alias().to_owned())
            .unwrap_or_default(),
        value,
        vm,
        depth: 0,
        creator: String::new(),
        clipped,
        bulk,
        kind: RowKind::Element,
    }
}

fn walk_element<S: RowSink>(
    w: &mut Walk<'_, S>,
    element: &InMemElement<StandardDataDictionary>,
    container: &InMemDicomObject<StandardDataDictionary>,
    prefix: &str,
    depth: u32,
) {
    if !w.room() {
        return;
    }
    let tag = element.tag();
    let vr = element.vr();
    let tag_label = tag_text(tag);
    let shown = format!("{prefix}{tag_label}");
    let (keyword, creator) = names(tag, container);
    // The recorded values apply at the top level only. Below it every note
    // is computed from the element itself.
    let computed = PixelValueLengths::default();
    let lengths = if depth == 0 { w.lengths } else { &computed };
    let (value, clipped, bulk, vm) = element_value(tag, vr, element, lengths);
    w.emit(MetadataRow {
        tag: shown.clone(),
        vr: VR::to_string(vr).to_owned(),
        keyword,
        value,
        vm: Some(vm),
        depth,
        creator,
        clipped,
        bulk,
        kind: RowKind::Element,
    });
    // Read against the set in force before this element, which is the set
    // its own value was decoded under, a declaration's own value included.
    let mut notices = Vec::new();
    if shows_undecodable_byte(element, &w.charset) {
        notices.push(UNDECODABLE_BYTE.to_owned());
    }
    if let Some(sentence) = character_outside_repertoire(element, &w.charset, w.repertoire) {
        notices.push(sentence.to_owned());
    }
    if tag == SPECIFIC_CHARACTER_SET {
        notices.extend(charset_notices(
            element,
            depth,
            &mut w.charset,
            &mut w.repertoire,
            &w.read_under,
        ));
    } else if decoded_with_text_codec(element)
        && text_may_decode_differently(element, &w.charset)
        && !w.read_under.contains(&w.charset)
    {
        w.read_under.push(w.charset.clone());
    }
    for sentence in notices {
        // Each notice row follows its element at the element's own path, the
        // bare tag at top level, with no data value echoed.
        w.emit(MetadataRow {
            tag: shown.clone(),
            vr: String::new(),
            keyword: String::new(),
            value: sentence,
            vm: None,
            depth,
            creator: String::new(),
            clipped: false,
            bulk: false,
            kind: RowKind::Notice,
        });
    }
    // A depth too large for usize is past any cap, so it counts as at the cap.
    if usize::try_from(depth).map_or(true, |depth| depth >= MAX_SEQUENCE_DEPTH) {
        // The presentation depth cap is the parse's own limit. A sequence at
        // the cap is walked as a row, its children are dropped, and the drop
        // is visible in one marker naming the truncated element's path.
        // N4: the marker names a real drop, so it is emitted only when some
        // item holds an element the cap leaves unwalked.
        if let Some(items) = element.value().items()
            && items.iter().any(|item| item.iter().next().is_some())
        {
            w.emit(MetadataRow {
                tag: shown,
                vr: String::new(),
                keyword: String::new(),
                value: "deeper elements omitted".to_owned(),
                vm: None,
                depth,
                creator: String::new(),
                clipped: false,
                bulk: false,
                kind: RowKind::DepthCap,
            });
        }
        return;
    }
    if let Some(items) = element.value().items() {
        for (index, item) in items.iter().enumerate() {
            let next = format!("{shown}[{index}].");
            // PS3.5 6.1 scopes a nested declaration to its item. The decoder
            // keeps its set after the item, and the walk follows it, but when
            // the item left the set in force unchanged the decoder reads the
            // same bytes the same way either way, so the enclosing
            // repertoire applies again. Only a declaration that keeps the
            // codec, GBK and GB2312, or an empty first term, can change the
            // repertoire without changing the set.
            let (charset, repertoire) = (w.charset.clone(), w.repertoire);
            for child in item.iter() {
                walk_element(w, child, item, &next, depth + 1);
            }
            if w.charset == charset {
                w.repertoire = repertoire;
            }
        }
    }
}

/// The keyword and the private creator of one element.
///
/// PS3.5 7.8.1. For an odd group the walker never consults the dictionary:
/// `StandardDataDictionary::indexed_tag` tries the repeating-group lookup,
/// so (6001,0010) would resolve to OverlayRows, and its own private-creator
/// fallback would name every (gggg,0010) PrivateCreator whatever the group.
/// Groups 0001, 0003, 0005, 0007 and FFFF are not private groups, so no
/// creator machinery applies to them. A creator (gggg,00xx) with xx in
/// 10-FF reserves the block (gggg,xx00-xxFF), so an element's block is
/// `eeee >> 8` and its creator is read from (gggg,00{block}) in the same
/// container, empty when that element is absent. A block byte of 0x00 to
/// 0x0F has no creator element at all.
fn names(tag: Tag, container: &InMemDicomObject<StandardDataDictionary>) -> (String, String) {
    let group = tag.group();
    let element_no = tag.element();
    if group % 2 == 1 {
        if matches!(group, 0x0001 | 0x0003 | 0x0005 | 0x0007 | 0xFFFF) {
            return (String::new(), String::new());
        }
        if (0x0010_u16..=0x00FF_u16).contains(&element_no) {
            let creator = container.element(tag).map(creator_text).unwrap_or_default();
            return (PRIVATE_CREATOR.to_owned(), creator);
        }
        let block = element_no >> 8;
        if (0x10_u16..=0xFF_u16).contains(&block) {
            let creator = container
                .element(Tag(group, block))
                .map(creator_text)
                .unwrap_or_default();
            return (String::new(), creator);
        }
        return (String::new(), String::new());
    }
    let keyword = StandardDataDictionary
        .by_tag(tag)
        .map(|entry| entry.alias().to_owned())
        .unwrap_or_default();
    (keyword, String::new())
}

/// The value of a Private Creator element, trimmed per PS3.5 6.2 and
/// clipped at 64 characters with no suffix, because a Private Creator is LO
/// and PS3.5 6.2 gives LO 64 characters maximum.
fn creator_text(element: &InMemElement<StandardDataDictionary>) -> String {
    let DicomValue::Primitive(primitive) = element.value() else {
        return String::new();
    };
    let mut text = TextBuilder::default();
    text.push_primitive(primitive);
    let (joined, _) = text.finish();
    joined.chars().take(64).collect()
}

/// The value text, the clipped flag, the bulk flag and the value
/// multiplicity of one data set element.
fn element_value(
    tag: Tag,
    vr: VR,
    element: &InMemElement<StandardDataDictionary>,
    lengths: &PixelValueLengths,
) -> (String, bool, bool, u32) {
    // The three special pixel tags are always bulk byte-count notes, even
    // when their value is at or under the bulk cap. An originally empty
    // value is VM 0 and a nonempty binary value is VM 1, and that
    // distinction is preserved when a recorded length is zero.
    if tag == PIXEL_DATA || tag == FLOAT_PIXEL_DATA || tag == DOUBLE_FLOAT_PIXEL_DATA {
        let vm = match pixel_recorded(tag, lengths) {
            Some(recorded) => recorded.vm(),
            None => pixel_vm(element),
        };
        return (pixel_note_for(tag, element, lengths), false, true, vm);
    }
    match element.value() {
        // PS3.5 7.5. The value is one sequence, and the row's value text
        // counts the items.
        DicomValue::Sequence(items) => {
            let count = items.items().len();
            let vm = if count == 0 { 0 } else { 1 };
            (format!("{count} items"), false, false, vm)
        }
        DicomValue::PixelSequence(_) => (pixel_note(element), false, true, 1),
        DicomValue::Primitive(primitive) => {
            if let Some(note) = bulk_if_large_primitive(vr, primitive) {
                return (note, false, true, primitive_vm(vr, primitive));
            }
            let mut text = TextBuilder::default();
            text.push_primitive(primitive);
            let (value, clipped) = text.finish();
            (value, clipped, false, primitive_vm(vr, primitive))
        }
    }
}

fn pixel_recorded(tag: Tag, lengths: &PixelValueLengths) -> Option<RecordedPixel> {
    if tag == PIXEL_DATA {
        lengths.pixel
    } else if tag == FLOAT_PIXEL_DATA {
        lengths.float
    } else if tag == DOUBLE_FLOAT_PIXEL_DATA {
        lengths.double
    } else {
        None
    }
}

/// The byte-count note of one of the three pixel tags. A recorded length is
/// the figure the stage-time edit took from `pixel_note`, so the note is
/// rendered from it instead of from the emptied value.
fn pixel_note_for(
    tag: Tag,
    element: &InMemElement<StandardDataDictionary>,
    lengths: &PixelValueLengths,
) -> String {
    if let Some(recorded) = pixel_recorded(tag, lengths) {
        let bytes = recorded.bytes();
        return format!("{bytes} bytes");
    }
    pixel_note(element)
}

/// The value text of one file meta element, with its clipped and bulk flags.
fn meta_text(element: &DataElement<EmptyObject, [u8; 0]>) -> (String, bool, bool) {
    if element.tag() == PIXEL_DATA {
        return (primitive_note(element.value(), true), false, true);
    }
    if let Some(note) = bulk_if_large(element.vr(), element.value()) {
        return (note, false, true);
    }
    match element.value() {
        DicomValue::Primitive(primitive) => {
            let mut text = TextBuilder::default();
            text.push_primitive(primitive);
            let (value, clipped) = text.finish();
            (value, clipped, false)
        }
        // Unreachable over the file meta part, which holds primitives only.
        // The forced note keeps the old fallback's byte count.
        _ => (primitive_note(element.value(), true), false, true),
    }
}

/// PS3.5 6.4 and 7.5, the value multiplicity of one primitive value, written
/// once and shared with `conformance`'s `value_count`.
///
/// The zero-length row comes first, so a zero-length value is VM 0, binary
/// included. The single-value VRs are 1: the binary VRs hold one long or
/// undefined-length value whose byte count is not a count of values, and a
/// backslash inside a UT, UR, LT or ST value is a character of the one
/// value. Everything else is the primitive's own multiplicity, which counts
/// one for a single string and one per backslash-separated value otherwise.
pub(crate) fn primitive_vm(vr: VR, primitive: &PrimitiveValue) -> u32 {
    if primitive.multiplicity() == 0 {
        return 0;
    }
    if matches!(
        vr,
        VR::OB
            | VR::OD
            | VR::OF
            | VR::OL
            | VR::OV
            | VR::OW
            | VR::UN
            | VR::UT
            | VR::UR
            | VR::LT
            | VR::ST
    ) {
        return 1;
    }
    primitive.multiplicity()
}

/// The stored text of one primitive, built per item, with the clipped flag.
///
/// PS3.5 6.2. Each string item is trimmed of trailing spaces and NULs, and
/// the items are joined with a backslash, which is the spelling `to_str`
/// gives without ever materialising the whole value: the builder stops once
/// the cap is passed by one character, so a multi-megabyte value is never
/// copied whole. The trim happens before the count, so a value that pads to
/// the cap carries no suffix.
#[derive(Default)]
struct TextBuilder {
    text: String,
    count: usize,
    stopped: bool,
}

impl TextBuilder {
    fn push_primitive(&mut self, primitive: &PrimitiveValue) {
        match primitive {
            PrimitiveValue::Empty => {}
            PrimitiveValue::Str(item) => self.push_text_item(item),
            PrimitiveValue::Strs(items) => {
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.push_separator();
                    }
                    self.push_text_item(item);
                }
            }
            PrimitiveValue::Tags(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::U8(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::U16(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::I16(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::U32(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::I32(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::U64(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::I64(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::F32(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::F64(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::Date(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::DateTime(items) => {
                self.push_numeric_items(items);
            }
            PrimitiveValue::Time(items) => {
                self.push_numeric_items(items);
            }
        }
    }

    /// Every item of one multi-valued primitive, each through
    /// [`TextBuilder::push_display`], with the backslash between them.
    fn push_numeric_items<T: OneItem>(&mut self, items: &[T]) {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.push_separator();
            }
            self.push_display(item);
        }
    }

    fn push_text_item(&mut self, item: &str) {
        if self.stopped {
            return;
        }
        for ch in item.trim_end_matches([' ', '\u{0}']).chars() {
            self.text.push(ch);
            self.count += 1;
            if self.count > VALUE_CAP {
                self.stopped = true;
                break;
            }
        }
    }

    fn push_separator(&mut self) {
        if self.stopped {
            return;
        }
        self.text.push('\\');
        self.count += 1;
        if self.count > VALUE_CAP {
            self.stopped = true;
        }
    }

    /// One item, formatted alone. The bound is [`OneItem`], which no whole
    /// value implements, so a whole primitive or an already joined string
    /// cannot reach the formatter and be stringified before the cap.
    fn push_display<T: OneItem>(&mut self, item: &T) {
        if self.stopped {
            return;
        }
        let mut scratch = String::new();
        let _ = write!(scratch, "{item}");
        self.push_text_item(&scratch);
    }

    fn finish(self) -> (String, bool) {
        if self.count > VALUE_CAP {
            let mut kept: String = self.text.chars().take(VALUE_CAP).collect();
            kept.push_str(" [truncated]");
            (kept, true)
        } else {
            (self.text, false)
        }
    }
}

/// One item of a multi-valued primitive, the only argument
/// [`TextBuilder::push_display`] accepts. It is implemented for the item
/// types `PrimitiveValue` holds outside its string variants and for none of
/// `PrimitiveValue`, `str` or `String`, so the compiler refuses a call that
/// passes a whole value. Each item's own `Display` writes one value, never a
/// join.
///
/// Never implement it for `PrimitiveValue`, `DicomValue`, `str`, `String`
/// or a reference to any of them. The bound is the only thing that keeps a
/// whole value out of `push_display`, whose `write!` formats whatever it is
/// given before the cap is checked, and the source check does not catch a
/// whole value passed to a helper. One such impl would let a multi-megabyte
/// value be stringified whole again with no error.
trait OneItem: fmt::Display {}

impl OneItem for Tag {}
impl OneItem for u8 {}
impl OneItem for u16 {}
impl OneItem for i16 {}
impl OneItem for u32 {}
impl OneItem for i32 {}
impl OneItem for u64 {}
impl OneItem for i64 {}
impl OneItem for f32 {}
impl OneItem for f64 {}
impl OneItem for DicomDate {}
impl OneItem for DicomDateTime {}
impl OneItem for DicomTime {}

/// The JSON string escaper of the local route, the folder viewer's own
/// escaper's arms ported byte for byte. It escapes the quote, the backslash
/// and the three named controls, writes every other control character as a
/// lowercase four-digit `\u00xx`, and pushes everything else through.
fn json_string<O: JsonOut>(out: &mut O, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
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

fn tag_text(tag: Tag) -> String {
    let group = tag.group();
    let element = tag.element();
    format!("({group:04X},{element:04X})")
}

fn bulk_if_large(vr: VR, value: &DicomValue<EmptyObject, [u8; 0]>) -> Option<String> {
    let DicomValue::Primitive(primitive) = value else {
        return None;
    };
    bulk_if_large_primitive(vr, primitive)
}

fn bulk_if_large_primitive(vr: VR, value: &PrimitiveValue) -> Option<String> {
    match vr {
        VR::OB | VR::OW | VR::OF | VR::OD | VR::OL | VR::OV | VR::UN => {
            let bytes = primitive_len(value)?;
            if bytes > BULK_TEXT_CAP {
                Some(format!("{bytes} bytes"))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn primitive_note(value: &DicomValue<EmptyObject, [u8; 0]>, force: bool) -> String {
    let DicomValue::Primitive(primitive) = value else {
        return "0 bytes".to_owned();
    };
    match primitive_len(primitive) {
        Some(bytes) if force || bytes > BULK_TEXT_CAP => format!("{bytes} bytes"),
        Some(_) => {
            let mut text = TextBuilder::default();
            text.push_primitive(primitive);
            let (joined, _) = text.finish();
            joined
        }
        None => "value omitted".to_owned(),
    }
}

/// The figure the byte-count note of one element shows, or why it shows none.
enum PixelCount {
    /// The checked fragment sum, or the primitive byte length.
    Bytes(usize),
    /// The fragment sum overflowed `usize`.
    Overflowed,
    /// The primitive has no byte length to show.
    Omitted,
}

/// The byte count of one element: the checked fragment sum for encapsulated
/// data, without the Basic Offset Table, the primitive byte length otherwise.
fn pixel_count(element: &InMemElement<StandardDataDictionary>) -> PixelCount {
    if let Some(fragments) = element.value().fragments() {
        let mut total = 0_usize;
        for fragment in fragments {
            match total.checked_add(fragment.len()) {
                Some(sum) => total = sum,
                None => return PixelCount::Overflowed,
            }
        }
        return PixelCount::Bytes(total);
    }
    if let DicomValue::Primitive(value) = element.value() {
        match primitive_len(value) {
            Some(bytes) => PixelCount::Bytes(bytes),
            None => PixelCount::Omitted,
        }
    } else {
        PixelCount::Bytes(0)
    }
}

/// The byte-count note of one element, written from [`pixel_count`].
fn pixel_note(element: &InMemElement<StandardDataDictionary>) -> String {
    match pixel_count(element) {
        PixelCount::Bytes(bytes) => format!("{bytes} bytes"),
        PixelCount::Overflowed => "byte length overflowed".to_owned(),
        PixelCount::Omitted => "value omitted".to_owned(),
    }
}

/// PS3.5 6.4, the value multiplicity of one of the three pixel tags read
/// from the element itself: an empty value is VM 0 and any other is VM 1.
fn pixel_vm(element: &InMemElement<StandardDataDictionary>) -> u32 {
    match element.value() {
        DicomValue::Primitive(primitive) if primitive.multiplicity() == 0 => 0,
        _ => 1,
    }
}

/// The record the decode route's stage-time edit keeps for one top-level
/// pixel element, taken from the element before its value is emptied. The
/// byte count is [`pixel_count`]'s, the figure `pixel_note` shows, and the
/// value multiplicity is [`pixel_vm`]'s, so the decode route's row is the
/// local route's row. `None` when the note would show no byte count, an
/// overflowed fragment sum or an omitted value, which a record cannot carry.
pub(crate) fn recorded_pixel(
    element: &InMemElement<StandardDataDictionary>,
) -> Option<RecordedPixel> {
    let PixelCount::Bytes(bytes) = pixel_count(element) else {
        return None;
    };
    if pixel_vm(element) == 0 {
        Some(RecordedPixel::Empty)
    } else {
        Some(RecordedPixel::Value { bytes })
    }
}

fn primitive_len(value: &PrimitiveValue) -> Option<usize> {
    match value {
        PrimitiveValue::Empty => Some(0),
        PrimitiveValue::U8(items) => Some(items.len()),
        PrimitiveValue::U16(items) => items.len().checked_mul(2),
        PrimitiveValue::I16(items) => items.len().checked_mul(2),
        PrimitiveValue::U32(items) => items.len().checked_mul(4),
        PrimitiveValue::I32(items) => items.len().checked_mul(4),
        PrimitiveValue::F32(items) => items.len().checked_mul(4),
        PrimitiveValue::U64(items) => items.len().checked_mul(8),
        PrimitiveValue::I64(items) => items.len().checked_mul(8),
        PrimitiveValue::F64(items) => items.len().checked_mul(8),
        PrimitiveValue::Str(_)
        | PrimitiveValue::Strs(_)
        | PrimitiveValue::Tags(_)
        | PrimitiveValue::Date(_)
        | PrimitiveValue::DateTime(_)
        | PrimitiveValue::Time(_) => None,
    }
}

/// True when dicom-rs decodes this element's value with the character set in
/// force, read from dicom-parser 0.10.0's `stateful/decode.rs`. The object
/// is collected through `into_value`, which `dataset/mod.rs` line 332 sends
/// to `read_value_preserved` (lines 1025 to 1061). That sends PN, SH, LO, UC, UI, IS, DS, DA, TM and DT
/// to `read_value_strs`, which decodes with the set in force for every VR
/// but AE, CS, AS and UR (lines 478 to 482). It sends UT, ST, LT and UR to
/// `read_value_str`, which always decodes with the set in force (lines 510
/// to 527). AE, AS and CS are decoded under the default repertoire whatever
/// is in force. A zero-length value is returned as empty before any of them
/// (line 1026), so it decodes nothing.
fn decoded_with_text_codec(element: &InMemElement<StandardDataDictionary>) -> bool {
    let text_vr = matches!(
        element.vr(),
        VR::PN
            | VR::SH
            | VR::LO
            | VR::UC
            | VR::UI
            | VR::IS
            | VR::DS
            | VR::DA
            | VR::TM
            | VR::DT
            | VR::UT
            | VR::ST
            | VR::LT
            | VR::UR
    );
    text_vr
        && matches!(
            element.value(),
            DicomValue::Primitive(primitive) if !matches!(primitive, PrimitiveValue::Empty)
        )
}

/// True when this element's stored bytes may decode differently under
/// another set dicom-rs knows than under `in_force`, the set it was read
/// under.
///
/// Every stateless set dicom-encoding 0.10.0 maps, the ISO 8859 parts,
/// UTF-8, the Windows code pages behind ISO_IR 13, 149 and 166, GB18030 and
/// GBK, decodes each byte 0x00 to 0x7F as that same character. So under one
/// of them, decoded text holding only U+0000 to U+007F came from bytes that
/// decode the same under every stateless set. Two things break that, and
/// each is recorded:
/// - The ISO 2022 JP decoder behind ISO_IR 87 starts an escape sequence at
///   ESC U+001B and consumes it (encoding 0.2.33 `codec/japanese.rs`, its
///   ASCII state, lines 908 to 989): `ESC ( B` and `ESC ( J` switch to ASCII
///   and leave nothing in the output. So text decoded under ISO_IR 87 cannot
///   show which escapes it held, and it is recorded whenever the value is not
///   zero-length, which the caller has already checked, even when it decodes
///   to ASCII or to nothing. Text decoded under another set that holds ESC is
///   recorded too, because ISO_IR 87 would consume it. That is
///   conservative: under the set the declaration applies, ESC may decode the
///   same.
/// - A run of bytes the set in force cannot decode is passed to
///   dicom-encoding's trap (`text.rs` lines 329 to 343) once, and the trap
///   writes a backslash and the three octal digits of the run's first byte
///   only. The rest of the run is not shown and can include an ASCII byte,
///   so GB18030 `84 31 A5 30` and `84 31 A5 31` both show `\204` followed
///   by `1\245`. Such values show equal text, but each carries the
///   undecodable-byte notice, so F-250 refuses them. With ISO_IR 87 handled
///   above, every decoder that reaches the trap reports a byte of 0x80 or
///   above, octal 200 to 377, so the first digit is 2 or 3. That form is
///   ASCII but is not the stored text, so text holding it is recorded:
///   another set may decode those bytes. A backslash and three such digits
///   that a value really held is rare, and it costs only a notice that need
///   not have been shown.
fn text_may_decode_differently(
    element: &InMemElement<StandardDataDictionary>,
    in_force: &SpecificCharacterSet,
) -> bool {
    if SpecificCharacterSet::from_code("ISO_IR 87").as_ref() == Some(in_force) {
        return true;
    }
    let outside_ascii = |text: &str| {
        text.chars().any(|ch| !ch.is_ascii() || ch == '\u{1b}') || holds_trap_form(text, b'2')
    };
    match element.value() {
        DicomValue::Primitive(PrimitiveValue::Str(text)) => outside_ascii(text),
        DicomValue::Primitive(PrimitiveValue::Strs(texts)) => {
            texts.iter().any(|text| outside_ascii(text))
        }
        _ => false,
    }
}

/// True when `text` holds dicom-encoding's trap form: a backslash and three
/// octal digits whose first digit is `lowest_first` to 3. The trap writes
/// the three octal digits of one byte, so the first digit is never above 3.
fn holds_trap_form(text: &str, lowest_first: u8) -> bool {
    text.as_bytes().windows(4).any(|window| {
        matches!(window, [b'\\', first, b'0'..=b'7', b'0'..=b'7']
            if (lowest_first..=b'3').contains(first))
    })
}

/// The notice after an element whose stored text holds a byte the set in
/// force could not decode.
const UNDECODABLE_BYTE: &str =
    "a stored byte the character set cannot decode is shown as a backslash and three octal digits";

/// True when dicom-rs decoded this element with the set in force and the
/// text it shows holds the form dicom-encoding's trap writes for a byte that
/// set cannot decode. PS3.5 6.1 admits only bytes the declared repertoire
/// represents, so such a byte is nonconforming, but dicom-rs reads it and
/// shows the trap's spelling, which is not the stored text.
///
/// The decoded object keeps no stored bytes, so this reads the shown text.
/// It is exact in one direction only:
/// - The default repertoire and ISO_IR 100 never reach the trap, because
///   dicom-rs decodes both as ISO 8859-1, whose decoder maps every byte to a
///   character (encoding 0.2.33 `codec/singlebyte.rs` line 115). Under them
///   a trap form is stored text, so it is silent. A byte they decode that
///   the repertoire lacks is named by
///   [`character_outside_repertoire`] instead.
/// - The check runs under any set but the default and ISO_IR 100. That
///   includes ISO_IR 101, 110 and 144, whose decoders also give every byte
///   a character, so under them a trap form is stored text too and is named,
///   which is the conservative side.
/// - Under ISO_IR 87 the trap can report a byte below 0x80, so any first
///   digit 0 to 3 counts. Under every other set it reports a byte of 0x80
///   or above, so the first digit is 2 or 3.
/// - A multi-valued VR is split at byte 0x5C before each value is decoded
///   (dicom-parser 0.10.0 `stateful/decode.rs`), so a backslash inside one
///   decoded value of it was written by the trap. UT, ST, LT and UR keep a
///   stored backslash, so a backslash and three digits they really held
///   are named too. That false notice is the conservative side.
fn shows_undecodable_byte(
    element: &InMemElement<StandardDataDictionary>,
    in_force: &SpecificCharacterSet,
) -> bool {
    if !decoded_with_text_codec(element)
        || *in_force == SpecificCharacterSet::ISO_IR_6
        || *in_force == SpecificCharacterSet::ISO_IR_100
    {
        return false;
    }
    let lowest_first = if SpecificCharacterSet::from_code("ISO_IR 87").as_ref() == Some(in_force) {
        b'0'
    } else {
        b'2'
    };
    match element.value() {
        DicomValue::Primitive(PrimitiveValue::Str(text)) => holds_trap_form(text, lowest_first),
        DicomValue::Primitive(PrimitiveValue::Strs(texts)) => {
            texts.iter().any(|text| holds_trap_form(text, lowest_first))
        }
        _ => false,
    }
}

/// The notice after an element whose shown text holds a character the
/// repertoire of the character set in force does not have.
const OUTSIDE_REPERTOIRE: &str = "a stored character outside the repertoire of the character \
                                  set in force is shown as the decoder reads it";

/// The notice after an element of AE, AS, CS, DA, DS, DT, IS, TM, UI or UR
/// whose shown text holds a character above U+007F, which PS3.5 6.2 does
/// not allow those VRs whatever set is in force.
const OUTSIDE_DEFAULT_ONLY: &str = "a stored character outside the default repertoire its value \
                                    representation allows is shown as the decoder reads it";

/// The repertoire of the character set in force, which one Specific
/// Character Set declaration names, for the characters above U+007F only.
/// dicom-encoding 0.10.0 `text.rs` lines 389 to 403 decode several sets with
/// a codec whose repertoire is wider than the set PS3.3 C.12.1.1.2 Tables
/// C.12-2 and C.12-4 name, and PS3.5 6.1 admits only that set's repertoire,
/// so a character only the wider codec has was stored as bytes the set does
/// not define.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repertoire {
    /// ISO-IR 6 (PS3.5 6.1.2.1), which has no byte above 0x7F. dicom-rs
    /// decodes it as ISO 8859-1 (`text.rs` lines 381 to 387).
    Default,
    /// An ISO 8859 part, ISO_IR 100, 101, 109, 110, 126, 127, 138 or 144,
    /// whose right half is G1 at 0xA0 to 0xFF. Its decoder in encoding 0.2.33
    /// also maps each C1 byte 0x80 to 0x9F to U+0080 to U+009F.
    Iso8859,
    /// ISO_IR 13, JIS X 0201, whose bytes above 0x7F are the katakana 0xA1 to
    /// 0xDF. dicom-rs decodes it as Windows-31J, which also maps 0x80 and
    /// every double-byte Shift JIS character.
    JisX0201,
    /// ISO_IR 166, TIS 620, which has no byte 0x80 to 0x9F. dicom-rs decodes
    /// it as Windows-874, which maps each of them.
    Tis620,
    /// ISO_IR 149, KS X 1001 as G1, both bytes 0xA1 to 0xFE. dicom-rs
    /// decodes it as Windows-949, whose lead and trail ranges are wider.
    KsX1001,
    /// GB2312 or ISO 2022 IR 58, GB 2312 as G1, both bytes 0xA1 to 0xFE, at
    /// the positions [`GB2312_ROWS`] lists. dicom-rs decodes it as GBK, which
    /// maps every pair of that byte range.
    Gb2312,
    /// GBK or GB18030, which have no single byte 0x80. dicom-rs decodes both
    /// with the GB 18030 decoder, which maps 0x80 to U+20AC. Under GBK that
    /// decoder also reads the four-byte sequences GBK does not have.
    GbkOrGb18030,
    /// ISO 2022 IR 87 as the one applied term, JIS X 0208 reached by
    /// `ESC $ B` (PS3.3 C.12.1.1.2 Table C.12-4), with ISO-IR 6 as G0. Its
    /// characters come from 7-bit bytes, so a byte above 0x7F reaches the
    /// trap. dicom-rs decodes it with encoding 0.2.33's ISO-2022-JP decoder
    /// (`codec/japanese.rs` lines 909 to 995), which also reads `ESC ( I`
    /// JIS X 0201 katakana, `ESC $ ( D` JIS X 0212, which is ISO 2022 IR 159
    /// and needs its own term, and, after `ESC $ B`, the rows of the WHATWG
    /// jis0208 index JIS X 0208 does not assign: NEC row 13 and the IBM rows
    /// 89 to 92. A pair after `ESC $ B` is read against the cells
    /// [`JIS_X0208_ROWS`] lists. The encoder refuses most JIS X 0212
    /// characters, which are named. 280 encode again into row 13 or rows 89
    /// to 92, such as 2271 at 2D62, which the cell table names. One, 2237,
    /// U+FF5E, encodes again at `ESC $ B` 2141 and is silent.
    JisX0208,
    /// ISO_IR 192, whose decoder gives no byte a character outside UTF-8.
    /// A byte it cannot read reaches the trap instead.
    Exact,
}

impl Repertoire {
    /// The repertoire a declaration's applied first term names. Only the
    /// set dicom-rs calls GBK is reached by two repertoires, because
    /// `from_code` maps "GBK", "GB2312" and "ISO 2022 IR 58" to one codec.
    fn of(set: &SpecificCharacterSet, first_term: &str) -> Repertoire {
        match set.name().as_ref() {
            "ISO_IR 6" => Repertoire::Default,
            "ISO_IR 100" | "ISO_IR 101" | "ISO_IR 109" | "ISO_IR 110" | "ISO_IR 126"
            | "ISO_IR 127" | "ISO_IR 138" | "ISO_IR 144" => Repertoire::Iso8859,
            "ISO_IR 13" => Repertoire::JisX0201,
            "ISO_IR 166" => Repertoire::Tis620,
            "ISO_IR 149" => Repertoire::KsX1001,
            "GBK" if first_term.trim_end() == "GBK" => Repertoire::GbkOrGb18030,
            "GBK" => Repertoire::Gb2312,
            "GB18030" => Repertoire::GbkOrGb18030,
            "ISO_IR 87" => Repertoire::JisX0208,
            "ISO_IR 192" => Repertoire::Exact,
            // dicom-encoding 0.10.0 names no other set. Another would be
            // read as the narrowest, so its every non-ASCII character is
            // named, which is the conservative side.
            _ => Repertoire::Default,
        }
    }

    /// True when `ch`, decoded by `set`'s codec, is not a character of this
    /// repertoire. A character below U+0080 is not checked, because this
    /// check is for the characters above U+007F only. That leaves one known
    /// silence: under ISO_IR 13 PS3.5 6.1.2.3's Note gives 05/12 as the yen
    /// sign, and ISO-IR 14's 07/14 is an overline, but Windows-31J shows the
    /// bytes 5C and 7E as `\` and `~`. Where the repertoire is a byte range
    /// the character is encoded again with the same codec and the bytes are
    /// read against that range. Two stored forms the codec decodes to one
    /// character cannot be told apart:
    /// - Windows-31J's NEC and IBM duplicates are all double-byte, so all
    ///   are outside JIS X 0201.
    /// - Under GB2312, GBK and GB18030, A3A0 decodes to U+3000 as A1A1
    ///   does, and is silent. GB18030 and CP936 map A3A0 to U+E5E5, but
    ///   encoding 0.2.33's index reads it as U+3000.
    /// - Under ISO 2022 IR 87, a NEC row 13 duplicate of a JIS X 0208
    ///   character encodes again at its JIS X 0208 position, so 2D70 shows
    ///   U+2252 as 2262 does, and is silent. The nine row 13 cells 2D70,
    ///   2D71, 2D72, 2D75, 2D76, 2D77, 2D7A, 2D7B and 2D7C do so, and of the
    ///   IBM rows 89 to 92 only 7C7B does, U+FFE2 at 224C. The JIS X 0212
    ///   cell `ESC $ ( D` 2237, U+FF5E, encodes again at `ESC $ B` 2141 and
    ///   collides with it.
    /// - Under ISO 2022 IR 87 the escapes are consumed and the decoded
    ///   object keeps no stored bytes, so two silent collisions between
    ///   different stored characters are left. `ESC $ @`, ISO-IR 42, is
    ///   read with the 1983 index, so every `ESC $ @` cell shows as the same
    ///   `ESC $ B` cell does. That covers the 22 pairs the 1983 edition
    ///   swapped, such as 3033, and the cells 1978 does not assign: row 2's
    ///   39 symbols at 223A-2241, 224A-2250, 225C-226A, 2272-2279 and 227E,
    ///   row 8, and 7421 to 7426. `ESC ( J`, ISO-IR 14, is read as
    ///   ASCII, so its yen sign 5C and overline 7E show as `\` and `~`.
    /// - Under GBK and GB18030, U+20AC is decoded from 0x80 and from A2E3,
    ///   so it is always named, which is the conservative side. GB 2312
    ///   assigns no character at A2E3.
    fn excludes(self, set: &SpecificCharacterSet, ch: char) -> bool {
        if ch.is_ascii() {
            return false;
        }
        let mut buffer = [0_u8; 4];
        let mut encoded = || set.encode(ch.encode_utf8(&mut buffer)).ok();
        match self {
            Repertoire::Default => true,
            Repertoire::Iso8859 => ('\u{80}'..='\u{9f}').contains(&ch),
            Repertoire::JisX0201 => !matches!(encoded().as_deref(), Some([0xa1..=0xdf])),
            Repertoire::Tis620 => {
                !matches!(encoded().as_deref(), Some([byte]) if !(0x80..=0x9f).contains(byte))
            }
            Repertoire::KsX1001 => {
                !matches!(encoded().as_deref(), Some([0xa1..=0xfe, 0xa1..=0xfe]))
            }
            Repertoire::Gb2312 => !matches!(
                encoded().as_deref(),
                Some([lead @ 0xa1..=0xfe, trail @ 0xa1..=0xfe]) if gb2312_assigns(*lead, *trail)
            ),
            Repertoire::GbkOrGb18030 => ch == '\u{20ac}' || encoded().is_none(),
            Repertoire::JisX0208 => match encoded().as_deref() {
                // The ISO-2022-JP encoder starts from ISO-IR 6, so one
                // JIS X 0208 character is `ESC $ B` and its two bytes, which
                // must be a cell JIS X 0208 assigns. Rows 9 to 15 and 85 to
                // 94 assign none, so NEC's row 13 and the IBM rows 89 to 92
                // NEC selected are outside.
                Some([0x1b, 0x24, 0x42, lead, trail]) => !jis_x0208_assigns(*lead, *trail),
                // Anything else is outside: U+FF61 to U+FF9F, which encode
                // as `ESC ( I` and one byte, and every character the encoder
                // refuses, which give None. That is most of JIS X 0212. Its
                // 280 characters that encode again into row 13 or rows 89 to
                // 92 are named by the arm above, and 2237 encodes at 2141
                // and is silent.
                _ => true,
            },
            Repertoire::Exact => false,
        }
    }
}

/// The cells JIS X 0208 assigns a character, as (lead, first trail, last
/// trail) per run of one row, in the 7-bit form `ESC $ B` reaches. PS3.3
/// C.12.1.1.2 Table C.12-4 gives ISO 2022 IR 87 as ISO-IR 87 with
/// `ESC 02/04 04/02`, which registers JIS C 6226-1983, now JIS X 0208-1983.
/// Read from that edition's structure: row 1 is full, row 2 holds 53
/// symbols in six runs, the last the single 227E, row 3 the digits and the Latin letters,
/// rows 4 and 5 the kana, rows 6 and 7 Greek and Cyrillic, row 8 box
/// drawing, rows 16 to 47 the 2965 level 1 kanji, ending at row 47
/// position 51, and rows 48 to 84 the level 2 kanji, which end at row 84
/// position 4. JIS X 0208-1990 adds 7425 and 7426, and the PS3.3
/// C.12.1.1.2 Note says the Defined Term does not indicate the character
/// set version and that updates are expected to be backward compatible, so
/// row 84 runs to 7426 and they are inside. The full rows 16 to 46 and 48
/// to 83 are tested by [`jis_x0208_assigns`] directly and are not listed.
const JIS_X0208_ROWS: [(u8, u8, u8); 19] = [
    (0x21, 0x21, 0x7e),
    (0x22, 0x21, 0x2e),
    (0x22, 0x3a, 0x41),
    (0x22, 0x4a, 0x50),
    (0x22, 0x5c, 0x6a),
    (0x22, 0x72, 0x79),
    (0x22, 0x7e, 0x7e),
    (0x23, 0x30, 0x39),
    (0x23, 0x41, 0x5a),
    (0x23, 0x61, 0x7a),
    (0x24, 0x21, 0x73),
    (0x25, 0x21, 0x76),
    (0x26, 0x21, 0x38),
    (0x26, 0x41, 0x58),
    (0x27, 0x21, 0x41),
    (0x27, 0x51, 0x71),
    (0x28, 0x21, 0x40),
    (0x4f, 0x21, 0x53),
    (0x74, 0x21, 0x26),
];

/// True when JIS X 0208 assigns a character at the pair `lead` `trail`.
/// Rows 16 to 46 and 48 to 83, leads 30 to 4E and 50 to 73, are full. Rows
/// 1 to 8, 47 and 84 are read from [`JIS_X0208_ROWS`]. Every other row
/// assigns nothing.
fn jis_x0208_assigns(lead: u8, trail: u8) -> bool {
    (matches!(lead, 0x30..=0x4e | 0x50..=0x73) && (0x21..=0x7e).contains(&trail))
        || JIS_X0208_ROWS
            .iter()
            .any(|(row, first, last)| *row == lead && (*first..=*last).contains(&trail))
}

/// The positions GB 2312 assigns a character, as (lead, first trail, last
/// trail) per run of one row, in the EUC form PS3.3 C.12.1.1.2 Table C.12-4
/// uses for GB2312, G1 at 0xA1 to 0xFE. Read from the structure of
/// GB 2312-80 as ISO-IR 58 registers it: rows 1 to 9 are symbols, numerals,
/// kana, Greek, Cyrillic, pinyin and bopomofo, and box drawing, with gaps,
/// rows 16 to 55 are the 3755 level 1 hanzi, ending at row 55 position 89,
/// and rows 56 to 87 are the 3008 level 2 hanzi. That is 7445 positions of
/// the 8836 pairs of the byte range. The full rows 16 to 54 and 56 to 87 are
/// tested by [`gb2312_assigns`] directly and are not listed.
const GB2312_ROWS: [(u8, u8, u8); 15] = [
    (0xa1, 0xa1, 0xfe),
    (0xa2, 0xb1, 0xe2),
    (0xa2, 0xe5, 0xee),
    (0xa2, 0xf1, 0xfc),
    (0xa3, 0xa1, 0xfe),
    (0xa4, 0xa1, 0xf3),
    (0xa5, 0xa1, 0xf6),
    (0xa6, 0xa1, 0xb8),
    (0xa6, 0xc1, 0xd8),
    (0xa7, 0xa1, 0xc1),
    (0xa7, 0xd1, 0xf1),
    (0xa8, 0xa1, 0xba),
    (0xa8, 0xc5, 0xe9),
    (0xa9, 0xa4, 0xef),
    (0xd7, 0xa1, 0xf9),
];

/// True when GB 2312 assigns a character at the pair `lead` `trail`, both
/// already 0xA1 to 0xFE. Rows 16 to 54 and 56 to 87, leads B0 to D6 and D8
/// to F7, are full. Row 55, lead D7, and rows 1 to 9 are read from
/// [`GB2312_ROWS`]. Rows 10 to 15 and 88 to 94 assign nothing.
fn gb2312_assigns(lead: u8, trail: u8) -> bool {
    matches!(lead, 0xb0..=0xd6 | 0xd8..=0xf7)
        || GB2312_ROWS
            .iter()
            .any(|(row, first, last)| *row == lead && (*first..=*last).contains(&trail))
}

/// The notice sentence when dicom-rs decoded this element's text with a
/// codec wider than the repertoire it should hold and the text shows a
/// character outside it, [`OUTSIDE_DEFAULT_ONLY`] for the default-only VRs
/// and [`OUTSIDE_REPERTOIRE`] for the others. None when it shows none.
/// PS3.3 C.12.1.1.2 applies Specific Character Set to SH, LO, ST, PN, LT, UC
/// and UT only, so those are read against the repertoire of the character
/// set in force. PS3.5 6.2 limits AE, AS, CS, DA, DS, DT, IS, TM and UI to
/// the default repertoire and UR to a subset of it, so those are read
/// against the default repertoire, whichever codec the decoder used, AE, AS
/// and CS under the default and the other seven under the set in force. The
/// check is on the shown characters, so a trap form, which is ASCII, never
/// counts here.
fn character_outside_repertoire(
    element: &InMemElement<StandardDataDictionary>,
    in_force: &SpecificCharacterSet,
    repertoire: Repertoire,
) -> Option<&'static str> {
    let default = SpecificCharacterSet::ISO_IR_6;
    let default_only = matches!(
        element.vr(),
        VR::AE | VR::AS | VR::CS | VR::DA | VR::DS | VR::DT | VR::IS | VR::TM | VR::UI | VR::UR
    );
    let (set, repertoire, sentence) = if default_only {
        (&default, Repertoire::Default, OUTSIDE_DEFAULT_ONLY)
    } else if decoded_with_text_codec(element) {
        (in_force, repertoire, OUTSIDE_REPERTOIRE)
    } else {
        return None;
    };
    let outside = |text: &str| text.chars().any(|ch| repertoire.excludes(set, ch));
    match element.value() {
        DicomValue::Primitive(PrimitiveValue::Str(text)) => outside(text),
        DicomValue::Primitive(PrimitiveValue::Strs(texts)) => {
            texts.iter().any(|text| outside(text))
        }
        _ => false,
    }
    .then_some(sentence)
}

/// The longest code `SpecificCharacterSet::from_code` recognises, after its
/// `trim_end`. dicom-encoding 0.10.0 `text.rs` lines 242 to 259 match 46
/// codes, and the longest, "ISO 2022 IR 100" and its peers up to
/// "ISO 2022 IR 166", are 15 characters.
const LONGEST_CHARSET_CODE: usize = 15;

/// The most characters of a non-CS declaration's first term that are kept:
/// the longest code and a small allowance for trailing spaces.
const FIRST_TERM_BOUND: usize = LONGEST_CHARSET_CODE + 4;

/// The first term of a declaration stored with a VR other than CS, read
/// through [`FIRST_TERM_BOUND`].
enum FirstTerm {
    /// The term's first characters, at most the bound. Every character past
    /// them was whitespace, which `from_code`'s `trim_end` removes, so this
    /// resolves as the whole term would.
    Kept(String),
    /// The term has a character other than whitespace past the bound. Then
    /// the whole term, trimmed, is longer than any code, so it is
    /// unrecognised and not empty.
    TooLong,
}

/// Reads one first term from its characters up to the first backslash,
/// keeping at most [`FIRST_TERM_BOUND`] of them and only scanning the rest,
/// so a long value is never copied whole.
fn bounded_first_term(chars: impl Iterator<Item = char>) -> FirstTerm {
    let mut kept = String::new();
    let mut taken = 0_usize;
    for ch in chars.take_while(|ch| *ch != '\\') {
        if taken < FIRST_TERM_BOUND {
            kept.push(ch);
            taken += 1;
        } else if !ch.is_whitespace() {
            return FirstTerm::TooLong;
        }
    }
    FirstTerm::Kept(kept)
}

/// The first term of a declaration stored with a VR other than CS, read as
/// the decoder would read it if it were CS: the stored bytes split at the
/// first backslash, decoded under the default repertoire, which dicom-rs
/// decodes as ISO 8859-1. A string value of LO or UT is already decoded, and
/// it reads the same under every set for bytes 0x00 to 0x7F other than ESC.
/// A non-ASCII byte, or an escape under ISO_IR 87, can make the LO reading
/// and the CS reading differ, but only between silence and an unrecognised
/// term, and either way the declaration is not applied. The read is bounded
/// for every arm. None when the value is neither text nor bytes, so no first
/// term can be read.
fn first_term_as_cs(primitive: &PrimitiveValue) -> Option<FirstTerm> {
    match primitive {
        PrimitiveValue::Str(value) => Some(bounded_first_term(value.chars())),
        PrimitiveValue::Strs(values) => {
            let first = values.first().map_or("", String::as_str);
            Some(bounded_first_term(first.chars()))
        }
        PrimitiveValue::U8(stored) => Some(bounded_first_term(
            stored.iter().map(|byte| char::from(*byte)),
        )),
        _ => None,
    }
}

/// The fixed sentences of the notices for one Specific Character Set
/// declaration, in walk order, against the character set dicom-rs has in
/// force before it, which this updates as the decoder does.
///
/// The decoder applies the element only when its VR is CS. It passes the
/// stored first term to `SpecificCharacterSet::from_code` with trailing
/// whitespace alone trimmed, so a NUL pad or a leading space makes a known
/// code unknown, and for an unknown or empty first term it keeps the set in
/// force. It applies only the first term of a multi-valued declaration. It
/// sets the codec once and does not restore it at the end of a sequence
/// item, so a nested declaration, which PS3.5 6.1 scopes to its item,
/// decodes every element read after it. A declaration gets a notice for
/// each way it is not applied as declared, and a nested one that changes the
/// set in force gets a notice saying it outlives its item. An empty first
/// term, a zero-length value included, is silent, because the decoder then
/// keeps the set in force, which for ASCII content decodes the same. PS3.5
/// 6.1.2.5.3 makes the default repertoire active when value 1 is missing,
/// so it sets the repertoire to the default and leaves the set in force.
///
/// A declaration stored with another VR is not applied. It gets its notice
/// only when its first term, read as CS would be, names a set other than
/// the one in force or is unrecognised and not empty, because otherwise the
/// decoder reads the same text either way.
///
/// PS3.3 C.12.1.1.2 gives a top-level declaration the whole data set, but the
/// decoder reads the elements before it, the directory records of a
/// DICOMDIR that also carries a top-level declaration among them, under the
/// set in force at each. `read_under` holds those sets, recorded only for
/// text another set could decode differently, so an applied top-level
/// declaration that differs from one of them gets a notice saying earlier
/// text was decoded under the earlier set.
fn charset_notices(
    element: &InMemElement<StandardDataDictionary>,
    depth: u32,
    in_force: &mut SpecificCharacterSet,
    repertoire: &mut Repertoire,
    read_under: &[SpecificCharacterSet],
) -> Vec<String> {
    let DicomValue::Primitive(primitive) = element.value() else {
        return Vec::new();
    };
    // Checked before the value is read as text, because a declaration stored
    // as UN reaches the walk as bytes, and the decoder applies neither.
    if element.vr() != VR::CS {
        let changes = match primitive {
            PrimitiveValue::Empty => false,
            other => match first_term_as_cs(other) {
                Some(FirstTerm::TooLong) => true,
                Some(FirstTerm::Kept(first)) if first.trim_end().is_empty() => false,
                Some(FirstTerm::Kept(first)) => {
                    SpecificCharacterSet::from_code(&first).is_none_or(|set| set != *in_force)
                }
                None => other.multiplicity() > 0,
            },
        };
        return if changes {
            vec!["the character set is not stored as CS, so it is not applied".to_owned()]
        } else {
            Vec::new()
        };
    }
    let terms: Vec<&str> = match primitive {
        PrimitiveValue::Str(value) => vec![value.as_str()],
        PrimitiveValue::Strs(values) => values.iter().map(String::as_str).collect(),
        PrimitiveValue::Empty => Vec::new(),
        _ => return Vec::new(),
    };
    let first = terms.first().copied().unwrap_or("");
    let first_empty = first.trim_end().is_empty();
    if first_empty {
        *repertoire = Repertoire::Default;
    }
    let mut notices = Vec::new();
    let applied = if first_empty {
        None
    } else {
        SpecificCharacterSet::from_code(first)
    };
    if !first_empty && applied.is_none() {
        notices.push("the declared character set is not recognised".to_owned());
        return notices;
    }
    let later: Vec<&str> = terms
        .iter()
        .skip(1)
        .map(|term| term.trim_matches([' ', '\u{0}']))
        .filter(|term| !term.is_empty())
        .collect();
    if !later.is_empty() {
        notices.push(if later.iter().any(|term| term.starts_with("ISO 2022")) {
            "code extensions not applied".to_owned()
        } else {
            "only the first character set term is applied".to_owned()
        });
    }
    if let Some(set) = applied {
        if depth > 0 && set != *in_force {
            notices.push(
                "this character set also decodes every later element, outside its item".to_owned(),
            );
        }
        if depth == 0 && read_under.iter().any(|earlier| *earlier != set) {
            notices.push(
                "text read before this declaration was decoded under the earlier character set"
                    .to_owned(),
            );
        }
        // The item loop in `walk_element` restores the enclosing repertoire
        // at the item's end when the set in force is unchanged.
        *repertoire = Repertoire::of(&set, first);
        *in_force = set;
    }
    notices
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F-249 slice 3 review S2. The counting pass counts the UTF-8 bytes the
    /// `String` writer grows by, through both of its methods, for one-byte
    /// and multi-byte text alike. Every non-ASCII character reaches the
    /// writer through `push` today, so `push_str` is pinned here directly.
    #[test]
    fn the_counting_pass_counts_utf8_bytes_through_both_methods() {
        let mut sizing = ByteCount(0);
        let mut written = String::new();
        for out in [&mut sizing as &mut dyn JsonOut, &mut written] {
            out.push_str("Öhrström^Sven");
            out.push('\u{85}');
            out.push('"');
            out.push_str("\\u0001");
        }
        assert_eq!(sizing.0, written.len());
        assert_eq!(sizing.0, 24);
    }

    /// Review S5, PS3.5 6.4. UT, UR, LT and ST hold one value, and a
    /// backslash inside one is a character of it. dicom-rs always reads them
    /// as one string, so only a constructed two-part value reaches the rule.
    #[test]
    fn the_single_value_text_vrs_are_vm_1_even_split() {
        for vr in [VR::UT, VR::UR, VR::LT, VR::ST] {
            let split = PrimitiveValue::Strs(vec!["AB".to_owned(), "CD".to_owned()].into());
            assert_eq!(primitive_vm(vr, &split), 1, "{vr:?}");
        }
        let split = PrimitiveValue::Strs(vec!["AB".to_owned(), "CD".to_owned()].into());
        assert_eq!(
            primitive_vm(VR::LO, &split),
            2,
            "a multi-valued VR still counts"
        );
    }

    #[test]
    fn vm_answers_zero_for_an_empty_ob() {
        // PS3.5 6.4. Zero length is VM 0, binary included.
        assert_eq!(primitive_vm(VR::OB, &PrimitiveValue::Empty), 0);
    }

    #[test]
    fn vm_answers_one_for_a_four_byte_ob() {
        // PS3.5 6.4. An OB holds one value. The byte count is not a count of
        // values.
        assert_eq!(
            primitive_vm(VR::OB, &PrimitiveValue::U8(vec![1, 2, 3, 4].into())),
            1
        );
    }

    #[test]
    fn vm_answers_one_for_a_two_word_ow() {
        // PS3.5 6.4. An OW holds one value, whatever its word count.
        assert_eq!(
            primitive_vm(VR::OW, &PrimitiveValue::U16(vec![1, 2].into())),
            1
        );
    }

    #[test]
    fn the_escaper_pins_the_control_spellings() {
        // The folder viewer's escaper ported byte for byte. U+0085 and
        // U+0008 are control characters and take the lowercase four-digit
        // form, so the local route's JSON bytes do not change.
        let mut out = String::new();
        json_string(&mut out, "\u{0085}\u{0008}");
        assert_eq!(out, "\"\\u0085\\u0008\"");
    }
}
