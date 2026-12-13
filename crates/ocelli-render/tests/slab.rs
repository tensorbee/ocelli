//! F-054. Thick slab pipelines.
//!
//! Composite, MIP, MinIP and average are four slab keys. Volume MIP and
//! stack MIP stay uncompiled. Labelmap edge is not drawn as composite.
//! Tier C returns before the image is read. The GPU rows are `#[ignore]`d.

use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{
    BlendMode, FrameOutcome, Pass, PassKind, PipelineFamily, PipelineKey, PlaneStamp, RenderGraph,
    SegPass, SlabError, SlabPass, SlabTag, StackPass, StoredRoute, Tier, VOI_WGSL, ViewportId,
    VoiParams, fragment_keys_for, present_slab, slab_blend_code, slab_compile_list, slab_module,
};
use ocelli_seg::{LabelColourLut, LabelGrid, LabelStyle, Representation, Rgba8};
use ocelli_volume::{PlaneSample, SlabImage};

fn bad_extent() -> SlabImage {
    SlabImage {
        width: 0,
        height: 0,
        step_mm: 1.0,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 0,
        samples: Vec::new(),
    }
}

fn one_sample(sample: PlaneSample) -> SlabImage {
    SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![sample],
    }
}

#[test]
fn slab_mip_is_not_the_composite_pipeline() {
    for tier in [Tier::A, Tier::B] {
        let list = slab_compile_list(tier);
        let mut seen = Vec::new();
        for (key, code) in list {
            assert_eq!(key.pass, PassKind::Slab);
            assert_eq!(key.tier, tier);
            assert_eq!(slab_blend_code(key.blend), Some(code));
            assert!(RenderGraph::pipeline_compiled(&key));
            assert!(RenderGraph::pipeline_family_compiled(
                &key,
                PipelineFamily::Fragment
            ));
            assert!(!RenderGraph::pipeline_family_compiled(
                &key,
                PipelineFamily::Compute
            ));
            assert!(!seen.contains(&key));
            seen.push(key);
        }
        let codes: Vec<u32> = list.iter().map(|(_, code)| *code).collect();
        assert_eq!(codes, vec![0, 1, 2, 3]);
        let Some(composite_code) = codes.first().copied() else {
            unreachable!("four slab codes");
        };
        let Some(mip_code) = codes.get(1).copied() else {
            unreachable!("four slab codes");
        };
        assert_ne!(composite_code, mip_code);
        let keys = fragment_keys_for(tier);
        assert_eq!(keys.len(), 6);
        assert_eq!(keys[0].pass, PassKind::Stack);
        assert_eq!(keys[1].pass, PassKind::VolumeRaycast);
        assert_eq!(keys[2].pass, PassKind::Slab);
    }
    let volume_mip = PipelineKey {
        pass: PassKind::VolumeRaycast,
        blend: BlendMode::Mip,
        tier: Tier::A,
    };
    let stack_mip = PipelineKey {
        pass: PassKind::Stack,
        blend: BlendMode::Mip,
        tier: Tier::A,
    };
    assert!(!RenderGraph::pipeline_compiled(&volume_mip));
    assert!(!RenderGraph::pipeline_compiled(&stack_mip));
    assert!(RenderGraph::pipeline_compiled(&PipelineKey {
        pass: PassKind::VolumeRaycast,
        blend: BlendMode::Composite,
        tier: Tier::A,
    }));
    let module = slab_module();
    let Some(entry) = module.strip_prefix(VOI_WGSL) else {
        unreachable!("the slab module starts with the VOI text");
    };
    assert!(entry.contains("override slab_blend"));
    assert_eq!(entry.matches("lut_chain(").count(), 1);
    assert!(!entry.contains("var<storage"));
    assert!(!entry.contains("@compute"));
    assert_eq!(slab_blend_code(BlendMode::Composite), Some(0));
    assert_eq!(slab_blend_code(BlendMode::Mip), Some(1));
    assert_eq!(slab_blend_code(BlendMode::MinIp), Some(2));
    assert_eq!(slab_blend_code(BlendMode::Average), Some(3));
    assert_eq!(slab_blend_code(BlendMode::LabelmapEdgeProjection), None);
}

#[test]
fn labelmap_edge_is_not_drawn_as_composite() {
    let key = PipelineKey {
        pass: PassKind::Slab,
        blend: BlendMode::LabelmapEdgeProjection,
        tier: Tier::A,
    };
    assert!(!RenderGraph::pipeline_compiled(&key));
    let viewport = ViewportId(4);
    assert_eq!(
        RenderGraph::request_outcome(&key, PipelineFamily::Fragment, viewport),
        FrameOutcome::Unavailable { viewport }
    );
    let mut called = false;
    let image = bad_extent();
    let refused = present_slab(
        Tier::A,
        true,
        BlendMode::LabelmapEdgeProjection,
        &image,
        2048,
        |_| {
            called = true;
            Ok(())
        },
    );
    assert!(matches!(refused, Err(SlabError::BlendUnavailable)));
    assert!(!called);
    let mut called = false;
    let not_a_slab = present_slab(Tier::B, false, BlendMode::Composite, &image, 2048, |_| {
        called = true;
        Ok(())
    });
    assert!(matches!(not_a_slab, Err(SlabError::BlendUnavailable)));
    assert!(!called);
}

#[test]
fn slab_is_unavailable_on_tier_c() {
    let image = bad_extent();
    let mut called = false;
    let refused = present_slab(Tier::Cpu, true, BlendMode::Composite, &image, 2048, |_| {
        called = true;
        Ok(())
    });
    assert!(matches!(refused, Err(SlabError::TierCUnavailable)));
    assert!(!called);
    let mut called = false;
    let labelmap_on_cpu = present_slab(
        Tier::Cpu,
        false,
        BlendMode::LabelmapEdgeProjection,
        &image,
        16,
        |_| {
            called = true;
            Ok(())
        },
    );
    assert!(matches!(labelmap_on_cpu, Err(SlabError::TierCUnavailable)));
    assert!(!called);
}

#[test]
fn a_slab_extent_above_the_limit_is_not_truncated() {
    let image = one_sample(PlaneSample::Present(200.0));
    let mut called = false;
    let deep = SlabImage {
        sample_count: 8,
        samples: vec![PlaneSample::Present(1.0); 8],
        ..image.clone()
    };
    let refused = present_slab(Tier::A, true, BlendMode::Mip, &deep, 7, |_| {
        called = true;
        Ok(())
    });
    assert!(matches!(refused, Err(SlabError::ExtentUnavailable)));
    assert!(!called);
    let empty = present_slab(
        Tier::B,
        true,
        BlendMode::Average,
        &bad_extent(),
        256,
        |_| {
            unreachable!("a zero extent is refused before the upload");
        },
    );
    assert!(matches!(empty, Err(SlabError::ExtentUnavailable)));
    let wide = SlabImage {
        width: 257,
        ..image
    };
    let wide = present_slab(Tier::B, true, BlendMode::Composite, &wide, 256, |_| {
        unreachable!("a width above the limit is refused before the upload");
    });
    assert!(matches!(wide, Err(SlabError::ExtentUnavailable)));
}

fn native_clock() -> impl FnMut() -> u64 {
    let start = std::time::Instant::now();
    move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn session() -> Option<(ocelli_render::ResolvedAdapter, ocelli_render::GpuContext)> {
    let mut clock = native_clock();
    let adapter = pollster::block_on(ocelli_render::resolve_adapter(
        ocelli_render::TierRequest::Auto,
        &mut clock,
    ))?;
    let context = pollster::block_on(adapter.open()).ok()?;
    Some((adapter, context))
}

fn exact_chain() -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let voi = VoiTransform::new(
        None,
        &[127.5],
        &[255.0],
        0,
        VoiFunction::LinearExact,
        0.0,
        255.0,
    );
    assert!(modality.is_ok() && voi.is_ok());
    let (Ok(modality), Ok(voi)) = (modality, voi) else {
        unreachable!("asserted immediately above")
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(chain) => chain,
        Err(_) => unreachable!("asserted immediately above"),
    }
}

fn params(chain: &LutChain) -> VoiParams {
    match VoiParams::from_chain(chain) {
        Ok(voi) => voi,
        Err(_) => unreachable!("the fixture chain expresses a uniform"),
    }
}

fn colour_target(
    device: &wgpu::Device,
    width: u32,
) -> (wgpu::TextureView, wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slab shared target"),
        size: wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let stack = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let slab = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (stack, slab, texture)
}

fn float_source(device: &wgpu::Device, queue: &wgpu::Queue, value: f32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slab stack source"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let bytes = [value];
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&bytes),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn dummy_source(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    float_source(device, queue, 0.0)
}

