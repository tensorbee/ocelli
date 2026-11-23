//! Synthetic transfer/reader fixtures, not full clinical IOD validation.
//! Calibration literals: C.10.9.1.4.2, stored1000/-500 * .001 *2 -1.5
//! gives.5/-2.5mV; raw7/-9 remains raw. Channel-fastest C.10.9.1.7.
#![cfg(feature = "decode-worker")]
use ocelli_wasm::remote::{FACTS_BYTES, RemoteError, StagedDecode};

const STUDY: &str = "2.25.265901";
const SERIES: &str = "2.25.265902";
const INSTANCE: &str = "2.25.265903";
const BOUNDARY: &str = "synthetic-f265-waveform";
const ECG: &str = "1.2.840.10008.5.1.4.1.1.9.1.2";

fn require<T: std::fmt::Debug>(value: Result<T, impl std::fmt::Debug>) -> T {
    assert!(value.is_ok(), "synthetic control failed: {value:?}");
    let Ok(value) = value else {
        unreachable!("asserted above")
    };
    value
}
fn el(g: u16, e: u16, vr: &str, bytes: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(g.to_le_bytes());
    out.extend(e.to_le_bytes());
    out.extend(vr.as_bytes());
    if ["OB", "OW", "SQ"].contains(&vr) {
        out.extend([0, 0]);
        out.extend(
            u32::try_from(bytes.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        );
    } else {
        out.extend(
            u16::try_from(bytes.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        );
    }
    out.extend(bytes);
    out
}
fn text(g: u16, e: u16, vr: &str, value: &str) -> Vec<u8> {
    let mut bytes = value.as_bytes().to_vec();
    if !bytes.len().is_multiple_of(2) {
        bytes.push(if vr == "UI" { 0 } else { b' ' });
    }
    el(g, e, vr, bytes)
}
fn us(g: u16, e: u16, value: u16) -> Vec<u8> {
    el(g, e, "US", value.to_le_bytes().to_vec())
}
fn sq(g: u16, e: u16, items: Vec<Vec<u8>>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for item in items {
        bytes.extend(0xfffe_u16.to_le_bytes());
        bytes.extend(0xe000_u16.to_le_bytes());
        bytes.extend(
            u32::try_from(item.len())
                .unwrap_or_else(|_| unreachable!("tiny item"))
                .to_le_bytes(),
        );
        bytes.extend(item);
    }
    el(g, e, "SQ", bytes)
}
fn part10(sop: &str, fields: Vec<u8>) -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", sop),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.265999"),
    ]
    .concat();
    let mut bytes = vec![0; 128];
    bytes.extend(b"DICM");
    bytes.extend(el(
        2,
        0,
        "UL",
        u32::try_from(meta.len())
            .unwrap_or_else(|_| unreachable!("tiny meta"))
            .to_le_bytes()
            .to_vec(),
    ));
    bytes.extend(meta);
    bytes.extend(
        [
            text(8, 0x16, "UI", sop),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0xd, "UI", STUDY),
            text(0x20, 0xe, "UI", SERIES),
            fields,
        ]
        .concat(),
    );
    let mut body = format!("--{BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: https://synthetic.invalid/instances/{INSTANCE}\r\nContent-Length: {}\r\n\r\n", bytes.len()).into_bytes();
    body.extend(bytes);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}
