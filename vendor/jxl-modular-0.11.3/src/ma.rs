use std::collections::VecDeque;
use std::sync::Arc;

use jxl_bitstream::{Bitstream, unpack_signed};
use jxl_coding::Decoder;
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_oxide_common::Bundle;

use super::predictor::{Predictor, Properties};
use crate::{Result, Sample, sample::Sealed};

/// Meta-adaptive tree configuration.
///
/// Meta-adaptive (MA) tree is a decision tree that controls how the sample is decoded in the given
/// context. The configuration consists of two components: the MA tree itself, and the distribution
/// information of an entropy decoder. These components are read from the bitstream.
#[derive(Debug)]
pub struct MaConfig {
    num_tree_nodes: usize,
    tree_depth: usize,
    tree: MaTreeOwner,
    decoder: Decoder,
    _decoder_clone_charge: Option<AllocHandle>,
}

impl Clone for MaConfig {
    fn clone(&self) -> Self {
        Self {
            num_tree_nodes: self.num_tree_nodes,
            tree_depth: self.tree_depth,
            tree: self.tree.clone(),
            decoder: self.decoder.clone(),
            _decoder_clone_charge: None,
        }
    }
}

impl MaConfig {
    pub(crate) fn try_clone_with_workspace(&self, workspace: &AllocTracker) -> Result<Self> {
        let (decoder, charge) = self.decoder.try_clone_with_workspace(workspace)?;
        Ok(Self {
            num_tree_nodes: self.num_tree_nodes,
            tree_depth: self.tree_depth,
            tree: MaTreeOwner::Inline(self.tree.as_ref().try_copy(workspace)?),
            decoder,
            _decoder_clone_charge: Some(charge),
        })
    }

    /// Returns the entropy decoder.
    ///
    /// The decoder should be cloned to be used for decoding.
    pub fn decoder(&self) -> &Decoder {
        &self.decoder
    }

    /// Creates a simplified MA tree with given channel index and stream index, which then can be
    /// used to decode samples.
    ///
    /// The method will evaluate the tree with the given information and prune branches which are
    /// always not taken.
    pub fn make_flat_tree(&self, channel: u32, stream_idx: u32, prev_channels: u32) -> FlatMaTree {
        self.make_flat_tree_with_workspace(channel, stream_idx, prev_channels, None)
            .expect("ordinary MA flattening uses the ordinary allocator")
    }

    pub(crate) fn make_flat_tree_with_workspace(
        &self,
        channel: u32,
        stream_idx: u32,
        prev_channels: u32,
        workspace: Option<&AllocTracker>,
    ) -> Result<FlatMaTree> {
        self.tree.as_ref()
            .flatten(channel, stream_idx, prev_channels, workspace)
    }
}

impl MaConfig {
    /// Returns the number of MA tree nodes.
    #[inline]
    pub fn num_tree_nodes(&self) -> usize {
        self.num_tree_nodes
    }

    /// Returns the maximum distance from root to any leaf node.
    #[inline]
    pub fn tree_depth(&self) -> usize {
        self.tree_depth
    }
}

/// Parameters for decoding [`MaConfig`].
#[derive(Debug, Copy, Clone)]
pub struct MaConfigParams<'a> {
    /// Allocation tracker.
    pub tracker: Option<&'a AllocTracker>,
    /// Maximum number of meta-adaptive tree nodes.
    pub node_limit: usize,
    pub depth_limit: usize,
}

impl Bundle<MaConfigParams<'_>> for MaConfig {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: MaConfigParams) -> crate::Result<Self> {
        Self::parse_with_workspace(bitstream, params, None)
    }
}

impl MaConfig {
    /// Parse a meta-adaptive configuration with shared allocation accounting.
    pub fn parse_with_workspace(
        bitstream: &mut Bitstream,
        params: MaConfigParams<'_>,
        workspace: Option<&AllocTracker>,
    ) -> crate::Result<Self> {
        struct FoldingTreeLeaf {
            ctx: u32,
            predictor: super::predictor::Predictor,
            offset: i32,
            multiplier: u32,
        }

        enum FoldingTree {
            Decision(u32, i32),
            Leaf(FoldingTreeLeaf),
        }

        let MaConfigParams {
            tracker,
            node_limit,
            depth_limit,
        } = params;

        let mut tree_decoder = Decoder::parse_with_workspace(bitstream, 6, workspace)?;
        if is_infinite_tree_dist(&tree_decoder) {
            tracing::error!("Infinite MA tree");
            return Err(crate::Error::InvalidMaTree);
        }

        let mut ctx = 0u32;
        let mut nodes_left = 1usize;
        let metadata_tracker = workspace.or(tracker);
        let mut tmp_alloc_handle = metadata_tracker
            .map(|tracker| tracker.alloc::<FoldingTree>(16))
            .transpose()?;
        let reserve_error = |_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into());
        let mut nodes = Vec::new();
        nodes.try_reserve_exact(16).map_err(reserve_error)?;
        let mut max_depth = 1usize;

