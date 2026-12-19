//! The multiscale level axis, F-058, F-119 and F-276.
//!
//! A generated level downsamples the full-resolution prefix into the
//! same store. `append_level` copies caller bytes and shares the generated
//! spacing calculation.

use alloc::vec::Vec;

use ocelli_cache::{Brick, BrickGrid, BrickSample, BrickWidth};
use ocelli_core::Stored;
use ocelli_pixel::StoredRange;

use crate::ortho::narrow_f32;
use crate::{Level, ModalityLutKind, Volume, VolumeError, VoxelKind};

/// The source domain for generated coarse levels.
#[derive(Clone, Copy, Debug)]
pub enum PyramidSource<'a> {
    /// Samples without DICOM modality or padding metadata.
    Raw,
    /// One descriptor per level zero slice, in the volume's spatial z order.
    Dicom(&'a [PyramidSlice]),
}

/// DICOM facts for one level zero slice.
///
/// An identity transform is `ModalityLutKind::Rescale` with slope 1 and
/// intercept 0.
#[derive(Clone, Copy, Debug)]
pub struct PyramidSlice {
    /// The modality transform form, PS3.3 C.11.1.
    pub modality_lut: ModalityLutKind,
    /// Rescale Slope (including 1 for identity).
    pub slope: f32,
    /// Rescale Intercept (including 0 for identity).
    pub intercept: f32,
    /// Validated inclusive bounds in the source's stored domain.
    pub padding: Option<StoredRange>,
}

/// Why a generated coarse level was refused.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PyramidError {
    /// Existing volume shape, completeness or modality refusal.
    #[error(transparent)]
    Volume(#[from] VolumeError),
    /// The descriptor array does not cover level zero exactly.
    #[error("expected {expected} pyramid slice descriptors, got {actual}")]
    DescriptorCount {
        /// Number of spatial slices at level zero.
        expected: u32,
        /// Number of descriptors supplied.
        actual: usize,
    },
    /// The slope or intercept is not finite.
    #[error("pyramid slice {slice} has a non-finite rescale coefficient")]
    InvalidRescale {
        /// Spatial slice index.
        slice: usize,
    },
    /// The range is non-finite or not representable in the storage container.
    #[error("pyramid slice {slice} has an invalid stored padding range")]
    InvalidPadding {
        /// Spatial slice index.
        slice: usize,
    },
    /// All contributors to an integer child were padding.
    #[error("integer pyramid voxel {voxel:?} contains only padding")]
    AllPadding {
        /// Child voxel coordinate, x then y then z.
        voxel: [u32; 3],
    },
}

