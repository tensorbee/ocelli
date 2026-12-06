//! The native acquired overlay's view of an exact held DICOM frame.

use ocelli_core::{Index, Pt, Transform, World};
use ocelli_dicom::{FrameGeometry, positions_coincide};
use ocelli_seg::{ContourPlane, LocalContourFrame};

use super::NativeSegError;

pub(super) struct AcquiredContourPlane {
    pub extent: [u32; 2],
    pub frame: LocalContourFrame,
    pub world_to_index: Transform<World, Index>,
}

impl AcquiredContourPlane {
    pub(super) fn new(geometry: FrameGeometry) -> Self {
        let plane = geometry.plane();
        let dimensions = plane.dimensions();
        let spacing = plane.spacing();
        Self {
            extent: [dimensions.columns(), dimensions.rows()],
            frame: LocalContourFrame {
                origin: Pt::new(0.0, 0.0, 0.0),
                spacing_x_mm: extended_spacing(spacing.column_mm()),
                spacing_y_mm: extended_spacing(spacing.row_mm()),
            },
            world_to_index: geometry.index_to_world().inverse(),
        }
    }

    pub(super) fn rgba_bytes(&self) -> Result<usize, NativeSegError> {
        let [width, height] = self.extent.map(usize::try_from);
        width
            .ok()
            .zip(height.ok())
            .and_then(|(width, height)| width.checked_mul(height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(NativeSegError::Budget)
    }

    pub(super) fn project(&self, point: Pt<World>) -> Pt<ContourPlane> {
        let local = self.world_to_index.apply(point);
        let z = if positions_coincide(local.z, 0.0) {
            0.0
        } else {
            local.z
        };
        Pt::new(
            local.x * self.frame.spacing_x_mm,
            local.y * self.frame.spacing_y_mm,
            z,
        )
    }
}

// ImagePlane's invertible affine extends a zero-spaced singleton by one
// millimetre. The only valid image centre on that axis is still zero.
fn extended_spacing(spacing: f64) -> f64 {
    if spacing > 0.0 { spacing } else { 1.0 }
}
