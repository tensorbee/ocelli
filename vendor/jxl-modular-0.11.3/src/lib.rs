//! JPEG XL Modular image decoder.
//!
//! A Modular image represents a set of grids (two-dimensional arrays) of integer values. Modular
//! images are used mainly for lossless images, but lossy VarDCT images also use them to store
//! various information, such as quantized LF images and varblock configurations.
use jxl_bitstream::{Bitstream, U};
use jxl_oxide_common::Bundle;

mod error;
pub mod image;
mod ma;
mod param;
mod predictor;
mod sample;
mod transform;
pub use error::{Error, Result};
use jxl_grid::{AllocHandle, AllocTracker};
pub use ma::{FlatMaTree, MaConfig, MaConfigParams};
pub use param::*;
pub use sample::Sample;

/// A Modular encoded image.
///
/// Modular image decoding is done in two steps:
/// 1. Construct a value of `Modular` by either:
///    - reading a Modular header from the bitstream, or
///    - creating a subimage of existing image by calling [self.make_subimage_params_lf_group] or
///      [self.make_subimage_params_pass_group].
/// 2. Decode pixels by calling [self.decode_image] or [self.decode_image_gmodular].
#[derive(Debug, Default)]
pub struct Modular<S: Sample> {
    inner: Option<ModularData<S>>,
}

#[derive(Debug)]
struct ModularData<S: Sample> {
    image: image::ModularImageDestination<S>,
}

impl<S: Sample> Bundle<ModularParams<'_, '_>> for Modular<S> {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: ModularParams) -> Result<Self> {
        Self::parse_with_workspace(bitstream, params, None)
    }
}

impl<S: Sample> Modular<S> {
    /// Parse with optional workspace ownership for the local entropy
    /// decoders or the independent clone of the global decoder.
    pub fn parse_with_workspace(
        bitstream: &mut Bitstream,
        params: ModularParams<'_, '_>,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let inner = if params.channels.is_empty() {
            None
        } else {
            Some(ModularData::<S>::parse(bitstream, params, workspace)?)
        };
        Ok(Self { inner })
    }

    /// Creates an empty Modular image.
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn try_clone(&self) -> Result<Self> {
        let inner = if let Some(inner) = &self.inner {
            Some(ModularData {
                image: inner.image.try_clone()?,
            })
        } else {
            None
        };

        Ok(Self { inner })
    }
}

impl<S: Sample> Modular<S> {
    pub fn has_palette(&self) -> bool {
        let Some(image) = &self.inner else {
            return false;
        };
        image.image.has_palette()
    }

    pub fn has_squeeze(&self) -> bool {
        let Some(image) = &self.inner else {
            return false;
        };
        image.image.has_squeeze()
    }
}

impl<S: Sample> Modular<S> {
    pub fn image(&self) -> Option<&image::ModularImageDestination<S>> {
        self.inner.as_ref().map(|x| &x.image)
    }

    pub fn image_mut(&mut self) -> Option<&mut image::ModularImageDestination<S>> {
        self.inner.as_mut().map(|x| &mut x.image)
    }

    pub fn into_image(self) -> Option<image::ModularImageDestination<S>> {
        self.inner.map(|x| x.image)
    }
}

impl<S: Sample> ModularData<S> {
    fn parse(
        bitstream: &mut Bitstream,
        params: ModularParams<'_, '_>,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let channels = ModularChannels::from_params(&params)?;
        let (header, ma_ctx) = read_and_validate_local_modular_header(
            bitstream,
            &channels,
            params.ma_config,
            params.tracker,
            workspace,
        )?;
        Ok(Self {
            image: image::ModularImageDestination::new(
                header,
                ma_ctx,
                params.group_dim,
                params.bit_depth,
                channels,
                params.tracker,
                workspace,
            )?,
        })
    }
}

#[derive(Debug)]
struct ModularHeader {
    use_global_tree: bool,
    wp_params: predictor::WpHeader,
    transform: Vec<transform::TransformInfo>,
    _transform_charge: Option<AllocHandle>,
}

