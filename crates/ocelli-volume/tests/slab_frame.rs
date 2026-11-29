//! F-253 slice 1: named and oblique slab frames, reach, exact step, count
//! and inverse.
//!
//! PS3.3 C.7.6.2.1.1 gives the image plane equation and the plane normal as
//! the row direction cosine crossed with the column direction cosine. PS3.3
//! C.7.6.2 Table C.7-10 gives the pixel spacing the display axes use. The
//! step, the inclusive half window and the absence rule are
//! `docs/lld/volumes.md` "Thick slab". Every expected value below is hand
//! computed from those rules, never read off the implementation.

use glam::{DMat3, DVec3};
use ocelli_core::{Pt, World};
use ocelli_volume::{
    Level, ObliquePlane, PlaneName, PlaneSample, SlabImage, SlabPlane, SlicePresence, Volume,
    VolumeError, VoxelKind, VoxelStore, named_plane, named_slab_frame, named_slab_reach,
    oblique_slab_frame,
};

/// Measured, per AC8. Real arithmetic gives a step of 2.0 mm. The f64 value
/// through the unit normal, the matrix inverse and its length is pinned.
const AC8_STEP_BITS: u64 = 2.0_f64.to_bits();

/// Measured, per AC8. The largest f64 difference between a slab centre slot
/// and the same `reslice_oblique` pixel, pinned bit for bit.
const AC8_MAX_DIFFERENCE_BITS: u64 = 0.0_f64.to_bits();

/// Measured, per AC8. The number of pixels where the slab centre slot and
/// the same `reslice_oblique` pixel disagree about presence, pinned.
const AC8_PRESENCE_DISAGREEMENTS: usize = 0;

/// Measured, per the review's S3 with the AC8 pinning pattern. The largest
/// f64 difference between the exact branch's step, the axis spacing times
/// the f64 length of the direction, and the general branch's step on a
/// parallel normal that is not bit-equal to the column. Real arithmetic
/// gives the same millimetres on both routes, so the constant pins the f64
/// route residual only.
const S3_MAX_DIFFERENCE_BITS: u64 = 0.0_f64.to_bits();

#[test]
fn ac2_thickness_to_count_is_hand_computed() {
    // PS3.3 C.7.6.2 Table C.7-10 gives the pixel spacing. The step is the
    // volume spacing along the unit patient normal, not
    // `SpacingBetweenSlices` and not `SliceThickness`.
    // Named axial holds axis k still, so the step is 10.0. Thickness 5.0,
    // half 2.5, ratio 0.25, count 1. Thickness 25.0, half 12.5, ratio 1.25,
    // one step each way, count 3.
    // Named coronal holds axis j still, so the step is 0.8. Thickness 5.0,
    // half 2.5, ratio 3.125. 3 * 0.8 is 2.4000000000000004 <= 2.5 and
    // 3.2 > 2.5, so count 7.
    let volume = slab_volume();
    let Ok(axial) = named_slab_frame(&volume, PlaneName::Axial, 2) else {
        unreachable!("slice 2 is inside");
    };
    let Ok(axial_step) = volume.slab_step_mm(axial) else {
        unreachable!("the axial normal has a step");
    };
    assert_eq!(axial_step.to_bits(), 10.0_f64.to_bits());
    assert_eq!(volume.slab_sample_count(axial, 5.0), Ok(1));
    assert_eq!(volume.slab_sample_count(axial, 25.0), Ok(3));
    let Ok(coronal) = named_slab_frame(&volume, PlaneName::Coronal, 1) else {
        unreachable!("row 1 is inside");
    };
    let Ok(coronal_step) = volume.slab_step_mm(coronal) else {
        unreachable!("the coronal normal has a step");
    };
    assert_eq!(coronal_step.to_bits(), 0.8_f64.to_bits());
    assert_eq!(volume.slab_sample_count(coronal, 5.0), Ok(7));
    // The count conversion exists once: `slab_samples` agrees with
    // `slab_sample_count` on every row.
    for (plane, thickness, count) in [(axial, 5.0, 1), (axial, 25.0, 3), (coronal, 5.0, 7)] {
        let Ok(image) = volume.slab_samples(plane, thickness) else {
            unreachable!("the slab has samples");
        };
        assert_eq!(volume.slab_sample_count(plane, thickness), Ok(count));
        assert_eq!(image.sample_count, count);
    }
}

