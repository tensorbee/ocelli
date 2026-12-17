//! Independent route controls, with inputs/expected values prepared before
//! GLM's implementation. PS3.3 C.7.6.16.2.9/.10 and C.11.2.
//! This tiny enhanced-shaped fixture exercises supported parser metadata,
//! not full Enhanced CT IOD conformance. It contains no patient attributes.
#![cfg(feature = "decode-worker")]
use ocelli_wasm::remote::StagedDecode;

const STUDY: &str = "2.25.202001";
const SERIES: &str = "2.25.202002";
const INSTANCE: &str = "2.25.2020001";
const BOUNDARY: &str = "ocelli-f202-root-independent";
const SOP: &str = "1.2.840.10008.5.1.4.1.1.2.1";

fn el(group: u16, element: u16, vr: &str, value: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(group.to_le_bytes());
    out.extend(element.to_le_bytes());
    out.extend(vr.as_bytes());
    if ["OB", "OW", "SQ"].contains(&vr) {
        out.extend([0, 0]);
        out.extend(
            u32::try_from(value.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        );
    } else {
        out.extend(
            u16::try_from(value.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        );
    }
    out.extend(value);
    out
}
fn text(group: u16, element: u16, vr: &str, value: &str) -> Vec<u8> {
    let mut bytes = value.as_bytes().to_vec();
    if !bytes.len().is_multiple_of(2) {
        bytes.push(if vr == "UI" { 0 } else { b' ' });
    }
    el(group, element, vr, bytes)
}
fn us(element: u16, value: u16) -> Vec<u8> {
    el(0x0028, element, "US", value.to_le_bytes().to_vec())
}
fn item(value: Vec<u8>) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(0xfffe_u16.to_le_bytes());
    bytes.extend(0xe000_u16.to_le_bytes());
    bytes.extend(
        u32::try_from(value.len())
            .unwrap_or_else(|_| unreachable!("tiny fixture"))
            .to_le_bytes(),
    );
    bytes.extend(value);
    bytes
}
fn fixture() -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny fixture"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    let mut frames = Vec::new();
    for (slope, intercept, center, width, function) in [
        ("1", "-1024", "40", "400", "LINEAR"),
        ("2", "0", "2000", "400", "LINEAR"),
        ("0.5", "-100", "400", "200", "LINEAR_EXACT"),
    ] {
        let window = [
            text(0x28, 0x1050, "DS", center),
            text(0x28, 0x1051, "DS", width),
            text(0x28, 0x1056, "CS", function),
        ]
        .concat();
        let rescale = [
            text(0x28, 0x1052, "DS", intercept),
            text(0x28, 0x1053, "DS", slope),
        ]
        .concat();
        frames.extend(item(
            [
                el(0x28, 0x9132, "SQ", item(window)),
                el(0x28, 0x9145, "SQ", item(rescale)),
            ]
            .concat(),
        ));
    }
    let pixels = [1000_u16; 3]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "CT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "3"),
            us(0x10, 1),
            us(0x11, 1),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "3"),
            text(0x28, 0x1056, "CS", "SIGMOID"),
            el(0x5200, 0x9230, "SQ", frames),
            el(0x7fe0, 0x10, "OW", pixels),
        ]
        .concat(),
    );
    multipart(file)
}

fn multipart(file: Vec<u8>) -> Vec<u8> {
    // The existing bounded source requires these three part headers.
    // This matches its public positive multipart fixture, without changing
    // the source parser or the independently expected decoded quantities.
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: https://synthetic.invalid/instances/{INSTANCE}\r\nContent-Length: {}\r\n\r\n",
        file.len()
    ).into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

#[test]
fn independent_per_frame_samples_and_wire_facts_survive_out_of_order_steps() {
    let body = fixture();
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&body);
    let staged = route
        .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
        .map_err(|error| error.code());
    assert!(
        staged.is_ok(),
        "independent fixture staging failed: {staged:?}"
    );
    assert_eq!(route.parse_count(), 1);
    assert_eq!(
        route.alloc(len),
        0,
        "a staged body cannot be replaced by an allocation"
    );
    assert_eq!(route.bulk_ticket(), ticket);
    let samples_address = route.sample_ptr();
    let facts_address = route.facts_ptr();
    // Stored1000 resolves to -24,2000,400. All are exactly representable
    // binary32 integers. Expected bytes and76-byte records below derive from
    // the independent rational fixture, not these implementation constants.
    let samples = [[0, 0, 192, 193], [0, 0, 250, 68], [0, 0, 200, 67]];
    for frame in [0_u32, 1, 2, 1, 0] {
        assert_eq!(
            route
                .decode_staged(frame, STUDY, SERIES, INSTANCE)
                .map_err(|e| e.code()),
            Ok(4)
        );
        let at = usize::try_from(frame).unwrap_or_else(|_| unreachable!("small frame"));
        assert_eq!(
            route.samples(),
            *samples
                .get(at)
                .unwrap_or_else(|| unreachable!("small frame"))
        );
        let facts = route.facts();
        assert_eq!(facts.len(), 76);
        for (offset, expected) in EXPECTED_FACTS
            .get(at)
            .unwrap_or_else(|| unreachable!("small frame"))
            .iter()
            .enumerate()
        {
            // Content and series identities are independently uncomputed in
            // this fixture. No full-record identity acceptance is claimed.
            if !(52..68).contains(&offset) {
                assert_eq!(
                    facts.get(offset),
                    Some(expected),
                    "frame{frame} byte{offset}"
                );
            }
        }
        assert_eq!(route.sample_ptr(), samples_address);
        assert_eq!(route.facts_ptr(), facts_address);
        assert_eq!(route.bulk_ticket(), ticket);
        assert_eq!(route.parse_count(), 1);
    }
    let before_samples = route.samples().to_vec();
    let before_facts = route.facts().to_vec();
    assert_eq!(
        route
            .decode_staged(999, STUDY, SERIES, "2.25.202999")
            .map_err(|e| e.code()),
        Err("wrong-uid")
    );
    assert_eq!(
        route
            .decode_staged(999, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Err("frame")
    );
    assert_eq!(route.samples(), before_samples);
    assert_eq!(route.facts(), before_facts);
    let _released = route.release_body();
    assert_eq!(route.bulk_ticket(), 0);
    let next = route.alloc(len);
    assert_ne!(next, 0);
    let next_ticket = route.bulk_ticket();
    assert_ne!(next_ticket, ticket);
    assert!(
        !route.release_bulk(ticket),
        "a stale body ticket cannot release the new allocation"
    );
    assert_eq!(route.bulk_ticket(), next_ticket);
}

// Filled from the independently computed, pre-implementation expected.json.
const EXPECTED_FACTS: [[u8; 76]; 3] = [
    [
        0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 0, 0, 32, 66, 0, 0, 200, 67, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 0, 0, 250, 68, 0, 0, 200, 67,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 0, 0, 200, 67, 0, 0, 72, 67, 1,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    ],
];

#[test]
fn independent_fixture_satisfies_the_existing_bounded_source_input_contract() -> Result<(), String>
{
    let kind = ocelli_dicom::SourceResponseKind::WadoRsInstances {
        boundary: BOUNDARY.to_owned(),
    };
    let batch = ocelli_dicom::DicomwebSource
        .consume_borrowed(
            &fixture(),
            &kind,
            &ocelli_dicom::SourceResponseLimits {
                encoded_body_max: 4096,
                decoded_max: 4096,
                max_parts: 1,
                max_rows: 1,
            },
        )
        .map_err(|error| format!("independently encoded multipart rejected: {error:?}"))?;
    assert!(
        matches!(batch, ocelli_dicom::SourceBatch::Instances(ref instances) if instances.len() == 1)
    );
    Ok(())
}

// PS3.5 G.3 permits a two-byte repeat or two one-byte literal runs.
// G.5 gives the single-segment header. Both encodings are even-length,
// decode to [10,10], and require distinct encoded-frame identities.
fn rle_bytes(run: &[u8]) -> Vec<u8> {
    let mut encoded = Vec::new();
    encoded.extend(1_u32.to_le_bytes());
    encoded.extend(64_u32.to_le_bytes());
    encoded.extend([0; 56]);
    encoded.extend(run);
    encoded
}
fn rle_fixture(encoded: &[u8]) -> Vec<u8> {
    let sop = "1.2.840.10008.5.1.4.1.1.2";
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", sop),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.5"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny fixture"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    file.extend(
        [
            text(8, 0x16, "UI", sop),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "CT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            us(0x10, 1),
            us(0x11, 2),
            us(0x100, 8),
            us(0x101, 8),
            us(0x102, 7),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "10"),
            text(0x28, 0x1051, "DS", "20"),
            text(0x28, 0x1056, "CS", "LINEAR_EXACT"),
        ]
        .concat(),
    );
    file.extend([0xe0, 0x7f, 0x10, 0, b'O', b'B', 0, 0, 255, 255, 255, 255]);
    file.extend(item(Vec::new()));
    file.extend(item(encoded.to_vec()));
    file.extend([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0]);
    multipart(file)
}
#[test]
fn independent_rle_encodings_with_equal_pixels_keep_encoded_identity() {
    use ocelli_codec::{
        FrameDesc, FrameDescInput, PixelDataVr, PixelRepresentation, Registry,
        register_native_and_rle_decoders,
    };
    let desc = FrameDesc::new(FrameDescInput {
        rows: 1,
        columns: 2,
        samples_per_pixel: 1,
        bits_allocated: 8,
        bits_stored: 8,
        high_bit: 7,
        pixel_representation: PixelRepresentation::Unsigned,
        photometric_interpretation: "MONOCHROME2".to_owned(),
        pixel_data_vr: PixelDataVr::Ob,
    })
    .unwrap_or_else(|_| unreachable!("independently valid description"));
    let mut registry = Registry::new();
    assert!(register_native_and_rle_decoders(&mut registry).is_ok());
    let cases: [(&[u8], u64); 2] = [
        (&[255, 10], 16739795816260031616),
        (&[0, 10, 0, 10], 13893028285804994119),
    ];
    let mut actual = Vec::new();
    for (run, expected) in cases {
        let encoded = rle_bytes(run);
        let mut decoded = [0; 2];
        assert!(
            registry
                .decode("1.2.840.10008.1.2.5", &encoded, &desc, &mut decoded)
                .is_ok()
        );
        assert_eq!(decoded, [10, 10], "validate fixture before route");
        let body = rle_fixture(&encoded);
        let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
        let mut route = StagedDecode::new();
        let address = route.alloc(len);
        assert_ne!(address, 0);
        let ticket = route.bulk_ticket();
        route
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("admitted slot"))
            .copy_from_slice(&body);
        assert_eq!(
            route
                .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
                .map_err(|e| e.code()),
            Ok(1)
        );
        assert_eq!(
            route
                .decode_staged(0, STUDY, SERIES, INSTANCE)
                .map_err(|e| e.code()),
            Ok(8)
        );
        assert_eq!(route.samples(), [0, 0, 32, 65, 0, 0, 32, 65]);
        let field: [u8; 8] = route
            .facts()
            .get(52..60)
            .unwrap_or_else(|| unreachable!("fixed record"))
            .try_into()
            .unwrap_or_else(|_| unreachable!("fixed field"));
        actual.push((u64::from_le_bytes(field), expected));
    }
    assert_ne!(
        actual
            .first()
            .unwrap_or_else(|| unreachable!("two cases"))
            .0,
        actual.get(1).unwrap_or_else(|| unreachable!("two cases")).0,
        "encoded content must not alias merely because decoded pixels agree"
    );
    for (observed, expected) in actual {
        assert_eq!(observed, expected);
    }
}

fn big_endian_native_fixture() -> Vec<u8> {
    let sop = "1.2.840.10008.5.1.4.1.1.2";
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", sop),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.2"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny fixture"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    let mut elements = vec![
        text(8, 0x16, "UI", sop),
        text(8, 0x18, "UI", INSTANCE),
        text(8, 0x60, "CS", "CT"),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        us(0x10, 1),
        us(0x11, 1),
        us(0x100, 16),
        us(0x101, 16),
        us(0x102, 15),
        us(0x103, 0),
        text(0x28, 0x1050, "DS", "4660"),
        text(0x28, 0x1051, "DS", "200"),
        text(0x28, 0x1056, "CS", "LINEAR_EXACT"),
        el(0x7fe0, 0x10, "OW", vec![0x34, 0x12]),
    ];
    // Convert the explicitly constructed LE elements to BE. Every tag,
    // short/long length and US/OW payload word is independently swapped.
    for element in &mut elements {
        for pair in element
            .get_mut(..4)
            .unwrap_or_else(|| unreachable!("tag"))
            .chunks_exact_mut(2)
        {
            pair.swap(0, 1);
        }
        let word = element.get(4..6) == Some(b"US") || element.get(4..6) == Some(b"OW");
        let long = element.get(4..6) == Some(b"OW");
        let payload = if long {
            element
                .get_mut(8..12)
                .unwrap_or_else(|| unreachable!("length"))
                .reverse();
            12
        } else {
            element
                .get_mut(6..8)
                .unwrap_or_else(|| unreachable!("length"))
                .reverse();
            8
        };
        if word {
            for pair in element
                .get_mut(payload..)
                .unwrap_or_else(|| unreachable!("payload"))
                .chunks_exact_mut(2)
            {
                pair.swap(0, 1);
            }
        }
        file.extend_from_slice(element);
    }
    multipart(file)
}
#[test]
fn independent_native_big_endian_sample_and_encoded_identity() {
    let body = big_endian_native_fixture();
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("slot"))
        .copy_from_slice(&body);
    assert_eq!(
        route
            .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Ok(1)
    );
    assert_eq!(
        route
            .decode_staged(0, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Ok(4)
    );
    assert_eq!(
        route.samples(),
        [0, 160, 145, 69],
        "native decoder output is canonical little-endian before unpack"
    );
    let field: [u8; 8] = route
        .facts()
        .get(52..60)
        .unwrap_or_else(|| unreachable!("fixed record"))
        .try_into()
        .unwrap_or_else(|_| unreachable!("field"));
    assert_eq!(
        u64::from_le_bytes(field),
        7832604162562479415,
        "identity names encoded BE containers"
    );
}

#[test]
fn independent_invalid_frame_window_is_deferred_and_does_not_poison_other_frames() {
    // Match frame1's complete Window Center element, not the same digits
    // inside synthetic UIDs. A same-length non-decimal value preserves
    // transport lengths and every other attribute/frame.
    let mut body = fixture();
    let needle = text(0x28, 0x1050, "DS", "2000");
    let positions: Vec<_> = body
        .windows(needle.len())
        .enumerate()
        .filter_map(|(at, bytes)| (bytes == needle).then_some(at + 8))
        .collect();
    assert_eq!(positions.len(), 1);
    let at = *positions
        .first()
        .unwrap_or_else(|| unreachable!("one center"));
    body.get_mut(at..at + 4)
        .unwrap_or_else(|| unreachable!("found center"))
        .copy_from_slice(b"oops");
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("slot"))
        .copy_from_slice(&body);
    assert_eq!(
        route
            .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Ok(3),
        "retain a per-frame refusal without refusing staging"
    );
    assert_eq!(
        route
            .decode_staged(0, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Ok(4)
    );
    let before_samples = route.samples().to_vec();
    let before_facts = route.facts().to_vec();
    assert_eq!(
        route
            .decode_staged(1, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Err("attribute")
    );
    assert_eq!(route.samples(), before_samples);
    assert_eq!(route.facts(), before_facts);
    assert_eq!(
        route
            .decode_staged(2, STUDY, SERIES, INSTANCE)
            .map_err(|e| e.code()),
        Ok(4)
    );
    assert_eq!(route.samples(), [0, 0, 200, 67]);
    assert_eq!(route.parse_count(), 1);
}

/// Closed synthetic metadata/transfer fixture, not full CT IOD validation.
fn preset_catalogue_fixture(modality: Option<&str>, colour: bool) -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_default()
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    file.extend(text(8, 0x16, "UI", SOP));
    file.extend(text(8, 0x18, "UI", INSTANCE));
    if let Some(modality) = modality {
        file.extend(text(8, 0x60, "CS", modality));
    }
    file.extend(text(0x20, 0x0d, "UI", STUDY));
    file.extend(text(0x20, 0x0e, "UI", SERIES));
    file.extend(us(2, if colour { 3 } else { 1 }));
    file.extend(text(
        0x28,
        4,
        "CS",
        if colour { "RGB" } else { "MONOCHROME2" },
    ));
    if colour {
        file.extend(us(6, 0));
    }
    file.extend(us(0x10, 1));
    file.extend(us(0x11, 1));
    file.extend(us(0x100, if colour { 8 } else { 16 }));
    file.extend(us(0x101, if colour { 8 } else { 16 }));
    file.extend(us(0x102, if colour { 7 } else { 15 }));
    file.extend(us(0x103, 0));
    file.extend(text(0x28, 0x1050, "DS", "40"));
    file.extend(text(0x28, 0x1051, "DS", "400"));
    file.extend(el(
        0x7fe0,
        0x10,
        if colour { "OB" } else { "OW" },
        if colour {
            vec![1, 2, 3, 0]
        } else {
            vec![0xe8, 3]
        },
    ));
    multipart(file)
}
fn stage_preset_fixture(route: &mut StagedDecode, body: &[u8]) {
    let len = u32::try_from(body.len()).unwrap_or_default();
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted synthetic slot"))
        .copy_from_slice(body);
    assert_eq!(
        route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(1)
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_checks_public_api_preserves_the_staged_image() {
    use ocelli_wasm::remote::RemoteError;

    let mut route = StagedDecode::new();
    let file = auto_window_fixture();
    let length = u32::try_from(file.len()).unwrap_or_default();
    let address = route.alloc(length);
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted local synthetic slot"))
        .copy_from_slice(&file);
    let local = route
        .checks_part10(route.bulk_ticket(), length)
        .unwrap_or_else(|_| unreachable!("valid local Checks report"));
    assert!(local > 0);
    assert_eq!(route.bulk_ticket(), 0);
    assert_ne!(route.checks_ptr(), 0);
    assert_eq!(route.release_checks(), 1);
    assert_eq!(route.release_checks(), 0);

    stage_preset_fixture(&mut route, &multipart(file));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    let samples = route.samples().to_vec();
    assert!(route.metadata(STUDY, SERIES, INSTANCE).is_ok());
    let metadata = route.metadata_rows().to_owned();
    assert_eq!(
        route.checks_staged(STUDY, SERIES, "2.25.9"),
        Err(RemoteError::WrongUid.into())
    );
    assert_eq!(route.checks_ptr(), 0);
    assert_eq!(route.checks_staged(STUDY, SERIES, INSTANCE), Ok(local));
    assert_ne!(route.checks_ptr(), 0);
    assert_eq!(route.parse_count(), 1);
    assert_eq!(route.samples(), samples);
    assert_eq!(route.metadata_rows(), metadata);
    assert_eq!(route.release_body(), 1);
    assert_eq!(route.checks_ptr(), 0);
    assert_eq!(route.release_checks(), 0);
}

#[test]
fn staged_ct_catalogue_uses_common_presets_without_a_second_parse_or_facts_change() {
    use ocelli_wasm::remote::RemoteError;
    let mut route = StagedDecode::new();
    assert_eq!(route.stage_presets_json(), Err(RemoteError::Staged));
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("CT"), false));
    let expected = "[{\"id\":\"soft_tissue\",\"label\":\"Soft tissue\",\"center\":40,\"width\":400,\"function\":\"linear\"},{\"id\":\"lung\",\"label\":\"Lung\",\"center\":-600,\"width\":1500,\"function\":\"linear\"},{\"id\":\"bone\",\"label\":\"Bone\",\"center\":300,\"width\":1500,\"function\":\"linear\"}]";
    for _ in 0..3 {
        assert_eq!(route.stage_presets_json().as_deref(), Ok(expected));
        assert_eq!(route.parse_count(), 1);
    }
    assert!(expected.len() < 1024);
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.facts().len(), 76);
    assert_eq!(route.facts().get(72..76), Some([0_u8; 4].as_slice()));
    assert_eq!(route.parse_count(), 1);
    assert_eq!(route.release_body(), 1);
    assert_eq!(route.stage_presets_json(), Err(RemoteError::Staged));
}

