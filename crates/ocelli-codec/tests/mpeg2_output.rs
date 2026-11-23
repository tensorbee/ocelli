//! The visible picture of a decoded MPEG-2 frame, F-242 Approach step 7.
//!
//! Every expected byte here is worked by hand from Rec. ITU-T H.262
//! (02/2000) 6.3.3, which makes the displayable part the left-aligned and
//! top-aligned `horizontal_size` by `vertical_size` luminance samples, and
//! 6.1.1.8, which halves the 4:2:0 chrominance in both dimensions, laid out
//! as the tight I420 planes WebCodecs' default layout gives: luminance, then
//! Cb, then Cr, row after row.

use ocelli_codec::video::mpeg2::output::{visible_i420, visible_luma};
use ocelli_codec::video::mpeg2::picture::Frame;
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{VideoCodec, VideoError, demux};

/// One macroblock, 16 by 16 luminance samples and 8 by 8 of each
/// chrominance plane, every sample of a plane distinct: luminance at row r
/// and column c holds 16 r + c, Cb holds 8 r + c and Cr holds 100 + 8 r + c.
fn numbered_frame() -> Frame {
    let mut y = Vec::new();
    for row in 0..16_u8 {
        for column in 0..16_u8 {
            y.push(16 * row + column);
        }
    }
    let mut cb = Vec::new();
    let mut cr = Vec::new();
    for row in 0..8_u8 {
        for column in 0..8_u8 {
            cb.push(8 * row + column);
            cr.push(100 + 8 * row + column);
        }
    }
    Frame {
        width: 16,
        height: 16,
        y,
        cb,
        cr,
    }
}

/// 6.3.3 with 6.1.1.8: a 6 by 4 displayable part is luminance rows 0 to 3,
/// columns 0 to 5, and chrominance rows 0 and 1, columns 0 to 2. By the
/// numbering above luminance row r is 16 r to 16 r + 5, Cb row r is 8 r to
/// 8 r + 2 and Cr row r is 100 + 8 r to 102 + 8 r.
#[test]
fn the_visible_picture_is_the_top_left_samples_in_tight_i420() -> Result<(), VideoError> {
    let mut out = vec![0xEE; 3];
    visible_i420(&numbered_frame(), 6, 4, &mut out)?;
    let expected: Vec<u8> = [
        // Luminance, 6 by 4.
        &[0, 1, 2, 3, 4, 5][..],
        &[16, 17, 18, 19, 20, 21],
        &[32, 33, 34, 35, 36, 37],
        &[48, 49, 50, 51, 52, 53],
        // Cb, 3 by 2.
        &[0, 1, 2],
        &[8, 9, 10],
        // Cr, 3 by 2.
        &[100, 101, 102],
        &[108, 109, 110],
    ]
    .concat();
    assert_eq!(out, expected);
    Ok(())
}

/// The whole frame is its own visible picture when the sizes are equal, and
/// the copy is then the three planes one after another.
#[test]
fn a_full_size_picture_is_the_three_planes_in_order() -> Result<(), VideoError> {
    let frame = numbered_frame();
    let mut out = Vec::new();
    visible_i420(&frame, 16, 16, &mut out)?;
    assert_eq!(out, [frame.y, frame.cb, frame.cr].concat());
    Ok(())
}

/// Each refusal is named, and leaves `out` as it was.
#[test]
fn sizes_the_frame_cannot_give_are_refused_by_name() {
    let frame = numbered_frame();
    for (width, height) in [(0, 4), (6, 0), (5, 4), (6, 3), (18, 4), (6, 18)] {
        let mut out = vec![7, 8, 9];
        let result = visible_i420(&frame, width, height, &mut out);
        assert!(
            matches!(
                result,
                Err(VideoError::Malformed {
                    structure: "MPEG-2 visible picture",
                    ..
                })
            ),
            "{width} by {height} gave {result:?}"
        );
        assert_eq!(out, [7, 8, 9], "{width} by {height} wrote into out");
    }
    let mut short = numbered_frame();
    short.cr.pop();
    let mut out = vec![7];
    assert!(visible_i420(&short, 6, 4, &mut out).is_err());
    assert_eq!(out, [7]);
}

/// `mpeg2_crop.m2v` codes 56 by 56 in 4 by 4 macroblocks, 6.3.3's mb_width
/// (56 + 15) / 16 = 4, so the session's frame is 64 by 64 and the visible
/// picture is 56 * 56 = 3,136 luminance bytes and 28 * 28 = 784 of each
/// chrominance plane, 4,704 in all. Every sample of the visible picture is
/// the frame's sample at the same row and column.
#[test]
fn a_cropped_stream_gives_its_visible_size() -> Result<(), VideoError> {
    let stream = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/video/mpeg2_crop.m2v"),
    )
    .map_err(|_| VideoError::Empty)?;
    let table = demux(&stream, VideoCodec::Mpeg2)?;
    let visible = table.codec_config().visible_size;
    assert_eq!((visible.width, visible.height), (56, 56));
    let mut session = Mpeg2Session::open(&table, &stream)?;
    let mut frame = Frame {
        width: 0,
        height: 0,
        y: Vec::new(),
        cb: Vec::new(),
        cr: Vec::new(),
    };
    session.decode_to(0, &mut frame)?;
    assert_eq!((frame.width, frame.height), (64, 64));
    let mut out = Vec::new();
    visible_i420(&frame, visible.width, visible.height, &mut out)?;
    assert_eq!(out.len(), 4_704);
    for row in [0_usize, 27, 55] {
        for column in [0_usize, 31, 55] {
            assert_eq!(out.get(row * 56 + column), frame.y.get(row * 64 + column));
        }
    }
    let cb = 3_136;
    let cr = cb + 784;
    for row in [0_usize, 13, 27] {
        for column in [0_usize, 27] {
            assert_eq!(
                out.get(cb + row * 28 + column),
                frame.cb.get(row * 32 + column)
            );
            assert_eq!(
                out.get(cr + row * 28 + column),
                frame.cr.get(row * 32 + column)
            );
        }
    }
    Ok(())
}

/// MONOCHROME2 reads the luminance alone, so 6.3.3's odd sizes need no
/// 6.1.1.8 halving: a 5 by 3 displayable part is luminance rows 0 to 2,
/// columns 0 to 4, which by the numbering is 16 r to 16 r + 4.
#[test]
fn the_luma_alone_takes_an_odd_visible_size() -> Result<(), VideoError> {
    let mut out = vec![0xEE; 2];
    visible_luma(&numbered_frame(), 5, 3, &mut out)?;
    assert_eq!(
        out,
        [
            &[0, 1, 2, 3, 4][..],
            &[16, 17, 18, 19, 20],
            &[32, 33, 34, 35, 36]
        ]
        .concat()
    );
    for (width, height) in [(0, 3), (5, 0), (17, 3), (5, 17)] {
        let mut kept = vec![7];
        assert!(
            matches!(
                visible_luma(&numbered_frame(), width, height, &mut kept),
                Err(VideoError::Malformed {
                    structure: "MPEG-2 visible picture",
                    ..
                })
            ),
            "{width} by {height}"
        );
        assert_eq!(kept, [7]);
    }
    let mut short = numbered_frame();
    short.y.pop();
    assert!(visible_luma(&short, 5, 3, &mut out).is_err());
    Ok(())
}
