//! DICOMweb response fixtures for F-021.
//!
//! The JSON shapes come from DICOM PS3.18 2026c Annex F. Multipart framing
//! comes from PS3.18 sections 8.6 and 8.7. Every identifier and payload here
//! is synthetic and hand encoded.

use std::collections::BTreeSet;

use ocelli_codec::{Capability, KNOWN_TRANSFER_SYNTAXES, Registry};
use ocelli_dicom::{
    DicomwebSource, ExpectedIdentityError, ExpectedInstanceIdentity, MetadataSet, MetadataValue,
    SeriesSource, SourceBatch, SourceError, SourceResponse, SourceResponseKind,
    SourceResponseLimits, Tag, is_valid_uid, parse_part10, requested_instance_identity,
};

const EXPLICIT_VR_LE: &str = "1.2.840.10008.1.2.1";
const SOP_CLASS_UID: &[u8] = b"1.2.840.10008.5.1.4.1.1.2\0";
const SOP_INSTANCE_UID: &[u8] = b"2.25.1";
const IMPLEMENTATION_UID: &[u8] = b"2.25.2";

fn fixture_u16(length: usize) -> u16 {
    assert!(u16::try_from(length).is_ok());
    u16::try_from(length).unwrap_or(u16::MAX)
}

fn fixture_u32(length: usize) -> u32 {
    assert!(u32::try_from(length).is_ok());
    u32::try_from(length).unwrap_or(u32::MAX)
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

fn part10(rows: u16) -> Vec<u8> {
    let mut data_set = Vec::new();
    data_set.extend(explicit_element((0x0008, 0x0016), *b"UI", SOP_CLASS_UID));
    data_set.extend(explicit_element(
        (0x0028, 0x0010),
        *b"US",
        &rows.to_le_bytes(),
    ));
    part10_with_meta(EXPLICIT_VR_LE, SOP_INSTANCE_UID, &data_set)
}

fn part10_with_meta(transfer_syntax: &str, meta_instance: &[u8], data_set: &[u8]) -> Vec<u8> {
    assert_even_fixture_value(meta_instance);
    let mut meta_body = Vec::new();
    meta_body.extend(long_explicit_element((0x0002, 0x0001), *b"OB", &[0, 1]));
    meta_body.extend(explicit_element((0x0002, 0x0002), *b"UI", SOP_CLASS_UID));
    meta_body.extend(explicit_element((0x0002, 0x0003), *b"UI", meta_instance));
    let mut syntax = transfer_syntax.as_bytes().to_vec();
    if !syntax.len().is_multiple_of(2) {
        syntax.push(0);
    }
    meta_body.extend(explicit_element((0x0002, 0x0010), *b"UI", &syntax));
    meta_body.extend(explicit_element(
        (0x0002, 0x0012),
        *b"UI",
        IMPLEMENTATION_UID,
    ));

    let mut bytes = vec![0; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(explicit_element(
        (0x0002, 0x0000),
        *b"UL",
        &fixture_u32(meta_body.len()).to_le_bytes(),
    ));
    bytes.extend(meta_body);
    bytes.extend_from_slice(data_set);
    bytes
}

fn corpus_transfer_syntaxes() -> BTreeSet<&'static str> {
    include_str!("../../../corpus/manifest.tsv")
        .lines()
        .skip(1)
        .filter_map(|row| row.split('\t').nth(2))
        .collect()
}

fn multipart(boundary: &str, parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (index, (media_type, payload)) in parts.iter().enumerate() {
        body.extend_from_slice(b"--");
        body.extend_from_slice(boundary.as_bytes());
        body.extend_from_slice(b"\r\nContent-Type: ");
        body.extend_from_slice(media_type.as_bytes());
        body.extend_from_slice(b"\r\nContent-Location: /synthetic/");
        body.extend_from_slice(index.to_string().as_bytes());
        body.extend_from_slice(b"\r\nContent-Length: ");
        body.extend_from_slice(payload.len().to_string().as_bytes());
        body.extend_from_slice(b"\r\n\r\n");
        body.extend_from_slice(payload);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--");
    body
}

fn source(kind: SourceResponseKind, bytes: Vec<u8>) -> Result<SourceBatch, SourceError> {
    DicomwebSource.consume(SourceResponse::new(kind, bytes))
}

#[test]
fn qido_json_preserves_annex_f_metadata_semantics() {
    // PS3.18 F.2.2 to F.2.7: one top-level array, uppercase tags, explicit VR,
    // ordered Value arrays, carrier objects, absent tags, and carrier-free
    // present empty attributes.
    let json = br#"[{
        "00080005":{"vr":"CS"},
        "00080001":{"vr":"AT","Value":["00080016",null,"00080018"]},
        "00080008":{"vr":"CS","Value":["ORIGINAL",null,"PRIMARY"]},
        "00080060":{"vr":"CS","Value":["CT","MR"]},
        "00081115":{"vr":"SQ","Value":[{"00081150":{"vr":"UI","Value":["2.25.3"]}},{}]},
        "00100010":{"vr":"PN","Value":[{"Alphabetic":"SYNTHETIC^ALPHA","Ideographic":"SYNTHETIC=IDEOGRAPHIC","Phonetic":"SYNTHETIC=PHONETIC"},null]},
        "00111001":{"vr":"US","Value":[1,null,2]},
        "00111002":{"vr":"SV","Value":["-9223372036854775808"]},
        "00111003":{"vr":"UV","Value":["18446744073709551615"]},
        "00111004":{"vr":"US","Value":[null]},
        "00280103":{"vr":"SS","Value":[-1]},
        "00281052":{"vr":"DS","Value":["-1024","1.5"]},
        "7FE00008":{"vr":"OF","InlineBinary":"AAE="},
        "7FE00010":{"vr":"OB","BulkDataURI":"https://example.test/bulk/synthetic"}
    }]"#;

    let result = source(SourceResponseKind::QidoJson, json.to_vec());
    assert!(result.is_ok(), "the Annex F fixture should parse");
    assert!(matches!(&result, Ok(SourceBatch::Query(_))));
    let Ok(SourceBatch::Query(data_sets)) = result else {
        return;
    };
    assert_eq!(data_sets.len(), 1);
    let Some(data_set) = data_sets.first() else {
        return;
    };
    assert!(data_set.get(Tag(0x0008, 0x0018)).is_none());
    assert_eq!(
        data_set
            .get(Tag(0x0008, 0x0005))
            .map(|element| element.value()),
        Some(&MetadataValue::Empty)
    );
    assert!(matches!(
        data_set
            .get(Tag(0x0008, 0x0008))
            .map(|element| element.value()),
        Some(MetadataValue::WithNullSlots(_))
    ));
    assert_eq!(
        data_set
            .get(Tag(0x0008, 0x0060))
            .map(|element| element.value()),
        Some(&MetadataValue::Text(vec!["CT".to_owned(), "MR".to_owned()]))
    );
    assert_eq!(
        data_set
            .get(Tag(0x0028, 0x0103))
            .map(|element| element.value()),
        Some(&MetadataValue::Signed16(vec![-1]))
    );
    let nullable_text =
        data_set
            .get(Tag(0x0008, 0x0008))
            .and_then(|element| match element.value() {
                MetadataValue::WithNullSlots(slots) => Some(slots),
                _ => None,
            });
    assert_eq!(nullable_text.map(|slots| slots.value_count()), Some(3));
    assert_eq!(
        nullable_text.map(|slots| slots.empty_slots()),
        Some(&[1][..])
    );
    assert_eq!(
        nullable_text.map(|slots| slots.present_values()),
        Some(&MetadataValue::Text(vec![
            "ORIGINAL".to_owned(),
            "PRIMARY".to_owned()
        ]))
    );
    assert_eq!(
        nullable_text.and_then(|slots| slots.present_index(2)),
        Some(1)
    );

    let nullable_us = data_set
        .get(Tag(0x0011, 0x1001))
        .and_then(|element| match element.value() {
            MetadataValue::WithNullSlots(slots) => Some(slots),
            _ => None,
        });
    assert_eq!(nullable_us.map(|slots| slots.value_count()), Some(3));
    assert_eq!(nullable_us.map(|slots| slots.empty_slots()), Some(&[1][..]));
    assert_eq!(
        nullable_us.map(|slots| slots.present_values()),
        Some(&MetadataValue::Unsigned16(vec![1, 2]))
    );
    assert_eq!(
        data_set
            .get(Tag(0x0011, 0x1002))
            .map(|element| element.value()),
        Some(&MetadataValue::Signed64(vec![i64::MIN]))
    );
    assert_eq!(
        data_set
            .get(Tag(0x0011, 0x1003))
            .map(|element| element.value()),
        Some(&MetadataValue::Unsigned64(vec![u64::MAX]))
    );
    let all_null = data_set
        .get(Tag(0x0011, 0x1004))
        .and_then(|element| match element.value() {
            MetadataValue::WithNullSlots(slots) => Some(slots),
            _ => None,
        });
    assert_eq!(all_null.map(|slots| slots.value_count()), Some(1));
    assert_eq!(all_null.map(|slots| slots.empty_slots()), Some(&[0][..]));
    assert_eq!(
        all_null.map(|slots| slots.present_values()),
        Some(&MetadataValue::Unsigned16(Vec::new()))
    );
    assert_eq!(
        data_set
            .get(Tag(0x0028, 0x1052))
            .map(|element| element.value()),
        Some(&MetadataValue::Text(vec![
            "-1024".to_owned(),
            "1.5".to_owned()
        ]))
    );

    let names = data_set
        .get(Tag(0x0010, 0x0010))
        .map(|element| element.value())
        .and_then(|value| match value {
            MetadataValue::WithNullSlots(slots) => match slots.present_values() {
                MetadataValue::PersonNames(names) => Some((slots, names)),
                _ => None,
            },
            _ => None,
        });
    assert!(names.is_some(), "PN remains a person-name carrier");
    assert_eq!(names.map(|(slots, _)| slots.value_count()), Some(2));
    assert_eq!(names.map(|(slots, _)| slots.empty_slots()), Some(&[1][..]));
    assert_eq!(
        names
            .and_then(|(_, values)| values.first())
            .and_then(|name| name.alphabetic()),
        Some("SYNTHETIC^ALPHA")
    );
    assert_eq!(
        names
            .and_then(|(_, values)| values.first())
            .and_then(|name| name.ideographic()),
        Some("SYNTHETIC=IDEOGRAPHIC")
    );
    assert_eq!(
        names
            .and_then(|(_, values)| values.first())
            .and_then(|name| name.phonetic()),
        Some("SYNTHETIC=PHONETIC")
    );

    let nullable_tags =
        data_set
            .get(Tag(0x0008, 0x0001))
            .and_then(|element| match element.value() {
                MetadataValue::WithNullSlots(slots) => Some(slots),
                _ => None,
            });
    assert_eq!(nullable_tags.map(|slots| slots.value_count()), Some(3));
    assert_eq!(
        nullable_tags.map(|slots| slots.empty_slots()),
        Some(&[1][..])
    );
    assert_eq!(
        nullable_tags.map(|slots| slots.present_values()),
        Some(&MetadataValue::Tags(vec![
            Tag(0x0008, 0x0016),
            Tag(0x0008, 0x0018)
        ]))
    );

    let items = data_set
        .get(Tag(0x0008, 0x1115))
        .map(|element| element.value())
        .and_then(|value| match value {
            MetadataValue::Sequence(items) => Some(items),
            _ => None,
        });
    assert!(items.is_some(), "SQ remains an ordered sequence carrier");
    let Some(items) = items else {
        return;
    };
    assert_eq!(items.len(), 2);
    assert_eq!(items.first().map(MetadataSet::len), Some(1));
    assert_eq!(items.get(1).map(MetadataSet::is_empty), Some(true));

    let uri = data_set
        .get(Tag(0x7fe0, 0x0010))
        .map(|element| element.value())
        .and_then(|value| match value {
            MetadataValue::BulkDataUri(uri) => Some(uri),
            _ => None,
        });
    assert_eq!(
        uri.map(|value| value.as_str()),
        Some("https://example.test/bulk/synthetic")
    );
    let encoded = data_set
        .get(Tag(0x7fe0, 0x0008))
        .map(|element| element.value())
        .and_then(|value| match value {
            MetadataValue::InlineBinary(encoded) => Some(encoded),
            _ => None,
        });
    assert_eq!(encoded.map(|value| value.as_str()), Some("AAE="));
}

