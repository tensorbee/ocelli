//! The inverse DCT, Rec. ITU-T H.262 (02/2000) 7.5 and Annex A.
//!
//! Annex A, printed pp. 119 to 120, defines the mathematical real-number IDCT
//! as `f(x,y) = (2/N) * sum(C(u)C(v)F(u,v)cos((2x+1)u*pi/2N)cos((2y+1)v*pi/2N))`
//! over u and v, with `C` of 1/sqrt(2) at index 0 and 1 otherwise. The
//! mathematical integer form rounds to the nearest integer with half-integers
//! away from zero and no clamping, and the saturated mathematical integer
//! form clamps to -256 through 255. These are the 02/2000 definitions. The
//! statistics are those of H.262 (02/2000) Annex A, the IEEE 1180 accuracy
//! test, and AC5 is met against that edition. The in-force H.262 (02/2012)
//! edition keeps the real-number and integer definitions and drops the
//! saturated form, and replaces Annex A's numbered requirements and
//! IEEE 1180 by a reference to ISO/IEC 23002-1 and its Annexes A and B,
//! which is a payment-only standard nobody on the project has read, so
//! conformance to ISO/IEC 23002-1 is open evidence for that reason, never a
//! pass. The operator
//! decision in the F-242 plan, question 1, is a separable IDCT in `f64`
//! written directly from that definition, its result rounded once after
//! both one-dimensional passes and saturated once. A fixed-point IDCT may
//! replace it only after passing the same Annex A accuracy test,
//! `tests/mpeg2_idct.rs`.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// The inverse transform of one block, `F[v * 8 + u]` in raster order, to
/// `f[y * 8 + x]`.
///
/// The transform is separable, so it runs as two one-dimensional passes that
/// each carry half of the 2/N scale of Annex A's definition: the pass over v
/// pairs v with y, the pass over u pairs u with x, and the intermediate stays
/// in `f64` so that the rounding happens once, after both passes. Rounding to
/// the nearest integer with half-integers away from zero is `f64::round`,
/// H.262 (02/2000) Annex A's `round()`, and the saturation to -256 through
/// 255 is that edition's `saturate()`, applied after the rounding and never
/// before.
pub fn idct(block: &[i32; 64]) -> [i32; 64] {
    // cos[x * 8 + u] = cos((2x + 1) u pi / 16), flat in raster order, read
    // back through the bounds-checked `cos_at`.
    let mut cos = [0.0f64; 64];
    for x in 0u32..8 {
        for u in 0u32..8 {
            let angle = f64::from((2 * x + 1) * u) * PI / 16.0;
            if let Some(slot) = cos.get_mut((x * 8 + u) as usize) {
                *slot = angle.cos();
            }
        }
    }
    let cos_at = |x: usize, u: usize| cos.get(x * 8 + u).copied().unwrap_or(0.0);
    let sample_at = |v: usize, u: usize| block.get(v * 8 + u).copied().unwrap_or(0);
    // Pass one over v, the vertical frequency: t[y * 8 + u] carries the v
    // sum, in the same raster order.
    let mut t = [0.0f64; 64];
    for y in 0usize..8 {
        for u in 0usize..8 {
            let mut sum = 0.0;
            for v in 0usize..8 {
                let c = if v == 0 { FRAC_1_SQRT_2 } else { 1.0 };
                sum += c * f64::from(sample_at(v, u)) * cos_at(y, v);
            }
            if let Some(slot) = t.get_mut(y * 8 + u) {
                *slot = sum * 0.5;
            }
        }
    }
    let t_at = |y: usize, u: usize| t.get(y * 8 + u).copied().unwrap_or(0.0);
    // Pass two over u, the horizontal frequency, then one rounding and one
    // saturation per output value.
    let mut out = [0i32; 64];
    for y in 0usize..8 {
        for x in 0usize..8 {
            let mut sum = 0.0;
            for u in 0usize..8 {
                let c = if u == 0 { FRAC_1_SQRT_2 } else { 1.0 };
                sum += c * t_at(y, u) * cos_at(x, u);
            }
            if let Some(slot) = out.get_mut(y * 8 + x) {
                *slot = saturate(sum * 0.5);
            }
        }
    }
    out
}

/// H.262 (02/2000) Annex A's `round()` then `saturate()`: to the nearest
/// integer with half-integers away from zero, then clamped to -256 through
/// 255.
///
/// The one `f64` to `i32` cast is reached only with an integer inside -256
/// to 255, after the two clamping arms, so it neither truncates nor
/// saturates. `std` has no fallible `f64` to `i32` conversion, and that
/// bound is what justifies the cast.
#[allow(clippy::cast_possible_truncation)]
fn saturate(value: f64) -> i32 {
    let rounded = value.round();
    if rounded > 255.0 {
        255
    } else if rounded < -256.0 {
        -256
    } else {
        rounded as i32
    }
}
