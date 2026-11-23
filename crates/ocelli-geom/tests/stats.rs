//! Hand-computed fixtures for the local rules in `.claude/plans/F-075-design.md`.
//!
//! Samples 1 and 3 have mean 2. The population variance is
//! `(1 + 1) / 2 = 1`, so the standard deviation is 1. Dividing by `n - 1`
//! would be `sqrt(2)` and this test would fail.
//!
//! Samples 0, 0.5 and 1 in two bins have width 0.5. The value 0.5 sits on
//! the interior edge and belongs to the higher bin, so the counts are 1 and 2.
//!
//! SUV with elapsed 0 is `2 * 70 * 1000 / 1000 = 140`. One half-life later
//! the decayed dose is half, so the result is 280. The formula is the plan,
//! which follows the project skill. It is not a PS3.3 equation.

use ocelli_geom::{GeomError, SuvError, SuvInputs, histogram, roi_statistics, suv_bw};

fn bits(value: f64) -> u64 {
    value.to_bits()
}

fn roi<I>(samples: I, area: f64) -> ocelli_geom::RoiStats
where
    I: IntoIterator,
    I::Item: core::borrow::Borrow<f64>,
    I: Clone,
{
    let result = roi_statistics(samples, area);
    assert!(result.is_ok());
    let Ok(stats) = result else {
        unreachable!("asserted immediately above")
    };
    stats
}

fn bins(samples: &[f64], counts: &mut [u32]) -> ocelli_geom::Histogram {
    let result = histogram(samples, counts);
    assert!(result.is_ok());
    let Ok(histogram) = result else {
        unreachable!("asserted immediately above")
    };
    histogram
}

fn pet(elapsed: f64, units_bqml: bool, weight: f64) -> SuvInputs {
    SuvInputs {
        stored: 2.0,
        slope: 1.0,
        intercept: 0.0,
        patient_weight_kg: weight,
        total_dose_bq: 1000.0,
        half_life_seconds: 100.0,
        elapsed_seconds: elapsed,
        units_bqml,
    }
}

#[test]
fn two_samples_have_population_sd_one() {
    let stats = roi(&[1.0, 3.0], 4.0);
    assert_eq!(stats.count, 2);
    assert_eq!(bits(stats.mean), bits(2.0));
    assert_eq!(bits(stats.sd), bits(1.0));
    assert_eq!(bits(stats.min), bits(1.0));
    assert_eq!(bits(stats.max), bits(3.0));
    assert_eq!(bits(stats.area), bits(4.0));
}

#[test]
fn an_empty_region_is_degenerate() {
    assert_eq!(roi_statistics(&[], 4.0), Err(GeomError::Degenerate));
    assert_eq!(roi_statistics(&[1.0], f64::NAN), Err(GeomError::Frame));
    assert_eq!(roi_statistics(&[f64::NAN], 4.0), Err(GeomError::Frame));
}

#[test]
fn one_sample_has_sd_zero() {
    let stats = roi(&[5.0], 1.0);
    assert_eq!(stats.count, 1);
    assert_eq!(bits(stats.mean), bits(5.0));
    assert_eq!(bits(stats.sd), bits(0.0));
    assert_eq!(bits(stats.min), bits(5.0));
    assert_eq!(bits(stats.max), bits(5.0));
}

/// The approved query data path's shape at this provider seam: borrowed
/// immutable interleaved RGB `f32` samples plus a borrowed immutable
/// membership mask, streamed one promoted `f64` sample at a time. The mask
/// is a bool slice standing in for the plan's membership bitset. A clone
/// owns only its cursor and borrows the same immutable buffers, so a fresh
/// clone replays the same ordered values and reading never writes the
/// buffers or advances any decoder or traversal state. Nothing is ever
/// collected into a `Vec`, per channel or otherwise.
#[derive(Clone)]
struct ChannelSamples<'a> {
    rgb: &'a [f32],
    selected: &'a [bool],
    channel: usize,
    cell: usize,
}

impl<'a> ChannelSamples<'a> {
    fn new(rgb: &'a [f32], selected: &'a [bool], channel: usize) -> Self {
        Self {
            rgb,
            selected,
            channel,
            cell: 0,
        }
    }
}

