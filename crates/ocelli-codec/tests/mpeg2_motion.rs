//! AC3 and AC4 for this slice of the F-242 plan: half-sample prediction
//! with H.262's rounding, vector reconstruction, field prediction in a
//! frame picture, 16x8 prediction in a field picture and dual prime,
//! each against hand-computed values derived from the rules of
//! Rec. ITU-T H.262 (02/2000) clause 7.6 as transcribed in
//! `docs/lld/codecs.md`'s F-242 section, never from the implementation.
//!
//! Every gold below was recomputed with exact rational arithmetic, and
//! the comment beside each assertion shows the sum and the operator
//! result. The wrong implementations each test rejects are named in its
//! comment.

use ocelli_codec::video::VideoError;
use ocelli_codec::video::mpeg2::motion::{
    ChromaFormat, Component, FieldParity, MotionVector, MvFormat, PictureStructure, Plane,
    add_residual, chroma_vector, combine_predictions, dual_prime_opposite_vector,
    dual_prime_prediction, predict_block, reconstruct_vector,
};

/// AC3's reference. The plan's row names a 4 by 4 reference, and the
/// 4 by 4 it means is the predicted block: a half-sample vector reads
/// one column or row past the block, so the block's reference is 5 by
/// 5, with 25 distinct values. The transcription's half-sample cases
/// land on its upper left: the pair 10 and 21 horizontally, the pair 10
/// and 30 vertically, and the four-tap block 10, 21, 30, 34, which sums
/// to the transcription's 95.
///
/// ```text
/// row 0: 10 21 35 36 37
/// row 1: 30 34  0  1 38
/// row 2: 40 41  2  6 39
/// row 3: 42 43 44 45 46
/// row 4: 47 48 49 50 51
/// ```
fn reference_5x5() -> Vec<u8> {
    vec![
        10, 21, 35, 36, 37, 30, 34, 0, 1, 38, 40, 41, 2, 6, 39, 42, 43, 44, 45, 46, 47, 48, 49, 50,
        51,
    ]
}

/// A reference frame of `width` by `height` distinct samples in row
/// major order, value `row * width + column`.
fn frame(width: usize, height: usize) -> Vec<u8> {
    let count = width * height;
    assert!(
        count <= 256,
        "a test frame the row major u8 values can hold"
    );
    (0..count)
        .map(|index| {
            // Bounded conversion: the assert above keeps every index
            // within u8.
            u8::try_from(index).unwrap_or(u8::MAX)
        })
        .collect()
}

/// AC3, the horizontal half of 7.6.4 on vector (1, 0): each sample is
/// `(left + right) // 2`, the round-to-nearest halves-away-from-zero
/// operator of 4.1. The first sample is the transcription's row,
/// (10 + 21) // 2 = 15.5, away from zero, 16. Truncating division gives
/// 15 and is rejected by the first, third, fourth and every x.5 sample.
#[test]
fn the_horizontal_half_rounds_halves_away_from_zero() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut prediction = [0u8; 16];
    predict_block(
        &plane,
        0,
        0,
        MotionVector {
            horizontal: 1,
            vertical: 0,
        },
        4,
        4,
        &mut prediction,
    )?;
    // Row 0: (10+21)//2 = 16, (21+35)//2 = 28, (35+36)//2 = 35.5 -> 36,
    // (36+37)//2 = 36.5 -> 37. Row 1: 32, 17, (0+1)//2 = 0.5 -> 1,
    // (1+38)//2 = 19.5 -> 20. Row 2: (40+41)//2 = 40.5 -> 41,
    // (41+2)//2 = 21.5 -> 22, 4, (6+39)//2 = 22.5 -> 23. Row 3:
    // (42+43)//2 = 42.5 -> 43, (43+44)//2 = 43.5 -> 44,
    // (44+45)//2 = 44.5 -> 45, (45+46)//2 = 45.5 -> 46.
    let expected = [16, 28, 36, 37, 32, 17, 1, 20, 41, 22, 4, 23, 43, 44, 45, 46];
    assert_eq!(prediction, expected, "the horizontal half of 7.6.4");
    Ok(())
}