impl Clone for ModularHeader {
    fn clone(&self) -> Self {
        Self {
            use_global_tree: self.use_global_tree,
            wp_params: self.wp_params.clone(),
            transform: self.transform.clone(),
            _transform_charge: None,
        }
    }
}

impl ModularHeader {
    fn parse_with_workspace(
        bitstream: &mut Bitstream,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let use_global_tree = bitstream.read_bits(1)? != 0;
        let wp_params = predictor::WpHeader::parse(bitstream, ())?;
        let count = bitstream.read_u32(0, 1, 2 + U(4), 18 + U(8))?;
        if count > 512 {
            tracing::error!(nb_transforms = count, "nb_transforms too large");
            return Err(jxl_bitstream::Error::ProfileConformance("nb_transforms too large").into());
        }
        let (charge, mut transform) = reserve_workspace_items(count as usize, workspace)?;
        for _ in 0..count {
            transform.push(transform::TransformInfo::parse_with_workspace(
                bitstream, &wp_params, workspace,
            )?);
        }
        Ok(Self {
            use_global_tree,
            wp_params,
            transform,
            _transform_charge: charge,
        })
    }

    fn try_clone_with_workspace(&self, workspace: &AllocTracker) -> Result<Self> {
        let (charge, mut transform) =
            reserve_workspace_items(self.transform.len(), Some(workspace))?;
        for entry in &self.transform {
            transform.push(entry.try_clone_with_workspace(workspace)?);
        }
        Ok(Self {
            use_global_tree: self.use_global_tree,
            wp_params: self.wp_params.clone(),
            transform,
            _transform_charge: charge,
        })
    }
}

fn reserve_workspace_items<T>(
    count: usize,
    workspace: Option<&AllocTracker>,
) -> Result<(Option<AllocHandle>, Vec<T>)> {
    let charge = workspace
        .map(|tracker| tracker.alloc::<T>(count))
        .transpose()?;
    let mut descriptors = Vec::new();
    descriptors
        .try_reserve_exact(count)
        .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
    Ok((charge, descriptors))
}

#[derive(Debug, Clone)]
struct ModularChannels {
    info: Vec<ModularChannelInfo>,
    nb_meta_channels: u32,
}

impl ModularChannels {
    fn from_params(params: &ModularParams) -> Result<Self> {
        let mut info = Vec::new();
        info.try_reserve_exact(params.channels.len())
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        info.extend(
            params
                .channels
                .iter()
                .map(|ch| ModularChannelInfo::new(ch.width, ch.height, ch.shift)),
        );
        Ok(Self {
            info,
            nb_meta_channels: 0,
        })
    }

    fn copy_descriptors(
        &self,
        workspace: Option<&AllocTracker>,
    ) -> Result<(Option<AllocHandle>, Self)> {
        let (charge, mut info) = reserve_workspace_items(self.info.len(), workspace)?;
        info.extend_from_slice(&self.info);
        Ok((
            charge,
            Self {
                info,
                nb_meta_channels: self.nb_meta_channels,
            },
        ))
    }
}

#[derive(Debug, Clone)]
pub struct ModularChannelInfo {
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
    hshift: i32,
    vshift: i32,
    original_shift: ChannelShift,
}

impl ModularChannelInfo {
    fn new(original_width: u32, original_height: u32, shift: ChannelShift) -> Self {
        let (width, height) = shift.shift_size((original_width, original_height));
        Self {
            width,
            height,
            original_width,
            original_height,
            hshift: shift.hshift(),
            vshift: shift.vshift(),
            original_shift: shift,
        }
    }

    fn new_unshiftable(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            original_width: width,
            original_height: height,
            hshift: -1,
            vshift: -1,
            original_shift: ChannelShift::from_shift(0),
        }
    }

    pub fn shift(&self) -> ChannelShift {
        self.original_shift
    }

    pub fn original_size(&self) -> (u32, u32) {
        (self.original_width, self.original_height)
    }
}

