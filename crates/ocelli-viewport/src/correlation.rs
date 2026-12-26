//! Physical point correlation for a slide frame and a patient frame.

use alloc::string::String;
use glam::{DMat4, DVec2, DVec3};
use ocelli_core::{Pt, Transform, World};
use serde::Deserialize;

/// DICOM slide coordinates in millimetres on all three axes.
#[derive(Debug, PartialEq)]
pub enum SlideMm {}

/// One frame-bound affine from slide millimetres to patient LPS millimetres.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Registration {
    pub slide_frame: String,
    pub volume_frame: String,
    pub slide_mm_to_patient_lps_mm: [[f64; 4]; 4],
}

impl Registration {
    /// Admit an affine only for the two named open coordinate frames.
    #[must_use]
    pub fn bind(&self, slide: &str, volume: &str) -> Option<Transform<SlideMm, World>> {
        let rows = self.slide_mm_to_patient_lps_mm;
        let matrix = DMat4::from_cols_array_2d(&rows).transpose();
        if slide.is_empty()
            || volume.is_empty()
            || slide != self.slide_frame
            || volume != self.volume_frame
            || rows.last() != Some(&[0.0, 0.0, 0.0, 1.0])
            || !matrix.is_finite()
        {
            return None;
        }
        let det = matrix.determinant();
        if !det.is_finite() || det == 0.0 || !matrix.inverse().is_finite() {
            return None;
        }
        Some(Transform::from_mat4(matrix))
    }
}

/// An admitted pyramid level in the displayed slide matrix.
pub struct SlidePlane {
    pub size: [u32; 2],
    pub spacing_mm: [f64; 2],
    pub display_origin: [f64; 2],
    pub display_scale: [f64; 2],
    pub origin_xy_mm: [f64; 2],
    pub focus_um: f64,
    pub direction: [f64; 6],
}

impl SlidePlane {
    fn basis(&self) -> (DVec3, DVec3, DVec3) {
        let [rx, ry, rz, cx, cy, cz] = self.direction;
        let [x, y] = self.origin_xy_mm;
        (
            DVec3::new(x, y, self.focus_um / 1000.0),
            DVec3::new(rx, ry, rz),
            DVec3::new(cx, cy, cz),
        )
    }

    fn contains(&self, column: f64, row: f64) -> bool {
        let [width, height] = self.size;
        (0.0..f64::from(width)).contains(&column) && (0.0..f64::from(height)).contains(&row)
    }

    /// Convert the addressed level pixel centre into slide millimetres.
    #[must_use]
    pub fn point(&self, [x, y]: [f64; 2]) -> Option<Pt<SlideMm>> {
        let [left, top] = self.display_origin;
        let [width, height] = self.display_scale;
        let pixel = DVec2::new((x - left) / width, (y - top) / height).floor();
        let (column, row) = (pixel.x, pixel.y);
        if !self.contains(column, row) {
            return None;
        }
        let (origin, across, down) = self.basis();
        let [column_spacing, row_spacing] = self.spacing_mm;
        let result = origin + across * (column * column_spacing) + down * (row * row_spacing);
        result
            .is_finite()
            .then(|| Pt::new(result.x, result.y, result.z))
    }

