//! F-101 command batches.
//!
//! Bytes are written here, not by the parser. A later failure must leave the
//! viewport where it started, including a VOI-sequence `SetWindow`.

use ocelli_cache::{FrameKey, SeriesId};
use ocelli_core::{Canvas, Pt};
use ocelli_pixel::{
    LutChain, LutDescriptor, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
    VoiFunction, VoiTransform,
};
use ocelli_viewport::commands::{CommandError, STATE_BYTES, StackViewport};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::scroll::StackSequence;
use ocelli_viewport::snapshot::SnapshotError;
use ocelli_viewport::view::View;

const VIEWPORT: u16 = 7;

fn modality(sequence: Option<LutDescriptor>) -> ModalityTransform {
    let built = ModalityTransform::new(sequence, Some(1.0), Some(0.0));
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("modality slope 1 is in domain"),
    }
}

fn window(sequence: Option<LutDescriptor>, width: f32) -> VoiTransform {
    let built = VoiTransform::new(
        sequence,
        &[40.0],
        &[width],
        0,
        VoiFunction::Linear,
        0.0,
        255.0,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("window width is in domain"),
    }
}

fn chain(modality: ModalityTransform, voi: VoiTransform) -> LutChain {
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("monochrome chain is in domain"),
    }
}

fn lut(values: Vec<f32>) -> LutDescriptor {
    let built = LutDescriptor::new(3, 0, 8, values);
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("three-entry descriptor is in domain"),
    }
}

fn stack(chain: LutChain) -> StackViewport {
    let presentation = Presentation::new(
        chain,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let keys = [
        FrameKey::new(SeriesId(1), 0, 0),
        FrameKey::new(SeriesId(1), 1, 0),
        FrameKey::new(SeriesId(1), 2, 0),
    ];
    StackViewport::new(VIEWPORT, presentation, StackSequence::new(&keys))
}

fn ordinary() -> StackViewport {
    stack(chain(modality(None), window(None, 1.0)))
}

/// The F-241 native video viewport of the 2026-11-17 amendment, built the
/// way the dedicated wasm video factory builds it: the explicit video
/// constructor, once, before any allocation or command. The stack is the
/// video open's own install, so Scroll has something to select.
fn video() -> StackViewport {
    let built = StackViewport::try_video(VIEWPORT);
    assert!(built.is_ok());
    let mut viewport = match built {
        Ok(value) => value,
        Err(_) => unreachable!("the video constructor's inputs are in domain"),
    };
    let keys = [
        FrameKey::new(SeriesId(1), 0, 0),
        FrameKey::new(SeriesId(1), 1, 0),
    ];
    viewport.replace_stack(StackSequence::new(&keys));
    viewport
}

fn voi_sequence() -> StackViewport {
    let table = lut(vec![5.0, 15.0, 25.0]);
    stack(chain(modality(None), window(Some(table), 400.0)))
}

fn header(out: &mut Vec<u8>, kind: u16, payload_len: u32) {
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&VIEWPORT.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());
}

fn fit(out: &mut Vec<u8>, width: f64, height: f64, columns: u32, rows: u32) {
    header(out, 1, 24);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&columns.to_le_bytes());
    out.extend_from_slice(&rows.to_le_bytes());
}

fn pan(out: &mut Vec<u8>, x: f64, y: f64) {
    header(out, 2, 16);
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
}

