use jxl_bitstream::{Bitstream, unpack_signed};
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_image::ImageHeader;
use jxl_oxide_common::Bundle;

use crate::{FrameHeader, Result};

#[derive(Debug)]
pub struct Patches {
    pub patches: Vec<PatchRef>,
    _descriptor_charge: Option<AllocHandle>,
}

#[derive(Debug)]
pub struct PatchRef {
    pub ref_idx: u32,
    pub x0: u32,
    pub y0: u32,
    pub width: u32,
    pub height: u32,
    pub patch_targets: Vec<PatchTarget>,
    _descriptor_charge: Option<AllocHandle>,
}

#[derive(Debug)]
pub struct PatchTarget {
    pub x: i32,
    pub y: i32,
    pub blending: Vec<BlendingModeInformation>,
    _descriptor_charge: Option<AllocHandle>,
}

#[derive(Debug)]
pub struct BlendingModeInformation {
    pub mode: PatchBlendMode,
    pub alpha_channel: u32,
    pub clamp: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PatchBlendMode {
    None = 0,
    Replace,
    Add,
    Mul,
    BlendAbove,
    BlendBelow,
    MulAddAbove,
    MulAddBelow,
}

impl TryFrom<u32> for PatchBlendMode {
    type Error = jxl_bitstream::Error;

    fn try_from(value: u32) -> std::result::Result<Self, Self::Error> {
        use PatchBlendMode::*;

        Ok(match value {
            0 => PatchBlendMode::None,
            1 => Replace,
            2 => Add,
            3 => Mul,
            4 => BlendAbove,
            5 => BlendBelow,
            6 => MulAddAbove,
            7 => MulAddBelow,
            _ => {
                return Err(jxl_bitstream::Error::InvalidEnum {
                    name: "PatchBlendMode",
                    value,
                });
            }
        })
    }
}

impl PatchBlendMode {
    #[inline]
    pub fn use_alpha(self) -> bool {
        matches!(
            self,
            Self::BlendAbove | Self::BlendBelow | Self::MulAddAbove | Self::MulAddBelow
        )
    }
}

impl Bundle<(&ImageHeader, &FrameHeader)> for Patches {
    type Error = crate::Error;

