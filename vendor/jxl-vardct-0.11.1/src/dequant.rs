use jxl_bitstream::Bitstream;
use jxl_grid::{AlignedGrid, AllocHandle, AllocTracker};
use jxl_modular::{Modular, ModularChannelInfo, ModularChannelParams, ModularParams};
use jxl_oxide_common::Bundle;

use crate::{Result, TransformType};

const DCT_PARAM_COUNT_BITS: usize = 4;
const MAX_DCT_BANDS: usize = 1 << DCT_PARAM_COUNT_BITS;
const FIXED_RASTER_SAMPLES: usize = 8 * 8;

#[derive(Debug)]
struct DequantMatrixParams {
    dct_select: TransformType,
    encoding: DequantMatrixParamsEncoding,
}

fn matrix_sample_count(width: u32, height: u32) -> Option<usize> {
    (width as usize).checked_mul(height as usize)
}

fn fixed_raster_matrix(initial_weight: f32) -> Result<Vec<f32>> {
    let mut weights = Vec::new();
    weights
        .try_reserve_exact(FIXED_RASTER_SAMPLES)
        .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
    weights.resize(FIXED_RASTER_SAMPLES, initial_weight);
    Ok(weights)
}

#[derive(Debug)]
struct InlineDctParameters {
    count: usize,
    lanes: [[f32; MAX_DCT_BANDS]; 3],
}

impl InlineDctParameters {
    fn from_defaults(values: [[f32; 4]; 3]) -> Self {
        let mut lanes = [[0.0f32; MAX_DCT_BANDS]; 3];
        for (lane, values) in lanes.iter_mut().zip(values) {
            lane[..values.len()].copy_from_slice(&values);
        }
        Self { count: 4, lanes }
    }

    fn parse(bitstream: &mut Bitstream) -> Result<Self> {
        let count = bitstream.read_bits(DCT_PARAM_COUNT_BITS)? as usize + 1;
        let mut lanes = [[0.0f32; MAX_DCT_BANDS]; 3];
        for lane in &mut lanes {
            read_dct_parameter_lane(bitstream, &mut lane[..count])?;
        }
        Ok(Self { count, lanes })
    }
}

fn read_dct_parameter_lane(bitstream: &mut Bitstream, lane: &mut [f32]) -> Result<()> {
    for value in lane.iter_mut() {
        *value = bitstream.read_f16_as_f32()?;
    }
    lane[0] *= 64.0;
    Ok(())
}

#[derive(Debug)]
struct OwnedDctParameters {
    coefficients: Vec<f32>,
    _charge: Option<AllocHandle>,
}

impl OwnedDctParameters {
    fn allocate(count: usize, workspace: Option<&AllocTracker>) -> Result<Self> {
        let samples = count * 3;
        let charge = workspace
            .map(|tracker| tracker.alloc::<f32>(samples))
            .transpose()?;
        let mut coefficients = Vec::new();
        coefficients
            .try_reserve_exact(samples)
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        coefficients.resize(samples, 0.0);
        Ok(Self {
            coefficients,
            _charge: charge,
        })
    }

    fn from_defaults<const N: usize>(
        values: [[f32; N]; 3],
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let mut parameters = Self::allocate(N, workspace)?;
        for (lane, values) in parameters.coefficients.chunks_exact_mut(N).zip(values) {
            lane.copy_from_slice(&values);
        }
        Ok(parameters)
    }

    fn parse(bitstream: &mut Bitstream, workspace: Option<&AllocTracker>) -> Result<Self> {
        let count = bitstream.read_bits(DCT_PARAM_COUNT_BITS)? as usize + 1;
        let mut parameters = Self::allocate(count, workspace)?;
        for lane in parameters.coefficients.chunks_exact_mut(count) {
            read_dct_parameter_lane(bitstream, lane)?;
        }
        Ok(parameters)
    }

    fn lanes(&self) -> std::slice::ChunksExact<'_, f32> {
        self.coefficients.chunks_exact(self.coefficients.len() / 3)
    }
}

#[derive(Debug)]
enum DequantMatrixParamsEncoding {
    Hornuss([[f32; 3]; 3]),
    Dct2([[f32; 6]; 3]),
    Dct4 {
        params: [[f32; 2]; 3],
        dct_params: InlineDctParameters,
    },
    Dct4x8 {
        params: [[f32; 1]; 3],
        dct_params: InlineDctParameters,
    },
    Afv {
        params: [[f32; 9]; 3],
        dct_params: OwnedDctParameters,
        dct4x4_params: OwnedDctParameters,
    },
    Dct(OwnedDctParameters),
    Raw {
        denominator: f32,
        params: Modular<i32>,
        channel_storage: Option<(AllocHandle, AllocHandle)>,
    },
}