impl Volume {
    /// Level `index`, or [`VolumeError::LevelAbsent`].
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] when `index` is past the axis.
    pub fn level(&self, index: u32) -> Result<&Level, VolumeError> {
        let slot = usize::try_from(index).map_err(|_err| VolumeError::LevelAbsent { index })?;
        self.levels
            .get(slot)
            .ok_or(VolumeError::LevelAbsent { index })
    }

    /// Bytes stored for `index`.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] when `index` is past the axis.
    /// [`VolumeError::LevelShape`] when the recorded span does not fit the store.
    pub fn level_bytes(&self, index: u32) -> Result<&[u8], VolumeError> {
        let level = *self.level(index)?;
        let count = byte_len(level.dims, self.voxel).ok_or(VolumeError::LevelShape)?;
        let end = level
            .offset
            .checked_add(count)
            .ok_or(VolumeError::LevelShape)?;
        self.data
            .as_bytes()
            .get(level.offset..end)
            .ok_or(VolumeError::LevelShape)
    }

    /// Append one coarser level. Level 0 is unchanged.
    ///
    /// `samples` is copied to the end of the same store. The new spacing is
    /// level 0's spacing times `dims_0[i] / dims[i]` on each axis.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelShape`] when the grid or the buffer is refused.
    /// The volume is unchanged in that case.
    /// [`VolumeError::LevelAbsent`] when level 0 itself is missing.
    pub fn append_level(&mut self, dims: [u32; 3], samples: &[u8]) -> Result<u32, VolumeError> {
        let level0 = *self.level(0)?;
        if !coarser(level0.dims, dims) {
            return Err(VolumeError::LevelShape);
        }
        let expected = byte_len(dims, self.voxel).ok_or(VolumeError::LevelShape)?;
        if samples.len() != expected {
            return Err(VolumeError::LevelShape);
        }
        let spacing = scaled(level0.dims, level0.spacing, dims).ok_or(VolumeError::LevelShape)?;
        let offset = self.data.len();
        let index = u32::try_from(self.levels.len()).map_err(|_err| VolumeError::LevelShape)?;
        self.data.extend_bytes(samples);
        self.levels.push(Level {
            dims,
            spacing,
            offset,
        });
        Ok(index)
    }

    /// The brick grid of one stored level. [`BrickGrid::level`] is that index.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] when `index` is past the axis.
    pub fn brick_grid_at(&self, index: u32) -> Result<BrickGrid, VolumeError> {
        let level = *self.level(index)?;
        let mut grid = BrickGrid::new(level.dims, BrickWidth::from(self.voxel));
        grid.level = index;
        Ok(grid)
    }

    /// Downsample level zero to `dims` and append it. Returns the new index.
    ///
    /// DICOM requests average non-padding stored values only. Covered slices
    /// must agree on their affine modality transform, PS3.3 C.11.1.
    /// F32 means also ignore non-finite samples, use canonical NaN for an
    /// empty box, and store negative zero as positive zero.
    ///
    /// # Errors
    ///
    /// An incomplete or incompatible source, a shape error or an
    /// all-padding integer box returns a [`PyramidError`]. The volume
    /// remains unchanged.
    pub fn downsample_level(
        &mut self,
        dims: [u32; 3],
        source: PyramidSource<'_>,
    ) -> Result<u32, PyramidError> {
        let (level0, bytes) = pyramid_level0(self)?;
        if !coarser(level0.dims, dims) {
            return Err(VolumeError::LevelShape.into());
        }
        let descriptors = validate_source(source, level0.dims[2], self.voxel)?;
        let child = downsample_stored(bytes, level0.dims, dims, self.voxel, descriptors)?;
        Ok(self.append_level(dims, &child)?)
    }

    /// Replace every level above zero with the generated pyramid.
    ///
    /// Level `k` has `max(1, ceil(dims_0 / 2^k))` on each axis. Every
    /// coarse level reads level zero using the same rules as
    /// [`Self::downsample_level`]. The first one-brick level ends generation.
    /// Returns the number of levels, including level zero.
    ///
    /// # Errors
    ///
    /// An incomplete or incompatible source, a shape error or an
    /// all-padding integer box returns a [`PyramidError`]. No prior
    /// level or sample changes, including when a later level refuses.
    pub fn generate_pyramid(&mut self, source: PyramidSource<'_>) -> Result<u32, PyramidError> {
        let (level0, base) = pyramid_level0(self)?;
        let full = level0.dims;
        let descriptors = validate_source(source, full[2], self.voxel)?;
        let mut levels = alloc::vec![level0];
        let mut coarse = Vec::new();
        for dims in pyramid_shapes(full, self.voxel)? {
            let spacing = scaled(full, level0.spacing, dims).ok_or(VolumeError::LevelShape)?;
            let offset = base
                .len()
                .checked_add(coarse.len())
                .ok_or(VolumeError::LevelShape)?;
            let child = downsample_stored(base, full, dims, self.voxel, descriptors)?;
            coarse.extend_from_slice(&child);
            levels.push(Level {
                dims,
                spacing,
                offset,
            });
        }
        let count = u32::try_from(levels.len()).map_err(|_| VolumeError::LevelShape)?;
        self.data.truncate();
        self.data.extend_bytes(&coarse);
        self.levels = levels;
        Ok(count)
    }

    /// The bytes [`Self::generate_pyramid`] would add above level zero.
    ///
    /// The same level dimensions and stop rule, without reading a sample,
    /// so a caller can check a byte budget before generating. A one-brick
    /// level zero adds 0.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelShape`] when a size does not fit `usize`, and
    /// [`VolumeError::LevelAbsent`] when level zero is missing.
    pub fn pyramid_bytes(&self) -> Result<usize, VolumeError> {
        let full = self.level(0)?.dims;
        pyramid_shapes(full, self.voxel)?
            .into_iter()
            .try_fold(0_usize, |total, dims| {
                byte_len(dims, self.voxel).and_then(|bytes| total.checked_add(bytes))
            })
            .ok_or(VolumeError::LevelShape)
    }

    /// Copy one brick of stored level `index`.
    ///
    /// Level 0 is [`Volume::cut_ready_brick`].
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] past the axis, [`VolumeError::BrickCut`]
    /// outside that level's grid, and level 0's own refusals.
    pub fn cut_level_brick(&self, index: u32, brick: [u32; 3]) -> Result<Brick, VolumeError> {
        self.cut_level_brick_into(index, brick, Vec::new())
    }

    /// Copy one brick of stored level `index` into a caller-provided sample
    /// buffer.
    ///
    /// Level 0 is [`Volume::cut_ready_brick_into`]. A reused buffer keeps its
    /// capacity, so a miss in the hot ray path cuts without allocating.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] past the axis, [`VolumeError::BrickCut`]
    /// outside that level's grid, and level 0's own refusals.
    pub fn cut_level_brick_into(
        &self,
        index: u32,
        brick: [u32; 3],
        samples: Vec<u8>,
    ) -> Result<Brick, VolumeError> {
        if index == 0 {
            return self.cut_ready_brick_into(brick, samples);
        }
        let grid = self.brick_grid_at(index)?;
        let bytes = self.level_bytes(index)?;
        Brick::cut_into(&grid, brick, bytes, BrickSample::from(self.voxel), samples)
            .map_err(crate::brick_cut_error)
    }

    /// The level 0 continuous voxel index of a level `index` voxel centre.
    ///
    /// `(c + 0.5) * dims_0 / dims_k - 0.5` on each axis.
    /// Level 0 returns the input unchanged.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] past the axis.
    pub fn level_voxel_to_level0(
        &self,
        index: u32,
        voxel: [f64; 3],
    ) -> Result<[f64; 3], VolumeError> {
        let child = *self.level(index)?;
        let full = *self.level(0)?;
        let [cx, cy, cz] = voxel;
        let [fx, fy, fz] = full.dims;
        let [dx, dy, dz] = child.dims;
        Ok([
            level_centre(cx, fx, dx),
            level_centre(cy, fy, dy),
            level_centre(cz, fz, dz),
        ])
    }
}

