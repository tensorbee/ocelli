//! Cache identity for the CPU stack raster, F-325.
//!
//! Every test here draws with a reused [`CpuRaster`], changes exactly one
//! input between two draws, and compares the second frame byte for byte with
//! the frame a freshly constructed raster draws for the same final state. A
//! cache that serves an entry built for another input fails the comparison,
//! so the assertion is exact equality and not a tolerance.
//!
//! The source is a non-constant 512 by 512 frame so a changed window, a
//! changed geometry or a changed colormap reaches the bytes. Only the crate's
//! public API is used.

use ocelli_core::{Canvas, Pt, Stored};
use ocelli_pixel::{
    LutChain, LutDescriptor, MaskDisplay, ModalityTransform, PhotometricInterpretation,
    PresentationLutEvidence, PresentationMask, VoiFunction, VoiTransform,
};
use ocelli_render::{CpuRaster, RasterGrid, RasterQuality};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::{Radians, View, Zoom};
use std::rc::Rc;

const SIDE: u32 = 512;

/// The final state of a raster, so a fresh one can be built to match it.
#[derive(Clone)]
struct RasterState {
    css: [f64; 2],
    dpr: f64,
    interpolation: u32,
    mask: Option<Rc<PresentationMask>>,
}

impl RasterState {
    fn new() -> Self {
        Self {
            css: [f64::from(SIDE), f64::from(SIDE)],
            dpr: 1.0,
            interpolation: 0,
            mask: None,
        }
    }
}

fn chain(center: f32, width: f32, function: VoiFunction) -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    assert!(modality.is_ok());
    let Ok(modality) = modality else {
        unreachable!("slope and intercept are finite");
    };
    let voi = VoiTransform::new(None, &[center], &[width], 0, function, 0.0, 255.0);
    assert!(voi.is_ok());
    let Ok(voi) = voi else {
        unreachable!("the window is inside the VOI domain");
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("the monochrome chain is in domain"),
    }
}

/// A LINEAR window spanning the stored range, so the display bytes spread
/// across 0 to 255 instead of saturating.
fn windowed(center: f32, width: f32, function: VoiFunction) -> Presentation {
    Presentation::new(
        chain(center, width, function),
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
}

/// A 4096-entry 8-bit VOI LUT that ramps stored 0 to 4095 onto 0 to 255.
fn voi_lut() -> LutDescriptor {
    let values = (0..4096_u32)
        .map(|value| f32::from(u16::try_from(value / 16).unwrap_or(0)))
        .collect();
    let built = LutDescriptor::new(4096, 0, 8, values);
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("the ramp is an 8-bit LUT with integral values"),
    }
}

/// A 4096-entry 8-bit VOI LUT with [`voi_lut`]'s entry count and descriptor
/// fields, whose table maps every sample the other way. The two differ only
/// in their LUT Data, which is what a key naming the buffer must detect.
fn voi_lut_reversed() -> LutDescriptor {
    let values = (0..4096_u32)
        .map(|value| f32::from(u16::try_from(255 - value / 16).unwrap_or(0)))
        .collect();
    let built = LutDescriptor::new(4096, 0, 8, values);
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("the ramp is an 8-bit LUT with integral values"),
    }
}

fn samples(columns: u32, rows: u32, seed: u32) -> Vec<Stored> {
    let mut out =
        Vec::with_capacity(usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0));
    for y in 0..rows {
        for x in 0..columns {
            let value = (x
                .wrapping_mul(7)
                .wrapping_add(y.wrapping_mul(13))
                .wrapping_add(seed))
                % 4096;
            out.push(Stored(f32::from(u16::try_from(value).unwrap_or(0))));
        }
    }
    out
}

fn fitted(columns: u32, rows: u32) -> View {
    let mut view = View::new();
    view.fit(f64::from(SIDE), f64::from(SIDE), columns, rows);
    view
}

