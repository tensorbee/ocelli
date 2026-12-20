//! F-120. The volume camera's ray hull and level 0 frustum culling.
//!
//! AC8: `VolumeRayCamera::view_box` is the hull of the camera's rays. Its
//! faces are where the corner rays start and its depth is the radius of
//! the sphere around the voxel box, both worked from the camera's own
//! published ray grid and the volume geometry rather than from the box.
//!
//! AC10: binding only the bricks `select_bricks` keeps gives a frame
//! byte-identical to binding every brick. A culled brick lies outside every
//! ray, so no pixel may move. The GPU row is `#[ignore]`d and runs in the
//! `gpu` gate.

use glam::{DMat3, DVec3};
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::colour::VolumeRayColour;
use ocelli_render::{
    BlendMode, FrameOutcome, OpacityPreset, OpacityTable, Pass, RayAxis, RenderGraph, ShadeWeights,
    StoredRoute, ViewportId, VoiParams, VolumeBrick, VolumePass, VolumeRayCamera,
    VolumeRayCameraError, VolumeRaySource, sampled_texture_limit,
};
use ocelli_volume::{Footprint, Level, SlicePresence, Volume, VoxelKind, VoxelStore};

fn volume(dims: [u32; 3], spacing: [f64; 3], direction: DMat3, kind: VoxelKind) -> Volume {
    Volume {
        dims,
        spacing,
        origin: Pt::<World>::new(-12.0, 30.5, 7.25),
        direction,
        voxel: kind,
        data: VoxelStore::new(dims, kind),
        levels: vec![Level {
            dims,
            spacing,
            offset: 0,
        }],
        present: SlicePresence::new(dims[2]),
        order: Vec::new(),
    }
}

fn rotated() -> DMat3 {
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    DMat3::from_cols(
        DVec3::new(-c, -s, 0.0),
        DVec3::new(s, -c, 0.0),
        DVec3::new(0.0, 0.0, 1.0),
    )
}

fn along(camera: &VolumeRayCamera, point: Pt<World>, centre: Pt<World>) -> [f64; 3] {
    let offset = DVec3::new(point.x - centre.x, point.y - centre.y, point.z - centre.z);
    camera
        .patient_axes
        .map(|axis| offset.dot(DVec3::from(axis)))
}

