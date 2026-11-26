//! The MPEG-2 decoding session of F-242 slice 6: display reordering, the
//! reference frames of 7.6.2, the random access rule of plan item 1 and the
//! refusal contract of the plan's state table, over streams hand assembled
//! in `mpeg2_stream` and demuxed by F-241's `demux`.
//!
//! Every picture is one macroblock wide and, unless a test says otherwise,
//! uniform: its luminance and both chrominance planes each hold one value,
//! by the working in `mpeg2_stream`'s module comment. Each picture gets its
//! own values, so the frame a sample returns names the picture it came
//! from. The expected display order is H.262 (02/2000) 6.1.1.11's frame
//! re-ordering and 6.3.9's temporal_reference, the references are
//! 7.6.2's, and the random access points are plan item 1's with 6.3.11's
//! matrix rule, each cited where a test relies on it.

mod mpeg2_stream;

use mpeg2_stream::{
    B_BACKWARD_COPY, B_FORWARD_COPY, CORRUPT_MACROBLOCK, INTERLACED, Kind, P_COPY, PROGRESSIVE,
    SEQUENCE_END, SLICE_HEADER, Sequence, Structure, bare_pes, coded_frame, empty_frame, group,
    intra_macroblock, intra_matrix_extension, is_uniform, mp4, packed, picture,
    picture_with_f_codes, program_stream, sequence_header, slice, transport_stream, uniform_frame,
};
use ocelli_codec::video::mpeg2::picture::Frame;
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{VideoCodec, VideoError, demux};

/// Opens a session over an elementary stream through F-241's demuxer.
fn open(stream: &[u8]) -> Result<Mpeg2Session, VideoError> {
    let table = demux(stream, VideoCodec::Mpeg2)?;
    Mpeg2Session::open(&table, stream)
}

/// Decodes `sample` and checks the frame is uniform at the values given.
fn expect(
    session: &mut Mpeg2Session,
    sample: usize,
    (y, cb, cr): (u8, u8, u8),
) -> Result<(), VideoError> {
    let mut out = empty_frame();
    session.decode_to(sample, &mut out)?;
    assert!(
        is_uniform(&out, y, cb, cr),
        "sample {sample} should be uniform {y}, {cb}, {cr}, got luma {:?}",
        out.y.first()
    );
    Ok(())
}

/// The values of the reorder test's picture shown at presentation position
/// n: luminance 10 * (n + 1), blue chrominance 128 + n and red 128 - n.
fn reorder_values(n: u8) -> (u8, u8, u8) {
    (10 * (n + 1), 128 + n, 128 - n)
}

/// 6.1.1.11's example pattern, I B B P B B P, in one group. The coded order
/// is I0 P3 B1 B2 P6 B4 B5, each picture's temporal_reference its display
/// position, 6.3.9, and every picture intra coded with the values of its
/// display position, so the reordering alone decides what each sample
/// shows.
fn reorder_stream() -> Vec<u8> {
    let coded = [
        (0u8, Kind::I),
        (3, Kind::P),
        (1, Kind::B),
        (2, Kind::B),
        (6, Kind::P),
        (4, Kind::B),
        (5, Kind::B),
    ];
    let mut stream = [sequence_header(&PROGRESSIVE), group(false, false)].concat();
    for (display, kind) in coded {
        let (y, cb, cr) = reorder_values(display);
        stream.extend(uniform_frame(u32::from(display), kind, y, cb, cr));
    }
    stream.extend(SEQUENCE_END);
    stream
}

/// 6.1.1.11: "the decoder shall display them in the order '1I', '2B',
/// '3B', '4P'". The table lists the samples in that order with the coded
/// position of each, and the session shows sample n as the picture
/// displayed n-th, never the n-th coded.
#[test]
fn an_i_b_b_p_pattern_displays_in_6_1_1_11_order() -> Result<(), VideoError> {
    let stream = reorder_stream();
    let table = demux(&stream, VideoCodec::Mpeg2)?;
    let coded: Vec<usize> = table
        .samples()
        .iter()
        .map(|sample| sample.decode_index)
        .collect();
    assert_eq!(coded, [0, 2, 3, 1, 5, 6, 4]);
    let mut session = Mpeg2Session::open(&table, &stream)?;
    assert_eq!(session.sample_count(), 7);
    for n in 0..7u8 {
        expect(&mut session, usize::from(n), reorder_values(n))?;
    }
    Ok(())
}

/// AC7's invariant: the frame returned for sample n is the same whatever
/// order the samples are asked for in, so a shuffled order with repeats,
/// backward steps and jumps returns each sample's own picture.
#[test]
fn decode_to_in_shuffled_order_returns_each_samples_own_picture() -> Result<(), VideoError> {
    let mut session = open(&reorder_stream())?;
    for n in [5u8, 2, 6, 0, 3, 1, 4, 4, 0, 6, 1, 5, 3, 2] {
        expect(&mut session, usize::from(n), reorder_values(n))?;
    }
    Ok(())
}

/// A temporal_reference order that 6.1.1.11's re-ordering cannot give is
/// refused by name. Coded I, P, B with temporal_reference 0, 1 and 2 would
/// display the B last, while 6.1.1.11 outputs a B-frame as it is decoded
/// and the P only at the next reference frame or the end, I B P.
#[test]
fn a_presentation_order_other_than_6_1_1_11_is_refused_by_name() {
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 10, 128, 128),
        uniform_frame(1, Kind::P, 20, 128, 128),
        uniform_frame(2, Kind::B, 30, 128, 128),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    assert_eq!(
        open(&stream).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 session",
            reason: "a presentation order other than the frame re-ordering of 6.1.1.11",
        })
    );
}

/// Table 8-8, printed p. 112: the f_code bounds follow the level the
/// session reads from profile_and_level_indication, Table 8-3, and hands
/// every picture, so a Main level stream, 0x48, refuses a forward
/// horizontal f_code of 9, one above Main's bound of 8, and a Low level
/// stream, 0x4A, one of 8, one above Low's bound of 7, each by name, while
/// a High level stream, 0x44, and a High-1440 level stream, 0x46, admit a
/// horizontal f_code of 9, their bound, and the P picture decodes and
/// copies the I picture it predicts from. The I picture before the P
/// picture gives it the forward reference 7.6.2.2's frame prediction
/// reads, so the f_code check is the check the refusal comes from and the
/// decode is a real one. The picture layer's bounds against hand built
/// `SequenceParams` are `mpeg2_refuse.rs`'s, so this test pins the
/// threading of the level from the sequence header through the session's
/// read of Table 8-3 to the picture's check.
#[test]
fn the_level_read_from_the_sequence_header_reaches_the_f_code_check() -> Result<(), VideoError> {
    for (profile_and_level, horizontal, reason) in [
        (
            0x48u8,
            9u32,
            Some("a horizontal f_code above 8 at the Main level, which Table 8-8 forbids"),
        ),
        (
            0x4A,
            8,
            Some("a horizontal f_code above 7 at the Low level, which Table 8-8 forbids"),
        ),
        // The High and High-1440 bounds are 9, so a horizontal f_code of
        // 9 is at the bound and the picture decodes.
        (0x44, 9, None),
        (0x46, 9, None),
    ] {
        // Main profile 100 at each level, Table 8-2 and Table 8-3, in a
        // 16 by 16 4:2:0 sequence inside every level's Table 8-11 bounds.
        let sequence = Sequence {
            profile_and_level,
            ..PROGRESSIVE
        };
        let stream = [
            sequence_header(&sequence),
            group(false, false),
            uniform_frame(0, Kind::I, 40, 128, 128),
            [
                // Forward f_codes horizontal and vertical, backward 15 15
                // as 6.3.10 requires of a P picture.
                picture_with_f_codes(1, Kind::P, Structure::Frame, false, [horizontal, 1, 15, 15]),
                slice(1, &format!("{SLICE_HEADER} {P_COPY}")),
            ]
            .concat(),
            SEQUENCE_END.to_vec(),
        ]
        .concat();
        let mut session = open(&stream)?;
        let mut out = empty_frame();
        match reason {
            Some(reason) => assert_eq!(
                session.decode_to(1, &mut out).err(),
                Some(VideoError::Malformed {
                    structure: "MPEG-2 video",
                    reason,
                }),
                "a forward horizontal f_code of {horizontal} is refused by the level's name"
            ),
            // The level admits the horizontal f_code, so the P picture
            // decodes and its zero vector copies the I picture's samples.
            None => expect(&mut session, 1, (40, 128, 128))?,
        }
    }
    Ok(())
}

/// 7.6.2: a P picture predicts from the most recently decoded reference
/// frame, and a B picture forward from the earlier of the two most recent
/// and backward from the later. Coded I0 P3 B1 B2 P4: I0 is uniform 50,
/// P3 is intra 90, B1 copies its forward reference, B2 its backward one,
/// and P4 copies its forward reference, each by the zero vector with no
/// residual, 7.6.8. So B1 shows I0's 50, B2 shows P3's 90, and P4, whose
/// most recent reference is P3, shows 90.
#[test]
fn b_frames_read_the_earlier_reference_forward_and_the_later_backward() -> Result<(), VideoError> {
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 50, 100, 150),
        uniform_frame(3, Kind::P, 90, 110, 140),
        coded_frame(1, Kind::B, B_FORWARD_COPY),
        coded_frame(2, Kind::B, B_BACKWARD_COPY),
        coded_frame(4, Kind::P, P_COPY),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    for (sample, values) in [
        (4, (90, 110, 140)),
        (1, (50, 100, 150)),
        (2, (90, 110, 140)),
        (0, (50, 100, 150)),
        (3, (90, 110, 140)),
        (1, (50, 100, 150)),
    ] {
        expect(&mut session, sample, values)?;
    }
    Ok(())
}

/// Plan item 1: an I-frame that follows a sequence header is a random
/// access point. Coded I0 (40), P1 with a corrupt slice, then a repeat
/// sequence header with no group header before I2 (80), then P3 copying
/// I2. P3 decodes from I2, so the corrupt P1 never reaches it, while P1
/// itself is refused.
#[test]
fn an_i_frame_after_a_mid_stream_sequence_header_is_a_random_access_point() -> Result<(), VideoError>
{
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        coded_frame(1, Kind::P, CORRUPT_MACROBLOCK),
        sequence_header(&PROGRESSIVE),
        uniform_frame(2, Kind::I, 80, 120, 130),
        coded_frame(3, Kind::P, P_COPY),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    expect(&mut session, 3, (80, 120, 130))?;
    let mut out = empty_frame();
    assert!(session.decode_to(1, &mut out).is_err());
    expect(&mut session, 2, (80, 120, 130))?;
    expect(&mut session, 0, (40, 128, 128))?;
    Ok(())
}

/// Plan item 1 names an I-frame that begins a group of pictures or follows
/// a sequence header, so an I-frame with neither is no random access
/// point, however intra it is. With P1 corrupt between I0 and an I2 that
/// has no header of its own, P3, which copies I2, decodes from I0 and is
/// refused with P1.
#[test]
fn an_i_frame_with_no_group_or_sequence_header_is_no_random_access_point() -> Result<(), VideoError>
{
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        coded_frame(1, Kind::P, CORRUPT_MACROBLOCK),
        uniform_frame(2, Kind::I, 80, 120, 130),
        coded_frame(3, Kind::P, P_COPY),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    assert!(session.decode_to(3, &mut out).is_err());
    assert!(session.decode_to(2, &mut out).is_err());
    assert!(out.y.is_empty(), "no refusal writes out");
    expect(&mut session, 0, (40, 128, 128))?;
    Ok(())
}

/// 6.3.8: closed_gop 1 says the first consecutive B-frames after the
/// group's first I-frame predict backward alone, and broken_link 1 that
/// their forward reference is not the one the encoder used. Either way
/// the session gives them no forward reference.
///
/// Group 1 is I0 (40) and P1 (70). Group 2 is I2 (100) at temporal
/// reference 2, then B3 at 0 copying backward and B4 at 1 copying
/// forward. Display is I0 P1 B3 B4 I2. B3 shows I2's 100. B4 would show
/// P1's 70 if it were given the earlier group's frame, and is refused by
/// the picture layer by name instead, whether the session reached it by
/// decoding through group 1 or started at I2.
#[test]
fn a_closed_or_broken_group_gives_its_leading_b_frames_no_forward_reference()
-> Result<(), VideoError> {
    for (closed_gop, broken_link) in [(true, false), (false, true)] {
        let stream = [
            sequence_header(&PROGRESSIVE),
            group(false, false),
            uniform_frame(0, Kind::I, 40, 128, 128),
            uniform_frame(1, Kind::P, 70, 128, 128),
            group(closed_gop, broken_link),
            uniform_frame(2, Kind::I, 100, 128, 128),
            coded_frame(0, Kind::B, B_BACKWARD_COPY),
            coded_frame(1, Kind::B, B_FORWARD_COPY),
            SEQUENCE_END.to_vec(),
        ]
        .concat();
        let forward_refused = Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a forward prediction without a forward reference, which 7.6.2 reads",
        });
        let mut session = open(&stream)?;
        expect(&mut session, 1, (70, 128, 128))?;
        expect(&mut session, 2, (100, 128, 128))?;
        let mut out = empty_frame();
        assert_eq!(
            session.decode_to(3, &mut out).err(),
            forward_refused,
            "closed_gop {closed_gop} broken_link {broken_link}, after group 1"
        );
        let mut fresh = open(&stream)?;
        assert_eq!(
            fresh.decode_to(3, &mut out).err(),
            forward_refused,
            "closed_gop {closed_gop} broken_link {broken_link}, from I2"
        );
        expect(&mut fresh, 2, (100, 128, 128))?;
    }
    Ok(())
}

