//! Header-only conversion of extracted DICOM attributes to one image plane.
//!
//! The volume worker parses each instance with `ocelli-dicom` and passes the
//! already-extracted values here, because `ocelli-volume` links no
//! `ocelli-dicom` edge and parses no DICOM itself. The geometry is DICOM
//! PS3.3 C.7.6.2.1-1: PixelSpacing is Table C.7-10's spacing between
//! adjacent rows, then the spacing between adjacent columns, and
//! `PixelSpacing::new` keeps that order.

use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient, PixelSpacing,
    StoredPixelDescription,
};

use crate::VolumeError;

/// Build one image plane from already-extracted header values.
///
/// The inputs are the three Image Position (Patient) numbers, the six Image
/// Orientation (Patient) numbers, the two PixelSpacing numbers in DICOM's
/// row-then-column order, Rows, Columns, the Frame of Reference UID string
/// and the stored pixel description. Rows and Columns must agree with the
/// description's own dimensions, because both are extracted from the same
/// header and a disagreement means the extraction is broken. A missing
/// Frame of Reference UID is an empty string.
///
/// # Errors
///
/// [`VolumeError::FrameAttributes`] for a non-finite position, orientation
/// or spacing and for a zero spacing on a non-singleton dimension,
/// [`VolumeError::MissingFrameOfReference`] for an empty
/// Frame of Reference UID, and [`VolumeError::DescriptionMismatch`] when
/// Rows and Columns disagree with the description.
// The eight parameters are the pinned signature: the extracted IPP, IOP,
// PixelSpacing, Rows, Columns, Frame of Reference UID and description.
#[allow(clippy::too_many_arguments)]
pub fn frame_plane(
    position: [f64; 3],
    row_cosine: [f64; 3],
    column_cosine: [f64; 3],
    spacing: [f64; 2],
    rows: u32,
    columns: u32,
    frame_of_reference: &str,
    description: &StoredPixelDescription,
) -> Result<ImagePlane, VolumeError> {
    if frame_of_reference.is_empty() {
        return Err(VolumeError::MissingFrameOfReference);
    }
    if description.dimensions.rows() != rows || description.dimensions.columns() != columns {
        return Err(VolumeError::DescriptionMismatch {
            rows,
            columns,
            description: description.dimensions,
        });
    }
    let position = ImagePositionPatient::new(position).map_err(VolumeError::FrameAttributes)?;
    let orientation = ImageOrientationPatient::new(row_cosine, column_cosine)
        .map_err(VolumeError::FrameAttributes)?;
    let spacing =
        PixelSpacing::new(spacing[0], spacing[1]).map_err(VolumeError::FrameAttributes)?;
    let dimensions = ImageDimensions::new(rows, columns).map_err(VolumeError::FrameAttributes)?;
    ImagePlane::new(position, orientation, spacing, dimensions)
        .map_err(VolumeError::FrameAttributes)
}
