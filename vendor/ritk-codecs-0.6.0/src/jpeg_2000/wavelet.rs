//! Forward and inverse discrete wavelet transform — 5/3 reversible (lossless).
//!
//! # Specification (ISO 15444-1 Annex F)
//! The 5/3 integer lifting steps for the **inverse** 1-D transform are:
//!
//! **Step 1 (undo update / even synthesis)**:
//! ```text
//! x[2n]   = s[n] − floor((d[n−1] + d[n] + 2) / 4)
//! ```
//! **Step 2 (undo predict / odd synthesis)**:
//! ```text
//! x[2n+1] = d[n] + floor((x[2n] + x[2n+2]) / 2)
//! ```
//!
//! # Layout
//! Coefficients are stored in the standard **Mallat layout**: at each level the
//! current rectangle is split into LL (top-left), HL (top-right: x-high,
//! y-low), LH (bottom-left), and HH (bottom-right); the next level recurses on
//! the LL quadrant. Per level, synthesis interleaves and inverts rows first,
//! then columns (matching OpenJPEG's H-then-V order); analysis applies the
//! exact reverse (columns first, then rows).
//!
//! # Limitation
//! Reversible 5/3 only. The irreversible 9/7 wavelet (lossy) is tracked as
//! backlog item J2K-LOSSY-97.

use anyhow::{bail, Context, Result};

/// `ceil(n / 2^k)`, total for every `usize` input and exponent.
///
/// Zero maps to zero. For a nonzero value whose exponent is at least the
/// integer's bit width, the mathematical divisor `2^k` exceeds `n`, so the
/// ceiling is one; the power is never formed and the shift is never by the
/// width or more, which is the wasm32 boundary the decomposition field's
/// legal maximum of 32 reaches. Smaller exponents divide and take the
/// remainder, which cannot overflow the way the former
/// `n + 2^k - 1` numerator does at `n` near `usize::MAX`.
///
/// The decomposition-level refusal bounds the field at 32, so decode-path
/// exponents reach at most 32; this helper is nevertheless total for any
/// exponent so no caller can panic it on any input.
#[inline]
pub(crate) fn ceil_div_pow2(n: usize, k: u32) -> usize {
    if n == 0 {
        return 0;
    }
    if k >= usize::BITS {
        return 1;
    }
    let denominator = 1usize << k;
    n / denominator + usize::from(n % denominator != 0)
}

/// Apply N levels of the inverse 5/3 DWT to a row-major Mallat-layout buffer
/// in-place. After the call, `samples[y * width + x]` holds the reconstructed
/// DC-shifted integer sample for pixel `(x, y)`. The tile-component origin is
/// zero.
///
/// # Errors
/// Returns an error when the dimensions overflow or do not match
/// `samples.len()`, nonzero levels accompany a zero dimension, the
/// decomposition depth exceeds the platform geometry width, or the reusable
/// transform workspace length overflows.
pub fn inverse_dwt_5_3(
    samples: &mut [i32],
    width: usize,
    height: usize,
    num_levels: u8,
) -> Result<()> {
    inverse_dwt_5_3_at(samples, width, height, num_levels, 0, 0)
}

/// Apply N levels of the inverse 5/3 DWT to a row-major Mallat-layout buffer
/// whose tile-component spans `[tc_x0, tc_x0 + width) × [tc_y0, tc_y0 + height)`
/// on the reference grid.
///
/// # Errors
/// Returns the same errors as [`inverse_dwt_5_3`].
pub fn inverse_dwt_5_3_at(
    samples: &mut [i32],
    width: usize,
    height: usize,
    num_levels: u8,
    tc_x0: usize,
    tc_y0: usize,
) -> Result<()> {
    validate_transform_geometry(samples.len(), width, height, num_levels, "inverse_dwt_5_3")?;
    if num_levels == 0 {
        return Ok(());
    }

    let max_dimension = width.max(height);
    let mut workspace = transform_workspace(max_dimension, "inverse_dwt_5_3")?;
    let (buf, line) = workspace.split_at_mut(max_dimension);

    // Synthesise level by level from the coarsest rectangle up to full size.
    // Each level's rectangle is B-14's resolution domain of the tile-component,
    // and its start parity on each axis is the parity of the B-14 start
    // coordinate, which is what places the lows at even true coordinates per
    // F.3.3 and selects F.3.6's length-one rule.
    for lvl in (1..=u32::from(num_levels)).rev() {
        let n_x = b14_span(tc_x0, width, lvl - 1);
        let n_y = b14_span(tc_y0, height, lvl - 1);
        let i0_x = ceil_div_pow2(tc_x0, lvl - 1) % 2;
        let i0_y = ceil_div_pow2(tc_y0, lvl - 1) % 2;
        synth_2d_5_3_at(samples, width, n_x, n_y, i0_x, i0_y, buf, line);
    }
    Ok(())
}

