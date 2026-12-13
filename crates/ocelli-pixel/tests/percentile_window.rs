//! Percentile window fixtures, F-303 AC1 to AC7 and AC9.
//!
//! DICOM does not define this window. It is the migration target's PET rule,
//! `dicom-tools/frontend/src/viewer/cornerstone.ts:34-55`, transcribed in the
//! F-303 plan, over the modality stage of DICOM PS3.3 C.11.1:
//!
//! ```text
//! v = stored * slope + intercept          PS3.3 C.11.1
//! step  = max(1, floor(len / 200000))     indices 0, step, 2 * step, ..
//! keep v when v > 0 and v is finite
//! refuse when fewer than 10 are kept
//! sort ascending, upper = values[min(n - 1, floor(n * 0.995))]
//! width = upper, center = upper / 2
//! ```
//!
//! `floor(n * 0.995)` is JavaScript's, a product of two binary64 values
//! rounded once and floored. Every expected value below is hand-computed from
//! that text and PS3.3 C.11.1, never from Ocelli output. The products were
//! checked in binary64 by hand: `13 * 0.995 = 12.935`, `300 * 0.995 = 298.5`,
//! `10 * 0.995 = 9.95`, `1000 * 0.995 = 995.0`, `2000 * 0.995 = 1990.0` and
//! `131801 * 0.995 = 131141.995`.

use ocelli_core::Stored;
use ocelli_pixel::{
    INCUMBENT_PET_RULE, ModalityTransform, PercentileRule, PercentileRuleError, PercentileWindow,
    PercentileWindowError, PixelError, percentile_scratch_len, positive_percentile_window,
};

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok(), "{result:?}");
        let Ok(value) = result else { return };
        value
    }};
}

fn rescale(slope: f32, intercept: f32) -> Result<ModalityTransform, PixelError> {
    ModalityTransform::new(None, Some(slope), Some(intercept))
}

/// Stored values in the order given. Every literal used is an integer below
/// 2^24, so each is exact in `f32`.
fn stored(values: impl IntoIterator<Item = f32>) -> Vec<Stored> {
    values.into_iter().map(Stored).collect()
}

/// `0.0, 1.0, .., (count - 1)` as `f32`, each exact below 2^24.
fn counting(count: u16) -> impl Iterator<Item = f32> {
    (0..count).map(f32::from)
}

/// The window over `samples` through `modality` with the incumbent rule and
/// a scratch reserved by `percentile_scratch_len`, as the decode route will.
fn incumbent(
    samples: &[Stored],
    modality: &ModalityTransform,
) -> Result<PercentileWindow, PercentileWindowError> {
    let mut scratch =
        Vec::with_capacity(percentile_scratch_len(samples.len(), &INCUMBENT_PET_RULE));
    positive_percentile_window(samples, modality, &INCUMBENT_PET_RULE, &mut scratch)
}

#[track_caller]
fn assert_window(window: PercentileWindow, width: f32, center: f32, kept: usize) {
    assert_eq!(window.width.to_bits(), width.to_bits(), "width {window:?}");
    assert_eq!(
        window.center.to_bits(),
        center.to_bits(),
        "center {window:?}"
    );
    assert_eq!(window.kept, kept, "kept {window:?}");
}

/// AC1. 16 samples, stored `0 .. 15`, slope 0.5, intercept -1, PS3.3
/// C.11.1: values `-1, -0.5, 0, 0.5, .., 6.5`. Step `max(1, 16 / 200000)`
/// is 1. Kept `v > 0`: stored 3 to 15, `n = 13`. Index
/// `min(12, floor(13 * 0.995 = 12.935)) = 12`, value 6.5. Width 6.5,
/// centre 3.25.
///
/// Rejected: nearest rank `ceil(0.995 * 13) = 13` reads past the end, and a
/// skipped rescale gives width 15.
#[test]
fn ac1_window_is_the_upper_percentile_of_rescaled_positives() {
    let modality = require_ok!(rescale(0.5, -1.0));
    let window = require_ok!(incumbent(&stored(counting(16)), &modality));
    assert_window(window, 6.5, 3.25, 13);
}

/// AC2, the filter. 300 zeros, values `1 .. 300`, one -5, one NaN and one
/// +inf, identity rescale, 603 samples, step 1. Kept `n = 300`, index
/// `floor(300 * 0.995 = 298.5) = 298`, value 299. Width 299, centre 149.5.
///
/// Rejected: `v >= 0` keeps 600, index `floor(597.0) = 597`, value 298.
/// Dropping the finite test keeps +inf, `n = 301`, index
/// `floor(299.495) = 299`, value 300.
#[test]
fn ac2_keeps_only_finite_positive_values() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = stored(
        core::iter::repeat_n(0.0, 300)
            .chain((1..=300_u16).map(f32::from))
            .chain([-5.0, f32::NAN, f32::INFINITY]),
    );
    assert_eq!(samples.len(), 603);
    let window = require_ok!(incumbent(&samples, &modality));
    assert_window(window, 299.0, 149.5, 300);
}

