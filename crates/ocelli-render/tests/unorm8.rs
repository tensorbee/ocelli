//! F-315. The 8-bit unorm store rounds a tie half up in the shader.
//!
//! The GPU row is `#[ignore]`d and `bin/ocelli.sh gate gpu` runs it, because
//! deviation D-04 leaves CI without an adapter. On a machine that resolves
//! tier C it says so and returns.
//!
//! Vulkan's float to unorm conversion returns "one of the two" closest codes
//! and only SHOULD round to nearest, and WebGPU calls the choice
//! implementation-defined, so `k + 0.5` codes may store k or k + 1. The
//! operator's rule is `display_index`'s, `floor(x + 0.5)` clamped. This file
//! draws the SHIPPED `UNORM8_WGSL` text, not a copy of it, into an
//! `Rgba8Unorm` target with the pipeline constant on, and asserts the
//! hand-computed codes. With the constant off it measures the driver's own
//! store of the same unit values and prints it, decision D14.
//!
//! The production pipelines are proved separately: fusion in `src/fusion.rs`,
//! the solid surface in `tests/raycast.rs`, and the slab and the volume ray in
//! `tests/slab.rs` and `tests/raycast.rs`.

use ocelli_render::{
    GpuContext, TierRequest, UNORM8_WGSL, resolve_adapter, slab_module, tier_b_fragment_module,
    unorm8_constant, unorm8_target, volume_ray_module,
};

/// Display values under a 0 to 255 output range, and the code each stores
/// half up. The first five are HLD section 18.3's LINEAR_EXACT window at
/// centre 40, width 400, for stored -120, -40, 40, 120 and 200, PS3.3
/// C.11.2.1.3.2: `((x - 40) / 400 + 0.5) * 255`. The last two are stored 39
/// and 41, which are not ties. Every alpha is 0.5, `127.5`, so 128.
const ROWS: [(f32, u8); 7] = [
    (25.5, 26),
    (76.5, 77),
    (127.5, 128),
    (178.5, 179),
    (229.5, 230),
    (126.8625, 127),
    (128.1375, 128),
];

