//! The F-250 comparison fixtures.
//!
//! Every expected row is hand-computed from the plan's equality rule before
//! the code, with the working shown in each test. The text rules come from
//! PS3.5 6.2, the value multiplicity from PS3.5 6.4 and 7.5, the sequence
//! shape from PS3.5 7.5, the private creators from PS3.5 7.8.1, and the
//! comparison carriers from PS3.18 F.2.2 and F.2.5. The bytes are synthetic
//! and carry no patient data. Every padded value carries the PS3.5 pad,
//! because a single odd value length cannot pass `parse_part10`.

use ocelli_dicom::{MAX_HEADER_ROWS, MetadataRow, RowKind, metadata_rows_parsed, parse_part10};
use ocelli_folder_viewer::{CompareError, PreviewError, compare_json};
use serde_json::Value;

const EXPLICIT_VR_LE_PADDED: &[u8] = b"1.2.840.10008.1.2.1\0";
const SOP_CLASS_UID: &[u8] = b"1.2.840.10008.5.1.4.1.1.7\0";
const DICOMDIR_SOP_CLASS_UID: &[u8] = b"1.2.840.10008.5.1.4.1.1.1\0";
const SOP_INSTANCE_UID: &[u8] = b"2.25.1";
const IMPLEMENTATION_UID: &[u8] = b"2.25.2";

/// "Öhrström^Sven" in UTF-8, 15 bytes, plus the one 0x20 pad the even-length
/// rule requires.
const UTF8_PN: &[u8] = &[
    0xc3, 0x96, 0x68, 0x72, 0x73, 0x74, 0x72, 0xc3, 0xb6, 0x6d, 0x5e, 0x53, 0x76, 0x65, 0x6e, 0x20,
];

fn fixture_u16(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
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

fn fixture_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn item(value: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xfffe_u16.to_le_bytes());
    bytes.extend_from_slice(&0xe000_u16.to_le_bytes());
    bytes.extend_from_slice(&fixture_u32(value.len()).to_le_bytes());
    bytes.extend_from_slice(value);
    bytes
}

fn file_meta(transfer_syntax: &[u8], sop_class: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(long_explicit_element((0x0002, 0x0001), *b"OB", &[0, 1]));
    body.extend(explicit_element((0x0002, 0x0002), *b"UI", sop_class));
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
    bytes.extend(file_meta(EXPLICIT_VR_LE_PADDED, SOP_CLASS_UID));
    bytes.extend_from_slice(data_set);
    bytes
}

fn part10_dicomdir(data_set: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta(EXPLICIT_VR_LE_PADDED, DICOMDIR_SOP_CLASS_UID));
    bytes.extend_from_slice(data_set);
    bytes
}

/// The plain side of every AC12 pair: one Modality element, no notices.
fn plain_data_set() -> Vec<u8> {
    explicit_element((0x0008, 0x0060), *b"CS", b"CT")
}

fn parsed(data_set: &[u8]) -> ocelli_dicom::ParsedDicom {
    let parsed = parse_part10(&part10(data_set));
    assert!(parsed.is_ok(), "the independently encoded fixture parses");
    parsed.unwrap_or_else(|_| unreachable!("asserted immediately above"))
}

fn reply_rows(json: &str) -> Vec<Value> {
    let parsed = serde_json::from_str::<Value>(json);
    assert!(parsed.is_ok(), "the compare reply is JSON: {json}");
    let parsed = parsed.unwrap_or_else(|_| unreachable!("asserted immediately above"));
    let array = parsed.as_array();
    assert!(array.is_some(), "the compare reply is an array: {json}");
    array
        .unwrap_or_else(|| unreachable!("asserted immediately above"))
        .clone()
}

fn row_at<'a>(rows: &'a [Value], tag: &str) -> &'a Value {
    let found = rows
        .iter()
        .find(|row| row.get("tag").and_then(Value::as_str) == Some(tag));
    assert!(found.is_some(), "no compare row at {tag}");
    found.unwrap_or_else(|| unreachable!("asserted immediately above"))
}

fn assert_result(row: &Value, expected: &str) {
    let tag = row.get("tag").and_then(Value::as_str).unwrap_or_default();
    assert_eq!(
        row.get("result").and_then(Value::as_str),
        Some(expected),
        "row {tag}"
    );
}

fn assert_result_null(row: &Value) {
    let tag = row.get("tag").and_then(Value::as_str).unwrap_or_default();
    let result = row.get("result");
    assert!(
        result.is_some_and(Value::is_null),
        "row {tag} result is null"
    );
}

fn assert_cell(row: &Value, side: &str, vr: &str, value: &str) {
    let tag = row.get("tag").and_then(Value::as_str).unwrap_or_default();
    let cell = row.get(side);
    assert!(cell.is_some(), "row {tag} has a {side} cell");
    let cell = cell.unwrap_or_else(|| unreachable!("asserted immediately above"));
    assert!(!cell.is_null(), "row {tag} {side} cell is not null");
    assert_eq!(
        cell.get("vr").and_then(Value::as_str),
        Some(vr),
        "row {tag}"
    );
    assert_eq!(
        cell.get("value").and_then(Value::as_str),
        Some(value),
        "row {tag}"
    );
}

fn assert_null_cell(row: &Value, side: &str) {
    let tag = row.get("tag").and_then(Value::as_str).unwrap_or_default();
    let cell = row.get(side);
    assert!(
        cell.is_some_and(Value::is_null),
        "row {tag} {side} cell is null"
    );
}

/// A Referenced Study Sequence with the given item bodies.
fn study_sequence(items: &[Vec<u8>]) -> Vec<u8> {
    let mut value = Vec::new();
    for content in items {
        value.extend(item(content));
    }
    long_explicit_element((0x0008, 0x1110), *b"SQ", &value)
}