#[test]
fn ac5_named_sagittal_frame_is_hand_computed() {
    // PS3.3 C.7.6.2.1.1 with the display axes of `MPR_CAMERA_VALUES`. The
    // sagittal camera has view up (0, 0, 1) and view right (0, 1, 0). The
    // still axis is view right crossed with view up, (1, 0, 0), volume axis
    // i, held at index 2. The display row runs along axis j with no flip.
    // The display column runs along axis k against negated view up
    // (0, 0, -1), so it flips and output pixel (0, 0) sits at the last k.
    // origin_index [2, 0, 4]. column [0, 1, 0]. row [0, 0, -1]. The normal
    // is the still axis signed to agree with row crossed with column,
    // (0, 1, 0) x (0, 0, -1) = (-1, 0, 0). Width 3, height 5, column_mm 0.8
    // (Table C.7-10), row_mm 10.0.
    let volume = slab_volume();
    let Ok(frame) = named_slab_frame(&volume, PlaneName::Sagittal, 2) else {
        unreachable!("index 2 is inside");
    };
    assert_eq!(bits3(frame.origin_index), bits3([2.0, 0.0, 4.0]));
    assert_eq!(bits3(frame.column), bits3([0.0, 1.0, 0.0]));
    assert_eq!(bits3(frame.row), bits3([0.0, 0.0, -1.0]));
    assert_vec3(frame.normal, [-1.0, 0.0, 0.0], "sagittal normal");
    assert_eq!(frame.width, 3);
    assert_eq!(frame.height, 5);
    assert_eq!(frame.column_mm.to_bits(), 0.8_f64.to_bits());
    assert_eq!(frame.row_mm.to_bits(), 10.0_f64.to_bits());
    // Thickness 5.0, half 2.5, ratio 1.5625, one step each way, count 3.
    // The normal is bit-equal to minus the i axis direction, so the exact
    // axis branch steps by the signed unit index vector [-1, 0, 0] with
    // step 1.6 mm, the axis spacing.
    let Ok(image) = volume.slab_samples(frame, 5.0) else {
        unreachable!("the sagittal slab has samples");
    };
    assert_eq!(image.sample_count, 3);
    assert_eq!(image.step_mm.to_bits(), 1.6_f64.to_bits());
    assert_eq!(bits3(image.index_step), bits3([-1.0, 0.0, 0.0]));
    // Pixel (0, 0) steps from [2, 0, 4] along [-1, 0, 0]. The voxel value
    // at (i, j, k) is 12k + 4j + i, so the three slots are 51, 50, 49.
    assert_eq!(present_bits(&image, 0), 51.0_f32.to_bits());
    assert_eq!(present_bits(&image, 1), 50.0_f32.to_bits());
    assert_eq!(present_bits(&image, 2), 49.0_f32.to_bits());
    // Pixel (1, 0) adds one display column step, index [2, 1, 4], value
    // 12*4 + 4*1 + 2 = 54. Its three slots sit at 3 to 5, centre 4. Pixel
    // (0, 1) adds one display row step along [0, 0, -1], index [2, 0, 3],
    // value 12*3 + 4*0 + 2 = 38. It is the fourth pixel, slots 9 to 11,
    // centre 10.
    assert_eq!(present_bits(&image, 4), 54.0_f32.to_bits());
    assert_eq!(present_bits(&image, 10), 38.0_f32.to_bits());
}

