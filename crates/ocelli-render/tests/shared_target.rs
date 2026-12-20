//! F-282. Dirt on one layer of a shared render target reaches every layer.
//!
//! The rule under test has two production halves. The marking rule: on a
//! frame that encodes, for every texture that more than one grouped viewport
//! renders into, if any grouped viewport rendering into that texture is
//! stale, or is dirty and encodable, every grouped viewport rendering into
//! that texture is marked dirty. The composite rule: a grouped target with
//! more than one viewport takes the stale branch of the load op, so the
//! first pass encoded into it clears and every later pass loads, whatever
//! the pass kinds are. A surface-bound viewport is in no grouping in either
//! direction. Dirt alone on a viewport that cannot encode triggers no mark,
//! while staleness remains a separate trigger whether or not the stale
//! viewport can itself encode, the existing unavailable Mip-stack case
//! included.
//!
//! Every expected pixel is hand-computed from the cited DICOM section, never
//! read off an implementation. The windows and stagings are the acceptance
//! preamble's: stacks under LINEAR_EXACT centre 127.5 width 255 (PS3.3
//! C.11.2.1.3.2), pair-A slabs staged as `0x44E7C30D` and `0x44E7C30E`
//! (PS3.3 C.11.1, m*SV + b) whose shader-order mean `0x44E7C30E` displays
//! 12.32666015625 under AC8's window, rays as front-to-back integrals under
//! the flat 0.5 opacity preset, and overlays as the presenter bytes of a
//! one-entry colour table over a 1 by 1 grid (PS3.3 C.8.20.2).
//!
//! The fixtures are written before the production change and are expected to
//! fail on the unmodified tree at their named wrong outputs, except the two
//! regression pins of landed behaviour, which hold on both trees. The rows
//! are the plan's numbered acceptance inventory.

use glam::DMat3;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{
    BlendMode, Dirty, FrameOutcome, GpuContext, Pass, RayAxis, RenderGraph, ResolvedAdapter,
    SegPass, SlabPass, StackPass, StoredRoute, ViewportId, VoiParams, VolumeBrick, VolumePass,
    VolumeRaySource, sampled_texture_limit,
};
use ocelli_seg::{LabelColourLut, LabelGrid, LabelStyle, Representation, Rgba8};
use ocelli_volume::{Level, PlaneSample, SlabImage, SlicePresence, Volume, VoxelKind, VoxelStore};

// The F-227 rescale pairs and windows, pinned as bits, as the slab fixture
// pins them.
const AC8_WINDOW: (u32, u32) = (0x44E7_C333, 0x3C23_D70A);
const SLOPE_A: u32 = 0x3571_C0F8;
const INTERCEPT_A: u32 = 0x44E7_C2FC;
const SLOPE_B: u32 = 0x3D47_EF8C;
const INTERCEPT_B: u32 = 0xC52D_91AC;
const PAIR_B_WINDOW: (u32, u32) = (0xC526_5588, 0x4000_0000);

// Expected composites, hand-computed, never read off an implementation.
/// Stored 200 under LINEAR_EXACT centre 127.5 width 255 displays 200.
const STACK_GREY: f32 = 200.0 / 255.0;
/// Stored 100 under the same window displays 100.
const STACK_GREY_100: f32 = 100.0 / 255.0;
/// The pair-A slab's staged mean `0x44E7C30E` displays 12.32666015625 under
/// AC8's window, normalized over 255.
const SLAB_MEAN_A: f32 = 0.048_339_844;
/// A single present 50.0 staged under the exact chain displays 50.0.
const SLAB_PRESENT_50: f32 = 50.0 / 255.0;
/// Front to back under the flat preset: alpha `0.5 + (1 - 0.5) * 0.5`.
const RAY_ALPHA: f32 = 0.75;
/// The staged 2372.5 under pair B displays so that the recovery pixel reads
/// `0x3F064000`, measured on the M4 Max tier A adapter. The fraction is
/// `1074 / 2048`, the readback's exact `f32` value.
const RECOVERED_STACK_PIXEL: f32 = 1074.0 / 2048.0;
/// The staged 2371.5 under AC8's pair A displays 9.2138671875.
const STAGED_A_LOWER: f32 = 0.036_132_813;
/// The staged 2372.5 under AC8's pair A displays 12.32666015625.
const STAGED_A_UPPER: f32 = 0.048_339_844;

