//! The orthographic camera for the F-255 volume ray.
//!
//! The patient's orthonormal volume basis carries the camera orientation.
//! Voxel coordinates are continuous, with zero at the centre of the first
//! voxel. The ray's parameter is patient millimetres.

use ocelli_core::{Index, Pt, World};
use ocelli_pixel::{DIRECTION_COSINE_TOLERANCE, ImageOrientationPatient};
use ocelli_viewport::view::f32_from_f64;
use ocelli_volume::{ViewBox, Volume};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RayGeometry {
    pub(crate) dims: [u32; 3],
    pub(crate) spacing_mm: [f32; 3],
    pub(crate) origin_mm: [f64; 3],
    pub(crate) direction: [[f64; 3]; 3],
}

/// Fixed camera uniform. The zero value preserves the legacy fixed-axis walk.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct RayCameraUniform {
    first: [f32; 4],
    column: [f32; 4],
    row: [f32; 4],
    forward: [f32; 4],
    light: [f32; 4],
    extent: [u32; 4],
}

const _: () = assert!(core::mem::size_of::<RayCameraUniform>() == 96);

fn displaced([x, y, z]: [f64; 3], [dx, dy, dz]: [f64; 3], distance: f64) -> [f64; 3] {
    [x + distance * dx, y + distance * dy, z + distance * dz]
}

/// A refused orthographic volume camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VolumeRayCameraError {
    /// The camera has a non-finite control, elevation at or beyond a pole,
    /// or non-positive zoom.
    #[error("invalid volume camera controls")]
    Controls,
    /// The viewport has no device pixels in one or both axes.
    #[error("empty volume camera extent")]
    Extent,
    /// The dimensions, spacing or direction cannot describe a volume.
    #[error("invalid volume camera geometry")]
    Geometry,
    /// The fitted ray parameters cannot be represented.
    #[error("volume camera fit is not finite")]
    Fit,
    /// Surface geometry does not provide nonempty finite drawable bounds.
    #[error("invalid solid surface bounds")]
    SurfaceBounds,
}

/// An orthographic volume camera and the affine ray grid it sends to a
/// device-sized target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeRayCamera {
    /// The panned camera plane centre in patient millimetres, at the depth
    /// of the volume centre.
    pub centre_world: Pt<World>,
    /// Patient-space right, down and forward unit vectors.
    pub patient_axes: [[f64; 3]; 3],
    /// The size of a device pixel on the camera plane.
    pub millimetres_per_pixel: f64,
    /// Width and height in device pixels.
    pub extent: [u32; 2],
    /// The voxel-space ray origin for the centre of the first device pixel.
    pub first_voxel: Pt<Index>,
    /// The change in voxel-space ray origin one pixel to the right.
    pub column_step: [f64; 3],
    /// The change in voxel-space ray origin one pixel down.
    pub row_step: [f64; 3],
    /// The voxel-space displacement per patient millimetre along the ray.
    pub direction_per_mm: [f64; 3],
    geometry: RayGeometry,
    diameter_mm: f64,
    light_in_volume: [f64; 3],
    pan_mm: [f64; 2],
}

impl VolumeRayCamera {
    /// Fit the full voxel box in the viewport and apply orbit, pan and zoom.
    ///
    /// Zero angles look down the increasing slice axis, with increasing
    /// column and row indices to the right and down. Azimuth wraps at a
    /// full turn. Positive pan follows the camera's right and down vectors.
    /// The enclosing sphere keeps the fit scale fixed during an orbit.
    ///
    /// # Errors
    ///
    /// Returns the named refusal for invalid controls, an empty target,
    /// unusable volume geometry or an unrepresentable fit.
    pub fn fit(
        volume: &Volume,
        extent: [u32; 2],
        azimuth_deg: f64,
        elevation_deg: f64,
        pan_mm: [f64; 2],
        zoom: f64,
    ) -> Result<Self, VolumeRayCameraError> {
        if !azimuth_deg.is_finite()
            || !elevation_deg.is_finite()
            || elevation_deg.abs() >= 90.0
            || pan_mm.iter().any(|value| !value.is_finite())
            || !zoom.is_finite()
            || zoom <= 0.0
        {
            return Err(VolumeRayCameraError::Controls);
        }
        let [width, height] = extent;
        if width == 0 || height == 0 {
            return Err(VolumeRayCameraError::Extent);
        }
        let [x, y, z] = volume.direction.to_cols_array_2d();
        let orientation =
            ImageOrientationPatient::new(x, y).map_err(|_| VolumeRayCameraError::Geometry)?;
        let normal = orientation.row().cross(orientation.column());
        if volume.dims.contains(&0)
            || z.iter().zip(normal.to_array()).any(|(actual, expected)| {
                !actual.is_finite() || (actual - expected).abs() > DIRECTION_COSINE_TOLERANCE
            })
            || volume
                .spacing
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err(VolumeRayCameraError::Geometry);
        }

