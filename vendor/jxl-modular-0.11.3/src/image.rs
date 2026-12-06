use std::collections::HashMap;

use jxl_bitstream::Bitstream;
use jxl_coding::{Decoder, DecoderRleMode, RleToken};
use jxl_grid::{AlignedGrid, AllocHandle, AllocTracker, MutableSubgrid};

use crate::{
    MaConfig, ModularChannelInfo, ModularChannels, ModularHeader, Result,
    ma::{FlatMaTree, MaTreeLeafClustered, SimpleMaTable},
    predictor::{Predictor, PredictorState, Properties, WpHeader},
    reserve_workspace_items,
    sample::Sample,
    transform::{TransformStorage, reserve_growth},
};

#[derive(Debug)]
pub enum TransformedGrid<'dest, S: Sample> {
    Single(MutableSubgrid<'dest, S>),
    Merged {
        leader: MutableSubgrid<'dest, S>,
        members: Vec<TransformedGrid<'dest, S>>,
        members_charge: Option<AllocHandle>,
    },
}

impl<'dest, S: Sample> From<MutableSubgrid<'dest, S>> for TransformedGrid<'dest, S> {
    fn from(value: MutableSubgrid<'dest, S>) -> Self {
        Self::Single(value)
    }
}

impl<S: Sample> TransformedGrid<'_, S> {
    fn reborrow(&mut self) -> TransformedGrid<'_, S> {
        match self {
            TransformedGrid::Single(g) => TransformedGrid::Single(g.split_horizontal(0).1),
            TransformedGrid::Merged { leader, .. } => {
                TransformedGrid::Single(leader.split_horizontal(0).1)
            }
        }
    }
}

impl<'dest, S: Sample> TransformedGrid<'dest, S> {
    pub(crate) fn grid(&self) -> &MutableSubgrid<'dest, S> {
        match self {
            Self::Single(g) => g,
            Self::Merged { leader, .. } => leader,
        }
    }

    pub(crate) fn grid_mut(&mut self) -> &mut MutableSubgrid<'dest, S> {
        match self {
            Self::Single(g) => g,
            Self::Merged { leader, .. } => leader,
        }
    }

    pub(crate) fn merge(
        &mut self,
        members: Vec<TransformedGrid<'dest, S>>,
        members_charge: Option<AllocHandle>,
        workspace: Option<&AllocTracker>,
    ) -> Result<()> {
        if members.is_empty() {
            return Ok(());
        }

        match self {
            Self::Single(leader) => {
                let tmp = MutableSubgrid::empty();
                let leader = std::mem::replace(leader, tmp);
                *self = Self::Merged {
                    leader,
                    members,
                    members_charge,
                };
            }
            Self::Merged {
                members: original_members,
                members_charge: original_charge,
                ..
            } => {
                // Keep the incoming vector charged until its elements have moved.
                let _incoming_charge = members_charge;
                let mut members = members;
                reserve_growth(original_members, original_charge, members.len(), workspace)?;
                original_members.append(&mut members);
            }
        }
        Ok(())
    }

    pub(crate) fn unmerge(
        &mut self,
        count: usize,
        workspace: Option<&AllocTracker>,
    ) -> Result<(Option<AllocHandle>, Vec<TransformedGrid<'dest, S>>)> {
        if count == 0 {
            return Ok((None, Vec::new()));
        }

        let Self::Merged {
            leader,
            members,
            members_charge,
        } = self
        else {
            return Err(crate::Error::InvalidPaletteParams);
        };
        let start = members
            .len()
            .checked_sub(count)
            .ok_or(crate::Error::InvalidPaletteParams)?;
        if start == 0 {
            let leader = std::mem::replace(leader, MutableSubgrid::empty());
            let members = std::mem::take(members);
            let charge = members_charge.take();
            *self = Self::Single(leader);
            return Ok((charge, members));
        }

        let (charge, mut restored) = reserve_workspace_items(count, workspace)?;
        restored.extend(members.drain(start..));
        Ok((charge, restored))
    }
}

#[derive(Debug)]
pub struct ModularImageDestination<S: Sample> {
    header: ModularHeader,
    ma_ctx: MaConfig,
    group_dim: u32,
    bit_depth: u32,
    channels: ModularChannels,
    meta_channels: Vec<AlignedGrid<S>>,
    image_channels: Vec<AlignedGrid<S>>,
    _meta_descriptors_charge: Option<AllocHandle>,
}

impl<S: Sample> ModularImageDestination<S> {
    pub(crate) fn new(
        header: ModularHeader,
        ma_ctx: MaConfig,
        group_dim: u32,
        bit_depth: u32,
        channels: ModularChannels,
        tracker: Option<&AllocTracker>,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let palette_count = header
            .transform
            .iter()
            .filter(|transform| transform.is_palette())
            .count();
        let (meta_descriptors_charge, mut meta_channels) =
            reserve_workspace_items(palette_count, workspace)?;
        for tr in &header.transform {
            tr.prepare_meta_channels(&mut meta_channels, tracker)?;
        }

        let mut image_channels = Vec::new();
        image_channels
            .try_reserve_exact(channels.info.len())
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        for channel in &channels.info {
            image_channels.push(AlignedGrid::with_alloc_tracker(
                channel.width as usize,
                channel.height as usize,
                tracker,
            )?);
        }

        Ok(Self {
            header,
            ma_ctx,
            group_dim,
            bit_depth,
            channels,
            meta_channels,
            image_channels,
            _meta_descriptors_charge: meta_descriptors_charge,
        })
    }

