//! The MPEG-2 colour rule's unit table, beside the rule itself.
//!
//! Every case is the lead's ruling D1 on F-242 review pass 1, worked from
//! Rec. ITU-T H.262 (02/2000) 6.3.6 and Table 6-9 and PS3.3
//! C.7.6.3.1.2's BT.601 default: the matrix is the stream's sequence
//! display extension alone, the range is studio on every container, and a
//! `colr` box that contradicts the stream is refused by name.

use ocelli_codec::video::mpeg2::colour::{CONTRADICTS, stream_colour};
use ocelli_codec::video::{ColourDescription, ColourSource};

/// The stream's own sequence display extension, matrix `matrix`, as
/// `headers` reports it: studio range, the extension the source of both
/// fields.
fn stream(matrix: u16) -> Option<ColourDescription> {
    Some(ColourDescription {
        code_point_source: ColourSource::SequenceDisplayExtension,
        range_source: ColourSource::SequenceDisplayExtension,
        colour_primaries: 1,
        transfer_characteristics: 1,
        matrix_coefficients: matrix,
        full_range: false,
    })
}

/// The container's `colr` box, matrix `matrix` and full range flag, as the
/// MP4 demuxer reports it.
fn colr(matrix: u16, full_range: bool) -> Option<ColourDescription> {
    Some(ColourDescription {
        code_point_source: ColourSource::ColrBox,
        range_source: ColourSource::ColrBox,
        colour_primaries: 1,
        transfer_characteristics: 1,
        matrix_coefficients: matrix,
        full_range,
    })
}

#[test]
fn the_streams_own_matrix_is_the_colour_and_the_range_is_studio() -> Result<(), &'static str> {
    for matrix in [1_u16, 6] {
        // The description is fed claiming full range, so the studio range
        // of the result is the rule's own claim and not the fixture's.
        let full = Some(ColourDescription {
            full_range: true,
            ..stream(matrix).ok_or("no stream description")?
        });
        let chosen = stream_colour(full, None)?.ok_or("no description")?;
        assert_eq!(chosen.matrix_coefficients, matrix, "matrix {matrix}");
        assert!(!chosen.full_range, "matrix {matrix}");
        assert_eq!(
            chosen.code_point_source,
            ColourSource::SequenceDisplayExtension,
            "matrix {matrix}"
        );
    }
    // No description on either side is the PS3.3 default, so the rule
    // chooses nothing and the source facts name the default.
    assert_eq!(stream_colour(None, None), Ok(None));
    Ok(())
}

#[test]
fn a_box_that_agrees_or_claims_nothing_leaves_the_stream_alone() -> Result<(), &'static str> {
    let chosen = stream_colour(stream(6), colr(6, false))?.ok_or("no description")?;
    assert_eq!(chosen.matrix_coefficients, 6);
    // 5 and 6 are Table 6-9's one matrix, so a box that names 5 over a
    // stream that says 6 agrees.
    let chosen = stream_colour(stream(6), colr(5, false))?.ok_or("no description")?;
    assert_eq!(chosen.matrix_coefficients, 6);
    let chosen = stream_colour(stream(1), colr(1, false))?.ok_or("no description")?;
    assert_eq!(chosen.matrix_coefficients, 1);
    // Matrix 2, unspecified, claims nothing, so it agrees with anything.
    assert_eq!(
        stream_colour(None, colr(2, false)),
        Ok(None),
        "matrix 2 over no description"
    );
    Ok(())
}

#[test]
fn the_streams_own_matrix_is_classed_like_the_boxes() -> Result<(), &'static str> {
    // The stream's own matrix goes through the same Table 6-9 classing as
    // the box's, so a stream of 5 under a box of 6 is one matrix and
    // plays, and a stream of 2 claims nothing, so the default 6 applies.
    let chosen = stream_colour(stream(5), colr(6, false))?.ok_or("no description")?;
    assert_eq!(chosen.matrix_coefficients, 5);
    assert_eq!(
        chosen.code_point_source,
        ColourSource::SequenceDisplayExtension
    );
    let chosen = stream_colour(stream(2), colr(6, false))?.ok_or("no description")?;
    assert_eq!(chosen.matrix_coefficients, 2);
    assert_eq!(
        stream_colour(stream(2), colr(1, false)),
        Err(CONTRADICTS),
        "colr 1 over a stream of 2, whose default 6 disagrees"
    );
    Ok(())
}

#[test]
fn a_box_that_contradicts_the_stream_is_refused_by_name() {
    // On an MP4 whose stream signals no description, the merged colour is
    // the box's own, so the stream argument carries the box's description
    // and the rule must take it as no description for the refusal to fire.
    assert_eq!(
        stream_colour(colr(6, true), colr(6, true)),
        Err(CONTRADICTS),
        "full range over no description"
    );
    assert_eq!(
        stream_colour(colr(1, false), colr(1, false)),
        Err(CONTRADICTS),
        "colr 1 over no description"
    );
    assert_eq!(
        stream_colour(stream(6), colr(6, true)),
        Err(CONTRADICTS),
        "full range over stream 6"
    );
    assert_eq!(
        stream_colour(stream(6), colr(1, false)),
        Err(CONTRADICTS),
        "colr 1 over stream 6"
    );
}

#[test]
fn code_points_that_are_not_the_streams_are_no_description() {
    // The MP4 merge takes the box's code points when the stream signals
    // none, so a merged description whose source is the box is not the
    // stream's own, whatever its matrix, and the rule sees no description.
    // The case the source facts ruling pins: colr 6 over a stream with no
    // description plays, and the rule chooses nothing, so the facts name
    // the PS3.3 default and never the box.
    assert_eq!(
        stream_colour(colr(6, false), colr(6, false)),
        Ok(None),
        "colr 6 over no description"
    );
    assert_eq!(
        stream_colour(colr(1, false), None),
        Ok(None),
        "a box description alone is no stream description"
    );
}
