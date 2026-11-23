//! The colour an MPEG-2 stream is converted with, the lead's ruling D1 on
//! F-242 review pass 1, kept beside `container_colour` so both targets call
//! one copy.
//!
//! H.262 has no range flag, 6.3.6 and Table 6-9, so the range is studio.
//! The matrix is the stream's own sequence display extension, and none
//! means PS3.3 C.7.6.3.1.2's BT.601 equations, the application's definition
//! 6.3.6 leaves to it. A container `colr` box is never a source. A box that
//! contradicts the stream, a full range flag or a matrix other than the
//! stream's, or other than BT.601 when the stream has none, is refused by
//! name, because the file declares two colours and nothing says which is
//! true. Matrix 2, unspecified, claims nothing.

use crate::video::{ColourDescription, ColourSource};

/// The refusal a container colour box that contradicts the MPEG-2 stream
/// carries, the name prepare surfaces and the route sends as the reason.
pub const CONTRADICTS: &str = "container colour box that contradicts the MPEG-2 stream";

/// The colour an MPEG-2 file is converted with: the stream's own
/// description, with the studio range, or none when the stream signals no
/// description, which is the PS3.3 default. `stream` is the demuxer's
/// merged [`CodecConfig::colour`] and `container_colour` its
/// [`CodecConfig::container_colour`], the MP4 sample entry's `colr` box as
/// read. A merged description whose code points are not the stream's own
/// sequence display extension is not the stream's, so it counts as no
/// description here.
///
/// [`CodecConfig::colour`]: crate::video::CodecConfig::colour
/// [`CodecConfig::container_colour`]: crate::video::CodecConfig::container_colour
///
/// # Errors
///
/// [`CONTRADICTS`] when the container box sets the full range flag, or
/// names a matrix other than the stream's own, or other than BT.601 when
/// the stream has no description.
pub fn stream_colour(
    stream: Option<ColourDescription>,
    container_colour: Option<ColourDescription>,
) -> Result<Option<ColourDescription>, &'static str> {
    // Table 6-9: 5 and 6 are one matrix, 2 is unspecified.
    let class = |matrix: u16| match matrix {
        2 => None,
        5 | 6 => Some(6),
        other => Some(other),
    };
    let stream =
        stream.filter(|colour| colour.code_point_source == ColourSource::SequenceDisplayExtension);
    let stream_class = stream
        .and_then(|colour| class(colour.matrix_coefficients))
        .unwrap_or(6);
    if let Some(colr) = container_colour
        && (colr.full_range
            || class(colr.matrix_coefficients).is_some_and(|matrix| matrix != stream_class))
    {
        return Err(CONTRADICTS);
    }
    // H.262 has no range flag, so the studio range is the rule's own claim
    // and not whatever a container read.
    Ok(stream.map(|colour| ColourDescription {
        full_range: false,
        ..colour
    }))
}
