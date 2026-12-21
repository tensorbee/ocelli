//! The volume worker owns the ray's applied camera, brick set and draw facts.

use js_sys::DataView;
use ocelli_cache::{AtlasFormat, BrickKey, BrickSample, ChunkFootprint, VolumeId};
use ocelli_render::{
    BlendMode, FrameOutcome, GpuContext, GraphError, OpacityPreset, OpacityTable, RayAxis,
    RenderGraph, StoredRoute, ViewportId, VoiParams, VolumeBrick, VolumePass, VolumeRayCamera,
    VolumeRaySource, colour::VolumeRayColour, device_extent, sampled_texture_limit,
};
use ocelli_viewport::view::f32_from_f64;
use ocelli_volume::{Footprint, VoxelKind};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::canvas::{
    SurfacePublication, volume_drop_ray_row_in_frame, volume_move_surface_to,
    volume_register_ray_row, with_volume_graph, with_volume_named_row, with_volume_surface_row,
};
use crate::surface_state::{MovePlan, SurfaceRow};

use super::lod::{
    BindingPlan, LodReadout, LodUnavailable, binding_level, plan_binding, prefetch_shift,
};
use super::ray_appearance::RayAppearance;
use super::{
    CAPACITY, CellWindow, LutChain, RayScratch, Residency, VolumeRefusal, VolumeWorker, chain_of,
    glue, graph_refusal, tick_presented, with_worker,
};

const REQUEST_BYTES: usize = 64;
const REPLY_BYTES: usize = 188;
/// F-120. The level readout's four words start here in every ray reply.
const LOD_AT: usize = 92;
const APPEARANCE_REQUEST_BYTES: usize = 304;
const APPEARANCE_REPLY_BYTES: usize = 360;
const COST_REQUEST_BYTES: usize = 64;
const COST_REPLY_BYTES: usize = 80;

struct RayCost {
    level: u32,
    format: AtlasFormat,
    footprint: ChunkFootprint,
    budget: u64,
    used: u64,
}

enum RayCostRefusal {
    Unavailable(u32),
    Volume(VolumeRefusal),
}

impl From<VolumeRefusal> for RayCostRefusal {
    fn from(refusal: VolumeRefusal) -> Self {
        Self::Volume(refusal)
    }
}

/// Price one proposed view without binding or drawing it. The caller owns
/// both fixed buffers and validates the page generation before asking.
#[wasm_bindgen(js_name = volume_ray_cost)]
pub fn volume_ray_cost(request: &DataView, reply: &DataView) -> bool {
    if request.byte_length() != COST_REQUEST_BYTES || reply.byte_length() != COST_REPLY_BYTES {
        return false;
    }
    let viewport = request.get_uint32_endian(0, true);
    let handle = request.get_uint32_endian(4, true);
    let sequence = request.get_uint32_endian(8, true);
    let controls = core::array::from_fn(|index| request.get_float64_endian(16 + index * 8, true));
    let depth = request.get_float64_endian(56, true);
    let depth = if depth.is_nan() {
        None
    } else if (0.0..=1.0).contains(&depth) {
        Some(depth)
    } else {
        return false;
    };
    with_worker(|worker| {
        for at in (0..COST_REPLY_BYTES).step_by(4) {
            reply.set_uint32_endian(at, 0, true);
        }
        reply.set_uint32_endian(64, sequence, true);
        match worker.ray_cost(handle, viewport, controls, depth) {
            Ok(cost) => {
                let format = match cost.format {
                    AtlasFormat::U8 => 0,
                    AtlasFormat::I16 => 1,
                    AtlasFormat::U16 => 2,
                    AtlasFormat::F32 => 3,
                };
                reply.set_uint32_endian(8, cost.level, true);
                reply.set_uint32_endian(12, cost.footprint.cells, true);
                reply.set_uint32_endian(16, cost.footprint.grid_bricks, true);
                reply.set_uint32_endian(20, format, true);
                write_counter(reply, 24, cost.footprint.cell_bytes);
                write_counter(reply, 32, cost.footprint.indirection_bytes);
                write_counter(reply, 40, cost.footprint.estimated_bytes);
                write_counter(reply, 48, cost.budget);
                write_counter(reply, 56, cost.used);
                reply.set_uint32_endian(72, cost.footprint.grid_bricks, true);
            }
            Err(RayCostRefusal::Unavailable(reason)) => {
                reply.set_uint32_endian(4, reason, true);
                reply.set_uint32_endian(68, reason, true);
            }
            Err(RayCostRefusal::Volume(reason)) => {
                reply.set_uint32_endian(0, reason.code(), true);
            }
        }
        true
    })
    .unwrap_or(false)
}

#[derive(Clone, Copy)]
pub(super) struct AppliedRay {
    time: u32,
    times: u32,
    request: [f64; 5],
    camera: VolumeRayCamera,
    /// F-121. The level the held binding draws, so a refused camera change
    /// restores that level's keys and camera.
    level: u32,
    /// F-122. The accepted Depth position, so a refused request restores the
    /// held band and a later request measures direction against it.
    depth: Option<f64>,
    /// F-122. The last valid signed Depth direction, carried through a pan or
    /// zoom so a later step against it still counts as a reversal. Zero when
    /// the Depth control has not stepped or an invalidation cleared it.
    direction: i8,
    resident: u32,
    total: u32,
    brick_uploads: u64,
    submissions: u64,
    /// F-122. The graph's own-resource trace at the accepted draw: the
    /// configured budget, the current charge and the highest charge seen.
    budget_bytes: u64,
    used_bytes: u64,
    peak_bytes: u64,
    /// F-122. Reused committed cells and cells that needed a fresh cell.
    hits: u64,
    misses: u64,
    /// F-122. Speculative cells admitted and released by lookahead.
    speculative_admissions: u64,
    speculative_releases: u64,
    /// F-122. Lookahead keys the signed Depth direction selected.
    prefetch_candidates: u64,
    /// F-122. Speculative cells an accepted bind promoted to mandatory.
    speculative_promotions: u64,
}

impl AppliedRay {
    pub(super) fn camera(self) -> VolumeRayCamera {
        self.camera
    }

    fn write_record(&self, record: &DataView, at: usize, residency: u32) {
        record.set_uint32_endian(at, 0, true);
        write_counter(record, at + 4, u64::from(residency));
        for (index, value) in self.request.into_iter().enumerate() {
            record.set_float64_endian(at + 12 + index * 8, value, true);
        }
        for (index, value) in [
            self.camera.extent[0],
            self.camera.extent[1],
            self.resident,
            self.total,
        ]
        .into_iter()
        .enumerate()
        {
            record.set_uint32_endian(at + 52 + index * 4, value, true);
        }
        record.set_float64_endian(at + 68, self.camera.millimetres_per_pixel, true);
        write_counter(record, at + 76, self.brick_uploads);
        write_counter(record, at + 84, self.submissions);
        // F-122. Bytes 108 to 148 carry the own-resource trace and the
        // residency hit and miss counters, beside the F-120 level readout.
        write_counter(record, at + 108, self.budget_bytes);
        write_counter(record, at + 116, self.used_bytes);
        write_counter(record, at + 124, self.peak_bytes);
        write_counter(record, at + 132, self.hits);
        write_counter(record, at + 140, self.misses);
        write_counter(record, at + 148, self.speculative_admissions);
        write_counter(record, at + 156, self.speculative_releases);
        write_counter(record, at + 164, self.prefetch_candidates);
        write_counter(record, at + 172, self.speculative_promotions);
        record.set_uint32_endian(at + 180, self.time, true);
        record.set_uint32_endian(at + 184, self.times, true);
    }
}

