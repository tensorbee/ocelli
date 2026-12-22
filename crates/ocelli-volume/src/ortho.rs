//! Planes through a constructed volume.
//!
//! PS3.3 C.7.6.2.1.1 gives the patient point. Axial, sagittal and coronal name
//! this volume's axes. An oblique plane uses the same equation with the
//! caller's cosines and the same level-0 sampler. A sagittal line steps on
//! the column cosine and the normal.

use alloc::vec::Vec;

use glam::{DMat3, DQuat, DVec3};
use ocelli_core::{Pt, World};

use crate::sync::{HeldPlane, PlaneLocation, round_half_up_nonneg};
use crate::{Volume, VolumeError, VoxelKind};

/// One arbitrary patient plane. PS3.3 C.7.6.2.1.1.
///
/// Pixel `(c, r)` is `origin + c * column_mm * row + r * row_mm * column`.
/// `column_mm` multiplies the row cosine. `row_mm` multiplies the column
/// cosine. The cosines are not renormalised. `origin` is the centre of pixel
/// `(0, 0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObliquePlane {
    /// Centre of output pixel `(0, 0)`, in patient millimetres.
    pub origin: Pt<World>,
    /// Row direction cosine. Multiplied by `column_mm`.
    pub row: DVec3,
    /// Column direction cosine. Multiplied by `row_mm`.
    pub column: DVec3,
    /// Output columns.
    pub columns: u32,
    /// Output rows.
    pub rows: u32,
    /// Millimetres between output columns. Multiplies `row`.
    pub column_mm: f64,
    /// Millimetres between output rows. Multiplies `column`.
    pub row_mm: f64,
}

/// Which volume axis a plane holds still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrthoPlane {
    /// Constant slice index. Steps along both in-plane cosines.
    Axial {
        /// Slice index `k`.
        slice: f64,
    },
    /// Constant column index. Steps along the column cosine and the normal.
    Sagittal {
        /// Column index `i`.
        column: f64,
    },
    /// Constant row index. Steps along the row cosine and the normal.
    Coronal {
        /// Row index `j`.
        row: f64,
    },
}

/// One resliced sample. Absence is not a stored zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaneSample {
    /// A container value, little-endian, with no second Bits Stored mask.
    Present(f32),
    /// A corner with non-zero weight sits on a slice that has not landed.
    Absent,
}

/// One orthographic plane. Samples are x-fastest.
#[derive(Clone, Debug, PartialEq)]
pub struct OrthoImage {
    /// Output columns.
    pub width: u32,
    /// Output rows.
    pub height: u32,
    /// Millimetres between output columns.
    pub column_mm: f64,
    /// Millimetres between output rows.
    pub row_mm: f64,
    /// One sample per pixel, x-fastest.
    pub samples: Vec<PlaneSample>,
}

impl Volume {
    /// Patient point of a continuous voxel index.
    ///
    /// `index` is `(i, j, k)` on this volume's axes. The origin is the centre
    /// of voxel `(0, 0, 0)`.
    pub fn voxel_world(&self, index: [f64; 3]) -> Pt<World> {
        let mut point = DVec3::new(self.origin.x, self.origin.y, self.origin.z);
        point += self.direction.col(0) * (self.spacing[0] * index[0]);
        point += self.direction.col(1) * (self.spacing[1] * index[1]);
        point += self.direction.col(2) * (self.spacing[2] * index[2]);
        Pt::<World>::new(point.x, point.y, point.z)
    }

    /// Level-0 sample at a patient point.
    ///
    /// The index is the inverse of [`Self::voxel_world`]. `spacing[0]` divides
    /// the row cosine and `spacing[1]` divides the column cosine. An index
    /// that is not finite, or a corner that has not landed, is
    /// [`PlaneSample::Absent`]. It is not stored zero.
    pub fn sample_world(&self, point: Pt<World>) -> PlaneSample {
        let delta = DVec3::new(
            point.x - self.origin.x,
            point.y - self.origin.y,
            point.z - self.origin.z,
        );
        let [i, j, k] = oblique_index(self, delta);
        self.sample_at(i, j, k)
    }

    /// Reslice one orthographic plane from level 0.
    ///
    /// # Errors
    ///
    /// [`VolumeError::PlaneOutOfRange`] when the fixed index is outside
    /// `[0, dim - 1]` or is not finite. Nothing is allocated in that case.
    pub fn reslice(&self, plane: OrthoPlane) -> Result<OrthoImage, VolumeError> {
        let (width, height, column_mm, row_mm) = match plane {
            OrthoPlane::Axial { slice } => {
                self.in_range(slice, self.dims[2], 2)?;
                (self.dims[0], self.dims[1], self.spacing[0], self.spacing[1])
            }
            OrthoPlane::Sagittal { column } => {
                self.in_range(column, self.dims[0], 0)?;
                (self.dims[1], self.dims[2], self.spacing[1], self.spacing[2])
            }
            OrthoPlane::Coronal { row } => {
                self.in_range(row, self.dims[1], 1)?;
                (self.dims[0], self.dims[2], self.spacing[0], self.spacing[2])
            }
        };
        let mut samples = Vec::new();
        let mut row = 0_u32;
        while row < height {
            let mut column = 0_u32;
            while column < width {
                let (x, y, z) = voxel_of(plane, column, row);
                samples.push(self.sample_at(x, y, z));
                column = column.saturating_add(1);
            }
            row = row.saturating_add(1);
        }
        Ok(OrthoImage {
            width,
            height,
            column_mm,
            row_mm,
            samples,
        })
    }

    /// Reslice one arbitrary patient plane from level 0.
    ///
    /// Every pixel is one level-0 sample. Validation runs before the sample
    /// buffer exists.
    ///
    /// # Errors
    ///
    /// [`VolumeError::ObliquePlane`] when a plane field or this volume's
    /// spacing, direction or dimensions cannot be sampled. Nothing is
    /// allocated in that case.
    pub fn reslice_oblique(&self, plane: ObliquePlane) -> Result<OrthoImage, VolumeError> {
        self.fill_oblique(plane, false)
    }

