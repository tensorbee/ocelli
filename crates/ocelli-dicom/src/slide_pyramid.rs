//! Discover acquired VL Whole Slide Microscopy layers without decoding pixels.

use std::collections::{BTreeMap, BTreeSet};

use crate::{MetadataElement, ParseError, Tag};

const MAX_INSTANCES: usize = 4096;
const MAX_SPARSE_FRAMES: usize = 1_048_576;
// Number of Frames has VR IS and must fit a positive signed 32-bit integer.
const MAX_FRAMES_PER_INSTANCE: u64 = 2_147_483_647;

mod metadata;

/// Explicit VR Little Endian, requested for remote slide frames.
pub const SLIDE_NATIVE_SYNTAX: &str = "1.2.840.10008.1.2.1";

/// Admitted native slide frame pixel layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideSamples {
    /// Unsigned 8-bit MONOCHROME2.
    Grey8,
    /// Unsigned 16-bit little-endian MONOCHROME2.
    Grey16,
    /// Unsigned 8-bit interleaved RGB.
    Rgb8,
}

/// Decode the unsegmented palette declared on one slide optical path.
///
/// # Errors
///
/// Returns a frame-open error for missing, unsupported or malformed tables.
pub fn slide_optical_palette(
    element: &MetadataElement,
) -> Result<ocelli_pixel::PaletteColorLut, crate::FrameOpenError> {
    const PALETTE: Tag = Tag(0x0048, 0x0120);
    if let crate::MetadataValue::Sequence(items) = element.value()
        && let [item] = items.as_slice()
    {
        return crate::frame_open::optical_path_palette(item);
    }
    Err(crate::FrameOpenError::Attribute {
        group: PALETTE.0,
        element: PALETTE.1,
    })
}

/// A structural refusal in whole-slide discovery. Errors retain no input values.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SlidePyramidError {
    /// The Part 10 envelope or indexed data set was unreadable.
    #[error("could not read whole-slide Part 10 metadata")]
    Part10(#[from] ParseError),
    /// The DICOM JSON metadata response was invalid.
    #[error("could not read whole-slide DICOM JSON metadata")]
    DicomJson(#[from] crate::SourceError),
    /// No VOLUME instance was supplied.
    #[error("no whole-slide volume metadata was supplied")]
    Empty,
    /// An instance, index or explicit tile limit was exceeded.
    #[error("whole-slide metadata exceeds the discovery budget")]
    Budget,
    /// A fallible reservation could not be made.
    #[error("could not reserve whole-slide discovery workspace")]
    Allocation,
    /// A required attribute is missing or has invalid VR, multiplicity or value.
    #[error("invalid whole-slide attribute {0}")]
    Attribute(Tag),
    /// Instances do not identify one volume source or the same SOP occurs twice.
    #[error("whole-slide source identities do not agree")]
    Identity,
    /// Layers at equal spacing disagree or cannot be ordered by resolution.
    #[error("whole-slide layer geometry is incompatible")]
    Geometry,
    /// Tile positions, frame counts or concatenation intervals are ambiguous.
    #[error("whole-slide tile addresses conflict")]
    TileAddresses,
}

use SlidePyramidError as Error;

/// Identifiers shared by the admitted VOLUME instances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideIdentity {
    /// Study Instance UID.
    pub study_uid: String,
    /// Series Instance UID.
    pub series_uid: String,
    /// Slide Frame of Reference UID.
    pub frame_of_reference_uid: String,
    /// Pyramid UID, when the source declares one.
    pub pyramid_uid: Option<String>,
}

/// A discovered set of acquisition resolutions, finest first.
#[derive(Debug)]
pub struct SlidePyramid {
    /// Source identity used to admit the levels.
    pub identity: SlideIdentity,
    /// Levels sorted by increasing physical pixel spacing on both axes.
    pub levels: Vec<SlideLevel>,
}

/// One resolution, potentially encoded across multiple SOP instances.
#[derive(Debug)]
pub struct SlideLevel {
    /// Total matrix size in columns, rows.
    pub size: [u32; 2],
    /// Millimeters per pixel in column, row order.
    pub spacing_mm: [f64; 2],
    /// Scale relative to the finest supplied level, in column, row order.
    pub downsample: [f64; 2],
    /// Total matrix origin, with x/y in mm and z in micrometers.
    pub origin: [f64; 3],
    /// Image Orientation (Slide), row direction followed by column direction.
    pub orientation: [f64; 6],
    /// Admitted SOP instances with their own frame numbers and tile sizes.
    pub instances: Vec<SlideInstance>,
}

