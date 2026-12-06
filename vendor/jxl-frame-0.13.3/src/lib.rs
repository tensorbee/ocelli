//! This crate provides types related to JPEG XL frames.
//!
//! A JPEG XL image contains one or more frames. A frame represents single unit of image that can
//! be displayed or referenced by other frames.
//!
//! A frame consists of a few components:
//! - [Frame header][FrameHeader].
//! - [Table of contents (TOC)][data::Toc].
//! - Actual frame data, in the following order, potentially permuted as specified in the TOC:
//!   - one [`LfGlobal`],
//!   - [`num_lf_groups`] [`LfGroup`]'s, in raster order,
//!   - one [`HfGlobal`], potentially empty for Modular frames, and
//!   - [`num_passes`] times [`num_groups`] [pass groups][data::decode_pass_group], in raster
//!     order.
//!
//! [`num_lf_groups`]: FrameHeader::num_lf_groups
//! [`num_groups`]: FrameHeader::num_groups
//! [`num_passes`]: header::Passes::num_passes
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use jxl_bitstream::Bitstream;
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_image::ImageHeader;
use jxl_oxide_common::Bundle;

pub mod data;
mod error;
pub mod filter;
pub mod header;

pub use error::{Error, Result};
pub use header::FrameHeader;
use jxl_modular::Sample;
use jxl_modular::{MaConfig, image::TransformedModularSubimage};
use jxl_threadpool::JxlThreadPool;

use crate::data::*;

/// JPEG XL frame.
///
/// A frame represents a single unit of image that can be displayed or referenced by other frames.
#[derive(Debug)]
pub struct Frame<H = Arc<ImageHeader>> {
    image_header: H,
    state: FrameState,
}

#[derive(Debug)]
struct FrameState {
    pool: JxlThreadPool,
    tracker: Option<AllocTracker>,
    header: FrameHeader,
    toc: Toc,
    data: Vec<GroupData>,
    _group_descriptor_charge: Option<AllocHandle>,
    all_group_offsets: AllGroupOffsets,
    reading_data_index: usize,
    pass_shifts: OnceLock<BTreeMap<u32, (i32, i32)>>,
}

fn collect_pass_shifts(passes: &header::Passes) -> BTreeMap<u32, (i32, i32)> {
    let mut pass_shifts = BTreeMap::new();
    let mut maxshift = 3;
    for (&downsample, &last_pass) in passes.downsample.iter().zip(&passes.last_pass) {
        let minshift = downsample.trailing_zeros() as i32;
        pass_shifts.insert(last_pass, (minshift, maxshift));
        maxshift = minshift;
    }
    pass_shifts.insert(passes.num_passes - 1, (0, maxshift));
    pass_shifts
}

#[derive(Debug, Default)]
struct AllGroupOffsets {
    lf_group: AtomicUsize,
    hf_global: AtomicUsize,
    pass_group: AtomicUsize,
    has_error: AtomicUsize,
}

#[derive(Debug)]
struct GroupData {
    toc_group: TocGroup,
    bytes: Vec<u8>,
    handle: Option<AllocHandle>,
}

impl From<TocGroup> for GroupData {
    fn from(value: TocGroup) -> Self {
        Self {
            toc_group: value,
            bytes: Vec::new(),
            handle: None,
        }
    }
}

impl GroupData {
    fn ensure_allocated(&mut self, tracker: Option<&AllocTracker>) -> Result<()> {
        if let Some(tracker) = tracker {
            if self.handle.is_some() {
                return Ok(());
            }

            let size = self.toc_group.size as usize;
            let handle = tracker.alloc::<u8>(size)?;
            self.bytes.try_reserve_exact(size)?;
            self.handle = Some(handle);
        } else {
            let additional = (self.toc_group.size as usize).saturating_sub(self.bytes.capacity());
            self.bytes.try_reserve(additional)?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct FrameContext<'a> {
    pub image_header: Arc<ImageHeader>,
    pub tracker: Option<&'a AllocTracker>,
    pub pool: JxlThreadPool,
}

impl Bundle<FrameContext<'_>> for Frame {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, ctx: FrameContext) -> Result<Self> {
        let state = FrameState::parse(bitstream, &ctx.image_header, ctx.tracker, ctx.pool, None)?;
        Ok(Self {
            image_header: ctx.image_header,
            state,
        })
    }
}

impl Frame {
    pub fn clone_image_header(&self) -> Arc<ImageHeader> {
        Arc::clone(&self.image_header)
    }
}