fn read_row(
    context: &ocelli_render::GpuContext,
    target: &wgpu::Texture,
    width: u32,
) -> Vec<[f32; 4]> {
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("slab readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("slab readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(1),
            },
        },
        wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit(std::iter::once(encoder.finish()));
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    let _ = device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    let _ = receiver.recv();
    let Ok(data) = slice.get_mapped_range() else {
        return Vec::new();
    };
    let mut pixels = Vec::new();
    for index in 0..usize::try_from(width).unwrap_or(0) {
        let mut pixel = [f32::NAN, f32::NAN, f32::NAN, f32::NAN];
        for (lane, cell) in pixel.iter_mut().enumerate() {
            let start = index
                .saturating_mul(16)
                .saturating_add(lane.saturating_mul(4));
            let Some(end) = start.checked_add(4) else {
                continue;
            };
            let Some(chunk) = data.get(start..end) else {
                continue;
            };
            let Ok(array) = <[u8; 4]>::try_from(chunk) else {
                continue;
            };
            *cell = f32::from_le_bytes(array);
        }
        pixels.push(pixel);
    }
    pixels
}

fn read_pixel(context: &ocelli_render::GpuContext, target: &wgpu::Texture) -> [f32; 4] {
    read_row(context, target, 1)
        .first()
        .copied()
        .unwrap_or([f32::NAN; 4])
}

