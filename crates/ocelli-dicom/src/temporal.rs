//! Temporal grouping for legacy and enhanced DICOM frames, F-124.

use dicom_core::{Tag, VR};
use ocelli_pixel::ImagePlane;

use crate::frame_geometry::{cosines_agree, positions_coincide, spacing_agrees};
use crate::{
    FunctionalGroupSource, MetadataElement, MetadataSet, MetadataValue, MultiframeMetadata,
    TopLevelFallback,
};

const CLASSIC_POSITION: Tag = Tag(0x0020, 0x0100);
const TEMPORAL_COUNT: Tag = Tag(0x0020, 0x0105);
const FRAME_CONTENT: Tag = Tag(0x0020, 0x9111);
const ENHANCED_POSITION: Tag = Tag(0x0020, 0x9128);

/// A temporal mapping could not be derived from the supplied evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[expect(
    clippy::enum_variant_names,
    reason = "the approved refusal inventory names the temporal axis explicitly"
)]
pub enum TemporalError {
    /// A declared time axis has a missing or malformed position or frame.
    #[error("temporal-position-missing")]
    TemporalPositionMissing,
    /// The declared time count is absent, malformed or inconsistent.
    #[error("temporal-count-disagreement")]
    TemporalCountDisagreement,
    /// A declared timepoint or spatial slice is absent.
    #[error("temporal-gap")]
    TemporalGap,
    /// One timepoint contains multiple frames at a single spatial position.
    #[error("temporal-duplicate")]
    TemporalDuplicate,
    /// The frame of reference or image geometry differs across timepoints.
    #[error("temporal-geometry-mismatch")]
    TemporalGeometryMismatch,
}

/// Read Temporal Position Identifier (0020,0100), the legacy one-based IS.
///
/// # Errors
/// Refuses a present value that is not one positive integer.
pub fn classic_temporal_position(metadata: &MetadataSet) -> Result<Option<u32>, TemporalError> {
    positive_is(
        metadata.get(CLASSIC_POSITION),
        TemporalError::TemporalPositionMissing,
    )
}

/// Read the addressed frame's Temporal Position Index (0020,9128), a UL in
/// Frame Content Sequence (DICOM PS3.3 C.7.6.16).
///
/// # Errors
/// Refuses malformed functional groups, an invalid frame index or an invalid index value.
pub fn enhanced_temporal_position(
    metadata: &MetadataSet,
    frame: u32,
) -> Result<Option<u32>, TemporalError> {
    let multi =
        MultiframeMetadata::new(metadata).map_err(|_| TemporalError::TemporalPositionMissing)?;
    let frame = usize::try_from(frame).map_err(|_| TemporalError::TemporalPositionMissing)?;
    let found = multi
        .resolve(
            frame,
            FRAME_CONTENT,
            ENHANCED_POSITION,
            TopLevelFallback::Disallowed,
        )
        .map_err(|_| TemporalError::TemporalPositionMissing)?;
    let Some(found) = found else { return Ok(None) };
    let element = found.element();
    if found.source() == FunctionalGroupSource::PerFrame(frame)
        && found.duplicate_sources().is_empty()
        && let (VR::UL, MetadataValue::Unsigned32(values)) = (element.vr(), element.value())
        && let [position] = values.as_slice()
        && *position > 0
    {
        return Ok(Some(*position));
    }
    Err(TemporalError::TemporalPositionMissing)
}

/// Read the positive Number of Temporal Positions (0020,0105).
///
/// # Errors
/// Refuses a present value that is not one positive integer.
pub fn temporal_count(metadata: &MetadataSet) -> Result<Option<u32>, TemporalError> {
    positive_is(
        metadata.get(TEMPORAL_COUNT),
        TemporalError::TemporalCountDisagreement,
    )
}

fn positive_is(
    element: Option<&MetadataElement>,
    error: TemporalError,
) -> Result<Option<u32>, TemporalError> {
    let Some(element) = element else {
        return Ok(None);
    };
    if let (VR::IS, MetadataValue::Text(values)) = (element.vr(), element.value())
        && let [value] = values.as_slice()
        && value.len() <= 12
        && let Ok(number) = value.trim_matches(' ').parse::<i32>()
        && number > 0
    {
        return u32::try_from(number).map(Some).map_err(|_| error);
    }
    Err(error)
}

/// One frame descriptor in the consumer's original display order.
#[derive(Clone, Copy, Debug)]
pub struct TemporalFrame<'a> {
    /// One-based Temporal Position Identifier or Index.
    pub position: Option<u32>,
    /// Number of Temporal Positions declared by the source object.
    pub count: Option<u32>,
    /// Frame of Reference UID, required for geometry across time.
    pub frame_of_reference: Option<&'a str>,
    /// The spatial plane derived from the addressed frame's own metadata.
    pub plane: Option<ImagePlane>,
}