impl Frame<ImageHeader> {
    /// Parse one final VarDCT frame with the declared dimensions and charge
    /// its retained group descriptors to a separate workspace tracker.
    /// The frame context's tracker still owns the group payload buffers.
    /// Retained TOC storage uses the same workspace tracker. Entropy decoder
    /// temporaries and other header storage are accounted for separately.
    pub fn parse_for_reconstruction(
        bitstream: &mut Bitstream,
        image_header: ImageHeader,
        tracker: &AllocTracker,
        pool: JxlThreadPool,
        dimensions: [u16; 2],
        workspace: &AllocTracker,
    ) -> Result<Self> {
        let [width, height] = dimensions.map(u32::from);
        if (image_header.size.width, image_header.size.height) != (width, height)
            || image_header.metadata.colour_encoding.want_icc()
            || !image_header.metadata.ec_info.is_empty()
            || image_header.metadata.preview.is_some()
            || image_header.metadata.animation.is_some()
        {
            return Err(jxl_bitstream::Error::ProfileConformance(
                "image header or allocation tracker differs from JPEG reconstruction",
            )
            .into());
        }
        let state = FrameState::parse(
            bitstream,
            &image_header,
            Some(tracker),
            pool,
            Some((dimensions, workspace)),
        )?;
        Ok(Self {
            image_header,
            state,
        })
    }
}

impl FrameState {
    #[inline(never)]
    fn feed_bytes<'buf>(&mut self, mut buf: &'buf [u8]) -> Result<&'buf [u8]> {
        while let Some(group_data) = self.data.get_mut(self.reading_data_index) {
            group_data.ensure_allocated(self.tracker.as_ref())?;
            let bytes_left = group_data.toc_group.size as usize - group_data.bytes.len();
            if buf.len() < bytes_left {
                group_data.bytes.extend_from_slice(buf);
                return Ok(&[]);
            }
            let (l, r) = buf.split_at(bytes_left);
            group_data.bytes.extend_from_slice(l);
            buf = r;
            self.reading_data_index += 1;
        }
        Ok(buf)
    }

    #[inline(never)]
    fn parse(
        bitstream: &mut Bitstream,
        image: &ImageHeader,
        tracker: Option<&AllocTracker>,
        pool: JxlThreadPool,
        reconstruction: Option<([u16; 2], &AllocTracker)>,
    ) -> Result<Self> {
        let tracker = tracker.cloned();

        bitstream.zero_pad_to_byte()?;
        let base_offset = bitstream.num_read_bits() / 8;
        let workspace = reconstruction.map(|(_, tracker)| tracker);
        let header = FrameHeader::parse_with_workspace(bitstream, image, workspace)?;

        if let Some(([width, height], _)) = reconstruction {
            let dimensions = (u32::from(width), u32::from(height));
            if (header.width, header.height) != dimensions
                || header.x0 != 0
                || header.y0 != 0
                || !header.is_last
                || !header.frame_type.is_normal_frame()
                || header.encoding != header::Encoding::VarDct
                || header.flags.use_lf_frame()
            {
                return Err(jxl_bitstream::Error::ProfileConformance(
                    "frame geometry or mode differs from JPEG reconstruction",
                )
                .into());
            }
        }

        let width = header.width as u64;
        let height = header.height as u64;
        if width > (1 << 30) {
            tracing::error!(width, "Frame width too large; limit is 2^30");
            return Err(jxl_bitstream::Error::ProfileConformance("frame width too large").into());
        }
        if height > (1 << 30) {
            tracing::error!(width, "Frame height too large; limit is 2^30");
            return Err(jxl_bitstream::Error::ProfileConformance("frame height too large").into());
        }
        if (width * height) > (1 << 40) {
            tracing::error!(
                area = width * height,
                "Frame area (width * height) too large; limit is 2^40"
            );
            return Err(jxl_bitstream::Error::ProfileConformance("frame area too large").into());
        }

        let has_extra = !header.ec_blending_info.is_empty();
        for blending_info in std::iter::once(&header.blending_info).chain(&header.ec_blending_info)
        {
            if blending_info.mode.use_alpha() && has_extra {
                let alpha_idx = blending_info.alpha_channel as usize;
                let Some(alpha_ec_info) = image.metadata.ec_info.get(alpha_idx) else {
                    tracing::error!(?blending_info, "blending_info.alpha_channel out of range");
                    return Err(jxl_bitstream::Error::ValidationFailed(
                        "blending_info.alpha_channel out of range",
                    )
                    .into());
                };
                if !alpha_ec_info.is_alpha() {
                    tracing::error!(
                        ?blending_info,
                        ?alpha_ec_info,
                        "blending_info.alpha_channel is not the type of Alpha",
                    );
                    return Err(jxl_bitstream::Error::ValidationFailed(
                        "blending_info.alpha_channel is not the type of Alpha",
                    )
                    .into());
                }
            }
        }

        if header.flags.use_lf_frame() && header.lf_level >= 4 {
            return Err(jxl_bitstream::Error::ValidationFailed("lf_level out of range").into());
        }

        let color_upsampling_shift = header.upsampling.trailing_zeros();
        for (ec_upsampling, ec_info) in header
            .ec_upsampling
            .iter()
            .zip(image.metadata.ec_info.iter())
        {
            let ec_upsampling_shift = ec_upsampling.trailing_zeros();
            let dim_shift = ec_info.dim_shift;

            if ec_upsampling_shift + dim_shift < color_upsampling_shift {
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "EC upsampling < color upsampling, which is invalid",
                )
                .into());
            }

            if ec_upsampling_shift + dim_shift > 6 {
                tracing::error!(
                    ec_upsampling,
                    dim_shift = ec_info.dim_shift,
                    "Cumulative EC upsampling factor is too large"
                );
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "cumulative EC upsampling factor is too large",
                )
                .into());
            }

            let actual_dim_shift = ec_upsampling_shift + dim_shift - color_upsampling_shift;

            if actual_dim_shift > 7 + header.group_size_shift {
                return Err(jxl_bitstream::Error::ValidationFailed("dim_shift too large").into());
            }
        }

        if header.width == 0 || header.height == 0 {
            return Err(jxl_bitstream::Error::ValidationFailed(
                "Invalid crop dimensions for frame: zero width or height",
            )
            .into());
        }

        let mut toc = Toc::parse_with_workspace(bitstream, &header, workspace)?;
        toc.adjust_offsets(base_offset);
        let groups = toc.groups_in_bitstream_order();
        let group_descriptor_charge = workspace
            .map(|tracker| tracker.alloc::<GroupData>(groups.len()))
            .transpose()?;
        let mut data = Vec::new();
        data.try_reserve_exact(groups.len())?;
        data.extend(groups.map(GroupData::from));

        let pass_shifts = OnceLock::new();
        if workspace.is_none() {
            pass_shifts.get_or_init(|| collect_pass_shifts(&header.passes));
        }

        Ok(Self {
            pool,
            tracker,
            header,
            toc,
            data,
            _group_descriptor_charge: group_descriptor_charge,
            all_group_offsets: AllGroupOffsets::default(),
            reading_data_index: 0,
            pass_shifts,
        })
    }
}