/// Apply N levels of the forward 5/3 DWT to a row-major buffer in-place,
/// producing the Mallat coefficient layout consumed by [`inverse_dwt_5_3`].
/// The tile-component origin is zero.
///
/// # Errors
/// Returns an error when the dimensions overflow or do not match
/// `samples.len()`, nonzero levels accompany a zero dimension, the
/// decomposition depth exceeds the platform geometry width, or the reusable
/// transform workspace length overflows.
pub fn forward_dwt_5_3(
    samples: &mut [i32],
    width: usize,
    height: usize,
    num_levels: u8,
) -> Result<()> {
    forward_dwt_5_3_at(samples, width, height, num_levels, 0, 0)
}

/// Apply N levels of the forward 5/3 DWT over the tile-component spanning
/// `[tc_x0, tc_x0 + width) × [tc_y0, tc_y0 + height)` on the reference grid.
///
/// # Errors
/// Returns the same errors as [`forward_dwt_5_3`].
pub fn forward_dwt_5_3_at(
    samples: &mut [i32],
    width: usize,
    height: usize,
    num_levels: u8,
    tc_x0: usize,
    tc_y0: usize,
) -> Result<()> {
    validate_transform_geometry(samples.len(), width, height, num_levels, "forward_dwt_5_3")?;
    if num_levels == 0 {
        return Ok(());
    }

    let max_dimension = width.max(height);
    let mut workspace = transform_workspace(max_dimension, "forward_dwt_5_3")?;
    let (buf, line) = workspace.split_at_mut(max_dimension);

    for lvl in 1..=u32::from(num_levels) {
        let n_x = b14_span(tc_x0, width, lvl - 1);
        let n_y = b14_span(tc_y0, height, lvl - 1);
        let i0_x = ceil_div_pow2(tc_x0, lvl - 1) % 2;
        let i0_y = ceil_div_pow2(tc_y0, lvl - 1) % 2;
        analyse_2d_5_3_at(samples, width, n_x, n_y, i0_x, i0_y, buf, line);
    }
    Ok(())
}

/// B-14's reduced-resolution domain width of a tile-component spanning
/// `[tc0, tc0 + size)` at exponent `k`:
/// `ceil((tc0 + size)/2^k) - ceil(tc0/2^k)`.
#[inline]
fn b14_span(tc0: usize, size: usize, k: u32) -> usize {
    let x1 = tc0.saturating_add(size);
    ceil_div_pow2(x1, k) - ceil_div_pow2(tc0, k)
}

/// The number of true-even coordinates in a signal of length `n` starting at
/// true-coordinate parity `i0`: the lows of the level rectangle.
#[inline]
fn low_count(n: usize, i0: usize) -> usize {
    if i0 == 0 {
        n.div_ceil(2)
    } else {
        n / 2
    }
}

fn validate_transform_geometry(
    sample_count: usize,
    width: usize,
    height: usize,
    num_levels: u8,
    operation: &str,
) -> Result<()> {
    let expected = width
        .checked_mul(height)
        .with_context(|| format!("{operation}: width({width})×height({height}) overflows usize"))?;
    if sample_count != expected {
        bail!("{operation}: samples.len()={sample_count} != width({width})×height({height})");
    }
    if num_levels > 0 && (width == 0 || height == 0) {
        bail!("{operation}: nonzero decomposition levels require positive dimensions");
    }
    if u32::from(num_levels) > usize::BITS {
        bail!(
            "{operation}: decomposition levels ({num_levels}) exceed the {}-bit geometry limit",
            usize::BITS
        );
    }
    Ok(())
}

fn transform_workspace(max_dimension: usize, operation: &str) -> Result<Vec<i32>> {
    let workspace_len = max_dimension
        .checked_mul(2)
        .with_context(|| format!("{operation}: workspace length overflow"))?;
    Ok(vec![0i32; workspace_len])
}

// ── 2-D per-level passes ─────────────────────────────────────────────────────

