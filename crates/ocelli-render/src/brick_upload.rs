//! F-043. Chunked brick residency is the upload path for every volume.
//!
//! Decision D11. A volume that fits in one 3D texture is still uploaded as
//! bricks. There is no size threshold. The texture lives here. `ocelli-cache`
//! keeps the host brick and does not gain a wgpu dependency. Section 30's
//! frustum, level selection, indirection texture and prefetch are not this
//! module. Phase 1 uploads every ready brick and does not evict one to a
//! byte budget.

use ocelli_cache::{AtlasFormat, Brick, BrickKey, BrickSample};

use crate::caps::Tier;

/// Why a brick was not copied into a 3D texture.
///
/// A refusal names no substitute format. The caller gets the brick back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrickUploadError {
    /// Tier C creates no texture. The format is not consulted.
    #[error("brick upload is unavailable on tier C, which creates no texture")]
    Unavailable,
    /// The one format for this sample cannot be bound and copied, or the
    /// caller named a different format. No second format is tried.
    #[error("the brick format cannot be sampled and copied, and no other format is used")]
    FormatUnavailable,
    /// An axis is longer than the device 3D limit, or the tight row does not
    /// fit in the copy dimensions.
    #[error("a brick axis is longer than the device 3D texture limit")]
    ExtentUnavailable,
    /// An axis is zero, so there is no texture to create.
    #[error("a brick extent is empty")]
    EmptyExtent,
    /// `samples.len()` is not the extent times the sample width. Nothing is written.
    #[error("brick byte length is not the extent times the sample width, so nothing was uploaded")]
    WrongLength,
    /// F-122. The GPU residency budget cannot admit this brick's atlas cell.
    /// Nothing is written and the host brick is returned.
    #[error("the GPU residency budget cannot admit this brick")]
    Residency,
}

/// The 3D texture a brick would become. The extent is the brick's own extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrickPlan {
    extent: [u32; 3],
    format: wgpu::TextureFormat,
    bytes_per_row: u32,
    rows_per_image: u32,
}

impl BrickPlan {
    /// Texture size in texels. Not the volume size and not the nominal edge.
    pub const fn extent(self) -> [u32; 3] {
        self.extent
    }

    /// The one format [`brick_format`] allows for this sample.
    pub const fn format(self) -> wgpu::TextureFormat {
        self.format
    }

    /// Tight row stride for `write_texture`. Not the 256-byte readback pad.
    pub const fn bytes_per_row(self) -> u32 {
        self.bytes_per_row
    }

    /// Rows in one z slice of the brick.
    pub const fn rows_per_image(self) -> u32 {
        self.rows_per_image
    }
}

/// The format that stores the container bytes with no numeric conversion.
///
/// `U8` is `R8Uint`. `U16` is `R16Uint`. `I16` is `R16Sint`. `F32` is
/// `R32Float`. `Unorm` scales to 0 to 1 and is not this function's result.
/// Widening an integer sample to `R32Float` is not this function's result.
pub const fn brick_format(sample: BrickSample) -> wgpu::TextureFormat {
    match sample {
        BrickSample::U8 => wgpu::TextureFormat::R8Uint,
        BrickSample::I16 => wgpu::TextureFormat::R16Sint,
        BrickSample::U16 => wgpu::TextureFormat::R16Uint,
        BrickSample::F32 => wgpu::TextureFormat::R32Float,
    }
}