impl DequantMatrixParamsEncoding {
    #[rustfmt::skip]
    const SEQ_A: [f32; 7] = [-1.025, -0.78, -0.65012, -0.19041574, -0.20819396, -0.421064, -0.32733846];
    #[rustfmt::skip]
    const SEQ_B: [f32; 7] = [-0.30419582, -0.36330363, -0.3566038, -0.34430745, -0.33699593, -0.30180866, -0.27321684];
    const SEQ_C: [f32; 7] = [-1.2, -1.2, -0.8, -0.7, -0.7, -0.4, -0.5];
    const DCT4X8_PARAMS: [[f32; 4]; 3] = [
        [2198.0505, -0.96269625, -0.7619425, -0.65511405],
        [764.36554, -0.926302, -0.967523, -0.2784529],
        [527.10754, -1.4594386, -1.4500821, -1.5843723],
    ];
    const DCT4_PARAMS: [[f32; 4]; 3] = [
        [2200.0, 0.0, 0.0, 0.0],
        [392.0, 0.0, 0.0, 0.0],
        [112.0, -0.25, -0.25, -0.5],
    ];

    fn make_dct_param_common_seq(
        a: f32,
        b: f32,
        c: f32,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        const COUNT: usize = 1 + DequantMatrixParamsEncoding::SEQ_A.len();
        let mut parameters = OwnedDctParameters::allocate(COUNT, workspace)?;
        let sequences = [Self::SEQ_A, Self::SEQ_B, Self::SEQ_C];
        let lanes = parameters.coefficients.chunks_exact_mut(COUNT);
        for (lane, (first, remaining)) in lanes.zip([a, b, c].into_iter().zip(sequences)) {
            lane[0] = first;
            lane[1..].copy_from_slice(&remaining);
        }
        Ok(Self::Dct(parameters))
    }

    #[rustfmt::skip]
    fn default_with(dct_select: TransformType, workspace: Option<&AllocTracker>) -> Result<Self> {
        use TransformType::*;

        Ok(match dct_select {
            Dct8 => Self::Dct(OwnedDctParameters::from_defaults([
                [3150.0, 0.0, -0.4, -0.4, -0.4, -2.0],
                [560.0, 0.0, -0.3, -0.3, -0.3, -0.3],
                [512.0, -2.0, -1.0, 0.0, -1.0, -2.0],
            ], workspace)?),
            Hornuss => Self::Hornuss([
                [280.0, 3160.0, 3160.0],
                [60.0, 864.0, 864.0],
                [18.0, 200.0, 200.0],
            ]),
            Dct2 => Self::Dct2([
                [3840.0, 2560.0, 1280.0, 640.0, 480.0, 300.0],
                [960.0, 640.0, 320.0, 180.0, 140.0, 120.0],
                [640.0, 320.0, 128.0, 64.0, 32.0, 16.0],
            ]),
            Dct4 => Self::Dct4 {
                params: [[1.0; 2]; 3],
                dct_params: InlineDctParameters::from_defaults(Self::DCT4_PARAMS),
            },
            Dct16 => Self::Dct(OwnedDctParameters::from_defaults([
                [8996.873, -1.3000778, -0.4942453, -0.43909377, -0.6350102, -0.9017726, -1.6162099],
                [3191.4836, -0.67424583, -0.80745816, -0.4492584, -0.3586544, -0.3132239, -0.37615025],
                [1157.504, -2.0531423, -1.4, -0.5068713, -0.4270873, -1.4856834, -4.920914],
            ], workspace)?),
            Dct32 => Self::Dct(OwnedDctParameters::from_defaults([
                [15718.408, -1.025, -0.98, -0.9012, -0.4, -0.48819396, -0.421064, -0.27],
                [7305.7637, -0.8041958, -0.76330364, -0.5566038, -0.49785304, -0.43699592, -0.40180868, -0.27321684],
                [3803.5317, -3.0607336, -2.041327, -2.023565, -0.54953897, -0.4, -0.4, -0.3],
            ], workspace)?),
            Dct8x16 | Dct16x8 => Self::Dct(OwnedDctParameters::from_defaults([
                [7240.7734, -0.7, -0.7, -0.2, -0.2, -0.2, -0.5],
                [1448.1547, -0.5, -0.5, -0.5, -0.2, -0.2, -0.2],
                [506.85413, -1.4, -0.2, -0.5, -0.5, -1.5, -3.6],
            ], workspace)?),
            Dct8x32 | Dct32x8 => Self::Dct(OwnedDctParameters::from_defaults([
                [16283.249, -1.7812846, -1.6309059, -1.0382179, -0.85, -0.7, -0.9, -1.2360638],
                [5089.1577, -0.3200494, -0.3536285, -0.3034, -0.61, -0.5, -0.5, -0.6],
                [3397.7761, -0.32132736, -0.3450762, -0.7034, -0.9, -1.0, -1.0, -1.1754606],
            ], workspace)?),
            Dct16x32 | Dct32x16 => Self::Dct(OwnedDctParameters::from_defaults([
                [13844.971, -0.971138, -0.658, -0.42026, -0.22712, -0.2206, -0.226, -0.6],
                [4798.964, -0.6112531, -0.8377079, -0.7901486, -0.26927274, -0.38272768, -0.22924222, -0.20719099],
                [1807.2369, -1.2, -1.2, -0.7, -0.7, -0.7, -0.4, -0.5],
            ], workspace)?),
            Dct4x8 | Dct8x4 => Self::Dct4x8 {
                params: [[1.0]; 3],
                dct_params: InlineDctParameters::from_defaults(Self::DCT4X8_PARAMS),
            },
            Afv0 | Afv1 | Afv2 | Afv3 => Self::Afv {
                params: [
                    [3072.0, 3072.0, 256.0, 256.0, 256.0, 414.0, 0.0, 0.0, 0.0],
                    [1024.0, 1024.0, 50.0, 50.0, 50.0, 58.0, 0.0, 0.0, 0.0],
                    [384.0, 384.0, 12.0, 12.0, 12.0, 22.0, -0.25, -0.25, -0.25],
                ],
                dct_params: OwnedDctParameters::from_defaults(Self::DCT4X8_PARAMS, workspace)?,
                dct4x4_params: OwnedDctParameters::from_defaults(Self::DCT4_PARAMS, workspace)?,
            },
            Dct64 => Self::make_dct_param_common_seq(23966.166, 8380.191, 4493.024, workspace)?,
            Dct32x64 | Dct64x32 => Self::make_dct_param_common_seq(15358.898, 5597.3604, 2919.9617, workspace)?,
            Dct128 => Self::make_dct_param_common_seq(47932.332, 16760.383, 8986.048, workspace)?,
            Dct64x128 | Dct128x64 => {
                Self::make_dct_param_common_seq(30717.797, 11194.721, 5839.9233, workspace)?
            }
            Dct256 => Self::make_dct_param_common_seq(95864.664, 33520.766, 17972.096, workspace)?,
            Dct128x256 | Dct256x128 => {
                Self::make_dct_param_common_seq(61435.594, 24209.441, 12979.847, workspace)?
            }
        })
    }
}

