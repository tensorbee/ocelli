use jxl_bitstream::{Bitstream, unpack_signed};
use jxl_coding::Decoder;
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_oxide_common::Bundle;

use crate::{FrameHeader, Result};

const MAX_NUM_SPLINES: usize = 1 << 24;
const MAX_NUM_CONTROL_POINTS: usize = 1 << 20;

/// Holds quantized splines
#[derive(Debug)]
pub struct Splines {
    pub quant_splines: Vec<QuantSpline>,
    pub quant_adjust: i32,
    _descriptor_charge: Option<AllocHandle>,
}

impl Bundle<&FrameHeader> for Splines {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, header: &FrameHeader) -> Result<Self> {
        Self::parse_with_workspace(bitstream, header, None)
    }
}

fn reserve_spline_entries<T>(
    count: usize,
    workspace: Option<&AllocTracker>,
) -> Result<(Option<AllocHandle>, Vec<T>)> {
    let charge = workspace
        .map(|tracker| tracker.alloc::<T>(count))
        .transpose()?;
    let mut entries = Vec::new();
    entries.try_reserve_exact(count)?;
    Ok((charge, entries))
}

impl Splines {
    pub(crate) fn parse_with_workspace(
        bitstream: &mut Bitstream,
        header: &FrameHeader,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let mut decoder = Decoder::parse_with_workspace(bitstream, 6, workspace)?;
        decoder.begin(bitstream)?;

        let num_splines = decoder.read_varint(bitstream, 2)? as usize;
        let num_pixels = (header.width as usize)
            .checked_mul(header.height as usize)
            .ok_or(jxl_bitstream::Error::ProfileConformance(
                "spline image size overflow",
            ))?;
        let max_num_splines = usize::min(MAX_NUM_SPLINES, num_pixels / 4);
        if num_splines >= max_num_splines {
            tracing::error!(num_splines, max_num_splines, "Too many splines");
            return Err(jxl_bitstream::Error::ProfileConformance("too many splines").into());
        }
        let num_splines = num_splines + 1;

        let (_start_charge, mut start_points) = reserve_spline_entries(num_splines, workspace)?;
        start_points.resize(num_splines, (0i64, 0i64));
        let mut prev_point = (
            decoder.read_varint(bitstream, 1)? as i64,
            decoder.read_varint(bitstream, 1)? as i64,
        );
        start_points[0] = prev_point;
        for next_point in &mut start_points[1..] {
            let x = decoder.read_varint(bitstream, 1)?;
            let y = decoder.read_varint(bitstream, 1)?;
            prev_point.0 += unpack_signed(x) as i64;
            prev_point.1 += unpack_signed(y) as i64;
            *next_point = prev_point;
        }

        let quant_adjust = unpack_signed(decoder.read_varint(bitstream, 0)?);

        let (descriptor_charge, mut splines) = reserve_spline_entries(num_splines, workspace)?;
        let mut acc_control_points = 0usize;
        for start_point in start_points {
            let spline = QuantSpline::parse(
                bitstream,
                QuantSplineParams {
                    start_point,
                    num_pixels,
                    decoder: &mut decoder,
                    acc_control_points,
                    workspace,
                },
            )?;

            acc_control_points += spline.quant_points.len();
            splines.push(spline);
        }

        decoder.finalize()?;

        Ok(Self {
            quant_adjust,
            quant_splines: splines,
            _descriptor_charge: descriptor_charge,
        })
    }
}

impl Splines {
    pub(crate) fn estimate_area(&self, base_correlation_xb: Option<(f32, f32)>) -> u64 {
        let base_correlation_xb = base_correlation_xb.unwrap_or((0.0, 1.0));
        let corr_x = base_correlation_xb.0.abs().ceil() as u64;
        let corr_b = base_correlation_xb.1.abs().ceil() as u64;
        let quant_adjust = self.quant_adjust;
        let mut total_area = 0u64;

        for quant_spline in &self.quant_splines {
            let log_color = {
                let mut color_xyb = quant_spline.xyb_dct.map(|quant_color_dct| -> u64 {
                    quant_color_dct
                        .into_iter()
                        .map(|q| div_ceil_qa(q.unsigned_abs(), quant_adjust))
                        .fold(0, u64::saturating_add)
                });

                color_xyb[0] = color_xyb[0].saturating_add(corr_x.saturating_mul(color_xyb[1]));
                color_xyb[2] = color_xyb[2].saturating_add(corr_b.saturating_mul(color_xyb[1]));
                log2_ceil(color_xyb.into_iter().max().unwrap().saturating_add(1)) as u64
            };

            let mut width_estimate = 0u64;
            for quant_sigma_dct in quant_spline.sigma_dct {
                let quant_sigma_dct = quant_sigma_dct.unsigned_abs();
                let weight = 1 + div_ceil_qa(quant_sigma_dct, quant_adjust);
                width_estimate = width_estimate
                    .saturating_add(weight.saturating_mul(weight).saturating_mul(log_color));
            }

            total_area = total_area
                .saturating_add(width_estimate.saturating_mul(quant_spline.manhattan_distance));
        }

        total_area
    }
}

#[inline]
fn log2_ceil(x: u64) -> u32 {
    u64::BITS - x.saturating_sub(1).leading_zeros()
}

