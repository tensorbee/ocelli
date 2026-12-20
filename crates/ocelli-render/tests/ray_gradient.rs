//! F-296. The volume ray's shading gradient across brick seams and faces.
//!
//! A U16 `[9, 9, 130]` volume at 1 mm, identity direction, origin 0, holds
//! `v = 4 x - 4 z + 2000`. On a 64 edge its z bricks are 0 to 63, 64 to 127
//! and 128 to 129, so z 63 and 64 sit on either side of a seam. A one-pixel
//! camera at zero angles looks down +z through voxel column `(4, 4)`, and
//! its light is `-forward = (0, 0, -1)`. The window is LINEAR_EXACT, PS3.3
//! C.11.2.1.3.2, centred on the tested voxel's own value, so its grey is
//! exactly `127.5 / 255 = 0.5`. `first_opaque` is opaque only up to that
//! voxel's display index, so every brighter voxel in front of it is clear
//! and the tested voxel alone sets the pixel, PS3.3 C.7.6.2.1.1 placing
//! voxel `z` at patient `z`. No clip plane removes a neighbour, F-297.
//! Ambient is 0 and diffuse is 1.
//!
//! The central difference over modality samples, equal to the stored ones
//! under the identity rescale used here, is `(4, 0, -4)` per mm inside
//! the volume, so `n . light = 4 / sqrt 32 = 0.70711` and the pixel is
//! `0.5 * 0.70711 = 0.35355`. At the face `z = 0` the minus neighbour clamps
//! to `z = 0` itself, the reference's clamp-to-edge, so the z difference is
//! `(v(1) - v(0)) / 2 = -2`, the normal is `(4, 0, -2) / sqrt 20`, and the
//! pixel is `0.5 * 2 / sqrt 20 = 0.22361`. A neighbour read as 0 at the
//! seam gives a z difference near -880 and a pixel near 0.5.

use glam::DMat3;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::colour::VolumeRayColour;
use ocelli_render::{
    BlendMode, ClipPlane, FrameOutcome, OpacityTable, Pass, RayAxis, RenderGraph, ShadeWeights,
    StoredRoute, VoiParams, VolumeBrick, VolumePass, VolumeRayCamera, VolumeRaySource,
    sampled_texture_limit,
};
use ocelli_volume::{Footprint, Level, SlicePresence, Volume, VoxelKind, VoxelStore};

const DIMS: [u32; 3] = [9, 9, 130];

fn stored(x: u32, z: u32) -> u16 {
    // 4 x - 4 z + 2000 stays inside 1484 to 2516 for x and z up to 129.
    u16::try_from(2000 + 4 * i64::from(x) - 4 * i64::from(z)).unwrap_or(0)
}

fn ramp() -> Result<Volume, Box<dyn std::error::Error>> {
    let mut volume = Volume {
        dims: DIMS,
        spacing: [1.0, 1.0, 1.0],
        origin: Pt::<World>::new(0.0, 0.0, 0.0),
        direction: DMat3::IDENTITY,
        voxel: VoxelKind::U16,
        data: VoxelStore::new(DIMS, VoxelKind::U16),
        levels: vec![Level {
            dims: DIMS,
            spacing: [1.0, 1.0, 1.0],
            offset: 0,
        }],
        present: SlicePresence::new(DIMS[2]),
        order: Vec::new(),
    };
    for z in 0..DIMS[2] {
        let mut slice = Vec::with_capacity(9 * 9 * 2);
        for _y in 0..DIMS[1] {
            for x in 0..DIMS[0] {
                slice.extend_from_slice(&stored(x, z).to_le_bytes());
            }
        }
        volume.place(z, &slice)?;
    }
    Ok(volume)
}

