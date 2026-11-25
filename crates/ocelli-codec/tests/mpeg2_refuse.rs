//! AC10 rows for this slice of the F-242 plan: a corrupt VLC, a code no
//! table holds, a stream truncated inside a code, an escape field the
//! syntax forbids, a DC outside the range 7.2.1 requires and a start code
//! inside the coded data are each refused by name, and no input panics.
//! The F-242 slice 3 rows add a motion vector that reaches outside its
//! reference, 7.6.3.8's restricted slice structure, including through a
//! half-sample tap, an f_code outside the range 1 through 9, the inputs
//! 7.6.3.1 bounds, a dmvector outside the three values 7.6.3.6 allows, a
//! Table 7-11 pair the table does not define, a reference buffer shorter
//! than its plane and prediction buffers that do not match.
//!
//! Every wrong bit string below is described beside its refusal, from the
//! rules of Rec. ITU-T H.262 (02/2000) 7.2 as transcribed in
//! `docs/lld/codecs.md`'s F-242 section.
//!
//! The F-242 slice 6 rows at the end refuse, when the session opens, a
//! stream the Main profile up to High level does not code, before any
//! frame is allocated, and refuse, when a frame is asked for, a vector
//! outside its reference and a corrupt slice with the last good frame
//! kept.

mod mpeg2_stream;

use ocelli_codec::video::VideoError;
use ocelli_codec::video::mpeg2::motion::{
    Component, FieldParity, MotionVector, MvFormat, PictureStructure, Plane, combine_predictions,
    dual_prime_opposite_vector, predict_block, reconstruct_vector,
};
use ocelli_codec::video::mpeg2::vlc::{
    DcPredictors, Vlc, decode_block, decode_intra_dc, decode_macroblock_address_increment,
};

/// Appends a bit string of 0 and 1, most significant bit first.
fn push(bits: &mut Vec<bool>, pattern: &str) {
    assert!(
        pattern
            .chars()
            .all(|character| matches!(character, '0' | '1' | ' ')),
        "a bit string holds only 0, 1 and spaces: {pattern}"
    );
    for character in pattern.chars() {
        match character {
            '0' => bits.push(false),
            '1' => bits.push(true),
            _ => {}
        }
    }
}

/// Packs the bits into bytes, zero padded to a byte boundary.
fn packed(pattern: &str) -> Vec<u8> {
    let mut bits = Vec::new();
    push(&mut bits, pattern);
    bits.chunks(8)
        .map(|chunk| {
            let mut byte = 0u8;
            for (position, &bit) in chunk.iter().enumerate() {
                byte |= u8::from(bit) << (7 - position);
            }
            byte
        })
        .collect()
}

/// The DC of 7.2.1 read from a bit string, at the given precision.
fn dc(pattern: &str, cc: usize, precision: u32) -> Result<i32, VideoError> {
    let bytes = packed(pattern);
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(precision)?;
    decode_intra_dc(&mut vlc, cc, &mut predictors, precision)
}

/// The block of 7.2.2 read from a bit string, intra under Table B.14 with
/// the zigzag scan.
fn intra_block(pattern: &str, precision: u32) -> Result<[i32; 64], VideoError> {
    let bytes = packed(pattern);
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(precision)?;
    decode_block(&mut vlc, true, false, 0, &mut predictors, precision, false)
}

/// 000000011 is a prefix of no Table B.1 row: the bits 0000000110 and on
/// match nothing, so the read refuses at the table's longest code.
#[test]
fn a_code_no_table_holds_is_refused_by_name() {
    let bytes = packed("0000000110 00000000");
    let mut vlc = Vlc::new(&bytes);
    let decoded = decode_macroblock_address_increment(&mut vlc);
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a macroblock_address_increment code no table holds"
        ),
        "a corrupt macroblock_address_increment is refused by name, got {decoded:?}"
    );
}

/// The first eight bits of Table B.1's eleven bit macroblock_escape,
/// 00000001000, fill one byte exactly, so no padding can complete the code
/// and the read ends inside it.
#[test]
fn a_stream_truncated_inside_a_code_is_refused_by_name() {
    let bytes = packed("00000001");
    let mut vlc = Vlc::new(&bytes);
    let decoded = decode_macroblock_address_increment(&mut vlc);
    assert_eq!(
        decoded,
        Err(VideoError::Truncated {
            structure: "MPEG-2 video"
        }),
        "a stream ending inside a code is a named truncation"
    );
}

/// dct_dc_size 3 from Table B.12's '101' promises three differential bits,
/// and Table B.12's size 11 row '1111 1111 1' promises eleven. A stream
/// that carries two of the eleven ends inside dct_dc_differential, and the
/// byte padding cannot supply the nine missing bits.
#[test]
fn a_stream_truncated_inside_the_dc_differential_is_refused_by_name() {
    let decoded = dc("1111 1111 1 01", 0, 0);
    assert_eq!(
        decoded,
        Err(VideoError::Truncated {
            structure: "MPEG-2 video"
        }),
        "a stream ending inside dct_dc_differential is a named truncation"
    );
}

/// Table B.16, printed p. 137: 0000 0000 0000 is forbidden and
/// 1000 0000 0000 is reserved, so an escape carrying either refuses.
/// '100' is Table B.12 row 1, size 0, and '0000 01' is the Escape VLC.
#[test]
fn escape_signed_level_fields_the_syntax_forbids_are_refused_by_name() {
    let forbidden = intra_block("100 0000 01 000000 000000000000", 0);
    assert!(
        matches!(
            forbidden,
            Err(VideoError::Malformed { reason, .. })
                if reason == "an escape signed_level of zero, forbidden by Table B.16"
        ),
        "an escape signed_level of zero is refused by name, got {forbidden:?}"
    );
    let reserved = intra_block("100 0000 01 000000 100000000000", 0);
    assert!(
        matches!(
            reserved,
            Err(VideoError::Malformed { reason, .. })
                if reason == "an escape signed_level of 1000 0000 0000, reserved by Table B.16"
        ),
        "the reserved escape signed_level is refused by name, got {reserved:?}"
    );
}

/// 7.2.2.4 stops at coefficient 63, so an escape whose run reaches past it
/// refuses. With the DC at QFS[0] the next coefficient is n 1, and a run of
/// 63 would place a coefficient at 64.
#[test]
fn an_escape_run_past_coefficient_63_is_refused_by_name() {
    let decoded = intra_block("100 0000 01 111111 000000000001", 0);
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. }) if reason == "a run past coefficient 63"
        ),
        "a run past coefficient 63 is refused by name, got {decoded:?}"
    );
}

/// 7.2.1, printed p. 63: the bitstream requires QFS[0] in 0 to
/// 2 ^ (8 + intra_dc_precision) - 1. At precision 0 the limit is 255, and
/// '1111 1111 1' is Table B.12's size 11, whose all ones differential of
/// 2047 reconstructs 128 + 2047 = 2175. The all zeros differential
/// reconstructs 128 + (1 - 2048) = -1919. Both refuse.
#[test]
fn a_dc_outside_the_range_7_2_1_requires_is_refused_by_name() {
    let above = dc("1111 1111 1 11111111111", 0, 0);
    assert!(
        matches!(
            above,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a reconstructed DC outside the range 7.2.1 requires"
        ),
        "a DC above the range is refused by name, got {above:?}"
    );
    let below = dc("1111 1111 1 00000000000", 0, 0);
    assert!(
        matches!(
            below,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a reconstructed DC outside the range 7.2.1 requires"
        ),
        "a DC below the range is refused by name, got {below:?}"
    );
}

/// The 2-bit intra_dc_precision field carries 0 to 3, Table 6-13, printed
/// p. 49, so both the predictors and the DC decode refuse a value above 3.
#[test]
fn an_intra_dc_precision_above_3_is_refused_by_name() {
    let predictors = DcPredictors::new(4);
    assert!(
        matches!(
            predictors,
            Err(VideoError::Malformed { reason, .. })
                if reason == "an intra_dc_precision above 3"
        ),
        "fresh predictors refuse a precision above 3, got {predictors:?}"
    );
    let mut stale = DcPredictors::new(0);
    let reset = match stale.as_mut() {
        Ok(predictors) => predictors.reset(4),
        Err(_) => Ok(()),
    };
    assert!(
        matches!(
            reset,
            Err(VideoError::Malformed { reason, .. })
                if reason == "an intra_dc_precision above 3"
        ),
        "a reset refuses a precision above 3, got {reset:?}"
    );
    let bytes = packed("100");
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(0);
    let decoded = match predictors.as_mut() {
        Ok(predictors) => decode_intra_dc(&mut vlc, 0, predictors, 4),
        Err(_) => Ok(0),
    };
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. })
                if reason == "an intra_dc_precision above 3"
        ),
        "the DC decode refuses a precision above 3, got {decoded:?}"
    );
}

/// A start code prefix where VLC data was expected refuses by name,
/// 5.2.3 and 6.2.1: a start code can only follow the coded data of a
/// slice.
#[test]
fn a_start_code_inside_the_vlc_data_is_refused_by_name() {
    let bytes = [0x00_u8, 0x00, 0x01];
    let mut vlc = Vlc::new(&bytes);
    let decoded = vlc.flag();
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a start code prefix where VLC data was expected"
        ),
        "a start code prefix inside VLC data is refused by name, got {decoded:?}"
    );
}

/// Sixteen zero bits after the DC match no Table B.14 row and no prefix of
/// one, so the coefficient read refuses at the table's longest code.
/// '100' is Table B.12 row 1, size 0.
#[test]
fn a_coefficient_code_no_table_holds_is_refused_by_name() {
    let decoded = intra_block("100 0000000000000000 0000", 0);
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a DCT coefficient code no table holds"
        ),
        "a corrupt DCT coefficient code is refused by name, got {decoded:?}"
    );
}

/// A vector that reaches outside its reference is refused by name,
/// 7.6.3.8's restricted slice structure, and never clamped to the edge
/// samples. On a 4 by 4 reference the vector (-8, 0) reads the columns
/// -4 to -1 of a 4 by 4 block and the vector (8, 0) reads the columns
/// 4 to 7, both outside.
#[test]
fn a_vector_outside_its_reference_is_refused_by_name() -> Result<(), VideoError> {
    let reference = vec![0u8; 16];
    let plane = Plane::frame(&reference, 4, 4)?;
    let mut prediction = [0u8; 16];
    for horizontal in [-8i32, 8] {
        let decoded = predict_block(
            &plane,
            0,
            0,
            MotionVector {
                horizontal,
                vertical: 0,
            },
            4,
            4,
            &mut prediction,
        );
        assert!(
            matches!(
                decoded,
                Err(VideoError::Malformed { reason, .. })
                    if reason == "a vector reads outside its reference"
            ),
            "a vector of {horizontal} half samples reaches outside its reference and is refused by name, got {decoded:?}"
        );
    }
    Ok(())
}

/// An f_code of 0 codes no vector and an f_code above 9 is outside the
/// coded range 7.6.3.1 reconstructs, so either is refused by name and
/// no vector is produced.
#[test]
fn an_f_code_out_of_range_is_refused_by_name() {
    for f_code in [0u32, 10, 15] {
        let decoded = reconstruct_vector(
            f_code,
            1,
            0,
            0,
            MvFormat::Frame,
            Component::Horizontal,
            PictureStructure::Frame,
        );
        assert!(
            matches!(
                decoded,
                Err(VideoError::Malformed { reason, .. })
                    if reason == "an f_code outside the range 1 through 9"
            ),
            "an f_code of {f_code} is outside the range 1 through 9 and is refused by name, got {decoded:?}"
        );
    }
}

/// True when `result` is the named `Malformed` refusal.
fn refused_as<T>(result: &Result<T, VideoError>, expected: &str) -> bool {
    matches!(result, Err(VideoError::Malformed { reason, .. }) if *reason == expected)
}

/// A half-sample tap past the edge is refused, 7.6.3.8, and never
/// edge-extended. On a 4 by 4 reference a 4 by 4 block at the origin
/// with vector (1, 0) needs column 4 for its right taps, (0, 1) needs
/// row 4 for its bottom taps, (1, 1) both, and (-1, 0) and (0, -1)
/// take int_vec = -1 DIV 2 = -1 and need column or row -1. Each is
/// refused by name. The whole-sample (0, 0) reads the reference itself,
/// value `row * 4 + column`, so an over-strict check is caught too.
#[test]
fn a_half_sample_tap_past_the_edge_is_refused_by_name() -> Result<(), VideoError> {
    let reference: Vec<u8> = (0u8..16).collect();
    let plane = Plane::frame(&reference, 4, 4)?;
    let mut prediction = [0u8; 16];
    for (horizontal, vertical) in [(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)] {
        let decoded = predict_block(
            &plane,
            0,
            0,
            MotionVector {
                horizontal,
                vertical,
            },
            4,
            4,
            &mut prediction,
        );
        assert!(
            refused_as(&decoded, "a vector reads outside its reference"),
            "the vector ({horizontal}, {vertical}) needs a tap outside the 4 by 4 reference and is refused by name, got {decoded:?}"
        );
    }
    predict_block(
        &plane,
        0,
        0,
        MotionVector {
            horizontal: 0,
            vertical: 0,
        },
        4,
        4,
        &mut prediction,
    )?;
    let expected: Vec<u8> = (0u8..16).collect();
    assert_eq!(
        prediction.to_vec(),
        expected,
        "(0, 0) reads the reference unchanged"
    );
    Ok(())
}

