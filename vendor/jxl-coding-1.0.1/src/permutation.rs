use jxl_bitstream::Bitstream;
use jxl_grid::{AllocHandle, AllocTracker};

use crate::Error;

/// Read a permutation from the entropy encoded stream.
pub fn read_permutation(
    bitstream: &mut Bitstream,
    decoder: &mut crate::Decoder,
    size: u32,
    skip: u32,
) -> crate::CodingResult<Vec<usize>> {
    read_permutation_with_workspace(bitstream, decoder, size, skip, None)
        .map(|(permutation, _)| permutation)
}

/// Read a permutation and return the charge that must live with its entries.
///
/// The supplied tracker also covers temporary workspace until it is released.
pub fn read_permutation_with_workspace(
    bitstream: &mut Bitstream,
    decoder: &mut crate::Decoder,
    size: u32,
    skip: u32,
    workspace: Option<&AllocTracker>,
) -> crate::CodingResult<(Vec<usize>, Option<AllocHandle>)> {
    let remaining = size.checked_sub(skip).ok_or(Error::InvalidPermutation)?;
    let end = decoder.read_varint(bitstream, get_context(size))?;
    if end > remaining {
        tracing::error!(size, skip, end, "Invalid permutation");
        return Err(Error::InvalidPermutation);
    }

    let _lehmer_charge = workspace
        .map(|tracker| tracker.alloc::<u32>(end as usize))
        .transpose()
        .map_err(Error::PermutationBudget)?;
    let mut lehmer = Vec::new();
    lehmer
        .try_reserve_exact(end as usize)
        .map_err(Error::PermutationAllocation)?;
    let mut prev_val = 0u32;
    for idx in 0..end {
        let val = decoder.read_varint(bitstream, get_context(prev_val))?;
        if val >= remaining - idx {
            tracing::error!(idx = idx + skip, size, lehmer = val, "Invalid permutation");
            return Err(Error::InvalidPermutation);
        }
        lehmer.push(val);
        prev_val = val;
    }

    let _temp_charge = workspace
        .map(|tracker| tracker.alloc::<usize>(remaining as usize))
        .transpose()
        .map_err(Error::PermutationBudget)?;
    let mut temp = Vec::new();
    temp.try_reserve_exact(remaining as usize)
        .map_err(Error::PermutationAllocation)?;
    temp.extend((skip as usize)..(size as usize));
    let permutation_charge = workspace
        .map(|tracker| tracker.alloc::<usize>(size as usize))
        .transpose()
        .map_err(Error::PermutationBudget)?;
    let mut permutation = Vec::new();
    permutation
        .try_reserve_exact(size as usize)
        .map_err(Error::PermutationAllocation)?;
    permutation.extend(0..(skip as usize));
    for idx in lehmer {
        permutation.push(temp.remove(idx as usize));
    }
    permutation.extend(temp);

    Ok((permutation, permutation_charge))
}

fn get_context(x: u32) -> u32 {
    crate::add_log2_ceil(x).min(7)
}
