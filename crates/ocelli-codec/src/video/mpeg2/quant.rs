//! Inverse quantisation, Rec. ITU-T H.262 (02/2000) 7.4.
//!
//! The operators of clause 4.1 (PDF p. 21) decide the arithmetic here. `/` is
//! integer division with truncation of the result toward zero, which is
//! Rust's `/` on `i32`, and the NOTE under 7.4.2.3 (printed p. 67) says the
//! reconstruction formula uses that operator. `Sign(x)` is 1 above zero, 0 at
//! zero and -1 below, 4.1, so a zero quantised coefficient reconstructs to
//! zero in a non-intra block. The DC multiplier of 7.4.1, the two
//! quantiser_scale mappings of Table 7-6 (printed p. 68), saturation of 7.4.3
//! to -2048 through 2047 and the mismatch control of 7.4.4 and 7.4.5
//! (printed p. 69) are transcribed in `docs/lld/codecs.md`'s F-242 section.

/// Table 7-4, printed p. 66: `intra_dc_mult` for each 2-bit
/// `intra_dc_precision` value, whose precisions 0 to 3 are 8, 9, 10 and 11
/// bits, Table 6-13, printed p. 49. The DC of an intra block escapes the
/// weighting matrix and the quantiser scale, and is reconstructed as
/// `F''[0][0] = intra_dc_mult * QF[0][0]`, 7.4.1.
///
/// None for a value the 2-bit field cannot carry, which the caller refuses.
pub fn intra_dc_mult(intra_dc_precision: u32) -> Option<i32> {
    match intra_dc_precision {
        0 => Some(8),
        1 => Some(4),
        2 => Some(2),
        3 => Some(1),
        _ => None,
    }
}

/// Table 7-6, printed p. 68: `quantiser_scale` for a 5-bit
/// `quantiser_scale_code` of 1 to 31. With `q_scale_type` 0 the mapping is
/// `2 * quantiser_scale_code`. With `q_scale_type` 1 it is the non-linear
/// column of the table. Code 0 is forbidden, 6.3.16, printed p. 55, so a code
/// outside 1 to 31 is None.
pub fn quantiser_scale(q_scale_type: bool, quantiser_scale_code: u32) -> Option<i32> {
    if quantiser_scale_code == 0 || quantiser_scale_code > 31 {
        return None;
    }
    if !q_scale_type {
        // 2 * code, code of at most 31, cannot overflow.
        return i32::try_from(quantiser_scale_code)
            .ok()
            .map(|code| code * 2);
    }
    // Indexed by the code itself, so slot 0 stays the forbidden 0.
    const NON_LINEAR: [i32; 32] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 44, 48, 52, 56,
        64, 72, 80, 88, 96, 104, 112,
    ];
    let index = usize::try_from(quantiser_scale_code).ok()?;
    Some(NON_LINEAR.get(index).copied().unwrap_or(0))
}

/// The default intra weighting matrix, 6.3.11, printed p. 51, in raster
/// order, row v then column u. Every matrix resets to it at each sequence
/// header code. The default non-intra matrix is all 16, 6.3.11.
pub const DEFAULT_INTRA_WEIGHTS: [i32; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34, //
    16, 16, 22, 24, 27, 29, 34, 37, //
    19, 22, 26, 27, 29, 34, 34, 38, //
    22, 22, 26, 27, 29, 34, 37, 40, //
    22, 26, 27, 29, 32, 35, 40, 48, //
    26, 27, 29, 32, 35, 40, 48, 58, //
    26, 27, 29, 34, 38, 46, 56, 69, //
    27, 29, 35, 38, 46, 56, 69, 83,
];

/// The default non-intra weighting matrix, all 16, 6.3.11, printed p. 51.
pub const DEFAULT_NON_INTRA_WEIGHTS: [i32; 64] = [16; 64];

