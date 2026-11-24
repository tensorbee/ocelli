//! F-203 slice A, the AC1 to AC5 fixtures of the MPR design plan.
//!
//! Fixture N is a three-slice stack, four columns and three rows, with
//! Image Orientation Patient `1\0\0\0\1\0` and Image Position Patient
//! `(0, 0, 10k)` for slice k. PixelSpacing `0.8\1.6` means adjacent rows are
//! 0.8 mm apart and adjacent columns are 1.6 mm apart, DICOM PS3.3
//! Table C.7-10, so the row cosine carries the 1.6 mm column step and the
//! column cosine carries the 0.8 mm row step, PS3.3 C.7.6.2.1-1. The stored
//! value of voxel `(i, j, k)` is `100k + 10j + i`.
//!
//! Every expected value below is hand-computed from PS3.3 C.7.6.2.1.1 before
//! it is allowed to pass. Spacing between slices is the projected
//! Image Position Patient gap and never a stored tag.

use ocelli_cache::{DecodedFrame, ShapeError, ShapeRejection};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelError, PixelRepresentation, PixelSpacing, SampleLayout,
    StoredBits, StoredPixelDescription,
};
use ocelli_volume::{
    FrameOfReferenceUid, ObliquePlane, OrthoImage, OrthoPlane, PlaneName, PlaneSample,
    TiltedVolume, Volume, VolumeError, group_volumes, named_plane, oblique_plane,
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

// The test harness reads these payloads through Debug. An explicit formatter
// retains both underlying reasons without a dead-code lint allowance.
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

/// One slice of Fixture N. Slice k sits at `(0, 0, 10k)` and holds
/// `100k + 10j + i` at voxel `(i, j, k)`.
fn fixture_n_frame(k: u32) -> Result<DecodedFrame, FixtureError> {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?;
    let dimensions = ImageDimensions::new(3, 4)?;
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let plane = ImagePlane::new(
        ImagePositionPatient::new([0.0, 0.0, 10.0 * f64::from(k)])?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?,
        PixelSpacing::new(0.8, 1.6)?,
        dimensions,
    )?;
    let samples: Vec<u8> = (0_u32..3)
        .flat_map(|j| (0_u32..4).map(move |i| u8::try_from(100 * k + 10 * j + i).unwrap_or(0)))
        .collect();
    Ok(DecodedFrame::new(description, plane, samples)?)
}

/// The fixture volume, slices arriving in ascending k.
fn fixture_n_volume() -> Result<Volume, FixtureError> {
    let inputs = vec![
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(0)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(1)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(2)?),
    ];
    let mut candidates = group_volumes(inputs);
    let candidate = candidates
        .pop()
        .ok_or(FixtureError::Pixel(PixelError::InvalidDimensions))?;
    Ok(Volume::construct(candidate)?)
}

/// The one sample of an image at pixel `(column, row)`, x-fastest.
fn pixel(image: &OrthoImage, column: u32, row: u32) -> PlaneSample {
    let width = usize::try_from(image.width).unwrap_or(0);
    let index = usize::try_from(row).unwrap_or(0) * width + usize::try_from(column).unwrap_or(0);
    image
        .samples
        .get(index)
        .copied()
        .unwrap_or(PlaneSample::Absent)
}

/// The patient point of plane pixel `(c, r)`, the `ObliquePlane` equation of
/// PS3.3 C.7.6.2.1-1 that `ortho.rs` states once.
fn plane_point(plane: &ObliquePlane, c: u32, r: u32) -> [f64; 3] {
    let along_row = f64::from(c) * plane.column_mm;
    let along_column = f64::from(r) * plane.row_mm;
    let point = glam::DVec3::new(plane.origin.x, plane.origin.y, plane.origin.z)
        + plane.row * along_row
        + plane.column * along_column;
    [point.x, point.y, point.z]
}