/// True when every axis is in `1..=full` and at least one axis is shorter.
fn coarser(full: [u32; 3], dims: [u32; 3]) -> bool {
    let mut smaller = false;
    for (axis, &next) in dims.iter().enumerate() {
        let Some(limit) = full.get(axis).copied() else {
            return false;
        };
        if next == 0 || next > limit {
            return false;
        }
        if next < limit {
            smaller = true;
        }
    }
    smaller
}

fn byte_len(dims: [u32; 3], kind: VoxelKind) -> Option<usize> {
    let mut count = 1_usize;
    for dim in dims {
        let wide = usize::try_from(dim).ok()?;
        count = count.checked_mul(wide)?;
    }
    count.checked_mul(kind.bytes_per_voxel())
}

/// `spacing_0 * dims_0 / dims` per axis. A zero denominator is `None`.
fn scaled(full_dims: [u32; 3], full_spacing: [f64; 3], dims: [u32; 3]) -> Option<[f64; 3]> {
    let mut spacing = [0.0_f64; 3];
    for axis in 0..3 {
        let numer = f64::from(*full_dims.get(axis)?);
        let denom = f64::from(*dims.get(axis)?);
        if denom == 0.0 {
            return None;
        }
        let step = full_spacing.get(axis).copied()?;
        let slot = spacing.get_mut(axis)?;
        *slot = step * numer / denom;
    }
    Some(spacing)
}

fn pyramid_level0(volume: &Volume) -> Result<(Level, &[u8]), VolumeError> {
    ensure_complete(volume)?;
    let level = *volume.level(0)?;
    // The level axis is public. Never sample a coarse suffix masquerading
    // as the source, or write a new suffix at a different base-store extent.
    if level.offset != 0
        || level.dims.contains(&0)
        || level.dims != volume.dims
        || level.dims != volume.data.dims
        || volume.voxel != volume.data.kind
    {
        return Err(VolumeError::LevelShape);
    }
    Ok((level, volume.level_bytes(0)?))
}

fn ensure_complete(volume: &Volume) -> Result<(), VolumeError> {
    let [_dx, _dy, count] = volume.dims;
    let mut index = 0u32;
    while index < count {
        if !volume.present.test(index) {
            return Err(VolumeError::SliceNotPresent { index });
        }
        index += 1;
    }
    Ok(())
}

