//! Hand-assembled MPEG-2 streams for the session tests of F-242 slice 6,
//! shared by `mpeg2_session.rs` and `mpeg2_refuse.rs`.
//!
//! Every structure is written field by field from the syntax tables of
//! Rec. ITU-T H.262 (02/2000) clause 6.2, as transcribed in
//! `docs/lld/codecs.md`'s F-242 section, with the clause beside each
//! builder. The pictures are one macroblock wide, so every macroblock is
//! the first of its slice and starts from the DC predictor reset value of
//! Table 7-2, 128 at intra_dc_precision 0.
//!
//! The working that makes a picture uniform: 7.2.1 gives a block's DC as
//! the predictor plus dct_diff, and 7.4.1 with 7.5 reconstructs a DC alone
//! block of DC d as F[0][0] = 8 * d, whose IDCT is d at every sample. So a
//! macroblock whose first luminance block codes dct_diff `y - 128` and
//! whose other three code size 0 is uniform `y`, and its two chrominance
//! blocks coding `cb - 128` and `cr - 128` are uniform `cb` and `cr`.
//! 7.4.4's toggle of F[7][7] on an even sum moves a sample by less than a
//! half, so the rounding of 7.5 is unchanged.

#![allow(dead_code)]

use ocelli_codec::video::mpeg2::picture::Frame;

/// Packs a bit string of 0 and 1, spaces ignored, into bytes, most
/// significant bit first, zero padded to a byte boundary, the zero_bit
/// stuffing of 5.2.3's next_start_code().
pub fn packed(pattern: &str) -> Vec<u8> {
    assert!(
        pattern
            .chars()
            .all(|character| matches!(character, '0' | '1' | ' ')),
        "a bit string holds only 0, 1 and spaces: {pattern}"
    );
    let bits: Vec<bool> = pattern
        .chars()
        .filter(|character| *character != ' ')
        .map(|character| character == '1')
        .collect();
    bits.chunks(8)
        .map(|chunk| {
            let mut byte = 0u8;
            for (position, &bit) in chunk.iter().enumerate() {
                byte |= u8::from(bit) << (7 - position);
            }
            byte
        })
        .collect()
}

/// A start code, Table 6-1, then the packed bits.
fn unit(code: u8, bits: &str) -> Vec<u8> {
    [[0x00, 0x00, 0x01, code].as_slice(), &packed(bits)].concat()
}

/// sequence_end_code, Table 6-1.
pub const SEQUENCE_END: [u8; 4] = [0x00, 0x00, 0x01, 0xB7];

/// What the sequence header and sequence extension carry.
#[derive(Clone, Copy)]
pub struct Sequence {
    /// The 14 bit horizontal_size, 6.3.3.
    pub width: u32,
    /// The 14 bit vertical_size, 6.3.3.
    pub height: u32,
    /// progressive_sequence, 6.3.5.
    pub progressive: bool,
    /// profile_and_level_indication, Table 8-1. 0x48 is Main profile at
    /// Main level: escape 0, profile 100, level 1000.
    pub profile_and_level: u8,
    /// chroma_format, Table 6-5: 01 is 4:2:0.
    pub chroma_format: u8,
    /// A downloaded intra_quantiser_matrix in zigzag order, or None for
    /// load_intra_quantiser_matrix 0.
    pub intra: Option<[u8; 64]>,
    /// low_delay, 6.3.5, which 6.3.9 reads for a field pair's
    /// temporal_reference.
    pub low_delay: bool,
}

/// A progressive 16 by 16 sequence at Main profile, Main level, 4:2:0,
/// with the default matrices.
pub const PROGRESSIVE: Sequence = Sequence {
    width: 16,
    height: 16,
    progressive: true,
    profile_and_level: 0x48,
    chroma_format: 0b01,
    intra: None,
    low_delay: false,
};

/// An interlaced 16 by 32 sequence: 6.3.3 gives frame pictures
/// 2 * ((32 + 31) / 32) = 2 macroblock rows and field pictures 1.
pub const INTERLACED: Sequence = Sequence {
    width: 16,
    height: 32,
    progressive: false,
    ..PROGRESSIVE
};

