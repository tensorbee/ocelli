#![allow(unsafe_op_in_unsafe_fn)]

use jxl_bitstream::{Bitstream, U};
use jxl_grid::{AlignedGrid, AllocHandle, AllocTracker, MutableSubgrid};
use jxl_oxide_common::{Bundle, define_bundle};
use jxl_threadpool::JxlThreadPool;

use super::{
    ModularChannelInfo,
    predictor::{Predictor, WpHeader},
    reserve_workspace_items,
};
use crate::{Error, Result, Sample, image::TransformedGrid};

mod palette;
mod rct;
mod squeeze;

pub(super) struct TransformStorage<'a> {
    pub workspace: Option<&'a AllocTracker>,
    pub channel_charge: Option<AllocHandle>,
    pub grid_charge: Option<AllocHandle>,
}

pub(super) fn reserve_growth<T>(
    items: &mut Vec<T>,
    charge: &mut Option<AllocHandle>,
    additional: usize,
    workspace: Option<&AllocTracker>,
) -> Result<()> {
    if additional <= items.capacity() - items.len() {
        return Ok(());
    }
    if let Some(workspace) = workspace {
        let capacity = items
            .len()
            .checked_add(additional)
            .ok_or_else(|| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        let (replacement_charge, mut replacement) =
            reserve_workspace_items(capacity, Some(workspace))?;
        replacement.append(items);
        *items = replacement;
        *charge = replacement_charge;
    } else {
        items
            .try_reserve(additional)
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub enum TransformInfo {
    Rct(Rct),
    Palette(Palette),
    Squeeze(Squeeze),
}

impl TransformInfo {
    pub(super) fn prepare_transform_info(
        &mut self,
        channels: &mut super::ModularChannels,
        storage: &mut TransformStorage<'_>,
    ) -> Result<()> {
        match self {
            Self::Rct(rct) => rct.transform_channel_info(channels),
            Self::Palette(pal) => {
                pal.transform_channel_info::<i16>(channels, &mut Vec::new(), None, storage)
            }
            Self::Squeeze(sq) => {
                sq.set_default_params(channels, storage.workspace)?;
                sq.transform_channel_info::<i16>(channels, None, storage)
            }
        }
    }

    pub(super) fn prepare_meta_channels<S: Sample>(
        &self,
        meta_channels: &mut Vec<AlignedGrid<S>>,
        tracker: Option<&AllocTracker>,
    ) -> Result<()> {
        if let Self::Palette(pal) = self {
            meta_channels.insert(
                0,
                AlignedGrid::with_alloc_tracker(
                    pal.nb_colours as usize,
                    pal.num_c as usize,
                    tracker,
                )?,
            );
        }
        Ok(())
    }

    pub(super) fn transform_channels<'dest, S: Sample>(
        &self,
        channels: &mut super::ModularChannels,
        meta_channel_grids: &mut Vec<MutableSubgrid<'dest, S>>,
        grids: &mut Vec<TransformedGrid<'dest, S>>,
        storage: &mut TransformStorage<'_>,
    ) -> Result<()> {
        match self {
            Self::Rct(rct) => rct.transform_channel_info(channels),
            Self::Palette(pal) => {
                pal.transform_channel_info(channels, meta_channel_grids, Some(grids), storage)
            }
            Self::Squeeze(sq) => sq.transform_channel_info(channels, Some(grids), storage),
        }
    }

    pub(super) fn inverse<S: Sample>(
        &self,
        grids: &mut Vec<TransformedGrid<'_, S>>,
        bit_depth: u32,
        pool: &JxlThreadPool,
        workspace: Option<&AllocTracker>,
        grid_charge: &mut Option<AllocHandle>,
    ) -> Result<()> {
        match self {
            Self::Rct(rct) => rct.inverse(grids, pool),
            Self::Palette(pal) => pal.inverse(grids, bit_depth, workspace, grid_charge)?,
            Self::Squeeze(sq) => sq.inverse(grids, pool, workspace.is_some()),
        }
        Ok(())
    }

    pub fn is_palette(&self) -> bool {
        matches!(self, Self::Palette(_))
    }

    pub fn is_squeeze(&self) -> bool {
        matches!(self, Self::Squeeze(_))
    }
}

impl Bundle<&WpHeader> for TransformInfo {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, wp_header: &WpHeader) -> crate::Result<Self> {
        Self::parse_with_workspace(bitstream, wp_header, None)
    }
}

impl TransformInfo {
    pub(super) fn parse_with_workspace(
        bitstream: &mut Bitstream,
        wp_header: &WpHeader,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let tr = bitstream.read_bits(2)?;
        match tr {
            0 => Rct::parse(bitstream, ()).map(Self::Rct),
            1 => Palette::parse(bitstream, wp_header).map(Self::Palette),
            2 => Squeeze::parse_with_workspace(bitstream, workspace).map(Self::Squeeze),
            value => Err(crate::Error::Bitstream(jxl_bitstream::Error::InvalidEnum {
                name: "TransformId",
                value,
            })),
        }
    }
}

define_bundle! {
    #[derive(Debug, Clone)]
    pub struct Rct error(crate::Error) {
        begin_c: ty(U32(u(3), 8 + u(6), 72 + u(10), 1096 + u(13))),
        rct_type: ty(U32(6, u(2), 2 + u(4), 10 + u(6))),
    }

    #[derive(Debug, Clone)]
    struct SqueezeParams error(crate::Error) {
        horizontal: ty(Bool),
        in_place: ty(Bool),
        begin_c: ty(U32(u(3), 8 + u(6), 72 + u(10), 1096 + u(13))),
        num_c: ty(U32(1, 2, 3, 4 + u(4))),
    }
}

#[derive(Debug, Clone)]
pub struct Palette {
    begin_c: u32,
    num_c: u32,
    nb_colours: u32,
    nb_deltas: u32,
    d_pred: Predictor,
    wp_header: Option<WpHeader>,
}

impl Bundle<&WpHeader> for Palette {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, wp_header: &WpHeader) -> Result<Self> {
        let begin_c = bitstream.read_u32(U(3), 8 + U(6), 72 + U(10), 1096 + U(13))?;
        let num_c = bitstream.read_u32(1, 3, 4, 1 + U(13))?;
        let nb_colours = bitstream.read_u32(U(8), 256 + U(10), 1280 + U(12), 5376 + U(16))?;
        let nb_deltas = bitstream.read_u32(0, 1 + U(8), 257 + U(10), 1281 + U(16))?;
        let d_pred = Predictor::try_from(bitstream.read_bits(4)?)?;
        Ok(Self {
            begin_c,
            num_c,
            nb_colours,
            nb_deltas,
            d_pred,
            wp_header: if d_pred == Predictor::SelfCorrecting {
                Some(wp_header.clone())
            } else {
                None
            },
        })
    }
}

