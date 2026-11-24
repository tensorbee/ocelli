//! Subband geometry for the Mallat DWT layout (ISO 15444-1 §B.5).
//!
//! For a tile of `width × height` with `N` decomposition levels the codestream
//! carries `3N + 1` subbands in resolution order:
//! `LL_N, HL_N, LH_N, HH_N, HL_{N−1}, …, HH_1` — the same order used for the
//! QCD `SPqcd` entries and for the LRCP packet sequence (resolution `r = 0` is
//! `LL_N`; resolution `r ≥ 1` carries the three subbands of level `N − r + 1`).

use super::ebcot::SubbandOrientation;
use super::wavelet::ceil_div_pow2;

/// One subband: its rectangle in the Mallat coefficient plane, the ZC-context
/// orientation, the reversible-transform log2 gain, and the B-15 band-domain
/// origin that anchors the B.7 code-block partition.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Subband {
    /// ZC context-table selector (Table D.1 H/V roles).
    pub orient: SubbandOrientation,
    /// Top-left corner in the Mallat plane.
    pub x0: usize,
    pub y0: usize,
    /// Subband dimensions (may be 0 for degenerate tile sizes).
    pub w: usize,
    pub h: usize,
    /// log2 coefficient gain of the 5/3 reversible transform
    /// (LL: 0, HL/LH: 1, HH: 2) — ISO 15444-1 §E.1.1.
    pub gain: u32,
    /// The band's B-15 domain start in band coordinates, per axis: the first
    /// band coordinate `tbx0`/`tby0` of B-15 with Table B.1's `(xob, yob)`.
    /// B.7 anchors the code-block partition at band-domain zero, so this is
    /// what places the partition cells inside the band.
    pub domain_x0: usize,
    pub domain_y0: usize,
}

/// `ceil(n / 2^k)` over the integers: the B-15 numerator
/// `tc - 2^(nb-1) * xob` may be negative before the ceiling.
///
/// The decomposition-level refusal in `parse_cod` bounds the field at 32,
/// so `k` here is at most 32 and the denominator `2^k` at most `2^32`,
/// both far inside `i64`; no shift reaches or passes the 64-bit width.
#[inline]
fn ceil_div_i64(n: i64, k: u32) -> usize {
    let denominator = 1i64 << k;
    let quotient = n.div_euclid(denominator);
    let remainder = n.rem_euclid(denominator);
    let ceil = if remainder == 0 {
        quotient
    } else {
        quotient + 1
    };
    usize::try_from(ceil).unwrap_or(0)
}

/// B-14's reduced-resolution domain width of a tile-component spanning
/// `[tc0, tc0 + size)` at exponent `k`: `ceil((tc0 + size)/2^k) - ceil(tc0/2^k)`.
#[inline]
pub(crate) fn b14_span(tc0: usize, size: usize, k: u32) -> usize {
    let x1 = tc0.saturating_add(size);
    ceil_div_pow2(x1, k) - ceil_div_pow2(tc0, k)
}

/// B-15's band-domain start `tbx0 = ceil((tc0 - 2^(nb-1) * xob) / 2^nb)` with
/// Table B.1's offset, per axis. All four bounds take the ceiling of the
/// offset expression.
///
/// Range proof from the decomposition-level refusal (field maximum 32):
/// `nb` is at most 32, so the offset power `2^(nb-1)` is at most `2^31`
/// and the divisor at most `2^32`, both inside `i64`. The reference-grid
/// coordinate `tc0` originates in SIZ's `u32` fields, so the signed
/// numerator stays within `i64` on both targets.
#[inline]
fn b15_domain_start(tc0: usize, nb: u32, offset: u32) -> usize {
    let numerator = tc0 as i64 - (1i64 << (nb - 1)) * i64::from(offset);
    ceil_div_i64(numerator, nb)
}

/// Build the subband list for `width × height` with `num_levels` decomposition
/// levels, in codestream order (see module docs). For `num_levels == 0` the
/// single entry is the LL₀ band covering the whole tile. The tile-component
/// origin is zero.
pub(crate) fn subband_layout(width: usize, height: usize, num_levels: u8) -> Vec<Subband> {
    subband_layout_at(width, height, num_levels, 0, 0)
}