fn chain(centre: f32) -> Result<LutChain, Box<dyn std::error::Error>> {
    let modality =
        ModalityTransform::new(None, Some(1.0), Some(0.0)).map_err(|error| format!("{error:?}"))?;
    let voi = VoiTransform::new(
        None,
        &[centre],
        &[256.0],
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
fn native_clock() -> impl FnMut() -> u64 {
    let start = std::time::Instant::now();
    move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn target(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gradient target"),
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

fn unused_source(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("gradient unused source"),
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

fn read_red(context: &ocelli_render::GpuContext, texture: &wgpu::Texture) -> f32 {
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gradient readback"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("gradient readback"),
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
    slice
        .get_mapped_range()
        .ok()
        .and_then(|data| {
            data.get(0..4)
                .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        })
        .map_or(f32::NAN, f32::from_le_bytes)
}

/// F-297. A table that is opaque up to display index 128 and clear above.
/// The window is centred on the tested voxel's value, display 127.5, index
/// 128. Every voxel the ray meets before it is at least 4 stored units brighter,
/// display 131.48, index 131, so the tested voxel is the first opaque
/// sample without a clip plane removing any of its neighbours.
fn first_opaque() -> Result<OpacityTable, Box<dyn std::error::Error>> {
    let mut entries = [0.0_f32; 256];
    for entry in entries.iter_mut().take(129) {
        *entry = 1.0;
    }
    Ok(OpacityTable::from_entries(&entries)?)
}

fn within_ulps(got: f32, expected: f32, ulps: u32) -> bool {
    got.is_sign_negative() == expected.is_sign_negative()
        && got.to_bits().abs_diff(expected.to_bits()) <= ulps
}

#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn shading_is_continuous_across_brick_seams_and_clamped_at_faces()
-> Result<(), Box<dyn std::error::Error>> {
    let mut clock = native_clock();
    let adapter = pollster::block_on(ocelli_render::resolve_adapter(
        ocelli_render::TierRequest::Auto,
        &mut clock,
    ))
    .ok_or("expected a real GPU adapter")?;
    let mut context = pollster::block_on(adapter.open())?;
    let mut graph = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float)?;
    let volume = ramp()?;
    let id = VolumeId(1);
    graph.sync_volume(&context, &adapter, id, &volume)?;
    let keys: Vec<_> = volume
        .ready_bricks()
        .into_iter()
        .map(|brick| BrickKey {
            volume: id,
            time: 0,
            level: 0,
            brick,
        })
        .collect();
    assert_eq!(
        keys.len(),
        3,
        "three z bricks, so z 63 and 64 straddle a seam"
    );
    let (view, texture) = target(context.device());
    let row = graph.register(
        &context,
        view,
        unused_source(context.device()),
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: VoiParams::from_chain(&chain(2000.0)?)?,
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
    )?;
    let bricks: Vec<_> = keys
        .iter()
        .map(|key| VolumeBrick {
            key: *key,
            coord: key.brick,
        })
        .collect();
    let flags = vec![0; usize::try_from(DIMS[2])?];
    graph.bind_volume_ray(
        &context,
        &adapter,
        row,
        VolumeRaySource {
            bricks: &bricks,
            time: 0,
            edge: volume.brick_grid().edge,
            dims: DIMS,
            flags: &flags,
            sampled_limit: sampled_texture_limit(&adapter),
            spacing_mm: [1.0, 1.0, 1.0],
            origin_mm: [0.0, 0.0, 0.0],
            direction: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            residency_capacity: 0,
            depth_mm: None,
            opacity_reference_step_mm: 1.0,
        },
    )?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0, 0.0], 1.0)?;
    graph.set_volume_ray_camera(&context, row, camera)?;
    let opaque = first_opaque()?;
    let lit = ShadeWeights::from_weights(0.0, 1.0)?;
    // `0.5 * 4 / sqrt 32` inside, `0.5 * 2 / sqrt 20` at the z = 0 face.
    let inside = 0.5_f32 * (4.0 / 32.0_f32.sqrt());
    let face = 0.5_f32 * (2.0 / 20.0_f32.sqrt());
    // Both seams, 63 to 64 and 127 to 128, and both z faces, 0 and 129.
    let cases = [
        (40, inside),
        (62, inside),
        (63, inside),
        (64, inside),
        (65, inside),
        (127, inside),
        (128, inside),
        (0, face),
        (129, face),
    ];
    for (z, expected) in cases {
        graph.set_voi(&context, row, &chain(f32::from(stored(4, z)))?)?;
        graph.set_volume_ray_appearance(
            &context,
            row,
            &opaque,
            VolumeRayColour::Grayscale,
            &lit,
            &[],
        )?;
        assert!(matches!(
            graph.tick(&context),
            FrameOutcome::Submitted { .. }
        ));
        let got = read_red(&context, &texture);
        assert!(
            within_ulps(got, expected, 4),
            "voxel z {z}: got {got}, expected {expected}"
        );
    }
    Ok(())
}

// F-296 AC5. An x ramp `[130, 9, 9]`, `v = 4 x - 4 z + 2000`, x bricks 0 to
// 63, 64 to 127 and 128 to 129. A one-pixel camera at zero angles sits at
// index `(64.5, 4, *)` and a pan of -1.5 mm moves it to x = 63, so its ray
// hull is the plane through cell 63 and brick 1 holds only that cell's +x
// gradient neighbour. The bricks bound are exactly what `select_bricks`
// keeps. With the one-cell margin brick 1 is kept, the x difference is
// `(v(64) - v(62)) / 2 = 4` and the pixel is the interior `0.35355`.
// Without it brick 1 is culled, the neighbour reads the centre sample, the
// x difference is 2, the normal is `(2, 0, -4) / sqrt 20` and the pixel is
// `0.5 * 4 / sqrt 20 = 0.44721`.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn culling_binds_the_gradient_neighbour_brick() -> Result<(), Box<dyn std::error::Error>> {
    let (got, kept) = x_seam_pixel(|_| true, 1.0, 0.0)?;
    let expected = 0.5_f32 * (4.0 / 32.0_f32.sqrt());
    assert!(
        within_ulps(got, expected, 4),
        "selected {kept:?}: got {got}, expected {expected}"
    );
    Ok(())
}

// F-296 decision 3, the case above with brick 1 left unbound, under slope 2
// and intercept -3000 so the fallback is checked in the modality domain,
// PS3.3 C.11.1. The centre is `m(63, 4) = 2 * 2236 - 3000 = 1472`. The +x
// neighbour reads that centre value, so the x difference is
// `(1472 - m(62, 4)) / 2 = (1472 - 1464) / 2 = 4`, the z difference is
// `(m(63, 5) - m(63, 3)) / 2 = (1464 - 1480) / 2 = -8`, and the pixel is
// `0.5 * 8 / sqrt 80 = 0.5 * 4 / sqrt 20 = 0.44721`. The window is centred
// on 1472, and every voxel in front is 8 modality units brighter, display
// 135.47, index 135, clear under `first_opaque`. Reading the stored centre
// 2236 instead gives an x difference of 386 and a pixel near 0.0104.
// Reading 0 gives an x difference of -732 and a pixel near 0.0055.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn an_unbound_neighbour_reads_the_centre_sample() -> Result<(), Box<dyn std::error::Error>> {
    let (got, kept) = x_seam_pixel(|brick| brick[0] == 0, 2.0, -3000.0)?;
    assert_eq!(kept, vec![[0, 0, 0]], "only brick 0 is bound");
    let expected = 0.5_f32 * (4.0 / 20.0_f32.sqrt());
    assert!(
        within_ulps(got, expected, 4),
        "unbound neighbour: got {got}, expected {expected}"
    );
    Ok(())
}

