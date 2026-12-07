use jxl_bitstream::{Bitstream, U};
use jxl_coding::Decoder;
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_oxide_common::Bundle;

/// Parameters for decoding `HfPass`.
#[derive(Debug, Copy, Clone)]
pub struct HfPassParams<'a> {
    hf_block_ctx: &'a crate::HfBlockContext,
    num_hf_presets: u32,
    workspace: Option<&'a AllocTracker>,
}

impl<'a> HfPassParams<'a> {
    pub fn new(hf_block_ctx: &'a crate::HfBlockContext, num_hf_presets: u32) -> Self {
        Self {
            hf_block_ctx,
            num_hf_presets,
            workspace: None,
        }
    }

    pub fn with_workspace(mut self, workspace: Option<&'a AllocTracker>) -> Self {
        self.workspace = workspace;
        self
    }
}

/// HF coefficient decoder configuration.
///
/// Includes distribution for the entropy decoder and the order of HF coefficients. This struct is
/// passed as a parameter when [decoding HF coefficients][crate::write_hf_coeff].
#[derive(Debug)]
pub struct HfPass {
    permutation: [[Vec<(u16, u16)>; 3]; 13],
    hf_dist: Decoder,
    _order_charges: [Option<AllocHandle>; 13],
}

impl Bundle<HfPassParams<'_>> for HfPass {
    type Error = crate::Error;

    fn parse(bitstream: &mut Bitstream, params: HfPassParams<'_>) -> crate::Result<Self> {
        let HfPassParams {
            hf_block_ctx,
            num_hf_presets,
            workspace,
        } = params;
        let mut used_orders = bitstream.read_u32(0x5F, 0x13, 0x00, U(13))?;
        let mut decoder = (used_orders != 0)
            .then(|| Decoder::parse_with_workspace(bitstream, 8, workspace))
            .transpose()?;

        let mut order_charges: [Option<AllocHandle>; 13] = Default::default();
        let mut permutation: [_; 13] =
            std::array::from_fn(|_| [Vec::new(), Vec::new(), Vec::new()]);
        if let Some(decoder) = &mut decoder {
            let mut natural = NaturalOrderCache::new(workspace);
            let it = permutation.iter_mut().zip(BLOCK_SIZES).enumerate();
            for (idx, (permutation, (bw, bh))) in it {
                if used_orders & 1 != 0 {
                    let size = (bw * bh) as u32;
                    let skip = size / 64;
                    order_charges[idx] = workspace
                        .map(|tracker| tracker.alloc::<(u16, u16)>(3 * size as usize))
                        .transpose()?;
                    let natural_order = natural.get(idx)?;
                    for permutation in permutation {
                        let (indices, index_charge) = jxl_coding::read_permutation_with_workspace(
                            bitstream, decoder, size, skip, workspace,
                        )?;
                        let _index_charge = index_charge;
                        let mut indices = indices;
                        permutation.try_reserve_exact(indices.len()).map_err(|_| {
                            jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into())
                        })?;
                        permutation.extend(indices.drain(..).map(|index| natural_order[index]));
                    }
                }

                used_orders >>= 1;
            }
            decoder.finalize()?;
        }

        let distributions = 495u32
            .checked_mul(num_hf_presets)
            .and_then(|count| count.checked_mul(hf_block_ctx.num_block_clusters))
            .ok_or(jxl_bitstream::Error::ProfileConformance(
                "HF distributions overflow",
            ))?;
        let hf_dist = Decoder::parse_with_workspace(bitstream, distributions, workspace)?;

        Ok(Self {
            permutation,
            hf_dist,
            _order_charges: order_charges,
        })
    }
}

impl HfPass {
    pub(crate) fn clone_decoder(
        &self,
        workspace: Option<&AllocTracker>,
    ) -> crate::Result<(Option<AllocHandle>, Decoder)> {
        if let Some(workspace) = workspace {
            let (decoder, charge) = self.hf_dist.try_clone_with_workspace(workspace)?;
            Ok((Some(charge), decoder))
        } else {
            Ok((None, self.hf_dist.clone()))
        }
    }

