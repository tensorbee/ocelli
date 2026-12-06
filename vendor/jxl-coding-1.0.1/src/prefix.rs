//! Prefix code based on Brotli
use jxl_bitstream::Bitstream;
use jxl_grid::{AllocHandle, AllocTracker};

use crate::{CodingResult, Error};

const MAX_PREFIX_BITS: usize = 15;
const MAX_TOPLEVEL_BITS: usize = 10;
const MAX_SECONDARY_CHUNK: usize = 1 << (MAX_PREFIX_BITS - MAX_TOPLEVEL_BITS);

#[derive(Debug)]
pub struct Histogram {
    toplevel_bits: usize,
    toplevel_mask: u32,
    toplevel_entries: Vec<Entry>,
    second_level_entries: Vec<Entry>,
    _toplevel_charge: Option<AllocHandle>,
    _second_level_charge: Option<AllocHandle>,
}

#[derive(Debug, Copy, Clone, Default)]
struct Entry {
    nested: bool,
    bits_or_mask: u8,
    symbol_or_offset: u16,
}

const _: () = {
    ["size of `struct Entry`"][std::mem::size_of::<Entry>() - 4];
};

impl Histogram {
    pub(super) fn try_copy(&self, workspace: &AllocTracker) -> CodingResult<Self> {
        let (mut toplevel_entries, toplevel_charge) =
            Self::reserve_toplevel_entries(self.toplevel_entries.len(), Some(workspace))?;
        toplevel_entries.extend_from_slice(&self.toplevel_entries);
        let second_level_charge = workspace
            .alloc::<Entry>(self.second_level_entries.len())
            .map_err(Error::PrefixSecondaryBudget)?;
        let mut second_level_entries = Vec::new();
        second_level_entries
            .try_reserve_exact(self.second_level_entries.len())
            .map_err(Error::PrefixSecondaryAllocation)?;
        second_level_entries.extend_from_slice(&self.second_level_entries);
        Ok(Self {
            toplevel_bits: self.toplevel_bits,
            toplevel_mask: self.toplevel_mask,
            toplevel_entries,
            second_level_entries,
            _toplevel_charge: toplevel_charge,
            _second_level_charge: Some(second_level_charge),
        })
    }

    fn reserve_toplevel_entries(
        count: usize,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<(Vec<Entry>, Option<AllocHandle>)> {
        let charge = workspace
            .map(|tracker| tracker.alloc::<Entry>(count))
            .transpose()
            .map_err(Error::PrefixToplevelBudget)?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count)
            .map_err(Error::PrefixToplevelAllocation)?;
        Ok((entries, charge))
    }