/// dmvector[t] takes only -1, 0 and +1, 7.6.3.6, so +2 and -2 in either
/// component are refused by name.
#[test]
fn a_dmvector_outside_its_three_values_is_refused_by_name() {
    let encoded = MotionVector {
        horizontal: 2,
        vertical: 2,
    };
    for (horizontal, vertical) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
        let derived = dual_prime_opposite_vector(
            PictureStructure::TopField,
            true,
            FieldParity::Top,
            encoded,
            MotionVector {
                horizontal,
                vertical,
            },
        );
        assert!(
            refused_as(&derived, "a dmvector outside -1, 0 and +1"),
            "the dmvector ({horizontal}, {vertical}) is refused by name, got {derived:?}"
        );
    }
}

/// Table 7-11 defines m for a top field picture predicting its top field
/// and a bottom field picture predicting its bottom field, the only
/// field each picture holds. The other pairing is refused by name.
#[test]
fn a_field_picture_predicting_the_other_field_is_refused_by_name() {
    for (structure, parity_pred) in [
        (PictureStructure::TopField, FieldParity::Bottom),
        (PictureStructure::BottomField, FieldParity::Top),
    ] {
        let derived = dual_prime_opposite_vector(
            structure,
            true,
            parity_pred,
            MotionVector {
                horizontal: 2,
                vertical: 2,
            },
            MotionVector {
                horizontal: 0,
                vertical: 0,
            },
        );
        assert!(
            refused_as(
                &derived,
                "a dual-prime field distance the Table 7-11 does not define"
            ),
            "{structure:?} predicting the {parity_pred:?} field is refused by name, got {derived:?}"
        );
    }
}

/// Table B.10 codes motion_code from -16 through +16, so 17, -17 and 100
/// are refused by name, 7.6.3.1. With f_code 1 the residual is not
/// read, so these reach the delta unscaled, and 17 is the first value
/// past the table.
#[test]
fn a_motion_code_outside_the_table_is_refused_by_name() {
    for motion_code in [17i32, -17, 100] {
        let decoded = reconstruct_vector(
            1,
            motion_code,
            0,
            0,
            MvFormat::Frame,
            Component::Horizontal,
            PictureStructure::Frame,
        );
        assert!(
            refused_as(&decoded, "a motion_code outside -16 through +16"),
            "a motion_code of {motion_code} is refused by name, got {decoded:?}"
        );
    }
}

/// With f_code 2, r_size is 1 and motion_residual is a 1 bit field, 0 or
/// 1 = f - 1, 7.6.3.1. A residual of 2 or 3 is refused by name. The
/// largest legal residual, 1, with motion_code 1 gives delta
/// (1 - 1) * 2 + 1 + 1 = 2, so an over-strict check is caught.
#[test]
fn a_motion_residual_of_f_or_more_is_refused_by_name() -> Result<(), VideoError> {
    for residual in [2u32, 3] {
        let decoded = reconstruct_vector(
            2,
            1,
            residual,
            0,
            MvFormat::Frame,
            Component::Horizontal,
            PictureStructure::Frame,
        );
        assert!(
            refused_as(&decoded, "a motion_residual outside 0 through f - 1"),
            "a residual of {residual} with f 2 is refused by name, got {decoded:?}"
        );
    }
    let decoded = reconstruct_vector(
        2,
        1,
        1,
        0,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (2, 2), "delta (1 - 1) * 2 + 1 + 1 = 2");
    Ok(())
}

/// 7.6.3.1 keeps PMV in [low : high]. With f_code 2 that is -32
/// through 31, so a predictor of 32 or -33 is refused by name, and the
/// bounds themselves reconstruct: motion_code 0 leaves 31 and -32 as
/// they are.
#[test]
fn a_predictor_outside_low_high_is_refused_by_name() -> Result<(), VideoError> {
    for predictor in [32i32, -33, 1000] {
        let decoded = reconstruct_vector(
            2,
            0,
            0,
            predictor,
            MvFormat::Frame,
            Component::Horizontal,
            PictureStructure::Frame,
        );
        assert!(
            refused_as(&decoded, "a motion vector predictor outside [low : high]"),
            "a predictor of {predictor} with f 2 is refused by name, got {decoded:?}"
        );
    }
    for predictor in [31i32, -32] {
        let decoded = reconstruct_vector(
            2,
            0,
            0,
            predictor,
            MvFormat::Frame,
            Component::Horizontal,
            PictureStructure::Frame,
        )?;
        assert_eq!(
            decoded,
            (predictor, predictor),
            "a predictor at the bound reconstructs"
        );
    }
    Ok(())
}

/// The field vertical component of a frame picture leaves its predictor
/// doubled, and 7.6.3.1 keeps the updated PMV in [low : high], which is
/// 7.6.3.2's half range for the vector. With f_code 1, low -16 and
/// high 15, predictor 0 enters as 0 DIV 2 = 0. motion_code 8 gives
/// vector' 8 and PMV 16, past high, refused by name. motion_code 7
/// gives 7 and 14, and -8 gives -8 and -16, both inside.
#[test]
fn an_updated_predictor_outside_low_high_is_refused_by_name() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        1,
        8,
        0,
        0,
        MvFormat::Field,
        Component::Vertical,
        PictureStructure::Frame,
    );
    assert!(
        refused_as(
            &decoded,
            "an updated motion vector predictor outside [low : high]"
        ),
        "vector' 8 doubles to 16, past high 15, and is refused by name, got {decoded:?}"
    );
    for (motion_code, expected) in [(7i32, (7, 14)), (-8, (-8, -16))] {
        let decoded = reconstruct_vector(
            1,
            motion_code,
            0,
            0,
            MvFormat::Field,
            Component::Vertical,
            PictureStructure::Frame,
        )?;
        assert_eq!(decoded, expected, "motion_code {motion_code} stays inside");
    }
    Ok(())
}

/// A reference buffer shorter than the plane it declares is the caller's
/// fault, refused by its own name at construction rather than later as
/// a vector that reads outside its reference. A 4 by 4 frame needs 16
/// samples and a 4 wide frame of 8 rows split into fields needs 32.
#[test]
fn a_short_reference_buffer_is_refused_by_name() -> Result<(), VideoError> {
    let short = vec![0u8; 15];
    let frame = Plane::frame(&short, 4, 4);
    assert!(
        refused_as(&frame, "a reference buffer shorter than its plane"),
        "15 samples cannot hold a 4 by 4 plane, got {frame:?}"
    );
    let short_field = vec![0u8; 31];
    for parity in [FieldParity::Top, FieldParity::Bottom] {
        let field = Plane::field(&short_field, 4, 8, parity);
        assert!(
            refused_as(&field, "a reference buffer shorter than its plane"),
            "31 samples cannot hold a 4 by 8 frame's {parity:?} field, got {field:?}"
        );
    }
    let exact = vec![0u8; 32];
    Plane::frame(&exact, 4, 8)?;
    Plane::field(&exact, 4, 8, FieldParity::Bottom)?;
    Ok(())
}

/// 7.6.7's combination takes two predictions of one block. Two of
/// different lengths are refused under that name, and an output buffer
/// shorter than the block under its own.
#[test]
fn mismatched_combination_buffers_are_refused_by_name() {
    let mut output = [0u8; 2];
    let differing = combine_predictions(&[1, 2], &[1], &mut output);
    assert!(
        refused_as(&differing, "predictions to combine that differ in length"),
        "two predictions of different lengths, got {differing:?}"
    );
    let mut short = [0u8; 1];
    let small = combine_predictions(&[1, 2], &[3, 4], &mut short);
    assert!(
        refused_as(&small, "a prediction buffer smaller than its block"),
        "an output of 1 for a block of 2, got {small:?}"
    );
}

/// Review of slice 2 pass 2, N-D. The reader serves no field wider than 24
/// bits, so `bits(25)` refuses by name and consumes nothing: the 24 bits
/// read after the refusal are the stream's first three bytes, 1010 1010
/// then sixteen ones, 0xAA_FFFF.
#[test]
fn a_field_wider_than_24_bits_is_refused_by_name() -> Result<(), VideoError> {
    let bytes = [0b1010_1010_u8, 0xFF, 0xFF, 0xFF];
    let mut vlc = Vlc::new(&bytes);
    let wide = vlc.bits(25);
    assert!(
        matches!(
            wide,
            Err(VideoError::Malformed { reason, .. }) if reason == "a field wider than 24 bits"
        ),
        "a 25 bit read is refused by name, got {wide:?}"
    );
    assert_eq!(
        vlc.bits(24)?,
        0xAA_FFFF,
        "the refused read consumed nothing, and 24 bits are accepted"
    );
    Ok(())
}

// Slice 4a of F-242 adds the picture layer of Rec. ITU-T H.262 (02/2000)
// 6.2.3 to 6.2.6, and with it these refusals: a field picture, a slice
// past the picture, a macroblock address past the end of its row, a
// predicted picture and a block truncated before its first code, each by
// name and each leaving the references untouched.

use ocelli_codec::video::mpeg2::motion::ChromaFormat;
use ocelli_codec::video::mpeg2::picture::{
    Frame, Level, QuantMatrices, SequenceParams, decode_picture,
};

/// The sequence parameters of the slice 4a refusals: 4:2:0, progressive,
/// 16 by 16 samples, the default matrices of 6.3.11. The level is High,
/// whose Table 8-8 f_code bounds 1 to 9 horizontal and 1 to 5 vertical in
/// a frame picture are the loosest this slice admits, so a refusal here is
/// the picture layer's and not the level's.
fn slice4a_sequence() -> SequenceParams {
    SequenceParams {
        horizontal_size: 16,
        vertical_size: 16,
        chroma_format: ChromaFormat::Chroma420,
        progressive: true,
        scalable: false,
        level: Level::High,
    }
}

/// The picture header the slice 4a refusals share: a 16 by 16 I picture
/// with its picture coding extension, 4:2:0, a frame picture,
/// frame_pred_frame_dct 1, no concealment motion vectors, and the default
/// quantiser matrices.
fn slice4a_prefix() -> Vec<u8> {
    vec![
        0x00, 0x00, 0x01, 0x00, // picture_start_code, 6.2.3
        0x00, // temporal_reference bits 0 to 7
        0x08, // temporal_reference bits 8 and 9, picture_coding_type 001 (I), vbv_delay bits 0 to 2
        0x00, // vbv_delay bits 3 to 10
        0x00, // vbv_delay bits 11 to 15, extra_bit_picture 0, byte alignment
        0x00, 0x00, 0x01, 0xB5, // extension_start_code, 6.2.3.1
        0x8F, // extension_start_code_identifier 1000, f_code[0][0] 1111
        0xFF, // f_code[0][1] 1111, f_code[1][0] 1111
        0xF3, // f_code[1][1] 1111, intra_dc_precision 00, picture_structure 11
        0xC1, // top_field_first 1, frame_pred_frame_dct 1, concealment_motion_vectors 0, q_scale_type 0, intra_vlc_format 0, alternate_scan 0, repeat_first_field 0, chroma_420_type 1
        0x80, // progressive_frame 1, composite_display_flag 0, byte alignment
    ]
}

/// A picture_structure of 01, a top field picture, handed to the frame
/// picture entry point is refused by name, because decode_field_picture
/// decodes it. A decoder that read the field picture as a frame would
/// decode one field as a whole picture and double every line.
#[test]
fn a_field_picture_through_decode_picture_is_refused_by_name() {
    let picture: Vec<u8> = [
        0x00, 0x00, 0x01, 0x00, // picture_start_code, 6.2.3
        0x00, // temporal_reference bits 0 to 7
        0x08, // temporal_reference bits 8 and 9, picture_coding_type 001 (I), vbv_delay bits 0 to 2
        0x00, // vbv_delay bits 3 to 10
        0x00, // vbv_delay bits 11 to 15, extra_bit_picture 0, byte alignment
        0x00, 0x00, 0x01, 0xB5, // extension_start_code, 6.2.3.1
        0x8F, // extension_start_code_identifier 1000, f_code[0][0] 1111
        0xFF, // f_code[0][1] 1111, f_code[1][0] 1111
        0xF1, // f_code[1][1] 1111, intra_dc_precision 00, picture_structure 01 (top field)
        0xC1, // the flag byte, unread once the structure is refused
        0x80, // progressive_frame 1, composite_display_flag 0, byte alignment
    ]
    .to_vec();
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a field picture, which decode_field_picture decodes"
        ),
        "a field picture is refused by name"
    );
}