impl Iterator for ChannelSamples<'_> {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        loop {
            let cell = self.cell;
            self.cell = cell.checked_add(1)?;
            if !self.selected.get(cell).copied()? {
                continue;
            }
            let offset = cell.checked_mul(3)?.checked_add(self.channel)?;
            return Some(f64::from(self.rgb.get(offset).copied()?));
        }
    }
}

/// The oracle's 3x2 row-major RGB grid, three `f32` samples per cell. Only
/// the first two cells of row 0 are selected and all three channels share
/// that membership. Values are chosen to survive the `f32` storage exactly.
const GRID_RGB: [f32; 18] = [
    10.0, 20.0, 300.0, // cell (0,0), selected
    20.0, 40.0, -3.5, // cell (1,0), selected
    30.0, 60.0, 9.0, // cell (2,0)
    40.0, 80.0, 12.0, // cell (0,1)
    50.0, 100.0, 15.0, // cell (1,1)
    60.0, 120.0, 18.0, // cell (2,1)
];

const SELECTED: [bool; 6] = [true, true, false, false, false, false];

#[test]
fn the_rgb_channel_iterator_matches_the_hand_oracle() {
    // Hand-derived oracle `/private/tmp/S48-F241-readout-statistics-oracle.json`:
    // cells (0,0) and (1,0) of the 3x2 grid, rectangle area 2 px^2. R is 10
    // and 20, so the mean is 15 and the population sd is 5. G is 20 and 40,
    // mean 30, sd 10. B is 300 and -3.5, mean 593/4 = 148.25 and
    // sd 607/4 = 151.75. Every value is asserted against the independent
    // literal, never against the dense path's own result.
    let expected = [
        (0_usize, 15.0, 5.0, 10.0, 20.0),
        (1, 30.0, 10.0, 20.0, 40.0),
        (2, 148.25, 151.75, -3.5, 300.0),
    ];
    for (channel, mean, sd, min, max) in expected {
        let stats = roi(ChannelSamples::new(&GRID_RGB, &SELECTED, channel), 2.0);
        assert_eq!(stats.count, 2);
        assert_eq!(bits(stats.mean), bits(mean));
        assert_eq!(bits(stats.sd), bits(sd));
        assert_eq!(bits(stats.min), bits(min));
        assert_eq!(bits(stats.max), bits(max));
        assert_eq!(bits(stats.area), bits(2.0));
    }
    // The existing borrowed dense f64 path reaches the same hand-computed
    // R literals through the one shared implementation.
    let dense = roi(&[10.0, 20.0], 2.0);
    assert_eq!(dense.count, 2);
    assert_eq!(bits(dense.mean), bits(15.0));
    assert_eq!(bits(dense.sd), bits(5.0));
    assert_eq!(bits(dense.min), bits(10.0));
    assert_eq!(bits(dense.max), bits(20.0));
    // Dense order: this reversed pair establishes exactly these two
    // literals, both orders reaching the same hand-computed values for
    // this pair. It is not a claim of general floating-point order
    // independence.
    let reversed = roi(&[20.0, 10.0], 2.0);
    assert_eq!(bits(reversed.mean), bits(15.0));
    assert_eq!(bits(reversed.sd), bits(5.0));
}

#[test]
fn a_channel_iterator_clone_replays_the_same_sequence() {
    // A fresh clone recomputes the identical literal stats from the same
    // borrowed buffers. Consuming a clone does not disturb the original and
    // neither clone reads mutable state: the sequence is the buffers.
    let stats = roi(ChannelSamples::new(&GRID_RGB, &SELECTED, 2), 2.0);
    let replay = roi(ChannelSamples::new(&GRID_RGB, &SELECTED, 2).clone(), 2.0);
    assert_eq!(bits(stats.mean), bits(replay.mean));
    assert_eq!(bits(stats.sd), bits(replay.sd));
    assert_eq!(bits(stats.min), bits(replay.min));
    assert_eq!(bits(stats.max), bits(replay.max));

    let mut iter = ChannelSamples::new(&GRID_RGB, &SELECTED, 0);
    assert_eq!(iter.next(), Some(f64::from(10.0_f32)));
    let rest = iter.clone();
    // One selected cell remains on each side, counted without a Vec. The
    // clone continues the same immutable sequence, it does not restart it
    // or close over anything the original could advance.
    assert_eq!(rest.count(), 1);
    assert_eq!(iter.count(), 1);
}

