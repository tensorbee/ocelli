//! Bounded exact frequencies for native monochrome statistics.

use std::{sync::mpsc, time::Duration};

use ocelli_render::{Caps, GpuContext, Tier};

use crate::{BufferPool, ComputeCtx, ComputeError, Kernel, KernelFamily, SizeClass};

/// Maximum number of input words in one frequency request.
pub const FREQUENCY_SAMPLES: usize = 1 << 20;
/// Maximum number of distinct integral values in one request's range.
pub const FREQUENCY_VALUES: u32 = 1 << 16;

const TIMEOUT: Duration = Duration::from_secs(5);
const INPUT_BYTES: u64 = 4 << 20;
const OUTPUT_BYTES: u64 = 256 * 1024;

/// Renderer-owned native dispatch with scratch and mapping reused per request.
pub struct FrequencyKernel<'gpu> {
    gpu: &'gpu GpuContext,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    pool: BufferPool<'gpu>,
    readback: wgpu::Buffer,
    lanes: u32,
}

impl<'gpu> FrequencyKernel<'gpu> {
    /// Allocate the bounded bank for one native consumer.
    ///
    /// # Errors
    /// Requires a compute-capable live device and a fitting bank.
    pub fn new(gpu: &'gpu GpuContext) -> Result<Self, ComputeError> {
        KernelFamily::ModalityFrequencies.require_gpu(gpu.caps())?;
        let pool = BufferPool::new(
            gpu,
            1,
            &[
                SizeClass {
                    bytes: INPUT_BYTES,
                    slots: 1,
                },
                SizeClass {
                    bytes: OUTPUT_BYTES,
                    slots: 1,
                },
            ],
            INPUT_BYTES + OUTPUT_BYTES,
        )?;
        let device = gpu.device();
        let limits = device.limits();
        let lanes = limits
            .max_compute_workgroup_size_x
            .min(limits.max_compute_invocations_per_workgroup);
        if lanes == 0 {
            return Err(ComputeError::Workgroup {
                requested: [1, 1, 1],
            });
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("modality frequencies"),
            source: wgpu::ShaderSource::Wgsl(include_str!("frequency.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("count_offsets"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("lanes", f64::from(lanes))],
                ..Default::default()
            },
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("modality frequencies readback"),
            size: OUTPUT_BYTES,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Self {
            gpu,
            pipeline,
            layout,
            pool,
            readback,
            lanes,
        })
    }

    /// Count the occupied offsets. Each offset must be smaller than `values`.
    ///
    /// Refusal leaves the caller free to use CPU. If the device or readback
    /// fails, discard this owner before issuing another request.
    pub fn count(&mut self, offsets: &[u32], values: u32) -> Option<Vec<u32>> {
        let len = u32::try_from(offsets.len()).ok()?;
        if offsets.is_empty()
            || offsets.len() > FREQUENCY_SAMPLES
            || values == 0
            || values > FREQUENCY_VALUES
            || offsets.iter().any(|&value| value >= values)
        {
            return None;
        }
        let groups = len.div_ceil(self.lanes);
        if groups
            > self
                .gpu
                .device()
                .limits()
                .max_compute_workgroups_per_dimension
        {
            return None;
        }
        let mut frame = self.pool.begin_frame().ok()?;
        let mut ctx = frame.context();
        let input_len = u64::from(len) * 4;
        let output_len = u64::from(values) * 4;
        let output = ctx.scratch(OUTPUT_BYTES).ok()?;
        let input = ctx.scratch(INPUT_BYTES).ok()?;
        let entries = [(input, input_len), (output, output_len)];
        let [input_entry, output_entry] = entries.map(|(buffer, size)| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            })
        });
        let bindings = self
            .gpu
            .device()
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: input_entry,
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: output_entry,
                    },
                ],
            });
        self.gpu
            .queue()
            .write_buffer(input, 0, bytemuck::cast_slice(offsets));
        ctx.encoder().clear_buffer(output, 0, Some(output_len));
        ctx.dispatch(&Count {
            pipeline: &self.pipeline,
            bindings: &bindings,
            groups,
            lanes: self.lanes,
        })
        .ok()?;
        ctx.encoder()
            .copy_buffer_to_buffer(output, 0, &self.readback, 0, Some(output_len));
        let commands = frame.finish().ok()?;
        let (tx, rx) = mpsc::channel();
        commands.map_buffer_on_submit(
            &self.readback,
            wgpu::MapMode::Read,
            ..output_len,
            move |result| {
                let _ = tx.send(result);
            },
        );
        let submitted = self.gpu.queue().submit([commands]);
        self.gpu
            .device()
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submitted),
                timeout: Some(TIMEOUT),
            })
            .ok()?;
        rx.recv_timeout(TIMEOUT).ok()?.ok()?;
        let mapped = self.readback.get_mapped_range(..output_len).ok()?;
        let counts = bytemuck::try_cast_slice::<u8, u32>(&mapped)
            .ok()
            .map(<[u32]>::to_vec);
        drop(mapped);
        self.readback.unmap();
        counts.filter(|words| words.iter().map(|&n| u64::from(n)).sum::<u64>() == u64::from(len))
    }
}

struct Count<'a> {
    pipeline: &'a wgpu::ComputePipeline,
    bindings: &'a wgpu::BindGroup,
    groups: u32,
    lanes: u32,
}

impl Kernel for Count<'_> {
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
        pass.dispatch_workgroups(self.groups, 1, 1);
        Ok(())
    }
}
