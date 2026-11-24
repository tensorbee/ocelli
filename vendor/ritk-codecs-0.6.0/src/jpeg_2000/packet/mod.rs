//! JPEG 2000 tier-2 packet encoder and decoder (ISO 15444-1 Annex B).

pub mod reader;
pub mod writer;

#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use reader::{decode_tile_part, BitReader, TileCodingParams, TileComponentSamples};
#[allow(unused_imports)]
pub(crate) use writer::encode_tile_part;
#[allow(unused_imports)]
pub(crate) use writer::BitWriter;

use crate::jpeg_2000::subband::Subband;
use crate::jpeg_2000::tag_tree::TagTree;

/// Wavelet transform family selected for a tile (ISO 15444-1 §A.6.1, COD
/// `SPcod` wavelet field).  `Reversible` is the integer 5/3 (lossless);
/// `Irreversible` is the floating-point 9/7 (lossy, scalar-quantized).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaveletTransform {
    /// 5/3 integer lifting — bit-exact, no quantization.
    Reversible,
    /// 9/7 floating-point lifting — lossy, dead-zone scalar quantization.
    Irreversible,
}

// ── Code-block partitioning ───────────────────────────────────────────────────

/// Nominal code-block size (COD `xcb = ycb = 4` → 2^(4+2) = 64), shared by the
/// encoder's COD emission and both tier-2 directions.
pub(crate) const CBLK_SIZE: usize = 64;

/// Number of available EBCOT magnitude bit-planes for a subband.
///
/// ISO 15444-1 §E.1 defines this as `M_b = G + ε_b − 1`. The saturated
/// subtraction covers the representable boundary `G = ε_b = 0` without a
/// debug-build panic or release-build wraparound.
pub(crate) fn total_bit_planes(num_guard_bits: u8, exponent: u32) -> u32 {
    (u32::from(num_guard_bits) + exponent).saturating_sub(1)
}

/// One code-block: its subband, grid position, and rectangle within the band.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CblkRef {
    /// Index into the subband list.
    pub(crate) band: usize,
    /// Grid position within the band's code-block grid.
    pub(crate) gx: usize,
    pub(crate) gy: usize,
    /// Rectangle within the subband (band-local coordinates).
    pub(crate) x0: usize,
    pub(crate) y0: usize,
    pub(crate) w: usize,
    pub(crate) h: usize,
}

/// The number of B.7 partition cells of `CBLK_SIZE`, anchored at band-domain
/// zero, that a band domain `[domain_start, domain_start + width)` intersects.
#[inline]
fn cells_spanned(domain_start: usize, width: usize) -> usize {
    if width == 0 {
        return 0;
    }
    (domain_start + width).div_ceil(CBLK_SIZE) - domain_start / CBLK_SIZE
}

/// Per-band code-block grid dimensions: the B.7 partition cells that
/// intersect the band's domain.
pub(crate) fn cblk_grid(band: &Subband) -> (usize, usize) {
    (
        cells_spanned(band.domain_x0, band.w),
        cells_spanned(band.domain_y0, band.h),
    )
}

/// Enumerate the code-blocks of one subband in raster order.
///
/// B.7 anchors the code-block partition at band-domain zero, so each
/// code-block is the intersection of the band's B-15 domain with a partition
/// cell `[m·64, (m+1)·64)` in band coordinates; a domain starting mid-cell
/// yields a short first block.
pub(crate) fn band_cblks(band_idx: usize, band: &Subband) -> Vec<CblkRef> {
    if band.w == 0 || band.h == 0 {
        return Vec::new();
    }
    let (gw, gh) = cblk_grid(band);
    let first_cell_x = band.domain_x0 / CBLK_SIZE;
    let first_cell_y = band.domain_y0 / CBLK_SIZE;
    let mut out = Vec::with_capacity(gw * gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let cell_x0 = (first_cell_x + gx) * CBLK_SIZE;
            let cell_y0 = (first_cell_y + gy) * CBLK_SIZE;
            let x0 = cell_x0.saturating_sub(band.domain_x0);
            let y0 = cell_y0.saturating_sub(band.domain_y0);
            let x_end = band.domain_x0 + band.w;
            let y_end = band.domain_y0 + band.h;
            let x1 = x_end.min(cell_x0 + CBLK_SIZE) - band.domain_x0;
            let y1 = y_end.min(cell_y0 + CBLK_SIZE) - band.domain_y0;
            out.push(CblkRef {
                band: band_idx,
                gx,
                gy,
                x0,
                y0,
                w: x1 - x0,
                h: y1 - y0,
            });
        }
    }
    out
}

pub(crate) struct BandTrees {
    pub(crate) incl: TagTree,
    pub(crate) msbs: TagTree,
}

pub(crate) fn band_trees(bands: &[Subband]) -> Vec<Option<BandTrees>> {
    bands
        .iter()
        .map(|b| {
            if b.w == 0 || b.h == 0 {
                None
            } else {
                let (gw, gh) = cblk_grid(b);
                Some(BandTrees {
                    incl: TagTree::new(gw, gh),
                    msbs: TagTree::new(gw, gh),
                })
            }
        })
        .collect()
}

// ── Lblock byte-count encoding ────────────────────────────────────────────────

/// Extra length bits beyond the stored `Lblock` for a packet contributing
/// `ncp` passes: `⌊log₂ ncp⌋` (ISO 15444-1 §B.10.7.1).
pub(crate) fn lblock_extra_bits(ncp: u32) -> u8 {
    if ncp == 0 {
        return 0;
    }
    (u32::BITS - ncp.leading_zeros() - 1) as u8
}
