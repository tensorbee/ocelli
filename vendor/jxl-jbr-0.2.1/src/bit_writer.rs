use std::io::Write;

use crate::{Error, Result};

const OUTPUT_CHUNK: usize = 4096;

pub struct BitWriter<'writer> {
    writer: &'writer mut dyn Write,
    output: [u8; OUTPUT_CHUNK],
    used: usize,
    buf: u64,
    valid_buf_bits: usize,
}

impl<'writer> BitWriter<'writer> {
    pub fn new(writer: &'writer mut dyn Write) -> Self {
        Self {
            writer,
            output: [0; OUTPUT_CHUNK],
            used: 0,
            buf: 0,
            valid_buf_bits: 0,
        }
    }

    fn flush_buf(&mut self, next_buf: u64) -> Result<()> {
        let out = self.buf;
        self.valid_buf_bits -= 64;
        self.buf = next_buf;
        self.emit_word(out, 8)
    }

    fn emit_word(&mut self, word: u64, length: usize) -> Result<()> {
        let bytes = word.to_be_bytes();
        let bytes = &bytes[..length];
        // At most one stuffing byte is added for each source byte.
        if self.output.len() - self.used < bytes.len() * 2 {
            self.flush_output()?;
        }
        if !has_ff_byte(word) {
            let end = self.used + bytes.len();
            self.output[self.used..end].copy_from_slice(bytes);
            self.used = end;
        } else {
            for &byte in bytes {
                self.output[self.used] = byte;
                self.used += 1;
                if byte == 0xff {
                    self.output[self.used] = 0;
                    self.used += 1;
                }
            }
        }
        Ok(())
    }

    fn flush_output(&mut self) -> Result<()> {
        self.writer
            .write_all(&self.output[..self.used])
            .map_err(Error::ReconstructionWrite)?;
        self.used = 0;
        Ok(())
    }

    pub fn write_huffman(&mut self, bits: u64, len: u8) -> Result<()> {
        let shifted = bits >> self.valid_buf_bits;
        self.buf |= shifted;
        self.valid_buf_bits += len as usize;

        if let Some(extra) = self.valid_buf_bits.checked_sub(64) {
            self.flush_buf(bits << (len as usize - extra))?;
        }
        Ok(())
    }

    pub fn write_raw(&mut self, bits: u64, len: u8) -> Result<()> {
        if len == 0 {
            return Ok(());
        }
        self.write_huffman(bits << (64 - len), len)
    }

    pub fn padding_bits(&self) -> usize {
        (8 - self.valid_buf_bits % 8) % 8
    }

    pub fn finish_segment(&mut self) -> Result<()> {
        let valid_bytes = self.valid_buf_bits.div_ceil(8);
        if valid_bytes != 0 {
            self.emit_word(self.buf, valid_bytes)?;
        }
        self.buf = 0;
        self.valid_buf_bits = 0;
        self.flush_output()
    }

    pub fn write_restart_marker(&mut self, marker: u8) -> Result<()> {
        self.writer
            .write_all(&[0xff, marker])
            .map_err(Error::ReconstructionWrite)
    }
}

fn has_ff_byte(val: u64) -> bool {
    ((!val).wrapping_sub(0x_01010101_01010101u64) & val & 0x_80808080_80808080u64) != 0
}