/// sequence_header(), 6.2.2.1, then sequence_extension(), 6.2.2.3.
///
/// The header: the low 12 bits of each size, aspect_ratio_information
/// 0001 (square samples, Table 6-3), frame_rate_code 0011 (25, Table 6-4),
/// bit_rate_value 1, marker_bit 1, vbv_buffer_size_value 1,
/// constrained_parameters_flag 0, load_intra_quantiser_matrix with its 64
/// entries when given, load_non_intra_quantiser_matrix 0.
///
/// The extension: identifier 0001, profile_and_level_indication,
/// progressive_sequence, chroma_format, the two high bits of each size,
/// bit_rate_extension 0, marker_bit 1, vbv_buffer_size_extension 0,
/// low_delay, frame_rate_extension_n 00 and frame_rate_extension_d 00000.
pub fn sequence_header(sequence: &Sequence) -> Vec<u8> {
    let mut header = format!(
        "{:012b} {:012b} 0001 0011 {:018b} 1 {:010b} 0",
        sequence.width & 0xFFF,
        sequence.height & 0xFFF,
        1,
        1
    );
    match sequence.intra {
        Some(matrix) => {
            header.push_str(" 1");
            for entry in matrix {
                header.push_str(&format!(" {entry:08b}"));
            }
        }
        None => header.push_str(" 0"),
    }
    header.push_str(" 0");
    let extension = format!(
        "0001 {:08b} {} {:02b} {:02b} {:02b} {:012b} 1 {:08b} {} 00 00000",
        sequence.profile_and_level,
        u8::from(sequence.progressive),
        sequence.chroma_format,
        (sequence.width >> 12) & 0b11,
        (sequence.height >> 12) & 0b11,
        0,
        0,
        u8::from(sequence.low_delay)
    );
    [unit(0xB3, &header), unit(0xB5, &extension)].concat()
}

/// sequence_scalable_extension(), 6.2.2.5, identifier 0101 and
/// scalable_mode 00, data partitioning, and its priority_breakpoint.
pub fn sequence_scalable_extension() -> Vec<u8> {
    unit(0xB5, "0101 00 0000000")
}

/// group_of_pictures_header(), 6.2.2.6: time_code of drop_frame_flag 0,
/// hours, minutes, marker_bit 1, seconds and pictures all zero, then
/// closed_gop and broken_link.
pub fn group(closed_gop: bool, broken_link: bool) -> Vec<u8> {
    unit(
        0xB8,
        &format!(
            "0 00000 000000 1 000000 000000 {} {}",
            u8::from(closed_gop),
            u8::from(broken_link)
        ),
    )
}

/// The picture coding types of Table 6-12.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// 001.
    I,
    /// 010.
    P,
    /// 011.
    B,
}

/// The picture structures of Table 6-14.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Structure {
    /// 11, a frame picture.
    Frame,
    /// 01, the top field.
    Top,
    /// 10, the bottom field.
    Bottom,
}

/// picture_header(), 6.2.3, then picture_coding_extension(), 6.2.3.1.
///
/// The header: temporal_reference, picture_coding_type, vbv_delay 0,
/// for a P or B picture full_pel_forward_vector 0 and forward_f_code 111,
/// for a B picture full_pel_backward_vector 0 and backward_f_code 111, as
/// 6.3.10 requires, then extra_bit_picture 0.
///
/// The extension: identifier 1000, f_codes 15 for an I picture without
/// concealment vectors, forward 1 and backward 15 for a P picture, all 1
/// for a B picture, 6.3.10, intra_dc_precision 00, picture_structure,
/// top_field_first 0, frame_pred_frame_dct 1 for a frame picture and 0
/// for a field, which 6.3.10 requires, concealment_motion_vectors 0,
/// q_scale_type, intra_vlc_format 0, alternate_scan 0,
/// repeat_first_field 0, chroma_420_type equal to progressive_frame, 1 for
/// a frame picture and 0 for a field, and composite_display_flag 0.
pub fn picture(
    temporal_reference: u32,
    kind: Kind,
    structure: Structure,
    q_scale_type: bool,
) -> Vec<u8> {
    let f_codes = match kind {
        // Every f_code 15 for an I picture without concealment vectors,
        // forward 1 and backward 15 for a P picture, all 1 for a B
        // picture, 6.3.10.
        Kind::I => [15, 15, 15, 15],
        Kind::P => [1, 1, 15, 15],
        Kind::B => [1, 1, 1, 1],
    };
    picture_with_f_codes(temporal_reference, kind, structure, q_scale_type, f_codes)
}

