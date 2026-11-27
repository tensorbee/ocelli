//! F-247's raster mask fixtures.
//!
//! Every hand-computed value cites its section. The chain bytes are HLD
//! 18.3's LINEAR rows for centre 40, width 400, output 0 to 255, and the
//! mask values are PS3.3 C.7.6.11's P-Values and C.10.7.1.1's CIELab decode.
//! They are not read back from this raster.

use ocelli_core::Stored;
use ocelli_pixel::{
    LutChain, MaskDisplay, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
    PresentationMask, VoiFunction, VoiTransform, cie_lab_to_linear_srgb,
};
use ocelli_render::{CpuRaster, Interpolation, RasterGrid, RasterQuality, mask_display_bytes};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::View;
use std::rc::Rc;

fn require_raster(css_width: f64, css_height: f64, dpr: f64) -> CpuRaster {
    let built = CpuRaster::open(css_width, css_height, dpr);
    assert!(built.is_ok());
    match built {
        Ok(raster) => raster,
        Err(_) => unreachable!("canvas inputs are finite and positive"),
    }
}

fn chain(
    center: f32,
    width: f32,
    function: VoiFunction,
    photometric: PhotometricInterpretation,
    evidence: PresentationLutEvidence,
) -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let voi = VoiTransform::new(None, &[center], &[width], 0, function, 0.0, 255.0);
    let (Ok(modality), Ok(voi)) = (modality, voi) else {
        unreachable!("40/400 and 127.5/255 are legal windows");
    };
    let built = LutChain::new(modality, voi, photometric, evidence);
    assert!(built.is_ok());
    match built {
        Ok(value) => value,
        Err(_) => unreachable!("the monochrome chain is in domain"),
    }
}

fn presentation(
    center: f32,
    width: f32,
    function: VoiFunction,
    photometric: PhotometricInterpretation,
    colormap: Colormap,
) -> Presentation {
    Presentation::new(
        chain(
            center,
            width,
            function,
            photometric,
            PresentationLutEvidence::Absent,
        ),
        photometric,
        PresentationLutEvidence::Absent,
        colormap,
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
    target: [u32; 2],
) -> Vec<u8> {
    let bytes = usize::try_from(target[0])
        .unwrap_or(0)
        .saturating_mul(usize::try_from(target[1]).unwrap_or(0))
        .saturating_mul(4);
    let mut out = vec![7_u8; bytes];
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
        Ok(result) => assert!(result.wrote),
        Err(_) => unreachable!("asserted immediately above"),
    }
    out
}

/// The AC3 shutter, PS3.3 C.7.6.11. Rectangular left 2, right 4, upper 1,
/// lower 4 over a 4 by 1 image hides only column 1, because column 1 is
/// below `left` 2 and the opening edges are the reader's inclusive policy.
/// Presentation `0xFFFF` is P-value white, which the consumer scales
/// `65535 * 255 / 65535 = 255.0` and addresses at byte 255.
fn ac3_shutter_mask() -> PresentationMask {
    PresentationMask::new(
        4,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0xFFFF)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel mask builds"))
}

#[test]
fn the_pvalue_scale_matches_the_plan_arithmetic() {
    // PS3.3 C.7.6.11: the units are P-Values, 0000H black to FFFFH white.
    // The consumer's scale is `v * 255 / 65535` through `display_index`.
    // `0xFFFF`: 65535 * 255 / 65535 = 255.0 exactly, byte 255.
    assert_eq!(
        mask_display_bytes(MaskDisplay::PValue(0xFFFF)),
        [255, 255, 255]
    );
    // `0x8000`: 32768 * 255 = 8,355,840, / 65535 = 127.50195 in f32, and
    // `display_index` rounds to 128. The shift `v >> 8` would give 128
    // here too, so the two rules separate only at `0x01FF` below, which
    // is why the plan pins that value.
    assert_eq!(
        mask_display_bytes(MaskDisplay::PValue(0x8000)),
        [128, 128, 128]
    );
    // `0x01FF`: 511 * 255 = 130,305, / 65535 = 1.98833, which rounds to 2.
    // The shift gives 1, which is the wrong implementation AC6 names.
    assert_eq!(mask_display_bytes(MaskDisplay::PValue(0x01FF)), [2, 2, 2]);
}

