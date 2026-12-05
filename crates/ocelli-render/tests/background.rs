//! F-203 slice B. The background rule for an absent plane sample.
//!
//! PS3.3 C.7.6.2.1-1 places the plane's voxels in the patient frame, and the
//! fixture plane reaches past the volume, so its corner samples are absent.
//! PS3.3 C.11.2.1.2.1 gives the LINEAR window, c' = c - 0.5 and w' = w - 1,
//! so at centre -823 and width 4 the modality value -823 is
//! y = ((-823 + 823.5) / 3 + 0.5) * 255 = 170. The fixture chain applies the
//! PS3.3 C.11.1 ModalityTransform slope 2 and intercept -1024 exactly once, so the stored
//! value 100.5 is that modality value: a second application reads -2670,
//! byte 0, and no application reads the stored 100.5, byte 255. The presence
//! mask draws display byte 0 at an absent texel after the LUT, under any
//! window and under invert. The inverted rows use PS3.3 C.7.6.3.1.2's
//! MONOCHROME1 default, the INVERSE presentation shape, which maps display
//! 170 to 85 and would map the placeholder's own byte to 255, which is why
//! the inverted corner row separates a mask applied after the LUT from a
//! substituted sample. The GPU rows are `#[ignore]`d for the gpu gate.

use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{
    Background, BlendMode, CpuRaster, FrameOutcome, OrthoError, Pass, RasterQuality, RenderGraph,
    StackPass, StoredRoute, UploadError, VoiParams, present_cpu_plane,
};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::View;
use ocelli_volume::{OrthoImage, PlaneSample};

/// The stored value whose modality value is -823 at slope 2, intercept -1024.
const STORED_PRESENT: f32 = 100.5;

/// The byte PS3.3 C.11.2.1.2.1 gives at the modality value -823.
const PRESENT_BYTE_NORMAL: u8 = 170;

/// The same byte under the INVERSE presentation shape, 255 - 170.
const PRESENT_BYTE_INVERTED: u8 = 85;

fn plane() -> OrthoImage {
    let mut samples = Vec::new();
    for row in 0..3_u32 {
        for column in 0..3_u32 {
            let corner = (row == 0 || row == 2) && (column == 0 || column == 2);
            samples.push(if corner {
                PlaneSample::Absent
            } else {
                PlaneSample::Present(STORED_PRESENT)
            });
        }
    }
    OrthoImage {
        width: 3,
        height: 3,
        column_mm: 1.0,
        row_mm: 1.0,
        samples,
    }
}

/// The 3 by 3 frame the fixture must draw, corner to centre.
fn expected(present: u8) -> Vec<[u8; 4]> {
    let mut frame = Vec::new();
    for row in 0..3_u32 {
        for column in 0..3_u32 {
            let corner = (row == 0 || row == 2) && (column == 0 || column == 2);
            let byte = if corner { 0 } else { present };
            frame.push([byte, byte, byte, 255]);
        }
    }
    frame
}

/// The frame a stale viewport must leave. The pass still begins and the load
/// op clears the target to `wgpu::Color::BLACK`, opaque, so every byte is the
/// clear colour and none of it is drawn content.
fn blanked() -> Vec<[u8; 4]> {
    vec![[0, 0, 0, 255]; 9]
}

fn chain(inverted: bool) -> LutChain {
    let modality = ModalityTransform::new(None, Some(2.0), Some(-1024.0));
    let window = VoiTransform::new(None, &[-823.0], &[4.0], 0, VoiFunction::Linear, 0.0, 255.0);
    assert!(modality.is_ok() && window.is_ok());
    let (Ok(modality), Ok(window)) = (modality, window) else {
        unreachable!("asserted immediately above")
    };
    let photometric = if inverted {
        PhotometricInterpretation::Monochrome1
    } else {
        PhotometricInterpretation::Monochrome2
    };
    let built = LutChain::new(
        modality,
        window,
        photometric,
        PresentationLutEvidence::Absent,
    );
    assert!(built.is_ok());
    match built {
        Ok(chain) => chain,
        Err(_) => unreachable!("asserted immediately above"),
    }
}

/// The identity pair, whose difference from the fixture pair marks the
/// viewport stale.
fn identity_chain() -> LutChain {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    let window = VoiTransform::new(None, &[-823.0], &[4.0], 0, VoiFunction::Linear, 0.0, 255.0);
    assert!(modality.is_ok() && window.is_ok());
    let (Ok(modality), Ok(window)) = (modality, window) else {
        unreachable!("asserted immediately above")
    };
    let built = LutChain::new(
        modality,
        window,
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
        Err(_) => unreachable!("this chain has a uniform"),
    }
}