impl SlideLevel {
    /// Resolve the selected source tile's focus once for this whole resolution.
    #[must_use]
    pub fn matching_focus(
        &self,
        reference: &SlideInstance,
        tile: SlideTile<'_>,
        reference_z: f64,
    ) -> Option<f64> {
        let target = reference.focus_um(tile, reference_z);
        let computed = matches!(tile.focal_plane, SlideFocalPlane::Ordinal(_));
        self.instances
            .iter()
            .filter(|instance| instance.same_optical_path(reference, tile.optical_path))
            .filter_map(|instance| {
                instance.matching_focus(tile.optical_path, target, self.origin[2], computed)
            })
            .min_by(|a, b| nearest_focus(*a, *b, target))
    }
}

/// The available focal position evidence for a tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlideFocalPlane {
    /// Zero-based focal-plane ordinal in the TILED_FULL plane order.
    Ordinal(u32),
    /// Explicit sparse Z offset in micrometers, PS3.3 C.8.12.6.1.
    Micrometers(f64),
}

/// A single frame's address in a resolution's total pixel matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlideTile<'a> {
    /// Zero-based column, row of the frame's first pixel.
    pub origin: [u32; 2],
    /// Columns and rows of this tile inside the image, excluding edge padding.
    pub size: [u32; 2],
    /// Optical Path Identifier.
    pub optical_path: &'a str,
    /// Focal plane within that optical path.
    pub focal_plane: SlideFocalPlane,
}

/// An acquired SOP instance with retained metadata and no pixel payload.
#[derive(Debug)]
pub struct SlideInstance {
    uid: String,
    concatenation_source_uid: Option<String>,
    syntax: &'static str,
    samples: Option<SlideSamples>,
    identity_monochrome: bool,
    count: u32,
    matrix: [u32; 2],
    tile_size: [u32; 2],
    paths: Vec<String>,
    optical_evidence: BTreeMap<String, Vec<(Tag, MetadataElement)>>,
    optical_profiles: BTreeMap<String, MetadataElement>,
    optical_palettes: BTreeMap<String, MetadataElement>,
    frames: FrameLocations,
}

#[derive(Debug)]
enum FrameLocations {
    Full(FullLayout),
    Sparse {
        positions: Vec<SparsePosition>,
        anchor: [u32; 2],
    },
}

#[derive(Debug, Clone, Copy)]
struct FullLayout {
    offset: u32,
    grid_columns: u32,
    focal_planes: u32,
    focal_step_mm: f64,
    tiles_per_plane: u64,
    tiles_per_path: u64,
    total_frames: u64,
}

#[derive(Debug)]
struct SparsePosition {
    origin: [u32; 2],
    z: f64,
    path: u16,
    xy_consistent: bool,
}

impl SlideInstance {
    /// The referenced image UID for coordinates relative to the total matrix.
    /// PS3.3 C.37.1.2.1.1 names the source of a concatenation here, while
    /// tile requests use the member SOP Instance UID.
    #[must_use]
    pub fn matrix_source_uid(&self) -> &str {
        self.concatenation_source_uid
            .as_deref()
            .unwrap_or(&self.uid)
    }

    /// The SOP Instance UID used with an instance-local frame number.
    #[must_use]
    pub fn instance_uid(&self) -> &str {
        &self.uid
    }