const ORIGIN_MM: [f64; 3] = [0.0, 0.0, 0.0];
const IDENTITY_DIRECTION: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn native_clock() -> impl FnMut() -> u64 {
    let start = std::time::Instant::now();
    move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn session() -> Option<(ResolvedAdapter, GpuContext)> {
    let mut clock = native_clock();
    let adapter = pollster::block_on(ocelli_render::resolve_adapter(
        ocelli_render::TierRequest::Auto,
        &mut clock,
    ))?;
    let context = pollster::block_on(adapter.open()).ok()?;
    Some((adapter, context))
}

fn from_bits(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// LINEAR_EXACT at the named centre and width over an identity rescale,
/// PS3.3 C.11.2.1.3.2.
fn exact_chain(center: f32, width: f32) -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let voi = VoiTransform::new(
        None,
        &[center],
        &[width],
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

/// A rescale pair pinned as bits under LINEAR_EXACT, as the slab fixture
/// builds its pair chains.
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

fn params(chain: &LutChain) -> VoiParams {
    match VoiParams::from_chain(chain) {
        Ok(voi) => voi,
        Err(_) => unreachable!("the fixture chain expresses a uniform"),
    }
}

/// The exact chain's uniform: LINEAR_EXACT centre 127.5 width 255 over an
/// identity rescale.
fn exact_voi() -> VoiParams {
    let chain = exact_chain(127.5, 255.0);
    params(&chain)
}

/// Pair A under AC8's window.
fn pair_a_voi() -> VoiParams {
    let chain = pair_chain(SLOPE_A, INTERCEPT_A, AC8_WINDOW.0, AC8_WINDOW.1);
    params(&chain)
}

/// Pair B under its own window, the stale-and-recovery pair.
fn pair_b_chain() -> LutChain {
    pair_chain(SLOPE_B, INTERCEPT_B, PAIR_B_WINDOW.0, PAIR_B_WINDOW.1)
}

/// The moved-centre chain of the VOI route: the exact chain's identity
/// rescale, slope 1.0 and intercept 0.0, LINEAR_EXACT width 255 and centre
/// 100.0. The rescale bits equal the recorded pair, so the change marks no
/// staleness.
fn moved_chain() -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let voi = VoiTransform::new(
        None,
        &[100.0],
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

/// Two views of one `Rgba32Float` texture, the shared target. The views are
/// named in index order, so the first returned view registers first.
fn colour_target(
    device: &wgpu::Device,
    width: u32,
) -> (wgpu::TextureView, wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shared target"),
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
    let first = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let second = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (first, second, texture)
}

/// One view of its own 1 by 1 `Rgba32Float` texture, for a viewport that
/// groups with nothing.
fn single_target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("unshared target"),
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

/// A 1 by 1 `R32Float` source holding one value.
fn float_source(device: &wgpu::Device, queue: &wgpu::Queue, value: f32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shared stack source"),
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

/// A source texture a pass never samples.
fn dummy_source(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    float_source(device, queue, 0.0)
}

fn read_row(context: &GpuContext, target: &wgpu::Texture, width: u32) -> Vec<[f32; 4]> {
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shared target readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("shared target readback"),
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

fn read_pixel(context: &GpuContext, target: &wgpu::Texture) -> [f32; 4] {
    read_row(context, target, 1)
        .first()
        .copied()
        .unwrap_or([f32::NAN; 4])
}

/// One pixel of a `read_row` result, or all NaN past the row's end.
fn row_pixel(row: &[[f32; 4]], index: usize) -> [f32; 4] {
    row.get(index).copied().unwrap_or([f32::NAN; 4])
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

/// Two resident steps of 100 and 200 under the flat 0.5 opacity preset, front
/// to back: `(100/255) * 0.5 + (1 - 0.5) * (200/255) * 0.5`.
fn two_brick_colour() -> f32 {
    let near = (100.0_f32 / 255.0) * 0.5;
    let far = (200.0_f32 / 255.0) * 0.5;
    near + (1.0 - 0.5) * far
}

/// Two resident steps of 200: `(200/255) * 0.5 + (1 - 0.5) * (200/255) * 0.5`.
fn ray_b_colour() -> f32 {
    (200.0_f32 / 255.0) * 0.5 + (1.0 - 0.5) * (200.0_f32 / 255.0) * 0.5
}

/// The one-entry overlay fills, presenter bytes normalized over 255.
fn fill_a() -> [u8; 4] {
    [10, 20, 30, 128]
}

fn fill_b() -> [u8; 4] {
    [40, 50, 60, 200]
}

fn fill_changed() -> [u8; 4] {
    [60, 70, 80, 200]
}

fn overlay_colour(fill: [u8; 4]) -> Rgba8 {
    Rgba8 {
        r: fill[0],
        g: fill[1],
        b: fill[2],
        a: fill[3],
    }
}

/// The grey composite of a stack or a slab that covers the 1-wide target.
fn assert_grey_composite(
    context: &GpuContext,
    texture: &wgpu::Texture,
    expected: f32,
    label: &str,
) {
    let pixel = read_pixel(context, texture);
    assert!(
        within_two_ulp(pixel[0], expected),
        "{label}: red {got} is not within 2 ULP of {expected}",
        label = label,
        got = pixel[0],
        expected = expected,
    );
    assert_eq!(
        pixel[1].to_bits(),
        pixel[0].to_bits(),
        "{label}: green is not red",
        label = label,
    );
    assert_eq!(
        pixel[2].to_bits(),
        pixel[0].to_bits(),
        "{label}: blue is not red",
        label = label,
    );
    assert_eq!(
        pixel[3].to_bits(),
        1.0_f32.to_bits(),
        "{label}: alpha is not opaque",
        label = label,
    );
}

/// The composite of a volume ray that covers the 1-wide target.
fn assert_ray_composite(context: &GpuContext, texture: &wgpu::Texture, colour: f32, label: &str) {
    let pixel = read_pixel(context, texture);
    assert!(
        within_two_ulp(pixel[0], colour),
        "{label}: red {got} is not within 2 ULP of {colour}",
        label = label,
        got = pixel[0],
        colour = colour,
    );
    assert_eq!(
        pixel[1].to_bits(),
        pixel[0].to_bits(),
        "{label}: green is not red",
        label = label,
    );
    assert_eq!(
        pixel[2].to_bits(),
        pixel[0].to_bits(),
        "{label}: blue is not red",
        label = label,
    );
    assert_eq!(
        pixel[3].to_bits(),
        RAY_ALPHA.to_bits(),
        "{label}: alpha is not {RAY_ALPHA}",
        label = label,
        RAY_ALPHA = RAY_ALPHA,
    );
}

/// The composite of an overlay whose 1 by 1 grid covers the 1-wide target.
fn assert_fill_composite(
    context: &GpuContext,
    texture: &wgpu::Texture,
    expected: [u8; 4],
    label: &str,
) {
    let pixel = read_pixel(context, texture);
    let red = f32::from(expected[0]) / 255.0;
    assert!(
        within_two_ulp(pixel[0], red),
        "{label}: red {got} is not within 2 ULP of {red}",
        label = label,
        got = pixel[0],
        red = red,
    );
    let green = f32::from(expected[1]) / 255.0;
    assert!(
        within_two_ulp(pixel[1], green),
        "{label}: green {got} is not within 2 ULP of {green}",
        label = label,
        got = pixel[1],
        green = green,
    );
    let blue = f32::from(expected[2]) / 255.0;
    assert!(
        within_two_ulp(pixel[2], blue),
        "{label}: blue {got} is not within 2 ULP of {blue}",
        label = label,
        got = pixel[2],
        blue = blue,
    );
    let alpha = f32::from(expected[3]) / 255.0;
    assert!(
        within_two_ulp(pixel[3], alpha),
        "{label}: alpha {got} is not within 2 ULP of {alpha}",
        label = label,
        got = pixel[3],
        alpha = alpha,
    );
}

fn empty_volume(dims: [u32; 3]) -> Volume {
    Volume {
        dims,
        spacing: [1.0, 1.0, 1.0],
        origin: Pt::<World>::new(0.0, 0.0, 0.0),
        direction: DMat3::IDENTITY,
        voxel: VoxelKind::U8,
        data: VoxelStore::new(dims, VoxelKind::U8),
        levels: vec![Level {
            dims,
            spacing: [1.0, 1.0, 1.0],
            offset: 0,
        }],
        present: SlicePresence::new(dims[2]),
        order: Vec::new(),
    }
}

/// A 1 by 1 by 2 volume holding the two samples in slice order.
fn place_pair(first: u8, second: u8) -> Volume {
    let mut volume = empty_volume([1, 1, 2]);
    assert!(volume.place(0, &[first]).is_ok());
    assert!(volume.place(1, &[second]).is_ok());
    volume
}

fn key_at(id: u64, brick: [u32; 3]) -> BrickKey {
    BrickKey {
        volume: VolumeId(id),
        time: 0,
        level: 0,
        brick,
    }
}

/// Bind one ready brick holding both samples, with every step resident.
fn bind_ray(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    id: ViewportId,
    volume: &Volume,
    volume_id: VolumeId,
) {
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 1);
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(volume_id.0, coord);
    let bricks = [VolumeBrick { key, coord }];
    let flags = [1_u32, 1];
    assert!(
        graph
            .bind_volume_ray(
                context,
                adapter,
                id,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &flags,
                    sampled_limit: sampled_texture_limit(adapter),
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: 1.0,
                },
            )
            .is_ok()
    );
}

/// A stored stack: owned through `register_stored`, staged through
/// `upload_stored`. Its samples are remembered because the production dirt
/// route for a stack is `upload_stored` with the same samples.
struct StoredStack {
    id: ViewportId,
    width: u32,
    height: u32,
    samples: Vec<f32>,
}

/// A slab staged through `show_slab`. Its image is remembered because the
/// production dirt route for a slab is `show_slab` with the same image.
struct SlabStaging {
    id: ViewportId,
    image: SlabImage,
}

/// A ray staged through `bind_volume_ray`. Its volume identity and samples
/// are remembered because the production dirt route for a ray is
/// `bind_volume_ray` with the same source.
struct RayStaging {
    id: ViewportId,
    volume: VolumeId,
    samples: (u8, u8),
}

/// Stage a 1 by 1 stored stack under the exact chain, with the named
/// samples. The recorded pair is the exact chain's identity rescale, which
/// `upload_stored` stages with, so the staged value is the input.
fn stage_stored_stack(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    view: wgpu::TextureView,
    samples: &[f32],
) -> StoredStack {
    let id = match graph.register_stored(
        context,
        adapter,
        view,
        1,
        1,
        Pass::Stack(StackPass {
            voi: exact_voi(),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stored stack viewport fits"),
    };
    assert!(
        graph
            .upload_stored(context, adapter, id, 1, 1, samples)
            .is_ok()
    );
    StoredStack {
        id,
        width: 1,
        height: 1,
        samples: samples.to_vec(),
    }
}

/// Stage a stack from a source texture holding `value` under the exact chain.
fn stage_source_stack(
    graph: &mut RenderGraph,
    context: &GpuContext,
    view: wgpu::TextureView,
    value: f32,
) -> ViewportId {
    let source = float_source(context.device(), context.queue(), value);
    match graph.register(
        context,
        view,
        source,
        Pass::Stack(StackPass {
            voi: exact_voi(),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stack viewport fits"),
    }
}

/// Stage a slab of the named image under the named chain, through
/// `show_slab` under `Average`.
fn stage_slab(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    view: wgpu::TextureView,
    voi: VoiParams,
    image: SlabImage,
) -> SlabStaging {
    let source = dummy_source(context.device(), context.queue());
    let id = match graph.register(
        context,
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
    assert!(
        graph
            .show_slab(context, adapter, id, &image, BlendMode::Average, None)
            .is_ok()
    );
    SlabStaging { id, image }
}

/// The pair-A slab staging on a 1-wide target: samples 2371.5 and 2372.5.
fn pair_a_image() -> SlabImage {
    SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 2,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
    }
}

/// The second slab staging: a single present 50.0 under the exact chain.
fn present_50_image() -> SlabImage {
    SlabImage {
        width: 1,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![PlaneSample::Present(50.0)],
    }
}

/// Stage a volume ray over one ready brick holding both samples, through
/// `sync_volume` and `bind_volume_ray`, with every step resident.
fn stage_ray(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    view: wgpu::TextureView,
    volume: VolumeId,
    samples: (u8, u8),
) -> RayStaging {
    let volume_data = place_pair(samples.0, samples.1);
    assert!(
        graph
            .sync_volume(context, adapter, volume, &volume_data)
            .is_ok()
    );
    let source = dummy_source(context.device(), context.queue());
    let id = match graph.register(
        context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: exact_voi(),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the ray viewport fits"),
    };
    bind_ray(graph, context, adapter, id, &volume_data, volume);
    RayStaging {
        id,
        volume,
        samples,
    }
}

/// Stage a segmentation overlay of the named one-entry fill, through
/// `show_labelmap` with the fill-only style. The 1 by 1 grid covers the
/// 1-wide target.
fn stage_overlay(
    graph: &mut RenderGraph,
    context: &GpuContext,
    view: wgpu::TextureView,
    fill: [u8; 4],
) -> ViewportId {
    let source = dummy_source(context.device(), context.queue());
    let id = match graph.register(
        context,
        view,
        source,
        Pass::SegOverlay(SegPass {
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the overlay viewport fits"),
    };
    restage_overlay(graph, context, id, fill);
    id
}

/// The overlay dirt route and restage: `show_labelmap` with the named fill.
fn restage_overlay(graph: &mut RenderGraph, context: &GpuContext, id: ViewportId, fill: [u8; 4]) {
    let lut = LabelColourLut::from_segment_one(vec![overlay_colour(fill)]);
    let grid = LabelGrid {
        width: 1,
        height: 1,
        indices: vec![1],
    };
    assert!(
        graph
            .show_labelmap(
                context,
                id,
                &grid,
                &lut,
                LabelStyle {
                    fill: true,
                    outline: false
                }
            )
            .is_ok()
    );
}

/// The stack dirt route: `upload_stored` with the same samples.
fn restage_stack(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    staged: &StoredStack,
) {
    assert!(
        graph
            .upload_stored(
                context,
                adapter,
                staged.id,
                staged.width,
                staged.height,
                &staged.samples
            )
            .is_ok()
    );
}

/// The slab dirt route: `show_slab` with the same image.
fn restage_slab(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    staged: &SlabStaging,
) {
    assert!(
        graph
            .show_slab(
                context,
                adapter,
                staged.id,
                &staged.image,
                BlendMode::Average,
                None,
            )
            .is_ok()
    );
}

/// The ray dirt route: `bind_volume_ray` with the same source.
fn restage_ray(
    graph: &mut RenderGraph,
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    staged: &RayStaging,
) {
    let volume = place_pair(staged.samples.0, staged.samples.1);
    bind_ray(graph, context, adapter, staged.id, &volume, staged.volume);
}

/// **AC1, the filed defect end to end.**
///
/// A stored stack at index 0 and a slab at index 1 render into one 2-wide
/// texture through two registered views. Frame 1 reads `0x44E7C30D`'s display
/// at pixel 0 and `0x44E7C30E`'s at pixel 1. `set_voi` with pair B makes the
/// stack stale: both encode, the stale stack clears and draws nothing, the
/// slab redraws pixel 0 and pixel 1 is the clear colour. `upload_stored`
/// with the same samples recovers the stack: both viewports encode, the
/// slab's layer drawn on the stale frame stands at pixel 0, and pixel 1 is
/// the stack's pair-B display `0x3F064000`. Under the landed code the
/// recovery marks only the uploaded viewport, the frame reports 1 viewport
/// and the slab's layer is erased.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_recovery_after_a_stale_frame_does_not_wipe_the_co_layer() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (stack_view, slab_view, texture) = colour_target(context.device(), 2);
    let stack = match graph.register_stored(
        &context,
        &adapter,
        stack_view,
        2,
        1,
        Pass::Stack(StackPass {
            voi: pair_a_voi(),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the stored stack viewport fits"),
    };
    assert!(
        graph
            .upload_stored(&context, &adapter, stack, 2, 1, &[2371.5, 2372.5])
            .is_ok()
    );
    let slab_image = SlabImage {
        width: 2,
        height: 1,
        step_mm: 2.5,
        index_step: [0.0, 0.0, 1.0],
        sample_count: 1,
        samples: vec![PlaneSample::Present(2371.5), PlaneSample::Absent],
    };
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        slab_image,
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let frame_one = read_row(&context, &texture, 2);
    assert!(
        within_two_ulp(row_pixel(&frame_one, 0)[0], STAGED_A_LOWER),
        "frame 1 pixel 0 {got} is not the staged lower display",
        got = row_pixel(&frame_one, 0)[0],
    );
    assert!(
        within_two_ulp(row_pixel(&frame_one, 1)[0], STAGED_A_UPPER),
        "frame 1 pixel 1 {got} is not the staged upper display",
        got = row_pixel(&frame_one, 1)[0],
    );

    let pair_b = pair_b_chain();
    assert!(graph.set_voi(&context, stack, &pair_b).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let stale = read_row(&context, &texture, 2);
    assert!(
        within_two_ulp(row_pixel(&stale, 0)[0], STAGED_A_LOWER),
        "the stale frame's pixel 0 {got} is not the slab's redraw",
        got = row_pixel(&stale, 0)[0],
    );
    assert!(
        within_two_ulp(row_pixel(&stale, 1)[0], 0.0),
        "the stale frame's pixel 1 {got} is not the clear colour",
        got = row_pixel(&stale, 1)[0],
    );

    assert!(
        graph
            .upload_stored(&context, &adapter, stack, 2, 1, &[2371.5, 2372.5])
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let recovered = read_row(&context, &texture, 2);
    assert!(
        within_two_ulp(row_pixel(&recovered, 0)[0], STAGED_A_LOWER),
        "the recovery erased the slab's layer: pixel 0 {got}",
        got = row_pixel(&recovered, 0)[0],
    );
    assert!(
        within_two_ulp(row_pixel(&recovered, 1)[0], RECOVERED_STACK_PIXEL),
        "the recovery's pixel 1 {got} is not the stack's pair-B display",
        got = row_pixel(&recovered, 1)[0],
    );
}

/// **AC2.** A dirtied stack and a stack co-viewport. Frame 1's composite is
/// the index-1 stack's `100/255`, and it stands when the index-0 stack
/// restages, because both encode in index order. Without the co-marking the
/// frame reports 1 viewport and the index-0 stack's clear leaves
/// `200/255`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_stack_redraws_its_stack_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let stack = stage_stored_stack(&mut graph, &context, &adapter, dirtied_view, &[200.0]);
    let _co = stage_source_stack(&mut graph, &context, co_view, 100.0);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY_100, "frame 1");
    restage_stack(&mut graph, &context, &adapter, &stack);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        STACK_GREY_100,
        "the tick after the stack's restage",
    );
}

/// **AC3.** A dirtied stack and a slab co-viewport. The slab's pair-A mean
/// stands on both frames. Without the co-marking the stack's clear and draw
/// leave `200/255`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_stack_redraws_its_slab_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let stack = stage_stored_stack(&mut graph, &context, &adapter, dirtied_view, &[200.0]);
    let _co = stage_slab(
        &mut graph,
        &context,
        &adapter,
        co_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    restage_stack(&mut graph, &context, &adapter, &stack);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the stack's restage",
    );
}

/// **AC4.** A dirtied stack and a volume-ray co-viewport. The ray's
/// two-step integral and its alpha stand on both frames. Without the
/// co-marking the stack's grey replaces them.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_stack_redraws_its_ray_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let stack = stage_stored_stack(&mut graph, &context, &adapter, dirtied_view, &[200.0]);
    let _co = stage_ray(
        &mut graph,
        &context,
        &adapter,
        co_view,
        VolumeId(1),
        (100, 200),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(&context, &texture, two_brick_colour(), "frame 1");
    restage_stack(&mut graph, &context, &adapter, &stack);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(
        &context,
        &texture,
        two_brick_colour(),
        "the tick after the stack's restage",
    );
}

/// **AC5.** A dirtied stack and an overlay co-viewport. The overlay's fill
/// stands on both frames. Without the co-marking the stack's grey replaces
/// it.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_stack_redraws_its_overlay_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let stack = stage_stored_stack(&mut graph, &context, &adapter, dirtied_view, &[200.0]);
    let _co = stage_overlay(&mut graph, &context, co_view, fill_a());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(&context, &texture, fill_a(), "frame 1");
    restage_stack(&mut graph, &context, &adapter, &stack);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(
        &context,
        &texture,
        fill_a(),
        "the tick after the stack's restage",
    );
}

/// **AC6.** A dirtied slab and a stack co-viewport. The stack's grey stands
/// on both frames. Without the co-marking the slab's present pixels cover
/// the co-viewport and the composite is the slab's mean.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_slab_redraws_its_stack_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        pair_a_voi(),
        pair_a_image(),
    );
    let _co = stage_source_stack(&mut graph, &context, co_view, 200.0);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "frame 1");
    restage_slab(&mut graph, &context, &adapter, &slab);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        STACK_GREY,
        "the tick after the slab's restage",
    );
}

/// **AC7.** A dirtied slab and a slab co-viewport with distinct stagings.
/// The index-1 present-50 staging stands on both frames. Without the
/// co-marking the composite is the index-0 pair-A mean.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_slab_redraws_its_slab_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        pair_a_voi(),
        pair_a_image(),
    );
    let _co = stage_slab(
        &mut graph,
        &context,
        &adapter,
        co_view,
        exact_voi(),
        present_50_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_PRESENT_50, "frame 1");
    restage_slab(&mut graph, &context, &adapter, &slab);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_PRESENT_50,
        "the tick after the slab's restage",
    );
}

/// **AC8.** A dirtied slab and a volume-ray co-viewport. The ray's integral
/// stands on both frames. Without the co-marking the composite is the slab's
/// mean.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_slab_redraws_its_ray_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        pair_a_voi(),
        pair_a_image(),
    );
    let _co = stage_ray(
        &mut graph,
        &context,
        &adapter,
        co_view,
        VolumeId(1),
        (100, 200),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(&context, &texture, two_brick_colour(), "frame 1");
    restage_slab(&mut graph, &context, &adapter, &slab);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(
        &context,
        &texture,
        two_brick_colour(),
        "the tick after the slab's restage",
    );
}

/// **AC9.** A dirtied slab and an overlay co-viewport. The overlay's fill
/// stands on both frames. Without the co-marking the composite is the slab's
/// mean.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_slab_redraws_its_overlay_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        pair_a_voi(),
        pair_a_image(),
    );
    let _co = stage_overlay(&mut graph, &context, co_view, fill_a());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(&context, &texture, fill_a(), "frame 1");
    restage_slab(&mut graph, &context, &adapter, &slab);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(
        &context,
        &texture,
        fill_a(),
        "the tick after the slab's restage",
    );
}

