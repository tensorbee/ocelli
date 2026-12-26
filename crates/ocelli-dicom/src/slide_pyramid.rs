//! Discover acquired VL Whole Slide Microscopy layers without decoding pixels.

use std::collections::{BTreeMap, BTreeSet};

use crate::{ParseError, Tag};

const MAX_INSTANCES: usize = 4096;
const MAX_SPARSE_FRAMES: usize = 1_048_576;
// Number of Frames has VR IS and must fit a positive signed 32-bit integer.
const MAX_FRAMES_PER_INSTANCE: u64 = 2_147_483_647;

mod metadata;

/// A structural refusal in whole-slide discovery. Errors retain no input values.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SlidePyramidError {
    /// The Part 10 envelope or indexed data set was unreadable.
    #[error("could not read whole-slide Part 10 metadata")]
    Part10(#[from] ParseError),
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
    syntax: &'static str,
    count: u32,
    matrix: [u32; 2],
    tile_size: [u32; 2],
    paths: Vec<String>,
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
}

impl SlideInstance {
    /// The SOP Instance UID used with an instance-local frame number.
    #[must_use]
    pub fn instance_uid(&self) -> &str {
        &self.uid
    }

    /// The Transfer Syntax UID declared by this Part 10 file.
    #[must_use]
    pub const fn transfer_syntax_uid(&self) -> &'static str {
        self.syntax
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