#[test]
fn non_ct_absent_multi_modality_and_colour_ct_never_inherit_the_prior_catalogue() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("CT"), false));
    assert_ne!(route.stage_presets_json().as_deref(), Ok("[]"));
    for (modality, colour) in [
        (Some("MR"), false),
        (None, false),
        (Some("CT\\MR"), false),
        (Some("CT"), true),
    ] {
        assert_eq!(route.release_body(), 1);
        stage_preset_fixture(&mut route, &preset_catalogue_fixture(modality, colour));
        assert_eq!(route.stage_presets_json().as_deref(), Ok("[]"));
        assert_eq!(route.parse_count(), 1);
    }
}

#[test]
fn failed_new_native_stage_has_no_catalogue_and_a_valid_retry_uses_its_own_source() {
    use ocelli_wasm::remote::RemoteError;
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("CT"), false));
    assert_eq!(route.release_body(), 1);
    let invalid = [0_u8; 8];
    let address = route.alloc(8);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted tiny slot"))
        .copy_from_slice(&invalid);
    assert!(
        route
            .stage_body(ticket, 8, BOUNDARY, STUDY, SERIES, INSTANCE)
            .is_err()
    );
    assert_eq!(route.stage_presets_json(), Err(RemoteError::Staged));
    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("MR"), false));
    assert_eq!(route.stage_presets_json().as_deref(), Ok("[]"));
    assert_eq!(route.parse_count(), 1);
}

/// PS3.3 10.7.1.3: 4x4 at row2/column1 has a4x8 display footprint.
/// This is source evidence only, not a native View or browser geometry test.
fn aspect_fixture() -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_default()
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    let frames = ["2\\1", "1\\2"]
        .into_iter()
        .flat_map(|spacing| {
            item(el(
                0x28,
                0x9110,
                "SQ",
                item(text(0x28, 0x30, "DS", spacing)),
            ))
        })
        .collect();
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "CT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "2"),
            us(0x10, 4),
            us(0x11, 4),
            text(0x28, 0x30, "DS", "9\\9"),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "-1024"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x5200, 0x9230, "SQ", frames),
            el(
                0x7fe0,
                0x10,
                "OW",
                [1000_u16; 32]
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
                    .collect(),
            ),
        ]
        .concat(),
    );
    multipart(file)
}

#[test]
fn cached_actual_frame_aspect_survives_out_of_order_decode_without_changing_facts() {
    use ocelli_dicom::{DisplayAspectSource, DisplayAspectStatus, FunctionalGroupSource};
    use ocelli_wasm::remote::RemoteError;
    let mut route = StagedDecode::new();
    assert_eq!(route.frame_display_aspect(0), Err(RemoteError::Staged));
    let body = aspect_fixture();
    let len = u32::try_from(body.len()).unwrap_or_default();
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("tiny admitted fixture"))
        .copy_from_slice(&body);
    assert_eq!(
        route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(2)
    );
    for (frame, expected) in [(0, (2.0, 1.0)), (1, (1.0, 2.0)), (0, (2.0, 1.0))] {
        let aspect = route
            .frame_display_aspect(frame)
            .unwrap_or_else(|_| unreachable!("actual frame"));
        assert_eq!((aspect.row_step, aspect.column_step), expected);
        assert_eq!(aspect.status, DisplayAspectStatus::Usable);
        assert_eq!(
            aspect.source,
            DisplayAspectSource::PixelSpacing(FunctionalGroupSource::PerFrame(
                usize::try_from(frame).unwrap_or_default()
            ))
        );
        assert!(aspect.duplicates.contains(FunctionalGroupSource::TopLevel));
        assert_eq!(route.display_aspect_staged(frame), Ok(32));
        assert_ne!(route.display_aspect_ptr(), 0);
        assert_eq!(route.decode_staged(frame, STUDY, SERIES, INSTANCE), Ok(64));
        assert_eq!(route.display_aspect_ptr(), 0);
        assert_eq!(route.display_aspect_staged(frame), Ok(32));
        assert_ne!(route.display_aspect_ptr(), 0);
        assert_eq!(route.facts().len(), 76);
        assert_eq!(route.facts().get(72..76), Some([0_u8; 4].as_slice()));
        assert_eq!(route.parse_count(), 1);
    }
    assert_eq!(route.frame_display_aspect(2), Err(RemoteError::Frame));
    assert_eq!(route.display_aspect_staged(2), Err(RemoteError::Frame));
    assert_eq!(route.display_aspect_ptr(), 0);
    assert_eq!(route.display_aspect_staged(0), Ok(32));
    assert_eq!(route.release_body(), 1);
    assert_eq!(route.frame_display_aspect(0), Err(RemoteError::Staged));
    assert_eq!(route.display_aspect_ptr(), 0);
    assert_eq!(route.display_aspect_staged(0), Err(RemoteError::Staged));
}

#[test]
fn common_aspect_fallback_is_source_owned_and_failed_stage_keeps_none() {
    use ocelli_dicom::{DisplayAspectSource, DisplayAspectStatus};
    use ocelli_wasm::remote::RemoteError;
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("CT"), false));
    for _ in 0..3 {
        let aspect = route
            .frame_display_aspect(0)
            .unwrap_or_else(|_| unreachable!("staged singleton"));
        assert_eq!(aspect.source, DisplayAspectSource::AssumedSquare);
        assert_eq!(aspect.status, DisplayAspectStatus::AssumedSquare);
        assert_eq!((aspect.row_step, aspect.column_step), (1.0, 1.0));
        assert_eq!(route.parse_count(), 1);
    }
    assert_eq!(route.release_body(), 1);
    let address = route.alloc(8);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("tiny slot"))
        .copy_from_slice(&[0; 8]);
    assert!(
        route
            .stage_body(ticket, 8, BOUNDARY, STUDY, SERIES, INSTANCE)
            .is_err()
    );
    assert_eq!(route.frame_display_aspect(0), Err(RemoteError::Staged));
    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("MR"), false));
    assert_eq!(
        route.frame_display_aspect(0).map(|aspect| aspect.status),
        Ok(DisplayAspectStatus::AssumedSquare)
    );
}

// The four builders below are flat single-frame Part 10 instances, explicit
// VR little endian, the same encoding every fixture above uses. Each test
// citing one computes its expected values from PS3.3 in its comments.

/// The shared Part 10 wrapper: the 128-byte preamble, DICM, the file meta
/// group and the dataset elements.
fn flat_instance(dataset: &[u8]) -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny meta"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    file.extend_from_slice(dataset);
    file
}

fn us_words(element: u16, words: &[u16]) -> Vec<u8> {
    el(
        0x28,
        element,
        "US",
        words.iter().copied().flat_map(u16::to_le_bytes).collect(),
    )
}

/// AC16. A monochrome instance with no Window Center, no Window Width and
/// no VOI LUT Sequence, so the decode carries the automatic window. It
/// stores 0 to 99 over 10 by 10 pixels, rescale slope 1 and intercept 0,
/// both exact in f32, so stage 1 is the identity and the stored values are
/// the modality values.
fn auto_window_fixture() -> Vec<u8> {
    let stored = (0_u16..100).flat_map(u16::to_le_bytes).collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 10),
            us(0x11, 10),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// AC19. A monochrome instance whose file window is centre 40, width 400,
/// VOI LUT Function SIGMOID, PS3.3 C.11.2.1.3.1. The pixels are signed
/// 16-bit words, Pixel Representation 1, so the stored values are the four
/// Hounsfield inputs the plan's section 18.3 table names: -160, 40, 240 and
/// -60. Rescale slope 1 and intercept 0 leave them unchanged through stage 1.
fn sigmoid_fixture() -> Vec<u8> {
    let stored = [-160_i16, 40, 240, -60]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 2),
            us(0x11, 2),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 1),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            text(0x28, 0x1056, "CS", "SIGMOID"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// AC21. A palette colour instance with 8-bit indices and 8-bit entries,
/// twelve entries, first mapped input 0, PS3.3 C.7.6.3.1.5's descriptor
/// rule. Entry 2 is red 200, green 100, blue 0 and entry 5 is red 0,
/// green 50, blue 250. Every other entry is 0, including entries 4 and 10,
/// so the decoy the row names is real: Rescale Slope 2 is present, and a
/// palette indexed by a modality value would read entry 4 or entry 10,
/// which are black.
fn palette_fixture() -> Vec<u8> {
    let red = [0_u8, 0, 200, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let green = [0_u8, 0, 100, 0, 0, 50, 0, 0, 0, 0, 0, 0];
    let blue = [0_u8, 0, 0, 0, 0, 250, 0, 0, 0, 0, 0, 0];
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "PALETTE COLOR"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 2),
            us(0x100, 8),
            us(0x101, 8),
            us(0x102, 7),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "2"),
            us_words(0x1101, &[12, 0, 8]),
            us_words(0x1102, &[12, 0, 8]),
            us_words(0x1103, &[12, 0, 8]),
            // The data dictionary gives the Palette LUT Data elements VR
            // OW. The bytes stay one per 8-bit entry, because the
            // descriptors declare 8-bit entries, C.7.6.3.1.5's "equivalent
            // to 8 bits allocated". The packing is deliberate, so a later
            // reader does not word-widen it.
            el(0x28, 0x1201, "OW", red.to_vec()),
            el(0x28, 0x1202, "OW", green.to_vec()),
            el(0x28, 0x1203, "OW", blue.to_vec()),
            el(0x7fe0, 0x10, "OB", vec![2, 5]),
        ]
        .concat(),
    )
}

/// The padding row. A monochrome instance with no window and a declared
/// padding range, PS3.3 C.7.5.1.1.2: Pixel Padding Value 100 and Pixel
/// Padding Range Limit 149. It stores 0 to 149 over 15 by 10 pixels,
/// rescale slope 1 and intercept 0.
fn padded_instance() -> Vec<u8> {
    let stored = (0_u16..150).flat_map(u16::to_le_bytes).collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 15),
            us(0x11, 10),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            us(0x120, 100),
            us(0x121, 149),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// A windowless monochrome instance whose Pixel Padding Range Limit has no
/// Pixel Padding Value, PS3.3 C.7.5.1.1.2. A limit alone cannot name a
/// range, so the padding attributes cannot be read. It stores 0 to 149
/// over 15 by 10 pixels, rescale slope 1 and intercept 0.
fn padding_limit_without_value_instance() -> Vec<u8> {
    let stored: Vec<u16> = (0_u16..150).collect();
    padding_limit_without_value_over(&stored)
}

/// The same unreadable padding shape over the caller's 150 stored values.
fn padding_limit_without_value_over(stored: &[u16]) -> Vec<u8> {
    let stored = stored.iter().copied().flat_map(u16::to_le_bytes).collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 15),
            us(0x11, 10),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            us(0x121, 149),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// A windowless monochrome instance whose padding range is in the wrong
/// order for MONOCHROME2, PS3.3 C.7.5.1.1.2: Pixel Padding Value 149 and
/// Pixel Padding Range Limit 100, so the value sits above the limit where
/// this photometric interpretation requires it at or below. It stores 0 to
/// 149 over 15 by 10 pixels, rescale slope 1 and intercept 0.
fn misordered_padding_instance() -> Vec<u8> {
    let stored = (0_u16..150).flat_map(u16::to_le_bytes).collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 15),
            us(0x11, 10),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            us(0x120, 149),
            us(0x121, 100),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// A monochrome instance declared at 32 stored bits, PS3.3 C.7.5.1.1.2
/// with the route's 24-bit exactness bound. The padding range 100 to 149
/// is readable, but the stored values 0 to 149 are u32 words, so the
/// padding comparison in f32 above 24 stored bits could be inexact and
/// the range is refused. With `with_window` the file also stores Window
/// Center 64 and Window Width 128, the stored window that must still
/// apply when the padding is refused.
fn wide_padded_instance(with_window: bool) -> Vec<u8> {
    let stored = (0_u32..150).flat_map(u32::to_le_bytes).collect();
    let mut elements = vec![
        text(8, 0x16, "UI", SOP),
        text(8, 0x18, "UI", INSTANCE),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        text(0x28, 8, "IS", "1"),
        us(0x10, 15),
        us(0x11, 10),
        us(0x100, 32),
        us(0x101, 32),
        us(0x102, 31),
        us(0x103, 0),
        us(0x120, 100),
        us(0x121, 149),
        text(0x28, 0x1052, "DS", "0"),
        text(0x28, 0x1053, "DS", "1"),
    ];
    if with_window {
        // DS Window Center and Window Width, the pair the route's window
        // slots read, PS3.3 C.11.2.1.2.
        elements.push(text(0x28, 0x1050, "DS", "64"));
        elements.push(text(0x28, 0x1051, "DS", "128"));
    }
    elements.push(el(0x7fe0, 0x10, "OW", stored));
    flat_instance(&elements.concat())
}

fn u32_at(record: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(
        record
            .get(at..at + 4)
            .and_then(|slot| slot.try_into().ok())
            .unwrap_or_else(|| unreachable!("record offset {at}")),
    )
}

fn f32_at(record: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(record, at))
}

/// AC16. The record's window is `ocelli_pixel`'s automatic window over the
/// fixture's own samples, PS3.3 C.11.2.1.3.2. The pool leaves the stored
/// zero out, so 99 values are counted. The nearest-rank ranks are
/// 99.div_ceil(100) = 1 and (99 * 99).div_ceil(100) = 99, so the percentiles
/// are 1 and 99. The 16 f32 step margin moves them one next_up or next_down
/// at a time to 1.0000019073486328 (0x3f800010) and 98.9998779296875
/// (0x42c5fff0), both exact. The first width tried is their difference,
/// which rounds onto 97.9998779296875 (0x42c3fff0), and the centre,
/// low_moved + width / 2, rounds half to even onto 49.99993896484375
/// (0x4247fff0). The four-point check passes at that first width, so the
/// search returns it. Counting the stored zero would read the percentiles
/// 0 and 98 and a different centre, so the assertion pins the counted set.
#[test]
fn a_windowless_monochrome_frame_carries_the_automatic_window() {
    use ocelli_wasm::remote::AUTO_WINDOW_INDEX;
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    // The transferred samples are all 100 stored values, 0 to 99 as f32.
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("100 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(
        f32_at(facts, 20).to_bits(),
        0x4247_FFF0,
        "window center 49.99993896484375"
    );
    assert_eq!(
        f32_at(facts, 24).to_bits(),
        0x42C3_FFF0,
        "window width 97.9998779296875"
    );
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(u32_at(facts, 32), 0, "not inverted");
    assert_eq!(u32_at(facts, 36), 1, "window_source automatic");
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
    assert_eq!(route.parse_count(), 1);
}