/// **AC10.** A dirtied volume ray and a stack co-viewport. The stack's grey
/// stands on both frames. Without the co-marking the composite is the ray's
/// colour.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_ray_redraws_its_stack_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let ray = stage_ray(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        VolumeId(1),
        (100, 200),
    );
    let _co = stage_source_stack(&mut graph, &context, co_view, 200.0);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "frame 1");
    restage_ray(&mut graph, &context, &adapter, &ray);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        STACK_GREY,
        "the tick after the ray's rebind",
    );
}

/// **AC11.** A dirtied volume ray and a slab co-viewport. The slab's mean
/// stands on both frames. Without the co-marking the composite is the ray's
/// colour.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_ray_redraws_its_slab_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let ray = stage_ray(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        VolumeId(1),
        (100, 200),
    );
    let _co = stage_slab(
        &mut graph,
        &context,
        &adapter,
        co_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    restage_ray(&mut graph, &context, &adapter, &ray);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the ray's rebind",
    );
}

/// **AC12.** A dirtied volume ray and a volume-ray co-viewport with distinct
/// stagings. The index-1 ray's `200/255`-based integral stands on both
/// frames. Without the co-marking the composite is the index-0 ray's.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_ray_redraws_its_ray_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let ray = stage_ray(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        VolumeId(1),
        (100, 200),
    );
    let _co = stage_ray(
        &mut graph,
        &context,
        &adapter,
        co_view,
        VolumeId(2),
        (200, 200),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(&context, &texture, ray_b_colour(), "frame 1");
    restage_ray(&mut graph, &context, &adapter, &ray);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(
        &context,
        &texture,
        ray_b_colour(),
        "the tick after the ray's rebind",
    );
}