#[test]
fn ac6_rotated_named_slabs_have_no_absent_and_match_named_plane() {
    // A complete volume acquired 30 degrees rotated about patient Z. The
    // named slab frame keeps the still index and both display indexes exact
    // volume indexes (PS3.3 C.7.6.2.1.1), and the normal is bit-equal to
    // plus or minus one volume axis direction, so the exact axis branch
    // steps on integral indexes and no pixel is absent. A matrix inverse
    // with a rounding residual on another axis would make the last row or
    // column absent. The centre slot equals `named_plane`'s sample bit for
    // bit, because both read the same integral index. Each plane is driven
    // at the thickness `slab_thickness_for(frame, reach)` gives for that
    // plane's own reach, with `reach` from `named_slab_reach` at index 1.
    // The still axes are k, i and j with extents 5, 4 and 3, so the reach
    // is 1 on every plane and the count is 2 * 1 + 1 = 3 on every plane.
    // Every plane therefore steps off the centre: the sagittal slab takes
    // one step each way along i at i 1, so an exact-branch defect on the i
    // axis leaves its end rows absent and this row goes red, which a
    // shared centre-only thickness would have hidden.
    let mut volume = slab_volume();
    volume.direction = DMat3::from_rotation_z(30.0_f64.to_radians());
    for name in [PlaneName::Axial, PlaneName::Sagittal, PlaneName::Coronal] {
        let Ok(reach) = named_slab_reach(&volume, name, 1) else {
            unreachable!("index 1 is interior");
        };
        assert_eq!(reach, 1);
        let Ok(frame) = named_slab_frame(&volume, name, 1) else {
            unreachable!("index 1 is interior");
        };
        let Ok(thickness) = volume.slab_thickness_for(frame, reach) else {
            unreachable!("one step each way stays inside the still axis");
        };
        let Ok(image) = volume.slab_samples(frame, thickness) else {
            unreachable!("the slab has samples");
        };
        assert_eq!(image.sample_count, 2 * reach + 1);
        for sample in &image.samples {
            assert!(!matches!(sample, PlaneSample::Absent), "{name:?} absent");
        }
        let Ok(named) = named_plane(&volume, name, 1) else {
            unreachable!("index 1 is interior");
        };
        assert_eq!(image.width, named.image.width);
        assert_eq!(image.height, named.image.height);
        let Ok(per_pixel) = usize::try_from(image.sample_count) else {
            unreachable!("the count fits");
        };
        let centre = (per_pixel - 1) / 2;
        for pixel in 0..named.image.samples.len() {
            let slot = pixel * per_pixel + centre;
            match (image.samples.get(slot), named.image.samples.get(pixel)) {
                (Some(PlaneSample::Present(a)), Some(PlaneSample::Present(b))) => {
                    assert_eq!(a.to_bits(), b.to_bits(), "{name:?} pixel {pixel}");
                }
                (Some(PlaneSample::Absent), Some(PlaneSample::Absent)) => {}
                other => unreachable!("{name:?} presence disagrees at pixel {pixel}: {other:?}"),
            }
        }
    }
}