/// F-122. Whether two fitted cameras share an orientation. Orbit changes
/// the patient axes, so a tolerance compares them without a float equality.
fn axes_match(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> bool {
    left.iter()
        .zip(right)
        .all(|(first, second)| first.iter().zip(second).all(|(a, b)| (a - b).abs() <= 1e-9))
}

fn counter_from(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn write_counter(record: &DataView, at: usize, value: u64) {
    let [a, b, c, d, e, f, g, h] = value.to_le_bytes();
    record.set_uint32_endian(at, u32::from_le_bytes([a, b, c, d]), true);
    record.set_uint32_endian(at + 4, u32::from_le_bytes([e, f, g, h]), true);
}

#[derive(Clone, Copy)]
struct RayCandidate {
    handle: u32,
    held_handle: u64,
    time: u32,
    times: u32,
    viewport: u32,
    row: ViewportId,
    request: [f64; 5],
    camera: VolumeRayCamera,
    /// F-121. The level this candidate draws.
    level: u32,
    /// F-122. The Depth position this candidate draws.
    depth: Option<f64>,
    /// F-122. The direction a later step is measured against, kept across a
    /// pan or zoom that left the Depth unchanged.
    direction: i8,
    previous: Option<AppliedRay>,
    resident: u32,
    total: u32,
    /// F-122. Lookahead keys the signed Depth direction selected.
    prefetch_candidates: u64,
    /// The candidate bound a key set different from the held binding's.
    rebound: bool,
    /// The selection footprint both bindings were computed with, F-296.
    footprint: Footprint,
    movement: MovePlan,
    dirty: bool,
}

struct FrameRay {
    handle: u32,
    viewport: u32,
    candidate: Result<RayCandidate, VolumeRefusal>,
    drawn: Option<Result<AppliedRay, VolumeRefusal>>,
    lod: LodReadout,
}

/// Apply one animation frame's ray requests in one graph tick. Each cell
/// contributes two 32-bit identifiers and five 64-bit controls. Each
/// 188-byte reply starts with a refusal code or zero, followed by facts.
/// Bytes 92 to 108 are the F-120 level readout in both cases: state, level,
/// visible bricks and total bricks of that level, so a `ray-capacity`
/// refusal still names the level F-121 would draw.
/// Both views belong to the worker JS heap and are reused between frames.
#[wasm_bindgen(js_name = volume_draw_rays)]
pub fn volume_draw_rays(requests: &DataView, replies: &DataView, count: usize) -> bool {
    if count == 0
        || count > CAPACITY
        || requests.byte_length() < count * REQUEST_BYTES
        || replies.byte_length() < count * REPLY_BYTES
    {
        return false;
    }
    with_worker(|worker| {
        let mut prepared: [Option<FrameRay>; CAPACITY] = core::array::from_fn(|_| None);
        let mut seen = [false; CAPACITY];
        for (index, slot) in prepared.iter_mut().take(count).enumerate() {
            let at = index * REQUEST_BYTES;
            let handle = requests.get_uint32_endian(at, true);
            let viewport = requests.get_uint32_endian(at + 4, true);
            let request =
                core::array::from_fn(|lane| requests.get_float64_endian(at + 8 + lane * 8, true));
            // F-122. The Depth position rides byte 48. A non-finite or
            // out-of-range value, which the full-volume reset writes as NaN,
            // means the whole volume.
            let depth = requests.get_float64_endian(at + 48, true);
            let depth = if depth.is_finite() && (0.0..=1.0).contains(&depth) {
                Some(depth)
            } else {
                None
            };
            // F-122. The focused prefetch control at byte 56. Every ordinary
            // request leaves it 1, so lookahead runs by default.
            let prefetch = requests.get_uint32_endian(at + 56, true) != 0;
            let time = requests.get_uint32_endian(at + 60, true);
            let unique = usize::try_from(viewport)
                .ok()
                .and_then(|index| seen.get_mut(index))
                .is_some_and(|slot| !core::mem::replace(slot, true));
            let (candidate, lod) = if unique {
                let candidate = if worker
                    .residencies
                    .iter()
                    .any(|member| member.id == u64::from(handle) && member.time == time)
                {
                    worker.prepare_ray(handle, viewport, request, depth, true, prefetch)
                } else {
                    worker.ray_lod = LodReadout::Unavailable(LodUnavailable::View);
                    Err(VolumeRefusal::WrongResidency)
                };
                (candidate, worker.ray_lod)
            } else {
                (
                    Err(VolumeRefusal::NoCell),
                    LodReadout::Unavailable(LodUnavailable::View),
                )
            };
            *slot = Some(FrameRay {
                handle,
                viewport,
                candidate,
                drawn: None,
                lod,
            });
        }
        present_frame(&mut prepared);
        let mut touched = [None; CAPACITY];
        for (slot, ray) in touched.iter_mut().zip(prepared.iter()) {
            *slot = ray.as_ref().map(|ray| (ray.viewport, ray.handle));
        }
        for (
            index,
            FrameRay {
                handle,
                viewport,
                candidate,
                drawn,
                lod,
            },
        ) in prepared.into_iter().flatten().enumerate()
        {
            let at = index * REPLY_BYTES;
            for (lane, word) in lod.words().into_iter().enumerate() {
                replies.set_uint32_endian(at + LOD_AT + lane * 4, word, true);
            }
            let result = candidate.and_then(|ray| {
                worker.finish_ray(ray, drawn.unwrap_or(Err(VolumeRefusal::RayNotPresented)))
            });
            match result {
                Ok(applied) => applied.write_record(replies, at, handle),
                Err(refusal) => {
                    replies.set_uint32_endian(at, refusal.clone().code(), true);
                    worker.push_refused(viewport, refusal, u64::from(handle));
                }
            }
        }
        for (viewport, handle) in touched.into_iter().flatten() {
            if let Some(member) = worker
                .residencies
                .iter()
                .find(|member| member.id == u64::from(handle))
            {
                settle_ray_bricks(viewport, member.brick_volume());
            }
        }
        true
    })
    .unwrap_or(false)
}

struct AppearanceFacts {
    controls: RayAppearance,
    centre: [f64; 3],
    brick_uploads: u64,
    submissions: u64,
    presented: bool,
}

impl AppearanceFacts {
    fn write(&self, reply: &DataView, handle: u32) {
        reply.set_uint32_endian(0, 0, true);
        reply.set_uint32_endian(4, handle, true);
        reply.set_uint32_endian(
            8,
            u32::from(self.controls.opacity == OpacityPreset::Ramp),
            true,
        );
        reply.set_uint32_endian(
            12,
            u32::from(self.controls.colour == VolumeRayColour::Stops),
            true,
        );
        reply.set_float32_endian(16, self.controls.shade.ambient(), true);
        reply.set_float32_endian(20, self.controls.shade.diffuse(), true);
        let planes = self.controls.planes();
        reply.set_uint32_endian(24, u32::try_from(planes.len()).unwrap_or_default(), true);
        reply.set_uint32_endian(28, u32::from(self.presented), true);
        for (lane, coordinate) in self.centre.into_iter().enumerate() {
            reply.set_float64_endian(32 + lane * 8, coordinate, true);
        }
        write_counter(reply, 56, self.brick_uploads);
        write_counter(reply, 64, self.submissions);
        for (index, plane) in planes.iter().enumerate() {
            let at = 72 + index * 48;
            for (lane, value) in plane.origin_mm.into_iter().chain(plane.normal).enumerate() {
                reply.set_float64_endian(at + lane * 8, value, true);
            }
        }
        for at in (72 + planes.len() * 48..APPEARANCE_REPLY_BYTES).step_by(8) {
            reply.set_float64_endian(at, 0.0, true);
        }
    }
}

/// Apply one tagged appearance change to an already presented ray.
/// Request words are viewport, residency, tag and argument, followed by
/// f64 shade weights or up to six point and normal records. The reply
/// contains the applied controls, patient centre, and graph counters.
#[wasm_bindgen(js_name = volume_ray_appearance)]
pub fn volume_ray_appearance(request: &DataView, reply: &DataView) -> bool {
    if request.byte_length() != APPEARANCE_REQUEST_BYTES
        || reply.byte_length() != APPEARANCE_REPLY_BYTES
    {
        return false;
    }
    let viewport = request.get_uint32_endian(0, true);
    let handle = request.get_uint32_endian(4, true);
    let tag = request.get_uint32_endian(8, true);
    let argument = request.get_uint32_endian(12, true);
    let result = with_worker(|worker| {
        worker.change_ray_appearance(viewport, handle, tag, argument, |at| {
            request.get_float64_endian(at, true)
        })
    })
    .unwrap_or(Err(VolumeRefusal::TableBusy));
    match result {
        Ok(applied) => applied.write(reply, handle),
        Err(refusal) => reply.set_uint32_endian(0, refusal.code(), true),
    }
    true
}

impl VolumeWorker {
    pub(super) fn prefetch_timepoint(&mut self, viewport: u32, handle: u64) {
        let Some((held, footprint)) = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .and_then(|cell| cell.ray.map(|ray| (ray, cell.ray_appearance.footprint())))
        else {
            return;
        };
        if held.level != 0 && self.ensure_pyramid(handle).is_err() {
            return;
        }
        let Some(member) = self.residencies.iter().find(|member| member.id == handle) else {
            return;
        };
        let Ok(grid) = member.volume.brick_grid_at(held.level) else {
            return;
        };
        let Ok((geometry, _, _)) = level_geometry(&member.volume, held.level) else {
            return;
        };
        let mut keys = core::mem::take(&mut self.ray_keys);
        let [next, _, _] = &mut keys;
        let format = BrickSample::from(member.volume.voxel);
        let capacity = with_volume_graph(viewport, |graph, ctx, _, _| {
            Ok(graph.volume_ray_cell_capacity(ctx, format, geometry.dims, grid.edge))
        });
        if let Ok(capacity) = capacity
            && visible_keys(
                member,
                &held.camera,
                held.level,
                footprint,
                held.depth,
                next,
            )
            .is_ok()
        {
            upload_prefetch(viewport, member, held.level, next, capacity, held.resident);
        }
        self.ray_keys = keys;
    }

    fn change_ray_appearance(
        &mut self,
        viewport: u32,
        handle: u32,
        tag: u32,
        argument: u32,
        read: impl Fn(usize) -> f64,
    ) -> Result<AppearanceFacts, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.cpu.is_some() {
            return Err(VolumeRefusal::TierCUnavailable);
        }
        let residency = self
            .residencies
            .iter()
            .find(|resident| resident.id == u64::from(handle))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        if cell.residency != residency.id {
            return Err(VolumeRefusal::WrongResidency);
        }
        if glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let held = cell.ray.as_mut().ok_or(VolumeRefusal::RayNotPresented)?;
        let previous = cell.ray_appearance;
        let candidate = previous.changed(tag, argument, read)?;
        // F-296. Turning diffuse on or off changes which bricks a ray reads,
        // so the held camera rebinds to the new footprint before the change
        // presents, and back to the previous footprint if it is refused.
        let footprint = candidate.footprint();
        let rebind = footprint != previous.footprint();
        let held_plan = BindingPlan {
            resident: held.resident,
            total: held.total,
        };
        let mut plan = held_plan;
        if rebind {
            let [next, _, _] = &mut self.ray_keys;
            let staged = (|| {
                visible_keys(
                    residency,
                    &held.camera,
                    held.level,
                    footprint,
                    held.depth,
                    next,
                )?;
                let visible = u32::try_from(next.len()).map_err(|_| VolumeRefusal::RayCapacity)?;
                let (geometry, _, _) = level_geometry(&residency.volume, held.level)?;
                let edge = residency
                    .volume
                    .brick_grid_at(held.level)
                    .map_err(VolumeRefusal::Volume)?
                    .edge;
                let sample = ocelli_cache::BrickSample::from(residency.volume.voxel);
                let slots = with_volume_graph(viewport, |graph, ctx, _adapter, _id| {
                    Ok(graph.volume_ray_cell_capacity(ctx, sample, geometry.dims, edge))
                })?;
                let fitted = plan_binding(visible, Some(held_plan), false, slots)?;
                next.truncate(
                    usize::try_from(fitted.resident).map_err(|_| VolumeRefusal::RayCapacity)?,
                );
                stage_ready_bricks(
                    viewport,
                    residency,
                    held.level,
                    next,
                    held.depth,
                    &mut self.ray_scratch,
                )?;
                Ok(fitted)
            })();
            match staged {
                Ok(fitted) => plan = fitted,
                Err(refusal) => {
                    settle_ray_bricks(viewport, residency.brick_volume());
                    return Err(refusal);
                }
            }
        }
        let mut staged = false;
        let publication = SurfacePublication::RayAppearance;
        let result =
            with_volume_surface_row(viewport, publication, |graph, ctx, _, row, surface| {
                if surface.holds() != SurfaceRow::Ray
                    || graph.held_volume_ray_camera(row) != Some(held.camera)
                    || !graph.volume_ray_surface_matches(row, held.camera.extent)
                {
                    return Err(VolumeRefusal::RayNotPresented);
                }
                set_ray_appearance(graph, ctx, row, candidate)?;
                staged = true;
                let presented = present_ray_appearance(graph, ctx, row)?;
                if !graph.volume_ray_surface_settled(row, held.camera.extent) {
                    return Err(VolumeRefusal::RayNotPresented);
                }
                Ok((graph.brick_uploads(), graph.submissions(), presented))
            });
        // The edited Tier B canvas copies last, so a refusal cannot
        // display the candidate. Restore the held uniforms before the
        // next tick. Even a refused restoration copy retains the old
        // bitmap and leaves submitted rows dirty for another draw.
        let (brick_uploads, submissions, presented) = match result {
            Ok(counters) => counters,
            Err(refusal) => {
                if rebind {
                    restore_binding(
                        viewport,
                        residency,
                        *held,
                        true,
                        previous.footprint(),
                        &mut self.ray_keys,
                        &mut self.ray_scratch,
                    );
                }
                if (staged || rebind) && !glue::device_lost() {
                    let _ =
                        with_volume_surface_row(viewport, publication, |graph, ctx, _, row, _| {
                            set_ray_appearance(graph, ctx, row, previous)?;
                            present_ray_appearance(graph, ctx, row)
                        });
                }
                settle_ray_bricks(viewport, residency.brick_volume());
                return Err(refusal);
            }
        };
        held.resident = plan.resident;
        held.total = plan.total;
        if rebind {
            settle_ray_bricks(viewport, residency.brick_volume());
        }
        cell.ray_appearance = candidate;
        held.brick_uploads = brick_uploads;
        held.submissions = submissions;
        let volume = &residency.volume;
        let point = volume.voxel_world(
            volume
                .dims
                .map(|dim| f64::from(dim.saturating_sub(1)) * 0.5),
        );
        Ok(AppearanceFacts {
            controls: candidate,
            centre: [point.x, point.y, point.z],
            brick_uploads,
            submissions,
            presented,
        })
    }

    /// Fit the camera, report its level, then stage its visible bricks.
    ///
    /// `ray_lod` holds the readout for this request afterwards, including
    /// when the request is refused.
    fn prepare_ray(
        &mut self,
        handle: u32,
        viewport: u32,
        controls: [f64; 5],
        depth: Option<f64>,
        advance_bricks: bool,
        prefetch: bool,
    ) -> Result<RayCandidate, VolumeRefusal> {
        self.ray_lod = LodReadout::Unavailable(LodUnavailable::View);
        let camera = self.fit_ray_camera(handle, viewport, controls, true)?;
        let mut keys = core::mem::take(&mut self.ray_keys);
        if let Some(grid) = self
            .residencies
            .iter()
            .find(|residency| residency.id == u64::from(handle))
            .and_then(|residency| {
                let [x, y, z] = residency.volume.brick_grid().grid;
                usize::try_from(x.checked_mul(y)?.checked_mul(z)?).ok()
            })
        {
            for buffer in &mut keys {
                buffer.reserve(grid.saturating_sub(buffer.len()));
            }
        }
        let footprint = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .map_or(Footprint::Cells, |cell| cell.ray_appearance.footprint());
        let [_, _, level_keys] = &mut keys;
        let view = match depth {
            Some(position) => camera
                .depth_view_box(position)
                .unwrap_or_else(|| camera.view_box()),
            None => camera.view_box(),
        };
        self.ray_lod = self.level_readout(u64::from(handle), &view, footprint, level_keys);
        let level = binding_level(self.ray_lod);
        let staged = self.stage_prepared_ray(
            handle,
            viewport,
            controls,
            camera,
            level,
            depth,
            advance_bricks,
            prefetch,
            &mut keys,
        );
        self.ray_keys = keys;
        staged
    }

    /// The camera for a ray request, after every cell and residency check.
    fn fit_ray_camera(
        &self,
        handle: u32,
        viewport: u32,
        controls: [f64; 5],
        allow_time_candidate: bool,
    ) -> Result<VolumeRayCamera, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.cpu.is_some() {
            return Err(VolumeRefusal::TierCUnavailable);
        }
        let id = u64::from(handle);
        let residency = self
            .residencies
            .iter()
            .find(|residency| residency.id == id)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        if cell.residency != residency.id
            && (!allow_time_candidate || cell.temporal_candidate != Some(residency.id))
        {
            return Err(VolumeRefusal::WrongResidency);
        }
        if cell.seg_selection.is_some() {
            return Err(VolumeRefusal::SegMode);
        }
        if glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let extent = device_extent(cell.css_width, cell.css_height, cell.dpr)
            .map_err(|_| VolumeRefusal::RayCamera)?;
        let [azimuth, elevation, pan_x, pan_y, zoom] = controls;
        VolumeRayCamera::fit(
            &residency.volume,
            [extent.0, extent.1],
            azimuth,
            elevation,
            [pan_x, pan_y],
            zoom,
        )
        .map_err(|_| VolumeRefusal::RayCamera)
    }

    fn ray_cost(
        &mut self,
        handle: u32,
        viewport: u32,
        controls: [f64; 5],
        depth: Option<f64>,
    ) -> Result<RayCost, RayCostRefusal> {
        let camera = self.fit_ray_camera(handle, viewport, controls, false)?;
        let cell = self
            .cells
            .get(self.cell_index(viewport)?)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let footprint = cell.ray_appearance.footprint();
        let residency = self
            .residencies
            .iter()
            .find(|residency| residency.id == u64::from(handle))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let volume = &residency.volume;
        residency
            .pyramid
            .cost_ready(
                volume,
                self.resident_bytes()
                    .saturating_add(self.temporal_staged_bytes(None)),
                self.residency_budget,
            )
            .map_err(RayCostRefusal::Unavailable)?;
        let Some(held) = cell.ray else {
            return Err(RayCostRefusal::Unavailable(4));
        };
        let [azimuth, elevation, pan_x, pan_y, _] = controls;
        let camera_axes = [azimuth.rem_euclid(360.0), elevation, pan_x, pan_y];
        let [azimuth, elevation, pan_x, pan_y, _] = held.request;
        let held_axes = [azimuth, elevation, pan_x, pan_y];
        if camera_axes.map(f64::to_bits) != held_axes.map(f64::to_bits)
            || depth.map(f64::to_bits) != held.depth.map(f64::to_bits)
        {
            return Err(VolumeRefusal::RayCamera.into());
        }
        let view = match depth {
            Some(position) => camera
                .depth_view_box(position)
                .ok_or(VolumeRefusal::RayCamera)?,
            None => camera.view_box(),
        };
        let level = volume
            .select_level(&view)
            .map_err(|_| VolumeRefusal::RayCamera)?;
        let (geometry, origin_mm, _) = level_geometry(volume, level)?;
        let camera = camera
            .at_level(geometry.dims, geometry.spacing, origin_mm)
            .ok_or(VolumeRefusal::RayCamera)?;
        let [x, y, z] = volume
            .brick_grid_at(level)
            .map_err(VolumeRefusal::Volume)?
            .grid;
        let total = x
            .checked_mul(y)
            .and_then(|extent| extent.checked_mul(z))
            .ok_or(VolumeRefusal::RayCapacity)?;
        let keys = &mut self.ray_keys[2];
        let required = usize::try_from(total).map_err(|_| VolumeRefusal::RayCapacity)?;
        if keys.capacity() < required {
            return Err(VolumeRefusal::RayCapacity.into());
        }
        visible_keys(residency, &camera, level, footprint, depth, keys)?;
        let cells = u32::try_from(keys.len()).map_err(|_| VolumeRefusal::RayCapacity)?;
        let format = AtlasFormat::of_sample(BrickSample::from(volume.voxel));
        let footprint = format
            .chunk_footprint(cells, total)
            .ok_or(VolumeRefusal::RayCapacity)?;
        let (budget, used) = with_volume_graph(viewport, |graph, _, _, _| {
            Ok((
                graph.ray_residency_budget(),
                graph.ray_residency_pressure().used,
            ))
        })?;
        Ok(RayCost {
            level,
            format,
            footprint,
            budget: u64::try_from(budget).map_err(|_| VolumeRefusal::RayCapacity)?,
            used: u64::try_from(used).map_err(|_| VolumeRefusal::RayCapacity)?,
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "F-120 and F-121 add the worker's selection buffers and level beside the request, camera and progressive flag"
    )]
    fn stage_prepared_ray(
        &mut self,
        handle: u32,
        viewport: u32,
        controls: [f64; 5],
        camera: VolumeRayCamera,
        level: u32,
        depth: Option<f64>,
        advance_bricks: bool,
        prefetch: bool,
        keys: &mut [Vec<BrickKey>; 3],
    ) -> Result<RayCandidate, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        let residency = self
            .residencies
            .iter()
            .find(|residency| residency.id == u64::from(handle))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let [azimuth, elevation, pan_x, pan_y, zoom] = controls;
        let request = [azimuth.rem_euclid(360.0), elevation, pan_x, pan_y, zoom];
        let previous = cell.ray;
        let held_residency = self
            .residencies
            .iter()
            .find(|member| member.id == cell.residency);
        if previous.is_none() {
            let window = cell.window.as_ref().ok_or(VolumeRefusal::Window)?;
            let chain = chain_of(&residency.modality, residency.photometric, window)?;
            open_row(viewport, residency, &chain)?;
            // F-121 and F-122. Pre-size the per-request scratch at row
            // registration: level 0's step count and the admitted atlas cell
            // capacity. A coarse-to-finer zoom then refills both vectors
            // without growing them on the request path.
            let (geometry, _, _) = level_geometry(&residency.volume, 0)?;
            let edge = residency
                .volume
                .brick_grid_at(0)
                .map_err(VolumeRefusal::Volume)?
                .edge;
            let sample = ocelli_cache::BrickSample::from(residency.volume.voxel);
            let slots = with_volume_graph(viewport, |graph, ctx, _adapter, _id| {
                Ok(graph.volume_ray_cell_capacity(ctx, sample, geometry.dims, edge))
            })?;
            let (steps, bricks) = residency
                .volume
                .ray_scratch_capacities(slots)
                .map_err(VolumeRefusal::Volume)?;
            self.ray_scratch
                .flags
                .reserve(steps.saturating_sub(self.ray_scratch.flags.len()));
            self.ray_scratch
                .bricks
                .reserve(bricks.saturating_sub(self.ray_scratch.bricks.len()));
            self.ray_scratch
                .pinned
                .reserve(bricks.saturating_sub(self.ray_scratch.pinned.len()));
        }
        let footprint = cell.ray_appearance.footprint();
        let prepared = stage_ray(
            handle,
            viewport,
            residency,
            held_residency,
            cell.window.as_ref(),
            request,
            camera,
            level,
            depth,
            previous,
            advance_bricks,
            prefetch,
            footprint,
            keys,
            &mut self.ray_scratch,
        )
        .and_then(|mut candidate| {
            if previous.is_none() {
                with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _, row| {
                    set_ray_appearance(graph, ctx, row, cell.ray_appearance)?;
                    candidate.dirty = graph.dirty(row).map_err(graph_refusal)?.any();
                    Ok(())
                })?;
            }
            Ok(candidate)
        });
        if prepared.is_err() && previous.is_none() {
            let _ = volume_drop_ray_row_in_frame(viewport);
        }
        prepared
    }

    fn finish_ray(
        &mut self,
        ray: RayCandidate,
        outcome: Result<AppliedRay, VolumeRefusal>,
    ) -> Result<AppliedRay, VolumeRefusal> {
        match outcome {
            Ok(applied) => {
                if ray.held_handle != u64::from(ray.handle) {
                    finish_time_binding(ray.viewport);
                }
                self.commit_time_candidate(ray.viewport, u64::from(ray.handle));
                let index = self.cell_index(ray.viewport)?;
                let cell = self
                    .cells
                    .get_mut(index)
                    .and_then(Option::as_mut)
                    .ok_or(VolumeRefusal::NoCell)?;
                cell.ray = Some(applied);
                if cell.solid.take().is_some() {
                    let _ = crate::canvas::volume_release_solid_row(ray.viewport);
                }
                Ok(applied)
            }
            Err(refusal) => {
                if ray.prefetch_candidates != 0 {
                    release_speculative(ray.viewport);
                }
                if let Some(restore) = ray.movement.refusal_restores() {
                    let _ = volume_move_surface_to(ray.viewport, restore);
                }
                if let Some(held) = ray.previous {
                    if let Some(residency) = self
                        .residencies
                        .iter()
                        .find(|residency| residency.id == ray.held_handle)
                    {
                        let mut keys = core::mem::take(&mut self.ray_keys);
                        let mut scratch = core::mem::take(&mut self.ray_scratch);
                        restore_binding(
                            ray.viewport,
                            residency,
                            held,
                            ray.rebound,
                            ray.footprint,
                            &mut keys,
                            &mut scratch,
                        );
                        if ray.held_handle != u64::from(ray.handle) {
                            let window = self
                                .cell_index(ray.viewport)
                                .ok()
                                .and_then(|index| self.cells.get(index))
                                .and_then(Option::as_ref)
                                .and_then(|cell| cell.window.as_ref());
                            let _ = apply_ray_window(ray.viewport, residency, window);
                        }
                        self.ray_keys = keys;
                        self.ray_scratch = scratch;
                    }
                } else {
                    let _ = volume_drop_ray_row_in_frame(ray.viewport);
                }
                if ray.held_handle != u64::from(ray.handle) {
                    finish_time_binding(ray.viewport);
                }
                Err(refusal)
            }
        }
    }

    pub(super) fn active_ray_request(&self, viewport: u32) -> Option<(u32, [f64; 5])> {
        let cell = self.cells.get(self.cell_index(viewport).ok()?)?.as_ref()?;
        let applied = cell.ray?;
        Some((u32::try_from(cell.residency).ok()?, applied.request))
    }

    pub(super) fn preflight_ray_resize(
        &self,
        viewport: u32,
        target: [u32; 2],
    ) -> Result<(), VolumeRefusal> {
        let Some((handle, [azimuth, elevation, pan_x, pan_y, zoom])) =
            self.active_ray_request(viewport)
        else {
            return Ok(());
        };
        let residency = self
            .residencies
            .iter()
            .find(|resident| resident.id == u64::from(handle))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let camera = VolumeRayCamera::fit(
            &residency.volume,
            target,
            azimuth,
            elevation,
            [pan_x, pan_y],
            zoom,
        )
        .map_err(|_| VolumeRefusal::RayCamera)?;
        // F-121. The held binding's geometry is the drawn level's, so the
        // preflight camera has to be expressed in that level's index space.
        let level = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .and_then(|cell| cell.ray)
            .map_or(0, |ray| ray.level);
        let (geometry, origin_mm, _) = level_geometry(&residency.volume, level)?;
        let camera = camera
            .at_level(geometry.dims, geometry.spacing, origin_mm)
            .ok_or(VolumeRefusal::RayCamera)?;
        with_volume_named_row(viewport, SurfaceRow::Ray, |graph, _ctx, _adapter, row| {
            if graph.volume_ray_camera_fits(row, &camera, target) {
                Ok(())
            } else {
                Err(VolumeRefusal::RayCamera)
            }
        })
    }

    pub(super) fn reshow_ray(
        &mut self,
        viewport: u32,
        handle: u32,
        request: [f64; 5],
    ) -> Result<(), VolumeRefusal> {
        // F-122. A resize or recovery re-show keeps the held Depth band, so
        // the redraw selects the same bricks the held frame sampled.
        let depth = self
            .cells
            .get(self.cell_index(viewport)?)
            .and_then(Option::as_ref)
            .and_then(|cell| cell.ray.as_ref())
            .and_then(|ray| ray.depth);
        let finished = self.reshow_ray_once(viewport, handle, request, depth);
        // Settle on every outcome, including a refused prepare that dropped
        // a row after uploading, so recovery leaves no texture without an
        // owner. Review pass 4, D1.
        if let Some(member) = self
            .residencies
            .iter()
            .find(|member| member.id == u64::from(handle))
        {
            settle_ray_bricks(viewport, member.brick_volume());
        }
        finished
    }

    fn reshow_ray_once(
        &mut self,
        viewport: u32,
        handle: u32,
        request: [f64; 5],
        depth: Option<f64>,
    ) -> Result<(), VolumeRefusal> {
        let candidate = self.prepare_ray(handle, viewport, request, depth, false, false)?;
        let mut frame = [Some(FrameRay {
            handle,
            viewport,
            candidate: Ok(candidate),
            drawn: None,
            lod: self.ray_lod,
        })];
        present_frame(&mut frame);
        let [result] = frame;
        let outcome = result
            .and_then(|ray| ray.drawn)
            .unwrap_or(Err(VolumeRefusal::RayNotPresented));
        self.finish_ray(candidate, outcome).map(|_| ())
    }

    pub(super) fn take_active_rays(&mut self) -> Vec<(u32, u32, [f64; 5])> {
        self.cells
            .iter_mut()
            .flatten()
            .filter_map(|cell| {
                let ray = cell.ray.take()?;
                Some((
                    cell.viewport,
                    u32::try_from(cell.residency).ok()?,
                    ray.request,
                ))
            })
            .collect()
    }
}