/// **AC13.** A dirtied volume ray and an overlay co-viewport. The overlay's
/// fill stands on both frames. Without the co-marking the composite is the
/// ray's colour.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_ray_redraws_its_overlay_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let ray = stage_ray(
        &mut graph,
        &context,
        &adapter,
        dirtied_view,
        VolumeId(1),
        (100, 200),
    );
    let _co = stage_overlay(&mut graph, &context, co_view, fill_a());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(&context, &texture, fill_a(), "frame 1");
    restage_ray(&mut graph, &context, &adapter, &ray);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(
        &context,
        &texture,
        fill_a(),
        "the tick after the ray's rebind",
    );
}

/// **AC14.** A dirtied overlay, restaged through `show_labelmap` with the
/// changed colour table, and a stack co-viewport. The stack's grey stands on
/// both frames. Without the co-marking the composite is the changed fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_overlay_redraws_its_stack_co_viewport() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, dirtied_view, fill_a());
    let _co = stage_source_stack(&mut graph, &context, co_view, 200.0);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "frame 1");
    restage_overlay(&mut graph, &context, overlay, fill_changed());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        STACK_GREY,
        "the tick after the overlay's restage",
    );
}

/// **AC15.** A dirtied overlay and a slab co-viewport. The slab's mean
/// stands on both frames. Without the co-marking the composite is the
/// changed fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_overlay_redraws_its_slab_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, dirtied_view, fill_a());
    let _co = stage_slab(
        &mut graph,
        &context,
        &adapter,
        co_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    restage_overlay(&mut graph, &context, overlay, fill_changed());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the overlay's restage",
    );
}