    /// Nearest patient plane. The index is rounded, then `Self::sample_at` reads that voxel.
    ///
    /// Half away from zero on a positive index. A negative index at or below
    /// `-0.5` is absent. This is the `NEAREST` sample the volume viewport asks
    /// for. It is not a second reconstruction.
    pub fn reslice_nearest(&self, plane: ObliquePlane) -> Result<OrthoImage, VolumeError> {
        self.fill_oblique(plane, true)
    }

    fn fill_oblique(&self, plane: ObliquePlane, nearest: bool) -> Result<OrthoImage, VolumeError> {
        let Some(count) = oblique_pixel_count(self, &plane) else {
            return Err(VolumeError::ObliquePlane);
        };
        let mut samples = Vec::with_capacity(count);
        let mut row = 0_u32;
        while row < plane.rows {
            let mut column = 0_u32;
            while column < plane.columns {
                let [i, j, k] = self.oblique_voxel(&plane, column, row);
                let sample = if nearest {
                    self.sample_nearest(i, j, k)
                } else {
                    self.sample_at(i, j, k)
                };
                samples.push(sample);
                column = column.saturating_add(1);
            }
            row = row.saturating_add(1);
        }
        Ok(OrthoImage {
            width: plane.columns,
            height: plane.rows,
            column_mm: plane.column_mm,
            row_mm: plane.row_mm,
            samples,
        })
    }

    fn sample_nearest(&self, i: f64, j: f64, k: f64) -> PlaneSample {
        let Some(i) = voxel_nearest(i) else {
            return PlaneSample::Absent;
        };
        let Some(j) = voxel_nearest(j) else {
            return PlaneSample::Absent;
        };
        let Some(k) = voxel_nearest(k) else {
            return PlaneSample::Absent;
        };
        self.sample_at(i, j, k)
    }

    pub(crate) fn in_range(&self, index: f64, dim: u32, axis: u8) -> Result<(), VolumeError> {
        let inside = dim > 0 && index.is_finite() && index >= 0.0 && index <= f64_from_u32(dim - 1);
        if inside {
            Ok(())
        } else {
            Err(VolumeError::PlaneOutOfRange { axis, index })
        }
    }

    /// Read one level-0 trilinear sample at a continuous voxel index.
    /// A missing corner affects the result only if it has nonzero weight.
    pub fn sample_at(&self, x: f64, y: f64, z: f64) -> PlaneSample {
        let Some(x0) = u32_from_nonneg_floor(x) else {
            return PlaneSample::Absent;
        };
        let Some(y0) = u32_from_nonneg_floor(y) else {
            return PlaneSample::Absent;
        };
        let Some(z0) = u32_from_nonneg_floor(z) else {
            return PlaneSample::Absent;
        };
        let fx = x - f64_from_u32(x0);
        let fy = y - f64_from_u32(y0);
        let fz = z - f64_from_u32(z0);
        let mut acc = 0.0_f64;
        let mut saw = false;
        for (dx, wx) in [(0_u32, 1.0 - fx), (1_u32, fx)] {
            if is_zero(wx) {
                continue;
            }
            for (dy, wy) in [(0_u32, 1.0 - fy), (1_u32, fy)] {
                if is_zero(wy) {
                    continue;
                }
                for (dz, wz) in [(0_u32, 1.0 - fz), (1_u32, fz)] {
                    if is_zero(wz) {
                        continue;
                    }
                    let weight = wx * wy * wz;
                    if is_zero(weight) {
                        continue;
                    }
                    let ix = x0.saturating_add(dx);
                    let iy = y0.saturating_add(dy);
                    let iz = z0.saturating_add(dz);
                    if !self.present.test(iz) {
                        return PlaneSample::Absent;
                    }
                    let Some(value) = self.container_at(ix, iy, iz) else {
                        return PlaneSample::Absent;
                    };
                    acc += weight * f64::from(value);
                    saw = true;
                }
            }
        }
        if !saw {
            return PlaneSample::Absent;
        }
        PlaneSample::Present(narrow_f32(acc))
    }

    fn container_at(&self, x: u32, y: u32, z: u32) -> Option<f32> {
        if x >= self.dims[0] || y >= self.dims[1] || z >= self.dims[2] {
            return None;
        }
        let bytes = self.data.slice(z)?;
        let width = self.voxel.bytes_per_voxel();
        let columns = usize::try_from(self.dims[0]).ok()?;
        let offset = usize::try_from(y)
            .ok()?
            .checked_mul(columns)?
            .checked_add(usize::try_from(x).ok()?)?
            .checked_mul(width)?;
        let chunk = bytes.get(offset..offset.checked_add(width)?)?;
        decode_one(chunk, self.voxel)
    }
}

/// Which plane a viewer names.
///
/// `Acquired` is the volume's own slice plane. `Axial`, `Sagittal` and
/// `Coronal` name patient axes, with the view up and view right of
/// cornerstone3D 5.8.2's `MPR_CAMERA_VALUES` (`mprCameraValues.js`), so
/// superior is at the top of a sagittal or coronal plane and a coronally
/// acquired series shows its axial plane correctly under `Axial`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneName {
    /// The volume's own slice plane.
    Acquired,
    /// Patient axial.
    Axial,
    /// Patient sagittal.
    Sagittal,
    /// Patient coronal.
    Coronal,
}

/// One named plane: the resliced image plus the geometry the plane equation
/// needs. Pixel `(c, r)` sits at
/// `origin + c * image.column_mm * row + r * image.row_mm * column`, the
/// same equation [`ObliquePlane`] states. `row` and `column` are the volume
/// axes the pixels were sampled along, signed by the display flips, so the
/// equation names the sampled patient point on an obliquely acquired volume
/// too and not only on an axis-aligned one.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedPlane {
    /// The resliced plane: width, height, the two millimetre steps and one
    /// sample per pixel, x-fastest.
    pub image: OrthoImage,
    /// Patient point of output pixel `(0, 0)`, in millimetres.
    pub origin: Pt<World>,
    /// The volume axis the display row steps along, signed so that stepping
    /// one output column moves this way in patient space.
    pub row: DVec3,
    /// The volume axis the display column steps along, signed so that
    /// stepping one output row moves this way in patient space.
    pub column: DVec3,
}

