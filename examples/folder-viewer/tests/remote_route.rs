//! The remote decode route beside the local preview route. F-202 slice R1's
//! padding row: one padded synthetic instance, both routes, one automatic
//! window, PS3.3 C.7.5.1.1.2 and C.11.2.1.3.2. This tiny fixture exercises
//! the padding attributes, not full IOD conformance. It contains no patient
//! attributes.

use ocelli_folder_viewer::{
    AutoSource, FrameRequest, preview_first_frame, preview_frame, window_preset_from_token,
};
use ocelli_viewport::boundary::{VOI_FUNCTION_LINEAR, VOI_FUNCTION_LINEAR_EXACT};
use ocelli_wasm::remote::{AUTO_WINDOW_INDEX, RANGE_WINDOW_SOURCE, StagedDecode};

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
/// preset case below resolves the Soft tissue preset against this instance.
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
/// rule. The remote route's record falls back to the range window,
/// `window_source` 3, F-300 AC3, and still transfers the samples, so a
/// window the page sends can also draw the frame.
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
    // F-300 AC3. The refused automatic window falls back to the range
    // window over the post-modality values 0 to 149, PS3.3 C.11.1:
    // width = 149 - 0 = 149, centre = 0 + 149 / 2 = 74.5, LINEAR_EXACT.
    assert_eq!(u32_at(facts, 20), 0x4295_0000, "range centre 74.5");
    assert_eq!(u32_at(facts, 24), 0x4315_0000, "range width 149");
    assert_eq!(
        u32_at(facts, 28),
        u32::from(VOI_FUNCTION_LINEAR_EXACT),
        "LINEAR_EXACT"
    );
    assert_eq!(
        u32_at(facts, 36),
        RANGE_WINDOW_SOURCE,
        "the image's own window refused, the range window recorded"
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

/// A request window's draws over the padding-unreadable instance, PS3.3
/// C.11.2.1.2 LINEAR at the requested pair, centre 64 and width 128. The
/// local route's request branch draws through `display_index`, nearest with
/// ties up. The remote route draws the transferred samples through the Grey
/// preset's 1024-wide ramp, `reference_ramp_index`, the same real draw the
/// preset twin runs. The LINEAR bytes at this pair, C.11.2.1.2's
/// y = ((x - (c - 0.5 - (w - 1) / 2)) / (w - 1)) * 255, are hand-computed at
/// three inputs: stored 0 sits on the lower bound and draws 0, stored 64
/// draws 128.503937, which rounds to 129, and stored 149 sits past the
/// upper bound and draws 255. Both quantizers give those three bytes: the
/// ramp's bin for 128.503937 is floor(128.503937 / 255 * 1024) = 516,
/// 516 / 1023 * 255 = 128.622, which rounds to 129 too. The claim is the
/// measured agreement at this window, never a route equality: the test pins
/// the measured maximum byte difference and the measured count of differing
/// values over all 150 stored values, measured by running this test. The
/// ramp branch cannot be seen here: turning `preset_index`'s ramp branch
/// off leaves this twin green, because at centre 64 width 128 every stored
/// value's two quantizer bytes agree, so the twin cannot tell which
/// quantizer drew. The preset twin at centre 40 width 400 carries that
/// guard and goes red under the same mutation.
#[test]
fn a_request_window_draws_measured_equal_bytes_over_the_padding_unreadable_instance() {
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
    assert_eq!(
        preview.grey.first(),
        Some(&0),
        "stored 0 sits on the lower bound"
    );
    assert_eq!(preview.grey.get(64), Some(&129), "stored 64 rounds to 129");
    assert_eq!(
        preview.grey.get(149),
        Some(&255),
        "stored 149 sits past the upper bound"
    );

    let route = decoded_remote(&file);
    let facts = route.facts();
    assert_eq!(
        u32_at(facts, 36),
        RANGE_WINDOW_SOURCE,
        "the record carries the range window, a request window still draws"
    );
    // The transferred samples through the decode route's real draw at the
    // requested pair, the route's own quantizer, never a restated one.
    let drawn = committed_grey_bytes(route.samples(), 64.0, 128.0);
    assert_eq!(drawn.len(), 150, "one byte per pixel");
    assert_eq!(drawn.first(), Some(&0), "stored 0 sits on the lower bound");
    assert_eq!(drawn.get(64), Some(&129), "stored 64 rounds to 129");
    assert_eq!(
        drawn.get(149),
        Some(&255),
        "stored 149 sits past the upper bound"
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
    // The measured agreement at this window, D14: over all 150 stored
    // values the two routes' real draws give the same byte, measured by
    // running this test and cross-checked in the review's own f32
    // recomputation. It is a property of this window, never a route
    // equality: at the Soft tissue preset's centre 40 width 400 the same
    // comparison measures 13 of 150 values one code apart, which the preset
    // twin pins.
    assert_eq!(max, 0, "the measured maximum byte difference");
    assert_eq!(differing, 0, "the measured count of differing values");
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

/// The decode route's real grey draw at the given centre and width pair. The
/// transferred samples are committed into a host-side `ocelli_wasm::Session`
/// as the render worker's session commits them, over the fixture's real ten
/// by fifteen grid, the Grey preset colormap and the given pair are applied
/// as the render worker's window and colormap commands, and
/// `Session::draw_committed_mono` runs the route's real draw, whose Grey
/// preset quantizer over a LINEAR window is ocelli-render's
/// `reference_ramp_index`, the 1024-wide ramp. The read takes one grey byte
/// per RGBA device pixel, the u8 position the local route's `Preview.grey`
/// carries over the same grid.
fn committed_grey_bytes(samples: &[u8], centre: f64, width: f64) -> Vec<u8> {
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
    // The given window, kind 7, payload 17: centre f64, width f64, the
    // LINEAR function byte.
    let mut window_payload = Vec::new();
    window_payload.extend_from_slice(&centre.to_le_bytes());
    window_payload.extend_from_slice(&width.to_le_bytes());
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
    let drawn = committed_grey_bytes(route.samples(), 40.0, 400.0);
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
/// profile would be named device-link. That assignment is a second table,
/// and the driven classification beside this test pins it over the real
/// classifier. Both tables are read from their sources, so a new kind on
/// either side goes red here too, and the
/// correspondence table spells each constant's kind name the way colour.rs
/// writes it, which a mechanical case transform cannot, Lab PCS.
#[test]
fn the_icc_kind_codes_are_one_to_sixteen_in_the_local_classification_s_order() {
    const KIND_NAMES: [(&str, &str); 16] = [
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
        ("UNSUPPORTED_INTENT", "unsupported-rendering-intent"),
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
    assert_eq!(codes.len(), 16, "sixteen icc_kind constants");
    for (index, (name, code)) in codes.iter().enumerate() {
        let expected = u32::try_from(index).unwrap_or_else(|_| unreachable!("sixteen kinds")) + 1;
        assert_eq!(
            *code, expected,
            "{name} carries the code its position in colour.rs's order names"
        );
        assert_eq!(
            *name,
            KIND_NAMES
                .get(index)
                .unwrap_or_else(|| unreachable!("sixteen kinds"))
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
    assert_eq!(names.len(), 16, "sixteen kinds in colour.rs's order");
    for (index, name) in names.iter().enumerate() {
        assert_eq!(
            *name,
            KIND_NAMES
                .get(index)
                .unwrap_or_else(|| unreachable!("sixteen kinds"))
                .1,
            "colour.rs's kind at position {}",
            index + 1
        );
    }
}

/// The stage refusal vocabulary, three copies read from their sources and
/// pinned code by code against the canonical order restated here from
/// `RemoteError::code` in crates/ocelli-wasm/src/remote.rs: the page's
/// `remoteImageRefusalCode` closed list in examples/folder-viewer/src/page.html
/// and the decode worker's `REMOTE_ERROR_CODES` set in
/// examples/folder-viewer/src/decode-worker.js. The page names the code the
/// decode route refused in its stage sentence, so a copy that drops or
/// renames a code silently drops it from the sentence a user reads, and a
/// worker set that admits a foreign string forwards it. The waveform arms
/// are not part of this table: `Waveform(code)` forwards its own code and
/// `waveform-none` travels with the waveform vocabulary the page and the
/// worker keep beside this list. Slice V4, N1, on the ICC kind pin's
/// pattern.
#[test]
fn the_page_refusal_codes_name_the_rust_table_and_the_worker_set() {
    /// The canonical order restated from `RemoteError::code`'s image arms,
    /// PS3.3 C.11 refusals and the route's own disposition codes.
    const CANONICAL: [&str; 13] = [
        "wrong-uid",
        "not-part10",
        "unsupported-syntax",
        "too-large",
        "decode",
        "reconstruction-busy",
        "frame",
        "voi-lut",
        "modality-lut",
        "attribute",
        "staged",
        "not-staged",
        "not-image",
    ];

    let remote = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/ocelli-wasm/src/remote.rs"),
    )
    .unwrap_or_else(|error| unreachable!("remote.rs is readable: {error:?}"));
    let from = remote
        .find("pub const fn code(self) -> &'static str {")
        .unwrap_or_else(|| unreachable!("RemoteError::code is in remote.rs"));
    let to = remote[from..]
        .find("impl From<FramePresentationError> for RemoteError {")
        .map(|at| from + at)
        .unwrap_or_else(|| unreachable!("RemoteError::code's impl closes"));
    let native: Vec<&str> = remote[from..to]
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("Self::")?;
            if rest.starts_with("Waveform") {
                return None;
            }
            let at = rest.find("=> \"")?;
            let code = &rest[at + 4..];
            let end = code.find('"')?;
            Some(&code[..end])
        })
        .collect();
    assert_eq!(native, CANONICAL, "RemoteError::code image arms");

    let worker = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/decode-worker.js"),
    )
    .unwrap_or_else(|error| unreachable!("decode-worker.js is readable: {error:?}"));
    let from = worker
        .find("const REMOTE_ERROR_CODES = new Set([")
        .unwrap_or_else(|| unreachable!("REMOTE_ERROR_CODES is in decode-worker.js"));
    let to = worker[from..]
        .find("]);")
        .map(|at| from + at)
        .unwrap_or_else(|| unreachable!("REMOTE_ERROR_CODES closes"));
    let worker_codes = quoted_strings(&worker[from..to]);
    assert_eq!(worker_codes, native, "the worker set is the native table");

    let page = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/page.html"),
    )
    .unwrap_or_else(|error| unreachable!("page.html is readable: {error:?}"));
    let from = page
        .find("function remoteImageRefusalCode(value) {")
        .unwrap_or_else(|| unreachable!("remoteImageRefusalCode is in page.html"));
    let to = page[from..]
        .find("];")
        .map(|at| from + at)
        .unwrap_or_else(|| unreachable!("remoteImageRefusalCode's list closes"));
    let page_codes = quoted_strings(&page[from..to]);
    // JPEG XL can claim a tracker only during decode. The worker forwards
    // its Busy reply to the page's frame retry path, outside this stage list.
    let stage_codes: Vec<_> = native
        .into_iter()
        .filter(|&code| code != "reconstruction-busy")
        .collect();
    assert_eq!(page_codes, stage_codes, "the page's stage refusal list");
}

/// Every double-quoted span in the slice, in order, so a list written one
/// value per line or several per line reads the same way.
fn quoted_strings(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('"') else {
            break;
        };
        out.push(&rest[..end]);
        rest = &rest[end + 1..];
    }
    out
}

/// The classification the codes name, driven. The kind code the decode
/// record carries for a present and refused profile comes from
/// `icc_kind_of`'s match over the parse error and the profile bytes, the
/// arms the constant pin above cannot reach. Each fixture is a minimal
/// profile built here in the shape crates/ocelli-pixel/tests/icc.rs builds
/// its ICC.1:2022 fixtures: the header of 7.2 Table 17, the declared size of
/// 7.2.2 the exact profile size, the acsp file signature of 7.2.9 at 36, the
/// device classes of Table 18 at 12, the device space of Table 19 at 16, the
/// PCS of 7.2.7 at 20, and the tag count and table of 7.3.1 at 128 and 132,
/// every multi-byte value big-endian. Each profile is embedded in
/// `(0028,2000)` of an RGB instance, PS3.3 C.7.6.3.1.6, and the decode
/// route's record carries the kind of the profile it refused, column 44 the
/// present-and-refused form 2 and column 48 the kind. The expected code is
/// each kind's position in the order above, one-based, so a swapped pair of
/// assignment arms, printer named device-link or the reverse, goes red here.
#[test]
fn a_refused_profile_carries_the_kind_its_classification_arm_names() {
    /// One minimal ICC.1:2022 profile: the 128-byte header over the given
    /// class, space and PCS triples, the tag count, then the tag table of
    /// 12-byte entries and each tag's payload, 7.3.1's layout, each tag
    /// padded to a multiple of four as every ICC.1 tag is. The declared
    /// size field is patched to the exact profile size, 7.2.2.
    fn icc_profile(
        class: &[u8; 4],
        space: &[u8; 4],
        pcs: &[u8; 4],
        tags: &[(&[u8; 4], &[u8])],
    ) -> Vec<u8> {
        let table_at = 132;
        let payloads_at = table_at + tags.len() * 12;
        let payload_bytes: usize = tags.iter().map(|(_, payload)| payload.len()).sum();
        let mut out = vec![0_u8; payloads_at + payload_bytes];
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
        let count = u32::try_from(tags.len()).unwrap_or(u32::MAX);
        out.get_mut(128..132)
            .unwrap_or_default()
            .copy_from_slice(&count.to_be_bytes());
        let mut payload_at = payloads_at;
        for (index, (signature, payload)) in tags.iter().enumerate() {
            let at = table_at + index * 12;
            out.get_mut(at..at + 4)
                .unwrap_or_default()
                .copy_from_slice(*signature);
            let offset = u32::try_from(payload_at).unwrap_or(u32::MAX);
            out.get_mut(at + 4..at + 8)
                .unwrap_or_default()
                .copy_from_slice(&offset.to_be_bytes());
            let size = u32::try_from(payload.len()).unwrap_or(u32::MAX);
            out.get_mut(at + 8..at + 12)
                .unwrap_or_default()
                .copy_from_slice(&size.to_be_bytes());
            out.get_mut(payload_at..payload_at + payload.len())
                .unwrap_or_default()
                .copy_from_slice(payload);
            // Every ICC.1 tag is padded to a four-byte boundary, so the
            // next tag's offset stays aligned.
            payload_at += payload.len().next_multiple_of(4);
        }
        let size = u32::try_from(out.len()).unwrap_or(u32::MAX);
        out.get_mut(0..4)
            .unwrap_or_default()
            .copy_from_slice(&size.to_be_bytes());
        out
    }

    /// One `XYZType` colourant, 10.31 Table 85: the type signature, four
    /// reserved bytes, the XYZNumber triple. The triples are never applied,
    /// the profiles here are refused, so zero colourants decode and refuse.
    fn xyz_type() -> Vec<u8> {
        let mut out = vec![0_u8; 20];
        out.get_mut(0..4)
            .unwrap_or_default()
            .copy_from_slice(b"XYZ ");
        out
    }

    /// One `para` curveType of an unsupported function type, 10.18 Table 67:
    /// the type signature, four reserved bytes, the function type at 8.
    /// Function type 9 is outside Table 68's types 0 to 4.
    fn para_type_9() -> Vec<u8> {
        let mut out = vec![0_u8; 12];
        out.get_mut(0..4)
            .unwrap_or_default()
            .copy_from_slice(b"para");
        out.get_mut(8..10)
            .unwrap_or_default()
            .copy_from_slice(&9_u16.to_be_bytes());
        out
    }

    /// The decode record's ICC columns for one profile embedded in an RGB
    /// instance: 2, the present-and-refused form, and the kind code.
    fn refused_kind(profile: &[u8]) -> u32 {
        let file = rgb_instance(Some(profile));
        let route = decoded_remote_of(&file, 60);
        let facts = route.facts();
        assert_eq!(
            u32_at(facts, 44),
            2,
            "the profile is present and refused, whatever its kind"
        );
        u32_at(facts, 48)
    }

    // The class arms, ICC.1:2022 Table 18. The subset supports display and
    // input classes only, so every other class is refused with
    // `UnsupportedClass`, and the header bytes at 12 name the arm.
    let cases: [(&[u8; 4], &str, u32); 7] = [
        (b"prtr", "printer class", 2),
        (b"link", "device-link class", 3),
        (b"spac", "colour-space class", 4),
        (b"abst", "abstract class", 5),
        (b"nmcl", "named-colour class", 6),
        // Outside Table 18's seven classes, the arm without a name.
        (b"nktn", "no named class", 7),
        // The display class is supported, so the refusal comes later, from
        // the A2B0 tag a lookup-table profile carries.
        (b"mntr", "lookup-table class", 1),
    ];
    for (class, name, expected) in cases {
        let profile = if *class == *b"mntr" {
            // A lookup-table profile is named after the tag table is read
            // and bounds-checked but before any tag payload is read, so the
            // table needs one in-bounds A2B0 entry and no payload.
            icc_profile(class, b"RGB ", b"XYZ ", &[(b"A2B0", &[])])
        } else {
            icc_profile(class, b"RGB ", b"XYZ ", &[])
        };
        assert_eq!(refused_kind(&profile), expected, "{name}");
    }

    // The device-space arms, Table 19. The display class is supported, the
    // device side must be RGB, and the space bytes at 16 name the arm.
    for (space, name, expected) in [
        (b"GRAY", "greyscale space", 8_u32),
        (b"CMYK", "unsupported space", 9),
    ] {
        let profile = icc_profile(b"mntr", space, b"XYZ ", &[]);
        assert_eq!(refused_kind(&profile), expected, "{name}");
    }

    // The PCS arms, 7.2.7. The XYZ PCS is the subset's only PCS, and the
    // bytes at 20 name the arm.
    for (pcs, name, expected) in [
        (b"Lab ", "Lab PCS", 10_u32),
        (b"Luv ", "unsupported PCS", 11),
    ] {
        let profile = icc_profile(b"mntr", b"RGB ", pcs, &[]);
        assert_eq!(refused_kind(&profile), expected, "{name}");
    }

    // A supported class, space and PCS with an empty tag table reads no
    // required tag, the missing-tag arm.
    let profile = icc_profile(b"mntr", b"RGB ", b"XYZ ", &[]);
    assert_eq!(refused_kind(&profile), 12, "missing-tag profile");

    // The six required tags of a matrix/TRC profile, the colourants valid
    // and every TRC a para curve of the unsupported function type 9, the
    // unsupported-curve arm.
    let profile = icc_profile(
        b"mntr",
        b"RGB ",
        b"XYZ ",
        &[
            (b"rXYZ", &xyz_type()),
            (b"gXYZ", &xyz_type()),
            (b"bXYZ", &xyz_type()),
            (b"rTRC", &para_type_9()),
            (b"gTRC", &para_type_9()),
            (b"bTRC", &para_type_9()),
        ],
    );
    assert_eq!(refused_kind(&profile), 13, "unsupported-curve profile");

    // A declared size that is not the exact profile size, 7.2.2, the
    // malformed arm. Four zero bytes past the header break the match.
    let mut profile = icc_profile(b"mntr", b"RGB ", b"XYZ ", &[]);
    profile.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(refused_kind(&profile), 14, "malformed profile");

    // A profile larger than the parser's 16,384-byte bound, named for what
    // it is after the header and tag table read, the oversized arm.
    let mut profile = icc_profile(b"mntr", b"RGB ", b"XYZ ", &[]);
    profile.resize(16_400, 0);
    let size = u32::try_from(profile.len()).unwrap_or(u32::MAX);
    profile
        .get_mut(0..4)
        .unwrap_or_default()
        .copy_from_slice(&size.to_be_bytes());
    assert_eq!(refused_kind(&profile), 15, "oversized profile");

    let mut profile = icc_profile(b"scnr", b"RGB ", b"XYZ ", &[]);
    profile
        .get_mut(64..68)
        .unwrap_or_default()
        .copy_from_slice(&3_u32.to_be_bytes());
    assert_eq!(refused_kind(&profile), 16, "absolute rendering intent");
}

// ---------------------------------------------------------------------------
// F-202 slice V1. The drawn-byte halves of AC1, AC2, AC18 and AC20. The
// decode route's transferred samples are committed into a host-side render
// session and drawn through the session's real committed mono draw, the
// pattern of the colour and mask cross-route cases above. The record halves
// of AC1, AC2, AC17 and AC20 and the D1 refusal pins live in
// crates/ocelli-wasm/tests/remote_independent.rs.
// ---------------------------------------------------------------------------

/// One packed command envelope: kind, the viewport id, the payload length,
/// the payload.
fn command(kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&7_u16.to_le_bytes());
    let len = u32::try_from(payload.len()).unwrap_or_else(|_| unreachable!("tiny payload"));
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// The decode route's transferred f32 samples, drawn once through the
/// session's stage 2: the Grey colormap, one window command carrying the
/// record's pair and function byte, and an optional invert command, then
/// the real committed mono draw over a device grid equal to the source
/// extent. The returned session keeps its viewport, so a caller can read
/// the presentation and camera the draw ran through.
fn committed_mono_session(
    samples: &[u8],
    columns: u32,
    rows: u32,
    window: (f64, f64, u8),
    invert: Option<bool>,
) -> ocelli_wasm::Session {
    use ocelli_viewport::boundary::{
        COLORMAP_GREY, KIND_SET_COLORMAP, KIND_SET_INVERT, KIND_SET_WINDOW,
    };
    use ocelli_viewport::commands::StackViewport;
    use ocelli_wasm::{FrameMeta, Session};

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
            .bind_cpu(f64::from(columns), f64::from(rows), 1.0)
            .unwrap_or_else(|error| unreachable!("the grid binds: {error:?}")),
        [columns, rows],
        "device extent equals source extent"
    );
    let colormap = command(KIND_SET_COLORMAP, &[COLORMAP_GREY]);
    let colormap_ticket = fill(&mut session, &colormap);
    assert_ne!(
        session.apply_commands(
            colormap_ticket,
            u32::try_from(colormap.len()).unwrap_or_else(|_| unreachable!("tiny command")),
        ),
        0
    );
    // The window command, kind 7, payload 17: centre f64, width f64, the
    // function byte.
    let mut window_payload = Vec::new();
    window_payload.extend_from_slice(&window.0.to_le_bytes());
    window_payload.extend_from_slice(&window.1.to_le_bytes());
    window_payload.push(window.2);
    let window_command = command(KIND_SET_WINDOW, &window_payload);
    let window_ticket = fill(&mut session, &window_command);
    assert_ne!(
        session.apply_commands(
            window_ticket,
            u32::try_from(window_command.len()).unwrap_or_else(|_| unreachable!("tiny command")),
        ),
        0
    );
    if let Some(inverted) = invert {
        let invert_command = command(KIND_SET_INVERT, &[u8::from(inverted)]);
        let invert_ticket = fill(&mut session, &invert_command);
        assert_ne!(
            session.apply_commands(
                invert_ticket,
                u32::try_from(invert_command.len())
                    .unwrap_or_else(|_| unreachable!("tiny command")),
            ),
            0
        );
    }
    let len = u32::try_from(samples.len()).unwrap_or_else(|_| unreachable!("tiny samples"));
    let samples_ticket = fill(&mut session, samples);
    session
        .commit_frame(
            samples_ticket,
            len,
            FrameMeta {
                viewport: 7,
                columns,
                rows,
                generation: 3,
            },
        )
        .unwrap_or_else(|error| unreachable!("the mono commit: {error:?}"));
    let drawn = session
        .draw_committed_mono()
        .unwrap_or_else(|error| unreachable!("the decode route's real draw: {error:?}"));
    assert!(drawn.wrote, "the draw wrote the frame");
    assert_eq!(drawn.extent, [columns, rows], "the full grid drew");
    let frame = session.presented_frame();
    assert_eq!(
        frame.len(),
        usize::try_from(columns * rows).unwrap_or_else(|_| unreachable!("tiny grid")) * 4,
        "one RGBA device pixel per grid cell"
    );
    session
}