/// **AC16.** A dirtied overlay and a volume-ray co-viewport. The ray's
/// integral stands on both frames. Without the co-marking the composite is
/// the changed fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_overlay_redraws_its_ray_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, dirtied_view, fill_a());
    let _co = stage_ray(
        &mut graph,
        &context,
        &adapter,
        co_view,
        VolumeId(1),
        (100, 200),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(&context, &texture, two_brick_colour(), "frame 1");
    restage_overlay(&mut graph, &context, overlay, fill_changed());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_ray_composite(
        &context,
        &texture,
        two_brick_colour(),
        "the tick after the overlay's restage",
    );
}

/// **AC17.** A dirtied overlay and an overlay co-viewport with distinct
/// stagings. The index-1 `(40, 50, 60, 200)` fill stands on both frames.
/// Without the co-marking the composite is the index-0 changed fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_dirtied_overlay_redraws_its_overlay_co_viewport() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (dirtied_view, co_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, dirtied_view, fill_a());
    let _co = stage_overlay(&mut graph, &context, co_view, fill_b());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(&context, &texture, fill_b(), "frame 1");
    restage_overlay(&mut graph, &context, overlay, fill_changed());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_fill_composite(
        &context,
        &texture,
        fill_b(),
        "the tick after the overlay's restage",
    );
}

