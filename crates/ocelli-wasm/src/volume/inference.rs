//! Resolve a held volume box to its renderer atlas and queue the tensor pack.

use std::cell::RefCell;

use ocelli_cache::BrickKey;
use ocelli_compute::{VolumeTensorError, VolumeTensorPacker, VolumeTensorRegion};
use ocelli_render::{DeviceIdentity, GpuContext, RenderGraph};

use super::{Residency, VolumeWorker, with_worker};

thread_local! {
    static PACKER: RefCell<Option<(DeviceIdentity, VolumeTensorPacker)>> = const { RefCell::new(None) };
}

const STALE: &str = "gpu-inference-stale";
const INVALID_TENSOR: &str = "gpu-inference-invalid-tensor";
const UNAVAILABLE: &str = "gpu-inference-unavailable";
const NOT_RESIDENT: &str = "gpu-inference-volume-not-resident";

fn held_source(worker: &VolumeWorker, viewport: u32, handle: u32) -> Option<&Residency> {
    let id = u64::from(handle);
    if worker.cell_residency(viewport) != Some(id) {
        return None;
    }
    worker
        .residencies
        .iter()
        .find(|source| source.id == id && source.holds.contains(&viewport))
}

/// Check the addressed residency independently of the renderer generation.
pub(crate) fn is_held(viewport: u32, handle: u32) -> bool {
    with_worker(|worker| held_source(worker, viewport, handle).is_some()).unwrap_or(false)
}

/// Queue a level-zero snapshot on the same borrowed graph that resolves
/// the atlas cells. No host brick data is read or uploaded by this route.
pub(crate) fn pack(
    graph: &RenderGraph,
    gpu: &GpuContext,
    viewport: u32,
    handle: u32,
    origin: [u32; 3],
    extent: [u32; 3],
    output: &wgpu::Buffer,
) -> Result<(), &'static str> {
    with_worker(|worker| {
        let source = held_source(worker, viewport, handle).ok_or(STALE)?;
        pack_held(graph, gpu, source, origin, extent, output)
    })
    .unwrap_or(Err(STALE))
}

/// Resolve the static source, its stack ordering and the seed's spatial slice.
pub(crate) fn prompt_geometry(
    viewport: u32,
    handle: u32,
    index: u32,
) -> Result<([u32; 3], u32), &'static str> {
    with_worker(|worker| {
        let source = held_source(worker, viewport, handle).ok_or(STALE)?;
        if source.times != 1 {
            return Err(UNAVAILABLE);
        }
        let slice = super::staged_slice(&source.stack_slice, index).ok_or(INVALID_TENSOR)?;
        Ok((source.dims, slice))
    })
    .unwrap_or(Err(STALE))
}

/// For a prompted mask, the GPU texture layers are either spatial z indices
/// or one layer for the seed. Missing stack entries bind no texture.
pub(crate) fn prompt_layers(
    viewport: u32,
    handle: u32,
    seed: u32,
    propagate: bool,
) -> Result<Box<[Option<u32>]>, &'static str> {
    with_worker(|worker| {
        let source = held_source(worker, viewport, handle).ok_or(STALE)?;
        let depth = source.dims[2];
        Ok(source
            .stack_slice
            .iter()
            .map(|&z| {
                if propagate {
                    (z < depth).then_some(z)
                } else {
                    (z == seed).then_some(0)
                }
            })
            .collect())
    })
    .unwrap_or(Err(STALE))
}