fn set_ray_appearance(
    graph: &mut RenderGraph,
    ctx: &GpuContext,
    row: ViewportId,
    controls: RayAppearance,
) -> Result<(), VolumeRefusal> {
    graph
        .set_volume_ray_appearance(
            ctx,
            row,
            &OpacityTable::preset(controls.opacity),
            controls.colour,
            &controls.shade,
            controls.planes(),
        )
        .map_err(|error| match error {
            GraphError::ClipCount => VolumeRefusal::RayClipCount,
            GraphError::ClipNotFinite => VolumeRefusal::RayClipNotFinite,
            GraphError::ClipZeroNormal => VolumeRefusal::RayClipZeroNormal,
            error => graph_refusal(error),
        })
}

fn present_ray_appearance(
    graph: &mut RenderGraph,
    ctx: &GpuContext,
    row: ViewportId,
) -> Result<bool, VolumeRefusal> {
    if !graph.dirty(row).map_err(graph_refusal)?.any() {
        return Ok(false);
    }
    let outcome = graph.tick(ctx);
    if outcome == FrameOutcome::DeviceLost {
        return Err(VolumeRefusal::DeviceLost);
    }
    if !tick_presented(graph, row, outcome) {
        return Err(VolumeRefusal::RayNotPresented);
    }
    Ok(true)
}