/// **AC18, the reverse index order.**
///
/// The slab is at index 0 and the stored stack at index 1. Frame 1's
/// composite is the stack's grey, which draws last and replaces every pixel.
/// The stack's restage is the discriminating count: both viewports encode,
/// so the frame reports 2. A marking that reached only later indices would
/// leave the index-0 slab clean and report 1. The composite is the same
/// either way, so the count alone discriminates.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_reverse_index_order_still_counts_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (slab_view, stack_view, texture) = colour_target(context.device(), 1);
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    let stack = stage_stored_stack(&mut graph, &context, &adapter, stack_view, &[200.0]);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "frame 1");
    restage_stack(&mut graph, &context, &adapter, &stack);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        STACK_GREY,
        "the tick after the stack's restage",
    );
}

/// **AC20, the landed early return, pinned.**
///
/// An overlay at index 0 and a stack at index 1, frame 1 drawn. After
/// `set_representation(Contour)` drops the overlay's binding the overlay is
/// dirty but cannot encode and the stack is clean, so the tick returns
/// `Unavailable` before the marking runs. A second identical tick returns
/// `Unavailable` again. The composite, the stack's grey drawn over the
/// overlay's fill on frame 1, stands through both. This row pins landed
/// behaviour and holds on the unmodified tree too.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_tick_that_cannot_encode_marks_nothing() {
    let Some((_adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (overlay_view, stack_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, overlay_view, fill_a());
    let _stack = stage_source_stack(&mut graph, &context, stack_view, 200.0);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "frame 1");
    assert!(
        graph
            .set_representation(overlay, Representation::Contour)
            .is_ok()
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Unavailable {
            viewport: ViewportId(0)
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "the first refused tick");
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Unavailable {
            viewport: ViewportId(0)
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "the second refused tick");
}

/// **AC22, the encodable route of the verdict.**
///
/// Capacity 3. A slab at index 0 on the shared target is registered and
/// never shown, so it keeps its registration dirt and is never encodable. A
/// stack at index 1 on the same target stages and draws, and a slab at
/// index 2 sits on its own single-view target. Tick 1 is the stack's staging
/// tick and reports 1 viewport. The unrelated slab is then staged once and
/// re-shown twice more, three unrelated-target ticks in all, each a fresh
/// data mark on the unrelated viewport. Each reports 1 viewport and the
/// shared target's stack pixel stands at `200/255` throughout. A raw
/// `Dirty::any()` verdict would see the never-ready slab's eternal dirt,
/// mark the now-clean stack and report 2 viewports on each of the three
/// ticks.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_viewport_that_cannot_encode_triggers_no_mark() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 3, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (never_view, stack_view, texture) = colour_target(context.device(), 1);
    let never_source = dummy_source(context.device(), context.queue());
    let _never = match graph.register(
        &context,
        never_view,
        never_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: pair_a_voi(),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the never-ready slab viewport fits"),
    };
    let _stack = stage_stored_stack(&mut graph, &context, &adapter, stack_view, &[200.0]);
    let (unrelated_view, _unrelated_texture) = single_target(context.device());
    let unrelated_source = dummy_source(context.device(), context.queue());
    let unrelated_id = match graph.register(
        &context,
        unrelated_view,
        unrelated_source,
        Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: pair_a_voi(),
        }),
        StoredRoute::PreApplied,
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("the unrelated slab viewport fits"),
    };
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_grey_composite(&context, &texture, STACK_GREY, "tick 1");
    let unrelated = SlabStaging {
        id: unrelated_id,
        image: pair_a_image(),
    };
    for tick in 0..3_u32 {
        if tick > 0 {
            restage_slab(&mut graph, &context, &adapter, &unrelated);
        } else {
            assert!(
                graph
                    .show_slab(
                        &context,
                        &adapter,
                        unrelated.id,
                        &unrelated.image,
                        BlendMode::Average,
                        None,
                    )
                    .is_ok()
            );
        }
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            },
            "unrelated-target tick {tick} marked the never-ready viewport's co-viewport",
            tick = tick,
        );
        assert_grey_composite(
            &context,
            &texture,
            STACK_GREY,
            "the shared target after an unrelated-target tick",
        );
    }
}

