//! MPEG-2 video decoding, Rec. ITU-T H.262 (02/2000).
//!
//! This slice adds the VLC decoder of Annex B and clause 7.2 and 7.3, the
//! motion compensation of clause 7.6, and the picture layer of 6.2.3 to
//! 6.2.6 that decodes an INTRA FRAME picture, to the first slice's
//! `headers`, [`quant`] and [`idct`]. Slice 5 adds field pictures and
//! slice 6 the decoding [`session`], which reorders for display, keeps the
//! reference frames and applies the random access rule over F-241's sample
//! table. Step 7 adds [`output`], the visible picture both targets draw,
//! and [`colour`], the colour rule both targets call, the lead's ruling D1.
//!
//! Every clause cited in this module is from the 02/2000 edition transcribed
//! in `docs/lld/codecs.md`'s F-242 section. The 2012 edition asks for an ITU
//! account to download, so a change it made to these clauses would not be
//! seen here.

pub mod colour;
mod headers;

pub mod idct;
pub mod motion;
pub mod output;
pub mod picture;
pub mod quant;
pub mod session;
pub mod vlc;

pub(crate) use headers::access_units;
