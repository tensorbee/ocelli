//! F-203 slice A, the plane-only assembly path the volume worker uses.
//!
//! The worker extracts each instance's header attributes before any decode
//! runs. `frame_plane` turns them into one image plane, `group_planes`
//! groups them, checks the modality transform and refuses an over-budget
//! volume from the header-computed size alone, and `Volume::assemble_planes`
//! assembles the grouped candidate over the same `prepare` the decoded path
//! uses. Expected values are hand-computed from PS3.3 C.7.6.2.1-1 and
//! Table C.7-10. PixelSpacing `0.8\1.6` is row millimetres then column
//! millimetres.

use ocelli_cache::{DecodedFrame, ShapeError, ShapeRejection};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelError, PixelRepresentation, PixelSpacing, SampleLayout,
    StoredBits, StoredPixelDescription,
};
use ocelli_volume::{
    FrameOfReferenceUid, ModalityLutKind, PlaneCandidate, PlaneRecord, SliceEvidence, Volume,
    VolumeCandidate, VolumeError, frame_plane, group_planes,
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

/// The stored pixel description of the fixture: three rows, four columns,
/// one unsigned eight-bit sample per pixel.
fn fixture_description() -> StoredPixelDescription {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)
        .unwrap_or_else(|_| unreachable!("fixture layout validates"));
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)
        .unwrap_or_else(|_| unreachable!("fixture bits validate"));
    let dimensions =
        ImageDimensions::new(3, 4).unwrap_or_else(|_| unreachable!("fixture dimensions validate"));
    StoredPixelDescription::new(dimensions, layout, bits)
}

/// The plane record of fixture slice k, extracted header values only.
fn fixture_record(
    position: [f64; 3],
    row_cosine: [f64; 3],
    column_cosine: [f64; 3],
    slope: f32,
    intercept: f32,
    lut: ModalityLutKind,
) -> Result<PlaneRecord, VolumeError> {
    let plane = frame_plane(
        position,
        row_cosine,
        column_cosine,
        [0.8, 1.6],
        3,
        4,
        "1.2.3",
        &fixture_description(),
    )?;
    Ok(PlaneRecord {
        frame_of_reference: FrameOfReferenceUid("1.2.3".to_owned()),
        temporal_position: None,
        temporal_count: None,
        plane,
        description: fixture_description(),
        rescale_slope: slope,
        rescale_intercept: intercept,
        modality_lut: lut,
    })
}

/// The three axial fixture records at `(0, 0, 10k)`.
fn axial_records() -> Result<Vec<PlaneRecord>, VolumeError> {
    Ok(vec![
        fixture_record(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            0.0,
            ModalityLutKind::Rescale,
        )?,
        fixture_record(
            [0.0, 0.0, 10.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            0.0,
            ModalityLutKind::Rescale,
        )?,
        fixture_record(
            [0.0, 0.0, 20.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            0.0,
            ModalityLutKind::Rescale,
        )?,
    ])
}

/// The decoded frame of fixture slice k, the same geometry the record
/// carries, so the two paths assemble the same candidate.
fn fixture_frame(k: u32) -> Result<DecodedFrame, FixtureError> {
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

#[test]
fn frame_plane_applies_pixel_spacing_row_then_column() -> Result<(), FixtureError> {
    // PixelSpacing 0.8\1.6 is adjacent rows 0.8 mm and adjacent columns
    // 1.6 mm apart, PS3.3 Table C.7-10. A writer that swaps the two values
    // reports row_mm 1.6 and cannot pass.
    let plane = frame_plane(
        [0.0, 0.0, 10.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.8, 1.6],
        3,
        4,
        "1.2.3",
        &fixture_description(),
    )?;
    let direct = ImagePlane::new(
        ImagePositionPatient::new([0.0, 0.0, 10.0])?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?,
        PixelSpacing::new(0.8, 1.6)?,
        ImageDimensions::new(3, 4)?,
    )?;
    assert_eq!(plane, direct);
    assert!((plane.spacing().row_mm() - 0.8).abs() < 1e-12);
    assert!((plane.spacing().column_mm() - 1.6).abs() < 1e-12);
    Ok(())
}

#[test]
fn frame_plane_refuses_broken_header_values() {
    // A non-finite Image Position Patient value.
    assert!(matches!(
        frame_plane(
            [0.0, f64::NAN, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.8, 1.6],
            3,
            4,
            "1.2.3",
            &fixture_description(),
        ),
        Err(VolumeError::FrameAttributes(
            PixelError::InvalidImagePosition
        ))
    ));
    // A missing Frame of Reference UID.
    assert_eq!(
        frame_plane(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.8, 1.6],
            3,
            4,
            "",
            &fixture_description(),
        ),
        Err(VolumeError::MissingFrameOfReference)
    );
    // A zero row spacing on a dimension with more than one row.
    assert!(matches!(
        frame_plane(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.6],
            3,
            4,
            "1.2.3",
            &fixture_description(),
        ),
        Err(VolumeError::FrameAttributes(
            PixelError::InvalidPixelSpacing
        ))
    ));
    // Rows and Columns that disagree with the description extracted from
    // the same header.
    assert!(matches!(
        frame_plane(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.8, 1.6],
            4,
            3,
            "1.2.3",
            &fixture_description(),
        ),
        Err(VolumeError::DescriptionMismatch { .. })
    ));
}

