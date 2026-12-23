//! Resolve a held volume box to its renderer atlas and queue the tensor pack.

use std::cell::RefCell;

use ocelli_cache::BrickKey;
use ocelli_compute::{VolumeTensorError, VolumeTensorPacker, VolumeTensorRegion};
use ocelli_render::{GpuContext, RenderGraph};

use super::{Residency, VolumeWorker, with_worker};

thread_local! {
    static PACKER: RefCell<Option<VolumeTensorPacker>> = const { RefCell::new(None) };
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
        let packer = cache.get_or_insert_with(|| VolumeTensorPacker::new(gpu));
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
