//! Timepoint staging, decoded admission and per-viewport adoption.

use ocelli_cache::VolumeId;
use ocelli_dicom::TemporalError;
use ocelli_volume::TemporalGeometry;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

use super::{
    BulkOwner, Residency, StagedBody, StagedInstance, StagedSeries, TemporalFrameSlot,
    VolumeRefusal, VolumeWorker, with_worker,
};

struct TimeTarget {
    series: u32,
    time: u32,
    times: u32,
    attempt: u32,
}

impl Residency {
    /// Temporal members share one logical atlas volume and occupy distinct time keys.
    pub(super) fn brick_volume(&self) -> VolumeId {
        if self.times > 1 {
            // Opaque plain residency handles are u32-ranged. A temporal
            // series lives in the other namespace for this worker lifetime.
            VolumeId((1_u64 << 32) | u64::from(self.series))
        } else {
            VolumeId(self.id)
        }
    }
}

impl VolumeWorker {
    fn time_bytes_fit(&self, bytes: u64, key: (u32, u32, u32)) -> bool {
        self.resident_bytes()
            .saturating_add(self.temporal_staged_bytes(Some(key)))
            .saturating_add(bytes)
            <= self.residency_budget
    }

    pub(super) fn temporal_staged_bytes(&self, except: Option<(u32, u32, u32)>) -> u64 {
        self.staged
            .iter()
            .filter(|set| set.times > 1)
            .flat_map(|set| {
                set.instances
                    .iter()
                    .filter(move |source| except != Some((set.series, set.time, source.index)))
            })
            .map(|source| u64::try_from(source.body.bytes.len()).unwrap_or(u64::MAX))
            .fold(0, u64::saturating_add)
    }

    fn stage_time(
        &mut self,
        ticket: u32,
        source: u32,
        target: TimeTarget,
        frames: &[u32],
    ) -> Result<(), VolumeRefusal> {
        let TimeTarget {
            series,
            time,
            times,
            attempt,
        } = target;
        if times < 2 || time >= times || attempt == 0 || frames.is_empty() || frames.len() > 131_072
        {
            return Err(VolumeRefusal::Temporal(TemporalError::TemporalGap));
        }
        if self.owns_local_fusion_stage(series)
            || self
                .staged
                .iter()
                .any(|set| set.series == series && set.times != times)
            || self
                .residencies
                .iter()
                .any(|held| held.series == series && held.times != times)
        {
            return Err(VolumeRefusal::Temporal(
                TemporalError::TemporalCountDisagreement,
            ));
        }
        let frames = frames.chunks_exact(2);
        if !frames.remainder().is_empty() {
            return Err(VolumeRefusal::StackPositions);
        }
        let mut temporal_frames = Vec::with_capacity(frames.len());
        for pair in frames {
            let [file_frame, stack] = pair else {
                return Err(VolumeRefusal::StackPositions);
            };
            temporal_frames.push(TemporalFrameSlot {
                file_frame: *file_frame,
                stack: *stack,
            });
        }
        let bulk = self
            .bulk
            .as_ref()
            .filter(|bulk| ticket != 0 && bulk.ticket == ticket && bulk.owner == BulkOwner::Volume)
            .ok_or(VolumeRefusal::Parse)?;
        let bytes = u64::try_from(bulk.bytes.len())
            .map_err(|_| VolumeRefusal::TemporalResidencyExceeded)?;
        if !self.time_bytes_fit(bytes, (series, time, source)) {
            return Err(VolumeRefusal::TemporalResidencyExceeded);
        }
        let bulk = self.bulk.take().ok_or(VolumeRefusal::Parse)?;
        let instance = StagedInstance {
            index: source,
            stack: 0,
            body: StagedBody {
                bytes: bulk.bytes,
                kind: 0,
                boundary: String::new(),
                expected: None,
            },
            temporal_frames: Some(temporal_frames),
        };
        if let Some(set) = self
            .staged
            .iter_mut()
            .find(|set| set.series == series && set.time == time)
        {
            if set.attempt != attempt {
                set.attempt = attempt;
                set.instances.clear();
            }
            if let Some(slot) = set.instances.iter_mut().find(|slot| slot.index == source) {
                *slot = instance;
            } else {
                set.instances.push(instance);
            }
        } else {
            self.staged.push(StagedSeries {
                series,
                time,
                times,
                attempt,
                instances: vec![instance],
            });
        }
        Ok(())
    }

    fn discard_time_stage(&mut self, series: u32, time: u32, attempt: u32) {
        self.staged.retain(|set| {
            set.series != series || set.time != time || set.attempt != attempt || set.times == 1
        });
    }