/// The MPR camera values of cornerstone3D 5.8.2, `mprCameraValues.js`. The
/// view up is screen up, so superior is at the top of a sagittal or coronal
/// plane.
const AXIAL_VIEW_UP: DVec3 = DVec3::new(0.0, -1.0, 0.0);
const AXIAL_VIEW_RIGHT: DVec3 = DVec3::new(1.0, 0.0, 0.0);
const SAGITTAL_VIEW_UP: DVec3 = DVec3::new(0.0, 0.0, 1.0);
const SAGITTAL_VIEW_RIGHT: DVec3 = DVec3::new(0.0, 1.0, 0.0);
const CORONAL_VIEW_UP: DVec3 = DVec3::new(0.0, 0.0, 1.0);
const CORONAL_VIEW_RIGHT: DVec3 = DVec3::new(1.0, 0.0, 0.0);

/// The volume axis a named plane holds still. The patient axis a name fixes
/// is the camera normal, view right crossed with view up. `Acquired` keeps
/// the volume's own slice axis. [`named_plane`] and [`named_hold`] both
/// resolve through this one helper, so the axis a named cell holds and the
/// axis it follows cannot disagree.
fn still_axis(volume: &Volume, name: PlaneName) -> usize {
    match name {
        PlaneName::Acquired => 2_usize,
        PlaneName::Axial => nearest_axis(volume, AXIAL_VIEW_RIGHT.cross(AXIAL_VIEW_UP), None),
        PlaneName::Sagittal => {
            nearest_axis(volume, SAGITTAL_VIEW_RIGHT.cross(SAGITTAL_VIEW_UP), None)
        }
        PlaneName::Coronal => nearest_axis(volume, CORONAL_VIEW_RIGHT.cross(CORONAL_VIEW_UP), None),
    }
}

/// Resolve one named plane of `volume`, DICOM PS3.3 C.7.6.2.1-1 with the
/// display axes of `MPR_CAMERA_VALUES`.
///
/// `Acquired` is the volume's own slice plane, served by [`Volume::reslice`]
/// with `OrthoPlane::Axial`. Axial, sagittal and coronal name patient axes:
/// the still axis is the volume axis whose unit direction is nearest the
/// name's patient axis, held at `index` along that axis, so an obliquely
/// acquired volume shows its nearest volume plane. The display row runs
/// along the volume axis nearest the name's view right and the display
/// column along the volume axis nearest the negated view up, reversed where
/// the volume axis opposes the display direction. `NamedPlane`'s `row` and
/// `column` are those volume axes signed by the reversals, so the plane
/// equation names the patient point each pixel was sampled from, not the
/// camera vector itself. The output index of each display axis is the exact
/// index along that volume axis, so no index is recomputed in floating point
/// and a complete volume has no `Absent` sample on any named plane.
///
/// # Errors
///
/// [`VolumeError::PlaneOutOfRange`] when `index` is outside `[0, dim - 1]`
/// on the resolved still axis, or the volume has no slice there, or a
/// flipped display axis has no extent, which `named_origin_index` refuses
/// the same way before it subtracts 1 from the extent. `index` is
/// an integral slice count, so a fractional or non-finite index is not
/// representable and the image and the origin cannot disagree about the
/// value they step to.
pub fn named_plane(
    volume: &Volume,
    name: PlaneName,
    index: u32,
) -> Result<NamedPlane, VolumeError> {
    named_plane_at(volume, name, f64_from_u32(index))
}

/// Acquire a plane at a spatial index along the volume's slice axis.
/// A fractional index interpolates adjacent slices. A missing slice with
/// nonzero weight leaves the sample absent.
///
/// # Errors
///
/// [`VolumeError::PlaneOutOfRange`] when `index` is non-finite or outside
/// the volume's slice axis.
pub fn acquired_plane_at(volume: &Volume, index: f64) -> Result<NamedPlane, VolumeError> {
    named_plane_at(volume, PlaneName::Acquired, index)
}

fn named_plane_at(volume: &Volume, name: PlaneName, index: f64) -> Result<NamedPlane, VolumeError> {
    let grid = named_grid(volume, name, index)?;
    let geometry = grid.geometry;
    let mut samples = Vec::new();
    for row in 0..geometry.rows {
        for column in 0..geometry.columns {
            let [i, j, k] = grid.index_at(column, row);
            samples.push(volume.sample_at(i, j, k));
        }
    }
    Ok(NamedPlane {
        image: OrthoImage {
            width: geometry.columns,
            height: geometry.rows,
            column_mm: geometry.column_mm,
            row_mm: geometry.row_mm,
            samples,
        },
        origin: geometry.origin,
        row: geometry.row,
        column: geometry.column,
    })
}

/// Patient geometry and its affine map into the level-0 voxel lattice.
#[derive(Clone, Copy, Debug)]
pub struct ResliceGrid {
    /// Output pixel centres and spacing in patient coordinates.
    pub geometry: ObliquePlane,
    /// Continuous index at the first pixel centre.
    pub first: [f64; 3],
    /// Index step for one output column.
    pub across: [f64; 3],
    /// Index step for one output row.
    pub down: [f64; 3],
}

impl ResliceGrid {
    /// Resolve the index of an output pixel in an axis-aligned grid.
    pub fn index_at(&self, column: u32, row: u32) -> [f64; 3] {
        (DVec3::from_array(self.first)
            + f64::from(column) * DVec3::from_array(self.across)
            + f64::from(row) * DVec3::from_array(self.down))
        .to_array()
    }
}

