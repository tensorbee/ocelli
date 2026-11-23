//! Variable length decoding, Rec. ITU-T H.262 (02/2000) 7.2, 7.3 and Annex B.
//!
//! This slice of F-242 carries the bit reader, every Annex B table the
//! macroblock layer needs, and the block decode of 7.2.1 and 7.2.2 that
//! produces `QF[v][u]` through the scans of 7.3. Motion compensation and the
//! picture assembly around it are later slices.
//!
//! Every table row and every rule here is from the 02/2000 edition
//! transcribed in `docs/lld/codecs.md`'s F-242 section, with the printed
//! page of that edition beside each item. The tables are held as `const`
//! arrays in the printed row order, so a review can walk each array against
//! its printed table row by row.

use crate::video::VideoError;

/// The structure name every refusal of this module carries, matching the
/// header parsers of this decoder.
const STRUCTURE: &str = "MPEG-2 video";

/// The reason a [`Vlc`] read gives when it meets a start code prefix where
/// data was expected. The picture layer renames it for the structure the
/// start code cut short.
pub(crate) const START_CODE_PREFIX: &str = "a start code prefix where VLC data was expected";

/// A bounds-checked reader of the VLC coded data of one slice, Rec. ITU-T
/// H.262 (02/2000) 6.2.4 to 6.2.6: the macroblock and block data between this
/// slice's start code and the next. Every read is checked, so a stream that
/// ends inside a code or a field is a [`VideoError::Truncated`], and a
/// start code met where data was expected is a [`VideoError::Malformed`].
/// No input panics.
pub struct Vlc<'a> {
    data: &'a [u8],
    /// The next byte of `data` to load.
    next: usize,
    /// The loaded byte, and how many of its bits are still unread.
    current: u8,
    /// How many bits of `current` are still unread.
    left: u8,
}

impl<'a> Vlc<'a> {
    /// A reader of `data`, one slice's coded extent.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            next: 0,
            current: 0,
            left: 0,
        }
    }

    fn truncated(&self) -> VideoError {
        VideoError::Truncated {
            structure: STRUCTURE,
        }
    }

    fn malformed(&self, reason: &'static str) -> VideoError {
        VideoError::Malformed {
            structure: STRUCTURE,
            reason,
        }
    }

    /// Widens a `u32` that a clause bounds inside `i32` to `i32`, clause 4.1.
    /// Every call site comments the bound that makes the widening exact.
    fn bounded(&self, value: u32, reason: &'static str) -> Result<i32, VideoError> {
        i32::try_from(value).map_err(|_| self.malformed(reason))
    }

    fn load(&mut self) -> Result<(), VideoError> {
        let byte = self
            .data
            .get(self.next)
            .copied()
            .ok_or_else(|| self.truncated())?;
        // Start code awareness, 5.2.3 and 6.2.1: a start code can only
        // follow the coded data of a slice, byte aligned, and a load happens
        // only at a byte boundary, so this prefix is the end of the data
        // rather than a code the tables hold.
        if byte == 0
            && self.data.get(self.next + 1) == Some(&0)
            && self.data.get(self.next + 2) == Some(&1)
        {
            return Err(self.malformed(START_CODE_PREFIX));
        }
        self.next += 1;
        self.current = byte;
        self.left = 8;
        Ok(())
    }

    /// 6.2.4's macroblock loop condition, whether nextbits() is the 23 zero
    /// bits that open a start code prefix, read without consuming. Bits
    /// past the end of the data count as zero, so a slice whose bytes end
    /// in zero stuffing, or end exactly at a macroblock boundary, also ends
    /// there. Zero stuffing bytes before the prefix, which 6.2.1's
    /// next_start_code() permits, satisfy the condition too.
    pub fn at_start_code_prefix(&self) -> bool {
        // `left` is at most 8, so the shift stays inside u16.
        let unread_mask = (1u16 << self.left) - 1;
        if u16::from(self.current) & unread_mask != 0 {
            return false;
        }
        let mut zeros = u32::from(self.left);
        let mut index = self.next;
        while zeros < 23 {
            match self.data.get(index) {
                None => return true,
                Some(&0) => zeros += 8,
                Some(&byte) => return zeros + byte.leading_zeros() >= 23,
            }
            index += 1;
        }
        true
    }

    /// u(1), one bit.
    pub fn flag(&mut self) -> Result<bool, VideoError> {
        if self.left == 0 {
            self.load()?;
        }
        self.left -= 1;
        Ok((self.current >> self.left) & 1 == 1)
    }

    /// u(n) for n of 0 to 24, big endian. A wider read is refused, because no
    /// field of the syntax this reader serves is wider.
    pub fn bits(&mut self, count: u8) -> Result<u32, VideoError> {
        if count > 24 {
            return Err(self.malformed("a field wider than 24 bits"));
        }
        let mut value = 0u32;
        for _ in 0..count {
            value = value << 1 | u32::from(self.flag()?);
        }
        Ok(value)
    }
}

/// The longest code of any table this module reads bit by bit through
/// [`read_row`]: the 11-bit codes of Table B.1 and Table B.10. A run of
/// bits longer than this with no match is a code no table holds.
const MAX_VLC_CODE_LEN: u8 = 11;

/// Decodes one VLC of `table` by reading bit by bit and matching the
/// accumulated code against the rows, each a `(code, length, value)` with
/// the code right aligned. The tables of Annex B are prefix free, so the
/// first row whose length and code match is the row the bitstream carries,
/// and a run of [`MAX_VLC_CODE_LEN`] bits with no match is refused by name.
fn read_row<T: Copy>(
    vlc: &mut Vlc,
    table: &[(u32, u8, T)],
    reason: &'static str,
) -> Result<T, VideoError> {
    let mut code = 0u32;
    for len in 1u8..=MAX_VLC_CODE_LEN {
        code = code << 1 | u32::from(vlc.flag()?);
        for &(row_code, row_len, value) in table {
            if row_len == len && row_code == code {
                return Ok(value);
            }
        }
    }
    Err(vlc.malformed(reason))
}

/// Table B.12, `dct_dc_size_luminance`, printed p. 129, for cc 0.
const DCT_DC_SIZE_LUMINANCE: [(u32, u8, u8); 12] = [
    (0b100, 3, 0),
    (0b00, 2, 1),
    (0b01, 2, 2),
    (0b101, 3, 3),
    (0b110, 3, 4),
    (0b1110, 4, 5),
    (0b11110, 5, 6),
    (0b111110, 6, 7),
    (0b1111110, 7, 8),
    (0b11111110, 8, 9),
    (0b111111110, 9, 10),
    (0b111111111, 9, 11),
];

/// Table B.13, `dct_dc_size_chrominance`, printed p. 129, for cc 1 and cc 2.
const DCT_DC_SIZE_CHROMINANCE: [(u32, u8, u8); 12] = [
    (0b00, 2, 0),
    (0b01, 2, 1),
    (0b10, 2, 2),
    (0b110, 3, 3),
    (0b1110, 4, 4),
    (0b11110, 5, 5),
    (0b111110, 6, 6),
    (0b1111110, 7, 7),
    (0b11111110, 8, 8),
    (0b111111110, 9, 9),
    (0b1111111110, 10, 10),
    (0b1111111111, 10, 11),
];

