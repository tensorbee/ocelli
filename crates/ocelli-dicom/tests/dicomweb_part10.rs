//! F-299. The borrowed WADO-URI Part 10 arm and the file's own identity.
//!
//! PS3.10 7.1 defines the Part 10 file as a 128-byte preamble, the four
//! bytes `DICM`, then File Meta Information. PS3.5 6.2 allows one trailing
//! NULL pad on a UI value and PS3.5 9.1 defines UID syntax. Every
//! identifier and payload here is synthetic and hand encoded.

use ocelli_dicom::{
    DicomwebSource, ExpectedIdentityError, ExpectedInstanceIdentity, SourceBatch, SourceError,
    SourceResponseKind, SourceResponseLimits, instance_identity, parse_part10,
};

const EXPLICIT_VR_LE: &[u8] = b"1.2.840.10008.1.2.1\0";
const SOP_CLASS_UID: &[u8] = b"1.2.840.10008.5.1.4.1.1.2\0";
const IMPLEMENTATION_UID: &[u8] = b"2.25.2";

fn fixture_u16(length: usize) -> u16 {
    assert!(u16::try_from(length).is_ok());
    u16::try_from(length).unwrap_or(u16::MAX)
}

fn fixture_u32(length: usize) -> u32 {
    assert!(u32::try_from(length).is_ok());
    u32::try_from(length).unwrap_or(u32::MAX)
}

// PS3.5 7.1.2: an Explicit VR value field holds an even number of bytes.
fn explicit_element(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
    assert!(value.len().is_multiple_of(2), "fixture values are even");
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

/// The File Meta group, PS3.10 7.1, without the preamble or `DICM`.
fn meta_group(meta_instance: &[u8]) -> Vec<u8> {
    let mut meta_body = Vec::new();
    meta_body.extend(long_explicit_element((0x0002, 0x0001), *b"OB", &[0, 1]));
    meta_body.extend(explicit_element((0x0002, 0x0002), *b"UI", SOP_CLASS_UID));
    meta_body.extend(explicit_element((0x0002, 0x0003), *b"UI", meta_instance));
    meta_body.extend(explicit_element((0x0002, 0x0010), *b"UI", EXPLICIT_VR_LE));
    meta_body.extend(explicit_element(
        (0x0002, 0x0012),
        *b"UI",
        IMPLEMENTATION_UID,
    ));
    let mut bytes = explicit_element(
        (0x0002, 0x0000),
        *b"UL",
        &fixture_u32(meta_body.len()).to_le_bytes(),
    );
    bytes.extend(meta_body);
    bytes
}

/// A data set in increasing tag order, PS3.5 7.1. `None` omits the SOP
/// Instance UID element.
fn data_set(study: &[u8], series: &[u8], instance: Option<&[u8]>) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(explicit_element((0x0008, 0x0016), *b"UI", SOP_CLASS_UID));
    if let Some(instance) = instance {
        bytes.extend(explicit_element((0x0008, 0x0018), *b"UI", instance));
    }
    bytes.extend(explicit_element((0x0020, 0x000D), *b"UI", study));
    bytes.extend(explicit_element((0x0020, 0x000E), *b"UI", series));
    bytes.extend(explicit_element(
        (0x0028, 0x0010),
        *b"US",
        &7_u16.to_le_bytes(),
    ));
    bytes
}

/// A whole Part 10 file: preamble, `DICM`, meta, data set.
fn part10(data_set: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(meta_group(b"2.25.3"));
    bytes.extend_from_slice(data_set);
    bytes
}

fn limits(encoded_body_max: usize, decoded_max: usize) -> SourceResponseLimits {
    SourceResponseLimits {
        encoded_body_max,
        decoded_max,
        max_parts: 1,
        max_rows: 0,
    }
}

fn object(raw: &[u8]) -> Option<ocelli_dicom::DefaultDicomObject> {
    let parsed = parse_part10(raw);
    assert!(parsed.is_ok(), "synthetic identity Part 10 must parse");
    parsed.ok().map(|parsed| parsed.into_object())
}