fn read_and_validate_local_modular_header(
    bitstream: &mut Bitstream,
    channels: &ModularChannels,
    global_ma_config: Option<&MaConfig>,
    tracker: Option<&AllocTracker>,
    workspace: Option<&AllocTracker>,
) -> Result<(ModularHeader, MaConfig)> {
    let mut header = ModularHeader::parse_with_workspace(bitstream, workspace)?;

    let mut storage = transform::TransformStorage {
        workspace,
        channel_charge: None,
        grid_charge: None,
    };
    let (channel_charge, mut tr_channels) = channels.copy_descriptors(workspace)?;
    storage.channel_charge = channel_charge;
    for tr in &mut header.transform {
        tr.prepare_transform_info(&mut tr_channels, &mut storage)?;
    }

    let nb_channels_tr = tr_channels.info.len();
    if nb_channels_tr > (1 << 16) {
        tracing::error!(nb_channels_tr, "nb_channels_tr too large");
        return Err(jxl_bitstream::Error::ProfileConformance("nb_channels_tr too large").into());
    }

    let ma_ctx = if header.use_global_tree {
        let global = global_ma_config.ok_or(crate::Error::GlobalMaTreeNotAvailable)?;
        if let Some(workspace) = workspace {
            global.try_clone_with_workspace(workspace)?
        } else {
            global.clone()
        }
    } else {
        let local_samples = tr_channels
            .info
            .iter()
            .fold(0u64, |acc, ch| acc + (ch.width as u64 * ch.height as u64));
        let params = MaConfigParams {
            tracker,
            node_limit: (1024 + local_samples).min(1 << 20) as usize,
            depth_limit: 2048,
        };
        MaConfig::parse_with_workspace(bitstream, params, workspace)?
    };

    Ok((header, ma_ctx))
}

#[cfg(test)]
mod tests {
    use super::{
        AllocTracker, Bitstream, ChannelShift, ModularChannelInfo, ModularChannels, ModularHeader,
        transform::TransformInfo,
    };

    #[test]
    fn channel_descriptor_copy_holds_and_refunds_its_exact_charge() {
        let source = ModularChannels {
            info: vec![
                ModularChannelInfo::new(9, 3, ChannelShift::Raw(0, 0)),
                ModularChannelInfo::new(17, 5, ChannelShift::Raw(1, 1)),
            ],
            nb_meta_channels: 1,
        };
        let bytes = 2 * size_of::<ModularChannelInfo>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        assert!(source.copy_descriptors(Some(&workspace)).is_err());

        workspace.expand_limit(1);
        let (charge, mut copy) = source.copy_descriptors(Some(&workspace)).unwrap();
        assert_eq!(copy.nb_meta_channels, 1);
        assert_eq!(copy.info[1].original_size(), (17, 5));
        copy.info[1].width = 19;
        assert_eq!(source.info[1].width, 9);
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(copy);
        drop(charge);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }

    #[test]
    fn transform_descriptor_budget_covers_the_header_and_its_independent_copy() {
        // Local tree, default weighted predictor, one RCT on channels 0–2.
        let bytes = [0x06, 0x00];
        let descriptor = size_of::<TransformInfo>();
        let workspace = AllocTracker::with_limit(2 * descriptor - 1);
        let header =
            ModularHeader::parse_with_workspace(&mut Bitstream::new(&bytes), Some(&workspace))
                .unwrap();
        assert!(matches!(
            header.transform.as_slice(),
            [TransformInfo::Rct(_)]
        ));
        assert!(header.try_clone_with_workspace(&workspace).is_err());
        workspace.expand_limit(1);
        let copy = header.try_clone_with_workspace(&workspace).unwrap();
        assert!(matches!(copy.transform.as_slice(), [TransformInfo::Rct(_)]));
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(copy);
        drop(header);
        assert!(workspace.alloc::<u8>(2 * descriptor).is_ok());
    }
}
