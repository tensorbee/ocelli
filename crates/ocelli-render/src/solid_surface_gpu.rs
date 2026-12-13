//! GPU resources for one opaque indexed surface draw.

use ocelli_core::{Pt, World};
use ocelli_viewport::view::f32_from_f64;
use wgpu::util::DeviceExt;

use crate::graph::{UNORM8_WGSL, unorm8_constant};
use crate::{SOLID_SURFACE_WGSL, SolidSurfaceCamera};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const UNIFORM_BYTES: usize = size_of::<[[f32; 4]; 4]>();

/// One admitted surface, sharing the row's origin and depth attachment.
pub struct SolidSurfaceMesh<'a> {
    /// Patient points in millimetres.
    pub vertices: &'a [Pt<World>],
    /// Zero-based, mesh-local triangle indices, in source order.
    pub triangles: &'a [[u32; 3]],
    /// Linear RGB used for the opaque presentation.
    pub linear_rgb: [f32; 3],
}

/// Refusals before creating or updating GPU surface resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SolidSurfaceError {
    /// No eligible triangles, invalid index, colour or patient coordinate.
    #[error("invalid solid surface mesh")]
    Mesh,
    /// The logical vertex, index, uniform and depth allocations do not fit.
    #[error("the solid surface exceeds the available workspace")]
    Budget,
    /// The target extent or buffer exceeds a device limit.
    #[error("the solid surface exceeds a device limit")]
    DeviceLimit,
    /// The target or bounds pivot changed and needs a freshly staged row.
    #[error("the solid surface camera does not match the staged row")]
    Camera,
}

/// Pipeline shared by surface rows drawn into the same colour format.
pub struct SolidSurfacePipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl SolidSurfacePipeline {
    /// Compile this pipeline once on the worker-owned device.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli opaque surface uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(64),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocelli opaque surface layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli opaque indexed surface"),
            source: wgpu::ShaderSource::Wgsl(format!("{UNORM8_WGSL}{SOLID_SURFACE_WGSL}").into()),
        });
        let constants = [unorm8_constant(format)];
        let stage = wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..wgpu::PipelineCompilationOptions::default()
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ocelli opaque surface depth pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("solid_surface_vertex"),
                compilation_options: stage.clone(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("solid_surface_fragment"),
                compilation_options: stage,
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipeline }
    }

    pub(crate) fn fragment_pipeline(&self) -> wgpu::RenderPipeline {
        self.pipeline.clone()
    }

    /// Stage a candidate beside the old row, using the caller's remaining
    /// logical resource and temporary CPU scratch allowance.
    ///
    /// # Errors
    /// Refuses invalid geometry and unrepresentable allocations before
    /// constructing a new GPU row.
    pub fn stage(
        &self,
        device: &wgpu::Device,
        camera: &SolidSurfaceCamera,
        meshes: &[SolidSurfaceMesh<'_>],
        available: usize,
    ) -> Result<SolidSurfaceRow, SolidSurfaceError> {
        let extent = camera.extent;
        let limits = device.limits();
        let allocation = surface_allocation(camera, meshes, &limits, available)?;
        let mut draws = Vec::new();
        draws
            .try_reserve_exact(meshes.len())
            .map_err(|_| SolidSurfaceError::Budget)?;
        let mut positions = Vec::new();
        positions
            .try_reserve_exact(allocation.vertices)
            .map_err(|_| SolidSurfaceError::Budget)?;
        let row_bytes = allocation
            .gpu
            .checked_add(
                draws
                    .capacity()
                    .checked_mul(size_of::<SurfaceDraw>())
                    .ok_or(SolidSurfaceError::Budget)?,
            )
            .ok_or(SolidSurfaceError::Budget)?;
        let scratch = positions
            .capacity()
            .checked_mul(size_of::<[f32; 3]>())
            .ok_or(SolidSurfaceError::Budget)?;
        if row_bytes
            .checked_add(scratch)
            .and_then(|peak| peak.checked_add(allocation.upload))
            .is_none_or(|peak| peak > available)
        {
            return Err(SolidSurfaceError::Budget);
        }
        let depth = depth_attachment(device, extent);
        for mesh in meshes {
            positions.clear();
            positions.extend(
                mesh.vertices
                    .iter()
                    .map(|&point| local_point(camera, point)),
            );
            let vertices = surface_buffer(
                device,
                "ocelli solid surface vertices",
                bytemuck::cast_slice(&positions),
                wgpu::BufferUsages::VERTEX,
            );
            let indices = surface_buffer(
                device,
                "ocelli solid surface indices",
                bytemuck::cast_slice(mesh.triangles),
                wgpu::BufferUsages::INDEX,
            );
            let colour = mesh.linear_rgb;
            let uniform = surface_buffer(
                device,
                "ocelli solid surface transform",
                bytemuck::bytes_of(&uniform_data(camera, colour)),
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            );
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocelli solid surface transform"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            });
            let index_count = u32::try_from(mesh.triangles.len())
                .ok()
                .and_then(|count| count.checked_mul(3))
                .ok_or(SolidSurfaceError::DeviceLimit)?;
            draws.push(SurfaceDraw {
                vertices,
                indices,
                uniform,
                bind,
                index_count,
                colour,
            });
        }
        Ok(SolidSurfaceRow {
            depth,
            draws,
            extent,
            pivot: camera.pivot,
            row_bytes,
            device_bytes: allocation.gpu,
            buffer_bytes: allocation.buffer_bytes,
        })
    }

    /// Encode the staged opaque row into the worker's existing encoder.
    /// The caller provides a colour target of the row's extent and format.
    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        row: &SolidSurfaceRow,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ocelli opaque surface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &row.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        for draw in &row.draws {
            pass.set_bind_group(0, &draw.bind, &[]);
            pass.set_vertex_buffer(0, draw.vertices.slice(..));
            pass.set_index_buffer(draw.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..draw.index_count, 0, 0..1);
        }
    }
}