/// `(c + 0.5) * full / coarse - 0.5`. Level 0, where the two dims match, is identity.
pub(crate) fn level_centre(child: f64, full: u32, coarse: u32) -> f64 {
    // Equal dims are identity in exact arithmetic. The product form is off
    // by one ULP for some fractional inputs, so the input is returned.
    if full == coarse {
        return child;
    }
    (child + 0.5) * f64::from(full) / f64::from(coarse) - 0.5
}

/// The coarse level dimensions in order: level `k` is
/// `max(1, ceil(dims_0 / 2^k))`, and the list ends after the first level
/// whose brick grid is one brick. Empty for a one-brick level zero.
fn pyramid_shapes(full: [u32; 3], voxel: VoxelKind) -> Result<Vec<[u32; 3]>, VolumeError> {
    let mut shapes = Vec::new();
    let mut dims = full;
    let mut level = 0_u32;
    while BrickGrid::new(dims, BrickWidth::from(voxel)).grid != [1, 1, 1] {
        level = level.checked_add(1).ok_or(VolumeError::LevelShape)?;
        dims = pyramid_dims(full, level).ok_or(VolumeError::LevelShape)?;
        shapes.push(dims);
    }
    Ok(shapes)
}

/// `max(1, ceil(dim / 2^level))` on every axis.
fn pyramid_dims(full: [u32; 3], level: u32) -> Option<[u32; 3]> {
    let [dx, dy, dz] = full;
    Some([
        axis_halved(dx, level)?,
        axis_halved(dy, level)?,
        axis_halved(dz, level)?,
    ])
}

fn axis_halved(dim: u32, level: u32) -> Option<u32> {
    if level >= 32 {
        return Some(1);
    }
    let denom = 1_u32.checked_shl(level)?;
    let numer = u64::from(dim)
        .checked_add(u64::from(denom))?
        .checked_sub(1)?;
    let quotient = numer / u64::from(denom);
    let value = u32::try_from(quotient).ok()?;
    Some(value.max(1))
}

fn validate_source(
    source: PyramidSource<'_>,
    slices: u32,
    kind: VoxelKind,
) -> Result<Option<&[PyramidSlice]>, PyramidError> {
    let PyramidSource::Dicom(descriptors) = source else {
        return Ok(None);
    };
    if u32::try_from(descriptors.len()).ok() != Some(slices) {
        return Err(PyramidError::DescriptorCount {
            expected: slices,
            actual: descriptors.len(),
        });
    }
    for (slice, descriptor) in descriptors.iter().enumerate() {
        if descriptor.modality_lut == ModalityLutKind::Sequence {
            return Err(VolumeError::ModalityLutSequence.into());
        }
        if !descriptor.slope.is_finite() || !descriptor.intercept.is_finite() {
            return Err(PyramidError::InvalidRescale { slice });
        }
        if let Some(range) = descriptor.padding
            && (!valid_padding_bound(range.low.0, kind) || !valid_padding_bound(range.high.0, kind))
        {
            return Err(PyramidError::InvalidPadding { slice });
        }
    }
    Ok(Some(descriptors))
}

fn valid_padding_bound(value: f32, kind: VoxelKind) -> bool {
    let (low, high) = match kind {
        VoxelKind::U8 => (0.0, f32::from(u8::MAX)),
        VoxelKind::I16 => (f32::from(i16::MIN), f32::from(i16::MAX)),
        VoxelKind::U16 => (0.0, f32::from(u16::MAX)),
        VoxelKind::F32 => return value.is_finite(),
    };
    // Integer storage requires an exact integral bound, including either zero sign.
    (low..=high).contains(&value) && glam::Vec2::splat(value).fract().x.to_bits() & 0x7fff_ffff == 0
}

/// A fixed child z spans the same parent slices for every x and y.
fn check_slab_rescale(
    descriptors: &[PyramidSlice],
    z: u32,
    full: u32,
    coarse: u32,
) -> Result<(), VolumeError> {
    let (first, last) = parent_span(z, full, coarse).ok_or(VolumeError::LevelShape)?;
    let first = usize::try_from(first).map_err(|_| VolumeError::LevelShape)?;
    let last = usize::try_from(last).map_err(|_| VolumeError::LevelShape)?;
    let slab = descriptors
        .get(first..=last)
        .ok_or(VolumeError::LevelShape)?;
    let (first, rest) = slab.split_first().ok_or(VolumeError::LevelShape)?;
    for slice in rest {
        if first.slope.to_bits() != slice.slope.to_bits()
            || first.intercept.to_bits() != slice.intercept.to_bits()
        {
            return Err(VolumeError::ModalityDisagreement);
        }
    }
    Ok(())
}