/// An open group, closed_gop and broken_link 0: the leading B-frame's
/// forward reference is the last reference frame of the group before, so
/// a first request for it decodes from the earlier group's random access
/// point. B3 copies forward and shows P1's 70.
#[test]
fn an_open_groups_leading_b_frame_decodes_from_the_group_before() -> Result<(), VideoError> {
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        uniform_frame(1, Kind::P, 70, 128, 128),
        group(false, false),
        uniform_frame(1, Kind::I, 100, 128, 128),
        coded_frame(0, Kind::B, B_FORWARD_COPY),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    expect(&mut session, 2, (70, 128, 128))?;
    expect(&mut session, 3, (100, 128, 128))?;
    expect(&mut session, 2, (70, 128, 128))?;
    Ok(())
}

/// The plan's state table: a corrupt slice refuses its frame by name,
/// keeps the last good frame and resets the session to the next random
/// access point. I0 (40), P1 with a macroblock whose bits stop inside its
/// coded_block_pattern, `CORRUPT_MACROBLOCK`, then a sequence header and
/// group with I2 (80) and P3 copying
/// it. Each refusal leaves `out` holding the frame before it, and the
/// later group decodes.
#[test]
fn a_corrupt_picture_keeps_the_last_good_frame_and_recovers_at_the_next_random_access_point()
-> Result<(), VideoError> {
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        coded_frame(1, Kind::P, CORRUPT_MACROBLOCK),
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 80, 120, 130),
        coded_frame(1, Kind::P, P_COPY),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(0, &mut out)?;
    let good = out.clone();
    assert!(is_uniform(&good, 40, 128, 128));
    assert!(session.decode_to(1, &mut out).is_err());
    assert_eq!(out, good, "the refusal keeps the last good frame");
    session.decode_to(3, &mut out)?;
    assert!(is_uniform(&out, 80, 120, 130), "recovered at group 2");
    let recovered = out.clone();
    assert!(session.decode_to(1, &mut out).is_err(), "still refused");
    assert_eq!(
        out, recovered,
        "the repeat refusal keeps the frame before it"
    );
    session.decode_to(2, &mut out)?;
    assert!(is_uniform(&out, 80, 120, 130));
    Ok(())
}

/// A sample index past the table is refused by name and `out` is left as
/// it was.
#[test]
fn a_sample_past_the_table_is_refused_with_out_untouched() -> Result<(), VideoError> {
    let mut session = open(&reorder_stream())?;
    let mut out = empty_frame();
    session.decode_to(6, &mut out)?;
    let before = out.clone();
    for sample in [7, usize::MAX] {
        assert_eq!(
            session.decode_to(sample, &mut out).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 session",
                reason: "a sample index past the last sample of the table",
            })
        );
        assert_eq!(out, before);
    }
    Ok(())
}

/// The download of the matrix tests: entry 0 is 8, which 6.3.11 requires
/// of an intra matrix, entry 2 is 48, and every other entry is 16. 7.3.1
/// puts bitstream entry 2 at W[1][0], scan[0][1][0] of Figure 7-2.
fn download_with_entry_2_of_48() -> [u8; 64] {
    let mut download = [16u8; 64];
    if let Some(entry) = download.get_mut(0) {
        *entry = 8;
    }
    if let Some(entry) = download.get_mut(2) {
        *entry = 48;
    }
    download
}

/// The intra macroblock of the matrix tests, after a slice header of
/// quantiser_scale_code 00101 and extra_bit_slice 0: block 0 has DC size 0
/// and '011' '0' of Table B.14, run 1 and level +1, which places the
/// coefficient at zigzag position 2, row 1 column 0, then End of Block,
/// and the five other blocks are DC alone at 128.
fn matrix_macroblock(kind: Kind) -> String {
    let macroblock_type = match kind {
        Kind::I => "1",
        Kind::P | Kind::B => "00011",
    };
    format!("00101 0 1 {macroblock_type} 100 011 0 10 100 10 100 10 100 10 00 10 00 10")
}

/// The matrix test picture: q_scale_type 1, so quantiser_scale_code 5 is
/// quantiser_scale 5 by Table 7-6's non linear column, an optional quant
/// matrix extension, and `matrix_macroblock`'s slice.
fn matrix_picture(temporal_reference: u32, kind: Kind, extension: Option<&[u8; 64]>) -> Vec<u8> {
    [
        picture(temporal_reference, kind, Structure::Frame, true),
        extension.map(intra_matrix_extension).unwrap_or_default(),
        slice(1, &matrix_macroblock(kind)),
    ]
    .concat()
}

/// Rows 0 to 7 of block 0 under W[1][0] = 48. 7.4.2.3: F[1][0] =
/// 2 * 1 * 48 * 5 / 32 = 15, the block sum 1024 + 15 = 1039 is odd so
/// 7.4.4 changes nothing, and 7.5 gives f(y, x) = 128 + 1/4 times C(1)
/// times C(0) times 15 times cos((2y + 1) pi / 16), which is 128 + 2.65165
/// times cos((2y + 1) pi / 16):
/// 130.601, 130.205, 129.473, 128.517, 127.483, 126.527, 125.795 and
/// 125.399, the same across each row. This working is the picture tests',
/// `a_downloaded_matrix_is_zigzag_ordered_and_outlives_its_picture`.
const LOADED_ROWS: [u8; 8] = [131, 130, 129, 129, 127, 127, 126, 125];

/// Rows 0 to 7 of block 0 under the default W[1][0] = 16, 6.3.11:
/// F[1][0] = 2 * 1 * 16 * 5 / 32 = 5, and 7.5 gives 128 + 0.88388 *
/// cos((2y + 1) pi / 16), rounding to these.
const DEFAULT_ROWS: [u8; 8] = [129, 129, 128, 128, 128, 128, 127, 127];

/// Block 0's rows, columns 0 to 7 alike, against `rows`.
fn block_0_rows_are(frame: &Frame, rows: [u8; 8]) -> bool {
    (0..8)
        .all(|y| (0..8).all(|x| frame.y.get(y * frame.width + x).copied() == rows.get(y).copied()))
}

/// 6.3.11: every matrix resets to its default at a sequence_header_code.
/// The first sequence header downloads W[1][0] = 48 and I0 decodes under
/// it. A repeat sequence header with no download precedes P1, whose intra
/// macroblock then reads the default W[1][0] = 16. P1 is not a random
/// access point, so the session reaches it by decoding through I0 and the
/// sequence header between them.
#[test]
fn a_sequence_header_resets_the_matrices_on_the_way_through() -> Result<(), VideoError> {
    let loaded = Sequence {
        intra: Some(download_with_entry_2_of_48()),
        ..PROGRESSIVE
    };
    let stream = [
        sequence_header(&loaded),
        group(false, false),
        matrix_picture(0, Kind::I, None),
        sequence_header(&PROGRESSIVE),
        matrix_picture(1, Kind::P, None),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(0, &mut out)?;
    assert!(block_0_rows_are(&out, LOADED_ROWS), "I0 under W[1][0] = 48");
    session.decode_to(1, &mut out)?;
    assert!(
        block_0_rows_are(&out, DEFAULT_ROWS),
        "P1 after the reset, continued"
    );
    let mut fresh = open(&stream)?;
    fresh.decode_to(1, &mut out)?;
    assert!(
        block_0_rows_are(&out, DEFAULT_ROWS),
        "P1 after the reset, fresh"
    );
    Ok(())
}

/// Approach step 6: after a refused picture whose quant matrix extension
/// the session could not apply, nothing decodes until the next sequence
/// header resets the matrices. The mechanism is the random access rule:
/// plan item 1 with 6.3.11 makes a group header after a matrix change no
/// random access point, so a decode of a later frame starts at or before
/// the refused one and is refused with it.
///
/// I0 decodes under the default matrices. I1 begins a group and carries a
/// quant matrix extension downloading W[1][0] = 48, then a corrupt slice.
/// I2 begins a group with no extension, so 6.3.11 has it decode under the
/// matrix I1 downloaded: I2 is no random access point, its decode starts at
/// I1, and it is refused. I3 follows a sequence header, which resets every
/// matrix, and decodes under the defaults. A refused B-frame is not like
/// I1, because no frame predicts from it, so the session applies its
/// downloads from its headers and goes on, the broken link test below.
#[test]
fn a_refused_reference_frames_matrix_change_holds_until_the_next_sequence_header()
-> Result<(), VideoError> {
    let download = download_with_entry_2_of_48();
    let corrupt_with_matrix = [
        picture(0, Kind::I, Structure::Frame, true),
        intra_matrix_extension(&download),
        slice(1, &format!("{SLICE_HEADER} {CORRUPT_MACROBLOCK}")),
    ]
    .concat();
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        matrix_picture(0, Kind::I, None),
        group(false, false),
        corrupt_with_matrix,
        group(false, false),
        matrix_picture(0, Kind::I, None),
        sequence_header(&PROGRESSIVE),
        group(false, false),
        matrix_picture(0, Kind::I, None),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(0, &mut out)?;
    assert!(block_0_rows_are(&out, DEFAULT_ROWS));
    let kept = out.clone();
    assert!(session.decode_to(1, &mut out).is_err());
    assert!(session.decode_to(2, &mut out).is_err());
    assert_eq!(out, kept);
    session.decode_to(3, &mut out)?;
    assert!(block_0_rows_are(&out, DEFAULT_ROWS), "I3 under the reset");
    Ok(())
}

/// 6.3.11: a quant matrix extension's download replaces the matrix for
/// every later picture until a sequence header. I0 downloads W[1][0] = 48
/// and I1 begins a group with no extension of its own, so I1 decodes
/// under 48 even when it is the first sample asked for: a group header
/// after a matrix change is no random access point, and the session
/// starts at I0.
#[test]
fn a_matrix_download_carries_to_the_next_group() -> Result<(), VideoError> {
    let download = download_with_entry_2_of_48();
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        matrix_picture(0, Kind::I, Some(&download)),
        group(false, false),
        matrix_picture(0, Kind::I, None),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(1, &mut out)?;
    assert!(block_0_rows_are(&out, LOADED_ROWS));
    session.decode_to(0, &mut out)?;
    assert!(block_0_rows_are(&out, LOADED_ROWS));
    Ok(())
}

/// A stream whose second group opens with I2 and whose leading B-frame Bq
/// carries a quant matrix extension downloading W[1][0] = 48 and copies its
/// forward reference, then P3 with the matrix test's intra macroblock.
/// Group 1 is I0 (40) and P1 (70). Display is I0 P1 Bq I2 P3, so P3 is
/// sample 4. `broken_link` is the second group's.
fn matrix_b_stream(broken_link: bool) -> Vec<u8> {
    let download = download_with_entry_2_of_48();
    let carrying_b = [
        picture(0, Kind::B, Structure::Frame, false),
        intra_matrix_extension(&download),
        slice(1, &format!("{SLICE_HEADER} {B_FORWARD_COPY}")),
    ]
    .concat();
    [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        uniform_frame(1, Kind::P, 70, 128, 128),
        group(false, broken_link),
        uniform_frame(1, Kind::I, 100, 128, 128),
        carrying_b,
        matrix_picture(2, Kind::P, None),
        SEQUENCE_END.to_vec(),
    ]
    .concat()
}

/// Block 0's rows at column 0, the value 7.5 gives every column of a row.
fn block_0_rows(frame: &Frame) -> Vec<u8> {
    (0..8)
        .filter_map(|y| frame.y.get(y * frame.width).copied())
        .collect()
}

/// 6.3.11: a B-frame's quant matrix extension changes the matrices of every
/// later picture. A fresh request for P3 starts at I2, the latest random
/// access point at or before it, and passes Bq. Bq predicts forward from
/// P1, which a start at I2 does not hold, so Bq cannot decode, and the
/// session reads its quant matrix extension from its headers and applies
/// the download: P3 gives the rows of W[1][0] = 48. Bq's own sample, asked
/// for next from that state, starts again at I0, the latest random access
/// point at or before P1, and shows P1's 70 by its forward copy. P3 asked
/// for again resumes after Bq and gives the same rows.
#[test]
fn an_open_groups_matrix_carrying_b_frames_download_applies_from_its_headers()
-> Result<(), VideoError> {
    let stream = matrix_b_stream(false);
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(4, &mut out)?;
    assert_eq!(
        block_0_rows(&out),
        LOADED_ROWS,
        "P3 from I2, Bq's download from its headers"
    );
    expect(&mut session, 2, (70, 128, 128))?;
    session.decode_to(4, &mut out)?;
    assert_eq!(
        block_0_rows(&out),
        LOADED_ROWS,
        "P3 resumed after Bq decoded"
    );
    Ok(())
}

/// Bq itself, asked for first. Bq is Table B.4's Forward, Not Coded with
/// the zero vector, so 7.6.3 and 7.6.8 give it its forward reference's
/// samples with no residual: P1's uniform 70, 128 and 128. Its forward
/// reference is P1, so its decode starts at I0, the latest random access
/// point at or before P1.
#[test]
fn a_matrix_carrying_b_frame_asked_for_first_shows_its_forward_reference() -> Result<(), VideoError>
{
    let mut session = open(&matrix_b_stream(false))?;
    expect(&mut session, 2, (70, 128, 128))
}

/// N1 of the review: with broken_link 1 the leading Bq has no forward
/// reference, 6.3.8, so Bq, which predicts forward, is refused by name. No
/// frame predicts from a B-frame and 6.3.11 keeps its download for every
/// later picture, so the session applies Bq's quant matrix extension from
/// its headers and P3 decodes under W[1][0] = 48, never under the default
/// W[1][0] = 16 that a lost download would leave, and is not refused until
/// the next sequence header.
#[test]
fn a_refused_b_frames_matrix_download_still_applies() -> Result<(), VideoError> {
    let stream = matrix_b_stream(true);
    let forward_refused = Some(VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a forward prediction without a forward reference, which 7.6.2 reads",
    });
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    session.decode_to(4, &mut out)?;
    assert_eq!(
        block_0_rows(&out),
        LOADED_ROWS,
        "P3 after Bq's download, fresh"
    );
    let mut session = open(&stream)?;
    assert_eq!(session.decode_to(2, &mut out).err(), forward_refused);
    session.decode_to(4, &mut out)?;
    assert_eq!(block_0_rows(&out), LOADED_ROWS, "P3 after Bq was refused");
    Ok(())
}

