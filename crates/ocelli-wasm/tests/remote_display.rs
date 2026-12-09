//! The remote route's interpolation controls, F-246 slice B, through the
//! public Session API. The display fixtures are the plan's hand-computed
//! rows: PS3.3 C.11.2.1.3.2's identity window for AC1 and AC2, and the lead
//! amendment's replaced fixture under PS3.3 C.11.2.1.2's LINEAR
//! re-definition. The cross-route rows compare the remote draw's byte with
//! a test-local restatement of the native consumer's quantizer rule,
//! `blend_points` once and `display_index` once, over the same synthetic
//! samples. The folder viewer's display path pins its own byte for that
//! fixture independently, so the cross-route equality holds through the two
//! hand-computed rows.
#![cfg(feature = "render-worker")]
use ocelli_core::Stored;
use ocelli_render::{blend_points, display_index};
use ocelli_viewport::boundary::{
    KIND_FIT, KIND_SET_WINDOW, VOI_FUNCTION_LINEAR, VOI_FUNCTION_LINEAR_EXACT,
};
use ocelli_viewport::commands::StackViewport;
use ocelli_viewport::presentation::Presentation;
use ocelli_wasm::{FrameMeta, Session};
type TestResult = Result<(), String>;

fn session() -> Result<Session, String> {
    Ok(Session::new(
        StackViewport::try_identity(7).map_err(|_| "identity viewport".to_owned())?,
    ))
}

fn slot(session: &mut Session, bytes: &[u8]) -> Result<u32, String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "fixture length".to_owned())?;
    let address = session.alloc(len);
    assert_ne!(address, 0, "small synthetic slot");
    let ticket = session.bulk_ticket();
    assert_ne!(ticket, 0);
    session
        .bulk_mut(address)
        .ok_or_else(|| "fixture slot".to_owned())?
        .copy_from_slice(bytes);
    Ok(ticket)
}

/// Apply one packed command for the session's viewport id 7.
fn apply(session: &mut Session, kind: u16, payload: &[u8]) -> Result<(), String> {
    let mut command = Vec::new();
    command.extend(kind.to_le_bytes());
    command.extend(7_u16.to_le_bytes());
    let len = u32::try_from(payload.len()).map_err(|_| "payload length".to_owned())?;
    command.extend(len.to_le_bytes());
    command.extend(payload);
    let ticket = slot(session, &command)?;
    let applied = session.apply_commands(ticket, u32::try_from(command.len()).unwrap_or(0));
    if applied != 1 {
        return Err("the command batch was refused".to_owned());
    }
    Ok(())
}

fn fit_payload(width: f64, height: f64, columns: u32, rows: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(width.to_le_bytes());
    out.extend(height.to_le_bytes());
    out.extend(columns.to_le_bytes());
    out.extend(rows.to_le_bytes());
    out
}

fn window_payload(center: f64, width: f64, function: u8) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(center.to_le_bytes());
    out.extend(width.to_le_bytes());
    out.push(function);
    out
}

fn samples(values: &[f32]) -> Vec<Stored> {
    values.iter().copied().map(Stored).collect()
}

/// Draw one settled frame and return its first pixel's RGBA.
fn first_pixel(
    session: &mut Session,
    stored: &[Stored],
    source: [u32; 2],
    target: [u32; 2],
) -> Result<[u8; 4], String> {
    let generation = session.viewport().generation();
    let drawn = session
        .draw_cpu_mono(
            stored,
            source,
            target,
            ocelli_render::RasterQuality::Settled { generation },
        )
        .map_err(|error| format!("the draw was refused: {error:?}"))?;
    assert!(drawn.wrote, "the settled draw wrote the frame");
    let frame = session.cpu_frame();
    let bytes = frame
        .get(..4)
        .ok_or_else(|| "the drawn frame is too short".to_owned())?;
    let pixel = [
        *bytes.first().unwrap_or(&0),
        *bytes.get(1).unwrap_or(&0),
        *bytes.get(2).unwrap_or(&0),
        *bytes.get(3).unwrap_or(&0),
    ];
    Ok(pixel)
}

