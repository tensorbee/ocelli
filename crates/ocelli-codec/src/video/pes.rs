//! The PES packet layer, Rec. ITU-T H.222.0 (08/2023) 2.4.3.6 and 2.4.3.7,
//! and the bare PES stream, one container PS3.5 8.2.5 allows for MPEG-2.
//!
//! A bare PES stream is a concatenation of PES packets of one video stream.
//! The packets are parsed and their payloads reassembled into the elementary
//! stream, which the codec's own splitter then cuts into access units. The
//! PES header stamps only the first access unit commencing in each packet,
//! 2.4.3.7, and this table does not interpolate one, so a bare PES carries no
//! presentation times: each sample's pts is its presentation position, as the
//! groundwork records in `docs/lld/codecs.md`'s F-242 section.

use super::{
    CodecConfig, SampleFormat, SampleTable, VideoCodec, VideoContainer, VideoError,
    bits::{be_u8, be_u16},
    h264, h265, mpeg2,
    table::{Decoded, presentation_order},
};

/// Table 2-22 stream_id values whose PES packets carry no optional header:
/// program_stream_map, private_stream_2, ECM, EMM,
/// program_stream_directory, DSMCC_stream and H.222.1 type E. The padding
/// stream, 0xBE, is handled beside them because its payload is stuffing.
pub(crate) const NO_HEADER_STREAMS: [u8; 8] = [0xBC, 0xBE, 0xBF, 0xF0, 0xF1, 0xFF, 0xF2, 0xF8];

/// Table 2-22, the padding stream, whose payload is discarded.
pub(crate) const PADDING_STREAM: u8 = 0xBE;

/// Table 2-22, video stream numbers, `1110 xxxx`.
pub(crate) const VIDEO_FIRST: u8 = 0xE0;
pub(crate) const VIDEO_LAST: u8 = 0xEF;

/// Table 2-22, audio stream numbers, `110x xxxx`.
pub(crate) const AUDIO_FIRST: u8 = 0xC0;
pub(crate) const AUDIO_LAST: u8 = 0xDF;

const STRUCTURE: &str = "PES packet";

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

/// One parsed PES packet's header facts and payload.
pub(crate) struct Packet<'a> {
    pub(crate) stream_id: u8,
    /// The packet's payload, after the header and any stuffing.
    pub(crate) payload: &'a [u8],
    /// The PTS, when PTS_DTS_flags says one is present. Parsed and checked,
    /// never used to stamp samples, as the module comment records.
    pub(crate) pts: Option<i64>,
}

/// Parses one PES packet at the start of `data`, Table 2-21 and its 2.4.3.7
/// semantics, and returns the packet with the byte count it occupies.
///
/// `unbounded` permits a `PES_packet_length` of 0, which 2.4.3.7 allows only
/// in PES packets whose payload is video inside transport stream packets. A
/// program stream and a bare PES stream declare the length of every video
/// packet, so they pass false and a zero length is refused.
pub(crate) fn parse(data: &[u8], unbounded: bool) -> Result<(Packet<'_>, usize), VideoError> {
    if data.get(..3) != Some(&[0, 0, 1][..]) {
        return Err(malformed("a PES packet without packet_start_code_prefix"));
    }
    let stream_id = be_u8(data, 3, STRUCTURE)?;
    let length = usize::from(be_u16(data, 4, STRUCTURE)?);
    if length == 0 && !unbounded {
        return Err(malformed(
            "a PES_packet_length of 0, which only transport stream packets allow",
        ));
    }
    let end = if length == 0 { data.len() } else { 6 + length };
    if end > data.len() {
        return Err(truncated());
    }
    // The no-header streams of Table 2-22 end at the length field. The
    // padding stream's payload is stuffing and its length still counts.
    if NO_HEADER_STREAMS.contains(&stream_id) {
        let payload = data.get(6..end).ok_or_else(truncated)?;
        let consumed = if length == 0 { data.len() } else { end };
        return Ok((
            Packet {
                stream_id,
                payload,
                pts: None,
            },
            consumed,
        ));
    }
    let flags = be_u16(data, 6, STRUCTURE)?;
    if flags >> 14 != 0b10 {
        return Err(malformed("a PES header without its '10' marker bits"));
    }
    if (flags >> 12) & 0x03 != 0 {
        return Err(VideoError::Unsupported {
            feature: "a scrambled PES packet",
        });
    }
    let pts_dts = (flags >> 6) & 0x03;
    if pts_dts == 0b01 {
        return Err(malformed("PTS_DTS_flags '01', which is forbidden"));
    }
    let header_length = usize::from(be_u8(data, 8, STRUCTURE)?);
    let header_end = 9 + header_length;
    if header_end > end {
        return Err(malformed(
            "a PES_header_data_length that runs past the packet",
        ));
    }
    // A PTS occupies 5 bytes of the optional header and a DTS 5 more, so a
    // header shorter than the fields its flags declare contradicts itself.
    let declared = if pts_dts == 0b11 {
        10
    } else if pts_dts & 0b10 != 0 {
        5
    } else {
        0
    };
    if header_length < declared {
        return Err(malformed(
            "a PES_header_data_length shorter than its flags declare",
        ));
    }
    let pts = if pts_dts & 0b10 != 0 {
        Some(timestamp(
            data.get(9..14).ok_or_else(truncated)?,
            "a PTS without its marker bits",
        )?)
    } else {
        None
    };
    if pts_dts == 0b11 {
        // The DTS is not used by this table, but its syntax is the packet's,
        // so a broken one refuses here rather than failing later.
        timestamp(
            data.get(14..19).ok_or_else(truncated)?,
            "a DTS without its marker bits",
        )?;
    }
    let payload = data.get(header_end..end).ok_or_else(truncated)?;
    let consumed = if length == 0 { data.len() } else { end };
    Ok((
        Packet {
            stream_id,
            payload,
            pts,
        },
        consumed,
    ))
}