impl<H: Borrow<ImageHeader>> Frame<H> {
    #[inline]
    pub fn alloc_tracker(&self) -> Option<&AllocTracker> {
        self.state.tracker.as_ref()
    }

    pub fn image_header(&self) -> &ImageHeader {
        self.image_header.borrow()
    }

    /// Returns the frame header.
    pub fn header(&self) -> &FrameHeader {
        &self.state.header
    }

    /// Returns the TOC.
    ///
    /// See the documentation of [`Toc`] for details.
    pub fn toc(&self) -> &Toc {
        &self.state.toc
    }

    pub fn pass_shifts(&self) -> &BTreeMap<u32, (i32, i32)> {
        self.state.pass_shifts()
    }

    pub fn data(&self, group: TocGroupKind) -> Option<&[u8]> {
        let idx = self.state.toc.group_index_bitstream_order(group);
        self.state.data.get(idx).map(|b| &*b.bytes)
    }
}

impl<H: Borrow<ImageHeader>> Frame<H> {
    pub fn feed_bytes<'buf>(&mut self, buf: &'buf [u8]) -> Result<&'buf [u8]> {
        self.state.feed_bytes(buf)
    }

    #[inline]
    pub fn current_loading_group(&self) -> Option<TocGroup> {
        self.state
            .toc
            .groups_in_bitstream_order()
            .nth(self.state.reading_data_index)
    }

    #[inline]
    pub fn is_loading_done(&self) -> bool {
        self.state.reading_data_index >= self.state.data.len()
    }
}

impl<H: Borrow<ImageHeader>> Frame<H> {
    /// Return the reconstruction frame's shared workspace, if it has one.
    pub fn reconstruction_workspace(&self) -> Option<AllocTracker> {
        self.state.reconstruction_workspace()
    }