/// AC3, the vertical half of 7.6.4 on vector (0, 1): each sample is
/// `(top + bottom) // 2`. The first sample is the transcription's
/// sanity row, (10 + 30) // 2 = 20, an even sum where both operators
/// agree, and the x.5 samples of the other rows pin the operator.
#[test]
fn the_vertical_half_matches_the_transcription() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut prediction = [0u8; 16];
    predict_block(
        &plane,
        0,
        0,
        MotionVector {
            horizontal: 0,
            vertical: 1,
        },
        4,
        4,
        &mut prediction,
    )?;
    // Column 0 rows: (10+30)//2 = 20, (30+40)//2 = 35, (40+42)//2 = 41,
    // (42+47)//2 = 44.5 -> 45. Column 1: (21+34)//2 = 27.5 -> 28,
    // (34+41)//2 = 37.5 -> 38, 42, (43+48)//2 = 45.5 -> 46. Column 2:
    // (35+0)//2 = 17.5 -> 18, 1, 23, (44+49)//2 = 46.5 -> 47. Column 3:
    // (36+1)//2 = 18.5 -> 19, (1+6)//2 = 3.5 -> 4, (6+45)//2 = 25.5 -> 26,
    // (45+50)//2 = 47.5 -> 48.
    let expected = [20, 28, 18, 19, 35, 38, 1, 4, 41, 42, 23, 26, 45, 46, 47, 48];
    assert_eq!(prediction, expected, "the vertical half of 7.6.4");
    Ok(())
}

/// AC3, the both half of 7.6.4 on vector (1, 1): the four full samples
/// summed `// 4`, not two interpolated half samples averaged. The
/// origin sample is the transcription's sum, (10 + 21 + 30 + 34) // 4 =
/// 95 // 4 = 23.75, away from zero, 24, where truncation gives 23.
/// Four samples separate the direct four-tap route from the nested
/// two-tap route, R(R(left top, left right) then the same below, then
/// the average): (0, 1) is 36 direct and 37 nested, (1, 1) is 19 and
/// 20, (2, 1) is the transcription's 0, 1, 2, 6 pattern, 2 and 3, and
/// (2, 2) is 24 and 25.
#[test]
fn the_both_half_sums_four_full_samples() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut prediction = [0u8; 16];
    predict_block(
        &plane,
        0,
        0,
        MotionVector {
            horizontal: 1,
            vertical: 1,
        },
        4,
        4,
        &mut prediction,
    )?;
    // Row 0: 95//4 = 23.75 -> 24, (21+35+34+0)//4 = 90//4 = 22.5 -> 23,
    // (35+36+0+1)//4 = 72//4 = 18, (36+37+1+38)//4 = 112//4 = 28.
    // Row 1: (30+34+40+41)//4 = 145//4 = 36.25 -> 36,
    // (34+0+41+2)//4 = 77//4 = 19.25 -> 19, (0+1+2+6)//4 = 9//4 = 2.25 -> 2,
    // (1+38+6+39)//4 = 84//4 = 21. Row 2: (40+41+42+43)//4 = 166//4 = 41.5
    // -> 42, (41+2+43+44)//4 = 130//4 = 32.5 -> 33, (2+6+44+45)//4 =
    // 97//4 = 24.25 -> 24, (6+39+45+46)//4 = 136//4 = 34. Row 3:
    // (42+43+47+48)//4 = 180//4 = 45, 184//4 = 46, 188//4 = 47, 192//4 = 48.
    let expected = [
        24, 23, 18, 28, 36, 19, 2, 21, 42, 33, 24, 34, 45, 46, 47, 48,
    ];
    assert_eq!(prediction, expected, "the both half of 7.6.4");
    Ok(())
}

/// The transcription's two-tap row on one sample: (10 + 21) // 2 is
/// 15.5, away from zero, 16, where truncating division gives 15.
#[test]
fn the_two_tap_average_rejects_truncating_division() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut prediction = [0u8; 1];
    predict_block(
        &plane,
        0,
        0,
        MotionVector {
            horizontal: 1,
            vertical: 0,
        },
        1,
        1,
        &mut prediction,
    )?;
    assert_eq!(
        prediction,
        [16],
        "(10 + 21) // 2 = 15.5, away from zero, 16"
    );
    Ok(())
}

/// The transcription's four-tap separation. The transcription's own row
/// is 10, 11, 10, 10, where (10 + 11 + 10 + 10) // 4 = 41 // 4 = 10.25,
/// 10, while the nested two-tap route gives R((10 + 11) // 2) = 11 and
/// R((10 + 10) // 2) = 10, then R((11 + 10) // 2) = R(10.5) = 11. The
/// 5 by 5 reference realizes the same separation with distinct values
/// on the 0, 1, 2, 6 pattern: (0 + 1 + 2 + 6) // 4 = 9 // 4 = 2.25,
/// away from zero, 2, where the nested route gives R((0 + 1) // 2) = 1
/// and R((2 + 6) // 2) = 4, then R((1 + 4) // 2) = R(2.5) = 3.
#[test]
fn the_four_tap_average_rejects_the_nested_two_tap_route() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut prediction = [0u8; 1];
    predict_block(
        &plane,
        2,
        1,
        MotionVector {
            horizontal: 1,
            vertical: 1,
        },
        1,
        1,
        &mut prediction,
    )?;
    assert_eq!(
        prediction,
        [2],
        "(0 + 1 + 2 + 6) // 4 = 2, the nested route 3"
    );
    Ok(())
}