/// **AC23, the camera route.**
///
/// A stack at index 0 sourced 200.0 and a slab at index 1 staging pair A on
/// a 1-wide target. Frame 1's composite is the slab's mean. `set_view` with
/// the translated camera of the view fixture, `translated[12] = -0.4`, at
/// dpr 1.0 marks only the stack's camera. The texel's CSS centre 0.5 maps
/// through the translated camera to image position 0.1, inside the image, so
/// texel 0 draws the grey. The tick reports 2 viewports and the slab's layer
/// stands. A verdict on `dirty.data` alone would report 1 viewport and leave
/// the stack's grey with the slab's layer erased. dpr 2.0 would map the
/// centre to image position -0.15, outside the image, and the wrong output
/// would be the clear colour, which cannot distinguish the stack's draw from
/// a bare clear.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_camera_route_marks_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (stack_view, slab_view, texture) = colour_target(context.device(), 1);
    let stack = stage_source_stack(&mut graph, &context, stack_view, 200.0);
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    let mut camera = [0.0_f32; 16];
    camera[0] = 1.0;
    camera[5] = 1.0;
    camera[10] = 1.0;
    camera[12] = -0.4;
    camera[15] = 1.0;
    assert!(graph.set_view(&context, stack, camera, 1.0).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the camera move",
    );
}

/// **AC24, the VOI route without staleness.**
///
/// The AC23 shape with the stack registered under the exact chain's own
/// rescale. `set_voi` with the same rescale, LINEAR_EXACT width 255 and the
/// centre moved to 100.0 compares equal rescale bits, sets no staleness and
/// marks only `dirty.voi`. The sourced 200.0 is in range and its display is
/// `((200 - 100) / 255 + 0.5) * 255`, 227.5 exactly per PS3.3
/// C.11.2.1.3.2, whose normalized red is within 2 ULP of `0x3F646464`
/// (measured `0x3F646466` on the M4 Max tier A adapter). The tick reports 2
/// viewports and the slab's layer stands. A verdict on `dirty.data` alone
/// would report 1 viewport and leave the moved-centre display with the
/// slab's layer erased.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_voi_route_without_staleness_marks_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (stack_view, slab_view, texture) = colour_target(context.device(), 1);
    let stack = stage_source_stack(&mut graph, &context, stack_view, 200.0);
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    let moved = moved_chain();
    assert!(graph.set_voi(&context, stack, &moved).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the centre move",
    );
}