/// One pixel of a `read_row` result, or all NaN past the row's end.
fn row_pixel(row: &[[f32; 4]], index: usize) -> [f32; 4] {
    row.get(index).copied().unwrap_or([f32::NAN; 4])
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn one_submit_for_a_slab_and_a_stack() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = exact_chain();
    let voi = params(&chain);
    let (stack_target, _stack_texture) = single_target(context.device());
    let stack_source = float_source(context.device(), context.queue(), 40.0);
    let stack = match graph.register(
        &context,
        stack_target,
        stack_source,
        Pass::Stack(StackPass {
            voi,
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stack viewport fits"),
    };
    let (slab_target, _slab_texture) = single_target(context.device());
    let slab_source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        slab_target,
        slab_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Mip,
            voi,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &one_sample(PlaneSample::Present(200.0)),
                BlendMode::Mip,
                None,
            )
            .is_ok()
    );
    let before = graph.submissions();
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_eq!(graph.submissions(), before + 1);
    assert_ne!(stack, slab);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn an_absent_slab_pixel_is_not_painted_zero() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = exact_chain();
    let voi = params(&chain);
    let (stack_view, slab_view, texture) = colour_target(context.device(), 1);
    let stack_source = float_source(context.device(), context.queue(), 200.0);
    match graph.register(
        &context,
        stack_view,
        stack_source,
        Pass::Stack(StackPass {
            voi,
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(_) => {}
        Err(_) => unreachable!("the stack viewport fits"),
    };
    let slab_source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        slab_view,
        slab_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let first = read_pixel(&context, &texture);
    let expected = 200.0_f32 / 255.0;
    assert_ne!(first[0].to_bits(), 0);
    assert!(
        within_two_ulp(first[0], expected),
        "red {got} is not within 2 ULP of {expected}",
        got = first[0]
    );
    assert_eq!(first[1].to_bits(), first[0].to_bits());
    assert_eq!(first[2].to_bits(), first[0].to_bits());
    assert_eq!(first[3].to_bits(), 1.0_f32.to_bits());
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &one_sample(PlaneSample::Absent),
                BlendMode::Composite,
                None,
            )
            .is_ok()
    );
    // The shared-target rule marks the stack: both viewports encode, the
    // stack redraws beneath the all-absent slab, and the absent pixels keep
    // the stack's grey standing.
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let second = read_pixel(&context, &texture);
    assert_eq!(second[0].to_bits(), first[0].to_bits());
    assert_eq!(second[1].to_bits(), first[1].to_bits());
    assert_eq!(second[2].to_bits(), first[2].to_bits());
    assert_eq!(second[3].to_bits(), first[3].to_bits());
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn slab_blend_readback_follows_one_voi_after_the_stored_reduction() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = exact_chain();
    let voi = params(&chain);
    let (view, texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    // Centre 30, not the maximum. Stored 300 is above the window, so one
    // VOI after the stored mean is 110 and the mean of the three windows
    // is 95. PS3.3 C.11.2.1.3.2. Composite and MIP still disagree.
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 3,
        samples: vec![
            PlaneSample::Present(0.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(300.0),
        ],
    };
    let mut draw = |blend, expected: f32| {
        assert!(
            graph
                .show_slab(&context, &adapter, slab, &image, blend, None)
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let pixel = read_pixel(&context, &texture);
        let gap = (pixel[0] - expected).abs();
        // Composite, MIP, MinIP and the reduce-then-VOI average are separated
        // by more than 0.05. The other average, 95/255, is also that far
        // from 110/255. The f32 window then the divide by 255 moves a colour
        // by far less than 0.0001.
        assert!(
            gap < 1.0e-4,
            "{blend:?} red {got} is not within 0.0001 of {expected}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    };
    draw(BlendMode::Composite, 30.0 / 255.0);
    draw(BlendMode::Mip, 1.0);
    draw(BlendMode::MinIp, 0.0);
    draw(BlendMode::Average, 110.0 / 255.0);
    let averaged = read_pixel(&context, &texture);
    let voi_then_reduce = 95.0_f32 / 255.0;
    assert!(
        (averaged[0] - voi_then_reduce).abs() > 1.0e-2,
        "average red {got} matches a window of each sample",
        got = averaged[0]
    );
}

fn within_two_ulp(got: f32, expected: f32) -> bool {
    if got.to_bits() == expected.to_bits() {
        return true;
    }
    if got.is_sign_negative() != expected.is_sign_negative() {
        return false;
    }
    got.to_bits().abs_diff(expected.to_bits()) <= 2
}

/// A wide private target, one row tall, for the fitted-camera readbacks.
fn row_target(device: &wgpu::Device, width: u32) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slab row target"),
        size: wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (view, texture)
}

/// A chain with the LINEAR window of PS3.3 C.11.2.1.2, not LINEAR_EXACT.
fn linear_chain(slope: f32, intercept: f32, center: f32, width: f32) -> LutChain {
    let modality = ModalityTransform::new(None, Some(slope), Some(intercept));
    let voi = VoiTransform::new(
        None,
        &[center],
        &[width],
        0,
        VoiFunction::Linear,
        0.0,
        255.0,
    );
    assert!(modality.is_ok() && voi.is_ok());
    let (Ok(modality), Ok(voi)) = (modality, voi) else {
        unreachable!("asserted immediately above")
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(chain) => chain,
        Err(_) => unreachable!("asserted immediately above"),
    }
}

/// The fitted camera for a 2 by 1 texel slab row in a 4 by 1 css cell.
///
/// The fit rule is the plane's own: the row draws at its own spacing,
/// letterboxed into the cell. The row is 2 texels at 1 mm, so its bounds are
/// 2 by 1 mm. The cell is 4 by 1 css px, so the fit scale is min(4 / 2, 1 / 1)
/// = 1 css px per mm and the drawn row spans css x 1 to 3, centred on the
/// cell centre 2.0. Inverting canvas = translate + scale * spacing * (image -
/// centre) with translate (2.0, 0.5) gives image_x = css_x - 1 and image_y =
/// css_y, so the column-major matrix is the identity with x translation -1.
/// At dpr 1 the device fragment x centres 0.5, 1.5, 2.5 and 3.5 map to image
/// x -0.5, 0.5, 1.5 and 2.5: pixel 0 is rejected negative, pixels 1 and 2
/// select texels 0 and 1, and pixel 3 is outside the 2 texel row. Without the
/// camera multiply the fragment coordinate is used unchanged, and pixels 0
/// and 2 swap between drawn and discarded, which is the red this fixture
/// holds.
fn fitted_camera() -> [f32; 16] {
    let mut camera = [0.0_f32; 16];
    camera[0] = 1.0;
    camera[5] = 1.0;
    camera[10] = 1.0;
    camera[12] = -1.0;
    camera[15] = 1.0;
    camera
}

/// The fitted camera panned one css pixel to the right.
///
/// The fit rule is the plane's own, as for `fitted_camera`: the row is
/// 2 texels at 1 mm in a 4 by 1 css cell, so the scale stays 1 css px per mm
/// and the draw spans css x 2 to 4 when the translate moves to (3.0, 0.5).
/// Inverting canvas = translate + scale * spacing * (image - centre) gives
/// image_x = css_x - 2, so the column-major matrix is the identity with x
/// translation -2. At dpr 1 the device fragment x centres 0.5, 1.5, 2.5 and
/// 3.5 map to image x -1.5, -0.5, 0.5 and 1.5: pixels 0 and 1 are rejected
/// negative, pixel 2 selects texel 0 and pixel 3 selects texel 1. The drawn
/// footprint moves from pixels 1 and 2 to pixels 2 and 3, so pixel 1 is a
/// pixel the previous frame drew and this frame does not.
fn panned_camera() -> [f32; 16] {
    let mut camera = fitted_camera();
    camera[12] = -2.0;
    camera
}

/// **AC3, the positive slope reduction through the fitted camera.**
///
/// Texel 0 holds the stored column 0, 30 and 300 with slope 1 and intercept
/// 0, so the staged modality values are the stored values. The window is
/// LINEAR centre 150 width 400, output 0 to 255, which PS3.3 C.11.2.1.2.1
/// computes with c' = c - 0.5 = 149.5 and w' = w - 1 = 399 as
/// ((x - 149.5) / 399 + 0.5) * 255. Composite takes the centre sample 30 and
/// draws 51.1278. MIP takes the column maximum 300 and draws 223.6842. MinIP
/// takes the column minimum 0 and draws 31.9549. The average of 0, 30 and
/// 300 is 110 and draws 102.2556. Normalized over 255 the expected reds are
/// 0.2005013, 0.8771930, 0.1253133 and 0.4010025, asserted within 0.0001,
/// the file's existing tolerance for this shape, because the f32 window then
/// the divide by 255 moves a colour by far less than that.
///
/// Texel 1 holds a different column, 30, 30 and 30, so a mirrored texel
/// index cannot pass while the discard pattern holds. Every reduction of 30,
/// 30 and 30 is 30, and PS3.3 C.11.2.1.2.1 computes
/// ((30 - 149.5) / 399 + 0.5) * 255 = 51.1278 for it under all four blends,
/// normalized 0.2005013. Pixel 1 selects texel 0 and asserts the AC values,
/// pixel 2 selects texel 1 and asserts that constant.
///
/// This fixture rejects a slab drawn without the camera. The window-then-
/// average and integer-mean rejections live in the neighbouring rows:
/// `slab_blend_readback_follows_one_voi_after_the_stored_reduction` rejects
/// a window of each sample, and AC10,
/// `the_slab_average_reduces_pre_applied_modality_values`, rejects a
/// non-integral mean.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_fitted_camera_carries_the_positive_slope_reduction() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = linear_chain(1.0, 0.0, 150.0, 400.0);
    let (view, texture) = row_target(context.device(), 4);
    let slab = match graph.register(
        &context,
        view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi: params(&chain),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    // Texel 0 holds AC3's stored column and texel 1 holds a different
    // column, 30, 30 and 30, so the readback can tell which texel a drawn
    // pixel selected.
    let image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 3,
        samples: vec![
            PlaneSample::Present(0.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(300.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(30.0),
        ],
    };
    assert!(graph.set_view(&context, slab, fitted_camera(), 1.0).is_ok());
    let expected = [
        (BlendMode::Composite, 0.200_501_25_f32),
        (BlendMode::Mip, 0.877_193_f32),
        (BlendMode::MinIp, 0.125_313_28_f32),
        (BlendMode::Average, 0.401_002_5_f32),
    ];
    // Every reduction of the constant column 30, 30 and 30 is 30, which
    // draws 51.1278, normalized 0.2005013, under all four blends.
    let constant = 0.200_501_25_f32;
    for (blend, wanted) in expected {
        assert!(
            graph
                .show_slab(&context, &adapter, slab, &image, blend, None)
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let row = read_row(&context, &texture, 4);
        // Pixel 0 maps to image x -0.5 and pixel 3 to image x 2.5, both
        // outside the row, so both keep the untouched target's zero.
        for discarded in [0, 3] {
            let pixel = row_pixel(&row, discarded);
            assert_eq!(
                pixel[0].to_bits(),
                0,
                "pixel {discarded} drew under {blend:?}"
            );
            assert_eq!(pixel[1].to_bits(), 0);
            assert_eq!(pixel[2].to_bits(), 0);
        }
        // Pixel 1 selects texel 0, the AC column.
        let pixel = row_pixel(&row, 1);
        let gap = (pixel[0] - wanted).abs();
        assert!(
            gap < 1.0e-4,
            "{blend:?} red {got} is not within 0.0001 of {wanted}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
        // Pixel 2 selects texel 1, the constant column.
        let pixel = row_pixel(&row, 2);
        let gap = (pixel[0] - constant).abs();
        assert!(
            gap < 1.0e-4,
            "{blend:?} red {got} is not within 0.0001 of {constant}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    }
}

/// **AC4, the negative slope swap through the fitted camera.**
///
/// Texel 0 holds the stored column 0, 30 and 300 of raw samples. The pass's
/// rescale is slope -1 and intercept 1000, so the graph's CPU stage 1 stages
/// the modality column 1000, 970 and 700 (PS3.3 C.11.1, m * SV + b applied
/// as multiply then add). The window is LINEAR centre 860 width 400, which
/// PS3.3 C.11.2.1.2.1 computes with c' = 859.5 and w' = 399 as
/// ((x - 859.5) / 399 + 0.5) * 255. Composite takes the centre modality
/// sample 970 and draws 198.1203. MIP takes the staged maximum 1000 and
/// draws 217.2932. MinIP takes the staged minimum 700 and draws 25.5639. The
/// staged average 890 draws 146.9925. A reduce-then-rescale implementation
/// would reduce the raw column first, select 300 for MIP, rescale it to 700
/// and draw 25.5639, which the MIP row rejects explicitly below. Normalized
/// over 255 the expected reds are 0.7769424, 0.8521303, 0.1002506 and
/// 0.5764411, asserted within the file's 0.0001 tolerance.
///
/// Texel 1 holds a different raw column, 30, 30 and 30, so a mirrored texel
/// index cannot pass while the discard pattern holds. Stage 1 maps each raw
/// sample to -1 * 30 + 1000 = 970 (PS3.3 C.11.1), so every reduction of the
/// staged column 970, 970 and 970 is 970, and PS3.3 C.11.2.1.2.1 computes
/// ((970 - 859.5) / 399 + 0.5) * 255 = 198.1203 for it under all four
/// blends, normalized 0.7769424. Pixel 1 selects texel 0 and asserts the AC
/// values, pixel 2 selects texel 1 and asserts that constant.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_fitted_camera_carries_the_negative_slope_swap() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = linear_chain(-1.0, 1000.0, 860.0, 400.0);
    let (view, texture) = row_target(context.device(), 4);
    let slab = match graph.register(
        &context,
        view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi: params(&chain),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    // Texel 0 holds AC4's stored raw column and texel 1 holds a different
    // raw column, 30, 30 and 30, so the readback can tell which texel a
    // drawn pixel selected.
    let image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 3,
        samples: vec![
            PlaneSample::Present(0.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(300.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(30.0),
        ],
    };
    assert!(graph.set_view(&context, slab, fitted_camera(), 1.0).is_ok());
    let expected = [
        (BlendMode::Composite, 0.776_942_4_f32),
        (BlendMode::Mip, 0.852_130_33_f32),
        (BlendMode::MinIp, 0.100_250_63_f32),
        (BlendMode::Average, 0.576_441_1_f32),
    ];
    // Every reduction of the staged constant column 970, 970 and 970 is
    // 970, which draws 198.1203, normalized 0.7769424, under all four
    // blends.
    let constant = 0.776_942_4_f32;
    for (blend, wanted) in expected {
        assert!(
            graph
                .show_slab(&context, &adapter, slab, &image, blend, None)
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let row = read_row(&context, &texture, 4);
        for discarded in [0, 3] {
            let pixel = row_pixel(&row, discarded);
            assert_eq!(
                pixel[0].to_bits(),
                0,
                "pixel {discarded} drew under {blend:?}"
            );
            assert_eq!(pixel[1].to_bits(), 0);
            assert_eq!(pixel[2].to_bits(), 0);
        }
        // Pixel 1 selects texel 0, the AC column.
        let pixel = row_pixel(&row, 1);
        let gap = (pixel[0] - wanted).abs();
        assert!(
            gap < 1.0e-4,
            "{blend:?} red {got} is not within 0.0001 of {wanted}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
        // The reduce-then-rescale MIP draws 25.5639, more than 0.75 away
        // from the staged MIP's 217.2932 over 255.
        if matches!(blend, BlendMode::Mip) {
            let wrong = 0.100_250_63_f32;
            assert!(
                (pixel[0] - wrong).abs() > 1.0e-2,
                "MIP red {got} matches a reduce-then-rescale draw",
                got = pixel[0]
            );
        }
        // Pixel 2 selects texel 1, the constant column.
        let pixel = row_pixel(&row, 2);
        let gap = (pixel[0] - constant).abs();
        assert!(
            gap < 1.0e-4,
            "{blend:?} red {got} is not within 0.0001 of {constant}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    }
}

/// **A slab row on an unbound target clears before it draws.**
///
/// The lead ruling after the slice 2a review pass 1: a slab whose camera
/// pans on a target nothing else renders into must not load, or the pixels
/// its footprint left hold the previous frame's grey. The row draws with
/// `fitted_camera`, whose footprint is pixels 1 and 2, then pans one css
/// pixel with `panned_camera`, whose footprint is pixels 2 and 3, and reads
/// pixel 1 back. The load op for an unbound, ungrouped, unstale target is
/// `frame_load_op`'s own fallthrough, so the row dies if that fallthrough
/// loads again.
///
/// The stored column is 0, 30 and 300 in both texels with slope 1 and
/// intercept 0, and the window is LINEAR centre 150 width 400, so composite
/// takes the centre sample 30 and PS3.3 C.11.2.1.2.1 computes with
/// c' = 149.5 and w' = 399 as ((30 - 149.5) / 399 + 0.5) * 255 = 51.1278,
/// which normalized over 255 is 0.2005013, asserted within the file's
/// 0.0001 tolerance. The clear colour is `wgpu::Color::BLACK`, which
/// wgpu-types 30.0.1 defines as rgb 0 with alpha 1, so the uncovered pixel
/// is asserted bit-equal to zero on red, green and blue and bit-equal to
/// 1.0 on alpha. A stale grey would read 0.2005013 on red instead.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_panned_slab_on_an_unbound_target_reads_the_clear_colour() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = linear_chain(1.0, 0.0, 150.0, 400.0);
    let (view, texture) = row_target(context.device(), 4);
    let slab = match graph.register(
        &context,
        view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi: params(&chain),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 3,
        samples: vec![
            PlaneSample::Present(0.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(300.0),
            PlaneSample::Present(0.0),
            PlaneSample::Present(30.0),
            PlaneSample::Present(300.0),
        ],
    };
    assert!(graph.set_view(&context, slab, fitted_camera(), 1.0).is_ok());
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Composite, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let wanted = 0.200_501_25_f32;
    let row = read_row(&context, &texture, 4);
    for drawn in [1, 2] {
        let pixel = row_pixel(&row, drawn);
        let gap = (pixel[0] - wanted).abs();
        assert!(
            gap < 1.0e-4,
            "first draw red {got} is not within 0.0001 of {wanted}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    }
    for untouched in [0, 3] {
        let pixel = row_pixel(&row, untouched);
        assert_eq!(
            pixel[0].to_bits(),
            0,
            "pixel {untouched} drew in the first frame"
        );
    }
    assert!(graph.set_view(&context, slab, panned_camera(), 1.0).is_ok());
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Composite, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let row = read_row(&context, &texture, 4);
    // Pixel 1 left the footprint when the camera panned. The pass cleared
    // its target before it drew, so the pixel reads the clear colour and
    // not the grey the first frame left there.
    let uncovered = row_pixel(&row, 1);
    assert_eq!(
        uncovered[0].to_bits(),
        0,
        "the uncovered pixel kept a stale draw"
    );
    assert_eq!(uncovered[1].to_bits(), 0);
    assert_eq!(uncovered[2].to_bits(), 0);
    assert_eq!(uncovered[3].to_bits(), 1.0_f32.to_bits());
    for drawn in [2, 3] {
        let pixel = row_pixel(&row, drawn);
        let gap = (pixel[0] - wanted).abs();
        assert!(
            gap < 1.0e-4,
            "panned red {got} is not within 0.0001 of {wanted}",
            got = pixel[0]
        );
        assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    }
    let untouched = row_pixel(&row, 0);
    assert_eq!(untouched[0].to_bits(), 0, "pixel 0 drew after the pan");
}

fn single_target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slab private target"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (view, texture)
}

/// The pair-A staged values under AC8's window: LINEAR_EXACT centre
/// `0x44E7C333` width `0x3C23D70A` output 0 to 255.
const AC8_WINDOW: (u32, u32) = (0x44E7_C333, 0x3C23_D70A);

/// The F-227 rescale pairs, pinned as bits.
const SLOPE_A: u32 = 0x3571_C0F8;
const INTERCEPT_A: u32 = 0x44E7_C2FC;
const SLOPE_B: u32 = 0x3D47_EF8C;
const INTERCEPT_B: u32 = 0xC52D_91AC;

fn from_bits(bits: u32) -> f32 {
    f32::from_bits(bits)
}

fn pair_chain(slope: u32, intercept: u32, center: u32, width: u32) -> LutChain {
    let modality = ModalityTransform::new(None, Some(from_bits(slope)), Some(from_bits(intercept)));
    let voi = VoiTransform::new(
        None,
        &[from_bits(center)],
        &[from_bits(width)],
        0,
        VoiFunction::LinearExact,
        0.0,
        255.0,
    );
    assert!(modality.is_ok() && voi.is_ok());
    let (Ok(modality), Ok(voi)) = (modality, voi) else {
        unreachable!("asserted immediately above")
    };
    let built = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(chain) => chain,
        Err(_) => unreachable!("asserted immediately above"),
    }
}

/// **AC10, the slab average on a pre-applied viewport, pinned.**
///
/// A 1x1x2 `SlabImage` with samples 2371.5 and 2372.5 stages as
/// `0x44E7C30D` and `0x44E7C30E`, the graph's CPU stage 1 with the pass's
/// pair A. The shader mean of those two, summed in its own order as
/// `(0 + a1 + a2) / 2`, is `0x44E7C30E` exactly, the ties-to-even
/// neighbour. Under AC8's window the display is the f32 `0x41453A00`
/// (12.32666015625), hand-computed from the pinned bits: staged minus
/// centre is -0.004638671875 and -0.0045166015625, both below the centre,
/// over the pinned width plus one half, times 255. The readback red
/// channel is the display normalized over 255, asserted within 2 ULP the
/// way the normalization rows above assert. Staging raw samples would draw
/// the mean of raw, 2372.0, and 255. Leaving the uniform's real rescale
/// live with a multiplying flag-0 branch would draw 0.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_slab_average_reduces_pre_applied_modality_values() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let chain = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let voi = params(&chain);
    let (view, texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let pixel = read_pixel(&context, &texture);
    let expected_red = 0.048_339_844_f32;
    assert!(
        within_two_ulp(pixel[0], expected_red),
        "red {got} is not within 2 ULP of {expected_red}",
        got = pixel[0]
    );
    assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
}

/// **AC18, the stale slab recovers, pinned.**
///
/// The first fixture stages pair A, marks it stale with pair B's chain, and
/// reads the clear colour, because the slab pass's load op is overridden to
/// a clear for a stale viewport. A second `show_slab` of the same image
/// re-stages, because the stamp now carries the staged pair, and the
/// pair-B mean `0xC5265524` draws 130.61279296875, the red channel f32
/// `0x3F032000`. The second fixture runs pair A, `set_voi` B, `set_voi` A
/// with AC8's window, then `show_slab` of the same image, and reads the
/// pair-A mean `0x44E7C30E`, so a stale state that survived a return to the
/// staged pair would fail.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_stale_slab_clears_and_recovers_on_a_restage() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let pixel = read_pixel(&context, &texture);
    let expected_red = 0.048_339_844_f32;
    assert!(
        within_two_ulp(pixel[0], expected_red),
        "the pair-A mean did not draw: {got} against {expected_red}",
        got = pixel[0]
    );

    // Pair B's chain: rescale `0x3D47EF8C` / `0xC52D91AC`, window centre
    // `0xC5265588` width 2.0. The staged pair differs, so the slab is stale
    // and the next frame is a clear-only pass.
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, slab, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let cleared = read_pixel(&context, &texture);
    assert_eq!(cleared[0].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[1].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[2].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[3].to_bits(), 1.0_f32.to_bits());

    // The same image re-stages, because the stamp carries the staged pair.
    // The pair-B staged values are `0xC5265588` and `0xC52654C0`, whose
    // shader-order mean is `0xC5265524` (-2661.3212890625), displayed
    // 130.61279296875 under pair B's window, the red channel 0x3F032000.
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let recovered = read_pixel(&context, &texture);
    let expected_b = 0.512_207_03_f32;
    assert!(
        within_two_ulp(recovered[0], expected_b),
        "the re-staged mean did not draw the pinned red 0.51220703125: {got} against {expected_b}",
        got = recovered[0]
    );
}

/// **AC18's second fixture: a return to the staged pair is not stale.**
///
/// Pair A stages, `set_voi` B marks the derived stale state, `set_voi` back
/// to pair A clears it with no re-stage, and `show_slab` of the same image
/// early-returns while marking data dirty, so the frame draws the pair-A
/// staged mean `0x44E7C30E` under AC8's window again.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_return_to_the_staged_pair_is_not_stale() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, slab, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let cleared = read_pixel(&context, &texture);
    assert_eq!(cleared[0].to_bits(), 0.0_f32.to_bits());
    // Back to pair A: the staged pair matches again, so the state is not
    // stale, and the next show_slab re-draws the pair-A mean.
    let back = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    assert!(graph.set_voi(&context, slab, &back).is_ok());
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let pixel = read_pixel(&context, &texture);
    let expected_red = 0.048_339_844_f32;
    assert!(
        within_two_ulp(pixel[0], expected_red),
        "a stale state survived the return to the staged pair: {got} against {expected_red}",
        got = pixel[0]
    );
}

/// **The lead amendment's shared-target fixture: a stale slab never wipes a
/// base layer in the same target.**
///
/// A stack and a slab are registered on two views of one texture, the
/// compositing shape `an_absent_slab_pixel_is_not_painted_zero` pins. The
/// slab stages pair A over the stack and draws first. `set_voi` with pair B
/// makes the slab stale, and the next frame's slab pass must load and draw
/// nothing while the stack redraws beneath it: the readback is the stack's
/// 200.0 display, not the clear colour and not the old slab values. A stale
/// slab pass that clears instead wipes the stack's pixels, which is the
/// defect this fixture is red against. A second `show_slab` of the same
/// image re-stages with pair B and recovers on the shared target too.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_stale_slab_leaves_the_base_layer_in_the_shared_target_intact() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (stack_view, slab_view, texture) = colour_target(context.device(), 1);
    let stack_source = float_source(context.device(), context.queue(), 200.0);
    match graph.register(
        &context,
        stack_view,
        stack_source,
        Pass::Stack(StackPass {
            voi: params(&exact_chain()),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(_) => {}
        Err(_) => unreachable!("the stack viewport fits"),
    };
    let slab_source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        slab_view,
        slab_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    // The slab drew over the stack: the pair-A staged mean, 12.32666015625
    // under AC8's window, normalized over 255.
    let composited = read_pixel(&context, &texture);
    let staged_mean = 0.048_339_844_f32;
    assert!(
        within_two_ulp(composited[0], staged_mean),
        "the slab did not draw over the stack: {got} against {staged_mean}",
        got = composited[0]
    );

    // Pair B makes the slab stale. The stack is marked dirty, redraws
    // beneath the load-and-no-draw slab pass, and its pixel survives.
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, slab, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let base = read_pixel(&context, &texture);
    let stack_display = 200.0_f32 / 255.0;
    assert!(
        within_two_ulp(base[0], stack_display),
        "the stale slab wiped the shared target: {got} against the stack's {stack_display}",
        got = base[0]
    );
    assert_eq!(base[1].to_bits(), base[0].to_bits());
    assert_eq!(base[2].to_bits(), base[0].to_bits());
    assert_eq!(base[3].to_bits(), 1.0_f32.to_bits());

    // The same image re-stages with pair B, whose mean is `0xC5265524`,
    // displayed 130.61279296875, the red channel 0x3F032000. The shared-
    // target rule marks the stack, so both viewports encode and the slab
    // redraws over the stack's fresh grey.
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let recovered = read_pixel(&context, &texture);
    let recovered_mean = 0.512_207_03_f32;
    assert!(
        within_two_ulp(recovered[0], recovered_mean),
        "the re-staged slab did not draw over the base: {got} against {recovered_mean}",
        got = recovered[0]
    );
}

/// **The pass 2 amendment's first fixture: a stale stack clears for a fresh
/// slab on the shared target.**
///
/// A stack and a slab are registered on two views of one 2x1 texture. The
/// stack stages pair A's modality values `0x44E7C30D` and `0x44E7C30E`
/// (PS3.3 C.11.1, m*SV + b applied as multiply then add) and draws
/// 0.0361328125 and 0.04833984375, the encodes of 9.2138671875 and
/// 12.32666015625 under LINEAR_EXACT centre `0x44E7C333` width
/// `0x3C23D70A` (PS3.3 C.11.2.1.3.2). The slab stages `0x44E7C30D` at
/// pixel 0 and is absent at pixel 1, so the first frame reads 0.0361328125
/// over the slab and 0.04833984375 over the bare stack. `set_voi` with
/// pair B makes the stack stale. The shared-target rule marks the slab
/// dirty: the stack's pass is the first encoded into the target that
/// frame, so it clears and draws nothing, and the fresh slab loads and
/// redraws pixel 0. The readback is 0.0361328125 and the clear colour, not
/// the old frame's 0.04833984375 stack pixel, which is what a stale pass
/// that loads leaves behind.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_stale_stack_clears_for_a_fresh_slab_on_the_shared_target() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (stack_view, slab_view, texture) = colour_target(context.device(), 2);
    let stack = match graph.register_stored(
        &context,
        &adapter,
        stack_view,
        2,
        1,
        Pass::Stack(StackPass {
            voi: params(&pair_a),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stack viewport fits"),
    };
    let slab_source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        slab_view,
        slab_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    assert!(
        graph
            .upload_stored(&context, &adapter, stack, 2, 1, &[2371.5, 2372.5])
            .is_ok()
    );
    let image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Absent],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let composited = read_row(&context, &texture, 2);
    let slab_pixel = row_pixel(&composited, 0);
    let stack_pixel = row_pixel(&composited, 1);
    assert!(
        within_two_ulp(slab_pixel[0], 0.036_132_813_f32),
        "the slab did not draw over the stack: {got}",
        got = slab_pixel[0]
    );
    assert!(
        within_two_ulp(stack_pixel[0], 0.048_339_844_f32),
        "the bare stack pixel is wrong: {got}",
        got = stack_pixel[0]
    );

    // Pair B makes the stack stale. The slab is marked dirty, the stack's
    // pass is the first into the target and clears, and the fresh slab
    // redraws pixel 0 over the clear.
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, stack, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let recomposited = read_row(&context, &texture, 2);
    let fresh_slab = row_pixel(&recomposited, 0);
    let cleared = row_pixel(&recomposited, 1);
    assert!(
        within_two_ulp(fresh_slab[0], 0.036_132_813_f32),
        "the fresh slab did not redraw: {got}",
        got = fresh_slab[0]
    );
    assert!(
        within_two_ulp(cleared[0], 0.0_f32),
        "the stale stack left its old frame: {got}",
        got = cleared[0]
    );
    assert_eq!(fresh_slab[3].to_bits(), 1.0_f32.to_bits());
    assert_eq!(cleared[3].to_bits(), 1.0_f32.to_bits());
}

/// **The pass 2 amendment's second fixture: two slabs on one target with
/// no stack, one stale, read only the fresh slab's pixels.**
///
/// Two slabs share one 2x1 texture. The first stages `0x44E7C30D` and
/// `0x44E7C30E`, the second stages `0x44E7C30D` at pixel 0 and is absent
/// at pixel 1, so the first frame reads 0.0361328125 and 0.04833984375.
/// `set_voi` with pair B makes the first slab stale, because its stamp's
/// staged pair A differs from the recorded pair B. The rule marks the
/// second slab dirty, the stale first pass clears the target as the first
/// pass encoded into it, and the fresh slab redraws pixel 0. The readback
/// is 0.0361328125 and the clear colour. A stale pass that loads on a
/// shared target keeps the stale 0.04833984375 composite at pixel 1.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn two_slabs_on_one_target_keep_only_the_fresh_pixels_when_one_is_stale() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (stale_view, fresh_view, texture) = colour_target(context.device(), 2);
    let stale = match graph.register(
        &context,
        stale_view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stale slab viewport fits"),
    };
    let fresh = match graph.register(
        &context,
        fresh_view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the fresh slab viewport fits"),
    };
    let stale_image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    let fresh_image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Absent],
    };
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                stale,
                &stale_image,
                BlendMode::Average,
                None
            )
            .is_ok()
    );
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                fresh,
                &fresh_image,
                BlendMode::Average,
                None
            )
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let composited = read_row(&context, &texture, 2);
    let fresh_over_stale = row_pixel(&composited, 0);
    let stale_pixel = row_pixel(&composited, 1);
    assert!(
        within_two_ulp(fresh_over_stale[0], 0.036_132_813_f32),
        "the fresh slab did not draw over the stale one: {got}",
        got = fresh_over_stale[0]
    );
    assert!(
        within_two_ulp(stale_pixel[0], 0.048_339_844_f32),
        "the stale slab pixel is wrong: {got}",
        got = stale_pixel[0]
    );

    // Pair B makes the first slab stale. The second is marked dirty, the
    // stale first pass clears as the first pass into the target, and only
    // the fresh slab's pixels survive.
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, stale, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let recomposited = read_row(&context, &texture, 2);
    let fresh_only = row_pixel(&recomposited, 0);
    let cleared = row_pixel(&recomposited, 1);
    assert!(
        within_two_ulp(fresh_only[0], 0.036_132_813_f32),
        "the fresh slab did not survive: {got}",
        got = fresh_only[0]
    );
    assert!(
        within_two_ulp(cleared[0], 0.0_f32),
        "the stale composite survived: {got}",
        got = cleared[0]
    );
    assert_eq!(fresh_only[3].to_bits(), 1.0_f32.to_bits());
    assert_eq!(cleared[3].to_bits(), 1.0_f32.to_bits());
}

/// **The per-frame pass reset: a viewport that stops encoding holds nothing
/// open.**
///
/// A SegOverlay at index 0 and a stack at index 1 are registered on two
/// views of one texture. `show_labelmap` stages the overlay's presenter
/// bytes, so both viewports encode the first frame and the outcome counts
/// two passes: the overlay draws its one labelled texel, the fill colour
/// `[10, 20, 30, 128]` from the one-entry table, and the stack's pass, a
/// Stack pass with no stale viewport on the target, then clears and draws
/// its source 200.0 under its own LINEAR_EXACT window, centre 127.5 and
/// width 255, output 0 to 255 (PS3.3 C.11.2.1.3.2), ((200 - 127.5) / 255 +
/// 0.5) * 255 = 200.0, the grey 200/255. The readback is that grey.
///
/// `set_representation(overlay, Contour)` drops the overlay's labelmap
/// binding, so the overlay is dirty and cannot encode the second frame,
/// and `set_voi(stack, pair B)` marks the stack's pre-applied content
/// stale. The stack's pass is now the first encoded into the target this
/// frame, so it clears and draws nothing: the readback is the clear
/// colour, `0.0, 0.0, 0.0, 1.0` on the `Rgba32Float` target. A missing
/// per-frame pass reset would let the overlay's first-frame flag survive,
/// turn the stack's clear into a load, and leave the first-frame grey.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_stale_stack_clears_after_an_overlay_stops_encoding_on_the_shared_target() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (overlay_view, stack_view, texture) = colour_target(context.device(), 1);
    let overlay = match graph.register(
        &context,
        overlay_view,
        dummy_source(context.device(), context.queue()),
        Pass::SegOverlay(SegPass {
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the overlay viewport fits"),
    };
    let stack = match graph.register(
        &context,
        stack_view,
        float_source(context.device(), context.queue(), 200.0),
        Pass::Stack(StackPass {
            voi: params(&exact_chain()),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stack viewport fits"),
    };
    assert_eq!(overlay, ViewportId(0));
    assert_eq!(stack, ViewportId(1));
    let grid = LabelGrid {
        width: 1,
        height: 1,
        indices: vec![1],
    };
    let lut = LabelColourLut::from_segment_one(vec![Rgba8 {
        r: 10,
        g: 20,
        b: 30,
        a: 128,
    }]);
    assert!(
        graph
            .show_labelmap(
                &context,
                overlay,
                &grid,
                &lut,
                LabelStyle {
                    fill: true,
                    outline: false,
                },
            )
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let first = read_pixel(&context, &texture);
    let stack_grey = 200.0_f32 / 255.0;
    assert!(
        within_two_ulp(first[0], stack_grey),
        "the first frame is not the stack's grey: {got} against {stack_grey}",
        got = first[0]
    );
    assert_eq!(first[1].to_bits(), first[0].to_bits());
    assert_eq!(first[2].to_bits(), first[0].to_bits());
    assert_eq!(first[3].to_bits(), 1.0_f32.to_bits());

    // The flip: the overlay loses its binding and the stack goes stale.
    // Only the stack encodes, its pass is the first into the target, and
    // the clear it begins with erases the first frame.
    assert_eq!(
        graph.set_representation(overlay, Representation::Contour),
        Ok(())
    );
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert!(graph.set_voi(&context, stack, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let cleared = read_pixel(&context, &texture);
    assert_eq!(cleared[0].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[1].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[2].to_bits(), 0.0_f32.to_bits());
    assert_eq!(cleared[3].to_bits(), 1.0_f32.to_bits());
}

/// **AC16, a blend change and a window change on a slab row stage nothing.**
///
/// `slab_stagings` counts successful stagings. The row stages once, then
/// changes the blend through `set_slab_blend` and the window through
/// `set_voi`, and the counter names neither: a control that recomputes or
/// restages on a blend or window change would move it. The window change
/// moves the staged rescale pair, so the next `show_slab` of the same
/// image re-stages and the counter moves to two, which proves the counter
/// was live across both changes. Each change still draws one frame. The
/// two blend frames are read. The frame the window change draws is
/// counted, not read: the window change makes the slab stale, so that
/// frame is a clear-only pass in the clear colour, which
/// `the_stale_slab_clears_and_recovers_on_a_restage` pins with the same
/// pair B, and this row asserts only that the frame submitted.
///
/// The blend change's pixels are hand-computed. Pair A's stage 1 maps the
/// raw samples 2100.0 and 2372.5 to the staged values `0x44E7C30B` and
/// `0x44E7C30E`. AC8's window is LINEAR_EXACT, centre `0x44E7C333` and
/// width `0x3C23D70A` over the output 0 to 255, whose formula PS3.3
/// C.11.2.1.3.2 gives as `((x - c) / w + 0.5) * (ymax - ymin) + ymin`. One
/// ULP at these values' exponent is `2^-13 = 0.0001220703125`. MIP draws
/// the maximum staged value `0x44E7C30E`, whose centre distance is 37 ULP
/// `= 0.0045166015625`, and the f32 division by the pinned width rounds to
/// `-0.45166015625`, so the display is
/// `(-0.45166015625 + 0.5) * 255 = 12.32666015625` and the red channel is
/// `12.32666015625 / 255 = 0.04833984375`. The average the shader reduces
/// first, `(0 + a1 + a2) / 2`, is `0x44E7C30C` exactly, whose centre
/// distance is 39 ULP `= 0.0047607421875`, dividing to the f32
/// `-0.47607421875`, display `6.10107421875`, red `0.02392578125`. The two
/// are distinct, so a regression that marks dirt but leaves the pass blend
/// drawing Average is a red row and not an average labelled MIP.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_blend_or_window_change_on_a_slab_row_stages_nothing() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2100.0), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let average_red = 0.023_925_781_f32;
    let pixel = read_pixel(&context, &texture);
    assert!(
        within_two_ulp(pixel[0], average_red),
        "the average red {got} is not the hand-computed {average_red}",
        got = pixel[0]
    );
    assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());

    assert!(graph.set_slab_blend(slab, BlendMode::Mip).is_ok());
    assert_eq!(graph.slab_stagings(), 1, "a blend change restaged the slab");
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let mip_red = 0.048_339_844_f32;
    let pixel = read_pixel(&context, &texture);
    assert!(
        within_two_ulp(pixel[0], mip_red),
        "the MIP red {got} is not the hand-computed {mip_red}, so the pass drew the old blend",
        got = pixel[0]
    );
    assert_eq!(pixel[3].to_bits(), 1.0_f32.to_bits());
    assert_ne!(
        pixel[0].to_bits(),
        average_red.to_bits(),
        "the MIP frame repeated the average value"
    );

    // Pair B's chain: rescale `0x3D47EF8C` / `0xC52D91AC`, window centre
    // `0xC5265588` width 2.0. The staged pair differs, so the next equal
    // image re-stages.
    let pair_b = pair_chain(SLOPE_B, INTERCEPT_B, 0xC526_5588, 0x4000_0000);
    assert_eq!(graph.set_voi(&context, slab, &pair_b), Ok(()));
    assert_eq!(
        graph.slab_stagings(),
        1,
        "a window change restaged the slab"
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        },
        "a window change on a slab row drew no frame"
    );

    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Mip, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 2);
}

/// **AC17, an equal slab request stages nothing.**
///
/// The lifecycle row's graph half: a second `show_slab` of the same image
/// and blend takes the equal branch, which re-stages nothing, so
/// `slab_stagings` stays at one. A lifecycle that adopted a duplicate
/// texture on the late equal reply would move it.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn an_equal_slab_request_leaves_the_staging_counter_alone() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );

    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(
        graph.slab_stagings(),
        1,
        "an equal slab request re-staged the slab"
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
}

/// The slab identity the graph holds, the pattern F-203's ruling D2 gave
/// `show_ortho` and `held_plane`: `held_slab` answers what the graph
/// staged and never the request a skipped stage left unanswered, and
/// `None` names no slab.
///
/// The thickness is hand-computed from a count the volume path produces.
/// PS3.3 C.7.6.2 gives the step along the slab normal, and
/// `ocelli-volume`'s `included_count` admits samples at `t * step_mm` for
/// `t` in `-S..=S`, which is `2S + 1` samples. Three samples is `S = 1`,
/// the first and last centres sit `2 * 1 * 2.5 mm = 5.0 mm` apart, and
/// that is the span `Volume::slab_thickness_for(plane, 1)` returns. The
/// bits are the literal's. The graph does accept an even count, which the
/// AC16 row stages, but no `S` produces one, so this row pins the identity
/// only on a count the window returns.
///
/// The row also pins the two agreements the review pass 1 found unpinned:
/// the tag follows a same-pixels blend change, and the stamp
/// `set_slab_blend` updates keeps a later equal `show_slab` drawing the
/// blend the tag names. And the lead ruling on equal-pixels requests: a
/// request whose pixels are staged but whose plane differs rewrites the
/// held plane, on the equal branch and on the same-pixels branch, because
/// the pixels on screen are what that request asked for.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_held_slab_names_what_the_graph_staged() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 3,
        samples: vec![
            PlaneSample::Present(2371.5),
            PlaneSample::Present(2372.5),
            PlaneSample::Present(2373.5),
        ],
    };
    assert_eq!(graph.held_slab(slab), None, "an unstaged row holds no slab");

    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    let Some(tag) = graph.held_slab(slab) else {
        unreachable!("a staged slab holds the identity its caller named")
    };
    assert_eq!(tag.plane(), stamp);
    // The samples span 2 * 1 * 2.5 mm = 5.0 mm exactly, so the bits are
    // the literal's.
    assert_eq!(tag.thickness_mm().to_bits(), 5.0_f32.to_bits());
    assert_eq!(tag.blend(), BlendMode::Average);
    assert_eq!(tag.width(), 1);
    assert_eq!(tag.height(), 1);
    assert_eq!(tag.sample_count(), 3);

    // A blend change keeps the held blend in step and the plane standing.
    assert!(graph.set_slab_blend(slab, BlendMode::Mip).is_ok());
    let Some(held) = graph.held_slab(slab) else {
        unreachable!("a held slab survives a blend change")
    };
    assert_eq!(held.blend(), BlendMode::Mip);
    assert_eq!(held.plane(), stamp);

    // An equal request stages nothing and leaves the identity standing.
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Mip, None)
            .is_ok()
    );
    assert_eq!(graph.held_slab(slab).map(SlabTag::plane), Some(stamp));

    // The same pixels offered under Average again take the same-pixels
    // branch, and the tag's blend follows it: a tag left at Mip would name
    // a blend the pass no longer draws.
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1, "a same-pixels change restaged");
    assert_eq!(
        graph.held_slab(slab).map(SlabTag::blend),
        Some(BlendMode::Average),
        "the tag did not follow the same-pixels blend change"
    );

    // The stamp `set_slab_blend` updates is what makes the next request an
    // equal one: with the stamp left at Average, this `show_slab` of the
    // same image under Average would take the equal branch against the
    // stale stamp, draw Average, and leave the tag saying Mip.
    assert!(graph.set_slab_blend(slab, BlendMode::Mip).is_ok());
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &image, BlendMode::Average, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1, "a blend round trip restaged");
    assert_eq!(
        graph.held_slab(slab).map(SlabTag::blend),
        Some(BlendMode::Average),
        "the tag names a blend the pass does not draw"
    );

    // An equal-pixels request that names a different plane rewrites the
    // held plane: the pixels on screen are what that request asked for.
    let stamp_b = PlaneStamp::new(0, 4.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp_b)
            )
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1, "an equal request restaged");
    assert_eq!(
        graph.held_slab(slab).map(SlabTag::plane),
        Some(stamp_b),
        "the equal request kept the earlier plane"
    );

    // The same-pixels branch rewrites the held plane the same way.
    let stamp_c = PlaneStamp::new(0, 6.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Mip,
                Some(stamp_c)
            )
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1, "a same-pixels change restaged");
    let Some(held) = graph.held_slab(slab) else {
        unreachable!("a held slab survives a same-pixels change")
    };
    assert_eq!(
        held.plane(),
        stamp_c,
        "the same-pixels request kept the earlier plane"
    );
    assert_eq!(held.blend(), BlendMode::Mip);

    // A re-stage with no identity answers None: None names no slab.
    let changed = SlabImage {
        samples: vec![
            PlaneSample::Present(2374.5),
            PlaneSample::Present(2375.5),
            PlaneSample::Present(2376.5),
        ],
        ..image
    };
    assert!(
        graph
            .show_slab(&context, &adapter, slab, &changed, BlendMode::Mip, None)
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 2);
    assert_eq!(graph.held_slab(slab), None, "None names no slab");
}