#[test]
fn plane_only_assembly_matches_the_decoded_path() -> Result<(), FixtureError> {
    // The records arrive reversed, k = 2, 1, 0, the slice A review's N2,
    // so this row discriminates the projection sort on its own: with the
    // sort skipped the order is the arrival order and this row's order
    // assertion cannot pass. The decoded path arrives reversed too, so
    // both paths must sort to the same order.
    let mut records = axial_records()?;
    records.reverse();
    let candidate = group_planes(records, 1_000_000)?;
    let assembled = Volume::assemble_planes(candidate)?;
    assert_eq!(assembled.dims, [4, 3, 3]);
    assert!(
        assembled
            .spacing
            .iter()
            .zip([1.6, 0.8, 10.0])
            .all(|(held, want)| (held - want).abs() < 1e-12)
    );
    assert_eq!(
        (assembled.origin.x, assembled.origin.y, assembled.origin.z),
        (0.0, 0.0, 0.0)
    );
    assert_eq!(assembled.order, [2, 1, 0]);
    // The decoded path over the same frames must agree on dims, spacing,
    // origin and order, because both run one prepare.
    let frames = vec![fixture_frame(2)?, fixture_frame(1)?, fixture_frame(0)?];
    let decoded = Volume::construct(VolumeCandidate::new(
        FrameOfReferenceUid("1.2.3".to_owned()),
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
            .unwrap_or_else(|_| unreachable!("fixture orientation validates")),
        frames.into_iter().map(SliceEvidence::new).collect(),
    ))?;
    assert_eq!(decoded.dims, assembled.dims);
    assert!(
        decoded
            .spacing
            .iter()
            .zip(assembled.spacing)
            .all(|(held, want)| (held - want).abs() < 1e-12)
    );
    assert_eq!(
        (decoded.origin.x, decoded.origin.y, decoded.origin.z),
        (assembled.origin.x, assembled.origin.y, assembled.origin.z)
    );
    assert_eq!(decoded.order, assembled.order);
    // Place the decoded slices at their sorted positions through the public
    // order, the assemble-then-place shape the worker uses, and read them
    // back. Slice k holds 100k + 10j + i at voxel (i, j, k). The frames
    // arrive k = 2, 1, 0, so arrival i carries frame (2 - i).
    let slice_bytes: Vec<Vec<u8>> = (0_u32..3)
        .map(|k| {
            (0_u32..3)
                .flat_map(|j| {
                    (0_u32..4).map(move |i| u8::try_from(100 * k + 10 * j + i).unwrap_or(0))
                })
                .collect()
        })
        .collect();
    let mut filled = assembled;
    let order = filled.order.clone();
    for (sorted, arrival) in order.iter().copied().enumerate() {
        let index = u32::try_from(sorted).unwrap_or(u32::MAX);
        let frame = 2 - arrival;
        let bytes = slice_bytes.get(frame).ok_or(VolumeError::SliceNotPresent {
            index: u32::try_from(arrival).unwrap_or(u32::MAX),
        })?;
        filled.place(index, bytes)?;
    }
    assert_eq!(filled.present_count(), 3);
    for (k, bytes) in slice_bytes.iter().enumerate() {
        let index = u32::try_from(k).unwrap_or(u32::MAX);
        assert_eq!(filled.data.slice(index), Some(bytes.as_slice()));
    }
    Ok(())
}

