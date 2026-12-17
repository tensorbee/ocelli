//! Stack display interpolation. F-194.
//!
//! Nearest is the existing `texel_of` rule. Linear is a 2 by 2 blend of
//! display samples. The weights are the same ones the stack shader writes
//! out. A tier that cannot run the requested mode reports unavailable and
//! does not substitute nearest.

use crate::caps::Tier;
use crate::cpu::texel_of;

/// How a stack display samples one continuous image coordinate.
///
/// The discriminant is the uniform value. `0` is nearest. `1` is linear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Interpolation {
    /// The texel `texel_of` already selects.
    Nearest = 0,
    /// The four texels around the coordinate, weighted by the fractions.
    Linear = 1,
}

impl Interpolation {
    /// Map a uniform integer onto the two modes.
    ///
    /// # Errors
    ///
    /// [`InterpolationError::Unavailable`] for any value other than 0 or 1.
    pub fn from_mode(value: u32) -> Result<Self, InterpolationError> {
        match value {
            0 => Ok(Self::Nearest),
            1 => Ok(Self::Linear),
            _ => Err(InterpolationError::Unavailable),
        }
    }

    /// Uniform integer for this mode.
    #[must_use]
    pub const fn mode(self) -> u32 {
        match self {
            Self::Nearest => 0,
            Self::Linear => 1,
        }
    }

    /// Exact `f32` stored in the spare camera lane.
    ///
    /// The lane is `f32` because that uniform is a `vec4`. `0.0` and `1.0`
    /// convert back with `u32` truncation to the mode integer.
    #[must_use]
    pub const fn lane(self) -> f32 {
        match self {
            Self::Nearest => 0.0,
            Self::Linear => 1.0,
        }
    }
}

/// Why a sample was not produced. The destination is left unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationError {
    /// The coordinate, or the linear footprint, leaves the image.
    Outside,
    /// The mode is not one of the two declared modes, or the tier refuses it.
    Unavailable,
}

/// Whether the declared table offers this mode on this tier.
///
/// Both modes are available on tiers A, B and C. The test double is
/// [`available_when`].
#[must_use]
pub fn available(mode: Interpolation, tier: Tier) -> bool {
    available_when(mode, tier, true)
}

/// Same table as [`available`], with tier B linear forced by the caller.
///
/// `tier_b_linear` false is the test double. The draw must refuse linear
/// on tier B and must not return the nearest texel.
#[must_use]
pub fn available_when(mode: Interpolation, tier: Tier, tier_b_linear: bool) -> bool {
    match (mode, tier) {
        (Interpolation::Linear, Tier::B) => tier_b_linear,
        (Interpolation::Nearest | Interpolation::Linear, Tier::A | Tier::B | Tier::Cpu) => true,
    }
}

/// Sample one display image.
///
/// Linear treats `0` as the centre of texel `(0, 0)`. Nearest forwards the
/// same numbers to `texel_of`, and `texel_of` reads a corner-origin image
/// coordinate. The approved pair at `(0.5, 0.5)` is nearest texel 0 and
/// linear `138.75`. Those two modes are not one geometric point. The raster
/// passes an index to linear and `index + 0.5` to `texel_of`.
///
/// `samples` is row-major. `width` is the column count and the row count is
/// the slice length divided by `width`. A linear footprint that leaves the
/// image is [`InterpolationError::Outside`] and is not clamped.
///
/// # Errors
///
/// [`InterpolationError::Outside`] when the sample cannot be read from the
/// image. The mode is already a declared one, so this function does not
/// return [`InterpolationError::Unavailable`].
pub fn blend_display(
    width: u32,
    samples: &[f32],
    x: f32,
    y: f32,
    mode: Interpolation,
) -> Result<f32, InterpolationError> {
    let height = image_height(width, samples).ok_or(InterpolationError::Outside)?;
    match mode {
        Interpolation::Nearest => nearest(width, height, samples, x, y),
        Interpolation::Linear => linear(width, height, samples, x, y),
    }
}

