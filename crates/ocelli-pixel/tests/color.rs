//! DICOM PS3.3 C.7.6.3.1.2 and C.7.6.3.1.3 colour fixtures.
//!
//! Every expected value here was computed in exact rational arithmetic from
//! the standard's stated `RGB -> YBR` forward equations, inverted, and none of
//! it was read out of this repository's own output. HLD 27.2 R2.
//!
//! **The fixtures state YBR and assert RGB, never the reverse.** The standard's
//! coefficients are rounded to four decimals and the resulting matrix is not
//! exactly normalised, so a saturated primary encodes forward to `Cb = 255.5`.
//! Building an expected value through that intermediate would assert something
//! the wire cannot hold.

use ocelli_core::Stored;
use ocelli_pixel::{
    ByteOrder, ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, ImageDimensions,
    PhotometricInterpretation, PixelDataEncoding, PixelError, PixelRepresentation,
    PlanarConfiguration, Rgb, SampleLayout, StoredBits, StoredPixelDescription, VideoColour,
    VideoPlanes,
};

/// Ten times tighter than the f32 accumulation this arithmetic can produce and
/// twenty times tighter than the 0.020028 divergence between the inverse of
/// PS3.3's stated matrix and the textbook BT.601 inverse. So substituting
/// BT.601 constants for the transcribed ones makes every YBR row below red,
/// which is the mutation this tolerance exists to stay sensitive to.
const TOLERANCE: f32 = 0.001;

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok(), "{result:?}");
        let Ok(value) = result else { return };
        value
    }};
}

#[track_caller]
fn assert_rgb_close(actual: Rgb, expected: (f32, f32, f32)) {
    let (r, g, b) = expected;
    assert!(
        (actual.r - r).abs() < TOLERANCE
            && (actual.g - g).abs() < TOLERANCE
            && (actual.b - b).abs() < TOLERANCE,
        "was ({}, {}, {}), wanted ({r}, {g}, {b})",
        actual.r,
        actual.g,
        actual.b
    );
}

/// Samples per Pixel as a real header would carry it.
///
/// Spelled out here rather than asked of `PhotometricInterpretation`, because
/// `SampleLayout::new` exists to check the header's Samples per Pixel against
/// the photometric interpretation. A test that derived one from the other
/// would hand the validator its own answer.
fn samples_for(photometric: PhotometricInterpretation) -> u8 {
    match photometric {
        PhotometricInterpretation::Monochrome1
        | PhotometricInterpretation::Monochrome2
        | PhotometricInterpretation::PaletteColor => 1,
        PhotometricInterpretation::Rgb
        | PhotometricInterpretation::YbrFull
        | PhotometricInterpretation::YbrFull422
        | PhotometricInterpretation::YbrPartial422
        | PhotometricInterpretation::YbrPartial420
        | PhotometricInterpretation::YbrIct
        | PhotometricInterpretation::YbrRct
        | PhotometricInterpretation::Xyb => 3,
    }
}

fn layout(
    photometric: PhotometricInterpretation,
    planar: Option<PlanarConfiguration>,
) -> Result<SampleLayout, PixelError> {
    SampleLayout::new(samples_for(photometric), photometric, planar)
}

/// One frame of three-sample interleaved evidence, resolved with no decoder
/// claim at all, which is the native uncompressed case.
fn native_interleaved(
    photometric: PhotometricInterpretation,
) -> Result<ColorTransform, PixelError> {
    ColorTransform::resolve(
        layout(photometric, Some(PlanarConfiguration::Interleaved))?,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )
}

fn stored(values: &[f32]) -> Vec<Stored> {
    values.iter().copied().map(Stored).collect()
}

// ---------------------------------------------------------------------------
// YBR_FULL, PS3.3 C.7.6.3.1.2
// ---------------------------------------------------------------------------

/// The eight rows, each computed from the exact inverse of the stated matrix.
///
/// ```text
/// R = 1.000000000 Y - 0.000036820 Cb' + 1.401987577 Cr'
/// G = 1.000000000 Y - 0.344113281 Cb' - 0.714103821 Cr'
/// B = 1.000000000 Y + 1.771978117 Cb' - 0.000134583 Cr'
/// ```
///
/// with `Cb' = Cb - 128` and `Cr' = Cr - 128`.
const YBR_FULL_ROWS: [([f32; 3], (f32, f32, f32)); 8] = [
    // Neutral chroma must reproduce the luma exactly on all three channels.
    // A dropped or mistyped luma coefficient moves these three rows and
    // nothing else would.
    ([0.0, 128.0, 128.0], (0.0, 0.0, 0.0)),
    ([255.0, 128.0, 128.0], (255.0, 255.0, 255.0)),
    ([128.0, 128.0, 128.0], (128.0, 128.0, 128.0)),
    // Near each primary. These are the rows a transposed Cb and Cr moves.
    ([76.0, 85.0, 255.0], (254.054_01, 0.105_685_8, -0.212_151_1)),
    ([150.0, 44.0, 21.0], (-0.009_577_9, 255.314_62, 1.168_238_6)),
    (
        [29.0, 255.0, 107.0],
        (-0.446_415_3, 0.293_793_5, 254.044_05),
    ),
    // An arbitrary interior colour, which no boundary convention reaches.
    ([79.0, 101.0, 163.0], (128.070_56, 63.297_425, 31.151_88)),
    // A studio-swing-looking triple read as full range. It is the row that
    // goes red if the two YBR arms are ever swapped.
    ([16.0, 16.0, 240.0], (173.026_73, -25.438_94, -182.476_62)),
];

#[test]
fn ybr_full_inverts_the_ps3_3_c_7_6_3_1_2_matrix() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull));
    for (ybr, expected) in YBR_FULL_ROWS {
        let source = stored(&ybr);
        let mut destination = [Rgb::BLACK];
        assert_eq!(transform.map_into(&source, &mut destination, 1), Ok(()));
        assert_rgb_close(destination[0], expected);
    }
}

/// Nothing is clamped to `[0, 255]`.
///
/// Three of the eight rows above are negative on at least one channel, which
/// is the rounded forward matrix's own residue rather than a defect. A stage
/// that clamped would hide it, and clamping belongs with the rounding decision
/// at the render or export boundary. HLD 27.3 makes that a review item
/// wherever it lands, so it is not made silently here.
#[test]
fn out_of_gamut_results_are_reported_rather_than_clamped() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull));
    let source = stored(&[16.0, 16.0, 240.0]);
    let mut destination = [Rgb::BLACK];
    assert_eq!(transform.map_into(&source, &mut destination, 1), Ok(()));
    assert!(destination[0].b < -182.0);
    assert!(destination[0].r > 173.0);
}

// ---------------------------------------------------------------------------
// YBR_PARTIAL_422, PS3.3 C.7.6.3.1.2
// ---------------------------------------------------------------------------

/// ```text
/// R = 1.164415463 Y' - 0.000095036 Cb' + 1.596001878 Cr'
/// G = 1.164415463 Y' - 0.391724564 Cb' - 0.813013368 Cr'
/// B = 1.164415463 Y' + 2.017290682 Cb' - 0.000135273 Cr'
/// ```
///
/// with `Y' = Y - 16`, which is the offset a full-range implementation omits.
const YBR_PARTIAL_ROWS: [([f32; 3], (f32, f32, f32)); 5] = [
    // Studio black. THIS IS THE ROW THAT PROVES THE +16 OFFSET. Omitting it
    // gives 18.630647 on every channel, which is 18.6 of 255 and cannot hide
    // inside any tolerance this suite would accept.
    ([16.0, 128.0, 128.0], (0.0, 0.0, 0.0)),
    ([235.0, 128.0, 128.0], (255.006_99, 255.006_99, 255.006_99)),
    // Below studio black is legal on the wire and stays negative. A stage that
    // clamped the input to the studio range would move this row to zero.
    ([0.0, 128.0, 128.0], (-18.630_647, -18.630_647, -18.630_647)),
    ([126.0, 128.0, 128.0], (128.085_7, 128.085_7, 128.085_7)),
    (
        [81.0, 90.0, 240.0],
        (254.442_83, -0.484_958_7, -0.985_191_4),
    ),
];

