//! F-056 world sample. The expected points are PS3.3 C.7.6.2.1.1.
//!
//! First volume: origin `(0, 0, 0)`, spacing `[1, 2, 5]`. Column index 3 and
//! row index 4 at `k = 0` are the point `(3, 8, 0)`. Swapped spacing indices
//! are `(6, 4, 0)`.
//!
//! Second volume: origin `(1, 0, 0)`, spacing `[2, 2, 5]`. The point
//! `(3, 8, 10)` is index `(1, 4, 2)`. Reusing column index 3 is the wrong voxel.

use glam::DMat3;
use ocelli_cache::DecodedFrame;
use ocelli_core::{Pt, World};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelRepresentation, PixelSpacing, SampleLayout, StoredBits,
    StoredPixelDescription,
};
use ocelli_volume::{
    FrameOfReferenceUid, Level, OrthoPlane, PlaneName, PlaneSample, SliceEvidence, SlicePresence,
    Volume, VolumeCandidate, VolumeError, VoxelKind, VoxelStore, plane_from_named,
    plane_from_ortho, world_on_plane,
};

#[test]
fn named_fusion_projects_both_volumes_onto_the_base_patient_grid() -> Result<(), VolumeError> {
    let (base, overlay) = fusion_pair([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?;
    let plane = plane_from_named(&base, PlaneName::Acquired, 1)?;
    assert_eq!((plane.width, plane.height), (2, 2));
    assert_eq!(plane.column_mm.to_bits(), 1.0_f64.to_bits());
    assert_eq!(plane.row_mm.to_bits(), 0.5_f64.to_bits());
    for (column, row, [x, y, z], base_value, overlay_value) in [
        (0, 0, [0.0, 0.0, 2.0], 1.0, 30.0),
        (1, 0, [1.0, 0.0, 2.0], 1.0, 35.0),
        (0, 1, [0.0, 0.5, 2.0], 3.0, 40.0),
        (1, 1, [1.0, 0.5, 2.0], 4.0, 45.0),
    ] {
        let point = world_on_plane(&plane, column, row);
        assert_eq!(point, Pt::new(x, y, z));
        assert_eq!(base.sample_world(point), PlaneSample::Present(base_value));
        assert_eq!(
            overlay.sample_world(point),
            PlaneSample::Present(overlay_value)
        );
    }

    let outside_overlay = plane_from_named(&base, PlaneName::Acquired, 5)?;
    for (column, row) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let point = world_on_plane(&outside_overlay, column, row);
        assert_eq!(base.sample_world(point), PlaneSample::Present(5.0));
        assert_eq!(overlay.sample_world(point), PlaneSample::Absent);
    }
    assert!(matches!(
        plane_from_named(&base, PlaneName::Acquired, 6),
        Err(VolumeError::PlaneOutOfRange { axis: 2, .. })
    ));
    Ok(())
}

#[test]
fn named_fusion_flips_and_transposes_a_rotated_acquisition() -> Result<(), VolumeError> {
    // Rotating both source grids by 90 degrees maps physical source (i,j)
    // to (-0.5*j,i) on the base slice. Patient-axial display steps +X then +Y.
    let (base, overlay) = fusion_pair([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0])?;
    let plane = plane_from_named(&base, PlaneName::Axial, 1)?;
    assert_eq!(plane.column_mm.to_bits(), 0.5_f64.to_bits());
    assert_eq!(plane.row_mm.to_bits(), 1.0_f64.to_bits());
    for (column, row, [x, y, z], base_value, overlay_value) in [
        (0, 0, [-0.5, 0.0, 2.0], 3.0, 40.0),
        (1, 0, [0.0, 0.0, 2.0], 1.0, 30.0),
        (0, 1, [-0.5, 1.0, 2.0], 4.0, 45.0),
        (1, 1, [0.0, 1.0, 2.0], 1.0, 35.0),
    ] {
        let point = world_on_plane(&plane, column, row);
        assert_eq!(point, Pt::new(x, y, z));
        assert_eq!(base.sample_world(point), PlaneSample::Present(base_value));
        assert_eq!(
            overlay.sample_world(point),
            PlaneSample::Present(overlay_value)
        );
    }
    Ok(())
}

fn fusion_pair(row: [f64; 3], column: [f64; 3]) -> Result<(Volume, Volume), VolumeError> {
    let orientation = ImageOrientationPatient::new(row, column)
        .unwrap_or_else(|_| unreachable!("the fixture axes are orthonormal"));
    let base = fusion_fixture(
        orientation,
        (0.5, 1.0),
        &[
            (0.0, [5; 4]),
            (2.0, [1, 1, 3, 4]),
            (4.0, [5; 4]),
            (6.0, [5; 4]),
            (8.0, [5; 4]),
            (10.0, [5; 4]),
        ],
    )?;
    let overlay = fusion_fixture(
        orientation,
        (1.0, 2.0),
        &[
            (0.0, [10, 20, 30, 40]),
            (4.0, [50, 60, 70, 80]),
            (8.0, [90, 100, 110, 120]),
        ],
    )?;
    Ok((base, overlay))
}

fn fusion_fixture(
    orientation: ImageOrientationPatient,
    spacing: (f64, f64),
    slices: &[(f64, [u8; 4])],
) -> Result<Volume, VolumeError> {
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)
        .unwrap_or_else(|_| unreachable!("the fixture is monochrome"));
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)
        .unwrap_or_else(|_| unreachable!("the fixture is unsigned eight-bit"));
    let dimensions = ImageDimensions::new(2, 2)
        .unwrap_or_else(|_| unreachable!("the fixture has positive dimensions"));
    let description = StoredPixelDescription::new(dimensions, layout, bits);
    let spacing = PixelSpacing::new(spacing.0, spacing.1)
        .unwrap_or_else(|_| unreachable!("fixture spacing is positive"));
    let evidence = slices
        .iter()
        .rev()
        .map(|&(z, bytes)| {
            let position = ImagePositionPatient::new([0.0, 0.0, z])
                .unwrap_or_else(|_| unreachable!("the fixture origin is finite"));
            let plane = ImagePlane::new(position, orientation, spacing, dimensions)
                .unwrap_or_else(|_| unreachable!("the fixture plane has valid geometry"));
            let decoded = DecodedFrame::new(description, plane, bytes.to_vec())
                .unwrap_or_else(|_| unreachable!("the fixture has four pixels"));
            SliceEvidence::new(decoded)
        })
        .collect();
    Volume::construct(VolumeCandidate::new(
        FrameOfReferenceUid("1.2.3".to_owned()),
        orientation,
        evidence,
    ))
}