struct SurfaceDraw {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    index_count: u32,
    colour: [f32; 3],
}

fn depth_bytes(extent: [u32; 2]) -> Result<usize, SolidSurfaceError> {
    extent
        .into_iter()
        .try_fold(4_usize, |bytes, n| {
            bytes.checked_mul(usize::try_from(n).ok()?)
        })
        .ok_or(SolidSurfaceError::Budget)
}

fn depth_attachment(device: &wgpu::Device, extent: [u32; 2]) -> wgpu::TextureView {
    let [width, height] = extent;
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli opaque surface depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// The previous depth attachment held during a solid surface resize.
pub struct SolidSurfaceDepth {
    // An owned view retains its texture until commit or rollback.
    view: wgpu::TextureView,
    extent: [u32; 2],
    bytes: usize,
}

impl SolidSurfaceDepth {
    pub(crate) fn prepare(
        device: &wgpu::Device,
        extent: [u32; 2],
        available: usize,
    ) -> Result<Self, SolidSurfaceError> {
        if extent.contains(&0)
            || extent
                .into_iter()
                .any(|n| n > device.limits().max_texture_dimension_2d)
        {
            return Err(SolidSurfaceError::DeviceLimit);
        }
        let bytes = depth_bytes(extent)?;
        if bytes > available {
            return Err(SolidSurfaceError::Budget);
        }
        Ok(Self {
            view: depth_attachment(device, extent),
            extent,
            bytes,
        })
    }

    /// Logical bytes of this depth texture, including while it is detached.
    #[must_use]
    pub const fn retained_bytes(&self) -> usize {
        self.bytes
    }
}

/// One staged surface row. Camera changes reuse its mesh and depth resources.
pub struct SolidSurfaceRow {
    depth: wgpu::TextureView,
    draws: Vec<SurfaceDraw>,
    extent: [u32; 2],
    pivot: Pt<World>,
    row_bytes: usize,
    device_bytes: usize,
    buffer_bytes: usize,
}

impl SolidSurfaceRow {
    pub(crate) const fn extent(&self) -> [u32; 2] {
        self.extent
    }

    /// Logical retained buffers, depth texture and CPU draw descriptors.
    #[must_use]
    pub const fn retained_bytes(&self) -> usize {
        self.row_bytes
    }

    /// Logical device bytes and the possible pending mapped buffer copies.
    #[must_use]
    pub const fn queue_bytes(&self) -> (usize, usize) {
        (self.device_bytes, self.buffer_bytes)
    }

    pub(crate) fn camera_upload_bytes(&self) -> Option<usize> {
        self.draws.len().checked_mul(UNIFORM_BYTES)
    }

    pub(crate) fn replace_depth(
        &mut self,
        depth: SolidSurfaceDepth,
        queue: &wgpu::Queue,
        camera: &SolidSurfaceCamera,
    ) -> Result<SolidSurfaceDepth, SolidSurfaceError> {
        if camera.extent != depth.extent
            || camera.pivot != self.pivot
            || !camera.clip_rows.into_iter().flatten().all(f32::is_finite)
        {
            return Err(SolidSurfaceError::Camera);
        }
        let old_depth_bytes = depth_bytes(self.extent)?;
        let bytes = self
            .row_bytes
            .checked_sub(old_depth_bytes)
            .and_then(|fixed| fixed.checked_add(depth.bytes))
            .ok_or(SolidSurfaceError::Budget)?;
        let device_bytes = self
            .buffer_bytes
            .checked_add(depth.bytes)
            .ok_or(SolidSurfaceError::Budget)?;
        let previous = SolidSurfaceDepth {
            view: std::mem::replace(&mut self.depth, depth.view),
            extent: std::mem::replace(&mut self.extent, depth.extent),
            bytes: old_depth_bytes,
        };
        self.row_bytes = bytes;
        self.device_bytes = device_bytes;
        self.set_camera(queue, camera)?;
        Ok(previous)
    }

    /// Update camera uniforms without reuploading or reallocating the mesh.
    ///
    /// # Errors
    /// Changes to the extent or patient pivot require a fresh stage.
    pub fn set_camera(
        &self,
        queue: &wgpu::Queue,
        camera: &SolidSurfaceCamera,
    ) -> Result<(), SolidSurfaceError> {
        if camera.extent != self.extent
            || camera.pivot != self.pivot
            || !camera.clip_rows.into_iter().flatten().all(f32::is_finite)
        {
            return Err(SolidSurfaceError::Camera);
        }
        for draw in &self.draws {
            queue.write_buffer(
                &draw.uniform,
                0,
                bytemuck::bytes_of(&uniform_data(camera, draw.colour)),
            );
        }
        Ok(())
    }
}

struct SurfaceAllocation {
    gpu: usize,
    vertices: usize,
    upload: usize,
    buffer_bytes: usize,
}

fn surface_allocation(
    camera: &SolidSurfaceCamera,
    meshes: &[SolidSurfaceMesh<'_>],
    limits: &wgpu::Limits,
    available: usize,
) -> Result<SurfaceAllocation, SolidSurfaceError> {
    let extent = camera.extent;
    if extent.contains(&0)
        || extent
            .into_iter()
            .any(|n| n > limits.max_texture_dimension_2d)
    {
        return Err(SolidSurfaceError::DeviceLimit);
    }
    if meshes.is_empty() || !camera.clip_rows.into_iter().flatten().all(f32::is_finite) {
        return Err(SolidSurfaceError::Mesh);
    }
    let depth = depth_bytes(extent)?;
    let mut buffer_payload = 0_usize;
    let mut largest_buffer = 0;
    let mut vertices = 0;
    for mesh in meshes {
        if mesh.vertices.is_empty()
            || mesh.triangles.is_empty()
            || mesh
                .triangles
                .iter()
                .flatten()
                .any(|&index| usize::try_from(index).map_or(true, |n| n >= mesh.vertices.len()))
            || !mesh
                .linear_rgb
                .into_iter()
                .all(|value| (0.0..=1.0).contains(&value))
            || mesh
                .vertices
                .iter()
                .any(|&point| !local_point(camera, point).into_iter().all(f32::is_finite))
        {
            return Err(SolidSurfaceError::Mesh);
        }
        let sizes = [
            mesh.vertices.len().checked_mul(size_of::<[f32; 3]>()),
            Some(size_of_val(mesh.triangles)),
            Some(UNIFORM_BYTES),
        ];
        for size in sizes {
            let size = size.ok_or(SolidSurfaceError::Budget)?;
            if u64::try_from(size).map_or(true, |n| n > limits.max_buffer_size) {
                return Err(SolidSurfaceError::DeviceLimit);
            }
            buffer_payload = buffer_payload
                .checked_add(size)
                .ok_or(SolidSurfaceError::Budget)?;
            largest_buffer = largest_buffer.max(size);
        }
        u32::try_from(mesh.triangles.len())
            .ok()
            .and_then(|count| count.checked_mul(3))
            .ok_or(SolidSurfaceError::DeviceLimit)?;
        vertices = vertices.max(mesh.vertices.len());
    }
    let gpu = depth
        .checked_add(buffer_payload)
        .ok_or(SolidSurfaceError::Budget)?;
    // wgpu 30.0.1's mapped-at-creation buffers can each leave a staging
    // copy pending in wgpu-core. WebGPU's mapped range also creates a
    // temporary WASM Vec for the buffer being copied. DeviceExt maps one
    // buffer at a time, and these mesh fields already meet copy alignment.
    let upload = buffer_payload
        .checked_add(largest_buffer)
        .ok_or(SolidSurfaceError::Budget)?;
    let cpu = meshes
        .len()
        .checked_mul(size_of::<SurfaceDraw>())
        .and_then(|bytes| bytes.checked_add(vertices.checked_mul(size_of::<[f32; 3]>())?))
        .ok_or(SolidSurfaceError::Budget)?;
    if gpu
        .checked_add(cpu)
        .and_then(|peak| peak.checked_add(upload))
        .is_none_or(|peak| peak > available)
    {
        return Err(SolidSurfaceError::Budget);
    }
    Ok(SurfaceAllocation {
        gpu,
        vertices,
        upload,
        buffer_bytes: buffer_payload,
    })
}

fn local_point(camera: &SolidSurfaceCamera, point: Pt<World>) -> [f32; 3] {
    [
        point.x - camera.pivot.x,
        point.y - camera.pivot.y,
        point.z - camera.pivot.z,
    ]
    .map(f32_from_f64)
}

fn uniform_data(camera: &SolidSurfaceCamera, [r, g, b]: [f32; 3]) -> [[f32; 4]; 4] {
    let [right, up, depth] = camera.clip_rows;
    [right, up, depth, [r, g, b, 1.0]]
}

fn surface_buffer(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        SolidSurfaceCamera, SolidSurfaceError, SolidSurfaceMesh, SurfaceDraw, surface_allocation,
    };
    use ocelli_core::Pt;

    #[test]
    fn surface_stage_prices_pending_mapped_uploads_and_one_position_scratch() {
        let points = [
            Pt::new(0.0, 0.0, 0.0),
            Pt::new(1.0, 0.0, 0.0),
            Pt::new(0.0, 1.0, 1.0),
        ];
        let mesh = |triangles| SolidSurfaceMesh {
            vertices: &points,
            triangles,
            linear_rgb: [1.0, 0.0, 0.0],
        };
        let camera = SolidSurfaceCamera {
            pivot: Pt::new(0.0, 0.0, 0.0),
            extent: [8, 4],
            clip_rows: [[0.0; 4]; 3],
        };
        // Each mesh retains 36 vertex, 12 index, and 64 uniform bytes.
        // Their uploads can remain pending together. The WebGPU view can
        // also materialise one current mapped range in the WASM heap.
        let upload_per_mesh = 36 + 12 + 64;
        let gpu = 128 + 2 * upload_per_mesh;
        let total = gpu + 2 * size_of::<SurfaceDraw>() + 36 + 2 * upload_per_mesh + 64;
        let limits = wgpu::Limits::downlevel_defaults();
        let pair = [mesh(&[[0, 1, 2]]), mesh(&[[0, 1, 2]])];
        let priced = surface_allocation(&camera, &pair, &limits, total);
        assert!(matches!(
            priced,
            Ok(plan) if plan.gpu == gpu && plan.vertices == 3
                && plan.buffer_bytes == 2 * upload_per_mesh && plan.upload == 2 * upload_per_mesh + 64
        ));
        assert!(matches!(
            surface_allocation(&camera, &pair, &limits, total - 1),
            Err(SolidSurfaceError::Budget)
        ));
        assert!(matches!(
            surface_allocation(&camera, &[mesh(&[[0, 1, 3]])], &limits, total),
            Err(SolidSurfaceError::Mesh)
        ));
    }
}