    pub fn try_clone(&self) -> Result<Self> {
        Ok(Self {
            header: self.header.clone(),
            ma_ctx: self.ma_ctx.clone(),
            group_dim: self.group_dim,
            bit_depth: self.bit_depth,
            channels: self.channels.clone(),
            meta_channels: self
                .meta_channels
                .iter()
                .map(|x| x.try_clone())
                .collect::<std::result::Result<_, _>>()?,
            image_channels: self
                .image_channels
                .iter()
                .map(|x| x.try_clone())
                .collect::<std::result::Result<_, _>>()?,
            _meta_descriptors_charge: None,
        })
    }

    pub fn image_channels(&self) -> &[AlignedGrid<S>] {
        &self.image_channels
    }

    pub fn into_image_channels(self) -> Vec<AlignedGrid<S>> {
        self.image_channels
    }

    pub fn into_image_channels_with_info(
        self,
    ) -> impl Iterator<Item = (AlignedGrid<S>, ModularChannelInfo)> {
        self.image_channels.into_iter().zip(self.channels.info)
    }

    pub fn has_palette(&self) -> bool {
        self.header.transform.iter().any(|tr| tr.is_palette())
    }

    pub fn has_squeeze(&self) -> bool {
        self.header.transform.iter().any(|tr| tr.is_squeeze())
    }
}

impl<S: Sample> ModularImageDestination<S> {
    pub fn prepare_gmodular(&mut self) -> Result<TransformedModularSubimage<'_, S>> {
        assert_ne!(self.group_dim, 0);

        let group_dim = self.group_dim;
        let subimage = self.prepare_subimage()?;
        let (channel_info, grids): (Vec<_>, Vec<_>) = subimage
            .channel_info
            .into_iter()
            .zip(subimage.grid)
            .enumerate()
            .take_while(|&(i, (ref info, _))| {
                i < subimage.nb_meta_channels
                    || (info.width <= group_dim && info.height <= group_dim)
            })
            .map(|(_, x)| x)
            .unzip();
        Ok(TransformedModularSubimage {
            channel_info,
            grid: grids,
            ..subimage
        })
    }

    pub fn prepare_groups(
        &mut self,
        pass_shifts: &std::collections::BTreeMap<u32, (i32, i32)>,
    ) -> Result<TransformedGlobalModular<'_, S>> {
        assert_ne!(self.group_dim, 0);

        let num_passes = *pass_shifts.last_key_value().unwrap().0 as usize + 1;

        let group_dim = self.group_dim;
        let group_dim_shift = group_dim.trailing_zeros();
        let bit_depth = self.bit_depth;
        let subimage = self.prepare_subimage()?;
        let it = subimage
            .channel_info
            .into_iter()
            .zip(subimage.grid)
            .enumerate()
            .skip_while(|&(i, (ref info, _))| {
                i < subimage.nb_meta_channels
                    || (info.width <= group_dim && info.height <= group_dim)
            });

        let mut lf_groups = Vec::new();
        let mut pass_groups = Vec::with_capacity(num_passes);
        pass_groups.resize_with(num_passes, Vec::new);
        for (i, (info, grid)) in it {
            let ModularChannelInfo {
                original_width,
                original_height,
                hshift,
                vshift,
                original_shift,
                ..
            } = info;
            assert!(hshift >= 0 && vshift >= 0);

            let grid = match grid {
                TransformedGrid::Single(g) => g,
                TransformedGrid::Merged { leader, .. } => leader,
            };
            tracing::trace!(
                i,
                width = grid.width(),
                height = grid.height(),
                hshift,
                vshift
            );

            let (groups, grids) = if hshift < 3 || vshift < 3 {
                let shift = hshift.min(vshift); // shift < 3
                let pass_idx = *pass_shifts
                    .iter()
                    .find(|&(_, &(minshift, maxshift))| (minshift..maxshift).contains(&shift))
                    .unwrap()
                    .0;
                let pass_idx = pass_idx as usize;

                let group_width = group_dim >> hshift;
                let group_height = group_dim >> vshift;
                if group_width == 0 || group_height == 0 {
                    tracing::error!(
                        group_dim,
                        hshift,
                        vshift,
                        "Channel shift value too large after transform"
                    );
                    return Err(crate::Error::InvalidSqueezeParams);
                }

                let grids = grid.into_groups_with_fixed_count(
                    group_width as usize,
                    group_height as usize,
                    (original_width + group_dim - 1) as usize >> group_dim_shift,
                    (original_height + group_dim - 1) as usize >> group_dim_shift,
                );
                (&mut pass_groups[pass_idx], grids)
            } else {
                // hshift >= 3 && vshift >= 3
                let lf_group_width = group_dim >> (hshift - 3);
                let lf_group_height = group_dim >> (vshift - 3);
                if lf_group_width == 0 || lf_group_height == 0 {
                    tracing::error!(
                        group_dim,
                        hshift,
                        vshift,
                        "Channel shift value too large after transform"
                    );
                    return Err(crate::Error::InvalidSqueezeParams);
                }
                let grids = grid.into_groups_with_fixed_count(
                    lf_group_width as usize,
                    lf_group_height as usize,
                    (original_width + (group_dim << 3) - 1) as usize >> (group_dim_shift + 3),
                    (original_height + (group_dim << 3) - 1) as usize >> (group_dim_shift + 3),
                );
                (&mut lf_groups, grids)
            };

            if groups.is_empty() {
                groups.resize_with(grids.len(), || {
                    TransformedModularSubimage::empty(&subimage.header, &subimage.ma_ctx, bit_depth)
                });
            } else if groups.len() != grids.len() {
                panic!();
            }

            for (subimage, grid) in groups.iter_mut().zip(grids) {
                let width = grid.width() as u32;
                let height = grid.height() as u32;
                if width == 0 || height == 0 {
                    continue;
                }

                subimage.channel_info.push(ModularChannelInfo {
                    width,
                    height,
                    original_width: width << hshift,
                    original_height: height << vshift,
                    hshift,
                    vshift,
                    original_shift,
                });
                subimage.grid.push(grid.into());
                subimage.partial = true;
            }
        }

        Ok(TransformedGlobalModular {
            lf_groups,
            pass_groups,
        })
    }

    pub fn prepare_subimage(&mut self) -> Result<TransformedModularSubimage<'_, S>> {
        self.prepare_subimage_with_workspace(None)
    }

    /// Prepare the subimage with a charged, independent MA entropy owner.
    pub fn prepare_subimage_with_workspace(
        &mut self,
        workspace: Option<&AllocTracker>,
    ) -> Result<TransformedModularSubimage<'_, S>> {
        let mut storage = TransformStorage {
            workspace,
            channel_charge: None,
            grid_charge: None,
        };
        let (channel_charge, mut channels) = self.channels.copy_descriptors(workspace)?;
        storage.channel_charge = channel_charge;
        let (_meta_charge, mut meta_channel_grids) =
            reserve_workspace_items(self.meta_channels.len(), workspace)?;
        meta_channel_grids.extend(self.meta_channels.iter_mut().map(MutableSubgrid::from));
        let (grid_charge, mut grids) =
            reserve_workspace_items(self.image_channels.len(), workspace)?;
        storage.grid_charge = grid_charge;
        grids.extend(
            self.image_channels
                .iter_mut()
                .map(|grid| grid.as_subgrid_mut().into()),
        );
        for tr in &self.header.transform {
            tr.transform_channels(
                &mut channels,
                &mut meta_channel_grids,
                &mut grids,
                &mut storage,
            )?;
        }

        let channel_info = channels.info;
        let (header, ma_ctx) = if let Some(workspace) = workspace {
            (
                self.header.try_clone_with_workspace(workspace)?,
                self.ma_ctx.try_clone_with_workspace(workspace)?,
            )
        } else {
            (self.header.clone(), self.ma_ctx.clone())
        };
        Ok(TransformedModularSubimage {
            header,
            ma_ctx,
            bit_depth: self.bit_depth,
            nb_meta_channels: channels.nb_meta_channels as usize,
            channel_info,
            grid: grids,
            descriptor_charges: (storage.channel_charge, storage.grid_charge),
            partial: true,
        })
    }
}

