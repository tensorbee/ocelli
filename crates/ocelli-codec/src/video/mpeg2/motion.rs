//! Motion compensation, Rec. ITU-T H.262 (02/2000) clause 7.6.
//!
//! This module carries the prediction half of clause 7.6: the division
//! operators of 4.1 that every average below turns on, the vector
//! reconstruction of 7.6.3.1 with its `f_code` range wrap, half-sample
//! prediction from a reference plane (7.6.4), the dual-prime arithmetic
//! of 7.6.3.6 with Tables 7-11 and 7-12, the chrominance vector scaling
//! of 7.6.3.7, the combining of 7.6.7 and the final add of 7.6.8. The
//! prediction modes of 7.6.1 compose these functions, and picture
//! assembly, which places predictions into a picture, is a later slice,
//! so nothing here decodes a bitstream.
//!
//! Every clause cited here is from the 02/2000 edition transcribed in
//! `docs/lld/codecs.md`'s F-242 section. A vector that reaches outside
//! its reference is 7.6.3.8's restricted-slice refusal, named, never a
//! clamped read.

use crate::video::VideoError;

/// 4.1's `//`: integer division with rounding to the nearest integer,
/// halves away from zero.
///
/// Every average clause 7.6 forms uses this operator: the half-sample
/// interpolation of 7.6.4, the forward and backward combination of
/// 7.6.7.1 to 7.6.7.3 and the dual-prime combination of 7.6.7.4. H.262
/// (02/2000) carries no rounding-control bit, the operator carries the
/// whole rule. The MPEG-1 `(a + b + 1) >> 1` idiom happens to agree with
/// it on unsigned two-tap averages, and an unsigned four-tap
/// `(sum + 2) >> 2` is algebraically the same nearest-quarter rounding,
/// so no fixture on unsigned samples separates the two standards. The
/// operator is imported as itself, not as that idiom.
///
/// The divisor is a [`Divisor`], 2 or 4, so a zero or negative divisor
/// cannot be written. The dividend widens to `i64` before half the
/// divisor is added, so no `i32` dividend overflows the sum or its
/// negation, and an `i32` divided by 2 or 4 is back within `i32`. The
/// narrowing is still checked and refused by name rather than wrapped.
pub(crate) fn round_half_away(dividend: i32, divisor: Divisor) -> Result<i32, VideoError> {
    let divisor = match divisor {
        Divisor::Two => 2i64,
        Divisor::Four => 4i64,
    };
    let dividend = i64::from(dividend);
    let quotient = if dividend >= 0 {
        (dividend + divisor / 2) / divisor
    } else {
        -((-dividend + divisor / 2) / divisor)
    };
    i32::try_from(quotient).map_err(|_| VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a rounded division outside the i32 range",
    })
}

/// The divisors clause 7.6 gives 4.1's `//`: 2 for a two-tap average, a
/// combination of two predictions and the dual-prime scaling of
/// 7.6.3.6, and 4 for the four-tap average of 7.6.4.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Divisor {
    Two,
    Four,
}

/// One prediction or decoded sample from a value that should already lie
/// in 0 to 255. An average of samples in 0 to 255 is itself in 0 to 255
/// and the final add saturates first, so no call site reaches the
/// refusal, and it is named for what it is rather than saturated.
fn sample_of(value: i32) -> Result<u8, VideoError> {
    u8::try_from(value).map_err(|_| VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a sample value outside 0 through 255",
    })
}

/// 4.1's `DIV`: integer division toward minus infinity.
///
/// 7.6.3.1 reads the field-format vertical predictor in a frame picture
/// as `PMV DIV 2`, and 7.6.4 takes `int_vec[t] = vector DIV 2`. On
/// non-negative operands this agrees with Rust's `/`, on negatives it
/// does not: DIV(-5, 2) is -3 where `/` truncates to -2. Both call
/// sites divide by 2, so the divisor is fixed rather than passed, and a
/// Euclidean division by a positive divisor is the floor. It cannot
/// panic, since only a divisor of 0 or -1 can.
pub(crate) fn div_floor_2(dividend: i32) -> i32 {
    dividend.div_euclid(2)
}

/// The refusal 7.6.3.8's restricted slice structure asks for when a
/// reconstructed vector would read outside its reference.
fn outside_reference() -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a vector reads outside its reference",
    }
}

