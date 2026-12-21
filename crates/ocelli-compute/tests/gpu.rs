//! F-125 equipped tests. A software adapter cannot qualify this path.

use std::cell::Cell;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ocelli_compute::{BufferPool, ComputeCtx, ComputeError, Kernel, SizeClass};
use ocelli_render::{
    Caps, DeviceState, GpuContext, ResolvedAdapter, Tier, TierRequest, resolve_adapter,
};

fn opened() -> Result<(ResolvedAdapter, GpuContext), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let mut clock = || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let adapter = pollster::block_on(resolve_adapter(TierRequest::Auto, &mut clock))
        .ok_or("F-125 requires an equipped Tier A adapter")?;
    let gpu = pollster::block_on(adapter.open())?;
    assert!(gpu.supports_compute(), "F-125 requires physical Tier A");
    Ok((adapter, gpu))
}

struct AddSequence<'a> {
    pipeline: &'a wgpu::ComputePipeline,
    bindings: &'a wgpu::BindGroup,
    size: [u32; 3],
    calls: &'a Cell<u32>,
}

impl Kernel for AddSequence<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }

    fn workgroup(&self, caps: &Caps) -> [u32; 3] {
        if caps.compute { self.size } else { [0, 1, 1] }
    }

    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError> {
        self.calls.set(self.calls.get() + 1);
        let mut pass = ctx
            .encoder()
            .begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.bindings, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        Ok(())
    }
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn two_gpu_results_share_the_renderer_encoder_and_submission()
-> Result<(), Box<dyn std::error::Error>> {
    let (_, gpu) = opened()?;
    check_gpu_results(&gpu)
}