impl DequantMatrixParams {
    fn default_with(dct_select: TransformType, workspace: Option<&AllocTracker>) -> Result<Self> {
        Ok(Self {
            dct_select,
            encoding: DequantMatrixParamsEncoding::default_with(dct_select, workspace)?,
        })
    }

    fn into_matrix(self) -> Result<[Vec<f32>; 3]> {
        use DequantMatrixParamsEncoding::*;

        fn interpolate(pos: f32, max: f32, bands: &[f32]) -> f32 {
            let len = bands.len();
            assert!(len > 0);
            assert!(pos >= 0.0);
            assert!(max > 0.0);

            if let &[val] = bands {
                return val;
            }

            let scaled_pos = pos * (len - 1) as f32 / max;
            let scaled_index = scaled_pos as usize; // scaled_pos >= 0.0
            let frac_index = scaled_pos - scaled_index as f32;

            let a = bands[scaled_index];
            let b = bands[scaled_index + 1];
            a * (b / a).powf(frac_index)
        }

        fn mult(x: f32) -> f32 {
            if x > 0.0 { 1.0 + x } else { 1.0 / (1.0 - x) }
        }

        fn dct_bands(params: &[f32]) -> Result<[f32; MAX_DCT_BANDS]> {
            let mut storage = [0.0f32; MAX_DCT_BANDS];
            let bands = match params.len() {
                1..=MAX_DCT_BANDS => &mut storage[..params.len()],
                _ => {
                    return Err(jxl_bitstream::Error::ProfileConformance(
                        "DCT dequant matrix band count outside profile",
                    )
                    .into());
                }
            };
            let mut last_band = params[0];
            bands[0] = last_band;
            for (slot, &val) in bands[1..].iter_mut().zip(&params[1..]) {
                let band = last_band * mult(val);
                if band <= 0.0 {
                    tracing::error!(band, "DCT dequant matrix: band <= 0");
                    return Err(jxl_bitstream::Error::ValidationFailed(
                        "DCT dequant matrix: band <= 0",
                    )
                    .into());
                }
                *slot = band;
                last_band = band;
            }

            Ok(storage)
        }

        fn fill_dct_weights(bands: &[f32], width: u32, height: u32, weights: &mut [f32]) {
            for (y, row) in weights.chunks_exact_mut(width as usize).enumerate() {
                for (x, weight) in row.iter_mut().enumerate() {
                    let dx = x as f32 / (width - 1) as f32;
                    let dy = y as f32 / (height - 1) as f32;
                    let distance = (dx * dx + dy * dy).sqrt();
                    *weight = interpolate(distance, std::f32::consts::SQRT_2 + 1e-6, bands);
                }
            }
        }

        fn dct_quant_weights(params: &[f32], width: u32, height: u32) -> Result<Vec<f32>> {
            let bands = dct_bands(params)?;
            let values = matrix_sample_count(width, height).ok_or(
                jxl_bitstream::Error::ProfileConformance("DCT dequant matrix size overflow"),
            )?;
            let mut ret = Vec::new();
            ret.try_reserve_exact(values)
                .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
            ret.resize(values, 0.0);
            fill_dct_weights(&bands[..params.len()], width, height, &mut ret);
            Ok(ret)
        }

        let dct_select = self.dct_select;
        let need_recip = !matches!(self.encoding, Raw { .. });
        let mut weights = match self.encoding {
            Dct(dct_params) => {
                let (width, height) = dct_select.dequant_matrix_size();
                let mut weights = [Vec::new(), Vec::new(), Vec::new()];
                for (weights, lane) in weights.iter_mut().zip(dct_params.lanes()) {
                    *weights = dct_quant_weights(lane, width, height)?;
                }
                weights
            }
            Hornuss(params) => {
                let mut matrices = [Vec::new(), Vec::new(), Vec::new()];
                for (weights, params) in matrices.iter_mut().zip(params) {
                    *weights = fixed_raster_matrix(params[0])?;
                    weights[0] = 1.0;
                    weights[1] = params[1];
                    weights[8] = params[1];
                    weights[9] = params[2];
                }
                matrices
            }
            Dct2(params) => {
                let mut matrices = [Vec::new(), Vec::new(), Vec::new()];
                for (weights, params) in matrices.iter_mut().zip(params) {
                    *weights = fixed_raster_matrix(0.0)?;
                    weights[0] = 1.0;
                    for (idx, val) in params.into_iter().enumerate() {
                        let shift = idx / 2;
                        let dim = 1usize << shift;
                        if idx % 2 == 0 {
                            for y in 0..dim {
                                for x in dim..dim * 2 {
                                    weights[y * 8 + x] = val;
                                    weights[x * 8 + y] = val;
                                }
                            }
                        } else {
                            for y in dim..dim * 2 {
                                for x in dim..dim * 2 {
                                    weights[y * 8 + x] = val;
                                }
                            }
                        }
                    }
                }
                matrices
            }
            Dct4 { params, dct_params } => {
                let mut ret = [Vec::new(), Vec::new(), Vec::new()];
                let count = dct_params.count;
                for (ret, (params, lane)) in
                    ret.iter_mut().zip(params.into_iter().zip(&dct_params.lanes))
                {
                    let bands = dct_bands(&lane[..count])?;
                    let mut mat = [0.0f32; 4 * 4];
                    fill_dct_weights(&bands[..count], 4, 4, &mut mat);
                    *ret = fixed_raster_matrix(0.0)?;
                    for y in 0..4 {
                        for x in 0..4 {
                            ret[y * 16 + x * 2] = mat[y * 4 + x];
                            ret[y * 16 + x * 2 + 1] = mat[y * 4 + x];
                            ret[(y * 2 + 1) * 8 + x * 2] = mat[y * 4 + x];
                            ret[(y * 2 + 1) * 8 + x * 2 + 1] = mat[y * 4 + x];
                        }
                    }
                    ret[1] /= params[0];
                    ret[8] /= params[0];
                    ret[9] /= params[1];
                }
                ret
            }
            Dct4x8 { params, dct_params } => {
                let mut ret = [Vec::new(), Vec::new(), Vec::new()];
                let InlineDctParameters { count, lanes } = dct_params;
                for (ret, (params, dct_params)) in
                    ret.iter_mut().zip(params.into_iter().zip(lanes))
                {
                    let bands = dct_bands(&dct_params[..count])?;
                    let mut mat = [0.0f32; 8 * 4];
                    fill_dct_weights(&bands[..count], 8, 4, &mut mat);
                    *ret = fixed_raster_matrix(0.0)?;
                    for (row, duplicate) in mat.chunks_exact(8).zip(ret.chunks_exact_mut(16)) {
                        let (first, second) = duplicate.split_at_mut(8);
                        first.copy_from_slice(row);
                        second.copy_from_slice(row);
                    }
                    ret[8] /= params[0];
                }
                ret
            }
            Afv {
                params,
                dct_params,
                dct4x4_params,
            } => {
                const FREQS: [f32; 16] = [
                    0.0, 0.0, 0.8517779, 5.3777843, 0.0, 0.0, 4.734748, 5.4492455, 1.659827, 4.0,
                    7.275749, 10.423227, 2.6629324, 7.6306577, 8.962389, 12.971662,
                ];
                const FREQ_LO: f32 = FREQS[2];
                const FREQ_HI: f32 = FREQS[15];

                let mut ret = [Vec::new(), Vec::new(), Vec::new()];
                for (ret, ((params, dct_params), dct4x4_params)) in ret
                    .iter_mut()
                    .zip(
                        params.into_iter().zip(dct_params.lanes()).zip(dct4x4_params.lanes()),
                    )
                {
                    let mut weights_4x8 = [0.0f32; 8 * 4];
                    let mut weights_4x4 = [0.0f32; 4 * 4];
                    {
                        let bands = dct_bands(dct_params)?;
                        fill_dct_weights(&bands[..dct_params.len()], 8, 4, &mut weights_4x8);
                    }
                    {
                        let bands = dct_bands(dct4x4_params)?;
                        fill_dct_weights(&bands[..dct4x4_params.len()], 4, 4, &mut weights_4x4);
                    }
                    let mut bands = [params[5], 0.0, 0.0, 0.0];
                    let mut prev_band = bands[0];
                    for (band, &param) in bands[1..].iter_mut().zip(&params[6..]) {
                        *band = prev_band * mult(param);
                        prev_band = *band;
                    }

                    *ret = fixed_raster_matrix(0.0)?;
                    for y in 0..4 {
                        for x in 0..4 {
                            ret[16 * y + 2 * x] = match (x, y) {
                                (0, 0) => 1.0,
                                (0, 1) => params[2],
                                (1, 0) => params[3],
                                (1, 1) => params[4],
                                (x, y) => interpolate(
                                    FREQS[y * 4 + x] - FREQ_LO,
                                    FREQ_HI - FREQ_LO + 1e-6,
                                    &bands,
                                ),
                            };
                        }
                    }

                    let weights_4x8 = weights_4x8.chunks_exact(8);
                    let weights_4x4 = weights_4x4.chunks_exact(4);
                    for (y, ((rows, weights_8), weights_4)) in ret
                        .chunks_exact_mut(16)
                        .zip(weights_4x8)
                        .zip(weights_4x4)
                        .enumerate()
                    {
                        let (row0, row1) = rows.split_at_mut(8);
                        for (x, (w, &dct_weight)) in row1.iter_mut().zip(weights_8).enumerate() {
                            *w = if y == 0 && x == 0 {
                                params[0]
                            } else {
                                dct_weight
                            };
                        }
                        for (x, (pair, &dct_weight)) in
                            row0.chunks_exact_mut(2).zip(weights_4).enumerate()
                        {
                            pair[1] = if y == 0 && x == 0 {
                                params[1]
                            } else {
                                dct_weight
                            };
                        }
                    }
                }
                ret
            }
            Raw {
                denominator,
                params,
                channel_storage,
            } => {
                let (width, height) = dct_select.dequant_matrix_size();
                let samples = matrix_sample_count(width, height).ok_or(
                    jxl_bitstream::Error::ProfileConformance("raw dequant matrix size overflow"),
                )?;
                let (info_charge, _grid_descriptor_charge) = channel_storage.unzip();
                let channel_data = params
                    .into_image()
                    .ok_or(jxl_bitstream::Error::ValidationFailed(
                        "raw dequant image is missing",
                    ))?
                    .into_image_channels();
                drop(info_charge);
                let mut raw_weights = [Vec::new(), Vec::new(), Vec::new()];
                if channel_data.len() != raw_weights.len() {
                    return Err(jxl_bitstream::Error::ValidationFailed(
                        "raw dequant channel count differs",
                    )
                    .into());
                }
                for (channel, weights) in channel_data.iter().zip(&mut raw_weights) {
                    weights.try_reserve_exact(samples).map_err(|_| {
                        jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into())
                    })?;
                    weights.resize(samples, 0.0f32);
                    for (sample, weight) in channel.buf().iter().zip(weights) {
                        *weight = *sample as f32 * denominator;
                    }
                }
                raw_weights
            }
        };

