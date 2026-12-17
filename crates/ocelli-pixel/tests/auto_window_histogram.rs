//! The histogram route for [`ocelli_pixel::auto_window`].
//!
//! The histogram route is an exact reordering of the pool's own work, not a
//! second window rule. Every test here compares it with the pool of one,
//! `AutoWindowPool::new(1)`, `add_frame`, `finish`, whose selection is the
//! `select_nth_unstable_by` path: the same error variant, or the same
//! [`ocelli_pixel::AutoWindow`] with every `f32` field compared by `to_bits`
//! and every other field compared exactly. Both routes share the window-check
//! tail, `window_from_selection`, so these tests compare the selection alone;
//! `tests/auto_window.rs` pins the tail's exact bits independently, in
//! `fixture_pet_like_frame_leaves_out_background_zeros` and
//! `the_window_check_draws_an_all_padding_frame_black`. The fast path only
//! runs when every sampled stored value is an exact integer in -65,536
//! through 65,535, so the fractional fixtures also prove the fallback lands on
//! the same answer.

use ocelli_core::Stored;
use ocelli_pixel::{
    AutoWindow, AutoWindowError, AutoWindowPool, LutDescriptor, ModalityTransform, PixelError,
    StoredRange, auto_window,
};

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok());
        let Ok(value) = result else { return };
        value
    }};
}

/// The pool's own route: `select_nth_unstable_by` over the counted values.
fn pool_window(
    stored: &[Stored],
    modality: &ModalityTransform,
    padding: Option<StoredRange>,
) -> Result<AutoWindow, AutoWindowError> {
    let mut pool = AutoWindowPool::new(1)?;
    pool.add_frame(stored, modality, padding)?;
    pool.finish()
}

/// The two outcomes are identical: the same error variant, or windows whose
/// `f32` fields have the same bits and whose counts and basis are equal.
#[track_caller]
fn assert_same(
    got: Result<AutoWindow, AutoWindowError>,
    want: Result<AutoWindow, AutoWindowError>,
) {
    match (got, want) {
        (Ok(got), Ok(want)) => {
            assert_eq!(got.center.to_bits(), want.center.to_bits(), "center");
            assert_eq!(got.width.to_bits(), want.width.to_bits(), "width");
            assert_eq!(got.low.to_bits(), want.low.to_bits(), "low");
            assert_eq!(got.high.to_bits(), want.high.to_bits(), "high");
            assert_eq!(got.counted, want.counted, "counted");
            assert_eq!(got.frames, want.frames, "frames");
            assert_eq!(got.basis, want.basis, "basis");
        }
        (Err(got), Err(want)) => assert_eq!(got, want, "error"),
        (got, want) => assert!(
            got.is_ok() == want.is_ok(),
            "outcome differs: {got:?} vs {want:?}"
        ),
    }
}

#[track_caller]
fn check(stored: &[Stored], modality: &ModalityTransform, padding: Option<StoredRange>) {
    assert_same(
        auto_window(stored, modality, padding),
        pool_window(stored, modality, padding),
    );
}

/// Deterministic splitmix64, the same generator `tests/auto_window.rs` uses,
/// so every run draws the same frames and no dependency is added.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_u16(&mut self) -> u16 {
        u16::try_from(self.next_u64() & 0xffff).unwrap_or(0)
    }
}

/// Uniform over 0 through 65,535.
fn unsigned(rng: &mut SplitMix64) -> Stored {
    Stored(f32::from(rng.next_u16()))
}

/// Uniform over -32,768 through 32,767.
fn signed(rng: &mut SplitMix64) -> Stored {
    let raw = i32::from(rng.next_u16()) - 32_768;
    Stored(f32::from(i16::try_from(raw).unwrap_or(0)))
}

/// One stored zero or negative zero in eight, the rest signed.
fn signed_with_zeros(rng: &mut SplitMix64) -> Stored {
    match rng.next_u64() % 8 {
        0 => Stored(0.0),
        1 => Stored(-0.0),
        _ => signed(rng),
    }
}

fn frame(rng: &mut SplitMix64, len: usize, draw: fn(&mut SplitMix64) -> Stored) -> Vec<Stored> {
    let mut frame = Vec::with_capacity(len);
    for _ in 0..len {
        frame.push(draw(rng));
    }
    frame
}

fn rescale(slope: f32, intercept: f32) -> Result<ModalityTransform, PixelError> {
    ModalityTransform::new(None, Some(slope), Some(intercept))
}

/// A four-entry LUT whose values fall and rise, so the modality stage is not
/// monotone in the stored value. Stored values above the mapped range clamp
/// to the last entry, as `LutDescriptor::lookup` does.
fn non_monotone_lut() -> Result<ModalityTransform, PixelError> {
    let lut = LutDescriptor::new(4, 0, 16, vec![1000.0, 0.0, 2000.0, 500.0])?;
    ModalityTransform::new(Some(lut), None, None)
}

