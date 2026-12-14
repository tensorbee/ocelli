//! Scalar CPU stack raster. F-X003.
//!
//! The GPU graph still refuses tier C. This type samples with
//! [`View::canvas_to_index`] and shades with [`LutChain`] or
//! [`ColorTransform`]. It does not open a device and it does not allocate
//! while shading.

use ocelli_core::{Canvas, Index, Pt, Stored, Transform};
use ocelli_pixel::{
    ColorTransform, ColourWindow, DecodedLayout, DecodedPhotometric, LutChain, MaskHit,
    PhotometricInterpretation, PixelDataEncoding, PixelError, PlanarConfiguration,
    PresentationMask, Rgb, SampleLayout,
};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::{CoordinateError, INDEX_TO_IMAGE_CENTRE, View};
use std::rc::Rc;

use crate::caps::Tier;
use crate::colour::{ColourLut, ColourLutError, PresetId};
use crate::extent::{css_from_device, device_extent};
use crate::interpolation::{Interpolation, InterpolationError, available, blend_points};

// PS3.3 C.7.6.2.1.1 puts the integer index on the pixel centre. Image space
// stores the corner, so the centre is `index + 0.5`. `INDEX_TO_IMAGE_CENTRE`
// is imported from `ocelli-viewport` rather than defined again. The fragment
// test truncates that image coordinate. Mutating the constant must reject the
// left half of texel 0.

const OPAQUE_BLACK: [u8; 4] = [0, 0, 0, 255];

/// Why a CPU frame was not drawn. The output slice is left untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RasterError {
    /// The target does not fit the pre-sized device extent.
    #[error("cpu raster extent is outside the pre-sized canvas")]
    Extent,
    /// The source scratch could not be reserved.
    #[error("cpu raster scratch allocation was refused")]
    ScratchAllocation,
    /// `out` is not exactly four bytes per target pixel.
    #[error("cpu raster output length does not match the target")]
    OutputLength,
    /// Stored samples do not cover the source grid or the colour layout.
    #[error("cpu raster source length does not match the grid")]
    Length,
    /// The canvas map is singular. The view is not modified.
    #[error("cpu raster canvas map is singular")]
    Singular,
    /// A settled draw named a generation that is no longer current.
    #[error("cpu raster generation is stale")]
    Stale,
    /// The selected colour input has no available display conversion.
    #[error("cpu raster colour space is unavailable")]
    Unavailable,
    /// CSS size or the device pixel ratio was refused.
    #[error("cpu raster canvas size was refused")]
    Canvas,
}

/// Interacting draws a reduced target and keeps refining set.
/// Settled draws the full device extent for one generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterQuality {
    /// Reduced resolution. Sets the refining flag after a successful draw.
    Interacting,
    /// Full device extent for `generation`. A mismatch draws nothing.
    Settled {
        /// Generation this completion was scheduled for.
        generation: u32,
    },
}

/// What a successful call produced. `wrote` is false when a settled frame
/// was already current and [`CpuRaster::invalidate`] has not been called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterResult {
    /// Target extent written. Zero when nothing was written.
    pub extent: [u32; 2],
    /// Generation stored on the raster after the call.
    pub generation: u32,
    /// Refining flag after the call.
    pub refining: bool,
    /// Whether `out` was written.
    pub wrote: bool,
}

/// Source columns and rows, and the target this call fills.
///
/// The two extents stay separate values. They are one argument so a draw
/// stays within the argument limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterGrid {
    /// Source image columns and rows.
    pub source: [u32; 2],
    /// Target columns and rows. A settled draw must equal the device extent.
    pub target: [u32; 2],
}

/// A colour transform whose palette, when it has one, fits a display byte.
///
/// The check runs in [`RasterColor::supported`]. A draw does not repeat it.
#[derive(Clone, Copy)]
pub struct AcceptedColor<'a> {
    transform: &'a ColorTransform,
}

/// A resolved colour transform, or a space this raster will not invent.
///
/// Reuse this descriptor while its immutable transform borrow remains valid.
#[derive(Clone, Copy)]
pub enum RasterColor<'a> {
    /// Decoder-reported space [`AcceptedColor`] already accepted.
    Supported(AcceptedColor<'a>),
    /// A colour source explicitly marked unavailable. The call draws nothing.
    Unsupported,
}

impl<'a> RasterColor<'a> {
    /// Accept a colour transform for tier C.
    ///
    /// A palette entry that is not an exact display byte is refused here.
    /// The GPU bake uses the same predicate, once, when the table is built.
    ///
    /// # Errors
    ///
    /// [`RasterError::Unavailable`] when a palette entry is outside `0..=255`
    /// or is not an integer.
    pub fn supported(transform: &'a ColorTransform) -> Result<Self, RasterError> {
        if let Some(palette) = transform.palette() {
            let display_byte = palette
                .channel_entries()
                .all(|entry| crate::colour::byte_from_channel(entry).is_some());
            if !display_byte {
                return Err(RasterError::Unavailable);
            }
        }
        Ok(Self::Supported(AcceptedColor { transform }))
    }
}

/// Pre-sized scalar raster for one stack viewport.
#[derive(Debug)]
pub struct CpuRaster {
    css_width: f64,
    css_height: f64,
    dpr: f64,
    device: [u32; 2],
    grey: ColourLut,
    stops: ColourLut,
    rgb_scratch: Vec<Rgb>,
    generation: u32,
    refining: bool,
    settled: Option<u32>,
    needs_draw: bool,
    allocations: u32,
    interpolation: Interpolation,
    display_scratch: Vec<f32>,
    /// The frame's presentation mask, set at accept time, PS3.3 C.9.2 and
    /// C.7.6.11. Applied after the colormap and never user-inverted. Held
    /// by reference count beside the session's and the cache entry's
    /// handles on the one accepted mask, F-247's review pass 1 ruling.
    mask: Option<Rc<PresentationMask>>,
}

impl CpuRaster {
    /// Pre-size to the device extent of this CSS box.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when the CSS size or `dpr` is refused.
    /// [`RasterError::Extent`] when the device extent is empty.
    pub fn open(css_width: f64, css_height: f64, dpr: f64) -> Result<Self, RasterError> {
        let (grey, stops) = preset_tables()?;
        let mut raster = Self {
            css_width,
            css_height,
            dpr,
            device: [0, 0],
            grey,
            stops,
            rgb_scratch: Vec::new(),
            generation: 0,
            refining: false,
            settled: None,
            needs_draw: true,
            allocations: 0,
            interpolation: Interpolation::Nearest,
            display_scratch: Vec::new(),
            mask: None,
        };
        raster.resize_storage(css_width, css_height, dpr)?;
        Ok(raster)
    }

    /// Device extent the settled frame must fill.
    #[must_use]
    pub const fn device(&self) -> [u32; 2] {
        self.device
    }

    /// Times the backing storage has been allocated. A draw does not increment it.
    #[must_use]
    pub const fn allocations(&self) -> u32 {
        self.allocations
    }

    /// Flag bit 3. True after an interaction until the latest generation settles.
    #[must_use]
    pub const fn refining(&self) -> bool {
        self.refining
    }

    /// Generation a settled completion must name.
    #[must_use]
    pub const fn generation(&self) -> u32 {
        self.generation
    }

    /// Replace the device pixel ratio and reallocate when the extent changes.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] or [`RasterError::Extent`], as in [`Self::open`].
    pub fn set_device_pixel_ratio(&mut self, dpr: f64) -> Result<(), RasterError> {
        self.resize_storage(self.css_width, self.css_height, dpr)
    }

    /// Bump the generation and mark the viewport refining.
    ///
    /// The previous settled generation is no longer current. A completion
    /// that still names it is [`RasterError::Stale`].
    pub const fn begin_interaction(&mut self) -> u32 {
        self.generation = self.generation.saturating_add(1);
        self.refining = true;
        self.needs_draw = true;
        self.generation
    }

    /// Allow one more settled draw of the current generation.
    pub const fn invalidate(&mut self) {
        self.needs_draw = true;
    }

    /// Mode used by the next draw. The default is nearest.
    #[must_use]
    pub const fn interpolation(&self) -> Interpolation {
        self.interpolation
    }

    /// Select nearest or linear. `0` is nearest and `1` is linear.
    ///
    /// A change marks the frame dirty. Any other integer is refused and
    /// leaves the mode and the caller's frame buffer untouched.
    ///
    /// # Errors
    ///
    /// [`RasterError::Unavailable`] when `mode` is not 0 or 1.
    pub fn set_interpolation(&mut self, mode: u32) -> Result<(), RasterError> {
        let next = Interpolation::from_mode(mode).map_err(|_| RasterError::Unavailable)?;
        if !available(next, Tier::Cpu) {
            return Err(RasterError::Unavailable);
        }
        if next != self.interpolation {
            self.interpolation = next;
            self.invalidate();
        }
        Ok(())
    }

