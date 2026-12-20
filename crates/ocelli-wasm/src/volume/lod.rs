//! F-120. The volume ray's level 0 binding plan and its level readout.
//!
//! The ray binds only the level 0 bricks its camera's ray hull meets,
//! `Volume::select_bricks` at level 0. The level `Volume::select_level`
//! chooses for the view is reported and not drawn, because drawing a
//! coarser level needs F-121's opacity correction, HLD section 30.1.
//!
//! Host-compiled, so the binding rule and the readout encoding are tested
//! without a browser. The wasm32 glue in `ray.rs` applies them.

use ocelli_cache::BrickKey;
use ocelli_volume::{Footprint, PyramidSlice, PyramidSource, ViewBox, Volume};

use super::VolumeRefusal;

/// How many of the visible ready level 0 bricks the ray binds.
///
/// `total` is the visible count. `resident` is the bound prefix of the
/// visible list in brick index order, the existing progressive reveal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BindingPlan {
    pub(super) resident: u32,
    pub(super) total: u32,
}

/// The binding for `visible` bricks after the `held` binding, F-120
/// decision 10.
///
/// A first binding holds one brick. A held binding that was complete stays
/// complete, so a camera change binds the whole new visible set at once. An
/// incomplete one keeps its prefix count, plus one when `advance` is set,
/// clamped to the new total. Capacity is the visible count against the
/// adapter's brick slots, never the whole grid.
///
/// # Errors
///
/// [`VolumeRefusal::RayCapacity`] when no brick is visible or more are
/// visible than there are slots.
pub(super) fn plan_binding(
    visible: u32,
    held: Option<BindingPlan>,
    advance: bool,
    slots: u32,
) -> Result<BindingPlan, VolumeRefusal> {
    if visible == 0 {
        return Err(VolumeRefusal::RayCapacity);
    }
    if visible > slots {
        // F-122. The admitted atlas cell capacity is the byte budget's bound,
        // so a complete set above it is resource pressure, not the old slot
        // cap. The previous complete image stays.
        return Err(VolumeRefusal::RayPressure);
    }
    let resident = match held {
        None => 1,
        Some(held) if held.resident >= held.total => visible,
        Some(held) => held
            .resident
            .saturating_add(u32::from(advance))
            .clamp(1, visible),
    };
    Ok(BindingPlan {
        resident,
        total: visible,
    })
}

/// Why the reply carries no selected level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LodUnavailable {
    /// A slice's Pixel Padding Value could not be read at construct, so the
    /// pyramid's DICOM descriptors are incomplete, PS3.3 C.7.5.1.1.2.
    Descriptors,
    /// `generate_pyramid` refused, for example an all-padding integer box
    /// under F-276. The refusal is kept for the residency's lifetime.
    Refused,
    /// The pyramid's bytes do not fit the worker's residency budget beside
    /// the other residencies. Rechecked on the next camera.
    Budget,
    /// The request was refused before a camera was fitted, so there is no
    /// view to select for.
    View,
}

/// The level readout one ray reply carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LodReadout {
    /// The level for the view, and that level's visible and total bricks.
    Available {
        level: u32,
        visible: u32,
        total: u32,
    },
    /// No level was selected, and why.
    Unavailable(LodUnavailable),
}

/// F-121. The level the ray draws for this readout.
///
/// An available readout draws the level it selected. An unavailable one
/// draws level 0, which is the pre-F-121 binding and the progressive-volume
/// fallback: `generate_pyramid` refuses an incomplete volume, so a volume
/// without coarse levels never reaches an available readout.
pub(super) fn binding_level(readout: LodReadout) -> u32 {
    match readout {
        LodReadout::Available { level, .. } => level,
        LodReadout::Unavailable(_) => 0,
    }
}

impl LodReadout {
    /// The four reply words: state, level, visible and total. State 0 is
    /// available. 1 to 4 are `pyramid-descriptors`, `pyramid-refused`,
    /// `pyramid-budget` and `no-view`, and their other words are 0.
    pub(super) fn words(self) -> [u32; 4] {
        match self {
            Self::Available {
                level,
                visible,
                total,
            } => [0, level, visible, total],
            Self::Unavailable(reason) => [
                match reason {
                    LodUnavailable::Descriptors => 1,
                    LodUnavailable::Refused => 2,
                    LodUnavailable::Budget => 3,
                    LodUnavailable::View => 4,
                },
                0,
                0,
                0,
            ],
        }
    }
}

/// A residency's pyramid, generated on its first ray.
#[derive(Clone, Debug)]
pub(super) enum PyramidState {
    /// One descriptor per level 0 slice, in spatial order, not yet used,
    /// and the pyramid's bytes, measured once so a ray waiting on the
    /// budget compares two integers and allocates nothing. `None` is a
    /// pyramid whose size cannot be computed.
    Pending(Vec<PyramidSlice>, Option<u64>),
    /// The levels are in the volume, or level 0 is one brick and there are
    /// none to make.
    Generated,
    /// Generation can never succeed for this residency.
    Unavailable(LodUnavailable),
}