/// **The `set_slab_blend` refusals change nothing.**
///
/// Each row offers `set_slab_blend` one refusal the plan names and asserts
/// the refusal, an unchanged counter, an unchanged identity and a tick
/// that submits nothing, because a refusal that marked dirt or moved a
/// fact would not be a refusal.
///
/// The tier C refusal is reachable natively: `RenderGraph::new` refuses a
/// tier C context, but [`RenderGraph::install_recovered`] sets the graph's
/// tier from `Recovered.caps`, whose fields are public, so a tier A graph
/// whose recovery reports tier C reaches `set_slab_blend`'s own tier C
/// check. The row below pins it. The admission half of the tier C refusal
/// stays covered by `present_slab`'s tier C row above, which pins the same
/// [`SlabError::TierCUnavailable`] the blend change returns.
///
/// **The uncompiled blend.** A staged slab row offered
/// `BlendMode::LabelmapEdgeProjection`, which `slab_blend_code` maps to no
/// pipeline, refuses [`SlabError::BlendUnavailable`] and does not bind
/// composite.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_set_slab_blend_for_an_uncompiled_blend_refuses_and_changes_nothing() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );

    assert!(matches!(
        graph.set_slab_blend(slab, BlendMode::LabelmapEdgeProjection),
        Err(SlabError::BlendUnavailable)
    ));
    assert_eq!(graph.slab_stagings(), 1, "a refusal restaged the slab");
    let Some(held) = graph.held_slab(slab) else {
        unreachable!("a staged slab holds the identity its caller named")
    };
    assert_eq!(held.plane(), stamp, "a refusal moved the held plane");
    assert_eq!(
        held.blend(),
        BlendMode::Average,
        "a refusal moved the held blend"
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Noop,
        "a refusal left dirt behind"
    );
}