/// The bits of a field picture's one macroblock row: the slice header and
/// one macroblock.
fn field_slice(bits: &str) -> Vec<u8> {
    slice(1, &format!("{SLICE_HEADER} {bits}"))
}

/// A frame picture of the interlaced 16 by 32 sequence, two macroblock
/// rows, each a uniform intra macroblock.
fn interlaced_frame(temporal_reference: u32, kind: Kind, y: u8) -> Vec<u8> {
    let macroblock = format!("{SLICE_HEADER} {}", intra_macroblock(kind, y, 128, 128));
    [
        picture(temporal_reference, kind, Structure::Frame, false),
        slice(1, &macroblock),
        slice(2, &macroblock),
    ]
    .concat()
}

/// A field picture whose one macroblock is `bits`.
fn field(temporal_reference: u32, kind: Kind, structure: Structure, bits: &str) -> Vec<u8> {
    [
        picture(temporal_reference, kind, structure, false),
        field_slice(bits),
    ]
    .concat()
}

/// Field-based prediction in a field picture, Table 6-18's
/// field_motion_type '01', with motion_vertical_field_select `select`, 0
/// the top reference field and 1 the bottom, and the zero vector of two
/// motion_code '1', no residual. `macroblock_type` is Table B.3's '001',
/// MC Not Coded, in a P field, or Table B.4's '0010', Forward Not Coded,
/// in a B field.
fn field_copy(macroblock_type: &str, select: u8) -> String {
    format!("1 {macroblock_type} 01 {select} 1 1")
}

/// Every line of the parity given holds `value` in the luminance plane:
/// frame lines 2 l for the top field and 2 l + 1 for the bottom, 6.1.1.3.
fn field_lines_are(frame: &Frame, bottom: bool, value: u8) -> bool {
    !frame.y.is_empty()
        && frame
            .y
            .chunks(frame.width.max(1))
            .enumerate()
            .filter(|(line, _)| (line % 2 == 1) == bottom)
            .all(|(_, row)| row.iter().all(|&sample| sample == value))
}

/// A field-pair group through MP4, where a sample is one coded frame,
/// 6.1.1.4. The stream opens with an interlaced I frame picture, uniform
/// 60, so one sequence carries frame and field pictures alike.
///
/// Group 2: coded frame 1 is an I top field, intra 90, and a P bottom
/// field, intra 100, the I-frame of 6.1.1.4 whose P second field reads
/// nothing earlier. Coded frame 2 is a P pair at temporal_reference 2: its
/// top field intra 200, its bottom field copying the bottom reference
/// field, which 7.6.2.1 makes the bottom field of coded frame 1, 100.
/// Coded frame 3 is a B pair at temporal_reference 1: its top field copies
/// the top field of its forward reference, coded frame 1, 90, and its
/// bottom field is intra 150. Display is 0, 1, 3, 2, as 6.1.1.11 gives.
/// A pair shows as one frame, its two fields woven, plan item 3.
#[test]
fn a_field_pair_group_decodes_each_pair_as_one_frame() -> Result<(), VideoError> {
    let (samples, presentation) = field_group();
    let file = mp4(&samples, &presentation);
    let table = demux(&file, VideoCodec::Mpeg2)?;
    assert_eq!(table.samples().len(), 4, "a pair is one sample");
    let mut session = Mpeg2Session::open(&table, &file)?;
    let expected = [(60, 60), (90, 100), (90, 150), (200, 100)];
    for sample in [3usize, 0, 2, 1, 3, 2, 0] {
        let mut out = empty_frame();
        session.decode_to(sample, &mut out)?;
        let (top, bottom) = expected.get(sample).copied().unwrap_or((0, 0));
        assert_eq!((out.width, out.height), (16, 32));
        assert!(
            field_lines_are(&out, false, top),
            "sample {sample} top field"
        );
        assert!(
            field_lines_are(&out, true, bottom),
            "sample {sample} bottom field"
        );
    }
    Ok(())
}

/// The samples of the field-pair group test in coded order, one coded
/// frame each, with the presentation position of each.
fn field_group() -> (Vec<Vec<u8>>, [usize; 4]) {
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [
            group(false, false),
            field(
                0,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 90, 128, 128),
            ),
            field(
                0,
                Kind::P,
                Structure::Bottom,
                &intra_macroblock(Kind::P, 100, 128, 128),
            ),
        ]
        .concat(),
        [
            field(
                2,
                Kind::P,
                Structure::Top,
                &intra_macroblock(Kind::P, 200, 128, 128),
            ),
            field(2, Kind::P, Structure::Bottom, &field_copy("001", 1)),
        ]
        .concat(),
        [
            field(1, Kind::B, Structure::Top, &field_copy("0010", 0)),
            field(
                1,
                Kind::B,
                Structure::Bottom,
                &intra_macroblock(Kind::B, 150, 128, 128),
            ),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    (samples, [0, 1, 3, 2])
}

/// AC7 through every container the demuxer reads: the field-pair group as
/// an elementary stream, a program stream, a bare PES stream and a
/// transport stream gives the hand-built MP4's sample table, each sample
/// one coded frame of the same bytes in the same coded position, and the
/// same frames. The splitter pairs the two field pictures of a coded frame
/// into one access unit, 6.1.1.4.1.
#[test]
fn a_field_pair_group_gives_one_table_and_one_set_of_frames_in_every_container()
-> Result<(), VideoError> {
    let (samples, presentation) = field_group();
    let reference_file = mp4(&samples, &presentation);
    let reference = demux(&reference_file, VideoCodec::Mpeg2)?;
    let mut reference_session = Mpeg2Session::open(&reference, &reference_file)?;
    let mut frames = Vec::new();
    for sample in 0..4 {
        let mut out = empty_frame();
        reference_session.decode_to(sample, &mut out)?;
        frames.push(out);
    }
    for (name, file) in [
        ("elementary stream", samples.concat()),
        ("program stream", program_stream(&samples)),
        ("bare PES", bare_pes(&samples)),
        (
            "transport stream",
            transport_stream(&samples, &presentation),
        ),
    ] {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        assert_eq!(table.samples().len(), 4, "{name}");
        assert!(table.codec_config().interlaced, "{name}");
        for (sample, expected) in table.samples().iter().zip(reference.samples()) {
            assert_eq!(sample.decode_index, expected.decode_index, "{name}");
            assert_eq!(
                table.sample_data(&file, sample),
                reference.sample_data(&reference_file, expected),
                "{name} sample bytes"
            );
        }
        let mut session = Mpeg2Session::open(&table, &file)?;
        for sample in [2usize, 0, 3, 1] {
            let mut out = empty_frame();
            session.decode_to(sample, &mut out)?;
            assert_eq!(Some(&out), frames.get(sample), "{name} sample {sample}");
        }
    }
    Ok(())
}

/// The MP4 path describes the stream from its first sample through the
/// same splitter, so a first sample that is a field pair opens. One
/// holding two fields of one parity opens too, and its second field is
/// refused by name when it is decoded, 6.1.1.4.1, where the elementary
/// stream splits the two into lone fields. A first sample holding a lone
/// field opens, and the session refuses that sample alone.
#[test]
fn a_field_pair_first_sample_opens_and_a_same_parity_one_is_refused() -> Result<(), VideoError> {
    let top = || {
        field(
            0,
            Kind::I,
            Structure::Top,
            &intra_macroblock(Kind::I, 90, 128, 128),
        )
    };
    let bottom = || {
        field(
            0,
            Kind::I,
            Structure::Bottom,
            &intra_macroblock(Kind::I, 100, 128, 128),
        )
    };
    let opening = [sequence_header(&INTERLACED), group(true, false)].concat();
    let pair = [opening.clone(), top(), bottom(), SEQUENCE_END.to_vec()].concat();
    let file = mp4(std::slice::from_ref(&pair), &[0]);
    let table = demux(&file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &file)?;
    let mut out = empty_frame();
    session.decode_to(0, &mut out)?;
    assert!(field_lines_are(&out, false, 90));
    assert!(field_lines_are(&out, true, 100));
    // Two top fields are no pair, 6.1.1.4.1. An MP4 sample holding both
    // opens, and the picture layer refuses the second by name. The
    // elementary stream splits them into two lone fields, which both carry
    // temporal_reference 0, so two coded frames claim one display position,
    // 6.3.9, and the demuxer refuses the stream for it.
    let twice = [opening.clone(), top(), top(), SEQUENCE_END.to_vec()].concat();
    let twice_file = mp4(std::slice::from_ref(&twice), &[0]);
    let table = demux(&twice_file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &twice_file)?;
    let kept = out.clone();
    assert_eq!(
        session.decode_to(0, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a second field picture of its first field's parity, which 6.1.1.4.1 and 6.3.10 forbid",
        })
    );
    assert_eq!(out, kept);
    assert_eq!(
        demux(&twice, VideoCodec::Mpeg2).err(),
        Some(VideoError::DuplicatePresentationTime { pts: 0 })
    );
    let lone = [opening, top(), SEQUENCE_END.to_vec()].concat();
    let lone_file = mp4(std::slice::from_ref(&lone), &[0]);
    let table = demux(&lone_file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &lone_file)?;
    assert_eq!(session.decode_to(0, &mut out).err(), Some(lone_refusal()));
    Ok(())
}

/// The session's refusal of a sample that holds one field picture alone.
fn lone_refusal() -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 session",
        reason: "a lone first field picture, an incomplete coded frame, which 6.1.1.4.1 forbids",
    }
}

/// 6.1.1.4.1: field pictures occur in pairs. A lone field, here an I top
/// field that a group header follows, is a sample of its own in every
/// container the demuxer reads, so the stream still opens. The session
/// refuses that sample alone as an incomplete coded frame, keeping the
/// frame before it, and the pair after it decodes, 91 and 101.
#[test]
fn a_lone_field_is_its_own_refused_sample_in_every_container() -> Result<(), VideoError> {
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [
            group(true, false),
            field(
                0,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 90, 128, 128),
            ),
        ]
        .concat(),
        [
            group(true, false),
            field(
                0,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 91, 128, 128),
            ),
            field(
                0,
                Kind::I,
                Structure::Bottom,
                &intra_macroblock(Kind::I, 101, 128, 128),
            ),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    let presentation = [0, 1, 2];
    for (name, file) in [
        ("elementary stream", samples.concat()),
        ("program stream", program_stream(&samples)),
        ("bare PES", bare_pes(&samples)),
        (
            "transport stream",
            transport_stream(&samples, &presentation),
        ),
        ("MP4", mp4(&samples, &presentation)),
    ] {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        assert_eq!(table.samples().len(), 3, "{name}");
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        session.decode_to(0, &mut out)?;
        let kept = out.clone();
        assert_eq!(
            session.decode_to(1, &mut out).err(),
            Some(lone_refusal()),
            "{name}"
        );
        assert_eq!(out, kept, "{name}");
        session.decode_to(2, &mut out)?;
        assert!(field_lines_are(&out, false, 91), "{name}");
        assert!(field_lines_are(&out, true, 101), "{name}");
    }
    Ok(())
}

/// The samples of a stream that lost one field: an I frame picture,
/// uniform 60, the lone I field `lone` at temporal_reference 1, intra 90,
/// an I top and bottom pair at temporal_reference 2, intra 91 and 101,
/// and a closed group's I frame picture, uniform 70. No header comes
/// between the lone field and the pair, so the splitter itself decides
/// that the pair's top field is no second field of the lone one.
fn lost_field_samples(lone: Structure) -> Vec<Vec<u8>> {
    vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        field(1, Kind::I, lone, &intra_macroblock(Kind::I, 90, 128, 128)),
        [
            field(
                2,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 91, 128, 128),
            ),
            field(
                2,
                Kind::I,
                Structure::Bottom,
                &intra_macroblock(Kind::I, 101, 128, 128),
            ),
        ]
        .concat(),
        [
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ]
}