#[test]
fn group_planes_refuses_a_two_orientation_set() -> Result<(), VolumeError> {
    // The axial records plus one record of a coronal acquisition, whose
    // orientation disagrees.
    let mut records = axial_records()?;
    records.push(fixture_record(
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        1.0,
        0.0,
        ModalityLutKind::Rescale,
    )?);
    assert!(matches!(
        group_planes(records, 1_000_000),
        Err(VolumeError::NotOneVolume)
    ));
    Ok(())
}

#[test]
fn group_planes_refuses_over_residency_before_any_decode() -> Result<(), VolumeError> {
    // Three slices of four columns by three rows by one byte are 36 bytes.
    // One byte under refuses, the exact size does not.
    assert_eq!(
        group_planes(axial_records()?, 35),
        Err(VolumeError::ResidencyExceeded {
            bytes: 36,
            budget: 35,
        })
    );
    assert!(group_planes(axial_records()?, 36).is_ok());
    Ok(())
}

#[test]
fn group_planes_refuses_a_modality_disagreement() -> Result<(), VolumeError> {
    let mut records = axial_records()?;
    if let Some(second) = records.get_mut(1) {
        second.rescale_slope = 2.0;
    }
    assert!(matches!(
        group_planes(records, 1_000_000),
        Err(VolumeError::ModalityDisagreement)
    ));
    Ok(())
}

#[test]
fn group_planes_refuses_an_intercept_disagreement() -> Result<(), VolumeError> {
    // The slice A review's S2, mutation M23. Only the Rescale Intercept
    // disagrees, -1024 against 0, plan AC7: a series whose slices disagree
    // on the intercept has no one modality transform either, and a check
    // on the slope alone cannot catch it.
    let mut records = axial_records()?;
    if let Some(second) = records.get_mut(1) {
        second.rescale_intercept = -1024.0;
    }
    assert!(matches!(
        group_planes(records, 1_000_000),
        Err(VolumeError::ModalityDisagreement)
    ));
    Ok(())
}

#[test]
fn group_planes_refuses_a_modality_lut_sequence() -> Result<(), VolumeError> {
    let mut records = axial_records()?;
    if let Some(second) = records.get_mut(1) {
        second.modality_lut = ModalityLutKind::Sequence;
    }
    assert!(matches!(
        group_planes(records, 1_000_000),
        Err(VolumeError::ModalityLutSequence)
    ));
    Ok(())
}