#[test]
fn ac8_oblique_frame_is_hand_computed() {
    // PS3.3 C.7.6.2.1.1. The index transform is the inverse of
    // `voxel_world`: axis i is the row cosine dot the delta over the
    // spacing. Spacing [2, 2, 2], origin 0, so the plane origin (2, 4, 6)
    // transforms to [1, 2, 3]. The linear part on `row * column_mm`, which
    // is (0.6, 0.8, 0) * 5 = (3, 4, 0), gives column [1.5, 2, 0]. The
    // linear part on `column * row_mm`, which is (0, 0, 1) * 4 = (0, 0, 4),
    // gives row [0, 0, 2]. The normal is the row cosine crossed with the
    // column cosine, (0.6, 0.8, 0) x (0, 0, 1) = (0.8, -0.6, 0).
    let volume = wide_volume();
    let plane = ObliquePlane {
        origin: Pt::<World>::new(2.0, 4.0, 6.0),
        row: DVec3::new(0.6, 0.8, 0.0),
        column: DVec3::new(0.0, 0.0, 1.0),
        columns: 3,
        rows: 3,
        column_mm: 5.0,
        row_mm: 4.0,
    };
    let Ok(frame) = oblique_slab_frame(&volume, &plane) else {
        unreachable!("the oblique plane is sampleable");
    };
    assert_eq!(bits3(frame.origin_index), bits3([1.0, 2.0, 3.0]));
    assert_eq!(bits3(frame.column), bits3([1.5, 2.0, 0.0]));
    assert_eq!(bits3(frame.row), bits3([0.0, 0.0, 2.0]));
    assert_vec3(frame.normal, [0.8, -0.6, 0.0], "oblique normal");
    assert_eq!(frame.width, 3);
    assert_eq!(frame.height, 3);
    assert_eq!(frame.column_mm.to_bits(), 5.0_f64.to_bits());
    assert_eq!(frame.row_mm.to_bits(), 4.0_f64.to_bits());
    // The spacing matrix is twice the identity, so d = M^-1 n is n / 2,
    // length(d) is 0.5 and the step is 2.0 mm in real arithmetic. The f64
    // value is pinned as measured, which the plan asks for.
    let Ok(step) = volume.slab_step_mm(frame) else {
        unreachable!("the oblique normal has a step");
    };
    assert_eq!(step.to_bits(), AC8_STEP_BITS);
    // Thickness 0.0 is the one centre sample. The centre slot against
    // `reslice_oblique` on the same plane, with the largest difference and
    // any presence disagreement pinned as measured.
    let Ok(image) = volume.slab_samples(frame, 0.0) else {
        unreachable!("the centre sample exists");
    };
    assert_eq!(image.sample_count, 1);
    let Ok(resliced) = volume.reslice_oblique(plane) else {
        unreachable!("the oblique plane is sampleable");
    };
    assert_eq!(resliced.width, 3);
    assert_eq!(resliced.height, 3);
    let mut worst = 0.0_f64;
    let mut disagreements = 0_usize;
    for pixel in 0..resliced.samples.len() {
        match (image.samples.get(pixel), resliced.samples.get(pixel)) {
            (Some(PlaneSample::Present(a)), Some(PlaneSample::Present(b))) => {
                let difference = (f64::from(*a) - f64::from(*b)).abs();
                if difference > worst {
                    worst = difference;
                }
            }
            (Some(PlaneSample::Absent), Some(PlaneSample::Absent)) => {}
            _ => disagreements += 1,
        }
    }
    assert_eq!(worst.to_bits(), AC8_MAX_DIFFERENCE_BITS);
    assert_eq!(disagreements, AC8_PRESENCE_DISAGREEMENTS);
}

#[test]
fn ac8_oblique_frame_subtracts_the_volume_origin() {
    // PS3.3 C.7.6.2.1.1, the same plane relative to the volume as the first
    // AC8 row, but the volume sits at (10, 20, 30) and the plane origin is
    // (12, 24, 36). `oblique_index` maps a patient delta from the volume
    // origin, so the delta is (2, 4, 6) and, against spacing [2, 2, 2] and
    // the identity direction, the origin_index is [1, 2, 3] again. The
    // linear part sees no origin: column is (0.6, 0.8, 0) * 5 under the
    // transform, [1.5, 2, 0], and row is (0, 0, 1) * 4, [0, 0, 2]. The
    // normal is the row cosine crossed with the column cosine,
    // (0.6, 0.8, 0) x (0, 0, 1) = (0.8, -0.6, 0).
    let volume = grid_volume([5, 7, 8], [2.0, 2.0, 2.0], (10.0, 20.0, 30.0));
    let plane = ObliquePlane {
        origin: Pt::<World>::new(12.0, 24.0, 36.0),
        row: DVec3::new(0.6, 0.8, 0.0),
        column: DVec3::new(0.0, 0.0, 1.0),
        columns: 3,
        rows: 3,
        column_mm: 5.0,
        row_mm: 4.0,
    };
    let Ok(frame) = oblique_slab_frame(&volume, &plane) else {
        unreachable!("the oblique plane is sampleable");
    };
    assert_eq!(bits3(frame.origin_index), bits3([1.0, 2.0, 3.0]));
    assert_eq!(bits3(frame.column), bits3([1.5, 2.0, 0.0]));
    assert_eq!(bits3(frame.row), bits3([0.0, 0.0, 2.0]));
    assert_vec3(frame.normal, [0.8, -0.6, 0.0], "oblique normal");
    // The step is the first row's: d = M^-1 n is n / 2 against spacing
    // [2, 2, 2], length(d) 0.5, step 2.0 mm in real arithmetic, pinned as
    // the same measured bits.
    let Ok(step) = volume.slab_step_mm(frame) else {
        unreachable!("the oblique normal has a step");
    };
    assert_eq!(step.to_bits(), AC8_STEP_BITS);
    // Thickness 0.0 is the one centre sample. Every index either path walks
    // is dyadic-exact, so the two agree bit for bit and the pins are hand
    // values and not only measurements: the slab path computes
    // (1 + 1.5 c, 2 + 2 c, 3 + 2 r) from origin_index [1, 2, 3] plus the
    // column and row index steps, and the reslice path computes
    // (2 + 3 c) / 2, (4 + 4 c) / 2 and (6 + 4 r) / 2 from the plane origin
    // minus the volume origin, the same values, because halving is exact
    // and every sum stays a small exact integer or half integer.
    let Ok(image) = volume.slab_samples(frame, 0.0) else {
        unreachable!("the centre sample exists");
    };
    assert_eq!(image.sample_count, 1);
    let Ok(resliced) = volume.reslice_oblique(plane) else {
        unreachable!("the oblique plane is sampleable");
    };
    assert_eq!(resliced.width, 3);
    assert_eq!(resliced.height, 3);
    let mut worst = 0.0_f64;
    let mut disagreements = 0_usize;
    for pixel in 0..resliced.samples.len() {
        match (image.samples.get(pixel), resliced.samples.get(pixel)) {
            (Some(PlaneSample::Present(a)), Some(PlaneSample::Present(b))) => {
                let difference = (f64::from(*a) - f64::from(*b)).abs();
                if difference > worst {
                    worst = difference;
                }
            }
            (Some(PlaneSample::Absent), Some(PlaneSample::Absent)) => {}
            _ => disagreements += 1,
        }
    }
    assert_eq!(worst.to_bits(), AC8_MAX_DIFFERENCE_BITS);
    assert_eq!(disagreements, AC8_PRESENCE_DISAGREEMENTS);
}

