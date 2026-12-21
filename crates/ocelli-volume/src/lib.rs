//! Volume assembly, geometry, reslicing.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-033 assembles a volume from decoded frames. Spacing comes from
//! `ImagePositionPatient` projected on the slice normal, DICOM PS3.3
//! C.7.6.2.1.1, and never from `SpacingBetweenSlices` or `SliceThickness`,
//! which are not read here at all.

#![doc(test(attr(forbid(unsafe_code))))]
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use glam::{DMat3, DVec3};
use ocelli_cache::{
    Brick, BrickError, BrickGrid, BrickSample, BrickWidth, Budgeted, CacheTier, DecodedFrame, Lru,
    Pressure, SeriesId,
};
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    ImageOrientationPatient, ImagePlane, PixelError, PixelRepresentation, StoredPixelDescription,
};

mod frames;
mod fusion;
mod levels;
mod ortho;
mod select;
mod slab;
mod sync;
mod temporal;

pub use frames::frame_plane;
pub use fusion::{FusionPlane, plane_from_named, plane_from_ortho, world_on_plane};
pub use levels::{PyramidError, PyramidSlice, PyramidSource};
pub use ortho::{
    NamedPlane, ObliquePlane, OrthoImage, OrthoPlane, PlaneName, PlaneSample, ResliceGrid,
    acquired_plane_at, named_grid, named_hold, named_plane, oblique_plane,
};
pub use select::{F32_GUARD_VOXELS, Footprint, SelectError, ViewBox};
pub use slab::{SlabImage, SlabPlane, named_slab_frame, named_slab_reach, oblique_slab_frame};
pub use sync::{
    DEAD_ZONE_MM, DISPLAY_THRESHOLD_MM, Follow, FollowRefusal, HeldPlane, PAGE_PIXEL_CENTRE,
    PlaneLocation, PlaneSyncError, index_from_page, nearest_index, page_from_index, page_inside,
    within_display_threshold,
};
pub use temporal::{TemporalError, TemporalGeometry, TemporalVolume};

/// The crate's own name. The scaffold test asserts it matches Cargo's, which
/// is the one mistake a copy-pasted crate skeleton actually makes.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// A `FrameOfReferenceUID` (0020,0052) value, kept as the UID string.
///
/// Grouping compares it for equality and does nothing else with it, so it is
/// not parsed. Two series share a spatial frame only if they share this UID.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FrameOfReferenceUid(pub String);

/// What one voxel holds, section 19's `VoxelKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoxelKind {
    /// Unsigned eight-bit.
    U8,
    /// Signed sixteen-bit.
    I16,
    /// Unsigned sixteen-bit.
    U16,
    /// Thirty-two-bit float.
    F32,
}

impl VoxelKind {
    /// The size of one voxel in this kind.
    pub fn bytes_per_voxel(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::F32 => 4,
        }
    }
}

impl From<VoxelKind> for BrickWidth {
    /// Sixteen-bit samples share one edge, signed or unsigned.
    fn from(kind: VoxelKind) -> Self {
        match kind {
            VoxelKind::U8 => Self::EightBit,
            VoxelKind::I16 | VoxelKind::U16 => Self::SixteenBit,
            VoxelKind::F32 => Self::Float32,
        }
    }
}

impl From<VoxelKind> for BrickSample {
    /// Signed and unsigned sixteen-bit samples stay distinct.
    ///
    /// [`BrickWidth`] collapses them because they share an edge. The upload
    /// format cannot, which is PS3.3 C.7.6.3 Pixel Representation.
    fn from(kind: VoxelKind) -> Self {
        match kind {
            VoxelKind::U8 => Self::U8,
            VoxelKind::I16 => Self::I16,
            VoxelKind::U16 => Self::U16,
            VoxelKind::F32 => Self::F32,
        }
    }
}

/// One slice's evidence for assembly: a decoded frame and its plane.
#[derive(Clone, Debug, PartialEq)]
pub struct SliceEvidence {
    frame: DecodedFrame,
}

impl SliceEvidence {
    /// Wrap one decoded frame as slice evidence.
    pub fn new(frame: DecodedFrame) -> Self {
        Self { frame }
    }

    /// The decoded frame this evidence carries.
    pub fn frame(&self) -> &DecodedFrame {
        &self.frame
    }
}

/// A set of frames that could form one volume, per PS3.3.
///
/// Grouped by `FrameOfReferenceUID` **and** `ImageOrientationPatient`,
/// because a series carrying a localiser has two orientations and is not one
/// volume.
#[derive(Clone, Debug, PartialEq)]
pub struct VolumeCandidate {
    /// The shared frame of reference.
    pub frame_of_reference: FrameOfReferenceUid,
    /// The shared orientation.
    pub orientation: ImageOrientationPatient,
    /// The slices, in whatever order they arrived.
    pub slices: Vec<SliceEvidence>,
}

impl VolumeCandidate {
    /// Assemble a candidate from its grouping key and its slices.
    pub fn new(
        frame_of_reference: FrameOfReferenceUid,
        orientation: ImageOrientationPatient,
        slices: Vec<SliceEvidence>,
    ) -> Self {
        Self {
            frame_of_reference,
            orientation,
            slices,
        }
    }
}

/// Group decoded frames into candidate volumes by frame of reference and
/// orientation, preserving first-seen order.
pub fn group_volumes(inputs: Vec<(FrameOfReferenceUid, DecodedFrame)>) -> Vec<VolumeCandidate> {
    let mut groups: Vec<VolumeCandidate> = Vec::new();
    for (frame_of_reference, frame) in inputs {
        let orientation = frame.plane().orientation;
        let existing = groups.iter_mut().find(|group: &&mut VolumeCandidate| {
            group.frame_of_reference == frame_of_reference && group.orientation == orientation
        });
        match existing {
            Some(group) => group.slices.push(SliceEvidence::new(frame)),
            None => groups.push(VolumeCandidate::new(
                frame_of_reference,
                orientation,
                alloc::vec![SliceEvidence::new(frame)],
            )),
        }
    }
    groups
}

/// The form of one instance's Modality LUT, PS3.3 C.11.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalityLutKind {
    /// Rescale Slope and Rescale Intercept define the transform.
    Rescale,
    /// A Modality LUT Sequence table.
    Sequence,
}

