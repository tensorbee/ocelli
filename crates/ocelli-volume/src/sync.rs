//! Index of a patient point on one held plane.
//!
//! The plane origin is the anchor plus the stored index times spacing along
//! the normal. DICOM PS3.3 C.7.6.2.1.1 places that origin. The new index is
//! the stored index plus the offset along the normal, divided by spacing.
//! This module does not read a voxel and does not read a UID. The follow
//! rule of F-252 rounds through one crate-internal step,
//! [`round_half_up_nonneg`], which the reslice sampler in `ortho.rs` shares.

use glam::DVec3;
use ocelli_core::{Pt, World};

use crate::ortho::{floor_nonneg, u32_from_nonneg_floor};

/// cornerstone3D 5.8.2 `ReferenceCursors` `displayThreshold`, in millimetres.
pub const DISPLAY_THRESHOLD_MM: f64 = 5.0;

/// cornerstone3D 5.8.2 `ReferenceCursors` volume dead zone, in millimetres.
/// The sync returns before moving when the signed distance is inside it.
pub const DEAD_ZONE_MM: f64 = 0.5;

/// Where the page puts the centre of pixel `c`, as an offset from `c`.
///
/// Page marks are in image-pixel coordinates, where cell `c` covers
/// `[c, c + 1)` and has its centre at `c + 0.5`. Index space puts that
/// centre at `c`, so `index = page - 0.5` on both axes. This is a change
/// between two local conventions, not DICOM geometry.
pub const PAGE_PIXEL_CENTRE: f64 = 0.5;

/// Where a patient point sits against one plane: the orthogonal projection
/// as a fractional pixel, first pixel centre 0, and the signed distance
/// along the plane's unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneLocation {
    /// Fractional column index, first pixel centre 0.
    pub column: f64,
    /// Fractional row index, first pixel centre 0.
    pub row: f64,
    /// Signed millimetres along the plane's unit normal.
    pub distance_mm: f64,
}

/// `distance_mm.abs() < DISPLAY_THRESHOLD_MM`.
#[must_use]
pub fn within_display_threshold(distance_mm: f64) -> bool {
    distance_mm.abs() < DISPLAY_THRESHOLD_MM
}

/// The page coordinate of an index coordinate, `index + 0.5`.
#[must_use]
pub fn page_from_index(index: f64) -> f64 {
    index + PAGE_PIXEL_CENTRE
}

/// The index coordinate of a page coordinate, `page - 0.5`.
#[must_use]
pub fn index_from_page(page: f64) -> f64 {
    page - PAGE_PIXEL_CENTRE
}

/// Whether a page point sits on an image of this size.
///
/// `0 <= x <= width` and `0 <= y <= height`, edges included. The right and
/// bottom edges belong to the last cell. A non-finite coordinate is outside.
#[must_use]
pub fn page_inside(x: f64, y: f64, width: u32, height: u32) -> bool {
    x >= 0.0 && x <= f64::from(width) && y >= 0.0 && y <= f64::from(height)
}

/// What a follow asks of the held plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    /// The point stays within the dead zone or rounds to the held index.
    Kept,
    /// The plane moves to this whole index.
    Moved(u32),
}

/// Why a follow cannot name an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowRefusal {
    /// The point is beyond either face of the extent.
    Edge,
    /// Spacing, normal or a coordinate cannot define an index.
    Unavailable,
}

/// One plane held at an index. `anchor` is the world point of index 0.
#[derive(Clone, Copy, Debug)]
pub struct HeldPlane {
    /// World point of index 0.
    pub anchor: Pt<World>,
    /// Patient normal. A zero vector is refused.
    pub normal: DVec3,
    /// Millimetres between indexes along `normal`.
    pub spacing_mm: f64,
    /// Current index. The call does not write this field.
    pub index: f64,
}

/// The plane cannot name an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneSyncError {
    /// Spacing, normal or a coordinate cannot define an index.
    Unavailable,
}

impl HeldPlane {
    /// The index of `point` on this plane.
    ///
    /// The stored index, anchor, normal and spacing stay as they were.
    ///
    /// # Errors
    ///
    /// [`PlaneSyncError::Unavailable`] when spacing is not finite and
    /// greater than zero, when the normal has length zero, or when any
    /// component of the anchor, normal, index or point is not finite.
    pub fn index_through_point(&self, point: Pt<World>) -> Result<f64, PlaneSyncError> {
        let offset = self.offset_from_plane(point)?;
        let next = self.index + offset / self.spacing_mm;
        if !next.is_finite() {
            return Err(PlaneSyncError::Unavailable);
        }
        Ok(next)
    }

