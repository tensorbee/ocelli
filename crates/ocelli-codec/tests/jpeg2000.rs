use std::error::Error;
use std::path::Path;

use ocelli_codec::{
    Capability, CodecError, DecodePhotometricInterpretation, DecodeSampleLayout, Decoder,
    FrameDesc, FrameDescInput, Jpeg2000Decoder, PixelDataVr, PixelRepresentation, Registry,
    RegistryError, register_jpeg2000_decoders,
};

type TestResult = Result<(), Box<dyn Error>>;

const JPEG2000_LOSSLESS: &str = "1.2.840.10008.1.2.4.90";
const JPEG2000: &str = "1.2.840.10008.1.2.4.91";

#[test]
fn lossless_refuses_a_tile_part_coding_override() -> TestResult {
    // ISO/IEC 15444-1 A.4.2. A COD between SOT and SOD replaces the
    // main-header wavelet for that tile. `.90` has to refuse it before decode.
    let source = include_bytes!("fixtures/jpeg2000_lossless_u8.j2k");
    let desc = frame(64, 64, 8, 8, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let sod = marker_offset(source, [0xff, 0x93])?;
    let mut tile_cod = source.to_vec();
    tile_cod.splice(
        sod..sod,
        [0xff, 0x52, 0x00, 0x0c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &tile_cod,
        &desc,
        CodecError::UnsupportedPixelFormat,
    );
    Ok(())
}

#[test]
fn lossless_decodes_hand_computed_eight_and_sixteen_bit_signed_domains() -> TestResult {
    // DICOM PS3.5 A.4.4 reconstructs JPEG 2000 samples into the Image Pixel
    // module's native containers. Each OpenJPEG fixture repeats four boundary
    // values across a 64 by 64 frame. The bytes below are their independently
    // computed DICOM little-endian representations.
    assert_repeated_decode(
        include_bytes!("fixtures/jpeg2000_lossless_u8.j2k"),
        frame(64, 64, 8, 8, PixelRepresentation::Unsigned, "MONOCHROME2")?,
        &[0x00, 0x7f, 0x80, 0xff],
    )?;
    assert_repeated_decode(
        include_bytes!("fixtures/jpeg2000_lossless_s8.j2k"),
        frame(64, 64, 8, 8, PixelRepresentation::Signed, "MONOCHROME1")?,
        &[0x80, 0xff, 0x00, 0x7f],
    )?;
    assert_repeated_decode(
        include_bytes!("fixtures/jpeg2000_lossless_u12.j2k"),
        frame(64, 64, 16, 12, PixelRepresentation::Unsigned, "MONOCHROME2")?,
        &[0x00, 0x00, 0xff, 0x07, 0x00, 0x08, 0xff, 0x0f],
    )?;
    assert_repeated_decode(
        include_bytes!("fixtures/jpeg2000_lossless_s12.j2k"),
        frame(64, 64, 16, 12, PixelRepresentation::Signed, "MONOCHROME2")?,
        &[0x00, 0xf8, 0xff, 0xff, 0x00, 0x00, 0xff, 0x07],
    )?;
    Ok(())
}

#[test]
fn general_mode_accepts_reversible_but_lossless_mode_refuses_irreversible() -> TestResult {
    let reversible = include_bytes!("fixtures/jpeg2000_lossless_u8.j2k");
    let desc = frame(64, 64, 8, 8, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::general().decode(reversible, &desc, &mut out)?;

    let irreversible = include_bytes!("fixtures/jpeg2000_corpus_j2k_lossy.j2k");
    let desc = corpus_desc()?;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        irreversible,
        &desc,
        CodecError::FrameMismatch,
    );
    Ok(())
}

#[test]
fn general_accepts_scalar_derived_qcd_but_lossless_refuses_it() -> TestResult {
    // DICOM PS3.5 A.4.4 permits general `.91` JPEG 2000 Part 1 streams while
    // `.90` requires no quantization. The adjacent generator deterministically
    // derives this style-1 QCD stream and its OpenJPEG 2.5.4 raw reference.
    let source = include_bytes!("fixtures/jpeg2000_scalar_derived_u8.j2k");
    let reference = include_bytes!("fixtures/jpeg2000_scalar_derived_u8_openjpeg.raw");
    let qcd = marker_offset(source, [0xff, 0x5c])?;
    assert_eq!(source.get(qcd + 2..qcd + 4), Some(&[0, 5][..]));
    assert_eq!(source.get(qcd + 4).map(|value| value & 0x1f), Some(1));

    let desc = frame(64, 64, 8, 8, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::general().decode(source, &desc, &mut out)?;
    assert_eq!(out.as_slice(), reference);

    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &desc,
        CodecError::FrameMismatch,
    );
    Ok(())
}

#[test]
fn lossless_requires_reversible_transform_and_no_quantization() -> TestResult {
    // DICOM PS3.5 A.4.4 binds `.90` to the reversible JPEG 2000 Part 1
    // process with no quantization. The vendored public encoder made this
    // 64 by 64 unsigned 8-bit constant-128 stream with five decomposition
    // levels and scalar step 4, then only its COD transform byte changed from
    // irreversible to reversible. That pairs scalar QCD with reversible COD
    // and holds both conditions independently.
    let source = include_bytes!("fixtures/jpeg2000_quantized_reversible_invalid.j2k");
    let desc = frame(64, 64, 8, 8, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &desc,
        CodecError::FrameMismatch,
    );

    // The general `.91` syntax retains its existing policy and accepts either
    // JPEG 2000 Part 1 process.
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::general().decode(source, &desc, &mut out)?;
    assert!(out.iter().all(|sample| *sample == 128));

    let qcd = marker_offset(source, [0xff, 0x5c])?;
    let qcd_length = usize::from(u16::from_be_bytes(
        source
            .get(qcd + 2..qcd + 4)
            .ok_or("QCD length is truncated")?
            .try_into()?,
    ));

    let mut missing = source.to_vec();
    missing.drain(qcd..qcd + 2 + qcd_length);
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &missing,
        &desc,
        CodecError::InvalidCodestream,
    );

    let mut duplicate = source.to_vec();
    let qcd_segment = source
        .get(qcd..qcd + 2 + qcd_length)
        .ok_or("QCD segment is truncated")?;
    duplicate.splice(qcd..qcd, qcd_segment.iter().copied());
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &duplicate,
        &desc,
        CodecError::InvalidCodestream,
    );

    let mut override_qcc = source.to_vec();
    *override_qcc
        .get_mut(qcd + 1)
        .ok_or("QCD marker is truncated")? = 0x5d;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &override_qcc,
        &desc,
        CodecError::UnsupportedPixelFormat,
    );

    let mut override_coc = source.to_vec();
    *override_coc
        .get_mut(qcd + 1)
        .ok_or("QCD marker is truncated")? = 0x53;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &override_coc,
        &desc,
        CodecError::UnsupportedPixelFormat,
    );

    let mut invalid_style = source.to_vec();
    let style = invalid_style
        .get_mut(qcd + 4)
        .ok_or("QCD payload is truncated")?;
    *style = (*style & 0xe0) | 3;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &invalid_style,
        &desc,
        CodecError::InvalidCodestream,
    );
    Ok(())
}