/// Build the subband list for the tile-component spanning
/// `[tc_x0, tc_x0 + width) × [tc_y0, tc_y0 + height)` on the reference grid,
/// with `num_levels` decomposition levels, in codestream order.
///
/// Every band's domain follows B-15 with Table B.1's `(xob, yob)`, the
/// ceiling taken over the whole offset expression per axis; the Mallat
/// positions follow the recursive halving of B-14's resolution domains, so
/// the lows of level `lvl` occupy `[0, n_{lvl+1})` and the highs
/// `[n_{lvl+1}, n_lvl)` of the level rectangle.
pub(crate) fn subband_layout_at(
    width: usize,
    height: usize,
    num_levels: u8,
    tc_x0: usize,
    tc_y0: usize,
) -> Vec<Subband> {
    let n = u32::from(num_levels);
    let mut bands = Vec::with_capacity(3 * num_levels as usize + 1);

    // LL_N: B-15 with xob = yob = 0, domain [ceil(tc0/2^N), ceil(tc1/2^N)).
    bands.push(Subband {
        orient: SubbandOrientation::LlOrLh,
        x0: 0,
        y0: 0,
        w: b14_span(tc_x0, width, n),
        h: b14_span(tc_y0, height, n),
        gain: 0,
        domain_x0: ceil_div_pow2(tc_x0, n),
        domain_y0: ceil_div_pow2(tc_y0, n),
    });

    // Levels from coarsest (N) to finest (1): HL, LH, HH. At level `lvl` the
    // level rectangle spans `n_lvl` per B-14 and the lows span `n_{lvl+1}`,
    // so the high-pass width is their difference per B-15.
    for lvl in (1..=n).rev() {
        let n_lvl_x = b14_span(tc_x0, width, lvl - 1);
        let n_lvl_y = b14_span(tc_y0, height, lvl - 1);
        let l_lvl_x = b14_span(tc_x0, width, lvl);
        let l_lvl_y = b14_span(tc_y0, height, lvl);
        let h_lvl_x = n_lvl_x - l_lvl_x;
        let h_lvl_y = n_lvl_y - l_lvl_y;

        // HL: horizontally high-pass (right half), vertically low-pass —
        // ZC contexts use the H/V-swapped table.
        bands.push(Subband {
            orient: SubbandOrientation::Hl,
            x0: l_lvl_x,
            y0: 0,
            w: h_lvl_x,
            h: l_lvl_y,
            gain: 1,
            domain_x0: b15_domain_start(tc_x0, lvl, 1),
            domain_y0: b15_domain_start(tc_y0, lvl, 0),
        });
        // LH: horizontally low-pass, vertically high-pass (bottom half) —
        // shares the LL/LH ZC table.
        bands.push(Subband {
            orient: SubbandOrientation::LlOrLh,
            x0: 0,
            y0: l_lvl_y,
            w: l_lvl_x,
            h: h_lvl_y,
            gain: 1,
            domain_x0: b15_domain_start(tc_x0, lvl, 0),
            domain_y0: b15_domain_start(tc_y0, lvl, 1),
        });
        // HH: high-pass in both directions.
        bands.push(Subband {
            orient: SubbandOrientation::Hh,
            x0: l_lvl_x,
            y0: l_lvl_y,
            w: h_lvl_x,
            h: h_lvl_y,
            gain: 2,
            domain_x0: b15_domain_start(tc_x0, lvl, 1),
            domain_y0: b15_domain_start(tc_y0, lvl, 1),
        });
    }

    bands
}