fn native_clock() -> impl FnMut() -> u64 {
    let start = std::time::Instant::now();
    move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn context() -> Option<GpuContext> {
    let mut clock = native_clock();
    let adapter = pollster::block_on(resolve_adapter(TierRequest::Auto, &mut clock))?;
    let opened = pollster::block_on(adapter.open());
    assert!(
        opened.is_ok(),
        "an adapter resolved and no device opened: {opened:?}"
    );
    opened.ok()
}

/// Draw one pixel per row through `unorm8_window` and `unorm8_store` and read
/// the stored bytes back, with `unorm8_target` set to `on`.
fn drawn(context: &GpuContext, on: bool) -> Vec<[u8; 4]> {
    let device = context.device();
    let width = u32::try_from(ROWS.len()).unwrap_or(1);
    let displays = ROWS
        .iter()
        .map(|(display, _)| format!("{display:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "{UNORM8_WGSL}
const DISPLAYS = array<f32, {width}>({displays});

@vertex
fn vs_main(@builtin(vertex_index) index : u32) -> @builtin(position) vec4<f32> {{
    let u = f32((index << 1u) & 2u);
    let v = f32(index & 2u);
    return vec4<f32>(u * 2.0 - 1.0, v * 2.0 - 1.0, 0.0, 1.0);
}}

@fragment
fn fs_main(@builtin(position) at : vec4<f32>) -> @location(0) vec4<f32> {{
    let value = unorm8_window(DISPLAYS[u32(at.x)], 0.0, 255.0);
    return unorm8_store(vec3<f32>(value), 0.5);
}}
"
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ocelli unorm8 store"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let constants = [("unorm8_target", if on { 1.0 } else { 0.0 })];
    let stage = wgpu::PipelineCompilationOptions {
        constants: &constants,
        zero_initialize_workgroup_memory: true,
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ocelli unorm8 store"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: stage.clone(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: stage,
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli unorm8 store"),
        size: wgpu::Extent3d {
            width,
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
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ocelli unorm8 readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("ocelli unorm8 store"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ocelli unorm8 store"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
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
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let polled = device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    assert!(polled.is_ok(), "the device would not complete the work");
    let mapped = slice.get_mapped_range();
    assert!(mapped.is_ok(), "the readback buffer did not map");
    let Ok(data) = mapped else { return Vec::new() };
    data.chunks_exact(4)
        .take(ROWS.len())
        .map(|pixel| {
            let mut out = [0_u8; 4];
            out.copy_from_slice(pixel);
            out
        })
        .collect()
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_shipped_store_rounds_each_tie_half_up_on_a_real_adapter() {
    let Some(context) = context() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let rounded = drawn(&context, true);
    let expected: Vec<[u8; 4]> = ROWS
        .iter()
        .map(|(_, code)| [*code, *code, *code, 128])
        .collect();
    assert_eq!(rounded, expected, "the shipped half-up store");
    let driver = drawn(&context, false);
    println!("the driver's own store of the same unit values: {driver:?}");
}

/// The same rows on native `Backends::GL`, the tier B backend, where naga's
/// GLSL writer receives the module after wgpu-hal's GLES device has processed
/// the override. A machine with no GL adapter records the miss, which is not a
/// tier B run.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_shipped_store_rounds_each_tie_half_up_on_native_gl_or_a_recorded_miss() {
    let mut clock = native_clock();
    let Some(adapter) = pollster::block_on(ocelli_render::resolve_native_gl(&mut clock)) else {
        println!("native Backends::GL found no adapter, so tier B did not run here");
        return;
    };
    let opened = pollster::block_on(adapter.open());
    assert!(opened.is_ok(), "a GL adapter resolved and no device opened");
    let Ok(context) = opened else { return };
    let expected: Vec<[u8; 4]> = ROWS
        .iter()
        .map(|(_, code)| [*code, *code, *code, 128])
        .collect();
    assert_eq!(
        drawn(&context, true),
        expected,
        "the shipped half-up store on GL"
    );
    println!(
        "the GL driver's own store of the same unit values: {:?}",
        drawn(&context, false)
    );
}

#[test]
fn unorm8_target_is_eight_bit_unorm_only() {
    for (format, on) in [
        (wgpu::TextureFormat::Rgba8Unorm, true),
        (wgpu::TextureFormat::Bgra8Unorm, true),
        (wgpu::TextureFormat::Rgba8UnormSrgb, false),
        (wgpu::TextureFormat::Bgra8UnormSrgb, false),
        (wgpu::TextureFormat::Rgba16Float, false),
        (wgpu::TextureFormat::Rgba32Float, false),
    ] {
        assert_eq!(unorm8_target(format), on, "{format:?}");
        let (name, value) = unorm8_constant(format);
        assert_eq!(name, "unorm8_target");
        assert_eq!(value.to_bits(), f64::from(u8::from(on)).to_bits());
    }
}

#[test]
fn the_slab_the_ray_and_the_stack_store_through_the_shared_helper() {
    assert_eq!(
        UNORM8_WGSL
            .matches("override unorm8_target : bool;")
            .count(),
        1
    );
    assert!(UNORM8_WGSL.contains("return floor(code + 0.5);"));
    let slab = slab_module();
    assert_eq!(slab.matches("fn unorm8_store(").count(), 1);
    assert!(slab.contains("return unorm8_store(vec3<f32>(value), 1.0);"));
    let ray = volume_ray_module(2);
    assert_eq!(ray.matches("fn unorm8_store(").count(), 1);
    assert!(ray.contains("return unorm8_store(traced.rgb, traced.a);"));
    assert!(ray.contains("unorm8_window(display, voi.ymin, voi.ymax)"));
    assert!(ray.contains("unorm8_byte(f32(rgba & 255u))"));
    let stack = tier_b_fragment_module();
    assert_eq!(stack.matches("fn unorm8_store(").count(), 1);
    assert!(stack.contains("return unorm8_store(vec3<f32>(unit, unit, unit), 1.0);"));
    assert!(stack.contains("return unorm8_store(blended.rgb, blended.a);"));
    assert!(stack.contains("shown = unorm8_store(entry.rgb, entry.a);"));
    assert!(stack.contains("return unorm8_store(unorm8_table(texel.rgb), texel.a);"));
}