/// One slice's header-only evidence for plane-only assembly: the extracted
/// geometry, the stored pixel description and the modality attributes the
/// agreement check reads. No samples are carried, because before grouping no
/// slice has decoded.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneRecord {
    /// One-based temporal position, when explicitly present in DICOM.
    pub temporal_position: Option<u32>,
    /// Number of temporal positions, when explicitly present in DICOM.
    pub temporal_count: Option<u32>,
    /// The instance's `FrameOfReferenceUID`.
    pub frame_of_reference: FrameOfReferenceUid,
    /// The instance's validated image plane, from `frame_plane`.
    pub plane: ImagePlane,
    /// The instance's stored pixel description.
    pub description: StoredPixelDescription,
    /// The instance's Rescale Slope.
    pub rescale_slope: f32,
    /// The instance's Rescale Intercept.
    pub rescale_intercept: f32,
    /// The form of the instance's Modality LUT.
    pub modality_lut: ModalityLutKind,
}

/// The one grouped set of plane records, ready for
/// [`Volume::assemble_planes`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneCandidate {
    /// The shared frame of reference.
    pub frame_of_reference: FrameOfReferenceUid,
    /// The shared orientation.
    pub orientation: ImageOrientationPatient,
    /// The records, in whatever order they arrived.
    pub records: Vec<PlaneRecord>,
}

/// Group header-only plane records into one candidate and refuse what the
/// decoded path would refuse before any decode runs.
///
/// Every record must share one `FrameOfReferenceUID` and one
/// `ImageOrientationPatient`, because the result is one candidate and a
/// split set is not one volume. A record carrying a Modality LUT Sequence
/// refuses by name, and records that disagree on Rescale Slope or Rescale
/// Intercept refuse by name, because interpolating stored units through one
/// slice's transform would be a quietly wrong value. The assembled byte
/// size Rows * Columns * slice count * `VoxelKind::bytes_per_voxel()` is
/// computed from the records alone and refuses
/// [`VolumeError::ResidencyExceeded`] before any decode runs. A description
/// whose kind [`VoxelKind`] cannot name skips the size check and is refused
/// by [`Volume::assemble_planes`] instead.
///
/// # Errors
///
/// [`VolumeError::TooFewSlices`] on no records, [`VolumeError::NotOneVolume`]
/// on a split set, [`VolumeError::ModalityLutSequence`] and
/// [`VolumeError::ModalityDisagreement`] on the modality checks, and
/// [`VolumeError::ResidencyExceeded`] over the budget.
pub fn group_planes(
    inputs: Vec<PlaneRecord>,
    budget_bytes: u64,
) -> Result<PlaneCandidate, VolumeError> {
    let Some(first) = inputs.first() else {
        return Err(VolumeError::TooFewSlices);
    };
    let frame_of_reference = first.frame_of_reference.clone();
    let orientation = first.plane.orientation;
    for record in &inputs {
        if record.frame_of_reference != first.frame_of_reference
            || record.plane.orientation != orientation
        {
            return Err(VolumeError::NotOneVolume);
        }
    }
    for record in &inputs {
        if record.modality_lut == ModalityLutKind::Sequence {
            return Err(VolumeError::ModalityLutSequence);
        }
        // Bit-exact agreement, the crate's exact comparison. A NaN slope
        // disagrees with itself, so it refuses too.
        if record.rescale_slope.to_bits() != first.rescale_slope.to_bits()
            || record.rescale_intercept.to_bits() != first.rescale_intercept.to_bits()
        {
            return Err(VolumeError::ModalityDisagreement);
        }
    }
    if let Ok((_, kind)) = describe(&first.description) {
        let slices = u64::try_from(inputs.len()).unwrap_or(u64::MAX);
        let bytes = u64::from(first.description.dimensions.rows())
            .saturating_mul(u64::from(first.description.dimensions.columns()))
            .saturating_mul(slices)
            .saturating_mul(u64::try_from(kind.bytes_per_voxel()).unwrap_or(u64::MAX));
        if bytes > budget_bytes {
            return Err(VolumeError::ResidencyExceeded {
                bytes,
                budget: budget_bytes,
            });
        }
    }
    Ok(PlaneCandidate {
        frame_of_reference,
        orientation,
        records: inputs,
    })
}