/// **The `set_slab_blend` refusals change nothing: a slab row with no
/// binding.** A registered slab row before any `show_slab` holds no slab
/// binding, so there is no blend to change. The row is unencodable for
/// want of that binding, so its tick reports `Unavailable` for the same
/// viewport before the refusal and after it: the refusal neither cleared
/// the retained dirt nor made the row encodable, and it staged nothing and
/// named no slab.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_set_slab_blend_before_a_slab_binding_refuses_and_changes_nothing() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    assert_eq!(graph.held_slab(slab), None);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Unavailable { viewport: slab },
        "a slab row with no binding is unencodable"
    );

    assert!(matches!(
        graph.set_slab_blend(slab, BlendMode::Mip),
        Err(SlabError::BlendUnavailable)
    ));
    assert_eq!(graph.slab_stagings(), 0, "a refusal staged the slab");
    assert_eq!(graph.held_slab(slab), None, "a refusal named a slab");
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Unavailable { viewport: slab },
        "a refusal changed the row's encodability"
    );
}

/// **The `set_slab_blend` refusals change nothing: a stack row.** A stack
/// row is not a slab pass and holds no slab binding, so the refusal names
/// the blend, not the viewport, and the stack draws nothing new.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_set_slab_blend_on_a_stack_row_refuses_and_changes_nothing() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let stack = match graph.register(
        &context,
        view,
        source,
        Pass::Stack(StackPass {
            voi: params(&pair_a),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stack viewport fits"),
    };
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );

    assert!(matches!(
        graph.set_slab_blend(stack, BlendMode::Mip),
        Err(SlabError::BlendUnavailable)
    ));
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Noop,
        "a refusal left dirt behind"
    );
}

