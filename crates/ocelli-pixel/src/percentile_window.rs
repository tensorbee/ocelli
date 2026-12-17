//! The positive percentile window, F-303.
//!
//! A computed stage 2 window for a PET frame, the migration target's own
//! rule (`dicom-tools/frontend/src/viewer/cornerstone.ts:34-55`, transcribed
//! in the F-303 plan). DICOM does not define it. The window spans 0 to the
//! upper percentile of the frame's positive, finite post-modality values,
//! `width = upper` and `center = upper / 2`, and the decode route draws it
//! LINEAR_EXACT, PS3.3 C.11.2.1.3.2, as [`crate::RangeWindow`] and
//! [`crate::AutoWindow`] are drawn.
//!
//! The values ranked are [`ModalityTransform::apply`]'s output, PS3.3
//! C.11.1, the values stage 1 writes, so the window ranks exactly what is
//! drawn. The incumbent rescales in `f64` and stage 1 in `f32`. For a
//! positive slope both are monotone in the stored value. PS3.3 C.8.9.4
//! Table C.8-63 says "The Rescale Intercept is always zero for PET images",
//! and with a zero intercept both keep the same stored values, the same
//! stored value holds the selected rank, and the width differs from the
//! incumbent's only by the rescale's rounding, at most `2^-22` relative,
//! one `f32` half-ULP for the slope's narrowing and one for the product.
//! No bound is claimed for a nonzero intercept. The addition can cancel, so
//! the relative difference can be far larger, and a value within rounding
//! of zero can cross the `v > 0` filter. Under a Modality LUT Sequence the
//! ranked values are the table's outputs, PS3.3 C.11.1, where the incumbent
//! ranks slope and intercept, so no bound is claimed there either. This is
//! not SUV, which is a separate path (HLD section 18.1).

use alloc::vec::Vec;

use ocelli_core::Stored;

use crate::ModalityTransform;

/// The rule's three parameters. Validated once by [`PercentileRule::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PercentileRule {
    /// The upper percentile as a fraction, in `(0, 1]`.
    upper: f64,
    /// The sample count the stride aims at, at least 1.
    sample_target: u32,
    /// The fewest kept values that form a window, at least 1.
    min_count: u32,
}

/// The incumbent's PET rule: the 99.5th percentile, a stride aiming at
/// 200,000 samples, and at least 10 kept values.
pub const INCUMBENT_PET_RULE: PercentileRule = PercentileRule {
    upper: 0.995,
    sample_target: 200_000,
    min_count: 10,
};

/// Why [`PercentileRule::new`] refused its parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PercentileRuleError {
    /// `upper` is not finite or not in `(0, 1]`.
    Upper,
    /// `sample_target` is 0.
    SampleTarget,
    /// `min_count` is 0.
    MinCount,
}

impl PercentileRule {
    /// A validated rule.
    ///
    /// # Errors
    ///
    /// [`PercentileRuleError::Upper`] when `upper` is NaN, infinite or not in
    /// `(0, 1]`, [`PercentileRuleError::SampleTarget`] for a `sample_target`
    /// of 0 and [`PercentileRuleError::MinCount`] for a `min_count` of 0.
    pub fn new(
        upper: f64,
        sample_target: u32,
        min_count: u32,
    ) -> Result<Self, PercentileRuleError> {
        // NaN fails both comparisons, and `upper <= 1.0` excludes +inf.
        if !(upper > 0.0 && upper <= 1.0) {
            return Err(PercentileRuleError::Upper);
        }
        if sample_target == 0 {
            return Err(PercentileRuleError::SampleTarget);
        }
        if min_count == 0 {
            return Err(PercentileRuleError::MinCount);
        }
        Ok(Self {
            upper,
            sample_target,
            min_count,
        })
    }

    /// `max(1, len / sample_target)` in integer division, the incumbent's
    /// `Math.max(1, Math.floor(px.length / 200_000))`.
    ///
    /// `usize::try_from(u32)` fails only where `usize` is narrower than 32
    /// bits, and there `sample_target` exceeds every `len`, so the quotient
    /// is 0 and the step is 1, which the fallback gives.
    fn step(&self, len: usize) -> usize {
        usize::try_from(self.sample_target).map_or(1, |target| (len / target).max(1))
    }
}