/// A mask over every third source texel, so the masked frame mixes mask bytes
/// with table bytes and is not a constant fill.
fn mask(columns: u32, rows: u32) -> PresentationMask {
    let pixels = columns * rows;
    let bytes = usize::try_from(pixels.div_ceil(8)).unwrap_or(usize::MAX);
    let mut overlay = vec![0_u8; bytes];
    for pixel in 0..pixels {
        let x = pixel % columns;
        let y = pixel / columns;
        if (x + y).is_multiple_of(3)
            && let Some(byte) = overlay.get_mut(usize::try_from(pixel / 8).unwrap_or(usize::MAX))
        {
            *byte |= 1 << (pixel % 8);
        }
    }
    let built = PresentationMask::new(
        columns,
        rows,
        Some(overlay.into_boxed_slice()),
        None,
        MaskDisplay::PValue(65_535),
        None,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("the mask matches the source grid"),
    }
}

fn open_raster(state: &RasterState) -> CpuRaster {
    let built = CpuRaster::open(state.css[0], state.css[1], state.dpr);
    assert!(built.is_ok());
    let Ok(mut raster) = built else {
        unreachable!("the canvas inputs are finite and positive");
    };
    assert!(raster.set_interpolation(state.interpolation).is_ok());
    if let Some(mask) = state.mask.clone() {
        raster.set_mask(Some(mask));
    }
    assert!(raster.reserve_source(SIDE, SIDE).is_ok());
    raster
}

/// One settled draw. `invalidate` is what a session does when a presentation
/// input changes, because the raster does not see the presentation itself.
fn draw(
    raster: &mut CpuRaster,
    view: &View,
    presentation: &Presentation,
    stored: &[Stored],
    source: [u32; 2],
) -> Vec<u8> {
    let target = raster.device();
    let bytes = usize::try_from(target[0])
        .unwrap_or(0)
        .saturating_mul(usize::try_from(target[1]).unwrap_or(0))
        .saturating_mul(4);
    let mut out = vec![0_u8; bytes];
    raster.invalidate();
    let generation = raster.generation();
    let drawn = raster.raster_into(
        view,
        presentation,
        stored,
        RasterGrid { source, target },
        RasterQuality::Settled { generation },
        &mut out,
    );
    assert!(drawn.is_ok());
    match drawn {
        Ok(result) => {
            assert!(result.wrote);
            assert_eq!(result.extent, target);
        }
        Err(_) => unreachable!("asserted immediately above"),
    }
    out
}

fn fresh_draw(
    state: &RasterState,
    view: &View,
    presentation: &Presentation,
    stored: &[Stored],
    source: [u32; 2],
) -> Vec<u8> {
    let mut raster = open_raster(state);
    draw(&mut raster, view, presentation, stored, source)
}

#[test]
fn the_same_state_twice_writes_the_same_bytes() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let first = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let second = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_eq!(first, second);
    assert_eq!(
        first,
        fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE])
    );
}

