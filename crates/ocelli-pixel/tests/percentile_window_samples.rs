//! Differential proof for `positive_percentile_window_samples`, F-303.
//!
//! The decode route now ranks the values stage 1 already wrote into its
//! sample buffer, one little-endian `f32` per stored sample, instead of
//! applying the modality transform a second time. The fused reader must
//! return exactly the window `positive_percentile_window` returns for the
//! same frame: the same centre and width bits, the same kept count, and the
//! same refusal. This fixture compares the two over random frames and the
//! edge inputs, with every expected side computed by the unchanged function,
//! never from the fused reader.

use ocelli_core::Stored;
use ocelli_pixel::{
    LutDescriptor, ModalityTransform, PercentileRule, PercentileWindowError,
    percentile_scratch_len, positive_percentile_window, positive_percentile_window_samples,
};

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok(), "{result:?}");
        let Ok(value) = result else { return };
        value
    }};
}

/// The samples the decode route's stage 1 writes: `ModalityTransform::apply`
/// of every stored value, one little-endian `f32` each.
fn samples_for(stored: &[Stored], transform: &ModalityTransform) -> Vec<u8> {
    let mut samples = Vec::with_capacity(stored.len() * 4);
    for value in stored {
        samples.extend_from_slice(&transform.apply(*value).0.to_le_bytes());
    }
    samples
}

macro_rules! rescale {
    ($slope:expr, $intercept:expr) => {
        require_ok!(ModalityTransform::new(None, Some($slope), Some($intercept)))
    };
}

macro_rules! rule {
    ($upper:expr, $target:expr, $min:expr) => {
        require_ok!(PercentileRule::new($upper, $target, $min))
    };
}

/// Compare the two readers with a scratch of `capacity` elements each.
/// `None` asks for `percentile_scratch_len`, the route's own reservation.
#[track_caller]
fn compare_with_capacity(
    stored: &[Stored],
    transform: &ModalityTransform,
    rule: &PercentileRule,
    capacity: Option<usize>,
) {
    let capacity = capacity.unwrap_or(percentile_scratch_len(stored.len(), rule));
    let mut values_scratch: Vec<f32> = Vec::with_capacity(capacity);
    let expected = positive_percentile_window(stored, transform, rule, &mut values_scratch);
    let samples = samples_for(stored, transform);
    let mut bits_scratch: Vec<u32> = Vec::with_capacity(capacity);
    let actual = positive_percentile_window_samples(&samples, rule, &mut bits_scratch);
    match (expected, actual) {
        (Ok(expected), Ok(actual)) => {
            assert_eq!(
                expected.width.to_bits(),
                actual.width.to_bits(),
                "width for {stored:?}"
            );
            assert_eq!(
                expected.center.to_bits(),
                actual.center.to_bits(),
                "centre for {stored:?}"
            );
            assert_eq!(expected.kept, actual.kept, "kept for {stored:?}");
        }
        (Err(expected), Err(actual)) => {
            assert_eq!(expected, actual, "refusal for {stored:?}");
        }
        (expected, actual) => assert_eq!(
            expected.is_ok(),
            actual.is_ok(),
            "one reader refused and the other formed a window for {stored:?}"
        ),
    }
}

#[track_caller]
fn compare(stored: &[Stored], transform: &ModalityTransform, rule: &PercentileRule) {
    compare_with_capacity(stored, transform, rule, None);
}

fn stored(values: impl IntoIterator<Item = f32>) -> Vec<Stored> {
    values.into_iter().map(Stored).collect()
}

