//! Recursive metadata row fixtures for F-249.
//!
//! Every expected row is hand-computed from the transcribed rules and cites
//! its section: value multiplicity from PS3.5 6.4 and 7.5, stored text from
//! PS3.5 6.2, private creators from PS3.5 7.8.1, the Specific Character Set
//! from PS3.5 6.1, and the row and depth caps from the plan's own caps. The
//! bytes are synthetic and carry no patient data. A single odd value length
//! cannot be parsed, because `parse_part10` uses `OddLengthStrategy::Fail`,
//! so every padded value here carries the PS3.5 pad and says so.

use dicom_core::header::DataElement;
use dicom_core::{DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject, StandardDataDictionary};
use ocelli_dicom::{
    MAX_HEADER_ROWS, MetadataRow, PixelValueLengths, RecordedPixel, RowKind, metadata_rows,
    metadata_rows_json, metadata_rows_json_parsed, metadata_rows_json_parsed_with_pixel_lengths,
    metadata_rows_json_parsed_with_recorded_order, metadata_rows_json_with_pixel_lengths,
    metadata_rows_parsed, metadata_rows_parsed_with_pixel_lengths,
    metadata_rows_with_pixel_lengths, parse_part10,
};

const EXPLICIT_VR_LE_PADDED: &[u8] = b"1.2.840.10008.1.2.1\0";
const SOP_CLASS_UID: &[u8] = b"1.2.840.10008.5.1.4.1.1.7\0";
const SOP_INSTANCE_UID: &[u8] = b"2.25.1";
const IMPLEMENTATION_UID: &[u8] = b"2.25.2";

/// "Öhrström^Sven" in UTF-8, 15 bytes, plus the one 0x20 pad the even-length
/// rule requires.
const UTF8_PN: &[u8] = &[
    0xc3, 0x96, 0x68, 0x72, 0x73, 0x74, 0x72, 0xc3, 0xb6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e, 0x20,
];
/// The name `UTF8_PN` spells, as an ISO_IR 192 decode shows it, pad trimmed
/// per PS3.5 6.2.
const PERSON_NAME: &str = "Öhrström^Sven";
/// `UTF8_PN` decoded one byte per character, which is ISO 8859-1, the
/// ISO_IR 100 of PS3.3 C.12.1.1.2. dicom-rs decodes the default repertoire
/// the same way (dicom-encoding 0.10.0 `text.rs` lines 381 to 387). C3 is
/// U+00C3, 96 is the C1 control U+0096 and B6 is U+00B6.
const UTF8_AS_LATIN1: &str = "\u{c3}\u{96}hrstr\u{c3}\u{b6}m^Sven";
/// Content Creator's Name (0070,0084), a PN whose tag sorts after the
/// (0040,A730) sequences below, so it is read after their items.
const CONTENT_CREATOR_NAME: (u16, u16) = (0x0070, 0x0084);

fn fixture_u16(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn fixture_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn explicit_element(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&fixture_u16(value.len()).to_le_bytes());
    bytes.extend_from_slice(value);
    bytes
}

fn long_explicit_element(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&fixture_u32(value.len()).to_le_bytes());
    bytes.extend_from_slice(value);
    bytes
}

fn item(value: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xfffe_u16.to_le_bytes());
    bytes.extend_from_slice(&0xe000_u16.to_le_bytes());
    bytes.extend_from_slice(&fixture_u32(value.len()).to_le_bytes());
    bytes.extend_from_slice(value);
    bytes
}

fn file_meta(transfer_syntax: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(long_explicit_element((0x0002, 0x0001), *b"OB", &[0, 1]));
    body.extend(explicit_element((0x0002, 0x0002), *b"UI", SOP_CLASS_UID));
    body.extend(explicit_element((0x0002, 0x0003), *b"UI", SOP_INSTANCE_UID));
    body.extend(explicit_element((0x0002, 0x0010), *b"UI", transfer_syntax));
    body.extend(explicit_element(
        (0x0002, 0x0012),
        *b"UI",
        IMPLEMENTATION_UID,
    ));

    let mut meta = explicit_element(
        (0x0002, 0x0000),
        *b"UL",
        &fixture_u32(body.len()).to_le_bytes(),
    );
    meta.extend(body);
    meta
}

fn part10(data_set: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta(EXPLICIT_VR_LE_PADDED));
    bytes.extend_from_slice(data_set);
    bytes
}

fn parsed(data_set: &[u8]) -> ocelli_dicom::ParsedDicom {
    let parsed = parse_part10(&part10(data_set));
    assert!(parsed.is_ok(), "the independently encoded fixture parses");
    parsed.unwrap_or_else(|_| unreachable!("asserted immediately above"))
}

fn rows_of(parsed: &ocelli_dicom::ParsedDicom) -> Vec<MetadataRow> {
    metadata_rows(parsed.object())
}

fn row_at<'a>(rows: &'a [MetadataRow], path: &str) -> &'a MetadataRow {
    let found = rows.iter().find(|row| row.tag == path);
    assert!(found.is_some(), "no row at {path}");
    let Some(row) = found else {
        unreachable!("asserted immediately above")
    };
    row
}

/// AC1. A synthetic Part 10 file with a two-level sequence lists every
/// element: the section row first, the file meta rows, top-level rows at
/// depth 0, item children at `(gggg,eeee)[0].(gggg,eeee)` with 0-based
/// ordinals, Pixel Data as a byte count row, and a kind on every row.
#[test]
fn a_two_level_sequence_lists_every_element() {
    let sequence = item(&explicit_element(
        (0x0008, 0x1150),
        *b"UI",
        b"1.2.840.10008.5.1.4.1.1.7\0",
    ));
    let mut data = explicit_element((0x0008, 0x0016), *b"UI", b"1.2.840.10008.5.1.4.1.1.7\0");
    data.extend(long_explicit_element((0x0008, 0x1140), *b"SQ", &sequence));
    // Native Pixel Data, 2 bytes. PS3.5 7.1: OB takes the long form.
    data.extend(long_explicit_element(
        (0x7FE0, 0x0010),
        *b"OB",
        &[0x50, 0x50],
    ));

    let parsed = parsed(&data);
    let m = parsed.object().meta().to_element_iter().count();
    let rows = rows_of(&parsed);

    // One section row first, then the file meta rows, then the data set.
    assert_eq!(rows.len(), 1 + m + 4);
    let section = rows.first().unwrap_or_else(|| unreachable!("rows above"));
    assert_eq!(section.kind, RowKind::Section);
    assert_eq!(section.tag, "");
    assert_eq!(section.vr, "");
    assert_eq!(section.value, "File Meta Information");
    assert_eq!(section.vm, None);
    assert_eq!(section.depth, 0);

    // PS3.5 6.4: an OB holds one value, so VM 1. PS3.5 6.2: binary values
    // are decimal Display joined with a backslash, so 00 01 spells "0\1".
    let version = row_at(&rows, "(0002,0001)");
    assert_eq!(version.kind, RowKind::Element);
    assert_eq!(version.vr, "OB");
    assert_eq!(version.keyword, "FileMetaInformationVersion");
    assert_eq!(version.value, r"0\1");
    assert_eq!(version.vm, Some(1));
    assert_eq!(version.depth, 0);
    assert!(!version.clipped && !version.bulk);

    // PS3.5 6.2: the one trailing NUL pad of a UI value is not part of the
    // value, so the stored spelling ends at the last digit.
    let syntax = row_at(&rows, "(0002,0010)");
    assert_eq!(syntax.keyword, "TransferSyntaxUID");
    assert_eq!(syntax.value, "1.2.840.10008.1.2.1");
    assert_eq!(syntax.vm, Some(1));

    let sop_class = row_at(&rows, "(0008,0016)");
    assert_eq!(sop_class.keyword, "SOPClassUID");
    assert_eq!(sop_class.vm, Some(1));
    assert_eq!(sop_class.depth, 0);

    // PS3.5 7.5: the value is one sequence, and the row's value text counts
    // the items.
    let sequence_row = row_at(&rows, "(0008,1140)");
    assert_eq!(sequence_row.vr, "SQ");
    assert_eq!(sequence_row.value, "1 items");
    assert_eq!(sequence_row.vm, Some(1));
    assert_eq!(sequence_row.depth, 0);

    // The item child carries the 0-based ordinal in its path, its own VR,
    // keyword and VM, and sits one level deeper.
    let nested = row_at(&rows, "(0008,1140)[0].(0008,1150)");
    assert_eq!(nested.vr, "UI");
    assert_eq!(nested.keyword, "ReferencedSOPClassUID");
    assert_eq!(nested.value, "1.2.840.10008.5.1.4.1.1.7");
    assert_eq!(nested.vm, Some(1));
    assert_eq!(nested.depth, 1);

    // Pixel Data is a byte-count row, never bytes, and it is bulk with the
    // binary VR's VM 1.
    let pixel = row_at(&rows, "(7FE0,0010)");
    assert_eq!(pixel.vr, "OB");
    assert_eq!(pixel.value, "2 bytes");
    assert!(pixel.bulk && !pixel.clipped);
    assert_eq!(pixel.vm, Some(1));

    // A kind on every row: this file has only the section and element kinds.
    assert!(
        rows.iter()
            .all(|row| { matches!(row.kind, RowKind::Section | RowKind::Element) })
    );
    assert_eq!(
        rows.iter()
            .filter(|row| row.kind == RowKind::Section)
            .count(),
        1
    );
}

/// AC2, the per-VR VM table and the text rules, asserted per row.
#[test]
fn vm_and_text_rows_follow_the_per_vr_table() {
    let mut data = explicit_element((0x0028, 0x0030), *b"DS", b"0.5\\1.25");
    // OB is a long-form VR per PS3.5 7.1. Four bytes, [1, 2, 3, 4].
    data.extend(long_explicit_element(
        (0x0042, 0x0011),
        *b"OB",
        &[1, 2, 3, 4],
    ));
    // OW is long form. Four bytes, two words [1, 2].
    data.extend(long_explicit_element(
        (0x6000, 0x3000),
        *b"OW",
        &[1, 0, 2, 0],
    ));
    // OF is long form. Eight bytes, two floats [1.0, 2.0].
    let mut of_bytes = Vec::new();
    of_bytes.extend_from_slice(&1.0_f32.to_le_bytes());
    of_bytes.extend_from_slice(&2.0_f32.to_le_bytes());
    data.extend(long_explicit_element((0x0028, 0x1401), *b"OF", &of_bytes));
    // LT with a backslash. PS3.5 6.4: LT is one value, so the backslash is a
    // character of it and not a separator. Six bytes with the pad.
    data.extend(explicit_element((0x0040, 0xA160), *b"LT", b"AB\\CD "));
    // AT through Tag's Display, PS3.5 6.2. Four bytes, one tag.
    data.extend(explicit_element(
        (0x0028, 0x0009),
        *b"AT",
        &[0x18, 0x00, 0x62, 0x10],
    ));
    // A two-item SQ and a zero-item SQ, both defined length.
    let mut two_items = item(&[]);
    two_items.extend(item(&[]));
    data.extend(long_explicit_element((0x0008, 0x1140), *b"SQ", &two_items));
    data.extend(long_explicit_element((0x0040, 0xA730), *b"SQ", &[]));
    // A present-empty PN and a present-empty OB, and a pad-only PN.
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", b""));
    data.extend(long_explicit_element((0x1000, 0x0010), *b"OB", b""));
    data.extend(explicit_element((0x0010, 0x0020), *b"PN", b"  "));
    // A UN element over the bulk cap, long form.
    data.extend(long_explicit_element((0x2050, 0x0020), *b"UN", &[7_u8; 66]));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    // PS3.5 6.4: DS is not a single-value VR, so VM is the multiplicity, 2.
    // PS3.5 6.2: the stored spelling survives, joined with the backslash.
    let ds = row_at(&rows, "(0028,0030)");
    assert_eq!(ds.vr, "DS");
    assert_eq!(ds.keyword, "PixelSpacing");
    assert_eq!(ds.value, r"0.5\1.25");
    assert_eq!(ds.vm, Some(2));

    // PS3.5 6.4: an OB of 4 bytes is one value, VM 1, and PS3.5 6.2 spells
    // it as the decimal Display list "1\2\3\4", not a byte note at 4 bytes.
    let ob = row_at(&rows, "(0042,0011)");
    assert_eq!(ob.vr, "OB");
    assert_eq!(ob.value, r"1\2\3\4");
    assert_eq!(ob.vm, Some(1));
    assert!(!ob.bulk);

    // PS3.5 6.4: an OW of 4 bytes is one value. The word count is not the
    // VM, and the text is the decimal word list.
    let ow = row_at(&rows, "(6000,3000)");
    assert_eq!(ow.value, r"1\2");
    assert_eq!(ow.vm, Some(1));
    assert!(!ow.bulk);

    // PS3.5 6.4: an OF of 8 bytes is one value, VM 1.
    let of = row_at(&rows, "(0028,1401)");
    assert_eq!(of.value, r"1\2");
    assert_eq!(of.vm, Some(1));

    // PS3.5 6.4: an LT value is one value, VM 1. The backslash is in the
    // text, per PS3.5 6.2's stored spelling.
    let lt = row_at(&rows, "(0040,A160)");
    assert_eq!(lt.value, r"AB\CD");
    assert_eq!(lt.vm, Some(1));

    // PS3.5 6.2: an AT value renders through Tag's Display as (GGGG,EEEE).
    let at = row_at(&rows, "(0028,0009)");
    assert_eq!(at.vr, "AT");
    assert_eq!(at.value, "(0018,1062)");
    assert_eq!(at.vm, Some(1));

    // PS3.5 7.5: a two-item SQ is VM 1 and reads "2 items".
    let two = row_at(&rows, "(0008,1140)");
    assert_eq!(two.value, "2 items");
    assert_eq!(two.vm, Some(1));

    // PS3.5 6.4 and 7.5: an SQ with no items has zero length, VM 0.
    let none = row_at(&rows, "(0040,A730)");
    assert_eq!(none.value, "0 items");
    assert_eq!(none.vm, Some(0));

    // PS3.5 6.4: a present-empty PN is a row with VM 0 and an empty value.
    // It is present, so it has a row, unlike an absent element.
    let empty_pn = row_at(&rows, "(0010,0010)");
    assert_eq!(empty_pn.keyword, "PatientName");
    assert_eq!(empty_pn.value, "");
    assert_eq!(empty_pn.vm, Some(0));

    // PS3.5 6.4: a present-empty OB is VM 0, binary included.
    let empty_ob = row_at(&rows, "(1000,0010)");
    assert_eq!(empty_ob.value, "");
    assert_eq!(empty_ob.vm, Some(0));
    assert!(!empty_ob.bulk);

    // PS3.5 6.2: the pad is not part of the value, so a pad-only PN shows an
    // empty text while the present value keeps VM 1.
    let pad_only = row_at(&rows, "(0010,0020)");
    assert_eq!(pad_only.value, "");
    assert_eq!(pad_only.vm, Some(1));

    // The bulk rule: a UN over 64 bytes reads as a byte note, bulk, VM 1.
    let un = row_at(&rows, "(2050,0020)");
    assert_eq!(un.vr, "UN");
    assert_eq!(un.value, "66 bytes");
    assert!(un.bulk);
    assert_eq!(un.vm, Some(1));

    // An absent element yields no row.
    assert!(!rows.iter().any(|row| row.tag == "(0010,0030)"));
}