/// Every case the histogram route must agree on, at a size that keeps the
/// unignored suite fast.
#[test]
fn histogram_route_matches_the_pool_on_the_fast_subset() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let ct = require_ok!(rescale(1.0, -1024.0));
    let half = require_ok!(rescale(0.5, 0.0));
    let negative = require_ok!(rescale(-1.5, 100.0));
    let lut = require_ok!(non_monotone_lut());

    let mut rng = SplitMix64::new(0x5eed_0001);

    let signed_frame = frame(&mut rng, 512 * 512, signed);
    check(&signed_frame, &ct, None);
    check(&signed_frame, &half, None);
    check(&signed_frame, &negative, None);
    check(&signed_frame, &lut, None);
    check(&signed_frame, &identity, None);

    let unsigned_frame = frame(&mut rng, 512 * 512, unsigned);
    check(&unsigned_frame, &ct, None);
    check(&unsigned_frame, &identity, None);
    check(&unsigned_frame, &half, None);
    check(&unsigned_frame, &negative, None);
    check(&unsigned_frame, &lut, None);

    // Many stored zeros and negative zeros, with and without padding.
    let zeros = frame(&mut rng, 4096, signed_with_zeros);
    check(&zeros, &ct, None);
    check(&zeros, &identity, None);
    check(
        &zeros,
        &ct,
        Some(StoredRange {
            low: Stored(-200.0),
            high: Stored(-100.0),
        }),
    );

    // Padding in declared order and reversed.
    check(
        &signed_frame,
        &ct,
        Some(StoredRange {
            low: Stored(-1024.0),
            high: Stored(-1000.0),
        }),
    );
    check(
        &signed_frame,
        &ct,
        Some(StoredRange {
            low: Stored(1000.0),
            high: Stored(-1000.0),
        }),
    );

    // Every sample left out: the Background basis.
    let all_zero = vec![Stored(0.0); 64];
    check(&all_zero, &ct, None);
    let all_padding = vec![Stored(7.0); 64];
    check(
        &all_padding,
        &ct,
        Some(StoredRange {
            low: Stored(7.0),
            high: Stored(7.0),
        }),
    );

    // Constant and two-valued frames.
    let constant = vec![Stored(42.0); 100];
    check(&constant, &identity, None);
    check(&constant, &ct, None);
    let mut two = Vec::with_capacity(100);
    for index in 0..100_usize {
        two.push(if index.is_multiple_of(2) {
            Stored(10.0)
        } else {
            Stored(20.0)
        });
    }
    check(&two, &identity, None);
    check(&two, &ct, None);

    // A fractional stored value takes the fallback, and still matches.
    check(&[Stored(1.5), Stored(2.5), Stored(100.0)], &identity, None);
    let mut fractional = frame(&mut rng, 1024, unsigned);
    fractional.push(Stored(0.5));
    check(&fractional, &ct, None);

    // Values outside -65,536 through 65,535 and non-finite stored values
    // take the fallback too. The pool refuses the non-finite ones with the
    // same variant the histogram route would.
    check(
        &[Stored(70_000.0), Stored(-70_000.0), Stored(1.0)],
        &identity,
        None,
    );
    check(&[Stored(f32::NAN), Stored(1.0)], &identity, None);
    check(&[Stored(f32::INFINITY), Stored(1.0)], &identity, None);

    // The nearest-rank edges: one sample, and 99, 100 and 101 samples, where
    // the 1st rank moves from 1 to 2 between 100 and 101.
    let one = vec![Stored(7.0)];
    check(&one, &identity, None);
    for count in [99_usize, 100, 101] {
        let mut edge = Vec::with_capacity(count);
        for value in 1..=count {
            edge.push(Stored(f32::from(u16::try_from(value).unwrap_or(0))));
        }
        check(&edge, &identity, None);
        check(&edge, &ct, None);
    }

    // A non-finite modality value, counted and left out. `add_counted`
    // checks finiteness before the exclusion test, so both are refused.
    let overflow = require_ok!(rescale(3.0e38, 0.0));
    check(&[Stored(2.0), Stored(3.0)], &overflow, None);
    check(
        &[Stored(5.0)],
        &overflow,
        Some(StoredRange {
            low: Stored(5.0),
            high: Stored(5.0),
        }),
    );

    // An empty frame.
    check(&[], &identity, None);
}

/// The stride above one, at the lengths where `len.div_ceil(2^20)` moves
/// from 1 to 2, from 2 to 3 and from 3 to 4. Every odd index holds a 60,000
/// outlier and every even index a 1,000 baseline, so a route that sampled
/// with the wrong stride would count a different set. Each frame is checked
/// with no padding and with a padding range over the baseline, where the
/// strided samples are either all counted or all left out.
#[test]
fn histogram_route_matches_the_pool_on_strided_frames() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let padding = Some(StoredRange {
        low: Stored(900.0),
        high: Stored(1_100.0),
    });
    let lengths: [usize; 6] = [
        1 << 20,
        (1 << 20) + 1,
        1 << 21,
        (1 << 21) + 1,
        3 << 20,
        (3 << 20) + 7,
    ];
    for len in lengths {
        let mut frame = Vec::with_capacity(len);
        for index in 0..len {
            frame.push(if index % 2 == 1 {
                Stored(60_000.0)
            } else {
                Stored(1_000.0)
            });
        }
        check(&frame, &identity, None);
        check(&frame, &identity, padding);
    }
}