/// Inverse quantises one block, 7.4, from the quantised coefficients
/// `qf[v * 8 + u]` in raster order through the weighting matrix
/// `weights[v * 8 + u]` selected by Table 7-5, printed p. 67. With 4:2:0,
/// which the Main profile fixes, intra blocks take w 0 and non-intra blocks
/// w 1, luminance and chrominance alike.
///
/// `intra_dc_mult` is the resolved Table 7-4 value for the picture's
/// `intra_dc_precision`, and `quantiser_scale` the resolved Table 7-6 value
/// for the slice or macroblock's `quantiser_scale_code`.
///
/// Every coefficient except the intra DC is reconstructed by 7.4.2.3,
/// `F''[v][u] = ((2 * QF[v][u] + k) * W[w][v][u] * quantiser_scale) / 32`,
/// where k is 0 for an intra block and `Sign(QF[v][u])` for a non-intra one.
/// The results are saturated to -2048 through 2047 by 7.4.3, printed p. 67.
/// Mismatch control, 7.4.4 and the summary of 7.4.5, printed p. 69, sums all
/// 64 saturated coefficients including the DC, and when the sum is even
/// corrects `F[7][7]` alone, subtracting 1 when it is odd and adding 1 when it
/// is even, which is the least significant bit of its two's complement
/// representation toggled. The NOTE under 7.4 says this differs from
/// ISO/IEC 11172-2's method.
pub fn inverse_quantise(
    qf: &[i32; 64],
    intra: bool,
    intra_dc_mult: i32,
    quantiser_scale: i32,
    weights: &[i32; 64],
) -> [i32; 64] {
    let mut f = [0i32; 64];
    let mut sum = 0i64;
    for (n, (quantised, weight)) in qf.iter().zip(weights.iter()).enumerate() {
        // Position n is v * 8 + u in raster order, so position 0 is the DC
        // F[0][0].
        let reconstructed = if intra && n == 0 {
            // 7.4.1: the DC sees neither the matrix nor the scale.
            intra_dc_mult * quantised
        } else {
            let k = if intra { 0 } else { quantised.signum() };
            // 7.4.2.3. The product of three values bounded by the
            // clause's own ranges fits an i32: QF of at most 2048 in
            // magnitude times 2, W of at most 255 and quantiser_scale of
            // at most 112 give about 2 * 2048 * 255 * 112, near 1.2e8.
            ((2 * quantised + k) * weight * quantiser_scale) / 32
        };
        // 7.4.3, the saturation to -2048 through 2047.
        let saturated = reconstructed.clamp(-2048, 2047);
        sum += i64::from(saturated);
        if let Some(slot) = f.get_mut(n) {
            *slot = saturated;
        }
    }
    // 7.4.4 and 7.4.5: the parity of the sum decides one correction, at
    // F[7][7] alone, on every block, intra included. sum of 64 values in
    // -2048..=2047 cannot overflow an i64.
    if sum % 2 == 0 {
        let corner = f[63];
        f[63] = if corner % 2 != 0 {
            corner - 1
        } else {
            corner + 1
        };
    }
    f
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_INTRA_WEIGHTS, DEFAULT_NON_INTRA_WEIGHTS, inverse_quantise, quantiser_scale,
    };

    /// Table 7-6's two columns, linear and non-linear, spot checked against
    /// the printed rows.
    #[test]
    fn quantiser_scale_follows_table_7_6() {
        assert_eq!(quantiser_scale(false, 0), None, "code 0 is forbidden");
        assert_eq!(quantiser_scale(false, 32), None, "5 bits only");
        assert_eq!(quantiser_scale(false, 2), Some(4));
        assert_eq!(quantiser_scale(false, 31), Some(62));
        assert_eq!(quantiser_scale(true, 1), Some(1));
        assert_eq!(quantiser_scale(true, 8), Some(8));
        assert_eq!(quantiser_scale(true, 9), Some(10));
        assert_eq!(quantiser_scale(true, 26), Some(72));
        assert_eq!(quantiser_scale(true, 31), Some(112));
    }

    /// A non-intra coefficient of 0 reconstructs to 0 through Sign, 4.1, so
    /// the parity sum sees only the coded coefficients. An all zero block
    /// still has its corner corrected, because its sum of 0 is even.
    #[test]
    fn a_zero_non_intra_coefficient_reconstructs_to_zero() {
        let qf = [0i32; 64];
        let f = inverse_quantise(&qf, false, 8, 4, &DEFAULT_NON_INTRA_WEIGHTS);
        assert_eq!(
            f[63], 1,
            "the even sum of an all zero block corrects the corner"
        );
    }

    /// The default intra matrix's first row and corner, 6.3.11.
    #[test]
    fn default_matrices_match_6_3_11() {
        assert_eq!(DEFAULT_INTRA_WEIGHTS[0], 8);
        assert_eq!(DEFAULT_INTRA_WEIGHTS[7], 34);
        assert_eq!(DEFAULT_INTRA_WEIGHTS[63], 83);
        assert!(DEFAULT_NON_INTRA_WEIGHTS.iter().all(|w| *w == 16));
    }

    /// The DC reconstruction ignores the quantiser scale and the matrix
    /// entirely, 7.4.1, whatever values they carry.
    #[test]
    fn the_intra_dc_sees_no_matrix_or_scale() {
        let mut qf = [0i32; 64];
        qf[0] = 100;
        let f = inverse_quantise(&qf, true, 8, 112, &DEFAULT_INTRA_WEIGHTS);
        assert_eq!(f[0], 800);
    }
}