#[test]
fn ac1_non_square_pixels_report_column_then_row_spacing() -> Result<(), FixtureError> {
    let volume = fixture_n_volume()?;
    // spacing is column, row, slice, PS3.3 C.7.6.2.1.1. A writer that swaps
    // PixelSpacing reports (0.8, 1.6, 10.0) and cannot pass.
    assert_eq!(volume.dims, [4, 3, 3]);
    assert!(
        volume
            .spacing
            .iter()
            .zip([1.6, 0.8, 10.0])
            .all(|(held, want)| (held - want).abs() < 1e-12)
    );
    // voxel_world([2, 1, 1]) = (1.6*2, 0.8*1, 10*1) = (3.2, 0.8, 10.0).
    let point = volume.voxel_world([2.0, 1.0, 1.0]);
    assert!((point.x - 3.2).abs() < 1e-12);
    assert!((point.y - 0.8).abs() < 1e-12);
    assert!((point.z - 10.0).abs() < 1e-12);
    // The axial plane at k = 1 is 4 by 3 with column_mm 1.6 and row_mm 0.8,
    // and pixel (2, 1) is voxel (2, 1, 1) = 112.
    let axial = volume.reslice(OrthoPlane::Axial { slice: 1.0 })?;
    assert_eq!(axial.width, 4);
    assert_eq!(axial.height, 3);
    assert!((axial.column_mm - 1.6).abs() < 1e-12);
    assert!((axial.row_mm - 0.8).abs() < 1e-12);
    assert_eq!(pixel(&axial, 2, 1), PlaneSample::Present(112.0));
    Ok(())
}

#[test]
fn ac2_patient_space_oblique_sampling_reads_the_volume() -> Result<(), FixtureError> {
    let volume = fixture_n_volume()?;
    // Pixel (c, r) of this plane sits at (1.6c, 0, 10r), so pixel (2, 1)
    // asks voxel (2, 0, 1) = 102. A writer that treats the output pixel as
    // a voxel index reads the transposed voxel (2, 1, 0) = 12 instead.
    let plane = ObliquePlane {
        origin: ocelli_core::Pt::new(0.0, 0.0, 0.0),
        row: glam::DVec3::new(1.0, 0.0, 0.0),
        column: glam::DVec3::new(0.0, 0.0, 1.0),
        columns: 4,
        rows: 3,
        column_mm: 1.6,
        row_mm: 10.0,
    };
    let image = volume.reslice_oblique(plane)?;
    assert_eq!(pixel(&image, 2, 1), PlaneSample::Present(102.0));
    // A fractional origin asks the trilinear blend of voxels (0, 0, 1) and
    // (1, 0, 1), which is (100 + 101) / 2 = 100.5. Snapping to the nearest
    // ortho plane cannot produce this value.
    let shifted = ObliquePlane {
        origin: ocelli_core::Pt::new(0.8, 0.0, 10.0),
        ..plane
    };
    let image = volume.reslice_oblique(shifted)?;
    let held = pixel(&image, 0, 0);
    assert!(
        matches!(held, PlaneSample::Present(value) if (value - 100.5).abs() < 1e-6),
        "expected the 100.5 blend, got {held:?}"
    );
    // One column past the volume is absent, not a stored zero and not a
    // wrapped read of column 0.
    let wide = ObliquePlane {
        columns: 5,
        ..plane
    };
    let image = volume.reslice_oblique(wide)?;
    assert_eq!(pixel(&image, 4, 0), PlaneSample::Absent);
    assert_eq!(pixel(&image, 4, 2), PlaneSample::Absent);
    Ok(())
}

