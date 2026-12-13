//! F-314. No Modality LUT Sequence for XA and XRF images, deviation D-39.
//!
//! PS3.3 A.14.3, Table A.14-1, makes the XA Modality LUT module required
//! when Pixel Intensity Relationship (0028,1040) is LOG, and PS3.3
//! C.8.7.1.1.2 says that table scales the stored values back to values
//! proportional to X-ray beam intensity. The stored values are the display
//! ones, so the operator decided on 2026-12-09 that Ocelli skips the
//! sequence for X-Ray Angiographic, X-Ray Radiofluoroscopic, Enhanced XA and
//! Enhanced XRF images, and rescale or the identity applies, PS3.3 C.11.1.
//!
//! Every fixture carries the same sequence: LUT Descriptor `[4, 2, 16]`,
//! LUT Data `[10, 20, 30, 40]`. By PS3.3 C.11.1.1.1 stored 3 is entry
//! `3 - 2 = 1`, so 20 when the sequence applies. Skipped with no rescale it
//! is the identity, 3. Skipped with Rescale Slope 2 and Rescale Intercept 7
//! it is `3 * 2 + 7 = 13`. The values were also computed by a pydicom
//! script over files built the same way, independently of this crate.

use ocelli_core::Stored;
use ocelli_dicom::{
    MetadataSet, MultiframeMetadata, WindowInput, frame_has_modality_lut_sequence,
    frame_lut_tables, frame_modality_lut, open_frame, parse_part10,
};

const XA: &str = "1.2.840.10008.5.1.4.1.1.12.1";
const XRF: &str = "1.2.840.10008.5.1.4.1.1.12.2";
const ENHANCED_XA: &str = "1.2.840.10008.5.1.4.1.1.12.1.1";
const ENHANCED_XRF: &str = "1.2.840.10008.5.1.4.1.1.12.2.1";
const CT: &str = "1.2.840.10008.5.1.4.1.1.2";

/// The four classes, with whether the sequence stands in the shared
/// functional group, as an enhanced instance would carry it, or at the top
/// level, as the single-frame IODs of PS3.3 A.14 and A.16 do.
const SKIPPED: [(&str, bool); 4] = [
    (XA, false),
    (XRF, false),
    (ENHANCED_XA, true),
    (ENHANCED_XRF, true),
];

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    assert!(result.is_ok(), "{result:?}");
    let Ok(value) = result else {
        unreachable!("asserted immediately above")
    };
    value
}

/// AC1 to AC4. Each class opens with stage 1 as the identity, stored 3 to
/// 3, and no table, where the sequence would give 20.
#[test]
fn the_four_classes_skip_the_sequence_on_the_local_route() {
    for (class, enhanced) in SKIPPED {
        let parsed = require(parse_part10(&require(xa_file(
            class, enhanced, None, false,
        ))));
        let opened = require(open_frame(&parsed, 0));
        assert!(opened.modality().lut().is_none(), "{class} keeps no table");
        let modality = opened.modality().apply(Stored(3.0));
        assert_eq!(modality.0.to_bits(), 3.0_f32.to_bits(), "{class}");
    }
}

/// AC5. PS3.3 C.11.1. A rescale beside the skipped sequence applies:
/// `3 * 2 + 7 = 13`.
#[test]
fn an_xa_rescale_applies_in_place_of_the_sequence() {
    let parsed = require(parse_part10(&require(xa_file(
        XA,
        false,
        Some(("2", "7")),
        false,
    ))));
    let opened = require(open_frame(&parsed, 0));
    let modality = opened.modality().apply(Stored(3.0));
    assert_eq!(modality.0.to_bits(), 13.0_f32.to_bits());
}

/// AC6. The control. A CT Image Storage instance with the same sequence
/// still applies it, PS3.3 C.11.1.1.1: stored 3 to 20, at the top level and
/// in the shared group alike.
#[test]
fn a_ct_control_still_applies_its_sequence() {
    for enhanced in [false, true] {
        let parsed = require(parse_part10(&require(xa_file(CT, enhanced, None, false))));
        let opened = require(open_frame(&parsed, 0));
        assert!(opened.modality().lut().is_some());
        let modality = opened.modality().apply(Stored(3.0));
        assert_eq!(modality.0.to_bits(), 20.0_f32.to_bits(), "{enhanced}");
    }
}

/// AC7. The public readers the decode route and the folder viewer use
/// answer as `open_frame` does: none for the four classes, the item for CT.
#[test]
fn the_public_readers_agree_with_open_frame() {
    for (class, enhanced) in SKIPPED {
        let metadata = metadata_of(&require(xa_file(class, enhanced, None, false)));
        let multi = require(MultiframeMetadata::new(&metadata));
        assert_eq!(
            require(frame_modality_lut(&multi, 0, false)),
            None,
            "{class}"
        );
        assert!(
            !require(frame_has_modality_lut_sequence(&multi, 0)),
            "{class}"
        );
        let tables = require(frame_lut_tables(&multi, 1, false, 1 << 20));
        assert!(tables.modality.is_empty(), "{class}");
        assert_eq!(
            tables.frames.first().map(|frame| frame.modality),
            Some(Ok(None)),
            "{class}"
        );
    }
    let metadata = metadata_of(&require(xa_file(CT, false, None, false)));
    let multi = require(MultiframeMetadata::new(&metadata));
    assert!(require(frame_modality_lut(&multi, 0, false)).is_some());
    assert!(require(frame_has_modality_lut_sequence(&multi, 0)));
    let tables = require(frame_lut_tables(&multi, 1, false, 1 << 20));
    assert_eq!(tables.modality.len(), 1);
}