fn set_window(out: &mut Vec<u8>, centre: f64, width: f64, function: u8) {
    header(out, 7, 17);
    out.extend_from_slice(&centre.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.push(function);
}

fn scroll(out: &mut Vec<u8>, step: i32) {
    header(out, 11, 4);
    out.extend_from_slice(&step.to_le_bytes());
}

fn read_f32(bytes: &[u8], at: usize) -> f32 {
    let mut buf = [0_u8; 4];
    let Some(slot) = bytes.get(at..at + 4) else {
        return f32::NAN;
    };
    buf.copy_from_slice(slot);
    f32::from_le_bytes(buf)
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    let mut buf = [0_u8; 4];
    let Some(slot) = bytes.get(at..at + 4) else {
        return u32::MAX;
    };
    buf.copy_from_slice(slot);
    u32::from_le_bytes(buf)
}

#[test]
fn fit_pan_and_scroll_match_direct_calls_and_a_later_refusal_rolls_back() {
    let mut bytes = Vec::new();
    fit(&mut bytes, 8.0, 8.0, 2, 4);
    pan(&mut bytes, 3.0, -4.0);
    scroll(&mut bytes, 1);
    let mut viewport = ordinary();
    assert_eq!(viewport.apply_commands(&bytes), Ok(3));
    assert_eq!(viewport.columns(), 2);
    assert_eq!(viewport.rows(), 4);
    assert_eq!(viewport.css_width().to_bits(), 8.0_f64.to_bits());
    assert_eq!(viewport.scroll().index(), Some(1));
    let landed = viewport.view().image_to_canvas(0.5, 0.5, 2, 4);
    let mut direct = View::new();
    direct.fit(8.0, 8.0, 2, 4);
    assert!(direct.set_pan(Pt::<Canvas>::new(3.0, -4.0, 0.0)).is_ok());
    let expected = direct.image_to_canvas(0.5, 0.5, 2, 4);
    assert_eq!(landed.0.to_bits(), expected.0.to_bits());
    assert_eq!(landed.1.to_bits(), expected.1.to_bits());

    let mut refused = Vec::new();
    fit(&mut refused, 8.0, 8.0, 2, 4);
    set_window(&mut refused, 40.0, 0.0, 0);
    let before = viewport.view().image_to_canvas(0.5, 0.5, 2, 4);
    let before_index = viewport.scroll().index();
    assert_eq!(
        viewport.apply_commands(&refused),
        Err(CommandError::InvalidWindow)
    );
    let after = viewport.view().image_to_canvas(0.5, 0.5, 2, 4);
    assert_eq!(after.0.to_bits(), before.0.to_bits());
    assert_eq!(after.1.to_bits(), before.1.to_bits());
    assert_eq!(viewport.scroll().index(), before_index);
}

#[test]
fn a_voi_sequence_set_window_refuses_the_whole_batch() {
    let mut bytes = Vec::new();
    fit(&mut bytes, 8.0, 8.0, 2, 4);
    set_window(&mut bytes, 40.0, 400.0, 0);
    let mut viewport = voi_sequence();
    let original = viewport.presentation().chain().clone();
    assert_eq!(viewport.apply_commands(&bytes), Err(CommandError::Sequence));
    assert_eq!(viewport.presentation().chain(), &original);
    assert_eq!(viewport.columns(), 0);
    let canvas = viewport.view().image_to_canvas(0.5, 0.5, 2, 4);
    assert_eq!(canvas.0.to_bits(), 0.5_f64.to_bits());
    assert_eq!(canvas.1.to_bits(), 0.5_f64.to_bits());
}

#[test]
fn truncation_unknown_kind_and_a_bad_enum_write_nothing() {
    let mut viewport = ordinary();
    let truncated = [1_u8, 0, 7, 0, 24, 0, 0, 0];
    assert_eq!(
        viewport.apply_commands(&truncated),
        Err(CommandError::Truncated)
    );
    let mut unknown = Vec::new();
    header(&mut unknown, 0, 0);
    assert_eq!(
        viewport.apply_commands(&unknown),
        Err(CommandError::UnknownKind)
    );
    let mut bad = Vec::new();
    header(&mut bad, 9, 1);
    bad.push(3);
    assert_eq!(viewport.apply_commands(&bad), Err(CommandError::BadEnum));
    assert_eq!(viewport.columns(), 0);
}

#[test]
fn state_offsets_follow_section_17_4_and_bit_3_is_refining() {
    let mut bytes = Vec::new();
    fit(&mut bytes, 8.0, 8.0, 2, 4);
    set_window(&mut bytes, 40.0, 400.0, 0);
    let mut viewport = ordinary();
    assert_eq!(viewport.apply_commands(&bytes), Ok(2));
    viewport.set_refining(true);
    viewport.set_generation(9);
    let mut out = [0_u8; STATE_BYTES];
    assert!(viewport.write_state(&mut out).is_ok());
    let camera = viewport.view().camera_matrix(2, 4);
    for (index, value) in camera.iter().enumerate() {
        assert_eq!(read_f32(&out, index * 4).to_bits(), value.to_bits());
    }
    assert_eq!(read_f32(&out, 64).to_bits(), 40.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 400.0_f32.to_bits());
    assert_eq!(read_u32(&out, 72), 0);
    assert_eq!(read_u32(&out, 76), 3);
    assert_eq!(read_u32(&out, 80), 8);
    assert_eq!(read_u32(&out, 84), 0);
    assert_eq!(read_u32(&out, 88), 0);
    assert_eq!(read_u32(&out, 92), 0);
    assert_eq!(viewport.generation(), 9);
}

#[test]
fn every_command_id_matches_the_direct_call() {
    let mut bytes = Vec::new();
    fit(&mut bytes, 8.0, 8.0, 4, 4);
    header(&mut bytes, 3, 8);
    bytes.extend_from_slice(&2.0_f64.to_le_bytes());
    header(&mut bytes, 4, 8);
    bytes.extend_from_slice(&std::f64::consts::FRAC_PI_2.to_le_bytes());
    header(&mut bytes, 5, 1);
    bytes.push(1);
    header(&mut bytes, 6, 1);
    bytes.push(1);
    set_window(&mut bytes, 40.0, 400.0, 1);
    header(&mut bytes, 8, 1);
    bytes.push(1);
    header(&mut bytes, 9, 1);
    bytes.push(1);
    header(&mut bytes, 10, 1);
    bytes.push(1);
    scroll(&mut bytes, -1);
    let mut viewport = ordinary();
    assert_eq!(viewport.apply_commands(&bytes), Ok(10));

    let mut direct = View::new();
    direct.fit(8.0, 8.0, 4, 4);
    direct.set_zoom(ocelli_viewport::view::Zoom::new(2.0));
    direct.set_rotation(ocelli_viewport::view::Radians::new(
        std::f64::consts::FRAC_PI_2,
    ));
    direct.set_flip_horizontal(true);
    direct.set_flip_vertical(true);
    let landed = viewport.view().image_to_canvas(0.5, 0.5, 4, 4);
    let expected = direct.image_to_canvas(0.5, 0.5, 4, 4);
    assert_eq!(landed.0.to_bits(), expected.0.to_bits());
    assert_eq!(landed.1.to_bits(), expected.1.to_bits());
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((-600.0, 1500.0, VoiFunction::Linear))
    );
    assert!(viewport.presentation().explicit_inverse());
    assert_eq!(viewport.presentation().colormap(), Colormap::Stops);
    assert_eq!(viewport.scroll().index(), Some(0));
    assert_eq!(viewport.flags(), 1);

    let mut exact = ordinary();
    let mut one = Vec::new();
    set_window(&mut one, 10.0, 20.0, 1);
    assert_eq!(exact.apply_commands(&one), Ok(1));
    assert_eq!(
        exact.presentation().chain().voi().window(),
        Some((10.0, 20.0, VoiFunction::LinearExact))
    );
    let mut bone = Vec::new();
    header(&mut bone, 8, 1);
    bone.push(2);
    assert_eq!(exact.apply_commands(&bone), Ok(1));
    assert_eq!(
        exact.presentation().chain().voi().window(),
        Some((300.0, 1500.0, VoiFunction::Linear))
    );
}