/// A stream that lost one field splits round it in every container the
/// demuxer reads, 6.1.1.4. A top field that the next pair's top field
/// follows lost its bottom field, because 6.1.1.4.1 makes a second field
/// the other parity. A bottom field that the next pair's top field follows
/// at low_delay 0 lost its top field, because 6.3.9's simple specification
/// gives a pair one temporal_reference and these carry 1 and 2. Either way
/// the lone field is its own sample, refused as an incomplete coded frame
/// with `out` kept. The pair after it is reached only through it from the
/// random access point before it, plan item 1, so it is refused by the same
/// name, and the next random access point's frame decodes, 70.
#[test]
fn a_stream_that_lost_one_field_splits_round_it_in_every_container() -> Result<(), VideoError> {
    for lone in [Structure::Top, Structure::Bottom] {
        let samples = lost_field_samples(lone);
        let presentation = [0, 1, 2, 3];
        for (name, file) in [
            ("elementary stream", samples.concat()),
            ("program stream", program_stream(&samples)),
            ("bare PES", bare_pes(&samples)),
            (
                "transport stream",
                transport_stream(&samples, &presentation),
            ),
            ("MP4", mp4(&samples, &presentation)),
        ] {
            let table = demux(&file, VideoCodec::Mpeg2)?;
            assert_eq!(table.samples().len(), 4, "{name} {lone:?}");
            for (sample, expected) in table.samples().iter().zip(&samples) {
                assert_eq!(
                    table.sample_data(&file, sample),
                    Some(expected.as_slice()),
                    "{name} {lone:?} sample bytes"
                );
            }
            let mut session = Mpeg2Session::open(&table, &file)?;
            let mut out = empty_frame();
            session.decode_to(0, &mut out)?;
            assert!(is_uniform(&out, 60, 128, 128), "{name} {lone:?}");
            let kept = out.clone();
            for sample in [1, 2] {
                assert_eq!(
                    session.decode_to(sample, &mut out).err(),
                    Some(lone_refusal()),
                    "{name} {lone:?} sample {sample}"
                );
                assert_eq!(out, kept, "{name} {lone:?} sample {sample}");
            }
            session.decode_to(3, &mut out)?;
            assert!(is_uniform(&out, 70, 128, 128), "{name} {lone:?}");
        }
    }
    Ok(())
}

/// A picture header and its picture coding extension, split at the
/// extension's 0x000001 prefix.
fn header_and_extension(temporal_reference: u32, kind: Kind) -> (Vec<u8>, Vec<u8>) {
    let whole = picture(temporal_reference, kind, Structure::Frame, false);
    let at = whole
        .windows(4)
        .skip(1)
        .position(|window| window == [0, 0, 1, 0xB5])
        .map_or(whole.len(), |position| position + 1);
    let (header, extension) = whole.split_at(at);
    (header.to_vec(), extension.to_vec())
}

/// The samples of the 6.3.1 test in coded order. An I frame picture,
/// uniform 60, a P frame picture at temporal_reference 2, intra 80, then
/// at temporal_reference 1 a B frame picture, intra 90, or a lone B top
/// field when `lone` is set. Then a P picture header at temporal_reference
/// 3 with `after` after it, and, unless the stream ends there, a sequence
/// header's I frame picture, uniform 70. The coded order is I0 P2 B1 P3
/// I0, which 6.1.1.11 displays as I0 B1 P2 P3 I0, samples 0 to 4.
fn coding_extension_samples(lone: bool, after: &[u8], ends: bool) -> Vec<Vec<u8>> {
    let (header, _) = header_and_extension(3, Kind::P);
    let b = if lone {
        field(
            1,
            Kind::B,
            Structure::Top,
            &intra_macroblock(Kind::B, 90, 128, 128),
        )
    } else {
        interlaced_frame(1, Kind::B, 90)
    };
    let mut samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        interlaced_frame(2, Kind::P, 80),
        b,
        [header.as_slice(), after].concat(),
    ];
    if !ends {
        samples.push(
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 70),
                SEQUENCE_END.to_vec(),
            ]
            .concat(),
        );
    }
    samples
}