mod fusion {
    use super::{
        DMat3, Level, OrthoPlane, PlaneSample, Pt, SlicePresence, Volume, VoxelKind, VoxelStore,
        World, plane_from_ortho, world_on_plane,
    };

    #[test]
    fn world_point_uses_column_then_row_spacing() {
        // `P = 3 * spacing[0] * X + 4 * spacing[1] * Y` with spacing `[1, 2, 5]`.
        // That is `(3, 8, 0)`. The swapped pair is `(6, 4, 0)`.
        let volume = filled([4, 5, 1], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 19, 200);
        let point = volume.voxel_world([3.0, 4.0, 0.0]);
        assert_eq!(point.x.to_bits(), 3.0_f64.to_bits());
        assert_eq!(point.y.to_bits(), 8.0_f64.to_bits());
        assert_eq!(point.z.to_bits(), 0.0_f64.to_bits());
        assert_ne!(point.x.to_bits(), 6.0_f64.to_bits());
        assert_ne!(point.y.to_bits(), 4.0_f64.to_bits());
        assert_eq!(
            sample_bits(&volume, Pt::<World>::new(3.0, 8.0, 0.0)),
            200.0_f32.to_bits()
        );
    }

    #[test]
    fn second_volume_index_is_not_the_first_column() {
        // Delta from origin `(1, 0, 0)` is `(2, 8, 10)`. Spacing `[2, 2, 5]`
        // gives index `(1, 4, 2)`. Column 3 would be the first volume's `i`.
        let mut bytes = vec![0_u8; 4 * 5];
        put(&mut bytes, 17, 42);
        put(&mut bytes, 19, 7);
        let volume = volume_with([4, 5, 3], [2.0, 2.0, 5.0], (1.0, 0.0, 0.0), 2, &bytes);
        let on_index = volume.voxel_world([1.0, 4.0, 2.0]);
        assert_eq!(on_index.x.to_bits(), 3.0_f64.to_bits());
        assert_eq!(on_index.y.to_bits(), 8.0_f64.to_bits());
        assert_eq!(on_index.z.to_bits(), 10.0_f64.to_bits());
        assert_eq!(
            sample_bits(&volume, Pt::<World>::new(3.0, 8.0, 10.0)),
            42.0_f32.to_bits()
        );
        assert_ne!(
            sample_bits(&volume, Pt::<World>::new(3.0, 8.0, 10.0)),
            7.0_f32.to_bits()
        );
    }

    #[test]
    fn an_axial_plane_matches_the_column_then_row_map() {
        // Pixel `(3, 4)` on the `k = 0` plane is `(3, 8, 0)`. Swapped steps
        // would be `(6, 4, 0)`.
        let volume = filled([4, 5, 1], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 19, 200);
        let plane = match plane_from_ortho(&volume, OrthoPlane::Axial { slice: 0.0 }) {
            Some(plane) => plane,
            None => unreachable!("slice 0 is inside the volume"),
        };
        let point = world_on_plane(&plane, 3, 4);
        assert_eq!(point.x.to_bits(), 3.0_f64.to_bits());
        assert_eq!(point.y.to_bits(), 8.0_f64.to_bits());
        assert_eq!(point.z.to_bits(), 0.0_f64.to_bits());
        assert_ne!(point.x.to_bits(), 6.0_f64.to_bits());
        assert_ne!(point.y.to_bits(), 4.0_f64.to_bits());
    }