        if need_recip {
            for w in weights.iter_mut().flatten() {
                *w = 1.0 / *w;
            }
        }

        for w in weights.iter().flatten() {
            if *w >= 1e8 || *w <= 0.0 {
                tracing::error!(w, "Dequant matrix has too large or non-positive element");
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "Dequant matrix has too large or non-positive element",
                )
                .into());
            }
        }

        Ok(weights)
    }
}

/// Parameters for decoding `DequantMatrixSet`.
#[derive(Debug, Copy, Clone)]
pub struct DequantMatrixSetParams<'a, 'pool, 'tracker> {
    dct_select: TransformType,
    bit_depth: u32,
    stream_index: u32,
    global_ma_config: Option<&'a jxl_modular::MaConfig>,
    tracker: Option<&'tracker AllocTracker>,
    workspace: Option<&'tracker AllocTracker>,
    pool: &'pool jxl_threadpool::JxlThreadPool,
}

impl<'a, 'pool, 'tracker> DequantMatrixSetParams<'a, 'pool, 'tracker> {
    /// Create a new `DequantMatrixSetParams` with the given information.
    ///
    /// `num_lf_groups` is used to compute the stream index for Modular images.
    pub fn new(
        bit_depth: u32,
        num_lf_groups: u32,
        global_ma_config: Option<&'a jxl_modular::MaConfig>,
        tracker: Option<&'tracker AllocTracker>,
        pool: &'pool jxl_threadpool::JxlThreadPool,
    ) -> Self {
        Self {
            dct_select: TransformType::Dct8,
            bit_depth,
            stream_index: 1 + num_lf_groups * 3,
            global_ma_config,
            tracker,
            workspace: None,
            pool,
        }
    }