/// The three DC predictors of 7.2.1, `dct_dc_pred[cc]`, one per colour
/// component index of Table 7-1, printed p. 62: blocks 0 to 3 share cc 0,
/// block 4 is cc 1 and block 5 is cc 2 in the 4:2:0 structure the Main
/// profile fixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcPredictors {
    pred: [i32; 3],
}

impl DcPredictors {
    /// Fresh predictors, reset by Table 7-2 for `intra_dc_precision`.
    pub fn new(intra_dc_precision: u32) -> Result<Self, VideoError> {
        let mut predictors = Self { pred: [0; 3] };
        predictors.reset(intra_dc_precision)?;
        Ok(predictors)
    }

    /// Table 7-2, printed p. 62: the predictors reset to 128, 256, 512 and
    /// 1024 for `intra_dc_precision` 0 to 3, all three colour components
    /// alike, so at precision 0 a first chrominance DC can code size 0
    /// within the range 7.2.1 requires. They reset at the start of a
    /// slice, whenever a non-intra macroblock is decoded, and whenever a
    /// macroblock is skipped, which is when macroblock_address_increment is
    /// above 1, 7.2.1.
    pub fn reset(&mut self, intra_dc_precision: u32) -> Result<(), VideoError> {
        let value = match intra_dc_precision {
            0 => 128,
            1 => 256,
            2 => 512,
            3 => 1024,
            _ => {
                return Err(VideoError::Malformed {
                    structure: STRUCTURE,
                    reason: "an intra_dc_precision above 3",
                });
            }
        };
        self.pred = [value; 3];
        Ok(())
    }

    fn pred(&self, cc: usize) -> Result<i32, VideoError> {
        self.pred.get(cc).copied().ok_or(VideoError::Malformed {
            structure: STRUCTURE,
            reason: "a colour component index above 2",
        })
    }

    fn set(&mut self, cc: usize, value: i32) -> Result<(), VideoError> {
        match self.pred.get_mut(cc) {
            Some(slot) => {
                *slot = value;
                Ok(())
            }
            None => Err(VideoError::Malformed {
                structure: STRUCTURE,
                reason: "a colour component index above 2",
            }),
        }
    }
}

/// Decodes the DC coefficient of one intra block, 7.2.1, printed pp. 62 to
/// 63, and returns `QFS[0]`. `cc` is the colour component index of Table 7-1,
/// which selects Table B.12 for cc 0 and Table B.13 for cc 1 and cc 2. The
/// predictor of `cc` is updated to the value returned.
///
/// `intra_dc_precision` bounds the reconstruction: the bitstream requires
/// `QFS[0]` in 0 to 2 ^ (8 + intra_dc_precision) - 1, printed p. 63, and a
/// value outside that range is refused by name.
pub fn decode_intra_dc(
    vlc: &mut Vlc,
    cc: usize,
    predictors: &mut DcPredictors,
    intra_dc_precision: u32,
) -> Result<i32, VideoError> {
    // The 2-bit field of Table 6-13, printed p. 49, carries only 0 to 3.
    let limit = match intra_dc_precision {
        0 => 255,
        1 => 511,
        2 => 1023,
        3 => 2047,
        _ => return Err(vlc.malformed("an intra_dc_precision above 3")),
    };
    let pred = predictors.pred(cc)?;
    let size = if cc == 0 {
        read_row(
            vlc,
            &DCT_DC_SIZE_LUMINANCE,
            "a dct_dc_size_luminance code no table holds",
        )?
    } else {
        read_row(
            vlc,
            &DCT_DC_SIZE_CHROMINANCE,
            "a dct_dc_size_chrominance code no table holds",
        )?
    };
    let dct_diff = if size == 0 {
        0i32
    } else {
        // dct_dc_differential, dct_dc_size bits, 7.2.1. The size comes from
        // a table bounded at 11, so the read is bounded too.
        let differential = vlc.bits(size)?;
        // half_range = 2 ^ (dct_dc_size - 1), for a size of 1 to 11.
        let half_range = 1u32 << (size - 1);
        if differential >= half_range {
            // differential is at most 2^11 - 1, inside i32.
            vlc.bounded(differential, "a dct_dc_differential out of range")?
        } else {
            // (differential + 1) - 2 * half_range, printed p. 63: at least
            // 1 - 2 * half_range, above -2048 for a size of 1 to 11, and at
            // most 0. Both operands are inside i32 for the same bound.
            let differential = vlc.bounded(differential, "a dct_dc_differential out of range")?;
            let half_range = vlc.bounded(half_range, "a dct_dc_differential out of range")?;
            differential + 1 - 2 * half_range
        }
    };
    let qfs0 = pred + dct_diff;
    if qfs0 < 0 || qfs0 > limit {
        return Err(vlc.malformed("a reconstructed DC outside the range 7.2.1 requires"));
    }
    predictors.set(cc, qfs0)?;
    Ok(qfs0)
}

/// One decoded coefficient VLC, 7.2.2, printed p. 63. A decoded VLC is one
/// of three things: End of Block, an escape, or a run and a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coefficient {
    /// End of Block: the remaining coefficients of the block are zero.
    EndOfBlock,
    /// The escape of 7.2.2.3, whose run and signed_level follow as fixed
    /// length fields.
    Escape,
    /// A run of zero coefficients and the signed level that follows them.
    RunLevel { run: u32, level: i32 },
}

/// The End of Block of Table B.14, printed p. 130, its Note 2.
// The decode reads B.14's End of Block bit by bit in read_dct_coefficient,
// because its '1' prefix is shared with the '1 s' and '11 s' codes, so this
// row is named only by the table coverage test.
#[cfg(test)]
const B14_END_OF_BLOCK: (u32, u8) = (0b10, 2);

/// The End of Block of Table B.15, printed p. 134.
const B15_END_OF_BLOCK: (u32, u8) = (0b0110, 4);

/// The escape VLC of 7.2.2.3, printed p. 64: the six bits 0000 01, shared
/// by Table B.14 and Table B.15.
const DCT_ESCAPE: (u32, u8) = (0b000001, 6);

/// The longest code of either DCT coefficient table, 16 bits. A longer run
/// without a match is a code no table holds.
const MAX_DCT_CODE_LEN: u8 = 16;