/// Why a candidate is not a volume.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum VolumeError {
    /// Fewer than two slices, so no spacing can be derived.
    #[error("a volume needs at least two slices to derive spacing")]
    TooFewSlices,
    /// Two slices share a projected position.
    #[error("two slices share the projected position {at}")]
    DuplicatePosition {
        /// The shared projected position, in millimetres.
        at: f64,
    },
    /// The gaps are not uniform within tolerance.
    #[error("slice spacing is not uniform: median {median}, worst gap {worst} at index {index}")]
    NonUniformSpacing {
        /// The median gap, in millimetres.
        median: f64,
        /// The gap furthest from the median.
        worst: f64,
        /// The index of that gap in sorted order.
        index: usize,
    },
    /// The inter-slice vector is not parallel to the slice normal.
    #[error("the inter-slice vector is not parallel to the slice normal, cosine {cosine}")]
    ShearedVolume {
        /// The cosine between the inter-slice vector and the normal.
        cosine: f64,
    },
    /// Neighbouring lateral steps do not share one vector.
    #[error("the lateral steps disagree by {millimetres} mm")]
    InconsistentShear {
        /// The distance between two lateral steps, in millimetres.
        millimetres: f64,
    },
    /// The largest lateral step is at or under 1e-6 mm.
    ///
    /// That stack belongs to [`Volume::assemble`]. A later step above the
    /// bound is kept by [`TiltedVolume`] when the steps agree.
    #[error("the stack has no lateral step above 1e-6 mm")]
    OrthogonalStack,
    /// Mixed orientations reached assembly. Frames of reference are
    /// grouping's concern in `group_volumes`, because slice evidence
    /// carries no frame of reference for assembly to compare.
    #[error("the slices do not share one orientation")]
    NotOneVolume,
    /// Slices disagree on dimensions or voxel kind.
    #[error("the slices do not share dimensions and voxel kind")]
    InconsistentDimensions,
    /// Slices disagree on in-plane spacing or sample layout.
    #[error("the slices do not share in-plane spacing and a one-sample layout")]
    InconsistentSpacing,
    /// A stored description whose kind `VoxelKind` cannot name.
    #[error("a {allocated}-bit stored description with signed {signed} has no voxel kind")]
    UnsupportedVoxelKind {
        /// Bits Allocated of the refused description.
        allocated: u8,
        /// Whether Pixel Representation declared signed samples.
        signed: bool,
    },
    /// A slice write outside the assembled slice range.
    #[error("slice {index} is outside the volume's {count} slices")]
    SliceOutOfRange {
        /// The slice index offered.
        index: u32,
        /// How many slices the volume has.
        count: u32,
    },
    /// A slice write whose byte length is not one slice.
    #[error("a slice is {expected} bytes and the write offered {actual}")]
    SliceSizeMismatch {
        /// One slice's byte length.
        expected: usize,
        /// The byte length offered.
        actual: usize,
    },
    /// `index` is not an entry on the level axis.
    #[error("level {index} is not on the volume")]
    LevelAbsent {
        /// The level that was requested.
        index: u32,
    },
    /// A coarser level whose dimensions or byte length cannot be stored.
    #[error("the coarser level does not fit behind level 0")]
    LevelShape,
    /// `brick` is not in [`Volume::ready_bricks`].
    #[error("brick {brick:?} still has an absent slice")]
    BrickNotReady {
        /// The brick coordinate that was refused.
        brick: [u32; 3],
    },
    /// Slice `index` has not been placed.
    #[error("slice {index} has not landed")]
    SliceNotPresent {
        /// The slice index that was refused.
        index: u32,
    },
    /// [`ocelli_cache::Brick::cut`] refused a brick outside a stored level's grid.
    #[error("the brick cut failed on axis {axis} at {value}")]
    BrickCut {
        /// The axis the cut named.
        axis: u8,
        /// The coordinate the cut refused.
        value: u32,
    },
    /// A slab thickness that cannot be sampled. Nothing is allocated.
    #[error("the slab thickness cannot be sampled")]
    SlabThickness,
    /// A slab normal that cannot be sampled. Nothing is allocated.
    #[error("the slab normal cannot be sampled")]
    SlabNormal,
    /// An oblique plane that cannot be sampled. Nothing is allocated.
    ///
    /// [`VolumeError::PlaneOutOfRange`] stays the fixed-index error for an
    /// [`OrthoPlane`].
    #[error("the oblique plane cannot be sampled")]
    ObliquePlane,
    /// A plane index outside `[0, dim - 1]`, including a non-finite index.
    #[error("plane index {index} is outside axis {axis}")]
    PlaneOutOfRange {
        /// `0` column, `1` row, `2` slice.
        axis: u8,
        /// The index that was refused.
        index: f64,
    },
    /// A header attribute a frame plane cannot be built from. The inner
    /// refusal names the attribute: a non-finite Image Position
    /// (Patient), Image Orientation (Patient) or PixelSpacing, or a zero
    /// spacing on a non-singleton dimension.
    #[error("a frame plane attribute was refused: {0:?}")]
    FrameAttributes(PixelError),
    /// The Frame of Reference UID is missing, which is an empty string on
    /// the header-only path.
    #[error("the Frame of Reference UID is missing")]
    MissingFrameOfReference,
    /// Rows and Columns disagree with the stored pixel description
    /// extracted from the same header.
    #[error("Rows {rows} and Columns {columns} disagree with the stored pixel description")]
    DescriptionMismatch {
        /// The Rows that were offered.
        rows: u32,
        /// The Columns that were offered.
        columns: u32,
        /// The description's own dimensions.
        description: ocelli_pixel::ImageDimensions,
    },
    /// The records disagree on Rescale Slope or Rescale Intercept, so no
    /// one modality transform exists for the series.
    #[error("the slices disagree on the modality transform")]
    ModalityDisagreement,
    /// A record carries a Modality LUT Sequence table. Interpolating stored
    /// values through the table would not be the table of the interpolated
    /// anatomy, so the series refuses before construction.
    #[error("a slice carries a Modality LUT Sequence")]
    ModalityLutSequence,
    /// The header-computed byte size of the assembled volume passes the
    /// residency budget, refused before any decode runs.
    #[error("the volume needs {bytes} bytes and the residency budget is {budget}")]
    ResidencyExceeded {
        /// The header-computed size, in bytes.
        bytes: u64,
        /// The budget it was refused against, in bytes.
        budget: u64,
    },
}

/// One multiscale level. Level 0 is full resolution.
///
/// E8.8 is this axis. A later entry is caller bytes or a downsample of
/// level 0, and its spacing is the dimension ratio. A successful
/// [`Volume::place`] drops every level above 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Dimensions at this level.
    pub dims: [u32; 3],
    /// Spacing at this level, in millimetres.
    pub spacing: [f64; 3],
    /// Byte offset of this level in the store.
    pub offset: usize,
}

/// Per-slice presence for progressive assembly, one bit per slice.
///
/// Section 19 names `bitvec::BitVec`. This is a hand-rolled newtype over
/// `Vec<u64>` instead, recorded as deviation D-25, because `bitvec` is not a
/// workspace dependency and the set needs only set, test and count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlicePresence {
    words: Vec<u64>,
    slices: u32,
}

impl SlicePresence {
    /// An empty presence set for `slices` slices.
    pub fn new(slices: u32) -> Self {
        let words = usize::try_from(slices.div_ceil(64)).unwrap_or(0);
        Self {
            words: alloc::vec![0; words],
            slices,
        }
    }

    /// Mark slice `n` present. Outside the range is a no-op by index check.
    pub fn set(&mut self, n: u32) {
        if n >= self.slices {
            return;
        }
        let word = usize::try_from(n / 64).unwrap_or(usize::MAX);
        if let Some(held) = self.words.get_mut(word) {
            *held |= 1_u64 << (n % 64);
        }
    }

    /// Whether slice `n` has landed.
    pub fn test(&self, n: u32) -> bool {
        if n >= self.slices {
            return false;
        }
        let word = usize::try_from(n / 64).unwrap_or(usize::MAX);
        self.words
            .get(word)
            .is_some_and(|held| held & (1_u64 << (n % 64)) != 0)
    }

    /// How many slices have landed.
    pub fn count(&self) -> u32 {
        self.words
            .iter()
            .map(|word| word.count_ones())
            .sum::<u32>()
            .min(self.slices)
    }
}

/// One contiguous voxel allocation, x fastest then y then z.
///
/// Slice `n` starts at `n * dims[0] * dims[1] * bytes_per_voxel`, which is
/// section 19's layout rule with one implementation. A per-slice `Vec` is
/// never introduced, because the whole point is a single upload region.
#[derive(Clone, Debug, PartialEq)]
pub struct VoxelStore {
    data: Vec<u8>,
    dims: [u32; 3],
    kind: VoxelKind,
}

impl VoxelStore {
    /// A cleared store sized from dimensions and voxel kind.
    pub fn new(dims: [u32; 3], kind: VoxelKind) -> Self {
        Self {
            data: alloc::vec![0; base_len(dims, kind)],
            dims,
            kind,
        }
    }

    /// The whole allocation's byte length.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// The store as one byte slice, level 0 at offset 0.
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Append bytes after the existing levels. Callers check the length first.
    pub(crate) fn extend_bytes(&mut self, extra: &[u8]) {
        self.data.extend_from_slice(extra);
    }