/// The same-length OB of 66 bytes, differing only in its last byte.
fn ob_66(marker: u8) -> Vec<u8> {
    let mut bytes = vec![0_u8; 66];
    if let Some(last) = bytes.last_mut() {
        *last = marker;
    }
    bytes
}

/// The AC1 instance A bytes, in ascending tag order.
fn ac1_a() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend(explicit_element((0x0008, 0x0060), *b"CS", b"CT"));
    data.extend(explicit_element((0x0008, 0x0080), *b"LO", b"A "));
    data.extend(explicit_element((0x0008, 0x0090), *b"PN", b""));
    data.extend(study_sequence(&[
        referenced_class(b"1.2.3.4.5\0"),
        referenced_class(b"1.2.3.4.5\0"),
    ]));
    data.extend(explicit_element((0x0009, 0x0010), *b"LO", b"AAA "));
    data.extend(explicit_element((0x0009, 0x0020), *b"LO", b"BBB "));
    data.extend(explicit_element((0x0009, 0x1001), *b"LO", b"ONE "));
    data.extend(explicit_element((0x0009, 0x2001), *b"LO", b"TWO "));
    let mut long_text = vec![b'x'; 1024];
    long_text.extend_from_slice(b"A ");
    data.extend(explicit_element((0x0010, 0x4000), *b"LT", &long_text));
    data.extend(explicit_element((0x0028, 0x0030), *b"DS", b"0.7\\0.5 "));
    data.extend(explicit_element((0x0028, 0x1050), *b"DS", b"40"));
    data.extend(explicit_element((0x0028, 0x1051), *b"DS", b"400 "));
    data.extend(long_explicit_element((0x0028, 0x1200), *b"OB", &ob_66(7)));
    data.extend(long_explicit_element(
        (0x7FE0, 0x0010),
        *b"OB",
        &[0_u8; 128],
    ));
    data
}

/// The AC1 instance B bytes, in ascending tag order.
fn ac1_b() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend(explicit_element((0x0008, 0x0060), *b"CS", b"CT"));
    data.extend(explicit_element((0x0008, 0x0090), *b"PN", b""));
    data.extend(study_sequence(&[referenced_class(b"1.2.3.4.6\0")]));
    data.extend(explicit_element((0x0009, 0x0010), *b"LO", b"BBB "));
    data.extend(explicit_element((0x0009, 0x0020), *b"LO", b"AAA "));
    data.extend(explicit_element((0x0009, 0x1001), *b"LO", b"TWO "));
    data.extend(explicit_element((0x0009, 0x2001), *b"LO", b"ONE "));
    let mut long_text = vec![b'x'; 1024];
    long_text.extend_from_slice(b"B ");
    data.extend(explicit_element((0x0010, 0x4000), *b"LT", &long_text));
    data.extend(explicit_element((0x0028, 0x0030), *b"DS", b"0.7\\0.6 "));
    data.extend(explicit_element((0x0028, 0x1050), *b"DS", b"60"));
    data.extend(explicit_element((0x0028, 0x1051), *b"DS", b"400   "));
    data.extend(long_explicit_element((0x0028, 0x1200), *b"OB", &ob_66(9)));
    data.extend(long_explicit_element(
        (0x7FE0, 0x0010),
        *b"OB",
        &[0_u8; 132],
    ));
    data
}

/// One item body holding Referenced SOP Class UID (0008,1150), a UI value
/// padded to even length with its PS3.5 6.2 NUL.
fn referenced_class(uid: &[u8]) -> Vec<u8> {
    explicit_element((0x0008, 0x1150), *b"UI", uid)
}

/// The AC1 rows in their asserted order.
const AC1_ORDER: [&str; 16] = [
    "(0008,0060)",
    "(0008,0080)",
    "(0008,0090)",
    "(0008,1110)",
    "(0008,1110)[0].(0008,1150)",
    "(0008,1110)[1].(0008,1150)",
    "(0009,0010)",
    "(0009,0020)",
    "(0009,1001)",
    "(0009,2001)",
    "(0010,4000)",
    "(0028,0030)",
    "(0028,1050)",
    "(0028,1051)",
    "(0028,1200)",
    "(7FE0,0010)",
];