#[test]
fn s3_exact_branch_step_carries_the_direction_length() {
    // PS3.3 C.7.6.2.1.1 states the plane equation with the direction
    // cosines as stored, and the crate does not renormalise them, so one
    // index step along axis a moves spacing[a] * length(direction.col(a))
    // patient millimetres. The k column is (0, 0, 1.0000005), whose f64
    // length is 1.0000005 (its square rounds to 1.0000010000002502 and the
    // square root round-trips), so the named axial slab, whose normal is
    // bit-equal to that column, steps 10.0 * 1.0000005 =
    // 10.000005000000002 mm, and not the bare spacing 10.0.
    let mut volume = slab_volume();
    volume.direction.z_axis = DVec3::new(0.0, 0.0, 1.0000005);
    let Ok(frame) = named_slab_frame(&volume, PlaneName::Axial, 2) else {
        unreachable!("slice 2 is inside");
    };
    let Ok(step) = volume.slab_step_mm(frame) else {
        unreachable!("the axial normal has a step");
    };
    // 10 * 1.0000005 rounds to 10.000005000000002 in f64, pinned as a
    // literal so the row does not rebuild the expected value the code's way.
    assert_eq!(step.to_bits(), 10.000_005_000_000_002_f64.to_bits());
    // A parallel normal that is not bit-equal to the column takes the
    // general branch, whose real value is the same millimetres: d is
    // M^-1 n for the unit normal, so the step is 1 / length(M^-1 n̂) =
    // 10.000005 mm. The f64 routes differ, and their difference is pinned
    // as measured, the AC8 pattern, with real arithmetic giving 0.
    let parallel = SlabPlane {
        origin_index: [2.0, 0.0, 2.0],
        normal: [0.0, 0.0, 2.000001],
        column: [0.0, 0.0, 0.0],
        row: [0.0, 0.0, 0.0],
        width: 1,
        height: 1,
        column_mm: 1.6,
        row_mm: 10.0,
    };
    let Ok(general) = volume.slab_step_mm(parallel) else {
        unreachable!("the parallel normal has a step");
    };
    let difference = (general - 10.000005000000002_f64).abs();
    assert_eq!(difference.to_bits(), S3_MAX_DIFFERENCE_BITS);
}

