//! Range window fixtures, F-300 AC1 and AC2.
//!
//! Every expected value is hand-computed from DICOM PS3.3 C.11.1 (the
//! modality stage, `stored * slope + intercept`) and C.11.2.1.3.2
//! (LINEAR_EXACT, `w > 0`):
//!
//! ```text
//! x <= c - w/2  -> ymin
//! x >  c + w/2  -> ymax
//! else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
//! ```
//!
//! The range window's centre is the midpoint of the post-modality minimum
//! and maximum and its width starts at `max - min`. For the integer extremes
//! of AC1 and AC2, `c - w/2` is `min` and `c + w/2` is `max` exactly, so the
//! minimum takes the clamp arm and draws `ymin`, and the maximum is not
//! greater than `c + w/2`, takes the else arm and draws
//! `(w/2 / w + 0.5) * (ymax - ymin) + ymin = ymax`. For fractional extremes
//! the rounded `c` and `w` need not reproduce `min` and `max`, and the
//! window is narrowed until both draw exactly 0.0 and 255.0, which the last
//! fixture pins.

use ocelli_core::{Modality, Stored};
use ocelli_pixel::{
    ModalityTransform, PixelError, RangeWindow, RangeWindowError, VoiFunction, VoiTransform,
    range_window,
};

const TOLERANCE: f32 = 0.0001;

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok(), "{result:?}");
        let Ok(value) = result else { return };
        value
    }};
}

#[track_caller]
fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < TOLERANCE,
        "was {actual}, wanted {expected}"
    );
}

fn rescale(slope: f32, intercept: f32) -> Result<ModalityTransform, PixelError> {
    ModalityTransform::new(None, Some(slope), Some(intercept))
}

fn stored(values: &[f32]) -> Vec<Stored> {
    values.iter().copied().map(Stored).collect()
}

/// AC1. Stored `[0, 100, 4094, 4095]`, slope 1, intercept -1024, PS3.3
/// C.11.1: modality `[-1024, -924, 3070, 3071]`. min -1024, max 3071,
/// width 3071 - (-1024) = 4095, center -1024 + 4095 / 2 = 1023.5. A width
/// of `max - min + 1`, 4096, and extremes taken before the rescale, width
/// 4095 and center 2047.5, both fail here.
#[test]
fn ac1_window_spans_the_post_modality_extremes() {
    let modality = require_ok!(rescale(1.0, -1024.0));
    let window = require_ok!(range_window(
        &stored(&[0.0, 100.0, 4094.0, 4095.0]),
        &modality
    ));
    assert_eq!(window.width.to_bits(), 4095.0_f32.to_bits());
    assert_eq!(window.center.to_bits(), 1023.5_f32.to_bits());
}

/// AC1, drawn. LINEAR_EXACT, PS3.3 C.11.2.1.3.2, output 0 to 255, c 1023.5,
/// w 4095, so `c - w/2 = -1024` and `c + w/2 = 3071`:
///
/// - `-1024 <= -1024`, the clamp arm, 0.
/// - `-924`: `((-924 - 1023.5) / 4095 + 0.5) * 255 = (100 / 4095) * 255
///   = 25500 / 4095 = 6.2271062...`
/// - `3070`: `((3070 - 1023.5) / 4095 + 0.5) * 255 = (4094 / 4095) * 255
///   = 254.9377289...`
/// - `3071 > 3071` is false, the else arm: `(2047.5 / 4095 + 0.5) * 255
///   = 255`.
///
/// LINEAR at the same pair, PS3.3 C.11.2.1.2, c' 1023, w' 4094, gives
/// `-924` as `(100 / 4094) * 255 = 6.2286272...` and `3070` exactly 255,
/// because `3070 > 1023 + 2047` is false and `(2047 / 4094 + 0.5) * 255 =
/// 255`. Both rows below reject it.
#[test]
fn ac1_range_window_draws_linear_exact() {
    let modality = require_ok!(rescale(1.0, -1024.0));
    let window = require_ok!(range_window(
        &stored(&[0.0, 100.0, 4094.0, 4095.0]),
        &modality
    ));
    let voi = require_ok!(window.transform(0.0, 255.0));
    assert_eq!(
        voi.window().map(|(_, _, function)| function),
        Some(VoiFunction::LinearExact)
    );
    let draw = |x: f32| voi.apply(Modality(x)).0;
    assert_eq!(draw(-1024.0).to_bits(), 0.0_f32.to_bits());
    assert_close(draw(-924.0), 6.227_106);
    assert_close(draw(3070.0), 254.937_73);
    assert_close(draw(3071.0), 255.0);
}