/// The window, in modality units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PercentileWindow {
    /// Window Center, half the width, exact in binary.
    pub center: f32,
    /// Window Width, the selected value. Positive and finite.
    pub width: f32,
    /// How many sampled values were finite and positive.
    pub kept: usize,
}

/// Why no percentile window could be formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PercentileWindowError {
    /// The frame holds no samples.
    Empty,
    /// Fewer than the rule's `min_count` sampled values were finite and
    /// positive.
    TooFew {
        /// How many were.
        kept: usize,
    },
    /// `scratch`'s reserved capacity is shorter than the kept values. The
    /// function refuses rather than grow it.
    Scratch,
}

/// The scratch capacity [`positive_percentile_window`] needs for a frame of
/// `len` samples, `ceil(len / step)`, the count of indices `0, step, ..`
/// below `len`.
pub fn percentile_scratch_len(len: usize, rule: &PercentileRule) -> usize {
    len.div_ceil(rule.step(len))
}

/// The positive percentile window over `modality` applied to `stored`.
///
/// Steps, in the incumbent's order. [`PercentileWindowError::Empty`] for no
/// samples. Read indices `0, step, 2 * step, ..` with
/// `step = max(1, len / sample_target)`. Keep `v = modality.apply(s).0`
/// when `v > 0.0` and finite, into `scratch`, cleared first and never grown.
/// Refuse [`PercentileWindowError::TooFew`] below `min_count`. Select the
/// value at `min(n - 1, floor(n * upper))` and return it as the width with
/// half of it as the centre.
///
/// Rounding. The index's product is one binary64 multiplication, as
/// JavaScript computes `values.length * 0.995`, and its floor is found by
/// comparison against exact binary64 integers, so no float is converted to
/// an integer and no `as` cast appears. `width / 2.0` is exact in binary,
/// one exponent step down, for every kept value at or above twice the
/// smallest normal `f32`, 2^-125. Below that the halving rounds to nearest
/// even in the subnormal range, which no PET value in Bq/ml reaches.
///
/// Selection is `select_nth_unstable_by` with `f32::total_cmp`, which places
/// the element a full ascending sort places at that index, because every
/// kept value is finite and positive.
///
/// # Errors
///
/// [`PercentileWindowError::Empty`] for an empty slice,
/// [`PercentileWindowError::Scratch`] when `scratch`'s capacity cannot hold
/// the next kept value, and [`PercentileWindowError::TooFew`] when fewer
/// than `min_count` values are kept.
pub fn positive_percentile_window(
    stored: &[Stored],
    modality: &ModalityTransform,
    rule: &PercentileRule,
    scratch: &mut Vec<f32>,
) -> Result<PercentileWindow, PercentileWindowError> {
    if stored.is_empty() {
        return Err(PercentileWindowError::Empty);
    }
    scratch.clear();
    for sample in stored.iter().step_by(rule.step(stored.len())).copied() {
        let value = modality.apply(sample).0;
        if value > 0.0 && value.is_finite() {
            if scratch.len() == scratch.capacity() {
                return Err(PercentileWindowError::Scratch);
            }
            scratch.push(value);
        }
    }
    let kept = scratch.len();
    // `usize::try_from(u32)` fails only where `usize` is narrower than 32
    // bits, and there `min_count` exceeds every possible count.
    if !usize::try_from(rule.min_count).is_ok_and(|min_count| kept >= min_count) {
        return Err(PercentileWindowError::TooFew { kept });
    }
    let index = floor_index(kept, rule.upper);
    let (_, selected, _) = scratch.select_nth_unstable_by(index, f32::total_cmp);
    let width = *selected;
    Ok(PercentileWindow {
        center: width / 2.0,
        width,
        kept,
    })
}

