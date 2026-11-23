//! Synthetic WFM1 wire fixtures, F-265 Scope2. Calibration literals derive
//! independently from PS3.3 C.10.9.1.4.2 and channel-fastest words from
//! C.10.9.1.7. Wire float words are literal IEEE754, not writer output golds.
use std::num::NonZeroU32;

use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_dicom::{Waveform, WaveformError, read_waveform, write_waveform_record};
use serde_json::{Value, json};

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    assert!(result.is_ok(), "synthetic fixture failed: {result:?}");
    let Ok(value) = result else {
        unreachable!("asserted immediately above")
    };
    value
}
fn text(object: &mut InMemDicomObject, tag: Tag, vr: VR, value: &str) {
    object.put(DataElement::new(tag, vr, PrimitiveValue::from(value)));
}
fn sequence(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
    object.put(DataElement::new(
        tag,
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

/// The first channel calibrates 1000/-500 to .5/-2.5 mV. The second stays
/// raw 7/-9 even with calibration present, because status is UNCALIBRATED.
fn fixture(label: &str, padding: bool, display_scale: bool) -> Waveform {
    let mut calibrated = InMemDicomObject::new_empty();
    text(&mut calibrated, Tag(0x003a, 0x0203), VR::SH, label);
    calibrated.put(DataElement::new(
        Tag(0x003a, 0x021a),
        VR::US,
        PrimitiveValue::from(16_u16),
    ));
    text(&mut calibrated, Tag(0x003a, 0x0210), VR::DS, "0.001");
    text(&mut calibrated, Tag(0x003a, 0x0212), VR::DS, "2");
    text(&mut calibrated, Tag(0x003a, 0x0213), VR::DS, "-1.5");
    text(&mut calibrated, Tag(0x003a, 0x0215), VR::DS, "2");
    text(&mut calibrated, Tag(0x003a, 0x0218), VR::DS, "0.001");
    let mut unit = InMemDicomObject::new_empty();
    text(&mut unit, Tag(0x0008, 0x0100), VR::SH, "mV");
    sequence(&mut calibrated, Tag(0x003a, 0x0211), vec![unit]);
    let mut raw = calibrated.clone();
    text(&mut raw, Tag(0x003a, 0x0203), VR::SH, "raw");
    text(
        &mut raw,
        Tag(0x003a, 0x0205),
        VR::CS,
        "INVALID\\UNCALIBRATED",
    );
    // Remove the calibrated channel's skew from the raw channel.
    raw.remove_element(Tag(0x003a, 0x0215));
    raw.remove_element(Tag(0x003a, 0x0218));
    let mut group = InMemDicomObject::new_empty();
    group.put(DataElement::new(
        Tag(0x003a, 0x0005),
        VR::US,
        PrimitiveValue::from(2_u16),
    ));
    group.put(DataElement::new(
        Tag(0x003a, 0x0010),
        VR::UL,
        PrimitiveValue::from(2_u32),
    ));
    text(&mut group, Tag(0x003a, 0x001a), VR::DS, "500");
    text(&mut group, Tag(0x003a, 0x0020), VR::SH, "synthetic");
    group.put(DataElement::new(
        Tag(0x5400, 0x1004),
        VR::US,
        PrimitiveValue::from(16_u16),
    ));
    text(&mut group, Tag(0x5400, 0x1006), VR::CS, "SS");
    if padding {
        group.put(DataElement::new(
            Tag(0x5400, 0x100a),
            VR::OW,
            PrimitiveValue::from(7_u16),
        ));
    }
    group.put(DataElement::new(
        Tag(0x5400, 0x1010),
        VR::OW,
        PrimitiveValue::U16(vec![1000, 7, 0xfe0c, 0xfff7].into()),
    ));
    sequence(&mut group, Tag(0x003a, 0x0200), vec![calibrated, raw]);
    let mut object = InMemDicomObject::new_empty();
    text(
        &mut object,
        Tag(0x0008, 0x0016),
        VR::UI,
        "1.2.840.10008.5.1.4.1.1.9.1.2",
    );
    if display_scale {
        object.put(DataElement::new(
            Tag(0x003a, 0x0230),
            VR::FL,
            PrimitiveValue::from(25_f32),
        ));
    }
    sequence(&mut object, Tag(0x5400, 0x0100), vec![group]);
    let file = require(
        object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax("1.2.840.10008.1.2.1")
                .media_storage_sop_instance_uid("2.25.1"),
        ),
    );
    require(read_waveform(&file))
}

fn unpack(bytes: &[u8]) -> (Value, &[u8], &[u8]) {
    assert_eq!(bytes.get(..4), Some(b"WFM1".as_slice()));
    let length_bytes = require(<[u8; 4]>::try_from(bytes.get(4..8).unwrap_or_default()));
    let length = require(usize::try_from(u32::from_le_bytes(length_bytes)));
    assert!(length <= 65_536 && length.is_multiple_of(4));
    let header = bytes.get(8..8 + length).unwrap_or_default();
    let value = require(serde_json::from_slice(header));
    (value, header, bytes.get(8 + length..).unwrap_or_default())
}

#[test]
fn local_record_preserves_exact_metadata_and_literal_le_calibrated_words() {
    let waveform = fixture("II", false, false);
    let before = waveform.samples().as_ptr();
    let bytes = require(write_waveform_record(&waveform, None));
    let (header, _, payload) = unpack(&bytes);
    assert_eq!(
        header,
        json!({"samplingFrequency":500.0,"samples":2,"multiplexGroupLabel":"synthetic",
        "sampleInterpretation":"SS","bitsAllocated":16,"displayScaleMmPerS":null,"paddingValue":null,
        "channels":[{"label":"II","unit":"mV","timeOffsetSeconds":0.005,"status":null},
        {"label":"raw","unit":"","timeOffsetSeconds":0.0,"status":"INVALID\\UNCALIBRATED"}]})
    );
    assert_eq!(
        payload,
        &[
            0, 0, 0, 0x3f, 0, 0, 0x20, 0xc0, 0, 0, 0xe0, 0x40, 0, 0, 0x10, 0xc1
        ]
    );
    assert_eq!(waveform.samples().as_ptr(), before);
    assert_eq!(payload.len(), 16);
}

#[test]
fn decode_counter_is_absent_locally_and_carries_actual_positive_u32_endpoints() {
    let waveform = fixture("II", false, false);
    assert!(
        unpack(&require(write_waveform_record(&waveform, None)))
            .0
            .get("parseCount")
            .is_none()
    );
    for count in [1, u32::MAX] {
        let bytes = require(write_waveform_record(&waveform, NonZeroU32::new(count)));
        assert_eq!(unpack(&bytes).0.get("parseCount"), Some(&json!(count)));
    }
}

#[test]
fn utf8_escapes_and_all_four_padding_residues_are_byte_aligned_with_spaces() {
    let mut residues = [false; 4];
    for suffix in ["", "a", "aa", "aaa"] {
        let label = format!("é\"\n{suffix}");
        let bytes = require(write_waveform_record(&fixture(&label, false, false), None));
        let (header, padded, payload) = unpack(&bytes);
        assert_eq!(
            header
                .get("channels")
                .and_then(|channels| channels.get(0))
                .and_then(|channel| channel.get("label")),
            Some(&json!(label))
        );
        let json_end = padded
            .iter()
            .rposition(|byte| *byte != b' ')
            .map_or(0, |i| i + 1);
        let residue = json_end % 4;
        if let Some(slot) = residues.get_mut(residue) {
            *slot = true;
        }
        assert!(
            padded
                .get(json_end..)
                .unwrap_or_default()
                .iter()
                .all(|byte| *byte == b' ')
        );
        assert_eq!(padded.len() - json_end, (4 - residue) % 4);
        assert!(padded.windows(2).any(|word| word == [0xc3, 0xa9]));
        assert_eq!(payload.len(), 16);
    }
    assert_eq!(residues, [true; 4]);
}

#[test]
fn padding_nan_and_display_scale_are_carried_without_recalibration() {
    let bytes = require(write_waveform_record(&fixture("II", true, true), None));
    let (header, _, payload) = unpack(&bytes);
    assert_eq!(header.get("paddingValue"), Some(&json!(7)));
    assert_eq!(header.get("displayScaleMmPerS"), Some(&json!(25.0)));
    let words: Vec<_> = payload
        .chunks_exact(4)
        .map(|chunk| u32::from_le_bytes(require(chunk.try_into())))
        .collect();
    assert_eq!(words.first(), Some(&0x3f00_0000));
    assert_eq!(words.get(1), Some(&0xc020_0000));
    let padding = f32::from_bits(words.get(2).copied().unwrap_or_default());
    assert!(padding.is_nan());
    assert_eq!(words.get(3), Some(&0xc110_0000));
}

#[test]
fn utf8_and_escape_byte_bound_refuses_statically_then_valid_record_retries() {
    for label in ["é".repeat(33_000), "\"".repeat(33_000)] {
        let result = write_waveform_record(&fixture(&label, false, false), None);
        assert!(result.is_err(), "oversized UTF-8 header admitted");
        let Err(error) = result else {
            unreachable!("asserted immediately above")
        };
        assert_eq!(error, WaveformError::Record);
        assert_eq!(error.code(), "waveform-record");
        assert_eq!(
            error.to_string(),
            "waveform-record: the record header or framing cannot be written"
        );
    }
    assert!(write_waveform_record(&fixture("II", false, false), None).is_ok());
}

#[test]
fn exact_padded_header_bound_is_admitted_and_next_byte_refuses() {
    let baseline = require(write_waveform_record(&fixture("x", false, false), None));
    let (_, padded, _) = unpack(&baseline);
    let json_length = padded
        .iter()
        .rposition(|byte| *byte != b' ')
        .map_or(0, |i| i + 1);
    let label_length = 65_536 - json_length + 1;
    let bytes = require(write_waveform_record(
        &fixture(&"x".repeat(label_length), false, false),
        None,
    ));
    assert_eq!(unpack(&bytes).1.len(), 65_536);
    assert_eq!(
        write_waveform_record(&fixture(&"x".repeat(label_length + 1), false, false), None),
        Err(WaveformError::Record)
    );
}

#[test]
fn emit_actual_native_ac3_local_wire_for_independent_consumer_composition() {
    // Explicit opt-in outside-repository output, never patient content or a
    // tracked fixture. Root composes these real reader->writer bytes with JS.
    if let Some(path) = std::env::var_os("OCELLI_WAVEFORM_SYNTHETIC_WIRE_OUT") {
        let bytes = require(write_waveform_record(&fixture("II", false, false), None));
        require(std::fs::write(path, bytes));
    }
}