#[derive(Debug)]
pub struct TransformedGlobalModular<'dest, S: Sample> {
    pub lf_groups: Vec<TransformedModularSubimage<'dest, S>>,
    pub pass_groups: Vec<Vec<TransformedModularSubimage<'dest, S>>>,
}

#[derive(Debug)]
pub struct TransformedModularSubimage<'dest, S: Sample> {
    header: ModularHeader,
    ma_ctx: MaConfig,
    bit_depth: u32,
    nb_meta_channels: usize,
    channel_info: Vec<ModularChannelInfo>,
    grid: Vec<TransformedGrid<'dest, S>>,
    descriptor_charges: (Option<AllocHandle>, Option<AllocHandle>),
    partial: bool,
}

impl<S: Sample> TransformedModularSubimage<'_, S> {
    fn empty(header: &ModularHeader, ma_ctx: &MaConfig, bit_depth: u32) -> Self {
        Self {
            header: header.clone(),
            ma_ctx: ma_ctx.clone(),
            bit_depth,
            nb_meta_channels: 0,
            channel_info: Vec::new(),
            grid: Vec::new(),
            descriptor_charges: (None, None),
            partial: false,
        }
    }
}

impl<'dest, S: Sample> TransformedModularSubimage<'dest, S> {
    pub fn is_empty(&self) -> bool {
        self.channel_info.is_empty()
    }

    pub fn is_partial(&self) -> bool {
        self.partial
    }

    pub fn recursive(
        self,
        bitstream: &mut Bitstream,
        global_ma_config: Option<&MaConfig>,
        tracker: Option<&AllocTracker>,
    ) -> Result<RecursiveModularImage<'dest, S>> {
        let channels = crate::ModularChannels {
            info: self.channel_info,
            nb_meta_channels: 0,
        };
        let (header, ma_ctx) = crate::read_and_validate_local_modular_header(
            bitstream,
            &channels,
            global_ma_config,
            tracker,
            None,
        )?;

        let mut image = RecursiveModularImage {
            header,
            ma_ctx,
            bit_depth: self.bit_depth,
            channels,
            meta_channels: Vec::new(),
            image_channels: self.grid,
            _descriptor_charges: self.descriptor_charges,
        };
        for tr in &image.header.transform {
            tr.prepare_meta_channels(&mut image.meta_channels, tracker)?;
        }
        Ok(image)
    }

    pub fn finish(self, pool: &jxl_threadpool::JxlThreadPool) -> bool {
        self.finish_with_workspace(pool, None)
            .expect("cannot finish Modular transforms")
    }

    /// Finish the inverse transforms before returning a controlled reconstruction.
    pub fn finish_with_workspace(
        mut self,
        pool: &jxl_threadpool::JxlThreadPool,
        workspace: Option<&AllocTracker>,
    ) -> Result<bool> {
        for tr in self.header.transform.iter().rev() {
            tr.inverse(
                &mut self.grid,
                self.bit_depth,
                pool,
                workspace,
                &mut self.descriptor_charges.1,
            )?;
        }
        Ok(!self.partial)
    }
}