#[test]
fn registration_is_atomic_and_reports_preserved_monochrome_output() -> TestResult {
    let mut registry = Registry::new();
    register_jpeg2000_decoders(&mut registry)?;
    for uid in [JPEG2000_LOSSLESS, JPEG2000] {
        assert_eq!(registry.capability(uid), Capability::Available);
        assert_eq!(
            registry.decode_photometric_interpretation(uid, &corpus_desc()?)?,
            DecodePhotometricInterpretation::Preserved
        );
        assert_eq!(
            registry.decode_sample_layout(uid, &corpus_desc()?)?,
            DecodeSampleLayout::Interleaved
        );
    }

    let mut collision = Registry::new();
    collision.register(std::sync::Arc::new(Jpeg2000Decoder::general()))?;
    assert_eq!(
        register_jpeg2000_decoders(&mut collision),
        Err(RegistryError::AlreadyRegistered { uid: JPEG2000 })
    );
    assert_eq!(
        collision.capability(JPEG2000_LOSSLESS),
        Capability::KnownUnavailable
    );
    Ok(())
}

#[test]
fn marker_and_descriptor_mismatches_preserve_caller_output() -> TestResult {
    let source = include_bytes!("fixtures/jpeg2000_lossless_u12.j2k");
    let desc = frame(64, 64, 16, 12, PixelRepresentation::Unsigned, "MONOCHROME2")?;

    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source.get(..source.len() - 1).ok_or("fixture too short")?,
        &desc,
        CodecError::InvalidCodestream,
    );

    let mut unnecessary_pad = source.to_vec();
    unnecessary_pad.push(0);
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &unnecessary_pad,
        &desc,
        CodecError::TrailingData,
    );

    let mut mct = source.to_vec();
    let cod = marker_offset(&mct, [0xff, 0x52])?;
    let mct_offset = cod.checked_add(8).ok_or("COD offset overflow")?;
    *mct.get_mut(mct_offset).ok_or("COD marker is truncated")? = 1;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &mct,
        &desc,
        CodecError::UnsupportedPixelFormat,
    );

    let mut invalid_transform = source.to_vec();
    let cod = marker_offset(&invalid_transform, [0xff, 0x52])?;
    let transform_offset = cod.checked_add(13).ok_or("COD offset overflow")?;
    *invalid_transform
        .get_mut(transform_offset)
        .ok_or("COD marker is truncated")? = 2;
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &invalid_transform,
        &desc,
        CodecError::InvalidCodestream,
    );

    let mut two_components = source.to_vec();
    let siz = marker_offset(&two_components, [0xff, 0x51])?;
    let siz_length = usize::from(u16::from_be_bytes(
        two_components
            .get(siz + 2..siz + 4)
            .ok_or("SIZ length is truncated")?
            .try_into()?,
    ));
    let component = two_components
        .get(siz + 40..siz + 43)
        .ok_or("SIZ component is truncated")?
        .to_vec();
    two_components.splice(siz + 2 + siz_length..siz + 2 + siz_length, component);
    two_components
        .get_mut(siz + 2..siz + 4)
        .ok_or("SIZ length is truncated")?
        .copy_from_slice(&u16::try_from(siz_length + 3)?.to_be_bytes());
    two_components
        .get_mut(siz + 38..siz + 40)
        .ok_or("SIZ component count is truncated")?
        .copy_from_slice(&2_u16.to_be_bytes());
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        &two_components,
        &desc,
        CodecError::UnsupportedPixelFormat,
    );

    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &frame(63, 64, 16, 12, PixelRepresentation::Unsigned, "MONOCHROME2")?,
        CodecError::FrameMismatch,
    );
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &frame(64, 64, 16, 11, PixelRepresentation::Unsigned, "MONOCHROME2")?,
        CodecError::FrameMismatch,
    );
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &frame(64, 64, 16, 12, PixelRepresentation::Signed, "MONOCHROME2")?,
        CodecError::FrameMismatch,
    );
    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &frame(64, 64, 16, 12, PixelRepresentation::Unsigned, "RGB")?,
        CodecError::UnsupportedPixelFormat,
    );

    assert_atomic_error(
        &Jpeg2000Decoder::lossless_only(),
        source,
        &frame_with_vr(
            64,
            64,
            16,
            12,
            PixelRepresentation::Unsigned,
            "MONOCHROME2",
            PixelDataVr::Ow,
        )?,
        CodecError::UnsupportedPixelFormat,
    );

    let mut wrong_length = vec![0xa5; desc.output_len() - 1];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(source, &desc, &mut wrong_length),
        Err(CodecError::OutputLength {
            expected: desc.output_len(),
            actual: desc.output_len() - 1,
        })
    );
    assert!(wrong_length.iter().all(|byte| *byte == 0xa5));
    Ok(())
}

#[test]
fn manifest_backed_lossless_is_exact_and_lossy_keeps_the_fixed_distribution() -> TestResult {
    // These codestreams come from the manifest-verified synthetic `.90` and
    // `.91` rows generated from `explicit_vr_le.dcm`. The native reference is
    // therefore independent of this decoder. DICOM PS3.5 A.4.4 requires `.90`
    // to reproduce it exactly. HLD 25.1 fixes the mono16 lossy predicate.
    let reference = include_bytes!("fixtures/jpeg2000_corpus_reference_u16le.raw");
    let independent_lossless =
        include_bytes!("fixtures/jpeg2000_corpus_j2k_lossless_pydicom_u16le.raw");
    let independent_lossy = include_bytes!("fixtures/jpeg2000_corpus_j2k_lossy_pydicom_u16le.raw");
    let desc = corpus_desc()?;
    let mut out = vec![0xa5; desc.output_len()];

    Jpeg2000Decoder::lossless_only().decode(
        include_bytes!("fixtures/jpeg2000_corpus_j2k_lossless.j2k"),
        &desc,
        &mut out,
    )?;
    assert_eq!(out.as_slice(), reference);
    assert_eq!(out.as_slice(), independent_lossless);

    out.fill(0xa5);
    Jpeg2000Decoder::general().decode(
        include_bytes!("fixtures/jpeg2000_corpus_j2k_lossy.j2k"),
        &desc,
        &mut out,
    )?;
    assert_eq!(
        mono16_measurement(&out, reference)?,
        Mono16Measurement {
            samples: 6_144,
            differing: 418,
            signed_sum: 30,
            max_abs_diff: 1,
            over_one: 0,
            over_two: 0,
        }
    );
    assert_eq!(
        mono16_measurement(&out, independent_lossy)?,
        Mono16Measurement {
            samples: 6_144,
            differing: 1_232,
            signed_sum: 730,
            max_abs_diff: 1,
            over_one: 0,
            over_two: 0,
        }
    );
    Ok(())
}