/// PTS[32..30], PTS[29..15] and PTS[14..0], each followed by a marker_bit,
/// behind a four bit prefix, Table 2-21. The same layout carries the DTS and,
/// with a different prefix, the SCR and ESCR fields. `reason` names the field
/// in the refusal when a marker bit is missing.
pub(crate) fn timestamp(field: &[u8], reason: &'static str) -> Result<i64, VideoError> {
    let first = *field.first().ok_or_else(truncated)?;
    let middle = u16::from_be_bytes([
        *field.get(1).ok_or_else(truncated)?,
        *field.get(2).ok_or_else(truncated)?,
    ]);
    let last = u16::from_be_bytes([
        *field.get(3).ok_or_else(truncated)?,
        *field.get(4).ok_or_else(truncated)?,
    ]);
    if first & 0x01 == 0 || middle & 0x01 == 0 || last & 0x01 == 0 {
        return Err(malformed(reason));
    }
    Ok(i64::from((first >> 1) & 0x07) << 30 | i64::from(middle >> 1) << 15 | i64::from(last >> 1))
}

/// Demuxes a bare PES stream of one video stream into the sample table.
///
/// The packets are walked from the first byte, their video payloads
/// reassembled in order, and the elementary stream handed to the codec's own
/// splitter.
pub(crate) fn demux(data: &[u8], codec: VideoCodec) -> Result<SampleTable, VideoError> {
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
        // Byte alignment: a bare PES stream carries no bytes between
        // packets, so anything that is not a start code prefix is a
        // malformed stream rather than stuffing to skip.
        if rest.len() < 4 {
            return Err(truncated());
        }
        if rest.get(..3) != Some(&[0, 0, 1][..]) {
            return Err(malformed("a byte outside any packet"));
        }
        if be_u8(rest, 3, STRUCTURE)? < FIRST_PACKET_STREAM_ID {
            return Err(malformed("a start code that opens no PES packet"));
        }
        let (packet, consumed) = parse(rest, false)?;
        match packet.stream_id {
            VIDEO_FIRST..=VIDEO_LAST => es.extend_from_slice(packet.payload),
            PADDING_STREAM => {}
            AUDIO_FIRST..=AUDIO_LAST => has_audio = true,
            // Table 2-22's other streams are not the video stream, so they
            // are skipped like the transport stream skips the packets of
            // every other PID.
            _ => {}
        }
        position += consumed;
    }
    build(codec, es, has_audio, VideoContainer::BarePes)
}

/// Table 2-22's lowest stream_id that opens a PES packet in a program stream
/// or a bare one: program_stream_map.
pub(crate) const FIRST_PACKET_STREAM_ID: u8 = 0xBC;

