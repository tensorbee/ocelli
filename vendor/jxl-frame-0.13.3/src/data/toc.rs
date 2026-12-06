use crate::Result;
use jxl_bitstream::{Bitstream, U};
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_oxide_common::Bundle;

/// Table of contents of a frame.
///
/// Frame data are organized in groups. TOC specified the size and order of each group, and it is
/// decoded after the frame header.
pub struct Toc {
    num_lf_groups: usize,
    num_groups: usize,
    // Payload order, including when the codestream permutes the groups.
    groups: Vec<TocGroup>,
    original_to_bitstream: Vec<usize>,
    _groups_charge: Option<AllocHandle>,
    _permutation_charge: Option<AllocHandle>,
    total_size: usize,
}

impl std::fmt::Debug for Toc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toc")
            .field("num_lf_groups", &self.num_lf_groups)
            .field("num_groups", &self.num_groups)
            .field("total_size", &self.total_size)
            .field(
                "groups",
                &format_args!(
                    "({} {})",
                    self.groups.len(),
                    if self.groups.len() == 1 {
                        "entry"
                    } else {
                        "entries"
                    },
                ),
            )
            .field(
                "bitstream_order",
                &format_args!(
                    "({})",
                    if self.original_to_bitstream.is_empty() {
                        "empty"
                    } else {
                        "non-empty"
                    },
                ),
            )
            .finish_non_exhaustive()
    }
}

/// Information about a group in TOC.
#[derive(Debug, Copy, Clone)]
pub struct TocGroup {
    /// Kind of the group.
    pub kind: TocGroupKind,
    /// Offset from the beginning of frame header.
    pub offset: usize,
    /// Size of the group.
    pub size: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TocGroupKind {
    All,
    LfGlobal,
    LfGroup(u32),
    HfGlobal,
    GroupPass { pass_idx: u32, group_idx: u32 },
}

impl Ord for TocGroupKind {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (x, y) if x == y => std::cmp::Ordering::Equal,
            (Self::All, _) => std::cmp::Ordering::Less,
            (_, Self::All) => std::cmp::Ordering::Greater,
            (Self::LfGlobal, _) => std::cmp::Ordering::Less,
            (_, Self::LfGlobal) => std::cmp::Ordering::Greater,
            (Self::LfGroup(g_self), Self::LfGroup(g_other)) => g_self.cmp(g_other),
            (Self::LfGroup(_), _) => std::cmp::Ordering::Less,
            (_, Self::LfGroup(_)) => std::cmp::Ordering::Greater,
            (Self::HfGlobal, _) => std::cmp::Ordering::Less,
            (_, Self::HfGlobal) => std::cmp::Ordering::Greater,
            (
                Self::GroupPass {
                    pass_idx: p_self,
                    group_idx: g_self,
                },
                Self::GroupPass {
                    pass_idx: p_other,
                    group_idx: g_other,
                },
            ) => p_self.cmp(p_other).then(g_self.cmp(g_other)),
        }
    }
}

impl PartialOrd for TocGroupKind {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Toc {
    /// Returns the offset to the beginning of the data.
    pub fn bookmark(&self) -> usize {
        self.groups[0].offset
    }

    /// Returns whether the frame has only one group.
    pub fn is_single_entry(&self) -> bool {
        self.groups.len() <= 1
    }

    pub fn group_index_bitstream_order(&self, kind: TocGroupKind) -> usize {
        let original_order = match kind {
            TocGroupKind::All if self.is_single_entry() => 0,
            _ if self.is_single_entry() => {
                panic!("Cannot request group type of {kind:?} for single-group frame",)
            }
            TocGroupKind::All => panic!("Cannot request group type of All for multi-group frame"),
            TocGroupKind::LfGlobal => 0,
            TocGroupKind::LfGroup(lf_group_idx) => 1 + lf_group_idx as usize,
            TocGroupKind::HfGlobal => 1 + self.num_lf_groups,
            TocGroupKind::GroupPass {
                pass_idx,
                group_idx,
            } => {
                1 + self.num_lf_groups
                    + 1
                    + pass_idx as usize * self.num_groups
                    + group_idx as usize
            }
        };

        if self.original_to_bitstream.is_empty() {
            original_order
        } else {
            self.original_to_bitstream[original_order]
        }
    }

    /// Returns the total size of the frame data in bytes.
    pub fn total_byte_size(&self) -> usize {
        self.total_size
    }

