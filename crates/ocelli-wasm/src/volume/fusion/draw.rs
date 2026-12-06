//! Fixed fusion records and the worker's physical presentation transaction.

use std::sync::LazyLock;

use js_sys::DataView;
use ocelli_pixel::{PhotometricInterpretation, Rgb};
use ocelli_render::fusion::{
    FusionError, FusionPresentation, FusionRequest, FusionViewportError, FusionViewportStamp,
    FusionViewportTarget,
};
use ocelli_render::{ColourLut, DeviceState, FrameOutcome, PresetId, ViewportId, device_extent};
use ocelli_volume::{FusionPlane, plane_from_named};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::canvas::{SurfacePublication, with_volume_graph, with_volume_surface_row};

use super::super::{
    CellWindow, PlaneRequest, VolumeRefusal, VolumeWorker, chain_of, function_wire, mapped_request,
    parse_window, resize_surface_reason, with_worker,
};
use super::{FusionSource, FusionTicket};

const PREPARE_BYTES: usize = 24;
const LOCAL_PREPARE_BYTES: usize = 40;
const TICKET_BYTES: usize = 20;
const PREPARE_WINDOW_BYTES: usize = 40;
const DRAW_BYTES: usize = 80;
const RESIZED_DRAW_BYTES: usize = 104;
const FACTS_BYTES: usize = 60;
const COVERAGE_FACTS_BYTES: usize = 80;
const RESIZED_FACTS_BYTES: usize = 88;
const PROBE_BYTES: usize = 40;
const POINT_BYTES: usize = 72;

#[derive(Clone, Copy)]
struct Side {
    window: CellWindow,
    opacity: f32,
    stops: bool,
}

impl Side {
    fn read(request: &DataView, at: usize) -> Result<Self, VolumeRefusal> {
        let window = parse_window(
            f64::from(request.get_float32_endian(at, true)),
            f64::from(request.get_float32_endian(at + 4, true)),
            request.get_uint32_endian(at + 12, true),
            request.get_uint32_endian(at + 16, true),
        )?;
        let opacity = request.get_float32_endian(at + 8, true);
        let preset = request.get_uint32_endian(at + 20, true);
        if !(0.0..=1.0).contains(&opacity) || preset > 1 {
            return Err(VolumeRefusal::FusionControls);
        }
        Ok(Self {
            window,
            opacity,
            stops: preset == 1,
        })
    }

    fn table(self) -> Result<Option<&'static [Rgb]>, VolumeRefusal> {
        static STOPS: LazyLock<Result<[Rgb; 256], VolumeRefusal>> = LazyLock::new(|| {
            let table = ColourLut::preset(PresetId::Stops, PhotometricInterpretation::Monochrome2)
                .map_err(|_| VolumeRefusal::FusionUnavailable)?;
            let mut output = [Rgb::BLACK; 256];
            for (entry, rgba) in output.iter_mut().zip(table.texture_bytes().chunks_exact(4)) {
                let [r, g, b, _] = rgba else {
                    return Err(VolumeRefusal::FusionUnavailable);
                };
                *entry = Rgb {
                    r: f32::from(*r),
                    g: f32::from(*g),
                    b: f32::from(*b),
                };
            }
            Ok(output)
        });
        self.stops
            .then(|| {
                STOPS
                    .as_ref()
                    .map(<[_; 256]>::as_slice)
                    .map_err(Clone::clone)
            })
            .transpose()
    }
}

#[derive(Clone, Copy)]
struct Controls {
    mode: u32,
    index: u32,
    back: Side,
    front: Side,
}