/// The first byte of each RGBA device pixel the session drew, one per grid
/// cell.
fn committed_mono_bytes(
    samples: &[u8],
    columns: u32,
    rows: u32,
    window: (f64, f64, u8),
    invert: Option<bool>,
) -> Vec<u8> {
    let session = committed_mono_session(samples, columns, rows, window, invert);
    session
        .presented_frame()
        .chunks_exact(4)
        .map(|pixel| {
            *pixel
                .first()
                .unwrap_or_else(|| unreachable!("an RGBA pixel"))
        })
        .collect()
}

/// The 4 by 1 signed monochrome body the AC1 and AC20 rows share, HLD 18.2
/// and 18.3, PS3.3 C.11.1 and C.11.2.1.2, the same shape the record-side
/// fixture in remote_independent.rs builds. `photometric` picks
/// MONOCHROME2 for AC1 and MONOCHROME1 for AC20, and `function` names the
/// VOI LUT Function element when the fixture carries one.
fn windowed_monochrome_instance(photometric: &str, function: Option<&str>) -> Vec<u8> {
    let stored = [-160_i16, -60, 40, 240]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    let mut dataset = vec![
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
    ];
    if let Some(function) = function {
        dataset.push(text(0x28, 0x1056, "CS", function));
    }
    dataset.push(el(0x7fe0, 0x10, "OW", stored));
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
    file.extend(dataset.concat());
    file
}