impl PyramidState {
    /// The state a new residency starts in.
    pub(super) fn new(descriptors: Option<Vec<PyramidSlice>>, volume: &Volume) -> Self {
        match descriptors {
            Some(descriptors) => {
                let bytes = volume
                    .pyramid_bytes()
                    .ok()
                    .and_then(|bytes| u64::try_from(bytes).ok());
                Self::Pending(descriptors, bytes)
            }
            None => Self::Unavailable(LodUnavailable::Descriptors),
        }
    }

    /// Check whether the existing pyramid can be priced, using the F-123
    /// cost record's state codes. The check never generates a level.
    pub(super) fn cost_ready(
        &self,
        volume: &Volume,
        resident_bytes: u64,
        budget: u64,
    ) -> Result<(), u32> {
        if !volume.is_complete() {
            return Err(6); // incomplete-volume
        }
        let reason = match self {
            Self::Generated => return Ok(()),
            Self::Unavailable(reason) => *reason,
            Self::Pending(_, None) => LodUnavailable::Refused,
            Self::Pending(_, Some(bytes)) => {
                if resident_bytes
                    .checked_add(*bytes)
                    .is_some_and(|total| total <= budget)
                {
                    return Err(5); // pyramid-pending
                }
                LodUnavailable::Budget
            }
        };
        Err(LodReadout::Unavailable(reason).words()[0])
    }
}

impl super::VolumeWorker {
    /// Generate the residency's pyramid once, before its first ray.
    ///
    /// The pyramid's bytes, `Volume::pyramid_bytes`, must fit the worker's
    /// residency budget beside every residency already held, or the level
    /// is unavailable for this camera and is rechecked on the next. No
    /// other residency is evicted for it. A generation refusal is kept, so
    /// a refused pyramid is not regenerated per frame. On success the
    /// residency's byte count grows by exactly the bytes added.
    pub(super) fn ensure_pyramid(&mut self, residency: u64) -> Result<(), LodUnavailable> {
        let held_bytes = self
            .resident_bytes()
            .saturating_add(self.temporal_staged_bytes(None));
        let budget = self.residency_budget;
        let held = self
            .residencies
            .iter_mut()
            .find(|held| held.id == residency)
            .ok_or(LodUnavailable::View)?;
        let outcome = match &held.pyramid {
            PyramidState::Generated => return Ok(()),
            PyramidState::Unavailable(reason) => return Err(*reason),
            PyramidState::Pending(descriptors, growth) => match *growth {
                None => Err(LodUnavailable::Refused),
                Some(growth) if held_bytes.saturating_add(growth) > budget => {
                    return Err(LodUnavailable::Budget);
                }
                Some(growth) => held
                    .volume
                    .generate_pyramid(PyramidSource::Dicom(descriptors))
                    .map(|_| growth)
                    .map_err(|_| LodUnavailable::Refused),
            },
        };
        match outcome {
            Ok(growth) => {
                held.bytes = held.bytes.saturating_add(growth);
                held.pyramid = PyramidState::Generated;
                Ok(())
            }
            Err(reason) => {
                held.pyramid = PyramidState::Unavailable(reason);
                Err(reason)
            }
        }
    }
}

impl super::VolumeWorker {
    /// The level readout for `view` over `residency`.
    ///
    /// Generates the pyramid first, which allocates on the residency's first
    /// ray only, then selects the level and counts that level's visible
    /// bricks into `keys`, a caller buffer pre-sized to the level 0 grid so
    /// selection allocates nothing.
    pub(super) fn level_readout(
        &mut self,
        residency: u64,
        view: &ViewBox,
        footprint: Footprint,
        keys: &mut Vec<BrickKey>,
    ) -> LodReadout {
        if let Err(reason) = self.ensure_pyramid(residency) {
            return LodReadout::Unavailable(reason);
        }
        let Some(held) = self.residencies.iter().find(|held| held.id == residency) else {
            return LodReadout::Unavailable(LodUnavailable::View);
        };
        let volume = &held.volume;
        let readout = volume.select_level(view).ok().and_then(|level| {
            let [x, y, z] = volume.brick_grid_at(level).ok()?.grid;
            let total = x.checked_mul(y)?.checked_mul(z)?;
            volume
                .select_bricks_at_time(view, level, footprint, held.brick_volume(), held.time, keys)
                .ok()?;
            let visible = u32::try_from(keys.len()).ok()?;
            Some(LodReadout::Available {
                level,
                visible,
                total,
            })
        });
        readout.unwrap_or(LodReadout::Unavailable(LodUnavailable::View))
    }
}