impl Controls {
    fn read(request: &DataView) -> Result<Self, VolumeRefusal> {
        Ok(Self {
            mode: request.get_uint32_endian(24, true),
            index: request.get_uint32_endian(28, true),
            back: Side::read(request, 32)?,
            front: Side::read(request, 56)?,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct AppliedFusion {
    ticket: FusionTicket,
    controls: Controls,
    row: ViewportId,
    plane: FusionPlane,
    stamp: FusionViewportStamp,
    presentation: FusionPresentation,
    extent: [u32; 2],
    uploads: u64,
    submissions: u64,
}

impl AppliedFusion {
    fn write(self, reply: &DataView) {
        write_ticket(reply, self.ticket);
        reply.set_uint32_endian(20, self.plane.width, true);
        reply.set_uint32_endian(24, self.plane.height, true);
        for (index, lane) in self.presentation.rect.into_iter().enumerate() {
            reply.set_float32_endian(28 + index * 4, lane, true);
        }
        write_u64(reply, 44, self.uploads);
        write_u64(reply, 52, self.submissions);
        if reply.byte_length() >= COVERAGE_FACTS_BYTES {
            let [back_absent, front_absent] = self.presentation.absent;
            reply.set_uint32_endian(60, 1, true);
            write_u64(reply, 64, back_absent);
            write_u64(reply, 72, front_absent);
        }
        if reply.byte_length() == RESIZED_FACTS_BYTES {
            reply.set_uint32_endian(80, self.extent[0], true);
            reply.set_uint32_endian(84, self.extent[1], true);
        }
    }
}

/// Prepare and pin both exact sources without changing the visible cell.
///
/// Request: viewport, generation, back series and residency, front series
/// and residency, in that order as little-endian u32 words. Detached local
/// preparation appends one little-endian u64 claim per side, zero for a side
/// without a claim. Reply: refusal code or zero, u64 ticket, back and front
/// u32 resident handles. An extended reply appends a u32 window presence,
/// f32 centre and width, u32 invert and u32 function for the overlay's
/// own initial window.
#[wasm_bindgen(js_name = volume_fusion_prepare)]
pub fn volume_fusion_prepare(request: &DataView, reply: &DataView) -> bool {
    let local = request.byte_length() == LOCAL_PREPARE_BYTES;
    let window_requested = reply.byte_length() == PREPARE_WINDOW_BYTES;
    if (!local && request.byte_length() != PREPARE_BYTES)
        || (!window_requested && reply.byte_length() != TICKET_BYTES)
    {
        return false;
    }
    if window_requested {
        for at in [20, 24, 28, 32, 36] {
            reply.set_uint32_endian(at, 0, true);
        }
    }
    let viewport = request.get_uint32_endian(0, true);
    let generation = request.get_uint32_endian(4, true);
    let source = |at| FusionSource {
        series: request.get_uint32_endian(at, true),
        handle: request.get_uint32_endian(at + 4, true),
        claim: if local { read_u64(request, at + 16) } else { 0 },
    };
    let prepared = with_worker(|worker| {
        let ticket = worker.prepare_fusion(viewport, generation, [source(8), source(16)])?;
        let window = window_requested
            .then(|| {
                worker
                    .residencies
                    .iter()
                    .find(|entry| entry.id == ticket.sources[1])
            })
            .flatten()
            .and_then(|residency| residency.initial_window);
        Ok((ticket, window))
    })
    .unwrap_or(Err(VolumeRefusal::TableBusy));
    match prepared {
        Ok((ticket, window)) => {
            write_ticket(reply, ticket);
            if let Some(window) = window {
                reply.set_uint32_endian(20, 1, true);
                reply.set_float32_endian(24, window.centre, true);
                reply.set_float32_endian(28, window.width, true);
                reply.set_uint32_endian(32, u32::from(window.invert), true);
                reply.set_uint32_endian(36, function_wire(window.function), true);
            }
        }
        Err(refusal) => reply.set_uint32_endian(0, refusal.code(), true),
    }
    true
}

/// Apply one qualified fusion draw and return scalar facts from its surface.
///
/// The request starts with viewport, generation, u64 ticket, both residency
/// handles, plane mode and index. Each side then has three f32 words for
/// window centre, width and opacity, followed by u32 invert, function and
/// preset. The reply starts with the prepare reply layout and appends grid
/// size, fitted device rect and u64 upload and submission counts. An
/// extended reply appends u32 readiness and the u64 base and overlay
/// absence counts. Readiness is 1 on a matched presentation, including
/// a source whose samples are all absent. A settled-pair resize appends
/// three f64 CSS extent and DPR words to the command. Its reply adds the
/// two u32 physical backing dimensions after the coverage lanes.
#[wasm_bindgen(js_name = volume_fusion_draw)]
pub fn volume_fusion_draw(request: &DataView, reply: &DataView) -> bool {
    let resizing = request.byte_length() == RESIZED_DRAW_BYTES;
    if !(resizing && reply.byte_length() == RESIZED_FACTS_BYTES
        || request.byte_length() == DRAW_BYTES
            && matches!(reply.byte_length(), FACTS_BYTES | COVERAGE_FACTS_BYTES))
    {
        return false;
    }
    if reply.byte_length() >= COVERAGE_FACTS_BYTES {
        // A reused reply must never carry an earlier frame's coverage on a
        // refusal. The original 60-byte reply contract is unchanged.
        reply.set_uint32_endian(60, 0, true);
        write_u64(reply, 64, 0);
        write_u64(reply, 72, 0);
    }
    if resizing {
        reply.set_uint32_endian(80, 0, true);
        reply.set_uint32_endian(84, 0, true);
    }
    let input = read_ticket(request);
    let result = with_worker(|worker| {
        let ticket = worker
            .fusion
            .ticket(input.viewport, input.generation, input.serial)?;
        if ticket.sources != input.sources {
            return Err(VolumeRefusal::WrongResidency);
        }
        let result = Controls::read(request).and_then(|controls| {
            if resizing {
                let extent = [80, 88, 96].map(|at| request.get_float64_endian(at, true));
                worker.resize_fusion(ticket, controls, extent)
            } else {
                worker.draw_fusion(ticket, controls)
            }
        });
        if result.is_err() && worker.fusion.pending == Some(ticket) {
            worker.cancel_fusion(ticket);
        }
        result
    })
    .unwrap_or(Err(VolumeRefusal::TableBusy));
    match result {
        Ok(frame) => frame.write(reply),
        Err(refusal) => reply.set_uint32_endian(0, refusal.code(), true),
    }
    true
}

/// Read one point from the committed fusion plane. The request starts with
/// the draw ticket and appends mode, index, column and row as u32 words.
/// The reply starts with the prepare reply, echoes those four words and
/// appends a u32 presence mask, three f64 patient coordinates and two f32
/// stored values. Bits 0 and 1 name base and overlay. Absent lanes are zero.
#[wasm_bindgen(js_name = volume_fusion_probe)]
pub fn volume_fusion_probe(request: &DataView, reply: &DataView) -> bool {
    if request.byte_length() != PROBE_BYTES || reply.byte_length() != POINT_BYTES {
        return false;
    }
    let input = read_ticket(request);
    let mode = request.get_uint32_endian(24, true);
    let index = request.get_uint32_endian(28, true);
    let column = request.get_uint32_endian(32, true);
    let row = request.get_uint32_endian(36, true);
    let result = with_worker(|worker| {
        let ticket = worker.fusion.probe_ticket(input)?;
        let applied = worker
            .fusion
            .applied
            .filter(|frame| {
                frame.ticket == ticket
                    && frame.controls.mode == mode
                    && frame.controls.index == index
            })
            .ok_or(VolumeRefusal::FusionNotPresented)?;
        with_volume_surface_row(
            ticket.viewport,
            SurfacePublication::Ordinary,
            |graph, ctx, _, surface_row, _| {
                if matches!(ctx.state(), DeviceState::Lost(_)) {
                    return Err(VolumeRefusal::DeviceLost);
                }
                if surface_row != applied.row
                    || graph.presented_fusion_rect(applied.stamp).is_none()
                {
                    return Err(VolumeRefusal::FusionNotPresented);
                }
                Ok(())
            },
        )?;
        worker.sample_fusion_point(ticket, &applied.plane, [column, row])
    })
    .unwrap_or(Err(VolumeRefusal::TableBusy));
    match result {
        Ok(point) => {
            write_ticket(reply, input);
            reply.set_uint32_endian(20, mode, true);
            reply.set_uint32_endian(24, index, true);
            reply.set_uint32_endian(28, column, true);
            reply.set_uint32_endian(32, row, true);
            let [back, front] = point.stored;
            let presence = u32::from(back.is_some()) | (u32::from(front.is_some()) << 1);
            reply.set_uint32_endian(36, presence, true);
            reply.set_float64_endian(40, point.patient.x, true);
            reply.set_float64_endian(48, point.patient.y, true);
            reply.set_float64_endian(56, point.patient.z, true);
            reply.set_float32_endian(64, back.map_or(0.0, |stored| stored.0), true);
            reply.set_float32_endian(68, front.map_or(0.0, |stored| stored.0), true);
        }
        Err(refusal) => reply.set_uint32_endian(0, refusal.code(), true),
    }
    true
}

/// Release only the exact pending or committed ticket.
#[wasm_bindgen(js_name = volume_fusion_release)]
pub fn volume_fusion_release(viewport: u32, generation: u32, low: u32, high: u32) -> bool {
    let serial = u64::from(low) | (u64::from(high) << 32);
    with_worker(|worker| {
        worker
            .fusion
            .ticket(viewport, generation, serial)
            .is_ok_and(|ticket| worker.cancel_fusion(ticket))
    })
    .unwrap_or(false)
}

fn read_u64(view: &DataView, at: usize) -> u64 {
    u64::from(view.get_uint32_endian(at, true))
        | (u64::from(view.get_uint32_endian(at + 4, true)) << 32)
}

fn read_ticket(view: &DataView) -> FusionTicket {
    FusionTicket {
        viewport: view.get_uint32_endian(0, true),
        generation: view.get_uint32_endian(4, true),
        serial: read_u64(view, 8),
        sources: [
            u64::from(view.get_uint32_endian(16, true)),
            u64::from(view.get_uint32_endian(20, true)),
        ],
    }
}

fn write_u64(view: &DataView, at: usize, value: u64) {
    let [a, b, c, d, e, f, g, h] = value.to_le_bytes();
    view.set_uint32_endian(at, u32::from_le_bytes([a, b, c, d]), true);
    view.set_uint32_endian(at + 4, u32::from_le_bytes([e, f, g, h]), true);
}

fn write_ticket(view: &DataView, ticket: FusionTicket) {
    view.set_uint32_endian(0, 0, true);
    write_u64(view, 4, ticket.serial);
    let [base, front] = ticket.sources.map(|id| u32::try_from(id).unwrap_or(0));
    view.set_uint32_endian(12, base, true);
    view.set_uint32_endian(16, front, true);
}

impl VolumeWorker {
    pub(in crate::volume) fn fusion_recovery_viewport(&self) -> Option<u32> {
        let frame = self.fusion.applied?;
        (self.fusion.active == Some(frame.ticket)).then_some(frame.ticket.viewport)
    }

    pub(in crate::volume) fn reshow_fusion(&mut self) -> Result<(), VolumeRefusal> {
        if let Some(frame) = self.fusion.applied
            && self.fusion.active == Some(frame.ticket)
        {
            self.fusion.applied =
                Some(self.render_fusion(frame.ticket, frame.controls, &mut None)?);
        }
        Ok(())
    }

    fn resize_fusion(
        &mut self,
        ticket: FusionTicket,
        controls: Controls,
        [width, height, dpr]: [f64; 3],
    ) -> Result<AppliedFusion, VolumeRefusal> {
        let previous = self
            .fusion
            .applied
            .filter(|frame| frame.ticket == ticket)
            .ok_or(VolumeRefusal::FusionStale)?;
        if super::super::glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let index = self.cell_index(ticket.viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let [old_width, old_height, old_dpr] = [cell.css_width, cell.css_height, cell.dpr];
        let canvas = self
            .gpu_canvases
            .get(index)
            .and_then(Clone::clone)
            .ok_or(VolumeRefusal::NoSurface)?;
        let configure = |width, height, dpr| {
            crate::canvas::resize_offscreen_canvas_checked(
                ticket.viewport,
                &canvas,
                width,
                height,
                dpr,
            )
            .map_err(resize_surface_reason)
        };
        configure(width, height, dpr)?;
        self.resize_cell(ticket.viewport, width, height, dpr)?;
        let result = self.render_fusion(ticket, controls, &mut None);
        match result {
            Ok(frame) => {
                self.fusion.applied = Some(frame);
                Ok(frame)
            }
            Err(refusal) => {
                // The originally applied box belongs to this pair, even
                // when a lost device cannot restore pixels in this call.
                self.resize_cell(ticket.viewport, old_width, old_height, old_dpr)?;
                if !super::super::glue::device_lost()
                    && configure(old_width, old_height, old_dpr).is_ok()
                {
                    self.restore_fusion_surface(ticket.viewport, previous.row);
                }
                Err(refusal)
            }
        }
    }

    fn draw_fusion(
        &mut self,
        ticket: FusionTicket,
        controls: Controls,
    ) -> Result<AppliedFusion, VolumeRefusal> {
        let mut staged = None;
        match self.render_fusion(ticket, controls, &mut staged) {
            Ok(frame) => {
                if self.fusion.pending == Some(ticket) {
                    self.commit_fusion(ticket)?;
                }
                self.fusion.applied = Some(frame);
                Ok(frame)
            }
            Err(refusal) => {
                if self.fusion.pending == Some(ticket) {
                    self.cancel_fusion(ticket);
                }
                if let Some(row) = staged
                    && !matches!(refusal, VolumeRefusal::DeviceLost)
                {
                    self.restore_fusion_surface(ticket.viewport, row);
                }
                Err(refusal)
            }
        }
    }

    fn render_fusion(
        &self,
        ticket: FusionTicket,
        controls: Controls,
        staged: &mut Option<ViewportId>,
    ) -> Result<AppliedFusion, VolumeRefusal> {
        if super::super::glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let index = self.cell_index(ticket.viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let source = |id| {
            self.residencies
                .iter()
                .find(|volume| volume.id == id)
                .ok_or(VolumeRefusal::UnknownResidency)
        };
        let [base, overlay] = ticket.sources;
        let back = source(base)?;
        let front = source(overlay)?;
        let PlaneRequest::Named(name, index) =
            mapped_request(back, controls.mode, f64::from(controls.index), 0.0, 0.0)?
        else {
            return Err(VolumeRefusal::PlaneMode);
        };
        let plane = plane_from_named(&back.volume, name, index).map_err(VolumeRefusal::Volume)?;
        let back_chain = chain_of(&back.modality, back.photometric, &controls.back.window)?;
        let front_chain = chain_of(&front.modality, front.photometric, &controls.front.window)?;
        let request = FusionRequest {
            volume_a: &back.volume,
            frame_a: &back.frame_of_reference,
            volume_b: &front.volume,
            frame_b: &front.frame_of_reference,
            chain_a: &back_chain,
            chain_b: &front_chain,
            opacity_a: controls.back.opacity,
            opacity_b: controls.front.opacity,
            colormap_a: controls.back.table()?,
            colormap_b: controls.front.table()?,
            plane: &plane,
        };
        let (width, height) = device_extent(cell.css_width, cell.css_height, cell.dpr)
            .map_err(|_| VolumeRefusal::NoSurface)?;
        // Both source lifetimes are already in the resident total. Account
        // for their bytes once before passing the remaining draw allowance.
        let budget_bytes = self.residency_budget.saturating_sub(self.resident_bytes());
        // On Tier B this accessor returns only after copying the submitted
        // shared surface to the cell's canvas. The graph stamp alone does
        // not qualify that browser publication.
        with_volume_surface_row(
            ticket.viewport,
            SurfacePublication::Ordinary,
            |graph, ctx, adapter, row, _| {
                let target = FusionViewportTarget {
                    viewport: row,
                    extent: [width, height],
                };
                let stamp = graph
                    .show_fusion_viewport(
                        ctx,
                        adapter,
                        target,
                        ticket.sources,
                        &request,
                        budget_bytes,
                    )
                    .map_err(fusion_refusal)?;
                *staged = Some(row);
                if graph.tick(ctx) == FrameOutcome::DeviceLost {
                    return Err(VolumeRefusal::DeviceLost);
                }
                let presentation = graph
                    .presented_fusion_facts(stamp)
                    .ok_or(VolumeRefusal::FusionNotPresented)?;
                Ok(AppliedFusion {
                    ticket,
                    controls,
                    row,
                    plane,
                    stamp,
                    presentation,
                    extent: [width, height],
                    uploads: graph.fusion_sample_uploads(),
                    submissions: graph.submissions(),
                })
            },
        )
    }

    fn restore_fusion_surface(&mut self, viewport: u32, row: ViewportId) {
        if let Some(previous) = self.fusion.applied {
            let mut staged = None;
            let restored = self.render_fusion(previous.ticket, previous.controls, &mut staged);
            let restored = if matches!(restored, Err(VolumeRefusal::FusionBudget)) {
                // A larger previous working set may fit after retiring the
                // candidate GPU resources, with its source pins still held.
                clear_fusion_surface(viewport, row);
                self.render_fusion(previous.ticket, previous.controls, &mut staged)
            } else {
                restored
            };
            if let Ok(restored) = restored {
                self.fusion.applied = Some(restored);
                return;
            }
            // A refused retry may still have safely restaged the last
            // matching input. A later tick may present only that input.
            if staged.is_some() {
                return;
            }
        }
        clear_fusion_surface(viewport, row);
    }

    pub(super) fn clear_applied_fusion(&mut self, viewport: u32) {
        if let Some(presentation) = self.fusion.applied.take() {
            clear_fusion_surface(viewport, presentation.row);
        }
    }
}

fn clear_fusion_surface(viewport: u32, row: ViewportId) {
    let _ = with_volume_graph(viewport, |graph, _ctx, _adapter, _current| {
        graph.clear_fusion_viewport(row);
        Ok(())
    });
}

fn fusion_refusal(error: FusionViewportError) -> VolumeRefusal {
    match error {
        FusionViewportError::InUse => VolumeRefusal::FusionActive,
        FusionViewportError::Surface => VolumeRefusal::NoSurface,
        FusionViewportError::Budget { .. } => VolumeRefusal::FusionBudget,
        FusionViewportError::Fusion(FusionError::TierCUnavailable) => {
            VolumeRefusal::TierCUnavailable
        }
        FusionViewportError::Fusion(FusionError::FrameMismatch) => VolumeRefusal::FusionFrame,
        FusionViewportError::Fusion(FusionError::Chain(_)) => VolumeRefusal::Window,
        FusionViewportError::Fusion(FusionError::Opacity | FusionError::ColormapLength) => {
            VolumeRefusal::FusionControls
        }
        FusionViewportError::Fusion(FusionError::Plane) => VolumeRefusal::PlaneMode,
        FusionViewportError::Fusion(FusionError::Unavailable) => VolumeRefusal::FusionUnavailable,
    }
}
