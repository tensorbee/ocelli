//! Full-resolution resampling from the renderer's integer brick atlas.

use crate::{ComputeCtx, ComputeError, Kernel, KernelFamily};
use ocelli_render::{Caps, DeviceState, GpuContext, Tier};
use wgpu::{Buffer, BufferUsages, Texture, TextureDimension, TextureFormat, TextureUsages};

/// Level-0 cell origins in x-fastest brick order. Each fourth word is padding.
#[derive(Clone, Copy)]
pub struct ResliceSource<'a> {
    /// Renderer-owned integer atlas.
    pub atlas: &'a Texture,
    /// Atlas texel origins for the full admitted source lattice.
    pub cells: &'a [[u32; 4]],
    /// Level-0 voxel dimensions.
    pub dims: [u32; 3],
    /// Edge in voxels of one brick.
    pub edge: u32,
}

/// Exact grid extent and its voxel-index affine map.
#[derive(Clone, Copy)]
pub struct ReslicePlane<'a> {
    /// Voxel index at output pixel (0, 0).
    pub first: [f64; 3],
    /// One output column in voxel units.
    pub across: [f64; 3],
    /// One output row in voxel units.
    pub down: [f64; 3],
    /// One half-open range of valid columns per row, in output pixels.
    pub spans: &'a [[u32; 2]],
    /// The renderer's modality slope and intercept.
    pub modality: [f32; 2],
}

/// A plane that cannot be dispatched on the renderer's device.
#[derive(Debug, thiserror::Error)]
pub enum ResliceError {
    /// Checked kernel dispatch refused.
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// The input atlas, dimensions or output surfaces cannot be bound.
    #[error("invalid GPU reslice layout")]
    Layout,
}

/// Device-local pipelines and bounded, queue-ordered scratch size classes.
pub struct ResliceKernel {
    device: wgpu::Device,
    unsigned: wgpu::ComputePipeline,
    signed: wgpu::ComputePipeline,
    params: Buffer,
    scratch: [Option<Buffer>; 4],
    lanes: u32,
}