fn check_gpu_results(gpu: &GpuContext) -> Result<(), Box<dyn std::error::Error>> {
    let device = gpu.device();
    let mut pool = BufferPool::new(
        gpu,
        1,
        &[SizeClass {
            bytes: 16,
            slots: 2,
        }],
        32,
    )?;
    let mut frame = pool.begin_frame()?;
    let mut ctx = frame.context();
    let lanes = ctx.workgroup_1d(4);
    assert_eq!(lanes, 4, "this fixture requires four invocations");
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("F-125 integer vector"),
        source: wgpu::ShaderSource::Wgsl(
            r"
            @group(0) @binding(0) var<storage, read_write> output: array<u32>;
            override lanes: u32;
            @compute @workgroup_size(lanes)
            fn add(@builtin(global_invocation_id) id: vec3<u32>) {
                output[id.x] += 7u + 3u * id.x;
            }
        "
            .into(),
        ),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("F-125 integer vector"),
        layout: None,
        module: &shader,
        entry_point: Some("add"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: &[("lanes", f64::from(lanes))],
            ..Default::default()
        },
        cache: None,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("F-125 verification readback"),
        size: 32,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let calls = Cell::new(0);
    let limits = device.limits();
    let invocations = limits.max_compute_invocations_per_workgroup;
    let x = invocations.min(limits.max_compute_workgroup_size_x);
    let y = invocations / x + 1;
    assert!(y <= limits.max_compute_workgroup_size_y);
    let refused_sizes = [
        [0, 1, 1],
        [limits.max_compute_workgroup_size_x + 1, 1, 1],
        [x, y, 1],
    ];
    assert!(matches!(
        ctx.scratch(0),
        Err(ComputeError::ScratchUnavailable { bytes: 0 })
    ));
    for (offset, repeats) in [(0, 1), (16, 2)] {
        let buffer = ctx.scratch(16)?;
        ctx.encoder().clear_buffer(buffer, 0, None);
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let kernel = AddSequence {
            pipeline: &pipeline,
            bindings: &bindings,
            size: [lanes, 1, 1],
            calls: &calls,
        };
        let before = calls.get();
        for size in refused_sizes {
            let invalid = AddSequence { size, ..kernel };
            assert!(
                matches!(ctx.dispatch(&invalid), Err(ComputeError::Workgroup { requested }) if requested == size)
            );
        }
        assert_eq!(calls.get(), before);
        for _ in 0..repeats {
            ctx.dispatch(&kernel)?;
        }
        ctx.encoder()
            .copy_buffer_to_buffer(buffer, 0, &readback, offset, Some(16));
    }
    assert_eq!(calls.get(), 3);
    assert!(matches!(
        ctx.scratch(16),
        Err(ComputeError::ScratchUnavailable { bytes: 16 })
    ));
    let commands = frame.finish()?;
    assert!(matches!(pool.begin_frame(), Err(ComputeError::PoolBusy)));
    let (tx, rx) = mpsc::channel();
    commands.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    let submission = gpu.queue().submit([commands]);
    assert!(matches!(pool.begin_frame(), Err(ComputeError::PoolBusy)));
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(Duration::from_secs(10)),
    })?;
    rx.recv_timeout(Duration::from_secs(5))??;
    let contents = readback.get_mapped_range(..)?;
    let expected = [7_u32, 10, 13, 16, 14, 20, 26, 32]
        .map(u32::to_le_bytes)
        .concat();
    assert_eq!(&*contents, expected.as_slice());
    assert!(
        pool.begin_frame().is_ok(),
        "GPU completion returns the bank"
    );
    Ok(())
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn banks_reuse_after_cancellation_and_refuse_after_real_device_loss()
-> Result<(), Box<dyn std::error::Error>> {
    let (adapter, gpu) = opened()?;
    let sizes = [
        SizeClass {
            bytes: 63,
            slots: 1,
        },
        SizeClass {
            bytes: 13,
            slots: 1,
        },
    ];
    {
        let mut pool = BufferPool::new(&gpu, 2, &sizes, 160)?;
        let mut frame = pool.begin_frame()?;
        let first_identity = frame.context().scratch(13)?.clone();
        assert_eq!(first_identity.size(), 16);
        assert_eq!(frame.context().scratch(13)?.size(), 64);
        drop(frame);
        let mut reused = pool.begin_frame()?;
        assert_eq!(reused.context().scratch(13)?, &first_identity);
        let pending = reused.finish()?;
        let mut other = pool.begin_frame()?;
        assert_ne!(other.context().scratch(13)?, &first_identity);
        let other = other.finish()?;
        assert!(matches!(pool.begin_frame(), Err(ComputeError::PoolBusy)));
        drop(pending);
        let mut recycled = pool.begin_frame()?;
        assert_eq!(recycled.context().scratch(13)?, &first_identity);
        let growth = ocelli_compute::RegionGrow::new(&gpu)?;
        gpu.device().destroy();
        let until = Instant::now() + Duration::from_secs(5);
        while gpu.state() == DeviceState::Live && Instant::now() < until {
            let _ = gpu.device().poll(wgpu::PollType::Poll);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(
            recycled.context().scratch(13),
            Err(ComputeError::DeviceLost)
        ));
        let one = ocelli_compute::Region {
            size: [1; 3],
            seed: [0; 3],
        };
        assert!(matches!(
            growth.encode(&mut recycled.context(), one, &[1]),
            Err(ocelli_compute::GrowError::Compute(ComputeError::DeviceLost))
        ));
        let calls = Cell::new(0);
        assert!(matches!(
            recycled.context().dispatch(&CountDispatch(&calls)),
            Err(ComputeError::DeviceLost)
        ));
        assert_eq!(calls.get(), 0);
        assert!(matches!(recycled.finish(), Err(ComputeError::DeviceLost)));
        drop(other);
        assert!(matches!(pool.begin_frame(), Err(ComputeError::DeviceLost)));
    }
    drop(gpu);
    let fresh = pollster::block_on(adapter.open())?;
    check_gpu_results(&fresh)
}

struct CountDispatch<'a>(&'a Cell<u32>);

impl Kernel for CountDispatch<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }

    fn workgroup(&self, _caps: &Caps) -> [u32; 3] {
        [1, 1, 1]
    }

    fn dispatch(&self, _ctx: &mut ComputeCtx) -> Result<(), ComputeError> {
        self.0.set(self.0.get() + 1);
        Ok(())
    }
}