/// A slice whose slice_vertical_position names a macroblock row the
/// picture does not hold is refused by name. The picture is one
/// macroblock row tall, so slice_vertical_position 2 names row 1 of 1.
#[test]
fn a_slice_past_the_picture_is_refused_by_name() {
    let mut picture = slice4a_prefix();
    // slice_start_code with slice_vertical_position 2, and nothing after,
    // because the row check reads no slice data.
    picture.extend_from_slice(&[0x00, 0x00, 0x01, 0x02]);
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a slice_vertical_position whose macroblock row lies outside the picture"
        ),
        "a slice_vertical_position outside the picture is refused by name"
    );
}

/// A macroblock address increment that carries the address past the end
/// of its row is refused by name, 6.3.17 with the row rule of a slice.
/// The picture is one macroblock wide, so the increment 2 of Table B.1
/// asks for macroblock 1 of a row that holds only macroblock 0.
#[test]
fn a_macroblock_address_past_the_row_end_is_refused_by_name() {
    let mut picture = slice4a_prefix();
    picture.extend_from_slice(&[
        0x00, 0x00, 0x01, 0x01, // slice_start_code, slice_vertical_position 1
        0x09, // quantiser_scale_code 00001, extra_bit_slice 0, macroblock_address_increment 011 first two bits
        0x80, // macroblock_address_increment last bit 1 (increment 2), byte alignment
    ]);
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a macroblock address past the end of its row"
        ),
        "a macroblock address past the end of its row is refused by name"
    );
}

/// A P picture whose session passes no forward reference has nothing to
/// predict from, 7.6.2.2, and is refused by name. The header parses the
/// P fields the specification puts beside the coding type,
/// full_pel_forward_vector 0 and forward_f_code 111, before the coding
/// extension carries the f_codes the motion vectors decode with.
#[test]
fn a_p_picture_without_a_forward_reference_is_refused_by_name() {
    let picture: Vec<u8> = [
        0x00, 0x00, 0x01, 0x00, // picture_start_code, 6.2.3
        0x00, // temporal_reference bits 0 to 7
        0x10, // temporal_reference bits 8 and 9 (00), picture_coding_type 010 (P), vbv_delay bits 0 to 2
        0x00, // vbv_delay bits 3 to 10
        0x03, // vbv_delay bits 11 to 15 (00000), full_pel_forward_vector 0, forward_f_code first two bits 11
        0x80, // forward_f_code last bit 1 (111), extra_bit_picture 0, byte alignment
        0x00, 0x00, 0x01, 0xB5, // extension_start_code, 6.2.3.1
        0x81, // extension_start_code_identifier 1000, f_code[0][0] 0001
        0x1F, // f_code[0][1] 0001, f_code[1][0] 1111
        0xF3, // f_code[1][1] 1111, intra_dc_precision 00, picture_structure 11
        0xC1, // top_field_first 1, frame_pred_frame_dct 1, concealment_motion_vectors 0, q_scale_type 0, intra_vlc_format 0, alternate_scan 0, repeat_first_field 0, chroma_420_type 1
        0x80, // progressive_frame 1, composite_display_flag 0, byte alignment
    ]
    .to_vec();
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a P picture without a forward reference, which 7.6.2.2's frame prediction reads"
        ),
        "a P picture without a forward reference is refused by name"
    );
}

/// A slice whose bytes end before block 0's dct_dc_size code is a stream
/// truncated inside a syntax element, refused as Truncated and never read
/// as the end of the slice's macroblocks.
#[test]
fn a_truncated_block_is_refused_by_name() {
    let mut picture = slice4a_prefix();
    picture.extend_from_slice(&[
        0x00, 0x00, 0x01, 0x01, // slice_start_code, slice_vertical_position 1
        0x0B, // quantiser_scale_code 00001, extra_bit_slice 0, macroblock_address_increment 1, macroblock_type 1 (intra)
             // The bytes end here, before block 0's dct_dc_size_luminance code.
    ]);
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Truncated { structure, .. }) if structure == "MPEG-2 video"
        ),
        "a block truncated before its first code is refused, not taken as the end of the slice"
    );
}

/// A slice whose header is followed at once by the next start code holds
/// no macroblock, which 6.1.2 forbids and 6.2.4's do-while cannot
/// express, so it is refused by name rather than read as an empty row.
#[test]
fn an_empty_slice_is_refused_by_name() {
    let mut picture = slice4a_prefix();
    picture.extend_from_slice(&[
        0x00, 0x00, 0x01, 0x01, // slice_start_code, slice_vertical_position 1
        0x08, // quantiser_scale_code 00001, extra_bit_slice 0, zero stuffing 00
        0x00, 0x00, 0x01, 0xB7, // sequence_end_code, no macroblock before it
    ]);
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a slice with no macroblock, which 6.1.2 forbids"
        ),
        "an empty slice is refused by name"
    );
}

/// 6.3.10: frame_pred_frame_dct shall be one when progressive_sequence
/// is one. A picture that sets it to zero in a progressive sequence is
/// refused by name before any slice is read.
#[test]
fn field_dct_in_a_progressive_sequence_is_refused_by_name() {
    let mut picture = slice4a_prefix();
    // The flag byte at index 15 with frame_pred_frame_dct cleared.
    if let Some(byte) = picture.get_mut(15) {
        *byte &= !0b0100_0000;
    }
    picture.extend_from_slice(&[0x00, 0x00, 0x01, 0x01, 0x0B]);
    assert!(
        matches!(
            decode_picture(&picture, &slice4a_sequence(), &mut QuantMatrices::defaults(), None, None),
            Err(VideoError::Malformed { reason, .. })
                if reason == "a frame_pred_frame_dct of zero in a progressive sequence, which shall be one"
        ),
        "frame_pred_frame_dct 0 in a progressive sequence is refused by name"
    );
}

// Review pass 1 of slice 4a adds the refusals of the picture's structure:
// a picture with no slice, slices out of 6.1.2's order, overlapping or
// leaving a macroblock outside every slice, a non zero byte where only
// stuffing may stand, the quantiser matrix entries 6.3.11 forbids or
// reserves, the load flags and f_codes that 6.3.10 and 6.3.11 fix, and a
// coded size outside 6.3.3's 14 bits or Table 8-11's bound.

/// The 16 by 16 refusal sequence at another coded size.
fn sized(horizontal_size: u32, vertical_size: u32) -> SequenceParams {
    SequenceParams {
        horizontal_size,
        vertical_size,
        ..slice4a_sequence()
    }
}

/// A slice of one DC alone macroblock, as bits after slice_start_code with
/// `vertical_position`: quantiser_scale_code 00001, extra_bit_slice 0,
/// increment '1', macroblock_type '1', four luminance blocks '100' '10'
/// and two chrominance blocks '00' '10'.
fn dc_slice(vertical_position: u8) -> Vec<u8> {
    [
        [0x00, 0x00, 0x01, vertical_position].as_slice(),
        &packed("00001 0 1 1 100 10 100 10 100 10 100 10 00 10 00 10"),
    ]
    .concat()
}

/// sequence_end_code, 6.2.1.
const END: [u8; 4] = [0x00, 0x00, 0x01, 0xB7];

/// True when `result` is a Truncated refusal of the MPEG-2 decoder.
fn truncated<T>(result: &Result<T, VideoError>) -> bool {
    matches!(result, Err(VideoError::Truncated { structure }) if *structure == "MPEG-2 video")
}

/// 6.2.3.7's picture_data is do { slice() } while a slice start code
/// follows, so a picture holds at least one slice. A picture header and
/// coding extension followed at once by the next picture, or by user data
/// and the sequence end, is refused by name rather than returned as a
/// zeroed frame.
#[test]
fn a_picture_with_no_slice_is_refused_by_name() {
    let reason = "a picture with no slice, which 6.2.3.7's picture_data forbids";
    let next_picture: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &[0x00, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00],
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &next_picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            reason
        ),
        "a picture followed by the next picture is refused by name"
    );
    let user_data_then_end: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &[0x00, 0x00, 0x01, 0xB2, 0x41],
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &user_data_then_end,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            reason
        ),
        "user data and the sequence end with no slice between are refused by name"
    );
    assert!(
        truncated(&decode_picture(
            &slice4a_prefix(),
            &slice4a_sequence(),
            &mut QuantMatrices::defaults(),
            None,
            None
        )),
        "a picture whose bytes end after its coding extension is truncated"
    );
}

/// 6.1.2: slices shall not overlap. On a 32 by 16 picture the first slice
/// codes macroblocks 0 and 1, and a second slice in the same row opens
/// with increment 2, Table B.1 '011', which addresses macroblock 1 again.
#[test]
fn an_overlapping_slice_is_refused_by_name() {
    let picture: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &packed(
            "00001 0 1 1 100 10 100 10 100 10 100 10 00 10 00 10 \
             1 1 100 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &[0x00, 0x00, 0x01, 0x01],
        &packed("00001 0 011 1 100 10 100 10 100 10 100 10 00 10 00 10"),
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sized(32, 16),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a slice that overlaps the previous slice, which 6.1.2 forbids"
        ),
        "an overlapping slice is refused by name"
    );
}

/// 6.1.2: slices occur in raster order from the upper left. On a 16 by 32
/// picture, slices for rows 0 and 1 and then row 0 again go backwards.
#[test]
fn a_slice_out_of_raster_order_is_refused_by_name() {
    let picture: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &dc_slice(1),
        &dc_slice(2),
        &dc_slice(1),
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sized(16, 32),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a slice that starts before the previous slice, against 6.1.2's raster order"
        ),
        "a slice that goes backwards is refused by name"
    );
}

/// 6.1.2.2, the restricted slice structure that Table 8-5 requires of the
/// Main profile: every macroblock in the picture shall be enclosed in a
/// slice. A gap between slices, rows 0 and 2 of a 16 by 48 picture, and a
/// picture whose slices stop at row 0 of 2 before the sequence end, are
/// each refused by name. The same picture with no following start code
/// ran out of bytes, so it is Truncated.
#[test]
fn a_macroblock_outside_every_slice_is_refused_by_name() {
    let reason =
        "a macroblock that no slice encloses, which 6.1.2.2's restricted slice structure forbids";
    let gap: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &dc_slice(1),
        &dc_slice(3),
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &gap,
                &sized(16, 48),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            reason
        ),
        "a row between two slices is refused by name"
    );
    let short: Vec<u8> = [slice4a_prefix().as_slice(), &dc_slice(1), &END].concat();
    assert!(
        refused_as(
            &decode_picture(
                &short,
                &sized(16, 32),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            reason
        ),
        "a row after the last slice is refused by name"
    );
    let cut: Vec<u8> = [slice4a_prefix().as_slice(), &dc_slice(1)].concat();
    assert!(
        truncated(&decode_picture(
            &cut,
            &sized(16, 32),
            &mut QuantMatrices::defaults(),
            None,
            None
        )),
        "a picture whose bytes end at a macroblock boundary short of the last row is truncated"
    );
}

/// 5.2.3: only zero bytes may stand before a start code. A byte of 07
/// between the picture header and the coding extension is no stuffing.
#[test]
fn a_non_zero_byte_before_a_start_code_is_refused_by_name() {
    let prefix = slice4a_prefix();
    let picture: Vec<u8> = [
        prefix.get(..8).unwrap_or_default(),
        &[0x07],
        prefix.get(8..).unwrap_or_default(),
        &dc_slice(1),
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a non zero byte where next_start_code() permits only zero stuffing"
        ),
        "a non zero byte before a start code is refused by name"
    );
}

/// A quant_matrix_extension, 6.2.3.2, that loads `intra` and `non_intra`
/// when given, as bytes from its extension_start_code, with
/// load_chroma_intra_quantiser_matrix and
/// load_chroma_non_intra_quantiser_matrix 0.
fn matrix_extension(intra: Option<&[u8; 64]>, non_intra: Option<&[u8; 64]>) -> Vec<u8> {
    let mut bits = String::from("0011");
    for download in [intra, non_intra] {
        match download {
            Some(entries) => {
                bits.push_str(" 1");
                for entry in entries {
                    bits.push_str(&format!(" {entry:08b}"));
                }
            }
            None => bits.push_str(" 0"),
        }
    }
    bits.push_str(" 0 0");
    [[0x00, 0x00, 0x01, 0xB5].as_slice(), &packed(&bits)].concat()
}

