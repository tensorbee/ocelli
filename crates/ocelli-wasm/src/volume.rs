//! The volume worker's staging, construction and residency, F-203 slice C2a.
//!
//! One thread-local [`VolumeWorker`] holds the ticketed bulk slot, the
//! staged sets keyed by the page's series key, the reference-counted
//! residencies and the event ring. The page posts each instance's encoded
//! bytes into linear memory through the bulk channel, one `alloc` and one
//! ticketed `stage` per instance, and the worker parses, decodes, converts,
//! groups and constructs with `ocelli-volume`, so slice spacing comes from
//! projected IPPs and Pixel Spacing is applied as PS3.3 C.7.6.2.1.1 states,
//! in Rust only.
//!
//! The module split is the plan's: the exports that touch no canvas compile
//! beside the host tests here, so the native tests drive the exports
//! directly, and the canvas accessor, the OffscreenCanvas calls and the
//! recovery driver join the wasm32-only submodule slice C2b adds. Slice C2b
//! also adds `volume_plane`, `volume_window`, `volume_probe`, the facts
//! post-pass, the per-viewport CPU canvas table, the GPU upload and
//! `recovery_action`, none of which exist here.
//!
//! Pixel and geometry arithmetic exists once, in `ocelli-pixel` and
//! `ocelli-volume`: [`ocelli_volume::frame_plane`] validates the extracted
//! geometry, [`ocelli_volume::group_planes`] runs the header-only size
//! check and the modality agreement checks,
//! [`ocelli_volume::Volume::assemble_planes`] assembles, and
//! [`ocelli_pixel::StoredPixelDescription::unpack`] is the one
//! mask-and-sign-extend reader, PS3.3 C.7.6.3. Nothing here re-derives a
//! formula. Pixels never leave the worker: bytes go in through the bulk
//! channel, and no export returns pixel bytes.
//!
//! The decode reads native Pixel Data only in this slice: an encapsulated
//! Pixel Data refuses [`VolumeRefusal::Encapsulated`] by name. The registry
//! decode path lands with the corpus-backed decode fixtures, and the
//! refusal is named so the limit is visible and never a silent wrong value.
//!
//! Refusals keep the last plane. Every construct refusal is answered by
//! name in a status reply (the message layer is slice D) and lands a
//! refused event on the ring, and the resident state is untouched.

use std::cell::RefCell;

use ocelli_cache::{KIND_REFUSED, KIND_RELEASED, RingEvent};
use ocelli_core::Stored;
use ocelli_dicom::{
    DicomwebSource, DispatchPath, MetadataSet, MetadataValue, ParsedDicom, SourceBatch,
    SourceResponseKind, SourceResponseLimits, Tag, VR, parse_part10, project_metadata,
};
use ocelli_pixel::{
    ByteOrder, ImageDimensions, PhotometricInterpretation, PixelRepresentation,
    PlanarConfiguration, SampleLayout, StoredBits, StoredPixelDescription,
};
use ocelli_viewport::boundary::{EVENT_HEADER_BYTES, EVENT_STRIDE};
use ocelli_viewport::ring::{EventRing, RING_CAPACITY};
use ocelli_volume::{
    FrameOfReferenceUid, ModalityLutKind, PlaneRecord, Volume, VolumeError, VoxelKind, frame_plane,
    group_planes,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

/// The worker's residency budget, in bytes of assembled volume.
///
/// The largest volume-eligible series in the corpus measured 6,242,400
/// stored bytes on 2026-11-25: `corpus/data/real/ct_cmb_mml`, 27
/// instances of 340 by 340, 16-bit, summed over Rows * Columns *
/// NumberOfFrames * SamplesPerPixel * BitsAllocated / 8 with pydicom 3.0.2
/// stop-before-pixels, grouped by SeriesInstanceUID, video modalities
/// excluded. 256 MiB holds that series more than forty times over, holds
/// the staged copy beside the assembled volume inside one wasm worker's
/// linear memory, and refuses a series that cannot fit before any decode
/// runs. The pin test holds the measured figure.
pub const VOLUME_RESIDENCY_BYTES: u64 = 256 * 1024 * 1024;

/// Pixel Data, the one element the metadata projection keeps out.
const PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);
/// Modality LUT Sequence, PS3.3 C.11.1. Its presence refuses the series.
const MODALITY_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3010);
/// Number of Frames, PS3.3 C.7.6.6. Above one the source is multiframe.
const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);

/// Why a construct or a stage answer is a refusal.
///
/// The status reply carries the refusal's name and the refused ring event
/// carries [`VolumeRefusal::code`] at payload bytes 8..12, so the two
/// vocabularies live in this one table. The codes are the volume worker's
/// own, defined by the plan's 32-byte payload layout, and 0 is never a
/// code, because payload bytes 0..8 hold the residency id, which is 0 on a
/// refusal before any volume exists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VolumeRefusal {
    /// No staged set exists for the series key yet.
    NotStaged,
    /// A staged body is not a readable Part 10 instance response, raw or
    /// multipart.
    Parse,
    /// A staged instance declares more than one frame, PS3.3 C.7.6.6.
    Multiframe,
    /// Image pixel attributes this route cannot resolve.
    Attribute,
    /// An encapsulated Pixel Data, which this slice's decode does not read.
    Encapsulated,
    /// A slice failed to decode, convert or place.
    Decode,
    /// Every named [`VolumeError`] the crate refuses, with its own code.
    Volume(VolumeError),
}

impl VolumeRefusal {
    /// The refusal code the refused ring event carries at bytes 8..12.
    ///
    /// Code 1 was `RepeatedIndex`, retired when a stage of an index a
    /// series already holds became a replacement of that slot instead of a
    /// refusal. The later codes keep their numbers, so the page's event
    /// vocabulary never shifts underneath a released page.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::NotStaged => 2,
            Self::Parse => 3,
            Self::Multiframe => 4,
            Self::Attribute => 5,
            Self::Encapsulated => 6,
            Self::Decode => 7,
            Self::Volume(error) => match error {
                VolumeError::TooFewSlices => 8,
                VolumeError::DuplicatePosition { .. } => 9,
                VolumeError::NonUniformSpacing { .. } => 10,
                VolumeError::ShearedVolume { .. } => 11,
                VolumeError::InconsistentShear { .. } => 12,
                VolumeError::OrthogonalStack => 13,
                VolumeError::NotOneVolume => 14,
                VolumeError::InconsistentDimensions => 15,
                VolumeError::InconsistentSpacing => 16,
                VolumeError::UnsupportedVoxelKind { .. } => 17,
                VolumeError::SliceOutOfRange { .. } => 18,
                VolumeError::SliceSizeMismatch { .. } => 19,
                VolumeError::ModalityDisagreement => 20,
                VolumeError::ModalityLutSequence => 21,
                VolumeError::ResidencyExceeded { .. } => 22,
                VolumeError::FrameAttributes(_) => 23,
                VolumeError::MissingFrameOfReference => 24,
                VolumeError::DescriptionMismatch { .. } => 25,
                // The level, brick, slab and plane-sampling refusals cannot
                // arise on the construct path, which assembles and places
                // level 0 only. Named here so a new variant asks for its
                // own code instead of inheriting 26 silently.
                VolumeError::LevelAbsent { .. }
                | VolumeError::LevelShape
                | VolumeError::BrickNotReady { .. }
                | VolumeError::SliceNotPresent { .. }
                | VolumeError::BrickCut { .. }
                | VolumeError::SlabThickness
                | VolumeError::SlabNormal
                | VolumeError::ObliquePlane
                | VolumeError::PlaneOutOfRange { .. } => 26,
            },
        }
    }
}

/// One staged instance's bytes and the framing its parse needs.
struct StagedBody {
    bytes: Vec<u8>,
    /// 0 raw local file bytes, 1 a multipart WADO-RS instance body.
    kind: u32,
    /// The multipart boundary, empty for kind 0.
    boundary: String,
}

/// The staged set of one series key, in arrival order.
struct StagedSeries {
    series: u32,
    instances: Vec<(u32, StagedBody)>,
}

/// One constructed volume, held by the viewports that asked for it.
struct Residency {
    series: u32,
    /// The id every reply and ring event about this volume carries. Ids are
    /// u32-ranged so the construct export can return one, and the ring
    /// payload still carries each as a `u64` at bytes 0..8.
    id: u64,
    volume: Volume,
    /// The viewports holding this residency, one entry per viewport, so a
    /// second construct from the same viewport does not count twice.
    holds: Vec<u32>,
}

/// The outstanding bulk slot. The ticket, not the address, is the
/// authorization, in the session's shape. The address is not stored: the
/// alloc export already returned it, and the page writes through it in
/// linear memory.
struct Bulk {
    ticket: u32,
    bytes: Vec<u8>,
}

/// The volume worker's state. One worker, one wasm instance, one thread.
struct VolumeWorker {
    bulk: Option<Bulk>,
    staged: Vec<StagedSeries>,
    residencies: Vec<Residency>,
    ring: EventRing,
    next_ticket: u32,
    next_residency_id: u32,
    #[cfg(not(target_arch = "wasm32"))]
    next_address: u32,
}