/// The refusal for a reference buffer shorter than the plane it is
/// declared to hold, a caller's fault rather than the bitstream's.
fn short_plane() -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a reference buffer shorter than its plane",
    }
}

/// The refusal for a plane whose sample count overflows `usize`.
fn oversized_plane() -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a reference plane larger than the address space holds",
    }
}

/// The refusal for a prediction buffer that cannot hold its block.
fn small_prediction_buffer() -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a prediction buffer smaller than its block",
    }
}

/// Which field of a frame, 6.3.3's picture_structure parity and 7.6.4's
/// motion_vertical_field_select, whose 0 reads the top reference field
/// and 1 the bottom.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldParity {
    Top,
    Bottom,
}

/// The mv_format of 7.6.3.1: whether a vertical component counts field
/// rows or frame rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MvFormat {
    Field,
    Frame,
}

/// Table 6-14's picture_structure, restricted to the three values clause
/// 7.6 reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PictureStructure {
    TopField,
    BottomField,
    Frame,
}

/// Table 7-7's component index t: 0 is the horizontal component and 1
/// the vertical.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Component {
    Horizontal,
    Vertical,
}

/// 6.3.6's chroma_format, as 7.6.3.7 scales vectors for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChromaFormat {
    Chroma420,
    Chroma422,
    Chroma444,
}

/// A motion vector in half-sample units, 7.6's reconstructed
/// `vector'[r][s][t]`, or a dual-prime differential `dmvector[t]`, which
/// 7.6.3.6 restricts to -1, 0 and +1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MotionVector {
    /// The horizontal component, t 0 of Table 7-7.
    pub horizontal: i32,
    /// The vertical component, t 1 of Table 7-7.
    pub vertical: i32,
}

/// A rectangular view of reference samples: a whole reconstructed frame
/// for frame prediction, or one field of a frame for field prediction,
/// 7.6.2's reference pictures.
#[derive(Debug)]
pub struct Plane<'a> {
    width: usize,
    height: usize,
    stride: usize,
    offset: usize,
    samples: &'a [u8],
}

impl<'a> Plane<'a> {
    /// The whole frame, 7.6.2.2's reference for frame prediction. A
    /// buffer shorter than `width` times `height` is refused here, by its
    /// own name, so that no later read blames the bitstream for it.
    pub fn frame(samples: &'a [u8], width: usize, height: usize) -> Result<Self, VideoError> {
        let needed = width.checked_mul(height).ok_or_else(oversized_plane)?;
        if samples.len() < needed {
            return Err(short_plane());
        }
        Ok(Self {
            width,
            height,
            stride: width,
            offset: 0,
            samples,
        })
    }

    /// One field of a frame, 7.6.2.1's reference for field prediction.
    /// Parity [`FieldParity::Top`] reads the frame rows 0, 2, 4 and on
    /// and parity [`FieldParity::Bottom`] the rows 1, 3, 5 and on, so
    /// the field's height is the frame's height divided by two and its
    /// rows are counted in field rows, the unit a field-format vertical
    /// component counts. A frame of odd height has no such split, so it
    /// is refused, and so is a buffer shorter than `width` times
    /// `frame_height`, by its own name.
    pub fn field(
        samples: &'a [u8],
        width: usize,
        frame_height: usize,
        parity: FieldParity,
    ) -> Result<Self, VideoError> {
        if !frame_height.is_multiple_of(2) {
            return Err(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a field plane needs a frame of even height",
            });
        }
        let offset = match parity {
            FieldParity::Top => 0,
            FieldParity::Bottom => width,
        };
        let needed = width
            .checked_mul(frame_height)
            .ok_or_else(oversized_plane)?;
        if samples.len() < needed {
            return Err(short_plane());
        }
        let stride = width.checked_mul(2).ok_or_else(oversized_plane)?;
        Ok(Self {
            width,
            height: frame_height / 2,
            stride,
            offset,
            samples,
        })
    }

    /// One reference sample, checked. A read outside the plane is
    /// 7.6.3.8's refusal, named, never a clamped read. The constructors
    /// hold the buffer to at least the plane, so the final lookup cannot
    /// miss, and if it did the fault would be the buffer's.
    pub fn sample(&self, x: i64, y: i64) -> Result<u8, VideoError> {
        let x = usize::try_from(x).map_err(|_| outside_reference())?;
        let y = usize::try_from(y).map_err(|_| outside_reference())?;
        if x >= self.width || y >= self.height {
            return Err(outside_reference());
        }
        let index = self
            .offset
            .checked_add(y.checked_mul(self.stride).ok_or_else(outside_reference)?)
            .and_then(|row| row.checked_add(x))
            .ok_or_else(outside_reference)?;
        self.samples.get(index).copied().ok_or_else(short_plane)
    }
}