/// AC2, the private creator rows of PS3.5 7.8.1.
#[test]
fn private_creators_follow_ps35_7_8_1() {
    // PS3.5 7.1: the data set's elements are in ascending tag order.
    let mut data = explicit_element((0x0001, 0x0010), *b"LO", b"A ");
    data.extend(explicit_element((0x0007, 0x0010), *b"LO", b"B "));
    data.extend(explicit_element((0x0009, 0x0001), *b"LO", b"X "));
    data.extend(explicit_element((0x0009, 0x0110), *b"LO", b"Y "));
    // PS3.5 7.1.1: every value has an even length, so the creator strings
    // are four bytes with no pad.
    data.extend(explicit_element((0x0011, 0x0010), *b"LO", b"ACME"));
    data.extend(explicit_element((0x0011, 0x1001), *b"LO", b"PAYLOAD "));
    data.extend(explicit_element((0x6001, 0x0010), *b"LO", b"OVER"));
    data.extend(explicit_element((0x6001, 0x1010), *b"LO", b"ODATA "));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    // A creator (gggg,00xx) with xx in 10-FF reserves its block. The element
    // is named PrivateCreator, carries the creator string as its value, and
    // is never named from the dictionary.
    let creator = row_at(&rows, "(0011,0010)");
    assert_eq!(creator.keyword, "PrivateCreator");
    assert_eq!(creator.value, "ACME");
    assert_eq!(creator.creator, "ACME");
    assert_eq!(creator.vm, Some(1));

    // PS3.5 7.8.1: the block (0011,10xx) belongs to (0011,0010), so the
    // payload's creator is ACME and its keyword is empty. The dictionary is
    // never consulted for an odd group, so no keyword is invented.
    let payload = row_at(&rows, "(0011,1001)");
    assert_eq!(payload.keyword, "");
    assert_eq!(payload.creator, "ACME");
    assert_eq!(payload.value, "PAYLOAD");

    // The repeating-group lookup would name (6001,0010) OverlayRows, which
    // is exactly the wrong implementation. The walker never consults the
    // dictionary for an odd group.
    let overlay_creator = row_at(&rows, "(6001,0010)");
    assert_eq!(overlay_creator.keyword, "PrivateCreator");
    assert_ne!(overlay_creator.keyword, "OverlayRows");
    assert_eq!(overlay_creator.value, "OVER");
    assert_eq!(overlay_creator.creator, "OVER");

    let overlay_payload = row_at(&rows, "(6001,1010)");
    assert_eq!(overlay_payload.keyword, "");
    assert_eq!(overlay_payload.creator, "OVER");

    // PS3.5 7.8.1: a block byte of 0x00 to 0x0F has no creator element, so
    // the creator is empty however many neighbours the group holds.
    let block_zero = row_at(&rows, "(0009,0110)");
    assert_eq!(block_zero.keyword, "");
    assert_eq!(block_zero.creator, "");

    // Groups 0001, 0003, 0005, 0007 and FFFF are not private groups, so
    // neither element receives PrivateCreator and no creator machinery
    // applies.
    let group_one = row_at(&rows, "(0001,0010)");
    assert_ne!(group_one.keyword, "PrivateCreator");
    assert_eq!(group_one.keyword, "");
    assert_eq!(group_one.creator, "");

    let group_seven = row_at(&rows, "(0007,0010)");
    assert_ne!(group_seven.keyword, "PrivateCreator");
    assert_eq!(group_seven.creator, "");
}

/// AC3. The value cap clips while formatting, the trim happens before the
/// count, and the bulk boundary sits at 64 bytes.
#[test]
fn clip_boundaries_follow_the_caps() {
    // 1024 characters, even, no pad: no suffix, not clipped.
    let mut data = explicit_element((0x0040, 0xA160), *b"LT", &vec![b'a'; 1024]);
    // 1025 characters plus one 0x20 pad, 1026 encoded bytes: clipped, the
    // suffix follows the kept characters.
    data.extend(explicit_element((0x1000, 0x0010), *b"LT", &{
        let mut value = vec![b'b'; 1025];
        value.push(b' ');
        value
    }));
    // 1024 characters plus two trailing pad spaces, 1026 encoded bytes: the
    // trim happens before the count, so no suffix.
    data.extend(explicit_element((0x1000, 0x0011), *b"LT", &{
        let mut value = vec![b'c'; 1024];
        value.push(b' ');
        value.push(b' ');
        value
    }));
    // An FD value whose items join past the cap, long form, 4800 bytes.
    let mut doubles = Vec::new();
    for _ in 0..600 {
        doubles.extend_from_slice(&1.5_f64.to_le_bytes());
    }
    data.extend(explicit_element((0x1000, 0x0012), *b"FD", &doubles));
    // A 64-byte OB carries no byte note, a 66-byte OB reads "66 bytes".
    data.extend(long_explicit_element(
        (0x1000, 0x0013),
        *b"OB",
        &(1..=64_u8).collect::<Vec<u8>>(),
    ));
    data.extend(long_explicit_element((0x1000, 0x0014), *b"OB", &[9_u8; 66]));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    // PS3.5 6.2 and the value cap: 1024 characters are kept whole.
    let at_cap = row_at(&rows, "(0040,A160)");
    assert_eq!(at_cap.value, "a".repeat(1024));
    assert!(!at_cap.clipped);

    // 1025 characters pass the cap, so the row keeps 1024 characters and
    // appends the suffix.
    let over_cap = row_at(&rows, "(1000,0010)");
    assert_eq!(
        over_cap.value,
        format!("{}{}", "b".repeat(1024), " [truncated]")
    );
    assert!(over_cap.clipped);

    // The pad is trimmed before the count, so 1024 characters plus two pads
    // carry no suffix.
    let padded_at_cap = row_at(&rows, "(1000,0011)");
    assert_eq!(padded_at_cap.value, "c".repeat(1024));
    assert!(!padded_at_cap.clipped);

    // The FD items join past the cap. The kept prefix is the joined text's
    // first 1024 characters, which is "1.5\" 256 times, because 1024 is
    // 4 times 256 and each item contributes "1.5" plus one separator.
    let fd = row_at(&rows, "(1000,0012)");
    assert_eq!(
        fd.value,
        format!("{}{}", "1.5\\".repeat(256), " [truncated]")
    );
    assert!(fd.clipped);
    assert_eq!(fd.vm, Some(600));

    // PS3.5 6.4: an OB is one value, so 64 bytes of OB is VM 1 spelled as
    // the decimal list 1\2\...\64, and 64 bytes are at the bulk cap, not
    // over it, so the row is stored text and not a byte note.
    let at_bulk_cap = row_at(&rows, "(1000,0013)");
    let expected: Vec<String> = (1..=64_u8).map(|byte| byte.to_string()).collect();
    assert_eq!(at_bulk_cap.value, expected.join("\\"));
    assert!(!at_bulk_cap.bulk);
    assert_eq!(at_bulk_cap.vm, Some(1));

    let over_bulk_cap = row_at(&rows, "(1000,0014)");
    assert_eq!(over_bulk_cap.value, "66 bytes");
    assert!(over_bulk_cap.bulk);
    assert_eq!(over_bulk_cap.vm, Some(1));
}

/// AC4. Deep trees walk in full to the parse's own depth limit, and the
/// depth cap leaves one visible marker row.
#[test]
fn deep_trees_walk_in_full_with_a_visible_depth_cap() -> Result<(), String> {
    // A synthetic SR-shaped tree ten levels deep walks in full with no
    // marker, per the derivation at parse.rs's MAX_SEQUENCE_DEPTH doc.
    let shallow = parsed(&nested_bytes(10));
    let rows = rows_of(&shallow);
    let leaf = rows
        .iter()
        .find(|row| row.kind == RowKind::Element && row.depth == 10);
    assert!(leaf.is_some(), "the depth 10 leaf was dropped: {rows:?}");
    assert!(
        !rows.iter().any(|row| row.kind == RowKind::DepthCap),
        "a ten-level tree showed a depth marker"
    );
    // Exactly 64 open sequences parse, because the parse admits 64, and the
    // walk shows no marker: the leaf sits at depth 64 and is walked.
    let at_limit = parsed(&nested_bytes(64));
    let rows = rows_of(&at_limit);
    let leaf = rows
        .iter()
        .find(|row| row.kind == RowKind::Element && row.depth == 64);
    assert!(leaf.is_some(), "the depth 64 leaf was dropped");
    let leaf = leaf.unwrap_or_else(|| unreachable!("asserted immediately above"));
    assert_eq!(leaf.tag.matches("[0].").count(), 64);
    assert!(!rows.iter().any(|row| row.kind == RowKind::DepthCap));

    // An object nested deeper than the depth cap, built directly because a
    // parse refuses it, is followed at its deepest walked element by one
    // depth-cap marker whose tag is that element's path. An SQ at depth 64
    // carries an item, so the marker path has exactly 64 [0]. segments.
    let too_deep = nested_object(65);
    let object = too_deep
        .with_meta(FileMetaTableBuilder::new().transfer_syntax("1.2.840.10008.1.2.1"))
        .map_err(|_| "the synthetic meta table builds".to_owned())?;
    let rows = metadata_rows(&object);
    let markers: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::DepthCap)
        .collect();
    assert_eq!(markers.len(), 1, "one depth marker, got {markers:?}");
    let marker = markers.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(marker.value, "deeper elements omitted");
    assert_eq!(marker.vm, None);
    assert_eq!(marker.vr, "");
    assert_eq!(marker.depth, 64);
    assert_eq!(marker.tag.matches("[0].").count(), 64);
    assert!(marker.tag.ends_with("(0040,A730)"));
    // The dropped leaf at depth 65 has no row.
    assert!(!rows.iter().any(|row| row.depth == 65));
    Ok(())
}

fn nested_bytes(levels: usize) -> Vec<u8> {
    // Six bytes, even, so the value carries its own pad.
    let mut level = explicit_element((0x0008, 0x103E), *b"LO", b"LEAF  ");
    for _ in 0..levels {
        level = long_explicit_element((0x0040, 0xA730), *b"SQ", &item(&level));
    }
    level
}

fn nested_object(levels: usize) -> InMemDicomObject<StandardDataDictionary> {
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
    current
}

/// AC5. The row cap: 4096 rows with no marker at one element short, and the
/// marker as row 4097, emitted once, one element later. M is counted from
/// `FileMetaTable::to_element_iter`, never hard-coded.
#[test]
fn the_row_cap_marker_is_row_4097_and_emitted_once() {
    let probe = parsed(&explicit_element(
        (0x0008, 0x0016),
        *b"UI",
        b"1.2.840.10008.5.1.4.1.1.7\0",
    ));
    let m = probe.object().meta().to_element_iter().count();

    let count_rows = |extra: usize| {
        let mut data = Vec::new();
        // Numbered from (0008,1001), clear of (0008,0005) Specific Character
        // Set, whose arbitrary value would add a notice row to the count.
        for index in 1..=extra {
            data.extend(explicit_element(
                (0x0008, fixture_u16(0x1000 + index)),
                *b"LO",
                b"X ",
            ));
        }
        let parsed = parsed(&data);
        rows_of(&parsed)
    };

    // M meta rows, one section row and (4095 - M) data-set elements fill the
    // cap exactly, so 4096 rows and no marker.
    let rows = count_rows(MAX_HEADER_ROWS - 1 - m);
    assert_eq!(rows.len(), MAX_HEADER_ROWS);
    assert!(!rows.iter().any(|row| row.kind == RowKind::RowCap));
    let last = rows.last().unwrap_or_else(|| unreachable!("rows above"));
    assert_eq!(last.kind, RowKind::Element);

    // One more element: 4096 rows plus the row-cap marker as row 4097.
    let rows = count_rows(MAX_HEADER_ROWS - m);
    assert_eq!(rows.len(), MAX_HEADER_ROWS + 1);
    let markers: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::RowCap)
        .collect();
    assert_eq!(markers.len(), 1, "the marker is emitted once");
    let marker = markers.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(marker.tag, "");
    assert_eq!(marker.vr, "");
    assert_eq!(marker.value, "further elements omitted");
    assert_eq!(marker.vm, None);
    // The marker is the final row.
    let last = rows.last().unwrap_or_else(|| unreachable!("rows above"));
    assert_eq!(last.kind, RowKind::RowCap);
}

/// AC15. The character-set fixtures of PS3.5 6.1.2, with the stored bytes
/// hand-computed and the trailing 0x20 pad the parse requires.
#[test]
fn character_set_192_decodes_the_stored_text() {
    // "Öhrström^Sven" in UTF-8 is 15 bytes, plus the one 0x20 pad the
    // even-length rule and `OddLengthStrategy::Fail` require: 16 bytes.
    let utf8: &[u8] = &[
        0xc3, 0x96, 0x68, 0x72, 0x73, 0x74, 0x72, 0xc3, 0xb6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e,
        0x20,
    ];
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", utf8));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    // PS3.5 6.1.2: ISO_IR 192 is UTF-8, and PS3.5 6.2 trims the one pad, so
    // the displayed text is the person name.
    let pn = row_at(&rows, "(0010,0010)");
    assert_eq!(pn.value, "Öhrström^Sven");
    assert_eq!(pn.vm, Some(1));
    // A single applied set produces no notice row.
    assert!(!rows.iter().any(|row| row.kind == RowKind::Notice));
}

#[test]
fn character_set_100_decodes_the_stored_text() {
    // "Öhrström^Sven" in ISO 8859-1 is 13 bytes, plus the pad: 14 bytes.
    let latin1: &[u8] = &[
        0xd6, 0x68, 0x72, 0x73, 0x74, 0x72, 0xf6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e, 0x20,
    ];
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", latin1));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    // PS3.5 6.1.2: ISO_IR 100 is ISO 8859-1, decoded to the same text.
    let pn = row_at(&rows, "(0010,0010)");
    assert_eq!(pn.value, "Öhrström^Sven");
    assert!(!rows.iter().any(|row| row.kind == RowKind::Notice));
}

/// AC15. The three notice triggers each produce one notice row with its own
/// fixed sentence and no echoed value, and the applied single-term cases
/// produce none.
#[test]
fn unapplied_character_sets_emit_notice_rows() {
    // Each declaration is followed by the UTF-8 person name, so the row also
    // shows what the decoder did with the declaration.
    let notice_of = |declared: &[u8]| {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", declared);
        data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
        let parsed = parsed(&data);
        rows_of(&parsed)
    };

    // Multi-term, no ISO 2022 term: only the first term is applied, so the
    // UTF-8 name is decoded under ISO_IR 100, not ISO_IR 192.
    // Review pass 8, S1: the name's byte 96 is C1, outside ISO_IR 100's
    // G1 0xA0 to 0xFF (PS3.3 C.12.1.1.2), so the name gets its own notice.
    let rows = notice_of(b"ISO_IR 100\\ISO_IR 192 ");
    assert_eq!(row_at(&rows, "(0010,0010)").value, UTF8_AS_LATIN1);
    let notice: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notice.len(), 2, "one notice for the multi-term set");
    assert_eq!(
        notice
            .get(1)
            .map(|row| (row.tag.as_str(), row.value.as_str())),
        Some(("(0010,0010)", OUTSIDE_REPERTOIRE))
    );
    let row = notice.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(row.tag, "(0008,0005)");
    assert_eq!(row.value, "only the first character set term is applied");
    assert_eq!(row.vm, None);
    assert_eq!(row.vr, "");
    assert_eq!(row.depth, 0);
    // The declared value is not echoed.
    assert!(!row.value.contains("ISO_IR"));

    // A term other than the first beginning with ISO 2022 is the code
    // extension class, with its own fixed sentence. Review pass 8, S1: the
    // name's C1 byte 96 is outside ISO_IR 100 again.
    let rows = notice_of(b"ISO_IR 100\\ISO 2022 IR 100");
    assert_eq!(row_at(&rows, "(0010,0010)").value, UTF8_AS_LATIN1);
    let notice: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notice.len(), 2);
    let row = notice.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(row.value, "code extensions not applied");

    // A non-empty unknown first term is the unknown class, and the decoder
    // keeps the default repertoire, which it decodes as ISO 8859-1. Review
    // pass 8, S1: the default repertoire has no byte above 0x7F (PS3.5
    // 6.1.2.1), so the name gets its own notice.
    let rows = notice_of(b"ISO_IR 999");
    assert_eq!(row_at(&rows, "(0010,0010)").value, UTF8_AS_LATIN1);
    let notice: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notice.len(), 2);
    let row = notice.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(row.value, "the declared character set is not recognised");

    // A single applied set, a single-term ISO 2022 code that dicom-rs
    // resolves, and an empty first term each produce no notice of their
    // own. Review pass 8, S1: under the last two the UTF-8 name is read
    // under ISO_IR 100 or the default, which its bytes 96 and C3 are
    // outside (PS3.3 C.12.1.1.2, PS3.5 6.1.2.1), so the name gets one.
    for (applied, shown, name_named) in [
        (b"ISO_IR 192" as &[u8], PERSON_NAME, false),
        (b"ISO 2022 IR 100 ", UTF8_AS_LATIN1, true),
        (b"", UTF8_AS_LATIN1, true),
    ] {
        let rows = notice_of(applied);
        let notices: Vec<(String, String)> = rows
            .iter()
            .filter(|row| row.kind == RowKind::Notice)
            .map(|row| (row.tag.clone(), row.value.clone()))
            .collect();
        let expected = if name_named {
            vec![outside("(0010,0010)")]
        } else {
            Vec::new()
        };
        assert_eq!(notices, expected, "{applied:?}");
        assert_eq!(row_at(&rows, "(0010,0010)").value, shown, "{applied:?}");
    }
}