impl VolumeWorker {
    fn new() -> Self {
        Self {
            bulk: None,
            staged: Vec::new(),
            residencies: Vec::new(),
            ring: EventRing::new(),
            next_ticket: 1,
            next_residency_id: 1,
            #[cfg(not(target_arch = "wasm32"))]
            next_address: 1,
        }
    }

    fn fresh_ticket(&mut self) -> u32 {
        let ticket = self.next_ticket;
        self.next_ticket = next_nonzero(self.next_ticket);
        ticket
    }

    /// Reserve `len` bytes and return the write address.
    ///
    /// `0` means refused and no slot was created. A second call while one
    /// allocation is outstanding returns `0` and keeps the first. An
    /// instance larger than the residency budget can never construct, so
    /// the slot refuses it here.
    fn alloc(&mut self, len: u32) -> u32 {
        if self.bulk.is_some() || u64::from(len) > VOLUME_RESIDENCY_BYTES {
            return 0;
        }
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        let bytes = vec![0_u8; size];
        let address = self.address_for(&bytes);
        if address == 0 {
            return 0;
        }
        let ticket = self.fresh_ticket();
        self.bulk = Some(Bulk { ticket, bytes });
        address
    }

    /// Lifetime ticket for the outstanding allocation. `0` when there is none.
    const fn bulk_ticket(&self) -> u32 {
        match &self.bulk {
            Some(bulk) => bulk.ticket,
            None => 0,
        }
    }

    /// Drop the outstanding slot when `ticket` is current. A foreign ticket
    /// leaves the slot.
    fn release_bulk(&mut self, ticket: u32) -> bool {
        match &self.bulk {
            Some(bulk) if ticket != 0 && ticket == bulk.ticket => self.bulk = None,
            _ => return false,
        }
        true
    }

    /// Copy test bytes into the outstanding allocation.
    ///
    /// Wasm writes the same bytes through the address `alloc` returned,
    /// which a native test has no view of, so the tests copy through this
    /// seam instead.
    #[cfg(test)]
    fn write_bulk(&mut self, ticket: u32, bytes: &[u8]) -> bool {
        let Some(bulk) = self.bulk.as_mut() else {
            return false;
        };
        if bulk.ticket != ticket || bulk.bytes.len() != bytes.len() {
            return false;
        }
        bulk.bytes.copy_from_slice(bytes);
        true
    }

    /// Stage the outstanding bytes as one instance of one series key.
    ///
    /// `kind` is 0 for raw local file bytes and 1 for a multipart WADO-RS
    /// instance body, whose boundary is required. The slot is consumed on
    /// success and left in place on every refusal, the foreign-ticket rule
    /// the session's release export states. A later stage of the same index
    /// replaces that slot, the legitimate-replacement rule of decode's
    /// stage, so a series' staged set never holds a repeated index and the
    /// set cannot refuse one at construct.
    fn stage(
        &mut self,
        ticket: u32,
        len: u32,
        series: u32,
        instance: u32,
        kind: u32,
        boundary: &str,
    ) -> bool {
        if kind > 1 || (kind == 1 && boundary.is_empty()) {
            return false;
        }
        {
            let Some(bulk) = self.bulk.as_ref() else {
                return false;
            };
            if ticket == 0 || ticket != bulk.ticket {
                return false;
            }
            if bulk.bytes.len() != usize::try_from(len).unwrap_or(usize::MAX) {
                return false;
            }
        }
        let bulk = match self.bulk.take() {
            Some(bulk) => bulk,
            None => return false,
        };
        let body = StagedBody {
            bytes: bulk.bytes,
            kind,
            boundary: boundary.to_owned(),
        };
        match self.staged.iter_mut().find(|set| set.series == series) {
            Some(set) => match set
                .instances
                .iter_mut()
                .find(|(index, _)| *index == instance)
            {
                Some(slot) => *slot = (instance, body),
                None => set.instances.push((instance, body)),
            },
            None => self.staged.push(StagedSeries {
                series,
                instances: vec![(instance, body)],
            }),
        }
        true
    }

    /// Construct the staged set of one series key, or refuse by name.
    ///
    /// A construct for a series whose residency already exists adopts that
    /// residency and adds the calling viewport's hold, a second construct
    /// from the same viewport not counting twice, because three cells
    /// asking for one series key serialize in the single-threaded worker
    /// and one construction runs. Otherwise the staged set is parsed,
    /// decoded, converted, grouped and constructed: the header-only
    /// grouping runs the size check over the plane records before any
    /// decode, the volume is assembled, and slices decode one at a time
    /// and are placed in the public order, so the decoded series is never
    /// held whole. A refusal keeps the staged set, so the retry AC16 asks
    /// for can construct it unchanged. A successful construct drops the
    /// series' staged slots, the plan's ownership ruling, on the build
    /// path and on the adopt path alike, so the bytes are not held
    /// resident beside the volume and the same indices can be staged
    /// again after a release or an eviction.
    fn construct(&mut self, series: u32, viewport: u32) -> Result<u32, VolumeRefusal> {
        if let Some(residency) = self
            .residencies
            .iter_mut()
            .find(|residency| residency.series == series)
        {
            if !residency.holds.contains(&viewport) {
                residency.holds.push(viewport);
            }
            // An adopt is a successful construct of the series, so its
            // staged slots drop here too. A residency exists only after a
            // construct already consumed a staged set, so anything staged
            // since is superseded and never held beside the volume.
            self.staged.retain(|set| set.series != series);
            return Ok(u32::try_from(residency.id).unwrap_or(0));
        }
        let Some(position) = self.staged.iter().position(|set| set.series == series) else {
            return Err(VolumeRefusal::NotStaged);
        };
        let Some(staged) = self.staged.get(position) else {
            return Err(VolumeRefusal::NotStaged);
        };
        // Pass 1, headers only, one instance at a time: parse, project,
        // refuse a multiframe source, refuse an encapsulated Pixel Data
        // this slice's decode does not read, and extract the plane record.
        // No samples exist yet, so no decode has run.
        let mut records = Vec::new();
        for (_, body) in &staged.instances {
            let parsed = parse_body(body)?;
            if parsed.transfer_syntax().dispatch_path() == DispatchPath::Encapsulated {
                return Err(VolumeRefusal::Encapsulated);
            }
            let metadata = project_metadata(&parsed).map_err(|_| VolumeRefusal::Attribute)?;
            refuse_multiframe(&metadata)?;
            records.push(plane_record(&metadata)?);
        }
        // The header-computed size check runs here, over the plane-only
        // records, and refuses ResidencyExceeded before any decode runs.
        let candidate =
            group_planes(records, VOLUME_RESIDENCY_BYTES).map_err(VolumeRefusal::Volume)?;
        let mut volume =
            Volume::assemble_planes(candidate.clone()).map_err(VolumeRefusal::Volume)?;
        // Pass 2, one slice at a time in the public order: parse again for
        // the Pixel Data, read the native containers, unpack through the
        // library's one reader, convert to the volume's kind, and place.
        for (sorted, arrival) in volume.order.clone().into_iter().enumerate() {
            let body = staged
                .instances
                .get(arrival)
                .map(|entry| &entry.1)
                .ok_or(VolumeRefusal::Decode)?;
            let parsed = parse_body(body)?;
            let containers = pixel_containers(&parsed)?;
            let description = candidate
                .records
                .get(arrival)
                .map(|record| record.description)
                .ok_or(VolumeRefusal::Decode)?;
            let count = description
                .sample_count()
                .map_err(|_| VolumeRefusal::Attribute)?;
            let mut stored = vec![Stored(0.0); count];
            description
                .unpack(&containers, ByteOrder::LittleEndian, &mut stored)
                .map_err(|_| VolumeRefusal::Decode)?;
            let bytes = voxel_bytes(volume.voxel, &stored)?;
            let index = u32::try_from(sorted).map_err(|_| VolumeRefusal::Decode)?;
            volume.place(index, &bytes).map_err(VolumeRefusal::Volume)?;
        }
        let id = u64::from(self.next_residency_id);
        self.next_residency_id = next_nonzero(self.next_residency_id);
        // The plan's ownership ruling: the series' staged slots drop after
        // its successful construct. A refusal above returned early and kept
        // them for the retry.
        self.staged.remove(position);
        self.residencies.push(Residency {
            series,
            id,
            volume,
            holds: vec![viewport],
        });
        Ok(u32::try_from(id).unwrap_or(0))
    }

    /// Construct, and land a refused event on the ring when the construct
    /// refuses. The handle or 0, the export's own answer.
    fn construct_or_refuse(&mut self, series: u32, viewport: u32) -> u32 {
        match self.construct(series, viewport) {
            Ok(handle) => handle,
            Err(refusal) => {
                self.push_refused(viewport, refusal);
                0
            }
        }
    }