/// picture_header() and picture_coding_extension() with the four f_codes
/// given, 6.2.3 and 6.2.3.1, for the tests that need an f_code other than
/// the defaults `picture` writes. The order is f_code[0][0], f_code[0][1],
/// f_code[1][0], f_code[1][1], and the header and every other extension
/// field are as `picture` builds them.
pub fn picture_with_f_codes(
    temporal_reference: u32,
    kind: Kind,
    structure: Structure,
    q_scale_type: bool,
    f_codes: [u32; 4],
) -> Vec<u8> {
    let [f00, f01, f10, f11] = f_codes;
    let (code, vectors) = match kind {
        Kind::I => ("001", ""),
        Kind::P => ("010", " 0 111"),
        Kind::B => ("011", " 0 111 0 111"),
    };
    let header = format!("{temporal_reference:010b} {code} {:016b}{vectors} 0", 0);
    let (structure_bits, frame) = match structure {
        Structure::Frame => ("11", "1"),
        Structure::Top => ("01", "0"),
        Structure::Bottom => ("10", "0"),
    };
    let extension = format!(
        "1000 {f00:04b} {f01:04b} {f10:04b} {f11:04b} 00 {structure_bits} 0 {frame} 0 {} 0 0 0 {frame} {frame} 0",
        u8::from(q_scale_type)
    );
    [unit(0x00, &header), unit(0xB5, &extension)].concat()
}

/// quant_matrix_extension(), 6.2.3.2: identifier 0011,
/// load_intra_quantiser_matrix 1 with its 64 entries, and the three other
/// load flags 0.
pub fn intra_matrix_extension(download: &[u8; 64]) -> Vec<u8> {
    let mut bits = String::from("0011 1");
    for entry in download {
        bits.push_str(&format!(" {entry:08b}"));
    }
    bits.push_str(" 0 0 0");
    unit(0xB5, &bits)
}

/// A slice, 6.2.4: slice_start_code with `vertical_position`, then the
/// packed bits of its header and macroblocks.
pub fn slice(vertical_position: u8, bits: &str) -> Vec<u8> {
    unit(vertical_position, bits)
}

/// The slice header of the uniform pictures: quantiser_scale_code 00001
/// and extra_bit_slice 0.
pub const SLICE_HEADER: &str = "00001 0";