    /// Locate a physical point in the displayed level's pixel-edge space.
    #[must_use]
    pub fn pixel(&self, point: Pt<SlideMm>) -> Option<[f64; 2]> {
        let (origin, across, down) = self.basis();
        let relative = DVec3::new(point.x, point.y, point.z) - origin;
        // One micrometre covers focal-position precision at the slide carrier.
        let normal = across.cross(down);
        let normal_length = normal.length();
        if !relative.is_finite()
            || !normal_length.is_finite()
            || normal_length == 0.0
            || relative.dot(normal).abs() > 0.001 * normal_length
        {
            return None;
        }
        let [column_spacing, row_spacing] = self.spacing_mm;
        // DICOM direction cosines can be rounded in DS. The dual basis
        // inverts the two admitted directions even if their dot is nonzero.
        let squared = normal.length_squared();
        let column = relative.dot(down.cross(normal)) / squared / column_spacing + 0.5;
        let row = relative.dot(normal.cross(across)) / squared / row_spacing + 0.5;
        if !self.contains(column, row) {
            return None;
        }
        let [left, top] = self.display_origin;
        let [width, height] = self.display_scale;
        Some([left + column * width, top + row * height])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_slide_uses_independent_spacings_and_micrometre_depth() -> Result<(), &'static str> {
        let plane = SlidePlane {
            size: [100, 100],
            spacing_mm: [0.02, 0.03],
            display_origin: [11.0, 7.0],
            display_scale: [2.0, 2.0],
            origin_xy_mm: [14.0, 9.0],
            focus_um: 250.0,
            direction: [0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
        };
        // PS3.3 C.8.12.14.1.2 and C.8.12.2.1. At column 25, row 10,
        // the steps are +0.5 mm along Y and -0.3 mm along X.
        let expected = Pt::new(13.7, 9.5, 0.25);
        assert_eq!(plane.point([62.0, 28.0]), Some(expected));
        let [x, y] = plane
            .pixel(expected)
            .ok_or("expected point on the observed focal plane")?;
        assert!((x - 62.0).abs() < 1e-10 && (y - 28.0).abs() < 1e-10);
        assert!(plane.pixel(Pt::new(13.7, 9.5, 0.5)).is_none());
        assert!(plane.point([10.9, 28.0]).is_none());
        Ok(())
    }

    #[test]
    fn rounded_slide_cosines_recover_a_point_across_a_large_matrix() -> Result<(), &'static str> {
        let plane = SlidePlane {
            size: [100, 1_000_001],
            spacing_mm: [0.001, 0.001],
            display_origin: [0.0; 2],
            display_scale: [1.0; 2],
            origin_xy_mm: [0.0; 2],
            focus_um: 0.0,
            direction: [1.0, 0.0, 0.0, 0.0000019, 0.999999999998, 0.0],
        };
        // PS3.3 C.8.12.14.1.2. One million rows add 0.0019 mm to X
        // through the rounded column direction. Column 10 adds 0.010 mm.
        // An ordinary dot projection drifts by 1.9 columns here.
        let [x, y] = plane
            .pixel(Pt::new(0.0119, 999.999999998, 0.0))
            .ok_or("the physical point is inside the slide")?;
        assert!((x - 10.5).abs() < 1e-7);
        assert!((y - 1_000_000.5).abs() < 1e-7);
        Ok(())
    }

    #[test]
    fn affine_respects_frame_order_and_supports_both_directions() -> Result<(), &'static str> {
        let mut supplied = Registration {
            slide_frame: "2.25.1".into(),
            volume_frame: "2.25.2".into(),
            slide_mm_to_patient_lps_mm: [
                [0.0, -1.0, 0.0, 22.0],
                [1.0, 0.0, 0.0, 18.0],
                [0.0, 0.0, 2.0, 7.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        assert!(supplied.bind("2.25.2", "2.25.1").is_none());
        let transform = supplied
            .bind("2.25.1", "2.25.2")
            .ok_or("expected the supplied invertible affine")?;
        // PS3.3 C.20.2. The 90-degree turn sends (4, 6) to (-6, 4),
        // and the offset and Z scale send (4, 6, 0.25) to (16, 22, 7.5).
        let point = Pt::new(4.0, 6.0, 0.25);
        let target = Pt::new(16.0, 22.0, 7.5);
        assert_eq!(transform.apply(point), target);
        assert_eq!(transform.inverse().apply(target), point);
        if let Some(row) = supplied.slide_mm_to_patient_lps_mm.get_mut(2) {
            *row = [0.0; 4];
        }
        assert!(supplied.bind("2.25.1", "2.25.2").is_none());
        Ok(())
    }
}