/// xorshift64*, a deterministic generator, so a failure reproduces.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(u64::MAX);
        usize::try_from(self.next() % bound).unwrap_or(0)
    }

    /// One stored value: a random bit pattern, or one of the patterns that
    /// exercise the filter and the ordering.
    fn value(&mut self) -> f32 {
        let special = [
            0x0000_0000_u32, // +0.0
            0x8000_0000,     // -0.0
            0x7f80_0000,     // +infinity
            0xff80_0000,     // -infinity
            0x7fc0_0000,     // quiet NaN
            0xffc0_0001,     // signalling NaN, negative
            0x7f7f_ffff,     // largest finite
            0xff7f_ffff,     // most negative finite
            0x0000_0001,     // smallest positive subnormal
            0x0000_0002,     // second positive subnormal
            0x0080_0000,     // smallest positive normal
            0x3f80_0000,     // 1.0
        ];
        let bits = match self.below(4) {
            0 => *special.get(self.below(special.len())).unwrap_or(&0),
            1 => u32::try_from(self.next() & 0xffff_ffff).unwrap_or(0) & 0x7f7f_ffff,
            2 => u32::try_from(self.next() & 0xffff_ffff).unwrap_or(0) | 0x8000_0000,
            _ => u32::try_from(self.next() & 0x00ff_ffff).unwrap_or(0) ^ 0x3f00_0000,
        };
        f32::from_bits(bits)
    }
}

/// Empty input is the same refusal from both readers.
#[test]
fn empty_is_empty() {
    let rule = rule!(0.995, 200_000, 10);
    compare(&[], &rescale!(1.0, 0.0), &rule);
    let mut scratch: Vec<u32> = Vec::new();
    assert_eq!(
        positive_percentile_window_samples(&[], &rule, &mut scratch),
        Err(PercentileWindowError::Empty)
    );
    assert_eq!(
        positive_percentile_window_samples(&[0, 0, 0], &rule, &mut scratch),
        Err(PercentileWindowError::Empty),
        "a trailing partial slot is not a sample"
    );
}

/// NaN, both infinities, both zeroes and negative values are all filtered by
/// `v > 0.0 && v.is_finite()`, exactly as the bit mask is.
#[test]
fn non_finite_and_non_positive_are_filtered() {
    let rule = rule!(0.995, 200_000, 1);
    let frame = stored([
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.0,
        -0.0,
        -1.0,
        -1.0e-30,
        f32::from_bits(1),
        f32::from_bits(2),
        7.0,
    ]);
    compare(&frame, &rescale!(1.0, 0.0), &rule);
    compare(&frame, &rescale!(2.5, -7.0), &rule);
    compare(&frame, &rescale!(-1.0, 100.0), &rule);
}

/// Negative zero is reachable from integer Pixel Data: Rescale Slope -1 with
/// Rescale Intercept -0 writes `0.0 * -1.0 + (-0.0)`, which is `-0.0`, for
/// every stored zero under PS3.3 C.11.1.1 and IEEE 754. The frame route drops it
/// because `-0.0 > 0.0` is false, and the samples route drops it because its
/// sign bit is set. Both refuse the same frame with the same kept count.
#[test]
fn negative_zero_from_a_negative_slope_is_filtered_by_both() {
    let transform = rescale!(-1.0, -0.0);
    let frame = stored([0.0, 1.0, 2.0]);
    let rule = rule!(0.995, 200_000, 1);
    compare(&frame, &transform, &rule);
    let samples = samples_for(&frame, &transform);
    let first = samples
        .get(..4)
        .unwrap_or_else(|| unreachable!("a four-byte first sample"));
    assert_eq!(
        u32::from_le_bytes(
            first
                .try_into()
                .unwrap_or_else(|_| unreachable!("four-byte slot")),
        ),
        0x8000_0000
    );
    let mut scratch: Vec<u32> = Vec::with_capacity(percentile_scratch_len(frame.len(), &rule));
    assert_eq!(
        positive_percentile_window_samples(&samples, &rule, &mut scratch),
        Err(PercentileWindowError::TooFew { kept: 0 })
    );
}

/// Every value equal: a window still forms, width that value.
#[test]
fn constant_is_a_window() {
    let rule = rule!(0.995, 200_000, 10);
    let frame = stored(std::iter::repeat_n(12.5, 1000));
    compare(&frame, &rescale!(1.0, 0.0), &rule);
    let frame = stored(std::iter::repeat_n(-3.0, 1000));
    compare(&frame, &rescale!(1.0, 0.0), &rule);
}