/// Table B.14, DCT coefficients Table zero, printed pp. 130 to 133, without
/// its End of Block, its escape and the two run 0 level 1 entries of Notes 3
/// and 4, which the decoder reads positionally in [`read_dct_coefficient`].
/// Each row is `(code, length, run, level)` with the code right aligned and
/// the level a magnitude. The sign bit s, 0 for positive and 1 for negative,
/// follows each code in the bitstream, Note 1.
const TABLE_B14: [(u32, u8, u32, i32); 110] = [
    (0b011, 3, 1, 1),
    (0b0100, 4, 0, 2),
    (0b0101, 4, 2, 1),
    (0b00101, 5, 0, 3),
    (0b00111, 5, 3, 1),
    (0b00110, 5, 4, 1),
    (0b000110, 6, 1, 2),
    (0b000111, 6, 5, 1),
    (0b000101, 6, 6, 1),
    (0b000100, 6, 7, 1),
    (0b0000110, 7, 0, 4),
    (0b0000100, 7, 2, 2),
    (0b0000111, 7, 8, 1),
    (0b0000101, 7, 9, 1),
    (0b00100110, 8, 0, 5),
    (0b00100001, 8, 0, 6),
    (0b00100101, 8, 1, 3),
    (0b00100100, 8, 3, 2),
    (0b00100111, 8, 10, 1),
    (0b00100011, 8, 11, 1),
    (0b00100010, 8, 12, 1),
    (0b00100000, 8, 13, 1),
    (0b0000001010, 10, 0, 7),
    (0b0000001100, 10, 1, 4),
    (0b0000001011, 10, 2, 3),
    (0b0000001111, 10, 4, 2),
    (0b0000001001, 10, 5, 2),
    (0b0000001110, 10, 14, 1),
    (0b0000001101, 10, 15, 1),
    (0b0000001000, 10, 16, 1),
    (0b000000011101, 12, 0, 8),
    (0b000000011000, 12, 0, 9),
    (0b000000010011, 12, 0, 10),
    (0b000000010000, 12, 0, 11),
    (0b000000011011, 12, 1, 5),
    (0b000000010100, 12, 2, 4),
    (0b000000011100, 12, 3, 3),
    (0b000000010010, 12, 4, 3),
    (0b000000011110, 12, 6, 2),
    (0b000000010101, 12, 7, 2),
    (0b000000010001, 12, 8, 2),
    (0b000000011111, 12, 17, 1),
    (0b000000011010, 12, 18, 1),
    (0b000000011001, 12, 19, 1),
    (0b000000010111, 12, 20, 1),
    (0b000000010110, 12, 21, 1),
    (0b0000000011010, 13, 0, 12),
    (0b0000000011001, 13, 0, 13),
    (0b0000000011000, 13, 0, 14),
    (0b0000000010111, 13, 0, 15),
    (0b0000000010110, 13, 1, 6),
    (0b0000000010101, 13, 1, 7),
    (0b0000000010100, 13, 2, 5),
    (0b0000000010011, 13, 3, 4),
    (0b0000000010010, 13, 5, 3),
    (0b0000000010001, 13, 9, 2),
    (0b0000000010000, 13, 10, 2),
    (0b0000000011111, 13, 22, 1),
    (0b0000000011110, 13, 23, 1),
    (0b0000000011101, 13, 24, 1),
    (0b0000000011100, 13, 25, 1),
    (0b0000000011011, 13, 26, 1),
    (0b00000000011111, 14, 0, 16),
    (0b00000000011110, 14, 0, 17),
    (0b00000000011101, 14, 0, 18),
    (0b00000000011100, 14, 0, 19),
    (0b00000000011011, 14, 0, 20),
    (0b00000000011010, 14, 0, 21),
    (0b00000000011001, 14, 0, 22),
    (0b00000000011000, 14, 0, 23),
    (0b00000000010111, 14, 0, 24),
    (0b00000000010110, 14, 0, 25),
    (0b00000000010101, 14, 0, 26),
    (0b00000000010100, 14, 0, 27),
    (0b00000000010011, 14, 0, 28),
    (0b00000000010010, 14, 0, 29),
    (0b00000000010001, 14, 0, 30),
    (0b00000000010000, 14, 0, 31),
    (0b000000000011000, 15, 0, 32),
    (0b000000000010111, 15, 0, 33),
    (0b000000000010110, 15, 0, 34),
    (0b000000000010101, 15, 0, 35),
    (0b000000000010100, 15, 0, 36),
    (0b000000000010011, 15, 0, 37),
    (0b000000000010010, 15, 0, 38),
    (0b000000000010001, 15, 0, 39),
    (0b000000000010000, 15, 0, 40),
    (0b000000000011111, 15, 1, 8),
    (0b000000000011110, 15, 1, 9),
    (0b000000000011101, 15, 1, 10),
    (0b000000000011100, 15, 1, 11),
    (0b000000000011011, 15, 1, 12),
    (0b000000000011010, 15, 1, 13),
    (0b000000000011001, 15, 1, 14),
    (0b00000000000010011, 16, 1, 15),
    (0b00000000000010010, 16, 1, 16),
    (0b00000000000010001, 16, 1, 17),
    (0b00000000000010000, 16, 1, 18),
    (0b00000000000010100, 16, 6, 3),
    (0b00000000000011010, 16, 11, 2),
    (0b00000000000011001, 16, 12, 2),
    (0b00000000000011000, 16, 13, 2),
    (0b00000000000010111, 16, 14, 2),
    (0b00000000000010110, 16, 15, 2),
    (0b00000000000010101, 16, 16, 2),
    (0b00000000000011111, 16, 27, 1),
    (0b00000000000011110, 16, 28, 1),
    (0b00000000000011101, 16, 29, 1),
    (0b00000000000011100, 16, 30, 1),
    (0b00000000000011011, 16, 31, 1),
];