fn open_row(viewport: u32, residency: &Residency, chain: &LutChain) -> Result<(), VolumeRefusal> {
    let volume = &residency.volume;
    let route = match volume.voxel {
        VoxelKind::U8 => StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
        VoxelKind::U16 => StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
        VoxelKind::I16 => StoredRoute::Tabled {
            first: -32_768,
            count: 65_536,
        },
        VoxelKind::F32 => return Err(VolumeRefusal::RayVoxel),
    };
    let voi = VoiParams::from_chain(chain).map_err(|_| VolumeRefusal::Window)?;
    let pass = VolumePass {
        blend: BlendMode::Composite,
        voi,
        axis: RayAxis::Slice,
        from_far: false,
    };
    volume_register_ray_row(viewport, residency.brick_volume(), pass, route)
}

fn apply_ray_window(
    viewport: u32,
    residency: &Residency,
    window: Option<&CellWindow>,
) -> Result<(), VolumeRefusal> {
    let window = window.ok_or(VolumeRefusal::Window)?;
    let chain = chain_of(&residency.modality, residency.photometric, window)?;
    with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _, row| {
        graph.set_voi(ctx, row, &chain).map_err(graph_refusal)
    })
}

/// F-120 and F-121. The `level` bricks the camera's ray hull meets, in
/// brick index order, intersected with the ready bricks.
///
/// The view box is in patient millimetres, so it is the same physical view
/// at every level. `select_bricks` maps the coarse cells through
/// `level_voxel_to_level0` and adds the level's own gradient margin, so a
/// coarse key never carries level-zero dimensions.
///
/// A progressive volume keeps level 0: `generate_pyramid` refuses an
/// incomplete volume, so `binding_level` returns 0 for an unavailable
/// readout and the level-zero ready list stays the one intersected.
///
/// An empty selection is a camera that sees none of the volume. It binds
/// the first ready brick instead, which no ray reaches, so the row stays
/// drawable and draws the same empty frame it did before culling.
fn visible_keys(
    residency: &Residency,
    camera: &VolumeRayCamera,
    level: u32,
    footprint: Footprint,
    depth: Option<f64>,
    keys: &mut Vec<BrickKey>,
) -> Result<(), VolumeRefusal> {
    let volume = &residency.volume;
    let view = match depth {
        Some(position) => camera
            .depth_view_box(position)
            .ok_or(VolumeRefusal::RayCamera)?,
        None => camera.view_box(),
    };
    volume
        .select_bricks_at_time(
            &view,
            level,
            footprint,
            residency.brick_volume(),
            residency.time,
            keys,
        )
        .map_err(|_| VolumeRefusal::RayCamera)?;
    if level == 0 && !volume.is_complete() {
        let ready = volume.ready_bricks();
        keys.retain(|key| ready.contains(&key.brick));
    }
    if keys.is_empty() {
        // A complete volume's first ready brick is `[0, 0, 0]`. Only a
        // partial one builds the ready list, which allocates on this frame
        // path. No residency reaches it today, since construct completes
        // every residency.
        let first = if volume.is_complete() {
            [0, 0, 0]
        } else {
            volume
                .ready_bricks()
                .first()
                .copied()
                .ok_or(VolumeRefusal::RayVoxel)?
        };
        keys.push(BrickKey {
            volume: residency.brick_volume(),
            time: residency.time,
            level,
            brick: first,
        });
    }
    Ok(())
}