/// AC19. The record names SIGMOID and the pair that draws the SIGMOID
/// bytes, PS3.3 C.11.2.1.3.1. The formula at centre 40 and width 400 over
/// the output range 0 to 255 is y = 255 / (1 + exp(-4 * (x - 40) / 400)).
/// The four inputs are 18.3's, the same rows the LINEAR and LINEAR_EXACT
/// columns draw:
///
/// - x = -160: exp(2) = 7.389056, y is about 30.40, and the largest code
///   not past 30.90 is 30.
/// - x = 40: exp(0) = 1, y = 127.5 exactly, and the largest code not past
///   128.0 is 128, the tie going up.
/// - x = 240: exp(-2) = 0.135335, y is about 224.60, and the largest code
///   not past 225.10 is 225.
/// - x = -60: exp(1) = 2.718282, y is about 68.58, and the largest code
///   not past 69.08 is 69.
///
/// The quantizer is `display_index`'s largest-code-not-past-half rule, so
/// SIGMOID draws 30, 128, 225, 69 at these inputs. The scan below is that
/// rule re-derived in the test, not a call of
/// `ocelli_render::colour::display_index`: the render crate is an
/// optional dependency this build does not enable, the decode-worker
/// build keeps it out of its graph on purpose, and calling it from here
/// would add a dev-dependency edge this slice does not take. A change to
/// `display_index` therefore does not turn this fixture red on its own,
/// and the browser pixel read of the row names, the F-202 browser step
/// that is still to do, is what covers it. At the same four inputs
/// in ascending order, -160, -60, 40, 240, the LINEAR bytes are 0, 64,
/// 128, 255 and the LINEAR_EXACT bytes are 0, 64, 128, 255, both distinct
/// from the SIGMOID bytes, and the 1024-wide ramp reads neither function.
#[test]
fn a_sigmoid_window_record_names_sigmoid_and_draws_the_sigmoid_bytes() {
    use ocelli_core::Modality;
    use ocelli_pixel::{VoiFunction, VoiTransform};
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(sigmoid_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
    // The transferred samples are the four modality values, exact in f32.
    let expected = [-160.0_f32, 40.0, 240.0, -60.0];
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let value = expected
            .get(pixel)
            .unwrap_or_else(|| unreachable!("four pixels"));
        assert_eq!(slot, value.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43C8_0000, "window width 400");
    assert_eq!(u32_at(facts, 28), 2, "window_fn SIGMOID, not a ramp");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(u32_at(facts, 40), 0, "the file's first pair");
    // The record's window, applied through the one VOI implementation, draws
    // the row's bytes. `display_index` takes the largest code at or below
    // display + 0.5 in f32, so the scan below is that rule.
    let voi = VoiTransform::new(None, &[40.0], &[400.0], 0, VoiFunction::Sigmoid, 0.0, 255.0)
        .unwrap_or_else(|error| unreachable!("the sigmoid window was refused: {error:?}"));
    for (value, byte) in [(-160.0_f32, 30_u32), (40.0, 128), (240.0, 225), (-60.0, 69)] {
        let display = voi.apply(Modality(value)).0;
        let rounded = display + 0.5;
        let mut drawn = 0_u32;
        for code in 0..=255_u32 {
            let level = f32::from(u16::try_from(code).unwrap_or_else(|_| unreachable!("code")));
            if level <= rounded {
                drawn = code;
            }
        }
        assert_eq!(drawn, byte, "stored {value}");
    }
    assert_eq!(route.parse_count(), 1);
}

/// AC21. The palette decode side maps the STORED index through the palette,
/// per D-23, PS3.3 C.7.6.3.1.5's descriptor rule. The descriptors declare
/// twelve entries, first mapped input 0 and 8-bit entries, so the LUT Data
/// bytes are the entry values themselves. Stored index 2 reads entry 2,
/// red 200, green 100, blue 0, and stored index 5 reads entry 5, red 0,
/// green 50, blue 250. The rescale slope 2 decoy would send a modality
/// index to entry 4 or entry 10, which are black, and a second palette
/// application in a render session would darken them again.
#[test]
fn a_palette_colour_frame_maps_the_stored_index_through_the_palette() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(palette_fixture()));
    // Three f32 display values per pixel, two pixels.
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(24));
    // Entry 2 is (200, 100, 0) and entry 5 is (0, 50, 250), each value exact
    // in f32 and left there by the 8-bit identity scale.
    let expected: [f32; 6] = [200.0, 100.0, 0.0, 0.0, 50.0, 250.0];
    for (channel, slot) in route.samples().chunks_exact(4).enumerate() {
        let value = expected
            .get(channel)
            .unwrap_or_else(|| unreachable!("six channels"));
        assert_eq!(slot, value.to_le_bytes().as_slice(), "channel {channel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 0), 1, "kind colour");
    assert_eq!(
        f32_at(facts, 20).to_bits(),
        0,
        "colour carries no window centre"
    );
    assert_eq!(
        f32_at(facts, 24).to_bits(),
        0,
        "colour carries no window width"
    );
    assert_eq!(u32_at(facts, 36), 1, "the colour no-window form");
    assert_eq!(route.parse_count(), 1);
}

/// The padding row. The remote automatic window leaves the padding range
/// out, PS3.3 C.7.5.1.1.2, exactly as the local route leaves it out. The
/// counted set is the stored values 1 to 99: the stored zero is left out,
/// and the padding range 100 to 149 is left out, so 99 values are counted.
/// The ranks are AC16's, 99.div_ceil(100) = 1 and (99 * 99).div_ceil(100) =
/// 99, so the percentiles are 1 and 99 and the window is AC16's, centre
/// 49.99993896484375 and width 97.9998779296875. A window computed with no
/// padding would count 1 to 149, so the low rank is 149.div_ceil(100) = 2
/// and the high rank is 148, giving centre 74.9998779296875 and width
/// 145.999755859375.
#[test]
fn the_automatic_window_leaves_the_padding_range_out() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(padded_instance()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    // The padding leaves samples in the transfer and out of the window. All
    // 150 stored values are transferred, 0 to 149 as f32.
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(
        f32_at(facts, 20).to_bits(),
        0x4247_FFF0,
        "window center 49.99993896484375"
    );
    assert_eq!(
        f32_at(facts, 24).to_bits(),
        0x42C3_FFF0,
        "window width 97.9998779296875"
    );
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(u32_at(facts, 36), 1, "window_source automatic");
    assert_eq!(route.parse_count(), 1);
}

/// F-300 AC3, the range window's hand-computed record. The three padding
/// fixtures below store 0 to 149, rescale slope 1 and intercept 0, so the
/// post-modality values are 0 to 149, PS3.3 C.11.1. Their padding
/// attributes cannot be read, PS3.3 C.7.5.1.1.2, so the image's own
/// automatic window refuses and the frame falls back to the range window:
/// width = max - min = 149 - 0 = 149 and centre = min + 149 / 2 = 74.5,
/// both exact in f32. Drawn LINEAR_EXACT, PS3.3 C.11.2.1.3.2, at 0 to 255:
/// 0 <= 74.5 - 149 / 2 = 0 takes ymin, and 149 is not above
/// 74.5 + 149 / 2 = 149, so it takes the ramp,
/// ((149 - 74.5) / 149 + 0.5) times 255 = 255, the maximum exactly. So the
/// search keeps the first width.
/// The record is `window_source` 3, `window_fn` 1 (LINEAR_EXACT) and the
/// automatic index. A width of `max - min + 1`, 150, would read 0x43160000,
/// extremes taken before the rescale agree here and are pinned by AC2 of
/// `range_window.rs`, and the refusal left at code 2 reads 2 and zeroes.
fn assert_range_record(facts: &[u8]) {
    use ocelli_wasm::remote::AUTO_WINDOW_INDEX;
    assert_eq!(facts.len(), 76);
    assert_eq!(
        f32_at(facts, 20).to_bits(),
        0x4295_0000,
        "range centre 74.5"
    );
    assert_eq!(f32_at(facts, 24).to_bits(), 0x4315_0000, "range width 149");
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(u32_at(facts, 36), 3, "window_source 3, the range window");
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
}

/// The padding row's limit without a value, PS3.3 C.7.5.1.1.2, F-300 AC3.
/// This is the attribute shape `prepare_instance` refuses: a Pixel Padding
/// Range Limit (0028,0121) with no Pixel Padding Value (0028,0120) cannot
/// name a range, so the padding attributes cannot be read and the image's
/// own automatic window refuses. The frame still decodes, the samples
/// still transfer, and the record carries the range window, see
/// [`assert_range_record`].
#[test]
fn a_padding_limit_without_a_value_records_the_range_window() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(padding_limit_without_value_instance()),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    // The refusal names the window, not the frame: all 150 stored values
    // are transferred, 0 to 149 as f32.
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    assert_range_record(route.facts());
    assert_eq!(route.voi_lut_len(), 0, "no VOI LUT item, no wire");
    assert_eq!(route.parse_count(), 1);
}

/// The padding row's wrong order, PS3.3 C.7.5.1.1.2. For MONOCHROME2 the
/// padding value sits at or below the limit, so Pixel Padding Value 149
/// with Pixel Padding Range Limit 100 cannot be read as a range and the
/// image's own automatic window refuses. The samples still transfer and
/// the record carries the range window, F-300 AC3.
#[test]
fn a_padding_range_in_the_wrong_order_records_the_range_window() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(misordered_padding_instance()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    assert_range_record(route.facts());
    assert_eq!(route.parse_count(), 1);
}

/// The padding row's 24-bit bound. A range on an instance declared at 32
/// stored bits is refused, because the padding comparison in f32 above 24
/// stored bits could be inexact, so the image's own automatic window
/// refuses and the record carries the range window over all 150 values,
/// F-300 AC3. A loosened bound would compute the padding-excluded
/// automatic window over the counted values 1 to 99, centre
/// 49.99993896484375 and `window_source` 1, which is the mutation this
/// fixture kills.
#[test]
fn a_padding_range_above_the_stored_bit_bound_records_the_range_window() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(wide_padded_instance(false)));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    assert_range_record(route.facts());
    assert_eq!(route.parse_count(), 1);
}

/// F-300 AC3's constant row. The same unreadable padding shape over 150
/// stored values that are all 7, so every post-modality value is 7 and
/// `max - min` is 0. LINEAR_EXACT needs `w > 0`, PS3.3 C.11.2.1.3.2, so no
/// range window exists and the record keeps the refused automatic window,
/// `window_source` 2 with centre 0, width 0 and `window_fn` LINEAR, the
/// no-window disposition. A width-0 window passed on would read code 3.
#[test]
fn a_constant_frame_with_a_refused_automatic_window_records_no_window() {
    use ocelli_wasm::remote::{AUTO_WINDOW_INDEX, REFUSED_AUTO_WINDOW_SOURCE};
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(padding_limit_without_value_over(&[7; 150])),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0, "no window centre to apply");
    assert_eq!(f32_at(facts, 24).to_bits(), 0, "no window width to apply");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the no-window form");
    assert_eq!(u32_at(facts, 36), 2, "window_source 2, no window formed");
    assert_eq!(REFUSED_AUTO_WINDOW_SOURCE, 2);
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
}

/// The padding row's stored window, PS3.3 C.11.2.1.2. The same 32-bit
/// padded instance with Window Center 64 and Window Width 128 stored
/// decodes at that pair with `window_source` 0, because a stored window
/// never reads the padding, the local route's explicit-window path. The
/// samples still transfer, so the page draws the same bytes the local
/// route draws at the same pair.
#[test]
fn a_stored_window_still_applies_when_the_padding_is_refused() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(wide_padded_instance(true)));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4280_0000, "window center 64");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x4300_0000, "window width 128");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(u32_at(facts, 40), 0, "the file's first pair");
    assert_eq!(route.parse_count(), 1);
}

// ---------------------------------------------------------------------------
// Slice R2. The F-240 ICC subset on the decode route, PS3.3 C.7.6.3.1.6, and
// the JPEG XL JPEG Recompression refusal, PS3.5 Annex A. The applied
// profile is the committed F-240 gamma-1.0 fixture the icc.rs rows run
// against, and the refused shapes are built with the minimal-profile shape
// of crates/ocelli-pixel/tests/icc.rs:134.
// ---------------------------------------------------------------------------

/// The tier C byte rule, `docs/lld/render-graph.md`, the same rule
/// `crates/ocelli-pixel/tests/icc.rs:80` implements: a value at or below 0
/// stores 0, a value at or above 255 stores 255, and otherwise the nearest
/// code stores with a tie to the even code.
fn byte(value: f32) -> u8 {
    use ocelli_core::exact_f32_integer;
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= 255.0 {
        return 255;
    }
    let floor = value.floor();
    let Ok(exact) = exact_f32_integer(floor) else {
        return 0;
    };
    let frac = value - floor;
    let floor_is_even = exact.magnitude % 2 == 0;
    let tie = frac.to_bits() == 0.5_f32.to_bits();
    let up = frac > 0.5 || (tie && !floor_is_even);
    let code = exact.magnitude + u64::from(up);
    u8::try_from(code).unwrap_or(255)
}

/// A colour instance carrying an ICC Profile element, PS3.3 C.7.6.3.1.6's
/// `(0028,2000)`. Five 8-bit RGB pixels store the device codes 5, 64, 128,
/// 192 and 255, one code per pixel, interleaved, so the ICC rows of
/// `crates/ocelli-pixel/tests/icc.rs:322` to `:344` read directly off the
/// samples. The device code 5 row is the knee row: reading the transfer
/// function's knee as the decode threshold would answer about 64.6 there
/// instead of 38, `icc.rs:315` to `:320`. `icc` is the profile bytes, or
/// None for the twin without a profile.
fn icc_rgb_instance(icc: Option<&[u8]>) -> Vec<u8> {
    let mut pixels = Vec::new();
    for value in [5_u8, 64, 128, 192, 255] {
        pixels.extend([value, value, value]);
    }
    // PS3.5 6.2: an OB value pads to even length. The pad adds no profile
    // byte, because every ICC.1 tag is padded to four bytes.
    pixels.push(0);
    let mut dataset = [
        text(8, 0x16, "UI", SOP),
        text(8, 0x18, "UI", INSTANCE),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 3),
        us(6, 0),
        text(0x28, 4, "CS", "RGB"),
        text(0x28, 8, "IS", "1"),
        us(0x10, 5),
        us(0x11, 1),
        us(0x100, 8),
        us(0x101, 8),
        us(0x102, 7),
        us(0x103, 0),
    ]
    .concat();
    if let Some(profile) = icc {
        dataset.extend(el(0x28, 0x2000, "OB", profile.to_vec()));
    }
    dataset.extend(el(0x7fe0, 0x10, "OB", pixels));
    flat_instance(&dataset)
}

/// One tag's signature and its payload bytes, `icc.rs`'s own shape.
type IccTag = ([u8; 4], Vec<u8>);

/// Assemble a refused profile with the minimal-profile shape of
/// `crates/ocelli-pixel/tests/icc.rs:134`: the ICC.1:2022 7.2 header over
/// the 7.3 tag table, each tag padded to its four-byte boundary, and the
/// size field written last. The header carries 7.2.4's version 4.4.0.0,
/// 7.2.9's signature and 7.2.16's D50 illuminant.
fn refused_profile(class: &[u8; 4], space: &[u8; 4], pcs: &[u8; 4], tags: &[IccTag]) -> Vec<u8> {
    let mut out = vec![0_u8; 128];
    out.get_mut(8..12)
        .unwrap_or_default()
        .copy_from_slice(&[0x04, 0x40, 0x00, 0x00]);
    out.get_mut(12..16)
        .unwrap_or_default()
        .copy_from_slice(class);
    out.get_mut(16..20)
        .unwrap_or_default()
        .copy_from_slice(space);
    out.get_mut(20..24).unwrap_or_default().copy_from_slice(pcs);
    out.get_mut(36..40)
        .unwrap_or_default()
        .copy_from_slice(b"acsp");
    out.get_mut(68..80).unwrap_or_default().copy_from_slice(&[
        0x00, 0x00, 0xF6, 0xD6, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0xD3, 0x2D,
    ]);
    let mut entries = Vec::new();
    entries.extend_from_slice(&u32::try_from(tags.len()).unwrap_or(0).to_be_bytes());
    let mut offset = 128 + 4 + tags.len() * 12;
    for (signature, payload) in tags {
        entries.extend_from_slice(signature);
        entries.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_be_bytes());
        entries.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_be_bytes(),
        );
        offset += payload.len();
        offset = offset.div_ceil(4) * 4;
    }
    out.extend_from_slice(&entries);
    for (_signature, payload) in tags {
        out.extend_from_slice(payload);
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    }
    let size = u32::try_from(out.len()).unwrap_or(u32::MAX);
    out.get_mut(0..4)
        .unwrap_or_default()
        .copy_from_slice(&size.to_be_bytes());
    out
}

