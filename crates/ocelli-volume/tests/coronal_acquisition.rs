//! F-203 slice A, Fixture P, a coronally acquired stack under patient names.
//!
//! Image Orientation Patient is `1\0\0\0\0\-1`, so the row cosine is
//! `(1, 0, 0)` and the column cosine is `(0, 0, -1)`. The slice normal is
//! their cross product `(0, 1, 0)`, PS3.3 C.7.6.2.1-1, so slices at Image
//! Position Patient `(0, 10k, 0)` are distinct and an Image Position Patient
//! of `(0, 0, 10k)` would project every slice to 0 on that normal and refuse
//! as a duplicate. Voxel `(i, j, k)` sits at `(1.6i, 10k, -0.8j)` and holds
//! `100k + 10j + i`, with spacing `[1.6, 0.8, 10.0]`.

use ocelli_cache::{DecodedFrame, ShapeError, ShapeRejection};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelError, PixelRepresentation, PixelSpacing, SampleLayout,
    StoredBits, StoredPixelDescription,
};
use ocelli_volume::{
    FrameOfReferenceUid, OrthoPlane, PlaneName, PlaneSample, Volume, VolumeError, group_volumes,
    named_plane,
};

/// Why a fixture frame or its attributes were refused, named for the failure
/// output.
enum FixtureError {
    /// A description, layout or plane helper refused its own attributes.
    Pixel(PixelError),
    /// The constructor refused the assembled frame.
    Shape(ShapeError),
    /// Assembly or reslice refused the candidate or the plane.
    Volume(VolumeError),
}

impl core::fmt::Debug for FixtureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Pixel(error) => f.debug_tuple("Pixel").field(error).finish(),
            Self::Shape(error) => f.debug_tuple("Shape").field(error).finish(),
            Self::Volume(error) => f.debug_tuple("Volume").field(error).finish(),
        }
    }
}

impl From<PixelError> for FixtureError {
    fn from(error: PixelError) -> Self {
        Self::Pixel(error)
    }
}

impl From<ShapeRejection> for FixtureError {
    fn from(rejection: ShapeRejection) -> Self {
        Self::Shape(rejection.error)
    }
}

impl From<VolumeError> for FixtureError {
    fn from(error: VolumeError) -> Self {
        Self::Volume(error)
    }
}

/// One slice of Fixture P. Slice k sits at `(0, 10k, 0)` and holds
/// `100k + 10j + i` at voxel `(i, j, k)`.
fn fixture_p_frame(k: u32, position: [f64; 3]) -> Result<DecodedFrame, FixtureError> {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?;
    let dimensions = ImageDimensions::new(3, 4)?;
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let plane = ImagePlane::new(
        ImagePositionPatient::new(position)?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 0.0, -1.0])?,
        PixelSpacing::new(0.8, 1.6)?,
        dimensions,
    )?;
    let samples: Vec<u8> = (0_u32..3)
        .flat_map(|j| (0_u32..4).map(move |i| u8::try_from(100 * k + 10 * j + i).unwrap_or(0)))
        .collect();
    Ok(DecodedFrame::new(description, plane, samples)?)
}

fn fixture_p_volume() -> Result<Volume, FixtureError> {
    let inputs = vec![
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(0, [0.0, 0.0, 0.0])?,
        ),
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(1, [0.0, 10.0, 0.0])?,
        ),
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(2, [0.0, 20.0, 0.0])?,
        ),
    ];
    let mut candidates = group_volumes(inputs);
    let candidate = candidates
        .pop()
        .ok_or(FixtureError::Pixel(PixelError::InvalidDimensions))?;
    Ok(Volume::construct(candidate)?)
}

fn pixel(image: &ocelli_volume::OrthoImage, column: u32, row: u32) -> PlaneSample {
    let width = usize::try_from(image.width).unwrap_or(0);
    let index = usize::try_from(row).unwrap_or(0) * width + usize::try_from(column).unwrap_or(0);
    image
        .samples
        .get(index)
        .copied()
        .unwrap_or(PlaneSample::Absent)
}