/// F-121. A level's dimensions, spacing, patient origin and level-zero
/// minimum spacing, from the registered level geometry.
fn level_geometry(
    volume: &ocelli_volume::Volume,
    level: u32,
) -> Result<(ocelli_volume::Level, [f64; 3], f32), VolumeRefusal> {
    let stored = *volume.level(level).map_err(VolumeRefusal::Volume)?;
    let origin_index = volume
        .level_voxel_to_level0(level, [0.0, 0.0, 0.0])
        .map_err(VolumeRefusal::Volume)?;
    let origin = volume.voxel_world(origin_index);
    let reference = volume
        .level(0)
        .map_err(VolumeRefusal::Volume)?
        .spacing
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    Ok((
        stored,
        [origin.x, origin.y, origin.z],
        f32_from_f64(reference),
    ))
}

/// Upload any missing texture of `keys` and bind exactly those bricks at
/// `level`, with that level's geometry and the level-zero opacity reference.
fn stage_ready_bricks(
    viewport: u32,
    residency: &Residency,
    level: u32,
    keys: &[BrickKey],
    depth: Option<f64>,
    scratch: &mut RayScratch,
) -> Result<(), VolumeRefusal> {
    let volume = &residency.volume;
    let (geometry, origin_mm, reference) = level_geometry(volume, level)?;
    let full = volume.level(0).map_err(VolumeRefusal::Volume)?;
    let residency_capacity = full.dims.iter().copied().max().unwrap_or(0);
    let requested = geometry.dims.iter().copied().max().unwrap_or(0);
    let steps = geometry.dims[2];
    let edge = volume
        .brick_grid_at(level)
        .map_err(VolumeRefusal::Volume)?
        .edge;
    let flag_steps = usize::try_from(steps).map_err(|_| VolumeRefusal::RayCapacity)?;
    with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, adapter, id| {
        graph
            .volume_ray_capacity_fits(ctx, id, requested, steps, residency_capacity)
            .map_err(graph_refusal)?;
        let (hits, misses) = stage_atlas_bricks(
            graph,
            (ctx, adapter),
            volume,
            level,
            keys,
            &mut scratch.pinned,
        )?;
        scratch.bricks.clear();
        scratch.bricks.extend(keys.iter().map(|key| VolumeBrick {
            key: *key,
            coord: key.brick,
        }));
        scratch.flags.clear();
        scratch.flags.resize(flag_steps, 0);
        let bound = graph.bind_volume_ray(
            ctx,
            adapter,
            id,
            VolumeRaySource {
                bricks: scratch.bricks.as_slice(),
                time: residency.time,
                edge,
                dims: geometry.dims,
                flags: scratch.flags.as_slice(),
                sampled_limit: sampled_texture_limit(adapter),
                spacing_mm: geometry.spacing.map(f32_from_f64),
                origin_mm,
                direction: volume.direction.to_cols_array_2d(),
                opacity_reference_step_mm: reference,
                residency_capacity,
                depth_mm: depth,
            },
        );
        // The bind pinned the accepted keys itself, so the admission pins go
        // whether it accepted or refused.
        unpin_atlas_bricks(graph, &mut scratch.pinned);
        bound.map_err(|error| match error {
            GraphError::ResourcePressure | GraphError::IndirectionLimit => {
                VolumeRefusal::RayPressure
            }
            error => graph_refusal(error),
        })?;
        graph.note_ray_bind(keys, hits, misses);
        Ok(())
    })
}

