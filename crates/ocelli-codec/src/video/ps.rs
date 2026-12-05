//! The MPEG-2 program stream, Rec. ITU-T H.222.0 (08/2023) clause 2.5, one
//! container PS3.5 8.2.5 allows for MPEG-2.
//!
//! A program stream is a sequence of packs. Each pack opens with a pack
//! header, Table 2-39, carrying the system clock reference and the mux rate,
//! and may carry one system header, Table 2-40. Its packs hold PES packets of
//! the program's streams, of which this build reads the first video stream.
//! The payloads are reassembled into the elementary stream, which the codec's
//! own splitter cuts into access units. The PES header stamps only the first
//! access unit commencing in each packet, 2.4.3.7, and this table does not
//! interpolate one, so a program stream carries no presentation times, as the
//! groundwork records in `docs/lld/codecs.md`'s F-242 section.

use super::{
    SampleTable, VideoCodec, VideoContainer, VideoError,
    bits::{Bits, be_u8, be_u16, to_usize},
    pes,
};

const STRUCTURE: &str = "program stream";

fn truncated() -> VideoError {
    VideoError::Truncated {
        structure: STRUCTURE,
    }
}

fn malformed(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: STRUCTURE,
        reason,
    }
}

/// Table 2-22, the padding stream, whose payload is discarded.
const PADDING_STREAM: u8 = 0xBE;

/// Demuxes a program stream into the sample table.
pub(crate) fn demux(data: &[u8], codec: VideoCodec) -> Result<SampleTable, VideoError> {
    let (es, has_audio) = walk(data)?;
    pes::build(codec, es, has_audio, VideoContainer::ProgramStream)
}

/// Walks the packs of a program stream, reassembling the video PES payloads
/// of every pack and reporting whether any audio stream rode beside them.
fn walk(data: &[u8]) -> Result<(Vec<u8>, bool), VideoError> {
    let mut es = Vec::new();
    let mut has_audio = false;
    let mut position = 0usize;
    while position < data.len() {
        let rest = data.get(position..).unwrap_or_default();
        // PS3.5 A.4 requires even-length items and lets the last fragment
        // be padded, but it does not give the pad value for an MPEG-2
        // stream. This decoder's reading: the stream of an odd-length video
        // carries exactly one trailing zero byte after its last complete
        // packet, so a one byte remainder of zero is dropped. Any other
        // remainder is a truncated packet.
        if rest.len() == 1 && rest.first() == Some(&0) {
            break;
        }
        if rest.len() < 4 {
            return Err(truncated());
        }
        if rest.get(..3) != Some(&[0, 0, 1][..]) {
            return Err(malformed("a byte outside any packet"));
        }
        match be_u8(rest, 3, STRUCTURE)? {
            // 2.5.3.3 and 2.5.3.4, Table 2-39: the pack header is 14 bytes
            // after any stuffing, whose count it carries.
            code::PACK_START => {
                position += pack_header(rest)?;
            }
            // 2.5.3.5 and 2.5.3.6, Table 2-40: a bounded header this build
            // reads no fields of yet, skipped whole.
            code::SYSTEM_HEADER_START => {
                if rest.len() < 6 {
                    return Err(truncated());
                }
                let length = usize::from(be_u16(rest, 4, STRUCTURE)?);
                position += 6 + length;
                if position > data.len() {
                    return Err(truncated());
                }
            }
            // 2.5.3.2: the program stream end code terminates the stream.
            code::PROGRAM_END => break,
            id if id >= pes::FIRST_PACKET_STREAM_ID => {
                let (packet, consumed) = pes::parse(rest, false)?;
                match packet.stream_id {
                    pes::VIDEO_FIRST..=pes::VIDEO_LAST => es.extend_from_slice(packet.payload),
                    PADDING_STREAM => {}
                    pes::AUDIO_FIRST..=pes::AUDIO_LAST => has_audio = true,
                    // Table 2-22's other streams are not the video stream,
                    // so they are skipped like the transport stream skips
                    // the packets of every other PID.
                    _ => {}
                }
                position += consumed;
            }
            // A video or systems start code outside a PES packet, such as a
            // sequence header placed at the pack layer, is a malformed
            // stream rather than a packet to skip. This is the wrong
            // implementation AC6 names as reading a pack header as a PES.
            _ => {
                return Err(malformed(
                    "a start code that opens no packet of a program stream",
                ));
            }
        }
    }
    Ok((es, has_audio))
}