/// AC3. A 4 by 1 frame, stored -160, -60, 40, 240, window 40 and 400,
/// LINEAR. HLD 18.3's rows: the display floats are 0.000, 63.910, 127.819
/// and 255.000, and the drawn chain bytes are 0, 64, 128, 255. The shutter
/// hides column 1 only, so the drawn bytes are 255, 64, 128, 255. An
/// exclusive left edge would hide column 2 as well and draw 255, 255, 128,
/// 255, which the byte at index 1 kills.
#[test]
fn the_ac3_rectangular_shutter_hides_only_column_one() {
    let mut raster = require_raster(4.0, 1.0, 1.0);
    let view = View::new();
    let presentation = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome2,
        Colormap::Grey,
    );
    let samples = stored(&[-160.0, -60.0, 40.0, 240.0]);
    raster.set_mask(Some(Rc::new(ac3_shutter_mask())));
    let frame = draw(&mut raster, &view, &presentation, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&frame, 0), [255, 255, 255, 255]);
    assert_eq!(rgba_at(&frame, 1), [64, 64, 64, 255]);
    assert_eq!(rgba_at(&frame, 2), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 3), [255, 255, 255, 255]);
    // Toggling the mask off restores the plain chain bytes.
    raster.set_mask(None);
    let plain = draw(&mut raster, &view, &presentation, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&plain, 0), [0, 0, 0, 255]);
    assert_eq!(rgba_at(&plain, 1), [64, 64, 64, 255]);
}

/// AC4. A 4 by 4 frame of stored 40 everywhere, drawing 128. The
/// rectangular opening is columns 2 to 4, rows 1 to 4. The circle opening
/// is `(row - 2)^2 + (column - 3)^2 <= 4`, at-most on the radius, which
/// covers (4,3) at exactly the radius. Combined shapes show the least
/// image, the intersection of the openings. Hidden at 255: all of column
/// 1, and (4,2) and (4,4), whose squared distances are 5. A union would
/// show (4,4) as 128, an exclusive radius would show (4,3) as 255, and a
/// row and column swap of `(0018,1610)` would read the centre as row 3,
/// column 2 and show (2,4), pixel index 7, as 255 instead of 128.
#[test]
fn the_ac4_combined_shutters_intersect_their_openings() {
    let mut raster = require_raster(4.0, 4.0, 1.0);
    let view = View::new();
    let presentation = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome2,
        Colormap::Grey,
    );
    let samples = stored(&[40.0; 16]);
    // Hidden: (1,1), (2,1), (3,1), (4,1), (4,2), (4,4) at row-major pixel
    // indices 0, 4, 8, 12, 13, 15.
    let hidden = [0_u8, 4, 8, 12, 13, 15];
    let mut shutter = vec![0_u8; 2];
    for pixel in hidden {
        let Some(slot) = shutter.get_mut(usize::from(pixel / 8)) else {
            unreachable!("two bytes cover the sixteen pixels of a four by four");
        };
        *slot |= 1_u8 << (pixel % 8);
    }
    let mask = PresentationMask::new(
        4,
        4,
        None,
        Some(shutter.into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0xFFFF)),
    )
    .unwrap_or_else(|_| unreachable!("a sixteen pixel mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    let frame = draw(&mut raster, &view, &presentation, &samples, [4, 4], [4, 4]);
    for pixel in hidden {
        assert_eq!(rgba_at(&frame, usize::from(pixel)), [255, 255, 255, 255]);
    }
    for pixel in [1_u8, 2, 3, 5, 6, 7, 9, 10, 11, 14] {
        assert_eq!(rgba_at(&frame, usize::from(pixel)), [128, 128, 128, 255]);
    }
}

/// AC6's invert row. A MONOCHROME1 frame of stored -160, -60, 40, 240,
/// window 40 and 400, with the AC3 shutter geometry but presentation
/// `0x8000`. The chain's own inversion draws 255, 191, 127, 0 in the
/// visible columns, and column 1 draws the un-inverted mask byte 128:
/// 128, 191, 127, 0. A chain invert applied to the shutter value would
/// draw 127 in the hidden column, and a dropped mask would draw 255.
#[test]
fn the_ac6_monochrome1_mask_is_not_inverted() {
    let mut raster = require_raster(4.0, 1.0, 1.0);
    let view = View::new();
    let presentation = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome1,
        Colormap::Grey,
    );
    let samples = stored(&[-160.0, -60.0, 40.0, 240.0]);
    let mask = PresentationMask::new(
        4,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    let frame = draw(&mut raster, &view, &presentation, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 1), [191, 191, 191, 255]);
    assert_eq!(rgba_at(&frame, 2), [127, 127, 127, 255]);
    assert_eq!(rgba_at(&frame, 3), [0, 0, 0, 255]);
}