/// AC22. The committed F-240 gamma-1.0 sRGB matrix profile,
/// `crates/ocelli-pixel/tests/fixtures/icc/gamma1.icc`, the exact bytes the
/// fixture rows of `crates/ocelli-pixel/tests/icc.rs` run against and the
/// same published colourants its hand computation derives, ICC.1:2022
/// Table 7 and the sRGB characterisation note. Its TRC is the
/// u8Fixed8Number 1.0, so the linear value is the device code over 255 and
/// the IEC 61966-2-1 encoding gives, per channel, about 38.25, 137.2066,
/// 187.845, 224.9999 and 255, hand-computed at `icc.rs:309` to `:344`. The
/// decode route applies the profile once, at stage 4, so the transferred
/// samples carry the transform, the record marks `icc` 1, and the u8
/// replies are the hand rows 38, 137, 188, 225 and 255.
#[test]
fn an_icc_profile_in_the_f240_subset_is_applied_decode_side() {
    use ocelli_core::Stored;
    use ocelli_pixel::{
        ColorTransform, DecodedLayout, DecodedPhotometric, IccProfile, IccTransform,
        PhotometricInterpretation, PixelDataEncoding, PlanarConfiguration, Rgb, SampleLayout,
    };
    // icc.rs's one tolerance, its module comment: the s15Fixed16 colourant
    // quantisation reaches at most 0.0029 of 255 on these rows, and the
    // smallest wrong implementation moves a row by about 0.31.
    const TOLERANCE: f32 = 0.05;
    let profile: &[u8] = include_bytes!("../../ocelli-pixel/tests/fixtures/icc/gamma1.icc");
    // The independent expected route: the pixel crate's own transform over
    // the fixture samples, the route icc.rs proves by hand, built here from
    // the published constants and never from the decode route's output.
    let layout = SampleLayout::new(
        3,
        PhotometricInterpretation::Rgb,
        Some(PlanarConfiguration::Interleaved),
    )
    .unwrap_or_else(|error| unreachable!("an interleaved RGB layout: {error:?}"));
    let transform = ColorTransform::resolve(
        layout,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )
    .unwrap_or_else(|error| unreachable!("an RGB route: {error:?}"))
    .with_icc(IccTransform::from(
        IccProfile::parse(profile)
            .unwrap_or_else(|error| unreachable!("the F-240 profile parses: {error:?}")),
    ));
    let stored: Vec<Stored> = [5.0_f32, 64.0, 128.0, 192.0, 255.0]
        .into_iter()
        .flat_map(|value| [value, value, value])
        .map(Stored)
        .collect();
    let mut expected = vec![Rgb::BLACK; 5];
    transform
        .map_into(&stored, &mut expected, 5)
        .unwrap_or_else(|error| unreachable!("the expected route maps: {error:?}"));

    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(icc_rgb_instance(Some(profile))));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(60));
    let samples = route.samples();
    assert_eq!(samples.len(), 60, "five pixels, three f32 channels each");
    let mut replies = [0_u8; 5];
    for (pixel, want) in expected.iter().enumerate() {
        let at = pixel * 12;
        let channel = |start: usize| {
            f32::from_le_bytes(
                samples
                    .get(start..start + 4)
                    .and_then(|slot| slot.try_into().ok())
                    .unwrap_or_else(|| unreachable!("sample at {start}")),
            )
        };
        let (red, green, blue) = (channel(at), channel(at + 4), channel(at + 8));
        assert!(
            (red - want.r).abs() < TOLERANCE
                && (green - want.g).abs() < TOLERANCE
                && (blue - want.b).abs() < TOLERANCE,
            "pixel {pixel} was ({red}, {green}, {blue}), wanted ({}, {}, {})",
            want.r,
            want.g,
            want.b
        );
        let reply = byte(red);
        assert_eq!(byte(green), reply, "a neutral pixel stays neutral");
        assert_eq!(byte(blue), reply, "a neutral pixel stays neutral");
        *replies
            .get_mut(pixel)
            .unwrap_or_else(|| unreachable!("five rows")) = reply;
    }
    assert_eq!(
        replies,
        [38, 137, 188, 225, 255],
        "the hand rows of icc.rs:339 to :343"
    );
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 44), 1, "the profile is applied");
    assert_eq!(u32_at(facts, 48), 0, "an applied profile names no kind");
    assert_eq!(route.parse_count(), 1);
}

/// AC22's twin. The same frame without the profile draws the device codes
/// unchanged, exact in f32 through the 8-bit identity scale, so the applied
/// profile's samples differ from these by the profile's transform. A route
/// that drops the profile quietly would transfer these bytes for both
/// frames.
#[test]
fn the_same_frame_without_the_profile_keeps_the_device_codes() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(icc_rgb_instance(None)));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(60));
    // Three interleaved f32 channels per pixel, so flat channel i carries
    // device code i / 3.
    for (channel, slot) in route.samples().chunks_exact(4).enumerate() {
        let wanted = [5.0_f32, 64.0, 128.0, 192.0, 255.0]
            .get(channel / 3)
            .unwrap_or_else(|| unreachable!("fifteen channels"));
        assert_eq!(slot, wanted.to_le_bytes().as_slice(), "channel {channel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 44), 0, "no profile present");
    assert_eq!(u32_at(facts, 48), 0, "no kind");
    assert_eq!(route.parse_count(), 1);
}

/// AC23. The three refused profile kinds the record names, PS3.3
/// C.7.6.3.1.6 with D-30's named notice. Each frame still draws in device
/// RGB, the samples unchanged, and the record marks `icc` 2 with `icc_kind`
/// 1, 9 and 10, the folder viewer's `read_profile` order restated in the
/// route's `icc_kinds` table. A silent device-RGB draw with no notice would
/// carry `icc` 0, a refusal that left the frame undrawn would decode
/// nothing, and a kind list that is not the 15 of `colour.rs:89` to `:109`
/// would renumber these.
#[test]
fn refused_icc_profiles_keep_device_rgb_and_name_their_kind() {
    // Kind 1, a lookup-table profile. ICC.1:2022 8.10: one A2B0 tag asks
    // for the lookup-table answer.
    let lut = refused_profile(b"mntr", b"RGB ", b"XYZ ", &[(*b"A2B0", vec![0; 4])]);
    // Kind 9, an unsupported data colour space, ICC.1:2022 Table 19.
    let cmyk = refused_profile(b"mntr", b"CMYK", b"XYZ ", &[]);
    // Kind 10, a Lab PCS, ICC.1:2022 7.2.7.
    let lab = refused_profile(b"mntr", b"RGB ", b"Lab ", &[]);
    for (profile, kind) in [(lut, 1_u32), (cmyk, 9), (lab, 10)] {
        let mut route = StagedDecode::new();
        stage_preset_fixture(&mut route, &multipart(icc_rgb_instance(Some(&profile))));
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(60));
        // Three interleaved f32 channels per pixel, so flat channel i
        // carries device code i / 3.
        for (channel, slot) in route.samples().chunks_exact(4).enumerate() {
            let wanted = [5.0_f32, 64.0, 128.0, 192.0, 255.0]
                .get(channel / 3)
                .unwrap_or_else(|| unreachable!("fifteen channels"));
            assert_eq!(slot, wanted.to_le_bytes().as_slice(), "channel {channel}");
        }
        let facts = route.facts();
        assert_eq!(facts.len(), 76);
        assert_eq!(u32_at(facts, 44), 2, "present and not applied");
        assert_eq!(u32_at(facts, 48), kind, "the record's kind code");
        assert_eq!(route.parse_count(), 1);
    }
}

/// AC8. The parser recognizes Encapsulated Uncompressed Explicit VR Little
/// Endian, PS3.5 A.4.11. The image registry has no decoder for it. Both
/// before the first draw and after settlement a named stage refusal frees
/// its admitted storage and the same route can decode a following image.
#[test]
fn an_unimplemented_encapsulated_stage_refuses_and_the_worker_stays_usable() {
    const ENCAPSULATED_UNCOMPRESSED: &str = "1.2.840.10008.1.2.1.98";
    let instance = encapsulated_uncompressed_instance(ENCAPSULATED_UNCOMPRESSED);
    let parsed = ocelli_dicom::parse_part10(&instance)
        .unwrap_or_else(|error| unreachable!("valid encapsulated frame: {error}"));
    assert_eq!(parsed.transfer_syntax().uid(), ENCAPSULATED_UNCOMPRESSED);
    assert_eq!(
        parsed.transfer_syntax().dispatch_path(),
        ocelli_dicom::DispatchPath::Encapsulated
    );
    let registry = ocelli_codec::Registry::new();
    assert_eq!(
        registry.capability(ENCAPSULATED_UNCOMPRESSED),
        ocelli_codec::Capability::Unknown
    );
    let body = multipart(instance);
    let mut route = StagedDecode::new();
    // Before any draw: a fresh route refuses by name.
    let mut staged = stage_preset_fixture_result(&mut route, &body);
    assert_eq!(
        staged.err().as_deref(),
        Some("unsupported-syntax"),
        "the refusal is named, not a generic decode error"
    );
    // The refusal leaves a staged body or an admitted slot held, which the
    // release's 1 shows.
    assert_eq!(route.release_body(), 1);
    // A following valid instance stages and decodes. AC16's fixture is ten
    // by ten, so one hundred f32 modality values, 400 bytes.
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    assert_eq!(route.facts().len(), 76);
    // After a settled draw: the refusal again, then recovery on the same
    // route.
    assert_eq!(route.release_body(), 1);
    staged = stage_preset_fixture_result(&mut route, &body);
    assert_eq!(staged.err().as_deref(), Some("unsupported-syntax"));
    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    assert_eq!(route.facts().len(), 76);
    assert_eq!(route.parse_count(), 1);
}

/// `stage_preset_fixture`'s Result form, for a staged body that is expected
/// to refuse: the body is admitted and written exactly the same way, and
/// the stage outcome returns to the caller.
fn stage_preset_fixture_result(route: &mut StagedDecode, body: &[u8]) -> Result<String, String> {
    let len = u32::try_from(body.len()).unwrap_or_default();
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted synthetic slot"))
        .copy_from_slice(body);
    route
        .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
        .map(|frames| format!("{frames}"))
        .map_err(|error| error.code().to_owned())
}

/// PS3.5 A.4.11 stores one native-ordered frame in one fragment.
fn encapsulated_uncompressed_instance(syntax: &str) -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", syntax),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny meta"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    // PS3.5 A.4 and 7.5. Pack four 16-bit samples in one OB fragment
    // after an empty Basic Offset Table and before the sequence end.
    let mut pixel = vec![0xe0, 0x7f, 0x10, 0x00];
    pixel.extend(b"OB");
    pixel.extend([0, 0]);
    pixel.extend(0xffff_ffff_u32.to_le_bytes());
    pixel.extend(item(Vec::new()));
    pixel.extend(item(
        [100_u16, 200, 300, 400]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect(),
    ));
    pixel.extend(0xfffe_u16.to_le_bytes());
    pixel.extend(0xe0dd_u16.to_le_bytes());
    pixel.extend(0_u32.to_le_bytes());
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 2),
            us(0x11, 2),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            pixel,
        ]
        .concat(),
    );
    file
}

/// A no-window 2 by 2 16-bit MONOCHROME2 file, rescale 1 and 0, so the
/// decode takes the automatic window over this frame's own samples. The
/// frame's bytes are the four stored samples 100, 200, 300 and 400, which
/// the identity rescale leaves as they are.
fn no_window_auto_fixture() -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny fixture"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    let pixels: Vec<u8> = [100_u16, 200, 300, 400]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "CT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            us(0x10, 2),
            us(0x11, 2),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", pixels),
        ]
        .concat(),
    );
    multipart(file)
}

/// F-277 fix round 2. The no-window monochrome decode records the
/// library's automatic window, PS3.3 C.11.2.1.3.2, and the library's
/// window over these samples matches the hand derivation below.
/// The percentiles are the nearest-rank rule's, `ceil(n / 100)` and
/// `ceil(99 n / 100)` over the counted values: four counted values of
/// 100, 200, 300 and 400, none stored zero and no padding, give low 100
/// and high 400, a Percentile window. The record's centre and width are
/// the library's own window over those same four values, compared by
/// bits, and window_fn, window_source and window_index are LINEAR_EXACT,
/// 1 and the automatic index.
#[test]
fn independent_no_window_records_the_library_window_hand_checked() {
    use ocelli_pixel::{
        AutoWindowBasis, ByteOrder, ImageDimensions, ModalityTransform, PhotometricInterpretation,
        PixelRepresentation, SampleLayout, StoredBits, StoredPixelDescription, auto_window_frame,
    };

    let body = no_window_auto_fixture();
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&body);
    let staged = route
        .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
        .map_err(|error| error.code());
    assert!(
        staged.is_ok(),
        "no-window fixture staging failed: {staged:?}"
    );
    let pixels: Vec<u8> = [100_u16, 200, 300, 400]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let sample_len = route
        .decode_staged(0, STUDY, SERIES, INSTANCE)
        .map_err(|error| error.code());
    assert_eq!(sample_len, Ok(16), "four identity-rescaled f32 samples");
    // 100.0, 200.0, 300.0 and 400.0 as binary32, little endian, the
    // identity rescale's own values.
    assert_eq!(
        route.samples(),
        &[0, 0, 200, 66, 0, 0, 72, 67, 0, 0, 150, 67, 0, 0, 200, 67]
    );

    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    let read_u32 = |at: usize| {
        u32::from_le_bytes(
            facts
                .get(at..at + 4)
                .unwrap_or_else(|| unreachable!("76-byte record"))
                .try_into()
                .unwrap_or_else(|_| unreachable!("four bytes")),
        )
    };
    assert_eq!(read_u32(28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(read_u32(36), 1, "window_source, the automatic window");
    assert_eq!(read_u32(40), 0xffff_ffff, "window_index AUTO_WINDOW_INDEX");

    let dimensions = ImageDimensions::new(2, 2)
        .unwrap_or_else(|error| unreachable!("the dimensions were refused: {error:?}"));
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)
        .unwrap_or_else(|error| unreachable!("the layout was refused: {error:?}"));
    let bits = StoredBits::new(16, 16, 15, PixelRepresentation::Unsigned)
        .unwrap_or_else(|error| unreachable!("the bits were refused: {error:?}"));
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0))
        .unwrap_or_else(|error| unreachable!("the rescale was refused: {error:?}"));
    let provider = auto_window_frame(
        &pixels,
        &description,
        ByteOrder::LittleEndian,
        &modality,
        None,
    )
    .unwrap_or_else(|error| unreachable!("the described frame reads: {error:?}"));
    assert_eq!(provider.basis, AutoWindowBasis::Percentile);
    assert_eq!(provider.counted, 4);
    // The identity rescale moves nothing, so the percentiles are the stored
    // samples' own binary32 values, compared by bits.
    assert_eq!(provider.low.to_bits(), 100.0_f32.to_bits());
    assert_eq!(provider.high.to_bits(), 400.0_f32.to_bits());
    assert!(
        provider.center > 100.0 && provider.center < 400.0 && provider.width > 0.0,
        "a Percentile window spans its percentiles"
    );
    assert_eq!(
        read_u32(20),
        provider.center.to_bits(),
        "the recorded centre is the library's window for these samples"
    );
    assert_eq!(
        read_u32(24),
        provider.width.to_bits(),
        "the recorded width is the library's window for these samples"
    );
    let _released = route.release_body();
}

// ---------------------------------------------------------------------------
// F-202 slice V1. The AC1, AC2, AC17 and AC20 record rows and the D1
// refusal pins. The drawn-byte halves of AC1, AC2, AC18 and AC20 live in
// examples/folder-viewer/tests/remote_route.rs, where the render session is
// a dependency this crate's decode-only build keeps out of its graph.
// ---------------------------------------------------------------------------

