//! Categorical sampling of registered masks onto an acquired image grid.

use alloc::vec::Vec;

use ocelli_core::{Index, Pt, Transform, World};

use crate::LabelGrid;

/// A registered row-major label plane and its own patient-to-index affine.
/// Reference and coplanarity checks belong to the registration provider.
pub struct RegisteredLabelPlane<'a> {
    pub width: u32,
    pub height: u32,
    pub indices: &'a [u16],
    pub world_to_index: Transform<World, Index>,
}

impl RegisteredLabelPlane<'_> {
    /// Sample a patient point by the same categorical cell rule used during
    /// acquired composition. The caller first chooses the applicable plane.
    ///
    /// # Errors
    /// Refuses nonfinite coordinates or a grid inconsistent with its shape.
    pub fn sample_patient(&self, patient: Pt<World>) -> Result<u16, RegisteredLabelError> {
        if self.indices.len() != pixel_count(self.width, self.height)? {
            return Err(RegisteredLabelError::Shape);
        }
        sample(self, self.world_to_index.apply(patient))
    }
}

/// A candidate label grid could not be composed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegisteredLabelError {
    Shape,
    Budget,
    Allocation,
    NonfiniteCoordinate,
    ConflictingLabels,
}

/// Compose registered planes into one grid for the displayed image. The
/// candidate occupies its own allowance and can be published once complete.
/// No plane returns no overlay. Equal foreground labels can coincide.
/// Distinct foreground labels on the same display sample are refused.
///
/// # Errors
/// Refuses invalid grid shapes, nonfinite coordinates, overlap between
/// distinct labels, or an allocation beyond the available byte budget.
pub fn compose_registered_labels(
    width: u32,
    height: u32,
    index_to_world: Transform<Index, World>,
    planes: &[RegisteredLabelPlane<'_>],
    available_bytes: usize,
) -> Result<Option<LabelGrid>, RegisteredLabelError> {
    let pixels = pixel_count(width, height)?;
    if planes.is_empty() {
        return Ok(None);
    }
    for plane in planes {
        if plane.indices.len() != pixel_count(plane.width, plane.height)? {
            return Err(RegisteredLabelError::Shape);
        }
    }
    if pixels
        .checked_mul(size_of::<u16>())
        .is_none_or(|bytes| bytes > available_bytes)
    {
        return Err(RegisteredLabelError::Budget);
    }
    let mut indices = Vec::new();
    indices
        .try_reserve_exact(pixels)
        .map_err(|_| RegisteredLabelError::Allocation)?;
    indices.resize(pixels, 0);
    let row_width = usize::try_from(width).map_err(|_| RegisteredLabelError::Shape)?;
    for plane in planes {
        let transform = index_to_world.then(&plane.world_to_index);
        for (y, row) in (0..height).zip(indices.chunks_exact_mut(row_width)) {
            for (x, label) in (0..width).zip(row) {
                let index = transform.apply(Pt::new(f64::from(x), f64::from(y), 0.0));
                let sample = sample(plane, index)?;
                if sample != 0 {
                    if *label != 0 && *label != sample {
                        return Err(RegisteredLabelError::ConflictingLabels);
                    }
                    *label = sample;
                }
            }
        }
    }

    Ok(Some(LabelGrid {
        width,
        height,
        indices,
    }))
}

fn pixel_count(width: u32, height: u32) -> Result<usize, RegisteredLabelError> {
    if width == 0 || height == 0 {
        return Err(RegisteredLabelError::Shape);
    }
    let width = usize::try_from(width).map_err(|_| RegisteredLabelError::Shape)?;
    let height = usize::try_from(height).map_err(|_| RegisteredLabelError::Shape)?;
    width.checked_mul(height).ok_or(RegisteredLabelError::Shape)
}

fn sample(plane: &RegisteredLabelPlane<'_>, index: Pt<Index>) -> Result<u16, RegisteredLabelError> {
    if !(index.x.is_finite() && index.y.is_finite() && index.z.is_finite()) {
        return Err(RegisteredLabelError::NonfiniteCoordinate);
    }
    let (Some(x), Some(y)) = (cell(index.x, plane.width), cell(index.y, plane.height)) else {
        return Ok(0);
    };
    let offset = u64::from(y) * u64::from(plane.width) + u64::from(x);
    usize::try_from(offset)
        .ok()
        .and_then(|offset| plane.indices.get(offset).copied())
        .ok_or(RegisteredLabelError::Shape)
}

fn cell(index: f64, size: u32) -> Option<u32> {
    if index < -0.5 || index >= f64::from(size) - 0.5 {
        return None;
    }
    if index < 0.0 {
        return Some(0);
    }
    // The bounds above guarantee a nonnegative u32. Split off the fraction
    // before rounding so addition cannot turn the float immediately below a
    // half step into the next cell.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let integer = index as u32;
    Some(integer + u32::from(index - f64::from(integer) >= 0.5))
}

#[cfg(test)]
mod tests {
    use super::cell;

    #[test]
    fn pixel_cell_edges_are_lower_inclusive_and_upper_exclusive() {
        assert_eq!(cell((-0.5_f64).next_down(), 3), None);
        assert_eq!(cell(-0.5, 3), Some(0));
        assert_eq!(cell(0.5_f64.next_down(), 3), Some(0));
        assert_eq!(cell(0.5, 3), Some(1));
        assert_eq!(cell(2.5_f64.next_down(), 3), Some(2));
        assert_eq!(cell(2.5, 3), None);
    }
}