/// One predicted sample, 7.6.4. `int_vec[t] = vector DIV 2` toward minus
/// infinity, `half_flag[t]` is the component's oddness, a horizontal
/// half averages `(left + right) // 2`, a vertical half
/// `(top + bottom) // 2` and both halves is the four full samples
/// summed `// 4`, not two interpolated half samples averaged.
fn predict_sample(
    plane: &Plane<'_>,
    x: i64,
    y: i64,
    vector: MotionVector,
) -> Result<u8, VideoError> {
    let int_x = i64::from(div_floor_2(vector.horizontal));
    let half_x = vector.horizontal % 2 != 0;
    let int_y = i64::from(div_floor_2(vector.vertical));
    let half_y = vector.vertical % 2 != 0;
    // An address that overflows cannot be inside the reference, so the
    // overflow takes the same named refusal as an out-of-bounds read.
    let base_x = x.checked_add(int_x).ok_or_else(outside_reference)?;
    let base_y = y.checked_add(int_y).ok_or_else(outside_reference)?;
    let step_x = base_x.checked_add(1).ok_or_else(outside_reference)?;
    let step_y = base_y.checked_add(1).ok_or_else(outside_reference)?;
    match (half_x, half_y) {
        (false, false) => plane.sample(base_x, base_y),
        (true, false) => {
            let left = i32::from(plane.sample(base_x, base_y)?);
            let right = i32::from(plane.sample(step_x, base_y)?);
            sample_of(round_half_away(left + right, Divisor::Two)?)
        }
        (false, true) => {
            let top = i32::from(plane.sample(base_x, base_y)?);
            let bottom = i32::from(plane.sample(base_x, step_y)?);
            sample_of(round_half_away(top + bottom, Divisor::Two)?)
        }
        (true, true) => {
            let a = i32::from(plane.sample(base_x, base_y)?);
            let b = i32::from(plane.sample(step_x, base_y)?);
            let c = i32::from(plane.sample(base_x, step_y)?);
            let d = i32::from(plane.sample(step_x, step_y)?);
            sample_of(round_half_away(a + b + c + d, Divisor::Four)?)
        }
    }
}

/// Walks one block row by row, writing each sampled value to
/// `prediction` row by row, dense, the shared walk of [`predict_block`]
/// and [`dual_prime_prediction`].
fn fill_block(
    x0: usize,
    y0: usize,
    block_width: usize,
    block_height: usize,
    prediction: &mut [u8],
    mut sample: impl FnMut(i64, i64) -> Result<u8, VideoError>,
) -> Result<(), VideoError> {
    let needed = block_width
        .checked_mul(block_height)
        .ok_or_else(small_prediction_buffer)?;
    if prediction.len() < needed {
        return Err(small_prediction_buffer());
    }
    // A block origin past i64 cannot address a reference that exists.
    let x0 = i64::try_from(x0).map_err(|_| outside_reference())?;
    let y0 = i64::try_from(y0).map_err(|_| outside_reference())?;
    for j in 0..block_height {
        let y = y0
            .checked_add(i64::try_from(j).map_err(|_| outside_reference())?)
            .ok_or_else(outside_reference)?;
        for i in 0..block_width {
            let x = x0
                .checked_add(i64::try_from(i).map_err(|_| outside_reference())?)
                .ok_or_else(outside_reference)?;
            let value = sample(x, y)?;
            let index = j
                .checked_mul(block_width)
                .and_then(|row| row.checked_add(i))
                .ok_or_else(small_prediction_buffer)?;
            match prediction.get_mut(index) {
                Some(slot) => *slot = value,
                None => return Err(small_prediction_buffer()),
            }
        }
    }
    Ok(())
}