    /// Set or clear the frame's presentation mask, F-247.
    ///
    /// PS3.3 C.9.2, C.7.6.11 and C.7.6.15. The mask applies after the
    /// colormap and the preset table, and the user's invert toggle never
    /// inverts it, because the substituted value is a chosen display byte
    /// in the chain's own output space. The caller's handle is the one
    /// accepted mask's own, shared by reference with the session and the
    /// cache entry, and the call marks the frame dirty through
    /// [`Self::invalidate`].
    pub fn set_mask(&mut self, mask: Option<Rc<PresentationMask>>) {
        self.mask = mask;
        self.invalidate();
    }

    /// Replace the current generation and drop any settled frame.
    ///
    /// A completion that still names the previous generation is
    /// [`RasterError::Stale`].
    pub const fn note_new_source(&mut self, generation: u32) {
        self.generation = generation;
        self.refining = true;
        self.needs_draw = true;
        self.settled = None;
    }

    /// Change the CSS box and the device pixel ratio together.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] or [`RasterError::Extent`], as in [`Self::open`].
    pub fn resize(&mut self, css_width: f64, css_height: f64, dpr: f64) -> Result<(), RasterError> {
        self.resize_storage(css_width, css_height, dpr)
    }

    /// A drawn frame is not presented until the blit is accepted.
    ///
    /// The next settled draw writes again. Settlement stays empty.
    pub const fn defer_presentation(&mut self) {
        self.needs_draw = true;
        self.settled = None;
        self.refining = true;
    }

    /// The blit of the current generation was accepted.
    pub const fn accept_presentation(&mut self) {
        self.refining = false;
        self.settled = Some(self.generation);
        self.needs_draw = false;
    }

    /// Reserve colour scratch for one source grid.
    ///
    /// The draw does not call this. A source larger than the last reservation
    /// is refused until the caller reserves it again. This grows the colour
    /// scratch in either mode, and under Linear the one display plane the
    /// masked Stops monochrome draw reads, `pixels` floats: the coordinator ruling on
    /// F-246 slice B removed the three-plane buffer the old plane path
    /// reserved, and every other linear draw samples per corner through the
    /// chain or the prepared colour scratch and reads no plane at all,
    /// F-246. The remote RGB draw reserves through
    /// [`Self::reserve_rgb_source`], which grows no plane.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when the grid is empty or the count overflows.
    pub fn reserve_source(&mut self, columns: u32, rows: u32) -> Result<(), RasterError> {
        self.reserve_rgb_source(columns, rows)?;
        if self.interpolation != Interpolation::Linear {
            return Ok(());
        }
        let pixels = pixel_count([columns, rows])?;
        if self.display_scratch.len() < pixels {
            self.display_scratch = vec![0.0; pixels];
            self.allocations = self.allocations.saturating_add(1);
        }
        Ok(())
    }

    /// Reserve the colour scratch for one source grid without the display
    /// plane, F-246.
    ///
    /// The remote RGB draw's reservation. Selecting Linear must not allocate
    /// a display buffer, because the blended colour draw reads the prepared
    /// colour scratch per corner and never fills a plane. The public
    /// [`Self::reserve_source`] additionally grows the one display plane the
    /// masked Stops draw reads.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when the grid is empty or the count overflows.
    /// [`RasterError::ScratchAllocation`] when the source scratch cannot grow.
    pub fn reserve_rgb_source(&mut self, columns: u32, rows: u32) -> Result<(), RasterError> {
        let pixels = pixel_count([columns, rows])?;
        if self.rgb_scratch.len() < pixels {
            let mut scratch = Vec::new();
            scratch
                .try_reserve_exact(pixels)
                .map_err(|_| RasterError::ScratchAllocation)?;
            scratch.resize(pixels, Rgb::BLACK);
            self.rgb_scratch = scratch;
            self.allocations = self.allocations.saturating_add(1);
        }
        Ok(())
    }

    /// Draw monochrome samples through [`LutChain`] and the preset table.
    ///
    /// The source length is accepted before a settled idle return. A mismatch
    /// is [`RasterError::Length`] and writes nothing. A stale generation is
    /// still [`RasterError::Stale`].
    ///
    /// # Errors
    ///
    /// See [`RasterError`]. A refusal writes nothing. A singular map does not
    /// modify `view`.
    pub fn raster_into(
        &mut self,
        view: &View,
        presentation: &Presentation,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        let RasterGrid { source, target } = grid;
        let gated = self.gate(target, quality, out)?;
        Self::accept_mono_source(stored, source)?;
        if let Some(done) = gated {
            return Ok(done);
        }
        let (map, aligned) = view
            .canvas_to_index_with_axis_alignment(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        if matches!(quality, RasterQuality::Settled { .. })
            && self.interpolation == Interpolation::Nearest
            && self.mask.is_none()
            && aligned
        {
            self.expand_mono(presentation, stored, grid, &map, out)?;
            return Ok(self.finish(target, quality));
        }
        self.write_mono(presentation, stored, source, target, &map, out)?;
        Ok(self.finish(target, quality))
    }

    /// Draw palette or RGB through [`ColorTransform`].
    ///
    /// [`RasterColor::Unsupported`] draws nothing and returns unavailable.
    /// No threshold is applied.
    /// A supported transform accepts its source length before a settled idle
    /// return. That check does not allocate colour scratch.
    ///
    /// # Errors
    ///
    /// See [`RasterError`].
    pub fn raster_color_into(
        &mut self,
        view: &View,
        color: RasterColor<'_>,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        self.raster_color_windowed(
            view,
            color,
            &ColourWindow::initial(),
            stored,
            grid,
            quality,
            out,
        )
    }

    /// [`Self::raster_color_into`] with `window` applied to the prepared
    /// stage 4 output before the byte sink, through the one map step both
    /// colour entries share. [`ColourWindow::initial`] is skipped, so that
    /// window draws exactly what [`Self::raster_color_into`] draws.
    #[allow(clippy::too_many_arguments)]
    fn raster_color_windowed(
        &mut self,
        view: &View,
        color: RasterColor<'_>,
        window: &ColourWindow,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        let RasterGrid { source, target } = grid;
        let transform = match color {
            RasterColor::Unsupported => return Err(RasterError::Unavailable),
            RasterColor::Supported(accepted) => accepted.transform,
        };
        let gated = self.gate(target, quality, out)?;
        source_extent(source)?;
        let pixels = pixel_count(source)?;
        let columns = usize::try_from(source[0]).map_err(|_| RasterError::Extent)?;
        transform
            .accept_source(stored, pixels, columns)
            .map_err(color_error)?;
        if let Some(done) = gated {
            return Ok(done);
        }
        // A palette was checked when it was accepted. A stored colour sample
        // is tested after the transform's sample scale, so a 12-bit 4095 is
        // the display byte 255. The samples change per draw.
        if !stored_colour_is_a_display_byte(transform, stored) {
            return Err(RasterError::Unavailable);
        }
        let map = index_map(view, source)?;
        self.prepare_color(transform, window, stored, pixels, columns)?;
        self.write_color(source, target, &map, out)?;
        Ok(self.finish(target, quality))
    }

    /// Draw interleaved native RGB through [`ColorTransform::resolve`].
    ///
    /// The resolution is samples per pixel 3, photometric RGB, interleaved
    /// planar configuration, native pixel data, preserved decoder evidence
    /// and no palette. It is built once per call. [`RasterColor::Unsupported`]
    /// is not this entry.
    ///
    /// # Errors
    ///
    /// See [`RasterError`]. [`RasterError::Unavailable`] when that resolution
    /// is refused.
    pub fn raster_rgb_into(
        &mut self,
        view: &View,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        self.raster_rgb_windowed_into(view, &ColourWindow::initial(), stored, grid, quality, out)
    }

    /// [`Self::raster_rgb_into`] through D-29's colour window, F-301.
    ///
    /// The stack view shows colour as stored and honours invert, so its
    /// caller passes the identity pair with the session's invert. `window`
    /// runs on the prepared stage 4 output in the existing colour scratch,
    /// before the byte sink, the map step [`Self::raster_color_into`]
    /// already runs. No new formula and no allocation: the arithmetic is
    /// [`ColourWindow`]'s, and [`ColourWindow::initial`] is skipped, so
    /// that window draws exactly what [`Self::raster_rgb_into`] draws.
    ///
    /// # Errors
    ///
    /// As [`Self::raster_rgb_into`].
    pub fn raster_rgb_windowed_into(
        &mut self,
        view: &View,
        window: &ColourWindow,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        let transform = interleaved_native_rgb()?;
        self.raster_color_windowed(
            view,
            RasterColor::supported(&transform)?,
            window,
            stored,
            grid,
            quality,
            out,
        )
    }

