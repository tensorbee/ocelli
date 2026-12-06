//! Orthographic display is a host reslice.
//!
//! Tier A and tier B upload that plane through the stack pass.
//! Tier C presents the same samples through [`present_cpu_plane`] and
//! [`crate::cpu::CpuRaster`]. [`present_plane`] still returns
//! [`OrthoError::TierCUnavailable`] before it reads the image. Under
//! [`Background::Refuse`] an absent sample publishes nothing, so the last
//! complete frame stays. Under [`Background::Mask`] the absent texels are
//! uploaded with the route's placeholder value and a presence mask, and the
//! plane shader draws display byte 0 there after the LUT. A linear stack
//! mode is refused before the plane is read and is not drawn as nearest.

use ocelli_core::Stored;
use ocelli_viewport::presentation::Presentation;
use ocelli_viewport::view::View;
use ocelli_volume::{OrthoImage, PlaneSample};

use crate::caps::Tier;
use crate::cpu::{CpuRaster, RasterError, RasterGrid, RasterQuality, RasterResult};
use crate::graph::{UploadError, container_value};
use crate::interpolation::Interpolation;
use crate::voi::StoredRoute;

/// What an absent plane sample does at present time.
///
/// A named plane never carries an absent sample, so it passes
/// [`Background::Refuse`], the mode that keeps the F-X004 refusal. An oblique
/// plane leaves out-of-volume samples absent, and passes
/// [`Background::Mask`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// An absent sample refuses [`OrthoError::PlaneIncomplete`] before the
    /// upload runs and the previous texture stays.
    Refuse,
    /// An absent texel is uploaded with the route's placeholder value and a
    /// presence-mask byte `0`, beside the plane texture and in the same
    /// upload. The plane shader draws display byte 0 at that texel after the
    /// LUT, under any window and under invert. A substituted stored value
    /// would not do this: its display byte changes on every window step, and
    /// an inverted window maps a low value to 255.
    Mask,
}

/// The placeholder stored value an absent texel carries on a route with no
/// declared container, 0.0.
pub(crate) const MASK_PLACEHOLDER: f32 = 0.0;

/// The stored value an absent texel is uploaded with under
/// [`Background::Mask`].
///
/// The stack's content decision checks every sample the plane hands it,
/// placeholders included, so the value must sit inside the viewport route's
/// accepted range. A declared [`StoredRoute::Tabled`] route accepts only
/// whole integers inside its container, so the placeholder is the
/// container's own `first` value, which the range check accepts by
/// construction. Every other route accepts any finite `f32`, so the
/// placeholder is [`MASK_PLACEHOLDER`], 0.0. The value is never drawn: the
/// presence-mask byte 0 marks the texel absent, and the display draws
/// background at it after the LUT.
#[must_use]
pub(crate) fn absent_placeholder(route: StoredRoute) -> f32 {
    match route {
        StoredRoute::Tabled { first, .. } => {
            // Registration's `check_container` keeps `first` inside the
            // 16-bit union, so the exact conversion cannot fail.
            container_value(i64::from(first)).unwrap_or(MASK_PLACEHOLDER)
        }
        StoredRoute::PreApplied => MASK_PLACEHOLDER,
    }
}

/// Why an orthographic plane was not uploaded.
#[derive(Debug, thiserror::Error)]
pub enum OrthoError {
    /// Tier C has no device image. The host reslice is not presented here.
    #[error("the orthographic viewport is unavailable on tier C, which holds no device")]
    TierCUnavailable,
    /// At least one sample is absent. The previous texture is left alone.
    #[error("the plane still has an absent sample")]
    PlaneIncomplete,
    /// The stack upload refused the present samples.
    #[error(transparent)]
    Upload(#[from] UploadError),
    /// The CPU raster refused the frame. The output slice is left untouched.
    #[error(transparent)]
    Raster(#[from] RasterError),
    /// The viewport is sampling linearly. The reslice is not blended again.
    #[error("orthographic presentation refuses a second interpolant")]
    SecondInterpolant,
}

/// The identity of the plane one draw requested and one `show_ortho`
/// upload stored, D2's lead ruling after slice D review pass 9. The graph
/// holds the identity beside the texture it uploads, and the draw report
/// reads it back through the graph's `held_plane` accessor after the tick,
/// so the report names what the graph holds and never the request a
/// skipped upload left unanswered. The fields are private, so no caller
/// can build an answer the graph never stored. They are the plane
/// message's own, in the page's terms: the mode byte, the still index as
/// an `f64` and the two oblique angles narrowed to the `f32` precision the
/// degrees carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneStamp {
    mode: u32,
    index: f64,
    horizontal: f32,
    vertical: f32,
}

impl PlaneStamp {
    /// The page fields of one plane request, the draw that carries it.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the two oblique angles are display parameters whose domain, the plane request and the report the row reads, is the f32 precision the degrees carry"
    )]
    pub fn new(mode: u32, index: f64, horizontal: f64, vertical: f64) -> Self {
        Self {
            mode,
            index,
            horizontal: horizontal as f32,
            vertical: vertical as f32,
        }
    }

    /// The plane message's mode byte, 0 acquired to 4 oblique.
    pub fn mode(self) -> u32 {
        self.mode
    }

    /// The plane's still index, the page's `f64`.
    pub fn index(self) -> f64 {
        self.index
    }

    /// The horizontal oblique angle in degrees.
    pub fn horizontal(self) -> f32 {
        self.horizontal
    }

    /// The vertical oblique angle in degrees.
    pub fn vertical(self) -> f32 {
        self.vertical
    }
}