/// Subband index range `[start, end)` belonging to resolution `r` (LRCP packet
/// order): resolution 0 is `[0, 1)`; resolution `r ≥ 1` is `[3r − 2, 3r + 1)`.
#[inline]
pub(crate) fn resolution_band_range(r: usize) -> (usize, usize) {
    if r == 0 {
        (0, 1)
    } else {
        (3 * r - 2, 3 * r + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jpeg_2000::packet::band_cblks;

    #[test]
    fn layout_zero_levels_is_whole_tile() {
        let bands = subband_layout(7, 5, 0);
        assert_eq!(bands.len(), 1);
        assert_eq!((bands[0].w, bands[0].h), (7, 5));
        assert_eq!(bands[0].gain, 0);
    }

    #[test]
    fn layout_two_levels_dimensions_tile_exactly() {
        // 13×9, 2 levels: level-1 split: sn=(7,5) dn=(6,4); level-2 on 7×5:
        // sn=(4,3) dn=(3,2).
        let bands = subband_layout(13, 9, 2);
        assert_eq!(bands.len(), 7);
        // LL_2
        assert_eq!(
            (bands[0].x0, bands[0].y0, bands[0].w, bands[0].h),
            (0, 0, 4, 3)
        );
        // Level 2: HL (3×3 at x=4), LH (4×2 at y=3), HH (3×2).
        assert_eq!(
            (bands[1].x0, bands[1].y0, bands[1].w, bands[1].h),
            (4, 0, 3, 3)
        );
        assert_eq!(
            (bands[2].x0, bands[2].y0, bands[2].w, bands[2].h),
            (0, 3, 4, 2)
        );
        assert_eq!(
            (bands[3].x0, bands[3].y0, bands[3].w, bands[3].h),
            (4, 3, 3, 2)
        );
        // Level 1: HL (6×5 at x=7), LH (7×4 at y=5), HH (6×4).
        assert_eq!(
            (bands[4].x0, bands[4].y0, bands[4].w, bands[4].h),
            (7, 0, 6, 5)
        );
        assert_eq!(
            (bands[5].x0, bands[5].y0, bands[5].w, bands[5].h),
            (0, 5, 7, 4)
        );
        assert_eq!(
            (bands[6].x0, bands[6].y0, bands[6].w, bands[6].h),
            (7, 5, 6, 4)
        );
        // Coefficient counts tile the plane exactly.
        let total: usize = bands.iter().map(|b| b.w * b.h).sum();
        assert_eq!(total, 13 * 9);
    }

    #[test]
    fn resolution_ranges_cover_band_list() {
        let levels = 3usize;
        let mut covered = Vec::new();
        for r in 0..=levels {
            let (s, e) = resolution_band_range(r);
            covered.extend(s..e);
        }
        assert_eq!(covered, (0..3 * levels + 1).collect::<Vec<_>>());
    }

    #[test]
    fn b15_domains_at_an_odd_origin_match_the_hand_values() {
        // The tracked odd65 geometry: a tile-component spanning [1, 66) x
        // [1, 64) on the reference grid, three decomposition levels. B-15's
        // domains, hand-computed with the ceiling taken over the whole offset
        // expression (T.800 B-15, Table B.1):
        // LL_3 x: [ceil(1/8), ceil(66/8)) = [1, 9), w 8;
        // HL_3 x: [ceil((1-4)/8), ceil((66-4)/8)) = [0, 8), w 8;
        // HL_2 x: [ceil((1-2)/4), ceil((66-2)/4)) = [0, 16), w 16;
        // HL_1 x: [ceil((1-1)/2), ceil((66-1)/2)) = [0, 33), w 33;
        // and the y axis: LL_3 [1, 9) h 7... [ceil(1/8), ceil(64/8)) = [1, 8),
        // h 7; the level-1 lows span [1, 32) h 31.
        let bands = subband_layout_at(65, 63, 3, 1, 1);
        assert_eq!(bands.len(), 10);
        let ll = &bands[0];
        assert_eq!((ll.w, ll.h), (8, 7));
        assert_eq!((ll.domain_x0, ll.domain_y0), (1, 1));
        // Codestream order: LL_3, HL_3, LH_3, HH_3, HL_2, LH_2, HH_2, ...
        let hl3 = &bands[1];
        assert_eq!((hl3.w, hl3.h), (8, 7));
        assert_eq!((hl3.x0, hl3.y0), (8, 0));
        assert_eq!((hl3.domain_x0, hl3.domain_y0), (0, 1));
        let lh3 = &bands[2];
        assert_eq!((lh3.w, lh3.h), (8, 8));
        assert_eq!((lh3.x0, lh3.y0), (0, 7));
        assert_eq!((lh3.domain_x0, lh3.domain_y0), (1, 0));
        let hh3 = &bands[3];
        assert_eq!((hh3.w, hh3.h), (8, 8));
        assert_eq!((hh3.x0, hh3.y0), (8, 7));
        assert_eq!((hh3.domain_x0, hh3.domain_y0), (0, 0));
        let hl2 = &bands[4];
        assert_eq!((hl2.w, hl2.h), (16, 15));
        assert_eq!((hl2.x0, hl2.y0), (16, 0));
        assert_eq!((hl2.domain_x0, hl2.domain_y0), (0, 1));
        let hl1 = &bands[7];
        assert_eq!((hl1.w, hl1.h), (33, 31));
        assert_eq!((hl1.x0, hl1.y0), (32, 0));
        assert_eq!((hl1.domain_x0, hl1.domain_y0), (0, 1));
        let lh1 = &bands[8];
        assert_eq!((lh1.w, lh1.h), (32, 32));
        assert_eq!((lh1.x0, lh1.y0), (0, 31));
        assert_eq!((lh1.domain_x0, lh1.domain_y0), (1, 0));
    }

    #[test]
    fn b15_domains_at_the_d32_origin_match_the_hand_values() {
        // The tracked -d 3,2 geometry: tile-component [3, 67) x [2, 66), two
        // decomposition levels. B-15 hand values: LL_2 x [ceil(3/4),
        // ceil(67/4)) = [1, 17) w 16; HL_2 x [ceil((3-2)/4), ceil((67-2)/4))
        // = [1, 17) w 16; HL_1 x [ceil((3-1)/2), ceil((67-1)/2)) = [1, 33)
        // w 32; and the y axis: LL_2 [ceil(2/4), ceil(66/4)) = [1, 17) h 16,
        // HL_2 [ceil((2-2)/4), ceil((66-2)/4)) = [0, 16) h 16.
        let bands = subband_layout_at(64, 64, 2, 3, 2);
        assert_eq!(bands.len(), 7);
        let ll = &bands[0];
        assert_eq!((ll.w, ll.h), (16, 16));
        assert_eq!((ll.domain_x0, ll.domain_y0), (1, 1));
        let hl2 = &bands[1];
        assert_eq!((hl2.w, hl2.h), (16, 16));
        assert_eq!((hl2.x0, hl2.y0), (16, 0));
        assert_eq!((hl2.domain_x0, hl2.domain_y0), (1, 1));
        let lh2 = &bands[2];
        assert_eq!((lh2.w, lh2.h), (16, 16));
        assert_eq!((lh2.x0, lh2.y0), (0, 16));
        assert_eq!((lh2.domain_x0, lh2.domain_y0), (1, 0));
        let hh2 = &bands[3];
        assert_eq!((hh2.w, hh2.h), (16, 16));
        assert_eq!((hh2.domain_x0, hh2.domain_y0), (1, 0));
        let hl1 = &bands[4];
        assert_eq!((hl1.w, hl1.h), (32, 32));
        assert_eq!((hl1.x0, hl1.y0), (32, 0));
        assert_eq!((hl1.domain_x0, hl1.domain_y0), (1, 1));
    }

    #[test]
    fn b15_bands_tile_the_plane_at_every_tested_origin() {
        // The B-15 band sizes and the recursive B-14 level rectangles agree:
        // at every origin the bands' Mallat widths tile the plane exactly and
        // each band's domain origin plus its width stays in range.
        for &(width, tc_x0, levels) in &[
            (64usize, 0usize, 5u8),
            (65, 1, 3),
            (63, 1, 3),
            (64, 3, 2),
            (64, 2, 2),
            (1, 64, 2),
            (31, 1, 2),
        ] {
            let bands = subband_layout_at(width, 1, levels, tc_x0, 0);
            assert_eq!(bands.len(), usize::from(levels) * 3 + 1);
            let total: usize = bands.iter().map(|b| b.w * b.h).sum();
            assert_eq!(total, width, "width {width} origin {tc_x0} levels {levels}");
            for band in &bands {
                assert!(
                    band.x0 + band.w <= width,
                    "band at {}+{} exceeds width {width} at origin {tc_x0}",
                    band.x0,
                    band.w
                );
            }
        }
    }

    #[test]
    fn b15_partition_of_the_structural_band_per_axis() {
        // The tracked odd_irv_n1_r8: opj's -n 1 is one resolution, zero
        // decomposition levels, so the LL band domain is the tile-component
        // [1, 65) on both axes and B.7's partition cells [0, 64) and
        // [64, 128) cut each axis into lengths 63 and 1. Per axis that is
        // two code-blocks of 63 and 1; the two-dimensional grid is two by
        // two, four code-blocks of 63x63, 1x63, 63x1 and 1x1.
        let bands = subband_layout_at(64, 64, 0, 1, 1);
        let ll = &bands[0];
        assert_eq!((ll.w, ll.domain_x0), (64, 1));
        assert_eq!((ll.h, ll.domain_y0), (64, 1));
        let cblks = band_cblks(0, ll);
        assert_eq!(cblks.len(), 4);
        let mut blocks: Vec<(usize, usize, usize, usize)> =
            cblks.iter().map(|c| (c.x0, c.y0, c.w, c.h)).collect();
        blocks.sort();
        assert_eq!(
            blocks,
            vec![
                (0, 0, 63, 63),
                (0, 63, 63, 1),
                (63, 0, 1, 63),
                (63, 63, 1, 1)
            ]
        );
    }

    #[test]
    fn b15_partition_of_a_domain_starting_at_a_cell_edge() {
        // A band whose domain starts exactly at a partition cell boundary has
        // its grid anchored there: the 1-wide tile of mtile_rev_n3 at origin
        // 64, whose LL_1 domain is [32, 33) at even i0 and cuts nothing.
        let bands = subband_layout_at(1, 1, 1, 64, 64);
        let ll = &bands[0];
        assert_eq!((ll.w, ll.domain_x0), (1, 32));
        let cblks = band_cblks(0, ll);
        assert_eq!(cblks.len(), 1);
        assert_eq!((cblks[0].x0, cblks[0].w), (0, 1));
    }
}