/// Fill missing atlas cells and pin the complete candidate through binding
/// or command submission. A refusal releases every admission pin.
pub(super) fn stage_atlas_bricks(
    graph: &mut RenderGraph,
    (ctx, adapter): (&GpuContext, &ocelli_render::ResolvedAdapter),
    volume: &ocelli_volume::Volume,
    level: u32,
    keys: &[BrickKey],
    pinned: &mut Vec<BrickKey>,
) -> Result<(u64, u64), VolumeRefusal> {
    let expected = AtlasFormat::of_sample(BrickSample::from(volume.voxel));
    pinned.clear();
    let mut hits = 0_u64;
    let mut misses = 0_u64;
    // Pin reusable cells before the first miss can evict an upcoming key.
    for key in keys {
        if graph.residency_format(key) == Some(expected) {
            hits = hits.saturating_add(1);
            if graph.pin_ray_key(key) {
                pinned.push(*key);
            }
        } else {
            misses = misses.saturating_add(1);
        }
    }
    for key in keys {
        if graph.residency_format(key) == Some(expected) {
            continue;
        }
        let samples = graph.take_stamp_buffer();
        let brick = match volume.cut_level_brick_into(level, key.brick, samples) {
            Ok(brick) => brick,
            Err(error) => {
                unpin_atlas_bricks(graph, pinned);
                return Err(VolumeRefusal::Volume(error));
            }
        };
        match graph.upload_brick(ctx, adapter, *key, brick) {
            Ok(()) => {
                if graph.pin_ray_key(key) {
                    pinned.push(*key);
                }
            }
            Err((brick, error)) => {
                unpin_atlas_bricks(graph, pinned);
                graph.recycle_stamp_buffer(brick.samples);
                return Err(graph_refusal(error));
            }
        }
    }
    Ok((hits, misses))
}