/// The record's `window_fn` code as the boundary's function byte, the
/// conversion the page's settle batch performs when it sends the record's
/// window.
fn function_byte(record: &[u8]) -> u8 {
    match u32_at(record, 28) {
        1 => VOI_FUNCTION_LINEAR_EXACT,
        _ => VOI_FUNCTION_LINEAR,
    }
}

/// AC1's drawn half. The decode route's four transferred modality samples
/// over HLD 18.3's rows, drawn once through the session's stage 2 at the
/// record's own window, read 0, 64, 128, 255, PS3.3 C.11.2.1.2.1. The
/// hand derivation is in the record-side test's comment: displays 0.000,
/// 63.910, 127.819, 255.000, and the 1024-wide ramp bins 63.9098 at
/// floor(0.25062657 * 1024) = 256, so 256 / 1023 * 255 = 63.812 rounds to
/// 64, and 127.8196 at floor(0.50125313 * 1024) = 513, so 513 / 1023 *
/// 255 = 127.874 rounds to 128. A window drawn without the record's
/// function byte, or a second window application beside the session's,
/// lands elsewhere at these positions.
#[test]
fn a_stored_linear_window_draws_the_four_linear_rows() {
    let file = windowed_monochrome_instance("MONOCHROME2", None);
    let route = decoded_remote_of(&file, 16);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(u32_at(facts, 32), 0, "MONOCHROME2 is not inverted");
    assert_eq!(route.parse_count(), 1);
    let drawn = committed_mono_bytes(
        route.samples(),
        4,
        1,
        (40.0, 400.0, function_byte(facts)),
        None,
    );
    assert_eq!(drawn, [0, 64, 128, 255], "the four LINEAR rows");
}