/// The drawn pixel and the bound brick coordinates.
type SeamPixel = (f32, Vec<[u32; 3]>);

/// Draws the x ramp's cell 63 through the bricks `select_bricks` keeps that
/// also pass `bind`, under the rescale `slope` and `intercept`, with the
/// window centred on that cell's modality value. Returns the pixel and the
/// bound brick coordinates.
fn x_seam_pixel(
    bind: impl Fn([u32; 3]) -> bool,
    slope: f32,
    intercept: f32,
) -> Result<SeamPixel, Box<dyn std::error::Error>> {
    let dims = [130, 9, 9];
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
    for z in 0..dims[2] {
        let mut slice = Vec::with_capacity(130 * 9 * 2);
        for _y in 0..dims[1] {
            for x in 0..dims[0] {
                slice.extend_from_slice(&stored(x, z).to_le_bytes());
            }
        }
        volume.place(z, &slice)?;
    }
    let mut clock = native_clock();
    let adapter = pollster::block_on(ocelli_render::resolve_adapter(
        ocelli_render::TierRequest::Auto,
        &mut clock,
    ))
    .ok_or("expected a real GPU adapter")?;
    let mut context = pollster::block_on(adapter.open())?;
    let mut graph = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float)?;
    let id = VolumeId(1);
    graph.sync_volume(&context, &adapter, id, &volume)?;
    let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [-1.5, 0.0], 1.0)?;
    let mut keys = Vec::new();
    volume.select_bricks(&camera.view_box(), 0, Footprint::Gradient, id, &mut keys)?;
    keys.retain(|key| bind(key.brick));
    let (view, texture) = target(context.device());
    let centre = slope * f32::from(stored(63, 4)) + intercept;
    let row = graph.register(
        &context,
        view,
        unused_source(context.device()),
        Pass::VolumeRaycast(VolumePass {
            blend: BlendMode::Composite,
            voi: VoiParams::from_chain(&rescaled(centre, slope, intercept)?)?,
            axis: RayAxis::Slice,
            from_far: false,
        }),
        StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
    )?;
    let bricks: Vec<_> = keys
        .iter()
        .map(|key| VolumeBrick {
            key: *key,
            coord: key.brick,
        })
        .collect();
    let flags = vec![0; usize::try_from(dims[2])?];
    graph.bind_volume_ray(
        &context,
        &adapter,
        row,
        VolumeRaySource {
            bricks: &bricks,
            time: 0,
            edge: volume.brick_grid().edge,
            dims,
            flags: &flags,
            sampled_limit: sampled_texture_limit(&adapter),
            spacing_mm: [1.0, 1.0, 1.0],
            origin_mm: [0.0, 0.0, 0.0],
            direction: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            residency_capacity: 0,
            depth_mm: None,
            opacity_reference_step_mm: 1.0,
        },
    )?;
    graph.set_volume_ray_camera(&context, row, camera)?;
    graph.set_voi(&context, row, &rescaled(centre, slope, intercept)?)?;
    graph.set_volume_ray_appearance(
        &context,
        row,
        &first_opaque()?,
        VolumeRayColour::Grayscale,
        &ShadeWeights::from_weights(0.0, 1.0)?,
        &[],
    )?;
    assert!(matches!(
        graph.tick(&context),
        FrameOutcome::Submitted { .. }
    ));
    let got = read_red(&context, &texture);
    Ok((got, keys.iter().map(|key| key.brick).collect()))
}

