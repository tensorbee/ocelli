//! Threshold-connected segmentation. The caller chooses an aligned grid,
//! supplies modality samples and owns the label transaction.
use crate::{ComputeCtx, ComputeError, Kernel, KernelFamily};
use ocelli_render::{Caps, DeviceState, GpuContext, Tier};

/// A row-major voxel grid and a zero-based (column, row, plane) seed.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    /// Columns, rows and planes. Depth one gives a four-connected slice.
    pub size: [u32; 3],
    /// Only faces connect, including the two adjacent planes for a stack.
    pub seed: [u32; 3],
}

/// A rejected growth request never publishes a partial component.
#[derive(Debug, thiserror::Error)]
pub enum GrowError {
    /// Dimensions, input or scratch capacity do not agree.
    #[error("invalid region extent, mask or workspace")]
    Layout,
    /// Non-finite values, reversed threshold limits or background label.
    #[error("invalid segment, sample or threshold range")]
    Threshold,
    /// Outside the requested component domain.
    #[error("seed outside the eligible region")]
    Seed,
    /// The pipeline was prepared for another renderer context.
    #[error("region pipeline belongs to another device")]
    Device,
    /// Checked dispatch or pooled scratch refused the request.
    #[error(transparent)]
    Compute(#[from] ComputeError),
}

/// Classify one plane before traversal. Validity excludes padding. Other
/// segments are barriers. Compare in the supplied units without narrowing.
///
/// # Errors
/// Rejects empty or unequal planes, label zero, invalid limits or non-finite
/// valid samples before changing any entry.
pub fn classify(
    values: &[f64],
    valid: &[bool],
    labels: &[u16],
    segment: u16,
    [low, high]: [f64; 2],
    out: &mut [u32],
) -> Result<(), GrowError> {
    if values.is_empty()
        || [valid.len(), labels.len(), out.len()]
            .into_iter()
            .any(|n| n != values.len())
    {
        return Err(GrowError::Layout);
    }
    if segment == 0
        || !low.is_finite()
        || !high.is_finite()
        || low > high
        || values
            .iter()
            .zip(valid)
            .any(|(v, &ok)| ok && !v.is_finite())
    {
        return Err(GrowError::Threshold);
    }
    for (((&v, &ok), &label), dst) in values.iter().zip(valid).zip(labels).zip(out) {
        *dst = u32::from(ok && (label == 0 || label == segment) && (low..=high).contains(&v));
    }
    Ok(())
}

impl Region {
    fn checked_seed(self, eligible: &[u32]) -> Result<u32, GrowError> {
        let [w, h, d] = self.size;
        let [x, y, z] = self.seed;
        let n = w
            .checked_mul(h)
            .and_then(|n| n.checked_mul(d))
            .ok_or(GrowError::Layout)?;
        if n == 0
            || usize::try_from(n).ok() != Some(eligible.len())
            || eligible.iter().any(|&v| v > 1)
        {
            return Err(GrowError::Layout);
        }
        if x >= w || y >= h || z >= d {
            return Err(GrowError::Seed);
        }
        let seed = (z * h + y) * w + x;
        if eligible.get(index(seed)) != Some(&1) {
            return Err(GrowError::Seed);
        }
        Ok(seed)
    }
}

// The checked voxel count fits both a u32 and a slice length.
fn index(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// Write the seed component to a binary mask, marking on enqueue so a
/// queue with one entry per voxel is sufficient.
///
/// # Errors
/// Rejects invalid extents, non-binary input, mismatched buffers or
/// ineligible seeds before writing the output.
pub fn grow_cpu(
    region: Region,
    eligible: &[u32],
    mask: &mut [u32],
    queue: &mut [u32],
) -> Result<(), GrowError> {
    let seed = region.checked_seed(eligible)?;
    if mask.len() != eligible.len() || queue.len() < mask.len() {
        return Err(GrowError::Layout);
    }
    let [w, h, d] = region.size;
    let plane = w * h;
    mask.fill(0);
    let (mut head, mut tail) = (0, 0);
    let mut visit = |i: u32, q: &mut [u32], end: &mut usize| -> Result<(), GrowError> {
        let bit = mask.get_mut(index(i)).ok_or(GrowError::Layout)?;
        if *bit == 0 && eligible.get(index(i)) == Some(&1) {
            *bit = 1;
            *q.get_mut(*end).ok_or(GrowError::Layout)? = i;
            *end += 1;
        }
        Ok(())
    };
    visit(seed, queue, &mut tail)?;
    while head < tail {
        let i = *queue.get(head).ok_or(GrowError::Layout)?;
        head += 1;
        for (step, len) in [(1, w), (w, h), (plane, d)] {
            let c = (i / step) % len;
            if c > 0 {
                visit(i - step, queue, &mut tail)?;
            }
            if c + 1 < len {
                visit(i + step, queue, &mut tail)?;
            }
        }
    }
    Ok(())
}

/// Pipelines bound to one live renderer context. Rebuild after recovery.
pub struct RegionGrow<'gpu> {
    gpu: &'gpu GpuContext,
    lanes: u32,
    passes: [wgpu::ComputePipeline; 3],
    layout: wgpu::BindGroupLayout,
}

impl<'gpu> RegionGrow<'gpu> {
    /// Prepare on a compute-capable renderer before encoding frames.
    ///
    /// # Errors
    /// Returns the tier or device refusal from the shared context.
    pub fn new(gpu: &'gpu GpuContext) -> Result<Self, GrowError> {
        KernelFamily::RegionGrow.require_gpu(gpu.caps())?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost.into());
        }
        let device = gpu.device();
        let limits = device.limits();
        let lanes = limits
            .max_compute_workgroup_size_x
            .min(limits.max_compute_invocations_per_workgroup);
        if lanes == 0 {
            return Err(GrowError::Layout);
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("region grow"),
            source: wgpu::ShaderSource::Wgsl(include_str!("region.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[0, 1, 2, 3].map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {
                        read_only: binding < 2,
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let passes = ["initialize", "connect", "select_seed"].map(|name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(name),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("lanes", f64::from(lanes))],
                    ..Default::default()
                },
                cache: None,
            })
        });
        Ok(Self {
            gpu,
            lanes,
            passes,
            layout,
        })
    }

    /// Record a component mask into the caller's frame. Reserve one 16-byte
    /// parameter slot and three slots of four bytes per voxel. Only the first
    /// voxel-count words of the returned buffer are valid. Consume before
    /// finishing the frame. Discard the frame on error.
    ///
    /// # Errors
    /// Rejects invalid input, mismatched contexts, unsupported dispatch sizes,
    /// lost devices and insufficient pooled scratch.
    pub fn encode<'a>(
        &self,
        ctx: &mut ComputeCtx<'a>,
        region: Region,
        eligible: &[u32],
    ) -> Result<&'a wgpu::Buffer, GrowError> {
        if !std::ptr::eq(ctx.gpu(), self.gpu) {
            return Err(GrowError::Device);
        }
        let seed = region.checked_seed(eligible)?;
        let [w, h, d] = region.size;
        let n = w * h * d;
        let groups = n.div_ceil(self.lanes);
        let limit = self
            .gpu
            .device()
            .limits()
            .max_compute_workgroups_per_dimension;
        if groups > limit {
            return Err(GrowError::Layout);
        }
        let bytes = u64::from(n) * 4;
        let params = ctx.scratch(16)?;
        let input = ctx.scratch(bytes)?;
        let parents = ctx.scratch(bytes)?;
        let mask = ctx.scratch(bytes)?;
        let entries = [
            (0, params, 16),
            (1, input, bytes),
            (2, parents, bytes),
            (3, mask, bytes),
        ]
        .map(|(binding, buffer, len)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(len),
            }),
        });
        let bindings = self
            .gpu
            .device()
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &entries,
            });
        self.gpu
            .queue()
            .write_buffer(params, 0, bytemuck::cast_slice(&[w, h, n, seed]));
        self.gpu
            .queue()
            .write_buffer(input, 0, bytemuck::cast_slice(eligible));
        ctx.dispatch(&GrowPasses {
            grow: self,
            bindings,
            groups,
        })?;
        Ok(mask)
    }
}

struct GrowPasses<'a> {
    grow: &'a RegionGrow<'a>,
    bindings: wgpu::BindGroup,
    groups: u32,
}

impl Kernel for GrowPasses<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }
    fn workgroup(&self, caps: &Caps) -> [u32; 3] {
        [if caps.compute { self.grow.lanes } else { 0 }, 1, 1]
    }
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError> {
        let mut pass = ctx
            .encoder()
            .begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_bind_group(0, &self.bindings, &[]);
        for pipeline in &self.grow.passes {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(self.groups, 1, 1);
        }
        Ok(())
    }
}