    fn construct_time(
        &mut self,
        viewport: u32,
        target: TimeTarget,
        preload: bool,
    ) -> Result<u32, VolumeRefusal> {
        let TimeTarget {
            series,
            time,
            times,
            attempt,
        } = target;
        if times < 2 || time >= times || attempt == 0 {
            return Err(VolumeRefusal::Temporal(TemporalError::TemporalGap));
        }
        self.cell_index(viewport)?;
        if preload {
            let held_count = self
                .residencies
                .iter()
                .filter(|member| {
                    member.series == series && member.times > 1 && !member.holds.is_empty()
                })
                .count();
            if held_count >= 2
                && !self
                    .residencies
                    .iter()
                    .any(|member| member.series == series && member.time == time)
            {
                return Err(VolumeRefusal::TemporalResidencyExceeded);
            }
        } else {
            self.cancel_pending_time(viewport);
        }
        let stamp = self.next_use_stamp();
        let id = if let Some(member) = self
            .residencies
            .iter_mut()
            .find(|member| member.series == series && member.time == time && member.times == times)
        {
            member.last_used = stamp;
            if !preload && !member.holds.contains(&viewport) {
                member.holds.push(viewport);
            }
            let id = member.id;
            self.discard_time_stage(series, time, attempt);
            id
        } else {
            if !self.staged.iter().any(|set| {
                set.series == series
                    && set.time == time
                    && set.times == times
                    && set.attempt == attempt
            }) {
                return Err(VolumeRefusal::NotStaged);
            }
            self.trim_temporal_cache(series, 1, viewport);
            let member = loop {
                let budget = self
                    .residency_budget
                    .saturating_sub(self.resident_bytes())
                    .saturating_sub(self.temporal_staged_bytes(None));
                match self.build_residency_at(series, budget, false, time, times) {
                    Ok(member) => break member,
                    Err(
                        VolumeRefusal::TemporalResidencyExceeded
                        | VolumeRefusal::Volume(crate::volume::VolumeError::ResidencyExceeded {
                            ..
                        }),
                    ) => {
                        if !self.evict_idle_time(viewport, None) {
                            return Err(VolumeRefusal::TemporalResidencyExceeded);
                        }
                    }
                    Err(error) => return Err(error),
                }
            };
            if self
                .residencies
                .iter()
                .filter(|old| old.series == series)
                .any(|old| {
                    old.times != times
                        || old.frame_of_reference != member.frame_of_reference
                        || !TemporalGeometry::from_volume(&old.volume).agrees_with(&member.volume)
                })
            {
                return Err(VolumeRefusal::Temporal(
                    TemporalError::TemporalGeometryMismatch,
                ));
            }
            self.install_residency(member, stamp, (!preload).then_some(viewport))
        };
        if preload {
            self.trim_temporal_cache(series, 2, viewport);
            #[cfg(target_arch = "wasm32")]
            self.prefetch_timepoint(viewport, id);
            return u32::try_from(id).map_err(|_| VolumeRefusal::UnknownResidency);
        }
        let current = self.cell_residency(viewport);
        if let Some(current) = current
            && current != id
            && self
                .residencies
                .iter()
                .any(|member| member.id == current && member.series == series)
        {
            let index = self.cell_index(viewport)?;
            self.cells
                .get_mut(index)
                .and_then(Option::as_mut)
                .ok_or(VolumeRefusal::NoCell)?
                .temporal_candidate = Some(id);
        } else if current != Some(id) {
            self.link_cell(viewport, id);
        }
        u32::try_from(id).map_err(|_| VolumeRefusal::UnknownResidency)
    }

    /// A temporal candidate is usable only by the viewport that requested it.
    pub(super) fn accepts_time_candidate(&self, viewport: u32, handle: u64) -> bool {
        self.cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .is_some_and(|cell| cell.temporal_candidate == Some(handle))
    }

