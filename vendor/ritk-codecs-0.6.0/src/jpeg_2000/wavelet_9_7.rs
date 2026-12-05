//! Forward and inverse discrete wavelet transform — 9/7 irreversible (lossy).
//!
//! The Daubechies 9/7 floating-point wavelet (ISO 15444-1 §F.3.8.2, Table F.4)
//! is the irreversible transform used by lossy JPEG 2000 (transfer syntax
//! 1.2.840.10008.1.2.4.91).  Unlike the integer 5/3 lifting in [`super::wavelet`],
//! the 9/7 lifting uses real-valued predict/update steps followed by a pair of
//! scaling steps, so the transform is not bit-exact and the coefficients are
//! quantised (see [`super::quantization`]) before entropy coding.
//!
//! The 1-D lifting on an interleaved buffer (even index = low/`s`, odd = high/`d`)
//! applies, for analysis:
//! 1. predict  `d ← d + α(s_l + s_r)`
//! 2. update   `s ← s + β(d_l + d_r)`
//! 3. predict  `d ← d + γ(s_l + s_r)`
//! 4. update   `s ← s + δ(d_l + d_r)`
//! 5. scale    `s ← s/K`,  `d ← d·K`
//!
//! Synthesis applies the exact algebraic inverse in reverse order.  Boundaries
//! use whole-sample-symmetric (WSS) reflection, matching the 5/3 path and the
//! ISO periodic-symmetric extension.

use anyhow::{bail, Result};

use super::wavelet::ceil_div_pow2;

// The lifting coefficients below are the exact ISO 15444-1 Table F.4 reference
// values; they carry more digits than f32 can represent, but the compiler rounds
// each to the same deterministic f32 constant used by every conformant codec, so
// the documented precision is intentional.
#[allow(clippy::excessive_precision)]
mod coeffs {
    pub const ALPHA: f32 = -1.586_134_342_059_924;
    pub const BETA: f32 = -0.052_980_118_572_961;
    pub const GAMMA: f32 = 0.882_911_075_530_934;
    pub const DELTA: f32 = 0.443_506_852_043_971;
    pub const K: f32 = 1.230_174_104_914_001;
}
use coeffs::{ALPHA, BETA, DELTA, GAMMA, K};

/// Whole-sample-symmetric mirror of a (possibly out-of-range) index into
/// `[0, n-1]`.  `f[-1] = f[1]`, `f[n] = f[n-2]`, extended periodically.
#[inline]
fn reflect(i: isize, n: usize) -> usize {
    debug_assert!(n >= 1);
    if n == 1 {
        return 0;
    }
    let n = n as isize;
    let period = 2 * (n - 1);
    let mut j = i.rem_euclid(period);
    if j >= n {
        j = period - j;
    }
    j as usize
}

/// Apply `num_levels` of the inverse 9/7 DWT to a row-major Mallat-layout buffer
/// in-place.  After the call, `samples[y * width + x]` holds the reconstructed
/// (still DC-shifted, pre-rounding) coefficient for pixel `(x, y)`. The
/// tile-component origin is zero.
///
/// # Errors
/// Returns an error when `samples.len() != width × height`.
pub fn inverse_dwt_9_7(
    samples: &mut [f32],
    width: usize,
    height: usize,
    num_levels: u8,
) -> Result<()> {
    inverse_dwt_9_7_at(samples, width, height, num_levels, 0, 0)
}

/// Apply `num_levels` of the inverse 9/7 DWT over the tile-component spanning
/// `[tc_x0, tc_x0 + width) × [tc_y0, tc_y0 + height)` on the reference grid.
///
/// # Errors
/// Returns an error when `samples.len() != width × height`.
pub fn inverse_dwt_9_7_at(
    samples: &mut [f32],
    width: usize,
    height: usize,
    num_levels: u8,
    tc_x0: usize,
    tc_y0: usize,
) -> Result<()> {
    if samples.len() != width * height {
        bail!(
            "inverse_dwt_9_7: samples.len()={} != width({})×height({})",
            samples.len(),
            width,
            height
        );
    }
    for lvl in (1..=u32::from(num_levels)).rev() {
        let n_x = b14_span(tc_x0, width, lvl - 1);
        let n_y = b14_span(tc_y0, height, lvl - 1);
        let i0_x = ceil_div_pow2(tc_x0, lvl - 1) % 2;
        let i0_y = ceil_div_pow2(tc_y0, lvl - 1) % 2;
        synth_2d_9_7_at(samples, width, n_x, n_y, i0_x, i0_y);
    }
    Ok(())
}

