//! AC5 of the F-242 plan: IDCT accuracy, Rec. ITU-T H.262 (02/2000) 7.5 and
//! Annex A, printed pp. 119 to 120.
//!
//! The numbered requirements below are H.262 (02/2000) Annex A's. The
//! in-force H.262 (02/2012) edition replaced that Annex A by a requirement
//! of conformance to ISO/IEC 23002-1 and its Annexes A and B, a
//! payment-only ISO standard nobody on the project has read, so conformance
//! to ISO/IEC 23002-1 is open evidence and these tests stand as the 02/2000
//! accuracy evidence.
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
use std::f64::consts::{FRAC_1_SQRT_2, PI};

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

/// H.262 (02/2000) Annex A requirement 4, printed p. 120. The set F is
/// the 4096 blocks Bi with Bi[0][0] = i - 2048, Bi[7][7] = 1 when
/// Bi[0][0] is even and 0 when it is odd, and every other coefficient 0.
/// For each block the output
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

/// H.262 (02/2000) Annex A requirement 3, printed p. 119, the bounded-input
/// rule. It applies when every value of f'(x, y) lies in -384 to 383:
/// f'[x, y] above 256 must come out as 255, f' below -257 as -256, and for
/// f' inside -257 to 256 the absolute difference between f[y][x] and
/// f''(x, y) shall not exceed 2. The DC-only inputs here are raw
/// transform-helper inputs, so the outer arms are reachable, which no
/// decoder-domain block reaches.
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

/// H.262 (02/2000) Annex A requirement 1 over the groundwork's whole
/// fixture set: every output value of every block tested here lies in
/// -256 to 255. The ranges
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

// IEEE Std 1180-1990, which H.262 (02/2000) Annex A requirement 2
// incorporates by name. The statistics are those of H.262 (02/2000) Annex
// A, the IEEE 1180 accuracy test, and AC5 is met against that edition. The
// in-force 02/2012 edition keeps the IDCT definition and replaces Annex A's
// requirements by a reference to ISO/IEC 23002-1 and its Annexes A and B,
// which is a payment-only standard nobody on the project has read, so
// conformance to ISO/IEC 23002-1 is open evidence for that reason, never a
// pass. The requirement text recorded in `docs/lld/codecs.md` says a
// decoder's output "shall conform to IEEE Std 1180-1990", so the statistics
// below are IEEE 1180's own conformance test, not a local invention: peak
// error, peak mean square error, overall mean square error, peak mean error
// and overall mean error, each over pseudo-random input data sets of 10,000
// blocks for the ranges (L, H) of (-256, 255), (-5, 5) and (-300, 300),
// plus the all-zero input case. The limits are IEEE 1180's: peak error at
// most 1, peak mean square error at most 0.06, overall mean square error at
// most 0.02, peak mean error at most 0.015 and overall mean error at most
// 0.0015.
//
// The procedure follows the standard's own: pseudo-random integers uniform
// over each range, arranged 8 per row into 8x8 blocks, carried through a
// separable orthogonal FDCT in double precision, rounded to integers and
// clipped to the reconstructed-coefficient range of H.262 7.4.3, then handed
// to the IDCT under test and to a double-precision reference IDCT whose
// rounded outputs are clipped to requirement 1's -256 through 255. Each of
// the three ranges runs twice, once with the generated values and once with
// their negated form, the six-pass shape the classic public-domain harness
// of the standard (Thomas G. Lane's ieeetest.c, which records the generator
// below as IEEE 1180's own) uses to complete the test.

/// IEEE 1180's pseudo-random generator: `x(n) = x(n-1) * 1103515245 + 12345`
/// over 32-bit wrapping arithmetic, seeded at 1, taking the bits under the
/// mask `0x7ffffffe` and dividing by `2^31 - 1` to get one uniform sample in
/// [0, 1), then scaling by the range width and truncating. One call returns
/// one integer uniform over `-low_magnitude` through `high`.
struct Ieee1180Generator {
    state: u32,
}

