//! F-120. Frustum and level of detail brick selection, HLD section 30.
//!
//! "Level selection compares projected voxel size against screen pixel
//! size." The level is the coarsest whose longest projected voxel edge is at
//! most one device pixel, so displayed detail never drops below the screen.
//!
//! The view is an orthographic box in patient millimetres, the hull of every
//! ray of a `VolumeRayCamera`. A brick's region is its cells,
//! `[o - 0.5, o + e - 0.5]` in its own level's index, for `Footprint::Cells`.
//! For `Footprint::Gradient` it is widened by one cell,
//! `[o - 1.5, o + e + 0.5]`, because the diffuse shading gradient reads the
//! six neighbours of a sample, including those in another brick, F-296. The
//! shader loads those neighbours for every sample, but at diffuse 0 the
//! shade is the ambient weight alone, so a neighbour cannot change a pixel
//! and an unlit view spends no slot on the margin. The region maps to level
//! 0 by F-119's half-voxel convention and then to patient space by
//! [`Volume::voxel_world`]'s basis.
//!
//! The test is the exact separating-axis test for two oriented boxes. A
//! brick is excluded only by a strictly positive gap, so a touching brick is
//! kept. Everything here is `f64` arithmetic on geometry, never on samples.
//!
//! The shader walks the same rays in `f32`, so a ray whose `f64` position
//! stops just short of a brick face can start on it. Each brick region is
//! widened by [`F32_GUARD_VOXELS`] of a level 0 voxel on every side, so a
//! brick within that distance of the hull is kept.

use alloc::vec::Vec;

use glam::DVec3;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::{Pt, World};
use ocelli_pixel::DIRECTION_COSINE_TOLERANCE;

use crate::levels::level_centre;
use crate::{Level, Volume, VolumeError};

/// A cross-product axis shorter than this is two near-parallel edges. It is
/// skipped, which can only keep a brick.
const PARALLEL: f64 = 1e-12;

/// F-296. One cell at the brick's own level. A ray in the cell beside a
/// brick reads that brick's voxel for its shading gradient, so the brick
/// must be bound whenever the cell beside it is reached.
const NEIGHBOUR_CELLS: f64 = 1.0;

/// Which voxels a ray reads around a sample it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Footprint {
    /// The sample's own cell, for diffuse 0. The shader still loads the
    /// neighbours, but `shade_of` multiplies their facing term by 0.
    Cells,
    /// The cell and its six neighbours, for the diffuse shading gradient.
    /// A brick region is widened by one cell at its level.
    Gradient,
}

/// The guard band, in level 0 voxels, that covers the shader's `f32` ray
/// positions. One sixteenth of a voxel is 128 `f32` units in the last
/// place at index 4096, and the shader's start position takes a handful of
/// roundings. It keeps a brick only at a face, so it spends no slot inside
/// a view.
pub const F32_GUARD_VOXELS: f64 = 1.0 / 16.0;

/// An orthographic view box in patient millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    /// Box centre.
    pub centre: Pt<World>,
    /// Right, down and forward unit vectors.
    pub axes: [[f64; 3]; 3],
    /// Half widths along `axes`, in millimetres. Zero is a plane of rays.
    pub half_extent_mm: [f64; 3],
    /// Device pixel size on the view plane.
    pub millimetres_per_pixel: f64,
}

/// Why a view could not select bricks.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum SelectError {
    /// A non-finite field, a negative half extent, a pixel size that is not
    /// positive, or axes that are not orthonormal within
    /// `DIRECTION_COSINE_TOLERANCE`.
    #[error("the view box is not a finite orthonormal box with a positive pixel size")]
    View,
    /// The level is absent or the volume geometry cannot place a brick.
    #[error("the volume cannot select bricks: {0}")]
    Volume(VolumeError),
}

/// A validated view: unit axes and finite non-negative half extents.
struct Checked {
    centre: DVec3,
    axes: [DVec3; 3],
    half: [f64; 3],
    pixel: f64,
}