/// AC1's negative control, read from the standard rather than the code:
/// the same pair under LINEAR is measurably different, so the rows above
/// discriminate the two functions.
#[test]
fn ac1_linear_at_the_same_pair_differs() {
    let linear = require_ok!(VoiTransform::new(
        None,
        &[1023.5],
        &[4095.0],
        0,
        VoiFunction::Linear,
        0.0,
        255.0
    ));
    assert_close(linear.apply(Modality(-924.0)).0, 6.228_627);
    assert_close(linear.apply(Modality(3070.0)).0, 255.0);
}

/// AC2. Stored `[0, 10]`, slope -2, intercept 100, PS3.3 C.11.1: modality
/// `[0 * -2 + 100, 10 * -2 + 100] = [100, 80]`. min 80, max 100, width 20,
/// center 80 + 10 = 90. The incumbent's stored-extreme rescale gives
/// `C = 10 * -2 + 100 = 80`, `L = 0 * -2 + 100 = 100`, width `C - L = -20`
/// and center 90, which is not a window LINEAR_EXACT admits.
#[test]
fn ac2_negative_slope_ranges_over_modality_values() {
    let modality = require_ok!(rescale(-2.0, 100.0));
    let window = require_ok!(range_window(&stored(&[0.0, 10.0]), &modality));
    assert_eq!(
        window,
        RangeWindow {
            center: 90.0,
            width: 20.0
        }
    );
    let voi = require_ok!(window.transform(0.0, 255.0));
    // 80 <= 90 - 10 draws ymin. 100 > 100 is false, else arm, 255.
    assert_eq!(voi.apply(Modality(80.0)).0.to_bits(), 0.0_f32.to_bits());
    assert_close(voi.apply(Modality(100.0)).0, 255.0);
}

/// AC2's refusals: an empty slice, any non-finite modality value, and a
/// constant slice, whose width 0 LINEAR_EXACT refuses (`w > 0`, PS3.3
/// C.11.2.1.3.2).
#[test]
fn ac2_empty_non_finite_and_constant_refuse() {
    let identity = require_ok!(rescale(1.0, 0.0));
    assert_eq!(range_window(&[], &identity), Err(RangeWindowError::Empty));
    assert_eq!(
        range_window(&stored(&[0.0, f32::NAN, 10.0]), &identity),
        Err(RangeWindowError::NonFinite)
    );
    assert_eq!(
        range_window(&stored(&[0.0, 10.0, f32::INFINITY]), &identity),
        Err(RangeWindowError::NonFinite)
    );
    // A finite stored value whose modality value overflows: 3e38 * 2 is
    // past f32::MAX, PS3.3 C.11.1 evaluated in f32.
    let doubling = require_ok!(rescale(2.0, 0.0));
    assert_eq!(
        range_window(&stored(&[0.0, 3.0e38]), &doubling),
        Err(RangeWindowError::NonFinite)
    );
    assert_eq!(
        range_window(&stored(&[7.0, 7.0, 7.0]), &identity),
        Err(RangeWindowError::Constant)
    );
    // Distinct stored values with slope 0 are constant after stage 1.
    let flat = require_ok!(rescale(0.0, 5.0));
    assert_eq!(
        range_window(&stored(&[0.0, 1.0, 2.0]), &flat),
        Err(RangeWindowError::Constant)
    );
}

/// A width past `f32::MAX` is not a window: `-3e38` to `3e38` spans 6e38.
#[test]
fn width_past_f32_range_refuses() {
    let identity = require_ok!(rescale(1.0, 0.0));
    assert_eq!(
        range_window(&stored(&[-3.0e38, 3.0e38]), &identity),
        Err(RangeWindowError::NonFinite)
    );
}