/// Resolve the named-plane geometry without reading any samples.
///
/// # Errors
///
/// Returns the same fixed-axis or extent refusal as [`named_plane`].
pub fn named_grid(
    volume: &Volume,
    name: PlaneName,
    index: f64,
) -> Result<ResliceGrid, VolumeError> {
    let axes = named_axes(volume, name);
    named_index_in_range_at(volume, axes.still, index)?;
    let first = named_origin_index(&axes, index)?;
    let geometry = ObliquePlane {
        origin: volume.voxel_world(first),
        row: axes.row_direction,
        column: axes.column_direction,
        columns: axes.width,
        rows: axes.height,
        column_mm: axes.column_mm,
        row_mm: axes.row_mm,
    };
    let mut across = [0.0; 3];
    let mut down = [0.0; 3];
    *across
        .get_mut(axes.row_axis)
        .ok_or(VolumeError::ObliquePlane)? = if axes.flip_along_row { -1.0 } else { 1.0 };
    *down
        .get_mut(axes.column_axis)
        .ok_or(VolumeError::ObliquePlane)? = if axes.flip_along_column { -1.0 } else { 1.0 };
    Ok(ResliceGrid {
        geometry,
        first,
        across,
        down,
    })
}

impl Volume {
    /// Resolve an arbitrary plane into the level-0 index basis without
    /// resampling it.
    ///
    /// # Errors
    ///
    /// Returns [`VolumeError::ObliquePlane`] for an unusable plane or volume.
    pub fn oblique_grid(&self, geometry: ObliquePlane) -> Result<ResliceGrid, VolumeError> {
        oblique_pixel_count(self, &geometry).ok_or(VolumeError::ObliquePlane)?;
        let origin = DVec3::new(self.origin.x, self.origin.y, self.origin.z);
        Ok(ResliceGrid {
            geometry,
            first: oblique_index(self, patient_point(&geometry, 0, 0) - origin),
            across: oblique_index(self, geometry.row * geometry.column_mm),
            down: oblique_index(self, geometry.column * geometry.row_mm),
        })
    }

    /// Continuous voxel index with the same patient-space operations as the
    /// CPU reslice. Used to classify output edges before narrowing the grid.
    pub fn oblique_voxel(&self, geometry: &ObliquePlane, column: u32, row: u32) -> [f64; 3] {
        let origin = DVec3::new(self.origin.x, self.origin.y, self.origin.z);
        oblique_index(self, patient_point(geometry, column, row) - origin)
    }
}

/// The resolved axes of one named plane, the resolution `named_plane`
/// states in its contract, shared with the slab frame constructors of
/// `slab.rs` so the axis choice exists once.
pub(crate) struct NamedAxes {
    /// The volume axis the plane holds still.
    pub(crate) still: usize,
    /// The volume axis the display row steps along.
    pub(crate) row_axis: usize,
    /// The volume axis the display column steps along.
    pub(crate) column_axis: usize,
    /// Output columns.
    pub(crate) width: u32,
    /// Output rows.
    pub(crate) height: u32,
    /// Millimetres between output columns.
    pub(crate) column_mm: f64,
    /// Millimetres between output rows.
    pub(crate) row_mm: f64,
    /// The display row runs against the volume axis.
    pub(crate) flip_along_row: bool,
    /// The display column runs against the volume axis.
    pub(crate) flip_along_column: bool,
    /// The volume axis the display row steps along, signed so that stepping
    /// one output column moves this way in patient space.
    pub(crate) row_direction: DVec3,
    /// The volume axis the display column steps along, signed so that
    /// stepping one output row moves this way in patient space.
    pub(crate) column_direction: DVec3,
}

/// Resolve the axes of one named plane of `volume`, the display axes of
/// `MPR_CAMERA_VALUES` signed onto the volume's own axes. The same
/// resolution `named_plane` has always done, in one place.
pub(crate) fn named_axes(volume: &Volume, name: PlaneName) -> NamedAxes {
    let (view_up, view_right) = match name {
        PlaneName::Acquired => (-volume.direction.col(1), volume.direction.col(0)),
        PlaneName::Axial => (AXIAL_VIEW_UP, AXIAL_VIEW_RIGHT),
        PlaneName::Sagittal => (SAGITTAL_VIEW_UP, SAGITTAL_VIEW_RIGHT),
        PlaneName::Coronal => (CORONAL_VIEW_UP, CORONAL_VIEW_RIGHT),
    };
    let still = still_axis(volume, name);
    let row_axis = nearest_axis(volume, view_right, Some(still));
    let column_axis = (0_usize..3)
        .find(|axis| *axis != still && *axis != row_axis)
        .unwrap_or(0);
    let width = volume.dims.get(row_axis).copied().unwrap_or(0);
    let height = volume.dims.get(column_axis).copied().unwrap_or(0);
    let column_mm = volume.spacing.get(row_axis).copied().unwrap_or(0.0);
    let row_mm = volume.spacing.get(column_axis).copied().unwrap_or(0.0);
    // Reversed where the volume axis opposes the display direction.
    let flip_along_row = volume.direction.col(row_axis).dot(view_right) < 0.0;
    let flip_along_column = volume.direction.col(column_axis).dot(-view_up) < 0.0;
    // The plane equation needs the volume axes the pixels were sampled
    // along, signed by the flips, and not the camera vectors. On an
    // axis-aligned volume the two agree exactly. On an obliquely acquired
    // volume only the volume axes name the patient point a pixel shows.
    let row_direction = volume.direction.col(row_axis) * (if flip_along_row { -1.0 } else { 1.0 });
    let column_direction =
        volume.direction.col(column_axis) * (if flip_along_column { -1.0 } else { 1.0 });
    NamedAxes {
        still,
        row_axis,
        column_axis,
        width,
        height,
        column_mm,
        row_mm,
        flip_along_row,
        flip_along_column,
        row_direction,
        column_direction,
    }
}