/// Decide the texture before any device call.
///
/// Tier C returns [`BrickUploadError::Unavailable`] and does not name a
/// format. An empty axis is [`BrickUploadError::EmptyExtent`]. An axis past
/// `max_texture_dimension_3d` is [`BrickUploadError::ExtentUnavailable`].
/// `format` must be [`brick_format`] for the brick's sample, and the features
/// must include `TEXTURE_BINDING` and `COPY_DST`. No second format is tried.
///
/// # Errors
///
/// See [`BrickUploadError`]. [`BrickUploadError::WrongLength`] is
/// [`brick_bytes_match`], because the plan is the texture and the length is
/// the buffer.
pub fn brick_plan(
    tier: Tier,
    max_texture_dimension_3d: u32,
    format: wgpu::TextureFormat,
    features: wgpu::TextureFormatFeatures,
    brick: &Brick,
) -> Result<BrickPlan, BrickUploadError> {
    if tier == Tier::Cpu {
        return Err(BrickUploadError::Unavailable);
    }
    if format != brick_format(brick.sample) {
        return Err(BrickUploadError::FormatUnavailable);
    }
    let [width, height, depth] = brick.extent;
    if width == 0 || height == 0 || depth == 0 {
        return Err(BrickUploadError::EmptyExtent);
    }
    if width > max_texture_dimension_3d
        || height > max_texture_dimension_3d
        || depth > max_texture_dimension_3d
    {
        return Err(BrickUploadError::ExtentUnavailable);
    }
    let Some(bytes_per_row) = row_bytes(width, brick.sample) else {
        return Err(BrickUploadError::ExtentUnavailable);
    };
    if !features.allowed_usages.contains(required_usages()) {
        return Err(BrickUploadError::FormatUnavailable);
    }
    Ok(BrickPlan {
        extent: brick.extent,
        format,
        bytes_per_row,
        rows_per_image: height,
    })
}

/// Whether `brick.samples.len()` is the voxel count times the sample width.
///
/// That product is the only accepted length. The check does not write.
///
/// # Errors
///
/// [`BrickUploadError::WrongLength`] when the buffer is a different length.
/// [`BrickUploadError::ExtentUnavailable`] when the product does not fit in
/// `usize`.
pub fn brick_bytes_match(brick: &Brick) -> Result<(), BrickUploadError> {
    let Some(expected) = expected_len(brick.extent, brick.sample) else {
        return Err(BrickUploadError::ExtentUnavailable);
    };
    if brick.samples.len() == expected {
        Ok(())
    } else {
        Err(BrickUploadError::WrongLength)
    }
}

fn required_usages() -> wgpu::TextureUsages {
    wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST
}

fn row_bytes(width: u32, sample: BrickSample) -> Option<u32> {
    let voxel = u32::try_from(sample.bytes_per_voxel()).ok()?;
    width.checked_mul(voxel)
}

fn expected_len(extent: [u32; 3], sample: BrickSample) -> Option<usize> {
    let [width, height, depth] = extent;
    let row = usize::try_from(width)
        .ok()?
        .checked_mul(sample.bytes_per_voxel())?;
    let plane = row.checked_mul(usize::try_from(height).ok()?)?;
    plane.checked_mul(usize::try_from(depth).ok()?)
}

/// The texture format an atlas cell stores.
///
/// Signed and unsigned sixteen-bit samples are different atlas formats with
/// the same cell bytes, which is why the bank is keyed by `AtlasFormat` and
/// not by the byte width alone.
pub const fn atlas_format(format: AtlasFormat) -> wgpu::TextureFormat {
    match format {
        AtlasFormat::U8 => wgpu::TextureFormat::R8Uint,
        AtlasFormat::I16 => wgpu::TextureFormat::R16Sint,
        AtlasFormat::U16 => wgpu::TextureFormat::R16Uint,
        AtlasFormat::F32 => wgpu::TextureFormat::R32Float,
    }
}

/// One format bank's 3D atlas. Cells are packed along x, then y, then z.
pub(crate) struct AtlasBank {
    pub(crate) edge: u32,
    pub(crate) cells: [u32; 3],
    pub(crate) texture: wgpu::Texture,
}

impl AtlasBank {
    /// Create an empty atlas for `cells` cells of `format`.
    pub(crate) fn create(device: &wgpu::Device, format: AtlasFormat, cells: [u32; 3]) -> Self {
        let edge = format.cell_edge();
        let [cx, cy, cz] = cells;
        let size = wgpu::Extent3d {
            width: cx.saturating_mul(edge).max(1),
            height: cy.saturating_mul(edge).max(1),
            depth_or_array_layers: cz.saturating_mul(edge).max(1),
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli brick atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: atlas_format(format),
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            edge,
            cells,
            texture,
        }
    }

