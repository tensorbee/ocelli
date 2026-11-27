//! The remote decode route beside the local preview route. F-202 slice R1's
//! padding row: one padded synthetic instance, both routes, one automatic
//! window, PS3.3 C.7.5.1.1.2 and C.11.2.1.3.2. This tiny fixture exercises
//! the padding attributes, not full IOD conformance. It contains no patient
//! attributes.

use ocelli_core::Modality;
use ocelli_folder_viewer::{
    AutoSource, FrameRequest, preview_first_frame, preview_frame, window_preset_from_token,
};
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
/// storing 0 to 149, rescale slope 1 and intercept 0. Its Modality is CT,
/// PS3.3 C.7.3.1.1, the one eligibility the preset branches need, so the
/// preset case below and the browser's preset case resolve the Soft tissue
/// preset against this instance.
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
            text(8, 0x60, "CS", "CT"),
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
/// `expected` is the decode's transferred sample byte count, asserted so a
/// fixture whose shape changed cannot pass quietly.
fn decoded_remote_of(file: &[u8], expected: u32) -> StagedDecode {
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
    assert_eq!(
        route.decode_staged(0, STUDY, SERIES, INSTANCE),
        Ok(expected)
    );
    route
}

/// `decoded_remote_of` for the 15 by 10 monochrome fixtures, 150 f32
/// samples.
fn decoded_remote(file: &[u8]) -> StagedDecode {
    decoded_remote_of(file, 600)
}

/// The review pass 1 ruling behind D5: the mask wire is reserved only when
/// a masked frame is decoded, so an unmasked instance retains no mask
/// buffer, at stage or at decode. The write address answers 0, the length
/// 0 and the slice empty through both, where the pre-sized wire used to
/// answer a real address from the stage-time reservation alone.
#[test]
fn an_unmasked_instance_allocates_no_mask_wire() {
    let body = multipart(&padded_instance());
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
    // At stage time, before any decode, no mask wire exists.
    assert_eq!(route.mask_ptr(), 0, "an unmasked stage reserves no wire");
    assert_eq!(route.mask_len(), 0);
    assert!(route.mask().is_empty());
    // And the first unmasked decode reserves nothing either.
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(600));
    assert_eq!(route.mask_ptr(), 0, "an unmasked decode reserves no wire");
    assert_eq!(route.mask_len(), 0);
    assert!(route.mask().is_empty());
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

// ---------------------------------------------------------------------------
// Slice R2, S4's colour rows. The two routes draw one colour frame's bytes:
// the local route's Preview.grey and the decode route's transferred samples
// committed into a host-side render session and drawn by the route's real
// draw, read as u8 at the same positions.
// ---------------------------------------------------------------------------

/// The device codes AC28's colour fixtures store.
const CODES: [u8; 5] = [5, 64, 128, 192, 255];

/// AC28's colour row builder. An RGB photometric instance, PS3.3 C.7.6.3:
/// five 8-bit pixels storing the device codes 5, 64, 128, 192 and 255, one
/// code per pixel in all three channels, interleaved, no window. `icc`
/// writes the profile bytes into `(0028,2000)` before Pixel Data, PS3.3
/// C.7.6.3.1.6.
fn rgb_instance(icc: Option<&[u8]>) -> Vec<u8> {
    let pixels: Vec<[u8; 3]> = CODES.iter().map(|value| [*value; 3]).collect();
    rgb_instance_of(&pixels, icc)
}

/// The rotated-channel pixels of the plain RGB fixture, review pass 2 S2:
/// pixel i stores the codes i, i + 1 and i + 2 of `CODES` in R, G and B,
/// each index taken modulo five, so
/// no pixel is neutral and a channel swap on either route moves its bytes.
fn rotated_pixels() -> Vec<[u8; 3]> {
    (0..CODES.len())
        .map(|i| {
            let mut channels = CODES.iter().cycle().skip(i).copied();
            [
                channels.next().unwrap_or_default(),
                channels.next().unwrap_or_default(),
                channels.next().unwrap_or_default(),
            ]
        })
        .collect()
}

