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

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn registration_refines_in_moving_patient_space() -> Result<(), Box<dyn std::error::Error>> {
    use glam::{DAffine3, DVec3};
    use ocelli_compute::{RegistrationRefinement, RegistrationRequest, RegistrationSource};
    let (adapter, gpu) = opened()?;
    eprintln!(
        "F-130 renderer adapter: {:?}",
        adapter.resolution().evidence.candidate
    );
    let field = |x, y, z| 7.0 * x + 11.0 * y + 13.0 * z + x * y + 2.0 * y * z + 3.0 * z * x;
    // PS3.3 C.7.6.2.1.1. Fixed centers are (20-3j, -10+2i, 30+4k).
    // The seed sends that center to (10+2i, 16+3j, 32+4k) in moving LPS mm.
    // In the moving grid this is (3+i, 3+3j/4, 3+k/2). The fixed field below
    // matches the moving field at (+1/2, -1/2, +1/2) more in moving indices.
    let mut fixed = Vec::new();
    for k in 0_u16..3 {
        for j in 0_u16..3 {
            for i in 0_u16..4 {
                fixed.push(field(
                    3.5 + f32::from(i),
                    2.5 + 0.75 * f32::from(j),
                    3.5 + 0.5 * f32::from(k),
                ));
            }
        }
    }
    let mut moving = Vec::new();
    for k in 0_u16..10 {
        for j in 0_u16..9 {
            for i in 0_u16..8 {
                moving.push(field(f32::from(i), f32::from(j), f32::from(k)));
            }
        }
    }
    assert_eq!(
        fixed.first().map(|v| v.to_bits()),
        Some(160.5_f32.to_bits())
    );
    let fixed_source = RegistrationSource::new(
        &gpu,
        [4, 3, 3],
        DAffine3::from_cols(
            DVec3::new(0., 2., 0.),
            DVec3::new(-3., 0., 0.),
            DVec3::new(0., 0., 4.),
            DVec3::new(20., -10., 30.),
        ),
    )?;
    let moving_source = RegistrationSource::new(
        &gpu,
        [8, 9, 10],
        DAffine3::from_scale_rotation_translation(
            DVec3::new(2., 4., 8.),
            glam::DQuat::IDENTITY,
            DVec3::new(4., 4., 8.),
        ),
    )?;
    gpu.queue()
        .write_buffer(fixed_source.samples(), 0, bytemuck::cast_slice(&fixed));
    gpu.queue()
        .write_buffer(moving_source.samples(), 0, bytemuck::cast_slice(&moving));
    let request = RegistrationRequest {
        fixed: &fixed_source,
        moving: &moving_source,
        fixed_to_moving_patient: DAffine3::from_cols(
            -DVec3::Y,
            DVec3::X,
            DVec3::Z,
            DVec3::new(20., 36., 2.),
        ),
        start: [0; 3],
        end: [3; 3],
        step_mm: [1., 2., 4.],
    };
    let kernel = RegistrationRefinement::new(&gpu)?;
    let prepared = pollster::block_on(kernel.prepare(&gpu, request))?;
    let mut encoder = gpu.device().create_command_encoder(&Default::default());
    prepared.encode(&mut ComputeCtx::new(&gpu, &mut encoder))?;
    let results = registration_read_scores(&gpu, encoder, &[prepared.scores()])?;
    let scores = results.first().ok_or("missing registration score record")?;
    // Rational evaluation of all 27 offsets gives seed 438165/64 and unique
    // best 0. The next best is 765/64, at (+0, +0, +4) mm.
    assert_eq!(scores[13].to_bits(), (438_165_f32 / 64.).to_bits());
    assert_eq!(scores[22].to_bits(), (765_f32 / 64.).to_bits());
    assert_eq!(scores[20].to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        prepared.select(scores)?.map(f64::to_bits),
        [1.0_f64, -2., 4.].map(f64::to_bits)
    );
    Ok(())
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn registration_requests_keep_distinct_parameters() -> Result<(), Box<dyn std::error::Error>> {
    use glam::{DAffine3, DVec3};
    use ocelli_compute::{
        RegistrationError, RegistrationRefinement, RegistrationRequest, RegistrationSource,
    };
    let (_, gpu) = opened()?;
    let (_, other_gpu) = opened()?;
    let upload = |gpu: &GpuContext, samples: &[f32]| -> Result<_, RegistrationError> {
        let source = RegistrationSource::new(gpu, [2; 3], DAffine3::IDENTITY)?;
        gpu.queue()
            .write_buffer(source.samples(), 0, bytemuck::cast_slice(samples));
        Ok(source)
    };
    // PS3.3 C.7.6.2.1.1: each origin is the center of voxel (0,0,0).
    // This two-voxel-per-axis grid spans exactly 0..=1 mm on each axis.
    let source = upload(&gpu, &[42.; 8])?;
    let wrong_device = upload(&other_gpu, &[42.; 8])?;
    let non_finite = upload(&gpu, &[f32::NAN, 42., 42., 42., 42., 42., 42., 42.])?;
    let too_large = upload(&gpu, &[2_f32.powi(80), 42., 42., 42., 42., 42., 42., 42.])?;
    let request = RegistrationRequest {
        fixed: &source,
        moving: &source,
        fixed_to_moving_patient: DAffine3::IDENTITY,
        start: [0; 3],
        end: [2; 3],
        step_mm: [1.; 3],
    };
    let kernel = RegistrationRefinement::new(&gpu)?;
    assert!(matches!(
        RegistrationSource::new(&gpu, [u32::MAX; 3], DAffine3::IDENTITY),
        Err(RegistrationError::Layout)
    ));
    assert!(matches!(
        pollster::block_on(kernel.prepare(
            &gpu,
            RegistrationRequest {
                start: [1; 3],
                end: [1; 3],
                ..request
            }
        )),
        Err(RegistrationError::Layout)
    ));
    assert!(matches!(
        pollster::block_on(kernel.prepare(
            &gpu,
            RegistrationRequest {
                moving: &wrong_device,
                ..request
            }
        )),
        Err(RegistrationError::Compute(ComputeError::DeviceMismatch))
    ));
    assert!(matches!(
        pollster::block_on(kernel.prepare(
            &gpu,
            RegistrationRequest {
                step_mm: [1., 0., 2.],
                ..request
            }
        )),
        Err(RegistrationError::Geometry)
    ));
    let full_grid = pollster::block_on(kernel.prepare(&gpu, request))?;
    let upper_corner = pollster::block_on(kernel.prepare(
        &gpu,
        RegistrationRequest {
            start: [1; 3],
            ..request
        },
    ))?;
    let shifted_outside = pollster::block_on(kernel.prepare(
        &gpu,
        RegistrationRequest {
            end: [1; 3],
            fixed_to_moving_patient: DAffine3::from_translation(-DVec3::X),
            ..request
        },
    ))?;
    let rounded_outside = pollster::block_on(kernel.prepare(
        &gpu,
        RegistrationRequest {
            end: [1; 3],
            fixed_to_moving_patient: DAffine3::from_translation((1. + 2_f64.powi(-26)) * DVec3::X),
            ..request
        },
    ))?;
    let missing_value = pollster::block_on(kernel.prepare(
        &gpu,
        RegistrationRequest {
            end: [1; 3],
            moving: &non_finite,
            ..request
        },
    ))?;
    let out_of_range = pollster::block_on(kernel.prepare(
        &gpu,
        RegistrationRequest {
            end: [1; 3],
            moving: &too_large,
            ..request
        },
    ))?;
    let mut unrelated_encoder = other_gpu
        .device()
        .create_command_encoder(&Default::default());
    assert!(matches!(
        full_grid.encode(&mut ComputeCtx::new(&other_gpu, &mut unrelated_encoder)),
        Err(ComputeError::DeviceMismatch)
    ));
    let mut encoder = gpu.device().create_command_encoder(&Default::default());
    let requests = [
        &full_grid,
        &upper_corner,
        &shifted_outside,
        &rounded_outside,
        &missing_value,
        &out_of_range,
    ];
    {
        let mut ctx = ComputeCtx::new(&gpu, &mut encoder);
        for prepared in requests {
            prepared.encode(&mut ctx)?;
        }
        full_grid.encode(&mut ctx)?;
    }
    let scores =
        registration_read_scores(&gpu, encoder, &requests.map(|prepared| prepared.scores()))?;
    let [full, corner, outside, rounded, missing, overflow] = scores.as_slice() else {
        return Err("expected six registration score records".into());
    };
    assert_eq!(full.iter().filter(|score| score.is_finite()).count(), 1);
    assert_eq!(corner.iter().filter(|score| score.is_finite()).count(), 8);
    assert_eq!(corner[0].to_bits(), 0.0_f32.to_bits());
    assert_eq!(corner[26].to_bits(), f32::INFINITY.to_bits());
    assert_eq!(full_grid.select(full)?.map(f64::to_bits), [0; 3]);
    assert_eq!(upper_corner.select(corner)?.map(f64::to_bits), [0; 3]);
    for (prepared, scores) in [
        (shifted_outside, outside),
        (rounded_outside, rounded),
        (missing_value, missing),
        (out_of_range, overflow),
    ] {
        assert!(scores.iter().any(|score| score.is_finite()));
        assert!(matches!(
            prepared.select(scores),
            Err(RegistrationError::InvalidSeed)
        ));
    }
    Ok(())
}

fn registration_read_scores(
    gpu: &GpuContext,
    mut encoder: wgpu::CommandEncoder,
    outputs: &[&wgpu::Buffer],
) -> Result<Vec<[f32; 27]>, Box<dyn std::error::Error>> {
    let bytes = 108_u64;
    let readback = gpu.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("registration score readback"),
        size: bytes * u64::try_from(outputs.len())?,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for (slot, output) in outputs.iter().enumerate() {
        encoder.copy_buffer_to_buffer(output, 0, &readback, u64::try_from(slot)? * bytes, bytes);
    }
    let commands = encoder.finish();
    let (tx, rx) = mpsc::channel();
    commands.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    let submission = gpu.queue().submit([commands]);
    gpu.device().poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(Duration::from_secs(10)),
    })?;
    rx.recv_timeout(Duration::from_secs(5))??;
    let data = readback.get_mapped_range(..)?;
    let scores = data
        .chunks_exact(usize::try_from(bytes)?)
        .map(|chunk| {
            let mut scores = [0.; 27];
            for (score, encoded) in scores.iter_mut().zip(chunk.chunks_exact(4)) {
                *score = f32::from_le_bytes(encoded.try_into()?);
            }
            Ok(scores)
        })
        .collect::<Result<_, std::array::TryFromSliceError>>()?;
    drop(data);
    readback.unmap();
    Ok(scores)
}