/// Table B.15, DCT coefficients Table one, printed pp. 134 to 137, without
/// its End of Block and its escape, which the decoder reads directly. Each
/// row is `(code, length, run, level)` with the code right aligned and the
/// level a magnitude, the sign bit s following in the bitstream, Note 1.
const TABLE_B15: [(u32, u8, u32, i32); 111] = [
    (0b10, 2, 0, 1),
    (0b010, 3, 1, 1),
    (0b110, 3, 0, 2),
    (0b00101, 5, 2, 1),
    (0b0111, 4, 0, 3),
    (0b00111, 5, 3, 1),
    (0b000110, 6, 4, 1),
    (0b00110, 5, 1, 2),
    (0b000111, 6, 5, 1),
    (0b0000110, 7, 6, 1),
    (0b0000100, 7, 7, 1),
    (0b11100, 5, 0, 4),
    (0b0000111, 7, 2, 2),
    (0b0000101, 7, 8, 1),
    (0b1111000, 7, 9, 1),
    (0b11101, 5, 0, 5),
    (0b000101, 6, 0, 6),
    (0b1111001, 7, 1, 3),
    (0b00100110, 8, 3, 2),
    (0b1111010, 7, 10, 1),
    (0b00100001, 8, 11, 1),
    (0b00100101, 8, 12, 1),
    (0b00100100, 8, 13, 1),
    (0b000100, 6, 0, 7),
    (0b00100111, 8, 1, 4),
    (0b11111100, 8, 2, 3),
    (0b11111101, 8, 4, 2),
    (0b000000100, 9, 5, 2),
    (0b000000101, 9, 14, 1),
    (0b000000111, 9, 15, 1),
    (0b0000001101, 10, 16, 1),
    (0b1111011, 7, 0, 8),
    (0b1111100, 7, 0, 9),
    (0b00100011, 8, 0, 10),
    (0b00100010, 8, 0, 11),
    (0b00100000, 8, 1, 5),
    (0b0000001100, 10, 2, 4),
    (0b000000011100, 12, 3, 3),
    (0b000000010010, 12, 4, 3),
    (0b000000011110, 12, 6, 2),
    (0b000000010101, 12, 7, 2),
    (0b000000010001, 12, 8, 2),
    (0b000000011111, 12, 17, 1),
    (0b000000011010, 12, 18, 1),
    (0b000000011001, 12, 19, 1),
    (0b000000010111, 12, 20, 1),
    (0b000000010110, 12, 21, 1),
    (0b11111010, 8, 0, 12),
    (0b11111011, 8, 0, 13),
    (0b11111110, 8, 0, 14),
    (0b11111111, 8, 0, 15),
    (0b0000000010110, 13, 1, 6),
    (0b0000000010101, 13, 1, 7),
    (0b0000000010100, 13, 2, 5),
    (0b0000000010011, 13, 3, 4),
    (0b0000000010010, 13, 5, 3),
    (0b0000000010001, 13, 9, 2),
    (0b0000000010000, 13, 10, 2),
    (0b0000000011111, 13, 22, 1),
    (0b0000000011110, 13, 23, 1),
    (0b0000000011101, 13, 24, 1),
    (0b0000000011100, 13, 25, 1),
    (0b0000000011011, 13, 26, 1),
    (0b00000000011111, 14, 0, 16),
    (0b00000000011110, 14, 0, 17),
    (0b00000000011101, 14, 0, 18),
    (0b00000000011100, 14, 0, 19),
    (0b00000000011011, 14, 0, 20),
    (0b00000000011010, 14, 0, 21),
    (0b00000000011001, 14, 0, 22),
    (0b00000000011000, 14, 0, 23),
    (0b00000000010111, 14, 0, 24),
    (0b00000000010110, 14, 0, 25),
    (0b00000000010101, 14, 0, 26),
    (0b00000000010100, 14, 0, 27),
    (0b00000000010011, 14, 0, 28),
    (0b00000000010010, 14, 0, 29),
    (0b00000000010001, 14, 0, 30),
    (0b00000000010000, 14, 0, 31),
    (0b000000000011000, 15, 0, 32),
    (0b000000000010111, 15, 0, 33),
    (0b000000000010110, 15, 0, 34),
    (0b000000000010101, 15, 0, 35),
    (0b000000000010100, 15, 0, 36),
    (0b000000000010011, 15, 0, 37),
    (0b000000000010010, 15, 0, 38),
    (0b000000000010001, 15, 0, 39),
    (0b000000000010000, 15, 0, 40),
    (0b000000000011111, 15, 1, 8),
    (0b000000000011110, 15, 1, 9),
    (0b000000000011101, 15, 1, 10),
    (0b000000000011100, 15, 1, 11),
    (0b000000000011011, 15, 1, 12),
    (0b000000000011010, 15, 1, 13),
    (0b000000000011001, 15, 1, 14),
    (0b00000000000010011, 16, 1, 15),
    (0b00000000000010010, 16, 1, 16),
    (0b00000000000010001, 16, 1, 17),
    (0b00000000000010000, 16, 1, 18),
    (0b00000000000010100, 16, 6, 3),
    (0b00000000000011010, 16, 11, 2),
    (0b00000000000011001, 16, 12, 2),
    (0b00000000000011000, 16, 13, 2),
    (0b00000000000010111, 16, 14, 2),
    (0b00000000000010110, 16, 15, 2),
    (0b00000000000010101, 16, 16, 2),
    (0b00000000000011111, 16, 27, 1),
    (0b00000000000011110, 16, 28, 1),
    (0b00000000000011101, 16, 29, 1),
    (0b00000000000011100, 16, 30, 1),
    (0b00000000000011011, 16, 31, 1),
];

/// The DCT coefficient table a block reads, Table 7-3, printed p. 63: an
/// intra block takes Table B.15 when `intra_vlc_format` is 1 and Table B.14
/// when it is 0, and a non-intra block always takes Table B.14.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DctTable {
    B14,
    B15,
}

fn select_dct_table(intra: bool, intra_vlc_format: bool) -> DctTable {
    if intra && intra_vlc_format {
        DctTable::B15
    } else {
        DctTable::B14
    }
}

/// Applies the sign bit s to a level magnitude, Note 1 of Tables B.14 and
/// B.15: s of 0 is positive and s of 1 is negative.
fn signed(run: u32, level: i32, s: bool) -> Coefficient {
    Coefficient::RunLevel {
        run,
        level: if s { -level } else { level },
    }
}

/// Decodes one coefficient VLC, 7.2.2, printed p. 63, from `table`.
///
/// `first_of_non_intra` applies 7.2.2.2, printed pp. 63 to 64, at the first
/// coefficient of a non-intra block: Table B.14's code '1 s' is used there
/// for run 0 level 1 and its code '11 s' at every other coefficient, the
/// two rows of Notes 3 and 4 being distinguished by position in the block
/// rather than by prefix. Note 2's rule that End of Block is not the only
/// code of a block holds by the same reading: at the first coefficient of a
/// non-intra block the bits '10' are the code '1 s' with s of 0.
fn read_dct_coefficient(
    vlc: &mut Vlc,
    table: DctTable,
    first_of_non_intra: bool,
) -> Result<Coefficient, VideoError> {
    if table == DctTable::B14 && vlc.flag()? {
        if first_of_non_intra {
            // '1 s', Table B.14 Note 3.
            let s = vlc.flag()?;
            return Ok(signed(0, 1, s));
        }
        if vlc.flag()? {
            // '11 s', Table B.14 Note 4.
            let s = vlc.flag()?;
            return Ok(signed(0, 1, s));
        }
        // '10', the End of Block of Note 2.
        return Ok(Coefficient::EndOfBlock);
    }
    // Table B.15 enters the scan directly. Table B.14's remaining codes all
    // begin with the 0 the branch above read.
    let (mut len, mut code) = if table == DctTable::B14 {
        (1u8, 0b0u32)
    } else {
        (0u8, 0u32)
    };
    loop {
        if len == DCT_ESCAPE.1 && code == DCT_ESCAPE.0 {
            return Ok(Coefficient::Escape);
        }
        if table == DctTable::B15 && len == B15_END_OF_BLOCK.1 && code == B15_END_OF_BLOCK.0 {
            return Ok(Coefficient::EndOfBlock);
        }
        let rows: &[(u32, u8, u32, i32)] = match table {
            DctTable::B14 => &TABLE_B14,
            DctTable::B15 => &TABLE_B15,
        };
        for &(row_code, row_len, run, level) in rows {
            if row_len == len && row_code == code {
                let s = vlc.flag()?;
                return Ok(signed(run, level, s));
            }
        }
        if len >= MAX_DCT_CODE_LEN {
            return Err(vlc.malformed("a DCT coefficient code no table holds"));
        }
        code = code << 1 | u32::from(vlc.flag()?);
        len += 1;
    }
}