impl<S: Sample> TransformedModularSubimage<'_, S> {
    fn decode_inner(
        &mut self,
        bitstream: &mut Bitstream,
        stream_index: u32,
        workspace: Option<&AllocTracker>,
    ) -> Result<()> {
        let span = tracing::span!(tracing::Level::TRACE, "decode channels", stream_index);
        let _guard = span.enter();

        let dist_multiplier = self
            .channel_info
            .iter()
            .map(|info| info.width)
            .max()
            .unwrap_or(0);

        let _tree_list_charge = workspace
            .map(|tracker| tracker.alloc::<Option<FlatMaTree>>(self.channel_info.len()))
            .transpose()?;
        let mut ma_tree_list = Vec::new();
        ma_tree_list
            .try_reserve_exact(self.channel_info.len())
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;

        let mut decoder_and_charge = if let Some(workspace) = workspace {
            let (decoder, charge) = self.ma_ctx.decoder().try_clone_with_workspace(workspace)?;
            (decoder, Some(charge))
        } else {
            (self.ma_ctx.decoder().clone(), None)
        };
        let decoder = &mut decoder_and_charge.0;
        decoder.begin(bitstream)?;
        for (i, info) in self.channel_info.iter().enumerate() {
            if info.width == 0 || info.height == 0 {
                ma_tree_list.push(None);
                continue;
            }

            let filtered_prev_len = self.channel_info[..i]
                .iter()
                .filter(|prev_info| {
                    info.width == prev_info.width
                        && info.height == prev_info.height
                        && info.hshift == prev_info.hshift
                        && info.vshift == prev_info.vshift
                })
                .count();

            let ma_tree = self.ma_ctx.make_flat_tree_with_workspace(
                i as u32,
                stream_index,
                filtered_prev_len as u32,
                workspace,
            )?;
            ma_tree_list.push(Some(ma_tree));
        }

        if let Some(mut rle_decoder) = decoder.as_rle() {
            let is_fast_lossless = ma_tree_list.iter().all(|ma_tree| {
                ma_tree
                    .as_ref()
                    .map(|ma_tree| {
                        matches!(
                            ma_tree.single_node(),
                            Some(MaTreeLeafClustered {
                                predictor: Predictor::Gradient,
                                offset: 0,
                                multiplier: 1,
                                ..
                            })
                        )
                    })
                    .unwrap_or(true)
            });

            if is_fast_lossless {
                tracing::trace!("libjxl fast-lossless");
                let mut rle_state = RleState::<S>::new();

                for (ma_tree, grid) in ma_tree_list.into_iter().zip(&mut self.grid) {
                    let Some(ma_tree) = ma_tree else {
                        continue;
                    };

                    let node = ma_tree.single_node().unwrap();
                    let cluster = node.cluster;
                    decode_fast_lossless(
                        bitstream,
                        &mut rle_decoder,
                        &mut rle_state,
                        cluster,
                        grid.grid_mut(),
                    );
                }

                rle_state.check_error()?;
                // Prefix code doesn't have checksum
                return Ok(());
            }
        }

        let wp_header = &self.header.wp_params;
        let mut predictor = PredictorState::new().with_workspace(workspace);
        let mut previous = PreviousChannels::new(
            workspace,
            ma_tree_list.len(),
            ma_tree_list
                .iter()
                .flatten()
                .map(FlatMaTree::max_prev_channel_depth)
                .max()
                .unwrap_or(0),
        )?;
        for ((info, ma_tree), grid) in self
            .channel_info
            .iter()
            .zip(ma_tree_list)
            .zip(&mut self.grid)
        {
            let Some(ma_tree) = ma_tree else {
                continue;
            };
            let key = (info.width, info.height, info.hshift, info.vshift);

            if let Some(node) = ma_tree.single_node() {
                decode_single_node(
                    bitstream,
                    decoder,
                    dist_multiplier,
                    &mut predictor,
                    wp_header,
                    grid.grid_mut(),
                    node,
                )?;
            } else if let Some(table) = ma_tree.simple_table(workspace)? {
                decode_simple_table(
                    bitstream,
                    decoder,
                    dist_multiplier,
                    &mut predictor,
                    wp_header,
                    grid.grid_mut(),
                    &table,
                )?;
            } else {
                let grid = grid.grid_mut();
                let filtered_prev = previous.matching(key, ma_tree.max_prev_channel_depth())?;
                let wp_header = ma_tree.need_self_correcting().then_some(wp_header);
                predictor.try_reset(grid.width() as u32, filtered_prev, wp_header)?;
                decode_slow(
                    bitstream,
                    decoder,
                    dist_multiplier,
                    &ma_tree,
                    &mut predictor,
                    grid,
                )?;
            }

            previous.record(key, grid.grid());
        }

        decoder.finalize()?;
        Ok(())
    }

    pub fn decode(
        &mut self,
        bitstream: &mut Bitstream,
        stream_index: u32,
        allow_partial: bool,
    ) -> Result<()> {
        self.decode_with_workspace(bitstream, stream_index, allow_partial, None)
    }

    /// Decode and charge the temporary tree descriptor list and decoder clone.
    ///
    /// Tree contents, LZ77 history growth and other scratch have separate owners.
    pub fn decode_with_workspace(
        &mut self,
        bitstream: &mut Bitstream,
        stream_index: u32,
        allow_partial: bool,
        workspace: Option<&AllocTracker>,
    ) -> Result<()> {
        match self.decode_inner(bitstream, stream_index, workspace) {
            Err(e) if e.unexpected_eof() && allow_partial => {
                tracing::debug!("Partially decoded Modular image");
            }
            Err(e) => return Err(e),
            Ok(_) => {
                self.partial = false;
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct RecursiveModularImage<'dest, S: Sample> {
    header: ModularHeader,
    ma_ctx: MaConfig,
    bit_depth: u32,
    channels: ModularChannels,
    meta_channels: Vec<AlignedGrid<S>>,
    image_channels: Vec<TransformedGrid<'dest, S>>,
    _descriptor_charges: (Option<AllocHandle>, Option<AllocHandle>),
}

impl<S: Sample> RecursiveModularImage<'_, S> {
    pub fn prepare_subimage(&mut self) -> Result<TransformedModularSubimage<'_, S>> {
        let mut storage = TransformStorage {
            workspace: None,
            channel_charge: None,
            grid_charge: None,
        };
        let mut channels = self.channels.clone();
        let mut meta_channel_grids = self
            .meta_channels
            .iter_mut()
            .map(|g| {
                let width = g.width();
                let height = g.height();
                MutableSubgrid::from_buf(g.buf_mut(), width, height, width)
            })
            .collect::<Vec<_>>();
        let mut grids = self
            .image_channels
            .iter_mut()
            .map(|g| g.reborrow())
            .collect();
        for tr in &self.header.transform {
            tr.transform_channels(
                &mut channels,
                &mut meta_channel_grids,
                &mut grids,
                &mut storage,
            )?;
        }

        let channel_info = channels.info;
        Ok(TransformedModularSubimage {
            header: self.header.clone(),
            ma_ctx: self.ma_ctx.clone(),
            bit_depth: self.bit_depth,
            nb_meta_channels: channels.nb_meta_channels as usize,
            channel_info,
            grid: grids,
            descriptor_charges: (None, None),
            partial: true,
        })
    }
}