    pub fn try_parse_lf_global<S: Sample>(&self) -> Option<Result<LfGlobal<S>>> {
        self.state.try_parse_lf_global(self.image_header())
    }

    pub fn try_parse_lf_group<S: Sample>(
        &self,
        lf_global_vardct: Option<&LfGlobalVarDct>,
        global_ma_config: Option<&MaConfig>,
        mlf_group: Option<TransformedModularSubimage<S>>,
        lf_group_idx: u32,
    ) -> Option<Result<LfGroup<S>>> {
        self.state.try_parse_lf_group(
            self.image_header(),
            lf_global_vardct,
            global_ma_config,
            mlf_group,
            lf_group_idx,
        )
    }

    pub fn try_parse_hf_global<S: Sample>(
        &self,
        cached_lf_global: Option<&LfGlobal<S>>,
    ) -> Option<Result<HfGlobal>> {
        self.state
            .try_parse_hf_global(self.image_header(), cached_lf_global)
    }

    pub fn pass_group_bitstream(
        &self,
        pass_idx: u32,
        group_idx: u32,
    ) -> Option<Result<PassGroupBitstream<'_>>> {
        self.state
            .pass_group_bitstream(self.image_header(), pass_idx, group_idx)
    }
}

impl FrameState {
    fn pass_shifts(&self) -> &BTreeMap<u32, (i32, i32)> {
        self.pass_shifts
            .get_or_init(|| collect_pass_shifts(&self.header.passes))
    }

    fn reconstruction_workspace(&self) -> Option<AllocTracker> {
        self._group_descriptor_charge
            .as_ref()
            .map(AllocHandle::tracker)
    }

    #[inline(never)]
    fn try_parse_lf_global<S: Sample>(&self, image: &ImageHeader) -> Option<Result<LfGlobal<S>>> {
        let workspace = self.reconstruction_workspace();
        Some(if self.toc.is_single_entry() {
            if self.all_group_offsets.has_error.load(Ordering::Relaxed) != 0 {
                return Some(Err(Error::HadError));
            }

            let group = self.data.first()?;
            let loaded = self.reading_data_index != 0;
            let mut bitstream = Bitstream::new(&group.bytes);
            let lf_global = LfGlobal::parse_with_workspace(
                &mut bitstream,
                LfGlobalParams::new(image, &self.header, self.tracker.as_ref(), !loaded),
                workspace.as_ref(),
            );
            match lf_global {
                Ok(lf_global) => {
                    self.all_group_offsets
                        .lf_group
                        .store(bitstream.num_read_bits(), Ordering::Relaxed);
                    Ok(lf_global)
                }
                Err(e) if !loaded && e.unexpected_eof() => Err(e),
                Err(e) => {
                    self.all_group_offsets.has_error.store(1, Ordering::Relaxed);
                    Err(e)
                }
            }
        } else {
            let idx = self.toc.group_index_bitstream_order(TocGroupKind::LfGlobal);
            let group = self.data.get(idx)?;
            let allow_partial = group.bytes.len() < group.toc_group.size as usize;

            let mut bitstream = Bitstream::new(&group.bytes);
            LfGlobal::parse_with_workspace(
                &mut bitstream,
                LfGlobalParams::new(image, &self.header, self.tracker.as_ref(), allow_partial),
                workspace.as_ref(),
            )
        })
    }