// AC8. For each camera, the first pixel's ray starts at the box's
// `(-x, -y, -z)` corner, the last pixel's at `(+x, +y, -z)`, and the centre
// ray starts at `-z` straight behind the centre. The depth half extent is
// `sqrt(sum (dims_i * spacing_i)^2) / 2`, worked from the volume.
#[test]
fn view_box_is_the_hull_of_the_rays() -> Result<(), VolumeRayCameraError> {
    let source = volume([130, 97, 41], [0.8, 0.7, 2.5], rotated(), VoxelKind::U16);
    let [dx, dy, dz]: [f64; 3] = [130.0 * 0.8, 97.0 * 0.7, 41.0 * 2.5];
    let radius = (dx * dx + dy * dy + dz * dz).sqrt() * 0.5;
    for extent in [[1, 1], [7, 4], [48, 40], [801, 600]] {
        for (azimuth, elevation, pan, zoom) in [
            (0.0, 0.0, [0.0, 0.0], 1.0),
            (35.0, 20.0, [3.5, -7.25], 2.5),
            (270.0, -60.0, [-20.0, 11.0], 0.4),
        ] {
            let camera = VolumeRayCamera::fit(&source, extent, azimuth, elevation, pan, zoom)?;
            let hull = camera.view_box();
            // Copied, not computed, so the bits agree.
            assert_eq!(
                hull.millimetres_per_pixel.to_bits(),
                camera.millimetres_per_pixel.to_bits()
            );
            assert_eq!(hull.centre, camera.centre_world);
            assert_eq!(hull.axes, camera.patient_axes);
            let [half_x, half_y, half_z] = hull.half_extent_mm;
            assert!(
                (half_z - radius).abs() < 1e-9,
                "depth {half_z} against {radius}"
            );
            let ray_start = |column: f64, row: f64| {
                let first = camera.first_voxel;
                let index = DVec3::new(first.x, first.y, first.z)
                    + DVec3::from(camera.column_step) * column
                    + DVec3::from(camera.row_step) * row;
                source.voxel_world(index.to_array())
            };
            let [w, h] = extent.map(f64::from);
            let expect = |got: [f64; 3], want: [f64; 3]| {
                for (g, e) in got.into_iter().zip(want) {
                    assert!(
                        (g - e).abs() < 1e-9,
                        "{got:?} against {want:?} at {extent:?}"
                    );
                }
            };
            expect(
                along(&camera, ray_start(0.0, 0.0), hull.centre),
                [-half_x, -half_y, -half_z],
            );
            expect(
                along(&camera, ray_start(w - 1.0, h - 1.0), hull.centre),
                [half_x, half_y, -half_z],
            );
            expect(
                along(&camera, ray_start(w - 1.0, 0.0), hull.centre),
                [half_x, -half_y, -half_z],
            );
            expect(
                along(&camera, ray_start(0.0, h - 1.0), hull.centre),
                [-half_x, half_y, -half_z],
            );
            // The first ray ends one diameter later, on the far face.
            let first = camera.first_voxel;
            let ray_end = DVec3::new(first.x, first.y, first.z)
                + DVec3::from(camera.direction_per_mm) * (2.0 * half_z);
            expect(
                along(&camera, source.voxel_world(ray_end.to_array()), hull.centre),
                [-half_x, -half_y, half_z],
            );
            expect(
                along(
                    &camera,
                    ray_start((w - 1.0) * 0.5, (h - 1.0) * 0.5),
                    hull.centre,
                ),
                [0.0, 0.0, -half_z],
            );
            // The last-centre width, `(w - 1) * mm`, and not the pixel edge.
            expect(
                [half_x * 2.0, half_y * 2.0, 0.0],
                [
                    (w - 1.0) * camera.millimetres_per_pixel,
                    (h - 1.0) * camera.millimetres_per_pixel,
                    0.0,
                ],
            );
        }
    }
    Ok(())
}

fn native_clock() -> impl FnMut() -> u64 {
    let start = std::time::Instant::now();
    move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn chain() -> Result<LutChain, Box<dyn std::error::Error>> {
    let modality =
        ModalityTransform::new(None, Some(1.0), Some(0.0)).map_err(|error| format!("{error:?}"))?;
    let voi = VoiTransform::new(
        None,
        &[2000.0],
        &[4000.0],
        0,
        VoiFunction::LinearExact,
        0.0,
        255.0,
    )
    .map_err(|error| format!("{error:?}"))?;
    LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    )
    .map_err(|error| format!("{error:?}").into())
}

const WIDTH: u32 = 48;
const HEIGHT: u32 = 40;