fn checked(view: &ViewBox) -> Result<Checked, SelectError> {
    let centre = DVec3::new(view.centre.x, view.centre.y, view.centre.z);
    let axes = view.axes.map(DVec3::from);
    let finite = centre.is_finite()
        && axes.iter().all(|axis| axis.is_finite())
        && view
            .half_extent_mm
            .iter()
            .all(|half| half.is_finite() && *half >= 0.0)
        && view.millimetres_per_pixel.is_finite()
        && view.millimetres_per_pixel > 0.0;
    if !finite {
        return Err(SelectError::View);
    }
    for (index, axis) in axes.iter().enumerate() {
        if (axis.length() - 1.0).abs() > DIRECTION_COSINE_TOLERANCE {
            return Err(SelectError::View);
        }
        for other in axes.iter().skip(index + 1) {
            if axis.dot(*other).abs() > DIRECTION_COSINE_TOLERANCE {
                return Err(SelectError::View);
            }
        }
    }
    Ok(Checked {
        centre,
        axes,
        half: view.half_extent_mm,
        pixel: view.millimetres_per_pixel,
    })
}

/// The longest voxel edge of `level` projected onto the view plane.
///
/// Edge `i` is `direction.col(i) * spacing[i]`. Its projection has length
/// `sqrt((a . right)^2 + (a . down)^2)`, and an edge along forward is 0.
fn projected_voxel(volume: &Volume, level: &Level, view: &Checked) -> f64 {
    let [right, down, _] = view.axes;
    columns(volume)
        .into_iter()
        .zip(level.spacing)
        .map(|(column, spacing)| {
            let edge = column * spacing;
            glam::DVec2::new(edge.dot(right), edge.dot(down)).length()
        })
        .fold(0.0, f64::max)
}

/// The direction's row, column and normal unit vectors.
fn columns(volume: &Volume) -> [DVec3; 3] {
    let direction = volume.direction;
    [direction.x_axis, direction.y_axis, direction.z_axis]
}

impl Volume {
    /// The level this view should read, HLD section 30.
    ///
    /// The coarsest level whose longest projected voxel edge is at most
    /// `millimetres_per_pixel`, compared with `<=`. Coarsest is the largest
    /// projected size, the lower index on a tie. When no level qualifies the
    /// answer is level 0, the finest by construction. A volume with one
    /// level always answers 0.
    ///
    /// # Errors
    ///
    /// [`SelectError::View`] for an unusable view, and
    /// [`SelectError::Volume`] when a level's spacing is not finite and
    /// positive, so no level is chosen by comparing NaN.
    pub fn select_level(&self, view: &ViewBox) -> Result<u32, SelectError> {
        let view = checked(view)?;
        if self.levels.iter().any(|level| {
            level
                .spacing
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
        }) {
            return Err(SelectError::Volume(VolumeError::LevelShape));
        }
        let pixel = view.pixel;
        let mut best: Option<(u32, f64)> = None;
        for (index, level) in (0u32..).zip(&self.levels) {
            let size = projected_voxel(self, level, &view);
            if size <= pixel && best.is_none_or(|(_, held)| size > held) {
                best = Some((index, size));
            }
        }
        Ok(best.map_or(0, |(index, _)| index))
    }

    /// Replace `out` with the keys of `level`'s bricks whose `footprint`
    /// region meets `view`.
    ///
    /// Keys are in brick index order, x fastest, then y, then z. A caller
    /// that pre-sizes `out` to the level 0 grid count does not reallocate,
    /// because no coarser level has more bricks.
    ///
    /// # Errors
    ///
    /// [`SelectError::View`] for an unusable view and
    /// [`SelectError::Volume`] for an absent level. Both leave `out`
    /// unchanged.
    pub fn select_bricks(
        &self,
        view: &ViewBox,
        level: u32,
        footprint: Footprint,
        volume: VolumeId,
        out: &mut Vec<BrickKey>,
    ) -> Result<(), SelectError> {
        self.select_bricks_at_time(view, level, footprint, volume, 0, out)
    }