    #[inline(never)]
    fn try_parse_lf_group<S: Sample>(
        &self,
        image: &ImageHeader,
        lf_global_vardct: Option<&LfGlobalVarDct>,
        global_ma_config: Option<&MaConfig>,
        mlf_group: Option<TransformedModularSubimage<S>>,
        lf_group_idx: u32,
    ) -> Option<Result<LfGroup<S>>> {
        let workspace = self.reconstruction_workspace();
        if self.toc.is_single_entry() {
            if self.all_group_offsets.has_error.load(Ordering::Relaxed) != 0 {
                return Some(Err(Error::HadError));
            }

            if lf_group_idx != 0 {
                return None;
            }

            let group = self.data.first()?;
            let loaded = self.reading_data_index != 0;
            let mut bitstream = Bitstream::new(&group.bytes);
            let offset = self.all_group_offsets.lf_group.load(Ordering::Relaxed);
            if offset == 0 {
                let lf_global = self.try_parse_lf_global::<S>(image).unwrap();
                if let Err(e) = lf_global {
                    return Some(Err(e));
                }
            }
            let offset = self.all_group_offsets.lf_group.load(Ordering::Relaxed);
            bitstream.skip_bits(offset).unwrap();

            let result = LfGroup::parse_with_workspace(
                &mut bitstream,
                LfGroupParams {
                    frame_header: &self.header,
                    quantizer: lf_global_vardct.map(|x| &x.quantizer),
                    global_ma_config,
                    mlf_group,
                    lf_group_idx,
                    allow_partial: !loaded,
                    tracker: self.tracker.as_ref(),
                    pool: &self.pool,
                },
                workspace.as_ref(),
            );

            match result {
                Ok(result) => {
                    self.all_group_offsets
                        .hf_global
                        .store(bitstream.num_read_bits(), Ordering::Relaxed);
                    Some(Ok(result))
                }
                Err(e) if !loaded && e.unexpected_eof() => None,
                Err(e) => {
                    self.all_group_offsets.has_error.store(2, Ordering::Relaxed);
                    Some(Err(e))
                }
            }
        } else {
            let idx = self
                .toc
                .group_index_bitstream_order(TocGroupKind::LfGroup(lf_group_idx));
            let group = self.data.get(idx)?;
            let allow_partial = group.bytes.len() < group.toc_group.size as usize;

            let mut bitstream = Bitstream::new(&group.bytes);
            let result = LfGroup::parse_with_workspace(
                &mut bitstream,
                LfGroupParams {
                    frame_header: &self.header,
                    quantizer: lf_global_vardct.map(|x| &x.quantizer),
                    global_ma_config,
                    mlf_group,
                    lf_group_idx,
                    allow_partial,
                    tracker: self.tracker.as_ref(),
                    pool: &self.pool,
                },
                workspace.as_ref(),
            );
            if allow_partial && result.is_err() {
                return None;
            }
            Some(result)
        }
    }

    #[inline(never)]
    fn try_parse_hf_global<S: Sample>(
        &self,
        image: &ImageHeader,
        cached_lf_global: Option<&LfGlobal<S>>,
    ) -> Option<Result<HfGlobal>> {
        let is_modular = self.header.encoding == header::Encoding::Modular;
        let workspace = self.reconstruction_workspace();

        if self.toc.is_single_entry() {
            if self.all_group_offsets.has_error.load(Ordering::Relaxed) != 0 {
                return Some(Err(Error::HadError));
            }

            let group = self.data.first()?;
            let loaded = self.reading_data_index != 0;
            let mut bitstream = Bitstream::new(&group.bytes);
            let offset = self.all_group_offsets.hf_global.load(Ordering::Relaxed);
            let lf_global = if cached_lf_global.is_none() && (offset == 0 || !is_modular) {
                match self.try_parse_lf_global(image)? {
                    Ok(lf_global) => Some(lf_global),
                    Err(e) => return Some(Err(e)),
                }
            } else {
                None
            };
            let lf_global = cached_lf_global.or(lf_global.as_ref());

            if offset == 0 {
                let lf_global = lf_global.unwrap();
                let mut gmodular = match lf_global.gmodular.modular.try_clone() {
                    Ok(gmodular) => gmodular,
                    Err(e) => return Some(Err(e.into())),
                };
                let groups = gmodular
                    .image_mut()
                    .map(|x| x.prepare_groups(self.pass_shifts()))
                    .transpose();
                let groups = match groups {
                    Ok(groups) => groups,
                    Err(e) => return Some(Err(e.into())),
                };
                let mlf_group = groups.and_then(|mut x| x.lf_groups.pop());
                let lf_group = self
                    .try_parse_lf_group(
                        image,
                        lf_global.vardct.as_ref(),
                        lf_global.gmodular.ma_config(),
                        mlf_group,
                        0,
                    )
                    .ok_or(
                        jxl_bitstream::Error::Io(std::io::ErrorKind::UnexpectedEof.into()).into(),
                    )
                    .and_then(|x| x);
                if let Err(e) = lf_group {
                    return Some(Err(e));
                }
            }
            let offset = self.all_group_offsets.hf_global.load(Ordering::Relaxed);

            if self.header.encoding == header::Encoding::Modular {
                self.all_group_offsets
                    .pass_group
                    .store(offset, Ordering::Relaxed);
                return None;
            }

            bitstream.skip_bits(offset).unwrap();
            let lf_global = lf_global.unwrap();
            let result = HfGlobal::parse(
                &mut bitstream,
                HfGlobalParams::new(
                    &image.metadata,
                    &self.header,
                    lf_global,
                    self.tracker.as_ref(),
                    &self.pool,
                )
                .with_workspace(workspace.as_ref()),
            );

            Some(match result {
                Ok(result) => {
                    self.all_group_offsets
                        .pass_group
                        .store(bitstream.num_read_bits(), Ordering::Relaxed);
                    Ok(result)
                }
                Err(e) if !loaded && e.unexpected_eof() => Err(e),
                Err(e) => {
                    self.all_group_offsets.has_error.store(3, Ordering::Relaxed);
                    Err(e)
                }
            })
        } else {
            if self.header.encoding == header::Encoding::Modular {
                return None;
            }

            let idx = self.toc.group_index_bitstream_order(TocGroupKind::HfGlobal);
            let group = self.data.get(idx)?;
            if group.bytes.len() < group.toc_group.size as usize {
                return None;
            }

            let mut bitstream = Bitstream::new(&group.bytes);
            let lf_global = if cached_lf_global.is_none() {
                match self.try_parse_lf_global(image)? {
                    Ok(lf_global) => Some(lf_global),
                    Err(e) => return Some(Err(e)),
                }
            } else {
                None
            };
            let lf_global = cached_lf_global.or(lf_global.as_ref()).unwrap();
            let params = HfGlobalParams::new(
                &image.metadata,
                &self.header,
                lf_global,
                self.tracker.as_ref(),
                &self.pool,
            )
            .with_workspace(workspace.as_ref());
            Some(HfGlobal::parse(&mut bitstream, params))
        }
    }

