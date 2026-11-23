//! AC1 of the F-242 plan: inverse quantisation, Rec. ITU-T H.262 (02/2000)
//! 7.4, against hand-computed values.
//!
//! No expected value here comes from running the code. Each one is worked by
//! hand in the comment above its assertion from the transcribed formula of
//! 7.4.2.3, the saturation of 7.4.3 and the mismatch control of 7.4.4 and
//! 7.4.5, using the worked values of `docs/lld/codecs.md`'s F-242 section.
//! The arithmetic of 4.1 that the formula turns on: `/` truncates toward
//! zero, and `Sign(0)` is 0.

use ocelli_codec::video::mpeg2::quant::{
    DEFAULT_INTRA_WEIGHTS, DEFAULT_NON_INTRA_WEIGHTS, intra_dc_mult, inverse_quantise,
    quantiser_scale,
};

/// A zero block, for rows that code one coefficient into it.
fn zero_block() -> [i32; 64] {
    [0; 64]
}

/// 7.4.1. An intra DC at `intra_dc_precision` 0, QF[0][0] = 100:
/// F''[0][0] = intra_dc_mult * QF[0][0] = 8 * 100 = 800, inside the clamp
/// range, so saturation and mismatch leave it. Precision 1 gives 4 * 100 =
/// 400 and precision 3 gives 1 * 100 = 100, Table 7-4. Rejects weighting the
/// DC by W or quantiser_scale, dividing by intra_dc_mult instead of
/// multiplying, and reading Table 7-4's field values as bit counts.
#[test]
fn the_intra_dc_follows_table_7_4() {
    assert_eq!(intra_dc_mult(0), Some(8), "8 bits");
    assert_eq!(intra_dc_mult(1), Some(4), "9 bits");
    assert_eq!(intra_dc_mult(2), Some(2), "10 bits");
    assert_eq!(intra_dc_mult(3), Some(1), "11 bits");
    assert_eq!(intra_dc_mult(4), None, "the field is 2 bits");
    let mut qf = zero_block();
    qf[0] = 100;
    for (mult, expected) in [(8, 800), (4, 400), (1, 100)] {
        let f = inverse_quantise(&qf, true, mult, 112, &DEFAULT_INTRA_WEIGHTS);
        assert_eq!(f[0], expected, "intra_dc_mult {mult}");
    }
}

/// 7.4.4 with the DC inside the parity sum. An intra block with
/// intra_dc_precision 3 and QF[0][0] = 1 and no AC coded: F'[0][0] = 1 * 1 =
/// 1, the sum of all 64 F' is 1, odd, so no correction happens and F[7][7]
/// stays 0. Rejects excluding the DC from the parity sum, which would make
/// the sum 0, even, and toggle the even F'[7][7] to 1.
#[test]
fn the_dc_is_inside_the_parity_sum() {
    let mut qf = zero_block();
    qf[0] = 1;
    let f = inverse_quantise(&qf, true, 1, 4, &DEFAULT_INTRA_WEIGHTS);
    assert_eq!(f[0], 1, "11-bit precision gives intra_dc_mult 1");
    assert_eq!(f[63], 0, "an odd sum corrects nothing");
}

/// 7.4.2.3 with the sign term. A non-intra coefficient under the default
/// non-intra matrix, W = 16, with q_scale_type 0, code 2, so
/// quantiser_scale = 2 * 2 = 4 by Table 7-6, and QF[v][u] = -1 at v 0, u 1:
/// F'' = ((2 * -1) + Sign(-1)) * 16 * 4 / 32 = (-2 + -1) * 64 / 32 = -6
/// exactly. Rejects a missing sign term, which would give -4.
#[test]
fn the_non_intra_sign_term_is_inside_the_formula() {
    let mut qf = zero_block();
    qf[1] = -1;
    assert_eq!(quantiser_scale(false, 2), Some(4), "code 2");
    let f = inverse_quantise(&qf, false, 8, 4, &DEFAULT_NON_INTRA_WEIGHTS);
    assert_eq!(f[1], -6);
    // One coded coefficient of -6 makes the sum -6, which is even, so the
    // zero corner gains 1 by 7.4.4.
    assert_eq!(f[63], 1);
}

/// 7.4.2.3 against a division implemented as an arithmetic shift. An intra AC
/// coefficient under a loaded matrix with W[0][1] = 19, q_scale_type 0, code
/// 1, so quantiser_scale = 2, and QF[v][u] = -1 at v 0, u 1:
/// F'' = ((2 * -1) + 0) * 19 * 2 / 32 = -76 / 32 = -2.375, truncated toward
/// zero to -2.
/// Truncation toward minus infinity would give -3.
#[test]
fn the_division_truncates_toward_zero() {
    let mut qf = zero_block();
    qf[1] = -1;
    let mut weights = [16i32; 64];
    weights[1] = 19;
    assert_eq!(quantiser_scale(false, 1), Some(2), "code 1");
    let f = inverse_quantise(&qf, true, 8, 2, &weights);
    assert_eq!(f[1], -2);
}