/// AC15. A notice inside an item is emitted at the nested path, immediately
/// after the declaration's own row.
#[test]
fn a_nested_character_set_notice_sits_at_the_nested_path() {
    // Inside an ISO_IR 192 instance the unknown nested term keeps ISO_IR 192
    // in force, so the item's own UTF-8 name after it decodes.
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let mut nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 999");
    nested.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    data.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&nested),
    ));

    let parsed = parsed(&data);
    let rows = rows_of(&parsed);
    assert_eq!(
        row_at(&rows, "(0040,A730)[0].(0010,0010)").value,
        PERSON_NAME
    );

    let declared = row_at(&rows, "(0040,A730)[0].(0008,0005)");
    assert_eq!(declared.vm, Some(1));
    let notice: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notice.len(), 1);
    let row = notice.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(row.tag, "(0040,A730)[0].(0008,0005)");
    assert_eq!(row.depth, 1);
    assert_eq!(row.value, "the declared character set is not recognised");
}

/// The row JSON keeps the original four keys first, in order, then the
/// additive keys, with `vm` as a number or null and `kind` as its string.
#[test]
fn the_row_json_keeps_the_key_order() {
    let data = explicit_element((0x0028, 0x0030), *b"DS", b"0.5\\1.25");
    let parsed = parsed(&data);
    let json = metadata_rows_json(parsed.object());

    // The section marker opens the array with vm null, and an element row
    // carries all ten keys in order.
    let expected_prefix = concat!(
        "[{\"tag\":\"\",\"vr\":\"\",\"name\":\"\",",
        "\"value\":\"File Meta Information\",\"vm\":null,\"depth\":0,",
        "\"creator\":\"\",\"clipped\":false,\"bulk\":false,\"kind\":\"section\"},"
    );
    assert!(
        json.starts_with(expected_prefix),
        "the row JSON lost the key order: {json}"
    );
    assert!(json.contains(
        "\"tag\":\"(0028,0030)\",\"vr\":\"DS\",\"name\":\"PixelSpacing\",\
         \"value\":\"0.5\\\\1.25\",\"vm\":2,\"depth\":0,\"creator\":\"\",\
         \"clipped\":false,\"bulk\":false,\"kind\":\"element\""
    ));
    assert!(json.ends_with(']'));
}

/// One token of the source check's lexer. Comments, char literals and
/// lifetimes are dropped, a string literal keeps its decoded text, and a
/// number lexes as an identifier, which no check below names.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Punct(char),
}

/// A small Rust lexer, enough for the format and `to_string` checks. Escapes
/// are decoded so a `\u{0}` in a literal is not read as a placeholder.
fn lex(source: &str) -> Vec<Tok> {
    let chars: Vec<char> = source.chars().collect();
    let at = |index: usize| chars.get(index).copied();
    let mut tokens = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && at(i + 1) == Some('/') {
            while at(i).is_some_and(|ch| ch != '\n') {
                i += 1;
            }
            continue;
        }
        if c == '/' && at(i + 1) == Some('*') {
            i += 2;
            while at(i).is_some() && !(at(i) == Some('*') && at(i + 1) == Some('/')) {
                i += 1;
            }
            i += 2;
            continue;
        }
        let raw_from = if c == 'r' && matches!(at(i + 1), Some('"' | '#')) {
            Some(i + 1)
        } else if c == 'b' && at(i + 1) == Some('r') && matches!(at(i + 2), Some('"' | '#')) {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = raw_from {
            let mut hashes = 0;
            while at(j) == Some('#') {
                hashes += 1;
                j += 1;
            }
            if at(j) == Some('"') {
                j += 1;
                let mut text = String::new();
                while let Some(ch) = at(j) {
                    if ch == '"' && (1..=hashes).all(|k| at(j + k) == Some('#')) {
                        j += 1 + hashes;
                        break;
                    }
                    text.push(ch);
                    j += 1;
                }
                tokens.push(Tok::Str(text));
                i = j;
                continue;
            }
        }
        if c == '"' || (c == 'b' && at(i + 1) == Some('"')) {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            let mut text = String::new();
            while let Some(ch) = at(j) {
                j += 1;
                if ch == '"' {
                    break;
                }
                if ch != '\\' {
                    text.push(ch);
                    continue;
                }
                let Some(next) = at(j) else { break };
                j += 1;
                match next {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    'r' => text.push('\r'),
                    '0' => text.push('\0'),
                    'x' => {
                        j += 2;
                        text.push('?');
                    }
                    'u' => {
                        while let Some(digit) = at(j) {
                            j += 1;
                            if digit == '}' {
                                break;
                            }
                        }
                        text.push('?');
                    }
                    '\n' => {
                        while at(j).is_some_and(char::is_whitespace) {
                            j += 1;
                        }
                    }
                    other => text.push(other),
                }
            }
            tokens.push(Tok::Str(text));
            i = j;
            continue;
        }
        if c == '\'' {
            if at(i + 1) == Some('\\') {
                let mut j = i + 3;
                while let Some(ch) = at(j) {
                    j += 1;
                    if ch == '\'' {
                        break;
                    }
                }
                i = j;
            } else if at(i + 2) == Some('\'') {
                i += 3;
            } else {
                i += 1;
            }
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            let mut word = String::new();
            while let Some(ch) = at(i).filter(|ch| ch.is_alphanumeric() || *ch == '_') {
                word.push(ch);
                i += 1;
            }
            tokens.push(Tok::Ident(word));
            continue;
        }
        tokens.push(Tok::Punct(c));
        i += 1;
    }
    tokens
}

/// The names a format placeholder may use, and so the names a `let` of the
/// same name must bind from an allowed initializer: path parts, tag parts,
/// counts, one item of a value, an escape code and a VR. None is a whole
/// value.
const FORMAT_NAMES: &[&str] = &[
    "prefix",
    "tag_label",
    "shown",
    "index",
    "group",
    "element",
    "count",
    "bytes",
    "total",
    "item",
    "code",
    "vr",
];

/// What an allowed name may be bound or assigned from, spelled as `render`
/// spells it.
const ALLOWED_INITIALIZERS: &[&str] = &[
    "tag_text(tag)",
    "format!(\"{prefix}{tag_label}\")",
    "tag.group()",
    "tag.element()",
    "items.items().len()",
    "recorded.bytes()",
    "primitive_len(value)?",
    "0_usize",
    "sum",
    "u32::from(control)",
    "element.vr()",
];

/// The receivers `to_string` may be called on: a row's VM and depth, which
/// are counts, and the VR's two-letter spelling.
const TO_STRING_CALLS: &[&str] = &["vm.to_string", "row.depth.to_string", "VR::to_string"];

/// The dicom-core 0.10.0 conversions that build a whole value's text or
/// bytes at once, read from `value/primitive.rs`: `to_str`, `to_raw_str` and
/// `to_multi_str` join or copy every item, `to_bytes` joins a `Strs` value
/// with backslashes (line 833), and `to_person_name` (line 3296) parses a
/// whole string item into a name whose `Display` writes it whole. The module
/// uses none.
const WHOLE_VALUE_CALLS: &[&str] = &[
    "to_str",
    "to_raw_str",
    "to_multi_str",
    "to_bytes",
    "to_person_name",
];

fn render(tokens: &[Tok]) -> String {
    let mut out = String::new();
    let mut last_ident = false;
    for token in tokens {
        match token {
            Tok::Ident(word) => {
                if last_ident {
                    out.push(' ');
                }
                out.push_str(word);
                last_ident = true;
            }
            Tok::Str(text) => {
                out.push('"');
                out.push_str(text);
                out.push('"');
                last_ident = false;
            }
            Tok::Punct(ch) => {
                out.push(*ch);
                last_ident = false;
            }
        }
    }
    out
}

/// The index of the format string among a formatting macro's arguments, or
/// None when the macro does not format.
fn format_string_index(name: &str) -> Option<usize> {
    match name {
        "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic"
        | "unreachable" | "todo" | "unimplemented" => Some(0),
        "write" | "writeln" | "assert" | "debug_assert" => Some(1),
        "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
        _ => None,
    }
}

/// The top-level comma-separated arguments of the bracketed group opening
/// at `open`, and the index after its close.
fn macro_arguments(tokens: &[Tok], open: usize) -> (Vec<Vec<Tok>>, usize) {
    let mut arguments = Vec::new();
    let mut current = Vec::new();
    let mut depth = 0_usize;
    let mut i = open;
    while let Some(token) = tokens.get(i) {
        i += 1;
        match token {
            Tok::Punct('(' | '[' | '{') => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            Tok::Punct(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            Tok::Punct(',') if depth == 1 => {
                arguments.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(token.clone());
    }
    if !current.is_empty() {
        arguments.push(current);
    }
    (arguments, i)
}

/// The placeholder violations of one decoded format string.
fn placeholder_violations(text: &str, out: &mut Vec<String>) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while let Some(c) = chars.get(i).copied() {
        i += 1;
        if c != '{' {
            continue;
        }
        if chars.get(i) == Some(&'{') {
            i += 1;
            continue;
        }
        let mut inner = String::new();
        while let Some(ch) = chars.get(i).copied() {
            i += 1;
            if ch == '}' {
                break;
            }
            inner.push(ch);
        }
        let (name, spec) = inner.split_once(':').unwrap_or((inner.as_str(), ""));
        let name = name.trim();
        if !FORMAT_NAMES.contains(&name) {
            out.push(format!("placeholder {{{inner}}} names no allowed argument"));
        } else if spec.contains('$') {
            out.push(format!("placeholder {{{inner}}} takes an argument width"));
        }
    }
}

/// The common spellings by which `source` could stringify a whole value, as
/// one message each. This is a guard against those spellings, not a proof:
/// a scan of the source cannot show that no whole value is ever
/// stringified, and the forms listed last pass it.
///
/// What it checks, and nothing more:
/// - A formatting macro's format string must be a literal whose
///   placeholders each name a name in `FORMAT_NAMES` inline, and no argument
///   may follow it, so a positional `{}`, a named `name = expr` and a
///   non-literal format string are refused.
/// - A `let` whose pattern starts with a name in `FORMAT_NAMES`, and a plain
///   assignment to one, must use an initializer in `ALLOWED_INITIALIZERS`.
/// - Every `to_string` must be a call whose receiver chain, matched whole,
///   is in `TO_STRING_CALLS`.
/// - The conversions in `WHOLE_VALUE_CALLS` never appear.
///
/// What it does not catch:
/// - A function parameter, or a `for`, `match`, `if let` or closure binding,
///   or any destructuring pattern, that binds a name in `FORMAT_NAMES` to a
///   whole value. Only `let` and plain assignment are checked.
/// - A whole value passed to a formatting helper such as `push_display`,
///   which formats whatever it is given. The module's code guards that one
///   instead: `push_display` accepts only a `OneItem`, which no whole value
///   implements, so the compiler refuses the call.
/// - Rebinding through a `let` of a name outside `FORMAT_NAMES`, `vm` among
///   them, whose `to_string` is then allowed by its spelling alone.
/// - An eager `join`, `concat` or `collect` of a value's items or bytes.
/// - A direct `fmt::Display::fmt` or `fmt::Debug::fmt` call on a whole value.
/// - Any spelling not named above.
fn whole_value_violations(source: &str) -> Vec<String> {
    let tokens = lex(source);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let Tok::Ident(word) = token else { continue };
        if WHOLE_VALUE_CALLS.contains(&word.as_str()) {
            out.push(format!("whole-value conversion {word}"));
        }
        if word == "to_string" {
            let mut chain = vec![token.clone()];
            let mut j = i;
            loop {
                let separator = j.checked_sub(1).and_then(|k| tokens.get(k));
                let double = j.checked_sub(2).and_then(|k| tokens.get(k));
                let name_at = if separator == Some(&Tok::Punct('.')) {
                    chain.insert(0, Tok::Punct('.'));
                    j.checked_sub(2)
                } else if separator == Some(&Tok::Punct(':')) && double == Some(&Tok::Punct(':')) {
                    chain.insert(0, Tok::Punct(':'));
                    chain.insert(0, Tok::Punct(':'));
                    j.checked_sub(3)
                } else {
                    None
                };
                match name_at.and_then(|k| tokens.get(k).map(|t| (k, t))) {
                    Some((k, ident @ Tok::Ident(_))) => {
                        chain.insert(0, ident.clone());
                        j = k;
                    }
                    _ => break,
                }
            }
            let called = tokens.get(i + 1) == Some(&Tok::Punct('('));
            let spelled = render(&chain);
            if !called || !TO_STRING_CALLS.contains(&spelled.as_str()) {
                out.push(format!("to_string outside the allowlist: {spelled}"));
            }
        }
        if word == "let" {
            let mut j = i + 1;
            if tokens.get(j) == Some(&Tok::Ident("mut".to_owned())) {
                j += 1;
            }
            if let Some(Tok::Ident(name)) = tokens.get(j)
                && FORMAT_NAMES.contains(&name.as_str())
            {
                check_initializer(&tokens, j + 1, name, &mut out);
            }
        }
        if FORMAT_NAMES.contains(&word.as_str())
            && tokens.get(i + 1) == Some(&Tok::Punct('='))
            && !matches!(tokens.get(i + 2), Some(Tok::Punct('=' | '>')))
            && !matches!(
                i.checked_sub(1).and_then(|k| tokens.get(k)),
                Some(Tok::Punct('.' | '=' | '!' | '<' | '>'))
            )
            && !matches!(
                i.checked_sub(1).and_then(|k| tokens.get(k)),
                Some(Tok::Ident(previous)) if previous == "let" || previous == "mut"
            )
        {
            check_initializer(&tokens, i + 1, word, &mut out);
        }
        if let Some(index) = format_string_index(word)
            && tokens.get(i + 1) == Some(&Tok::Punct('!'))
            && matches!(tokens.get(i + 2), Some(Tok::Punct('(' | '[' | '{')))
        {
            let (arguments, _) = macro_arguments(&tokens, i + 2);
            if arguments.len() <= index {
                continue;
            }
            match arguments.get(index).map(Vec::as_slice) {
                Some([Tok::Str(text)]) => placeholder_violations(text, &mut out),
                _ => out.push(format!("{word}! has a format string that is not a literal")),
            }
            if arguments.len() > index + 1 {
                out.push(format!(
                    "{word}! passes an argument after its format string"
                ));
            }
        }
    }
    out
}

/// From the token after `name`, skip a type annotation to the `=`, then
/// check the initializer up to the `;` or `,` that ends it.
fn check_initializer(tokens: &[Tok], from: usize, name: &str, out: &mut Vec<String>) {
    let mut j = from;
    while let Some(token) = tokens.get(j) {
        j += 1;
        if *token == Tok::Punct('=') {
            break;
        }
        if *token == Tok::Punct(';') {
            return;
        }
    }
    let mut initializer = Vec::new();
    let mut depth = 0_usize;
    while let Some(token) = tokens.get(j) {
        j += 1;
        match token {
            Tok::Punct('(' | '[' | '{') => depth += 1,
            Tok::Punct(')' | ']' | '}') if depth == 0 => break,
            Tok::Punct(')' | ']' | '}') => depth -= 1,
            Tok::Punct(';' | ',') if depth == 0 => break,
            _ => {}
        }
        initializer.push(token.clone());
    }
    let spelled = render(&initializer);
    if !ALLOWED_INITIALIZERS.contains(&spelled.as_str()) {
        out.push(format!("{name} is bound from {spelled}"));
    }
}

/// AC3's source check, a guard against the common spellings and not a proof
/// that no whole value is stringified. The walker clips while formatting,
/// so the module never names the whole-value conversions dicom-core joins
/// eagerly, and every formatting macro, `let` or assignment of an allowed
/// name, and `to_string` in it passes the explicit lists. The forms
/// `whole_value_violations` lists as not caught are outside this test.
#[test]
fn the_walker_never_stringifies_a_whole_value() {
    let source = include_str!("../src/metadata_rows.rs");
    let violations = whole_value_violations(source);
    assert!(
        violations.is_empty(),
        "metadata_rows.rs stringifies a whole value: {violations:?}"
    );
}

/// Review pass 3, S2. The source check refuses each spelling the review
/// planted, and passes a sanctioned spelling of the same shape.
#[test]
fn the_whole_value_check_refuses_every_planted_spelling() {
    for planted in [
        r#"fn f() { let s = format!("{value:?}"); }"#,
        r#"fn f() { out.push_str(&format!("{primitive}")); }"#,
        r#"fn f() { let s = format!("{}", value.clone()); }"#,
        r#"fn f() { let s = format!("{0}", value); }"#,
        r#"fn f() { let s = format!("{count}", count = value); }"#,
        r#"fn f() { let _ = write!(out, "{}", value.clone()); }"#,
        r#"fn f() { let v = value; let s = format!("{v}"); }"#,
        r#"fn f() { let count = value; let s = format!("{count}"); }"#,
        r#"fn f() { let mut total = 0_usize; total = value; }"#,
        r#"fn f() { let s = format!(SPELLING, value); }"#,
        r#"fn f() { let s = value_vm.to_string(); }"#,
        r#"fn f() { let s = row.vm.to_string(); }"#,
        r#"fn f() { let s = values.iter().map(ToString::to_string); }"#,
        r#"fn f() { let s = value.to_str(); }"#,
        r#"fn f() { let s = String::from_utf8_lossy(&primitive.to_bytes()); }"#,
        r#"fn f() { let name = primitive.to_person_name(); }"#,
    ] {
        assert!(
            !whole_value_violations(planted).is_empty(),
            "the check passed {planted}"
        );
    }
    let sanctioned = r#"fn f() { let count = items.items().len(); let s = format!("{count} items"); out.push_str(&vm.to_string()); let code = u32::from(control); out.push_str(&format!("\\u{code:04x}\u{0}")); }"#;
    assert_eq!(whole_value_violations(sanctioned), Vec::<String>::new());
}

/// AC5's source check. Markers are detected by kind, never by value
/// equality, so each marker's text appears exactly once in the module, in
/// its constructor.
#[test]
fn markers_are_detected_by_kind_never_by_value() {
    let source = include_str!("../src/metadata_rows.rs");
    assert_eq!(
        source.matches("further elements omitted").count(),
        1,
        "the row-cap marker text must appear only in its constructor"
    );
    assert_eq!(
        source.matches("deeper elements omitted").count(),
        1,
        "the depth-cap marker text must appear only in its constructor"
    );
    assert_eq!(
        source.matches("File Meta Information").count(),
        1,
        "the section marker text must appear only in its constructor"
    );
}

/// Review D1. The decoder reads the declaration's first term as stored,
/// trailing whitespace alone trimmed, so a NUL pad or a leading space makes
/// the known code ISO_IR 192 unknown and the text is decoded under the
/// default repertoire instead. The walk reads it the same way, so each
/// spelling gets the not-recognised notice. Both values are 12 bytes, even,
/// as PS3.5 7.1.1 requires.
#[test]
fn a_padded_declaration_is_read_as_the_decoder_reads_it() {
    for declared in [&b"ISO_IR 192\0\0"[..], &b" ISO_IR 192 "[..]] {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", declared);
        data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
        let parsed = parsed(&data);
        let rows = rows_of(&parsed);
        // Not applied, so the UTF-8 name is decoded under the default.
        assert_eq!(
            row_at(&rows, "(0010,0010)").value,
            UTF8_AS_LATIN1,
            "{declared:?}"
        );
        let notices: Vec<&MetadataRow> = rows
            .iter()
            .filter(|row| row.kind == RowKind::Notice)
            .collect();
        // Review pass 8, S1: the second is the name's own, because the
        // default repertoire has no byte above 0x7F (PS3.5 6.1.2.1).
        assert_eq!(notices.len(), 2, "{declared:?}");
        assert_eq!(
            notices
                .get(1)
                .map(|row| (row.tag.as_str(), row.value.as_str())),
            Some(("(0010,0010)", OUTSIDE_REPERTOIRE)),
            "{declared:?}"
        );
        let notice = notices.first().unwrap_or_else(|| unreachable!("above"));
        assert_eq!(notice.value, "the declared character set is not recognised");
    }
}

/// Review D3. PS3.5 scopes a nested declaration to its item, but the decoder
/// keeps it for every element read after it, so a nested ISO_IR 192 inside
/// an ISO_IR 100 instance gets one notice at its own path saying so, and the
/// top-level declaration gets none.
#[test]
fn a_nested_declaration_says_it_outlives_its_item() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    let nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    data.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&nested),
    ));
    // A top-level UTF-8 name read after the item. It decodes, which is the
    // decoder keeping the nested ISO_IR 192 past the item's end rather than
    // restoring the instance's ISO_IR 100.
    data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", UTF8_PN));
    let parsed = parsed(&data);
    let rows = rows_of(&parsed);
    assert_eq!(row_at(&rows, "(0070,0084)").value, PERSON_NAME);
    let notices: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notices.len(), 1);
    let notice = notices.first().unwrap_or_else(|| unreachable!("above"));
    assert_eq!(notice.tag, "(0040,A730)[0].(0008,0005)");
    assert_eq!(
        notice.value,
        "this character set also decodes every later element, outside its item"
    );
}