/// AC1. Two synthetic CT instances, A and B, planted so that every row is
/// hand-computed from the plan's rule and PS3.5 6.2 before the code.
///
/// The derivation, written before the implementation:
///
/// Planted A: DS WindowWidth 400 plus one space, 4 encoded bytes.
/// Planted B: DS WindowWidth 400 plus three spaces, 6 encoded bytes.
/// PS3.5 6.2 permits even-length trailing padding and the pad is not part
/// of the value. Both displayed texts are 400, so the ordinary row is
/// equal. DS 40 against DS 40.0 remains changed, with no numeric DS
/// equivalence.
///
/// Modality CS CT against CS CT is equal. Window Center 40 against 60 is
/// changed. Institution Name present in A and absent in B is absent-b.
/// Referring Physician's Name present empty in both is equal and rendered
/// as present-empty on both sides, a VM 0 row with an empty text, which is
/// not the absent row of an unheld tag. Pixel Spacing 0.7\0.5 against
/// 0.7\0.6 is changed, VM 2 on both sides.
///
/// The two-item against one-item Referenced Study Sequence marks the
/// sequence changed, its second item's rows absent-b, and its first item's
/// changed child row carries the path (0008,1110)[0].(0008,1150).
///
/// LT 1025 characters plus one pad, differing at character 1025: changed
/// even though both clipped cells show the same first 1024 characters.
/// OB 66 bytes, equal lengths and one differing byte: changed despite equal
/// 66-byte notes. The latter two prove full stored-value comparison, which
/// no diff of clipped header text can replace.
///
/// Two private creators reserved in swapped blocks read equal through the
/// canonical key of group, creator and low byte, and the declaration rows
/// of one creator align the same way. The rows display the A side's raw
/// path, so (0009,1001) holds A's ONE against B's ONE from (0009,2001).
///
/// Pixel Data shows both byte counts with result not compared, because the
/// walk empties the value and records only its length.
#[test]
fn ac1_rows_match_the_plan_hand_computed() {
    let json = compare_json(&part10(&ac1_a()), &part10(&ac1_b()))
        .unwrap_or_else(|error| unreachable!("the AC1 pair compares: {error:?}"));
    let rows = reply_rows(&json);
    assert_eq!(rows.len(), 16);
    for (index, tag) in AC1_ORDER.iter().enumerate() {
        let row = rows.get(index).unwrap_or_else(|| unreachable!("16 rows"));
        assert_eq!(
            row.get("tag").and_then(Value::as_str),
            Some(*tag),
            "row {index}"
        );
    }

    let modality = row_at(&rows, "(0008,0060)");
    assert_result(modality, "equal");
    assert_cell(modality, "a", "CS", "CT");
    assert_cell(modality, "b", "CS", "CT");

    let institution = row_at(&rows, "(0008,0080)");
    assert_result(institution, "absent-b");
    assert_cell(institution, "a", "LO", "A");
    assert_null_cell(institution, "b");

    let referring = row_at(&rows, "(0008,0090)");
    assert_result(referring, "equal");
    assert_cell(referring, "a", "PN", "");
    assert_cell(referring, "b", "PN", "");

    let sequence = row_at(&rows, "(0008,1110)");
    assert_result(sequence, "changed");
    assert_cell(sequence, "a", "SQ", "2 items");
    assert_cell(sequence, "b", "SQ", "1 items");

    let first_child = row_at(&rows, "(0008,1110)[0].(0008,1150)");
    assert_result(first_child, "changed");
    assert_cell(first_child, "a", "UI", "1.2.3.4.5");
    assert_cell(first_child, "b", "UI", "1.2.3.4.6");

    let second_child = row_at(&rows, "(0008,1110)[1].(0008,1150)");
    assert_result(second_child, "absent-b");
    assert_cell(second_child, "a", "UI", "1.2.3.4.5");
    assert_null_cell(second_child, "b");

    let creator_a = row_at(&rows, "(0009,0010)");
    assert_result(creator_a, "equal");
    assert_cell(creator_a, "a", "LO", "AAA");
    assert_cell(creator_a, "b", "LO", "AAA");
    let creator_b = row_at(&rows, "(0009,0020)");
    assert_result(creator_b, "equal");
    assert_cell(creator_b, "a", "LO", "BBB");
    assert_cell(creator_b, "b", "LO", "BBB");

    let data_a = row_at(&rows, "(0009,1001)");
    assert_result(data_a, "equal");
    assert_cell(data_a, "a", "LO", "ONE");
    assert_cell(data_a, "b", "LO", "ONE");
    let data_b = row_at(&rows, "(0009,2001)");
    assert_result(data_b, "equal");
    assert_cell(data_b, "a", "LO", "TWO");
    assert_cell(data_b, "b", "LO", "TWO");

    let long_text = row_at(&rows, "(0010,4000)");
    assert_result(long_text, "changed");
    // F-249's clip keeps the first 1024 characters of the trimmed value and
    // appends the suffix, so both cells read the same text.
    let clipped = format!("{} [truncated]", "x".repeat(1024));
    assert_cell(long_text, "a", "LT", &clipped);
    assert_cell(long_text, "b", "LT", &clipped);

    let spacing = row_at(&rows, "(0028,0030)");
    assert_result(spacing, "changed");
    assert_cell(spacing, "a", "DS", "0.7\\0.5");
    assert_cell(spacing, "b", "DS", "0.7\\0.6");

    let center = row_at(&rows, "(0028,1050)");
    assert_result(center, "changed");
    assert_cell(center, "a", "DS", "40");
    assert_cell(center, "b", "DS", "60");

    let width = row_at(&rows, "(0028,1051)");
    assert_result(width, "equal");
    assert_cell(width, "a", "DS", "400");
    assert_cell(width, "b", "DS", "400");

    let lut = row_at(&rows, "(0028,1200)");
    assert_result(lut, "changed");
    assert_cell(lut, "a", "OB", "66 bytes");
    assert_cell(lut, "b", "OB", "66 bytes");

    let pixel = row_at(&rows, "(7FE0,0010)");
    assert_result_null(pixel);
    assert_cell(pixel, "a", "OB", "128 bytes");
    assert_cell(pixel, "b", "OB", "132 bytes");
}