/// The forward and backward combination of 7.6.7.1 on the
/// transcription's 10 and 21: (a + b) // 2 = 16, the same operator as
/// the half-sample interpolation, rejecting a separate rounding rule
/// invented for the combination.
#[test]
fn the_b_picture_combination_uses_the_same_operator() -> Result<(), VideoError> {
    let forward = [10u8];
    let backward = [21u8];
    let mut prediction = [0u8; 1];
    combine_predictions(&forward, &backward, &mut prediction)?;
    assert_eq!(
        prediction,
        [16],
        "(10 + 21) // 2 = 15.5, away from zero, 16"
    );
    Ok(())
}

/// The range wrap of 7.6.3.1: f_code 2 gives f 2, low -32, high 31 and
/// range 64. motion_code 15 with residual 0 gives delta
/// (15 - 1) * 2 + 0 + 1 = 29, and the predictor 15 puts vector' at 44,
/// past high, so it wraps to 44 - 64 = -20 and the predictor is
/// updated to -20.
#[test]
fn the_range_wraps_past_high() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        2,
        15,
        0,
        15,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (-20, -20), "44 wraps to 44 - 64 = -20");
    Ok(())
}

/// The range wrap of 7.6.3.1 below low: f_code 2 gives f 2, low -32, high
/// 31 and range 64. motion_code -15 with residual 0 gives delta
/// -((15 - 1) * 2 + 0 + 1) = -29, and the predictor -15 puts vector' at
/// -44, below low, so it wraps to -44 + 64 = 20 and the predictor is
/// updated to 20.
#[test]
fn the_range_wraps_below_low() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        2,
        -15,
        0,
        -15,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (20, 20), "-44 wraps to -44 + 64 = 20");
    Ok(())
}

/// A negative motion_code: delta = -((|mc| - 1) * f + residual + 1).
/// f_code 3 gives f 4, and motion_code -2 with residual 3 gives
/// delta = -((1) * 4 + 3 + 1) = -8, so the vector' is -8.
#[test]
fn a_negative_motion_code_negates_the_delta() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        3,
        -2,
        3,
        0,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (-8, -8), "delta = -((2 - 1) * 4 + 3 + 1) = -8");
    Ok(())
}

/// With f_code 1, f is 1 and the transcription takes delta straight
/// from motion_code, ignoring the residual: motion_code 1 with residual
/// 7 reconstructs 1.
#[test]
fn f_code_one_ignores_the_residual() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        1,
        1,
        7,
        0,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (1, 1), "f == 1 takes delta = motion_code");
    Ok(())
}

/// The field-format vertical predictor in a frame picture enters as
/// `PMV DIV 2` toward minus infinity and the updated predictor leaves
/// doubled, 7.6.3.1. With predictor -5 and motion_code 0, DIV(-5, 2) is
/// -3 and the update is -6. Truncating division would read -2 and
/// update -4, which the assertion rejects.
#[test]
fn the_field_vertical_predictor_divides_toward_minus_infinity() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        1,
        0,
        0,
        -5,
        MvFormat::Field,
        Component::Vertical,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (-3, -6), "DIV(-5, 2) = -3 toward minus infinity");
    Ok(())
}

/// The same field-format vertical component in a field picture reads
/// the predictor unchanged: predictor -5 with motion_code 0 stays -5.
#[test]
fn a_field_picture_reads_its_predictor_unchanged() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        1,
        0,
        0,
        -5,
        MvFormat::Field,
        Component::Vertical,
        PictureStructure::TopField,
    )?;
    assert_eq!(
        decoded,
        (-5, -5),
        "no field-in-frame halving in a field picture"
    );
    Ok(())
}

