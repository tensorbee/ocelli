//! AC5 of the F-242 plan: IDCT accuracy, Rec. ITU-T H.262 (02/2000) 7.5 and
//! Annex A, printed pp. 119 to 120.
//!
//! The reference here is the saturated mathematical integer-number IDCT
//! f''(x, y) that Annex A defines, computed in this file straight from the
//! double sum of the definition and never from the implementation under
//! test, which is separable. The rounding is Annex A's, to the nearest
//! integer with half-integers away from zero, and the saturation is Annex
//! A's, to -256 through 255.
//!
//! Like the groundwork records, the DC-only inputs of 2047, -2048, 4096 and
//! -4096 are raw transform-helper inputs, not post-reconstruction decoder
//! blocks: mismatch control and saturation act on coefficients before the
//! IDCT, so no decoder block reaches the IDCT outside -2048 to 2047, and the
//! two larger magnitudes exist only to exercise the transform helper and
//! requirement 3's outer arms.

use ocelli_codec::video::mpeg2::idct::idct;

/// Annex A's `C(u)`: 1/sqrt(2) at index 0 and 1 otherwise.
fn c(index: usize) -> f64 {
    if index == 0 {
        std::f64::consts::FRAC_1_SQRT_2
    } else {
        1.0
    }
}

/// The angle (2x + 1) u pi / 16 of Annex A's cosines, for x and u of 0 to 7,
/// so the product fits a u32 exactly.
fn angle(x: usize, u: usize) -> f64 {
    let product = u32::try_from((2 * x + 1) * u).unwrap_or_default();
    f64::from(product) * std::f64::consts::PI / 16.0
}

/// One coefficient of the block at F[v][u], raster order, bounds checked.
fn coefficient(block: &[i32; 64], v: usize, u: usize) -> f64 {
    f64::from(block.get(v * 8 + u).copied().unwrap_or(0))
}

/// The double sum of Annex A's definition at one output sample, in f64.
fn real_idct_at(block: &[i32; 64], x: usize, y: usize) -> f64 {
    let mut sum = 0.0;
    for v in 0..8usize {
        for u in 0..8usize {
            sum += c(u) * c(v) * coefficient(block, v, u) * angle(x, u).cos() * angle(y, v).cos();
        }
    }
    // 2/N is one quarter at N = 8.
    sum * 0.25
}

/// Annex A's round(): to the nearest integer, half-integers away from zero.
fn round(value: f64) -> f64 {
    value.round()
}

/// An integral `f64` as an `i32`. Every caller passes a rounded value whose
/// range it has already bounded, inside -384 to 383 at the widest, so the
/// cast neither truncates nor saturates. `std` has no fallible `f64` to
/// `i32` conversion.
#[allow(clippy::cast_possible_truncation)]
fn integral(value: f64) -> i32 {
    value as i32
}

/// Annex A's saturate(): clamped to -256 through 255. The value is an
/// integer inside that range when the last arm runs, so the conversion
/// cannot fail.
fn saturate(rounded: f64) -> i32 {
    if rounded > 255.0 {
        255
    } else if rounded < -256.0 {
        -256
    } else {
        integral(rounded)
    }
}

/// The saturated mathematical integer-number IDCT f''(x, y), Annex A's
/// reference form, computed per output sample from the double sum of the
/// definition and never from the implementation under test.
fn saturated_reference(block: &[i32; 64]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for (position, slot) in out.iter_mut().enumerate() {
        let y = position / 8;
        let x = position % 8;
        *slot = saturate(round(real_idct_at(block, x, y)));
    }
    out
}

/// The mathematical integer-number IDCT f'(x, y), Annex A's rounded but
/// unsaturated form, for requirement 3's precondition.
fn mathematical_integer(block: &[i32; 64]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for (position, slot) in out.iter_mut().enumerate() {
        let y = position / 8;
        let x = position % 8;
        // The caller asserts the precondition that every value here lies in
        // -384 to 383, so the conversion cannot fail.
        *slot = integral(round(real_idct_at(block, x, y)));
    }
    out
}

