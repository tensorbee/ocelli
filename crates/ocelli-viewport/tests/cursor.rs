//! F-252 slice B. The stack cursor against patient space.
//!
//! The fixtures are hand-computed from PS3.3 C.7.6.2.1.1 and PS3.3
//! 10.7.1.3, not from code output. All spacings are powers of two, so
//! every value below is exact in binary `f64`.
//!
//! Source S: IPP (0, 0, 4), row cosine X (1, 0, 0), column cosine Y
//! (0, 1, 0), Pixel Spacing row 0.5 and column 2.0, 3 rows and 4 columns.
//! PS3.3 10.7.1.3: the first Pixel Spacing value is the row spacing and
//! the second the column spacing, so the row spacing 0.5 is Δj and the
//! column spacing 2.0 is Δi of Equation C.7.6.2.1-1,
//! `Pxyz = Sxyz + Xxyz * Δi * i + Yxyz * Δj * j`. S0 is S with Rows 1 and
//! Pixel Spacing `0\2`, the zero row spacing 10.7.1.3 allows on a single
//! row. S1 is S with Columns 1 and Pixel Spacing `0.5\0`, the zero column
//! spacing 10.7.1.3 allows on a single column.
//!
//! Target T1: IPP (6, 0, 8), row cosine (0, 1, 0), column cosine
//! (0, 0, -1), Pixel Spacing row 0.5 and column 2.0, 20 rows and 8
//! columns. The unit normal is `(0,1,0) x (0,0,-1) = (-1, 0, 0)`. T2 is T1
//! with IPP (6, 0, 7.75) and Rows 8. T3 is T1 with Rows 8. T4 is T1 with
//! Rows 1 and Pixel Spacing `0\2`. T5 is T1 with Columns 1 and Pixel
//! Spacing `0.5\0`.
//!
//! The threshold rule is slice A's `within_display_threshold`, the
//! cornerstone3D 5.8.2 `ReferenceCursors.js:275` rule `distance <
//! displayThreshold` with `displayThreshold` 5, and the page convention
//! is slice A's too, page = index + 0.5 on both axes.

use ocelli_core::{Index, Pt, World};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient, PixelError,
    PixelSpacing,
};
// Every rule below is imported through the `ocelli_viewport::link`
// re-export, the same route a slice C caller takes, so the test proves the
// re-export carries them.
use ocelli_viewport::link::{
    LinkError, PlaneLocation, index_from_page, locate_on_plane, nearest_slice_to_point,
    page_from_index, page_inside, point_on_plane, within_display_threshold,
};

/// `row_mm` and `column_mm` in Pixel Spacing's own order, PS3.3 10.7.1.3.
fn plane(
    position: [f64; 3],
    row: [f64; 3],
    column: [f64; 3],
    row_mm: f64,
    column_mm: f64,
    rows: u32,
    columns: u32,
) -> Result<ImagePlane, String> {
    let built = || -> Result<ImagePlane, PixelError> {
        ImagePlane::new(
            ImagePositionPatient::new(position)?,
            ImageOrientationPatient::new(row, column)?,
            PixelSpacing::new(row_mm, column_mm)?,
            ImageDimensions::new(rows, columns)?,
        )
    };
    built().map_err(|error| format!("the fixture plane was refused: {error:?}"))
}