    /// Drop bytes past level 0.
    ///
    /// Level 0 is the span [`Self::new`] allocated. Appended levels sit
    /// after that span.
    pub(crate) fn truncate(&mut self) {
        self.data.truncate(base_len(self.dims, self.kind));
    }

    /// Whether the allocation is empty.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    fn slice_len(&self) -> usize {
        let plane =
            usize::try_from(self.dims[0]).unwrap_or(0) * usize::try_from(self.dims[1]).unwrap_or(0);
        plane * self.kind.bytes_per_voxel()
    }

    /// Slice `n`'s bytes, when `n` is inside the volume.
    pub fn slice(&self, n: u32) -> Option<&[u8]> {
        if n >= self.dims[2] {
            return None;
        }
        let len = self.slice_len();
        let start = usize::try_from(n).unwrap_or(usize::MAX).checked_mul(len)?;
        self.data.get(start..start.checked_add(len)?)
    }

    /// Slice `n`'s bytes for writing.
    ///
    /// # Errors
    ///
    /// [`VolumeError::SliceOutOfRange`] when `n` is outside the volume.
    pub fn slice_mut(&mut self, n: u32) -> Result<&mut [u8], VolumeError> {
        if n >= self.dims[2] {
            return Err(VolumeError::SliceOutOfRange {
                index: n,
                count: self.dims[2],
            });
        }
        let len = self.slice_len();
        let start = usize::try_from(n).unwrap_or(usize::MAX).saturating_mul(len);
        let end = start.saturating_add(len);
        match self.data.get_mut(start..end) {
            Some(slice) => Ok(slice),
            None => Err(VolumeError::SliceOutOfRange {
                index: n,
                count: self.dims[2],
            }),
        }
    }
}

/// Section 19's volume struct.
#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    /// Voxel dimensions, x then y then z.
    pub dims: [u32; 3],
    /// Millimetre spacing: between columns, between rows, between slices.
    pub spacing: [f64; 3],
    /// The first slice's `ImagePositionPatient`, the centre of voxel zero.
    pub origin: Pt<World>,
    /// The direction matrix from `ImageOrientationPatient` and the normal.
    pub direction: DMat3,
    /// What one voxel holds.
    pub voxel: VoxelKind,
    /// The one contiguous allocation.
    pub data: VoxelStore,
    /// Level 0 at full resolution. Later entries are coarser levels in this store.
    pub levels: Vec<Level>,
    /// Per-slice presence, for progressive assembly.
    pub present: SlicePresence,
    /// The arrival index of each slice in sorted order. `order[n]` is the
    /// index into the candidate's `slices` of the slice at sorted position
    /// `n`, so a caller places each arriving slice at its sorted position
    /// without deriving the projection a second time outside this crate.
    pub order: Vec<usize>,
}

/// A stack whose inter-slice step keeps one shared lateral component.
///
/// [`Volume::assemble`] still returns [`VolumeError::ShearedVolume`] for the
/// same candidate. The store uses the source slice dimensions and is cleared.
/// Samples are not copied onto another grid. The gantry tilt tag is not read.
#[derive(Clone, Debug, PartialEq)]
pub struct TiltedVolume {
    /// Voxel dimensions, x then y then z.
    pub dims: [u32; 3],
    /// Millimetre spacing: between columns, between rows, and the projected gap.
    pub spacing: [f64; 3],
    /// What one voxel holds.
    pub voxel: VoxelKind,
    /// The cleared source-sized allocation.
    pub data: VoxelStore,
    /// The first slice's `ImagePositionPatient`, the centre of voxel zero.
    pub origin: Pt<World>,
    /// The direction matrix from `ImageOrientationPatient` and the normal.
    pub direction: DMat3,
    /// The longest inter-slice lateral step, in patient millimetres.
    ///
    /// Equal lengths keep the earlier step. The step runs from sorted
    /// position `n` to `n + 1`. [`Self::order`] is that sort, so a
    /// descending arrival order does not reverse it.
    pub lateral: [f64; 3],
    /// The arrival index of each slice in sorted order.
    pub order: Vec<usize>,
}

impl TiltedVolume {
    /// The length of [`Self::lateral`], in millimetres.
    #[must_use]
    pub fn lateral_length(&self) -> f64 {
        DVec3::from_array(self.lateral).length()
    }

    /// Assemble a tilted candidate, or refuse it.
    ///
    /// The duplicate bound, the sort and the 0.5 percent spacing rule are
    /// shared with [`Volume::assemble`]. The largest lateral step at or
    /// under 1e-6 mm is [`VolumeError::OrthogonalStack`]. A later lateral
    /// step more than 1e-6 mm from the first is
    /// [`VolumeError::InconsistentShear`].
    ///
    /// # Errors
    ///
    /// Every shared [`VolumeError`] from [`Volume::assemble`] except
    /// [`VolumeError::ShearedVolume`], plus the two refusals above.
    pub fn assemble(candidate: VolumeCandidate) -> Result<Self, VolumeError> {
        let prepared = prepare(candidate.orientation, &candidate.slices, Shear::Keep)?;
        Ok(Self {
            dims: prepared.dims,
            spacing: prepared.spacing,
            voxel: prepared.voxel,
            data: VoxelStore::new(prepared.dims, prepared.voxel),
            origin: Pt::new(prepared.origin.x, prepared.origin.y, prepared.origin.z),
            direction: prepared.direction,
            lateral: prepared.lateral.to_array(),
            order: prepared.order,
        })
    }
}

impl Volume {
    /// The brick grid of this volume at level 0.
    ///
    /// Enumeration goes through [`BrickGrid`]. This volume does not keep a
    /// second decomposition.
    pub fn brick_grid(&self) -> BrickGrid {
        BrickGrid::new(self.dims, BrickWidth::from(self.voxel))
    }

    /// F-121 and F-122. The per-request scratch capacities a ray worker
    /// reserves at row registration: level 0's step count and the admitted
    /// atlas cell capacity.
    ///
    /// Level 0 is the finest grid, so no selected level's step count
    /// exceeds its `dims[2]`, and no binding holds more bricks than the
    /// admitted cell capacity. Both vectors therefore keep their capacity
    /// across a coarse-to-finer zoom.
    ///
    /// # Errors
    ///
    /// [`VolumeError::LevelAbsent`] when level 0 is absent.
    pub fn ray_scratch_capacities(
        &self,
        admitted_capacity: u32,
    ) -> Result<(usize, usize), VolumeError> {
        let full = self.level(0)?;
        Ok((full.dims[2] as usize, admitted_capacity as usize))
    }