/// Release the admission pins after the caller accepts or rejects the draw.
pub(super) fn unpin_atlas_bricks(graph: &mut RenderGraph, pinned: &mut Vec<BrickKey>) {
    for key in pinned.drain(..) {
        graph.unpin_ray_key(&key);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "F-120, F-121 and F-122 add the worker's selection buffers, level and depth beside the held ray, camera and progressive flag"
)]
fn stage_ray(
    handle: u32,
    viewport: u32,
    residency: &Residency,
    held_residency: Option<&Residency>,
    window: Option<&CellWindow>,
    request: [f64; 5],
    camera: VolumeRayCamera,
    level: u32,
    depth: Option<f64>,
    previous: Option<AppliedRay>,
    advance_bricks: bool,
    prefetch: bool,
    footprint: Footprint,
    keys: &mut [Vec<BrickKey>; 3],
    scratch: &mut RayScratch,
) -> Result<RayCandidate, VolumeRefusal> {
    let [next, held_keys, lookahead] = keys;
    let volume = &residency.volume;
    let (geometry, origin_mm, _) = level_geometry(volume, level)?;
    let camera = camera
        .at_level(geometry.dims, geometry.spacing, origin_mm)
        .ok_or(VolumeRefusal::RayCamera)?;
    let edge = volume
        .brick_grid_at(level)
        .map_err(VolumeRefusal::Volume)?
        .edge;
    let sample = ocelli_cache::BrickSample::from(volume.voxel);
    let slots = with_volume_graph(viewport, |graph, ctx, _adapter, _id| {
        Ok(graph.volume_ray_cell_capacity(ctx, sample, geometry.dims, edge))
    })?;
    visible_keys(residency, &camera, level, footprint, depth, next)?;
    let visible = u32::try_from(next.len()).map_err(|_| VolumeRefusal::RayCapacity)?;
    let held = previous.map(|held| BindingPlan {
        resident: held.resident,
        total: held.total,
    });
    let BindingPlan { resident, total } = plan_binding(visible, held, advance_bricks, slots)?;
    next.truncate(usize::try_from(resident).map_err(|_| VolumeRefusal::RayCapacity)?);
    // F-122. A step exists only while the Depth control moves. Entering a band
    // from the full volume is a forward or backward step against the centre,
    // but a reset to the full volume is not a reversal: it invalidates the old
    // direction and releases its lookahead.
    let step = match (depth, previous.and_then(|held| held.depth)) {
        (Some(now), Some(before)) if now > before + 1e-9 => 1i8,
        (Some(now), Some(before)) if now + 1e-9 < before => -1i8,
        (Some(now), None) if now > 0.5 + 1e-9 => 1i8,
        (Some(now), None) if now + 1e-9 < 0.5 => -1i8,
        _ => 0i8,
    };
    // Orbit, reset and a level change invalidate the held direction. Pan and
    // zoom keep the camera axes, so they carry a lookahead established by the
    // Depth control alone. Source replacement drops the old residency and its
    // speculative cells through the ordinary release path.
    let orbit =
        previous.is_some_and(|held| !axes_match(held.camera.patient_axes, camera.patient_axes));
    let level_change = previous.is_some_and(|held| held.level != level);
    let reset = depth.is_none() && previous.is_some_and(|held| held.depth.is_some());
    let time_change = held_residency.is_some_and(|held| held.id != residency.id);
    let replace_window = time_change
        && held_residency.is_some_and(|held| {
            held.modality != residency.modality || held.photometric != residency.photometric
        });
    let invalidated = orbit || level_change || reset || time_change;
    // F-122. The direction a later step is measured against. A step replaces
    // it, a pan or zoom leaves it alone, and an invalidation clears it with
    // the speculative cells it releases.
    let direction = if invalidated {
        0
    } else if step != 0 {
        step
    } else {
        previous.map_or(0, |held| held.direction)
    };
    let rebound = match previous {
        None => true,
        Some(_) if time_change => true,
        Some(held) => {
            visible_keys(
                residency,
                &held.camera,
                held.level,
                footprint,
                held.depth,
                held_keys,
            )?;
            held_keys
                .truncate(usize::try_from(held.resident).map_err(|_| VolumeRefusal::RayCapacity)?);
            held_keys != next || held.depth != depth
        }
    };
    let mut prefetch_candidates = 0_u64;
    // F-122. A reversal, orbit, reset or level change retires the stale
    // lookahead before the mandatory admission, so its cells are free for the
    // demand that follows. This runs even when the visible keys did not
    // change, because an orbit can keep the same set. A pan or zoom keeps the
    // carried direction, so it leaves the lookahead in place.
    let reversal =
        step != 0 && previous.is_some_and(|held| held.direction != 0 && held.direction != step);
    if time_change {
        let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, _ctx, _adapter, row| {
            graph
                .release_ray_prefetch_except(row, Some((residency.brick_volume(), residency.time)));
            Ok(())
        });
    } else if invalidated || reversal {
        release_speculative(viewport);
    }
    if rebound {
        // A failed staging keeps its uploads until the frame's sweep.
        stage_ready_bricks(viewport, residency, level, next, depth, scratch)?;
        // After the mandatory union is complete, spend only the remaining
        // admitted capacity on one adjacent brick-width of lookahead in the
        // signed Depth direction. An unchanged Depth starts no speculation.
        if prefetch && step != 0 && !invalidated {
            prefetch_keys(
                residency, &camera, level, footprint, depth, step, edge, next, lookahead,
            )?;
            prefetch_candidates = u64::try_from(lookahead.len()).unwrap_or(u64::MAX);
        }
    }
    let mut restore_surface = None;
    let prepared = volume_move_surface_to(viewport, SurfaceRow::Ray).and_then(|movement| {
        restore_surface = movement.refusal_restores();
        if replace_window {
            apply_ray_window(viewport, residency, window)?;
        }
        with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _adapter, row| {
            graph
                .set_volume_ray_camera(ctx, row, camera)
                .map_err(|error| match error {
                    GraphError::RayCameraUnavailable => VolumeRefusal::RayCamera,
                    error => graph_refusal(error),
                })?;
            Ok(RayCandidate {
                handle,
                held_handle: held_residency.map_or(u64::from(handle), |held| held.id),
                time: residency.time,
                times: residency.times,
                viewport,
                row,
                request,
                camera,
                level,
                depth,
                direction,
                previous,
                resident,
                total,
                prefetch_candidates,
                rebound,
                footprint,
                movement,
                dirty: graph.dirty(row).map_err(graph_refusal)?.any(),
            })
        })
    });
    if prepared.is_err() {
        if let Some(restore) = restore_surface {
            let _ = volume_move_surface_to(viewport, restore);
        }
        if let Some(held) = previous {
            restore_binding(
                viewport,
                held_residency.unwrap_or(residency),
                held,
                rebound,
                footprint,
                keys,
                scratch,
            );
        }
        if time_change {
            if replace_window && let Some(held) = held_residency {
                let _ = apply_ray_window(viewport, held, window);
            }
            finish_time_binding(viewport);
        }
    } else if prefetch_candidates != 0 {
        upload_prefetch(viewport, residency, level, lookahead, slots, resident);
    }
    prepared
}