/// Review D2 and S1. The recorded pixel values apply at the top level only:
/// the top-level Pixel Data shows the recorded million bytes, while a 16
/// byte Pixel Data inside an Icon Image Sequence item keeps its own count.
/// A recorded value of zero bytes is still one value, VM 1, and a recorded
/// empty value is VM 0, both by PS3.5 6.4.
#[test]
fn recorded_pixel_lengths_apply_at_the_top_level_only() {
    let icon = long_explicit_element((0x7FE0, 0x0010), *b"OB", &[3_u8; 16]);
    let mut data = long_explicit_element((0x0088, 0x0200), *b"SQ", &item(&icon));
    data.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", &[0_u8; 8]));
    let parsed = parsed(&data);
    let recorded = |pixel| PixelValueLengths {
        pixel: Some(pixel),
        ..PixelValueLengths::default()
    };

    let rows = metadata_rows_with_pixel_lengths(
        parsed.object(),
        &recorded(RecordedPixel::Value { bytes: 1_000_000 }),
    );
    let top = row_at(&rows, "(7FE0,0010)");
    assert_eq!(top.value, "1000000 bytes");
    assert_eq!(top.vm, Some(1));
    let nested = row_at(&rows, "(0088,0200)[0].(7FE0,0010)");
    assert_eq!(nested.value, "16 bytes");
    assert_eq!(nested.vm, Some(1));

    let rows = metadata_rows_with_pixel_lengths(
        parsed.object(),
        &recorded(RecordedPixel::Value { bytes: 0 }),
    );
    let top = row_at(&rows, "(7FE0,0010)");
    assert_eq!(top.value, "0 bytes");
    assert_eq!(top.vm, Some(1), "zero recorded bytes are still one value");

    let rows = metadata_rows_with_pixel_lengths(parsed.object(), &recorded(RecordedPixel::Empty));
    assert_eq!(row_at(&rows, "(7FE0,0010)").vm, Some(0));
}

/// The notices of one walk, in order, as (path, sentence).
fn notices_of(data: &[u8]) -> Vec<(String, String)> {
    let parsed = parsed(data);
    rows_of(&parsed)
        .into_iter()
        .filter(|row| row.kind == RowKind::Notice)
        .map(|row| (row.tag, row.value))
        .collect()
}

/// The value text of the row at `path` in one walk.
fn value_at(data: &[u8], path: &str) -> String {
    let parsed = parsed(data);
    row_at(&rows_of(&parsed), path).value.clone()
}

const LEAK: &str = "this character set also decodes every later element, outside its item";

/// Review pass 7, S3. The notice after an element whose stored text holds a
/// byte the set in force cannot decode.
const UNDECODABLE_BYTE: &str =
    "a stored byte the character set cannot decode is shown as a backslash and three octal digits";

/// Review pass 8, S1, worded by review pass 9, S5. The notice after an
/// element whose shown text holds a character the repertoire of the
/// character set in force does not have (PS3.5 6.1).
const OUTSIDE_REPERTOIRE: &str = "a stored character outside the repertoire of the character \
                                  set in force is shown as the decoder reads it";

/// The outside-repertoire notice at `path`.
fn outside(path: &str) -> (String, String) {
    (path.to_owned(), OUTSIDE_REPERTOIRE.to_owned())
}

/// Review pass 10, S1. The notice after an element of a VR PS3.5 6.2 limits
/// to the default repertoire whose shown text holds a character above
/// U+007F (PS3.5 6.1.2.1), whatever set is in force.
const OUTSIDE_DEFAULT_ONLY: &str = "a stored character outside the default repertoire its value \
                                    representation allows is shown as the decoder reads it";

/// The default-only notice at `path`.
fn outside_default(path: &str) -> (String, String) {
    (path.to_owned(), OUTSIDE_DEFAULT_ONLY.to_owned())
}

/// Review pass 2, D-A. A nested multi-term declaration whose first term the
/// decoder applies leaks past its item as a single term does, so it gets
/// both notices: the unapplied later term and the leak. The value is 22
/// bytes, even.
#[test]
fn a_nested_multi_term_declaration_reports_both_ways() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100\\ISO_IR 192 ");
    data.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&nested),
    ));
    // The leaked first term decodes the later top-level UTF-8 name as
    // ISO 8859-1. Review pass 8, S1, reworded by pass 9, S5: ISO_IR 100 is
    // the character set in force there, and the byte 96 is C1, outside its
    // repertoire (PS3.3 C.12.1.1.2), so the name is named too.
    data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", UTF8_PN));
    assert_eq!(value_at(&data, "(0070,0084)"), UTF8_AS_LATIN1);
    let path = "(0040,A730)[0].(0008,0005)".to_owned();
    assert_eq!(
        notices_of(&data),
        [
            (
                path.clone(),
                "only the first character set term is applied".to_owned()
            ),
            (path, LEAK.to_owned()),
            outside("(0070,0084)"),
        ]
    );
}

/// Review pass 2, S-A. A nested declaration of the set already in force
/// changes nothing the decoder reads, so it gets no notice.
#[test]
fn a_nested_repeat_of_the_set_in_force_is_silent() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let mut items = item(&nested);
    items.extend(item(&nested));
    data.extend(long_explicit_element((0x0040, 0xA730), *b"SQ", &items));
    data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", UTF8_PN));
    assert_eq!(notices_of(&data), Vec::<(String, String)>::new());
    assert_eq!(value_at(&data, "(0070,0084)"), PERSON_NAME);
}

/// Review pass 2, D-B. The decoder applies (0008,0005) only as CS, so the
/// same code stored as LO, or as UN, is not applied and is named.
#[test]
fn a_declaration_not_stored_as_cs_is_not_applied() {
    let sentence = "the character set is not stored as CS, so it is not applied".to_owned();
    // Review pass 8, S1: the UTF-8 name is read under the default, which
    // has no byte above 0x7F (PS3.5 6.1.2.1), so it is named too.
    let mut lo = explicit_element((0x0008, 0x0005), *b"LO", b"ISO_IR 192");
    lo.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    assert_eq!(
        notices_of(&lo),
        [
            ("(0008,0005)".to_owned(), sentence.clone()),
            outside("(0010,0010)")
        ]
    );
    assert_eq!(value_at(&lo, "(0010,0010)"), UTF8_AS_LATIN1);
    let mut un = long_explicit_element((0x0008, 0x0005), *b"UN", b"ISO_IR 192");
    un.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    assert_eq!(
        notices_of(&un),
        [("(0008,0005)".to_owned(), sentence), outside("(0010,0010)")]
    );
    assert_eq!(value_at(&un, "(0010,0010)"), UTF8_AS_LATIN1);
}

/// Review pass 2, S-C. An unrecognised first term is named alone, because no
/// term of it is applied, and a trailing empty or NUL-only term is not a
/// term. Each value has an even length.
#[test]
fn unrecognised_first_terms_and_empty_later_terms() {
    let mut unknown = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 999\\ISO_IR 192 ");
    unknown.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    // Review pass 8, S1: the name is read under the default, which has no
    // byte above 0x7F (PS3.5 6.1.2.1), so it is named too.
    assert_eq!(
        notices_of(&unknown),
        [
            (
                "(0008,0005)".to_owned(),
                "the declared character set is not recognised".to_owned()
            ),
            outside("(0010,0010)")
        ]
    );
    // No term is applied, so the later ISO_IR 192 does not decode the name.
    assert_eq!(value_at(&unknown, "(0010,0010)"), UTF8_AS_LATIN1);
    // Review pass 8, S1: under ISO_IR 100 the name's C1 byte 96 is outside
    // its G1 0xA0 to 0xFF (PS3.3 C.12.1.1.2), so the name is named.
    for (trailing, shown, expected) in [
        (
            &b"ISO_IR 100\\ "[..],
            UTF8_AS_LATIN1,
            vec![outside("(0010,0010)")],
        ),
        (&b"ISO_IR 192\\\0"[..], PERSON_NAME, Vec::new()),
    ] {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", trailing);
        data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
        assert_eq!(notices_of(&data), expected, "{trailing:?}");
        assert_eq!(value_at(&data, "(0010,0010)"), shown, "{trailing:?}");
    }
}

/// Review S4, PS3.5 7.8.1. Each private block belongs to the creator that
/// reserves it in the same data set: (0011,10xx) to (0011,0010) and
/// (0011,11xx) to (0011,0011). A creator declared only at the top level does
/// not name an element inside an item, and a creator inside an item names
/// that item's block.
#[test]
fn private_blocks_belong_to_their_own_creator_and_container() {
    let mut data = explicit_element((0x0011, 0x0010), *b"LO", b"ACME");
    data.extend(explicit_element((0x0011, 0x0011), *b"LO", b"BETA"));
    data.extend(explicit_element((0x0011, 0x1001), *b"LO", b"IN ACME "));
    data.extend(explicit_element((0x0011, 0x1101), *b"LO", b"IN BETA "));
    data.extend(explicit_element((0x0015, 0x0010), *b"LO", b"TOP "));
    let mut inner = explicit_element((0x0013, 0x0010), *b"LO", b"NEST");
    inner.extend(explicit_element((0x0013, 0x1001), *b"LO", b"IN NEST "));
    inner.extend(explicit_element((0x0015, 0x1001), *b"LO", b"NO CREATOR"));
    data.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&inner),
    ));
    let parsed = parsed(&data);
    let rows = rows_of(&parsed);

    assert_eq!(row_at(&rows, "(0011,1001)").creator, "ACME");
    assert_eq!(row_at(&rows, "(0011,1101)").creator, "BETA");
    assert_eq!(row_at(&rows, "(0040,A730)[0].(0013,1001)").creator, "NEST");
    // The top level's (0015,0010) does not reserve the item's block.
    assert_eq!(row_at(&rows, "(0040,A730)[0].(0015,1001)").creator, "");
}

/// Review N4. The depth marker names a real drop, so an SQ at the cap whose
/// only item holds no element is walked as its row with no marker, because
/// nothing below it is left unwalked.
#[test]
fn an_empty_item_at_the_cap_drops_nothing_and_gets_no_marker() -> Result<(), String> {
    let mut current = InMemDicomObject::new_empty();
    current.put(DataElement::new(
        Tag(0x0040, 0xA730),
        VR::SQ,
        DicomValue::new_sequence(vec![InMemDicomObject::new_empty()], Length::UNDEFINED),
    ));
    for _ in 0..64 {
        let mut parent = InMemDicomObject::new_empty();
        parent.put(DataElement::new(
            Tag(0x0040, 0xA730),
            VR::SQ,
            DicomValue::new_sequence(vec![current], Length::UNDEFINED),
        ));
        current = parent;
    }
    let object = current
        .with_meta(FileMetaTableBuilder::new().transfer_syntax("1.2.840.10008.1.2.1"))
        .map_err(|_| "the synthetic meta table builds".to_owned())?;
    let rows = metadata_rows(&object);
    let deepest = rows
        .iter()
        .filter(|row| row.kind == RowKind::Element)
        .map(|row| row.depth)
        .max();
    assert_eq!(deepest, Some(64), "the SQ at the cap is walked as its row");
    assert!(!rows.iter().any(|row| row.kind == RowKind::DepthCap));
    Ok(())
}