/// `max == min.next_up()`: the range window's own Constant edge, which the
/// percentile does not share, so both readers must still form the same
/// window over it.
#[test]
fn adjacent_floats_form_the_same_window() {
    let rule = rule!(1.0, 200_000, 1);
    let low = 1.0_f32;
    let high = low.next_up();
    compare(&stored([low, high]), &rescale!(1.0, 0.0), &rule);
    compare(&stored([low, high, low, high]), &rescale!(1.0, 0.0), &rule);
    let below = 0.0_f32;
    let above = below.next_up();
    compare(&stored([below, above]), &rescale!(1.0, 0.0), &rule);
}

/// The `min_count` boundary: one below refuses `TooFew`, exactly at it forms.
#[test]
fn min_count_boundary_is_the_same() {
    let rule = rule!(0.995, 200_000, 10);
    let nine = stored(std::iter::repeat_n(1.0, 9));
    compare(&nine, &rescale!(1.0, 0.0), &rule);
    let ten = stored(std::iter::repeat_n(1.0, 10));
    compare(&ten, &rescale!(1.0, 0.0), &rule);
}

/// A stride above one, exercised through a small `sample_target`, so both
/// readers step the same indices.
#[test]
fn stride_above_one_is_the_same() {
    let frame: Vec<Stored> = (0..101_u16).map(|index| Stored(f32::from(index))).collect();
    compare(&frame, &rescale!(1.0, 0.0), &rule!(0.995, 4, 1));
    compare(&frame, &rescale!(0.5, -3.0), &rule!(0.5, 10, 3));
}

/// The exact-prefix boundary the route enforces: 400,000 stored values put
/// the incumbent rule's stride at two, and a sample buffer holding exactly
/// those values agrees bit for bit. A buffer with an extra whole slot would
/// step a different index set, which is why the caller passes the prefix and
/// the route refuses anything longer.
#[test]
fn exact_prefix_at_the_stride_boundary_is_the_same() {
    let frame: Vec<Stored> = (0..400_000_u32)
        .map(|index| Stored(f32::from(u16::try_from(index % 1000).unwrap_or(0))))
        .collect();
    assert_eq!(frame.len() / 200_000, 2, "stride two at the boundary");
    compare(&frame, &rescale!(1.0, 0.0), &rule!(0.995, 200_000, 10));
}

/// A scratch shorter than the kept count refuses `Scratch` from both.
#[test]
fn short_scratch_is_the_same_refusal() {
    let rule = rule!(0.995, 200_000, 1);
    let frame: Vec<Stored> = (0..100_u16)
        .map(|index| Stored(f32::from(index) + 1.0))
        .collect();
    let reserved = percentile_scratch_len(frame.len(), &rule);
    compare_with_capacity(&frame, &rescale!(1.0, 0.0), &rule, Some(reserved - 1));
    compare_with_capacity(&frame, &rescale!(1.0, 0.0), &rule, Some(reserved));
}

/// A Modality LUT Sequence, the other stage 1 selection the route writes
/// through `ModalityTransform::apply`.
#[test]
fn a_modality_lut_is_the_same() {
    let lut = require_ok!(LutDescriptor::new(4, -1, 16, vec![0.0, 3.0, 3.0, 9.0]));
    let transform = require_ok!(ModalityTransform::new(Some(lut), None, None));
    let frame = stored([-5.0, -1.0, 0.0, 1.0, 2.0, 3.0, 100.0, f32::NAN]);
    compare(&frame, &transform, &rule!(0.995, 200_000, 1));
}