    #[test]
    fn a_sagittal_plane_steps_on_the_column_cosine() {
        // Column index 0. Output column 1 steps `spacing[1]` along Y, so the
        // point is `(0, 2, 0)`. Using `spacing[0]` would leave y at 1.
        let volume = filled([4, 5, 3], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 0, 1);
        let plane = match plane_from_ortho(&volume, OrthoPlane::Sagittal { column: 0.0 }) {
            Some(plane) => plane,
            None => unreachable!("column 0 is inside the volume"),
        };
        let point = world_on_plane(&plane, 1, 0);
        assert_eq!(point.x.to_bits(), 0.0_f64.to_bits());
        assert_eq!(point.y.to_bits(), 2.0_f64.to_bits());
        assert_eq!(point.z.to_bits(), 0.0_f64.to_bits());
        assert_ne!(point.y.to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn a_coronal_plane_steps_on_the_slice_cosine() {
        // Row index 0. Output pixel `(1, 1)` steps `spacing[0]` along X and
        // `spacing[2]` along Z, so the point is `(1, 0, 5)`. Using
        // `spacing[1]` for the column step would put x at 2.
        let volume = filled([4, 5, 3], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 0, 1);
        let plane = match plane_from_ortho(&volume, OrthoPlane::Coronal { row: 0.0 }) {
            Some(plane) => plane,
            None => unreachable!("row 0 is inside the volume"),
        };
        let point = world_on_plane(&plane, 1, 1);
        assert_eq!(point.x.to_bits(), 1.0_f64.to_bits());
        assert_eq!(point.y.to_bits(), 0.0_f64.to_bits());
        assert_eq!(point.z.to_bits(), 5.0_f64.to_bits());
        assert_ne!(point.x.to_bits(), 2.0_f64.to_bits());
    }

    #[test]
    fn an_index_outside_the_volume_builds_no_plane() {
        let volume = filled([4, 5, 1], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 0, 1);
        assert!(plane_from_ortho(&volume, OrthoPlane::Axial { slice: 5.0 }).is_none());
    }

    #[test]
    fn a_point_outside_the_grid_is_absent() {
        let volume = filled([4, 5, 1], [1.0, 2.0, 5.0], (0.0, 0.0, 0.0), 0, 19, 200);
        let sample = volume.sample_world(Pt::<World>::new(1000.0, 0.0, 0.0));
        assert_eq!(sample, PlaneSample::Absent);
        assert_ne!(sample_bits(&volume, Pt::<World>::new(3.0, 8.0, 0.0)), 0);
    }

    fn filled(
        dims: [u32; 3],
        spacing: [f64; 3],
        origin: (f64, f64, f64),
        slice: u32,
        at: usize,
        value: u8,
    ) -> Volume {
        let mut bytes = vec![0_u8; slice_count(dims)];
        put(&mut bytes, at, value);
        volume_with(dims, spacing, origin, slice, &bytes)
    }

    fn volume_with(
        dims: [u32; 3],
        spacing: [f64; 3],
        origin: (f64, f64, f64),
        slice: u32,
        bytes: &[u8],
    ) -> Volume {
        let mut volume = Volume {
            dims,
            spacing,
            origin: Pt::<World>::new(origin.0, origin.1, origin.2),
            direction: DMat3::IDENTITY,
            voxel: VoxelKind::U8,
            data: VoxelStore::new(dims, VoxelKind::U8),
            levels: vec![Level {
                dims,
                spacing,
                offset: 0,
            }],
            present: SlicePresence::new(dims[2]),
            order: Vec::new(),
        };
        match volume.place(slice, bytes) {
            Ok(()) => volume,
            Err(_) => unreachable!("the fixture slice matches the store"),
        }
    }

    fn put(bytes: &mut [u8], at: usize, value: u8) {
        match bytes.get_mut(at) {
            Some(slot) => *slot = value,
            None => unreachable!("the fixture offset is inside the slice"),
        }
    }

    fn slice_count(dims: [u32; 3]) -> usize {
        let width = match usize::try_from(dims[0]) {
            Ok(width) => width,
            Err(_) => unreachable!("the fixture width fits"),
        };
        let height = match usize::try_from(dims[1]) {
            Ok(height) => height,
            Err(_) => unreachable!("the fixture height fits"),
        };
        match width.checked_mul(height) {
            Some(count) => count,
            None => unreachable!("the fixture slice fits"),
        }
    }

    fn sample_bits(volume: &Volume, point: Pt<World>) -> u32 {
        match volume.sample_world(point) {
            PlaneSample::Present(value) => value.to_bits(),
            PlaneSample::Absent => unreachable!("this point lands on a present voxel"),
        }
    }
}