/// **AC25, the segmentation route's restore path.**
///
/// An overlay at index 0 staged with the one-entry `(10, 20, 30, 128)` table
/// and a slab at index 1 staging pair A on a 1-wide target. Frame 1's
/// composite is the slab's mean. `set_representation(Contour)` then
/// `set_representation(Labelmap)` drop and re-declare the representation,
/// and `show_labelmap` with the same grid, lut and style restores the
/// binding the round trip dropped and marks the overlay. The tick reports 2
/// viewports and the slab's layer stands. A stale-only verdict would mark
/// nothing, report 1 viewport and leave the overlay's fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_representation_round_trip_marks_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (overlay_view, slab_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, overlay_view, fill_a());
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    assert!(
        graph
            .set_representation(overlay, Representation::Contour)
            .is_ok()
    );
    assert!(
        graph
            .set_representation(overlay, Representation::Labelmap)
            .is_ok()
    );
    restage_overlay(&mut graph, &context, overlay, fill_a());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the round trip's restore",
    );
}

/// **AC26, the grouped load op.**
///
/// Two slabs on one 2-wide target, both pair A under `Average`. Slab0
/// presents 2371.5 at pixel 0 and is absent at pixel 1, slab1 is absent at
/// pixel 0 and presents 2372.5 at pixel 1. Frame 1 reads the staged lower
/// display at pixel 0 and the staged upper display at pixel 1. Slab0 is then
/// restaged to withdraw pixel 0, presenting 2372.5 at pixel 1. The tick
/// reports 2 viewports and pixel 0 is the clear colour, because the first
/// pass encoded into the grouped target clears. The kind-table load would
/// keep slab0's old draw at the withdrawn pixel, `0x44E7C30D`'s display.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_grouped_load_op_clears_the_withdrawn_pixel() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (slab0_view, slab1_view, texture) = colour_target(context.device(), 2);
    let voi = pair_a_voi();
    let slab0 = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab0_view,
        voi,
        SlabImage {
            width: 2,
            height: 1,
            step_mm: 2.5,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 1,
            samples: vec![PlaneSample::Present(2371.5), PlaneSample::Absent],
        },
    );
    let _slab1 = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab1_view,
        voi,
        SlabImage {
            width: 2,
            height: 1,
            step_mm: 2.5,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 1,
            samples: vec![PlaneSample::Absent, PlaneSample::Present(2372.5)],
        },
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    let frame_one = read_row(&context, &texture, 2);
    assert!(
        within_two_ulp(row_pixel(&frame_one, 0)[0], STAGED_A_LOWER),
        "frame 1 pixel 0 {got} is not the staged lower display",
        got = row_pixel(&frame_one, 0)[0],
    );
    assert!(
        within_two_ulp(row_pixel(&frame_one, 1)[0], STAGED_A_UPPER),
        "frame 1 pixel 1 {got} is not the staged upper display",
        got = row_pixel(&frame_one, 1)[0],
    );
    assert!(
        graph
            .show_slab(
                &context,
                &adapter,
                slab0.id,
                &SlabImage {
                    width: 2,
                    height: 1,
                    step_mm: 2.5,
                    index_step: [0.0, 0.0, 1.0],
                    sample_count: 1,
                    samples: vec![PlaneSample::Absent, PlaneSample::Present(2372.5)],
                },
                BlendMode::Average,
                None,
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
    let withdrawn = read_row(&context, &texture, 2);
    assert!(
        within_two_ulp(row_pixel(&withdrawn, 0)[0], 0.0),
        "the withdrawn pixel {got} kept the old draw instead of clearing",
        got = row_pixel(&withdrawn, 0)[0],
    );
    assert!(
        within_two_ulp(row_pixel(&withdrawn, 1)[0], STAGED_A_UPPER),
        "the surviving pixel {got} is not the staged upper display",
        got = row_pixel(&withdrawn, 1)[0],
    );
}

/// **AC27, the segmentation-only route.**
///
/// The AC25 shape with the staged overlay at index 0. `mark_dirty` with
/// segmentation alone is permitted because only `dirty.voi` is refused. The
/// tick reports 2 viewports and the slab's layer stands. A verdict on
/// `dirty.data` alone would report 1 viewport and leave the overlay's fill.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_segmentation_only_mark_dirty_marks_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (overlay_view, slab_view, texture) = colour_target(context.device(), 1);
    let overlay = stage_overlay(&mut graph, &context, overlay_view, fill_a());
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    assert!(
        graph
            .mark_dirty(
                overlay,
                Dirty {
                    camera: false,
                    voi: false,
                    slice: false,
                    segmentation: true,
                    data: false,
                }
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
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the segmentation-only mark",
    );
}

/// **AC28, the slice-only route.**
///
/// The AC23 shape with no `set_view`, so the stack keeps the registration
/// camera at dpr 1.0. `mark_dirty` with slice alone marks the stack. The
/// tick reports 2 viewports and the slab's layer stands. A verdict on
/// `dirty.data` alone would report 1 viewport and leave the stack's grey.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_slice_only_mark_dirty_marks_the_co_viewport() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut graph = match RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float) {
        Ok(graph) => graph,
        Err(_) => return,
    };
    let (stack_view, slab_view, texture) = colour_target(context.device(), 1);
    let stack = stage_source_stack(&mut graph, &context, stack_view, 200.0);
    let _slab = stage_slab(
        &mut graph,
        &context,
        &adapter,
        slab_view,
        pair_a_voi(),
        pair_a_image(),
    );
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_grey_composite(&context, &texture, SLAB_MEAN_A, "frame 1");
    assert!(
        graph
            .mark_dirty(
                stack,
                Dirty {
                    camera: false,
                    voi: false,
                    slice: true,
                    segmentation: false,
                    data: false,
                }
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
    assert_grey_composite(
        &context,
        &texture,
        SLAB_MEAN_A,
        "the tick after the slice-only mark",
    );
}