/// Table 2-39's pack header fields and the byte count it occupies,
/// 2.5.3.4. The SCR parts and their marker bits are checked, because a
/// pack header read with shifted field boundaries is exactly the misframing
/// AC6 rejects.
fn pack_header(data: &[u8]) -> Result<usize, VideoError> {
    // 4 bytes of start code, then 10 bytes of fixed fields.
    if data.len() < 14 {
        return Err(truncated());
    }
    let mut bits = Bits::plain(
        data.get(4..).unwrap_or_default(),
        "program stream pack header",
    );
    // The 80 fixed bits: '01' 2, SCR base 3 + marker, 15 + marker, 15 +
    // marker, SCR extension 9 + marker, program_mux_rate 22 + marker,
    // marker, reserved 5, pack_stuffing_length 3.
    if bits.bits(2)? != 0b01 {
        return Err(malformed("a pack header without its '01' check bits"));
    }
    let _scr_base_top = bits.bits(3)?;
    if !bits.flag()? {
        return Err(malformed("a pack header SCR without its marker bits"));
    }
    let _scr_base_middle = bits.bits(15)?;
    if !bits.flag()? {
        return Err(malformed("a pack header SCR without its marker bits"));
    }
    let _scr_base_low = bits.bits(15)?;
    if !bits.flag()? {
        return Err(malformed("a pack header SCR without its marker bits"));
    }
    let _scr_extension = bits.bits(9)?;
    if !bits.flag()? {
        return Err(malformed("a pack header SCR without its marker bits"));
    }
    let mux_rate = bits.bits(22)?;
    if !bits.flag()? || !bits.flag()? {
        return Err(malformed("a pack header without its rate marker bits"));
    }
    let _reserved = bits.bits(5)?;
    let stuffing = to_usize(bits.bits(3)?, "program stream pack header")?;
    if mux_rate == 0 {
        return Err(malformed("a program_mux_rate of 0, which is forbidden"));
    }
    let total = 14 + stuffing;
    // The stuffing bytes are '1111 1111', 2.5.3.4, and there are never more
    // than 7 of them.
    for index in 14..total {
        if data.get(index).copied() != Some(0xFF) {
            return Err(malformed("a pack stuffing byte that is not 0xFF"));
        }
    }
    Ok(total)
}

/// The start codes this layer reads, Rec. ITU-T H.222.0 (08/2023) 2.5.3.
mod code {
    pub(super) const PROGRAM_END: u8 = 0xB9;
    pub(super) const PACK_START: u8 = 0xBA;
    pub(super) const SYSTEM_HEADER_START: u8 = 0xBB;
}

#[cfg(test)]
mod tests {
    use super::pack_header;

    /// The groundwork's hand-encoded pack header,
    /// `00 00 01 BA 44 00 16 FC 84 01 00 3A 9B F8`: SCR base 90000, SCR
    /// extension 0, mux rate 3750, no stuffing. Its bytes parse at the
    /// clause's field boundaries and refuse when any bit of the fixed
    /// framing moves.
    #[test]
    fn the_groundwork_pack_header_parses_at_its_field_boundaries() -> Result<(), super::VideoError>
    {
        let bytes = [
            0, 0, 1, 0xBA, 0x44, 0x00, 0x16, 0xFC, 0x84, 0x01, 0x00, 0x3A, 0x9B, 0xF8,
        ];
        assert_eq!(pack_header(&bytes)?, 14);
        Ok(())
    }

    /// Shifting one bit of the fixed framing, here by flipping the '01'
    /// check bits to '10', refuses the header by name. Byte 4 is 0x44, whose
    /// top two bits are the '01', so XOR 0xC0 gives 0x84 and the bits '10'.
    #[test]
    fn a_pack_header_with_shifted_fields_refuses() -> Result<(), &'static str> {
        let mut bytes = [
            0, 0, 1, 0xBA, 0x44, 0x00, 0x16, 0xFC, 0x84, 0x01, 0x00, 0x3A, 0x9B, 0xF8,
        ];
        bytes[4] ^= 0xC0;
        assert_eq!(bytes[4] >> 6, 0b10, "the check bits are now '10'");
        let error = pack_header(&bytes)
            .err()
            .ok_or("check bits '10' accepted")?;
        assert!(error.to_string().contains("'01' check bits"), "{error}");
        Ok(())
    }

    /// A stuffing count of one adds one 0xFF byte after the fixed fields.
    /// The groundwork's header with pack_stuffing_length 1, which is the
    /// last three bits of the fixed part, and one stuffing byte appended.
    #[test]
    fn a_pack_header_with_stuffing_consumes_its_stuffing_bytes() -> Result<(), super::VideoError> {
        let bytes = [
            0, 0, 1, 0xBA, 0x44, 0x00, 0x16, 0xFC, 0x84, 0x01, 0x00, 0x3A, 0x9B, 0xF9, 0xFF,
        ];
        assert_eq!(pack_header(&bytes)?, 15);
        Ok(())
    }
}