#[test]
fn a_modality_sequence_accepts_a_window_and_refuses_a_preset() {
    let table = lut(vec![1.0, 2.0, 3.0]);
    let built = ModalityTransform::new(Some(table), Some(9.0), Some(99.0));
    assert!(built.is_ok());
    let modality = match built {
        Ok(value) => value,
        Err(_) => unreachable!("modality sequence is in domain"),
    };
    let mut viewport = stack(chain(modality, window(None, 1.0)));
    let mut window_bytes = Vec::new();
    set_window(&mut window_bytes, 40.0, 400.0, 2);
    assert_eq!(viewport.apply_commands(&window_bytes), Ok(1));
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((40.0, 400.0, VoiFunction::Sigmoid))
    );
    let before = viewport.presentation().chain().clone();
    let mut preset = Vec::new();
    header(&mut preset, 8, 1);
    preset.push(0);
    assert_eq!(
        viewport.apply_commands(&preset),
        Err(CommandError::Sequence)
    );
    assert_eq!(viewport.presentation().chain(), &before);
    assert_eq!(viewport.columns(), 0);
}

#[test]
fn structural_refusals_leave_the_viewport_where_it_started() {
    let mut viewport = ordinary();
    assert_eq!(viewport.apply_commands(&[]), Ok(0));

    let mut foreign = Vec::new();
    foreign.extend_from_slice(&1_u16.to_le_bytes());
    foreign.extend_from_slice(&9_u16.to_le_bytes());
    foreign.extend_from_slice(&0_u32.to_le_bytes());
    assert_eq!(
        viewport.apply_commands(&foreign),
        Err(CommandError::UnknownViewport)
    );

    let mut short = Vec::new();
    header(&mut short, 3, 4);
    short.extend_from_slice(&1.0_f32.to_le_bytes());
    assert_eq!(
        viewport.apply_commands(&short),
        Err(CommandError::BadLength)
    );

    let mut non_finite = Vec::new();
    pan(&mut non_finite, f64::NAN, 1.0);
    assert_eq!(
        viewport.apply_commands(&non_finite),
        Err(CommandError::NonFinite)
    );

    let huge = vec![0_u8; 4097];
    assert_eq!(viewport.apply_commands(&huge), Err(CommandError::Limit));

    let mut many = Vec::new();
    for _ in 0..65 {
        scroll(&mut many, 1);
    }
    assert_eq!(viewport.apply_commands(&many), Err(CommandError::Limit));
    assert_eq!(viewport.columns(), 0);
    assert_eq!(viewport.scroll().index(), Some(0));
}