#[test]
fn ac3_slice_spacing_is_the_projected_ipp_gap() -> Result<(), FixtureError> {
    // The crate carries no SpacingBetweenSlices element and must never read
    // one, docs/lld/volumes.md. The worker-path twin of this row stages real
    // DICOM bytes whose (0018,0088) is 5.0 while the projected gaps are 10.0,
    // and it lives in the volume worker's Rust path, not here. This row pins
    // that the crate derives 10.0 from the projected positions alone.
    let volume = fixture_n_volume()?;
    assert!((volume.spacing[2] - 10.0).abs() < 1e-12);
    let coronal = volume.reslice(OrthoPlane::Coronal { row: 1.0 })?;
    assert!((coronal.row_mm - 10.0).abs() < 1e-12);
    assert!((coronal.column_mm - 1.6).abs() < 1e-12);
    Ok(())
}

#[test]
fn ac4_reversed_arrival_still_sorts_by_projection() -> Result<(), FixtureError> {
    // The slices arrive k = 2, 1, 0. The origin is the lowest projected
    // position, so it is (0, 0, 0) and not the first arrival's (0, 0, 20).
    let inputs = vec![
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(2)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(1)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(0)?),
    ];
    let mut candidates = group_volumes(inputs);
    let volume = Volume::construct(
        candidates
            .pop()
            .ok_or(FixtureError::Pixel(PixelError::InvalidDimensions))?,
    )?;
    assert_eq!(
        (volume.origin.x, volume.origin.y, volume.origin.z),
        (0.0, 0.0, 0.0)
    );
    assert_eq!(volume.order, [2, 1, 0]);
    // Axial 0 shows slice 0's values, 10*row + column at pixel (column, row).
    let axial = volume.reslice(OrthoPlane::Axial { slice: 0.0 })?;
    for row in 0_u32..3 {
        for column in 0_u32..4 {
            let want = f32::from(u8::try_from(10 * row + column).unwrap_or(0));
            assert_eq!(pixel(&axial, column, row), PlaneSample::Present(want));
        }
    }
    Ok(())
}

#[test]
fn ac5_tilted_stack_is_sheared_to_assemble_and_kept_by_tilted() -> Result<(), FixtureError> {
    // The inter-slice vector is (0.3, 0, 10). Its projection on the normal
    // is 10 and its lateral part is (0.3, 0, 0), so Volume::assemble refuses
    // shear with cosine 10 / sqrt(10^2 + 0.3^2) and TiltedVolume::assemble
    // keeps the step. No gantry tilt tag exists in this fixture.
    let inputs = vec![
        (FrameOfReferenceUid("1.2.3".to_owned()), fixture_n_frame(0)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), tilted_frame(1.0)?),
        (FrameOfReferenceUid("1.2.3".to_owned()), tilted_frame(2.0)?),
    ];
    let mut candidates = group_volumes(inputs);
    let candidate = candidates
        .pop()
        .ok_or(FixtureError::Pixel(PixelError::InvalidDimensions))?;
    match Volume::assemble(candidate.clone()) {
        Err(VolumeError::ShearedVolume { cosine }) => {
            let want = 10.0 / (100.0_f64 + 0.3 * 0.3).sqrt();
            assert!((cosine - want).abs() < 1e-12);
        }
        other => assert!(
            matches!(other, Err(VolumeError::ShearedVolume { .. })),
            "expected ShearedVolume, got {other:?}"
        ),
    }
    let tilted = TiltedVolume::assemble(candidate)?;
    assert!(
        tilted
            .lateral
            .iter()
            .zip([0.3_f64, 0.0, 0.0])
            .all(|(held, want)| held.to_bits() == want.to_bits())
    );
    assert!((tilted.lateral_length() - 0.3).abs() < 1e-12);
    Ok(())
}

/// Slice k of the tilted stack, same orientation and spacing as Fixture N.
fn tilted_frame(k: f64) -> Result<DecodedFrame, FixtureError> {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?;
    let dimensions = ImageDimensions::new(3, 4)?;
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let plane = ImagePlane::new(
        ImagePositionPatient::new([0.3 * k, 0.0, 10.0 * k])?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?,
        PixelSpacing::new(0.8, 1.6)?,
        dimensions,
    )?;
    let samples = vec![0_u8; 12];
    Ok(DecodedFrame::new(description, plane, samples)?)
}

