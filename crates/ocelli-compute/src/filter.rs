//! Integer display filtering on one source plane.
use crate::{ComputeCtx, ComputeError, Filter, FilterError, Kernel, KernelFamily};
use ocelli_render::{Caps, DeviceState, GpuContext, Tier};

fn validate([w, h]: [u32; 2], input: &[u32]) -> Result<u32, FilterError> {
    let n = w.checked_mul(h).ok_or(FilterError::Layout)?;
    if n == 0 || usize::try_from(n) != Ok(input.len()) || input.iter().any(|&v| v > 511) {
        return Err(FilterError::Layout);
    }
    Ok(n)
}

/// Apply a filter to row-major display bytes in words. Bit 8 excludes a
/// sample from the neighbourhood and preserves its low byte.
///
/// # Errors
/// Rejects invalid layout and reserved bits before writing.
pub fn filter_cpu(
    size: [u32; 2],
    input: &[u32],
    output: &mut [u32],
    filter: Filter,
) -> Result<(), FilterError> {
    validate(size, input)?;
    if input.len() != output.len() {
        return Err(FilterError::Layout);
    }
    let w = usize::try_from(size[0]).map_err(|_| FilterError::Layout)?;
    for (i, slot) in output.iter_mut().enumerate() {
        *slot = u32::from(
            filter
                .at(i, w, input.len(), |j| input.get(j).copied())
                .ok_or(FilterError::Layout)?,
        );
    }
    Ok(())
}

/// Refusal before submitting a filtered plane.
#[derive(Debug, thiserror::Error)]
pub enum FilterDispatchError {
    /// Invalid samples or dispatch extent.
    #[error(transparent)]
    Plane(#[from] FilterError),
    /// Shared renderer or pool refused the request.
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// Pipeline and encoder belong to different contexts.
    #[error("filter device mismatch")]
    Device,
}

/// Tier A pipeline. Callers on tiers B and C use [`filter_cpu`].
pub struct FilterKernel<'a> {
    gpu: &'a GpuContext,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    lanes: u32,
}

impl<'gpu> FilterKernel<'gpu> {
    /// Prepare once per live renderer.
    ///
    /// # Errors
    /// Requires a live compute-capable device.
    pub fn new(gpu: &'gpu GpuContext) -> Result<Self, FilterDispatchError> {
        KernelFamily::DisplayFilter.require_gpu(gpu.caps())?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost.into());
        }
        let device = gpu.device();
        let limits = device.limits();
        let lanes = limits
            .max_compute_workgroup_size_x
            .min(limits.max_compute_invocations_per_workgroup);
        if lanes == 0 {
            return Err(FilterError::Layout.into());
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("display filter"),
            source: wgpu::ShaderSource::Wgsl(include_str!("filter.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("apply_filter"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("lanes", f64::from(lanes))],
                ..Default::default()
            },
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        Ok(Self {
            gpu,
            pipeline,
            layout,
            lanes,
        })
    }

    /// Record a plane on the caller's encoder using one 16-byte slot
    /// and two four-byte-per-pixel slots. Consume the logical prefix of
    /// the result in the same frame. Discard the frame on failure.
    ///
    /// # Errors
    /// Refuses invalid planes, context mismatch, unsupported dispatch
    /// extent and insufficient pooled scratch.
    pub fn encode<'a>(
        &self,
        ctx: &mut ComputeCtx<'a>,
        size: [u32; 2],
        input: &[u32],
        filter: Filter,
    ) -> Result<&'a wgpu::Buffer, FilterDispatchError> {
        if !std::ptr::eq(ctx.gpu(), self.gpu) {
            return Err(FilterDispatchError::Device);
        }
        let n = validate(size, input)?;
        let groups = n.div_ceil(self.lanes);
        if groups
            > self
                .gpu
                .device()
                .limits()
                .max_compute_workgroups_per_dimension
        {
            return Err(FilterError::Layout.into());
        }
        let bytes = u64::from(n) * 4;
        let params = ctx.scratch(16)?;
        let src = ctx.scratch(bytes)?;
        let dst = ctx.scratch(bytes)?;
        let entries =
            [(0, params, 16), (1, src, bytes), (2, dst, bytes)].map(|(binding, buffer, len)| {
                wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(len),
                    }),
                }
            });
        let bindings = self
            .gpu
            .device()
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &entries,
            });
        let config = [
            size[0],
            size[1],
            u32::from(filter.kind().code()),
            u32::from(filter.strength()),
        ];
        self.gpu
            .queue()
            .write_buffer(params, 0, bytemuck::cast_slice(&config));
        self.gpu
            .queue()
            .write_buffer(src, 0, bytemuck::cast_slice(input));
        ctx.dispatch(&FilterPass {
            kernel: self,
            bindings,
            groups,
        })?;
        Ok(dst)
    }
}

struct FilterPass<'a> {
    kernel: &'a FilterKernel<'a>,
    bindings: wgpu::BindGroup,
    groups: u32,
}
impl Kernel for FilterPass<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }
    fn workgroup(&self, caps: &Caps) -> [u32; 3] {
        [if caps.compute { self.kernel.lanes } else { 0 }, 1, 1]
    }
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError> {
        let mut pass = ctx
            .encoder()
            .begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&self.kernel.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.dispatch_workgroups(self.groups, 1, 1);
        Ok(())
    }
}