/// One ray row over the seam ramp, drawing a single pixel per case.
struct RampRig {
    context: ocelli_render::GpuContext,
    graph: RenderGraph,
    row: ocelli_render::ViewportId,
    texture: wgpu::Texture,
}

impl RampRig {
    fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let mut clock = native_clock();
        let adapter = pollster::block_on(ocelli_render::resolve_adapter(
            ocelli_render::TierRequest::Auto,
            &mut clock,
        ))
        .ok_or("expected a real GPU adapter")?;
        let mut context = pollster::block_on(adapter.open())?;
        let mut graph = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float)?;
        let volume = ramp()?;
        let id = VolumeId(1);
        graph.sync_volume(&context, &adapter, id, &volume)?;
        let keys: Vec<_> = volume
            .ready_bricks()
            .into_iter()
            .map(|brick| BrickKey {
                volume: id,
                time: 0,
                level: 0,
                brick,
            })
            .collect();
        let (view, texture) = target(context.device());
        let row = graph.register(
            &context,
            view,
            unused_source(context.device()),
            Pass::VolumeRaycast(VolumePass {
                blend: BlendMode::Composite,
                voi: VoiParams::from_chain(&chain(2000.0)?)?,
                axis: RayAxis::Slice,
                from_far: false,
            }),
            StoredRoute::Tabled {
                first: 0,
                count: 65_536,
            },
        )?;
        let bricks: Vec<_> = keys
            .iter()
            .map(|key| VolumeBrick {
                key: *key,
                coord: key.brick,
            })
            .collect();
        let flags = vec![0; usize::try_from(DIMS[2])?];
        graph.bind_volume_ray(
            &context,
            &adapter,
            row,
            VolumeRaySource {
                bricks: &bricks,
                time: 0,
                edge: volume.brick_grid().edge,
                dims: DIMS,
                flags: &flags,
                sampled_limit: sampled_texture_limit(&adapter),
                spacing_mm: [1.0, 1.0, 1.0],
                origin_mm: [0.0, 0.0, 0.0],
                direction: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                residency_capacity: 0,
                depth_mm: None,
                opacity_reference_step_mm: 1.0,
            },
        )?;
        let camera = VolumeRayCamera::fit(&volume, [1, 1], 0.0, 0.0, [0.0, 0.0], 1.0)?;
        graph.set_volume_ray_camera(&context, row, camera)?;
        Ok(Self {
            context,
            graph,
            row,
            texture,
        })
    }

    fn pixel(
        &mut self,
        chain: &LutChain,
        opacity: &OpacityTable,
        planes: &[ClipPlane],
    ) -> Result<f32, Box<dyn std::error::Error>> {
        self.graph.set_voi(&self.context, self.row, chain)?;
        self.graph.set_volume_ray_appearance(
            &self.context,
            self.row,
            opacity,
            VolumeRayColour::Grayscale,
            &ShadeWeights::from_weights(0.0, 1.0)?,
            planes,
        )?;
        assert!(matches!(
            self.graph.tick(&self.context),
            FrameOutcome::Submitted { .. }
        ));
        Ok(read_red(&self.context, &self.texture))
    }
}

