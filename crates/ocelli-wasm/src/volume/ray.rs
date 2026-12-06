//! The volume worker owns the ray's applied camera, brick set and draw facts.

use js_sys::DataView;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_render::{
    BlendMode, FrameOutcome, GpuContext, GraphError, OpacityPreset, OpacityTable, RayAxis,
    RenderGraph, StoredRoute, ViewportId, VoiParams, VolumeBrick, VolumePass, VolumeRayCamera,
    VolumeRaySource, colour::VolumeRayColour, device_extent, sampled_texture_limit,
};
use ocelli_viewport::view::f32_from_f64;
use ocelli_volume::VoxelKind;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::canvas::{
    SurfacePublication, volume_move_surface_to, volume_register_ray_row, volume_release_ray_row,
    with_volume_graph, with_volume_named_row, with_volume_surface_row,
};
use crate::surface_state::{MovePlan, SurfaceRow};

use super::ray_appearance::RayAppearance;
use super::{
    CAPACITY, LutChain, Residency, VolumeRefusal, VolumeWorker, chain_of, glue, graph_refusal,
    tick_presented, with_worker,
};

const REQUEST_BYTES: usize = 48;
const REPLY_BYTES: usize = 92;
const APPEARANCE_REQUEST_BYTES: usize = 304;
const APPEARANCE_REPLY_BYTES: usize = 360;

#[derive(Clone, Copy)]
pub(super) struct AppliedRay {
    request: [f64; 5],
    camera: VolumeRayCamera,
    resident: u32,
    total: u32,
    brick_uploads: u64,
    submissions: u64,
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
    }
}

fn write_counter(record: &DataView, at: usize, value: u64) {
    let [a, b, c, d, e, f, g, h] = value.to_le_bytes();
    record.set_uint32_endian(at, u32::from_le_bytes([a, b, c, d]), true);
    record.set_uint32_endian(at + 4, u32::from_le_bytes([e, f, g, h]), true);
}

#[derive(Clone, Copy)]
struct RayCandidate {
    handle: u32,
    viewport: u32,
    row: ViewportId,
    request: [f64; 5],
    camera: VolumeRayCamera,
    previous: Option<AppliedRay>,
    resident: u32,
    total: u32,
    movement: MovePlan,
    dirty: bool,
}

struct FrameRay {
    handle: u32,
    viewport: u32,
    candidate: Result<RayCandidate, VolumeRefusal>,
    drawn: Option<Result<AppliedRay, VolumeRefusal>>,
}