/// Random frames: random values, transforms, rules and sizes, including a
/// stride above one under the incumbent rule.
#[test]
fn random_frames_agree_bit_for_bit() {
    let mut rng = Rng(0x0c_e1_1a_55_3f_2d_19_07);
    let transforms = [
        rescale!(1.0, 0.0),
        rescale!(2.5, -7.0),
        rescale!(-1.5, 100.0),
        rescale!(0.0, 5.0),
        rescale!(1.0e-3, 1.0e3),
        rescale!(3.0, -1.0e4),
    ];
    let uppers = [0.001, 0.5, 0.995, 1.0];
    let targets = [1_u32, 3, 10, 200_000];
    let minimums = [1_u32, 2, 10, 50];
    for _ in 0..500 {
        let size = match rng.below(10) {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => rng.below(10),
            _ => rng.below(3000),
        };
        let frame: Vec<Stored> = (0..size).map(|_| Stored(rng.value())).collect();
        let Some(transform) = transforms.get(rng.below(transforms.len())) else {
            continue;
        };
        let rule = rule!(
            uppers
                .get(rng.below(uppers.len()))
                .copied()
                .unwrap_or(0.995),
            targets.get(rng.below(targets.len())).copied().unwrap_or(1),
            minimums
                .get(rng.below(minimums.len()))
                .copied()
                .unwrap_or(1)
        );
        compare(&frame, transform, &rule);
    }
    // One large frame, so the incumbent rule's stride is two.
    let frame: Vec<Stored> = (0..400_001_u32)
        .map(|index| Stored(f32::from(u16::try_from(index % 65_536).unwrap_or(0))))
        .collect();
    compare(&frame, &rescale!(1.0, 0.0), &rule!(0.995, 200_000, 10));
}

/// The route's own shape: the trial PT slice's pattern, 128 by 128 unsigned
/// stored values 0 to 999 through slope 1 and intercept 0, which is exactly
/// what `packages/core/browser/stack-fixtures.mjs` serves.
#[test]
fn the_trial_pt_slice_agrees() {
    let frame: Vec<Stored> = (0..128_usize * 128)
        .map(|at| Stored(f32::from(u16::try_from((at + 37 * 11) % 1000).unwrap_or(0))))
        .collect();
    let rule = rule!(0.995, 200_000, 10);
    let transform = rescale!(1.0, 0.0);
    compare(&frame, &transform, &rule);
    let mut scratch: Vec<u32> = Vec::with_capacity(percentile_scratch_len(frame.len(), &rule));
    let fused = require_ok!(positive_percentile_window_samples(
        &samples_for(&frame, &transform),
        &rule,
        &mut scratch
    ));
    // 16,384 samples over a period of 1000: 16 of them are 0, so 16,368 are
    // kept. `floor(16,368 * 0.995) = 16,286`, and the ascending value there
    // is 994, so the centre is 497.
    assert_eq!(fused.width.to_bits(), 994.0_f32.to_bits());
    assert_eq!(fused.center.to_bits(), 497.0_f32.to_bits());
    assert_eq!(fused.kept, 16_368);
}

/// A window from either reader has the same fields, compared by bits.
#[test]
fn windows_compare_by_bits() {
    let rule = rule!(0.995, 200_000, 10);
    let frame: Vec<Stored> = (1..=10_u16).map(|value| Stored(f32::from(value))).collect();
    let transform = rescale!(1.0, 0.0);
    let mut values_scratch: Vec<f32> =
        Vec::with_capacity(percentile_scratch_len(frame.len(), &rule));
    let expected = require_ok!(positive_percentile_window(
        &frame,
        &transform,
        &rule,
        &mut values_scratch
    ));
    let mut bits_scratch: Vec<u32> = Vec::with_capacity(percentile_scratch_len(frame.len(), &rule));
    let actual = require_ok!(positive_percentile_window_samples(
        &samples_for(&frame, &transform),
        &rule,
        &mut bits_scratch
    ));
    assert_eq!(actual.width.to_bits(), expected.width.to_bits());
    assert_eq!(actual.center.to_bits(), expected.center.to_bits());
    assert_eq!(actual.kept, expected.kept);
}
