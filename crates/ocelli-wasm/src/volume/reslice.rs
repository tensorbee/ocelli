//! WebGPU reslice admission and publication for standalone worker planes.

use std::cell::RefCell;

use ocelli_cache::BrickKey;
use ocelli_compute::{ComputeCtx, ResliceKernel, ReslicePlane, ResliceSource};
use ocelli_render::FrameOutcome;
use ocelli_volume::{PlaneName, ResliceGrid, VoxelKind, named_grid, oblique_plane};

use super::ray::{stage_atlas_bricks, unpin_atlas_bricks};
use super::{
    CellWindow, PlanePrep, PlaneRequest, Residency, VoiFunction, VolumeRefusal, graph_refusal,
};

thread_local! {
    static RESLICE: RefCell<Option<ResliceKernel>> = const { RefCell::new(None) };
}

pub(super) struct Candidate {
    pub(super) grid: ResliceGrid,
    pub(super) absent: u32,
    spans: Vec<[u32; 2]>,
}

pub(super) fn available(viewport: u32) -> bool {
    crate::canvas::with_volume_graph(viewport, |_, ctx, _, _| Ok(ctx.supports_compute()))
        .unwrap_or(false)
}

pub(super) fn window_fits(
    residency: &Residency,
    request: PlaneRequest,
    window: CellWindow,
) -> bool {
    let Some((slope, intercept)) = residency.modality.rescale() else {
        return false;
    };
    let bound = match residency.volume.voxel {
        VoxelKind::U8 => 255.0,
        VoxelKind::I16 => 32768.0,
        VoxelKind::U16 => 65535.0,
        VoxelKind::F32 => return false,
    };
    // Bound the two fixed-point position roundings per axis, the eight
    // trilinear terms and their accumulation, and the stored-to-modality
    // rounding on both providers. The largest adjacent difference is
    // twice the signed magnitude or the full unsigned container range.
    let eps = f64::from(f32::EPSILON);
    let slope = f64::from(slope).abs();
    let interpolation = if matches!(request, PlaneRequest::Oblique { .. }) {
        24.0 * eps * bound * slope
    } else {
        0.0
    };
    let magnitude = bound * slope + f64::from(intercept).abs();
    // An implementation can flush subnormal shader intermediates to zero.
    let rescale = 3.0 * (eps * magnitude).max(f64::from(f32::MIN_POSITIVE));
    if magnitude + interpolation + rescale > f64::from(f32::MAX) {
        return false;
    }
    // LINEAR has slope 255/(width-1). LINEAR_EXACT and the steepest
    // point of SIGMOID both have slope 255/width.
    let span =
        f64::from(window.width) - f64::from(u8::from(window.function == VoiFunction::Linear));
    span > 0.0 && (interpolation + rescale) * 255.0 <= span * 0.25
}

pub(super) fn prepare(
    residency: &Residency,
    base: PlaneName,
    request: PlaneRequest,
) -> Option<Candidate> {
    let volume = &residency.volume;
    if !volume.is_complete() || volume.voxel == VoxelKind::F32 {
        return None;
    }
    let grid = match request {
        PlaneRequest::Named(name, index) => named_grid(volume, name, f64::from(index)).ok()?,
        PlaneRequest::Oblique {
            horizontal,
            vertical,
        } => volume
            .oblique_grid(oblique_plane(volume, base, horizontal, vertical).ok()?)
            .ok()?,
        PlaneRequest::AcquiredSpatial(_) => return None,
    };
    let width = grid.geometry.columns;
    let height = grid.geometry.rows;
    let count = width.checked_mul(height)?;
    // Match the renderer's texture and scratch admission before evaluating
    // boundary geometry. Larger grids retain the established CPU route.
    if count == 0 || count > 4 * 1024 * 1024 || width > 8192 || height > 8192 {
        return None;
    }
    if matches!(request, PlaneRequest::Named(..)) {
        return Some(Candidate {
            grid,
            absent: 0,
            spans: vec![[0, width]; usize::try_from(height).ok()?],
        });
    }
    let scale = grid
        .geometry
        .origin
        .x
        .abs()
        .max(grid.geometry.origin.y.abs())
        .max(grid.geometry.origin.z.abs())
        .max(volume.origin.x.abs())
        .max(volume.origin.y.abs())
        .max(volume.origin.z.abs())
        + f64::from(width) * grid.geometry.column_mm
        + f64::from(height) * grid.geometry.row_mm;
    let smallest_spacing = volume.spacing.into_iter().fold(f64::INFINITY, f64::min);
    if 32.0 * f64::EPSILON * scale / smallest_spacing > 1.0 / 16_777_216.0 {
        return None;
    }
    let mut spans = Vec::with_capacity(usize::try_from(height).ok()?);
    let mut absent = 0;
    for row in 0..height {
        let mut span = [0, 0];
        for column in 0..width {
            let index = volume.oblique_voxel(&grid.geometry, column, row);
            let inside = index
                .into_iter()
                .zip(volume.dims)
                .all(|(value, dim)| (0.0..=f64::from(dim - 1)).contains(&value));
            if !inside {
                continue;
            }
            if span[1] == 0 {
                span = [column, column + 1];
            } else if span[1] == column {
                span[1] += 1;
            } else {
                // An ill-conditioned patient transform can split the span
                // through rounding at a volume face. Keep its CPU result.
                return None;
            }
        }
        absent += width - (span[1] - span[0]);
        spans.push(span);
    }
    Some(Candidate {
        grid,
        absent,
        spans,
    })
}