/// A block with F[v][u] set in raster order.
fn block(v: usize, u: usize, value: i32) -> [i32; 64] {
    let mut block = [0i32; 64];
    if let Some(slot) = block.get_mut(v * 8 + u) {
        *slot = value;
    }
    block
}

/// The groundwork's DC row: F(0, 0) = 1024 gives 1024 / 8 = 128.0 in all 64
/// positions. Rejects a wrong normalization, such as 1024 or 16.
#[test]
fn a_dc_block_spreads_evenly() {
    let out = idct(&block(0, 0, 1024));
    assert!(out.iter().all(|value| *value == 128), "{out:?}");
}

/// The groundwork's single AC row at F(1, 0) = 8, meaning u = 1 and v = 0, so
/// the block varies along x only and every row is the same. With the C(0)
/// factor the row is sqrt(2) * cos((2x + 1) pi / 16), which is 1.3870398453,
/// 1.1758756024, 0.7856949584, 0.2758993793 and the symmetric negatives,
/// rounding to 1, 1, 1, 0, 0, -1, -1, -1. Rejects omitting C(0), which gives
/// 2 * cos((2x + 1) pi / 16) and the row 2, 2, 1, 0, 0, -1, -2, -2, and a
/// fast IDCT adopted without the Annex A test.
#[test]
fn a_single_ac_at_level_8_rounds_to_the_groundwork_row() {
    // F(1, 0) in the formula's argument order is array position [v][u] =
    // [0][1], raster index 1.
    let out = idct(&block(0, 1, 8));
    let expected = [1, 1, 1, 0, 0, -1, -1, -1];
    for (y, row) in out.chunks(8).enumerate() {
        assert_eq!(row, &expected, "row {y}");
    }
}

/// The groundwork's single AC row at F(1, 0) = 3: 3 * sqrt(2) / 8 *
/// cos((2x + 1) pi / 16) is 0.5201399, 0.4409534, 0.2946356, 0.1034623 and
/// the symmetric negatives, rounding to 1, 0, 0, 0, 0, 0, 0, -1. Rejects
/// rounding after each pass, which rounds the first-pass intermediate and
/// loses both edges of the row.
#[test]
fn a_single_ac_at_level_3_keeps_its_edges() {
    let out = idct(&block(0, 1, 3));
    let expected = [1, 0, 0, 0, 0, 0, 0, -1];
    for (y, row) in out.chunks(8).enumerate() {
        assert_eq!(row, &expected, "row {y}");
    }
}

/// The groundwork's stress rows: a DC of 4096 rounds to 512 and saturates to
/// 255, and -4096 to -256, at every position. Rejects clamping at plus and
/// minus 256 and an output range of -255 to 255.
#[test]
fn the_stress_dcs_saturate_to_the_annex_a_range() {
    let out = idct(&block(0, 0, 4096));
    assert!(out.iter().all(|value| *value == 255), "{out:?}");
    let out = idct(&block(0, 0, -4096));
    assert!(out.iter().all(|value| *value == -256), "{out:?}");
}

/// The groundwork's decoder-domain rows: a DC of 2047 gives 2047 / 8 =
/// 255.875, which rounds to 256 and saturates to 255, and a DC of -2048
/// gives -256 and stays there. Rejects leaving the rounded 256 unsaturated
/// and an output range of -255 to 255.
#[test]
fn the_decoder_domain_dcs_round_then_saturate() {
    let out = idct(&block(0, 0, 2047));
    assert!(out.iter().all(|value| *value == 255), "{out:?}");
    let out = idct(&block(0, 0, -2048));
    assert!(out.iter().all(|value| *value == -256), "{out:?}");
}