/// Upload one plane, refusing or masking absent samples as `background` names.
///
/// Tier C returns [`OrthoError::TierCUnavailable`] before the image is read.
/// Under [`Background::Refuse`] a [`PlaneSample::Absent`] returns
/// [`OrthoError::PlaneIncomplete`] before `upload` is called. Under
/// [`Background::Mask`] every sample is uploaded: present values as their
/// `f32` bits, absent texels as the route's placeholder value, with a
/// presence mask of one `u8` per texel, `255` present and `0` absent, so the
/// exact length check `upload.accepts(samples)` still runs. The placeholder
/// is `absent_placeholder` of `route`, the viewport's declared
/// [`StoredRoute`]. The upload's own answer rides through, so
/// `show_ortho`'s closure returns nothing and the plane's identity is the
/// graph's to store, D2's lead ruling after slice D review pass 9.
///
/// # Errors
///
/// [`OrthoError`].
pub fn present_plane<T>(
    tier: Tier,
    image: &OrthoImage,
    background: Background,
    route: StoredRoute,
    upload: impl FnOnce(&[f32], &[u8]) -> Result<T, UploadError>,
) -> Result<T, OrthoError> {
    if tier == Tier::Cpu {
        return Err(OrthoError::TierCUnavailable);
    }
    let mut stored = Vec::with_capacity(image.samples.len());
    let mut present = vec![255_u8; image.samples.len()];
    for (slot, sample) in present.iter_mut().zip(image.samples.iter()) {
        match *sample {
            PlaneSample::Present(value) => stored.push(value),
            PlaneSample::Absent => match background {
                Background::Refuse => return Err(OrthoError::PlaneIncomplete),
                Background::Mask => {
                    *slot = 0;
                    stored.push(absent_placeholder(route));
                }
            },
        }
    }
    upload(&stored, &present).map_err(OrthoError::Upload)
}

/// Copy one host plane into stored samples.
///
/// Each [`PlaneSample::Present`] value is copied as [`Stored`] with the same
/// `f32` bits. This function does not sample the volume. An absent sample,
/// an empty grid, or a length that is not `width * height` returns before
/// any slot is written.
///
/// # Errors
///
/// [`OrthoError::PlaneIncomplete`] when any sample is absent.
/// [`OrthoError::Raster`] when the grid or the buffer length is refused.
pub fn copy_plane_stored(image: &OrthoImage, stored: &mut [Stored]) -> Result<(), OrthoError> {
    let source = [image.width, image.height];
    CpuRaster::accept_mono_source(stored, source)?;
    let mut pending = Vec::with_capacity(stored.len());
    for sample in &image.samples {
        match *sample {
            PlaneSample::Present(value) => pending.push(Stored(value)),
            PlaneSample::Absent => return Err(OrthoError::PlaneIncomplete),
        }
    }
    if pending.len() != stored.len() {
        return Err(OrthoError::Raster(RasterError::Length));
    }
    stored.copy_from_slice(&pending);
    Ok(())
}