/// AC2's drawn half. The decode route's two transferred modality samples,
/// 40 and 80 through the slope 2 rescale, drawn once through the session's
/// stage 2 at centre 40, width 400, LINEAR, read 128 and 153, PS3.3
/// C.11.1 and C.11.2.1.2.1. Hand-computed: ((80 - 39.5) / 399 + 0.5)
/// times 255 = 153.383, binned at floor(0.60150376 times 1024) = 615, so
/// 615 / 1023 times 255 = 153.299 rounds to 153, and ((40 - 39.5) / 399 +
/// 0.5) times 255 = 127.819 draws 128. Skipping the rescale draws 115 and
/// 128, a slope of 0.5 draws 109 and 115, and an inverted slope draws 77
/// and 51, each distinct at the same positions, and each already rejected
/// by the record-side sample assertion in remote_independent.rs.
#[test]
fn a_slope_of_two_draws_128_and_153() {
    let stored = [20_u16, 40]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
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
    );
    let route = decoded_remote_of(&file, 8);
    let facts = route.facts();
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR");
    assert_eq!(route.parse_count(), 1);
    let drawn = committed_mono_bytes(
        route.samples(),
        2,
        1,
        (40.0, 400.0, function_byte(facts)),
        None,
    );
    assert_eq!(drawn, [128, 153], "the slope-2 pair");
}