/// An RGB photometric instance of the given interleaved pixels, PS3.3
/// C.7.6.3, one column of five, Rows 5 and Columns 1.
fn rgb_instance_of(rgb: &[[u8; 3]], icc: Option<&[u8]>) -> Vec<u8> {
    let mut pixels: Vec<u8> = rgb.iter().flatten().copied().collect();
    // PS3.5 6.2: an OB value pads to even length.
    pixels.push(0);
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
    let mut dataset = [
        text(8, 0x16, "UI", SOP),
        text(8, 0x18, "UI", INSTANCE),
        text(0x20, 0x0d, "UI", STUDY),
        text(0x20, 0x0e, "UI", SERIES),
        us(2, 3),
        text(0x28, 4, "CS", "RGB"),
        us(6, 0),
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
    file.extend(dataset);
    file
}

/// AC28's colour row, fixture two. The same frame carrying the committed
/// F-240 gamma-1.0 sRGB profile in `(0028,2000)`. The profile is the one
/// the local route's own ICC tests run (`fixtures/ICC-PROVENANCE.md`), and
/// its hand rows are `crates/ocelli-pixel/tests/icc.rs:309` to `:344`.
fn icc_rgb_instance() -> Vec<u8> {
    rgb_instance(Some(include_bytes!("fixtures/icc_gamma1.icc")))
}

/// The decode route's real colour draw, the review pass 1 D1 fix. The
/// transferred samples are committed into a host-side `ocelli_wasm::Session`
/// as the render worker's session commits them, over the fixture's real one
/// by five grid, and drawn by `Session::draw_committed_rgb`, the entry the
/// wasm export `publishCpuColor` reaches through `stage_color`, without the
/// `select_supported_color(1)` step that export runs for the render worker,
/// which only returns `Ok(())`. That draw is
/// `draw_cpu_rgb` into `CpuRaster::raster_rgb_into`, whose stage 4 runs
/// `interleaved_native_rgb` through `raster_color_into`, so a colour or ICC
/// transform applied render side, or a refusal anywhere on that path, is
/// red and not quiet. The native RGB route applies no window: the samples
/// are already display values and the final byte sink is the only clip, so
/// nothing the local route owns is fed into the draw. The read takes the
/// three colour bytes of each RGBA device pixel, the u8 positions the local
/// route's `Preview.grey` carries over the same grid.
fn committed_colour_bytes(samples: &[u8]) -> Vec<u8> {
    use ocelli_viewport::commands::StackViewport;
    use ocelli_wasm::{FrameMeta, Session};
    let mut session = Session::new(
        StackViewport::try_identity(7)
            .unwrap_or_else(|error| unreachable!("the fixture viewport: {error:?}")),
    );
    let device = session
        .bind_cpu(1.0, 5.0, 1.0)
        .unwrap_or_else(|error| unreachable!("the one by five grid binds: {error:?}"));
    assert_eq!(device, [1, 5], "the fixture's real grid, Columns 1, Rows 5");
    let len = u32::try_from(samples.len()).unwrap_or_else(|_| unreachable!("tiny samples"));
    let address = session.alloc(len);
    assert_ne!(address, 0, "the transferred samples fit one slot");
    let ticket = session.bulk_ticket();
    session
        .bulk_mut(address)
        .unwrap_or_else(|| unreachable!("the admitted slot"))
        .copy_from_slice(samples);
    session
        .commit_frame(
            ticket,
            len,
            FrameMeta {
                viewport: 7,
                columns: 1,
                rows: 5,
                generation: 3,
            },
        )
        .unwrap_or_else(|error| unreachable!("the colour commit: {error:?}"));
    let drawn = session
        .draw_committed_rgb()
        .unwrap_or_else(|error| unreachable!("the decode route's real draw: {error:?}"));
    assert!(drawn.wrote, "the draw wrote the frame");
    assert_eq!(drawn.extent, [1, 5], "the full grid drew");
    let frame = session.presented_frame();
    assert_eq!(frame.len(), 20, "five RGBA device pixels");
    frame
        .chunks_exact(4)
        .flat_map(|pixel| {
            pixel
                .get(..3)
                .unwrap_or_else(|| unreachable!("an RGBA pixel"))
        })
        .copied()
        .collect()
}

/// AC28, S4's first colour fixture. Both routes draw one RGB frame's bytes.
/// The local route's colour window is the identity on 0 to 255, the skipped
/// table at centre 128 and width 256, so the hand bytes are the device
/// codes themselves, and `Preview`'s public fields carry that identity
/// pair. The remote record carries the colour no-window form, centre 0 and
/// width 0 with `window_source` 1 and `window_fn` LINEAR, the remote
/// route's documented colour form, and the native RGB draw applies no
/// window at all, so both routes read the same u8 bytes. A colour or ICC
/// transform applied on one route only, render side or decode side, would
/// leave one side's bytes somewhere else.
#[test]
fn the_two_routes_draw_one_rgb_frames_bytes() {
    let file = rgb_instance_of(&rotated_pixels(), None);
    let preview = preview_first_frame(&file)
        .unwrap_or_else(|error| unreachable!("the RGB frame was refused: {error:?}"));
    assert_eq!(preview.channels, 3, "one RGB preview");
    assert_eq!(preview.auto, AutoSource::None, "colour carries no auto");
    assert_eq!(preview.window_center.to_bits(), 0x4300_0000, "centre 128");
    assert_eq!(preview.window_width.to_bits(), 0x4380_0000, "width 256");
    assert_eq!(preview.window_function, "LINEAR");
    assert!(!preview.inverted, "colour not inverted");
    assert!(!preview.icc, "no profile requested");
    // The identity window leaves the stored codes, the hand bytes: pixel i
    // reads the codes i, i + 1 and i + 2 in R, G and B, modulo five.
    let hand: Vec<u8> = rotated_pixels().into_iter().flatten().collect();
    assert_eq!(preview.grey, hand, "the local route draws the device codes");

    let route = decoded_remote_of(&file, 60);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 0), 1, "kind colour");
    assert_eq!(u32_at(facts, 20), 0, "the colour no-window form");
    assert_eq!(u32_at(facts, 24), 0, "the colour no-window form");
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR");
    assert_eq!(u32_at(facts, 32), 0, "not inverted");
    assert_eq!(u32_at(facts, 36), 1, "the colour no-window source");
    assert_eq!(u32_at(facts, 40), AUTO_WINDOW_INDEX, "no stored pair");
    assert_eq!(u32_at(facts, 44), 0, "no profile present");
    assert_eq!(route.samples().len(), 60, "five pixels, three f32 channels");
    let drawn = committed_colour_bytes(route.samples());
    assert_eq!(drawn, preview.grey, "the same bytes at the same positions");
    assert_eq!(
        drawn, hand,
        "the device codes through the decode route's real draw"
    );
    assert_eq!(route.parse_count(), 1);
}