/// Present one host plane through the CPU raster.
///
/// The samples are the plane's existing values. This function does not call
/// `Volume::reslice`. Tier A and tier B stay on [`present_plane`]. The target
/// is the raster's device extent. A refusal writes nothing to `out`. A linear
/// raster returns [`OrthoError::SecondInterpolant`] before the image is read
/// and does not change the selected mode.
///
/// Under [`Background::Refuse`] an absent sample returns
/// [`OrthoError::PlaneIncomplete`] and nothing is drawn. Under
/// [`Background::Mask`] the absent texels enter the raster as the
/// placeholder value and the background is applied after `raster_into`,
/// through the raster's own source-to-device mapping, so each mapped absent
/// texel draws display byte 0 under any window and under invert.
///
/// # Errors
///
/// [`OrthoError::SecondInterpolant`] when the raster mode is linear.
/// [`OrthoError::PlaneIncomplete`] when any sample is absent under
/// [`Background::Refuse`].
/// [`OrthoError::Raster`] when the raster refuses the frame.
pub fn present_cpu_plane(
    raster: &mut CpuRaster,
    view: &View,
    presentation: &Presentation,
    image: &OrthoImage,
    background: Background,
    quality: RasterQuality,
    out: &mut [u8],
) -> Result<RasterResult, OrthoError> {
    if raster.interpolation() == Interpolation::Linear {
        return Err(OrthoError::SecondInterpolant);
    }
    let source = [image.width, image.height];
    // Tier C holds no device route, so the placeholder is the constant. It
    // is never drawn: the post-pass below writes the background over every
    // device pixel the raster maps to an absent texel.
    let mut stored = vec![Stored(MASK_PLACEHOLDER); image.samples.len()];
    let mut present = vec![255_u8; image.samples.len()];
    match background {
        Background::Refuse => {
            copy_plane_stored(image, &mut stored)?;
        }
        Background::Mask => {
            for ((texel, present), sample) in stored
                .iter_mut()
                .zip(present.iter_mut())
                .zip(image.samples.iter())
            {
                match *sample {
                    PlaneSample::Present(value) => *texel = Stored(value),
                    PlaneSample::Absent => *present = 0,
                }
            }
        }
    }
    CpuRaster::accept_mono_source(&stored, source)?;
    let target = raster.device();
    let drawn = raster
        .raster_into(
            view,
            presentation,
            &stored,
            RasterGrid { source, target },
            quality,
            out,
        )
        .map_err(OrthoError::Raster)?;
    if !drawn.wrote || background == Background::Refuse {
        return Ok(drawn);
    }
    if !present.contains(&0) {
        return Ok(drawn);
    }
    // The background applies after `raster_into`, from the raster's own
    // source-to-device mapping, so the placeholder value's own display byte
    // never reaches the target. The map is the raster's own, built once for
    // the whole pass, not rebuilt per device pixel. Measured in release on
    // the fix round's host, a 512 by 512 plane into a 1024 by 1024 canvas,
    // `RasterQuality::Interacting`, mean of five draws: Refuse 31.3 ms and
    // Mask 62.9 ms per draw.
    let map = CpuRaster::source_texel_map(view, source)?;
    let stride = usize::try_from(target[0]).unwrap_or(0);
    let mut row = 0_u32;
    while row < target[1] {
        let mut column = 0_u32;
        while column < target[0] {
            if let Some(texel) = raster.source_texel_on(&map, source, target, [column, row])?
                && present.get(texel) == Some(&0)
            {
                let start = usize::try_from(row)
                    .unwrap_or(0)
                    .saturating_mul(stride)
                    .saturating_add(usize::try_from(column).unwrap_or(0))
                    .saturating_mul(4);
                if let Some(slot) = start
                    .checked_add(4)
                    .and_then(|stop| out.get_mut(start..stop))
                {
                    slot.copy_from_slice(&[0, 0, 0, 255]);
                }
            }
            column = column.saturating_add(1);
        }
        row = row.saturating_add(1);
    }
    Ok(drawn)
}

/// Blend straight-alpha overlay texels onto an already windowed CPU plane.
/// Use the base draw's settled raster map so label outlines follow its fitted
/// picture and absent or letterboxed pixels retain the base result.
///
/// # Errors
/// Refuses a second interpolant, incompatible buffer extents, or a singular
/// view before blending.
pub fn blend_cpu_plane_overlay(
    raster: &CpuRaster,
    view: &View,
    image: &OrthoImage,
    overlay: &[u8],
    out: &mut [u8],
) -> Result<(), OrthoError> {
    if raster.interpolation() == Interpolation::Linear {
        return Err(OrthoError::SecondInterpolant);
    }
    let source = [image.width, image.height];
    let target = raster.device();
    let pixels =
        |[width, height]: [u32; 2]| usize::try_from(u64::from(width) * u64::from(height)).ok();
    if pixels(source) != Some(image.samples.len())
        || image.samples.len().checked_mul(4) != Some(overlay.len())
    {
        return Err(RasterError::Length.into());
    }
    if pixels(target).and_then(|count| count.checked_mul(4)) != Some(out.len()) {
        return Err(RasterError::OutputLength.into());
    }
    let map = CpuRaster::source_texel_map(view, source)?;
    let mut output = out.chunks_exact_mut(4);
    for row in 0..target[1] {
        for column in 0..target[0] {
            let pixel = output.next().ok_or(RasterError::OutputLength)?;
            let Some(texel) = raster.source_texel_on(&map, source, target, [column, row])? else {
                continue;
            };
            if !matches!(image.samples.get(texel), Some(PlaneSample::Present(_))) {
                continue;
            }
            let start = texel * 4;
            let Some([red, green, blue, alpha]) = overlay.get(start..start + 4) else {
                return Err(RasterError::Length.into());
            };
            let alpha = u32::from(*alpha);
            for (&over, under) in [red, green, blue].into_iter().zip(pixel.iter_mut()) {
                let blended =
                    (u32::from(over) * alpha + u32::from(*under) * (255 - alpha) + 127) / 255;
                *under = u8::try_from(blended).map_err(|_| RasterError::Length)?;
            }
        }
    }
    Ok(())
}