/// Figure 7-2, printed p. 65: `scan[0][v][u]`, the zigzag scan, for
/// `alternate_scan` 0, with v the row and u the column. `QF[v][u]` takes
/// `QFS[scan[v][u]]`, 7.3.
pub const ZIGZAG_SCAN: [usize; 64] = [
    0, 1, 5, 6, 14, 15, 27, 28, //
    2, 4, 7, 13, 16, 26, 29, 42, //
    3, 8, 12, 17, 25, 30, 41, 43, //
    9, 11, 18, 24, 31, 40, 44, 53, //
    10, 19, 23, 32, 39, 45, 52, 54, //
    20, 22, 33, 38, 46, 51, 55, 60, //
    21, 34, 37, 47, 50, 56, 59, 61, //
    35, 36, 48, 49, 57, 58, 62, 63,
];

/// Figure 7-3, printed p. 65: `scan[1][v][u]`, the alternate scan, for
/// `alternate_scan` 1, with v the row and u the column.
pub const ALTERNATE_SCAN: [usize; 64] = [
    0, 4, 6, 20, 22, 36, 38, 52, //
    1, 5, 7, 21, 23, 37, 39, 53, //
    2, 8, 19, 24, 34, 40, 50, 54, //
    3, 9, 18, 25, 35, 41, 51, 55, //
    10, 17, 26, 30, 42, 46, 56, 60, //
    11, 16, 27, 31, 43, 47, 57, 61, //
    12, 15, 28, 32, 44, 48, 58, 62, //
    13, 14, 29, 33, 45, 49, 59, 63,
];

/// The inverse scan of 7.3, printed p. 64, selected by `alternate_scan`
/// from the picture coding extension.
pub fn scan_table(alternate_scan: bool) -> &'static [usize; 64] {
    if alternate_scan {
        &ALTERNATE_SCAN
    } else {
        &ZIGZAG_SCAN
    }
}

/// Places one coded coefficient in QFS, the summary pseudocode of 7.2.2.4,
/// printed p. 64: the `run` coefficients after position `n` are zero, which
/// the zero initialisation of the block already gives, and the signed level
/// follows them. A run past coefficient 63 is a stream the syntax cannot
/// produce, so it refuses.
fn place(
    qfs: &mut [i32; 64],
    n: &mut usize,
    run: u32,
    level: i32,
    vlc: &Vlc,
) -> Result<(), VideoError> {
    // run is at most 63, from 6 bits in an escape or a table row, so the
    // conversion cannot fail on any target this crate builds for.
    let run = usize::try_from(run).map_err(|_| vlc.malformed("a run past coefficient 63"))?;
    let end = *n + run;
    if end > 63 {
        return Err(vlc.malformed("a run past coefficient 63"));
    }
    match qfs.get_mut(end) {
        Some(slot) => *slot = level,
        None => return Err(vlc.malformed("a coefficient position past the block")),
    }
    *n = end + 1;
    Ok(())
}

/// Decodes an escape, 7.2.2.3, printed p. 64: after the Escape VLC read by
/// [`read_dct_coefficient`], a 6-bit run and a 12-bit signed_level through
/// the fixed length coding of Table B.16, printed p. 137. The patterns
/// 0000 0000 0000 and 1000 0000 0000 are forbidden and reserved, so both
/// refuse by name.
fn read_escape(vlc: &mut Vlc) -> Result<(u32, i32), VideoError> {
    let run = vlc.bits(6)?;
    let raw = vlc.bits(12)?;
    if raw == 0 {
        return Err(vlc.malformed("an escape signed_level of zero, forbidden by Table B.16"));
    }
    if raw == 0b1000_0000_0000 {
        return Err(
            vlc.malformed("an escape signed_level of 1000 0000 0000, reserved by Table B.16")
        );
    }
    // 12 bits widen into i32 exactly.
    let raw = vlc.bounded(raw, "an escape signed_level out of range")?;
    let level = if raw >= 0b1000_0000_0000 {
        raw - 0b1_0000_0000_0000
    } else {
        raw
    };
    Ok((run, level))
}

/// Decodes one block, 7.2.1 and 7.2.2, printed pp. 62 to 64, and returns
/// the quantised coefficients `QF[v][u]` in raster order, row v then column
/// u, through the inverse scan of 7.3.
///
/// `cc` is the colour component index of Table 7-1, printed p. 62, which
/// selects the DC size table and predictor of 7.2.1. `intra_vlc_format`
/// comes from the picture coding extension and selects the coefficient
/// table of Table 7-3 for intra blocks. `alternate_scan` selects the scan
/// of 7.3. `intra_dc_precision` bounds the DC reconstruction. The caller
/// resets `predictors` at the start of a slice, at every non-intra
/// macroblock and at every skipped macroblock, 7.2.1.
pub fn decode_block(
    vlc: &mut Vlc,
    intra: bool,
    intra_vlc_format: bool,
    cc: usize,
    predictors: &mut DcPredictors,
    intra_dc_precision: u32,
    alternate_scan: bool,
) -> Result<[i32; 64], VideoError> {
    let mut qfs = [0i32; 64];
    if intra {
        // 7.2.1: the DC first, from the predictor of its colour component.
        qfs[0] = decode_intra_dc(vlc, cc, predictors, intra_dc_precision)?;
    }
    let table = select_dct_table(intra, intra_vlc_format);
    let mut n = if intra { 1usize } else { 0usize };
    // 6.2.6 and 7.2.2.4: every block ends with its End of Block, even one
    // whose last coefficient is at position 63, so the loop runs until that
    // code. A coefficient that follows coefficient 63 in place of End of
    // Block is refused by `place`, and an End of Block left unread would
    // misalign every later block of the slice.
    loop {
        // 7.2.2.2: Table B.14's '1 s' code applies only at the first
        // coefficient of a non-intra block.
        let first_of_non_intra = !intra && n == 0;
        let (run, level) = match read_dct_coefficient(vlc, table, first_of_non_intra)? {
            // 7.2.2.4: after End of Block the coefficients to 63 stay zero.
            Coefficient::EndOfBlock => break,
            Coefficient::Escape => read_escape(vlc)?,
            Coefficient::RunLevel { run, level } => (run, level),
        };
        place(&mut qfs, &mut n, run, level, vlc)?;
    }
    apply_scan(&qfs, alternate_scan, vlc)
}

/// 7.3, printed p. 64: QF[v][u] = QFS[scan[alternate_scan][v][u]], both
/// arrays in raster order.
fn apply_scan(qfs: &[i32; 64], alternate_scan: bool, vlc: &Vlc) -> Result<[i32; 64], VideoError> {
    let scan = scan_table(alternate_scan);
    let mut qf = [0i32; 64];
    for (slot, &source) in qf.iter_mut().zip(scan.iter()) {
        match qfs.get(source) {
            Some(&value) => *slot = value,
            None => return Err(vlc.malformed("a scan position past the block")),
        }
    }
    Ok(qf)
}

/// The macroblock_address_increment result of Table B.1, printed p. 121.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroblockAddress {
    /// macroblock_address_increment, 6.3.17, printed pp. 56 to 58.
    Increment(u32),
    /// macroblock_escape, 6.3.17: each occurrence adds 33 to the
    /// macroblock_address_increment that follows, which the macroblock layer
    /// sums. The NOTE under Table B.1 says the macroblock_stuffing entry
    /// of ISO/IEC 11172-2 is not available in this Specification, so the
    /// stuffing bits are a code no table holds and refuse by name.
    Escape,
}

