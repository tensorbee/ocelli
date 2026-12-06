use jxl_bitstream::{Bitstream, U};
use jxl_grid::{AlignedGrid, AllocHandle, AllocTracker};
use jxl_modular::{
    MaConfig, Modular, ModularChannelInfo, ModularChannelParams, ModularParams, Sample,
};
use jxl_oxide_common::{Bundle, define_bundle};

use crate::Result;

define_bundle! {
    /// Dequantization information for each channel.
    #[derive(Debug)]
    pub struct LfChannelDequantization error(crate::Error) {
        all_default: ty(Bool) default(true),
        pub m_x_lf: ty(F16) cond(!all_default) default(1.0 / 32.0),
        pub m_y_lf: ty(F16) cond(!all_default) default(1.0 / 4.0),
        pub m_b_lf: ty(F16) cond(!all_default) default(1.0 / 2.0),
    }

    /// Global quantizer multipliers.
    #[derive(Debug)]
    pub struct Quantizer error(crate::Error) {
        pub global_scale: ty(U32(1 + u(11), 2049 + u(11), 4097 + u(12), 8193 + u(16))),
        pub quant_lf: ty(U32(16, 1 + u(5), 1 + u(8), 1 + u(16))),
    }

    /// Channel correlation data, used by chroma-from-luma procedure.
    #[derive(Debug)]
    pub struct LfChannelCorrelation error(crate::Error) {
        all_default: ty(Bool) default(true),
        pub colour_factor: ty(U32(84, 256, 2 + u(8), 258 + u(16))) cond(!all_default) default(84),
        pub base_correlation_x: ty(F16) cond(!all_default) default(0.0),
        pub base_correlation_b: ty(F16) cond(!all_default) default(1.0),
        pub x_factor_lf: ty(u(8)) cond(!all_default) default(128),
        pub b_factor_lf: ty(u(8)) cond(!all_default) default(128),
    }
}

impl LfChannelDequantization {
    #[inline]
    pub fn m_x_lf_unscaled(&self) -> f32 {
        self.m_x_lf / 128.0
    }

    #[inline]
    pub fn m_y_lf_unscaled(&self) -> f32 {
        self.m_y_lf / 128.0
    }

    #[inline]
    pub fn m_b_lf_unscaled(&self) -> f32 {
        self.m_b_lf / 128.0
    }
}

/// Context information for the entropy decoder of HF coefficients.
#[derive(Debug, Default)]
pub struct HfBlockContext {
    pub qf_thresholds: Vec<u32>,
    pub lf_thresholds: [Vec<i32>; 3],
    pub block_ctx_map: Vec<u8>,
    pub num_block_clusters: u32,
    _workspace_charges: [Option<AllocHandle>; 5],
}

impl<Ctx> Bundle<Ctx> for HfBlockContext {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, _: Ctx) -> crate::Result<Self> {
        Self::parse_with_workspace(bitstream, None)
    }
}

fn reserve_context_items<T>(
    count: usize,
    workspace: Option<&AllocTracker>,
) -> Result<(Option<AllocHandle>, Vec<T>)> {
    let charge = workspace
        .map(|tracker| tracker.alloc::<T>(count))
        .transpose()?;
    let mut items = Vec::new();
    items
        .try_reserve_exact(count)
        .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
    Ok((charge, items))
}

impl HfBlockContext {
    /// Read HF model thresholds and the context map under a shared workspace.
    pub fn parse_with_workspace(
        bitstream: &mut Bitstream,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let mut output = Self::default();
        if bitstream.read_bool()? {
            const DEFAULT_CONTEXTS: [u8; 39] = [
                0, 1, 2, 2, 3, 3, 4, 5, 6, 6, 6, 6, 6, 7, 8, 9, 9, 10, 11, 12, 13, 14, 14, 14, 14,
                14, 7, 8, 9, 9, 10, 11, 12, 13, 14, 14, 14, 14, 14,
            ];
            let (charge, mut contexts) = reserve_context_items(DEFAULT_CONTEXTS.len(), workspace)?;
            contexts.extend(DEFAULT_CONTEXTS);
            output.block_ctx_map = contexts;
            output.num_block_clusters = 15;
            output._workspace_charges[4] = charge;
            return Ok(output);
        }

        let mut bsize = 1;
        for (index, threshold) in output.lf_thresholds.iter_mut().enumerate() {
            let count = bitstream.read_bits(4)?;
            bsize *= count + 1;
            let (charge, mut values) = reserve_context_items(count as usize, workspace)?;
            for _ in 0..count {
                let value = bitstream.read_u32(U(4), 16 + U(8), 272 + U(16), 65808 + U(32))?;
                values.push(jxl_bitstream::unpack_signed(value));
            }
            *threshold = values;
            output._workspace_charges[index] = charge;
        }
        let count = bitstream.read_bits(4)?;
        bsize *= count + 1;
        let (charge, mut values) = reserve_context_items(count as usize, workspace)?;
        for _ in 0..count {
            let value = bitstream.read_u32(U(2), 4 + U(3), 12 + U(5), 44 + U(8))?;
            values.push(1 + value);
        }
        output.qf_thresholds = values;
        output._workspace_charges[3] = charge;

        if bsize > 64 {
            tracing::warn!(bsize, "bsize > 64");
        }

        let (num_clusters, map, charge) =
            jxl_coding::read_clusters_with_workspace(bitstream, bsize * 39, workspace)?;
        if num_clusters > 16 {
            tracing::warn!(num_clusters, "num_clusters > 16");
        }
        output.block_ctx_map = map;
        output.num_block_clusters = num_clusters;
        output._workspace_charges[4] = charge;
        Ok(output)
    }
}