/// 6.3.11: for every matrix the value zero is forbidden, and the first
/// value of an intra matrix shall be 8, values 1 to 7 and 9 to 255 being
/// reserved. Each is refused by name in a quant matrix extension and in a
/// sequence header's download alike.
#[test]
fn forbidden_quantiser_matrix_entries_are_refused_by_name() {
    let zero_reason = "a quantiser matrix entry of zero, which 6.3.11 forbids";
    let first_reason =
        "an intra quantiser matrix whose first entry is not 8, which 6.3.11 reserves";
    let mut zero = [16u8; 64];
    if let Some(entry) = zero.get_mut(37) {
        *entry = 0;
    }
    let mut nine = [16u8; 64];
    if let Some(entry) = nine.get_mut(0) {
        *entry = 9;
    }
    let in_picture = |extension: Vec<u8>| -> Vec<u8> {
        [slice4a_prefix().as_slice(), &extension, &dc_slice(1), &END].concat()
    };
    assert!(
        refused_as(
            &decode_picture(
                &in_picture(matrix_extension(None, Some(&zero))),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            zero_reason
        ),
        "a zero non intra entry in a quant matrix extension is refused by name"
    );
    assert!(
        refused_as(
            &decode_picture(
                &in_picture(matrix_extension(Some(&nine), None)),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            first_reason
        ),
        "an intra matrix opening with 9 in a quant matrix extension is refused by name"
    );
    assert!(
        refused_as(
            &QuantMatrices::from_sequence_header(None, Some(&zero)),
            zero_reason
        ),
        "a zero entry in a sequence header download is refused by name"
    );
    assert!(
        refused_as(
            &QuantMatrices::from_sequence_header(Some(&nine), None),
            first_reason
        ),
        "a sequence header intra matrix opening with 9 is refused by name"
    );
    // A non intra matrix may open with any value but zero, so 9 there is
    // accepted.
    assert!(
        QuantMatrices::from_sequence_header(None, Some(&nine)).is_ok(),
        "the first entry rule is the intra matrix's alone"
    );
}

/// 6.3.11: a matrix downloaded by a picture replaces the previous values
/// only when the picture decodes. A picture whose quant matrix extension
/// downloads a valid intra matrix and whose slice is then truncated is
/// refused, and the caller's matrices are left as they were.
#[test]
fn a_refused_picture_leaves_the_matrices_unchanged() {
    let mut download = [32u8; 64];
    if let Some(entry) = download.get_mut(0) {
        *entry = 8;
    }
    let picture: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &matrix_extension(Some(&download), None),
        &[0x00, 0x00, 0x01, 0x01, 0x0B],
    ]
    .concat();
    let mut matrices = QuantMatrices::defaults();
    assert!(
        truncated(&decode_picture(
            &picture,
            &slice4a_sequence(),
            &mut matrices,
            None,
            None
        )),
        "the slice ends before block 0's first code"
    );
    assert_eq!(
        matrices,
        QuantMatrices::defaults(),
        "a refused picture writes no matrix back"
    );
}

/// 6.3.11: under 4:2:0, load_chroma_intra_quantiser_matrix and
/// load_chroma_non_intra_quantiser_matrix shall take the value 0. Each
/// set to 1 is refused by name before any matrix is read.
#[test]
fn a_chroma_matrix_load_under_4_2_0_is_refused_by_name() {
    for (bits, reason) in [
        (
            "0011 0 0 1 0000",
            "a load_chroma_intra_quantiser_matrix of one under 4:2:0, which 6.3.11 forbids",
        ),
        (
            "0011 0 0 0 1 000",
            "a load_chroma_non_intra_quantiser_matrix of one under 4:2:0, which 6.3.11 forbids",
        ),
    ] {
        let picture: Vec<u8> = [
            slice4a_prefix().as_slice(),
            &[0x00, 0x00, 0x01, 0xB5],
            &packed(bits),
            &[0x10],
            &dc_slice(1),
            &END,
        ]
        .concat();
        assert!(
            refused_as(
                &decode_picture(
                    &picture,
                    &slice4a_sequence(),
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                reason
            ),
            "{reason}"
        );
    }
}

/// 6.3.10: in an I picture f_code[1][t] shall be 15, and without
/// concealment motion vectors f_code[0][t] shall be 15 as well. The
/// prefix's extension byte 12 carries the identifier and f_code[0][0],
/// and byte 14 carries f_code[1][1] in its high four bits.
#[test]
fn an_unused_f_code_other_than_15_is_refused_by_name() {
    let mut forward = slice4a_prefix();
    if let Some(byte) = forward.get_mut(12) {
        // identifier 1000, f_code[0][0] 0001
        *byte = 0x81;
    }
    let forward: Vec<u8> = [forward.as_slice(), &dc_slice(1), &END].concat();
    assert!(
        refused_as(
            &decode_picture(
                &forward,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a forward f_code other than 15 in an I picture without concealment motion vectors, which 6.3.10 forbids"
        ),
        "a forward f_code of 1 without concealment vectors is refused by name"
    );
    let mut backward = slice4a_prefix();
    if let Some(byte) = backward.get_mut(14) {
        // f_code[1][1] 0001, intra_dc_precision 00, picture_structure 11
        *byte = 0x13;
    }
    let backward: Vec<u8> = [backward.as_slice(), &dc_slice(1), &END].concat();
    assert!(
        refused_as(
            &decode_picture(
                &backward,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a backward f_code other than 15 in an I picture, which 6.3.10 forbids"
        ),
        "a backward f_code of 1 in an I picture is refused by name"
    );
}

/// 6.3.3: horizontal_size and vertical_size are 14 bit values, and Table
/// 8-11, printed p. 114, bounds the Main profile at High level at 1920
/// samples per line and 1088 lines per frame. Each excess is refused by
/// name before any frame is allocated, so u32::MAX samples wide is refused
/// as cheaply as 1921.
#[test]
fn a_coded_size_outside_the_bounds_is_refused_by_name() {
    let picture: Vec<u8> = [slice4a_prefix().as_slice(), &dc_slice(1), &END].concat();
    for (sequence, reason) in [
        (
            sized(0x4000, 16),
            "a horizontal_size above the 14 bits of 6.3.3",
        ),
        (
            sized(u32::MAX, 16),
            "a horizontal_size above the 14 bits of 6.3.3",
        ),
        (
            sized(16, 0x4000),
            "a vertical_size above the 14 bits of 6.3.3",
        ),
        (
            sized(1921, 16),
            "a horizontal_size above the 1920 samples per line of Table 8-11's Main profile at High level",
        ),
        (
            sized(16, 1089),
            "a vertical_size above the 1088 lines per frame of Table 8-11's Main profile at High level",
        ),
    ] {
        assert!(
            refused_as(
                &decode_picture(
                    &picture,
                    &sequence,
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                reason
            ),
            "{reason}"
        );
    }
}

/// The far edge of Table 8-11's bound passes: 1920 samples per line and
/// 1088 lines per frame, progressive and interlaced, reach the slice
/// parse, where this picture with no slice is refused for that reason and
/// not for its size. One sample or line more is refused for its size.
#[test]
fn the_main_profile_high_level_bound_itself_is_accepted() {
    let picture: Vec<u8> = [slice4a_prefix().as_slice(), &END].concat();
    for progressive in [true, false] {
        let sequence = SequenceParams {
            progressive,
            ..sized(1920, 1088)
        };
        assert!(
            refused_as(
                &decode_picture(
                    &picture,
                    &sequence,
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                "a picture with no slice, which 6.2.3.7's picture_data forbids"
            ),
            "1920 by 1088, progressive {progressive}, passes the size checks"
        );
        for (wide, tall) in [(1921, 1088), (1920, 1089)] {
            let sequence = SequenceParams {
                progressive,
                ..sized(wide, tall)
            };
            assert!(
                matches!(
                    decode_picture(&picture, &sequence, &mut QuantMatrices::defaults(), None, None),
                    Err(VideoError::Malformed { reason, .. }) if reason.contains("Table 8-11")
                ),
                "{wide} by {tall}, progressive {progressive}, is refused by Table 8-11"
            );
        }
    }
}

/// 6.2.2's grammar allows after picture_data() only a picture start
/// code, a group start code, a sequence header code or the sequence end
/// code, so user data after a picture's slices is refused by name, even
/// when every macroblock is covered.
#[test]
fn user_data_after_the_slices_is_refused_by_name() {
    let picture: Vec<u8> = [
        slice4a_prefix().as_slice(),
        &dc_slice(1),
        &[0x00, 0x00, 0x01, 0xB2, 0x41],
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "user data after the picture's slices, which 6.2.2's grammar does not allow"
        ),
        "user data after the slices is refused by name"
    );
}

// ---------------------------------------------------------------------------
// Slice 4b1: P frame pictures with frame-based forward prediction.
// ---------------------------------------------------------------------------

/// The picture header and coding extension of a 16 by 16 P frame picture
/// with the forward and backward f_codes given and otherwise the switches
/// of `slice4a_prefix`: 4:2:0, a frame picture, no concealment motion
/// vectors, and the default quantiser matrices.
fn p_picture_prefix(
    forward_horizontal: u32,
    forward_vertical: u32,
    backward_horizontal: u32,
    backward_vertical: u32,
    frame_pred_frame_dct: bool,
) -> Vec<u8> {
    let bit = |flag: bool| if flag { "1" } else { "0" };
    let fpfd = bit(frame_pred_frame_dct);
    let fields = format!(
        "1000 {forward_horizontal:04b} {forward_vertical:04b} {backward_horizontal:04b} {backward_vertical:04b} 00 11 1 {fpfd} 0 0 0 0 0 {fpfd} {fpfd} 0"
    );
    [
        &[0x00, 0x00, 0x01, 0x00, 0x00, 0x10, 0x00, 0x03, 0x80][..],
        &[0x00, 0x00, 0x01, 0xB5],
        &packed(&fields),
    ]
    .concat()
}

/// A 16 by 16 reference frame, uniform `value`, for the refusals that
/// must pass the forward reference check to reach the macroblock layer.
fn uniform_reference(value: u8) -> Frame {
    Frame {
        width: 16,
        height: 16,
        y: vec![value; 256],
        cb: vec![value; 64],
        cr: vec![value; 64],
    }
}

/// The picture header and coding extension of a 16 by 16 B frame
/// picture, 6.2.3 and 6.2.3.1, with the f_codes given and otherwise the
/// switches of `p_picture_prefix`. The header is temporal_reference 0,
/// picture_coding_type 011, vbv_delay 0, full_pel_forward_vector 0,
/// forward_f_code 111, full_pel_backward_vector 0, backward_f_code 111,
/// extra_bit_picture 0 and two zero bits.
fn b_picture_prefix(f_code: [[u32; 2]; 2], frame_pred_frame_dct: bool) -> Vec<u8> {
    let bit = |flag: bool| if flag { "1" } else { "0" };
    let fpfd = bit(frame_pred_frame_dct);
    let [[f00, f01], [f10, f11]] = f_code;
    let fields = format!(
        "1000 {f00:04b} {f01:04b} {f10:04b} {f11:04b} 00 11 1 {fpfd} 0 0 0 0 0 {fpfd} {fpfd} 0"
    );
    [
        &[0x00, 0x00, 0x01, 0x00, 0x00, 0x18, 0x00, 0x03, 0xB8][..],
        &[0x00, 0x00, 0x01, 0xB5],
        &packed(&fields),
    ]
    .concat()
}

/// A 16 by 32 frame, uniform `value`, the shape of an interlaced 16 by 16
/// sequence, whose mb_height is 2 * ((16 + 31) / 32) = 2 by 6.3.3.
fn interlaced_reference(value: u8) -> Frame {
    Frame {
        width: 16,
        height: 32,
        y: vec![value; 512],
        cb: vec![value; 128],
        cr: vec![value; 128],
    }
}

/// 7.6.2.2: a B picture predicts from the two most recently
/// reconstructed reference frames, so it needs at least the more recent,
/// the backward reference, and one without it is refused by name before
/// any slice, with or without a forward reference. A decoder that read
/// the B picture from the forward reference alone would show a P
/// prediction where the stream codes a bidirectional one.
#[test]
fn a_b_picture_without_a_backward_reference_is_refused_by_name() {
    const REASON: &str = "a B picture without a backward reference, which 7.6.2.2's prediction from the two most recent reference frames reads";
    let picture = b_picture_prefix([[1, 1], [1, 1]], true);
    let forward = uniform_reference(128);
    for forward in [None, Some(&forward)] {
        assert!(
            refused_as(
                &decode_picture(
                    &picture,
                    &slice4a_sequence(),
                    &mut QuantMatrices::defaults(),
                    forward,
                    None
                ),
                REASON,
            ),
            "a B picture without a backward reference is refused by name"
        );
    }
}

/// A B picture may lack the earlier reference, as at the start of a
/// closed group of pictures, but a macroblock that then predicts forward
/// is refused by name, 7.6.2. Here macroblock 0 is Fwd, Not Coded, Table
/// B.4's '0010', with the zero vector. A decoder that read the backward
/// reference in its place would show the wrong picture's samples.
#[test]
fn a_forward_b_prediction_without_a_forward_reference_is_refused_by_name() {
    let picture: Vec<u8> = [
        b_picture_prefix([[1, 1], [1, 1]], true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '0010' (Fwd, Not Coded), motion codes '1' '1'.
        &packed("00001 0 1 0010 1 1"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                Some(&uniform_reference(128))
            ),
            "a forward prediction without a forward reference, which 7.6.2 reads",
        ),
        "a forward B prediction without a forward reference is refused by name"
    );
}

/// A backward reference of another shape than the picture is refused by
/// name, as a forward one is. Here the picture is 16 by 16 and the
/// backward reference 32 by 16.
#[test]
fn a_backward_reference_of_another_size_is_refused_by_name() {
    let wide = Frame {
        width: 32,
        height: 16,
        y: vec![128; 512],
        cb: vec![128; 128],
        cr: vec![128; 128],
    };
    assert!(
        refused_as(
            &decode_picture(
                &b_picture_prefix([[1, 1], [1, 1]], true),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                Some(&uniform_reference(128)),
                Some(&wide)
            ),
            "a backward reference whose dimensions differ from the picture's",
        ),
        "a backward reference of another size is refused by name"
    );
}

/// 6.3.17: in a B picture there shall be no skipped macroblock
/// immediately after a macroblock whose macroblock_intra is one, because
/// 7.6.6.4 takes a skipped B macroblock's directions from the previous
/// macroblock and an intra one has none. Here a 48 by 16 B picture codes
/// an intra macroblock and then increment '011', 2, which would skip
/// macroblock 1. A decoder that defaulted the directions would invent a
/// prediction the stream never coded.
#[test]
fn a_skipped_b_macroblock_after_an_intra_one_is_refused_by_name() {
    let mut sequence = slice4a_sequence();
    sequence.horizontal_size = 48;
    let reference = Frame {
        width: 48,
        height: 16,
        y: vec![128; 768],
        cb: vec![128; 192],
        cr: vec![128; 192],
    };
    let picture: Vec<u8> = [
        b_picture_prefix([[1, 1], [1, 1]], true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0. Macroblock 0:
        // increment '1', macroblock_type '00011' (Intra), each block its
        // DC size 0, '100' or '00', and End of Block '10'. Then increment
        // '011' and macroblock_type '0010' (Fwd, Not Coded), '1' '1'.
        &packed("00001 0 1 00011 100 10 100 10 100 10 100 10 00 10 00 10 011 0010 1 1"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sequence,
                &mut QuantMatrices::defaults(),
                Some(&reference),
                Some(&reference)
            ),
            "a skipped macroblock after an intra macroblock in a B picture, which 6.3.17 forbids",
        ),
        "a skipped B macroblock after an intra macroblock is refused by name"
    );
}

/// 7.6.1: dual prime shall only be used in P-pictures. A B macroblock of
/// an interlaced frame picture, Fwd, Not Coded '0010', whose
/// frame_motion_type is '11', Dual-Prime of Table 6-17, is refused by
/// name before any vector is read. A decoder that formed the dual-prime
/// prediction would average fields of a reference no dual-prime vector
/// may span, 7.6.1's B-pictures between.
#[test]
fn dual_prime_in_a_b_picture_is_refused_by_name() {
    let mut sequence = slice4a_sequence();
    sequence.progressive = false;
    let picture: Vec<u8> = [
        b_picture_prefix([[1, 1], [1, 1]], false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '0010' (Fwd, Not Coded), frame_motion_type '11',
        // then the vector bits a dual-prime macroblock would carry.
        &packed("00001 0 1 0010 11 1 0 1 0"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sequence,
                &mut QuantMatrices::defaults(),
                Some(&interlaced_reference(128)),
                Some(&interlaced_reference(128))
            ),
            "dual prime prediction in a B picture, which 7.6.1 allows only in P pictures",
        ),
        "dual prime in a B picture is refused by name"
    );
}

/// 6.3.10: a P picture keeps its backward f_codes at 15, because it codes
/// no backward vectors. A decoder that read a smaller backward f_code
/// would accept B-style syntax in the P picture's macroblocks.
#[test]
fn a_p_backward_f_code_other_than_15_is_refused_by_name() {
    let picture = p_picture_prefix(1, 1, 1, 1, true);
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a backward f_code other than 15 in a P picture, which 6.3.10 forbids",
        ),
        "a P backward f_code other than 15 is refused by name"
    );
}

/// frame_motion_type 00 is reserved, Table 6-17, and refused by its own
/// name. frame_pred_frame_dct 0 needs a non-progressive sequence, 6.3.10.
/// A decoder that read the reserved code as any prediction type would
/// read every later field of the macroblock with the wrong syntax.
#[test]
fn a_reserved_frame_motion_type_is_refused_by_name() {
    let mut sequence = slice4a_sequence();
    sequence.progressive = false;
    let picture: Vec<u8> = [
        p_picture_prefix(1, 1, 15, 15, false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '001' (MC, Not Coded), frame_motion_type '00'.
        &packed("00001 0 1 001 00"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sequence,
                &mut QuantMatrices::defaults(),
                Some(&interlaced_reference(128)),
                None
            ),
            "a reserved frame_motion_type of 00",
        ),
        "frame_motion_type 00 in a P frame picture is refused by name"
    );
}

/// 7.6.3.8 for a field vector: the vector reads its selected reference
/// field, whose rows are field rows, and a read above field row 0 is
/// outside the reference. Here an interlaced P macroblock, MC, Not Coded
/// '001', frame_motion_type '01' (Field-based), selects the bottom field
/// with '1' and codes horizontal '1' = 0 and vertical '011' = -1, a half
/// field row up, whose upper tap at field row 0 is field row -1. A
/// decoder that read the frame row above, or clamped, would predict from
/// samples the stream never coded.
#[test]
fn a_field_vector_outside_its_reference_is_refused_by_name() {
    let mut sequence = slice4a_sequence();
    sequence.progressive = false;
    let picture: Vec<u8> = [
        p_picture_prefix(1, 1, 15, 15, false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '001', frame_motion_type '01', then
        // motion_vertical_field_select[0][0] '1', horizontal '1',
        // vertical '011', motion_vertical_field_select[1][0] '0',
        // horizontal '1', vertical '1'.
        &packed("00001 0 1 001 01 1 1 011 0 1 1"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &sequence,
                &mut QuantMatrices::defaults(),
                Some(&interlaced_reference(128)),
                None
            ),
            "a vector reads outside its reference",
        ),
        "a field vector outside its reference is refused by name"
    );
}

/// 7.6.3.8: a reconstructed vector shall not refer to samples outside
/// the boundary of the coded reference. On a 16 by 16 reference the
/// vertical vector +1 is a half sample, whose lower tap at row 15 is row
/// 16, outside the reference. A decoder that edge-extended instead of
/// refusing would predict rows 0 to 15 and hide the leak.
#[test]
fn a_p_vector_outside_its_reference_is_refused_by_name() {
    let picture: Vec<u8> = [
        p_picture_prefix(1, 1, 15, 15, true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '001' (MC, Not Coded), horizontal motion_code
        // '1' = 0, vertical motion_code '010' = +1.
        &packed("00001 0 1 001 1 010"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                Some(&uniform_reference(200)),
                None
            ),
            "a vector reads outside its reference",
        ),
        "a vector outside its reference is refused by name"
    );
}

/// Table B.9's NOTE: the coded_block_pattern entry for cbp 0,
/// '0000 0000 1', shall not be used with the 4:2:0 chrominance
/// structure. A No MC, Coded macroblock, Table B.3's '01', that codes it
/// is refused by name. A decoder that accepted it would read the
/// following bits as the next macroblock's.
#[test]
fn a_coded_block_pattern_of_zero_is_refused_by_name() {
    let picture: Vec<u8> = [
        p_picture_prefix(1, 1, 15, 15, true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '01' (No MC, Coded), coded_block_pattern
        // '000000001' = 0.
        &packed("00001 0 1 01 000000001"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                Some(&uniform_reference(128)),
                None
            ),
            "a coded_block_pattern of zero, which Table B.9 forbids under 4:2:0",
        ),
        "a coded_block_pattern of zero is refused by name"
    );
}

/// 7.6.2.2's reference is a reconstructed frame of the same sequence, so
/// a forward reference of another size is refused by name before any
/// prediction reads it. Here the picture is 16 by 16 and the reference
/// 32 by 16. A decoder that read it would place its predictions on the
/// reference's own stride and copy the wrong samples.
#[test]
fn a_forward_reference_of_another_size_is_refused_by_name() {
    let picture = p_picture_prefix(1, 1, 15, 15, true);
    let wide = Frame {
        width: 32,
        height: 16,
        y: vec![128; 512],
        cb: vec![128; 128],
        cr: vec![128; 128],
    };
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                Some(&wide),
                None
            ),
            "a forward reference whose dimensions differ from the picture's",
        ),
        "a forward reference of another size is refused by name"
    );
}

