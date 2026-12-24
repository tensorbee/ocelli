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
use ocelli_viewport::presentation::{Colormap, Presentation, TableIdentity};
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

/// The lowest stored sample the preset value table keys, F-325.
///
/// The key range covers every signed 16-bit stored integer and every unsigned
/// 16-bit stored integer, so real CT stays on the table path. A stored sample
/// outside the range, or one that is not an exact integer, takes the chain
/// path in [`rgba_of_preset`].
const PRESET_KEY_MIN: i32 = -32_768;

/// One past the highest stored sample the preset value table keys, F-325.
const PRESET_KEY_MAX: i32 = 65_536;

/// Entries in one preset value table, F-325.
///
/// The table is addressed by an exact stored integer in
/// `[PRESET_KEY_MIN, PRESET_KEY_MAX)`, the same key the per-draw cache used.
/// One entry per key, so the length is the key range and not a size the caller
/// chooses. The range is 98,304 entries.
const PRESET_ENTRIES: usize = 98_304;

/// The key range is the table length. Checked at compile time so the two
/// constants cannot drift apart.
const _: () = assert!(PRESET_KEY_MAX - PRESET_KEY_MIN == 98_304);

/// `PRESET_KEY_MIN` as a table offset, `32,768`.
///
/// A compact word is a `u16`, so it is an exact stored integer in
/// `[0, 65,536)`. Its key is the value minus `PRESET_KEY_MIN`, which is
/// `word + PRESET_KEY_OFFSET`, and that is below [`PRESET_ENTRIES`] for every
/// `u16`, so the whole compact range is keyable. Checked at compile time so
/// the offset cannot drift from the range it encodes.
const PRESET_KEY_OFFSET: usize = 32_768;
// 32,768 fits an `i32`, so the cast cannot truncate.
#[allow(clippy::cast_possible_truncation)]
const _: () = assert!(PRESET_KEY_OFFSET as i32 + PRESET_KEY_MIN == 0);
const _: () = assert!(u16::MAX as usize + PRESET_KEY_OFFSET < PRESET_ENTRIES);

/// One resolved preset table entry, F-325.
///
/// `generation` names the table generation the entry was resolved under. A
/// presentation change advances the table generation in O(1), so the whole
/// 98,304-entry table is invalidated without being cleared. An entry whose
/// generation does not match is unresolved and is filled on first use.
#[derive(Clone, Copy, Debug)]
struct PresetEntry {
    generation: u32,
    rgba: [u8; 4],
}

impl PresetEntry {
    /// An entry no live table generation can match.
    const UNRESOLVED: Self = Self {
        generation: 0,
        rgba: [0_u8; 4],
    };
}

/// One generation word and four RGBA bytes per entry, 786,432 bytes for the
/// whole table. Checked at compile time so the memory cost cannot grow
/// silently.
const _: () = assert!(core::mem::size_of::<PresetEntry>() == 8);
const _: () = assert!(PRESET_ENTRIES * core::mem::size_of::<PresetEntry>() == 786_432);

/// Columns resolved at once by the settled Nearest monochrome draw.
///
/// The column map and the tile scans stay bounded independently of the
/// viewport, as the per-draw stack scratch did.
const COLUMN_TILE: usize = 1024;

/// Everything the settled Nearest monochrome draw derives from the view.
///
/// Rebuilt only when [`GeometryKey`] changes, so a frame that keeps the same view,
/// source grid, target extent, device extent and device pixel ratio reuses
/// the map, both per-axis maps and the tile scans. A changed key refills the
/// same buffers in place.
#[derive(Debug)]
struct MonoGeometry {
    /// Every input the derived values depend on.
    ///
    /// `None` while a rebuild is in progress and after one fails, so a
    /// partially filled geometry can never be mistaken for a current one.
    key: Option<GeometryKey>,
    /// Canvas CSS pixels to source index.
    map: Transform<Canvas, Index>,
    /// Whether each axis maps independently, so a column map serves all rows.
    aligned: bool,
    /// Source column for each target column, `u32::MAX` outside the image.
    columns: Vec<u32>,
    /// Source row for each target row, `u32::MAX` outside the image.
    rows: Vec<u32>,
    /// The column tiles and their run and contiguity scans.
    tiles: Vec<ColumnTile>,
}

/// The inputs [`MonoGeometry`] and [`LinearGeometry`] are pure functions of.
///
/// The view is compared as bits, so two views that differ only in a NaN
/// payload or a signed zero rebuild instead of sharing a map. The target and
/// device extents and the device pixel ratio are here because the column and
/// row maps are built from them, even though the Canvas-to-Index map is not.
/// One key serves both geometries because both derive from the same inputs,
/// so a reader has one invalidation rule to check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GeometryKey {
    view: [u64; 14],
    source: [u32; 2],
    target: [u32; 2],
    device: [u32; 2],
    dpr: u64,
}

impl GeometryKey {
    fn new(view: &View, source: [u32; 2], target: [u32; 2], device: [u32; 2], dpr: f64) -> Self {
        Self {
            view: view.cache_key(),
            source,
            target,
            device,
            dpr: dpr.to_bits(),
        }
    }
}

/// One bounded column tile and its precomputed scans.
#[derive(Debug, Clone, Copy)]
struct ColumnTile {
    /// First target column of the tile.
    left: usize,
    /// Columns in the tile.
    count: usize,
    /// Length of the tile's first run, the repeat of a contiguous tile.
    repeat: usize,
    /// First source column when the tile is a contiguous ascending span.
    contiguous: Option<usize>,
}

/// One axis's linear footprint, F-325.
///
/// The floor index `blend_points` chose, the fraction past it and whether the
/// neighbour past the floor is inside the image, which is that function's own
/// `optional_neighbour` answer. [`Self::OUTSIDE`] is an axis whose coordinate
/// leaves the image, so the pixel is absent.
///
/// F-325. The complement is `1.0 - fraction`, the one subtraction
/// [`blend_four`] performed per pixel and per channel before the weights. It
/// is computed where the footprint is, which is once per column and once per
/// row for an axis-aligned view, from the same `1.0` and the same fraction,
/// so the bits are the ones the subtraction produced in the loop.
#[derive(Debug, Clone, Copy)]
struct AxisFootprint {
    /// Floor index in source texels, `u32::MAX` when the axis is outside.
    index: u32,
    /// Fraction past `index`, zero when the axis is outside.
    fraction: f32,
    /// `1.0 - fraction`, the complement [`blend_four`] multiplies.
    complement: f32,
    /// Whether the fraction is non-zero, so `index + 1` is read too.
    neighbour: bool,
}

impl AxisFootprint {
    /// The absent answer: this axis samples outside the image.
    const OUTSIDE: Self = Self {
        index: u32::MAX,
        fraction: 0.0,
        complement: 1.0,
        neighbour: false,
    };

    /// Whether the axis has a source texel.
    const fn inside(self) -> bool {
        self.index != u32::MAX
    }
}

/// One monochrome draw's source samples.
///
/// [`MonoSource::Stored`] is the decoded `f32` plane every caller outside the
/// wasm session passes. [`MonoSource::Compact`] is the frame cache's compact
/// form, one exact unsigned integer in `0..=65535` per source pixel;
/// `f32::from(word)` is the value `CommittedFrame::restore_into` writes for
/// the same word, so a draw reads the identical sample either way and the
/// session needs no per-frame restore copy before it. The enum is a value,
/// so a caller may copy it beside the source it borrows.
#[derive(Clone, Copy, Debug)]
pub enum MonoSource<'a> {
    /// One stored sample per source pixel.
    Stored(&'a [Stored]),
    /// One exact unsigned integer sample in `0..=65535` per source pixel.
    Compact(&'a [u16]),
}

impl MonoSource<'_> {
    /// The sample count.
    #[must_use]
    pub fn len(&self) -> usize {
        match *self {
            Self::Stored(stored) => stored.len(),
            Self::Compact(words) => words.len(),
        }
    }

    /// Whether the source holds no sample.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The sample at `index`, exactly the value the compact restore writes.
    ///
    /// Inlined because the monochrome loops read one sample per pixel.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Stored> {
        match *self {
            Self::Stored(stored) => stored.get(index).copied(),
            Self::Compact(words) => words.get(index).map(|&word| Stored(f32::from(word))),
        }
    }
}

/// The four corner displays one target pixel blended, kept so the next pixel
/// can reuse them, F-325.
///
/// The aligned draw walks the target in row-major order, and a magnified
/// source advances by zero or one texel per target column, or retreats by one
/// on a horizontally flipped row. A pixel on the previous pixel's column has
/// the same four corners, and a pixel one column past it, or one column before
/// it on a mirrored row, shares two of them. Reusing the value a corner read already
/// produced is the same float in the same place, so the blend's bits cannot
/// move. The row, column and both neighbour flags are part of the entry,
/// because a corner value is a function of the texel index and whether that
/// axis read a neighbour at all.
#[derive(Debug, Clone, Copy)]
struct CornerCarry {
    /// Column floor index of the pixel that produced these corners.
    column: u32,
    /// Row floor index of that pixel.
    row: u32,
    /// Whether that pixel read a column neighbour.
    column_neighbour: bool,
    /// Whether that pixel read a row neighbour.
    row_neighbour: bool,
    /// Its four corners, in [`blend_four`]'s order.
    p00: f32,
    p10: f32,
    p01: f32,
    p11: f32,
}

/// One memoised chain output, F-325.
///
/// The linear monochrome draw reads up to four corners per target pixel, and
/// adjacent target pixels read the same source texels: at 1x a pixel's right
/// neighbour is the next pixel's left corner, and every row repeats the row
/// above. The chain's output is a pure function of the stored sample, so one
/// entry per source texel serves all four reads.
///
/// `epoch` names the draw the entry was resolved in. The stored samples are a
/// different plane every frame, so an entry from an earlier draw can never be
/// served, and the epoch advances in O(1) instead of clearing 4096 entries.
///
/// `texel` is the full source index, a `usize` rather than the `u32` the
/// mask's hit table takes, so two texels at or above 2^32 that share a slot
/// cannot be served each other's display. It is written first so the entry
/// stays one alignment unit: sixteen bytes on a 64-bit target, twelve on
/// wasm32.
#[derive(Debug, Clone, Copy)]
struct TexelDisplay {
    /// The full source texel index.
    texel: usize,
    /// The draw epoch the entry was resolved in.
    epoch: u32,
    /// The chain's display output for that texel's stored sample.
    display: f32,
}

impl TexelDisplay {
    /// An entry no live epoch can match.
    const EMPTY: Self = Self {
        texel: usize::MAX,
        epoch: 0,
        display: 0.0,
    };
}

/// Entries in one draw's corner memo, F-325.
///
/// A direct-mapped cache over the source texel index. The draw walks the
/// target in row-major order and reads a window of about two source rows, so
/// 4096 entries hold every texel the window touches for a source up to 2048
/// columns wide, and a collision only recomputes one chain call.
const DISPLAY_MEMO_ENTRIES: usize = 4096;

/// The texel-index mask, one less than a power of two.
const DISPLAY_MEMO_MASK: usize = DISPLAY_MEMO_ENTRIES - 1;

/// One texel index, one generation word and one display float per entry:
/// sixteen bytes native and twelve on wasm32, where `usize` is half the
/// width, so the memo is 65,536 bytes native and 49,152 in the browser.
/// Checked at compile time so the memory cost cannot grow silently.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(core::mem::size_of::<TexelDisplay>() == 16);
    assert!(DISPLAY_MEMO_ENTRIES * core::mem::size_of::<TexelDisplay>() == 65_536);
};

#[cfg(not(target_pointer_width = "64"))]
const _: () = {
    assert!(core::mem::size_of::<TexelDisplay>() == 12);
    assert!(DISPLAY_MEMO_ENTRIES * core::mem::size_of::<TexelDisplay>() == 49_152);
};

/// The linear monochrome draw's invariants, F-325.
///
/// One value per draw, so the per-pixel step reads the resolved preset
/// address, the chain, the source and the mask's two byte triples without
/// recomputing them.
struct LinearMono<'a> {
    /// The preset table's resolved address for this presentation.
    preset: crate::colour::PresetAddress<'a>,
    /// The chain the corner read applies.
    chain: &'a LutChain,
    /// The source samples, row major.
    samples: MonoSource<'a>,
    /// Source columns, the row stride of `samples`.
    width: usize,
    /// The frame's mask, when it has one.
    mask: Option<&'a PresentationMask>,
    /// The shutter's display bytes, read once.
    shutter: Option<[u8; 3]>,
    /// The overlay's display bytes, read once.
    overlay: Option<[u8; 3]>,
    /// The draw's corner memo, F-325.
    memo: &'a mut [TexelDisplay; DISPLAY_MEMO_ENTRIES],
    /// The epoch every entry this draw resolves is stamped with.
    epoch: u32,
    /// Whether consecutive target columns can share a corner, F-325.
    ///
    /// True when the geometry has a fractional column, which is where the
    /// corner reuse pays. A one-to-one settled draw reads one texel per pixel
    /// and shares nothing, so it skips the reuse and keeps the per-pixel cost
    /// it had before the cache.
    carry_enabled: bool,
    /// The corners the previous pixel blended, F-325.
    carry: Option<CornerCarry>,
}

/// The linear colour draw's invariants, F-325.
///
/// The same shape as [`LinearMono`], over the prepared RGB scratch.
struct LinearColor<'a> {
    /// The prepared stage-4 RGB, row major.
    scratch: &'a [Rgb],
    /// Source columns, the row stride of `scratch`.
    width: usize,
    /// The frame's mask, when it has one.
    mask: Option<&'a PresentationMask>,
    /// The shutter's display bytes, read once.
    shutter: Option<[u8; 3]>,
    /// The overlay's display bytes, read once.
    overlay: Option<[u8; 3]>,
}

impl LinearMono<'_> {
    /// One target pixel's RGBA from its two axis footprints, F-325.
    ///
    /// The four corners are read once each, through the same mask
    /// substitution the per-corner path performs, and blended by
    /// [`blend_four`], which is [`blend_points`]' weights and sum order. A
    /// corner whose axis fraction is zero contributes `0.0` with a zero
    /// weight, the value `optional_neighbour` returns. The blended display
    /// float then addresses the preset table, [`crate::colour::preset_rgba`].
    fn pixel(&mut self, column: AxisFootprint, row: AxisFootprint) -> Result<[u8; 4], RasterError> {
        if !column.inside() || !row.inside() {
            return Ok(OPAQUE_BLACK);
        }
        let base = usize::try_from(row.index).unwrap_or(0) * self.width
            + usize::try_from(column.index).unwrap_or(0);
        let carried = if self.carry_enabled { self.carry } else { None };
        let corners = match carried {
            Some(carry)
                if carry.row == row.index
                    && carry.row_neighbour == row.neighbour
                    && carry.column == column.index
                    && carry.column_neighbour == column.neighbour =>
            {
                (carry.p00, carry.p10, carry.p01, carry.p11)
            }
            Some(carry)
                if carry.row == row.index
                    && carry.row_neighbour == row.neighbour
                    && carry.column_neighbour
                    && column.neighbour
                    && carry.column.checked_add(1) == Some(column.index) =>
            {
                // The previous pixel's right corners are this pixel's left
                // ones. Only the two right corners are read.
                let p10 = self.corner(base + 1)?;
                let p11 = if row.neighbour {
                    self.corner(base + self.width + 1)?
                } else {
                    0.0
                };
                (carry.p10, p10, carry.p11, p11)
            }
            Some(carry)
                if carry.row == row.index
                    && carry.row_neighbour == row.neighbour
                    && carry.column_neighbour
                    && column.neighbour
                    && column.index.checked_add(1) == Some(carry.column) =>
            {
                // The mirrored case: a flip walks the source columns down, so
                // the previous pixel's left corners are this pixel's right
                // ones. Only the two left corners are read.
                let p00 = self.corner(base)?;
                let p01 = if row.neighbour {
                    self.corner(base + self.width)?
                } else {
                    0.0
                };
                (p00, carry.p00, p01, carry.p01)
            }
            _ => {
                let p00 = self.corner(base)?;
                let p10 = if column.neighbour {
                    self.corner(base + 1)?
                } else {
                    0.0
                };
                let p01 = if row.neighbour {
                    self.corner(base + self.width)?
                } else {
                    0.0
                };
                let p11 = if column.neighbour && row.neighbour {
                    self.corner(base + self.width + 1)?
                } else {
                    0.0
                };
                (p00, p10, p01, p11)
            }
        };
        let (p00, p10, p01, p11) = corners;
        if self.carry_enabled {
            self.carry = Some(CornerCarry {
                column: column.index,
                row: row.index,
                column_neighbour: column.neighbour,
                row_neighbour: row.neighbour,
                p00,
                p10,
                p01,
                p11,
            });
        }
        let display = blend_four(column, row, p00, p10, p01, p11);
        Ok(self.preset.rgba(display))
    }

    /// One corner's display float: a mask hit's own byte, or the chain's
    /// output for the stored sample.
    ///
    /// F-325. The chain's output is memoised per source texel, so the four
    /// corners of a pixel and the shared corners of adjacent pixels resolve
    /// it once. A memo entry is served only in the draw that stamped it, so a
    /// changed presentation or a changed source plane cannot be served a
    /// stale display float.
    fn corner(&mut self, texel: usize) -> Result<f32, RasterError> {
        // The mask's hit table is indexed by the source pixel it was built
        // for, so it keeps the narrowing it has always used. The memo below
        // keys the full index instead.
        let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
        if let Some(hit) = self.mask.and_then(|mask| mask.hit(pixel)) {
            // A hit names a present mask, so both byte triples exist.
            let bytes = match hit {
                MaskHit::Shutter => self.shutter.unwrap_or(self.overlay.unwrap_or([0, 0, 0])),
                MaskHit::Overlay => self.overlay.unwrap_or([0, 0, 0]),
            };
            return Ok(f32::from(bytes[0]));
        }
        let slot = texel & DISPLAY_MEMO_MASK;
        if let Some(entry) = self.memo.get(slot)
            && entry.epoch == self.epoch
            && entry.texel == texel
        {
            return Ok(entry.display);
        }
        let sample = self.samples.get(texel).ok_or(RasterError::Length)?;
        let display = self.chain.apply(sample).0;
        if let Some(entry) = self.memo.get_mut(slot) {
            *entry = TexelDisplay {
                texel,
                epoch: self.epoch,
                display,
            };
        }
        Ok(display)
    }
}