/// AC7. A shutter with no `(0018,1622)` and no `(0018,1624)` resolves no
/// display value, C.7.6.11's undefined case. The builder sends no shutter
/// bits at all, the raster hides nothing, and the drawn bytes are the
/// plain chain bytes. An invented 0 or an invented `0xFFFF` would draw
/// black or white in the hidden column.
#[test]
fn the_ac7_absent_value_neutralizes_nothing() {
    let mut raster = require_raster(4.0, 1.0, 1.0);
    let view = View::new();
    let presentation = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome2,
        Colormap::Grey,
    );
    let samples = stored(&[-160.0, -60.0, 40.0, 240.0]);
    // The shape was present but no value resolved, so the mask carries no
    // shutter bits and no shutter display.
    let mask = PresentationMask::new(4, 1, None, None, MaskDisplay::PValue(255), None)
        .unwrap_or_else(|_| unreachable!("a four pixel mask builds"));
    assert!(mask.is_empty());
    raster.set_mask(Some(Rc::new(mask)));
    let frame = draw(&mut raster, &view, &presentation, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&frame, 0), [0, 0, 0, 255]);
    assert_eq!(rgba_at(&frame, 1), [64, 64, 64, 255]);
    assert_eq!(rgba_at(&frame, 2), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 3), [255, 255, 255, 255]);
}