/// 6.3.1: "each picture_header() shall be followed immediately by a
/// picture_coding_extension()". A picture header that user data, a slice,
/// a quant matrix extension or the end of the stream follows instead is a
/// sample of its own in every container, after a frame picture and after a
/// lone field alike, and the stream opens. The picture layer refuses that
/// sample by name when it is decoded, with `out` kept, the sample before it
/// decodes, or is refused as a lone field, and the next random access
/// point decodes, 70. The B-frame between is passed over on the way, so
/// the refused sample is decoded from the I-frame and P-frame before it.
#[test]
fn a_picture_header_with_no_coding_extension_is_its_own_refused_sample() -> Result<(), VideoError> {
    let picture_layer = |reason: &'static str| VideoError::Malformed {
        structure: "MPEG-2 video",
        reason,
    };
    let (_, extension) = header_and_extension(3, Kind::P);
    let p3 = interlaced_frame(3, Kind::P, 100);
    let slices = p3
        .get(picture(3, Kind::P, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let user_data = vec![0x00, 0x00, 0x01, 0xB2, 0x55];
    let cases = [
        (
            "user data",
            [user_data.as_slice(), &extension, &slices].concat(),
            false,
            picture_layer("no picture coding extension where the specification requires one"),
        ),
        (
            "a slice",
            slices.clone(),
            false,
            picture_layer("no picture coding extension where the specification requires one"),
        ),
        (
            "a quant matrix extension",
            [
                intra_matrix_extension(&download_with_entry_2_of_48()),
                extension.clone(),
                slices.clone(),
            ]
            .concat(),
            false,
            picture_layer("an extension whose identifier is not the picture coding extension"),
        ),
        (
            "the end of the stream",
            Vec::new(),
            true,
            VideoError::Truncated {
                structure: "MPEG-2 video",
            },
        ),
    ];
    for (case, after, ends, refused) in cases {
        for lone in [false, true] {
            let samples = coding_extension_samples(lone, &after, ends);
            // The presentation position of each sample in coded order.
            let presentation: Vec<usize> =
                [0, 2, 1, 3, 4].into_iter().take(samples.len()).collect();
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
                (
                    "transport stream",
                    transport_stream(&samples, &presentation),
                ),
                ("MP4", mp4(&samples, &presentation)),
            ] {
                let at = format!("{case}, lone {lone}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                for sample in table.samples() {
                    assert_eq!(
                        table.sample_data(&file, sample),
                        samples.get(sample.decode_index).map(Vec::as_slice),
                        "{at} sample bytes"
                    );
                }
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                if lone {
                    assert_eq!(
                        session.decode_to(1, &mut out).err(),
                        Some(lone_refusal()),
                        "{at}"
                    );
                } else {
                    session.decode_to(1, &mut out)?;
                    assert!(is_uniform(&out, 90, 128, 128), "{at}");
                }
                session.decode_to(0, &mut out)?;
                assert!(is_uniform(&out, 60, 128, 128), "{at}");
                let kept = out.clone();
                assert_eq!(session.decode_to(3, &mut out).err(), Some(refused), "{at}");
                assert_eq!(out, kept, "{at}");
                if !ends {
                    session.decode_to(4, &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// A P picture header, 6.2.3, at temporal_reference 1 with the
/// picture_coding_type, full_pel_forward_vector and forward_f_code bits
/// given, vbv_delay 0 and no extra_bit_picture.
fn p_header(coding_type: &str, full_pel: &str, f_code: &str) -> Vec<u8> {
    let bits = format!("0000000001 {coding_type} {:016b} {full_pel} {f_code} 0", 0);
    [[0x00, 0x00, 0x01, 0x00].as_slice(), &packed(&bits)].concat()
}

/// The five containers the demuxer reads, each built from `samples` in
/// coded order with the presentation position of each.
fn every_container(samples: &[Vec<u8>], presentation: &[usize]) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("elementary stream", samples.concat()),
        ("program stream", program_stream(samples)),
        ("bare PES", bare_pes(samples)),
        ("transport stream", transport_stream(samples, presentation)),
        ("MP4", mp4(samples, presentation)),
    ]
}

/// A picture whose picture header or picture coding extension cannot be
/// read is still a sample, and the stream opens. Its sample is refused by
/// name with `out` kept, the P-frame decoded through it is refused with
/// the same name, plan item 1, and the next random access point decodes,
/// 70. The sample's start code is followed by the next sample's sequence
/// header, so the stream did not end there, and each name says what the
/// next start code cut or what 6.3.9 forbids:
/// - a picture header cut 3 bytes in, before its vbv_delay ends
/// - a picture coding extension cut 2 bytes in, inside its f_code values
/// - picture_coding_type 000, which Table 6-12 marks forbidden, and 101,
///   which it reserves, each named as the table names it
/// - picture_coding_type 000 on a group's first frame, whose kind 6.1.1.7's
///   I-frame rule then cannot check, so the group still opens
/// - picture_coding_type 100, which Table 6-12 says shall not be used
/// - full_pel_forward_vector 1, which 6.3.9 requires to be 0
/// - forward_f_code 110, which 6.3.9 requires to be 111
/// - a picture header that a header follows, with no coding extension
/// - a picture header and coding extension with no slice, where 6.2.3.7's
///   picture_data() holds at least one slice()
/// - a quant matrix extension, 6.2.3.2, cut 12 bytes in, inside its
///   intra_quantiser_matrix download
/// - a slice whose last 2 bytes are cut, ended by the next sample's start
///   code, and the same slice ended by a sequence_end_code inside its own
///   sample, which get one name
/// - a picture coding extension cut right after its 00 00 01 B5, named as
///   the one cut 2 bytes in
#[test]
fn an_unreadable_picture_is_its_own_refused_sample() -> Result<(), VideoError> {
    let video = |reason: &'static str| VideoError::Malformed {
        structure: "MPEG-2 video",
        reason,
    };
    let (header, extension) = header_and_extension(1, Kind::P);
    let slices = interlaced_frame(1, Kind::P, 100)
        .get(picture(1, Kind::P, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let body = [extension.as_slice(), &slices].concat();
    let whole = interlaced_frame(1, Kind::P, 100);
    let cut_slice = whole
        .get(..whole.len().saturating_sub(2))
        .unwrap_or_default()
        .to_vec();
    let cut_header = p_header("010", "0", "111")
        .get(..7)
        .unwrap_or_default()
        .to_vec();
    let cut_extension = [header.as_slice(), extension.get(..6).unwrap_or_default()].concat();
    let cases = [
        (
            "a picture header cut short",
            cut_header,
            video("a picture header that a start code cuts short"),
        ),
        (
            "a picture coding extension cut short",
            cut_extension,
            video("a picture coding extension that a start code cuts short"),
        ),
        (
            "picture_coding_type 000",
            [p_header("000", "0", "111"), body.clone()].concat(),
            video("a forbidden picture_coding_type"),
        ),
        (
            "picture_coding_type 000 at a group's start",
            [
                group(false, false),
                p_header("000", "0", "111"),
                body.clone(),
            ]
            .concat(),
            video("a forbidden picture_coding_type"),
        ),
        (
            "picture_coding_type 101",
            [p_header("101", "0", "111"), body.clone()].concat(),
            video("a reserved picture_coding_type"),
        ),
        (
            "picture_coding_type 100",
            [p_header("100", "0", "111"), body.clone()].concat(),
            video("a picture_coding_type of 100, which the specification forbids"),
        ),
        (
            "full_pel_forward_vector 1",
            [p_header("010", "1", "111"), body.clone()].concat(),
            video("a full_pel_forward_vector of one, which shall be zero"),
        ),
        (
            "forward_f_code 110",
            [p_header("010", "0", "110"), body.clone()].concat(),
            video("a forward_f_code, which shall be 111"),
        ),
        (
            "a header after a picture header",
            header.clone(),
            video("no picture coding extension where the specification requires one"),
        ),
        (
            "no slice",
            picture(1, Kind::P, Structure::Frame, false),
            video("a picture with no slice, which 6.2.3.7's picture_data forbids"),
        ),
        (
            "a picture coding extension cut after its start code",
            [header.as_slice(), &[0x00, 0x00, 0x01, 0xB5]].concat(),
            video("a picture coding extension that a start code cuts short"),
        ),
        (
            "a quant matrix extension cut short",
            [
                header.as_slice(),
                &extension,
                intra_matrix_extension(&download_with_entry_2_of_48())
                    .get(..12)
                    .unwrap_or_default(),
            ]
            .concat(),
            video("a quant matrix extension that a start code cuts short"),
        ),
        (
            "a slice cut short by the next sample",
            cut_slice.clone(),
            video("a slice cut short before its end"),
        ),
        (
            "a slice cut short by a sequence_end_code in its sample",
            [cut_slice.as_slice(), &SEQUENCE_END].concat(),
            video("a slice cut short before its end"),
        ),
    ];
    for (case, broken, refused) in cases {
        let samples = vec![
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 60),
            ]
            .concat(),
            broken,
            interlaced_frame(2, Kind::P, 85),
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 70),
                SEQUENCE_END.to_vec(),
            ]
            .concat(),
        ];
        for (name, file) in every_container(&samples, &[0, 1, 2, 3]) {
            let at = format!("{case}, {name}");
            let table = demux(&file, VideoCodec::Mpeg2)?;
            assert_eq!(table.samples().len(), 4, "{at}");
            for sample in table.samples() {
                assert_eq!(
                    table.sample_data(&file, sample),
                    samples.get(sample.decode_index).map(Vec::as_slice),
                    "{at} sample bytes"
                );
            }
            let mut session = Mpeg2Session::open(&table, &file)?;
            let mut out = empty_frame();
            session.decode_to(0, &mut out)?;
            assert!(is_uniform(&out, 60, 128, 128), "{at}");
            let kept = out.clone();
            for sample in [1, 2] {
                assert_eq!(
                    session.decode_to(sample, &mut out).err(),
                    Some(refused),
                    "{at} sample {sample}"
                );
                assert_eq!(out, kept, "{at} sample {sample}");
            }
            session.decode_to(3, &mut out)?;
            assert!(is_uniform(&out, 70, 128, 128), "{at}");
        }
    }
    Ok(())
}

/// A sample whose picture_coding_type is unknown may have been a B-frame.
/// 6.1.1.11 outputs a B-frame as it is decoded, so a table that shows it
/// next opens: coded I0 P2 X1, X a picture header of reserved
/// picture_coding_type 101 at temporal_reference 1, displays I0 X1 P2. X1
/// is refused by name, P2 decodes, 80, and so does the next sequence
/// header's I-frame, 70.
#[test]
fn an_unknown_frame_the_table_shows_next_is_ordered_as_a_b_frame() -> Result<(), VideoError> {
    let (_, extension) = header_and_extension(1, Kind::B);
    let slices = interlaced_frame(1, Kind::B, 90)
        .get(picture(1, Kind::B, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        interlaced_frame(2, Kind::P, 80),
        [p_header("101", "0", "111"), extension, slices].concat(),
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    for (name, file) in every_container(&samples, &[0, 2, 1, 3]) {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        assert_eq!(
            session.decode_to(1, &mut out).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a reserved picture_coding_type",
            }),
            "{name}"
        );
        session.decode_to(2, &mut out)?;
        assert!(is_uniform(&out, 80, 128, 128), "{name}");
        session.decode_to(3, &mut out)?;
        assert!(is_uniform(&out, 70, 128, 128), "{name}");
    }
    Ok(())
}

/// What a sample of the short-header tests decodes to: a uniform luma
/// value, a refusal of the short header itself, or the refusal of a frame
/// whose display position the short header leaves unknown.
#[derive(Clone, Copy)]
enum Shows {
    Luma(u8),
    ShortHeader,
    PositionUnknown,
}

/// A picture header too short for its temporal_reference, here one byte of
/// it, X, never takes a value its group's known counts leave open, so a
/// frame lost mid-group cannot shift the frames above its gap: X takes a
/// count past its group's highest known one instead. While a group holds
/// any stand-in the zero anchor of 6.3.9 is never trusted, headed or not,
/// because a stand-in coded before a known reference of its group cannot
/// display past that reference, 6.1.1.11, so its count could truly sit
/// below zero, and the marking starts from the group's lowest known count
/// minus the stand-ins, which every known count sits above. Every known
/// frame of a group that holds a stand-in is therefore refused by name,
/// "a frame whose display position an unreadable picture header leaves
/// unknown", in I0 P3 B1 B2 X, in I0 P3 X B1 B2, in I0 P3 X B2 and in
/// I0 P4 X B2 alike, and only a group with no stand-in decodes every
/// frame at its own index: the same stream without X decodes I0, B1, B2
/// and P3 at 0, 1, 2 and 3. X is refused as `Truncated` when the end of
/// the stream cuts it and "a picture header that a start code cuts short"
/// otherwise, and the next group's I-frame decodes, 70.
#[test]
fn a_picture_header_too_short_for_temporal_reference_fills_no_gap() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let i0 = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 60),
    ]
    .concat();
    let (p3, p4) = (
        interlaced_frame(3, Kind::P, 80),
        interlaced_frame(4, Kind::P, 85),
    );
    let (b1, b2) = (
        interlaced_frame(1, Kind::B, 90),
        interlaced_frame(2, Kind::B, 95),
    );
    let next = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 70),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    use Shows::{Luma, PositionUnknown, ShortHeader};
    let cases = [
        (
            "I0 P3 B1 B2 X",
            vec![
                i0.clone(),
                p3.clone(),
                b1.clone(),
                b2.clone(),
                short.clone(),
            ],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 P3 X B1 B2",
            vec![
                i0.clone(),
                p3.clone(),
                short.clone(),
                b1.clone(),
                b2.clone(),
            ],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 P3 X B2",
            vec![i0.clone(), p3.clone(), short.clone(), b2.clone()],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 P4 X B2",
            vec![i0.clone(), p4.clone(), short.clone(), b2.clone()],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 P3 B1 B2, the control",
            vec![i0, p3, b1, b2],
            vec![Luma(60), Luma(90), Luma(95), Luma(80)],
        ),
    ];
    for (case, coded, shows) in cases {
        for ends in [true, false] {
            let mut samples = coded.clone();
            if !ends {
                samples.push(next.clone());
            }
            let x_last = coded.last() == Some(&short);
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
            ] {
                let at = format!("{case}, ends {ends}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                for (sample, shown) in shows.iter().enumerate() {
                    let kept = out.clone();
                    let decoded = session.decode_to(sample, &mut out);
                    let refused = match shown {
                        Luma(value) => {
                            assert_eq!(decoded.err(), None, "{at} sample {sample}");
                            assert!(is_uniform(&out, *value, 128, 128), "{at} sample {sample}");
                            continue;
                        }
                        ShortHeader if ends && x_last => VideoError::Truncated {
                            structure: "MPEG-2 video",
                        },
                        ShortHeader => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a picture header that a start code cuts short",
                        },
                        PositionUnknown => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a frame whose display position an unreadable picture header leaves unknown",
                        },
                    };
                    assert_eq!(decoded.err(), Some(refused), "{at} sample {sample}");
                    assert_eq!(out, kept, "{at} sample {sample}");
                }
                if !ends {
                    session.decode_to(shows.len(), &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// The pass 8 review's probe: a sequence header, a group header, then
/// coded I0 P3 B1 with B2 lost, then X, a picture header cut short.
/// B-frame thinning and a lost PES packet lose a frame mid-group like
/// this, and the gap the loss leaves is one the syntax cannot tell from a
/// real one, so X never fills it: X takes a count past the group's
/// highest. While the group holds X the zero anchor of 6.3.9 is never
/// trusted, because X coded before the known reference P3 cannot display
/// past it, 6.1.1.11, and could truly sit below I0, so every known frame
/// of the group, I0 included, is refused by name. Never does the sample
/// after the gap decode as the frame the fill would sit there. With no X
/// in the group the same stream decodes every count at its own index.
/// Elementary stream, program stream and bare PES alike, with X last in
/// the stream and with the next group after it.
#[test]
fn a_frame_lost_mid_group_is_never_shown_one_index_late() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let i0 = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 10),
    ]
    .concat();
    let p3 = interlaced_frame(3, Kind::P, 30);
    let (b1, b2) = (
        interlaced_frame(1, Kind::B, 20),
        interlaced_frame(2, Kind::B, 25),
    );
    let next = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 70),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    use Shows::{Luma, PositionUnknown, ShortHeader};
    let cases = [
        (
            "I0 P3 B1 X, B2 lost",
            vec![i0.clone(), p3.clone(), b1.clone(), short.clone()],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 P3 B1 B2, the control",
            vec![i0, p3, b1, b2],
            vec![Luma(10), Luma(20), Luma(25), Luma(30)],
        ),
    ];
    for (case, coded, shows) in cases {
        for ends in [true, false] {
            let mut samples = coded.clone();
            if !ends {
                samples.push(next.clone());
            }
            let x_last = coded.last() == Some(&short);
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
            ] {
                let at = format!("{case}, ends {ends}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                for (sample, shown) in shows.iter().enumerate() {
                    let kept = out.clone();
                    let decoded = session.decode_to(sample, &mut out);
                    let refused = match shown {
                        Luma(value) => {
                            assert_eq!(decoded.err(), None, "{at} sample {sample}");
                            assert!(is_uniform(&out, *value, 128, 128), "{at} sample {sample}");
                            continue;
                        }
                        ShortHeader if ends && x_last => VideoError::Truncated {
                            structure: "MPEG-2 video",
                        },
                        ShortHeader => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a picture header that a start code cuts short",
                        },
                        PositionUnknown => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a frame whose display position an unreadable picture header leaves unknown",
                        },
                    };
                    assert_eq!(decoded.err(), Some(refused), "{at} sample {sample}");
                    assert_eq!(out, kept, "{at} sample {sample}");
                }
                if !ends {
                    session.decode_to(shows.len(), &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// The review's probe: a headed group whose own counts wrap below zero.
/// A remux that inserts group headers without resetting
/// temporal_reference wraps through the modulus every 1024 frames, and
/// its coded I0 X B1023 P3 B1 B2, X a header cut short truly carrying
/// 1022, gives the group the known counts 0, -1, 3, 1 and 2. While the
/// group holds the stand-in X, whose display position is unknown, every
/// known frame of the group is refused by name, never shown one place
/// early. Without X the group holds no stand-in, keeps every index, and
/// the same stream decodes every frame at its own index.
/// Elementary stream, program stream and bare PES alike, with the next
/// group after the stand-in and without it.
#[test]
fn a_headed_group_whose_counts_wrap_below_zero_refuses_every_known_frame() -> Result<(), VideoError>
{
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let i0 = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 10),
    ]
    .concat();
    let b1023 = interlaced_frame(1023, Kind::B, 9);
    let p3 = interlaced_frame(3, Kind::P, 30);
    let (b1, b2) = (
        interlaced_frame(1, Kind::B, 20),
        interlaced_frame(2, Kind::B, 25),
    );
    let next = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 70),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    use Shows::{Luma, PositionUnknown, ShortHeader};
    let cases = [
        (
            "I0 X B1023 P3 B1 B2",
            vec![
                i0.clone(),
                short.clone(),
                b1023.clone(),
                p3.clone(),
                b1.clone(),
                b2.clone(),
            ],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I0 B1023 P3 B1 B2, the control",
            vec![i0, b1023, p3, b1, b2],
            vec![Luma(9), Luma(10), Luma(20), Luma(25), Luma(30)],
        ),
    ];
    for (case, coded, shows) in cases {
        for ends in [true, false] {
            let mut samples = coded.clone();
            if !ends {
                samples.push(next.clone());
            }
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
            ] {
                let at = format!("{case}, ends {ends}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                for (sample, shown) in shows.iter().enumerate() {
                    let kept = out.clone();
                    let decoded = session.decode_to(sample, &mut out);
                    let refused = match shown {
                        Luma(value) => {
                            assert_eq!(decoded.err(), None, "{at} sample {sample}");
                            assert!(is_uniform(&out, *value, 128, 128), "{at} sample {sample}");
                            continue;
                        }
                        ShortHeader => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a picture header that a start code cuts short",
                        },
                        PositionUnknown => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a frame whose display position an unreadable picture header leaves unknown",
                        },
                    };
                    assert_eq!(decoded.err(), Some(refused), "{at} sample {sample}");
                    assert_eq!(out, kept, "{at} sample {sample}");
                }
                if !ends {
                    session.decode_to(shows.len(), &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// The review's W1, W2, W8 and W9: a stand-in coded before a known
/// reference of its headed group cannot display past that reference,
/// 6.1.1.11, so the zero anchor of 6.3.9 never bounds it, and the marking
/// starts from the group's lowest known count minus the stand-ins, below
/// every known count. Every known frame of the group is refused by name,
/// I0 included, and X by its own header. In W1, I0 X P3 B1 B2 with X
/// truly 1023, I0's true display index is 1, never the 0 the anchor would
/// show, and in W2, I0 X X P3 B1 B2 with X truly 1022 and 1023, it is 2.
/// W8 and W9 give the same shape with I-frames, I0 X I1 I2 and
/// I0 X X I1 I2 with X truly B1023. The control puts B1023 where X stood,
/// and the group, holding no stand-in, decodes every frame at its own
/// index, B1023 first. Elementary stream, program stream and bare PES
/// alike, with the next group after the stand-ins and without them.
#[test]
fn a_stand_in_before_a_known_reference_refuses_every_known_frame() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let i0 = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 10),
    ]
    .concat();
    let p3 = interlaced_frame(3, Kind::P, 30);
    let (b1, b2) = (
        interlaced_frame(1, Kind::B, 20),
        interlaced_frame(2, Kind::B, 25),
    );
    let b1023 = interlaced_frame(1023, Kind::B, 9);
    let (i1, i2) = (
        interlaced_frame(1, Kind::I, 20),
        interlaced_frame(2, Kind::I, 30),
    );
    let next = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 70),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    use Shows::{Luma, PositionUnknown, ShortHeader};
    let cases = [
        (
            "W1, I0 X P3 B1 B2",
            vec![
                i0.clone(),
                short.clone(),
                p3.clone(),
                b1.clone(),
                b2.clone(),
            ],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "W2, I0 X X P3 B1 B2",
            vec![
                i0.clone(),
                short.clone(),
                short.clone(),
                p3.clone(),
                b1.clone(),
                b2.clone(),
            ],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
                ShortHeader,
            ],
        ),
        (
            "W8, I0 X I1 I2",
            vec![i0.clone(), short.clone(), i1.clone(), i2.clone()],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "W9, I0 X X I1 I2",
            vec![i0.clone(), short.clone(), short, i1, i2],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
                ShortHeader,
            ],
        ),
        (
            "W1c control, I0 B1023 P3 B1 B2",
            vec![i0, b1023, p3, b1, b2],
            vec![Luma(9), Luma(10), Luma(20), Luma(25), Luma(30)],
        ),
    ];
    for (case, coded, shows) in cases {
        for ends in [true, false] {
            let mut samples = coded.clone();
            if !ends {
                samples.push(next.clone());
            }
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
            ] {
                let at = format!("{case}, ends {ends}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                for (sample, shown) in shows.iter().enumerate() {
                    let kept = out.clone();
                    let decoded = session.decode_to(sample, &mut out);
                    let refused = match shown {
                        Luma(value) => {
                            assert_eq!(decoded.err(), None, "{at} sample {sample}");
                            assert!(is_uniform(&out, *value, 128, 128), "{at} sample {sample}");
                            continue;
                        }
                        ShortHeader => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a picture header that a start code cuts short",
                        },
                        PositionUnknown => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a frame whose display position an unreadable picture header leaves unknown",
                        },
                    };
                    assert_eq!(decoded.err(), Some(refused), "{at} sample {sample}");
                    assert_eq!(out, kept, "{at} sample {sample}");
                }
                if !ends {
                    session.decode_to(shows.len(), &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// The review's probe: a stand-in as a headed group's leading B-frame.
/// Coded I1 X P3 B2, X a header cut short truly carrying 0, gives the
/// group the known counts 1, 3 and 2. The marking starts from the lowest
/// known count minus the stand-ins, 1 - 1 = 0, the place the stand-in's B
/// would sit in, and 0 is the lowest open value, which marks every known
/// frame of the group. I1 is never shown at 0, the place its B would sit
/// in. The stand-in itself takes a count past the group's highest known
/// one and is refused for its own header. Without X the same stream
/// decodes every frame at its own index. Elementary stream, program
/// stream and bare PES alike, with the next group after the stand-in and
/// without it.
#[test]
fn a_stand_in_below_a_headed_group_s_known_counts_marks_every_frame() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let i1 = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(1, Kind::I, 11),
    ]
    .concat();
    let p3 = interlaced_frame(3, Kind::P, 30);
    let b2 = interlaced_frame(2, Kind::B, 22);
    let next = [
        sequence_header(&INTERLACED),
        group(true, false),
        interlaced_frame(0, Kind::I, 70),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    use Shows::{Luma, PositionUnknown, ShortHeader};
    let cases = [
        (
            "I1 X P3 B2",
            vec![i1.clone(), short.clone(), p3.clone(), b2.clone()],
            vec![
                PositionUnknown,
                PositionUnknown,
                PositionUnknown,
                ShortHeader,
            ],
        ),
        (
            "I1 P3 B2, the control",
            vec![i1, p3, b2],
            vec![Luma(11), Luma(22), Luma(30)],
        ),
    ];
    for (case, coded, shows) in cases {
        for ends in [true, false] {
            let mut samples = coded.clone();
            if !ends {
                samples.push(next.clone());
            }
            for (name, file) in [
                ("elementary stream", samples.concat()),
                ("program stream", program_stream(&samples)),
                ("bare PES", bare_pes(&samples)),
            ] {
                let at = format!("{case}, ends {ends}, {name}");
                let table = demux(&file, VideoCodec::Mpeg2)?;
                assert_eq!(table.samples().len(), samples.len(), "{at}");
                let mut session = Mpeg2Session::open(&table, &file)?;
                let mut out = empty_frame();
                for (sample, shown) in shows.iter().enumerate() {
                    let kept = out.clone();
                    let decoded = session.decode_to(sample, &mut out);
                    let refused = match shown {
                        Luma(value) => {
                            assert_eq!(decoded.err(), None, "{at} sample {sample}");
                            assert!(is_uniform(&out, *value, 128, 128), "{at} sample {sample}");
                            continue;
                        }
                        ShortHeader => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a picture header that a start code cuts short",
                        },
                        PositionUnknown => VideoError::Malformed {
                            structure: "MPEG-2 video",
                            reason: "a frame whose display position an unreadable picture header leaves unknown",
                        },
                    };
                    assert_eq!(decoded.err(), Some(refused), "{at} sample {sample}");
                    assert_eq!(out, kept, "{at} sample {sample}");
                }
                if !ends {
                    session.decode_to(shows.len(), &mut out)?;
                    assert!(is_uniform(&out, 70, 128, 128), "{at}");
                }
            }
        }
    }
    Ok(())
}

