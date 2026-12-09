//! F-304 AC9. The native producer the browser consumer proof compares its
//! screenshots with, byte for byte.
//!
//! It draws one frame of one Part 10 file the way the packaged workers do:
//! the decode worker's remote route (`stage_part10` with the file's own
//! identity, `decode_staged`, the frame's display aspect) and the render
//! worker's session sequence (bind at the CSS extent and device pixel ratio,
//! colour invert enabled, the one-key stack, the cached commit, the frame's
//! stage 2, then one aspect transaction of Fit, the view's Zoom 1 and Pan 0,
//! the frame's SetInvert and its own window, and the CPU draw the canvas
//! blits). It writes the device-sized RGBA the canvas would receive and
//! asserts nothing about pixel values, which the runner checks against
//! values it computes itself from PS3.3.
//!
//! Ignored, so `cargo test` never runs it. The runner drives it with
//! `OCELLI_CONSUMER_FILE`, `_FRAME`, `_CSS_W`, `_CSS_H`, `_DPR` and
//! `_OUT`:
//!
//! ```text
//! cargo test -p ocelli-wasm --features decode-worker --test consumer_bytes -- --ignored
//! ```
#![cfg(all(feature = "render-worker", feature = "decode-worker"))]

use std::env;

use ocelli_viewport::boundary::{
    INVERT_IDENTITY, INVERT_INVERSE, KIND_FIT, KIND_PAN, KIND_SET_INVERT, KIND_SET_WINDOW,
    KIND_ZOOM,
};
use ocelli_viewport::commands::StackViewport;
use ocelli_wasm::facts_record::{
    FACTS_BYTES, REFUSED_AUTO_WINDOW_SOURCE, VOI_LUT_WINDOW_SOURCE, offsets,
};
use ocelli_wasm::remote::StagedDecode;
use ocelli_wasm::{FrameMeta, FramePayloadIdentity, Session};

type Outcome = Result<(), String>;

/// `new_bind_session` builds `StackViewport::try_identity(1)`.
const VIEWPORT: u16 = 1;
/// The render worker's default frame budget, 128 MiB.
const FRAME_BUDGET: u32 = 134_217_728;
/// `@ocelli/core`'s `publishCpuColor` code for interleaved RGB.
const RGB_PHOTOMETRIC: u32 = 1;

fn var(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("{name} is not set"))
}

fn number(name: &str) -> Result<f64, String> {
    var(name)?
        .parse::<f64>()
        .map_err(|_| format!("{name} is not a number"))
}

fn u32_at(record: &[u8], at: usize) -> Result<u32, String> {
    record
        .get(at..at + 4)
        .and_then(|slot| slot.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| format!("facts record has no u32 at {at}"))
}

fn f32_at(record: &[u8], at: usize) -> Result<f32, String> {
    record
        .get(at..at + 4)
        .and_then(|slot| slot.try_into().ok())
        .map(f32::from_le_bytes)
        .ok_or_else(|| format!("facts record has no f32 at {at}"))
}

fn u64_at(record: &[u8], at: usize) -> Result<u64, String> {
    record
        .get(at..at + 8)
        .and_then(|slot| slot.try_into().ok())
        .map(u64::from_le_bytes)
        .ok_or_else(|| format!("facts record has no u64 at {at}"))
}

/// One packed command, `@ocelli/core`'s `packCommands` layout.
fn command(out: &mut Vec<u8>, kind: u16, payload: &[u8]) -> Outcome {
    out.extend(kind.to_le_bytes());
    out.extend(VIEWPORT.to_le_bytes());
    let len = u32::try_from(payload.len()).map_err(|_| "payload length".to_owned())?;
    out.extend(len.to_le_bytes());
    out.extend(payload);
    Ok(())
}

/// Copy `bytes` into the session's bulk slot and return its ticket.
fn hold(session: &mut Session, bytes: &[u8]) -> Result<(u32, u32), String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "bulk length".to_owned())?;
    let address = session.alloc(len);
    if address == 0 {
        return Err("the session refused the allocation".to_owned());
    }
    let ticket = session.bulk_ticket();
    session
        .bulk_mut(address)
        .ok_or_else(|| "the session slot is missing".to_owned())?
        .copy_from_slice(bytes);
    Ok((ticket, len))
}

