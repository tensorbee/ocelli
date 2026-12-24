//! The native acquired editor's source registration, transactions and preview.
use std::mem::size_of;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::SystemTime;

use ocelli_compute::{GrowError, Region, classify, grow_cpu};
use ocelli_core::{Canvas, Pt};
use ocelli_dicom::{
    BinarySegExport, BinarySegExportFrame, BinarySegExportSegment, BinarySegWriteError,
    positions_coincide, write_binary_seg,
};
use ocelli_seg::{
    Brush, BrushShape, IndexPoint, LabelColourLut, LabelGrid, LabelStyle, Rgba8, ScissorShape,
    SegmentLabel, ThresholdRoi, ThresholdShape, cut_scissor, edit_labelmap_with_contour,
    flood_fill, interpolate_labelmap, label_segment, paint_fill, present_labelmap, segment_at,
    stamp_brush, threshold_roi_masked,
};
use ocelli_viewport::{
    link::{PLANE_EPSILON, locate_on_plane},
    view::{Radians, View, Zoom},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::held::{FileId, InflightCharge, PageToken, Viewer};
use crate::segmentation::{
    AcquiredSegFrame, BasePreview, Budget, ExportSource, NativeSegError, SegReply, SourceFrame,
    composite_rgba, editing_colour, load_edit_sources, prepare_labelmap, revision,
};

pub(crate) const DEFAULT_EDIT_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const REQUEST_MAX: usize = 256 * 1024;
const FRAME_MAX: usize = 4096;
const GESTURE_MAX: usize = 256;
const HISTORY_MAX: usize = 50;
const DEFAULT_STYLE: LabelStyle = LabelStyle {
    fill: true,
    outline: false,
};
const PALETTE: [[u16; 3]; 4] = [
    [65535, 32896, 32896],
    [55200, 23500, 40000],
    [44500, 40500, 47000],
    [47000, 39000, 21000],
];

#[derive(Debug, thiserror::Error)]
pub(crate) enum EditError {
    #[error("the edit request is invalid")]
    Request,
    #[error("the edit does not match the current source")]
    Source,
    #[error("the edit names a stale revision or source generation")]
    Stale,
    #[error("the requested history step is unavailable")]
    History,
    #[error("the edit exceeds the working-set budget")]
    Budget,
    #[error("this action needs an admitted acquired frame")]
    Mode,
    #[error("the source cannot supply a consistent scalar modality unit")]
    Modality,
    #[error("the requested label operation was refused")]
    Operation,
    #[error("the canvas position is outside the selected image grid")]
    Bounds,
    #[error("the source slices do not share an aligned, evenly spaced patient grid")]
    CrossSliceGeometry,
    #[error("the fill seed is outside the selected image grid")]
    Seed,
    #[error("Choose a seed inside the thresholds, outside padding and outside other segments.")]
    GrowSeed,
    #[error(
        "Region growing requires finite modality values and a minimum no greater than the maximum."
    )]
    GrowRange,
    #[error("the contour provider refused the polygon ({0:?})")]
    Polygon(ocelli_seg::ContourEditError),
    #[error("the threshold provider refused the span or frame ({0:?})")]
    Threshold(ocelli_seg::ThresholdError),
    #[error(transparent)]
    Overlay(#[from] NativeSegError),
    #[error(transparent)]
    Export(#[from] BinarySegWriteError),
}

impl EditError {
    pub(crate) fn disposition(&self) -> (u16, &'static str) {
        match self {
            Self::Request => (400, "seg-request"),
            Self::Mode => (400, "seg-mode"),
            Self::Source => (400, "seg-source"),
            Self::Stale => (409, "seg-stale"),
            Self::History => (409, "seg-history"),
            Self::Budget => (413, "seg-budget"),
            Self::Modality => (400, "seg-modality"),
            Self::Operation => (400, "seg-operation"),
            Self::Bounds => (400, "seg-edit-bounds"),
            Self::CrossSliceGeometry => (400, "seg-edit-cross-slice-geometry"),
            Self::GrowSeed => (400, "seg-grow-seed"),
            Self::GrowRange => (400, "seg-grow-range"),
            Self::Seed => (400, "seg-edit-seed"),
            Self::Polygon(_) => (400, "seg-edit-polygon"),
            Self::Threshold(_) => (400, "seg-edit-threshold"),
            Self::Overlay(NativeSegError::Budget | NativeSegError::Allocation) => {
                (413, "seg-budget")
            }
            Self::Overlay(NativeSegError::Stale) => (409, "seg-stale"),
            Self::Overlay(NativeSegError::Gone) => (410, "seg-gone"),
            Self::Overlay(NativeSegError::Colour) => (400, "seg-colour"),
            Self::Overlay(_) => (400, "seg-source"),
            Self::Export(reason) => match reason {
                BinarySegWriteError::Budget => (413, "seg-export-budget"),
                BinarySegWriteError::Empty => (400, "seg-export-empty"),
                BinarySegWriteError::MissingColour { .. } => (400, "seg-export-missing-colour"),
                BinarySegWriteError::Identity => (400, "seg-export-source-identity"),
                BinarySegWriteError::FrameOfReference => (400, "seg-export-frame-of-reference"),
                BinarySegWriteError::Geometry => (400, "seg-export-geometry"),
                BinarySegWriteError::Segment => (400, "seg-export-segment"),
                BinarySegWriteError::LossHistory => (400, "seg-export-source-loss-history"),
                BinarySegWriteError::ContentTime => (400, "seg-export-content-time"),
                BinarySegWriteError::Provenance => (400, "seg-export-provenance"),
            },
        }
    }
}

type Result<T> = std::result::Result<T, EditError>;

#[derive(Clone, Copy)]
struct ReplyFacts {
    revision: u64,
    covered: u32,
    changed: u32,
    selected: u16,
    committed: bool,
}

impl ReplyFacts {
    fn json(self, duplicate: bool) -> Vec<u8> {
        json!({
            "revision": self.revision.to_string(), "covered": self.covered, "changed": self.changed,
            "selected": self.selected, "duplicate": duplicate, "history": self.committed,
        })
        .to_string()
        .into_bytes()
    }
}

struct Receipt {
    token: u64,
    fingerprint: [u8; 32],
    reply: ReplyFacts,
}

struct Address<'a> {
    series: &'a str,
    generation: u64,
    revision: u64,
    frame: AcquiredSegFrame,
}

impl<'a> Address<'a> {
    fn read(data: &'a Value) -> Result<Self> {
        let series = data
            .get("series")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty() && text.len() <= 256)
            .ok_or(EditError::Request)?;
        data.get("cell")
            .and_then(Value::as_u64)
            .filter(|cell| *cell < 64)
            .ok_or(EditError::Request)?;
        Ok(Self {
            series,
            generation: number(data, "generation")?,
            revision: number(data, "revision")?,
            frame: frame(data.get("frame").ok_or(EditError::Request)?)?,
        })
    }
}

fn number(data: &Value, field: &str) -> Result<u64> {
    data.get(field)
        .and_then(Value::as_str)
        .and_then(revision)
        .ok_or(EditError::Request)
}