/// The corpus colour rows are 64 by 96, three samples at eight bits, from
/// `scripts/corpus_synth.py`'s saturated RGB reference.
fn colour_frame(photometric_interpretation: &str) -> Result<FrameDesc, Box<dyn Error>> {
    Ok(FrameDesc::new(FrameDescInput {
        rows: 64,
        columns: 96,
        samples_per_pixel: 3,
        bits_allocated: 8,
        bits_stored: 8,
        high_bit: 7,
        pixel_representation: PixelRepresentation::Unsigned,
        photometric_interpretation: photometric_interpretation.to_owned(),
        pixel_data_vr: PixelDataVr::Ob,
    })?)
}

/// The marker pixels of the saturated reference, `scripts/corpus_synth.py`'s
/// `saturated_rgb_ramp`: pure red, pure green, pure blue, then the F-239
/// plan's worked 200 100 50 triple, all in the first four pixels of row 0.
#[test]
fn inverse_rct_is_exact_before_the_level_shift() -> TestResult {
    // ISO/IEC 15444-1 G.2 at B = 8, from the F-239 plan's working. The
    // level-shifted RGB `200 100 50` is `72 -28 -78`, whose forward RCT is
    // `Y0 = floor((72 + 2 * -28 + -78) / 4) = -16`, `Y1 = -78 - -28 = -50`,
    // `Y2 = 72 - -28 = 100`. The inverse is
    // `I1 = -16 - floor((100 + -50) / 4) = -28`, `I0 = 100 + -28 = 72`,
    // `I2 = -50 + -28 = -78`, and undoing the shift gives `200 100 50`.
    //
    // Pure red `255 0 0` level-shifts to `127 -128 -128`, forward
    // `Y0 = floor(-257 / 4) = -65`, `Y1 = 0`, `Y2 = 255`. Its chroma `Y2`
    // spans one bit more than the depth, reaching 255 where the clamp of an
    // early level shift would cut it, which is why the inverse runs before
    // the shift is undone. Both markers sit in this reference, and the
    // lossless `.90` syntax must reproduce all of it byte for byte.
    let codestream = include_bytes!("fixtures/j2k_colour_lossless_ybr_rct.j2k");
    let reference = include_bytes!("fixtures/j2k_colour_reference_rgb8le.raw");
    let desc = colour_frame("YBR_RCT")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::lossless_only().decode(codestream, &desc, &mut out)?;
    assert_eq!(out.as_slice(), reference);

    // The named markers, three bytes per interleaved pixel.
    assert_eq!(out.get(0..3), Some(&[255, 0, 0][..]), "pure red");
    assert_eq!(out.get(3..6), Some(&[0, 255, 0][..]), "pure green");
    assert_eq!(out.get(6..9), Some(&[0, 0, 255][..]), "pure blue");
    assert_eq!(
        out.get(9..12),
        Some(&[200, 100, 50][..]),
        "the worked RCT triple"
    );
    Ok(())
}

/// The recorded AC25 measurement for the `.91` row: the largest per-channel
/// difference against OpenJPEG's own decode of the same codestream, through
/// `scripts/tests/test_corpus_synth.py`'s pylibjpeg route. A decode change
/// here is a re-measurement, not a tolerance to widen.
#[test]
fn inverse_ict_uses_g6_literal_coefficients() -> TestResult {
    // ISO/IEC 15444-1 G.3, from the F-239 plan's working. Transformed
    // components `Y0 = -28, Y1 = 22, Y2 = -38` give
    // `I0 = -28 + 1.402 * -38 = -81.276`,
    // `I1 = -28 - 0.34413 * 22 - 0.71414 * -38 = -8.43354`,
    // `I2 = -28 + 1.772 * 22 = 10.984`. Adding the level shift's 128 gives
    // `46.724 119.56646 138.984`, which the decoder rounds to `47 120 139`.
    // A whole frame of those coefficients is not buildable by an available
    // encoder, so this corpus row is a recorded bound and not a coefficient
    // pin: the decode agrees with OpenJPEG, an independent conforming
    // implementation of the same inverse, within the recorded one-code
    // maximum. The measured maximum is one code on every channel, and the
    // exact hand values are pinned in the vendored patch's own unit test
    // `inverse_ict_9_7_is_the_annex_g_transform`. A decode with the inverse
    // left out differs at 18,345 of 18,432 samples against the same
    // comparison.
    let codestream = include_bytes!("fixtures/j2k_colour_lossy_ybr_ict.j2k");
    let openjpeg = include_bytes!("fixtures/j2k_colour_lossy_ict_openjpeg.raw");
    let desc = colour_frame("YBR_ICT")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::general().decode(codestream, &desc, &mut out)?;
    let measurement = colour_measurement(&out, openjpeg)?;
    assert!(
        measurement.max_per_channel.iter().all(|&d| d <= 1),
        "the recorded maximum was one code per channel, got {:?}",
        measurement.max_per_channel
    );
    Ok(())
}

