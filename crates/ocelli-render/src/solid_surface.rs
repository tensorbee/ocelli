//! Opaque 3D surface projection in the physical volume camera.

use ocelli_core::{Pt, World};
use ocelli_viewport::view::f32_from_f64;

use crate::{VolumeRayCamera, VolumeRayCameraError};

/// Mesh vertex and opaque fragment programs for the depth-tested surface row.
pub const SOLID_SURFACE_WGSL: &str = include_str!("../shaders/solid-surface.wgsl");

/// World pivot and homogeneous clip rows for patient-space mesh vertices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolidSurfaceCamera {
    /// Subtract this common world pivot before converting points to GPU f32.
    pub pivot: Pt<World>,
    /// Target extent in device pixels.
    pub extent: [u32; 2],
    /// Right, up and forward clip coordinates for `(local.x, local.y, local.z, 1)`.
    /// Forward depth is normalized to `[0, 1]`, near to far.
    pub clip_rows: [[f32; 4]; 3],
}

impl SolidSurfaceCamera {
    pub(crate) fn fit(
        camera: &VolumeRayCamera,
        volume_diameter: f64,
        pan_mm: [f64; 2],
        min: Pt<World>,
        max: Pt<World>,
    ) -> Result<Self, VolumeRayCameraError> {
        let delta = [max.x - min.x, max.y - min.y, max.z - min.z];
        if delta.iter().any(|value| !value.is_finite() || *value < 0.0) {
            return Err(VolumeRayCameraError::SurfaceBounds);
        }
        let [dx, dy, dz] = delta;
        let diameter = dx.hypot(dy).hypot(dz);
        if !diameter.is_normal() {
            return Err(VolumeRayCameraError::SurfaceBounds);
        }
        let pivot = Pt::new(min.x + 0.5 * dx, min.y + 0.5 * dy, min.z + 0.5 * dz);
        let mm_per_pixel = (camera.millimetres_per_pixel / volume_diameter) * diameter;
        let [width, height] = camera.extent.map(f64::from);
        let [right, down, forward] = camera.patient_axes;
        let x_scale = 2.0 / (mm_per_pixel * width);
        let y_scale = -2.0 / (mm_per_pixel * height);
        // Leave enough room at the clip planes for f32 vertex and dot
        // rounding. This does not alter the front-to-back depth order.
        let depth_scale = (1.0 - 16.0 * f64::from(f32::EPSILON)) / diameter;
        let clip_rows = [
            clip_row(right, x_scale, -pan_mm[0] * x_scale),
            clip_row(down, y_scale, -pan_mm[1] * y_scale),
            clip_row(forward, depth_scale, 0.5),
        ];
        if !mm_per_pixel.is_normal()
            || ![x_scale, y_scale, depth_scale]
                .into_iter()
                .map(f32_from_f64)
                .all(f32::is_normal)
            || !clip_rows.into_iter().flatten().all(f32::is_finite)
        {
            return Err(VolumeRayCameraError::Fit);
        }
        Ok(Self {
            pivot,
            extent: camera.extent,
            clip_rows,
        })
    }
}

fn clip_row([x, y, z]: [f64; 3], scale: f64, offset: f64) -> [f32; 4] {
    [x * scale, y * scale, z * scale, offset].map(f32_from_f64)
}