fn waveform(frequency: &str, sop: &str) -> Vec<u8> {
    let calibrated = [
        text(0x3a, 0x203, "SH", "II"),
        us(0x3a, 0x21a, 16),
        text(0x3a, 0x210, "DS", "0.001"),
        text(0x3a, 0x212, "DS", "2"),
        text(0x3a, 0x213, "DS", "-1.5"),
        sq(0x3a, 0x211, vec![text(8, 0x100, "SH", "mV")]),
    ]
    .concat();
    let raw = [
        text(0x3a, 0x203, "SH", "raw"),
        us(0x3a, 0x21a, 16),
        text(0x3a, 0x205, "CS", "UNCALIBRATED"),
    ]
    .concat();
    let group = [
        us(0x3a, 5, 2),
        el(0x3a, 0x10, "UL", 2_u32.to_le_bytes().to_vec()),
        text(0x3a, 0x1a, "DS", frequency),
        text(0x3a, 0x20, "SH", "synthetic"),
        sq(0x3a, 0x200, vec![calibrated, raw]),
        us(0x5400, 0x1004, 16),
        text(0x5400, 0x1006, "CS", "SS"),
        el(
            0x5400,
            0x1010,
            "OW",
            [1000_u16, 7, 0xfe0c, 0xfff7]
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect(),
        ),
    ]
    .concat();
    // Deliberately NO image rows, columns, PixelData or pixel description.
    part10(
        sop,
        [text(8, 0x60, "CS", "ECG"), sq(0x5400, 0x100, vec![group])].concat(),
    )
}
fn image() -> Vec<u8> {
    part10(
        "1.2.840.10008.5.1.4.1.1.2",
        [
            text(8, 0x60, "CS", "CT"),
            us(0x28, 2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            us(0x28, 0x10, 1),
            us(0x28, 0x11, 1),
            us(0x28, 0x100, 16),
            us(0x28, 0x101, 16),
            us(0x28, 0x102, 15),
            us(0x28, 0x103, 0),
            text(0x28, 0x1050, "DS", "127.5"),
            text(0x28, 0x1051, "DS", "255"),
            text(0x28, 0x1056, "CS", "LINEAR_EXACT"),
            el(0x7fe0, 0x10, "OW", 128_u16.to_le_bytes().to_vec()),
        ]
        .concat(),
    )
}
fn load(route: &mut StagedDecode, body: &[u8]) -> Result<u32, RemoteError> {
    let length = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny body"));
    let address = route.alloc(length);
    assert_ne!(address, 0);
    let Some(slot) = route.bulk_mut(address) else {
        unreachable!("owned slot")
    };
    slot.copy_from_slice(body);
    route.stage_body(
        route.bulk_ticket(),
        length,
        BOUNDARY,
        STUDY,
        SERIES,
        INSTANCE,
    )
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(require(
        bytes
            .get(offset..offset + 4)
            .unwrap_or_else(|| unreachable!("checked wire word"))
            .try_into(),
    ))
}

#[test]
fn waveform_without_image_attributes_keeps_only_a_single_literal_wfm1_wire() {
    let mut route = StagedDecode::new();
    assert_eq!(load(&mut route, &waveform("500", ECG)), Ok(1));
    assert_eq!(route.stage_kind(), Ok(1));
    assert_eq!(route.parse_count(), 1);
    assert_eq!(route.bulk_ticket(), 0);
    assert_eq!(route.alloc(8), 0);
    assert_eq!(route.sample_ptr(), 0);
    assert_eq!(route.facts_ptr(), 0);
    assert!(route.samples().is_empty());
    assert!(route.facts().is_empty());
    assert_eq!(route.stage_presets_json(), Ok("[]".into()));
    let bytes = route.waveform_record();
    assert_eq!(
        bytes
            .get(..4)
            .unwrap_or_else(|| unreachable!("WFM1 prefix")),
        b"WFM1"
    );
    let header_length =
        usize::try_from(word(bytes, 4)).unwrap_or_else(|_| unreachable!("bounded header"));
    assert_eq!(header_length % 4, 0);
    let header = require(std::str::from_utf8(
        bytes
            .get(8..8 + header_length)
            .unwrap_or_else(|| unreachable!("bounded WFM1 header")),
    ));
    assert!(header.contains("\"parseCount\":1"));
    assert!(header.contains("\"samplingFrequency\":500.0"));
    assert!(header.contains("\"unit\":\"mV\""));
    assert!(header.contains("\"unit\":\"\""));
    let payload = bytes
        .get(8 + header_length..)
        .unwrap_or_else(|| unreachable!("bounded WFM1 payload"));
    assert_eq!(
        payload,
        [0x3f00_0000_u32, 0xc020_0000, 0x40e0_0000, 0xc110_0000]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>()
    );
    assert_ne!(route.waveform_ptr(), 0);
}

#[test]
fn repeated_identity_getter_and_duplicate_stage_keep_the_same_record_without_a_parse() {
    let mut route = StagedDecode::new();
    let body = waveform("500", ECG);
    require(load(&mut route, &body));
    let pointer = route.waveform_ptr();
    let owner = route.waveform_record().as_ptr();
    let length = route.waveform_record().len();
    for _ in 0..3 {
        assert_eq!(
            route.waveform_staged(STUDY, SERIES, INSTANCE),
            Ok(u32::try_from(length).unwrap_or(0))
        );
        assert_eq!(route.waveform_record().as_ptr(), owner);
        assert_eq!(route.waveform_ptr(), pointer);
        assert_eq!(route.parse_count(), 1);
    }
    assert_eq!(
        route.stage_body(99, 1, "foreign-boundary", STUDY, SERIES, INSTANCE),
        Err(RemoteError::Staged)
    );
    assert_eq!(route.waveform_record().as_ptr(), owner);
    assert_eq!(route.parse_count(), 1);
    assert!(!route.release_bulk(99));
    assert_eq!(route.alloc(4), 0);
}

#[test]
fn wrong_expected_uid_retains_the_valid_waveform_until_explicit_release() {
    let mut route = StagedDecode::new();
    require(load(&mut route, &waveform("500", ECG)));
    let owner = route.waveform_record().as_ptr();
    assert_eq!(
        route.waveform_staged(STUDY, SERIES, "2.25.999"),
        Err(RemoteError::WrongUid)
    );
    assert_eq!(route.waveform_record().as_ptr(), owner);
    assert_eq!(route.parse_count(), 1);
    assert!(route.waveform_staged(STUDY, SERIES, INSTANCE).is_ok());
    assert_eq!(route.release_body(), 1);
    assert_eq!(route.release_body(), 0);
    assert_eq!(route.waveform_ptr(), 0);
    assert!(route.waveform_record().is_empty());
    assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
    assert_eq!(
        route
            .waveform_staged(STUDY, SERIES, INSTANCE)
            .map_err(RemoteError::code),
        Err("waveform-none")
    );
    assert_ne!(route.alloc(4), 0);
}

#[test]
fn waveform_reader_refusal_drops_body_and_allows_valid_waveform_or_image_retry() {
    for next_image in [false, true] {
        let mut route = StagedDecode::new();
        assert_eq!(
            load(&mut route, &waveform("0", ECG)).map_err(RemoteError::code),
            Err("waveform-frequency")
        );
        assert_eq!(route.bulk_ticket(), 0);
        assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
        assert_eq!(route.waveform_ptr(), 0);
        assert_eq!(route.parse_count(), 0);
        let next = if next_image {
            image()
        } else {
            waveform("500", ECG)
        };
        require(load(&mut route, &next));
        assert_eq!(route.stage_kind(), Ok(u32::from(!next_image)));
    }
}

#[test]
fn image_and_waveform_replacements_keep_image_facts_presets_and_aspect_independent() {
    let mut route = StagedDecode::new();
    for _ in 0..2 {
        assert_eq!(load(&mut route, &image()), Ok(1));
        assert_eq!(route.stage_kind(), Ok(0));
        assert_eq!(
            route.waveform_staged(STUDY, SERIES, INSTANCE),
            Err(RemoteError::WaveformNone)
        );
        assert_eq!(route.waveform_ptr(), 0);
        assert!(require(route.stage_presets_json()).contains("\"id\":\"lung\""));
        assert!(route.frame_display_aspect(0).is_ok());
        assert_eq!(route.display_aspect_staged(0), Ok(32));
        assert_ne!(route.display_aspect_ptr(), 0);
        assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(4));
        assert_eq!(route.samples(), 128_f32.to_le_bytes());
        assert_eq!(route.facts().len(), FACTS_BYTES);
        assert_eq!(word(route.facts(), 12), 1);
        assert_eq!(word(route.facts(), 68), 1);
        assert_eq!(route.release_body(), 1);
        require(load(&mut route, &waveform("500", ECG)));
        assert_eq!(route.stage_kind(), Ok(1));
        assert_eq!(route.display_aspect_ptr(), 0);
        assert_eq!(route.display_aspect_staged(0), Err(RemoteError::Staged));
        assert_eq!(route.release_body(), 1);
    }
}