/// AC4, field prediction in a frame picture. The macroblock's top field
/// rows are predicted from the reference field of one parity and its
/// bottom field rows from the other, 7.6.1 and 7.6.4, each half as a
/// dense block of field rows. A field row j of a top field is frame row
/// 2j and of a bottom field 2j + 1, and the vertical component counts
/// field rows, so one field row is two frame rows. Reading the wrong
/// parity field for the bottom half reproduces the top half's gold,
/// [9, 10, 11, 12, 25, 26, 27, 28], which the second assertion rejects.
#[test]
fn field_prediction_in_a_frame_picture_predicts_each_field() -> Result<(), VideoError> {
    let reference = frame(8, 8);
    let top = Plane::field(&reference, 8, 8, FieldParity::Top)?;
    let bottom = Plane::field(&reference, 8, 8, FieldParity::Bottom)?;
    let mut top_prediction = [0u8; 8];
    let mut bottom_prediction = [0u8; 8];
    // The top half, vector'[0][0] = (1, 1) from the top reference field:
    // sample (i, j) reads field rows j and j + 1, frame rows 2j and
    // 2j + 2, columns i and i + 1. Row 0: (0+1+16+17)//4 = 34//4 = 8.5
    // -> 9, (1+2+17+18)//4 = 9.5 -> 10, (2+3+18+19)//4 = 10.5 -> 11,
    // (3+4+19+20)//4 = 11.5 -> 12. Row 1: (16+17+32+33)//4 = 24.5 -> 25,
    // (17+18+33+34)//4 = 25.5 -> 26, (18+19+34+35)//4 = 26.5 -> 27,
    // (19+20+35+36)//4 = 27.5 -> 28.
    predict_block(
        &top,
        0,
        0,
        MotionVector {
            horizontal: 1,
            vertical: 1,
        },
        4,
        2,
        &mut top_prediction,
    )?;
    assert_eq!(
        top_prediction,
        [9, 10, 11, 12, 25, 26, 27, 28],
        "the top half"
    );
    // The bottom half, vector'[1][0] = (2, 1) from the bottom reference
    // field: field rows j and j + 1 are frame rows 2j + 1 and 2j + 3,
    // columns i + 1. Row 0: (9+25)//2 = 17, (10+26)//2 = 18, (11+27)//2
    // = 19, (12+28)//2 = 20. Row 1: (25+41)//2 = 33, (26+42)//2 = 34,
    // (27+43)//2 = 35, (28+44)//2 = 36.
    predict_block(
        &bottom,
        0,
        0,
        MotionVector {
            horizontal: 2,
            vertical: 1,
        },
        4,
        2,
        &mut bottom_prediction,
    )?;
    assert_eq!(
        bottom_prediction,
        [17, 18, 19, 20, 33, 34, 35, 36],
        "the bottom half, from the field of the other parity"
    );
    Ok(())
}

/// AC4, 16x8 prediction in a field picture. The upper and lower regions
/// carry separate vectors, vector'[0][0] and vector'[1][0] of 7.6.1 and
/// 7.6.7.3, and the picture being a field, the vertical component
/// counts field rows of the reference field plane. Reading the vertical
/// component in frame rows instead finds (5, 6, 7, 8) for the upper
/// region, which the first assertion rejects, and swapping the two
/// regions' vectors fails both.
#[test]
fn the_16x8_regions_of_a_field_picture_carry_separate_vectors() -> Result<(), VideoError> {
    let reference = frame(8, 12);
    let field = Plane::field(&reference, 8, 12, FieldParity::Top)?;
    let mut upper = [0u8; 8];
    let mut lower = [0u8; 8];
    // The upper region at field rows 0 and 1, vector'[0][0] = (1, 1):
    // rows j, j + 1 are frame rows 2j, 2j + 2, columns i, i + 1. Row 0:
    // (0+1+16+17)//4 = 8.5 -> 9, 9.5 -> 10, 10.5 -> 11, 11.5 -> 12.
    // Row 1: (16+17+32+33)//4 = 24.5 -> 25, 25.5 -> 26, 26.5 -> 27,
    // 27.5 -> 28.
    predict_block(
        &field,
        0,
        0,
        MotionVector {
            horizontal: 1,
            vertical: 1,
        },
        4,
        2,
        &mut upper,
    )?;
    assert_eq!(upper, [9, 10, 11, 12, 25, 26, 27, 28], "the upper region");
    // The lower region at field rows 2 and 3, vector'[1][0] = (2, 1):
    // rows j, j + 1 are frame rows 2j + 4, 2j + 6, columns i + 1.
    // Row 0: (33+49)//2 = 41, (34+50)//2 = 42, (35+51)//2 = 43,
    // (36+52)//2 = 44. Row 1: (49+65)//2 = 57, (50+66)//2 = 58,
    // (51+67)//2 = 59, (52+68)//2 = 60.
    predict_block(
        &field,
        0,
        2,
        MotionVector {
            horizontal: 2,
            vertical: 1,
        },
        4,
        2,
        &mut lower,
    )?;
    assert_eq!(lower, [41, 42, 43, 44, 57, 58, 59, 60], "the lower region");
    Ok(())
}