/// The 4 by 1 signed monochrome body the AC1 and AC20 rows share, HLD 18.2
/// and 18.3, PS3.3 C.11.1 and C.11.2.1.2. Columns 4, Rows 1, 16-bit words,
/// Pixel Representation 1, rescale slope 1 and intercept 0, so the stored
/// values -160, -60, 40 and 240 are themselves the modality values. The
/// window is centre 40, width 400, and the VOI LUT Function element is left
/// out, so C.11.2.1.2.2's LINEAR default stands. `photometric` picks
/// MONOCHROME2 for AC1 and MONOCHROME1 for AC20.
fn windowed_monochrome_instance(photometric: &str) -> Vec<u8> {
    let stored = [-160_i16, -60, 40, 240]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", photometric),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 4),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 1),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// AC1. The decode route transfers the file window as the record, never
/// applied to the samples, PS3.3 C.11.1 and C.11.2.1.2.1 over HLD 18.3's
/// four rows. Rescale slope 1 and intercept 0 are exact in f32, so the
/// transferred samples are the stored values themselves: -160.0, -60.0,
/// 40.0 and 240.0, each exact in binary32. The LINEAR displays, hand-computed
/// through C.11.2.1.2.1 at centre 40, width 400, output 0 to 255, where
/// c - 0.5 is 39.5 and (w - 1) / 2 is 199.5:
///
/// - x = -160: the lower bound c - 0.5 - (w - 1) / 2 is -160 exactly and
///   the comparison is <=, so the display is ymin, 0.000.
/// - x = -60: ((-60 - 39.5) / 399 + 0.5) * 255 = 0.2506265... * 255 =
///   63.9098, HLD 18.3's 63.910.
/// - x = 40: ((40 - 39.5) / 399 + 0.5) * 255 = 0.5012531... * 255 =
///   127.8196, HLD 18.3's 127.819.
/// - x = 240: the upper bound c - 0.5 + (w - 1) / 2 is 239 and 240 is above
///   it, so the display is ymax, 255.000.
///
/// The session draw of these same samples reads the device bytes 0, 64,
/// 128 and 255 through the 1024-wide ramp, the drawn half pinned in
/// remote_route.rs. A decode route that also applied the file window would
/// transfer the display values instead and the sample assertion below
/// would read them red, and a JavaScript LUT beside the Rust one would
/// double-apply the window, which this sample assertion and the session's
/// single application both reject.
#[test]
fn independent_linear_record_keeps_the_modality_samples_unwindowed() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(windowed_monochrome_instance("MONOCHROME2")),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
    // The transferred samples are the four modality values, exact in f32.
    let expected = [-160.0_f32, -60.0, 40.0, 240.0];
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let value = expected
            .get(pixel)
            .unwrap_or_else(|| unreachable!("four pixels"));
        assert_eq!(slot, value.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43C8_0000, "window width 400");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the absent default");
    assert_eq!(u32_at(facts, 32), 0, "MONOCHROME2 is not inverted");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(u32_at(facts, 40), 0, "the file's first pair");
    assert_eq!(route.parse_count(), 1);
}

/// AC2. Rescale slope 2 reaches the transferred samples, PS3.3 C.11.1 and
/// C.11.2.1.2.1. A 2 by 1 unsigned instance stores 20 and 40, rescale
/// slope 2 and intercept 0, so the modality values are 2 * 20 = 40 and
/// 2 * 40 = 80, both exact in f32. The window is the same centre 40,
/// width 400 LINEAR pair. The LINEAR displays, hand-computed through
/// C.11.2.1.2.1 as in AC1:
///
/// - x = 40: ((40 - 39.5) / 399 + 0.5) * 255 = 127.819, which the 1024-wide
///   ramp draws as 128.
/// - x = 80: ((80 - 39.5) / 399 + 0.5) * 255 = 153.383, which the ramp
///   draws as 153.
///
/// The session draw of these samples reads 128 and 153, pinned in
/// remote_route.rs. Each decoy the row names is distinct at the same
/// positions and the exact sample assertion rejects all three: skipping
/// the rescale transfers 20 and 40, which draw 115 and 128, a slope of
/// 0.5 transfers 10 and 20, which draw 109 and 115, and an inverted slope
/// of -2 transfers -40 and -80, which draw 77 and 51.
#[test]
fn independent_rescale_slope_reaches_the_modality_samples() {
    let stored = [20_u16, 40]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(flat_instance(
            &[
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, 1),
                text(0x28, 4, "CS", "MONOCHROME2"),
                text(0x28, 8, "IS", "1"),
                us(0x10, 1),
                us(0x11, 2),
                us(0x100, 16),
                us(0x101, 16),
                us(0x102, 15),
                us(0x103, 0),
                text(0x28, 0x1050, "DS", "40"),
                text(0x28, 0x1051, "DS", "400"),
                text(0x28, 0x1052, "DS", "0"),
                text(0x28, 0x1053, "DS", "2"),
                el(0x7fe0, 0x10, "OW", stored),
            ]
            .concat(),
        )),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(8));
    // The transferred samples are the two modality values, exact in f32.
    let expected = [40.0_f32, 80.0];
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let value = expected
            .get(pixel)
            .unwrap_or_else(|| unreachable!("two pixels"));
        assert_eq!(slot, value.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43C8_0000, "window width 400");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the absent default");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(route.parse_count(), 1);
}

/// AC3's declared Rust half, slice V4. `stage_body`'s identity triple check
/// refuses a wrong expected instance UID before any decode, the identity
/// rules `ocelli-dicom`'s triple check cites, PS3.5 6.2 and 9.1. The body
/// is a valid bounded Part 10 RLE Lossless instance whose codestream cannot
/// decode: its one fragment is 28 bytes, shorter than the 64-byte RLE
/// header PS3.5 G.5 defines, so the header read refuses it before any
/// segment count is read, and an implementation that decoded first would
/// answer `decode`, never
/// `wrong-uid`. The positive control stages the same body under the correct
/// identity and then fails the frame decode with `decode`, which proves the
/// refusal the row names is the identity check's and not the codestream's.
/// The expected mismatch is injected in the stage arguments alone, the
/// page's `ocelli-test-wrong-uid` shape, so the body itself is never
/// touched.
#[test]
fn stage_body_refuses_a_wrong_expected_uid_before_any_decode() {
    let body = multipart(broken_rle_instance());
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny body"));
    // The positive control: the correct identity stages the body, and the
    // codestream itself is what fails the frame decode.
    {
        let mut route = StagedDecode::new();
        let address = route.alloc(len);
        assert_ne!(address, 0, "admit a small synthetic body before any write");
        let ticket = route.bulk_ticket();
        route
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("admitted slot"))
            .copy_from_slice(&body);
        assert_eq!(
            route
                .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
                .map_err(|error| error.code()),
            Ok(1),
            "the correct identity stages the RLE body whose codestream cannot decode"
        );
        assert_eq!(
            route
                .decode_staged(0, STUDY, SERIES, INSTANCE)
                .map_err(|error| error.code()),
            Err("decode"),
            "the fragment shorter than the RLE header is what refuses the frame decode"
        );
    }
    // The row: the expected instance UID in the stage arguments alone is a
    // different, well-formed UID, so the served body is never touched.
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&body);
    let wrong = "2.25.2029999";
    assert_ne!(wrong, INSTANCE, "the expected UID must actually differ");
    assert_eq!(
        route
            .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, wrong)
            .map_err(|error| error.code()),
        Err("wrong-uid"),
        "the identity triple check refuses the wrong expected UID before any decode"
    );
}

/// A 1 by 2 8-bit MONOCHROME2 Part 10 file under RLE Lossless, PS3.5 Annex
/// A's 1.2.840.10008.1.2.5, whose codestream cannot decode: the one
/// fragment is 28 bytes, shorter than PS3.5 G.5's 64-byte RLE header, so
/// the header read refuses it. The bounded parse and the stage's registry lookup both accept
/// the file, so only the frame decode reads the codestream.
fn broken_rle_instance() -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.5"),
        text(2, 0x12, "UI", "2.25.202099"),
    ]
    .concat();
    let mut file = vec![0; 128];
    file.extend(b"DICM");
    file.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny meta"))
            .to_le_bytes()
            .to_vec(),
    ));
    file.extend(meta);
    // The encapsulated Pixel Data element, PS3.5 A.4 and 7.5: OB with an
    // undefined length, an empty Basic Offset Table item, one fragment and
    // the sequence end. The fragment is 28 bytes, shorter than the 64-byte
    // RLE header, so the header read refuses it.
    let mut fragment = Vec::new();
    fragment.extend(7_u32.to_le_bytes());
    fragment.extend([0; 24]);
    let mut pixel = vec![0xe0, 0x7f, 0x10, 0x00];
    pixel.extend(b"OB");
    pixel.extend([0, 0]);
    pixel.extend(0xffff_ffff_u32.to_le_bytes());
    pixel.extend(item(Vec::new()));
    pixel.extend(item(fragment));
    pixel.extend(0xfffe_u16.to_le_bytes());
    pixel.extend(0xe0dd_u16.to_le_bytes());
    pixel.extend(0_u32.to_le_bytes());
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 2),
            us(0x100, 8),
            us(0x101, 8),
            us(0x102, 7),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "10"),
            text(0x28, 0x1051, "DS", "20"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            text(0x28, 0x1056, "CS", "LINEAR_EXACT"),
            pixel,
        ]
        .concat(),
    );
    file
}

/// AC17. The record's `window_index` names the first slot holding both a
/// centre and a width, PS3.3 C.11.2.1.2.2 and C.7.6.16.2.10. Both window
/// attributes are multi-valued, and the split is asymmetric: centres
/// [Some(10), Some(40)] and widths [None, Some(400)], so slot 0 holds a
/// centre and no width. The local route's default is the first usable
/// slot, so the record carries centre 40, width 400, the file source and
/// index 1. A rule that stopped at the first slot holding a centre would
/// pair centre 10 with width None, leave no usable pair and let the
/// record fall to the automatic window, source 1 and the automatic
/// index, and taking the first slot regardless of an empty value leaves
/// the same fall. Pairing the centres and widths by position after an
/// empty slot, rather than by slot, would pair a centre with another
/// slot's width. Every decoy reads a record distinct from this one.
#[test]
fn independent_window_index_names_the_first_slot_holding_both() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(flat_instance(
            &[
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, 1),
                text(0x28, 4, "CS", "MONOCHROME2"),
                text(0x28, 8, "IS", "1"),
                us(0x10, 1),
                us(0x11, 1),
                us(0x100, 16),
                us(0x101, 16),
                us(0x102, 15),
                us(0x103, 0),
                // DS "10\\40": two centres, and DS "\\400": one width,
                // so slot 0 holds a centre and no width.
                text(0x28, 0x1050, "DS", "10\\40"),
                text(0x28, 0x1051, "DS", "\\400"),
                text(0x28, 0x1052, "DS", "0"),
                text(0x28, 0x1053, "DS", "1"),
                el(0x7fe0, 0x10, "OW", vec![0, 0]),
            ]
            .concat(),
        )),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43C8_0000, "window width 400");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the absent default");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(u32_at(facts, 40), 1, "window_index, the second slot");
    assert_eq!(route.parse_count(), 1);
}

/// AC20. A MONOCHROME1 instance with no Presentation LUT Sequence records
/// the inversion, PS3.3 C.11.6 and C.7.6.3.1.2. The instance is AC1's with
/// the photometric interpretation changed, so the modality samples are the
/// same four values: the inversion is the presentation stage's, never a
/// decode-side manual flip, and the transferred samples here prove none
/// was applied. The record's `invert` is 1, so the page's first settle
/// batch carries KIND_SET_INVERT(true) before the first publish. The drawn
/// bytes are the inverse of AC1's LINEAR displays through
/// ymin + ymax - display, hand-computed:
///
/// - x = -160: 255 - 0.000 = 255, which the ramp draws as 255.
/// - x = -60: 255 - 63.910 = 191.090, which the ramp draws as 191.
/// - x = 40: 255 - 127.819 = 127.181, which the ramp draws as 127.
/// - x = 240: 255 - 255.000 = 0, which the ramp draws as 0.
///
/// The toggle states are pinned in remote_route.rs: toggle-off draws 0,
/// 64, 128, 255 and toggle-on draws 255, 191, 127, 0, one inverse in the
/// chain each time.
#[test]
fn independent_monochrome1_record_carries_the_inversion() {
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(windowed_monochrome_instance("MONOCHROME1")),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
    // The transferred samples are the four modality values, exact in f32.
    // A decode-side manual inversion would transfer their complements.
    let expected = [-160.0_f32, -60.0, 40.0, 240.0];
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let value = expected
            .get(pixel)
            .unwrap_or_else(|| unreachable!("four pixels"));
        assert_eq!(slot, value.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43C8_0000, "window width 400");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the absent default");
    assert_eq!(u32_at(facts, 32), 1, "MONOCHROME1 inverts");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(route.parse_count(), 1);
}

/// F-300. A 1-row monochrome instance with a Modality LUT Sequence item,
/// PS3.3 C.11.1. Unsigned 16-bit stored values, so the LUT Descriptor's
/// second value is US, PS3.3 C.11.1.1.1. Rescale Slope 2 and Rescale
/// Intercept 7 sit beside the sequence and must be ignored, HLD 18.1 "it
/// wins". No Window Center or Window Width.
fn modality_lut_instance(first_mapped: u16, data: &[u16], stored: &[u16]) -> Vec<u8> {
    let entries = u16::try_from(data.len()).unwrap_or_else(|_| unreachable!("tiny LUT"));
    let columns = u16::try_from(stored.len()).unwrap_or_else(|_| unreachable!("tiny frame"));
    let lut_item = item(
        [
            us_words(0x3002, &[entries, first_mapped, 16]),
            us_words(0x3006, data),
        ]
        .concat(),
    );
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, columns),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "7"),
            text(0x28, 0x1053, "DS", "2"),
            el(0x28, 0x3000, "SQ", lut_item),
            el(
                0x7fe0,
                0x10,
                "OW",
                stored.iter().copied().flat_map(u16::to_le_bytes).collect(),
            ),
        ]
        .concat(),
    )
}

fn sample_floats(route: &StagedDecode) -> Vec<f32> {
    route
        .samples()
        .chunks_exact(4)
        .map(|slot| {
            f32::from_le_bytes(
                slot.try_into()
                    .unwrap_or_else(|_| unreachable!("four-byte chunk")),
            )
        })
        .collect()
}

/// F-300 AC5, PS3.3 C.11.1 and C.11.1.1.1. A Modality LUT Sequence item
/// is stage 1, and the samples leave the decode module already through
/// the table. The item maps stored value `first_mapped + i` to entry `i`,
/// a stored value below the first mapped value to the first entry and one
/// above the last mapped value to the last entry.
///
/// - First mapped 0, data `[0, 100, 200, 300]`, stored `[0, 1, 2, 3, 5]`:
///   entries 0, 1, 2 and 3, then 5 is above the last mapped value 3, so
///   `[0, 100, 200, 300, 300]`.
/// - First mapped 2, data `[10, 20, 30, 40]`, stored `[0, 2, 3, 5, 7]`: 0
///   is below 2 and takes the first entry 10, 2 is entry 0 = 10, 3 is entry
///   1 = 20, 5 is entry 3 = 40, 7 is above 5 and takes the last, so
///   `[10, 10, 20, 40, 40]`.
///
/// Slope 2 and intercept 7 beside the sequence would give `2 * 0 + 7 = 7`
/// for the first sample, and the slope applied after the table would give
/// `2 * 10 + 7 = 27`. Indexing without subtracting the first mapped value,
/// `lut[e]`, gives `[10, 30, 40, 40, 40]` for the second item. Each is red.
#[test]
fn a_modality_lut_sequence_is_stage_one_on_the_decode_route() {
    for (first_mapped, data, stored, expected) in [
        (
            0_u16,
            [0_u16, 100, 200, 300],
            [0_u16, 1, 2, 3, 5],
            [0.0_f32, 100.0, 200.0, 300.0, 300.0],
        ),
        (
            2,
            [10, 20, 30, 40],
            [0, 2, 3, 5, 7],
            [10.0, 10.0, 20.0, 40.0, 40.0],
        ),
    ] {
        let mut route = StagedDecode::new();
        stage_preset_fixture(
            &mut route,
            &multipart(modality_lut_instance(first_mapped, &data, &stored)),
        );
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(20));
        assert_eq!(
            sample_floats(&route),
            expected.to_vec(),
            "first mapped {first_mapped}"
        );
        assert_eq!(route.voi_lut_len(), 0, "a Modality LUT is not a VOI LUT");
        assert_eq!(route.parse_count(), 1);
    }
}

/// F-300. A signed 1 by 6 monochrome instance, stored `[-3, -2, -1, 0, 1,
/// 2]`, rescale slope 1 and intercept 0, with Window Center 40 and Window
/// Width 400 AND a VOI LUT Sequence item: 8-bit entries, first mapped -2,
/// data `[0, 85, 170, 255]`. The descriptor's second value is SS because
/// the VOI input can be negative, PS3.3 C.11.2.1.1, so the US word 0xFFFE
/// reads -2.
fn voi_lut_instance() -> Vec<u8> {
    let lut_item = item(
        [
            us_words(0x3002, &[4, 0xfffe, 8]),
            us_words(0x3006, &[0, 85, 170, 255]),
        ]
        .concat(),
    );
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 6),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 1),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x28, 0x3010, "SQ", lut_item),
            el(
                0x7fe0,
                0x10,
                "OW",
                [-3_i16, -2, -1, 0, 1, 2]
                    .into_iter()
                    .flat_map(i16::to_le_bytes)
                    .collect(),
            ),
        ]
        .concat(),
    )
}

/// The VOI LUT wire for [`voi_lut_instance`]'s item, by hand: little-endian
/// `[u32 declared_entry_count = 4][i32 first_mapped = -2][u32 bits = 8]
/// [u32 n = 4]`, then the four entries as f32, 0 = 0x00000000, 85 =
/// 0x42aa0000, 170 = 0x432a0000 and 255 = 0x437f0000. 16 + 16 bytes.
const VOI_LUT_WIRE: [u8; 32] = [
    4, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 8, 0, 0, 0, 4, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0xaa, 0x42, 0, 0, 0x2a, 0x43, 0, 0, 0x7f, 0x43,
];

