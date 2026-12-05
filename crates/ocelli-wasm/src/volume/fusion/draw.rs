//! Fixed fusion records and the worker's physical presentation transaction.

use std::sync::LazyLock;

use js_sys::DataView;
use ocelli_pixel::{PhotometricInterpretation, Rgb};
use ocelli_render::fusion::{
    FusionError, FusionRequest, FusionViewportError, FusionViewportTarget,
};
use ocelli_render::{ColourLut, FrameOutcome, PresetId, ViewportId, device_extent};
use ocelli_volume::plane_from_named;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::canvas::with_volume_surface_row;

use super::super::{
    CellWindow, PlaneRequest, VolumeRefusal, VolumeWorker, chain_of, mapped_request, parse_window,
    with_worker,
};
use super::{FusionSource, FusionTicket};

const PREPARE_BYTES: usize = 24;
const LOCAL_PREPARE_BYTES: usize = 40;
const TICKET_BYTES: usize = 20;
const DRAW_BYTES: usize = 80;
const FACTS_BYTES: usize = 60;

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
    grid: [u32; 2],
    rect: [f32; 4],
    uploads: u64,
    submissions: u64,
}

impl AppliedFusion {
    fn write(self, reply: &DataView) {
        write_ticket(reply, self.ticket);
        reply.set_uint32_endian(20, self.grid[0], true);
        reply.set_uint32_endian(24, self.grid[1], true);
        for (index, lane) in self.rect.into_iter().enumerate() {
            reply.set_float32_endian(28 + index * 4, lane, true);
        }
        write_u64(reply, 44, self.uploads);
        write_u64(reply, 52, self.submissions);
    }
}

/// Prepare and pin both exact sources without changing the visible cell.
///
/// Request: viewport, generation, back series and residency, front series
/// and residency, in that order as little-endian u32 words. Detached local
/// preparation appends one little-endian u64 claim per side, zero for a side
/// without a claim. Reply: refusal code or zero, u64 ticket, back and front
/// u32 resident handles.
#[wasm_bindgen(js_name = volume_fusion_prepare)]
pub fn volume_fusion_prepare(request: &DataView, reply: &DataView) -> bool {
    let local = request.byte_length() == LOCAL_PREPARE_BYTES;
    if (!local && request.byte_length() != PREPARE_BYTES) || reply.byte_length() != TICKET_BYTES {
        return false;
    }
    let viewport = request.get_uint32_endian(0, true);
    let generation = request.get_uint32_endian(4, true);
    let source = |at| FusionSource {
        series: request.get_uint32_endian(at, true),
        handle: request.get_uint32_endian(at + 4, true),
        claim: if local { read_u64(request, at + 16) } else { 0 },
    };
    match with_worker(|worker| worker.prepare_fusion(viewport, generation, [source(8), source(16)]))
        .unwrap_or(Err(VolumeRefusal::TableBusy))
    {
        Ok(ticket) => write_ticket(reply, ticket),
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
/// size, fitted device rect and u64 upload and submission counts.
#[wasm_bindgen(js_name = volume_fusion_draw)]
pub fn volume_fusion_draw(request: &DataView, reply: &DataView) -> bool {
    if request.byte_length() != DRAW_BYTES || reply.byte_length() != FACTS_BYTES {
        return false;
    }
    let viewport = request.get_uint32_endian(0, true);
    let generation = request.get_uint32_endian(4, true);
    let serial = read_u64(request, 8);
    let ids = [
        u64::from(request.get_uint32_endian(16, true)),
        u64::from(request.get_uint32_endian(20, true)),
    ];
    let result = with_worker(|worker| {
        let ticket = worker.fusion.ticket(viewport, generation, serial)?;
        if ticket.sources != ids {
            return Err(VolumeRefusal::WrongResidency);
        }
        let result =
            Controls::read(request).and_then(|controls| worker.draw_fusion(ticket, controls));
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
                if let Some(row) = staged {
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
        with_volume_surface_row(ticket.viewport, |graph, ctx, adapter, row, _| {
            let target = FusionViewportTarget {
                viewport: row,
                extent: [width, height],
            };
            let stamp = graph
                .show_fusion_viewport(ctx, adapter, target, ticket.sources, &request, budget_bytes)
                .map_err(fusion_refusal)?;
            *staged = Some(row);
            if graph.tick(ctx) == FrameOutcome::DeviceLost {
                return Err(VolumeRefusal::DeviceLost);
            }
            let rect = graph
                .presented_fusion_rect(stamp)
                .ok_or(VolumeRefusal::FusionNotPresented)?;
            Ok(AppliedFusion {
                ticket,
                controls,
                row,
                grid: [plane.width, plane.height],
                rect,
                uploads: graph.fusion_sample_uploads(),
                submissions: graph.submissions(),
            })
        })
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
    let _ = with_volume_surface_row(viewport, |graph, _ctx, _adapter, _current, _| {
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