fn presentation(inverted: bool) -> Presentation {
    let photometric = if inverted {
        PhotometricInterpretation::Monochrome1
    } else {
        PhotometricInterpretation::Monochrome2
    };
    Presentation::new(
        chain(inverted),
        photometric,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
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

fn target(device: &wgpu::Device, width: u32, height: u32) -> (wgpu::TextureView, wgpu::Texture) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("background target"),
        size: wgpu::Extent3d {
            width,
            height,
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

fn read_bytes(
    context: &ocelli_render::GpuContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<[u8; 4]> {
    let rows = usize::try_from(height).unwrap_or(0);
    let cols = usize::try_from(width).unwrap_or(0);
    // The copy alignment is 256 bytes, so the row pitch is the width's four
    // bytes per pixel rounded up to it, and the readback walks that pitch.
    let pitch = width
        .checked_mul(4)
        .map(|bytes| bytes.next_multiple_of(256))
        .unwrap_or(0);
    let size = u64::from(pitch).saturating_mul(u64::try_from(rows).unwrap_or(0));
    let device = context.device();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("background readback"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("background readback"),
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
                bytes_per_row: Some(pitch),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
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
    let bytes: &[u8] = &data;
    let mut frame = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let start = row
                .saturating_mul(usize::try_from(pitch).unwrap_or(0))
                .saturating_add(col.saturating_mul(4));
            let Some(end) = start.checked_add(4) else {
                return frame;
            };
            let Some(chunk) = bytes.get(start..end) else {
                return frame;
            };
            let Ok(pixel) = <[u8; 4]>::try_from(chunk) else {
                return frame;
            };
            frame.push(pixel);
        }
    }
    frame
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn mask_draws_byte_zero_at_a_corner_under_the_normal_window() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    // The pass records the identity pair, as the worker's `stack_pass()`
    // does, so the `set_voi` below is what puts the series pair on the
    // viewport before the first `show_ortho` pre-applies with it.
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&identity_chain()),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    // The series pair reaches the graph before the first show_ortho, so the
    // upload pre-applies it and the shader never applies it twice.
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(
        read_bytes(&context, &texture, 3, 3),
        expected(PRESENT_BYTE_NORMAL)
    );
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn mask_draws_byte_zero_at_a_corner_under_the_inverted_window() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(true);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(
        read_bytes(&context, &texture, 3, 3),
        expected(PRESENT_BYTE_INVERTED)
    );
}

/// The plane whose mask rows are unpadded. 256 mask bytes is the copy
/// alignment, so a 256 wide plane makes `write_presence_mask` take the
/// branch that uploads the mask buffer directly, and the fixture reaches it.
fn wide_plane() -> OrthoImage {
    let mut samples = Vec::new();
    for texel in 0..512_usize {
        let absent = texel == 0 || texel == 300;
        samples.push(if absent {
            PlaneSample::Absent
        } else {
            PlaneSample::Present(STORED_PRESENT)
        });
    }
    OrthoImage {
        width: 256,
        height: 2,
        column_mm: 1.0,
        row_mm: 1.0,
        samples,
    }
}

/// The 256 by 2 frame the wide fixture must draw, PS3.3 C.7.6.2.1.1 row
/// major. Texel 0 is row 0 column 0 and texel 300 is row 1 column 44.
fn wide_expected(absent: &[usize], present: u8) -> Vec<[u8; 4]> {
    (0..512_usize)
        .map(|texel| {
            let byte = if absent.contains(&texel) { 0 } else { present };
            [byte, byte, byte, 255]
        })
        .collect()
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn a_masked_plane_with_unpadded_mask_rows_draws_byte_zero_at_an_absent_texel() {
    // PS3.3 C.11.2.1.2.1 gives the present byte 170 and PS3.3 C.7.6.3.1.2's
    // MONOCHROME1 default maps it to 85, while the placeholder's own byte
    // under invert would be 255. The mask must still read 0 at the absent
    // texels, here on the unpadded mask rows a 256 wide plane reaches.
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(true);
    let (view, texture) = target(context.device(), 256, 2);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        256,
        2,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &wide_plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(
        read_bytes(&context, &texture, 256, 2),
        wide_expected(&[0, 300], PRESENT_BYTE_INVERTED)
    );
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn a_pair_changing_set_voi_after_show_ortho_draws_nothing_until_the_next_show_ortho() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 1);
    // The pair change leaves the staged bytes computed with a rescale the
    // pass no longer records, so the viewport draws nothing.
    assert!(graph.set_voi(&context, viewport, &identity_chain()).is_ok());
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(read_bytes(&context, &texture, 3, 3), blanked());
    // The next show_ortho re-uploads with the recorded pair and draws again.
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 2);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    // The identity pair uploads the stored 100.5 raw, and the window clamps
    // it to ymax, 255. The mask still draws byte 0 at the corners.
    assert_eq!(read_bytes(&context, &texture, 3, 3), expected(255));
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn an_oversize_plane_refuses_the_upload_and_keeps_the_last_plane() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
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
    let drawn = read_bytes(&context, &texture, 3, 3);
    assert_eq!(drawn, expected(PRESENT_BYTE_NORMAL));
    let limit = context.device().limits().max_texture_dimension_2d;
    let Some(wide) = limit.checked_add(1) else {
        return;
    };
    let count = usize::try_from(wide).unwrap_or(0);
    let oversize = OrthoImage {
        width: wide,
        height: 1,
        column_mm: 1.0,
        row_mm: 1.0,
        samples: vec![PlaneSample::Present(STORED_PRESENT); count],
    };
    let refused = graph.show_ortho(
        &context,
        &adapter,
        viewport,
        &oversize,
        Background::Mask,
        None,
    );
    assert!(matches!(
        refused,
        Err(OrthoError::Upload(UploadError::ExtentUnavailable))
    ));
    assert_eq!(graph.uploads(), 1);
    // The refusal changed nothing, so the frame is idle and the previous
    // texture is what a readback still sees.
    assert_eq!(graph.tick(&context), FrameOutcome::Noop);
    assert_eq!(read_bytes(&context, &texture, 3, 3), drawn);
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn a_masked_plane_at_a_new_extent_replaces_the_texture_and_the_mask() {
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    // A 2 by 2 all-present plane at the 3 by 3 registration replaces the
    // texture and the mask. Inside the new extent the byte is 170, and the
    // fragments past it are the shader's own opaque-black edge.
    let small = OrthoImage {
        width: 2,
        height: 2,
        column_mm: 1.0,
        row_mm: 1.0,
        samples: vec![PlaneSample::Present(STORED_PRESENT); 4],
    };
    assert!(
        graph
            .show_ortho(&context, &adapter, viewport, &small, Background::Mask, None)
            .is_ok()
    );
    assert_eq!(graph.uploads(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    let drawn = read_bytes(&context, &texture, 3, 3);
    assert_eq!(drawn.first().copied(), Some([170, 170, 170, 255]));
    assert_eq!(drawn.get(8).copied(), Some([0, 0, 0, 255]));
    // Back at the registered extent. A mask left at the old 2 by 2 extent
    // would read out of bounds, treat texel (2, 0) as absent, and draw black
    // where 170 is required.
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
            )
            .is_ok()
    );
    assert_eq!(graph.uploads(), 2);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(
        read_bytes(&context, &texture, 3, 3),
        expected(PRESENT_BYTE_NORMAL)
    );
}

/// The 3 by 3 plane for the tabled route: corners absent, every other texel
/// at the whole-integer container value 120.0.
fn tabled_plane() -> OrthoImage {
    let mut samples = Vec::new();
    for row in 0..3_u32 {
        for column in 0..3_u32 {
            let corner = (row == 0 || row == 2) && (column == 0 || column == 2);
            samples.push(if corner {
                PlaneSample::Absent
            } else {
                PlaneSample::Present(120.0)
            });
        }
    }
    OrthoImage {
        width: 3,
        height: 3,
        column_mm: 1.0,
        row_mm: 1.0,
        samples,
    }
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn a_masked_plane_uploads_on_a_tabled_route_whose_container_excludes_zero() {
    // The container is [100, 149] and the present stored value 120.0 is a
    // whole integer inside it. PS3.3 C.11.2.1.2.1: the folded table serves
    // modality(120) = 120 * 2 - 1024 = -784, above the window's high edge
    // -822, so every present texel draws 255. The placeholder at an absent
    // texel is the container's own `first`, 100.0, inside the range, so the
    // upload is accepted where a 0.0 placeholder would refuse
    // `SampleOutsideTable` whole, and the mask draws byte 0 at the corners.
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::Tabled {
            first: 100,
            count: 50,
        },
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    let shown = graph.show_ortho(
        &context,
        &adapter,
        viewport,
        &tabled_plane(),
        Background::Mask,
        None,
    );
    assert!(shown.is_ok());
    assert_eq!(graph.uploads(), 1);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(read_bytes(&context, &texture, 3, 3), expected(255));
}

#[test]
#[ignore = "needs a real adapter, run by the gpu gate"]
fn a_stack_upload_after_a_masked_plane_restores_the_all_present_mask() {
    // PS3.3 C.11.2.1.2.1: the staged modality value 100.5 * 2 - 1024 = -823
    // draws 170. A masked plane first marks the corners absent, then a
    // stack upload with no mask of its own restores the all-present mask,
    // so every texel draws 170 and no corner keeps the background byte 0.
    let Some((adapter, mut context)) = session() else {
        println!("this machine resolved tier C, so there is no device");
        return;
    };
    let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba8Unorm);
    assert!(built.is_ok());
    let Ok(mut graph) = built else { return };
    let chain = chain(false);
    let (view, texture) = target(context.device(), 3, 3);
    let registered = graph.register_stored(
        &context,
        &adapter,
        view,
        3,
        3,
        Pass::Stack(StackPass {
            voi: params(&chain),
            blend: BlendMode::Composite,
        }),
        StoredRoute::PreApplied,
    );
    assert!(registered.is_ok());
    let Ok(viewport) = registered else { return };
    assert!(graph.set_voi(&context, viewport, &chain).is_ok());
    assert!(
        graph
            .show_ortho(
                &context,
                &adapter,
                viewport,
                &plane(),
                Background::Mask,
                None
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
    assert_eq!(
        read_bytes(&context, &texture, 3, 3),
        expected(PRESENT_BYTE_NORMAL)
    );
    let uploaded = graph.upload_stored(&context, &adapter, viewport, 3, 3, &[STORED_PRESENT; 9]);
    assert!(uploaded.is_ok());
    assert_eq!(graph.uploads(), 2);
    assert_eq!(
        graph.tick(&context),
        FrameOutcome::Submitted {
            viewports: 1,
            passes: 1
        }
    );
    assert_eq!(
        read_bytes(&context, &texture, 3, 3),
        vec![[170, 170, 170, 255]; 9]
    );
}

#[test]
fn tier_c_mask_draws_byte_zero_at_a_corner_and_the_same_present_bytes() {
    let mut raster = match CpuRaster::open(3.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let device = raster.device();
    let length =
        usize::try_from(device[0]).unwrap_or(0) * usize::try_from(device[1]).unwrap_or(0) * 4;
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(false),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, expected(PRESENT_BYTE_NORMAL));

    // The inverted window maps the placeholder's own display value to 255, so
    // a substituted sample would read 255 here and only the mask reads 0.
    let mut raster = match CpuRaster::open(3.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(true),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, expected(PRESENT_BYTE_INVERTED));

    // The default mode keeps the F-X004 refusal and writes nothing.
    let mut raster = match CpuRaster::open(3.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![7_u8; length];
    let refused = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(false),
        &plane(),
        Background::Refuse,
        quality,
        &mut out,
    );
    assert!(matches!(refused, Err(OrthoError::PlaneIncomplete)));
    assert_eq!(out, vec![7_u8; length]);
}

/// The frame the spaced view must draw. Source column 1 covers device
/// columns 0 and 1 and source column 2 covers device column 2, rows
/// unchanged, so the absent corners land on device column 2 of the first
/// and last row only.
fn spaced(present: u8) -> Vec<[u8; 4]> {
    let rows: [[u8; 3]; 3] = [
        [present, present, 0],
        [present, present, present],
        [present, present, 0],
    ];
    let mut frame = Vec::new();
    for row in rows {
        for byte in row {
            frame.push([byte, byte, byte, 255]);
        }
    }
    frame
}

#[test]
fn tier_c_mask_follows_the_raster_mapping_under_a_view_with_spacing() {
    // PS3.3 C.7.6.2.1.1 puts the index on the texel centre. With column
    // spacing 2 mm the raster's own half-texel map sends device column 0
    // and 1 to source column 1 and device column 2 to source column 2, and
    // leaves the rows unchanged. Device (0, 0) therefore draws the present
    // byte of source (0, 1), which a copy-time index such as
    // row * width + column cannot produce: it would read the absent corner
    // at index 0 and paint the background there.
    let mut raster = match CpuRaster::open(3.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let mut view = View::new();
    view.set_spacing(2.0, 1.0);
    let device = raster.device();
    let length =
        usize::try_from(device[0]).unwrap_or(0) * usize::try_from(device[1]).unwrap_or(0) * 4;
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &view,
        &presentation(false),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, spaced(PRESENT_BYTE_NORMAL));

    // The inverted window maps the placeholder's own display value to 255,
    // so a substituted sample would read 255 at the mapped absent texels
    // and only the mask reads 0.
    let mut raster = match CpuRaster::open(3.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let mut view = View::new();
    view.set_spacing(2.0, 1.0);
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &view,
        &presentation(true),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, spaced(PRESENT_BYTE_INVERTED));
}

/// The frame the smaller-source fixture must draw. PS3.3 C.7.6.2.1.1 puts
/// the index on the texel centre, so under the identity view a 3 by 3 plane
/// on a 6 by 6 canvas sends device column and row to the source texel of the
/// same number while both are under three and to nothing past it. The
/// raster draws the margin past the source grid as its opaque black.
fn smaller_source(present: u8) -> Vec<[u8; 4]> {
    let rows: [[u8; 6]; 3] = [
        [0, present, 0, 0, 0, 0],
        [present, present, present, 0, 0, 0],
        [0, present, 0, 0, 0, 0],
    ];
    let mut frame = Vec::new();
    for row in rows {
        for byte in row {
            frame.push([byte, byte, byte, 255]);
        }
    }
    for _ in 0..18 {
        frame.push([0, 0, 0, 255]);
    }
    frame
}

#[test]
fn tier_c_mask_draws_byte_zero_when_the_source_is_smaller_than_the_canvas() {
    // The source extent and the device extent differ, so the background
    // pass must carry the plane extent as the source and the canvas extent
    // as the target of its texel lookup. The inverted window maps the
    // placeholder's own display value to 255, so a substituted sample would
    // read 255 at a mapped absent texel and only the mask reads 0.
    let mut raster = match CpuRaster::open(6.0, 6.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let device = raster.device();
    let length =
        usize::try_from(device[0]).unwrap_or(0) * usize::try_from(device[1]).unwrap_or(0) * 4;
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(false),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, smaller_source(PRESENT_BYTE_NORMAL));

    // The inverted window again, for the same reason the equal-extent rows
    // carry it.
    let mut raster = match CpuRaster::open(6.0, 6.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(true),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, smaller_source(PRESENT_BYTE_INVERTED));
}

/// The frame the 6 by 3 canvas must draw. The device height equals the
/// source height, so the rows map one to one, and the device width is twice
/// the source width, so device columns 0, 1 and 2 map to source columns 0,
/// 1 and 2 while columns 3 to 5 fall past the source grid and stay opaque
/// black, the mapping the smaller-source row documents for the same plane.
/// The mapped absent corners sit at device (0, 0), (2, 0), (0, 2) and
/// (2, 2), and only the mask gives them 0.
fn non_square(present: u8) -> Vec<[u8; 4]> {
    let rows: [[u8; 6]; 3] = [
        [0, present, 0, 0, 0, 0],
        [present, present, present, 0, 0, 0],
        [0, present, 0, 0, 0, 0],
    ];
    let mut frame = Vec::new();
    for row in rows {
        for byte in row {
            frame.push([byte, byte, byte, 255]);
        }
    }
    frame
}

#[test]
fn tier_c_mask_draws_byte_zero_on_a_non_square_canvas() {
    // The canvas is 6 by 3, so the post-pass row pitch is the width 6. On
    // the square canvases of the rows above a height for width swap in that
    // pitch cannot be seen, and here it moves the mask write of the last
    // row onto drawn texels. The inverted window maps the placeholder's own
    // display value to 255, so a substituted sample would read 255 at a
    // mapped absent texel and only the mask reads 0. PS3.3 C.11.1 gives the
    // modality value 100.5 * 2 - 1024 = -823, and PS3.3 C.11.2.1.2.1 puts it
    // in the LINEAR
    // interval (-825, -822] at centre -823 and width 4, and
    // ((-823 + 823.5) / 3 + 0.5) * 255 = 170, which PS3.3 C.7.6.3.1.2's
    // MONOCHROME1 shape maps to 85.
    let mut raster = match CpuRaster::open(6.0, 3.0, 1.0) {
        Ok(raster) => raster,
        Err(_) => unreachable!("the canvas size is finite and positive"),
    };
    let device = raster.device();
    let length =
        usize::try_from(device[0]).unwrap_or(0) * usize::try_from(device[1]).unwrap_or(0) * 4;
    let quality = RasterQuality::Settled {
        generation: raster.generation(),
    };
    let mut out = vec![9_u8; length];
    let presented = present_cpu_plane(
        &mut raster,
        &View::new(),
        &presentation(true),
        &plane(),
        Background::Mask,
        quality,
        &mut out,
    );
    assert!(presented.is_ok());
    let frame: Vec<[u8; 4]> = out
        .chunks_exact(4)
        .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap_or([0, 0, 0, 0]))
        .collect();
    assert_eq!(frame, non_square(PRESENT_BYTE_INVERTED));
}