    pub(crate) fn order<'a>(
        &'a self,
        order_id: usize,
        channel: usize,
        natural: &'a mut NaturalOrderCache<'_>,
    ) -> crate::Result<&'a [(u16, u16)]> {
        let permutation = &self.permutation[order_id][channel];
        if permutation.is_empty() {
            natural.get(order_id)
        } else {
            Ok(permutation)
        }
    }
}

const BLOCK_SIZES: [(usize, usize); 13] = [
    (8, 8),
    (8, 8),
    (16, 16),
    (32, 32),
    (16, 8),
    (32, 8),
    (32, 16),
    (64, 64),
    (64, 32),
    (128, 128),
    (128, 64),
    (256, 256),
    (256, 128),
];

const NATURAL_ORDER: [&[(u16, u16)]; 9] = [
    &const_compute_natural_order::<{ BLOCK_SIZES[0].0 * BLOCK_SIZES[0].1 }>(BLOCK_SIZES[0]),
    &const_compute_natural_order::<{ BLOCK_SIZES[1].0 * BLOCK_SIZES[1].1 }>(BLOCK_SIZES[1]),
    &const_compute_natural_order::<{ BLOCK_SIZES[2].0 * BLOCK_SIZES[2].1 }>(BLOCK_SIZES[2]),
    &const_compute_natural_order::<{ BLOCK_SIZES[3].0 * BLOCK_SIZES[3].1 }>(BLOCK_SIZES[3]),
    &const_compute_natural_order::<{ BLOCK_SIZES[4].0 * BLOCK_SIZES[4].1 }>(BLOCK_SIZES[4]),
    &const_compute_natural_order::<{ BLOCK_SIZES[5].0 * BLOCK_SIZES[5].1 }>(BLOCK_SIZES[5]),
    &const_compute_natural_order::<{ BLOCK_SIZES[6].0 * BLOCK_SIZES[6].1 }>(BLOCK_SIZES[6]),
    &const_compute_natural_order::<{ BLOCK_SIZES[7].0 * BLOCK_SIZES[7].1 }>(BLOCK_SIZES[7]),
    &const_compute_natural_order::<{ BLOCK_SIZES[8].0 * BLOCK_SIZES[8].1 }>(BLOCK_SIZES[8]),
];

pub const DCT8_NATURAL_ORDER: &[(u16, u16)] = NATURAL_ORDER[0];

pub(crate) struct NaturalOrderCache<'a> {
    workspace: Option<&'a AllocTracker>,
    large: [Option<(Vec<(u16, u16)>, AllocHandle)>; 4],
}

impl<'a> NaturalOrderCache<'a> {
    pub(crate) fn new(workspace: Option<&'a AllocTracker>) -> Self {
        Self {
            workspace,
            large: Default::default(),
        }
    }

    fn get(&mut self, order_id: usize) -> crate::Result<&[(u16, u16)]> {
        let Some(workspace) = self.workspace else {
            return Ok(natural_order_lazy(order_id));
        };
        let Some(index) = order_id.checked_sub(NATURAL_ORDER.len()) else {
            return Ok(NATURAL_ORDER[order_id]);
        };
        let (width, height) = BLOCK_SIZES[order_id];
        let slot = &mut self.large[index];
        if slot.is_none() {
            let count = width * height;
            let charge = workspace.alloc::<(u16, u16)>(count)?;
            let mut order = Vec::new();
            order
                .try_reserve_exact(count)
                .map_err(|_| jxl_bitstream::Error::Io(std::io::ErrorKind::OutOfMemory.into()))?;
            order.resize(count, (0, 0));
            fill_natural_order((width, height), &mut order);
            return Ok(&slot.insert((order, charge)).0);
        }
        let (order, _) = slot
            .as_ref()
            .ok_or(jxl_bitstream::Error::ValidationFailed("HF order missing"))?;
        Ok(order)
    }
}