    /// Charge matrix descriptors and retained copies to the reconstruction workspace.
    pub fn with_workspace(mut self, workspace: Option<&'tracker AllocTracker>) -> Self {
        self.workspace = workspace;
        self
    }
}

impl Bundle<DequantMatrixSetParams<'_, '_, '_>> for DequantMatrixParams {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: DequantMatrixSetParams) -> Result<Self> {
        use DequantMatrixParamsEncoding::*;

        let span = tracing::span!(
            tracing::Level::TRACE,
            "DequantMatrixParams::parse",
            dct_select = format_args!("{:?}", params.dct_select),
        );
        let _guard = span.enter();

        fn read_fixed<const N: usize>(bitstream: &mut Bitstream) -> Result<[[f32; N]; 3]> {
            let mut out = [[0.0f32; N]; 3];
            for val in out.iter_mut().flatten() {
                *val = bitstream.read_f16_as_f32()?;
            }
            Ok(out)
        }

        let DequantMatrixSetParams {
            dct_select,
            bit_depth,
            stream_index,
            global_ma_config,
            tracker,
            workspace,
            pool,
        } = params;

        let encoding_mode = bitstream.read_bits(3)?;
        if encoding_mode != 0 {
            tracing::debug!(
                dct_select = format_args!("{:?}", dct_select),
                bit_depth,
                stream_index,
                encoding_mode,
                "Reading dequant matrix params"
            );
        }

        if (1..=5).contains(&encoding_mode)
            && !matches!(
                dct_select.dequant_matrix_param_index(),
                0 | 1 | 2 | 3 | 9 | 10
            )
        {
            tracing::error!(
                ?dct_select,
                encoding_mode,
                "Invalid encoding mode for DctSelect value"
            );
            return Err(jxl_bitstream::Error::ValidationFailed(
                "invalid encoding mode for DctSelect value",
            )
            .into());
        }

        let encoding = match encoding_mode {
            0 => DequantMatrixParamsEncoding::default_with(dct_select, workspace)?,
            1 => Hornuss(read_fixed(bitstream)?),
            2 => Dct2(read_fixed(bitstream)?),
            3 => Dct4 {
                params: read_fixed(bitstream)?,
                dct_params: InlineDctParameters::parse(bitstream)?,
            },
            4 => Dct4x8 {
                params: read_fixed(bitstream)?,
                dct_params: InlineDctParameters::parse(bitstream)?,
            },
            5 => {
                let mut params = read_fixed::<9>(bitstream)?;
                for params in &mut params {
                    for param in &mut params[..6] {
                        *param *= 64.0;
                    }
                }

                Afv {
                    params,
                    dct_params: OwnedDctParameters::parse(bitstream, workspace)?,
                    dct4x4_params: OwnedDctParameters::parse(bitstream, workspace)?,
                }
            }
            6 => Dct(OwnedDctParameters::parse(bitstream, workspace)?),
            7 => {
                let (width, height) = dct_select.dequant_matrix_size();

                let denominator = bitstream.read_f16_as_f32()?;
                const CHANNELS: usize = 3;
                let channel_storage = workspace
                    .map(|tracker| {
                        Ok::<_, jxl_grid::OutOfMemory>((
                            tracker.alloc::<ModularChannelInfo>(CHANNELS)?,
                            tracker.alloc::<AlignedGrid<i32>>(CHANNELS)?,
                        ))
                    })
                    .transpose()?;
                let mut params = {
                    let _channel_params_charge = workspace
                        .map(|tracker| tracker.alloc::<ModularChannelParams>(CHANNELS))
                        .transpose()?;
                    let mut channels = Vec::new();
                    channels.try_reserve_exact(CHANNELS).map_err(|_| {
                        jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into())
                    })?;
                    channels.resize_with(CHANNELS, || ModularChannelParams::new(width, height));
                    let modular_params = ModularParams::with_channels(
                        256,
                        bit_depth,
                        channels,
                        global_ma_config,
                        tracker,
                    );
                    Modular::parse_with_workspace(bitstream, modular_params, workspace)?
                };
                let image = params.image_mut().unwrap();
                let mut subimage = image.prepare_subimage_with_workspace(workspace)?;
                subimage.decode_with_workspace(bitstream, stream_index, false, workspace)?;
                subimage.finish_with_workspace(pool, workspace)?;

                Raw {
                    denominator,
                    params,
                    channel_storage,
                }
            }
            _ => unreachable!(),
        };

        Ok(Self {
            dct_select,
            encoding,
        })
    }
}

