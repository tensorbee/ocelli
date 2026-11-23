//! Independent F-202 native OW route fixtures, not full CT IOD models.
//!
//! PS3.5 A.3 and 8.1 define OW byte ordering in 16-bit words. A 32-bit
//! Pixel Cell keeps its logical word order while the bytes within each word
//! exchange. Three 8-bit frames can share physical words across their frame
//! boundaries. Whole-Value padding is not another frame's sample.
//!
//! Literal sample bytes and length-prefixed FNV1a64 identities were computed
//! independently before this file was written. The record is
//! /private/tmp/F202-reviewer-native-endian-fixtures.json. No product helper
//! generates an expected sample or hash here. These tests need independent
//! review and actual execution before any runtime acceptance is claimed.
#![cfg(feature = "decode-worker")]

use ocelli_wasm::remote::StagedDecode;

const STUDY: &str = "2.25.2028101";
const SERIES: &str = "2.25.2028102";
const INSTANCE_32: &str = "2.25.2028103";
const INSTANCE_8: &str = "2.25.2028104";
const SYNTAX: &str = "1.2.840.10008.1.2.2";
const SOP: &str = "1.2.840.10008.5.1.4.1.1.2";
const BOUNDARY: &str = "f202-independent-native-ow";

fn element(group: u16, tag: u16, vr: [u8; 2], value: &[u8], big: bool) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let group_bytes = if big {
        group.to_be_bytes()
    } else {
        group.to_le_bytes()
    };
    let tag_bytes = if big {
        tag.to_be_bytes()
    } else {
        tag.to_le_bytes()
    };
    out.extend_from_slice(&group_bytes);
    out.extend_from_slice(&tag_bytes);
    out.extend_from_slice(&vr);
    if vr == *b"OB" || vr == *b"OW" {
        let length = u32::try_from(value.len()).map_err(|_| "fixture long length".to_owned())?;
        let bytes = if big {
            length.to_be_bytes()
        } else {
            length.to_le_bytes()
        };
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&bytes);
    } else {
        let length = u16::try_from(value.len()).map_err(|_| "fixture short length".to_owned())?;
        let bytes = if big {
            length.to_be_bytes()
        } else {
            length.to_le_bytes()
        };
        out.extend_from_slice(&bytes);
    }
    out.extend_from_slice(value);
    Ok(out)
}

fn text(group: u16, tag: u16, vr: [u8; 2], value: &str, big: bool) -> Result<Vec<u8>, String> {
    let mut bytes = value.as_bytes().to_vec();
    if !bytes.len().is_multiple_of(2) {
        bytes.push(if vr == *b"UI" { 0 } else { b' ' });
    }
    element(group, tag, vr, &bytes, big)
}

fn us(tag: u16, value: u16) -> Result<Vec<u8>, String> {
    element(0x0028, tag, *b"US", &value.to_be_bytes(), true)
}

fn fixture(bits: u16, frames: u32, instance: &str, pixel_value: &[u8]) -> Result<Vec<u8>, String> {
    // Part10 File Meta stays LE even when the dataset is Explicit VR BE.
    let mut meta = Vec::new();
    meta.extend(element(2, 1, *b"OB", &[0, 1], false)?);
    meta.extend(text(2, 2, *b"UI", SOP, false)?);
    meta.extend(text(2, 3, *b"UI", instance, false)?);
    meta.extend(text(2, 0x0010, *b"UI", SYNTAX, false)?);
    meta.extend(text(2, 0x0012, *b"UI", "2.25.2028199", false)?);
    let meta_length = u32::try_from(meta.len()).map_err(|_| "fixture meta length".to_owned())?;
    let mut file = vec![0; 128];
    file.extend_from_slice(b"DICM");
    file.extend(element(2, 0, *b"UL", &meta_length.to_le_bytes(), false)?);
    file.extend(meta);

    file.extend(text(8, 0x0016, *b"UI", SOP, true)?);
    file.extend(text(8, 0x0018, *b"UI", instance, true)?);
    file.extend(text(8, 0x0060, *b"CS", "CT", true)?);
    file.extend(text(0x0020, 0x000d, *b"UI", STUDY, true)?);
    file.extend(text(0x0020, 0x000e, *b"UI", SERIES, true)?);
    file.extend(us(2, 1)?);
    file.extend(text(0x0028, 4, *b"CS", "MONOCHROME2", true)?);
    file.extend(text(0x0028, 8, *b"IS", &frames.to_string(), true)?);
    file.extend(us(0x0010, 1)?);
    file.extend(us(0x0011, 1)?);
    file.extend(us(0x0100, bits)?);
    file.extend(us(0x0101, bits)?);
    file.extend(us(
        0x0102,
        bits.checked_sub(1)
            .ok_or_else(|| "fixture bits".to_owned())?,
    )?);
    file.extend(us(0x0103, 0)?);
    file.extend(text(0x0028, 0x1050, *b"DS", "0", true)?);
    file.extend(text(0x0028, 0x1051, *b"DS", "256", true)?);
    file.extend(text(0x0028, 0x1052, *b"DS", "0", true)?);
    file.extend(text(0x0028, 0x1053, *b"DS", "1", true)?);
    file.extend(text(0x0028, 0x1056, *b"CS", "LINEAR_EXACT", true)?);
    // The caller provides physical BE OW bytes, not host-order integers.
    file.extend(element(0x7fe0, 0x0010, *b"OW", pixel_value, true)?);

    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: https://synthetic.invalid/instances/{instance}\r\nContent-Length: {}\r\n\r\n",
        file.len()
    ).into_bytes();
    body.extend(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    Ok(body)
}