/// Table B.1, macroblock_address_increment, printed p. 121, in the printed
/// row order, with the macroblock_escape of 6.3.17 as the last row.
const MACROBLOCK_ADDRESS_INCREMENT: [(u32, u8, MacroblockAddress); 34] = [
    (0b1, 1, MacroblockAddress::Increment(1)),
    (0b011, 3, MacroblockAddress::Increment(2)),
    (0b010, 3, MacroblockAddress::Increment(3)),
    (0b0011, 4, MacroblockAddress::Increment(4)),
    (0b0010, 4, MacroblockAddress::Increment(5)),
    (0b00011, 5, MacroblockAddress::Increment(6)),
    (0b00010, 5, MacroblockAddress::Increment(7)),
    (0b0000111, 7, MacroblockAddress::Increment(8)),
    (0b0000110, 7, MacroblockAddress::Increment(9)),
    (0b00001011, 8, MacroblockAddress::Increment(10)),
    (0b00001010, 8, MacroblockAddress::Increment(11)),
    (0b00001001, 8, MacroblockAddress::Increment(12)),
    (0b00001000, 8, MacroblockAddress::Increment(13)),
    (0b00000111, 8, MacroblockAddress::Increment(14)),
    (0b00000110, 8, MacroblockAddress::Increment(15)),
    (0b0000010111, 10, MacroblockAddress::Increment(16)),
    (0b0000010110, 10, MacroblockAddress::Increment(17)),
    (0b0000010101, 10, MacroblockAddress::Increment(18)),
    (0b0000010100, 10, MacroblockAddress::Increment(19)),
    (0b0000010011, 10, MacroblockAddress::Increment(20)),
    (0b0000010010, 10, MacroblockAddress::Increment(21)),
    (0b00000100011, 11, MacroblockAddress::Increment(22)),
    (0b00000100010, 11, MacroblockAddress::Increment(23)),
    (0b00000100001, 11, MacroblockAddress::Increment(24)),
    (0b00000100000, 11, MacroblockAddress::Increment(25)),
    (0b00000011111, 11, MacroblockAddress::Increment(26)),
    (0b00000011110, 11, MacroblockAddress::Increment(27)),
    (0b00000011101, 11, MacroblockAddress::Increment(28)),
    (0b00000011100, 11, MacroblockAddress::Increment(29)),
    (0b00000011011, 11, MacroblockAddress::Increment(30)),
    (0b00000011010, 11, MacroblockAddress::Increment(31)),
    (0b00000011001, 11, MacroblockAddress::Increment(32)),
    (0b00000011000, 11, MacroblockAddress::Increment(33)),
    (0b00000001000, 11, MacroblockAddress::Escape),
];

/// Decodes macroblock_address_increment, Table B.1, printed p. 121. The
/// caller repeats on [`MacroblockAddress::Escape`] and resets the DC
/// predictors when the increment is above 1, because that is a skipped
/// macroblock, 7.2.1.
pub fn decode_macroblock_address_increment(vlc: &mut Vlc) -> Result<MacroblockAddress, VideoError> {
    read_row(
        vlc,
        &MACROBLOCK_ADDRESS_INCREMENT,
        "a macroblock_address_increment code no table holds",
    )
}

/// The picture_coding_type of 6.3.9, printed p. 47, narrowed to the three
/// types the Main profile codes macroblocks for. The field values 001, 010
/// and 011 are these three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureCodingType {
    /// 001, an intra-coded picture, Table B.2.
    Intra,
    /// 010, a predictive-coded picture, Table B.3.
    Predictive,
    /// 011, a bidirectionally predictive-coded picture, Table B.4.
    Bidirectional,
}

/// The macroblock_type flags of Tables B.2 to B.4, printed pp. 122 to 123.
/// Every row of the three tables carries
/// spatial_temporal_weight_code_flag 0 and spatial_temporal_weight_class 0,
/// which are scalable-profile values this decoder refuses when the
/// extension is parsed, so they are not decoded here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroblockType {
    /// macroblock_quant, 6.3.17, printed pp. 56 to 58.
    pub quant: bool,
    /// macroblock_motion_forward.
    pub motion_forward: bool,
    /// macroblock_motion_backward.
    pub motion_backward: bool,
    /// macroblock_pattern.
    pub pattern: bool,
    /// macroblock_intra.
    pub intra: bool,
}

const fn macroblock_type(
    quant: bool,
    motion_forward: bool,
    motion_backward: bool,
    pattern: bool,
    intra: bool,
) -> MacroblockType {
    MacroblockType {
        quant,
        motion_forward,
        motion_backward,
        pattern,
        intra,
    }
}

/// Table B.2, macroblock_type in an I picture, printed p. 122.
const MACROBLOCK_TYPE_I: [(u32, u8, MacroblockType); 2] = [
    (0b1, 1, macroblock_type(false, false, false, false, true)),
    (0b01, 2, macroblock_type(true, false, false, false, true)),
];

/// Table B.3, macroblock_type in a P picture, printed p. 122.
const MACROBLOCK_TYPE_P: [(u32, u8, MacroblockType); 7] = [
    (0b1, 1, macroblock_type(false, true, false, true, false)),
    (0b01, 2, macroblock_type(false, false, false, true, false)),
    (0b001, 3, macroblock_type(false, true, false, false, false)),
    (
        0b00011,
        5,
        macroblock_type(false, false, false, false, true),
    ),
    (0b00010, 5, macroblock_type(true, true, false, true, false)),
    (0b00001, 5, macroblock_type(true, false, false, true, false)),
    (
        0b000001,
        6,
        macroblock_type(true, false, false, false, true),
    ),
];

/// Table B.4, macroblock_type in a B picture, printed p. 123.
const MACROBLOCK_TYPE_B: [(u32, u8, MacroblockType); 11] = [
    (0b10, 2, macroblock_type(false, true, true, false, false)),
    (0b11, 2, macroblock_type(false, true, true, true, false)),
    (0b010, 3, macroblock_type(false, false, true, false, false)),
    (0b011, 3, macroblock_type(false, false, true, true, false)),
    (0b0010, 4, macroblock_type(false, true, false, false, false)),
    (0b0011, 4, macroblock_type(false, true, false, true, false)),
    (
        0b00011,
        5,
        macroblock_type(false, false, false, false, true),
    ),
    (0b00010, 5, macroblock_type(true, true, true, true, false)),
    (0b000011, 6, macroblock_type(true, true, false, true, false)),
    (0b000010, 6, macroblock_type(true, false, true, true, false)),
    (
        0b000001,
        6,
        macroblock_type(true, false, false, false, true),
    ),
];