/// A set of dequantization matrices.
#[derive(Debug)]
pub struct DequantMatrixSet {
    matrices: Vec<[Vec<f32>; 3]>,
    matrices_tr: Vec<[Vec<f32>; 3]>,
    jpeg_matrices: Vec<Vec<i32>>,
    _matrix_tables_charge: Option<AllocHandle>,
    _raw_values_charge: Option<AllocHandle>,
    _dct_values_charge: Option<AllocHandle>,
    _hornuss_values_charge: Option<AllocHandle>,
    _dct2_values_charge: Option<AllocHandle>,
    _dct4_values_charge: Option<AllocHandle>,
    _dct4x8_values_charge: Option<AllocHandle>,
    _afv_values_charge: Option<AllocHandle>,
    _transpose_charge: Option<AllocHandle>,
    _transpose_tables_charge: Option<AllocHandle>,
    _jpeg_values_charge: Option<AllocHandle>,
    _jpeg_tables_charge: Option<AllocHandle>,
}

impl Bundle<DequantMatrixSetParams<'_, '_, '_>> for DequantMatrixSet {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: DequantMatrixSetParams) -> Result<Self> {
        use DequantMatrixParamsEncoding::{Dct, Raw};
        use TransformType::*;
        const DCT_SELECT_LIST: [TransformType; 17] = [
            Dct8, Hornuss, Dct2, Dct4, Dct16, Dct32, Dct8x16, Dct8x32, Dct16x32, Dct4x8, Afv0,
            Dct64, Dct32x64, Dct128, Dct64x128, Dct256, Dct128x256,
        ];

        let allocation_error = |_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into());
        let use_defaults = bitstream.read_bool()?;
        let param_list_charge = params
            .workspace
            .map(|tracker| tracker.alloc::<DequantMatrixParams>(DCT_SELECT_LIST.len()))
            .transpose()?;
        let mut param_list = Vec::new();
        param_list
            .try_reserve_exact(DCT_SELECT_LIST.len())
            .map_err(allocation_error)?;
        for (idx, dct_select) in DCT_SELECT_LIST.into_iter().enumerate() {
            let matrix_params = if use_defaults {
                DequantMatrixParams::default_with(dct_select, params.workspace)?
            } else {
                DequantMatrixParams::parse(
                    bitstream,
                    DequantMatrixSetParams {
                        dct_select,
                        stream_index: params.stream_index + idx as u32,
                        ..params
                    },
                )?
            };
            param_list.push(matrix_params);
        }

        let jpeg_channels = match &param_list[0].encoding {
            DequantMatrixParamsEncoding::Raw {
                denominator,
                params,
                ..
            } if (1.0 / denominator).round() as i32 == 2040 => {
                params.image().map(|image| image.image_channels())
            }
            _ => None,
        }
        .unwrap_or_default();
        let jpeg_values = jpeg_channels
            .iter()
            .try_fold(0usize, |total, channel| {
                total.checked_add(channel.buf().len())
            })
            .ok_or(jxl_bitstream::Error::ProfileConformance(
                "JPEG quantization matrix size overflow",
            ))?;
        let jpeg_workspace = params.workspace.filter(|_| !jpeg_channels.is_empty());
        let jpeg_values_charge = jpeg_workspace
            .map(|tracker| tracker.alloc::<i32>(jpeg_values))
            .transpose()?;
        let jpeg_tables_charge = jpeg_workspace
            .map(|tracker| tracker.alloc::<Vec<i32>>(jpeg_channels.len()))
            .transpose()?;
        let mut jpeg_matrices = Vec::new();
        jpeg_matrices
            .try_reserve_exact(jpeg_channels.len())
            .map_err(allocation_error)?;
        for channel in jpeg_channels {
            let source = channel.buf();
            let mut matrix = Vec::new();
            matrix.try_reserve_exact(source.len()).map_err(allocation_error)?;
            matrix.extend_from_slice(source);
            jpeg_matrices.push(matrix);
        }

        let matrix_tables_charge = params
            .workspace
            .map(|tracker| tracker.alloc::<[Vec<f32>; 3]>(param_list.len()))
            .transpose()?;
        let mut raw_values = 0usize;
        let mut dct_values = 0usize;
        let mut hornuss_values = 0usize;
        let mut dct2_values = 0usize;
        let mut dct4_values = 0usize;
        let mut dct4x8_values = 0usize;
        let mut afv_values = 0usize;
        for matrix in &param_list {
            let (width, height) = matrix.dct_select.dequant_matrix_size();
            let geometry = matrix_sample_count(width, height);
            let (total, lane_size) = match matrix.encoding {
                Raw { .. } => (&mut raw_values, geometry),
                Dct(_) => (&mut dct_values, geometry),
                DequantMatrixParamsEncoding::Hornuss(_) => {
                    (&mut hornuss_values, Some(FIXED_RASTER_SAMPLES))
                }
                DequantMatrixParamsEncoding::Dct2(_) => {
                    (&mut dct2_values, Some(FIXED_RASTER_SAMPLES))
                }
                DequantMatrixParamsEncoding::Dct4 { .. } => {
                    (&mut dct4_values, Some(FIXED_RASTER_SAMPLES))
                }
                DequantMatrixParamsEncoding::Dct4x8 { .. } => {
                    (&mut dct4x8_values, Some(FIXED_RASTER_SAMPLES))
                }
                DequantMatrixParamsEncoding::Afv { .. } => {
                    (&mut afv_values, Some(FIXED_RASTER_SAMPLES))
                }
            };
            *total = lane_size
                .and_then(|count| count.checked_mul(3))
                .and_then(|count| total.checked_add(count))
                .ok_or(jxl_bitstream::Error::ProfileConformance(
                    "dequant matrix set size overflow",
                ))?;
        }
        let raw_values_charge = params
            .workspace
            .filter(|_| raw_values != 0)
            .map(|tracker| tracker.alloc::<f32>(raw_values))
            .transpose()?;
        let dct_values_charge = params
            .workspace
            .filter(|_| dct_values != 0)
            .map(|tracker| tracker.alloc::<f32>(dct_values))
            .transpose()?;
        let hornuss_values_charge = params
            .workspace
            .filter(|_| hornuss_values != 0)
            .map(|tracker| tracker.alloc::<f32>(hornuss_values))
            .transpose()?;
        let dct2_values_charge = params
            .workspace
            .filter(|_| dct2_values != 0)
            .map(|tracker| tracker.alloc::<f32>(dct2_values))
            .transpose()?;
        let dct4_values_charge = params
            .workspace
            .filter(|_| dct4_values != 0)
            .map(|tracker| tracker.alloc::<f32>(dct4_values))
            .transpose()?;
        let dct4x8_values_charge = params
            .workspace
            .filter(|_| dct4x8_values != 0)
            .map(|tracker| tracker.alloc::<f32>(dct4x8_values))
            .transpose()?;
        let afv_values_charge = params
            .workspace
            .filter(|_| afv_values != 0)
            .map(|tracker| tracker.alloc::<f32>(afv_values))
            .transpose()?;
        let mut matrices = Vec::new();
        matrices
            .try_reserve_exact(param_list.len())
            .map_err(allocation_error)?;
        for matrix_params in param_list {
            matrices.push(matrix_params.into_matrix()?);
        }
        drop(param_list_charge);
        let values = matrices
            .iter()
            .flatten()
            .try_fold(0usize, |total, matrix| total.checked_add(matrix.len()))
            .ok_or(jxl_bitstream::Error::ProfileConformance(
                "dequant transpose size overflow",
            ))?;
        let transpose_charge = params
            .workspace
            .map(|tracker| tracker.alloc::<f32>(values))
            .transpose()?;
        let transpose_tables_charge = params
            .workspace
            .map(|tracker| tracker.alloc::<[Vec<f32>; 3]>(matrices.len()))
            .transpose()?;
        let mut matrices_tr = Vec::new();
        matrices_tr
            .try_reserve_exact(matrices.len())
            .map_err(allocation_error)?;
        for (matrix, dct_select) in matrices.iter().zip(DCT_SELECT_LIST) {
            let (width, height) = dct_select.dequant_matrix_size();
            let (width, height) = (width as usize, height as usize);
            let mut transpose = [Vec::new(), Vec::new(), Vec::new()];
            for (dest, source) in transpose.iter_mut().zip(matrix) {
                dest.try_reserve_exact(source.len())
                    .map_err(allocation_error)?;
                for idx in 0..source.len() {
                    let x = idx % height;
                    let y = idx / height;
                    dest.push(source[x * width + y]);
                }
            }
            matrices_tr.push(transpose);
        }

        Ok(Self {
            matrices,
            matrices_tr,
            jpeg_matrices,
            _matrix_tables_charge: matrix_tables_charge,
            _raw_values_charge: raw_values_charge,
            _dct_values_charge: dct_values_charge,
            _hornuss_values_charge: hornuss_values_charge,
            _dct2_values_charge: dct2_values_charge,
            _dct4_values_charge: dct4_values_charge,
            _dct4x8_values_charge: dct4x8_values_charge,
            _afv_values_charge: afv_values_charge,
            _transpose_charge: transpose_charge,
            _transpose_tables_charge: transpose_tables_charge,
            _jpeg_values_charge: jpeg_values_charge,
            _jpeg_tables_charge: jpeg_tables_charge,
        })
    }
}