/// Table 8-8, printed p. 112: in a frame picture f_code[s][1], the
/// vertical f_code, is 1 to 5 at the High level, the level of
/// `slice4a_sequence`, whose bounds Table 8-8 keeps the loosest of the
/// four levels this slice admits. 6 to 9 are refused by name, the bound
/// checked before any reference is read, and 15 stays accepted as
/// 6.3.10's "not used". A decoder that took 6 would reconstruct vertical
/// vectors outside Table 8-8's [-128 : 127.5]. The bound holds in an I
/// picture too, whose concealment vectors use the forward f_codes,
/// 6.3.10.
#[test]
fn a_vertical_f_code_above_5_is_refused_by_name() {
    const REASON: &str =
        "a vertical f_code above 5 in a frame picture at the High level, which Table 8-8 forbids";
    // An I picture header, 6.2.3: picture_coding_type 001, then the
    // coding extension, 6.2.3.1: identifier 1000, f_code[0][0] 0001,
    // f_code[0][1] 0110 = 6, both backward f_codes 1111, intra_dc_precision
    // 00, picture_structure 11, top_field_first 1, frame_pred_frame_dct 1,
    // concealment_motion_vectors 1, q_scale_type, intra_vlc_format,
    // alternate_scan and repeat_first_field 0, chroma_420_type 1,
    // progressive_frame 1 and composite_display_flag 0.
    let concealment_i: Vec<u8> = [
        &[0x00, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00][..],
        &[0x00, 0x00, 0x01, 0xB5],
        &packed("1000 0001 0110 1111 1111 00 11 1 1 1 0 0 0 0 1 1 0"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &concealment_i,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            REASON,
        ),
        "a vertical f_code of 6 in an I picture with concealment vectors is refused by name"
    );
    for vertical in [6, 9] {
        let picture = p_picture_prefix(1, vertical, 15, 15, true);
        assert!(
            refused_as(
                &decode_picture(
                    &picture,
                    &slice4a_sequence(),
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                REASON,
            ),
            "a vertical f_code of {vertical} is refused by name"
        );
    }
    // Every f_code[s][1] is bound, the backward vertical of a B picture
    // included.
    assert!(
        refused_as(
            &decode_picture(
                &b_picture_prefix([[1, 1], [1, 6]], true),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            REASON,
        ),
        "a backward vertical f_code of 6 in a B picture is refused by name"
    );
    // f_code 5, the bound itself, passes to the next check, the missing
    // forward reference.
    assert!(
        refused_as(
            &decode_picture(
                &p_picture_prefix(9, 5, 15, 15, true),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None
            ),
            "a P picture without a forward reference, which 7.6.2.2's frame prediction reads",
        ),
        "a horizontal f_code of 9 and a vertical f_code of 5 are accepted"
    );
}

/// 6.3.10 and Table 7-8: f_code 15 marks a direction whose vectors are
/// not used, so a vector that arrives under it contradicts the picture
/// coding extension and is refused by name where it is read. Here a B
/// picture's backward f_codes are 15 and its macroblock is Bwd, Not
/// Coded '010', which codes a backward vector. A decoder that read the
/// vector with r_size 14 would consume bits the stream never meant as a
/// residual.
#[test]
fn a_vector_under_f_code_15_is_refused_by_name() {
    let picture: Vec<u8> = [
        b_picture_prefix([[1, 1], [15, 15]], true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01], // slice_start_code, slice_vertical_position 1
        // quantiser_scale_code 00001, extra_bit_slice 0, increment '1',
        // macroblock_type '010' (Bwd, Not Coded), motion codes '1' '1'.
        &packed("00001 0 1 010 1 1"),
    ]
    .concat();
    assert!(
        refused_as(
            &decode_picture(
                &picture,
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                Some(&uniform_reference(128))
            ),
            "an f_code of 15 where a motion vector is coded",
        ),
        "a vector under f_code 15 is refused by name"
    );
}

// ---------------------------------------------------------------------------
// Slice 5: field picture refusals.
// ---------------------------------------------------------------------------

use ocelli_codec::video::mpeg2::picture::{FieldOutcome, FirstField, decode_field_picture};

/// An interlaced 4:2:0 sequence `width` by 32 samples: a frame of
/// 2 * ((32 + 31) / 32) = 2 macroblock rows and a field of one, 6.3.3.
fn field_sequence(width: u32) -> SequenceParams {
    SequenceParams {
        horizontal_size: width,
        vertical_size: 32,
        chroma_format: ChromaFormat::Chroma420,
        progressive: false,
        scalable: false,
        // The High level, whose Table 8-8 field picture bound of 4 is the
        // loosest this slice admits, so a refusal here is the picture
        // layer's and not the level's.
        level: Level::High,
    }
}

/// A field picture's header and coding extension, 6.2.3 and 6.2.3.1.
/// `header` is the picture header after its start code, the I, P or B
/// bytes of the prefixes above. The extension is identifier 1000, the
/// f_codes, intra_dc_precision 00, picture_structure `structure` (01 top,
/// 10 bottom, Table 6-14), top_field_first 0, frame_pred_frame_dct as
/// given, concealment_motion_vectors, q_scale_type, intra_vlc_format,
/// alternate_scan and repeat_first_field 0, chroma_420_type 0,
/// progressive_frame 0 and composite_display_flag 0.
fn field_prefix(
    header: &[u8],
    f_code: [[u32; 2]; 2],
    structure: &str,
    frame_pred_frame_dct: bool,
) -> Vec<u8> {
    let [[f00, f01], [f10, f11]] = f_code;
    let fpfd = if frame_pred_frame_dct { "1" } else { "0" };
    let fields = format!(
        "1000 {f00:04b} {f01:04b} {f10:04b} {f11:04b} 00 {structure} 0 {fpfd} 0 0 0 0 0 0 0 0"
    );
    [
        &[0x00, 0x00, 0x01, 0x00][..],
        header,
        &[0x00, 0x00, 0x01, 0xB5],
        &packed(&fields),
    ]
    .concat()
}

/// The I picture header after its start code: temporal_reference 0,
/// picture_coding_type 001, vbv_delay 0, extra_bit_picture 0.
const I_HEADER: [u8; 4] = [0x00, 0x08, 0x00, 0x00];

/// The P picture header after its start code: picture_coding_type 010,
/// full_pel_forward_vector 0 and forward_f_code 111.
const P_HEADER: [u8; 5] = [0x00, 0x10, 0x00, 0x03, 0x80];

/// The B picture header after its start code: picture_coding_type 011,
/// with both full_pel flags 0 and both f_codes 111.
const B_HEADER: [u8; 5] = [0x00, 0x18, 0x00, 0x03, 0xB8];

/// Every f_code 15, an I picture without concealment vectors, 6.3.10.
const I_CODES: [[u32; 2]; 2] = [[15, 15], [15, 15]];

/// Forward f_codes 1 and backward 15, a P picture, 6.3.10.
const P_CODES: [[u32; 2]; 2] = [[1, 1], [15, 15]];

/// Every f_code 1, a B picture.
const B_CODES: [[u32; 2]; 2] = [[1, 1], [1, 1]];

/// A whole field picture: the prefix, slice 1 with `bits` and the
/// sequence end code.
fn field_picture(header: &[u8], f_code: [[u32; 2]; 2], structure: &str, bits: &str) -> Vec<u8> {
    [
        field_prefix(header, f_code, structure, false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &packed(bits),
        &END,
    ]
    .concat()
}

/// The slice bits of an I field `macroblocks` macroblocks wide, each
/// macroblock DC alone at the predictor: quantiser_scale_code 00001,
/// extra_bit_slice 0, then per macroblock increment '1', '1' (Intra) and
/// the six blocks, '100' or '00' with End of Block '10'.
fn intra_field_bits(macroblocks: usize) -> String {
    let mut bits = String::from("00001 0");
    for _ in 0..macroblocks {
        bits.push_str(" 1 1 100 10 100 10 100 10 100 10 00 10 00 10");
    }
    bits
}

/// A first field decoded from an I field picture of `structure`, or the
/// refusal that stopped it.
fn intra_first_field(width: u32, structure: &str) -> Result<FirstField, VideoError> {
    let macroblocks = usize::try_from(width / 16).unwrap_or(0);
    let picture = field_picture(
        &I_HEADER,
        I_CODES,
        structure,
        &intra_field_bits(macroblocks),
    );
    match decode_field_picture(
        &picture,
        &field_sequence(width),
        &mut QuantMatrices::defaults(),
        None,
        None,
        None,
    )? {
        FieldOutcome::First(first) => Ok(first),
        FieldOutcome::Complete(_) => Err(VideoError::Malformed {
            structure: "the field refusal test",
            reason: "a first field decoded as FieldOutcome::Complete",
        }),
    }
}

/// A `width` by 32 frame, uniform `value`.
fn uniform_frame(width: usize, value: u8) -> Frame {
    Frame {
        width,
        height: 32,
        y: vec![value; width * 32],
        cb: vec![value; width * 8],
        cr: vec![value; width * 8],
    }
}

/// A frame picture handed to the field picture entry point is refused by
/// name, because decode_picture decodes it. Read as a field, a frame
/// picture's rows would land on every other line.
#[test]
fn a_frame_picture_through_decode_field_picture_is_refused_by_name() {
    assert!(
        refused_as(
            &decode_field_picture(
                &slice4a_prefix(),
                &slice4a_sequence(),
                &mut QuantMatrices::defaults(),
                None,
                None,
                None
            ),
            "a frame picture, which decode_picture decodes",
        ),
        "a frame picture is refused by the field entry point"
    );
}

/// 6.3.5: a progressive sequence contains only progressive frame
/// pictures, so a field picture in one is refused by name.
#[test]
fn a_field_picture_in_a_progressive_sequence_is_refused_by_name() {
    let picture = field_picture(&I_HEADER, I_CODES, "01", &intra_field_bits(1));
    let mut sequence = field_sequence(16);
    sequence.progressive = true;
    assert!(
        refused_as(
            &decode_field_picture(
                &picture,
                &sequence,
                &mut QuantMatrices::defaults(),
                None,
                None,
                None
            ),
            "a field picture in a progressive sequence, which 6.3.5 forbids",
        ),
        "a field picture in a progressive sequence is refused by name"
    );
}

/// 6.3.10: frame_pred_frame_dct shall be 0 in a field picture. With it
/// at 1 a decoder would skip field_motion_type, which every field
/// picture codes, and misread every motion compensated macroblock.
#[test]
fn frame_pred_frame_dct_in_a_field_picture_is_refused_by_name() {
    let picture: Vec<u8> = [
        field_prefix(&I_HEADER, I_CODES, "10", true).as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &packed(&intra_field_bits(1)),
        &END,
    ]
    .concat();
    assert!(
        refused_as(
            &decode_field_picture(
                &picture,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                None,
                None,
                None
            ),
            "a frame_pred_frame_dct of one in a field picture, which 6.3.10 forbids",
        ),
        "frame_pred_frame_dct 1 in a field picture is refused by name"
    );
}

/// Table 8-8, printed p. 112: in a field picture the vertical f_codes
/// are 1 to 4 at the High level, the level of `field_sequence`, against
/// 1 to 5 in a frame picture, so the vertical vector stays in
/// [-64 : 63.5]. f_code 5 is refused by name, in either direction, while
/// 4 passes to the next check, the missing forward reference. A decoder
/// that kept the frame picture bound would admit vectors twice the
/// level's range.
#[test]
fn a_vertical_f_code_above_4_in_a_field_picture_is_refused_by_name() {
    const REASON: &str =
        "a vertical f_code above 4 in a field picture at the High level, which Table 8-8 forbids";
    let decode = |header: &[u8], f_code: [[u32; 2]; 2]| {
        decode_field_picture(
            &field_picture(header, f_code, "01", "00001 0 1 001 01 0 1 1"),
            &field_sequence(16),
            &mut QuantMatrices::defaults(),
            None,
            None,
            None,
        )
    };
    for vertical in [5, 9] {
        assert!(
            refused_as(&decode(&P_HEADER, [[1, vertical], [15, 15]]), REASON),
            "a forward vertical f_code of {vertical} is refused by name"
        );
    }
    assert!(
        refused_as(&decode(&B_HEADER, [[1, 1], [1, 5]]), REASON),
        "a backward vertical f_code of 5 is refused by name"
    );
    assert!(
        refused_as(
            &decode(&P_HEADER, [[9, 4], [15, 15]]),
            "a P field picture without a forward reference, which 7.6.2.1's field prediction reads",
        ),
        "a horizontal f_code of 9 and a vertical f_code of 4 are accepted"
    );
}

/// Table 8-8, printed p. 112: the f_code bounds follow the level of
/// Table 8-3, which the session reads from profile_and_level_indication
/// and hands every picture. The Low level bounds the horizontal f_codes
/// at 7 and the vertical f_codes at 4 in a frame picture and 3 in a field
/// picture, the Main level at 8, 5 and 4, and the High-1440 and High
/// levels at 9, 5 and 4. One f_code exactly at each bound passes this
/// check and one above it is refused by name, so a decoder that applied
/// the High bounds to every level would admit vectors outside the level's
/// range. Above a horizontal bound of 9 there is no f_code in 1 to 9:
/// 10 to 14 are refused where an f_code is read, 6.3.10.
#[test]
fn the_table_8_8_f_code_bounds_follow_the_level() {
    for (level, horizontal, frame_vertical, field_vertical) in [
        (Level::Low, 7, 4, 3),
        (Level::Main, 8, 5, 4),
        (Level::High1440, 9, 5, 4),
        (Level::High, 9, 5, 4),
    ] {
        let name = match level {
            Level::Low => "Low",
            Level::Main => "Main",
            Level::High1440 => "High-1440",
            Level::High => "High",
        };
        let frame = SequenceParams {
            level,
            ..slice4a_sequence()
        };
        let field = SequenceParams {
            level,
            ..field_sequence(16)
        };
        let horizontal_above = match level {
            Level::High1440 | Level::High => None,
            Level::Low | Level::Main => Some(horizontal + 1),
        };
        // In a frame picture, f_codes exactly at the bounds pass this
        // check and are refused by the next one, the missing forward
        // reference.
        let at_bound = p_picture_prefix(horizontal, frame_vertical, 15, 15, true);
        assert!(
            refused_as(
                &decode_picture(
                    &at_bound,
                    &frame,
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                "a P picture without a forward reference, which 7.6.2.2's frame prediction reads",
            ),
            "the {name} level admits f_codes {horizontal} and {frame_vertical} in a frame picture"
        );
        // One above the horizontal bound is refused by name. At the
        // High-1440 and High levels the bound is 9, so the first value
        // above it is a reserved f_code, refused where it is read.
        if let Some(above) = horizontal_above {
            let picture = p_picture_prefix(above, 1, 15, 15, true);
            assert!(
                refused_as(
                    &decode_picture(&picture, &frame, &mut QuantMatrices::defaults(), None, None),
                    &format!(
                        "a horizontal f_code above {horizontal} at the {name} level, which Table 8-8 forbids"
                    ),
                ),
                "a horizontal f_code of {above} at the {name} level is refused by name"
            );
        } else {
            let picture = p_picture_prefix(10, 1, 15, 15, true);
            assert!(
                refused_as(
                    &decode_picture(&picture, &frame, &mut QuantMatrices::defaults(), None, None),
                    "a reserved f_code",
                ),
                "a horizontal f_code of 10 at the {name} level is refused where it is read"
            );
        }
        // One above the frame vertical bound is refused by name.
        let picture = p_picture_prefix(1, frame_vertical + 1, 15, 15, true);
        assert!(
            refused_as(
                &decode_picture(&picture, &frame, &mut QuantMatrices::defaults(), None, None),
                &format!(
                    "a vertical f_code above {frame_vertical} in a frame picture at the {name} level, which Table 8-8 forbids"
                ),
            ),
            "a vertical f_code of {} in a frame picture at the {name} level is refused by name",
            frame_vertical + 1
        );
        // In a field picture the same, against the field bounds.
        let decode_field = |f_code: [[u32; 2]; 2]| {
            decode_field_picture(
                &field_picture(&P_HEADER, f_code, "01", "00001 0 1 001 01 0 1 1"),
                &field,
                &mut QuantMatrices::defaults(),
                None,
                None,
                None,
            )
        };
        assert!(
            refused_as(
                &decode_field([[horizontal, field_vertical], [15, 15]]),
                "a P field picture without a forward reference, which 7.6.2.1's field prediction reads",
            ),
            "the {name} level admits f_codes {horizontal} and {field_vertical} in a field picture"
        );
        if let Some(above) = horizontal_above {
            assert!(
                refused_as(
                    &decode_field([[above, 1], [15, 15]]),
                    &format!(
                        "a horizontal f_code above {horizontal} at the {name} level, which Table 8-8 forbids"
                    ),
                ),
                "a horizontal f_code of {above} in a field picture at the {name} level is refused by name"
            );
        } else {
            assert!(
                refused_as(&decode_field([[10, 1], [15, 15]]), "a reserved f_code",),
                "a horizontal f_code of 10 in a field picture at the {name} level is refused where it is read"
            );
        }
        assert!(
            refused_as(
                &decode_field([[1, field_vertical + 1], [15, 15]]),
                &format!(
                    "a vertical f_code above {field_vertical} in a field picture at the {name} level, which Table 8-8 forbids"
                ),
            ),
            "a vertical f_code of {} in a field picture at the {name} level is refused by name",
            field_vertical + 1
        );
    }
}

/// Table 8-8, printed p. 112: a B picture codes vectors in both
/// directions, 6.3.10, so its backward f_codes f_code[1][0] and
/// f_code[1][1] meet the same per-level bounds as the forward ones. Each
/// backward f_code is driven at its bound, where it passes this check and
/// the refusal is the missing backward reference of 7.6.2, and one above
/// it, where it is refused by name, in frame and field pictures at every
/// level the session admits. A decoder that ran the horizontal check on
/// the forward pair alone would admit a backward horizontal f_code
/// outside the level's range.
#[test]
fn the_table_8_8_backward_f_code_bounds_follow_the_level() {
    for (level, horizontal, frame_vertical, field_vertical) in [
        (Level::Low, 7, 4, 3),
        (Level::Main, 8, 5, 4),
        (Level::High1440, 9, 5, 4),
        (Level::High, 9, 5, 4),
    ] {
        let name = match level {
            Level::Low => "Low",
            Level::Main => "Main",
            Level::High1440 => "High-1440",
            Level::High => "High",
        };
        let frame = SequenceParams {
            level,
            ..slice4a_sequence()
        };
        let field = SequenceParams {
            level,
            ..field_sequence(16)
        };
        // The frame picture's refusal once the f_codes pass this check:
        // 7.6.2.2's prediction from the two most recent reference frames.
        const FRAME_EDGE: &str = "a B picture without a backward reference, which 7.6.2.2's prediction from the two most recent reference frames reads";
        const FIELD_EDGE: &str = "a B field picture without a backward reference, which 7.6.2.1's prediction from the two most recent reference frames reads";
        let decode_frame = |f_code: [[u32; 2]; 2]| {
            decode_picture(
                &b_picture_prefix(f_code, true),
                &frame,
                &mut QuantMatrices::defaults(),
                None,
                None,
            )
        };
        let decode_field = |f_code: [[u32; 2]; 2]| {
            decode_field_picture(
                &field_picture(&B_HEADER, f_code, "01", "00001 0"),
                &field,
                &mut QuantMatrices::defaults(),
                None,
                None,
                None,
            )
        };
        // Backward horizontal, f_code[1][0], in a frame picture.
        assert!(
            refused_as(&decode_frame([[1, 1], [horizontal, 1]]), FRAME_EDGE),
            "the {name} level admits a backward horizontal f_code of {horizontal} in a frame picture"
        );
        // One above it. At the High-1440 and High levels the bound is 9,
        // so the first value above is a reserved f_code, refused where an
        // f_code is read, 6.3.10.
        let above_horizontal = format!(
            "a horizontal f_code above {horizontal} at the {name} level, which Table 8-8 forbids"
        );
        if horizontal == 9 {
            assert!(
                refused_as(&decode_frame([[1, 1], [10, 1]]), "a reserved f_code"),
                "a backward horizontal f_code of 10 at the {name} level is refused where it is read"
            );
        } else {
            assert!(
                refused_as(
                    &decode_frame([[1, 1], [horizontal + 1, 1]]),
                    &above_horizontal
                ),
                "a backward horizontal f_code of {} at the {name} level is refused by name",
                horizontal + 1
            );
        }
        // Backward vertical, f_code[1][1], in a frame picture.
        assert!(
            refused_as(&decode_frame([[1, 1], [1, frame_vertical]]), FRAME_EDGE),
            "the {name} level admits a backward vertical f_code of {frame_vertical} in a frame picture"
        );
        assert!(
            refused_as(
                &decode_frame([[1, 1], [1, frame_vertical + 1]]),
                &format!(
                    "a vertical f_code above {frame_vertical} in a frame picture at the {name} level, which Table 8-8 forbids"
                ),
            ),
            "a backward vertical f_code of {} in a frame picture at the {name} level is refused by name",
            frame_vertical + 1
        );
        // The same two backward f_codes in a field picture, against the
        // field's vertical bound.
        assert!(
            refused_as(&decode_field([[1, 1], [horizontal, 1]]), FIELD_EDGE),
            "the {name} level admits a backward horizontal f_code of {horizontal} in a field picture"
        );
        if horizontal == 9 {
            assert!(
                refused_as(&decode_field([[1, 1], [10, 1]]), "a reserved f_code"),
                "a backward horizontal f_code of 10 in a field picture at the {name} level is refused where it is read"
            );
        } else {
            assert!(
                refused_as(
                    &decode_field([[1, 1], [horizontal + 1, 1]]),
                    &above_horizontal
                ),
                "a backward horizontal f_code of {} in a field picture at the {name} level is refused by name",
                horizontal + 1
            );
        }
        assert!(
            refused_as(&decode_field([[1, 1], [1, field_vertical]]), FIELD_EDGE),
            "the {name} level admits a backward vertical f_code of {field_vertical} in a field picture"
        );
        assert!(
            refused_as(
                &decode_field([[1, 1], [1, field_vertical + 1]]),
                &format!(
                    "a vertical f_code above {field_vertical} in a field picture at the {name} level, which Table 8-8 forbids"
                ),
            ),
            "a backward vertical f_code of {} in a field picture at the {name} level is refused by name",
            field_vertical + 1
        );
    }
}

/// Table 8-8, printed p. 112: the High-1440 and High horizontal bounds are
/// 9 themselves, the top of the range the check measures, so a forward
/// horizontal f_code of 9 in a frame picture is admitted at both levels,
/// observed by the decode reaching 7.6.2.2's missing forward reference, and
/// the same picture's vertical f_code above the frame bound of 5 is still
/// refused by name, so the horizontal arm never skips the vertical check.
/// A decoder whose High-1440 or High horizontal arm answered with a skip
/// would admit a vertical f_code above the level's bound behind a
/// horizontal f_code of 9, and a decoder whose bound there was lowered
/// below 9 would refuse the at-bound horizontal f_code the level admits.
#[test]
fn a_horizontal_f_code_of_9_at_the_high_levels_is_admitted_and_the_vertical_check_still_runs() {
    for level in [Level::High1440, Level::High] {
        let name = match level {
            Level::High1440 => "High-1440",
            Level::High => "High",
            _ => unreachable!("the loop drives the High-1440 and High levels only"),
        };
        let frame = SequenceParams {
            level,
            ..slice4a_sequence()
        };
        // Forward horizontal at the bound, vertical in range: the f_code
        // check passes and the decode reaches the forward reference it
        // lacks.
        assert!(
            refused_as(
                &decode_picture(
                    &p_picture_prefix(9, 1, 15, 15, true),
                    &frame,
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                "a P picture without a forward reference, which 7.6.2.2's frame prediction reads",
            ),
            "the {name} level admits a forward horizontal f_code of 9 in a frame picture"
        );
        // The same horizontal f_code of 9 with a vertical f_code above the
        // frame bound of 5: the vertical check still refuses by name.
        assert!(
            refused_as(
                &decode_picture(
                    &p_picture_prefix(9, 6, 15, 15, true),
                    &frame,
                    &mut QuantMatrices::defaults(),
                    None,
                    None
                ),
                &format!(
                    "a vertical f_code above 5 in a frame picture at the {name} level, which Table 8-8 forbids"
                ),
            ),
            "a vertical f_code above 5 behind a horizontal f_code of 9 is refused by name at the {name} level"
        );
    }
}

/// 6.1.1.4.1 and 6.3.10: the second field of a coded frame has the
/// parity opposite the first's. A second top field after a top field is
/// refused by name, and so is a second bottom field after a bottom one.
/// A decoder that accepted it would overwrite the first field and leave
/// the other parity's lines empty.
#[test]
fn a_second_field_of_the_first_fields_parity_is_refused_by_name() -> Result<(), VideoError> {
    for structure in ["01", "10"] {
        let first = intra_first_field(16, structure)?;
        let second = field_picture(&I_HEADER, I_CODES, structure, &intra_field_bits(1));
        assert!(
            refused_as(
                &decode_field_picture(
                    &second,
                    &field_sequence(16),
                    &mut QuantMatrices::defaults(),
                    Some(&first),
                    None,
                    None
                ),
                "a second field picture of its first field's parity, which 6.1.1.4.1 and 6.3.10 forbid",
            ),
            "a second field of parity {structure} after one of the same parity is refused by name"
        );
    }
    Ok(())
}

/// 6.3.10: both field pictures of a frame share the picture_coding_type,
/// except that an I first field allows a P second field. A B second
/// field after an I first field, and an I second field after a P first
/// field, are refused by name.
#[test]
fn a_second_field_of_another_coding_type_is_refused_by_name() -> Result<(), VideoError> {
    const REASON: &str = "a second field picture whose picture_coding_type its first field's does not allow, which 6.3.10 forbids";
    let intra = intra_first_field(16, "01")?;
    let reference = uniform_frame(16, 128);
    let b_second = field_picture(&B_HEADER, B_CODES, "10", "00001 0 1 10 01 0 1 1 1 1 1");
    assert!(
        refused_as(
            &decode_field_picture(
                &b_second,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                Some(&intra),
                Some(&reference),
                Some(&reference)
            ),
            REASON,
        ),
        "a B second field after an I first field is refused by name"
    );
    let p_first = match decode_field_picture(
        &field_picture(&P_HEADER, P_CODES, "01", "00001 0 1 001 01 0 1 1"),
        &field_sequence(16),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )? {
        FieldOutcome::First(first) => first,
        FieldOutcome::Complete(_) => {
            return Err(VideoError::Malformed {
                structure: "the field refusal test",
                reason: "a first field decoded as FieldOutcome::Complete",
            });
        }
    };
    let i_second = field_picture(&I_HEADER, I_CODES, "10", &intra_field_bits(1));
    assert!(
        refused_as(
            &decode_field_picture(
                &i_second,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                Some(&p_first),
                Some(&reference),
                None
            ),
            REASON,
        ),
        "an I second field after a P first field is refused by name"
    );
    Ok(())
}

/// 7.6.2.1: a P first field reads the forward reference's fields, a P
/// second field after a P first field reads the forward reference's field
/// of its own parity, and a B field reads the backward reference. Each
/// without the reference it reads is refused by name before any slice.
#[test]
fn a_field_picture_without_its_references_is_refused_by_name() -> Result<(), VideoError> {
    const P_REASON: &str =
        "a P field picture without a forward reference, which 7.6.2.1's field prediction reads";
    let p_top = field_picture(&P_HEADER, P_CODES, "01", "00001 0 1 001 01 0 1 1");
    assert!(
        refused_as(
            &decode_field_picture(
                &p_top,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                None,
                None,
                None
            ),
            P_REASON,
        ),
        "a P first field without a forward reference is refused by name"
    );
    let reference = uniform_frame(16, 128);
    let p_first = match decode_field_picture(
        &p_top,
        &field_sequence(16),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )? {
        FieldOutcome::First(first) => first,
        FieldOutcome::Complete(_) => {
            return Err(VideoError::Malformed {
                structure: "the field refusal test",
                reason: "a first field decoded as FieldOutcome::Complete",
            });
        }
    };
    let p_bottom = field_picture(&P_HEADER, P_CODES, "10", "00001 0 1 001 01 0 1 1");
    assert!(
        refused_as(
            &decode_field_picture(
                &p_bottom,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                Some(&p_first),
                None,
                None
            ),
            P_REASON,
        ),
        "a P second field after a P first field without a forward reference is refused by name"
    );
    let b_top = field_picture(&B_HEADER, B_CODES, "01", "00001 0 1 0010 01 0 1 1");
    for forward in [None, Some(&reference)] {
        assert!(
            refused_as(
                &decode_field_picture(
                    &b_top,
                    &field_sequence(16),
                    &mut QuantMatrices::defaults(),
                    None,
                    forward,
                    None
                ),
                "a B field picture without a backward reference, which 7.6.2.1's prediction from the two most recent reference frames reads",
            ),
            "a B field without a backward reference is refused by name"
        );
    }
    Ok(())
}

/// A first field whose frame is not the picture's shape would place the
/// second field's lines at the wrong samples, so it is refused by name.
/// Here a 32 by 32 first field meets a 16 by 32 second field.
#[test]
fn a_first_field_of_another_size_is_refused_by_name() -> Result<(), VideoError> {
    let first = intra_first_field(32, "01")?;
    let second = field_picture(&I_HEADER, I_CODES, "10", &intra_field_bits(1));
    assert!(
        refused_as(
            &decode_field_picture(
                &second,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                Some(&first),
                None,
                None
            ),
            "a first field whose frame dimensions differ from the picture's",
        ),
        "a first field of another size is refused by name"
    );
    Ok(())
}

/// 7.6.3.5, printed p. 76: a P second field after an I first field
/// predicts from the I field alone, so it shall use no dual prime, no
/// field prediction whose motion_vertical_field_select names its own
/// parity, no macroblock with macroblock_motion_forward and
/// macroblock_intra both zero, and no skipped macroblock. Each is refused
/// by name, with a forward reference present that the stream must not
/// read. The first field is a 48 by 32 I top field, the second a P bottom
/// field.
///
/// Dual prime: '1' '001' '11', '1' '0' '1' '0'. Same parity: '1' '001'
/// '01', select '1' (bottom, its own parity), '1' '1'. Neither motion nor
/// intra: '1', macroblock_type '01' (Table B.3, No MC, Coded), refused
/// before its coded_block_pattern. Skipped: macroblock 0 '1' '001' '01',
/// select '0', '1' '1', then increment '011', which skips macroblock 1.
#[test]
fn a_p_second_field_after_an_i_first_field_keeps_7_6_3_5() -> Result<(), VideoError> {
    let first = intra_first_field(48, "01")?;
    let reference = uniform_frame(48, 128);
    let cases = [
        (
            "00001 0 1 001 11 1 0 1 0",
            "dual prime in a P second field after an I first field, which 7.6.3.5 forbids",
        ),
        (
            "00001 0 1 001 01 1 1 1",
            "a same parity field prediction in a P second field after an I first field, which 7.6.3.5 forbids",
        ),
        (
            "00001 0 1 01 111",
            "a macroblock with neither forward motion nor intra in a P second field after an I first field, which 7.6.3.5 forbids",
        ),
        (
            "00001 0 1 001 01 0 1 1 011 001 01 0 1 1",
            "a skipped macroblock in a P second field after an I first field, which 7.6.3.5 forbids",
        ),
    ];
    for (bits, reason) in cases {
        let second = field_picture(&P_HEADER, P_CODES, "10", bits);
        assert!(
            refused_as(
                &decode_field_picture(
                    &second,
                    &field_sequence(48),
                    &mut QuantMatrices::defaults(),
                    Some(&first),
                    Some(&reference),
                    None
                ),
                reason,
            ),
            "{reason}"
        );
    }
    Ok(())
}

/// Table 6-18: a field_motion_type of 00 is reserved, so it is refused by
/// name.
#[test]
fn a_reserved_field_motion_type_is_refused_by_name() {
    let picture = field_picture(&P_HEADER, P_CODES, "01", "00001 0 1 001 00 0 1 1");
    assert!(
        refused_as(
            &decode_field_picture(
                &picture,
                &field_sequence(16),
                &mut QuantMatrices::defaults(),
                None,
                Some(&uniform_frame(16, 128)),
                None
            ),
            "a reserved field_motion_type of 00",
        ),
        "a reserved field_motion_type is refused by name"
    );
}

/// 7.6.3.8: a vector of a field picture reads its reference field, half
/// the frame's lines, and one that reaches past it is refused by name.
/// The 16 by 32 sequence's field is one macroblock row, 16 lines, so a
/// vertical vector of +2 from field line 0 reads line 16, past the field
/// though inside the frame. Field-based '01', select '0', '1' and '0010',
/// and 16x8 '10' with its lower vector '0010' too. A decoder that read
/// the frame instead of the field would predict from the frame's rows.
#[test]
fn a_field_vector_past_its_reference_field_is_refused_by_name() {
    for bits in [
        "00001 0 1 001 01 0 1 0010",
        "00001 0 1 001 10 0 1 1 0 1 0010",
    ] {
        let picture = field_picture(&P_HEADER, P_CODES, "01", bits);
        assert!(
            refused_as(
                &decode_field_picture(
                    &picture,
                    &field_sequence(16),
                    &mut QuantMatrices::defaults(),
                    None,
                    Some(&uniform_frame(16, 128)),
                    None
                ),
                "a vector reads outside its reference",
            ),
            "a field vector past its reference field is refused by name: {bits}"
        );
    }
}

/// Opens an MPEG-2 session over an elementary stream through F-241's
/// demuxer.
fn session_over(
    stream: &[u8],
) -> Result<ocelli_codec::video::mpeg2::session::Mpeg2Session, VideoError> {
    let table = ocelli_codec::video::demux(stream, ocelli_codec::video::VideoCodec::Mpeg2)?;
    ocelli_codec::video::mpeg2::session::Mpeg2Session::open(&table, stream)
}

/// A one picture stream under `sequence`, with `extra` after the sequence
/// extension.
fn one_picture_stream(sequence: &mpeg2_stream::Sequence, extra: &[u8]) -> Vec<u8> {
    use mpeg2_stream::{Kind, SEQUENCE_END, group, sequence_header, uniform_frame};
    [
        sequence_header(sequence).as_slice(),
        extra,
        &group(false, false),
        &uniform_frame(0, Kind::I, 40, 128, 128),
        &SEQUENCE_END,
    ]
    .concat()
}

/// AC10 and plan item 7, refused when the session opens, before a frame is
/// allocated. Table 8-1 splits profile_and_level_indication into an escape
/// bit, a profile and a level. Table 8-2's 100 is Main, so 101 Simple is
/// refused, and Table 8-4's escaped forms, among them 1000 0101 the 4:2:2
/// profile at Main level, are refused. Table 8-3's levels are 0100 High,
/// 0110 High 1440, 1000 Main and 1010 Low, and the rest reserved, so 1001
/// is reserved. 0010 is reserved in Table 8-3 too, and the session names it
/// above High by inference from clause 8's sentence that a numerically
/// larger identification is a subset of a smaller one. Table 6-5's chroma_format
/// 10 is 4:2:2 and 11 is 4:4:4, which Table 8-5's Main profile does not
/// code. Table 8-5 also forbids a sequence_scalable_extension.
#[test]
fn a_stream_outside_main_profile_up_to_high_level_is_refused_when_the_session_opens() {
    use mpeg2_stream::{PROGRESSIVE, Sequence, sequence_scalable_extension};
    let unsupported = |feature: &'static str| Some(VideoError::Unsupported { feature });
    let malformed = |reason: &'static str| {
        Some(VideoError::Malformed {
            structure: "MPEG-2 session",
            reason,
        })
    };
    for (sequence, extra, expected) in [
        (
            Sequence {
                profile_and_level: 0b0101_1000,
                ..PROGRESSIVE
            },
            Vec::new(),
            unsupported("an MPEG-2 profile other than Main, Table 8-2,"),
        ),
        (
            Sequence {
                profile_and_level: 0b1000_0101,
                ..PROGRESSIVE
            },
            Vec::new(),
            unsupported(
                "an escaped profile_and_level_indication, Table 8-4, outside the Main profile,",
            ),
        ),
        (
            Sequence {
                profile_and_level: 0b0100_0010,
                ..PROGRESSIVE
            },
            Vec::new(),
            unsupported("an MPEG-2 level identification above High, Table 8-3,"),
        ),
        (
            Sequence {
                profile_and_level: 0b0100_1001,
                ..PROGRESSIVE
            },
            Vec::new(),
            malformed("a reserved level identification, Table 8-3"),
        ),
        (
            Sequence {
                chroma_format: 0b10,
                ..PROGRESSIVE
            },
            Vec::new(),
            unsupported("4:2:2 MPEG-2, which the Main profile does not code, Table 8-5,"),
        ),
        (
            Sequence {
                chroma_format: 0b11,
                ..PROGRESSIVE
            },
            Vec::new(),
            unsupported("4:4:4 MPEG-2, which the Main profile does not code, Table 8-5,"),
        ),
        (
            PROGRESSIVE,
            sequence_scalable_extension(),
            unsupported(
                "a sequence_scalable_extension, which the Main profile forbids, Table 8-5,",
            ),
        ),
    ] {
        assert_eq!(
            session_over(&one_picture_stream(&sequence, &extra)).err(),
            expected
        );
    }
}

/// AC10 and plan item 7: a coded size above F-239's MAX_PIXELS, 8192 by
/// 8192, is refused when the session opens. 6.3.3's 14 bit sizes reach
/// 16383 by 16383, 268 402 689 samples, above 67 108 864. The level's own
/// bound, Table 8-11's Main profile column, refuses a smaller excess: one
/// sample per line or one line per frame past 352 by 288 at Low level,
/// identification 1010, 720 by 576 at Main, 1000, 1440 by 1088 at High
/// 1440, 0110, and 1920 by 1088 at High, 0100. Each bound itself opens.
#[test]
fn a_coded_size_above_max_pixels_or_the_level_is_refused_when_the_session_opens() {
    use mpeg2_stream::{PROGRESSIVE, Sequence};
    let huge = Sequence {
        width: 16383,
        height: 16383,
        profile_and_level: 0b0100_0100,
        ..PROGRESSIVE
    };
    assert_eq!(
        session_over(&one_picture_stream(&huge, &[])).err(),
        Some(VideoError::Unsupported {
            feature: "an MPEG-2 sequence above MAX_PIXELS, 8192 by 8192 samples,",
        })
    );
    let sized = |width: u32, height: u32, profile_and_level: u8| Sequence {
        width,
        height,
        profile_and_level,
        ..PROGRESSIVE
    };
    let low = "a horizontal_size or vertical_size above Table 8-11's 352 by 288 at Low level";
    let main = "a horizontal_size or vertical_size above Table 8-11's 720 by 576 at Main level";
    let high_1440 =
        "a horizontal_size or vertical_size above Table 8-11's 1440 by 1088 at High 1440 level";
    let high = "a horizontal_size or vertical_size above Table 8-11's 1920 by 1088 at High level";
    for (sequence, reason) in [
        (sized(353, 16, 0x4A), low),
        (sized(16, 289, 0x4A), low),
        (sized(721, 16, 0x48), main),
        (sized(16, 577, 0x48), main),
        (sized(1441, 16, 0x46), high_1440),
        (sized(16, 1089, 0x46), high_1440),
        (sized(1921, 16, 0x44), high),
        (sized(16, 1089, 0x44), high),
    ] {
        assert_eq!(
            session_over(&one_picture_stream(&sequence, &[])).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 session",
                reason,
            }),
            "{} by {} at {:#04x}",
            sequence.width,
            sequence.height,
            sequence.profile_and_level
        );
    }
    for bound in [
        sized(352, 288, 0x4A),
        sized(720, 576, 0x48),
        sized(1440, 1088, 0x46),
        sized(1920, 1088, 0x44),
    ] {
        assert!(
            session_over(&one_picture_stream(&bound, &[])).is_ok(),
            "{} by {} at {:#04x} opens",
            bound.width,
            bound.height,
            bound.profile_and_level
        );
    }
}

/// 6.1.1.6: a repeat sequence header keeps every field of the first but
/// the matrices, so one whose size differs is refused by name when the
/// session opens, the plan's ownership table.
#[test]
fn a_repeat_sequence_header_of_another_size_is_refused_by_name() {
    use mpeg2_stream::{
        Kind, PROGRESSIVE, SEQUENCE_END, Sequence, group, sequence_header, uniform_frame,
    };
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        sequence_header(&Sequence {
            width: 32,
            ..PROGRESSIVE
        }),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    assert_eq!(
        session_over(&stream).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 session",
            reason: "a repeat sequence header whose fields differ from the first, which 6.1.1.6 forbids",
        })
    );
}