#[test]
fn ybr_partial_422_applies_the_studio_swing_offset_and_gain() {
    let transform = require_ok!(ColorTransform::resolve(
        require_ok!(layout(
            PhotometricInterpretation::YbrPartial422,
            Some(PlanarConfiguration::Interleaved)
        )),
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    ));
    // Two pixels, because 4:2:2 is stored in pairs. Both carry the same
    // chroma, so each row below is asserted twice and the pair alignment is
    // exercised at the same time.
    for (ybr, expected) in YBR_PARTIAL_ROWS {
        let [y, cb, cr] = ybr;
        let source = stored(&[y, y, cb, cr]);
        let mut destination = [Rgb::BLACK; 2];
        assert_eq!(transform.map_into(&source, &mut destination, 2), Ok(()));
        assert_rgb_close(destination[0], expected);
        assert_rgb_close(destination[1], expected);
    }
}

/// The partial-range arm is not the full-range arm with different numbers.
///
/// Feeding the same triple to both must disagree, or the two `match` arms
/// could be collapsed by a later reader without any test noticing.
#[test]
fn the_two_ybr_ranges_do_not_agree_on_the_same_triple() {
    let full = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull));
    let source = stored(&[16.0, 128.0, 128.0]);
    let mut destination = [Rgb::BLACK];
    assert_eq!(full.map_into(&source, &mut destination, 1), Ok(()));
    // Full range reads studio black as 16, partial range reads it as 0.
    assert_rgb_close(destination[0], (16.0, 16.0, 16.0));
}

// ---------------------------------------------------------------------------
// YBR_FULL_422 chroma replication, PS3.3 C.7.6.3.1.2
// ---------------------------------------------------------------------------

/// One wire pair `Y1 Y2 Cb Cr` becomes two pixels sharing the chroma.
///
/// Replication rather than interpolation, because PS3.3 names no filter. See
/// the design plan's "What the specification does not cover" item 5.
#[test]
fn ybr_full_422_replicates_chroma_across_the_pair() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull422));
    // Y1 = 60, Y2 = 200, Cb = 90, Cr = 170.
    let source = stored(&[60.0, 200.0, 90.0, 170.0]);
    let mut destination = [Rgb::BLACK; 2];
    assert_eq!(transform.map_into(&source, &mut destination, 2), Ok(()));
    // Exact: (118.8848774, 43.0839442, -7.3408209) and
    //        (258.8848774, 183.0839442, 132.6591791). Written as the shortest
    //        decimals that round-trip to the nearest f32, per
    //        clippy::excessive_precision.
    assert_rgb_close(destination[0], (118.884_88, 43.083_942, -7.340_821));
    assert_rgb_close(destination[1], (258.884_9, 183.083_94, 132.659_18));
    // The two luma values differ by exactly 140, and so does every channel,
    // which is what shared chroma means and what an interpolating upsample
    // would break.
    assert!((destination[1].r - destination[0].r - 140.0).abs() < TOLERANCE);
    assert!((destination[1].g - destination[0].g - 140.0).abs() < TOLERANCE);
    assert!((destination[1].b - destination[0].b - 140.0).abs() < TOLERANCE);
}

/// A 4:2:2 frame is two bytes per pixel and not three.
///
/// `scripts/tests/test_corpus_synth.py::test_ybr_full_422_frame_is_two_bytes_per_pixel`
/// asserts this about the corpus. This is the counterpart asserting it about
/// the unpacker, which until F-030 demanded three bytes per pixel from a
/// source that holds two and so could not read the corpus row at all.
#[test]
fn a_4_2_2_frame_is_two_stored_samples_per_pixel() {
    let dimensions = require_ok!(ImageDimensions::new(12, 20));
    let description = StoredPixelDescription::new(
        dimensions,
        require_ok!(layout(
            PhotometricInterpretation::YbrFull422,
            Some(PlanarConfiguration::Interleaved)
        )),
        require_ok!(StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)),
    );
    assert_eq!(description.sample_count(), Ok(12 * 20 * 2));
    assert_eq!(description.sample_count(), Ok(480));

    // The same frame as RGB is three per pixel, so the 4:2:2 answer is not
    // simply what every three-sample layout returns.
    let rgb = StoredPixelDescription::new(
        dimensions,
        require_ok!(layout(
            PhotometricInterpretation::Rgb,
            Some(PlanarConfiguration::Interleaved)
        )),
        require_ok!(StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)),
    );
    assert_eq!(rgb.sample_count(), Ok(12 * 20 * 3));
}

/// An odd `Columns` cannot hold whole chroma pairs, so it is refused.
#[test]
fn odd_columns_are_refused_for_subsampled_chroma() {
    let description = StoredPixelDescription::new(
        require_ok!(ImageDimensions::new(12, 19)),
        require_ok!(layout(
            PhotometricInterpretation::YbrFull422,
            Some(PlanarConfiguration::Interleaved)
        )),
        require_ok!(StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)),
    );
    assert_eq!(
        description.sample_count(),
        Err(PixelError::SubsampledChromaAlignment)
    );
    // And the refusal reaches `unpack`, which calls it before any length
    // arithmetic, so no buffer is sized from a count that does not exist.
    let mut destination = [Stored(77.0)];
    assert_eq!(
        description.unpack(&[0], ByteOrder::LittleEndian, &mut destination),
        Err(PixelError::SubsampledChromaAlignment)
    );
    assert_eq!(destination[0].0.to_bits(), 77.0_f32.to_bits());
}

// ---------------------------------------------------------------------------
// Planar Configuration, PS3.3 C.7.6.3.1.3
// ---------------------------------------------------------------------------

/// Three RGB pixels, red-ish, green-ish and blue-ish, in both wire layouts.
const INTERLEAVED: [f32; 9] = [200.0, 30.0, 40.0, 50.0, 210.0, 60.0, 70.0, 80.0, 220.0];
const PLANAR: [f32; 9] = [200.0, 50.0, 70.0, 30.0, 210.0, 80.0, 40.0, 60.0, 220.0];

#[test]
fn the_same_image_reads_identically_in_both_planar_layouts() {
    let interleaved = require_ok!(ColorTransform::resolve(
        require_ok!(layout(
            PhotometricInterpretation::Rgb,
            Some(PlanarConfiguration::Interleaved)
        )),
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    ));
    let planar = require_ok!(ColorTransform::resolve(
        require_ok!(layout(
            PhotometricInterpretation::Rgb,
            Some(PlanarConfiguration::Planar)
        )),
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    ));

    let mut from_interleaved = [Rgb::BLACK; 3];
    let mut from_planar = [Rgb::BLACK; 3];
    assert_eq!(
        interleaved.map_into(&stored(&INTERLEAVED), &mut from_interleaved, 3),
        Ok(())
    );
    assert_eq!(
        planar.map_into(&stored(&PLANAR), &mut from_planar, 3),
        Ok(())
    );

    for (interleaved_pixel, planar_pixel) in from_interleaved.iter().zip(from_planar.iter()) {
        assert_rgb_close(
            *interleaved_pixel,
            (planar_pixel.r, planar_pixel.g, planar_pixel.b),
        );
    }
    // And they are the pixels intended, not merely equal to each other. Two
    // identically wrong readings would satisfy the loop above on its own.
    assert_rgb_close(from_interleaved[0], (200.0, 30.0, 40.0));
    assert_rgb_close(from_interleaved[1], (50.0, 210.0, 60.0));
    assert_rgb_close(from_interleaved[2], (70.0, 80.0, 220.0));
}

/// PS3.3 C.7.6.3.1.3: Planar Configuration "is required to be 0 when the
/// Pixel Data is encapsulated". A header saying 1 for an encapsulated frame is
/// ignored rather than honoured, and the same header is honoured for a native
/// one. Both directions, because asserting only the first cannot tell
/// "ignored correctly" from "never read at all".
#[test]
fn planar_configuration_is_honoured_natively_and_ignored_when_encapsulated() {
    let declared_planar = require_ok!(layout(
        PhotometricInterpretation::Rgb,
        Some(PlanarConfiguration::Planar)
    ));

    let native = require_ok!(ColorTransform::resolve(
        declared_planar,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    ));
    let encapsulated = require_ok!(ColorTransform::resolve(
        declared_planar,
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    ));

    let mut native_out = [Rgb::BLACK; 3];
    let mut encapsulated_out = [Rgb::BLACK; 3];
    assert_eq!(
        native.map_into(&stored(&PLANAR), &mut native_out, 3),
        Ok(())
    );
    assert_eq!(
        encapsulated.map_into(&stored(&PLANAR), &mut encapsulated_out, 3),
        Ok(())
    );

    // Native honours the 1 and reads the planes.
    assert_rgb_close(native_out[0], (200.0, 30.0, 40.0));
    // Encapsulated ignores it and reads the same bytes interleaved, so the
    // first pixel is the first three wire samples.
    assert_rgb_close(encapsulated_out[0], (200.0, 50.0, 70.0));
}