impl Ieee1180Generator {
    fn new() -> Self {
        Self { state: 1 }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn next_pixel(&mut self, low_magnitude: i32, high: i32) -> i32 {
        self.state = self.state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let taken = self.state & 0x7fff_fffe;
        let sample = f64::from(taken) / 2_147_483_647.0;
        // The product lies in 0 to width - 1, width being at most 601, so the
        // truncating cast is the standard's own integer draw.
        (sample * f64::from(low_magnitude + high + 1)) as i32 - low_magnitude
    }
}

/// The IEEE 1180 reference kernel, `coslu[a][b] = C(b) / 2 * cos((2a + 1) b
/// pi / 16)` with `C` of 1/sqrt(2) at index 0, shared by the reference FDCT
/// and IDCT. Flat, `coslu[a * 8 + b]`.
fn reference_kernel() -> [f64; 64] {
    let mut kernel = [0.0f64; 64];
    for a in 0..8usize {
        for b in 0..8usize {
            let scale = if b == 0 { FRAC_1_SQRT_2 } else { 1.0 };
            let product = u32::try_from((2 * a + 1) * b).unwrap_or_default();
            if let Some(slot) = kernel.get_mut(a * 8 + b) {
                *slot = scale * 0.5 * (f64::from(product) * PI / 16.0).cos();
            }
        }
    }
    kernel
}

/// Rounds like Annex A's `round()`, then clamps to `low` through `high`, the
/// range a caller names. The truncating cast is reached only in the last arm,
/// with a rounded value inside that range.
#[allow(clippy::cast_possible_truncation)]
fn clip(value: f64, low: i32, high: i32) -> i32 {
    let rounded = value.round();
    if rounded < f64::from(low) {
        low
    } else if rounded > f64::from(high) {
        high
    } else {
        rounded as i32
    }
}

/// One coefficient of a block at `[row * 8 + column]`, bounds checked, the
/// same read-back the implementation under test uses.
fn at(block: &[i32; 64], row: usize, column: usize) -> f64 {
    f64::from(block.get(row * 8 + column).copied().unwrap_or(0))
}

/// One kernel value at `[row * 8 + frequency]`, bounds checked.
fn kernel_at(kernel: &[f64; 64], row: usize, frequency: usize) -> f64 {
    kernel.get(row * 8 + frequency).copied().unwrap_or(0.0)
}

/// The reference FDCT of IEEE 1180's procedure, in double precision, each
/// coefficient rounded and clipped to H.262 7.4.3's reconstructed-coefficient
/// range of -2048 through 2047 by `clip`.
fn reference_fdct(pixels: &[i32; 64], kernel: &[f64; 64]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for v in 0..8usize {
        for u in 0..8usize {
            let mut sum = 0.0;
            for y in 0..8usize {
                let mut inner = 0.0;
                for x in 0..8usize {
                    inner += at(pixels, y, x) * kernel_at(kernel, x, u);
                }
                sum += kernel_at(kernel, y, v) * inner;
            }
            if let Some(slot) = out.get_mut(v * 8 + u) {
                *slot = clip(sum, -2048, 2047);
            }
        }
    }
    out
}

/// The double-precision reference IDCT of IEEE 1180's procedure, each output
/// rounded to Annex A's nearest integer and clipped to requirement 1's -256
/// through 255 by `clip`. The file's `saturate` is not used here: it expects
/// a value already rounded, and the reference sum is not.
fn reference_idct(coefs: &[i32; 64], kernel: &[f64; 64]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for y in 0..8usize {
        for x in 0..8usize {
            let mut sum = 0.0;
            for v in 0..8usize {
                let mut inner = 0.0;
                for u in 0..8usize {
                    inner += at(coefs, v, u) * kernel_at(kernel, x, u);
                }
                sum += kernel_at(kernel, y, v) * inner;
            }
            if let Some(slot) = out.get_mut(y * 8 + x) {
                *slot = clip(sum, -256, 255);
            }
        }
    }
    out
}

/// One IEEE 1180 condition: `low_magnitude` and `high` name the range and
/// `sign` carries the negated pass. Over 10,000 blocks the five statistics
/// accumulate exactly as the standard defines them, per pixel site across
/// blocks for the peak and per-site means, across every site for the overall
/// means. Every accumulator holds integer values summed in `f64`, each exact
/// because no sum reaches 2 to the 53rd, so no cast loses precision.
/// Returns `(ppe, pmse, omse, pme, ome)`.
fn run_ieee_1180_condition(
    low_magnitude: i32,
    high: i32,
    sign: i32,
    kernel: &[f64; 64],
) -> (f64, f64, f64, f64, f64) {
    const BLOCKS: i32 = 10_000;
    let mut generator = Ieee1180Generator::new();
    let mut sum_errors = [0.0f64; 64];
    let mut sum_squared_errors = [0.0f64; 64];
    let mut peak_errors = [0i32; 64];
    for _ in 0..BLOCKS {
        let mut pixels = [0i32; 64];
        for slot in &mut pixels {
            *slot = generator.next_pixel(low_magnitude, high) * sign;
        }
        let coefs = reference_fdct(&pixels, kernel);
        let wanted = reference_idct(&coefs, kernel);
        let got = idct(&coefs);
        for (site, (got_value, wanted_value)) in got.iter().zip(wanted.iter()).enumerate() {
            let error = got_value - wanted_value;
            if let Some(slot) = peak_errors.get_mut(site) {
                *slot = (*slot).max(error.abs());
            }
            if let Some(slot) = sum_errors.get_mut(site) {
                *slot += f64::from(error);
            }
            if let Some(slot) = sum_squared_errors.get_mut(site) {
                *slot += f64::from(error) * f64::from(error);
            }
        }
    }
    let blocks = f64::from(BLOCKS);
    let mut ppe = 0.0f64;
    let mut pmse = 0.0f64;
    let mut omse = 0.0f64;
    let mut pme = 0.0f64;
    let mut ome = 0.0f64;
    for site in 0..64usize {
        let peak = f64::from(peak_errors.get(site).copied().unwrap_or(0));
        let squared = sum_squared_errors.get(site).copied().unwrap_or(0.0);
        let summed = sum_errors.get(site).copied().unwrap_or(0.0);
        ppe = ppe.max(peak);
        let site_mse = squared / blocks;
        omse += site_mse;
        pmse = pmse.max(site_mse);
        let site_mean = summed / blocks;
        ome += site_mean;
        pme = pme.max(site_mean.abs());
    }
    // omse and ome average the per-site means over the 64 sites, the
    // per-site means already being divided by the block count.
    omse /= 64.0;
    ome /= 64.0;
    (ppe, pmse, omse, pme, ome)
}

/// H.262 (02/2000) Annex A requirement 2, the IEEE Std 1180-1990
/// conformance test. The six conditions are the three pseudo-random ranges
/// of 10,000 blocks each and
/// their negated forms. Every measured value is printed beside its limit and
/// asserted against it, each limit bounding an absolute value as the
/// standard bounds them, and the all-zero input case runs once, one input
/// for every condition.
#[test]
fn the_ieee_1180_statistics_meet_their_limits() {
    let kernel = reference_kernel();
    for (low_magnitude, high, sign) in [
        (256, 255, 1),
        (5, 5, 1),
        (300, 300, 1),
        (256, 255, -1),
        (5, 5, -1),
        (300, 300, -1),
    ] {
        let (ppe, pmse, omse, pme, ome) =
            run_ieee_1180_condition(low_magnitude, high, sign, &kernel);
        println!(
            "IEEE 1180, generator range {} to {high} with sign {sign}: \
             peak error {ppe} (limit 1), peak mean square error {pmse:.6} \
             (limit 0.06), overall mean square error {omse:.6} (limit 0.02), \
             peak mean error {pme:.6} (limit 0.015), overall mean error \
             {ome:.6} (limit 0.0015)",
            -low_magnitude
        );
        assert!(ppe <= 1.0, "peak error {ppe} over the limit 1");
        assert!(pmse <= 0.06, "peak mean square error {pmse} over 0.06");
        assert!(omse <= 0.02, "overall mean square error {omse} over 0.02");
        assert!(pme <= 0.015, "peak mean error {pme} over 0.015");
        assert!(ome.abs() <= 0.0015, "overall mean error {ome} over 0.0015");
    }
    // The all-zero input case, run once: the input is the same in every
    // condition, so repeating it per condition would prove nothing the
    // first run did not.
    let out = idct(&[0i32; 64]);
    assert!(
        out.iter().all(|value| *value == 0),
        "the all-zero input case: {out:?}"
    );
}