// ---------------------------------------------------------------------------
// F-247, AC12. The local route and the remote route draw one masked frame's
// Grey bytes the same way, through the real session draw and the real
// accepted mask.
// ---------------------------------------------------------------------------

/// A `us` element in an arbitrary group, for the overlay group `6000`.
fn us_in(group: u16, element: u16, value: u16) -> Vec<u8> {
    el(group, element, "US", value.to_le_bytes().to_vec())
}

/// One synthetic masked instance, PS3.3 C.9.2 and C.11.2.1.2. A 4 by 4
/// MONOCHROME2 frame of stored 40 everywhere, rescale 1 and 0, window centre
/// 40, width 400, LINEAR, so every pixel draws 128, and overlay group `6000`
/// rows 2, columns 2, origin `1\1`, Overlay Data OB bytes 0x02,0x00 (one
/// meaningful byte plus the even-length pad), so overlay pixel (1,2) is set,
/// which maps to image (1,2) by `image = overlay + origin - 1`, the frame's
/// row-major index 1. The bit sits off the diagonal and off index 0, so a
/// route that indexed its mask transposed or column-major would draw its
/// 255 at index 4 instead of 1 and go red. The mask changes exactly one
/// drawn byte, image pixel (1,2), from 128 to the viewer's chosen overlay
/// maximum 255. It contains no patient attributes.
fn masked_instance() -> Vec<u8> {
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
    let mut origin = Vec::new();
    origin.extend_from_slice(&1_i16.to_le_bytes());
    origin.extend_from_slice(&1_i16.to_le_bytes());
    file.extend(
        [
            text(8, 0x16, "UI", SOP),
            text(8, 0x18, "UI", INSTANCE),
            text(0x20, 0x0d, "UI", STUDY),
            text(0x20, 0x0e, "UI", SERIES),
            us(2, 1),
            text(0x28, 4, "CS", "MONOCHROME2"),
            text(0x28, 8, "IS", "1"),
            us(0x10, 4),
            us(0x11, 4),
            us(0x100, 8),
            us(0x101, 8),
            us(0x102, 7),
            us(0x103, 0),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1056, "CS", "LINEAR"),
            us_in(0x6000, 0x0010, 2),
            us_in(0x6000, 0x0011, 2),
            text(0x6000, 0x0040, "CS", "G"),
            el(0x6000, 0x0050, "SS", origin),
            us_in(0x6000, 0x0100, 1),
            us_in(0x6000, 0x0102, 0),
            el(0x6000, 0x3000, "OB", vec![0x02, 0x00]),
            el(0x7fe0, 0x10, "OB", vec![40_u8; 16]),
        ]
        .concat(),
    );
    file
}

