//! Pack resident scalar atlas texels into a renderer-owned float32 tensor.

use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use ocelli_render::{DeviceIdentity, DeviceState, GpuContext};

use crate::ComputeCtx;

const PREFERRED_LANES: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RegionHeader {
    origin_edge: [u32; 4],
    extent: [u32; 4],
    first_brick: [u32; 4],
    brick_count: [u32; 4],
    rescale: [f32; 4],
}

/// A level-zero voxel box backed by one scalar, three-dimensional atlas.
pub struct VolumeTensorRegion<'a> {
    /// Included corner in volume coordinates.
    pub origin: [u32; 3],
    /// Voxel counts in the x, y and z directions.
    pub extent: [u32; 3],
    /// Nominal edge of an atlas cell in texels.
    pub brick_edge: u32,
    /// Atlas XYZ origins plus one padding lane, in x-fastest brick order.
    /// The caller resolves and checks each cell against the current graph.
    pub atlas_origins: &'a [[u32; 4]],
    /// Modality affine already resolved by the volume session.
    pub rescale: [f32; 2],
}

/// An atlas tensor request could not be encoded on the current device.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum VolumeTensorError {
    /// The current tier lacks the required compute support.
    #[error("volume tensor packing requires WebGPU compute")]
    Unavailable,
    /// The renderer device has been lost.
    #[error("renderer device is stale")]
    Stale,
    /// The atlas, box, destination or dispatch exceeds the supported layout.
    #[error("volume tensor layout cannot be bound on this device")]
    Layout,
}

/// Pipeline and reusable size-class metadata storage for one device.
pub struct VolumeTensorPacker {
    owner: DeviceIdentity,
    pipelines: [Option<wgpu::ComputePipeline>; 3],
    metadata: Option<wgpu::Buffer>,
}

impl VolumeTensorPacker {
    /// Start with no allocations. The first valid request reserves its size class.
    #[must_use]
    pub fn new(gpu: &GpuContext) -> Self {
        Self {
            owner: gpu.device_identity(),
            pipelines: [None, None, None],
            metadata: None,
        }
    }

    /// Submit one out-of-frame dispatch. The caller supplies an atlas and
    /// output buffer owned by this device. Queue order protects previous
    /// packs when their metadata buffer is reused.
    ///
    /// # Errors
    ///
    /// Refuses a stale device, unsupported tier or invalid binding layout.
    pub fn pack(
        &mut self,
        gpu: &GpuContext,
        atlas: &wgpu::Texture,
        region: VolumeTensorRegion<'_>,
        output: &wgpu::Buffer,
    ) -> Result<(), VolumeTensorError> {
        if gpu.state() != DeviceState::Live {
            return Err(VolumeTensorError::Stale);
        }
        if !self.owner.belongs_to(gpu) {
            *self = Self::new(gpu);
        }
        if !gpu.supports_compute() {
            return Err(VolumeTensorError::Unavailable);
        }
        let device = gpu.device();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Ocelli volume tensor"),
        });
        let lanes = ComputeCtx::new(gpu, &mut encoder).workgroup_1d(PREFERRED_LANES);
        if lanes == 0 {
            return Err(VolumeTensorError::Unavailable);
        }
        let limits = device.limits();
        let header = prepare_region(atlas, &region)?;
        let [x, y, z] = region.extent;
        let groups = [x.div_ceil(lanes), y, z];
        let words = region
            .extent
            .into_iter()
            .try_fold(1_u32, u32::checked_mul)
            .ok_or(VolumeTensorError::Layout)?;
        let output_bytes = u64::from(words) * 4;
        let header_bytes =
            u64::try_from(size_of::<RegionHeader>()).map_err(|_| VolumeTensorError::Layout)?;
        let metadata_bytes = u64::try_from(size_of_val(region.atlas_origins))
            .ok()
            .and_then(|bytes| bytes.checked_add(header_bytes))
            .ok_or(VolumeTensorError::Layout)?;
        let storage_limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if groups
            .into_iter()
            .any(|n| n > limits.max_compute_workgroups_per_dimension)
            || limits.max_storage_buffers_per_shader_stage < 2
            || limits.max_sampled_textures_per_shader_stage == 0
            || output_bytes > output.size()
            || output_bytes > storage_limit
            || !output.usage().contains(wgpu::BufferUsages::STORAGE)
            || metadata_bytes > storage_limit
        {
            return Err(VolumeTensorError::Layout);
        }

        let [unsigned, signed, float] = &mut self.pipelines;
        let (slot, wgsl_type, sample_type) = match atlas.format() {
            wgpu::TextureFormat::R8Uint | wgpu::TextureFormat::R16Uint => {
                (unsigned, "u32", wgpu::TextureSampleType::Uint)
            }
            wgpu::TextureFormat::R16Sint => (signed, "i32", wgpu::TextureSampleType::Sint),
            wgpu::TextureFormat::R32Float => (
                float,
                "f32",
                wgpu::TextureSampleType::Float { filterable: false },
            ),
            _ => return Err(VolumeTensorError::Layout),
        };
        let pipeline =
            slot.get_or_insert_with(|| make_pipeline(device, wgsl_type, sample_type, lanes));
        if self
            .metadata
            .as_ref()
            .is_none_or(|buffer| buffer.size() < metadata_bytes)
        {
            self.metadata = Some(
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Ocelli volume tensor atlas coordinates"),
                    size: metadata_bytes
                        .checked_next_power_of_two()
                        .unwrap_or(storage_limit)
                        .min(storage_limit),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            );
        }
        let metadata = self.metadata.as_ref().ok_or(VolumeTensorError::Layout)?;
        let view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ocelli volume tensor"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: metadata,
                        offset: 0,
                        size: wgpu::BufferSize::new(metadata_bytes),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: output,
                        offset: 0,
                        size: wgpu::BufferSize::new(output_bytes),
                    }),
                },
            ],
        });
        let queue = gpu.queue();
        queue.write_buffer(metadata, 0, bytes_of(&header));
        queue.write_buffer(metadata, header_bytes, cast_slice(region.atlas_origins));

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ocelli volume tensor"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
        drop(pass);
        queue.submit([encoder.finish()]);
        Ok(())
    }
}