    /// The whole still index this held plane moves to for `point`.
    ///
    /// In this order: the signed offset of `point` from the held plane, the
    /// dead zone, then the rounding. The dead zone compares the offset
    /// itself, not a product rebuilt from an index. Outside the dead zone
    /// the fractional index is `index + offset / spacing_mm`, exactly what
    /// [`Self::index_through_point`] returns, rounded by [`nearest_index`]
    /// over `extent`. An edge refusal keeps the plane where it is, so the
    /// caller reads [`FollowRefusal::Edge`] as "stay".
    ///
    /// # Errors
    ///
    /// [`FollowRefusal::Unavailable`] when spacing is not finite and greater
    /// than zero, when the normal has length zero, or when any component of
    /// the anchor, normal, index or point is not finite.
    /// [`FollowRefusal::Edge`] when the fractional index falls below -0.5 or
    /// above `extent - 0.5`.
    pub fn follow(&self, point: Pt<World>, extent: u32) -> Result<Follow, FollowRefusal> {
        let offset = self
            .offset_from_plane(point)
            .map_err(|_| FollowRefusal::Unavailable)?;
        if offset.abs() < DEAD_ZONE_MM {
            return Ok(Follow::Kept);
        }
        let fractional = self.index + offset / self.spacing_mm;
        if !fractional.is_finite() {
            return Err(FollowRefusal::Unavailable);
        }
        let moved = nearest_index(fractional, extent)?;
        if same_index(self.index, f64::from(moved)) {
            return Ok(Follow::Kept);
        }
        Ok(Follow::Moved(moved))
    }

    /// Signed millimetre offset of `point` from this plane's current origin,
    /// the anchor plus the stored index times spacing along the normal.
    /// [`Self::index_through_point`], [`Self::follow`] and the volume
    /// worker's draw distance all call this, so they cannot disagree about
    /// where the plane sits or how far the point is from it.
    ///
    /// # Errors
    ///
    /// [`PlaneSyncError::Unavailable`] under the same conditions
    /// [`Self::index_through_point`] reports.
    pub fn offset_from_plane(&self, point: Pt<World>) -> Result<f64, PlaneSyncError> {
        if !finite_point(self.anchor)
            || !self.normal.x.is_finite()
            || !self.normal.y.is_finite()
            || !self.normal.z.is_finite()
            || !self.index.is_finite()
            || !finite_point(point)
            || !self.spacing_mm.is_finite()
            || self.spacing_mm <= 0.0
        {
            return Err(PlaneSyncError::Unavailable);
        }
        let length = self.normal.length();
        if !length.is_finite() || length <= 0.0 {
            return Err(PlaneSyncError::Unavailable);
        }
        let step = self.index * self.spacing_mm;
        let origin_x = self.anchor.x + step * self.normal.x;
        let origin_y = self.anchor.y + step * self.normal.y;
        let origin_z = self.anchor.z + step * self.normal.z;
        Ok((point.x - origin_x) * self.normal.x
            + (point.y - origin_y) * self.normal.y
            + (point.z - origin_z) * self.normal.z)
    }
}

/// The whole index in `[0, extent - 1]` nearest `fractional`.
///
/// The edges are symmetric. A fractional index `f` from `-0.5` to
/// `extent - 0.5` inclusive maps to the nearest whole index inside `0` to
/// `extent - 1`. An interior tie goes to the higher index, the stack rule's
/// direction. A tie at either edge resolves inward: `f = -0.5` names 0 and
/// `f = extent - 0.5` names `extent - 1`. It is not `(f + 0.5).floor()`,
/// which maps `0.49999999999999994` to 1, and not `f64::round`, which maps
/// `-0.5` to `-1`.
///
/// # Errors
///
/// [`FollowRefusal::Edge`] when `fractional` is below `-0.5` or above
/// `extent - 0.5`. [`FollowRefusal::Unavailable`] when `fractional` is not
/// finite or `extent` is zero.
pub fn nearest_index(fractional: f64, extent: u32) -> Result<u32, FollowRefusal> {
    if !fractional.is_finite() || extent == 0 {
        return Err(FollowRefusal::Unavailable);
    }
    if fractional < -0.5 || fractional > f64::from(extent) - 0.5 {
        return Err(FollowRefusal::Edge);
    }
    // Inside the range but still negative, so between -0.5 and 0. The
    // nearest whole index is 0.
    if fractional < 0.0 {
        return Ok(0);
    }
    let rounded = round_half_up_nonneg(fractional);
    // The inward clamp: only `f = extent - 0.5` rounds past `extent - 1`.
    if rounded > f64::from(extent - 1) {
        return Ok(extent - 1);
    }
    u32_from_nonneg_floor(rounded).ok_or(FollowRefusal::Unavailable)
}

