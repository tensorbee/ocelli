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