#[test]
fn ac13_thickness_inverse_round_trips() {
    // `slab_thickness_for` is `f64::from(2 * steps) * step_mm`, the inverse
    // of the inclusion rule beside it. Step 0.8, 3 steps: 6 * 0.8 is
    // 4.800000000000001, and the half window 2.4000000000000004 keeps all
    // 3 steps, so the count is 7. A typed 4.8 has half 2.4, and 3 * 0.8 is
    // 2.4000000000000004, above 2.4, so 2 steps and the count is 5.
    let volume = slab_volume();
    let Ok(coronal) = named_slab_frame(&volume, PlaneName::Coronal, 1) else {
        unreachable!("row 1 is inside");
    };
    let Ok(thickness) = volume.slab_thickness_for(coronal, 3) else {
        unreachable!("3 steps fit");
    };
    // The hand value is pinned as the literal, not re-derived from the
    // implementation's own product expression.
    assert_eq!(thickness.to_bits(), 4.800000000000001_f64.to_bits());
    assert_eq!(volume.slab_sample_count(coronal, thickness), Ok(7));
    assert_eq!(volume.slab_sample_count(coronal, 4.8), Ok(5));
    // Zero steps is thickness 0, that one centre sample.
    let Ok(zero) = volume.slab_thickness_for(coronal, 0) else {
        unreachable!("zero steps fit");
    };
    assert_eq!(zero.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn ac21_named_reach_refuses_past_an_end() {
    // Ruling OQ2. The reach is the largest step count whose every slot
    // stays inside the still axis, the lesser of the index and the still
    // axis extent minus 1 minus the index. The sagittal still axis is i
    // with extent 4. Index 2: the lesser of 2 and 1, reach 1. Index 0:
    // reach 0. Index 1: the lesser of 1 and 2, reach 1. Index 3: reach 0.
    let volume = slab_volume();
    assert_eq!(named_slab_reach(&volume, PlaneName::Sagittal, 2), Ok(1));
    assert_eq!(named_slab_reach(&volume, PlaneName::Sagittal, 0), Ok(0));
    assert_eq!(named_slab_reach(&volume, PlaneName::Sagittal, 1), Ok(1));
    assert_eq!(named_slab_reach(&volume, PlaneName::Sagittal, 3), Ok(0));
    // Past the end the frame and the reach refuse as `named_plane` does,
    // with the same `PlaneOutOfRange` on the still axis.
    let frame_error = named_slab_frame(&volume, PlaneName::Sagittal, 4).err();
    let reach_error = named_slab_reach(&volume, PlaneName::Sagittal, 4).err();
    let named_error = named_plane(&volume, PlaneName::Sagittal, 4).err();
    assert_eq!(frame_error, named_error);
    assert_eq!(reach_error, named_error);
    let Some(VolumeError::PlaneOutOfRange { axis, index }) = frame_error else {
        unreachable!("index 4 is outside the still axis");
    };
    assert_eq!(axis, 0);
    assert_eq!(index.to_bits(), 4.0_f64.to_bits());
}

#[test]
fn a_flipped_display_column_with_no_extent_refuses_before_the_subtraction() {
    // The column-axis twin of the row below, review pass 2 S1. With an
    // identity direction the sagittal display column runs along k against
    // the display direction, so its flip is on, and dims [4, 3, 0] leave
    // the sagittal still axis i inside at index 2 with a display column
    // axis of extent 0. `named_origin_index` refuses on axis 2, the k
    // axis, before `height - 1` is evaluated.
    let volume = grid_volume([4, 3, 0], [1.6, 0.8, 10.0], (10.0, 20.0, 30.0));
    let error = VolumeError::PlaneOutOfRange {
        axis: 2,
        index: 0.0,
    };
    assert_eq!(
        named_slab_frame(&volume, PlaneName::Sagittal, 2).err(),
        Some(error)
    );
}

#[test]
fn a_flipped_display_axis_with_no_extent_refuses_before_the_subtraction() {
    // A flipped display axis of extent 0 has no far end for the flip to put
    // pixel (0, 0) at, so `named_origin_index` refuses with the same
    // `PlaneOutOfRange` the still-axis range check gives, before
    // `width - 1` is evaluated. The direction negates the j column, so the
    // sagittal display row runs along j against the display direction and
    // the flip is on, and dims [4, 0, 5] leave the sagittal still axis i
    // inside at index 2 with a display row axis of extent 0. `Volume`'s
    // fields are public, so the row builds the volume directly.
    let mut volume = grid_volume([4, 0, 5], [1.6, 0.8, 10.0], (10.0, 20.0, 30.0));
    volume.direction.y_axis = DVec3::new(0.0, -1.0, 0.0);
    let error = VolumeError::PlaneOutOfRange {
        axis: 1,
        index: 0.0,
    };
    assert_eq!(
        named_slab_frame(&volume, PlaneName::Sagittal, 2).err(),
        Some(error)
    );
    assert_eq!(
        named_plane(&volume, PlaneName::Sagittal, 2).err(),
        Some(error)
    );
}

/// The f64 bit patterns of one index vector, so the assertions compare bits
/// and not floats.
fn bits3(value: [f64; 3]) -> [u64; 3] {
    [value[0].to_bits(), value[1].to_bits(), value[2].to_bits()]
}

/// Component equality of one patient vector, where a signed zero equals
/// zero. The normal carries the negation of a direction cosine, and negating
/// a zero axis is minus zero.
fn assert_vec3(actual: [f64; 3], expected: [f64; 3], label: &str) {
    for (held, want) in actual.iter().zip(expected.iter()) {
        assert!((held - want).abs() <= 0.0, "{label}: {held} against {want}");
    }
}

/// Dims [4, 3, 5], spacing [1.6, 0.8, 10.0], identity direction, every
/// slice placed. The voxel value at index (i, j, k) is `12k + 4j + i`, so a
/// sample value names its own index.
fn slab_volume() -> Volume {
    grid_volume([4, 3, 5], [1.6, 0.8, 10.0], (10.0, 20.0, 30.0))
}

/// Dims [5, 7, 8], spacing [2, 2, 2], origin 0, identity direction, every
/// slice placed. The voxel value at index (i, j, k) is `35k + 5j + i`.
fn wide_volume() -> Volume {
    grid_volume([5, 7, 8], [2.0, 2.0, 2.0], (0.0, 0.0, 0.0))
}

fn grid_volume(dims: [u32; 3], spacing: [f64; 3], origin: (f64, f64, f64)) -> Volume {
    let mut volume = Volume {
        dims,
        spacing,
        origin: Pt::<World>::new(origin.0, origin.1, origin.2),
        direction: DMat3::IDENTITY,
        voxel: VoxelKind::U16,
        data: VoxelStore::new(dims, VoxelKind::U16),
        levels: vec![Level {
            dims,
            spacing,
            offset: 0,
        }],
        present: SlicePresence::new(dims[2]),
        order: Vec::new(),
    };
    let Ok(width) = usize::try_from(dims[0]) else {
        unreachable!("the width fits");
    };
    let Ok(height) = usize::try_from(dims[1]) else {
        unreachable!("the height fits");
    };
    let Ok(slices) = usize::try_from(dims[2]) else {
        unreachable!("the slice count fits");
    };
    let slice_len = width.saturating_mul(height);
    let mut slice = 0_usize;
    while slice < slices {
        let mut chunk = Vec::with_capacity(slice_len * 2);
        let mut j = 0_usize;
        while j < height {
            let mut i = 0_usize;
            while i < width {
                let value = i + width * j + slice_len * slice;
                let Ok(encoded) = u16::try_from(value) else {
                    unreachable!("the value fits u16");
                };
                chunk.extend_from_slice(&encoded.to_le_bytes());
                i += 1;
            }
            j += 1;
        }
        let Ok(index) = u32::try_from(slice) else {
            unreachable!("the slice index fits");
        };
        assert!(volume.place(index, &chunk).is_ok());
        slice += 1;
    }
    volume
}

fn present_bits(image: &SlabImage, index: usize) -> u32 {
    match image.samples.get(index) {
        Some(PlaneSample::Present(value)) => value.to_bits(),
        other => unreachable!("sample {index} is present: {other:?}"),
    }
}