/// AC4, dual prime in a top field picture, 7.6.3.6 and 7.6.7.4. The
/// derived opposite-parity vector is scaled as the clause says,
/// vector' * m // 2 with m[1][0] = 1 of Table 7-11, plus dmvector and
/// the e[1][0] = -1 of Table 7-12: for vector'[0][0] = (1, 3) and
/// dmvector = (1, 0), (1 * 1) // 2 = R(0.5) = 1, + 1, is 2, and
/// (3 * 1) // 2 = R(1.5) = 2, - 1, is 1. Unscaling the differential
/// would give (2, 2), which the first assertion rejects vertically.
#[test]
fn dual_prime_in_a_field_picture_combines_two_parity_predictions() -> Result<(), VideoError> {
    let reference = frame(8, 12);
    let top = Plane::field(&reference, 8, 12, FieldParity::Top)?;
    let bottom = Plane::field(&reference, 8, 12, FieldParity::Bottom)?;
    let encoded = MotionVector {
        horizontal: 1,
        vertical: 3,
    };
    let dmvector = MotionVector {
        horizontal: 1,
        vertical: 0,
    };
    let derived = dual_prime_opposite_vector(
        PictureStructure::TopField,
        true,
        FieldParity::Top,
        encoded,
        dmvector,
    )?;
    assert_eq!(
        derived,
        MotionVector {
            horizontal: 2,
            vertical: 1
        },
        "((1 * 1) // 2) + 1 = 2 and ((3 * 1) // 2) - 1 = 1"
    );
    let mut prediction = [0u8; 2];
    // The same-parity read, top field at (1, 3): rows 1, 2 are frame
    // rows 2, 4, columns 0, 1. (16+17+32+33)//4 = 24.5 -> 25,
    // (17+18+33+34)//4 = 25.5 -> 26. The opposite-parity read, bottom
    // field at (2, 1): rows 0, 1 are frame rows 1, 3, columns 1, 2.
    // (9+25)//2 = 17, (10+26)//2 = 18. The combination of 7.6.7.4:
    // (25+17)//2 = 21, (26+18)//2 = 22.
    dual_prime_prediction(&top, &bottom, 0, 0, encoded, derived, 2, 1, &mut prediction)?;
    assert_eq!(prediction, [21, 22], "the average of the two parity reads");
    Ok(())
}

/// AC4, dual prime in a frame picture with top_field_first 1, bottom
/// field prediction, where the Table 7-11 distance is m[0][1] = 3 and
/// the Table 7-12 shift e[0][1] = +1. For vector'[0][0] = (1, 3) and
/// dmvector = (1, 0), (1 * 3) // 2 = R(1.5) = 2, + 1, is 3, and
/// (3 * 3) // 2 = R(4.5) = 5, + 1, is 6. The unscaled differential
/// would give (2, 4), which the assertion rejects: this is the row
/// that pins the scaling.
#[test]
fn dual_prime_in_a_frame_picture_scales_the_differential() -> Result<(), VideoError> {
    let reference = frame(8, 12);
    let top = Plane::field(&reference, 8, 12, FieldParity::Top)?;
    let bottom = Plane::field(&reference, 8, 12, FieldParity::Bottom)?;
    let encoded = MotionVector {
        horizontal: 1,
        vertical: 3,
    };
    let dmvector = MotionVector {
        horizontal: 1,
        vertical: 0,
    };
    let derived = dual_prime_opposite_vector(
        PictureStructure::Frame,
        true,
        FieldParity::Bottom,
        encoded,
        dmvector,
    )?;
    assert_eq!(
        derived,
        MotionVector {
            horizontal: 3,
            vertical: 6
        },
        "((1 * 3) // 2) + 1 = 3 and ((3 * 3) // 2) + 1 = 6, not the unscaled (2, 4)"
    );
    let mut prediction = [0u8; 2];
    // The same-parity read, bottom field at (1, 3): rows 1, 2 are frame
    // rows 3, 5, columns 0, 1. (24+25+40+41)//4 = 32.5 -> 33,
    // (25+26+41+42)//4 = 33.5 -> 34. The opposite-parity read, top
    // field at (3, 6): row 3 is frame row 6, columns 1, 2, and the
    // vertical is even, so no vertical half. (49+50)//2 = 49.5 -> 50,
    // (50+51)//2 = 50.5 -> 51. The combination of 7.6.7.4:
    // (33+50)//2 = 41.5 -> 42, (34+51)//2 = 42.5 -> 43.
    dual_prime_prediction(&bottom, &top, 0, 0, encoded, derived, 2, 1, &mut prediction)?;
    assert_eq!(prediction, [42, 43], "the average of the two parity reads");
    Ok(())
}

/// The chrominance scaling of 7.6.3.7: 4:2:0 halves both components,
/// 4:2:2 only the horizontal and 4:4:4 neither, and the halving is
/// 4.1's `/`, truncation toward zero, so -3 halves to -1 and not to -2.
#[test]
fn chroma_vectors_truncate_toward_zero() {
    let vector = MotionVector {
        horizontal: 3,
        vertical: -3,
    };
    assert_eq!(
        chroma_vector(vector, ChromaFormat::Chroma420),
        MotionVector {
            horizontal: 1,
            vertical: -1
        },
        "4:2:0 halves both toward zero"
    );
    assert_eq!(
        chroma_vector(vector, ChromaFormat::Chroma422),
        MotionVector {
            horizontal: 1,
            vertical: -3
        },
        "4:2:2 halves only the horizontal"
    );
    assert_eq!(
        chroma_vector(vector, ChromaFormat::Chroma444),
        vector,
        "4:4:4 keeps both"
    );
}