/// 7.4.3 at both bounds, against a symmetric bound. A non-intra block with a
/// loaded matrix W[0][1] = 83, q_scale_type 0, code 31, so
/// quantiser_scale = 62, and QF = 26 at v 0, u 1: F'' = ((2 * 26) + 1) * 83 *
/// 62 / 32 = 53 * 83 * 62 / 32 = 272738 / 32 = 8523.0625, truncated to 8523,
/// saturated to 2047. QF = -26 gives -272738 / 32, which truncates toward
/// zero to -8523 and saturates to -2048. The saturated value of -2048 is one
/// past a symmetric -2047 bound.
#[test]
fn saturation_is_asymmetric() {
    let mut weights = [16i32; 64];
    weights[1] = 83;
    assert_eq!(quantiser_scale(false, 31), Some(62), "code 31");
    let mut qf = zero_block();
    qf[1] = 26;
    let f = inverse_quantise(&qf, false, 8, 62, &weights);
    assert_eq!(f[1], 2047, "8523 saturates to the positive bound");
    // The sum is the saturated 2047, odd, so no correction moves anything.
    assert_eq!(f[63], 0);
    let mut qf = zero_block();
    qf[1] = -26;
    let f = inverse_quantise(&qf, false, 8, 62, &weights);
    assert_eq!(f[1], -2048, "the negative bound is one lower");
    // The sum is the saturated -2048, even, so the corner, whose F' is the
    // even 0, gains 1.
    assert_eq!(f[63], 1, "7.4.4 corrects F[7][7] after a saturated block");
}

/// 7.4.4 on coefficient 63, the corner itself. A non-intra block with only
/// coefficient 63 coded, W = 16, quantiser_scale 4, QF[63] = 2: F'' = ((2 *
/// 2) + 1) * 16 * 4 / 32 = 5 * 64 / 32 = 10. The sum of all 64 F' is 10,
/// even, and F'[63] is even, so F[63] = 10 + 1 = 11. Rejects mismatch on the
/// wrong coefficient, correction when the sum is odd, and subtracting from an
/// even F'[63].
#[test]
fn mismatch_control_corrects_an_even_sum_at_the_corner() {
    let mut qf = zero_block();
    qf[63] = 2;
    let f = inverse_quantise(&qf, false, 8, 4, &DEFAULT_NON_INTRA_WEIGHTS);
    assert_eq!(f[63], 11);
    for (n, value) in f.iter().enumerate().take(63) {
        assert_eq!(*value, 0, "coefficient {n} stays zero");
    }
}

/// 7.4.5's common loop with a non-linear scale. An intra block with
/// q_scale_type 1, code 1, so quantiser_scale = 1, intra_dc_precision 0 with
/// DC QF = 0, and two AC coefficients of 1 under a loaded matrix with
/// W[0][1] = 19 and W[7][7] = 83: F'[0][0] = 8 * 0 = 0, F'[0][1] = (2 * 1 +
/// 0) * 19 * 1 / 32 = 38 / 32 = 1.1875, truncated to 1, and F'[7][7] = (2 *
/// 1 + 0) * 83 * 1 / 32 = 166 / 32 = 5.1875, truncated to 5. The sum 0 + 1 +
/// 5 = 6 is even and F'[7][7] is odd, so F[7][7] = 5 - 1 = 4, and the DC
/// stays 0. Rejects the ISO/IEC 11172-2 form, which would add 1 and give 6,
/// correction applied to the DC, and no correction at all.
#[test]
fn the_summary_loop_covers_every_coefficient() {
    let mut qf = zero_block();
    qf[1] = 1;
    qf[63] = 1;
    let mut weights = DEFAULT_INTRA_WEIGHTS;
    weights[1] = 19;
    assert_eq!(quantiser_scale(true, 1), Some(1), "code 1");
    let f = inverse_quantise(&qf, true, 8, 1, &weights);
    assert_eq!(f[0], 0, "a DC QF of 0 reconstructs to 0");
    assert_eq!(f[1], 1, "38 / 32 truncates to 1");
    assert_eq!(
        f[63], 4,
        "166 / 32 truncates to 5, then the even sum corrects it"
    );
}

/// Table 7-6's non-linear column against a linear reading. A non-intra block
/// with q_scale_type 1, code 26, so quantiser_scale = 72 by the table, W =
/// 16, QF = 1 at v 0, u 1: F'' = ((2 * 1) + 1) * 16 * 72 / 32 = 3 * 1152 /
/// 32 = 108. Reading the non-linear table as 2 * code gives 52 and the value
/// 78.
#[test]
fn the_non_linear_scale_follows_table_7_6() {
    let mut qf = zero_block();
    qf[1] = 1;
    assert_eq!(quantiser_scale(true, 26), Some(72), "code 26");
    let f = inverse_quantise(&qf, false, 8, 72, &DEFAULT_NON_INTRA_WEIGHTS);
    assert_eq!(f[1], 108);
    // The sum 108 is even, so the zero corner gains 1.
    assert_eq!(f[63], 1);
}
