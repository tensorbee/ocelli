//! F-X003 CPU stack fixtures.
//!
//! Display literals are copied from `ocelli-pixel`'s PS3.3 C.11.2.1 rows.
//! They are not read back from this raster. Grey and Stops index the existing
//! preset tables, which round the address to the nearest code, ties up. The
//! display value itself is asserted before that quantisation.

use ocelli_core::{Canvas, Pt, Stored};
use ocelli_pixel::{
    ColorTransform, ColourWindow, DecodedLayout, DecodedPhotometric, LutChain, LutDescriptor,
    MaskDisplay, ModalityTransform, PaletteColorLut, PhotometricInterpretation, PixelDataEncoding,
    PlanarConfiguration, PresentationLutEvidence, PresentationMask, SampleLayout, VoiFunction,
    VoiTransform,
};
use ocelli_render::{
    CpuRaster, Interpolation, RasterColor, RasterError, RasterGrid, RasterQuality,
};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::{Radians, View, Zoom};
use std::rc::Rc;

const TOLERANCE: f32 = 0.001;

fn require_raster(css_width: f64, css_height: f64, dpr: f64) -> CpuRaster {
    let built = CpuRaster::open(css_width, css_height, dpr);
    assert!(built.is_ok());
    match built {
        Ok(raster) => raster,
        Err(_) => unreachable!("canvas inputs are finite and positive"),
    }
}

fn modality(slope: f32, intercept: f32) -> ModalityTransform {
    let built = ModalityTransform::new(None, Some(slope), Some(intercept));
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("slope and intercept are finite"),
    }
}

fn window(center: f32, width: f32, function: VoiFunction) -> VoiTransform {
    let built = VoiTransform::new(None, &[center], &[width], 0, function, 0.0, 255.0);
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("window is inside the VOI domain"),
    }
}

fn chain(
    slope: f32,
    intercept: f32,
    center: f32,
    width: f32,
    function: VoiFunction,
    photometric: PhotometricInterpretation,
    evidence: PresentationLutEvidence,
) -> LutChain {
    let built = LutChain::new(
        modality(slope, intercept),
        window(center, width, function),
        photometric,
        evidence,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("monochrome chain is in domain"),
    }
}

struct VoiSpec {
    center: f32,
    width: f32,
    function: VoiFunction,
}

fn presentation_with(
    slope: f32,
    intercept: f32,
    voi: VoiSpec,
    photometric: PhotometricInterpretation,
    evidence: PresentationLutEvidence,
    colormap: Colormap,
) -> Presentation {
    Presentation::new(
        chain(
            slope,
            intercept,
            voi.center,
            voi.width,
            voi.function,
            photometric,
            evidence,
        ),
        photometric,
        evidence,
        colormap,
    )
}

fn passthrough() -> Presentation {
    presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 127.5,
            width: 255.0,
            function: VoiFunction::LinearExact,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
}

fn stored(values: &[f32]) -> Vec<Stored> {
    values.iter().copied().map(Stored).collect()
}

fn rgba_at(frame: &[u8], index: usize) -> [u8; 4] {
    let start = index.saturating_mul(4);
    let Some(bytes) = frame.get(start..start.saturating_add(4)) else {
        unreachable!("the frame was sized to the target");
    };
    [
        bytes.first().copied().unwrap_or(0),
        bytes.get(1).copied().unwrap_or(0),
        bytes.get(2).copied().unwrap_or(0),
        bytes.get(3).copied().unwrap_or(0),
    ]
}

fn draw(
    raster: &mut CpuRaster,
    view: &View,
    presentation: &Presentation,
    samples: &[Stored],
    source: [u32; 2],
) -> Vec<u8> {
    let target = raster.device();
    let bytes = usize::try_from(target[0])
        .unwrap_or(0)
        .saturating_mul(usize::try_from(target[1]).unwrap_or(0))
        .saturating_mul(4);
    let mut out = vec![7_u8; bytes];
    let before = raster.allocations();
    let drawn = raster.raster_into(
        view,
        presentation,
        samples,
        RasterGrid { source, target },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(drawn.is_ok());
    match drawn {
        Ok(result) => {
            assert!(result.wrote);
            assert_eq!(result.extent, target);
            assert!(!result.refining);
        }
        Err(_) => unreachable!("asserted immediately above"),
    }
    assert_eq!(raster.allocations(), before);
    out
}

/// Grey-table byte for a passthrough stored value.
///
/// LINEAR_EXACT identity is not an integer in `f32`, and the preset table
/// rounds to the nearest code, ties up, so the channel is `stored` unless the
/// stored value itself is fractional. Neighbouring texels in these fixtures
/// are at least ten apart, and an outside sample is opaque black.
fn assert_grey_near(frame: &[u8], index: usize, stored: u8) {
    let pixel = rgba_at(frame, index);
    assert!(
        pixel[0].abs_diff(stored) <= 1,
        "channel {} against stored {stored}",
        pixel[0]
    );
    assert_eq!(pixel[1], pixel[0]);
    assert_eq!(pixel[2], pixel[0]);
    assert_eq!(pixel[3], 255);
}

fn assert_close(actual: f32, expected: f32) {
    let difference = (actual - expected).abs();
    assert!(
        difference < TOLERANCE,
        "was {actual}, wanted {expected}, difference {difference}"
    );
}

fn assert_display(actual: Result<Option<f32>, RasterError>, expected: f32) {
    assert!(actual.is_ok());
    match actual {
        Ok(Some(value)) => assert_close(value, expected),
        Ok(None) => unreachable!("the sample is inside the image"),
        Err(_) => unreachable!("display_at was asserted ok"),
    }
}

#[test]
fn section_18_3_display_quantizes_to_the_nearest_grey_byte() {
    // PS3.3 C.11.2.1.2 and C.11.2.1.3.2 at centre 40, width 400, output 0..255.
    // Both centre rows quantize to the same nearest byte, so the display
    // literals are what discriminate them. The nearest code is 128 for both:
    // 127.81955 rounds up from .819 and 127.5 ties up. The pinned reference
    // quantises its table with `Math.floor(value * 255 + 0.5)`, deviation D-11
    // makes that reference the definition of correct, and HLD 25.1's
    // signed-mean bound rejects the one-code truncation that used to sit here.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let linear = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let exact = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::LinearExact,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let samples = stored(&[40.0]);
    assert_display(
        raster.display_at(&view, &linear, &samples, [1, 1], [1, 1], [0, 0]),
        127.819_55,
    );
    assert_display(
        raster.display_at(&view, &exact, &samples, [1, 1], [1, 1], [0, 0]),
        127.5,
    );
    let linear_bytes = draw(&mut raster, &view, &linear, &samples, [1, 1]);
    raster.invalidate();
    let exact_bytes = draw(&mut raster, &view, &exact, &samples, [1, 1]);
    assert_eq!(rgba_at(&linear_bytes, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&exact_bytes, 0), [128, 128, 128, 255]);
}

#[test]
fn slope_and_monochrome1_and_sigmoid_use_the_chain_once() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    // Stored 0, slope 2, intercept 40 lands on modality 40. Ignoring the
    // slope leaves modality 0, whose LINEAR display rounds to 102.
    let scaled = presentation_with(
        2.0,
        40.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let zero = stored(&[0.0]);
    assert_display(
        raster.display_at(&view, &scaled, &zero, [1, 1], [1, 1], [0, 0]),
        127.819_55,
    );
    assert_eq!(
        rgba_at(&draw(&mut raster, &view, &scaled, &zero, [1, 1]), 0),
        [128, 128, 128, 255]
    );

    // Stored -60 LINEAR is 63.909775. MONOCHROME1 reflects it inside 0..255.
    // 255 - 63.909775 = 191.090225, and the grey table rounds to 191.
    raster.invalidate();
    let mono1 = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome1,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let minus_sixty = stored(&[-60.0]);
    assert_display(
        raster.display_at(&view, &mono1, &minus_sixty, [1, 1], [1, 1], [0, 0]),
        191.090_23,
    );
    assert_eq!(
        rgba_at(&draw(&mut raster, &view, &mono1, &minus_sixty, [1, 1]), 0),
        [191, 191, 191, 255]
    );

    // PS3.3 C.11.2.1.3.1. At x=-60, c=40, w=400 the exponent is +1.
    // 255 / (1 + e) is about 68.57. The nearest code is 69. LINEAR would be
    // 63.91, which rounds to 64.
    raster.invalidate();
    let sigmoid = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::Sigmoid,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    assert_display(
        raster.display_at(&view, &sigmoid, &minus_sixty, [1, 1], [1, 1], [0, 0]),
        255.0 / (1.0 + core::f32::consts::E),
    );
    assert_eq!(
        rgba_at(&draw(&mut raster, &view, &sigmoid, &minus_sixty, [1, 1]), 0),
        [69, 69, 69, 255]
    );

    raster.invalidate();
    let mut inverse = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 40.0,
            width: 400.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    assert!(inverse.set_invert(true).is_ok());
    assert_eq!(
        rgba_at(&draw(&mut raster, &view, &inverse, &minus_sixty, [1, 1]), 0),
        [191, 191, 191, 255]
    );
}

#[test]
fn stops_indexes_128_as_red_and_grey_does_not() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let mut stops = passthrough();
    stops.set_colormap(Colormap::Stops);
    let frame = draw(&mut raster, &view, &stops, &stored(&[128.0]), [1, 1]);
    assert_eq!(rgba_at(&frame, 0), [255, 0, 0, 255]);
    raster.invalidate();
    let grey = draw(
        &mut raster,
        &view,
        &passthrough(),
        &stored(&[128.0]),
        [1, 1],
    );
    assert_eq!(rgba_at(&grey, 0), [128, 128, 128, 255]);
}