/// **The `set_slab_blend` tier C refusal is reachable through a recovery.**
///
/// `RenderGraph::new` refuses a tier C context, but
/// [`RenderGraph::install_recovered`] sets the graph's tier from
/// `Recovered.caps`, whose fields are public, so a tier A graph whose
/// recovery reports tier C reaches `set_slab_blend`'s own tier C check,
/// which no admission row reaches: `present_slab`'s tier C row never calls
/// `set_slab_blend`. The row stages a slab on tier A, installs a recovery
/// whose caps are the context's own with the tier alone rewritten to C,
/// and the blend change refuses [`SlabError::TierCUnavailable`] and moves
/// no staging: a refusal that marked dirt or staged would not be a
/// refusal.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_set_slab_blend_after_a_tier_c_recovery_refuses_and_stages_nothing() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(graph.slab_stagings(), 1);

    let recovered = ocelli_render::Recovered {
        caps: ocelli_render::Caps {
            tier: Tier::Cpu,
            ..*context.caps()
        },
        graph: None,
    };
    graph.install_recovered(&context, &recovered);
    assert!(
        matches!(
            graph.set_slab_blend(slab, BlendMode::Mip),
            Err(SlabError::TierCUnavailable)
        ),
        "a graph whose recovery reported tier C accepted a blend change"
    );
    assert_eq!(graph.slab_stagings(), 1, "a refusal restaged the slab");
}

