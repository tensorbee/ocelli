//! Held native segmentation candidates for acquired-image previews.
//!
//! POST /overlay/acquired uses X-Ocelli-Page. A select request sends
//! "select <revision> <SEG FileId> <fill|outline|both>" followed by one
//! "<source FileId> <zero-based frame>" per line. "clear <revision>"
//! releases that page's active selection. The reply's decimal revision
//! string goes in X-Ocelli-Acquired-Seg for a held source-size /preview.

mod plane;
mod rt_contour;
mod surface;

use std::mem::size_of;
use std::num::NonZeroU32;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use dicom_core::{Tag, VR};
use dicom_object::DefaultDicomObject;
use ocelli_dicom::{
    BinarySeg, BinarySegError, BinarySegRegistrationError, BinarySegSourceFrame, FrameGeometry,
    NormalizedOverlay, OverlayPart10, OverlayPart10Error, ParseError, RtStructureSet,
    RtStructureSetError, SurfaceSegError, SurfaceSegmentation, is_valid_uid,
    resolve_binary_seg_sources,
};

use crate::held::{FileId, InflightCharge, MetadataReader, PageToken, Viewer};
use ocelli_pixel::{MaskDisplay, cie_lab_to_linear_srgb};
use ocelli_seg::{
    LabelColourLut, LabelStyle, RegisteredLabelPlane, Rgba8, compose_registered_labels,
    present_labelmap,
};