        tree_decoder.begin(bitstream)?;
        while nodes_left > 0 {
            if nodes.len() >= (1 << 26) {
                return Err(crate::Error::InvalidMaTree);
            }
            if nodes.len() > node_limit {
                tracing::error!(node_limit, "MA tree limit exceeded");
                return Err(
                    jxl_bitstream::Error::ProfileConformance("MA tree limit exceeded").into(),
                );
            }

            if nodes.len() == nodes.capacity() {
                let capacity = match nodes.len() {
                    ..=16 => 256,
                    ..=256 => 1024,
                    current => current * 2,
                };
                let next_charge = metadata_tracker
                    .map(|tracker| tracker.alloc::<FoldingTree>(capacity))
                    .transpose()?;
                let mut replacement = Vec::new();
                replacement
                    .try_reserve_exact(capacity)
                    .map_err(reserve_error)?;
                replacement.append(&mut nodes);
                nodes = replacement;
                tmp_alloc_handle = next_charge;
            }

            nodes_left -= 1;
            let property = tree_decoder.read_varint(bitstream, 1)?;
            let node = if let Some(property) = property.checked_sub(1) {
                let value = unpack_signed(tree_decoder.read_varint(bitstream, 0)?);
                let node = FoldingTree::Decision(property, value);
                nodes_left += 2;
                node
            } else {
                let predictor = tree_decoder.read_varint(bitstream, 2)?;
                let predictor = Predictor::try_from(predictor)?;
                let offset = unpack_signed(tree_decoder.read_varint(bitstream, 3)?);
                let mul_log = tree_decoder.read_varint(bitstream, 4)?;
                if mul_log > 30 {
                    return Err(crate::Error::InvalidMaTree);
                }
                let mul_bits = tree_decoder.read_varint(bitstream, 5)?;
                if mul_bits > (1 << (31 - mul_log)) - 2 {
                    return Err(crate::Error::InvalidMaTree);
                }
                let multiplier = (mul_bits + 1) << mul_log;
                let node = FoldingTree::Leaf(FoldingTreeLeaf {
                    ctx,
                    predictor,
                    offset,
                    multiplier,
                });
                ctx += 1;
                node
            };
            nodes.push(node);
            max_depth = max_depth.max(nodes_left);
        }
        tree_decoder.finalize()?;
        drop(tree_decoder);
        let num_tree_nodes = nodes.len();
        let decoder = Decoder::parse_with_workspace(bitstream, ctx, workspace)?;
        let cluster_map = decoder.cluster_map();

        let tree_alloc_handle = metadata_tracker
            .map(|tracker| tracker.alloc::<MaTreeNode>(num_tree_nodes))
            .transpose()?;
        let mut tree_nodes = Vec::new();
        tree_nodes
            .try_reserve_exact(num_tree_nodes)
            .map_err(reserve_error)?;
        let _queue_charge = metadata_tracker
            .map(|tracker| tracker.alloc::<(usize, usize)>(max_depth))
            .transpose()?;
        let mut tmp = VecDeque::new();
        tmp.try_reserve_exact(max_depth).map_err(reserve_error)?;
        for node in nodes.into_iter().rev() {
            let (node, depth) = match node {
                FoldingTree::Decision(property, value) => {
                    let (right, dr): (_, usize) =
                        tmp.pop_front().ok_or(crate::Error::InvalidMaTree)?;
                    let (left, dl) = tmp.pop_front().ok_or(crate::Error::InvalidMaTree)?;
                    let depth = dr.max(dl) + 1;
                    if depth > depth_limit {
                        tracing::error!(depth_limit, "Decoded MA tree is too deep");
                        return Err(jxl_bitstream::Error::ProfileConformance(
                            "decoded MA tree is too deep",
                        )
                        .into());
                    }
                    (
                        MaTreeNode::Decision {
                            property,
                            value,
                            left,
                            right,
                        },
                        depth,
                    )
                }
                FoldingTree::Leaf(FoldingTreeLeaf {
                    ctx,
                    predictor,
                    offset,
                    multiplier,
                }) => {
                    let cluster = cluster_map[ctx as usize];
                    (
                        MaTreeNode::Leaf(MaTreeLeafClustered {
                            cluster,
                            predictor,
                            offset,
                            multiplier,
                        }),
                        0,
                    )
                }
            };
            let index = tree_nodes.len();
            tree_nodes.push(node);
            tmp.push_back((index, depth));
        }
        // The consuming iterator has dropped the old folding node backing.
        drop(tmp_alloc_handle);
        if tmp.len() != 1 {
            return Err(crate::Error::InvalidMaTree);
        }
        let (root, tree_depth) = tmp.pop_front().ok_or(crate::Error::InvalidMaTree)?;