impl ResliceKernel {
    /// Prepare the reslice pipelines on the renderer's device.
    ///
    /// # Errors
    ///
    /// Requires a live compute-capable device.
    pub fn new(gpu: &GpuContext) -> Result<Self, ResliceError> {
        KernelFamily::VolumeReslice.require_gpu(gpu.caps())?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost.into());
        }
        let device = gpu.device();
        let limits = device.limits();
        let lanes = 32
            .min(limits.max_compute_invocations_per_workgroup)
            .min(limits.max_compute_workgroup_size_x);
        if lanes == 0 || limits.max_storage_buffers_per_shader_stage < 4 {
            return Err(ResliceError::Layout);
        }
        let pipeline = |texel| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ocelli level-0 reslice"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("reslice.wgsl")
                        .replace("ATLAS_SAMPLE", texel)
                        .into(),
                ),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("ocelli level-0 reslice"),
                layout: None,
                module: &module,
                entry_point: Some("reslice"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("lanes", f64::from(lanes))],
                    ..Default::default()
                },
                cache: None,
            })
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocelli reslice grid"),
            size: 64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            device: device.clone(),
            unsigned: pipeline("u32"),
            signed: pipeline("i32"),
            params,
            scratch: Default::default(),
            lanes,
        })
    }

    /// True while these resources belong to the current renderer.
    pub fn belongs_to(&self, gpu: &GpuContext) -> bool {
        &self.device == gpu.device() && gpu.state() == DeviceState::Live
    }

    /// Record the compute pass and its copies to the renderer's two plane
    /// textures. The caller submits before reusing the scratch on this queue.
    ///
    /// # Errors
    ///
    /// Refuses unsupported atlas types, oversized buffers, incompatible
    /// textures, a device change or a checked dispatch failure.
    pub fn encode(
        &mut self,
        ctx: &mut ComputeCtx<'_>,
        source: ResliceSource<'_>,
        plane: ReslicePlane<'_>,
        values: &Texture,
        presence: &Texture,
    ) -> Result<(), ResliceError> {
        let gpu = ctx.gpu();
        if !self.belongs_to(gpu) || source.edge == 0 || source.dims.contains(&0) {
            return Err(ResliceError::Layout);
        }
        let pipeline = match source.atlas.format() {
            TextureFormat::R8Uint | TextureFormat::R16Uint => &self.unsigned,
            TextureFormat::R16Sint => &self.signed,
            _ => return Err(ResliceError::Layout),
        };
        let size = values.size();
        let width = size.width;
        let height = size.height;
        let limits = gpu.device().limits();
        let groups = width.div_ceil(4).div_ceil(self.lanes);
        let bricks = source.dims.map(|axis| axis.div_ceil(source.edge));
        let cell_count = bricks.into_iter().try_fold(1_u32, u32::checked_mul);
        if !copy_plane(values, TextureFormat::R32Float)
            || !copy_plane(presence, TextureFormat::R8Unorm)
            || source.atlas.dimension() != TextureDimension::D3
            || !source
                .atlas
                .usage()
                .contains(TextureUsages::TEXTURE_BINDING)
            || presence.size() != size
            || size.depth_or_array_layers != 1
            || width == 0
            || height == 0
            || groups > limits.max_compute_workgroups_per_dimension
            || height > limits.max_compute_workgroups_per_dimension
            || usize::try_from(height) != Ok(plane.spans.len())
            || cell_count.and_then(|n| usize::try_from(n).ok()) != Some(source.cells.len())
            || plane
                .spans
                .iter()
                .any(|&[start, end]| start > end || end > width)
            || plane.modality.into_iter().any(|value| !value.is_finite())
            || !atlas_contains(&source, bricks)
        {
            return Err(ResliceError::Layout);
        }
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let value_row = width
            .checked_mul(4)
            .ok_or(ResliceError::Layout)?
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or(ResliceError::Layout)?;
        let mask_row = width
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or(ResliceError::Layout)?;
        let cell_count = cell_count.ok_or(ResliceError::Layout)?;
        let lengths = [
            u64::from(cell_count) * 16,
            (u64::from(width) + u64::from(height)) * 32,
            u64::from(value_row) * u64::from(height),
            u64::from(mask_row) * u64::from(height),
        ];
        let cap = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
            .min(gpu.caps().max_buffer);
        let classes = lengths.map(|bytes| bytes.next_power_of_two());
        const SCRATCH_BUDGET: u64 = 32 * 1024 * 1024;
        if classes.iter().any(|&bytes| bytes > cap) || classes.iter().sum::<u64>() > SCRATCH_BUDGET
        {
            return Err(ResliceError::Layout);
        }
        let host_axes = split_axes(&plane, width)?;
        // Trim old classes when changing shape would exceed the retained budget.
        if self
            .scratch
            .iter()
            .zip(classes)
            .map(|(slot, requested)| {
                slot.as_ref()
                    .map_or(requested, |held| held.size().max(requested))
            })
            .sum::<u64>()
            > SCRATCH_BUDGET
        {
            self.scratch = Default::default();
        }
        for (slot, bytes) in self.scratch.iter_mut().zip(classes) {
            if slot.as_ref().is_none_or(|held| held.size() < bytes) {
                *slot = Some(gpu.device().create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ocelli reslice scratch"),
                    size: bytes,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
        }
        let [cells, axes, computed, mask] = self
            .scratch
            .each_ref()
            .map(|slot| slot.as_ref().ok_or(ResliceError::Layout));
        let (cells, axes, computed, mask) = (cells?, axes?, computed?, mask?);
        let [x, y, z] = source.dims;
        let params = [
            [x, y, z, source.edge],
            [bricks[0], bricks[1], 0, 0],
            [width, height, value_row / 4, mask_row / 4],
            [
                plane.modality[0].to_bits(),
                plane.modality[1].to_bits(),
                0,
                0,
            ],
        ];
        let queue = gpu.queue();
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        queue.write_buffer(cells, 0, bytemuck::cast_slice(source.cells));
        queue.write_buffer(axes, 0, bytemuck::cast_slice(&host_axes));
        let view = source
            .atlas
            .create_view(&wgpu::TextureViewDescriptor::default());
        let bindings = gpu.device().create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli reslice bindings"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: cells.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: axes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: computed.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: mask.as_entire_binding(),
                },
            ],
        });
        ctx.dispatch(&ReslicePass {
            pipeline,
            bindings: &bindings,
            lanes: self.lanes,
            groups: [groups, height],
        })?;
        for (buffer, texture, row) in [(computed, values, value_row), (mask, presence, mask_row)] {
            ctx.encoder().copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                },
                texture.as_image_copy(),
                size,
            );
        }
        Ok(())
    }
}