/// The two quantizers the AC12 comparison crosses, pinned for the fixture's
/// two drawn values, so a value where they diverge cannot masquerade as a
/// route divergence. The chain's own float for stored 40 through LINEAR
/// centre 40 width 400 is 127.819 (HLD 18.3's row). The local route's
/// quantizer is `display_index(127.819, 255)`: round half to even of
/// 127.819 is 128. The remote route's Grey preset quantizer is
/// `reference_ramp_index(127.819, false)`: 127.819 / 255 = 0.501251, times
/// the 1024-wide ramp floor(513.281) = 513, 513 / 1023 * 255 = 127.874,
/// round half to even 128. The overlay maximum: the mask display slot names
/// the raw P-value `0xFFFF`, whose consumer scale `65535 * 255 / 65535` is
/// exactly 255.0 on both routes, and the ramp returns 255 for any input at
/// or above 255.0 directly. The two quantizers agree on 128 and 255.
/// AC21's agreeing value 191.5 is outside this fixture's two-value set.
///
/// The device extent equals the source extent, 4 by 4, so the drawn RGBA
/// device pixels read one grey byte per source pixel at the same positions
/// the local route's `Preview.grey` carries.
fn committed_masked_grey_bytes(mask_wire: &[u8], samples: &[u8]) -> Vec<u8> {
    use ocelli_cache::{FrameKey, SeriesId};
    use ocelli_viewport::boundary::{
        COLORMAP_GREY, KIND_SET_COLORMAP, KIND_SET_WINDOW, VOI_FUNCTION_LINEAR,
    };
    use ocelli_viewport::commands::StackViewport;
    use ocelli_wasm::{FrameMeta, Session};

    /// One packed command envelope: kind, the viewport id, the payload
    /// length, the payload.
    fn command(kind: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&7_u16.to_le_bytes());
        let len = u32::try_from(payload.len()).unwrap_or_else(|_| unreachable!("tiny payload"));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn fill(session: &mut Session, bytes: &[u8]) -> u32 {
        let len = u32::try_from(bytes.len()).unwrap_or_else(|_| unreachable!("tiny bytes"));
        let address = session.alloc(len);
        assert_ne!(address, 0, "the slot admits the bytes");
        let ticket = session.bulk_ticket();
        session
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("the admitted slot"))
            .copy_from_slice(bytes);
        ticket
    }

    let mut session = Session::new(
        StackViewport::try_identity(7)
            .unwrap_or_else(|error| unreachable!("the fixture viewport: {error:?}")),
    );
    assert_eq!(
        session
            .bind_cpu(4.0, 4.0, 1.0)
            .unwrap_or_else(|error| unreachable!("the four by four grid binds: {error:?}")),
        [4, 4],
        "device extent equals source extent"
    );
    // The Grey preset, kind 10, payload one byte 0.
    let colormap = command(KIND_SET_COLORMAP, &[COLORMAP_GREY]);
    let colormap_ticket = fill(&mut session, &colormap);
    assert_ne!(
        session.apply_commands(
            colormap_ticket,
            u32::try_from(colormap.len()).unwrap_or_else(|_| unreachable!("tiny command")),
        ),
        0
    );
    // The file's own window, kind 7, payload 17: centre f64, width f64, the
    // LINEAR function byte.
    let mut window_payload = Vec::new();
    window_payload.extend_from_slice(&40.0_f64.to_le_bytes());
    window_payload.extend_from_slice(&400.0_f64.to_le_bytes());
    window_payload.push(VOI_FUNCTION_LINEAR);
    let window = command(KIND_SET_WINDOW, &window_payload);
    let window_ticket = fill(&mut session, &window);
    assert_ne!(
        session.apply_commands(
            window_ticket,
            u32::try_from(window.len()).unwrap_or_else(|_| unreachable!("tiny command")),
        ),
        0
    );
    // The stack install, the cached commit and the mask accept, the identity
    // triple the render worker's own commit and accept carry.
    let key = FrameKey::new(SeriesId(1), 0, 0);
    let mut keys = Vec::new();
    keys.extend_from_slice(&key.series.0.to_le_bytes());
    keys.extend_from_slice(&key.instance.to_le_bytes());
    keys.extend_from_slice(&key.frame.to_le_bytes());
    let keys_ticket = fill(&mut session, &keys);
    let epoch = session
        .configure_stack(
            keys_ticket,
            u32::try_from(keys.len()).unwrap_or_else(|_| unreachable!("tiny stack")),
        )
        .unwrap_or_else(|error| unreachable!("the one key stack installs: {error:?}"));
    assert_ne!(epoch, 0);
    let content: u64 = 0x2468_0000_0001;
    let samples_ticket = fill(&mut session, samples);
    assert_eq!(
        session.commit_cached_frame(
            samples_ticket,
            u32::try_from(samples.len()).unwrap_or_else(|_| unreachable!("tiny samples")),
            FrameMeta {
                viewport: 7,
                columns: 4,
                rows: 4,
                generation: 3,
            },
            0,
            epoch,
            content,
        ),
        Ok(())
    );
    let mask_ticket = fill(&mut session, mask_wire);
    assert_eq!(
        session.accept_presentation_mask(
            mask_ticket,
            u32::try_from(mask_wire.len()).unwrap_or_else(|_| unreachable!("tiny mask")),
            true,
            0,
            epoch,
            content,
        ),
        Ok(1),
        "the route's own mask wire is accepted"
    );
    let drawn = session
        .draw_committed_mono()
        .unwrap_or_else(|error| unreachable!("the decode route's real draw: {error:?}"));
    assert!(drawn.wrote, "the draw wrote the frame");
    assert_eq!(drawn.extent, [4, 4], "the full grid drew");
    let frame = session.presented_frame();
    assert_eq!(frame.len(), 64, "sixteen RGBA device pixels");
    frame
        .chunks_exact(4)
        .map(|pixel| {
            *pixel
                .first()
                .unwrap_or_else(|| unreachable!("an RGBA pixel"))
        })
        .collect()
}