/// AC3, the count floor. 9 positives `1 .. 9` among zeros refuse
/// `TooFew { kept: 9 }`. 10 positives `1 .. 10`: index
/// `min(9, floor(10 * 0.995 = 9.95)) = 9`, value 10, width 10, centre 5.
///
/// Rejected: `kept <= min_count`, which refuses at exactly 10.
#[test]
fn ac3_fewer_than_the_floor_refuses_and_the_floor_itself_windows() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let nine = stored(core::iter::repeat_n(0.0, 50).chain((1..=9_u16).map(f32::from)));
    assert_eq!(
        incumbent(&nine, &modality),
        Err(PercentileWindowError::TooFew { kept: 9 })
    );
    let ten = stored(core::iter::repeat_n(0.0, 50).chain((1..=10_u16).map(f32::from)));
    let window = require_ok!(incumbent(&ten, &modality));
    assert_window(window, 10.0, 5.0, 10);
}

/// AC4's frame, 999 by 1200 samples, `len = 1,198,800`, stored 100 at every
/// index divisible by 5 and 50000 elsewhere.
fn ac4_frame() -> Vec<Stored> {
    (0..1_198_800_usize)
        .map(|index| Stored(if index % 5 == 0 { 100.0 } else { 50_000.0 }))
        .collect()
}

/// AC4, the stride and its start. Identity rescale. Step
/// `max(1, floor(1,198,800 / 200,000 = 5.994)) = 5`, read indices 0, 5, 10,
/// .., every one holding 100, `n = 1,198,800 / 5 = 239,760`. Value 100,
/// width 100, centre 50.
///
/// Rejected: a full scan, a step of 6 from `ceil` or `round`, or a start at
/// `step / 2`, each of which reads 50000 values and gives width 50000.
#[test]
fn ac4_stride_is_the_integer_quotient_starting_at_zero() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = ac4_frame();
    let window = require_ok!(incumbent(&samples, &modality));
    assert_window(window, 100.0, 50.0, 239_760);
}

/// AC5, the index product. 132,000 samples, 199 zeros and values
/// `1 .. 131,801`, identity rescale, step `max(1, 132000 / 200000) = 1`.
/// `n = 131,801` and `131801 * 0.995` in binary64 is 131141.995, floor
/// 131,141, value 131,142. Width 131,142, centre 65,571.
///
/// Rejected: the product in `f32`, where `131801 * 0.995` rounds to
/// 131,142.0 and selects 131,143, and an index from `round`, the same.
#[test]
fn ac5_index_is_the_floor_of_a_binary64_product() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = stored(core::iter::repeat_n(0.0, 199).chain(ascending(131_801)));
    assert_eq!(samples.len(), 132_000);
    let window = require_ok!(incumbent(&samples, &modality));
    assert_window(window, 131_142.0, 65_571.0, 131_801);
}

/// `1.0, 2.0, .., count` as `f32`, by repeated addition of 1.0, which is
/// exact while the values stay below 2^24. No `as` cast. Test-only.
fn ascending(count: usize) -> impl Iterator<Item = f32> {
    core::iter::successors(Some(1.0_f32), |value| Some(value + 1.0)).take(count)
}

/// AC6, no allocation. A scratch reserved to
/// `percentile_scratch_len(1_198_800, &INCUMBENT_PET_RULE)`, which is
/// `ceil(1,198,800 / 5) = 239,760`, windows AC4's frame with its capacity
/// and address unchanged. A capacity of 239,759 refuses `Scratch` and never
/// grows.
///
/// Rejected: a `Vec` per call, or growth on demand.
#[test]
fn ac6_scratch_is_reserved_once_and_never_grows() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = ac4_frame();
    let reserved = percentile_scratch_len(samples.len(), &INCUMBENT_PET_RULE);
    assert_eq!(reserved, 239_760);

    let mut scratch: Vec<f32> = Vec::with_capacity(reserved);
    let capacity = scratch.capacity();
    let address = scratch.as_ptr();
    let window = require_ok!(positive_percentile_window(
        &samples,
        &modality,
        &INCUMBENT_PET_RULE,
        &mut scratch
    ));
    assert_window(window, 100.0, 50.0, 239_760);
    assert_eq!(scratch.capacity(), capacity);
    assert_eq!(scratch.as_ptr(), address);

    // A second decode reuses the same reservation.
    let again = require_ok!(positive_percentile_window(
        &samples,
        &modality,
        &INCUMBENT_PET_RULE,
        &mut scratch
    ));
    assert_eq!(again, window);
    assert_eq!(scratch.capacity(), capacity);
    assert_eq!(scratch.as_ptr(), address);

    let mut short: Vec<f32> = Vec::with_capacity(239_759);
    let short_capacity = short.capacity();
    let short_address = short.as_ptr();
    assert_eq!(
        positive_percentile_window(&samples, &modality, &INCUMBENT_PET_RULE, &mut short),
        Err(PercentileWindowError::Scratch)
    );
    assert_eq!(short.capacity(), short_capacity);
    assert_eq!(short.as_ptr(), short_address);
    assert!(short.len() <= short_capacity);
}