/// **An unknown viewport id refuses as `show_slab` refuses.** An id this
/// graph never issued is [`SlabError::Upload`] with
/// [`ocelli_render::UploadError::UnknownViewport`], the refusal
/// `show_slab` names for the same id, and not
/// [`SlabError::BlendUnavailable`], whose doc describes a blend question
/// and not a missing viewport. A stale blend change for a released slab
/// row records the cause the worker can act on.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_set_slab_blend_for_an_unknown_viewport_refuses_as_show_slab_does() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );

    // Capacity 1, so id 4242 was never issued.
    assert!(matches!(
        graph.set_slab_blend(ViewportId(4242), BlendMode::Mip),
        Err(SlabError::Upload(
            ocelli_render::UploadError::UnknownViewport
        ))
    ));
    assert_eq!(graph.slab_stagings(), 1, "a refusal restaged the slab");
    let Some(held) = graph.held_slab(slab) else {
        unreachable!("a staged slab holds the identity its caller named")
    };
    assert_eq!(held.plane(), stamp, "a refusal moved the held plane");
    assert_eq!(
        held.blend(),
        BlendMode::Average,
        "a refusal moved the held blend"
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Noop,
        "a refusal left dirt behind"
    );
}

/// **`held_slab` clears when a rebind recreates the slot.** After a device
/// loss the slab bindings are gone, and a tag that survived would report a
/// thickness and a blend for a slab the rebuilt device never staged, while
/// the cell shows the plane fallback a refused re-show prescribes. The
/// rebind is the caller's half of the recovery, and the identity clears
/// with the slot it named.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn held_slab_clears_when_a_rebind_recreates_the_slot() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(graph.held_slab(slab).map(SlabTag::plane), Some(stamp));

    let (rebound_view, _rebound_texture) = single_target(context.device());
    let rebound_source = dummy_source(context.device(), context.queue());
    assert_eq!(
        graph.rebind(&context, slab, rebound_view, rebound_source),
        Ok(())
    );
    assert_eq!(
        graph.held_slab(slab),
        None,
        "a rebind kept the identity of a binding it dropped"
    );
}

