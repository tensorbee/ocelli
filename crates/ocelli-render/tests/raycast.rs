//! F-059. A composite volume ray on tier A and tier B.
//!
//! The two stored values are hand-computed from PS3.3 C.11.2.1.3.2.
//! LINEAR_EXACT at centre 127.5 and width 255 maps stored 0 to display 0,
//! because `0 <= 127.5 - 127.5`. It maps stored 200 to display 200, because
//! 200 is inside `(0, 255]` and `((200 - 127.5) / 255 + 0.5) * 255 = 200`.
//! Front to back uses opacity 0.5. The expected colour is that formula in
//! `f32`, not a captured frame. Comparison of `C` is 2 ULP. `A` is exact.
//!
//! The GPU rows are `#[ignore]`d. The blend refusal, the tier C refusal and
//! the texture cap need no device.

use glam::DMat3;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{
    BlendMode, ClipPlane, FrameOutcome, GraphError, OpacityError, OpacityPreset, OpacityTable,
    Pass, PassKind, PipelineFamily, PipelineKey, RayAxis, RenderGraph, ShadeError, ShadeWeights,
    StoredRoute, Tier, VOI_WGSL, ViewportId, VoiParams, VolumeBrick, VolumePass, VolumeRayCamera,
    VolumeRayCameraError, VolumeRaySource, sampled_texture_limit, volume_ray_admission,
    volume_ray_module,
};
use ocelli_volume::{Level, SlicePresence, Volume, VoxelKind, VoxelStore};

const ORIGIN_MM: [f64; 3] = [0.0, 0.0, 0.0];
const IDENTITY_DIRECTION: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `(200 / 255) * 0.5 * 0.5`. Both steps resident, near sample is 0.
fn both_resident() -> f32 {
    (200.0_f32 / 255.0) * 0.5 * 0.5
}

/// `(200 / 255) * 0.5`. The near sample is skipped, or it is the only contributor.
fn one_resident_colour() -> f32 {
    (200.0_f32 / 255.0) * 0.5
}