    pub fn iter_bitstream_order(&self) -> impl Iterator<Item = TocGroup> + Send {
        self.groups.clone().into_iter()
    }

    pub(crate) fn groups_in_bitstream_order(&self) -> impl ExactSizeIterator<Item = TocGroup> + '_ {
        self.groups.iter().copied()
    }
}

impl Toc {
    pub(crate) fn adjust_offsets(&mut self, global_frame_offset: usize) {
        if global_frame_offset == 0 {
            return;
        }

        for group in &mut self.groups {
            group.offset = group
                .offset
                .checked_sub(global_frame_offset)
                .expect("group offset is smaller than global frame offset");
        }
    }
}

impl Bundle<&crate::FrameHeader> for Toc {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, ctx: &crate::FrameHeader) -> Result<Self> {
        Self::parse_with_workspace(bitstream, ctx, None)
    }
}

impl Toc {
    pub(crate) fn parse_with_workspace(
        bitstream: &mut Bitstream,
        ctx: &crate::FrameHeader,
        workspace: Option<&AllocTracker>,
    ) -> Result<Self> {
        let num_groups = ctx.num_groups();
        let num_lf_groups = ctx.num_lf_groups();
        let num_passes = ctx.passes.num_passes;

        let entry_count = if num_groups == 1 && num_passes == 1 {
            1
        } else {
            num_groups
                .checked_mul(num_passes)
                .and_then(|count| count.checked_add(num_lf_groups))
                .and_then(|count| count.checked_add(2))
                .ok_or(jxl_bitstream::Error::ValidationFailed(
                    "Too many TOC entries",
                ))?
        };

        if entry_count > 65536 {
            return Err(jxl_bitstream::Error::ValidationFailed("Too many TOC entries").into());
        }

        let entries = entry_count as usize;
        let permutation = if bitstream.read_bool()? {
            let mut decoder = jxl_coding::Decoder::parse_with_workspace(bitstream, 8, workspace)?;
            decoder.begin(bitstream)?;
            let permutation = jxl_coding::read_permutation_with_workspace(
                bitstream,
                &mut decoder,
                entry_count,
                0,
                workspace,
            )?;
            decoder.finalize()?;
            permutation
        } else {
            (Vec::new(), None)
        };

        bitstream.zero_pad_to_byte()?;
        let groups_charge = workspace
            .map(|tracker| tracker.alloc::<TocGroup>(entries))
            .transpose()?;
        let mut groups = Vec::new();
        groups.try_reserve_exact(entries)?;
        for _ in 0..entries {
            let size = bitstream.read_u32(U(10), 1024 + U(14), 17408 + U(22), 4211712 + U(30))?;
            groups.push(TocGroup {
                kind: TocGroupKind::All,
                offset: 0,
                size,
            });
        }
        bitstream.zero_pad_to_byte()?;

        let payload_start = bitstream.num_read_bits() / 8;
        let mut next_offset = payload_start;
        for group in &mut groups {
            group.offset = next_offset;
            next_offset = next_offset.checked_add(group.size as usize).ok_or(
                jxl_bitstream::Error::ProfileConformance("frame payload exceeds addressable size"),
            )?;
        }

        if entry_count != 1 {
            let kinds = std::iter::once(TocGroupKind::LfGlobal)
                .chain((0..num_lf_groups).map(TocGroupKind::LfGroup))
                .chain(std::iter::once(TocGroupKind::HfGlobal))
                .chain((0..num_passes).flat_map(|pass_idx| {
                    (0..num_groups).map(move |group_idx| TocGroupKind::GroupPass {
                        pass_idx,
                        group_idx,
                    })
                }));
            for (index, kind) in kinds.enumerate() {
                let bitstream_index = permutation.0.get(index).copied().unwrap_or(index);
                let group = groups
                    .get_mut(bitstream_index)
                    .ok_or(crate::Error::InvalidTocPermutation)?;
                group.kind = kind;
            }
        }

        let (original_to_bitstream, permutation_charge) = permutation;
        Ok(Self {
            num_lf_groups: num_lf_groups as usize,
            num_groups: num_groups as usize,
            groups,
            original_to_bitstream,
            _groups_charge: groups_charge,
            _permutation_charge: permutation_charge,
            total_size: next_offset - payload_start,
        })
    }
}