/// Decodes macroblock_type, Tables B.2 to B.4, printed pp. 122 to 123,
/// selected by the picture coding type.
pub fn decode_macroblock_type(
    vlc: &mut Vlc,
    picture_coding_type: PictureCodingType,
) -> Result<MacroblockType, VideoError> {
    let table: &[(u32, u8, MacroblockType)] = match picture_coding_type {
        PictureCodingType::Intra => &MACROBLOCK_TYPE_I,
        PictureCodingType::Predictive => &MACROBLOCK_TYPE_P,
        PictureCodingType::Bidirectional => &MACROBLOCK_TYPE_B,
    };
    read_row(
        vlc,
        table,
        "a macroblock_type code no table holds for this picture coding type",
    )
}

/// Table B.9, coded_block_pattern, printed p. 127, in the printed row
/// order. The cbp 0 row carries the table's NOTE: it shall not be used with
/// the 4:2:0 chrominance structure, which the macroblock layer refuses
/// where the chroma format is known.
const CODED_BLOCK_PATTERN: [(u32, u8, u32); 64] = [
    (0b111, 3, 60),
    (0b00011100, 8, 35),
    (0b1101, 4, 4),
    (0b00011011, 8, 13),
    (0b1100, 4, 8),
    (0b00011010, 8, 49),
    (0b1011, 4, 16),
    (0b00011001, 8, 21),
    (0b1010, 4, 32),
    (0b00011000, 8, 41),
    (0b10011, 5, 12),
    (0b00010111, 8, 14),
    (0b10010, 5, 48),
    (0b00010110, 8, 50),
    (0b10001, 5, 20),
    (0b00010101, 8, 22),
    (0b10000, 5, 40),
    (0b00010100, 8, 42),
    (0b01111, 5, 28),
    (0b00010011, 8, 15),
    (0b01110, 5, 44),
    (0b00010010, 8, 51),
    (0b01101, 5, 52),
    (0b00010001, 8, 23),
    (0b01100, 5, 56),
    (0b00010000, 8, 43),
    (0b01011, 5, 1),
    (0b00001111, 8, 25),
    (0b01010, 5, 61),
    (0b00001110, 8, 37),
    (0b01001, 5, 2),
    (0b00001101, 8, 26),
    (0b01000, 5, 62),
    (0b00001100, 8, 38),
    (0b001111, 6, 24),
    (0b00001011, 8, 29),
    (0b001110, 6, 36),
    (0b00001010, 8, 45),
    (0b001101, 6, 3),
    (0b00001001, 8, 53),
    (0b001100, 6, 63),
    (0b00001000, 8, 57),
    (0b0010111, 7, 5),
    (0b00000111, 8, 30),
    (0b0010110, 7, 9),
    (0b00000110, 8, 46),
    (0b0010101, 7, 17),
    (0b00000101, 8, 54),
    (0b0010100, 7, 33),
    (0b00000100, 8, 58),
    (0b0010011, 7, 6),
    (0b000000111, 9, 31),
    (0b0010010, 7, 10),
    (0b000000110, 9, 47),
    (0b0010001, 7, 18),
    (0b000000101, 9, 55),
    (0b0010000, 7, 34),
    (0b000000100, 9, 59),
    (0b00011111, 8, 7),
    (0b000000011, 9, 27),
    (0b00011110, 8, 11),
    (0b000000010, 9, 39),
    (0b00011101, 8, 19),
    (0b000000001, 9, 0),
];

/// Decodes coded_block_pattern, Table B.9, printed p. 127. The returned
/// value is cbp. By 6.3.17.4, printed p. 59, whose pattern_code derivation
/// `docs/lld/codecs.md` transcribes in its 6.3.17 bullets, block i of 0 to
/// 5 is coded when `cbp & (1 << (5 - i))` is set, so block 0 is the most
/// significant of the six bits. The same clause extends the pattern for
/// 4:2:2 and 4:4:4 through coded_block_pattern_1 and coded_block_pattern_2,
/// which this function does not read. Table B.9's shortest code '111' is
/// cbp 60, the four luminance blocks. The cbp 0 row shall not be used with
/// the 4:2:0 chrominance structure, the table's NOTE, so the macroblock
/// layer refuses it there.
pub fn decode_coded_block_pattern(vlc: &mut Vlc) -> Result<u32, VideoError> {
    read_row(
        vlc,
        &CODED_BLOCK_PATTERN,
        "a coded_block_pattern code no table holds",
    )
}

/// Table B.10, motion_code, printed p. 128, in the printed row order, the
/// value being motion_code[r][s][t]. The codes of a magnitude and its
/// negation differ only in their last bit, 1 for negative.
const MOTION_CODE: [(u32, u8, i32); 33] = [
    (0b00000011001, 11, -16),
    (0b00000011011, 11, -15),
    (0b00000011101, 11, -14),
    (0b00000011111, 11, -13),
    (0b00000100001, 11, -12),
    (0b00000100011, 11, -11),
    (0b0000010011, 10, -10),
    (0b0000010101, 10, -9),
    (0b0000010111, 10, -8),
    (0b00000111, 8, -7),
    (0b00001001, 8, -6),
    (0b00001011, 8, -5),
    (0b0000111, 7, -4),
    (0b00011, 5, -3),
    (0b0011, 4, -2),
    (0b011, 3, -1),
    (0b1, 1, 0),
    (0b010, 3, 1),
    (0b0010, 4, 2),
    (0b00010, 5, 3),
    (0b0000110, 7, 4),
    (0b00001010, 8, 5),
    (0b00001000, 8, 6),
    (0b00000110, 8, 7),
    (0b0000010110, 10, 8),
    (0b0000010100, 10, 9),
    (0b0000010010, 10, 10),
    (0b00000100010, 11, 11),
    (0b00000100000, 11, 12),
    (0b00000011110, 11, 13),
    (0b00000011100, 11, 14),
    (0b00000011010, 11, 15),
    (0b00000011000, 11, 16),
];

/// Decodes motion_code, Table B.10, printed p. 128. The residual
/// `motion_residual` bits of 6.3.17.3, printed p. 58, follow in the
/// bitstream when motion_code is not 0, which the motion compensation slice
/// reads.
pub fn decode_motion_code(vlc: &mut Vlc) -> Result<i32, VideoError> {
    read_row(vlc, &MOTION_CODE, "a motion_code code no table holds")
}

/// Table B.11, dmvector[t], printed p. 129, in the printed row order.
const DMVECTOR: [(u32, u8, i32); 3] = [(0b11, 2, -1), (0b0, 1, 0), (0b10, 2, 1)];

/// Decodes `dmvector[t]`, Table B.11, printed p. 129, for dual prime
/// prediction.
pub fn decode_dmvector(vlc: &mut Vlc) -> Result<i32, VideoError> {
    read_row(vlc, &DMVECTOR, "a dmvector code no table holds")
}

#[cfg(test)]
mod tests {
    use super::{
        ALTERNATE_SCAN, B14_END_OF_BLOCK, B15_END_OF_BLOCK, CODED_BLOCK_PATTERN,
        DCT_DC_SIZE_CHROMINANCE, DCT_DC_SIZE_LUMINANCE, DCT_ESCAPE, DMVECTOR,
        MACROBLOCK_ADDRESS_INCREMENT, MACROBLOCK_TYPE_B, MACROBLOCK_TYPE_I, MACROBLOCK_TYPE_P,
        MOTION_CODE, TABLE_B14, TABLE_B15, ZIGZAG_SCAN,
    };
    use crate::video::VideoError;

