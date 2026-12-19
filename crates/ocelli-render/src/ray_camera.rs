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
    /// The volume's extent projected onto the camera forward axis, in patient
    /// millimetres, from the f64 geometry and the volume's own basis.
    projected_depth_mm: f64,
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
        // The volume's extent projected onto the camera forward axis. `forward`
        // is already in the volume's own basis, so this is the same sum the
        // oblique case needs. It is computed once here from f64 geometry, so
        // `depth_band` never re-projects narrowed spacing.
        let projected_depth_mm =
            dx * forward[0].abs() + dy * forward[1].abs() + dz * forward[2].abs();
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
            projected_depth_mm,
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
            projected_depth_mm: self.projected_depth_mm,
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

    /// The camera-forward depth band for a slider position in `[0, 1]`.
    ///
    /// The band width is one third of the volume's projected depth along the
    /// camera forward axis, in patient millimetres. The projection is taken
    /// in the volume's own orthonormal basis, so an oblique orientation is
    /// measured correctly. The position maps the first and last band that fit
    /// inside that projected interval. The returned pair is the ray parameter
    /// interval from the camera plane, which is the same interval the shader
    /// clips and the worker selects. `None` for a non-finite or out-of-range
    /// position.
    #[must_use]
    pub fn depth_band(&self, depth: f64) -> Option<(f64, f64)> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return None;
        }
        // The dims and spacing are along the volume's own axes, so their
        // projection needs the camera forward in that same basis. That sum is
        // computed once in `fit` from f64 geometry. Re-deriving it here from
        // `patient_axes[2]` would apply the direction rotation twice, and
        // re-deriving it from the narrowed `spacing_mm` would move the result
        // by about 1e-6 and defeat the 1e-9 tolerance.
        let projected = self.projected_depth_mm;
        let band = projected / 3.0;
        let travel = projected - band;
        let offset = (depth - 0.5) * travel;
        let radius = self.diameter_mm * 0.5;
        let near = radius + offset - band * 0.5;
        let far = radius + offset + band * 0.5;
        if near.is_finite() && far.is_finite() && near < far {
            Some((near, far))
        } else {
            None
        }
    }

    /// The view box narrowed and translated to the same depth band.
    ///
    /// The across and down half extents are the camera's, and the forward
    /// half extent is half the band width with the centre shifted along the
    /// forward axis. Brick selection intersects the view hull with this slab,
    /// so the drawn and requested intervals agree.
    #[must_use]
    pub fn depth_view_box(&self, depth: f64) -> Option<ViewBox> {
        let (near, far) = self.depth_band(depth)?;
        let radius = self.diameter_mm * 0.5;
        let centre_offset = (near + far) * 0.5 - radius;
        let forward = self.patient_axes[2];
        let centre = self.centre_world;
        let shifted = [
            centre.x + forward[0] * centre_offset,
            centre.y + forward[1] * centre_offset,
            centre.z + forward[2] * centre_offset,
        ];
        let view = self.view_box();
        Some(ViewBox {
            centre: Pt::<World>::new(shifted[0], shifted[1], shifted[2]),
            axes: view.axes,
            half_extent_mm: [
                view.half_extent_mm[0],
                view.half_extent_mm[1],
                (far - near) * 0.5,
            ],
            millimetres_per_pixel: view.millimetres_per_pixel,
        })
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

/// F-122. The depth band is the volume's extent projected onto the camera
/// forward axis, and that projection must be taken in the volume's own
/// orthonormal basis. DICOM PS3.3 C.7.6.2.1.1 places voxel axes at the
/// direction matrix columns, so an oblique `ImageOrientationPatient` rotates
/// those axes and changes the projection. Projecting the patient-space
/// forward against the axis lengths applies the rotation a second time.
#[cfg(test)]
mod tests {
    use glam::{DMat3, DVec3};
    use ocelli_core::{Pt, World};
    use ocelli_volume::{Level, SlicePresence, Volume, VoxelKind, VoxelStore};

    use super::{VolumeRayCamera, VolumeRayCameraError};

    const DIMS: [u32; 3] = [130, 97, 41];
    /// Real-world anisotropic spacing. `0.8` and `0.7` are not exact in
    /// `f32`, so the camera must project from the f64 geometry rather than
    /// from spacing narrowed to `f32`. The narrowed sum misses by about
    /// `2.2e-7`, which the `1e-9` tolerance must catch.
    const SPACING: [f64; 3] = [0.8, 0.7, 2.5];
    const EXTENT: [u32; 2] = [48, 40];
    const AZIMUTH_DEG: f64 = 35.0;
    const ELEVATION_DEG: f64 = 20.0;
    const PAN_MM: [f64; 2] = [3.5, -7.25];
    const ZOOM: f64 = 2.5;
    /// The camera geometry tolerance `tests/ray_selection.rs` already uses.
    const TOLERANCE: f64 = 1e-9;

    fn volume(direction: DMat3) -> Volume {
        Volume {
            dims: DIMS,
            spacing: SPACING,
            origin: Pt::<World>::new(-12.0, 30.5, 7.25),
            direction,
            voxel: VoxelKind::U16,
            data: VoxelStore::new(DIMS, VoxelKind::U16),
            levels: vec![Level {
                dims: DIMS,
                spacing: SPACING,
                offset: 0,
            }],
            present: SlicePresence::new(DIMS[2]),
            order: Vec::new(),
        }
    }

    /// The camera's forward unit vector in the volume's own basis, from the
    /// orbit angles alone. The volume basis is right, down and forward, so
    /// the components are those of the camera axes, not the patient axes.
    fn forward_in_volume() -> DVec3 {
        let (sin_a, cos_a) = AZIMUTH_DEG.to_radians().sin_cos();
        let (sin_e, cos_e) = ELEVATION_DEG.to_radians().sin_cos();
        DVec3::new(sin_a * cos_e, sin_e, cos_a * cos_e)
    }

    /// The volume's extent projected onto the patient-space camera forward
    /// axis. Each voxel-axis extent `dims_i * spacing_i` is projected onto
    /// that axis's patient direction, which is the direction matrix column.
    fn projected_depth(direction: DMat3) -> f64 {
        let [nx, ny, nz] = DIMS.map(f64::from);
        let [sx, sy, sz] = SPACING;
        let forward_patient = direction * forward_in_volume();
        let [ax, ay, az] = [direction.col(0), direction.col(1), direction.col(2)];
        nx * sx * forward_patient.dot(ax).abs()
            + ny * sy * forward_patient.dot(ay).abs()
            + nz * sz * forward_patient.dot(az).abs()
    }

    /// The radius of the sphere around the voxel box.
    fn radius() -> f64 {
        let [nx, ny, nz] = DIMS.map(f64::from);
        let [sx, sy, sz] = SPACING;
        let diameter = ((nx * sx).powi(2) + (ny * sy).powi(2) + (nz * sz).powi(2)).sqrt();
        diameter * 0.5
    }

    /// The band from the LLD: one third of the projected depth, with the
    /// position mapping the first and last band that fit inside the
    /// projected interval around the volume centre.
    fn expected_band(depth: f64, projected: f64) -> (f64, f64) {
        let band = projected / 3.0;
        let travel = projected - band;
        let offset = (depth - 0.5) * travel;
        (
            radius() + offset - band * 0.5,
            radius() + offset + band * 0.5,
        )
    }

    fn assert_band(
        camera: &VolumeRayCamera,
        projected: f64,
        depth: f64,
    ) -> Result<(), VolumeRayCameraError> {
        let (near, far) = camera.depth_band(depth).ok_or(VolumeRayCameraError::Fit)?;
        let (want_near, want_far) = expected_band(depth, projected);
        assert!(
            (near - want_near).abs() < TOLERANCE,
            "near {near} against {want_near} at {depth}"
        );
        assert!(
            (far - want_far).abs() < TOLERANCE,
            "far {far} against {want_far} at {depth}"
        );
        assert!(
            (far - near - projected / 3.0).abs() < TOLERANCE,
            "slab width {} against {} at {depth}",
            far - near,
            projected / 3.0
        );
        let view = camera
            .depth_view_box(depth)
            .ok_or(VolumeRayCameraError::Fit)?;
        assert!(
            (view.half_extent_mm[2] * 2.0 - (far - near)).abs() < TOLERANCE,
            "view slab {} against {} at {depth}",
            view.half_extent_mm[2] * 2.0,
            far - near
        );
        Ok(())
    }

    /// A 25 degree tilt about patient x followed by a 40 degree in-plane
    /// rotation. The columns stay orthonormal and the slice normal is their
    /// cross product, so this is a valid oblique orientation.
    fn oblique() -> DMat3 {
        DMat3::from_rotation_z(40.0_f64.to_radians())
            * DMat3::from_rotation_x(25.0_f64.to_radians())
    }

    /// The shared fixture: one extent, orbit, pan and zoom, so only the
    /// direction differs between the two orientations.
    fn camera_for(direction: DMat3) -> Result<VolumeRayCamera, VolumeRayCameraError> {
        VolumeRayCamera::fit(
            &volume(direction),
            EXTENT,
            AZIMUTH_DEG,
            ELEVATION_DEG,
            PAN_MM,
            ZOOM,
        )
    }

    /// The axis-aligned sum the defect produced: the camera's reported patient
    /// forward paired with the voxel axis lengths. For an axial volume this
    /// equals `projected_depth`, and for an oblique volume it applies the
    /// direction rotation a second time.
    fn axis_aligned(camera: &VolumeRayCamera) -> f64 {
        let [_, _, patient_forward] = camera.patient_axes;
        let [nx, ny, nz] = DIMS.map(f64::from);
        let [sx, sy, sz] = SPACING;
        let [px, py, pz] = patient_forward;
        nx * sx * px.abs() + ny * sy * py.abs() + nz * sz * pz.abs()
    }

    /// Assert the whole F-122 contract for one orientation. `oblique` selects
    /// whether the patient dot-product expectation must differ from the
    /// projection, which is what makes the fixture catch the double rotation.
    fn assert_orientation(direction: DMat3, oblique: bool) -> Result<(), VolumeRayCameraError> {
        let camera = camera_for(direction)?;
        let projected = projected_depth(direction);
        for depth in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_band(&camera, projected, depth)?;
        }
        // The first and last bands sit on the projected interval's faces.
        let (near_first, _) = camera.depth_band(0.0).ok_or(VolumeRayCameraError::Fit)?;
        let (_, far_last) = camera.depth_band(1.0).ok_or(VolumeRayCameraError::Fit)?;
        assert!(
            (near_first - (radius() - projected * 0.5)).abs() < TOLERANCE,
            "first near {near_first} against {}",
            radius() - projected * 0.5
        );
        assert!(
            (far_last - (radius() + projected * 0.5)).abs() < TOLERANCE,
            "last far {far_last} against {}",
            radius() + projected * 0.5
        );
        let aligned = axis_aligned(&camera);
        if oblique {
            assert!(
                (aligned - projected).abs() > 1.0,
                "oblique fixture must discriminate: {aligned} against {projected}"
            );
        } else {
            assert!(
                (aligned - projected).abs() < TOLERANCE,
                "axial patient forward {aligned} against {projected}"
            );
        }
        Ok(())
    }

    #[test]
    fn oblique_depth_band_projects_the_volume_extent() -> Result<(), VolumeRayCameraError> {
        assert_orientation(oblique(), true)
    }

    /// The same dims, spacing, orbit and pan with no orientation rotation.
    /// Here the patient forward is the volume forward, so the corrected
    /// projection is the axis-aligned sum the old implementation computed.
    /// The fix must not move this case.
    #[test]
    fn axial_depth_band_keeps_the_axis_aligned_extent() -> Result<(), VolumeRayCameraError> {
        assert_orientation(DMat3::IDENTITY, false)
    }
}