#[test]
fn qido_json_refuses_duplicate_attributes_before_map_collapse() {
    // PS3.18 F.2.2 and F.3.1: a DICOM JSON object has one Attribute object
    // per Tag key and cannot represent duplicate Tag values.
    let json =
        br#"[{"00080060":{"vr":"CS","Value":["CT"]},"00080060":{"vr":"CS","Value":["MR"]}}]"#;
    assert_eq!(
        source(SourceResponseKind::QidoJson, json.to_vec()).err(),
        Some(SourceError::InvalidJson)
    );
}

#[test]
fn qido_json_refuses_duplicate_attributes_inside_sequence_items() {
    // PS3.18 F.2.2 applies recursively because each SQ item is a DICOM JSON
    // Model object representing one nested data set.
    let json = br#"[{"00081115":{"vr":"SQ","Value":[{"00081150":{"vr":"UI","Value":["2.25.1"]},"00081150":{"vr":"UI","Value":["2.25.2"]}}]}}]"#;
    assert_eq!(
        source(SourceResponseKind::QidoJson, json.to_vec()).err(),
        Some(SourceError::InvalidJson)
    );
}

#[test]
fn qido_json_refuses_invalid_structure_and_carriers() {
    let cases: &[(&[u8], SourceError)] = &[
        (br#"{}"#, SourceError::InvalidJsonRoot),
        (
            br#"[{"00080060":{"vr":"ZZ","Value":["CT"]}}]"#,
            SourceError::InvalidJsonVr { attribute: 0 },
        ),
        (
            br#"[{"0008006a":{"vr":"CS","Value":["CT"]}}]"#,
            SourceError::InvalidJsonTag { attribute: 0 },
        ),
        (
            br#"[{"00080060":{"vr":"CS","Value":["CT"],"BulkDataURI":"https://example.test/bulk"}}]"#,
            SourceError::InvalidJsonCarrier { attribute: 0 },
        ),
        (
            br#"[{"7FE00010":{"vr":"OB","InlineBinary":"AAF="}}]"#,
            SourceError::InvalidJsonCarrier { attribute: 0 },
        ),
        (
            br#"[{"7FE00010":{"vr":"OB","Value":[1]}}]"#,
            SourceError::InvalidJsonValue { attribute: 0 },
        ),
        (
            br#"[{"00080000":{"vr":"UL","Value":[1]}}]"#,
            SourceError::InvalidJsonTag { attribute: 0 },
        ),
        (
            br#"[{"00081115":{"vr":"SQ","Value":[null]}}]"#,
            SourceError::InvalidJsonValue { attribute: 0 },
        ),
    ];
    for (json, expected) in cases {
        assert_eq!(
            source(SourceResponseKind::QidoJson, json.to_vec()).err(),
            Some(*expected)
        );
    }
}

#[test]
fn wado_rs_instance_multipart_parses_one_and_many_part10_objects() {
    let first = part10(2);
    let second = part10(3);
    for expected in [
        vec![first.as_slice()],
        vec![first.as_slice(), second.as_slice()],
    ] {
        let body = multipart(
            "synthetic-boundary",
            &expected
                .iter()
                .map(|bytes| ("application/dicom", *bytes))
                .collect::<Vec<_>>(),
        );
        let kind = SourceResponseKind::WadoRsInstances {
            boundary: "synthetic-boundary".to_owned(),
        };
        let result = source(kind, body);
        assert!(result.is_ok(), "the multipart fixture should parse");
        assert!(matches!(&result, Ok(SourceBatch::Instances(_))));
        let Ok(SourceBatch::Instances(instances)) = result else {
            return;
        };
        assert_eq!(instances.len(), expected.len());
        for instance in instances {
            assert_eq!(instance.transfer_syntax().uid(), EXPLICIT_VR_LE);
        }
    }
}

#[test]
fn wado_uri_parses_one_part10_object_without_a_multipart_wrapper() {
    let result = source(SourceResponseKind::WadoUriPart10, part10(7));
    assert!(result.is_ok(), "the WADO-URI fixture should parse");
    assert!(matches!(&result, Ok(SourceBatch::Instances(_))));
    let Ok(SourceBatch::Instances(instances)) = result else {
        return;
    };
    assert_eq!(instances.len(), 1);
    assert_eq!(
        instances
            .first()
            .map(|instance| instance.transfer_syntax().uid()),
        Some(EXPLICIT_VR_LE)
    );
}

#[test]
fn selected_codec_catalogue_matches_corpus_and_f016_dispatch() {
    let selected: BTreeSet<_> = KNOWN_TRANSFER_SYNTAXES.iter().copied().collect();
    // The catalogue carries the corpus's image syntaxes plus the sixteen
    // video syntaxes of PS3.6 Table A-1. The registry's stream answer is the
    // split's authority on both sides: the corpus's image rows are exactly
    // the catalogue's image syntaxes, and its video rows, F-241's synthetic
    // clips, are a subset of the sixteen.
    let registry = Registry::new();
    let is_image = |uid: &&str| registry.capability(uid) != Capability::Stream;
    let image: BTreeSet<_> = selected.iter().copied().filter(&is_image).collect();
    assert_eq!(selected.len() - image.len(), 16);
    let corpus = corpus_transfer_syntaxes();
    let corpus_image: BTreeSet<_> = corpus.iter().copied().filter(&is_image).collect();
    assert_eq!(image, corpus_image);
    assert!(
        corpus
            .difference(&corpus_image)
            .all(|uid| selected.contains(uid))
    );

    for uid in KNOWN_TRANSFER_SYNTAXES {
        // PS3.5 A.5 carries the data set as a raw Deflate stream. 03 00 is the
        // complete empty fixed-Huffman block. Other dispatch paths accept an
        // empty data set and append their own completion sentinel internally.
        let data_set: &[u8] = if *uid == "1.2.840.10008.1.2.1.99" {
            &[0x03, 0x00]
        } else {
            &[]
        };
        let parsed = parse_part10(&part10_with_meta(uid, SOP_INSTANCE_UID, data_set));
        assert!(
            parsed.is_ok(),
            "F-016 dispatch must accept selected Transfer Syntax UID {uid}: {parsed:?}"
        );
        assert_eq!(
            parsed.map(|instance| instance.transfer_syntax().uid()),
            Ok(*uid)
        );
    }
}

#[test]
fn frame_multipart_returns_ordered_ranges_without_splitting_payload_lookalikes() {
    // PS3.18 8.6.1.2.1: only CRLF + DASH + the complete boundary + a legal
    // delimiter suffix separates parts. The first payload contains a prefix
    // lookalike and must remain one byte range.
    let first = b"frame-a\r\n--synthetic-boundaryX\r\nstill-a";
    let second = b"frame-b";
    let body = multipart(
        "synthetic-boundary",
        &[
            ("application/octet-stream", first.as_slice()),
            ("application/octet-stream", second.as_slice()),
        ],
    );
    let kind = SourceResponseKind::WadoRsFrames {
        boundary: "synthetic-boundary".to_owned(),
        media_type: "application/octet-stream".to_owned(),
    };
    let result = source(kind, body);
    assert!(result.is_ok(), "the frame multipart fixture should parse");
    assert!(matches!(&result, Ok(SourceBatch::Frames(_))));
    let Ok(SourceBatch::Frames(frames)) = result else {
        return;
    };
    assert_eq!(frames.parts().len(), 2);
    assert_eq!(frames.part_bytes(0), Some(first.as_slice()));
    assert_eq!(frames.part_bytes(1), Some(second.as_slice()));
    assert_eq!(
        frames.parts().first().map(|part| part.media_type()),
        Some("application/octet-stream")
    );
    assert!(
        frames
            .parts()
            .first()
            .is_some_and(|part| part.range().end <= frames.bytes().len())
    );
}

#[test]
fn frame_parts_retain_parameterized_media_type_evidence() {
    const FRAME_TRANSFER_SYNTAX: &str = "1.2.840.10008.1.2.4.80";
    let media_type = format!("image/jls; transfer-syntax={FRAME_TRANSFER_SYNTAX}");
    let body = multipart("frame-edge", &[(media_type.as_str(), b"encoded")]);
    let result = source(
        SourceResponseKind::WadoRsFrames {
            boundary: "frame-edge".to_owned(),
            media_type: media_type.clone(),
        },
        body,
    );
    assert!(result.is_ok());
    assert!(matches!(&result, Ok(SourceBatch::Frames(_))));
    let Ok(SourceBatch::Frames(frames)) = result else {
        return;
    };
    assert_eq!(
        frames.parts().first().map(|part| part.media_type()),
        Some(media_type.as_str())
    );
    assert_eq!(
        frames
            .parts()
            .first()
            .and_then(|part| part.transfer_syntax()),
        Some(FRAME_TRANSFER_SYNTAX)
    );
    assert_eq!(
        Registry::new().capability(FRAME_TRANSFER_SYNTAX),
        Capability::KnownUnavailable
    );
}

#[test]
fn multipart_refuses_invalid_boundaries_framing_and_media_types() {
    let valid = multipart("edge", &[("application/dicom", part10(1).as_slice())]);
    assert_eq!(
        source(
            SourceResponseKind::WadoRsInstances {
                boundary: "bad boundary ".to_owned(),
            },
            valid.clone(),
        )
        .err(),
        Some(SourceError::InvalidMultipartBoundary)
    );
    assert_eq!(
        source(
            SourceResponseKind::WadoRsInstances {
                boundary: "edge".to_owned(),
            },
            b"--edge\nContent-Type: application/dicom\n\nbytes--edge--".to_vec(),
        )
        .err(),
        Some(SourceError::InvalidMultipart)
    );
    let wrong = multipart("edge", &[("application/octet-stream", b"bytes")]);
    assert_eq!(
        source(
            SourceResponseKind::WadoRsInstances {
                boundary: "edge".to_owned(),
            },
            wrong,
        )
        .err(),
        Some(SourceError::InvalidPartMediaType { part: 0 })
    );
}

#[test]
fn multipart_requires_resource_headers_and_matching_content_length() {
    let missing_location =
        b"--edge\r\nContent-Type: application/dicom\r\nContent-Length: 5\r\n\r\nbytes\r\n--edge--"
            .to_vec();
    let wrong_length = b"--edge\r\nContent-Type: application/dicom\r\nContent-Location: /synthetic/0\r\nContent-Length: 4\r\n\r\nbytes\r\n--edge--".to_vec();
    let signed_length = b"--edge\r\nContent-Type: application/dicom\r\nContent-Location: /synthetic/0\r\nContent-Length: +5\r\n\r\nbytes\r\n--edge--".to_vec();
    let conflicting_transfer = b"--edge\r\nContent-Type: application/dicom\r\nContent-Location: /synthetic/0\r\nContent-Length: 5\r\nTransfer-Encoding: identity\r\n\r\nbytes\r\n--edge--".to_vec();
    for body in [
        missing_location,
        wrong_length,
        signed_length,
        conflicting_transfer,
    ] {
        assert_eq!(
            source(
                SourceResponseKind::WadoRsInstances {
                    boundary: "edge".to_owned(),
                },
                body,
            )
            .err(),
            Some(SourceError::InvalidMultipart)
        );
    }

    let transfer_encoded = b"--edge\r\nContent-Type: application/octet-stream\r\nContent-Location: /synthetic/0\r\nTransfer-Encoding: identity\r\n\r\nbytes\r\n--edge--".to_vec();
    assert!(matches!(
        source(
            SourceResponseKind::WadoRsFrames {
                boundary: "edge".to_owned(),
                media_type: "application/octet-stream".to_owned(),
            },
            transfer_encoded,
        ),
        Ok(SourceBatch::Frames(_))
    ));
}

#[test]
fn multipart_requires_exact_header_names_and_uri_reference_locations() {
    let whitespace_before_colon = b"--edge\r\nContent-Type : application/octet-stream\r\nContent-Location: /synthetic/0\r\nContent-Length: 5\r\n\r\nbytes\r\n--edge--".to_vec();
    let invalid_space = b"--edge\r\nContent-Type: application/octet-stream\r\nContent-Location: not a URI\r\nContent-Length: 5\r\n\r\nbytes\r\n--edge--".to_vec();
    let invalid_percent = b"--edge\r\nContent-Type: application/octet-stream\r\nContent-Location: /synthetic/%ZZ\r\nContent-Length: 5\r\n\r\nbytes\r\n--edge--".to_vec();
    for body in [whitespace_before_colon, invalid_space, invalid_percent] {
        assert_eq!(
            source(
                SourceResponseKind::WadoRsFrames {
                    boundary: "edge".to_owned(),
                    media_type: "application/octet-stream".to_owned(),
                },
                body,
            )
            .err(),
            Some(SourceError::InvalidMultipart)
        );
    }

    let relative = b"--edge\r\nContent-Type: application/octet-stream\r\nContent-Location: ../frames/1?synthetic=true\r\nContent-Length: 5\r\n\r\nbytes\r\n--edge--".to_vec();
    assert!(matches!(
        source(
            SourceResponseKind::WadoRsFrames {
                boundary: "edge".to_owned(),
                media_type: "application/octet-stream".to_owned(),
            },
            relative,
        ),
        Ok(SourceBatch::Frames(_))
    ));
}

#[test]
fn source_errors_never_retain_response_values_or_parser_text() {
    let marker = "SYNTHETIC_SECRET_MARKER";
    let malformed = format!(r#"[{{"00080060":{{"vr":"CS","Value":{{"marker":"{marker}"}}}}}}]"#);
    let error = source(SourceResponseKind::QidoJson, malformed.into_bytes())
        .err()
        .unwrap_or(SourceError::InvalidJson);
    assert!(!format!("{error}").contains(marker));
    assert!(!format!("{error:?}").contains(marker));

    let duplicate = format!(
        r#"[{{"00080060":{{"vr":"CS","Value":["{marker}"]}},"00080060":{{"vr":"CS","Value":["MR"]}}}}]"#
    );
    let duplicate_error = source(SourceResponseKind::QidoJson, duplicate.into_bytes())
        .err()
        .unwrap_or(SourceError::InvalidJsonRoot);
    assert_eq!(duplicate_error, SourceError::InvalidJson);
    assert!(!format!("{duplicate_error}").contains(marker));
    assert!(!format!("{duplicate_error:?}").contains(marker));

    let parse_error = source(
        SourceResponseKind::WadoUriPart10,
        marker.as_bytes().to_vec(),
    )
    .err()
    .unwrap_or(SourceError::InvalidJson);
    assert!(!format!("{parse_error}").contains(marker));
    assert!(!format!("{parse_error:?}").contains(marker));
}

#[test]
fn dicomweb_source_satisfies_the_transport_neutral_series_source_contract() {
    fn consume(
        source: &impl SeriesSource,
        response: SourceResponse,
    ) -> Result<SourceBatch, SourceError> {
        source.consume(response)
    }

    let result = consume(
        &DicomwebSource,
        SourceResponse::new(SourceResponseKind::QidoJson, b"[]".to_vec()),
    );
    assert!(matches!(result, Ok(SourceBatch::Query(data_sets)) if data_sets.is_empty()));
}

#[test]
fn f245_source_qido_encoded_cap() {
    let body = b"[]";
    let limits = SourceResponseLimits {
        encoded_body_max: 2,
        decoded_max: usize::MAX,
        max_parts: 1,
        max_rows: 0,
    };
    let result = DicomwebSource.consume_borrowed(body, &SourceResponseKind::QidoJson, &limits);
    assert!(
        matches!(result, Ok(SourceBatch::Query(rows)) if rows.is_empty()),
        "2 byte body within 2 byte cap must yield empty Query"
    );
    let tight = SourceResponseLimits {
        encoded_body_max: 1,
        ..limits
    };
    let capped = DicomwebSource.consume_borrowed(body, &SourceResponseKind::QidoJson, &tight);
    assert!(
        capped.err() == Some(SourceError::SizeLimit),
        "same body must hit SizeLimit under 1 byte cap"
    );
    let legacy = source(SourceResponseKind::QidoJson, body.to_vec());
    assert!(
        matches!(legacy, Ok(SourceBatch::Query(rows)) if rows.is_empty()),
        "legacy source helper must return empty Query for same bytes"
    );
}

#[test]
fn f245_source_qido_root_row_cap() {
    let mk = || SourceResponseLimits {
        encoded_body_max: usize::MAX,
        decoded_max: usize::MAX,
        max_parts: 1,
        max_rows: usize::MAX,
    };
    let src = DicomwebSource;
    let empty = b"[]";
    let mut lim = mk();
    lim.encoded_body_max = 2;
    lim.max_rows = 0;
    let r = src.consume_borrowed(empty, &SourceResponseKind::QidoJson, &lim);
    assert!(matches!(r, Ok(SourceBatch::Query(rows)) if rows.is_empty()));
    let two = b"[{},{}]";
    let mut lim = mk();
    lim.encoded_body_max = two.len();
    lim.max_rows = 2;
    let r = src.consume_borrowed(two, &SourceResponseKind::QidoJson, &lim);
    assert!(matches!(r, Ok(SourceBatch::Query(rows)) if rows.len() == 2));
    let mut lim = mk();
    lim.encoded_body_max = two.len();
    lim.max_rows = 1;
    let r = src
        .consume_borrowed(two, &SourceResponseKind::QidoJson, &lim)
        .err();
    assert!(matches!(r, Some(SourceError::SizeLimit)));
    let nested = br#"[{"00080008":{"vr":"CS","Value":["ORIGINAL","PRIMARY","AXIAL"]}}]"#;
    let mut lim = mk();
    lim.encoded_body_max = nested.len();
    lim.max_rows = 1;
    let r = src.consume_borrowed(nested, &SourceResponseKind::QidoJson, &lim);
    assert!(matches!(r, Ok(SourceBatch::Query(rows)) if rows.len() == 1));
    let one = b"[{}]";
    let mut lim = mk();
    lim.encoded_body_max = 4;
    lim.max_rows = 0;
    let r = src
        .consume_borrowed(one, &SourceResponseKind::QidoJson, &lim)
        .err();
    assert!(matches!(r, Some(SourceError::SizeLimit)));
}

#[test]
fn f245_source_second_part_is_refused_before_part10_parse() {
    let first = part10(7);
    let second: &[u8] = b"not-Part10";
    let body = multipart(
        "f245",
        &[("application/dicom", &first), ("application/dicom", second)],
    );
    let kind = SourceResponseKind::WadoRsInstances {
        boundary: String::from("f245"),
    };
    let limits = SourceResponseLimits {
        encoded_body_max: body.len(),
        decoded_max: usize::MAX,
        max_parts: 1,
        max_rows: 20000,
    };
    let actual = DicomwebSource.consume_borrowed(&body, &kind, &limits);
    assert_eq!(actual.err(), Some(SourceError::SizeLimit));
    assert!(matches!(
        source(kind, body),
        Err(SourceError::InvalidPart10 { part: 1, .. })
    ));
}

#[test]
fn f245_source_decoded_cap_reaches_part10() {
    let first = part10(7);
    let body = multipart("f245", &[("application/dicom", first.as_slice())]);
    let kind = SourceResponseKind::WadoRsInstances {
        boundary: String::from("f245"),
    };
    let limits = SourceResponseLimits {
        encoded_body_max: body.len(),
        decoded_max: 0,
        max_parts: 1,
        max_rows: 20000,
    };
    let err = DicomwebSource.consume_borrowed(&body, &kind, &limits).err();
    assert_eq!(err, Some(SourceError::SizeLimit));
    let relaxed = SourceResponseLimits {
        decoded_max: usize::MAX,
        ..limits
    };
    let result = DicomwebSource.consume_borrowed(&body, &kind, &relaxed);
    assert!(matches!(result, Ok(SourceBatch::Instances(instances)) if instances.len() == 1));
}

#[test]
fn f245_source_unsupported_kinds_never_fall_back() {
    let raw = b"[]";
    let limits = SourceResponseLimits {
        encoded_body_max: 2,
        decoded_max: usize::MAX,
        max_parts: 1,
        max_rows: 0,
    };
    // F-299 admits WadoUriPart10 through the bounded parse, so the frames
    // kind is the one borrowed representation left without an arm. The
    // admitted kind must refuse these bytes as Part 10, never fall back.
    let kinds = [SourceResponseKind::WadoRsFrames {
        boundary: String::from("f245"),
        media_type: String::from("application/octet-stream"),
    }];
    for kind in kinds.iter() {
        let result = DicomwebSource.consume_borrowed(raw, kind, &limits);
        assert_eq!(result.err(), Some(SourceError::UnsupportedRepresentation));
    }
    let admitted =
        DicomwebSource.consume_borrowed(raw, &SourceResponseKind::WadoUriPart10, &limits);
    assert!(matches!(
        admitted,
        Err(SourceError::InvalidPart10 { part: 0, .. })
    ));
}

// F-241 shared native expected-identity controls. The identity UIDs are
// synthetic and hand encoded, per PS3.5 9.1 and PS3.5 6.2.

// PS3.5 7.1.2: an Explicit VR Value Field holds an even number of bytes, so
// a UI value is NUL padded to even length before any builder encodes it.
fn assert_even_fixture_value(value: &[u8]) {
    assert!(
        value.len().is_multiple_of(2),
        "fixture UI value must be NUL padded to even length before encoding"
    );
}

fn identity_data_set(study: &[u8], series: &[u8], instance: &[u8]) -> Vec<u8> {
    assert_even_fixture_value(study);
    assert_even_fixture_value(series);
    assert_even_fixture_value(instance);
    // PS3.5 7.1: data set elements are ordered by increasing tag.
    let mut data_set = Vec::new();
    data_set.extend(explicit_element((0x0008, 0x0016), *b"UI", SOP_CLASS_UID));
    data_set.extend(explicit_element((0x0008, 0x0018), *b"UI", instance));
    data_set.extend(explicit_element((0x0020, 0x000D), *b"UI", study));
    data_set.extend(explicit_element((0x0020, 0x000E), *b"UI", series));
    // The Part 10 meta group repeats the data set SOPInstanceUID value so the
    // synthetic file is a self-consistent object, never a contradictory one.
    part10_with_meta(EXPLICIT_VR_LE, instance, &data_set)
}

fn identity_data_set_without_instance(study: &[u8], series: &[u8]) -> Vec<u8> {
    assert_even_fixture_value(study);
    assert_even_fixture_value(series);
    let mut data_set = Vec::new();
    data_set.extend(explicit_element((0x0008, 0x0016), *b"UI", SOP_CLASS_UID));
    data_set.extend(explicit_element((0x0020, 0x000D), *b"UI", study));
    data_set.extend(explicit_element((0x0020, 0x000E), *b"UI", series));
    // The intended fault is the absent data set SOPInstanceUID, so the meta
    // group keeps the shared SOP_INSTANCE_UID constant here.
    part10_with_meta(EXPLICIT_VR_LE, SOP_INSTANCE_UID, &data_set)
}

fn identity_data_set_with_series_vr(study: &[u8], series: &[u8], vr: [u8; 2]) -> Vec<u8> {
    assert_even_fixture_value(study);
    assert_even_fixture_value(series);
    // PS3.5 7.1: data set elements are ordered by increasing tag.
    let mut data_set = Vec::new();
    data_set.extend(explicit_element((0x0008, 0x0016), *b"UI", SOP_CLASS_UID));
    data_set.extend(explicit_element((0x0008, 0x0018), *b"UI", b"2.25.3"));
    data_set.extend(explicit_element((0x0020, 0x000D), *b"UI", study));
    data_set.extend(explicit_element((0x0020, 0x000E), vr, series));
    // Meta pairs with the data set SOPInstanceUID, the wrong VR on the series
    // element is the only fault in this fixture.
    part10_with_meta(EXPLICIT_VR_LE, b"2.25.3", &data_set)
}

fn identity_object(raw: &[u8]) -> Option<ocelli_dicom::DefaultDicomObject> {
    let parsed = parse_part10(raw);
    assert!(parsed.is_ok(), "synthetic identity Part 10 must parse");
    parsed.ok().map(|parsed| parsed.into_object())
}

#[test]
fn f241_uid_syntax_rules_follow_ps3_5_9_1() {
    assert!(is_valid_uid("2.25.1"));
    assert!(is_valid_uid("0"));
    assert!(is_valid_uid("0.25"));
    assert!(is_valid_uid("1.2.840.10008.5.1.4.1.1.2"));
    let long_ok = format!("1.2.840.10008.5.1.4.1.1.2.{}", "2".repeat(64 - 26));
    assert_eq!(long_ok.len(), 64);
    assert!(is_valid_uid(&long_ok));
    assert!(!is_valid_uid(""));
    assert!(!is_valid_uid(".2.25"));
    assert!(!is_valid_uid("2.25."));
    assert!(!is_valid_uid("2..25"));
    assert!(!is_valid_uid("2.25.a"));
    assert!(!is_valid_uid("01.25"));
    assert!(!is_valid_uid("2.25.1 "));
    assert!(!is_valid_uid("2.25.1\0"));
    assert!(!is_valid_uid(&format!("{long_ok}3")));
}

#[test]
fn f241_expected_identity_refuses_malformed_requests_statically() {
    for (study, series, instance) in [
        ("2.25.01", "2.25.2", "2.25.3"),
        ("2.25.1", "", "2.25.3"),
        ("2.25.1", "2.25.2", "2.25.3."),
    ] {
        let built = ExpectedInstanceIdentity::try_new(study, series, instance);
        assert_eq!(built.err(), Some(ExpectedIdentityError::InvalidRequest));
    }
    let built = ExpectedInstanceIdentity::try_new("2.25.1", "2.25.2", "2.25.3");
    assert_eq!(
        built,
        Ok(ExpectedInstanceIdentity {
            study_uid: "2.25.1".to_string(),
            series_uid: "2.25.2".to_string(),
            instance_uid: "2.25.3".to_string(),
        })
    );
}

#[test]
fn f241_requested_identity_accepts_exact_match_and_normalizes_padding() {
    let built = ExpectedInstanceIdentity::try_new("2.25.1", "2.25.2", "2.25.30");
    assert!(built.is_ok(), "padded request triple must be well-formed");
    let Ok(expected) = built else {
        return;
    };
    // PS3.5 6.2: the odd-length UID value carries one trailing NULL pad.
    let Some(object) = identity_object(&identity_data_set(b"2.25.1", b"2.25.2", b"2.25.30\0"))
    else {
        return;
    };
    let identity = requested_instance_identity(&object, &expected);
    assert!(identity.is_ok(), "matching identity must be accepted");
    let Ok(identity) = identity else {
        return;
    };
    assert_eq!(identity.study_uid, "2.25.1");
    assert_eq!(identity.series_uid, "2.25.2");
    assert_eq!(identity.instance_uid, "2.25.30");
}

#[test]
fn f241_requested_identity_refuses_each_static_fault() {
    let built = ExpectedInstanceIdentity::try_new("2.25.1", "2.25.2", "2.25.3");
    assert!(built.is_ok(), "requested triple must be well-formed");
    let Ok(expected) = built else {
        return;
    };
    // Missing SOPInstanceUID.
    let Some(object) = identity_object(&identity_data_set_without_instance(b"2.25.1", b"2.25.2"))
    else {
        return;
    };
    assert_eq!(
        requested_instance_identity(&object, &expected).err(),
        Some(ExpectedIdentityError::InvalidValue)
    );
    // Wrong VR on SeriesInstanceUID.
    let Some(object) = identity_object(&identity_data_set_with_series_vr(
        b"2.25.1", b"2.25.2", *b"LO",
    )) else {
        return;
    };
    assert_eq!(
        requested_instance_identity(&object, &expected).err(),
        Some(ExpectedIdentityError::InvalidValue)
    );
    // Wrong multiplicity on StudyInstanceUID.
    let Some(object) =
        identity_object(&identity_data_set(b"2.25.1\\2.25.99", b"2.25.2", b"2.25.3"))
    else {
        return;
    };
    assert_eq!(
        requested_instance_identity(&object, &expected).err(),
        Some(ExpectedIdentityError::InvalidValue)
    );
    // Invalid UID syntax in the parsed StudyInstanceUID.
    let Some(object) = identity_object(&identity_data_set(b"2.25.001", b"2.25.2", b"2.25.3"))
    else {
        return;
    };
    assert_eq!(
        requested_instance_identity(&object, &expected).err(),
        Some(ExpectedIdentityError::InvalidValue)
    );
    // Wrong individual tuple members.
    for (study, series, instance) in [
        ("2.25.9", "2.25.2", "2.25.3"),
        ("2.25.1", "2.25.9", "2.25.3"),
        ("2.25.1", "2.25.2", "2.25.9"),
    ] {
        let Some(object) = identity_object(&identity_data_set(
            study.as_bytes(),
            series.as_bytes(),
            instance.as_bytes(),
        )) else {
            return;
        };
        assert_eq!(
            requested_instance_identity(&object, &expected).err(),
            Some(ExpectedIdentityError::InvalidValue),
            "member mismatch must refuse"
        );
    }
}

#[test]
fn native_slide_frame_requires_the_requested_resource_and_native_pixels() {
    use ocelli_dicom::native_slide_frame;

    let expected = "https://archive.test/studies/2.25.1/series/2.25.2/instances/2.25.3/frames/1";
    let octets = "application/octet-stream";
    let media = "multipart/related; type=\"application/octet-stream\"; boundary=Frame_144";
    let body = |location: &str, part_media: &str, length: &str, value: &[u8]| {
        [
            format!("--Frame_144\r\nContent-Type: {part_media}\r\nContent-Location: {location}\r\n{length}\r\n\r\n").as_bytes(),
            value,
            b"\r\n--Frame_144--\r\n",
        ].concat()
    };
    let samples = [1, 2, 3, 4];
    for location in [
        expected,
        "https://archive.test:443/studies/2.25.1/series/2.25.2/instances/2.25.3/frames/1",
        "/studies/2.25.1/series/2.25.2/instances/2.25.3/frames/1",
        "1",
    ] {
        assert_eq!(
            native_slide_frame(
                &body(location, octets, "Content-Length: 4", &samples),
                media,
                expected,
                4
            ),
            Ok(samples.as_slice())
        );
    }
    for location in [
        "2",
        "https://wrong.test/studies/2.25.1/series/2.25.2/instances/2.25.3/frames/1",
        "https://archive.test:444/studies/2.25.1/series/2.25.2/instances/2.25.3/frames/1",
    ] {
        assert!(
            native_slide_frame(
                &body(location, octets, "Content-Length: 4", &samples),
                media,
                expected,
                4
            )
            .is_err()
        );
    }
    for (part_media, length) in [
        ("image/jpeg", "Content-Length: 4"),
        (
            "application/octet-stream; transfer-syntax=1.2.840.10008.1.2.4.50",
            "Content-Length: 4",
        ),
        (octets, "Content-Length: 3"),
        (octets, "Transfer-Encoding: base64"),
    ] {
        assert!(
            native_slide_frame(
                &body(expected, part_media, length, &samples),
                media,
                expected,
                4
            )
            .is_err()
        );
    }
    assert!(
        native_slide_frame(
            &body(expected, octets, "Content-Length: 4", &samples),
            media,
            expected,
            6
        )
        .is_err()
    );
}

#[test]
fn slide_profile_bulk_resolution_keeps_archive_origin_and_resource_identity()
-> Result<(), SourceError> {
    use ocelli_dicom::{native_slide_profile, slide_profile_url};

    let metadata = "https://archive.test/studies/2.25.1/series/2.25.2/metadata";
    let url = slide_profile_url(metadata, "bulk/profile?part=1")?;
    assert_eq!(
        url,
        "https://archive.test/studies/2.25.1/series/2.25.2/bulk/profile?part=1"
    );
    for uri in [
        "http://archive.test/profile",
        "//outside.test/profile",
        "https://archive.test:444/profile",
        "https://user@archive.test/profile",
        "/profile#fragment",
    ] {
        assert!(slide_profile_url(metadata, uri).is_err(), "{uri}");
    }
    assert!(slide_profile_url(metadata, "https://archive.test:443/profile").is_ok());
    let payload = b"synthetic profile";
    assert_eq!(
        native_slide_profile(payload, "application/octet-stream", &url)?,
        payload
    );
    assert_eq!(
        native_slide_profile(
            payload,
            "application/octet-stream; transfer-syntax=1.2.840.10008.1.2.1",
            &url
        )?,
        payload
    );
    assert!(
        native_slide_profile(
            payload,
            "application/octet-stream; transfer-syntax=1.2.840.10008.1.2.4.50",
            &url
        )
        .is_err()
    );
    let part = format!(
        "--Test\r\nContent-Type: application/octet-stream\r\nContent-Location: {url}\r\nContent-Length: {}\r\n\r\n",
        payload.len(),
    );
    let response = [part.as_bytes(), payload, b"\r\n--Test--\r\n"].concat();
    let media = "multipart/related; type=\"application/octet-stream\"; boundary=Test";
    assert_eq!(native_slide_profile(&response, media, &url)?, payload);
    assert!(native_slide_profile(&response, media, &url.replace("part=1", "part=2")).is_err());
    Ok(())
}