#[test]
fn ac6_named_planes_are_patient_space_planes_of_fixture_n() -> Result<(), FixtureError> {
    let volume = fixture_n_volume()?;
    // Sagittal, PS3.3 C.7.6.2.1-1 with the display axes of
    // `MPR_CAMERA_VALUES`, cornerstone3D 5.8.2 mprCameraValues.js. The still
    // axis is the volume axis nearest patient x, axis 0, at the centre
    // index 2. The display row is viewRight (0, 1, 0) on axis 1 and the
    // display column is -viewUp (0, 0, -1) on axis 2 reversed, so row 0 is
    // the superior end. Pixel (1, 1) is voxel (2, 1, 1) = 112 and
    // pixel (1, 0) is voxel (2, 1, 2) = 212.
    let sagittal = named_plane(&volume, PlaneName::Sagittal)?;
    assert_eq!(sagittal.image.width, 3);
    assert_eq!(sagittal.image.height, 3);
    assert!((sagittal.image.column_mm - 0.8).abs() < 1e-12);
    assert!((sagittal.image.row_mm - 10.0).abs() < 1e-12);
    assert!((sagittal.origin.x - 3.2).abs() < 1e-12);
    assert!((sagittal.origin.y - 0.0).abs() < 1e-12);
    assert!((sagittal.origin.z - 20.0).abs() < 1e-12);
    assert_eq!(pixel(&sagittal.image, 1, 1), PlaneSample::Present(112.0));
    assert_eq!(pixel(&sagittal.image, 1, 0), PlaneSample::Present(212.0));
    assert!(
        sagittal
            .image
            .samples
            .iter()
            .all(|held| matches!(held, PlaneSample::Present(_)))
    );
    // Coronal. The still axis is axis 1 at the centre index 1. The display
    // row is viewRight (1, 0, 0) on axis 0 and the display column is
    // -viewUp (0, 0, -1) on axis 2 reversed, so pixel (3, 0) is voxel
    // (3, 1, 2) = 213 and not the feet-up 13.
    let coronal = named_plane(&volume, PlaneName::Coronal)?;
    assert_eq!(coronal.image.width, 4);
    assert_eq!(coronal.image.height, 3);
    assert!((coronal.image.column_mm - 1.6).abs() < 1e-12);
    assert!((coronal.image.row_mm - 10.0).abs() < 1e-12);
    assert_eq!(pixel(&coronal.image, 3, 0), PlaneSample::Present(213.0));
    assert_eq!(pixel(&coronal.image, 2, 1), PlaneSample::Present(112.0));
    assert!(
        coronal
            .image
            .samples
            .iter()
            .all(|held| matches!(held, PlaneSample::Present(_)))
    );
    // Axial. The still axis is axis 2 at the centre index 1, the display row
    // is (1, 0, 0) on axis 0 and the display column is -viewUp (0, 1, 0) on
    // axis 1. Pixel (2, 1) is voxel (2, 1, 1) = 112.
    let axial = named_plane(&volume, PlaneName::Axial)?;
    assert_eq!(axial.image.width, 4);
    assert_eq!(axial.image.height, 3);
    assert!((axial.image.column_mm - 1.6).abs() < 1e-12);
    assert!((axial.image.row_mm - 0.8).abs() < 1e-12);
    assert_eq!(pixel(&axial.image, 2, 1), PlaneSample::Present(112.0));
    assert!(
        axial
            .image
            .samples
            .iter()
            .all(|held| matches!(held, PlaneSample::Present(_)))
    );
    // Acquired is the volume's own slice plane at the centre index.
    let acquired = named_plane(&volume, PlaneName::Acquired)?;
    assert_eq!(pixel(&acquired.image, 2, 1), PlaneSample::Present(112.0));
    assert!(
        acquired
            .image
            .samples
            .iter()
            .all(|held| matches!(held, PlaneSample::Present(_)))
    );
    Ok(())
}