    /// The atlas texel origin of cell `index`.
    pub(crate) fn cell_origin(&self, index: u32) -> [u32; 3] {
        let [cx, cy, _] = self.cells;
        if cx == 0 || cy == 0 {
            return [0, 0, 0];
        }
        let x = index % cx;
        let y = (index / cx) % cy;
        let z = index / cx.saturating_mul(cy).max(1);
        [
            x.saturating_mul(self.edge),
            y.saturating_mul(self.edge),
            z.saturating_mul(self.edge),
        ]
    }

    /// Copy one brick's true extent into its atlas cell at `index`.
    pub(crate) fn write(
        &self,
        queue: &wgpu::Queue,
        index: u32,
        extent: [u32; 3],
        bytes_per_row: u32,
        samples: &[u8],
    ) {
        let [x, y, z] = self.cell_origin(index);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z },
                aspect: wgpu::TextureAspect::All,
            },
            samples,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(extent[1]),
            },
            wgpu::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: extent[2],
            },
        );
    }
}

/// An indirection texture's extent: one texel per brick of the level grid.
pub(crate) fn indirection_extent(dims: [u32; 3], edge: u32) -> Option<[u32; 3]> {
    if edge == 0 {
        return None;
    }
    Some([
        dims[0].div_ceil(edge),
        dims[1].div_ceil(edge),
        dims[2].div_ceil(edge),
    ])
}

/// Create the `R32Uint` indirection texture for a level grid.
pub(crate) fn create_indirection(
    device: &wgpu::Device,
    extent: [u32; 3],
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli ray indirection"),
        size: wgpu::Extent3d {
            width: extent[0].max(1),
            height: extent[1].max(1),
            depth_or_array_layers: extent[2].max(1),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::R32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ocelli ray indirection"),
        format: Some(wgpu::TextureFormat::R32Uint),
        dimension: Some(wgpu::TextureViewDimension::D3),
        ..Default::default()
    });
    (texture, view)
}

/// Write the indirection table: `cell index + 1` for every bound brick, and
/// zero for every absent brick.
pub(crate) fn write_indirection(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    extent: [u32; 3],
    entries: &[(BrickKey, [u32; 3], u32)],
) {
    let [ex, ey, ez] = extent;
    let count = usize::try_from(ex)
        .ok()
        .and_then(|x| usize::try_from(ey).ok().and_then(|y| x.checked_mul(y)))
        .and_then(|xy| usize::try_from(ez).ok().and_then(|z| xy.checked_mul(z)))
        .unwrap_or(0);
    let mut texels = vec![0u32; count];
    for (_, brick, index) in entries {
        let [x, y, z] = *brick;
        if x >= ex || y >= ey || z >= ez {
            continue;
        }
        let Some(offset) = indirection_offset(extent, [x, y, z]) else {
            continue;
        };
        if let Some(cell) = texels.get_mut(offset) {
            *cell = index.saturating_add(1);
        }
    }
    let bytes = bytemuck::cast_slice(&texels);
    let row = ex.saturating_mul(4);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: Some(ey),
        },
        wgpu::Extent3d {
            width: ex.max(1),
            height: ey.max(1),
            depth_or_array_layers: ez.max(1),
        },
    );
}

/// The linear texel offset of a brick coordinate, x fastest.
fn indirection_offset(extent: [u32; 3], brick: [u32; 3]) -> Option<usize> {
    let [ex, ey, _] = extent;
    let [x, y, z] = brick;
    let row = usize::try_from(ex).ok()?;
    let height = usize::try_from(ey).ok()?;
    let cell = usize::try_from(y)
        .ok()?
        .checked_mul(row)?
        .checked_add(usize::try_from(x).ok()?)?;
    let plane = usize::try_from(z)
        .ok()?
        .checked_mul(row.checked_mul(height)?)?;
    cell.checked_add(plane)
}