    /// Assemble a candidate into a volume, or refuse it with the reason.
    ///
    /// Slices sort by projected position. Spacing between slices is the
    /// median projected gap, refused when any gap departs from it by more
    /// than 0.5 per cent, which is decision E of the S12 design round: at
    /// 3 mm that is 15 micrometres, far below a reconstruction increment and
    /// far above `f64` noise in a dot product.
    ///
    /// # Errors
    ///
    /// [`VolumeError::TooFewSlices`] under two slices.
    /// [`VolumeError::NotOneVolume`] when evidence disagrees with the
    /// candidate's orientation. [`VolumeError::InconsistentDimensions`] when
    /// slices disagree on dimensions or kind.
    /// [`VolumeError::DuplicatePosition`] on a shared projected position.
    /// [`VolumeError::NonUniformSpacing`] past the tolerance.
    /// [`VolumeError::ShearedVolume`] when an inter-slice vector is not
    /// parallel to the normal, detected from geometry and never from a tilt
    /// tag.
    pub fn assemble(candidate: VolumeCandidate) -> Result<Self, VolumeError> {
        Self::assemble_from(&candidate)
    }

    fn assemble_from(candidate: &VolumeCandidate) -> Result<Self, VolumeError> {
        let prepared = prepare(candidate.orientation, &candidate.slices, Shear::Refuse)?;
        Ok(Self::from_prepared(prepared))
    }

    /// Assemble a plane-only candidate into a cleared volume, or refuse it.
    ///
    /// The candidate comes from [`group_planes`]. Geometry, ordering and
    /// every refusal are `prepare`'s, the same checks
    /// [`Self::assemble`] runs over a decoded candidate, so both paths
    /// refuse by the same names. Slices decode one at a time after this
    /// returns and are placed through [`Self::place`] in the public
    /// [`Volume::order`], the assemble-then-place shape
    /// [`Self::construct`] uses over already-decoded frames, so the decoded
    /// series is never held whole.
    ///
    /// # Errors
    ///
    /// Every [`VolumeError`] [`Self::assemble`] returns.
    pub fn assemble_planes(candidate: PlaneCandidate) -> Result<Self, VolumeError> {
        let prepared = prepare(candidate.orientation, &candidate.records, Shear::Refuse)?;
        Ok(Self::from_prepared(prepared))
    }

    fn from_prepared(prepared: Prepared) -> Self {
        let count = u32::try_from(prepared.order.len()).unwrap_or(u32::MAX);
        Self {
            dims: prepared.dims,
            spacing: prepared.spacing,
            origin: Pt::new(prepared.origin.x, prepared.origin.y, prepared.origin.z),
            direction: prepared.direction,
            voxel: prepared.voxel,
            data: VoxelStore::new(prepared.dims, prepared.voxel),
            levels: alloc::vec![Level {
                dims: prepared.dims,
                spacing: prepared.spacing,
                offset: 0,
            }],
            present: SlicePresence::new(count),
            order: prepared.order,
        }
    }

    /// Fill one candidate.
    ///
    /// Geometry, orientation and spacing come from [`Self::assemble`].
    /// Each slice's stored samples are written by [`Self::place`] at
    /// sorted position `n`. `order[n]` is that slice's arrival index.
    /// The returned volume is complete.
    ///
    /// # Errors
    ///
    /// Every [`VolumeError`] assembly already returns, plus
    /// [`VolumeError::SliceSizeMismatch`] when a frame buffer is not one
    /// slice. A failure returns no volume.
    pub fn construct(candidate: VolumeCandidate) -> Result<Self, VolumeError> {
        let mut volume = Self::assemble_from(&candidate)?;
        let order = volume.order.clone();
        let count = u32::try_from(candidate.slices.len()).unwrap_or(u32::MAX);
        for (sorted, arrival) in order.iter().copied().enumerate() {
            let Some(evidence) = candidate.slices.get(arrival) else {
                return Err(VolumeError::SliceOutOfRange {
                    index: u32::try_from(arrival).unwrap_or(u32::MAX),
                    count,
                });
            };
            let Ok(index) = u32::try_from(sorted) else {
                return Err(VolumeError::SliceOutOfRange {
                    index: u32::MAX,
                    count,
                });
            };
            volume.place(index, evidence.frame().samples())?;
        }
        Ok(volume)
    }

    /// Write one slice and mark it present. Idempotent: writing a slice
    /// twice replaces its contents and counts it once.
    ///
    /// A successful write drops every level above 0. Those bytes are a
    /// function of level 0, so a write makes them stale. A refused write
    /// leaves them in place.
    ///
    /// # Errors
    ///
    /// [`VolumeError::SliceOutOfRange`] outside the volume, and
    /// [`VolumeError::SliceSizeMismatch`] when the write is not one slice.
    pub fn place(&mut self, n: u32, samples: &[u8]) -> Result<(), VolumeError> {
        let expected = self.data.slice_len();
        if samples.len() != expected {
            return Err(VolumeError::SliceSizeMismatch {
                expected,
                actual: samples.len(),
            });
        }
        self.data.slice_mut(n)?.copy_from_slice(samples);
        self.present.set(n);
        if self.levels.len() > 1 {
            self.data.truncate();
            self.levels.truncate(1);
        }
        Ok(())
    }

    /// How many slices have landed, which drives the loading indicator.
    pub fn present_count(&self) -> u32 {
        self.present.count()
    }

    /// Whether every slice has landed.
    pub fn is_complete(&self) -> bool {
        self.present_count() == self.dims[2]
    }

    /// Brick coordinates whose slices have all landed, x fastest.
    ///
    /// That order is [`BrickGrid::index_of`]. A brick whose z range includes
    /// an absent slice is left out. Uploading it would invent zeros the study
    /// does not contain. The renderer does not read [`SlicePresence`].
    pub fn ready_bricks(&self) -> Vec<[u32; 3]> {
        let grid = self.brick_grid();
        let [gx, gy, gz] = grid.grid;
        let mut ready = Vec::new();
        let mut z = 0u32;
        while z < gz {
            let mut y = 0u32;
            while y < gy {
                let mut x = 0u32;
                while x < gx {
                    let brick = [x, y, z];
                    if brick_is_ready(&grid, &self.present, brick) {
                        ready.push(brick);
                    }
                    x += 1;
                }
                y += 1;
            }
            z += 1;
        }
        ready
    }

    /// Whether the level-0 brick that contains `voxel` has every slice.
    ///
    /// A voxel outside `dims` is false. The check does not allocate and does
    /// not read a coarser level. Membership is the same predicate
    /// [`Volume::ready_bricks`] uses.
    pub fn resident(&self, voxel: [u32; 3]) -> bool {
        let grid = self.brick_grid();
        let Ok(brick) = grid.brick_of(voxel) else {
            return false;
        };
        brick_is_ready(&grid, &self.present, brick)
    }