type ChannelShape = (u32, u32, i32, i32);

enum PreviousChannels<'dest, 'grid, S: Sample> {
    Ordinary(HashMap<ChannelShape, Vec<&'grid MutableSubgrid<'dest, S>>>),
    Bounded {
        history: Vec<(ChannelShape, &'grid MutableSubgrid<'dest, S>)>,
        matches: Vec<&'grid MutableSubgrid<'dest, S>>,
        _history_charge: AllocHandle,
        _matches_charge: AllocHandle,
    },
    Unused,
}

impl<'dest, 'grid, S: Sample> PreviousChannels<'dest, 'grid, S> {
    fn new(workspace: Option<&AllocTracker>, channels: usize, depth: usize) -> Result<Self> {
        let Some(workspace) = workspace else {
            return Ok(Self::Ordinary(HashMap::new()));
        };
        if depth == 0 {
            return Ok(Self::Unused);
        }
        let history_charge =
            workspace.alloc::<(ChannelShape, &MutableSubgrid<'dest, S>)>(channels)?;
        let matches_charge = workspace.alloc::<&MutableSubgrid<'dest, S>>(depth)?;
        let reserve_error = |_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into());
        let mut history = Vec::new();
        history.try_reserve_exact(channels).map_err(reserve_error)?;
        let mut matches = Vec::new();
        matches.try_reserve_exact(depth).map_err(reserve_error)?;
        Ok(Self::Bounded {
            history,
            matches,
            _history_charge: history_charge,
            _matches_charge: matches_charge,
        })
    }

    fn matching(
        &mut self,
        shape: ChannelShape,
        depth: usize,
    ) -> Result<&[&'grid MutableSubgrid<'dest, S>]> {
        if depth == 0 {
            return Ok(&[]);
        }
        let matches = match self {
            Self::Ordinary(groups) => groups.get(&shape).map(Vec::as_slice).unwrap_or_default(),
            Self::Bounded {
                history, matches, ..
            } => {
                matches.clear();
                matches.extend(
                    history
                        .iter()
                        .rev()
                        .filter(|(seen, _)| *seen == shape)
                        .take(depth)
                        .map(|(_, grid)| *grid),
                );
                matches
            }
            Self::Unused => return Err(crate::Error::InvalidMaTree),
        };
        matches.get(..depth).ok_or(crate::Error::InvalidMaTree)
    }

    fn record(&mut self, shape: ChannelShape, grid: &'grid MutableSubgrid<'dest, S>) {
        match self {
            Self::Ordinary(groups) => groups.entry(shape).or_default().insert(0, grid),
            Self::Bounded { history, .. } => history.push((shape, grid)),
            Self::Unused => {}
        }
    }
}

struct RleState<S: Sample> {
    value: S,
    repeat: u32,
    error: Option<jxl_coding::Error>,
}

impl<S: Sample> RleState<S> {
    #[inline]
    fn new() -> Self {
        Self {
            value: S::default(),
            repeat: 0,
            error: None,
        }
    }

    #[inline(always)]
    fn decode(
        &mut self,
        bitstream: &mut Bitstream,
        decoder: &mut DecoderRleMode,
        cluster: u8,
    ) -> S {
        if self.repeat == 0 {
            let result = decoder.read_varint_clustered(bitstream, cluster);
            match result {
                Ok(RleToken::Value(v)) => {
                    self.value = S::unpack_signed_u32(v);
                    self.repeat = 1;
                }
                Ok(RleToken::Repeat(len)) => {
                    self.repeat = len;
                }
                Err(e) if self.error.is_none() => {
                    self.error = Some(e);
                }
                _ => {}
            }
        }

        self.repeat = self.repeat.wrapping_sub(1);
        self.value
    }

    #[inline]
    fn check_error(&mut self) -> Result<()> {
        let error = self.error.take();
        if let Some(error) = error {
            Err(error.into())
        } else {
            Ok(())
        }
    }
}