fn set_invert(out: &mut Vec<u8>, invert: bool) {
    header(out, 9, 1);
    out.push(u8::from(invert));
}

fn set_colormap(out: &mut Vec<u8>, stops: bool) {
    header(out, 10, 1);
    out.push(u8::from(stops));
}

fn apply_preset(out: &mut Vec<u8>, preset: u8) {
    header(out, 8, 1);
    out.push(preset);
}

/// The F-241 native evidence of 2026-11-17, at the command consumer itself.
/// The video constructor starts at LINEAR 128/256 with invert off, a choice
/// is accepted before any frame, every intermediate of a batch is validated
/// so a later LINEAR cannot launder an earlier SIGMOID, Stops and
/// LINEAR_EXACT refuse by name, Scroll and a refused replacement keep the
/// choice, and the native reset is the atomic 128/256/LINEAR plus
/// invert-off batch. The three presets stay numeric LINEAR windows that
/// preserve the invert.
#[test]
fn the_video_owner_validates_every_intermediate_and_preserves_its_choice() {
    let mut viewport = video();
    assert!(viewport.is_video());
    // Native initial, before the first frame, read through section 17.4.
    let mut out = [0_u8; STATE_BYTES];
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 128.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 256.0_f32.to_bits());
    // The installed stack holds the loading flag; the invert bit is off.
    assert_eq!(read_u32(&out, 80) & 1, 0);
    // A valid choice with no committed frame is stored.
    let mut choice = Vec::new();
    set_window(&mut choice, 20.0, 40.0, 0);
    set_invert(&mut choice, true);
    assert_eq!(viewport.apply_commands(&choice), Ok(2));

    // SIGMOID then LINEAR in one batch is an atomic refusal.
    let mut laundered = Vec::new();
    set_window(&mut laundered, 30.0, 50.0, 2);
    set_window(&mut laundered, 20.0, 40.0, 0);
    assert_eq!(
        viewport.apply_commands(&laundered),
        Err(CommandError::Unavailable)
    );
    let mut out = [0_u8; STATE_BYTES];
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 20.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 40.0_f32.to_bits());
    assert_eq!(read_u32(&out, 80) & 1, 1);

    // LINEAR_EXACT and Stops refuse by name. The existing width refusal
    // keeps its own error.
    let mut exact = Vec::new();
    set_window(&mut exact, 10.0, 20.0, 1);
    assert_eq!(
        viewport.apply_commands(&exact),
        Err(CommandError::Unavailable)
    );
    let mut stops = Vec::new();
    set_colormap(&mut stops, true);
    assert_eq!(
        viewport.apply_commands(&stops),
        Err(CommandError::Unavailable)
    );
    let mut zero_width = Vec::new();
    set_window(&mut zero_width, 10.0, 0.0, 0);
    assert_eq!(
        viewport.apply_commands(&zero_width),
        Err(CommandError::InvalidWindow)
    );

    // Scroll keeps the choice, and so does a refused presentation command.
    // A refused window command is not a refused source replacement; the
    // source-refusal owner controls live on the Session's configure_stack.
    let mut step = Vec::new();
    scroll(&mut step, 1);
    assert_eq!(viewport.apply_commands(&step), Ok(1));
    assert_eq!(viewport.scroll().index(), Some(1));
    let mut sigmoid = Vec::new();
    set_window(&mut sigmoid, 10.0, 20.0, 2);
    assert_eq!(
        viewport.apply_commands(&sigmoid),
        Err(CommandError::Unavailable)
    );
    assert_eq!(viewport.scroll().index(), Some(1));

    // The native reset is the existing atomic batch.
    let mut reset = Vec::new();
    set_window(&mut reset, 128.0, 256.0, 0);
    set_invert(&mut reset, false);
    assert_eq!(viewport.apply_commands(&reset), Ok(2));
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 128.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 256.0_f32.to_bits());
    assert_eq!(read_u32(&out, 80) & 1, 0);
    assert_eq!(viewport.scroll().index(), Some(1));

    // A reset that carries an unsupported intermediate refuses whole.
    let mut poisoned = Vec::new();
    set_window(&mut poisoned, 128.0, 256.0, 0);
    set_invert(&mut poisoned, false);
    set_window(&mut poisoned, 10.0, 20.0, 2);
    assert_eq!(
        viewport.apply_commands(&poisoned),
        Err(CommandError::Unavailable)
    );
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_u32(&out, 80) & 1, 0);

    // A preset is a numeric LINEAR window that preserves the invert.
    let mut inverted = Vec::new();
    set_invert(&mut inverted, true);
    assert_eq!(viewport.apply_commands(&inverted), Ok(1));
    let mut soft_tissue = Vec::new();
    apply_preset(&mut soft_tissue, 0);
    assert_eq!(viewport.apply_commands(&soft_tissue), Ok(1));
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((40.0, 400.0, VoiFunction::Linear))
    );
    assert!(viewport.presentation().explicit_inverse());
    assert!(viewport.is_video(), "no command restores the policy");
}