    /// Copy one ready brick. A brick [`Volume::ready_bricks`] does not list
    /// is refused.
    ///
    /// # Errors
    ///
    /// [`VolumeError::BrickNotReady`] when the brick still has an absent
    /// slice. [`VolumeError::BrickCut`] when the level 0 prefix cannot be cut.
    pub fn cut_ready_brick(&self, brick: [u32; 3]) -> Result<Brick, VolumeError> {
        self.cut_ready_brick_into(brick, Vec::new())
    }

    /// Copy one ready brick into a caller-provided sample buffer.
    ///
    /// Readiness is the same predicate [`Volume::ready_bricks`] uses, tested
    /// on the one brick rather than by scanning the grid, so the hot ray path
    /// does not allocate to ask whether a brick may be cut.
    ///
    /// # Errors
    ///
    /// [`VolumeError::BrickNotReady`] when the brick still has an absent
    /// slice. [`VolumeError::BrickCut`] when the level 0 prefix cannot be cut.
    pub fn cut_ready_brick_into(
        &self,
        brick: [u32; 3],
        samples: Vec<u8>,
    ) -> Result<Brick, VolumeError> {
        let grid = self.brick_grid();
        if !brick_is_ready(&grid, &self.present, brick) {
            return Err(VolumeError::BrickNotReady { brick });
        }
        let prefix = level0_prefix(self)?;
        Brick::cut_into(&grid, brick, prefix, BrickSample::from(self.voxel), samples)
            .map_err(brick_cut_error)
    }

    /// One present slice as little-endian container values in `f32`.
    ///
    /// `place` already stored the container. This does not apply Bits Stored
    /// again. A signed container is `i16`, so the bytes `FD FF` stay `-3`.
    ///
    /// # Errors
    ///
    /// [`VolumeError::SliceNotPresent`] when the presence bit is clear,
    /// including an index at or past the slice count.
    /// [`VolumeError::SliceOutOfRange`] when that bit is set and the store
    /// has no such slice.
    pub fn present_slice_f32(&self, n: u32) -> Result<Vec<f32>, VolumeError> {
        if !self.present.test(n) {
            return Err(VolumeError::SliceNotPresent { index: n });
        }
        let bytes = self.data.slice(n).ok_or(VolumeError::SliceOutOfRange {
            index: n,
            count: self.dims[2],
        })?;
        decode_container(bytes, self.voxel)
    }
}

fn base_len(dims: [u32; 3], kind: VoxelKind) -> usize {
    let voxels = dims.iter().fold(1_usize, |total, dim| {
        total.saturating_mul(usize::try_from(*dim).unwrap_or(0))
    });
    voxels.saturating_mul(kind.bytes_per_voxel())
}

fn level0_prefix(volume: &Volume) -> Result<&[u8], VolumeError> {
    let mut count = 1usize;
    for dim in volume.dims {
        let wide = usize::try_from(dim).map_err(|_err| VolumeError::BrickCut {
            axis: 0,
            value: dim,
        })?;
        count = count.checked_mul(wide).ok_or(VolumeError::BrickCut {
            axis: 0,
            value: dim,
        })?;
    }
    let len = count
        .checked_mul(volume.voxel.bytes_per_voxel())
        .ok_or(VolumeError::BrickCut { axis: 0, value: 0 })?;
    volume
        .data
        .as_bytes()
        .get(..len)
        .ok_or(VolumeError::BrickCut { axis: 0, value: 0 })
}

fn brick_cut_error(error: BrickError) -> VolumeError {
    let (axis, value) = match error {
        BrickError::VoxelOutOfRange { axis, value }
        | BrickError::BrickOutOfRange { axis, value } => (axis, value),
    };
    VolumeError::BrickCut { axis, value }
}

fn decode_container(bytes: &[u8], kind: VoxelKind) -> Result<Vec<f32>, VolumeError> {
    let width = kind.bytes_per_voxel();
    if width == 0 || !bytes.len().is_multiple_of(width) {
        return Err(VolumeError::SliceSizeMismatch {
            expected: width,
            actual: bytes.len(),
        });
    }
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let end = offset.saturating_add(width);
        let Some(chunk) = bytes.get(offset..end) else {
            return Err(VolumeError::SliceSizeMismatch {
                expected: width,
                actual: bytes.len(),
            });
        };
        let value = match kind {
            VoxelKind::U8 => f32::from(byte_at(chunk, 0, width, bytes.len())?),
            VoxelKind::I16 => f32::from(i16::from_le_bytes(le_pair(chunk, width, bytes.len())?)),
            VoxelKind::U16 => f32::from(u16::from_le_bytes(le_pair(chunk, width, bytes.len())?)),
            VoxelKind::F32 => f32::from_le_bytes(le_quad(chunk, width, bytes.len())?),
        };
        out.push(value);
        offset = end;
    }
    Ok(out)
}

fn byte_at(chunk: &[u8], index: usize, width: usize, actual: usize) -> Result<u8, VolumeError> {
    chunk
        .get(index)
        .copied()
        .ok_or(VolumeError::SliceSizeMismatch {
            expected: width,
            actual,
        })
}

fn le_pair(chunk: &[u8], width: usize, actual: usize) -> Result<[u8; 2], VolumeError> {
    Ok([
        byte_at(chunk, 0, width, actual)?,
        byte_at(chunk, 1, width, actual)?,
    ])
}

fn le_quad(chunk: &[u8], width: usize, actual: usize) -> Result<[u8; 4], VolumeError> {
    Ok([
        byte_at(chunk, 0, width, actual)?,
        byte_at(chunk, 1, width, actual)?,
        byte_at(chunk, 2, width, actual)?,
        byte_at(chunk, 3, width, actual)?,
    ])
}

/// Every slice of `brick` has landed, and the brick has a real extent.
fn brick_is_ready(grid: &BrickGrid, present: &SlicePresence, brick: [u32; 3]) -> bool {
    let Ok(origin) = grid.origin_of(brick) else {
        return false;
    };
    let Ok(extent) = grid.extent_of(brick) else {
        return false;
    };
    let [ex, ey, ez] = extent;
    if ex == 0 || ey == 0 || ez == 0 {
        return false;
    }
    let [_, _, oz] = origin;
    let Some(end) = oz.checked_add(ez) else {
        return false;
    };
    let mut slice = oz;
    while slice < end {
        if !present.test(slice) {
            return false;
        }
        slice += 1;
    }
    true
}