    fn parse(
        bitstream: &mut Bitstream,
        (image_header, frame_header): (&ImageHeader, &FrameHeader),
    ) -> Result<Self> {
        Self::parse_with_workspace(bitstream, (image_header, frame_header), None)
    }
}

fn reserve_patch_entries<T>(
    count: usize,
    workspace: Option<&AllocTracker>,
) -> Result<(Option<AllocHandle>, Vec<T>)> {
    let mut entries = Vec::new();
    let charge = if let Some(workspace) = workspace {
        let charge = workspace.alloc::<T>(count)?;
        entries.try_reserve_exact(count)?;
        Some(charge)
    } else {
        None
    };
    Ok((charge, entries))
}

impl Patches {
    pub(crate) fn parse_with_workspace(
        bitstream: &mut Bitstream,
        (image_header, frame_header): (&ImageHeader, &FrameHeader),
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let num_extra = image_header.metadata.ec_info.len();
        let mut alpha_channels = image_header
            .metadata
            .ec_info
            .iter()
            .enumerate()
            .filter_map(|(idx, info)| info.is_alpha().then_some(idx as u32));
        let first_alpha_channel = alpha_channels.next();
        let has_multiple_alpha_channels = alpha_channels.next().is_some();

        let mut decoder = jxl_coding::Decoder::parse_with_workspace(bitstream, 10, workspace)?;
        decoder.begin(bitstream)?;

        let frame_width = frame_header.width;
        let frame_height = frame_header.height;
        let max_num_patch_refs =
            (frame_width as u64 * frame_height as u64 / 16).min(1 << 24) as u32;
        let max_num_patches = max_num_patch_refs * 4; // from libjxl limits

        let num_patch_refs = decoder.read_varint(bitstream, 0)?;
        tracing::trace!(num_patch_refs, "Patch ref");
        if num_patch_refs > max_num_patch_refs {
            tracing::error!(num_patch_refs, max_num_patch_refs, "Too many patches");
            return Err(jxl_bitstream::Error::ProfileConformance("too many patches").into());
        }

        let mut total_patches = 0u32;
        let (descriptor_charge, mut patches) =
            reserve_patch_entries(num_patch_refs as usize, workspace)?;
        for _ in 0..num_patch_refs {
            patches.try_reserve(1)?;
            let ref_idx = decoder.read_varint(bitstream, 1)?;
            if ref_idx >= 4 {
                tracing::error!(ref_idx, "PatchRef index out of bounds");
                return Err(
                    jxl_bitstream::Error::ValidationFailed("PatchRef index out of bounds").into(),
                );
            }
            let x0 = decoder.read_varint(bitstream, 3)?;
            let y0 = decoder.read_varint(bitstream, 3)?;
            let checked_increment = |value: u32| {
                value
                    .checked_add(1)
                    .ok_or(jxl_bitstream::Error::ProfileConformance(
                        "patch count or extent overflow",
                    ))
            };
            let width = checked_increment(decoder.read_varint(bitstream, 2)?)?;
            let height = checked_increment(decoder.read_varint(bitstream, 2)?)?;
            let count = checked_increment(decoder.read_varint(bitstream, 7)?)?;
            tracing::trace!(ref_idx, x0, y0, width, height, count, "Patch target");

            if count > max_num_patches - total_patches {
                tracing::error!(total_patches, count, max_num_patches, "Too many patches");
                return Err(jxl_bitstream::Error::ProfileConformance("too many patches").into());
            }

            total_patches += count;

            let mut prev_xy = None;
            let (target_charge, mut patch_targets) =
                reserve_patch_entries(count as usize, workspace)?;
            for _ in 0..count {
                patch_targets.try_reserve(1)?;
                let (x, y) = if let Some((px, py)) = prev_xy {
                    let dx = decoder.read_varint(bitstream, 6)?;
                    let dy = decoder.read_varint(bitstream, 6)?;
                    let dx = unpack_signed(dx);
                    let dy = unpack_signed(dy);
                    let x = dx.checked_add(px);
                    let y = dy.checked_add(py);
                    let (Some(x), Some(y)) = (x, y) else {
                        tracing::error!(px, py, dx, dy, "Patch coord overflow");
                        return Err(
                            jxl_bitstream::Error::ValidationFailed("patch coord overflow").into(),
                        );
                    };
                    (x, y)
                } else {
                    (
                        decoder.read_varint(bitstream, 4)? as i32,
                        decoder.read_varint(bitstream, 4)? as i32,
                    )
                };
                prev_xy = Some((x, y));

                let (blend_charge, mut blending) = reserve_patch_entries(num_extra + 1, workspace)?;
                for _ in 0..=num_extra {
                    blending.try_reserve(1)?;
                    let raw_mode = decoder.read_varint(bitstream, 5)?;
                    let mode = PatchBlendMode::try_from(raw_mode)?;
                    let alpha_channel = if raw_mode >= 4 && has_multiple_alpha_channels {
                        decoder.read_varint(bitstream, 8)?
                    } else {
                        first_alpha_channel.unwrap_or_default()
                    };
                    let clamp = if raw_mode >= 3 {
                        decoder.read_varint(bitstream, 9)? != 0
                    } else {
                        false
                    };

                    blending.push(BlendingModeInformation {
                        mode,
                        alpha_channel,
                        clamp,
                    });
                }
                patch_targets.push(PatchTarget {
                    x,
                    y,
                    blending,
                    _descriptor_charge: blend_charge,
                });
            }
            patches.push(PatchRef {
                ref_idx,
                x0,
                y0,
                width,
                height,
                patch_targets,
                _descriptor_charge: target_charge,
            });
        }

        decoder.finalize()?;
        Ok(Self {
            patches,
            _descriptor_charge: descriptor_charge,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AllocTracker, BlendingModeInformation, PatchBlendMode, PatchRef, PatchTarget, Patches,
        reserve_patch_entries,
    };

    #[test]
    fn controlled_patch_descriptors_hold_their_nested_workspace() {
        let bytes =
            size_of::<PatchRef>() + size_of::<PatchTarget>() + size_of::<BlendingModeInformation>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        let (refs_charge, mut patches) = reserve_patch_entries(1, Some(&workspace)).unwrap();
        let (targets_charge, mut targets) = reserve_patch_entries(1, Some(&workspace)).unwrap();
        assert!(reserve_patch_entries::<BlendingModeInformation>(1, Some(&workspace)).is_err());

        workspace.expand_limit(1);
        let (blend_charge, mut blending) = reserve_patch_entries(1, Some(&workspace)).unwrap();
        blending.push(BlendingModeInformation {
            mode: PatchBlendMode::Replace,
            alpha_channel: 0,
            clamp: false,
        });
        targets.push(PatchTarget {
            x: 1,
            y: 2,
            blending,
            _descriptor_charge: blend_charge,
        });
        patches.push(PatchRef {
            ref_idx: 0,
            x0: 0,
            y0: 0,
            width: 1,
            height: 1,
            patch_targets: targets,
            _descriptor_charge: targets_charge,
        });
        let admitted = Patches {
            patches,
            _descriptor_charge: refs_charge,
        };
        assert_eq!(admitted.patches[0].patch_targets[0].y, 2);
        assert!(workspace.alloc::<u8>(1).is_err());
        drop(admitted);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }
}