/// The integral index of output pixel `(0, 0)` of a named plane: the still
/// index, and at each display axis the far end the flip puts pixel `(0, 0)`
/// at.
///
/// # Errors
///
/// [`VolumeError::PlaneOutOfRange`] when a flipped display axis has no
/// extent. The far end the flip names does not exist, and every index on an
/// axis of extent 0 is outside the empty range `[0, dim - 1]`, the refusal
/// [`Volume::in_range`] gives. Refused before `width - 1` or `height - 1`
/// is evaluated, so neither subtraction can underflow.
pub(crate) fn named_origin_index(axes: &NamedAxes, index: f64) -> Result<[f64; 3], VolumeError> {
    if axes.flip_along_row && axes.width == 0 {
        return Err(VolumeError::PlaneOutOfRange {
            axis: plane_axis_byte(axes.row_axis),
            index: 0.0,
        });
    }
    if axes.flip_along_column && axes.height == 0 {
        return Err(VolumeError::PlaneOutOfRange {
            axis: plane_axis_byte(axes.column_axis),
            index: 0.0,
        });
    }
    let mut origin_index = [0.0_f64; 3];
    for axis in 0_usize..3 {
        let value = if axis == axes.still {
            index
        } else if axis == axes.row_axis {
            f64::from(if axes.flip_along_row {
                axes.width - 1
            } else {
                0
            })
        } else {
            f64::from(if axes.flip_along_column {
                axes.height - 1
            } else {
                0
            })
        };
        if let Some(slot) = origin_index.get_mut(axis) {
            *slot = value;
        }
    }
    Ok(origin_index)
}

/// The `u8` axis a [`VolumeError::PlaneOutOfRange`] names. `nearest_axis`
/// resolves every plane axis inside `0..3`, so the fallthrough is the slice
/// axis.
fn plane_axis_byte(axis: usize) -> u8 {
    match axis {
        0 => 0_u8,
        1 => 1,
        _ => 2,
    }
}

/// The still-axis range check `named_plane` reaches through `reslice`,
/// shared by the slab frame constructors so the refusal stays the same.
pub(crate) fn named_index_in_range(
    volume: &Volume,
    still: usize,
    index: u32,
) -> Result<(), VolumeError> {
    named_index_in_range_at(volume, still, f64_from_u32(index))
}

fn named_index_in_range_at(volume: &Volume, still: usize, value: f64) -> Result<(), VolumeError> {
    match still {
        0 => volume.in_range(value, volume.dims[0], 0),
        1 => volume.in_range(value, volume.dims[1], 1),
        _ => volume.in_range(value, volume.dims[2], 2),
    }
}

/// The continuous voxel index of a patient delta from the volume origin,
/// the map `fill_oblique` and [`Volume::sample_world`] apply: axis `i` is
/// the direction cosine dot the delta over the spacing.
pub(crate) fn oblique_index(volume: &Volume, delta: DVec3) -> [f64; 3] {
    [
        volume.direction.col(0).dot(delta) / volume.spacing[0],
        volume.direction.col(1).dot(delta) / volume.spacing[1],
        volume.direction.col(2).dot(delta) / volume.spacing[2],
    ]
}

/// The volume axis whose unit direction is nearest `direction`, skipping one
/// axis. Ties keep the lowest axis.
fn nearest_axis(volume: &Volume, direction: DVec3, skip: Option<usize>) -> usize {
    let mut best = 0_usize;
    let mut best_dot = -1.0_f64;
    for axis in 0_usize..3 {
        if Some(axis) == skip {
            continue;
        }
        let dot = volume.direction.col(axis).dot(direction).abs();
        if dot > best_dot {
            best_dot = dot;
            best = axis;
        }
    }
    best
}

/// Build one user oblique plane over `volume`, from two angles in degrees.
///
/// The base plane names the rotation frame, the cell's current named plane,
/// axial by default. The first rotation turns the base plane's view up about
/// the base plane's horizontal axis, the view right, by `horizontal_degrees`,
/// right-handed. The second turns the display row, the view right, about
/// that rotated view up by `vertical_degrees`. The display column direction
/// is the negated rotated view up, because the vertical axis is view up,
/// screen up. The centre is the volume centre whatever the base plane, and
/// the rotation stays centred there: stepping an oblique plane is not part
/// of this story. The output spacing is the smallest of the volume's three
/// spacings. The extent is the projection of the volume's bounding box
/// corners on the two display directions, and the sample count along each
/// display axis is that extent over the output spacing plus one, rounded up
/// to an odd count, so the grid keeps the projected bounding box and its
/// centre pixel is the volume centre. Samples outside the volume are
/// `PlaneSample::Absent`.
///
/// # Errors
///
/// [`VolumeError::ObliquePlane`] when an angle is not finite, or the
/// volume's dimensions or spacings cannot be sampled.
pub fn oblique_plane(
    volume: &Volume,
    base: PlaneName,
    horizontal_degrees: f64,
    vertical_degrees: f64,
) -> Result<ObliquePlane, VolumeError> {
    if !horizontal_degrees.is_finite() || !vertical_degrees.is_finite() {
        return Err(VolumeError::ObliquePlane);
    }
    if volume.dims.contains(&0)
        || !positive_finite(volume.spacing[0])
        || !positive_finite(volume.spacing[1])
        || !positive_finite(volume.spacing[2])
    {
        return Err(VolumeError::ObliquePlane);
    }
    let (view_up, view_right) = match base {
        PlaneName::Acquired => (-volume.direction.col(1), volume.direction.col(0)),
        PlaneName::Axial => (AXIAL_VIEW_UP, AXIAL_VIEW_RIGHT),
        PlaneName::Sagittal => (SAGITTAL_VIEW_UP, SAGITTAL_VIEW_RIGHT),
        PlaneName::Coronal => (CORONAL_VIEW_UP, CORONAL_VIEW_RIGHT),
    };
    let rotated_up = rotate_about(view_right, view_up, radians(horizontal_degrees));
    let display_row = rotate_about(rotated_up, view_right, radians(vertical_degrees));
    let display_column = -rotated_up;
    let centre = volume.voxel_world([
        f64::from(volume.dims[0] - 1) / 2.0,
        f64::from(volume.dims[1] - 1) / 2.0,
        f64::from(volume.dims[2] - 1) / 2.0,
    ]);
    let centre = DVec3::new(centre.x, centre.y, centre.z);
    let ends = [
        [0_u32, volume.dims[0] - 1],
        [0, volume.dims[1] - 1],
        [0, volume.dims[2] - 1],
    ];
    let mut half_row = 0.0_f64;
    let mut half_column = 0.0_f64;
    for i in ends[0] {
        for j in ends[1] {
            for k in ends[2] {
                let corner = volume.voxel_world([f64::from(i), f64::from(j), f64::from(k)]);
                let delta = DVec3::new(corner.x, corner.y, corner.z) - centre;
                half_row = half_row.max(delta.dot(display_row).abs());
                half_column = half_column.max(delta.dot(display_column).abs());
            }
        }
    }
    let spacing = volume.spacing[0]
        .min(volume.spacing[1])
        .min(volume.spacing[2]);
    let columns = odd_sample_count(half_row * 2.0, spacing)?;
    let rows = odd_sample_count(half_column * 2.0, spacing)?;
    // The grid is symmetric about the centre, so the centre pixel is the
    // volume centre whatever the rounded-up counts are.
    let half_extent_row = f64_from_u32(columns - 1) * spacing / 2.0;
    let half_extent_column = f64_from_u32(rows - 1) * spacing / 2.0;
    let origin = centre - display_row * half_extent_row - display_column * half_extent_column;
    Ok(ObliquePlane {
        origin: Pt::<World>::new(origin.x, origin.y, origin.z),
        row: display_row,
        column: display_column,
        columns,
        rows,
        column_mm: spacing,
        row_mm: spacing,
    })
}