/// F-122. Translate along camera depth until the fastest moving level axis
/// advances one brick. Each projection divided by that axis's spacing is a
/// rate in voxels per patient millimetre. Scaling the world direction by a
/// single distance keeps the displaced hull on the camera axis.
pub(super) fn prefetch_shift(
    forward: [f64; 3],
    direction_per_mm: [f64; 3],
    edge: u32,
    direction: i8,
) -> Option<[f64; 3]> {
    let fastest = direction_per_mm
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max);
    if !fastest.is_finite() || fastest <= 0.0 {
        return None;
    }
    let distance = f64::from(edge) / fastest * f64::from(direction);
    distance
        .is_finite()
        .then(|| forward.map(|axis| axis * distance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anisotropic_oblique_lookahead_follows_camera_forward() -> Result<(), &'static str> {
        // PS3.3 C.7.6.2.1.1. With a unit forward along 45 degrees in X/Z,
        // the X and Z movements in world mm must match. X spacing is 1 mm,
        // so that axis reaches a 64-voxel brick first at (64, 0, 64) mm.
        // Z spacing is 3 mm, so Z has then advanced 64/3 voxels.
        let diagonal = core::f64::consts::FRAC_1_SQRT_2;
        let forward = [diagonal, 0.0, diagonal];
        let direction_per_mm = [diagonal, 0.0, diagonal / 3.0];
        for direction in [1, -1] {
            let step = 64.0 * f64::from(direction);
            let shift = prefetch_shift(forward, direction_per_mm, 64, direction)
                .ok_or("the validated camera must produce a lookahead")?;
            for (got, expected) in shift.into_iter().zip([step, 0.0, step]) {
                assert!(
                    (got - expected).abs() < 1e-12,
                    "{got} instead of {expected}"
                );
            }
        }
        Ok(())
    }

    const SLOTS: u32 = 14;

    fn held(resident: u32, total: u32) -> Option<BindingPlan> {
        Some(BindingPlan { resident, total })
    }

    #[test]
    fn a_first_binding_holds_one_brick() {
        assert_eq!(
            plan_binding(9, None, true, SLOTS),
            Ok(BindingPlan {
                resident: 1,
                total: 9
            })
        );
    }

    #[test]
    fn capacity_is_the_visible_count_not_the_grid() {
        // A 320-brick grid with 14 visible binds, 15 visible is pressure.
        assert!(plan_binding(14, None, false, SLOTS).is_ok());
        assert_eq!(
            plan_binding(15, None, false, SLOTS),
            Err(VolumeRefusal::RayPressure)
        );
        assert_eq!(
            plan_binding(0, None, false, SLOTS),
            Err(VolumeRefusal::RayCapacity)
        );
    }

    #[test]
    fn a_complete_binding_stays_complete_across_a_camera_change() {
        // 9 of 9 bound, pan to 6 visible: all 6. Zoom out to 12: all 12.
        let six = plan_binding(6, held(9, 9), false, SLOTS);
        assert_eq!(six.map(|plan| plan.resident), Ok(6));
        assert_eq!(
            plan_binding(12, held(6, 6), false, SLOTS).map(|plan| plan.resident),
            Ok(12)
        );
    }

    #[test]
    fn an_incomplete_binding_keeps_its_prefix_and_advances_by_one() {
        assert_eq!(
            plan_binding(9, held(3, 9), true, SLOTS).map(|plan| plan.resident),
            Ok(4)
        );
        assert_eq!(
            plan_binding(9, held(3, 9), false, SLOTS).map(|plan| plan.resident),
            Ok(3)
        );
        // A pan that leaves 2 visible clamps the prefix to 2.
        assert_eq!(
            plan_binding(2, held(3, 9), true, SLOTS).map(|plan| plan.resident),
            Ok(2)
        );
    }

    #[test]
    fn an_available_readout_draws_its_level_and_an_unavailable_one_level_zero() {
        let available = LodReadout::Available {
            level: 2,
            visible: 3,
            total: 4,
        };
        assert_eq!(binding_level(available), 2);
        assert_eq!(
            binding_level(LodReadout::Unavailable(LodUnavailable::Refused)),
            0
        );
        assert_eq!(
            binding_level(LodReadout::Unavailable(LodUnavailable::Budget)),
            0
        );
    }

    #[test]
    fn readout_words_name_each_state() {
        let available = LodReadout::Available {
            level: 2,
            visible: 3,
            total: 4,
        };
        assert_eq!(available.words(), [0, 2, 3, 4]);
        assert_eq!(
            LodReadout::Unavailable(LodUnavailable::Descriptors).words(),
            [1, 0, 0, 0]
        );
        assert_eq!(
            LodReadout::Unavailable(LodUnavailable::Refused).words(),
            [2, 0, 0, 0]
        );
        assert_eq!(
            LodReadout::Unavailable(LodUnavailable::Budget).words(),
            [3, 0, 0, 0]
        );
        assert_eq!(
            LodReadout::Unavailable(LodUnavailable::View).words(),
            [4, 0, 0, 0]
        );
    }
}