/// dct_dc_size and dct_dc_differential for a dct_diff of `diff`, the
/// inverse of 7.2.1's rule. The size is the bit length of |diff|, Table
/// B.12 for luminance and B.13 for chrominance gives its code, and a
/// differential at or above half_range = 2 ^ (size - 1) is dct_diff
/// itself while a negative dct_diff is coded as diff + 2 ^ size - 1, so
/// that (differential + 1) - 2 * half_range gives it back.
pub fn dc(diff: i32, luminance: bool) -> String {
    const LUMINANCE: [&str; 8] = ["100", "00", "01", "101", "110", "1110", "11110", "111110"];
    const CHROMINANCE: [&str; 8] = [
        "00", "01", "10", "110", "1110", "11110", "111110", "1111110",
    ];
    let magnitude = diff.unsigned_abs();
    let size = 32 - magnitude.leading_zeros();
    let table = if luminance { LUMINANCE } else { CHROMINANCE };
    assert!(size <= 7, "a dct_diff of {diff} needs a size above 7");
    let code = table
        .get(usize::try_from(size).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or_default();
    if size == 0 {
        return code.to_owned();
    }
    let differential = if diff > 0 {
        magnitude
    } else {
        // diff + 2 ^ size - 1, never negative because |diff| < 2 ^ size.
        (1u32 << size) - 1 - magnitude
    };
    let width = usize::try_from(size).unwrap_or(0);
    format!("{code} {differential:0width$b}")
}

/// The six blocks of a uniform intra macroblock, each closed by End of
/// Block '10' of Table B.14: block 0 codes `y - 128`, blocks 1 to 3 size 0,
/// then Cb and Cr.
pub fn uniform_blocks(y: u8, cb: u8, cr: u8) -> String {
    format!(
        "{} 10 100 10 100 10 100 10 {} 10 {} 10",
        dc(i32::from(y) - 128, true),
        dc(i32::from(cb) - 128, false),
        dc(i32::from(cr) - 128, false)
    )
}

/// One uniform intra macroblock in a picture of `kind`: increment '1',
/// then macroblock_type Intra, '1' in Table B.2 and '00011' in Tables B.3
/// and B.4, then the blocks.
pub fn intra_macroblock(kind: Kind, y: u8, cb: u8, cr: u8) -> String {
    let macroblock_type = match kind {
        Kind::I => "1",
        Kind::P | Kind::B => "00011",
    };
    format!("1 {macroblock_type} {}", uniform_blocks(y, cb, cr))
}

/// A frame picture of the progressive 16 by 16 sequence whose one
/// macroblock is intra and uniform.
pub fn uniform_frame(temporal_reference: u32, kind: Kind, y: u8, cb: u8, cr: u8) -> Vec<u8> {
    [
        picture(temporal_reference, kind, Structure::Frame, false),
        slice(
            1,
            &format!("{SLICE_HEADER} {}", intra_macroblock(kind, y, cb, cr)),
        ),
    ]
    .concat()
}

/// A frame picture of the progressive 16 by 16 sequence whose one
/// macroblock is `bits` after the slice header.
pub fn coded_frame(temporal_reference: u32, kind: Kind, bits: &str) -> Vec<u8> {
    [
        picture(temporal_reference, kind, Structure::Frame, false),
        slice(1, &format!("{SLICE_HEADER} {bits}")),
    ]
    .concat()
}

/// Frame-based prediction with the zero vector and no residual, 7.6.3:
/// frame_pred_frame_dct 1 leaves frame_motion_type out, 6.2.5.1, and each
/// motion_code '1' of Table B.10 is 0, which with f_code 1 is a zero
/// vector from the zero predictors of a slice start. Table B.3's '001' is
/// MC, Not Coded in a P picture, Table B.4's '0010' Forward, Not Coded and
/// '010' Backward, Not Coded in a B picture, so the macroblock copies its
/// reference, 7.6.8.
pub const P_COPY: &str = "1 001 1 1";
/// Table B.4 Forward, Not Coded, the zero vector.
pub const B_FORWARD_COPY: &str = "1 0010 1 1";
/// Table B.4 Backward, Not Coded, the zero vector.
pub const B_BACKWARD_COPY: &str = "1 010 1 1";

/// A macroblock whose bits stop before it is whole, so the slice is
/// refused. In an I picture it is increment '1', macroblock_type '1'
/// (Table B.2, Intra) and dct_dc_size_luminance '110', size 4, with no
/// dct_dc_differential after it, 7.2.1. In a P picture Table B.3's '1' is
/// MC Coded, so the two '1' codes of Table B.10 are the zero motion_code
/// of each component and the last '0' opens coded_block_pattern_420,
/// Table B.9, which then runs into zero stuffing. Either way the VLC
/// reader reaches the next start code's prefix inside a code.
pub const CORRUPT_MACROBLOCK: &str = "1 1 110";

/// Every sample of a frame's planes holds the value given.
pub fn is_uniform(frame: &Frame, y: u8, cb: u8, cr: u8) -> bool {
    !frame.y.is_empty()
        && frame.y.iter().all(|&sample| sample == y)
        && frame.cb.iter().all(|&sample| sample == cb)
        && frame.cr.iter().all(|&sample| sample == cr)
}

/// An empty frame for `decode_to` to fill.
pub fn empty_frame() -> Frame {
    Frame {
        width: 0,
        height: 0,
        y: Vec::new(),
        cb: Vec::new(),
        cr: Vec::new(),
    }
}

/// One ISO base media box: a 32 bit size, the type and the body.
fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let size = u32::try_from(body.len() + 8).unwrap_or(u32::MAX);
    [size.to_be_bytes().as_slice(), kind, body].concat()
}

/// A full box, version 0 and flags 0.
fn full_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    mp4_box(kind, &[[0u8; 4].as_slice(), body].concat())
}

fn be32(value: usize) -> [u8; 4] {
    u32::try_from(value).unwrap_or(u32::MAX).to_be_bytes()
}