/// The competing semantic failures of a video batch keep their command
/// order, the coordinator review's concrete counterexample. Each staged
/// command first applies with its existing semantics, then the staged
/// intermediate is policy-checked: an existing LINEAR width refusal is
/// `InvalidWindow` even when an unsupported choice follows it, a
/// same-command unsupported window with width 0 keeps that existing
/// `InvalidWindow`, and a successfully applied unsupported choice is
/// `Unavailable` even when a valid choice follows. Both refusals are
/// atomic, and the structural and finite-narrowing precedence of parsing
/// is untouched ahead of them.
#[test]
fn competing_video_failures_keep_their_command_order() {
    // LINEAR width 0, then Stops. The earlier existing width refusal wins.
    let mut viewport = video();
    let mut zero_then_stops = Vec::new();
    set_window(&mut zero_then_stops, 10.0, 0.0, 0);
    set_colormap(&mut zero_then_stops, true);
    assert_eq!(
        viewport.apply_commands(&zero_then_stops),
        Err(CommandError::InvalidWindow)
    );
    assert_eq!(viewport.scroll().index(), Some(0));
    let mut out = [0_u8; STATE_BYTES];
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 128.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 256.0_f32.to_bits());
    assert_eq!(read_u32(&out, 80) & 1, 0);

    // Stops, then a valid LINEAR window. The earlier unsupported choice
    // wins, and the later valid one cannot launder it.
    let mut viewport = video();
    let mut stops_then_valid = Vec::new();
    set_colormap(&mut stops_then_valid, true);
    set_window(&mut stops_then_valid, 20.0, 40.0, 0);
    assert_eq!(
        viewport.apply_commands(&stops_then_valid),
        Err(CommandError::Unavailable)
    );
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 128.0_f32.to_bits());

    // SIGMOID, then an invalid LINEAR width. The earlier unsupported
    // choice still wins over the later width refusal.
    let mut viewport = video();
    let mut sigmoid_then_zero = Vec::new();
    set_window(&mut sigmoid_then_zero, 30.0, 50.0, 2);
    set_window(&mut sigmoid_then_zero, 10.0, 0.0, 0);
    assert_eq!(
        viewport.apply_commands(&sigmoid_then_zero),
        Err(CommandError::Unavailable)
    );
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_u32(&out, 80) & 1, 0);
    assert!(viewport.is_video(), "a refusal never rewrites the policy");

    // A same-command unsupported window with width 0 keeps the existing
    // presentation refusal, not the policy refusal.
    let mut viewport = video();
    let mut soft_zero = Vec::new();
    set_window(&mut soft_zero, 30.0, 0.0, 2);
    assert_eq!(
        viewport.apply_commands(&soft_zero),
        Err(CommandError::InvalidWindow)
    );
    let mut exact_zero = Vec::new();
    set_window(&mut exact_zero, 30.0, 0.0, 1);
    assert_eq!(
        viewport.apply_commands(&exact_zero),
        Err(CommandError::InvalidWindow)
    );
    assert!(viewport.write_state(&mut out).is_ok());
    assert_eq!(read_f32(&out, 64).to_bits(), 128.0_f32.to_bits());
    assert_eq!(read_f32(&out, 68).to_bits(), 256.0_f32.to_bits());
}