/// Right-handed rotation of `vector` about the unit `axis` by `radians`.
fn rotate_about(axis: DVec3, vector: DVec3, radians: f64) -> DVec3 {
    DQuat::from_axis_angle(axis, radians) * vector
}

impl ObliquePlane {
    /// Patient point of output pixel `(c, r)`, the plane equation itself,
    /// PS3.3 C.7.6.2.1.1.
    ///
    /// `origin + c * column_mm * row + r * row_mm * column`. This is the one
    /// home of the equation: the volume worker's probe reads it and nothing
    /// re-derives it across the boundary.
    #[must_use]
    pub fn pixel_world(&self, column: u32, row: u32) -> Pt<World> {
        let point = patient_point(self, column, row);
        Pt::<World>::new(point.x, point.y, point.z)
    }

    /// The inverse of [`Self::pixel_world`], PS3.3 C.7.6.2.1.1.
    ///
    /// Builds the three columns `row * column_mm`, `column * row_mm` and the
    /// unit `row x column`, the construction `ImagePlane::index_to_world`
    /// uses for a stack plane, and applies the inverse of that three-by-three
    /// matrix to `point - origin`. The first two components are `column` and
    /// `row`. `distance_mm` is `unit_normal . (point - origin)`, the signed
    /// distance a threshold filter compares. `pixel_world` stays the one
    /// forward equation and is not rewritten.
    ///
    /// [`None`] when the determinant is zero or not finite or any result is
    /// not finite.
    #[must_use]
    pub fn locate(&self, point: Pt<World>) -> Option<PlaneLocation> {
        let delta = DVec3::new(
            point.x - self.origin.x,
            point.y - self.origin.y,
            point.z - self.origin.z,
        );
        if !delta.x.is_finite() || !delta.y.is_finite() || !delta.z.is_finite() {
            return None;
        }
        let cross = self.row.cross(self.column);
        let length = cross.length();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        let normal = cross / length;
        let columns =
            DMat3::from_cols(self.row * self.column_mm, self.column * self.row_mm, normal);
        let determinant = columns.determinant();
        if !determinant.is_finite() || is_zero(determinant) {
            return None;
        }
        let solved = columns.inverse() * delta;
        if !solved.x.is_finite() || !solved.y.is_finite() || !solved.z.is_finite() {
            return None;
        }
        let distance = normal.dot(delta);
        if !distance.is_finite() {
            return None;
        }
        Some(PlaneLocation {
            column: solved.x,
            row: solved.y,
            distance_mm: distance,
        })
    }
}

/// The held still plane of one named plane, and that axis's extent.
///
/// The still axis resolves through the same resolver [`named_plane`] uses,
/// so the axis a named cell holds and the axis it follows cannot disagree.
/// The hold's anchor is `volume.voxel_world` of still index 0, its normal
/// `volume.direction.col(still)`, its spacing `volume.spacing[still]` and
/// its index the held index. The extent is `volume.dims[still]`. The
/// direction columns are the orientation's row and column and the unit
/// slice normal, so the normal is unit length.
///
/// # Errors
///
/// [`VolumeError::PlaneOutOfRange`] when `index` is outside `[0, dim - 1]`
/// on the resolved still axis, the same range authority [`named_plane`]
/// applies, so a hold and a reslice of the same named cell accept the same
/// indexes.
pub fn named_hold(
    volume: &Volume,
    name: PlaneName,
    index: u32,
) -> Result<(HeldPlane, u32), VolumeError> {
    let still = still_axis(volume, name);
    let extent = volume.dims.get(still).copied().unwrap_or(0);
    let axis = match still {
        0 => 0_u8,
        1 => 1,
        _ => 2,
    };
    volume.in_range(f64_from_u32(index), extent, axis)?;
    let spacing = volume.spacing.get(still).copied().unwrap_or(0.0);
    let normal = volume.direction.col(still);
    let held = HeldPlane {
        anchor: volume.voxel_world([0.0, 0.0, 0.0]),
        normal,
        spacing_mm: spacing,
        index: f64_from_u32(index),
    };
    Ok((held, extent))
}

fn radians(degrees: f64) -> f64 {
    degrees * core::f64::consts::PI / 180.0
}

/// Sample count along one display axis: the extent over the spacing plus
/// one, rounded up to an odd count.
fn odd_sample_count(extent_mm: f64, spacing: f64) -> Result<u32, VolumeError> {
    let raw = extent_mm / spacing + 1.0;
    if !raw.is_finite() {
        return Err(VolumeError::ObliquePlane);
    }
    let base = floor_nonneg(raw);
    // Already an integer, or the next one up. `is_zero` compares the bits,
    // the crate's exact comparison.
    let fraction = raw - base;
    let ceiling = if is_zero(fraction) { raw } else { base + 1.0 };
    let Some(count) = u32_from_nonneg_floor(ceiling) else {
        return Err(VolumeError::ObliquePlane);
    };
    if count % 2 == 0 {
        count.checked_add(1).ok_or(VolumeError::ObliquePlane)
    } else {
        Ok(count)
    }
}

