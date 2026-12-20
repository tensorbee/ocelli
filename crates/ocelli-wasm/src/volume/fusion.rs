//! Admission and ownership of a staged pair of volume residencies.

use ocelli_dicom::MetadataElement;

use super::{
    CAPACITY, FRAME_OF_REFERENCE_UID, Residency, VolumeError, VolumeRefusal, VolumeWorker,
    parse_body, semantic_frame_uid,
};

#[cfg(target_arch = "wasm32")]
mod draw;
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) mod probe;
pub(super) mod stage;

use stage::LocalStages;

#[derive(Clone, Copy)]
pub(super) struct FusionSource {
    pub(super) series: u32,
    // A nonzero handle must name this exact resident lifetime. Zero asks
    // the worker to construct the staged series or adopt its current volume.
    pub(super) handle: u32,
    pub(super) claim: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FusionTicket {
    serial: u64,
    viewport: u32,
    generation: u32,
    sources: [u64; 2],
}

#[derive(Default)]
pub(super) struct FusionPairs {
    active: Option<FusionTicket>,
    pending: Option<FusionTicket>,
    serial: u64,
    generations: [Option<u32>; CAPACITY],
    local_stages: LocalStages,
    #[cfg(target_arch = "wasm32")]
    applied: Option<draw::AppliedFusion>,
}

impl FusionPairs {
    fn ticket(
        &self,
        viewport: u32,
        generation: u32,
        serial: u64,
    ) -> Result<FusionTicket, VolumeRefusal> {
        // A held frame can still be restored while a replacement is pending.
        // Only the latest ticket may draw or release through the worker ABI.
        self.pending
            .or(self.active)
            .filter(|ticket| {
                ticket.viewport == viewport
                    && ticket.generation == generation
                    && ticket.serial == serial
            })
            .ok_or(VolumeRefusal::FusionStale)
    }

    pub(super) fn owns_viewport(&self, viewport: u32) -> bool {
        self.active
            .iter()
            .chain(&self.pending)
            .any(|pair| pair.viewport == viewport)
    }

    pub(super) fn pins(&self, id: u64) -> bool {
        self.active
            .iter()
            .chain(&self.pending)
            .any(|pair| pair.sources.contains(&id))
    }
}

impl VolumeWorker {
    pub(super) fn prepare_fusion(
        &mut self,
        viewport: u32,
        generation: u32,
        [base, overlay]: [FusionSource; 2],
    ) -> Result<FusionTicket, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.cpu.is_some() {
            return Err(VolumeRefusal::TierCUnavailable);
        }
        if matches!(cell.request, Some(super::PlaneRequest::AcquiredSpatial(_))) {
            return Err(VolumeRefusal::FractionalPlane);
        }
        if self
            .fusion
            .pending
            .or(self.fusion.active)
            .is_some_and(|pair| pair.viewport != viewport)
            || self.fusion.local_stages.claimed_by_peer(viewport)
        {
            return Err(VolumeRefusal::FusionActive);
        }
        let generation_slot = self
            .fusion
            .generations
            .get(index)
            .ok_or(VolumeRefusal::NoCell)?;
        // The page's generation wraps. A cancelled candidate still
        // establishes the forward half of this viewport's sequence.
        if generation_slot.is_some_and(|previous| generation.wrapping_sub(previous) >= 1 << 31) {
            return Err(VolumeRefusal::FusionStale);
        }

        let held_base = self.fusion_source(viewport, generation, base)?;
        let held_overlay = self.fusion_source(viewport, generation, overlay)?;
        let shared = base.series == overlay.series;
        let mut frame = None;
        self.require_fusion_frame(base.series, held_base, &mut frame)?;
        if !shared {
            self.require_fusion_frame(overlay.series, held_overlay, &mut frame)?;
        }
        let resident = self.resident_bytes();
        let budget = self.residency_budget;
        let available = budget.checked_sub(resident).ok_or(VolumeRefusal::Volume(
            VolumeError::ResidencyExceeded {
                bytes: resident,
                budget,
            },
        ))?;

