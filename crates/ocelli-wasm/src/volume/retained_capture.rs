//! Capture references come from the source hold that supplied the displayed cell.

use super::{PlaneStamp, VolumeWorker, plane_index, staged_slice};

/// Capture source kinds on the private worker wire.
const ACQUIRED: u32 = 0;
const REFORMAT: u32 = 1;
const SLAB: u32 = 2;
#[cfg(target_arch = "wasm32")]
const RAY: u32 = 3;

impl VolumeWorker {
    fn capture_provenance(&self, handle: u32, viewport: u32, kind: u32) -> Option<String> {
        if self.fusion.owns_viewport(viewport) {
            return None;
        }
        let index = self.cell_index(viewport).ok()?;
        let cell = self.cells.get(index)?.as_ref()?;
        let residency = self.residencies.iter().find(|resident| {
            resident.id == u64::from(handle)
                && resident.id == cell.residency
                && resident.holds.contains(&viewport)
        })?;
        let sources = residency.capture_sources.as_ref()?;

        #[cfg(target_arch = "wasm32")]
        if cell.ray.is_some() || kind == RAY {
            return (kind == RAY && cell.ray.is_some())
                .then(|| sources.provenance_json(None))
                .flatten();
        }

        let drawn = cell.drawn?;
        if let Some(slab) = &cell.slab {
            let stamp = PlaneStamp::new(slab.mode, slab.index, slab.horizontal, slab.vertical);
            return (kind == SLAB && stamp == drawn)
                .then(|| sources.provenance_json(None))
                .flatten();
        }
        if drawn != cell.held.as_ref()?.stamp {
            return None;
        }
        match (kind, drawn.mode()) {
            (ACQUIRED, 0) => {
                let position = plane_index(drawn.index()).ok()?;
                let spatial = staged_slice(&residency.stack_slice, position)?;
                sources.provenance_json(Some(usize::try_from(spatial).ok()?))
            }
            (REFORMAT, 1..=5) => sources.provenance_json(None),
            _ => None,
        }
    }
}

/// Read the exact held source set only on an explicit capture. WebGPU
/// also presents its held row for the caller to copy in the same turn.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn volume_capture_provenance(
    handle: u32,
    viewport: u32,
    kind: u32,
) -> Result<Option<String>, String> {
    use crate::surface_state::SurfaceRow;
    use ocelli_render::{caps::Tier, graph::Dirty};

    let snapshot = super::with_worker(|worker| {
        let provenance = worker.capture_provenance(handle, viewport, kind)?;
        let cell = worker
            .cells
            .get(worker.cell_index(viewport).ok()?)?
            .as_ref()?;
        let expected = match kind {
            RAY => SurfaceRow::Ray,
            SLAB => SurfaceRow::Slab,
            _ => SurfaceRow::Plane,
        };
        Some((
            provenance,
            cell.cpu.is_some(),
            expected,
            cell.drawn,
            cell.ray,
        ))
    })
    .flatten();
    let Some((provenance, cpu, expected, stamp, ray)) = snapshot else {
        return Ok(None);
    };
    if !cpu {
        crate::canvas::with_volume_surface_row(
            viewport,
            crate::canvas::SurfacePublication::Ordinary,
            |graph, context, adapter, id, surface| {
                let owned = match expected {
                    SurfaceRow::Plane => stamp.is_some() && graph.held_plane(id) == stamp,
                    SurfaceRow::Slab => {
                        stamp.is_some() && graph.held_slab(id).map(|slab| slab.plane()) == stamp
                    }
                    SurfaceRow::Solid => false,
                    SurfaceRow::Ray => {
                        ray.is_some()
                            && graph.held_volume_ray_camera(id) == ray.map(|ray| ray.camera())
                    }
                };
                let dirty = graph.dirty(id).map_err(super::graph_refusal)?;
                if surface.holds() != expected || !owned || dirty.any() {
                    return Err(super::VolumeRefusal::RayNotPresented);
                }
                if adapter.resolution().caps.tier != Tier::A {
                    return Ok(());
                }
                if !graph.can_replay_volume_capture(id) {
                    return Err(super::VolumeRefusal::RayNotPresented);
                }
                graph
                    .mark_dirty(
                        id,
                        Dirty {
                            camera: true,
                            ..Dirty::default()
                        },
                    )
                    .map_err(super::graph_refusal)?;
                let outcome = graph.tick(context);
                if !super::tick_presented(graph, id, outcome) {
                    return Err(super::VolumeRefusal::RayNotPresented);
                }
                Ok(())
            },
        )
        .map_err(|_| "capture-raster".to_owned())?;
    }
    Ok(Some(provenance))
}

#[cfg(test)]
pub(super) fn capture_provenance(handle: u32, viewport: u32, kind: u32) -> Option<String> {
    super::with_worker(|worker| worker.capture_provenance(handle, viewport, kind)).flatten()
}