fn frame(data: &Value) -> Result<AcquiredSegFrame> {
    let file = data
        .get("file")
        .and_then(Value::as_str)
        .and_then(FileId::parse)
        .ok_or(EditError::Request)?;
    let frame = data
        .get("frame")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or(EditError::Request)?;
    Ok(AcquiredSegFrame { file, frame })
}

fn finite(data: &Value, field: &str) -> Result<f64> {
    data.get(field)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .ok_or(EditError::Request)
}

fn point(data: &Value) -> Result<[f64; 2]> {
    let Some([x, y]) = data.as_array().map(Vec::as_slice) else {
        return Err(EditError::Request);
    };
    match (x.as_f64(), y.as_f64()) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok([x, y]),
        _ => Err(EditError::Request),
    }
}

fn segment(action: &Value) -> Result<u16> {
    action
        .get("segment")
        .and_then(Value::as_u64)
        .and_then(|number| u16::try_from(number).ok())
        .filter(|number| *number != 0)
        .ok_or(EditError::Request)
}

fn source_view(data: &Value, source: &SourceFrame) -> Result<View> {
    let width = finite(data, "width")?;
    let height = finite(data, "height")?;
    let zoom = finite(data, "zoom")?;
    if width <= 0.0 || height <= 0.0 || zoom <= 0.0 {
        return Err(EditError::Request);
    }
    let plane = source.geometry.plane();
    let spacing = plane.spacing();
    let dimensions = plane.dimensions();
    let mut view = View::new();
    view.set_spacing(spacing.column_mm(), spacing.row_mm());
    view.set_rotation(Radians::new(finite(data, "rotation")?.to_radians()));
    view.set_flip_horizontal(
        data.get("flipH")
            .and_then(Value::as_bool)
            .ok_or(EditError::Request)?,
    );
    view.set_flip_vertical(
        data.get("flipV")
            .and_then(Value::as_bool)
            .ok_or(EditError::Request)?,
    );
    view.fit(width, height, dimensions.columns(), dimensions.rows());
    view.set_zoom(Zoom::new(zoom));
    view.set_pan(Pt::<Canvas>::new(
        finite(data, "panX")?,
        finite(data, "panY")?,
        0.0,
    ))
    .map_err(|_| EditError::Request)?;
    Ok(view)
}

struct IndexMap<'a> {
    view: View,
    display: &'a SourceFrame,
    target: &'a SourceFrame,
}

impl IndexMap<'_> {
    fn at(&self, [x, y]: [f64; 2]) -> Result<IndexPoint> {
        let world = self
            .view
            .canvas_to_world(&self.display.geometry.plane())
            .map_err(|_| EditError::Source)?
            .apply(Pt::<Canvas>::new(x, y, 0.0));
        let point =
            locate_on_plane(world, &self.target.geometry.plane()).map_err(|_| EditError::Source)?;
        let dims = self.target.geometry.plane().dimensions();
        let mut index = IndexPoint {
            x: point.column,
            y: point.row,
        };
        if std::ptr::eq(self.display, self.target) {
            // Inverting an oblique patient affine can move a mathematically
            // exact centre off an inclusive brush boundary. Only recover a
            // centre when its forward CSS coordinates are exactly the input.
            let [cx, cy] = [index.x.round(), index.y.round()];
            let (canvas_x, canvas_y) =
                self.view
                    .image_to_canvas(cx + 0.5, cy + 0.5, dims.columns(), dims.rows());
            if (canvas_x.to_bits(), canvas_y.to_bits()) == (x.to_bits(), y.to_bits()) {
                index = IndexPoint { x: cx, y: cy };
            }
        }
        if index.x < -0.5
            || index.y < -0.5
            || index.x >= f64::from(dims.columns()) - 0.5
            || index.y >= f64::from(dims.rows()) - 0.5
        {
            return Err(EditError::Bounds);
        }
        Ok(index)
    }
}

#[cfg(test)]
pub(crate) fn projected_index(
    display: &SourceFrame,
    target: &SourceFrame,
    view: &Value,
    point: [f64; 2],
) -> Result<(u32, u32)> {
    let map = IndexMap {
        view: source_view(view, display)?,
        display,
        target,
    };
    let at = map.at(point)?;
    Ok((coordinate(at.x), coordinate(at.y)))
}

struct Paint {
    name: SegmentLabel,
    cielab: Option<[u16; 3]>,
}

struct Run {
    frame: usize,
    start: usize,
    len: usize,
    before: u16,
    after: u16,
}

enum Delta {
    Pixels(Vec<Run>),
    // Own the alternate state. Undo/redo swaps it with the live entry.
    Segment { number: u16, other: Option<Paint> },
}

impl Delta {
    fn bytes(&self) -> usize {
        match self {
            Self::Pixels(runs) => runs.capacity().saturating_mul(size_of::<Run>()),
            Self::Segment { other, .. } => {
                other.as_ref().map_or(0, |paint| paint.name.text.capacity())
            }
        }
    }

    fn apply(&mut self, session: &mut Session, undo: bool) -> Result<u32> {
        match self {
            Self::Pixels(runs) => {
                let mut count = 0_u32;
                for run in runs {
                    let samples = session
                        .grids
                        .get_mut(run.frame)
                        .and_then(|grid| grid.indices.get_mut(run.start..run.start + run.len))
                        .ok_or(EditError::Operation)?;
                    samples.fill(if undo { run.before } else { run.after });
                    count = count
                        .saturating_add(u32::try_from(run.len).map_err(|_| EditError::Budget)?);
                }
                Ok(count)
            }
            Self::Segment { number, other } => {
                *other = session.replace_paint(*number, other.take());
                Ok(0)
            }
        }
    }
}

struct Session {
    page: PageToken,
    series: String,
    generation: u64,
    revision: u64,
    created: SystemTime,
    sources: Vec<SourceFrame>,
    derivation: Vec<(AcquiredSegFrame, ExportSource)>,
    grids: Vec<LabelGrid>,
    paints: Vec<Paint>,
    undo: Vec<Delta>,
    redo: Vec<Delta>,
    latest: Option<Receipt>,
    style: LabelStyle,
    cross_slice_grid: bool,
}

impl Session {
    fn bytes(&self) -> usize {
        self.series
            .capacity()
            .saturating_add(
                self.sources
                    .capacity()
                    .saturating_mul(size_of::<SourceFrame>()),
            )
            .saturating_add(
                self.sources
                    .iter()
                    .map(|source| {
                        source.sop_class.capacity()
                            + source.sop_instance.capacity()
                            + source.reference_system.capacity()
                    })
                    .sum::<usize>(),
            )
            .saturating_add(
                self.derivation
                    .capacity()
                    .saturating_mul(size_of::<(AcquiredSegFrame, ExportSource)>()),
            )
            .saturating_add(
                self.derivation
                    .iter()
                    .map(|(_, record)| record.strings_bytes())
                    .sum::<usize>(),
            )
            .saturating_add(self.grids.capacity().saturating_mul(size_of::<LabelGrid>()))
            .saturating_add(self.sample_bytes())
            .saturating_add(self.paints.capacity().saturating_mul(size_of::<Paint>()))
            .saturating_add(
                self.paints
                    .iter()
                    .map(|paint| paint.name.text.capacity())
                    .sum::<usize>(),
            )
            .saturating_add(
                (self.undo.capacity() + self.redo.capacity()).saturating_mul(size_of::<Delta>()),
            )
            .saturating_add(
                self.undo
                    .iter()
                    .chain(&self.redo)
                    .map(Delta::bytes)
                    .sum::<usize>(),
            )
    }