impl LinearColor<'_> {
    /// One target pixel's RGBA from its two axis footprints, F-325.
    ///
    /// The three channels are blended from the same four corners and the same
    /// weights, each channel through [`blend_four`], so its bits are the ones
    /// the three [`blend_points`] calls produced.
    fn pixel(&self, column: AxisFootprint, row: AxisFootprint) -> [u8; 4] {
        if !column.inside() || !row.inside() {
            return OPAQUE_BLACK;
        }
        let base = usize::try_from(row.index).unwrap_or(0) * self.width
            + usize::try_from(column.index).unwrap_or(0);
        let c00 = self.corner(base);
        let c10 = if column.neighbour {
            self.corner(base + 1)
        } else {
            Rgb::BLACK
        };
        let c01 = if row.neighbour {
            self.corner(base + self.width)
        } else {
            Rgb::BLACK
        };
        let c11 = if column.neighbour && row.neighbour {
            self.corner(base + self.width + 1)
        } else {
            Rgb::BLACK
        };
        let weights = BlendWeights::new(column, row);
        rgba_from_rgb(Rgb {
            r: weights.blend(c00.r, c10.r, c01.r, c11.r),
            g: weights.blend(c00.g, c10.g, c01.g, c11.g),
            b: weights.blend(c00.b, c10.b, c01.b, c11.b),
        })
    }

    /// One corner's prepared RGB, with the mask's own triple substituted.
    fn corner(&self, texel: usize) -> Rgb {
        let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
        if let Some(hit) = self.mask.and_then(|mask| mask.hit(pixel)) {
            let bytes = match hit {
                MaskHit::Shutter => self.shutter.unwrap_or(self.overlay.unwrap_or([0, 0, 0])),
                MaskHit::Overlay => self.overlay.unwrap_or([0, 0, 0]),
            };
            return Rgb {
                r: f32::from(bytes[0]),
                g: f32::from(bytes[1]),
                b: f32::from(bytes[2]),
            };
        }
        self.scratch.get(texel).copied().unwrap_or(Rgb::BLACK)
    }
}

impl MonoGeometry {
    /// Build the map and the per-axis maps for one key.
    ///
    /// The first build for a raster owns its buffers. A later key change
    /// reuses them through [`Self::rebuild`], so a pan, zoom or resize within
    /// the capacity the buffers already hold allocates nothing.
    ///
    /// # Errors
    ///
    /// [`RasterError::Singular`] when the view is singular,
    /// [`RasterError::Extent`] or [`RasterError::Canvas`] when a device
    /// centre is refused.
    fn build(
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
        key: GeometryKey,
    ) -> Result<Self, RasterError> {
        let (map, aligned) = view
            .canvas_to_index_with_axis_alignment(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        let mut geometry = Self {
            key: Some(key),
            map,
            aligned,
            columns: Vec::new(),
            rows: Vec::new(),
            tiles: Vec::new(),
        };
        let _ = geometry.fill(source, target, device, dpr)?;
        Ok(geometry)
    }

    /// Rebuild this geometry for a new key, reusing its buffers.
    ///
    /// Returns how many buffers had to grow beyond the capacity they already
    /// held. A buffer that already fits is cleared and refilled in place, so
    /// it allocates nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::build`].
    fn rebuild(
        &mut self,
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
        key: GeometryKey,
    ) -> Result<u32, RasterError> {
        let (map, aligned) = view
            .canvas_to_index_with_axis_alignment(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        self.key = None;
        self.map = map;
        self.aligned = aligned;
        let growths = self.fill(source, target, device, dpr)?;
        self.key = Some(key);
        Ok(growths)
    }

    /// Fill the per-axis maps and tile scans in place.
    ///
    /// `device` is the raster's device extent, as [`css_of`] reads it for a
    /// reduced interaction target, so the maps agree with the per-pixel draw
    /// whatever the target, not only when the target is the device.
    fn fill(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
    ) -> Result<u32, RasterError> {
        self.columns.clear();
        self.rows.clear();
        self.tiles.clear();
        if !self.aligned {
            return Ok(0);
        }
        let width = usize::try_from(target[0]).map_err(|_| RasterError::Extent)?;
        let height = usize::try_from(target[1]).map_err(|_| RasterError::Extent)?;
        let map = self.map;
        let mut growths = 0_u32;
        if width > self.columns.capacity() {
            growths = growths.saturating_add(1);
        }
        self.columns.resize(width, u32::MAX);
        for (x, column) in (0..target[0]).zip(self.columns.iter_mut()) {
            let css = css_of(x, target[0], device[0], dpr)?;
            let point = map.apply(Pt::new(css, 0.0, 0.0));
            *column = texel_of(point.x + INDEX_TO_IMAGE_CENTRE, source[0]).unwrap_or(u32::MAX);
        }
        if height > self.rows.capacity() {
            growths = growths.saturating_add(1);
        }
        self.rows.resize(height, u32::MAX);
        for (y, row) in (0..target[1]).zip(self.rows.iter_mut()) {
            let css = css_of(y, target[1], device[1], dpr)?;
            let point = map.apply(Pt::new(0.0, css, 0.0));
            *row = texel_of(point.y + INDEX_TO_IMAGE_CENTRE, source[1]).unwrap_or(u32::MAX);
        }
        let tile_count = width.div_ceil(COLUMN_TILE);
        if tile_count > self.tiles.capacity() {
            growths = growths.saturating_add(1);
        }
        for left in (0..width).step_by(COLUMN_TILE) {
            let count = COLUMN_TILE.min(width - left);
            let Some(tile) = self.columns.get(left..left + count) else {
                return Err(RasterError::Extent);
            };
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
            self.tiles.push(ColumnTile {
                left,
                count,
                repeat,
                contiguous,
            });
        }
        Ok(growths)
    }
}

/// Everything the linear draw derives from the view, F-325.
///
/// [`CpuRaster::linear_rows`]' per-axis footprints depend only on the view,
/// the source and target grids, the device extent and the device pixel ratio,
/// so they are resolved once per [`GeometryKey`] instead of once per frame.
/// A frame that keeps its view and extents reuses them, and a changed key
/// refills the same buffers in place, exactly as [`MonoGeometry`] does for
/// the settled Nearest draw.
///
/// A rotated inverse has no per-axis footprint: each pixel's coordinate is a
/// function of both its column and its row, so the buffers stay empty and
/// [`CpuRaster::linear_rows`] keeps the per-pixel `blend_points` call.
#[derive(Debug)]
struct LinearGeometry {
    /// Every input the derived values depend on.
    ///
    /// `None` while a rebuild is in progress and after one fails, so a
    /// partially filled geometry can never be mistaken for a current one.
    key: Option<GeometryKey>,
    /// Canvas CSS pixels to source index.
    map: Transform<Canvas, Index>,
    /// Whether each axis maps independently, so a column footprint serves all
    /// rows.
    aligned: bool,
    /// Whether any target column reads a column neighbour.
    ///
    /// A column whose fraction is zero reads one texel, so consecutive pixels
    /// cannot share a corner: the corner reuse in the linear monochrome draw
    /// is skipped for such a geometry, which is the settled one-to-one case.
    fractional_columns: bool,
    /// Footprint for each target column.
    columns: Vec<AxisFootprint>,
    /// Footprint for each target row.
    rows: Vec<AxisFootprint>,
}

impl LinearGeometry {
    /// Build the map and the per-axis footprints for one key.
    ///
    /// The first build for a raster owns its buffers. A later key change
    /// reuses them through [`Self::rebuild`], so a pan, zoom or resize within
    /// the capacity the buffers already hold allocates nothing.
    ///
    /// # Errors
    ///
    /// [`RasterError::Singular`] when the view is singular,
    /// [`RasterError::Extent`] or [`RasterError::Canvas`] when a device centre
    /// is refused.
    fn build(
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
        key: GeometryKey,
    ) -> Result<Self, RasterError> {
        let (map, aligned) = view
            .canvas_to_index_with_axis_alignment(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        let mut geometry = Self {
            key: Some(key),
            map,
            aligned,
            fractional_columns: false,
            columns: Vec::new(),
            rows: Vec::new(),
        };
        let _ = geometry.fill(source, target, device, dpr)?;
        Ok(geometry)
    }

    /// Rebuild this geometry for a new key, reusing its buffers.
    ///
    /// Returns how many buffers had to grow beyond the capacity they already
    /// held. A buffer that already fits is cleared and refilled in place, so
    /// it allocates nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::build`].
    fn rebuild(
        &mut self,
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
        key: GeometryKey,
    ) -> Result<u32, RasterError> {
        let (map, aligned) = view
            .canvas_to_index_with_axis_alignment(source[0], source[1])
            .map_err(|CoordinateError::Singular| RasterError::Singular)?;
        self.key = None;
        self.map = map;
        self.aligned = aligned;
        let growths = self.fill(source, target, device, dpr)?;
        self.key = Some(key);
        Ok(growths)
    }

    /// Fill the per-axis footprints in place.
    ///
    /// The coordinate and the floor are the ones [`CpuRaster::linear_rows`]
    /// computed per tile before this cache: the device centre through
    /// [`css_of`], the same map application with the other axis zero, the
    /// same narrowing and the same [`column_footprint`] or [`row_footprint`]
    /// call. A refused footprint is [`AxisFootprint::OUTSIDE`], the absent
    /// sample that draw answered with opaque black.
    fn fill(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        device: [u32; 2],
        dpr: f64,
    ) -> Result<u32, RasterError> {
        self.columns.clear();
        self.rows.clear();
        self.fractional_columns = false;
        if !self.aligned {
            return Ok(0);
        }
        let width = usize::try_from(target[0]).map_err(|_| RasterError::Extent)?;
        let height = usize::try_from(target[1]).map_err(|_| RasterError::Extent)?;
        let map = self.map;
        let mut growths = 0_u32;
        if width > self.columns.capacity() {
            growths = growths.saturating_add(1);
        }
        self.columns.resize(width, AxisFootprint::OUTSIDE);
        for (x, footprint) in (0..target[0]).zip(self.columns.iter_mut()) {
            let css_x = css_of(x, target[0], device[0], dpr)?;
            let index = map.apply(Pt::<Canvas>::new(css_x, 0.0, 0.0));
            let value = ocelli_viewport::view::f32_from_f64(index.x);
            *footprint = column_footprint(source[0], value).unwrap_or(AxisFootprint::OUTSIDE);
        }
        if height > self.rows.capacity() {
            growths = growths.saturating_add(1);
        }
        self.rows.resize(height, AxisFootprint::OUTSIDE);
        for (y, footprint) in (0..target[1]).zip(self.rows.iter_mut()) {
            let css_y = css_of(y, target[1], device[1], dpr)?;
            let index = map.apply(Pt::<Canvas>::new(0.0, css_y, 0.0));
            let value = ocelli_viewport::view::f32_from_f64(index.y);
            *footprint = row_footprint(source[1], value).unwrap_or(AxisFootprint::OUTSIDE);
        }
        self.fractional_columns = self.columns.iter().any(|footprint| footprint.neighbour);
        Ok(growths)
    }
}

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
    filter: Option<crate::filter::Filter>,
    display_scratch: Vec<f32>,
    /// The frame's presentation mask, set at accept time, PS3.3 C.9.2 and
    /// C.7.6.11. Applied after the colormap and never user-inverted. Held
    /// by reference count beside the session's and the cache entry's
    /// handles on the one accepted mask, F-247's review pass 1 ruling.
    mask: Option<Rc<PresentationMask>>,
    /// Value-to-RGBA entries for the preset table, one per exact stored
    /// integer in the key range, F-325. An entry whose generation is not
    /// [`Self::table_generation`] is unresolved and is filled on first use.
    /// The generation advances whenever the presentation the entries were
    /// resolved through changes, because every entry depends on the whole
    /// chain. Advancing it is O(1), so the 98,304-entry table is not cleared
    /// on a presentation change.
    ///
    /// `None` until the first monochrome draw that reads it, so a raster that
    /// only ever draws colour never allocates the 768 KiB table. The first
    /// allocation is this raster's initial preset reservation and is kept for
    /// the raster's lifetime, so no frame after the first allocates it.
    value_table: Option<Box<[PresetEntry; PRESET_ENTRIES]>>,
    /// The generation [`Self::value_table`]'s entries were resolved under.
    ///
    /// Starts at one, so [`PresetEntry::UNRESOLVED`] (generation zero) never
    /// matches a live generation. Wrapping back to zero clears the table and
    /// restarts at one, which keeps a wrapped entry from being served.
    table_generation: u32,
    /// The presentation [`Self::value_table`] was resolved through.
    ///
    /// A cheap identity rather than an owned [`Presentation`], because an
    /// owned one would clone the LUT data buffers. A LUT is named by its
    /// descriptor's process-wide unique identity, so a freed buffer that is
    /// reallocated at the same address cannot compare equal to the descriptor
    /// that used to live there. The session still invalidates explicitly at
    /// every LUT mutation as belt and braces.
    table_key: Option<TableIdentity>,
    /// The settled Nearest monochrome draw's derived geometry, F-325.
    mono_geometry: Option<MonoGeometry>,
    /// The linear draws' derived geometry, F-325.
    ///
    /// Built on the first linear draw, then reused while [`GeometryKey`] holds.
    /// The first build is this raster's initial linear reservation and is not
    /// counted as a growth, exactly as [`Self::mono_geometry`]'s is not.
    linear_geometry: Option<LinearGeometry>,
    /// The linear monochrome draw's corner memo, F-325.
    ///
    /// One chain output per source texel, served only within the draw that
    /// stamped it. Allocated on the first linear monochrome draw and kept for
    /// the raster's lifetime, so no later frame allocates it.
    display_memo: Option<Box<[TexelDisplay; DISPLAY_MEMO_ENTRIES]>>,
    /// The epoch [`Self::display_memo`]'s entries are stamped with.
    ///
    /// Starts at one, so [`TexelDisplay::EMPTY`] (epoch zero) never matches a
    /// live draw. Wrapping back to zero clears the memo and restarts at one.
    linear_epoch: u32,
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
            filter: None,
            display_scratch: Vec::new(),
            mask: None,
            value_table: None,
            table_generation: 1,
            table_key: None,
            mono_geometry: None,
            linear_geometry: None,
            display_memo: None,
            linear_epoch: 1,
        };
        raster.resize_storage(css_width, css_height, dpr)?;
        Ok(raster)
    }

    /// Device extent the settled frame must fill.
    #[must_use]
    pub const fn device(&self) -> [u32; 2] {
        self.device
    }