/// Round a finite non-negative value half up: the floor, plus one when the
/// fraction is at least 0.5. The one interior rounding step of the crate,
/// shared by the cursor's [`nearest_index`] and by the reslice sampler's
/// `voxel_nearest` in `ortho.rs`. `f - floor` is exact for every finite
/// non-negative `f64`, so the comparison with 0.5 is exact. `f64::floor` is
/// not in `no_std`, so the floor is [`floor_nonneg`].
pub(crate) fn round_half_up_nonneg(f: f64) -> f64 {
    let base = floor_nonneg(f);
    if f - base >= 0.5 { base + 1.0 } else { base }
}

fn finite_point(point: Pt<World>) -> bool {
    point.x.is_finite() && point.y.is_finite() && point.z.is_finite()
}

/// Exact equality of two index values, read through the difference's bits,
/// the same comparison `ortho.rs`'s `is_zero` makes. Equal finite values
/// subtract to exactly zero, and a signed zero difference reads as equal,
/// so a held index of -0.0 still keeps a move to index 0.
fn same_index(a: f64, b: f64) -> bool {
    let bits = (a - b).to_bits();
    bits == 0 || bits == 1_u64 << 63
}

#[cfg(test)]
mod tests {
    use super::{
        FollowRefusal, PAGE_PIXEL_CENTRE, index_from_page, nearest_index, page_from_index,
        page_inside,
    };

    #[test]
    fn nearest_index_unit_rows() {
        // The cursor's rounding rule with symmetric edges and the interior
        // tie to the higher index, the stack rule's direction, the AC8
        // direct values. Extent 4 admits f from -0.5 to 3.5 inclusive.
        // 0.499_999_999_999_999_94 is the literal 0.5 - 2^-54: its floor is
        // 0 and its fraction is below 0.5, so it names 0, where
        // `(f + 0.5).floor()` would name 1. The interior ties 0.5 and 2.5
        // go half up to 1 and 3. The edge tie -0.5 resolves inward to 0 and
        // the edge tie 3.5, which is extent - 0.5, resolves inward to
        // extent - 1 = 3.
        let rows: [(f64, Result<u32, FollowRefusal>); 7] = [
            (0.499_999_999_999_999_94, Ok(0)),
            (0.5, Ok(1)),
            (-0.5, Ok(0)),
            (2.5, Ok(3)),
            (3.5, Ok(3)),
            (-0.75, Err(FollowRefusal::Edge)),
            (3.75, Err(FollowRefusal::Edge)),
        ];
        for (fractional, want) in rows {
            assert_eq!(nearest_index(fractional, 4), want, "f = {fractional}");
        }
        // A non-finite f and a zero extent are refused as unavailable.
        assert_eq!(nearest_index(f64::NAN, 4), Err(FollowRefusal::Unavailable));
        assert_eq!(nearest_index(0.0, 0), Err(FollowRefusal::Unavailable));
    }

    #[test]
    fn the_page_pixel_conversion_keeps_one_centre_rule() {
        // Page cell `c` covers `[c, c + 1)` and its centre is `c + 0.5`.
        // Index space puts that centre at `c`, so page_from_index(2.0) is
        // 2.5 and index_from_page(2.5) is 2.0, hand-computed offsets between
        // the two conventions.
        assert_eq!(PAGE_PIXEL_CENTRE.to_bits(), 0.5_f64.to_bits());
        assert_eq!(page_from_index(2.0).to_bits(), 2.5_f64.to_bits());
        assert_eq!(page_from_index(0.0).to_bits(), 0.5_f64.to_bits());
        assert_eq!(index_from_page(2.5).to_bits(), 2.0_f64.to_bits());
        assert_eq!(index_from_page(0.5).to_bits(), 0.0_f64.to_bits());
        // `0 <= x <= width` and `0 <= y <= height`, edges included. The
        // right and bottom edges belong to the last cell, so a 4 by 4 image
        // admits (4.0, 4.0) and refuses 4.5 on either axis.
        assert!(page_inside(0.0, 0.0, 4, 4));
        assert!(page_inside(4.0, 4.0, 4, 4));
        assert!(!page_inside(4.5, 0.0, 4, 4));
        assert!(!page_inside(0.0, 4.5, 4, 4));
        assert!(!page_inside(-0.5, 0.0, 4, 4));
        assert!(!page_inside(f64::NAN, 0.0, 4, 4));
        assert!(!page_inside(f64::INFINITY, 0.0, 4, 4));
    }
}