#[test]
fn the_acquisition_step_lies_on_the_normal() -> Result<(), FixtureError> {
    let volume = fixture_p_volume()?;
    assert!(
        volume
            .spacing
            .iter()
            .zip([1.6, 0.8, 10.0])
            .all(|(held, want)| (held - want).abs() < 1e-12)
    );
    assert_eq!(
        (volume.origin.x, volume.origin.y, volume.origin.z),
        (0.0, 0.0, 0.0)
    );
    // The same slices at (0, 0, 10k) project to 0 on the normal (0, 1, 0),
    // so assembly refuses a duplicate instead of inventing a spacing.
    let inputs = vec![
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(0, [0.0, 0.0, 0.0])?,
        ),
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(1, [0.0, 0.0, 10.0])?,
        ),
        (
            FrameOfReferenceUid("1.2.3".to_owned()),
            fixture_p_frame(2, [0.0, 0.0, 20.0])?,
        ),
    ];
    let mut candidates = group_volumes(inputs);
    let candidate = candidates
        .pop()
        .ok_or(FixtureError::Pixel(PixelError::InvalidDimensions))?;
    assert!(matches!(
        Volume::construct(candidate),
        Err(VolumeError::DuplicatePosition { .. })
    ));
    Ok(())
}

#[test]
fn patient_names_serve_patient_planes_of_the_coronal_acquisition() -> Result<(), FixtureError> {
    let volume = fixture_p_volume()?;
    // Patient sagittal: the still axis is the volume axis nearest patient x,
    // axis 0, at the still index 2 passed below. Any centre default and its
    // rounding belong to the slice B caller. The display row is viewRight
    // (0, 1, 0),
    // which is axis 2, and the display column is -viewUp (0, 0, -1), which
    // is axis 1. Width 3, height 3, column_mm 10, row_mm 0.8. Pixel (2, 1)
    // is voxel (2, 1, 2) = 212 at (3.2, 20, -0.8).
    let sagittal = named_plane(&volume, PlaneName::Sagittal, 2)?;
    assert_eq!(sagittal.image.width, 3);
    assert_eq!(sagittal.image.height, 3);
    assert!((sagittal.image.column_mm - 10.0).abs() < 1e-12);
    assert!((sagittal.image.row_mm - 0.8).abs() < 1e-12);
    assert!((sagittal.origin.x - 3.2).abs() < 1e-12);
    assert!((sagittal.origin.y - 0.0).abs() < 1e-12);
    assert!((sagittal.origin.z - 0.0).abs() < 1e-12);
    assert_eq!(pixel(&sagittal.image, 2, 1), PlaneSample::Present(212.0));
    // A volume-axis plane served under the patient name reads the
    // transposed voxel (2, 2, 1) = 122 at the same pixel, which is the
    // defect this mapping refuses.
    let by_volume_axis = volume.reslice(OrthoPlane::Sagittal { column: 2.0 })?;
    assert_eq!(pixel(&by_volume_axis, 2, 1), PlaneSample::Present(122.0));
    // Patient axial: the still axis is the volume axis nearest patient z,
    // axis 1, at the still index 1 passed below. The display row is
    // viewRight (1, 0, 0)
    // on axis 0 and the display column is -viewUp (0, 1, 0) on axis 2.
    // Pixel (2, 0) is voxel (2, 1, 0) = 12.
    let axial = named_plane(&volume, PlaneName::Axial, 1)?;
    assert_eq!(axial.image.width, 4);
    assert_eq!(axial.image.height, 3);
    assert!((axial.image.column_mm - 1.6).abs() < 1e-12);
    assert!((axial.image.row_mm - 10.0).abs() < 1e-12);
    assert_eq!(pixel(&axial.image, 2, 0), PlaneSample::Present(12.0));
    // Acquired is the acquisition's own plane at the centre slice k = 1.
    // Pixel (2, 0) is voxel (2, 0, 1) = 102.
    let acquired = named_plane(&volume, PlaneName::Acquired, 1)?;
    assert!((acquired.image.column_mm - 1.6).abs() < 1e-12);
    assert!((acquired.image.row_mm - 0.8).abs() < 1e-12);
    assert_eq!(pixel(&acquired.image, 2, 0), PlaneSample::Present(102.0));
    // Patient coronal coincides with the acquisition plane here. Pixel
    // (2, 1) is voxel (2, 1, 1) = 112.
    let coronal = named_plane(&volume, PlaneName::Coronal, 1)?;
    assert_eq!(pixel(&coronal.image, 2, 1), PlaneSample::Present(112.0));
    // Every named plane of the fixture has zero Absent samples, because no
    // index is recomputed in floating point.
    for plane in [sagittal, axial, acquired, coronal] {
        assert!(
            plane
                .image
                .samples
                .iter()
                .all(|held| matches!(held, PlaneSample::Present(_)))
        );
    }
    Ok(())
}