/// A stream whose first I-frame carries picture_coding_type 000, which
/// Table 6-12 forbids. That sample is no random access point, plan item 1,
/// yet asked for itself it names its own fault, "a forbidden
/// picture_coding_type". The P-frame after it, which only a decode through
/// it could reach, names plan item 1. The next sequence header's I-frame
/// decodes, 70.
#[test]
fn an_unreadable_first_frame_names_its_own_fault() -> Result<(), VideoError> {
    let (_, extension) = header_and_extension(0, Kind::I);
    let slices = interlaced_frame(0, Kind::I, 60)
        .get(picture(0, Kind::I, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let header = [
        [0x00, 0x00, 0x01, 0x00].as_slice(),
        &packed(&format!("0000000000 000 {:016b} 0", 0)),
    ]
    .concat();
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            header,
            extension,
            slices,
        ]
        .concat(),
        interlaced_frame(1, Kind::P, 80),
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    for (name, file) in every_container(&samples, &[0, 1, 2]) {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        assert_eq!(
            session.decode_to(0, &mut out).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a forbidden picture_coding_type",
            }),
            "{name}"
        );
        assert_eq!(
            session.decode_to(1, &mut out).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 session",
                reason: "a sample with no random access point before it whose matrices are known, plan item 1",
            }),
            "{name}"
        );
        session.decode_to(2, &mut out)?;
        assert!(is_uniform(&out, 70, 128, 128), "{name}");
    }
    Ok(())
}

/// A B-frame passed on the way only for its quant matrix extension, 6.3.11,
/// whose headers are read alone. Here the leading B-frame Bq of an open
/// group carries an intra_quantiser_matrix download that the next
/// sample's start code cuts 12 bytes in, before P3. A fresh request for
/// P3 starts at I2 and passes Bq without its forward reference, so its
/// download is read from its headers, and P3 is refused with the name of
/// the extension that cut short, not as a truncation.
#[test]
fn a_header_read_b_frames_cut_download_is_named_by_its_cause() -> Result<(), VideoError> {
    let download = download_with_entry_2_of_48();
    let cut_b = [
        picture(0, Kind::B, Structure::Frame, false),
        intra_matrix_extension(&download)
            .get(..12)
            .unwrap_or_default()
            .to_vec(),
    ]
    .concat();
    let stream = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        uniform_frame(0, Kind::I, 40, 128, 128),
        uniform_frame(1, Kind::P, 70, 128, 128),
        group(false, false),
        uniform_frame(1, Kind::I, 100, 128, 128),
        cut_b,
        matrix_picture(2, Kind::P, None),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    let mut out = empty_frame();
    assert_eq!(
        session.decode_to(4, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a quant matrix extension that a start code cuts short",
        })
    );
    Ok(())
}

/// A sample whose picture_coding_type is unknown may have been a
/// reference. Coded I0 X3 B1 B2, X a picture header of reserved
/// picture_coding_type 101 at temporal_reference 3, the table displays I0
/// B1 B2 X3, which 6.1.1.11 gives only when X is a reference, so the order
/// check must read it as one, and the stream opens. I0 decodes, 60. X is
/// refused by name, and so are B1 and B2, whose backward reference it is.
/// The next sequence header's I-frame decodes, 70.
#[test]
fn an_unknown_frame_the_table_shows_later_is_ordered_as_a_reference() -> Result<(), VideoError> {
    let (_, extension) = header_and_extension(3, Kind::P);
    let slices = interlaced_frame(3, Kind::P, 80)
        .get(picture(3, Kind::P, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let header = [
        [0x00, 0x00, 0x01, 0x00].as_slice(),
        &packed(&format!("0000000011 101 {:016b} 0 111 0", 0)),
    ]
    .concat();
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [header, extension, slices].concat(),
        interlaced_frame(1, Kind::B, 90),
        interlaced_frame(2, Kind::B, 95),
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    let reserved = Some(VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a reserved picture_coding_type",
    });
    for (name, file) in every_container(&samples, &[0, 3, 1, 2, 4]) {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        session.decode_to(0, &mut out)?;
        assert!(is_uniform(&out, 60, 128, 128), "{name}");
        for sample in [1, 2, 3] {
            assert_eq!(
                session.decode_to(sample, &mut out).err(),
                reserved,
                "{name} sample {sample}"
            );
        }
        session.decode_to(4, &mut out)?;
        assert!(is_uniform(&out, 70, 128, 128), "{name}");
    }
    Ok(())
}

/// The container sets an MP4 sample's end, so no byte of the next sample
/// is ever read with it. Sample 1 holds only the bytes a picture of
/// chrominance Cb 128 and one of Cb 140 share, and sample 2 opens with the
/// rest of the Cb 140 picture before its own group and I-frame. Sample 1 is
/// refused as "a slice cut short before its end" with `out` kept, and
/// never shows Cb 140. A whole valid
/// picture before a sample that opens with stray bytes, or with a slice
/// start code, decodes, Cb 140. Sample 2's group I-frame decodes, 30.
#[test]
fn an_mp4_sample_never_reads_the_next_samples_bytes() -> Result<(), VideoError> {
    let opening = [
        sequence_header(&PROGRESSIVE),
        group(true, false),
        uniform_frame(0, Kind::I, 60, 128, 128),
    ]
    .concat();
    let plain = uniform_frame(1, Kind::I, 20, 128, 128);
    let blue = uniform_frame(1, Kind::I, 20, 140, 128);
    let shared = plain.iter().zip(&blue).take_while(|(a, b)| a == b).count();
    assert!(
        shared > 0 && shared < blue.len(),
        "the two pictures share a prefix"
    );
    let next_group = [group(true, false), uniform_frame(0, Kind::I, 30, 128, 128)].concat();
    let cases = [
        (
            "a picture cut where the two part",
            blue.get(..shared).unwrap_or_default().to_vec(),
            [blue.get(shared..).unwrap_or_default(), &next_group].concat(),
            false,
        ),
        (
            "a whole picture before stray bytes",
            blue.clone(),
            [[0xFF, 0xEE].as_slice(), &next_group].concat(),
            true,
        ),
        (
            "a whole picture before a slice start code",
            blue.clone(),
            [[0x00, 0x00, 0x01, 0x01, 0x0A].as_slice(), &next_group].concat(),
            true,
        ),
    ];
    for (case, first, second, decodes) in cases {
        let samples = vec![opening.clone(), first, second];
        let file = mp4(&samples, &[0, 1, 2]);
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        session.decode_to(0, &mut out)?;
        let kept = out.clone();
        let decoded = session.decode_to(1, &mut out);
        if decodes {
            assert_eq!(decoded.err(), None, "{case}");
            assert!(is_uniform(&out, 20, 140, 128), "{case}");
        } else {
            assert_eq!(
                decoded.err(),
                Some(VideoError::Malformed {
                    structure: "MPEG-2 video",
                    reason: "a slice cut short before its end",
                }),
                "{case}"
            );
            assert_eq!(out, kept, "{case}");
        }
        session.decode_to(2, &mut out)?;
        assert!(is_uniform(&out, 30, 128, 128), "{case}");
    }
    Ok(())
}

/// A sequence header or group of pictures header that the next start code
/// cuts, mid-stream, keeps the sample boundary. That sample is refused by
/// name, the P-frame decoded through it is refused by the same name, plan
/// item 1, and the next readable sequence header's I-frame decodes, 70. A
/// group of pictures header with one byte of its 27 bits, 6.2.2.6, is "a
/// group of pictures header cut short". A repeat sequence header with 4
/// bytes of its 6.2.2.1 fields is "a sequence header cut short", and since
/// 6.3.11's matrices it would set are not known, no frame after it is a
/// random access point until the next readable one.
#[test]
fn a_header_cut_mid_stream_refuses_its_own_sample() -> Result<(), VideoError> {
    let video = |reason: &'static str| VideoError::Malformed {
        structure: "MPEG-2 video",
        reason,
    };
    for (case, cut, refused) in [
        (
            "a group of pictures header",
            vec![0x00, 0x00, 0x01, 0xB8, 0x80],
            video("a group of pictures header cut short"),
        ),
        (
            "a repeat sequence header",
            [
                [0x00, 0x00, 0x01, 0xB3, 0x01, 0x00, 0x20, 0x13].as_slice(),
                &group(true, false),
            ]
            .concat(),
            video("a sequence header cut short"),
        ),
    ] {
        let samples = vec![
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 60),
            ]
            .concat(),
            [cut, interlaced_frame(0, Kind::I, 65)].concat(),
            interlaced_frame(1, Kind::P, 80),
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 70),
                SEQUENCE_END.to_vec(),
            ]
            .concat(),
        ];
        for (name, file) in every_container(&samples, &[0, 1, 2, 3]) {
            let at = format!("{case}, {name}");
            let table = demux(&file, VideoCodec::Mpeg2)?;
            assert_eq!(table.samples().len(), 4, "{at}");
            let mut session = Mpeg2Session::open(&table, &file)?;
            let mut out = empty_frame();
            session.decode_to(0, &mut out)?;
            assert!(is_uniform(&out, 60, 128, 128), "{at}");
            let kept = out.clone();
            for sample in [1, 2] {
                assert_eq!(
                    session.decode_to(sample, &mut out).err(),
                    Some(refused),
                    "{at} sample {sample}"
                );
                assert_eq!(out, kept, "{at} sample {sample}");
            }
            session.decode_to(3, &mut out)?;
            assert!(is_uniform(&out, 70, 128, 128), "{at}");
        }
    }
    Ok(())
}