/// One block prediction from a reference plane, 7.6.4, written to
/// `prediction` row by row, dense.
///
/// The block origin is in the plane's own rows: frame rows for a frame
/// plane, field rows for a field plane. A field prediction of a frame
/// picture therefore passes the macroblock's field row, its frame row
/// divided by two, and picture assembly interleaves the two field
/// halves it receives. The vector is in half-sample units and its
/// vertical component counts the plane's rows.
pub fn predict_block(
    plane: &Plane<'_>,
    x0: usize,
    y0: usize,
    vector: MotionVector,
    block_width: usize,
    block_height: usize,
    prediction: &mut [u8],
) -> Result<(), VideoError> {
    fill_block(x0, y0, block_width, block_height, prediction, |x, y| {
        predict_sample(plane, x, y, vector)
    })
}

/// Reconstructs one component of one motion vector, 7.6.3.1, by any
/// process equivalent to the transcribed one, and returns the
/// reconstructed `vector'[r][s][t]` with the updated predictor
/// `PMV[r][s][t]`.
///
/// `f_code` is the coded resolution: r_size = f_code - 1, f = 1 << r_size,
/// low = -16 f, high = 16 f - 1 and range = 32 f, and the bitstream shall
/// keep delta, vector' and the updated predictor in [low : high]. When
/// mv_format is field, the component is vertical and the picture is a
/// frame picture, the predictor is kept in frame rows while the vector
/// is in field rows, so the predictor enters as `PMV DIV 2` toward minus
/// infinity and the updated predictor leaves doubled.
///
/// An f_code of 0 codes no vector and an f_code above 9 is outside the
/// coded range, so either is refused by name. So is each input the
/// syntax could not have produced or 7.6.3.1 requires in [low : high]:
/// a motion_code outside -16 through +16, the range of Table B.10, a
/// motion_residual of f or more where the residual is read, since its
/// r_size bits hold 0 through f - 1, and a predictor outside
/// [low : high]. A predictor kept in frame rows is checked as it is
/// kept, before the DIV.
///
/// The clause also asks the bitstream to keep delta in [low : high],
/// and one coded delta falls outside it: motion_code +16 with the
/// largest residual gives +16 f, one past high. That delta is not
/// refused. It differs from the in-range -16 f by exactly range, so the
/// wrap below makes the vector the same one either delta reconstructs,
/// and for f 1, where high is 15, motion_code 16 on predictor 15 gives
/// 31, which wraps to -1.
///
/// With the inputs held as above, the wrap always lands the vector in
/// [low : high]: the predictor is in [low : high] and delta in
/// [-16 f : 16 f], so their sum is in [-32 f : 32 f - 1], one wrap of
/// range = 32 f brings either end back inside, and the halved predictor
/// of a field-in-frame component only narrows the sum. The updated
/// predictor is not so held. Doubling a field-in-frame vector can leave
/// it outside [low : high], which 7.6.3.2 forbids and the clause names,
/// so that is refused by name.
pub fn reconstruct_vector(
    f_code: u32,
    motion_code: i32,
    motion_residual: u32,
    predictor: i32,
    mv_format: MvFormat,
    component: Component,
    structure: PictureStructure,
) -> Result<(i32, i32), VideoError> {
    if f_code == 0 || f_code > 9 {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "an f_code outside the range 1 through 9",
        });
    }
    if !(-16..=16).contains(&motion_code) {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a motion_code outside -16 through +16",
        });
    }
    // Bounded widening: f_code is refused above 9, so r_size is at most
    // 8 and f at most 256.
    let r_size = f_code - 1;
    let f = 1i32 << r_size;
    let high = 16 * f - 1;
    let low = -16 * f;
    let range = 32 * f;
    let overflow = || VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a motion vector reconstruction that overflows",
    };
    if !(low..=high).contains(&predictor) {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a motion vector predictor outside [low : high]",
        });
    }
    let delta = if f == 1 || motion_code == 0 {
        motion_code
    } else {
        // The residual is read here alone, and its r_size bits hold 0
        // through f - 1.
        let residual = i32::try_from(motion_residual).map_err(|_| overflow())?;
        if residual >= f {
            return Err(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a motion_residual outside 0 through f - 1",
            });
        }
        let magnitude = motion_code
            .checked_abs()
            .and_then(|abs| abs.checked_sub(1))
            .and_then(|scaled| scaled.checked_mul(f))
            .and_then(|scaled| scaled.checked_add(residual))
            .and_then(|scaled| scaled.checked_add(1));
        match magnitude {
            Some(value) if motion_code < 0 => value.checked_neg().ok_or_else(overflow)?,
            Some(value) => value,
            None => return Err(overflow()),
        }
    };
    let field_in_frame = mv_format == MvFormat::Field
        && component == Component::Vertical
        && structure == PictureStructure::Frame;
    let prediction = if field_in_frame {
        div_floor_2(predictor)
    } else {
        predictor
    };
    let mut vector = prediction.checked_add(delta).ok_or_else(overflow)?;
    if vector < low {
        vector = vector.checked_add(range).ok_or_else(overflow)?;
    }
    if vector > high {
        vector = vector.checked_sub(range).ok_or_else(overflow)?;
    }
    let updated = if field_in_frame {
        vector.checked_mul(2).ok_or_else(overflow)?
    } else {
        vector
    };
    if !(low..=high).contains(&updated) {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "an updated motion vector predictor outside [low : high]",
        });
    }
    Ok((vector, updated))
}