/// AC18. A file window naming VOI LUT Function LINEAR_EXACT draws through
/// the session's stage 2 with that function, PS3.3 C.11.2.1.2.1 and
/// C.11.2.1.3.2. The inputs are HLD 18.3's four rows plus 140, and the
/// drawn bytes are 0, 64, 128, 255, 191. LINEAR_EXACT at centre 40, width
/// 400 spans c - w/2 = -160 to c + w/2 = 240, hand-computed: y = ((x +
/// 160) / 400) * 255 gives 0.000, 63.750, 127.500, 255.000 and 191.250.
/// The ramp bins 63.75 at 256, so 64, 127.5 at 512, so 512 / 1023 * 255 =
/// 127.625 rounds to 128, and 191.25 at floor(0.75 * 1024) = 768, so 768
/// / 1023 * 255 = 191.437 rounds to 191. The input 140 separates the two
/// linear functions through the ramp: 18.2's LINEAR displays
/// ((140 - 39.5) / 399 + 0.5) * 255 = 191.729 and draws 192, LINEAR_EXACT
/// displays 191.250 and draws 191. A window sent without the function
/// byte draws the LINEAR bytes, 192 at input 140.
///
/// The display values are read through the session's own presentation,
/// the one the drawn bytes came from: the record's function byte names
/// the session's VoiFunction through the page's settle batch, so the
/// chain the bytes were drawn with is the chain these assertions read.
/// LINEAR_EXACT displays exactly 127.500 at the centre, against LINEAR's
/// 127.819, and exactly 191.250 at the input 140 row, the value the
/// drawn byte alone cannot separate from a near-miss shape. A second
/// application of the function decode side would leave the samples as
/// display values and both of these and the record-side sample assertion
/// would read them. The samples stay the decode route's transferred
/// values, so the display value is the session's shape over the route's
/// samples. The LINEAR number at the end is the decoy's own shape, built
/// for the comparison: it is what a window sent without the function
/// byte would leave the session at, not this session's state.
#[test]
fn a_linear_exact_window_draws_191_at_140_and_displays_127_500_at_the_centre() {
    use ocelli_core::Stored;
    use ocelli_pixel::{
        LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
        VoiFunction, VoiTransform,
    };
    use ocelli_render::CpuRaster;
    use ocelli_viewport::presentation::{Colormap, Presentation};

    let stored = [-160_i16, -60, 40, 240, 140]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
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
            us(0x11, 5),
            us(0x100, 16),
            us(0x101, 16),
            us(0x102, 15),
            us(0x103, 1),
            text(0x28, 0x1050, "DS", "40"),
            text(0x28, 0x1051, "DS", "400"),
            text(0x28, 0x1052, "DS", "0"),
            text(0x28, 0x1053, "DS", "1"),
            text(0x28, 0x1056, "CS", "LINEAR_EXACT"),
            el(0x7fe0, 0x10, "OW", stored),
        ]
        .concat(),
    );
    let route = decoded_remote_of(&file, 20);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(route.parse_count(), 1);
    // The session's stage 2 draw with the record's own function byte, the
    // session kept so the display half reads the presentation it drew
    // through.
    let session = committed_mono_session(
        route.samples(),
        5,
        1,
        (40.0, 400.0, function_byte(facts)),
        None,
    );
    let drawn: Vec<u8> = session
        .presented_frame()
        .chunks_exact(4)
        .map(|pixel| {
            *pixel
                .first()
                .unwrap_or_else(|| unreachable!("an RGBA pixel"))
        })
        .collect();
    assert_eq!(drawn, [0, 64, 128, 255, 191], "the LINEAR_EXACT rows");
    // The display value at the centre, through the raster's display_at
    // route over the session's own presentation and camera. The samples
    // are the decode route's transferred modality values, so a second
    // application decode side is already excluded.
    let samples: Vec<Stored> = route
        .samples()
        .chunks_exact(4)
        .map(|slot| {
            let mut bytes = [0_u8; 4];
            bytes.copy_from_slice(slot);
            Stored(f32::from_le_bytes(bytes))
        })
        .collect();
    let raster = CpuRaster::open(5.0, 1.0, 1.0)
        .unwrap_or_else(|error| unreachable!("the raster opens: {error:?}"));
    // The session's own chain is read below, never a second chain built in
    // the test. The record's function code is pinned once, above.
    let session_presentation = session.viewport().presentation();
    let session_view = session.viewport().view();
    // LINEAR_EXACT at the centre displays exactly 127.500.
    let exact = raster
        .display_at(
            session_view,
            session_presentation,
            &samples,
            [5, 1],
            [5, 1],
            [2, 0],
        )
        .unwrap_or_else(|error| unreachable!("display_at was asserted ok: {error:?}"));
    assert_eq!(
        exact.map(f32::to_bits),
        Some(127.5_f32.to_bits()),
        "LINEAR_EXACT displays 127.500 at the centre"
    );
    // And at the input 140 row it displays exactly 191.250, the value the
    // 1024-wide ramp bins to 191 while LINEAR's 191.729 bins to 192. The
    // exact bits pin the function's own half, which the drawn bytes alone
    // cannot at these inputs.
    let at_140 = raster
        .display_at(
            session_view,
            session_presentation,
            &samples,
            [5, 1],
            [5, 1],
            [4, 0],
        )
        .unwrap_or_else(|error| unreachable!("display_at was asserted ok: {error:?}"));
    assert_eq!(
        at_140.map(f32::to_bits),
        Some(191.25_f32.to_bits()),
        "LINEAR_EXACT displays 191.250 at the input 140 row"
    );
    // LINEAR at the same sample displays 127.819, the number a window
    // sent without the function byte would leave the session at. This is
    // the decoy's own shape, built for the comparison.
    let voi = |function| {
        VoiTransform::new(None, &[40.0], &[400.0], 0, function, 0.0, 255.0)
            .unwrap_or_else(|error| unreachable!("the window is in domain: {error:?}"))
    };
    let linear_presentation = Presentation::new(
        LutChain::new(
            ModalityTransform::new(None, Some(1.0), Some(0.0))
                .unwrap_or_else(|error| unreachable!("the rescale: {error:?}")),
            voi(VoiFunction::Linear),
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        )
        .unwrap_or_else(|error| unreachable!("the chain composes: {error:?}")),
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let linear = raster
        .display_at(
            session_view,
            &linear_presentation,
            &samples,
            [5, 1],
            [5, 1],
            [2, 0],
        )
        .unwrap_or_else(|error| unreachable!("display_at was asserted ok: {error:?}"));
    match linear {
        Some(value) => assert!(
            (value - 127.819_55).abs() < 0.001,
            "LINEAR displays 127.819 at the centre, got {value}"
        ),
        None => unreachable!("the sample is inside the image"),
    }
}