/// Brick 0 holds 100 and brick 1 holds 200. Both steps are resident.
fn two_brick_colour() -> f32 {
    let near = (100.0_f32 / 255.0) * 0.5;
    let far = (200.0_f32 / 255.0) * 0.5;
    near + (1.0 - 0.5) * far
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

#[test]
fn a_volume_mip_is_not_the_composite_ray() {
    let composite = PipelineKey {
        pass: PassKind::VolumeRaycast,
        blend: BlendMode::Composite,
        tier: Tier::A,
    };
    let mip = PipelineKey {
        blend: BlendMode::Mip,
        ..composite
    };
    assert!(RenderGraph::pipeline_compiled(&composite));
    assert!(RenderGraph::pipeline_family_compiled(
        &composite,
        PipelineFamily::Fragment
    ));
    assert!(!RenderGraph::pipeline_family_compiled(
        &composite,
        PipelineFamily::Compute
    ));
    assert!(!RenderGraph::pipeline_compiled(&mip));
    assert!(!RenderGraph::pipeline_family_compiled(
        &mip,
        PipelineFamily::Fragment
    ));
    let viewport = ViewportId(1);
    assert_eq!(
        RenderGraph::request_outcome(&mip, PipelineFamily::Fragment, viewport),
        FrameOutcome::Unavailable { viewport }
    );
    assert!(!matches!(
        RenderGraph::request_outcome(&composite, PipelineFamily::Fragment, viewport),
        FrameOutcome::Unavailable { .. }
    ));
    let module = volume_ray_module();
    assert!(module.contains("var atlas_tex : texture_3d<u32>"));
    assert!(module.contains("var indirection_tex : texture_3d<u32>"));
    assert!(module.contains("var resident_tex : texture_2d<u32>"));
    assert!(module.starts_with(VOI_WGSL));
    assert!(module.contains("table_index(display, 255u)"));
    assert!(module.contains("var<uniform> opacity"));
    assert!(module.contains("var<uniform> shade"));
    assert!(module.contains("@binding(3)"));
    assert!(module.contains("@binding(4)"));
    assert!(module.contains("dot(delta, normal.xyz) >= 0.0"));
    assert!(module.contains("crop.axis_x.xyz * (ray.spacing_x * index.x)"));
    assert!(module.contains("crop.axis_y.xyz * (ray.spacing_y * index.y)"));
    assert!(module.contains("crop.axis_z.xyz * (ray.spacing_z * index.z)"));
    assert!(module.contains("let facing = abs(dot(n, light));"));
    assert!(module.contains("return ambient + diffuse * facing;"));
    assert!(module.contains("let lit = colour * shade_of"));
    assert!(!module.contains("let alpha = 0.5"));
    assert!(module.contains("if (flag == 0u)"));
    assert!(!module.contains("var<storage"));
    assert!(!module.contains("@compute"));
    assert_eq!(RayAxis::Column.code(), 0);
    assert_eq!(RayAxis::Row.code(), 1);
    assert_eq!(RayAxis::Slice.code(), 2);
}

#[test]
fn volume_raycast_has_no_cpu_image() {
    // One ready brick. The success type is unit, so admission cannot return a
    // colour buffer. Tier C is refused before the sampled-texture check.
    let cpu_ray: Result<(), GraphError> = volume_ray_admission(Tier::Cpu, 1, 16);
    assert!(matches!(cpu_ray, Err(GraphError::TierCUnavailable)));
    assert!(volume_ray_admission(Tier::A, 1, 16).is_ok());
    // Two bricks are admitted when the four atlas-path bindings fit.
    assert!(volume_ray_admission(Tier::A, 2, 16).is_ok());
    // F-122. The atlas path samples four bindings: the atlas, the indirection
    // table, the residency row and the folded modality table. The ready
    // count no longer has to leave room per brick, so a large visible set is
    // admitted when those four fit.
    assert!(matches!(
        volume_ray_admission(Tier::A, 1, 0),
        Err(ocelli_render::GraphError::SampledTextureLimit)
    ));
    assert!(matches!(
        volume_ray_admission(Tier::B, 1, 1),
        Err(ocelli_render::GraphError::SampledTextureLimit)
    ));
    assert!(matches!(
        volume_ray_admission(Tier::B, 1, 2),
        Err(ocelli_render::GraphError::SampledTextureLimit)
    ));
    assert!(matches!(
        volume_ray_admission(Tier::A, 1, 3),
        Err(ocelli_render::GraphError::SampledTextureLimit)
    ));
    assert!(volume_ray_admission(Tier::A, 16, 4).is_ok());
    assert!(volume_ray_admission(Tier::A, 100, 16).is_ok());
}

/// PS3.3 C.11.2.1.3.2 LINEAR_EXACT, centre 127.5, width 255, output 0 to 255.
/// Stored 200 is inside `(0, 255]` and maps to display 200. One front-to-back
/// step from a clear pixel is `colour * alpha` with `colour = 200/255`.
fn one_step_colour(alpha: f32) -> f32 {
    (200.0_f32 / 255.0) * alpha
}

#[test]
fn flat_opacity_keeps_the_one_step_integral() {
    let table = OpacityTable::preset(OpacityPreset::Flat);
    let Some(alpha) = table.entries().get(200).copied() else {
        unreachable!("256 entries")
    };
    assert_eq!(alpha.to_bits(), 0.5_f32.to_bits());
    assert_eq!(
        one_step_colour(alpha).to_bits(),
        ((200.0_f32 / 255.0) * 0.5).to_bits()
    );
    assert!(
        table
            .entries()
            .iter()
            .all(|entry| entry.to_bits() == 0.5_f32.to_bits())
    );
}

#[test]
fn ramp_opacity_uses_display_200() {
    let table = OpacityTable::preset(OpacityPreset::Ramp);
    let Some(alpha) = table.entries().get(200).copied() else {
        unreachable!("256 entries")
    };
    // Display 200 addresses entry 200. The normalised colour 200/255 is not
    // an index, and the 1024-wide grey ramp is not this table.
    assert_eq!(alpha.to_bits(), (200.0_f32 / 255.0).to_bits());
    assert_eq!(
        one_step_colour(alpha).to_bits(),
        ((200.0_f32 / 255.0) * (200.0_f32 / 255.0)).to_bits()
    );
    assert_eq!(
        table.entries().first().copied().unwrap_or(1.0).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        table.entries().last().copied().unwrap_or(0.0).to_bits(),
        1.0_f32.to_bits()
    );
}

#[test]
fn a_bad_opacity_table_leaves_the_previous_one() {
    let previous = OpacityTable::preset(OpacityPreset::Flat);
    let short = [0.5_f32; 255];
    assert!(matches!(
        OpacityTable::from_entries(&short),
        Err(OpacityError::Length)
    ));
    let mut wide = [0.5_f32; 256];
    {
        let Some(first) = wide.first_mut() else {
            unreachable!("256 entries")
        };
        *first = 1.1;
    }
    assert!(matches!(
        OpacityTable::from_entries(&wide),
        Err(OpacityError::OutOfRange)
    ));
    {
        let Some(first) = wide.first_mut() else {
            unreachable!("256 entries")
        };
        *first = -0.1;
    }
    assert!(matches!(
        OpacityTable::from_entries(&wide),
        Err(OpacityError::OutOfRange)
    ));
    {
        let Some(first) = wide.first_mut() else {
            unreachable!("256 entries")
        };
        *first = f32::NAN;
    }
    assert!(matches!(
        OpacityTable::from_entries(&wide),
        Err(OpacityError::NotFinite)
    ));
    {
        let Some(first) = wide.first_mut() else {
            unreachable!("256 entries")
        };
        *first = f32::INFINITY;
    }
    assert!(matches!(
        OpacityTable::from_entries(&wide),
        Err(OpacityError::NotFinite)
    ));
    assert_eq!(
        previous
            .entries()
            .get(200)
            .copied()
            .unwrap_or(0.0)
            .to_bits(),
        0.5_f32.to_bits()
    );
}

#[test]
fn cpu_opacity_is_unavailable_before_a_sample() {
    assert!(matches!(
        volume_ray_admission(Tier::Cpu, 1, 16),
        Err(ocelli_render::GraphError::TierCUnavailable)
    ));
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

fn params(chain: &LutChain) -> VoiParams {
    match VoiParams::from_chain(chain) {
        Ok(voi) => voi,
        Err(_) => unreachable!("the fixture chain expresses a uniform"),
    }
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

// The camera expectations are exact. Signed zero represents the same
// displacement in either direction.
fn camera_lane_bits(value: f64) -> u64 {
    if value.classify() == std::num::FpCategory::Zero {
        0
    } else {
        value.to_bits()
    }
}

#[test]
fn the_volume_camera_uses_the_rotated_patient_axes_for_mm_pan() -> Result<(), VolumeRayCameraError>
{
    let mut volume = empty_volume([4, 3, 2]);
    // PS3.3 C.7.6.2.1.1. The IOP row is +Y, the column +Z, and the
    // projected slice step +X. Pixel Spacing 2\0.5 means columns are 0.5 mm
    // apart. The midpoint at index (1.5, 1, 0.5) is (7, -0.25, 13) mm.
    volume.spacing = [0.5, 2.0, 3.0];
    if let Some(level) = volume.levels.first_mut() {
        level.spacing = volume.spacing;
    }
    volume.direction = DMat3::from_cols_array(&[0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    volume.origin = Pt::new(5.5, -1.0, 11.0);
    let extent = [8, 4];
    let fitted = VolumeRayCamera::fit(&volume, extent, 0.0, 0.0, [0.0, 0.0], 1.0)?;
    let column = VolumeRayCamera::fit(&volume, extent, 0.0, 0.0, [0.5, 0.0], 1.0)?;
    let row = VolumeRayCamera::fit(&volume, extent, 0.0, 0.0, [0.0, 2.0], 1.0)?;
    assert_eq!(fitted.centre_world, Pt::new(7.0, -0.25, 13.0));
    assert_eq!(column.centre_world, Pt::new(7.0, 0.25, 13.0));
    assert_eq!(row.centre_world, Pt::new(7.0, -0.25, 15.0));
    assert_eq!(fitted.extent, extent);
    assert_eq!(
        fitted.direction_per_mm.map(camera_lane_bits),
        [0.0, 0.0, 1.0 / 3.0].map(camera_lane_bits)
    );
    assert_eq!(
        (column.first_voxel.x - fitted.first_voxel.x).to_bits(),
        1.0_f64.to_bits()
    );
    assert_eq!(
        (row.first_voxel.y - fitted.first_voxel.y).to_bits(),
        1.0_f64.to_bits()
    );
    Ok(())
}

#[test]
fn the_volume_camera_starts_rays_at_device_pixel_centres() -> Result<(), VolumeRayCameraError> {
    let volume = empty_volume([2, 2, 2]);
    let extent = [8, 4];
    let camera = VolumeRayCamera::fit(&volume, extent, 0.0, 0.0, [0.0, 0.0], 1.0)?;
    let radius = 3.0_f64.sqrt();
    let step = radius / 2.0;
    // A 2 mm cube lies in a sphere of radius sqrt(3) mm. Its diameter
    // fits the short side. In the 8 by 4 device grid, the first centre is
    // 3.5 columns left and 1.5 rows up from the image midpoint.
    assert_eq!(
        camera.column_step.map(camera_lane_bits),
        [step, 0.0, 0.0].map(camera_lane_bits)
    );
    assert_eq!(
        camera.row_step.map(camera_lane_bits),
        [0.0, step, 0.0].map(camera_lane_bits)
    );
    assert_eq!(
        camera.first_voxel,
        Pt::new(0.5 - 3.5 * step, 0.5 - 1.5 * step, 0.5 - radius)
    );
    let zoomed = VolumeRayCamera::fit(&volume, extent, 360.0, 0.0, [0.0, 0.0], 2.0)?;
    assert_eq!(
        zoomed.column_step.map(camera_lane_bits),
        [step / 2.0, 0.0, 0.0].map(camera_lane_bits)
    );
    assert_eq!(
        zoomed.direction_per_mm.map(camera_lane_bits),
        camera.direction_per_mm.map(camera_lane_bits)
    );
    Ok(())
}

#[test]
fn the_volume_camera_refuses_unusable_controls_and_extents() {
    let volume = empty_volume([2, 2, 2]);
    let extent = [8, 4];
    for elevation in [-90.0, 90.0, f64::NAN] {
        assert!(VolumeRayCamera::fit(&volume, extent, 0.0, elevation, [0.0, 0.0], 1.0).is_err());
    }
    for zoom in [0.0, -1.0, f64::INFINITY] {
        assert!(VolumeRayCamera::fit(&volume, extent, 0.0, 0.0, [0.0, 0.0], zoom).is_err());
    }
    assert!(VolumeRayCamera::fit(&volume, [0, 4], 0.0, 0.0, [0.0, 0.0], 1.0).is_err());
    let mut sheared = empty_volume([2, 2, 2]);
    sheared.direction =
        DMat3::from_cols_array_2d(&[[1.0, 0.0, 0.0], [0.2, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    assert_eq!(
        VolumeRayCamera::fit(&sheared, extent, 0.0, 0.0, [0.0; 2], 1.0),
        Err(VolumeRayCameraError::Geometry)
    );
}

fn key_at(id: u64, brick: [u32; 3]) -> BrickKey {
    BrickKey {
        volume: VolumeId(id),
        time: 0,
        level: 0,
        brick,
    }
}

fn target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("raycast target"),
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

fn dummy_source(device: &wgpu::Device) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("raycast unused source"),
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
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn read_pixel(context: &ocelli_render::GpuContext, target: &wgpu::Texture) -> [f32; 4] {
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("raycast readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("raycast readback"),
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
        return [f32::NAN, f32::NAN, f32::NAN, f32::NAN];
    };
    let mut pixel = [f32::NAN, f32::NAN, f32::NAN, f32::NAN];
    for (lane, cell) in pixel.iter_mut().enumerate() {
        let start = lane.saturating_mul(4);
        let Some(end) = start.checked_add(4) else {
            return pixel;
        };
        let Some(chunk) = data.get(start..end) else {
            return pixel;
        };
        let Ok(array) = <[u8; 4]>::try_from(chunk) else {
            return pixel;
        };
        *cell = f32::from_le_bytes(array);
    }
    pixel
}

/// Two traversals accumulate in different orders, so the same physical view
/// may differ by the readback's two ULP, never more.
fn assert_same_ray(left: [f32; 4], right: [f32; 4]) {
    for (lane, (got, expected)) in left.iter().zip(right).enumerate() {
        assert!(
            within_two_ulp(*got, expected),
            "lane {lane}: {got} is not within 2 ULP of {expected}"
        );
    }
}

fn assert_ray(pixel: [f32; 4], colour: f32, alpha: f32) {
    assert!(
        within_two_ulp(pixel[0], colour),
        "red {got} is not within 2 ULP of {colour}",
        got = pixel[0]
    );
    assert_eq!(pixel[1].to_bits(), pixel[0].to_bits(), "green is not red");
    assert_eq!(pixel[2].to_bits(), pixel[0].to_bits(), "blue is not red");
    assert_eq!(pixel[3].to_bits(), alpha.to_bits(), "alpha is not exact");
}

struct RayFixture {
    adapter: ocelli_render::ResolvedAdapter,
    context: ocelli_render::GpuContext,
    graph: RenderGraph,
    limit: u32,
}

fn open_ray() -> Option<RayFixture> {
    open_ray_in(wgpu::TextureFormat::Rgba32Float)
}

fn open_ray_in(format: wgpu::TextureFormat) -> Option<RayFixture> {
    let (adapter, mut context) = session()?;
    let graph = match RenderGraph::new(&mut context, 1, format) {
        Ok(graph) => graph,
        Err(_) => return None,
    };
    let limit = sampled_texture_limit(&adapter);
    Some(RayFixture {
        adapter,
        context,
        graph,
        limit,
    })
}

fn camera_row(
    fixture: &mut RayFixture,
    volume: &Volume,
    route: StoredRoute,
    chain: &LutChain,
) -> Result<(ViewportId, wgpu::Texture), Box<dyn std::error::Error>> {
    let colour = target(fixture.context.device());
    camera_row_into(fixture, volume, route, chain, colour)
}

fn camera_row_into(
    fixture: &mut RayFixture,
    volume: &Volume,
    route: StoredRoute,
    chain: &LutChain,
    (view, texture): (wgpu::TextureView, wgpu::Texture),
) -> Result<(ViewportId, wgpu::Texture), Box<dyn std::error::Error>> {
    fixture
        .graph
        .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), volume)?;
    let source = dummy_source(fixture.context.device());
    let viewport = fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        route,
    )?;
    let keys: Vec<_> = volume
        .ready_bricks()
        .iter()
        .map(|coord| key_at(1, *coord))
        .collect();
    let bricks: Vec<_> = keys
        .iter()
        .map(|key| VolumeBrick {
            key: *key,
            coord: key.brick,
        })
        .collect();
    // This row has no acquired-axis residency. The camera must use the ready
    // brick list, including when the last brick lies beyond an absent one.
    let flags = vec![0; usize::try_from(volume.dims[2])?];
    fixture.graph.bind_volume_ray(
        &fixture.context,
        &fixture.adapter,
        viewport,
        VolumeRaySource {
            bricks: &bricks,
            time: 0,
            edge: volume.brick_grid().edge,
            dims: volume.dims,
            flags: &flags,
            sampled_limit: fixture.limit,
            spacing_mm: spacing_of(volume),
            origin_mm: [volume.origin.x, volume.origin.y, volume.origin.z],
            direction: direction_of(volume),
            residency_capacity: 0,
            depth_mm: None,
            opacity_reference_step_mm: reference_step(spacing_of(volume)),
        },
    )?;
    Ok((viewport, texture))
}

// F-121. Bind one source at an explicit dims and reservation. The first
// bind fixes the residency row; later binds reuse it.
fn bind_test_source(
    fixture: &mut RayFixture,
    viewport: ViewportId,
    bricks: &[VolumeBrick],
    dims: [u32; 3],
    residency_capacity: u32,
) -> Result<(), GraphError> {
    let flags = vec![0; usize::try_from(dims[2]).unwrap_or(0)];
    fixture.graph.bind_volume_ray(
        &fixture.context,
        &fixture.adapter,
        viewport,
        VolumeRaySource {
            bricks,
            time: 0,
            edge: 64,
            dims,
            flags: &flags,
            sampled_limit: fixture.limit,
            spacing_mm: [1.0; 3],
            origin_mm: ORIGIN_MM,
            direction: IDENTITY_DIRECTION,
            residency_capacity,
            depth_mm: None,
            opacity_reference_step_mm: 1.0,
        },
    )
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_coarse_first_bind_reserves_the_level_zero_residency_capacity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([64, 1, 1]);
    volume.place(0, &[64; 64])?;
    fixture
        .graph
        .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume)?;
    let (view, _texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let chain = exact_chain(127.5, 255.0);
    let viewport = fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    )?;
    let coord = [0, 0, 0];
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    // The coarse first bind reserves level 0's 64-voxel axis.
    bind_test_source(&mut fixture, viewport, &bricks, [32, 1, 1], 64)?;
    // A finer level within the reservation succeeds.
    bind_test_source(&mut fixture, viewport, &bricks, [64, 1, 1], 64)?;
    // A request above the reservation refuses before any upload.
    let uploads = fixture.graph.brick_uploads();
    assert_eq!(
        bind_test_source(&mut fixture, viewport, &bricks, [65, 1, 1], 64),
        Err(GraphError::CapacityExhausted)
    );
    assert_eq!(fixture.graph.brick_uploads(), uploads);
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn ray_stops_reads_display_index_without_changing_alpha_or_reuploading()
-> Result<(), Box<dyn std::error::Error>> {
    use ocelli_render::colour::VolumeRayColour;

    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([1, 1, 1]);
    volume.place(0, &[64])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    // Stored 64 maps to 127.5, so the existing display index is 128.
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(64.0, 255.0))?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;
    let drawn = FrameOutcome::Submitted {
        viewports: 1,
        passes: 1,
    };
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    let baseline = read_pixel(&fixture.context, &texture);
    assert_ray(baseline, 0.25, 0.5);
    let uploads = fixture.graph.brick_uploads();
    let writes = fixture.graph.uploads();
    let submissions = fixture.graph.submissions();
    let invalid = ClipPlane {
        origin_mm: ORIGIN_MM,
        normal: [0.0; 3],
    };
    assert!(matches!(
        fixture.graph.set_volume_ray_appearance(
            &fixture.context,
            row,
            &OpacityTable::preset(OpacityPreset::Ramp),
            VolumeRayColour::Stops,
            &ShadeWeights::unlit(),
            &[invalid]
        ),
        Err(GraphError::ClipZeroNormal)
    ));
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    assert_eq!(
        read_pixel(&fixture.context, &texture).map(f32::to_bits),
        baseline.map(f32::to_bits)
    );
    fixture
        .graph
        .set_volume_ray_colour(&fixture.context, row, VolumeRayColour::Stops)?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    let rgb = read_pixel(&fixture.context, &texture);
    assert_eq!(
        rgb.map(f32::to_bits),
        [0.5_f32, 0.0, 0.0, 0.5].map(f32::to_bits)
    );
    fixture
        .graph
        .set_volume_ray_colour(&fixture.context, row, VolumeRayColour::Stops)?;
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    fixture
        .graph
        .set_volume_ray_colour(&fixture.context, row, VolumeRayColour::Grayscale)?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    assert_eq!(
        read_pixel(&fixture.context, &texture).map(f32::to_bits),
        baseline.map(f32::to_bits)
    );
    assert_eq!(fixture.graph.submissions(), submissions + 2);
    assert_eq!(fixture.graph.brick_uploads(), uploads);
    assert_eq!(fixture.graph.uploads(), writes);
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_draws_both_directions_without_reuploading()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([2, 2, 2]);
    volume.place(0, &[0; 4])?;
    volume.place(1, &[200; 4])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(127.5, 255.0))?;
    let uploads = fixture.graph.brick_uploads();
    let writes = fixture.graph.uploads();
    for (azimuth, colour) in [(0.0, 50.0 / 255.0), (180.0, 100.0 / 255.0)] {
        let camera = VolumeRayCamera::fit(&volume, [1, 1], azimuth, 0.0, [0.0; 2], 1.0)?;
        fixture
            .graph
            .set_volume_ray_camera(&fixture.context, row, camera)?;
        let submissions = fixture.graph.submissions();
        assert_eq!(
            fixture.graph.tick(&fixture.context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        assert_eq!(fixture.graph.submissions(), submissions + 1);
        assert_ray(read_pixel(&fixture.context, &texture), colour, 0.75);
        fixture
            .graph
            .set_volume_ray_camera(&fixture.context, row, camera)?;
        let bad_extent = VolumeRayCamera::fit(&volume, [2, 1], azimuth, 0.0, [0.0; 2], 1.0)?;
        assert!(matches!(
            fixture
                .graph
                .set_volume_ray_camera(&fixture.context, row, bad_extent),
            Err(GraphError::RayCameraUnavailable)
        ));
        assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
        assert_eq!(fixture.graph.submissions(), submissions + 1);
        assert_eq!(fixture.graph.brick_uploads(), uploads);
        assert_eq!(fixture.graph.uploads(), writes);
        assert_ray(read_pixel(&fixture.context, &texture), colour, 0.75);
    }

    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;
    fixture.graph.set_opacity(
        &fixture.context,
        row,
        &OpacityTable::preset(OpacityPreset::Ramp),
    )?;
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let alpha = 200.0_f32 / 255.0;
    assert_ray(read_pixel(&fixture.context, &texture), alpha * alpha, alpha);
    assert_eq!(fixture.graph.brick_uploads(), uploads);
    assert_eq!(fixture.graph.uploads(), writes);
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_lights_diffuse_two_sided_at_fixed_alpha() -> Result<(), Box<dyn std::error::Error>>
{
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([1, 1, 3]);
    volume.place(0, &[100])?;
    volume.place(1, &[255])?;
    volume.place(2, &[0])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(127.5, 255.0))?;
    // Only display 255, the white centre, is opaque, at 0.5, so the near
    // and far centres add nothing to the integral. They are not clipped, so
    // their values still give the centre a -50 per mm gradient along z.
    // F-297: a clipped neighbour now reads modality 0, as the reference does,
    // so clipping them would change the gradient this test is about.
    let mut entries = [0.0_f32; 256];
    if let Some(white) = entries.last_mut() {
        *white = 0.5;
    }
    fixture.graph.set_opacity(
        &fixture.context,
        row,
        &OpacityTable::from_entries(&entries)?,
    )?;
    let uploads = fixture.graph.brick_uploads();
    let writes = fixture.graph.uploads();
    let drawn = FrameOutcome::Submitted {
        viewports: 1,
        passes: 1,
    };
    let diffuse = diffuse_only();
    fixture.graph.set_shade(&fixture.context, row, &diffuse)?;
    // F-297: the reference lights two-sided, so the white centre's -50 per mm
    // gradient is lit from the front and from behind alike.
    for (azimuth, colour) in [(0.0, 0.5), (180.0, 0.5)] {
        let camera = VolumeRayCamera::fit(&volume, [1, 1], azimuth, 0.0, [0.0; 2], 1.0)?;
        fixture
            .graph
            .set_volume_ray_camera(&fixture.context, row, camera)?;
        assert_eq!(fixture.graph.tick(&fixture.context), drawn);
        assert_ray(read_pixel(&fixture.context, &texture), colour, 0.5);
    }
    // At azimuth 90 the light follows the camera onto the x axis, normal to
    // the z gradient, so `|n . light|` is 0 and the colour is 0. A light that
    // ignored the camera would stay on z and give 0.5. The ray crosses the
    // centre along x, whose chord rounds the alpha within 2 ULP of 0.5.
    let side = VolumeRayCamera::fit(&volume, [1, 1], 90.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, side)?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    let lit_side = read_pixel(&fixture.context, &texture);
    assert!(
        within_two_ulp(lit_side[0], 0.0),
        "side colour {}",
        lit_side[0]
    );
    assert!(
        within_two_ulp(lit_side[3], 0.5),
        "side alpha {}",
        lit_side[3]
    );
    let front = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, front)?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    assert_ray(read_pixel(&fixture.context, &texture), 0.5, 0.5);
    let submissions = fixture.graph.submissions();
    fixture.graph.set_shade(&fixture.context, row, &diffuse)?;
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    fixture
        .graph
        .set_shade(&fixture.context, row, &ShadeWeights::unlit())?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    assert_ray(read_pixel(&fixture.context, &texture), 0.5, 0.5);
    assert_eq!(fixture.graph.submissions(), submissions + 1);
    assert_eq!(fixture.graph.brick_uploads(), uploads);
    assert_eq!(fixture.graph.uploads(), writes);
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_keeps_the_rotated_patient_clip_boundary() -> Result<(), Box<dyn std::error::Error>>
{
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([3, 1, 1]);
    volume.origin = Pt::new(10.0, 20.0, 30.0);
    volume.direction = DMat3::from_cols(glam::DVec3::Y, glam::DVec3::Z, glam::DVec3::X);
    // The single slice is 6 mm thick. A 1.5 × 2 × 6 mm extent gives
    // a 6.5 mm fitted diameter and exact half-millimetre ray chords.
    volume.spacing = [0.5, 2.0, 6.0];
    volume
        .levels
        .first_mut()
        .ok_or("expected the base fixture level")?
        .spacing = volume.spacing;
    volume.place(0, &[20, 120, 200])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(127.5, 255.0))?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 90.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;

    // Column centres lie at patient y=20, 20.5 and 21 mm. Both directions
    // keep the middle centre, and F-121 shortens that voxel's segment to
    // the half the plane keeps. Its 0.25 mm chord corrects to
    // `1 - sqrt(1/2)` against the 0.5 mm reference. The full 0.5 mm chord
    // stays at alpha 0.5.
    let half = 0.5_f32.powf(0.5);
    let partial = 1.0 - half;
    let plus = (120.0_f32 / 255.0) * partial + (1.0 - partial) * (200.0_f32 / 255.0) * 0.5;
    let minus = (20.0_f32 / 255.0) * 0.5 + (1.0 - 0.5) * (120.0_f32 / 255.0) * partial;
    let alpha = 0.5 + 0.5 * partial;
    for (direction_y, colour) in [(1.0, plus), (-1.0, minus)] {
        let plane = ClipPlane {
            origin_mm: [10.0, 20.5, 30.0],
            normal: [0.0, direction_y, 0.0],
        };
        fixture
            .graph
            .set_clip_planes(&fixture.context, row, &[plane])?;
        assert_eq!(
            fixture.graph.tick(&fixture.context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        assert_ray(read_pixel(&fixture.context, &texture), colour, alpha);
    }
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_corner_ties_have_no_zero_length_neighbours()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([2, 1, 2]);
    volume.place(0, &[255, 0])?;
    volume.place(1, &[0, 255])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(127.5, 255.0))?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 45.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let expected = 1.0_f32 - 0.5_f32.powf(2.0 * std::f32::consts::SQRT_2);
    let pixel = read_pixel(&fixture.context, &texture);
    assert_ray(pixel, expected, pixel[0]);
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_signed_samples_do_not_zero_extend() -> Result<(), Box<dyn std::error::Error>> {
    let dims = [1, 1, 1];
    for (kind, first, colour) in [(VoxelKind::I16, -32_768, 0.0), (VoxelKind::U16, 0, 0.5)] {
        let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
        let mut volume = empty_volume(dims);
        volume.voxel = kind;
        volume.data = VoxelStore::new(dims, kind);
        volume.place(0, &u16::MAX.to_le_bytes())?;
        let route = StoredRoute::Tabled {
            first,
            count: 65_536,
        };
        let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(0.0, 2.0))?;
        let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
        fixture
            .graph
            .set_volume_ray_camera(&fixture.context, row, camera)?;
        assert_eq!(
            fixture.graph.tick(&fixture.context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        assert_ray(read_pixel(&fixture.context, &texture), colour, 0.5);
    }
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn volume_camera_walks_through_an_absent_brick_without_accumulating_it()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    // The first 128-slice U8 brick is absent. Only the last 1-slice brick
    // is ready. Sampling synthetic zero in the missing brick would consume
    // the transmittance before the last actual sample and turn it black.
    let mut volume = empty_volume([1, 1, 129]);
    volume.place(128, &[255])?;
    assert_eq!(volume.ready_bricks(), vec![[0, 0, 1]]);
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let (row, texture) = camera_row(&mut fixture, &volume, route, &exact_chain(127.5, 255.0))?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(read_pixel(&fixture.context, &texture), 0.5, 0.5);
    let key = key_at(1, [0, 0, 1]);
    fixture.graph.release_unused_volume_ray_bricks(VolumeId(1));
    assert!(fixture.graph.brick_texture(&key).is_some());
    fixture.graph.remove(row)?;
    fixture.graph.release_unused_volume_ray_bricks(VolumeId(1));
    assert!(fixture.graph.brick_texture(&key).is_none());
    Ok(())
}

fn place_pair(first: u8, second: u8) -> Volume {
    let mut volume = empty_volume([1, 1, 2]);
    assert!(volume.place(0, &[first]).is_ok());
    assert!(volume.place(1, &[second]).is_ok());
    volume
}

fn draw_ray(from_far: bool, samples: (u8, u8), flags: [u32; 2]) -> Option<[f32; 4]> {
    draw_ray_table(from_far, samples, flags, None)
}

fn draw_ray_table(
    from_far: bool,
    samples: (u8, u8),
    flags: [u32; 2],
    table: Option<&OpacityTable>,
) -> Option<[f32; 4]> {
    let mut fixture = open_ray()?;
    let volume = place_pair(samples.0, samples.1);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 1);
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &flags,
                    sampled_limit: fixture.limit,
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    if let Some(table) = table {
        let before = fixture.graph.brick_uploads();
        assert!(
            fixture
                .graph
                .set_opacity(&fixture.context, viewport, table)
                .is_ok()
        );
        assert_eq!(fixture.graph.brick_uploads(), before);
    }
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let pixel = read_pixel(&fixture.context, &texture);
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    Some(pixel)
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_replaced_brick_is_sampled_without_a_rebind() {
    // PS3.3 C.11.2.1.3.2 LINEAR_EXACT, centre 127.5, width 255.
    // Stored 0 maps to display 0. Stored 255 maps to display 255.
    // Flat opacity is 0.5. Front to back accumulates
    // `(1 - A) * colour * alpha` and `(1 - A) * alpha`.
    // Near 0 and far 255: colour `0.5 * 1 * 0.5 = 0.25`, alpha `0.75`.
    // Both 255: colour `0.5 + 0.5 * 0.5 = 0.75`, alpha `0.75`.
    let Some(mut fixture) = open_ray() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut volume = place_pair(0, 255);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let ready = volume.ready_bricks();
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    let source = VolumeRaySource {
        bricks: &bricks,
        time: 0,
        edge: volume.brick_grid().edge,
        dims: volume.dims,
        flags: &[1, 1],
        sampled_limit: fixture.limit,
        spacing_mm: [1.0, 1.0, 1.0],
        origin_mm: ORIGIN_MM,
        direction: IDENTITY_DIRECTION,
        residency_capacity: 0,
        depth_mm: None,
        opacity_reference_step_mm: reference_step(spacing_of(&volume)),
    };
    assert!(
        fixture
            .graph
            .bind_volume_ray(&fixture.context, &fixture.adapter, viewport, source)
            .is_ok()
    );
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(read_pixel(&fixture.context, &texture), 0.25, 0.75);
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    assert!(volume.place(0, &[255]).is_ok());
    let before = fixture.graph.brick_uploads();
    let replaced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    let Ok(report) = replaced else {
        unreachable!("a replaced present slice is still a ready brick");
    };
    assert_eq!(report.uploaded, 1);
    assert_eq!(fixture.graph.brick_uploads(), before + 1);
    // F-122. A resident key keeps its atlas cell, so the binding stays and the
    // next tick redraws the new bytes without another bind.
    let dirt = fixture
        .graph
        .dirty(viewport)
        .unwrap_or(ocelli_render::Dirty::default());
    assert!(dirt.data);
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(read_pixel(&fixture.context, &texture), 0.75, 0.75);
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    // A rebind is not required, but it still reads the same cell and frame.
    let source = VolumeRaySource {
        bricks: &bricks,
        time: 0,
        edge: volume.brick_grid().edge,
        dims: volume.dims,
        flags: &[1, 1],
        sampled_limit: fixture.limit,
        spacing_mm: [1.0, 1.0, 1.0],
        origin_mm: ORIGIN_MM,
        direction: IDENTITY_DIRECTION,
        residency_capacity: 0,
        depth_mm: None,
        opacity_reference_step_mm: reference_step(spacing_of(&volume)),
    };
    assert!(
        fixture
            .graph
            .bind_volume_ray(&fixture.context, &fixture.adapter, viewport, source)
            .is_ok()
    );
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(read_pixel(&fixture.context, &texture), 0.75, 0.75);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn two_resident_steps_match_the_integral() {
    let Some(pixel) = draw_ray(false, (0, 200), [1, 1]) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, both_resident(), 0.75);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn an_absent_step_is_skipped() {
    // Both texels are 200. The flag, not the stored zero, is what skips step 0.
    let Some(pixel) = draw_ray(false, (200, 200), [0, 1]) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_resident_colour(), 0.5);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_far_end_is_the_first_sample() {
    let Some(pixel) = draw_ray(true, (0, 200), [1, 1]) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_resident_colour(), 0.75);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn two_ready_bricks_both_contribute() {
    // Dims z is 129, so the edge of 128 makes two bricks. Slice 0 is 100 in
    // the first brick. Slice 128 is 200 in the second. Every other slice is
    // 0 and its flag is 0, so only those two steps enter the integral.
    let Some(mut fixture) = open_ray() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let mut volume = empty_volume([1, 1, 129]);
    for z in 0..129 {
        let byte = match z {
            0 => 100,
            128 => 200,
            _ => 0,
        };
        assert!(volume.place(z, &[byte]).is_ok());
    }
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 2);
    let Some(near) = ready.first().copied() else {
        unreachable!("two ready bricks");
    };
    let Some(far) = ready.get(1).copied() else {
        unreachable!("two ready bricks");
    };
    let near_key = key_at(1, near);
    let far_key = key_at(1, far);
    let bricks = [
        VolumeBrick {
            key: near_key,
            coord: near,
        },
        VolumeBrick {
            key: far_key,
            coord: far,
        },
    ];
    let mut flags = vec![0u32; 129];
    let Some(first) = flags.first_mut() else {
        unreachable!("129 flags");
    };
    *first = 1;
    let Some(last) = flags.get_mut(128) else {
        unreachable!("129 flags");
    };
    *last = 1;
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &flags,
                    sampled_limit: fixture.limit,
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(
        read_pixel(&fixture.context, &texture),
        two_brick_colour(),
        0.75,
    );
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn ramp_opacity_matches_the_display_fraction() {
    let table = OpacityTable::preset(OpacityPreset::Ramp);
    let Some(pixel) = draw_ray_table(false, (0, 200), [0, 1], Some(&table)) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let alpha = 200.0_f32 / 255.0;
    assert_ray(pixel, one_step_colour(alpha), alpha);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn set_opacity_does_not_upload_bricks() {
    let Some(mut fixture) = open_ray() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let volume = place_pair(0, 200);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let ready = volume.ready_bricks();
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &[0, 1],
                    sampled_limit: fixture.limit,
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    let before = fixture.graph.brick_uploads();
    let flat = OpacityTable::preset(OpacityPreset::Flat);
    assert!(
        fixture
            .graph
            .set_opacity(&fixture.context, viewport, &flat)
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    let ramp = OpacityTable::preset(OpacityPreset::Ramp);
    assert!(
        fixture
            .graph
            .set_opacity(&fixture.context, viewport, &ramp)
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert!(
        fixture
            .graph
            .set_opacity(&fixture.context, viewport, &ramp)
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let alpha = 200.0_f32 / 255.0;
    assert_ray(
        read_pixel(&fixture.context, &texture),
        one_step_colour(alpha),
        alpha,
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
}

/// PS3.3 C.11.2.1.3.2 LINEAR_EXACT, centre 127.5, width 255, output 0 to 255.
/// Stored 200 displays as 200. Flat opacity is 0.5. One front-to-back step
/// from clear is `(200/255) * 0.5`. Unlit shade is 1, so that product stays.
/// Ambient 0 and diffuse 1 with the light along the gradient is also shade 1.
/// The same weights with the light against the gradient are also shade 1,
/// because the reference lights two-sided, F-297. A zero gradient uses the ambient
/// weight alone: ambient 0.5 gives `(200/255) * 0.5 * 0.5`.
#[test]
fn unlit_weights_keep_the_flat_product() {
    let weights = ShadeWeights::unlit();
    assert_eq!(weights.ambient().to_bits(), 1.0_f32.to_bits());
    assert_eq!(weights.diffuse().to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        one_step_colour(0.5).to_bits(),
        ((200.0_f32 / 255.0) * 0.5).to_bits()
    );
}

#[test]
fn centre_gradient_of_100_200_300_is_one_hundred_per_millimetre() {
    // Index increases toward the far end. Spacing is 1 mm.
    // (sample at +1) minus (sample at -1), divided by 2.
    let against = (300.0_f32 - 100.0_f32) / 2.0;
    assert_eq!(against.to_bits(), 100.0_f32.to_bits());
    let along = (100.0_f32 - 300.0_f32) / 2.0;
    assert_eq!(along.to_bits(), (-100.0_f32).to_bits());
    let weights = match ShadeWeights::from_weights(0.0, 1.0) {
        Ok(weights) => weights,
        Err(_) => unreachable!("0 and 1 are in range"),
    };
    assert_eq!(weights.ambient().to_bits(), 0.0_f32.to_bits());
    assert_eq!(weights.diffuse().to_bits(), 1.0_f32.to_bits());
    // Dot 1 leaves the VOI colour. The pixel is still the one-step product.
    assert_eq!(
        (one_step_colour(0.5) * 1.0).to_bits(),
        one_step_colour(0.5).to_bits()
    );
    // Dot -1 is lit two-sided, F-297: `|-1|` leaves the same one-step product.
    assert_eq!(
        (one_step_colour(0.5) * (-1.0_f32).abs()).to_bits(),
        one_step_colour(0.5).to_bits()
    );
    let ambient = match ShadeWeights::from_weights(0.5, 1.0) {
        Ok(weights) => weights.ambient(),
        Err(_) => unreachable!("0.5 and 1 are in range"),
    };
    assert_eq!(
        ((200.0_f32 / 255.0) * ambient * 0.5).to_bits(),
        ((200.0_f32 / 255.0) * 0.25).to_bits()
    );
}

#[test]
fn a_bad_shade_weight_leaves_the_previous_one() {
    let previous = ShadeWeights::unlit();
    assert!(matches!(
        ShadeWeights::from_weights(f32::NAN, 0.0),
        Err(ShadeError::NotFinite)
    ));
    assert!(matches!(
        ShadeWeights::from_weights(0.0, f32::INFINITY),
        Err(ShadeError::NotFinite)
    ));
    assert!(matches!(
        ShadeWeights::from_weights(1.1, 0.0),
        Err(ShadeError::OutOfRange)
    ));
    assert!(matches!(
        ShadeWeights::from_weights(-0.1, 1.0),
        Err(ShadeError::OutOfRange)
    ));
    assert_eq!(previous.ambient().to_bits(), 1.0_f32.to_bits());
    assert_eq!(previous.diffuse().to_bits(), 0.0_f32.to_bits());
}

#[test]
fn cpu_shade_is_unavailable_before_a_sample() {
    assert!(matches!(
        volume_ray_admission(Tier::Cpu, 1, 16),
        Err(GraphError::TierCUnavailable)
    ));
}

fn u16_line(samples: [u16; 3]) -> Volume {
    let dims = [1, 1, 3];
    let mut volume = Volume {
        dims,
        spacing: [1.0, 1.0, 1.0],
        origin: Pt::<World>::new(0.0, 0.0, 0.0),
        direction: DMat3::IDENTITY,
        voxel: VoxelKind::U16,
        data: VoxelStore::new(dims, VoxelKind::U16),
        levels: vec![Level {
            dims,
            spacing: [1.0, 1.0, 1.0],
            offset: 0,
        }],
        present: SlicePresence::new(dims[2]),
        order: Vec::new(),
    };
    for (index, sample) in samples.iter().copied().enumerate() {
        let Ok(z) = u32::try_from(index) else {
            unreachable!("three slices");
        };
        assert!(volume.place(z, &sample.to_le_bytes()).is_ok());
    }
    volume
}

fn draw_centre(samples: [u16; 3], weights: Option<&ShadeWeights>) -> Option<[f32; 4]> {
    let mut fixture = open_ray()?;
    let volume = u16_line(samples);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 1);
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &[0, 1, 0],
                    sampled_limit: fixture.limit,
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    if let Some(weights) = weights {
        let before = fixture.graph.brick_uploads();
        assert!(
            fixture
                .graph
                .set_shade(&fixture.context, viewport, weights)
                .is_ok()
        );
        assert_eq!(fixture.graph.brick_uploads(), before);
    }
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    Some(read_pixel(&fixture.context, &texture))
}

fn diffuse_only() -> ShadeWeights {
    match ShadeWeights::from_weights(0.0, 1.0) {
        Ok(weights) => weights,
        Err(_) => unreachable!("0 and 1 are in range"),
    }
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn unlit_shade_keeps_the_flat_integral() {
    // 100, 200, 300 points the gradient at the far end, against the light.
    // Unlit, so the gradient direction cannot change this pixel.
    let Some(pixel) = draw_centre([100, 200, 300], None) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_step_colour(0.5), 0.5);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn light_along_the_gradient_keeps_the_voi_product() {
    // 300, 200, 100 points the gradient at the near end, along the light.
    // Shade is 1, so the pixel matches the unlit one-step product.
    let weights = diffuse_only();
    let Some(pixel) = draw_centre([300, 200, 100], Some(&weights)) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_step_colour(0.5), 0.5);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn light_against_the_gradient_lights_two_sided() {
    let Some(mut fixture) = open_ray() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let volume = u16_line([100, 200, 300]);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let weights = diffuse_only();
    assert!(matches!(
        fixture
            .graph
            .set_shade(&fixture.context, viewport, &weights),
        Err(GraphError::RayUnavailable)
    ));
    let ready = volume.ready_bricks();
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    let before = fixture.graph.brick_uploads();
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &[0, 1, 0],
                    sampled_limit: fixture.limit,
                    spacing_mm: [1.0, 1.0, 1.0],
                    origin_mm: ORIGIN_MM,
                    direction: IDENTITY_DIRECTION,
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert!(
        fixture
            .graph
            .set_shade(&fixture.context, viewport, &weights)
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    // F-297: `|n . light|` is 1 from behind as from the front.
    assert_ray(
        read_pixel(&fixture.context, &texture),
        one_step_colour(0.5),
        0.5,
    );
    assert!(
        fixture
            .graph
            .set_shade(&fixture.context, viewport, &weights)
            .is_ok()
    );
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    assert_eq!(fixture.graph.brick_uploads(), before);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_zero_gradient_uses_the_ambient_weight() {
    let weights = match ShadeWeights::from_weights(0.5, 1.0) {
        Ok(weights) => weights,
        Err(_) => unreachable!("0.5 and 1 are in range"),
    };
    let Some(pixel) = draw_centre([200, 200, 200], Some(&weights)) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, (200.0_f32 / 255.0) * 0.25, 0.5);
}

/// Bind one level's single brick and draw the same physical view through it.
///
/// The fixture is `4 x 4 x 4` at 1 mm, level 1 is `2 x 2 x 2` at 2 mm, so
/// the sampled level's minimum spacing really changes from 1 mm to 2 mm.
/// A shader that divides by the sampled level's minimum spacing therefore
/// gives 3/4 at level 1 where the level-zero reference gives 15/16.
fn draw_level(
    fixture: &mut RayFixture,
    volume: &Volume,
    viewport: ViewportId,
    texture: &wgpu::Texture,
    level: u32,
    clip: &[ClipPlane],
    opacity: &OpacityTable,
) -> Result<[f32; 4], Box<dyn std::error::Error>> {
    let geometry = *volume.level(level)?;
    let level0_origin = volume.level_voxel_to_level0(level, [0.0, 0.0, 0.0])?;
    let origin = volume.voxel_world(level0_origin);
    let origin_mm = [origin.x, origin.y, origin.z];
    let key = BrickKey {
        volume: VolumeId(1),
        time: 0,
        level,
        brick: [0, 0, 0],
    };
    if fixture.graph.brick_texture(&key).is_none() {
        fixture
            .graph
            .upload_brick(
                &fixture.context,
                &fixture.adapter,
                key,
                volume.cut_level_brick(level, [0, 0, 0])?,
            )
            .map_err(|(_, error)| error)?;
    }
    let bricks = [VolumeBrick {
        key,
        coord: [0, 0, 0],
    }];
    let flags = vec![0; usize::try_from(geometry.dims[2])?];
    fixture.graph.bind_volume_ray(
        &fixture.context,
        &fixture.adapter,
        viewport,
        VolumeRaySource {
            bricks: &bricks,
            time: 0,
            edge: volume.brick_grid_at(level)?.edge,
            dims: geometry.dims,
            flags: &flags,
            sampled_limit: fixture.limit,
            spacing_mm: geometry.spacing.map(ocelli_viewport::view::f32_from_f64),
            origin_mm,
            direction: direction_of(volume),
            residency_capacity: 0,
            depth_mm: None,
            opacity_reference_step_mm: 1.0,
        },
    )?;
    let camera = VolumeRayCamera::fit(volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?
        .at_level(geometry.dims, geometry.spacing, origin_mm)
        .ok_or("the level camera rebase was refused")?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, viewport, camera)?;
    fixture.graph.set_volume_ray_appearance(
        &fixture.context,
        viewport,
        opacity,
        ocelli_render::colour::VolumeRayColour::Grayscale,
        &ShadeWeights::unlit(),
        clip,
    )?;
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    Ok(read_pixel(&fixture.context, texture))
}

/// F-121, AC2. Level 0 is four 1 mm segments at alpha 0.5, so
/// `1 - 0.5^4 = 15/16`. Level 1 is two 2 mm segments corrected against the
/// level-zero 1 mm reference: each alpha is `1 - 0.5^2 = 3/4`, so
/// `1 - (1/4)^2 = 15/16`. A clip keeping 3 mm leaves one 2 mm segment
/// (3/4) and one 1 mm segment (1/2), so `1 - (1/4)(1/2) = 7/8`.
/// HLD section 30.1, `alpha' = 1 - (1 - alpha)^(ds / ds_ref)`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn adaptive_level_one_uses_the_level_zero_reference_step() -> Result<(), Box<dyn std::error::Error>>
{
    let mut fixture = open_ray().ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([4, 4, 4]);
    for z in 0..4 {
        volume.place(z, &[200; 16])?;
    }
    assert_eq!(volume.append_level([2, 2, 2], &[200; 8])?, 1);
    fixture
        .graph
        .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume)?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        route,
    )?;
    let flat = OpacityTable::preset(OpacityPreset::Flat);
    let colour = (200.0_f32 / 255.0) * (15.0 / 16.0);
    let zero = OpacityTable::from_entries(&[0.0; 256])?;
    let full = OpacityTable::from_entries(&[1.0; 256])?;
    // The same physical 4 mm support through level 0 and level 1. A
    // level-local reference gives 3/4 at level 1, so the comparison is the
    // assertion that rejects it.
    let level0 = draw_level(&mut fixture, &volume, viewport, &texture, 0, &[], &flat)?;
    assert_ray(level0, colour, 15.0 / 16.0);
    let level1 = draw_level(&mut fixture, &volume, viewport, &texture, 1, &[], &flat)?;
    assert_ray(level1, colour, 15.0 / 16.0);
    assert_same_ray(level0, level1);
    // Zero and full opacity are controls the correction must leave alone.
    assert_ray(
        draw_level(&mut fixture, &volume, viewport, &texture, 1, &[], &zero)?,
        0.0,
        0.0,
    );
    assert_ray(
        draw_level(&mut fixture, &volume, viewport, &texture, 1, &[], &full)?,
        200.0 / 255.0,
        1.0,
    );
    // A +Z face at 2.5 mm keeps 3 mm of the 4 mm support.
    let clip = [ClipPlane {
        origin_mm: [0.0, 0.0, 2.5],
        normal: [0.0, 0.0, -1.0],
    }];
    let cut = (200.0_f32 / 255.0) * (7.0 / 8.0);
    assert_ray(
        draw_level(&mut fixture, &volume, viewport, &texture, 0, &clip, &flat)?,
        cut,
        7.0 / 8.0,
    );
    assert_ray(
        draw_level(&mut fixture, &volume, viewport, &texture, 1, &clip, &flat)?,
        cut,
        7.0 / 8.0,
    );
    // Noncentral crossings, both signs. A plane at 2.0 mm keeps half of
    // level 1's second 2 mm voxel, whose centre at 2.5 mm is clipped. A
    // plane at 1.0 mm keeps half of the first. Both leave one full 2 mm
    // segment (3/4) and one half segment (1 - sqrt(1/2)), so
    // `1 - (1/4) * sqrt(1/2)` at either level. A centre test would drop
    // the partial voxel entirely and give 3/4.
    let partial = 1.0 - 0.25 * 0.5_f32.powf(0.5);
    let colour = (200.0_f32 / 255.0) * partial;
    for plane in [
        ClipPlane {
            origin_mm: [0.0, 0.0, 2.0],
            normal: [0.0, 0.0, -1.0],
        },
        ClipPlane {
            origin_mm: [0.0, 0.0, 1.0],
            normal: [0.0, 0.0, 1.0],
        },
    ] {
        let planes = [plane];
        let level0 = draw_level(&mut fixture, &volume, viewport, &texture, 0, &planes, &flat)?;
        let level1 = draw_level(&mut fixture, &volume, viewport, &texture, 1, &planes, &flat)?;
        assert_ray(level0, colour, partial);
        assert_ray(level1, colour, partial);
        assert_same_ray(level0, level1);
    }
    // A plane that keeps none of the ray contributes nothing even at full
    // opacity, where the correction is skipped.
    let none = [ClipPlane {
        origin_mm: [0.0, 0.0, -1.0],
        normal: [0.0, 0.0, -1.0],
    }];
    assert_ray(
        draw_level(&mut fixture, &volume, viewport, &texture, 1, &none, &full)?,
        0.0,
        0.0,
    );
    Ok(())
}

/// F-121. The level-zero reference step a single-level producer supplies,
/// the minimum spacing the shader used before this story.
fn reference_step(spacing: [f32; 3]) -> f32 {
    spacing.iter().copied().fold(f32::INFINITY, f32::min)
}

fn spacing_of(volume: &Volume) -> [f32; 3] {
    [
        ocelli_viewport::view::f32_from_f64(volume.spacing[0]),
        ocelli_viewport::view::f32_from_f64(volume.spacing[1]),
        ocelli_viewport::view::f32_from_f64(volume.spacing[2]),
    ]
}

fn direction_of(volume: &Volume) -> [[f64; 3]; 3] {
    let column = |axis: glam::DVec3| [axis.x, axis.y, axis.z];
    [
        column(volume.direction.col(0)),
        column(volume.direction.col(1)),
        column(volume.direction.col(2)),
    ]
}

fn clip_samples(samples: &[u8], spacing_z: f64) -> Volume {
    let count = u32::try_from(samples.len()).unwrap_or(0);
    let mut volume = empty_volume([1, 1, count]);
    volume.spacing = [1.0, 1.0, spacing_z];
    if let Some(level) = volume.levels.first_mut() {
        level.spacing = volume.spacing;
    }
    for (index, sample) in samples.iter().copied().enumerate() {
        let Ok(z) = u32::try_from(index) else {
            unreachable!("slice index");
        };
        assert!(volume.place(z, &[sample]).is_ok());
    }
    volume
}

fn draw_clip(samples: &[u8], spacing_z: f64, planes: Option<&[ClipPlane]>) -> Option<[f32; 4]> {
    let mut fixture = open_ray()?;
    let volume = clip_samples(samples, spacing_z);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 1);
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    let flags = vec![1_u32; samples.len()];
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &flags,
                    sampled_limit: fixture.limit,
                    spacing_mm: spacing_of(&volume),
                    origin_mm: [volume.origin.x, volume.origin.y, volume.origin.z],
                    direction: direction_of(&volume),
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    if let Some(planes) = planes {
        let before = fixture.graph.brick_uploads();
        assert!(
            fixture
                .graph
                .set_clip_planes(&fixture.context, viewport, planes)
                .is_ok()
        );
        assert_eq!(fixture.graph.brick_uploads(), before);
        assert_eq!(volume.ready_bricks().len(), 1);
    }
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    Some(read_pixel(&fixture.context, &texture))
}

#[test]
fn no_planes_keep_the_two_step_colour() {
    // Stored 200, LINEAR_EXACT centre 127.5 width 255, displays as 200.
    // Flat alpha is 0.5. The first step adds `0.5 * colour`. The second adds
    // half of that again. `0.75 * 200/255` is `150/255`.
    let colour = 200.0_f32 / 255.0;
    let two = colour * 0.5 + (1.0 - 0.5) * (colour * 0.5);
    assert_eq!(two.to_bits(), (150.0_f32 / 255.0).to_bits());
    assert_eq!(
        one_step_colour(0.5).to_bits(),
        (100.0_f32 / 255.0).to_bits()
    );
}

#[test]
fn cpu_clip_is_unavailable_before_a_sample() {
    assert!(matches!(
        volume_ray_admission(Tier::Cpu, 1, 16),
        Err(GraphError::TierCUnavailable)
    ));
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn no_planes_keep_both_resident_samples() {
    let Some(pixel) = draw_clip(&[200, 200], 10.0, None) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, (200.0_f32 / 255.0) * 0.75, 0.75);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_plane_keeps_only_the_sample_past_five_millimetres() {
    let plane = ClipPlane {
        origin_mm: [0.0, 0.0, 5.0],
        normal: [0.0, 0.0, 1.0],
    };
    let Some(pixel) = draw_clip(&[200, 200], 10.0, Some(&[plane])) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_step_colour(0.5), 0.5);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_sample_on_the_plane_stays_in_the_integral() {
    let plane = ClipPlane {
        origin_mm: [0.0, 0.0, 0.0],
        normal: [0.0, 0.0, 1.0],
    };
    let Some(pixel) = draw_clip(&[200], 1.0, Some(&[plane])) else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    assert_ray(pixel, one_step_colour(0.5), 0.5);
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_refused_plane_list_keeps_the_clipped_colour() {
    let Some(mut fixture) = open_ray() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let volume = clip_samples(&[200, 200], 10.0);
    let synced =
        fixture
            .graph
            .sync_volume(&fixture.context, &fixture.adapter, VolumeId(1), &volume);
    assert!(synced.is_ok());
    let chain = exact_chain(127.5, 255.0);
    let (view, texture) = target(fixture.context.device());
    let source = dummy_source(fixture.context.device());
    let viewport = match fixture.graph.register(
        &fixture.context,
        view,
        source,
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: params(&chain),
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
    ) {
        Ok(id) => id,
        Err(_) => unreachable!("one viewport fits"),
    };
    let plane = ClipPlane {
        origin_mm: [0.0, 0.0, 5.0],
        normal: [0.0, 0.0, 1.0],
    };
    assert!(matches!(
        fixture
            .graph
            .set_clip_planes(&fixture.context, viewport, &[plane]),
        Err(GraphError::RayUnavailable)
    ));
    let ready = volume.ready_bricks();
    assert_eq!(ready.len(), 1);
    let Some(coord) = ready.first().copied() else {
        unreachable!("one ready brick");
    };
    let key = key_at(1, coord);
    let bricks = [VolumeBrick { key, coord }];
    let before = fixture.graph.brick_uploads();
    assert!(
        fixture
            .graph
            .bind_volume_ray(
                &fixture.context,
                &fixture.adapter,
                viewport,
                VolumeRaySource {
                    bricks: &bricks,
                    time: 0,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &[1, 1],
                    sampled_limit: fixture.limit,
                    spacing_mm: spacing_of(&volume),
                    origin_mm: [volume.origin.x, volume.origin.y, volume.origin.z],
                    direction: direction_of(&volume),
                    residency_capacity: 0,
                    depth_mm: None,
                    opacity_reference_step_mm: reference_step(spacing_of(&volume)),
                },
            )
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert!(
        fixture
            .graph
            .set_clip_planes(&fixture.context, viewport, &[plane])
            .is_ok()
    );
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert_eq!(volume.ready_bricks().len(), 1);
    assert_eq!(
        fixture.graph.tick(&fixture.context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_ray(
        read_pixel(&fixture.context, &texture),
        one_step_colour(0.5),
        0.5,
    );
    let mut seven = Vec::new();
    for _ in 0..7 {
        seven.push(plane);
    }
    assert!(matches!(
        fixture
            .graph
            .set_clip_planes(&fixture.context, viewport, &seven),
        Err(GraphError::ClipCount)
    ));
    assert!(matches!(
        fixture.graph.set_clip_planes(
            &fixture.context,
            viewport,
            &[ClipPlane {
                origin_mm: [f64::NAN, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
            }],
        ),
        Err(GraphError::ClipNotFinite)
    ));
    assert!(matches!(
        fixture.graph.set_clip_planes(
            &fixture.context,
            viewport,
            &[ClipPlane {
                origin_mm: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 0.0],
            }],
        ),
        Err(GraphError::ClipZeroNormal)
    ));
    assert_eq!(fixture.graph.brick_uploads(), before);
    assert!(
        fixture
            .graph
            .set_clip_planes(&fixture.context, viewport, &[plane])
            .is_ok()
    );
    assert_eq!(fixture.graph.tick(&fixture.context), FrameOutcome::Noop);
    assert_eq!(fixture.graph.brick_uploads(), before);
}

#[test]
fn solid_surface_depth_tracks_the_camera_not_patient_z() -> Result<(), VolumeRayCameraError> {
    let volume = empty_volume([4, 3, 2]);
    let low = Pt::new(10.0, 20.0, 30.0);
    let high = Pt::new(14.0, 24.0, 32.0);
    // Extent lengths 4, 4 and 2 mm give a 6 mm enclosing diameter.
    // A 12 by 6 target fits this at one millimetre per device pixel.
    let first = VolumeRayCamera::fit(&volume, [12, 6], 0.0, 0.0, [0.0, 0.0], 1.0)?
        .fit_solid_surface(low, high)?;
    let turned = VolumeRayCamera::fit(&volume, [12, 6], 180.0, 0.0, [0.0, 0.0], 1.0)?
        .fit_solid_surface(low, high)?;
    assert_eq!(first.pivot, Pt::new(12.0, 22.0, 31.0));
    assert_eq!(turned.pivot, first.pivot);
    let [
        [right_x, _, _, _],
        [_, up_y, _, _],
        [_, _, forward_z, depth_origin],
    ] = first.clip_rows;
    let [
        [turned_x, _, _, _],
        [_, turned_y, _, _],
        [_, _, turned_z, turned_origin],
    ] = turned.clip_rows;
    assert!(within_two_ulp(right_x, 1.0 / 6.0));
    assert!(within_two_ulp(up_y, -1.0 / 3.0));
    assert!(within_two_ulp(turned_x, -1.0 / 6.0));
    assert_eq!(turned_y.to_bits(), up_y.to_bits());
    let forward_near = depth_origin - forward_z;
    let forward_far = depth_origin + forward_z;
    let reversed_near = turned_origin + turned_z;
    let reversed_far = turned_origin - turned_z;
    assert!(forward_near > 0.0 && forward_far < 1.0);
    assert!(forward_near < forward_far && reversed_near < reversed_far);
    assert!(within_two_ulp(forward_near, reversed_near));
    assert!(within_two_ulp(forward_far, reversed_far));

    let panned = VolumeRayCamera::fit(&volume, [12, 6], 0.0, 0.0, [1.0, -1.0], 2.0)?
        .fit_solid_surface(low, high)?;
    let [[x, _, _, pan_x], [_, y, _, pan_y], [_, _, z, origin]] = panned.clip_rows;
    assert!(within_two_ulp(x, 1.0 / 3.0));
    assert!(within_two_ulp(y, -2.0 / 3.0));
    assert!(within_two_ulp(pan_x, -1.0 / 3.0));
    assert!(within_two_ulp(pan_y, -2.0 / 3.0));
    assert_eq!(
        [z, origin].map(f32::to_bits),
        [forward_z, depth_origin].map(f32::to_bits)
    );
    assert_eq!(panned.pivot, first.pivot);
    Ok(())
}

#[test]
fn solid_surface_camera_refuses_unusable_bounds() -> Result<(), VolumeRayCameraError> {
    let volume = empty_volume([4, 3, 2]);
    let camera = VolumeRayCamera::fit(&volume, [12, 6], 0.0, 0.0, [0.0, 0.0], 1.0)?;
    let point = Pt::new(1.0, 2.0, 3.0);
    assert_eq!(
        camera.fit_solid_surface(point, point),
        Err(VolumeRayCameraError::SurfaceBounds)
    );
    assert_eq!(
        camera.fit_solid_surface(point, Pt::new(0.0, 4.0, 5.0)),
        Err(VolumeRayCameraError::SurfaceBounds)
    );
    assert_eq!(
        camera.fit_solid_surface(point, Pt::new(f64::INFINITY, 4.0, 5.0)),
        Err(VolumeRayCameraError::SurfaceBounds)
    );
    Ok(())
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn solid_surface_gpu_depth_exchanges_opaque_faces_after_orbit()
-> Result<(), Box<dyn std::error::Error>> {
    let (_, context) = session().ok_or("expected a real GPU adapter")?;
    let (target, texture) = target(context.device());
    let pipeline = ocelli_render::SolidSurfacePipeline::new(context.device(), texture.format());
    let low = Pt::new(-1.0, -1.0, 30.0);
    let high = Pt::new(1.0, 1.0, 32.0);
    let red = [low, Pt::new(1.0, -1.0, 30.0), Pt::new(0.0, 1.0, 30.0)];
    let green = [
        Pt::new(-1.0, -1.0, 32.0),
        Pt::new(1.0, -1.0, 32.0),
        Pt::new(0.0, 1.0, 32.0),
    ];
    let mesh = |vertices, linear_rgb| ocelli_render::SolidSurfaceMesh {
        vertices,
        triangles: &[[0, 1, 2]],
        linear_rgb,
    };
    let volume = empty_volume([4, 3, 2]);
    let fit = |degrees| {
        VolumeRayCamera::fit(&volume, [1, 1], degrees, 0.0, [0.0; 2], 1.0)?
            .fit_solid_surface(low, high)
    };
    let initial = fit(0.0)?;
    // Keep the draw order fixed. The green triangle is submitted last
    // even when it is farther away than the opaque red triangle.
    let row = pipeline.stage(
        context.device(),
        &initial,
        &[mesh(&red, [1.0, 0.0, 0.0]), mesh(&green, [0.0, 1.0, 0.0])],
        4096,
    )?;
    let retained = row.retained_bytes();
    for (degrees, expected) in [
        (0.0, [1.0_f32, 0.0, 0.0, 1.0]),
        (180.0, [0.0, 1.0, 0.0, 1.0]),
    ] {
        row.set_camera(context.queue(), &fit(degrees)?)?;
        let mut encoder = context
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        pipeline.encode(&mut encoder, &target, &row);
        context.queue().submit(std::iter::once(encoder.finish()));
        assert_eq!(
            read_pixel(&context, &texture).map(f32::to_bits),
            expected.map(f32::to_bits)
        );
        assert_eq!(row.retained_bytes(), retained);
    }
    Ok(())
}

#[test]
fn solid_surface_graph_pipeline_is_opaque_on_gpu_tiers_only() {
    for (tier, available) in [(Tier::A, true), (Tier::B, true), (Tier::Cpu, false)] {
        let mut key = PipelineKey {
            pass: PassKind::SolidSurface,
            blend: BlendMode::Composite,
            tier,
        };
        assert_eq!(
            RenderGraph::pipeline_family_compiled(&key, PipelineFamily::Fragment),
            available
        );
        assert!(!RenderGraph::pipeline_family_compiled(
            &key,
            PipelineFamily::Compute
        ));
        key.blend = BlendMode::Mip;
        assert!(!RenderGraph::pipeline_compiled(&key));
    }
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn solid_surface_graph_keeps_peer_and_old_pixels_after_a_refused_replacement()
-> Result<(), Box<dyn std::error::Error>> {
    let (_, mut context) = session().ok_or("expected a real GPU adapter")?;
    let (colour, texture) = target(context.device());
    let (peer_colour, peer_texture) = target(context.device());
    let mut graph = RenderGraph::new_with_solid_surfaces(&mut context, 2, texture.format())?;
    let row = graph.register(
        &context,
        colour,
        dummy_source(context.device()),
        Pass::SolidSurface,
        StoredRoute::PreApplied,
    )?;
    let peer = graph.register(
        &context,
        peer_colour,
        dummy_source(context.device()),
        Pass::SolidSurface,
        StoredRoute::PreApplied,
    )?;
    let low = Pt::new(-1.0, -1.0, 30.0);
    let high = Pt::new(1.0, 1.0, 32.0);
    let front = [low, Pt::new(1.0, -1.0, 30.0), Pt::new(0.0, 1.0, 30.0)];
    let far = [
        Pt::new(-1.0, -1.0, 32.0),
        Pt::new(1.0, -1.0, 32.0),
        Pt::new(0.0, 1.0, 32.0),
    ];
    let mesh = |vertices, linear_rgb| ocelli_render::SolidSurfaceMesh {
        vertices,
        triangles: &[[0, 1, 2]],
        linear_rgb,
    };
    let primary = [mesh(&front, [1.0, 0.0, 0.0]), mesh(&far, [0.0, 1.0, 0.0])];
    let blue = [mesh(&front, [0.0, 0.0, 1.0])];
    let volume = empty_volume([4, 3, 2]);
    let fit = |degrees| {
        VolumeRayCamera::fit(&volume, [1, 1], degrees, 0.0, [0.0; 2], 1.0)?
            .fit_solid_surface(low, high)
    };
    let initial = fit(0.0)?;
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Unavailable { viewport: row }
    );
    graph.show_solid_surface(&context, row, &initial, &primary, 4096)?;
    graph.show_solid_surface(&context, peer, &initial, &blue, 4096)?;
    let start = graph.submissions();
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 2,
            passes: 2
        }
    );
    assert_eq!(graph.submissions(), start + 1);
    let bits = |texture| read_pixel(&context, texture).map(f32::to_bits);
    let red = [1.0_f32, 0.0, 0.0, 1.0].map(f32::to_bits);
    let green = [0.0_f32, 1.0, 0.0, 1.0].map(f32::to_bits);
    let blue = [0.0_f32, 0.0, 1.0, 1.0].map(f32::to_bits);
    assert_eq!(bits(&texture), red);
    assert_eq!(bits(&peer_texture), blue);
    let bytes = graph.solid_surface_bytes(row).ok_or("absent surface row")?;
    assert_eq!(
        graph.show_solid_surface(&context, row, &initial, &primary, bytes),
        Err(GraphError::SolidSurface(
            ocelli_render::SolidSurfaceError::Budget
        ))
    );
    assert_eq!(graph.tick(&context), FrameOutcome::Noop);
    assert_eq!(bits(&texture), red);
    graph.set_solid_surface_camera(&context, row, &fit(180.0)?)?;
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(graph.solid_surface_bytes(row), Some(bytes));
    assert_eq!(bits(&texture), green);
    assert_eq!(bits(&peer_texture), blue);
    Ok(())
}

/// One `Rgba8Unorm` pixel, the store F-315 rounds.
fn unorm8_target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("raycast unorm8 target"),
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
        label: Some("raycast unorm8 readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("raycast unorm8 readback"),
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

/// **F-315 AC3.** The ray's store of an exact tie is half up.
///
/// Stored 64 under LINEAR_EXACT centre 64 width 255 is display
/// `((64 - 64) / 255 + 0.5) * 255 = 127.5`, PS3.3 C.11.2.1.3.2, and the
/// ramp opacity there is 0.5, so one front to back step of the single voxel
/// writes alpha `0.5`, `127.5`, stored 128 half up.
///
/// - Grey: `0.5 * 0.5 = 0.25`, `63.75`, 64.
/// - Stops: index 128 is red, `(1, 0, 0) * 0.5`, `127.5`, 128.
///
/// A driver that rounds a tie down stores 127 in alpha and in red.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn the_ray_rounds_an_unorm8_tie_half_up() -> Result<(), Box<dyn std::error::Error>> {
    use ocelli_render::colour::VolumeRayColour;

    let mut fixture =
        open_ray_in(wgpu::TextureFormat::Rgba8Unorm).ok_or("expected a real GPU adapter")?;
    let mut volume = empty_volume([1, 1, 1]);
    volume.place(0, &[64])?;
    let route = StoredRoute::Tabled {
        first: 0,
        count: 256,
    };
    let colour = unorm8_target(fixture.context.device());
    let (row, texture) = camera_row_into(
        &mut fixture,
        &volume,
        route,
        &exact_chain(64.0, 255.0),
        colour,
    )?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?;
    fixture
        .graph
        .set_volume_ray_camera(&fixture.context, row, camera)?;
    let drawn = FrameOutcome::Submitted {
        viewports: 1,
        passes: 1,
    };
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    let grey = read_unorm8(&fixture.context, &texture);
    fixture
        .graph
        .set_volume_ray_colour(&fixture.context, row, VolumeRayColour::Stops)?;
    assert_eq!(fixture.graph.tick(&fixture.context), drawn);
    let stops = read_unorm8(&fixture.context, &texture);
    assert_eq!((grey, stops), ([64, 64, 64, 128], [128, 0, 0, 128]));
    Ok(())
}

/// **F-315 AC4.** A solid surface's store of an exact tie is half up.
///
/// `linear_rgb (0.5, 1.5 / 255, 0.25)` is written as is, so the store sees
/// `127.5`, `1.5` and `63.75` and keeps alpha 1. Half up is `(128, 2, 64,
/// 255)`. `f32(1.5 / 255) * 255` is exactly `1.5` in `f32`. A driver that
/// rounds a tie down stores `(127, 1, 64, 255)`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_solid_surface_rounds_an_unorm8_tie_half_up() -> Result<(), Box<dyn std::error::Error>> {
    let (_, context) = session().ok_or("expected a real GPU adapter")?;
    let (target, texture) = unorm8_target(context.device());
    let pipeline = ocelli_render::SolidSurfacePipeline::new(context.device(), texture.format());
    let low = Pt::new(-1.0, -1.0, 30.0);
    let high = Pt::new(1.0, 1.0, 32.0);
    let triangle = [low, Pt::new(1.0, -1.0, 30.0), Pt::new(0.0, 1.0, 30.0)];
    let mesh = ocelli_render::SolidSurfaceMesh {
        vertices: &triangle,
        triangles: &[[0, 1, 2]],
        linear_rgb: [0.5, 1.5 / 255.0, 0.25],
    };
    let volume = empty_volume([4, 3, 2]);
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0; 2], 1.0)?
        .fit_solid_surface(low, high)?;
    let row = pipeline.stage(context.device(), &camera, &[mesh], 4096)?;
    let mut encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipeline.encode(&mut encoder, &target, &row);
    context.queue().submit(std::iter::once(encoder.finish()));
    assert_eq!(read_unorm8(&context, &texture), [128, 2, 64, 255]);
    Ok(())
}