// ---------------------------------------------------------------------------
// The resolution, and the double-conversion guard
// ---------------------------------------------------------------------------

/// A decoder that already produced RGB must not have a second conversion
/// applied on top of its own.
///
/// This is the defect `docs/sprints/CURRENT_SPRINT.md` names first and the
/// F-024 AS_BUILT entry's closing note left due. A JPEG frame whose DICOM
/// header still reads `YBR_FULL_422` is RGB in the buffer, and converting it
/// again darkens and shifts hue on an image that still looks like an image.
///
/// **A greyscale fixture cannot show this**, which is why the same samples are
/// asserted both ways in one test.
#[test]
fn a_decoder_converted_frame_is_not_converted_a_second_time() {
    let header = require_ok!(layout(
        PhotometricInterpretation::YbrFull422,
        Some(PlanarConfiguration::Interleaved)
    ));
    let samples = [200.0, 30.0, 40.0, 50.0, 210.0, 60.0];

    let already_rgb = require_ok!(ColorTransform::resolve(
        header,
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Rgb,
        DecodedLayout::Interleaved,
        None,
    ));
    let mut untouched = [Rgb::BLACK; 2];
    assert_eq!(
        already_rgb.map_into(&stored(&samples), &mut untouched, 2),
        Ok(())
    );
    assert_rgb_close(untouched[0], (200.0, 30.0, 40.0));
    assert_rgb_close(untouched[1], (50.0, 210.0, 60.0));

    // The identical samples, with the decoder claiming nothing, DO convert.
    // Without this half the test would also pass against an implementation
    // that never converts anything at all.
    let preserved = require_ok!(ColorTransform::resolve(
        header,
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Preserved,
        DecodedLayout::Interleaved,
        None,
    ));
    let mut converted = [Rgb::BLACK; 2];
    assert_eq!(
        preserved.map_into(&stored(&samples[0..4]), &mut converted, 2),
        Ok(())
    );
    assert!((converted[0].r - 200.0).abs() > 1.0);
}

/// PS3.3 permits `YBR_ICT` and `YBR_RCT` only with JPEG 2000, where the
/// codestream's multiple component transform carries them and the decoder
/// performs the inverse. `crates/ocelli-codec/src/jpeg2000.rs` refuses
/// `mct != 0`, so neither can reach this stage still in that space.
///
/// RCT is an integer lifting transform and not a matrix at all, so applying
/// the full-range matrix to it would produce a plausible image in the wrong
/// colours. Refusing is HLD section 31's rule.
#[test]
fn the_two_jpeg_2000_transform_spaces_are_the_codec_s_to_invert() {
    for photometric in [
        PhotometricInterpretation::YbrIct,
        PhotometricInterpretation::YbrRct,
    ] {
        assert_eq!(
            native_interleaved(photometric),
            Err(PixelError::CodecOwnedColorTransform)
        );
        // Under a decoder that reports RGB the question does not arise,
        // because the resolution has already replaced the space.
        let resolved = ColorTransform::resolve(
            require_ok!(layout(photometric, Some(PlanarConfiguration::Interleaved))),
            PixelDataEncoding::Encapsulated,
            DecodedPhotometric::Rgb,
            DecodedLayout::Interleaved,
            None,
        );
        assert!(resolved.is_ok(), "{resolved:?}");
    }
}

/// PS3.3 C.7.6.3.1.2 names `XYB` and gives no conversion matrix. The JPEG XL
/// decoder owns the conversion. A preserved report must not invent one.
#[test]
fn xyb_is_codec_owned() {
    assert_eq!(
        native_interleaved(PhotometricInterpretation::Xyb),
        Err(PixelError::CodecOwnedColorTransform)
    );
    let resolved = require_ok!(ColorTransform::resolve(
        require_ok!(layout(
            PhotometricInterpretation::Xyb,
            Some(PlanarConfiguration::Interleaved)
        )),
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Rgb,
        DecodedLayout::Interleaved,
        None,
    ));
    // Stored 10, 20, 30 stay 10, 20, 30. There is no matrix to apply.
    let mut out = [Rgb::BLACK; 1];
    assert_eq!(
        resolved.map_into(&stored(&[10.0, 20.0, 30.0]), &mut out, 1),
        Ok(())
    );
    let Some(pixel) = out.first().copied() else {
        return;
    };
    assert_rgb_close(pixel, (10.0, 20.0, 30.0));
}

/// Stage 3 and stage 4 partition the photometric interpretations exactly.
///
/// `PresentationTransform::new` refuses every colour space with
/// `PresentationLutNotApplicable`. `ColorTransform::resolve` refuses both
/// monochrome ones with `ColorTransformNotApplicable`. Together they mean a
/// frame reaches exactly one of the two stages, never both and never neither.
#[test]
fn monochrome_frames_belong_to_stage_three_and_are_refused_here() {
    for photometric in [
        PhotometricInterpretation::Monochrome1,
        PhotometricInterpretation::Monochrome2,
    ] {
        assert_eq!(
            ColorTransform::resolve(
                require_ok!(layout(photometric, None)),
                PixelDataEncoding::Native,
                DecodedPhotometric::Preserved,
                DecodedLayout::Preserved,
                None,
            ),
            Err(PixelError::ColorTransformNotApplicable)
        );
    }
}

// ---------------------------------------------------------------------------
// The caller-buffer contract
// ---------------------------------------------------------------------------

/// The crate's standing rule: both lengths are checked before the first
/// destination element is written.
#[test]
fn mapping_refuses_a_length_mismatch_before_writing() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::Rgb));
    let mut destination = [Rgb {
        r: 77.0,
        g: 77.0,
        b: 77.0,
    }];

    // One pixel of RGB is three stored samples, so two is short and four is
    // long. Both are refused and neither writes.
    assert_eq!(
        transform.map_into(&stored(&[1.0, 2.0]), &mut destination, 1),
        Err(PixelError::SourceLength)
    );
    assert_eq!(destination[0].r.to_bits(), 77.0_f32.to_bits());
    assert_eq!(
        transform.map_into(&stored(&[1.0, 2.0, 3.0, 4.0]), &mut destination, 1,),
        Err(PixelError::SourceLength)
    );
    assert_eq!(destination[0].r.to_bits(), 77.0_f32.to_bits());
}

/// PS3.3 C.7.6.3.1.2 pairs pixels horizontally. Three columns and two rows
/// is six pixels, which is even, and the third pixel still shares chroma
/// with the first pixel of the next row.
#[test]
fn odd_columns_are_refused_even_when_the_pixel_count_is_even() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull422));
    let mut destination = [Rgb::BLACK; 6];
    assert_eq!(
        transform.map_into(
            &stored(&[
                1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
            ]),
            &mut destination,
            3,
        ),
        Err(PixelError::SubsampledChromaAlignment)
    );
    assert_eq!(destination[0].r.to_bits(), 0.0_f32.to_bits());
}

/// A 4:2:2 destination holding an odd number of pixels splits a chroma pair.
#[test]
fn an_odd_pixel_count_is_refused_for_subsampled_chroma() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull422));
    let mut destination = [Rgb::BLACK; 3];
    assert_eq!(
        transform.map_into(
            &stored(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
            &mut destination,
            2,
        ),
        Err(PixelError::SubsampledChromaAlignment)
    );
}

// ---------------------------------------------------------------------------
// Display scaling of colour samples, F-239 item 11 and AC11
// ---------------------------------------------------------------------------

use ocelli_pixel::ColourWindow;