fn rescaled(
    centre: f32,
    slope: f32,
    intercept: f32,
) -> Result<LutChain, Box<dyn std::error::Error>> {
    let modality = ModalityTransform::new(None, Some(slope), Some(intercept))
        .map_err(|error| format!("{error:?}"))?;
    let voi = VoiTransform::new(
        None,
        &[centre],
        &[256.0],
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

// F-297. The reference, vtk.js 36.4.1 under cornerstone3D 5.8.2, takes the
// gradient of modality values and, with any clip plane, reads 0 for a
// neighbour the plane removes, `computeNormalForDensity` under
// `#ifdef vtkClippingPlanesOn`. It lights a single-component volume two-sided,
// `applySurfaceShadowLighting` with `twoSidedLighting` on, so the diffuse
// term is `|n . light|`. PS3.3 C.11.1 gives `m = slope * v + intercept`.
//
// AC1: slope 1, intercept -3000, `m = v - 3000`. A plane keeps z >= 40, so
// voxel `(4, 4, 40)` is the first kept and its -z neighbour is removed. The
// window is centred on `m(4, 40) = 16 - 160 + 2000 - 3000 = -1144`. The z
// difference is `(m(4, 41) - 0) / 2 = -1148 / 2 = -574` and the x difference
// 4, so `n . light = 574 / sqrt(16 + 574^2)`, pixel `0.5` times that,
// `0.49998787` in f32. Ignoring the clip gives `0.35355`. Reading stored 0,
// modality -3000, gives `gz = +926` and `|n . light| = 926 / sqrt(16 + 926^2)`,
// pixel `0.49999532` in f32, 250 f32 units away.
//
// AC2: slope -1, intercept 0, `m = -v`, no plane, the face voxel `(4, 4, 0)`.
// The -z neighbour clamps to the voxel itself. The modality z difference is
// `(m(1) - m(0)) / 2 = (-2012 + 2016) / 2 = +2` and the x difference -4, so
// `n . light = -2 / sqrt 20`, a normal facing away from the light. Two-sided
// lighting takes its magnitude, pixel `0.5 * 2 / sqrt 20 = 0.22361`. One-sided
// lighting gives 0.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_clip_face_reads_modality_zero_like_the_reference() -> Result<(), Box<dyn std::error::Error>> {
    let mut rig = RampRig::open()?;
    let clip = [ClipPlane {
        origin_mm: [0.0, 0.0, 40.0],
        normal: [0.0, 0.0, 1.0],
    }];
    let opaque = OpacityTable::from_entries(&[1.0; 256])?;
    let cut = rig.pixel(&rescaled(-1144.0, 1.0, -3000.0)?, &opaque, &clip)?;
    let expected = 0.5_f32 * (574.0 / (16.0_f32 + 574.0 * 574.0).sqrt());
    assert!(
        within_ulps(cut, expected, 4),
        "clip face: got {cut}, expected {expected}"
    );
    Ok(())
}

// F-297 AC2, the face-away case described above, in its own test so the
// two-sided rule is checked whatever the clip rule does.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_normal_facing_away_is_lit_two_sided() -> Result<(), Box<dyn std::error::Error>> {
    let mut rig = RampRig::open()?;
    let away = rig.pixel(&rescaled(-2016.0, -1.0, 0.0)?, &first_opaque()?, &[])?;
    let expected = 0.5_f32 * (2.0 / 20.0_f32.sqrt());
    assert!(
        within_ulps(away, expected, 4),
        "facing away: got {away}, expected {expected}"
    );
    Ok(())
}

// Sprint review S51. A neighbour across a brick seam is read in the modality
// domain too. Slope 2, intercept -3000, `m = 2 v - 3000`, so the modality
// differences are `(8, 0, -8)` per mm and the normal, and so the pixel, is
// the interior `0.35355` on both sides of each seam. The window is centred
// on the tested voxel's modality value, and every voxel in front of it is 8
// modality units brighter, display 135.47, index 135, clear under
// `first_opaque`. At z 63 the +z neighbour lies in the next brick. Read as
// its stored value `v(4, 64) = 1760` against `m(4, 62) = 536`, it gives a z
// difference of +612 and a pixel near 0.5.
#[test]
#[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
fn a_neighbour_across_a_seam_is_read_as_modality() -> Result<(), Box<dyn std::error::Error>> {
    let mut rig = RampRig::open()?;
    let inside = 0.5_f32 * (4.0 / 32.0_f32.sqrt());
    for z in [63, 64, 127, 128] {
        let centre = 2.0 * f32::from(stored(4, z)) - 3000.0;
        let got = rig.pixel(&rescaled(centre, 2.0, -3000.0)?, &first_opaque()?, &[])?;
        assert!(
            within_ulps(got, inside, 4),
            "voxel z {z}: got {got}, expected {inside}"
        );
    }
    Ok(())
}