/// Apply one animation frame's ray requests in one graph tick. Each cell
/// contributes two 32-bit identifiers and five 64-bit controls. Each
/// 92-byte reply starts with a refusal code or zero, followed by facts.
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
            let unique = usize::try_from(viewport)
                .ok()
                .and_then(|index| seen.get_mut(index))
                .is_some_and(|slot| !core::mem::replace(slot, true));
            let candidate = if unique {
                worker.prepare_ray(handle, viewport, request, true)
            } else {
                Err(VolumeRefusal::NoCell)
            };
            *slot = Some(FrameRay {
                handle,
                viewport,
                candidate,
                drawn: None,
            });
        }
        present_frame(&mut prepared);
        for (
            index,
            FrameRay {
                handle,
                viewport,
                candidate,
                drawn,
            },
        ) in prepared.into_iter().flatten().enumerate()
        {
            let at = index * REPLY_BYTES;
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
                if staged && !glue::device_lost() {
                    let _ =
                        with_volume_surface_row(viewport, publication, |graph, ctx, _, row, _| {
                            set_ray_appearance(graph, ctx, row, previous)?;
                            present_ray_appearance(graph, ctx, row)
                        });
                }
                return Err(refusal);
            }
        };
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

    fn prepare_ray(
        &mut self,
        handle: u32,
        viewport: u32,
        controls: [f64; 5],
        advance_bricks: bool,
    ) -> Result<RayCandidate, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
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
        if cell.residency != residency.id {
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
        let camera = VolumeRayCamera::fit(
            &residency.volume,
            [extent.0, extent.1],
            azimuth,
            elevation,
            [pan_x, pan_y],
            zoom,
        )
        .map_err(|_| VolumeRefusal::RayCamera)?;
        let request = [azimuth.rem_euclid(360.0), elevation, pan_x, pan_y, zoom];
        let previous = cell.ray;
        if previous.is_none() {
            let window = cell.window.as_ref().ok_or(VolumeRefusal::Window)?;
            let chain = chain_of(&residency.modality, residency.photometric, window)?;
            open_row(viewport, residency, &chain)?;
        }
        let prepared = stage_ray(
            handle,
            viewport,
            residency,
            request,
            camera,
            previous,
            advance_bricks,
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
            let _ = volume_release_ray_row(viewport);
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
                if let Some(restore) = ray.movement.refusal_restores() {
                    let _ = volume_move_surface_to(ray.viewport, restore);
                }
                if let Some(held) = ray.previous {
                    if let Some(residency) = self
                        .residencies
                        .iter()
                        .find(|residency| residency.id == u64::from(ray.handle))
                    {
                        restore_binding(ray.viewport, residency, held, ray.resident);
                    }
                } else {
                    let _ = volume_release_ray_row(ray.viewport);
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
        let candidate = self.prepare_ray(handle, viewport, request, false)?;
        let mut frame = [Some(FrameRay {
            handle,
            viewport,
            candidate: Ok(candidate),
            drawn: None,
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
    let total = brick_total(residency)?;
    with_volume_graph(viewport, |graph, _ctx, _adapter, _id| {
        if total == 0 || total > graph.volume_ray_brick_slots() {
            return Err(VolumeRefusal::RayCapacity);
        }
        Ok(())
    })?;
    let voi = VoiParams::from_chain(chain).map_err(|_| VolumeRefusal::Window)?;
    let pass = VolumePass {
        blend: BlendMode::Composite,
        voi,
        axis: RayAxis::Slice,
        from_far: false,
    };
    volume_register_ray_row(viewport, VolumeId(residency.id), pass, route)
}

fn brick_total(residency: &Residency) -> Result<u32, VolumeRefusal> {
    let [x, y, z] = residency.volume.brick_grid().grid;
    x.checked_mul(y)
        .and_then(|xy| xy.checked_mul(z))
        .ok_or(VolumeRefusal::RayCapacity)
}

fn stage_ready_bricks(
    viewport: u32,
    residency: &Residency,
    count: u32,
) -> Result<(), VolumeRefusal> {
    let volume = &residency.volume;
    let keys: Vec<_> = volume
        .ready_bricks()
        .into_iter()
        .take(usize::try_from(count).map_err(|_| VolumeRefusal::RayCapacity)?)
        .map(|brick| BrickKey {
            volume: VolumeId(residency.id),
            level: 0,
            brick,
        })
        .collect();
    if u32::try_from(keys.len()).ok() != Some(count) {
        return Err(VolumeRefusal::RayVoxel);
    }
    with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, adapter, id| {
        for key in &keys {
            if graph.brick_texture(key).is_none() {
                let brick = volume
                    .cut_ready_brick(key.brick)
                    .map_err(VolumeRefusal::Volume)?;
                graph
                    .upload_brick(ctx, adapter, *key, brick)
                    .map_err(|(_, error)| graph_refusal(error))?;
            }
        }
        let bricks: Vec<_> = keys
            .iter()
            .map(|key| VolumeBrick {
                key,
                coord: key.brick,
            })
            .collect();
        let flags =
            vec![0; usize::try_from(volume.dims[2]).map_err(|_| VolumeRefusal::RayCapacity)?];
        graph
            .bind_volume_ray(
                ctx,
                adapter,
                id,
                VolumeRaySource {
                    bricks: &bricks,
                    edge: volume.brick_grid().edge,
                    dims: volume.dims,
                    flags: &flags,
                    sampled_limit: sampled_texture_limit(adapter),
                    spacing_mm: volume.spacing.map(f32_from_f64),
                    origin_mm: [volume.origin.x, volume.origin.y, volume.origin.z],
                    direction: volume.direction.to_cols_array_2d(),
                },
            )
            .map_err(graph_refusal)
    })
}

fn stage_ray(
    handle: u32,
    viewport: u32,
    residency: &Residency,
    request: [f64; 5],
    camera: VolumeRayCamera,
    previous: Option<AppliedRay>,
    advance_bricks: bool,
) -> Result<RayCandidate, VolumeRefusal> {
    let already_resident = previous.map_or(0, |held| held.resident);
    let total = previous.map_or_else(|| brick_total(residency), |held| Ok(held.total))?;
    let resident = if previous.is_none() || advance_bricks {
        already_resident.saturating_add(1).min(total)
    } else {
        already_resident
    };
    if resident > already_resident
        && let Err(refusal) = stage_ready_bricks(viewport, residency, resident)
    {
        let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, _ctx, _adapter, _row| {
            graph.release_unused_volume_ray_bricks(VolumeId(residency.id));
            Ok(())
        });
        return Err(refusal);
    }
    let movement = volume_move_surface_to(viewport, SurfaceRow::Ray)?;
    let prepared = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _adapter, row| {
        graph
            .set_volume_ray_camera(ctx, row, camera)
            .map_err(|error| match error {
                GraphError::RayCameraUnavailable => VolumeRefusal::RayCamera,
                error => graph_refusal(error),
            })?;
        Ok(RayCandidate {
            handle,
            viewport,
            row,
            request,
            camera,
            previous,
            resident,
            total,
            movement,
            dirty: graph.dirty(row).map_err(graph_refusal)?.any(),
        })
    });
    if prepared.is_err() {
        if let Some(restore) = movement.refusal_restores() {
            let _ = volume_move_surface_to(viewport, restore);
        }
        if let Some(held) = previous {
            restore_binding(viewport, residency, held, resident);
        }
    }
    prepared
}

fn restore_binding(viewport: u32, residency: &Residency, held: AppliedRay, candidate: u32) {
    if glue::device_lost() {
        return;
    }
    if candidate > held.resident {
        let _ = stage_ready_bricks(viewport, residency, held.resident);
    }
    let _ = with_volume_named_row(viewport, SurfaceRow::Ray, |graph, ctx, _adapter, row| {
        graph.release_unused_volume_ray_bricks(VolumeId(residency.id));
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
                    request: ray.request,
                    camera,
                    resident: ray.resident,
                    total: ray.total,
                    brick_uploads: graph.brick_uploads(),
                    submissions: graph.submissions(),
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