/// F-300 AC9 and the decode half of AC6. An item governs stage 2 over a
/// Window Center and Window Width pair, PS3.3 C.11.2 and C.11.2.1.2.2, the
/// rule `open_frame`'s `window_of` applies. The record names the item by
/// `window_source` 5 and carries no window, centre 0, width 0, `window_fn`
/// LINEAR and the automatic index. The samples are the modality values,
/// the table is NOT applied in the decode worker, and the item travels as
/// the wire [`VOI_LUT_WIRE`]. A first mapped value read unsigned would
/// put 65,534 in the second field, and a pair preferred over the item
/// would record `window_source` 0 with centre 40.
#[test]
fn a_voi_lut_item_wins_over_the_pair_and_travels_as_the_wire() {
    use ocelli_wasm::remote::AUTO_WINDOW_INDEX;
    let mut route = StagedDecode::new();
    stage_preset_fixture(&mut route, &multipart(voi_lut_instance()));
    assert_eq!(route.voi_lut_ptr(), 0, "reserved only at the first decode");
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(24));
    assert_eq!(
        sample_floats(&route),
        vec![-3.0_f32, -2.0, -1.0, 0.0, 1.0, 2.0],
        "stage 1 only, the LUT is applied by the render session"
    );
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32_at(facts, 20).to_bits(), 0, "no window centre");
    assert_eq!(f32_at(facts, 24).to_bits(), 0, "no window width");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the no-window form");
    assert_eq!(u32_at(facts, 36), 5, "window_source 5, the VOI LUT item");
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
    assert_eq!(route.voi_lut_len(), 32);
    assert_ne!(route.voi_lut_ptr(), 0);
    assert_eq!(route.voi_lut(), VOI_LUT_WIRE.as_slice());
    // A second decode of the same frame reuses the reserved wire.
    let address = route.voi_lut_ptr();
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(24));
    assert_eq!(route.voi_lut_ptr(), address);
    assert_eq!(route.voi_lut(), VOI_LUT_WIRE.as_slice());
    assert_eq!(route.parse_count(), 1);
}

/// F-300. The colour route keeps both refusals by name. Stage 1 and stage
/// 2 are monochrome stages on this route, and a colour frame has no
/// window, D-29, so a VOI LUT Sequence on an RGB frame cannot be applied
/// and is named rather than dropped, PS3.3 C.11.2.
#[test]
fn a_colour_frame_with_a_voi_lut_sequence_still_refuses_by_name() {
    use ocelli_wasm::remote::RemoteError;
    let lut_item = item([us_words(0x3002, &[2, 0, 8]), us_words(0x3006, &[0, 255])].concat());
    let mut route = StagedDecode::new();
    stage_preset_fixture(
        &mut route,
        &multipart(flat_instance(
            &[
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, 3),
                text(0x28, 4, "CS", "RGB"),
                us(6, 0),
                text(0x28, 8, "IS", "1"),
                us(0x10, 1),
                us(0x11, 1),
                us(0x100, 8),
                us(0x101, 8),
                us(0x102, 7),
                us(0x103, 0),
                el(0x28, 0x3010, "SQ", lut_item),
                el(0x7fe0, 0x10, "OB", vec![1, 2, 3, 0]),
            ]
            .concat(),
        )),
    );
    assert_eq!(
        route.decode_staged(0, STUDY, SERIES, INSTANCE),
        Err(RemoteError::VoiLut)
    );
    assert_eq!(RemoteError::VoiLut.code(), "voi-lut");
    assert_eq!(route.voi_lut_len(), 0);
}

/// F-300 AC4. `set_window_rules(1, ..)`, the range rule, makes a pair-less
/// monochrome frame whose automatic window is valid record the range
/// window. [`auto_window_fixture`] stores 0 to 99 at slope 1, intercept 0,
/// so the range is width 99 - 0 = 99 and centre 0 + 99 / 2 = 49.5, both
/// exact. LINEAR_EXACT, PS3.3 C.11.2.1.3.2: 0 <= 49.5 - 49.5 takes ymin and
/// ((99 - 49.5) / 99 + 0.5) * 255 = 255 for the maximum, so the first width
/// is kept. A frame with a pair still records its pair, `window_source` 0.
/// A `default_rule` of 2 answers 0, and so does a `pt_enabled` of 1 whose
/// `pt_upper` of 0 F-303's rule refuses, and neither changes anything, so
/// the next decode still ranges, and the auto rule restores
/// `window_source` 1.
#[test]
fn window_rules_select_the_range_window_and_never_override_a_pair() {
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(1, 0, 0.0, 0, 0), 1);
    assert_eq!(route.set_window_rules(1, 0, 0.0, 0, 0), 1, "idempotent");
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    let facts = route.facts();
    assert_eq!(
        f32_at(facts, 20).to_bits(),
        0x4246_0000,
        "range centre 49.5"
    );
    assert_eq!(f32_at(facts, 24).to_bits(), 0x42c6_0000, "range width 99");
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(u32_at(facts, 36), 3, "window_source 3, the range rule");

    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(
        &mut route,
        &multipart(windowed_monochrome_instance("MONOCHROME2")),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(16));
    let facts = route.facts();
    assert_eq!(u32_at(facts, 36), 0, "the file's pair wins over the rule");
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "window center 40");

    assert_eq!(route.set_window_rules(2, 0, 0.0, 0, 0), 0);
    assert_eq!(route.set_window_rules(0, 1, 0.0, 0, 0), 0);
    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    assert_eq!(
        u32_at(route.facts(), 36),
        3,
        "a refused call kept the range rule"
    );

    assert_eq!(route.set_window_rules(0, 0, 0.0, 0, 0), 1);
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(400));
    assert_eq!(u32_at(route.facts(), 36), 1, "the auto rule again");
}

/// F-300 AC13. Modality (0008,0060) as text. A CS value is padded with a
/// trailing space to an even length, PS3.5 6.2, so `PT ` is stored and
/// `PT` answers. An absent Modality answers the empty string, and nothing
/// staged refuses `not-staged`.
#[test]
fn stage_modality_answers_the_trimmed_value_or_empty() {
    use ocelli_wasm::remote::RemoteError;
    let mut route = StagedDecode::new();
    assert_eq!(route.stage_modality(), Err(RemoteError::NotStaged));
    assert_eq!(RemoteError::NotStaged.code(), "not-staged");
    stage_preset_fixture(&mut route, &preset_catalogue_fixture(Some("PT "), false));
    assert_eq!(route.stage_modality(), Ok("PT"));
    assert_eq!(route.release_body(), 1);
    assert_eq!(route.stage_modality(), Err(RemoteError::NotStaged));
    stage_preset_fixture(&mut route, &multipart(auto_window_fixture()));
    assert_eq!(route.stage_modality(), Ok(""));
}

/// D1. The resolved-kind sample buffer bound refuses `too-large`. The
/// module's own documented case: a 2560 by 3328 colour frame pre-sizes
/// 8,519,680 pixels at 12 interleaved f32 bytes each, 102,236,160 bytes,
/// above the 67,108,864-byte cap, while the same frame monochrome
/// pre-sizes 34,078,720 bytes and is admitted. Hand arithmetic: 2560 *
/// 3328 = 8,519,680, 8,519,680 * 12 = 102,236,160, 8,519,680 * 4 =
/// 34,078,720, and the cap is 64 * 1024 * 1024 = 67,108,864. The bound is
/// computed from the declared image shape before any sample is read, so
/// the pixel data value here is two bytes.
#[test]
fn a_colour_sample_buffer_past_the_cap_refuses_too_large() {
    use ocelli_wasm::remote::RemoteError;

    /// The 2560 by 3328 declared shape as a body, `photometric` picking
    /// the colour arm and the monochrome twin.
    fn declared_shape(
        samples: u16,
        photometric: &str,
        bits_allocated: u16,
        pixel: Vec<u8>,
    ) -> Vec<u8> {
        flat_instance(
            &[
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, samples),
                text(0x28, 4, "CS", photometric),
                text(0x28, 8, "IS", "1"),
                us(0x06, 0),
                us(0x10, 2560),
                us(0x11, 3328),
                us(0x100, bits_allocated),
                us(0x101, bits_allocated),
                us(0x102, bits_allocated - 1),
                us(0x103, 0),
                text(0x28, 0x1052, "DS", "0"),
                text(0x28, 0x1053, "DS", "1"),
                el(0x7fe0, 0x10, "OW", pixel),
            ]
            .concat(),
        )
    }

    // The monochrome twin of the same declared shape is admitted.
    let mono = multipart(declared_shape(1, "MONOCHROME2", 16, vec![0, 0]));
    let mut route = StagedDecode::new();
    let len = u32::try_from(mono.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let address = route.alloc(len);
    assert_ne!(address, 0);
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&mono);
    assert_eq!(
        route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(1)
    );
    assert_eq!(route.stage_kind(), Ok(0));

    let colour = multipart(declared_shape(3, "RGB", 8, vec![0, 0]));
    let mut route = StagedDecode::new();
    let len = u32::try_from(colour.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let address = route.alloc(len);
    assert_ne!(address, 0, "the encoded body itself is under the cap");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&colour);
    let refusal = route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE);
    assert_eq!(refusal, Err(RemoteError::TooLarge));
    assert_eq!(RemoteError::TooLarge.code(), "too-large");
    // Nothing was staged and the refusal is stable, not one-shot: a
    // second stage over the same slot refuses the cap again, under the
    // same name, and the slot still holds no staged instance.
    let again = route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE);
    assert_eq!(again, Err(RemoteError::TooLarge));
    assert_eq!(RemoteError::TooLarge.code(), "too-large");
    assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
}

// F-299. Part 10 by URL, the Rust half. `stage_part10` admits one WADO-URI
// Part 10 object, PS3.10 7.1, preamble and `DICM` included, with no
// multipart wrapper, and reads the identity from the file when the caller
// passes none.

/// A 4 by 3 unsigned 16-bit CT, PS3.3 C.7.6.3: Columns 4, Rows 3, stored
/// values 0 to 11, Rescale Slope 1 and Intercept -1024, both exact in f32,
/// so each transferred sample is the stored value minus 1024.
fn f299_ct_instance() -> Vec<u8> {
    let stored = (0_u16..12).flat_map(u16::to_le_bytes).collect();
    flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "CT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 3),
            us(0x11, 4),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "-1024"),
            text(0x28, 0x1053, "DS", "1"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    )
}

/// Allocate, fill and ticket one body. Answers the ticket and the length.
fn f299_fill(route: &mut StagedDecode, body: &[u8]) -> (u32, u32) {
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny body"));
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(body);
    (ticket, len)
}

/// AC4. Three empty strings take the triple from the file. The staged
/// identity is the file's, and frame 0 decodes 4 * 3 = 12 samples of four
/// bytes each, 48 bytes, equal sample for sample and fact for fact to the
/// same object staged through `stage_body` in a multipart wrapper.
#[test]
fn f299_stage_part10_reads_the_file_identity_and_decodes_as_stage_body() {
    let file = f299_ct_instance();
    let mut by_url = StagedDecode::new();
    assert_eq!(
        by_url.staged_identity().map_err(|error| error.code()).err(),
        Some("not-staged")
    );
    let (ticket, len) = f299_fill(&mut by_url, &file);
    assert_eq!(by_url.stage_part10(ticket, len, "", "", ""), Ok(1));
    let identity = by_url.staged_identity();
    assert!(identity.is_ok(), "a staged instance has an identity");
    let Ok(identity) = identity else {
        return;
    };
    assert_eq!(
        (
            identity.study_uid.as_str(),
            identity.series_uid.as_str(),
            identity.instance_uid.as_str()
        ),
        (STUDY, SERIES, INSTANCE)
    );
    assert_eq!(by_url.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(48));
    assert_eq!(by_url.parse_count(), 1);
    let expected: Vec<u8> = (0_u16..12)
        .map(|stored| f32::from(stored) - 1024.0)
        .flat_map(f32::to_le_bytes)
        .collect();
    assert_eq!(by_url.samples(), expected.as_slice());

    let mut by_multipart = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut by_multipart, &multipart(file));
    assert_eq!(
        by_multipart.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(1)
    );
    assert_eq!(
        by_multipart.decode_staged(0, STUDY, SERIES, INSTANCE),
        Ok(48)
    );
    assert_eq!(by_url.samples(), by_multipart.samples());
    assert_eq!(by_url.facts(), by_multipart.facts());
}

/// AC5. The right triple stages. One wrong, well-formed UID refuses
/// `wrong-uid` after the parse, leaves the slot ticketed and nothing
/// staged, so a retry on the same slot stages. A partial triple refuses
/// `wrong-uid` before any parse: over bytes that are not Part 10 the parse
/// would have answered `not-part10`, and over a valid file a partial triple
/// read as "take it from the file" would have staged.
#[test]
fn f299_stage_part10_proves_a_supplied_triple_and_refuses_a_partial_one() {
    let file = f299_ct_instance();

    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &file);
    assert_eq!(
        route.stage_part10(ticket, len, STUDY, SERIES, INSTANCE),
        Ok(1)
    );

    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &file);
    let wrong = "2.25.2029999";
    assert_ne!(wrong, INSTANCE, "the expected UID must actually differ");
    assert_eq!(
        route
            .stage_part10(ticket, len, STUDY, SERIES, wrong)
            .map_err(|error| error.code()),
        Err("wrong-uid")
    );
    assert_eq!(route.bulk_ticket(), ticket, "the slot stays ticketed");
    assert_eq!(
        route.stage_kind().map_err(|error| error.code()),
        Err("staged"),
        "nothing is staged"
    );
    assert_eq!(
        route.staged_identity().map_err(|error| error.code()).err(),
        Some("not-staged")
    );
    assert_eq!(route.stage_part10(ticket, len, "", "", ""), Ok(1));

    for (study, series, instance) in [
        ("", SERIES, INSTANCE),
        (STUDY, "", INSTANCE),
        (STUDY, SERIES, ""),
    ] {
        let mut route = StagedDecode::new();
        let (ticket, len) = f299_fill(&mut route, &file);
        assert_eq!(
            route
                .stage_part10(ticket, len, study, series, instance)
                .map_err(|error| error.code()),
            Err("wrong-uid"),
            "a partial triple over a valid file"
        );
        let mut route = StagedDecode::new();
        let (ticket, len) = f299_fill(&mut route, b"not a Part 10 body");
        assert_eq!(
            route
                .stage_part10(ticket, len, study, series, instance)
                .map_err(|error| error.code()),
            Err("wrong-uid"),
            "a partial triple refuses before the parse"
        );
    }
}

/// AC6. Two entry points, two contracts. A multipart body to
/// `stage_part10` and a Part 10 body to `stage_body` each refuse
/// `not-part10`, and so does a file with no 128-byte preamble and no
/// `DICM`, PS3.10 7.1.
#[test]
fn f299_each_entry_point_refuses_the_other_body_shape() {
    let file = f299_ct_instance();

    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &multipart(file.clone()));
    assert_eq!(
        route
            .stage_part10(ticket, len, "", "", "")
            .map_err(|error| error.code()),
        Err("not-part10")
    );

    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &file);
    assert_eq!(
        route
            .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE)
            .map_err(|error| error.code()),
        Err("not-part10")
    );

    let bare = file
        .get(132..)
        .unwrap_or_else(|| unreachable!("the file is longer than its prefix"));
    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, bare);
    assert_eq!(
        route
            .stage_part10(ticket, len, "", "", "")
            .map_err(|error| error.code()),
        Err("not-part10")
    );
}

/// AC7. Float Pixel Data (7FE0,0008), PS3.3 C.7.6.3.1.1 and C.7.6.24, is
/// the only pixel element: 4 by 3 OF values, 32-bit IEEE floats. This route
/// decodes (7FE0,0010) Pixel Data only, so the stage refuses `attribute`
/// and nothing is staged to draw, never a silent black frame. The control
/// carries the same image attributes with the 4 by 3 frame as 16-bit
/// (7FE0,0010) Pixel Data instead and stages, so the refusal is the pixel
/// element's and not a missing image attribute's.
#[test]
fn f299_float_pixel_data_alone_refuses_attribute() {
    fn float_instance(pixel: Vec<u8>) -> Vec<u8> {
        flat_instance(
            &[
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(8, 0x60, "CS", "CT"),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, 1),
                text(0x28, 4, "CS", "MONOCHROME2"),
                text(0x28, 8, "IS", "1"),
                us(0x10, 3),
                us(0x11, 4),
                us(0x100, 16),
                us(0x101, 16),
                us(0x102, 15),
                us(0x103, 0),
                text(0x28, 0x1052, "DS", "0"),
                text(0x28, 0x1053, "DS", "1"),
                pixel,
            ]
            .concat(),
        )
    }
    let floats: Vec<u8> = (0_u16..12)
        .map(f32::from)
        .flat_map(f32::to_le_bytes)
        .collect();
    let mut of = Vec::new();
    of.extend(0x7fe0_u16.to_le_bytes());
    of.extend(0x0008_u16.to_le_bytes());
    of.extend(b"OF");
    of.extend([0, 0]);
    of.extend(
        u32::try_from(floats.len())
            .unwrap_or_else(|_| unreachable!("tiny value"))
            .to_le_bytes(),
    );
    of.extend(floats);

    let control = float_instance(el(
        0x7fe0,
        0x10,
        "OW",
        (0_u16..12).flat_map(u16::to_le_bytes).collect(),
    ));
    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &control);
    assert_eq!(route.stage_part10(ticket, len, "", "", ""), Ok(1));

    let mut route = StagedDecode::new();
    let (ticket, len) = f299_fill(&mut route, &float_instance(of));
    assert_eq!(
        route
            .stage_part10(ticket, len, "", "", "")
            .map_err(|error| error.code()),
        Err("attribute")
    );
    assert_eq!(
        route.stage_kind().map_err(|error| error.code()),
        Err("staged")
    );
    assert!(route.samples().is_empty(), "nothing to draw");
}