#[inline]
fn div_ceil_qa(dividend: u32, quant_adjust: i32) -> u64 {
    let dividend = dividend as u64;
    if quant_adjust >= 0 {
        let quant_adjust = quant_adjust as u64;
        (8 * dividend + 7 + quant_adjust) / (8 + quant_adjust)
    } else {
        let abs_quant_adjust = u64::from(quant_adjust.unsigned_abs());
        dividend + (dividend * abs_quant_adjust).div_ceil(8)
    }
}

struct QuantSplineParams<'d> {
    start_point: (i64, i64),
    num_pixels: usize,
    decoder: &'d mut Decoder,
    acc_control_points: usize,
    workspace: Option<&'d AllocTracker>,
}

/// Holds delta-endcoded control points coordinates (without starting point) and quantized DCT32 coefficients
#[derive(Debug, Default)]
pub struct QuantSpline {
    pub quant_points: Vec<(i64, i64)>,
    pub manhattan_distance: u64,
    pub xyb_dct: [[i32; 32]; 3],
    pub sigma_dct: [i32; 32],
    _point_charge: Option<AllocHandle>,
}

impl Clone for QuantSpline {
    fn clone(&self) -> Self {
        Self {
            quant_points: self.quant_points.clone(),
            manhattan_distance: self.manhattan_distance,
            xyb_dct: self.xyb_dct,
            sigma_dct: self.sigma_dct,
            _point_charge: None,
        }
    }
}

impl Bundle<QuantSplineParams<'_>> for QuantSpline {
    type Error = crate::Error;

    fn parse(
        bitstream: &mut Bitstream,
        params: QuantSplineParams<'_>,
    ) -> std::result::Result<Self, Self::Error> {
        let QuantSplineParams {
            start_point,
            num_pixels,
            decoder,
            acc_control_points,
            workspace,
        } = params;

        let num_points = decoder.read_varint(bitstream, 3)? as usize;
        let max_num_points = usize::min(MAX_NUM_CONTROL_POINTS, num_pixels / 2);
        if max_num_points
            .checked_sub(acc_control_points)
            .is_none_or(|remaining| num_points > remaining)
        {
            tracing::error!(num_points, max_num_points, "Too many spline points");
            return Err(jxl_bitstream::Error::ProfileConformance("too many spline points").into());
        }

        let (point_charge, mut quant_points) = reserve_spline_entries(1 + num_points, workspace)?;
        let mut cur_value = start_point;
        let mut cur_delta = (0, 0);
        let mut manhattan_distance = 0u64;
        quant_points.push(cur_value);
        for _ in 0..num_points {
            let prev_value = cur_value;
            let delta_x = unpack_signed(decoder.read_varint(bitstream, 4)?) as i64;
            let delta_y = unpack_signed(decoder.read_varint(bitstream, 4)?) as i64;

            cur_delta.0 += delta_x;
            cur_delta.1 += delta_y;
            manhattan_distance = manhattan_distance
                .saturating_add(cur_delta.0.unsigned_abs())
                .saturating_add(cur_delta.1.unsigned_abs());
            cur_value.0 = cur_value.0.checked_add(cur_delta.0).ok_or(
                jxl_bitstream::Error::ValidationFailed("control point overflowed"),
            )?;
            cur_value.1 = cur_value.1.checked_add(cur_delta.1).ok_or(
                jxl_bitstream::Error::ValidationFailed("control point overflowed"),
            )?;
            if cur_value == prev_value {
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "two consecutive control points have the same value",
                )
                .into());
            }
            quant_points.push(cur_value);
        }

        let mut xyb_dct = [[0; 32]; 3];
        for color_dct in &mut xyb_dct {
            for i in color_dct {
                *i = unpack_signed(decoder.read_varint(bitstream, 5)?);
            }
        }

        let mut sigma_dct = [0; 32];
        for i in &mut sigma_dct {
            *i = unpack_signed(decoder.read_varint(bitstream, 5)?);
        }

        Ok(Self {
            quant_points,
            manhattan_distance,
            xyb_dct,
            sigma_dct,
            _point_charge: point_charge,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{AllocTracker, QuantSpline, Splines, reserve_spline_entries};

    #[test]
    fn spline_point_storage_stays_charged_with_its_descriptor() {
        let bytes = size_of::<QuantSpline>() + 2 * size_of::<(i64, i64)>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        let (descriptor_charge, mut quant_splines) =
            reserve_spline_entries::<QuantSpline>(1, Some(&workspace)).unwrap();
        assert!(reserve_spline_entries::<(i64, i64)>(2, Some(&workspace)).is_err());
        workspace.expand_limit(1);

        let (point_charge, mut quant_points) = reserve_spline_entries(2, Some(&workspace)).unwrap();
        quant_points.extend([(1, 2), (3, 4)]);
        quant_splines.push(QuantSpline {
            quant_points,
            manhattan_distance: 4,
            _point_charge: point_charge,
            ..QuantSpline::default()
        });
        let splines = Splines {
            quant_splines,
            quant_adjust: 0,
            _descriptor_charge: descriptor_charge,
        };
        assert_eq!(splines.quant_splines[0].quant_points[1], (3, 4));
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(splines);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }
}