impl Rct {
    fn transform_channel_info(&self, channels: &mut super::ModularChannels) -> Result<()> {
        let begin_c = self.begin_c;
        let end_c = self.begin_c + 3;
        if end_c as usize > channels.info.len() {
            return Err(Error::InvalidRctParams);
        }

        let ModularChannelInfo { width, height, .. } = channels.info[begin_c as usize];
        for info in &channels.info[(begin_c + 1) as usize..end_c as usize] {
            if width != info.width || height != info.height {
                return Err(Error::InvalidRctParams);
            }
        }

        Ok(())
    }

    fn inverse<S: Sample>(&self, grids: &mut [TransformedGrid<'_, S>], pool: &JxlThreadPool) {
        let permutation = self.rct_type / 7;
        let ty = self.rct_type % 7;

        let begin_c = self.begin_c as usize;
        let mut channels = grids.iter_mut().skip(begin_c);
        let a = channels.next().unwrap().grid_mut();
        let b = channels.next().unwrap().grid_mut();
        let c = channels.next().unwrap().grid_mut();
        let grids = [a, b, c];

        match ty {
            0 => rct::inverse_rct::<_, 0>(permutation, grids, pool),
            1 => rct::inverse_rct::<_, 1>(permutation, grids, pool),
            2 => rct::inverse_rct::<_, 2>(permutation, grids, pool),
            3 => rct::inverse_rct::<_, 3>(permutation, grids, pool),
            4 => rct::inverse_rct::<_, 4>(permutation, grids, pool),
            5 => rct::inverse_rct::<_, 5>(permutation, grids, pool),
            6 => rct::inverse_rct::<_, 6>(permutation, grids, pool),
            _ => unreachable!(),
        }
    }
}

impl Palette {
    fn transform_channel_info<'dest, S: Sample>(
        &self,
        channels: &mut super::ModularChannels,
        meta_channel_grids: &mut Vec<MutableSubgrid<'dest, S>>,
        mut grids: Option<&mut Vec<TransformedGrid<'dest, S>>>,
        storage: &mut TransformStorage<'_>,
    ) -> Result<()> {
        let begin_c = self.begin_c;
        let end_c = begin_c
            .checked_add(self.num_c)
            .ok_or(Error::InvalidPaletteParams)?;
        if begin_c == end_c || end_c as usize > channels.info.len() {
            return Err(Error::InvalidPaletteParams);
        }
        let nb_meta_channels = if begin_c < channels.nb_meta_channels {
            if end_c > channels.nb_meta_channels {
                return Err(Error::InvalidPaletteParams);
            }
            channels.nb_meta_channels - self.num_c + 2
        } else {
            channels.nb_meta_channels + 1
        };

        let members = (begin_c as usize + 1)..end_c as usize;
        let ModularChannelInfo { width, height, .. } = channels.info[begin_c as usize];
        for info in &channels.info[members.clone()] {
            if info.width != width || info.height != height {
                return Err(Error::InvalidPaletteParams);
            }
        }
        let additional = 2_usize.saturating_sub(self.num_c as usize);
        reserve_growth(
            &mut channels.info,
            &mut storage.channel_charge,
            additional,
            storage.workspace,
        )?;

        if let Some(grids) = &mut grids {
            if grids.len() != channels.info.len() || meta_channel_grids.is_empty() {
                return Err(Error::InvalidPaletteParams);
            }
            reserve_growth(
                grids,
                &mut storage.grid_charge,
                additional,
                storage.workspace,
            )?;
            let (member_charge, mut merged) =
                reserve_workspace_items(members.len(), storage.workspace)?;
            merged.extend(grids.drain(members.clone()));
            grids[begin_c as usize].merge(merged, member_charge, storage.workspace)?;

            let palette_grid = meta_channel_grids
                .pop()
                .ok_or(Error::InvalidPaletteParams)?;
            grids.insert(0, TransformedGrid::from(palette_grid));
        }

        channels.nb_meta_channels = nb_meta_channels;
        channels.info.drain(members);
        channels.info.insert(
            0,
            ModularChannelInfo::new_unshiftable(self.nb_colours, self.num_c),
        );
        Ok(())
    }