pub(super) fn build(
    codec: VideoCodec,
    es: Vec<u8>,
    has_audio: bool,
    container: VideoContainer,
) -> Result<SampleTable, VideoError> {
    let (units, info): (Vec<_>, _) = match codec {
        VideoCodec::H264 => h264::access_units(&es)?,
        VideoCodec::H265 => h265::access_units(&es)?,
        VideoCodec::Mpeg2 => mpeg2::access_units(&es)?,
    };
    // The PES layer stamps no samples: see the module comment.
    let decoded = units
        .into_iter()
        .map(|unit| Decoded {
            range: unit.range,
            key: unit.order,
            pts: None,
            random_access: unit.random_access,
            starts_decode: unit.random_access,
            no_output_of_prior_pics: unit.no_output_of_prior_pics,
            no_rasl_output: unit.no_rasl_output,
        })
        .collect();
    let (samples, timescale) = presentation_order(decoded, None)?;
    Ok(SampleTable {
        container,
        samples,
        timescale,
        reassembled: Some(es),
        config: CodecConfig {
            codec_string: info.codec_string,
            description: None,
            description_has_sps: false,
            sample_format: SampleFormat::StartCodes,
            coded_size: info.coded_size,
            visible_size: info.visible_size,
            colour: info.colour,
            container_colour: None,
            has_audio,
            interlaced: info.interlaced,
            reorder_frames: info.reorder_frames,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{Packet, parse, timestamp};

    /// The groundwork's hand-encoded video PES packet,
    /// `00 00 01 E0 00 08 80 80 05 21 01 49 CB 81`: stream_id 0xE0,
    /// PES_packet_length 8 counting the six bytes after the length field,
    /// the '10' check bits, PTS_DTS_flags '10', PES_header_data_length 5 and
    /// PTS 5400000, the 60th second of the 90 kHz clock, in an empty
    /// payload. Its bytes parse at the clause's field boundaries.
    #[test]
    fn the_groundwork_pes_packet_parses_at_its_field_boundaries() -> Result<(), super::VideoError> {
        let bytes = [
            0, 0, 1, 0xE0, 0x00, 0x08, 0x80, 0x80, 0x05, 0x21, 0x01, 0x49, 0xCB, 0x81,
        ];
        let (packet, consumed) = parse(&bytes, false)?;
        let Packet {
            stream_id,
            payload,
            pts,
        } = packet;
        assert_eq!(stream_id, 0xE0);
        assert_eq!(pts, Some(5_400_000));
        assert!(payload.is_empty(), "no payload behind the header");
        assert_eq!(
            consumed, 14,
            "the length field counts six bytes plus itself"
        );
        Ok(())
    }

    /// The groundwork's PTS 0 field, `21 00 01 00 01`: a valid 40-bit field
    /// whose bit 15 is payload data and may be zero, so demanding a marker
    /// there would refuse this.
    #[test]
    fn a_pts_of_zero_keeps_its_data_bit() -> Result<(), super::VideoError> {
        let field = [0x21, 0x00, 0x01, 0x00, 0x01];
        assert_eq!(timestamp(&field, "a PTS without its marker bits")?, 0);
        Ok(())
    }

    /// Flipping any of the three marker bits, here the last field's, refuses
    /// the timestamp.
    #[test]
    fn a_pts_marker_bit_clear_refuses() {
        let field = [0x21, 0x01, 0x49, 0xCB, 0x81];
        assert!(timestamp(&field, "a PTS without its marker bits").is_ok());
        let broken = [0x21, 0x01, 0x49, 0xCB, 0x80];
        assert!(timestamp(&broken, "a PTS without its marker bits").is_err());
    }

    /// A PES_packet_length of 0 is unbounded and allowed only in transport
    /// stream packets, 2.4.3.7, so a bare PES stream refuses it and the
    /// transport stream form accepts it to the end of its buffer.
    #[test]
    fn an_unbounded_length_is_a_transport_stream_form() -> Result<(), super::VideoError> {
        let mut bytes = vec![0, 0, 1, 0xE0, 0x00, 0x00, 0x80, 0x00, 0x00, 0xAA, 0xBB];
        assert!(parse(&bytes, false).is_err(), "a program stream form");
        let parsed = parse(&bytes, true)?;
        assert_eq!(parsed.1, bytes.len(), "the packet runs to the buffer's end");
        bytes.truncate(8);
        assert!(
            parse(&bytes, true).is_err(),
            "a header cut short is truncated"
        );
        Ok(())
    }

    /// PTS_DTS_flags '01' is forbidden, 2.4.3.7, so the groundwork packet with
    /// its flags byte 0x80 changed to 0x40, which carries '01' in its top two
    /// bits, is refused by name rather than read as a packet with no PTS.
    #[test]
    fn pts_dts_flags_01_refuses() -> Result<(), &'static str> {
        let bytes = [
            0, 0, 1, 0xE0, 0x00, 0x08, 0x80, 0x40, 0x05, 0x21, 0x01, 0x49, 0xCB, 0x81,
        ];
        let error = parse(&bytes, false)
            .err()
            .ok_or("PTS_DTS_flags '01' accepted")?;
        assert!(error.to_string().contains("PTS_DTS_flags '01'"), "{error}");
        Ok(())
    }

    /// A packet whose PES_header_data_length runs past its declared length
    /// is malformed, not truncated, because the fields contradict each
    /// other.
    #[test]
    fn a_header_length_past_its_packet_refuses() -> Result<(), &'static str> {
        let bytes = [
            0, 0, 1, 0xE0, 0x00, 0x04, 0x80, 0x80, 0x09, 0x21, 0x01, 0x49, 0xCB, 0x81,
        ];
        let error = parse(&bytes, false).err().ok_or("a long header accepted")?;
        assert!(
            error.to_string().contains("PES_header_data_length"),
            "{error}"
        );
        Ok(())
    }

    /// The Packet type carries the fields the demuxers route on.
    #[test]
    fn a_padding_packet_has_no_optional_header() -> Result<(), super::VideoError> {
        // Table 2-22: the padding stream carries no optional header, only
        // its length and payload bytes.
        let bytes = [0, 0, 1, 0xBE, 0x00, 0x03, 0xFF, 0xFF, 0xFF];
        let (packet, consumed) = parse(&bytes, false)?;
        assert_eq!(packet.stream_id, 0xBE);
        assert_eq!(packet.pts, None);
        assert_eq!(packet.payload, &[0xFF, 0xFF, 0xFF]);
        assert_eq!(consumed, 9);
        Ok(())
    }
}