#[test]
fn assemble_planes_refuses_what_the_decoded_path_refuses() -> Result<(), VolumeError> {
    // One record has no gap to measure.
    let one = vec![fixture_record(
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        1.0,
        0.0,
        ModalityLutKind::Rescale,
    )?];
    assert_eq!(
        Volume::assemble_planes(PlaneCandidate {
            frame_of_reference: FrameOfReferenceUid("1.2.3".to_owned()),
            orientation: ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
                .unwrap_or_else(|_| unreachable!("fixture orientation validates")),
            records: one,
        }),
        Err(VolumeError::TooFewSlices)
    );
    // A lateral step above the bound is shear, from the same prepare.
    let sheared = vec![
        fixture_record(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            0.0,
            ModalityLutKind::Rescale,
        )?,
        fixture_record(
            [5.0, 0.0, 3.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            0.0,
            ModalityLutKind::Rescale,
        )?,
    ];
    assert!(matches!(
        Volume::assemble_planes(PlaneCandidate {
            frame_of_reference: FrameOfReferenceUid("1.2.3".to_owned()),
            orientation: ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
                .unwrap_or_else(|_| unreachable!("fixture orientation validates")),
            records: sheared,
        }),
        Err(VolumeError::ShearedVolume { .. })
    ));
    Ok(())
}

// F-203 slice A review pass 5, S7 and S8: the frame of reference split and the bytes per voxel in the residency size.
#[test]
fn group_planes_refuses_a_split_frame_of_reference() -> Result<(), VolumeError> {
    let mut records = axial_records()?;
    if let Some(second) = records.get_mut(1) {
        second.frame_of_reference = FrameOfReferenceUid("1.2.4".to_owned());
    }
    assert!(matches!(
        group_planes(records, 1_000_000),
        Err(VolumeError::NotOneVolume)
    ));
    Ok(())
}

#[test]
fn group_planes_counts_two_bytes_per_sixteen_bit_voxel() -> Result<(), VolumeError> {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)
        .unwrap_or_else(|_| unreachable!("layout"));
    let bits = StoredBits::new(16, 12, 11, PixelRepresentation::Unsigned)
        .unwrap_or_else(|_| unreachable!("bits"));
    let dimensions = ImageDimensions::new(3, 4).unwrap_or_else(|_| unreachable!("dims"));
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let mut records = axial_records()?;
    for (k, record) in records.iter_mut().enumerate() {
        record.description = description;
        record.plane = frame_plane(
            [0.0, 0.0, 10.0 * f64::from(u32::try_from(k).unwrap_or(0))],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.8, 1.6],
            3,
            4,
            "1.2.3",
            &description,
        )?;
    }
    // 4 columns * 3 rows * 3 slices * 2 bytes = 72 bytes.
    assert_eq!(
        group_planes(records.clone(), 71),
        Err(VolumeError::ResidencyExceeded {
            bytes: 72,
            budget: 71
        })
    );
    assert!(group_planes(records, 72).is_ok());
    Ok(())
}

#[test]
fn group_planes_refuses_no_records_as_too_few_slices() {
    assert_eq!(
        group_planes(Vec::new(), 1_000_000),
        Err(VolumeError::TooFewSlices)
    );
}

#[test]
fn temporal_assembly_holds_a_sparse_axis_on_one_patient_grid()
-> Result<(), ocelli_volume::TemporalError> {
    use ocelli_volume::{TemporalError, TemporalVolume};
    let mut volume = TemporalVolume::new(12)?;
    let first = group_planes(axial_records()?, 36)?;
    volume.assemble_timepoint(0, first.clone())?;
    volume.assemble_timepoint(11, first.clone())?;
    assert_eq!(volume.times(), 12);
    assert_eq!(volume.slices(), 3);
    assert_eq!(volume.resident_bytes(), 72);
    assert!(volume.volume_at(10).is_none());
    let mut different = first.clone();
    different.frame_of_reference = FrameOfReferenceUid("1.2.4".to_owned());
    assert_eq!(
        volume.assemble_timepoint(10, different),
        Err(TemporalError::TemporalGeometryMismatch)
    );
    assert_eq!(
        volume.assemble_timepoint(11, first.clone()),
        Err(TemporalError::TemporalDuplicate)
    );
    assert!(volume.release_timepoint(0).is_some());
    assert_eq!(volume.resident_bytes(), 36);
    volume.assemble_timepoint(0, first)?;
    assert_eq!(volume.resident_bytes(), 72);
    Ok(())
}