/// Source S, hand-computed in the file header. Columns 4 and Rows 3 are
/// the plan's fixture, so slice C's route fixture and this one describe
/// one source.
fn source() -> Result<ImagePlane, String> {
    plane(
        [0.0, 0.0, 4.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        0.5,
        2.0,
        3,
        4,
    )
}

/// Source S0, S with Rows 1 and Pixel Spacing `0\2`.
fn source_zero_row() -> Result<ImagePlane, String> {
    plane(
        [0.0, 0.0, 4.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        0.0,
        2.0,
        1,
        4,
    )
}

/// Source S1, S with Columns 1 and Pixel Spacing `0.5\0`.
fn source_zero_column() -> Result<ImagePlane, String> {
    plane(
        [0.0, 0.0, 4.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        0.5,
        0.0,
        3,
        1,
    )
}

/// Target T1 with IPP `z` and `rows`, T2 to T4 by their arguments.
fn target(z: f64, rows: u32, row_mm: f64) -> Result<ImagePlane, String> {
    plane(
        [6.0, 0.0, z],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        row_mm,
        2.0,
        rows,
        8,
    )
}

/// Target T5, T1 with Columns 1 and Pixel Spacing `0.5\0`, the zero column
/// spacing PS3.3 10.7.1.3 allows on a single column as well as on a single
/// row.
fn target_zero_column() -> Result<ImagePlane, String> {
    plane(
        [6.0, 0.0, 8.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        0.5,
        0.0,
        20,
        1,
    )
}

/// An axial slice at height `z`, normal (0, 0, 1), for the stacks of AC2
/// and AC3. The spacings never enter a distance, which is measured along
/// the normal alone.
fn axial(z: f64) -> Result<ImagePlane, String> {
    plane(
        [0.0, 0.0, z],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        0.5,
        0.5,
        4,
        4,
    )
}

/// A patient point at height `z` on the stack axis.
fn point_z(z: f64) -> Pt<World> {
    Pt::<World>::new(0.0, 0.0, z)
}

/// The chain slice C's route will compose, written here from the shared
/// functions so the crate rows exercise it end to end: a page point to an
/// index, the index to a patient point on the source plane, that point
/// located on the target plane, and the located index back to a page
/// point. The drawn decision is slice A's membership rule and slice A's
/// threshold rule together, never either alone.
fn route(
    source: &ImagePlane,
    target: &ImagePlane,
    page: (f64, f64),
    target_width: u32,
    target_height: u32,
) -> Result<((f64, f64), bool), LinkError> {
    let index = Pt::<Index>::new(index_from_page(page.0), index_from_page(page.1), 0.0);
    let point = point_on_plane(source, index)?;
    let located = locate_on_plane(point, target)?;
    let page = (
        page_from_index(located.column),
        page_from_index(located.row),
    );
    let drawn = page_inside(page.0, page.1, target_width, target_height)
        && within_display_threshold(located.distance_mm);
    Ok((page, drawn))
}

/// A test-local transcription of cornerstone3D 5.8.2's
/// `calculateMinimalDistanceForStackViewport`
/// (`@cornerstonejs/core/dist/esm/utilities/getClosestStackImageIndexForPoint.js:9-59`),
/// so the walk answers the rows state are executable. The walk starts at
/// the shown index with that distance, or infinity when it has none
/// (`:24-27`), walks up replacing on an equal or smaller distance and
/// breaking otherwise (`:29-42`), then walks down skipping a null or equal
/// distance and replacing only on a strictly smaller one, breaking
/// otherwise (`:43-57`). The distance is `Math.abs(numerator) / |normal|`
/// (`planar.js:38-44`), the absolute value of `locate_on_plane`'s signed
/// distance over a unit normal, which every fixture plane here has. A
/// slice the oracle reads no geometry from (`:17`, `:32`, `:47`) and a
/// projection `locate_on_plane` refuses both answer nothing and are
/// skipped.
fn oracle_walk(point: Pt<World>, shown: usize, stack: &[Option<ImagePlane>]) -> Option<usize> {
    let distance = |index: usize| -> Option<f64> {
        let plane = stack.get(index)?.as_ref()?;
        let located = locate_on_plane(point, plane).ok()?;
        Some(located.distance_mm.abs())
    };
    let mut closest = (distance(shown).unwrap_or(f64::INFINITY), shown);
    for index in shown + 1..stack.len() {
        match distance(index) {
            None => continue,
            Some(d) if d <= closest.0 => closest = (d, index),
            Some(_) => break,
        }
    }
    for index in (0..shown).rev() {
        match distance(index) {
            None => continue,
            // The oracle's `===` (`:47`), as bit equality, which is the
            // same comparison for these exact binary distances.
            Some(d) if d.to_bits() == closest.0.to_bits() => continue,
            Some(d) if d < closest.0 => closest = (d, index),
            Some(_) => break,
        }
    }
    (closest.0 != f64::INFINITY).then_some(closest.1)
}

#[test]
fn ac1_projection_and_location() -> Result<(), String> {
    // PS3.3 C.7.6.2.1.1, Equation C.7.6.2.1-1. S spans the plane with X
    // (1,0,0) at Δi = 2.0 and Y (0,1,0) at Δj = 0.5. The page point
    // (2.5, 1.5) is index (2, 1, 0), first pixel centre 0, so the patient
    // point is (0,0,4) + (1,0,0)*2.0*2 + (0,1,0)*0.5*1 = (4, 0.5, 4).
    let s = source()?;
    let world = point_on_plane(&s, Pt::<Index>::new(2.0, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!((world.x, world.y, world.z), (4.0, 0.5, 4.0));
    // T1. p - IPP = (4,0.5,4) - (6,0,8) = (-2, 0.5, -4). Against X (0,1,0)
    // the component is 0.5, so i = 0.5 / 2.0 = 0.25. Against Y (0,0,-1) the
    // component is 4, so j = 4 / 0.5 = 8. The signed distance along the
    // normal (-1,0,0) is (-1,0,0) . (-2,0.5,-4) = 2.
    let t1 = target(8.0, 20, 0.5)?;
    let located = locate_on_plane(world, &t1).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(
        located,
        PlaneLocation {
            column: 0.25,
            row: 8.0,
            distance_mm: 2.0,
        }
    );
    // The signed contract. Page (4.0, 1.5) is index (3.5, 1, 0) on S, the
    // right edge of the plan's 4 columns. The patient point is
    // (0,0,4) + (1,0,0)*2.0*3.5 + (0,1,0)*0.5*1 = (7, 0.5, 4). On T1
    // p - IPP = (1, 0.5, -4), so against X (0,1,0) i = 0.5 / 2.0 = 0.25,
    // against Y (0,0,-1) j = 4 / 0.5 = 8, and the signed distance along
    // the normal (-1,0,0) is (-1,0,0) . (1, 0.5, -4) = -1. The point lies
    // opposite the normal from the IPP, so the sign is negative, and the
    // sign is the published contract of `locate_on_plane`.
    let world = point_on_plane(&s, Pt::<Index>::new(3.5, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!((world.x, world.y, world.z), (7.0, 0.5, 4.0));
    let located = locate_on_plane(world, &t1).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(
        located,
        PlaneLocation {
            column: 0.25,
            row: 8.0,
            distance_mm: -1.0,
        }
    );
    // The threshold rule reads the absolute value, so a negative distance
    // inside 5 is drawn.
    assert!(within_display_threshold(located.distance_mm));
    // The composed row exercises the same point from page (2.5, 1.5): index
    // (2,1,0) through S, located on T1 at column 0.25 and row 8, so the
    // page point is (0.25 + 0.5, 8 + 0.5) = (0.75, 8.5). That is inside 8
    // by 20 and the distance 2 is below the threshold 5, so it is drawn.
    let (page, drawn) =
        route(&s, &t1, (2.5, 1.5), 8, 20).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(page, (0.75, 8.5));
    assert!(drawn);
    Ok(())
}

#[test]
fn ac2_nearest_slice_and_tie() -> Result<(), String> {
    // PS3.3 C.7.6.2 Table C.7-10 places each slice by its own IPP. An axial
    // stack at z 0, 10 and 20, each normal (0,0,1), measures a point z
    // against each IPP as |p.z - z|. The tag Spacing Between Slices 5 would
    // read 10/5 = 2 for a point at z 10, one past the last index, so the
    // answer must come from the planes and never from the tag.
    let stack = [Some(axial(0.0)?), Some(axial(10.0)?), Some(axial(20.0)?)];
    // Point z 10: distances 10, 0, 10. Names 1.
    assert_eq!(nearest_slice_to_point(point_z(10.0), &stack), Ok(1));
    // Point z 5: distances 5, 5, 15. Indexes 0 and 1 tie and the tie names
    // the highest, 1. The oracle's walk names the same index from any shown
    // index, worked for shown 0, 1 and 2 against its own rules of replacing
    // on an equal or smaller distance upward and a strictly smaller one
    // downward.
    assert_eq!(nearest_slice_to_point(point_z(5.0), &stack), Ok(1));
    // Point z 15: distances 15, 5, 5. Indexes 1 and 2 tie and the tie names
    // 2.
    assert_eq!(nearest_slice_to_point(point_z(15.0), &stack), Ok(2));
    // The plan's "checked against the walk for every shown index",
    // executable: the transcribed walk names the same index as the scan
    // for every point above from every shown index.
    for z in [10.0, 5.0, 15.0] {
        let expected = nearest_slice_to_point(point_z(z), &stack).ok();
        for shown in 0..stack.len() {
            assert_eq!(oracle_walk(point_z(z), shown, &stack), expected);
        }
    }
    Ok(())
}

#[test]
fn ac3_discriminating_stacks() -> Result<(), String> {
    // Row 1: z 0, 10, 30, 40. Point z 30: distances 30, 20, 0, 10, names 2.
    // A tag with Spacing Between Slices 5 gives 30/5 = 6, out of range, the
    // first gap 10 gives 30/10 = 3 and the median gap 10 gives 3. Only the
    // per-slice scan answers 2.
    let stack = [
        Some(axial(0.0)?),
        Some(axial(10.0)?),
        Some(axial(30.0)?),
        Some(axial(40.0)?),
    ];
    assert_eq!(nearest_slice_to_point(point_z(30.0), &stack), Ok(2));
    // Row 2, the stated method difference. The list z 0, 30, 10, 20 is not
    // in spatial order. Point z 10, shown index 0. The scan names 2, whose
    // distance is 0. The oracle's walk from 0 measures 10, then 20 at
    // index 1, an increase, and stops there, naming 0. The scan must not
    // break on an increase.
    let stack = [
        Some(axial(0.0)?),
        Some(axial(30.0)?),
        Some(axial(10.0)?),
        Some(axial(20.0)?),
    ];
    assert_eq!(nearest_slice_to_point(point_z(10.0), &stack), Ok(2));
    // The walk's own answer, executable through the transcription: from
    // shown 0 the walk measures 10 at index 0, then 20 at index 1, an
    // increase, and breaks there, naming 0, while the scan names 2 at
    // distance 0.
    assert_eq!(oracle_walk(point_z(10.0), 0, &stack), Some(0));
    // Row 3: z 0, None, 20. A None entry has no geometry and is skipped,
    // never read as distance 0, which would name 1. Point z 10: distances
    // 10 and 10 tie at indexes 0 and 2 and the tie names the highest, 2,
    // not the lower, 0.
    let stack = [Some(axial(0.0)?), None, Some(axial(20.0)?)];
    assert_eq!(nearest_slice_to_point(point_z(10.0), &stack), Ok(2));
    // Row 4: an all-None list of three and an empty list have no geometry
    // at all and are Degenerate.
    let stack: [Option<ImagePlane>; 3] = [None, None, None];
    assert_eq!(
        nearest_slice_to_point(point_z(0.0), &stack),
        Err(LinkError::Degenerate)
    );
    let stack: [Option<ImagePlane>; 0] = [];
    assert_eq!(
        nearest_slice_to_point(point_z(0.0), &stack),
        Err(LinkError::Degenerate)
    );
    Ok(())
}

#[test]
fn ac4_stack_display_threshold() -> Result<(), String> {
    // ReferenceCursors.js:275 keeps the cursor only when
    // distance < displayThreshold, and the threshold is 5. Source S and
    // target T1, page y 1.5 throughout, so the index row is 1 and world y
    // is 0.5 on every row below. On S the world x of page x is
    // 2.0 * (page x - 0.5), and on T1 the distance is |6 - world x|.
    let s = source()?;
    let t1 = target(8.0, 20, 0.5)?;
    // Page x 1.125: i = 0.625, world x = 2.0 * 0.625 = 1.25, distance
    // |6 - 1.25| = 4.75, below the threshold, drawn. Every value here is
    // exact in binary f64, so the comparison is by bits.
    let world = point_on_plane(&s, Pt::<Index>::new(0.625, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    let located = locate_on_plane(world, &t1).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(located.distance_mm.to_bits(), 4.75_f64.to_bits());
    assert!(within_display_threshold(located.distance_mm));
    // Page x 1.0: i = 0.5, world x = 1.0, distance |6 - 1.0| = 5.0 exactly.
    // The comparison is strict, so exactly 5.0 is not drawn.
    let world = point_on_plane(&s, Pt::<Index>::new(0.5, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    let located = locate_on_plane(world, &t1).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(located.distance_mm.to_bits(), 5.0_f64.to_bits());
    assert!(!within_display_threshold(located.distance_mm));
    // Page x 0.5: i = 0, world x = 0, distance 6, not drawn.
    let world = point_on_plane(&s, Pt::<Index>::new(0.0, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    let located = locate_on_plane(world, &t1).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(located.distance_mm.to_bits(), 6.0_f64.to_bits());
    assert!(!within_display_threshold(located.distance_mm));
    // One composed row at the boundary: from page (1.0, 1.5) the located index
    // on T1 is column 0.25 and row 8, so the page point is (0.75, 8.5),
    // inside, and the distance is exactly 5.0, so the route does not draw.
    // The refusal is the threshold's, never a page-side inside test's.
    let (page, drawn) =
        route(&s, &t1, (1.0, 1.5), 8, 20).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(page, (0.75, 8.5));
    assert!(!drawn);
    Ok(())
}

#[test]
fn ac5_membership_and_refusals() -> Result<(), String> {
    // AC1's point, world (4, 0.5, 4) on S.
    let s = source()?;
    let world = point_on_plane(&s, Pt::<Index>::new(2.0, 1.0, 0.0))
        .map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!((world.x, world.y, world.z), (4.0, 0.5, 4.0));
    // T2 is T1 with IPP (6, 0, 7.75) and Rows 8. p - IPP = (-2, 0.5, -3.75),
    // so j = 3.75 / 0.5 = 7.5 and the page y is exactly 8.0, inside 8 rows,
    // and the distance along (-1,0,0) is 2, below the threshold, so it is
    // drawn at (0.75, 8.0).
    let t2 = target(7.75, 8, 0.5)?;
    let located = locate_on_plane(world, &t2).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(
        located,
        PlaneLocation {
            column: 0.25,
            row: 7.5,
            distance_mm: 2.0,
        }
    );
    let page = (
        page_from_index(located.column),
        page_from_index(located.row),
    );
    assert_eq!(page, (0.75, 8.0));
    assert!(page_inside(page.0, page.1, 8, 8));
    assert!(within_display_threshold(located.distance_mm));
    // T3 is T1 with Rows 8. j = 8, so the page y is 8.5, past the last row,
    // outside, not drawn however small the distance is.
    let t3 = target(8.0, 8, 0.5)?;
    let located = locate_on_plane(world, &t3).map_err(|error| format!("refused: {error:?}"))?;
    assert_eq!(
        located,
        PlaneLocation {
            column: 0.25,
            row: 8.0,
            distance_mm: 2.0,
        }
    );
    let page = (
        page_from_index(located.column),
        page_from_index(located.row),
    );
    assert_eq!(page, (0.75, 8.5));
    assert!(!page_inside(page.0, page.1, 8, 8));
    // T4 is T1 with Rows 1 and Pixel Spacing `0\2`, the zero row spacing
    // PS3.3 10.7.1.3 allows on a single row. The projection is refused
    // before it runs, because `index_to_world` substitutes 1.0 for the zero
    // spacing and the inverse would read a millimetre value as an index:
    // j would be 4 / 1.0 = 4 and the page y 4.5, an answer about an image
    // that has no such row.
    let t4 = target(8.0, 1, 0.0)?;
    assert_eq!(locate_on_plane(world, &t4), Err(LinkError::Degenerate));
    // T5 is T1 with Columns 1 and Pixel Spacing `0.5\0`, the zero column
    // spacing PS3.3 10.7.1.3 allows on a single column as well as on a
    // single row. AC1's point, world (4, 0.5, 4), is refused before it is
    // projected. Without the check `index_to_world` substitutes 1.0 for
    // the zero column spacing and the inverse reads a millimetre value as
    // an index: against X (0,1,0), the cosine that carries Δi, the
    // component of p - IPP = (-2, 0.5, -4) is 0.5, so i would be
    // 0.5 / 1.0 = 0.5 and the page x 1.0, which `page_inside` admits on a
    // width of 1.
    let t5 = target_zero_column()?;
    assert_eq!(locate_on_plane(world, &t5), Err(LinkError::Degenerate));
    // S1 is S with Columns 1 and Pixel Spacing `0.5\0`, index (0.25, 1).
    // `point_on_plane` refuses the zero column spacing before it builds
    // the point. Without the check the substituted 1.0 gives
    // (0,0,4) + (1,0,0)*1.0*0.25 + (0,1,0)*0.5*1 = (0.25, 0.5, 4), a
    // millimetre value read as a column index.
    assert_eq!(
        point_on_plane(&source_zero_column()?, Pt::<Index>::new(0.25, 1.0, 0.0)),
        Err(LinkError::Degenerate)
    );
    // S0 is S with Rows 1 and Pixel Spacing `0\2`, page (2.5, 0.75), index
    // (2, 0.25). The zero source spacing is refused in `point_on_plane`.
    let s0 = source_zero_row()?;
    assert_eq!(
        point_on_plane(&s0, Pt::<Index>::new(2.0, 0.25, 0.0)),
        Err(LinkError::Degenerate)
    );
    // Through the composed chain the same refusal answers every target and
    // no point is written.
    let t1 = target(8.0, 20, 0.5)?;
    assert_eq!(
        route(&s0, &t1, (2.5, 0.75), 8, 20),
        Err(LinkError::Degenerate)
    );
    // A non-finite point is Degenerate.
    assert_eq!(
        locate_on_plane(Pt::<World>::new(f64::NAN, 0.5, 4.0), &t1,),
        Err(LinkError::Degenerate)
    );
    assert_eq!(
        locate_on_plane(Pt::<World>::new(f64::INFINITY, 0.5, 4.0), &t1,),
        Err(LinkError::Degenerate)
    );
    Ok(())
}