/// AC6, the helper at lengths the step does not divide. Step
/// `floor(1,198,801 / 200,000 = 5.994005) = 5`, indices 0, 5, ..,
/// 1,198,800 = 5 * 239,760, so `ceil(239,760.2) = 239,761`. Step
/// `floor(1,198,799 / 200,000 = 5.993995) = 5`, last index
/// 1,198,795 = 5 * 239,759, so `ceil(239,759.8) = 239,760`. A helper using
/// `/` gives 239,760 and 239,759.
///
/// A 1,198,801-sample frame of stored 100, identity rescale, PS3.3 C.11.1,
/// windows within the helper's reservation: kept 239,761, every value 100,
/// width 100, centre 50.
#[test]
fn ac6_scratch_len_rounds_up_for_an_uneven_length() {
    assert_eq!(
        percentile_scratch_len(1_198_801, &INCUMBENT_PET_RULE),
        239_761
    );
    assert_eq!(
        percentile_scratch_len(1_198_799, &INCUMBENT_PET_RULE),
        239_760
    );

    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = vec![Stored(100.0); 1_198_801];
    let mut scratch: Vec<f32> =
        Vec::with_capacity(percentile_scratch_len(samples.len(), &INCUMBENT_PET_RULE));
    let capacity = scratch.capacity();
    let window = require_ok!(positive_percentile_window(
        &samples,
        &modality,
        &INCUMBENT_PET_RULE,
        &mut scratch
    ));
    assert_window(window, 100.0, 50.0, 239_761);
    assert_eq!(scratch.capacity(), capacity);
}

/// The `n - 1` cap on the index. Rule `(1.0, 200000, 1)`, stored `1 .. 10`,
/// identity rescale, PS3.3 C.11.1: `n = 10`, the product `10 * 1.0 = 10.0`
/// floors to 10, past the last index, and `min(9, 10) = 9` selects value
/// 10. Width 10, centre 5.
#[test]
fn upper_of_one_is_capped_at_the_last_index() {
    let rule = require_ok!(PercentileRule::new(1.0, 200_000, 1));
    let modality = require_ok!(rescale(1.0, 0.0));
    let samples = stored((1..=10_u16).map(f32::from));
    let mut scratch: Vec<f32> = Vec::with_capacity(percentile_scratch_len(samples.len(), &rule));
    let window = require_ok!(positive_percentile_window(
        &samples,
        &modality,
        &rule,
        &mut scratch
    ));
    assert_window(window, 10.0, 5.0, 10);
}

/// The incumbent's window over `stored` integers, transcribed from
/// `cornerstone.ts:34-55` in binary64: `v = px * slope + intercept`, keep
/// `v > 0 && isFinite(v)`, sort, `values[min(n - 1, floor(n * 0.995))]`.
/// The step is 1 for the sizes used here. Returns the upper value and the
/// stored value that produced it.
fn incumbent_f64(stored: &[u16], slope: f64, intercept: f64) -> Option<(f64, u16)> {
    let mut values: Vec<(f64, u16)> = stored
        .iter()
        .map(|&px| (f64::from(px) * slope + intercept, px))
        .filter(|(v, _)| *v > 0.0 && v.is_finite())
        .collect();
    if values.len() < 10 {
        return None;
    }
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = u32::try_from(values.len()).ok()?;
    let product = f64::from(count) * 0.995;
    // floor(product) as the largest index k with k <= product, which needs
    // no float to integer conversion.
    let mut index = 0_usize;
    while index + 1 < values.len() && f64::from(u32::try_from(index + 1).ok()?) <= product {
        index += 1;
    }
    values.get(index).copied()
}

