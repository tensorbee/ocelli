//! PS3.3 C.27.2 patient-space triangle cuts in a typed held-plane basis.

use ocelli_core::Pt;
use ocelli_seg::{
    ContourError, ContourPlane, LocalContourFrame, Rgba8, SurfaceCutError, cut_surface_plane,
    stroke_surface_cut,
};

fn at(x: f64, y: f64, distance_mm: f64) -> Pt<ContourPlane> {
    Pt::new(x, y, distance_mm)
}

#[test]
fn transverse_triangle_draws_only_the_true_intersection() {
    // Patient points (0,0,0), (4,0,0), (0,4,4). On patient z=2,
    // the two signed-distance crossings have t=1/2.
    let vertices = [at(0.0, 0.0, -2.0), at(4.0, 0.0, -2.0), at(0.0, 4.0, 2.0)];
    let cut = cut_surface_plane(&vertices, &[[0, 1, 2]], 0.0, 1024);
    assert_eq!(cut, Ok(vec![[at(2.0, 2.0, 0.0), at(0.0, 2.0, 0.0)]]));
    // In a sagittal plane x=2, local x=patient y and local y=patient z.
    // Only patient edge (0,0,0) to (4,0,0) hits (2,0,0).
    // The other crossing at (2,2,2) has both local components changed.
    let sagittal = [at(0.0, 0.0, -2.0), at(0.0, 0.0, 2.0), at(4.0, 4.0, -2.0)];
    assert_eq!(
        cut_surface_plane(&sagittal, &[[0, 1, 2]], 0.0, 1024),
        Ok(vec![[at(0.0, 0.0, 0.0), at(2.0, 2.0, 0.0)]])
    );
}

#[test]
fn coplanar_faces_drop_the_interior_diagonal_and_keep_each_boundary_once() {
    let vertices = [
        at(0.0, 0.0, 0.0),
        at(4.0, 0.0, 0.0),
        at(4.0, 4.0, 0.0),
        at(0.0, 4.0, 0.0),
        at(4.0, 4.0, 5.0),
    ];
    let triangles = [[0, 1, 2], [0, 2, 3], [1, 2, 4]];
    assert_eq!(
        cut_surface_plane(&vertices, &triangles, 0.0, 1024),
        Ok(vec![
            [at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0)],
            [at(0.0, 0.0, 0.0), at(0.0, 4.0, 0.0)],
            [at(4.0, 0.0, 0.0), at(4.0, 4.0, 0.0)],
            [at(4.0, 4.0, 0.0), at(0.0, 4.0, 0.0)],
        ])
    );
}

#[test]
fn tangent_and_missed_faces_paint_no_line_and_invalid_indices_refuse() {
    let vertices = [at(0.0, 0.0, 0.0), at(4.0, 0.0, 1.0), at(0.0, 4.0, 2.0)];
    assert_eq!(
        cut_surface_plane(&vertices, &[[0, 1, 2]], 0.0, 0),
        Ok(vec![])
    );
    assert_eq!(
        cut_surface_plane(&vertices, &[[0, 1, 3]], 0.0, 1024),
        Err(SurfaceCutError::Index)
    );
    let vertices = [at(0.0, 0.0, -1.0), at(4.0, 0.0, 1.0), at(0.0, 4.0, 2.0)];
    let one_segment = std::mem::size_of::<[Pt<ContourPlane>; 2]>();
    assert_eq!(
        cut_surface_plane(&vertices, &[[0, 1, 2]], 0.0, one_segment - 1),
        Err(SurfaceCutError::Budget)
    );
    assert!(cut_surface_plane(&vertices, &[[0, 1, 2]], 0.0, one_segment).is_ok());
}

#[test]
fn surface_strokes_union_coverage_and_a_bad_later_endpoint_preserves_the_target() {
    let frame = LocalContourFrame {
        origin: at(0.0, 0.0, 0.0),
        spacing_x_mm: 1.6,
        spacing_y_mm: 0.8,
    };
    let red = Rgba8 {
        r: 255,
        g: 0,
        b: 0,
        a: 128,
    };
    let horizontal = [at(0.0, 0.8, 0.0), at(4.8, 0.8, 0.0)];
    let vertical = [at(1.6, 0.0, 0.0), at(1.6, 1.6, 0.0)];
    let mut out = [0xff; 48];
    assert_eq!(
        stroke_surface_cut(
            &[horizontal, horizontal, vertical],
            &frame,
            red,
            [4, 3],
            &mut out
        ),
        Ok(())
    );
    let want: Vec<u8> = (0..12)
        .flat_map(|index| {
            if [1, 4, 5, 6, 7, 9].contains(&index) {
                [255, 0, 0, 128]
            } else {
                [0; 4]
            }
        })
        .collect();
    assert_eq!(out.as_slice(), want.as_slice());
    let before = out;
    let bad = [at(0.0, 0.0, 0.0), at(1.6, 0.8, 1.0)];
    assert_eq!(
        stroke_surface_cut(&[horizontal, bad], &frame, red, [4, 3], &mut out),
        Err(ContourError::OutOfPlane)
    );
    assert_eq!(out, before);
    assert_eq!(
        stroke_surface_cut(&[], &frame, red, [4, 3], &mut out),
        Ok(())
    );
    assert_eq!(out, [0; 48]);
}