/// AC1. One Part 10 object with its preamble is one instance. Under
/// Explicit VR Little Endian the decoded data set is the encoded data set
/// byte for byte, so the decoded cap is exact at the data set's own length
/// and refuses one byte below it. The unbounded `parse_part10` ignores the
/// decoded cap, so an arm built on it accepts the last case.
#[test]
fn wado_uri_part10_is_one_bounded_instance() {
    let set = data_set(b"2.25.1", b"2.25.2", Some(b"2.25.3"));
    let file = part10(&set);
    let kind = SourceResponseKind::WadoUriPart10;

    let exact = DicomwebSource.consume_borrowed(&file, &kind, &limits(file.len(), set.len()));
    assert!(
        matches!(exact, Ok(SourceBatch::Instances(ref instances)) if instances.len() == 1),
        "one Part 10 object inside both caps is one instance"
    );

    let encoded = DicomwebSource.consume_borrowed(&file, &kind, &limits(file.len() - 1, set.len()));
    assert_eq!(encoded.err(), Some(SourceError::SizeLimit));

    let decoded = DicomwebSource.consume_borrowed(&file, &kind, &limits(file.len(), set.len() - 1));
    assert_eq!(decoded.err(), Some(SourceError::SizeLimit));
}

/// AC1, AC6's dicom half. PS3.10 7.1: no preamble and no `DICM` is not a
/// Part 10 file, and the refusal is the multipart arm's own mapping for
/// part 0, never `UnsupportedRepresentation`.
#[test]
fn wado_uri_part10_without_preamble_refuses_as_part_zero() {
    let mut bare = meta_group(b"2.25.3");
    bare.extend(data_set(b"2.25.1", b"2.25.2", Some(b"2.25.3")));
    let kind = SourceResponseKind::WadoUriPart10;
    let result = DicomwebSource.consume_borrowed(&bare, &kind, &limits(bare.len(), usize::MAX));
    assert!(matches!(
        result,
        Err(SourceError::InvalidPart10 { part: 0, .. })
    ));
}

/// AC2. The file's own triple, PS3.5 6.2: the odd-length SOP Instance UID
/// `2.25.30` (7 bytes) carries one trailing NULL, which is not part of the
/// value.
#[test]
fn instance_identity_reads_the_triple_and_strips_one_null() {
    let Some(object) = object(&part10(&data_set(b"2.25.1", b"2.25.2", Some(b"2.25.30\0")))) else {
        return;
    };
    assert_eq!(
        instance_identity(&object),
        Ok(ExpectedInstanceIdentity {
            study_uid: String::from("2.25.1"),
            series_uid: String::from("2.25.2"),
            instance_uid: String::from("2.25.30"),
        })
    );
}

/// AC2. A missing SOP Instance UID, a two-valued UID (VM 2, PS3.5 6.4's
/// backslash delimiter) and a UID with a letter (PS3.5 9.1) each refuse.
#[test]
fn instance_identity_refuses_each_malformed_member() {
    let cases: [(&str, Vec<u8>); 3] = [
        (
            "missing SOP Instance UID",
            data_set(b"2.25.1", b"2.25.2", None),
        ),
        (
            "two-valued Series Instance UID",
            data_set(b"2.25.1", b"2.25.2\\2.25.9\0", Some(b"2.25.3")),
        ),
        (
            "a letter in the Study Instance UID",
            data_set(b"2.25.1a\0", b"2.25.2", Some(b"2.25.3")),
        ),
    ];
    for (name, set) in cases {
        let Some(object) = object(&part10(&set)) else {
            return;
        };
        assert_eq!(
            instance_identity(&object),
            Err(ExpectedIdentityError::InvalidValue),
            "{name}"
        );
    }
}

/// AC2, F-299 review pass 1 N1. PS3.5 6.2 pads a UI value with one trailing
/// NULL to reach an even length, so exactly one is stripped. The 8-byte
/// value `2.25.3` followed by two NULLs is already even and its second NULL
/// is not a pad, so the remaining `2.25.3\0` fails PS3.5 9.1 and refuses.
#[test]
fn instance_identity_refuses_a_uid_with_two_trailing_nulls() {
    let Some(object) = object(&part10(&data_set(
        b"2.25.1",
        b"2.25.2",
        Some(b"2.25.3\0\0"),
    ))) else {
        return;
    };
    assert_eq!(
        instance_identity(&object),
        Err(ExpectedIdentityError::InvalidValue)
    );
}