    fn sample_bytes(&self) -> usize {
        self.grids
            .iter()
            .map(|grid| grid.indices.capacity().saturating_mul(size_of::<u16>()))
            .sum()
    }

    fn position(&self, frame: AcquiredSegFrame) -> Result<usize> {
        self.sources
            .iter()
            .position(|source| source.selection == frame)
            .ok_or(EditError::Source)
    }

    fn live(&self, check: &mut dyn FnMut((FileId, Option<u32>)) -> bool) -> bool {
        self.sources
            .iter()
            .all(|source| check((source.selection.file, Some(source.selection.frame))))
    }

    fn derivation(&self, frame: AcquiredSegFrame) -> Result<&ExportSource> {
        self.derivation
            .binary_search_by_key(&frame, |(selection, _)| *selection)
            .ok()
            .and_then(|index| self.derivation.get(index))
            .map(|(_, evidence)| evidence)
            .ok_or(EditError::Source)
    }

    fn replace_paint(&mut self, number: u16, value: Option<Paint>) -> Option<Paint> {
        let index = self
            .paints
            .iter()
            .position(|entry| entry.name.segment == number);
        match (index, value) {
            (Some(index), Some(paint)) => self
                .paints
                .get_mut(index)
                .map(|old| std::mem::replace(old, paint)),
            (Some(index), None) => Some(self.paints.swap_remove(index)),
            (None, Some(paint)) => {
                self.paints.push(paint);
                None
            }
            (None, None) => None,
        }
    }

    fn colour(&self, number: u16) -> Option<[u16; 3]> {
        self.paints
            .iter()
            .find(|paint| paint.name.segment == number)
            .map_or_else(
                || {
                    PALETTE
                        .get((usize::from(number).saturating_sub(1)) % PALETTE.len())
                        .copied()
                },
                |paint| paint.cielab,
            )
    }
}

pub(crate) struct ExportReply {
    pub(crate) bytes: Vec<u8>,
    pub(crate) skipped: String,
    pub(crate) mapping: String,
    pub(crate) missing_colour: bool,
    pub(crate) reservation: InflightCharge,
    pub(crate) inflight: InflightCharge,
}

// Decimal lists are convenient in ordinary assemblies. The dense fallback
// covers the entire u16 space in 16 KiB and derives contiguous output labels
// from the ascending set bits. Both representations retain exact source IDs.
fn export_header(ids: &[u16], mapping: bool, space: &mut Budget) -> Result<String> {
    use std::fmt::Write as _;
    let single = if mapping { 12 } else { 6 };
    let decimal_bound = ids.len().checked_mul(single).ok_or(EditError::Budget)?;
    if decimal_bound <= 4096 {
        let mut result = String::new();
        result
            .try_reserve_exact(decimal_bound)
            .map_err(|_| EditError::Budget)?;
        space.take(result.capacity())?;
        for (index, id) in ids.iter().enumerate() {
            if index > 0 {
                result.push(',');
            }
            if mapping {
                write!(result, "{id}:{}", index + 1).map_err(|_| EditError::Budget)?;
            } else {
                write!(result, "{id}").map_err(|_| EditError::Budget)?;
            }
        }
        return Ok(result);
    }
    let last = usize::from(*ids.last().ok_or(EditError::Source)?);
    let mut bits = space.vec(last.div_ceil(8))?;
    bits.resize(last.div_ceil(8), 0_u8);
    for &id in ids {
        let offset = usize::from(id.checked_sub(1).ok_or(EditError::Source)?);
        let byte = bits.get_mut(offset / 8).ok_or(EditError::Source)?;
        *byte |= 1_u8 << (offset % 8);
    }
    let mut result = String::new();
    result
        .try_reserve_exact(5 + 2 * bits.len())
        .map_err(|_| EditError::Budget)?;
    space.take(result.capacity())?;
    result.push_str("bits:");
    for byte in bits {
        write!(result, "{byte:02x}").map_err(|_| EditError::Budget)?;
    }
    Ok(result)
}

pub(crate) struct EditSessions {
    budget: usize,
    sessions: Vec<Session>,
    revision: u64,
    replies: Arc<AtomicUsize>,
}