/// PS3.3 C.7.6.3.1 gives Bits Stored as the range of each sample, so a
/// sample of `n` bits is shifted right by `n - 8` for `9 <= n <= 16` before
/// stage 4, and taken as it is at 8. The operator's answer to F-239's
/// question 8.
///
/// ```text
/// Bits Stored 12, shift 4:  4095 >> 4 = 255   2048 >> 4 = 128   15 >> 4 = 0
/// Bits Stored 16, shift 8:  4095 >> 8 = 15    2048 >> 8 = 8     15 >> 8 = 0
/// ```
///
/// Shifting by Bits Allocated 16 instead of Bits Stored 12 gives the second
/// row for the first frame, which is the mutation this fixture rejects.
/// cornerstone3D's saturation gives `255 255 15`.
#[test]
fn colour_above_8_bits_is_shifted_by_bits_stored() {
    let twelve = require_ok!(DisplayScale::from_bits(12));
    let sixteen = require_ok!(DisplayScale::from_bits(16));
    let rgb = require_ok!(native_interleaved(PhotometricInterpretation::Rgb));

    let at_twelve = require_ok!(rgb.clone().with_sample_scale(twelve));
    let mut destination = [Rgb::BLACK];
    assert_eq!(
        at_twelve.map_into(&stored(&[4095.0, 2048.0, 15.0]), &mut destination, 1),
        Ok(())
    );
    assert_eq!(
        [destination[0].r, destination[0].g, destination[0].b].map(f32::to_bits),
        [255.0_f32, 128.0, 0.0].map(f32::to_bits)
    );

    let at_sixteen = require_ok!(rgb.with_sample_scale(sixteen));
    assert_eq!(
        at_sixteen.map_into(&stored(&[4095.0, 2048.0, 15.0]), &mut destination, 1),
        Ok(())
    );
    assert_eq!(
        [destination[0].r, destination[0].g, destination[0].b].map(f32::to_bits),
        [15.0_f32, 8.0, 0.0].map(f32::to_bits)
    );
}

/// The shift happens before stage 4, so the 8-bit YCbCr matrix and its
/// `+ 128` chroma offset meet an 8-bit value.
///
/// ```text
/// 1600 >> 4 = 100   2400 >> 4 = 150   1440 >> 4 = 90
/// ```
///
/// and `100 150 90` is the AC3 triple, `Cb' = 22`, `Cr' = -38`:
///
/// ```text
/// R = 100 - 0.00003682 * 22 + 1.4019876 * -38 = 46.72366
/// G = 100 - 0.3441133 * 22 - 0.7141038 * -38  = 119.56544
/// B = 100 + 1.7719781 * 22 - 0.000134583 * -38 = 138.98863
/// ```
///
/// Shifting after the matrix would subtract 128 from a 12-bit chroma and give
/// a different colour entirely.
#[test]
fn a_ybr_sample_is_shifted_before_the_matrix() {
    let transform = require_ok!(
        require_ok!(native_interleaved(PhotometricInterpretation::YbrFull))
            .with_sample_scale(require_ok!(DisplayScale::from_bits(12)))
    );
    let mut destination = [Rgb::BLACK];
    assert_eq!(
        transform.map_into(&stored(&[1600.0, 2400.0, 1440.0]), &mut destination, 1),
        Ok(())
    );
    assert_rgb_close(destination[0], (46.723_66, 119.565_44, 138.988_63));
}

/// Eight bits is the identity, nine to sixteen shift, and everything else is
/// refused by name rather than clamped into range.
#[test]
fn a_display_scale_outside_8_to_16_bits_is_refused() {
    for bits in [0_u16, 1, 7, 17, 32] {
        assert_eq!(
            DisplayScale::from_bits(bits),
            Err(PixelError::UnsupportedColourDepth),
            "{bits}"
        );
    }
    for (bits, shift) in [(8_u16, 0_u8), (9, 1), (10, 2), (12, 4), (15, 7), (16, 8)] {
        assert_eq!(require_ok!(DisplayScale::from_bits(bits)).shift(), shift);
    }
    // A truncating shift, not a rounding one. 255 >> 8 is 0, where rounding
    // 255 / 256 would give 1. 65535 >> 8 is 255, 32768 >> 8 is 128.
    let sixteen = require_ok!(DisplayScale::from_bits(16));
    for (value, expected) in [
        (255.0_f32, 0.0_f32),
        (256.0, 1.0),
        (32_768.0, 128.0),
        (65_535.0, 255.0),
    ] {
        assert_eq!(
            sixteen.apply(value).to_bits(),
            expected.to_bits(),
            "{value}"
        );
    }
    let eight = require_ok!(DisplayScale::from_bits(8));
    assert_eq!(eight.apply(200.0).to_bits(), 200.0_f32.to_bits());
}

/// A palette frame's stored value is an index, PS3.3 C.7.6.3.1.5, so it is
/// never scaled. Its entries are scaled by `PaletteColorLut` instead.
#[test]
fn a_sample_scale_is_refused_on_a_palette_frame() {
    let red = require_ok!(ocelli_pixel::LutDescriptor::new(1, 0, 8, vec![1.0]));
    let green = require_ok!(ocelli_pixel::LutDescriptor::new(1, 0, 8, vec![2.0]));
    let blue = require_ok!(ocelli_pixel::LutDescriptor::new(1, 0, 8, vec![3.0]));
    let palette = require_ok!(ocelli_pixel::PaletteColorLut::new(red, green, blue));
    let transform = require_ok!(ColorTransform::resolve(
        require_ok!(layout(PhotometricInterpretation::PaletteColor, None)),
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        Some(palette),
    ));
    assert_eq!(
        transform.with_sample_scale(require_ok!(DisplayScale::from_bits(16))),
        Err(PixelError::SampleScaleNotApplicable)
    );
}

// ---------------------------------------------------------------------------
// Colour window and invert, deviation D-29 and AC19
// ---------------------------------------------------------------------------

/// cornerstone3D 5.8.2's colour window, `getVOILut.js:3`:
///
/// ```text
/// ((x - (c - 0.5)) / (w - 1) + 0.5) * 255, clamped to [0, 255]
/// ```
///
/// which is PS3.3 C.11.2.1.2's LINEAR with output range `0 ..= 255`, applied
/// to each channel. `generateColorLUT.js:13` to `:21` inverts after it as
/// `255 - y`. Every row is computed in `f32`:
///
/// ```text
/// w 100, c 128: lower = 127.5 - 49.5 = 78, upper = 177
///   100 -> ((100 - 127.5) / 99 + 0.5) * 255 = 56.666664
///   30  -> at or below 78, 0
///   200 -> above 177, 255
///   128 -> (0.5 / 99 + 0.5) * 255 = 128.78787
/// w 10, c 128: lower = 123, upper = 132
///   125 -> (-2.5 / 9 + 0.5) * 255 = 56.666664
///   128 -> ( 0.5 / 9 + 0.5) * 255 = 141.66667
///   130 -> ( 2.5 / 9 + 0.5) * 255 = 198.33334
/// w 2, c 128: lower = 127, upper = 128
///   127 -> 0, 128 -> (0.5 / 1 + 0.5) * 255 = 255, 0 -> 0
/// ```
///
/// **The width 10 rows exist to reject `w` in place of `w - 1`**, which gives
/// `63.75 140.25 191.25` there, while the width 100 rows alone would move by
/// less than a byte on two of their three channels. LINEAR_EXACT's `c` and `w`
/// give `51 127.5 178.5`.
#[test]
fn colour_window_is_linear_per_channel_and_inverted_after() {
    let rows: [(f32, f32, [f32; 3], [f32; 3]); 4] = [
        (128.0, 100.0, [100.0, 30.0, 200.0], [56.666_664, 0.0, 255.0]),
        (128.0, 100.0, [128.0, 128.0, 128.0], [128.787_87; 3]),
        (
            128.0,
            10.0,
            [125.0, 128.0, 130.0],
            [56.666_664, 141.666_67, 198.333_34],
        ),
        (128.0, 2.0, [127.0, 128.0, 0.0], [0.0, 255.0, 0.0]),
    ];
    for (center, width, input, expected) in rows {
        let window = require_ok!(ColourWindow::new(center, width, false));
        let source = [Rgb {
            r: input[0],
            g: input[1],
            b: input[2],
        }];
        let mut destination = [Rgb::BLACK];
        assert_eq!(window.map_into(&source, &mut destination), Ok(()));
        assert_rgb_close(destination[0], (expected[0], expected[1], expected[2]));

        // Inverted after the window, `0 + 255 - y`, so the same rows reflect.
        let inverted = require_ok!(ColourWindow::new(center, width, true));
        assert_eq!(inverted.map_into(&source, &mut destination), Ok(()));
        assert_rgb_close(
            destination[0],
            (
                255.0 - expected[0],
                255.0 - expected[1],
                255.0 - expected[2],
            ),
        );
    }
}

