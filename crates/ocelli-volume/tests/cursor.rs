//! F-252 slice A. The cursor rules and the MPR plane inverse.
//!
//! The volume fixture V is hand-computed from PS3.3 C.7.6.2.1.1 and
//! PS3.3 10.7.1.3, not from code output. Dims (4, 4, 5), spacing
//! (0.5, 0.5, 2) millimetres along i, j, k, origin (0, 0, 0), identity
//! direction, so every value below is exact in binary `f64`. Power-of-two
//! spacings.
//!
//! The axial named plane at `k = 2` has origin (0, 0, 4), row (1, 0, 0),
//! column (0, 1, 0), `column_mm` 0.5 and `row_mm` 0.5. Its pixel `(1, 3)` is
//! `(0,0,4) + 1*0.5*(1,0,0) + 3*0.5*(0,1,0) = (0.5, 1.5, 4)`, the
//! Equation C.7.6.2.1-1 mapping `Pxyz = Sxyz + Xxyz * Di * i + Yxyz * Dj * j`.
//!
//! The sagittal named plane at `i = 2` holds x index 2, so its origin is
//! voxel (2, 0, 4) at (1, 0, 8). The display row runs along y and the
//! display column runs along -z, so its row cosine is (0, 1, 0) with
//! `column_mm` 0.5 and its column cosine is (0, 0, -1) with `row_mm` 2. The
//! unit normal is `(0,1,0) x (0,0,-1) = (-1, 0, 0)`. The point (0.5, 1.5, 4)
//! gives `p - origin = (-0.5, 1.5, -4)`, so the inverse reads `column =
//! 1.5/0.5 = 3`, `row = 4/2 = 2` and `distance = (-0.5)*(-1) = 0.5`.
//!
//! The follow rows are the design's Q4 rule, with the dead zone of
//! cornerstone3D 5.8.2 `ReferenceCursors.js:298`, which returns when
//! `Math.abs(currentDistance) < 0.5`. On the sagittal hold at `i = 2` the
//! signed offset of `(x, 1.5, 4)` is `x - 1` against the hold normal
//! `(1, 0, 0)` and `f = 2 + 2*(x - 1)`.

use ocelli_core::{Pt, World};
use ocelli_volume::{
    DEAD_ZONE_MM, DISPLAY_THRESHOLD_MM, Follow, FollowRefusal, HeldPlane, Level, ObliquePlane,
    PlaneLocation, PlaneName, SlicePresence, Volume, VolumeError, VoxelKind, VoxelStore,
    named_hold, named_plane, within_display_threshold,
};

/// The volume fixture V, hand-computed above.
fn fixture_v() -> Volume {
    Volume {
        dims: [4, 4, 5],
        spacing: [0.5, 0.5, 2.0],
        origin: Pt::<World>::new(0.0, 0.0, 0.0),
        direction: glam::DMat3::IDENTITY,
        voxel: VoxelKind::U8,
        data: VoxelStore::new([4, 4, 5], VoxelKind::U8),
        levels: vec![Level {
            dims: [4, 4, 5],
            spacing: [0.5, 0.5, 2.0],
            offset: 0,
        }],
        present: SlicePresence::new(5),
        order: Vec::new(),
    }
}

/// The named plane as the plane equation [`ObliquePlane`] states.
fn as_oblique(volume: &Volume, name: PlaneName, index: u32) -> ObliquePlane {
    let Ok(named) = named_plane(volume, name, index) else {
        unreachable!("the fixture plane is inside the fixture volume")
    };
    ObliquePlane {
        origin: named.origin,
        row: named.row,
        column: named.column,
        columns: named.image.width,
        rows: named.image.height,
        column_mm: named.image.column_mm,
        row_mm: named.image.row_mm,
    }
}

/// The plane fields, read back so the fixture itself is pinned to the hand
/// computation and not to whatever the code resolves. The comparison is the
/// exact-value tolerance of `mpr_planes.rs`: every value here is a power of
/// two, so only a wrong result passes, and a flipped direction cosine may
/// carry a signed zero.
fn assert_plane(
    plane: &ObliquePlane,
    origin: [f64; 3],
    row: [f64; 3],
    column: [f64; 3],
    column_mm: f64,
    row_mm: f64,
) {
    let close = |held: f64, want: f64, label: &str| {
        assert!((held - want).abs() < 1e-12, "{label}: {held} is not {want}");
    };
    close(plane.origin.x, origin[0], "origin.x");
    close(plane.origin.y, origin[1], "origin.y");
    close(plane.origin.z, origin[2], "origin.z");
    close(plane.row.x, row[0], "row.x");
    close(plane.row.y, row[1], "row.y");
    close(plane.row.z, row[2], "row.z");
    close(plane.column.x, column[0], "column.x");
    close(plane.column.y, column[1], "column.y");
    close(plane.column.z, column[2], "column.z");
    close(plane.column_mm, column_mm, "column_mm");
    close(plane.row_mm, row_mm, "row_mm");
}