/// Blend on a tier, or refuse when that tier does not offer the mode.
///
/// # Errors
///
/// [`InterpolationError::Unavailable`] when the table refuses the pair.
/// [`InterpolationError::Outside`] from [`blend_display`].
pub fn blend_on_tier(
    samples: &TierSample<'_>,
    tier: Tier,
    tier_b_linear: bool,
) -> Result<f32, InterpolationError> {
    if !available_when(samples.mode, tier, tier_b_linear) {
        return Err(InterpolationError::Unavailable);
    }
    blend_display(
        samples.width,
        samples.samples,
        samples.x,
        samples.y,
        samples.mode,
    )
}

/// One blend request. Grouped so the tier call stays within the argument limit.
pub struct TierSample<'a> {
    /// Column count.
    pub width: u32,
    /// Row-major display samples.
    pub samples: &'a [f32],
    /// Column coordinate. Nearest and linear do not share an origin.
    /// [`blend_display`] states the rule.
    pub x: f32,
    /// Row coordinate. The rule is the same as [`Self::x`].
    pub y: f32,
    /// Requested mode.
    pub mode: Interpolation,
}

/// Write one sample into `slot` only when the mode and the coordinate succeed.
///
/// A refusal leaves `slot` as it was.
///
/// # Errors
///
/// [`InterpolationError::Unavailable`] for a mode other than 0 or 1.
/// [`InterpolationError::Outside`] when the coordinate cannot be sampled.
pub fn write_sample(
    mode: u32,
    width: u32,
    samples: &[f32],
    x: f32,
    y: f32,
    slot: &mut f32,
) -> Result<(), InterpolationError> {
    let mode = Interpolation::from_mode(mode)?;
    let value = blend_display(width, samples, x, y, mode)?;
    *slot = value;
    Ok(())
}

fn nearest(
    width: u32,
    height: u32,
    samples: &[f32],
    x: f32,
    y: f32,
) -> Result<f32, InterpolationError> {
    let Some(column) = texel_of(f64::from(x), width) else {
        return Err(InterpolationError::Outside);
    };
    let Some(row) = texel_of(f64::from(y), height) else {
        return Err(InterpolationError::Outside);
    };
    sample_at(samples, width, column, row)
}

fn linear(
    width: u32,
    height: u32,
    samples: &[f32],
    x: f32,
    y: f32,
) -> Result<f32, InterpolationError> {
    blend_points(width, height, x, y, |column, row| {
        sample_at(samples, width, column, row).ok()
    })
}

/// Linear blend in centre-origin texel space.
///
/// `0` is the centre of texel `(0, 0)`. A fraction of `0` does not read the
/// next texel, so the centre of the last texel stays that texel. A non-zero
/// fraction whose next texel is outside the image is
/// [`InterpolationError::Outside`].
///
/// This is the one in-plane blend kernel, F-194. The stack sampler and the
/// local and remote display providers all pass their corner samples through
/// it, so the weights and the operation order exist once. `sample` receives
/// each needed texel at most once, and a corner whose weight is zero is
/// never read. The weights are evaluated in the order `w00`, `w10`, `w01`,
/// `w11` and summed in that order, which pins the binary32 operation order
/// every display fixture is computed against.
///
/// # Errors
///
/// [`InterpolationError::Outside`] when the coordinate is not finite, when a
/// fraction cannot be reduced below its limit, or when a corner with a
/// non-zero weight cannot be read. `sample` returning `None` for a corner
/// with a non-zero weight is the same refusal.
pub fn blend_points(
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    mut sample: impl FnMut(u32, u32) -> Option<f32>,
) -> Result<f32, InterpolationError> {
    let (column, tx) = floor_fraction(x, width)?;
    let (row, ty) = floor_fraction(y, height)?;
    let p00 = sample(column, row).ok_or(InterpolationError::Outside)?;
    let (p10, column_next) = optional_neighbour(tx, column, width, |next| sample(next, row))?;
    let (p01, row_next) = optional_neighbour(ty, row, height, |next| sample(column, next))?;
    // The neighbour indices are the ones the two calls above already checked
    // against the extent, so a corner whose fraction is non-zero cannot leave
    // the image here. Both fractions zero means the last texel's centre.
    let p11 = match (column_next, row_next) {
        (Some(next_column), Some(next_row)) => {
            sample(next_column, next_row).ok_or(InterpolationError::Outside)?
        }
        _ => 0.0,
    };
    let one = 1.0_f32;
    let w00 = (one - tx) * (one - ty);
    let w10 = tx * (one - ty);
    let w01 = (one - tx) * ty;
    let w11 = tx * ty;
    Ok(w00 * p00 + w10 * p10 + w01 * p01 + w11 * p11)
}