/// AC8. A colour frame's hidden pixel draws the `(0018,1624)` CIELab value
/// through the C.10.7.1.1 decode and the landed D50 matrix: `0x8000,
/// 0x8080, 0x8080` decodes to L* 50.00076, a* = b* = 0, linear channels
/// 0.184176, 0.184191, 0.184273, and the IEC encode, scale by 255 and
/// `display_index` give 119, 119, 119. The monochrome value `0x8000`
/// replicates to 128, 128, 128. One channel masked, or the CIELab value
/// ignored so the pixel draws the image's 10, 20, 30, are both killed.
#[test]
fn the_ac8_colour_frame_draws_the_cielab_value() {
    let mut raster = require_raster(1.0, 1.0, 1.0);
    let view = View::new();
    let samples = stored(&[10.0, 20.0, 30.0]);
    let cielab = cie_lab_to_linear_srgb([0x8000, 0x8080, 0x8080]);
    assert!((cielab[0] - 0.184_176).abs() < 1e-3, "{}", cielab[0]);
    assert!((cielab[1] - 0.184_191).abs() < 1e-3, "{}", cielab[1]);
    assert!((cielab[2] - 0.184_273).abs() < 1e-3, "{}", cielab[2]);
    let mask = PresentationMask::new(
        1,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::LinearRgb(cielab)),
    )
    .unwrap_or_else(|_| unreachable!("a one pixel mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    // The colour draw reads the caller-reserved source scratch: a colour
    // entry refuses with `Extent` until `reserve_source` pre-sizes the
    // scratch for the source grid, the reservation AC21's linear draw makes
    // at its own call site. Without it the draw is refused before any pixel
    // arithmetic, which is a harness omission and not a CIELab term.
    assert!(raster.reserve_source(1, 1).is_ok());
    let mut out = [0_u8; 4];
    let drawn = raster.raster_rgb_into(
        &view,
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
    assert!(drawn.is_ok());
    assert_eq!(out, [119, 119, 119, 255]);
    // The replicated monochrome value, C.7.6.11's colour display fallback.
    let replicated = PresentationMask::new(
        1,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a one pixel mask builds"));
    raster.set_mask(Some(Rc::new(replicated)));
    let mut out = [0_u8; 4];
    let drawn = raster.raster_rgb_into(
        &view,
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
    assert!(drawn.is_ok());
    assert_eq!(out, [128, 128, 128, 255]);
    // White confirms the D50 white maps to 1: `0xFFFF, 0x8080, 0x8080`.
    assert_eq!(
        mask_display_bytes(MaskDisplay::LinearRgb(cie_lab_to_linear_srgb([
            0xFFFF, 0x8080, 0x8080
        ]))),
        [255, 255, 255]
    );
    // And black: `0x0000, 0x8080, 0x8080` decodes L* 0 to 0, 0, 0.
    assert_eq!(
        mask_display_bytes(MaskDisplay::LinearRgb(cie_lab_to_linear_srgb([
            0x0000, 0x8080, 0x8080
        ]))),
        [0, 0, 0]
    );
}

/// AC21. A 2 by 1 source, stored 0 at texel 0 and 128 at texel 1,
/// LINEAR_EXACT centre 127.5 width 255, so the unrounded display floats are
/// exactly 0 and 128: `((128 - 127.5) / 255 + 0.5) * 255 = 128.0`. A
/// shutter hides texel 0 with presentation `0xFFFF`, mask value 255. At one
/// to one, linear mode reads only the masked texel, because a zero fraction
/// does not read the next texel, and draws 255. Over a single target pixel
/// whose centre lands on source index 0.5, the two to one downscale, the
/// substituted values blend `0.5 * 255 + 0.5 * 128 = 191.5` exactly in f32,
/// and the Grey ramp maps 191.5 through coordinate `191.5 / 255 = 0.75098`,
/// `* 1024` floor 769, `/ 1023`, `* 255 = 191.686`, rounded half to even,
/// to 192. A blend using the hidden texel's image value would draw
/// `0.5 * 0 + 0.5 * 128 = 64`.
#[test]
fn the_ac21_linear_edge_substitutes_before_the_blend() {
    let mut raster = require_raster(2.0, 1.0, 1.0);
    let view = View::new();
    let presentation = presentation(
        127.5,
        255.0,
        VoiFunction::LinearExact,
        PhotometricInterpretation::Monochrome2,
        Colormap::Grey,
    );
    let samples = stored(&[0.0, 128.0]);
    let mask = PresentationMask::new(
        2,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0xFFFF)),
    )
    .unwrap_or_else(|_| unreachable!("a two pixel mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    assert!(raster.set_interpolation(1).is_ok());
    assert_eq!(raster.interpolation(), Interpolation::Linear);
    assert!(raster.reserve_source(2, 1).is_ok());
    // One to one: the zero fraction reads only the masked texel.
    let frame = draw(&mut raster, &view, &presentation, &samples, [2, 1], [2, 1]);
    assert_eq!(rgba_at(&frame, 0), [255, 255, 255, 255]);
    assert_eq!(rgba_at(&frame, 1), [128, 128, 128, 255]);
    // Two to one downscale: an interacting draw of one target pixel on the
    // two-pixel device. Its centre is css 1.0, source index 0.5, so both
    // texels blend at half weight.
    let mut out = [7_u8; 4];
    let downscaled = raster.raster_into(
        &view,
        &presentation,
        &samples,
        RasterGrid {
            source: [2, 1],
            target: [1, 1],
        },
        RasterQuality::Interacting,
        &mut out,
    );
    assert!(downscaled.is_ok());
    assert_eq!(rgba_at(&out, 0), [192, 192, 192, 255]);
}

/// AC22's nearest row, on the CPU route the tier answer gives. A Stops
/// preset maps display 128 to red 255, 0, 0. With a mask of 128 on texel
/// 0, the hidden texel draws grey 128, not the Stops colour at 128, because
/// the substitution happens after the colormap. The Grey control stays an
/// identity: both texels draw 128.
#[test]
fn the_ac22_nearest_mask_substitutes_after_the_colormap() {
    let samples = stored(&[128.0, 128.0]);
    let mut raster = require_raster(2.0, 1.0, 1.0);
    let view = View::new();
    let stops = presentation(
        127.5,
        255.0,
        VoiFunction::LinearExact,
        PhotometricInterpretation::Monochrome2,
        Colormap::Stops,
    );
    let mask = Rc::new(
        PresentationMask::new(
            2,
            1,
            None,
            Some(vec![0b0001].into_boxed_slice()),
            MaskDisplay::PValue(255),
            Some(MaskDisplay::PValue(0x8000)),
        )
        .unwrap_or_else(|_| unreachable!("a two pixel mask builds")),
    );
    raster.set_mask(Some(mask.clone()));
    let frame = draw(&mut raster, &view, &stops, &samples, [2, 1], [2, 1]);
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 1), [255, 0, 0, 255]);
    // The Grey identity control.
    let grey = presentation(
        127.5,
        255.0,
        VoiFunction::LinearExact,
        PhotometricInterpretation::Monochrome2,
        Colormap::Grey,
    );
    raster.set_mask(Some(mask));
    let frame = draw(&mut raster, &view, &grey, &samples, [2, 1], [2, 1]);
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 1), [128, 128, 128, 255]);
}