/// AC8. PS3.3 C.11.2.1.1. The VOI LUT Descriptor's second value is SS when
/// the VOI input can be negative. Signed pixels, no rescale: the skipped
/// sequence leaves the VOI input signed, so the word 0xFC00 reads -1024.
/// Behind an applied Modality LUT the VOI input is the table's unsigned
/// output, so the CT control reads it as US, 64512.
#[test]
fn the_voi_descriptor_follows_the_skipped_sequence() {
    for (class, expected) in [(XA, -1024), (ENHANCED_XRF, -1024), (CT, 64_512)] {
        let enhanced = class == ENHANCED_XRF;
        let parsed = require(parse_part10(&require(xa_file(class, enhanced, None, true))));
        let opened = require(open_frame(&parsed, 0));
        let WindowInput::Transform(voi) = opened.window().clone() else {
            unreachable!("the VOI LUT sequence is present")
        };
        let Some(lut) = voi.lut() else {
            unreachable!("a sequence was selected")
        };
        assert_eq!(lut.first_mapped_input(), expected, "{class}");
    }
}

/// One 1 by 5 monochrome instance of `class`, Pixel Intensity Relationship
/// LOG, with the Modality LUT Sequence above, at the top level or in the
/// Shared Functional Groups' Pixel Value Transformation item. `voi` adds a
/// VOI LUT Sequence whose descriptor second value is the word 0xFC00 and
/// makes the pixels signed.
fn xa_file(
    class: &str,
    enhanced: bool,
    rescale: Option<(&str, &str)>,
    voi: bool,
) -> Result<Vec<u8>, String> {
    let representation: u16 = u16::from(voi);
    let mut data = Vec::new();
    data.extend(short_le((0x0008, 0x0016), *b"UI", &ui(class.as_bytes()))?);
    data.extend(short_le((0x0008, 0x0018), *b"UI", &ui(b"2.25.314"))?);
    data.extend(short_le((0x0028, 0x0002), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le(
        (0x0028, 0x0004),
        *b"CS",
        &text_pad("MONOCHROME2"),
    )?);
    if enhanced {
        data.extend(short_le((0x0028, 0x0008), *b"IS", &text_pad("1"))?);
    }
    data.extend(short_le((0x0028, 0x0010), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0011), *b"US", &5_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0100), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0101), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0102), *b"US", &15_u16.to_le_bytes())?);
    data.extend(short_le(
        (0x0028, 0x0103),
        *b"US",
        &representation.to_le_bytes(),
    )?);
    data.extend(short_le((0x0028, 0x1040), *b"CS", &text_pad("LOG"))?);
    if let Some((slope, intercept)) = rescale {
        data.extend(short_le((0x0028, 0x1052), *b"DS", &text_pad(intercept))?);
        data.extend(short_le((0x0028, 0x1053), *b"DS", &text_pad(slope))?);
    }
    let modality = lut_sequence((0x0028, 0x3000), [4, 2, 16], &[10, 20, 30, 40])?;
    if enhanced {
        let group = item(&long_le((0x0028, 0x9145), *b"SQ", &item(&modality)?)?)?;
        if voi {
            data.extend(lut_sequence((0x0028, 0x3010), [1, 0xFC00, 8], &[40])?);
        }
        data.extend(long_le((0x5200, 0x9229), *b"SQ", &group)?);
    } else {
        data.extend(modality);
        if voi {
            data.extend(lut_sequence((0x0028, 0x3010), [1, 0xFC00, 8], &[40])?);
        }
    }
    let mut pixels = Vec::new();
    for value in [0_u16, 2, 3, 5, 7] {
        pixels.extend_from_slice(&value.to_le_bytes());
    }
    data.extend(long_le((0x7FE0, 0x0010), *b"OW", &pixels)?);
    part10(class, data)
}

fn lut_sequence(tag: (u16, u16), descriptor: [u16; 3], values: &[u16]) -> Result<Vec<u8>, String> {
    let mut words = Vec::new();
    for word in descriptor {
        words.extend_from_slice(&word.to_le_bytes());
    }
    let mut data = Vec::new();
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    let mut body = short_le((0x0028, 0x3002), *b"US", &words)?;
    body.extend(short_le((0x0028, 0x3006), *b"US", &data)?);
    long_le(tag, *b"SQ", &item(&body)?)
}

fn metadata_of(bytes: &[u8]) -> MetadataSet {
    let parsed = require(parse_part10(bytes));
    require(MetadataSet::from_object(parsed.object()))
}

fn part10(class: &str, data: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    body.extend(short_le((0x0002, 0x0002), *b"UI", &ui(class.as_bytes()))?);
    body.extend(short_le((0x0002, 0x0003), *b"UI", &ui(b"2.25.314"))?);
    body.extend(short_le(
        (0x0002, 0x0010),
        *b"UI",
        &ui(b"1.2.840.10008.1.2.1"),
    )?);
    body.extend(short_le((0x0002, 0x0012), *b"UI", &ui(b"2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta length".to_owned())?;
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?);
    bytes.extend(body);
    bytes.extend(data);
    Ok(bytes)
}

fn ui(text: &[u8]) -> Vec<u8> {
    let mut value = text.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn item(content: &[u8]) -> Result<Vec<u8>, String> {
    let length = u32::try_from(content.len()).map_err(|_| "item length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(content);
    Ok(bytes)
}