    /// Release one viewport's hold on one series' residency.
    ///
    /// A release from a viewport that holds nothing changes nothing. The
    /// residency drops only when the last holding viewport releases, so
    /// replacing the series in one preset cell never pulls the volume out
    /// from under the other two. Every hold release lands a released event
    /// on the ring, not only the last one: the plan's ruling is that
    /// residency is reference-counted per viewport and released per
    /// viewport, so kind 7 names one viewport's hold release and never
    /// means the volume is gone. The payload's residency id is what ties
    /// the event to the volume that may still be resident.
    fn release(&mut self, series: u32, viewport: u32) -> bool {
        let Some(position) = self
            .residencies
            .iter()
            .position(|residency| residency.series == series)
        else {
            return false;
        };
        let Some(residency) = self.residencies.get_mut(position) else {
            return false;
        };
        let Some(hold) = residency.holds.iter().position(|held| *held == viewport) else {
            return false;
        };
        residency.holds.remove(hold);
        let id = residency.id;
        let last = residency.holds.is_empty();
        if last {
            self.residencies.remove(position);
        }
        self.push_released(viewport, id);
        true
    }

    /// Copy the ring the same way `EventRing::copy_pending` does.
    fn drain_events(&mut self, out: &mut [u8]) -> usize {
        self.ring.copy_pending(out)
    }

    /// A construct refusal lands a refused event on the ring, with the
    /// residency id at 0..8, which is 0 because no volume exists to name,
    /// and the refusal code at 8..12. Both ranges sit inside the fixed
    /// 32-byte layout, so the `get_mut` guards cannot skip a write.
    fn push_refused(&mut self, viewport: u32, refusal: VolumeRefusal) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(8..12) {
            slot.copy_from_slice(&refusal.code().to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: KIND_REFUSED,
            viewport,
            seq,
            payload,
        });
    }

    /// A release lands a released event on the ring, with the residency id
    /// at 0..8.
    fn push_released(&mut self, viewport: u32, id: u64) {
        let mut payload = [0_u8; 32];
        if let Some(slot) = payload.get_mut(0..8) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        self.ring.push_with_seq(|seq| RingEvent {
            kind: KIND_RELEASED,
            viewport,
            seq,
            payload,
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn address_for(&self, bytes: &[u8]) -> u32 {
        let addr = match bytes.first() {
            Some(byte) => core::ptr::from_ref(byte).addr(),
            None => 0,
        };
        u32::try_from(addr).unwrap_or(0)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn address_for(&mut self, bytes: &[u8]) -> u32 {
        let _ = bytes;
        let address = self.next_address;
        self.next_address = next_nonzero(self.next_address);
        address
    }
}

/// Advance a ticket or id counter, never through 0.
const fn next_nonzero(value: u32) -> u32 {
    if value == u32::MAX { 1 } else { value + 1 }
}

thread_local! {
    static WORKER: RefCell<VolumeWorker> = RefCell::new(VolumeWorker::new());
}

fn with_worker<T>(body: impl FnOnce(&mut VolumeWorker) -> T) -> Option<T> {
    WORKER.with(|slot| {
        let Ok(mut worker) = slot.try_borrow_mut() else {
            return None;
        };
        Some(body(&mut worker))
    })
}

/// Parse one staged body exactly as its kind names: kind 0 a raw Part 10
/// file, kind 1 a multipart WADO-RS instance body parsed through the
/// bounded `DicomwebSource` seam with the staged boundary, one part.
fn parse_body(body: &StagedBody) -> Result<ParsedDicom, VolumeRefusal> {
    match body.kind {
        0 => parse_part10(&body.bytes).map_err(|_| VolumeRefusal::Parse),
        1 => {
            let limits = SourceResponseLimits {
                encoded_body_max: usize::try_from(VOLUME_RESIDENCY_BYTES).unwrap_or(usize::MAX),
                decoded_max: usize::try_from(VOLUME_RESIDENCY_BYTES).unwrap_or(usize::MAX),
                max_parts: 1,
                max_rows: 0,
            };
            let kind = SourceResponseKind::WadoRsInstances {
                boundary: body.boundary.clone(),
            };
            match DicomwebSource.consume_borrowed(&body.bytes, &kind, &limits) {
                Ok(SourceBatch::Instances(mut instances)) => match instances.pop() {
                    Some(parsed) if instances.is_empty() => Ok(parsed),
                    _ => Err(VolumeRefusal::Parse),
                },
                _ => Err(VolumeRefusal::Parse),
            }
        }
        // Stage refused every other kind, so no staged body carries one.
        _ => Err(VolumeRefusal::Parse),
    }
}

/// Refuse a multiframe source by name, PS3.3 C.7.6.6, before any
/// attribute extraction. A present NumberOfFrames of 1 is a single frame.
fn refuse_multiframe(metadata: &MetadataSet) -> Result<(), VolumeRefusal> {
    let Some(element) = metadata.get(NUMBER_OF_FRAMES) else {
        return Ok(());
    };
    let text = element.semantic_text().ok_or(VolumeRefusal::Attribute)?;
    let frames = text
        .first()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .ok_or(VolumeRefusal::Attribute)?;
    if frames > 1 {
        return Err(VolumeRefusal::Multiframe);
    }
    Ok(())
}

/// One unsigned 16-bit value out of the projected metadata.
fn unsigned_value(metadata: &MetadataSet, tag: Tag) -> Result<u16, VolumeRefusal> {
    match metadata.get(tag).map(|element| element.value()) {
        Some(MetadataValue::Unsigned16(values)) => {
            values.first().copied().ok_or(VolumeRefusal::Attribute)
        }
        _ => Err(VolumeRefusal::Attribute),
    }
}

/// `N` decimal string values out of one DS element, PS3.5 6.2.
///
/// A missing element, a wrong value count or an unparseable value refuses
/// with the attribute error a non-finite value produces in `frame_plane`,
/// so missing and malformed geometry share one named refusal. The values
/// come back as a fixed array, so no caller slices them apart.
fn fixed_decimals<const N: usize>(
    metadata: &MetadataSet,
    tag: Tag,
    malformed: ocelli_pixel::PixelError,
) -> Result<[f64; N], VolumeRefusal> {
    let refused = VolumeRefusal::Volume(VolumeError::FrameAttributes(malformed));
    let Some(element) = metadata.get(tag) else {
        return Err(refused);
    };
    let Some(text) = element.semantic_text() else {
        return Err(refused);
    };
    if text.len() != N {
        return Err(refused);
    }
    let mut values = [0.0_f64; N];
    for (slot, piece) in values.iter_mut().zip(text) {
        match piece.trim().parse::<f64>() {
            Ok(value) => *slot = value,
            Err(_) => return Err(refused),
        }
    }
    Ok(values)
}

/// One optional decimal f32, or the default PS3.3 C.11.1 gives an absent
/// rescale: slope 1, intercept 0, no transform.
fn optional_rescale(metadata: &MetadataSet, tag: Tag, default: f32) -> Result<f32, VolumeRefusal> {
    let Some(element) = metadata.get(tag) else {
        return Ok(default);
    };
    let Some(text) = element.semantic_text() else {
        return Err(VolumeRefusal::Attribute);
    };
    text.first()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .ok_or(VolumeRefusal::Attribute)
}

/// The Photometric Interpretation the layout needs, PS3.3 C.7.6.3.1.2.
fn photometric_of(metadata: &MetadataSet) -> Result<PhotometricInterpretation, VolumeRefusal> {
    let element = metadata
        .get(Tag(0x0028, 0x0004))
        .ok_or(VolumeRefusal::Attribute)?;
    let parts = element.semantic_text().ok_or(VolumeRefusal::Attribute)?;
    let code = parts
        .into_iter()
        .find(|part| !part.is_empty())
        .ok_or(VolumeRefusal::Attribute)?;
    match code {
        "MONOCHROME1" => Ok(PhotometricInterpretation::Monochrome1),
        "MONOCHROME2" => Ok(PhotometricInterpretation::Monochrome2),
        "PALETTE COLOR" => Ok(PhotometricInterpretation::PaletteColor),
        "RGB" => Ok(PhotometricInterpretation::Rgb),
        "YBR_FULL" => Ok(PhotometricInterpretation::YbrFull),
        "YBR_FULL_422" => Ok(PhotometricInterpretation::YbrFull422),
        "YBR_PARTIAL_422" => Ok(PhotometricInterpretation::YbrPartial422),
        "YBR_ICT" => Ok(PhotometricInterpretation::YbrIct),
        "YBR_RCT" => Ok(PhotometricInterpretation::YbrRct),
        _ => Err(VolumeRefusal::Attribute),
    }
}

/// Extract one instance's header-only plane record from its projection.
///
/// The geometry, the modality transform attributes and the duplicate-index
/// evidence all come from the parsed headers alone, and the attribute
/// refusals are the named ones `frame_plane` produces: a missing or
/// non-finite IPP, IOP or PixelSpacing, a zero spacing on a non-singleton
/// dimension, and a missing Frame of Reference UID.
fn plane_record(metadata: &MetadataSet) -> Result<PlaneRecord, VolumeRefusal> {
    let rows = unsigned_value(metadata, Tag(0x0028, 0x0010))?;
    let columns = unsigned_value(metadata, Tag(0x0028, 0x0011))?;
    let samples = unsigned_value(metadata, Tag(0x0028, 0x0002))?;
    let photometric = photometric_of(metadata)?;
    let planar = if samples == 3 {
        Some(match unsigned_value(metadata, Tag(0x0028, 0x0006))? {
            0 => PlanarConfiguration::Interleaved,
            1 => PlanarConfiguration::Planar,
            _ => return Err(VolumeRefusal::Attribute),
        })
    } else {
        None
    };
    let bits_allocated = unsigned_value(metadata, Tag(0x0028, 0x0100))?;
    let bits_stored = unsigned_value(metadata, Tag(0x0028, 0x0101))?;
    let high_bit = unsigned_value(metadata, Tag(0x0028, 0x0102))?;
    let representation = match unsigned_value(metadata, Tag(0x0028, 0x0103))? {
        0 => PixelRepresentation::Unsigned,
        1 => PixelRepresentation::Signed,
        _ => return Err(VolumeRefusal::Attribute),
    };
    let dimensions = ImageDimensions::new(u32::from(rows), u32::from(columns))
        .map_err(|_| VolumeRefusal::Attribute)?;
    let layout = SampleLayout::new(
        u8::try_from(samples).map_err(|_| VolumeRefusal::Attribute)?,
        photometric,
        planar,
    )
    .map_err(|_| VolumeRefusal::Attribute)?;
    let bits = StoredBits::new(
        u8::try_from(bits_allocated).map_err(|_| VolumeRefusal::Attribute)?,
        u8::try_from(bits_stored).map_err(|_| VolumeRefusal::Attribute)?,
        u8::try_from(high_bit).map_err(|_| VolumeRefusal::Attribute)?,
        representation,
    )
    .map_err(|_| VolumeRefusal::Attribute)?;
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    // PS3.3 C.7.6.2.1-1: Image Position (Patient), then Image Orientation
    // (Patient) as the row cosine triplet then the column cosine triplet,
    // and PixelSpacing as Table C.7-10 words it, the spacing between
    // adjacent rows, then the spacing between adjacent columns, the order
    // `frame_plane` keeps.
    let position = fixed_decimals::<3>(
        metadata,
        Tag(0x0020, 0x0032),
        ocelli_pixel::PixelError::InvalidImagePosition,
    )?;
    let [row0, row1, row2, col0, col1, col2] = fixed_decimals::<6>(
        metadata,
        Tag(0x0020, 0x0037),
        ocelli_pixel::PixelError::InvalidImageOrientation,
    )?;
    let spacing = fixed_decimals::<2>(
        metadata,
        Tag(0x0028, 0x0030),
        ocelli_pixel::PixelError::InvalidPixelSpacing,
    )?;
    let frame_of_reference = metadata
        .get(Tag(0x0020, 0x0052))
        .and_then(|element| element.semantic_text())
        .and_then(|values| values.first().map(|value| (*value).to_string()))
        .unwrap_or_default();
    let modality_lut = if metadata.get(MODALITY_LUT_SEQUENCE).is_some() {
        ModalityLutKind::Sequence
    } else {
        ModalityLutKind::Rescale
    };
    let rescale_slope = optional_rescale(metadata, Tag(0x0028, 0x1053), 1.0)?;
    let rescale_intercept = optional_rescale(metadata, Tag(0x0028, 0x1052), 0.0)?;
    let plane = frame_plane(
        position,
        [row0, row1, row2],
        [col0, col1, col2],
        spacing,
        u32::from(rows),
        u32::from(columns),
        &frame_of_reference,
        &description,
    )
    .map_err(VolumeRefusal::Volume)?;
    Ok(PlaneRecord {
        frame_of_reference: FrameOfReferenceUid(frame_of_reference.clone()),
        plane,
        description,
        rescale_slope,
        rescale_intercept,
        modality_lut,
    })
}

/// One frame's stored containers as canonical little-endian bytes, PS3.5
/// 8.1.1 and 8.1.2. OB holds one byte per sample as stored, OW holds
/// 16-bit words the parser has already byte-swapped into host order, so
/// serializing each word little-endian gives the canonical containers the
/// unpack reader reads.
fn pixel_containers(parsed: &ParsedDicom) -> Result<Vec<u8>, VolumeRefusal> {
    let element = parsed
        .object()
        .get(PIXEL_DATA)
        .ok_or(VolumeRefusal::Attribute)?;
    match element.vr() {
        VR::OB => element
            .value()
            .to_bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|_| VolumeRefusal::Decode),
        VR::OW => {
            let words = element
                .value()
                .to_multi_int::<u16>()
                .map_err(|_| VolumeRefusal::Decode)?;
            let mut out = Vec::new();
            out.try_reserve(words.len() * 2)
                .map_err(|_| VolumeRefusal::Decode)?;
            for word in words {
                out.extend_from_slice(&word.to_le_bytes());
            }
            Ok(out)
        }
        _ => Err(VolumeRefusal::Attribute),
    }
}

/// Convert one slice's stored samples into the volume's voxel bytes.
///
/// The unpack reader masked every stored sample to Bits Stored and
/// sign-extended it, PS3.3 C.7.6.3, so each value is inside its kind's
/// range: an 8-bit unsigned description masks to 0..=255, a 16-bit one to
/// 0..=65535 or -32768..=32767. `std` has no `f32` to integer conversion
/// that refuses an out-of-range value, and that masked derivation is what
/// justifies the casts below, in `narrow`'s pattern. The float kind is
/// unreachable, because `assemble_planes` refuses any description whose
/// kind `VoxelKind` cannot name before this runs.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the unpack reader masked each stored sample to Bits Stored and sign-extended it, so the value is inside its kind's range and the cast is exact"
)]
fn voxel_bytes(kind: VoxelKind, stored: &[Stored]) -> Result<Vec<u8>, VolumeRefusal> {
    let mut out = Vec::new();
    match kind {
        VoxelKind::U8 => {
            out.try_reserve(stored.len())
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.push(sample.0 as u8);
            }
        }
        VoxelKind::I16 => {
            out.try_reserve(stored.len() * 2)
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.extend_from_slice(&(sample.0 as i16).to_le_bytes());
            }
        }
        VoxelKind::U16 => {
            out.try_reserve(stored.len() * 2)
                .map_err(|_| VolumeRefusal::Decode)?;
            for sample in stored {
                out.extend_from_slice(&(sample.0 as u16).to_le_bytes());
            }
        }
        VoxelKind::F32 => return Err(VolumeRefusal::Decode),
    }
    Ok(out)
}

