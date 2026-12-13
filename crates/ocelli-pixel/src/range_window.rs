//! The range window, F-300.
//!
//! A computed stage 2 window for a monochrome frame that carries no Window
//! Center and Window Width of its own, spanning the frame's post-modality
//! values. DICOM does not specify a default window. This one is the
//! operator's `range` rule, and it is drawn LINEAR_EXACT, PS3.3
//! C.11.2.1.3.2, because it is computed here and not read from the file,
//! the same rule [`crate::AutoWindow`] follows.
//!
//! The extremes are taken over [`ModalityTransform::apply`]'s output, the
//! values stage 1 writes, PS3.3 C.11.1. Rescaling the stored extremes
//! instead agrees only for a positive slope. For a negative slope it swaps
//! them and gives a negative width, and for a Modality LUT Sequence it
//! ignores the table.

use ocelli_core::Stored;

use crate::auto_window::{CHECK_YMAX, CHECK_YMIN, Search, display_bits, search_window};
use crate::{ModalityTransform, PixelError, VoiFunction, VoiTransform};

/// A window spanning a frame's post-modality values.
///
/// Under LINEAR_EXACT at the 0 to 255 output, PS3.3 C.11.2.1.3.2, the
/// frame's minimum draws exactly 0.0 and its maximum exactly 255.0, checked
/// in `f32` as `ocelli-pixel` evaluates the transform. [`range_window`]
/// refuses rather than return a window that fails the check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeWindow {
    /// Window Center, in modality units.
    pub center: f32,
    /// Window Width, in modality units. Positive and finite.
    pub width: f32,
}

/// Why no range window could be formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeWindowError {
    /// The frame holds no samples.
    Empty,
    /// A post-modality value is not finite, or the width between the two
    /// finite extremes is past the `f32` range.
    NonFinite,
    /// Every post-modality value is equal, so the width would be 0, which
    /// LINEAR_EXACT refuses, `w > 0`, PS3.3 C.11.2.1.3.2. Also a frame whose
    /// maximum is exactly one `f32` above its minimum, the range window's
    /// own rule, which is narrower than [`crate::AutoWindow`]'s fewer than
    /// three units. No centre lies strictly between the two, so
    /// when their midpoint rounds onto the maximum, `c + w/2` rounds back to
    /// `c` for every width the search tries and the maximum can never draw
    /// `ymax`.
    Constant,
}

impl RangeWindow {
    /// The window as a stage 2 transform, LINEAR_EXACT, PS3.3 C.11.2.1.3.2.
    ///
    /// # Errors
    ///
    /// [`PixelError::InvalidWindow`] when the centre or width is not finite or
    /// the width is not positive, and [`PixelError::InvalidDisplayRange`] when
    /// the range descends. A window from [`range_window`] meets the first.
    pub fn transform(&self, ymin: f32, ymax: f32) -> Result<VoiTransform, PixelError> {
        VoiTransform::new(
            None,
            &[self.center],
            &[self.width],
            0,
            VoiFunction::LinearExact,
            ymin,
            ymax,
        )
    }
}

/// The window from the minimum to the maximum of `modality` applied to every
/// stored sample, PS3.3 C.11.1.
///
/// `center` is the midpoint of `min` and `max` and `width` starts at
/// `max - min`, in `f32`, the type stage 1 writes and stage 2 reads.
///
/// Rounding. `max - min` is one IEEE-754 round-to-nearest-even subtraction.
/// It is the same `f32` as the exact difference rounded once, and the same as
/// the difference taken in `f64` and narrowed, because `f64`'s 53 bits are at
/// least twice `f32`'s 24 plus two, which makes that double rounding
/// innocuous for a subtraction. The centre is `f32::midpoint`, the exact
/// `(min + max) / 2` rounded once to nearest-even without overflow, which is
/// the plan's centre computed in `f64` and narrowed once. `min + width / 2`
/// would round twice and is not used. No `as` cast and no integer conversion
/// appears.
///
/// Endpoints. Both roundings mean `c - w/2` and `c + w/2` need not be `min`
/// and `max` exactly, and then an extreme can take the ramp arm and draw
/// just inside 0 or 255, for example 254.99997 for the maximum. The window
/// is therefore checked, at the 0 to 255 output in `f32`, to draw `min` at
/// exactly 0.0 and `max` at exactly 255.0. A window that fails is narrowed,
/// the centre kept, by the automatic window's own search
/// (`auto_window::search_window`, one f32 unit of the width first, doubling),
/// so the minimum falls to the `x <= c - w/2` arm and the maximum to the
/// `x > c + w/2` arm. Most frames pass at `max - min` unchanged.
///
/// # Errors
///
/// [`RangeWindowError::Empty`] for an empty slice,
/// [`RangeWindowError::NonFinite`] when any post-modality value is not
/// finite or `max - min` overflows to infinity, and
/// [`RangeWindowError::Constant`] when the minimum equals the maximum or the
/// maximum is the next `f32` above it, and when the search finds no width.
/// That last case is not reachable in practice: once the extremes are at
/// least two `f32` units apart the midpoint lies strictly between them, so
/// a narrower window sends each to its clamp arm, and a 60,000-frame
/// measurement found no such frame. It is mapped to Constant rather than
/// returning an unchecked window.
pub fn range_window(
    stored: &[Stored],
    modality: &ModalityTransform,
) -> Result<RangeWindow, RangeWindowError> {
    let mut extremes: Option<(f32, f32)> = None;
    for sample in stored.iter().copied() {
        let value = modality.apply(sample).0;
        if !value.is_finite() {
            return Err(RangeWindowError::NonFinite);
        }
        extremes = Some(match extremes {
            None => (value, value),
            Some((low, high)) => (low.min(value), high.max(value)),
        });
    }
    let Some((min, max)) = extremes else {
        return Err(RangeWindowError::Empty);
    };
    let width = max - min;
    if !width.is_finite() {
        return Err(RangeWindowError::NonFinite);
    }
    // `max >= min` for finite values, so the width is 0 or positive.
    // LINEAR_EXACT requires `w > 0`, PS3.3 C.11.2.1.3.2. A maximum exactly
    // one `f32` above the minimum is the range window's own Constant rule.
    // Two units apart still forms a window, so AutoWindow's wider rule is
    // not used here.
    if width <= 0.0 || max <= min.next_up() {
        return Err(RangeWindowError::Constant);
    }
    let center = min.midpoint(max);
    let draws_extremes = |center, width| {
        display_bits(center, width, min) == Some(CHECK_YMIN.to_bits())
            && display_bits(center, width, max) == Some(CHECK_YMAX.to_bits())
    };
    let (center, width) = search_window(width, Search::Narrow, |_| center, draws_extremes)
        .ok_or(RangeWindowError::Constant)?;
    Ok(RangeWindow { center, width })
}