fn copy_plane(texture: &Texture, format: TextureFormat) -> bool {
    texture.format() == format
        && texture.dimension() == TextureDimension::D2
        && texture.sample_count() == 1
        && texture.usage().contains(TextureUsages::COPY_DST)
}

fn atlas_contains(source: &ResliceSource<'_>, [gx, gy, gz]: [u32; 3]) -> bool {
    let size = source.atlas.size();
    let atlas = [size.width, size.height, size.depth_or_array_layers];
    let mut origins = source.cells.iter();
    for z in 0..gz {
        for y in 0..gy {
            for x in 0..gx {
                let Some(&[ox, oy, oz, _]) = origins.next() else {
                    return false;
                };
                for ((origin, address), (dim, limit)) in [ox, oy, oz]
                    .into_iter()
                    .zip([x, y, z])
                    .zip(source.dims.into_iter().zip(atlas))
                {
                    let need = (dim - address * source.edge).min(source.edge);
                    if origin.checked_add(need).is_none_or(|end| end > limit) {
                        return false;
                    }
                }
            }
        }
    }
    origins.next().is_none()
}

fn split_axes(plane: &ReslicePlane<'_>, width: u32) -> Result<Vec<[i32; 4]>, ResliceError> {
    let mut words = Vec::new();
    let mut append = |position: [f64; 3], [start, end]: [u32; 2]| {
        let [x, y, z] = position.map(split_index);
        let ((wx, fx), (wy, fy), (wz, fz)) = (x?, y?, z?);
        words.push([wx, wy, wz, i32::try_from(start).ok()?]);
        words.push([fx, fy, fz, i32::try_from(end).ok()?]);
        Some(())
    };
    let [ix, iy, iz] = plane.first;
    let [dx, dy, dz] = plane.down;
    for (row, &span) in (0_u32..).zip(plane.spans) {
        let row = f64::from(row);
        append([ix + dx * row, iy + dy * row, iz + dz * row], span).ok_or(ResliceError::Layout)?;
    }
    for col in 0..width {
        append(plane.across.map(|step| step * f64::from(col)), [0, 0])
            .ok_or(ResliceError::Layout)?;
    }
    Ok(words)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "The finite index and its 24-bit fraction fit i32"
)]
fn split_index(index: f64) -> Option<(i32, i32)> {
    // Leave signed headroom for adding the two contributions and carry.
    if !(-536_870_912.0..=536_870_912.0).contains(&index) {
        return None;
    }
    let whole = index.floor();
    let fraction = ((index - whole) * 16_777_216.0).round();
    Some((whole as i32, fraction as i32))
}

struct ReslicePass<'a> {
    pipeline: &'a wgpu::ComputePipeline,
    bindings: &'a wgpu::BindGroup,
    lanes: u32,
    groups: [u32; 2],
}

impl Kernel for ReslicePass<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }

    fn workgroup(&self, _: &Caps) -> [u32; 3] {
        [self.lanes, 1, 1]
    }

    fn dispatch(&self, ctx: &mut ComputeCtx<'_>) -> Result<(), ComputeError> {
        let mut pass = ctx
            .encoder()
            .begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.bindings, &[]);
        pass.dispatch_workgroups(self.groups[0], self.groups[1], 1);
        Ok(())
    }
}