impl EditSessions {
    pub(crate) fn new(budget: usize) -> Self {
        Self {
            budget,
            sessions: Vec::new(),
            revision: 0,
            replies: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub(crate) fn release_forgotten(&mut self, viewer: &Viewer) {
        self.sessions.retain(|session| {
            viewer.with_posted_seg_files(Some(session.page), |live| session.live(live))
        });
    }

    #[cfg(test)]
    pub(crate) fn used_bytes_for_test(&self) -> Result<usize> {
        Ok(self.budget - self.space()?.0)
    }

    fn space(&self) -> Result<Budget> {
        let mut space = Budget(self.budget);
        space.take(self.replies.load(Ordering::Relaxed))?;
        space.items::<Session>(self.sessions.capacity())?;
        for session in &self.sessions {
            space.take(session.bytes())?;
        }
        Ok(space)
    }

    pub(crate) fn edit(
        &mut self,
        viewer: &Viewer,
        page: PageToken,
        body: &[u8],
        scalar: impl FnMut(AcquiredSegFrame, &mut Budget) -> Result<ThresholdInput>,
    ) -> Result<Vec<u8>> {
        self.release_forgotten(viewer);
        let data: Value = serde_json::from_slice(body).map_err(|_| EditError::Request)?;
        let address = Address::read(&data)?;
        let token = number(&data, "token")?;
        if token == 0 || address.generation == 0 {
            return Err(EditError::Request);
        }
        let action = data.get("action").ok_or(EditError::Request)?;
        let kind = action
            .get("kind")
            .and_then(Value::as_str)
            .ok_or(EditError::Request)?;
        let existing = self
            .sessions
            .iter()
            .position(|session| session.page == page && session.series == address.series);
        if let Some(previous) = existing.and_then(|index| self.sessions.get(index)) {
            if previous.generation > address.generation {
                return Err(EditError::Stale);
            }
            if previous.generation == address.generation {
                return self.edit_existing(
                    viewer,
                    existing.ok_or(EditError::Stale)?,
                    &address,
                    &data,
                    kind,
                    action,
                    token,
                    Sha256::digest(body).into(),
                    scalar,
                );
            }
        }
        if address.revision != 0 {
            return Err(EditError::Stale);
        }
        if matches!(kind, "undo" | "redo" | "discard-redo") {
            return Err(EditError::History);
        }
        let mut space = self.space()?;
        let mut candidate = prepare_session(viewer, page, &address, &data, &mut space)?;
        let next = self.revision.checked_add(1).ok_or(EditError::Budget)?;
        let pending = plan_edit(
            &mut candidate,
            &address,
            &data,
            kind,
            action,
            &mut space,
            scalar,
        )?;
        if self.sessions.len() == self.sessions.capacity() && existing.is_none() {
            space.items::<Session>(1)?;
            self.sessions
                .try_reserve_exact(1)
                .map_err(|_| EditError::Budget)?;
        }
        viewer.with_posted_seg_files(Some(page), |live| {
            if !candidate.live(live) {
                return Err(EditError::Stale);
            }
            let reply = commit(
                &mut candidate,
                pending,
                next,
                token,
                Sha256::digest(body).into(),
            )?;
            if let Some(slot) = existing.and_then(|index| self.sessions.get_mut(index)) {
                *slot = candidate;
            } else {
                self.sessions.push(candidate);
            }
            self.revision = next;
            Ok(reply.json(false))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn edit_existing(
        &mut self,
        viewer: &Viewer,
        index: usize,
        address: &Address<'_>,
        data: &Value,
        kind: &str,
        action: &Value,
        token: u64,
        fingerprint: [u8; 32],
        scalar: impl FnMut(AcquiredSegFrame, &mut Budget) -> Result<ThresholdInput>,
    ) -> Result<Vec<u8>> {
        let mut space = self.space()?;
        let next = self.revision.checked_add(1).ok_or(EditError::Budget)?;
        let session = self.sessions.get_mut(index).ok_or(EditError::Stale)?;
        session.position(address.frame)?;
        if let Some(previous) = &session.latest {
            if token == previous.token && fingerprint == previous.fingerprint {
                return Ok(previous.reply.json(true));
            }
            if token <= previous.token {
                return Err(EditError::Stale);
            }
        }
        if session.revision != address.revision {
            return Err(EditError::Stale);
        }
        let pending = plan_edit(session, address, data, kind, action, &mut space, scalar)?;
        viewer.with_posted_seg_files(Some(session.page), |live| {
            if !session.live(live) {
                return Err(EditError::Stale);
            }
            let reply = commit(session, pending, next, token, fingerprint)?;
            self.revision = next;
            Ok(reply.json(false))
        })
    }

    pub(crate) fn export(
        &self,
        viewer: &Viewer,
        page: PageToken,
        body: &[u8],
    ) -> Result<ExportReply> {
        let mut space = self.space()?;
        space.take(body.len())?;
        let data: Value = serde_json::from_slice(body).map_err(|_| EditError::Request)?;
        let address = Address::read(&data)?;
        let session = self
            .sessions
            .iter()
            .find(|session| {
                session.page == page
                    && session.series == address.series
                    && session.generation == address.generation
                    && session.revision == address.revision
            })
            .ok_or(EditError::Stale)?;
        session.position(address.frame)?;
        if !viewer.with_posted_seg_files(Some(page), |live| session.live(live)) {
            return Err(EditError::Stale);
        }
        let first = session.sources.first().ok_or(EditError::Source)?;
        let base = session.derivation(first.selection)?.borrow();
        let mut frames = space.vec(session.sources.len())?;
        let (mut lossy, mut ratio, mut method) = (false, None, None);
        let mut max = 0_u16;
        for (source, grid) in session.sources.iter().zip(&session.grids) {
            let number = grid.indices.iter().copied().max().unwrap_or(0);
            if number == 0 {
                continue;
            }
            max = max.max(number);
            let meta = session.derivation(source.selection)?;
            if grid
                .indices
                .iter()
                .any(|&number| number != 0 && session.colour(number).is_some())
            {
                // PS3.3 C.8.20.2.2 requires 01 if any emitted source frame
                // had lossy compression. C.7.6.1.1.5 reserves multivalues
                // for successive steps, so parallel histories may not be
                // concatenated into an invented series of transcodes.
                lossy |= meta.lossy.ok_or(BinarySegWriteError::LossHistory)?;
                for (retained, declared) in [
                    (&mut ratio, meta.ratio.as_deref()),
                    (&mut method, meta.method.as_deref()),
                ] {
                    if let Some(value) = declared
                        && *retained.get_or_insert(value) != value
                    {
                        return Err(BinarySegWriteError::LossHistory.into());
                    }
                }
            }
            frames.push(BinarySegExportFrame {
                geometry: &source.geometry,
                frame_of_reference_uid: &source.reference_system,
                sop_class_uid: &source.sop_class,
                sop_instance_uid: &source.sop_instance,
                frame_number: meta.explicit_frames.then_some(source.frame_number),
                labels: &grid.indices,
            });
        }
        if frames.is_empty() {
            return Err(BinarySegWriteError::Empty.into());
        }
        let mut populated = space.vec(usize::from(max) + 1)?;
        populated.resize(usize::from(max) + 1, false);
        for number in frames.iter().flat_map(|frame| frame.labels) {
            *populated
                .get_mut(usize::from(*number))
                .ok_or(EditError::Source)? = true;
        }
        let numbers = || {
            (1..=max)
                .zip(populated.iter().skip(1))
                .filter_map(|(number, &present)| present.then_some(number))
        };
        let count = numbers().count();
        let mut names = space.vec(count)?;
        for number in numbers() {
            let mut label = space.string("Segment 00000")?;
            label.truncate(8);
            use std::fmt::Write as _;
            write!(label, "{number}").map_err(|_| EditError::Budget)?;
            names.push(label);
        }
        let mut segments = space.vec(count)?;
        for (number, default) in numbers().zip(&names) {
            let label = session
                .paints
                .iter()
                .find(|paint| paint.name.segment == number)
                .map_or(default.as_str(), |paint| paint.name.text.as_str());
            segments.push(BinarySegExportSegment {
                number,
                label,
                cielab: session.colour(number),
            });
        }
        let created = session.created;
        let [sop, series, dimension] = [1_u8, 2, 3].map(|role| {
            let mut sha = Sha256::new();
            sha.update(b"ocelli-derived-seg");
            sha.update(address.frame.file.generation.to_be_bytes());
            sha.update(address.revision.to_be_bytes());
            sha.update(
                created
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
                    .to_be_bytes(),
            );
            sha.update([role]);
            let digest: [u8; 32] = sha.finalize().into();
            let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, ..] = digest;
            format!(
                "2.25.{}",
                u128::from_be_bytes([a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p])
            )
        });
        for uid in [&sop, &series, &dimension] {
            space.take(uid.capacity())?;
        }
        let report = write_binary_seg(
            &BinarySegExport {
                study_instance_uid: base.study,
                source_series_instance_uid: base.series,
                sop_instance_uid: &sop,
                series_instance_uid: &series,
                dimension_organization_uid: &dimension,
                content_created_at: created,
                source_lossy: lossy,
                source_lossy_ratio: ratio,
                source_lossy_method: method,
                segments: &segments,
                frames: &frames,
            },
            space.0,
        );
        let (bytes, skipped_ids, segment_numbers, missing_colour) = match report {
            Ok(report) => (
                report.bytes,
                report.skipped_segments,
                report.segment_numbers,
                false,
            ),
            Err(BinarySegWriteError::MissingColour { skipped_segments }) => {
                (Vec::new(), skipped_segments, Vec::new(), true)
            }
            Err(error) => return Err(error.into()),
        };
        space.take(bytes.capacity())?;
        space.items::<u16>(skipped_ids.capacity())?;
        space.items::<(u16, u16)>(segment_numbers.capacity())?;
        let mut mapped_ids = space.vec(segment_numbers.len())?;
        for (index, (id, written)) in segment_numbers.into_iter().enumerate() {
            if usize::from(written) != index + 1 {
                return Err(EditError::Source);
            }
            mapped_ids.push(id);
        }
        let skipped = export_header(&skipped_ids, false, &mut space)?;
        let mapping = export_header(&mapped_ids, true, &mut space)?;
        let charge = bytes
            .capacity()
            .checked_add(skipped.capacity())
            .and_then(|size| size.checked_add(mapping.capacity()))
            .ok_or(EditError::Budget)?;
        if !viewer.with_posted_seg_files(Some(page), |live| session.live(live)) {
            return Err(EditError::Stale);
        }
        Ok(ExportReply {
            bytes,
            skipped,
            mapping,
            missing_colour,
            reservation: InflightCharge::new(Arc::clone(&self.replies), charge)
                .map_err(|_| EditError::Budget)?,
            inflight: InflightCharge::new(viewer.inflight_counter(), charge)
                .map_err(|_| EditError::Budget)?,
        })
    }

    pub(crate) fn draw(
        &self,
        viewer: &Viewer,
        page: PageToken,
        revision: u64,
        frame: AcquiredSegFrame,
        base: BasePreview<'_>,
    ) -> Result<Option<SegReply>> {
        let session = self
            .sessions
            .iter()
            .find(|session| session.page == page && session.revision == revision)
            .ok_or(EditError::Stale)?;
        let grid = session
            .grids
            .get(session.position(frame)?)
            .ok_or(EditError::Source)?;
        if (grid.width, grid.height) != (base.width, base.height) {
            return Err(EditError::Source);
        }
        if !viewer.with_posted_seg_files(Some(page), |live| session.live(live)) {
            return Err(EditError::Stale);
        }
        let max = grid.indices.iter().copied().max().unwrap_or(0);
        if max == 0 {
            return Ok(None);
        }
        let mut space = self.space()?;
        space.take(base.bytes.len())?;
        let mut colours = space.vec(usize::from(max))?;
        for number in 1..=max {
            colours.push(session.colour(number).map_or(
                Rgba8 {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                editing_colour,
            ));
        }
        let lut = LabelColourLut::from_segment_one(colours);
        let pixels = grid.indices.len().checked_mul(4).ok_or(EditError::Budget)?;
        let mut rgba = space.vec(pixels)?;
        rgba.resize(pixels, 0);
        present_labelmap(grid, &lut, session.style, &mut rgba).map_err(|_| EditError::Operation)?;
        let bytes = composite_rgba(&rgba, base, &mut space)?;
        let reservation = InflightCharge::new(Arc::clone(&self.replies), bytes.capacity())
            .map_err(|_| EditError::Budget)?;
        let inflight = InflightCharge::new(viewer.inflight_counter(), bytes.capacity())
            .map_err(|_| EditError::Budget)?;
        Ok(Some(SegReply {
            bytes,
            reservation,
            inflight,
        }))
    }
}

fn prepare_session(
    viewer: &Viewer,
    page: PageToken,
    address: &Address<'_>,
    data: &Value,
    space: &mut Budget,
) -> Result<Session> {
    let declared = data
        .get("sources")
        .and_then(Value::as_array)
        .filter(|sources| !sources.is_empty() && sources.len() <= FRAME_MAX)
        .ok_or(EditError::Source)?;
    let mut selected = space.vec(declared.len())?;
    for source in declared {
        selected.push(frame(source)?);
    }
    if !viewer.with_posted_seg_files(Some(page), |live| {
        selected.iter().all(|s| live((s.file, Some(s.frame))))
    }) {
        return Err(EditError::Source);
    }
    let (mut sources, mut derivation) = load_edit_sources(viewer, &selected, space)?;
    derivation.sort_unstable_by_key(|(selection, _)| *selection);
    let (_, expected) = derivation.first().ok_or(EditError::Source)?;
    if address.series.strip_prefix("uid:") != Some(expected.series.as_str()) {
        return Err(EditError::Source);
    }
    for group in derivation.chunk_by(|(first, _), (next, _)| first.file == next.file) {
        let (_, first) = group.first().ok_or(EditError::Source)?;
        if group.len() != first.frames
            || first.study != expected.study
            || first.series != expected.series
        {
            return Err(EditError::Source);
        }
    }
    let first = sources.first().ok_or(EditError::Source)?;
    let first_plane = first.geometry.plane();
    let normal = first_plane.slice_normal();
    let dims = first_plane.dimensions();
    let span_x = f64::from(dims.columns() - 1) * first_plane.spacing().column_mm();
    let span_y = f64::from(dims.rows() - 1) * first_plane.spacing().row_mm();
    let mut cross_slice_grid = true;
    for source in &sources {
        let plane = source.geometry.plane();
        let row_change = plane.orientation().row() - first_plane.orientation().row();
        let column_change = plane.orientation().column() - first_plane.orientation().column();
        if source.reference_system != first.reference_system
            || plane.dimensions() != dims
            || plane.spacing() != first_plane.spacing()
            || row_change.length() > PLANE_EPSILON
            || column_change.length() > PLANE_EPSILON
            || !plane.position_vector().dot(normal).is_finite()
        {
            return Err(EditError::Source);
        }
        let patient_offset = plane.position_vector() - first_plane.position_vector();
        let in_plane_offset = patient_offset - normal * patient_offset.dot(normal);
        let x_edge = row_change * span_x;
        let y_edge = column_change * span_y;
        // These are the four corners of the source-centre lattice after
        // removing only the through-plane translation. An ordinal kernel
        // can share XY only when all four corresponding centres agree.
        cross_slice_grid &= [
            in_plane_offset,
            in_plane_offset + x_edge,
            in_plane_offset + y_edge,
            in_plane_offset + x_edge + y_edge,
        ]
        .into_iter()
        .all(|offset| positions_coincide(offset.length(), 0.0));
    }
    let depth = |source: &SourceFrame| source.geometry.plane().position_vector().dot(normal);
    sources.sort_unstable_by(|left, right| depth(left).total_cmp(&depth(right)));
    let mut step = None::<f64>;
    for pair in sources.windows(2) {
        if let [first, second] = pair {
            let gap = depth(second) - depth(first);
            if !gap.is_finite() || gap <= 0.0 {
                return Err(EditError::Source);
            }
            let expected = *step.get_or_insert(gap);
            cross_slice_grid &= (gap - expected).abs() <= PLANE_EPSILON;
        }
    }
    let length = usize::try_from(u64::from(dims.columns()) * u64::from(dims.rows()))
        .map_err(|_| EditError::Budget)?;
    let mut grids = space.vec(sources.len())?;
    let mut paints = Vec::new();
    let overlay = match data.get("seedRevision") {
        Some(value) if !value.is_null() => Some(
            value
                .as_str()
                .and_then(revision)
                .ok_or(EditError::Request)?,
        ),
        _ => None,
    };
    let mut f251 = viewer.acquired_seg();
    let seed = overlay
        .map(|revision| f251.selection(viewer, page, revision, address.frame))
        .transpose()?;
    if let Some(seed) = seed {
        let segments = seed.binary_segments().ok_or(EditError::Mode)?;
        paints = space.vec(segments.len())?;
        for segment in segments {
            paints.push(Paint {
                name: SegmentLabel {
                    segment: segment.number,
                    text: space.string(&segment.label)?,
                },
                cielab: segment.recommended_cielab,
            });
        }
    }
    for source in &sources {
        let seeded = seed
            .map(|candidate| {
                prepare_labelmap(
                    candidate,
                    source.selection,
                    dims.columns(),
                    dims.rows(),
                    space,
                )
            })
            .transpose()?
            .flatten();
        if let Some(grid) = seeded {
            grids.push(grid);
        } else {
            let mut indices = space.vec(length)?;
            indices.resize(length, 0);
            grids.push(LabelGrid {
                width: dims.columns(),
                height: dims.rows(),
                indices,
            });
        }
    }
    let session = Session {
        page,
        series: space.string(address.series)?,
        generation: address.generation,
        revision: 0,
        created: SystemTime::now(),
        sources,
        derivation,
        grids,
        paints,
        undo: space.vec(HISTORY_MAX)?,
        redo: space.vec(HISTORY_MAX)?,
        latest: None,
        style: DEFAULT_STYLE,
        cross_slice_grid,
    };
    session.position(address.frame)?;
    Ok(session)
}

pub(crate) struct ThresholdInput {
    pub(crate) values: Vec<f64>,
    pub(crate) eligible: Vec<bool>,
}

enum Pending {
    Pixels {
        delta: Delta,
        covered: u32,
        changed: u32,
        selected: u16,
    },
    Label {
        number: u16,
        paint: Paint,
    },
    Select(u16),
    Undo,
    Redo,
    DiscardRedo,
}

fn brush_points(
    action: &Value,
    map: &IndexMap<'_>,
    budget: &mut Budget,
) -> Result<Vec<IndexPoint>> {
    if let Some(values) = action.get("points").and_then(Value::as_array) {
        if values.is_empty() || values.len() > GESTURE_MAX {
            return Err(EditError::Request);
        }
        let mut output = budget.vec(values.len())?;
        for value in values {
            output.push(map.at(point(value)?)?);
        }
        Ok(output)
    } else {
        let mut output = budget.vec(1)?;
        output.push(action_point(action, "point", map)?);
        Ok(output)
    }
}

fn action_point(action: &Value, field: &str, map: &IndexMap<'_>) -> Result<IndexPoint> {
    map.at(point(action.get(field).ok_or(EditError::Request)?)?)
}

fn alloc_candidate(grids: &[LabelGrid], budget: &mut Budget) -> Result<Vec<LabelGrid>> {
    let mut candidate = budget.vec(grids.len())?;
    for grid in grids {
        let mut indices = budget.vec(grid.indices.len())?;
        indices.extend_from_slice(&grid.indices);
        candidate.push(LabelGrid {
            width: grid.width,
            height: grid.height,
            indices,
        });
    }
    Ok(candidate)
}

// These providers start their small non-ZST Vec and VecDeque owners with
// four entries and double them. Account for both blocks at the final grow.
fn doubling_peak(entries: usize) -> Result<usize> {
    if entries == 0 {
        return Ok(0);
    }
    let final_capacity = entries
        .max(4)
        .checked_next_power_of_two()
        .ok_or(EditError::Budget)?;
    let previous_capacity = if final_capacity > 4 {
        final_capacity / 2
    } else {
        0
    };
    final_capacity
        .checked_add(previous_capacity)
        .ok_or(EditError::Budget)
}

fn provider_scratch(
    kind: &str,
    sphere: bool,
    grids: &[LabelGrid],
    index: usize,
    label: u16,
) -> Result<usize> {
    let grid = grids.get(index).ok_or(EditError::Source)?;
    let mut room = Budget(usize::MAX);
    let clone_stack = kind == "interpolate" || sphere;
    if kind == "interpolate" {
        let keys = grids
            .iter()
            .filter(|grid| grid.indices.contains(&label))
            .count();
        room.items::<u32>(doubling_peak(keys)?)?;
        if keys < 2 {
            return Ok(usize::MAX - room.0);
        }
        // collect over the exact slice iterator owns one descriptor per grid.
        room.items::<Vec<u16>>(grids.len())?;
    } else if matches!(kind, "brush" | "erase") {
        room.items::<Vec<u16>>(doubling_peak(if sphere { grids.len() } else { 1 })?)?;
    } else if kind == "flood-fill" {
        // A sample is marked before insertion, so at most all samples can
        // ever occupy the queue. The bool Vec reserves from empty by resize.
        room.items::<bool>(grid.indices.len().max(8))?;
        room.items::<(u32, u32)>(doubling_peak(grid.indices.len())?)?;
    }
    if clone_stack {
        for plane in grids {
            room.items::<u16>(plane.indices.len())?;
        }
    } else {
        room.items::<u16>(grid.indices.len())?;
    }
    Ok(usize::MAX - room.0)
}

// IndexMap already checked the coordinate against the source u16 dimensions.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn coordinate(value: f64) -> u32 {
    // The view mapping validates that the nearest integer is in the grid.
    (value + 0.5).floor() as u32
}

#[allow(clippy::too_many_arguments)]
fn plan_edit(
    session: &mut Session,
    address: &Address<'_>,
    data: &Value,
    kind: &str,
    action: &Value,
    budget: &mut Budget,
    scalar: impl FnMut(AcquiredSegFrame, &mut Budget) -> Result<ThresholdInput>,
) -> Result<Pending> {
    match kind {
        "undo" => {
            return session
                .undo
                .last()
                .map(|_| Pending::Undo)
                .ok_or(EditError::History);
        }
        "redo" => {
            return session
                .redo
                .last()
                .map(|_| Pending::Redo)
                .ok_or(EditError::History);
        }
        "discard-redo" => return Ok(Pending::DiscardRedo),
        "label" => return plan_label(session, action, budget),
        _ => {}
    }
    let index = session.position(address.frame)?;
    let source = session.sources.get(index).ok_or(EditError::Source)?;
    let map = match kind {
        "interpolate" => None,
        "brush" | "erase" | "flood-fill" | "paint-fill" | "threshold" | "region-grow"
        | "polygon" | "select" => {
            let view = source_view(data.get("view").ok_or(EditError::Request)?, source)?;
            Some(IndexMap {
                view,
                display: source,
                target: source,
            })
        }
        _ => return Err(EditError::Request),
    };
    if kind == "select" {
        let center = action_point(action, "point", map.as_ref().ok_or(EditError::Request)?)?;
        let grid = session.grids.get(index).ok_or(EditError::Source)?;
        return segment_at(grid, coordinate(center.x), coordinate(center.y))
            .map(Pending::Select)
            .map_err(|_| EditError::Operation);
    }
    let label = if kind == "erase" { 0 } else { segment(action)? };
    let sphere = matches!(kind, "brush" | "erase")
        && action.get("shape").and_then(Value::as_str) == Some("sphere");
    let grow_stack = if kind == "region-grow" {
        match action.get("scope").and_then(Value::as_str) {
            Some("stack") => true,
            Some("slice") => false,
            _ => return Err(EditError::Request),
        }
    } else {
        false
    };
    if (sphere || kind == "interpolate" || grow_stack) && !session.cross_slice_grid {
        return Err(EditError::CrossSliceGeometry);
    }
    let mut candidate = alloc_candidate(&session.grids, budget)?;
    let after_candidate = budget.0;
    if kind != "region-grow" {
        budget.take(provider_scratch(kind, sphere, &candidate, index, label)?)?;
    }
    let covered = match kind {
        "region-grow" => {
            let center = action_point(action, "point", map.as_ref().ok_or(EditError::Request)?)?;
            let planes = if grow_stack {
                0..candidate.len()
            } else {
                index..index + 1
            };
            let z = u32::try_from(index - planes.start).map_err(|_| EditError::Source)?;
            grow_region(
                candidate.get_mut(planes.clone()).ok_or(EditError::Source)?,
                session.sources.get(planes).ok_or(EditError::Source)?,
                [coordinate(center.x), coordinate(center.y), z],
                [finite(action, "start")?, finite(action, "end")?],
                label,
                budget,
                scalar,
            )?
        }
        "interpolate" => {
            interpolate_labelmap(&mut candidate, label)
                .map_err(|_| EditError::Operation)?
                .covered
        }
        "brush" | "erase" => stamp_gesture(
            &mut candidate,
            index,
            label,
            kind,
            action,
            map.as_ref().ok_or(EditError::Request)?,
            budget,
        )?,
        _ => {
            let map = map.as_ref().ok_or(EditError::Request)?;
            let grid = candidate.get_mut(index).ok_or(EditError::Source)?;
            apply_flat(
                grid,
                action,
                kind,
                label,
                map,
                budget,
                scalar,
                address.frame,
            )?
        }
    };
    // Provider temporaries and the input point/mask/value vectors have
    // retired. Only the complete candidate survives into delta production.
    budget.0 = after_candidate;
    let (runs, changed) = runs_between(&session.grids, &candidate, budget)?;
    Ok(Pending::Pixels {
        delta: Delta::Pixels(runs),
        covered,
        changed,
        selected: label,
    })
}

/// Work only on the pending grids. A later plane may refuse admission,
/// and history is built only after the entire connected mask succeeds.
fn grow_region(
    grids: &mut [LabelGrid],
    sources: &[SourceFrame],
    seed: [u32; 3],
    range: [f64; 2],
    label: u16,
    budget: &mut Budget,
    mut scalar: impl FnMut(AcquiredSegFrame, &mut Budget) -> Result<ThresholdInput>,
) -> Result<u32> {
    let first = grids.first().ok_or(EditError::Source)?;
    let depth = u32::try_from(grids.len()).map_err(|_| EditError::Budget)?;
    let size = [first.width, first.height, depth];
    let plane = first.indices.len();
    let count = plane.checked_mul(grids.len()).ok_or(EditError::Budget)?;
    let mut eligible = budget.vec(count)?;
    eligible.resize(count, 0);
    for ((grid, source), dst) in grids
        .iter()
        .zip(sources)
        .zip(eligible.chunks_exact_mut(plane))
    {
        // The scalar plane is released before loading the next plane.
        let input = scalar(source.selection, &mut Budget(budget.0))?;
        classify(
            &input.values,
            &input.eligible,
            &grid.indices,
            label,
            range,
            dst,
        )
        .map_err(|_| EditError::GrowRange)?;
    }
    let mut queue = budget.vec(count)?;
    queue.resize(count, 0);
    let mut mask = budget.vec(count)?;
    mask.resize(count, 0);
    grow_cpu(Region { size, seed }, &eligible, &mut mask, &mut queue).map_err(|e| match e {
        GrowError::Seed => EditError::GrowSeed,
        _ => EditError::Operation,
    })?;
    let mut covered = 0;
    for (pixel, bit) in grids
        .iter_mut()
        .flat_map(|grid| &mut grid.indices)
        .zip(mask)
    {
        if bit != 0 {
            *pixel = label;
            covered += 1;
        }
    }
    Ok(covered)
}

fn plan_label(session: &mut Session, action: &Value, budget: &mut Budget) -> Result<Pending> {
    let number = segment(action)?;
    let text = action
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| {
            !text.is_empty()
                && text.len() <= 64
                && text.is_ascii()
                && !text
                    .bytes()
                    .any(|byte| byte.is_ascii_control() || byte == b'\\')
        })
        .ok_or(EditError::Request)?;
    let cielab = match action.get("cielab") {
        None => session.colour(number),
        Some(Value::Null) => None,
        Some(data) => {
            let Some([l, a, b]) = data.as_array().map(Vec::as_slice) else {
                return Err(EditError::Request);
            };
            let word = |value: &Value| {
                value
                    .as_u64()
                    .and_then(|value| u16::try_from(value).ok())
                    .ok_or(EditError::Request)
            };
            Some([word(l)?, word(a)?, word(b)?])
        }
    };
    let mut names = budget.vec(1)?;
    budget.take(text.len())?;
    label_segment(&mut names, number, text).map_err(|_| EditError::Operation)?;
    let name = names.pop().ok_or(EditError::Operation)?;
    if session.paints.len() == session.paints.capacity() {
        budget.items::<Paint>(1)?;
        session
            .paints
            .try_reserve_exact(1)
            .map_err(|_| EditError::Budget)?;
    }
    Ok(Pending::Label {
        number,
        paint: Paint { name, cielab },
    })
}

#[allow(clippy::too_many_arguments)]
fn apply_flat(
    grid: &mut LabelGrid,
    action: &Value,
    kind: &str,
    label: u16,
    map: &IndexMap<'_>,
    budget: &mut Budget,
    scalar: impl FnOnce(AcquiredSegFrame, &mut Budget) -> Result<ThresholdInput>,
    frame: AcquiredSegFrame,
) -> Result<u32> {
    if kind == "polygon" {
        let points = brush_points(action, map, budget)?;
        return edit_labelmap_with_contour(grid, &points, label)
            .map(|coverage| coverage.covered)
            .map_err(EditError::Polygon);
    }
    let center = action_point(action, "point", map).map_err(|error| {
        if matches!(kind, "paint-fill" | "flood-fill") && matches!(error, EditError::Bounds) {
            EditError::Seed
        } else {
            error
        }
    })?;
    let (column, row) = (coordinate(center.x), coordinate(center.y));
    match kind {
        "paint-fill" => paint_fill(grid, column, row, label)
            .map(|result| result.covered)
            .map_err(|_| EditError::Operation),
        "flood-fill" => flood_fill(grid, column, row, label)
            .map(|result| result.covered)
            .map_err(|_| EditError::Operation),
        "threshold" => {
            let shape = match action.get("shape").and_then(Value::as_str) {
                Some("rectangle") => {
                    let end = action_point(action, "endPoint", map)?;
                    ThresholdShape::Rectangle {
                        min_x: center.x.min(end.x),
                        min_y: center.y.min(end.y),
                        max_x: center.x.max(end.x),
                        max_y: center.y.max(end.y),
                    }
                }
                Some("circle") => ThresholdShape::Circle {
                    center_x: center.x,
                    center_y: center.y,
                    radius: finite(action, "radius")?,
                },
                _ => return Err(EditError::Request),
            };
            let roi = ThresholdRoi {
                shape,
                start: finite(action, "start")?,
                end: finite(action, "end")?,
                segment: label,
            };
            let input = scalar(frame, budget)?;
            threshold_roi_masked(grid, &input.values, &input.eligible, roi)
                .map(|coverage| coverage.covered)
                .map_err(EditError::Threshold)
        }
        _ => Err(EditError::Request),
    }
}

fn stamp_gesture(
    grids: &mut [LabelGrid],
    source_index: usize,
    label: u16,
    kind: &str,
    action: &Value,
    map: &IndexMap<'_>,
    budget: &mut Budget,
) -> Result<u32> {
    let shape = action
        .get("shape")
        .and_then(Value::as_str)
        .ok_or(EditError::Request)?;
    if kind == "erase" && shape == "rectangle" {
        let a = action_point(action, "point", map)?;
        let b = action_point(action, "endPoint", map)?;
        let grid = grids.get_mut(source_index).ok_or(EditError::Source)?;
        return cut_scissor(
            std::slice::from_mut(grid),
            ScissorShape::Rectangle {
                min_x: a.x.min(b.x),
                min_y: a.y.min(b.y),
                max_x: a.x.max(b.x),
                max_y: a.y.max(b.y),
                z: 0.0,
            },
        )
        .map(|result| result.covered)
        .map_err(|_| EditError::Operation);
    }
    let sphere = match shape {
        "sphere" => true,
        "circle" => false,
        _ => return Err(EditError::Request),
    };
    let (target, center_z) = if sphere {
        (
            grids,
            f64::from(u32::try_from(source_index).map_err(|_| EditError::Source)?),
        )
    } else {
        (
            std::slice::from_mut(grids.get_mut(source_index).ok_or(EditError::Source)?),
            0.0,
        )
    };
    let radius = finite(action, "radius")?;
    let mut covered = 0_u32;
    for center in brush_points(action, map, budget)? {
        let next = if kind == "erase" {
            let scissor = if sphere {
                ScissorShape::Sphere {
                    center_x: center.x,
                    center_y: center.y,
                    center_z,
                    radius,
                }
            } else {
                ScissorShape::Circle {
                    center_x: center.x,
                    center_y: center.y,
                    center_z,
                    radius,
                }
            };
            cut_scissor(target, scissor)
                .map(|result| result.covered)
                .map_err(|_| EditError::Operation)?
        } else {
            stamp_brush(
                target,
                Brush {
                    shape: if sphere {
                        BrushShape::Sphere
                    } else {
                        BrushShape::Circle
                    },
                    center_x: center.x,
                    center_y: center.y,
                    center_z,
                    radius,
                    segment: label,
                },
            )
            .map(|result| result.covered)
            .map_err(|_| EditError::Operation)?
        };
        covered = covered.saturating_add(next);
    }
    Ok(covered)
}

fn runs_between(
    old: &[LabelGrid],
    next: &[LabelGrid],
    budget: &mut Budget,
) -> Result<(Vec<Run>, u32)> {
    let samples = old
        .iter()
        .zip(next)
        .enumerate()
        .flat_map(|(frame, (old, next))| {
            old.indices
                .iter()
                .copied()
                .zip(next.indices.iter().copied())
                .enumerate()
                .map(move |(offset, (before, after))| (frame, offset, before, after))
        });
    let same_run = |prior: Option<(usize, usize, u16, u16)>, sample: (usize, usize, u16, u16)| {
        prior.is_some_and(|(f, i, a, b)| {
            f == sample.0 && i + 1 == sample.1 && a == sample.2 && b == sample.3
        })
    };
    let mut prior = None;
    let mut count = 0;
    let mut changed = 0_u32;
    for item in samples.clone() {
        if item.2 == item.3 {
            continue;
        }
        if !same_run(prior, item) {
            count += 1;
        }
        prior = Some(item);
        changed = changed.saturating_add(1);
    }
    let mut runs: Vec<Run> = budget.vec(count)?;
    prior = None;
    for item @ (frame, start, before, after) in samples {
        if before == after {
            continue;
        }
        if same_run(prior, item) {
            runs.last_mut().ok_or(EditError::Operation)?.len += 1;
        } else {
            runs.push(Run {
                frame,
                start,
                len: 1,
                before,
                after,
            });
        }
        prior = Some(item);
    }
    Ok((runs, changed))
}

fn commit(
    session: &mut Session,
    change: Pending,
    next: u64,
    token: u64,
    fingerprint: [u8; 32],
) -> Result<ReplyFacts> {
    let selected = session
        .latest
        .as_ref()
        .map_or(0, |receipt| receipt.reply.selected);
    let mut reply = ReplyFacts {
        revision: session.revision,
        covered: 0,
        changed: 0,
        selected,
        committed: false,
    };
    let new = match change {
        Pending::Pixels {
            mut delta,
            covered,
            changed,
            selected,
        } => {
            reply.covered = covered;
            reply.changed = changed;
            if selected != 0 {
                reply.selected = selected;
            }
            if changed == 0 {
                None
            } else {
                delta.apply(session, false)?;
                Some(delta)
            }
        }
        Pending::Label { number, paint } => {
            reply.selected = number;
            let other = session.replace_paint(number, Some(paint));
            Some(Delta::Segment { number, other })
        }
        Pending::Select(number) => {
            reply.selected = number;
            None
        }
        Pending::DiscardRedo => {
            session.redo.clear();
            None
        }
        Pending::Undo => {
            let mut delta = session.undo.pop().ok_or(EditError::History)?;
            reply.changed = delta.apply(session, true)?;
            reply.covered = reply.changed;
            reply.committed = true;
            session.redo.push(delta);
            None
        }
        Pending::Redo => {
            let mut delta = session.redo.pop().ok_or(EditError::History)?;
            reply.changed = delta.apply(session, false)?;
            reply.covered = reply.changed;
            reply.committed = true;
            session.undo.push(delta);
            None
        }
    };
    if let Some(delta) = new {
        session.redo.clear();
        if session.undo.len() == HISTORY_MAX {
            session.undo.remove(0);
        }
        session.undo.push(delta);
        reply.committed = true;
    }
    if reply.committed || session.revision == 0 {
        session.revision = next;
        reply.revision = next;
    }
    session.latest = Some(Receipt {
        token,
        fingerprint,
        reply,
    });
    Ok(reply)
}