#[test]
fn a_three_component_codestream_is_reported_rgb_and_refusals_are_kept() -> TestResult {
    // PS3.5 8.2.4: YBR_RCT and YBR_ICT name the codestream's own component
    // transform, so the decode hands back RGB and says so. RGB names no
    // transform and is preserved. A codestream that contradicts the data
    // set's component count, depth, sampling or progression is refused.
    let mut registry = Registry::new();
    register_jpeg2000_decoders(&mut registry)?;
    let colour = colour_frame("YBR_RCT")?;
    assert_eq!(
        registry.decode_photometric_interpretation(JPEG2000_LOSSLESS, &colour)?,
        DecodePhotometricInterpretation::Rgb
    );
    assert_eq!(
        registry.decode_sample_layout(JPEG2000_LOSSLESS, &colour)?,
        DecodeSampleLayout::Interleaved
    );
    let rgb = colour_frame("RGB")?;
    assert_eq!(
        registry.decode_photometric_interpretation(JPEG2000_LOSSLESS, &rgb)?,
        DecodePhotometricInterpretation::Preserved
    );

    let codestream = include_bytes!("fixtures/j2k_colour_lossless_ybr_rct.j2k");
    // A monochrome descriptor against a three-component codestream is the
    // codestream contradicting the data set.
    let mut out = vec![0xa5; corpus_desc()?.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(codestream, &corpus_desc()?, &mut out),
        Err(CodecError::FrameMismatch)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));

    // PS3.5 Table 8.2.4-1: the two 4:2:2 photometrics are not valid for the
    // JPEG 2000 syntaxes, so a descriptor carrying one is refused before the
    // codestream is read.
    let mut out = vec![0xa5; colour_frame("YBR_FULL_422")?.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(
            codestream,
            &colour_frame("YBR_FULL_422")?,
            &mut out
        ),
        Err(CodecError::UnsupportedPixelFormat)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));

    // Two components have no photometric PS3.5 8.2.4 permits here and no
    // colour transform is defined over them. The SIZ loses its third
    // component specifier and declares Csiz 2.
    let mut two = codestream.to_vec();
    let siz = marker_offset(&two, [0xff, 0x51])?;
    let siz_length = usize::from(u16::from_be_bytes(
        two.get(siz + 2..siz + 4)
            .ok_or("SIZ length is truncated")?
            .try_into()?,
    ));
    two.splice(siz + siz_length - 3..siz + siz_length, Vec::new());
    two.get_mut(siz + 2..siz + 4)
        .ok_or("SIZ length is truncated")?
        .copy_from_slice(&u16::try_from(siz_length - 3)?.to_be_bytes());
    two.get_mut(siz + 38..siz + 40)
        .ok_or("SIZ component count is truncated")?
        .copy_from_slice(&2_u16.to_be_bytes());
    let mut out = vec![0xa5; colour_frame("YBR_RCT")?.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(&two, &colour_frame("YBR_RCT")?, &mut out),
        Err(CodecError::UnsupportedPixelFormat)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));

    // One component of a different depth cannot share the descriptor's one
    // Bits Stored, and a sub-sampled component has no interleaved reading.
    // ISO/IEC 15444-1 A.5.1: after Csiz the component specifiers are
    // `(Ssiz, XRsiz, YRsiz)` triples, so component 0's Ssiz sits at
    // `siz + 40`, its XRsiz at `siz + 41` and its YRsiz at `siz + 42`.
    for (name, offset, value) in [("unequal depth", 40_u8, 0x0b_u8), ("sub-sampled", 41, 2)] {
        let mut edited = codestream.to_vec();
        *edited
            .get_mut(siz + usize::from(offset))
            .ok_or("SIZ component is truncated")? = value;
        let mut out = vec![0xa5; colour_frame("YBR_RCT")?.output_len()];
        assert_eq!(
            Jpeg2000Decoder::lossless_only().decode(&edited, &colour_frame("YBR_RCT")?, &mut out),
            Err(CodecError::UnsupportedPixelFormat),
            "{name}"
        );
        assert!(out.iter().all(|byte| *byte == 0xa5), "{name}");
    }

    // PS3.5 8.2.4 note 2: a YBR_RCT or YBR_ICT descriptor names the
    // codestream's own transform, so a codestream that says it applied none
    // contradicts the descriptor. SGcod's multiple-component-transform byte
    // sits eight bytes into the COD segment, as the monochrome MCT refusal
    // above writes it.
    let mut no_transform = codestream.to_vec();
    let cod = marker_offset(&no_transform, [0xff, 0x52])?;
    *no_transform
        .get_mut(cod + 8)
        .ok_or("COD marker is truncated")? = 0;
    let mut out = vec![0xa5; colour_frame("YBR_RCT")?.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(&no_transform, &colour_frame("YBR_RCT")?, &mut out),
        Err(CodecError::FrameMismatch)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));

    // A progression other than LRCP is the vendored reader's own refusal.
    let mut rlcp = codestream.to_vec();
    let cod = marker_offset(&rlcp, [0xff, 0x52])?;
    *rlcp.get_mut(cod + 5).ok_or("COD marker is truncated")? = 1;
    let mut out = vec![0xa5; colour_frame("YBR_RCT")?.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(&rlcp, &colour_frame("YBR_RCT")?, &mut out),
        Err(CodecError::DecoderFailure)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));
    Ok(())
}