/// The positive percentile window over stage 1's own sample buffer.
///
/// `samples` must hold exactly the first `4 * stored_count` bytes of stage
/// 1's buffer, one little-endian `f32` per stored sample, PS3.3 C.11.1, and
/// no whole slot beyond them. The stride is derived from the slot count,
/// `samples.len() / 4` rounded down, so a buffer carrying an extra whole
/// slot would step a different index set from
/// [`positive_percentile_window`]'s and form a different window. The
/// decode route passes that exact prefix and refuses a buffer whose length is
/// not `4 * stored_count`. A trailing partial four-byte slot is not a sample
/// and is ignored. Under that precondition this is
/// [`positive_percentile_window`] with the same steps, order and selection
/// over the same values, so the two return the same window bits for the same
/// frame, and it does not apply the modality transform a second time.
///
/// The filter `v > 0.0 && v.is_finite()` is evaluated on the bit pattern:
/// sign 0, not all-zero bits (that is +0.0), and an exponent below all ones
/// (which excludes both infinities and every NaN). Every kept value is then
/// a positive finite `f32`, where the bit pattern orders exactly as the
/// value does, so selection is `select_nth_unstable` on `u32` and places
/// the value a `f32::total_cmp` selection places at the index.
///
/// `scratch` holds the kept values' bit patterns, cleared first and never
/// grown, the same reservation [`percentile_scratch_len`] sizes.
///
/// # Errors
///
/// [`PercentileWindowError::Empty`] for fewer than four bytes,
/// [`PercentileWindowError::Scratch`] when `scratch`'s capacity cannot hold
/// the next kept value, and [`PercentileWindowError::TooFew`] when fewer
/// than `min_count` values are kept.
pub fn positive_percentile_window_samples(
    samples: &[u8],
    rule: &PercentileRule,
    scratch: &mut Vec<u32>,
) -> Result<PercentileWindow, PercentileWindowError> {
    let (slots, _) = samples.as_chunks::<4>();
    if slots.is_empty() {
        return Err(PercentileWindowError::Empty);
    }
    scratch.clear();
    for slot in slots.iter().step_by(rule.step(slots.len())) {
        let bits = u32::from_le_bytes(*slot);
        if bits & 0x8000_0000 == 0 && bits != 0 && (bits & 0x7f80_0000) != 0x7f80_0000 {
            if scratch.len() == scratch.capacity() {
                return Err(PercentileWindowError::Scratch);
            }
            scratch.push(bits);
        }
    }
    let kept = scratch.len();
    // `usize::try_from(u32)` fails only where `usize` is narrower than 32
    // bits, and there `min_count` exceeds every possible count.
    if !usize::try_from(rule.min_count).is_ok_and(|min_count| kept >= min_count) {
        return Err(PercentileWindowError::TooFew { kept });
    }
    let index = floor_index(kept, rule.upper);
    let (_, selected, _) = scratch.select_nth_unstable(index);
    let width = f32::from_bits(*selected);
    Ok(PercentileWindow {
        center: width / 2.0,
        width,
        kept,
    })
}

/// `min(count - 1, floor(count * upper))`, the product one binary64
/// multiplication, for `count >= 1` and `upper` in `(0, 1]`.
///
/// The floor is the largest index `k` in `0 ..= count - 1` with
/// `k <= product`, found by bisection. Every count below 2^53 converts to
/// binary64 exactly, so each comparison is exact. A kept count that large
/// would need a 32 PiB scratch.
fn floor_index(count: usize, upper: f64) -> usize {
    let product = exact_f64(count) * upper;
    let mut low = 0_usize;
    let mut high = count.saturating_sub(1);
    // Invariant: `low <= product`, and every index above `high` exceeds it
    // or is past the end. Index 0 qualifies because `product >= 0`.
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if exact_f64(middle) <= product {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// A count as binary64, exact below 2^53, from its two 32-bit halves.
///
/// `u64::try_from(usize)` cannot fail on any target Rust supports, whose
/// `usize` is at most 64 bits, so the fallback is unreachable.
fn exact_f64(count: usize) -> f64 {
    let wide = u64::try_from(count).unwrap_or(u64::MAX);
    let high = u32::try_from(wide >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(wide & 0xffff_ffff).unwrap_or(u32::MAX);
    f64::from(high) * 4_294_967_296.0 + f64::from(low)
}