fn decode_single_node<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    predictor_state: &mut PredictorState<S>,
    wp_header: &WpHeader,
    grid: &mut MutableSubgrid<S>,
    node: &MaTreeLeafClustered,
) -> Result<()> {
    let &MaTreeLeafClustered {
        cluster,
        predictor,
        offset,
        multiplier,
    } = node;
    tracing::trace!(cluster, ?predictor, "Single MA tree node");

    let height = grid.height();
    let single_token = decoder.single_token(cluster);
    match (predictor, single_token) {
        (Predictor::Zero, Some(token)) => {
            tracing::trace!("Single token in cluster, Zero predictor: hyper fast path");
            let value = S::unpack_signed_u32(token).wrapping_muladd_i32(multiplier as i32, offset);
            for y in 0..height {
                grid.get_row_mut(y).fill(value);
            }
            Ok(())
        }
        (Predictor::Zero, None) => {
            tracing::trace!("Zero predictor: fast path");
            for y in 0..height {
                let row = grid.get_row_mut(y);
                for out in row {
                    let token = decoder.read_varint_with_multiplier_clustered(
                        bitstream,
                        cluster,
                        dist_multiplier,
                    )?;
                    *out =
                        S::unpack_signed_u32(token).wrapping_muladd_i32(multiplier as i32, offset);
                }
            }
            Ok(())
        }
        (Predictor::Gradient, _) if offset == 0 && multiplier == 1 => {
            tracing::trace!("Simple gradient: quite fast path");
            decode_simple_grad(bitstream, decoder, cluster, dist_multiplier, grid)
        }
        _ => {
            let wp_header = (predictor == Predictor::SelfCorrecting).then_some(wp_header);
            predictor_state.try_reset(grid.width() as u32, &[], wp_header)?;
            decode_single_node_slow(
                bitstream,
                decoder,
                dist_multiplier,
                node,
                predictor_state,
                grid,
            )
        }
    }
}

#[inline(never)]
fn decode_fast_lossless<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut DecoderRleMode,
    rle_state: &mut RleState<S>,
    cluster: u8,
    grid: &mut MutableSubgrid<S>,
) {
    let height = grid.height();

    {
        let mut w = S::default();
        let out_row = grid.get_row_mut(0);
        for out in &mut *out_row {
            let token = rle_state.decode(bitstream, decoder, cluster);
            w = w.add(token);
            *out = w;
        }
    }

    for y in 1..height {
        let (u, mut d) = grid.split_vertical(y);
        let prev_row = u.get_row(y - 1);
        let out_row = d.get_row_mut(0);

        let token = rle_state.decode(bitstream, decoder, cluster);
        let mut w = token.add(prev_row[0]);
        out_row[0] = w;

        for (window, out) in prev_row.windows(2).zip(&mut out_row[1..]) {
            let nw = window[0];
            let n = window[1];
            let pred = S::grad_clamped(n, w, nw);

            let token = rle_state.decode(bitstream, decoder, cluster);
            w = token.add(pred);
            *out = w;
        }
    }
}

#[inline(never)]
fn decode_simple_grad<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    cluster: u8,
    dist_multiplier: u32,
    grid: &mut MutableSubgrid<S>,
) -> Result<()> {
    let width = grid.width();
    let height = grid.height();

    {
        let mut w = S::default();
        let out_row = grid.get_row_mut(0);
        for out in out_row[..width].iter_mut() {
            let token = decoder.read_varint_with_multiplier_clustered(
                bitstream,
                cluster,
                dist_multiplier,
            )?;
            w = S::unpack_signed_u32(token).add(w);
            *out = w;
        }
    }

    for y in 1..height {
        let (u, mut d) = grid.split_vertical(y);
        let prev_row = u.get_row(y - 1);
        let out_row = d.get_row_mut(0);

        let token =
            decoder.read_varint_with_multiplier_clustered(bitstream, cluster, dist_multiplier)?;
        let mut w = S::unpack_signed_u32(token).add(prev_row[0]);
        out_row[0] = w;

        for (window, out) in prev_row.windows(2).zip(&mut out_row[1..]) {
            let nw = window[0];
            let n = window[1];
            let pred = S::grad_clamped(n, w, nw);

            let token = decoder.read_varint_with_multiplier_clustered(
                bitstream,
                cluster,
                dist_multiplier,
            )?;
            let value = S::unpack_signed_u32(token).add(pred);
            *out = value;
            w = value;
        }
    }

    Ok(())
}

#[inline(always)]
fn decode_one<S: Sample, const EDGE: bool>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    leaf: &MaTreeLeafClustered,
    properties: &Properties<S>,
) -> Result<S> {
    let diff = S::unpack_signed_u32(decoder.read_varint_with_multiplier_clustered(
        bitstream,
        leaf.cluster,
        dist_multiplier,
    )?);
    let diff = diff.wrapping_muladd_i32(leaf.multiplier as i32, leaf.offset);
    let predictor = leaf.predictor;
    let sample_prediction = predictor.predict::<_, EDGE>(properties);
    Ok(diff.add(S::from_i32(sample_prediction)))
}