#[test]
fn a_window_centre_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(
        presentation
            .set_window(1024.0, 4096.0, VoiFunction::Linear)
            .is_ok()
    );
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(
        &state,
        &view,
        &windowed(1024.0, 4096.0, VoiFunction::Linear),
        &stored,
        [SIDE, SIDE],
    );
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_window_width_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(
        presentation
            .set_window(2048.0, 2048.0, VoiFunction::Linear)
            .is_ok()
    );
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(
        &state,
        &view,
        &windowed(2048.0, 2048.0, VoiFunction::Linear),
        &stored,
        [SIDE, SIDE],
    );
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_linear_exact_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 8.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(
        presentation
            .set_window(2048.0, 8.0, VoiFunction::LinearExact)
            .is_ok()
    );
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(
        &state,
        &view,
        &windowed(2048.0, 8.0, VoiFunction::LinearExact),
        &stored,
        [SIDE, SIDE],
    );
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_sigmoid_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::LinearExact);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(
        presentation
            .set_window(2048.0, 4096.0, VoiFunction::Sigmoid)
            .is_ok()
    );
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(
        &state,
        &view,
        &windowed(2048.0, 4096.0, VoiFunction::Sigmoid),
        &stored,
        [SIDE, SIDE],
    );
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn installing_and_removing_a_voi_lut_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let windowed_frame = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);

    assert!(presentation.install_voi_lut(voi_lut()).is_ok());
    let with_lut = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(fresh_presentation.install_voi_lut(voi_lut()).is_ok());
    let fresh_lut = fresh_draw(&state, &view, &fresh_presentation, &stored, [SIDE, SIDE]);
    assert_ne!(windowed_frame, with_lut);
    assert_eq!(with_lut, fresh_lut);

    assert!(
        presentation
            .remove_voi_lut(2048.0, 4096.0, VoiFunction::Linear)
            .is_ok()
    );
    let removed = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh_window = fresh_draw(
        &state,
        &view,
        &windowed(2048.0, 4096.0, VoiFunction::Linear),
        &stored,
        [SIDE, SIDE],
    );
    assert_eq!(removed, windowed_frame);
    assert_eq!(removed, fresh_window);
}