/// The zero-based time and spatial coordinates of a display index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporalSlot {
    /// Zero-based timepoint.
    pub time: u32,
    /// Zero-based slice within that timepoint, on the ascending stack normal.
    pub slice: u32,
}

/// Verified indexes between the caller's display order and time and slice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeGroups {
    /// Each timepoint's ordered original display indexes.
    pub time_groups: Vec<Vec<u32>>,
    /// Coordinates at each original display index.
    pub inverse: Vec<TemporalSlot>,
}

/// Group one series into timepoints by explicit temporal tags and patient geometry.
/// An ordinary series with neither temporal element returns `None`.
///
/// # Errors
/// Refuses partial, non-dense or inconsistent tags, missing or duplicate slices,
/// or frames whose geometry cannot be matched across timepoints.
pub fn group_time_frames(
    frames: &[TemporalFrame<'_>],
) -> Result<Option<TimeGroups>, TemporalError> {
    use TemporalError as Error;
    if frames
        .iter()
        .all(|frame| frame.position.is_none() && frame.count.is_none())
    {
        return Ok(None);
    }
    let head = frames.first().ok_or(Error::TemporalGap)?;
    let times = head.count.ok_or(Error::TemporalCountDisagreement)?;
    let count = usize::try_from(times).map_err(|_| Error::TemporalCountDisagreement)?;
    if count == 0 || count > frames.len() {
        return Err(Error::TemporalCountDisagreement);
    }
    if frames.iter().any(|frame| frame.count != Some(times)) {
        return Err(Error::TemporalCountDisagreement);
    }
    let reference = head
        .frame_of_reference
        .filter(|uid| !uid.is_empty())
        .ok_or(Error::TemporalGeometryMismatch)?;
    let first = head.plane.ok_or(Error::TemporalGeometryMismatch)?;
    let normal = first.slice_normal();
    let origin = first.position_vector();
    let mut groups = vec![Vec::new(); count];
    for (index, frame) in frames.iter().enumerate() {
        let position = frame
            .position
            .and_then(|position| position.checked_sub(1))
            .ok_or(Error::TemporalPositionMissing)?;
        let group = usize::try_from(position)
            .ok()
            .and_then(|time| groups.get_mut(time))
            .ok_or(Error::TemporalGap)?;
        let plane = frame.plane.ok_or(Error::TemporalGeometryMismatch)?;
        if frame.frame_of_reference != Some(reference) || !plane_compatible(first, plane) {
            return Err(Error::TemporalGeometryMismatch);
        }
        let offset = (plane.position_vector() - origin).dot(normal);
        if !offset.is_finite() {
            return Err(Error::TemporalGeometryMismatch);
        }
        let index = u32::try_from(index).map_err(|_| Error::TemporalGap)?;
        group.push((offset, plane, index));
    }
    for group in &mut groups {
        group.sort_unstable_by(|left, right| left.0.total_cmp(&right.0));
        if group
            .windows(2)
            .any(|pair| matches!(pair, [a, b] if positions_coincide(a.0, b.0)))
        {
            return Err(Error::TemporalDuplicate);
        }
    }
    let baseline = groups
        .first()
        .filter(|group| !group.is_empty())
        .ok_or(Error::TemporalGap)?;
    let mut time_groups = Vec::with_capacity(count);
    let mut inverse = vec![TemporalSlot { time: 0, slice: 0 }; frames.len()];
    for (time, group) in groups.iter().enumerate() {
        if group.len() != baseline.len() {
            return Err(Error::TemporalGap);
        }
        let time = u32::try_from(time).map_err(|_| Error::TemporalGap)?;
        let mut indexes = Vec::with_capacity(group.len());
        for (slice, ((_, actual, index), (_, expected, _))) in
            group.iter().zip(baseline).enumerate()
        {
            if !actual
                .position_vector()
                .to_array()
                .into_iter()
                .zip(expected.position_vector().to_array())
                .all(|(left, right)| positions_coincide(left, right))
            {
                return Err(Error::TemporalGeometryMismatch);
            }
            let slice = u32::try_from(slice).map_err(|_| Error::TemporalGap)?;
            let reverse = usize::try_from(*index)
                .ok()
                .and_then(|index| inverse.get_mut(index))
                .ok_or(Error::TemporalGap)?;
            *reverse = TemporalSlot { time, slice };
            indexes.push(*index);
        }
        time_groups.push(indexes);
    }
    Ok(Some(TimeGroups {
        time_groups,
        inverse,
    }))
}

fn plane_compatible(reference: ImagePlane, plane: ImagePlane) -> bool {
    plane.dimensions() == reference.dimensions()
        && spacing_agrees(plane.spacing(), reference.spacing())
        && cosines_agree(plane.orientation().row(), reference.orientation().row())
        && cosines_agree(
            plane.orientation().column(),
            reference.orientation().column(),
        )
}