/// Annex A requirement 4, printed p. 120. The set F is the 4096 blocks
/// Bi with Bi[0][0] = i - 2048, Bi[7][7] = 1 when Bi[0][0] is even and 0
/// when it is odd, and every other coefficient 0. For each block the output
/// f[y][x] shall satisfy |f[y][x] - f''(x, y)| <= 1, and requirement 1
/// bounds every value in -256 to 255. The statistic asserted against its
/// limit is the peak error over all 4096 blocks, limit 1.
#[test]
fn the_4096_dc_blocks_meet_the_peak_error_limit() {
    let mut peak = 0i64;
    for i in 0..4096i32 {
        let mut input = [0i32; 64];
        if let Some(slot) = input.get_mut(0) {
            *slot = i - 2048;
        }
        if i % 2 == 0
            && let Some(slot) = input.get_mut(63)
        {
            *slot = 1;
        }
        let reference = saturated_reference(&input);
        let out = idct(&input);
        for (got, want) in out.iter().zip(reference.iter()) {
            assert!((-256..=255).contains(got), "requirement 1: {got} at i {i}");
            let error = i64::from(*got) - i64::from(*want);
            peak = peak.max(error.abs());
        }
    }
    assert!(peak <= 1, "requirement 4: peak error {peak} over set F");
}

/// Annex A requirement 3, printed p. 119, the bounded-input rule. It applies
/// when every value of f'(x, y) lies in -384 to 383: f'[x, y] above 256 must
/// come out as 255, f' below -257 as -256, and for f' inside -257 to 256 the
/// absolute difference between f[y][x] and f''(x, y) shall not exceed 2. The
/// DC-only inputs here are raw transform-helper inputs, so the outer arms
/// are reachable, which no decoder-domain block reaches.
#[test]
fn the_bounded_input_rule_holds() {
    // f' = DC / 8 for a DC-only block, so DC 2600 gives f' 325, above 256
    // and inside 383, and every value of f' is in -384 to 383.
    let out = idct(&block(0, 0, 2600));
    assert!(out.iter().all(|value| *value == 255), "{out:?}");
    let out = idct(&block(0, 0, -2600));
    assert!(out.iter().all(|value| *value == -256), "{out:?}");
    // DC 2047 gives f' 256, inside -257 to 256, where the error bound is 2.
    // DC -2040 gives f' -255, inside the same arm.
    for dc in [2047, -2040] {
        let input = block(0, 0, dc);
        let reference = saturated_reference(&input);
        let out = idct(&input);
        for (got, want) in out.iter().zip(reference.iter()) {
            let error = (i64::from(*got) - i64::from(*want)).abs();
            assert!(error <= 2, "requirement 3: error {error} at DC {dc}");
        }
    }
    // A block with a small AC keeps all 64 values of f' inside -384 to 383,
    // and the separable output stays within 2 of the reference everywhere.
    let mut input = block(0, 0, 1024);
    if let Some(slot) = input.get_mut(1) {
        *slot = 64;
    }
    if let Some(slot) = input.get_mut(8) {
        *slot = -64;
    }
    let reference = saturated_reference(&input);
    let primes = mathematical_integer(&input);
    assert!(
        primes.iter().all(|value| (-384..=383).contains(value)),
        "the precondition holds: {primes:?}"
    );
    let out = idct(&input);
    for (got, want) in out.iter().zip(reference.iter()) {
        let error = (i64::from(*got) - i64::from(*want)).abs();
        assert!(error <= 2, "requirement 3: error {error}");
    }
}

/// Annex A requirement 1 over the groundwork's whole fixture set: every
/// output value of every block tested here lies in -256 to 255. The ranges
/// asserted row by row above make the same claim for their inputs.
#[test]
fn every_output_stays_inside_the_annex_a_range() {
    let mut inputs = Vec::new();
    for dc in [
        -4096, -2048, -1536, -1024, -8, -1, 0, 1, 8, 512, 1024, 2047, 4096,
    ] {
        inputs.push(block(0, 0, dc));
    }
    inputs.push(block(0, 1, 8));
    inputs.push(block(0, 1, 3));
    inputs.push(block(1, 0, -5));
    inputs.push(block(7, 7, 2047));
    for input in &inputs {
        for value in idct(input) {
            assert!((-256..=255).contains(&value), "{value} of {input:?}");
        }
    }
}