    fn inverse<S: Sample>(
        &self,
        grids: &mut Vec<TransformedGrid<'_, S>>,
        bit_depth: u32,
        workspace: Option<&AllocTracker>,
        grid_charge: &mut Option<AllocHandle>,
    ) -> Result<()> {
        let begin_c = self.begin_c as usize;
        let num_c = self.num_c as usize;
        reserve_growth(grids, grid_charge, num_c.saturating_sub(2), workspace)?;

        let palette_grid = grids.remove(0);
        let leader = &mut grids[begin_c];
        let (_member_charge, mut members) = leader.unmerge(num_c - 1, workspace)?;
        let leader = leader.grid_mut();

        let palette = palette_grid.grid().as_shared();
        let (_targets_charge, mut targets) = reserve_workspace_items(num_c, workspace)?;
        targets.push(leader.borrow_mut());
        for member in &mut members {
            targets.push(member.grid_mut().borrow_mut());
        }

        self.inverse_inner(palette, targets, bit_depth, workspace)?;

        for (i, grid) in members.into_iter().enumerate() {
            grids.insert(begin_c + 1 + i, grid);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Squeeze {
    sp: Vec<SqueezeParams>,
    _params_charge: Option<AllocHandle>,
}

impl Clone for Squeeze {
    fn clone(&self) -> Self {
        Self {
            sp: self.sp.clone(),
            _params_charge: None,
        }
    }
}

impl Bundle<()> for Squeeze {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, (): ()) -> Result<Self> {
        Self::parse_with_workspace(bitstream, None)
    }
}

impl Squeeze {
    fn parse_with_workspace(
        bitstream: &mut Bitstream,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let count = bitstream.read_u32(0, 1 + U(4), 9 + U(6), 41 + U(8))?;
        let (charge, mut sp) = reserve_workspace_items(count as usize, workspace)?;
        for _ in 0..count {
            sp.push(SqueezeParams::parse(bitstream, ())?);
        }
        Ok(Self {
            sp,
            _params_charge: charge,
        })
    }
}

impl TransformInfo {
    pub(super) fn try_clone_with_workspace(&self, workspace: &AllocTracker) -> Result<Self> {
        Ok(match self {
            Self::Rct(rct) => Self::Rct(rct.clone()),
            Self::Palette(palette) => Self::Palette(palette.clone()),
            Self::Squeeze(squeeze) => {
                let (charge, mut sp) = reserve_workspace_items(squeeze.sp.len(), Some(workspace))?;
                sp.extend_from_slice(&squeeze.sp);
                Self::Squeeze(Squeeze {
                    sp,
                    _params_charge: charge,
                })
            }
        })
    }
}

impl Squeeze {
    fn set_default_params(
        &mut self,
        channels: &super::ModularChannels,
        workspace: Option<&AllocTracker>,
    ) -> Result<()> {
        if !self.sp.is_empty() {
            return Ok(());
        }

        let first = channels.nb_meta_channels;
        let first_ch = channels
            .info
            .get(first as usize)
            .ok_or(Error::InvalidSqueezeParams)?;
        let mut w = first_ch.width;
        let mut h = first_ch.height;
        let channels_after_meta = channels.info.len() as u32 - first;
        let squeeze_colour = channels_after_meta >= 3
            && channels
                .info
                .get(first as usize + 1)
                .is_some_and(|next_ch| next_ch.width == w && next_ch.height == h);
        let steps = |dimension: u32| {
            dimension
                .div_ceil(8)
                .saturating_sub(1)
                .checked_ilog2()
                .map_or(0, |limit| limit as usize + 1)
        };
        let count = steps(w) + steps(h) + if squeeze_colour { 2 } else { 0 };
        let (charge, mut settings) = reserve_workspace_items(count, workspace)?;
        if squeeze_colour {
            let param_base = SqueezeParams {
                begin_c: first + 1,
                num_c: 2,
                in_place: false,
                horizontal: false,
            };
            settings.push(SqueezeParams {
                horizontal: true,
                ..param_base
            });
            settings.push(param_base);
        }

        let param_base = SqueezeParams {
            begin_c: first,
            num_c: channels.info.len() as u32 - first,
            in_place: true,
            horizontal: false,
        };

        if h >= w && h > 8 {
            settings.push(SqueezeParams {
                horizontal: false,
                ..param_base
            });
            h = h.div_ceil(2);
        }
        while w > 8 || h > 8 {
            if w > 8 {
                settings.push(SqueezeParams {
                    horizontal: true,
                    ..param_base
                });
                w = w.div_ceil(2);
            }
            if h > 8 {
                settings.push(SqueezeParams {
                    horizontal: false,
                    ..param_base
                });
                h = h.div_ceil(2);
            }
        }
        self.sp = settings;
        self._params_charge = charge;
        Ok(())
    }

    fn transform_channel_info<S: Sample>(
        &self,
        channels: &mut super::ModularChannels,
        mut grids: Option<&mut Vec<TransformedGrid<'_, S>>>,
        storage: &mut TransformStorage<'_>,
    ) -> Result<()> {
        for sp in &self.sp {
            let SqueezeParams {
                horizontal,
                in_place,
                begin_c: begin,
                num_c,
            } = *sp;
            let end = begin
                .checked_add(num_c)
                .ok_or(Error::InvalidSqueezeParams)?;
            let range = (begin as usize)..(end as usize);
            let additional = num_c as usize;

            if end as usize > channels.info.len() {
                return Err(Error::InvalidSqueezeParams);
            }
            if begin < channels.nb_meta_channels && (!in_place || end > channels.nb_meta_channels) {
                return Err(Error::InvalidSqueezeParams);
            }
            if let Some(grids) = &grids {
                if grids.len() != channels.info.len() {
                    return Err(Error::InvalidSqueezeParams);
                }
            }
            for ch in &channels.info[range.clone()] {
                if ch.width == 0 || ch.height == 0 || ch.hshift > 30 || ch.vshift > 30 {
                    return Err(Error::InvalidSqueezeParams);
                }
            }

            reserve_growth(
                &mut channels.info,
                &mut storage.channel_charge,
                additional,
                storage.workspace,
            )?;
            if let Some(grids) = &mut grids {
                reserve_growth(
                    grids,
                    &mut storage.grid_charge,
                    additional,
                    storage.workspace,
                )?;
            }
            if begin < channels.nb_meta_channels {
                channels.nb_meta_channels += num_c;
            }

            for idx in range {
                let ch = &mut channels.info[idx];
                let mut residu = ch.clone();
                let super::ModularChannelInfo {
                    width: w,
                    height: h,
                    hshift,
                    vshift,
                    ..
                } = ch;
                let (target_len, target_shift, residu_len, residu_shift) = if horizontal {
                    (w, hshift, &mut residu.width, &mut residu.hshift)
                } else {
                    (h, vshift, &mut residu.height, &mut residu.vshift)
                };
                let len = *target_len;
                *target_len = len.div_ceil(2);
                *residu_len = len / 2;
                if *target_shift >= 0 {
                    *target_shift += 1;
                    *residu_shift += 1;
                }

                channels.info.push(residu);

                if let Some(grids) = &mut grids {
                    let grid = grids[idx].grid_mut();
                    let residu_grid = if horizontal {
                        grid.split_horizontal_in_place(grid.width().div_ceil(2))
                    } else {
                        grid.split_vertical_in_place(grid.height().div_ceil(2))
                    };
                    grids.push(TransformedGrid::from(residu_grid));
                }
            }

            if in_place {
                // Move the appended residual channels ahead of the unsqueezed tail.
                channels.info[end as usize..].rotate_right(additional);
                if let Some(grids) = &mut grids {
                    grids[end as usize..].rotate_right(additional);
                }
            }
        }
        Ok(())
    }

    fn inverse<S: Sample>(
        &self,
        grids: &mut Vec<TransformedGrid<'_, S>>,
        pool: &JxlThreadPool,
        bounded: bool,
    ) {
        for sp in self.sp.iter().rev() {
            let begin = sp.begin_c as usize;
            let channel_count = sp.num_c as usize;
            let end = begin + channel_count;
            let residual_start = if sp.in_place {
                end
            } else {
                grids.len() - channel_count
            };
            let (original, rest) = grids.split_at_mut(residual_start);
            for (channel, residual) in original[begin..end]
                .iter_mut()
                .zip(&mut rest[..channel_count])
            {
                let residual = std::mem::replace(residual, MutableSubgrid::empty().into());
                sp.inverse(channel, residual, pool, bounded);
            }
            grids.drain(residual_start..(residual_start + channel_count));
        }
    }
}

impl SqueezeParams {
    fn inverse<'dest, S: Sample>(
        &self,
        i0: &mut TransformedGrid<'dest, S>,
        i1: TransformedGrid<'dest, S>,
        pool: &jxl_threadpool::JxlThreadPool,
        bounded: bool,
    ) {
        let i0 = i0.grid_mut();
        let TransformedGrid::Single(i1) = i1 else {
            panic!("residual channel should be Single channel")
        };
        if self.horizontal {
            i0.merge_horizontal_in_place(i1);
            let width = i0.width();
            let height = i0.height();
            if !bounded && height > 16 {
                let remaining = i0.split_vertical(0).1;
                pool.for_each_vec(remaining.into_groups(width, 16), |mut group| {
                    squeeze::inverse_h(&mut group)
                });
            } else {
                squeeze::inverse_h(i0);
            }
        } else {
            i0.merge_vertical_in_place(i1);
            let width = i0.width();
            let height = i0.height();
            if !bounded && width > 16 {
                let remaining = i0.split_horizontal(0).1;
                pool.for_each_vec(remaining.into_groups(16, height), |mut group| {
                    squeeze::inverse_v(&mut group)
                });
            } else {
                squeeze::inverse_v(i0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AllocTracker, ModularChannelInfo, MutableSubgrid, Squeeze, SqueezeParams, TransformStorage,
        TransformedGrid, reserve_workspace_items,
    };
    use crate::{ChannelShift, ModularChannels};

    #[test]
    fn bounded_inverse_squeeze_matches_the_grouped_inverse_in_both_directions() {
        let pool = jxl_threadpool::JxlThreadPool::none();
        let width = 35;
        let height = 19;
        let samples: Vec<i16> = (0..width * height)
            .map(|index| (index % 37) as i16 - 18)
            .collect();
        for horizontal in [false, true] {
            let squeeze = Squeeze {
                sp: vec![SqueezeParams {
                    horizontal,
                    in_place: true,
                    begin_c: 0,
                    num_c: 1,
                }],
                _params_charge: None,
            };
            let run = |mut pixels: Vec<i16>, bounded: bool| {
                let mut grid = MutableSubgrid::from_buf(&mut pixels, width, height, width);
                let residual = if horizontal {
                    grid.split_horizontal_in_place(width.div_ceil(2))
                } else {
                    grid.split_vertical_in_place(height.div_ceil(2))
                };
                let mut grids = vec![TransformedGrid::from(grid), TransformedGrid::from(residual)];
                squeeze.inverse(&mut grids, &pool, bounded);
                assert_eq!(grids.len(), 1);
                assert_eq!(grids[0].grid().width(), width);
                assert_eq!(grids[0].grid().height(), height);
                drop(grids);
                pixels
            };
            let ordinary = run(samples.clone(), false);
            assert_ne!(ordinary, samples);
            assert_eq!(run(samples.clone(), true), ordinary);
        }
    }

    #[test]
    fn default_squeeze_reserves_the_exact_ordered_parameter_list() {
        let channels = ModularChannels {
            info: vec![ModularChannelInfo::new(33, 9, ChannelShift::Raw(0, 0)); 3],
            nb_meta_channels: 0,
        };
        let mut squeeze = Squeeze {
            sp: Vec::new(),
            _params_charge: None,
        };
        let bytes = 6 * size_of::<SqueezeParams>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        assert!(
            squeeze
                .set_default_params(&channels, Some(&workspace))
                .is_err()
        );
        assert!(squeeze.sp.is_empty());

        workspace.expand_limit(1);
        squeeze
            .set_default_params(&channels, Some(&workspace))
            .unwrap();
        let schedule: Vec<_> = squeeze
            .sp
            .iter()
            .map(|param| (param.begin_c, param.num_c, param.in_place, param.horizontal))
            .collect();
        assert_eq!(
            schedule,
            [
                (1, 2, false, true),
                (1, 2, false, false),
                (0, 3, true, true),
                (0, 3, true, false),
                (0, 3, true, true),
                (0, 3, true, true),
            ]
        );
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(squeeze);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }

    #[test]
    fn squeeze_growth_holds_old_and_new_capacities_before_splitting() {
        let channel_bytes = size_of::<ModularChannelInfo>();
        let grid_bytes = size_of::<TransformedGrid<'_, i16>>();
        let channel_growth_peak = 7 * channel_bytes + 3 * grid_bytes;
        let grid_growth_peak = 4 * channel_bytes + 7 * grid_bytes;
        let peak = channel_growth_peak.max(grid_growth_peak);
        let workspace = AllocTracker::with_limit(peak - 1);
        let mut storage = TransformStorage {
            workspace: Some(&workspace),
            channel_charge: None,
            grid_charge: None,
        };
        let (channel_charge, mut info) = reserve_workspace_items(3, Some(&workspace)).unwrap();
        storage.channel_charge = channel_charge;
        for width in [5, 3, 2] {
            info.push(ModularChannelInfo::new(width, 1, ChannelShift::Raw(0, 0)));
        }
        let mut channels = ModularChannels {
            info,
            nb_meta_channels: 0,
        };
        let mut first = [1i16, 2, 3, 4, 5];
        let mut second = [6, 7, 8];
        let mut third = [9, 10];
        let (grid_charge, mut grids) = reserve_workspace_items(3, Some(&workspace)).unwrap();
        storage.grid_charge = grid_charge;
        for data in [
            first.as_mut_slice(),
            second.as_mut_slice(),
            third.as_mut_slice(),
        ] {
            let width = data.len();
            grids.push(TransformedGrid::from(MutableSubgrid::from_buf(
                data, width, 1, width,
            )));
        }

        let squeeze = Squeeze {
            sp: vec![SqueezeParams {
                horizontal: true,
                in_place: true,
                begin_c: 0,
                num_c: 1,
            }],
            _params_charge: None,
        };
        assert!(
            squeeze
                .transform_channel_info(&mut channels, Some(&mut grids), &mut storage)
                .is_err()
        );
        assert_eq!(
            channels.info.iter().map(|ch| ch.width).collect::<Vec<_>>(),
            [5, 3, 2]
        );
        assert_eq!(grids[0].grid().get_row(0), [1, 2, 3, 4, 5]);

        workspace.expand_limit(1);
        squeeze
            .transform_channel_info(&mut channels, Some(&mut grids), &mut storage)
            .unwrap();
        assert_eq!(
            channels.info.iter().map(|ch| ch.width).collect::<Vec<_>>(),
            [3, 2, 3, 2]
        );
        assert_eq!(
            grids
                .iter()
                .map(|grid| grid.grid().get_row(0))
                .collect::<Vec<_>>(),
            [&[1, 2, 3][..], &[4, 5], &[6, 7, 8], &[9, 10]]
        );
        let uncharged = peak - 4 * channel_bytes - 4 * grid_bytes;
        assert!(workspace.alloc::<u8>(uncharged + 1).is_err());
        assert!(workspace.alloc::<u8>(uncharged).is_ok());
        drop(grids);
        drop(channels);
        drop(storage);
        assert!(workspace.alloc::<u8>(peak).is_ok());
    }
}