    /// A table is prefix free: no code is a prefix of a longer one, so the
    /// bit by bit read of [`read_row`] and [`read_dct_coefficient`] reaches
    /// exactly one row whatever the bits after it are.
    fn assert_prefix_free(codes: &[(u32, u8)]) {
        for &(code, len) in codes {
            // usize::from is exact widening: a code length is at most 16.
            let width = usize::from(len);
            for &(other, other_len) in codes {
                let other_width = usize::from(other_len);
                assert!(
                    !(len < other_len && code == other >> (other_len - len)),
                    "code {code:0width$b} of {len} bits prefixes code \
                     {other:0other_width$b} of {other_len} bits"
                );
            }
        }
    }

    /// No two rows share one code of one length.
    fn assert_no_duplicates(codes: &[(u32, u8)]) {
        for (index, &(code, len)) in codes.iter().enumerate() {
            let width = usize::from(len);
            for &(other, other_len) in codes.iter().take(index) {
                assert!(
                    !(code == other && len == other_len),
                    "code {code:0width$b} appears twice"
                );
            }
        }
    }

    #[test]
    fn every_table_is_prefix_free_and_duplicate_free() {
        let mut small: Vec<Vec<(u32, u8)>> = vec![
            DCT_DC_SIZE_LUMINANCE
                .iter()
                .map(|&(c, l, _)| (c, l))
                .collect(),
            DCT_DC_SIZE_CHROMINANCE
                .iter()
                .map(|&(c, l, _)| (c, l))
                .collect(),
            MACROBLOCK_ADDRESS_INCREMENT
                .iter()
                .map(|&(c, l, _)| (c, l))
                .collect(),
            MACROBLOCK_TYPE_I.iter().map(|&(c, l, _)| (c, l)).collect(),
            MACROBLOCK_TYPE_P.iter().map(|&(c, l, _)| (c, l)).collect(),
            MACROBLOCK_TYPE_B.iter().map(|&(c, l, _)| (c, l)).collect(),
            CODED_BLOCK_PATTERN
                .iter()
                .map(|&(c, l, _)| (c, l))
                .collect(),
            MOTION_CODE.iter().map(|&(c, l, _)| (c, l)).collect(),
            DMVECTOR.iter().map(|&(c, l, _)| (c, l)).collect(),
        ];
        // The DCT coefficient tables without their positional '1 s' and
        // '11 s' rows of Table B.14, which are prefix related by design and
        // read by position in the block, 7.2.2.2.
        let mut b14: Vec<(u32, u8)> = TABLE_B14.iter().map(|&(c, l, _, _)| (c, l)).collect();
        b14.push(B14_END_OF_BLOCK);
        b14.push(DCT_ESCAPE);
        small.push(b14);
        let mut b15: Vec<(u32, u8)> = TABLE_B15.iter().map(|&(c, l, _, _)| (c, l)).collect();
        b15.push(B15_END_OF_BLOCK);
        b15.push(DCT_ESCAPE);
        small.push(b15);
        for codes in &small {
            assert_prefix_free(codes);
            assert_no_duplicates(codes);
        }
    }

    /// Table B.9 holds exactly one row for every cbp of 0 to 63.
    #[test]
    fn coded_block_pattern_covers_0_to_63() {
        let mut values: Vec<u32> = CODED_BLOCK_PATTERN.iter().map(|&(_, _, v)| v).collect();
        values.sort_unstable();
        assert_eq!(values, (0..64).collect::<Vec<u32>>());
    }

    /// Tables B.12 and B.13 hold exactly one row for every size of 0 to 11.
    #[test]
    fn dct_dc_size_tables_cover_0_to_11() {
        for table in [&DCT_DC_SIZE_LUMINANCE, &DCT_DC_SIZE_CHROMINANCE] {
            let mut values: Vec<u8> = table.iter().map(|&(_, _, v)| v).collect();
            values.sort_unstable();
            assert_eq!(values, (0..12).collect::<Vec<u8>>());
        }
    }

    /// Table B.10 holds exactly one row for every motion_code of -16 to 16.
    #[test]
    fn motion_code_covers_minus_16_to_16() {
        let mut values: Vec<i32> = MOTION_CODE.iter().map(|&(_, _, v)| v).collect();
        values.sort_unstable();
        assert_eq!(values, (-16..=16).collect::<Vec<i32>>());
    }

    /// Table B.1 holds exactly one row for every increment of 1 to 33 and
    /// one macroblock_escape.
    #[test]
    fn macroblock_address_covers_1_to_33_and_the_escape() {
        let mut values: Vec<u32> = MACROBLOCK_ADDRESS_INCREMENT
            .iter()
            .filter_map(|&(_, _, value)| match value {
                super::MacroblockAddress::Increment(increment) => Some(increment),
                super::MacroblockAddress::Escape => None,
            })
            .collect();
        values.sort_unstable();
        assert_eq!(values, (1..=33).collect::<Vec<u32>>());
        assert_eq!(
            MACROBLOCK_ADDRESS_INCREMENT
                .iter()
                .filter(|&(_, _, value)| matches!(value, super::MacroblockAddress::Escape))
                .count(),
            1
        );
    }

    /// Both figures of 7.3 are permutations of 0 to 63, so the scan maps
    /// every coefficient exactly once.
    #[test]
    fn the_scans_are_permutations_of_0_to_63() {
        for scan in [ZIGZAG_SCAN, ALTERNATE_SCAN] {
            let mut values = scan.to_vec();
            values.sort_unstable();
            assert_eq!(values, (0..64).collect::<Vec<usize>>());
        }
        assert_eq!(super::scan_table(false), &ZIGZAG_SCAN);
        assert_eq!(super::scan_table(true), &ALTERNATE_SCAN);
    }

    /// The reader takes big endian bits across byte boundaries.
    #[test]
    fn the_reader_reads_big_endian_bits() -> Result<(), VideoError> {
        let mut vlc = super::Vlc::new(&[0b1011_0001, 0b0111_1111]);
        assert!(vlc.flag()?);
        assert_eq!(vlc.bits(3)?, 0b011);
        assert_eq!(vlc.bits(8)?, 0b0001_0111);
        for _ in 0..4 {
            assert!(vlc.flag()?);
        }
        assert!(matches!(vlc.flag(), Err(VideoError::Truncated { .. })));
        Ok(())
    }

    /// A start code prefix where data was expected refuses by name, and a
    /// stream ending inside a field truncates.
    #[test]
    fn the_reader_refuses_a_start_code_and_truncation() {
        let mut start_code = super::Vlc::new(&[0x00, 0x00, 0x01]);
        assert!(
            matches!(
                start_code.flag(),
                Err(VideoError::Malformed { reason, .. })
                    if reason == "a start code prefix where VLC data was expected"
            ),
            "a start code prefix inside VLC data is refused by name"
        );
        let mut short = super::Vlc::new(&[0b1000_0000]);
        assert_eq!(
            short.bits(9),
            Err(VideoError::Truncated {
                structure: "MPEG-2 video"
            })
        );
    }
}