/// AC12. The local route and the remote route draw the same mask the same
/// way, pinned to the Grey colormap. The local preview's grey bytes and the
/// remote raster's output at the same source positions agree, at device
/// extent equal to source extent. The remote half runs the decode route's
/// own mask wire, built from the kept parse by the shared builder both
/// routes call, through the session's real accept and the real committed
/// draw, so a mask applied in one route only, or a drifted second copy of
/// the decision, is red. The mask changes the compared byte at image pixel
/// (1,2), row-major index 1, off the diagonal and off index 0, so a route
/// that drops the mask draws 128 there and a route that indexes its mask
/// transposed or column-major draws its 255 somewhere else and fails.
#[test]
fn the_two_routes_draw_one_masked_frames_grey_bytes() {
    let file = masked_instance();
    let preview = preview_first_frame(&file)
        .unwrap_or_else(|error| unreachable!("the masked frame was refused: {error:?}"));
    assert_eq!(preview.channels, 1, "one grey preview");
    assert_eq!(preview.window_center.to_bits(), 0x4220_0000, "centre 40");
    assert_eq!(preview.window_width.to_bits(), 0x43C8_0000, "width 400");
    assert_eq!(preview.window_function, "LINEAR");
    assert!(!preview.inverted, "MONOCHROME2 not inverted");
    // The hand bytes: stored 40 everywhere draws 128, and the overlay's
    // image pixel (1,2), one-based, is the frame's row-major index 1, which
    // draws the chosen overlay maximum 255. Every other byte is the chain's
    // own 128. The set bit sits off the diagonal and off index 0, so a
    // transposed or column-major mask index cannot agree with it.
    let mut hand = vec![128_u8; 16];
    *hand
        .get_mut(1)
        .unwrap_or_else(|| unreachable!("sixteen bytes")) = 255;
    assert_eq!(preview.grey, hand, "the local route draws the masked bytes");

    let route = decoded_remote_of(&file, 64);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    // The mask exists and names no problem: the record's presentation notice
    // code at offset 72 is 0, the closed vocabulary's no-notice code.
    assert_eq!(u32_at(facts, 72), 0, "the mask applied with no notice");
    // The decode route's own wire: a 44-byte header, columns 4, rows 4,
    // flags bit 0 only, then the one overlay plane of ceil(16/8) = 2 bytes
    // with image pixel (1,2), bit 1 of the first byte, set.
    let wire = route.mask();
    assert_eq!(wire.len(), 46, "44-byte header plus the two-byte plane");
    assert_eq!(u32_at(wire, 0), 4, "columns");
    assert_eq!(u32_at(wire, 4), 4, "rows");
    assert_eq!(u32_at(wire, 8), 1, "overlay present, shutter absent");
    assert_eq!(
        wire.get(44),
        Some(&0x02),
        "overlay pixel (1,2) is bit 1 of byte 0"
    );
    assert_eq!(wire.get(45), Some(&0), "the plane's pad byte");
    assert_eq!(route.samples().len(), 64, "sixteen f32 modality values");

    let drawn = committed_masked_grey_bytes(wire, route.samples());
    assert_eq!(drawn, hand, "the same bytes at the same positions");
    assert_eq!(route.parse_count(), 1);
}