/// The final add of 7.6.8: d[y][x] = f[y][x] + p[y][x], saturated to 0
/// to 255. 200 + 100 saturates to 255, 10 - 40 to 0, 10 + 40 is 50,
/// and an uncoded block's zero residual leaves the prediction, which is
/// what makes a skipped macroblock decode to its prediction.
#[test]
fn the_final_add_saturates() -> Result<(), VideoError> {
    let prediction = [200u8, 10, 10, 10];
    let residual = [100i32, -40, 40, 0];
    let mut decoded = [0u8; 4];
    add_residual(&prediction, &residual, &mut decoded)?;
    assert_eq!(decoded, [255, 0, 50, 10], "7.6.8's saturation to 0 to 255");
    Ok(())
}

/// AC3, odd negative vectors, 7.6.4. `int_vec[t] = vector DIV 2` is
/// 4.1's division toward minus infinity, so a leftward or upward half
/// sample reads the sample before the base and the base, never the base
/// and the one after. Truncating division moves every such read one
/// sample right or down, which each gold below rejects.
#[test]
fn odd_negative_vectors_divide_toward_minus_infinity() -> Result<(), VideoError> {
    let reference = reference_5x5();
    let plane = Plane::frame(&reference, 5, 5)?;
    let mut one = [0u8; 1];
    // (-1, 0) at (1, 0): int_vec[0] = -1 DIV 2 = -1 and half_flag[0] is
    // set, so the base column is 1 - 1 = 0 and the two taps are (0, 0)
    // and (1, 0), 10 and 21: (10 + 21) // 2 = 15.5 -> 16. Truncation
    // takes -1 / 2 = 0 and reads 21 and 35, (21 + 35) // 2 = 28.
    predict_block(
        &plane,
        1,
        0,
        MotionVector {
            horizontal: -1,
            vertical: 0,
        },
        1,
        1,
        &mut one,
    )?;
    assert_eq!(one, [16], "(-1, 0) at (1, 0) reads 10 and 21, 16");
    // (-3, 0) at (2, 0): int_vec[0] = -3 DIV 2 = -2, half set, base
    // column 0, taps 10 and 21: (10 + 21) // 2 = 16. Truncation takes
    // -3 / 2 = -1, reads 21 and 35, 28.
    predict_block(
        &plane,
        2,
        0,
        MotionVector {
            horizontal: -3,
            vertical: 0,
        },
        1,
        1,
        &mut one,
    )?;
    assert_eq!(one, [16], "(-3, 0) at (2, 0) reads 10 and 21, 16");
    // (0, -3) at (0, 2): int_vec[1] = -3 DIV 2 = -2, half set, base row
    // 0, taps (0, 0) and (0, 1), 10 and 30: (10 + 30) // 2 = 20.
    // Truncation takes -1, reads rows 1 and 2, (30 + 40) // 2 = 35.
    predict_block(
        &plane,
        0,
        2,
        MotionVector {
            horizontal: 0,
            vertical: -3,
        },
        1,
        1,
        &mut one,
    )?;
    assert_eq!(one, [20], "(0, -3) at (0, 2) reads 10 and 30, 20");
    // (-1, -1) at (1, 1), a 2 by 2 block: both int_vec are -1 and both
    // halves are set, so sample (i, j) sums the four full samples from
    // base (i, j). (0, 0): (10+21+30+34)//4 = 95//4 = 23.75 -> 24.
    // (1, 0): (21+35+34+0)//4 = 90//4 = 22.5 -> 23. (0, 1):
    // (30+34+40+41)//4 = 145//4 = 36.25 -> 36. (1, 1): (34+0+41+2)//4 =
    // 77//4 = 19.25 -> 19. Truncation bases each sample at (1 + i, 1 + j)
    // and gives 19, 2, 33, 24.
    let mut block = [0u8; 4];
    predict_block(
        &plane,
        1,
        1,
        MotionVector {
            horizontal: -1,
            vertical: -1,
        },
        2,
        2,
        &mut block,
    )?;
    assert_eq!(
        block,
        [24, 23, 36, 19],
        "(-1, -1) at (1, 1) bases at (0, 0)"
    );
    Ok(())
}

