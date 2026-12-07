//! Exact orientation of finite patient coordinates in a projected plane.

use std::cmp::Ordering;

const ACCUMULATOR_WORDS: usize = 66;
pub(super) const WORKSPACE_BYTES: usize = size_of::<[[u64; ACCUMULATOR_WORDS]; 2]>();

/// A positive result puts `c` to the left of the directed line `a` to `b`.
pub(super) fn orientation(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Ordering {
    let [ax, ay] = a;
    let [bx, by] = b;
    let [cx, cy] = c;
    let [ux, uy, vx, vy] = [ax - cx, ay - cy, bx - cx, by - cy];
    let left = ux * vy;
    let right = uy * vx;
    let determinant = left - right;
    // Each normal subtraction and multiplication has at most one rounding.
    // Fall back for uncertain sign, underflow, or any overflowing term.
    if [ux, uy, vx, vy, left, right, determinant]
        .into_iter()
        .all(f64::is_normal)
        && determinant.abs() > (left.abs() + right.abs()) * (8.0 * f64::EPSILON)
    {
        return determinant.total_cmp(&0.0);
    }

    let mut positive = [0_u64; ACCUMULATOR_WORDS];
    let mut negative = [0_u64; ACCUMULATOR_WORDS];
    for (x, y, subtract) in [
        (ax, by, false),
        (bx, cy, false),
        (cx, ay, false),
        (ay, bx, true),
        (by, cx, true),
        (cy, ax, true),
    ] {
        let x = Binary64::from(x);
        let y = Binary64::from(y);
        let product = u128::from(x.significand) * u128::from(y.significand);
        if product == 0 {
            continue;
        }
        let magnitude = if x.negative ^ y.negative ^ subtract {
            &mut negative
        } else {
            &mut positive
        };
        add_product(magnitude, product, x.shift + y.shift);
    }
    positive.iter().rev().cmp(negative.iter().rev())
}

struct Binary64 {
    significand: u64,
    shift: u64,
    negative: bool,
}

impl From<f64> for Binary64 {
    fn from(value: f64) -> Self {
        let bits = value.to_bits();
        let exponent = (bits >> 52) & 0x7ff;
        let fraction = bits & ((1 << 52) - 1);
        Self {
            significand: fraction | (u64::from(exponent != 0) << 52),
            shift: exponent.saturating_sub(1),
            negative: bits >> 63 != 0,
        }
    }
}

// Scale each product by 2^2148. The largest product of finite binary64
// values is below 2^2048 before scaling. Six summands need at most 4,199
// bits, which fit in 66 words. The accumulator never allocates.
fn add_product(sum: &mut [u64; ACCUMULATOR_WORDS], product: u128, shift: u64) {
    let word = usize::try_from(shift / 64).unwrap_or_default();
    let bits = u32::try_from(shift % 64).unwrap_or_default();
    let low = u64::try_from(product & u128::from(u64::MAX)).unwrap_or_default();
    let high = u64::try_from(product >> 64).unwrap_or_default();
    for (index, chunk) in [(word, low), (word + 1, high)] {
        add_word(sum, index, chunk << bits);
        if bits != 0 {
            add_word(sum, index + 1, chunk >> (64 - bits));
        }
    }
}

fn add_word(sum: &mut [u64; ACCUMULATOR_WORDS], index: usize, mut addend: u64) {
    for word in sum.iter_mut().skip(index) {
        if addend == 0 {
            return;
        }
        let (value, carry) = word.overflowing_add(addend);
        *word = value;
        addend = u64::from(carry);
    }
    debug_assert_eq!(addend, 0);
}

#[cfg(test)]
mod tests {
    use super::{Ordering, orientation};

    #[test]
    fn exact_orientation_resolves_rounded_underflow_and_overflow() {
        let tiny = f64::from_bits(1);
        let huge = f64::MAX;
        for (a, b, c, expected) in [
            ([0.0, 0.0], [tiny, 0.0], [0.0, tiny], Ordering::Greater),
            ([-huge, 0.0], [huge, 0.0], [0.0, huge], Ordering::Greater),
            ([0.0, 0.0], [huge, huge], [tiny, tiny], Ordering::Equal),
            (
                [0.0, 0.0],
                [1.0, 1.0 + f64::EPSILON],
                [1.0 + f64::EPSILON, 1.0 + 2.0 * f64::EPSILON],
                Ordering::Less,
            ),
        ] {
            assert_eq!(orientation(a, b, c), expected);
            assert_eq!(orientation(b, a, c), expected.reverse());
        }
    }
}