fn fraction_is_zero(value: f32) -> bool {
    value.abs().to_bits() == 0.0_f32.to_bits()
}

/// The neighbour past `index` and its sample, or zero and no index.
///
/// The index is returned so the diagonal corner reads the two neighbours
/// whose extent checks this call already made instead of repeating them.
fn optional_neighbour(
    fraction: f32,
    index: u32,
    limit: u32,
    sample: impl FnOnce(u32) -> Option<f32>,
) -> Result<(f32, Option<u32>), InterpolationError> {
    if fraction_is_zero(fraction) {
        return Ok((0.0, None));
    }
    let next = index
        .checked_add(1)
        .filter(|next| *next < limit)
        .ok_or(InterpolationError::Outside)?;
    let value = sample(next).ok_or(InterpolationError::Outside)?;
    Ok((value, Some(next)))
}

fn image_height(width: u32, samples: &[f32]) -> Option<u32> {
    let columns = usize::try_from(width).ok()?;
    if columns == 0 || samples.is_empty() || !samples.len().is_multiple_of(columns) {
        return None;
    }
    u32::try_from(samples.len() / columns).ok()
}

fn sample_at(
    samples: &[f32],
    width: u32,
    column: u32,
    row: u32,
) -> Result<f32, InterpolationError> {
    let columns = usize::try_from(width).map_err(|_| InterpolationError::Outside)?;
    let x = usize::try_from(column).map_err(|_| InterpolationError::Outside)?;
    let y = usize::try_from(row).map_err(|_| InterpolationError::Outside)?;
    let index = y
        .checked_mul(columns)
        .and_then(|offset| offset.checked_add(x))
        .ok_or(InterpolationError::Outside)?;
    samples
        .get(index)
        .copied()
        .ok_or(InterpolationError::Outside)
}

/// Greatest integer `n` with `n <= value < limit`, and the fraction past it.
///
/// The index is the greatest one below `limit` whose binary32 image does not
/// exceed `value`, which is what the previous binary search over the same
/// comparison returned. That search cost a step per bit of `limit`. This
/// reads the answer off the binary32 grid in one step, and
/// [`floor_index`] states the two cases.
fn floor_fraction(value: f32, limit: u32) -> Result<(u32, f32), InterpolationError> {
    if !value.is_finite() || value < 0.0 {
        return Err(InterpolationError::Outside);
    }
    let limit_f = f32_from_u32(limit);
    if value >= limit_f {
        return Err(InterpolationError::Outside);
    }
    let lo = floor_index(value, limit)?;
    Ok((lo, value - f32_from_u32(lo)))
}

/// The greatest index below `limit` whose `f32` image is at most `value`.
///
/// The caller has already established that `value` is finite, non-negative
/// and below `f32_from_u32(limit)`, which is at most `2^32`. So the index
/// fits in `u32` and every step below is exact.
///
/// The standard library has no fallible `f32` to `u32` conversion: the
/// `TryFrom` impls cover integers and `char` but not floats, and `cast.rs`
/// does not exist yet. The integer is therefore rebuilt from the significand
/// by shifting, which is exact and needs neither `as` nor `unsafe`.
///
/// Below `2^24` every integer is an exact `f32`, so the greatest index that
/// does not exceed `value` is its truncation. At and above `2^24` the grid
/// step is `2^(exponent - 150)` and the integers within half a step of
/// `value` round back onto it. A tie rounds to even, so an odd significand
/// stops one short of the midpoint. `f32_from_u32` is that same
/// round-to-nearest-even, so the index and the fraction stay identical to the
/// search this replaced.
fn floor_index(value: f32, limit: u32) -> Result<u32, InterpolationError> {
    let bits = value.to_bits();
    let exponent = (bits >> 23) & 0xff;
    let significand = (bits & 0x007f_ffff) | 0x0080_0000;
    // `value` is `significand * 2^(exponent - 150)`, and the caller's guard
    // keeps it below `2^32`, so `exponent` is at most 158 for a finite value.
    let candidate = if exponent == 0 {
        // Zero and the subnormals truncate to zero.
        0
    } else if exponent <= 150 {
        // Below `2^24` the truncation is the significand shifted onto the
        // integer grid, and a value below one has no integer part.
        let shift = 150 - exponent;
        if shift > 23 { 0 } else { significand >> shift }
    } else {
        // `exponent - 150` is the log2 of the grid step, and one less is half
        // a step. The 64-bit shift and the `u32` conversion only refuse a
        // value the caller's guard already refused.
        let step = exponent - 150;
        let half = 1_u32
            .checked_shl(step - 1)
            .ok_or(InterpolationError::Outside)?;
        let truncated = u64::from(significand)
            .checked_shl(step)
            .ok_or(InterpolationError::Outside)?;
        let extra = if significand.is_multiple_of(2) {
            half
        } else {
            half - 1
        };
        u32::try_from(truncated + u64::from(extra)).map_err(|_| InterpolationError::Outside)?
    };
    Ok(candidate.min(limit.saturating_sub(1)))
}