/// Table 7-11 in full, through 7.6.3.6's derivation, with Table 7-12's
/// shift. Every row uses vector'[0][0] = (3, 5) and dmvector (0, 0), so
/// the scaled products are odd and the `//` of 4.1 rounds each half
/// away from zero: m 1 gives (3 // 2, 5 // 2) = (R(1.5), R(2.5)) =
/// (2, 3) and m 3 gives (9 // 2, 15 // 2) = (R(4.5), R(7.5)) = (5, 8).
/// The vertical then adds e, -1 when the reference field is the bottom
/// (e[1][0]) and +1 when it is the top (e[0][1]).
///
/// - Frame, top_field_first 1, predicting the top field: m[1][0] = 1,
///   e[1][0] = -1, so (2, 3 - 1) = (2, 2).
/// - Frame, top_field_first 1, predicting the bottom field: m[0][1] = 3,
///   e[0][1] = +1, so (5, 8 + 1) = (5, 9).
/// - Frame, top_field_first 0, predicting the top field: m[1][0] = 3,
///   e[1][0] = -1, so (5, 8 - 1) = (5, 7).
/// - Frame, top_field_first 0, predicting the bottom field: m[0][1] = 1,
///   e[0][1] = +1, so (2, 3 + 1) = (2, 4).
/// - Top field picture: m[1][0] = 1, e[1][0] = -1, (2, 2), whatever
///   top_field_first says.
/// - Bottom field picture: m[0][1] = 1, e[0][1] = +1, (2, 4), whatever
///   top_field_first says.
///
/// Swapping a frame row's two entries, ignoring top_field_first or
/// giving a field picture the distance 3 each moves at least one row.
#[test]
fn table_7_11_field_distances_are_each_pinned() -> Result<(), VideoError> {
    let encoded = MotionVector {
        horizontal: 3,
        vertical: 5,
    };
    let zero = MotionVector {
        horizontal: 0,
        vertical: 0,
    };
    let rows = [
        (PictureStructure::Frame, true, FieldParity::Top, (2, 2)),
        (PictureStructure::Frame, true, FieldParity::Bottom, (5, 9)),
        (PictureStructure::Frame, false, FieldParity::Top, (5, 7)),
        (PictureStructure::Frame, false, FieldParity::Bottom, (2, 4)),
        (PictureStructure::TopField, true, FieldParity::Top, (2, 2)),
        (PictureStructure::TopField, false, FieldParity::Top, (2, 2)),
        (
            PictureStructure::BottomField,
            true,
            FieldParity::Bottom,
            (2, 4),
        ),
        (
            PictureStructure::BottomField,
            false,
            FieldParity::Bottom,
            (2, 4),
        ),
    ];
    for (structure, top_field_first, parity_pred, (horizontal, vertical)) in rows {
        let derived =
            dual_prime_opposite_vector(structure, top_field_first, parity_pred, encoded, zero)?;
        assert_eq!(
            derived,
            MotionVector {
                horizontal,
                vertical
            },
            "{structure:?} with top_field_first {top_field_first}, predicting the {parity_pred:?} field"
        );
    }
    Ok(())
}

/// 7.6.3.6 on a negative odd product. The `//` of 4.1 rounds halves away
/// from zero on both signs, so -3 // 2 = R(-1.5) = -2, where rounding
/// halves up gives -1 and truncation gives -1.
///
/// - Top field picture, m[1][0] = 1, e[1][0] = -1, vector'[0][0] =
///   (-3, -3), dmvector (0, 0): (-3 // 2, -3 // 2 - 1) = (-2, -3).
///   Rounding halves up gives (-1, -2).
/// - Frame picture, top_field_first 1, predicting the bottom field,
///   m[0][1] = 3, e[0][1] = +1, vector'[0][0] = (-1, -1), dmvector
///   (1, -1): the products are -3, so (-2 + 1, -2 + 1 - 1) = (-1, -2).
///   Rounding halves up gives (0, -1).
#[test]
fn dual_prime_rounds_a_negative_half_away_from_zero() -> Result<(), VideoError> {
    let derived = dual_prime_opposite_vector(
        PictureStructure::TopField,
        true,
        FieldParity::Top,
        MotionVector {
            horizontal: -3,
            vertical: -3,
        },
        MotionVector {
            horizontal: 0,
            vertical: 0,
        },
    )?;
    assert_eq!(
        derived,
        MotionVector {
            horizontal: -2,
            vertical: -3
        },
        "(-3 // 2, -3 // 2 - 1) = (-2, -3)"
    );
    let derived = dual_prime_opposite_vector(
        PictureStructure::Frame,
        true,
        FieldParity::Bottom,
        MotionVector {
            horizontal: -1,
            vertical: -1,
        },
        MotionVector {
            horizontal: 1,
            vertical: -1,
        },
    )?;
    assert_eq!(
        derived,
        MotionVector {
            horizontal: -1,
            vertical: -2
        },
        "(-3 // 2 + 1, -3 // 2 + 1 - 1) = (-1, -2)"
    );
    Ok(())
}