/// The range is over the modality stage's own output, so a Modality LUT
/// Sequence ranges over its table, PS3.3 C.11.1.1.1. Descriptor 4 entries,
/// first mapped 0, 16 bits, data `[0, 100, 200, 300]`: stored `[1, 3]` map
/// to `[100, 300]`, width 200, center 200.
#[test]
fn modality_lut_ranges_over_the_table_output() {
    let lut = require_ok!(ocelli_pixel::LutDescriptor::new(
        4,
        0,
        16,
        vec![0.0, 100.0, 200.0, 300.0]
    ));
    let modality = require_ok!(ModalityTransform::new(Some(lut), None, None));
    let window = require_ok!(range_window(&stored(&[1.0, 3.0]), &modality));
    assert_eq!(
        window,
        RangeWindow {
            center: 200.0,
            width: 200.0
        }
    );
}

/// The centre is the correctly rounded midpoint of the two `f32` extremes,
/// the plan's centre computed in `f64` and narrowed once. 10-bit signed
/// stored `[-467, 501]`, Rescale Slope 3.933984 (`f32` 3.9339840412139893),
/// intercept 0, PS3.3 C.11.1 evaluated in `f32`: the extremes are
/// -1837.1705322265625 (`0xc4e5a575`) and 1970.926025390625
/// (`0x44f65da2`). Their exact midpoint is
/// `(1970.926025390625 - 1837.1705322265625) / 2 = 66.87774658203125`,
/// which is itself an `f32`, `0x4285c168`. Rounding the width first,
/// `fl(3808.0965576171875) = 3808.0966796875`, then adding half of it to the
/// minimum gives 66.8778076171875, `0x4285c170`, 8 ulps away.
///
/// Stored 17 is modality `fl(17 * 3.933984) = 66.87773132324219`. Under
/// LINEAR_EXACT, PS3.3 C.11.2.1.3.2, at the correct centre it draws
/// 127.5 in `f32` and byte 128 under `floor(y + 0.5)`, the display
/// rounding of `ocelli-render`'s `display_index`. At the twice-rounded
/// centre it draws 127.49999 and byte 127.
#[test]
fn centre_is_the_correctly_rounded_midpoint_of_the_extremes() {
    let modality = require_ok!(rescale(3.933_984, 0.0));
    let window = require_ok!(range_window(&stored(&[-467.0, 501.0]), &modality));
    assert_eq!(window.center.to_bits(), 0x4285_c168);
    let voi = require_ok!(window.transform(0.0, 255.0));
    let display = voi.apply(modality.apply(Stored(17.0))).0;
    assert!(display >= 127.5, "was {display}, wanted byte 128");
}

/// The endpoints draw exactly 0.0 and 255.0 for fractional extremes too.
/// Stored `[716, 1020]`, Rescale Slope 2.387495 (`0x4018ccb8`), Rescale
/// Intercept -37.71118, PS3.3 C.11.1 in `f32`: min 1671.7352294921875
/// (`0x44d0f787`), max 2397.53369140625 (`0x4515d88a`). `max - min` is
/// 725.7984619140625. The exact midpoint, 2034.63446044921875, is not an
/// `f32` and rounds to 2034.634521484375. Then `c + w/2` rounds to
/// 2397.53369140625, which is the maximum, so `max > c + w/2` is false and
/// the maximum takes the ramp arm, PS3.3 C.11.2.1.3.2:
/// `((2397.53369140625 - 2034.634521484375) / 725.7984619140625 + 0.5) *
/// 255`, 254.99997 in `f32`, not 255. A narrower window at the same centre
/// sends the maximum to the `x > c + w/2` arm, exactly 255.0, and keeps the
/// minimum at or below `c - w/2`, exactly 0.0.
#[test]
fn fractional_extremes_still_draw_exactly_ymin_and_ymax() {
    let modality = require_ok!(rescale(f32::from_bits(0x4018_ccb8), -37.711_18));
    let window = require_ok!(range_window(&stored(&[716.0, 1020.0]), &modality));
    let min = modality.apply(Stored(716.0)).0;
    let max = modality.apply(Stored(1020.0)).0;
    assert_eq!(min.to_bits(), 0x44d0_f787);
    assert_eq!(max.to_bits(), 0x4515_d88a);
    assert_eq!(window.center.to_bits(), 2_034.634_5_f32.to_bits());
    assert!(window.width > 0.0 && window.width <= max - min);
    let voi = require_ok!(window.transform(0.0, 255.0));
    assert_eq!(voi.apply(Modality(min)).0.to_bits(), 0.0_f32.to_bits());
    assert_eq!(voi.apply(Modality(max)).0.to_bits(), 255.0_f32.to_bits());
}