pub(super) fn draw(
    viewport: u32,
    residency: &Residency,
    prep: &PlanePrep,
    candidate: &Candidate,
    draw: u64,
) -> Result<Option<bool>, VolumeRefusal> {
    let moving = crate::canvas::volume_move_surface(viewport, false)?;
    let drawn = crate::canvas::with_volume_graph(viewport, |graph, ctx, adapter, id| {
        let volume = &residency.volume;
        let grid = volume.brick_grid();
        let Some(count) = grid.grid.into_iter().try_fold(1_u32, u32::checked_mul) else {
            return Ok(None);
        };
        if count > graph.volume_ray_cell_capacity(ctx, volume.voxel.into(), grid.dims, grid.edge) {
            return Ok(None);
        }
        let keys: Vec<_> = volume
            .ready_bricks()
            .into_iter()
            .map(|brick| BrickKey {
                volume: residency.brick_volume(),
                time: residency.time,
                level: 0,
                brick,
            })
            .collect();
        let mut pins = Vec::with_capacity(keys.len());
        if stage_atlas_bricks(graph, (ctx, adapter), volume, 0, &keys, &mut pins).is_err() {
            return Ok(None);
        }
        let rendered = (|| {
            let cells: Option<Vec<_>> = keys
                .iter()
                .map(|key| {
                    let ([x, y, z], _) = graph.brick_atlas_cell(key)?;
                    Some([x, y, z, 0])
                })
                .collect();
            let Some(cells) = cells else {
                return Ok(None);
            };
            let Some(chain) = prep.chain.as_ref() else {
                return Err(VolumeRefusal::Window);
            };
            if prep.needs_chain {
                graph.set_voi(ctx, id, chain).map_err(graph_refusal)?;
            }
            let extent = [
                candidate.grid.geometry.columns,
                candidate.grid.geometry.rows,
            ];
            let outcome = graph
                .draw_resliced_ortho(
                    ctx,
                    id,
                    extent,
                    (prep.camera, prep.dpr),
                    prep.cell_plane.stamp,
                    |graph, values, presence, modality| {
                        let atlas = graph.brick_texture(keys.first()?)?;
                        RESLICE.with(|cache| {
                            let mut cache = cache.try_borrow_mut().ok()?;
                            if cache.as_ref().is_none_or(|kernel| !kernel.belongs_to(ctx)) {
                                *cache = ResliceKernel::new(ctx).ok();
                            }
                            let kernel = cache.as_mut()?;
                            let mut encoder = ctx.device().create_command_encoder(
                                &wgpu::CommandEncoderDescriptor {
                                    label: Some("ocelli volume reslice"),
                                },
                            );
                            kernel
                                .encode(
                                    &mut ComputeCtx::new(ctx, &mut encoder),
                                    ResliceSource {
                                        atlas,
                                        cells: &cells,
                                        dims: grid.dims,
                                        edge: grid.edge,
                                    },
                                    ReslicePlane {
                                        first: candidate.grid.first,
                                        across: candidate.grid.across,
                                        down: candidate.grid.down,
                                        spans: &candidate.spans,
                                        modality,
                                    },
                                    values,
                                    presence,
                                )
                                .ok()?;
                            Some(encoder.finish())
                        })
                    },
                )
                .map_err(graph_refusal)?;
            if outcome == Some(FrameOutcome::DeviceLost) {
                return Err(VolumeRefusal::DeviceLost);
            }
            Ok(outcome.map(|outcome| {
                let presented = super::tick_presented(graph, id, outcome);
                if presented && let Some(stamp) = graph.held_plane(id) {
                    super::record_graph_drawn(draw, stamp, None);
                }
                presented
            }))
        })();
        unpin_atlas_bricks(graph, &mut pins);
        rendered
    });
    if !matches!(drawn, Ok(Some(true)))
        && let Some(previous) = moving.refusal_restores()
    {
        crate::canvas::volume_move_surface_to(viewport, previous)?;
    }
    drawn
}

pub(super) fn clear() {
    RESLICE.with(|cache| cache.replace(None));
}