const EARLIER_TEXT: &str =
    "text read before this declaration was decoded under the earlier character set";

/// One DICOMDIR directory record item, PS3.3 F.3, with Directory Record Type
/// (0004,1430) and whatever else `rest` holds, in a Directory Record Sequence
/// (0004,1220), which sorts before Specific Character Set (0008,0005).
fn directory_records(records: &[Vec<u8>]) -> Vec<u8> {
    let mut items = Vec::new();
    for record in records {
        items.extend(item(record));
    }
    long_explicit_element((0x0004, 0x1220), *b"SQ", &items)
}

fn patient_record(rest: &[u8]) -> Vec<u8> {
    let mut record = explicit_element((0x0004, 0x1430), *b"CS", b"PATIENT ");
    record.extend_from_slice(rest);
    record
}

/// Review pass 3, D1. A DICOMDIR that also carries a top-level Specific
/// Character Set (0008,0005) holds its Directory Record Sequence before that
/// declaration in tag order, so dicom-rs reads a record's UTF-8 name under
/// the default repertoire, and the name shows as ISO 8859-1. The
/// declaration's row says so, and a name read after the declaration decodes.
#[test]
fn text_read_before_the_top_level_declaration_is_named() {
    let mut data = directory_records(&[patient_record(&explicit_element(
        (0x0010, 0x0010),
        *b"PN",
        UTF8_PN,
    ))]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    // Review pass 8, S1, reworded by pass 9, S5: the default is the
    // character set in force at the record's name, and its repertoire has
    // no byte above 0x7F (PS3.5 6.1.2.1), so the name is named at its path.
    assert_eq!(
        notices_of(&data),
        [
            outside("(0004,1220)[0].(0010,0010)"),
            ("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned())
        ]
    );
    assert_eq!(
        value_at(&data, "(0004,1220)[0].(0010,0010)"),
        UTF8_AS_LATIN1
    );
    assert_eq!(value_at(&data, "(0010,0010)"), PERSON_NAME);

    // ESC U+001B is ASCII, but the ISO 2022 JP decoder behind ISO_IR 87
    // reads it as the start of an escape sequence, so a name holding it is
    // text another set could decode differently. That other set is
    // ISO_IR 87, not the ISO_IR 192 declared here, under which ESC A decodes
    // the same, so this notice is deliberately conservative. Two bytes, even.
    let mut data = directory_records(&[patient_record(&explicit_element(
        (0x0010, 0x0010),
        *b"PN",
        b"\x1bA",
    ))]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    assert_eq!(
        notices_of(&data),
        [("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned())]
    );
}

/// Review pass 4, S1. ASCII text other than ESC decodes the same under every
/// set dicom-rs knows, so text of that kind read before the top-level
/// declaration is never named. The first shape is a DICOMDIR that also
/// carries a top-level declaration, whose record holds a Referenced SOP
/// Instance UID in File (0004,1511) read under the default repertoire, then
/// its own ISO_IR 100, then an ASCII name read under ISO_IR 100, before a
/// top-level ISO_IR 100. The record's declaration leaks and says so, and
/// nothing else is named. The second is an ASCII-only record, a date and a
/// name, before a top-level ISO_IR 192, and it is silent.
#[test]
fn ascii_text_read_before_the_top_level_declaration_is_silent() {
    let mut record = explicit_element((0x0004, 0x1511), *b"UI", b"2.25.7");
    record.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
    record.extend(explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
    assert_eq!(
        notices_of(&data),
        [("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned())]
    );

    let mut record = explicit_element((0x0008, 0x0020), *b"DA", b"20260101");
    record.extend(explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    assert_eq!(notices_of(&data), Vec::<(String, String)>::new());
}

/// The VRs whose value dicom-parser 0.10.0 `stateful/decode.rs` decodes with
/// the set in force when it collects an object: `read_value_preserved`
/// (lines 1025 to 1061) sends PN, SH, LO, UC, UI, IS, DS, DA, TM and DT to
/// `read_value_strs`, whose codec choice (lines 478 to 482) is the set in
/// force for all but AE, CS, AS and UR, and UT, ST, LT and UR to
/// `read_value_str` (lines 510 to 527), which always uses it.
const CODEC_VRS: [[u8; 2]; 14] = [
    *b"PN", *b"SH", *b"LO", *b"UC", *b"UI", *b"IS", *b"DS", *b"DA", *b"TM", *b"DT", *b"UT", *b"ST",
    *b"LT", *b"UR",
];
/// The text VRs it decodes under the default repertoire whatever is in
/// force: AE and AS through `read_value_strs`'s exception, and CS through
/// `read_value_cs`.
const DEFAULT_VRS: [[u8; 2]; 3] = [*b"AE", *b"AS", *b"CS"];

/// One element of `vr` holding `value`, with the 4-byte length explicit VR
/// little endian gives UC, UR and UT under PS3.5 7.1.2.
fn element_of_vr(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
    if matches!(&vr, b"UC" | b"UR" | b"UT") {
        long_explicit_element(tag, vr, value)
    } else {
        explicit_element(tag, vr, value)
    }
}

/// Review pass 4, S4, rebuilt on review pass 5's N3. Each text VR in turn
/// holds the byte pair D6 D6 in a directory record whose own ISO_IR 192
/// leaks, before a top-level ISO_IR 100. D6 is a UTF-8 lead byte with no
/// continuation, so a VR the decoder decodes with the set in force,
/// ISO_IR 192 there, is shown as dicom-encoding's trap writes it, `\326`
/// twice, and gets the earlier-text notice. Review pass 7, S3: it also gets
/// the undecodable-byte notice at its own path, because the stored D6 is not
/// a character of ISO_IR 192 (PS3.5 6.1). AE, AS and CS, decoded under the
/// default whatever is in force, show the ISO 8859-1 reading U+00D6 twice
/// and get neither. Review pass 8, S1: they get the outside-repertoire
/// notice instead, because PS3.5 6.2 limits them to the default repertoire,
/// which has no byte above 0x7F (PS3.5 6.1.2.1). The value per group is
/// what ties the expected lists to the decoder's own codec choice rather
/// than to the module's. Both groups also get the leak notice of the
/// record's own declaration.
///
/// PS3.5 6.2 limits AE, AS, CS, UI, DA, TM, DT, IS and DS to the default
/// repertoire, and UR to a subset of it, so a non-ASCII byte is not a legal
/// value of those VRs. dicom-rs does not check the repertoire and decodes
/// the stored bytes with the codec it chose, so the non-conforming byte pair
/// is the strongest construction it accepts. A legal ASCII value would
/// decode the same under every set, and could not tell a codec VR from a
/// default one.
#[test]
fn every_text_vr_follows_the_decoders_codec_choice() {
    let tag = (0x0010, 0x0010);
    let record_of = |vr: [u8; 2]| {
        let mut record = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
        record.extend(element_of_vr(tag, vr, &[0xd6, 0xd6]));
        patient_record(&record)
    };
    let leak = ("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned());
    let earlier = ("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned());
    let undecodable = |record: usize| {
        (
            format!("(0004,1220)[{record}].(0010,0010)"),
            UNDECODABLE_BYTE.to_owned(),
        )
    };
    for (vr, codec) in CODEC_VRS
        .iter()
        .map(|vr| (*vr, true))
        .chain(DEFAULT_VRS.iter().map(|vr| (*vr, false)))
    {
        let mut data = directory_records(&[record_of(vr)]);
        data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
        let name = String::from_utf8_lossy(&vr).into_owned();
        let (expected_notices, expected_value) = if codec {
            (
                vec![leak.clone(), undecodable(0), earlier.clone()],
                "\\326\\326",
            )
        } else {
            (
                vec![leak.clone(), outside_default("(0004,1220)[0].(0010,0010)")],
                "\u{d6}\u{d6}",
            )
        };
        assert_eq!(notices_of(&data), expected_notices, "{name}");
        assert_eq!(
            value_at(&data, "(0004,1220)[0].(0010,0010)"),
            expected_value,
            "{name}"
        );
    }

    // Every text VR at once, each in its own record, is still one
    // earlier-text notice, because the one set read under is ISO_IR 192.
    // Only the first record's declaration changes the set in force, so only
    // it leaks. Each codec VR's record, the first fourteen, gets its own
    // undecodable-byte notice, and each default VR's record, the last three,
    // its own outside-repertoire notice.
    let records: Vec<Vec<u8>> = CODEC_VRS
        .iter()
        .chain(DEFAULT_VRS.iter())
        .map(|vr| record_of(*vr))
        .collect();
    let mut data = directory_records(&records);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
    let mut expected = vec![leak];
    expected.extend((0..CODEC_VRS.len()).map(undecodable));
    expected.extend(
        (CODEC_VRS.len()..CODEC_VRS.len() + DEFAULT_VRS.len())
            .map(|record| outside_default(&format!("(0004,1220)[{record}].(0010,0010)"))),
    );
    expected.push(earlier);
    assert_eq!(notices_of(&data), expected);
}

/// Review pass 5, S1, probes G and G3. The ISO 2022 JP decoder behind
/// ISO_IR 87 consumes every escape sequence, and `ESC ( B` and `ESC ( J`
/// switch to ASCII and leave nothing in the output (encoding 0.2.33
/// `codec/japanese.rs`, its ASCII and escape states). A record declares
/// ISO 2022 IR 87, which leaks, and holds a name whose only escape is one of
/// those, so the row shows plain ASCII. Under the top-level set the same
/// bytes would show the ESC, so the top-level declaration is named. Each
/// declaration is 14 bytes, the first name 3 + 10 + 1 pad = 14 and the
/// second 3 + 12 + 1 pad = 16, all even.
#[test]
fn text_read_under_iso_2022_ir_87_before_the_top_level_declaration_is_named() {
    for (name, shown, top) in [
        (&b"\x1b(BSMITH^JOHN "[..], "SMITH^JOHN", &b"ISO_IR 192"[..]),
        (
            &b"\x1b(JYAMADA^TAROU "[..],
            "YAMADA^TAROU",
            &b"ISO_IR 100"[..],
        ),
    ] {
        let mut record = explicit_element((0x0008, 0x0005), *b"CS", b"ISO 2022 IR 87");
        record.extend(explicit_element((0x0010, 0x0010), *b"PN", name));
        let mut data = directory_records(&[patient_record(&record)]);
        data.extend(explicit_element((0x0008, 0x0005), *b"CS", top));
        assert_eq!(value_at(&data, "(0004,1220)[0].(0010,0010)"), shown);
        assert_eq!(
            notices_of(&data),
            [
                ("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned()),
                ("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned()),
            ],
            "{shown}"
        );
    }
}

/// Review pass 3, D1. The earlier-text notice needs text the decoder decoded
/// under a set other than the one the declaration applies. A record holding
/// only CS and UL, a zero-length name, a top-level declaration of the
/// default repertoire the name was read under, and a record that declares
/// ISO_IR 192 itself before its name are each silent about earlier text.
#[test]
fn earlier_text_under_the_same_set_or_no_text_is_silent() {
    let mut data = directory_records(&[patient_record(&[])]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    assert_eq!(notices_of(&data), Vec::<(String, String)>::new());

    let mut data = directory_records(&[patient_record(&explicit_element(
        (0x0010, 0x0010),
        *b"PN",
        b"",
    ))]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    assert_eq!(notices_of(&data), Vec::<(String, String)>::new());

    let mut data = directory_records(&[patient_record(&explicit_element(
        (0x0010, 0x0010),
        *b"PN",
        UTF8_PN,
    ))]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 6"));
    // Review pass 8, S1: silent about earlier text, but the name's bytes
    // above 0x7F are outside the default (PS3.5 6.1.2.1), so it is named.
    assert_eq!(notices_of(&data), [outside("(0004,1220)[0].(0010,0010)")]);

    // The record's own declaration sorts before its name, so the name is
    // read under ISO_IR 192 and decodes. The record's declaration leaks, and
    // says so, but no text was read under a set other than ISO_IR 192.
    let mut record = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    record.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    assert_eq!(
        notices_of(&data),
        [("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned())]
    );
    assert_eq!(value_at(&data, "(0004,1220)[0].(0010,0010)"), PERSON_NAME);
}

/// Review pass 3, S1. dicom-rs does not restore the set in force at the end
/// of an item. Inside an ISO_IR 192 instance, the first item's ISO_IR 100
/// changes the set and leaks, the second item's ISO_IR 100 repeats the set
/// then in force, and the top-level UTF-8 name read after both is decoded as
/// ISO 8859-1. A walk that restored the set per item would judge the second
/// item against ISO_IR 192 and name it too.
#[test]
fn the_set_in_force_carries_across_items() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    let mut items = item(&nested);
    items.extend(item(&nested));
    data.extend(long_explicit_element((0x0040, 0xA730), *b"SQ", &items));
    data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", UTF8_PN));
    // Review pass 8, S1, reworded by pass 9, S5: ISO_IR 100 is the
    // character set in force at the name, and its C1 byte 96 is outside that
    // repertoire (PS3.3 C.12.1.1.2), so the name is named too.
    assert_eq!(
        notices_of(&data),
        [
            ("(0040,A730)[0].(0008,0005)".to_owned(), LEAK.to_owned()),
            outside("(0070,0084)")
        ]
    );
    assert_eq!(value_at(&data, "(0070,0084)"), UTF8_AS_LATIN1);
}

const OUT_OF_ORDER: &str = "elements are out of tag order or repeated, so they are shown in tag \
                            order with the last of a repeated element, and text may be decoded \
                            under another character set";

fn parsed_rows(data: &[u8]) -> Vec<MetadataRow> {
    metadata_rows_parsed(&parsed(data))
}

/// Review pass 3, D2, PS3.5 7.1. A stream whose name precedes its
/// declaration is accepted. dicom-rs decodes the name before it applies
/// ISO_IR 192, so the name shows as ISO 8859-1, while the walk, in tag
/// order, sees the declaration first. One notice with an empty tag sits
/// between the file meta rows and the data set's first row, and it is the
/// only notice.
#[test]
fn an_out_of_order_stream_gets_one_notice_before_the_data_set() {
    let mut data = explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    let parsed = parsed(&data);
    let m = parsed.object().meta().to_element_iter().count();
    let rows = metadata_rows_parsed(&parsed);

    let notice = rows.get(1 + m);
    assert!(notice.is_some(), "the walk has a row after the file meta");
    let notice = notice.unwrap_or_else(|| unreachable!("asserted immediately above"));
    assert_eq!(notice.kind, RowKind::Notice);
    assert_eq!(notice.tag, "");
    assert_eq!(notice.vr, "");
    assert_eq!(notice.value, OUT_OF_ORDER);
    assert_eq!(notice.vm, None);
    assert_eq!(notice.depth, 0);
    let last_meta = rows.get(m).map(|row| row.tag.as_str());
    assert_eq!(last_meta, Some("(0002,0012)"));
    let first_data = rows.get(2 + m).map(|row| row.tag.as_str());
    assert_eq!(first_data, Some("(0008,0005)"));
    assert_eq!(
        rows.iter()
            .filter(|row| row.kind == RowKind::Notice)
            .count(),
        1
    );
    assert_eq!(row_at(&rows, "(0010,0010)").value, UTF8_AS_LATIN1);

    // The JSON of the parse carries the same notice row.
    let json = metadata_rows_json_parsed(&parsed);
    assert!(json.contains(OUT_OF_ORDER));

    // A repeated declaration is the other half of the flag: the object keeps
    // the last, unrecognised, value, and the notice says the first is gone.
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 999"));
    let rows = parsed_rows(&data);
    assert_eq!(row_at(&rows, "(0008,0005)").value, "ISO_IR 999");
    assert!(
        rows.iter()
            .any(|row| row.kind == RowKind::Notice && row.value == OUT_OF_ORDER)
    );

    // An ascending stream has no such notice.
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    let rows = parsed_rows(&data);
    assert!(!rows.iter().any(|row| row.kind == RowKind::Notice));
    assert_eq!(row_at(&rows, "(0010,0010)").value, PERSON_NAME);
}

/// Review pass 4, S2, against plan AC17. The decode route keeps the parse
/// with its Pixel Data value emptied and the original length recorded. For
/// an out-of-order stream, the local route's JSON of the full parse and the
/// decode route's JSON of the emptied parse with the recorded length are
/// byte-identical, the out-of-order notice included, because the parsed
/// pixel-length variant carries the flag. The object-only variant does not,
/// and differs by exactly that row. With the all-None lengths the parsed
/// pixel-length variants are the parsed ones, and for an ascending stream
/// the parsed JSON equals the object-only JSON.
#[test]
fn the_pixel_length_variants_of_a_parse_carry_the_out_of_order_flag() {
    let stream = |pixel: &[u8]| {
        let mut data = explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN");
        data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
        data.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", pixel));
        data
    };
    let full = parsed(&stream(&[0_u8; 8]));
    let emptied = parsed(&stream(&[]));
    assert!(full.tags_out_of_order() && emptied.tags_out_of_order());
    let recorded = PixelValueLengths {
        pixel: Some(RecordedPixel::Value { bytes: 8 }),
        ..PixelValueLengths::default()
    };

    let local = metadata_rows_json_parsed(&full);
    let decode = metadata_rows_json_parsed_with_pixel_lengths(&emptied, &recorded);
    assert!(local.contains(OUT_OF_ORDER));
    assert_eq!(decode, local);

    let rows = metadata_rows_parsed_with_pixel_lengths(&emptied, &recorded);
    assert_eq!(rows, metadata_rows_parsed(&full));
    let without_flag = metadata_rows_with_pixel_lengths(emptied.object(), &recorded);
    let flagged: Vec<MetadataRow> = rows
        .into_iter()
        .filter(|row| !(row.kind == RowKind::Notice && row.value == OUT_OF_ORDER))
        .collect();
    assert_eq!(without_flag, flagged);

    let none = PixelValueLengths::default();
    assert_eq!(
        metadata_rows_json_parsed_with_pixel_lengths(&full, &none),
        metadata_rows_json_parsed(&full)
    );
    assert_eq!(
        metadata_rows_parsed_with_pixel_lengths(&full, &none),
        metadata_rows_parsed(&full)
    );

    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
    data.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", &[]));
    let ascending = parsed(&data);
    assert!(!ascending.tags_out_of_order());
    assert_eq!(
        metadata_rows_json_parsed_with_pixel_lengths(&ascending, &recorded),
        metadata_rows_json_with_pixel_lengths(ascending.object(), &recorded)
    );
}

/// Plan AC16 and AC17, the producer half. `ParsedDicom::empty_pixel_data`
/// keeps the Pixel Data header, tag and VR, with an empty value, and
/// returns the record taken before the edit: the value length of a native
/// value, and the fragment sum without the Basic Offset Table of an
/// encapsulated one, PS3.5 A.4, with VM 0 for an originally empty value and
/// 1 otherwise, PS3.5 6.4. The emptied parse keeps the out-of-order flag,
/// so its JSON with the record is byte-identical to the full parse's JSON,
/// native and encapsulated, out of order and ascending. The JSON is one
/// allocation of exactly its own length.
#[test]
fn the_stage_time_edit_records_the_length_before_emptying_the_value() {
    const RLE_PADDED: &[u8] = b"1.2.840.10008.1.2.5\0";
    let encapsulated = {
        let mut pixel = vec![
            0xE0, 0x7F, 0x10, 0x00, b'O', b'B', 0, 0, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        pixel.extend(item(&[1, 2, 3, 4]));
        pixel.extend(item(&[5_u8; 6]));
        pixel.extend(item(&[7_u8; 10]));
        pixel.extend([0xFE, 0xFF, 0xDD, 0xE0, 0, 0, 0, 0]);
        pixel
    };
    let file = |syntax: &[u8], out_of_order: bool, pixel: &[u8]| {
        let mut data = Vec::new();
        if !out_of_order {
            data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
        }
        data.extend(explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
        if out_of_order {
            data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
        }
        data.extend(pixel);
        let mut bytes = vec![0; 128];
        bytes.extend_from_slice(b"DICM");
        bytes.extend(file_meta(syntax));
        bytes.extend(data);
        bytes
    };
    let native = long_explicit_element((0x7FE0, 0x0010), *b"OB", &[9_u8; 12]);
    let empty = long_explicit_element((0x7FE0, 0x0010), *b"OB", &[]);
    for (syntax, pixel, recorded) in [
        (
            EXPLICIT_VR_LE_PADDED,
            &native,
            RecordedPixel::Value { bytes: 12 },
        ),
        (EXPLICIT_VR_LE_PADDED, &empty, RecordedPixel::Empty),
        (
            RLE_PADDED,
            &encapsulated,
            RecordedPixel::Value { bytes: 16 },
        ),
    ] {
        for out_of_order in [true, false] {
            let bytes = file(syntax, out_of_order, pixel);
            let full = parse_part10(&bytes).unwrap_or_else(|_| unreachable!("valid fixture"));
            let mut emptied =
                parse_part10(&bytes).unwrap_or_else(|_| unreachable!("valid fixture"));
            assert_eq!(full.tags_out_of_order(), out_of_order);
            assert_eq!(
                emptied.empty_pixel_data(),
                ocelli_dicom::PixelDataEdit::Emptied(recorded)
            );
            assert_eq!(emptied.tags_out_of_order(), out_of_order);
            let element = emptied
                .object()
                .get(Tag(0x7FE0, 0x0010))
                .unwrap_or_else(|| unreachable!("the header is kept"));
            assert_eq!(element.vr(), VR::OB);
            assert!(matches!(
                element.value(),
                DicomValue::Primitive(PrimitiveValue::Empty)
            ));
            let lengths = PixelValueLengths {
                pixel: Some(recorded),
                float: None,
                double: None,
            };
            let local = metadata_rows_json_parsed(&full);
            let decode = metadata_rows_json_parsed_with_pixel_lengths(&emptied, &lengths);
            assert_eq!(decode, local);
            assert_eq!(local.contains(OUT_OF_ORDER), out_of_order);
            assert_eq!(local.capacity(), local.len());
            assert_eq!(decode.capacity(), decode.len());
        }
    }
    let mut absent = parsed(&explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
    assert_eq!(
        absent.empty_pixel_data(),
        ocelli_dicom::PixelDataEdit::Absent
    );
}

/// F-249 slice 3 review S2, against the plan's bound of one exact-length
/// row `String` after a counting pass. The rows hold multi-byte UTF-8 text
/// and every escape the writer emits: an ISO_IR 192 PN `Öhrström^Sven`,
/// PS3.5 6.1.2, and an LT holding U+0085, a quote, a backslash and U+0001,
/// which the escaper writes as `\u0085`, `\"`, `\\` and `\u0001`. A count
/// of characters instead of UTF-8 bytes undersizes the buffer and fails the
/// capacity assertion.
#[test]
fn the_row_buffer_is_exact_for_multibyte_text_and_escapes() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    data.extend(explicit_element(
        (0x0010, 0x4000),
        *b"LT",
        b"A\xC2\x85\"\\\x01",
    ));
    let parsed = parsed(&data);
    let json = metadata_rows_json_parsed(&parsed);
    assert!(json.contains(PERSON_NAME));
    assert!(
        json.contains("\"value\":\"A\\u0085\\\"\\\\\\u0001\""),
        "{json}"
    );
    assert_eq!(json.capacity(), json.len());
    let recorded =
        metadata_rows_json_parsed_with_pixel_lengths(&parsed, &PixelValueLengths::default());
    assert_eq!(recorded.capacity(), recorded.len());
}

/// Review pass 3, N1. A declaration stored with a VR other than CS is not
/// applied, and its notice follows the same rule as a CS declaration's:
/// only when its first term, read as CS would be, names another set than
/// the one in force or is unrecognised and not empty. LO and UN agree, pad
/// spaces are trimmed as the decoder trims a CS term, and every value has an
/// even length.
#[test]
fn a_non_cs_declaration_follows_the_cs_rule() {
    let sentence = "the character set is not stored as CS, so it is not applied";
    for (vr, value) in [
        (*b"LO", &b"  "[..]),
        (*b"UN", &b"  "[..]),
        (*b"LO", &b"ISO_IR 6"[..]),
        (*b"UN", &b"ISO_IR 6"[..]),
        (*b"UN", &b"ISO_IR 6  "[..]),
    ] {
        let data = if vr == *b"UN" {
            long_explicit_element((0x0008, 0x0005), vr, value)
        } else {
            explicit_element((0x0008, 0x0005), vr, value)
        };
        assert_eq!(
            notices_of(&data),
            Vec::<(String, String)>::new(),
            "{vr:?} {value:?}"
        );
    }
    for (vr, value) in [(*b"LO", &b"ISO_IR 999"[..]), (*b"UN", &b"ISO_IR 999"[..])] {
        let data = if vr == *b"UN" {
            long_explicit_element((0x0008, 0x0005), vr, value)
        } else {
            explicit_element((0x0008, 0x0005), vr, value)
        };
        assert_eq!(
            notices_of(&data),
            [("(0008,0005)".to_owned(), sentence.to_owned())],
            "{vr:?} {value:?}"
        );
    }
    // Nested inside an ISO_IR 192 instance, an LO naming ISO_IR 192 changes
    // nothing and is silent, and one naming ISO_IR 100 is named.
    for (declared, expected) in [
        (&b"ISO_IR 192"[..], Vec::new()),
        (
            &b"ISO_IR 100"[..],
            vec![("(0040,A730)[0].(0008,0005)".to_owned(), sentence.to_owned())],
        ),
    ] {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
        let nested = explicit_element((0x0008, 0x0005), *b"LO", declared);
        data.extend(long_explicit_element(
            (0x0040, 0xA730),
            *b"SQ",
            &item(&nested),
        ));
        data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", UTF8_PN));
        assert_eq!(notices_of(&data), expected, "{declared:?}");
        // Not applied either way, so the later name still decodes.
        assert_eq!(value_at(&data, "(0070,0084)"), PERSON_NAME);
    }
}

/// Review pass 5, S3. A non-CS declaration's first term is read through a
/// bound, the 15 characters of the longest code `from_code` knows
/// (dicom-encoding 0.10.0 `text.rs` lines 242 to 259) and an allowance for
/// trailing spaces, with no whole-value copy. `from_code` trims trailing
/// whitespace, so a term whose excess past the bound is only spaces still
/// resolves, and "ISO_IR 6" and 40 spaces names the default in force and is
/// silent. A term with anything else past the bound cannot be a code, so
/// "ISO_IR 6", 31 spaces and "X" is unrecognised and named. A bound that
/// dropped the excess would read the default there and stay silent. Each
/// arm is exercised: UN and OB as bytes, LO as a multi-valued string and UT
/// as one string. The values are 48 and 40 bytes, even.
#[test]
fn a_long_non_cs_first_term_is_read_through_the_bound() {
    let sentence = "the character set is not stored as CS, so it is not applied";
    let mut padded = b"ISO_IR 6".to_vec();
    padded.extend_from_slice(&[b' '; 40]);
    let mut long_term = b"ISO_IR 6".to_vec();
    long_term.extend_from_slice(&[b' '; 31]);
    long_term.push(b'X');
    for vr in [*b"UN", *b"OB", *b"LO", *b"UT"] {
        let declaration = |value: &[u8]| {
            if vr == *b"LO" {
                explicit_element((0x0008, 0x0005), vr, value)
            } else {
                long_explicit_element((0x0008, 0x0005), vr, value)
            }
        };
        assert_eq!(
            notices_of(&declaration(&padded)),
            Vec::<(String, String)>::new(),
            "{vr:?} padded"
        );
        assert_eq!(
            notices_of(&declaration(&long_term)),
            [("(0008,0005)".to_owned(), sentence.to_owned())],
            "{vr:?} long"
        );
    }
}

/// Lead ruling on pass 4's open case. A byte the set in force cannot decode
/// is written by dicom-encoding's trap as a backslash and three octal digits.
/// Here the record's own ISO_IR 192 leaks, so its Latin-1 name, D6 being
/// invalid UTF-8 there, is read as that form, and the top-level ISO_IR 100
/// that would decode it is named as coming after it. The value is 13 bytes
/// and a pad space, 14, even.
#[test]
fn text_the_trap_wrote_before_the_top_level_declaration_is_named() {
    let mut record = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    record.extend(explicit_element(
        (0x0010, 0x0010),
        *b"PN",
        b"\xd6hrstr\xf6m^Sven ",
    ));
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100"));
    let name = value_at(&data, "(0004,1220)[0].(0010,0010)");
    assert!(
        name.contains("\\326"),
        "the trap form is what the row shows: {name}"
    );
    assert!(
        notices_of(&data).contains(&("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned())),
        "{:?}",
        notices_of(&data)
    );

    // Review passes 5 and 6. The trap writes the octal digits of one byte
    // of 0x80 or above, so the first digit is 2 or 3 (dicom-encoding 0.10.0
    // `text.rs` lines 329 to 343). A Text Value (0040,A160), a UT, holding a
    // backslash and 401 or 101 cannot be the trap's form and is silent. One
    // holding a backslash and 201 could be, so it is named, which is the
    // deliberately conservative false notice the ruling accepts. Each UT is
    // 6 bytes, even, read under the default before a top-level ISO_IR 192.
    for (text, expected) in [
        (&b"AB\\401"[..], Vec::new()),
        (&b"AB\\101"[..], Vec::new()),
        (
            &b"AB\\201"[..],
            vec![("(0008,0005)".to_owned(), EARLIER_TEXT.to_owned())],
        ),
    ] {
        let mut data = directory_records(&[patient_record(&long_explicit_element(
            (0x0040, 0xA160),
            *b"UT",
            text,
        ))]);
        data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
        assert_eq!(notices_of(&data), expected, "{text:?}");
    }
}

/// A top-level data set declaring `set`, then a Patient's Name (0010,0010)
/// PN and a Patient Comments (0010,4000) LT holding `pn` and `lt`.
fn declared_name_and_comment(set: &[u8], pn: &[u8], lt: &[u8]) -> Vec<u8> {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", set);
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", pn));
    data.extend(explicit_element((0x0010, 0x4000), *b"LT", lt));
    data
}

/// Review pass 7, S3, probe A1. PS3.5 6.1 admits only bytes the declared
/// repertoire represents. ISO_IR 192 is UTF-8 (PS3.3 C.12.1.1.2), where D6
/// is a two-byte lead that needs a continuation byte 80 to BF, and the 20
/// after it is not one, so D6 is no character of the set in force. The PN
/// and the LT both hold `41 42 D6 20`, 4 bytes, even. Each shows `AB`, then
/// the octal digits of D6, 326, after a backslash, the pad trimmed per
/// PS3.5 6.2, which is not the stored text, so each gets the notice at its
/// own path. The PN holds no stored 0x5C, so it is one value, VM 1.
#[test]
fn an_undecodable_byte_under_the_set_in_force_is_named() {
    let bytes = b"AB\xd6 ";
    let data = declared_name_and_comment(b"ISO_IR 192", bytes, bytes);
    let parsed = parsed(&data);
    let rows = rows_of(&parsed);
    for path in ["(0010,0010)", "(0010,4000)"] {
        let row = row_at(&rows, path);
        assert_eq!(row.value, "AB\\326", "{path}");
        assert_eq!(row.vm, Some(1), "{path}");
    }
    assert_eq!(
        notices_of(&data),
        [
            ("(0010,0010)".to_owned(), UNDECODABLE_BYTE.to_owned()),
            ("(0010,4000)".to_owned(), UNDECODABLE_BYTE.to_owned()),
        ]
    );
    // The notice follows its own element directly.
    let at = rows.iter().position(|row| row.tag == "(0010,4000)");
    assert_eq!(
        at.and_then(|at| rows.get(at + 1)).map(|row| row.kind),
        Some(RowKind::Notice)
    );
}

/// Review pass 7, S3, probe A2, and the two sets the trap check exempts,
/// the default and ISO_IR 100.
/// - Under ISO_IR 192 an LT holding the ASCII bytes `AB\326`, 6 bytes,
///   shows the same cell as A1. LT keeps a stored backslash as a character
///   of its one value (PS3.5 6.2), and the decoded object keeps no stored
///   bytes, so the walk cannot tell it from A1 and names it too. That false
///   notice is the conservative side the S3 ruling's fallback accepts.
/// - A PN holding the same 6 bytes is two values, `AB` and `326`, VM 2,
///   because 5C is the PN value delimiter (PS3.5 6.4), so neither value
///   holds a backslash and the row is silent.
/// - ISO_IR 100 is ISO 8859-1, which gives every byte 20 to 7E and A0 to FF
///   a character (PS3.3 C.12.1.1.2), so A1's bytes show `ABÖ` and nothing
///   is undecodable, and the literal `AB\326` is stored text. Both are
///   silent.
/// - dicom-rs reads the default repertoire with no declaration as ISO
///   8859-1 too, so both values read the same way there. Review pass 8, S1:
///   the default repertoire has no byte above 0x7F (PS3.5 6.1.2.1), so the
///   PN holding D6 gets the outside-repertoire notice, and the literal LT
///   stays silent.
#[test]
fn decodable_text_that_spells_the_trap_form() {
    let literal = b"AB\\326";
    let data = declared_name_and_comment(b"ISO_IR 192", literal, literal);
    let parsed = parsed(&data);
    let rows = rows_of(&parsed);
    let name = row_at(&rows, "(0010,0010)");
    assert_eq!((name.value.as_str(), name.vm), ("AB\\326", Some(2)));
    let comment = row_at(&rows, "(0010,4000)");
    assert_eq!((comment.value.as_str(), comment.vm), ("AB\\326", Some(1)));
    assert_eq!(
        notices_of(&data),
        [("(0010,4000)".to_owned(), UNDECODABLE_BYTE.to_owned())]
    );

    let latin1 = declared_name_and_comment(b"ISO_IR 100", b"AB\xd6 ", literal);
    assert_eq!(value_at(&latin1, "(0010,0010)"), "AB\u{d6}");
    assert_eq!(value_at(&latin1, "(0010,4000)"), "AB\\326");
    assert_eq!(notices_of(&latin1), Vec::<(String, String)>::new());

    let mut default = explicit_element((0x0010, 0x0010), *b"PN", b"AB\xd6 ");
    default.extend(explicit_element((0x0010, 0x4000), *b"LT", literal));
    assert_eq!(value_at(&default, "(0010,0010)"), "AB\u{d6}");
    assert_eq!(notices_of(&default), [outside("(0010,0010)")]);
}

/// A top-level data set declaring `set`, then a Patient ID (0010,0020), an
/// LO, holding `lo`. Each caller pads both to an even length with 0x20,
/// which PS3.5 6.2 trims from both VRs.
fn declared_lo(set: &[u8], lo: &[u8]) -> Vec<u8> {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", set);
    data.extend(explicit_element((0x0010, 0x0020), *b"LO", lo));
    data
}

/// Review pass 8, S2, mutation M1. ISO 2022 IR 87 is JIS X 0208 reached by
/// `ESC $ B`, two bytes per character, each 21 to 7E (PS3.3 C.12.1.1.2
/// Table C.12-4, PS3.5 6.1.2.5.3). The LO `41 1B 24 42 21 1B 28 42`,
/// 8 bytes, even, ends its JIS X 0208 run on the lone byte 21 before
/// `ESC ( B`, so the run holds no whole character. The ISO 2022 JP decoder
/// (encoding 0.2.33 `codec/japanese.rs`, its Lead0208 and Trail0208 states)
/// reads 21 1B as one pair, which is no character, so the trap writes 041
/// for 21. It stays in JIS X 0208, where 28 42 is no character either, so
/// the trap writes 050 for 28. The first digit 0 is below 2, and the row is
/// named.
#[test]
fn a_lone_jis_x_0208_byte_under_iso_2022_ir_87_is_named() {
    let data = declared_lo(b"ISO 2022 IR 87", b"A\x1b$B!\x1b(B");
    assert_eq!(value_at(&data, "(0010,0020)"), "A\\041\\050");
    assert_eq!(
        notices_of(&data),
        [("(0010,0020)".to_owned(), UNDECODABLE_BYTE.to_owned())]
    );
}

/// Review pass 8, S2, mutation M2. ISO_IR 109 is ISO 8859-3 (PS3.3
/// C.12.1.1.2 Table C.12-2), which assigns no character at A5. The LO
/// `41 A5`, 2 bytes, even, shows `A` and the trap's 245, and is named.
#[test]
fn an_unassigned_iso_8859_3_byte_is_named() {
    let data = declared_lo(b"ISO_IR 109", b"A\xa5");
    assert_eq!(value_at(&data, "(0010,0020)"), "A\\245");
    assert_eq!(
        notices_of(&data),
        [("(0010,0020)".to_owned(), UNDECODABLE_BYTE.to_owned())]
    );
}

/// Review pass 8, S2, mutation M5. A directory record declares ISO_IR 192,
/// which leaks, and the top-level Specific Character Set (0008,0005) after
/// it is stored as LO, `ISO_IR 100` then D6 and a pad, 12 bytes. An LO is
/// decoded under the set in force, ISO_IR 192, where D6 is a lead byte with
/// no continuation (PS3.5 6.1), so the declaration's own value shows the
/// trap's 326 and is named first. Then the not-CS notice follows, because
/// its first term read as CS, `ISO_IR 100`, differs from the set in force.
#[test]
fn a_declaration_stored_as_lo_names_its_own_undecodable_byte() {
    let record = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element(
        (0x0008, 0x0005),
        *b"LO",
        b"ISO_IR 100\xd6 ",
    ));
    assert_eq!(value_at(&data, "(0008,0005)"), "ISO_IR 100\\326");
    assert_eq!(
        notices_of(&data),
        [
            ("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned()),
            ("(0008,0005)".to_owned(), UNDECODABLE_BYTE.to_owned()),
            (
                "(0008,0005)".to_owned(),
                "the character set is not stored as CS, so it is not applied".to_owned()
            ),
        ]
    );
}

/// Review pass 8, S1. PS3.5 6.1 admits only characters of the declared
/// repertoire, and dicom-encoding 0.10.0 decodes several sets with a wider
/// codec, so a character only that codec has is named. Each case is one
/// declaration and one LO, both padded even with 0x20, the byte ranges from
/// PS3.3 C.12.1.1.2 Tables C.12-2 and C.12-4 and PS3.5 6.1.2.1:
/// - The default has no byte above 0x7F, so D6 is outside.
/// - ISO_IR 100's G1 is A0 to FF, so the C1 byte 93 is outside and D6 is in.
/// - ISO_IR 13, JIS X 0201, has the katakana A1 to DF only above 0x7F, so
///   B6 is in, and 80 and the double-byte 81E0 and 8790 are outside.
/// - ISO_IR 166, TIS 620, has no byte 80 to 9F, so 85 is outside and A1 in.
/// - ISO_IR 149 and GB2312 put KS X 1001 and GB 2312 at two bytes A1 to FE,
///   so B0A1 is in and 8141, a lead below A1, and B0A0, a trail below A1,
///   are outside. Under GB2312 the single byte 80 is outside too.
/// - ISO_IR 100's C1 runs 80 to 9F, so both edges 80 and 9F are outside and
///   A0 is in. ISO_IR 166's gap runs 80 to 9F, so both edges 80 and 9F and
///   the inner 97 are outside.
/// - ISO 2022 IR 6 is the default repertoire as well, so D6 is outside.
/// - GBK has the region 81 to FE then 40 to FE, so 8140 is in. It has no
///   single byte 80 and no four-byte sequence, so 80 and 81308130 are out.
/// - GB18030 has the four-byte 81308130 and has no single byte 80.
/// - ISO_IR 192 is UTF-8, so C3 96 is in.
#[test]
fn characters_outside_the_declared_repertoire_are_named() {
    // Each case is the declaration, the LO, and whether the LO is named.
    let cases: [(&[u8], &[u8], bool); 30] = [
        (b"", b"A\xd6", true),
        (b"ISO_IR 100", b"A\x93", true),
        (b"ISO_IR 100", b"A\xd6", false),
        (b"ISO_IR 13 ", b"A\xb6", false),
        (b"ISO_IR 13 ", b"A\x80", true),
        (b"ISO_IR 13 ", b"A\x81\xe0 ", true),
        (b"ISO_IR 13 ", b"A\x87\x90 ", true),
        (b"ISO_IR 166", b"A\x85", true),
        (b"ISO_IR 166", b"A\xa1", false),
        (b"ISO_IR 149", b"\xb0\xa1", false),
        (b"ISO_IR 149", b"\x81\x41", true),
        (b"GB2312", b"\xb0\xa1", false),
        (b"GB2312", b"\x81\x40", true),
        (b"GB2312", b"A\x80", true),
        (b"GBK ", b"\x81\x40", false),
        (b"GBK ", b"A\x80", true),
        (b"GBK ", b"\x81\x30\x81\x30", true),
        (b"GB18030 ", b"\x81\x30\x81\x30", false),
        (b"GB18030 ", b"A\x80", true),
        (b"ISO_IR 192", b"A\xc3\x96 ", false),
        (b"ISO_IR 6", b"AB", false),
        (b"ISO_IR 144", b"A\xd6", false),
        // Review pass 9, S7, the range boundaries.
        (b"ISO_IR 100", b"A\x80", true),
        (b"ISO_IR 100", b"A\x9f", true),
        (b"ISO_IR 100", b"A\xa0", false),
        (b"ISO_IR 166", b"A\x80", true),
        (b"ISO_IR 166", b"A\x97", true),
        (b"ISO_IR 166", b"A\x9f", true),
        (b"ISO_IR 149", b"\xb0\xa0", true),
        (b"ISO 2022 IR 6 ", b"A\xd6", true),
    ];
    for (set, lo, named) in cases {
        let data = if set.is_empty() {
            explicit_element((0x0010, 0x0020), *b"LO", lo)
        } else {
            declared_lo(set, lo)
        };
        let expected = if named {
            vec![outside("(0010,0020)")]
        } else {
            Vec::new()
        };
        assert_eq!(notices_of(&data), expected, "{set:?} {lo:?}");
    }
    // Windows-31J reads 81E0 and 8790 as one character, U+2252, so the two
    // stored values show the same text. Each is named, so neither is shown
    // silently as the other.
    assert_eq!(
        value_at(&declared_lo(b"ISO_IR 13 ", b"A\x81\xe0 "), "(0010,0020)"),
        "A\u{2252}"
    );
    assert_eq!(
        value_at(&declared_lo(b"ISO_IR 13 ", b"A\x87\x90 "), "(0010,0020)"),
        "A\u{2252}"
    );
}

/// Review pass 8, S1. `ISO 2022 IR 13\ISO 2022 IR 87` declares JIS X 0201
/// with JIS X 0208 as an extension (PS3.3 C.12.1.1.2 Table C.12-3). dicom-rs
/// applies only the first term, so the declaration gets the code extension
/// notice. The name holds the katakana B6, then `ESC $ B`, the JIS X 0208
/// pair 3B 33, `ESC ( J` and a pad, 10 bytes, even. Every byte above 0x7F is
/// JIS X 0201 katakana, and the JIS X 0208 bytes are 7-bit, so nothing is
/// outside the high-byte repertoire and the name gets no notice of its own.
#[test]
fn an_iso_2022_ir_13_extension_keeps_its_katakana_silent() {
    let data = declared_lo(b"ISO 2022 IR 13\\ISO 2022 IR 87 ", b"\xb6\x1b$B;3\x1b(J ");
    assert_eq!(
        notices_of(&data),
        [(
            "(0008,0005)".to_owned(),
            "code extensions not applied".to_owned()
        )]
    );
}

/// Review pass 8, S1, rebuilt on review pass 9, S6. GB2312 and GBK share
/// dicom-rs's one codec, so a nested GBK inside a GB2312 instance does not
/// change the set in force and gets no leak notice. PS3.5 6.1 scopes the
/// nested GBK to its item, so 8140, a GBK character outside GB 2312's two
/// bytes A1 to FE, is silent in the item. After the item the set in force is
/// unchanged and GB2312 applies again, so the same 8140 is named there. Each
/// LO is 2 bytes, the nested declaration 4.
#[test]
fn a_nested_gbk_is_scoped_to_its_item() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"GB2312");
    let mut nested = explicit_element((0x0008, 0x0005), *b"CS", b"GBK ");
    nested.extend(explicit_element((0x0010, 0x0020), *b"LO", b"\x81\x40"));
    data.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&nested),
    ));
    data.extend(explicit_element((0x0070, 0x0084), *b"PN", b"\x81\x40"));
    assert_eq!(notices_of(&data), [outside("(0070,0084)")]);
}

/// Review pass 9, S1. GB 2312-80, as ISO-IR 58 registers it, assigns 7445 of
/// the 8836 pairs A1 to FE by A1 to FE (PS3.3 C.12.1.1.2 Table C.12-4 gives
/// it as G1). Rows 1 to 9 hold symbols, numerals, kana, Greek, Cyrillic,
/// pinyin, bopomofo and box drawing with gaps, rows 10 to 15 and 88 to 94
/// are empty, rows 16 to 55 hold the 3755 level 1 hanzi, the last at row 55
/// position 89, and rows 56 to 87 the 3008 level 2 hanzi. dicom-rs decodes
/// GB2312 with the GBK codec, which maps every pair. The first and last
/// position of each assigned run is silent. Each named pair sits just
/// outside a run: A2A1 is GBK's small roman numeral one, A8BB GBK's latin
/// alpha, A6E0 a GBK vertical form, AAA1 user-defined area, D7FA after row
/// 55's last hanzi, and F8A1 row 88. Each LO is the pair alone, 2 bytes.
#[test]
fn gb2312_names_the_pairs_gb_2312_does_not_assign() {
    let silent: [[u8; 2]; 34] = [
        [0xa1, 0xa1],
        [0xa1, 0xfe],
        [0xa2, 0xb1],
        [0xa2, 0xe2],
        [0xa2, 0xe5],
        [0xa2, 0xee],
        [0xa2, 0xf1],
        [0xa2, 0xfc],
        [0xa3, 0xa1],
        [0xa3, 0xfe],
        [0xa4, 0xa1],
        [0xa4, 0xf3],
        [0xa5, 0xa1],
        [0xa5, 0xf6],
        [0xa6, 0xa1],
        [0xa6, 0xb8],
        [0xa6, 0xc1],
        [0xa6, 0xd8],
        [0xa7, 0xa1],
        [0xa7, 0xc1],
        [0xa7, 0xd1],
        [0xa7, 0xf1],
        [0xa8, 0xa1],
        [0xa8, 0xba],
        [0xa8, 0xc5],
        [0xa8, 0xe9],
        [0xa9, 0xa4],
        [0xa9, 0xef],
        [0xb0, 0xa1],
        [0xd6, 0xfe],
        [0xd7, 0xa1],
        [0xd7, 0xf9],
        [0xd8, 0xa1],
        [0xf7, 0xfe],
    ];
    let named: [[u8; 2]; 24] = [
        [0xa2, 0xa1],
        [0xa2, 0xb0],
        [0xa2, 0xe4],
        [0xa2, 0xef],
        [0xa2, 0xf0],
        [0xa2, 0xfd],
        [0xa4, 0xf4],
        [0xa5, 0xf7],
        [0xa6, 0xb9],
        [0xa6, 0xc0],
        [0xa6, 0xd9],
        [0xa6, 0xe0],
        [0xa7, 0xc2],
        [0xa7, 0xd0],
        [0xa7, 0xf2],
        [0xa8, 0xbb],
        [0xa8, 0xc4],
        [0xa8, 0xea],
        [0xa9, 0xa3],
        [0xa9, 0xf0],
        [0xaa, 0xa1],
        [0xaf, 0xfe],
        [0xd7, 0xfa],
        [0xf8, 0xa1],
    ];
    for pair in silent {
        let data = declared_lo(b"GB2312", &pair);
        assert_eq!(
            notices_of(&data),
            Vec::<(String, String)>::new(),
            "{pair:02X?}"
        );
    }
    for pair in named {
        let data = declared_lo(b"GB2312", &pair);
        assert_eq!(notices_of(&data), [outside("(0010,0020)")], "{pair:02X?}");
    }
}

/// Review pass 9, S2. ISO 2022 IR 87 as the one term is JIS X 0208 reached
/// by `ESC $ B`, with ISO-IR 6 as G0 (PS3.3 C.12.1.1.2 Table C.12-4, PS3.5
/// 6.1.2.5.3). JIS X 0201 katakana is ISO 2022 IR 13 and JIS X 0212 is
/// ISO 2022 IR 159, each its own term, and JIS X 0208 assigns rows 1 to 8
/// and 16 to 84 only. Each LO is `A`, the escape, the bytes and `ESC ( B`,
/// padded even with 0x20:
/// - `ESC ( I` and 31, a JIS X 0201 katakana, is named.
/// - `ESC $ ( D` and 30 21, a JIS X 0212 hanzi, is named.
/// - `ESC $ B` and 2D 21, row 13, and 79 21, row 89, are named.
/// - `ESC $ B` and 30 21, the first of row 16, 28 40, the last of row 8,
///   and 74 26, the last of row 84, are silent.
/// - Review pass 11, S2. `ESC $ ( D` and 22 37, the JIS X 0212 tilde, is
///   silent. This pins encoding 0.2.33's index, which reads it as U+FF5E
///   and encodes that again at `ESC $ B` 21 41, so it is a known silent
///   collision, not a reading of the standard.
#[test]
fn iso_2022_ir_87_names_what_jis_x_0208_does_not_have() {
    let cases: [(&[u8], bool); 8] = [
        (b"A\x1b(I1\x1b(B", true),
        (b"A\x1b$(D0!\x1b(B", true),
        (b"A\x1b$B-!\x1b(B ", true),
        (b"A\x1b$By!\x1b(B ", true),
        (b"A\x1b$B0!\x1b(B ", false),
        (b"A\x1b$B(@\x1b(B ", false),
        (b"A\x1b$Bt&\x1b(B ", false),
        (b"A\x1b$(D\"7\x1b(B", false),
    ];
    for (lo, named) in cases {
        let data = declared_lo(b"ISO 2022 IR 87", lo);
        let expected = if named {
            vec![outside("(0010,0020)")]
        } else {
            Vec::new()
        };
        assert_eq!(notices_of(&data), expected, "{lo:02X?}");
    }
}

/// One case of [`the_default_only_vrs_are_read_against_the_default`]: the
/// declaration, the VR, the value, and whether it is named.
type DefaultOnlyCase = (&'static [u8], [u8; 2], &'static [u8], bool);

/// Review pass 9, S3. PS3.3 C.12.1.1.2 applies Specific Character Set to
/// SH, LO, ST, PN, LT, UC and UT only. PS3.5 6.2 limits DA, DS, DT, IS, TM
/// and UI to the default repertoire and UR to a subset of it, and the
/// default has no character above U+007F (PS3.5 6.1.2.1). dicom-rs decodes
/// those seven with the set in force, so under ISO_IR 192 the stored C3 A9
/// shows `é`, and under ISO_IR 100 the stored E9 does too. Each is named.
/// The same bytes in LO, SH and UT, which the declaration does apply to,
/// are silent. Each value is 4 or 8 bytes, even. Review pass 10, S1: the
/// seven get the default-only sentence, because `é` is inside the set in
/// force and outside only the default repertoire their VR allows.
#[test]
fn the_default_only_vrs_are_read_against_the_default() {
    let tag = (0x0018, 0x0050);
    let cases: [DefaultOnlyCase; 11] = [
        (b"ISO_IR 192", *b"DS", b"1\xc3\xa9 ", true),
        (b"ISO_IR 192", *b"UI", b"1.\xc3\xa9", true),
        (b"ISO_IR 192", *b"DA", b"1\xc3\xa9 ", true),
        (b"ISO_IR 192", *b"DT", b"1\xc3\xa9 ", true),
        (b"ISO_IR 192", *b"IS", b"1\xc3\xa9 ", true),
        (b"ISO_IR 192", *b"TM", b"1\xc3\xa9 ", true),
        (b"ISO_IR 100", *b"UR", b"http://\xe9", true),
        (b"ISO_IR 100", *b"UI", b"1.\xe9 ", true),
        (b"ISO_IR 192", *b"LO", b"1\xc3\xa9 ", false),
        (b"ISO_IR 192", *b"SH", b"1\xc3\xa9 ", false),
        (b"ISO_IR 100", *b"UT", b"http://\xe9", false),
    ];
    for (set, vr, value, named) in cases {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", set);
        data.extend(element_of_vr(tag, vr, value));
        let expected = if named {
            vec![outside_default("(0018,0050)")]
        } else {
            Vec::new()
        };
        let name = String::from_utf8_lossy(&vr).into_owned();
        assert_eq!(notices_of(&data), expected, "{name}");
    }
}

/// Review pass 9, S4. PS3.5 6.1.2.5.3 makes the default repertoire active
/// when value 1 of Specific Character Set is missing. Inside an ISO_IR 100
/// instance, one item holds a zero-length declaration and the next a
/// declaration of two spaces, and each holds the name `41 E9`, 2 bytes.
/// dicom-rs keeps ISO_IR 100 in force and shows `Aé`, but E9 is outside the
/// default, so each item's name is named. PS3.5 6.1 scopes each declaration
/// to its item, so the same name read after both is silent.
///
/// Review pass 10, S3. The rule holds at the top level too. A DICOMDIR
/// record declares GB2312 and leaks, then a zero-length top-level
/// declaration makes the default the repertoire of the whole data set, so
/// the top-level name B0A1, shown as GBK decodes it, is named.
#[test]
fn an_empty_first_term_is_the_default_repertoire() {
    let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    let mut items = Vec::new();
    for declaration in [&b""[..], &b"  "[..]] {
        let mut nested = explicit_element((0x0008, 0x0005), *b"CS", declaration);
        nested.extend(explicit_element((0x0010, 0x0010), *b"PN", b"A\xe9"));
        items.extend(item(&nested));
    }
    data.extend(long_explicit_element((0x0040, 0xA730), *b"SQ", &items));
    data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", b"A\xe9"));
    assert_eq!(value_at(&data, "(0040,A730)[0].(0010,0010)"), "A\u{e9}");
    assert_eq!(
        notices_of(&data),
        [
            outside("(0040,A730)[0].(0010,0010)"),
            outside("(0040,A730)[1].(0010,0010)")
        ]
    );

    let record = explicit_element((0x0008, 0x0005), *b"CS", b"GB2312");
    let mut data = directory_records(&[patient_record(&record)]);
    data.extend(explicit_element((0x0008, 0x0005), *b"CS", b""));
    data.extend(explicit_element((0x0010, 0x0010), *b"PN", b"\xb0\xa1"));
    assert_eq!(
        notices_of(&data),
        [
            ("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned()),
            outside("(0010,0010)")
        ]
    );
}

/// Review pass 9, S6. GBK and GB2312 share dicom-rs's one codec, and PS3.5
/// 6.1 scopes a nested declaration to its item, so each element is read
/// against the declaration that scopes it. 8140 is a GBK character outside
/// GB 2312's two bytes A1 to FE, and B0A1 is in both.
/// - Two DICOMDIR records declare GB2312 and then GBK. The first changes the
///   set in force and leaks. The second record's 8140 is GBK and is silent.
/// - A GBK instance holds an item declaring GB2312 with B0A1, then a
///   top-level 8140, which is GBK again and silent.
/// - The same with 8140 inside the GB2312 item names the item's value only.
/// - A record declares GB2312 and leaks, then the top-level GBK applies to
///   the top-level 8140 after it, which is silent.
/// - Review pass 10, S3, three levels. A GB2312 instance holds an item
///   declaring GBK, whose nested item declares GB2312 again. The 8140 in
///   the nested GB2312 item is named, the 8140 in the GBK item after the
///   nested item is GBK and is silent, and the top-level 8140 is named.
///   The other direction, GBK, GB2312 then GBK, names only the 8140 in the
///   GB2312 item after the nested item, and the nested and top-level ones
///   are silent.
///
/// Each declaration is 6 or 4 bytes and each value 2.
#[test]
fn a_same_codec_declaration_is_scoped_to_its_item() {
    let declare = |set: &[u8], rest: &[u8]| {
        let mut bytes = explicit_element((0x0008, 0x0005), *b"CS", set);
        bytes.extend_from_slice(rest);
        bytes
    };
    let leak = ("(0004,1220)[0].(0008,0005)".to_owned(), LEAK.to_owned());

    let name = |value: &[u8]| explicit_element((0x0010, 0x0010), *b"PN", value);
    let data = directory_records(&[
        patient_record(&declare(b"GB2312", &name(b"\xb0\xa1"))),
        patient_record(&declare(b"GBK ", &name(b"\x81\x40"))),
    ]);
    assert_eq!(notices_of(&data), std::slice::from_ref(&leak));

    for (inner, expected) in [
        (&b"\xb0\xa1"[..], Vec::new()),
        (
            &b"\x81\x40"[..],
            vec![outside("(0040,A730)[0].(0010,0020)")],
        ),
    ] {
        let nested = declare(
            b"GB2312",
            &explicit_element((0x0010, 0x0020), *b"LO", inner),
        );
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"GBK ");
        data.extend(long_explicit_element(
            (0x0040, 0xA730),
            *b"SQ",
            &item(&nested),
        ));
        data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", b"\x81\x40"));
        assert_eq!(notices_of(&data), expected, "{inner:02X?}");
    }

    let mut data = directory_records(&[patient_record(&declare(b"GB2312", &[]))]);
    data.extend(declare(b"GBK ", &name(b"\x81\x40")));
    assert_eq!(notices_of(&data), [leak]);

    let gbk_char = b"\x81\x40";
    for (top, middle, inner, expected) in [
        (
            &b"GB2312"[..],
            &b"GBK "[..],
            &b"GB2312"[..],
            vec![
                outside("(0040,A730)[0].(0040,A731)[0].(0010,0020)"),
                outside("(0070,0084)"),
            ],
        ),
        (
            &b"GBK "[..],
            &b"GB2312"[..],
            &b"GBK "[..],
            vec![outside("(0040,A730)[0].(0070,0084)")],
        ),
    ] {
        let nested = declare(inner, &explicit_element((0x0010, 0x0020), *b"LO", gbk_char));
        let mut middle_item = declare(
            middle,
            &long_explicit_element((0x0040, 0xA731), *b"SQ", &item(&nested)),
        );
        middle_item.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", gbk_char));
        let mut data = declare(
            top,
            &long_explicit_element((0x0040, 0xA730), *b"SQ", &item(&middle_item)),
        );
        data.extend(explicit_element(CONTENT_CREATOR_NAME, *b"PN", gbk_char));
        let name = String::from_utf8_lossy(top).into_owned();
        assert_eq!(notices_of(&data), expected, "{name}");
    }
}

/// Lead ruling after review pass 9. JIS X 0208-1983, the edition ISO-IR 87
/// registers, which PS3.3 C.12.1.1.2 Table C.12-4 names for ISO 2022 IR 87,
/// assigns rows 1 to 8 with gaps, the full rows 16 to 46 and 48 to 83, row
/// 47 to position 51 and row 84 to position 4. The 1990 edition adds row 84
/// positions 5 and 6, which the C.12.1.1.2 Note keeps inside. Each LO is
/// `A`, `ESC $ B`, one pair, `ESC ( B` and a pad, 10 bytes, even.
/// - The first and last cell of each assigned run is silent, except that
///   the run from 225C is tested at 225D, because an LO is multi-valued and
///   dicom-rs splits it at the byte 5C before decoding (PS3.5 6.4).
/// - A cell just outside a run is not JIS X 0208. The ISO-2022-JP decoder's
///   index has no character there either, so the trap writes the pair and
///   the undecodable-byte notice names it (PS3.5 6.1).
#[test]
fn iso_2022_ir_87_reads_pairs_against_the_jis_x_0208_cells() {
    let lo = |pair: [u8; 2]| {
        let mut lo = b"A\x1b$B".to_vec();
        lo.extend_from_slice(&pair);
        lo.extend_from_slice(b"\x1b(B ");
        lo
    };
    let silent: [[u8; 2]; 40] = [
        [0x21, 0x21],
        [0x21, 0x7e],
        [0x22, 0x2e],
        [0x22, 0x3a],
        [0x22, 0x41],
        [0x22, 0x4a],
        [0x22, 0x50],
        [0x22, 0x5d],
        [0x22, 0x6a],
        [0x22, 0x72],
        [0x22, 0x79],
        [0x22, 0x7e],
        [0x23, 0x30],
        [0x23, 0x39],
        [0x23, 0x41],
        [0x23, 0x5a],
        [0x23, 0x61],
        [0x23, 0x7a],
        [0x24, 0x21],
        [0x24, 0x73],
        [0x25, 0x21],
        [0x25, 0x76],
        [0x26, 0x21],
        [0x26, 0x38],
        [0x26, 0x41],
        [0x26, 0x58],
        [0x27, 0x21],
        [0x27, 0x41],
        [0x27, 0x51],
        [0x27, 0x71],
        [0x28, 0x21],
        [0x28, 0x40],
        [0x30, 0x21],
        [0x4e, 0x7e],
        [0x4f, 0x21],
        [0x4f, 0x53],
        [0x50, 0x21],
        [0x73, 0x7e],
        [0x74, 0x21],
        [0x74, 0x26],
    ];
    let unassigned: [[u8; 2]; 10] = [
        [0x22, 0x2f],
        [0x22, 0x7d],
        [0x23, 0x21],
        [0x23, 0x7b],
        [0x24, 0x74],
        [0x26, 0x39],
        [0x27, 0x42],
        [0x28, 0x41],
        [0x4f, 0x54],
        [0x74, 0x27],
    ];
    for pair in silent {
        let data = declared_lo(b"ISO 2022 IR 87", &lo(pair));
        assert_eq!(
            notices_of(&data),
            Vec::<(String, String)>::new(),
            "{pair:02X?}"
        );
    }
    for pair in unassigned {
        let data = declared_lo(b"ISO 2022 IR 87", &lo(pair));
        assert_eq!(
            notices_of(&data),
            [("(0010,0020)".to_owned(), UNDECODABLE_BYTE.to_owned())],
            "{pair:02X?}"
        );
    }
}

/// The recorded-order flag a caller passes joins the parse's own flag. An
/// ascending parse carries the notice row when the caller passes the flag a
/// video source's preparation recorded, and does not when the caller passes
/// false, which is [`metadata_rows_json_parsed`]. An out-of-order parse
/// carries the notice either way, because its own flag already holds.
#[test]
fn the_recorded_order_flag_joins_the_parse_flag() {
    let mut ascending_data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    ascending_data.extend(explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN"));
    let ascending = parsed(&ascending_data);
    assert!(!ascending.tags_out_of_order());

    let mut shuffled_data = explicit_element((0x0010, 0x0010), *b"PN", b"SMITH^JOHN");
    shuffled_data.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    let shuffled = parsed(&shuffled_data);
    assert!(shuffled.tags_out_of_order());

    let recorded = metadata_rows_json_parsed_with_recorded_order(&ascending, true);
    assert!(recorded.contains(OUT_OF_ORDER), "{recorded}");
    assert!(recorded.contains("\"kind\":\"notice\""), "{recorded}");

    let unrecorded = metadata_rows_json_parsed_with_recorded_order(&ascending, false);
    assert!(!unrecorded.contains(OUT_OF_ORDER), "{unrecorded}");
    assert!(!unrecorded.contains("\"kind\":\"notice\""), "{unrecorded}");
    assert_eq!(unrecorded, metadata_rows_json_parsed(&ascending));

    let own = metadata_rows_json_parsed_with_recorded_order(&shuffled, false);
    assert!(own.contains(OUT_OF_ORDER), "{own}");
    assert!(own.contains("\"kind\":\"notice\""), "{own}");
    assert_eq!(own, metadata_rows_json_parsed(&shuffled));

    let both = metadata_rows_json_parsed_with_recorded_order(&shuffled, true);
    assert!(both.contains(OUT_OF_ORDER), "{both}");
    assert_eq!(both.matches("\"kind\":\"notice\"").count(), 1, "{both}");
}