#[test]
#[ignore = "needs a physical Tier A adapter"]
fn volume_tensor_packs_split_float_bricks_in_voxel_order() -> Result<(), Box<dyn std::error::Error>>
{
    use ocelli_compute::{VolumeTensorError, VolumeTensorPacker, VolumeTensorRegion};

    let (_, gpu) = opened()?;
    let device = gpu.device();
    let size = wgpu::Extent3d {
        width: 4,
        height: 2,
        depth_or_array_layers: 2,
    };
    let atlas = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("F-133 test atlas"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    // Atlas x, y and z contribute independently. Logical left and right
    // cells are stored in reverse order. The box takes one voxel from each.
    let samples = [
        -8.5_f32, -7.5, -6.5, -5.5, 1.5, 2.5, 3.5, 4.5, 91.5, 92.5, 93.5, 94.5, 101.5, 102.5,
        103.5, 104.5,
    ];
    gpu.queue().write_texture(
        atlas.as_image_copy(),
        bytemuck::cast_slice(&samples),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16),
            rows_per_image: Some(2),
        },
        size,
    );

    let tensor = |size| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("F-133 test output"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    };
    // Only the logical prefix is bound. The first allocation has a tail
    // whose length would be invalid as a whole storage binding.
    let first = tensor(33);
    let second = tensor(32);
    let mut packer = VolumeTensorPacker::new(&gpu);
    let pack = |packer: &mut VolumeTensorPacker, output, x, atlas_origins| {
        packer.pack(
            &gpu,
            &atlas,
            VolumeTensorRegion {
                origin: [x, 0, 0],
                extent: [2, 2, 2],
                brick_edge: 2,
                atlas_origins,
                rescale: [2.0, -3.0],
            },
            output,
        )
    };
    let first_origin = [2, 0, 0, 0];
    let one = [first_origin];
    let origins = [first_origin, [0, 0, 0, 0]];
    assert_eq!(
        pack(&mut packer, &first, 1, &one),
        Err(VolumeTensorError::Layout)
    );
    assert_eq!(
        pack(&mut packer, &first, 1, &[[2, 0, 0, 0], [4, 0, 0, 0]]),
        Err(VolumeTensorError::Layout)
    );
    pack(&mut packer, &first, 1, &origins)?;
    pack(&mut packer, &second, 0, &one)?;

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("F-133 test readback"),
        size: 64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    copy.copy_buffer_to_buffer(&first, 0, &readback, 0, 32);
    copy.copy_buffer_to_buffer(&second, 0, &readback, 32, 32);
    let commands = copy.finish();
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
    let actual = readback.get_mapped_range(..)?;
    let expected = [
        -14.0_f32, -20.0, 6.0, 0.0, 186.0, 180.0, 206.0, 200.0, -16.0, -14.0, 4.0, 6.0, 184.0,
        186.0, 204.0, 206.0,
    ]
    .map(f32::to_le_bytes)
    .concat();
    assert_eq!(&*actual, expected.as_slice());
    Ok(())
}