        let tree = MaTree {
            root,
            nodes: tree_nodes,
            _charge: tree_alloc_handle,
        };
        let tree = if workspace.is_some() {
            MaTreeOwner::Inline(tree)
        } else {
            MaTreeOwner::Shared(Arc::new(tree))
        };
        Ok(Self {
            num_tree_nodes,
            tree_depth,
            tree,
            decoder,
            _decoder_clone_charge: None,
        })
    }
}

fn is_infinite_tree_dist(decoder: &Decoder) -> bool {
    let cluster_map = decoder.cluster_map();

    // Distribution #1 decides whether it's decision node or leaf node; if it reads 0 it's a leaf
    // node. Therefore, the tree is infinitely large if the dist always reads token other than 0.
    let cluster = cluster_map[1];
    let Some(token) = decoder.single_token(cluster) else {
        return false;
    };
    token != 0
}

/// A "flat" meta-adaptive tree, constructed with [`MaConfig::make_flat_tree`].
#[derive(Debug)]
pub struct FlatMaTree {
    nodes: Vec<FlatMaTreeNode>,
    _charge: Option<AllocHandle>,
    _table_charges: Vec<AllocHandle>,
    _table_charge_storage: Option<AllocHandle>,
    need_self_correcting: bool,
    max_prev_channel_depth: usize,
}

#[derive(Debug)]
enum FlatMaTreeNode {
    FusedDecision {
        prop_level0: u32,
        value_level0: i32,
        props_level1: (u32, u32),
        values_level1: (i32, i32),
        index_base: u32,
    },
    Table {
        prop: u32,
        value_base: i32,
        indices: Box<[u32]>,
    },
    Leaf(MaTreeLeafClustered),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MaTreeLeafClustered {
    pub(crate) cluster: u8,
    pub(crate) predictor: super::predictor::Predictor,
    pub(crate) offset: i32,
    pub(crate) multiplier: u32,
}

impl FlatMaTree {
    fn new(
        nodes: Vec<FlatMaTreeNode>,
        charge: Option<AllocHandle>,
        table_charges: Vec<AllocHandle>,
        table_charge_storage: Option<AllocHandle>,
    ) -> Self {
        let need_self_correcting = nodes.iter().any(|node| match *node {
            FlatMaTreeNode::FusedDecision {
                prop_level0: p,
                props_level1: (pl, pr),
                ..
            } => p == 15 || pl == 15 || pr == 15,
            FlatMaTreeNode::Table { prop, .. } => prop == 15,
            FlatMaTreeNode::Leaf(MaTreeLeafClustered { predictor, .. }) => {
                predictor == Predictor::SelfCorrecting
            }
        });

        let mut max_prev_channel_depth = 0usize;
        for node in &nodes {
            if let FlatMaTreeNode::FusedDecision {
                prop_level0: p,
                props_level1: (pl, pr),
                ..
            } = *node
            {
                if let Some(p) = p.checked_sub(16) {
                    max_prev_channel_depth = max_prev_channel_depth.max((p as usize / 4) + 1);
                }
                if let Some(p) = pl.checked_sub(16) {
                    max_prev_channel_depth = max_prev_channel_depth.max((p as usize / 4) + 1);
                }
                if let Some(p) = pr.checked_sub(16) {
                    max_prev_channel_depth = max_prev_channel_depth.max((p as usize / 4) + 1);
                }
            } else if let FlatMaTreeNode::Table { prop, .. } = *node
                && let Some(p) = prop.checked_sub(16)
            {
                max_prev_channel_depth = max_prev_channel_depth.max((p as usize / 4) + 1);
            }
        }

        Self {
            nodes,
            _charge: charge,
            _table_charges: table_charges,
            _table_charge_storage: table_charge_storage,
            need_self_correcting,
            max_prev_channel_depth,
        }
    }