    /// The Part 10 Transfer Syntax UID, or the native syntax selected for remote retrieval.
    #[must_use]
    pub const fn transfer_syntax_uid(&self) -> &'static str {
        self.syntax
    }

    /// Native pixel layout admitted for the DICOMweb viewer route, when available.
    #[must_use]
    pub const fn native_samples(&self) -> Option<SlideSamples> {
        self.samples
    }

    /// Whether the monochrome display declarations permit direct intensity
    /// composition. An explicitly non-identity transform cannot contribute.
    #[must_use]
    pub const fn identity_monochrome(&self) -> bool {
        self.identity_monochrome
    }

    /// The number of frames in this SOP instance.
    #[must_use]
    pub const fn frame_count(&self) -> u32 {
        self.count
    }

    /// The nominal encoded tile size, in columns and rows.
    #[must_use]
    pub const fn tile_size(&self) -> [u32; 2] {
        self.tile_size
    }

    /// Tile grid's column and row residues in the total pixel matrix.
    #[must_use]
    pub const fn tile_grid_anchor(&self) -> [u32; 2] {
        match &self.frames {
            FrameLocations::Full(_) => [0, 0],
            FrameLocations::Sparse { anchor, .. } => *anchor,
        }
    }

    /// Find an address by one-based SOP-local frame number.
    ///
    /// Zero or a number outside this instance returns no tile. Dense instances
    /// derive the tile arithmetically and never allocate one record per tile.
    #[must_use]
    pub fn tile(&self, frame_number: u32) -> Option<SlideTile<'_>> {
        let frame = frame_number.checked_sub(1)?;
        if frame >= self.count {
            return None;
        }
        let (origin, path, focal_plane) = match &self.frames {
            FrameLocations::Full(layout) => {
                let (origin, path, plane) = layout.address(frame, self.tile_size)?;
                (origin, path, SlideFocalPlane::Ordinal(plane))
            }
            FrameLocations::Sparse { positions, .. } => {
                let tile = positions.get(frame as usize)?;
                (
                    tile.origin,
                    usize::from(tile.path),
                    SlideFocalPlane::Micrometers(tile.z),
                )
            }
        };
        Some(SlideTile {
            origin,
            size: [
                self.tile_size[0].min(self.matrix[0] - origin[0]),
                self.tile_size[1].min(self.matrix[1] - origin[1]),
            ],
            optical_path: self.paths.get(path)?,
            focal_plane,
        })
    }

    /// Physical focus in micrometers for a tile from this instance.
    #[must_use]
    pub fn focus_um(&self, tile: SlideTile<'_>, origin_z: f64) -> f64 {
        match (&self.frames, tile.focal_plane) {
            (_, SlideFocalPlane::Micrometers(z)) => z,
            (FrameLocations::Full(layout), SlideFocalPlane::Ordinal(plane)) => {
                origin_z + f64::from(plane) * layout.focal_step_mm * 1000.0
            }
            (FrameLocations::Sparse { .. }, SlideFocalPlane::Ordinal(_)) => origin_z,
        }
    }

    /// Optical path identifiers declared by this SOP.
    #[must_use]
    pub fn optical_paths(&self) -> &[String] {
        &self.paths
    }

    /// Release the structured DICOM JSON colour metadata to the display owner.
    /// Part 10 discovery is metadata-only and supplies no remote declarations.
    #[must_use]
    pub fn take_optical_colour(
        &mut self,
    ) -> (
        BTreeMap<String, MetadataElement>,
        BTreeMap<String, MetadataElement>,
    ) {
        (
            std::mem::take(&mut self.optical_profiles),
            std::mem::take(&mut self.optical_palettes),
        )
    }

    /// First acquired tile with verified physical placement.
    #[must_use]
    pub fn composite_reference_tile(&self) -> Option<SlideTile<'_>> {
        let frame = match &self.frames {
            FrameLocations::Full(_) => 1,
            FrameLocations::Sparse { positions, .. } => {
                u32::try_from(positions.iter().position(|tile| tile.xy_consistent)?).ok()? + 1
            }
        };
        self.tile(frame)
    }

    /// Whether this instance describes each focal coordinate explicitly.
    #[must_use]
    pub const fn has_explicit_focus(&self) -> bool {
        matches!(&self.frames, FrameLocations::Sparse { .. })
    }

    /// Whether a SOP's optical path matches another SOP's declared channel.
    ///
    /// The identifier alone is local to the Optical Path Sequence. Across
    /// instances, match the declared illumination, filters and sensor channel.
    #[must_use]
    pub fn same_optical_path(&self, other: &Self, path: &str) -> bool {
        self.uid == other.uid
            || self
                .optical_evidence
                .get(path)
                .zip(other.optical_evidence.get(path))
                .is_some_and(|(a, b)| a == b)
    }

    /// Resolve the requested physical focus to one focal plane in this instance.
    ///
    /// A focus calculated from a dense ordinal can match an explicit Z within
    /// rounding tolerance. Explicit-to-explicit matching remains exact.
    #[must_use]
    pub fn matching_focus(
        &self,
        path: &str,
        focus: f64,
        origin_z: f64,
        computed_focus: bool,
    ) -> Option<f64> {
        self.resolve_focus(path, focus, origin_z, computed_focus, false)
    }

    /// Resolve one focal plane for a path with verified tile positions.
    #[must_use]
    pub fn composite_focus(
        &self,
        path: &str,
        focus: f64,
        origin_z: f64,
        computed: bool,
    ) -> Option<f64> {
        self.resolve_focus(path, focus, origin_z, computed, true)
    }

    fn resolve_focus(
        &self,
        path: &str,
        focus: f64,
        origin_z: f64,
        computed_focus: bool,
        require_xy: bool,
    ) -> Option<f64> {
        let path = self.paths.iter().position(|candidate| candidate == path)?;
        match &self.frames {
            FrameLocations::Full(layout) => {
                let start = u64::from(layout.offset);
                let end = start + u64::from(self.count);
                let base = layout.channel_start(path, focus, origin_z)?;
                (base < end && base + layout.tiles_per_plane > start).then_some(focus)
            }
            FrameLocations::Sparse { positions, .. } => positions
                .iter()
                .filter(|tile| {
                    usize::from(tile.path) == path && (!require_xy || tile.xy_consistent)
                })
                .map(|tile| tile.z)
                .filter(|z| {
                    if computed_focus {
                        same_focus(*z, focus)
                    } else {
                        exact_focus(*z, focus)
                    }
                })
                .min_by(|a, b| nearest_focus(*a, *b, focus)),
        }
    }

    /// Enumerate intersecting frames at a fixed optical path and physical focus.
    /// Bounds are half-open, in column, row, end column, end row order.
    pub fn visible_frames(
        &self,
        bounds: [u32; 4],
        path: &str,
        focus_um: f64,
        origin_z: f64,
        limit: usize,
    ) -> Result<Vec<u32>, Error> {
        self.frames_in_bounds(bounds, path, focus_um, origin_z, limit, false)
    }

    /// Enumerate only physically verified composite inputs before charging
    /// the frame limit.
    ///
    /// # Errors
    ///
    /// Returns a budget error when the matched frames exceed the limit.
    pub fn composite_frames(
        &self,
        bounds: [u32; 4],
        path: &str,
        focus_um: f64,
        origin_z: f64,
        limit: usize,
    ) -> Result<Vec<u32>, Error> {
        self.frames_in_bounds(bounds, path, focus_um, origin_z, limit, true)
    }

    fn frames_in_bounds(
        &self,
        bounds: [u32; 4],
        path: &str,
        focus_um: f64,
        origin_z: f64,
        limit: usize,
        require_xy: bool,
    ) -> Result<Vec<u32>, Error> {
        let [left, top, right, bottom] = bounds;
        let right = right.min(self.matrix[0]);
        let bottom = bottom.min(self.matrix[1]);
        let mut frames = Vec::new();
        if left >= right || top >= bottom {
            return Ok(frames);
        }
        let Some(path) = self.paths.iter().position(|candidate| candidate == path) else {
            return Ok(frames);
        };
        let mut push = |index: u32| {
            if frames.len() == limit {
                return Err(Error::Budget);
            }
            frames.push(index + 1);
            Ok(())
        };
        let [width, height] = self.tile_size;
        match &self.frames {
            FrameLocations::Sparse { positions, .. } => {
                for (index, tile) in positions.iter().enumerate() {
                    let [x, y] = tile.origin;
                    if usize::from(tile.path) == path
                        && (!require_xy || tile.xy_consistent)
                        && exact_focus(tile.z, focus_um)
                        && x < right
                        && y < bottom
                        && x.saturating_add(width) > left
                        && y.saturating_add(height) > top
                    {
                        push(u32::try_from(index).map_err(|_| Error::Budget)?)?;
                    }
                }
            }
            FrameLocations::Full(layout) => {
                let Some(base) = layout.channel_start(path, focus_um, origin_z) else {
                    return Ok(frames);
                };
                let start = u64::from(layout.offset);
                let end = start + u64::from(self.count);
                let first = start.max(base);
                let last = end.min(base + layout.tiles_per_plane);
                if first >= last {
                    return Ok(frames);
                }
                let columns = u64::from(layout.grid_columns);
                let first_row = u64::from(top / height).max((first - base) / columns);
                let last_row = u64::from((bottom - 1) / height).min((last - 1 - base) / columns);
                for row in first_row..=last_row {
                    let row_start = base + row * columns;
                    let from = (row_start + u64::from(left / width)).max(first);
                    let to = (row_start + u64::from(right.div_ceil(width))).min(last);
                    for index in from..to {
                        push(u32::try_from(index - start).map_err(|_| Error::Budget)?)?;
                    }
                }
            }
        }
        Ok(frames)
    }
}