#[test]
fn absent_and_foreign_ticket_getters_never_adopt_a_source() {
    let mut route = StagedDecode::new();
    assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
    assert_eq!(
        route.waveform_staged(STUDY, SERIES, INSTANCE),
        Err(RemoteError::WaveformNone)
    );
    let body = waveform("500", ECG);
    let length = u32::try_from(body.len()).unwrap_or(0);
    let address = route.alloc(length);
    let Some(slot) = route.bulk_mut(address) else {
        unreachable!("owned slot")
    };
    slot.copy_from_slice(&body);
    assert_eq!(
        route.stage_body(
            route.bulk_ticket() + 1,
            length,
            BOUNDARY,
            STUDY,
            SERIES,
            INSTANCE
        ),
        Err(RemoteError::Staged)
    );
    assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
    assert_ne!(route.bulk_ticket(), 0);
    assert_eq!(
        route.stage_body(
            route.bulk_ticket(),
            length,
            BOUNDARY,
            STUDY,
            SERIES,
            INSTANCE
        ),
        Ok(1)
    );
}

#[test]
fn reviewed_but_unadmitted_waveform_class_refuses_without_retaining_body() {
    let mut route = StagedDecode::new();
    assert_eq!(
        load(
            &mut route,
            &waveform("500", "1.2.840.10008.5.1.4.1.1.9.1.4")
        )
        .map_err(RemoteError::code),
        Err("waveform-class")
    );
    assert_eq!(route.bulk_ticket(), 0);
    assert_eq!(route.stage_kind(), Err(RemoteError::Staged));
    assert_ne!(route.alloc(4), 0);
}

/// F-249, the lead amendment after the remote wasm slice. A staged waveform
/// keeps no parsed object, so a Headers request over it is refused
/// `not-image`, a different name from the `not-staged` of an empty route,
/// before any walk, and no row buffer is held. The waveform stays staged.
#[test]
fn metadata_over_a_staged_waveform_is_refused_not_image_without_a_buffer() {
    let mut route = StagedDecode::new();
    assert_eq!(
        route.metadata(STUDY, SERIES, INSTANCE),
        Err(RemoteError::NotStaged)
    );
    assert_eq!(load(&mut route, &waveform("500", ECG)), Ok(1));
    assert_eq!(
        route.metadata(STUDY, SERIES, INSTANCE),
        Err(RemoteError::NotImage)
    );
    assert_eq!(RemoteError::NotImage.code(), "not-image");
    assert_eq!(route.metadata_ptr(), 0);
    assert_eq!(route.metadata_rows(), "");
    assert_eq!(route.release_metadata(), 0);
    assert_eq!(route.stage_kind(), Ok(1));
    assert_eq!(route.parse_count(), 1);
}