#[test]
#[ignore = "F-304's runner drives it with a file and an extent"]
fn consumer_bytes() -> Outcome {
    let file = std::fs::read(var("OCELLI_CONSUMER_FILE")?).map_err(|error| error.to_string())?;
    let frame = var("OCELLI_CONSUMER_FRAME")?
        .parse::<u32>()
        .map_err(|_| "OCELLI_CONSUMER_FRAME is not a u32".to_owned())?;
    let css_width = number("OCELLI_CONSUMER_CSS_W")?;
    let css_height = number("OCELLI_CONSUMER_CSS_H")?;
    let dpr = number("OCELLI_CONSUMER_DPR")?;
    let out = var("OCELLI_CONSUMER_OUT")?;

    // The decode worker: the default window rule `auto`, no PET rule.
    let mut decode = StagedDecode::new();
    if decode.set_window_rules(0, 0, 0.0, 0, 0) != 1 {
        return Err("the decode route refused the window rules".to_owned());
    }
    let len = u32::try_from(file.len()).map_err(|_| "file length".to_owned())?;
    let address = decode.alloc(len);
    if address == 0 {
        return Err("the decode route refused the body slot".to_owned());
    }
    let ticket = decode.bulk_ticket();
    decode
        .bulk_mut(address)
        .ok_or_else(|| "the decode slot is missing".to_owned())?
        .copy_from_slice(&file);
    decode
        .stage_part10(ticket, len, "", "", "")
        .map_err(|error| format!("stage_part10 refused: {error:?}"))?;
    let identity = decode
        .staged_identity()
        .map_err(|error| format!("staged_identity refused: {error:?}"))?
        .clone();
    decode
        .decode_staged(
            frame,
            &identity.study_uid,
            &identity.series_uid,
            &identity.instance_uid,
        )
        .map_err(|error| format!("decode_staged refused: {error:?}"))?;
    let samples = decode.samples().to_vec();
    let facts = decode.facts().to_vec();
    let voi_lut = decode.voi_lut().to_vec();
    if facts.len() != FACTS_BYTES {
        return Err("the facts record has the wrong length".to_owned());
    }
    if !decode.mask().is_empty() {
        return Err("a masked frame is outside this producer".to_owned());
    }
    let aspect = decode
        .frame_display_aspect(frame)
        .map_err(|error| format!("display aspect refused: {error:?}"))?;

    let rgb = u32_at(&facts, offsets::KIND)? == 1;
    let columns = u32_at(&facts, offsets::COLUMNS)?;
    let rows = u32_at(&facts, offsets::ROWS)?;
    let source = u32_at(&facts, offsets::WINDOW_SOURCE)?;
    let monochrome1 = u32_at(&facts, offsets::INVERT)? == 1;
    let content = u64_at(&facts, offsets::CONTENT)?;

    // The render worker: bind, colour invert, the frame budget.
    let viewport = StackViewport::try_identity(VIEWPORT)
        .map_err(|error| format!("identity viewport refused: {error:?}"))?;
    let mut session = Session::new(viewport);
    session.set_frame_budget(FRAME_BUDGET);
    session
        .bind_cpu(css_width, css_height, dpr)
        .map_err(|error| format!("bind_cpu refused: {error}"))?;
    session.set_colour_invert(true);

    // The view's one-entry stack: series 1, instance 1, the frame.
    let mut key = Vec::with_capacity(16);
    key.extend(1_u64.to_le_bytes());
    key.extend(1_u32.to_le_bytes());
    key.extend(frame.to_le_bytes());
    let (ticket, len) = hold(&mut session, &key)?;
    let epoch = session
        .configure_stack(ticket, len)
        .map_err(|error| format!("configure_stack refused: {error:?}"))?;

    let (ticket, len) = hold(&mut session, &samples)?;
    let meta = FrameMeta {
        viewport: u32::from(VIEWPORT),
        columns,
        rows,
        generation: 0,
    };
    session
        .commit_cached_frame(ticket, len, meta, 0, epoch, content)
        .map_err(|error| format!("commit_cached_frame refused: {error:?}"))?;

    // The frame's own stage 2, installed or named off.
    let lut = !voi_lut.is_empty();
    if lut {
        let (ticket, len) = hold(&mut session, &voi_lut)?;
        session
            .accept_voi_lut(ticket, len, true, 0, epoch, content)
            .map_err(|error| format!("accept_voi_lut refused: {error:?}"))?;
    } else {
        session
            .accept_voi_lut(0, 0, false, 0, epoch, content)
            .map_err(|error| format!("accept_voi_lut refused: {error:?}"))?;
    }

    // Fit, the view's display at zoom 1 and no pan, SetInvert, the window.
    let mut batch = Vec::new();
    let mut fit = Vec::new();
    fit.extend(css_width.to_le_bytes());
    fit.extend(css_height.to_le_bytes());
    fit.extend(columns.to_le_bytes());
    fit.extend(rows.to_le_bytes());
    command(&mut batch, KIND_FIT, &fit)?;
    command(&mut batch, KIND_ZOOM, &1.0_f64.to_le_bytes())?;
    let mut pan = Vec::new();
    pan.extend(0.0_f64.to_le_bytes());
    pan.extend(0.0_f64.to_le_bytes());
    command(&mut batch, KIND_PAN, &pan)?;
    let invert = if monochrome1 {
        INVERT_INVERSE
    } else {
        INVERT_IDENTITY
    };
    command(&mut batch, KIND_SET_INVERT, &[invert])?;
    let mut records = 4_u32;
    if !rgb && !lut && source != REFUSED_AUTO_WINDOW_SOURCE && source != VOI_LUT_WINDOW_SOURCE {
        // The facts carry the window as f32, and the shell widens it to a
        // JavaScript number before packing it as f64. `f64::from` is exact.
        let mut window = Vec::new();
        window.extend(f64::from(f32_at(&facts, offsets::WINDOW_CENTER)?).to_le_bytes());
        window.extend(f64::from(f32_at(&facts, offsets::WINDOW_WIDTH)?).to_le_bytes());
        let function = u8::try_from(u32_at(&facts, offsets::WINDOW_FN)?)
            .map_err(|_| "window function code".to_owned())?;
        window.push(function);
        command(&mut batch, KIND_SET_WINDOW, &window)?;
        records += 1;
    }
    let (ticket, len) = hold(&mut session, &batch)?;
    let identity = FramePayloadIdentity {
        index: 0,
        epoch,
        content,
        columns,
        rows,
    };
    let applied = session.apply_frame_commands_with_aspect(
        ticket,
        len,
        identity,
        aspect.row_step,
        aspect.column_step,
    );
    if applied != records {
        return Err(format!(
            "the aspect transaction applied {applied} of {records} records"
        ));
    }

    // The publish: the CPU draw, then the bytes the canvas blits.
    let drawn = if rgb {
        session
            .select_supported_color(RGB_PHOTOMETRIC)
            .map_err(|error| format!("colour refused: {error}"))?;
        session.draw_committed_rgb()
    } else {
        session.draw_committed_mono()
    }
    .map_err(|error| format!("the draw refused: {error}"))?;
    if !drawn.wrote {
        return Err("the draw wrote nothing".to_owned());
    }
    session
        .defer_cpu_presentation()
        .map_err(|error| format!("presentation refused: {error}"))?;
    let device = session
        .cpu_device()
        .map_err(|error| format!("no device extent: {error}"))?;
    std::fs::write(&out, session.presented_frame()).map_err(|error| error.to_string())?;
    println!(
        "consumer_bytes: {} by {} device pixels, {} frame {frame}, window source {source} centre {} width {} function {}, row step {}, column step {}",
        device[0],
        device[1],
        if rgb { "rgb" } else { "monochrome" },
        f32_at(&facts, offsets::WINDOW_CENTER)?,
        f32_at(&facts, offsets::WINDOW_WIDTH)?,
        u32_at(&facts, offsets::WINDOW_FN)?,
        aspect.row_step,
        aspect.column_step,
    );
    Ok(())
}