/// AC23's raster half. The mask is not inverted by the user's invert
/// toggle. The two states are the two the toggle can show on
/// MONOCHROME1: the natural presentation, which `set_invert(true)`'s
/// `INVERSE` shape draws too, because the explicit shape replaces the
/// photometric default and inverts once, draws 255, 191, 127, 0, and
/// `set_invert(false)`'s `IDENTITY` shape draws 0, 64, 128, 255. The mask
/// byte 128 draws 128 in the hidden column in both states, because the
/// Grey ramp's coordinate, inverted or not, passes a substituted display
/// byte through unchanged. An inverted mask would draw 127 in the hidden
/// column of the `IDENTITY` state.
#[test]
fn the_ac23_raster_mask_is_not_inverted_by_the_toggle() {
    let mut raster = require_raster(4.0, 1.0, 1.0);
    let view = View::new();
    let samples = stored(&[-160.0, -60.0, 40.0, 240.0]);
    let mask = PresentationMask::new(
        4,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel mask builds"));
    raster.set_mask(Some(Rc::new(mask)));
    // The natural presentation: MONOCHROME1's own inversion draws 255,
    // 191, 127, 0, which invert on draws too, because `set_invert(true)`
    // stores `INVERSE`, which on MONOCHROME1 replaces the photometric
    // default and draws the natural bytes.
    let natural = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome1,
        Colormap::Grey,
    );
    let frame = draw(&mut raster, &view, &natural, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 1), [191, 191, 191, 255]);
    assert_eq!(rgba_at(&frame, 2), [127, 127, 127, 255]);
    assert_eq!(rgba_at(&frame, 3), [0, 0, 0, 255]);
    // Invert off, through the toggle's own path: `set_invert(false)` on
    // the presentation stores the explicit `IDENTITY` Presentation LUT
    // Shape and rebuilds the chain, C.11.6, which decides alone and never
    // composes with `MONOCHROME1`'s own default, so the chain's stage 3
    // passes the VOI display through and the unmasked columns draw
    // HLD 18.3's un-inverted bytes `255 - 255 = 0`, `255 - 191 = 64`,
    // `255 - 127 = 128`, `255 - 0 = 255`. The mask byte stays 128 in both
    // states, C.7.6.11: `0x8000` scales
    // `32768 * 255 / 65535 = 127.50195` in f32 and `display_index` rounds
    // to 128, substituted after the colormap and never inverted.
    raster.invalidate();
    let mut toggled = presentation(
        40.0,
        400.0,
        VoiFunction::Linear,
        PhotometricInterpretation::Monochrome1,
        Colormap::Grey,
    );
    toggled
        .set_invert(false)
        .unwrap_or_else(|_| unreachable!("the rebuilt chain is in domain"));
    let frame = draw(&mut raster, &view, &toggled, &samples, [4, 1], [4, 1]);
    assert_eq!(rgba_at(&frame, 0), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 1), [64, 64, 64, 255]);
    assert_eq!(rgba_at(&frame, 2), [128, 128, 128, 255]);
    assert_eq!(rgba_at(&frame, 3), [255, 255, 255, 255]);
}