/// **`held_slab` clears when `rebind_stored` recreates the slot.** A slab
/// row can be registered with an owned texture through `register_stored`,
/// and its recovery half is `rebind_stored`, not `rebind`: the owned
/// texture was created on the dead device, so the caller recreates it and
/// the slot with it. The recreated slot holds no slab binding, and the
/// identity clears with it: a surviving tag would name a thickness and a
/// blend for a slab the rebuilt slot never staged.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn held_slab_clears_when_a_rebind_stored_recreates_the_slot() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let slab = match graph.register_stored(
        &context,
        &adapter,
        view,
        1,
        1,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stored slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(graph.held_slab(slab).map(SlabTag::plane), Some(stamp));

    let (rebound_view, _rebound_texture) = single_target(context.device());
    assert_eq!(
        graph.rebind_stored(&context, &adapter, slab, rebound_view),
        Ok(())
    );
    assert_eq!(
        graph.held_slab(slab),
        None,
        "a rebind_stored kept the identity of a binding it dropped"
    );
}

/// **`held_slab` clears when a recovery installs.** `install_recovered`
/// drops every per-viewport object the dead device owned, the slab
/// bindings with them, and the identity clears too: slice 3b reads the
/// presented thickness from `held_slab` after the tick, and a surviving
/// tag would name a slab the rebuilt device never staged.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn held_slab_clears_when_a_recovery_installs() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let pair_a = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    let (view, _texture) = single_target(context.device());
    let source = dummy_source(context.device(), context.queue());
    let slab = match graph.register(
        &context,
        view,
        source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: params(&pair_a),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let image = one_sample(PlaneSample::Present(2371.5));
    let stamp = PlaneStamp::new(0, 2.0, 0.0, 0.0);
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab,
                &image,
                BlendMode::Average,
                Some(stamp)
            )
            .is_ok()
    );
    assert_eq!(graph.held_slab(slab).map(SlabTag::plane), Some(stamp));

    let recovered = ocelli_render::Recovered {
        caps: *context.caps(),
        graph: Some(ocelli_render::GraphResources {
            pipelines_restored: 1,
            cache_generation: 2,
        }),
    };
    graph.install_recovered(&context, &recovered);
    assert_eq!(
        graph.held_slab(slab),
        None,
        "a recovery kept the identity of a binding it dropped"
    );
}

/// One `Rgba8Unorm` pixel, the store F-315 rounds.
fn unorm8_pixel(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slab unorm8 target"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (view, texture)
}

fn read_unorm8(context: &ocelli_render::GpuContext, target: &wgpu::Texture) -> [u8; 4] {
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("slab unorm8 readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("slab unorm8 readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(1),
            },
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit(std::iter::once(encoder.finish()));
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    let _ = device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    let _ = receiver.recv();
    let Ok(data) = slice.get_mapped_range() else {
        return [0; 4];
    };
    let mut pixel = [0_u8; 4];
    for (slot, byte) in pixel.iter_mut().zip(data.iter()) {
        *slot = *byte;
    }
    pixel
}

/// **F-315 AC2.** The slab's store of an exact tie is half up.
///
/// HLD section 18.3's LINEAR_EXACT window, centre 40, width 400, output 0
/// to 255, PS3.3 C.11.2.1.3.2: `y = ((x - c) / w + 0.5) * 255`.
///
/// - 40: `(0 / 400 + 0.5) * 255 = 127.5`, an exact tie in `f32`, 128.
///   A zero numerator divides to exactly zero under any WGSL division, so
///   the tie reaches the store on every adapter. A driver that rounds it
///   down stores 127, and half to even also gives 128.
/// - 39: `(-1 / 400 + 0.5) * 255 = 126.8625`, 127.
/// - 41: `(1 / 400 + 0.5) * 255 = 128.1375`, 128.
/// - 140: `(100 / 400 + 0.5) * 255 = 191.25`, 191.
/// - -60: `(-100 / 400 + 0.5) * 255 = 63.75`, 64.
///
/// The other mathematical ties of this window, such as -40 at `76.5`, are
/// not rows. `-80 / 400` is not exact in binary and WGSL division is 2.5
/// ULP, so the display value the window computes lands a few ULP either
/// side of the half and the byte is the window's, not the store's. Only
/// `255 * 0.5` is a tie that every adapter's window arithmetic hits exactly.
/// The shader carries `y` as a display code, and the rule is
/// `floor(y + 0.5)`, the rule of `display_index`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_slab_rounds_an_unorm8_tie_half_up() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let voi = VoiTransform::new(
        None,
        &[40.0],
        &[400.0],
        0,
        VoiFunction::LinearExact,
        0.0,
        255.0,
    );
    let (Ok(modality), Ok(voi)) = (modality, voi) else {
        unreachable!("section 18.3's window is expressible")
    };
    let Ok(chain) = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    ) else {
        unreachable!("section 18.3's chain composes")
    };
    let (view, texture) = unorm8_pixel(context.device());
    let slab = match graph.register(
        &context,
        view,
        dummy_source(context.device(), context.queue()),
        Pass::Slab(SlabPass {
            blend: BlendMode::Composite,
            voi: params(&chain),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the slab viewport fits"),
    };
    let rows: [(f32, u8); 5] = [
        (40.0, 128),
        (39.0, 127),
        (41.0, 128),
        (140.0, 191),
        (-60.0, 64),
    ];
    let mut wrong = Vec::new();
    for (stored, code) in rows {
        assert!(
            graph
                .show_slab(
                    &context,
                    &adapter,
                    slab,
                    &one_sample(PlaneSample::Present(stored)),
                    BlendMode::Composite,
                    None,
                )
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let pixel = read_unorm8(&context, &texture);
        if pixel != [code, code, code, 255] {
            wrong.push((stored, pixel, code));
        }
    }
    assert!(wrong.is_empty(), "(stored, pixel, expected): {wrong:?}");
}