fn finish_time_binding(viewport: u32) {
    let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, _ctx, _adapter, row| {
        graph.finish_volume_time_transition(row);
        Ok(())
    });
}

/// F-122. The keys one brick-width ahead of the mandatory hull in the signed
/// Depth direction, restricted to the selected level's ready bricks.
#[expect(
    clippy::too_many_arguments,
    reason = "the lookahead reads the residency, camera, level, footprint, band, direction, edge and both output buffers"
)]
fn prefetch_keys(
    residency: &Residency,
    camera: &VolumeRayCamera,
    level: u32,
    footprint: Footprint,
    depth: Option<f64>,
    direction: i8,
    edge: u32,
    mandatory: &[BrickKey],
    out: &mut Vec<BrickKey>,
) -> Result<(), VolumeRefusal> {
    out.clear();
    let Some(position) = depth else {
        return Ok(());
    };
    let Some(view) = camera.depth_view_box(position) else {
        return Ok(());
    };
    let volume = &residency.volume;
    let Some(shift) = prefetch_shift(
        camera.patient_axes[2],
        camera.direction_per_mm,
        edge,
        direction,
    ) else {
        return Ok(());
    };
    let centre = view.centre;
    let shifted = ocelli_volume::ViewBox {
        centre: ocelli_core::Pt::<ocelli_core::World>::new(
            centre.x + shift[0],
            centre.y + shift[1],
            centre.z + shift[2],
        ),
        axes: view.axes,
        half_extent_mm: view.half_extent_mm,
        millimetres_per_pixel: view.millimetres_per_pixel,
    };
    volume
        .select_bricks_at_time(
            &shifted,
            level,
            footprint,
            residency.brick_volume(),
            residency.time,
            out,
        )
        .map_err(|_| VolumeRefusal::RayCamera)?;
    out.retain(|key| !mandatory.contains(key));
    if level == 0 && !volume.is_complete() {
        let ready = volume.ready_bricks();
        out.retain(|key| ready.contains(&key.brick));
    }
    Ok(())
}

/// F-122. Upload the lookahead keys as speculative cells, using only the
/// capacity the mandatory union left. A refusal is ignored: the mandatory
/// image is already complete.
fn upload_prefetch(
    viewport: u32,
    residency: &Residency,
    level: u32,
    keys: &[BrickKey],
    capacity: u32,
    resident: u32,
) {
    if keys.is_empty() {
        return;
    }
    let volume = &residency.volume;
    let mut room = capacity.saturating_sub(resident);
    let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, adapter, row| {
        for key in keys {
            if graph.reuse_ray_prefetch(row, key) || room == 0 {
                continue;
            }
            let samples = graph.take_stamp_buffer();
            let Ok(brick) = volume.cut_level_brick_into(level, key.brick, samples) else {
                continue;
            };
            match graph.upload_speculative_brick(ctx, adapter, *key, brick) {
                Ok(()) => {
                    graph.reuse_ray_prefetch(row, key);
                    room = room.saturating_sub(1);
                }
                Err((brick, _)) => graph.recycle_stamp_buffer(brick.samples),
            }
        }
        Ok(())
    });
}

/// F-122. Release only this row's speculative demand after an invalidation.
fn release_speculative(viewport: u32) {
    let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, _ctx, _adapter, row| {
        graph.release_ray_prefetch(row);
        Ok(())
    });
}

/// F-120 decision 11, run once after every row of a frame has finished.
///
/// `RenderGraph::settle_volume_ray_bricks` keeps culled textures while the
/// residency fits the adapter's brick slots and some row binds it, and
/// releases the unbound ones otherwise. Running after the last row means
/// no row's refusal finds its held textures gone, whatever order rows
/// sharing a residency commit or refuse in. A first entry dropped in the
/// frame leaves its textures to the same rule: they go when no other row
/// binds the residency or it holds more than the slots, and otherwise stay
/// as culled textures within the slots.
fn settle_ray_bricks(viewport: u32, volume: VolumeId) {
    let _ = with_volume_graph(viewport, |graph, _ctx, _adapter, _id| {
        graph.settle_volume_ray_bricks(volume);
        Ok(())
    });
}

/// Put back the held camera and, when the candidate rebound, the held
/// binding, recomputed from the held camera because selection is a pure
/// function of camera and volume. Nothing is released during a frame, so
/// every held texture still exists and the rebind uploads nothing.
fn restore_binding(
    viewport: u32,
    residency: &Residency,
    held: AppliedRay,
    rebound: bool,
    footprint: Footprint,
    keys: &mut [Vec<BrickKey>; 3],
    scratch: &mut RayScratch,
) {
    if glue::device_lost() {
        return;
    }
    let [_, held_keys, _] = keys;
    if rebound
        && visible_keys(
            residency,
            &held.camera,
            held.level,
            footprint,
            held.depth,
            held_keys,
        )
        .is_ok()
        && let Ok(count) = usize::try_from(held.resident)
    {
        held_keys.truncate(count);
        let _ = stage_ready_bricks(
            viewport, residency, held.level, held_keys, held.depth, scratch,
        );
    }
    let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _adapter, row| {
        graph
            .set_volume_ray_camera(ctx, row, held.camera)
            .map_err(graph_refusal)
    });
}

fn present_frame(frame: &mut [Option<FrameRay>]) {
    let Some(first) = frame
        .iter()
        .flatten()
        .find(|ray| ray.candidate.is_ok())
        .map(|ray| ray.viewport)
    else {
        return;
    };
    let result = with_volume_named_row(first, SurfaceRow::Ray, |graph, ctx, _adapter, _row| {
        let outcome = graph.tick(ctx);
        if outcome == FrameOutcome::DeviceLost {
            return Err(VolumeRefusal::DeviceLost);
        }
        for slot in frame.iter_mut().flatten() {
            let Ok(ray) = &slot.candidate else { continue };
            slot.drawn = Some((|| {
                let repeat = !ray.dirty
                    && ray.previous.is_some_and(|held| {
                        held.camera == ray.camera && held.resident == ray.resident
                    });
                if !repeat && !tick_presented(graph, ray.row, outcome) {
                    return Err(VolumeRefusal::RayNotPresented);
                }
                let camera = graph
                    .held_volume_ray_camera(ray.row)
                    .ok_or(VolumeRefusal::RayNotPresented)?;
                Ok(AppliedRay {
                    time: ray.time,
                    times: ray.times,
                    request: ray.request,
                    camera,
                    level: ray.level,
                    depth: ray.depth,
                    direction: ray.direction,
                    resident: ray.resident,
                    total: ray.total,
                    brick_uploads: graph.brick_uploads(),
                    submissions: graph.submissions(),
                    budget_bytes: counter_from(graph.ray_residency_budget()),
                    used_bytes: counter_from(graph.ray_residency_pressure().used),
                    peak_bytes: counter_from(graph.ray_residency_stats().peak_used),
                    hits: graph.ray_residency_stats().hits,
                    misses: graph.ray_residency_stats().misses,
                    speculative_admissions: graph.ray_residency_stats().speculative_admissions,
                    speculative_releases: graph.ray_residency_stats().speculative_releases,
                    prefetch_candidates: ray.prefetch_candidates,
                    speculative_promotions: graph.ray_residency_stats().speculative_promotions,
                })
            })());
        }
        Ok(())
    });
    if let Err(refusal) = result {
        for slot in frame
            .iter_mut()
            .flatten()
            .filter(|ray| ray.candidate.is_ok())
        {
            slot.drawn = Some(Err(refusal.clone()));
        }
    }
}