#[test]
fn a_channel_iterator_refuses_like_the_dense_path() {
    // A promoted NaN sample is Frame. An empty selection is Degenerate, and
    // the empty check still precedes the area check, as it does dense.
    let mut grid = GRID_RGB;
    grid[2] = f32::NAN;
    let stats = roi_statistics(ChannelSamples::new(&grid, &SELECTED, 2), 2.0);
    assert_eq!(stats, Err(GeomError::Frame));
    let none = [false; 6];
    assert_eq!(
        roi_statistics(ChannelSamples::new(&GRID_RGB, &none, 0), f64::NAN),
        Err(GeomError::Degenerate)
    );
}

#[test]
fn the_two_signs_of_zero_are_distinct_extrema() {
    // total_cmp keeps -0.0 below 0.0 in the extrema, while their mean is
    // the positive zero that the addition produces.
    let stats = roi(&[-0.0, 0.0], 1.0);
    assert_eq!(bits(stats.min), bits(-0.0));
    assert_eq!(bits(stats.max), bits(0.0));
    assert_eq!(bits(stats.mean), bits(0.0));
    assert_eq!(bits(stats.sd), bits(0.0));
    // One negative zero keeps the first-sample initialisation: the sum
    // starts from that sample, so the mean is -0.0, not a folded +0.0.
    let single = roi(&[-0.0], 1.0);
    assert_eq!(bits(single.mean), bits(-0.0));
    assert_eq!(bits(single.min), bits(-0.0));
    assert_eq!(bits(single.max), bits(-0.0));
    assert_eq!(bits(single.sd), bits(0.0));
    // The same signs survive the f32 view: -0.0f32 promotes to -0.0f64.
    let zeros = [-0.0_f32, 0.0, 0.0, 0.0, 0.0, 0.0];
    let promoted = roi(ChannelSamples::new(&zeros, &SELECTED, 0), 1.0);
    assert_eq!(bits(promoted.min), bits(-0.0));
    assert_eq!(bits(promoted.max), bits(0.0));
    assert_eq!(bits(promoted.mean), bits(0.0));
    assert_eq!(bits(promoted.sd), bits(0.0));
}

#[test]
fn a_sample_above_a_stalled_edge_stays_in_that_bin() {
    // One ulp of 10_000_000 is 2^-29. Width is 5 ulp / 8. Edge 2 does not
    // rise above edge 1, so the walk stops at bin 1. low + 2 ulp also
    // equals the later edges and still stays in bin 1. The maximum is last.
    let low: f64 = 10_000_000.0;
    let unit = f64::from_bits(low.to_bits() + 1) - low;
    let mut counts = [0_u32; 8];
    let _histogram = bins(&[low, low + 2.0 * unit, low + 5.0 * unit], &mut counts);
    assert_eq!(counts, [1, 1, 0, 0, 0, 0, 0, 1]);
}

#[test]
fn a_negative_zero_on_an_interior_edge_is_the_higher_bin() {
    // Width is (1 - -1) / 2 = 1. Both signs of zero sit on that edge.
    let mut counts = [0, 0];
    let histogram = bins(&[-1.0, -0.0, 0.0, 1.0], &mut counts);
    assert_eq!(counts, [1, 3]);
    assert_eq!(bits(histogram.min), bits(-1.0));
    assert_eq!(bits(histogram.max), bits(1.0));
    assert_eq!(bits(histogram.width), bits(1.0));
}

#[test]
fn an_edge_times_the_bin_stays_in_the_higher_bin() {
    // Width is (2 - 1) / 10 = 0.1. The value 1.5 sits on edge 5.
    let mut counts = [0_u32; 10];
    let histogram = bins(&[1.0, 1.5, 2.0], &mut counts);
    assert_eq!(counts, [1, 0, 0, 0, 0, 1, 0, 0, 0, 1]);
    assert_eq!(bits(histogram.min), bits(1.0));
    assert_eq!(bits(histogram.max), bits(2.0));
    assert_eq!(bits(histogram.width), bits(0.1));
}