    /// Promote an addressed assembled member after the ray or plane drew.
    pub(super) fn commit_time_candidate(&mut self, viewport: u32, handle: u64) {
        let Some(cell) = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get_mut(index))
            .and_then(Option::as_mut)
        else {
            return;
        };
        if cell.temporal_candidate != Some(handle) {
            return;
        }
        let previous = cell.residency;
        cell.temporal_candidate = None;
        cell.residency = handle;
        if let Some(old) = self
            .residencies
            .iter_mut()
            .find(|member| member.id == previous)
        {
            old.holds.retain(|held| *held != viewport);
            let series = old.series;
            self.trim_temporal_cache(series, 2, viewport);
        }
    }

    pub(super) fn cancel_pending_time(&mut self, viewport: u32) {
        let candidate = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get_mut(index))
            .and_then(Option::as_mut)
            .and_then(|cell| cell.temporal_candidate.take());
        let Some(candidate) = candidate else { return };
        if let Some(member) = self
            .residencies
            .iter_mut()
            .find(|member| member.id == candidate)
        {
            member.holds.retain(|held| *held != viewport);
            let series = member.series;
            self.trim_temporal_cache(series, 2, viewport);
        }
    }

    pub(super) fn cancel_time_for_series(&mut self, viewport: u32, series: u32) {
        let candidate = self
            .cell_index(viewport)
            .ok()
            .and_then(|index| self.cells.get(index))
            .and_then(Option::as_ref)
            .and_then(|cell| cell.temporal_candidate);
        if self
            .residencies
            .iter()
            .any(|member| member.series == series && Some(member.id) == candidate)
        {
            self.cancel_pending_time(viewport);
        }
    }

    pub(super) fn release_temporal_bricks(&self, _member: &Residency, _viewport: u32) {
        #[cfg(target_arch = "wasm32")]
        if _member.times > 1 {
            let _ = crate::canvas::with_volume_graph(_viewport, |graph, _ctx, _adapter, _row| {
                graph.release_unused_volume_time_bricks(_member.brick_volume(), _member.time);
                Ok(())
            });
        }
    }

    pub(super) fn trim_temporal_cache(&mut self, series: u32, count: usize, viewport: u32) {
        while self
            .residencies
            .iter()
            .filter(|member| member.series == series && member.times > 1)
            .count()
            > count
        {
            if !self.evict_idle_time(viewport, Some(series)) {
                break;
            }
        }
    }

    fn evict_idle_time(&mut self, viewport: u32, series: Option<u32>) -> bool {
        let victim = self
            .residencies
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                series.is_none_or(|series| member.series == series)
                    && member.times > 1
                    && member.holds.is_empty()
            })
            .min_by_key(|(_, member)| member.last_used)
            .map(|(index, _)| index);
        let Some(index) = victim else { return false };
        let removed = self.residencies.remove(index);
        self.release_temporal_bricks(&removed, viewport);
        self.push_evicted(removed.id);
        true
    }
}

/// Reserve a file's bulk slot only when the temporal staging budget admits it.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_alloc_time))]
#[must_use]
pub fn volume_alloc_time(len: u32, viewport: u32) -> u32 {
    with_worker(|worker| {
        while worker
            .resident_bytes()
            .saturating_add(worker.temporal_staged_bytes(None))
            .saturating_add(u64::from(len))
            > worker.residency_budget
        {
            if !worker.evict_idle_time(viewport, None) {
                worker.record_refusal(Some(VolumeRefusal::TemporalResidencyExceeded), None);
                return 0;
            }
        }
        worker.record_refusal(None, None);
        worker.alloc(len)
    })
    .unwrap_or(0)
}

/// Move one local file body with its selected file-frame/stack pairs into temporal staging.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_stage_time))]
#[must_use]
pub fn volume_stage_time(
    ticket: u32,
    series: u32,
    source: u32,
    time: u32,
    times: u32,
    attempt: u32,
    frames: &[u32],
) -> u32 {
    let target = TimeTarget {
        series,
        time,
        times,
        attempt,
    };
    with_worker(
        |worker| match worker.stage_time(ticket, source, target, frames) {
            Ok(()) => {
                worker.record_refusal(None, None);
                1
            }
            Err(error) => {
                worker.record_refusal(Some(error), None);
                0
            }
        },
    )
    .unwrap_or(0)
}

/// Discard one temporal staging attempt for a series.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_discard_time_stage))]
pub fn volume_discard_time_stage(series: u32, time: u32, attempt: u32) {
    let _ = with_worker(|worker| worker.discard_time_stage(series, time, attempt));
}

/// Assemble the addressed timepoint, either as lookahead or as a draw candidate.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_construct_time))]
#[must_use]
pub fn volume_construct_time(
    series: u32,
    viewport: u32,
    time: u32,
    times: u32,
    attempt: u32,
    preload: bool,
) -> u32 {
    let target = TimeTarget {
        series,
        time,
        times,
        attempt,
    };
    with_worker(
        |worker| match worker.construct_time(viewport, target, preload) {
            Ok(handle) => {
                worker.record_refusal(None, None);
                handle
            }
            Err(error) => {
                worker.record_refusal(Some(error), None);
                0
            }
        },
    )
    .unwrap_or(0)
}

/// The decoded and staged byte totals and the number of ready members of the series.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_time_usage))]
#[must_use]
pub fn volume_time_usage(series: u32) -> Vec<u64> {
    with_worker(|worker| {
        let count = worker
            .residencies
            .iter()
            .filter(|member| member.series == series && member.times > 1)
            .count();
        vec![
            worker.resident_bytes(),
            worker.temporal_staged_bytes(None),
            u64::try_from(count).unwrap_or(u64::MAX),
        ]
    })
    .unwrap_or_default()
}

/// Cancel an assembled candidate without changing the displayed member.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_cancel_time))]
pub fn volume_cancel_time(viewport: u32) {
    let _ = with_worker(|worker| worker.cancel_pending_time(viewport));
}