/// The generic modes are unchanged: SIGMOID, LINEAR_EXACT and Stops still
/// apply on a generic viewport, and its defaults are still the identity
/// constructor's.
#[test]
fn generic_viewports_keep_sigmoid_linear_exact_and_stops() {
    let mut viewport = ordinary();
    let mut bytes = Vec::new();
    set_window(&mut bytes, 10.0, 20.0, 1);
    set_window(&mut bytes, 30.0, 50.0, 2);
    set_colormap(&mut bytes, true);
    assert_eq!(viewport.apply_commands(&bytes), Ok(3));
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((30.0, 50.0, VoiFunction::Sigmoid))
    );
    assert_eq!(viewport.presentation().colormap(), Colormap::Stops);
}

#[test]
fn frame_aspect_transaction_fits_literal_corners_and_replays_actual_reset_order() {
    // PS3.3 10.7.1.3: row2/column1 makes the4x4 raster4x8 physical units.
    let mut viewport = ordinary();
    let mut bytes = Vec::new();
    fit(&mut bytes, 400.0, 400.0, 4, 4);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&bytes, 4, 4, 2.0, 1.0),
        Ok(1)
    );
    let actual = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (100.0_f64.to_bits(), 0.0_f64.to_bits())
    );
    let actual = viewport.view().image_to_canvas(4.0, 4.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (300.0_f64.to_bits(), 400.0_f64.to_bits())
    );
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&bytes, 4, 4, 1.0, 2.0),
        Ok(1)
    );
    let actual = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (0.0_f64.to_bits(), 100.0_f64.to_bits())
    );
    let actual = viewport.view().image_to_canvas(4.0, 4.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (400.0_f64.to_bits(), 300.0_f64.to_bits())
    );
    let mut rotated = Vec::new();
    header(&mut rotated, 4, 8);
    rotated.extend_from_slice(&core::f64::consts::FRAC_PI_2.to_le_bytes());
    assert_eq!(viewport.apply_commands(&rotated), Ok(1));
    let mut reset = Vec::new();
    header(&mut reset, 4, 8);
    reset.extend_from_slice(&0.0_f64.to_le_bytes());
    fit(&mut reset, 400.0, 400.0, 4, 4);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&reset, 4, 4, 2.0, 1.0),
        Ok(2)
    );
    let actual = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (100.0_f64.to_bits(), 0.0_f64.to_bits())
    );
    let mut gesture = Vec::new();
    pan(&mut gesture, 10.0, -20.0);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&gesture, 4, 4, 2.0, 1.0),
        Ok(1)
    );
    let actual = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    assert_eq!(
        (actual.0.to_bits(), actual.1.to_bits()),
        (110.0_f64.to_bits(), (-20.0_f64).to_bits())
    );
}