    pub(crate) fn get_leaf<S: Sample>(&self, properties: &Properties<S>) -> &MaTreeLeafClustered {
        let mut current_node = &self.nodes[0];
        loop {
            match current_node {
                &FlatMaTreeNode::FusedDecision {
                    prop_level0: p,
                    value_level0: v,
                    props_level1: (pl, pr),
                    values_level1: (vl, vr),
                    index_base,
                } => {
                    let p0v = properties.get(p as usize);
                    let plv = properties.get(pl as usize);
                    let prv = properties.get(pr as usize);
                    let high_bit = p0v <= v;
                    let l = (plv <= vl) as u32;
                    let r = 2 | (prv <= vr) as u32;
                    let next_node = index_base + if high_bit { r } else { l };
                    current_node = &self.nodes[next_node as usize];
                }
                &FlatMaTreeNode::Table {
                    prop,
                    value_base,
                    ref indices,
                } => {
                    let v = properties.get(prop as usize);
                    let idx = v
                        .saturating_sub(value_base)
                        .clamp(0, indices.len() as i32 - 1) as usize;
                    let next_node = indices[idx];
                    current_node = &self.nodes[next_node as usize];
                }
                FlatMaTreeNode::Leaf(leaf) => return leaf,
            }
        }
    }
}

impl FlatMaTree {
    /// Returns whether self-correcting predictor should be initialized.
    ///
    /// The return value of this method can be used to optimize the decoding process, since
    /// self-correcting predictors are computationally heavy.
    #[inline]
    pub fn need_self_correcting(&self) -> bool {
        self.need_self_correcting
    }

    /// Returns the number of previously decoded channels needed in order to traverse the MA tree.
    #[inline]
    pub fn max_prev_channel_depth(&self) -> usize {
        self.max_prev_channel_depth
    }

    /// Decode a sample with the given state.
    pub fn decode_sample<S: Sample>(
        &self,
        bitstream: &mut Bitstream,
        decoder: &mut Decoder,
        properties: &Properties<S>,
        dist_multiplier: u32,
    ) -> Result<(i32, super::predictor::Predictor)> {
        let leaf = self.get_leaf(properties);
        let diff = decoder.read_varint_with_multiplier_clustered(
            bitstream,
            leaf.cluster,
            dist_multiplier,
        )?;
        let diff = unpack_signed(diff).wrapping_muladd_i32(leaf.multiplier as i32, leaf.offset);
        Ok((diff, leaf.predictor))
    }

    #[inline]
    pub(crate) fn single_node(&self) -> Option<&MaTreeLeafClustered> {
        match self.nodes.first() {
            Some(FlatMaTreeNode::Leaf(node)) => Some(node),
            _ => None,
        }
    }