#[test]
fn an_interior_edge_belongs_to_the_higher_bin() {
    let mut counts = [0, 7];
    let histogram = bins(&[0.0, 0.5, 1.0], &mut counts);
    assert_eq!(counts, [1, 2]);
    assert_eq!(bits(histogram.min), bits(0.0));
    assert_eq!(bits(histogram.max), bits(1.0));
    assert_eq!(bits(histogram.width), bits(0.5));
}

#[test]
fn the_maximum_of_a_narrow_range_is_the_last_bin() {
    let mut counts = [0, 0, 0, 0, 0, 0, 0, 0];
    let low = 10_000_000.0;
    let high = low + 1.0e-8;
    let histogram = bins(&[low, high], &mut counts);
    let Some(first) = counts.first().copied() else {
        unreachable!("eight bins")
    };
    let Some(last) = counts.last().copied() else {
        unreachable!("eight bins")
    };
    assert_eq!(first, 1);
    assert_eq!(last, 1);
    assert_eq!(counts.iter().sum::<u32>(), 2);
    assert!(histogram.width.total_cmp(&0.0).is_ne());
}

#[test]
fn equal_samples_fill_the_first_bin() {
    let mut counts = [9, 9, 9];
    let histogram = bins(&[5.0, 5.0], &mut counts);
    assert_eq!(counts, [2, 0, 0]);
    assert_eq!(bits(histogram.width), bits(0.0));
}

#[test]
fn a_non_finite_sample_does_not_write_bins() {
    let mut counts = [4, 5];
    assert_eq!(
        histogram(&[0.0, f64::NAN, 1.0], &mut counts),
        Err(GeomError::Frame)
    );
    assert_eq!(counts, [4, 5]);
    assert_eq!(histogram(&[], &mut counts), Err(GeomError::Degenerate));
    assert_eq!(counts, [4, 5]);
    let mut no_bins = [];
    assert_eq!(
        histogram(&[1.0, 2.0], &mut no_bins),
        Err(GeomError::Degenerate)
    );
}

#[test]
fn elapsed_zero_is_one_hundred_forty() {
    assert_eq!(suv_bw(pet(0.0, true, 70.0)).map(bits), Ok(bits(140.0)));
    assert_eq!(suv_bw(pet(-0.0, true, 70.0)).map(bits), Ok(bits(140.0)));
}

#[test]
fn a_stuck_bin_edge_keeps_the_maximum_in_the_last_bin() {
    let mut counts = [0_u32; 16];
    let low = 10_000_000.0;
    let _histogram = bins(&[low, low + 1.0e-8], &mut counts);
    assert_eq!(counts.first().copied(), Some(1));
    assert_eq!(counts.last().copied(), Some(1));
    assert_eq!(counts.iter().sum::<u32>(), 2);

    let mut subnormal = [0, 0];
    let _histogram = bins(&[0.0, 5.0e-324], &mut subnormal);
    assert_eq!(subnormal, [1, 1]);
}

#[test]
fn a_non_finite_suv_is_frame() {
    let overflow = SuvInputs {
        stored: 1.0e200,
        slope: 1.0e200,
        ..pet(0.0, true, 70.0)
    };
    assert_eq!(suv_bw(overflow), Err(SuvError::Frame));
    assert_eq!(suv_bw(pet(1.0e20, true, 70.0)), Err(SuvError::Frame));
}

#[test]
fn one_half_life_is_two_hundred_eighty() {
    assert_eq!(suv_bw(pet(100.0, true, 70.0)).map(bits), Ok(bits(280.0)));
}

#[test]
fn counts_are_unavailable() {
    assert_eq!(suv_bw(pet(0.0, false, 70.0)), Err(SuvError::Unavailable));
}

#[test]
fn a_zero_weight_is_unavailable() {
    assert_eq!(suv_bw(pet(0.0, true, 0.0)), Err(SuvError::Unavailable));
    assert_eq!(suv_bw(pet(-1.0, true, 70.0)), Err(SuvError::Unavailable));
    assert_eq!(
        suv_bw(SuvInputs {
            stored: f64::NAN,
            ..pet(0.0, true, 70.0)
        }),
        Err(SuvError::Frame)
    );
}
