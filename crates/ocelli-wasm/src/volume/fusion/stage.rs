//! Exclusive encoded local sources for a detached fusion candidate.

use super::super::{StagingFraming, VolumeRefusal, VolumeWorker, with_worker};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

#[derive(Clone, Copy)]
pub(super) struct LocalStage {
    viewport: u32,
    generation: u32,
    cell_generation: u32,
    residency: u64,
    series: u32,
    claim: u64,
}

impl LocalStage {
    pub(super) fn matches(self, viewport: u32, generation: u32, claim: u64) -> bool {
        self.viewport == viewport && self.generation == generation && self.claim == claim
    }
}

#[derive(Default)]
pub(super) struct LocalStages {
    claims: [Option<LocalStage>; 2],
    serial: u64,
}

impl LocalStages {
    pub(super) fn claimed_by_peer(&self, viewport: u32) -> bool {
        self.claims
            .iter()
            .flatten()
            .any(|stage| stage.viewport != viewport)
    }

    pub(super) fn get(&self, series: u32) -> Option<LocalStage> {
        self.claims
            .iter()
            .flatten()
            .find(|stage| stage.series == series)
            .copied()
    }

    pub(super) fn finish(&mut self, claim: u64) {
        if let Some(slot) = self
            .claims
            .iter_mut()
            .find(|slot| slot.is_some_and(|stage| stage.claim == claim))
        {
            *slot = None;
        }
    }
}

impl VolumeWorker {
    fn claim_local_fusion_stage(
        &mut self,
        viewport: u32,
        generation: u32,
        series: u32,
    ) -> Result<u64, VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.cpu.is_some() {
            return Err(VolumeRefusal::TierCUnavailable);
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
            .get_mut(index)
            .ok_or(VolumeRefusal::NoCell)?;
        if generation_slot.is_some_and(|previous| generation.wrapping_sub(previous) >= 1 << 31) {
            return Err(VolumeRefusal::FusionStale);
        }
        if series == 0
            || self.fusion.local_stages.get(series).is_some()
            || self.staged.iter().any(|set| set.series == series)
            || self
                .residencies
                .iter()
                .any(|volume| volume.series == series)
        {
            return Err(VolumeRefusal::WrongResidency);
        }
        let claim = self
            .fusion
            .local_stages
            .serial
            .checked_add(1)
            .ok_or(VolumeRefusal::FusionStale)?;
        let stage = LocalStage {
            viewport,
            generation,
            cell_generation: cell.generation,
            residency: cell.residency,
            series,
            claim,
        };
        self.retire_local_fusion_stages(viewport, Some(generation));
        let stages = &mut self.fusion.local_stages;
        let slot = stages
            .claims
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(VolumeRefusal::FusionActive)?;
        *slot = Some(stage);
        stages.serial = claim;
        if let Some(slot) = self.fusion.generations.get_mut(index) {
            *slot = Some(generation);
        }
        Ok(claim)
    }

    pub(super) fn validate_local_fusion_owner(
        &self,
        stage: LocalStage,
    ) -> Result<(), VolumeRefusal> {
        let index = self.cell_index(stage.viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.generation == stage.cell_generation && cell.residency == stage.residency {
            Ok(())
        } else {
            Err(VolumeRefusal::FusionStale)
        }
    }

    pub(in crate::volume) fn check_local_fusion_stage(
        &self,
        series: u32,
        instance: u32,
        len: u32,
        claim: u64,
    ) -> Result<(), VolumeRefusal> {
        let Some(stage) = self.fusion.local_stages.get(series) else {
            return if claim == 0 {
                Ok(())
            } else {
                Err(VolumeRefusal::FusionStale)
            };
        };
        if stage.claim != claim {
            return Err(VolumeRefusal::FusionStale);
        }
        self.validate_local_fusion_owner(stage)?;
        let bytes = self
            .staged
            .iter()
            .filter(|set| self.fusion.local_stages.get(set.series).is_some())
            .flat_map(|set| {
                set.instances
                    .iter()
                    .filter(move |slot| set.series != series || slot.index != instance)
            })
            .map(|slot| u64::try_from(slot.body.bytes.len()).unwrap_or(u64::MAX))
            .fold(u64::from(len), u64::saturating_add);
        if bytes <= self.residency_budget {
            Ok(())
        } else {
            Err(VolumeRefusal::FusionBudget)
        }
    }

    pub(in crate::volume) fn owns_local_fusion_stage(&self, series: u32) -> bool {
        self.fusion.local_stages.get(series).is_some()
    }

    fn cancel_local_fusion_stage(
        &mut self,
        viewport: u32,
        generation: u32,
        series: u32,
        claim: u64,
    ) -> bool {
        if !self
            .fusion
            .local_stages
            .get(series)
            .is_some_and(|stage| stage.matches(viewport, generation, claim))
        {
            return false;
        }
        self.fusion.local_stages.finish(claim);
        self.staged.retain(|set| set.series != series);
        true
    }

    pub(super) fn retire_local_fusion_stages(
        &mut self,
        viewport: u32,
        keep_generation: Option<u32>,
    ) {
        for slot in &mut self.fusion.local_stages.claims {
            if let Some(stage) = *slot
                && stage.viewport == viewport
                && Some(stage.generation) != keep_generation
            {
                self.staged.retain(|set| set.series != stage.series);
                *slot = None;
            }
        }
    }

    /// Invalidate encoded leases from the replaced device, including leases
    /// on cells without a held plane. Resident pair tickets have their own
    /// recovery and are unaffected by retiring the encoded inputs.
    pub(in crate::volume) fn retire_local_fusion_stages_for_recovery(&mut self) {
        let claims = core::mem::take(&mut self.fusion.local_stages.claims);
        self.staged.retain(|set| {
            !claims
                .iter()
                .flatten()
                .any(|stage| stage.series == set.series)
        });
    }
}

/// Claim one unused series key for a single detached local source.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_fusion_claim_local))]
pub fn volume_fusion_claim_local(viewport: u32, generation: u32, series: u32) -> u64 {
    with_worker(
        |worker| match worker.claim_local_fusion_stage(viewport, generation, series) {
            Ok(claim) => {
                worker.record_refusal(None, None);
                claim
            }
            Err(refusal) => {
                worker.record_refusal(Some(refusal), None);
                0
            }
        },
    )
    .unwrap_or(0)
}

/// Stage one file with the exact claim and existing bulk ticket.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_fusion_stage_local))]
pub fn volume_fusion_stage_local(
    ticket: u32,
    len: u32,
    series: u32,
    instance: u32,
    stack: u32,
    claim: u64,
) -> u32 {
    let framing = StagingFraming {
        kind: 0,
        boundary: "",
        expected: None,
        local_claim: claim,
    };
    u32::from(
        with_worker(|worker| {
            if claim == 0 {
                worker.record_refusal(Some(VolumeRefusal::FusionStale), None);
                return false;
            }
            worker.record_refusal(Some(VolumeRefusal::Parse), None);
            worker.stage(ticket, len, series, instance, stack, framing)
        })
        .unwrap_or(false),
    )
}

/// Release only this encoded claim, independent of the visible pair.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_fusion_cancel_local))]
pub fn volume_fusion_cancel_local(viewport: u32, generation: u32, series: u32, claim: u64) -> bool {
    with_worker(|worker| worker.cancel_local_fusion_stage(viewport, generation, series, claim))
        .unwrap_or(false)
}