        let mut new_base = held_base
            .is_none()
            .then(|| self.build_residency(base.series, available, false))
            .transpose()?;
        // Both owners must fit simultaneously. A second source whose voxel
        // allocation cannot fit may retry once after the optional references
        // from the first have been released. The header check refuses before
        // allocating that second volume.
        let new_overlay = if !shared && held_overlay.is_none() {
            let remaining =
                available.saturating_sub(new_base.as_ref().map_or(0, |volume| volume.bytes));
            match self.build_residency(overlay.series, remaining, false) {
                Err(VolumeRefusal::Volume(VolumeError::ResidencyExceeded { .. }))
                    if let Some(base) = new_base.as_mut()
                        && base.capture_sources.is_some() =>
                {
                    base.drop_capture_sources();
                    self.build_residency(
                        overlay.series,
                        available.saturating_sub(base.bytes),
                        false,
                    )
                    .map(Some)?
                }
                result => result.map(Some)?,
            }
        } else {
            None
        };
        let back = held_base
            .or(new_base.as_ref())
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let front = if shared {
            back
        } else {
            held_overlay
                .or(new_overlay.as_ref())
                .ok_or(VolumeRefusal::UnknownResidency)?
        };
        let total = resident
            .saturating_add(new_base.as_ref().map_or(0, |volume| volume.bytes))
            .saturating_add(new_overlay.as_ref().map_or(0, |volume| volume.bytes));
        if total > budget {
            return Err(VolumeRefusal::Volume(VolumeError::ResidencyExceeded {
                bytes: total,
                budget,
            }));
        }

        let [base_id, overlay_id] = [back.id, front.id];
        let stamp = self.next_use_stamp();
        let base_id = new_base.map_or(base_id, |volume| {
            self.install_residency(volume, stamp, None)
        });
        let overlay_id = if shared {
            base_id
        } else {
            new_overlay.map_or(overlay_id, |volume| {
                self.install_residency(volume, stamp, None)
            })
        };
        for volume in &mut self.residencies {
            if volume.id == base_id || volume.id == overlay_id {
                volume.last_used = stamp;
            }
        }

        self.fusion.serial = self.fusion.serial.wrapping_add(1);
        let ticket = FusionTicket {
            serial: self.fusion.serial,
            viewport,
            generation,
            sources: [base_id, overlay_id],
        };
        if let Some(slot) = self.fusion.generations.get_mut(index) {
            *slot = Some(generation);
        }
        self.fusion.local_stages.finish(base.claim);
        self.fusion.local_stages.finish(overlay.claim);
        self.retire_local_fusion_stages(viewport, Some(generation));
        if let Some(replaced) = self.fusion.pending.replace(ticket) {
            self.release_fusion_sources(replaced);
        }
        Ok(ticket)
    }

    fn fusion_source(
        &self,
        viewport: u32,
        generation: u32,
        source: FusionSource,
    ) -> Result<Option<&Residency>, VolumeRefusal> {
        match self.fusion.local_stages.get(source.series) {
            Some(stage)
                if stage.matches(viewport, generation, source.claim) && source.handle == 0 =>
            {
                self.validate_local_fusion_owner(stage)?;
            }
            None if source.claim == 0 => {}
            _ => return Err(VolumeRefusal::FusionStale),
        }
        let resident = self
            .residencies
            .iter()
            .find(|volume| volume.series == source.series);
        if resident.is_some_and(|volume| volume.times > 1)
            || self
                .staged
                .iter()
                .any(|set| set.series == source.series && set.times > 1)
        {
            return Err(VolumeRefusal::TemporalFusionUnsupported);
        }
        if source.handle == 0
            || resident.is_some_and(|volume| volume.id == u64::from(source.handle))
        {
            return Ok(resident);
        }
        Err(VolumeRefusal::WrongResidency)
    }

    fn require_fusion_frame(
        &self,
        series: u32,
        resident: Option<&Residency>,
        expected: &mut Option<String>,
    ) -> Result<(), VolumeRefusal> {
        if let Some(resident) = resident {
            return compare_fusion_frame(expected, &resident.frame_of_reference.0);
        }
        let staged = self
            .staged
            .iter()
            .find(|set| set.series == series)
            .ok_or(VolumeRefusal::NotStaged)?;
        // Use the same local or remote source parser as construction. Only
        // extract the top-level frame identity on this pass, before any
        // geometry or codec work and without retaining a decoded plane.
        for staged in &staged.instances {
            let parsed = parse_body(&staged.body)?;
            let frame_element = parsed
                .object()
                .get(FRAME_OF_REFERENCE_UID)
                .and_then(|element| {
                    Some(MetadataElement::from_primitive(
                        element.vr(),
                        element.value().primitive()?,
                    ))
                })
                .ok_or(VolumeRefusal::FusionFrame)?;
            compare_fusion_frame(
                expected,
                semantic_frame_uid(&frame_element).unwrap_or_default(),
            )?;
        }
        Ok(())
    }