/// Reserve `len` bytes in linear memory and return the write address.
/// `0` means refused and no slot was created.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_alloc))]
#[must_use]
pub fn volume_alloc(len: u32) -> u32 {
    with_worker(|worker| worker.alloc(len)).unwrap_or(0)
}

/// Lifetime ticket for the outstanding allocation. `0` when there is none.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_bulk_ticket))]
#[must_use]
pub fn volume_bulk_ticket() -> u32 {
    with_worker(|worker| worker.bulk_ticket()).unwrap_or(0)
}

/// Drop the outstanding slot when `ticket` is current. A foreign ticket
/// returns 0 and leaves the slot.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_release_bulk))]
#[must_use]
pub fn volume_release_bulk(ticket: u32) -> u32 {
    let released = with_worker(|worker| worker.release_bulk(ticket)).unwrap_or(false);
    u32::from(released)
}

/// Stage the outstanding bytes as one instance of one series key.
///
/// `kind` is 0 for raw local file bytes and 1 for a multipart WADO-RS
/// instance body, whose boundary is `boundary`. Returns 1 on success and 0
/// on a refusal, which leaves the slot in place.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_stage))]
#[must_use]
pub fn volume_stage(
    ticket: u32,
    len: u32,
    series: u32,
    instance: u32,
    kind: u32,
    boundary: &str,
) -> u32 {
    let staged = with_worker(|worker| worker.stage(ticket, len, series, instance, kind, boundary))
        .unwrap_or(false);
    u32::from(staged)
}

/// Construct the staged set of one series key and add the calling
/// viewport's hold on the residency.
///
/// Returns the residency handle, or 0 on a refusal, which lands a refused
/// event on the ring and leaves the resident state untouched.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_construct))]
#[must_use]
pub fn volume_construct(series: u32, viewport: u32) -> u32 {
    with_worker(|worker| worker.construct_or_refuse(series, viewport)).unwrap_or(0)
}

/// Release one viewport's hold on one series' residency. Returns 1 when a
/// hold was released, 0 when there was nothing to release.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_release))]
#[must_use]
pub fn volume_release(series: u32, viewport: u32) -> u32 {
    let released = with_worker(|worker| worker.release(series, viewport)).unwrap_or(false);
    u32::from(released)
}

/// Header plus pending events, already copied out of the ring. There is no
/// `ring_ptr`. A pointer would be a view over linear memory.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_drain_events))]
#[must_use]
pub fn volume_drain_events() -> Vec<u8> {
    let capacity = usize::try_from(RING_CAPACITY).unwrap_or(0);
    let mut out =
        vec![0_u8; EVENT_HEADER_BYTES.saturating_add(capacity.saturating_mul(EVENT_STRIDE))];
    let copied = with_worker(|worker| worker.drain_events(&mut out)).unwrap_or(0);
    out.truncate(copied);
    out
}