/// The parity of the field opposite `parity`.
fn opposite_parity(parity: FieldParity) -> FieldParity {
    match parity {
        FieldParity::Top => FieldParity::Bottom,
        FieldParity::Bottom => FieldParity::Top,
    }
}

/// Table 7-11's field distance `m[parity_ref][parity_pred]`, printed
/// p. 77, for the opposite-parity pair a dual-prime prediction combines.
///
/// For picture_structure 11, a frame picture, top_field_first 1 gives
/// `m[1][0]` = 1 and `m[0][1]` = 3, and top_field_first 0 swaps them. For
/// picture_structure 01, a top field picture, `m[1][0]` is 1. For
/// picture_structure 10, a bottom field picture, `m[0][1]` is 1. The
/// same-parity pair needs no distance, so the table defines nothing for
/// it and this function refuses it.
pub fn dual_prime_field_distance(
    structure: PictureStructure,
    top_field_first: bool,
    parity_ref: FieldParity,
    parity_pred: FieldParity,
) -> Result<i32, VideoError> {
    match (structure, parity_ref, parity_pred) {
        (PictureStructure::Frame, FieldParity::Bottom, FieldParity::Top) => {
            Ok(if top_field_first { 1 } else { 3 })
        }
        (PictureStructure::Frame, FieldParity::Top, FieldParity::Bottom) => {
            Ok(if top_field_first { 3 } else { 1 })
        }
        (PictureStructure::TopField, FieldParity::Bottom, FieldParity::Top) => Ok(1),
        (PictureStructure::BottomField, FieldParity::Top, FieldParity::Bottom) => Ok(1),
        _ => Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a dual-prime field distance the Table 7-11 does not define",
        }),
    }
}

/// Table 7-12's vertical shift `e[parity_ref][parity_pred]`, printed
/// p. 78: `e[0][1]` is +1 and `e[1][0]` is -1.
pub fn dual_prime_vertical_shift(
    parity_ref: FieldParity,
    parity_pred: FieldParity,
) -> Result<i32, VideoError> {
    match (parity_ref, parity_pred) {
        (FieldParity::Top, FieldParity::Bottom) => Ok(1),
        (FieldParity::Bottom, FieldParity::Top) => Ok(-1),
        _ => Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a dual-prime vertical shift the Table 7-12 does not define",
        }),
    }
}