/// AC28, S4's second colour fixture. The same two routes, one frame
/// carrying the committed F-240 gamma-1.0 sRGB profile. Both routes apply
/// the profile exactly once: the local recipe applies it, and the decode
/// route applies it as its stage 4, so the transferred samples already
/// carry the transform and the render draw's own stage 4 through
/// `interleaved_native_rgb` must stay free of any second application. The
/// u8 bytes are the hand rows of `crates/ocelli-pixel/tests/icc.rs:339` to
/// `:343`, 38, 137, 188, 225 and 255. A colour or ICC transform applied on
/// one route only would leave one side at the device codes 5, 64, 128,
/// 192, 255, and a second application on either route would lighten the
/// drawn bytes against the hand rows, to 108, 194, 223 and 241 for the
/// first four.
#[test]
fn the_two_routes_draw_one_icc_frames_bytes() {
    let file = icc_rgb_instance();
    let preview = preview_first_frame(&file)
        .unwrap_or_else(|error| unreachable!("the ICC frame was refused: {error:?}"));
    assert_eq!(preview.channels, 3, "one RGB preview");
    assert!(preview.icc, "the file requested ICC colour management");
    // The hand rows of icc.rs:339 to :343, per channel, neutral pixels.
    let hand: Vec<u8> = [38_u8, 137, 188, 225, 255]
        .iter()
        .flat_map(|value| [*value; 3])
        .collect();
    assert_eq!(preview.grey, hand, "the local route draws the hand rows");

    let route = decoded_remote_of(&file, 60);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 44), 1, "the profile is applied");
    assert_eq!(u32_at(facts, 48), 0, "an applied profile names no kind");
    assert_eq!(route.samples().len(), 60, "five pixels, three f32 channels");
    let drawn = committed_colour_bytes(route.samples());
    assert_eq!(drawn, preview.grey, "the same bytes at the same positions");
    assert_eq!(
        drawn, hand,
        "the hand rows through the decode route's real draw"
    );
    assert_eq!(route.parse_count(), 1);
}

// ---------------------------------------------------------------------------
// The Soft tissue preset over the padding-unreadable instance, the review
// pass 2 D1 twin. The two routes' request window is one rule, but the bytes
// are each route's own: the local preset branch draws through
// `display_index`, nearest with ties up, and the remote route draws through
// the Grey preset's 1024-wide ramp, `reference_ramp_index`. Decision D14:
// the claim is the measured divergence, never equality.
// ---------------------------------------------------------------------------

/// The decode route's real grey draw at the Soft tissue preset's pair. The
/// transferred samples are committed into a host-side `ocelli_wasm::Session`
/// as the render worker's session commits them, over the fixture's real ten
/// by fifteen grid, the Grey preset colormap and the preset's own pair,
/// centre 40 and width 400 LINEAR, are applied as the render worker's window
/// and colormap commands, and `Session::draw_committed_mono` runs the route's
/// real draw, whose Grey preset quantizer over a LINEAR window is
/// ocelli-render's `reference_ramp_index`, the 1024-wide ramp. The read takes
/// one grey byte per RGBA device pixel, the u8 position the local route's
/// `Preview.grey` carries over the same grid.
fn committed_preset_grey_bytes(samples: &[u8]) -> Vec<u8> {
    use ocelli_viewport::boundary::{
        COLORMAP_GREY, KIND_SET_COLORMAP, KIND_SET_WINDOW, VOI_FUNCTION_LINEAR,
    };
    use ocelli_viewport::commands::StackViewport;
    use ocelli_wasm::{FrameMeta, Session};

    /// One packed command envelope: kind, the viewport id, the payload
    /// length, the payload.
    fn command(kind: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&7_u16.to_le_bytes());
        let len = u32::try_from(payload.len()).unwrap_or_else(|_| unreachable!("tiny payload"));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn fill(session: &mut Session, bytes: &[u8]) -> u32 {
        let len = u32::try_from(bytes.len()).unwrap_or_else(|_| unreachable!("tiny bytes"));
        let address = session.alloc(len);
        assert_ne!(address, 0, "the slot admits the bytes");
        let ticket = session.bulk_ticket();
        session
            .bulk_mut(address)
            .unwrap_or_else(|| unreachable!("the admitted slot"))
            .copy_from_slice(bytes);
        ticket
    }

    fn apply(session: &mut Session, command: &[u8]) {
        let ticket = fill(session, command);
        assert_ne!(
            session.apply_commands(
                ticket,
                u32::try_from(command.len()).unwrap_or_else(|_| unreachable!("tiny command")),
            ),
            0
        );
    }

    let mut session = Session::new(
        StackViewport::try_identity(7)
            .unwrap_or_else(|error| unreachable!("the fixture viewport: {error:?}")),
    );
    assert_eq!(
        session
            .bind_cpu(10.0, 15.0, 1.0)
            .unwrap_or_else(|error| unreachable!("the ten by fifteen grid binds: {error:?}")),
        [10, 15],
        "device extent equals source extent"
    );
    // The Grey preset colormap, kind 10, payload one byte 0.
    apply(&mut session, &command(KIND_SET_COLORMAP, &[COLORMAP_GREY]));
    // The preset's own window, kind 7, payload 17: centre f64, width f64,
    // the LINEAR function byte.
    let mut window_payload = Vec::new();
    window_payload.extend_from_slice(&40.0_f64.to_le_bytes());
    window_payload.extend_from_slice(&400.0_f64.to_le_bytes());
    window_payload.push(VOI_FUNCTION_LINEAR);
    apply(&mut session, &command(KIND_SET_WINDOW, &window_payload));
    let samples_ticket = fill(&mut session, samples);
    session
        .commit_frame(
            samples_ticket,
            u32::try_from(samples.len()).unwrap_or_else(|_| unreachable!("tiny samples")),
            FrameMeta {
                viewport: 7,
                columns: 10,
                rows: 15,
                generation: 3,
            },
        )
        .unwrap_or_else(|error| unreachable!("the preset commit: {error:?}"));
    let drawn = session
        .draw_committed_mono()
        .unwrap_or_else(|error| unreachable!("the decode route's real draw: {error:?}"));
    assert!(drawn.wrote, "the draw wrote the frame");
    assert_eq!(drawn.extent, [10, 15], "the full grid drew");
    let frame = session.presented_frame();
    assert_eq!(frame.len(), 600, "one hundred and fifty RGBA device pixels");
    frame
        .chunks_exact(4)
        .map(|pixel| {
            *pixel
                .first()
                .unwrap_or_else(|| unreachable!("an RGBA pixel"))
        })
        .collect()
}