#[test]
fn the_oblique_constructor_rotates_30_and_30_about_the_volume_centre() -> Result<(), FixtureError> {
    let volume = fixture_n_volume()?;
    // Base axial at k = 1. The first rotation turns axial viewUp (0,-1,0)
    // about viewRight (1,0,0) by 30 degrees, right-handed, to
    // (0, -0.866025, -0.5), so the display column, the negated rotated
    // viewUp, is (0, 0.866025, 0.5). The second turns the display row
    // (1,0,0) about that rotated viewUp by 30 degrees to
    // (0.866025, -0.25, 0.433013). The output spacing is the smallest of
    // the volume's spacings, 0.8. The projected bounding box gives half
    // extents 6.6086 mm along the row and 5.6928 mm along the column, so
    // 13.2172 / 0.8 + 1 = 17.52 rounds up to 19 columns and
    // 11.3856 / 0.8 + 1 = 15.23 rounds up to 17 rows.
    let plane = oblique_plane(&volume, PlaneName::Axial, 1.0, 30.0, 30.0)?;
    assert_eq!(plane.columns, 19);
    assert_eq!(plane.rows, 17);
    assert!((plane.column_mm - 0.8).abs() < 1e-12);
    assert!((plane.row_mm - 0.8).abs() < 1e-12);
    for (held, want) in plane.row.to_array().iter().zip([0.866025, -0.25, 0.433013]) {
        assert!((held - want).abs() < 1e-6);
    }
    for (held, want) in plane.column.to_array().iter().zip([0.0, 0.866025, 0.5]) {
        assert!((held - want).abs() < 1e-6);
    }
    // The centre pixel (9, 8) sits at the volume centre (2.4, 0.8, 10.0),
    // pixel (10, 8) at (3.092820, 0.6, 10.346410) and pixel (9, 9) at
    // (2.4, 1.492820, 10.4).
    for (at, want) in [
        ((9_u32, 8_u32), [2.4, 0.8, 10.0]),
        ((10, 8), [3.092820, 0.6, 10.346410]),
        ((9, 9), [2.4, 1.492820, 10.4]),
    ] {
        let held = plane_point(&plane, at.0, at.1);
        for (held_component, want_component) in held.iter().zip(want.iter()) {
            assert!((held_component - want_component).abs() < 1e-6);
        }
    }
    // The stored value is linear in the index, 100k + 10j + i, so the
    // trilinear sample equals that expression exactly inside the volume.
    // Centre index (1.5, 1.0, 1.0) gives 111.5, pixel (10, 8) samples index
    // (1.933013, 0.75, 1.034641) for 112.8971 and pixel (9, 9) samples
    // (1.5, 1.866025, 1.04) for 124.1603.
    let image = volume.reslice_oblique(plane)?;
    let centre = pixel(&image, 9, 8);
    assert!(
        matches!(centre, PlaneSample::Present(value) if (value - 111.5).abs() < 1e-4),
        "expected 111.5 at the centre, got {centre:?}"
    );
    let stepped = pixel(&image, 10, 8);
    assert!(
        matches!(stepped, PlaneSample::Present(value) if (value - 112.8971).abs() < 1e-3),
        "expected 112.8971 at pixel (10, 8), got {stepped:?}"
    );
    let second_row = pixel(&image, 9, 9);
    assert!(
        matches!(second_row, PlaneSample::Present(value) if (value - 124.1603).abs() < 1e-3),
        "expected 124.1603 at pixel (9, 9), got {second_row:?}"
    );
    // Base axial at k = 0 gives the identical plane, pinning the centre at
    // the volume centre against one that follows the base plane's centre
    // (2.4, 0.8, 0.0).
    let base_zero = oblique_plane(&volume, PlaneName::Axial, 0.0, 30.0, 30.0)?;
    assert_eq!(base_zero, plane);
    Ok(())
}