    pub(crate) fn simple_table(
        &self,
        workspace: Option<&AllocTracker>,
    ) -> Result<Option<SimpleMaTable>> {
        let Some(FlatMaTreeNode::Table {
            prop: decision_prop,
            value_base,
            indices,
        }) = self.nodes.first()
        else {
            return Ok(None);
        };
        let mut parameters = None;
        for &index in indices.iter() {
            let Some(FlatMaTreeNode::Leaf(leaf)) = self.nodes.get(index as usize) else {
                return Ok(None);
            };
            let candidate = (leaf.predictor, leaf.offset, leaf.multiplier);
            if *parameters.get_or_insert(candidate) != candidate {
                return Ok(None);
            }
        }
        let Some((predictor, offset, multiplier)) = parameters else {
            return Ok(None);
        };

        let charge = workspace
            .map(|tracker| tracker.alloc::<u8>(indices.len()))
            .transpose()?;
        let mut cluster_table = Vec::new();
        cluster_table
            .try_reserve_exact(indices.len())
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        for &index in indices.iter() {
            if let FlatMaTreeNode::Leaf(leaf) = &self.nodes[index as usize] {
                cluster_table.push(leaf.cluster);
            }
        }
        Ok(Some(SimpleMaTable {
            decision_prop: *decision_prop,
            value_base: *value_base,
            predictor,
            offset,
            multiplier,
            cluster_table,
            _charge: charge,
        }))
    }
}

#[derive(Debug)]
pub(crate) struct SimpleMaTable {
    pub(crate) decision_prop: u32,
    pub(crate) value_base: i32,
    pub(crate) predictor: Predictor,
    pub(crate) offset: i32,
    pub(crate) multiplier: u32,
    pub(crate) cluster_table: Vec<u8>,
    pub(crate) _charge: Option<AllocHandle>,
}

#[derive(Debug, Clone)]
enum MaTreeNode {
    Decision {
        property: u32,
        value: i32,
        left: usize,
        right: usize,
    },
    Leaf(MaTreeLeafClustered),
}

/// Left and right links index earlier entries in this fallibly reserved
/// storage. A held tree shares the one allocation and its workspace debit.
struct CompiledTable {
    node: FlatMaTreeNode,
    children: Vec<(usize, i32)>,
    child_count: usize,
    _children_charge: Option<AllocHandle>,
    index_charge: Option<AllocHandle>,
}

#[derive(Debug)]
struct MaTree {
    root: usize,
    nodes: Vec<MaTreeNode>,
    _charge: Option<AllocHandle>,
}

#[derive(Debug)]
enum MaTreeOwner {
    Shared(Arc<MaTree>),
    Inline(MaTree),
}

impl MaTreeOwner {
    fn as_ref(&self) -> &MaTree {
        match self {
            Self::Shared(tree) => tree,
            Self::Inline(tree) => tree,
        }
    }
}

impl Clone for MaTreeOwner {
    fn clone(&self) -> Self {
        match self {
            Self::Shared(tree) => Self::Shared(Arc::clone(tree)),
            Self::Inline(tree) => Self::Inline(MaTree {
                root: tree.root,
                nodes: tree.nodes.clone(),
                _charge: None,
            }),
        }
    }
}

impl MaTree {
    fn try_copy(&self, workspace: &AllocTracker) -> Result<Self> {
        let charge = workspace.alloc::<MaTreeNode>(self.nodes.len())?;
        let mut nodes = Vec::new();
        nodes
            .try_reserve_exact(self.nodes.len())
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        nodes.extend_from_slice(&self.nodes);
        Ok(Self {
            root: self.root,
            nodes,
            _charge: Some(charge),
        })
    }

    fn next_decision_node(
        &self,
        mut node: usize,
        channel: u32,
        stream_idx: u32,
        prev_channels: u32,
    ) -> usize {
        loop {
            match self.nodes[node] {
                MaTreeNode::Decision {
                    property: property @ (0 | 1),
                    value,
                    left,
                    right,
                } => {
                    let target = if property == 0 { channel } else { stream_idx };
                    node = if target as i32 > value { left } else { right };
                }
                MaTreeNode::Decision {
                    property,
                    value,
                    left,
                    right,
                } if property >= 16 && (property - 16) / 4 >= prev_channels => {
                    node = if value < 0 { left } else { right };
                }
                _ => return node,
            }
        }
    }