impl Budgeted for Volume {
    /// The contiguous allocation. The level axis and the presence set are
    /// bounded by it and are not counted separately.
    fn bytes(&self) -> usize {
        self.data.len()
    }
}

/// Lateral length, in millimetres, that splits the two constructors.
///
/// A longer step is shear to [`Volume::assemble`] and a tilted volume to
/// [`TiltedVolume::assemble`]. A step at or under this bound is orthogonal.
/// Two tilted steps may disagree by at most this length. A real shear is
/// millimetres, and dot-product noise sits far below a micrometre.
const LATERAL_BOUND_MM: f64 = 1e-6;

/// One slice's geometry for assembly: the validated plane and the stored
/// pixel description, whatever carried them. `SliceEvidence` carries them
/// inside a decoded frame and `PlaneRecord` carries them on the header-only
/// path, so both assemble through one `prepare`.
trait SliceInput {
    /// The slice's validated image plane.
    fn plane(&self) -> ImagePlane;

    /// The slice's stored pixel description.
    fn description(&self) -> StoredPixelDescription;
}

impl SliceInput for SliceEvidence {
    fn plane(&self) -> ImagePlane {
        self.frame.plane()
    }

    fn description(&self) -> StoredPixelDescription {
        self.frame.description()
    }
}

impl SliceInput for PlaneRecord {
    fn plane(&self) -> ImagePlane {
        self.plane
    }

    fn description(&self) -> StoredPixelDescription {
        self.description
    }
}

/// Whether assembly refuses a lateral step or keeps one shared step.
enum Shear {
    Refuse,
    Keep,
}

struct Prepared {
    dims: [u32; 3],
    spacing: [f64; 3],
    origin: DVec3,
    direction: DMat3,
    voxel: VoxelKind,
    order: Vec<usize>,
    lateral: DVec3,
}

fn prepare<T: SliceInput>(
    orientation: ImageOrientationPatient,
    slices: &[T],
    shear: Shear,
) -> Result<Prepared, VolumeError> {
    if slices.len() < 2 {
        return Err(VolumeError::TooFewSlices);
    }
    let first = slices.first().ok_or(VolumeError::TooFewSlices)?;
    let first_plane = first.plane();
    let (dims, voxel) = describe(&first.description())?;
    for evidence in slices {
        let plane = evidence.plane();
        if plane.orientation != orientation {
            return Err(VolumeError::NotOneVolume);
        }
        let (held_dims, held_kind) = describe(&evidence.description())?;
        if held_dims != dims || held_kind != voxel {
            return Err(VolumeError::InconsistentDimensions);
        }
        // One volume has one spacing and one slice length. Evidence
        // that disagrees on in-plane spacing, or carries more than one
        // sample per pixel so its frames could never be placed whole,
        // is not one volume, and the answer must not depend on which
        // slice arrived first.
        if plane.spacing() != first_plane.spacing()
            || evidence.description().layout.samples_per_pixel() != 1
        {
            return Err(VolumeError::InconsistentSpacing);
        }
    }
    let normal: DVec3 = first_plane.slice_normal();
    let mut projected: Vec<(f64, DVec3, usize)> = slices
        .iter()
        .enumerate()
        .map(|(arrival, evidence)| {
            let plane = evidence.plane();
            (
                plane.position_vector().dot(normal),
                plane.position_vector(),
                arrival,
            )
        })
        .collect();
    projected.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut first_lateral: Option<DVec3> = None;
    let mut peak_lateral: Option<DVec3> = None;
    let mut disagreement = 0.0_f64;
    for pair in projected.windows(2) {
        if let [lower, upper] = pair {
            // The duplicate bound is 1e-9 mm, a nanometre. Projected
            // positions are f64 dot products of millimetre values, whose
            // noise is far below this, and a real duplicate is exact, so
            // the bound separates the two without a judgement call.
            if (upper.0 - lower.0).abs() <= 1e-9 {
                return Err(VolumeError::DuplicatePosition { at: upper.0 });
            }
            let vector = upper.1 - lower.1;
            let lateral = vector - normal * (upper.0 - lower.0);
            match shear {
                // The shear bound is 1e-6 mm of lateral step, a micrometre,
                // on the same reasoning: geometry noise is far below it and
                // a real shear step is millimetres.
                Shear::Refuse => {
                    if lateral.length() > LATERAL_BOUND_MM {
                        return Err(VolumeError::ShearedVolume {
                            cosine: vector.normalize().dot(normal).abs(),
                        });
                    }
                }
                Shear::Keep => {
                    let longer = match peak_lateral {
                        Some(held) => lateral.length() > held.length(),
                        None => true,
                    };
                    if longer {
                        peak_lateral = Some(lateral);
                    }
                    match first_lateral {
                        None => first_lateral = Some(lateral),
                        Some(held) => {
                            let step = (lateral - held).length();
                            if step > disagreement {
                                disagreement = step;
                            }
                        }
                    }
                }
            }
        }
    }
    let gaps: Vec<f64> = projected
        .windows(2)
        .map(|pair| {
            let upper = pair.get(1).map(|held| held.0).unwrap_or(0.0);
            let lower = pair.first().map(|held| held.0).unwrap_or(0.0);
            upper - lower
        })
        .collect();
    let median = median(&gaps);
    let mut worst = median;
    let mut worst_index = 0_usize;
    let mut worst_departure = 0.0_f64;
    for (index, gap) in gaps.iter().enumerate() {
        let departure = (gap - median).abs();
        if departure > worst_departure {
            worst_departure = departure;
            worst = *gap;
            worst_index = index;
        }
    }
    if worst_departure > median.abs() * 0.005 {
        return Err(VolumeError::NonUniformSpacing {
            median,
            worst,
            index: worst_index,
        });
    }
    let lateral = match shear {
        Shear::Refuse => DVec3::ZERO,
        Shear::Keep => {
            if disagreement > LATERAL_BOUND_MM {
                return Err(VolumeError::InconsistentShear {
                    millimetres: disagreement,
                });
            }
            let Some(lateral) = peak_lateral else {
                return Err(VolumeError::OrthogonalStack);
            };
            if lateral.length() <= LATERAL_BOUND_MM {
                return Err(VolumeError::OrthogonalStack);
            }
            lateral
        }
    };
    let count = u32::try_from(projected.len()).unwrap_or(u32::MAX);
    let volume_dims = [dims[0], dims[1], count];
    let spacing = [
        first_plane.spacing().column_mm(),
        first_plane.spacing().row_mm(),
        median,
    ];
    let origin = projected
        .first()
        .map(|(_, position, _)| *position)
        .unwrap_or(DVec3::ZERO);
    let order: Vec<usize> = projected.iter().map(|(_, _, arrival)| *arrival).collect();
    let orientation = first_plane.orientation;
    let direction = DMat3::from_cols(orientation.row(), orientation.column(), normal);
    Ok(Prepared {
        dims: volume_dims,
        spacing,
        origin,
        direction,
        voxel,
        order,
        lateral,
    })
}