/// AC1, the swapped order. Swapping A and B reverses absent-a and absent-b
/// while equal and changed rows remain, and swapping may change the
/// displayed raw address of an aligned private row but never the canonical
/// result.
#[test]
fn ac1_swapped_sides_reverse_the_absent_results() {
    let json = compare_json(&part10(&ac1_b()), &part10(&ac1_a()))
        .unwrap_or_else(|error| unreachable!("the swapped AC1 pair compares: {error:?}"));
    let rows = reply_rows(&json);
    assert_eq!(rows.len(), 16);

    let institution = row_at(&rows, "(0008,0080)");
    assert_result(institution, "absent-a");
    assert_null_cell(institution, "a");
    assert_cell(institution, "b", "LO", "A");

    let second_child = row_at(&rows, "(0008,1110)[1].(0008,1150)");
    assert_result(second_child, "absent-a");
    assert_null_cell(second_child, "a");
    assert_cell(second_child, "b", "UI", "1.2.3.4.5");

    // The changed rows stay changed in this order too: the one-item
    // against two-item sequence, Window Center 60 against 40, and the
    // 66-byte OB differing in its last byte.
    for tag in ["(0008,1110)", "(0028,1050)", "(0028,1200)"] {
        assert_result(row_at(&rows, tag), "changed");
    }

    let first_child = row_at(&rows, "(0008,1110)[0].(0008,1150)");
    assert_result(first_child, "changed");
    assert_cell(first_child, "a", "UI", "1.2.3.4.6");
    assert_cell(first_child, "b", "UI", "1.2.3.4.5");

    let modality = row_at(&rows, "(0008,0060)");
    assert_result(modality, "equal");
    let width = row_at(&rows, "(0028,1051)");
    assert_result(width, "equal");
    let referring = row_at(&rows, "(0008,0090)");
    assert_result(referring, "equal");
    let spacing = row_at(&rows, "(0028,0030)");
    assert_result(spacing, "changed");
    let long_text = row_at(&rows, "(0010,4000)");
    assert_result(long_text, "changed");

    // The order is the same sixteen raw tags, and the private rows now
    // display B's raw addresses, since B is the left side. B reserves BBB
    // in block 10 and AAA in block 20, so (0009,0010) is BBB against A's
    // BBB from (0009,0020), and (0009,1001) is BBB's TWO against A's TWO
    // from (0009,2001).
    for (index, tag) in AC1_ORDER.iter().enumerate() {
        let row = rows.get(index).unwrap_or_else(|| unreachable!("16 rows"));
        assert_eq!(
            row.get("tag").and_then(Value::as_str),
            Some(*tag),
            "row {index}"
        );
    }
    for (tag, value) in [
        ("(0009,0010)", "BBB"),
        ("(0009,0020)", "AAA"),
        ("(0009,1001)", "TWO"),
        ("(0009,2001)", "ONE"),
    ] {
        let row = row_at(&rows, tag);
        assert_result(row, "equal");
        assert_cell(row, "a", "LO", value);
        assert_cell(row, "b", "LO", value);
    }

    let pixel = row_at(&rows, "(7FE0,0010)");
    assert_result_null(pixel);
    assert_cell(pixel, "a", "OB", "132 bytes");
    assert_cell(pixel, "b", "OB", "128 bytes");
}

/// The row wire shape, pinned exactly on a four-row pair that exercises
/// every result spelling and both null forms. The array is in ascending
/// tag order and each row carries tag, name, result, a, b, with each cell
/// carrying vr then value.
#[test]
fn the_wire_shape_keeps_the_key_order() {
    let mut a = explicit_element((0x0008, 0x0060), *b"CS", b"CT");
    a.extend(explicit_element((0x0008, 0x0080), *b"LO", b"A "));
    a.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", &[0_u8; 8]));
    let mut b = explicit_element((0x0008, 0x0060), *b"CS", b"CT");
    b.extend(explicit_element((0x0028, 0x1050), *b"DS", b"60"));
    b.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", &[0_u8; 12]));

    // Modality is equal. Institution Name is absent-b. Window Center is
    // absent-a, because only B holds it. Present Pixel Data is the
    // byte-count note with a null result on both sides.
    let expected = r#"[{"tag":"(0008,0060)","name":"Modality","result":"equal","a":{"vr":"CS","value":"CT"},"b":{"vr":"CS","value":"CT"}},{"tag":"(0008,0080)","name":"InstitutionName","result":"absent-b","a":{"vr":"LO","value":"A"},"b":null},{"tag":"(0028,1050)","name":"WindowCenter","result":"absent-a","a":null,"b":{"vr":"DS","value":"60"}},{"tag":"(7FE0,0010)","name":"PixelData","result":null,"a":{"vr":"OB","value":"8 bytes"},"b":{"vr":"OB","value":"12 bytes"}}]"#;
    let json = compare_json(&part10(&a), &part10(&b))
        .unwrap_or_else(|error| unreachable!("the wire pair compares: {error:?}"));
    assert_eq!(json, expected);
}

/// AC12, the out-of-order stream. The data set holds its PN before the
/// Specific Character Set declaration, so the parse flags the stream and
/// the parsed walk emits the one notice with an empty tag before the data
/// set's first row, which refuses the comparison.
#[test]
fn an_out_of_order_stream_is_refused_as_incomplete() {
    let mut out_of_order = explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN);
    out_of_order.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));

    // The empty-tag notice is the only notice of this walk.
    let parsed = parsed(&out_of_order);
    assert!(parsed.tags_out_of_order());
    let rows = metadata_rows_parsed(&parsed);
    let notices: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notices.len(), 1);
    let notice = notices
        .first()
        .unwrap_or_else(|| unreachable!("one notice"));
    assert_eq!(notice.tag, "");

    assert_eq!(
        compare_json(&part10(&out_of_order), &part10(&plain_data_set())),
        Err(CompareError::Incomplete)
    );
}