/// Paramters for decoding `LfCoeff`.
#[derive(Debug)]
pub struct LfCoeffParams<'ma, 'pool, 'tracker> {
    pub lf_group_idx: u32,
    pub lf_width: u32,
    pub lf_height: u32,
    pub jpeg_upsampling: [u32; 3],
    pub bits_per_sample: u32,
    pub global_ma_config: Option<&'ma MaConfig>,
    pub allow_partial: bool,
    pub tracker: Option<&'tracker AllocTracker>,
    pub pool: &'pool jxl_threadpool::JxlThreadPool,
}

/// Quantized LF image.
#[derive(Debug)]
pub struct LfCoeff<S: Sample> {
    pub extra_precision: u8,
    pub lf_quant: Modular<S>,
    pub partial: bool,
    _descriptor_charges: Option<(AllocHandle, AllocHandle)>,
}

impl<S: Sample> Bundle<LfCoeffParams<'_, '_, '_>> for LfCoeff<S> {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: LfCoeffParams) -> Result<Self> {
        Self::parse_with_workspace(bitstream, params, None)
    }
}

impl<S: Sample> LfCoeff<S> {
    /// Parse LF coefficients with the frame's shared workspace.
    pub fn parse_with_workspace(
        bitstream: &mut Bitstream,
        params: LfCoeffParams,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let LfCoeffParams {
            lf_group_idx,
            lf_width,
            lf_height,
            jpeg_upsampling,
            bits_per_sample,
            global_ma_config,
            allow_partial,
            tracker,
            pool,
        } = params;

        let extra_precision = bitstream.read_bits(2)? as u8;

        let width = lf_width.div_ceil(8);
        let height = lf_height.div_ceil(8);
        const CHANNELS: usize = 3;
        let descriptor_charges = workspace
            .map(|tracker| {
                Ok::<_, jxl_grid::OutOfMemory>((
                    tracker.alloc::<ModularChannelInfo>(CHANNELS)?,
                    tracker.alloc::<AlignedGrid<S>>(CHANNELS)?,
                ))
            })
            .transpose()?;
        let mut lf_quant = {
            let _parameter_charge = workspace
                .map(|tracker| tracker.alloc::<ModularChannelParams>(CHANNELS))
                .transpose()?;
            let mut channels = Vec::new();
            channels
                .try_reserve_exact(CHANNELS)
                .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
            channels.extend(
                [1, 0, 2]
                    .map(|idx| ModularChannelParams::jpeg(width, height, jpeg_upsampling, idx)),
            );
            let params = ModularParams::with_channels(
                0,
                bits_per_sample,
                channels,
                global_ma_config,
                tracker,
            );
            Modular::parse_with_workspace(bitstream, params, workspace)?
        };
        let image = lf_quant.image_mut().unwrap();
        let mut subimage = image.prepare_subimage_with_workspace(workspace)?;
        subimage.decode_with_workspace(bitstream, 1 + lf_group_idx, allow_partial, workspace)?;
        let complete = subimage.finish_with_workspace(pool, workspace)?;
        Ok(Self {
            extra_precision,
            lf_quant,
            partial: !complete,
            _descriptor_charges: descriptor_charges,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{AllocTracker, Bitstream, HfBlockContext};

    #[test]
    fn default_and_explicit_hf_context_maps_hold_the_exact_workspace() {
        // Default table, then one explicitly selected cluster with no thresholds.
        for (bytes, clusters) in [(&[1][..], 15), (&[0, 0, 2][..], 1)] {
            let workspace = AllocTracker::with_limit(38);
            assert!(
                HfBlockContext::parse_with_workspace(&mut Bitstream::new(bytes), Some(&workspace))
                    .is_err()
            );
            workspace.expand_limit(1);
            let context =
                HfBlockContext::parse_with_workspace(&mut Bitstream::new(bytes), Some(&workspace))
                    .unwrap();
            assert_eq!(context.num_block_clusters, clusters);
            assert_eq!(context.block_ctx_map.len(), 39);
            assert!(
                context
                    .block_ctx_map
                    .iter()
                    .all(|&id| u32::from(id) < clusters)
            );
            assert!(workspace.alloc::<u8>(1).is_err());
            drop(context);
            assert!(workspace.alloc::<u8>(39).is_ok());
        }
    }
}