/// Copy test bytes into the outstanding allocation. Wasm writes the same
/// bytes through the address `volume_alloc` returned, which a native test
/// has no view of, so the native tests copy through this seam instead.
#[cfg(test)]
fn volume_write_bulk(ticket: u32, bytes: &[u8]) -> bool {
    with_worker(|worker| worker.write_bulk(ticket, bytes)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    use ocelli_viewport::boundary::{
        EVENT_KIND_OFFSET, EVENT_PAYLOAD_OFFSET, EVENT_RING_PENDING_OFFSET, EVENT_VIEWPORT_OFFSET,
    };

    /// The largest volume-eligible corpus series, measured on 2026-11-25
    /// with pydicom 3.0.2 stop-before-pixels over `corpus/data`, grouped by
    /// SeriesInstanceUID with the video modalities excluded. The largest is
    /// `corpus/data/real/ct_cmb_mml`, 27 instances of 340 by 340,
    /// 16-bit. The budget holds it more than forty times over.
    const CORPUS_LARGEST_SERIES_BYTES: u64 = 6_242_400;

    const FRAME_OF_REFERENCE: &str = "2.25.203";
    const CT_IMAGE_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.2";
    const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
    const RLE: &str = "1.2.840.10008.1.2.5";
    const BOUNDARY: &str = "ocelli-f203-volume";
    /// Rows 2 by Columns 3, one 8-bit sample per pixel, PS3.3 C.7.6.2.
    const PIXELS: usize = 6;

    fn reset() {
        WORKER.with(|slot| *slot.borrow_mut() = VolumeWorker::new());
    }

    fn el(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr.as_bytes());
        if ["OB", "OW", "SQ"].contains(&vr) {
            out.extend([0, 0]);
            let len = u32::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_le_bytes());
        } else {
            let len = u16::try_from(value.len()).unwrap_or_else(|_| unreachable!("tiny fixture"));
            out.extend(len.to_le_bytes());
        }
        out.extend(value);
        out
    }

    fn text(group: u16, element: u16, vr: &str, value: &str) -> Vec<u8> {
        let mut bytes = value.as_bytes().to_vec();
        if !bytes.len().is_multiple_of(2) {
            bytes.push(if vr == "UI" { 0 } else { b' ' });
        }
        el(group, element, vr, &bytes)
    }

    fn us(group: u16, element: u16, value: u16) -> Vec<u8> {
        el(group, element, "US", &value.to_le_bytes())
    }

    /// One multipart WADO-RS instance body carrying one Part 10 part,
    /// PS3.18 F.4's framing with its three part headers, in the dicomweb
    /// test helper's shape.
    fn multipart(boundary: &str, payload: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend(b"--");
        body.extend(boundary.as_bytes());
        body.extend(b"\r\nContent-Type: application/dicom\r\n");
        body.extend(b"Content-Location: /studies/1/series/1/instances/1\r\n");
        body.extend(b"Content-Length: ");
        body.extend(payload.len().to_string().as_bytes());
        body.extend(b"\r\n\r\n");
        body.extend(payload);
        body.extend(b"\r\n");
        body.extend(b"--");
        body.extend(boundary.as_bytes());
        body.extend(b"--");
        body
    }

    /// One synthetic axial slice, PS3.3 C.7.6.2.1-1 geometry: IOP
    /// `1\0\0\0\1\0`, PixelSpacing `0.8\1.6`, so the spacing between
    /// adjacent rows is 0.8 and between adjacent columns is 1.6,
    /// Table C.7-10's row-then-column order.
    struct SliceSpec {
        instance: u32,
        ipp: [f64; 3],
        pixel: Vec<u8>,
        rows: u16,
        columns: u16,
        bits_allocated: u16,
        bits_stored: u16,
        high_bit: u16,
        signed: bool,
        pixel_vr: &'static str,
        syntax: &'static str,
        encapsulated_pixel: bool,
        spacing_between_slices: Option<&'static str>,
        slope: &'static str,
        intercept: &'static str,
        number_of_frames: Option<&'static str>,
        frame_of_reference: &'static str,
        modality_lut_sequence: bool,
        drop_frame_of_reference: bool,
    }

    impl Default for SliceSpec {
        fn default() -> Self {
            Self {
                instance: 0,
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![10, 11, 12, 13, 14, 15],
                rows: 2,
                columns: 3,
                bits_allocated: 8,
                bits_stored: 8,
                high_bit: 7,
                signed: false,
                pixel_vr: "OB",
                syntax: EXPLICIT_LE,
                encapsulated_pixel: false,
                spacing_between_slices: None,
                slope: "1",
                intercept: "0",
                number_of_frames: None,
                frame_of_reference: FRAME_OF_REFERENCE,
                modality_lut_sequence: false,
                drop_frame_of_reference: false,
            }
        }
    }

    fn slice_file(spec: &SliceSpec) -> Vec<u8> {
        let ipp_text = format!("{}\\{}\\{}", spec.ipp[0], spec.ipp[1], spec.ipp[2]);
        let instance_uid = format!("2.25.203.{}", spec.instance);
        let meta = [
            el(0x0002, 0x0001, "OB", &[0, 1]),
            text(0x0002, 0x0002, "UI", CT_IMAGE_STORAGE),
            text(0x0002, 0x0003, "UI", &instance_uid),
            text(0x0002, 0x0010, "UI", spec.syntax),
            text(0x0002, 0x0012, "UI", "2.25.249099"),
        ]
        .concat();
        let mut file = vec![0_u8; 128];
        file.extend(b"DICM");
        file.extend(el(
            0x0002,
            0x0000,
            "UL",
            &u32::try_from(meta.len())
                .unwrap_or_else(|_| unreachable!("tiny fixture"))
                .to_le_bytes(),
        ));
        file.extend(meta);
        file.extend(text(0x0008, 0x0016, "UI", CT_IMAGE_STORAGE));
        file.extend(text(0x0008, 0x0018, "UI", &instance_uid));
        file.extend(text(0x0020, 0x0032, "DS", &ipp_text));
        file.extend(text(0x0020, 0x0037, "DS", "1\\0\\0\\0\\1\\0"));
        if !spec.drop_frame_of_reference {
            file.extend(text(0x0020, 0x0052, "UI", spec.frame_of_reference));
        }
        file.extend(us(0x0028, 0x0002, 1));
        file.extend(text(0x0028, 0x0004, "CS", "MONOCHROME2"));
        if let Some(frames) = spec.number_of_frames {
            // Number of Frames, PS3.3 C.7.6.6, VR IS.
            file.extend(text(0x0028, 0x0008, "IS", frames));
        }
        file.extend(us(0x0028, 0x0010, spec.rows));
        file.extend(us(0x0028, 0x0011, spec.columns));
        file.extend(text(0x0028, 0x0030, "DS", "0.8\\1.6"));
        if let Some(gap) = spec.spacing_between_slices {
            file.extend(text(0x0018, 0x0088, "DS", gap));
        }
        file.extend(us(0x0028, 0x0100, spec.bits_allocated));
        file.extend(us(0x0028, 0x0101, spec.bits_stored));
        file.extend(us(0x0028, 0x0102, spec.high_bit));
        file.extend(us(0x0028, 0x0103, u16::from(spec.signed)));
        file.extend(text(0x0028, 0x1052, "DS", spec.intercept));
        file.extend(text(0x0028, 0x1053, "DS", spec.slope));
        if spec.modality_lut_sequence {
            file.extend(el(0x0028, 0x3010, "SQ", &[]));
        }
        if spec.encapsulated_pixel {
            file.extend(encapsulated_pixel(&spec.pixel));
        } else {
            file.extend(el(0x7FE0, 0x0010, spec.pixel_vr, &spec.pixel));
        }
        file
    }

    /// Encapsulated Pixel Data, PS3.5 8.2: an OB element of undefined
    /// length, an empty Basic Offset Table item, one fragment item, and the
    /// Sequence Delimiter.
    fn encapsulated_pixel(fragment: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(0x7FE0_u16.to_le_bytes());
        out.extend(0x0010_u16.to_le_bytes());
        out.extend(b"OB");
        out.extend([0, 0]);
        out.extend(0xFFFF_FFFF_u32.to_le_bytes());
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE000_u16.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE000_u16.to_le_bytes());
        out.extend(
            u32::try_from(fragment.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(fragment);
        out.extend(0xFFFE_u16.to_le_bytes());
        out.extend(0xE0DD_u16.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out
    }

    /// Stage one instance's bytes through the exported surface, the way
    /// the page's bulk channel does: one `volume_alloc`, the bytes written
    /// at the returned address, one ticketed `volume_stage`.
    fn stage(series: u32, instance: u32, bytes: &[u8], kind: u32, boundary: &str) {
        let address = volume_alloc(u32::try_from(bytes.len()).unwrap_or(u32::MAX));
        assert_ne!(address, 0, "the allocation was refused");
        let ticket = volume_bulk_ticket();
        assert_ne!(ticket, 0, "the ticket was refused");
        assert!(volume_write_bulk(ticket, bytes), "the write was refused");
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        assert_eq!(
            volume_stage(ticket, len, series, instance, kind, boundary),
            1,
            "the stage was refused"
        );
    }

    fn stage_slice(series: u32, instance: u32, spec: &SliceSpec) {
        stage(series, instance, &slice_file(spec), 0, "");
    }

    /// One little-endian `u32` read back out of a byte run, without
    /// indexing. The workspace runs clippy with `-D warnings` and
    /// `indexing_slicing` is a warning, so a test that indexes is a test
    /// that fails the gate.
    fn le_u32(bytes: &[u8], offset: usize) -> u32 {
        bytes
            .get(offset..offset + 4)
            .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
            .map_or(0, u32::from_le_bytes)
    }

    /// `N` bytes read back out of one event's 32-byte payload.
    fn payload_bytes<const N: usize>(payload: &[u8; 32], offset: usize) -> [u8; N] {
        payload
            .get(offset..offset + N)
            .and_then(|slot| <[u8; N]>::try_from(slot).ok())
            .unwrap_or([0; N])
    }

    /// One event by index, or a zero event the assertions refuse. The
    /// test's own reads go through `get`, the workspace denying
    /// `indexing_slicing`.
    fn event(events: &[(u32, u32, [u8; 32])], index: usize) -> (u32, u32, [u8; 32]) {
        events.get(index).copied().unwrap_or((0, 0, [0; 32]))
    }

    /// The refusal code at one event's payload bytes 8..12.
    fn refusal_code(events: &[(u32, u32, [u8; 32])], index: usize) -> u32 {
        u32::from_le_bytes(payload_bytes::<4>(&event(events, index).2, 8))
    }

    /// The pending events as `(kind, viewport, payload)` triples.
    fn drained_events() -> Vec<(u32, u32, [u8; 32])> {
        let drained = volume_drain_events();
        // The copy's head field is the pending count, so the reader walks
        // a linear prefix of `pending` events after the 16-byte header.
        let pending = le_u32(&drained, EVENT_RING_PENDING_OFFSET);
        let mut events = Vec::new();
        for index in 0..usize::try_from(pending).unwrap_or(0) {
            let start = EVENT_HEADER_BYTES + index * EVENT_STRIDE;
            let kind = le_u32(&drained, start + EVENT_KIND_OFFSET);
            let viewport = le_u32(&drained, start + EVENT_VIEWPORT_OFFSET);
            let payload: [u8; 32] = drained
                .get(start + EVENT_PAYLOAD_OFFSET..start + EVENT_PAYLOAD_OFFSET + 32)
                .and_then(|slot| <[u8; 32]>::try_from(slot).ok())
                .unwrap_or([0; 32]);
            events.push((kind, viewport, payload));
        }
        events
    }

    /// One residency's id and holds by series key, or empty evidence the
    /// assertions refuse. The reads go through `iter().find()`, the
    /// workspace denying `indexing_slicing`.
    fn residency_holds(series: u32) -> (u64, Vec<u32>) {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .map(|residency| (residency.id, residency.holds.clone()))
        })
        .unwrap_or(None)
        .unwrap_or((0, Vec::new()))
    }

    /// One residency's volume geometry by series key, or zero evidence the
    /// assertions refuse.
    fn residency_geometry(series: u32) -> ([u32; 3], [f64; 3], [f64; 3]) {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .map(|residency| {
                    (
                        residency.volume.dims,
                        residency.volume.spacing,
                        [
                            residency.volume.origin.x,
                            residency.volume.origin.y,
                            residency.volume.origin.z,
                        ],
                    )
                })
        })
        .unwrap_or(None)
        .unwrap_or(([0; 3], [0.0; 3], [0.0; 3]))
    }

    /// One residency's slice bytes by series key and sorted slice index, or
    /// None the assertions refuse. The reads go through `iter().find()`,
    /// the workspace denying `indexing_slicing`.
    fn residency_slice(series: u32, index: usize) -> Option<Vec<u8>> {
        with_worker(|worker| {
            worker
                .residencies
                .iter()
                .find(|residency| residency.series == series)
                .and_then(|residency| {
                    let index = u32::try_from(index).ok()?;
                    residency
                        .volume
                        .data
                        .slice(index)
                        .map(|slice| slice.to_vec())
                })
        })
        .unwrap_or(None)
    }

    /// One series' staged instance count, or None when nothing is staged.
    /// The reads go through `iter().find()`, the workspace denying
    /// `indexing_slicing`.
    fn staged_count(series: u32) -> Option<usize> {
        with_worker(|worker| {
            worker
                .staged
                .iter()
                .find(|set| set.series == series)
                .map(|set| set.instances.len())
        })
        .unwrap_or(None)
    }

    #[test]
    fn the_residency_budget_is_pinned_and_holds_the_largest_corpus_series() {
        // The plan's residency ruling: the value is chosen by the
        // implementer from the largest corpus series the worker must hold,
        // recorded with its reason beside the constant and pinned by a
        // test. 256 MiB against the measured 6,242,400 bytes. The pins are
        // const, so they hold at compile time and the test names them.
        const BUDGET_IS_256_MIB: () = assert!(VOLUME_RESIDENCY_BYTES == 268_435_456);
        const BUDGET_HOLDS_THE_CORPUS_SERIES: () =
            assert!(VOLUME_RESIDENCY_BYTES > CORPUS_LARGEST_SERIES_BYTES);
        let () = BUDGET_IS_256_MIB;
        let () = BUDGET_HOLDS_THE_CORPUS_SERIES;
    }

    #[test]
    fn staging_takes_a_ticketed_slot_and_a_foreign_ticket_is_refused() {
        reset();
        let bytes = [10_u8, 11, 12, 13, 14, 15];
        let address = volume_alloc(u32::try_from(bytes.len()).unwrap_or(0));
        assert_ne!(address, 0);
        let ticket = volume_bulk_ticket();
        assert_ne!(ticket, 0);
        assert!(volume_write_bulk(ticket, &bytes));

        // A second allocation while one is outstanding is refused and
        // keeps the first, in the session's shape.
        assert_eq!(volume_alloc(6), 0);

        // A foreign ticket is refused by 0 and leaves the slot, the
        // session's release_bulk rule. Ticket 0 is never current.
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        assert_eq!(volume_stage(ticket.wrapping_add(1), len, 9, 0, 0, ""), 0);
        assert_eq!(volume_stage(0, len, 9, 0, 0, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // A length that is not the allocated one is refused.
        assert_eq!(volume_stage(ticket, 5, 9, 0, 0, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // A kind that is neither 0 nor 1 is refused, and a multipart body
        // without its boundary is refused.
        assert_eq!(volume_stage(ticket, 6, 9, 0, 2, ""), 0);
        assert_eq!(volume_stage(ticket, 6, 9, 0, 1, ""), 0);
        assert_eq!(volume_bulk_ticket(), ticket);

        // The current ticket stages the bytes and consumes the slot.
        assert_eq!(volume_stage(ticket, 6, 9, 0, 0, ""), 1);
        assert_eq!(volume_bulk_ticket(), 0);

        // The consumed slot frees the next allocation.
        assert_ne!(volume_alloc(1), 0);
        assert_ne!(volume_bulk_ticket(), 0);
        assert_eq!(volume_release_bulk(0), 0);
    }

    #[test]
    fn construct_refuses_an_empty_staged_set_by_name() {
        reset();
        assert_eq!(volume_construct(42, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, 3, "the refused kind");
        assert_eq!(event(&events, 0).1, 1, "the asking viewport");
        assert_eq!(refusal_code(&events, 0), 2, "NotStaged");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn restaging_an_index_replaces_its_slot() {
        // The plan's ownership row: a later stage of the same index
        // replaces the slot, the legitimate-replacement rule of decode's
        // stage, so the constructed volume holds the second bytes. A
        // refusal that kept both copies would answer RepeatedIndex, and a
        // replacement that kept the first bytes would fail the assertion.
        reset();
        stage_slice(
            3,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                ..SliceSpec::default()
            },
        );
        stage_slice(
            3,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: vec![20, 21, 22, 23, 24, 25],
                ..SliceSpec::default()
            },
        );
        // The second stage of index 0 replaces the first: same geometry,
        // different bytes.
        stage_slice(
            3,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![50, 51, 52, 53, 54, 55],
                ..SliceSpec::default()
            },
        );
        assert_ne!(volume_construct(3, 1), 0);
        // Sorted position 0 is the z = 0 slice, arrival index 0, the
        // replaced slot.
        assert_eq!(
            residency_slice(3, 0),
            Some(vec![50, 51, 52, 53, 54, 55]),
            "the replaced bytes"
        );
    }

    #[test]
    fn staged_slots_drop_after_each_successful_construct() {
        // The plan's ownership row: the series' staged slots drop after its
        // successful construct, so the evicted cell that re-stages and
        // re-constructs, the retry after a transient refusal and the
        // re-entry after the last release can all stage the same indices
        // again. A construct that kept the set would answer RepeatedIndex
        // on the second pass, and a refusal must keep the set for that
        // retry.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None, "the staged set dropped");
        // Release the only hold, re-stage the same indices, construct
        // again.
        assert_eq!(volume_release(16, 1), 1);
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None);
        // A construct that adopts the still-resident residency is a
        // successful construct of the series too, so staging before it
        // drops the staged slots at the adopt as well.
        for instance in 0..2_u32 {
            stage_slice(
                16,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(staged_count(16), Some(2));
        assert_ne!(volume_construct(16, 1), 0);
        assert_eq!(staged_count(16), None);
    }

    #[test]
    fn a_single_slice_refuses_too_few_slices() {
        reset();
        stage_slice(
            4,
            0,
            &SliceSpec {
                ipp: [0.0, 0.0, 0.0],
                ..SliceSpec::default()
            },
        );
        assert_eq!(volume_construct(4, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 8, "TooFewSlices");
    }

    #[test]
    fn two_instances_of_one_file_refuse_duplicate_position() {
        // Two staged instances of one file's bytes hold two slices at one
        // position, and `Volume::assemble_planes` refuses DuplicatePosition
        // at the 1e-9 mm bound.
        reset();
        let file = slice_file(&SliceSpec {
            ipp: [0.0, 0.0, 0.0],
            ..SliceSpec::default()
        });
        stage(5, 0, &file, 0, "");
        stage(5, 1, &file, 0, "");
        assert_eq!(volume_construct(5, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 9, "DuplicatePosition");
    }

    #[test]
    fn a_sheared_stack_refuses_sheared_volume() {
        // A lateral step of 0.5 mm per slice is millimetres of shear, far
        // above the crate's 1e-6 mm bound, so the inter-slice vector is not
        // parallel to the slice normal.
        reset();
        for instance in 0_u32..3 {
            stage_slice(
                6,
                instance,
                &SliceSpec {
                    ipp: [0.5 * f64::from(instance), 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(6, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 11, "ShearedVolume");
    }

    #[test]
    fn a_modality_lut_sequence_refuses_by_name() {
        // PS3.3 C.11.1.1: a Modality LUT Sequence table would floor a
        // fractional sample onto a table step, so the series refuses before
        // construction.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                7,
                instance,
                &SliceSpec {
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    modality_lut_sequence: instance == 1,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(7, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 21, "ModalityLutSequence");
    }

    #[test]
    fn a_modality_disagreement_refuses_by_name() {
        // Slice 1 carries Rescale Slope 2 while slices 0 and 2 carry 1, so
        // no one modality transform exists for the series.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                8,
                instance,
                &SliceSpec {
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    slope: if instance == 1 { "2" } else { "1" },
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(8, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 20, "ModalityDisagreement");
    }

    #[test]
    fn signed_sixteen_bit_samples_convert_with_their_stored_sign() {
        // PS3.3 C.7.6.3.1: Pixel Data is interpreted through Bits
        // Allocated, Bits Stored, High Bit and Pixel Representation. With
        // Bits Stored 16 and High Bit 15 every bit is a stored bit, so
        // each little-endian word is its own two's-complement signed
        // value. The stored slice-0 values, hand-computed:
        //   -1000  = 0xFC18 -> bytes 24, 252
        //   1000   = 0x03E8 -> bytes 232, 3
        //   -1     = 0xFFFF -> bytes 255, 255
        //   0      = 0x0000 -> bytes 0, 0
        //   32767  = 0x7FFF -> bytes 255, 127
        //   -32768 = 0x8000 -> bytes 0, 128
        // The OW containers carry those same little-endian words, and the
        // volume's I16 bytes are the same values re-emitted. A conversion
        // that clamped negatives to zero would turn 24, 252 into 0, 0 and
        // this test would see it.
        reset();
        let pixels: Vec<u8> = [24_u8, 252, 232, 3, 255, 255, 0, 0, 255, 127, 0, 128].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                17,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    signed: true,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(17, 1), 0);
        assert_eq!(
            residency_slice(17, 0),
            Some(vec![24, 252, 232, 3, 255, 255, 0, 0, 255, 127, 0, 128]),
            "the signed bytes as stored"
        );
    }

    #[test]
    fn signed_twelve_bit_samples_sign_extend_from_bit_eleven() {
        // PS3.3 C.7.6.3.1: with Bits Stored 12 and High Bit 11 the stored
        // value is the twelve bits ending at High Bit, so a signed sample
        // with bit 11 set is negative and the bits above 11 are not part
        // of the value. The stored slice-0 words, hand-computed with the
        // mask to 12 bits and the sign extension from bit 11:
        //   0x0FFF  twelve set bits, bit 11 set  -> -1    -> 255, 255
        //   0x0800  only bit 11 set              -> -2048 -> 0, 248
        //   0xF7FF  garbage 0xF000 above bit 11, masked to 0x07FF
        //                                         -> 2047  -> 255, 7
        //   0x0001  bit 11 clear                 -> 1     -> 1, 0
        //   0x1000  garbage bit 12, masked to 0x0000
        //                                         -> 0     -> 0, 0
        //   0x07FF  bit 11 clear                 -> 2047  -> 255, 7
        // A conversion that read the whole word, or that shifted the sign
        // from bit 15, would answer 4095, -2048, -2049, 1, 4096, 2047 and
        // this test would see it.
        reset();
        let pixels: Vec<u8> = [255_u8, 15, 0, 8, 255, 247, 1, 0, 0, 16, 255, 7].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                18,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 12,
                    high_bit: 11,
                    signed: true,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(18, 1), 0);
        assert_eq!(
            residency_slice(18, 0),
            Some(vec![255, 255, 0, 248, 255, 7, 1, 0, 0, 0, 255, 7]),
            "masked to 12 bits, sign-extended from bit 11"
        );
    }

    #[test]
    fn unsigned_sixteen_bit_samples_above_32767_keep_their_stored_value() {
        // PS3.3 C.7.6.3.1: Pixel Representation 0 is unsigned, so a sample
        // above 32767 is its own large value and never a negative
        // two's-complement one. The stored slice-0 values, hand-computed:
        //   40000 = 0x9C40 -> bytes 64, 156
        //   65535 = 0xFFFF -> bytes 255, 255
        //   0     = 0x0000 -> bytes 0, 0
        //   1     = 0x0001 -> bytes 1, 0
        //   32768 = 0x8000 -> bytes 0, 128
        //   1000  = 0x03E8 -> bytes 232, 3
        // A conversion that shifted the unsigned range down by 32768 would
        // turn 64, 156 into 0, 28 and this test would see it.
        reset();
        let pixels: Vec<u8> = [64_u8, 156, 255, 255, 0, 0, 1, 0, 0, 128, 232, 3].to_vec();
        for instance in 0..2_u32 {
            stage_slice(
                19,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: pixels.clone(),
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    signed: false,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(19, 1), 0);
        assert_eq!(
            residency_slice(19, 0),
            Some(vec![64, 156, 255, 255, 0, 0, 1, 0, 0, 128, 232, 3]),
            "the unsigned bytes as stored"
        );
    }

    #[test]
    fn the_volume_holds_stored_values_and_not_the_rescaled_ones() {
        // AC7, PS3.3 C.11.1. The volume holds stored values and the worker
        // applies no modality transform: C2b's LutChain applies the series
        // transform once at draw time, so an application here would be the
        // double application AC7 names. Rescale Slope 2 and Intercept
        // -1024 turn the stored 10 into 2 * 10 - 1024 = -1004, so bytes
        // converted from rescaled values would not be 10, 11, 12, 13, 14,
        // 15 and this test would see it.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                20,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    slope: "2",
                    intercept: "-1024",
                    ..SliceSpec::default()
                },
            );
        }
        assert_ne!(volume_construct(20, 1), 0);
        assert_eq!(
            residency_slice(20, 0),
            Some(vec![10, 11, 12, 13, 14, 15]),
            "the stored bytes, not the rescaled ones"
        );
    }

    #[test]
    fn a_multiframe_source_refuses_by_name() {
        // PS3.3 C.7.6.6: NumberOfFrames above one is an enhanced multiframe
        // source, refused by name in this story.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                21,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    number_of_frames: Some("2"),
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(21, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 4, "Multiframe");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn a_missing_frame_of_reference_refuses_by_name() {
        // PS3.3 C.7.6.2.1-1: a slice without its Frame of Reference UID
        // cannot be grouped into a patient-space volume, so the construct
        // refuses by name.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                22,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    drop_frame_of_reference: true,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(22, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 24, "MissingFrameOfReference");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn two_frame_of_reference_uids_refuse_not_one_volume() {
        // PS3.3 C.7.6.2.1-1: two slices under two Frame of Reference UIDs
        // are two volumes' evidence, so the grouping refuses by name
        // instead of assembling one volume out of both.
        reset();
        stage_slice(
            23,
            0,
            &SliceSpec {
                instance: 0,
                ipp: [0.0, 0.0, 0.0],
                frame_of_reference: "2.25.203",
                ..SliceSpec::default()
            },
        );
        stage_slice(
            23,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                frame_of_reference: "2.25.777",
                ..SliceSpec::default()
            },
        );
        assert_eq!(volume_construct(23, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 14, "NotOneVolume");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn a_series_over_the_residency_budget_refuses_from_the_headers_before_any_decode() {
        // Three 8192 by 8192 unsigned 16-bit slices need 8192 * 8192 * 2
        // bytes * 3 slices = 402,653,184 bytes, over the 268,435,456 byte
        // budget and under twice it, so the fixture pins the constant
        // itself and not merely any larger budget. The staged Pixel Data
        // is 2 bytes, so a construct that reached decode would answer
        // SliceSizeMismatch, code 19, and this test would see it: the
        // refusal must come from the header-computed size alone.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                9,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![0, 1],
                    rows: 8192,
                    columns: 8192,
                    bits_allocated: 16,
                    bits_stored: 16,
                    high_bit: 15,
                    pixel_vr: "OW",
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(9, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 22, "ResidencyExceeded");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn slice_spacing_comes_from_projected_ipps_and_not_spacing_between_slices() {
        // AC3. Three axial slices with IPP gaps of 10.0 and a
        // SpacingBetweenSlices element of 5.0 in the bytes. PS3.3
        // C.7.6.2.1.1: spacing between slices comes from the projected
        // Image Position (Patient) values, and reading (0018,0088) would
        // produce 5.0. PixelSpacing `0.8\1.6` is row millimetres 0.8 then
        // column millimetres 1.6, PS3.3 Table C.7-10, so the volume
        // spacing is between columns 1.6, between rows 0.8, between
        // slices 10.0, and the dimensions are columns 3, rows 2, slices 3.
        reset();
        for instance in 0..3_u32 {
            stage_slice(
                10,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    spacing_between_slices: Some("5"),
                    ..SliceSpec::default()
                },
            );
        }
        let handle = volume_construct(10, 1);
        assert_ne!(handle, 0);
        let (id, holds) = residency_holds(10);
        assert_eq!(u32::try_from(id).unwrap_or(0), handle);
        assert_eq!(holds, vec![1]);
        let (dims, spacing, origin) = residency_geometry(10);
        assert_eq!(dims, [3, 2, 3]);
        // Hand-computed from PS3.3 Table C.7-10 and the projected IPP gaps,
        // compared within 1e-12 as the crate's own construct test does.
        assert!(
            spacing
                .iter()
                .zip([1.6, 0.8, 10.0])
                .all(|(held, want)| (held - want).abs() < 1e-12)
        );
        assert_eq!((origin[0], origin[1], origin[2]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_reversed_arrival_still_places_slice_zero_first() {
        // AC4. The files arrive in order slice 2, 1, 0. The assembled
        // volume has origin (0, 0, 0) and sorted position 0 holds slice
        // 0's values, `order[0]` being arrival index 2.
        reset();
        let pixels: [u8; PIXELS] = [30, 31, 32, 33, 34, 35];
        stage_slice(
            11,
            0,
            &SliceSpec {
                instance: 0,
                ipp: [0.0, 0.0, 20.0],
                pixel: pixels.to_vec(),
                ..SliceSpec::default()
            },
        );
        stage_slice(
            11,
            1,
            &SliceSpec {
                instance: 1,
                ipp: [0.0, 0.0, 10.0],
                pixel: vec![20, 21, 22, 23, 24, 25],
                ..SliceSpec::default()
            },
        );
        stage_slice(
            11,
            2,
            &SliceSpec {
                instance: 2,
                ipp: [0.0, 0.0, 0.0],
                pixel: vec![10, 11, 12, 13, 14, 15],
                ..SliceSpec::default()
            },
        );
        let handle = volume_construct(11, 1);
        assert_ne!(handle, 0);
        let (_, _, origin) = residency_geometry(11);
        assert_eq!((origin[0], origin[1], origin[2]), (0.0, 0.0, 0.0));
        let (order, slice_zero) = with_worker(|worker| {
            worker.residencies.first().map(|residency| {
                (
                    residency.volume.order.clone(),
                    residency.volume.data.slice(0).map(|slice| slice.to_vec()),
                )
            })
        })
        .unwrap_or(None)
        .unwrap_or((Vec::new(), None));
        assert_eq!(order, vec![2, 1, 0]);
        assert_eq!(slice_zero, Some(vec![10, 11, 12, 13, 14, 15]));
    }

    #[test]
    fn a_multipart_body_stages_through_its_boundary() {
        // The remote route's framing: one multipart WADO-RS instance body
        // staged as kind 1 with its boundary parses at construct the way
        // the raw kind does.
        reset();
        stage(
            12,
            0,
            &multipart(
                BOUNDARY,
                &slice_file(&SliceSpec {
                    ipp: [0.0, 0.0, 0.0],
                    ..SliceSpec::default()
                }),
            ),
            1,
            BOUNDARY,
        );
        stage(
            12,
            1,
            &multipart(
                BOUNDARY,
                &slice_file(&SliceSpec {
                    instance: 1,
                    ipp: [0.0, 0.0, 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                }),
            ),
            1,
            BOUNDARY,
        );
        assert_ne!(volume_construct(12, 1), 0);
        assert!(drained_events().is_empty());
    }

    #[test]
    fn an_encapsulated_pixel_data_refuses_by_name() {
        // The decode reads native Pixel Data only in this slice, so an
        // encapsulated Pixel Data, PS3.5 8.2, refuses by name during the
        // header pass instead of decoding or drawing a wrong value.
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                15,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    syntax: RLE,
                    encapsulated_pixel: true,
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(15, 1), 0);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(refusal_code(&events, 0), 6, "Encapsulated");
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
    }

    #[test]
    fn a_residency_reference_counts_viewports_and_frees_on_the_last_release() {
        reset();
        for instance in 0..2_u32 {
            stage_slice(
                13,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        // The first construct builds and holds for viewport 1.
        let first = volume_construct(13, 1);
        assert_ne!(first, 0);
        // A construct from a second viewport adopts the same residency and
        // adds its hold.
        assert_eq!(volume_construct(13, 2), first);
        assert_eq!(residency_holds(13), (u64::from(first), vec![1, 2]));
        // A second construct from the same viewport does not count twice.
        assert_eq!(volume_construct(13, 1), first);
        assert_eq!(residency_holds(13).1, vec![1, 2]);

        // Releasing a holding viewport leaves the residency for the other,
        // and the release still lands its released event: kind 7 is a
        // per-viewport hold release, the plan's released-per-viewport
        // ruling, never a statement that the volume is gone.
        assert_eq!(volume_release(13, 1), 1);
        assert_eq!(residency_holds(13).1, vec![2]);
        let events = drained_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event(&events, 0).0, 7, "the released kind");
        assert_eq!(event(&events, 0).1, 1, "the releasing viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            u64::from(first).to_le_bytes(),
            "the still-resident residency id"
        );
        // The residency survives the non-last release.
        assert_ne!(residency_holds(13).0, 0);
        // Releasing a viewport that holds nothing changes nothing.
        assert_eq!(volume_release(13, 1), 0);
        // The last hold frees the volume.
        assert_eq!(volume_release(13, 2), 1);
        assert!(with_worker(|worker| worker.residencies.is_empty()).unwrap_or(false));
        // Nothing is left to release.
        assert_eq!(volume_release(13, 2), 0);
    }

    #[test]
    fn ring_events_carry_the_residency_id_payload() {
        // The ring payload is the volume worker's own 32-byte layout: the
        // residency id is a u64 at bytes 0..8 on every kind, and the
        // refused kind 3 adds the refusal code as a u32 at bytes 8..12.
        reset();
        // One refusal with no residency: id bytes all zero, code NotStaged.
        assert_eq!(volume_construct(14, 3), 0);
        // One construct and one release with residency id 1.
        for instance in 0..2_u32 {
            stage_slice(
                14,
                instance,
                &SliceSpec {
                    instance,
                    ipp: [0.0, 0.0, f64::from(instance) * 10.0],
                    pixel: vec![20, 21, 22, 23, 24, 25],
                    ..SliceSpec::default()
                },
            );
        }
        assert_eq!(volume_construct(14, 3), 1);
        assert_eq!(volume_release(14, 3), 1);
        let events = drained_events();
        assert_eq!(events.len(), 2);
        assert_eq!(event(&events, 0).0, 3, "the refused kind");
        assert_eq!(event(&events, 0).1, 3, "the asking viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 0).2, 0),
            [0_u8; 8],
            "no residency exists"
        );
        assert_eq!(refusal_code(&events, 0), 2, "NotStaged");
        assert_eq!(
            payload_bytes::<20>(&event(&events, 0).2, 12),
            [0_u8; 20],
            "the rest stays zero"
        );
        assert_eq!(event(&events, 1).0, 7, "the released kind");
        assert_eq!(event(&events, 1).1, 3, "the releasing viewport");
        assert_eq!(
            payload_bytes::<8>(&event(&events, 1).2, 0),
            1_u64.to_le_bytes(),
            "the residency id"
        );
        assert_eq!(
            payload_bytes::<24>(&event(&events, 1).2, 8),
            [0_u8; 24],
            "the rest stays zero"
        );
    }

    #[test]
    fn volume_write_bulk_refuses_a_foreign_ticket_and_a_wrong_length() {
        reset();
        assert_ne!(volume_alloc(6), 0);
        let ticket = volume_bulk_ticket();
        assert!(!volume_write_bulk(ticket.wrapping_add(1), &[0; 6]));
        assert!(!volume_write_bulk(ticket, &[0; 5]));
        assert!(volume_write_bulk(ticket, &[1, 2, 3, 4, 5, 6]));
        // The staged bytes are the written ones, read back through the
        // slot the construct will parse.
        let staged = with_worker(|worker| worker.bulk.as_ref().map(|bulk| bulk.bytes.clone()))
            .unwrap_or(None)
            .unwrap_or_default();
        assert_eq!(staged, vec![1, 2, 3, 4, 5, 6]);
    }
}