/// Compare two candidate positions by distance to a requested focus. Prefer
/// the lower position if the distances are equal.
#[must_use]
fn nearest_focus(a: f64, b: f64, focus: f64) -> std::cmp::Ordering {
    (a - focus)
        .abs()
        .total_cmp(&(b - focus).abs())
        .then_with(|| a.total_cmp(&b))
}

fn exact_focus(left: f64, right: f64) -> bool {
    // Treat positive and negative zero as the same sparse plane.
    (left + 0.0).to_bits() == (right + 0.0).to_bits()
}

fn same_focus(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-6
}

impl FullLayout {
    fn new(
        matrix: [u32; 2],
        size: [u32; 2],
        planes: u32,
        focal_step_mm: f64,
        paths: usize,
        offset: u32,
    ) -> Result<Self, Error> {
        let grid_columns = matrix[0].div_ceil(size[0]);
        let grid_rows = matrix[1].div_ceil(size[1]);
        let tiles_per_plane = u64::from(grid_columns) * u64::from(grid_rows);
        let tiles_per_path = tiles_per_plane
            .checked_mul(u64::from(planes))
            .ok_or(Error::Budget)?;
        let total_frames = tiles_per_path
            .checked_mul(paths as u64)
            .ok_or(Error::Budget)?;
        Ok(Self {
            offset,
            grid_columns,
            focal_planes: planes,
            focal_step_mm,
            tiles_per_plane,
            tiles_per_path,
            total_frames,
        })
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn channel_start(self, path: usize, focus: f64, origin_z: f64) -> Option<u64> {
        let step = self.focal_step_mm * 1000.0;
        let plane = if self.focal_planes == 1 {
            0.0
        } else {
            ((focus - origin_z) / step).round()
        };
        if !(0.0..f64::from(self.focal_planes)).contains(&plane)
            || !same_focus(origin_z + plane * step, focus)
        {
            return None;
        }
        // The rounded ordinal is in the interval checked above, which fits u32.
        Some(u64::try_from(path).ok()? * self.tiles_per_path + plane as u64 * self.tiles_per_plane)
    }

    // PS3.3 C.7.6.17.3: columns vary first, then rows, Z, and optical path.
    fn address(self, local_index: u32, size: [u32; 2]) -> Option<([u32; 2], usize, u32)> {
        let index = u64::from(self.offset) + u64::from(local_index);
        if index >= self.total_frames {
            return None;
        }
        let tile = index % self.tiles_per_plane;
        let across = u64::from(self.grid_columns);
        Some((
            [
                u32::try_from(tile % across).ok()?.checked_mul(size[0])?,
                u32::try_from(tile / across).ok()?.checked_mul(size[1])?,
            ],
            usize::try_from(index / self.tiles_per_path).ok()?,
            u32::try_from((index % self.tiles_per_path) / self.tiles_per_plane).ok()?,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    size: [u32; 2],
    spacing: [f64; 2],
    origin: [f64; 3],
    orientation: [f64; 6],
}

#[derive(Debug)]
struct Candidate {
    identity: SlideIdentity,
    geometry: Geometry,
    instance: SlideInstance,
    concatenation: Option<Concatenation>,
}

#[derive(Debug)]
struct Concatenation {
    uid: String,
    source_uid: String,
    number: u16,
    total: Option<u16>,
    offset: u32,
}

/// Discover one selected pyramid from borrowed local Part 10 instances.
///
/// Recognizes VOLUME instances. Auxiliary whole-slide objects and other SOP
/// classes do not create levels. All admitted instances must belong to the
/// same study, series, slide frame of reference and optional pyramid. The
/// discovery does not open a decoder or store pixels in the result.
///
/// # Errors
///
/// Refuses unreadable metadata, mismatched source identities, ambiguous
/// geometry or frame addresses, an empty pyramid, or excess metadata.
pub fn discover_slide_pyramid(inputs: &[&[u8]]) -> Result<SlidePyramid, SlidePyramidError> {
    if inputs.len() > MAX_INSTANCES {
        return Err(Error::Budget);
    }
    let mut candidates = Vec::new();
    candidates
        .try_reserve_exact(inputs.len())
        .map_err(|_| Error::Allocation)?;
    let mut sparse_remaining = MAX_SPARSE_FRAMES;
    for bytes in inputs {
        if let Some(candidate) = metadata::read_candidate(bytes, &mut sparse_remaining)? {
            candidates.push(candidate);
        }
    }
    assemble(candidates)
}

/// Discover a slide from PS3.18 series metadata without retrieving bulk data.
///
/// # Errors
/// Refuses invalid DICOM JSON, unreadable tile metadata, or a source over the
/// discovery budget.
pub fn discover_slide_pyramid_json(bytes: &[u8]) -> Result<SlidePyramid, SlidePyramidError> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(Error::Budget);
    }
    let instances = crate::dicomweb::parse_qido_json(bytes, Some(MAX_INSTANCES))?;
    let mut candidates = Vec::new();
    let mut remaining = MAX_SPARSE_FRAMES;
    for instance in &instances {
        if let Some(candidate) = metadata::read_json(instance, &mut remaining)? {
            candidates.push(candidate);
        }
    }
    assemble(candidates)
}

fn assemble(mut candidates: Vec<Candidate>) -> Result<SlidePyramid, Error> {
    let identity = candidates.first().ok_or(Error::Empty)?.identity.clone();
    let mut instances = BTreeSet::new();
    for candidate in &candidates {
        if candidate.identity != identity || !instances.insert(candidate.instance.uid.as_str()) {
            return Err(Error::Identity);
        }
    }
    let mut concatenations = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for candidate in &candidates {
        if let Some(piece) = &candidate.concatenation {
            let original = piece.source_uid.as_str();
            let concatenation = piece.uid.as_str();
            if instances.contains(original)
                || sources
                    .insert(original, concatenation)
                    .is_some_and(|prior| prior != concatenation)
            {
                return Err(Error::Identity);
            }
            let layer = &candidate.geometry;
            if concatenations
                .insert(concatenation, layer)
                .is_some_and(|prior| prior != layer)
            {
                return Err(Error::Geometry);
            }
        }
    }
    candidates.sort_unstable_by(|a, b| {
        let [ax, ay] = a.geometry.spacing;
        let [bx, by] = b.geometry.spacing;
        let offset = |input: &Candidate| input.concatenation.as_ref().map(|c| c.offset);
        ax.total_cmp(&bx)
            .then_with(|| ay.total_cmp(&by))
            .then_with(|| {
                offset(a)
                    .cmp(&offset(b))
                    .then_with(|| a.instance.uid.cmp(&b.instance.uid))
            })
    });
    let finest = candidates.first().ok_or(Error::Empty)?.geometry.spacing;
    let mut levels: Vec<SlideLevel> = Vec::new();
    let mut pending = candidates.into_iter().peekable();
    while let Some(first) = pending.next() {
        let geometry = first.geometry;
        let mut group = vec![first];
        while pending.peek().is_some_and(|candidate| {
            candidate.geometry.spacing.map(f64::to_bits) == geometry.spacing.map(f64::to_bits)
        }) {
            group.extend(pending.next());
        }
        if levels
            .last()
            .is_some_and(|prev| prev.spacing_mm[1] > geometry.spacing[1])
            || group.iter().any(|candidate| candidate.geometry != geometry)
        {
            return Err(Error::Geometry);
        }
        check_layer(&group)?;
        let downsample = [
            geometry.spacing[0] / finest[0],
            geometry.spacing[1] / finest[1],
        ];
        if downsample.iter().any(|ratio| !ratio.is_finite()) {
            return Err(Error::Geometry);
        }
        levels.push(SlideLevel {
            size: geometry.size,
            spacing_mm: geometry.spacing,
            downsample,
            origin: geometry.origin,
            orientation: geometry.orientation,
            instances: group
                .into_iter()
                .map(|candidate| candidate.instance)
                .collect(),
        });
    }
    Ok(SlidePyramid { identity, levels })
}

fn check_layer(group: &[Candidate]) -> Result<(), Error> {
    let first = group.first().ok_or(Error::Empty)?;
    let FrameLocations::Full(base) = first.instance.frames else {
        return check_sparse_layer(group);
    };
    let Some(concat) = &first.concatenation else {
        return (group.len() == 1).then_some(()).ok_or(Error::TileAddresses);
    };
    let mut pieces = Vec::new();
    for candidate in group {
        let Some(piece) = &candidate.concatenation else {
            return Err(Error::TileAddresses);
        };
        let FrameLocations::Full(layout) = candidate.instance.frames else {
            return Err(Error::TileAddresses);
        };
        if candidate.instance.tile_size != first.instance.tile_size
            || candidate.instance.paths != first.instance.paths
            || layout.focal_planes != base.focal_planes
            || layout.focal_step_mm.to_bits() != base.focal_step_mm.to_bits()
            || piece.uid != concat.uid
        {
            return Err(Error::TileAddresses);
        }
        pieces.push((piece, candidate.instance.count));
    }
    check_intervals(&pieces, Some(base.total_frames))
}

fn check_intervals(
    pieces: &[(&Concatenation, u32)],
    full_frames: Option<u64>,
) -> Result<(), Error> {
    let Some((first, _)) = pieces.first() else {
        return Err(Error::TileAddresses);
    };
    let total = first.total;
    let mut previous_end = 0;
    let mut previous_number = 0;
    for &(piece, count) in pieces {
        let offset = u64::from(piece.offset);
        let missing = piece
            .number
            .checked_sub(previous_number)
            .and_then(|next| next.checked_sub(1))
            .ok_or(Error::TileAddresses)?;
        let gap = offset
            .checked_sub(previous_end)
            .ok_or(Error::TileAddresses)?;
        if (missing == 0) != (gap == 0)
            || gap < u64::from(missing)
            || gap > u64::from(missing) * MAX_FRAMES_PER_INSTANCE
            || piece.source_uid != first.source_uid
            || piece.total != total
            || total.is_some_and(|last| piece.number > last)
        {
            return Err(Error::TileAddresses);
        }
        previous_number = piece.number;
        previous_end = offset + u64::from(count);
    }
    let known_tail = full_frames
        .map(|frames| frames.checked_sub(previous_end).ok_or(Error::TileAddresses))
        .transpose()?;
    let pieces = total.map_or_else(
        || {
            known_tail.map_or(u64::from(previous_number == 1), |tail| {
                tail.div_ceil(MAX_FRAMES_PER_INSTANCE)
            })
        },
        |total| u64::from(total - previous_number),
    );
    // A sparse series does not identify its logical end. With no dense
    // extent, each absent piece must still be able to hold at least one frame.
    if pieces > u64::from(u16::MAX - previous_number)
        || u64::from(previous_number) + pieces < 2
        || !feasible_tail(previous_end, known_tail.unwrap_or(pieces), pieces)
    {
        return Err(Error::TileAddresses);
    }
    Ok(())
}

// Place as many frames as necessary in the last member to keep its
// zero-based offset representable as a DICOM UL.
fn feasible_tail(end: u64, frames: u64, pieces: u64) -> bool {
    if pieces == 0 {
        return frames == 0;
    }
    if frames < pieces || frames > pieces * MAX_FRAMES_PER_INSTANCE {
        return false;
    }
    let min_last_offset = end + (pieces - 1).max(frames.saturating_sub(MAX_FRAMES_PER_INSTANCE));
    min_last_offset <= u64::from(u32::MAX)
}

fn check_sparse_layer(group: &[Candidate]) -> Result<(), Error> {
    let mut keys = Vec::new();
    let total = group
        .iter()
        .try_fold(0, |sum, candidate| match &candidate.instance.frames {
            FrameLocations::Sparse { positions, .. } => Ok(sum + positions.len()),
            FrameLocations::Full(_) => Err(Error::TileAddresses),
        })?;
    keys.try_reserve_exact(total)
        .map_err(|_| Error::Allocation)?;
    let mut concatenations = BTreeMap::<&str, (&SlideInstance, [u32; 2], Vec<_>)>::new();
    for candidate in group {
        let FrameLocations::Sparse { positions, anchor } = &candidate.instance.frames else {
            return Err(Error::TileAddresses);
        };
        if let Some(piece) = &candidate.concatenation {
            let instance = &candidate.instance;
            let (first, first_anchor, intervals) = concatenations
                .entry(&piece.uid)
                .or_insert_with(|| (instance, *anchor, Vec::new()));
            if instance.tile_size != first.tile_size
                || instance.paths != first.paths
                || anchor != first_anchor
            {
                return Err(Error::TileAddresses);
            }
            intervals.push((piece, instance.count));
        }
        for tile in positions {
            keys.push((
                tile.origin,
                candidate
                    .instance
                    .paths
                    .get(usize::from(tile.path))
                    .ok_or(Error::TileAddresses)?
                    .as_str(),
                tile.z,
            ));
        }
    }
    for (_, _, pieces) in concatenations.values() {
        check_intervals(pieces, None)?;
    }
    keys.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(b.1))
            .then_with(|| a.2.total_cmp(&b.2))
    });
    if keys.iter().zip(keys.iter().skip(1)).any(|(a, b)| a == b) {
        return Err(Error::TileAddresses);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computed_dense_focus_selects_one_nearest_sparse_plane() -> Result<(), Error> {
        // This SOP contributes the last frame of a concatenation.
        let dense = FullLayout::new([1, 1], [1, 1], 4, 0.0001, 1, 3)?;
        let instance = SlideInstance {
            uid: "2.25.1441".to_owned(),
            concatenation_source_uid: None,
            syntax: SLIDE_NATIVE_SYNTAX,
            samples: None,
            identity_monochrome: false,
            count: 1,
            matrix: [1, 1],
            tile_size: [1, 1],
            paths: vec!["A".to_owned()],
            optical_evidence: BTreeMap::new(),
            optical_profiles: BTreeMap::new(),
            optical_palettes: BTreeMap::new(),
            frames: FrameLocations::Full(dense),
        };
        let tile = instance.tile(1).ok_or(Error::TileAddresses)?;
        let computed = instance.focus_um(tile, 0.0);
        let sparse = SlideInstance {
            count: 2,
            frames: FrameLocations::Sparse {
                anchor: [0, 0],
                positions: vec![
                    SparsePosition {
                        xy_consistent: true,
                        origin: [0, 0],
                        z: 0.3,
                        path: 0,
                    },
                    SparsePosition {
                        xy_consistent: true,
                        origin: [0, 0],
                        z: 0.300_000_5,
                        path: 0,
                    },
                ],
            },
            ..instance
        };
        // The computed coordinate and the DS decimal express the same focus.
        assert_ne!(computed.to_bits(), 0.3_f64.to_bits());
        let selected = sparse
            .matching_focus("A", computed, 0.0, true)
            .ok_or(Error::TileAddresses)?;
        assert_eq!(
            sparse.visible_frames([0, 0, 1, 1], "A", selected, 0.0, 2)?,
            [1]
        );
        assert!(sparse.matching_focus("A", computed, 0.0, false).is_none());
        let displaced = SlideInstance {
            count: 3,
            frames: FrameLocations::Sparse {
                anchor: [0, 0],
                positions: vec![
                    SparsePosition {
                        xy_consistent: false,
                        origin: [0, 0],
                        z: 5.0,
                        path: 0,
                    },
                    SparsePosition {
                        xy_consistent: false,
                        origin: [0, 0],
                        z: 0.3,
                        path: 0,
                    },
                    SparsePosition {
                        xy_consistent: true,
                        origin: [0, 0],
                        z: 0.3,
                        path: 0,
                    },
                ],
            },
            ..sparse
        };
        assert_eq!(
            displaced
                .composite_reference_tile()
                .ok_or(Error::TileAddresses)?
                .focal_plane,
            SlideFocalPlane::Micrometers(0.3),
        );
        assert_eq!(
            displaced.composite_frames([0, 0, 1, 1], "A", 0.3, 0.0, 1)?,
            [3]
        );
        Ok(())
    }
}