    /// Times the backing storage has been allocated.
    ///
    /// The source scratch and the linear display plane count every
    /// reservation that grows them, the first included, and a larger
    /// reservation replaces them. The cached monochrome geometry, the cached
    /// linear geometry, the display memo and the preset table are not counted
    /// when a draw first builds them, because that is the raster's initial
    /// reservation rather than a growth. A rotated draw builds its geometry
    /// with empty buffers, so the first axis-aligned draw after it counts the
    /// buffers it then fills as growths. A later key change that fits the
    /// existing capacity reuses the geometry's buffers and leaves this
    /// unchanged, and one that needs more capacity grows them in place and
    /// increments this.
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
        if !available(next, Tier::Cpu) || (next == Interpolation::Linear && self.filter.is_some()) {
            return Err(RasterError::Unavailable);
        }
        if next != self.interpolation {
            self.interpolation = next;
            self.invalidate();
        }
        Ok(())
    }

    /// Set a monochrome display filter, zero for Off or kind * 256 + strength.
    ///
    /// # Errors
    /// Refuses invalid codes and filtering with Linear before changing state.
    pub fn set_filter(&mut self, code: u32) -> Result<(), RasterError> {
        use crate::filter::{Filter, FilterKind};
        let next = if code == 0 {
            None
        } else {
            if self.interpolation != Interpolation::Nearest {
                return Err(RasterError::Unavailable);
            }
            let kind = match code >> 8 {
                1 => FilterKind::Denoise,
                2 => FilterKind::Smooth,
                3 => FilterKind::Sharpen,
                4 => FilterKind::Gradient,
                _ => return Err(RasterError::Unavailable),
            };
            Some(Filter::new(kind, code.to_le_bytes()[0]).map_err(|_| RasterError::Unavailable)?)
        };
        if next != self.filter {
            self.filter = next;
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
        self.raster_mono_into(
            view,
            presentation,
            MonoSource::Stored(stored),
            grid,
            quality,
            out,
        )
    }

    /// Draw monochrome samples from either the decoded plane or the frame
    /// cache's compact form.
    ///
    /// [`Self::raster_into`] is this call with [`MonoSource::Stored`]. The
    /// compact arm reads one `u16` per pixel and converts it with
    /// `f32::from`, which is exact for every word the cache admits, so the
    /// drawn bytes are the ones a draw of the restored plane writes.
    ///
    /// # Errors
    ///
    /// As [`Self::raster_into`].
    pub fn raster_mono_into(
        &mut self,
        view: &View,
        presentation: &Presentation,
        samples: MonoSource<'_>,
        grid: RasterGrid,
        quality: RasterQuality,
        out: &mut [u8],
    ) -> Result<RasterResult, RasterError> {
        let RasterGrid { source, target } = grid;
        let gated = self.gate(target, quality, out)?;
        Self::accept_mono_count(samples.len(), source)?;
        if self.filter.is_some() && !matches!(presentation.colormap(), Colormap::Grey) {
            return Err(RasterError::Unavailable);
        }
        if let Some(done) = gated {
            return Ok(done);
        }
        let settled_nearest = matches!(quality, RasterQuality::Settled { .. })
            && self.interpolation == Interpolation::Nearest
            && self.filter.is_none()
            && self.mask.is_none();
        let (map, aligned) = if settled_nearest {
            self.mono_geometry_for(view, source, target)?
        } else if self.interpolation == Interpolation::Linear {
            // F-325. The linear draw's per-axis footprints are cached on the
            // same key, so this call resolves them once per camera rather
            // than once per frame.
            self.linear_geometry_for(view, source, target)?
        } else {
            view.canvas_to_index_with_axis_alignment(source[0], source[1])
                .map_err(|CoordinateError::Singular| RasterError::Singular)?
        };
        if settled_nearest && aligned {
            let Some(geometry) = self.mono_geometry.take() else {
                return Err(RasterError::Extent);
            };
            let result = self.expand_mono(presentation, samples, grid, &geometry, out);
            self.mono_geometry = Some(geometry);
            result?;
            return Ok(self.finish(target, quality));
        }
        self.write_mono(presentation, samples, source, target, &map, out)?;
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
        if self.filter.is_some() {
            return Err(RasterError::Unavailable);
        }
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
        let (map, _) = if self.interpolation == Interpolation::Linear {
            // F-325, as `raster_mono_into`: the linear draw's footprints come
            // from the cached geometry.
            self.linear_geometry_for(view, source, target)?
        } else {
            index_map_aligned(view, source)?
        };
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
        if self.filter.is_some() {
            return Err(RasterError::Unavailable);
        }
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
        // F-325. The linear tail reads the cached geometry's footprints, so
        // they are resolved for this view before the draw. The grid match
        // above cannot report the axis alignment, and the geometry's own map
        // is the one the rotated fallback reads.
        if self.interpolation == Interpolation::Linear {
            self.linear_geometry_for(view, source, target)?;
        }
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
        Self::accept_mono_count(stored.len(), source)
    }

    /// Monochrome samples are one value per source pixel, by count.
    ///
    /// [`Self::accept_mono_source`]'s length half for a caller that holds
    /// the sample count and not a `Stored` slice, the compact source's
    /// shape check.
    ///
    /// # Errors
    ///
    /// [`RasterError::Extent`] when the grid is empty or the count overflows.
    /// [`RasterError::Length`] when `count` is not one per source pixel.
    pub fn accept_mono_count(count: usize, source: [u32; 2]) -> Result<(), RasterError> {
        source_extent(source)?;
        if count != pixel_count(source)? {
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
        Self::accept_rgb_count(stored.len(), source)
    }

    /// [`Self::accept_rgb_source`] by sample count alone, the check it makes.
    ///
    /// # Errors
    ///
    /// As [`Self::accept_rgb_source`].
    pub fn accept_rgb_count(count: usize, source: [u32; 2]) -> Result<(), RasterError> {
        source_extent(source)?;
        let pixels = pixel_count(source)?;
        let columns = usize::try_from(source[0]).map_err(|_| RasterError::Extent)?;
        interleaved_native_rgb()?
            .accept_source_len(count, pixels, columns)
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

    /// The Canvas-to-Index map for one draw, with the derived geometry cached
    /// beside it, F-325.
    ///
    /// The key is every input the map and the per-axis maps depend on: the
    /// view's own fields as bits, the source grid, the target extent, the
    /// device extent and the device pixel ratio. A changed key rebuilds the
    /// whole geometry, so a resized viewport cannot read a column map the old
    /// extent built. The rebuild keeps the buffers and refills them in place,
    /// so a pan, zoom or resize within their capacity allocates nothing. The
    /// first build for a raster allocates them once, and a later growth is
    /// counted by [`Self::allocations`].
    ///
    /// # Errors
    ///
    /// [`RasterError::Singular`] when the view is singular,
    /// [`RasterError::Extent`] or [`RasterError::Canvas`] when a device
    /// centre is refused.
    fn mono_geometry_for(
        &mut self,
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
    ) -> Result<(Transform<Canvas, Index>, bool), RasterError> {
        let key = GeometryKey::new(view, source, target, self.device, self.dpr);
        let current = self
            .mono_geometry
            .as_ref()
            .is_some_and(|geometry| geometry.key == Some(key));
        if !current {
            if let Some(geometry) = self.mono_geometry.as_mut() {
                let growths = geometry.rebuild(view, source, target, self.device, self.dpr, key)?;
                self.allocations = self.allocations.saturating_add(growths);
            } else {
                // The first build is this raster's initial geometry
                // reservation, so its three buffer allocations are not
                // counted as a growth. Counting them would make a first draw
                // increment the counter and fail the existing "a draw does
                // not allocate" assertions, which are left unchanged.
                self.mono_geometry = Some(MonoGeometry::build(
                    view,
                    source,
                    target,
                    self.device,
                    self.dpr,
                    key,
                )?);
            }
        }
        let geometry = self.mono_geometry.as_ref().ok_or(RasterError::Extent)?;
        Ok((geometry.map, geometry.aligned))
    }

    /// The Canvas-to-Index map for one linear draw, with the per-axis
    /// footprints cached beside it, F-325.
    ///
    /// The key is the one [`Self::mono_geometry_for`] uses, so the invalidation
    /// rule is the same rule and not a second one: the view's fields as bits,
    /// the source grid, the target extent, the device extent and the device
    /// pixel ratio. A changed camera, extent or ratio rebuilds the whole
    /// geometry, so a panned frame cannot read the footprints the old camera
    /// resolved. The rebuild refills the buffers in place.
    ///
    /// # Errors
    ///
    /// As [`Self::mono_geometry_for`].
    fn linear_geometry_for(
        &mut self,
        view: &View,
        source: [u32; 2],
        target: [u32; 2],
    ) -> Result<(Transform<Canvas, Index>, bool), RasterError> {
        let key = GeometryKey::new(view, source, target, self.device, self.dpr);
        let current = self
            .linear_geometry
            .as_ref()
            .is_some_and(|geometry| geometry.key == Some(key));
        if !current {
            if let Some(geometry) = self.linear_geometry.as_mut() {
                let growths = geometry.rebuild(view, source, target, self.device, self.dpr, key)?;
                self.allocations = self.allocations.saturating_add(growths);
            } else {
                // As `mono_geometry_for`: the first build is this raster's
                // initial linear reservation and is not a growth.
                self.linear_geometry = Some(LinearGeometry::build(
                    view,
                    source,
                    target,
                    self.device,
                    self.dpr,
                    key,
                )?);
            }
        }
        let geometry = self.linear_geometry.as_ref().ok_or(RasterError::Extent)?;
        Ok((geometry.map, geometry.aligned))
    }

    /// The epoch the next linear monochrome draw stamps its memo entries with.
    ///
    /// A wrapped epoch zero would match [`TexelDisplay::EMPTY`], so the wrap is
    /// the one point at which the memo is cleared. It costs one pass per 2^32
    /// linear draws.
    fn next_linear_epoch(&mut self) -> u32 {
        self.linear_epoch = self.linear_epoch.wrapping_add(1);
        if self.linear_epoch == 0 {
            if let Some(memo) = self.display_memo.as_mut() {
                memo.fill(TexelDisplay::EMPTY);
            }
            self.linear_epoch = 1;
        }
        self.linear_epoch
    }

    /// Take the corner memo for one draw, allocating it on first use.
    ///
    /// The caller puts it back when the draw returns, so the draw borrows the
    /// memo while `self` is borrowed immutably by the row loop. The first
    /// allocation is this raster's initial memo reservation and is not counted
    /// as a growth, exactly as the geometry's is not.
    ///
    /// # Errors
    ///
    /// [`RasterError::ScratchAllocation`] when the memo cannot be reserved,
    /// which replaces the abort an eager `vec!` takes on OOM.
    fn take_display_memo(
        &mut self,
    ) -> Result<Box<[TexelDisplay; DISPLAY_MEMO_ENTRIES]>, RasterError> {
        if self.display_memo.is_none() {
            let mut entries = Vec::new();
            entries
                .try_reserve_exact(DISPLAY_MEMO_ENTRIES)
                .map_err(|_| RasterError::ScratchAllocation)?;
            entries.resize(DISPLAY_MEMO_ENTRIES, TexelDisplay::EMPTY);
            let boxed: Box<[TexelDisplay]> = entries.into_boxed_slice();
            let array: Box<[TexelDisplay; DISPLAY_MEMO_ENTRIES]> = boxed
                .try_into()
                .map_err(|_| RasterError::ScratchAllocation)?;
            self.display_memo = Some(array);
        }
        self.display_memo
            .take()
            .ok_or(RasterError::ScratchAllocation)
    }

    /// Resolve the value table for this presentation, invalidating it on
    /// change, F-325.
    ///
    /// Every entry depends on the whole chain and the colormap, so the key is
    /// [`Presentation::table_identity`], which names a LUT by its descriptor's
    /// unique identity and copies no LUT data. A changed identity advances
    /// [`Self::table_generation`], which invalidates all 98,304 entries in
    /// O(1), which is why a window change cannot be served an entry the old
    /// window resolved, and why a LUT whose buffer lands on a freed address
    /// cannot be served the old entries. The entries are then filled lazily on
    /// first use per generation.
    fn prepare_table(&mut self, presentation: &Presentation) {
        let identity = presentation.table_identity();
        if self.table_key == Some(identity) {
            return;
        }
        self.bump_table_generation();
        self.table_key = Some(identity);
    }

    /// Advance the table generation, clearing the table on wrap.
    ///
    /// A wrapped generation zero would match [`PresetEntry::UNRESOLVED`], so
    /// the wrap is the one point at which the table is cleared. It costs one
    /// pass per 2^32 presentation changes.
    fn bump_table_generation(&mut self) {
        self.table_generation = self.table_generation.wrapping_add(1);
        if self.table_generation == 0 {
            if let Some(table) = self.value_table.as_mut() {
                table.fill(PresetEntry::UNRESOLVED);
            }
            self.table_generation = 1;
        }
    }

    /// Take the preset table for one draw, allocating it on first use.
    ///
    /// The caller puts it back when the draw returns, so the draw borrows the
    /// table while `self` is borrowed mutably by the shade loop. The first
    /// allocation is this raster's initial preset reservation and is not
    /// counted as a growth, exactly as [`Self::mono_geometry_for`] treats its
    /// first geometry build: counting it would make a first monochrome draw
    /// increment [`Self::allocations`] and fail the existing "a draw does not
    /// allocate" assertions, which are left unchanged. A raster that only ever
    /// draws colour never reaches this call and never allocates the table.
    ///
    /// # Errors
    ///
    /// [`RasterError::ScratchAllocation`] when the table cannot be reserved,
    /// which replaces the abort an eager `vec!` takes on OOM.
    fn take_value_table(&mut self) -> Result<Box<[PresetEntry; PRESET_ENTRIES]>, RasterError> {
        if self.value_table.is_none() {
            let mut table = Vec::new();
            table
                .try_reserve_exact(PRESET_ENTRIES)
                .map_err(|_| RasterError::ScratchAllocation)?;
            table.resize(PRESET_ENTRIES, PresetEntry::UNRESOLVED);
            let entries: Box<[PresetEntry]> = table.into_boxed_slice();
            let array: Box<[PresetEntry; PRESET_ENTRIES]> = entries
                .try_into()
                .map_err(|_| RasterError::ScratchAllocation)?;
            self.value_table = Some(array);
        }
        self.value_table
            .take()
            .ok_or(RasterError::ScratchAllocation)
    }

    /// Drop the cached value table because LUT state was replaced outside the
    /// comparison `prepare_table` makes.
    ///
    /// [`Presentation::table_identity`] names a LUT by its descriptor's
    /// process-wide unique identity, so a replacement already changes the
    /// key and this call is redundant for every construction path in this
    /// workspace. It stays as belt and braces, and as the documented hook for
    /// a caller that replaces LUT state: advancing the generation here means a
    /// future change to the identity cannot silently serve entries resolved
    /// through a descriptor that no longer exists.
    pub fn invalidate_table(&mut self) {
        self.bump_table_generation();
        self.table_key = None;
    }

    // With an axis-aligned inverse, each source column depends only on
    // x and each row only on y. Use the same device centres and floor as
    // sample_at. Reuse adjacent samples even on a cropped or panned view.
    //
    // F-325. The column map, the row map and the tile scans are cached on
    // [`GeometryKey`], so a frame that keeps its view and extents resolves them
    // once. The value table survives the draw and is invalidated only by
    // [`Self::prepare_table`].
    fn expand_mono(
        &mut self,
        presentation: &Presentation,
        samples: MonoSource<'_>,
        grid: RasterGrid,
        geometry: &MonoGeometry,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        self.prepare_table(presentation);
        let mut value_table = self.take_value_table()?;
        let lut = match presentation.colormap() {
            Colormap::Grey => &self.grey,
            Colormap::Stops => &self.stops,
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);
        let [width, height] = grid.target;
        let stride = usize::try_from(width).map_err(|_| RasterError::Extent)?;
        let (pixels, _) = out.as_chunks_mut::<4>();
        let generation = self.table_generation;
        let result = expand_mono_rows(
            value_table.as_mut(),
            lut,
            chain,
            ramp,
            samples,
            generation,
            grid,
            geometry,
            height,
            stride,
            pixels,
        );
        self.value_table = Some(value_table);
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn write_mono(
        &mut self,
        presentation: &Presentation,
        samples: MonoSource<'_>,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        if samples.len() != pixel_count(source)? {
            return Err(RasterError::Length);
        }
        if self.interpolation == Interpolation::Linear {
            return self.write_mono_linear(presentation, samples, source, target, out);
        }
        self.prepare_table(presentation);
        let mut value_table = self.take_value_table()?;
        let lut = match presentation.colormap() {
            Colormap::Grey => &self.grey,
            Colormap::Stops => &self.stops,
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);
        let mask = self.mask.as_ref();
        let generation = self.table_generation;
        let table: &mut [PresetEntry; PRESET_ENTRIES] = &mut value_table;
        let result = self.shade(source, target, map, out, |texel| {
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
            if let Some(filter) = self.filter {
                let width = usize::try_from(source[0]).map_err(|_| RasterError::Extent)?;
                let byte = filter
                    .at(texel, width, samples.len(), |index| {
                        if mask
                            .and_then(|m| m.display_value(u32::try_from(index).ok()?))
                            .is_some()
                        {
                            return Some(256);
                        }
                        let sample = samples.get(index)?;
                        let rgba =
                            shaded_cached(table, lut, chain, ramp, generation, &sample).ok()?;
                        Some(u32::from(rgba[0]))
                    })
                    .ok_or(RasterError::Length)?;
                return Ok([byte, byte, byte, 255]);
            }
            let sample = samples.get(texel).ok_or(RasterError::Length)?;
            shaded_cached(table, lut, chain, ramp, generation, &sample)
        });
        self.value_table = Some(value_table);
        result
    }

    fn write_color(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        map: &Transform<Canvas, Index>,
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        if self.interpolation == Interpolation::Linear {
            return self.write_color_linear(source, target, out);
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

    /// The linear monochrome draw, F-325.
    ///
    /// The per-axis footprints come from [`LinearGeometry`], so a frame that
    /// keeps its camera resolves them once, and the corners come from the
    /// draw's [`TexelDisplay`] memo, so the chain runs once per source texel
    /// rather than once per corner. The blend, the preset address and the
    /// bytes are the same steps in the same order as before either cache, so
    /// the frame is bit-identical.
    fn write_mono_linear(
        &mut self,
        presentation: &Presentation,
        samples: MonoSource<'_>,
        source: [u32; 2],
        target: [u32; 2],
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
                samples,
                source,
                target,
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
        if self.linear_geometry.is_none() {
            return Err(RasterError::Extent);
        }
        let epoch = self.next_linear_epoch();
        let mut memo = self.take_display_memo()?;
        let chain = presentation.chain();
        let preset = crate::colour::PresetAddress::new(
            match presentation.colormap() {
                Colormap::Grey => &self.grey,
                Colormap::Stops => &self.stops,
            },
            chain,
            crate::colour::linear_byte_ramp(chain),
        )
        .map_err(preset_error)?;
        let mask = self.mask.as_deref();
        let (pixels, _) = out.as_chunks_mut::<4>();
        let result = {
            let mut sample = LinearMono {
                preset,
                chain,
                samples,
                width: usize::try_from(source[0]).map_err(|_| RasterError::Extent)?,
                mask,
                // Read once per draw. The per-pixel path read them per pixel.
                shutter: mask
                    .and_then(|mask| mask.shutter_display())
                    .map(crate::colour::mask_display_bytes),
                overlay: mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display())),
                memo: &mut memo,
                epoch,
                carry_enabled: self
                    .linear_geometry
                    .as_ref()
                    .is_some_and(|geometry| geometry.fractional_columns),
                carry: None,
            };
            match self.linear_geometry.as_ref() {
                Some(geometry) => {
                    self.linear_rows(geometry, source, target, pixels, |column, row| {
                        sample.pixel(column, row)
                    })
                }
                None => Err(RasterError::Extent),
            }
        };
        self.display_memo = Some(memo);
        result
    }

    /// The linear colour draw, F-325.
    fn write_color_linear(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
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
        let mask = self.mask.as_deref();
        let sample = LinearColor {
            scratch: &self.rgb_scratch,
            width: usize::try_from(source[0]).map_err(|_| RasterError::Extent)?,
            mask,
            shutter: mask
                .and_then(|mask| mask.shutter_display())
                .map(crate::colour::mask_display_bytes),
            overlay: mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display())),
        };
        let (slots, _) = out.as_chunks_mut::<4>();
        let geometry = self.linear_geometry.as_ref().ok_or(RasterError::Extent)?;
        self.linear_rows(geometry, source, target, slots, |column, row| {
            Ok(sample.pixel(column, row))
        })
    }

    /// Fill every target pixel through one linear footprint, F-325.
    ///
    /// `pixel` receives the pixel's two axis footprints and returns its RGBA.
    /// The footprints come from one `blend_points` call per pixel on a rotated
    /// view, or from [`LinearGeometry`]'s cached per-column and per-row
    /// footprints when the inverse is axis aligned, where the x coordinate
    /// depends only on the column.
    ///
    /// The axis-aligned path reads each column's footprint once per camera
    /// change and each row's once per camera change, and walks the output in
    /// its own row-major order, so no per-pixel coordinate, `f32` narrowing or
    /// floor is left in the loop.
    ///
    /// The hoisted x is `map.apply` with `y` zero rather than the pixel's own
    /// `css_y`. For an axis-aligned inverse the only term `css_y` can reach is
    /// `0.0 * css_y`, so the two coordinates differ at most in the sign of a
    /// zero. [`blend_four`] can then differ only in the sign of a zero sum,
    /// and the preset table's address is the same for either zero, so the
    /// bytes cannot move.
    fn linear_rows(
        &self,
        geometry: &LinearGeometry,
        source: [u32; 2],
        target: [u32; 2],
        pixels: &mut [[u8; 4]],
        mut pixel: impl FnMut(AxisFootprint, AxisFootprint) -> Result<[u8; 4], RasterError>,
    ) -> Result<(), RasterError> {
        let width = usize::try_from(target[0]).map_err(|_| RasterError::Extent)?;
        let height = usize::try_from(target[1]).map_err(|_| RasterError::Extent)?;
        // `blend_points` refuses only with `Outside`, which is an absent
        // sample and not a mode error, so every refusal below is the outside
        // footprint and the pixel is opaque black.
        if geometry.aligned {
            let columns = geometry.columns.get(..width).ok_or(RasterError::Extent)?;
            let rows = geometry.rows.get(..height).ok_or(RasterError::Extent)?;
            for (row, row_footprint) in pixels.chunks_exact_mut(width).zip(rows) {
                for (slot, column) in row.iter_mut().zip(columns) {
                    *slot = pixel(*column, *row_footprint)?;
                }
            }
            return Ok(());
        }
        let device = self.device;
        let dpr = self.dpr;
        let map = geometry.map;
        for (y, row) in (0..target[1]).zip(pixels.chunks_exact_mut(width)) {
            let css_y = css_of(y, target[1], device[1], dpr)?;
            for (slot, x) in row.iter_mut().zip(0..target[0]) {
                let css_x = css_of(x, target[0], device[0], dpr)?;
                let (sample_x, sample_y) = centre_sample(&map, css_x, css_y);
                let (column, rows) = footprint(source[0], source[1], sample_x, sample_y)
                    .unwrap_or((AxisFootprint::OUTSIDE, AxisFootprint::OUTSIDE));
                *slot = pixel(column, rows)?;
            }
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
    #[allow(clippy::too_many_arguments)]
    fn write_mono_linear_colour_domain(
        &mut self,
        presentation: &Presentation,
        samples: MonoSource<'_>,
        source: [u32; 2],
        target: [u32; 2],
        out: &mut [u8],
    ) -> Result<(), RasterError> {
        let pixels = samples.len();
        self.fill_display_source(presentation, samples)?;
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
                *slot =
                    crate::colour::preset_rgb(table, chain, display, ramp).map_err(preset_error)?;
            }
        }
        // The same per-corner colour blend the RGB route uses. A masked
        // texel substitutes its own final display RGB inside
        // [`Self::write_color_linear`], so the substitution the plane path
        // performed in `fill_rgb_planes` happens at blend time here, and
        // the second and third display planes are never needed.
        self.write_color_linear(source, target, out)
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

    fn fill_display_source(
        &mut self,
        presentation: &Presentation,
        samples: MonoSource<'_>,
    ) -> Result<(), RasterError> {
        if self.display_scratch.len() < samples.len() {
            return Err(RasterError::Extent);
        }
        let chain = presentation.chain();
        for index in 0..samples.len() {
            let Some(sample) = samples.get(index) else {
                return Err(RasterError::Length);
            };
            let Some(slot) = self.display_scratch.get_mut(index) else {
                return Err(RasterError::Length);
            };
            *slot = chain.apply(sample).0;
        }
        Ok(())
    }

    /// [`Self::fill_display_source`] for a `Stored` plane, the reference
    /// draw's call.
    #[cfg(test)]
    fn fill_display(
        &mut self,
        presentation: &Presentation,
        stored: &[Stored],
    ) -> Result<(), RasterError> {
        self.fill_display_source(presentation, MonoSource::Stored(stored))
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

/// The same map, with whether each axis maps independently, F-325.
fn index_map_aligned(
    view: &View,
    source: [u32; 2],
) -> Result<(Transform<Canvas, Index>, bool), RasterError> {
    view.canvas_to_index_with_axis_alignment(source[0], source[1])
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

/// The two-`u16` reconstruction [`f32_from_u32` in the interpolation module]
/// uses, F-325.
///
/// [`floor_fraction` in the interpolation module] returns `value - f32_from_u32(index)`
/// as the fraction, so a fraction this module rebuilds from the same index is
/// the same bits. The module is named rather than linked because the kernel is
/// private to it.
fn f32_from_u32(value: u32) -> f32 {
    let high = u16::try_from(value >> 16).unwrap_or(0);
    let low = u16::try_from(value & 0xffff).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// Whether a fraction is zero, either sign. The interpolation module's own
/// predicate, so a `-0.0` fraction is the texel centre here too.
fn fraction_is_zero(value: f32) -> bool {
    value.abs().to_bits() == 0.0_f32.to_bits()
}

/// One axis's linear footprint from its floor index, F-325.
///
/// The fraction is `value - f32_from_u32(index)`, the subtraction
/// `floor_fraction` performs, so it is the same bits. A non-zero fraction has
/// a neighbour because `blend_points` already refused the coordinate
/// otherwise.
fn axis_footprint_of(value: f32, index: u32) -> AxisFootprint {
    let fraction = value - f32_from_u32(index);
    let one = 1.0_f32;
    AxisFootprint {
        index,
        fraction,
        complement: one - fraction,
        neighbour: !fraction_is_zero(fraction),
    }
}

/// One column's linear footprint, read off [`blend_points`], F-325.
///
/// `blend_points` is this crate's one floor kernel and hands its sampler the
/// floor index, so the index comes from that call instead of a second copy of
/// the kernel. Its first sample is the `(column, row)` corner. `Err` is that
/// call's own answer: the coordinate leaves the image, or its non-zero
/// fraction has no neighbour past the floor.
fn column_footprint(width: u32, value: f32) -> Result<AxisFootprint, InterpolationError> {
    let mut index = 0_u32;
    let mut first = true;
    blend_points(width, 1, value, 0.0, |column, _row| {
        if first {
            index = column;
            first = false;
        }
        Some(0.0)
    })?;
    Ok(axis_footprint_of(value, index))
}

/// One row's linear footprint, the same call on the other axis, F-325.
fn row_footprint(height: u32, value: f32) -> Result<AxisFootprint, InterpolationError> {
    let mut index = 0_u32;
    let mut first = true;
    blend_points(1, height, 0.0, value, |_column, row| {
        if first {
            index = row;
            first = false;
        }
        Some(0.0)
    })?;
    Ok(axis_footprint_of(value, index))
}

/// Both axes' linear footprints, from one [`blend_points`] call, F-325.
///
/// The rotated path's answer. One call replaces the three the colour route
/// made, and the corner indices are the floors and their neighbours, so no
/// per-corner `pixel_index` is left either.
fn footprint(
    width: u32,
    height: u32,
    x: f32,
    y: f32,
) -> Result<(AxisFootprint, AxisFootprint), InterpolationError> {
    let mut column = 0_u32;
    let mut row = 0_u32;
    let mut first = true;
    blend_points(width, height, x, y, |sampled_column, sampled_row| {
        if first {
            column = sampled_column;
            row = sampled_row;
            first = false;
        }
        Some(0.0)
    })?;
    Ok((axis_footprint_of(x, column), axis_footprint_of(y, row)))
}

/// [`blend_points`]' four weights over the two axis footprints, F-325.
///
/// `w00 = (1 - tx) * (1 - ty)`, `w10 = tx * (1 - ty)`, `w01 = (1 - tx) * ty`
/// and `w11 = tx * ty`, in the order that kernel builds them. Each footprint
/// carries its own `1 - fraction`, so the two subtractions happen once per
/// axis instead of once per pixel and per channel. The operands and the
/// multiply are unchanged, so every weight is the same bits.
#[derive(Debug, Clone, Copy)]
struct BlendWeights {
    w00: f32,
    w10: f32,
    w01: f32,
    w11: f32,
}

impl BlendWeights {
    fn new(column: AxisFootprint, row: AxisFootprint) -> Self {
        let (tx, ty) = (column.fraction, row.fraction);
        let (ux, uy) = (column.complement, row.complement);
        Self {
            w00: ux * uy,
            w10: tx * uy,
            w01: ux * ty,
            w11: tx * ty,
        }
    }

    /// `w00 * p00 + w10 * p10 + w01 * p01 + w11 * p11`, [`blend_points`]'
    /// sum order.
    fn blend(self, p00: f32, p10: f32, p01: f32, p11: f32) -> f32 {
        self.w00 * p00 + self.w10 * p10 + self.w01 * p01 + self.w11 * p11
    }
}

/// [`blend_points`]' weights and sum order over four corner values, F-325.
///
/// `w00 * p00 + w10 * p10 + w01 * p01 + w11 * p11`, with the weights built in
/// the order that kernel pins. A channel blended from the same corners and the
/// same weights therefore keeps the bits that kernel produced for it.
fn blend_four(
    column: AxisFootprint,
    row: AxisFootprint,
    p00: f32,
    p10: f32,
    p01: f32,
    p11: f32,
) -> f32 {
    BlendWeights::new(column, row).blend(p00, p10, p01, p11)
}

/// The preset table's refusal as this raster's answer.
fn preset_error(error: ColourLutError) -> RasterError {
    match error {
        ColourLutError::Length => RasterError::Length,
        ColourLutError::Unavailable => RasterError::Unavailable,
    }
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

/// Bias that puts every keyed integer in `[2^23, 2^24)`, F-325.
///
/// `PRESET_BIAS` is `2^23 - PRESET_KEY_MIN`, which is `2^23 + 32,768`. Adding
/// it to a keyed integer lands in `[2^23, 2^23 + 98,304)`, where an `f32` has
/// a spacing of one, so the low mantissa bits are `value - PRESET_KEY_MIN`.
/// Shared with the settled Nearest row loop, which writes [`preset_key`] out
/// for the same reason.
const PRESET_BIAS: f32 = 8_421_376.0;

/// The `f32` bit pattern of `2^23`, the low end of the biased key range.
const PRESET_BASE_BITS: u32 = 0x4B00_0000;

/// The preset table slot for one sample, F-325.
///
/// Bias so an integer in `[PRESET_KEY_MIN, PRESET_KEY_MAX)` lands exactly in
/// the low mantissa bits. Subtracting the bias back must reproduce the
/// original bits exactly, which rejects fractions and negative zero. `None`
/// when the sample is not an exact integer in the table's own key range, so
/// the caller resolves it through the chain instead of caching it. The range
/// covers every signed and unsigned 16-bit stored integer.
///
/// Inlined because the settled Nearest row loop reads one key per pixel and a
/// call there costs more than the key itself. A returned index is below
/// [`PRESET_ENTRIES`], so it indexes a table of that exact length without a
/// length check.
#[inline]
fn preset_key(sample: &Stored) -> Option<usize> {
    let value = sample.0;
    let biased = value + PRESET_BIAS;
    let recovered = biased - PRESET_BIAS;
    if recovered.to_bits() != value.to_bits() {
        return None;
    }
    let index = usize::try_from(biased.to_bits().wrapping_sub(PRESET_BASE_BITS)).ok()?;
    if index < PRESET_ENTRIES {
        Some(index)
    } else {
        None
    }
}

/// One sample's RGBA through the cached preset table, F-325.
///
/// A resolved entry is a copy. An entry whose generation is not the live one,
/// and a sample the table cannot key, go through [`rgba_of_preset`], which
/// keeps the chain's own refusals.
///
/// Inlined because the magnified settled row loop reads it once per source
/// sample and fills that sample's run, so an out-of-line call there costs more
/// than the key and the entry copy it performs.
#[inline]
fn shaded_cached(
    table: &mut [PresetEntry; PRESET_ENTRIES],
    lut: &ColourLut,
    chain: &LutChain,
    ramp: bool,
    generation: u32,
    sample: &Stored,
) -> Result<[u8; 4], RasterError> {
    match preset_key(sample) {
        Some(index) => {
            if let Some(entry) = table.get(index)
                && entry.generation == generation
            {
                return Ok(entry.rgba);
            }
            resolve_entry(table, lut, chain, ramp, generation, index, sample)
        }
        None => rgba_of_preset(lut, chain, std::slice::from_ref(sample), 0, ramp),
    }
}

/// Resolve one entry [`preset_key`] accepted and store it, F-325.
///
/// The cold half of [`shaded_cached`]: a first sighting of a sample, on a
/// draw whose table generation was advanced by [`CpuRaster::prepare_table`].
fn resolve_entry(
    table: &mut [PresetEntry; PRESET_ENTRIES],
    lut: &ColourLut,
    chain: &LutChain,
    ramp: bool,
    generation: u32,
    index: usize,
    sample: &Stored,
) -> Result<[u8; 4], RasterError> {
    let resolved = rgba_of_preset(lut, chain, std::slice::from_ref(sample), 0, ramp)?;
    if let Some(slot) = table.get_mut(index) {
        *slot = PresetEntry {
            generation,
            rgba: resolved,
        };
    }
    Ok(resolved)
}

/// Fill one settled Nearest monochrome frame from the cached geometry,
/// F-325.
///
/// The column map, the row map and the tile scans are read from
/// [`MonoGeometry`], so a frame that keeps its view and extents does no
/// per-column or per-row mapping. The contiguous repeat-one loop copies a
/// resolved table entry with no chain call, no length check and no `Result`.
/// A first sighting and a sample the table cannot key keep the chain's
/// refusals.
///
/// F-325. The table is borrowed at its exact length once, so the per-pixel
/// key [`preset_key`] accepted indexes it directly. The sample count of one
/// tile row and the source row stride are tile and draw invariants and are
/// hoisted out of the row loop.
#[allow(clippy::too_many_arguments)]
fn expand_mono_rows(
    table: &mut [PresetEntry; PRESET_ENTRIES],
    lut: &ColourLut,
    chain: &LutChain,
    ramp: bool,
    source_samples: MonoSource<'_>,
    generation: u32,
    grid: RasterGrid,
    geometry: &MonoGeometry,
    height: u32,
    stride: usize,
    pixels: &mut [[u8; 4]],
) -> Result<(), RasterError> {
    // `take_value_table` reserves exactly this length, so the type carries
    // it. A key `preset_key` returns is below PRESET_ENTRIES, the array's
    // own length, so the indexing below carries no bounds check.
    let source_width = usize::try_from(grid.source[0]).map_err(|_| RasterError::Extent)?;
    for tile in &geometry.tiles {
        let ColumnTile {
            left,
            count,
            repeat,
            contiguous,
        } = *tile;
        let Some(segment_columns) = geometry.columns.get(left..left + count) else {
            return Err(RasterError::Extent);
        };
        // One tile row of a contiguous tile reads `count / repeat` source
        // samples. Both are tile constants, so the division is not per row.
        let samples = count / repeat;
        let mut previous = None;
        for (y, row) in (0..height).zip(pixels.chunks_exact_mut(stride)) {
            let Some(segment) = row.get_mut(left..left + count) else {
                return Err(RasterError::Extent);
            };
            let source_y = geometry
                .rows
                .get(usize::try_from(y).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(u32::MAX);
            if source_y == u32::MAX {
                segment.fill(OPAQUE_BLACK);
                continue;
            }
            if let Some((last, bytes)) = previous
                && last == source_y
            {
                segment.copy_from_slice(bytes);
                continue;
            }
            // The source row start. `accept_mono_source` proved the grid fits
            // one `usize`, and `source_y` is inside the row count, so this is
            // the same product `pixel_index(0, source_y, ..)` returns.
            let start = usize::try_from(source_y)
                .ok()
                .and_then(|row_index| row_index.checked_mul(source_width))
                .ok_or(RasterError::Extent)?;
            if let Some(first) = contiguous {
                let offset = start.checked_add(first).ok_or(RasterError::Length)?;
                let end = offset.checked_add(samples).ok_or(RasterError::Length)?;
                // One branch per tile row, not per sample: each arm reads the
                // row's own slice so the loop keeps its hoisted bounds.
                match source_samples {
                    MonoSource::Stored(stored) => {
                        let source = stored.get(offset..end).ok_or(RasterError::Length)?;
                        if repeat == 1 {
                            for (dest, sample) in segment.iter_mut().zip(source) {
                                // `preset_key`, written out. At one key per pixel
                                // the call, its spill and its reload cost more
                                // than the key. The bits comparison, not `==`,
                                // is what keeps a negative zero on the chain
                                // path as `preset_key` does, and the range test
                                // is the array's own bound.
                                let value = sample.0;
                                let biased = value + PRESET_BIAS;
                                let key = biased.to_bits().wrapping_sub(PRESET_BASE_BITS);
                                if usize::try_from(key).unwrap_or(usize::MAX) < PRESET_ENTRIES
                                    && (biased - PRESET_BIAS).to_bits() == value.to_bits()
                                {
                                    let index = usize::try_from(key).unwrap_or(0);
                                    // The hit path: one entry copy, no chain
                                    // call and no `Result`. The cold side keeps
                                    // the refusals.
                                    if let Some(entry) = table.get(index)
                                        && entry.generation == generation
                                    {
                                        *dest = entry.rgba;
                                        continue;
                                    }
                                    *dest = resolve_entry(
                                        table, lut, chain, ramp, generation, index, sample,
                                    )?;
                                    continue;
                                }
                                *dest = rgba_of_preset(
                                    lut,
                                    chain,
                                    std::slice::from_ref(sample),
                                    0,
                                    ramp,
                                )?;
                            }
                        } else {
                            for (dest, sample) in segment.chunks_exact_mut(repeat).zip(source) {
                                dest.fill(shaded_cached(
                                    table, lut, chain, ramp, generation, sample,
                                )?);
                            }
                        }
                    }
                    MonoSource::Compact(words) => {
                        let source = words.get(offset..end).ok_or(RasterError::Length)?;
                        if repeat == 1 {
                            for (dest, &word) in segment.iter_mut().zip(source) {
                                // A compact word is an exact unsigned integer in
                                // `0..=65535`, and the wide table keys every
                                // 16-bit stored integer, so the word's key is
                                // its value minus PRESET_KEY_MIN, which is
                                // `word + PRESET_KEY_OFFSET`. That is below
                                // PRESET_ENTRIES for every u16, so the whole
                                // compact range is keyable and the fallback
                                // below is unreachable. It stays, correct,
                                // because removing it would need an `unwrap`.
                                let index = usize::from(word) + PRESET_KEY_OFFSET;
                                if let Some(entry) = table.get(index) {
                                    if entry.generation == generation {
                                        *dest = entry.rgba;
                                        continue;
                                    }
                                    *dest = resolve_entry(
                                        table,
                                        lut,
                                        chain,
                                        ramp,
                                        generation,
                                        index,
                                        &Stored(f32::from(word)),
                                    )?;
                                    continue;
                                }
                                *dest = rgba_of_preset(
                                    lut,
                                    chain,
                                    std::slice::from_ref(&Stored(f32::from(word))),
                                    0,
                                    ramp,
                                )?;
                            }
                        } else {
                            for (dest, &word) in segment.chunks_exact_mut(repeat).zip(source) {
                                // The repeat-one arm's key, written out here
                                // too: every compact word keys directly, so a
                                // magnified compact tile pays no float bias,
                                // subtraction or bit comparison per sample.
                                // The generation miss and the (unreachable)
                                // table miss keep the repeat-one arm's own
                                // calls, so the bytes cannot move.
                                let index = usize::from(word) + PRESET_KEY_OFFSET;
                                let rgba = if let Some(entry) = table.get(index) {
                                    if entry.generation == generation {
                                        entry.rgba
                                    } else {
                                        resolve_entry(
                                            table,
                                            lut,
                                            chain,
                                            ramp,
                                            generation,
                                            index,
                                            &Stored(f32::from(word)),
                                        )?
                                    }
                                } else {
                                    rgba_of_preset(
                                        lut,
                                        chain,
                                        std::slice::from_ref(&Stored(f32::from(word))),
                                        0,
                                        ramp,
                                    )?
                                };
                                dest.fill(rgba);
                            }
                        }
                    }
                }
                previous = Some((source_y, &segment[..]));
                continue;
            }
            let mut remaining = &mut segment[..];
            for run in segment_columns.chunk_by(|a, b| a == b) {
                let (dest, rest) = remaining.split_at_mut(run.len());
                remaining = rest;
                let rgba = match run.first().copied() {
                    Some(u32::MAX) | None => OPAQUE_BLACK,
                    Some(x) => {
                        let offset = usize::try_from(x).map_err(|_| RasterError::Extent)?;
                        let sample = source_samples
                            .get(start + offset)
                            .ok_or(RasterError::Length)?;
                        shaded_cached(table, lut, chain, ramp, generation, &sample)?
                    }
                };
                dest.fill(rgba);
            }
            previous = Some((source_y, &segment[..]));
        }
    }
    Ok(())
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

pub(crate) fn pixel_count(extent: [u32; 2]) -> Result<usize, RasterError> {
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

/// Bit identity of the F-325 linear rewrite against the code it replaced.
///
/// The three draws and the per-corner blend are kept here verbatim under
/// `reference_` names, as `interpolation.rs` keeps the search its
/// `floor_fraction` replaced. Every test draws the same frame twice, once
/// through the shipped path and once through the reference, and compares the
/// bytes exactly. The views are random affine maps: rotation, a non-integer
/// zoom, pan, several extents and both device pixel ratios, so the
/// axis-aligned hoist and the rotated fallback are both reached.
#[cfg(test)]
mod linear_identity {
    use super::{
        Canvas, Colormap, ColourLutError, CpuRaster, DISPLAY_MEMO_ENTRIES, DISPLAY_MEMO_MASK,
        Index, InterpolationError, LinearMono, MaskHit, MonoSource, OPAQUE_BLACK, Presentation,
        PresentationMask, Pt, RasterError, RasterGrid, RasterQuality, Rgb, Stored, TexelDisplay,
        Transform, View, blend_points, centre_sample, css_of, display_of, index_map, pixel_count,
        pixel_index, preset_tables, rgba_from_rgb, write_pixel,
    };
    use crate::colour::{PresetAddress, linear_byte_ramp};
    use ocelli_pixel::{
        LutChain, MaskDisplay, ModalityTransform, PhotometricInterpretation,
        PresentationLutEvidence, VoiFunction, VoiTransform,
    };
    use ocelli_viewport::view::{Radians, Zoom, f32_from_f64};

    /// A deterministic xorshift64*, so a failing case reproduces from its seed.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        /// A value in `[0, 1)`, built from 53 random bits with no cast.
        fn unit(&mut self) -> f64 {
            let bits = (self.next() >> 11) & 0x000f_ffff_ffff_ffff;
            let high = u32::try_from(bits >> 21).unwrap_or(0);
            let low = u32::try_from(bits & 0x001f_ffff).unwrap_or(0);
            (f64::from(high) * 2_097_152.0 + f64::from(low)) / 9_007_199_254_740_992.0
        }

        fn between(&mut self, low: f64, high: f64) -> f64 {
            low + (high - low) * self.unit()
        }
    }

    fn mono_samples(columns: u32, rows: u32, rng: &mut Rng) -> Vec<Stored> {
        let pixels = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0);
        let mut out = Vec::with_capacity(pixels);
        for index in 0..pixels {
            let value = rng.next() % 4096;
            let integer = f32::from(u16::try_from(value).unwrap_or(0));
            // Every seventh sample is not a table key, so the chain path is
            // reached as well as the cached table. Negative zero is not a
            // table key either, because `preset_key` rejects it when
            // subtracting the bias does not reproduce its bits.
            let sample = if index % 7 == 3 {
                integer + 0.25
            } else if index % 11 == 5 {
                -0.0
            } else {
                integer
            };
            out.push(Stored(sample));
        }
        out
    }

    fn rgb_samples(columns: u32, rows: u32, rng: &mut Rng) -> Vec<Stored> {
        let pixels = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0);
        let mut out = Vec::with_capacity(pixels.saturating_mul(3));
        for _ in 0..pixels {
            for _ in 0..3 {
                let byte = rng.next() % 256;
                out.push(Stored(f32::from(u16::try_from(byte).unwrap_or(0))));
            }
        }
        out
    }

    fn random_view(rng: &mut Rng, css: f64, columns: u32, rows: u32, rotated: bool) -> View {
        let mut view = View::new();
        view.fit(css, css, columns, rows);
        view.set_zoom(Zoom::new(rng.between(0.35, 3.5)));
        if rotated {
            view.set_rotation(Radians::new(rng.between(-3.0, 3.0)));
        }
        let pan = Pt::<Canvas>::new(
            rng.between(-css * 0.4, css * 0.4),
            rng.between(-css * 0.4, css * 0.4),
            0.0,
        );
        assert!(view.set_pan(pan).is_ok());
        view
    }

    fn presentation(colormap: Colormap, center: f32, width: f32) -> Presentation {
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        assert!(modality.is_ok());
        let Ok(modality) = modality else {
            unreachable!("slope and intercept are finite");
        };
        let voi = VoiTransform::new(
            None,
            &[center],
            &[width],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        );
        assert!(voi.is_ok());
        let Ok(voi) = voi else {
            unreachable!("the window is inside the VOI domain");
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(chain.is_ok());
        let Ok(chain) = chain else {
            unreachable!("the monochrome chain is in domain");
        };
        Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            colormap,
        )
    }

    /// A mask over every third texel, so a masked frame mixes mask bytes with
    /// table bytes and is not a constant fill.
    fn mask(columns: u32, rows: u32) -> PresentationMask {
        let pixels = columns.saturating_mul(rows);
        let bytes = usize::try_from(pixels.div_ceil(8)).unwrap_or(usize::MAX);
        let mut overlay = vec![0_u8; bytes];
        for pixel in 0..pixels {
            let x = pixel % columns;
            let y = pixel / columns;
            if (x + y).is_multiple_of(3)
                && let Some(byte) =
                    overlay.get_mut(usize::try_from(pixel / 8).unwrap_or(usize::MAX))
            {
                *byte |= 1 << (pixel % 8);
            }
        }
        let built = PresentationMask::new(
            columns,
            rows,
            Some(overlay.into_boxed_slice()),
            None,
            MaskDisplay::PValue(65_535),
            None,
        );
        assert!(built.is_ok());
        match built {
            Ok(value) => value,
            Err(_) => unreachable!("the mask matches the source grid"),
        }
    }

    /// The linear monochrome draw this rewrite replaced, verbatim.
    impl CpuRaster {
        fn reference_mono_linear(
            &mut self,
            presentation: &Presentation,
            stored: &[Stored],
            source: [u32; 2],
            target: [u32; 2],
            map: &Transform<Canvas, Index>,
            out: &mut [u8],
        ) -> Result<(), RasterError> {
            if self.mask.is_some()
                && let Colormap::Stops = presentation.colormap()
            {
                return self.reference_mono_linear_colour_domain(
                    presentation,
                    stored,
                    source,
                    target,
                    map,
                    out,
                );
            }
            let ramp = crate::colour::linear_byte_ramp(presentation.chain());
            let mut y = 0_u32;
            while y < target[1] {
                let css_y = css_of(y, target[1], self.device[1], self.dpr)?;
                let mut x = 0_u32;
                while x < target[0] {
                    let css_x = css_of(x, target[0], self.device[0], self.dpr)?;
                    let rgba = match self.reference_blended_display_per_corner(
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
                            let rgb = crate::colour::preset_rgb(
                                table,
                                presentation.chain(),
                                display,
                                ramp,
                            )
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

        /// The linear colour draw this rewrite replaced, verbatim.
        fn reference_color_linear(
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
            let scratch = &self.rgb_scratch;
            let mask = self.mask.as_ref();
            let shutter = mask
                .and_then(|mask| mask.shutter_display())
                .map(crate::colour::mask_display_bytes);
            let overlay =
                mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display()));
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
                        match blend_points(
                            source[0],
                            source[1],
                            sample_x,
                            sample_y,
                            |column, row| channel(plane, column, row),
                        ) {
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

        /// The masked Stops linear draw this rewrite replaced, verbatim.
        fn reference_mono_linear_colour_domain(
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
                    if mask.and_then(|mask| mask.hit(pixel)).is_some() {
                        continue;
                    }
                    let display = floats.get(index).copied().unwrap_or(0.0);
                    let rgb = crate::colour::preset_rgb(table, chain, display, ramp).map_err(
                        |error| match error {
                            ColourLutError::Length => RasterError::Length,
                            ColourLutError::Unavailable => RasterError::Unavailable,
                        },
                    )?;
                    *slot = rgb;
                }
            }
            self.reference_color_linear(source, target, map, out)
        }

        /// The per-corner monochrome blend this rewrite replaced, verbatim.
        fn reference_blended_display_per_corner(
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
            let overlay =
                mask.map(|mask| crate::colour::mask_display_bytes(mask.overlay_display()));
            let blended = blend_points(source[0], source[1], x, y, |column, row| {
                let texel = pixel_index(column, row, source[0]).ok()?;
                let pixel = u32::try_from(texel).unwrap_or(u32::MAX);
                if let Some(hit) = mask.and_then(|mask| mask.hit(pixel)) {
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
    }

    /// Bytes one settled draw of `target` writes.
    fn frame_bytes(target: [u32; 2]) -> usize {
        let pixels = u64::from(target[0]) * u64::from(target[1]);
        usize::try_from(pixels).unwrap_or(0).saturating_mul(4)
    }

    fn opened(css: f64, dpr: f64) -> CpuRaster {
        let built = CpuRaster::open(css, css, dpr);
        assert!(built.is_ok());
        match built {
            Ok(mut raster) => {
                assert!(raster.set_interpolation(1).is_ok());
                raster
            }
            Err(_) => unreachable!("the canvas is finite and positive"),
        }
    }

    fn settled(raster: &mut CpuRaster, target: [u32; 2]) -> RasterQuality {
        raster.invalidate();
        assert_eq!(raster.device(), target);
        RasterQuality::Settled {
            generation: raster.generation(),
        }
    }

    fn mono_case(
        columns: u32,
        rows: u32,
        css: f64,
        dpr: f64,
        seed: u64,
        colormap: Colormap,
        masked: bool,
    ) {
        let mut rng = Rng(seed);
        let rotated = rng.next().is_multiple_of(2);
        let view = random_view(&mut rng, css, columns, rows, rotated);
        let stored = mono_samples(columns, rows, &mut rng);
        let presentation = presentation(colormap, f32_from_f64(rng.between(600.0, 2600.0)), 4096.0);
        let mut raster = opened(css, dpr);
        if masked {
            raster.set_mask(Some(std::rc::Rc::new(mask(columns, rows))));
        }
        assert!(raster.reserve_source(columns, rows).is_ok());
        let target = raster.device();
        let quality = settled(&mut raster, target);
        let mut shipped = vec![0_u8; frame_bytes(target)];
        let drawn = raster.raster_into(
            &view,
            &presentation,
            &stored,
            RasterGrid {
                source: [columns, rows],
                target,
            },
            quality,
            &mut shipped,
        );
        assert!(drawn.is_ok(), "seed {seed}: {drawn:?}");
        let map = index_map(&view, [columns, rows]);
        assert!(map.is_ok(), "seed {seed}");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        let mut reference = vec![0_u8; frame_bytes(target)];
        let old = raster.reference_mono_linear(
            &presentation,
            &stored,
            [columns, rows],
            target,
            &map,
            &mut reference,
        );
        assert!(old.is_ok(), "seed {seed}: {old:?}");
        assert_eq!(shipped, reference, "seed {seed}, {columns}x{rows}");
    }

    fn rgb_case(columns: u32, rows: u32, css: f64, dpr: f64, seed: u64, masked: bool) {
        let mut rng = Rng(seed);
        let rotated = rng.next().is_multiple_of(2);
        let view = random_view(&mut rng, css, columns, rows, rotated);
        let stored = rgb_samples(columns, rows, &mut rng);
        let mut raster = opened(css, dpr);
        if masked {
            raster.set_mask(Some(std::rc::Rc::new(mask(columns, rows))));
        }
        assert!(raster.reserve_source(columns, rows).is_ok());
        let target = raster.device();
        let quality = settled(&mut raster, target);
        let mut shipped = vec![0_u8; frame_bytes(target)];
        let drawn = raster.raster_rgb_into(
            &view,
            &stored,
            RasterGrid {
                source: [columns, rows],
                target,
            },
            quality,
            &mut shipped,
        );
        assert!(drawn.is_ok(), "seed {seed}: {drawn:?}");
        let map = index_map(&view, [columns, rows]);
        assert!(map.is_ok(), "seed {seed}");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        // The shipped draw prepared the scratch with the same transform and
        // window, so the reference reads exactly that prepared RGB.
        let mut reference = vec![0_u8; frame_bytes(target)];
        let old = raster.reference_color_linear([columns, rows], target, &map, &mut reference);
        assert!(old.is_ok(), "seed {seed}: {old:?}");
        assert_eq!(shipped, reference, "seed {seed}, {columns}x{rows}");
    }

    /// One random frame's extent, canvas size and device pixel ratio.
    fn random_frame(rng: &mut Rng) -> (u32, u32, f64, f64) {
        let columns = u32::try_from(rng.next() % 90).unwrap_or(0) + 1;
        let rows = u32::try_from(rng.next() % 90).unwrap_or(0) + 1;
        let css = rng.between(8.0, 96.0);
        let dpr = if rng.next().is_multiple_of(2) {
            1.0
        } else {
            rng.between(1.0, 2.5)
        };
        (columns, rows, css, dpr)
    }

    /// Extents and device pixel ratios, both axes and both colormaps.
    const EXTENTS: [(u32, u32, f64, f64); 7] = [
        (1, 1, 4.0, 1.0),
        (3, 5, 9.0, 1.0),
        (17, 9, 40.0, 1.5),
        (64, 48, 80.0, 2.0),
        (129, 77, 100.0, 1.25),
        (256, 33, 120.0, 1.0),
        (2, 511, 60.0, 2.0),
    ];

    /// A realistic signed CT frame: air at -1024, a body of 0 to 1500 and
    /// some metal at 3000, with every eleventh sample fractional so the chain
    /// path is reached as well as the preset table.
    fn signed_ct_samples(columns: u32, rows: u32) -> Vec<Stored> {
        let pixels = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0);
        (0..pixels)
            .map(|index| {
                let value = if index % 11 == 0 {
                    3000.0
                } else if index % 3 == 0 {
                    f32::from(u16::try_from(index % 1501).unwrap_or(0))
                } else {
                    -1024.0
                };
                Stored(value)
            })
            .collect()
    }

    /// Every unsigned 16-bit stored value, cycled over the frame.
    fn every_u16_sample(columns: u32, rows: u32) -> Vec<Stored> {
        let pixels = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0);
        (0..pixels)
            .map(|index| Stored(f32::from(u16::try_from(index % 65_536).unwrap_or(0))))
            .collect()
    }

    /// Draw one pinned frame through the shipped path and the reference path,
    /// and require the bytes to be identical.
    ///
    /// The reference is the draw this rewrite replaced, kept verbatim above,
    /// so the assertion is the whole per-pixel pipeline: coordinate, floor,
    /// four corner chain reads, the weights and sum order, the preset address
    /// and the bytes.
    #[allow(clippy::too_many_arguments)]
    fn pinned_case(
        label: &str,
        view: &View,
        columns: u32,
        rows: u32,
        css: [f64; 2],
        dpr: f64,
        stored: &[Stored],
        presentation: &Presentation,
        mask: Option<std::rc::Rc<PresentationMask>>,
    ) {
        let built = CpuRaster::open(css[0], css[1], dpr);
        assert!(built.is_ok(), "{label}");
        let Ok(mut raster) = built else {
            unreachable!("asserted above");
        };
        assert!(raster.set_interpolation(1).is_ok(), "{label}");
        raster.set_mask(mask);
        assert!(raster.reserve_source(columns, rows).is_ok(), "{label}");
        let target = raster.device();
        let quality = settled(&mut raster, target);
        let mut shipped = vec![0_u8; frame_bytes(target)];
        let drawn = raster.raster_into(
            view,
            presentation,
            stored,
            RasterGrid {
                source: [columns, rows],
                target,
            },
            quality,
            &mut shipped,
        );
        assert!(drawn.is_ok(), "{label}: {drawn:?}");
        let map = index_map(view, [columns, rows]);
        assert!(map.is_ok(), "{label}");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        let mut reference = vec![0_u8; frame_bytes(target)];
        let old = raster.reference_mono_linear(
            presentation,
            stored,
            [columns, rows],
            target,
            &map,
            &mut reference,
        );
        assert!(old.is_ok(), "{label}: {old:?}");
        assert_eq!(shipped, reference, "{label}");
    }

    /// One settled draw of `stored` through `presentation`, the frame bytes.
    fn settled_draw(
        raster: &mut CpuRaster,
        view: &View,
        stored: &[Stored],
        presentation: &Presentation,
        source: [u32; 2],
    ) -> Vec<u8> {
        raster.invalidate();
        let target = raster.device();
        let quality = settled(raster, target);
        let mut out = vec![0_u8; frame_bytes(target)];
        let drawn = raster.raster_into(
            view,
            presentation,
            stored,
            RasterGrid { source, target },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok_and(|result| result.wrote), "{drawn:?}");
        out
    }

    #[test]
    fn filtered_source_precedes_downsampling() -> Result<(), RasterError> {
        // PS3.3 C.11.2.1.2 LINEAR at 128/256. The lone 160 must
        // contribute exactly 40 to its source texel even at half scale.
        let mut view = View::new();
        view.fit(16.0, 16.0, 32, 32);
        let mut raster = wrap_raster(0, [32, 32]);
        let grey = presentation(Colormap::Grey, 128.0, 256.0);
        let mut samples = [Stored(0.0); 1024];
        samples[17 * 32 + 17] = Stored(160.0);
        raster.set_filter(2 * 256 + 100)?;
        assert!(raster.set_interpolation(1).is_err());
        let bytes = settled_draw(&mut raster, &view, &samples, &grey, [32, 32]);
        assert_eq!(bytes.get(544..548), Some([40, 40, 40, 255].as_slice()));
        raster.set_filter(0)?;
        let bytes = settled_draw(&mut raster, &view, &samples, &grey, [32, 32]);
        assert_eq!(bytes.get(544..548), Some([160, 160, 160, 255].as_slice()));
        Ok(())
    }

    /// A raster for the wrap tests, in `mode`, with its source reserved.
    fn wrap_raster(mode: u32, source: [u32; 2]) -> CpuRaster {
        let built = CpuRaster::open(16.0, 16.0, 1.0);
        let Ok(mut raster) = built else {
            unreachable!("canvas inputs are finite and positive");
        };
        assert!(raster.set_interpolation(mode).is_ok());
        assert!(raster.reserve_source(source[0], source[1]).is_ok());
        raster
    }

    /// The linear epoch's wrap clears the corner memo. The first draw stamps
    /// its entries with epoch 1, and the wrapped epoch restarts at 1, so
    /// without the clear the second draw would read the first draw's corner
    /// displays for a different frame.
    #[test]
    fn a_wrapped_linear_epoch_never_serves_an_older_draws_corners() {
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let source = [16_u32, 16];
        let mut view = View::new();
        view.fit(16.0, 16.0, source[0], source[1]);
        view.set_zoom(Zoom::new(1.5));
        let first = signed_ct_samples(source[0], source[1]);
        let second: Vec<Stored> = first.iter().map(|sample| Stored(-sample.0)).collect();
        let mut raster = wrap_raster(1, source);
        raster.linear_epoch = 0;
        let _ = settled_draw(&mut raster, &view, &first, &grey, source);
        assert_eq!(raster.linear_epoch, 1, "the first draw stamps epoch 1");
        raster.linear_epoch = u32::MAX;
        let wrapped = settled_draw(&mut raster, &view, &second, &grey, source);
        assert_eq!(raster.linear_epoch, 1, "the epoch wrapped past zero to 1");
        let mut fresh = wrap_raster(1, source);
        let expected = settled_draw(&mut fresh, &view, &second, &grey, source);
        assert_eq!(wrapped, expected);
    }

    /// The table generation's wrap clears the preset table. The first draw
    /// resolves its entries at generation 1, and the wrapped generation
    /// restarts at 1, so without the clear the second presentation would be
    /// served the first presentation's bytes.
    #[test]
    fn a_wrapped_table_generation_never_serves_an_older_presentation() {
        let narrow = presentation(Colormap::Grey, 40.0, 400.0);
        let wide = presentation(Colormap::Grey, 500.0, 3000.0);
        let source = [16_u32, 16];
        let mut view = View::new();
        view.fit(16.0, 16.0, source[0], source[1]);
        let samples = signed_ct_samples(source[0], source[1]);
        let mut raster = wrap_raster(0, source);
        raster.table_generation = 0;
        let _ = settled_draw(&mut raster, &view, &samples, &narrow, source);
        assert_eq!(raster.table_generation, 1, "the first draw resolves at 1");
        raster.table_generation = u32::MAX;
        let wrapped = settled_draw(&mut raster, &view, &samples, &wide, source);
        assert_eq!(
            raster.table_generation, 1,
            "the generation wrapped past zero to 1"
        );
        let mut fresh = wrap_raster(0, source);
        let expected = settled_draw(&mut fresh, &view, &samples, &wide, source);
        assert_eq!(wrapped, expected);
    }

    #[test]
    fn linear_mono_is_byte_identical_on_a_flipped_minified_view() {
        // A horizontal flip walks the source backwards, so the carry takes its
        // mirrored branch, and a 2x minification steps two texels per target
        // column, so that branch's adjacency guard must refuse every carry.
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let (columns, rows) = (64_u32, 64_u32);
        let css = [32.0_f64, 32.0];
        let ct = signed_ct_samples(columns, rows);
        let mut flipped = View::new();
        flipped.fit(css[0], css[1], columns, rows);
        flipped.set_flip_horizontal(true);
        pinned_case(
            "flipped 2x minified",
            &flipped,
            columns,
            rows,
            css,
            1.0,
            &ct,
            &grey,
            None,
        );
    }

    /// The linear draw's edge guards, on extents the main sweep does not
    /// reach.
    ///
    /// An 8 by 4 source with 0.9 by 1.0 mm spacing keeps the rows integer and
    /// the columns fractional, so the forward carry reaches the last row and
    /// must not read a corner one row past it. A 2 by 8 source drawn into a
    /// one-column device makes every carried corner belong to one column, so
    /// the carry must not serve a corner from another source row. Both are
    /// reachable: a non-square CT at
    /// a fitted zoom, and the reduced interaction grid of a two-pixel-wide
    /// canvas. A fitted 3x magnification and anisotropic spacing into a
    /// one-column device pin the carry's column and row neighbour flags.
    #[test]
    fn linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents() {
        let grey = presentation(Colormap::Grey, 40.0, 400.0);

        let (columns, rows) = (8_u32, 4_u32);
        let css = [8.0_f64, 4.0];
        let ct = signed_ct_samples(columns, rows);
        let mut spaced = View::new();
        spaced.fit(css[0], css[1], columns, rows);
        spaced.set_spacing(0.9, 1.0);
        pinned_case(
            "integer rows, fractional columns",
            &spaced,
            columns,
            rows,
            css,
            1.0,
            &ct,
            &grey,
            None,
        );

        let (columns, rows) = (2_u32, 8_u32);
        let css = [1.0_f64, 8.0];
        let ct = signed_ct_samples(columns, rows);
        let mut thin = View::new();
        thin.fit(css[0], css[1], columns, rows);
        pinned_case(
            "one-column device",
            &thin,
            columns,
            rows,
            css,
            1.0,
            &ct,
            &grey,
            None,
        );

        // A fitted 3x magnification puts consecutive columns on one source
        // index with different fractions, so the carry must compare the
        // column neighbour flag as well as the index.
        let (columns, rows) = (16_u32, 16_u32);
        let css = [48.0_f64, 48.0];
        let ct = signed_ct_samples(columns, rows);
        let mut magnified = View::new();
        magnified.fit(css[0], css[1], columns, rows);
        pinned_case(
            "fitted 3x magnification",
            &magnified,
            columns,
            rows,
            css,
            1.0,
            &ct,
            &grey,
            None,
        );

        // Anisotropic spacing into a one-column device carries from the end
        // of one row to the start of the next, so the carry must compare the
        // row neighbour flag as well as the index.
        let (columns, rows) = (2_u32, 8_u32);
        let css = [1.0_f64, 24.0];
        let ct = signed_ct_samples(columns, rows);
        for (label, spacing) in [("tall spacing", (1.0, 6.0)), ("wide spacing", (6.0, 1.0))] {
            let mut tall = View::new();
            tall.fit(css[0], css[1], columns, rows);
            tall.set_spacing(spacing.0, spacing.1);
            pinned_case(label, &tall, columns, rows, css, 1.0, &ct, &grey, None);
        }
    }

    /// Samples spread through the Grey 40/400 window, so a placeholder
    /// corner that leaks into a blend changes the displayed byte. The
    /// `signed_ct_samples` air value displays as 0, the placeholder's own
    /// byte, and would hide such a leak.
    fn windowed_samples(columns: u32, rows: u32) -> Vec<Stored> {
        let pixels = u64::from(columns) * u64::from(rows);
        (0..pixels)
            .map(|index| {
                let step = (index * 7919 + 13) % 400;
                Stored(f32::from(u16::try_from(step).unwrap_or(0)) - 160.0)
            })
            .collect()
    }

    /// The corner carry's guards on every small extent, F-325.
    ///
    /// Every source from 2 by 2 to 10 by 10 is drawn into a range of device
    /// extents, under each flip pair and a range of spacings, plus a
    /// minified pan and a magnified pan, and each draw must match
    /// `reference_mono_linear` byte for byte. Small extents put the carry on
    /// every arm: one source index under consecutive columns, a carry that
    /// survives a target row, and the mirrored walk. Each of the carry's
    /// neighbour flag equality comparisons turns this red when it is
    /// removed, so a guard is pinned by the sweep rather than by one view
    /// named after it. The mirrored arm's `column.neighbour` check is pinned
    /// by `linear_mono_is_byte_identical_with_non_finite_samples`, and its
    /// `carry.column_neighbour` check is redundant.
    #[test]
    fn linear_mono_is_byte_identical_on_every_small_extent() {
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let flips = [(false, false), (true, false), (false, true), (true, true)];
        let spacings = [
            (1.0, 1.0),
            (1.0, 3.0),
            (3.0, 1.0),
            (0.9, 1.0),
            (1.0, 6.0),
            (6.0, 1.0),
            (1.7, 0.6),
        ];
        for columns in 2_u32..=10 {
            for rows in 2_u32..=10 {
                let samples = windowed_samples(columns, rows);
                for width in [1.0_f64, 2.0, 3.0, 5.0, 8.0, 12.0] {
                    for height in [1.0_f64, 2.0, 3.0, 5.0, 8.0, 13.0, 24.0] {
                        let css = [width, height];
                        for (horizontal, vertical) in flips {
                            for (x, y) in spacings {
                                let mut view = View::new();
                                view.fit(width, height, columns, rows);
                                view.set_spacing(x, y);
                                view.set_flip_horizontal(horizontal);
                                view.set_flip_vertical(vertical);
                                let label = format!(
                                    "{columns}x{rows} css {width}x{height} flip \
                                     {horizontal},{vertical} spacing ({x},{y})"
                                );
                                pinned_case(
                                    &label, &view, columns, rows, css, 1.0, &samples, &grey, None,
                                );
                            }
                        }
                    }
                }
            }
        }

        // A minified frame panned off the texel grid, and a deep
        // magnification panned by half texels, each also flipped.
        let (columns, rows) = (64_u32, 64_u32);
        let samples = windowed_samples(columns, rows);
        for (label, css, zoom, pan) in [
            ("minified pan", [48.0_f64, 48.0], 0.7, (0.85, 0.425)),
            ("magnified pan", [16.0_f64, 16.0], 48.0, (2.5, 2.5)),
        ] {
            for horizontal in [false, true] {
                let mut view = View::new();
                view.fit(css[0], css[1], columns, rows);
                view.set_zoom(Zoom::new(zoom));
                assert!(view.set_pan(Pt::<Canvas>::new(pan.0, pan.1, 0.0)).is_ok());
                view.set_flip_horizontal(horizontal);
                let label = format!("{label} flip {horizontal}");
                pinned_case(
                    &label, &view, columns, rows, css, 1.0, &samples, &grey, None,
                );
            }
        }
    }

    /// The mirrored carry on non-finite samples, F-325.
    ///
    /// A mirrored pixel whose column fraction is zero reads no right
    /// neighbour, and the reference blends a 0.0 there at zero weight. A
    /// carried display of NaN at that corner would make the blend NaN, so
    /// the mirrored arm's `column.neighbour` check keeps the carry out. The
    /// f32 commit path stores a caller's NaN samples unchecked, so the case
    /// is reachable. NaN fills every third column at each phase, under
    /// minifying, unit and magnifying zooms and both horizontal flips.
    #[test]
    fn linear_mono_is_byte_identical_with_non_finite_samples() {
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        for columns in 2_u32..=12 {
            for rows in 2_u32..=4 {
                for phase in 0_u32..3 {
                    let samples: Vec<Stored> = windowed_samples(columns, rows)
                        .into_iter()
                        .zip(0_u32..)
                        .map(|(sample, index)| {
                            if (index % columns + phase) % 3 == 0 {
                                Stored(f32::NAN)
                            } else {
                                sample
                            }
                        })
                        .collect();
                    for width in 2_u32..=12 {
                        let css = [f64::from(width), 3.0];
                        for zoom in [1.0_f64, 0.5, 0.6, 2.0 / 3.0, 0.75, 1.5, 3.0] {
                            for flip in [false, true] {
                                let mut view = View::new();
                                view.fit(css[0], css[1], columns, rows);
                                view.set_zoom(Zoom::new(zoom));
                                view.set_flip_horizontal(flip);
                                let label = format!(
                                    "{columns}x{rows} phase {phase} css {width} zoom {zoom} flip {flip}"
                                );
                                pinned_case(
                                    &label, &view, columns, rows, css, 1.0, &samples, &grey, None,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// The pinned views, sources and presentations the linear draw must keep
    /// byte-identical.
    ///
    /// Every case is drawn through both paths. The camera cases use a small
    /// source so the sweep stays quick; the 7 by 5 case is the one extent the
    /// task names, into a 512 by 384 device extent.
    #[test]
    fn linear_mono_is_byte_identical_on_the_pinned_cases() {
        let columns = 96_u32;
        let rows = 64_u32;
        let css = [120.0_f64, 90.0];
        let dpr = 1.5_f64;
        let ct = signed_ct_samples(columns, rows);
        let wide = every_u16_sample(columns, rows);
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let stops = presentation(Colormap::Stops, 40.0, 400.0);

        let mut identity = View::new();
        identity.fit(css[0], css[1], columns, rows);
        pinned_case(
            "identity signed CT",
            &identity,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            None,
        );
        pinned_case(
            "identity all u16",
            &identity,
            columns,
            rows,
            css,
            dpr,
            &wide,
            &grey,
            None,
        );

        for zoom in [2.0_f64, 3.7] {
            let mut view = identity;
            view.set_zoom(Zoom::new(zoom));
            pinned_case(
                &format!("zoom {zoom}"),
                &view,
                columns,
                rows,
                css,
                dpr,
                &ct,
                &grey,
                None,
            );
        }

        // A half-pixel pan, so every axis fraction is 0.5 and the corner
        // reuse's neighbour arms are reached.
        let mut panned = identity;
        assert!(panned.set_pan(Pt::<Canvas>::new(0.5, 0.5, 0.0)).is_ok());
        pinned_case(
            "half-pixel pan",
            &panned,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            None,
        );

        for (label, radians) in [
            ("rotation 90", std::f64::consts::FRAC_PI_2),
            ("rotation 30", std::f64::consts::PI / 6.0),
        ] {
            let mut view = identity;
            view.set_rotation(Radians::new(radians));
            pinned_case(label, &view, columns, rows, css, dpr, &ct, &grey, None);
        }

        for (label, horizontal, vertical) in [
            ("flip horizontal", true, false),
            ("flip vertical", false, true),
            ("flip both", true, true),
        ] {
            let mut view = identity;
            view.set_flip_horizontal(horizontal);
            view.set_flip_vertical(vertical);
            pinned_case(label, &view, columns, rows, css, dpr, &ct, &grey, None);
        }

        // Non-square pixel spacing, so the two axes scale differently.
        let mut spaced = identity;
        spaced.set_spacing(0.7, 1.9);
        pinned_case(
            "non-square spacing",
            &spaced,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            None,
        );

        // The frame edges: a minified image with all four borders inside the
        // canvas, and a magnified one panned past the left and top edges.
        let mut minified = identity;
        minified.set_zoom(Zoom::new(0.7));
        assert!(minified.set_pan(Pt::<Canvas>::new(-9.5, 6.5, 0.0)).is_ok());
        pinned_case(
            "edges minified",
            &minified,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            None,
        );
        let mut cropped = identity;
        cropped.set_zoom(Zoom::new(2.0));
        assert!(
            cropped
                .set_pan(Pt::<Canvas>::new(-33.5, -21.5, 0.0))
                .is_ok()
        );
        pinned_case(
            "edges cropped",
            &cropped,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            None,
        );

        // A masked frame on both colormaps. Stops takes the colour-domain
        // tail; Grey substitutes at the corner read.
        let overlay = mask(columns, rows);
        pinned_case(
            "masked grey",
            &identity,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &grey,
            Some(std::rc::Rc::new(overlay)),
        );
        pinned_case(
            "masked stops",
            &identity,
            columns,
            rows,
            css,
            dpr,
            &ct,
            &stops,
            Some(std::rc::Rc::new(mask(columns, rows))),
        );

        // The task's own extent: a 7 by 5 source magnified into 512 by 384.
        let small_columns = 7_u32;
        let small_rows = 5_u32;
        let small = signed_ct_samples(small_columns, small_rows);
        let small_css = [512.0_f64, 384.0];
        let mut small_view = View::new();
        small_view.fit(small_css[0], small_css[1], small_columns, small_rows);
        pinned_case(
            "7x5 into 512x384",
            &small_view,
            small_columns,
            small_rows,
            small_css,
            1.0,
            &small,
            &grey,
            None,
        );

        // Every unsigned 16-bit value exactly once: 256 by 256 is 65,536
        // samples, so the frame is the whole stored range rather than a
        // prefix of it.
        let full_columns = 256_u32;
        let full_rows = 256_u32;
        let full = every_u16_sample(full_columns, full_rows);
        let full_css = [256.0_f64, 256.0];
        let mut full_view = View::new();
        full_view.fit(full_css[0], full_css[1], full_columns, full_rows);
        pinned_case(
            "every u16 value",
            &full_view,
            full_columns,
            full_rows,
            full_css,
            1.0,
            &full,
            &grey,
            None,
        );
    }

    /// Draw one frame on a raster that already drew another, and require the
    /// second frame to equal the reference path's frame for the second state
    /// alone.
    ///
    /// A cache that serves the first state's geometry or memo fails here,
    /// because the reference never reads either cache.
    fn reused_second_frame(
        raster: &mut CpuRaster,
        first: (&View, &Presentation),
        second: (&View, &Presentation),
        stored: &[Stored],
        source: [u32; 2],
        label: &str,
    ) {
        let target = raster.device();
        let mut out = vec![0_u8; frame_bytes(target)];
        let quality = settled(raster, target);
        let drawn = raster.raster_into(
            first.0,
            first.1,
            stored,
            RasterGrid { source, target },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "{label} first: {drawn:?}");
        let quality = settled(raster, target);
        let drawn = raster.raster_into(
            second.0,
            second.1,
            stored,
            RasterGrid { source, target },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "{label} second: {drawn:?}");
        let map = index_map(second.0, source);
        assert!(map.is_ok(), "{label}");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        let mut reference = vec![0_u8; frame_bytes(target)];
        let old =
            raster.reference_mono_linear(second.1, stored, source, target, &map, &mut reference);
        assert!(old.is_ok(), "{label}: {old:?}");
        assert_eq!(out, reference, "{label}");
    }

    /// Mutation proof for [`super::LinearGeometry`]'s key: a changed camera
    /// must rebuild the per-axis footprints.
    #[test]
    fn the_linear_geometry_rebuilds_when_the_camera_changes() {
        let columns = 64_u32;
        let rows = 48_u32;
        let css = 80.0_f64;
        let stored = signed_ct_samples(columns, rows);
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let mut raster = opened(css, 1.25);
        assert!(raster.reserve_source(columns, rows).is_ok());
        let mut first = View::new();
        first.fit(css, css, columns, rows);
        let mut second = first;
        second.set_zoom(Zoom::new(3.0));
        second.set_rotation(Radians::new(0.4));
        assert!(second.set_pan(Pt::<Canvas>::new(7.5, -3.5, 0.0)).is_ok());
        reused_second_frame(
            &mut raster,
            (&first, &grey),
            (&second, &grey),
            &stored,
            [columns, rows],
            "camera change",
        );
    }

    /// The colour routes refresh the cached linear geometry too. A linear
    /// RGB frame and a linear converted frame are each drawn under one camera
    /// and then under a zoomed and panned one on the same raster, and the
    /// second frame must equal a fresh raster's. A route that reused the
    /// first camera's footprints would resample through the old view.
    #[test]
    fn the_colour_routes_rebuild_the_linear_geometry_when_the_camera_changes() {
        let columns = 64_u32;
        let rows = 48_u32;
        let css = 80.0_f64;
        let stored = rgb_samples(columns, rows, &mut Rng(0x5eed));
        let mut first = View::new();
        first.fit(css, css, columns, rows);
        let mut second = first;
        second.set_zoom(Zoom::new(3.0));
        assert!(second.set_pan(Pt::<Canvas>::new(7.5, -3.5, 0.0)).is_ok());
        let grid = |raster: &CpuRaster| RasterGrid {
            source: [columns, rows],
            target: raster.device(),
        };
        for converted in [false, true] {
            let draw = |raster: &mut CpuRaster, view: &View| -> Vec<u8> {
                let target = raster.device();
                let quality = settled(raster, target);
                let mut out = vec![0_u8; frame_bytes(target)];
                let at = grid(raster);
                let drawn = if converted {
                    raster.raster_converted_rgb_into(
                        view,
                        &super::ColourWindow::initial(),
                        &stored,
                        at,
                        quality,
                        &mut out,
                    )
                } else {
                    raster.raster_rgb_into(view, &stored, at, quality, &mut out)
                };
                assert!(drawn.is_ok(), "converted {converted}: {drawn:?}");
                out
            };
            let mut raster = opened(css, 1.25);
            assert!(raster.reserve_source(columns, rows).is_ok());
            let before = draw(&mut raster, &first);
            let after = draw(&mut raster, &second);
            let mut fresh_raster = opened(css, 1.25);
            assert!(fresh_raster.reserve_source(columns, rows).is_ok());
            let fresh = draw(&mut fresh_raster, &second);
            assert_ne!(
                before, after,
                "converted {converted}: the camera reaches the bytes"
            );
            assert_eq!(
                after, fresh,
                "converted {converted}: a stale geometry was served"
            );
        }
    }

    /// Mutation proof for [`super::TexelDisplay`]'s epoch: a changed window
    /// must not serve the previous draw's chain output.
    #[test]
    fn the_linear_corner_memo_is_not_served_across_draws() {
        let columns = 64_u32;
        let rows = 48_u32;
        let css = 80.0_f64;
        let stored = signed_ct_samples(columns, rows);
        let first = presentation(Colormap::Grey, 40.0, 400.0);
        let second = presentation(Colormap::Grey, 1200.0, 300.0);
        let mut raster = opened(css, 1.0);
        assert!(raster.reserve_source(columns, rows).is_ok());
        let mut view = View::new();
        view.fit(css, css, columns, rows);
        view.set_zoom(Zoom::new(2.0));
        reused_second_frame(
            &mut raster,
            (&view, &first),
            (&view, &second),
            &stored,
            [columns, rows],
            "window change",
        );
    }

    /// Mutation proof for [`super::TexelDisplay`]'s texel key: two distinct
    /// texels that map to the same memo slot must never serve each other's
    /// chain output.
    #[test]
    fn the_linear_corner_memo_does_not_alias_two_texels_in_one_slot() {
        let texels = 4102_usize;
        let stored: Vec<Stored> = (0..texels)
            .map(|index| match index {
                5 => Stored(5.0),
                4101 => Stored(400.0),
                _ => Stored(-1024.0),
            })
            .collect();
        assert_eq!(5 & DISPLAY_MEMO_MASK, 4101 & DISPLAY_MEMO_MASK);
        let presentation = presentation(Colormap::Grey, 40.0, 400.0);
        let chain = presentation.chain();
        let (grey, _) = preset_tables().unwrap_or_else(|error| unreachable!("{error:?}"));
        let preset = PresetAddress::new(&grey, chain, linear_byte_ramp(chain))
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        let mut memo = [TexelDisplay::EMPTY; DISPLAY_MEMO_ENTRIES];
        let mut mono = LinearMono {
            preset,
            chain,
            samples: MonoSource::Stored(&stored),
            width: texels,
            mask: None,
            shutter: None,
            overlay: None,
            memo: &mut memo,
            epoch: 1,
            carry_enabled: false,
            carry: None,
        };
        let first = mono
            .corner(5)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        let second = mono
            .corner(4101)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        assert_ne!(
            first.to_bits(),
            second.to_bits(),
            "one slot served two texels one display"
        );
        let entry = mono
            .memo
            .get(4101 & DISPLAY_MEMO_MASK)
            .unwrap_or_else(|| unreachable!("the slot is inside the memo"));
        assert_eq!(
            entry.texel, 4101_usize,
            "the entry records the slot's second texel"
        );
        let again = mono
            .corner(5)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        assert_eq!(
            again.to_bits(),
            first.to_bits(),
            "the slot mate evicted the first texel"
        );
    }

    /// Mutation proof for the texel key's width: a texel at or above 2^32
    /// must be served only the entry it stamped, never one its slot mate
    /// stamped. The memo is stamped by hand because a plane that long cannot
    /// be allocated; the unstamped texel falls through to the source read,
    /// which fails on the short plane.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn the_linear_corner_memo_keys_texels_above_the_u32_range() {
        let base = 1_usize << 32;
        let first = base + 5;
        let second = base + 4101;
        assert_eq!(first & DISPLAY_MEMO_MASK, second & DISPLAY_MEMO_MASK);
        let stored = [Stored(5.0)];
        let presentation = presentation(Colormap::Grey, 40.0, 400.0);
        let chain = presentation.chain();
        let (grey, _) = preset_tables().unwrap_or_else(|error| unreachable!("{error:?}"));
        let preset = PresetAddress::new(&grey, chain, linear_byte_ramp(chain))
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        let mut memo = [TexelDisplay::EMPTY; DISPLAY_MEMO_ENTRIES];
        let Some(stamped) = memo.get_mut(first & DISPLAY_MEMO_MASK) else {
            unreachable!("the slot is inside the memo");
        };
        *stamped = TexelDisplay {
            texel: first,
            epoch: 1,
            display: 7.0,
        };
        let mut mono = LinearMono {
            preset,
            chain,
            samples: MonoSource::Stored(&stored),
            width: 1,
            mask: None,
            shutter: None,
            overlay: None,
            memo: &mut memo,
            epoch: 1,
            carry_enabled: false,
            carry: None,
        };
        let served = mono
            .corner(first)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        assert_eq!(
            served.to_bits(),
            7.0_f32.to_bits(),
            "the texel reads the entry it stamped"
        );
        assert!(
            matches!(mono.corner(second), Err(RasterError::Length)),
            "a texel above 2^32 was served its slot mate's entry"
        );
    }

    /// Mutation proof for the key's source extent: a changed source grid must
    /// rebuild the per-axis footprints.
    #[test]
    fn the_linear_geometry_rebuilds_when_the_source_changes() {
        let first_source = [64_u32, 48];
        let second_source = [48_u32, 64];
        let first_stored = signed_ct_samples(first_source[0], first_source[1]);
        let second_stored = signed_ct_samples(second_source[0], second_source[1]);
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let css = 80.0_f64;
        let mut raster = opened(css, 1.0);
        assert!(raster.reserve_source(64, 64).is_ok());
        let mut first = View::new();
        first.fit(css, css, first_source[0], first_source[1]);
        let mut second = View::new();
        second.fit(css, css, second_source[0], second_source[1]);
        let target = raster.device();
        let mut out = vec![0_u8; frame_bytes(target)];
        let quality = settled(&mut raster, target);
        let drawn = raster.raster_into(
            &first,
            &grey,
            &first_stored,
            RasterGrid {
                source: first_source,
                target,
            },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "source change first: {drawn:?}");
        let quality = settled(&mut raster, target);
        let drawn = raster.raster_into(
            &second,
            &grey,
            &second_stored,
            RasterGrid {
                source: second_source,
                target,
            },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "source change second: {drawn:?}");
        let map = index_map(&second, second_source);
        assert!(map.is_ok(), "source change");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        let mut reference = vec![0_u8; frame_bytes(target)];
        let old = raster.reference_mono_linear(
            &grey,
            &second_stored,
            second_source,
            target,
            &map,
            &mut reference,
        );
        assert!(old.is_ok(), "source change: {old:?}");
        assert_eq!(out, reference, "source change");
    }

    /// Mutation proof for the key's device extent and ratio: a resize must
    /// rebuild the per-axis footprints.
    #[test]
    fn the_linear_geometry_rebuilds_when_the_device_changes() {
        let columns = 64_u32;
        let rows = 48_u32;
        let stored = signed_ct_samples(columns, rows);
        let grey = presentation(Colormap::Grey, 40.0, 400.0);
        let css = 80.0_f64;
        let mut raster = opened(css, 1.0);
        assert!(raster.reserve_source(columns, rows).is_ok());
        let mut view = View::new();
        view.fit(css, css, columns, rows);
        let first_target = raster.device();
        let mut out = vec![0_u8; frame_bytes(first_target)];
        let quality = settled(&mut raster, first_target);
        let drawn = raster.raster_into(
            &view,
            &grey,
            &stored,
            RasterGrid {
                source: [columns, rows],
                target: first_target,
            },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "device change first: {drawn:?}");
        assert!(raster.resize(css, css, 1.75).is_ok(), "device change");
        let second_target = raster.device();
        assert_ne!(first_target, second_target, "device change");
        out = vec![0_u8; frame_bytes(second_target)];
        let quality = settled(&mut raster, second_target);
        let drawn = raster.raster_into(
            &view,
            &grey,
            &stored,
            RasterGrid {
                source: [columns, rows],
                target: second_target,
            },
            quality,
            &mut out,
        );
        assert!(drawn.is_ok(), "device change second: {drawn:?}");
        let map = index_map(&view, [columns, rows]);
        assert!(map.is_ok(), "device change");
        let Ok(map) = map else {
            unreachable!("asserted above");
        };
        let mut reference = vec![0_u8; frame_bytes(second_target)];
        let old = raster.reference_mono_linear(
            &grey,
            &stored,
            [columns, rows],
            second_target,
            &map,
            &mut reference,
        );
        assert!(old.is_ok(), "device change: {old:?}");
        assert_eq!(out, reference, "device change");
    }

    #[test]
    fn linear_mono_agrees_with_the_reference_on_several_extents() {
        for (index, (columns, rows, css, dpr)) in EXTENTS.into_iter().enumerate() {
            let seed = u64::try_from(index).unwrap_or(0) + 1;
            mono_case(columns, rows, css, dpr, seed, Colormap::Grey, false);
            mono_case(columns, rows, css, dpr, seed + 100, Colormap::Grey, true);
            mono_case(columns, rows, css, dpr, seed + 200, Colormap::Stops, false);
            mono_case(columns, rows, css, dpr, seed + 300, Colormap::Stops, true);
        }
    }

    #[test]
    fn linear_rgb_agrees_with_the_reference_on_several_extents() {
        for (index, (columns, rows, css, dpr)) in EXTENTS.into_iter().enumerate() {
            let seed = u64::try_from(index).unwrap_or(0) + 400;
            rgb_case(columns, rows, css, dpr, seed, false);
            rgb_case(columns, rows, css, dpr, seed + 100, true);
        }
    }

    #[test]
    fn linear_mono_agrees_with_the_reference_on_random_views() {
        let mut rng = Rng(0x5eed_f324_0000_0001);
        for case in 0..24_u64 {
            let (columns, rows, css, dpr) = random_frame(&mut rng);
            let seed = case + 1;
            mono_case(columns, rows, css, dpr, seed, Colormap::Grey, false);
            mono_case(columns, rows, css, dpr, seed + 1000, Colormap::Grey, true);
            mono_case(columns, rows, css, dpr, seed + 2000, Colormap::Stops, false);
            mono_case(columns, rows, css, dpr, seed + 3000, Colormap::Stops, true);
        }
    }

    #[test]
    fn linear_rgb_agrees_with_the_reference_on_random_views() {
        let mut rng = Rng(0x5eed_f324_0000_0002);
        for case in 0..24_u64 {
            let (columns, rows, css, dpr) = random_frame(&mut rng);
            let seed = case + 4000;
            rgb_case(columns, rows, css, dpr, seed, false);
            rgb_case(columns, rows, css, dpr, seed + 1000, true);
        }
    }
}

/// Bit identity of the widened F-325 preset table against the full chain.
///
/// Every signed and unsigned 16-bit stored integer is a key, so the table path
/// and [`rgba_of_preset`] must produce the same bytes for all of them. The
/// non-integer, out-of-range and non-finite samples must keep taking the chain
/// path. The table is shared across the integer loops, so every slot is
/// resolved before the special values run: a special value the key function
/// wrongly accepted would read a different integer's entry and fail.
#[cfg(test)]
mod preset_key_identity {
    use super::{
        CpuRaster, MonoSource, PRESET_ENTRIES, PRESET_KEY_MAX, PRESET_KEY_MIN, PresetEntry,
        RasterGrid, RasterQuality, View, preset_key, preset_tables, rgba_of_preset, shaded_cached,
    };
    use ocelli_core::Stored;
    use ocelli_pixel::{
        LutChain, LutDescriptor, ModalityTransform, PhotometricInterpretation,
        PresentationLutEvidence, VoiFunction, VoiTransform,
    };
    use ocelli_viewport::presentation::{Colormap, Presentation};

    fn windowed(colormap: Colormap, function: VoiFunction) -> Presentation {
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        assert!(modality.is_ok());
        let Ok(modality) = modality else {
            unreachable!("slope and intercept are finite");
        };
        let voi = VoiTransform::new(None, &[40.0], &[400.0], 0, function, 0.0, 255.0);
        assert!(voi.is_ok());
        let Ok(voi) = voi else {
            unreachable!("the window is inside the VOI domain");
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(chain.is_ok());
        let Ok(chain) = chain else {
            unreachable!("the monochrome chain is in domain");
        };
        Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            colormap,
        )
    }

    fn inverted() -> Presentation {
        let mut presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        assert!(presentation.set_invert(true).is_ok());
        presentation
    }

    fn voi_lut() -> Presentation {
        let values = (0..4096_u32)
            .map(|value| f32::from(u16::try_from(value / 16).unwrap_or(0)))
            .collect();
        let built = LutDescriptor::new(4096, 0, 8, values);
        assert!(built.is_ok());
        let Ok(lut) = built else {
            unreachable!("the ramp is an 8-bit LUT with integral values");
        };
        let mut presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        assert!(presentation.install_voi_lut(lut).is_ok());
        presentation
    }

    fn check(presentation: &Presentation) {
        let tables = preset_tables();
        assert!(tables.is_ok());
        let Ok((grey, stops)) = tables else {
            unreachable!("the preset tables are available");
        };
        let lut = match presentation.colormap() {
            Colormap::Grey => &grey,
            Colormap::Stops => &stops,
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);
        let mut entries = vec![PresetEntry::UNRESOLVED; PRESET_ENTRIES];
        let table: &mut [PresetEntry; PRESET_ENTRIES] = match (&mut *entries).try_into() {
            Ok(table) => table,
            Err(_) => unreachable!("the table has PRESET_ENTRIES entries"),
        };
        let generation = 1_u32;

        for value in i16::MIN..=i16::MAX {
            let sample = Stored(f32::from(value));
            assert!(
                preset_key(&sample).is_some(),
                "i16 {value} is inside the key range"
            );
            let cached = shaded_cached(table, lut, chain, ramp, generation, &sample);
            let full = rgba_of_preset(lut, chain, std::slice::from_ref(&sample), 0, ramp);
            assert_eq!(cached, full, "i16 {value}");
        }

        for value in u16::MIN..=u16::MAX {
            let sample = Stored(f32::from(value));
            assert!(
                preset_key(&sample).is_some(),
                "u16 {value} is inside the key range"
            );
            let cached = shaded_cached(table, lut, chain, ramp, generation, &sample);
            let full = rgba_of_preset(lut, chain, std::slice::from_ref(&sample), 0, ramp);
            assert_eq!(cached, full, "u16 {value}");
        }

        // Every table slot was resolved by the integer loops above, so a
        // special value the key function wrongly accepted reads a different
        // integer's entry and fails the comparison.
        for (name, value) in [
            ("negative zero", -0.0_f32),
            ("positive fraction", 0.5),
            ("negative fraction", -0.5),
            ("above u16 fraction", 65_535.5),
            ("below key range fraction", -32_768.5),
            ("above key range fraction", 65_536.5),
            ("below key range", -32_769.0),
            ("above key range", 65_536.0),
            ("large positive", 1.0e9),
            ("large negative", -1.0e9),
            ("NaN", f32::NAN),
            ("positive infinity", f32::INFINITY),
            ("negative infinity", f32::NEG_INFINITY),
        ] {
            let sample = Stored(value);
            assert!(
                preset_key(&sample).is_none(),
                "{name} must take the chain path"
            );
            let cached = shaded_cached(table, lut, chain, ramp, generation, &sample);
            let full = rgba_of_preset(lut, chain, std::slice::from_ref(&sample), 0, ramp);
            assert_eq!(cached, full, "{name}");
        }
    }

    #[test]
    fn every_sixteen_bit_integer_matches_the_full_chain() {
        for presentation in [
            windowed(Colormap::Grey, VoiFunction::Linear),
            windowed(Colormap::Grey, VoiFunction::LinearExact),
            windowed(Colormap::Grey, VoiFunction::Sigmoid),
            inverted(),
            windowed(Colormap::Stops, VoiFunction::Linear),
            voi_lut(),
        ] {
            check(&presentation);
        }
    }

    /// The settled Nearest hot loop is a separate copy of the key, so a whole
    /// 512 by 512 frame of signed and unsigned 16-bit samples is compared to
    /// [`rgba_of_preset`] byte for byte. The identity view makes every target
    /// pixel one source texel, which is the repeat-one contiguous path.
    #[test]
    fn nearest_draw_on_sixteen_bit_data_matches_the_full_chain() {
        const SIDE: u32 = 512;
        let mut view = View::new();
        view.fit(f64::from(SIDE), f64::from(SIDE), SIDE, SIDE);
        let presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        let tables = preset_tables();
        assert!(tables.is_ok());
        let Ok((grey, _)) = tables else {
            unreachable!("the preset tables are available");
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);

        let mut values = Vec::with_capacity(131_072);
        for value in i16::MIN..=i16::MAX {
            values.push(Stored(f32::from(value)));
        }
        for value in u16::MIN..=u16::MAX {
            values.push(Stored(f32::from(value)));
        }
        let mut stored = Vec::with_capacity(262_144);
        stored.extend_from_slice(&values);
        stored.extend_from_slice(&values);

        let built = CpuRaster::open(f64::from(SIDE), f64::from(SIDE), 1.0);
        assert!(built.is_ok());
        let Ok(mut raster) = built else {
            unreachable!("the canvas is finite and positive");
        };
        assert!(raster.set_interpolation(0).is_ok());
        assert!(raster.reserve_source(SIDE, SIDE).is_ok());
        let target = raster.device();
        let bytes = usize::try_from(SIDE * SIDE).unwrap_or(0).saturating_mul(4);
        let mut out = vec![0_u8; bytes];
        raster.invalidate();
        let drawn = raster.raster_into(
            &view,
            &presentation,
            &stored,
            RasterGrid {
                source: [SIDE, SIDE],
                target,
            },
            RasterQuality::Settled {
                generation: raster.generation(),
            },
            &mut out,
        );
        assert!(drawn.is_ok());
        let Ok(drawn) = drawn else {
            unreachable!("the draw was accepted");
        };
        assert!(drawn.wrote);

        for (index, sample) in stored.iter().enumerate() {
            let expected = rgba_of_preset(&grey, chain, std::slice::from_ref(sample), 0, ramp);
            assert!(expected.is_ok());
            let Ok(expected) = expected else {
                unreachable!("the chain accepts the sample");
            };
            let start = index.saturating_mul(4);
            let actual = out.get(start..start.saturating_add(4));
            assert!(actual.is_some());
            let Some(actual) = actual else {
                unreachable!("the frame is four bytes per pixel");
            };
            let Ok(actual) = <[u8; 4]>::try_from(actual) else {
                unreachable!("the slice is four bytes");
            };
            assert_eq!(actual, expected, "pixel {index}");
        }
    }

    #[test]
    fn the_key_range_covers_signed_and_unsigned_sixteen_bit() {
        assert_eq!(PRESET_KEY_MIN, -32_768);
        assert_eq!(PRESET_KEY_MAX, 65_536);
        assert_eq!(PRESET_ENTRIES, 98_304);
        assert!(preset_key(&Stored(-32_768.0)).is_some());
        assert!(preset_key(&Stored(-1.0)).is_some());
        assert!(preset_key(&Stored(0.0)).is_some());
        assert!(preset_key(&Stored(32_767.0)).is_some());
        assert!(preset_key(&Stored(65_535.0)).is_some());
        assert!(preset_key(&Stored(-32_769.0)).is_none());
        assert!(preset_key(&Stored(65_536.0)).is_none());
    }

    /// The compact arm is a second copy of the table key. A whole 256 by 256
    /// frame of every `u16` value is drawn through [`MonoSource::Compact`]
    /// first, then the same values through [`MonoSource::Stored`] on the same
    /// raster, and both are compared with each other and with
    /// [`rgba_of_preset`]. Compact first is what makes an off-by-one key
    /// visible: it fills the table at the wrong slots, so the stored draw
    /// reads its neighbour's entry. The identity view makes every target
    /// pixel one source texel, the repeat-one contiguous path.
    #[test]
    fn compact_draw_on_every_u16_matches_the_stored_draw() {
        const SIDE: u32 = 256;
        let mut view = View::new();
        view.fit(f64::from(SIDE), f64::from(SIDE), SIDE, SIDE);
        let presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        let tables = preset_tables();
        assert!(tables.is_ok());
        let Ok((grey, _)) = tables else {
            unreachable!("the preset tables are available");
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);

        let words: Vec<u16> = (u16::MIN..=u16::MAX).collect();
        let stored: Vec<Stored> = words.iter().map(|&word| Stored(f32::from(word))).collect();
        let pixels = usize::try_from(SIDE * SIDE).unwrap_or(0);
        assert_eq!(words.len(), pixels);
        let bytes = pixels.saturating_mul(4);

        let built = CpuRaster::open(f64::from(SIDE), f64::from(SIDE), 1.0);
        assert!(built.is_ok());
        let Ok(mut raster) = built else {
            unreachable!("the canvas is finite and positive");
        };
        assert!(raster.reserve_source(SIDE, SIDE).is_ok());
        let target = raster.device();
        let mut compact_out = vec![0_u8; bytes];
        let mut stored_out = vec![0_u8; bytes];

        raster.invalidate();
        let compact = raster.raster_mono_into(
            &view,
            &presentation,
            MonoSource::Compact(&words),
            RasterGrid {
                source: [SIDE, SIDE],
                target,
            },
            RasterQuality::Settled {
                generation: raster.generation(),
            },
            &mut compact_out,
        );
        assert!(compact.is_ok());
        let Ok(compact) = compact else {
            unreachable!("the draw was accepted");
        };
        assert!(compact.wrote);

        raster.invalidate();
        let wide = raster.raster_mono_into(
            &view,
            &presentation,
            MonoSource::Stored(&stored[..]),
            RasterGrid {
                source: [SIDE, SIDE],
                target,
            },
            RasterQuality::Settled {
                generation: raster.generation(),
            },
            &mut stored_out,
        );
        assert!(wide.is_ok());
        let Ok(wide) = wide else {
            unreachable!("the draw was accepted");
        };
        assert!(wide.wrote);

        assert_eq!(
            compact_out, stored_out,
            "the compact arm and the stored arm differ"
        );
        for (index, &word) in words.iter().enumerate() {
            let sample = Stored(f32::from(word));
            let expected = rgba_of_preset(&grey, chain, std::slice::from_ref(&sample), 0, ramp);
            assert!(expected.is_ok());
            let Ok(expected) = expected else {
                unreachable!("the chain accepts the sample");
            };
            let start = index.saturating_mul(4);
            let actual = compact_out.get(start..start.saturating_add(4));
            assert!(actual.is_some());
            let Some(actual) = actual else {
                unreachable!("the frame is four bytes per pixel");
            };
            let Ok(actual) = <[u8; 4]>::try_from(actual) else {
                unreachable!("the slice is four bytes");
            };
            assert_eq!(actual, expected, "u16 {word}");
        }
    }

    /// The compact arm at an exact 2x magnification, the repeat-two path a
    /// 512 square slice takes in a 512 CSS panel at DPR 2. Every `u16` value
    /// is drawn compact first, then stored, on one raster, and each source
    /// texel's two by two block is compared with [`rgba_of_preset`].
    #[test]
    fn compact_draw_at_an_exact_double_matches_the_stored_draw() {
        const SIDE: u32 = 256;
        const CANVAS: u32 = 2 * SIDE;
        let mut view = View::new();
        view.fit(f64::from(CANVAS), f64::from(CANVAS), SIDE, SIDE);
        let presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        let tables = preset_tables();
        assert!(tables.is_ok());
        let Ok((grey, _)) = tables else {
            unreachable!("the preset tables are available");
        };
        let chain = presentation.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);

        let words: Vec<u16> = (u16::MIN..=u16::MAX).collect();
        let stored: Vec<Stored> = words.iter().map(|&word| Stored(f32::from(word))).collect();
        let canvas = usize::try_from(CANVAS).unwrap_or(0);
        let bytes = canvas.saturating_mul(canvas).saturating_mul(4);

        let built = CpuRaster::open(f64::from(CANVAS), f64::from(CANVAS), 1.0);
        assert!(built.is_ok());
        let Ok(mut raster) = built else {
            unreachable!("the canvas is finite and positive");
        };
        assert!(raster.reserve_source(SIDE, SIDE).is_ok());
        let target = raster.device();
        assert_eq!(target, [CANVAS, CANVAS]);
        let mut compact_out = vec![0_u8; bytes];
        let mut stored_out = vec![0_u8; bytes];

        for (source, out) in [
            (MonoSource::Compact(&words), &mut compact_out),
            (MonoSource::Stored(&stored[..]), &mut stored_out),
        ] {
            raster.invalidate();
            let drawn = raster.raster_mono_into(
                &view,
                &presentation,
                source,
                RasterGrid {
                    source: [SIDE, SIDE],
                    target,
                },
                RasterQuality::Settled {
                    generation: raster.generation(),
                },
                out,
            );
            assert!(drawn.is_ok_and(|result| result.wrote));
        }

        assert_eq!(
            compact_out, stored_out,
            "the compact arm and the stored arm differ at 2x"
        );
        let side = usize::try_from(SIDE).unwrap_or(0);
        for (index, &word) in words.iter().enumerate() {
            let sample = Stored(f32::from(word));
            let expected = rgba_of_preset(&grey, chain, std::slice::from_ref(&sample), 0, ramp);
            assert!(expected.is_ok());
            let Ok(expected) = expected else {
                unreachable!("the chain accepts the sample");
            };
            let (x, y) = (index % side, index / side);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let pixel = (2 * y + dy) * canvas + 2 * x + dx;
                let start = pixel.saturating_mul(4);
                let actual = compact_out.get(start..start.saturating_add(4));
                assert_eq!(actual, Some(&expected[..]), "u16 {word} at ({dx}, {dy})");
            }
        }
    }

    /// The compact arm at an exact 4x magnification through two presentations,
    /// F-325. The first draw fills the preset table at the compact keys under
    /// one chain, and the second draw's changed presentation advances the
    /// table generation, so every source sample of the repeat-greater-than-one
    /// compact tile takes the generation-miss branch and resolves again. Each
    /// texel's four by four block is compared with [`rgba_of_preset`] under the
    /// second chain. A tile that dropped the generation test would serve the
    /// first chain's bytes, so that defect is visible here, and the exact 4x
    /// magnification is a repeat length the 2x test does not reach.
    #[test]
    fn compact_draw_at_an_exact_quadruple_resolves_a_new_generation() {
        const SIDE: u32 = 128;
        const CANVAS: u32 = 4 * SIDE;
        let mut view = View::new();
        view.fit(f64::from(CANVAS), f64::from(CANVAS), SIDE, SIDE);
        let first = windowed(Colormap::Grey, VoiFunction::Linear);
        let second = inverted();
        let tables = preset_tables();
        assert!(tables.is_ok());
        let Ok((grey, _)) = tables else {
            unreachable!("the preset tables are available");
        };
        let chain = second.chain();
        let ramp = crate::colour::linear_byte_ramp(chain);

        let words: Vec<u16> = (0..SIDE * SIDE)
            .map(|value| u16::try_from(value).unwrap_or(0))
            .collect();
        let canvas = usize::try_from(CANVAS).unwrap_or(0);
        let bytes = canvas.saturating_mul(canvas).saturating_mul(4);

        let built = CpuRaster::open(f64::from(CANVAS), f64::from(CANVAS), 1.0);
        assert!(built.is_ok());
        let Ok(mut raster) = built else {
            unreachable!("the canvas is finite and positive");
        };
        assert!(raster.reserve_source(SIDE, SIDE).is_ok());
        let target = raster.device();
        assert_eq!(target, [CANVAS, CANVAS]);
        let mut out = vec![0_u8; bytes];

        // The first draw resolves every compact key under the first chain.
        // The second draw names the same keys with a new generation, so every
        // repeat run must resolve instead of copying the stale entry.
        for presentation in [&first, &second] {
            raster.invalidate();
            let drawn = raster.raster_mono_into(
                &view,
                presentation,
                MonoSource::Compact(&words),
                RasterGrid {
                    source: [SIDE, SIDE],
                    target,
                },
                RasterQuality::Settled {
                    generation: raster.generation(),
                },
                &mut out,
            );
            assert!(drawn.is_ok_and(|result| result.wrote));
        }

        let side = usize::try_from(SIDE).unwrap_or(0);
        for (index, &word) in words.iter().enumerate() {
            let sample = Stored(f32::from(word));
            let expected = rgba_of_preset(&grey, chain, std::slice::from_ref(&sample), 0, ramp);
            assert!(expected.is_ok());
            let Ok(expected) = expected else {
                unreachable!("the chain accepts the sample");
            };
            let (x, y) = (index % side, index / side);
            for (dx, dy) in [
                (0, 0),
                (1, 0),
                (2, 0),
                (3, 0),
                (0, 1),
                (0, 2),
                (0, 3),
                (3, 3),
            ] {
                let pixel = (4 * y + dy) * canvas + 4 * x + dx;
                let start = pixel.saturating_mul(4);
                let actual = out.get(start..start.saturating_add(4));
                assert_eq!(actual, Some(&expected[..]), "u16 {word} at ({dx}, {dy})");
            }
        }
    }

    /// The 768 KiB preset table is allocated on the first monochrome draw
    /// that reads it, not at raster creation, and a raster that only ever
    /// draws colour never allocates it. The first allocation is the raster's
    /// initial preset reservation, so it is not counted as a growth, exactly
    /// as [`CpuRaster::mono_geometry_for`] treats its first geometry build,
    /// and a later monochrome draw reuses the same table.
    #[test]
    fn a_colour_only_raster_never_allocates_the_preset_table() {
        let mut colour =
            CpuRaster::open(1.0, 1.0, 1.0).unwrap_or_else(|error| unreachable!("{error:?}"));
        assert!(colour.value_table.is_none());
        assert!(colour.reserve_source(1, 1).is_ok());
        let reserved = colour.allocations();
        let target = colour.device();
        let mut out = [0_u8; 4];
        let drawn = colour.raster_rgb_into(
            &View::new(),
            &[Stored(10.0), Stored(20.0), Stored(30.0)],
            RasterGrid {
                source: [1, 1],
                target,
            },
            RasterQuality::Settled {
                generation: colour.generation(),
            },
            &mut out,
        );
        assert!(drawn.is_ok());
        assert!(colour.value_table.is_none());
        assert_eq!(colour.allocations(), reserved);

        let mut mono =
            CpuRaster::open(1.0, 1.0, 1.0).unwrap_or_else(|error| unreachable!("{error:?}"));
        assert!(mono.value_table.is_none());
        assert!(mono.reserve_source(1, 1).is_ok());
        let reserved = mono.allocations();
        let target = mono.device();
        let presentation = windowed(Colormap::Grey, VoiFunction::Linear);
        let mut first = [0_u8; 4];
        let drawn = mono.raster_into(
            &View::new(),
            &presentation,
            &[Stored(40.0)],
            RasterGrid {
                source: [1, 1],
                target,
            },
            RasterQuality::Settled {
                generation: mono.generation(),
            },
            &mut first,
        );
        assert!(drawn.is_ok());
        assert!(mono.value_table.is_some());
        assert_eq!(mono.allocations(), reserved);

        mono.invalidate();
        let mut second = [0_u8; 4];
        let drawn = mono.raster_into(
            &View::new(),
            &presentation,
            &[Stored(40.0)],
            RasterGrid {
                source: [1, 1],
                target,
            },
            RasterQuality::Settled {
                generation: mono.generation(),
            },
            &mut second,
        );
        assert!(drawn.is_ok());
        assert!(mono.value_table.is_some());
        assert_eq!(mono.allocations(), reserved);
        assert_eq!(second, first);
    }
}