/// 7.6.3.6's opposite-parity vector, derived from the encoded
/// `vector'[0][0]` and `dmvector[t]`:
///
/// ```text
/// vector'[r][0][0] = ((vector'[0][0][0] * m) // 2) + dmvector[0]
/// vector'[r][0][1] = ((vector'[0][0][1] * m) // 2) + e + dmvector[1]
/// ```
///
/// with m the Table 7-11 field distance and e the Table 7-12 vertical
/// shift. The differential is scaled as the clause says, by m through
/// the `// 2` of 4.1, and not passed through unchanged. `dmvector[t]`
/// takes only -1, 0 and +1, so a value outside that is refused, as is a
/// vector whose magnitude 7.6.3.1 could not have reconstructed: its
/// components stay in [low : high] with f at most 256, so past 4096 in
/// magnitude the scaling could only overflow.
pub fn dual_prime_opposite_vector(
    structure: PictureStructure,
    top_field_first: bool,
    parity_pred: FieldParity,
    vector: MotionVector,
    dmvector: MotionVector,
) -> Result<MotionVector, VideoError> {
    let overflow = || VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a dual-prime vector derivation that overflows",
    };
    for component in [vector.horizontal, vector.vertical] {
        let magnitude = component.checked_abs().ok_or_else(overflow)?;
        if magnitude > 4096 {
            return Err(overflow());
        }
    }
    for differential in [dmvector.horizontal, dmvector.vertical] {
        if !(-1..=1).contains(&differential) {
            return Err(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a dmvector outside -1, 0 and +1",
            });
        }
    }
    let parity_ref = opposite_parity(parity_pred);
    let m = dual_prime_field_distance(structure, top_field_first, parity_ref, parity_pred)?;
    let e = dual_prime_vertical_shift(parity_ref, parity_pred)?;
    let scaled_x = vector.horizontal.checked_mul(m).ok_or_else(overflow)?;
    let horizontal = round_half_away(scaled_x, Divisor::Two)?
        .checked_add(dmvector.horizontal)
        .ok_or_else(overflow)?;
    let scaled_y = vector.vertical.checked_mul(m).ok_or_else(overflow)?;
    let vertical = round_half_away(scaled_y, Divisor::Two)?
        .checked_add(e)
        .and_then(|shifted| shifted.checked_add(dmvector.vertical))
        .ok_or_else(overflow)?;
    Ok(MotionVector {
        horizontal,
        vertical,
    })
}

/// One field's dual-prime prediction, 7.6.7.4: the average, with the
/// `(a + b) // 2` of 4.1, of the same-parity prediction read with
/// `same_vector` from `same_parity` and the opposite-parity prediction
/// read with `opposite_vector` from `opposite_parity`. The block origin
/// is in field rows of the predicted field, as [`predict_block`]
/// documents.
///
/// Both vectors arrive already derived and scaled for the component, so
/// one function serves luminance and chrominance. For luminance,
/// `same_vector` is the encoded `vector'[0][0]` and `opposite_vector` is
/// [`dual_prime_opposite_vector`] of it. For chrominance, 7.6.3.7
/// scales every luminance vector, the derived `vector'[2]` and `vector'[3]`
/// of 7.6.3.6 included, so `same_vector` is [`chroma_vector`] of the
/// encoded vector and `opposite_vector` is [`chroma_vector`] of the
/// derived luminance vector. Deriving from the scaled chrominance
/// vector instead gives a different vector: in a 4:2:0 top field
/// picture, `vector'[0][0]` (0, 2) with dmvector (0, 1) derives (0, 1),
/// which scales to (0, 0), while the derivation of the scaled (0, 1) is
/// (0, 1).
#[allow(clippy::too_many_arguments)]
pub fn dual_prime_prediction(
    same_parity: &Plane<'_>,
    opposite_parity: &Plane<'_>,
    x0: usize,
    y0: usize,
    same_vector: MotionVector,
    opposite_vector: MotionVector,
    block_width: usize,
    block_height: usize,
    prediction: &mut [u8],
) -> Result<(), VideoError> {
    fill_block(x0, y0, block_width, block_height, prediction, |x, y| {
        let same = i32::from(predict_sample(same_parity, x, y, same_vector)?);
        let other = i32::from(predict_sample(opposite_parity, x, y, opposite_vector)?);
        sample_of(round_half_away(same + other, Divisor::Two)?)
    })
}

/// 7.6.3.7's chrominance scaling of a vector. 4:2:0 halves both
/// components, 4:2:2 halves only the horizontal and 4:4:4 leaves both
/// unchanged. The halving is 4.1's `/`, truncation toward zero, so a
/// component of -3 halves to -1 and not to -2. The divisor is the
/// literal 2, so it cannot be zero.
pub fn chroma_vector(vector: MotionVector, format: ChromaFormat) -> MotionVector {
    // 7.6.3.7: the horizontal component halves for 4:2:0 and 4:2:2 and the
    // vertical for 4:2:0 alone. 4:4:4 keeps both.
    let horizontal = match format {
        ChromaFormat::Chroma420 | ChromaFormat::Chroma422 => vector.horizontal / 2,
        ChromaFormat::Chroma444 => vector.horizontal,
    };
    let vertical = match format {
        ChromaFormat::Chroma420 => vector.vertical / 2,
        ChromaFormat::Chroma422 | ChromaFormat::Chroma444 => vector.vertical,
    };
    MotionVector {
        horizontal,
        vertical,
    }
}