/// AC12, the leaking nested declaration. A Specific Character Set declared
/// inside a sequence item decodes every later element too, so the walk
/// names it at the declaration's own nested path, and the comparison is
/// refused.
#[test]
fn a_leaking_nested_declaration_is_refused_as_incomplete() {
    let mut leaking = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 100");
    let nested = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    leaking.extend(long_explicit_element(
        (0x0040, 0xA730),
        *b"SQ",
        &item(&nested),
    ));
    // Content Creator's Name (0070,0084) follows the sequence in tag order,
    // so the stream is in order and the leak notice is the only notice.
    leaking.extend(explicit_element((0x0070, 0x0084), *b"PN", UTF8_PN));

    let parsed = parsed(&leaking);
    let rows = metadata_rows_parsed(&parsed);
    let notices: Vec<&MetadataRow> = rows
        .iter()
        .filter(|row| row.kind == RowKind::Notice)
        .collect();
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices.first().map(|notice| notice.tag.as_str()),
        Some("(0040,A730)[0].(0008,0005)")
    );

    assert_eq!(
        compare_json(&part10(&leaking), &part10(&plain_data_set())),
        Err(CompareError::Incomplete)
    );
}

/// AC12, the earlier-text DICOMDIR. A DICOMDIR holds its Directory Record
/// Sequence before the top-level Specific Character Set in tag order, so
/// the record's UTF-8 name was read under the default repertoire and the
/// declaration's row says so. The comparison is refused.
#[test]
fn an_earlier_text_dicomdir_is_refused_as_incomplete() {
    let record = explicit_element((0x0004, 0x1430), *b"CS", b"PATIENT ");
    let mut named_record = record;
    named_record.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));
    let mut dicomdir = long_explicit_element((0x0004, 0x1220), *b"SQ", &item(&named_record));
    dicomdir.extend(explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192"));
    dicomdir.extend(explicit_element((0x0010, 0x0010), *b"PN", UTF8_PN));

    let parsed = parse_part10(&part10_dicomdir(&dicomdir));
    assert!(parsed.is_ok(), "the DICOMDIR fixture parses");
    let parsed = parsed.unwrap_or_else(|_| unreachable!("asserted immediately above"));
    let rows = metadata_rows_parsed(&parsed);
    assert!(
        rows.iter()
            .any(|row| row.kind == RowKind::Notice && row.tag == "(0008,0005)"),
        "the declaration's row carries the earlier-text notice"
    );

    assert_eq!(
        compare_json(&part10_dicomdir(&dicomdir), &part10(&plain_data_set())),
        Err(CompareError::Incomplete)
    );
}

/// AC12, the undecodable byte. Under ISO_IR 192 the byte D6 is a two-byte
/// lead that needs a continuation byte, so the PN and the LT holding
/// `41 42 D6 20` are each named at their own path, and the comparison is
/// refused.
#[test]
fn an_undecodable_byte_is_refused_as_incomplete() {
    let bytes = b"AB\xd6 ";
    let mut undecodable = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
    undecodable.extend(explicit_element((0x0010, 0x0010), *b"PN", bytes));
    undecodable.extend(explicit_element((0x0010, 0x4000), *b"LT", bytes));

    let parsed = parsed(&undecodable);
    let rows = metadata_rows_parsed(&parsed);
    assert_eq!(
        rows.iter()
            .filter(|row| row.kind == RowKind::Notice)
            .count(),
        2
    );

    assert_eq!(
        compare_json(&part10(&undecodable), &part10(&plain_data_set())),
        Err(CompareError::Incomplete)
    );
}

/// The row cap is inherited through `compare_json`. One element past the
/// exact fill carries the row-cap marker and the comparison is refused
/// before publication, while the exact fill publishes.
#[test]
fn the_row_cap_refuses_the_comparison() {
    // The cap counts the section row, the meta rows and the data rows, so
    // the fill is measured from a parsed probe, never hard-coded.
    let probe = parsed(&explicit_element((0x0008, 0x1001), *b"LO", b"X "));
    let meta_rows = probe.object().meta().to_element_iter().count();

    let count_rows = |extra: usize| {
        let mut data = Vec::new();
        for index in 1..=extra {
            data.extend(explicit_element(
                (0x0008, fixture_u16(0x1000 + index)),
                *b"LO",
                b"X ",
            ));
        }
        data
    };

    // One element past the fill: 4096 walked rows plus the marker.
    let over = count_rows(MAX_HEADER_ROWS - meta_rows);
    let over_rows = metadata_rows_parsed(&parsed(&over));
    assert_eq!(over_rows.last().map(|row| row.kind), Some(RowKind::RowCap));
    assert_eq!(
        compare_json(&part10(&over), &part10(&plain_data_set())),
        Err(CompareError::Incomplete)
    );

    // The exact fill walks with no marker and publishes. The one B-only
    // tag adds its row beside the filled side's rows.
    let exact = count_rows(MAX_HEADER_ROWS - 1 - meta_rows);
    let exact_rows = metadata_rows_parsed(&parsed(&exact));
    assert_eq!(exact_rows.len(), MAX_HEADER_ROWS);
    assert!(exact_rows.iter().all(|row| row.kind != RowKind::RowCap));
    let json = compare_json(&part10(&exact), &part10(&plain_data_set()))
        .unwrap_or_else(|error| unreachable!("the exact fill compares: {error:?}"));
    let rows = reply_rows(&json);
    // The file meta rows and the section row are not compared, so the
    // reply holds the filled side's MAX_HEADER_ROWS - 1 - meta_rows data
    // rows and B's one Modality row.
    assert_eq!(rows.len(), MAX_HEADER_ROWS - meta_rows);
}

/// A data set nested deeper than the parse's own depth cap never reaches
/// the comparison, so `compare_json` reports the parse refusal the headers
/// route gives. The depth-cap marker refusal of `compare_rows` itself is
/// reachable only through that entry, and is unit-tested in compare.rs.
#[test]
fn deeper_than_the_depth_cap_is_a_parse_refusal() {
    let mut nested = explicit_element((0x0008, 0x103E), *b"LO", b"LEAF");
    for _ in 0..65 {
        nested = long_explicit_element((0x0040, 0xA730), *b"SQ", &item(&nested));
    }
    assert_eq!(
        compare_json(&part10(&nested), &part10(&plain_data_set())),
        Err(CompareError::Parse(PreviewError::NotPart10))
    );
}

