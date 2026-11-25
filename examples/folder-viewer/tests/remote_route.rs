//! The remote decode route beside the local preview route. F-202 slice R1's
//! padding row: one padded synthetic instance, both routes, one automatic
//! window, PS3.3 C.7.5.1.1.2 and C.11.2.1.3.2. This tiny fixture exercises
//! the padding attributes, not full IOD conformance. It contains no patient
//! attributes.

use ocelli_core::Modality;
use ocelli_folder_viewer::{AutoSource, FrameRequest, preview_first_frame, preview_frame};
use ocelli_pixel::{VoiFunction, VoiTransform};
use ocelli_render::display_index;
use ocelli_wasm::remote::{AUTO_WINDOW_INDEX, REFUSED_AUTO_WINDOW_SOURCE, StagedDecode};

const STUDY: &str = "2.25.202001";
const SERIES: &str = "2.25.202002";
const INSTANCE: &str = "2.25.2020001";
const BOUNDARY: &str = "ocelli-f202-root-remote-route";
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

/// A monochrome instance with no window and a declared padding range,
/// PS3.3 C.7.5.1.1.2: Pixel Padding Value 100 and Pixel Padding Range Limit
/// 149. It stores 0 to 149 over 15 by 10 pixels, rescale slope 1 and
/// intercept 0, both exact in f32, so the stored values are the modality
/// values. The counted set behind the automatic window is the stored values
/// 1 to 99: the stored zero is left out, and the padding range 100 to 149
/// is left out, so 99 values are counted. The nearest-rank ranks are
/// 99.div_ceil(100) = 1 and (99 * 99).div_ceil(100) = 99, so the percentiles
/// are 1 and 99. The 16 f32 step margin moves them to 1.0000019073486328
/// and 98.9998779296875, so the width is 97.9998779296875 and the centre
/// rounds half to even onto 49.99993896484375. A window computed with no
/// padding would count 1 to 149, so the low rank is 149.div_ceil(100) = 2
/// and the high rank is 148, giving centre 74.9998779296875 and width
/// 145.999755859375.
fn padded_instance() -> Vec<u8> {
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
    let stored = (0_u16..150).flat_map(u16::to_le_bytes).collect();
    file.extend(
        [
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
    );
    file
}

/// The multipart shape the bounded source requires, matching the decode
/// route's own positive fixture.
fn multipart(file: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Type: application/dicom\r\nContent-Location: https://synthetic.invalid/instances/{INSTANCE}\r\nContent-Length: {}\r\n\r\n",
        file.len()
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").into_bytes());
    body
}

fn u32_at(record: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(
        record
            .get(at..at + 4)
            .and_then(|slot| slot.try_into().ok())
            .unwrap_or_else(|| unreachable!("record offset {at}")),
    )
}

/// Both routes apply one automatic window to one padded instance. The local
/// route labels it auto and draws at the hand-computed pair. The remote
/// route's record carries the same pair at the record's centre and width
/// offsets, 20 and 24, and the same automatic source, so the two routes
/// show one window for the same bytes.
#[test]
fn the_two_routes_apply_one_automatic_window_to_a_padded_instance() {
    let file = padded_instance();
    let preview = preview_first_frame(&file)
        .unwrap_or_else(|error| unreachable!("the padded frame was refused: {error:?}"));
    assert_eq!(
        preview.auto,
        AutoSource::Image,
        "the local route labels auto"
    );
    assert_eq!(
        preview.window_width.to_bits(),
        0x42C3_FFF0,
        "local width 97.9998779296875"
    );
    assert_eq!(
        preview.window_center.to_bits(),
        0x4247_FFF0,
        "local centre 49.99993896484375"
    );

    let body = multipart(&file);
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&body);
    assert_eq!(
        route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(1)
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    let center = f32::from_bits(u32_at(facts, 20));
    let width = f32::from_bits(u32_at(facts, 24));
    assert_eq!(u32_at(facts, 36), 1, "window_source automatic");
    // The two routes agree bitwise on the same quantity, the f32 window.
    assert_eq!(center.to_bits(), preview.window_center.to_bits(), "centre");
    assert_eq!(width.to_bits(), preview.window_width.to_bits(), "width");
    assert_eq!(route.parse_count(), 1);
}

/// A monochrome instance whose padding attributes cannot be read, PS3.3
/// C.7.5.1.1.2: a Pixel Padding Range Limit with no Pixel Padding Value,
/// so no range is named. Same shape as `padded_instance`, 15 by 10 pixels
/// storing 0 to 149, rescale slope 1 and intercept 0.
fn padding_unreadable_instance() -> Vec<u8> {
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
    let stored = (0_u16..150).flat_map(u16::to_le_bytes).collect();
    file.extend(
        [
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
    );
    file
}

/// Stage one synthetic Part 10 body on a fresh remote route and decode
/// frame 0, the shared shape of the route half of each cross-route case.
fn decoded_remote(file: &[u8]) -> StagedDecode {
    let body = multipart(file);
    let len = u32::try_from(body.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
    let mut route = StagedDecode::new();
    let address = route.alloc(len);
    assert_ne!(address, 0, "admit a small synthetic body before any write");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("admitted slot"))
        .copy_from_slice(&body);
    assert_eq!(
        route.stage_body(ticket, len, BOUNDARY, STUDY, SERIES, INSTANCE),
        Ok(1)
    );
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    route
}

/// Both routes refuse only the image's own automatic window when the
/// padding attributes cannot be read, PS3.3 C.7.5.1.1.2. The local route
/// refuses with its window error and keeps the frame, F-227's padding
/// rule. The remote route's record names the same refusal with
/// `window_source` 2, the record's refused automatic-window source, and
/// still transfers the samples, so a window the page sends can draw the
/// frame.
#[test]
fn the_two_routes_refuse_only_the_automatic_window_when_the_padding_is_unreadable() {
    let file = padding_unreadable_instance();
    let error = match preview_first_frame(&file) {
        Err(error) => error,
        Ok(_) => unreachable!("the local route refuses the image's own window"),
    };
    assert_eq!(error.code(), "window", "the local route's window refusal");

    let route = decoded_remote(&file);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(f32::from_bits(u32_at(facts, 20)).to_bits(), 0, "no centre");
    assert_eq!(f32::from_bits(u32_at(facts, 24)).to_bits(), 0, "no width");
    assert_eq!(
        u32_at(facts, 36),
        REFUSED_AUTO_WINDOW_SOURCE,
        "the image's own window refused"
    );
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
    // The samples still transfer: all 150 stored values, 0 to 149 as f32.
    assert_eq!(route.samples().len(), 600, "150 f32 modality values");
    for (pixel, slot) in route.samples().chunks_exact(4).enumerate() {
        let expected =
            f32::from(u16::try_from(pixel).unwrap_or_else(|_| unreachable!("150 pixels")));
        assert_eq!(slot, expected.to_le_bytes().as_slice(), "pixel {pixel}");
    }
    assert_eq!(route.parse_count(), 1);
}

/// A request window draws the same bytes on both routes when the padding
/// attributes cannot be read, PS3.3 C.11.2.1.2. The local route's request
/// window is chosen before the image's own window is ever read
/// (`select_window`'s request branch), so the refused padding cannot block
/// it, and the remote route's transferred samples window through the
/// one VOI implementation to the local route's bytes. The LINEAR bytes at
/// centre 64 and width 128, C.11.2.1.2's y = ((x - (c - 0.5 - (w - 1) / 2))
/// / (w - 1)) * 255, are hand-computed at three inputs: stored 0 sits on
/// the lower bound and draws 0, stored 64 draws 128.503937, which rounds
/// to 129, and stored 149 sits past the upper bound and draws 255. The
/// remote half windows the transferred samples with the shared VOI
/// implementation and the local route's own byte step. Running the route's
/// CpuRaster draw is the integrated browser row's job, AC36.
#[test]
fn a_request_window_windows_the_transferred_samples_to_the_local_route_s_bytes() {
    let file = padding_unreadable_instance();
    let request = FrameRequest {
        window_center: Some(64.0),
        window_width: Some(128.0),
        ..FrameRequest::default()
    };
    let preview = preview_frame(&file, request)
        .unwrap_or_else(|error| unreachable!("the request window drew: {error:?}"));
    assert_eq!(
        preview.auto,
        AutoSource::None,
        "a request window is not an automatic window"
    );
    assert_eq!(preview.window_center.to_bits(), 0x4280_0000, "centre 64");
    assert_eq!(preview.window_width.to_bits(), 0x4300_0000, "width 128");
    assert_eq!(preview.grey.len(), 150, "one byte per pixel");

    let route = decoded_remote(&file);
    let facts = route.facts();
    assert_eq!(
        u32_at(facts, 36),
        REFUSED_AUTO_WINDOW_SOURCE,
        "the record carries the refusal, the request window still draws"
    );
    // The transferred modality values through the one VOI implementation,
    // quantised the way the local route's own byte step quantises.
    let voi = VoiTransform::new(None, &[64.0], &[128.0], 0, VoiFunction::Linear, 0.0, 255.0)
        .unwrap_or_else(|error| unreachable!("the request window was refused: {error:?}"));
    let drawn: Vec<u8> = route
        .samples()
        .chunks_exact(4)
        .map(|slot| {
            let value = f32::from_le_bytes(
                slot.try_into()
                    .unwrap_or_else(|_| unreachable!("f32 sample")),
            );
            let display = voi.apply(Modality(value)).0;
            u8::try_from(display_index(display, 255))
                .unwrap_or_else(|_| unreachable!("a display byte"))
        })
        .collect();
    assert_eq!(drawn.first(), Some(&0), "stored 0 sits on the lower bound");
    assert_eq!(drawn.get(64), Some(&129), "stored 64 rounds to 129");
    assert_eq!(
        drawn.get(149),
        Some(&255),
        "stored 149 sits past the upper bound"
    );
    assert_eq!(drawn.as_slice(), preview.grey.as_slice(), "the same bytes");
}