/// Apply `num_levels` of the forward 9/7 DWT to a row-major buffer in-place,
/// producing the Mallat coefficient layout consumed by [`inverse_dwt_9_7`].
/// The tile-component origin is zero.
///
/// # Errors
/// Returns an error when `samples.len() != width × height`.
pub fn forward_dwt_9_7(
    samples: &mut [f32],
    width: usize,
    height: usize,
    num_levels: u8,
) -> Result<()> {
    forward_dwt_9_7_at(samples, width, height, num_levels, 0, 0)
}

/// Apply `num_levels` of the forward 9/7 DWT over the tile-component spanning
/// `[tc_x0, tc_x0 + width) × [tc_y0, tc_y0 + height)` on the reference grid.
///
/// # Errors
/// Returns an error when `samples.len() != width × height`.
pub fn forward_dwt_9_7_at(
    samples: &mut [f32],
    width: usize,
    height: usize,
    num_levels: u8,
    tc_x0: usize,
    tc_y0: usize,
) -> Result<()> {
    if samples.len() != width * height {
        bail!(
            "forward_dwt_9_7: samples.len()={} != width({})×height({})",
            samples.len(),
            width,
            height
        );
    }
    for lvl in 1..=u32::from(num_levels) {
        let n_x = b14_span(tc_x0, width, lvl - 1);
        let n_y = b14_span(tc_y0, height, lvl - 1);
        let i0_x = ceil_div_pow2(tc_x0, lvl - 1) % 2;
        let i0_y = ceil_div_pow2(tc_y0, lvl - 1) % 2;
        analyse_2d_9_7_at(samples, width, n_x, n_y, i0_x, i0_y);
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

// ── 2-D per-level passes ──────────────────────────────────────────────────────

/// One synthesis level on the `[0..n_y, 0..n_x]` rectangle, whose
/// true-coordinate start parities are `i0_x` and `i0_y`: rows first
/// (interleave lows and highs to their true-coordinate parities → inverse
/// 1-D), then columns.
fn synth_2d_9_7_at(
    samples: &mut [f32],
    stride: usize,
    n_x: usize,
    n_y: usize,
    i0_x: usize,
    i0_y: usize,
) {
    let sn_x = low_count(n_x, i0_x);
    let sn_y = low_count(n_y, i0_y);
    let mut buf = vec![0f32; n_x.max(n_y)];

    // Horizontal pass.
    for y in 0..n_y {
        let row = &samples[y * stride..y * stride + n_x];
        interleave_at(row, sn_x, i0_x, &mut buf[..n_x]);
        idwt_1d_9_7_at(&mut buf[..n_x], i0_x);
        samples[y * stride..y * stride + n_x].copy_from_slice(&buf[..n_x]);
    }

    // Vertical pass.
    let mut col = vec![0f32; n_y];
    for x in 0..n_x {
        for y in 0..n_y {
            col[y] = samples[y * stride + x];
        }
        interleave_at(&col, sn_y, i0_y, &mut buf[..n_y]);
        idwt_1d_9_7_at(&mut buf[..n_y], i0_y);
        for y in 0..n_y {
            samples[y * stride + x] = buf[y];
        }
    }
}

/// One analysis level on the `[0..n_y, 0..n_x]` rectangle: columns first,
/// then rows, de-interleaving the lifted output into [low | high] halves.
fn analyse_2d_9_7_at(
    samples: &mut [f32],
    stride: usize,
    n_x: usize,
    n_y: usize,
    i0_x: usize,
    i0_y: usize,
) {
    let sn_x = low_count(n_x, i0_x);
    let sn_y = low_count(n_y, i0_y);
    let mut buf = vec![0f32; n_x.max(n_y)];

    // Vertical pass.
    let mut col = vec![0f32; n_y];
    for x in 0..n_x {
        for y in 0..n_y {
            col[y] = samples[y * stride + x];
        }
        fdwt_1d_9_7_at(&mut col, i0_y);
        deinterleave_at(&col, sn_y, i0_y, &mut buf[..n_y]);
        for y in 0..n_y {
            samples[y * stride + x] = buf[y];
        }
    }

    // Horizontal pass.
    let mut row = vec![0f32; n_x];
    for y in 0..n_y {
        row.copy_from_slice(&samples[y * stride..y * stride + n_x]);
        fdwt_1d_9_7_at(&mut row, i0_x);
        deinterleave_at(&row, sn_x, i0_x, &mut buf[..n_x]);
        samples[y * stride..y * stride + n_x].copy_from_slice(&buf[..n_x]);
    }
}

/// `[low half | high half] → interleaved with the lows at the offsets whose
/// true coordinate is even, i.e. the offsets congruent to `i0` modulo 2`.
#[inline]
fn interleave_at(halves: &[f32], sn: usize, i0: usize, out: &mut [f32]) {
    for (i, &v) in halves[..sn].iter().enumerate() {
        out[i0 + 2 * i] = v;
    }
    for (i, &v) in halves[sn..].iter().enumerate() {
        out[1 - i0 + 2 * i] = v;
    }
}

/// `interleaved (lows at offsets ≡ i0 mod 2) → [low half | high half]`.
#[inline]
fn deinterleave_at(inter: &[f32], sn: usize, i0: usize, out: &mut [f32]) {
    for i in 0..sn {
        out[i] = inter[i0 + 2 * i];
    }
    for i in 0..inter.len() - sn {
        out[sn + i] = inter[1 - i0 + 2 * i];
    }
}

// ── 1-D lifting kernels ───────────────────────────────────────────────────────

/// 1-D forward 9/7 lifting on an interleaved buffer whose signal starts at
/// true-coordinate parity `i0`: the lows sit at the offsets congruent to `i0`
/// modulo 2 and the even-coordinate lifting steps apply there (F.3.3).
fn fdwt_1d_9_7_at(buf: &mut [f32], i0: usize) {
    let n = buf.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        // Corrected F.3.6: X(i0) = Y(i0) at an even true coordinate and
        // X(i0) = Y(i0)/2 at an odd one; the forward doubles at odd i0.
        if i0 == 1 {
            buf[0] *= 2.0;
        }
        return;
    }
    let nb = |buf: &[f32], k: usize| -> f32 {
        buf[reflect(k as isize - 1, n)] + buf[reflect(k as isize + 1, n)]
    };
    // 1. predict α (odd), 2. update β (even), 3. predict γ (odd), 4. update δ (even).
    for k in (1 - i0..n).step_by(2) {
        buf[k] += ALPHA * nb(buf, k);
    }
    for k in (i0..n).step_by(2) {
        buf[k] += BETA * nb(buf, k);
    }
    for k in (1 - i0..n).step_by(2) {
        buf[k] += GAMMA * nb(buf, k);
    }
    for k in (i0..n).step_by(2) {
        buf[k] += DELTA * nb(buf, k);
    }
    // 5. scale: low ← s/K, high ← d·K.
    for k in (i0..n).step_by(2) {
        buf[k] /= K;
    }
    for k in (1 - i0..n).step_by(2) {
        buf[k] *= K;
    }
}

/// 1-D inverse 9/7 lifting — exact algebraic inverse of [`fdwt_1d_9_7_at`].
fn idwt_1d_9_7_at(buf: &mut [f32], i0: usize) {
    let n = buf.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        // Corrected F.3.6 at a length-one signal: identity at even i0, Y/2 at
        // odd i0.
        if i0 == 1 {
            buf[0] /= 2.0;
        }
        return;
    }
    let nb = |buf: &[f32], k: usize| -> f32 {
        buf[reflect(k as isize - 1, n)] + buf[reflect(k as isize + 1, n)]
    };
    // Undo scale, then undo δ, γ, β, α in reverse order.
    for k in (i0..n).step_by(2) {
        buf[k] *= K;
    }
    for k in (1 - i0..n).step_by(2) {
        buf[k] /= K;
    }
    for k in (i0..n).step_by(2) {
        buf[k] -= DELTA * nb(buf, k);
    }
    for k in (1 - i0..n).step_by(2) {
        buf[k] -= GAMMA * nb(buf, k);
    }
    for k in (i0..n).step_by(2) {
        buf[k] -= BETA * nb(buf, k);
    }
    for k in (1 - i0..n).step_by(2) {
        buf[k] -= ALPHA * nb(buf, k);
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn max_abs_err(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn reflect_is_whole_sample_symmetric() {
        // n=5: indices mirror about 0 and 4 -> 0 1 2 3 4 3 2 1 0 1 ...
        let expect = [0usize, 1, 2, 3, 4, 3, 2, 1, 0];
        for (i, &e) in expect.iter().enumerate() {
            assert_eq!(reflect(i as isize, 5), e, "reflect({i}, 5)");
        }
        assert_eq!(reflect(-1, 5), 1);
        assert_eq!(reflect(-2, 5), 2);
    }

    #[test]
    fn dwt_1d_round_trip_recovers_signal() {
        for n in [2usize, 3, 4, 5, 8, 9, 16, 17, 31, 64] {
            let signal: Vec<f32> = (0..n).map(|i| ((i * 7 % 13) as f32) - 6.0).collect();
            let mut buf = signal.clone();
            fdwt_1d_9_7_at(&mut buf, 0);
            idwt_1d_9_7_at(&mut buf, 0);
            assert!(
                max_abs_err(&buf, &signal) < 1e-3,
                "9/7 1-D round-trip n={n} err={}",
                max_abs_err(&buf, &signal)
            );
        }
    }

    #[test]
    fn inverse_dwt_9_7_f7_hand_values_at_mallat_lengths() {
        // T.800 F-7 with Table F.4's constants, hand-computed in exact
        // rational arithmetic and re-derived independently at design round 2.
        // Mallat-order inputs [lows | highs] of width n and height 1.
        let cases: [(&[f32], &[f32]); 3] = [
            (&[100.0, 10.0], &[95.0, 105.0]),
            (&[100.0, 200.0, 10.0], &[83.491_3, 155.0, 206.508_7]),
            (
                &[100.0, 200.0, 10.0, -30.0],
                &[82.142_2, 147.931_8, 211.428_9, 199.136_4],
            ),
        ];
        for (input, expected) in cases {
            // One synthesis level over the Mallat-order input, origin zero.
            let mut buffer = input.to_vec();
            inverse_dwt_9_7_at(&mut buffer, input.len(), 1, 1, 0, 0)
                .expect("one level of 9/7 synthesis on a valid geometry");
            assert!(
                max_abs_err(&buffer, expected) < 1e-3,
                "9/7 synthesis of {input:?}: got {buffer:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn idwt_1d_9_7_length_one_per_f36() {
        // Corrected F.3.6: X = Y at an even true coordinate, Y/2 at an odd one.
        let mut even = [42.0_f32];
        idwt_1d_9_7_at(&mut even, 0);
        assert_eq!(even[0], 42.0);
        let mut odd = [42.0_f32];
        idwt_1d_9_7_at(&mut odd, 1);
        assert_eq!(odd[0], 21.0);
        let mut forward = [21.0_f32];
        fdwt_1d_9_7_at(&mut forward, 1);
        assert_eq!(forward[0], 42.0);
    }

    #[test]
    fn dwt_9_7_round_trip_odd_origins() {
        // The parity-taking 9/7 kernels invert at odd tile-component origins,
        // including the mixed per-level parity of an origin (3, 2).
        for (w, h, tc_x0, tc_y0) in [
            (64usize, 64usize, 1usize, 1usize),
            (65, 63, 1, 1),
            (64, 64, 3, 2),
        ] {
            let orig: Vec<f32> = (0..w * h)
                .map(|i| ((i * 131 % 251) as f32) - 125.0)
                .collect();
            for levels in [1u8, 2] {
                let mut buf = orig.clone();
                forward_dwt_9_7_at(&mut buf, w, h, levels, tc_x0, tc_y0).unwrap();
                inverse_dwt_9_7_at(&mut buf, w, h, levels, tc_x0, tc_y0).unwrap();
                let err = max_abs_err(&buf, &orig);
                assert!(
                    err < 5e-2,
                    "9/7 round-trip {w}×{h} origin {tc_x0},{tc_y0} L{levels} err={err}"
                );
            }
        }
    }

    #[test]
    fn dwt_2d_multilevel_round_trip() {
        let (w, h) = (24usize, 20usize);
        let orig: Vec<f32> = (0..w * h)
            .map(|i| ((i * 131 % 251) as f32) - 125.0)
            .collect();
        for levels in [1u8, 2, 3] {
            let mut buf = orig.clone();
            forward_dwt_9_7(&mut buf, w, h, levels).unwrap();
            inverse_dwt_9_7(&mut buf, w, h, levels).unwrap();
            let err = max_abs_err(&buf, &orig);
            assert!(err < 5e-2, "9/7 2-D round-trip levels={levels} err={err}");
        }
    }

    #[test]
    fn forward_concentrates_energy_in_ll() {
        // A smooth ramp should put most of its energy in the LL (top-left) band.
        let (w, h) = (16usize, 16usize);
        let img: Vec<f32> = (0..w * h)
            .map(|i| (i % w) as f32 + (i / w) as f32)
            .collect();
        let mut buf = img.clone();
        forward_dwt_9_7(&mut buf, w, h, 1).unwrap();
        let (sn_x, sn_y) = (w.div_ceil(2), h.div_ceil(2));
        let mut ll = 0f32;
        let mut rest = 0f32;
        for y in 0..h {
            for x in 0..w {
                let e = buf[y * w + x].powi(2);
                if x < sn_x && y < sn_y {
                    ll += e;
                } else {
                    rest += e;
                }
            }
        }
        assert!(
            ll > rest,
            "LL energy {ll} should exceed detail energy {rest}"
        );
    }
}