    fn try_compile_to_table(
        &self,
        root: usize,
        channel: u32,
        stream_idx: u32,
        prev_channels: u32,
        next_index_base: u32,
        workspace: Option<&AllocTracker>,
    ) -> Result<Option<CompiledTable>> {
        let MaTreeNode::Decision {
            property,
            value,
            left,
            right,
        } = self.nodes[root]
        else {
            return Ok(None);
        };

        let mut lower_bound = value;
        let mut upper_bound = value;
        let Some(first_greater) = value.checked_add(1) else {
            return Ok(None);
        };
        let mut stack_charge = None;
        let mut stack = Vec::with_capacity(if workspace.is_none() { 2 } else { 0 });
        Self::reserve_flat_vec(&mut stack, 2, workspace, &mut stack_charge)?;
        stack.extend([(left, first_greater..=i32::MAX), (right, i32::MIN..=value)]);
        let mut range_charge = None;
        let mut range_nodes = Vec::new();
        let mut keep_range_node = |node, bound| -> Result<()> {
            Self::reserve_flat_vec(&mut range_nodes, 1, workspace, &mut range_charge)?;
            range_nodes.push((node, bound));
            Ok(())
        };
        while let Some((node, range)) = stack.pop() {
            let node = self.next_decision_node(node, channel, stream_idx, prev_channels);
            let (value, left, right) = match self.nodes[node] {
                MaTreeNode::Decision {
                    property: target_property,
                    value,
                    left,
                    right,
                } if target_property == property => (value, left, right),
                _ => {
                    keep_range_node(node, *range.end())?;
                    continue;
                }
            };
            let new_lower_bound = lower_bound.min(value);
            let new_upper_bound = upper_bound.max(value);
            if new_upper_bound.abs_diff(new_lower_bound) > 1024 - 2 {
                keep_range_node(node, *range.end())?;
                continue;
            }
            lower_bound = new_lower_bound;
            upper_bound = new_upper_bound;

            let right_range = (*range.start())..=value;
            if let Some(start) = value.checked_add(1)
                && start <= *range.end()
            {
                Self::reserve_flat_vec(&mut stack, 1, workspace, &mut stack_charge)?;
                stack.push((left, start..=*range.end()));
            }
            if !right_range.is_empty() {
                Self::reserve_flat_vec(&mut stack, 1, workspace, &mut stack_charge)?;
                stack.push((right, right_range));
            }
        }
        drop(stack);
        drop(stack_charge);
        if range_nodes.len() < 4 {
            return Ok(None);
        }

        range_nodes.sort_unstable_by_key(|(_, range_end)| *range_end);
        let Some(mut range_start) = lower_bound.checked_sub(1) else {
            return Ok(None);
        };

        let index_count = upper_bound.abs_diff(lower_bound) as usize + 2;
        let index_charge = workspace
            .map(|tracker| tracker.alloc::<u32>(index_count))
            .transpose()?;
        let mut indices = Vec::new();
        indices
            .try_reserve_exact(index_count)
            .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        indices.resize(index_count, 0);

        let mut next_index = 0usize;
        let mut child_count = 0usize;
        for (idx, (_, range_end)) in range_nodes.iter().copied().enumerate() {
            let index = next_index_base
                .checked_add(idx as u32)
                .ok_or(crate::Error::InvalidMaTree)?;
            child_count += 1;
            if range_end == i32::MAX {
                *indices.last_mut().ok_or(crate::Error::InvalidMaTree)? = index;
                break;
            }
            let len = range_end.abs_diff(range_start) as usize;
            let Some(end_index) = next_index.checked_add(len) else {
                return Ok(None);
            };
            let Some(range) = indices.get_mut(next_index..end_index) else {
                return Ok(None);
            };
            range.fill(index);
            next_index = end_index;
            range_start = range_end;
        }

        Ok(Some(CompiledTable {
            node: FlatMaTreeNode::Table {
                prop: property,
                value_base: lower_bound,
                indices: indices.into_boxed_slice(),
            },
            children: range_nodes,
            child_count,
            _children_charge: range_charge,
            index_charge,
        }))
    }

    fn reserve_flat_vec<T>(
        values: &mut Vec<T>,
        additional: usize,
        workspace: Option<&AllocTracker>,
        charge: &mut Option<AllocHandle>,
    ) -> Result<()> {
        let Some(tracker) = workspace else {
            return Ok(());
        };
        let allocation_error = || jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into());
        let required = values
            .len()
            .checked_add(additional)
            .ok_or_else(allocation_error)?;
        if required <= values.capacity() {
            return Ok(());
        }
        let capacity = required.max(values.capacity().saturating_mul(2)).max(4);
        let next_charge = tracker.alloc::<T>(capacity)?;
        let mut replacement = Vec::new();
        replacement
            .try_reserve_exact(capacity)
            .map_err(|_| allocation_error())?;
        replacement.append(values);
        *values = replacement;
        *charge = Some(next_charge);
        Ok(())
    }