/// A minimal MP4 file whose one video track holds `samples`, each one
/// coded frame, in coded order, with the presentation position of each.
/// The track is an `mp4v` entry whose `esds` names objectTypeIndication
/// 0x61, ISO/IEC 13818-2 video. Decode times step by 1 from 0, and the
/// composition offset of each sample is its presentation position plus
/// the sample count minus its decode time, so composition times order the
/// samples as `presentation` says. The MPEG-2 splitter reads the first
/// sample in coded order to describe the stream.
pub fn mp4(samples: &[Vec<u8>], presentation: &[usize]) -> Vec<u8> {
    let count = samples.len();
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0isom");
    let data: Vec<u8> = samples.concat();
    let mdat = mp4_box(b"mdat", &data);
    let offset = ftyp.len() + 8;
    // ES_Descriptor, tag 3: ES_ID 1, flags 0, then the
    // DecoderConfigDescriptor, tag 4: objectTypeIndication 0x61,
    // streamType 0x11, bufferSizeDB, maxBitrate and avgBitrate 0.
    let config: Vec<u8> = [&[0x04u8, 13, 0x61, 0x11][..], &[0u8; 11]].concat();
    let es: Vec<u8> = [&[0x03u8, 18, 0x00, 0x01, 0x00][..], &config].concat();
    let esds = full_box(b"esds", &es);
    let mut entry = vec![0u8; 6];
    entry.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
    entry.extend_from_slice(&[0u8; 16]); // pre_defined and reserved
    entry.extend_from_slice(&16u16.to_be_bytes()); // width
    entry.extend_from_slice(&32u16.to_be_bytes()); // height
    entry.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    entry.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    entry.extend_from_slice(&[0u8; 4]); // reserved
    entry.extend_from_slice(&1u16.to_be_bytes()); // frame_count
    entry.extend_from_slice(&[0u8; 32]); // compressorname
    entry.extend_from_slice(&0x18u16.to_be_bytes()); // depth
    entry.extend_from_slice(&(-1i16).to_be_bytes()); // pre_defined
    entry.extend_from_slice(&esds);
    let stsd = full_box(
        b"stsd",
        &[be32(1).as_slice(), &mp4_box(b"mp4v", &entry)].concat(),
    );
    let stts = full_box(b"stts", &[be32(1), be32(count), be32(1)].concat());
    let mut ctts = be32(count).to_vec();
    for (decode, &position) in presentation.iter().enumerate() {
        ctts.extend_from_slice(&be32(1));
        ctts.extend_from_slice(&be32(position + count - decode));
    }
    let ctts = full_box(b"ctts", &ctts);
    let stsc = full_box(b"stsc", &[be32(1), be32(1), be32(count), be32(1)].concat());
    let mut stsz = [be32(0), be32(count)].concat();
    for sample in samples {
        stsz.extend_from_slice(&be32(sample.len()));
    }
    let stsz = full_box(b"stsz", &stsz);
    let stco = full_box(b"stco", &[be32(1), be32(offset)].concat());
    let stbl = mp4_box(b"stbl", &[stsd, stts, ctts, stsc, stsz, stco].concat());
    let minf = mp4_box(b"minf", &stbl);
    let mdhd = full_box(
        b"mdhd",
        &[be32(0), be32(0), be32(25), be32(count), be32(0)].concat(),
    );
    let hdlr = full_box(
        b"hdlr",
        &[&be32(0)[..], b"vide", &[0u8; 12], &[0u8]].concat(),
    );
    let mdia = mp4_box(b"mdia", &[mdhd, hdlr, minf].concat());
    let trak = mp4_box(b"trak", &mdia);
    let moov = mp4_box(b"moov", &trak);
    [ftyp, mdat, moov].concat()
}

/// A PES packet, Rec. ITU-T H.222.0 (08/2023) Table 2-21, of video
/// stream_id 0xE0 carrying `payload`: PES_packet_length counting the bytes
/// after it, or 0 for `unbounded`, then '10', PES_scrambling_control 00 and
/// the four flags 0, PTS_DTS_flags '10' with a PTS or '00' without, the
/// other flags 0, PES_header_data_length, and the PTS of Table 2-21's
/// three parts, '0010' then bits 32 to 30, 29 to 15 and 14 to 0 each
/// followed by a marker bit.
fn pes_packet(payload: &[u8], pts: Option<u64>, unbounded: bool) -> Vec<u8> {
    let header: Vec<u8> = match pts {
        Some(pts) => {
            let bits = format!(
                "0010 {:03b} 1 {:015b} 1 {:015b} 1",
                (pts >> 30) & 0b111,
                (pts >> 15) & 0x7FFF,
                pts & 0x7FFF
            );
            [&[0x80u8, 0x80, 5][..], &packed(&bits)].concat()
        }
        None => vec![0x80, 0x00, 0],
    };
    let length = if unbounded {
        0u16
    } else {
        u16::try_from(header.len() + payload.len()).unwrap_or(u16::MAX)
    };
    [
        &[0x00u8, 0x00, 0x01, 0xE0][..],
        &length.to_be_bytes(),
        &header,
        payload,
    ]
    .concat()
}