/// Inverting BEFORE the window is a different image, but only off centre.
///
/// The invert reflects about 127.5 and a window at centre 128 is symmetric
/// about 127.5 too, so at that centre the two orders give the same value and
/// every row above would pass either way. At centre 100 and width 100 the
/// window spans `lower = 99.5 - 49.5 = 50` to `upper = 149`:
///
/// ```text
/// window then invert: ((60 - 99.5) / 99 + 0.5) * 255 = 25.75758, 255 - that = 229.24242
/// invert then window: 255 - 60 = 195, above 149, so 255
/// ```
#[test]
fn the_colour_invert_follows_the_window_and_does_not_precede_it() {
    let inverted = require_ok!(ColourWindow::new(100.0, 100.0, true));
    let mut destination = [Rgb::BLACK];
    assert_eq!(
        inverted.map_into(
            &[Rgb {
                r: 60.0,
                g: 60.0,
                b: 60.0
            }],
            &mut destination
        ),
        Ok(())
    );
    assert_rgb_close(destination[0], (229.242_42, 229.242_42, 229.242_42));
}

/// `renderColorImage.js:30` to `:36` returns the unwindowed canvas when the
/// width is 255 or 256, the centre is 127 or 128 and invert is off. At width
/// 255 and centre 127 the formula would give
/// `((100 - 126.5) / 254 + 0.5) * 255 = 100.89567`, so applying it there is a
/// one-byte difference from the reference. The initial window is width 256
/// and centre 128, `createImage.js:321` to `:324`, which is the identity.
#[test]
fn the_identity_colour_window_is_skipped_as_the_reference_skips_it() {
    let source = [Rgb {
        r: 100.0,
        g: 10.0,
        b: 200.0,
    }];
    for (center, width) in [
        (127.0_f32, 255.0_f32),
        (128.0, 255.0),
        (127.0, 256.0),
        (128.0, 256.0),
    ] {
        let window = require_ok!(ColourWindow::new(center, width, false));
        assert!(window.is_identity(), "{center} {width}");
        let mut destination = [Rgb::BLACK];
        assert_eq!(window.map_into(&source, &mut destination), Ok(()));
        assert_eq!(destination[0].r.to_bits(), 100.0_f32.to_bits());
        assert_eq!(destination[0].g.to_bits(), 10.0_f32.to_bits());
        assert_eq!(destination[0].b.to_bits(), 200.0_f32.to_bits());
    }
    assert!(ColourWindow::initial().is_identity());
    // Invert on, or any other window, is not skipped.
    assert!(!require_ok!(ColourWindow::new(128.0, 256.0, true)).is_identity());
    assert!(!require_ok!(ColourWindow::new(129.0, 256.0, false)).is_identity());
    let applied = require_ok!(ColourWindow::new(127.0, 254.0, false));
    let mut destination = [Rgb::BLACK];
    assert_eq!(applied.map_into(&source, &mut destination), Ok(()));
    assert!(destination[0].r.to_bits() != 100.0_f32.to_bits());
}

/// AC21's case, an exact tie in `f32`.
///
/// ```text
/// w 511, c 128.5: ((130 - 128) / 510 + 0.5) * 255 = 1 + 127.5 = 128.5
/// inverted: 255 - 128.5 = 126.5
/// ```
///
/// Both are exactly representable and both are reached exactly in `f32`, so
/// the byte the render boundary stores for them is decided by its tie rule
/// alone. `crates/ocelli-render` asserts that byte.
#[test]
fn a_colour_window_can_land_exactly_on_a_tie() {
    let gray = [Rgb {
        r: 130.0,
        g: 130.0,
        b: 130.0,
    }];
    let mut destination = [Rgb::BLACK];
    let window = require_ok!(ColourWindow::new(128.5, 511.0, false));
    assert_eq!(window.map_into(&gray, &mut destination), Ok(()));
    assert_eq!(destination[0].r.to_bits(), 128.5_f32.to_bits());
    let inverted = require_ok!(ColourWindow::new(128.5, 511.0, true));
    assert_eq!(inverted.map_into(&gray, &mut destination), Ok(()));
    assert_eq!(destination[0].b.to_bits(), 126.5_f32.to_bits());
}

/// The existing LINEAR refusal, PS3.3 C.11.2.1.2's `width >= 1`, and the
/// length check before the first write.
#[test]
fn a_colour_window_refuses_what_the_linear_window_refuses() {
    assert_eq!(
        ColourWindow::new(128.0, 0.5, false),
        Err(PixelError::InvalidWindow)
    );
    assert_eq!(
        ColourWindow::new(f32::NAN, 100.0, false),
        Err(PixelError::InvalidWindow)
    );
    let window = require_ok!(ColourWindow::new(128.0, 100.0, false));
    let mut destination = [Rgb {
        r: 7.0,
        g: 7.0,
        b: 7.0,
    }];
    assert_eq!(
        window.map_into(&[Rgb::BLACK, Rgb::BLACK], &mut destination),
        Err(PixelError::DestinationLength)
    );
    assert_eq!(destination[0].r.to_bits(), 7.0_f32.to_bits());
}

/// Exact inverse basis values, PS3.3 2026d C.7.6.3.1.2 for FULL and
/// PS3.3 2017b C.7.6.3.1.2 for the retired PARTIAL_422 equations.
/// Exact rational inversion gives -870/23628469, -3180/23628469 and
/// -310000/3261922071. Nearest binary32 bits were independently selected
/// by exact distances, without reading product outputs. Zeroing the other
/// shifted components isolates each coefficient without accumulation error.
#[test]
fn ybr_inverse_basis_uses_one_rounding_from_exact_rationals() {
    let mut actual_bits = Vec::new();
    let mut expected_bits = Vec::new();
    for (space, samples, pixels, component, expected) in [
        (
            PhotometricInterpretation::YbrFull,
            &[0.0, 129.0, 128.0][..],
            1,
            0,
            0xb81a_6f2a,
        ),
        (
            PhotometricInterpretation::YbrFull,
            &[0.0, 128.0, 129.0][..],
            1,
            2,
            0xb90d_1ef6,
        ),
        (
            PhotometricInterpretation::YbrPartial422,
            &[16.0, 16.0, 129.0, 128.0][..],
            2,
            0,
            0xb8c7_4e0f,
        ),
    ] {
        let transform = require_ok!(native_interleaved(space));
        let mut output = vec![Rgb::BLACK; pixels];
        assert_eq!(
            transform.map_into(&stored(samples), &mut output, pixels),
            Ok(())
        );
        let rgb = require_ok!(output.first().ok_or("the basis fixture has no output"));
        let actual = require_ok!(
            [rgb.r, rgb.g, rgb.b]
                .get(component)
                .copied()
                .ok_or("the basis fixture names no channel")
        );
        actual_bits.push(actual.to_bits());
        expected_bits.push(expected);
    }
    assert_eq!(actual_bits, expected_bits);
}

/// Independent binary32 calculation: for YBR [0,128,0], blue is
/// 4624251/268435456 after the nearest inverse coefficient is multiplied
/// by -128. The stated centre minus one half lies below that value, so the
/// approved width-one LINEAR rule maps it to 255. The old rounded-summary
/// literal instead gives 9248473/536870912, below the threshold.
#[test]
fn ybr_exact_inverse_keeps_a_narrow_window_on_the_correct_side() {
    let transform = require_ok!(native_interleaved(PhotometricInterpretation::YbrFull));
    let mut output = [Rgb::BLACK];
    assert_eq!(
        transform.map_into(&stored(&[0.0, 128.0, 0.0]), &mut output, 1),
        Ok(())
    );
    let window = require_ok!(ocelli_pixel::ColourWindow::new(
        f32::from_bits(0x3f04_68f7),
        1.0,
        false
    ));
    assert_eq!(window.apply(output[0]).b.to_bits(), 255.0_f32.to_bits());
}