/// The Soft tissue preset draws each route's own bytes over the
/// padding-unreadable instance, PS3.3 C.11.2.1.2 LINEAR at the preset's own
/// pair, centre 40 and width 400. The local route's preset branch draws
/// through `display_index`, nearest with ties up, so stored 149, whose
/// display value is ((149 - 39.5) / 399 + 0.5) * 255 = 197.4812, draws
/// 197. The remote route draws the transferred samples through the Grey
/// preset's 1024-wide ramp, `reference_ramp_index`: bin
/// floor(197.4812 / 255 * 1024) = 793, 793 / 1023 * 255 = 197.669, which
/// rounds to 198. The margin to the tie is 0.019, far above f32 error, so
/// the two routes differ by one code at that stored value, and the claim is
/// the measured divergence, never equality: this test pins the measured
/// maximum byte difference and the measured count of differing values over
/// all 150 stored values, measured by running this test.
#[test]
fn a_preset_window_draws_each_route_s_own_bytes_over_the_padding_unreadable_instance() {
    let file = padding_unreadable_instance();
    let preset = window_preset_from_token("soft_tissue")
        .unwrap_or_else(|error| unreachable!("soft_tissue is a preset token: {error:?}"));
    let request = FrameRequest {
        window_preset: Some(preset),
        ..FrameRequest::default()
    };
    let preview = preview_frame(&file, request)
        .unwrap_or_else(|error| unreachable!("the preset drew: {error:?}"));
    assert_eq!(
        preview.auto,
        AutoSource::None,
        "a preset is not an automatic window"
    );
    assert_eq!(
        preview.window_center.to_bits(),
        40.0_f32.to_bits(),
        "the preset's centre 40"
    );
    assert_eq!(
        preview.window_width.to_bits(),
        400.0_f32.to_bits(),
        "the preset's width 400"
    );
    assert_eq!(preview.grey.len(), 150, "one byte per pixel");
    assert_eq!(
        preview.grey.first(),
        Some(&102),
        "stored 0 displays 102.2556, which rounds to 102 on both routes"
    );
    assert_eq!(
        preview.grey.get(64),
        Some(&143),
        "stored 64 displays 143.1579, which rounds to 143 on both routes"
    );
    assert_eq!(
        preview.grey.get(149),
        Some(&197),
        "stored 149 displays 197.4812 and display_index rounds it to 197"
    );

    let route = decoded_remote(&file);
    let drawn = committed_preset_grey_bytes(route.samples());
    assert_eq!(drawn.len(), 150, "one byte per pixel");
    assert_eq!(
        drawn.first(),
        Some(&102),
        "stored 0's ramp bin 410 gives 102.199, which rounds to 102"
    );
    assert_eq!(
        drawn.get(64),
        Some(&143),
        "stored 64's ramp bin 574 gives 143.079, which rounds to 143"
    );
    assert_eq!(
        drawn.get(149),
        Some(&198),
        "stored 149's ramp bin 793 gives 197.669, which rounds to 198"
    );

    let max = preview
        .grey
        .iter()
        .zip(drawn.iter())
        .map(|(local, remote)| u16::from(local.abs_diff(*remote)))
        .max()
        .unwrap_or(0);
    let differing = preview
        .grey
        .iter()
        .zip(drawn.iter())
        .filter(|(local, remote)| local != remote)
        .count();
    // The measured divergence, D14: the largest gap between the two
    // quantizers' bytes over all 150 stored values is one code, and 13 of
    // the 150 values draw one code apart, stored 149 among them, 197 local
    // against 198 remote. Measured by running this test and cross-checked
    // value by value in f32.
    assert_eq!(max, 1, "the measured maximum byte difference");
    assert_eq!(differing, 13, "the measured count of differing values");
}