pub(crate) fn oblique_pixel_count(volume: &Volume, plane: &ObliquePlane) -> Option<usize> {
    if volume.dims[0] == 0 || volume.dims[1] == 0 || volume.dims[2] == 0 {
        return None;
    }
    if !positive_finite(volume.spacing[0])
        || !positive_finite(volume.spacing[1])
        || !positive_finite(volume.spacing[2])
    {
        return None;
    }
    if !usable_direction(volume.direction.col(0))
        || !usable_direction(volume.direction.col(1))
        || !usable_direction(volume.direction.col(2))
    {
        return None;
    }
    if !plane.origin.x.is_finite() || !plane.origin.y.is_finite() || !plane.origin.z.is_finite() {
        return None;
    }
    if !usable_direction(plane.row) || !usable_direction(plane.column) {
        return None;
    }
    if !positive_finite(plane.column_mm) || !positive_finite(plane.row_mm) {
        return None;
    }
    if plane.columns == 0 || plane.rows == 0 {
        return None;
    }
    let columns = usize::try_from(plane.columns).ok()?;
    let rows = usize::try_from(plane.rows).ok()?;
    columns.checked_mul(rows)
}

fn patient_point(plane: &ObliquePlane, column: u32, row: u32) -> DVec3 {
    let origin = DVec3::new(plane.origin.x, plane.origin.y, plane.origin.z);
    let along_column = f64_from_u32(column) * plane.column_mm;
    let along_row = f64_from_u32(row) * plane.row_mm;
    origin + plane.row * along_column + plane.column * along_row
}