/// Pixel Data held by one side only is still not compared. Its row has a
/// null result, the present side's byte-count note and a null cell on the
/// other side, in either order. 16 zero bytes of OB are one 16-byte value
/// per PS3.5 6.4, so the note reads 16 bytes.
#[test]
fn pixel_data_on_one_side_is_not_compared() {
    let mut with_pixels = plain_data_set();
    with_pixels.extend(long_explicit_element((0x7FE0, 0x0010), *b"OB", &[0_u8; 16]));
    let without = plain_data_set();

    let json = compare_json(&part10(&with_pixels), &part10(&without))
        .unwrap_or_else(|error| unreachable!("the pixel pair compares: {error:?}"));
    let rows = reply_rows(&json);
    assert_eq!(rows.len(), 2);
    let pixel = row_at(&rows, "(7FE0,0010)");
    assert_result_null(pixel);
    assert_cell(pixel, "a", "OB", "16 bytes");
    assert_null_cell(pixel, "b");

    let json = compare_json(&part10(&without), &part10(&with_pixels))
        .unwrap_or_else(|error| unreachable!("the swapped pixel pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let pixel = row_at(&rows, "(7FE0,0010)");
    assert_result_null(pixel);
    assert_null_cell(pixel, "a");
    assert_cell(pixel, "b", "OB", "16 bytes");
}

/// PS3.5 6.2 for the full value of a clipped row. LT allows trailing
/// spaces that are not significant, so 1026 characters against the same
/// 1026 characters plus two spaces, both past the 1024-character cap, are
/// one value and the clipped pair is equal. Both encodings are even, 1026
/// and 1028 bytes.
#[test]
fn a_pad_only_difference_past_the_cap_is_equal() {
    let text = vec![b'x'; 1026];
    let mut padded = text.clone();
    padded.extend_from_slice(b"  ");
    let a = explicit_element((0x0010, 0x4000), *b"LT", &text);
    let b = explicit_element((0x0010, 0x4000), *b"LT", &padded);

    let json = compare_json(&part10(&a), &part10(&b))
        .unwrap_or_else(|error| unreachable!("the padded pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let long_text = row_at(&rows, "(0010,4000)");
    assert_result(long_text, "equal");
    let clipped = format!("{} [truncated]", "x".repeat(1024));
    assert_cell(long_text, "a", "LT", &clipped);
    assert_cell(long_text, "b", "LT", &clipped);
}

/// A private sequence owned by creator AAA, reserved in block 10 by A and
/// block 20 by B, so the sequence sits at (0009,1001) and (0009,2001). Its
/// descendants align under the creator-substituted key, show A's raw path,
/// and aggregate into the paired parent, through the parsed walk.
#[test]
fn paired_private_sequences_align_through_compare_json() {
    let private = |block: u16, uid: &[u8]| {
        let mut data = explicit_element((0x0009, block), *b"LO", b"AAA ");
        data.extend(long_explicit_element(
            (0x0009, (block << 8) | 0x0001),
            *b"SQ",
            &item(&referenced_class(uid)),
        ));
        data
    };

    let json = compare_json(
        &part10(&private(0x0010, b"1.2.3\0")),
        &part10(&private(0x0020, b"1.2.3\0")),
    )
    .unwrap_or_else(|error| unreachable!("the private pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let tags: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.get("tag").and_then(Value::as_str))
        .collect();
    assert_eq!(
        tags,
        ["(0009,0010)", "(0009,1001)", "(0009,1001)[0].(0008,1150)"]
    );
    for row in &rows {
        assert_result(row, "equal");
    }

    let json = compare_json(
        &part10(&private(0x0010, b"1.2.3\0")),
        &part10(&private(0x0020, b"1.2.4\0")),
    )
    .unwrap_or_else(|error| unreachable!("the changed private pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let child = row_at(&rows, "(0009,1001)[0].(0008,1150)");
    assert_result(child, "changed");
    assert_cell(child, "a", "UI", "1.2.3");
    assert_cell(child, "b", "UI", "1.2.4");
    assert_result(row_at(&rows, "(0009,1001)"), "changed");
}

/// Item ordinals of 10 and more. A twelve-item sequence against an
/// eleven-item one lists its item rows in item order, [9] before [10]
/// before [11], which a string sort of the paths would not, marks [11]
/// absent-b and the parent changed.
#[test]
fn item_ordinals_of_ten_and_more_keep_item_order() {
    let sequence = |count: usize| {
        let items: Vec<Vec<u8>> = (0..count).map(|_| referenced_class(b"1.2.3\0")).collect();
        study_sequence(&items)
    };
    let json = compare_json(&part10(&sequence(12)), &part10(&sequence(11)))
        .unwrap_or_else(|error| unreachable!("the long sequence pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let tags: Vec<String> = rows
        .iter()
        .filter_map(|row| row.get("tag").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    let mut expected = vec!["(0008,1110)".to_owned()];
    for index in 0..12 {
        expected.push(format!("(0008,1110)[{index}].(0008,1150)"));
    }
    assert_eq!(tags, expected);
    assert_result(row_at(&rows, "(0008,1110)"), "changed");
    assert_cell(row_at(&rows, "(0008,1110)"), "a", "SQ", "12 items");
    assert_cell(row_at(&rows, "(0008,1110)"), "b", "SQ", "11 items");
    assert_result(row_at(&rows, "(0008,1110)[10].(0008,1150)"), "equal");
    assert_result(row_at(&rows, "(0008,1110)[11].(0008,1150)"), "absent-b");
}

/// One reply row as its tag, result, A cell and B cell, each cell spelt
/// as its VR, a space and its value, with a null as None.
type Summary = (String, Option<String>, Option<String>, Option<String>);

/// One expected row in the same order as [`Summary`].
type Expected<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// The summary of every reply row, in array order.
fn row_summary(rows: &[Value]) -> Vec<Summary> {
    let cell = |row: &Value, side: &str| {
        row.get(side).and_then(|cell| {
            let vr = cell.get("vr").and_then(Value::as_str)?;
            let value = cell.get("value").and_then(Value::as_str)?;
            Some(format!("{vr} {value}"))
        })
    };
    rows.iter()
        .map(|row| {
            (
                row.get("tag")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                row.get("result").and_then(Value::as_str).map(str::to_owned),
                cell(row, "a"),
                cell(row, "b"),
            )
        })
        .collect()
}

fn summary_of(expected: &[Expected<'_>]) -> Vec<Summary> {
    expected
        .iter()
        .map(|(tag, result, a, b)| {
            (
                (*tag).to_owned(),
                result.map(str::to_owned),
                a.map(str::to_owned),
                b.map(str::to_owned),
            )
        })
        .collect()
}

/// A private sequence (0009,xx01) holding one item of Referenced SOP Class
/// UID (0008,1150).
fn private_uid_sequence(element: u16, uid: &[u8]) -> Vec<u8> {
    long_explicit_element(
        (0x0009, element),
        *b"SQ",
        &item(&explicit_element((0x0008, 0x1150), *b"UI", uid)),
    )
}

/// PS3.5 7.8.1 lets one container reserve one creator twice, and F-249
/// shows it with no notice. Each side reserves AAA at (0009,0010) and again
/// at (0009,0011), and holds a private sequence in each block, (0009,1001)
/// holding 1.2 and (0009,1101) holding 1.3. A creator reserved twice keys
/// like a creator-less block, by raw element, so the byte-identical pair
/// pairs every row by raw address and all six rows are equal.
#[test]
fn a_creator_reserved_twice_reads_equal_against_itself() {
    let mut data = explicit_element((0x0009, 0x0010), *b"LO", b"AAA ");
    data.extend(explicit_element((0x0009, 0x0011), *b"LO", b"AAA "));
    data.extend(private_uid_sequence(0x1001, b"1.2\0"));
    data.extend(private_uid_sequence(0x1101, b"1.3\0"));
    let json = compare_json(&part10(&data), &part10(&data))
        .unwrap_or_else(|error| unreachable!("the twice-reserved pair compares: {error:?}"));
    assert_eq!(
        row_summary(&reply_rows(&json)),
        summary_of(&[
            ("(0009,0010)", Some("equal"), Some("LO AAA"), Some("LO AAA")),
            ("(0009,0011)", Some("equal"), Some("LO AAA"), Some("LO AAA")),
            (
                "(0009,1001)",
                Some("equal"),
                Some("SQ 1 items"),
                Some("SQ 1 items")
            ),
            (
                "(0009,1001)[0].(0008,1150)",
                Some("equal"),
                Some("UI 1.2"),
                Some("UI 1.2")
            ),
            (
                "(0009,1101)",
                Some("equal"),
                Some("SQ 1 items"),
                Some("SQ 1 items")
            ),
            (
                "(0009,1101)[0].(0008,1150)",
                Some("equal"),
                Some("UI 1.3"),
                Some("UI 1.3")
            ),
        ])
    );
}

/// Two creators at one raw address. A reserves AAA at (0009,0010) with its
/// sequence at (0009,1001) holding 1.2. B reserves BBB at (0009,0010) and
/// AAA at (0009,0020), with BBB's sequence at (0009,1001) holding 9.9 and
/// AAA's at (0009,2001) holding 1.2.
///
/// The working. A's AAA declaration pairs with B's (0009,0020), and A's
/// AAA sequence and its child pair with B's (0009,2001) subtree, so those
/// three rows are equal and show A's raw paths. B's BBB declaration and
/// BBB's subtree are B-only and show B's raw paths, so they read absent-a.
/// Two rows sit at (0009,0010) and two subtrees at (0009,1001), and each
/// subtree stays whole: the paired AAA rows were entered first, so they
/// come first, then the BBB rows.
#[test]
fn subtrees_of_two_creators_at_one_raw_address_never_interleave() {
    let mut a = explicit_element((0x0009, 0x0010), *b"LO", b"AAA ");
    a.extend(private_uid_sequence(0x1001, b"1.2\0"));
    let mut b = explicit_element((0x0009, 0x0010), *b"LO", b"BBB ");
    b.extend(explicit_element((0x0009, 0x0020), *b"LO", b"AAA "));
    b.extend(private_uid_sequence(0x1001, b"9.9\0"));
    b.extend(private_uid_sequence(0x2001, b"1.2\0"));

    let json = compare_json(&part10(&a), &part10(&b))
        .unwrap_or_else(|error| unreachable!("the two-creator pair compares: {error:?}"));
    assert_eq!(
        row_summary(&reply_rows(&json)),
        summary_of(&[
            ("(0009,0010)", Some("equal"), Some("LO AAA"), Some("LO AAA")),
            ("(0009,0010)", Some("absent-a"), None, Some("LO BBB")),
            (
                "(0009,1001)",
                Some("equal"),
                Some("SQ 1 items"),
                Some("SQ 1 items")
            ),
            (
                "(0009,1001)[0].(0008,1150)",
                Some("equal"),
                Some("UI 1.2"),
                Some("UI 1.2")
            ),
            ("(0009,1001)", Some("absent-a"), None, Some("SQ 1 items")),
            (
                "(0009,1001)[0].(0008,1150)",
                Some("absent-a"),
                None,
                Some("UI 9.9")
            ),
        ])
    );

    // Swapped, B is the left side and every row shows B's raw path, so the
    // two subtrees sit at (0009,1001) and (0009,2001) in tag order.
    let json = compare_json(&part10(&b), &part10(&a))
        .unwrap_or_else(|error| unreachable!("the swapped pair compares: {error:?}"));
    assert_eq!(
        row_summary(&reply_rows(&json)),
        summary_of(&[
            ("(0009,0010)", Some("absent-b"), Some("LO BBB"), None),
            ("(0009,0020)", Some("equal"), Some("LO AAA"), Some("LO AAA")),
            ("(0009,1001)", Some("absent-b"), Some("SQ 1 items"), None),
            (
                "(0009,1001)[0].(0008,1150)",
                Some("absent-b"),
                Some("UI 9.9"),
                None
            ),
            (
                "(0009,2001)",
                Some("equal"),
                Some("SQ 1 items"),
                Some("SQ 1 items")
            ),
            (
                "(0009,2001)[0].(0008,1150)",
                Some("equal"),
                Some("UI 1.2"),
                Some("UI 1.2")
            ),
        ])
    );
}

/// AC12's positive control. A complete tree under a supported charset,
/// Specific Character Set ISO_IR 192 (10 bytes) and a UTF-8 PN, walks with
/// no notice, so it compares normally: the identical pair is two equal
/// rows showing the decoded name, and a B whose name ends in a rather than
/// n, byte 6E replaced by 61, reads changed.
#[test]
fn a_complete_supported_charset_tree_compares_normally() {
    let tree = |name: &[u8]| {
        let mut data = explicit_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192");
        data.extend(explicit_element((0x0010, 0x0010), *b"PN", name));
        data
    };
    let json = compare_json(&part10(&tree(UTF8_PN)), &part10(&tree(UTF8_PN)))
        .unwrap_or_else(|error| unreachable!("the charset pair compares: {error:?}"));
    assert_eq!(
        row_summary(&reply_rows(&json)),
        summary_of(&[
            (
                "(0008,0005)",
                Some("equal"),
                Some("CS ISO_IR 192"),
                Some("CS ISO_IR 192")
            ),
            (
                "(0010,0010)",
                Some("equal"),
                Some("PN \u{d6}hrstr\u{f6}m^Sven"),
                Some("PN \u{d6}hrstr\u{f6}m^Sven")
            ),
        ])
    );

    let mut other = UTF8_PN.to_vec();
    if let Some(last_letter) = other.get_mut(14) {
        *last_letter = 0x61;
    }
    let json = compare_json(&part10(&tree(UTF8_PN)), &part10(&tree(&other)))
        .unwrap_or_else(|error| unreachable!("the changed charset pair compares: {error:?}"));
    let rows = reply_rows(&json);
    let name = row_at(&rows, "(0010,0010)");
    assert_result(name, "changed");
    assert_cell(name, "b", "PN", "\u{d6}hrstr\u{f6}m^Svea");
}

/// The wire escaping, pinned exactly. LT has no value delimiter under
/// PS3.5 6.2, so the six bytes 61 22 62 5C 63 01 are one value, a, quote,
/// b, backslash, c and U+0001. JSON writes the quote as backslash-quote,
/// the backslash as two backslashes and U+0001 as the lowercase escape
/// u0001. B ends in d instead of c, so the row is changed.
#[test]
fn the_wire_escapes_a_quote_a_backslash_and_a_control() {
    let a = explicit_element((0x0010, 0x4000), *b"LT", b"a\"b\\c\x01");
    let b = explicit_element((0x0010, 0x4000), *b"LT", b"a\"b\\d\x01");
    let expected = r#"[{"tag":"(0010,4000)","name":"PatientComments","result":"changed","a":{"vr":"LT","value":"a\"b\\c\u0001"},"b":{"vr":"LT","value":"a\"b\\d\u0001"}}]"#;
    let json = compare_json(&part10(&a), &part10(&b))
        .unwrap_or_else(|error| unreachable!("the escaping pair compares: {error:?}"));
    assert_eq!(json, expected);
}

/// AC12, children differing only by legal trailing padding. Each side's
/// Request Attributes Sequence (0040,0275) holds one item with Requested
/// Procedure ID (0040,1001), SH AB in 2 bytes against AB plus two spaces in
/// 4. PS3.5 6.2 makes the trailing spaces padding, so both show AB, the
/// child is equal and the parent, one item each with every child equal, is
/// equal.
#[test]
fn a_parent_over_pad_only_child_differences_is_equal() {
    let tree = |id: &[u8]| {
        long_explicit_element(
            (0x0040, 0x0275),
            *b"SQ",
            &item(&explicit_element((0x0040, 0x1001), *b"SH", id)),
        )
    };
    let json = compare_json(&part10(&tree(b"AB")), &part10(&tree(b"AB  ")))
        .unwrap_or_else(|error| unreachable!("the padded children compare: {error:?}"));
    assert_eq!(
        row_summary(&reply_rows(&json)),
        summary_of(&[
            (
                "(0040,0275)",
                Some("equal"),
                Some("SQ 1 items"),
                Some("SQ 1 items")
            ),
            (
                "(0040,0275)[0].(0040,1001)",
                Some("equal"),
                Some("SH AB"),
                Some("SH AB")
            ),
        ])
    );
}