/// One VOI LUT Sequence item, PS3.3 C.11.2.1.1: the descriptor `[entries,
/// first mapped, bits]`, with 65,536 entries declared as 0, and the LUT
/// Data as OW.
fn voi_item(first: u16, bits: u16, data: &[u16]) -> Vec<u8> {
    let declared = u16::try_from(data.len()).unwrap_or(0);
    item(
        [
            us_words(0x3002, &[declared, first, bits]),
            el(
                0x28,
                0x3006,
                "OW",
                data.iter().copied().flat_map(u16::to_le_bytes).collect(),
            ),
        ]
        .concat(),
    )
}

/// A one-pixel 16-bit unsigned multiframe instance, PS3.3 C.7.6.16, whose
/// frame `i` carries the per-frame group content `frames[i]`, beside the
/// top-level elements `top`. The pixel of frame `i` stores `i`.
fn lut_frames_instance(frames: &[Vec<u8>], top: &[Vec<u8>]) -> Vec<u8> {
    let per_frame: Vec<u8> = frames
        .iter()
        .flat_map(|group| item(group.clone()))
        .collect();
    let pixels: Vec<u8> = (0..frames.len())
        .flat_map(|at| u16::try_from(at).unwrap_or(0).to_le_bytes())
        .collect();
    multipart(flat_instance(
        &[
            vec![
                text(8, 0x16, "UI", SOP),
                text(8, 0x18, "UI", INSTANCE),
                text(0x20, 0x0d, "UI", STUDY),
                text(0x20, 0x0e, "UI", SERIES),
                us(2, 1),
                text(0x28, 4, "CS", "MONOCHROME2"),
                text(0x28, 8, "IS", &frames.len().to_string()),
                us(0x10, 1),
                us(0x11, 1),
                us(0x100, 16),
                us(0x101, 16),
                us(0x102, 15),
                us(0x103, 0),
            ],
            top.to_vec(),
            vec![
                el(0x5200, 0x9230, "SQ", per_frame),
                el(0x7fe0, 0x10, "OW", pixels),
            ],
        ]
        .concat()
        .concat(),
    ))
}

/// A per-frame Frame VOI LUT Sequence group holding `voi`, PS3.3 C.7.6.16.2.10.
fn frame_voi_group(voi: Vec<u8>) -> Vec<u8> {
    el(0x28, 0x9132, "SQ", item(el(0x28, 0x3010, "SQ", voi)))
}

/// The VOI LUT wire by hand: `[declared][first][bits][n]` little-endian,
/// then each entry as an `f32`.
fn wire_of(declared: u32, first: i32, bits: u32, entries: &[f32]) -> Vec<u8> {
    let mut wire = Vec::new();
    wire.extend_from_slice(&declared.to_le_bytes());
    wire.extend_from_slice(&first.to_le_bytes());
    wire.extend_from_slice(&bits.to_le_bytes());
    wire.extend_from_slice(&u32::try_from(entries.len()).unwrap_or(0).to_le_bytes());
    for entry in entries {
        wire.extend_from_slice(&entry.to_le_bytes());
    }
    wire
}

/// F-300 review pass 1, S2. Two frames whose own items have the same
/// length and different data each travel as their own wire, decoded in
/// order. A stage-time store keyed by entry count would hand frame 1
/// frame 0's table, a quietly wrong pixel.
#[test]
fn two_same_length_per_frame_voi_tables_each_travel_as_their_own() {
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(
        &mut route,
        &lut_frames_instance(
            &[
                frame_voi_group(voi_item(0, 16, &[1, 2])),
                frame_voi_group(voi_item(0, 16, &[3, 4])),
            ],
            &[],
        ),
        2,
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut(), wire_of(2, 0, 16, &[1.0, 2.0]).as_slice());
    assert_eq!(route.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut(), wire_of(2, 0, 16, &[3.0, 4.0]).as_slice());
}

/// F-300 review pass 1, S2. The wire is reserved once, at the largest item
/// the instance carries, so a longer second table decoded after a shorter
/// first one still travels whole: 16 + 4 * 8 bytes.
#[test]
fn a_longer_second_voi_table_decodes_after_a_shorter_first() {
    let long = [1_u16, 2, 3, 4, 5, 6, 7, 8];
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(
        &mut route,
        &lut_frames_instance(
            &[
                frame_voi_group(voi_item(0, 16, &[1, 2])),
                frame_voi_group(voi_item(0, 16, &long)),
            ],
            &[],
        ),
        2,
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut_len(), 24);
    assert_eq!(route.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(4));
    let entries: Vec<f32> = long.iter().copied().map(f32::from).collect();
    assert_eq!(route.voi_lut(), wire_of(8, 0, 16, &entries).as_slice());
}

/// F-300 review pass 1, S2. Kept tables cost 8 bytes per entry, an input
/// and a value `f32`, against 2 in the body. 129 distinct 65,536-entry
/// tables are 129 * 524,288 = 67,633,152 bytes, past the 64 MiB bound of
/// 67,108,864, so the stage refuses `too-large` by name. The per-frame
/// indexes and the index slots share that bound, so 128 such tables refuse
/// too.
#[test]
fn distinct_voi_tables_past_the_staged_bound_refuse_the_stage() {
    let frames: Vec<Vec<u8>> = (0..129_u16)
        .map(|at| {
            let mut data = vec![0_u16; 65_536];
            if let Some(first) = data.first_mut() {
                *first = at;
            }
            frame_voi_group(voi_item(0, 16, &data))
        })
        .collect();
    let mut route = StagedDecode::new();
    assert_eq!(
        stage_preset_fixture_result(&mut route, &lut_frames_instance(&frames, &[])),
        Err("too-large".to_owned())
    );
}

/// F-300, the stage-time dedupe before the table is read. One top-level
/// item, PS3.3 C.7.6.16, is one element for every frame, but its first
/// mapped value 0xFFFE reads US 65,534 when the VOI input is unsigned and
/// SS -2 when a negative Rescale Intercept makes it signed, PS3.3
/// C.11.2.1.1. A reuse keyed on the element alone would give frame 1 frame
/// 0's 65,534.
#[test]
fn one_shared_voi_item_reads_its_first_value_by_each_frames_signedness() {
    let rescale = |intercept: &str| {
        el(
            0x28,
            0x9145,
            "SQ",
            item(
                [
                    text(0x28, 0x1052, "DS", intercept),
                    text(0x28, 0x1053, "DS", "1"),
                ]
                .concat(),
            ),
        )
    };
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(
        &mut route,
        &lut_frames_instance(
            &[rescale("0"), rescale("-10")],
            &[el(
                0x28,
                0x3010,
                "SQ",
                voi_item(0xfffe, 8, &[0, 85, 170, 255]),
            )],
        ),
        2,
    );
    let entries = [0.0_f32, 85.0, 170.0, 255.0];
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut(), wire_of(4, 65_534, 8, &entries).as_slice());
    assert_eq!(route.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut(), wire_of(4, -2, 8, &entries).as_slice());
}

fn stage_preset_fixture_frames(route: &mut StagedDecode, body: &[u8], frames: u32) {
    assert_eq!(
        stage_preset_fixture_result(route, body),
        Ok(frames.to_string())
    );
}

/// F-300 review pass 1, S2, the Modality LUT sibling. Frame 0 stores 0
/// through its own item `[10, 20]` first mapped 0, so 10. Frame 1 stores 1
/// through its own `[30, 40]`, so 40, PS3.3 C.11.1.1.1. A store keyed by
/// entry count would map frame 1 through frame 0's table, giving 20.
#[test]
fn two_same_length_per_frame_modality_tables_each_map_their_own_frame() {
    let modality = |data: &[u16]| {
        el(
            0x28,
            0x9145,
            "SQ",
            item(el(0x28, 0x3000, "SQ", voi_item(0, 16, data))),
        )
    };
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(
        &mut route,
        &lut_frames_instance(&[modality(&[10, 20]), modality(&[30, 40])], &[]),
        2,
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(sample_floats(&route), vec![10.0_f32]);
    assert_eq!(route.decode_staged(1, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(sample_floats(&route), vec![40.0_f32]);
}

/// F-300, the stage-time dedupe by value. 129 byte-identical per-frame
/// 65,536-entry tables are one table, 524,288 bytes, well inside the 64 MiB
/// bound that 129 distinct ones cross, so the stage succeeds and every
/// frame's wire is that table.
#[test]
fn byte_identical_per_frame_voi_tables_are_kept_once() {
    let mut data = vec![0_u16; 65_536];
    if let Some(first) = data.first_mut() {
        *first = 7;
    }
    let frames: Vec<Vec<u8>> = (0..129)
        .map(|_| frame_voi_group(voi_item(0, 16, &data)))
        .collect();
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(&mut route, &lut_frames_instance(&frames, &[]), 129);
    assert_eq!(route.decode_staged(128, STUDY, SERIES, INSTANCE), Ok(4));
    assert_eq!(route.voi_lut_len(), 16 + 4 * 65_536);
    assert_eq!(
        route.voi_lut().get(16..20),
        Some(7.0_f32.to_le_bytes().as_slice())
    );
}

/// F-300 review pass 3, S1. Two distinct 65,536-entry tables alternating A
/// B A B over 129 frames are two tables, 2 * 524,288 bytes, inside the 64
/// MiB bound, so the stage succeeds. A store that compared each frame only
/// with the last table kept would keep 129 and refuse `too-large`. Frames
/// 0, 1 and 128 each travel as their own table, A, B and A.
#[test]
fn alternating_voi_tables_are_kept_once_each() {
    let table = |first: u16| {
        let mut data = vec![0_u16; 65_536];
        if let Some(slot) = data.first_mut() {
            *slot = first;
        }
        frame_voi_group(voi_item(0, 16, &data))
    };
    let frames: Vec<Vec<u8>> = (0..129_u16)
        .map(|at| table(if at % 2 == 0 { 11 } else { 22 }))
        .collect();
    let mut route = StagedDecode::new();
    stage_preset_fixture_frames(&mut route, &lut_frames_instance(&frames, &[]), 129);
    for (frame, first) in [(0_u32, 11.0_f32), (1, 22.0), (128, 11.0)] {
        assert_eq!(route.decode_staged(frame, STUDY, SERIES, INSTANCE), Ok(4));
        assert_eq!(route.voi_lut_len(), 16 + 4 * 65_536);
        assert_eq!(
            route.voi_lut().get(16..20),
            Some(first.to_le_bytes().as_slice())
        );
    }
}

// ---------------------------------------------------------------------------
// F-303. The PET percentile window on the decode route, AC10 to AC12. The
// rule is the migration target's own, `dicom-tools` `cornerstone.ts:34-55`,
// transcribed in the F-303 plan: over the frame's finite positive
// post-modality values, PS3.3 C.11.1, the value at index
// `min(n - 1, floor(n * 0.995))` of the ascending order is the width and
// half of it the centre, drawn LINEAR_EXACT, PS3.3 C.11.2.1.3.2.

/// The incumbent's parameters as `set_window_rules` takes them.
const PT_UPPER: f64 = 0.995;
const PT_TARGET: u32 = 200_000;
const PT_MIN: u32 = 10;

/// A 16 by 1 unsigned 16-bit monochrome instance storing 0 to 15 at the
/// given rescale, with an optional Modality, an optional file pair of
/// centre 40 and width 400, and an optional Pixel Padding Range Limit with
/// no Pixel Padding Value, which refuses the automatic window, PS3.3
/// C.7.5.1.1.2.
fn pt_instance(
    modality: Option<&str>,
    slope: &str,
    intercept: &str,
    pair: bool,
    unreadable_padding: bool,
) -> Vec<u8> {
    pt_instance_with_function(modality, slope, intercept, pair, unreadable_padding, None)
}

/// [`pt_instance`] with a VOI LUT Function (0028,1056) beside the pair.
fn pt_instance_with_function(
    modality: Option<&str>,
    slope: &str,
    intercept: &str,
    pair: bool,
    unreadable_padding: bool,
    function: Option<&str>,
) -> Vec<u8> {
    let stored = (0_u16..16).flat_map(u16::to_le_bytes).collect();
    let mut elements = vec![text(8, 0x16, "UI", SOP), text(8, 0x18, "UI", INSTANCE)];
    if let Some(modality) = modality {
        elements.push(text(8, 0x60, "CS", modality));
    }
    elements.extend([
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        text(0x28, 8, "IS", "1"),
        us(0x10, 1),
        us(0x11, 16),
        us(0x100, 16),
        us(0x101, 16),
        us(0x102, 15),
        us(0x103, 0),
    ]);
    if unreadable_padding {
        elements.push(us(0x121, 15));
    }
    if pair {
        elements.push(text(0x28, 0x1050, "DS", "40"));
        elements.push(text(0x28, 0x1051, "DS", "400"));
    }
    elements.push(text(0x28, 0x1052, "DS", intercept));
    elements.push(text(0x28, 0x1053, "DS", slope));
    if let Some(function) = function {
        elements.push(text(0x28, 0x1056, "CS", function));
    }
    elements.push(el(0x7fe0, 0x10, "OW", stored));
    flat_instance(&elements.concat())
}

/// A `rows` by `columns` PT monochrome instance storing `index % 1000`
/// across the frame, with slope 1 and intercept 0, so stage 1's values are
/// the stored values themselves.
fn pt_large_instance(rows: u16, columns: u16) -> Vec<u8> {
    let count = usize::from(rows) * usize::from(columns);
    let stored: Vec<u8> = (0..count)
        .flat_map(|index| u16::try_from(index % 1000).unwrap_or(0).to_le_bytes())
        .collect();
    let elements = [
        text(8, 0x16, "UI", SOP),
        text(8, 0x18, "UI", INSTANCE),
        text(8, 0x60, "CS", "PT"),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        text(0x28, 8, "IS", "1"),
        us(0x10, rows),
        us(0x11, columns),
        us(0x100, 16),
        us(0x101, 16),
        us(0x102, 15),
        us(0x103, 0),
        text(0x28, 0x1052, "DS", "0"),
        text(0x28, 0x1053, "DS", "1"),
        el(0x7fe0, 0x10, "OW", stored),
    ];
    flat_instance(&elements.concat())
}

/// AC1's frame on the route: stored 0 to 15, slope 0.5, intercept -1, with
/// the file pair 40 and 400.
fn pt_ac1_instance(modality: Option<&str>) -> Vec<u8> {
    pt_instance(modality, "0.5", "-1", true, false)
}

/// Stage `body` afresh and decode frame 0, returning the record. The
/// sixteen-sample fixtures answer with 64 sample bytes.
fn decode_record(route: &mut StagedDecode, body: &[u8]) -> Vec<u8> {
    decode_record_with_len(route, body, 64)
}

/// [`decode_record`] for a frame whose sample buffer is not 64 bytes.
fn decode_record_with_len(route: &mut StagedDecode, body: &[u8], sample_len: u32) -> Vec<u8> {
    if route.stage_modality().is_ok() {
        assert_eq!(route.release_body(), 1);
    }
    stage_preset_fixture(route, &multipart(body.to_vec()));
    assert_eq!(
        route.decode_staged(0, STUDY, SERIES, INSTANCE),
        Ok(sample_len)
    );
    route.facts().to_vec()
}

/// The record of AC1's window, hand-computed in the F-303 plan. Stage 1,
/// PS3.3 C.11.1, maps stored 0 to 15 at slope 0.5 and intercept -1 to
/// -1, -0.5, 0, 0.5, .., 6.5. The step is max(1, floor(16 / 200000)) = 1.
/// The positive values are stored 3 to 15, n = 13. The index is
/// min(12, floor(13 * 0.995)) = min(12, floor(12.935)) = 12, the value
/// 6.5. Width 6.5 is 0x40d0_0000 and centre 3.25 is 0x4050_0000, both exact
/// in binary32. `window_fn` 1 is LINEAR_EXACT and `window_source` 4 is the
/// percentile window, with the automatic index 0xffff_ffff.
fn assert_percentile_record(facts: &[u8]) {
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4050_0000, "centre 3.25");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x40d0_0000, "width 6.5");
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(
        u32_at(facts, 36),
        4,
        "window_source 4, the percentile window"
    );
    assert_eq!(u32_at(facts, 40), 0xffff_ffff, "no stored pair selected");
}

/// The record of the file's own pair, centre 40 (0x4220_0000) and width 400
/// (0x43c8_0000), PS3.3 C.11.2.1.2, `window_fn` LINEAR, the absent default,
/// and index 0.
fn assert_file_pair_record(facts: &[u8]) {
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4220_0000, "file centre 40");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x43c8_0000, "file width 400");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR, the absent default");
    assert_eq!(u32_at(facts, 36), 0, "window_source 0, the file pair");
    assert_eq!(u32_at(facts, 40), 0, "the file's first pair");
}