    /// Draw already-converted interleaved RGB, the video route's own output,
    /// the coordinator amendment of 2026-11-15, carrying the F-241 window
    /// owner's choice of 2026-11-17.
    ///
    /// The samples are the stage-4 output `map_video_planes` produced, kept
    /// unclipped in whatever cache or readout holds them. This entry applies
    /// no second colour conversion, normalisation, clipping or quantisation:
    /// the geometry, the gate and the final byte sink are the ones every
    /// other draw uses, and `byte_from_channel` is the only step that clips,
    /// saturating at 0 and 255, which the matrix's own rounding overshoot
    /// needs. A channel that is not finite is refused here, and so is a
    /// sample count that is not three per source pixel. A value outside
    /// `0..=255` is not refused, because that is the overshoot the sink
    /// exists to clip and not a wrong picture.
    ///
    /// `window` is the transient [`ColourWindow`] derived from the window
    /// owner's current pair and explicit inversion, D-29's own arithmetic and
    /// identity bypasses. It is applied to the existing prepared RGB scratch
    /// after the samples land there and before `write_color`, so the final
    /// byte sink stays the only clip and a stored 300 can still window to
    /// 129 instead of pre-clipping to 255 first. A skipped identity window
    /// writes nothing. An exact one-to-one settled Nearest draw with that
    /// window and no mask reads the validated triples directly. The window
    /// is one per-call value: no second transform,
    /// no full-frame cache and no render-loop allocation are introduced, and
    /// the stored samples stay byte-identical and unclipped.
    ///
    /// This entry does not accept a profile transform as already-converted
    /// data and no `RasterColor` names one: the converted route has no
    /// transform, so the native RGB, ICC and palette guards are untouched.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] for an empty or overflowing grid, a target
    /// outside the canvas or a settled target unequal to its extent, or colour
    /// scratch not reserved for the source.
    /// [`RasterError::OutputLength`] when `out` is not exactly four bytes per target pixel.
    /// [`RasterError::Stale`] when the settled generation is stale.
    /// [`RasterError::Length`] when `stored` is not three samples per source pixel.
    /// [`RasterError::Unavailable`] when a channel is not finite.
    pub fn raster_converted_rgb_into(
        &mut self,
        view: &View,
        window: &ColourWindow,
        stored: &[Stored],
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        let RasterGrid { source, target } = grid;
        let gated = self.gate(target, quality, out)?;
        Self::accept_converted_source(stored, source)?;
        let pixels = pixel_count(source)?;
        if self.rgb_scratch.len() < pixels {
            return Err(RasterError::Extent);
        }
        if let Some(done) = gated {
            return Ok(done);
        }
        let (map, unit_grid) = view
            .canvas_to_index_with_grid_match(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        if unit_grid
            && matches!(quality, RasterQuality::Settled { .. })
            && target == source
            && target == self.device
            && self.dpr.to_bits() == 1.0_f64.to_bits()
            && self.interpolation == Interpolation::Nearest
            && self.mask.is_none()
            && window.is_identity()
        {
            // The source and output checks established exact group lengths.
            // At DPR one the settled device centres are CSS centres, and the
            // exact grid match maps each centre to its corresponding texel.
            let (rgba, _) = out.as_chunks_mut::<4>();
            let (rgb, _) = stored.as_chunks::<3>();
            for (slot, [r, g, b]) in rgba.iter_mut().zip(rgb) {
                *slot = rgba_from_rgb(Rgb {
                    r: r.0,
                    g: g.0,
                    b: b.0,
                });
            }
            return Ok(self.finish(target, quality));
        }
        {
            let Some(destination) = self.rgb_scratch.get_mut(..pixels) else {
                return Err(RasterError::Extent);
            };
            for (rgb, triple) in destination.iter_mut().zip(stored.chunks_exact(3)) {
                let Some(r) = triple.first() else {
                    return Err(RasterError::Length);
                };
                let Some(g) = triple.get(1) else {
                    return Err(RasterError::Length);
                };
                let Some(b) = triple.get(2) else {
                    return Err(RasterError::Length);
                };
                *rgb = Rgb {
                    r: r.0,
                    g: g.0,
                    b: b.0,
                };
            }
            // The owner's window runs on the prepared scratch, before the
            // byte sink. A skipped identity window writes nothing here.
            window.apply_in_place(destination);
        }
        self.write_color(source, target, &map, out)?;
        Ok(self.finish(target, quality))
    }

    /// The converted route's transient [`ColourWindow`], D-29.
    ///
    /// The renderer derives it from the window owner's current pair and
    /// explicit inversion. The arithmetic is [`ColourWindow::new`]'s alone:
    /// PS3.3 C.11.2.1.2 LINEAR per converted channel over `0..=255`, then the
    /// inverse, with cornerstone3D's identity bypass for the initial 128/256
    /// window. Nothing here substitutes a default pair, so a caller without
    /// an owner's real choice has no window to draw with.
    ///
    /// # Errors
    ///
    /// [`RasterError::Unavailable`] when [`ColourWindow::new`] refuses the
    /// pair, which the video policy's finite LINEAR width of at least 1
    /// never lets happen.
    pub fn converted_colour_window(
        center: f32,
        width: f32,
        invert: bool,
    ) -> Result<ColourWindow, RasterError> {
        ColourWindow::new(center, width, invert).map_err(|_| RasterError::Unavailable)
    }

    /// Monochrome samples are one stored value per source pixel.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when the grid is empty or the count overflows.
    /// [`RasterError::Length`] when `stored` is not that count.
    pub fn accept_mono_source(stored: &[Stored], source: [u32; 2]) -> Result<(), RasterError> {
        source_extent(source)?;
        if stored.len() != pixel_count(source)? {
            return Err(RasterError::Length);
        }
        Ok(())
    }

    /// Interleaved native RGB is three stored values per source pixel.
    ///
    /// The resolution matches [`Self::raster_rgb_into`]. No scratch is
    /// allocated.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when the grid is empty or the count overflows.
    /// [`RasterError::Length`] when the sample count is not three per pixel.
    /// [`RasterError::Unavailable`] when that RGB resolution is refused.
    pub fn accept_rgb_source(stored: &[Stored], source: [u32; 2]) -> Result<(), RasterError> {
        source_extent(source)?;
        let pixels = pixel_count(source)?;
        let columns = usize::try_from(source[0]).map_err(|_| RasterError::Extent)?;
        interleaved_native_rgb()?
            .accept_source(stored, pixels, columns)
            .map_err(color_error)
    }

    /// Accept finite converted RGB triples without clipping or allocating.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] for an empty or overflowing grid,
    /// [`RasterError::Length`] for a sample count other than three per pixel,
    /// and [`RasterError::Unavailable`] for a non-finite channel.
    pub fn accept_converted_source(stored: &[Stored], source: [u32; 2]) -> Result<(), RasterError> {
        source_extent(source)?;
        let expected = pixel_count(source)?
            .checked_mul(3)
            .ok_or(RasterError::Extent)?;
        if stored.len() != expected {
            return Err(RasterError::Length);
        }
        if stored.iter().any(|sample| !sample.0.is_finite()) {
            return Err(RasterError::Unavailable);
        }
        Ok(())
    }

    /// Display value at one target pixel, before the colour table.
    ///
    /// `Ok(None)` is outside the image. The chain is not called for that
    /// pixel. The returned display is not clamped.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`], [`RasterError::Length`], [`RasterError::Singular`],
    /// or [`RasterError::Canvas`].
    pub fn display_at(
        &self,
        view: &View,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        pixel: [u32; 2],
    ) -> Result<Option<f32>, RasterError> {
        source_extent(source)?;
        if stored.len() != pixel_count(source)? {
            return Err(RasterError::Length);
        }
        let map = index_map(view, source)?;
        if self.interpolation == Interpolation::Linear {
            return self.display_linear(presentation, stored, source, target, &map, pixel);
        }
        match self.texel(source, target, &map, pixel)? {
            None => Ok(None),
            Some(texel) => Ok(Some(display_of(presentation, stored, texel)?)),
        }
    }

    fn resize_storage(
        &mut self,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<(), RasterError> {
        let (width, height) =
            device_extent(css_width, css_height, dpr).map_err(|_| RasterError::Canvas)?;
        if width == 0 || height == 0 {
            return Err(RasterError::Extent);
        }
        let initial = self.device == [0, 0];
        let scale_changed = self.css_width.to_bits() != css_width.to_bits()
            || self.css_height.to_bits() != css_height.to_bits()
            || self.dpr.to_bits() != dpr.to_bits();
        let extent_changed = self.device != [width, height];
        self.css_width = css_width;
        self.css_height = css_height;
        self.dpr = dpr;
        self.device = [width, height];
        if !initial && (scale_changed || extent_changed) {
            self.generation = self.generation.saturating_add(1);
            self.refining = true;
            self.needs_draw = true;
            self.settled = None;
        }
        Ok(())
    }

    fn gate(
        &self,
        target: [u32; 2],
        quality: RasterQuality,
        out: &[u8],
    ) -> Result<Option<RasterResult>, RasterError> {
        if target[0] == 0
            || target[1] == 0
            || target[0] > self.device[0]
            || target[1] > self.device[1]
        {
            return Err(RasterError::Extent);
        }
        if let RasterQuality::Settled { .. } = quality
            && target != self.device
        {
            return Err(RasterError::Extent);
        }
        let bytes = pixel_count(target)?
            .checked_mul(4)
            .ok_or(RasterError::Extent)?;
        if out.len() != bytes {
            return Err(RasterError::OutputLength);
        }
        if let RasterQuality::Settled { generation } = quality {
            if generation != self.generation {
                return Err(RasterError::Stale);
            }
            if self.settled == Some(generation) && !self.needs_draw {
                return Ok(Some(self.idle_result()));
            }
        }
        Ok(None)
    }

    fn idle_result(&self) -> RasterResult {
        RasterResult {
            extent: [0, 0],
            generation: self.generation,
            refining: self.refining,
            wrote: false,
        }
    }

    fn finish(&mut self, target: [u32; 2], quality: RasterQuality) -> RasterResult {
        match quality {
            RasterQuality::Interacting => {
                self.refining = true;
                self.needs_draw = true;
            }
            RasterQuality::Settled { generation } => {
                self.refining = false;
                self.settled = Some(generation);
                self.needs_draw = false;
            }
        }
        RasterResult {
            extent: target,
            generation: self.generation,
            refining: self.refining,
            wrote: true,
        }
    }

    fn prepare_color(
        &mut self,
        transform: &ColorTransform,
        window: &ColourWindow,
        stored: &[Stored],
        pixels: usize,
        columns: usize,
    ) -> Result<(), RasterError> {
        let Some(destination) = self.rgb_scratch.get_mut(..pixels) else {
            return Err(RasterError::Extent);
        };
        map_colour(transform, window, stored, destination, columns)
    }

    // With an axis-aligned inverse, each source column depends only on
    // x and each row only on y. Use the same device centres and floor as
    // sample_at. Reuse adjacent samples even on a cropped or panned view.
    fn expand_mono(
        &self,
        presentation: &Presentation,
        stored: &[Stored],
        grid: RasterGrid,
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        let table = match presentation.colormap() {
            Colormap::Grey => &self.grey,
            Colormap::Stops => &self.stops,
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);
        let [width, height] = grid.target;
        let stride = usize::try_from(width).map_err(|_| RasterError::Extent)?;
        let (pixels, _) = out.as_chunks_mut::<4>();
        // No table survives the draw. Only exact unsigned 12-bit samples
        // can index it. Alpha zero denotes an empty entry.
        let mut cache = [[0_u8; 4]; 4096];
        let mut shade = |sample: &Stored| {
            let resolve = || rgba_of_preset(table, chain, std::slice::from_ref(sample), 0, ramp);
            let value = f64::from(sample.0);
            if let Some(code) = texel_of(value, 4096)
                && f64::from(code).to_bits() == value.to_bits()
                && let Ok(index) = usize::try_from(code)
                && let Some(entry) = cache.get_mut(index)
            {
                if entry[3] == 0 {
                    *entry = resolve()?;
                }
                Ok(*entry)
            } else {
                resolve()
            }
        };
        // Bound column scratch independently of the viewport. A u32::MAX
        // column is outside even the widest representable source.
        let mut columns = [u32::MAX; 1024];
        for left in (0..stride).step_by(columns.len()) {
            let count = columns.len().min(stride - left);
            let tile = columns.get_mut(..count).ok_or(RasterError::Extent)?;
            for (at, column) in tile.iter_mut().enumerate() {
                let x = u32::try_from(left + at).map_err(|_| RasterError::Extent)?;
                let css = css_of(x, width, width, self.dpr)?;
                let point = map.apply(Pt::new(css, 0.0, 0.0));
                *column =
                    texel_of(point.x + INDEX_TO_IMAGE_CENTRE, grid.source[0]).unwrap_or(u32::MAX);
            }
            // A contiguous source span can be zipped directly with the
            // destination, without a bounds check or run search per sample.
            let repeat = tile.chunk_by(|a, b| a == b).next().map_or(1, <[u32]>::len);
            let contiguous = tile
                .first()
                .copied()
                .filter(|&first| {
                    first != u32::MAX
                        && count.is_multiple_of(repeat)
                        && tile.iter().enumerate().all(|(i, &x)| {
                            x != u32::MAX
                                && x.checked_sub(first).and_then(|n| usize::try_from(n).ok())
                                    == Some(i / repeat)
                        })
                })
                .and_then(|x| usize::try_from(x).ok());
            let mut previous = None;
            for (y, row) in (0..height).zip(pixels.chunks_exact_mut(stride)) {
                let segment = row.get_mut(left..left + count).ok_or(RasterError::Extent)?;
                let css = css_of(y, height, height, self.dpr)?;
                let point = map.apply(Pt::new(0.0, css, 0.0));
                let Some(source_y) = texel_of(point.y + INDEX_TO_IMAGE_CENTRE, grid.source[1])
                else {
                    segment.fill(OPAQUE_BLACK);
                    continue;
                };
                if let Some((last, bytes)) = previous
                    && last == source_y
                {
                    segment.copy_from_slice(bytes);
                    continue;
                }
                let start = pixel_index(0, source_y, grid.source[0])?;
                if let Some(first) = contiguous {
                    let offset = start + first;
                    let source = stored
                        .get(offset..offset + count / repeat)
                        .ok_or(RasterError::Length)?;
                    if repeat == 1 {
                        for (dest, sample) in segment.iter_mut().zip(source) {
                            *dest = shade(sample)?;
                        }
                    } else {
                        for (dest, sample) in segment.chunks_exact_mut(repeat).zip(source) {
                            dest.fill(shade(sample)?);
                        }
                    }
                    previous = Some((source_y, &segment[..]));
                    continue;
                }
                let mut remaining = &mut segment[..];
                for run in tile.chunk_by(|a, b| a == b) {
                    let (dest, rest) = remaining.split_at_mut(run.len());
                    remaining = rest;
                    let rgba = match run.first().copied() {
                        Some(u32::MAX) | None => OPAQUE_BLACK,
                        Some(x) => {
                            let offset = usize::try_from(x).map_err(|_| RasterError::Extent)?;
                            shade(stored.get(start + offset).ok_or(RasterError::Length)?)?
                        }
                    };
                    dest.fill(rgba);
                }
                previous = Some((source_y, &segment[..]));
            }
        }
        Ok(())
    }

    fn write_mono(
        &mut self,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        if stored.len() != pixel_count(source)? {
            return Err(RasterError::Length);
        }
        if self.interpolation == Interpolation::Linear {
            return self.write_mono_linear(presentation, stored, source, target, map, out);
        }
        let table = match presentation.colormap() {
            Colormap::Grey => &self.grey,
            Colormap::Stops => &self.stops,
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);
        let mask = self.mask.as_ref();
        self.shade(source, target, map, out, |texel| {
            // F-247. The mask substitutes after the colormap, so its value
            // never passes through the preset table and the user's invert
            // toggle never reaches it.
            if let Some(mask) = mask {
                let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
                if let Some(display) = mask.display_value(pixel) {
                    let [r, g, b] = crate::colour::mask_display_bytes(display);
                    return Ok([r, g, b, 255]);
                }
            }
            rgba_of_preset(table, chain, stored, texel, ramp)
        })
    }

    fn write_color(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        if self.interpolation == Interpolation::Linear {
            return self.write_color_linear(source, target, map, out);
        }
        let scratch = &self.rgb_scratch;
        let mask = self.mask.as_ref();
        self.shade(source, target, map, out, |texel| {
            // F-247. The mask substitutes after the palette stage, at the
            // final display byte, so it is never tinted by the palette.
            if let Some(mask) = mask {
                let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
                if let Some(display) = mask.display_value(pixel) {
                    let [r, g, b] = crate::colour::mask_display_bytes(display);
                    return Ok([r, g, b, 255]);
                }
            }
            let rgb = scratch.get(texel).copied().unwrap_or(Rgb::BLACK);
            Ok(rgba_from_rgb(rgb))
        })
    }

    fn write_mono_linear(
        &mut self,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        // F-247. A masked Stops frame blends post-colormap channels: the
        // display-float blend below would feed the mask value through the
        // preset table, which tints a grey 128 mask to the Stops colour at
        // 128. PS3.4 N.2's order note keeps the shutter a display value.
        if self.mask.is_some()
            && let Colormap::Stops = presentation.colormap()
        {
            return self.write_mono_linear_colour_domain(
                presentation,
                stored,
                source,
                target,
                map,
                out,
            );
        }
        // F-246. The corners are read per target pixel through the chain, the
        // per-corner reading `display_at` already performs, so no full display
        // plane is materialized and the draw needs no source reservation. The
        // Grey mask substitution moved into that corner read: a masked texel
        // contributes its own display byte in the chain's output space, the
        // post-inversion P-value, so the preset table after the blend
        // addresses the substituted value the way AC21's edge pins.
        let ramp = crate::colour::linear_byte_ramp(presentation.chain());
        let mut y = 0_u32;
        while y < target[1] {
            let css_y = css_of(y, target[1], self.device[1], self.dpr)?;
            let mut x = 0_u32;
            while x < target[0] {
                let css_x = css_of(x, target[0], self.device[0], self.dpr)?;
                let rgba = match self.blended_display_per_corner(
                    presentation,
                    stored,
                    source,
                    map,
                    css_x,
                    css_y,
                )? {
                    None => OPAQUE_BLACK,
                    Some(display) => {
                        let table = match presentation.colormap() {
                            Colormap::Grey => &self.grey,
                            Colormap::Stops => &self.stops,
                        };
                        let rgb =
                            crate::colour::preset_rgb(table, presentation.chain(), display, ramp)
                                .map_err(|error| match error {
                                ColourLutError::Length => RasterError::Length,
                                ColourLutError::Unavailable => RasterError::Unavailable,
                            })?;
                        rgba_from_rgb(rgb)
                    }
                };
                write_pixel(out, pixel_index(x, y, target[0])?, rgba)?;
                x = x.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
        Ok(())
    }

    fn write_color_linear(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        let pixels = pixel_count(source)?;
        if self.rgb_scratch.len() < pixels {
            return Err(RasterError::Extent);
        }
        // F-246. The channels blend per corner straight from the prepared
        // colour scratch. A masked texel substitutes its own final display
        // RGB at blend time, so the mask value is never colormapped and
        // never user-inverted.
        let scratch = &self.rgb_scratch;
        let mask = self.mask.as_ref();
        let shutter = mask
            .and_then(|mask| mask.shutter_display())
            .map(crate::colour::mask_display_bytes);
        let overlay = mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display()));
        let dpr = self.dpr;
        let device = self.device;
        let mut y = 0_u32;
        while y < target[1] {
            let css_y = css_of(y, target[1], device[1], dpr)?;
            let mut x = 0_u32;
            while x < target[0] {
                let css_x = css_of(x, target[0], device[0], dpr)?;
                let (sample_x, sample_y) = centre_sample(map, css_x, css_y);
                let channel = |plane: usize, column: u32, row: u32| -> Option<f32> {
                    let texel = pixel_index(column, row, source[0]).ok()?;
                    let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
                    if let Some(hit) = mask.and_then(|mask| mask.hit(pixel)) {
                        // A hit names a present mask, so both triples exist.
                        let bytes = match hit {
                            MaskHit::Shutter => shutter.unwrap_or(overlay.unwrap_or([0, 0, 0])),
                            MaskHit::Overlay => overlay.unwrap_or([0, 0, 0]),
                        };
                        return Some(bytes.get(plane).map_or(0.0, |byte| f32::from(*byte)));
                    }
                    let rgb = scratch.get(texel).copied()?;
                    Some(match plane {
                        0 => rgb.r,
                        1 => rgb.g,
                        _ => rgb.b,
                    })
                };
                let blended = |plane: usize| -> Result<Option<f32>, RasterError> {
                    match blend_points(source[0], source[1], sample_x, sample_y, |column, row| {
                        channel(plane, column, row)
                    }) {
                        Ok(value) => Ok(Some(value)),
                        Err(InterpolationError::Outside) => Ok(None),
                        Err(InterpolationError::Unavailable) => Err(RasterError::Unavailable),
                    }
                };
                let red = blended(0)?;
                let green = blended(1)?;
                let blue = blended(2)?;
                let rgba = match (red, green, blue) {
                    (Some(r), Some(g), Some(b)) => rgba_from_rgb(Rgb { r, g, b }),
                    _ => OPAQUE_BLACK,
                };
                write_pixel(out, pixel_index(x, y, target[0])?, rgba)?;
                x = x.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
        Ok(())
    }

    /// The masked Stops linear draw, F-247.
    ///
    /// Visible texels are colormapped to RGB first, then the channels
    /// blend per corner through [`Self::write_color_linear`], the same
    /// path the colour route uses, matching the colour route's
    /// substitution order. The display floats the chain produced
    /// are read for the visible texels only, so [`Self::fill_display`]'s
    /// own mask substitution does not run here, and the pipeline's own
    /// rounding is the only rounding an image texel keeps. The preset table
    /// runs once per visible texel and never on a mask value.
    ///
    /// The draw reads one display plane, the `pixels` floats
    /// [`Self::fill_display`] fills. Where the plane-based tail this
    /// function replaced refused [`RasterError::Extent`] until `3 * pixels`
    /// display floats were reserved, this draw needs `pixels`, so it now
    /// draws where the old tail refused with one to three pixel counts of
    /// display scratch. The drawn pixels are the ones the old tail would
    /// have drawn, so the pixels are unchanged and only the `Extent` refusal
    /// is narrower.
    fn write_mono_linear_colour_domain(
        &mut self,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        let pixels = stored.len();
        self.fill_display(presentation, stored)?;
        if self.rgb_scratch.len() < pixels {
            return Err(RasterError::Extent);
        }
        {
            let mask = self.mask.as_ref();
            let chain = presentation.chain();
            let table = &self.stops;
            let ramp = crate::colour::linear_byte_ramp(chain);
            let floats = &*self.display_scratch;
            let scratch = &mut self.rgb_scratch;
            for (index, slot) in scratch.iter_mut().take(pixels).enumerate() {
                let pixel = u32::try_from(index).unwrap_or(u32::MAX);
                // The masked texel's RGB is substituted at blend time in
                // [`Self::write_color_linear`], so the stale scratch byte
                // left here is never read and the preset table never runs
                // on a mask value.
                if mask.and_then(|mask| mask.hit(pixel)).is_some() {
                    continue;
                }
                let display = floats.get(index).copied().unwrap_or(0.0);
                let rgb =
                    crate::colour::preset_rgb(table, chain, display, ramp).map_err(|error| {
                        match error {
                            ColourLutError::Length => RasterError::Length,
                            ColourLutError::Unavailable => RasterError::Unavailable,
                        }
                    })?;
                *slot = rgb;
            }
        }
        // The same per-corner colour blend the RGB route uses. A masked
        // texel substitutes its own final display RGB inside
        // [`Self::write_color_linear`], so the substitution the plane path
        // performed in `fill_rgb_planes` happens at blend time here, and
        // the second and third display planes are never needed.
        self.write_color_linear(source, target, map, out)
    }

    fn display_linear(
        &self,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        pixel: [u32; 2],
    ) -> Result<Option<f32>, RasterError> {
        if pixel[0] >= target[0] || pixel[1] >= target[1] {
            return Err(RasterError::Extent);
        }
        let css_x = css_of(pixel[0], target[0], self.device[0], self.dpr)?;
        let css_y = css_of(pixel[1], target[1], self.device[1], self.dpr)?;
        let (x, y) = centre_sample(map, css_x, css_y);
        let blended = blend_points(source[0], source[1], x, y, |column, row| {
            let texel = pixel_index(column, row, source[0]).ok()?;
            display_of(presentation, stored, texel).ok()
        });
        match blended {
            Ok(value) => Ok(Some(value)),
            Err(InterpolationError::Outside) => Ok(None),
            Err(InterpolationError::Unavailable) => Err(RasterError::Unavailable),
        }
    }

    /// One target pixel's blended Grey display value, sampled per corner.
    ///
    /// F-246's remote monochrome path. The four corner values are the chain's
    /// own display floats read through [`display_of`] at blend time, the same
    /// per-corner reading [`Self::display_linear`] performs, so no full
    /// display plane is materialized. A masked Grey texel substitutes its own
    /// mask display byte in the chain's output space, the post-inversion
    /// P-value the plane-based draw used to write before its blend, so the
    /// mask value never passes through the preset table. The weights and
    /// their evaluation order are [`blend_points`]' alone.
    fn blended_display_per_corner(
        &self,
        presentation: &Presentation,
        stored: &[Stored],
        source: [u32; 2],
        map: &Transform<Canvas, Index>,
        css_x: f64,
        css_y: f64,
    ) -> Result<Option<f32>, RasterError> {
        let (x, y) = centre_sample(map, css_x, css_y);
        let mask = self.mask.as_ref();
        let shutter = mask
            .and_then(|mask| mask.shutter_display())
            .map(crate::colour::mask_display_bytes);
        let overlay = mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display()));
        let blended = blend_points(source[0], source[1], x, y, |column, row| {
            let texel = pixel_index(column, row, source[0]).ok()?;
            let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
            if let Some(hit) = mask.and_then(|mask| mask.hit(pixel)) {
                // A hit names a present mask, so both byte triples exist.
                let bytes = match hit {
                    MaskHit::Shutter => shutter.unwrap_or(overlay.unwrap_or([0, 0, 0])),
                    MaskHit::Overlay => overlay.unwrap_or([0, 0, 0]),
                };
                return Some(f32::from(bytes[0]));
            }
            display_of(presentation, stored, texel).ok()
        });
        match blended {
            Ok(value) => Ok(Some(value)),
            Err(InterpolationError::Outside) => Ok(None),
            Err(InterpolationError::Unavailable) => Err(RasterError::Unavailable),
        }
    }

    fn fill_display(
        &mut self,
        presentation: &Presentation,
        stored: &[Stored],
    ) -> Result<(), RasterError> {
        if self.display_scratch.len() < stored.len() {
            return Err(RasterError::Extent);
        }
        let chain = presentation.chain();
        for (index, sample) in stored.iter().copied().enumerate() {
            let Some(slot) = self.display_scratch.get_mut(index) else {
                return Err(RasterError::Length);
            };
            *slot = chain.apply(sample).0;
        }
        Ok(())
    }

    fn shade(
        &self,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
        mut rgba_of: impl FnMut(usize) -> Result<[u8; 4], RasterError>,
    ) -> Result<(), RasterError> {
        let mut y = 0_u32;
        while y < target[1] {
            let css_y = css_of(y, target[1], self.device[1], self.dpr)?;
            let mut x = 0_u32;
            while x < target[0] {
                let css_x = css_of(x, target[0], self.device[0], self.dpr)?;
                let rgba = match self.sample_at(source, map, css_x, css_y)? {
                    None => OPAQUE_BLACK,
                    Some(texel) => rgba_of(texel)?,
                };
                write_pixel(out, pixel_index(x, y, target[0])?, rgba)?;
                x = x.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
        Ok(())
    }

    fn texel(
        &self,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        pixel: [u32; 2],
    ) -> Result<Option<usize>, RasterError> {
        if pixel[0] >= target[0] || pixel[1] >= target[1] {
            return Err(RasterError::Extent);
        }
        let css_x = css_of(pixel[0], target[0], self.device[0], self.dpr)?;
        let css_y = css_of(pixel[1], target[1], self.device[1], self.dpr)?;
        self.sample_at(source, map, css_x, css_y)
    }

    /// The raster's own Canvas-to-Index map for one view and source extent.
    ///
    /// F-203's tier C background pass builds this once per draw and reads
    /// each device pixel's source texel through [`Self::source_texel_on`],
    /// instead of rebuilding the map for every device pixel.
    ///
    /// # Errors
    ///
    /// [`RasterError::Singular`] when the view is singular.
    pub(crate) fn source_texel_map(
        view: &View,
        source: [u32; 2],
    ) -> Result<Transform<Canvas, Index>, RasterError> {
        index_map(view, source)
    }

    /// The source texel one target pixel samples, against a map
    /// [`Self::source_texel_map`] already built.
    ///
    /// F-203's tier C background pass reads this after [`Self::raster_into`],
    /// so the absent-texel byte lands where the raster itself put the sample
    /// and no second mapping is written. `None` when the pixel samples
    /// outside the source grid. Nearest only: the caller refuses a linear
    /// raster before any draw.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when `pixel` is outside `target`.
    pub(crate) fn source_texel_on(
        &self,
        map: &Transform<Canvas, Index>,
        source: [u32; 2],
        target: [u32; 2],
        pixel: [u32; 2],
    ) -> Result<Option<usize>, RasterError> {
        self.texel(source, target, map, pixel)
    }

    fn sample_at(
        &self,
        source: [u32; 2],
        map: &Transform<Canvas, Index>,
        css_x: f64,
        css_y: f64,
    ) -> Result<Option<usize>, RasterError> {
        let index = map.apply(Pt::<Canvas>::new(css_x, css_y, 0.0));
        let Some(column) = texel_of(index.x + INDEX_TO_IMAGE_CENTRE, source[0]) else {
            return Ok(None);
        };
        let Some(row) = texel_of(index.y + INDEX_TO_IMAGE_CENTRE, source[1]) else {
            return Ok(None);
        };
        Ok(Some(pixel_index(column, row, source[0])?))
    }
}

/// Three display bytes per pixel, `R G B` row major, for one band of rows.
///
/// F-239. The same accept, map and byte steps as
/// [`CpuRaster::raster_color_into`], with no view, no resampling and no
/// generation, and `window` applied per channel between the map and the byte
/// step, which is deviation D-29's place for it. `stored` is the band's
/// samples for the resolved colour space and `out` is three bytes for each of
/// its pixels, so a band is `out.len() / 3` pixels and must be whole rows of
/// `columns`. `scratch` is grown to the band when it is smaller and is never
/// shrunk, so a caller drawing a frame band by band allocates once.
///
/// # Errors
///
/// Nothing is written to `out` on any refusal.
/// [`RasterError::Unavailable`] for [`RasterColor::Unsupported`], or a stored
/// colour sample that is not a display byte after the transform's sample
/// scale. [`RasterError::OutputLength`] when `out` is not three bytes per
/// pixel. [`RasterError::Extent`] for an empty band, zero columns, a band
/// that is not whole rows, or scratch that cannot be reserved.
/// [`RasterError::Length`] when `stored` is not the band for the resolved
/// space.
pub fn colour_bytes_into(
    color: RasterColor<'_>,
    window: &ColourWindow,
    stored: &[Stored],
    columns: u32,
    scratch: &mut Vec<Rgb>,
    out: &mut [u8],
) -> Result<(), RasterError> {
    let transform = match color {
        RasterColor::Unsupported => return Err(RasterError::Unavailable),
        RasterColor::Supported(accepted) => accepted.transform,
    };
    if !out.len().is_multiple_of(3) {
        return Err(RasterError::OutputLength);
    }
    let pixels = out.len() / 3;
    let columns = usize::try_from(columns).map_err(|_| RasterError::Extent)?;
    if pixels == 0 || columns == 0 || !pixels.is_multiple_of(columns) {
        return Err(RasterError::Extent);
    }
    transform
        .accept_source(stored, pixels, columns)
        .map_err(color_error)?;
    if !stored_colour_is_a_display_byte(transform, stored) {
        return Err(RasterError::Unavailable);
    }
    if scratch.len() < pixels {
        scratch
            .try_reserve_exact(pixels - scratch.len())
            .map_err(|_| RasterError::Extent)?;
        scratch.resize(pixels, Rgb::BLACK);
    }
    let destination = scratch.get_mut(..pixels).ok_or(RasterError::Extent)?;
    map_colour(transform, window, stored, destination, columns)?;
    for (rgb, bytes) in destination.iter().zip(out.chunks_exact_mut(3)) {
        bytes.copy_from_slice(&rgb_bytes(*rgb));
    }
    Ok(())
}

/// Stage-4 output bytes for one band of already-converted RGB.
///
/// F-241's folder converted-frame foundation. The input is raw stage-4
/// output, the same values `map_video_planes` produced and a converted cache
/// holds: they can be negative, above 255, and they stay raw until a display
/// draw. This entry applies no colour conversion, rescale, palette or ICC
/// step, because the converted route has none: the geometry-free counterpart
/// of [`CpuRaster::raster_converted_rgb_into`], sharing that entry's window
/// owner and this module's one byte sink, `byte_from_channel`, which stays
/// the only clip. No second window, rounding or clamp formula exists here.
///
/// `rgb` is the band's raw triples, row major, and stays immutable: the
/// window runs on a copy in `scratch`, the caller's existing RGB scratch,
/// so a cached frame's RGB is never mutated by a draw. `out` is three bytes
/// for each input pixel. Every check runs before the first output write:
/// the output length, the nonempty whole-row extent and the checked size,
/// then the scratch admission, then finiteness of every channel of the
/// displayed band. A refusal leaves `out` untouched.
///
/// Finite values below 0 and above 255 are not refused: they are the
/// overshoot the window and the byte sink exist to place. A channel that is
/// not finite is refused here rather than silently drawn black, which is
/// the shared sink's own non-finite policy and not this entry's.
///
/// # Errors
///
/// [`RasterError::OutputLength`] when `out` is not exactly three bytes per
/// input pixel. [`RasterError::Extent`] when the band is empty, `columns`
/// is zero, the band is not whole rows of `columns`, the checked size
/// overflows, or the scratch cannot be reserved. [`RasterError::Unavailable`]
/// when any channel of the band is not finite.
pub fn converted_rgb_bytes_into(
    window: &ColourWindow,
    rgb: &[Rgb],
    columns: u32,
    scratch: &mut Vec<Rgb>,
    out: &mut [u8],
) -> Result<(), RasterError> {
    let expected = rgb.len().checked_mul(3).ok_or(RasterError::Extent)?;
    if out.len() != expected {
        return Err(RasterError::OutputLength);
    }
    let columns = usize::try_from(columns).map_err(|_| RasterError::Extent)?;
    if rgb.is_empty() || columns == 0 || !rgb.len().is_multiple_of(columns) {
        return Err(RasterError::Extent);
    }
    if scratch.len() < rgb.len() {
        scratch
            .try_reserve_exact(rgb.len() - scratch.len())
            .map_err(|_| RasterError::Extent)?;
        scratch.resize(rgb.len(), Rgb::BLACK);
    }
    if !rgb
        .iter()
        .all(|pixel| pixel.r.is_finite() && pixel.g.is_finite() && pixel.b.is_finite())
    {
        return Err(RasterError::Unavailable);
    }
    if window.is_identity() {
        // The admission above proved the cached channels finite. Leave the
        // cached RGB immutable and quantize it directly without a copy.
        for (pixel, bytes) in rgb.iter().zip(out.chunks_exact_mut(3)) {
            bytes.copy_from_slice(&[
                finite_channel_byte(pixel.r),
                finite_channel_byte(pixel.g),
                finite_channel_byte(pixel.b),
            ]);
        }
    } else {
        let destination = scratch.get_mut(..rgb.len()).ok_or(RasterError::Extent)?;
        destination.copy_from_slice(rgb);
        window.apply_in_place(destination);
        for (pixel, bytes) in destination.iter().zip(out.chunks_exact_mut(3)) {
            bytes.copy_from_slice(&rgb_bytes(*pixel));
        }
    }
    Ok(())
}

/// Stage 4, then the colour window, into caller-provided RGB.
///
/// The map step both colour entries share. [`CpuRaster::raster_color_into`]
/// passes [`ColourWindow::initial`], which is skipped, so its frame is the
/// stage 4 output as it was before F-239.
fn map_colour(
    transform: &ColorTransform,
    window: &ColourWindow,
    stored: &[Stored],
    destination: &mut [Rgb],
    columns: usize,
) -> Result<(), RasterError> {
    transform
        .map_into(stored, destination, columns)
        .map_err(color_error)?;
    window.apply_in_place(destination);
    Ok(())
}

fn interleaved_native_rgb() -> Result<ColorTransform, RasterError> {
    let layout = match SampleLayout::new(
        3,
        PhotometricInterpretation::Rgb,
        Some(PlanarConfiguration::Interleaved),
    ) {
        Ok(layout) => layout,
        Err(_) => return Err(RasterError::Unavailable),
    };
    ColorTransform::resolve(
        layout,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )
    .map_err(|_| RasterError::Unavailable)
}

fn preset_tables() -> Result<(ColourLut, ColourLut), RasterError> {
    let photometric = PhotometricInterpretation::Monochrome2;
    let grey =
        ColourLut::preset(PresetId::Grey, photometric).map_err(|_| RasterError::Unavailable)?;
    let stops =
        ColourLut::preset(PresetId::Stops, photometric).map_err(|_| RasterError::Unavailable)?;
    Ok((grey, stops))
}

fn index_map(view: &View, source: [u32; 2]) -> Result<Transform<Canvas, Index>, RasterError> {
    view.canvas_to_index(source[0], source[1])
        .map_err(|error| match error {
            CoordinateError::Singular => RasterError::Singular,
        })
}

/// Centre-origin coordinate. Index space already puts `0` on the texel centre.
fn centre_sample(map: &Transform<Canvas, Index>, css_x: f64, css_y: f64) -> (f32, f32) {
    let index = map.apply(Pt::<Canvas>::new(css_x, css_y, 0.0));
    (
        ocelli_viewport::view::f32_from_f64(index.x),
        ocelli_viewport::view::f32_from_f64(index.y),
    )
}

fn display_of(
    presentation: &Presentation,
    stored: &[Stored],
    texel: usize,
) -> Result<f32, RasterError> {
    let sample = stored.get(texel).copied().ok_or(RasterError::Length)?;
    Ok(presentation.chain().apply(sample).0)
}

fn rgba_of_preset(
    table: &ColourLut,
    chain: &LutChain,
    stored: &[Stored],
    texel: usize,
    ramp: bool,
) -> Result<[u8; 4], RasterError> {
    let sample = stored.get(texel).copied().ok_or(RasterError::Length)?;
    let mut rgb = [Rgb::BLACK];
    table
        .map_preset(chain, &[sample], &mut rgb, ramp)
        .map_err(|error| match error {
            ColourLutError::Length => RasterError::Length,
            ColourLutError::Unavailable => RasterError::Unavailable,
        })?;
    Ok(rgba_from_rgb(rgb.first().copied().unwrap_or(Rgb::BLACK)))
}

fn rgba_from_rgb(rgb: Rgb) -> [u8; 4] {
    let [r, g, b] = rgb_bytes(rgb);
    [r, g, b, 255]
}

/// The byte step both colour entries share.
fn rgb_bytes(rgb: Rgb) -> [u8; 3] {
    [
        byte_from_channel(rgb.r),
        byte_from_channel(rgb.g),
        byte_from_channel(rgb.b),
    ]
}

/// Whether every stored colour sample enters stage 4 as a display byte.
///
/// The test is on the value after the transform's F-239 sample scale, which
/// is the value stage 4 reads, so a 12-bit sample of 4095 is accepted as 255
/// and an unscaled 4095 is refused. A palette was checked when it was
/// accepted, and its stored value is an index rather than a sample.
///
/// Public so the folder viewer's display draw runs the same admission the
/// source-size colour draw runs, beside [`byte_from_channel`], the one byte
/// sink both paths share.
#[must_use]
pub fn stored_colour_is_a_display_byte(transform: &ColorTransform, stored: &[Stored]) -> bool {
    if transform.palette().is_some() {
        return true;
    }
    let scale = transform.sample_scale();
    stored
        .iter()
        .all(|sample| (0.0..=255.0).contains(&scale.apply(sample.0)))
}

fn color_error(error: PixelError) -> RasterError {
    match error {
        PixelError::SourceLength
        | PixelError::DestinationLength
        | PixelError::SubsampledChromaAlignment
        | PixelError::LengthOverflow => RasterError::Length,
        _ => RasterError::Unavailable,
    }
}

/// Device centre of one target pixel, then one division by the device pixel ratio.
///
/// The centre is `(pixel + 0.5) * device / target`. Equal extents skip that
/// ratio and stay on `pixel + 0.5`. That value is exact for every `u32`.
fn css_of(pixel: u32, target: u32, device: u32, dpr: f64) -> Result<f64, RasterError> {
    let target_f = f64_from_u32(target);
    if target_f.to_bits() == 0.0_f64.to_bits() {
        return Err(RasterError::Extent);
    }
    let device_center = if device == target {
        f64_from_u32(pixel) + 0.5
    } else {
        (f64_from_u32(pixel) + 0.5) * f64_from_u32(device) / target_f
    };
    css_from_device(device_center, dpr).map_err(|_| RasterError::Canvas)
}

/// The texel one corner-origin image coordinate reads, F-194.
///
/// `image` is a corner-origin coordinate: `0` is the left (or top) edge of
/// texel `0`, not its centre. The answer is the texel whose extent contains
/// the coordinate, so a coordinate at or past `limit` reads nothing. A
/// negative or non-finite coordinate reads nothing too. The stack sampler
/// and the Nearest display provider both select their texel through this
/// one rule, so the corner-origin floor exists once.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn texel_of(image: f64, limit: u32) -> Option<u32> {
    if !image.is_finite() || image < 0.0 || image >= f64::from(limit) {
        return None;
    }
    // The finite 0 <= image < limit check uses an exact f64 representation of
    // the u32 limit. The cast fits, and truncation gives the floor here.
    Some(image as u32)
}

fn source_extent(source: [u32; 2]) -> Result<(), RasterError> {
    if source[0] == 0 || source[1] == 0 {
        Err(RasterError::Extent)
    } else {
        Ok(())
    }
}

fn pixel_count(extent: [u32; 2]) -> Result<usize, RasterError> {
    let width = usize::try_from(extent[0]).map_err(|_| RasterError::Extent)?;
    let height = usize::try_from(extent[1]).map_err(|_| RasterError::Extent)?;
    width.checked_mul(height).ok_or(RasterError::Extent)
}

fn pixel_index(x: u32, y: u32, columns: u32) -> Result<usize, RasterError> {
    let width = usize::try_from(columns).map_err(|_| RasterError::Extent)?;
    let column = usize::try_from(x).map_err(|_| RasterError::Extent)?;
    let row = usize::try_from(y).map_err(|_| RasterError::Extent)?;
    row.checked_mul(width)
        .and_then(|offset| offset.checked_add(column))
        .ok_or(RasterError::Extent)
}

fn write_pixel(out: &mut [u8], index: usize, rgba: [u8; 4]) -> Result<(), RasterError> {
    let start = index.saturating_mul(4);
    let Some(slot) = out.get_mut(start..start.saturating_add(4)) else {
        return Err(RasterError::OutputLength);
    };
    slot.copy_from_slice(&rgba);
    Ok(())
}

/// Nearest byte in `0..=255`. A tie picks the EVEN byte.
///
/// Round half to even is the operator's decision of 2026-11-07 in F-239's
/// plan. It is `Uint8ClampedArray`'s rule, so cornerstone3D 5.8.2 stores the
/// same byte for every colour channel it windows. It was "ties pick the
/// higher byte" until then. Tier C's monochrome draws reach this function
/// only with a preset table's own bytes, which are whole codes, so the
/// monochrome tie decision is the table address in `colour.rs` and not this.
///
/// The pinned standard library rounds to the nearest integer with ties to
/// even. A non-finite value produces zero. The saturating byte conversion
/// clips the rounded result to 0 through 255 and preserves every integer
/// in that interval exactly.
/// This final colour store leaves the monochrome table address unchanged.
///
/// F-246 slice A exposes this quantizer so the display provider uses the
/// same rule when it quantizes a blended channel.
pub fn byte_from_channel(value: f32) -> u8 {
    if value.is_finite() {
        finite_channel_byte(value)
    } else {
        0
    }
}

/// Round a finite channel before the saturating byte conversion. The cast
/// clips the integral result outside 0 through 255 and is exact inside it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn finite_channel_byte(value: f32) -> u8 {
    value.round_ties_even() as u8
}

fn f64_from_u32(value: u32) -> f64 {
    let high = u16::try_from(value >> 16).unwrap_or(0);
    let low = u16::try_from(value & 0xffff).unwrap_or(0);
    f64::from(high) * 65_536.0 + f64::from(low)
}

#[cfg(test)]
mod tests {
    use super::{
        ColourWindow, CpuRaster, RasterGrid, RasterQuality, Rgb, Stored, View, byte_from_channel,
        texel_of,
    };

    #[test]
    fn only_settled_nearest_grid_draw_bypasses_the_rgb_scratch() {
        for (interpolation, settled, uses_scratch) in
            [(0, true, false), (1, true, true), (0, false, true)]
        {
            let mut raster =
                CpuRaster::open(1.0, 1.0, 1.0).unwrap_or_else(|error| unreachable!("{error:?}"));
            assert!(raster.set_interpolation(interpolation).is_ok());
            assert!(raster.reserve_source(1, 1).is_ok());
            let quality = if settled {
                RasterQuality::Settled {
                    generation: raster.generation(),
                }
            } else {
                RasterQuality::Interacting
            };
            let pixel = Rgb {
                r: 12.0,
                g: 23.0,
                b: 34.0,
            };
            let mut out = [0; 4];
            assert!(
                raster
                    .raster_converted_rgb_into(
                        &View::new(),
                        &ColourWindow::initial(),
                        &[Stored(pixel.r), Stored(pixel.g), Stored(pixel.b)],
                        RasterGrid {
                            source: [1, 1],
                            target: [1, 1]
                        },
                        quality,
                        &mut out,
                    )
                    .is_ok()
            );
            assert_eq!(out, [12, 23, 34, 255]);
            let scratch = if uses_scratch { pixel } else { Rgb::BLACK };
            assert_eq!(raster.rgb_scratch.as_slice(), &[scratch]);
        }
    }

    #[test]
    fn nearest_texel_floors_at_integer_and_u32_limits() {
        let upper = f64::from(u32::MAX);
        for (point, limit, expected) in [
            (-0.0, 2, Some(0)),
            (0.0_f64.next_down(), 2, None),
            (0.0, 0, None),
            (1.0_f64.next_down(), 2, Some(0)),
            (1.0, 2, Some(1)),
            (1.0_f64.next_up(), 2, Some(1)),
            (2.0, 2, None),
            (upper.next_down(), u32::MAX, Some(u32::MAX - 1)),
            (upper, u32::MAX, None),
            (f64::NAN, u32::MAX, None),
            (f64::INFINITY, u32::MAX, None),
            (f64::NEG_INFINITY, u32::MAX, None),
        ] {
            assert_eq!(
                texel_of(point, limit),
                expected,
                "point {point}, limit {limit}"
            );
        }
    }

    #[test]
    fn non_finite_channels_keep_the_final_byte_policy() {
        // The existing store policy sends every non-finite value to zero.
        // Positive infinity distinguishes this from a saturating byte cast
        // or a clamp performed before the non-finite guard.
        for bits in [
            0x7f80_0000,
            0xff80_0000, // positive and negative infinity
            0x7fc0_0000,
            0xffc0_0000, // quiet NaNs, both signs
            0x7f80_0001,
            0xff80_0001, // nonzero signalling NaN payloads
        ] {
            assert_eq!(byte_from_channel(f32::from_bits(bits)), 0);
        }
        // IEEE-754 zeros, subnormals and finite endpoints.
        for bits in [0x0000_0000, 0x8000_0000, 0x0000_0001, 0x8000_0001] {
            assert_eq!(byte_from_channel(f32::from_bits(bits)), 0);
        }
        assert_eq!(byte_from_channel(f32::MAX), 255);
        assert_eq!(byte_from_channel(-f32::MAX), 0);
    }

    /// Nearest code, and a tie to the EVEN code, the operator's decision of
    /// 2026-11-07 in F-239's plan, which is `Uint8ClampedArray`'s rule and so
    /// cornerstone3D 5.8.2's for the colour bytes its CPU path stores. Tier C
    /// monochrome reaches this rule only with whole table bytes.
    ///
    /// ```text
    /// tie    0.5 -> 0    1.5 -> 2    2.5 -> 2    3.5 -> 4
    ///      127.5 -> 128  128.5 -> 128  253.5 -> 254  254.5 -> 254
    /// ```
    ///
    /// Each tie is paired with the float either side of it, which is not a tie
    /// and goes to the nearer code whatever the tie rule says.
    #[test]
    fn a_tie_rounds_to_the_even_channel_byte() {
        // (tie, the even code it stores, the code just below it, just above)
        for (tie, even, lower, upper) in [
            (0.5_f32, 0_u8, 0_u8, 1_u8),
            (1.5, 2, 1, 2),
            (2.5, 2, 2, 3),
            (3.5, 4, 3, 4),
            (127.5, 128, 127, 128),
            (128.5, 128, 128, 129),
            (253.5, 254, 253, 254),
            (254.5, 254, 254, 255),
        ] {
            assert_eq!(byte_from_channel(tie), even, "tie {tie}");
            let below = f32::from_bits(tie.to_bits() - 1);
            let above = f32::from_bits(tie.to_bits() + 1);
            assert_eq!(byte_from_channel(below), lower, "below {tie}");
            assert_eq!(byte_from_channel(above), upper, "above {tie}");
        }
        assert_eq!(byte_from_channel(1.0), 1);
        assert_eq!(byte_from_channel(254.6), 255);
        assert_eq!(byte_from_channel(-0.0), 0);
        assert_eq!(byte_from_channel(f32::NAN), 0);
        assert_eq!(byte_from_channel(-1.0), 0);
        assert_eq!(byte_from_channel(255.0), 255);
        assert_eq!(byte_from_channel(256.0), 255);
    }
}