/// AC20's drawn half. The record's `invert` is 1 and the toggle states
/// resolve through the session's own SetInvert resolution: toggle-on
/// draws 255, 191, 127, 0 at AC1's inputs and toggle-off draws 0, 64,
/// 128, 255, one inverse in the chain each time, PS3.3 C.11.6 and
/// C.7.6.3.1.2. The hand derivation is in the record-side test's comment:
/// the inverse of the LINEAR displays is 255.000, 191.090, 127.181,
/// 0.000, and the ramp's inverted reading of 191.090 bins
/// floor(0.25062657 * 1024) = 256 with the sample 1 - 256 / 1023, so
/// 767 / 1023 * 255 = 191.188 rounds to 191, and of 127.181 bins 513 with
/// the sample 1 - 513 / 1023, so 510 / 1023 * 255 = 127.126 rounds to
/// 127. A decode-side manual inversion beside the chain's stage would
/// double-invert on toggle and leave both states the same shape.
#[test]
fn a_monochrome1_record_inverts_and_the_toggle_draws_both_shapes() {
    let file = windowed_monochrome_instance("MONOCHROME1", None);
    let route = decoded_remote_of(&file, 16);
    let facts = route.facts();
    assert_eq!(facts.len(), 76);
    assert_eq!(u32_at(facts, 28), 0, "window_fn LINEAR");
    assert_eq!(u32_at(facts, 32), 1, "MONOCHROME1 inverts");
    assert_eq!(u32_at(facts, 36), 0, "window_source file pair");
    assert_eq!(route.parse_count(), 1);
    // Toggle-on, the file's own shape, the initial draw's bytes.
    let inverted = committed_mono_bytes(
        route.samples(),
        4,
        1,
        (40.0, 400.0, VOI_FUNCTION_LINEAR),
        Some(true),
    );
    assert_eq!(inverted, [255, 191, 127, 0], "toggle-on");
    // Toggle-off, the user's explicit identity, one inverse fewer.
    let identity = committed_mono_bytes(
        route.samples(),
        4,
        1,
        (40.0, 400.0, VOI_FUNCTION_LINEAR),
        Some(false),
    );
    assert_eq!(identity, [0, 64, 128, 255], "toggle-off");
}