#[inline(never)]
fn decode_single_node_slow<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    leaf: &MaTreeLeafClustered,
    predictor: &mut PredictorState<S>,
    grid: &mut MutableSubgrid<S>,
) -> Result<()> {
    let height = grid.height();
    for y in 0..2usize.min(height) {
        let row = grid.get_row_mut(y);

        for out in row.iter_mut() {
            let properties = predictor.properties::<true>();
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    for y in 2..height {
        let row = grid.get_row_mut(y);
        let (row_left, row_middle, row_right) = if row.len() <= 4 {
            (row, [].as_mut(), [].as_mut())
        } else {
            let (l, m) = row.split_at_mut(2);
            let (m, r) = m.split_at_mut(m.len() - 2);
            (l, m, r)
        };

        for out in row_left {
            let properties = predictor.properties::<true>();
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_middle {
            let properties = predictor.properties::<false>();
            let true_value =
                decode_one::<_, false>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_right {
            let properties = predictor.properties::<true>();
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    Ok(())
}

fn decode_simple_table<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    predictor_state: &mut PredictorState<S>,
    wp_header: &WpHeader,
    grid: &mut MutableSubgrid<S>,
    table: &SimpleMaTable,
) -> Result<()> {
    let &SimpleMaTable {
        decision_prop,
        value_base,
        predictor,
        offset,
        multiplier,
        ref cluster_table,
        ..
    } = table;

    if offset == 0 && multiplier == 1 && decision_prop == 9 && predictor == Predictor::Gradient {
        return decode_gradient_table(
            bitstream,
            decoder,
            dist_multiplier,
            grid,
            value_base,
            cluster_table,
        );
    }

    decode_simple_table_slow(
        bitstream,
        decoder,
        dist_multiplier,
        predictor_state,
        wp_header,
        grid,
        table,
    )
}

#[inline(always)]
fn cluster_from_table(sample: i32, value_base: i32, cluster_table: &[u8]) -> u8 {
    let index = sample
        .saturating_sub(value_base)
        .clamp(0, cluster_table.len() as i32 - 1);
    cluster_table[index as usize]
}

fn decode_gradient_table<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    grid: &mut MutableSubgrid<S>,
    value_base: i32,
    cluster_table: &[u8],
) -> Result<()> {
    tracing::trace!("Gradient-only lookup table");

    let width = grid.width();
    let height = grid.height();

    {
        let mut w = S::default();
        let out_row = grid.get_row_mut(0);
        for out in out_row[..width].iter_mut() {
            let cluster = cluster_from_table(w.to_i32(), value_base, cluster_table);
            let token = decoder.read_varint_with_multiplier_clustered(
                bitstream,
                cluster,
                dist_multiplier,
            )?;
            w = S::unpack_signed_u32(token).add(w);
            *out = w;
        }
    }

    for y in 1..height {
        let (u, mut d) = grid.split_vertical(y);
        let prev_row = u.get_row(y - 1);
        let out_row = d.get_row_mut(0);

        let cluster = cluster_from_table(prev_row[0].to_i32(), value_base, cluster_table);
        let token =
            decoder.read_varint_with_multiplier_clustered(bitstream, cluster, dist_multiplier)?;
        let mut w = S::unpack_signed_u32(token).add(prev_row[0]);
        out_row[0] = w;

        for (window, out) in prev_row.windows(2).zip(&mut out_row[1..]) {
            let nw = window[0];
            let n = window[1];
            let prop = n
                .to_i32()
                .wrapping_add(w.to_i32())
                .wrapping_sub(nw.to_i32());
            let pred = S::grad_clamped(n, w, nw);

            let cluster = cluster_from_table(prop, value_base, cluster_table);
            let token = decoder.read_varint_with_multiplier_clustered(
                bitstream,
                cluster,
                dist_multiplier,
            )?;
            let value = S::unpack_signed_u32(token).add(pred);
            *out = value;
            w = value;
        }
    }

    Ok(())
}

#[inline(always)]
fn decode_table_one<S: Sample, const EDGE: bool>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    table: &SimpleMaTable,
    properties: &Properties<S>,
) -> Result<S> {
    let prop_value = properties.get(table.decision_prop as usize);

    let cluster = cluster_from_table(prop_value, table.value_base, &table.cluster_table);

    let diff = S::unpack_signed_u32(decoder.read_varint_with_multiplier_clustered(
        bitstream,
        cluster,
        dist_multiplier,
    )?);
    let diff = diff.wrapping_muladd_i32(table.multiplier as i32, table.offset);
    let predictor = table.predictor;
    let sample_prediction = predictor.predict::<_, EDGE>(properties);
    Ok(diff.add(S::from_i32(sample_prediction)))
}

#[inline(never)]
fn decode_simple_table_slow<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    predictor_state: &mut PredictorState<S>,
    wp_header: &WpHeader,
    grid: &mut MutableSubgrid<S>,
    table: &SimpleMaTable,
) -> Result<()> {
    tracing::trace!("Slow lookup table");

    let need_wp_header = table.decision_prop == 15 || table.predictor == Predictor::SelfCorrecting;
    let wp_header = need_wp_header.then_some(wp_header);
    predictor_state.try_reset(grid.width() as u32, &[], wp_header)?;

    let height = grid.height();
    for y in 0..2usize.min(height) {
        let row = grid.get_row_mut(y);

        for out in row.iter_mut() {
            let properties = predictor_state.properties::<true>();
            let true_value = decode_table_one::<_, true>(
                bitstream,
                decoder,
                dist_multiplier,
                table,
                &properties,
            )?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    for y in 2..height {
        let row = grid.get_row_mut(y);
        let (row_left, row_middle, row_right) = if row.len() <= 4 {
            (row, [].as_mut(), [].as_mut())
        } else {
            let (l, m) = row.split_at_mut(2);
            let (m, r) = m.split_at_mut(m.len() - 2);
            (l, m, r)
        };

        for out in row_left {
            let properties = predictor_state.properties::<true>();
            let true_value = decode_table_one::<_, true>(
                bitstream,
                decoder,
                dist_multiplier,
                table,
                &properties,
            )?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_middle {
            let properties = predictor_state.properties::<false>();
            let true_value = decode_table_one::<_, false>(
                bitstream,
                decoder,
                dist_multiplier,
                table,
                &properties,
            )?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_right {
            let properties = predictor_state.properties::<true>();
            let true_value = decode_table_one::<_, true>(
                bitstream,
                decoder,
                dist_multiplier,
                table,
                &properties,
            )?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    Ok(())
}

#[inline(never)]
fn decode_slow<S: Sample>(
    bitstream: &mut Bitstream,
    decoder: &mut Decoder,
    dist_multiplier: u32,
    ma_tree: &FlatMaTree,
    predictor: &mut PredictorState<S>,
    grid: &mut MutableSubgrid<S>,
) -> Result<()> {
    let height = grid.height();
    for y in 0..2usize.min(height) {
        let row = grid.get_row_mut(y);

        for out in row.iter_mut() {
            let properties = predictor.properties::<true>();
            let leaf = ma_tree.get_leaf(&properties);
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    for y in 2..height {
        let row = grid.get_row_mut(y);
        let (row_left, row_middle, row_right) = if row.len() <= 4 {
            (row, [].as_mut(), [].as_mut())
        } else {
            let (l, m) = row.split_at_mut(2);
            let (m, r) = m.split_at_mut(m.len() - 2);
            (l, m, r)
        };

        for out in row_left {
            let properties = predictor.properties::<true>();
            let leaf = ma_tree.get_leaf(&properties);
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_middle {
            let properties = predictor.properties::<false>();
            let leaf = ma_tree.get_leaf(&properties);
            let true_value =
                decode_one::<_, false>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
        for out in row_right {
            let properties = predictor.properties::<true>();
            let leaf = ma_tree.get_leaf(&properties);
            let true_value =
                decode_one::<_, true>(bitstream, decoder, dist_multiplier, leaf, &properties)?;
            *out = true_value;
            properties.record(true_value.to_i32());
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subimage_storage_uses_the_exact_descriptor_budget() {
        let bytes = 3 * size_of::<ModularChannelInfo>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        assert!(reserve_workspace_items::<ModularChannelInfo>(3, Some(&workspace)).is_err());
        workspace.expand_limit(1);
        let (charge, descriptors) =
            reserve_workspace_items::<ModularChannelInfo>(3, Some(&workspace)).unwrap();
        assert_eq!(descriptors.capacity(), 3);
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(descriptors);
        drop(charge);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }

    #[test]
    fn palette_members_remain_ordered_and_charged_across_merge_growth() {
        let bytes = size_of::<TransformedGrid<'_, i16>>();
        let workspace = AllocTracker::with_limit(4 * bytes - 1);
        let mut leader_data = [10i16];
        let mut first_data = [11i16];
        let mut second_data = [12i16];
        let mut retry_data = [12i16];
        let mut leader = TransformedGrid::from(MutableSubgrid::from_buf(&mut leader_data, 1, 1, 1));
        let (charge, mut members) = reserve_workspace_items(1, Some(&workspace)).unwrap();
        members.push(TransformedGrid::from(MutableSubgrid::from_buf(
            &mut first_data,
            1,
            1,
            1,
        )));
        leader.merge(members, charge, Some(&workspace)).unwrap();

        let (charge, mut incoming) = reserve_workspace_items(1, Some(&workspace)).unwrap();
        incoming.push(TransformedGrid::from(MutableSubgrid::from_buf(
            &mut second_data,
            1,
            1,
            1,
        )));
        assert!(leader.merge(incoming, charge, Some(&workspace)).is_err());
        let TransformedGrid::Merged { ref members, .. } = leader else {
            panic!("expected the first accepted member");
        };
        assert_eq!(members.len(), 1);
        assert_eq!(*members[0].grid().get_ref(0, 0), 11);

        workspace.expand_limit(1);
        let (charge, mut retry) = reserve_workspace_items(1, Some(&workspace)).unwrap();
        retry.push(TransformedGrid::from(MutableSubgrid::from_buf(
            &mut retry_data,
            1,
            1,
            1,
        )));
        leader.merge(retry, charge, Some(&workspace)).unwrap();
        let TransformedGrid::Merged { ref members, .. } = leader else {
            panic!("expected both members");
        };
        assert_eq!(*leader.grid().get_ref(0, 0), 10);
        assert_eq!(
            members
                .iter()
                .map(|member| *member.grid().get_ref(0, 0))
                .collect::<Vec<_>>(),
            [11, 12]
        );
        assert!(workspace.alloc::<u8>(2 * bytes + 1).is_err());
        assert!(workspace.alloc::<u8>(2 * bytes).is_ok());
        drop(leader);
        assert!(workspace.alloc::<u8>(4 * bytes).is_ok());
    }

    #[test]
    fn previous_channels_use_the_exact_budget_and_keep_the_latest_matching_shape() {
        let bytes = 3 * std::mem::size_of::<(ChannelShape, &MutableSubgrid<'_, i16>)>()
            + 2 * std::mem::size_of::<&MutableSubgrid<'_, i16>>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        assert!(PreviousChannels::<i16>::new(Some(&workspace), 3, 2).is_err());
        assert!(workspace.alloc::<u8>(bytes - 1).is_ok());
        workspace.expand_limit(1);
        let mut previous = PreviousChannels::new(Some(&workspace), 3, 2).unwrap();
        assert!(workspace.alloc::<u8>(1).is_err());

        let mut first = AlignedGrid::<i16>::with_alloc_tracker(1, 1, None).unwrap();
        let mut other = AlignedGrid::<i16>::with_alloc_tracker(1, 1, None).unwrap();
        let mut newest = AlignedGrid::<i16>::with_alloc_tracker(1, 1, None).unwrap();
        let first = first.as_subgrid_mut();
        let other = other.as_subgrid_mut();
        let newest = newest.as_subgrid_mut();
        let shape = (1, 1, 0, 0);
        previous.record(shape, &first);
        previous.record((1, 1, -1, 0), &other);
        previous.record(shape, &newest);
        let matching = previous.matching(shape, 2).unwrap();
        assert!(std::ptr::eq(matching[0], &newest));
        assert!(std::ptr::eq(matching[1], &first));
        drop(previous);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }
}