        let (sin_a, cos_a) = match azimuth_deg.rem_euclid(360.0) {
            0.0 => (0.0, 1.0),
            90.0 => (1.0, 0.0),
            180.0 => (0.0, -1.0),
            270.0 => (-1.0, 0.0),
            angle => angle.to_radians().sin_cos(),
        };
        let (sin_e, cos_e) = elevation_deg.to_radians().sin_cos();
        let right = [cos_a, 0.0, -sin_a];
        let down = [-sin_a * sin_e, cos_e, -cos_a * sin_e];
        let forward = [sin_a * cos_e, sin_e, cos_a * cos_e];
        let [sx, sy, sz] = volume.spacing;
        let [nx, ny, nz] = volume.dims.map(f64::from);
        let [dx, dy, dz] = [nx * sx, ny * sy, nz * sz];
        let diameter = (dx * dx + dy * dy + dz * dz).sqrt();
        let radius = diameter * 0.5;
        let millimetres_per_pixel = diameter / f64::from(width.min(height)) / zoom;
        if !millimetres_per_pixel.is_finite() || millimetres_per_pixel <= 0.0 {
            return Err(VolumeRayCameraError::Fit);
        }

        let to_index = |axis: [f64; 3]| [axis[0] / sx, axis[1] / sy, axis[2] / sz];
        let right_index = to_index(right);
        let down_index = to_index(down);
        let direction_per_mm = to_index(forward);
        let column_step = right_index.map(|value| value * millimetres_per_pixel);
        let row_step = down_index.map(|value| value * millimetres_per_pixel);
        let centre_index = [(nx - 1.0) * 0.5, (ny - 1.0) * 0.5, (nz - 1.0) * 0.5];
        let panned_index = displaced(
            displaced(centre_index, right_index, pan_mm[0]),
            down_index,
            pan_mm[1],
        );
        let column_offset = (1.0 - f64::from(width)) * 0.5;
        let row_offset = (1.0 - f64::from(height)) * 0.5;
        let first = displaced(
            displaced(
                displaced(panned_index, column_step, column_offset),
                row_step,
                row_offset,
            ),
            direction_per_mm,
            -radius,
        );
        let centre_world = volume.voxel_world(panned_index);
        let patient_axes = [right, down, forward].map(|[x, y, z]| {
            let direction = volume.direction;
            (direction.x_axis * x + direction.y_axis * y + direction.z_axis * z).to_array()
        });
        if ![
            [centre_world.x, centre_world.y, centre_world.z],
            patient_axes[0],
            patient_axes[1],
            patient_axes[2],
            first,
            column_step,
            row_step,
            direction_per_mm,
        ]
        .into_iter()
        .flatten()
        .all(f64::is_finite)
        {
            return Err(VolumeRayCameraError::Fit);
        }
        Ok(Self {
            centre_world,
            patient_axes,
            millimetres_per_pixel,
            extent,
            first_voxel: Pt::new(first[0], first[1], first[2]),
            column_step,
            row_step,
            direction_per_mm,
            geometry: RayGeometry {
                dims: volume.dims,
                spacing_mm: volume.spacing.map(f32_from_f64),
                origin_mm: [volume.origin.x, volume.origin.y, volume.origin.z],
                direction: volume.direction.to_cols_array_2d(),
            },
            diameter_mm: diameter,
            light_in_volume: forward.map(|component| -component),
            pan_mm,
        })
    }

    /// The box every ray of this camera lies in, for F-120 brick selection.
    ///
    /// Rays start at device pixel centres, so the hull spans the first to
    /// the last centre: `(width - 1) * mm / 2` along right and
    /// `(height - 1) * mm / 2` along down. Each ray starts one radius of the
    /// enclosing sphere behind the camera plane and travels one diameter, so
    /// the depth half extent is that radius. The centre is `centre_world`,
    /// which the centre ray passes through.
    #[must_use]
    pub fn view_box(&self) -> ViewBox {
        let [width, height] = self.extent;
        let across =
            |pixels: u32| f64::from(pixels.saturating_sub(1)) * self.millimetres_per_pixel * 0.5;
        ViewBox {
            centre: self.centre_world,
            axes: self.patient_axes,
            half_extent_mm: [across(width), across(height), self.diameter_mm * 0.5],
            millimetres_per_pixel: self.millimetres_per_pixel,
        }
    }

    /// Re-express this camera in level `k`'s voxel index space, F-121.
    ///
    /// The level `k` index is F-119's half-voxel map inverted,
    /// `c = (u + 0.5) * dims_k / dims_0 - 0.5`, so the camera's physical
    /// centre, view box, pixel size and ray diameter are unchanged and the
    /// same rays walk the coarse grid. `origin_mm` is the level's voxel-zero
    /// patient centre, which `Volume::level_voxel_to_level0` maps from index
    /// zero. `None` when a dimension is zero or a mapped control is not
    /// finite.
    #[must_use]
    pub fn at_level(&self, dims: [u32; 3], spacing: [f64; 3], origin_mm: [f64; 3]) -> Option<Self> {
        let source = [self.first_voxel.x, self.first_voxel.y, self.first_voxel.z];
        let mut first = [0.0_f64; 3];
        let mut column_step = [0.0_f64; 3];
        let mut row_step = [0.0_f64; 3];
        let mut direction_per_mm = [0.0_f64; 3];
        for axis in 0..3 {
            let full_dim = f64::from(*self.geometry.dims.get(axis)?);
            let level_dim = f64::from(*dims.get(axis)?);
            if full_dim == 0.0 || level_dim == 0.0 {
                return None;
            }
            let ratio = level_dim / full_dim;
            *first.get_mut(axis)? = (source.get(axis).copied()? + 0.5) * ratio - 0.5;
            *column_step.get_mut(axis)? = self.column_step.get(axis).copied()? * ratio;
            *row_step.get_mut(axis)? = self.row_step.get(axis).copied()? * ratio;
            *direction_per_mm.get_mut(axis)? = self.direction_per_mm.get(axis).copied()? * ratio;
        }
        if !first
            .iter()
            .chain(&column_step)
            .chain(&row_step)
            .chain(&direction_per_mm)
            .all(|value| value.is_finite())
            || !spacing
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            || !origin_mm.iter().all(|value| value.is_finite())
        {
            return None;
        }
        let [x, y, z] = first;
        Some(Self {
            centre_world: self.centre_world,
            patient_axes: self.patient_axes,
            millimetres_per_pixel: self.millimetres_per_pixel,
            extent: self.extent,
            first_voxel: Pt::new(x, y, z),
            column_step,
            row_step,
            direction_per_mm,
            geometry: RayGeometry {
                dims,
                spacing_mm: spacing.map(f32_from_f64),
                origin_mm,
                direction: self.geometry.direction,
            },
            diameter_mm: self.diameter_mm,
            light_in_volume: self.light_in_volume,
            pan_mm: self.pan_mm,
        })
    }

    /// Fit an opaque patient-space surface with the same orbit, pan and
    /// zoom as this cell. Its stable bounds determine its own fit and depth.
    ///
    /// # Errors
    /// Returns a named refusal for nonfinite, reversed, or empty mesh bounds
    /// or an unrepresentable clip transform.
    pub fn fit_solid_surface(
        &self,
        min: Pt<World>,
        max: Pt<World>,
    ) -> Result<crate::solid_surface::SolidSurfaceCamera, VolumeRayCameraError> {
        crate::solid_surface::SolidSurfaceCamera::fit(self, self.diameter_mm, self.pan_mm, min, max)
    }

    pub(crate) fn uniform(
        &self,
        geometry: RayGeometry,
        target: [u32; 2],
    ) -> Option<RayCameraUniform> {
        if self.geometry != geometry || self.extent != target || target.contains(&0) {
            return None;
        }
        let visits = geometry.dims.into_iter().try_fold(0u32, u32::checked_add)?;
        let diameter = f32_from_f64(self.diameter_mm);
        let scale = f32_from_f64(self.millimetres_per_pixel);
        let first = [self.first_voxel.x, self.first_voxel.y, self.first_voxel.z];
        let direction = self.direction_per_mm.map(f32_from_f64);
        if !diameter.is_normal() || !scale.is_normal() || !direction.iter().any(|d| d.is_normal()) {
            return None;
        }
        for (((first, column), row), forward) in first
            .into_iter()
            .zip(self.column_step)
            .zip(self.row_step)
            .zip(self.direction_per_mm)
        {
            // Bound the shader's pixel-position expression, including its
            // intermediates when panning and pixel offsets cancel.
            let limit = first.abs()
                + column.abs() * f64::from(target[0] - 1)
                + row.abs() * f64::from(target[1] - 1)
                + forward.abs() * self.diameter_mm;
            if !f32_from_f64(limit).is_finite() {
                return None;
            }
        }
        let packed =
            |[x, y, z]: [f64; 3], w| [f32_from_f64(x), f32_from_f64(y), f32_from_f64(z), w];
        Some(RayCameraUniform {
            first: packed(first, diameter),
            column: packed(self.column_step, 0.0),
            row: packed(self.row_step, 0.0),
            forward: packed(self.direction_per_mm, 0.0),
            light: packed(self.light_in_volume, 0.0),
            extent: [target[0], target[1], visits, 1],
        })
    }
}