impl DequantMatrixSet {
    /// Returns the dequantization matrix for the given channel and transform type.
    ///
    /// The coefficients is in the raster order.
    pub fn get(&self, channel: usize, dct_select: TransformType) -> &[f32] {
        use TransformType::*;

        let idx = match dct_select {
            Dct8 => 0,
            Hornuss => 1,
            Dct2 => 2,
            Dct4 => 3,
            Dct16 => 4,
            Dct32 => 5,
            Dct8x16 | Dct16x8 => 6,
            Dct8x32 | Dct32x8 => 7,
            Dct16x32 | Dct32x16 => 8,
            Dct4x8 | Dct8x4 => 9,
            Afv0 | Afv1 | Afv2 | Afv3 => 10,
            Dct64 => 11,
            Dct32x64 | Dct64x32 => 12,
            Dct128 => 13,
            Dct64x128 | Dct128x64 => 14,
            Dct256 => 15,
            Dct128x256 | Dct256x128 => 16,
        };
        &self.matrices[idx][channel]
    }

    /// Returns the transposed dequantization matrix for the given channel and transform type.
    ///
    /// The coefficients is in the raster order.
    pub fn get_transposed(&self, channel: usize, dct_select: TransformType) -> &[f32] {
        use TransformType::*;

        let idx = match dct_select {
            Dct8 => 0,
            Hornuss => 1,
            Dct2 => 2,
            Dct4 => 3,
            Dct16 => 4,
            Dct32 => 5,
            Dct8x16 | Dct16x8 => 6,
            Dct8x32 | Dct32x8 => 7,
            Dct16x32 | Dct32x16 => 8,
            Dct4x8 | Dct8x4 => 9,
            Afv0 | Afv1 | Afv2 | Afv3 => 10,
            Dct64 => 11,
            Dct32x64 | Dct64x32 => 12,
            Dct128 => 13,
            Dct64x128 | Dct128x64 => 14,
            Dct256 => 15,
            Dct128x256 | Dct256x128 => 16,
        };
        &self.matrices_tr[idx][channel]
    }

    pub fn jpeg_quant_values(&self, channel: usize) -> Option<&[i32]> {
        self.jpeg_matrices.get(channel).map(|v| &**v)
    }
}