/// One synthesis level on the `[0..n_y, 0..n_x]` rectangle (stride `stride`),
/// whose true-coordinate start parities are `i0_x` and `i0_y`: rows first
/// (interleave lows and highs to their true-coordinate parities → inverse
/// 1-D), then columns.
fn synth_2d_5_3_at(
    samples: &mut [i32],
    stride: usize,
    n_x: usize,
    n_y: usize,
    i0_x: usize,
    i0_y: usize,
    buf: &mut [i32],
    line: &mut [i32],
) {
    let sn_x = low_count(n_x, i0_x);
    let sn_y = low_count(n_y, i0_y);

    // Horizontal pass: each row holds [lows | highs] over [0, n_x).
    for y in 0..n_y {
        let row = &samples[y * stride..y * stride + n_x];
        interleave_at(row, sn_x, i0_x, &mut buf[..n_x]);
        idwt_1d_5_3_at(&mut buf[..n_x], i0_x);
        samples[y * stride..y * stride + n_x].copy_from_slice(&buf[..n_x]);
    }

    // Vertical pass: each column holds [lows | highs] over [0, n_y).
    for x in 0..n_x {
        for y in 0..n_y {
            line[y] = samples[y * stride + x];
        }
        interleave_at(&line[..n_y], sn_y, i0_y, &mut buf[..n_y]);
        idwt_1d_5_3_at(&mut buf[..n_y], i0_y);
        for y in 0..n_y {
            samples[y * stride + x] = buf[y];
        }
    }
}

/// One analysis level on the `[0..n_y, 0..n_x]` rectangle — the exact inverse
/// of [`synth_2d_5_3_at`]: columns first, then rows, de-interleaving the
/// lifted output into [low | high] halves.
fn analyse_2d_5_3_at(
    samples: &mut [i32],
    stride: usize,
    n_x: usize,
    n_y: usize,
    i0_x: usize,
    i0_y: usize,
    buf: &mut [i32],
    line: &mut [i32],
) {
    let sn_x = low_count(n_x, i0_x);
    let sn_y = low_count(n_y, i0_y);

    // Vertical pass.
    for x in 0..n_x {
        for y in 0..n_y {
            line[y] = samples[y * stride + x];
        }
        fdwt_1d_5_3_at(&mut line[..n_y], i0_y);
        deinterleave_at(&line[..n_y], sn_y, i0_y, &mut buf[..n_y]);
        for y in 0..n_y {
            samples[y * stride + x] = buf[y];
        }
    }

    // Horizontal pass.
    for y in 0..n_y {
        line[..n_x].copy_from_slice(&samples[y * stride..y * stride + n_x]);
        fdwt_1d_5_3_at(&mut line[..n_x], i0_x);
        deinterleave_at(&line[..n_x], sn_x, i0_x, &mut buf[..n_x]);
        samples[y * stride..y * stride + n_x].copy_from_slice(&buf[..n_x]);
    }
}

/// `[low half | high half] → interleaved with the lows at the offsets whose
/// true coordinate is even, i.e. the offsets congruent to `i0` modulo 2`.
#[inline]
fn interleave_at(halves: &[i32], sn: usize, i0: usize, out: &mut [i32]) {
    for (i, &v) in halves[..sn].iter().enumerate() {
        out[i0 + 2 * i] = v;
    }
    for (i, &v) in halves[sn..].iter().enumerate() {
        out[1 - i0 + 2 * i] = v;
    }
}

/// `interleaved (lows at offsets ≡ i0 mod 2) → [low half | high half]`.
#[inline]
fn deinterleave_at(inter: &[i32], sn: usize, i0: usize, out: &mut [i32]) {
    for i in 0..sn {
        out[i] = inter[i0 + 2 * i];
    }
    for i in 0..inter.len() - sn {
        out[sn + i] = inter[1 - i0 + 2 * i];
    }
}

// ── 1-D lifting kernels ───────────────────────────────────────────────────────