#[test]
fn dpr_two_keeps_the_left_half_of_texel_zero() {
    // CSS 1 by 1 at dpr 2 is a 2 by 2 device grid. Pixel 0's centre is device
    // (0.5, 0.5), CSS (0.25, 0.25), image 0.25. That is still texel 0.
    // Dropping the half-texel offset makes the image coordinate -0.25 and
    // the pixel is rejected as outside.
    let mut raster = require_raster(1.0, 1.0, 2.0);
    assert_eq!(raster.device(), [2, 2]);
    let frame = draw(
        &mut raster,
        &View::new(),
        &passthrough(),
        &stored(&[100.0]),
        [1, 1],
    );
    assert_eq!(rgba_at(&frame, 0), [100, 100, 100, 255]);
    assert_eq!(rgba_at(&frame, 3), [100, 100, 100, 255]);
}

#[test]
fn dpr_one_and_a_quarter_uses_one_division() {
    // css 4 by 1 at dpr 1.25. round(4 * 1.25) = 5 and round(1.25) = 1.
    // Pixel 4's centre is device 4.5, CSS 4.5 / 1.25 = 3.6, texel 3.
    // Treating the device coordinate as CSS puts 4.5 outside a 4-column image.
    let mut raster = require_raster(4.0, 1.0, 1.25);
    assert_eq!(raster.device(), [5, 1]);
    let frame = draw(
        &mut raster,
        &View::new(),
        &passthrough(),
        &stored(&[10.0, 20.0, 30.0, 40.0]),
        [4, 1],
    );
    assert_grey_near(&frame, 4, 40);
    assert_grey_near(&frame, 0, 10);
}

#[test]
fn linear_texel_centres_match_the_nearest_texel() {
    let mut raster = require_raster(2.0, 2.0, 1.0);
    let view = View::new();
    let presentation = passthrough();
    let samples = stored(&[0.0, 100.0, 200.0, 255.0]);
    let source = [2, 2];
    let target = [2, 2];
    let near_origin = raster.display_at(&view, &presentation, &samples, source, target, [0, 0]);
    let near_last = raster.display_at(&view, &presentation, &samples, source, target, [1, 1]);
    let nearest = draw(&mut raster, &view, &presentation, &samples, source);
    assert!(raster.set_interpolation(1).is_ok());
    assert_eq!(raster.interpolation(), Interpolation::Linear);
    assert!(raster.reserve_source(2, 2).is_ok());
    let reserved = raster.allocations();
    let linear_origin = raster.display_at(&view, &presentation, &samples, source, target, [0, 0]);
    let linear_last = raster.display_at(&view, &presentation, &samples, source, target, [1, 1]);
    assert_same_display(near_origin, linear_origin);
    assert_same_display(near_last, linear_last);
    let linear = draw(&mut raster, &view, &presentation, &samples, source);
    assert_eq!(rgba_at(&linear, 0), rgba_at(&nearest, 0));
    assert_eq!(rgba_at(&linear, 3), rgba_at(&nearest, 3));
    assert_eq!(raster.allocations(), reserved);
    let mut idle = [9_u8; 16];
    let refused = raster.set_interpolation(2);
    assert!(matches!(refused, Err(RasterError::Unavailable)));
    assert_eq!(raster.interpolation(), Interpolation::Linear);
    let again = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid { source, target },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut idle,
    );
    assert!(matches!(again, Ok(result) if !result.wrote));
    assert_eq!(idle, [9_u8; 16]);
}