    fn reserve_flat_queue(
        queue: &mut std::collections::VecDeque<usize>,
        additional: usize,
        workspace: Option<&AllocTracker>,
        charge: &mut Option<AllocHandle>,
    ) -> Result<()> {
        let Some(tracker) = workspace else {
            return Ok(());
        };
        let allocation_error = || jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into());
        let required = queue
            .len()
            .checked_add(additional)
            .ok_or_else(allocation_error)?;
        if required <= queue.capacity() {
            return Ok(());
        }
        let capacity = required.max(queue.capacity().saturating_mul(2)).max(4);
        let next_charge = tracker.alloc::<usize>(capacity)?;
        let mut replacement = std::collections::VecDeque::new();
        replacement
            .try_reserve_exact(capacity)
            .map_err(|_| allocation_error())?;
        replacement.append(queue);
        *queue = replacement;
        *charge = Some(next_charge);
        Ok(())
    }

    fn flatten(
        &self,
        channel: u32,
        stream_idx: u32,
        prev_channels: u32,
        workspace: Option<&AllocTracker>,
    ) -> Result<FlatMaTree> {
        let target = self.next_decision_node(self.root, channel, stream_idx, prev_channels);
        let mut queue_charge = None;
        let mut q = std::collections::VecDeque::new();
        Self::reserve_flat_queue(&mut q, 1, workspace, &mut queue_charge)?;
        q.push_back(target);

        let mut table_charge_storage = None;
        let mut table_charges = Vec::new();
        let mut charge = None;
        let mut out = Vec::new();
        let mut push_node = |node| -> Result<()> {
            Self::reserve_flat_vec(&mut out, 1, workspace, &mut charge)?;
            out.push(node);
            Ok(())
        };
        let mut next_base = 1u32;
        while let Some(target) = q.pop_front() {
            let target = self.next_decision_node(target, channel, stream_idx, prev_channels);
            if let Some(mut table) = self.try_compile_to_table(
                target,
                channel,
                stream_idx,
                prev_channels,
                next_base,
                workspace,
            )? {
                if table.index_charge.is_some() {
                    Self::reserve_flat_vec(
                        &mut table_charges,
                        1,
                        workspace,
                        &mut table_charge_storage,
                    )?;
                    table_charges.extend(table.index_charge.take());
                }
                push_node(table.node)?;
                Self::reserve_flat_queue(&mut q, table.child_count, workspace, &mut queue_charge)?;
                q.extend(
                    table.children[..table.child_count]
                        .iter()
                        .map(|(node, _)| *node),
                );
                next_base += table.child_count as u32;
                continue;
            }

            match self.nodes[target] {
                MaTreeNode::Decision {
                    property,
                    value,
                    left,
                    right,
                } => {
                    let left = self.next_decision_node(left, channel, stream_idx, prev_channels);
                    let (lp, lv, ll, lr) = match self.nodes[left] {
                        MaTreeNode::Decision {
                            property,
                            value,
                            left,
                            right,
                        } => (property, value, left, right),
                        _ => (0, 0, left, left),
                    };
                    let right = self.next_decision_node(right, channel, stream_idx, prev_channels);
                    let (rp, rv, rl, rr) = match self.nodes[right] {
                        MaTreeNode::Decision {
                            property,
                            value,
                            left,
                            right,
                        } => (property, value, left, right),
                        _ => (0, 0, right, right),
                    };
                    push_node(FlatMaTreeNode::FusedDecision {
                        prop_level0: property,
                        value_level0: value,
                        props_level1: (lp, rp),
                        values_level1: (lv, rv),
                        index_base: next_base,
                    })?;
                    Self::reserve_flat_queue(&mut q, 4, workspace, &mut queue_charge)?;
                    q.push_back(ll);
                    q.push_back(lr);
                    q.push_back(rl);
                    q.push_back(rr);
                    next_base += 4;
                }
                MaTreeNode::Leaf(ref leaf) => {
                    push_node(FlatMaTreeNode::Leaf(leaf.clone()))?;
                }
            }
        }

        Ok(FlatMaTree::new(
            out,
            charge,
            table_charges,
            table_charge_storage,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controlled_tree_copy_charges_each_live_node_array() {
        let tree = MaTree {
            root: 0,
            nodes: vec![MaTreeNode::Leaf(MaTreeLeafClustered {
                cluster: 2,
                predictor: Predictor::Zero,
                offset: 3,
                multiplier: 1,
            })],
            _charge: None,
        };
        let bytes = size_of::<MaTreeNode>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        assert!(tree.try_copy(&workspace).is_err());
        workspace.expand_limit(1);
        let copy = tree.try_copy(&workspace).unwrap();
        assert!(matches!(
            copy.nodes.as_slice(),
            [MaTreeNode::Leaf(MaTreeLeafClustered { cluster: 2, offset: 3, .. })]
        ));
        assert!(tree.try_copy(&workspace).is_err());
        drop(copy);
        workspace.shrink_limit(bytes).unwrap();
    }

    #[test]
    fn flat_queue_retains_order_and_charges_overlapping_capacity() {
        let word = size_of::<usize>();
        let workspace = AllocTracker::with_limit(12 * word - 1);
        let mut charge = None;
        let mut queue = std::collections::VecDeque::new();
        MaTree::reserve_flat_queue(&mut queue, 4, Some(&workspace), &mut charge).unwrap();
        queue.extend([1, 2, 3, 4]);
        assert!(MaTree::reserve_flat_queue(&mut queue, 1, Some(&workspace), &mut charge).is_err());
        assert_eq!(queue, [1, 2, 3, 4]);

        workspace.expand_limit(1);
        MaTree::reserve_flat_queue(&mut queue, 1, Some(&workspace), &mut charge).unwrap();
        queue.push_back(5);
        assert_eq!(queue, [1, 2, 3, 4, 5]);
        assert!(workspace.shrink_limit(4 * word + 1).is_err());
        drop(queue);
        drop(charge);
        workspace.shrink_limit(12 * word).unwrap();
    }

    #[test]
    fn tree_indices_preserve_channel_pruning_and_compiled_decision_order() {
        let leaf = |cluster| {
            MaTreeNode::Leaf(MaTreeLeafClustered {
                cluster,
                predictor: Predictor::Zero,
                offset: 0,
                multiplier: 1,
            })
        };
        let tree = MaTree {
            root: 7,
            nodes: vec![
                leaf(10),
                leaf(20),
                leaf(30),
                leaf(40),
                MaTreeNode::Decision {
                    property: 3,
                    value: 3,
                    left: 3,
                    right: 2,
                },
                MaTreeNode::Decision {
                    property: 3,
                    value: 1,
                    left: 1,
                    right: 0,
                },
                MaTreeNode::Decision {
                    property: 3,
                    value: 2,
                    left: 4,
                    right: 5,
                },
                MaTreeNode::Decision {
                    property: 0,
                    value: 0,
                    left: 6,
                    right: 0,
                },
            ],
            _charge: None,
        };
        let one = tree.flatten(0, 0, 0, None).unwrap();
        assert!(matches!(&one.nodes[..], [FlatMaTreeNode::Leaf(leaf)] if leaf.cluster == 10));
        let node_size = size_of::<FlatMaTreeNode>();
        let tables = 4 * size_of::<u32>() + 4 * size_of::<AllocHandle>();
        let peak = 12 * node_size + 4 * size_of::<usize>() + tables;
        let workspace = AllocTracker::with_limit(peak - 1);
        assert!(tree.flatten(1, 0, 0, Some(&workspace)).is_err());
        assert!(workspace.shrink_limit(peak - 1).is_ok());
        workspace.expand_limit(peak);
        let tracked = tree.flatten(1, 0, 0, Some(&workspace)).unwrap();
        assert!(
            workspace
                .shrink_limit(peak - 8 * node_size - tables + 1)
                .is_err()
        );
        drop(tracked);
        workspace.shrink_limit(peak).unwrap();

        let table_scratch =
            4 * size_of::<(usize, std::ops::RangeInclusive<i32>)>() + 4 * size_of::<(usize, i32)>();
        let scratch = AllocTracker::with_limit(table_scratch - 1);
        let root = tree.next_decision_node(tree.root, 1, 0, 0);
        assert!(
            tree.try_compile_to_table(root, 1, 0, 0, 1, Some(&scratch))
                .is_err()
        );
        assert!(scratch.shrink_limit(table_scratch - 1).is_ok());
        scratch.expand_limit(table_scratch);
        assert!(
            tree.try_compile_to_table(root, 1, 0, 0, 1, Some(&scratch))
                .unwrap()
                .is_some()
        );
        scratch.shrink_limit(table_scratch).unwrap();

        let table = tree.flatten(1, 0, 0, None).unwrap();
        match &table.nodes[..] {
            [
                FlatMaTreeNode::Table {
                    prop: 3,
                    value_base: 1,
                    indices,
                },
                leaves @ ..,
            ] => {
                assert_eq!(&**indices, &[1, 2, 3, 4]);
                assert_eq!(leaves.len(), 4);
                for (node, cluster) in leaves.iter().zip([10, 20, 30, 40]) {
                    assert!(matches!(node, FlatMaTreeNode::Leaf(leaf) if leaf.cluster == cluster));
                }
            }
            other => panic!("expected four canonical decisions below one table: {other:?}"),
        }
        let workspace = AllocTracker::with_limit(3);
        assert!(matches!(
            table.simple_table(Some(&workspace)),
            Err(crate::Error::Buffer(_))
        ));
        workspace.expand_limit(1);
        let simple = table.simple_table(Some(&workspace)).unwrap().unwrap();
        assert_eq!(simple.cluster_table, [10, 20, 30, 40]);
        assert!(workspace.shrink_limit(1).is_err());
        drop(simple);
        workspace.shrink_limit(4).unwrap();
    }
}