fn f32_from_u32(value: u32) -> f32 {
    let high = u16::try_from(value >> 16).unwrap_or(0);
    let low = u16::try_from(value & 0xffff).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// Equivalence of [`floor_fraction`] with the binary search it replaced.
///
/// The search is kept here verbatim, under its own names, as the reference.
/// The exhaustive test compares every `f32` bit pattern against it for the
/// limits the linear path is reached with, so a change that moves one index
/// or one fraction bit is refused rather than reported as a speed-up.
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{InterpolationError, f32_from_u32, floor_fraction};

    /// The F-325 two-`u16` reconstruction, verbatim.
    fn search_f32_from_u32(value: u32) -> f32 {
        let high = u16::try_from(value >> 16).unwrap_or(0);
        let low = u16::try_from(value & 0xffff).unwrap_or(0);
        f32::from(high) * 65_536.0 + f32::from(low)
    }

    /// The F-325 binary search, verbatim.
    fn search_floor_fraction(value: f32, limit: u32) -> Result<(u32, f32), InterpolationError> {
        if !value.is_finite() || value < 0.0 {
            return Err(InterpolationError::Outside);
        }
        let limit_f = search_f32_from_u32(limit);
        if value >= limit_f {
            return Err(InterpolationError::Outside);
        }
        let mut lo = 0_u32;
        let mut hi = limit;
        while lo.saturating_add(1) < hi {
            let mid = lo + (hi - lo) / 2;
            if search_f32_from_u32(mid) <= value {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok((lo, value - search_f32_from_u32(lo)))
    }

    /// Limits the linear path is reached with, including both sides of `2^24`.
    const LIMITS: [u32; 13] = [
        1,
        2,
        3,
        511,
        512,
        513,
        4096,
        65_535,
        65_536,
        16_777_215,
        16_777_216,
        16_777_217,
        u32::MAX,
    ];

    /// Compare both functions on one input, refusing on any difference.
    ///
    /// Both `Ok` must carry the same index and the same fraction bits, so a
    /// `0.0` and a `-0.0` are not equal here. Both errors must be the same
    /// variant. `failed` lets the exhaustive test stop its other limits once
    /// one has found a counterexample.
    fn assert_agrees(bits: u32, limit: u32, failed: &AtomicBool) {
        let value = f32::from_bits(bits);
        let search = search_floor_fraction(value, limit);
        let indexed = floor_fraction(value, limit);
        let agrees = match (search, indexed) {
            (Ok((search_index, search_fraction)), Ok((index, fraction))) => {
                search_index == index && search_fraction.to_bits() == fraction.to_bits()
            }
            (Err(search_error), Err(index_error)) => search_error == index_error,
            _ => false,
        };
        if !agrees {
            failed.store(true, Ordering::Relaxed);
        }
        assert!(
            agrees,
            "value bits {bits:#010x} ({value:?}) limit {limit}: search {search:?}, index {indexed:?}"
        );
    }

    /// The values a bit pattern walk reaches first, plus the boundaries.
    ///
    /// `-0.0` and the subnormals are here because the search accepts them and
    /// the fraction can carry the sign. `NaN` and both infinities must be
    /// refused. The `2^24` family is where the integer grid stops being
    /// exact, so the index may be past `value` there.
    #[test]
    fn floor_fraction_agrees_on_the_edges() {
        let failed = AtomicBool::new(false);
        let mut edges = vec![
            0.0_f32,
            -0.0,
            f32::from_bits(1),
            f32::from_bits(0x007f_ffff),
            f32::from_bits(0x0080_0000),
            0.5,
            1.0,
            1.5,
            f32::from_bits(0x4b7f_ffff),
            f32::from_bits(0x4b80_0000),
            f32::from_bits(0x4b80_0001),
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::from_bits(0x7fc0_0000),
            f32::from_bits(0xffc0_0000),
            f32::from_bits(0x7f7f_ffff),
            f32::from_bits(0x4f7f_ffff),
        ];
        for limit in LIMITS {
            let limit_f = f32_from_u32(limit);
            edges.push(limit_f);
            edges.push(f32::from_bits(limit_f.to_bits() - 1));
            for value in &edges {
                assert_agrees(value.to_bits(), limit, &failed);
            }
        }
    }

    /// The index and the fraction bits, so a `0.0` and a `-0.0` differ here.
    fn answer(value: f32, limit: u32) -> Result<(u32, u32), InterpolationError> {
        floor_fraction(value, limit).map(|(index, fraction)| (index, fraction.to_bits()))
    }

    /// The pinned answers the replacement must keep, read off the search.
    ///
    /// Above `2^24` the index can be past `value`, because the greatest
    /// integer whose binary32 image rounds down onto `value` is the midpoint
    /// to the next `f32`. These are the cases a "just truncate" rewrite gets
    /// wrong, and the fraction is still the subtraction of the rounded index.
    #[test]
    fn floor_fraction_keeps_the_coarse_grid_answers() {
        assert_eq!(answer(0.0, 3), Ok((0, 0.0_f32.to_bits())));
        assert_eq!(answer(-0.0, 3), Ok((0, (-0.0_f32).to_bits())));
        assert_eq!(answer(1.5, 3), Ok((1, 0.5_f32.to_bits())));
        assert_eq!(answer(2.5, 3), Ok((2, 0.5_f32.to_bits())));
        assert_eq!(answer(3.0, 3), Err(InterpolationError::Outside));
        assert_eq!(answer(f32::INFINITY, 3), Err(InterpolationError::Outside));
        assert_eq!(answer(f32::NAN, 3), Err(InterpolationError::Outside));
        assert_eq!(answer(-1.0, 3), Err(InterpolationError::Outside));
        assert_eq!(answer(0.0, 0), Err(InterpolationError::Outside));
        // 2^24 is exact, and the midpoint to the next f32 rounds down onto it
        // because its significand is even, so the index is one past `value`.
        assert_eq!(
            answer(16_777_216.0, u32::MAX),
            Ok((16_777_217, 0.0_f32.to_bits()))
        );
        // The next even integer is exact and has an odd significand, so its
        // index is itself. The one after has an even significand and its
        // index is the midpoint above it.
        assert_eq!(
            answer(16_777_218.0, u32::MAX),
            Ok((16_777_218, 0.0_f32.to_bits()))
        );
        assert_eq!(
            answer(16_777_220.0, u32::MAX),
            Ok((16_777_221, 0.0_f32.to_bits()))
        );
        // The largest f32 below 2^32 has an odd significand, so its index is
        // one short of the midpoint and the fraction stays zero.
        assert_eq!(
            answer(4_294_967_040.0, u32::MAX),
            Ok((4_294_967_167, 0.0_f32.to_bits()))
        );
    }

    /// Every `f32` bit pattern, every limit, against the search.
    ///
    /// `2^32 * 13` comparisons. One thread per limit keeps it to a few
    /// minutes in release. This is the gate the replacement is justified by,
    /// so it must not be reduced to a sample.
    #[test]
    #[ignore = "2^32 bit patterns times thirteen limits, minutes in release"]
    fn floor_fraction_agrees_on_every_f32_pattern() {
        let failed = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for limit in LIMITS {
                let failed = &failed;
                scope.spawn(move || {
                    let mut bits = 0_u32;
                    loop {
                        // Stop the other limits once one has a counterexample,
                        // so a mutated build does not wait for the slowest.
                        if failed.load(Ordering::Relaxed) {
                            return;
                        }
                        assert_agrees(bits, limit, failed);
                        if bits == u32::MAX {
                            return;
                        }
                        bits += 1;
                    }
                });
            }
        });
    }
}