/// A test-local restatement of the native consumer's quantizer rule for one
/// centre-origin coordinate: the chain's own display floats blended once
/// through `blend_points` and quantized once through `display_index`. This
/// is not the native consumer itself. The folder viewer's display path pins
/// its own byte for the replaced fixture independently, at
/// `examples/folder-viewer/src/display.rs`'s window-before-blend row, so the
/// cross-route equality holds through the two hand-computed rows rather than
/// through a dependency on that binary crate.
fn native_rule_byte(
    presentation: &Presentation,
    stored: &[Stored],
    width: u32,
    x: f32,
    y: f32,
) -> Result<u8, String> {
    let chain = presentation.chain();
    let height = u32::try_from(stored.len() / usize::try_from(width).unwrap_or(1)).unwrap_or(0);
    let blended = blend_points(width, height, x, y, |column, row| {
        let row_index = usize::try_from(row).unwrap_or(usize::MAX);
        let column_index = usize::try_from(column).unwrap_or(usize::MAX);
        let index = row_index
            .checked_mul(usize::try_from(width).unwrap_or(1))
            .and_then(|offset| offset.checked_add(column_index))?;
        stored.get(index).map(|sample| chain.apply(*sample).0)
    })
    .map_err(|error| format!("the native blend was refused: {error:?}"))?;
    Ok(u8::try_from(display_index(blended, 255)).unwrap_or(0))
}

#[test]
fn the_setter_refuses_before_it_changes_and_the_valid_retry_commits() -> TestResult {
    // AC3's actual wasm half. An unknown mode is refused, leaves the nearest
    // mode and every drawn byte in place, and a later valid trial still
    // commits. PS3.3 C.11.2.1.3.2's identity window: the centre of a 2x2
    // source drawn at 1x1 reads 255 nearest and 139 linear.
    let mut session = session()?;
    assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(1.0, 1.0, 2, 2))?;
    apply(
        &mut session,
        KIND_SET_WINDOW,
        &window_payload(127.5, 255.0, VOI_FUNCTION_LINEAR_EXACT),
    )?;
    let stored = samples(&[0.0, 100.0, 200.0, 255.0]);

    assert!(matches!(
        session.set_interpolation(2),
        Err(ocelli_render::RasterError::Unavailable)
    ));
    assert_eq!(
        first_pixel(&mut session, &stored, [2, 2], [1, 1])?,
        [255, 255, 255, 255],
        "the refused trial preserved the nearest mode"
    );
    // Validation runs on every call, settled or not.
    assert!(matches!(
        session.set_interpolation(2),
        Err(ocelli_render::RasterError::Unavailable)
    ));

    session
        .set_interpolation(1)
        .map_err(|_| "the linear trial was refused")?;
    assert_eq!(
        first_pixel(&mut session, &stored, [2, 2], [1, 1])?,
        [139, 139, 139, 255],
        "the valid retry after the refusal committed linear"
    );

    session
        .set_interpolation(0)
        .map_err(|_| "the nearest trial was refused")?;
    assert_eq!(
        first_pixel(&mut session, &stored, [2, 2], [1, 1])?,
        [255, 255, 255, 255],
    );
    // An identical repeat invalidates nothing, so the settled draw is idle.
    session
        .set_interpolation(0)
        .map_err(|_| "the identical repeat was refused")?;
    let generation = session.viewport().generation();
    let idle = session
        .draw_cpu_mono(
            &stored,
            [2, 2],
            [1, 1],
            ocelli_render::RasterQuality::Settled { generation },
        )
        .map_err(|_| "the idle draw was refused")?;
    assert!(
        !idle.wrote,
        "an identical repeat must not invalidate the settled frame"
    );
    Ok(())
}