    fn with_code_lengths(
        code_lengths: impl AsRef<[u8]>,
        code_lengths_charge: Option<AllocHandle>,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<Self> {
        let mut offsets = [0usize; MAX_PREFIX_BITS + 1];
        for &len in code_lengths.as_ref() {
            if len != 0 {
                offsets[usize::from(len)] += 1;
            }
        }
        let code_bits = offsets.iter().rposition(|&count| count != 0).unwrap_or(0);
        for len in 1..=code_bits {
            offsets[len] += offsets[len - 1];
        }
        let symbol_count = offsets[code_bits];
        let _grouped_symbols_charge = workspace
            .map(|tracker| tracker.alloc::<u16>(symbol_count))
            .transpose()
            .map_err(Error::PrefixGroupedSymbolsBudget)?;
        let mut symbols = Vec::new();
        symbols
            .try_reserve_exact(symbol_count)
            .map_err(Error::PrefixGroupedSymbolsAllocation)?;
        symbols.resize(symbol_count, 0);
        let mut next = offsets;
        for (symbol, &len) in code_lengths.as_ref().iter().enumerate() {
            if len != 0 {
                let start = &mut next[usize::from(len) - 1];
                symbols[*start] = symbol as u16;
                *start += 1;
            }
        }
        drop(code_lengths);
        drop(code_lengths_charge);

        let symbols_by_length = offsets[..=code_bits]
            .windows(2)
            .map(|span| &symbols[span[0]..span[1]]);
        let toplevel_bits = code_bits.min(MAX_TOPLEVEL_BITS);
        let entry_count = 1 << toplevel_bits;
        let _ordered_entries_charge = workspace
            .map(|tracker| tracker.alloc::<Entry>(entry_count))
            .transpose()
            .map_err(Error::PrefixOrderedEntriesBudget)?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(entry_count)
            .map_err(Error::PrefixOrderedEntriesAllocation)?;
        entries.resize(entry_count, Entry::default());
        let mut current_bits = 0u16;
        for (idx, syms) in symbols_by_length.clone().enumerate().take(toplevel_bits) {
            let shifts = toplevel_bits - 1 - idx;
            for &sym in syms {
                let entry = Entry {
                    nested: false,
                    bits_or_mask: (idx + 1) as u8,
                    symbol_or_offset: sym,
                };
                entries[current_bits as usize..][..(1 << shifts)].fill(entry);
                current_bits += 1u16 << shifts;
            }
        }

        let mut second_level_entries = Vec::new();
        let mut second_level_charge = None;
        if toplevel_bits < code_bits {
            let mut chunk = [Entry::default(); MAX_SECONDARY_CHUNK];
            let mut chunk_len = 0_usize;
            let mut remaining_entry_bits = 0usize;
            for (idx, syms) in symbols_by_length.enumerate().skip(toplevel_bits) {
                if syms.is_empty() {
                    continue;
                }

                let chunk_size_bits = idx + 1 - toplevel_bits;
                let chunk_size = 1usize << chunk_size_bits;
                if chunk_len != 0 {
                    let mult = 1usize << (chunk_size_bits - remaining_entry_bits);
                    // Expand from the end so that the unread inputs stay
                    // in the same fixed scratch array.
                    for index in (0..chunk_len).rev() {
                        let entry = chunk[index];
                        chunk[index * mult..(index + 1) * mult].fill(entry);
                    }
                    chunk_len *= mult;
                }
                for &sym in syms {
                    let entry = Entry {
                        nested: false,
                        bits_or_mask: (idx + 1) as u8,
                        symbol_or_offset: sym,
                    };
                    chunk[chunk_len] = entry;
                    chunk_len += 1;
                    if chunk_len == chunk_size {
                        let slot = entries
                            .get_mut(usize::from(current_bits))
                            .ok_or(Error::InvalidPrefixHistogram)?;
                        *slot = Entry {
                            nested: true,
                            bits_or_mask: (chunk_size - 1) as u8,
                            symbol_or_offset: u16::try_from(second_level_entries.len())
                                .map_err(|_| Error::InvalidPrefixHistogram)?,
                        };
                        Self::append_secondary_entries(
                            &chunk[..chunk_len],
                            &mut second_level_entries,
                            &mut second_level_charge,
                            workspace,
                        )?;
                        current_bits += 1;
                        chunk_len = 0;
                    }
                }
                remaining_entry_bits = chunk_size_bits;
            }

            if chunk_len != 0 {
                return Err(Error::InvalidPrefixHistogram);
            }
        }

        if current_bits == 1 << toplevel_bits {
            let (mut toplevel_entries, toplevel_charge) =
                Self::reserve_toplevel_entries(entries.len(), workspace)?;
            vec_reverse_bits(&entries, &mut toplevel_entries);
            Ok(Self {
                toplevel_bits,
                toplevel_mask: (1 << toplevel_bits) - 1,
                toplevel_entries,
                second_level_entries,
                _toplevel_charge: toplevel_charge,
                _second_level_charge: second_level_charge,
            })
        } else {
            Err(Error::InvalidPrefixHistogram)
        }
    }

    fn append_secondary_entries(
        values: &[Entry],
        entries: &mut Vec<Entry>,
        charge: &mut Option<AllocHandle>,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<()> {
        let maximum = 1 << MAX_PREFIX_BITS;
        let required = entries
            .len()
            .checked_add(values.len())
            .filter(|&len| len <= maximum)
            .ok_or(Error::InvalidPrefixHistogram)?;
        if required > entries.capacity() {
            let capacity = required
                .max(entries.capacity().saturating_mul(2))
                .min(maximum);
            let next_charge = workspace
                .map(|tracker| tracker.alloc::<Entry>(capacity))
                .transpose()
                .map_err(Error::PrefixSecondaryBudget)?;
            let mut next = Vec::new();
            next.try_reserve_exact(capacity)
                .map_err(Error::PrefixSecondaryAllocation)?;
            next.extend_from_slice(entries);
            *entries = next;
            *charge = next_charge;
        }
        vec_reverse_bits(values, entries);
        Ok(())
    }

    fn with_single_symbol(symbol: u16, workspace: Option<&AllocTracker>) -> CodingResult<Self> {
        let entry = Entry {
            nested: false,
            bits_or_mask: 0,
            symbol_or_offset: symbol,
        };
        let (mut toplevel_entries, toplevel_charge) = Self::reserve_toplevel_entries(1, workspace)?;
        toplevel_entries.push(entry);
        Ok(Self {
            toplevel_bits: 0,
            toplevel_mask: 0,
            toplevel_entries,
            second_level_entries: Vec::new(),
            _toplevel_charge: toplevel_charge,
            _second_level_charge: None,
        })
    }

    pub fn parse(
        bitstream: &mut Bitstream,
        alphabet_size: u32,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<Self> {
        if alphabet_size == 1 {
            return Self::with_single_symbol(0, workspace);
        }

        if alphabet_size > 1u32 << MAX_PREFIX_BITS {
            return Err(Error::PrefixSymbolTooLarge(alphabet_size as usize));
        }

        let hskip = bitstream.read_bits(2)?;
        if hskip == 1 {
            Self::parse_simple(bitstream, alphabet_size, workspace)
        } else {
            Self::parse_complex(bitstream, alphabet_size, hskip, workspace)
        }
    }

    fn parse_simple(
        bitstream: &mut Bitstream,
        alphabet_size: u32,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<Self> {
        let alphabet_bits = alphabet_size.next_power_of_two().trailing_zeros() as usize;
        let nsym = bitstream.read_bits(2)? + 1;
        let it = match nsym {
            1 => {
                let sym = bitstream.read_bits(alphabet_bits)?;
                if sym >= alphabet_size {
                    return Err(Error::InvalidPrefixHistogram);
                }
                return Self::with_single_symbol(sym as u16, workspace);
            }
            2 => {
                let syms = [
                    0,
                    0,
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                ];

                syms.into_iter().zip([0u8, 0, 1u8, 1])
            }
            3 => {
                let syms = [
                    0,
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                ];

                syms.into_iter().zip([0u8, 1, 2, 2])
            }
            4 => {
                let syms = [
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                    bitstream.read_bits(alphabet_bits)? as usize,
                ];
                let tree_selector = bitstream.read_bool()?;

                if tree_selector {
                    syms.into_iter().zip([1u8, 2, 3, 3])
                } else {
                    syms.into_iter().zip([2u8, 2, 2, 2])
                }
            }
            _ => unreachable!(),
        };

        let (mut code_lengths, code_lengths_charge) =
            Self::reserve_code_lengths(alphabet_size as usize, workspace)?;
        for (sym, len) in it {
            if let Some(out) = code_lengths.get_mut(sym) {
                *out = len;
            } else {
                return Err(Error::InvalidPrefixHistogram);
            }
        }
        Self::with_code_lengths(code_lengths, code_lengths_charge, workspace)
    }

    fn parse_complex(
        bitstream: &mut Bitstream,
        alphabet_size: u32,
        hskip: u32,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<Self> {
        const CODE_LENGTH_ORDER: [usize; 18] =
            [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut code_length_code_lengths = [0u8; 18];
        let mut bitacc = 0usize;

        let mut nonzero_count = 0;
        let mut nonzero_sym = 0;
        for idx in CODE_LENGTH_ORDER.into_iter().skip(hskip as usize) {
            // Read single code length code.
            let base = bitstream.read_u32(0, 4, 3, 8)? as u8;
            let len = if base == 8 {
                if bitstream.read_bool()? {
                    if bitstream.read_bool()? {
                        // 1111
                        5
                    } else {
                        // 0111
                        1
                    }
                } else {
                    // 011
                    2
                }
            } else {
                base
            };

            code_length_code_lengths[idx] = len;
            if len != 0 {
                nonzero_count += 1;
                nonzero_sym = idx;
                bitacc += 32 >> len;

                match bitacc.cmp(&32) {
                    std::cmp::Ordering::Less => {}
                    std::cmp::Ordering::Equal => break,
                    std::cmp::Ordering::Greater => return Err(Error::InvalidPrefixHistogram),
                }
            }
        }

        let code_length_histogram = if nonzero_count == 1 {
            Histogram::with_single_symbol(nonzero_sym as u16, workspace)?
        } else if bitacc != 32 {
            return Err(Error::InvalidPrefixHistogram);
        } else {
            Histogram::with_code_lengths(code_length_code_lengths, None, workspace)?
        };

        let (mut code_lengths, code_lengths_charge) =
            Self::reserve_code_lengths(alphabet_size as usize, workspace)?;
        let mut bitacc = 0usize;

        let mut prev_sym = 8u8;
        let mut last_nonzero_sym = 8u8;
        let mut last_repeat_count = 0usize;

        let mut repeat_count = 0usize;
        let mut repeat_sym = 0u8;
        for len in &mut code_lengths {
            if repeat_count > 0 {
                *len = repeat_sym;
                repeat_count -= 1;
            } else {
                let sym = code_length_histogram.read_symbol(bitstream)? as u8;
                match sym {
                    0 => {}
                    1..=15 => {
                        *len = sym;
                        last_nonzero_sym = sym;
                    }
                    16 => {
                        repeat_count = bitstream.peek_bits_prefilled(2) as usize + 3;
                        bitstream.consume_bits(2)?;
                        if prev_sym == 16 {
                            repeat_count += last_repeat_count * 3 - 8;
                            last_repeat_count += repeat_count;
                        } else {
                            last_repeat_count = repeat_count;
                        }
                        repeat_sym = last_nonzero_sym;

                        *len = repeat_sym;
                        repeat_count -= 1;
                    }
                    17 => {
                        repeat_count = bitstream.peek_bits_prefilled(3) as usize + 3;
                        bitstream.consume_bits(3)?;
                        if prev_sym == 17 {
                            repeat_count += last_repeat_count * 7 - 16;
                            last_repeat_count += repeat_count;
                        } else {
                            last_repeat_count = repeat_count;
                        }
                        repeat_sym = 0;

                        *len = repeat_sym;
                        repeat_count -= 1;
                    }
                    _ => unreachable!(),
                }
                prev_sym = sym;
            }

            if *len != 0 {
                bitacc += 1 << MAX_PREFIX_BITS.saturating_sub(*len as usize);

                if bitacc > 1 << MAX_PREFIX_BITS {
                    return Err(Error::PrefixSymbolTooLarge(bitacc));
                } else if bitacc == 1 << MAX_PREFIX_BITS && repeat_count == 0 {
                    break;
                }
            }
        }

        if bitacc != 1 << MAX_PREFIX_BITS || repeat_count > 0 {
            return Err(Error::InvalidPrefixHistogram);
        }
        Self::with_code_lengths(code_lengths, code_lengths_charge, workspace)
    }

    fn reserve_code_lengths(
        count: usize,
        workspace: Option<&AllocTracker>,
    ) -> CodingResult<(Vec<u8>, Option<AllocHandle>)> {
        let charge = workspace
            .map(|tracker| tracker.alloc::<u8>(count))
            .transpose()
            .map_err(Error::PrefixCodeLengthsBudget)?;
        let mut lengths = Vec::new();
        lengths
            .try_reserve_exact(count)
            .map_err(Error::PrefixCodeLengthsAllocation)?;
        lengths.resize(count, 0);
        Ok((lengths, charge))
    }
}

impl Clone for Histogram {
    fn clone(&self) -> Self {
        Self {
            toplevel_bits: self.toplevel_bits,
            toplevel_mask: self.toplevel_mask,
            toplevel_entries: self.toplevel_entries.clone(),
            second_level_entries: self.second_level_entries.clone(),
            _toplevel_charge: None,
            _second_level_charge: None,
        }
    }
}

impl Histogram {
    #[inline(always)]
    pub fn read_symbol(&self, bitstream: &mut Bitstream) -> CodingResult<u32> {
        let Self {
            toplevel_bits,
            toplevel_mask,
            ref toplevel_entries,
            ref second_level_entries,
            ..
        } = *self;
        let peeked = bitstream.peek_bits_const::<MAX_PREFIX_BITS>();
        let toplevel_offset = peeked & toplevel_mask;
        let toplevel_entry = toplevel_entries[toplevel_offset as usize];
        if toplevel_entry.nested {
            let chunk_offset = (peeked >> toplevel_bits) & (toplevel_entry.bits_or_mask as u32);
            let second_level_offset = toplevel_entry.symbol_or_offset as u32 + chunk_offset;
            let second_level_entry = second_level_entries[second_level_offset as usize];
            bitstream.consume_bits(second_level_entry.bits_or_mask as usize)?;
            Ok(second_level_entry.symbol_or_offset as u32)
        } else {
            bitstream.consume_bits(toplevel_entry.bits_or_mask as usize)?;
            Ok(toplevel_entry.symbol_or_offset as u32)
        }
    }

    #[inline]
    pub fn single_symbol(&self) -> Option<u32> {
        if let &[
            Entry {
                nested: false,
                bits_or_mask: 0,
                symbol_or_offset: symbol,
            },
        ] = &*self.toplevel_entries
        {
            Some(symbol as u32)
        } else {
            None
        }
    }
}

fn vec_reverse_bits(v: &[Entry], out: &mut Vec<Entry>) {
    let len = v.len();
    debug_assert!(len.is_power_of_two());
    let bits = len.trailing_zeros();
    let shift = usize::BITS - bits;
    for idx in 0..len {
        let rev_idx = idx.reverse_bits() >> shift;
        let entry = v[rev_idx];
        out.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_entries_follow_the_canonical_order_and_workspace() {
        // A complete canonical code. Its final root entry expands a
        // two-entry partial group into a four-entry secondary table.
        let lengths = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 12];
        let grouped = lengths.len() * size_of::<u16>();
        let top = (1 << MAX_TOPLEVEL_BITS) * size_of::<Entry>();
        let secondary = 4 * size_of::<Entry>();
        let short = grouped + top + secondary - 1;
        let workspace = AllocTracker::with_limit(short);
        assert!(matches!(
            Histogram::with_code_lengths(lengths, None, Some(&workspace)),
            Err(Error::PrefixSecondaryBudget(_))
        ));
        workspace.shrink_limit(short).unwrap();

        let peak = grouped + 2 * top + secondary;
        workspace.expand_limit(peak);
        let histogram = Histogram::with_code_lengths(lengths, None, Some(&workspace)).unwrap();
        let leaf = histogram.toplevel_entries.last().unwrap();
        assert!(leaf.nested);
        assert_eq!(leaf.bits_or_mask, 3);
        assert_eq!(leaf.symbol_or_offset, 0);
        let symbols: Vec<u16> = histogram
            .second_level_entries
            .iter()
            .map(|entry| entry.symbol_or_offset)
            .collect();
        assert_eq!(symbols, [10, 11, 10, 12]);
        let retained = top + secondary;
        workspace.shrink_limit(peak - retained).unwrap();
        assert!(workspace.shrink_limit(1).is_err());

        workspace.expand_limit(retained - 1);
        assert!(matches!(
            histogram.try_copy(&workspace),
            Err(Error::PrefixSecondaryBudget(_))
        ));
        workspace.expand_limit(1);
        let copy = histogram.try_copy(&workspace).unwrap();
        assert_eq!(
            copy.second_level_entries
                .iter()
                .map(|entry| entry.symbol_or_offset)
                .collect::<Vec<_>>(),
            symbols
        );
        assert!(workspace.shrink_limit(1).is_err());
        drop(copy);
        drop(histogram);
        workspace.shrink_limit(2 * retained).unwrap();
    }
}