fn target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("selection target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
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

fn unused_source(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("selection unused source"),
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
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Every byte of the target. Rows of 48 `Rgba32Float` texels are 768
/// bytes, a multiple of the 256-byte copy alignment.
fn read_frame(context: &ocelli_render::GpuContext, texture: &wgpu::Texture) -> Vec<u8> {
    let device = context.device();
    let row = WIDTH * 16;
    let size = u64::from(row) * u64::from(HEIGHT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("selection readback"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("selection readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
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
    slice
        .get_mapped_range()
        .map(|data| data.to_vec())
        .unwrap_or_default()
}

struct Row {
    id: ViewportId,
    texture: wgpu::Texture,
}

fn ray_row(
    graph: &mut RenderGraph,
    context: &ocelli_render::GpuContext,
    chain: &LutChain,
) -> Result<Row, Box<dyn std::error::Error>> {
    let (view, texture) = target(context.device());
    let id = graph.register(
        context,
        view,
        unused_source(context.device()),
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: VoiParams::from_chain(chain)?,
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
    )?;
    Ok(Row { id, texture })
}

/// Ramp opacity and diffuse shading, so the gradient reads run as well.
fn appearance(
    graph: &mut RenderGraph,
    context: &ocelli_render::GpuContext,
    row: ViewportId,
) -> Result<(), Box<dyn std::error::Error>> {
    graph.set_volume_ray_appearance(
        context,
        row,
        &OpacityTable::preset(OpacityPreset::Ramp),
        VolumeRayColour::Grayscale,
        &ShadeWeights::from_weights(0.6, 0.4)?,
        &[],
    )?;
    Ok(())
}

fn bind(
    graph: &mut RenderGraph,
    context: &ocelli_render::GpuContext,
    adapter: &ocelli_render::ResolvedAdapter,
    row: ViewportId,
    source: &Volume,
    keys: &[BrickKey],
) -> Result<(), Box<dyn std::error::Error>> {
    let bricks: Vec<_> = keys
        .iter()
        .map(|key| VolumeBrick {
            key: *key,
            coord: key.brick,
        })
        .collect();
    let flags = vec![0; usize::try_from(source.dims[2])?];
    let column = |axis: usize| source.direction.col(axis).to_array();
    graph.bind_volume_ray(
        context,
        adapter,
        row,
        VolumeRaySource {
            bricks: &bricks,
            time: 0,
            edge: source.brick_grid().edge,
            dims: source.dims,
            flags: &flags,
            sampled_limit: sampled_texture_limit(adapter),
            spacing_mm: source.spacing.map(ocelli_viewport::view::f32_from_f64),
            origin_mm: [source.origin.x, source.origin.y, source.origin.z],
            direction: [column(0), column(1), column(2)],
            residency_capacity: 0,
            depth_mm: None,
            opacity_reference_step_mm: ocelli_viewport::view::f32_from_f64(
                source.spacing.iter().copied().fold(f64::INFINITY, f64::min),
            ),
        },
    )?;
    Ok(())
}

// AC10. A U16 `[130, 130, 64]` volume on a 64 edge is a `[3, 3, 1]` grid,
// nine bricks, inside the tier A and B floor of fourteen slots. Every voxel
// holds a different stored value, so a brick missing from a ray's path
// changes some pixel. Diffuse shading is on so the gradient reads run too.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn culled_binding_draws_the_same_frame_as_the_full_binding()
-> Result<(), Box<dyn std::error::Error>> {
    let mut clock = native_clock();
    let adapter = pollster::block_on(ocelli_render::resolve_adapter(
        ocelli_render::TierRequest::Auto,
        &mut clock,
    ))
    .ok_or("expected a real GPU adapter")?;
    let mut context = pollster::block_on(adapter.open())?;
    let mut graph = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float)?;

    let mut source = volume([130, 130, 64], [0.9, 0.9, 1.7], rotated(), VoxelKind::U16);
    for z in 0..64_u32 {
        let mut slice = Vec::with_capacity(130 * 130 * 2);
        for y in 0..130_u32 {
            for x in 0..130_u32 {
                let value = u16::try_from((x * 7 + y * 13 + z * 29) % 4000)?;
                slice.extend_from_slice(&value.to_le_bytes());
            }
        }
        source.place(z, &slice)?;
    }
    let id = VolumeId(1);
    graph.sync_volume(&context, &adapter, id, &source)?;
    let every: Vec<_> = source
        .ready_bricks()
        .into_iter()
        .map(|brick| BrickKey {
            volume: id,
            time: 0,
            level: 0,
            brick,
        })
        .collect();
    assert_eq!(every.len(), 9);
    assert_eq!(
        graph.volume_brick_textures(id),
        9,
        "sync uploads every ready brick"
    );
    assert_eq!(
        graph.volume_brick_textures(VolumeId(2)),
        0,
        "another volume holds none"
    );

    let chain = chain()?;
    let full = ray_row(&mut graph, &context, &chain)?;
    let culled = ray_row(&mut graph, &context, &chain)?;
    bind(&mut graph, &context, &adapter, full.id, &source, &every)?;
    bind(&mut graph, &context, &adapter, culled.id, &source, &every)?;
    appearance(&mut graph, &context, full.id)?;
    appearance(&mut graph, &context, culled.id)?;

    let mut selected = Vec::with_capacity(every.len());
    let mut culled_any = false;
    let mut controls = 0;
    for (azimuth, elevation, pan, zoom) in [
        (0.0, 0.0, [0.0, 0.0], 1.0),
        (0.0, 0.0, [-40.0, -40.0], 4.0),
        (35.0, 20.0, [10.0, -25.0], 2.5),
        (300.0, -40.0, [35.0, 30.0], 3.0),
        // F-120 review pass 1 D1, moved by F-296's one-cell margin. Seen
        // from azimuth 180 the light faces the stored values' +z gradient,
        // so diffuse shade depends on the x difference, and pixel 0 holds
        // the hull's largest x index. That start is 62.4999990 in f64, short
        // of brick column 1's widened face at 62.5, and rounds to 62.5 in
        // the shader's f32 uniform. Without the guard band brick 1 is culled
        // and cell 63's gradient reads the centre sample, not cell 64.
        (180.0, 0.0, [118.141_971_844, 0.0], 1.0),
    ] {
        let camera = VolumeRayCamera::fit(&source, [WIDTH, HEIGHT], azimuth, elevation, pan, zoom)?;
        // Diffuse shading is on, so the gradient footprint, F-296.
        source.select_bricks(
            &camera.view_box(),
            0,
            Footprint::Gradient,
            id,
            &mut selected,
        )?;
        assert!(!selected.is_empty());
        culled_any |= selected.len() < every.len();
        bind(
            &mut graph, &context, &adapter, culled.id, &source, &selected,
        )?;
        graph.set_volume_ray_camera(&context, full.id, camera)?;
        graph.set_volume_ray_camera(&context, culled.id, camera)?;
        assert!(matches!(
            graph.tick(&context),
            FrameOutcome::Submitted { .. }
        ));
        let expected = read_frame(&context, &full.texture);
        let got = read_frame(&context, &culled.texture);
        assert_eq!(expected.len(), usize::try_from(WIDTH * HEIGHT * 16)?);
        assert!(
            expected.iter().any(|byte| *byte != 0),
            "the frame is not empty"
        );
        assert!(
            got == expected,
            "culled frame differs at camera {azimuth} {elevation} {pan:?} {zoom}"
        );

        // Negative control: dropping a brick the centre ray samples must
        // move a pixel, or this comparison could not see a culling error.
        // The centre ray crosses the panned centre index at the volume's
        // depth. A margin-only brick is a poor control, F-296, because rays
        // only read its face voxels for the gradient.
        let first = camera.first_voxel;
        let centre_index = DVec3::new(first.x, first.y, first.z)
            + DVec3::from(camera.column_step) * (f64::from(WIDTH - 1) * 0.5)
            + DVec3::from(camera.row_step) * (f64::from(HEIGHT - 1) * 0.5)
            + DVec3::from(camera.direction_per_mm) * camera.view_box().half_extent_mm[2];
        let edge = f64::from(source.brick_grid().edge);
        let sampled = [centre_index.x, centre_index.y, centre_index.z]
            .into_iter()
            .zip(source.dims)
            .map(|(index, dim)| {
                let cell = (index + 0.5).floor();
                // The brick column is a whole number in `0..dim`, so the
                // nearest candidate is the match.
                let column = (cell / edge).floor();
                (0.0..f64::from(dim))
                    .contains(&cell)
                    .then(|| {
                        (0..dim).min_by(|a, b| {
                            (f64::from(*a) - column)
                                .abs()
                                .total_cmp(&(f64::from(*b) - column).abs())
                        })
                    })
                    .flatten()
            })
            .collect::<Option<Vec<u32>>>();
        let largest = sampled.and_then(|brick| {
            let brick: [u32; 3] = brick.try_into().ok()?;
            selected.iter().copied().find(|key| key.brick == brick)
        });
        if let Some(largest) = largest.filter(|_| selected.len() > 1) {
            controls += 1;
            let short: Vec<_> = selected
                .iter()
                .copied()
                .filter(|key| *key != largest)
                .collect();
            bind(&mut graph, &context, &adapter, culled.id, &source, &short)?;
            graph.set_volume_ray_camera(&context, culled.id, camera)?;
            assert!(matches!(
                graph.tick(&context),
                FrameOutcome::Submitted { .. }
            ));
            assert!(
                read_frame(&context, &culled.texture) != expected,
                "dropping a selected brick left the frame unchanged"
            );
        }
    }
    assert!(
        culled_any,
        "no camera culled a brick, so the test proves nothing"
    );
    assert!(controls > 0, "no camera ran the negative control");

    // Decision 11, review pass 3 D1. Both rows bind, so nothing is released.
    assert_eq!(graph.settle_volume_ray_bricks(id), 0);
    assert_eq!(graph.volume_brick_textures(id), 9);
    // F-122. The bank grows to its doubled target, so the nine uploaded
    // cells leave free cells and the settle retains every culled cell. A
    // rebind that holds one brick leaves eight unpinned cells, and none of
    // them is evicted while the bank has headroom.
    bind(
        &mut graph,
        &context,
        &adapter,
        culled.id,
        &source,
        every.get(..1).ok_or("nine bricks")?,
    )?;
    graph.remove(full.id)?;
    assert_eq!(graph.settle_volume_ray_bricks(id), 0);
    assert_eq!(graph.volume_brick_textures(id), 9);
    let bound = every.first().copied().ok_or("nine bricks")?;
    let retained = every.get(1).copied().ok_or("nine bricks")?;
    assert!(
        graph.brick_atlas_cell(&bound).is_some(),
        "the bound cell was retained"
    );
    assert!(
        graph.brick_atlas_cell(&retained).is_some(),
        "the unbound cell stayed while the bank had headroom"
    );
    // No row binds the volume, so every remaining cell is released.
    graph.remove(culled.id)?;
    assert_eq!(graph.settle_volume_ray_bricks(id), 9);
    assert_eq!(graph.volume_brick_textures(id), 0);
    Ok(())
}

/// F-121, AC3. An odd, anisotropic, obliquely placed volume keeps the same
/// physical ray support at level 1. PS3.3 C.7.6.2.1.1 places voxel centres
/// at `origin + sum_i direction.col(i) * spacing[i] * index[i]`, and F-119's
/// half-voxel map `u = (c + 0.5) * dims_0 / dims_k - 0.5` is the level
/// correspondence. The rebased camera therefore has the same patient
/// centre, pixel size, view box and physical ray velocity, while its index
/// controls are the coarse grid's.
#[test]
fn a_coarse_camera_preserves_odd_anisotropic_oblique_physical_support()
-> Result<(), Box<dyn std::error::Error>> {
    let full = [5_u32, 3, 7];
    let coarse = [3_u32, 2, 4];
    let spacing0 = [0.8_f64, 1.25, 2.5];
    let mut source = volume(full, spacing0, rotated(), VoxelKind::U8);
    let [cx, cy, cz] = coarse;
    let count = usize::try_from(cx * cy * cz)?;
    source
        .append_level(coarse, &vec![0_u8; count])
        .map_err(|error| format!("{error:?}"))?;
    let level = *source.level(1)?;
    let [sx, sy, sz] = spacing0;
    let spacing = [sx * 5.0 / 3.0, sy * 3.0 / 2.0, sz * 7.0 / 4.0];
    assert_eq!(level.spacing.map(f64::to_bits), spacing.map(f64::to_bits));
    let origin_index = [
        (0.5_f64 * 5.0 / 3.0) - 0.5,
        (0.5_f64 * 3.0 / 2.0) - 0.5,
        (0.5_f64 * 7.0 / 4.0) - 0.5,
    ];
    let origin = source.voxel_world(origin_index);
    let origin_mm = [origin.x, origin.y, origin.z];
    let extent = [800, 600];
    let fitted = VolumeRayCamera::fit(&source, extent, 35.0, 20.0, [3.5, -7.25], 2.5)?;
    let rebased = fitted
        .at_level(coarse, spacing, origin_mm)
        .ok_or("the level camera rebase was refused")?;
    assert_eq!(rebased.centre_world, fitted.centre_world);
    assert_eq!(
        rebased.millimetres_per_pixel.to_bits(),
        fitted.millimetres_per_pixel.to_bits()
    );
    assert_eq!(rebased.view_box(), fitted.view_box());
    let [fx, fy, fz] = full;
    let ratio = [
        f64::from(cx) / f64::from(fx),
        f64::from(cy) / f64::from(fy),
        f64::from(cz) / f64::from(fz),
    ];
    let [rx, ry, rz] = ratio;
    let expected_first = [
        (fitted.first_voxel.x + 0.5) * rx - 0.5,
        (fitted.first_voxel.y + 0.5) * ry - 0.5,
        (fitted.first_voxel.z + 0.5) * rz - 0.5,
    ];
    for (axis, (got, expected)) in [
        rebased.first_voxel.x,
        rebased.first_voxel.y,
        rebased.first_voxel.z,
    ]
    .into_iter()
    .zip(expected_first)
    .enumerate()
    {
        assert!(
            (got - expected).abs() < 1.0e-12,
            "first index axis {axis}: {got} is not {expected}"
        );
    }
    let [rcx, rcy, rcz] = rebased.column_step;
    let [fcx, fcy, fcz] = fitted.column_step;
    let [rrx, rry, rrz] = rebased.row_step;
    let [frx, fry, frz] = fitted.row_step;
    let [rdx, rdy, rdz] = rebased.direction_per_mm;
    let [fdx, fdy, fdz] = fitted.direction_per_mm;
    for (axis, (rebased_step, fitted_step, ratio)) in
        [(rcx, fcx, rx), (rcy, fcy, ry), (rcz, fcz, rz)]
            .into_iter()
            .enumerate()
    {
        assert!(
            (rebased_step - fitted_step * ratio).abs() < 1.0e-12,
            "column step axis {axis}"
        );
    }
    for (axis, (rebased_step, fitted_step, ratio)) in
        [(rrx, frx, rx), (rry, fry, ry), (rrz, frz, rz)]
            .into_iter()
            .enumerate()
    {
        assert!(
            (rebased_step - fitted_step * ratio).abs() < 1.0e-12,
            "row step axis {axis}"
        );
    }
    for (axis, (rebased_step, fitted_step, ratio)) in
        [(rdx, fdx, rx), (rdy, fdy, ry), (rdz, fdz, rz)]
            .into_iter()
            .enumerate()
    {
        assert!(
            (rebased_step - fitted_step * ratio).abs() < 1.0e-12,
            "direction axis {axis}"
        );
    }
    // The physical ray velocity is the forward patient axis at both levels.
    let velocity = |camera: &VolumeRayCamera, [sx, sy, sz]: [f64; 3]| {
        let [dx, dy, dz] = camera.direction_per_mm;
        let [c0, c1, c2] = [
            source.direction.col(0),
            source.direction.col(1),
            source.direction.col(2),
        ];
        c0 * (sx * dx) + c1 * (sy * dy) + c2 * (sz * dz)
    };
    let [_right, _down, forward] = fitted.patient_axes;
    let forward = DVec3::from(forward);
    assert!((velocity(&fitted, spacing0) - forward).length() < 1.0e-12);
    assert!((velocity(&rebased, spacing) - forward).length() < 1.0e-12);
    // The first index is the same physical point through the half-voxel map.
    let mapped = source.level_voxel_to_level0(
        1,
        [
            rebased.first_voxel.x,
            rebased.first_voxel.y,
            rebased.first_voxel.z,
        ],
    )?;
    let coarse_point = source.voxel_world(mapped);
    let full_point = source.voxel_world([
        fitted.first_voxel.x,
        fitted.first_voxel.y,
        fitted.first_voxel.z,
    ]);
    assert!((coarse_point.x - full_point.x).abs() < 1.0e-9);
    assert!((coarse_point.y - full_point.y).abs() < 1.0e-9);
    assert!((coarse_point.z - full_point.z).abs() < 1.0e-9);
    Ok(())
}