fn stage(body: &[u8], instance: &str, frames: u32) -> Result<StagedDecode, String> {
    let len = u32::try_from(body.len()).map_err(|_| "fixture body length".to_owned())?;
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "fixture slot must be admitted");
    let ticket = route.bulk_ticket();
    assert_ne!(ticket, 0);
    route
        .bulk_mut(address)
        .ok_or_else(|| "fixture slot missing".to_owned())?
        .copy_from_slice(body);
    assert_eq!(
        route
            .stage_body(ticket, len, BOUNDARY, STUDY, SERIES, instance)
            .map_err(|e| e.code()),
        Ok(frames)
    );
    assert_eq!(route.parse_count(), 1);
    // Moving this route also moves Staged. Its owned sample/facts buffers
    // must retain the same public lifetime through all subsequent steps.
    Ok(route)
}

fn content(route: &StagedDecode) -> Result<u64, String> {
    let field: [u8; 8] = route
        .facts()
        .get(52..60)
        .ok_or_else(|| "facts content field missing".to_owned())?
        .try_into()
        .map_err(|_| "facts content field length".to_owned())?;
    Ok(u64::from_le_bytes(field))
}

#[test]
fn independent_be32_ow_keeps_sample_and_original_encoded_word_identity() -> Result<(), String> {
    // 0x00123400 = 1,192,960 is exactly representable in binary32.
    // Canonical LE bytes are 00 34 12 00. Exchanging bytes inside each
    // 16-bit word gives physical BE OW bytes 34 00 00 12, not 00 12 34 00.
    let body = fixture(32, 1, INSTANCE_32, &[0x34, 0x00, 0x00, 0x12])?;
    let mut route = stage(&body, INSTANCE_32, 1)?;
    let samples_address = route.sample_ptr();
    let facts_address = route.facts_ptr();
    for frame in [0, 0] {
        assert_eq!(
            route
                .decode_staged(frame, STUDY, SERIES, INSTANCE_32)
                .map_err(|e| e.code()),
            Ok(4)
        );
        assert_eq!(route.samples(), [0, 160, 145, 73]);
        assert_eq!(content(&route)?, 13353301564366535118);
        assert_eq!(route.sample_ptr(), samples_address);
        assert_eq!(route.facts_ptr(), facts_address);
        assert_eq!(route.parse_count(), 1);
    }
    Ok(())
}

#[test]
fn independent_odd8_ow_frames_use_global_word_mapping_and_own_logical_identity()
-> Result<(), String> {
    // Three one-byte frames are logical10/20/30. The whole OW Value is
    // canonical10,20,30,pad0, physically20,10,0,30. Frame1 and frame2
    // therefore cannot be obtained by slicing one physical byte at a time.
    let body = fixture(8, 3, INSTANCE_8, &[20, 10, 0, 30])?;
    let mut route = stage(&body, INSTANCE_8, 3)?;
    let samples_address = route.sample_ptr();
    let facts_address = route.facts_ptr();
    for (frame, samples, expected_content) in [
        (2, [0, 0, 240, 65], 1841899435277029136_u64),
        (0, [0, 0, 32, 65], 1841886241137490604_u64),
        (1, [0, 0, 160, 65], 1841910430393311246_u64),
        (2, [0, 0, 240, 65], 1841899435277029136_u64),
    ] {
        assert_eq!(
            route
                .decode_staged(frame, STUDY, SERIES, INSTANCE_8)
                .map_err(|e| e.code()),
            Ok(4)
        );
        assert_eq!(route.samples(), samples, "frame{frame} logical cell");
        assert_eq!(content(&route)?, expected_content, "frame{frame} identity");
        assert_eq!(route.sample_ptr(), samples_address);
        assert_eq!(route.facts_ptr(), facts_address);
        assert_eq!(route.parse_count(), 1);
    }
    Ok(())
}