fn zoom(out: &mut Vec<u8>, factor: f64) {
    header(out, 3, 8);
    out.extend_from_slice(&factor.to_le_bytes());
}

/// F-300 AC8 and the lead's pan and zoom decision. An installed VOI LUT item
/// refuses only a window-setting batch on the frame aspect route. Fit, pan
/// and zoom apply under it and leave stage 2 the table.
#[test]
fn frame_aspect_pan_and_zoom_apply_under_a_voi_lut_and_a_window_is_refused() {
    let mut viewport = voi_sequence();
    let table = viewport.presentation().chain().clone();
    let mut gesture = Vec::new();
    fit(&mut gesture, 400.0, 400.0, 4, 4);
    pan(&mut gesture, 10.0, 0.0);
    zoom(&mut gesture, 2.0);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&gesture, 4, 4, 1.0, 1.0),
        Ok(3)
    );
    assert_eq!(viewport.presentation().chain(), &table);
    let moved = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    let camera = (moved.0.to_bits(), moved.1.to_bits());
    assert_ne!(camera, (0.0_f64.to_bits(), 0.0_f64.to_bits()));

    // The window batch is refused whole: neither its pan nor its window
    // lands, and stage 2 is still the table.
    let mut windowed = Vec::new();
    pan(&mut windowed, 5.0, 5.0);
    set_window(&mut windowed, 40.0, 400.0, 0);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&windowed, 4, 4, 1.0, 1.0),
        Err(CommandError::Sequence)
    );
    assert_eq!(viewport.presentation().chain(), &table);
    let after = viewport.view().image_to_canvas(0.0, 0.0, 4, 4);
    assert_eq!((after.0.to_bits(), after.1.to_bits()), camera);
}

/// A Modality LUT Sequence at stage 1 never blocks the aspect route: a
/// window still applies after it, PS3.3 C.11.2.1.2.
#[test]
fn frame_aspect_applies_a_window_after_a_modality_lut() {
    let table = lut(vec![1.0, 2.0, 3.0]);
    let built = ModalityTransform::new(Some(table), Some(9.0), Some(99.0));
    assert!(built.is_ok());
    let modality = match built {
        Ok(value) => value,
        Err(_) => unreachable!("modality sequence is in domain"),
    };
    let mut viewport = stack(chain(modality, window(None, 1.0)));
    let mut bytes = Vec::new();
    fit(&mut bytes, 400.0, 400.0, 4, 4);
    pan(&mut bytes, 10.0, 0.0);
    set_window(&mut bytes, 40.0, 400.0, 0);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&bytes, 4, 4, 1.0, 1.0),
        Ok(3)
    );
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((40.0, 400.0, VoiFunction::Linear))
    );
}

/// F-300 review pass 2, D1. A table no frame owns is never installed: an
/// unbound item that the resolver would keep refuses the restore and changes
/// nothing, and one it strips takes the resolver's window, centre 40 width
/// 400 LINEAR, in its place.
#[test]
fn an_unbound_snapshot_table_is_never_installed() {
    let source = voi_sequence();
    let built = source.snapshot();
    assert!(built.is_ok());
    let bytes = built.unwrap_or_default();
    let mut viewport = ordinary();
    let before = viewport.presentation().chain().clone();
    assert_eq!(
        viewport.restore_bound(&bytes, |binding| {
            assert!(binding.is_none());
            Ok(None)
        }),
        Err(SnapshotError::ChainUnavailable)
    );
    assert_eq!(viewport.presentation().chain(), &before);
    assert_eq!(
        viewport.restore_bound(&bytes, |_| Ok(Some((40.0, 400.0, VoiFunction::Linear)))),
        Ok(None)
    );
    assert!(viewport.presentation().chain().voi().lut().is_none());
    assert_eq!(
        viewport.presentation().chain().voi().window(),
        Some((40.0, 400.0, VoiFunction::Linear))
    );
}