/// Chrominance dual prime, 7.6.3.7 with 7.6.3.6 and 7.6.7.4. 7.6.3.7
/// scales every luminance vector, "for all r, s and t", so the derived
/// vector'[2] is scaled after it is derived. A 4:2:0 top field picture
/// with vector'[0][0] = (0, 2) and dmvector (0, 1): m[1][0] = 1 and
/// e[1][0] = -1 derive (0 // 2 + 0, 2 // 2 - 1 + 1) = (0, 1). The
/// chrominance same-parity vector is (0 / 2, 2 / 2) = (0, 1) and the
/// chrominance opposite-parity vector is (0 / 2, 1 / 2) = (0, 0),
/// truncating. Deriving from the scaled (0, 1) instead gives
/// (0, 1 // 2 - 1 + 1) = (0, R(0.5)) = (0, 1), a different vector.
///
/// The chrominance reference is 4 wide and 8 tall, value
/// `row * 4 + column`. The same-parity read of the top field with
/// (0, 1) is a vertical half over field rows 0 and 1, frame rows 0 and
/// 2: (0 + 8) // 2 = 4 and (1 + 9) // 2 = 5. The opposite-parity read
/// of the bottom field with (0, 0) is field row 0, frame row 1: 4 and
/// 5. The combination is (4 + 4) // 2 = 4 and (5 + 5) // 2 = 5. With
/// the wrongly derived (0, 1) the opposite read is over frame rows 1
/// and 3, (4 + 12) // 2 = 8 and (5 + 13) // 2 = 9, and the combination
/// would be (4 + 8) // 2 = 6 and (5 + 9) // 2 = 7.
#[test]
fn chroma_dual_prime_scales_the_derived_vector() -> Result<(), VideoError> {
    let reference = frame(4, 8);
    let top = Plane::field(&reference, 4, 8, FieldParity::Top)?;
    let bottom = Plane::field(&reference, 4, 8, FieldParity::Bottom)?;
    let encoded = MotionVector {
        horizontal: 0,
        vertical: 2,
    };
    let dmvector = MotionVector {
        horizontal: 0,
        vertical: 1,
    };
    let derived = dual_prime_opposite_vector(
        PictureStructure::TopField,
        true,
        FieldParity::Top,
        encoded,
        dmvector,
    )?;
    assert_eq!(
        derived,
        MotionVector {
            horizontal: 0,
            vertical: 1
        },
        "(0 // 2 + 0, 2 // 2 - 1 + 1) = (0, 1)"
    );
    let same = chroma_vector(encoded, ChromaFormat::Chroma420);
    let opposite = chroma_vector(derived, ChromaFormat::Chroma420);
    assert_eq!(
        opposite,
        MotionVector {
            horizontal: 0,
            vertical: 0
        },
        "chroma of the derived (0, 1) is (0, 1 / 2) = (0, 0)"
    );
    let misordered = dual_prime_opposite_vector(
        PictureStructure::TopField,
        true,
        FieldParity::Top,
        same,
        dmvector,
    )?;
    assert_eq!(
        misordered,
        MotionVector {
            horizontal: 0,
            vertical: 1
        },
        "the derivation of the scaled (0, 1) is (0, 1), not the (0, 0) 7.6.3.7 asks for"
    );
    let mut prediction = [0u8; 2];
    dual_prime_prediction(&top, &bottom, 0, 0, same, opposite, 2, 1, &mut prediction)?;
    assert_eq!(
        prediction,
        [4, 5],
        "(4 + 4) // 2 = 4 and (5 + 5) // 2 = 5, not the misordered 6 and 7"
    );
    Ok(())
}

/// The one coded delta outside [low : high], 7.6.3.1. motion_code +16
/// gives delta +16 f, one past high = 16 f - 1, and it differs from the
/// in-range -16 f by exactly range = 32 f, so the wrap reconstructs the
/// vector either delta gives.
///
/// - f_code 1, f 1, high 15: motion_code 16 on predictor 15 is 31, past
///   high, so 31 - 32 = -1, the vector predictor 15 with delta -16
///   gives.
/// - f_code 2, f 2, high 31: motion_code 16 with residual 1 gives
///   delta (16 - 1) * 2 + 1 + 1 = 32, and on predictor 0 that is 32,
///   past high, so 32 - 64 = -32, the vector delta -32 gives.
#[test]
fn a_delta_of_sixteen_f_wraps_like_minus_sixteen_f() -> Result<(), VideoError> {
    let decoded = reconstruct_vector(
        1,
        16,
        0,
        15,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (-1, -1), "15 + 16 = 31 wraps to 31 - 32 = -1");
    let decoded = reconstruct_vector(
        2,
        16,
        1,
        0,
        MvFormat::Frame,
        Component::Horizontal,
        PictureStructure::Frame,
    )?;
    assert_eq!(decoded, (-32, -32), "0 + 32 wraps to 32 - 64 = -32");
    Ok(())
}