/// The minimum draws exactly 0.0 when rounding would leave it on the ramp,
/// in a frame whose maximum already draws 255.0. Stored `[7331, 16181]`,
/// Rescale Slope 5.874865 (`0x40bbfee5`), Rescale Intercept 33908.2
/// (`0x47047433`), PS3.3 C.11.1 in `f32`: min 76976.8359375, max
/// 128969.390625, `max - min` 51992.5546875. The exact midpoint
/// 102973.11328125 rounds to 102973.109375, and `c - w/2` rounds to
/// 76976.828125, below the minimum. So `x <= c - w/2` is false and the
/// minimum takes the ramp arm, PS3.3 C.11.2.1.3.2, drawing 0.0000228 and not
/// 0. The maximum takes the ramp arm too and draws exactly 255.0 there, so
/// only the minimum's check sends this frame to the narrowed window.
#[test]
fn a_minimum_left_on_the_ramp_is_brought_to_ymin() {
    let modality = require_ok!(rescale(5.874_865, 33_908.2));
    let window = require_ok!(range_window(&stored(&[7331.0, 16181.0]), &modality));
    let min = modality.apply(Stored(7331.0)).0;
    let max = modality.apply(Stored(16181.0)).0;
    assert_eq!(min.to_bits(), 0x4796_586b);
    assert_eq!(max.to_bits(), 0x47fb_e4b2);
    assert_eq!(window.center.to_bits(), 102_973.11_f32.to_bits());
    let voi = require_ok!(window.transform(0.0, 255.0));
    assert_eq!(voi.apply(Modality(min)).0.to_bits(), 0.0_f32.to_bits());
    assert_eq!(voi.apply(Modality(max)).0.to_bits(), 255.0_f32.to_bits());
}

/// Two adjacent `f32` extremes refuse as Constant, the range window's own
/// rule of a maximum exactly one `f32` above the minimum, so the caller
/// records no window rather than an unchecked one. `0x45000001` is
/// 2048.000244140625 and `0x45000002` is 2048.00048828125, one unit of 2^-12
/// apart. Their exact midpoint 2048.0003662109375 is a tie and rounds to
/// even, `0x45000002`, the maximum. At `c = max`, `c + w/2` for any
/// `w <= 2^-12` rounds back to `c`, so `max > c + w/2` is false and the
/// maximum draws the ramp's middle, 127.5, PS3.3 C.11.2.1.3.2, never 255.
/// The pair `0x45000000` and `0x45000001`, whose midpoint rounds onto the
/// minimum, is constant by the same rule.
#[test]
fn adjacent_extremes_are_constant() {
    let identity = require_ok!(rescale(1.0, 0.0));
    for (low, high) in [(0x4500_0001, 0x4500_0002), (0x4500_0000, 0x4500_0001)] {
        let pair = [Stored(f32::from_bits(low)), Stored(f32::from_bits(high))];
        assert_eq!(
            range_window(&pair, &identity),
            Err(RangeWindowError::Constant)
        );
    }
}

/// Two `f32` units apart is a real range and forms a window, unlike
/// AutoWindow's fewer-than-three-units Constant basis. `0x45000000` is
/// 2048.0 and `0x45000002` is 2048.00048828125. The exact midpoint
/// 2048.000244140625 is the `f32` `0x45000001`, and the width is 2^-11.
/// So `c - w/2 = 2048.0`, the minimum, which takes the `x <= c - w/2` arm
/// and draws 0. `c + w/2` is the maximum, `max > c + w/2` is false, and
/// the ramp arm gives `((2^-12) / 2^-11 + 0.5) * 255 = 255` exactly,
/// PS3.3 C.11.2.1.3.2.
#[test]
fn extremes_two_units_apart_form_a_window() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let min = f32::from_bits(0x4500_0000);
    let max = f32::from_bits(0x4500_0002);
    let window = require_ok!(range_window(&[Stored(min), Stored(max)], &identity));
    assert_eq!(window.center.to_bits(), 0x4500_0001);
    let voi = require_ok!(window.transform(0.0, 255.0));
    assert_eq!(voi.apply(Modality(min)).0.to_bits(), 0.0_f32.to_bits());
    assert_eq!(voi.apply(Modality(max)).0.to_bits(), 255.0_f32.to_bits());
}