/// Admit and pin every level-zero brick until the GPU pack is submitted.
pub(crate) fn pack_prompt_volume(
    graph: &mut RenderGraph,
    gpu: &GpuContext,
    adapter: &ocelli_render::ResolvedAdapter,
    viewport: u32,
    handle: u32,
    output: &wgpu::Buffer,
) -> Result<(), &'static str> {
    with_worker(|worker| {
        let source = held_source(worker, viewport, handle).ok_or(STALE)?;
        let volume = &source.volume;
        let grid = volume.brick_grid();
        let count = grid
            .grid
            .into_iter()
            .try_fold(1_u32, u32::checked_mul)
            .ok_or(INVALID_TENSOR)?;
        if count > graph.volume_ray_cell_capacity(gpu, volume.voxel.into(), grid.dims, grid.edge) {
            return Err(NOT_RESIDENT);
        }
        let keys: Vec<_> = volume
            .ready_bricks()
            .into_iter()
            .map(|brick| BrickKey {
                volume: source.brick_volume(),
                time: source.time,
                level: 0,
                brick,
            })
            .collect();
        if keys.len() != count as usize {
            return Err(NOT_RESIDENT);
        }
        let mut pins = Vec::with_capacity(keys.len());
        super::ray::stage_atlas_bricks(graph, (gpu, adapter), volume, 0, &keys, &mut pins)
            .map_err(|_| NOT_RESIDENT)?;
        let outcome = pack_held(graph, gpu, source, [0; 3], grid.dims, output);
        super::ray::unpin_atlas_bricks(graph, &mut pins);
        outcome
    })
    .unwrap_or(Err(STALE))
}

fn pack_held(
    graph: &RenderGraph,
    gpu: &GpuContext,
    source: &Residency,
    origin: [u32; 3],
    extent: [u32; 3],
    output: &wgpu::Buffer,
) -> Result<(), &'static str> {
    let grid = source.volume.brick_grid();
    let (slope, intercept) = source.modality.rescale().ok_or(UNAVAILABLE)?;
    let last_voxel = |origin: u32, extent: u32| {
        extent
            .checked_sub(1)
            .and_then(|last| origin.checked_add(last))
            .ok_or(INVALID_TENSOR)
    };
    let [ox, oy, oz] = origin;
    let [width, height, depth] = extent;
    let end = [
        last_voxel(ox, width)?,
        last_voxel(oy, height)?,
        last_voxel(oz, depth)?,
    ];
    let [first_x, first_y, first_z] = grid.brick_of(origin).map_err(|_| INVALID_TENSOR)?;
    let [last_x, last_y, last_z] = grid.brick_of(end).map_err(|_| INVALID_TENSOR)?;
    let key = |brick| BrickKey {
        volume: source.brick_volume(),
        time: source.time,
        level: 0,
        brick,
    };
    let atlas = graph
        .brick_texture(&key([first_x, first_y, first_z]))
        .ok_or(NOT_RESIDENT)?;

    let count = [
        last_x - first_x + 1,
        last_y - first_y + 1,
        last_z - first_z + 1,
    ]
    .into_iter()
    .try_fold(1_u32, u32::checked_mul)
    .and_then(|count| usize::try_from(count).ok())
    .ok_or(INVALID_TENSOR)?;
    let mut atlas_origins = Vec::new();
    atlas_origins
        .try_reserve_exact(count)
        .map_err(|_| INVALID_TENSOR)?;
    for z in first_z..=last_z {
        for y in first_y..=last_y {
            for x in first_x..=last_x {
                let brick = [x, y, z];
                let key = key(brick);
                let (atlas_origin, uploaded_extent) =
                    graph.brick_atlas_cell(&key).ok_or(NOT_RESIDENT)?;
                if graph.brick_texture(&key) != Some(atlas)
                    || grid.extent_of(brick).ok() != Some(uploaded_extent)
                {
                    return Err(NOT_RESIDENT);
                }
                let [x, y, z] = atlas_origin;
                atlas_origins.push([x, y, z, 0]);
            }
        }
    }

    PACKER.with(|cache| {
        let mut cache = cache.try_borrow_mut().map_err(|_| STALE)?;
        if cache
            .as_ref()
            .is_none_or(|(owner, _)| !owner.belongs_to(gpu))
        {
            *cache = Some((gpu.device_identity(), VolumeTensorPacker::new(gpu)));
        }
        let (_, packer) = cache.as_mut().ok_or(STALE)?;
        packer
            .pack(
                gpu,
                atlas,
                VolumeTensorRegion {
                    origin,
                    extent,
                    brick_edge: grid.edge,
                    atlas_origins: &atlas_origins,
                    rescale: [slope, intercept],
                },
                output,
            )
            .map_err(|error| match error {
                VolumeTensorError::Unavailable => UNAVAILABLE,
                VolumeTensorError::Stale => STALE,
                VolumeTensorError::Layout => INVALID_TENSOR,
            })
    })
}

mod export;
pub(crate) use export::{ExportProvenance, ExportReadback, write_export};