    /// Promote exactly the pending draw after the matching surface presents.
    pub(super) fn commit_fusion(&mut self, ticket: FusionTicket) -> Result<(), VolumeRefusal> {
        if self.fusion.pending != Some(ticket) {
            return Err(VolumeRefusal::FusionStale);
        }
        self.fusion.pending = None;
        if let Some(previous) = self.fusion.active.replace(ticket) {
            self.release_fusion_sources(previous);
        }
        Ok(())
    }

    pub(super) fn cancel_fusion(&mut self, ticket: FusionTicket) -> bool {
        if self.fusion.pending == Some(ticket) {
            self.fusion.pending = None;
        } else if self.fusion.active == Some(ticket) {
            self.fusion.active = None;
            #[cfg(target_arch = "wasm32")]
            self.clear_applied_fusion(ticket.viewport);
        } else {
            return false;
        }
        self.release_fusion_sources(ticket);
        true
    }
}

impl VolumeWorker {
    /// Device recovery keeps the committed pair and retires encoded
    /// leases and prepared pairs that have never presented.
    pub(super) fn retire_unapplied_fusion_for_recovery(&mut self) {
        self.retire_local_fusion_stages_for_recovery();
        if let Some(ticket) = self.fusion.pending.take() {
            self.release_fusion_sources(ticket);
        }
    }

    /// Source replacement and ordinary cell release retire both tickets.
    pub(super) fn retire_fusion_viewport(&mut self, viewport: u32) {
        self.retire_local_fusion_stages(viewport, None);
        if let Some(ticket) = self
            .fusion
            .pending
            .filter(|ticket| ticket.viewport == viewport)
        {
            self.fusion.pending = None;
            self.release_fusion_sources(ticket);
        }
        if let Some(ticket) = self
            .fusion
            .active
            .filter(|ticket| ticket.viewport == viewport)
        {
            self.fusion.active = None;
            #[cfg(target_arch = "wasm32")]
            self.clear_applied_fusion(viewport);
            self.release_fusion_sources(ticket);
        }
    }

    fn release_fusion_sources(&mut self, ticket: FusionTicket) {
        let [base, overlay] = ticket.sources;
        self.drop_unheld_residency(base);
        if overlay != base {
            self.drop_unheld_residency(overlay);
        }
    }

    pub(super) fn drop_unheld_residency(&mut self, id: u64) {
        if !self.fusion.pins(id)
            && let Some(index) = self
                .residencies
                .iter()
                .position(|volume| volume.id == id && volume.holds.is_empty())
        {
            self.residencies.remove(index);
        }
    }
}

fn compare_fusion_frame(expected: &mut Option<String>, actual: &str) -> Result<(), VolumeRefusal> {
    if actual.is_empty() || expected.as_deref().is_some_and(|frame| frame != actual) {
        return Err(VolumeRefusal::FusionFrame);
    }
    if expected.is_none() {
        *expected = Some(actual.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tickets {
    use super::{FusionPairs, FusionTicket, VolumeRefusal};

    #[test]
    fn draw_and_release_select_only_the_exact_worker_ticket() {
        let old = FusionTicket {
            serial: 3,
            viewport: 0,
            generation: 10,
            sources: [24, 25],
        };
        let new = FusionTicket {
            serial: 4,
            viewport: 0,
            generation: 11,
            sources: [24, 26],
        };
        let mut pairs = FusionPairs {
            active: Some(old),
            pending: Some(new),
            ..FusionPairs::default()
        };

        assert_eq!(pairs.ticket(0, 10, 3), Err(VolumeRefusal::FusionStale));
        assert!(
            pairs.pins(25),
            "the published pair stays usable for restoration"
        );
        assert_eq!(pairs.ticket(0, 11, 4), Ok(new));
        assert_eq!(pairs.ticket(0, 10, 4), Err(VolumeRefusal::FusionStale));
        assert_eq!(pairs.ticket(1, 11, 4), Err(VolumeRefusal::FusionStale));
        pairs.pending = None;
        pairs.active = Some(new);
        assert_eq!(pairs.ticket(0, 10, 3), Err(VolumeRefusal::FusionStale));
        assert_eq!(pairs.ticket(0, 11, 4), Ok(new));
    }
}