/// A bare PES stream, one PES packet per coded frame, with no timestamps.
pub fn bare_pes(samples: &[Vec<u8>]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| pes_packet(sample, None, false))
        .collect()
}

/// A program stream, H.222.0 2.5.3: the pack header the LLD's AC6 fixture
/// works by hand, SCR base 90000 and mux rate 3750, then one PES packet per
/// coded frame, then MPEG_program_end_code.
pub fn program_stream(samples: &[Vec<u8>]) -> Vec<u8> {
    [
        vec![
            0x00, 0x00, 0x01, 0xBA, 0x44, 0x00, 0x16, 0xFC, 0x84, 0x01, 0x00, 0x3A, 0x9B, 0xF8,
        ],
        bare_pes(samples),
        vec![0x00, 0x00, 0x01, 0xB9],
    ]
    .concat()
}

/// CRC_32 of H.222.0 Annex A: polynomial 0x04C11DB7, register preset to
/// all ones, no reflection, no final inversion.
fn crc32(bytes: &[u8]) -> u32 {
    let mut register = u32::MAX;
    for byte in bytes {
        register ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            register = if register & 0x8000_0000 != 0 {
                (register << 1) ^ 0x04C1_1DB7
            } else {
                register << 1
            };
        }
    }
    register
}

/// A PSI section with its section_length and CRC_32 filled in. `body` is
/// everything after section_length and before the CRC.
fn section(table_id: u8, body: &[u8]) -> Vec<u8> {
    let length = u16::try_from(body.len() + 4).unwrap_or(0) | 0xB000;
    let mut section = [&[table_id][..], &length.to_be_bytes(), body].concat();
    let crc = crc32(&section);
    section.extend_from_slice(&crc.to_be_bytes());
    section
}

/// One 188 byte transport packet, H.222.0 2.4.3.2: sync_byte, the
/// payload_unit_start_indicator, the PID and the continuity_counter, with
/// an adaptation field of stuffing when the payload is short of 184 bytes.
fn ts_packet(pid: u16, start: bool, counter: u8, payload: &[u8]) -> Vec<u8> {
    let flags = (u16::from(start) << 14) | (pid & 0x1FFF);
    let mut packet = vec![0x47];
    packet.extend_from_slice(&flags.to_be_bytes());
    let room = 184 - payload.len();
    if room == 0 {
        packet.push(0x10 | (counter & 0x0F));
    } else {
        packet.push(0x30 | (counter & 0x0F));
        packet.push(u8::try_from(room - 1).unwrap_or(0));
        if room > 1 {
            packet.push(0x00);
            packet.extend(std::iter::repeat_n(0xFF, room - 2));
        }
    }
    packet.extend_from_slice(payload);
    packet
}

/// A transport stream: a PAT naming program 1 at PMT PID 0x100, a PMT
/// naming stream_type 0x02, MPEG-2 video, at PID 0x101, then one PES packet
/// per coded frame with the PTS of its presentation position at 3600 ticks
/// a frame, cut into packets.
pub fn transport_stream(samples: &[Vec<u8>], presentation: &[usize]) -> Vec<u8> {
    let pat = section(
        0x00,
        &[0x00, 0x01, 0xC1, 0x00, 0x00, 0x00, 0x01, 0xE1, 0x00],
    );
    let pmt = section(
        0x02,
        &[
            0x00, 0x01, 0xC1, 0x00, 0x00, 0xE1, 0x01, 0xF0, 0x00, 0x02, 0xE1, 0x01, 0xF0, 0x00,
        ],
    );
    let mut out = ts_packet(0, true, 0, &[[0u8].as_slice(), &pat].concat());
    out.extend(ts_packet(
        0x100,
        true,
        0,
        &[[0u8].as_slice(), &pmt].concat(),
    ));
    let mut counter = 0u8;
    for (sample, &position) in samples.iter().zip(presentation) {
        let pts = u64::try_from(position + 1).unwrap_or(0) * 3600;
        let packet = pes_packet(sample, Some(pts), true);
        for (index, chunk) in packet.chunks(184).enumerate() {
            out.extend(ts_packet(0x101, index == 0, counter, chunk));
            counter = counter.wrapping_add(1);
        }
    }
    out
}