#[test]
#[ignore = "requires physical Tier A"]
fn region_mask_on_reused_bank() -> Result<(), Box<dyn std::error::Error>> {
    use ocelli_compute::{Region, RegionGrow};
    let (_, gpu) = opened()?;
    let grow = RegionGrow::new(&gpu)?;
    let mut pool = BufferPool::new(
        &gpu,
        1,
        &[SizeClass {
            bytes: 16384,
            slots: 4,
        }],
        65536,
    )?;
    let readback = gpu.device().create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16384,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut winding = vec![1; 1025 * 3];
    winding.get_mut(1025..2049).ok_or("fixture")?.fill(0);
    let shape = [3, 2, 2];
    let islands = vec![0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0];
    for (size, seed, input, expected) in [
        ([1025, 3, 1], [0, 2, 0], winding.clone(), winding),
        (
            [2; 3],
            [0, 0, 1],
            vec![0, 0, 1, 0, 1, 0, 0, 0],
            vec![0, 0, 0, 0, 1, 0, 0, 0],
        ),
        (
            shape,
            [2, 0, 0],
            islands.clone(),
            vec![0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0],
        ),
        (
            shape,
            [0, 1, 0],
            islands,
            vec![0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (
            [3, 3, 1],
            [0, 0, 0],
            vec![1, 1, 0, 0, 1, 0, 1, 0, 1],
            vec![1, 1, 0, 0, 1, 0, 0, 0, 0],
        ),
        ([1; 3], [0; 3], vec![1], vec![1]),
    ] {
        let mut frame = pool.begin_frame()?;
        let mut ctx = frame.context();
        let out = grow.encode(&mut ctx, Region { size, seed }, &input)?;
        let bytes = u64::try_from(input.len())? * 4;
        ctx.encoder()
            .copy_buffer_to_buffer(out, 0, &readback, 0, bytes);
        let cmds = frame.finish()?;
        let (tx, rx) = mpsc::channel();
        cmds.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        let index = gpu.queue().submit([cmds]);
        gpu.device().poll(wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: Some(Duration::from_secs(10)),
        })?;
        rx.recv_timeout(Duration::from_secs(5))??;
        {
            let data = readback.get_mapped_range(..)?;
            assert_eq!(
                data.get(..usize::try_from(bytes)?),
                Some(
                    expected
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>()
                        .as_slice()
                )
            );
        }
        readback.unmap();
    }
    let mut frame = pool.begin_frame()?;
    let mut ctx = frame.context();
    let unit = Region {
        size: [1; 3],
        seed: [0; 3],
    };
    assert!(grow.encode(&mut ctx, unit, &[0]).is_err());
    ctx.scratch(4)?;
    assert!(grow.encode(&mut ctx, unit, &[1]).is_err());
    Ok(())
}

/// PS3.3 C.11.2.1.2 identity window. See filter.rs for impulse weights.
#[test]
#[ignore = "requires physical Tier A"]
fn filter_reuses_bank() -> Result<(), Box<dyn std::error::Error>> {
    use ocelli_compute::{Filter, FilterKernel, FilterKind::*};
    let (_, gpu) = opened()?;
    let kernel = FilterKernel::new(&gpu)?;
    let mut pool = BufferPool::new(
        &gpu,
        1,
        &[SizeClass {
            bytes: 16384,
            slots: 3,
        }],
        65536,
    )?;
    let readback = gpu.device().create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16384,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let impulse = vec![0, 0, 0, 0, 160, 0, 0, 0, 0];
    for (kind, strength, size, input, expected) in [
        (
            Smooth,
            100,
            [3, 3],
            impulse.clone(),
            vec![10, 20, 10, 20, 40, 20, 10, 20, 10],
        ),
        (
            Gradient,
            100,
            [3, 3],
            impulse.clone(),
            vec![80, 80, 80, 80, 0, 80, 80, 80, 80],
        ),
        (
            Sharpen,
            100,
            [3, 3],
            impulse.clone(),
            vec![0, 0, 0, 0, 255, 0, 0, 0, 0],
        ),
        (
            Denoise,
            50,
            [3, 3],
            impulse,
            vec![0, 0, 0, 0, 80, 0, 0, 0, 0],
        ),
        (
            Smooth,
            100,
            [3, 2],
            vec![0, 0, 511, 0, 0, 0],
            vec![0, 0, 255, 0, 0, 0],
        ),
        // Independent rank, unclipped response and Sobel saturation
        // fixtures derived in tests/filter.rs, with PS3.3 C.11 input.
        (
            Denoise,
            75,
            [3, 3],
            vec![20, 30, 40, 50, 200, 60, 70, 80, 511],
            vec![20, 30, 40, 50, 95, 60, 70, 80, 255],
        ),
        (
            Sharpen,
            100,
            [3, 3],
            vec![0, 0, 0, 0, 64, 0, 0, 0, 0],
            vec![0, 0, 0, 0, 112, 0, 0, 0, 0],
        ),
        (
            Gradient,
            100,
            [3, 3],
            vec![255, 255, 0, 255, 0, 0, 0, 0, 0],
            vec![128, 255, 128, 255, 255, 128, 128, 128, 0],
        ),
        (Gradient, 75, [1025, 3], vec![80; 3075], vec![20; 3075]),
        (
            Smooth,
            100,
            [3, 2],
            vec![0, 0, 160, 0, 0, 0],
            vec![0, 20, 110, 0, 10, 20],
        ),
    ] {
        let mut frame = pool.begin_frame()?;
        let mut ctx = frame.context();
        let out = kernel.encode(&mut ctx, size, &input, Filter::new(kind, strength)?)?;
        let bytes = u64::try_from(input.len())? * 4;
        ctx.encoder()
            .copy_buffer_to_buffer(out, 0, &readback, 0, bytes);
        let cmds = frame.finish()?;
        let (tx, rx) = mpsc::channel();
        cmds.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        let index = gpu.queue().submit([cmds]);
        gpu.device().poll(wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: Some(Duration::from_secs(10)),
        })?;
        rx.recv_timeout(Duration::from_secs(5))??;
        {
            let data = readback.get_mapped_range(..)?;
            assert_eq!(
                data.get(..usize::try_from(bytes)?),
                Some(
                    expected
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>()
                        .as_slice()
                )
            );
        }
        readback.unmap();
    }
    let mut frame = pool.begin_frame()?;
    let mut ctx = frame.context();

    let filter = Filter::new(Smooth, 100)?;
    assert!(kernel.encode(&mut ctx, [0, 1], &[], filter).is_err());
    ctx.scratch(4)?;
    assert!(kernel.encode(&mut ctx, [1, 1], &[80], filter).is_err());
    Ok(())
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn modality_frequencies_clear_the_reused_bank() -> Result<(), Box<dyn std::error::Error>> {
    let (_, gpu) = opened()?;
    let mut frequencies = ocelli_compute::FrequencyKernel::new(&gpu)?;
    // PS3.3 C.11.1, 2s-8 for stored 1, 2, 3, 3 gives -6,-4,-2,-2.
    // The caller excludes stored 0 padding per C.7.5.1.1.2.
    assert_eq!(
        frequencies.count(&[0, 2, 4, 4], 5),
        Some(vec![1, 0, 1, 0, 2])
    );
    assert!(frequencies.count(&[0, 5], 5).is_none());
    assert_eq!(frequencies.count(&[0, 4], 5), Some(vec![1, 0, 0, 0, 1]));
    assert_eq!(frequencies.count(&[0, 0, 0], 1), Some(vec![3]));
    Ok(())
}

#[test]
#[ignore = "needs a physical adapter that can resolve Tier B"]
fn downlevel_context_refuses_all_shipped_compute_pipelines()
-> Result<(), Box<dyn std::error::Error>> {
    use ocelli_compute::{
        FilterDispatchError, FilterKernel, FrequencyKernel, GrowError, RegionGrow, ResliceError,
        ResliceKernel,
    };
    let start = Instant::now();
    let mut clock = || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let adapter = pollster::block_on(resolve_adapter(TierRequest::Requested(Tier::B), &mut clock))
        .ok_or("F-131 requires an adapter with a resolved Tier B context")?;
    let gpu = pollster::block_on(adapter.open())?;
    assert_eq!(gpu.caps().tier, Tier::B);
    assert!(!gpu.supports_compute());
    let refused = |error: &ComputeError| {
        matches!(
            error,
            ComputeError::Unavailable {
                required: Tier::A,
                resolved: Tier::B
            }
        )
    };
    assert!(matches!(RegionGrow::new(&gpu), Err(GrowError::Compute(error)) if refused(&error)));
    assert!(
        matches!(FilterKernel::new(&gpu), Err(FilterDispatchError::Compute(error)) if refused(&error))
    );
    assert!(matches!(FrequencyKernel::new(&gpu), Err(error) if refused(&error)));
    assert!(
        matches!(ResliceKernel::new(&gpu), Err(ResliceError::Compute(error)) if refused(&error))
    );
    Ok(())
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn reslice_samples_the_level_zero_lattice_across_signed_atlas_cells()
-> Result<(), Box<dyn std::error::Error>> {
    use ocelli_compute::{ResliceKernel, ReslicePlane, ResliceSource};
    use wgpu::{TextureDimension, TextureFormat, TextureUsages};

    let (_, gpu) = opened()?;
    let device = gpu.device();
    let texture = |size, dimension, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            dimension,
            format,
            usage,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
        })
    };
    // The two x bricks are deliberately reversed in the atlas; y uses a
    // second pair of cells. Source is 12i + 28j + 64k - 20.
    let size = wgpu::Extent3d {
        width: 4,
        height: 4,
        depth_or_array_layers: 2,
    };
    let atlas = texture(
        size,
        TextureDimension::D3,
        TextureFormat::R16Sint,
        TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
    );
    let mut data = Vec::new();
    for k in 0_i16..2 {
        for j in 0_i16..4 {
            for x in 0_i16..4 {
                let i = (x + 2) % 4;
                data.push(12 * i + 28 * j + 64 * k - 20);
            }
        }
    }
    gpu.queue().write_texture(
        atlas.as_image_copy(),
        bytemuck::cast_slice(&data),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: Some(4),
        },
        size,
    );
    let size = wgpu::Extent3d {
        width: 7,
        height: 3,
        depth_or_array_layers: 1,
    };
    let usage = TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
    let values = texture(size, TextureDimension::D2, TextureFormat::R32Float, usage);
    let presence = texture(size, TextureDimension::D2, TextureFormat::R8Unorm, usage);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 1536,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut kernel = ResliceKernel::new(&gpu)?;
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let source = ResliceSource {
        atlas: &atlas,
        cells: &[[2, 0, 0, 0], [0, 0, 0, 0], [2, 2, 0, 0], [0, 2, 0, 0]],
        dims: [4, 3, 2],
        edge: 2,
    };
    let plane = ReslicePlane {
        first: [-0.5, 0.0, -0.25],
        across: [0.5, 0.0, 0.25],
        down: [0.0, 1.0, 0.0],
        spans: &[[1, 6]; 3],
        modality: [1.0, 0.0],
    };
    let flat_atlas = texture(
        size,
        TextureDimension::D2,
        TextureFormat::R16Sint,
        TextureUsages::TEXTURE_BINDING,
    );
    let read_only_mask = texture(
        size,
        TextureDimension::D2,
        TextureFormat::R8Unorm,
        TextureUsages::COPY_SRC,
    );
    for (bad_source, bad_mask) in [
        (
            ResliceSource {
                atlas: &flat_atlas,
                ..source
            },
            &presence,
        ),
        (
            ResliceSource {
                cells: &[[u32::MAX, 0, 0, 0]; 4],
                ..source
            },
            &presence,
        ),
        (source, &read_only_mask),
    ] {
        assert!(matches!(
            kernel.encode(
                &mut ComputeCtx::new(&gpu, &mut encoder),
                bad_source,
                plane,
                &values,
                bad_mask
            ),
            Err(ocelli_compute::ResliceError::Layout)
        ));
    }
    kernel.encode(
        &mut ComputeCtx::new(&gpu, &mut encoder),
        source,
        plane,
        &values,
        &presence,
    )?;
    for (texture, offset) in [(&values, 0), (&presence, 768)] {
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            size,
        );
    }
    let commands = encoder.finish();
    let (tx, rx) = mpsc::channel();
    commands.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    let submission = gpu.queue().submit([commands]);
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(Duration::from_secs(10)),
    })?;
    rx.recv_timeout(Duration::from_secs(5))??;
    let mapped = readback.get_mapped_range(..)?;
    for (row, expected) in [
        [0.0_f32, -20.0, 2.0, 24.0, 46.0, 68.0, 0.0],
        [0.0, 8.0, 30.0, 52.0, 74.0, 96.0, 0.0],
        [0.0, 36.0, 58.0, 80.0, 102.0, 124.0, 0.0],
    ]
    .into_iter()
    .enumerate()
    {
        let offset = row * 256;
        assert_eq!(
            mapped.get(offset..offset + 28).ok_or("missing value row")?,
            &expected.map(f32::to_le_bytes).concat()
        );
        assert_eq!(
            mapped
                .get(768 + offset..775 + offset)
                .ok_or("missing mask row")?,
            &[0, 255, 255, 255, 255, 255, 0]
        );
    }
    Ok(())
}