#[test]
fn a_transformed_codestream_refuses_a_descriptor_that_names_no_transform() -> TestResult {
    // PS3.5 8.2.4: a codestream whose multiple component transform is on
    // hands back RGB samples, so Photometric Interpretation shall be
    // YBR_RCT or YBR_ICT. `RGB` or `YBR_FULL` over such a codestream would
    // draw already-RGB samples through a YBR matrix and report a space the
    // pixels cannot have, so the decode refuses the contradiction instead.
    let codestream = include_bytes!("fixtures/j2k_colour_lossless_ybr_rct.j2k");
    for photometric in ["RGB", "YBR_FULL"] {
        let desc = colour_frame(photometric)?;
        let mut out = vec![0xa5; desc.output_len()];
        assert_eq!(
            Jpeg2000Decoder::lossless_only().decode(codestream, &desc, &mut out),
            Err(CodecError::FrameMismatch),
            "{photometric} over a transformed codestream must be refused"
        );
        assert!(out.iter().all(|byte| *byte == 0xa5), "{photometric}");
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColourMeasurement {
    samples: usize,
    differing: usize,
    max_per_channel: [u32; 3],
}

/// Per-channel difference measurement for interleaved colour bytes.
fn colour_measurement(actual: &[u8], expected: &[u8]) -> Result<ColourMeasurement, Box<dyn Error>> {
    if actual.len() != expected.len() || !actual.len().is_multiple_of(3) {
        return Err("colour buffers have different or invalid lengths".into());
    }
    let mut measurement = ColourMeasurement {
        samples: actual.len() / 3,
        differing: 0,
        max_per_channel: [0; 3],
    };
    for (index, (actual, expected)) in actual.iter().zip(expected.iter()).enumerate() {
        let difference = (*actual as i32 - *expected as i32).unsigned_abs();
        if difference > 0 {
            measurement.differing += 1;
        }
        // `index` runs over a multiple-of-three length, so the channel is 0,
        // 1 or 2 and `get_mut` below always finds the slot.
        let channel = index % 3;
        let slot = measurement
            .max_per_channel
            .get_mut(channel)
            .ok_or("channel index")?;
        *slot = (*slot).max(difference);
    }
    Ok(measurement)
}

fn frame(
    rows: u16,
    columns: u16,
    bits_allocated: u16,
    bits_stored: u16,
    pixel_representation: PixelRepresentation,
    photometric_interpretation: &str,
) -> Result<FrameDesc, Box<dyn Error>> {
    frame_with_vr(
        rows,
        columns,
        bits_allocated,
        bits_stored,
        pixel_representation,
        photometric_interpretation,
        PixelDataVr::Ob,
    )
}

#[allow(clippy::too_many_arguments)]
fn frame_with_vr(
    rows: u16,
    columns: u16,
    bits_allocated: u16,
    bits_stored: u16,
    pixel_representation: PixelRepresentation,
    photometric_interpretation: &str,
    pixel_data_vr: PixelDataVr,
) -> Result<FrameDesc, Box<dyn Error>> {
    Ok(FrameDesc::new(FrameDescInput {
        rows,
        columns,
        samples_per_pixel: 1,
        bits_allocated,
        bits_stored,
        high_bit: bits_stored - 1,
        pixel_representation,
        photometric_interpretation: photometric_interpretation.to_owned(),
        pixel_data_vr,
    })?)
}

fn corpus_desc() -> Result<FrameDesc, Box<dyn Error>> {
    frame(64, 96, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")
}

fn assert_repeated_decode(source: &[u8], desc: FrameDesc, repeated: &[u8]) -> TestResult {
    let mut expected = Vec::with_capacity(desc.output_len());
    while expected.len() < desc.output_len() {
        expected.extend_from_slice(repeated);
    }
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::lossless_only().decode(source, &desc, &mut out)?;
    assert_eq!(out, expected);
    Ok(())
}

fn assert_atomic_error(
    decoder: &dyn Decoder,
    source: &[u8],
    desc: &FrameDesc,
    expected: CodecError,
) {
    let mut out = vec![0xa5; desc.output_len()];
    assert_eq!(decoder.decode(source, desc, &mut out), Err(expected));
    assert!(out.iter().all(|byte| *byte == 0xa5));
}

fn first_le_word(buffer: &[u8]) -> Result<u16, Box<dyn Error>> {
    let chunk = buffer
        .chunks_exact(2)
        .next()
        .ok_or("the decode output is empty")?;
    Ok(u16::from_le_bytes(<[u8; 2]>::try_from(chunk)?))
}

fn marker_offset(source: &[u8], marker: [u8; 2]) -> Result<usize, Box<dyn Error>> {
    source
        .windows(2)
        .position(|window| window == marker)
        .ok_or_else(|| "fixture marker is absent".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mono16Measurement {
    samples: u64,
    differing: u64,
    signed_sum: i64,
    max_abs_diff: u16,
    over_one: u64,
    over_two: u64,
}

fn mono16_measurement(actual: &[u8], expected: &[u8]) -> Result<Mono16Measurement, Box<dyn Error>> {
    if actual.len() != expected.len() || !actual.len().is_multiple_of(2) {
        return Err("mono16 buffers have different or invalid lengths".into());
    }
    let mut measurement = Mono16Measurement {
        samples: u64::try_from(actual.len() / 2)?,
        differing: 0,
        signed_sum: 0,
        max_abs_diff: 0,
        over_one: 0,
        over_two: 0,
    };
    for (actual, expected) in actual.chunks_exact(2).zip(expected.chunks_exact(2)) {
        let actual = u16::from_le_bytes(<[u8; 2]>::try_from(actual)?);
        let expected = u16::from_le_bytes(<[u8; 2]>::try_from(expected)?);
        let difference = actual.abs_diff(expected);
        measurement.differing += u64::from(difference != 0);
        measurement.signed_sum += i64::from(actual) - i64::from(expected);
        measurement.max_abs_diff = measurement.max_abs_diff.max(difference);
        measurement.over_one += u64::from(difference > 1);
        measurement.over_two += u64::from(difference > 2);
    }
    assert!((measurement.samples - measurement.over_one) * 1_000 >= measurement.samples * 999);
    assert_eq!(measurement.over_two, 0);
    Ok(measurement)
}

// ── F-270: the measurement matrix ─────────────────────────────────────────────
//
// The tracked codestreams and their OpenJPEG 2.5.4 reference decodes come
// from `fixtures/generate_jpeg2000_matrix.py`, which records every source
// definition, encoder invocation and digest. The zero-differing rows assert
// byte-for-byte equality with the reference; the residual rows pin their
// exact (differing, max, signed sum) measurement and output digest, never a
// tolerance. Post-fix figures are proposed pins pending the coordinator
// ruling recorded in the F-270 handoff.

/// One tracked matrix case and the descriptor its adapter decode needs.
struct MatrixCase {
    tag: &'static str,
    rows: u16,
    columns: u16,
    bits_allocated: u16,
    bits_stored: u16,
    signed: bool,
    colour: bool,
    photometric: &'static str,
}

impl MatrixCase {
    fn desc(&self) -> Result<FrameDesc, Box<dyn Error>> {
        Ok(FrameDesc::new(FrameDescInput {
            rows: self.rows,
            columns: self.columns,
            samples_per_pixel: if self.colour { 3 } else { 1 },
            bits_allocated: self.bits_allocated,
            bits_stored: self.bits_stored,
            high_bit: self.bits_stored - 1,
            pixel_representation: if self.signed {
                PixelRepresentation::Signed
            } else {
                PixelRepresentation::Unsigned
            },
            photometric_interpretation: self.photometric.to_owned(),
            pixel_data_vr: PixelDataVr::Ob,
        })?)
    }

    fn codestream(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        fixture_bytes(self.tag, "j2k")
    }

    fn reference(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        fixture_bytes(self.tag, "raw")
    }
}

fn fixture_bytes(tag: &str, extension: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let name = if extension == "raw" {
        format!("{tag}_openjpeg.raw")
    } else {
        format!("{tag}.j2k")
    };
    Ok(std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name),
    )?)
}

/// Decode a matrix case through the general `.91` adapter into a fresh
/// buffer pre-filled with 0xA5.
fn decode_matrix_case(case: &MatrixCase) -> Result<Vec<u8>, Box<dyn Error>> {
    let desc = case.desc()?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::general().decode(&case.codestream()?, &desc, &mut out)?;
    Ok(out)
}

/// The exact (samples, differing, max abs diff, signed sum) of an actual
/// decode against its tracked reference, plus the hex SHA-256 of the actual
/// bytes, in the style of the recorded `.203` and `.91` pins.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MatrixPin {
    samples: u64,
    differing: u64,
    max_abs_diff: u64,
    signed_sum: i64,
    digest: String,
}

fn measure_pinned(case: &MatrixCase, actual: &[u8]) -> Result<MatrixPin, Box<dyn Error>> {
    let expected = case.reference()?;
    if actual.len() != expected.len() {
        return Err("actual and reference lengths differ".into());
    }
    let mut pin = MatrixPin {
        samples: 0,
        differing: 0,
        max_abs_diff: 0,
        signed_sum: 0,
        digest: String::new(),
    };
    if case.bits_allocated == 8 {
        pin.samples = u64::try_from(actual.len())?;
        for (a, e) in actual.iter().zip(expected.iter()) {
            let difference = u64::from(a.abs_diff(*e));
            pin.differing += u64::from(difference != 0);
            pin.max_abs_diff = pin.max_abs_diff.max(difference);
            let (a, e) = if case.signed {
                (i64::from(*a as i8), i64::from(*e as i8))
            } else {
                (i64::from(*a), i64::from(*e))
            };
            pin.signed_sum += a - e;
        }
    } else {
        pin.samples = u64::try_from(actual.len() / 2)?;
        for (a, e) in actual.chunks_exact(2).zip(expected.chunks_exact(2)) {
            let (a, e) = if case.signed {
                (
                    i64::from(i16::from_le_bytes(<[u8; 2]>::try_from(a)?)),
                    i64::from(i16::from_le_bytes(<[u8; 2]>::try_from(e)?)),
                )
            } else {
                (
                    i64::from(u16::from_le_bytes(<[u8; 2]>::try_from(a)?)),
                    i64::from(u16::from_le_bytes(<[u8; 2]>::try_from(e)?)),
                )
            };
            let difference = a.abs_diff(e);
            pin.differing += u64::from(difference != 0);
            pin.max_abs_diff = pin.max_abs_diff.max(difference);
            pin.signed_sum += a - e;
        }
    }
    pin.digest = {
        use sha2::{Digest, Sha256};
        Sha256::digest(actual)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };
    Ok(pin)
}

fn assert_pins_to(case: &MatrixCase, expected: MatrixPin) -> Result<(), Box<dyn Error>> {
    let pin = measure_pinned(case, &decode_matrix_case(case)?)?;
    assert_eq!(pin, expected, "case {}", case.tag);
    Ok(())
}

fn assert_decodes_to_reference(case: &MatrixCase) -> Result<(), Box<dyn Error>> {
    let out = decode_matrix_case(case)?;
    assert_eq!(
        out.as_slice(),
        case.reference()?.as_slice(),
        "case {}",
        case.tag
    );
    Ok(())
}

const fn mono_case(tag: &'static str, bits_stored: u16, signed: bool) -> MatrixCase {
    MatrixCase {
        tag,
        rows: 64,
        columns: 64,
        bits_allocated: 16,
        bits_stored,
        signed,
        colour: false,
        photometric: "MONOCHROME2",
    }
}

const fn colour_case(
    tag: &'static str,
    bits_stored: u16,
    signed: bool,
    photometric: &'static str,
) -> MatrixCase {
    MatrixCase {
        tag,
        rows: 64,
        columns: 64,
        bits_allocated: 16,
        bits_stored,
        signed,
        colour: true,
        photometric,
    }
}

fn eight_bit_case(tag: &'static str, colour: bool, photometric: &'static str) -> MatrixCase {
    MatrixCase {
        tag,
        rows: 64,
        columns: 64,
        bits_allocated: 8,
        bits_stored: 8,
        signed: false,
        colour,
        photometric,
    }
}

/// AC3: every truncated matrix codestream decodes through the adapter with
/// zero differing samples against its tracked OpenJPEG 2.5.4 reference,
/// byte for byte (T.800 E-6 per coefficient).
#[test]
fn f270_truncated_matrix_decodes_to_the_tracked_reference() -> TestResult {
    for case in [
        eight_bit_case("m8_n1_r8", false, "MONOCHROME2"),
        eight_bit_case("m8_n1_r4", false, "MONOCHROME2"),
        mono_case("m12_n1_r8", 12, false),
        mono_case("m12_n1_r4", 12, false),
        mono_case("m16_n1_r8", 16, false),
        mono_case("m16_n1_r4", 16, false),
        eight_bit_case("c8_n1_r8", true, "YBR_ICT"),
        eight_bit_case("c8_n1_r4", true, "YBR_ICT"),
        colour_case("c12_n1_r8", 12, false, "YBR_ICT"),
        colour_case("c12_n1_r4", 12, false, "YBR_ICT"),
        colour_case("c16_n1_r8", 16, false, "YBR_ICT"),
        colour_case("c16_n1_r4", 16, false, "YBR_ICT"),
        colour_case("c16_n1_mct0_r8", 16, false, "RGB"),
        mono_case("rev16_n1_r8", 16, false),
    ] {
        assert_decodes_to_reference(&case)?;
    }
    Ok(())
}

/// AC5: the truncated reversible codestream matches OpenJPEG exactly and the
/// untruncated one is byte-exact before and after the E-8 fix
/// (T.800 E.1.2.2, E-7, E-8).
#[test]
fn f270_reversible_truncation_matches_openjpeg_exactly() -> TestResult {
    assert_decodes_to_reference(&mono_case("rev16_n1_r8", 16, false))?;
    assert_decodes_to_reference(&mono_case("rev16_n1_full", 16, false))?;
    Ok(())
}

/// AC6: the unsigned stored-range clamp. Both frames decode where the
/// unpatched decoder refused with UnsupportedPixelFormat, and the clamped
/// bytes equal OpenJPEG's byte for byte.
#[test]
fn f270_unsigned_clamp_decodes_to_the_openjpeg_bytes() -> TestResult {
    // m8_n1_r8 matches OpenJPEG byte for byte, clamped at the stored range.
    assert_decodes_to_reference(&eight_bit_case("m8_n1_r8", false, "MONOCHROME2"))?;
    // m16_n2_r8 clamps the same way and carries the one-code float residual
    // its untruncated sibling m16_n2_full measures at 6 samples, so its
    // post-fix comparison is pinned, not assumed byte-exact. Proposed pin,
    // pending the coordinator ruling.
    assert_pins_to(
        &mono_case("m16_n2_r8", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 12,
            max_abs_diff: 1,
            signed_sum: 4,
            digest: "08dcd4eb557385efdbc9d53bb441ca60b214521bcd311b7ccde16c92b34b615a".to_owned(),
        },
    )?;
    Ok(())
}

/// AC15: the signed stored-range clamp on the monochrome and colour paths.
/// `ct12_n1_r8` and `sc16_n1_r8` equal OpenJPEG byte for byte; the two
/// four-level cases pin their exact triples.
#[test]
fn f270_signed_clamp_decodes_to_the_openjpeg_bytes() -> TestResult {
    assert_decodes_to_reference(&mono_case("ct12_n1_r8", 12, true))?;
    assert_decodes_to_reference(&colour_case("sc16_n1_r8", 16, true, "YBR_ICT"))?;
    assert_pins_to(
        &mono_case("ct12_n4_r30", 12, true),
        MatrixPin {
            samples: 4096,
            differing: 47,
            max_abs_diff: 1,
            signed_sum: 19,
            digest: "465792b2b7dedc1c2b57288eec0b5eff4252cb16aa54290730c7de0e5a600038".to_owned(),
        },
    )?;
    assert_pins_to(
        &mono_case("ct16_n4_r30", 16, true),
        MatrixPin {
            samples: 4096,
            differing: 905,
            max_abs_diff: 2,
            signed_sum: 34,
            digest: "4e8e45a3021081532247e0bcdd00edea451bc3227c0897d65fa0b76b16b3351e".to_owned(),
        },
    )?;
    Ok(())
}

/// AC4: the two scalar-derived rewrites decode through the E-5 expansion
/// where the unpatched decoder refused the five-level one with the
/// pass-count error, and pin their exact triples (T.800 E-5, Table F.1).
#[test]
fn f270_scalar_derived_rewrites_decode_within_their_pinned_bound() -> TestResult {
    assert_pins_to(
        &mono_case("style1_n2_r8", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 16,
            max_abs_diff: 1,
            signed_sum: 6,
            digest: "3774fd5dac3678ae61df48c69eaae6ae9f86e65fbfab03b88b18dfb79fc0ddda".to_owned(),
        },
    )?;
    assert_pins_to(
        &mono_case("style1_n6_full", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 714,
            max_abs_diff: 1,
            signed_sum: 394,
            digest: "29637bee4b986b1d23cb8c70038b5fc87d83e2985be8a3def7d66653223df346".to_owned(),
        },
    )?;
    Ok(())
}

/// AC16: the eight odd-origin codestreams decode through the adapter, where
/// the unpatched decoder refused all eight. The five reversible rows match
/// OpenJPEG exactly in integers; the three irreversible rows pin their
/// exact triples.
#[test]
fn f270_odd_origins_decode_through_the_adapter() -> TestResult {
    for case in [
        MatrixCase {
            rows: 64,
            columns: 64,
            bits_stored: 16,
            ..mono_case("odd_rev_n3", 16, false)
        },
        MatrixCase {
            rows: 64,
            columns: 64,
            bits_stored: 16,
            ..mono_case("tileodd_rev_n3", 16, false)
        },
        MatrixCase {
            rows: 63,
            columns: 65,
            ..mono_case("odd65_rev_n3", 16, false)
        },
        MatrixCase {
            rows: 64,
            columns: 64,
            bits_stored: 16,
            ..mono_case("odd_rev_n3_d32", 16, false)
        },
        MatrixCase {
            rows: 64,
            columns: 64,
            bits_stored: 16,
            ..mono_case("mtile_rev_n3", 16, false)
        },
    ] {
        assert_decodes_to_reference(&case)?;
    }
    assert_pins_to(
        &mono_case("odd_irv_n3", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 18,
            max_abs_diff: 1,
            signed_sum: 4,
            digest: "276319d2010c320c3594301a9361babcd89afc99e4abf2332b1db3c4477fd5d8".to_owned(),
        },
    )?;
    assert_pins_to(
        &mono_case("odd_irv_n3_d32", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 10,
            max_abs_diff: 1,
            signed_sum: 2,
            digest: "415e71cfbf0a79bba3a3c195e24e19a61b7bea34578cd379cf0663d34055b2b3".to_owned(),
        },
    )?;
    // The structural one-level case reconstructs exactly, matching OpenJPEG
    // byte for byte, stronger than its planned pinned-triple row.
    assert_decodes_to_reference(&mono_case("odd_irv_n1_r8", 16, false))?;
    Ok(())
}

/// AC17 under option (a): the three synthesized-marker reproducer
/// codestreams decode through the adapter where the unpatched decoder
/// refused them all on code-block 9, and pin their exact triples
/// (T.800 D.4.1, C.3.4).
#[test]
fn f270_marker_reproducer_codestreams_decode() -> TestResult {
    assert_pins_to(
        &mono_case("ct16c32_n4_r30", 16, true),
        MatrixPin {
            samples: 4096,
            differing: 929,
            max_abs_diff: 3,
            signed_sum: 32,
            digest: "c1327b620926756e34dfa102b721c6ed2150308ec3c11fd5dac4ba3f95a58f21".to_owned(),
        },
    )?;
    assert_pins_to(
        &mono_case("ct16c32_n4_r20", 16, true),
        MatrixPin {
            samples: 4096,
            differing: 953,
            max_abs_diff: 3,
            signed_sum: 26,
            digest: "4917fdba9b6f578da2985361126496fffd183eba99bf4191cbb1430598e72b5a".to_owned(),
        },
    )?;
    assert_pins_to(
        &mono_case("ct16c32u_n4_r30", 16, false),
        MatrixPin {
            samples: 4096,
            differing: 929,
            max_abs_diff: 3,
            signed_sum: 32,
            digest: "b02d8d348a8e18a786533549fcf9beff47d1dcf7da211c8ebf27fa90df88348a".to_owned(),
        },
    )?;
    Ok(())
}

/// The exact-integer class discriminator: a full-colour no-DWT MCT 1
/// codestream's zero-level bands hold fractional ICT outputs (T.800 G.3), so
/// they take r = 1/2 and match OpenJPEG, where the wrong class produced
/// 6,563 differing samples at max 2. Proposed pin, pending the coordinator
/// ruling.
#[test]
fn f270_colour_ict_zero_level_is_not_the_exact_integer_class() -> TestResult {
    assert_pins_to(
        &colour_case("c16_n1_full", 16, false, "YBR_ICT"),
        MatrixPin {
            samples: 12288,
            differing: 1,
            max_abs_diff: 1,
            signed_sum: -1,
            digest: "ce0753cd1ce9144658abc03d8c73e13424d28c1acf483ac46aa61bb0ed20854a".to_owned(),
        },
    )?;
    Ok(())
}

/// The decomposition-field boundary through the public adapter, D1 of
/// the pass-2 checkpoint: T.800 (06/2019) Table A.15 bounds the SPcod
/// decomposition-level field at 32, so 33, 64 and 255 refuse with a
/// named field error before any geometry, while the legal maximum of 32
/// returns a defined result rather than trapping. On wasm32 the former
/// unchecked `1usize << k` trapped already at 32, so these controls
/// pair with the Node replay of the same construction. The edited
/// streams are robustness inputs built from the tracked reversible
/// fixture by rewriting only the COD field and a matching style-0 QCD;
/// no successful decode of their retained packet bodies is claimed.
/// Every refusal leaves the sentinel caller buffer untouched and a
/// valid decode into that same buffer succeeds exactly.
#[test]
fn f270_decomposition_field_levels_refuse_without_trapping() -> TestResult {
    let desc = frame(64, 64, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let valid = fixture_bytes("rev16_n1_full", "j2k")?;
    let expected = fixture_bytes("rev16_n1_full", "raw")?;
    for levels in [32_u8, 33, 64, 255] {
        let edited = decomposition_field_control(&valid, levels)?;
        let mut out = vec![0xa5; desc.output_len()];
        let result = Jpeg2000Decoder::lossless_only().decode(&edited, &desc, &mut out);
        assert!(
            result.is_err(),
            "level {levels} must not decode the retained bodies"
        );
        assert!(
            out.iter().all(|byte| *byte == 0xa5),
            "level {levels} wrote output"
        );
        Jpeg2000Decoder::lossless_only().decode(&valid, &desc, &mut out)?;
        assert_eq!(out, expected, "the valid retry after level {levels}");
    }
    Ok(())
}

/// Build one robustness input: the tracked reversible fixture with only
/// its COD decomposition-level field set to `levels` and its QCD
/// replaced by the matching `3 * levels + 1` style-0 entries at
/// exponent 16 with guard 2, so the field value alone reaches the
/// geometry and the level bound is what the decode sees.
fn decomposition_field_control(valid: &[u8], levels: u8) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut edited = valid.to_vec();
    let cod = edited
        .windows(2)
        .position(|window| window == [0xFF, 0x52])
        .ok_or("the fixture has no COD marker")?;
    *edited
        .get_mut(cod + 9)
        .ok_or("the fixture's COD marker is truncated")? = levels;
    let qcd = edited
        .windows(2)
        .position(|window| window == [0xFF, 0x5C])
        .ok_or("the fixture has no QCD marker")?;
    let old_length = usize::from(u16::from_be_bytes(<[u8; 2]>::try_from(
        edited
            .get(qcd + 2..qcd + 4)
            .ok_or("the fixture's QCD marker is truncated")?,
    )?));
    let entries = 3 * usize::from(levels) + 1;
    let length = u16::try_from(3 + entries).map_err(|_| "crafted QCD length overflow")?;
    let mut replacement = vec![0xFF, 0x5C];
    replacement.extend_from_slice(&length.to_be_bytes());
    replacement.push(2 << 5);
    replacement.extend(vec![16 << 3; entries]);
    let end = qcd
        .checked_add(2)
        .and_then(|start| start.checked_add(old_length))
        .filter(|&end| end <= edited.len())
        .ok_or("the fixture's QCD marker exceeds the codestream")?;
    edited.splice(qcd..end, replacement);
    Ok(edited)
}

/// AC10: the named default-precinct refusal is atomic, and a matrix
/// codestream cut short refuses with the caller buffer untouched.
#[test]
fn f270_refusals_stay_atomic_on_the_matrix_rows() -> TestResult {
    let prec = mono_case("prec_rev_n3", 16, false);
    let desc = prec.desc()?;
    let mut out = vec![0xa5; desc.output_len()];
    assert_eq!(
        Jpeg2000Decoder::general().decode(&prec.codestream()?, &desc, &mut out),
        Err(CodecError::DecoderFailure)
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));

    let truncated = mono_case("m16_n1_r8", 16, false);
    let desc = truncated.desc()?;
    let codestream = truncated.codestream()?;
    let cut = codestream
        .get(..codestream.len() / 2)
        .ok_or("the truncation control's codestream is shorter than its half")?;
    let mut out = vec![0xa5; desc.output_len()];
    assert!(
        Jpeg2000Decoder::general()
            .decode(cut, &desc, &mut out)
            .is_err()
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));
    Ok(())
}