/// F-303 AC10. A PT frame with a file pair records the percentile window
/// over the pair with the rule on, as the incumbent's `withPetWindow`
/// replaces the default VOI, and its file pair with the rule off. The same
/// frame with Modality CT records its file pair with the rule on.
#[test]
fn f303_a_pt_frame_records_the_percentile_window_over_its_pair() {
    let mut route = StagedDecode::new();
    let off = decode_record(&mut route, &pt_ac1_instance(Some("PT")));
    assert_file_pair_record(&off);

    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    let on = decode_record(&mut route, &pt_ac1_instance(Some("PT")));
    assert_percentile_record(&on);
    // A second decode of the same staged frame reuses the reserved scratch
    // and records the same window.
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(64));
    assert_percentile_record(route.facts());

    let ct = decode_record(&mut route, &pt_ac1_instance(Some("CT")));
    assert_file_pair_record(&ct);
}

/// F-303 AC10, the order of the two calls. The rule turned on while a PT
/// instance is already staged applies to that instance's next decode, and
/// turned off again restores the file pair.
#[test]
fn f303_the_rule_set_after_staging_applies_to_the_next_decode() {
    let mut route = StagedDecode::new();
    let off = decode_record(&mut route, &pt_ac1_instance(Some("PT")));
    assert_file_pair_record(&off);
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(64));
    assert_percentile_record(route.facts());
    assert_eq!(route.set_window_rules(0, 0, 0.0, 0, 0), 1);
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(64));
    assert_file_pair_record(route.facts());
}

/// F-303 AC11. The incumbent trims and upper-cases Modality before
/// comparing it with `PT`. A CS value is trimmed of leading and trailing
/// spaces, PS3.5 6.2, and compared ASCII case-insensitively, so `PT`,
/// `pt ` and ` Pt` are PT. `PTX` and an absent Modality are not, and keep
/// their file pair. An exact-match test refuses `pt `, and a substring test
/// admits `PTX`.
#[test]
fn f303_modality_pt_is_trimmed_and_case_insensitive() {
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    for modality in ["PT", "pt ", " Pt"] {
        let facts = decode_record(&mut route, &pt_ac1_instance(Some(modality)));
        assert_eq!(u32_at(&facts, 36), 4, "{modality:?} is PT");
        assert_percentile_record(&facts);
    }
    for modality in [Some("PTX"), None] {
        let facts = decode_record(&mut route, &pt_ac1_instance(modality));
        assert_file_pair_record(&facts);
    }
}

/// F-303 AC12. A PT frame whose rule answers `TooFew` falls through to
/// F-300's order. Stored 0 to 15 at slope 1 and intercept -6 are -6 to 9,
/// PS3.3 C.11.1, so only 1 to 9 are positive: 9 kept, below the count
/// floor of 10. With the pair it records the pair, `window_source` 0.
/// Without one it records the automatic window, `window_source` 1. With the
/// automatic window refused by an unreadable padding range it records the
/// range window, `window_source` 3, over -6 to 9: width 9 - (-6) = 15 and
/// centre -6 + 7.5 = 1.5, both exact. No refusal is recorded as code 2.
#[test]
fn f303_too_few_positive_values_fall_through_to_the_f300_order() {
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    let paired = decode_record(&mut route, &pt_instance(Some("PT"), "1", "-6", true, false));
    assert_file_pair_record(&paired);

    let auto = decode_record(
        &mut route,
        &pt_instance(Some("PT"), "1", "-6", false, false),
    );
    assert_eq!(
        u32_at(&auto, 36),
        1,
        "window_source 1, the automatic window"
    );
    assert_eq!(u32_at(&auto, 28), 1, "window_fn LINEAR_EXACT");

    let ranged = decode_record(&mut route, &pt_instance(Some("PT"), "1", "-6", false, true));
    assert_eq!(u32_at(&ranged, 36), 3, "window_source 3, the range window");
    assert_eq!(
        f32_at(&ranged, 20).to_bits(),
        0x3fc0_0000,
        "range centre 1.5"
    );
    assert_eq!(f32_at(&ranged, 24).to_bits(), 0x4170_0000, "range width 15");
}

/// F-303 AC12. `set_window_rules` refuses a PT rule `PercentileRule::new`
/// refuses, an `upper` of 1.5 and a `sample_target` of 0, with 0, and keeps
/// the previous rules whole. A refused call that also names the range rule
/// does not half-apply it.
#[test]
fn f303_a_refused_pt_rule_keeps_the_previous_rules() {
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    assert_eq!(route.set_window_rules(0, 1, 1.5, 200_000, 10), 0);
    assert_eq!(route.set_window_rules(0, 1, 0.995, 0, 10), 0);
    assert_eq!(route.set_window_rules(0, 1, 0.995, 200_000, 0), 0);
    assert_eq!(route.set_window_rules(0, 1, f64::NAN, 200_000, 10), 0);
    assert_eq!(route.set_window_rules(0, 2, 0.995, 200_000, 10), 0);
    let kept = decode_record(&mut route, &pt_ac1_instance(Some("PT")));
    assert_percentile_record(&kept);

    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(1, 1, 1.5, 200_000, 10), 0);
    let off = decode_record(&mut route, &pt_ac1_instance(Some("PT")));
    assert_file_pair_record(&off);
    let auto = decode_record(
        &mut route,
        &pt_instance(Some("PT"), "1", "-6", false, false),
    );
    assert_eq!(
        u32_at(&auto, 36),
        1,
        "the auto rule was kept, not the range rule"
    );
}

/// F-303. The route's fused reader sees exactly the first four bytes per
/// stored sample. An 800 by 500 PT frame stores 400,000 samples, so the
/// incumbent rule's stride is 400,000 / 200,000 = 2, above one, and one fewer
/// sample would step one. The window the route records is the unchanged
/// reference function's window over the same stored values, not one derived
/// from a longer buffer with an extra untouched slot.
#[test]
fn f303_a_large_pt_frame_matches_the_reference_window_at_a_stride_above_one() {
    use ocelli_core::Stored;
    use ocelli_pixel::{
        ModalityTransform, PercentileRule, percentile_scratch_len, positive_percentile_window,
    };

    const ROWS: u16 = 500;
    const COLUMNS: u16 = 800;
    let stored: Vec<Stored> = (0..usize::from(ROWS) * usize::from(COLUMNS))
        .map(|index| Stored(f32::from(u16::try_from(index % 1000).unwrap_or(0))))
        .collect();
    assert_eq!(stored.len() / 200_000, 2, "stride two at the trial cap");
    let transform = ModalityTransform::new(None, Some(1.0), Some(0.0))
        .unwrap_or_else(|_| unreachable!("slope one and intercept zero"));
    let rule = PercentileRule::new(PT_UPPER, PT_TARGET, PT_MIN)
        .unwrap_or_else(|_| unreachable!("the trial rule"));
    let mut scratch: Vec<f32> = Vec::with_capacity(percentile_scratch_len(stored.len(), &rule));
    let expected = positive_percentile_window(&stored, &transform, &rule, &mut scratch)
        .unwrap_or_else(|error| unreachable!("the reference window: {error:?}"));

    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(1, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    let sample_len = u32::try_from(stored.len() * 4).unwrap_or(0);
    let facts = decode_record_with_len(&mut route, &pt_large_instance(ROWS, COLUMNS), sample_len);
    assert_eq!(
        u32_at(&facts, 36),
        4,
        "window_source 4, the percentile window"
    );
    assert_eq!(u32_at(&facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(
        f32_at(&facts, 24).to_bits(),
        expected.width.to_bits(),
        "width equals the reference function's"
    );
    assert_eq!(
        f32_at(&facts, 20).to_bits(),
        expected.center.to_bits(),
        "centre equals the reference function's"
    );
}

/// F-303. A PT frame whose VOI LUT Sequence item governs stage 2, PS3.3
/// C.11.2, keeps the item with the rule on: the record is `window_source`
/// 5 with no window, as F-300 records it, and the item travels as the
/// wire. The incumbent replaces the viewport's window and keeps its VOI
/// LUT, and cornerstone-core 2.6.1's LUT generator draws a VOI LUT over
/// any window. AC1's samples and rescale are reused, so a percentile
/// window would read width 6.5 and source 4.
#[test]
fn f303_a_voi_lut_item_still_governs_a_pt_frame() {
    let lut_item = item(
        [
            us_words(0x3002, &[4, 0, 8]),
            us_words(0x3006, &[0, 85, 170, 255]),
        ]
        .concat(),
    );
    let body = flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "PT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 16),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1052, "DS", "-1"),
            text(0x28, 0x1053, "DS", "0.5"),
            el(0x28, 0x3010, "SQ", lut_item),
            el(
                0x7fe0,
                0x10,
                "OW",
                (0_u16..16).flat_map(u16::to_le_bytes).collect(),
            ),
        ]
        .concat(),
    );
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    let facts = decode_record(&mut route, &body);
    assert_eq!(u32_at(&facts, 36), 5, "window_source 5, the VOI LUT item");
    assert_eq!(f32_at(&facts, 20).to_bits(), 0, "no centre");
    assert_eq!(f32_at(&facts, 24).to_bits(), 0, "no width");
    assert_ne!(route.voi_lut_len(), 0, "the item travels as the wire");
}

/// F-303 review pass 4, S1. A pair whose VOI LUT Function is not one of
/// LINEAR, LINEAR_EXACT and SIGMOID, PS3.3 C.11.2.1.3, is refused
/// `attribute` with the PET rule on, whatever the pixels hold. Stage 1,
/// PS3.3 C.11.1, maps stored 0 to 15 at slope 0.5 to 0.5 x stored plus the
/// intercept. At intercept -1 the positive values are stored 3 to 15, 13
/// of them, and the percentile would answer. At intercept -6 they are
/// stored 13 to 15, 3 of them, below the count floor of 10, and it would
/// refuse `TooFew`. Both decodes are refused, as
/// they are with the rule off, so a malformed attribute is never bypassed
/// by the computed window.
#[test]
fn f303_an_unrecognised_voi_lut_function_is_refused_with_the_rule_on() {
    use ocelli_wasm::remote::RemoteError;
    for rule_on in [false, true] {
        for intercept in ["-1", "-6"] {
            let mut route = StagedDecode::new();
            let pt_enabled = u32::from(rule_on);
            assert_eq!(
                route.set_window_rules(0, pt_enabled, PT_UPPER, PT_TARGET, PT_MIN),
                1
            );
            let body =
                pt_instance_with_function(Some("PT"), "0.5", intercept, true, false, Some("BOGUS"));
            stage_preset_fixture(&mut route, &multipart(body));
            assert_eq!(
                route.decode_staged(0, STUDY, SERIES, INSTANCE),
                Err(RemoteError::Attribute),
                "rule on {rule_on}, intercept {intercept}"
            );
        }
    }
}

/// F-303 review pass 5, N1. A PT frame whose pair names VOI LUT Function
/// "BOGUS" beside a VOI LUT Sequence item still decodes with the rule on:
/// the item governs stage 2, PS3.3 C.11.2, so the pair is not read and its
/// function is not resolved, as F-300 records such a frame. The record is
/// `window_source` 5 with no window. Checking the unread pair's function
/// would refuse this frame `attribute`.
#[test]
fn f303_a_malformed_pair_beside_a_voi_lut_item_is_not_read() {
    let lut_item = item(
        [
            us_words(0x3002, &[4, 0, 8]),
            us_words(0x3006, &[0, 85, 170, 255]),
        ]
        .concat(),
    );
    let body = flat_instance(
        &[
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(8, 0x60, "CS", "PT"),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 1),
            us(0x11, 16),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "-1"),
            text(0x28, 0x1053, "DS", "0.5"),
            text(0x28, 0x1056, "CS", "BOGUS"),
            el(0x28, 0x3010, "SQ", lut_item),
            el(
                0x7fe0,
                0x10,
                "OW",
                (0_u16..16).flat_map(u16::to_le_bytes).collect(),
            ),
        ]
        .concat(),
    );
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, PT_UPPER, PT_TARGET, PT_MIN), 1);
    let facts = decode_record(&mut route, &body);
    assert_eq!(u32_at(&facts, 36), 5, "window_source 5, the VOI LUT item");
    assert_eq!(f32_at(&facts, 24).to_bits(), 0, "no width");
}

/// F-314. A 1 by 5 monochrome instance of `class` with Pixel Intensity
/// Relationship LOG and the Modality LUT Sequence of
/// [`modality_lut_instance`]'s second case, first mapped 2, data `[10, 20,
/// 30, 40]`, stored `[0, 2, 3, 5, 7]`, no rescale. `pair` adds Window
/// Center 4 and Window Width 8, LINEAR.
fn xa_instance(class: &str, pair: bool) -> Vec<u8> {
    let lut_item = item(
        [
            us_words(0x3002, &[4, 2, 16]),
            us_words(0x3006, &[10, 20, 30, 40]),
        ]
        .concat(),
    );
    let mut dataset = vec![
        text(8, 0x16, "UI", class),
        text(8, 0x18, "UI", INSTANCE),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        text(0x28, 8, "IS", "1"),
        us(0x10, 1),
        us(0x11, 5),
        us(0x100, 16),
        us(0x101, 16),
        us(0x102, 15),
        us(0x103, 0),
        text(0x28, 0x1040, "CS", "LOG"),
    ];
    if pair {
        dataset.push(text(0x28, 0x1050, "DS", "4"));
        dataset.push(text(0x28, 0x1051, "DS", "8"));
    }
    dataset.push(el(0x28, 0x3000, "SQ", lut_item));
    dataset.push(el(
        0x7fe0,
        0x10,
        "OW",
        [0_u16, 2, 3, 5, 7]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect(),
    ));
    flat_instance(&dataset.concat())
}

/// F-314 AC9 and AC10, deviation D-39. PS3.3 A.14.3 Table A.14-1 makes the
/// XA Modality LUT module required for Pixel Intensity Relationship LOG,
/// and PS3.3 C.8.7.1.1.2 says it scales the stored values back to values
/// proportional to beam intensity, so the stored values are the display
/// ones. For XA, XRF, Enhanced XA and Enhanced XRF the decode route skips
/// the sequence and, with no rescale, stage 1 is the identity, PS3.3
/// C.11.1: `[0, 2, 3, 5, 7]`. The CT control applies it, PS3.3 C.11.1.1.1:
/// 0 is below the first mapped 2 and takes 10, 2 is entry 0 = 10, 3 is
/// entry 1 = 20, 5 is entry 3 = 40, 7 is above 5 and takes 40.
#[test]
fn xa_and_xrf_skip_the_modality_lut_on_the_decode_route() {
    for (class, expected) in [
        (
            "1.2.840.10008.5.1.4.1.1.12.1",
            [0.0_f32, 2.0, 3.0, 5.0, 7.0],
        ),
        ("1.2.840.10008.5.1.4.1.1.12.2", [0.0, 2.0, 3.0, 5.0, 7.0]),
        ("1.2.840.10008.5.1.4.1.1.12.1.1", [0.0, 2.0, 3.0, 5.0, 7.0]),
        ("1.2.840.10008.5.1.4.1.1.12.2.1", [0.0, 2.0, 3.0, 5.0, 7.0]),
        ("1.2.840.10008.5.1.4.1.1.2", [10.0, 10.0, 20.0, 40.0, 40.0]),
    ] {
        let mut route = StagedDecode::new();
        stage_preset_fixture(&mut route, &multipart(xa_instance(class, false)));
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(20));
        assert_eq!(sample_floats(&route), expected.to_vec(), "{class}");
    }
}

/// F-314 AC11. The facts record's window source over the skipped sequence.
/// Under the range rule a pair-less XA frame records `window_source` 3 over
/// the identity values 0 to 7, PS3.3 C.11.2.1.3.2: centre `0 + 7 / 2 = 3.5`
/// (0x4060_0000) and width 7 (0x40e0_0000). LINEAR_EXACT draws 0 at
/// `0 <= 3.5 - 3.5` and 7 at `((7 - 3.5) / 7 + 0.5) * 255 = 255`, so the
/// first width is kept. A range over the table's output would read centre
/// 25 and width 30. With a file pair the record carries the pair,
/// `window_source` 0, centre 4 and width 8.
#[test]
fn xa_window_source_reads_the_identity_values() {
    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(1, 0, 0.0, 0, 0), 1);
    stage_preset_fixture(
        &mut route,
        &multipart(xa_instance("1.2.840.10008.5.1.4.1.1.12.1", false)),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(20));
    let facts = route.facts();
    assert_eq!(u32_at(facts, 36), 3, "window_source 3, the range rule");
    assert_eq!(f32_at(facts, 20).to_bits(), 0x4060_0000, "centre 3.5");
    assert_eq!(f32_at(facts, 24).to_bits(), 0x40e0_0000, "width 7");
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");

    assert_eq!(route.release_body(), 1);
    stage_preset_fixture(
        &mut route,
        &multipart(xa_instance("1.2.840.10008.5.1.4.1.1.12.1", true)),
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(20));
    let facts = route.facts();
    assert_eq!(u32_at(facts, 36), 0, "window_source 0, the file pair");
    assert_eq!(f32_at(facts, 20).to_bits(), 4.0_f32.to_bits(), "centre 4");
    assert_eq!(f32_at(facts, 24).to_bits(), 8.0_f32.to_bits(), "width 8");
    assert_eq!(
        sample_floats(&route),
        vec![0.0, 2.0, 3.0, 5.0, 7.0],
        "identity samples"
    );
}