fn describe(description: &StoredPixelDescription) -> Result<([u32; 2], VoxelKind), VolumeError> {
    // A kind `VoxelKind` cannot name refuses rather than borrowing the kind
    // with the same byte width. Signed 8-bit has no variant, and a 32-bit
    // stored container is an integer in this system, not a float, so 32-bit
    // frames refuse here until a description can say float.
    let kind = match (
        description.bits.bits_allocated(),
        description.bits.pixel_representation(),
    ) {
        (8, PixelRepresentation::Unsigned) => VoxelKind::U8,
        (16, PixelRepresentation::Signed) => VoxelKind::I16,
        (16, PixelRepresentation::Unsigned) => VoxelKind::U16,
        (allocated, representation) => {
            return Err(VolumeError::UnsupportedVoxelKind {
                allocated,
                signed: representation == PixelRepresentation::Signed,
            });
        }
    };
    Ok((
        [
            description.dimensions.columns(),
            description.dimensions.rows(),
        ],
        kind,
    ))
}

fn median(gaps: &[f64]) -> f64 {
    let mut sorted = gaps.to_vec();
    sorted.sort_by(|left, right| {
        left.partial_cmp(right)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted.get(middle).copied().unwrap_or(0.0)
    } else {
        let lower = sorted.get(middle.saturating_sub(1)).copied().unwrap_or(0.0);
        let upper = sorted.get(middle).copied().unwrap_or(0.0);
        (lower + upper) / 2.0
    }
}

/// One assembled volume's identity in the decoded tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VolumeKey {
    /// The series the volume was assembled from.
    pub series: SeriesId,
    /// Zero-based timepoint of the assembled volume.
    pub time: u32,
}

/// Assembled volumes in the decoded tier, in their own `Lru` with their own
/// budget, per decision F of the S12 design round. A volume is a decoded
/// thing that is not a frame, and sharing the frame budget would let one
/// volume evict every frame a viewer is holding.
pub struct VolumeCache {
    volumes: Lru<VolumeKey, Volume>,
}

impl VolumeCache {
    /// An empty volume cache holding at most `budget` bytes.
    pub fn new(budget: usize) -> Self {
        Self {
            volumes: Lru::new(CacheTier::Decoded, budget),
        }
    }

    /// Insert a volume, returning what admission displaced or evicted.
    pub fn insert(
        &mut self,
        key: VolumeKey,
        volume: Volume,
    ) -> ocelli_cache::Admission<VolumeKey, Volume> {
        self.volumes.insert(key, volume)
    }

    /// Read a volume. Reading is a use.
    pub fn get(&mut self, key: &VolumeKey) -> Option<&Volume> {
        self.volumes.get(key)
    }

    /// Explicitly release a volume.
    pub fn remove(&mut self, key: &VolumeKey) -> Option<Volume> {
        self.volumes.remove(key)
    }

    /// This cache's pressure signal.
    pub fn pressure(&self) -> Pressure {
        self.volumes.pressure()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }
}

#[cfg(test)]
mod scratch_capacities {
    use super::{Footprint, Level, SlicePresence, ViewBox, Volume, VoxelKind, VoxelStore};
    use glam::DMat3;
    use ocelli_cache::VolumeId;
    use ocelli_core::{Pt, World};

    /// F-121. A 4 by 4 by 4 volume at 1 mm with a 2 by 2 by 2 level 1 at
    /// 2 mm, the fixture the opacity correction uses.
    fn pyramid() -> Volume {
        let dims = [4, 4, 4];
        Volume {
            dims,
            spacing: [1.0, 1.0, 1.0],
            origin: Pt::<World>::new(0.0, 0.0, 0.0),
            direction: DMat3::IDENTITY,
            voxel: VoxelKind::U8,
            data: VoxelStore::new(dims, VoxelKind::U8),
            levels: vec![
                Level {
                    dims,
                    spacing: [1.0; 3],
                    offset: 0,
                },
                Level {
                    dims: [2, 2, 2],
                    spacing: [2.0; 3],
                    offset: 64,
                },
            ],
            present: SlicePresence::new(dims[2]),
            order: Vec::new(),
        }
    }

    #[test]
    fn the_scratch_capacities_cover_a_coarse_to_finer_transition() {
        let volume = pyramid();
        let capacities = volume.ray_scratch_capacities(14);
        assert!(capacities.is_ok(), "the fixture has level 0");
        let Ok((steps, bricks)) = capacities else {
            return;
        };
        assert_eq!((steps, bricks), (4, 14));
        // The worker reserves `steps` flags and `bricks` descriptors once at
        // row registration. Every level's step count and every view's
        // visible count must fit, so refilling them across a coarse-to-finer
        // zoom never grows either vector.
        let mut flags: Vec<u32> = Vec::with_capacity(steps);
        let mut descriptors: Vec<(VolumeId, [u32; 3])> = Vec::with_capacity(bricks);
        let flag_capacity = flags.capacity();
        let descriptor_capacity = descriptors.capacity();
        let view = ViewBox {
            centre: Pt::<World>::new(0.5, 0.5, 0.5),
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            half_extent_mm: [2.0, 2.0, 2.0],
            millimetres_per_pixel: 1.0,
        };
        let mut keys = Vec::new();
        for level in (0..2).rev() {
            let selected = volume.level(level);
            assert!(selected.is_ok(), "the fixture has level {level}");
            let Ok(selected) = selected else {
                return;
            };
            let level_steps = selected.dims[2] as usize;
            assert!(
                level_steps <= steps,
                "level {level} steps exceed the reservation"
            );
            flags.clear();
            flags.resize(level_steps, 0);
            keys.clear();
            let selected_bricks =
                volume.select_bricks(&view, level, Footprint::Cells, VolumeId(1), &mut keys);
            assert!(selected_bricks.is_ok(), "the fixture selects level {level}");
            assert!(
                keys.len() <= bricks,
                "level {level} visible bricks exceed the slot reservation"
            );
            descriptors.clear();
            descriptors.extend(keys.iter().map(|key| (key.volume, key.brick)));
            assert_eq!(
                (flags.capacity(), descriptors.capacity()),
                (flag_capacity, descriptor_capacity),
                "level {level} grew the scratch"
            );
        }
    }
}