/// AC10 through the session: a P macroblock whose vector reaches outside
/// its reference and a P macroblock whose bits stop inside a code are each
/// refused by name, never clamped or drawn grey, and `out` keeps the last
/// good frame. The vector is MC Not Coded, Table B.3 '001', with
/// motion_code '010', +1 of Table B.10, horizontally and '1', 0,
/// vertically: half a sample right, which 7.6.4 reads from column 16 of a
/// 16 sample wide reference. The corrupt slice is in a later group, so
/// its refusal is its own.
#[test]
fn a_refused_frame_through_the_session_keeps_the_last_good_frame() -> Result<(), VideoError> {
    use mpeg2_stream::{
        CORRUPT_MACROBLOCK, Kind, PROGRESSIVE, SEQUENCE_END, coded_frame, empty_frame, group,
        is_uniform, sequence_header, uniform_frame,
    };
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        coded_frame(1, Kind::P, "1 001 010 1"),
        group(false, false),
        uniform_frame(0, Kind::I, 80, 128, 128),
        coded_frame(1, Kind::P, CORRUPT_MACROBLOCK),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = session_over(&stream)?;
    let mut out = empty_frame();
    session.decode_to(0, &mut out)?;
    let good = out.clone();
    assert!(is_uniform(&good, 40, 128, 128));
    assert_eq!(
        session.decode_to(1, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a vector reads outside its reference",
        })
    );
    assert_eq!(out, good, "the vector refusal keeps the last good frame");
    session.decode_to(2, &mut out)?;
    let good = out.clone();
    assert!(is_uniform(&good, 80, 128, 128));
    // In the P picture `CORRUPT_MACROBLOCK` is MC Coded, Table B.3 '1',
    // with the zero motion_code '1' for each component, and its last '0'
    // opens coded_block_pattern_420, Table B.9, which runs into the zero
    // stuffing and the next start code's prefix, so the picture layer names
    // the slice that start code cut short.
    assert_eq!(
        session.decode_to(3, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a slice cut short before its end",
        })
    );
    assert_eq!(
        out, good,
        "the corrupt slice refusal keeps the last good frame"
    );
    Ok(())
}