fn is_padding(descriptors: Option<&[PyramidSlice]>, z: u32, sample: Stored) -> bool {
    descriptors
        .and_then(|slices| slices.get(usize::try_from(z).ok()?))
        .and_then(|slice| slice.padding)
        .is_some_and(|range| range.contains(sample))
}

fn downsample_stored(
    source: &[u8],
    full: [u32; 3],
    dims: [u32; 3],
    kind: VoxelKind,
    descriptors: Option<&[PyramidSlice]>,
) -> Result<Vec<u8>, PyramidError> {
    let count = byte_len(dims, kind).ok_or(VolumeError::LevelShape)?;
    let mut buffer = alloc::vec![0_u8; count];
    let [dx, dy, dz] = dims;
    let mut z = 0u32;
    while z < dz {
        if let Some(descriptors) = descriptors {
            check_slab_rescale(descriptors, z, full[2], dz)?;
        }
        let mut y = 0u32;
        while y < dy {
            let mut x = 0u32;
            while x < dx {
                write_voxel(
                    &mut buffer,
                    source,
                    full,
                    dims,
                    kind,
                    [x, y, z],
                    descriptors,
                )?;
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    Ok(buffer)
}

fn write_voxel(
    buffer: &mut [u8],
    source: &[u8],
    full: [u32; 3],
    dims: [u32; 3],
    kind: VoxelKind,
    voxel: [u32; 3],
    descriptors: Option<&[PyramidSlice]>,
) -> Result<(), PyramidError> {
    let [x, y, z] = voxel;
    let offset =
        stored_offset(dims, x, y, z, kind.bytes_per_voxel()).ok_or(VolumeError::LevelShape)?;
    match kind {
        VoxelKind::F32 => {
            let mean = mean_f32(source, full, dims, voxel, descriptors)?;
            put(buffer, offset, &mean.to_le_bytes())
        }
        VoxelKind::U8 => {
            let mean = mean_i128(source, full, dims, kind, voxel, descriptors)?;
            let narrow = u8::try_from(mean).map_err(|_err| VolumeError::LevelShape)?;
            put(buffer, offset, &[narrow])
        }
        VoxelKind::I16 => {
            let mean = mean_i128(source, full, dims, kind, voxel, descriptors)?;
            let narrow = i16::try_from(mean).map_err(|_err| VolumeError::LevelShape)?;
            put(buffer, offset, &narrow.to_le_bytes())
        }
        VoxelKind::U16 => {
            let mean = mean_i128(source, full, dims, kind, voxel, descriptors)?;
            let narrow = u16::try_from(mean).map_err(|_err| VolumeError::LevelShape)?;
            put(buffer, offset, &narrow.to_le_bytes())
        }
    }?;
    Ok(())
}

fn put(buffer: &mut [u8], offset: usize, bytes: &[u8]) -> Result<(), VolumeError> {
    let end = offset
        .checked_add(bytes.len())
        .ok_or(VolumeError::LevelShape)?;
    let slot = buffer.get_mut(offset..end).ok_or(VolumeError::LevelShape)?;
    slot.copy_from_slice(bytes);
    Ok(())
}

fn mean_i128(
    source: &[u8],
    full: [u32; 3],
    dims: [u32; 3],
    kind: VoxelKind,
    voxel: [u32; 3],
    descriptors: Option<&[PyramidSlice]>,
) -> Result<i128, PyramidError> {
    let (sum, included) = fold_parents(
        full,
        dims,
        voxel,
        (0_i128, 0_u128),
        |(sum, included), weights, parent| {
            let (value, stored) = read_stored(source, full, parent, kind)?;
            if is_padding(descriptors, parent[2], stored) {
                return Ok((sum, included));
            }
            let weight = weight_product(weights)?;
            let factor = i128::try_from(weight).map_err(|_| VolumeError::LevelShape)?;
            let term = value.checked_mul(factor).ok_or(VolumeError::LevelShape)?;
            let sum = sum.checked_add(term).ok_or(VolumeError::LevelShape)?;
            let included = included
                .checked_add(weight)
                .ok_or(VolumeError::LevelShape)?;
            Ok((sum, included))
        },
    )?;
    if included == 0 {
        return Err(PyramidError::AllPadding { voxel });
    }
    Ok(round_ties_away(sum, included)?)
}

/// Positive quiet NaN, payload only the quiet bit. F-222 decision 4.
/// The bits are written out so every target stores the same pattern.
const CANONICAL_NAN_BITS: u32 = 0x7fc0_0000;

fn mean_f32(
    source: &[u8],
    full: [u32; 3],
    dims: [u32; 3],
    voxel: [u32; 3],
    descriptors: Option<&[PyramidSlice]>,
) -> Result<f32, VolumeError> {
    let (sum, weight, any) = fold_parents(
        full,
        dims,
        voxel,
        (0.0_f64, 0.0_f64, false),
        |state, weights, parent| {
            let (sum, weight, any) = state;
            let [wx, wy, wz] = weights;
            let factor = weight_f64(wx)? * weight_f64(wy)? * weight_f64(wz)?;
            let sample = read_f32(source, full, parent)?;
            // F-222 decision 1. Finiteness is tested on the stored f32, before widening.
            if sample.is_finite() && !is_padding(descriptors, parent[2], Stored(sample)) {
                Ok((sum + factor * f64::from(sample), weight + factor, true))
            } else {
                Ok((sum, weight, any))
            }
        },
    )?;
    // F-222 decision 4. No finite sample, so the canonical quiet NaN, not an input payload.
    if !any {
        return Ok(f32::from_bits(CANONICAL_NAN_BITS));
    }
    let narrowed = narrow_f32(sum / weight);
    // F-222 decision 6. `narrow_f32` can return negative zero from a negative underflow.
    if narrowed.to_bits() == 0x8000_0000 {
        return Ok(f32::from_bits(0));
    }
    Ok(narrowed)
}

fn fold_parents<T>(
    full: [u32; 3],
    dims: [u32; 3],
    voxel: [u32; 3],
    mut state: T,
    mut fold: impl FnMut(T, [u64; 3], [u32; 3]) -> Result<T, VolumeError>,
) -> Result<T, VolumeError> {
    let [x, y, z] = voxel;
    let [fx, fy, fz] = full;
    let [dx, dy, dz] = dims;
    let (x0, x1) = parent_span(x, fx, dx).ok_or(VolumeError::LevelShape)?;
    let (y0, y1) = parent_span(y, fy, dy).ok_or(VolumeError::LevelShape)?;
    let (z0, z1) = parent_span(z, fz, dz).ok_or(VolumeError::LevelShape)?;
    let mut pz = z0;
    loop {
        let mut py = y0;
        loop {
            let mut px = x0;
            loop {
                let weights = [
                    axis_weight(x, px, fx, dx).ok_or(VolumeError::LevelShape)?,
                    axis_weight(y, py, fy, dy).ok_or(VolumeError::LevelShape)?,
                    axis_weight(z, pz, fz, dz).ok_or(VolumeError::LevelShape)?,
                ];
                state = fold(state, weights, [px, py, pz])?;
                if px == x1 {
                    break;
                }
                px += 1;
            }
            if py == y1 {
                break;
            }
            py += 1;
        }
        if pz == z1 {
            break;
        }
        pz += 1;
    }
    Ok(state)
}

/// Inclusive parent range `c * D / d` through `((c + 1) * D - 1) / d`.
fn parent_span(child: u32, full: u32, coarse: u32) -> Option<(u32, u32)> {
    if coarse == 0 {
        return None;
    }
    let c = u64::from(child);
    let wide = u64::from(full);
    let narrow = u64::from(coarse);
    let start = c.checked_mul(wide)? / narrow;
    let end = c.checked_add(1)?.checked_mul(wide)?.checked_sub(1)? / narrow;
    if start > end {
        return None;
    }
    Some((u32::try_from(start).ok()?, u32::try_from(end).ok()?))
}

/// Overlap of child `child` with parent `parent`.
///
/// The child covers `[c * D, (c + 1) * D)` and the parent covers
/// `[p * d, (p + 1) * d)`. One child's weights sum to `D`.
fn axis_weight(child: u32, parent: u32, full: u32, coarse: u32) -> Option<u64> {
    let c = u64::from(child);
    let p = u64::from(parent);
    let wide = u64::from(full);
    let narrow = u64::from(coarse);
    let child_hi = c.checked_add(1)?.checked_mul(wide)?;
    let parent_hi = p.checked_add(1)?.checked_mul(narrow)?;
    let child_lo = c.checked_mul(wide)?;
    let parent_lo = p.checked_mul(narrow)?;
    let upper = child_hi.min(parent_hi);
    let lower = child_lo.max(parent_lo);
    Some(upper.saturating_sub(lower))
}

fn weight_product(weights: [u64; 3]) -> Result<u128, VolumeError> {
    let [wx, wy, wz] = weights;
    u128::from(wx)
        .checked_mul(u128::from(wy))
        .and_then(|value| value.checked_mul(u128::from(wz)))
        .ok_or(VolumeError::LevelShape)
}

/// Nearest integer, ties away from zero.
///
/// For `S >= 0` the value is `(2S + W) / (2W)`. For `S < 0` it is
/// `-((-2S + W) / (2W))`. Both divisions are of non-negative values,
/// so truncating division matches the rule.
fn round_ties_away(sum: i128, weight: u128) -> Result<i128, VolumeError> {
    let w = i128::try_from(weight).map_err(|_err| VolumeError::LevelShape)?;
    if w <= 0 {
        return Err(VolumeError::LevelShape);
    }
    let double_w = w.checked_mul(2).ok_or(VolumeError::LevelShape)?;
    if sum >= 0 {
        let numer = sum
            .checked_mul(2)
            .and_then(|value| value.checked_add(w))
            .ok_or(VolumeError::LevelShape)?;
        return Ok(numer / double_w);
    }
    let positive = sum.checked_neg().ok_or(VolumeError::LevelShape)?;
    let numer = positive
        .checked_mul(2)
        .and_then(|value| value.checked_add(w))
        .ok_or(VolumeError::LevelShape)?;
    let magnitude = numer / double_w;
    magnitude.checked_neg().ok_or(VolumeError::LevelShape)
}

fn weight_f64(weight: u64) -> Result<f64, VolumeError> {
    let narrow = u32::try_from(weight).map_err(|_err| VolumeError::LevelShape)?;
    Ok(f64::from(narrow))
}

fn read_stored(
    source: &[u8],
    full: [u32; 3],
    voxel: [u32; 3],
    kind: VoxelKind,
) -> Result<(i128, Stored), VolumeError> {
    let [x, y, z] = voxel;
    let offset =
        stored_offset(full, x, y, z, kind.bytes_per_voxel()).ok_or(VolumeError::LevelShape)?;
    // These containers all convert to f32 exactly. Keep the integer
    // sample for the exact weighted numerator.
    match kind {
        VoxelKind::U8 => source
            .get(offset)
            .map(|&value| (i128::from(value), Stored(f32::from(value)))),
        VoxelKind::U16 => two_at(source, offset)
            .map(u16::from_le_bytes)
            .map(|value| (i128::from(value), Stored(f32::from(value)))),
        VoxelKind::I16 => two_at(source, offset)
            .map(i16::from_le_bytes)
            .map(|value| (i128::from(value), Stored(f32::from(value)))),
        VoxelKind::F32 => None,
    }
    .ok_or(VolumeError::LevelShape)
}

fn read_f32(source: &[u8], full: [u32; 3], voxel: [u32; 3]) -> Result<f32, VolumeError> {
    let [x, y, z] = voxel;
    let offset = stored_offset(full, x, y, z, 4).ok_or(VolumeError::LevelShape)?;
    let bytes = [
        source.get(offset).copied().ok_or(VolumeError::LevelShape)?,
        source
            .get(offset.checked_add(1).ok_or(VolumeError::LevelShape)?)
            .copied()
            .ok_or(VolumeError::LevelShape)?,
        source
            .get(offset.checked_add(2).ok_or(VolumeError::LevelShape)?)
            .copied()
            .ok_or(VolumeError::LevelShape)?,
        source
            .get(offset.checked_add(3).ok_or(VolumeError::LevelShape)?)
            .copied()
            .ok_or(VolumeError::LevelShape)?,
    ];
    Ok(f32::from_le_bytes(bytes))
}

fn two_at(source: &[u8], offset: usize) -> Option<[u8; 2]> {
    let next = offset.checked_add(1)?;
    Some([source.get(offset).copied()?, source.get(next).copied()?])
}

/// Section 19 layout: `((z * dy + y) * dx + x) * bytes_per_voxel`.
fn stored_offset(dims: [u32; 3], x: u32, y: u32, z: u32, width: usize) -> Option<usize> {
    let [dx, dy, dz] = dims;
    if x >= dx || y >= dy || z >= dz || width == 0 {
        return None;
    }
    let linear = u64::from(z)
        .checked_mul(u64::from(dy))?
        .checked_add(u64::from(y))?
        .checked_mul(u64::from(dx))?
        .checked_add(u64::from(x))?;
    let bytes = linear.checked_mul(u64::try_from(width).ok()?)?;
    usize::try_from(bytes).ok()
}

#[cfg(test)]
mod offset_bounds {
    use super::{
        axis_halved, axis_weight, coarser, parent_span, round_ties_away, scaled, stored_offset,
    };
    use crate::VolumeError;

    /// Section 19. `((z * dy + y) * dx + x) * width`.
    /// Dims `[2, 3, 4]`, voxel `(1, 2, 1)`, width 1.
    /// `(1 * 3 + 2) * 2 + 1 = 11`.
    /// x 2, y 3 and z 4 are one past each axis.
    /// Without the y check, y 3 is index `(0 * 3 + 3) * 2 + 0 = 6`.
    /// Width 0 is not a voxel, so the address is refused.
    #[test]
    fn stored_offset_refuses_each_axis() {
        assert_eq!(stored_offset([2, 3, 4], 1, 2, 1, 1), Some(11));
        assert_eq!(stored_offset([2, 3, 4], 2, 0, 0, 1), None);
        assert_eq!(stored_offset([2, 3, 4], 0, 3, 0, 1), None);
        assert_eq!(stored_offset([2, 3, 4], 0, 0, 4, 1), None);
        assert_eq!(stored_offset([2, 3, 4], 0, 0, 0, 0), None);
    }

    /// A zero axis is outside `1..=full`, on x, y and z.
    #[test]
    fn coarser_refuses_a_zero_axis() {
        assert!(!coarser([4, 4, 4], [0, 2, 2]));
        assert!(!coarser([4, 4, 4], [2, 0, 2]));
        assert!(!coarser([4, 4, 4], [2, 2, 0]));
    }

    /// A zero denominator has no spacing.
    #[test]
    fn scaled_refuses_a_zero_denominator() {
        assert_eq!(scaled([4, 4, 4], [1.0, 1.0, 1.0], [0, 2, 2]), None);
        assert_eq!(scaled([4, 4, 4], [1.0, 1.0, 1.0], [2, 0, 2]), None);
        assert_eq!(scaled([4, 4, 4], [1.0, 1.0, 1.0], [2, 2, 0]), None);
    }

    /// Child 0 against parent 5. The child covers `[0, 4)` and the parent
    /// covers `[10, 12)`. The overlap is 0, not a wrapped difference.
    #[test]
    fn axis_weight_of_a_disjoint_parent_is_zero() {
        assert_eq!(axis_weight(0, 5, 4, 2), Some(0));
    }

    /// Coarse 0 is not a parent range.
    #[test]
    fn parent_span_refuses_a_zero_coarse_axis() {
        assert_eq!(parent_span(0, 4, 0), None);
    }

    /// Weight 0 is not a mean.
    #[test]
    fn round_ties_away_refuses_a_zero_weight() {
        assert_eq!(round_ties_away(1, 0), Err(VolumeError::LevelShape));
    }

    /// Decision 6. `max(1, ceil(dim / 2^level))`.
    /// `ceil(0 / 2) = 0`, then the outer max makes 1.
    /// `ceil(5 / 2^32) = 1`. A shift of 32 does not fit in `u32`, so the
    /// level guard returns 1 rather than refusing the shape.
    #[test]
    fn axis_halved_keeps_the_max_and_the_wide_shift() {
        assert_eq!(axis_halved(0, 1), Some(1));
        assert_eq!(axis_halved(5, 32), Some(1));
        assert_eq!(axis_halved(5, 40), Some(1));
    }
}