/// 7.6.7's combining: 7.6.7.1's simple frame predictions, 7.6.7.2's
/// simple field predictions, 7.6.7.3's 16x8 regions and 7.6.7.4's dual
/// prime all average two predictions sample by sample with the
/// `(a + b) // 2` of 4.1, the same operator as the half-sample
/// interpolation, with no rounding rule of their own.
pub fn combine_predictions(
    first: &[u8],
    second: &[u8],
    prediction: &mut [u8],
) -> Result<(), VideoError> {
    if first.len() != second.len() {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "predictions to combine that differ in length",
        });
    }
    if prediction.len() < first.len() {
        return Err(small_prediction_buffer());
    }
    for (index, (&a, &b)) in first.iter().zip(second.iter()).enumerate() {
        let value = sample_of(round_half_away(i32::from(a) + i32::from(b), Divisor::Two)?)?;
        match prediction.get_mut(index) {
            Some(slot) => *slot = value,
            None => return Err(small_prediction_buffer()),
        }
    }
    Ok(())
}

/// 7.6.8's final add: `d[y][x] = f[y][x] + p[y][x]`, saturated to 0 to
/// 255. An uncoded block or a skipped macroblock has `f[y][x]` zero, so
/// the decoded samples are the prediction. An intra macroblock forms no
/// prediction, 7.6, so `p` is zero there, and the saturation is what
/// removes out-of-range values of `f`.
pub fn add_residual(
    prediction: &[u8],
    residual: &[i32],
    decoded: &mut [u8],
) -> Result<(), VideoError> {
    if prediction.len() != residual.len() || decoded.len() < prediction.len() {
        return Err(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a residual that does not match its prediction buffer",
        });
    }
    for (index, (&p, &f)) in prediction.iter().zip(residual.iter()).enumerate() {
        let sum = i32::from(p).checked_add(f).ok_or(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a residual the final add cannot sum",
        })?;
        let value = sample_of(sum.clamp(0, 255))?;
        match decoded.get_mut(index) {
            Some(slot) => *slot = value,
            None => return Err(small_prediction_buffer()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Divisor, div_floor_2, round_half_away};

    /// 4.1's `//` at the `i32` bounds, where the pre-widening form
    /// overflowed on the add and on the negation. Hand-computed:
    /// 2147483647 // 2 = 1073741823.5, away from zero, 1073741824, and
    /// -2147483648 // 2 = -1073741824 exactly. 2147483647 // 4 =
    /// 536870911.75 -> 536870912 and -2147483648 // 4 = -536870912
    /// exactly. -3 // 2 = -1.5 -> -2 and -5 // 4 = -1.25 -> -1, the
    /// negative halves and quarters of 4.1.
    #[test]
    fn round_half_away_holds_at_the_i32_bounds() {
        assert_eq!(round_half_away(i32::MAX, Divisor::Two), Ok(1_073_741_824));
        assert_eq!(round_half_away(i32::MIN, Divisor::Two), Ok(-1_073_741_824));
        assert_eq!(round_half_away(i32::MAX, Divisor::Four), Ok(536_870_912));
        assert_eq!(round_half_away(i32::MIN, Divisor::Four), Ok(-536_870_912));
        assert_eq!(round_half_away(-3, Divisor::Two), Ok(-2));
        assert_eq!(round_half_away(-5, Divisor::Four), Ok(-1));
        assert_eq!(round_half_away(-6, Divisor::Four), Ok(-2));
    }

    /// 4.1's `DIV` by 2, toward minus infinity, at both bounds and on
    /// the odd negatives where it parts from `/`: DIV(-5, 2) = -3,
    /// DIV(-1, 2) = -1, DIV(5, 2) = 2, DIV(-2147483648, 2) =
    /// -1073741824 and DIV(2147483647, 2) = 1073741823.
    #[test]
    fn div_floor_2_rounds_toward_minus_infinity() {
        assert_eq!(div_floor_2(-5), -3);
        assert_eq!(div_floor_2(-1), -1);
        assert_eq!(div_floor_2(5), 2);
        assert_eq!(div_floor_2(i32::MIN), -1_073_741_824);
        assert_eq!(div_floor_2(i32::MAX), 1_073_741_823);
    }
}