/// A repeat sequence header that cannot be read may have downloaded new
/// matrices, 6.3.11, so an I-frame after only a group of pictures header
/// that follows it is no random access point, plan item 1. Its decode
/// starts before the unreadable header and is refused by that header's
/// name, "a sequence header cut short", rather than decoded from stale
/// matrices. The next readable sequence header's I-frame decodes, 70.
#[test]
fn an_unreadable_repeat_sequence_header_holds_random_access_to_the_next() -> Result<(), VideoError>
{
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [
            [0x00, 0x00, 0x01, 0xB3, 0x01, 0x00, 0x20, 0x13].as_slice(),
            &group(true, false),
            &interlaced_frame(0, Kind::I, 65),
        ]
        .concat(),
        [group(true, false), interlaced_frame(0, Kind::I, 75)].concat(),
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    for (name, file) in every_container(&samples, &[0, 1, 2, 3]) {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        assert_eq!(
            session.decode_to(2, &mut out).err(),
            Some(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a sequence header cut short",
            }),
            "{name}"
        );
        session.decode_to(3, &mut out)?;
        assert!(is_uniform(&out, 70, 128, 128), "{name}");
    }
    Ok(())
}

/// In an MP4 the container's times order the samples, so a picture header
/// too short for its temporal_reference changes no other frame's index.
/// I0 P4 X B2 shown as I0 X B2 P4 decodes I0, P4 and the next group's
/// I-frame, 60, 85 and 70, where the splitter's containers refuse B2 and
/// P4 by the position name. B2 is refused in the MP4 too, by another
/// name: the container's times never decide an unknown frame's kind, so
/// X is planned as a reference, and B2, whose backward reference the
/// plan makes X, is refused through it with the name X's own header
/// carries.
#[test]
fn an_mp4_short_header_shifts_no_index() -> Result<(), VideoError> {
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        interlaced_frame(4, Kind::P, 85),
        vec![0x00, 0x00, 0x01, 0x00, 0x00],
        interlaced_frame(2, Kind::B, 95),
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 70),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    let file = mp4(&samples, &[0, 3, 1, 2, 4]);
    let table = demux(&file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &file)?;
    let mut out = empty_frame();
    for (sample, value) in [(0, 60), (3, 85), (4, 70)] {
        session.decode_to(sample, &mut out)?;
        assert!(is_uniform(&out, value, 128, 128), "sample {sample}");
    }
    assert_eq!(
        session.decode_to(2, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a picture header that a start code cuts short",
        })
    );
    Ok(())
}

/// A picture that the end of the stream cuts short is a final sample of
/// its own, never dropped, and the stream opens. Only there is it refused
/// as truncated: a picture header cut 3 bytes in, a picture coding
/// extension cut 2 bytes in, a picture header alone and a picture header
/// and coding extension with no slice. The frame before it decodes.
#[test]
fn a_picture_the_end_of_the_stream_cuts_is_a_refused_final_sample() -> Result<(), VideoError> {
    let (header, extension) = header_and_extension(1, Kind::P);
    for (case, cut) in [
        (
            "a picture header cut short",
            p_header("010", "0", "111")
                .get(..7)
                .unwrap_or_default()
                .to_vec(),
        ),
        (
            "a picture coding extension cut short",
            [header.as_slice(), extension.get(..6).unwrap_or_default()].concat(),
        ),
        ("a picture header alone", header.clone()),
        (
            "a picture coding extension cut after its start code",
            [header.as_slice(), &[0x00, 0x00, 0x01, 0xB5]].concat(),
        ),
        ("no slice", picture(1, Kind::P, Structure::Frame, false)),
    ] {
        let samples = vec![
            [
                sequence_header(&INTERLACED),
                group(true, false),
                interlaced_frame(0, Kind::I, 60),
            ]
            .concat(),
            cut,
        ];
        for (name, file) in every_container(&samples, &[0, 1]) {
            let at = format!("{case}, {name}");
            let table = demux(&file, VideoCodec::Mpeg2)?;
            assert_eq!(table.samples().len(), 2, "{at}");
            let mut session = Mpeg2Session::open(&table, &file)?;
            let mut out = empty_frame();
            session.decode_to(0, &mut out)?;
            let kept = out.clone();
            assert!(
                matches!(
                    session.decode_to(1, &mut out),
                    Err(VideoError::Truncated { .. })
                ),
                "{at}"
            );
            assert_eq!(out, kept, "{at}");
        }
    }
    Ok(())
}

/// An MP4 sample may hold a first field and then a picture header with no
/// coding extension, 6.3.1, where an elementary stream would split them.
/// The session keeps the picture layer's refusal of the second picture's
/// structure and returns it, rather than taking the picture for a frame
/// picture after a first field.
#[test]
fn an_mp4_first_field_then_a_header_with_no_coding_extension_is_refused_by_6_3_1()
-> Result<(), VideoError> {
    let (header, _) = header_and_extension(0, Kind::I);
    let sample = [
        sequence_header(&INTERLACED),
        group(true, false),
        field(
            0,
            Kind::I,
            Structure::Top,
            &intra_macroblock(Kind::I, 90, 128, 128),
        ),
        header,
        vec![0x00, 0x00, 0x01, 0xB2, 0x55],
        field_slice(&intra_macroblock(Kind::I, 100, 128, 128)),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let file = mp4(std::slice::from_ref(&sample), &[0]);
    let table = demux(&file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &file)?;
    let mut out = empty_frame();
    assert_eq!(
        session.decode_to(0, &mut out).err(),
        Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "no picture coding extension where the specification requires one",
        })
    );
    Ok(())
}

/// 6.3.9's general specification, for low_delay 1: after a big picture,
/// one the VBV examines K times before it leaves, C.7, the second field
/// carries (N + K) % 1024, and NOTE 1 says the two fields of that coded
/// frame then differ. An I pair at temporal_reference 1 and 3 in a
/// low_delay sequence is one sample and decodes, 90 and 100.
#[test]
fn a_low_delay_field_pair_with_two_temporal_references_decodes() -> Result<(), VideoError> {
    let low_delay = Sequence {
        low_delay: true,
        ..INTERLACED
    };
    let stream = [
        sequence_header(&low_delay),
        group(true, false),
        interlaced_frame(0, Kind::I, 60),
        field(
            1,
            Kind::I,
            Structure::Top,
            &intra_macroblock(Kind::I, 90, 128, 128),
        ),
        field(
            3,
            Kind::I,
            Structure::Bottom,
            &intra_macroblock(Kind::I, 100, 128, 128),
        ),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let mut session = open(&stream)?;
    assert_eq!(session.sample_count(), 2);
    let mut out = empty_frame();
    session.decode_to(1, &mut out)?;
    assert!(field_lines_are(&out, false, 90));
    assert!(field_lines_are(&out, true, 100));
    Ok(())
}

/// The defect `mpeg2_gop4` sample 7 showed: a slice whose coded bits end
/// in a byte of zeros. At intra_vlc_format 0 every intra block closes with
/// Table B.14's End of Block '10', and Table B.15's '0110' at
/// intra_vlc_format 1 ends in '0' too, so a macroblock whose bits end one
/// past a byte boundary puts the final '0' alone in a zero byte. The
/// splitter keeps that byte, 5.2.3, so the first access unit carries its
/// whole payload and decodes, and its bytes end in the zero byte just
/// before the next picture's prefix.
#[test]
fn a_slice_ending_in_a_zero_byte_keeps_its_payload() -> Result<(), VideoError> {
    // The slice header and a uniform macroblock of luminance y and blue
    // chrominance cb, in bits, and the first pair whose bit count is one
    // past a byte boundary.
    let bits =
        |(y, cb): (u8, u8)| format!("{SLICE_HEADER} {}", intra_macroblock(Kind::I, y, cb, 128));
    let length = |values: (u8, u8)| {
        bits(values)
            .chars()
            .filter(|character| *character != ' ')
            .count()
    };
    let values = (16u8..=240)
        .flat_map(|y| (16u8..=240).map(move |cb| (y, cb)))
        .find(|&values| length(values) % 8 == 1)
        .unwrap_or((128, 128));
    assert_eq!(
        length(values) % 8,
        1,
        "a macroblock ending one bit past a byte"
    );
    let (y, cb) = values;
    let first = [
        sequence_header(&PROGRESSIVE),
        group(false, false),
        picture(0, Kind::I, Structure::Frame, false),
        slice(1, &bits(values)),
    ]
    .concat();
    assert_eq!(first.last(), Some(&0x00), "the slice's last byte is zeros");
    let stream = [
        first.clone(),
        uniform_frame(1, Kind::P, 70, 128, 128),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let table = demux(&stream, VideoCodec::Mpeg2)?;
    let sample = table.samples().first().ok_or(VideoError::Empty)?;
    assert_eq!(table.sample_data(&stream, sample), Some(first.as_slice()));
    let mut session = Mpeg2Session::open(&table, &stream)?;
    expect(&mut session, 0, (y, cb, 128))?;
    expect(&mut session, 1, (70, 128, 128))?;
    Ok(())
}

/// A refused second field drops the first field it would have completed.
/// Coded frame 1 is an I top field and a bottom field whose slice ends
/// inside its first block. Coded frame 2 begins a group with a good top
/// and bottom pair, 91 and 101. Had the session kept coded frame 1's top
/// field, coded frame 2's top field would arrive as that field's second
/// and be refused for its parity, 6.1.1.4.1.
#[test]
fn a_refused_second_field_drops_its_first_field() -> Result<(), VideoError> {
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [
            group(true, false),
            field(
                0,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 90, 128, 128),
            ),
            field(0, Kind::I, Structure::Bottom, CORRUPT_MACROBLOCK),
        ]
        .concat(),
        [
            group(true, false),
            field(
                0,
                Kind::I,
                Structure::Top,
                &intra_macroblock(Kind::I, 91, 128, 128),
            ),
            field(
                0,
                Kind::I,
                Structure::Bottom,
                &intra_macroblock(Kind::I, 101, 128, 128),
            ),
            SEQUENCE_END.to_vec(),
        ]
        .concat(),
    ];
    let file = mp4(&samples, &[0, 1, 2]);
    let table = demux(&file, VideoCodec::Mpeg2)?;
    let mut session = Mpeg2Session::open(&table, &file)?;
    let mut out = empty_frame();
    assert!(session.decode_to(1, &mut out).is_err());
    session.decode_to(2, &mut out)?;
    assert!(field_lines_are(&out, false, 91));
    assert!(field_lines_are(&out, true, 101));
    Ok(())
}

/// The demuxer's own MPEG-2 clip, a real encoder's stream of twelve
/// frames in groups of four, opens and every sample decodes in shuffled
/// order to the same frame it decodes to in order, and in every container
/// the demuxer reads to the same frames. This pins no sample
/// value, which AC9's measured comparison does, only that the session
/// drives a stream it did not write and stays order independent.
#[test]
fn the_demux_fixture_decodes_in_any_order() -> Result<(), String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/video/mpeg2_gop4.m2v"
    );
    let stream = std::fs::read(path).map_err(|error| error.to_string())?;
    let mut session = open(&stream).map_err(|error| error.to_string())?;
    let count = session.sample_count();
    let mut in_order = Vec::new();
    for sample in 0..count {
        let mut out = empty_frame();
        session
            .decode_to(sample, &mut out)
            .map_err(|error| format!("sample {sample}: {error}"))?;
        in_order.push(out);
    }
    let mut shuffled = open(&stream).map_err(|error| error.to_string())?;
    for step in 0..count {
        let sample = (step * 7 + 3) % count;
        let mut out = empty_frame();
        shuffled
            .decode_to(sample, &mut out)
            .map_err(|error| format!("sample {sample}: {error}"))?;
        if in_order.get(sample) != Some(&out) {
            return Err(format!("sample {sample} differs by request order"));
        }
    }
    // AC6 gives the same clip the same table in every container, so the
    // session over each gives the same frames.
    for container in ["mp4", "mpg", "pes", "m2t"] {
        let path = format!(
            "{}/tests/fixtures/video/mpeg2_gop4.{container}",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = std::fs::read(&path).map_err(|error| error.to_string())?;
        let mut session = open(&file).map_err(|error| format!("{container}: {error}"))?;
        if session.sample_count() != count {
            return Err(format!("{container}: another sample count"));
        }
        for sample in (0..count).rev() {
            let mut out = empty_frame();
            session
                .decode_to(sample, &mut out)
                .map_err(|error| format!("{container} sample {sample}: {error}"))?;
            if in_order.get(sample) != Some(&out) {
                return Err(format!(
                    "{container} sample {sample} differs from the elementary stream"
                ));
            }
        }
    }
    // The other two clips the demuxer carries, a temporal_reference wrap
    // and a cropped size, decode in full.
    for name in ["mpeg2_tr_wrap.m2v", "mpeg2_crop.m2v"] {
        let path = format!("{}/tests/fixtures/video/{name}", env!("CARGO_MANIFEST_DIR"));
        let file = std::fs::read(&path).map_err(|error| error.to_string())?;
        let mut session = open(&file).map_err(|error| format!("{name}: {error}"))?;
        for sample in 0..session.sample_count() {
            let mut out = empty_frame();
            session
                .decode_to(sample, &mut out)
                .map_err(|error| format!("{name} sample {sample}: {error}"))?;
        }
    }
    Ok(())
}