#[test]
fn the_rgb_only_reservation_never_allocates_the_display_plane() {
    // F-246's remote ownership. The RGB draw's reservation admits the
    // source's colour scratch alone, so selecting Linear never allocates the
    // full three-plane display buffer the blended colour draw no longer
    // reads, and a reservation that grows keeps the same rule.
    let mut raster = require_raster(2.0, 2.0, 1.0);
    assert!(raster.set_interpolation(1).is_ok());
    assert!(raster.reserve_rgb_source(2, 2).is_ok());
    assert_eq!(raster.allocations(), 1);
    assert!(raster.reserve_rgb_source(2, 2).is_ok());
    assert_eq!(raster.allocations(), 1);
    assert!(raster.reserve_rgb_source(4, 4).is_ok());
    assert_eq!(raster.allocations(), 2);
    // An empty grid reserves nothing, the rule `reserve_source` itself keeps.
    assert!(raster.reserve_rgb_source(0, 2).is_ok());
    assert_eq!(raster.allocations(), 2);
    // The linear colour draw completes over that reservation alone.
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    let samples = stored(&[
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
    ]);
    let mut out = [3_u8; 16];
    let drawn = raster.raster_color_into(
        &View::new(),
        accepted(&rgb),
        &samples,
        RasterGrid {
            source: [2, 2],
            target: [2, 2],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(matches!(drawn, Ok(result) if result.wrote));
    assert_eq!(raster.allocations(), 2);
}

#[test]
fn linear_colour_draws_from_the_prepared_scratch_without_a_display_plane() {
    // F-246's remote ownership. The blended colour draw reads the prepared
    // colour scratch per corner, so a Linear colour draw needs only the
    // colour reservation and never the three-plane display buffer the old
    // plane path read. The public reserve_source grows the masked Stops
    // draw's one display plane under Linear, and it changes no byte.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    let samples = stored(&[1.0, 2.0, 3.0]);
    assert!(raster.reserve_source(1, 1).is_ok());
    assert_eq!(raster.allocations(), 1);
    assert!(raster.set_interpolation(1).is_ok());
    assert_eq!(raster.interpolation(), Interpolation::Linear);
    assert_eq!(raster.allocations(), 1);
    let before = raster.allocations();
    let mut out = [8_u8; 4];
    let drawn = raster.raster_color_into(
        &View::new(),
        accepted(&rgb),
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(matches!(drawn, Ok(result) if result.wrote));
    assert_eq!(raster.allocations(), before);
    assert!(raster.reserve_source(1, 1).is_ok());
    assert_eq!(raster.allocations(), before + 1);

    // The same draw over the grown reservation keeps the same bytes: the
    // display plane is never read.
    let mut reserved = require_raster(1.0, 1.0, 1.0);
    assert!(reserved.set_interpolation(1).is_ok());
    assert!(reserved.reserve_source(1, 1).is_ok());
    let mut again = [0_u8; 4];
    let redrawn = reserved.raster_color_into(
        &View::new(),
        accepted(&rgb),
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled {
            generation: reserved.generation(),
        },
        &mut again,
    );
    assert!(matches!(redrawn, Ok(result) if result.wrote));
    assert_eq!(again, out);
}

#[test]
fn linear_mono_draws_per_corner_without_a_source_reservation() {
    // F-246's remote ownership: the monochrome linear draw reads each
    // corner's chain display float at blend time, the per-corner reading
    // `display_at` already performs, so no full display plane is
    // materialized and the draw needs no source reservation. The bytes are
    // AC1's identity fixture: PS3.3 C.11.2.1.3.2, LINEAR_EXACT centre 127.5
    // width 255 maps stored 0, 100, 200 and 255 to themselves, and the
    // centre of a 2x2 source drawn at 1x1 blends a quarter of each corner,
    // 138.75, which quantizes once to grey 139 on both consumers.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    assert!(raster.set_interpolation(1).is_ok());
    let before = raster.allocations();
    let mut view = View::new();
    view.fit(1.0, 1.0, 2, 2);
    let frame = draw(
        &mut raster,
        &view,
        &passthrough(),
        &stored(&[0.0, 100.0, 200.0, 255.0]),
        [2, 2],
    );
    assert_eq!(raster.allocations(), before);
    assert_eq!(rgba_at(&frame, 0), [139, 139, 139, 255]);
}

#[test]
fn the_display_identity_fixture_keeps_the_nearest_corner_at_the_centre() {
    // AC1's Nearest row through the same raster. The one geometric centre
    // samples the corner-origin coordinate 1.0, whose floor `texel_of`
    // selects texel (1, 1), the stored 255. PS3.3 C.11.2.1.3.2.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mut view = View::new();
    view.fit(1.0, 1.0, 2, 2);
    let frame = draw(
        &mut raster,
        &view,
        &passthrough(),
        &stored(&[0.0, 100.0, 200.0, 255.0]),
        [2, 2],
    );
    assert_eq!(rgba_at(&frame, 0), [255, 255, 255, 255]);
}

#[test]
fn the_ac2_weights_blend_in_the_pinned_axis_order() {
    // AC2. PS3.3 C.11.2.1.3.2's identity window again. Target 4x4 pixel
    // (1, 2) samples the centre-origin coordinate (0.25, 0.75), the AC2
    // weights (.1875, .0625, .5625, .1875) over stored 0, 100, 200 and 255:
    // 166.5625, which quantizes to 167 on both consumers. Pixel (2, 1)
    // samples (0.75, 0.25), the axes swapped: 116.5625, grey 117. A blend
    // whose weight order is swapped on either axis fails one of the two.
    let mut raster = require_raster(4.0, 4.0, 1.0);
    assert!(raster.set_interpolation(1).is_ok());
    let mut view = View::new();
    view.fit(4.0, 4.0, 2, 2);
    let frame = draw(
        &mut raster,
        &view,
        &passthrough(),
        &stored(&[0.0, 100.0, 200.0, 255.0]),
        [2, 2],
    );
    assert_eq!(rgba_at(&frame, 2 * 4 + 1), [167, 167, 167, 255]);
    assert_eq!(rgba_at(&frame, 4 + 2), [117, 117, 117, 255]);
}

#[test]
fn the_replaced_display_fixture_blends_chain_floats_once() {
    // The lead amendment's replaced fixture, 2026-11-20. PS3.3 C.11.2.1.2's
    // LINEAR re-definition turns centre 2.75 width 4 into c' = 2.25 and
    // w' = 3, so stored 0, 3, 2 and 4 read 0, 191.25, 106.25 and 255. At
    // target 4x4 pixel (1, 2) the AC2 weights blend the chain floats once:
    // 3825/32 = 119.53125. The remote ramp consumer reads coordinate
    // 0.46875, bin 480, byte round of 119.648 = 120, and the native
    // single-round consumer reads floor(120.03125) = 120: the same byte.
    // Blending the corners rounded to bytes first gives 119.375, byte 119 on
    // both consumers, and blending the stored values first gives 111.5625,
    // byte 112, so the row rejects both wrong orders on exactly the consumer
    // the ramp applies to.
    let mut raster = require_raster(4.0, 4.0, 1.0);
    let presentation = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 2.75,
            width: 4.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    assert!(raster.set_interpolation(1).is_ok());
    let mut view = View::new();
    view.fit(4.0, 4.0, 2, 2);
    let frame = draw(
        &mut raster,
        &view,
        &presentation,
        &stored(&[0.0, 3.0, 2.0, 4.0]),
        [2, 2],
    );
    assert_eq!(rgba_at(&frame, 2 * 4 + 1), [120, 120, 120, 255]);
}

#[test]
fn the_replaced_display_fixture_keeps_nearest_on_the_stored_grid() {
    // The amendment's Nearest row. The same centre-origin coordinate is one
    // corner-origin point, and its floor reads the single stored 2, whose
    // display value 106.25 quantizes to 106 on both consumers.
    let mut raster = require_raster(4.0, 4.0, 1.0);
    let presentation = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 2.75,
            width: 4.0,
            function: VoiFunction::Linear,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let mut view = View::new();
    view.fit(4.0, 4.0, 2, 2);
    let frame = draw(
        &mut raster,
        &view,
        &presentation,
        &stored(&[0.0, 3.0, 2.0, 4.0]),
        [2, 2],
    );
    assert_eq!(rgba_at(&frame, 2 * 4 + 1), [106, 106, 106, 255]);
}

#[test]
fn the_identity_fixture_substitutes_the_mask_before_the_grey_blend() {
    // AC12's identity fixture, the mask half. PS3.3 C.11.2.1.3.2's identity
    // window over stored 0 and 128, the first texel hidden by an overlay
    // mask whose display value is 255. The mask substitutes in the chain's
    // own output space before the blend, so the centre-origin coordinate 0.5
    // blends (255 + 128) / 2 = 191.5, which both consumers read as grey 192:
    // the ramp's bin 769 rounds 191.6862 up and the single round floors
    // 192.0. The mask value is never colormapped and never user-inverted.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mask = PresentationMask::new(
        2,
        1,
        Some(vec![0b01].into_boxed_slice()),
        None,
        // C.7.6.11's P-value is 16-bit, so the raw 65535 resolves to the
        // display byte 255 the fixture names.
        MaskDisplay::PValue(65_535),
        None,
    )
    .unwrap_or_else(|_| unreachable!("a two pixel overlay mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    assert!(raster.set_interpolation(1).is_ok());
    let mut view = View::new();
    view.fit(1.0, 1.0, 2, 1);
    let frame = draw(
        &mut raster,
        &view,
        &passthrough(),
        &stored(&[0.0, 128.0]),
        [2, 1],
    );
    assert_eq!(rgba_at(&frame, 0), [192, 192, 192, 255]);
}

#[test]
fn the_linear_rgb_blend_reads_each_channel_and_the_mask_bytes_per_plane() {
    // PS3.3 C.7.6.3.1 puts the integer index on the pixel centre, so a 2x2
    // interleaved RGB source fitted into 4x4 css pixels maps target pixel
    // (1, 2)'s centre, css (1.5, 2.5), to the centre-origin index
    // (0.25, 0.75): the AC2 corner weights are w00 0.1875, w10 0.0625,
    // w01 0.5625 and w11 0.1875. The converted-channel window is the
    // identity bypass, so the stored channels are the display channels.
    // The four texels carry three distinct channels each,
    // (0, 64, 160), (192, 32, 96), (128, 240, 16) and (48, 176, 208), so
    // pixel (1, 2) reads r (3*0 + 192 + 9*128 + 3*48) / 16 = 93,
    // g (3*64 + 32 + 9*240 + 3*176) / 16 = 182 and
    // b (3*160 + 96 + 9*16 + 3*208) / 16 = 84, all exact in binary32.
    // Swapping the green read for the blue one, or reading one scratch
    // channel for all three planes, fails a byte.
    let mut raster = require_raster(4.0, 4.0, 1.0);
    assert!(raster.set_interpolation(1).is_ok());
    assert!(raster.reserve_rgb_source(2, 2).is_ok());
    let mut view = View::new();
    view.fit(4.0, 4.0, 2, 2);
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    let samples = stored(&[
        0.0, 64.0, 160.0, 192.0, 32.0, 96.0, 128.0, 240.0, 16.0, 48.0, 176.0, 208.0,
    ]);
    let mut out = [7_u8; 64];
    let drawn = raster.raster_color_into(
        &view,
        accepted(&rgb),
        &samples,
        RasterGrid {
            source: [2, 2],
            target: [4, 4],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(drawn.is_ok());
    assert_eq!(rgba_at(&out, 2 * 4 + 1), [93, 182, 84, 255]);

    // The mask half, PS3.3 C.9.2's overlay display. One chosen sRGB triple
    // serves the whole plane, and its linear channels (0.0, 1.0, 0.5) encode
    // through the landed IEC 61966-2-1 encode: 12.92 * linear below the
    // 0.0031308 knee and 1.055 * linear^(1/2.4) - 0.055 above it, then the
    // scale by 255 and the round. Red 0.0 gives 0, green 1.0 gives 255, and
    // blue 0.5^(1/2.4) = 0.749154, so 0.749154 * 1.055 - 0.055 = 0.735357
    // and 0.735357 * 255 = 187.516, which rounds to 188. Every texel is
    // masked, so each corner reads the same triple and the weights, which
    // sum to one, cancel exactly: 255 * (0.1875 + 0.0625 + 0.5625 +
    // 0.1875) = 255 and 188 * 1 = 188, both exact in binary32. A mask
    // substitution that answers channel 0 for every plane, or the red byte
    // for all three, fails the green or the blue byte.
    let mask = PresentationMask::new(
        2,
        2,
        Some(vec![0b1111].into_boxed_slice()),
        None,
        MaskDisplay::LinearRgb([0.0, 1.0, 0.5]),
        None,
    )
    .unwrap_or_else(|_| unreachable!("a four pixel overlay mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    let mut masked = [7_u8; 64];
    let masked_draw = raster.raster_color_into(
        &view,
        accepted(&rgb),
        &samples,
        RasterGrid {
            source: [2, 2],
            target: [4, 4],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut masked,
    );
    assert!(masked_draw.is_ok());
    assert_eq!(rgba_at(&masked, 2 * 4 + 1), [0, 255, 188, 255]);
}

#[test]
fn the_masked_stops_linear_path_blends_the_mask_bytes_after_the_colormap() {
    // The masked Stops linear tail's own row. PS3.3 C.11.2.1.3.2's LINEAR_EXACT
    // identity window, centre 127.5 width 255, maps each stored sample to its
    // own display value, and the Stops preset table addresses that display
    // value, so texel 0 draws the entry at 0, black, texel 2 the entry at
    // 128, red 255, 0, 0, and texel 3 the entry at 255, white. PS3.4 N.2's
    // order note keeps the shutter a display value: the masked texel
    // contributes its own display bytes, grey 128 from P-value 0x8000, at
    // blend time, after the colormap, and its value never passes through the
    // preset table.
    //
    // PS3.3 C.7.6.3.1 puts the integer index on the pixel centre, so a 4x1
    // source fitted into 2x1 css pixels puts target pixel x's centre at the
    // centre-origin index 2x + 0.5, and each pixel blends its two
    // neighbouring texels at half weight, w00 0.5 and w10 0.5, exact in
    // binary32.
    //
    // Pixel 0 mixes the visible black texel 0 with the masked texel 1:
    // r = g = b = 0.5 * 0 + 0.5 * 128 = 64. Pixel 1 mixes the red entry at
    // 128 with the white entry at 255: r = 0.5 * 255 + 0.5 * 255 = 255 and
    // g = b = 0.5 * 0 + 0.5 * 255 = 127.5, which the one byte sink rounds
    // ties even to 128. If the mask value were colormapped before the
    // blend, texel 1 would carry the red entry at 128 and pixel 0 would read
    // 0.5 * 0 + 0.5 * 255 = 127.5, 0, 0, and the display-float substitution
    // would draw both pixels from pre-colormap grey values. Either
    // substitution fails a byte here.
    let mut raster = require_raster(2.0, 1.0, 1.0);
    let stops = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 127.5,
            width: 255.0,
            function: VoiFunction::LinearExact,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Stops,
    );
    let mask = PresentationMask::new(
        4,
        1,
        None,
        Some(vec![0b0000_0010].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel shutter mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    assert!(raster.set_interpolation(1).is_ok());
    assert!(raster.reserve_source(4, 1).is_ok());
    let mut view = View::new();
    view.fit(2.0, 1.0, 4, 1);
    let frame = draw(
        &mut raster,
        &view,
        &stops,
        &stored(&[0.0, 128.0, 128.0, 255.0]),
        [4, 1],
    );
    assert_eq!(rgba_at(&frame, 0), [64, 64, 64, 255]);
    assert_eq!(rgba_at(&frame, 1), [255, 128, 128, 255]);
}

#[test]
fn the_corrected_invert_control_rounds_through_one_table() {
    // The coordinator correction of 2026-11-24. PS3.3 C.11.2.1.3.2,
    // LINEAR_EXACT centre 100 width 255, stored 100: (100 - 100) / 255 + 0.5
    // = 0.5 and 0.5 * 255 = 127.5, both exact in binary32. The user invert
    // is the chain's own presentation stage, so the remote ramp complements
    // the table entry: the rising entry at coordinate 0.5 is bin 512,
    // 512 * 255 / 1023 = 127.6246, which rounds to 128, and the inverted
    // entry reads 1 - 512/1023, which rounds to 127. Both remote modes draw
    // through that one table, so the 128-then-invert against invert-then-
    // round order discriminator the correction names is the native preview's.
    let mut plain = require_raster(1.0, 1.0, 1.0);
    let upright = presentation_with(
        1.0,
        0.0,
        VoiSpec {
            center: 100.0,
            width: 255.0,
            function: VoiFunction::LinearExact,
        },
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    );
    let frame = draw(
        &mut plain,
        &View::new(),
        &upright,
        &stored(&[100.0]),
        [1, 1],
    );
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);

    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mut inverted = upright;
    assert!(inverted.set_invert(true).is_ok());
    assert!(raster.set_interpolation(1).is_ok());
    let frame = draw(
        &mut raster,
        &View::new(),
        &inverted,
        &stored(&[100.0]),
        [1, 1],
    );
    assert_eq!(rgba_at(&frame, 0), [127, 127, 127, 255]);
}

fn assert_same_display(
    nearest: Result<Option<f32>, RasterError>,
    linear: Result<Option<f32>, RasterError>,
) {
    match (nearest, linear) {
        (Ok(Some(left)), Ok(Some(right))) => assert_eq!(left.to_bits(), right.to_bits()),
        _ => unreachable!("both centres are inside the image"),
    }
}

#[test]
fn identity_negative_pan_and_a_two_pixel_border() {
    let mut raster = require_raster(2.0, 2.0, 1.0);
    let samples = stored(&[10.0, 20.0, 30.0, 40.0]);
    let frame = draw(&mut raster, &View::new(), &passthrough(), &samples, [2, 2]);
    assert_grey_near(&frame, 0, 10);
    assert_grey_near(&frame, 1, 20);
    assert_grey_near(&frame, 2, 30);
    assert_grey_near(&frame, 3, 40);

    raster.invalidate();
    let wide = require_raster(2.0, 1.0, 1.0);
    let mut wide = wide;
    let border = draw(
        &mut wide,
        &View::new(),
        &passthrough(),
        &stored(&[200.0]),
        [1, 1],
    );
    assert_grey_near(&border, 0, 200);
    assert_eq!(rgba_at(&border, 1), [0, 0, 0, 255]);

    let mut panned = View::new();
    assert!(panned.set_pan(Pt::<Canvas>::new(1.0, 0.0, 0.0)).is_ok());
    let mut one = require_raster(1.0, 1.0, 1.0);
    let outside = draw(&mut one, &panned, &passthrough(), &stored(&[100.0]), [1, 1]);
    assert_eq!(rgba_at(&outside, 0), [0, 0, 0, 255]);
    assert!(matches!(
        one.display_at(
            &panned,
            &passthrough(),
            &stored(&[100.0]),
            [1, 1],
            [1, 1],
            [0, 0]
        ),
        Ok(None)
    ));
}

#[test]
fn fit_anisotropic_spacing_shift_flip_quarter_turn_and_zoom() {
    let mut fitted = View::new();
    fitted.fit(4.0, 2.0, 2, 2);
    let mut raster = require_raster(4.0, 2.0, 1.0);
    assert_eq!(raster.device(), [4, 2]);
    let samples = stored(&[10.0, 20.0, 30.0, 40.0]);
    let frame = draw(&mut raster, &fitted, &passthrough(), &samples, [2, 2]);
    assert_eq!(rgba_at(&frame, 0), [0, 0, 0, 255]);
    assert_grey_near(&frame, 1, 10);
    assert_grey_near(&frame, 2, 20);
    assert_eq!(rgba_at(&frame, 3), [0, 0, 0, 255]);
    // The second target row maps to source row 1, so the row-reuse condition
    // must not copy the first row's bytes.
    assert_eq!(rgba_at(&frame, 4), [0, 0, 0, 255]);
    assert_grey_near(&frame, 5, 30);
    assert_grey_near(&frame, 6, 40);
    assert_eq!(rgba_at(&frame, 7), [0, 0, 0, 255]);

    let mut spacing = View::new();
    spacing.set_spacing(2.0, 1.0);
    spacing.fit(8.0, 1.0, 4, 1);
    let mut wide = require_raster(8.0, 1.0, 1.0);
    assert_eq!(wide.device(), [8, 1]);
    let row = draw(
        &mut wide,
        &spacing,
        &passthrough(),
        &stored(&[11.0, 22.0, 33.0, 44.0]),
        [4, 1],
    );
    assert_grey_near(&row, 3, 22);

    let mut shifted = View::new();
    shifted.set_index_shift(1.0, 0.0);
    let mut pair = require_raster(2.0, 1.0, 1.0);
    let moved = draw(
        &mut pair,
        &shifted,
        &passthrough(),
        &stored(&[10.0, 20.0]),
        [2, 1],
    );
    assert_eq!(rgba_at(&moved, 0), [0, 0, 0, 255]);
    assert_grey_near(&moved, 1, 10);

    let mut flipped = View::new();
    flipped.set_flip_horizontal(true);
    pair.invalidate();
    let mirror = draw(
        &mut pair,
        &flipped,
        &passthrough(),
        &stored(&[10.0, 20.0]),
        [2, 1],
    );
    assert_grey_near(&mirror, 0, 20);
    assert_grey_near(&mirror, 1, 10);

    let mut turned = View::new();
    turned.set_rotation(Radians::new(std::f64::consts::FRAC_PI_2));
    let mut square = require_raster(2.0, 2.0, 1.0);
    let rotated = draw(&mut square, &turned, &passthrough(), &samples, [2, 2]);
    assert_grey_near(&rotated, 0, 30);

    let mut zoomed = View::new();
    zoomed.set_zoom(Zoom::new(2.0));
    let mut zoom_raster = require_raster(4.0, 1.0, 1.0);
    let zoomed_frame = draw(
        &mut zoom_raster,
        &zoomed,
        &passthrough(),
        &stored(&[10.0, 20.0, 30.0, 40.0]),
        [4, 1],
    );
    assert_grey_near(&zoomed_frame, 0, 20);
}

#[test]
fn a_fitted_column_keeps_the_odd_texel() {
    // PS3.3 C.7.6.2.1.1 puts the integer index on the pixel centre. Image
    // space stores the corner. Fitting 98 columns into 49 CSS pixels at
    // spacing 1 mm is scale one half. Column 0's centre is CSS 0.5, which is
    // image coordinate 1, so the floor texel is column 1. Column 13's centre
    // is CSS 13.5, image coordinate 27.
    let mut fitted = View::new();
    fitted.fit(49.0, 1.0, 98, 1);
    let mut raster = require_raster(49.0, 1.0, 1.0);
    assert_eq!(raster.device(), [49, 1]);
    let mut values = vec![0.0_f32; 98];
    *values
        .get_mut(1)
        .unwrap_or_else(|| unreachable!("column 1 is inside the row")) = 200.0;
    *values
        .get_mut(27)
        .unwrap_or_else(|| unreachable!("column 27 is inside the row")) = 180.0;
    let frame = draw(
        &mut raster,
        &fitted,
        &passthrough(),
        &stored(&values),
        [98, 1],
    );
    assert_grey_near(&frame, 0, 200);
    assert_grey_near(&frame, 13, 180);
}

#[test]
fn a_settled_wide_axis_keeps_the_pixel_centre() {
    // PS3.3 C.7.6.2.1.1 puts the integer index on the pixel centre. Two
    // columns fitted across a settled axis of 2^27 - 1 device pixels meet at
    // the canvas midpoint. That midpoint is the centre of device column
    // extent/2, and it is image coordinate 1, so the floor texel is column 1.
    // LINEAR_EXACT at centre 127.5 and width 255 reproduces the stored value.
    let columns: u32 = (1_u32 << 27) - 1;
    let width = f64::from(columns);
    let mut fitted = View::new();
    fitted.fit(width, 1.0, 2, 1);
    let raster = require_raster(width, 1.0, 1.0);
    assert_eq!(raster.device(), [columns, 1]);
    assert_display(
        raster.display_at(
            &fitted,
            &passthrough(),
            &stored(&[0.0, 200.0]),
            [2, 1],
            [columns, 1],
            [columns / 2, 0],
        ),
        200.0,
    );
}

#[test]
fn a_singular_map_writes_nothing_and_leaves_the_view() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mut view = View::new();
    view.set_zoom(Zoom::new(0.0));
    let mut out = [3_u8; 4];
    let drawn = raster.raster_into(
        &view,
        &passthrough(),
        &stored(&[1.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut out,
    );
    assert!(matches!(drawn, Err(RasterError::Singular)));
    assert_eq!(out, [3, 3, 3, 3]);
    assert_eq!(view.scale().to_bits(), 0.0_f64.to_bits());

    let mut flat = View::new();
    flat.set_spacing(0.0, 0.0);
    let again = raster.raster_into(
        &flat,
        &passthrough(),
        &stored(&[1.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut out,
    );
    assert!(matches!(again, Err(RasterError::Singular)));
    assert_eq!(out, [3, 3, 3, 3]);
}

#[test]
fn interaction_settle_and_idle_follow_the_generation() {
    let mut raster = require_raster(2.0, 1.0, 1.0);
    let view = View::new();
    let presentation = passthrough();
    let samples = stored(&[10.0, 20.0]);
    let generation = raster.begin_interaction();
    assert_eq!(generation, 1);
    assert!(raster.refining());
    let mut reduced = [9_u8; 4];
    let interacting = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        RasterQuality::Interacting,
        &mut reduced,
    );
    assert!(interacting.is_ok());
    assert!(raster.refining());
    let mut stale_out = [9_u8; 8];
    let stale = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [2, 1],
            target: raster.device(),
        },
        RasterQuality::Settled { generation: 0 },
        &mut stale_out,
    );
    assert!(matches!(stale, Err(RasterError::Stale)));
    assert_eq!(stale_out, [9_u8; 8]);
    assert!(raster.refining());
    let settled = draw(&mut raster, &view, &presentation, &samples, [2, 1]);
    assert!(!raster.refining());
    assert_grey_near(&settled, 0, 10);
    let mut idle = [4_u8; 8];
    let second = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [2, 1],
            target: raster.device(),
        },
        RasterQuality::Settled { generation: 1 },
        &mut idle,
    );
    assert!(matches!(
        second,
        Ok(result) if !result.wrote && result.extent == [0, 0]
    ));
    assert_eq!(idle, [4_u8; 8]);
    raster.invalidate();
    let again = draw(&mut raster, &view, &presentation, &samples, [2, 1]);
    assert_grey_near(&again, 1, 20);
}

#[test]
fn a_dpr_change_with_the_same_device_extent_drops_the_settled_frame() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let presentation = passthrough();
    let samples = stored(&[100.0]);
    let first = draw(&mut raster, &view, &presentation, &samples, [1, 1]);
    assert_grey_near(&first, 0, 100);
    assert_eq!(raster.generation(), 0);
    let resized = raster.set_device_pixel_ratio(1.1);
    assert!(resized.is_ok());
    assert_eq!(raster.device(), [1, 1]);
    assert_ne!(raster.generation(), 0);
    let mut stale = [9_u8; 4];
    let old = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut stale,
    );
    assert!(matches!(old, Err(RasterError::Stale)));
    assert_eq!(stale, [9, 9, 9, 9]);
    let redrawn = draw(&mut raster, &view, &presentation, &samples, [1, 1]);
    assert_grey_near(&redrawn, 0, 100);
    let mut idle = [4_u8; 4];
    let second = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [1, 1],
            target: raster.device(),
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut idle,
    );
    assert!(matches!(
        second,
        Ok(result) if !result.wrote && result.extent == [0, 0]
    ));
    assert_eq!(idle, [4, 4, 4, 4]);
    let refused = raster.set_device_pixel_ratio(f64::NAN);
    assert!(matches!(refused, Err(RasterError::Canvas)));
    assert_eq!(raster.generation(), 1);
    let still = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 1 },
        &mut idle,
    );
    assert!(matches!(
        still,
        Ok(result) if !result.wrote && result.extent == [0, 0]
    ));
}

#[test]
fn a_colour_source_larger_than_the_target_is_drawn() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    let before = raster.allocations();
    assert!(raster.reserve_source(2, 1).is_ok());
    let reserved = raster.allocations();
    assert!(reserved > before);
    let mut out = [3_u8; 4];
    let drawn = raster.raster_color_into(
        &view,
        accepted(&rgb),
        &stored(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0]),
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut out,
    );
    assert!(drawn.is_ok());
    assert_eq!(out, [10, 20, 30, 255]);
    assert_eq!(raster.allocations(), reserved);

    let mut wide = require_raster(2.0, 1.0, 1.0);
    assert!(wide.reserve_source(1, 1).is_ok());
    let mut smaller = [3_u8; 8];
    let fitted = wide.raster_color_into(
        &view,
        accepted(&rgb),
        &stored(&[10.0, 20.0, 30.0]),
        RasterGrid {
            source: [1, 1],
            target: [2, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut smaller,
    );
    assert!(fitted.is_ok());
    assert_eq!(rgba_at(&smaller, 0), [10, 20, 30, 255]);
    assert_eq!(rgba_at(&smaller, 1), [0, 0, 0, 255]);

    let red = descriptor(0, &[10.0, 20.0]);
    let green = descriptor(0, &[30.0, 40.0]);
    let blue = descriptor(0, &[50.0, 60.0]);
    let palette = PaletteColorLut::new(red, green, blue);
    assert!(palette.is_ok());
    let Ok(palette) = palette else { return };
    let keyed = require_color(PhotometricInterpretation::PaletteColor, Some(palette));
    assert!(raster.reserve_source(2, 1).is_ok());
    raster.invalidate();
    let keyed_draw = raster.raster_color_into(
        &view,
        accepted(&keyed),
        &stored(&[0.0, 1.0]),
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(keyed_draw.is_ok());
    assert_eq!(out, [10, 30, 50, 255]);
}

#[test]
fn supported_colour_is_drawn_and_icc_is_not_scored() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    assert!(raster.reserve_source(1, 1).is_ok());
    let mut out = [0_u8; 4];
    let drawn = raster.raster_color_into(
        &view,
        accepted(&rgb),
        &stored(&[10.0, 20.0, 30.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut out,
    );
    assert!(drawn.is_ok());
    assert_eq!(out, [10, 20, 30, 255]);

    let red = descriptor(0, &[10.0, 20.0]);
    let green = descriptor(0, &[30.0, 40.0]);
    let blue = descriptor(0, &[50.0, 60.0]);
    let palette = PaletteColorLut::new(red, green, blue);
    assert!(palette.is_ok());
    let Ok(palette) = palette else { return };
    let transform = require_color(PhotometricInterpretation::PaletteColor, Some(palette));
    raster.invalidate();
    let colored = raster.raster_color_into(
        &view,
        accepted(&transform),
        &stored(&[1.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut out,
    );
    assert!(colored.is_ok());
    assert_eq!(out, [20, 40, 60, 255]);

    let mut refused = [9_u8; 4];
    let icc = raster.raster_color_into(
        &view,
        RasterColor::Unsupported,
        &stored(&[1.0, 2.0, 3.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut refused,
    );
    assert!(matches!(icc, Err(RasterError::Unavailable)));
    assert_eq!(refused, [9, 9, 9, 9]);
}

#[test]
fn a_colour_sample_above_255_is_unavailable_and_a_wide_palette_is_scaled() {
    // A stored colour sample above 255 with no sample scale is refused.
    // Drawing it as 255 would be a different image from the tier that
    // refuses it. The GPU bake and this raster read a palette entry through
    // the same `PaletteColorLut` lookup, so they read the same display byte.
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let rgb = require_color(PhotometricInterpretation::Rgb, None);
    assert!(raster.reserve_source(1, 1).is_ok());
    let mut wide = [7_u8; 4];
    let refused = raster.raster_color_into(
        &view,
        accepted(&rgb),
        &stored(&[256.0, 0.0, 0.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut wide,
    );
    assert!(matches!(refused, Err(RasterError::Unavailable)));
    assert_eq!(wide, [7, 7, 7, 7]);

    let mut at_byte = [7_u8; 4];
    let drawn = raster.raster_rgb_into(
        &view,
        &stored(&[255.0, 0.0, 0.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut at_byte,
    );
    assert!(drawn.is_ok());
    assert_eq!(at_byte, [255, 0, 0, 255]);

    // F-239 item 11. A 16-bit palette entry above 255 is no longer refused.
    // Its descriptor's third value is 16 and the entry exceeds 255, so ruling
    // R1 does not read the palette as 8-bit and the entry is shifted right by 8
    // on the way out of the table, `1000 >> 8 = 3`, and is a display byte.
    let red = wide_descriptor(&[0.0, 1_000.0]);
    let green = wide_descriptor(&[0.0, 0.0]);
    let blue = wide_descriptor(&[0.0, 0.0]);
    let palette = PaletteColorLut::new(red, green, blue);
    assert!(palette.is_ok());
    let Ok(palette) = palette else { return };
    let transform = require_color(PhotometricInterpretation::PaletteColor, Some(palette));
    let mut scaled = [7_u8; 4];
    raster.invalidate();
    let drawn = raster.raster_color_into(
        &view,
        accepted(&transform),
        &stored(&[1.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut scaled,
    );
    assert!(drawn.is_ok());
    assert_eq!(scaled, [3, 0, 0, 255]);
}

#[test]
fn converted_overshoot_clips_at_the_final_byte_sink_and_negative_reaches_it() {
    // The coordinator amendment of 2026-11-15. The converted samples are
    // map_video_planes' own output: PS3.3's rounded partial-range
    // coefficients give Y 235 as 219 / 0.8588 = 255.0069864927806 and
    // Y 89 as 85.00232883092687 at neutral chroma, so an overshoot past 255
    // is the arithmetic's own shape and not a wrong picture. The final byte
    // sink is the only clip, and a negative finite channel reaches it too.
    let view = View::new();
    let mut raster = require_raster(2.0, 1.0, 1.0);
    assert!(raster.reserve_source(2, 1).is_ok());
    let samples = stored(&[255.006_99, 85.002_33, 0.0, -3.5, 300.0, 127.5]);
    let mut frame = [7_u8; 8];
    let drawn = raster.raster_converted_rgb_into(
        &view,
        &ColourWindow::initial(),
        &samples,
        RasterGrid {
            source: [2, 1],
            target: [2, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(drawn.is_ok(), "{drawn:?}");
    // Nearest sampling maps target texel 0 to source texel 0 and target
    // texel 1 to source texel 1.
    assert_eq!(frame[0], 255, "the overshooting red clips to 255");
    assert_eq!(frame[1], 85);
    assert_eq!(frame[2], 0);
    assert_eq!(frame[4], 0, "the negative finite channel clips to 0");
    assert_eq!(frame[5], 255, "the 300 green clips to 255");
    assert_eq!(frame[6], 128, "127.5 rounds to the even code");
    assert_eq!(frame[7], 255);
    // The input slice is the caller's cache: it is read, never rewritten.
    // The comparison is bitwise, because the assertion is that the raster
    // changed nothing, not that two literals agree approximately.
    let bits_at = |index: usize| samples.get(index).map(|sample| sample.0.to_bits());
    assert_eq!(bits_at(0), Some(255.006_99_f32.to_bits()));
    assert_eq!(bits_at(3), Some((-3.5_f32).to_bits()));
    assert_eq!(bits_at(4), Some(300.0_f32.to_bits()));
}

#[test]
fn converted_grid_match_uses_exact_view_coordinates() {
    let matches = |view: &View| {
        let (_, aligned) = view
            .canvas_to_index_with_grid_match(2, 2)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        aligned
    };
    let mut view = View::new();
    assert!(matches(&view));
    view.fit(2.0, 2.0, 2, 2);
    assert!(matches(&view));

    // The offset is below the precision of an f32 camera coefficient near 1.
    // Grid admission follows the exact f64 map, including the texel centre.
    let small_step = 1.0 / 1_073_741_824.0;
    assert!(
        view.set_pan(Pt::<Canvas>::new(small_step, 0.0, 0.0))
            .is_ok()
    );
    assert!(!matches(&view));

    let mut zoomed = View::new();
    zoomed.set_zoom(Zoom::new(1.0 + small_step));
    assert!(!matches(&zoomed));
    let mut flipped = View::new();
    flipped.set_flip_vertical(true);
    assert!(!matches(&flipped));
}

#[test]
fn converted_native_grid_keeps_sampling_mask_and_window_fallbacks() {
    let identity = ColourWindow::initial();
    let input = stored(&[
        10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0,
    ]);
    let draw = |raster: &mut CpuRaster, view: &View, window: &ColourWindow| {
        raster.invalidate();
        let allocations = raster.allocations();
        let mut out = [7; 16];
        let result = raster
            .raster_converted_rgb_into(
                view,
                window,
                &input,
                RasterGrid {
                    source: [2, 2],
                    target: [2, 2],
                },
                RasterQuality::Settled {
                    generation: raster.generation(),
                },
                &mut out,
            )
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        assert!(result.wrote);
        assert_eq!(raster.allocations(), allocations);
        out
    };
    let view = View::new();
    let mut at_one = require_raster(2.0, 2.0, 1.0);
    assert!(at_one.reserve_source(2, 2).is_ok());
    let a = [10, 20, 30, 255];
    let b = [40, 50, 60, 255];
    let c = [70, 80, 90, 255];
    let d = [100, 110, 120, 255];
    let black = [0, 0, 0, 255];
    assert_eq!(
        draw(&mut at_one, &view, &identity).as_slice(),
        [a, b, c, d].as_flattened()
    );

    // At this pan the left device centres are just outside the source grid.
    // Rounding the camera offset to f32 could admit them as source column 0.
    let mut shifted = View::new();
    assert!(
        shifted
            .set_pan(Pt::<Canvas>::new(0.5 + 1.0 / 1_073_741_824.0, 0.0, 0.0))
            .is_ok()
    );
    assert_eq!(
        draw(&mut at_one, &shifted, &identity).as_slice(),
        [black, a, black, c].as_flattened()
    );

    let mut flipped = View::new();
    flipped.set_flip_horizontal(true);
    assert_eq!(
        draw(&mut at_one, &flipped, &identity).as_slice(),
        [b, a, d, c].as_flattened()
    );

    let mut at_two = require_raster(1.0, 1.0, 2.0);
    assert!(at_two.reserve_source(2, 2).is_ok());
    // Both CSS sample centres fall inside source texel (0, 0).
    assert_eq!(
        draw(&mut at_two, &view, &identity).as_slice(),
        [a; 4].as_flattened()
    );

    let inverted = CpuRaster::converted_colour_window(128.0, 256.0, true)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        rgba_at(&draw(&mut at_one, &view, &inverted), 0),
        [245, 235, 225, 255]
    );

    // PS3.3 C.7.6.11's 16-bit display P-value is white at 65535.
    let mask = PresentationMask::new(
        2,
        2,
        Some(vec![1].into_boxed_slice()),
        None,
        MaskDisplay::PValue(65_535),
        None,
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    at_one.set_mask(Some(Rc::new(mask)));
    assert_eq!(
        draw(&mut at_one, &view, &identity).as_slice(),
        [[255; 4], b, c, d].as_flattened()
    );
}

#[test]
fn converted_crop_respects_source_rows_at_device_extent() {
    let mut raster = require_raster(2.0, 2.0, 1.0);
    assert!(raster.reserve_source(3, 2).is_ok());
    let mut out = [0; 16];
    let drawn = raster.raster_converted_rgb_into(
        &View::new(),
        &ColourWindow::initial(),
        &stored(&[
            10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0,
            140.0, 150.0, 160.0, 170.0, 180.0,
        ]),
        RasterGrid {
            source: [3, 2],
            target: [2, 2],
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(drawn.is_ok());
    assert_eq!(
        out,
        [
            10, 20, 30, 255, 40, 50, 60, 255, 100, 110, 120, 255, 130, 140, 150, 255
        ]
    );
}

#[test]
fn converted_reduced_draw_samples_the_existing_device_grid() {
    let mut raster = require_raster(2.0, 2.0, 1.0);
    assert!(raster.reserve_source(2, 2).is_ok());
    let sample = stored(&[
        10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0,
    ]);
    let mut out = [7; 4];
    let result = raster
        .raster_converted_rgb_into(
            &View::new(),
            &ColourWindow::initial(),
            &sample,
            RasterGrid {
                source: [2, 2],
                target: [1, 1],
            },
            RasterQuality::Interacting,
            &mut out,
        )
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(result.wrote);
    assert!(result.refining);
    // The reduced device centre is (1, 1), the bottom-right source texel.
    assert_eq!(out, [100, 110, 120, 255]);
}

#[test]
fn converted_refuses_nonfinite_channels_and_a_wrong_shape_without_drawing() {
    let view = View::new();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mut frame = [7_u8; 4];
    let refused = raster.raster_converted_rgb_into(
        &view,
        &ColourWindow::initial(),
        &stored(&[f32::NAN, 0.0, 0.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(matches!(refused, Err(RasterError::Unavailable)));
    assert_eq!(frame, [7, 7, 7, 7], "nothing was drawn");

    let refused = raster.raster_converted_rgb_into(
        &view,
        &ColourWindow::initial(),
        &stored(&[f32::INFINITY, 0.0, 0.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(matches!(refused, Err(RasterError::Unavailable)));

    let refused = raster.raster_converted_rgb_into(
        &view,
        &ColourWindow::initial(),
        &stored(&[1.0, 2.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(matches!(refused, Err(RasterError::Length)));
    assert_eq!(frame, [7, 7, 7, 7], "nothing was drawn");
}

#[test]
fn the_owner_window_runs_on_the_scratch_before_the_byte_sink() {
    // The F-241 window owner of 2026-11-17, through the converted entry's
    // own bytes. PS3.3 C.11.2.1.2's LINEAR uses c - 0.5 and w - 1, so at
    // centre 20 and width 40 the ramp is ((x - 19.5) / 39 + 0.5) * 255:
    // RGB 10, 20, 30 land on 850/13, 1700/13 and 2550/13, which round to
    // 65, 131 and 196. Those interior values reject LINEAR_EXACT and a
    // simple inversion of the original RGB. The invert is 255 - y after
    // the window: 190, 124, 59.
    let view = View::new();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    assert!(raster.reserve_source(1, 1).is_ok());
    let samples = stored(&[10.0, 20.0, 30.0]);
    let mut frame = [7_u8; 4];
    let window = CpuRaster::converted_colour_window(20.0, 40.0, false);
    assert!(window.is_ok(), "{window:?}");
    let Ok(window) = window else { return };
    let drawn = raster.raster_converted_rgb_into(
        &view,
        &window,
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(drawn.is_ok(), "{drawn:?}");
    assert_eq!(frame[0], 65);
    assert_eq!(frame[1], 131);
    assert_eq!(frame[2], 196);

    // The same draw, inverted after the window.
    raster.invalidate();
    let mut inverted = [7_u8; 4];
    let inverted_window = CpuRaster::converted_colour_window(20.0, 40.0, true);
    assert!(inverted_window.is_ok(), "{inverted_window:?}");
    let Ok(inverted_window) = inverted_window else {
        return;
    };
    let drawn = raster.raster_converted_rgb_into(
        &view,
        &inverted_window,
        &samples,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut inverted,
    );
    assert!(drawn.is_ok(), "{drawn:?}");
    assert_eq!(inverted[0], 190);
    assert_eq!(inverted[1], 124);
    assert_eq!(inverted[2], 59);

    // A cached 300 at centre 300 and width 100 windows to
    // ((300 - 299.5) / 99 + 0.5) * 255 = 128.79, which the sink rounds to
    // 129. Clipping the channel to 255 before the window would give 13
    // instead, so this byte is the proof the window runs before the clip.
    // The finite negative -3.5 clamps to 0 at the sink, and the cached
    // samples stay bitwise unclipped.
    let wide = stored(&[300.0, -3.5, 127.5]);
    raster.invalidate();
    let mut widened = [7_u8; 4];
    let wide_window = CpuRaster::converted_colour_window(300.0, 100.0, false);
    assert!(wide_window.is_ok(), "{wide_window:?}");
    let Ok(wide_window) = wide_window else { return };
    let drawn = raster.raster_converted_rgb_into(
        &view,
        &wide_window,
        &wide,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut widened,
    );
    assert!(drawn.is_ok(), "{drawn:?}");
    assert_eq!(widened[0], 129, "the window ran before the byte clip");
    assert_eq!(widened[1], 0);
    let bits_at = |index: usize| wide.get(index).map(|sample| sample.0.to_bits());
    assert_eq!(bits_at(0), Some(300.0_f32.to_bits()));
    assert_eq!(bits_at(1), Some((-3.5_f32).to_bits()));
}

#[test]
fn ordinary_native_rgb_overshoot_stays_refused() {
    // The converted route's own refusal is not a widening of this one: the
    // existing guard refuses an unconverted stored sample above 255, which
    // is a different image from the tier that refuses it.
    let view = View::new();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    assert!(raster.reserve_source(1, 1).is_ok());
    let mut frame = [7_u8; 4];
    let refused = raster.raster_rgb_into(
        &view,
        &stored(&[256.0, 0.0, 0.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(matches!(refused, Err(RasterError::Unavailable)));
    assert_eq!(frame, [7, 7, 7, 7]);
}

#[test]
fn settled_idle_rejects_a_source_that_does_not_match_the_layout() {
    let view = View::new();
    let presentation = passthrough();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let mono = stored(&[40.0]);
    let mut frame = [1_u8; 4];
    let drawn = raster.raster_into(
        &view,
        &presentation,
        &mono,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut frame,
    );
    assert!(matches!(drawn, Ok(result) if result.wrote));
    let mut refused = [2_u8; 4];
    let colour = raster.raster_rgb_into(
        &view,
        &mono,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut refused,
    );
    assert!(matches!(colour, Err(RasterError::Length)));
    assert_eq!(refused, [2, 2, 2, 2]);
    let mut idle_out = [3_u8; 4];
    let idle = raster.raster_into(
        &view,
        &presentation,
        &mono,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut idle_out,
    );
    assert!(matches!(
        idle,
        Ok(result) if !result.wrote && result.extent == [0, 0]
    ));
    assert_eq!(idle_out, [3, 3, 3, 3]);

    let mut colour_raster = require_raster(1.0, 1.0, 1.0);
    assert!(colour_raster.reserve_source(1, 1).is_ok());
    let rgb = stored(&[10.0, 20.0, 30.0]);
    let mut coloured = [4_u8; 4];
    let settled = colour_raster.raster_rgb_into(
        &view,
        &rgb,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut coloured,
    );
    assert!(matches!(settled, Ok(result) if result.wrote));
    assert_eq!(coloured, [10, 20, 30, 255]);
    let mut mono_refused = [5_u8; 4];
    let back = colour_raster.raster_into(
        &view,
        &presentation,
        &rgb,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut mono_refused,
    );
    assert!(matches!(back, Err(RasterError::Length)));
    assert_eq!(mono_refused, [5, 5, 5, 5]);
    assert_eq!(coloured, [10, 20, 30, 255]);
    let mut colour_idle = [6_u8; 4];
    let again = colour_raster.raster_rgb_into(
        &view,
        &rgb,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut colour_idle,
    );
    assert!(matches!(
        again,
        Ok(result) if !result.wrote && result.extent == [0, 0]
    ));
    assert_eq!(colour_idle, [6, 6, 6, 6]);
    assert_eq!(colour_raster.allocations(), 1);
}

#[test]
fn ybr_partial_422_keeps_studio_black_and_the_matrix_row() {
    let mut raster = require_raster(2.0, 1.0, 1.0);
    let view = View::new();
    let transform = require_color(PhotometricInterpretation::YbrPartial422, None);
    assert!(raster.reserve_source(2, 1).is_ok());
    let mut black = [5_u8; 8];
    let drawn = raster.raster_color_into(
        &view,
        accepted(&transform),
        &stored(&[16.0, 16.0, 128.0, 128.0]),
        RasterGrid {
            source: [2, 1],
            target: [2, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut black,
    );
    assert!(drawn.is_ok());
    assert_eq!(rgba_at(&black, 0), [0, 0, 0, 255]);
    assert_eq!(rgba_at(&black, 1), [0, 0, 0, 255]);

    // [81, 90, 240] is the pixel fixture row (254.44283, -0.4849587, -0.9851914).
    // The byte store maps the negative channels to 0 and the red channel to 254.
    raster.invalidate();
    let mut row = [5_u8; 8];
    let colored = raster.raster_color_into(
        &view,
        accepted(&transform),
        &stored(&[81.0, 81.0, 90.0, 240.0]),
        RasterGrid {
            source: [2, 1],
            target: [2, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut row,
    );
    assert!(colored.is_ok());
    assert_eq!(rgba_at(&row, 0), [254, 0, 0, 255]);
    assert_eq!(rgba_at(&row, 1), [254, 0, 0, 255]);
}

fn accepted(transform: &ColorTransform) -> RasterColor<'_> {
    let built = RasterColor::supported(transform);
    assert!(built.is_ok());
    match built {
        Ok(color) => color,
        Err(_) => unreachable!("colour entries fit a display byte"),
    }
}

fn wide_descriptor(values: &[f32]) -> LutDescriptor {
    let count = u16::try_from(values.len()).unwrap_or(0);
    let built = LutDescriptor::new(count, 0, 16, values.to_vec());
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("16-bit palette descriptor is in domain"),
    }
}

fn descriptor(first: i32, values: &[f32]) -> LutDescriptor {
    let count = u16::try_from(values.len()).unwrap_or(0);
    let built = LutDescriptor::new(count, first, 8, values.to_vec());
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("palette descriptor is in domain"),
    }
}

fn require_color(
    photometric: PhotometricInterpretation,
    palette: Option<PaletteColorLut>,
) -> ColorTransform {
    let samples = match photometric {
        PhotometricInterpretation::PaletteColor => 1,
        _ => 3,
    };
    let planar = if samples == 1 {
        None
    } else {
        Some(PlanarConfiguration::Interleaved)
    };
    let layout = SampleLayout::new(samples, photometric, planar);
    assert!(layout.is_ok());
    let Ok(layout) = layout else {
        unreachable!("sample layout matches the photometric interpretation");
    };
    let built = ColorTransform::resolve(
        layout,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        palette,
    );
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("colour transform resolved"),
    }
}

#[test]
fn converted_draw_requires_explicit_source_reservation_without_allocating() {
    let view = View::new();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let window = CpuRaster::converted_colour_window(128.0, 256.0, false)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let allocations = raster.allocations();
    let mut output = [77_u8; 4];
    let result = raster.raster_converted_rgb_into(
        &view,
        &window,
        &stored(&[10.0, 20.0, 30.0]),
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        RasterQuality::Settled { generation: 0 },
        &mut output,
    );
    assert!(
        matches!(result, Err(RasterError::Extent)),
        "an unreserved draw must refuse instead of allocating: {result:?}"
    );
    assert_eq!(
        raster.allocations(),
        allocations,
        "draw must not fund source scratch behind the caller's reservation contract"
    );
    assert_eq!(output, [77; 4]);
}

#[test]
fn converted_idle_still_refuses_unreserved_growth_and_draws_linear_from_the_colour_scratch() {
    // The coordinator ruling on F-246 slice B, pass 2: the converted route
    // reads no display plane, so the Linear scratch this row pins is the
    // colour scratch alone, and `reserve_source` grows the masked Stops
    // draw's one display plane, `pixels` floats, where it used to grow
    // three.
    let view = View::new();
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let window = ColourWindow::initial();
    assert!(raster.reserve_source(1, 1).is_ok());
    let mut output = [77_u8; 4];
    let sample = stored(&[10.0, 20.0, 30.0]);
    let grid = RasterGrid {
        source: [1, 1],
        target: [1, 1],
    };
    let quality = RasterQuality::Settled { generation: 0 };
    assert!(
        raster
            .raster_converted_rgb_into(&view, &window, &sample, grid, quality, &mut output,)
            .is_ok()
    );
    let before = output;
    let generation = raster.generation();
    let refining = raster.refining();
    let allocations = raster.allocations();
    let larger = stored(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
    let result = raster.raster_converted_rgb_into(
        &view,
        &window,
        &larger,
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        quality,
        &mut output,
    );
    assert!(matches!(result, Err(RasterError::Extent)), "{result:?}");
    assert_eq!(output, before);
    assert_eq!(raster.generation(), generation);
    assert_eq!(raster.refining(), refining);
    assert_eq!(raster.allocations(), allocations);
    assert!(raster.set_interpolation(1).is_ok());
    // The Linear converted draw reads the colour scratch alone: the
    // reserved single-pixel source draws the same bytes with no further
    // allocation, where the removed three-plane display requirement used to
    // refuse until a display plane existed.
    let result = raster.raster_converted_rgb_into(
        &view,
        &window,
        &sample,
        RasterGrid {
            source: [1, 1],
            target: [1, 1],
        },
        quality,
        &mut output,
    );
    assert!(matches!(result, Ok(ref drawn) if drawn.wrote), "{result:?}");
    assert_eq!(output, before);
    assert_eq!(raster.allocations(), allocations);
    // A larger source still refuses unreserved growth under Linear.
    let result = raster.raster_converted_rgb_into(
        &view,
        &window,
        &larger,
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        quality,
        &mut output,
    );
    assert!(matches!(result, Err(RasterError::Extent)), "{result:?}");
    assert_eq!(output, before);
    assert_eq!(raster.allocations(), allocations);
    // The reservation grows the masked Stops draw's one display plane.
    assert!(raster.reserve_source(1, 1).is_ok());
    assert_eq!(raster.allocations(), allocations + 1);
    let allocations = raster.allocations();
    assert!(
        raster
            .raster_converted_rgb_into(
                &view,
                &window,
                &sample,
                RasterGrid {
                    source: [1, 1],
                    target: [1, 1]
                },
                quality,
                &mut output,
            )
            .is_ok()
    );
    assert_eq!(raster.allocations(), allocations);
}

#[test]
fn fitted_nearest_repeats_the_right_texel_at_device_scale() {
    // PS3.3 C.11.2.1.3.2 LINEAR_EXACT with centre 127.5, width 255
    // leaves each byte unchanged. A two by two plane fitted to 2 or 8
    // CSS pixels at DPR 2 covers 2 or 8 device pixels per source edge.
    let samples = stored(&[0.0, 42.0, 159.0, 255.0]);
    for factor in [2_u32, 8] {
        let width = f64::from(factor);
        let mut view = View::new();
        view.fit(width, width, 2, 2);
        let mut raster = require_raster(width, width, 2.0);
        let frame = draw(&mut raster, &view, &passthrough(), &samples, [2, 2]);
        let side = usize::try_from(factor).unwrap_or_default();
        for (i, pixel) in frame.chunks_exact(4).enumerate() {
            let left = i % (2 * side) < side;
            let top = i < 2 * side * side;
            let byte = match (top, left) {
                (true, true) => 0,
                (true, false) => 42,
                (false, true) => 159,
                (false, false) => 255,
            };
            assert_eq!(pixel, [byte, byte, byte, 255]);
        }
    }
}

#[test]
fn expanded_mono_matches_full_sampling_across_source_and_display_changes() {
    // Compare the settled blocks to a full-resolution interaction, which
    // uses the per-device-pixel inverse map and never expands rows.
    let mut raster = require_raster(4.0, 2.0, 2.0);
    let mut view = View::new();
    view.fit(4.0, 2.0, 4, 2);
    let mut display = passthrough();
    let samples = stored(&[0.0, 42.0, 42.75, 42.0, -42.0, 255.0, 4095.0, 4096.0]);
    let grid = RasterGrid {
        source: [4, 2],
        target: [8, 4],
    };
    for step in 0..4 {
        match step {
            1 => assert!(display.set_invert(true).is_ok()),
            2 => assert!(view.set_pan(Pt::<Canvas>::new(0.5, 0.0, 0.0)).is_ok()),
            3 => view.fit(4.0, 2.0, 4, 2),
            _ => {}
        }
        raster.invalidate();
        let actual = draw(&mut raster, &view, &display, &samples, grid.source);
        let mut expected = [0; 128];
        let general = raster.raster_into(
            &view,
            &display,
            &samples,
            grid,
            RasterQuality::Interacting,
            &mut expected,
        );
        assert!(general.is_ok_and(|result| result.wrote));
        assert_eq!(actual, expected, "display step {step}");
    }
}

/// A reduced interaction frame samples through the device extent, not the
/// reduced target, F-325. The cached nearest geometry is built only for a
/// settled draw, and this pins the reduced draw against the per-pixel
/// reference so a geometry built for a reduced target cannot pass unseen.
#[test]
fn a_reduced_interacting_nearest_draw_matches_the_per_pixel_reference() {
    let mut raster = require_raster(8.0, 8.0, 1.0);
    let mut view = View::new();
    view.fit(8.0, 8.0, 8, 8);
    let display = passthrough();
    let values: Vec<f32> = (0..64_u8).map(|i| f32::from(i) * 4.0).collect();
    let samples = stored(&values);
    let source = [8, 8];
    let target = [4, 4];
    let mut out = [0_u8; 64];
    let drawn = raster.raster_into(
        &view,
        &display,
        &samples,
        RasterGrid { source, target },
        RasterQuality::Interacting,
        &mut out,
    );
    assert!(drawn.is_ok_and(|result| result.wrote));
    for y in 0..4_u32 {
        for x in 0..4_u32 {
            let expected = raster.display_at(&view, &display, &samples, source, target, [x, y]);
            let Ok(Some(expected)) = expected else {
                unreachable!("every reduced pixel lands inside the fitted image");
            };
            let at = usize::try_from(y * 4 + x).unwrap_or(usize::MAX);
            let red = out.get(at * 4).copied().unwrap_or(u8::MAX);
            assert!(
                (f32::from(red) - expected.round()).abs() == 0.0,
                "pixel {x},{y} drew {red}, expected {expected}"
            );
        }
    }
}

#[test]
fn a_partial_second_tile_matches_general_sampling_with_anisotropic_spacing() {
    let mut raster = require_raster(1027.0, 7.0, 1.0);
    let mut view = View::new();
    view.set_spacing(2.0, 1.0);
    view.fit(1027.0, 7.0, 513, 5);
    view.set_zoom(Zoom::new(1.125));
    assert!(view.set_pan(Pt::<Canvas>::new(0.375, -0.25, 0.0)).is_ok());
    let display = passthrough();
    let samples: Vec<_> = (0..2565_u16).map(|i| Stored(f32::from(i % 256))).collect();
    let grid = RasterGrid {
        source: [513, 5],
        target: [1027, 7],
    };
    let actual = draw(&mut raster, &view, &display, &samples, grid.source);
    let mut expected = vec![0; actual.len()];
    assert!(
        raster
            .raster_into(
                &view,
                &display,
                &samples,
                grid,
                RasterQuality::Interacting,
                &mut expected
            )
            .is_ok_and(|r| r.wrote)
    );
    assert_eq!(actual, expected);
}