// ---------------------------------------------------------------------------
// YBR_PARTIAL_420, the 4:2:0 video planes, F-241, PS3.3 C.7.6.3.1.2
// ---------------------------------------------------------------------------

/// The video transform of a `YBR_PARTIAL_420` object: encapsulated, three
/// samples per pixel, Planar Configuration 0 as PS3.3 C.7.6.3.1.2 requires.
fn video_transform() -> Result<ColorTransform, PixelError> {
    ColorTransform::resolve(
        SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial420,
            Some(PlanarConfiguration::Interleaved),
        )?,
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )
}

/// AC6. One 2 by 2 block, luma `16 235 16 235`, chroma `128` and `128`.
///
/// PS3.3 C.7.6.3.1.2's inverse of the stated forward equations gives studio
/// black 0 and studio white 255.00699 on every channel, the same residue as
/// the `YBR_PARTIAL_422` rows above, because the two interpretations state
/// the same matrix. A full-range matrix reads 16 as 16, and reading the
/// studio swing as grey levels moves both rows.
#[test]
fn ybr_partial_420_spreads_the_swing_across_the_block() {
    let transform = require_ok!(video_transform());
    let y: Vec<u8> = vec![16, 235, 16, 235];
    let cb = [128_u8];
    let cr = [128_u8];
    let planes = VideoPlanes::I420 {
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let mut destination = [Rgb::BLACK; 4];
    assert_eq!(
        transform.map_video_planes(&planes, 2, &mut destination),
        Ok(())
    );
    assert_rgb_close(destination[0], (0.0, 0.0, 0.0));
    assert_rgb_close(destination[1], (255.006_99, 255.006_99, 255.006_99));
    assert_rgb_close(destination[2], (0.0, 0.0, 0.0));
    assert_rgb_close(destination[3], (255.006_99, 255.006_99, 255.006_99));
}

/// AC7. One block, luma `81`, Cb `90`, Cr `240`, computed by hand.
///
/// PS3.3 C.7.6.3.1.2's inverse of the stated forward, with `Y' = 65`,
/// `Cb' = -38` and `Cr' = 112`:
///
/// ```text
/// R = 1.164415463 * 65 - 0.000095036 * (-38) + 1.596001878 * 112
///   = 75.687005095 + 0.003611368 + 178.752210336 = 254.442826799
/// G = 1.164415463 * 65 - 0.391724564 * (-38) - 0.813013368 * 112
///   = 75.687005095 + 14.885533432 - 91.057497216 = -0.484958689
/// B = 1.164415463 * 65 + 2.017290682 * (-38) - 0.000135273 * 112
///   = 75.687005095 - 76.657045916 - 0.015150576 = -0.985191397
/// ```
///
/// Every pixel of the block carries the one chroma sample, so all four reply
/// alike. Reading the chroma at a 4:2:2 index sends the second row past the
/// one chroma sample this fixture holds. AC8's 4 by 4 frame, whose second
/// block carries different chroma, is the row that reads the next block's
/// chroma under that mistake.
#[test]
fn ybr_partial_420_converts_one_block_by_hand() {
    let transform = require_ok!(video_transform());
    let y: Vec<u8> = vec![81, 81, 81, 81];
    let cb = [90_u8];
    let cr = [240_u8];
    let planes = VideoPlanes::I420 {
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let mut destination = [Rgb::BLACK; 4];
    assert_eq!(
        transform.map_video_planes(&planes, 2, &mut destination),
        Ok(())
    );
    for pixel in destination {
        assert_rgb_close(pixel, (254.442_83, -0.484_958_7, -0.985_191_4));
    }
}

/// AC8. `I420`, `NV12` and `I420P10` of one 4 by 4 frame agree.
///
/// The luma plane is four rows of `16 16 235 235`, `16 16 235 235`,
/// `81 81 126 126`, `81 81 126 126`, and each 2 by 2 block carries its own
/// chroma: `(90, 240)`, `(128, 128)`, `(200, 100)` and `(16, 235)`. The
/// 10-bit plane holds the same samples scaled by 4, the studio offsets at
/// ten bits are the 8-bit ones scaled by 4, ITU-R BT.709 Part 4, and F-239's
/// display scale of 10 bits divides the matrix output by 4 exactly, the
/// F-241 lead amendment of 2026-11-12, so the converted values are the
/// 8-bit ones and not a floor of them. NV12's chroma is one plane of
/// interleaved pairs, not two planes.
#[test]
fn i420_nv12_and_i420p10_agree_on_one_frame() {
    let y: Vec<u8> = vec![
        16, 16, 235, 235, 16, 16, 235, 235, 81, 81, 126, 126, 81, 81, 126, 126,
    ];
    let cb: Vec<u8> = vec![90, 128, 200, 16];
    let cr: Vec<u8> = vec![240, 128, 100, 235];
    let expected: [(f32, f32, f32); 16] = [
        (178.755_83, -76.171_97, -76.672_2),
        (178.755_83, -76.171_97, -76.672_2),
        (255.006_99, 255.006_99, 255.006_99),
        (255.006_99, 255.006_99, 255.006_99),
        (178.755_83, -76.171_97, -76.672_2),
        (178.755_83, -76.171_97, -76.672_2),
        (255.006_99, 255.006_99, 255.006_99),
        (255.006_99, 255.006_99, 255.006_99),
        (30.992_11, 70.247_21, 220.935_71),
        (30.992_11, 70.247_21, 220.935_71),
        (298.868_56, 84.966_42, -97.865_33),
        (298.868_56, 84.966_42, -97.865_33),
        (30.992_11, 70.247_21, 220.935_71),
        (30.992_11, 70.247_21, 220.935_71),
        (298.868_56, 84.966_42, -97.865_33),
        (298.868_56, 84.966_42, -97.865_33),
    ];

    let i420 = require_ok!(video_transform());
    let planes = VideoPlanes::I420 {
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let mut destination = [Rgb::BLACK; 16];
    assert_eq!(i420.map_video_planes(&planes, 4, &mut destination), Ok(()));
    for (pixel, wanted) in destination.iter().zip(expected) {
        assert_rgb_close(*pixel, wanted);
    }

    // NV12 interleaves each block's Cb and Cr pair.
    let nv12 = require_ok!(video_transform());
    let interleaved: Vec<u8> = cb
        .iter()
        .zip(cr.iter())
        .flat_map(|(cb, cr)| [*cb, *cr])
        .collect();
    let planes = VideoPlanes::Nv12 {
        y: &y,
        interleaved_chroma: &interleaved,
    };
    let mut nv12_destination = [Rgb::BLACK; 16];
    assert_eq!(
        nv12.map_video_planes(&planes, 4, &mut nv12_destination),
        Ok(())
    );
    for (pixel, wanted) in nv12_destination.iter().zip(expected) {
        assert_rgb_close(*pixel, wanted);
    }

    // I420P10 converts at ten bits and F-239's scale of 10 divides the
    // matrix output by 4 exactly, the lead amendment of 2026-11-12, so each
    // channel is the 8-bit value itself and not its floor. The draft's
    // 8-bit equations on 10-bit samples would put black at code 64 of 1023.
    let ten_bit = require_ok!(
        require_ok!(video_transform()).with_sample_scale(require_ok!(DisplayScale::from_bits(10)))
    );
    let scale = |values: &[u8]| {
        values
            .iter()
            .map(|value| u16::from(*value) * 4)
            .collect::<Vec<u16>>()
    };
    let planes = VideoPlanes::I420P10 {
        y: &scale(&y),
        cb: &scale(&cb),
        cr: &scale(&cr),
    };
    let mut scaled_destination = [Rgb::BLACK; 16];
    assert_eq!(
        ten_bit.map_video_planes(&planes, 4, &mut scaled_destination),
        Ok(())
    );
    for (pixel, wanted) in scaled_destination.iter().zip(expected) {
        assert_rgb_close(*pixel, wanted);
    }

    // The 10-bit conversion is the 8-bit one bit for bit, AC8, so I420 and
    // NV12 each agree with I420P10 on every channel's `to_bits` rather than
    // by tolerance alone.
    let destinations = [
        ("I420", destination.as_slice()),
        ("NV12", nv12_destination.as_slice()),
    ];
    for (name, converted) in destinations {
        for (pixel, scaled) in converted.iter().zip(&scaled_destination) {
            assert_eq!(
                (pixel.r.to_bits(), pixel.g.to_bits(), pixel.b.to_bits()),
                (scaled.r.to_bits(), scaled.g.to_bits(), scaled.b.to_bits()),
                "the 10-bit destination differs from the {name} one"
            );
        }
    }
}

/// AC9. The stream's colour description selects the matrix and range,
/// PS3.5 8.2.8 and F-241 item 6, on the AC7 planes.
///
/// `matrix_coefficients` 5, 6, 2 and an absent description all take PS3.3's
/// equations, which are the studio form of BT.601. Code point 1 takes the
/// studio form of BT.709: H.273 code point 1 is Kr 0.2126, Kg 0.7152 and
/// Kb 0.0722, quantised per ITU-R BT.709 Part 4. Its inverse takes
/// `Y' = Y - 16`, `Cb' = 255/224 (Cb - 128)` and `Cr' = 255/224 (Cr - 128)`,
/// with `R = 255/219 Y' + 255/224 * 2(1 - Kr) Cr'` and
/// `G = 255/219 Y' - 255/224 * (2 Kb (1 - Kb) / Kg) Cb' - 255/224 * (2 Kr (1 - Kr) / Kg) Cr'`
/// and `B = 255/219 Y' + 255/224 * 2(1 - Kb) Cb'`. The luma gain is the
/// inverse of the 219/255 excursion, so studio white `Y' = 219` with neutral
/// chroma comes back 255. A full-range flag of 1 takes the full-range form
/// of the signalled matrix. Code point 9 is refused with the value in the
/// sentence.
#[test]
fn the_stream_colour_description_selects_the_matrix_and_range() {
    let y: Vec<u8> = vec![81, 81, 81, 81];
    let cb = [90_u8];
    let cr = [240_u8];
    let planes = VideoPlanes::I420 {
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let mut destination = [Rgb::BLACK; 4];

    // An absent description: PS3.3's equations.
    let transform = require_ok!(video_transform());
    assert_eq!(
        transform.map_video_planes(&planes, 2, &mut destination),
        Ok(())
    );
    for pixel in destination {
        assert_rgb_close(pixel, (254.442_83, -0.484_958_7, -0.985_191_4));
    }

    // Code points 5, 6 and 2 agree with PS3.3's equations.
    for matrix_coefficients in [5_u16, 6, 2] {
        let transform = require_ok!(require_ok!(video_transform()).with_video_colour(Some(
            VideoColour {
                matrix_coefficients,
                full_range: false,
            }
        )));
        assert_eq!(
            transform.map_video_planes(&planes, 2, &mut destination),
            Ok(())
        );
        for pixel in destination {
            assert_rgb_close(pixel, (254.442_83, -0.484_958_7, -0.985_191_4));
        }
    }

    // Code point 1, studio range BT.709. With `Y' = 65`, `Cb' = -38` and
    // `Cr' = 112`, the exact inverse above gives R = 276.471931507,
    // G = 24.102534051 and B = -4.586336350.
    let transform = require_ok!(require_ok!(video_transform()).with_video_colour(Some(
        VideoColour {
            matrix_coefficients: 1,
            full_range: false,
        }
    )));
    assert_eq!(
        transform.map_video_planes(&planes, 2, &mut destination),
        Ok(())
    );
    for pixel in destination {
        assert_rgb_close(pixel, (276.471_93, 24.102_534, -4.586_336));
    }

    // Studio white under code point 1: `Y' = 219`, `Cb' = Cr' = 0`, so every
    // channel is `(255/219) * 219 = 255` and not the forward gain's 188.08.
    let white: Vec<u8> = vec![235, 235, 235, 235];
    let neutral = [128_u8];
    let white_planes = VideoPlanes::I420 {
        y: &white,
        cb: &neutral,
        cr: &neutral,
    };
    assert_eq!(
        transform.map_video_planes(&white_planes, 2, &mut destination),
        Ok(())
    );
    for pixel in destination {
        assert_rgb_close(pixel, (255.0, 255.0, 255.0));
    }

    // Code point 1 with a full-range flag of 1:
    // R = 81 + 1.5748 * 112 = 257.3776
    // G = 81 - 0.18732427293 * (-38) - 0.46812427293 * 112 = 35.688403803
    // B = 81 + 1.8556 * (-38) = 10.4872
    let transform = require_ok!(require_ok!(video_transform()).with_video_colour(Some(
        VideoColour {
            matrix_coefficients: 1,
            full_range: true,
        }
    )));
    assert_eq!(
        transform.map_video_planes(&planes, 2, &mut destination),
        Ok(())
    );
    for pixel in destination {
        assert_rgb_close(pixel, (257.377_6, 35.688_404, 10.487_2));
    }

    // Code points 5 and 6 with a full-range flag of 1 take the full-range
    // form of BT.601, the inverse of PS3.3's YBR_FULL equations. With
    // `Y' = 81`, `Cb' = -38` and `Cr' = 112`, the exact inverse gives
    // R = 238.024007776, G = 14.096676725 and B = 13.649758222.
    for matrix_coefficients in [5_u16, 6] {
        let transform = require_ok!(require_ok!(video_transform()).with_video_colour(Some(
            VideoColour {
                matrix_coefficients,
                full_range: true,
            }
        )));
        assert_eq!(
            transform.map_video_planes(&planes, 2, &mut destination),
            Ok(())
        );
        for pixel in destination {
            assert_rgb_close(pixel, (238.024_02, 14.096_675, 13.649_759));
        }
    }

    // Any other code point is refused with the value in the sentence.
    let refused = video_transform().and_then(|transform| {
        transform.with_video_colour(Some(VideoColour {
            matrix_coefficients: 9,
            full_range: false,
        }))
    });
    assert_eq!(refused, Err(PixelError::UnsupportedMatrixCoefficients(9)));
}

/// The full-range normalisation at ten bits, hand-computed from Rec. ITU-T
/// H.273 (V4) (07/2024) 8.3's equations 36 to 38, the same quantisation
/// Rec. ITU-T H.265 (V11) (01/2026) E.3.1 states for its full-range streams:
///
/// ```text
/// Y  = (2^n - 1) E'y
/// Cb = (2^n - 1) E'pb + 2^(n - 1)
/// Cr = (2^n - 1) E'pr + 2^(n - 1)
/// ```
///
/// so at ten bits `E'y = Y / 1023` and `E'pb,pr = (Cb, Cr - 512) / 1023`,
/// and the display value is `255 / 1023` of the matrix output. The studio
/// rule of scaling the excursion by `2^(n - 8)` does not hold when the
/// excursion is `2^n - 1` already, so a conversion that kept the studio
/// division would read white as 255.75 and mid grey as 128.0.
///
/// Code point 1, BT.709, with `Cb' = Cb - 512` and `Cr' = Cr - 512`:
///
/// ```text
/// white        Y 1023, Cb 512, Cr  512: R = G = B = 255/1023 * 1023 = 255
/// mid grey     Y  512, Cb 512, Cr  512: R = G = B = 255/1023 * 512
///                                       = 127.624633
/// saturated Cr Y  512, Cb 512, Cr 1023: R = 255/1023 * (512 + 1.5748 * 511)
///                                       = 255/1023 * 1316.7228 = 328.215361
///                                       G = 255/1023 * (512 - 0.46812427 * 511)
///                                       = 255/1023 * 272.78849803 = 67.997133
///                                       B = 255/1023 * 512 = 127.624633
/// ```
///
/// Code points 5 and 6, BT.601, the inverse of PS3.3's `YBR_FULL` equations:
///
/// ```text
/// saturated Cr Y  512, Cb 512, Cr 1023: R = 255/1023 * (512 + 1.4019876 * 511)
///                                       = 255/1023 * 1228.4156636 = 306.203318
///                                       G = 255/1023 * (512 - 0.7141038 * 511)
///                                       = 255/1023 * 147.0929582 = 36.665400
///                                       B = 255/1023 * (512 - 0.00013458342 * 511)
///                                       = 255/1023 * 511.93122788 = 127.607491
/// ```
#[test]
fn a_ten_bit_full_range_frame_converts_by_the_h273_quantisation() {
    let mut destination = [Rgb::BLACK; 4];
    let bt709 = require_ok!(
        require_ok!(
            require_ok!(video_transform()).with_video_colour(Some(VideoColour {
                matrix_coefficients: 1,
                full_range: true,
            }))
        )
        .with_sample_scale(require_ok!(DisplayScale::from_bits(10)))
    );
    for (y, cb, cr, expected) in [
        (1023_u16, 512_u16, 512_u16, (255.0, 255.0, 255.0)),
        (512, 512, 512, (127.624_63, 127.624_63, 127.624_63)),
        (512, 512, 1023, (328.215_36, 67.997_13, 127.624_63)),
    ] {
        let luma = [y, y, y, y];
        let cb_plane = [cb];
        let cr_plane = [cr];
        let planes = VideoPlanes::I420P10 {
            y: &luma,
            cb: &cb_plane,
            cr: &cr_plane,
        };
        assert_eq!(bt709.map_video_planes(&planes, 2, &mut destination), Ok(()));
        for pixel in destination {
            assert_rgb_close(pixel, expected);
        }
    }

    // The BT.601 full-range form of the same saturated chroma, under code
    // point 5 and again under 6, which select the same matrix.
    for matrix_coefficients in [5_u16, 6] {
        let bt601 = require_ok!(
            require_ok!(
                require_ok!(video_transform()).with_video_colour(Some(VideoColour {
                    matrix_coefficients,
                    full_range: true,
                }))
            )
            .with_sample_scale(require_ok!(DisplayScale::from_bits(10)))
        );
        let luma = [512_u16, 512, 512, 512];
        let cb_plane = [512_u16];
        let cr_plane = [1023_u16];
        let planes = VideoPlanes::I420P10 {
            y: &luma,
            cb: &cb_plane,
            cr: &cr_plane,
        };
        assert_eq!(bt601.map_video_planes(&planes, 2, &mut destination), Ok(()));
        for pixel in destination {
            assert_rgb_close(pixel, (306.203_3, 36.665_4, 127.607_49));
        }
    }
}

/// The studio range at ten bits must stay exactly as it was: the offsets
/// scale by four, ITU-R BT.709 Part 4, and F-239's display scale divides
/// the matrix output by four, the F-241 lead amendment of 2026-11-12.
/// Studio white is Y 940, which is 235 scaled by four, with neutral chroma
/// 512, so every channel is `255/219 * (940 - 64) / 4 = 255`, and mid grey
/// Y 512 is `255/219 * (512 - 64) / 4 = 130.410959`.
#[test]
fn a_ten_bit_studio_frame_still_converts_by_the_display_scale() {
    let transform = require_ok!(
        require_ok!(
            require_ok!(video_transform()).with_video_colour(Some(VideoColour {
                matrix_coefficients: 1,
                full_range: false,
            }))
        )
        .with_sample_scale(require_ok!(DisplayScale::from_bits(10)))
    );
    let mut destination = [Rgb::BLACK; 4];
    for (y, expected) in [
        (940_u16, (255.0, 255.0, 255.0)),
        (512, (130.410_96, 130.410_96, 130.410_96)),
    ] {
        let luma = [y, y, y, y];
        let neutral = [512_u16];
        let planes = VideoPlanes::I420P10 {
            y: &luma,
            cb: &neutral,
            cr: &neutral,
        };
        assert_eq!(
            transform.map_video_planes(&planes, 2, &mut destination),
            Ok(())
        );
        for pixel in destination {
            assert_rgb_close(pixel, expected);
        }
    }
}

/// The lead amendment of 2026-11-12: PS3.5 8.2.8 makes the stream's own bit
/// depth authoritative, so a frame whose Bits Stored disagrees with the
/// planes' depth is refused by name rather than converted at one depth and
/// shifted by the other. Both directions, 8-bit planes with a Bits Stored of
/// 10 and 10-bit planes with a Bits Stored of 8.
#[test]
fn a_bits_stored_that_disagrees_with_the_planes_depth_is_refused() {
    let y: Vec<u8> = vec![81, 81, 81, 81];
    let cb = [90_u8];
    let cr = [240_u8];
    let eight_bit = VideoPlanes::I420 {
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let words = |values: &[u8]| {
        values
            .iter()
            .map(|value| u16::from(*value) * 4)
            .collect::<Vec<u16>>()
    };
    let ten_bit = VideoPlanes::I420P10 {
        y: &words(&y),
        cb: &words(&cb),
        cr: &words(&cr),
    };
    let mut destination = [Rgb::BLACK; 4];

    // Bits Stored 10 against 8-bit planes, and Bits Stored 8 against 10-bit
    // planes. The agreeing 10-bit pair is AC8's.
    let ten = require_ok!(
        require_ok!(video_transform()).with_sample_scale(require_ok!(DisplayScale::from_bits(10)))
    );
    assert_eq!(
        ten.map_video_planes(&eight_bit, 2, &mut destination),
        Err(PixelError::VideoDepthMismatch)
    );
    let eight = require_ok!(video_transform());
    assert_eq!(
        eight.map_video_planes(&ten_bit, 2, &mut destination),
        Err(PixelError::VideoDepthMismatch)
    );
    // The agreeing pairs stay open, so the refusal is the disagreement's and
    // not the route's.
    assert_eq!(
        eight.map_video_planes(&eight_bit, 2, &mut destination),
        Ok(())
    );
    assert_eq!(ten.map_video_planes(&ten_bit, 2, &mut destination), Ok(()));
}

/// The BT.709 matrix's five nonzero coefficients, each pinned at its one
/// rounding to the nearest binary32 of its exact rational, on the video
/// route where the stored-sample basis test cannot reach it. A neutral
/// block carries one unit of one component and none of the others, so each
/// reply is that coefficient's own bits without accumulation error.
/// Nearest binary32 bits were selected by exact distance, without reading
/// product outputs: 255/219, 255/224 * 2(1 - Kr), 255/224 *
/// 2Kb(1 - Kb)/Kg, 255/224 * 2Kr(1 - Kr)/Kg and 255/224 * 2(1 - Kb).
#[test]
fn the_bt709_inverse_basis_is_one_rounding_from_the_exact_rationals() {
    let transform = require_ok!(require_ok!(video_transform()).with_video_colour(Some(
        VideoColour {
            matrix_coefficients: 1,
            full_range: false,
        }
    )));
    let mut destination = [Rgb::BLACK; 4];
    for (y, cb, cr, channel, expected) in [
        (17_u8, 128_u8, 128_u8, 0, 0x3f95_0a85),
        (16, 128, 129, 0, 0x3fe5_788a),
        (16, 129, 128, 1, 0xbe5a_5dd8),
        (16, 128, 129, 1, 0xbf08_6cbf),
        (16, 129, 128, 2, 0x4007_3197),
    ] {
        let y_plane = vec![y, y, y, y];
        let planes = VideoPlanes::I420 {
            y: &y_plane,
            cb: &[cb],
            cr: &[cr],
        };
        assert_eq!(
            transform.map_video_planes(&planes, 2, &mut destination),
            Ok(())
        );
        let pixel = require_ok!(destination.first().copied().ok_or("no pixel"));
        let actual = require_ok!(
            [pixel.r, pixel.g, pixel.b]
                .get(channel)
                .copied()
                .ok_or("no channel")
        );
        assert_eq!(actual.to_bits(), expected, "channel {channel}");
    }
}

/// The stored-sample route refuses the 4:2:0 video space by name, because
/// PS3.5 8.2 forbids a native `YBR_PARTIAL_420` and the planes are the route.
#[test]
fn the_stored_sample_route_refuses_the_video_space() {
    let transform = require_ok!(video_transform());
    let mut destination = [Rgb::BLACK; 4];
    assert_eq!(
        transform.map_into(&stored(&[16.0; 12]), &mut destination, 2),
        Err(PixelError::VideoPlanesRequired)
    );
}
