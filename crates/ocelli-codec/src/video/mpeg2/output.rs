//! The visible picture of a decoded MPEG-2 frame, F-242 Approach step 7.
//!
//! The session writes the picture layer's [`Frame`], whose planes cover
//! whole macroblocks. Rec. ITU-T H.262 (02/2000) 6.3.3 makes horizontal_size
//! "the width of the displayable part of the luminance component" and
//! vertical_size its height in lines, and says "The displayable part is
//! left-aligned" and "top-aligned in the encoded pictures". 6.1.1.8 makes
//! the 4:2:0 Cb and Cr matrices "one half the size of the Y-matrix in both
//! horizontal and vertical dimensions". So the visible picture is the top
//! left `width` by `height` luminance samples and the top left `width / 2`
//! by `height / 2` samples of each chrominance plane.
//!
//! [`visible_i420`] copies those samples into the tight I420 layout the
//! video conversion reads, `ocelli_pixel::video_plane_layout` for
//! `VideoPlaneFormat::I420`: the luminance plane, then Cb, then Cr, each row
//! after row with no padding. It moves bytes and computes no sample value,
//! so the conversion that follows is the frame's one colour arithmetic. Both
//! targets call this one function. [`visible_luma`] copies the luminance
//! alone, for a MONOCHROME2 file, whose frame is the Y plane.

use super::picture::Frame;
use crate::video::VideoError;

/// The structure name every refusal of this module carries.
const STRUCTURE: &str = "MPEG-2 visible picture";

fn refusal(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: STRUCTURE,
        reason,
    }
}

/// Copies the visible `width` by `height` picture of `frame` into `out` as
/// tight I420: `width * height` luminance bytes, then `(width / 2) *
/// (height / 2)` Cb bytes, then as many Cr bytes. `out` is cleared first
/// and keeps its allocation, so a caller reusing it allocates once.
///
/// # Errors
///
/// Returns [`VideoError::Malformed`] naming this structure for a zero or
/// odd width or height, which 6.1.1.8's halving cannot pair with whole
/// chrominance samples and which the I420 conversion refuses too, for a
/// visible size larger than the frame, for planes whose lengths do not
/// match the frame's own dimensions, and when the bytes cannot be
/// allocated. On every refusal `out` is left as it was.
pub fn visible_i420(
    frame: &Frame,
    width: u32,
    height: u32,
    out: &mut Vec<u8>,
) -> Result<(), VideoError> {
    let width = usize::try_from(width).map_err(|_| refusal("a width past this build"))?;
    let height = usize::try_from(height).map_err(|_| refusal("a height past this build"))?;
    if width == 0 || height == 0 {
        return Err(refusal("a zero visible width or height"));
    }
    if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err(refusal(
            "an odd visible width or height, which 4:2:0 cannot halve",
        ));
    }
    if width > frame.width || height > frame.height {
        return Err(refusal("a visible size larger than the decoded frame"));
    }
    let chroma_width = frame.chroma_width();
    let chroma_height = frame.chroma_height();
    let luma_len = frame.width.checked_mul(frame.height);
    let chroma_len = chroma_width.checked_mul(chroma_height);
    if luma_len != Some(frame.y.len())
        || chroma_len != Some(frame.cb.len())
        || chroma_len != Some(frame.cr.len())
    {
        return Err(refusal("planes whose lengths disagree with the frame"));
    }
    let visible_luma = width
        .checked_mul(height)
        .ok_or_else(|| refusal("a visible picture larger than this build addresses"))?;
    let visible_chroma = (width / 2) * (height / 2);
    let total = visible_chroma
        .checked_mul(2)
        .and_then(|chroma| chroma.checked_add(visible_luma))
        .ok_or_else(|| refusal("a visible picture larger than this build addresses"))?;
    // Reserved before the clear, so a refused allocation leaves `out` whole.
    if out
        .try_reserve_exact(total.saturating_sub(out.len()))
        .is_err()
    {
        return Err(refusal(
            "a visible picture larger than this build allocates",
        ));
    }
    out.clear();
    copy_rows(out, &frame.y, frame.width, width, height);
    copy_rows(out, &frame.cb, chroma_width, width / 2, height / 2);
    copy_rows(out, &frame.cr, chroma_width, width / 2, height / 2);
    Ok(())
}

/// Copies the visible `width` by `height` luminance samples of `frame` into
/// `out`, row after row with no padding, the frame of a MONOCHROME2 file,
/// F-242 plan item 5. No chrominance is copied, so 6.1.1.8's halving does
/// not apply and any non-zero size 6.3.3 allows is copied, an odd one
/// included. `out` is cleared first and keeps its allocation.
///
/// # Errors
///
/// Returns [`VideoError::Malformed`] naming this structure for a zero
/// width or height, a visible size larger than the frame, a luminance plane
/// whose length disagrees with the frame, and when the bytes cannot be
/// allocated. On every refusal `out` is left as it was.
pub fn visible_luma(
    frame: &Frame,
    width: u32,
    height: u32,
    out: &mut Vec<u8>,
) -> Result<(), VideoError> {
    let width = usize::try_from(width).map_err(|_| refusal("a width past this build"))?;
    let height = usize::try_from(height).map_err(|_| refusal("a height past this build"))?;
    if width == 0 || height == 0 {
        return Err(refusal("a zero visible width or height"));
    }
    if width > frame.width || height > frame.height {
        return Err(refusal("a visible size larger than the decoded frame"));
    }
    if frame.width.checked_mul(frame.height) != Some(frame.y.len()) {
        return Err(refusal("planes whose lengths disagree with the frame"));
    }
    let total = width
        .checked_mul(height)
        .ok_or_else(|| refusal("a visible picture larger than this build addresses"))?;
    if out
        .try_reserve_exact(total.saturating_sub(out.len()))
        .is_err()
    {
        return Err(refusal(
            "a visible picture larger than this build allocates",
        ));
    }
    out.clear();
    copy_rows(out, &frame.y, frame.width, width, height);
    Ok(())
}

/// Appends the top left `columns` by `rows` samples of a plane `stride`
/// samples wide. The caller has checked the plane holds them.
fn copy_rows(out: &mut Vec<u8>, plane: &[u8], stride: usize, columns: usize, rows: usize) {
    for row in plane.chunks_exact(stride).take(rows) {
        out.extend_from_slice(row.get(..columns).unwrap_or_default());
    }
}