#[test]
fn the_remote_draw_matches_the_native_rule_byte_on_the_replaced_fixture() -> TestResult {
    // The lead amendment's replaced fixture, through the remote route, and
    // the cross-route row: the same synthetic instance through the remote
    // draw and through a test-local restatement of the native consumer's
    // quantizer rule, not through the native consumer itself. The folder
    // viewer's display path pins its own 120 for this fixture independently,
    // so the two hand-computed rows carry the cross-route equality.
    // PS3.3 C.11.2.1.2's LINEAR re-definition turns centre 2.75 width 4 into
    // c' = 2.25 and w' = 3, so stored 0, 3, 2 and 4 read 0, 191.25, 106.25
    // and 255. At target 4x4 pixel (1, 2) the AC2 weights blend the chain
    // floats once to 3825/32 = 119.53125: the remote ramp reads bin 480 and
    // byte 120, the native single round reads floor(120.03125) = 120, and
    // both wrong orders (corners first 119, stored first 112) are refused by
    // the row. Nearest reads the single stored 2, byte 106.
    let mut session = session()?;
    assert!(session.bind_cpu(4.0, 4.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(4.0, 4.0, 2, 2))?;
    apply(
        &mut session,
        KIND_SET_WINDOW,
        &window_payload(2.75, 4.0, VOI_FUNCTION_LINEAR),
    )?;
    let stored = samples(&[0.0, 3.0, 2.0, 4.0]);
    let presentation = session.viewport().presentation().clone();

    session
        .set_interpolation(1)
        .map_err(|_| "the linear trial was refused")?;
    let remote = first_pixel_at(&mut session, &stored, [2, 2], [4, 4], 2 * 4 + 1)?;
    assert_eq!(remote, [120, 120, 120, 255], "the amendment's ramp byte");
    let native = native_rule_byte(&presentation, &stored, 2, 0.25, 0.75)?;
    assert_eq!(
        u32::from(remote[0]),
        u32::from(native),
        "the cross-route row"
    );
    assert_eq!(native, 120, "the native rule's own hand-computed byte");

    session
        .set_interpolation(0)
        .map_err(|_| "the nearest trial was refused")?;
    let nearest = first_pixel_at(&mut session, &stored, [2, 2], [4, 4], 2 * 4 + 1)?;
    assert_eq!(
        nearest,
        [106, 106, 106, 255],
        "the amendment's nearest byte"
    );
    Ok(())
}

fn first_pixel_at(
    session: &mut Session,
    stored: &[Stored],
    source: [u32; 2],
    target: [u32; 2],
    index: usize,
) -> Result<[u8; 4], String> {
    let generation = session.viewport().generation();
    let drawn = session
        .draw_cpu_mono(
            stored,
            source,
            target,
            ocelli_render::RasterQuality::Settled { generation },
        )
        .map_err(|error| format!("the draw was refused: {error:?}"))?;
    assert!(drawn.wrote, "the settled draw wrote the frame");
    let start = index
        .checked_mul(4)
        .ok_or_else(|| "pixel offset".to_owned())?;
    let bytes = session
        .cpu_frame()
        .get(start..start + 4)
        .ok_or_else(|| "the drawn frame is too short".to_owned())?;
    let pixel = [
        *bytes.first().unwrap_or(&0),
        *bytes.get(1).unwrap_or(&0),
        *bytes.get(2).unwrap_or(&0),
        *bytes.get(3).unwrap_or(&0),
    ];
    Ok(pixel)
}

#[test]
fn the_remote_rgb_draw_needs_no_display_plane_for_linear() -> TestResult {
    // The ownership row's session half: the RGB draw reserves the colour
    // scratch alone, so a Linear trial on an RGB source draws with no prior
    // reservation and no full display plane behind it. The reservation is
    // the one allocation, so routing the draw back through the display-plane
    // reservation is a second allocation and fails the row.
    let mut session = session()?;
    assert!(session.bind_cpu(4.0, 4.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(4.0, 4.0, 2, 2))?;
    let mut bytes = Vec::new();
    for value in [
        0.0_f32, 64.0, 160.0, 192.0, 32.0, 96.0, 128.0, 240.0, 16.0, 48.0, 176.0, 208.0,
    ] {
        bytes.extend(value.to_le_bytes());
    }
    let ticket = slot(&mut session, &bytes)?;
    let meta = FrameMeta {
        viewport: 7,
        columns: 2,
        rows: 2,
        generation: 3,
    };
    session
        .commit_frame(ticket, u32::try_from(bytes.len()).unwrap_or(0), meta)
        .map_err(|error| format!("the RGB commit was refused: {error:?}"))?;
    session
        .set_interpolation(1)
        .map_err(|_| "the linear trial was refused")?;
    let before = session.cpu_allocations();
    let stored = session.stored_samples().to_vec();
    let drawn = session
        .draw_cpu_rgb(
            &stored,
            [2, 2],
            [4, 4],
            ocelli_render::RasterQuality::Settled {
                generation: session.viewport().generation(),
            },
        )
        .map_err(|error| format!("the RGB draw was refused: {error:?}"))?;
    assert!(drawn.wrote, "the RGB linear draw wrote the frame");
    assert_eq!(
        session.cpu_allocations(),
        before + 1,
        "the draw allocated the colour scratch alone"
    );
    // PS3.3 C.7.6.3.1 puts the integer index on the pixel centre, so target
    // pixel (1, 2)'s centre, css (1.5, 2.5), maps to the centre-origin index
    // (0.25, 0.75) and blends the four texels with the weights 0.1875,
    // 0.0625, 0.5625 and 0.1875. The three channels differ at every texel,
    // (0, 64, 160), (192, 32, 96), (128, 240, 16) and (48, 176, 208), so the
    // blended channels are r (3*0 + 192 + 9*128 + 3*48) / 16 = 93,
    // g (3*64 + 32 + 9*240 + 3*176) / 16 = 182 and
    // b (3*160 + 96 + 9*16 + 3*208) / 16 = 84, all exact in binary32. A
    // channel swap or a one-channel-for-all-planes read fails a byte.
    let frame = session.cpu_frame();
    let index = 2_u32.checked_mul(4).and_then(|row| row.checked_add(1));
    let start = usize::try_from(index.unwrap_or(u32::MAX))
        .ok()
        .and_then(|row| row.checked_mul(4))
        .ok_or_else(|| "pixel offset".to_owned())?;
    let pixel = frame
        .get(start..start + 4)
        .ok_or_else(|| "the drawn frame is too short".to_owned())?;
    assert_eq!(
        pixel,
        &[93, 182, 84, 255],
        "the hand-computed per-channel blend"
    );
    Ok(())
}

#[test]
fn the_identity_fixture_blends_once_through_the_session() -> TestResult {
    // AC12's identity fixture's mask half lives at the raster level, where
    // F-247's own tests and the render crate's mask fixtures pin it. The
    // session carries no mask pathway of its own, so this file pins the
    // unmasked half instead: the identity window over stored 0 and 128 at
    // the centre-origin coordinate 0.5 blends (0 + 128) / 2 = 64, which both
    // consumers read as grey 64, the no-mask control for the raster-level
    // 192 row.
    let mut session = session()?;
    assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(1.0, 1.0, 2, 1))?;
    apply(
        &mut session,
        KIND_SET_WINDOW,
        &window_payload(127.5, 255.0, VOI_FUNCTION_LINEAR_EXACT),
    )?;
    let stored = samples(&[0.0, 128.0]);
    session
        .set_interpolation(1)
        .map_err(|_| "the linear trial was refused")?;
    let pixel = first_pixel(&mut session, &stored, [2, 1], [1, 1])?;
    assert_eq!(pixel, [64, 64, 64, 255], "the unmasked control's blend");
    Ok(())
}

// ---------------------------------------------------------------------------
// F-300 slice D. A VOI LUT Sequence item installed into the render session
// through `accept_voi_lut`, drawn on the tier C raster. The wire is the
// decode module's, `[u32 declared_entry_count][i32 first_mapped][u32 bits]
// [u32 n][f32; n]`, written here by hand from the item.
// ---------------------------------------------------------------------------

/// Hand-written VOI LUT wire.
fn voi_wire(declared: u32, first: i32, bits: u32, entries: &[f32]) -> Vec<u8> {
    let mut wire = Vec::new();
    wire.extend(declared.to_le_bytes());
    wire.extend(first.to_le_bytes());
    wire.extend(bits.to_le_bytes());
    wire.extend(
        u32::try_from(entries.len())
            .unwrap_or_else(|_| unreachable!("tiny LUT"))
            .to_le_bytes(),
    );
    for entry in entries {
        wire.extend(entry.to_le_bytes());
    }
    wire
}

/// Install a one-key stack, commit `values` as its `columns` by 1 frame,
/// accept `wire` as that frame's VOI LUT, and draw the committed frame
/// settled at one device pixel per sample. Returns the grey byte of each
/// pixel.
fn draw_through_voi_lut(values: &[f32], wire: &[u8]) -> Result<Vec<u8>, String> {
    let columns = u32::try_from(values.len()).map_err(|_| "columns".to_owned())?;
    let width = f64::from(columns);
    let mut session = session()?;
    assert!(session.bind_cpu(width, 1.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(width, 1.0, columns, 1))?;
    let mut keys = Vec::new();
    keys.extend(9_u64.to_le_bytes());
    keys.extend(1_u32.to_le_bytes());
    keys.extend(0_u32.to_le_bytes());
    let ticket = slot(&mut session, &keys)?;
    let epoch = session
        .configure_stack(ticket, 16)
        .map_err(|error| format!("the stack was refused: {error:?}"))?;
    let mut bytes = Vec::new();
    for value in values {
        bytes.extend(value.to_le_bytes());
    }
    let ticket = slot(&mut session, &bytes)?;
    let meta = FrameMeta {
        viewport: 7,
        columns,
        rows: 1,
        generation: 0,
    };
    let content = 0x1_0000_0009_u64;
    session
        .commit_cached_frame(
            ticket,
            u32::try_from(bytes.len()).unwrap_or(0),
            meta,
            0,
            epoch,
            content,
        )
        .map_err(|error| format!("the commit was refused: {error:?}"))?;
    let ticket = slot(&mut session, wire)?;
    let len = u32::try_from(wire.len()).map_err(|_| "wire length".to_owned())?;
    assert_eq!(
        session.accept_voi_lut(ticket, len, true, 0, epoch, content),
        Ok(1),
        "the VOI LUT accept"
    );
    let drawn = session
        .draw_committed_mono()
        .map_err(|error| format!("the draw was refused: {error:?}"))?;
    assert!(drawn.wrote, "the settled draw wrote the frame");
    Ok(session
        .cpu_frame()
        .chunks_exact(4)
        .take(values.len())
        .filter_map(|cell| cell.first())
        .copied()
        .collect())
}

#[test]
fn an_eight_bit_voi_lut_maps_below_inside_and_above_its_range() -> TestResult {
    // F-300 AC6, PS3.3 C.11.2.1.1. An 8-bit item, first mapped -2, data
    // [0, 85, 170, 255], so input -2 maps to entry 0, -1 to 1, 0 to 2 and 1
    // to 3. An input below the first mapped value takes the first entry and
    // one above the last mapped value, 1, takes the last. So post-modality
    // -3, -2, -1, 0, 1, 2 read 0, 0, 85, 170, 255, 255. The declared output
    // range is 0 to 2^8 - 1 = 255, so each byte is round(v * 255 / 255) = v.
    // The wire is 16 + 16 bytes. A first mapped value read unsigned, 65,534,
    // puts every input below the table and draws 0 everywhere. A declared
    // count of 0 is 65,536 entries, so the same four entries under count 0
    // are refused rather than drawn.
    let wire = voi_wire(4, -2, 8, &[0.0, 85.0, 170.0, 255.0]);
    assert_eq!(wire.len(), 32);
    assert_eq!(
        draw_through_voi_lut(&[-3.0, -2.0, -1.0, 0.0, 1.0, 2.0], &wire)?,
        [0, 0, 85, 170, 255, 255]
    );
    Ok(())
}

#[test]
fn a_sixteen_bit_voi_lut_draws_by_its_declared_output_range() -> TestResult {
    // F-300 AC7, PS3.3 C.11.2.1.1 and the operator's answer to Open
    // question 1: a 16-bit item's declared output range is 0 to
    // 2^16 - 1 = 65,535, and each byte is round(v * 255 / 65,535).
    // First mapped 0, data [0, 1024, 2048, 4095], inputs 0 to 3:
    // 0 -> 0, 1024 * 255 / 65535 = 3.984 -> 4,
    // 2048 * 255 / 65535 = 7.969 -> 8, 4095 * 255 / 65535 = 15.934 -> 16.
    // Today's clamp at 255 reads 0, 255, 255, 255, and the incumbent's shift
    // by bitlength(4095) - 8 = 4 reads 0, 64, 128, 255.
    let wire = voi_wire(4, 0, 16, &[0.0, 1024.0, 2048.0, 4095.0]);
    assert_eq!(
        draw_through_voi_lut(&[0.0, 1.0, 2.0, 3.0], &wire)?,
        [0, 4, 8, 16]
    );
    Ok(())
}

#[test]
fn a_voi_lut_wire_that_disagrees_with_itself_is_refused() -> TestResult {
    // PS3.3 C.11.2.1.1: a declared entry count of 0 means 65,536 entries,
    // so a wire declaring 0 with four entries disagrees and is refused, as
    // is bits per entry 12, which the descriptor does not allow. The answer
    // is the wire refusal and the slot is consumed.
    let mut session = session()?;
    let mut keys = Vec::new();
    keys.extend(9_u64.to_le_bytes());
    keys.extend(1_u32.to_le_bytes());
    keys.extend(0_u32.to_le_bytes());
    let ticket = slot(&mut session, &keys)?;
    let epoch = session
        .configure_stack(ticket, 16)
        .map_err(|error| format!("the stack was refused: {error:?}"))?;
    let bytes: Vec<u8> = [0.0_f32; 4].iter().flat_map(|v| v.to_le_bytes()).collect();
    let ticket = slot(&mut session, &bytes)?;
    let meta = FrameMeta {
        viewport: 7,
        columns: 4,
        rows: 1,
        generation: 0,
    };
    session
        .commit_cached_frame(ticket, 16, meta, 0, epoch, 5)
        .map_err(|error| format!("the commit was refused: {error:?}"))?;
    for wire in [
        voi_wire(0, 0, 8, &[0.0, 85.0, 170.0, 255.0]),
        voi_wire(4, 0, 12, &[0.0, 85.0, 170.0, 255.0]),
    ] {
        let ticket = slot(&mut session, &wire)?;
        let len = u32::try_from(wire.len()).map_err(|_| "wire length".to_owned())?;
        assert_eq!(
            session.accept_voi_lut(ticket, len, true, 0, epoch, 5),
            Err(ocelli_wasm::SessionError::VoiLut)
        );
        assert_eq!(
            session.bulk_ticket(),
            0,
            "the refused accept consumed its slot"
        );
        assert!(
            session
                .viewport()
                .presentation()
                .chain()
                .voi()
                .lut()
                .is_none(),
            "nothing was installed"
        );
    }
    Ok(())
}

/// F-303 AC8. Draw `values` as a `columns` by 1 frame at one device pixel
/// per sample, on the tier C raster, at `center` and `width` under
/// `function`, and return each pixel's grey byte.
fn draw_window_row(
    values: &[f32],
    center: f64,
    width: f64,
    function: u8,
) -> Result<Vec<u8>, String> {
    let columns = u32::try_from(values.len()).map_err(|_| "columns".to_owned())?;
    let span = f64::from(columns);
    let mut session = session()?;
    assert!(session.bind_cpu(span, 1.0, 1.0).is_ok());
    apply(&mut session, KIND_FIT, &fit_payload(span, 1.0, columns, 1))?;
    apply(
        &mut session,
        KIND_SET_WINDOW,
        &window_payload(center, width, function),
    )?;
    let generation = session.viewport().generation();
    let drawn = session
        .draw_cpu_mono(
            &samples(values),
            [columns, 1],
            [columns, 1],
            ocelli_render::RasterQuality::Settled { generation },
        )
        .map_err(|error| format!("the draw was refused: {error:?}"))?;
    assert!(drawn.wrote, "the settled draw wrote the frame");
    Ok(session
        .cpu_frame()
        .chunks_exact(4)
        .take(values.len())
        .filter_map(|cell| cell.first())
        .copied()
        .collect())
}

/// F-303 AC8's modality values, chosen at and around the window's edges
/// and centre.
const PERCENTILE_ROW: [f32; 8] = [0.0, 0.5, 1.0, 3.0, 3.25, 6.0, 6.5, 7.0];

/// F-303 AC8's ramp bytes at AC1's window, centre 3.25 and width 6.5.
/// LINEAR_EXACT, PS3.3 C.11.2.1.3.2, output 0 to 255: x <= c - w/2 = 0 is
/// ymin, x > c + w/2 = 6.5 is ymax, otherwise
/// y = ((x - 3.25) / 6.5 + 0.5) * 255 = x * 255 / 6.5. So 0, 0.5, 1, 3,
/// 3.25, 6, 6.5 and 7 display 0, 19.6154, 39.2308, 117.6923, 127.5,
/// 235.3846, 255 and 255. The raster's cornerstone3D 1024-wide ramp then
/// takes bin floor(y / 255 * 1024) and stores round-half-even(bin / 1023 *
/// 255): 19.6154 is bin 78 and 19.443, byte 19. 39.2308 is bin 157 and
/// 39.135, byte 39. 117.6923 is bin 472 and 117.654, byte 118. 127.5 is
/// bin 512 and 127.625, byte 128. 235.3846 is bin 945 and 235.557, byte
/// 236. The two ends clamp to 0 and 255.
const PERCENTILE_RAMP_BYTES: [u8; 8] = [0, 19, 39, 118, 128, 236, 255, 255];

/// The incumbent's bytes for the same rows, recorded beside the ramp's:
/// cornerstone-core 2.6.1 stores `255 * ((x - m) / d + 0.5)` into a
/// `Uint8ClampedArray`, which clamps to 0 to 255 and rounds half to even,
/// so 19.6154 is 20, 127.5 is 128 and 235.3846 is 235.
const INCUMBENT_PERCENTILE_BYTES: [u8; 8] = [0, 20, 39, 118, 128, 235, 255, 255];

#[test]
fn f303_the_percentile_window_draws_the_ramp_bytes_on_tier_c() -> TestResult {
    let drawn = draw_window_row(&PERCENTILE_ROW, 3.25, 6.5, VOI_FUNCTION_LINEAR_EXACT)?;
    assert_eq!(drawn, PERCENTILE_RAMP_BYTES, "the ramp row");

    // The incumbent's row, from its transcribed formula in f64, and the
    // measured divergence under decision D14: at most one byte, at 0.5 and
    // at 6.
    let incumbent: Vec<u8> = PERCENTILE_ROW
        .iter()
        .map(|&x| {
            let y = 255.0 * ((f64::from(x) - 3.25) / 6.5 + 0.5);
            let clamped = y.clamp(0.0, 255.0);
            let floor = clamped.floor();
            let rounded = match (clamped - floor).partial_cmp(&0.5) {
                Some(core::cmp::Ordering::Greater) => floor + 1.0,
                Some(core::cmp::Ordering::Less) => floor,
                _ if floor % 2.0 == 0.0 => floor,
                _ => floor + 1.0,
            };
            // `rounded` is a whole number in 0 to 255, so exactly one byte
            // converts to its bits.
            (0_u8..=255)
                .find(|byte| f64::from(*byte).to_bits() == rounded.to_bits())
                .unwrap_or(0)
        })
        .collect();
    assert_eq!(incumbent, INCUMBENT_PERCENTILE_BYTES, "the incumbent's row");
    let divergence: Vec<u8> = drawn
        .iter()
        .zip(&incumbent)
        .map(|(ramp, theirs)| ramp.abs_diff(*theirs))
        .collect();
    assert_eq!(
        divergence,
        [0, 1, 0, 0, 0, 1, 0, 0],
        "D14, one byte at most"
    );

    // The rejected row. LINEAR at the same pair, PS3.3 C.11.2.1.2, has
    // c' = 2.75 and w' = 5.5, so 3 displays ((3 - 2.75) / 5.5 + 0.5) * 255
    // = 139.0909 and 6, above c' + w'/2 = 5.5, displays 255.
    let linear = draw_window_row(&PERCENTILE_ROW, 3.25, 6.5, VOI_FUNCTION_LINEAR)?;
    assert_ne!(linear, PERCENTILE_RAMP_BYTES, "LINEAR draws another row");
    assert_eq!(linear.get(5), Some(&255), "LINEAR clamps 6 to ymax");
    Ok(())
}

/// F-303 AC8 through the decode route's record. A PT frame with AC1's
/// samples, stored 0 to 15 at slope 0.5 and intercept -1 and a file pair of
/// 40 and 400, is decoded with the PET rule on. The record's own centre,
/// width and function then draw AC8's modality values, so a record that
/// named LINEAR, or kept the file pair, draws another row.
#[cfg(feature = "decode-worker")]
#[test]
fn f303_the_decoded_percentile_record_draws_the_ramp_bytes() -> TestResult {
    use ocelli_wasm::remote::StagedDecode;
    const STUDY: &str = "2.25.303001";
    const SERIES: &str = "2.25.303002";
    const INSTANCE: &str = "2.25.3030001";
    const SOP: &str = "1.2.840.10008.5.1.4.1.1.128";
    fn el(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr.as_bytes());
        let len = u32::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny"));
        if vr == "OW" || vr == "OB" {
            out.extend([0, 0]);
            out.extend(len.to_le_bytes());
        } else {
            out.extend(
                u16::try_from(len)
                    .unwrap_or_else(|_| unreachable!("tiny"))
                    .to_le_bytes(),
            );
        }
        out.extend(value);
        out
    }
    fn text(group: u16, element: u16, vr: &str, value: &str) -> Vec<u8> {
        let mut bytes = value.as_bytes().to_vec();
        if bytes.len() % 2 == 1 {
            bytes.push(if vr == "UI" { 0 } else { b' ' });
        }
        el(group, element, vr, &bytes)
    }
    fn us(element: u16, value: u16) -> Vec<u8> {
        el(0x28, element, "US", &value.to_le_bytes())
    }
    let meta = [
        el(2, 1, "OB", &[0, 1]),
        text(2, 2, "UI", SOP),
        text(2, 3, "UI", INSTANCE),
        text(2, 0x10, "UI", "1.2.840.10008.1.2.1"),
        text(2, 0x12, "UI", "2.25.303099"),
    ]
    .concat();
    let meta_len = u32::try_from(meta.len()).unwrap_or_else(|_| unreachable!("tiny"));
    let stored: Vec<u8> = (0_u16..16).flat_map(u16::to_le_bytes).collect();
    let mut file = vec![0_u8; 128];
    file.extend(b"DICM");
    file.extend(el(2, 0, "UL", &meta_len.to_le_bytes()));
    file.extend(meta);
    for element in [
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
        el(0x7fe0, 0x10, "OW", &stored),
    ] {
        file.extend(element);
    }

    let mut route = StagedDecode::new();
    assert_eq!(route.set_window_rules(0, 1, 0.995, 200_000, 10), 1);
    let len = u32::try_from(file.len()).map_err(|_| "file length".to_owned())?;
    let address = route.alloc(len);
    assert_ne!(address, 0, "small synthetic slot");
    let ticket = route.bulk_ticket();
    route
        .bulk_mut(address)
        .ok_or_else(|| "file slot".to_owned())?
        .copy_from_slice(&file);
    assert_eq!(route.stage_part10(ticket, len, "", "", ""), Ok(1));
    assert_eq!(route.decode_staged(0, STUDY, SERIES, INSTANCE), Ok(64));
    let facts = route.facts();
    let read = |at: usize| -> Result<u32, String> {
        facts
            .get(at..at + 4)
            .and_then(|slot| slot.try_into().ok())
            .map(u32::from_le_bytes)
            .ok_or_else(|| format!("record offset {at}"))
    };
    let center = f32::from_bits(read(20)?);
    let width = f32::from_bits(read(24)?);
    let function = u8::try_from(read(28)?).map_err(|_| "window_fn".to_owned())?;
    assert_eq!(read(36)?, 4, "window_source 4, the percentile window");
    let drawn = draw_window_row(
        &PERCENTILE_ROW,
        f64::from(center),
        f64::from(width),
        function,
    )?;
    assert_eq!(
        drawn, PERCENTILE_RAMP_BYTES,
        "the record's window draws the ramp row"
    );
    Ok(())
}