#[test]
fn a_voi_lut_replacement_at_the_same_shape_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    assert!(presentation.install_voi_lut(voi_lut()).is_ok());
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    // Same entry count, first mapped input and bits per entry, different
    // LUT Data. A key that ignores the data would keep the old entries.
    assert!(presentation.install_voi_lut(voi_lut_reversed()).is_ok());
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(
        fresh_presentation
            .install_voi_lut(voi_lut_reversed())
            .is_ok()
    );
    let fresh = fresh_draw(&state, &view, &fresh_presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn an_invert_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(presentation.set_invert(true).is_ok());
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(fresh_presentation.set_invert(true).is_ok());
    let fresh = fresh_draw(&state, &view, &fresh_presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_colormap_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    presentation.set_colormap(Colormap::Stops);
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    fresh_presentation.set_colormap(Colormap::Stops);
    let fresh = fresh_draw(&state, &view, &fresh_presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_source_content_change_at_the_same_shape_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let first_samples = samples(SIDE, SIDE, 0);
    let second_samples = samples(SIDE, SIDE, 1000);
    let mut raster = open_raster(&state);
    let before = draw(
        &mut raster,
        &view,
        &presentation,
        &first_samples,
        [SIDE, SIDE],
    );
    let after = draw(
        &mut raster,
        &view,
        &presentation,
        &second_samples,
        [SIDE, SIDE],
    );
    let fresh = fresh_draw(&state, &view, &presentation, &second_samples, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_source_shape_change_is_not_served_from_the_geometry() {
    let state = RasterState::new();
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let square = samples(SIDE, SIDE, 0);
    let wide = samples(320, 240, 0);
    let mut raster = open_raster(&state);
    let before = draw(
        &mut raster,
        &fitted(SIDE, SIDE),
        &presentation,
        &square,
        [SIDE, SIDE],
    );
    let view = fitted(320, 240);
    let after = draw(&mut raster, &view, &presentation, &wide, [320, 240]);
    let fresh = fresh_draw(&state, &view, &presentation, &wide, [320, 240]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_target_extent_change_is_not_served_from_the_geometry() {
    let mut state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    state.css = [256.0, 128.0];
    assert!(raster.resize(state.css[0], state.css[1], state.dpr).is_ok());
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_zoom_change_is_not_served_from_the_geometry() {
    let state = RasterState::new();
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let mut view = fitted(SIDE, SIDE);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    view.set_zoom(Zoom::new(2.0));
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_view = fitted(SIDE, SIDE);
    fresh_view.set_zoom(Zoom::new(2.0));
    let fresh = fresh_draw(&state, &fresh_view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_pan_change_is_not_served_from_the_geometry() {
    let state = RasterState::new();
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let mut view = fitted(SIDE, SIDE);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    assert!(view.set_pan(Pt::<Canvas>::new(37.0, 11.0, 0.0)).is_ok());
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let mut fresh_view = fitted(SIDE, SIDE);
    assert!(
        fresh_view
            .set_pan(Pt::<Canvas>::new(37.0, 11.0, 0.0))
            .is_ok()
    );
    let fresh = fresh_draw(&state, &fresh_view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn a_dpr_change_is_not_served_from_the_geometry() {
    let mut state = RasterState::new();
    state.css = [256.0, 256.0];
    let mut view = View::new();
    view.fit(state.css[0], state.css[1], SIDE, SIDE);
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    state.dpr = 2.0;
    assert!(raster.set_device_pixel_ratio(state.dpr).is_ok());
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

#[test]
fn an_interpolation_change_is_not_served_from_the_table() {
    let mut state = RasterState::new();
    let mut view = fitted(SIDE, SIDE);
    // A non-integer scale puts each target centre between four source texels,
    // so Nearest and Linear cannot agree and the change reaches the bytes.
    view.set_zoom(Zoom::new(1.5));
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let nearest = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    state.interpolation = 1;
    assert!(raster.set_interpolation(state.interpolation).is_ok());
    assert!(raster.reserve_source(SIDE, SIDE).is_ok());
    let linear = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh_linear = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(nearest, linear);
    assert_eq!(linear, fresh_linear);

    state.interpolation = 0;
    assert!(raster.set_interpolation(state.interpolation).is_ok());
    let back = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh_nearest = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_eq!(back, nearest);
    assert_eq!(back, fresh_nearest);
}

#[test]
fn a_mask_change_is_not_served_from_the_table() {
    let mut state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let plain = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    state.mask = Some(Rc::new(mask(SIDE, SIDE)));
    raster.set_mask(state.mask.clone());
    let masked = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh_masked = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(plain, masked);
    assert_eq!(masked, fresh_masked);

    state.mask = None;
    raster.set_mask(None);
    let cleared = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh_plain = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_eq!(cleared, plain);
    assert_eq!(cleared, fresh_plain);
}

/// A replacement LUT whose values buffer may land where a dropped one was.
///
/// The allocator is free to reuse the address or not, and the test reports
/// which happened. It passes either way only because the descriptor's unique
/// identity changes the table key even when the address does not. With a
/// constant identity the second draw is served the first LUT's entries and
/// the comparison against a fresh raster fails.
#[test]
fn a_reallocated_lut_at_a_freed_address_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);

    let mut presentation_a = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(presentation_a.install_voi_lut(voi_lut()).is_ok());
    let Some(lut_a) = presentation_a.chain().voi().lut() else {
        unreachable!("the item was installed");
    };
    let address_a = lut_a.values().as_ptr().addr();
    let before = draw(&mut raster, &view, &presentation_a, &stored, [SIDE, SIDE]);
    drop(presentation_a);

    // Build the replacement's values first, immediately after the drop, so a
    // last-in-first-out allocator can hand back the freed chunk. The
    // descriptor's own inputs buffer is allocated after this one.
    let lut_b = voi_lut_reversed();
    let address_b = lut_b.values().as_ptr().addr();
    let reused = address_a == address_b;
    println!("LUT values buffer address reused: {reused} ({address_a:#x} -> {address_b:#x})");

    let mut presentation_b = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(presentation_b.install_voi_lut(lut_b).is_ok());
    // `draw` calls `invalidate`, which only marks the frame dirty. It does
    // not call `invalidate_table`, so the table key alone must reject the
    // replacement.
    let after = draw(&mut raster, &view, &presentation_b, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(&state, &view, &presentation_b, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh, "address reused: {reused}");
}

/// A draw after the explicit invalidation hook matches a fresh draw.
///
/// A same-shape replacement changes the identity too, so this exercises the
/// explicit call rather than proving it is the only thing that saves the
/// frame. The next draw must repopulate every entry the replacement needs.
#[test]
fn a_draw_after_invalidate_table_matches_a_fresh_draw() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    assert!(presentation.install_voi_lut(voi_lut()).is_ok());
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);

    assert!(presentation.install_voi_lut(voi_lut_reversed()).is_ok());
    raster.invalidate_table();
    let after = draw(&mut raster, &view, &presentation, &stored, [SIDE, SIDE]);
    let fresh = fresh_draw(&state, &view, &presentation, &stored, [SIDE, SIDE]);
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

/// The base state for the isolated geometry tests: a 64 by 64 CSS raster at
/// ratio one, drawing Linear so every draw reads the cached geometry.
fn geometry_state() -> RasterState {
    let mut state = RasterState::new();
    state.css = [64.0, 64.0];
    state.interpolation = 1;
    state
}

/// A view fitted to the base raster's CSS box over the 512 by 512 source.
fn geometry_view() -> View {
    let mut view = View::new();
    view.fit(64.0, 64.0, SIDE, SIDE);
    view
}

/// One draw at an explicit target extent and quality.
///
/// The isolated geometry tests need a target below the settled device extent
/// for the device and target cases, and `Interacting` is the quality the gate
/// accepts for a reduced target.
fn draw_at(
    raster: &mut CpuRaster,
    view: &View,
    presentation: &Presentation,
    stored: &[Stored],
    source: [u32; 2],
    target: [u32; 2],
    quality: RasterQuality,
) -> Vec<u8> {
    let bytes = usize::try_from(target[0])
        .unwrap_or(0)
        .saturating_mul(usize::try_from(target[1]).unwrap_or(0))
        .saturating_mul(4);
    let mut out = vec![0_u8; bytes];
    raster.invalidate();
    let drawn = raster.raster_into(
        view,
        presentation,
        stored,
        RasterGrid { source, target },
        quality,
        &mut out,
    );
    assert!(drawn.is_ok());
    match drawn {
        Ok(result) => {
            assert!(result.wrote);
            assert_eq!(result.extent, target);
        }
        Err(_) => unreachable!("asserted immediately above"),
    }
    out
}

fn fresh_draw_at(
    state: &RasterState,
    view: &View,
    presentation: &Presentation,
    stored: &[Stored],
    source: [u32; 2],
    target: [u32; 2],
    quality: RasterQuality,
) -> Vec<u8> {
    let mut raster = open_raster(state);
    draw_at(
        &mut raster,
        view,
        presentation,
        stored,
        source,
        target,
        quality,
    )
}

/// Prove that one changed geometry key field alone rebuilds the geometry.
///
/// The source grid, the presentation and the stored samples are held for both
/// draws. The caller passes the same view and target unless the field under
/// test is the one that changes, so the key differs in exactly one field. A
/// cache that serves the first draw's geometry fails the byte comparison with
/// the fresh raster.
fn assert_one_field_rebuilds(
    base: &RasterState,
    before_view: &View,
    before_target: [u32; 2],
    after: &RasterState,
    after_view: &View,
    after_target: [u32; 2],
    change_raster: impl FnOnce(&mut CpuRaster),
) {
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(base);
    let before = draw_at(
        &mut raster,
        before_view,
        &presentation,
        &stored,
        [SIDE, SIDE],
        before_target,
        RasterQuality::Interacting,
    );
    change_raster(&mut raster);
    let after_bytes = draw_at(
        &mut raster,
        after_view,
        &presentation,
        &stored,
        [SIDE, SIDE],
        after_target,
        RasterQuality::Interacting,
    );
    let fresh = fresh_draw_at(
        after,
        after_view,
        &presentation,
        &stored,
        [SIDE, SIDE],
        after_target,
        RasterQuality::Interacting,
    );
    assert_ne!(before, after_bytes);
    assert_eq!(after_bytes, fresh);
}

/// Only the ratio changes: the device extent stays 400 by 400 because the CSS
/// box doubles from 200 to 400 as the ratio halves from 2 to 1.
#[test]
fn a_device_pixel_ratio_change_alone_is_not_served_from_the_geometry() {
    let mut base = geometry_state();
    base.css = [200.0, 200.0];
    base.dpr = 2.0;
    let mut view = View::new();
    view.fit(200.0, 200.0, SIDE, SIDE);
    let mut after = geometry_state();
    after.css = [400.0, 400.0];
    after.dpr = 1.0;
    assert_one_field_rebuilds(
        &base,
        &view,
        [400, 400],
        &after,
        &view,
        [400, 400],
        |raster| {
            assert!(raster.resize(400.0, 400.0, 1.0).is_ok());
        },
    );
}

/// Only the device extent changes: the target stays 32 by 32 and the ratio
/// stays one, while the CSS box grows from 64 to 65.
#[test]
fn a_device_extent_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after = geometry_state();
    after.css = [65.0, 65.0];
    assert_one_field_rebuilds(&base, &view, [32, 32], &after, &view, [32, 32], |raster| {
        assert!(raster.resize(65.0, 65.0, 1.0).is_ok());
    });
}

/// Only the target extent changes: the device stays 64 by 64 and the view is
/// the same, while the reduced target halves from 64 to 32.
#[test]
fn a_target_extent_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &view, [32, 32], |_| {});
}

#[test]
fn a_rotation_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_rotation(Radians::new(0.4));
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_horizontal_flip_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_flip_horizontal(true);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_vertical_flip_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_flip_vertical(true);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_zoom_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_zoom(Zoom::new(1.5));
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_horizontal_pan_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    assert!(after_view.set_pan(Pt::<Canvas>::new(3.0, 0.0, 0.0)).is_ok());
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_vertical_pan_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    assert!(after_view.set_pan(Pt::<Canvas>::new(0.0, 5.0, 0.0)).is_ok());
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_column_spacing_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_spacing(2.0, 1.0);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_row_spacing_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_spacing(1.0, 2.0);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_column_shift_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_index_shift(5.0, 0.0);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

#[test]
fn a_row_shift_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let view = geometry_view();
    let mut after_view = view;
    after_view.set_index_shift(0.0, 5.0);
    assert_one_field_rebuilds(&base, &view, [64, 64], &base, &after_view, [64, 64], |_| {});
}

/// Only the horizontal anchor changes: both views are fitted at scale one,
/// and the wider canvas moves `anchor_x` from 2 to 4 while `anchor_y` and
/// `fit_scale` stay put.
#[test]
fn a_column_anchor_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let mut before_view = View::new();
    before_view.fit(4.0, 2.0, 2, 2);
    let mut after_view = View::new();
    after_view.fit(8.0, 2.0, 2, 2);
    assert_one_field_rebuilds(
        &base,
        &before_view,
        [64, 64],
        &base,
        &after_view,
        [64, 64],
        |_| {},
    );
}

/// Only the vertical anchor changes: both views are fitted at scale one,
/// and the taller canvas moves `anchor_y` from 2 to 4 while `anchor_x` and
/// `fit_scale` stay put.
#[test]
fn a_row_anchor_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let mut before_view = View::new();
    before_view.fit(2.0, 4.0, 2, 2);
    let mut after_view = View::new();
    after_view.fit(2.0, 8.0, 2, 2);
    assert_one_field_rebuilds(
        &base,
        &before_view,
        [64, 64],
        &base,
        &after_view,
        [64, 64],
        |_| {},
    );
}

/// Only `fit_scale` changes: the two fits share the anchor at (2, 1) and
/// differ because the second fits a 4 by 4 grid into the same 4 by 2 box, so
/// the scale halves from 1 to 0.5 while the drawn source grid stays 512.
#[test]
fn a_fit_scale_change_alone_is_not_served_from_the_geometry() {
    let base = geometry_state();
    let mut before_view = View::new();
    before_view.fit(4.0, 2.0, 2, 2);
    let mut after_view = View::new();
    after_view.fit(4.0, 2.0, 4, 4);
    assert_one_field_rebuilds(
        &base,
        &before_view,
        [64, 64],
        &base,
        &after_view,
        [64, 64],
        |_| {},
    );
}

/// Only the source extent changes: the view, target, device extent and ratio
/// are held, while the grid halves from 512 by 512 to 256 by 256.
#[test]
fn a_source_extent_change_alone_is_not_served_from_the_geometry() {
    let state = geometry_state();
    let view = geometry_view();
    let presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let square = samples(SIDE, SIDE, 0);
    let half = samples(256, 256, 0);
    let mut raster = open_raster(&state);
    let before = draw_at(
        &mut raster,
        &view,
        &presentation,
        &square,
        [SIDE, SIDE],
        [64, 64],
        RasterQuality::Interacting,
    );
    let after = draw_at(
        &mut raster,
        &view,
        &presentation,
        &half,
        [256, 256],
        [64, 64],
        RasterQuality::Interacting,
    );
    let fresh = fresh_draw_at(
        &state,
        &view,
        &presentation,
        &half,
        [256, 256],
        [64, 64],
        RasterQuality::Interacting,
    );
    assert_ne!(before, after);
    assert_eq!(after, fresh);
}

/// A monochrome presentation with every stage 1 and VOI input named.
fn rescaled(slope: f32, intercept: f32, ymin: f32, ymax: f32) -> Presentation {
    let modality = ModalityTransform::new(None, Some(slope), Some(intercept));
    assert!(modality.is_ok());
    let Ok(modality) = modality else {
        unreachable!("slope and intercept are finite");
    };
    let voi = VoiTransform::new(
        None,
        &[2048.0],
        &[4096.0],
        0,
        VoiFunction::Linear,
        ymin,
        ymax,
    );
    assert!(voi.is_ok());
    let Ok(voi) = voi else {
        unreachable!("the window is inside the VOI domain");
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    let Ok(chain) = built else {
        unreachable!("the monochrome chain is in domain");
    };
    Presentation::new(
        chain,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
}

/// Two settled draws on one raster, the second compared with a fresh raster.
fn assert_table_rebuilds(label: &str, first: &Presentation, second: &Presentation) {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut raster = open_raster(&state);
    let before = draw(&mut raster, &view, first, &stored, [SIDE, SIDE]);
    let after = draw(&mut raster, &view, second, &stored, [SIDE, SIDE]);
    assert_ne!(before, after, "{label}: the change reaches the bytes");
    assert_eq!(
        after,
        fresh_draw(&state, &view, second, &stored, [SIDE, SIDE]),
        "{label}: the table served the previous presentation"
    );
}

/// A monochrome presentation whose stage 1 is a 4096-entry 16-bit Modality
/// LUT, PS3.3 C.11.1, forward or reversed over the stored range.
fn modality_lut(reversed: bool) -> Presentation {
    let values = (0..4096_u32)
        .map(|value| {
            let entry = if reversed { 4095 - value } else { value };
            f32::from(u16::try_from(entry).unwrap_or(0))
        })
        .collect();
    let lut = LutDescriptor::new(4096, 0, 16, values);
    assert!(lut.is_ok());
    let Ok(lut) = lut else {
        unreachable!("the ramp is a 16-bit LUT with integral values");
    };
    let modality = ModalityTransform::new(Some(lut), None, None);
    assert!(modality.is_ok());
    let Ok(modality) = modality else {
        unreachable!("a Modality LUT needs no rescale");
    };
    let voi = VoiTransform::new(
        None,
        &[2048.0],
        &[4096.0],
        0,
        VoiFunction::Linear,
        0.0,
        255.0,
    );
    assert!(voi.is_ok());
    let Ok(voi) = voi else {
        unreachable!("the window is inside the VOI domain");
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    let Ok(chain) = built else {
        unreachable!("the monochrome chain is in domain");
    };
    Presentation::new(
        chain,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
}

/// A Modality LUT replaced by one of the same shape and different data is
/// a new table, and so is a rescale replaced by a Modality LUT.
#[test]
fn a_modality_lut_replacement_is_not_served_from_the_table() {
    assert_table_rebuilds(
        "modality LUT data",
        &modality_lut(false),
        &modality_lut(true),
    );
    assert_table_rebuilds(
        "rescale to modality LUT",
        &rescaled(1.0, 0.0, 0.0, 255.0),
        &modality_lut(true),
    );
}

#[test]
fn a_rescale_slope_change_alone_is_not_served_from_the_table() {
    assert_table_rebuilds(
        "slope",
        &rescaled(1.0, 0.0, 0.0, 255.0),
        &rescaled(2.0, 0.0, 0.0, 255.0),
    );
}

#[test]
fn a_rescale_intercept_change_alone_is_not_served_from_the_table() {
    assert_table_rebuilds(
        "intercept",
        &rescaled(1.0, 0.0, 0.0, 255.0),
        &rescaled(1.0, 512.0, 0.0, 255.0),
    );
}

#[test]
fn an_output_range_minimum_change_alone_is_not_served_from_the_table() {
    assert_table_rebuilds(
        "ymin",
        &rescaled(1.0, 0.0, 0.0, 255.0),
        &rescaled(1.0, 0.0, 64.0, 255.0),
    );
}

#[test]
fn an_output_range_maximum_change_alone_is_not_served_from_the_table() {
    assert_table_rebuilds(
        "ymax",
        &rescaled(1.0, 0.0, 0.0, 255.0),
        &rescaled(1.0, 0.0, 0.0, 128.0),
    );
}

/// One interaction draw into the reduced half-extent grid.
fn draw_interacting(
    raster: &mut CpuRaster,
    view: &View,
    presentation: &Presentation,
    stored: &[Stored],
) -> Vec<u8> {
    let device = raster.device();
    let target = [device[0] / 2, device[1] / 2];
    let bytes = usize::try_from(target[0] * target[1] * 4).unwrap_or(0);
    let mut out = vec![0_u8; bytes];
    let drawn = raster.raster_into(
        view,
        presentation,
        stored,
        RasterGrid {
            source: [SIDE, SIDE],
            target,
        },
        RasterQuality::Interacting,
        &mut out,
    );
    assert!(drawn.is_ok(), "{drawn:?}");
    out
}

/// A window change during an interaction is not served from the table.
///
/// The interaction draw reaches the table through its own call site, not the
/// settled expansion, so a window drag during a pan must rebuild there too.
#[test]
fn an_interacting_window_change_is_not_served_from_the_table() {
    let state = RasterState::new();
    let view = fitted(SIDE, SIDE);
    let stored = samples(SIDE, SIDE, 0);
    let mut presentation = windowed(2048.0, 4096.0, VoiFunction::Linear);
    let mut raster = open_raster(&state);
    let before = draw_interacting(&mut raster, &view, &presentation, &stored);
    assert!(
        presentation
            .set_window(1024.0, 4096.0, VoiFunction::Linear)
            .is_ok()
    );
    let after = draw_interacting(&mut raster, &view, &presentation, &stored);
    let mut fresh = open_raster(&state);
    let expected = draw_interacting(
        &mut fresh,
        &view,
        &windowed(1024.0, 4096.0, VoiFunction::Linear),
        &stored,
    );
    assert_ne!(before, after, "the window change reaches the bytes");
    assert_eq!(
        after, expected,
        "the interaction draw served the previous window"
    );
}