/// 1-D inverse 5/3 integer lifting (ISO 15444-1 §F.3.8.2) on an interleaved
/// buffer whose signal starts at true-coordinate parity `i0`: the lows sit at
/// the offsets congruent to `i0` modulo 2 and the even-coordinate lifting
/// steps apply there (F.3.3). Whole-sample-symmetric boundary extension.
fn idwt_1d_5_3_at(buf: &mut [i32], i0: usize) {
    let n = buf.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        // Corrected F.3.6: X(i0) = Y(i0) at an even true coordinate and
        // X(i0) = Y(i0)/2 at an odd one, exact in integers for an even Y.
        if i0 == 1 {
            buf[0] >>= 1;
        }
        return;
    }

    let sn = low_count(n, i0); // number of low samples
    let dn = n - sn; // number of high samples
    let low = |i: usize| i0 + 2 * i;
    let high = |i: usize| 1 - i0 + 2 * i;

    // Each phase reads only the opposite parity, so the consumed parity can
    // be overwritten in place without changing a later input.
    // Step 1: undo update — restore the low samples.
    // x[2i] = s[i] − floor((d[i−1] + d[i] + 2) / 4); the true-coordinate
    // neighbours of the i-th low are the (i−1)-th and i-th highs at i0 = 0
    // and the i-th and (i+1)-th at i0 = 1, clamped at the boundaries per the
    // periodic-symmetric extension.
    for i in 0..sn {
        let (dl, dr) = if i0 == 0 {
            (
                if i == 0 {
                    buf[high(0)]
                } else {
                    buf[high(i - 1)]
                },
                if i >= dn {
                    buf[high(dn - 1)]
                } else {
                    buf[high(i)]
                },
            )
        } else {
            (
                buf[high(i)],
                if i + 1 >= dn {
                    buf[high(dn - 1)]
                } else {
                    buf[high(i + 1)]
                },
            )
        };
        buf[low(i)] -= (dl + dr + 2) >> 2;
    }

    // Step 2: undo predict — restore the high samples from restored lows.
    // x[2i+1] = d[i] + floor((x[2i] + x[2i+2]) / 2); the true-coordinate
    // neighbours of the i-th high are the i-th and (i+1)-th lows at i0 = 0
    // and the (i−1)-th and i-th at i0 = 1, clamped per the extension.
    for i in 0..dn {
        let (sl, sr) = if i0 == 0 {
            (
                buf[low(i)],
                if i + 1 >= sn {
                    buf[low(sn - 1)]
                } else {
                    buf[low(i + 1)]
                },
            )
        } else {
            (
                buf[low(i.saturating_sub(1))],
                if i >= sn {
                    buf[low(sn - 1)]
                } else {
                    buf[low(i)]
                },
            )
        };
        buf[high(i)] += (sl + sr) >> 1;
    }
}