/// The logical size limit for the native segmentation owner. Parser and
/// allocator residency require separate evidence at the viewer boundary.
pub(crate) const OVERLAY_RESIDENCY_MAX: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct AcquiredSegFrame {
    pub file: FileId,
    pub frame: u32,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub(crate) enum NativeSegError {
    #[error("a posted overlay or source no longer exists")]
    Gone,
    #[error("the native overlay selection changed during staging")]
    Stale,
    #[error("the source frame list is empty or repeats a frame")]
    Sources,
    #[error("an overlay source does not have a usable image identity or plane")]
    SourceIdentity,
    #[error("the held overlay or image Part 10 object could not be read")]
    Part10,
    #[error("the overlay exceeds the native overlay workspace allowance")]
    Budget,
    #[error("the overlay workspace could not be reserved")]
    Allocation,
    #[error("the native overlay request is not usable")]
    Request,
    #[error("another page owns the acquired overlay")]
    Owner,
    #[error("the acquired preview does not match the selected source extent")]
    Target,
    #[error("a displayed segment has no recommended colour")]
    Colour,
    #[error("the surface cannot be drawn as an acquired outline")]
    Surface,
    #[error("the RT contour cannot be drawn on the acquired plane")]
    Contour,
    #[error("the acquired mask could not be composed")]
    Composition,
    #[error("{0}")]
    Import(#[from] BinarySegError),
    #[error("{0}")]
    Registration(#[from] BinarySegRegistrationError),
}

/// Validated source-frame evidence copied from immutable posted Part 10 bytes.
struct SourceFrame {
    selection: AcquiredSegFrame,
    stack_index: usize,
    sop_class: String,
    sop_instance: String,
    reference_system: String,
    frame_number: NonZeroU32,
    geometry: FrameGeometry,
}

impl SourceFrame {
    fn registration_source(&self) -> BinarySegSourceFrame<'_> {
        BinarySegSourceFrame {
            sop_class_uid: &self.sop_class,
            sop_instance_uid: &self.sop_instance,
            frame_number: self.frame_number,
            frame_of_reference_uid: &self.reference_system,
            plane: self.geometry.plane(),
        }
    }
}

/// Data staged for one acquired consumer and one source generation.
pub(crate) struct AcquiredSegCandidate {
    overlay: FileId,
    page: Option<PageToken>,
    owner_generation: u64,
    based_on_revision: u64,
    representation: AcquiredRepresentation,
    sources: Vec<SourceFrame>,
    retained_bytes: usize,
}

enum AcquiredRepresentation {
    Binary {
        segmentation: BinarySeg,
        registered: Vec<usize>,
        lut: Option<LabelColourLut>,
    },
    Surface(SurfaceSegmentation),
    RtContours(RtStructureSet),
}

impl AcquiredSegCandidate {
    /// Geometry and SEG planes for the exact held source frame.
    pub(crate) fn frame_geometry_and_masks(
        &self,
        source: AcquiredSegFrame,
    ) -> Option<(
        FrameGeometry,
        impl Iterator<Item = &ocelli_dicom::BinarySegFrame>,
    )> {
        let AcquiredRepresentation::Binary {
            segmentation,
            registered,
            ..
        } = &self.representation
        else {
            return None;
        };
        let (source_index, evidence) = self
            .sources
            .iter()
            .enumerate()
            .find(|(_, frame)| frame.selection == source)?;
        let masks = registered
            .iter()
            .zip(&segmentation.frames)
            .filter_map(move |(&index, frame)| (index == source_index).then_some(frame));
        Some((evidence.geometry, masks))
    }

    fn posted_ids(&self) -> impl Iterator<Item = (FileId, Option<u32>)> + '_ {
        std::iter::once((self.overlay, None)).chain(
            self.sources
                .iter()
                .map(|source| (source.selection.file, Some(source.selection.frame))),
        )
    }
}

#[derive(Default)]
pub(crate) struct AcquiredSegState {
    current: Option<AcquiredSegCandidate>,
    revision: u64,
}

impl AcquiredSegState {
    /// Replace after a bounded stage and a liveness check. Exclusive access
    /// prevents a second candidate staging against the same live allowance.
    #[cfg(test)]
    fn replace(
        &mut self,
        viewer: &Viewer,
        owner_generation: u64,
        overlay: FileId,
        sources: &[AcquiredSegFrame],
    ) -> Result<(), NativeSegError> {
        let candidate = self.stage(
            viewer,
            owner_generation,
            overlay,
            sources,
            None,
            OVERLAY_RESIDENCY_MAX,
        )?;
        self.commit(viewer, owner_generation, candidate)
    }

    /// Only the selected live generation may use the committed overlay.
    /// A viewer publication must also check that selection when it settles.
    pub(crate) fn current(
        &mut self,
        viewer: &Viewer,
        owner_generation: u64,
    ) -> Option<&AcquiredSegCandidate> {
        let current = self.current.as_ref()?;
        if current.owner_generation != owner_generation {
            return None;
        }
        if !viewer.with_posted_seg_files(current.page, |is_live| current.posted_ids().all(is_live))
        {
            self.clear();
        }
        self.current.as_ref()
    }

    pub(crate) fn clear(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.current = None;
    }

    /// Stage from the complete acquired source stack. No error replaces the
    /// accepted selection. A later commit rechecks the held files under lock.
    fn stage(
        &self,
        viewer: &Viewer,
        owner_generation: u64,
        overlay: FileId,
        sources: &[AcquiredSegFrame],
        page: Option<PageToken>,
        allowance: usize,
    ) -> Result<AcquiredSegCandidate, NativeSegError> {
        if sources.is_empty() {
            return Err(NativeSegError::Sources);
        }
        let mut space = Budget(allowance);
        if let Some(current) = &self.current {
            if owner_generation < current.owner_generation {
                return Err(NativeSegError::Stale);
            }
            space.take(current.retained_bytes)?;
        }
        let initial = space.0;
        space.take(size_of::<AcquiredSegCandidate>())?;
        let source_frames = load_sources(viewer, sources, &mut space)?;
        let representation = match load_overlay(viewer, overlay, space.0)? {
            NormalizedOverlay::Binary(segmentation) => {
                charge_segmentation(&segmentation, &mut space)?;
                let mut descriptors = space.vec(source_frames.len())?;
                descriptors.extend(source_frames.iter().map(SourceFrame::registration_source));
                let registered = resolve_binary_seg_sources(&segmentation, &descriptors, space.0)?;
                space.items::<usize>(registered.capacity())?;
                space.release_items::<BinarySegSourceFrame<'_>>(descriptors.capacity())?;
                AcquiredRepresentation::Binary {
                    segmentation,
                    registered,
                    lut: None,
                }
            }
            NormalizedOverlay::Surface(surface) => {
                if source_frames.iter().any(|source| {
                    surface.frame_of_reference_uid.as_deref()
                        != Some(source.reference_system.as_str())
                }) {
                    return Err(NativeSegError::SourceIdentity);
                }
                space.take(surface.retained_bytes())?;
                AcquiredRepresentation::Surface(surface)
            }
            NormalizedOverlay::RtStructureSet(structure) => {
                if !source_frames.iter().any(|source| {
                    structure.rois.iter().any(|roi| {
                        roi.frame_of_reference_uid == source.reference_system
                            && !roi.contours.is_empty()
                    })
                }) {
                    return Err(NativeSegError::SourceIdentity);
                }
                space.take(structure.retained_bytes())?;
                AcquiredRepresentation::RtContours(structure)
            }
        };
        Ok(AcquiredSegCandidate {
            overlay,
            page,
            owner_generation,
            based_on_revision: self.revision,
            representation,
            sources: source_frames,
            retained_bytes: initial - space.0,
        })
    }

    /// Commit only under the consumer's current generation and current
    /// posted identities. The old candidate drops outside the cache lock.
    fn commit(
        &mut self,
        viewer: &Viewer,
        owner_generation: u64,
        candidate: AcquiredSegCandidate,
    ) -> Result<(), NativeSegError> {
        if owner_generation != candidate.owner_generation
            || self.revision != candidate.based_on_revision
        {
            return Err(NativeSegError::Stale);
        }
        let revision = self.revision.checked_add(1).ok_or(NativeSegError::Stale)?;
        let old = viewer.with_posted_seg_files(candidate.page, |is_live| {
            if !candidate.posted_ids().all(is_live) {
                return Err(NativeSegError::Gone);
            }
            Ok(self.current.replace(candidate))
        })?;
        self.revision = revision;
        drop(old);
        Ok(())
    }
}

fn load_sources(
    viewer: &Viewer,
    sources: &[AcquiredSegFrame],
    space: &mut Budget,
) -> Result<Vec<SourceFrame>, NativeSegError> {
    let mut ordered = space.vec(sources.len())?;
    ordered.extend(sources.iter().copied().enumerate());
    ordered.sort_unstable_by_key(|&(_, source)| source);
    if ordered
        .windows(2)
        .any(|pair| matches!(pair, [(_, left), (_, right)] if left == right))
    {
        return Err(NativeSegError::Sources);
    }

    let mut frames = space.vec(sources.len())?;
    for group in ordered.chunk_by(|(_, first), (_, next)| first.file == next.file) {
        let Some((_, first)) = group.first() else {
            continue;
        };
        let Some((reader, _charge)) = viewer
            .charged_metadata_reader(first.file)
            .map_err(|_| NativeSegError::Budget)?
        else {
            for &(stack_index, selection) in group {
                let held = viewer
                    .held_seg_frame(selection.file, selection.frame)
                    .ok_or(NativeSegError::Gone)?;
                let held = held
                    .seg_source
                    .as_ref()
                    .ok_or(NativeSegError::SourceIdentity)?;
                frames.push(SourceFrame {
                    selection,
                    stack_index,
                    sop_class: space.string(&held.sop_class)?,
                    sop_instance: space.string(&held.sop_instance)?,
                    reference_system: space.string(&held.reference_system)?,
                    frame_number: frame_number(selection.frame)?,
                    geometry: held.geometry,
                });
            }
            continue;
        };
        let MetadataReader::Posted(bytes) = reader else {
            return Err(NativeSegError::SourceIdentity);
        };
        let mut working = Budget(space.0);
        working.take(bytes.capacity())?;
        let source = OverlayPart10::new(&bytes).map_err(parse_error)?;
        let retained = source
            .with_source(working.0, |mut source, available| {
                let [sop_class, sop_instance, reference_system] = source.identity();
                let mut remaining = Budget(available);
                for &(stack_index, selection) in group {
                    let frame_number = frame_number(selection.frame)?;
                    let frame = usize::try_from(selection.frame)
                        .map_err(|_| NativeSegError::SourceIdentity)?;
                    let geometry = source
                        .geometry(frame)
                        .ok_or(NativeSegError::SourceIdentity)?;
                    frames.push(SourceFrame {
                        selection,
                        stack_index,
                        sop_class: remaining.string(sop_class)?,
                        sop_instance: remaining.string(sop_instance)?,
                        reference_system: remaining.string(reference_system)?,
                        frame_number,
                        geometry,
                    });
                }
                Ok::<_, NativeSegError>(available - remaining.0)
            })
            .map_err(overlay_error)??;
        space.take(retained)?;
    }

    space.release_items::<(usize, AcquiredSegFrame)>(ordered.capacity())?;
    drop(ordered);
    frames.sort_unstable_by_key(|source| source.stack_index);
    Ok(frames)
}

fn frame_number(index: u32) -> Result<NonZeroU32, NativeSegError> {
    index
        .checked_add(1)
        .and_then(NonZeroU32::new)
        .ok_or(NativeSegError::SourceIdentity)
}

fn load_overlay(
    viewer: &Viewer,
    id: FileId,
    available: usize,
) -> Result<NormalizedOverlay, NativeSegError> {
    let (reader, _charge) = viewer
        .charged_metadata_reader(id)
        .map_err(|_| NativeSegError::Budget)?
        .ok_or(NativeSegError::Gone)?;
    let MetadataReader::Posted(bytes) = reader else {
        return Err(NativeSegError::Part10);
    };
    let mut working = Budget(available);
    working.take(bytes.capacity())?;
    let part10 = OverlayPart10::new(&bytes).map_err(parse_error)?;
    part10.read_overlay(working.0).map_err(overlay_error)
}

fn overlay_error(error: OverlayPart10Error) -> NativeSegError {
    match error {
        OverlayPart10Error::Budget
        | OverlayPart10Error::Surface(SurfaceSegError::Budget)
        | OverlayPart10Error::RtStructureSet(RtStructureSetError::Budget) => NativeSegError::Budget,
        OverlayPart10Error::Allocation
        | OverlayPart10Error::Surface(SurfaceSegError::Allocation)
        | OverlayPart10Error::RtStructureSet(RtStructureSetError::Allocation) => {
            NativeSegError::Allocation
        }
        OverlayPart10Error::Part10(error) => parse_error(error),
        OverlayPart10Error::Binary(error) => NativeSegError::Import(error),
        OverlayPart10Error::SourceIdentity => NativeSegError::SourceIdentity,
        OverlayPart10Error::Surface(SurfaceSegError::Identity | SurfaceSegError::SopClass)
        | OverlayPart10Error::RtStructureSet(
            RtStructureSetError::Identity | RtStructureSetError::SopClass,
        ) => NativeSegError::Part10,
        OverlayPart10Error::Surface(_) => NativeSegError::Surface,
        OverlayPart10Error::RtStructureSet(_) => NativeSegError::Contour,
        _ => NativeSegError::Part10,
    }
}

fn parse_error(error: ParseError) -> NativeSegError {
    if error == ParseError::SizeLimit {
        NativeSegError::Budget
    } else {
        NativeSegError::Part10
    }
}

pub(crate) fn uid(object: &DefaultDicomObject, tag: Tag) -> Result<&str, NativeSegError> {
    use dicom_core::{DicomValue, PrimitiveValue};
    let element = object.get(tag).ok_or(NativeSegError::SourceIdentity)?;
    if element.vr() != VR::UI {
        return Err(NativeSegError::SourceIdentity);
    }
    let text = match element.value() {
        DicomValue::Primitive(PrimitiveValue::Str(text)) => text,
        DicomValue::Primitive(PrimitiveValue::Strs(text)) => {
            let [text] = text.as_slice() else {
                return Err(NativeSegError::SourceIdentity);
            };
            text
        }
        _ => return Err(NativeSegError::SourceIdentity),
    };
    let text = text.strip_suffix('\0').unwrap_or(text);
    if !is_valid_uid(text) {
        return Err(NativeSegError::SourceIdentity);
    }
    Ok(text)
}

fn charge_segmentation(seg: &BinarySeg, space: &mut Budget) -> Result<(), NativeSegError> {
    space.take(seg.sop_instance_uid.capacity())?;
    space.take(seg.frame_of_reference_uid.capacity())?;
    space.items::<ocelli_dicom::BinarySegSegment>(seg.segments.capacity())?;
    for segment in &seg.segments {
        space.take(segment.label.capacity())?;
    }
    space.items::<ocelli_dicom::BinarySegFrame>(seg.frames.capacity())?;
    for frame in &seg.frames {
        space.items::<u16>(frame.labels.capacity())?;
        if let Some(derivation) = &frame.derivation {
            space.items::<ocelli_dicom::BinarySegReference>(derivation.references.capacity())?;
            for reference in &derivation.references {
                space.take(reference.sop_class_uid.capacity())?;
                space.take(reference.sop_instance_uid.capacity())?;
                if let Some(numbers) = &reference.frame_numbers {
                    space.items::<NonZeroU32>(numbers.capacity())?;
                }
            }
        }
    }
    Ok(())
}

struct Budget(usize);

impl Budget {
    fn take(&mut self, bytes: usize) -> Result<(), NativeSegError> {
        self.0 = self.0.checked_sub(bytes).ok_or(NativeSegError::Budget)?;
        Ok(())
    }

    fn release(&mut self, bytes: usize) -> Result<(), NativeSegError> {
        self.0 = self.0.checked_add(bytes).ok_or(NativeSegError::Budget)?;
        Ok(())
    }

    fn items<T>(&mut self, count: usize) -> Result<(), NativeSegError> {
        self.take(
            count
                .checked_mul(size_of::<T>())
                .ok_or(NativeSegError::Budget)?,
        )
    }

    fn release_items<T>(&mut self, count: usize) -> Result<(), NativeSegError> {
        self.release(
            count
                .checked_mul(size_of::<T>())
                .ok_or(NativeSegError::Budget)?,
        )
    }

    fn vec<T>(&mut self, count: usize) -> Result<Vec<T>, NativeSegError> {
        self.items::<T>(count)?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(count)
            .map_err(|_| NativeSegError::Allocation)?;
        self.items::<T>(output.capacity() - count)?;
        Ok(output)
    }

    fn string(&mut self, text: &str) -> Result<String, NativeSegError> {
        self.take(text.len())?;
        let mut output = String::new();
        output
            .try_reserve_exact(text.len())
            .map_err(|_| NativeSegError::Allocation)?;
        self.take(output.capacity() - text.len())?;
        output.push_str(text);
        Ok(output)
    }
}

pub(crate) const ACTION_MAX: usize = 256 * 1024;
const MAX_SOURCE_FRAMES: usize = 4096;

#[derive(Default)]
pub(crate) struct AcquiredSegWire {
    state: AcquiredSegState,
    owner: Option<PageToken>,
    style: Option<LabelStyle>,
    /// RGB replies keep their charge through the HTTP write.
    replies: Arc<AtomicUsize>,
}

impl AcquiredSegWire {
    pub(crate) fn release_forgotten(&mut self, viewer: &Viewer) {
        let Some(current) = &self.state.current else {
            return;
        };
        if !viewer.with_posted_seg_files(current.page, |live| current.posted_ids().all(live)) {
            self.state.clear();
            self.owner = None;
            self.style = None;
        }
    }

    pub(crate) fn act(
        &mut self,
        viewer: &Viewer,
        page: PageToken,
        body: &[u8],
    ) -> Result<u64, NativeSegError> {
        self.release_forgotten(viewer);
        if self.owner.is_some_and(|current| current != page) {
            return Err(NativeSegError::Owner);
        }
        let input = std::str::from_utf8(body).map_err(|_| NativeSegError::Request)?;
        let mut lines = input.lines();
        let mut action = lines
            .next()
            .ok_or(NativeSegError::Request)?
            .split_ascii_whitespace();
        let name = action.next().ok_or(NativeSegError::Request)?;
        let expected = action
            .next()
            .and_then(revision)
            .ok_or(NativeSegError::Request)?;
        let current = self
            .state
            .current
            .as_ref()
            .map_or(0, |current| current.owner_generation);
        if expected != current {
            return Err(NativeSegError::Stale);
        }
        if name == "clear" && action.next().is_none() && lines.next().is_none() {
            self.state.clear();
            self.owner = None;
            self.style = None;
            return Ok(0);
        }
        if name != "select" {
            return Err(NativeSegError::Request);
        }
        let overlay = action
            .next()
            .and_then(FileId::parse)
            .ok_or(NativeSegError::Request)?;
        let style = match action.next() {
            Some("fill") => LabelStyle {
                fill: true,
                outline: false,
            },
            Some("outline") => LabelStyle {
                fill: false,
                outline: true,
            },
            Some("both") => LabelStyle {
                fill: true,
                outline: true,
            },
            _ => return Err(NativeSegError::Request),
        };
        if action.next().is_some() {
            return Err(NativeSegError::Request);
        }
        let count = lines.clone().count();
        if count == 0 || count > MAX_SOURCE_FRAMES {
            return Err(NativeSegError::Sources);
        }
        let mut available = Budget(OVERLAY_RESIDENCY_MAX);
        available.take(self.replies.load(Ordering::Relaxed))?;
        let mut sources = available.vec(count)?;
        for line in lines {
            let mut fields = line.split_ascii_whitespace();
            let file = fields
                .next()
                .and_then(FileId::parse)
                .ok_or(NativeSegError::Request)?;
            let frame = fields
                .next()
                .and_then(revision)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(NativeSegError::Request)?;
            if fields.next().is_some() {
                return Err(NativeSegError::Request);
            }
            sources.push(AcquiredSegFrame { file, frame });
        }
        if !viewer.with_posted_seg_files(Some(page), |live| {
            std::iter::once((overlay, None))
                .chain(
                    sources
                        .iter()
                        .map(|source| (source.file, Some(source.frame))),
                )
                .all(live)
        }) {
            return Err(NativeSegError::Gone);
        }
        let next = self
            .state
            .revision
            .checked_add(1)
            .ok_or(NativeSegError::Stale)?;
        let mut candidate =
            self.state
                .stage(viewer, next, overlay, &sources, Some(page), available.0)?;
        let mut validation = Budget(available.0);
        if let Some(current) = &self.state.current {
            validation.take(current.retained_bytes)?;
        }
        validation.take(candidate.retained_bytes)?;
        match &mut candidate.representation {
            AcquiredRepresentation::Binary {
                segmentation, lut, ..
            } => {
                let prior_to_lut = validation.0;
                *lut = Some(build_colours(segmentation, &mut validation)?);
                candidate.retained_bytes = candidate
                    .retained_bytes
                    .checked_add(prior_to_lut - validation.0)
                    .ok_or(NativeSegError::Budget)?;
            }
            AcquiredRepresentation::Surface(_) if style.fill || !style.outline => {
                return Err(NativeSegError::Surface);
            }
            AcquiredRepresentation::RtContours(_) if style.fill || !style.outline => {
                return Err(NativeSegError::Contour);
            }
            AcquiredRepresentation::Surface(_) | AcquiredRepresentation::RtContours(_) => {}
        }
        for source in &candidate.sources {
            let extent = source.geometry.plane().dimensions();
            let mut per_frame = Budget(validation.0);
            match &candidate.representation {
                AcquiredRepresentation::Binary { .. } => {
                    if let Some(grid) = prepare_labelmap(
                        &candidate,
                        source.selection,
                        extent.columns(),
                        extent.rows(),
                        &mut per_frame,
                    )? {
                        // Keep storage for the raster and RGB reply alongside the
                        // simultaneously held candidates during admission.
                        per_frame.take(
                            grid.indices
                                .len()
                                .checked_mul(10)
                                .ok_or(NativeSegError::Budget)?,
                        )?;
                    }
                }
                AcquiredRepresentation::Surface(_) | AcquiredRepresentation::RtContours(_) => {
                    if let Some(rgba) =
                        outline_for(&candidate.representation, source, &mut per_frame)?
                    {
                        per_frame.take(
                            (rgba.len() / 4)
                                .checked_mul(3)
                                .ok_or(NativeSegError::Budget)?,
                        )?;
                    }
                }
            }
        }
        self.state.commit(viewer, next, candidate)?;
        self.owner = Some(page);
        self.style = Some(style);
        Ok(next)
    }

    pub(crate) fn verify(
        &mut self,
        viewer: &Viewer,
        page: PageToken,
        revision: u64,
        source: AcquiredSegFrame,
    ) -> Result<(), NativeSegError> {
        self.release_forgotten(viewer);
        self.selection(viewer, page, revision, source)?;
        Ok(())
    }

    fn selection(
        &mut self,
        viewer: &Viewer,
        page: PageToken,
        revision: u64,
        source: AcquiredSegFrame,
    ) -> Result<&AcquiredSegCandidate, NativeSegError> {
        if self.owner != Some(page) {
            return Err(NativeSegError::Stale);
        }
        let current = self
            .state
            .current(viewer, revision)
            .ok_or(NativeSegError::Stale)?;
        if !current
            .sources
            .iter()
            .any(|frame| frame.selection == source)
        {
            return Err(NativeSegError::SourceIdentity);
        }
        Ok(current)
    }

    pub(crate) fn draw(
        &mut self,
        viewer: &Viewer,
        page: PageToken,
        revision: u64,
        source: AcquiredSegFrame,
        base: BasePreview<'_>,
    ) -> Result<Option<SegReply>, NativeSegError> {
        let style = self.style.ok_or(NativeSegError::Stale)?;
        let replies = Arc::clone(&self.replies);
        let candidate = self.selection(viewer, page, revision, source)?;
        let mut space = Budget(OVERLAY_RESIDENCY_MAX);
        space.take(candidate.retained_bytes)?;
        space.take(replies.load(Ordering::Relaxed))?;
        space.take(base.bytes.len())?;
        let drawn = render_candidate(candidate, source, base, style, &mut space)?;
        if !viewer.with_posted_seg_files(candidate.page, |live| candidate.posted_ids().all(live)) {
            self.release_forgotten(viewer);
            return Err(NativeSegError::Gone);
        }
        drawn
            .map(|drawn| {
                let reply = InflightCharge::new(replies, drawn.capacity())
                    .map_err(|_| NativeSegError::Budget)?;
                let inflight = InflightCharge::new(viewer.inflight_counter(), drawn.capacity())
                    .map_err(|_| NativeSegError::Budget)?;
                Ok(SegReply {
                    bytes: drawn,
                    reservation: reply,
                    inflight,
                })
            })
            .transpose()
    }
}

pub(crate) fn revision(text: &str) -> Option<u64> {
    if text.is_empty()
        || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

pub(crate) struct SegReply {
    pub bytes: Vec<u8>,
    pub reservation: InflightCharge,
    pub inflight: InflightCharge,
}

pub(crate) struct BasePreview<'a> {
    pub width: u32,
    pub height: u32,
    pub channels: u8,
    pub bytes: &'a [u8],
}

fn render_candidate(
    candidate: &AcquiredSegCandidate,
    source: AcquiredSegFrame,
    base: BasePreview<'_>,
    style: LabelStyle,
    space: &mut Budget,
) -> Result<Option<Vec<u8>>, NativeSegError> {
    let rgba = match &candidate.representation {
        AcquiredRepresentation::Binary { lut, .. } => {
            let Some(grid) = prepare_labelmap(candidate, source, base.width, base.height, space)?
            else {
                return Ok(None);
            };
            let bytes = grid
                .indices
                .len()
                .checked_mul(4)
                .ok_or(NativeSegError::Budget)?;
            let mut rgba = space.vec(bytes)?;
            rgba.resize(bytes, 0);
            present_labelmap(
                &grid,
                lut.as_ref().ok_or(NativeSegError::Colour)?,
                style,
                &mut rgba,
            )
            .map_err(|_| NativeSegError::Composition)?;
            rgba
        }
        AcquiredRepresentation::Surface(_) | AcquiredRepresentation::RtContours(_) => {
            let source = candidate
                .sources
                .iter()
                .find(|entry| entry.selection == source)
                .ok_or(NativeSegError::SourceIdentity)?;
            let dims = source.geometry.plane().dimensions();
            if dims.columns() != base.width || dims.rows() != base.height {
                return Err(NativeSegError::Target);
            }
            let Some(rgba) = outline_for(&candidate.representation, source, space)? else {
                return Ok(None);
            };
            rgba
        }
    };
    let pixels = rgba.len() / 4;
    let rgb_bytes = pixels.checked_mul(3).ok_or(NativeSegError::Budget)?;
    let channels = usize::from(base.channels);
    if !matches!(channels, 1 | 3) || pixels.checked_mul(channels) != Some(base.bytes.len()) {
        return Err(NativeSegError::Target);
    }
    let mut drawn = space.vec(rgb_bytes)?;
    for (foreground, background) in rgba.chunks_exact(4).zip(base.bytes.chunks_exact(channels)) {
        let [r, g, b, a] = foreground else {
            return Err(NativeSegError::Composition);
        };
        let back = match background {
            [mono] => [*mono; 3],
            [r, g, b] => [*r, *g, *b],
            _ => return Err(NativeSegError::Target),
        };
        for (&over, under) in [r, g, b].into_iter().zip(back) {
            let alpha = u32::from(*a);
            let blended = (u32::from(over) * alpha + u32::from(under) * (255 - alpha) + 127) / 255;
            drawn.push(u8::try_from(blended).map_err(|_| NativeSegError::Composition)?);
        }
    }
    Ok(Some(drawn))
}

fn outline_for(
    representation: &AcquiredRepresentation,
    source: &SourceFrame,
    space: &mut Budget,
) -> Result<Option<Vec<u8>>, NativeSegError> {
    match representation {
        AcquiredRepresentation::Surface(surface) => {
            surface::outline(surface, source.geometry, space)
        }
        AcquiredRepresentation::RtContours(structure) => {
            rt_contour::outline(structure, &source.reference_system, source.geometry, space)
        }
        AcquiredRepresentation::Binary { .. } => Err(NativeSegError::Composition),
    }
}

fn prepare_labelmap(
    candidate: &AcquiredSegCandidate,
    source: AcquiredSegFrame,
    width: u32,
    height: u32,
    space: &mut Budget,
) -> Result<Option<ocelli_seg::LabelGrid>, NativeSegError> {
    let AcquiredRepresentation::Binary {
        segmentation,
        registered: sources,
        ..
    } = &candidate.representation
    else {
        return Err(NativeSegError::Composition);
    };
    let (target, masks) = candidate
        .frame_geometry_and_masks(source)
        .ok_or(NativeSegError::SourceIdentity)?;
    let dimensions = target.plane().dimensions();
    if dimensions.columns() != width || dimensions.rows() != height {
        return Err(NativeSegError::Target);
    }
    let mut masks = masks.peekable();
    if masks.peek().is_none() {
        return Ok(None);
    }
    let mut registered = space.vec(sources.len())?;
    registered.extend(masks.map(|frame| RegisteredLabelPlane {
        width: u32::from(segmentation.columns),
        height: u32::from(segmentation.rows),
        indices: &frame.labels,
        world_to_index: frame.geometry.index_to_world().inverse(),
    }));
    let Some(grid) =
        compose_registered_labels(width, height, target.index_to_world(), &registered, space.0)
            .map_err(|error| match error {
                ocelli_seg::RegisteredLabelError::Budget => NativeSegError::Budget,
                ocelli_seg::RegisteredLabelError::Allocation => NativeSegError::Allocation,
                _ => NativeSegError::Composition,
            })?
    else {
        return Ok(None);
    };
    space.items::<u16>(grid.indices.capacity())?;
    for &label in &grid.indices {
        if label != 0
            && segmentation
                .segments
                .get(usize::from(label) - 1)
                .is_none_or(|segment| segment.recommended_cielab.is_none())
        {
            return Err(NativeSegError::Colour);
        }
    }
    Ok(Some(grid))
}

fn build_colours(
    segmentation: &BinarySeg,
    space: &mut Budget,
) -> Result<LabelColourLut, NativeSegError> {
    let mut colours = space.vec(segmentation.segments.len())?;
    const TRANSPARENT: Rgba8 = Rgba8 {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    for segment in &segmentation.segments {
        let colour = segment.recommended_cielab.map_or(TRANSPARENT, |lab| {
            let [r, g, b] = ocelli_render::mask_display_bytes(MaskDisplay::LinearRgb(
                cie_lab_to_linear_srgb(lab),
            ));
            Rgba8 { r, g, b, a: 128 }
        });
        colours.push(colour);
    }
    Ok(LabelColourLut::from_segment_one(colours))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held::ViewerConfig;
    use crate::preview::{FrameRequest, PreviewError, inspect_json, preview_frame};
    use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue};
    use dicom_object::{FileMetaTableBuilder, InMemDicomObject};

    const CT: &str = "1.2.840.10008.5.1.4.1.1.2";
    const SEG: &str = "1.2.840.10008.5.1.4.1.1.66.4";
    const FIRST_CT: &str = "2.25.251001";
    const SECOND_CT: &str = "2.25.251002";
    const REFERENCE_SYSTEM: &str = "2.25.251090";
    const SEG_INSTANCE: &str = "2.25.251099";

    fn value(object: &mut InMemDicomObject, tag: Tag, vr: VR, value: impl Into<PrimitiveValue>) {
        object.put(DataElement::new(tag, vr, value.into()));
    }

    fn sequence(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
        object.put(DataElement::new(
            tag,
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
    }

    fn image(class: &str, instance: &str, bits: u16) -> InMemDicomObject {
        let mut object = InMemDicomObject::new_empty();
        value(&mut object, Tag(0x0008, 0x0016), VR::UI, class);
        value(&mut object, Tag(0x0008, 0x0018), VR::UI, instance);
        value(&mut object, Tag(0x0020, 0x0052), VR::UI, REFERENCE_SYSTEM);
        value(&mut object, Tag(0x0028, 0x0004), VR::CS, "MONOCHROME2");
        for (tag, number) in [
            (Tag(0x0028, 0x0002), 1),
            (Tag(0x0028, 0x0010), 1),
            (Tag(0x0028, 0x0011), 2),
            (Tag(0x0028, 0x0100), bits),
            (Tag(0x0028, 0x0101), bits),
            (Tag(0x0028, 0x0102), bits - 1),
            (Tag(0x0028, 0x0103), 0),
        ] {
            value(&mut object, tag, VR::US, number);
        }
        value(
            &mut object,
            Tag(0x7fe0, 0x0010),
            VR::OB,
            PrimitiveValue::U8([1, 0][..].into()),
        );
        object
    }

    fn part10(object: InMemDicomObject, class: &str, instance: &str) -> Result<Vec<u8>, String> {
        let file = object
            .with_meta(
                FileMetaTableBuilder::new()
                    .media_storage_sop_class_uid(class)
                    .media_storage_sop_instance_uid(instance)
                    .transfer_syntax("1.2.840.10008.1.2.1"),
            )
            .map_err(|_| "synthetic file meta failed to build")?;
        let mut bytes = Vec::new();
        file.write_all(&mut bytes)
            .map_err(|_| "synthetic Part 10 write failed")?;
        Ok(bytes)
    }

    fn ct(instance: &str, position: &str) -> Result<Vec<u8>, String> {
        let mut object = image(CT, instance, 8);
        value(&mut object, Tag(0x0020, 0x0032), VR::DS, position);
        value(&mut object, Tag(0x0020, 0x0037), VR::DS, "1\\0\\0\\0\\1\\0");
        value(&mut object, Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6");
        value(&mut object, Tag(0x0028, 0x1050), VR::DS, "1");
        value(&mut object, Tag(0x0028, 0x1051), VR::DS, "2");
        part10(object, CT, instance)
    }

    fn segmentation(kind: &str, reference: &str, position: &str) -> Result<Vec<u8>, String> {
        let mut object = image(SEG, SEG_INSTANCE, 1);
        value(&mut object, Tag(0x0028, 0x0008), VR::IS, "1");
        value(&mut object, Tag(0x0062, 0x0001), VR::CS, kind);
        let mut segment = InMemDicomObject::new_empty();
        value(&mut segment, Tag(0x0062, 0x0004), VR::US, 1u16);
        value(
            &mut segment,
            Tag(0x0062, 0x0005),
            VR::LO,
            "synthetic foreground",
        );
        if reference != SECOND_CT {
            value(
                &mut segment,
                Tag(0x0062, 0x000d),
                VR::US,
                PrimitiveValue::U16([65535, 32896, 32896][..].into()),
            );
        }
        sequence(&mut object, Tag(0x0062, 0x0002), vec![segment]);
        let mut frame = InMemDicomObject::new_empty();
        let mut identity = InMemDicomObject::new_empty();
        value(&mut identity, Tag(0x0062, 0x000b), VR::US, 1u16);
        sequence(&mut frame, Tag(0x0062, 0x000a), vec![identity]);
        let mut referenced_image = InMemDicomObject::new_empty();
        value(&mut referenced_image, Tag(0x0008, 0x1150), VR::UI, CT);
        value(
            &mut referenced_image,
            Tag(0x0008, 0x1155),
            VR::UI,
            reference,
        );
        value(&mut referenced_image, Tag(0x0008, 0x1160), VR::IS, "1");
        let mut derivation = InMemDicomObject::new_empty();
        sequence(&mut derivation, Tag(0x0008, 0x2112), vec![referenced_image]);
        sequence(&mut frame, Tag(0x0008, 0x9124), vec![derivation]);
        for (group, tag, raw) in [
            (Tag(0x0020, 0x9113), Tag(0x0020, 0x0032), position),
            (Tag(0x0020, 0x9116), Tag(0x0020, 0x0037), "1\\0\\0\\0\\1\\0"),
            (Tag(0x0028, 0x9110), Tag(0x0028, 0x0030), "0.8\\1.6"),
        ] {
            let mut item = InMemDicomObject::new_empty();
            value(&mut item, tag, VR::DS, raw);
            sequence(&mut frame, group, vec![item]);
        }
        sequence(&mut object, Tag(0x5200, 0x9230), vec![frame]);
        part10(object, SEG, SEG_INSTANCE)
    }

    fn surface_mesh(reference: &str) -> Result<Vec<u8>, String> {
        let class = "1.2.840.10008.5.1.4.1.1.66.5";
        let instance = "2.25.251193";
        let mut object = InMemDicomObject::new_empty();
        value(&mut object, Tag(0x0008, 0x0016), VR::UI, class);
        value(&mut object, Tag(0x0008, 0x0018), VR::UI, instance);
        value(&mut object, Tag(0x0020, 0x0052), VR::UI, reference);
        let mut link = InMemDicomObject::new_empty();
        value(&mut link, Tag(0x0066, 0x002c), VR::UL, 1_u32);
        let mut segment = InMemDicomObject::new_empty();
        value(&mut segment, Tag(0x0062, 0x0004), VR::US, 1_u16);
        value(&mut segment, Tag(0x0066, 0x002a), VR::UL, 1_u32);
        sequence(&mut segment, Tag(0x0066, 0x002b), vec![link]);
        sequence(&mut object, Tag(0x0062, 0x0002), vec![segment]);
        let mut points = InMemDicomObject::new_empty();
        value(&mut points, Tag(0x0066, 0x0015), VR::UL, 3_u32);
        value(
            &mut points,
            Tag(0x0066, 0x0016),
            VR::OF,
            PrimitiveValue::F32(vec![0.0, 0.0, -1.0, 6.4, 0.0, -1.0, 0.0, 1.6, 1.0].into()),
        );
        let mut primitives = InMemDicomObject::new_empty();
        value(
            &mut primitives,
            Tag(0x0066, 0x0041),
            VR::OL,
            PrimitiveValue::U32(vec![1, 2, 3, 1, 2, 3].into()),
        );
        let mut mesh = InMemDicomObject::new_empty();
        value(&mut mesh, Tag(0x0062, 0x000c), VR::US, 65535_u16);
        value(
            &mut mesh,
            Tag(0x0062, 0x000d),
            VR::US,
            PrimitiveValue::U16(vec![65535, 32896, 32896].into()),
        );
        value(&mut mesh, Tag(0x0066, 0x0003), VR::UL, 1_u32);
        value(&mut mesh, Tag(0x0066, 0x000c), VR::FL, 0.5_f32);
        value(&mut mesh, Tag(0x0066, 0x000d), VR::CS, "SURFACE");
        sequence(&mut mesh, Tag(0x0066, 0x0011), vec![points]);
        sequence(&mut mesh, Tag(0x0066, 0x0013), vec![primitives]);
        value(&mut object, Tag(0x0066, 0x0001), VR::UL, 1_u32);
        sequence(&mut object, Tag(0x0066, 0x0002), vec![mesh]);
        part10(object, class, instance)
    }

    fn rt_structure(reference: &str, kind: &str, coordinates: &str) -> Result<Vec<u8>, String> {
        let class = "1.2.840.10008.5.1.4.1.1.481.3";
        let instance = "2.25.251194";
        let mut object = InMemDicomObject::new_empty();
        value(&mut object, Tag(0x0008, 0x0016), VR::UI, class);
        value(&mut object, Tag(0x0008, 0x0018), VR::UI, instance);
        let mut declared = InMemDicomObject::new_empty();
        value(&mut declared, Tag(0x3006, 0x0022), VR::IS, "7");
        value(&mut declared, Tag(0x3006, 0x0024), VR::UI, reference);
        sequence(&mut object, Tag(0x3006, 0x0020), vec![declared]);

        let mut roi = InMemDicomObject::new_empty();
        value(&mut roi, Tag(0x3006, 0x002a), VR::IS, "255\\0\\0");
        value(&mut roi, Tag(0x3006, 0x0084), VR::IS, "7");
        let mut path = InMemDicomObject::new_empty();
        value(&mut path, Tag(0x3006, 0x0042), VR::CS, kind);
        value(&mut path, Tag(0x3006, 0x0046), VR::IS, "4");
        value(&mut path, Tag(0x3006, 0x0050), VR::DS, coordinates);
        sequence(&mut roi, Tag(0x3006, 0x0040), vec![path]);
        sequence(&mut object, Tag(0x3006, 0x0039), vec![roi]);
        part10(object, class, instance)
    }

    fn rt_source(instance: &str, position: &str, orientation: &str) -> Result<Vec<u8>, String> {
        let mut source = image(CT, instance, 8);
        for (tag, vr, raw) in [
            (Tag(0x0020, 0x0032), VR::DS, position),
            (Tag(0x0020, 0x0037), VR::DS, orientation),
            (Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6"),
            (Tag(0x0028, 0x1050), VR::DS, "1"),
            (Tag(0x0028, 0x1051), VR::DS, "2"),
        ] {
            value(&mut source, tag, vr, raw);
        }
        value(&mut source, Tag(0x0028, 0x0010), VR::US, 3_u16);
        value(&mut source, Tag(0x0028, 0x0011), VR::US, 4_u16);
        value(
            &mut source,
            Tag(0x7fe0, 0x0010),
            VR::OB,
            PrimitiveValue::U8(vec![0; 12].into()),
        );
        part10(source, CT, instance)
    }

    fn posted(viewer: &Viewer, bytes: Vec<u8>) -> Result<FileId, String> {
        viewer
            .insert_file(bytes)
            .ok_or("synthetic file was not held".to_owned())
    }

    fn key(file: FileId) -> AcquiredSegFrame {
        AcquiredSegFrame { file, frame: 0 }
    }

    #[test]
    fn only_held_native_sources_can_commit_and_a_failed_replacement_preserves_selection()
    -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 2 * 1024 * 1024,
        });
        let first = key(posted(&viewer, ct(FIRST_CT, "0\\0\\0")?)?);
        let second = key(posted(&viewer, ct(SECOND_CT, "0\\0\\5")?)?);
        let overlay = posted(&viewer, segmentation("BINARY", FIRST_CT, "0\\0\\0")?)?;
        let compatible = &[second, first];
        let mut state = AcquiredSegState::default();
        state
            .replace(&viewer, 10, overlay, compatible)
            .map_err(|error| error.to_string())?;
        {
            let current = state
                .current(&viewer, 10)
                .ok_or("accepted overlay was lost")?;
            let (_, mut masks) = current
                .frame_geometry_and_masks(first)
                .ok_or("source frame was not retained")?;
            assert_eq!(
                masks.next().map(|mask| mask.labels.as_slice()),
                Some(&[1, 0][..])
            );
            assert!(masks.next().is_none());
            let (_, mut omitted) = current
                .frame_geometry_and_masks(second)
                .ok_or("omitted source frame was not retained")?;
            assert!(omitted.next().is_none());
        }

        assert_eq!(
            state.replace(&viewer, 9, overlay, compatible),
            Err(NativeSegError::Stale)
        );
        assert_eq!(
            state.replace(&viewer, 10, overlay, &[first, first]),
            Err(NativeSegError::Sources)
        );
        let wrong = posted(&viewer, segmentation("BINARY", SECOND_CT, "0\\0\\0")?)?;
        assert_eq!(
            state.replace(&viewer, 10, wrong, compatible),
            Err(NativeSegError::Registration(
                BinarySegRegistrationError::GeometryConflict(0)
            ))
        );
        assert!(state.current(&viewer, 11).is_none());
        assert!(
            state
                .current(&viewer, 10)
                .is_some_and(|candidate| candidate.overlay == overlay)
        );

        let replacement = posted(&viewer, segmentation("BINARY", FIRST_CT, "0\\0\\0")?)?;
        let staged = state
            .stage(
                &viewer,
                11,
                replacement,
                compatible,
                None,
                OVERLAY_RESIDENCY_MAX,
            )
            .map_err(|error| error.to_string())?;
        viewer.forget(&[replacement]);
        assert_eq!(state.commit(&viewer, 11, staged), Err(NativeSegError::Gone));
        assert!(
            state
                .current(&viewer, 10)
                .is_some_and(|candidate| candidate.overlay == overlay)
        );

        let staged = state
            .stage(
                &viewer,
                11,
                overlay,
                compatible,
                None,
                OVERLAY_RESIDENCY_MAX,
            )
            .map_err(|error| error.to_string())?;
        assert_eq!(
            state.commit(&viewer, 12, staged),
            Err(NativeSegError::Stale)
        );
        assert!(state.current(&viewer, 10).is_some());
        let superseded = state
            .stage(
                &viewer,
                10,
                overlay,
                compatible,
                None,
                OVERLAY_RESIDENCY_MAX,
            )
            .map_err(|error| error.to_string())?;
        state
            .replace(&viewer, 10, overlay, compatible)
            .map_err(|error| error.to_string())?;
        assert_eq!(
            state.commit(&viewer, 10, superseded),
            Err(NativeSegError::Stale)
        );
        assert!(matches!(
            load_overlay(&viewer, overlay, 1),
            Err(NativeSegError::Budget)
        ));
        viewer.forget(&[first.file]);
        assert!(state.current(&viewer, 10).is_none());
        assert!(state.current.is_none());
        Ok(())
    }

    #[test]
    fn native_inspect_classifies_overlay_objects_and_preview_refuses_scalar_admission()
    -> Result<(), String> {
        for (category, expected) in [("BINARY", "seg-binary"), ("FRACTIONAL", "seg-fractional")] {
            let bytes = segmentation(category, FIRST_CT, "0\\0\\0")?;
            let inspect = inspect_json(&bytes, 0).map_err(|error| error.to_string())?;
            let inspected: serde_json::Value =
                serde_json::from_str(&inspect).map_err(|error| error.to_string())?;
            assert_eq!(
                inspected
                    .get("overlayKind")
                    .and_then(serde_json::Value::as_str),
                Some(expected)
            );
            assert_eq!(
                inspected
                    .get("monochrome")
                    .and_then(serde_json::Value::as_bool),
                Some(false)
            );
            assert!(matches!(
                preview_frame(&bytes, FrameRequest::default()),
                Err(PreviewError::OverlayObject)
            ));
        }
        let source = ct(FIRST_CT, "0\\0\\0")?;
        let inspect = inspect_json(&source, 0).map_err(|error| error.to_string())?;
        assert!(!inspect.contains("overlayKind"));
        assert!(preview_frame(&source, FrameRequest::default()).is_ok());
        Ok(())
    }
    fn exchange(
        viewer: &Viewer,
        path: &str,
        headers: &str,
        body: &[u8],
    ) -> Result<(String, Vec<u8>), String> {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let io_error = |error: std::io::Error| error.to_string();
        let listener = TcpListener::bind("127.0.0.1:0").map_err(io_error)?;
        let address = listener.local_addr().map_err(io_error)?;
        std::thread::scope(|scope| {
            let mut client = TcpStream::connect(address).map_err(io_error)?;
            let worker = scope.spawn(|| {
                let (server, _) = listener.accept().map_err(io_error)?;
                crate::handle_connection_with(server, viewer).map_err(io_error)
            });
            write!(client, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).map_err(io_error)?;
            client.write_all(body).map_err(io_error)?;
            let mut response = Vec::new();
            client.read_to_end(&mut response).map_err(io_error)?;
            worker.join().map_err(|_| "server probe thread stopped")??;
            let boundary = response
                .windows(4)
                .position(|bytes| bytes == b"\r\n\r\n")
                .ok_or("reply header boundary missing")?;
            let header = response
                .get(..boundary)
                .ok_or("reply header length changed")?;
            let header = std::str::from_utf8(header)
                .map_err(|_| "reply headers were not UTF-8")?
                .to_owned();
            Ok((header, response.split_off(boundary + 4)))
        })
    }

    fn native_wire_contract(viewer: &Viewer) -> Result<(), String> {
        let page = "00000000000000000000000000000001";
        let other = "00000000000000000000000000000002";
        let page_head = format!("X-Ocelli-Page: {page}\r\n");
        let post = |page: &str, bytes: Vec<u8>| -> Result<String, String> {
            let (head, _) = exchange(
                viewer,
                "/file",
                &format!("X-Ocelli-Page: {page}\r\n"),
                &bytes,
            )?;
            head.lines()
                .find_map(|line| line.strip_prefix("X-Ocelli-File: ").map(str::to_owned))
                .ok_or("no held file was returned".to_owned())
        };
        let mut image = image(CT, FIRST_CT, 8);
        for (tag, vr, raw) in [
            (Tag(0x0020, 0x0032), VR::DS, "0\\0\\0"),
            (Tag(0x0020, 0x0037), VR::DS, "1\\0\\0\\0\\1\\0"),
            (Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6"),
            (Tag(0x0028, 0x1050), VR::DS, "1"),
            (Tag(0x0028, 0x1051), VR::DS, "2"),
            (Tag(0x0018, 0x1600), VR::CS, "RECTANGULAR"),
            (Tag(0x0018, 0x1602), VR::IS, "2"),
            (Tag(0x0018, 0x1604), VR::IS, "2"),
            (Tag(0x0018, 0x1606), VR::IS, "1"),
            (Tag(0x0018, 0x1608), VR::IS, "1"),
        ] {
            value(&mut image, tag, vr, raw);
        }
        value(&mut image, Tag(0x0018, 0x1622), VR::US, 25_700u16);
        value(
            &mut image,
            Tag(0x7fe0, 0x0010),
            VR::OB,
            PrimitiveValue::U8([0, 1][..].into()),
        );
        let base = post(page, part10(image, CT, FIRST_CT)?)?;
        let sparse = post(page, ct(SECOND_CT, "0\\0\\5")?)?;
        let overlay = post(page, segmentation("BINARY", FIRST_CT, "0\\0\\0")?)?;
        let missing = post(page, segmentation("BINARY", SECOND_CT, "0\\0\\5")?)?;
        let wrong_page = post(other, segmentation("BINARY", FIRST_CT, "0\\0\\0")?)?;
        let base_head = format!("{page_head}X-Ocelli-File: {base}\r\n");
        let overlay_request = |selection: &str, id: &str| {
            exchange(
                viewer,
                "/overlay/acquired",
                &page_head,
                format!("select {selection} {id} fill\n{sparse} 0\n{base} 0").as_bytes(),
            )
        };
        let (baseline, pixels) = exchange(viewer, "/preview", &base_head, &[])?;
        assert!(baseline.starts_with("HTTP/1.1 200"));
        assert!(baseline.contains("X-Ocelli-Channels: 1"));
        assert_eq!(pixels, [100, 255]);
        let (denied, _) = overlay_request("0", &wrong_page)?;
        assert!(denied.contains("X-Ocelli-Error: seg-gone"));
        let (accepted, token) = overlay_request("0", &overlay)?;
        assert!(
            accepted.starts_with("HTTP/1.1 200"),
            "{accepted} {:?}",
            String::from_utf8_lossy(&token)
        );
        let token: serde_json::Value =
            serde_json::from_slice(&token).map_err(|error| error.to_string())?;
        let revision = token
            .get("revision")
            .and_then(serde_json::Value::as_str)
            .ok_or("missing revision")?;
        let opted = format!("{base_head}X-Ocelli-Acquired-Seg: {revision}\r\n");
        let (no_body_for_opt_in, _) = exchange(viewer, "/preview", &opted, b"x")?;
        assert!(no_body_for_opt_in.contains("X-Ocelli-Error: seg-request"));
        let (shown, rgb) = exchange(viewer, "/preview", &opted, &[])?;
        assert!(shown.contains("X-Ocelli-Channels: 3"));
        assert_eq!(rgb, [178, 178, 178, 255, 255, 255]);
        let (_, hidden) = exchange(
            viewer,
            "/preview",
            &format!("{opted}X-Ocelli-Overlays: 0\r\n"),
            &[],
        )?;
        assert_eq!(hidden, [128, 128, 128, 255, 255, 255]);
        let (plain_again, bytes) = exchange(viewer, "/preview", &base_head, &[])?;
        assert!(plain_again.contains("X-Ocelli-Channels: 1"));
        assert_eq!(bytes, pixels);
        let (not_drawn, _) = exchange(
            viewer,
            "/preview",
            &format!(
                "{opted}X-Ocelli-Interpolation: 1\r\nX-Ocelli-Display-Width: 2\r\nX-Ocelli-Display-Height: 1\r\n"
            ),
            &[],
        )?;
        assert!(not_drawn.contains("X-Ocelli-Error: seg-target"));
        let (denied, _) = overlay_request(revision, &missing)?;
        assert!(denied.contains("X-Ocelli-Error: seg-colour"));
        let (_, still) = exchange(viewer, "/preview", &opted, &[])?;
        assert_eq!(still, rgb);
        let sparse_head = format!("{page_head}X-Ocelli-File: {sparse}\r\n");
        let (_, sparse_plain) = exchange(viewer, "/preview", &sparse_head, &[])?;
        let (sparse_reply, sparse_drawn) = exchange(
            viewer,
            "/preview",
            &format!("{sparse_head}X-Ocelli-Acquired-Seg: {revision}\r\n"),
            &[],
        )?;
        assert!(sparse_reply.contains("X-Ocelli-Channels: 1"));
        assert_eq!(sparse_drawn, sparse_plain);
        let (denied, _) = overlay_request("0", &overlay)?;
        assert!(denied.contains("X-Ocelli-Error: seg-stale"));
        let (released, released_token) = exchange(
            viewer,
            "/overlay/acquired",
            &page_head,
            format!("clear {revision}").as_bytes(),
        )?;
        assert!(released.starts_with("HTTP/1.1 200"));
        assert_eq!(released_token, br#"{"revision":"0"}"#);
        let (stale_after_clear, _) = exchange(viewer, "/preview", &opted, &[])?;
        assert!(stale_after_clear.contains("X-Ocelli-Error: seg-stale"));
        let (reselected, token) = overlay_request("0", &overlay)?;
        assert!(reselected.starts_with("HTTP/1.1 200"));
        let token: serde_json::Value =
            serde_json::from_slice(&token).map_err(|error| error.to_string())?;
        let reselected = token
            .get("revision")
            .and_then(serde_json::Value::as_str)
            .ok_or("missing replacement revision")?;
        let opted = format!("{base_head}X-Ocelli-Acquired-Seg: {reselected}\r\n");
        let (forgotten, _) = exchange(viewer, "/forget", "", overlay.as_bytes())?;
        assert!(forgotten.starts_with("HTTP/1.1 200"));
        let (stale, _) = exchange(viewer, "/preview", &opted, &[])?;
        assert!(stale.contains("X-Ocelli-Error: seg-stale"));
        Ok(())
    }

    #[test]
    fn acquired_surface_on_the_selected_stack_cuts_in_patient_space_after_the_display_mask()
    -> Result<(), String> {
        let viewer = Viewer::server(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let page = "00000000000000000000000000000001";
        let page_head = format!("X-Ocelli-Page: {page}\r\n");
        let post = |bytes: Vec<u8>| -> Result<String, String> {
            let (head, _) = exchange(&viewer, "/file", &page_head, &bytes)?;
            head.lines()
                .find_map(|line| line.strip_prefix("X-Ocelli-File: ").map(str::to_owned))
                .ok_or("no held file was returned".to_owned())
        };
        let mut source = image(CT, FIRST_CT, 8);
        for (tag, vr, raw) in [
            (Tag(0x0020, 0x0032), VR::DS, "0\\0\\0"),
            (Tag(0x0020, 0x0037), VR::DS, "1\\0\\0\\0\\1\\0"),
            (Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6"),
            (Tag(0x0028, 0x1050), VR::DS, "1"),
            (Tag(0x0028, 0x1051), VR::DS, "2"),
            (Tag(0x0018, 0x1600), VR::CS, "RECTANGULAR"),
            (Tag(0x0018, 0x1602), VR::IS, "2"),
            (Tag(0x0018, 0x1604), VR::IS, "4"),
            (Tag(0x0018, 0x1606), VR::IS, "1"),
            (Tag(0x0018, 0x1608), VR::IS, "3"),
        ] {
            value(&mut source, tag, vr, raw);
        }
        value(&mut source, Tag(0x0018, 0x1622), VR::US, 25_700_u16);
        value(&mut source, Tag(0x0028, 0x0010), VR::US, 3_u16);
        value(&mut source, Tag(0x0028, 0x0011), VR::US, 4_u16);
        value(
            &mut source,
            Tag(0x7fe0, 0x0010),
            VR::OB,
            PrimitiveValue::U8(vec![0; 12].into()),
        );
        let base = post(part10(source, CT, FIRST_CT)?)?;
        let sparse = post(ct(SECOND_CT, "0\\0\\5")?)?;
        let outside = post(ct("2.25.251187", "0\\0\\0")?)?;
        let native_surface = surface_mesh(REFERENCE_SYSTEM)?;
        let metadata = inspect_json(&native_surface, 0).map_err(|error| error.to_string())?;
        assert!(metadata.contains(r#""overlayKind":"surface""#));
        assert!(matches!(
            preview_frame(&native_surface, FrameRequest::default()),
            Err(PreviewError::OverlayObject)
        ));
        let valid = post(native_surface)?;
        let wrong = post(surface_mesh("2.25.251192")?)?;
        let request = |generation: &str, overlay: &str, style: &str| {
            exchange(
                &viewer,
                "/overlay/acquired",
                &page_head,
                format!("select {generation} {overlay} {style}\n{base} 0\n{sparse} 0").as_bytes(),
            )
        };
        let selection = request("0", &valid, "fill")?.0;
        assert!(selection.contains("X-Ocelli-Error: seg-surface"));
        let (accepted, token) = request("0", &valid, "outline")?;
        assert!(accepted.starts_with("HTTP/1.1 200"), "{accepted}");
        let response: serde_json::Value =
            serde_json::from_slice(&token).map_err(|error| error.to_string())?;
        let rev = response
            .get("revision")
            .and_then(serde_json::Value::as_str)
            .ok_or("missing surface revision")?;
        let head = |file: &str| format!("{page_head}X-Ocelli-File: {file}\r\n");
        let opted = |file: &str| format!("{}X-Ocelli-Acquired-Seg: {rev}\r\n", head(file));
        let (_, original) = exchange(&viewer, "/preview", &head(&base), &[])?;
        assert_eq!(original, [100, 0, 0, 0].repeat(3));

        // z=0 intersects the noncoplanar triangle at patient y=0.8 and
        // x=0..3.2. Two coincident triangles blend the covered pixels once.
        let (shown, pixels) = exchange(&viewer, "/preview", &opted(&base), &[])?;
        assert!(shown.contains("X-Ocelli-Channels: 3"));
        let want = [100, 0, 0, 0, 178, 128, 128, 0, 100, 0, 0, 0]
            .into_iter()
            .flat_map(|value| [value; 3])
            .collect::<Vec<_>>();
        assert_eq!(pixels, want);
        let (_, hidden) = exchange(
            &viewer,
            "/preview",
            &format!("{}X-Ocelli-Overlays: 0\r\n", opted(&base)),
            &[],
        )?;
        let want = [0, 0, 0, 0, 128, 128, 128, 0, 0, 0, 0, 0]
            .into_iter()
            .flat_map(|value| [value; 3])
            .collect::<Vec<_>>();
        assert_eq!(hidden, want);

        assert!(
            request(rev, &wrong, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-source")
        );
        assert_eq!(exchange(&viewer, "/preview", &opted(&base), &[])?.1, pixels);
        let (sparse_head, unchanged) = exchange(&viewer, "/preview", &opted(&sparse), &[])?;
        assert!(sparse_head.contains("X-Ocelli-Channels: 1"));
        assert_eq!(
            unchanged,
            exchange(&viewer, "/preview", &head(&sparse), &[])?.1
        );
        assert!(
            exchange(&viewer, "/preview", &opted(&outside), &[])?
                .0
                .contains("X-Ocelli-Error: seg-source")
        );
        viewer.forget(&[FileId::parse(&valid).ok_or("invalid held file")?]);
        assert!(
            exchange(&viewer, "/preview", &opted(&base), &[])?
                .0
                .contains("X-Ocelli-Error: seg-stale")
        );
        Ok(())
    }

    #[test]
    fn acquired_rt_structure_strokes_the_exact_held_plane_without_filling_or_bridging()
    -> Result<(), String> {
        let viewer = Viewer::server(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let page = "00000000000000000000000000000001";
        let page_head = format!("X-Ocelli-Page: {page}\r\n");
        let post = |bytes: Vec<u8>| -> Result<String, String> {
            let (head, _) = exchange(&viewer, "/file", &page_head, &bytes)?;
            head.lines()
                .find_map(|line| line.strip_prefix("X-Ocelli-File: ").map(str::to_owned))
                .ok_or("no held file was returned".to_owned())
        };
        let axial = post(rt_source(FIRST_CT, "0\\0\\0", "1\\0\\0\\0\\1\\0")?)?;
        let sagittal = post(rt_source(SECOND_CT, "1.6\\0\\-0.8", "0\\1\\0\\0\\0\\1")?)?;
        let parallel = post(rt_source(
            "2.25.251184",
            "4.8\\0\\-0.8",
            "0\\1\\0\\0\\0\\1",
        )?)?;
        let rect = "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0";
        let rt = rt_structure(REFERENCE_SYSTEM, "CLOSED_PLANAR", rect)?;
        let metadata = inspect_json(&rt, 0).map_err(|error| error.to_string())?;
        assert!(metadata.contains(r#""overlayKind":"rtstruct""#));
        assert!(matches!(
            preview_frame(&rt, FrameRequest::default()),
            Err(PreviewError::OverlayObject)
        ));
        let valid = post(rt)?;
        let wrong = post(rt_structure("2.25.251195", "CLOSED_PLANAR", rect)?)?;
        let xor = post(rt_structure(REFERENCE_SYSTEM, "CLOSEDPLANAR_XOR", rect)?)?;
        let nonplanar = post(rt_structure(
            REFERENCE_SYSTEM,
            "CLOSED_PLANAR",
            "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\1",
        )?)?;
        let repeated = post(rt_structure(
            REFERENCE_SYSTEM,
            "CLOSED_PLANAR",
            "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0\\-0\\0\\0",
        )?)?;
        let retraced = post(rt_structure(
            REFERENCE_SYSTEM,
            "CLOSED_PLANAR",
            "0\\0\\0\\3.2\\1.6\\0\\1.6\\.8\\0\\3.2\\3.2\\0\\0\\1.6\\0",
        )?)?;
        let crossed = post(rt_structure(
            REFERENCE_SYSTEM,
            "CLOSED_PLANAR",
            "0\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0\\3.2\\0\\0",
        )?)?;
        let request = |rev: &str, id: &str, style: &str| {
            exchange(
                &viewer,
                "/overlay/acquired",
                &page_head,
                format!("select {rev} {id} {style}\n{axial} 0\n{sagittal} 0\n{parallel} 0")
                    .as_bytes(),
            )
        };
        assert!(
            request("0", &valid, "fill")?
                .0
                .contains("X-Ocelli-Error: seg-contour")
        );
        let (accepted, token) = request("0", &valid, "outline")?;
        assert!(accepted.starts_with("HTTP/1.1 200"), "{accepted}");
        let response: serde_json::Value =
            serde_json::from_slice(&token).map_err(|error| error.to_string())?;
        let rev = response
            .get("revision")
            .and_then(serde_json::Value::as_str)
            .ok_or("missing contour revision")?;
        let preview = |id: &str| {
            exchange(
                &viewer,
                "/preview",
                &format!("{page_head}X-Ocelli-File: {id}\r\nX-Ocelli-Acquired-Seg: {rev}\r\n"),
                &[],
            )
        };
        let expected = |covered: &[usize]| -> Vec<u8> {
            (0..12)
                .flat_map(|index| {
                    if covered.contains(&index) {
                        [255, 0, 0]
                    } else {
                        [0; 3]
                    }
                })
                .collect()
        };
        let ring = expected(&[0, 1, 2, 4, 6, 8, 9, 10]);
        assert_eq!(preview(&axial)?.1, ring);
        // On patient x=1.6, the chord runs from y=0 to y=1.6 at z=0.
        // The sagittal origin is z=-0.8. Only row 1 columns 0 and 1 draw.
        assert_eq!(preview(&sagittal)?.1, expected(&[4, 5]));
        let (clear, untouched) = preview(&parallel)?;
        assert!(clear.contains("X-Ocelli-Channels: 1"));
        assert_eq!(untouched, [0; 12]);
        assert!(
            request(rev, &wrong, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-source")
        );
        assert!(
            request(rev, &xor, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-contour")
        );
        assert!(
            request(rev, &nonplanar, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-contour")
        );
        assert!(
            request(rev, &repeated, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-contour")
        );
        assert!(
            request(rev, &retraced, "outline")?
                .0
                .contains("X-Ocelli-Error: seg-contour")
        );
        // This replacement lists only the coincident source plane. A
        // transverse cut cannot account for the named topology refusal.
        let (crossed_head, _) = exchange(
            &viewer,
            "/overlay/acquired",
            &page_head,
            format!("select {rev} {crossed} outline\n{axial} 0").as_bytes(),
        )?;
        assert!(crossed_head.contains("X-Ocelli-Error: seg-contour"));
        assert_eq!(preview(&axial)?.1, ring);
        assert_eq!(preview(&sagittal)?.1, expected(&[4, 5]));
        Ok(())
    }

    #[test]
    fn acquired_overlay_wire_blends_only_the_accepted_revision_after_the_presentation_mask()
    -> Result<(), String> {
        native_wire_contract(&Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        }))?;
        native_wire_contract(&Viewer::server(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        }))
    }
}