/// A group with no group of pictures header, group 0 here, has no
/// anchored bottom for 6.3.9's count, so its stand-ins are never placed
/// from the known counts: a frame lost to the end of the stream can fake
/// a span inside them, and the stand-in placed in that gap showed every
/// known frame of the group one index early without a refusal. The
/// review's probe: a sequence header with no group header, then coded
/// I2 X B1 P5 B3, with B4 lost at the end of the stream, X the short
/// header of B0. The known counts 1, 2, 3 and 5 span the group's length
/// of 5, which took the span for the anchor and put X at 4, so samples 0
/// to 2 decoded `Ok` one index early. Now the group holds the stand-in
/// X, whose display position is unknown, so every known frame of the
/// group is refused with the position name, in the three containers
/// whose order comes from the splitter, and X names its own cut header.
#[test]
fn an_unheaded_group_with_a_lost_frame_refuses_every_known_index() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            interlaced_frame(2, Kind::I, 20),
        ]
        .concat(),
        short,
        interlaced_frame(1, Kind::B, 30),
        interlaced_frame(5, Kind::P, 40),
        interlaced_frame(3, Kind::B, 60),
    ];
    let position = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a frame whose display position an unreadable picture header leaves unknown",
    };
    let cut = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a picture header that a start code cuts short",
    };
    for (name, file) in [
        ("elementary stream", samples.concat()),
        ("program stream", program_stream(&samples)),
        ("bare PES", bare_pes(&samples)),
    ] {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        assert_eq!(table.samples().len(), samples.len(), "{name}");
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        // The stand-in X takes a count past the group's highest known
        // one, so the presentation order is B1, I2, B3, P5, X, and
        // samples 0 to 3 are the group's known frames.
        for sample in 0..4 {
            let kept = out.clone();
            assert_eq!(
                session.decode_to(sample, &mut out).err(),
                Some(position),
                "{name} sample {sample}"
            );
            assert_eq!(out, kept, "{name} sample {sample}");
        }
        assert_eq!(session.decode_to(4, &mut out).err(), Some(cut), "{name}");
    }
    Ok(())
}

/// No group header at all: 6.1.1 makes the group of pictures header
/// optional, and a stream that repeats a sequence header before each
/// I-frame is legal and common. The review's probe, with B3 spliced out
/// mid-group and B8 lost at the end: coded X P3 B1 B2 I6 B4 B5 P9 B7, X
/// the short header of I0. The known counts 1 to 7 and 9 span the
/// group's length of 9, which faked the anchor only a group header
/// gives, X took the gap at 8, and I6, B7 and P9 showed one index early,
/// `Ok`. Now the group's stand-ins are never placed, so every known
/// frame of it is refused with the position name, in the three
/// containers whose order comes from the splitter, and X names its own
/// cut header.
#[test]
fn no_group_header_leaves_no_index_to_trust_past_a_short_header() -> Result<(), VideoError> {
    let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
    let samples = vec![
        [sequence_header(&INTERLACED), short].concat(),
        interlaced_frame(3, Kind::P, 20),
        interlaced_frame(1, Kind::B, 30),
        interlaced_frame(2, Kind::B, 40),
        [
            sequence_header(&INTERLACED),
            interlaced_frame(6, Kind::I, 50),
        ]
        .concat(),
        interlaced_frame(4, Kind::B, 60),
        interlaced_frame(5, Kind::B, 70),
        interlaced_frame(9, Kind::P, 80),
        interlaced_frame(7, Kind::B, 90),
    ];
    let position = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a frame whose display position an unreadable picture header leaves unknown",
    };
    let cut = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a picture header that a start code cuts short",
    };
    for (name, file) in [
        ("elementary stream", samples.concat()),
        ("program stream", program_stream(&samples)),
        ("bare PES", bare_pes(&samples)),
    ] {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        assert_eq!(table.samples().len(), samples.len(), "{name}");
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        // The stand-in X takes a count past the group's highest known
        // one, 9, so the presentation order is B1, B2, P3, B4, B5, I6,
        // B7, P9, X, and samples 0 to 7 are the group's known frames.
        for sample in 0..8 {
            let kept = out.clone();
            assert_eq!(
                session.decode_to(sample, &mut out).err(),
                Some(position),
                "{name} sample {sample}"
            );
            assert_eq!(out, kept, "{name} sample {sample}");
        }
        assert_eq!(session.decode_to(8, &mut out).err(), Some(cut), "{name}");
    }
    Ok(())
}

/// The container's times never decide what an unknown frame is. The
/// review's probe: coded I0 X B1 in an MP4, X a picture header the
/// picture layer refuses and B1 a backward-copy macroblock. The table's
/// order alone decided whether X was planned as a B-frame passed over or
/// as a reference decoded through: with B1 shown before I0 the order
/// read X as a B-frame and B1 decoded `Ok` from I0's pixels, 60, while
/// with B1 shown after I0 it did not. In MP4 an unknown frame is planned
/// as a reference, so B1 plans through X and is refused under either
/// order, with the name X's own decode carries.
#[test]
fn the_container_order_never_reads_an_unknown_frame_as_a_b_frame() -> Result<(), VideoError> {
    let (_, extension) = header_and_extension(1, Kind::B);
    let slices = interlaced_frame(1, Kind::B, 90)
        .get(picture(1, Kind::B, Structure::Frame, false).len()..)
        .unwrap_or_default()
        .to_vec();
    let samples = vec![
        [
            sequence_header(&INTERLACED),
            group(true, false),
            interlaced_frame(0, Kind::I, 60),
        ]
        .concat(),
        [p_header("101", "0", "111"), extension, slices].concat(),
        coded_frame(1, Kind::B, B_BACKWARD_COPY),
    ];
    let refused = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a reserved picture_coding_type",
    };
    for (name, file, b1_at) in [
        ("B1 shown first", mp4(&samples, &[1, 2, 0]), 0usize),
        ("B1 shown last", mp4(&samples, &[0, 2, 1]), 1),
    ] {
        let table = demux(&file, VideoCodec::Mpeg2)?;
        let mut session = Mpeg2Session::open(&table, &file)?;
        let mut out = empty_frame();
        assert_eq!(
            session.decode_to(b1_at, &mut out).err(),
            Some(refused),
            "{name}"
        );
        // The unknown frame names its own fault under either order.
        assert_eq!(
            session.decode_to(2, &mut out).err(),
            Some(refused),
            "{name}"
        );
    }
    Ok(())
}

/// The session reports its own retained heap. On the committed clip the
/// bound is a hand-reasoned floor: the stream's copy, the clip's access
/// units and one sequence end code between each two of them, plus one
/// frame record, one picture record and one presentation position a
/// sample. A frame record holds its pictures' `Vec`, 24 bytes, the three
/// reference and start `Option<usize>` and the governing header's index,
/// 56 bytes more, and a picture record holds at least its range, 16, for
/// 104 bytes a sample.
#[test]
fn the_session_reports_the_heap_its_tables_retain() -> Result<(), String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/video/mpeg2_gop4.m2v"
    );
    let stream = std::fs::read(path).map_err(|error| error.to_string())?;
    let session = open(&stream).map_err(|error| error.to_string())?;
    let count = session.sample_count();
    let stream_bytes = stream.len() + 4 * (count - 1);
    let retained = session.retained_bytes();
    assert!(
        retained >= stream_bytes + count * 104,
        "retained {retained} is below the stream's {stream_bytes} bytes and {count} frames"
    );
    Ok(())
}

/// A sample packed with picture start codes, the step 7 review's 167
/// copies of one 8-byte picture header appended to a P sample, opens and
/// is refused by name when it is decoded, and the records past one coded
/// frame are not retained: the session's heap stays within the stream's
/// own bytes, at most two picture records and a frame record and a
/// presentation position a sample, and the one sequence header's
/// matrices of 1024 bytes. The review measured 179 picture records in a
/// capacity of 504, 28,224 bytes, against the bound's 1,344.
#[test]
fn a_sample_packed_with_picture_headers_is_refused_and_retains_little() -> Result<(), String> {
    let crafted = [0x00u8, 0x00, 0x01, 0x00, 0x00, 0x0F, 0xFF, 0xF8].repeat(167);
    let packed = [uniform_frame(2, Kind::P, 80, 128, 128), crafted].concat();
    let samples = vec![
        [
            sequence_header(&PROGRESSIVE),
            group(true, false),
            uniform_frame(0, Kind::I, 60, 128, 128),
        ]
        .concat(),
        packed,
        uniform_frame(1, Kind::B, 90, 128, 128),
    ];
    let file = mp4(&samples, &[0, 2, 1]);
    let table = demux(&file, VideoCodec::Mpeg2).map_err(|error| error.to_string())?;
    let mut session = Mpeg2Session::open(&table, &file).map_err(|error| error.to_string())?;
    assert_eq!(session.sample_count(), samples.len());
    // The stream still decodes its clean samples, and the packed sample
    // and the frame behind it are refused by its own name.
    let mut out = empty_frame();
    session
        .decode_to(0, &mut out)
        .map_err(|error| error.to_string())?;
    assert!(is_uniform(&out, 60, 128, 128));
    let too_many = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a sample with more pictures than one frame",
    };
    assert_eq!(session.decode_to(2, &mut out).err(), Some(too_many));
    assert_eq!(session.decode_to(1, &mut out).err(), Some(too_many));
    // The stream is the samples' bytes and one sequence end code between
    // each two of them.
    let stream_bytes: usize =
        samples.iter().map(|sample| sample.len()).sum::<usize>() + 4 * (samples.len() - 1);
    let retained = session.retained_bytes();
    assert!(
        retained >= stream_bytes + samples.len() * 104,
        "retained {retained} is below the stream's {stream_bytes} bytes"
    );
    let ceiling = stream_bytes + samples.len() * 320 + 1024;
    assert!(
        retained <= ceiling,
        "retained {retained} is past the capped {ceiling}"
    );
    Ok(())
}

/// A sample whose group of pictures header is cut short and that also
/// carries more picture headers than one coded frame holds refuses with
/// the header's name, "a group of pictures header cut short", which names
/// the earlier structure, and never with the picture count's own name.
#[test]
fn a_header_fault_outranks_a_sample_s_picture_count() -> Result<(), String> {
    let crafted = [0x00u8, 0x00, 0x01, 0x00, 0x00, 0x0F, 0xFF, 0xF8].repeat(167);
    let cut_group = vec![0x00u8, 0x00, 0x01, 0xB8, 0x00];
    let packed = [cut_group, crafted].concat();
    let samples = vec![
        [
            sequence_header(&PROGRESSIVE),
            group(true, false),
            uniform_frame(0, Kind::I, 60, 128, 128),
        ]
        .concat(),
        packed,
    ];
    let file = mp4(&samples, &[0, 1]);
    let table = demux(&file, VideoCodec::Mpeg2).map_err(|error| error.to_string())?;
    let mut session = Mpeg2Session::open(&table, &file).map_err(|error| error.to_string())?;
    assert_eq!(session.sample_count(), samples.len());
    let cut = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a group of pictures header cut short",
    };
    let mut out = empty_frame();
    assert_eq!(session.decode_to(1, &mut out).err(), Some(cut));
    Ok(())
}

/// The per-sample picture cap's boundary, 6.1.1.4: one sample is one coded
/// frame, a frame picture or two field pictures, so a sample of exactly two
/// field pictures opens and decodes, and a sample of three pictures is
/// refused by the cap's own name, "a sample with more pictures than one
/// frame", when it is decoded, and never by a later guard's.
#[test]
fn the_picture_cap_s_boundary_is_two_pictures_a_sample() -> Result<(), String> {
    let pair = [
        sequence_header(&INTERLACED),
        group(true, false),
        field(
            0,
            Kind::I,
            Structure::Top,
            &intra_macroblock(Kind::I, 90, 128, 128),
        ),
        field(
            0,
            Kind::I,
            Structure::Bottom,
            &intra_macroblock(Kind::I, 100, 128, 128),
        ),
        SEQUENCE_END.to_vec(),
    ]
    .concat();
    let file = mp4(std::slice::from_ref(&pair), &[0]);
    let table = demux(&file, VideoCodec::Mpeg2).map_err(|error| error.to_string())?;
    let mut session = Mpeg2Session::open(&table, &file).map_err(|error| error.to_string())?;
    assert_eq!(session.sample_count(), 1);
    let mut out = empty_frame();
    session
        .decode_to(0, &mut out)
        .map_err(|error| error.to_string())?;
    assert!(field_lines_are(&out, false, 90));
    assert!(field_lines_are(&out, true, 100));
    // One picture past the two a coded frame holds trips the cap, and the
    // refusal is the cap's own, not a later guard's.
    let three = [
        uniform_frame(0, Kind::I, 60, 128, 128),
        uniform_frame(1, Kind::I, 70, 128, 128),
        uniform_frame(2, Kind::I, 80, 128, 128),
    ]
    .concat();
    let samples = vec![[sequence_header(&PROGRESSIVE), three].concat()];
    let file = mp4(&samples, &[0]);
    let table = demux(&file, VideoCodec::Mpeg2).map_err(|error| error.to_string())?;
    let mut session = Mpeg2Session::open(&table, &file).map_err(|error| error.to_string())?;
    assert_eq!(session.sample_count(), samples.len());
    let too_many = VideoError::Malformed {
        structure: "MPEG-2 video",
        reason: "a sample with more pictures than one frame",
    };
    assert_eq!(session.decode_to(0, &mut out).err(), Some(too_many));
    Ok(())
}