/// F-300 review pass 4, N1. Version 1 names `voiBinding` as an optional
/// binding object. An explicit `null` is not one, so the Rust reader refuses
/// it as `Json`, the code the TypeScript `parseSnapshot` gives, and the
/// viewport is unchanged.
#[test]
fn a_null_voi_binding_is_refused() {
    let built = ordinary().snapshot();
    assert!(built.is_ok());
    let text = String::from_utf8(built.unwrap_or_default()).unwrap_or_default();
    let Some(body) = text.strip_suffix('}') else {
        unreachable!("a JSON object")
    };
    let with_null = format!("{body},\"voiBinding\":null}}");
    let mut viewport = voi_sequence();
    let before = viewport.presentation().chain().clone();
    assert_eq!(
        viewport.restore(with_null.as_bytes()),
        Err(SnapshotError::Json)
    );
    assert_eq!(
        viewport.restore_bound(with_null.as_bytes(), |_| Ok(None)),
        Err(SnapshotError::Json)
    );
    assert_eq!(viewport.presentation().chain(), &before);
    assert_eq!(viewport.restore(text.as_bytes()), Ok(()));
}

#[test]
fn frame_aspect_refusals_and_empty_batch_leave_all_staged_state_unchanged() {
    let mut viewport = ordinary();
    let mut initial = Vec::new();
    fit(&mut initial, 400.0, 400.0, 4, 4);
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&initial, 4, 4, 2.0, 1.0),
        Ok(1)
    );
    let snapshot = viewport
        .snapshot()
        .unwrap_or_else(|_| unreachable!("finite fixture"));
    let flags = viewport.flags();
    let generation = viewport.generation();
    let mut wrong_extent = Vec::new();
    fit(&mut wrong_extent, 400.0, 400.0, 5, 4);
    let mut bad_fit = Vec::new();
    fit(&mut bad_fit, 0.0, 400.0, 4, 4);
    let mut underflow_map = Vec::new();
    fit(&mut underflow_map, 1e50, 1e50, 4, 4);
    let mut overflow_map = Vec::new();
    fit(&mut overflow_map, 1e-50, 1e-50, 4, 4);
    let mut bad_window = Vec::new();
    pan(&mut bad_window, 9.0, 8.0);
    set_window(&mut bad_window, 40.0, 0.0, 0);
    let mut selection = Vec::new();
    scroll(&mut selection, 1);
    let mut no_move_selection = Vec::new();
    scroll(&mut no_move_selection, 0);
    for bytes in [
        wrong_extent,
        bad_fit,
        underflow_map,
        overflow_map,
        bad_window,
        selection,
        no_move_selection,
    ] {
        assert!(
            viewport
                .apply_frame_commands_with_aspect(&bytes, 4, 4, 2.0, 1.0)
                .is_err()
        );
        assert_eq!(viewport.snapshot().ok().as_ref(), Some(&snapshot));
        assert_eq!(viewport.flags(), flags);
        assert_eq!(viewport.generation(), generation);
    }
    assert_eq!(
        viewport.apply_frame_commands_with_aspect(&[], 4, 4, 1.0, 2.0),
        Ok(0)
    );
    assert_eq!(viewport.snapshot().ok().as_ref(), Some(&snapshot));
    assert!(
        viewport
            .apply_frame_commands_with_aspect(&initial, 4, 4, 1e308, 1.0)
            .is_err()
    );
    assert_eq!(viewport.snapshot().ok().as_ref(), Some(&snapshot));
    let mut huge = View::new();
    huge.set_zoom(ocelli_viewport::view::Zoom::new(1e50));
    assert!(huge.checked_camera_matrix(4, 4).is_err());
    assert!(huge.camera_matrix(4, 4).into_iter().all(f32::is_finite));
}