/// AC7, binary64 against binary32 rescale. Stored `1 .. 2000`, slope
/// 0.1234567, intercept 0, which PS3.3 C.8.9.4 Table C.8-63 requires of a
/// PET image ("The Rescale Intercept is always zero for PET images"). The
/// incumbent, in binary64, keeps all 2000, index `floor(2000 * 0.995 =
/// 1990.0) = 1990`, stored value 1991, upper `1991 * 0.1234567 =
/// 245.8022897`. Ocelli rescales in `f32`, PS3.3 C.11.1 as stage 1 writes
/// it, and must select the same stored value, so its width is stage 1's
/// value for stored 1991 and within `2^-22` of the incumbent's relative to
/// it, one `f32` half-ULP for the slope's narrowing and one for the product.
///
/// Rejected: a filter or sort on stored values that ignores the rescale, and
/// a drift past the bound.
#[test]
fn ac7_binary32_rescale_selects_the_incumbents_stored_value() {
    let slope_text = 0.123_456_7_f64;
    let modality = require_ok!(rescale(0.123_456_7_f32, 0.0));
    let raw: Vec<u16> = (1..=2000_u16).collect();
    let incumbent_window = incumbent_f64(&raw, slope_text, 0.0);
    assert!(
        incumbent_window.is_some(),
        "the incumbent refused AC7's frame"
    );
    let Some((expected, expected_stored)) = incumbent_window else {
        return;
    };
    assert_eq!(expected_stored, 1991);

    let samples = stored(raw.iter().copied().map(f32::from));
    let window = require_ok!(incumbent(&samples, &modality));
    let selected = modality.apply(Stored(1991.0)).0;
    assert_eq!(window.width.to_bits(), selected.to_bits());
    assert_eq!(window.kept, 2000);
    let drift = (f64::from(window.width) - expected).abs();
    assert!(
        drift <= expected * 2.0_f64.powi(-22),
        "drift {drift} past 2^-22 of {expected}"
    );
}

/// AC9, the incumbent's own tests, `cornerstone.test.tsx:154-174`, in Rust.
///
/// - 999 values `(i % 100) + 1` then 100000: `n = 1000`, index
///   `floor(1000 * 0.995 = 995.0) = 995`. Sorted, indices 0 to 989 hold 1 to
///   99 ten times each, 990 to 998 hold 100, 999 holds 100000. Value 100,
///   width 100, centre 50.
/// - Values `1 .. 1000`: index 995, value 996, width 996, centre 498.
/// - The same with slope 2, PS3.3 C.11.1: value 1992, width 1992, centre
///   996.
/// - Modality `CT` is the decode route's test, AC10 and AC11, not this
///   function's.
#[test]
fn ac9_the_incumbents_own_cases() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let spiked = stored(
        (0..999_u16)
            .map(|i| f32::from(i % 100 + 1))
            .chain([100_000.0]),
    );
    let window = require_ok!(incumbent(&spiked, &identity));
    assert_window(window, 100.0, 50.0, 1000);
    assert!(window.width < 200.0);

    let ramp = stored((1..=1000_u16).map(f32::from));
    let window = require_ok!(incumbent(&ramp, &identity));
    assert_window(window, 996.0, 498.0, 1000);

    let doubled = require_ok!(rescale(2.0, 0.0));
    let window = require_ok!(incumbent(&ramp, &doubled));
    assert_window(window, 1992.0, 996.0, 1000);
}

/// An empty frame is `Empty`, before any step is taken.
#[test]
fn empty_frame_refuses() {
    let modality = require_ok!(rescale(1.0, 0.0));
    let mut scratch = Vec::new();
    assert_eq!(
        positive_percentile_window(&[], &modality, &INCUMBENT_PET_RULE, &mut scratch),
        Err(PercentileWindowError::Empty)
    );
    assert_eq!(percentile_scratch_len(0, &INCUMBENT_PET_RULE), 0);
}

/// `PercentileRule::new` refuses an `upper` that is not finite or not in
/// `(0, 1]`, a `sample_target` of 0 and a `min_count` of 0, and the
/// incumbent's rule is `(0.995, 200000, 10)`.
#[test]
fn rule_bounds_and_the_incumbent_rule() {
    assert_eq!(
        PercentileRule::new(0.995, 200_000, 10),
        Ok(INCUMBENT_PET_RULE)
    );
    assert!(PercentileRule::new(1.0, 1, 1).is_ok());
    for upper in [0.0, -0.5, 1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            PercentileRule::new(upper, 200_000, 10),
            Err(PercentileRuleError::Upper),
            "{upper}"
        );
    }
    assert_eq!(
        PercentileRule::new(0.995, 0, 10),
        Err(PercentileRuleError::SampleTarget)
    );
    assert_eq!(
        PercentileRule::new(0.995, 200_000, 0),
        Err(PercentileRuleError::MinCount)
    );
}