// ── F-270 supplemental zero-domain and coefficient-domain controls ───────────
//
// These sit outside the fixed 42-case matrix and change none of its counts
// or pins. The codestream fixtures are generated and digested by
// `generate_jpeg2000_zero_domain.py` beside them.

/// The qualified one-pixel odd-origin constants decode exactly through
/// the adapter. Each sole tile spans [65, 66) on both axes with two
/// decompositions, so B-14's reduced domains at resolutions 0 and 1 are
/// the empty intervals [17, 17) and [33, 33): per B-16's piecewise zero
/// case those resolutions carry no precincts and no packets, and the
/// reader must skip them before touching any packet byte. T.800 B-14,
/// B-16, B.6.
#[test]
fn f270_one_pixel_odd_origin_tiles_decode_to_the_known_constants() -> TestResult {
    let desc = frame(1, 1, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    for (tag, expected) in [
        ("one_pixel_odd_32769", 32769_u16),
        ("one_pixel_odd_40000", 40000),
        ("one_pixel_odd_48064", 48064),
    ] {
        let source = fixture_bytes(tag, "j2k")?;
        let reference = fixture_bytes(tag, "raw")?;
        let mut out = vec![0xa5; desc.output_len()];
        Jpeg2000Decoder::lossless_only().decode(&source, &desc, &mut out)?;
        assert_eq!(out, reference, "{tag} differs from its OpenJPEG reference");
        assert_eq!(
            first_le_word(&out)?,
            expected,
            "{tag} known stored constant"
        );
    }
    Ok(())
}

/// The x-only and y-only zero-reduced-axis controls: a true one-pixel
/// tile whose B-14 reduced domain is empty on one axis and nonempty on
/// the other at resolutions 0 and 1. Per B-16's piecewise zero case the
/// resolution has no precincts when either axis is empty, so an
/// implementation that skips a resolution only when both axes are empty
/// consumes headers that do not exist and misparses the sole real
/// packet. T.800 B-14, B-16.
#[test]
fn f270_single_zero_axis_tiles_decode_to_the_known_constant() -> TestResult {
    let desc = frame(1, 1, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    for tag in ["axis_x_only_32769", "axis_y_only_32769"] {
        let source = fixture_bytes(tag, "j2k")?;
        let reference = fixture_bytes(tag, "raw")?;
        let mut out = vec![0xa5; desc.output_len()];
        Jpeg2000Decoder::lossless_only().decode(&source, &desc, &mut out)?;
        assert_eq!(out, reference, "{tag} differs from its OpenJPEG reference");
        assert_eq!(first_le_word(&out)?, 32769, "{tag} known stored constant");
    }
    Ok(())
}

/// The even-origin one-pixel positive control: the tile [64, 65) on
/// both axes has a nonempty reduced domain at every resolution, so
/// every resolution's packet header is required even where its B-15
/// high bands are empty (B.6 with B.9), and the B-16 skip must consume
/// nothing here. This control does not discriminate the forbidden
/// shortcut that skips resolutions whose bands are all empty: the tile
/// carries no high-band data, so that shortcut's decode stays exact on
/// it. The varied one-by-two fixture in the next test is the
/// discriminator for that shortcut. T.800 B-14, B-15, B.6, B.9.
#[test]
fn f270_even_origin_one_pixel_tile_consumes_every_resolution_header() -> TestResult {
    let desc = frame(1, 1, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let source = fixture_bytes("even_origin_one_pixel_32769", "j2k")?;
    let reference = fixture_bytes("even_origin_one_pixel_32769", "raw")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::lossless_only().decode(&source, &desc, &mut out)?;
    assert_eq!(out, reference);
    assert_eq!(first_le_word(&out)?, 32769);
    Ok(())
}

/// The skip-empty-bands discriminator with surviving detail content:
/// the even-origin one-by-two tile [64, 65) x [64, 66) has a nonempty
/// reduced domain at every resolution, resolution 1's B-15 bands are
/// all zero-size (HL_2 [16, 16) x [16, 17), LH_2 [16, 17) x [16, 16),
/// HH_2 [16, 16) x [16, 16)), and resolution 2 carries the nonempty
/// LH_1 [32, 33) x [32, 33) with a nonzero coefficient. A shortcut
/// that skips a resolution whose bands are all empty drops resolution
/// 1's required header and reads resolution 2's packet in its place,
/// losing LH_1 and decoding wrong. The varied source is the checkpoint
/// formula so the lost coefficient is observable. T.800 B-14, B-15,
/// B.6, B.9.
#[test]
fn f270_even_origin_one_by_two_tile_keeps_empty_precinct_headers() -> TestResult {
    let desc = frame(2, 1, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let source = fixture_bytes("even_origin_1x2_varied", "j2k")?;
    let reference = fixture_bytes("even_origin_1x2_varied", "raw")?;
    let mut out = vec![0xa5; desc.output_len()];
    Jpeg2000Decoder::lossless_only().decode(&source, &desc, &mut out)?;
    assert_eq!(out, reference);
    Ok(())
}

/// AC10 extension, the coefficient-domain amendment: a positive-pass QCD
/// whose guard bits and exponents declare more than 31 magnitude
/// bit-planes is a supported-field representation the decoder refuses,
/// not a valid decode. The adapter returns `DecoderFailure`, the
/// sentinel caller buffer stays untouched, and a subsequent valid
/// decode into the same buffer succeeds exactly. A caught panic is a
/// failing outcome of this test, not a refusal. T.800 E-1's
/// `M_b = G + eps_b - 1` against the `u32` magnitude and `i32`
/// reconstruction representation.
#[test]
fn f270_oversized_positive_pass_qcd_refuses_atomically_and_retries() -> TestResult {
    let desc = frame(71, 71, 16, 16, PixelRepresentation::Unsigned, "MONOCHROME2")?;
    let edited = fixture_bytes("coefficient_domain_71_oversized_qcd", "j2k")?;
    let valid = fixture_bytes("coefficient_domain_71", "j2k")?;
    let expected = fixture_bytes("coefficient_domain_71", "raw")?;
    let mut out = vec![0xa5; desc.output_len()];
    assert_eq!(
        Jpeg2000Decoder::lossless_only().decode(&edited, &desc, &mut out),
        Err(CodecError::DecoderFailure),
        "an oversized positive-pass budget must refuse, not panic or decode"
    );
    assert!(out.iter().all(|byte| *byte == 0xa5));
    Jpeg2000Decoder::lossless_only().decode(&valid, &desc, &mut out)?;
    assert_eq!(out, expected, "the valid retry must decode exactly");
    Ok(())
}