fn assert_location(location: Option<PlaneLocation>, column: f64, row: f64, distance_mm: f64) {
    let Some(location) = location else {
        unreachable!("the plane resolves the point")
    };
    let close = |held: f64, want: f64, label: &str| {
        assert!((held - want).abs() < 1e-12, "{label}: {held} is not {want}");
    };
    close(location.column, column, "column");
    close(location.row, row, "row");
    close(location.distance_mm, distance_mm, "distance_mm");
}

#[test]
fn axial_pixel_world_is_the_hand_computed_plane_equation() {
    let volume = fixture_v();
    let axial = as_oblique(&volume, PlaneName::Axial, 2);
    // Still axis z index 2 at z 4, display row along x from 0, display
    // column along y from 0. Both spacings 0.5.
    assert_plane(
        &axial,
        [0.0, 0.0, 4.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        0.5,
        0.5,
    );
    // `(0,0,4) + 1*0.5*(1,0,0) + 3*0.5*(0,1,0) = (0.5, 1.5, 4)`,
    // PS3.3 C.7.6.2.1.1 Equation C.7.6.2.1-1.
    let point = axial.pixel_world(1, 3);
    assert_eq!(point.x.to_bits(), 0.5_f64.to_bits());
    assert_eq!(point.y.to_bits(), 1.5_f64.to_bits());
    assert_eq!(point.z.to_bits(), 4.0_f64.to_bits());
    // A swapped-spacing read would name (1.0, 0.5, 4) here, so the row pins
    // which spacing multiplies which cosine. That swap is the mutation
    // observable of the design row.
}

#[test]
fn sagittal_locate_is_the_hand_computed_inverse() {
    let volume = fixture_v();
    let sagittal = as_oblique(&volume, PlaneName::Sagittal, 2);
    // Still x index 2 at x 1, display row along y from 0, display column
    // flipped along z from slice 4 at z 8.
    assert_plane(
        &sagittal,
        [1.0, 0.0, 8.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        0.5,
        2.0,
    );
    // The axial pixel (1, 3) point, hand-computed above.
    let point = Pt::<World>::new(0.5, 1.5, 4.0);
    // `p - origin = (-0.5, 1.5, -4)`, `column = 1.5/0.5 = 3`,
    // `row = 4/2 = 2`, `distance = (-0.5)*(-1) = 0.5` along the unit normal
    // `(0,1,0) x (0,0,-1) = (-1, 0, 0)`.
    assert_location(sagittal.locate(point), 3.0, 2.0, 0.5);
    // A `locate` that swaps `column_mm` and `row_mm` gives column 0.75 and
    // row 8 here, and one that takes the column cosine with the wrong sign
    // reads row -2. Both are the mutation observables of the design row.
}

#[test]
fn locate_inverts_pixel_world_on_both_planes() {
    let volume = fixture_v();
    let axial = as_oblique(&volume, PlaneName::Axial, 2);
    let sagittal = as_oblique(&volume, PlaneName::Sagittal, 2);
    // The four corners of each plane. `locate(pixel_world(c, r))` is
    // `(c, r, 0)`, the property row of the design.
    for (c, r) in [(0_u32, 0_u32), (0, 3), (3, 0), (3, 3)] {
        let point = axial.pixel_world(c, r);
        assert_location(axial.locate(point), f64::from(c), f64::from(r), 0.0);
    }
    for (c, r) in [(0_u32, 0_u32), (0, 4), (3, 0), (3, 4)] {
        let point = sagittal.pixel_world(c, r);
        assert_location(sagittal.locate(point), f64::from(c), f64::from(r), 0.0);
    }
}

#[test]
fn locate_refuses_a_degenerate_plane() {
    let volume = fixture_v();
    let sagittal = as_oblique(&volume, PlaneName::Sagittal, 2);
    // A zero `column_mm` collapses the first matrix column, the
    // determinant is zero and the inverse does not exist.
    let flat = ObliquePlane {
        column_mm: 0.0,
        ..sagittal
    };
    assert!(flat.locate(Pt::<World>::new(0.5, 1.5, 4.0)).is_none());
}

#[test]
fn sagittal_named_hold_resolves_the_still_axis() {
    let volume = fixture_v();
    let Ok((held, extent)) = named_hold(&volume, PlaneName::Sagittal, 2) else {
        unreachable!("the fixture volume names the plane")
    };
    // The hold's anchor is `voxel_world` of still index 0, its normal the
    // direction column of the still axis x, its spacing 0.5 and its index
    // the held index 2. The extent is `dims[0] = 4`.
    assert_eq!(extent, 4);
    assert_eq!(held.anchor.x.to_bits(), 0.0_f64.to_bits());
    assert_eq!(held.anchor.y.to_bits(), 0.0_f64.to_bits());
    assert_eq!(held.anchor.z.to_bits(), 0.0_f64.to_bits());
    assert_eq!(held.normal.x.to_bits(), 1.0_f64.to_bits());
    assert_eq!(held.normal.y.to_bits(), 0.0_f64.to_bits());
    assert_eq!(held.normal.z.to_bits(), 0.0_f64.to_bits());
    assert_eq!(held.spacing_mm.to_bits(), 0.5_f64.to_bits());
    assert_eq!(held.index.to_bits(), 2.0_f64.to_bits());
}

#[test]
fn named_hold_refuses_an_index_past_the_plane_extent() {
    let volume = fixture_v();
    // V's dims are (4, 4, 5). The sagittal hold resolves still axis x, so its
    // extent is dims[0] = 4 and its last admissible index is 3. Asking for
    // index 4 is one past the plane's extent, and the range authority
    // `in_range`, the same check `named_plane` reaches through `reslice`,
    // refuses it on axis 0. PS3.3 C.7.6.2.1.1 places the plane at the held
    // index, and an index past dims[still] names no voxel plane at all.
    let Err(sagittal_err) = named_hold(&volume, PlaneName::Sagittal, 4) else {
        unreachable!("sagittal index 4 is one past the extent 4")
    };
    assert_eq!(
        sagittal_err,
        VolumeError::PlaneOutOfRange {
            axis: 0,
            index: 4.0
        }
    );
    // The axial hold resolves still axis z, extent dims[2] = 5, last
    // admissible index 4. Index 5 is refused on axis 2.
    let Err(axial_err) = named_hold(&volume, PlaneName::Axial, 5) else {
        unreachable!("axial index 5 is one past the extent 5")
    };
    assert_eq!(
        axial_err,
        VolumeError::PlaneOutOfRange {
            axis: 2,
            index: 5.0
        }
    );
    // The edge index itself is admitted: axial index 4 is the last slice of
    // the extent 5, so the hold carries index 4 and extent 5.
    let Ok((held, extent)) = named_hold(&volume, PlaneName::Axial, 4) else {
        unreachable!("axial index 4 is the last slice of extent 5")
    };
    assert_eq!(extent, 5);
    assert_eq!(held.index.to_bits(), 4.0_f64.to_bits());
}

#[test]
fn sagittal_follow_follows_the_q4_rows() {
    let volume = fixture_v();
    let Ok((held, extent)) = named_hold(&volume, PlaneName::Sagittal, 2) else {
        unreachable!("the fixture volume names the plane")
    };
    // The point (0.5, 1.5, 4) reads column 3 and row 2 on the sagittal
    // plane, so the varying x moves only the offset, never the in-plane
    // answer. Signed offset `x - 1`, `f = 2 + 2*(x - 1)`.
    let sagittal = as_oblique(&volume, PlaneName::Sagittal, 2);
    let Some(deep) = sagittal.locate(Pt::<World>::new(1.375, 1.5, 4.0)) else {
        unreachable!("the plane resolves the point")
    };
    assert_eq!(deep.column.to_bits(), 3.0_f64.to_bits());
    assert_eq!(deep.row.to_bits(), 2.0_f64.to_bits());
    // Signed distance -0.375 along the unit normal (-1, 0, 0), the hold
    // offset +0.375 along (1, 0, 0).
    assert_eq!(deep.distance_mm.to_bits(), (-0.375_f64).to_bits());

    // x 0.75, offset -0.25, inside the dead zone. Without the dead zone
    // f = 1.5 names 2, the held index, so this row alone cannot see a
    // missing dead zone.
    // x 0.625, offset -0.375, inside the dead zone. Without it
    // f = 1.25 names Moved(1).
    // x 1.375, offset 0.375, inside the dead zone. Without it
    // f = 2.75 names Moved(3).
    for x in [0.75_f64, 0.625, 1.375] {
        assert_eq!(held.follow(point_at(x), extent), Ok(Follow::Kept));
    }
    // x 0.5, offset exactly -0.5, not in the dead zone, f = 1.
    // x 1.5, offset exactly 0.5, f = 3.
    assert_eq!(held.follow(point_at(0.5), extent), Ok(Follow::Moved(1)));
    assert_eq!(held.follow(point_at(1.5), extent), Ok(Follow::Moved(3)));
    // Interior tie: x 0.25, offset -0.75, f = 0.5, half up to 1.
    assert_eq!(held.follow(point_at(0.25), extent), Ok(Follow::Moved(1)));
    // Lower edge tie: x -0.25, offset -1.25, f = -0.5, inward to 0.
    assert_eq!(held.follow(point_at(-0.25), extent), Ok(Follow::Moved(0)));
    // Beyond the lower edge: x -0.375, offset -1.375, f = -0.75, refused at
    // the edge and the caller keeps the plane at 2.
    assert_eq!(
        held.follow(point_at(-0.375), extent),
        Err(FollowRefusal::Edge)
    );
    // Inside: x 1.625, offset 0.625, f = 3.25.
    assert_eq!(held.follow(point_at(1.625), extent), Ok(Follow::Moved(3)));
    // Upper edge tie: x 1.75, offset 0.75, f = 3.5, inward to 3.
    assert_eq!(held.follow(point_at(1.75), extent), Ok(Follow::Moved(3)));
    // Beyond the upper edge: x 1.875, offset 0.875, f = 3.75, refused.
    assert_eq!(
        held.follow(point_at(1.875), extent),
        Err(FollowRefusal::Edge)
    );
}

#[test]
fn follow_refuses_unusable_geometry_as_unavailable() {
    let volume = fixture_v();
    let Ok((held, extent)) = named_hold(&volume, PlaneName::Sagittal, 2) else {
        unreachable!("the fixture volume names the plane")
    };
    // Scope item 1: every non-finite input or a zero normal or spacing is
    // `Err(Unavailable)`, distinct from `Edge`, which means stay quietly at
    // the held index. Zero spacing cannot place the plane origin along the
    // normal, so the offset is refused before the dead zone is reached.
    let flat = HeldPlane {
        spacing_mm: 0.0,
        ..held
    };
    assert_eq!(
        flat.follow(point_at(1.5), extent),
        Err(FollowRefusal::Unavailable)
    );
    // A zero normal gives the offset no direction to project onto.
    let unnormal = HeldPlane {
        normal: glam::DVec3::ZERO,
        ..held
    };
    assert_eq!(
        unnormal.follow(point_at(1.5), extent),
        Err(FollowRefusal::Unavailable)
    );
    // A non-finite point coordinate.
    assert_eq!(
        held.follow(Pt::<World>::new(f64::NAN, 1.5, 4.0), extent),
        Err(FollowRefusal::Unavailable)
    );
    // Finite overflow past the dead zone: spacing f64::MIN_POSITIVE, hold
    // index 2, point x 1.0e300. The offset is 1.0e300 - 2 * MIN_POSITIVE,
    // finite and far outside the dead zone, but offset / spacing overflows
    // to +infinity, so f = 2 + infinity is not finite and the refusal is
    // `Unavailable`, not `Edge`.
    let hair = HeldPlane {
        spacing_mm: f64::MIN_POSITIVE,
        ..held
    };
    assert_eq!(
        hair.follow(point_at(1.0e300), extent),
        Err(FollowRefusal::Unavailable)
    );
}

#[test]
fn axial_follow_stays_inside_the_dead_zone() {
    let volume = fixture_v();
    let Ok((held, extent)) = named_hold(&volume, PlaneName::Axial, 2) else {
        unreachable!("the fixture volume names the plane")
    };
    assert_eq!(extent, 5);
    // Axial held at k = 2, z 4, spacing 2. The point (0.5, 1.5, 4.75) has
    // offset 0.75, f = 2 + 0.75/2 = 2.375, nearest 2, and 0.75 is outside
    // the dead zone while the nearest index still equals the held index.
    let point = Pt::<World>::new(0.5, 1.5, 4.75);
    assert_eq!(held.follow(point, extent), Ok(Follow::Kept));
    // Hand-computed on the same rule: z 5.5 has offset 1.5,
    // f = 2 + 1.5/2 = 2.75, nearest 3.
    let moved = Pt::<World>::new(0.5, 1.5, 5.5);
    assert_eq!(held.follow(moved, extent), Ok(Follow::Moved(3)));
}

fn point_at(x: f64) -> Pt<World> {
    Pt::<World>::new(x, 1.5, 4.0)
}

#[test]
fn the_two_constants_are_the_pinned_defaults() {
    // cornerstone3D 5.8.2 ReferenceCursors displayThreshold 5 and volume
    // dead zone 0.5.
    assert_eq!(DISPLAY_THRESHOLD_MM.to_bits(), 5.0_f64.to_bits());
    assert_eq!(DEAD_ZONE_MM.to_bits(), 0.5_f64.to_bits());
}

#[test]
fn the_threshold_is_a_strict_inequality() {
    // `distance_mm.abs() < DISPLAY_THRESHOLD_MM`. The face itself is
    // outside, either sign.
    assert!(within_display_threshold(0.0));
    assert!(within_display_threshold(4.5));
    assert!(within_display_threshold(-4.5));
    assert!(!within_display_threshold(5.0));
    assert!(!within_display_threshold(-5.0));
    assert!(!within_display_threshold(f64::NAN));
    assert!(!within_display_threshold(f64::INFINITY));
}