/// The `left_out_max` tie between positive and negative zero, which the
/// pool's `>=` keeps as the first-seen value. Slope 0.0 with intercept -0.0
/// maps positive stored values to +0.0 and negative ones to -0.0, and the
/// padding range leaves both out, so the Background window's `low` is the
/// first-seen zero and its bits depend on sample order. Both orders are
/// checked against the pool, and the two low bits are asserted to differ, so
/// a route that kept the last-seen value instead would fail here.
#[test]
fn histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie() {
    let slope_zero = require_ok!(rescale(0.0, -0.0));
    let padding = Some(StoredRange {
        low: Stored(-5.0),
        high: Stored(5.0),
    });
    let positive_first = [Stored(5.0), Stored(-5.0)];
    let negative_first = [Stored(-5.0), Stored(5.0)];
    check(&positive_first, &slope_zero, padding);
    check(&negative_first, &slope_zero, padding);

    let positive_window = require_ok!(pool_window(&positive_first, &slope_zero, padding));
    let negative_window = require_ok!(pool_window(&negative_first, &slope_zero, padding));
    assert_eq!(positive_window.low.to_bits(), 0.0_f32.to_bits());
    assert_eq!(negative_window.low.to_bits(), (-0.0_f32).to_bits());
    assert_ne!(
        positive_window.low.to_bits(),
        negative_window.low.to_bits(),
        "the first-seen zero must decide the tie"
    );
}

/// A frame whose every stored value is left out by padding, with every
/// histogram value present: -65,536 through 65,535 and negative zero, the
/// 131,073 distinct stored values the route can hold. The dedup bitmap is
/// filled, and the Background window is built from the largest left-out
/// modality value, 65,535.
#[test]
fn histogram_route_matches_the_pool_on_a_whole_histogram_all_left_out() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let mut frame = Vec::with_capacity(131_073);
    for value in 0..=65_535_u16 {
        frame.push(Stored(f32::from(value)));
    }
    frame.push(Stored(-65_536.0));
    for value in 1..=65_535_u16 {
        frame.push(Stored(-f32::from(value)));
    }
    frame.push(Stored(-0.0));
    let padding = Some(StoredRange {
        low: Stored(-65_536.0),
        high: Stored(65_535.0),
    });
    check(&frame, &identity, padding);

    let want = require_ok!(pool_window(&frame, &identity, padding));
    assert_eq!(want.counted, 0);
    assert_eq!(want.low.to_bits(), 65_535.0_f32.to_bits());
}

/// The stored-zero rule includes negative zero, whose bits differ from
/// positive zero. A frame of 50 negative zeros and 1 through 50 leaves the
/// zeros out: the pool counts 50 values, not 100, and its 1st percentile is
/// 1.0 rather than 0.0. A histogram route that tested only positive zero
/// would count them and select 0.0.
#[test]
fn negative_zero_is_left_out_by_the_histogram_route() {
    let identity = require_ok!(rescale(1.0, 0.0));
    let mut frame = vec![Stored(-0.0); 50];
    for value in 1..=50_usize {
        frame.push(Stored(f32::from(u16::try_from(value).unwrap_or(0))));
    }
    check(&frame, &identity, None);

    let want = pool_window(&frame, &identity, None);
    assert!(want.is_ok());
    let Ok(want) = want else { return };
    assert_eq!(want.counted, 50);
    assert_eq!(want.low.to_bits(), 1.0_f32.to_bits());
}

/// 2,000 random 512 by 512 frames over the signed and unsigned ranges, the
/// CT rescale, half slope, a negative slope, the non-monotone LUT, zeros and
/// negative zeros, and padding. The pool path runs on every one, so the
/// ignored test is the long differential run rather than a second oracle.
#[test]
#[ignore = "long: 2,000 random 512 by 512 frames against the pool path"]
fn histogram_route_matches_the_pool_on_two_thousand_random_frames() {
    let ct = require_ok!(rescale(1.0, -1024.0));
    let identity = require_ok!(rescale(1.0, 0.0));
    let half = require_ok!(rescale(0.5, 0.0));
    let negative = require_ok!(rescale(-1.5, 100.0));
    let lut = require_ok!(non_monotone_lut());
    let mut rng = SplitMix64::new(0x5eed_2000);

    for iteration in 0..2_000_usize {
        let draw: fn(&mut SplitMix64) -> Stored = match iteration % 6 {
            0 | 1 => signed,
            2 | 3 => unsigned,
            4 => signed_with_zeros,
            _ => unsigned,
        };
        let modality = match iteration % 5 {
            0 => &ct,
            1 => &identity,
            2 => &half,
            3 => &negative,
            _ => &lut,
        };
        let padding = match iteration % 7 {
            0 => Some(StoredRange {
                low: Stored(-1024.0),
                high: Stored(-1000.0),
            }),
            1 => Some(StoredRange {
                low: Stored(0.0),
                high: Stored(0.0),
            }),
            _ => None,
        };
        let slice = frame(&mut rng, 512 * 512, draw);
        check(&slice, modality, padding);
    }
}