fn natural_order_lazy(idx: usize) -> &'static [(u16, u16)] {
    if idx >= 13 {
        panic!("Order ID out of bounds");
    }
    let block_size = BLOCK_SIZES[idx];
    let Some(idx) = idx.checked_sub(NATURAL_ORDER.len()) else {
        return NATURAL_ORDER[idx];
    };

    static INITIALIZER: [std::sync::Once; 4] = [
        std::sync::Once::new(),
        std::sync::Once::new(),
        std::sync::Once::new(),
        std::sync::Once::new(),
    ];
    static mut LARGE_NATURAL_ORDER: [Vec<(u16, u16)>; 4] =
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    // TODO: Replace this with `OnceLock` when it is available in stable.
    INITIALIZER[idx].call_once(|| {
        // SAFETY: this is the only thread accessing LARGE_NATURAL_ORDER[idx],
        // as we're in call_once
        let natural_order = unsafe { &mut LARGE_NATURAL_ORDER[idx] };
        natural_order.resize(block_size.0 * block_size.1, (0, 0));
        fill_natural_order(block_size, natural_order);
    });
    // SAFETY: none of the threads will have mutable access to LARGE_NATURAL_ORDER[idx],
    // as we used call_once
    unsafe { &LARGE_NATURAL_ORDER[idx] }
}

const fn const_compute_natural_order<const N: usize>((bw, bh): (usize, usize)) -> [(u16, u16); N] {
    let y_scale = bw / bh;

    let mut ret = [(0u16, 0u16); N];
    let mut idx = 0usize;
    let lbw = bw / 8;
    let lbh = bh / 8;

    while idx < lbw * lbh {
        let x = idx % lbw;
        let y = idx / lbw;
        ret[idx] = (x as u16, y as u16);
        idx += 1;
    }

    let mut dist = 1usize;
    while dist < 2 * bw {
        let margin = dist.saturating_sub(bw);
        let mut order = margin;
        while order < dist - margin {
            let (x, y) = if dist % 2 == 1 {
                (order, dist - 1 - order)
            } else {
                (dist - 1 - order, order)
            };
            order += 1;

            if x < lbw && y < lbw {
                continue;
            }
            if y % y_scale != 0 {
                continue;
            }
            ret[idx] = (x as u16, (y / y_scale) as u16);
            idx += 1;
        }
        dist += 1;
    }

    ret
}

fn fill_natural_order((bw, bh): (usize, usize), output: &mut [(u16, u16)]) {
    let y_scale = bw / bh;

    let mut idx = 0usize;
    let lbw = bw / 8;
    let lbh = bh / 8;

    while idx < lbw * lbh {
        let x = idx % lbw;
        let y = idx / lbw;
        output[idx] = (x as u16, y as u16);
        idx += 1;
    }

    for dist in 1..(2 * bw) {
        let margin = dist.saturating_sub(bw);
        for order in margin..(dist - margin) {
            let (x, y) = if dist % 2 == 1 {
                (order, dist - 1 - order)
            } else {
                (dist - 1 - order, order)
            };

            if x < lbw && y < lbw {
                continue;
            }
            if y % y_scale != 0 {
                continue;
            }
            output[idx] = (x as u16, (y / y_scale) as u16);
            idx += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AllocTracker, BLOCK_SIZES, NaturalOrderCache, natural_order_lazy};

    #[test]
    fn large_natural_order_uses_one_exact_charge_and_matches_ordinary_order() {
        let order_id = 9;
        let (width, height) = BLOCK_SIZES[order_id];
        let bytes = width * height * size_of::<(u16, u16)>();
        let workspace = AllocTracker::with_limit(bytes - 1);
        let mut cache = NaturalOrderCache::new(Some(&workspace));
        assert!(cache.get(order_id).is_err());
        assert!(workspace.alloc::<u8>(bytes - 1).is_ok());

        workspace.expand_limit(1);
        let order = cache.get(order_id).unwrap();
        assert_eq!(order, natural_order_lazy(order_id));
        let address = order.as_ptr();
        assert!(workspace.alloc::<u8>(1).is_err());
        assert_eq!(cache.get(order_id).unwrap().as_ptr(), address);
        drop(cache);
        assert!(workspace.alloc::<u8>(bytes).is_ok());
    }
}
