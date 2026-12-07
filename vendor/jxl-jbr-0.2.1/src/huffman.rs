use jxl_bitstream::{Bitstream, U};
use jxl_oxide_common::Bundle;

#[derive(Debug)]
pub(crate) struct HuffmanCode {
    pub(crate) is_ac: bool,
    pub(crate) id: u8,
    pub(crate) is_last: bool,
    pub(crate) counts: [u8; 17],
    pub(crate) values: Vec<u8>,
}

impl HuffmanCode {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn encoded_len(&self) -> usize {
        if self.is_empty() {
            0
        } else {
            16 + self.values.len()
        }
    }

    pub fn build(&self) -> BuiltHuffmanTable {
        let counts = &self.counts;
        let values = &self.values;

        let mut lengths = [0u8; 257];
        let mut next_lengths = &mut lengths[..values.len()];
        for (len, &count) in counts.iter().enumerate() {
            let (buf, next) = next_lengths.split_at_mut(usize::from(count));
            buf.fill(len as u8);
            next_lengths = next;
        }

        let mut reordered_lengths = [0u8; 256];
        let mut reordered_bits = [0u64; 256];
        let mut next_code = 0u64;
        let mut prev_len = lengths[0];
        // The final symbol is the reconstruction sentinel.
        let ordered = &lengths[..values.len().saturating_sub(1)];
        for (&value, &len) in values.iter().zip(ordered) {
            if len != prev_len {
                next_code <<= len - prev_len;
                prev_len = len;
            }
            let idx = usize::from(value);
            reordered_lengths[idx] = len;
            reordered_bits[idx] = next_code << (64 - len);
            next_code += 1;
        }

        BuiltHuffmanTable {
            lengths: reordered_lengths,
            bits: reordered_bits,
        }
    }
}

impl Bundle for HuffmanCode {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        let is_ac = bitstream.read_bool()?;
        let id = bitstream.read_bits(2)? as u8;
        let is_last = bitstream.read_bool()?;

        let mut counts = [0u8; 17];
        let mut sum_counts = 0u32;
        for count in &mut counts {
            let x = bitstream.read_u32(0, 1, 2 + U(3), U(8))?;
            sum_counts += x;
            *count = x as u8;
        }
        // JPEG permits at most 256 symbols plus the reconstruction sentinel.
        // A zero-length code or a sentinel with no actual symbol cannot build
        // a table. Empty DHT is represented by entirely zero counts.
        if counts[0] != 0 || sum_counts > 257 || sum_counts == 1 {
            return Err(jxl_bitstream::Error::ValidationFailed(
                "invalid Huffman counts",
            ));
        }
        let mut available = 1i32;
        for count in counts.iter().skip(1) {
            available = 2 * available - i32::from(*count);
            if available < 0 {
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "oversubscribed Huffman tree",
                ));
            }
        }
        let mut values = Vec::new();
        values
            .try_reserve_exact(sum_counts as usize)
            .map_err(|_| jxl_bitstream::Error::ValidationFailed("Huffman allocation refused"))?;
        for _ in 0..sum_counts {
            values.push(bitstream.read_u32(U(2), 4 + U(2), 8 + U(4), 1 + U(8))? as u8);
        }

        Ok(Self {
            is_ac,
            id,
            is_last,
            counts,
            values,
        })
    }
}

pub(crate) struct BuiltHuffmanTable {
    lengths: [u8; 256],
    bits: [u64; 256],
}

impl std::fmt::Debug for BuiltHuffmanTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        struct Helper<'a>(&'a BuiltHuffmanTable);
        impl std::fmt::Debug for Helper<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let entries = std::iter::zip(&self.0.lengths, &self.0.bits)
                    .enumerate()
                    .filter_map(|(sym, (&len, &bit))| {
                        if len == 0 {
                            return None;
                        }

                        let bit = bit >> (64 - len);
                        let bits_str = format!("{bit:b}");
                        let pad = len as usize - bits_str.len();
                        let mut s = "0".repeat(pad);
                        s.push_str(&bits_str);
                        Some((sym, s))
                    });

                f.debug_map().entries(entries).finish()
            }
        }

        f.debug_struct("BulitHuffmanTable")
            .field("mapping", &Helper(self))
            .finish()
    }
}

impl BuiltHuffmanTable {
    pub fn lookup(&self, symbol: u8) -> crate::Result<(u8, u64)> {
        let idx = symbol as usize;
        let length = self.lengths.get(idx).copied().unwrap_or(0);
        if length == 0 {
            Err(crate::Error::HuffmanLookup)
        } else {
            Ok((length, self.bits[idx]))
        }
    }
}

pub(crate) static EMPTY_TABLE: BuiltHuffmanTable = BuiltHuffmanTable {
    lengths: [0; 256],
    bits: [0; 256],
};

#[cfg(test)]
mod tests {
    use super::HuffmanCode;

    #[test]
    fn empty_dht_has_no_encoded_payload() {
        let code = HuffmanCode {
            is_ac: false,
            id: 0,
            is_last: true,
            counts: [0; 17],
            values: Vec::new(),
        };
        assert!(code.is_empty());
        assert_eq!(code.encoded_len(), 0);
    }
}