fn prepare_region(
    atlas: &wgpu::Texture,
    region: &VolumeTensorRegion<'_>,
) -> Result<RegionHeader, VolumeTensorError> {
    let [x, y, z] = region.extent;
    let [ox, oy, oz] = region.origin;
    let edge = region.brick_edge;
    if x == 0
        || y == 0
        || z == 0
        || edge == 0
        || atlas.dimension() != wgpu::TextureDimension::D3
        || !atlas.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
        || !region.rescale.into_iter().all(f32::is_finite)
    {
        return Err(VolumeTensorError::Layout);
    }
    let end = [
        ox.checked_add(x - 1).ok_or(VolumeTensorError::Layout)?,
        oy.checked_add(y - 1).ok_or(VolumeTensorError::Layout)?,
        oz.checked_add(z - 1).ok_or(VolumeTensorError::Layout)?,
    ];
    let [bx, by, bz] = region.origin.map(|n| n / edge);
    let [lx, ly, lz] = end.map(|n| n / edge);
    // Each brick count is bounded by its nonzero extent.
    let [nx, ny, nz] = [lx - bx + 1, ly - by + 1, lz - bz + 1];
    let cells = [nx, ny, nz].into_iter().try_fold(1_u32, u32::checked_mul);
    if cells.and_then(|n| usize::try_from(n).ok()) != Some(region.atlas_origins.len()) {
        return Err(VolumeTensorError::Layout);
    }
    let [ex, ey, ez] = end;
    let fits_axis = |base: u32, brick, last, end, limit| {
        let local_end = if brick == last { end % edge } else { edge - 1 };
        base.checked_add(local_end)
            .is_some_and(|texel| texel < limit)
    };
    let mut cells = region.atlas_origins.iter();
    for z in bz..=lz {
        for y in by..=ly {
            for x in bx..=lx {
                let &[ox, oy, oz, _] = cells.next().ok_or(VolumeTensorError::Layout)?;
                if !fits_axis(ox, x, lx, ex, atlas.width())
                    || !fits_axis(oy, y, ly, ey, atlas.height())
                    || !fits_axis(oz, z, lz, ez, atlas.depth_or_array_layers())
                {
                    return Err(VolumeTensorError::Layout);
                }
            }
        }
    }
    let [slope, intercept] = region.rescale;
    Ok(RegionHeader {
        origin_edge: [ox, oy, oz, edge],
        extent: [x, y, z, 0],
        first_brick: [bx, by, bz, 0],
        brick_count: [nx, ny, nz, 0],
        rescale: [slope, intercept, 0.0, 0.0],
    })
}

fn make_pipeline(
    device: &wgpu::Device,
    wgsl_type: &str,
    sample_type: wgpu::TextureSampleType,
    lanes: u32,
) -> wgpu::ComputePipeline {
    let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ocelli volume tensor bindings"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type,
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            storage(1, true),
            storage(2, false),
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Ocelli volume tensor layout"),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Ocelli volume tensor shader"),
        source: wgpu::ShaderSource::Wgsl(
            include_str!("volume_tensor.wgsl")
                .replace("SAMPLE_TYPE", wgsl_type)
                .into(),
        ),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Ocelli volume tensor pipeline"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("pack"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: &[("lanes", f64::from(lanes))],
            ..Default::default()
        },
        cache: None,
    })
}