/// 1-D forward 5/3 integer lifting — exact inverse of [`idwt_1d_5_3_at`];
/// output is interleaved with the lows at the offsets congruent to `i0`.
fn fdwt_1d_5_3_at(buf: &mut [i32], i0: usize) {
    let n = buf.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        // 1D_SD at a length-one signal: Y(i0) = X(i0) at even i0 and
        // Y(i0) = 2 X(i0) at odd i0, the inverse of F.3.6's rule.
        if i0 == 1 {
            buf[0] *= 2;
        }
        return;
    }

    let sn = low_count(n, i0);
    let dn = n - sn;
    let low = |i: usize| i0 + 2 * i;
    let high = |i: usize| 1 - i0 + 2 * i;

    // Each phase reads only the opposite parity, so the consumed parity can
    // be overwritten in place without changing a later input.
    // Step 1: predict — d[i] = x[2i+1] − floor((x[2i] + x[2i+2]) / 2).
    for i in 0..dn {
        let (sl, sr) = if i0 == 0 {
            (
                buf[low(i)],
                if i + 1 >= sn {
                    buf[low(sn - 1)]
                } else {
                    buf[low(i + 1)]
                },
            )
        } else {
            (
                buf[low(i.saturating_sub(1))],
                if i >= sn {
                    buf[low(sn - 1)]
                } else {
                    buf[low(i)]
                },
            )
        };
        buf[high(i)] -= (sl + sr) >> 1;
    }

    // Step 2: update — s[i] = x[2i] + floor((d[i−1] + d[i] + 2) / 4).
    for i in 0..sn {
        let (dl, dr) = if i0 == 0 {
            (
                if i == 0 {
                    buf[high(0)]
                } else {
                    buf[high(i - 1)]
                },
                if i >= dn {
                    buf[high(dn - 1)]
                } else {
                    buf[high(i)]
                },
            )
        } else {
            (
                buf[high(i)],
                if i + 1 >= dn {
                    buf[high(dn - 1)]
                } else {
                    buf[high(i + 1)]
                },
            )
        };
        buf[low(i)] += (dl + dr + 2) >> 2;
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip_1d(signal: &[i32]) {
        let mut buf = signal.to_vec();
        fdwt_1d_5_3_at(&mut buf, 0);
        idwt_1d_5_3_at(&mut buf, 0);
        assert_eq!(&buf, signal, "5/3 1-D round-trip failed");
    }

    /// The shared ceiling is total for every `usize` input and exponent at
    /// the target's width boundary and beyond: zero maps to zero, and a
    /// nonzero value maps to one once the mathematical divisor `2^k`
    /// reaches the integer's width, without forming that power or shifting
    /// by it. The width-relative exponents below are the boundary the
    /// decomposition field's legal maximum of 32 reaches: on a 64-bit
    /// host they are 63, 64 and 65, and the same assertions on wasm32
    /// exercise 31, 32 and 33, where the former `1usize << k` trapped.
    #[test]
    fn ceil_div_pow2_is_total_at_the_width_boundary_and_beyond() {
        assert_eq!(ceil_div_pow2(0, usize::BITS - 1), 0);
        assert_eq!(ceil_div_pow2(0, usize::BITS), 0);
        assert_eq!(ceil_div_pow2(0, usize::BITS + 1), 0);
        assert_eq!(ceil_div_pow2(usize::MAX, usize::BITS - 1), 2);
        assert_eq!(ceil_div_pow2(usize::MAX, usize::BITS), 1);
        assert_eq!(ceil_div_pow2(usize::MAX, usize::BITS + 1), 1);
        assert_eq!(ceil_div_pow2(1, usize::BITS + 1), 1);
    }

    /// Below the width the ceiling keeps its exact integer semantics,
    /// including the wasm32 trap pair the review probed: `(66, 32)` is 1
    /// because `2^32` exceeds 66, and the maximum integer at exponent one
    /// ceils by division instead of overflowing the former
    /// `n + 2^k - 1` numerator.
    #[test]
    fn ceil_div_pow2_keeps_its_exact_semantics_below_the_width() {
        assert_eq!(ceil_div_pow2(0, 0), 0);
        assert_eq!(ceil_div_pow2(usize::MAX, 0), usize::MAX);
        assert_eq!(ceil_div_pow2(4, 1), 2);
        assert_eq!(ceil_div_pow2(5, 1), 3);
        assert_eq!(ceil_div_pow2(64, 6), 1);
        assert_eq!(ceil_div_pow2(65, 6), 2);
        assert_eq!(ceil_div_pow2(66, 32), 1);
        assert_eq!(ceil_div_pow2(usize::MAX, 1), 1usize << (usize::BITS - 1));
    }

    #[test]
    fn idwt_1d_constant_signal() {
        round_trip_1d(&[5, 5, 5, 5, 5, 5, 5, 5]);
    }

    #[test]
    fn idwt_1d_ramp() {
        round_trip_1d(&[0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn idwt_1d_arbitrary_8_elements() {
        round_trip_1d(&[-4, 10, 3, -7, 0, 127, -128, 64]);
    }

    #[test]
    fn idwt_1d_odd_length() {
        round_trip_1d(&[9, -3, 17, 0, 5, 22, -11]);
    }

    #[test]
    fn idwt_1d_single_element_is_noop() {
        let mut buf = [42i32];
        idwt_1d_5_3_at(&mut buf, 0);
        assert_eq!(buf, [42]);
    }

    #[test]
    fn idwt_1d_length_one_odd_origin_halves_per_f36() {
        // Corrected F.3.6: a length-one signal at an odd true coordinate
        // reconstructs to Y(i0)/2, exact in integers for an even Y, and the
        // forward direction doubles it. The even-i0 row is the identity.
        let mut even = [42i32];
        idwt_1d_5_3_at(&mut even, 0);
        assert_eq!(even, [42]);
        let mut odd = [42i32];
        idwt_1d_5_3_at(&mut odd, 1);
        assert_eq!(odd, [21]);
        let mut forward = [21i32];
        fdwt_1d_5_3_at(&mut forward, 1);
        assert_eq!(forward, [42]);
    }

    #[test]
    fn idwt_1d_odd_origin_round_trips() {
        // The parity-taking kernels invert exactly at an odd true-coordinate
        // start: the same buffer through the forward and inverse at i0 = 1.
        for signal in [
            vec![5, -3, 17, 0, 5, 22, -11],
            vec![1, 2],
            vec![7],
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8],
        ] {
            let mut buf = signal.clone();
            fdwt_1d_5_3_at(&mut buf, 1);
            idwt_1d_5_3_at(&mut buf, 1);
            assert_eq!(buf, signal, "5/3 1-D round-trip at i0 = 1 failed");
        }
    }

    #[test]
    fn inverse_dwt_5_3_zero_levels_is_noop() {
        let mut samples = vec![1i32, 2, 3, 4];
        inverse_dwt_5_3(&mut samples, 2, 2, 0).unwrap();
        assert_eq!(samples, vec![1, 2, 3, 4]);
    }

    #[test]
    fn dwt_rejects_zero_geometry_with_nonzero_levels() {
        let mut samples = Vec::new();
        let error = forward_dwt_5_3(&mut samples, usize::MAX, 0, 1)
            .expect_err("nonzero levels require positive dimensions");
        assert!(
            format!("{error:#}").contains("require positive dimensions"),
            "got: {error:#}"
        );
    }

    #[test]
    fn dwt_rejects_dimension_product_overflow() {
        let mut samples = Vec::new();
        let error = forward_dwt_5_3(&mut samples, usize::MAX, 2, 0)
            .expect_err("overflowing dimensions must fail");
        assert!(
            format!("{error:#}").contains("overflows usize"),
            "got: {error:#}"
        );
    }

    #[test]
    fn dwt_rejects_levels_wider_than_geometry_arithmetic() {
        let mut samples = [7i32];
        let levels = u8::try_from(usize::BITS + 1).expect("supported usize width fits u8");
        let error = inverse_dwt_5_3(&mut samples, 1, 1, levels)
            .expect_err("oversized decomposition depth must fail");
        assert!(
            format!("{error:#}").contains("geometry limit"),
            "got: {error:#}"
        );
    }

    fn round_trip_2d(w: usize, h: usize, levels: u8) {
        // Deterministic LCG image.
        let mut state = 0xDEADBEEFu64;
        let original: Vec<i32> = (0..w * h)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((state >> 33) & 0xFF) as i32 - 128
            })
            .collect();
        let mut buf = original.clone();
        forward_dwt_5_3(&mut buf, w, h, levels).unwrap();
        if levels > 0 && w > 1 && h > 1 {
            assert_ne!(buf, original, "forward DWT must alter coefficients");
        }
        inverse_dwt_5_3(&mut buf, w, h, levels).unwrap();
        assert_eq!(
            buf, original,
            "2-D 5/3 round-trip failed ({w}×{h}, L{levels})"
        );
    }

    #[test]
    fn dwt_2d_round_trip_even_dims() {
        for levels in 0..=3 {
            round_trip_2d(16, 8, levels);
        }
    }

    #[test]
    fn dwt_2d_round_trip_odd_dims() {
        for levels in 0..=3 {
            round_trip_2d(7, 5, levels);
            round_trip_2d(13, 9, levels);
        }
    }

    #[test]
    fn dwt_2d_round_trip_single_row_and_column() {
        round_trip_2d(9, 1, 2);
        round_trip_2d(1, 9, 2);
    }

    fn round_trip_2d_at(w: usize, h: usize, levels: u8, tc_x0: usize, tc_y0: usize) {
        // Deterministic LCG image.
        let mut state = 0xDEADBEEFu64;
        let original: Vec<i32> = (0..w * h)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((state >> 33) & 0xFF) as i32 - 128
            })
            .collect();
        let mut buf = original.clone();
        forward_dwt_5_3_at(&mut buf, w, h, levels, tc_x0, tc_y0).unwrap();
        inverse_dwt_5_3_at(&mut buf, w, h, levels, tc_x0, tc_y0).unwrap();
        assert_eq!(
            buf, original,
            "2-D 5/3 round-trip failed ({w}×{h}, L{levels}, origin {tc_x0},{tc_y0})"
        );
    }

    #[test]
    fn dwt_2d_round_trip_odd_origins() {
        // The B-14 level rectangles and the F.3.3 parities invert exactly at
        // odd tile-component origins, including the mixed per-level parity of
        // an origin (3, 2) and the 1-wide geometry of a 65-wide tile.
        for levels in 0..=3u8 {
            round_trip_2d_at(64, 64, levels, 1, 1);
            round_trip_2d_at(65, 63, levels, 1, 1);
            round_trip_2d_at(64, 64, levels, 3, 2);
            round_trip_2d_at(1, 1, levels, 64, 64);
            round_trip_2d_at(31, 32, levels, 1, 32);
        }
    }
}
