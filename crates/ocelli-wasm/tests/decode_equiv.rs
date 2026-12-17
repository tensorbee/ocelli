//! Decode equivalence for the native raw slice path.
//!
//! One synthetic 512 by 512 Explicit VR Little Endian MONOCHROME2 signed
//! 16-bit CT instance, rescale slope 1 and intercept -1024, with a
//! non-constant pixel pattern, staged and decoded through the decode
//! worker's own route. The samples are hashed and compared with the digest
//! recorded from the code before the direct byte-copy staging path landed,
//! so a changed sample byte anywhere in the frame fails here.
//!
//! Nothing is read from the corpus. The fixture is built in memory below,
//! the same fixture the native timing probe builds.

#![cfg(all(feature = "decode-worker", not(target_arch = "wasm32")))]

use sha2::{Digest, Sha256};

use ocelli_wasm::remote::StagedDecode;

const STUDY: &str = "2.25.202001";
const SERIES: &str = "2.25.202002";
const INSTANCE: &str = "2.25.2020001";
const SOP: &str = "1.2.840.10008.5.1.4.1.1.2";
const TRANSFER_SYNTAX: &str = "1.2.840.10008.1.2.1";
const ROWS: usize = 512;
const COLUMNS: usize = 512;
const PIXELS: usize = ROWS * COLUMNS;

/// The samples' SHA-256, recorded on the tree before the direct byte-copy
/// staging path. `sha256sum` over `route.samples()` of the fixture below,
/// which is `PIXELS` little-endian f32 modality values.
///
/// Recorded with:
///
/// ```text
/// CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-cpu-decode \
///   cargo test --release -p ocelli-wasm --no-default-features \
///   --features decode-worker --test decode_equiv -j 3 -- --nocapture
/// ```
///
/// on the tree before the direct byte-copy staging path, whose
/// `windowless samples sha256` line printed this value. Both fixture cases
/// print it, so a stored window changes the window and not the samples.
const SAMPLES_SHA256: &str = "8d4ee4963b35aa993cdc314e4cf8a69a859978713bbc40e84ca0e24460fb0622";

fn el(group: u16, element: u16, vr: &str, value: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(group.to_le_bytes());
    out.extend(element.to_le_bytes());
    out.extend(vr.as_bytes());
    if ["OB", "OW", "SQ"].contains(&vr) {
        out.extend([0, 0]);
        out.extend(
            u32::try_from(value.len())
                .unwrap_or_else(|_| unreachable!("fixture fits u32"))
                .to_le_bytes(),
        );
    } else {
        out.extend(
            u16::try_from(value.len())
                .unwrap_or_else(|_| unreachable!("fixture fits u16"))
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

/// The shared Part 10 wrapper: 128-byte preamble, `DICM`, the file meta
/// group and the dataset elements, Explicit VR Little Endian.
fn flat_instance(dataset: &[u8]) -> Vec<u8> {
    let meta = [
        el(2, 1, "OB", vec![0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", TRANSFER_SYNTAX),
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

/// The 512 by 512 signed 16-bit pixel pattern: a ramp that repeats every
/// 4096 samples, so it is non-constant and spans 4096 distinct stored
/// values from -2048 to 2047.
fn pixel_words() -> Vec<u8> {
    (0..PIXELS)
        .map(|index| {
            i32::try_from(index % 4096).unwrap_or_else(|_| unreachable!("4096 fits i32")) - 2048
        })
        .flat_map(|value| {
            i16::try_from(value)
                .unwrap_or_else(|_| unreachable!("the ramp spans -2048 to 2047"))
                .to_le_bytes()
        })
        .collect()
}

/// One CT instance, Explicit VR Little Endian, MONOCHROME2, signed 16-bit,
/// slope 1 and intercept -1024. With `with_window` the file also stores
/// Window Center 40 and Window Width 400, which changes the window and not
/// the samples.
fn ct_instance(with_window: bool) -> Vec<u8> {
    let mut elements = vec![
        text(8, 0x16, "UI", SOP),
        text(8, 0x18, "UI", INSTANCE),
        text(8, 0x60, "CS", "CT"),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 1),
        text(0x28, 4, "CS", "MONOCHROME2"),
        text(0x28, 8, "IS", "1"),
        us(
            0x10,
            u16::try_from(ROWS).unwrap_or_else(|_| unreachable!("512 rows")),
        ),
        us(
            0x11,
            u16::try_from(COLUMNS).unwrap_or_else(|_| unreachable!("512 columns")),
        ),
        us(0x100, 16),
        us(0x101, 16),
        us(0x102, 15),
        us(0x103, 1),
    ];
    if with_window {
        elements.push(text(0x28, 0x1050, "DS", "40"));
        elements.push(text(0x28, 0x1051, "DS", "400"));
    }
    elements.push(text(0x28, 0x1052, "DS", "-1024"));
    elements.push(text(0x28, 0x1053, "DS", "1"));
    elements.push(el(0x7fe0, 0x10, "OW", pixel_words()));
    flat_instance(&elements.concat())
}

/// Stage one file through the worker's own slot and parse, then decode
/// frame 0 into the route's sample buffer. Returns the samples' digest.
fn stage_and_decode(file: &[u8]) -> (String, u32) {
    let len = u32::try_from(file.len()).unwrap_or_else(|_| unreachable!("fits u32"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "the fixture fits the staged bound");
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted synthetic slot"))
        .copy_from_slice(file);
    let ticket = route.bulk_ticket();
    assert_eq!(
        route.stage_part10(ticket, len, STUDY, SERIES, INSTANCE),
        Ok(1),
        "one-frame synthetic CT stages"
    );
    let written = route
        .decode_staged(0, STUDY, SERIES, INSTANCE)
        .unwrap_or_else(|error| unreachable!("fixture decodes: {error:?}"));
    assert_eq!(
        written,
        u32::try_from(PIXELS * 4).unwrap_or_else(|_| unreachable!("fits u32")),
        "one f32 per pixel"
    );
    let digest = Sha256::digest(route.samples());
    (hex(&digest), written)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_decoded_samples_match_the_recorded_digest() {
    let (windowless, _) = stage_and_decode(&ct_instance(false));
    let (windowed, _) = stage_and_decode(&ct_instance(true));
    println!("windowless samples sha256 {windowless}");
    println!("windowed samples sha256 {windowed}");
    assert_eq!(
        windowless, SAMPLES_SHA256,
        "the automatic-window instance's decoded samples are unchanged"
    );
    assert_eq!(
        windowed, SAMPLES_SHA256,
        "a stored window changes the window and not the samples"
    );
}