fn positive_finite(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn usable_direction(vector: DVec3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite() && !vector_is_zero(vector)
}

fn vector_is_zero(vector: DVec3) -> bool {
    is_zero(vector.x) && is_zero(vector.y) && is_zero(vector.z)
}

fn voxel_of(plane: OrthoPlane, a: u32, b: u32) -> (f64, f64, f64) {
    let along_a = f64_from_u32(a);
    let along_b = f64_from_u32(b);
    match plane {
        OrthoPlane::Axial { slice } => (along_a, along_b, slice),
        OrthoPlane::Sagittal { column } => (column, along_a, along_b),
        OrthoPlane::Coronal { row } => (along_a, row, along_b),
    }
}

fn is_zero(weight: f64) -> bool {
    let bits = weight.to_bits();
    bits == 0 || bits == 1_u64 << 63
}

/// Nearest integer for a voxel index. Positive halves move away from zero.
/// The interior step is the crate's one rounding helper, the cursor's
/// `nearest_index` in `sync.rs` shares it.
fn voxel_nearest(index: f64) -> Option<f64> {
    if !index.is_finite() {
        return None;
    }
    if index < 0.0 {
        if index > -0.5 {
            return Some(0.0);
        }
        return None;
    }
    Some(round_half_up_nonneg(index))
}

/// Floor of a non-negative finite value. `f64::floor` is not in `no_std`.
pub(crate) fn floor_nonneg(index: f64) -> f64 {
    let bits = index.to_bits();
    let exponent = u32::try_from((bits >> 52) & 0x7ff).unwrap_or(0);
    if exponent < 1023 {
        return 0.0;
    }
    let shift = exponent - 1023;
    if shift >= 52 {
        return index;
    }
    let places = 52 - shift;
    f64::from_bits(bits & !((1_u64 << places) - 1))
}

fn f64_from_u32(value: u32) -> f64 {
    let high = u16::try_from(value >> 16).unwrap_or(0);
    let low = u16::try_from(value & 0xffff).unwrap_or(0);
    f64::from(high) * 65_536.0 + f64::from(low)
}

pub(crate) fn u32_from_nonneg_floor(index: f64) -> Option<u32> {
    if !index.is_finite() || index < 0.0 {
        return None;
    }
    let whole = floor_nonneg(index);
    if is_zero(whole) {
        return Some(0);
    }
    let bits = whole.to_bits();
    let exponent = u32::try_from((bits >> 52) & 0x7ff).ok()?;
    if exponent < 1023 {
        return Some(0);
    }
    let shift = exponent - 1023;
    if shift > 31 {
        return None;
    }
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let significand = fraction | (1_u64 << 52);
    let places = 52 - shift;
    u32::try_from(significand >> places).ok()
}

/// Ties-to-even narrowing. `as f32` is denied, so the bits are written out.
pub(crate) fn narrow_f32(value: f64) -> f32 {
    if value.is_nan() {
        return f32::from_bits(0x7fc0_0000);
    }
    let bits = value.to_bits();
    let sign = u32::try_from(bits >> 63).unwrap_or(0);
    let exponent = u32::try_from((bits >> 52) & 0x7ff).unwrap_or(0);
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    if exponent == 0x7ff {
        return f32::from_bits((sign << 31) | 0x7f80_0000);
    }
    if exponent == 0 {
        return f32::from_bits(sign << 31);
    }
    let target = i32::try_from(exponent).unwrap_or(0) - 1023 + 127;
    let significand = fraction | (1_u64 << 52);
    if target >= 255 {
        return f32::from_bits((sign << 31) | 0x7f80_0000);
    }
    if target <= 0 {
        let rounded = rounded_shift(significand, 30 - target);
        if rounded >= (1_u64 << 23) {
            return f32::from_bits((sign << 31) | (1_u32 << 23));
        }
        return f32::from_bits((sign << 31) | u32::try_from(rounded).unwrap_or(0));
    }
    let rounded = rounded_shift(significand, 29);
    let mut out_exponent = u32::try_from(target).unwrap_or(0);
    let mantissa = if rounded >= (1_u64 << 24) {
        out_exponent = out_exponent.saturating_add(1);
        0
    } else {
        u32::try_from(rounded & 0x7f_ffff).unwrap_or(0)
    };
    if out_exponent >= 255 {
        return f32::from_bits((sign << 31) | 0x7f80_0000);
    }
    f32::from_bits((sign << 31) | (out_exponent << 23) | mantissa)
}

fn rounded_shift(sig: u64, shift: i32) -> u64 {
    if shift <= 0 {
        return sig;
    }
    let Ok(places) = u32::try_from(shift) else {
        return 0;
    };
    if places == 0 || places >= 64 {
        return 0;
    }
    let main = sig >> places;
    let half = 1_u64 << (places - 1);
    let remainder = sig & ((1_u64 << places) - 1);
    let round_up = remainder > half || (remainder == half && (main & 1) == 1);
    if round_up {
        main.saturating_add(1)
    } else {
        main
    }
}

fn decode_one(chunk: &[u8], kind: VoxelKind) -> Option<f32> {
    match kind {
        VoxelKind::U8 => chunk.first().copied().map(f32::from),
        VoxelKind::I16 => {
            let pair = [chunk.first().copied()?, chunk.get(1).copied()?];
            Some(f32::from(i16::from_le_bytes(pair)))
        }
        VoxelKind::U16 => {
            let pair = [chunk.first().copied()?, chunk.get(1).copied()?];
            Some(f32::from(u16::from_le_bytes(pair)))
        }
        VoxelKind::F32 => {
            let quad = [
                chunk.first().copied()?,
                chunk.get(1).copied()?,
                chunk.get(2).copied()?,
                chunk.get(3).copied()?,
            ];
            Some(f32::from_le_bytes(quad))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ObliquePlane, PlaneSample};
    use crate::{Level, SlicePresence, Volume, VoxelKind, VoxelStore};
    use glam::{DMat3, DVec3};
    use ocelli_core::{Pt, World};

    #[test]
    fn oblique_grid_samples_an_anisotropic_volume_at_pixel_centres()
    -> Result<(), crate::VolumeError> {
        let mut volume = Volume {
            dims: [4, 3, 2],
            spacing: [0.5, 2.0, 4.0],
            origin: Pt::<World>::new(10.0, 20.0, 30.0),
            direction: DMat3::IDENTITY,
            voxel: VoxelKind::U8,
            data: VoxelStore::new([4, 3, 2], VoxelKind::U8),
            levels: vec![Level {
                dims: [4, 3, 2],
                spacing: [0.5, 2.0, 4.0],
                offset: 0,
            }],
            present: SlicePresence::new(2),
            order: Vec::new(),
        };
        // PS3.3 C.7.6.2.1.1. Steps in voxel units are (0.5, 0, 0.25)
        // and (0, 1, 0). The source is 12i + 28j + 64k.
        let step = DVec3::new(0.25, 0.0, 1.0);
        let plane = ObliquePlane {
            origin: volume.origin,
            row: step.normalize(),
            column: DVec3::Y,
            columns: 4,
            rows: 3,
            column_mm: step.length(),
            row_mm: 2.0,
        };
        volume.place(0, &[0, 12, 24, 36, 28, 40, 52, 64, 56, 68, 80, 92])?;
        let partial = volume.reslice_oblique(plane)?;
        assert_eq!(
            partial.samples,
            [
                PlaneSample::Present(0.0),
                PlaneSample::Absent,
                PlaneSample::Absent,
                PlaneSample::Absent,
                PlaneSample::Present(28.0),
                PlaneSample::Absent,
                PlaneSample::Absent,
                PlaneSample::Absent,
                PlaneSample::Present(56.0),
                PlaneSample::Absent,
                PlaneSample::Absent,
                PlaneSample::Absent,
            ]
        );

        volume.place(1, &[64, 76, 88, 100, 92, 104, 116, 128, 120, 132, 144, 156])?;
        let complete = volume.reslice_oblique(plane)?;
        assert_eq!(
            complete.samples,
            [
                0.0, 22.0, 44.0, 66.0, 28.0, 50.0, 72.0, 94.0, 56.0, 78.0, 100.0, 122.0
            ]
            .map(PlaneSample::Present)
        );
        Ok(())
    }

    #[test]
    fn pixel_world_is_the_plane_equation_the_readout_probes() {
        // The AC2 first plane's equation, ortho.rs 15-20: pixel (c, r) sits
        // at `origin + c * column_mm * row + r * row_mm * column`. PS3.3
        // C.7.6.2.1.1. Pixel (2, 1) of the plan's hand-computed plane is the
        // patient point (3.2, 0, 10.0).
        let plane = ObliquePlane {
            origin: Pt::<World>::new(0.0, 0.0, 0.0),
            row: DVec3::new(1.0, 0.0, 0.0),
            column: DVec3::new(0.0, 0.0, 1.0),
            columns: 4,
            rows: 3,
            column_mm: 1.6,
            row_mm: 10.0,
        };
        let point = plane.pixel_world(2, 1);
        assert!((point.x - 3.2).abs() < 1e-12);
        assert!(point.y.abs() < 1e-12);
        assert!((point.z - 10.0).abs() < 1e-12);
        // Pixel (0, 0) is the origin itself.
        let first = plane.pixel_world(0, 0);
        assert!(first.x.abs() < 1e-12);
        assert!(first.y.abs() < 1e-12);
        assert!(first.z.abs() < 1e-12);
    }

    #[test]
    fn a_fractional_sagittal_sample_does_not_blend_an_absent_slice() {
        let mut volume = Volume {
            dims: [2, 2, 2],
            spacing: [0.5, 2.0, 3.0],
            origin: Pt::<World>::new(10.0, 20.0, 30.0),
            direction: DMat3::IDENTITY,
            voxel: VoxelKind::U8,
            data: VoxelStore::new([2, 2, 2], VoxelKind::U8),
            levels: vec![Level {
                dims: [2, 2, 2],
                spacing: [0.5, 2.0, 3.0],
                offset: 0,
            }],
            present: SlicePresence::new(2),
            order: Vec::new(),
        };
        assert!(volume.place(0, &[0, 1, 10, 11]).is_ok());
        // Column 0.5, pixel (0, 0.5) is voxel (0.5, 0, 0.5). Slice 1 has weight.
        assert!(matches!(
            volume.sample_at(0.5, 0.0, 0.5),
            PlaneSample::Absent
        ));
    }
}