/// The decode record's `icc_kind` codes, restated in
/// crates/ocelli-wasm/src/remote.rs as the `icc_kinds` constants, pinned
/// code by code against the local classification's kind order,
/// `read_profile`'s IccError match in the folder viewer's own src/colour.rs.
/// The record is written on the decode side and the page names the kind from
/// the code through the order the names are read in, so a code that drifts
/// from that order names the wrong kind on the remote route, and a printer
/// profile would be named device-link. Both tables are read from their
/// sources, so a new kind on either side goes red here too, and the
/// correspondence table spells each constant's kind name the way colour.rs
/// writes it, which a mechanical case transform cannot, Lab PCS.
#[test]
fn the_icc_kind_codes_are_one_to_fifteen_in_the_local_classification_s_order() {
    const KIND_NAMES: [(&str, &str); 15] = [
        ("LOOKUP_TABLE", "lookup-table"),
        ("PRINTER", "printer"),
        ("DEVICE_LINK", "device-link"),
        ("COLOUR_SPACE", "colour-space"),
        ("ABSTRACT", "abstract"),
        ("NAMED_COLOUR", "named-colour"),
        ("UNSUPPORTED_CLASS", "unsupported-class"),
        ("GREYSCALE", "greyscale"),
        ("UNSUPPORTED_COLOUR_SPACE", "unsupported-colour-space"),
        ("LAB_PCS", "Lab PCS"),
        ("UNSUPPORTED_PCS", "unsupported-PCS"),
        ("INCOMPLETE", "incomplete"),
        ("UNSUPPORTED_CURVE", "unsupported-curve"),
        ("MALFORMED", "malformed"),
        ("OVERSIZED", "oversized"),
    ];
    let remote = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/ocelli-wasm/src/remote.rs"),
    )
    .unwrap_or_else(|error| unreachable!("remote.rs is readable: {error:?}"));
    let from = remote
        .find("mod icc_kinds {")
        .unwrap_or_else(|| unreachable!("the icc_kinds module is in remote.rs"));
    let to = remote[from..]
        .find("\n}")
        .map(|at| from + at)
        .unwrap_or_else(|| unreachable!("the icc_kinds module closes"));
    let mut codes: Vec<(&str, u32)> = Vec::new();
    for line in remote[from..to].lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("pub const ") else {
            continue;
        };
        let Some((name, value)) = rest.split_once(": u32 = ") else {
            continue;
        };
        let code = value
            .trim()
            .trim_end_matches(';')
            .parse::<u32>()
            .unwrap_or_else(|error| unreachable!("an icc_kind code: {error}"));
        codes.push((name.trim(), code));
    }
    assert_eq!(codes.len(), 15, "fifteen icc_kind constants");
    for (index, (name, code)) in codes.iter().enumerate() {
        let expected = u32::try_from(index).unwrap_or_else(|_| unreachable!("fifteen kinds")) + 1;
        assert_eq!(
            *code, expected,
            "{name} carries the code its position in colour.rs's order names"
        );
        assert_eq!(
            *name,
            KIND_NAMES
                .get(index)
                .unwrap_or_else(|| unreachable!("fifteen kinds"))
                .0,
            "the constant at code {} is colour.rs's kind",
            index + 1
        );
    }

    let colour = include_str!("../src/colour.rs");
    let from = colour
        .find("let kind = match error {")
        .unwrap_or_else(|| unreachable!("read_profile's kind match is in colour.rs"));
    let to = colour
        .find("(IccStatus::NotApplied(kind), None)")
        .unwrap_or_else(|| unreachable!("read_profile's kind match closes"));
    assert!(to > from, "read_profile's kind match is ordered");
    let names: Vec<&str> = colour[from..to]
        .lines()
        .filter_map(|line| {
            let at = line.find("=> \"")?;
            let rest = &line[at + 4..];
            let end = rest.find('"')?;
            Some(&rest[..end])
        })
        .collect();
    assert_eq!(names.len(), 15, "fifteen kinds in colour.rs's order");
    for (index, name) in names.iter().enumerate() {
        assert_eq!(
            *name,
            KIND_NAMES
                .get(index)
                .unwrap_or_else(|| unreachable!("fifteen kinds"))
                .1,
            "colour.rs's kind at position {}",
            index + 1
        );
    }
}