    #[inline(never)]
    fn pass_group_bitstream<'buf>(
        &'buf self,
        image: &ImageHeader,
        pass_idx: u32,
        group_idx: u32,
    ) -> Option<Result<PassGroupBitstream<'buf>>> {
        Some(if self.toc.is_single_entry() {
            if self.all_group_offsets.has_error.load(Ordering::Relaxed) != 0 {
                return Some(Err(Error::HadError));
            }

            if pass_idx != 0 || group_idx != 0 {
                return None;
            }

            let group = self.data.first()?;
            let loaded = self.reading_data_index != 0;
            let mut bitstream = Bitstream::new(&group.bytes);
            let mut offset = self.all_group_offsets.pass_group.load(Ordering::Relaxed);
            if offset == 0 {
                let hf_global = self.try_parse_hf_global::<i32>(image, None)?;
                if let Err(e) = hf_global {
                    return Some(Err(e));
                }
                offset = self.all_group_offsets.pass_group.load(Ordering::Relaxed);
            }
            bitstream.skip_bits(offset).unwrap();

            Ok(PassGroupBitstream {
                bitstream,
                partial: !loaded,
            })
        } else {
            let idx = self
                .toc
                .group_index_bitstream_order(TocGroupKind::GroupPass {
                    pass_idx,
                    group_idx,
                });
            let group = self.data.get(idx)?;
            let partial = group.bytes.len() < group.toc_group.size as usize;

            let bitstream = Bitstream::new(&group.bytes);
            Ok(PassGroupBitstream { bitstream, partial })
        })
    }
}

#[derive(Debug)]
pub struct PassGroupBitstream<'buf> {
    pub bitstream: Bitstream<'buf>,
    pub partial: bool,
}

impl<H: Borrow<ImageHeader>> Frame<H> {
    /// Adjusts the cropping region of the image to the actual decoding region of the frame.
    ///
    /// The cropping region of the *image* needs to be adjusted to be used in a *frame*, for a few
    /// reasons:
    /// - A frame may be blended to the canvas with offset, which makes the image and the frame
    ///   have different coordinates.
    /// - Some filters reference other samples, which requires padding to the region.
    ///
    /// This method takes care of those and adjusts the given region appropriately.
    pub fn adjust_region(&self, (left, top, width, height): &mut (u32, u32, u32, u32)) {
        if self.state.header.have_crop {
            *left = left.saturating_add_signed(-self.state.header.x0);
            *top = top.saturating_add_signed(-self.state.header.y0);
        };

        let mut padding = 0u32;
        if self.state.header.restoration_filter.gab.enabled() {
            tracing::debug!("Gabor-like filter requires padding of 1 pixel");
            padding = 1;
        }
        if self.state.header.restoration_filter.epf.enabled() {
            tracing::debug!("Edge-preserving filter requires padding of 3 pixels");
            padding = 3;
        }
        if padding > 0 {
            let delta_w = (*left).min(padding);
            let delta_h = (*top).min(padding);
            *left -= delta_w;
            *top -= delta_h;
            *width += delta_w + padding;
            *height += delta_h + padding;
        }
    }
}