    /// Select one timepoint's bricks using the same spatial rule as an ordinary volume.
    ///
    /// # Errors
    /// The same refusals as [`Self::select_bricks`].
    pub fn select_bricks_at_time(
        &self,
        view: &ViewBox,
        level: u32,
        footprint: Footprint,
        volume: VolumeId,
        time: u32,
        out: &mut Vec<BrickKey>,
    ) -> Result<(), SelectError> {
        let view = checked(view)?;
        let full = *self.level(0).map_err(SelectError::Volume)?;
        let coarse = *self.level(level).map_err(SelectError::Volume)?;
        let mut grid = self.brick_grid_at(level).map_err(SelectError::Volume)?;
        grid.time = time;
        let origin = DVec3::new(self.origin.x, self.origin.y, self.origin.z);
        if !origin.is_finite()
            || full
                .spacing
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            || columns(self).iter().any(|column| !column.is_finite())
        {
            return Err(SelectError::Volume(VolumeError::LevelShape));
        }
        let margin = match footprint {
            Footprint::Cells => 0.0,
            Footprint::Gradient => NEIGHBOUR_CELLS,
        };
        out.clear();
        let [gx, gy, gz] = grid.grid;
        for z in 0..gz {
            for y in 0..gy {
                for x in 0..gx {
                    let brick = [x, y, z];
                    let (centre, half) =
                        brick_box(self, &full, &coarse, grid.edge, brick, origin, margin);
                    if !separated(&view, centre, self, half) {
                        out.push(BrickKey {
                            volume,
                            time: grid.time,
                            level,
                            brick,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

/// A brick's patient-space centre and half widths along the volume's
/// direction columns.
///
/// On each axis the level `k` cells widened by `margin`,
/// `[o - 0.5 - margin, o + e - 0.5 + margin]`, map to level 0
/// index through `level_centre`, and the level 0 index scales by level 0
/// spacing. The direction is orthonormal for a `Volume`, so the image is a
/// box.
fn brick_box(
    volume: &Volume,
    full: &Level,
    coarse: &Level,
    edge: u32,
    brick: [u32; 3],
    origin: DVec3,
    margin: f64,
) -> (DVec3, [f64; 3]) {
    let mut centre = origin;
    let mut half = [0.0; 3];
    let axes = brick
        .into_iter()
        .zip(coarse.dims)
        .zip(full.dims)
        .zip(full.spacing)
        .zip(columns(volume))
        .zip(half.iter_mut());
    for (((((brick, coarse), full), spacing), column), half) in axes {
        // `brick * edge` is below the level's dimension, a u32, so neither the
        // product nor the clipped extent saturates.
        let start = brick.saturating_mul(edge);
        let extent = coarse.saturating_sub(start).min(edge);
        let low = level_centre(f64::from(start) - 0.5 - margin, full, coarse) - F32_GUARD_VOXELS;
        let high = level_centre(
            f64::from(start) + f64::from(extent) - 0.5 + margin,
            full,
            coarse,
        ) + F32_GUARD_VOXELS;
        centre += column * (spacing * (low + high) * 0.5);
        *half = spacing * (high - low) * 0.5;
    }
    (centre, half)
}

/// The separating-axis test for the view box and a brick box.
///
/// The fifteen candidates are the three view axes, the three volume axes and
/// their nine cross products. A candidate separates when the centre distance
/// projected on it exceeds the sum of both boxes' projected radii.
fn separated(view: &Checked, centre: DVec3, volume: &Volume, half: [f64; 3]) -> bool {
    let between = centre - view.centre;
    let brick_axes = columns(volume);
    let reach = |halves: [f64; 3], axes: [DVec3; 3], axis: DVec3| -> f64 {
        halves
            .into_iter()
            .zip(axes)
            .map(|(half, unit)| half * unit.dot(axis).abs())
            .sum()
    };
    let apart = |axis: DVec3| {
        between.dot(axis).abs() > reach(view.half, view.axes, axis) + reach(half, brick_axes, axis)
    };
    if view.axes.iter().any(|axis| apart(*axis)) || brick_axes.iter().any(|axis| apart(*axis)) {
        return true;
    }
    view.axes.iter().any(|first| {
        brick_axes.iter().any(|second| {
            let axis = first.cross(*second);
            axis.length() >= PARALLEL && apart(axis)
        })
    })
}
