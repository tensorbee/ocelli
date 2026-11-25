//! The MPEG-2 decoding session, Rec. ITU-T H.262 (02/2000): display
//! reordering, reference management and the random access rule over F-241's
//! sample table, F-242 Approach step 6.
//!
//! # Where it sits
//!
//! F-241's item 1 puts a video frame behind a stream interface rather than
//! HLD 21's `Decoder`, because a frame of a stream depends on the frames
//! before it. [`Mpeg2Session`] is the session that interface owns for
//! MPEG-2: [`Mpeg2Session::open`] takes the [`SampleTable`] F-241's demuxer
//! built and the bytes it was built from, and [`Mpeg2Session::decode_to`]
//! returns sample `n` of that table. The registry capability and the
//! viewer wiring are a later step.
//!
//! # Which frame is sample n
//!
//! Sample `n` is `table.samples()[n]`, the table's presentation order, and
//! the session decodes its coded frame at `decode_index`. The table's order
//! comes from the stream's temporal_reference or the container's times, so
//! [`Mpeg2Session::open`] checks it against 6.1.1.11's frame re-ordering,
//! the display order H.262 defines from the coded order alone: a B-frame is
//! output when it is decoded, and an I-frame or P-frame is output when the
//! next I-frame or P-frame is decoded, or at the end. A table whose order
//! differs is refused by name, so the frame shown for sample `n` is never
//! a time multiplied by a rate and never the coded order.
//!
//! One sample is one coded frame, 6.1.1.4: a frame picture, or two field
//! pictures of opposite parity. The splitter makes a field picture that no
//! second field of its coded frame follows a sample of its own, so a stream
//! that lost one field still opens, and that sample is an incomplete coded
//! frame the session refuses by name when it is asked for. The session
//! holds one [`FirstField`] between the two field pictures of a sample and
//! drops it on any refusal.
//!
//! # References
//!
//! 7.6.2 predicts a P picture from the most recently decoded reference
//! frame and a B picture from the two most recently decoded ones. The
//! session keeps the two most recent I-frames or P-frames as `older` and
//! `newer`. A P-frame reads `newer` as its forward reference. A B-frame
//! reads `newer` as its backward reference and `older` as its forward one,
//! except the first consecutive B-frames after the first I-frame of a group
//! of pictures whose closed_gop or broken_link is 1, 6.3.8, whose forward
//! reference is None: a closed group's B-frames predict backward alone, and
//! a broken link's forward reference is not the frame the encoder used, so
//! a B-frame of either that predicts forward is refused by the picture
//! layer by name rather than drawn from the wrong frame. An I-frame coded
//! as an I field and a P field reads no earlier frame, 7.6.3.5.
//!
//! # Random access
//!
//! A random access point is an I-frame that begins a group of pictures or
//! follows a sequence header, plan item 1. 6.3.11 lets a quant matrix
//! extension in any picture change the matrices of every later picture
//! until the next sequence header, so the matrices at an I-frame that
//! follows only a group of pictures header are known only when no picture
//! since the sequence header carried a quant matrix extension, and only
//! such an I-frame is a random access point. The session always starts with
//! the matrices of the sequence header in force, built when the session
//! opened, and resets them at each sequence header it decodes through.
//!
//! [`Mpeg2Session::decode_to`] starts at the latest random access point at
//! or before the earliest frame the target needs, its forward reference for
//! a B-frame, and decodes every I-frame and P-frame from there in coded
//! order. A B-frame other than the target is skipped, because no picture
//! predicts from a B picture, unless it carries a quant matrix extension,
//! which every later picture reads. When the session already holds the
//! frames a request needs, decoding continues from where it stopped.
//!
//! A decode that starts at an I-frame can pass a B-frame after it whose
//! forward reference comes before it, a leading B-frame of an open group.
//! When that B-frame carries a quant matrix extension the decode cannot
//! skip it, and cannot decode it without the forward reference, so it
//! reads the extension from the B-frame's headers alone and applies the
//! download, which 6.3.11 keeps for every later picture. No picture
//! predicts from a B-frame, so every later frame decodes as it would from
//! an earlier start. A target, an I-frame or a P-frame without a reference
//! it names is refused by name, an invariant the start rule keeps.
//!
//! # Refusals
//!
//! A refused picture leaves `out` as it was, so the caller keeps the last
//! good frame, and drops the held first field. A refused I-frame or P-frame
//! also drops the decoded state, because every later frame reads it, so the
//! next request starts again at a random access point with the matrices of
//! its sequence header, and no picture after the refused one decodes from
//! the matrices it may have changed. A refused B-frame is no reference, and
//! 6.3.11 keeps its quant matrix extension's download for every later
//! picture, so the session reads that download from the B-frame's headers
//! without its slices and keeps its state. Only when those headers are
//! themselves refused are the matrices unknown, and the state dropped. A
//! sample index past the table is refused with `out` untouched.
//!
//! A sample whose sequence header or group of pictures header cannot be
//! read refuses every decode that reaches it, and one whose picture header
//! cannot be read is refused when it is decoded, so the frames decoded
//! through either are refused up to the next random access point. In the
//! containers whose order comes from the splitter, a frame whose index a
//! picture header too short for its temporal_reference may shift is
//! refused when it is asked for, so a frame is shown at its own index or
//! not at all. In MP4 and the transport stream, whose order the
//! container's times decide, an unknown frame is planned as a reference,
//! so the container's times never decide what predicts from it. No byte
//! of one sample is read with another's picture.
//!
//! # What is not checked
//!
//! 7.6.1 allows dual-prime prediction "only in P-pictures where there are
//! no B-pictures between the predicted and reference fields or frames".
//! This is a constraint on the encoder that the session does not enforce:
//! whether a P picture uses dual prime is a fact of its macroblocks, which
//! the picture layer reads and does not report, and 7.6.3.6 with Table 7-11
//! defines the decoder's arithmetic whatever the stream does. A stream that
//! breaks the constraint decodes by the clause's arithmetic, not by a
//! guess of the encoder's.

use std::ops::Range;

use super::picture::{
    FieldOutcome, FirstField, Frame, Level, QuantMatrices, SequenceParams,
    apply_quant_matrix_extensions, decode_field_picture, decode_picture, picture_coding_type,
    picture_structure,
};
use super::{motion::ChromaFormat, motion::PictureStructure, vlc::PictureCodingType};
use crate::video::{
    SampleTable, VideoContainer, VideoError,
    bits::{Bits, Unit, units},
};

/// F-239's largest admitted frame, `examples/folder-viewer/src/preview.rs`,
/// 8192 by 8192 samples. A sequence above it is refused by name when the
/// session opens, before any frame is allocated.
pub const MAX_PIXELS: u64 = 8_192 * 8_192;

/// The structure name every refusal of this module carries.
const STRUCTURE: &str = "MPEG-2 session";

fn refusal(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: STRUCTURE,
        reason,
    }
}

fn unsupported(feature: &'static str) -> VideoError {
    VideoError::Unsupported { feature }
}

/// Table 6-1 start code values.
mod code {
    pub(super) const PICTURE: u8 = 0x00;
    pub(super) const SEQUENCE_HEADER: u8 = 0xB3;
    pub(super) const EXTENSION: u8 = 0xB5;
    pub(super) const GROUP: u8 = 0xB8;
    pub(super) const SYSTEM_FIRST: u8 = 0xB9;
}

/// Table 6-2 extension_start_code_identifier values.
mod extension {
    pub(super) const SEQUENCE: u32 = 0b0001;
    pub(super) const QUANT_MATRIX: u32 = 0b0011;
    pub(super) const SEQUENCE_SCALABLE: u32 = 0b0101;
}

/// The coded frame types of 6.1.1.4: an I-frame is an I frame picture or
/// an I field followed by an I or P field, a P-frame a P frame picture or
/// two P fields, and a B-frame a B frame picture or two B fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    Intra,
    Predictive,
    Bidirectional,
    /// A sample whose first picture header the picture layer refuses, so
    /// its picture_coding_type is not known. It is no random access point,
    /// and it is planned as a reference whose decode is refused, so every
    /// frame decoded through it is refused up to the next random access
    /// point, plan item 1.
    Unknown,
    /// An unknown frame that 6.1.1.11's order of the table can only read as
    /// a B-frame, planned as one: no picture predicts from it, so it is
    /// passed over on the way, and it is refused when it is asked for.
    /// Only a container whose order comes from the splitter plans one,
    /// because there the stream's own temporal_reference decided that
    /// order. In MP4 and the transport stream the container's times
    /// decide it, and the order check cannot verify an order through an
    /// unknown frame, so an unknown frame is planned as a reference there
    /// and every frame planned through it is refused.
    UnknownB,
}

impl FrameKind {
    /// Whether 7.6.2 keeps the frame as a reference. An unknown frame
    /// counts as one, so no later frame is decoded past it, unless a
    /// container whose order comes from the splitter reads it as a
    /// B-frame.
    fn is_reference(self) -> bool {
        !matches!(self, Self::Bidirectional | Self::UnknownB)
    }

    /// Whether the frame's picture_coding_type is unknown.
    fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown | Self::UnknownB)
    }
}

/// One coded picture of a sample, its bytes within the session's stream.
#[derive(Debug, Clone)]
struct CodedPicture {
    range: Range<usize>,
    /// Table 6-14's picture_structure, or the picture layer's refusal of
    /// the headers it is read from. A picture whose coding extension 6.3.1
    /// does not find is refused when its sample is decoded, so the other
    /// samples still open and decode.
    structure: Result<PictureStructure, VideoError>,
}

/// One sample in coded order, with what the session decided about it when
/// it opened.
#[derive(Debug, Clone)]
struct CodedFrame {
    pictures: Vec<CodedPicture>,
    kind: FrameKind,
    /// The index into the session's sequence headers of the one this
    /// sample carries.
    sequence_header: Option<usize>,
    /// The index of the sequence header in force, this sample's or the
    /// last one before it in coded order.
    governing: usize,
    /// Whether a picture of this sample carries a quant matrix extension.
    quant_matrix_extension: bool,
    /// The coded position of the forward reference.
    forward: Option<usize>,
    /// The coded position of the backward reference, a B-frame's alone.
    backward: Option<usize>,
    /// The coded position decoding starts at for this frame, or None when
    /// no random access point serves it.
    start: Option<usize>,
    /// A sequence header or group of pictures header of this sample that
    /// could not be read. Every decode that reaches the sample is refused
    /// with it, and so the samples decoded through it are too.
    fault: Option<VideoError>,
    /// Whether the sample's frame index depends on where a picture header
    /// too short for its temporal_reference really displays, in a stream
    /// whose order comes from the splitter. Asked for, it is refused.
    position_unknown: bool,
}

/// The sequence header and sequence extension fields 6.1.1.6 requires a
/// repeat sequence header to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SequenceFields {
    horizontal_size_value: u32,
    vertical_size_value: u32,
    aspect_ratio_information: u32,
    frame_rate_code: u32,
    profile_and_level_indication: u32,
    progressive_sequence: bool,
    chroma_format: u32,
    horizontal_size_extension: u32,
    vertical_size_extension: u32,
}

impl SequenceFields {
    /// 6.3.3: the 14 bit horizontal_size, the extension's two bits above
    /// the header's twelve.
    fn horizontal_size(&self) -> u32 {
        self.horizontal_size_extension << 12 | self.horizontal_size_value
    }

    /// 6.3.3: the 14 bit vertical_size.
    fn vertical_size(&self) -> u32 {
        self.vertical_size_extension << 12 | self.vertical_size_value
    }
}

/// One picture of a sample: its bytes within the session's stream, and
/// the picture layer's reading of its picture_coding_type and its
/// picture_structure, each kept whether or not it was refused.
type SamplePicture = (
    Range<usize>,
    Result<PictureCodingType, VideoError>,
    Result<PictureStructure, VideoError>,
);

/// What one sample's units say before any picture decodes.
struct SampleSyntax {
    /// The sample's sequence header and extension, or why they could not be
    /// read.
    sequence: Option<Result<(SequenceFields, QuantMatrices), VideoError>>,
    /// The sample's group of pictures flags, or why they could not be read.
    group: Option<Result<GroupFlags, VideoError>>,
    /// Each picture's range within the session's stream, coded order.
    ranges: Vec<Range<usize>>,
    /// The same pictures with their coding type and structure, read once
    /// the whole stream is in place.
    pictures: Vec<SamplePicture>,
    quant_matrix_extension: bool,
    /// The sample's refusal under the per-sample rule of one coded frame
    /// per sample: more picture headers than one frame picture or two
    /// field pictures hold. The sample is refused by name when it is
    /// decoded, and the records past the cap are not retained.
    fault: Option<VideoError>,
}

/// closed_gop and broken_link of 6.2.2.6.
#[derive(Debug, Clone, Copy)]
struct GroupFlags {
    closed_gop: bool,
    broken_link: bool,
}

/// The decoded state a request leaves behind.
struct DecodeState {
    /// The random access point this state started at.
    origin: usize,
    /// The coded position of the next frame to decode.
    next: usize,
    /// The quantiser matrices in force before `next`.
    matrices: QuantMatrices,
    /// The reference frame before `newer`, with its coded position.
    older: Option<(usize, Frame)>,
    /// The most recently decoded reference frame.
    newer: Option<(usize, Frame)>,
}

/// The reference frame at coded position `position` if the state holds it.
fn held<'a>(
    older: &'a Option<(usize, Frame)>,
    newer: &'a Option<(usize, Frame)>,
    position: Option<usize>,
) -> Option<&'a Frame> {
    let position = position?;
    [older, newer]
        .into_iter()
        .flatten()
        .find(|(at, _)| *at == position)
        .map(|(_, frame)| frame)
}

/// An MPEG-2 decoding session over one demuxed stream.
pub struct Mpeg2Session {
    /// Every sample's bytes in coded order.
    stream: Vec<u8>,
    /// Every sample in coded order.
    frames: Vec<CodedFrame>,
    /// The coded position of each sample of the table, presentation order.
    display: Vec<usize>,
    /// The matrices of each sequence header, 6.3.11.
    headers: Vec<QuantMatrices>,
    sequence: SequenceParams,
    state: Option<DecodeState>,
    /// The first field of a coded frame awaiting its second field. It is
    /// None between samples, and every refusal drops it.
    first: Option<FirstField>,
}

impl std::fmt::Debug for Mpeg2Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mpeg2Session")
            .field("samples", &self.display.len())
            .field("sequence", &self.sequence)
            .finish_non_exhaustive()
    }
}

impl Mpeg2Session {
    /// Opens a session over `table`, the sample table F-241's demuxer built
    /// from `input`.
    ///
    /// Every sample is read for its sequence header, group of pictures
    /// header and picture headers, and the stream is refused by name when
    /// the first sample in coded order carries no sequence header, when the
    /// sequence is not one the Main profile at a level up to High codes in
    /// 4:2:0, when it is larger than [`MAX_PIXELS`] or the level's sampling
    /// density, when a repeat sequence header changes a field 6.1.1.6 holds
    /// fixed, or when the table's presentation order is not 6.1.1.11's.
    /// A picture whose picture header or coding extension the picture layer
    /// refuses does not refuse the stream: its sample is refused when it is
    /// decoded, and so is every sample decoded through it. A sample with
    /// more picture headers than one coded frame holds is refused by name
    /// when it is decoded, and the records past one frame picture or two
    /// field pictures are not retained.
    ///
    /// The allocations here are the stream's copy, the samples' tables and
    /// the splitter's re-run over the stream, which collects a unit record
    /// for every start code and a range for every picture start code of a
    /// sample before the per-sample cap applies, about ten bytes for each
    /// byte of the sample at worst. The stream's copy and the samples'
    /// tables, the coded and display positions, the syntax records, the
    /// frames, the quant matrix headers, and the splitter's unit records
    /// and picture ranges, are fallible and refuse the stream when they
    /// fail. The plan's transient working tables are not: each holds a few
    /// tens of bytes a sample and is allocated while a fallible table of
    /// about 1200 bytes a sample is live, so it fails only within a few
    /// percent of the limit that table already passed.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError`] naming the refused structure.
    pub fn open(table: &SampleTable, input: &[u8]) -> Result<Self, VideoError> {
        let samples = table.samples();
        if samples.is_empty() {
            return Err(VideoError::Empty);
        }
        // The presentation index of each coded position.
        let mut coded: Vec<Option<usize>> = Vec::new();
        coded
            .try_reserve_exact(samples.len())
            .map_err(|_| refusal("a sample table larger than this build allocates"))?;
        coded.resize(samples.len(), None);
        for (presentation, sample) in samples.iter().enumerate() {
            let slot = coded
                .get_mut(sample.decode_index)
                .ok_or_else(|| refusal("a decode_index past the sample count"))?;
            if slot.replace(presentation).is_some() {
                return Err(refusal("two samples sharing one decode_index"));
            }
        }
        let mut total = 0usize;
        for sample in samples {
            let bytes = table
                .sample_data(input, sample)
                .ok_or(VideoError::Truncated {
                    structure: "MPEG-2 sample data",
                })?;
            total = total
                .checked_add(bytes.len())
                .ok_or_else(|| refusal("a stream larger than this build addresses"))?;
        }
        // One SAMPLE_END between each two samples.
        let total = SAMPLE_END
            .len()
            .checked_mul(samples.len() - 1)
            .and_then(|ends| total.checked_add(ends))
            .ok_or_else(|| refusal("a stream larger than this build addresses"))?;
        let mut stream = Vec::new();
        stream
            .try_reserve_exact(total)
            .map_err(|_| refusal("a stream larger than this build allocates"))?;
        let mut display: Vec<usize> = Vec::new();
        display
            .try_reserve_exact(samples.len())
            .map_err(|_| refusal("a sample table larger than this build allocates"))?;
        display.resize(samples.len(), 0);
        let mut syntax = Vec::new();
        syntax
            .try_reserve_exact(samples.len())
            .map_err(|_| refusal("a sample table larger than this build allocates"))?;
        for (position, presentation) in coded.iter().enumerate() {
            let presentation =
                presentation.ok_or_else(|| refusal("a coded position no sample holds"))?;
            let slot = display
                .get_mut(presentation)
                .ok_or_else(|| refusal("a presentation index past the sample count"))?;
            *slot = position;
            let sample = samples
                .get(presentation)
                .ok_or_else(|| refusal("a presentation index past the sample count"))?;
            let bytes = table
                .sample_data(input, sample)
                .ok_or(VideoError::Truncated {
                    structure: "MPEG-2 sample data",
                })?;
            if position > 0 {
                stream.extend_from_slice(&SAMPLE_END);
            }
            let base = stream.len();
            stream.extend_from_slice(bytes);
            syntax.push(parse_sample(bytes, base)?);
        }
        // Each picture's coding type and structure are read once every
        // sample is in place, so a picture at its sample's end is read with
        // the SAMPLE_END after it.
        for sample in &mut syntax {
            sample.pictures = sample
                .ranges
                .iter()
                .map(|range| {
                    let bytes = picture_bytes(&stream, range).unwrap_or_default();
                    (
                        range.clone(),
                        picture_coding_type(bytes),
                        picture_structure(bytes),
                    )
                })
                .collect();
        }
        // An unknown frame is planned as a B-frame only in the containers
        // whose order comes from the splitter, where the stream's own
        // temporal_reference decided that order. In MP4 and the transport
        // stream the container's times decided it, so there an unknown
        // frame is planned as a reference and every frame planned through
        // it is refused.
        let (mut frames, mut headers, fields) = plan(
            syntax,
            &display,
            matches!(
                table.container(),
                VideoContainer::Mpeg2Es | VideoContainer::ProgramStream | VideoContainer::BarePes
            ),
        )?;
        // The tables are shrunk once built, and `retained_bytes` reports
        // each one's own capacity, which `shrink_to_fit` does not
        // guarantee to leave at the length.
        stream.shrink_to_fit();
        display.shrink_to_fit();
        headers.shrink_to_fit();
        frames.shrink_to_fit();
        for frame in &mut frames {
            frame.pictures.shrink_to_fit();
        }
        // In the containers whose order comes from the splitter, a frame
        // index that a picture header too short for its temporal_reference
        // may shift is refused rather than shown, so the splitter is run
        // again over the samples, in coded order, for which those are.
        if matches!(
            table.container(),
            VideoContainer::Mpeg2Es | VideoContainer::ProgramStream | VideoContainer::BarePes
        ) {
            let (_, _, unknown) = super::headers::split(&stream)?;
            if unknown.len() != frames.len() {
                return Err(refusal(
                    "a sample table whose samples the splitter does not cut again alike",
                ));
            }
            for (frame, unknown) in frames.iter_mut().zip(unknown) {
                frame.position_unknown = unknown;
            }
        }
        let chroma_format = match fields.chroma_format {
            0b01 => ChromaFormat::Chroma420,
            _ => return Err(refusal("a chroma_format other than 4:2:0 passed the check")),
        };
        // Table 8-3's level identification, which check_sequence has
        // already validated and bounded, kept for the per-level f_code
        // bounds of Table 8-8.
        let level = match fields.profile_and_level_indication & 0b1111 {
            0b0100 => Level::High,
            0b0110 => Level::High1440,
            0b1000 => Level::Main,
            0b1010 => Level::Low,
            _ => return Err(refusal("a level identification check_sequence refuses")),
        };
        let sequence = SequenceParams {
            horizontal_size: fields.horizontal_size(),
            vertical_size: fields.vertical_size(),
            chroma_format,
            progressive: fields.progressive_sequence,
            scalable: false,
            level,
        };
        Ok(Self {
            stream,
            frames,
            display,
            headers,
            sequence,
            state: None,
            first: None,
        })
    }

    /// The number of samples, the table's.
    #[must_use]
    pub fn sample_count(&self) -> usize {
        self.display.len()
    }

    /// The sequence parameters every picture decodes with.
    #[must_use]
    pub fn sequence(&self) -> SequenceParams {
        self.sequence
    }

    /// The bytes of heap this session retains: the capacity, not the
    /// length, of every `Vec` it keeps, times its element's size from
    /// [`std::mem::size_of`]. The stream's copy, one presentation position
    /// per sample, the coded frames and their picture records, and the
    /// matrices of each sequence header. The decoded reference frames a
    /// decode leaves in the state are working storage the frame budget
    /// charges, not the session's tables, and are not counted. Saturating,
    /// because a sum past `usize::MAX` is still a bound.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        let stream = self.stream.capacity();
        let display = self
            .display
            .capacity()
            .saturating_mul(std::mem::size_of::<usize>());
        let headers = self
            .headers
            .capacity()
            .saturating_mul(std::mem::size_of::<QuantMatrices>());
        let frames = self
            .frames
            .capacity()
            .saturating_mul(std::mem::size_of::<CodedFrame>());
        let pictures = self
            .frames
            .iter()
            .map(|frame| {
                frame
                    .pictures
                    .capacity()
                    .saturating_mul(std::mem::size_of::<CodedPicture>())
            })
            .fold(0usize, usize::saturating_add);
        stream
            .saturating_add(display)
            .saturating_add(headers)
            .saturating_add(frames)
            .saturating_add(pictures)
    }

    /// Decodes sample `sample` of the table, presentation order, into
    /// `out`.
    ///
    /// `out` is written only when the frame decodes, so on any refusal it
    /// keeps what it held, the last good frame. The frame written for a
    /// sample is the same whatever order the samples are asked for in.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError`] for a sample past the table, a sample no
    /// random access point serves, the target when the picture layer
    /// refuses it, and an I-frame or P-frame the picture layer refuses on
    /// the way to it, which also drops the decoded state. A B-frame other
    /// than the target that the picture layer refuses on the way is no
    /// error and keeps the decoded state, its quant matrix downloads read
    /// from its headers, unless those headers are refused too.
    pub fn decode_to(&mut self, sample: usize, out: &mut Frame) -> Result<(), VideoError> {
        let target = *self
            .display
            .get(sample)
            .ok_or_else(|| refusal("a sample index past the last sample of the table"))?;
        let Self {
            stream,
            frames,
            headers,
            sequence,
            state,
            first,
            ..
        } = self;
        let frame = frames
            .get(target)
            .ok_or_else(|| refusal("a coded position past the last sample"))?;
        // A frame index that a stand-in's place decides is not shown.
        if frame.position_unknown {
            return Err(VideoError::Malformed {
                structure: "MPEG-2 video",
                reason: "a frame whose display position an unreadable picture header leaves unknown",
            });
        }
        // A sample whose own headers are unreadable names its own fault.
        // Every other sample that no random access point serves, among them
        // those decoded through it, names plan item 1.
        let start = frame.start.ok_or_else(|| {
            frame
                .fault
                .or_else(|| {
                    frame
                        .pictures
                        .first()
                        .filter(|_| frame.kind.is_unknown())
                        .and_then(|picture| picture.structure.err())
                })
                .unwrap_or_else(|| {
                    refusal(
                        "a sample with no random access point before it whose matrices are known, plan item 1",
                    )
                })
        })?;
        if let Some(current) = state.as_ref()
            && let Some(anchor) = held(&current.older, &current.newer, Some(target))
        {
            out.clone_from(anchor);
            return Ok(());
        }
        let resume = state.as_ref().is_some_and(|current| {
            current.origin <= start && start <= current.next && current.next <= target
        });
        if !resume {
            let governing = frames
                .get(start)
                .map(|frame| frame.governing)
                .ok_or_else(|| refusal("a coded position past the last sample"))?;
            let matrices = *headers
                .get(governing)
                .ok_or_else(|| refusal("a sequence header index past the headers read"))?;
            *state = Some(DecodeState {
                origin: start,
                next: start,
                matrices,
                older: None,
                newer: None,
            });
        }
        loop {
            let Some(current) = state.as_mut() else {
                return Err(refusal("a decode with no state"));
            };
            let position = current.next;
            if position > target {
                return Err(refusal("a decode that passed its target"));
            }
            let frame = frames
                .get(position)
                .ok_or_else(|| refusal("a coded position past the last sample"))?;
            // A sample whose sequence header or group of pictures header
            // could not be read refuses every decode that reaches it, so
            // no frame after it decodes from matrices or references it may
            // have changed.
            if let Some(fault) = frame.fault {
                *state = None;
                *first = None;
                return Err(fault);
            }
            // 6.3.11: every matrix resets at a sequence_header_code.
            if let Some(header) = frame.sequence_header {
                current.matrices = *headers
                    .get(header)
                    .ok_or_else(|| refusal("a sequence header index past the headers read"))?;
            }
            if !frame.kind.is_reference() && position != target && !frame.quant_matrix_extension {
                current.next = position + 1;
                continue;
            }
            let forward = held(&current.older, &current.newer, frame.forward);
            let backward = held(&current.older, &current.newer, frame.backward);
            // A reference the decode does not hold would quietly predict
            // from nothing, so the frame is never decoded without it. A
            // B-frame passed on the way to a later target only for its
            // quant matrix extension is reached so when the decode started
            // at its backward reference: no picture predicts from it, and
            // 6.3.11 keeps its download for every later picture, so the
            // download is read from its headers alone. The start rule
            // gives the target and every I-frame and P-frame the
            // references they name, so for them a missing one is a broken
            // invariant and is refused.
            if (frame.forward.is_some() && forward.is_none())
                || (frame.backward.is_some() && backward.is_none())
            {
                if !frame.kind.is_reference() && position != target {
                    match header_downloads(stream, frame, 0, sequence, current.matrices) {
                        Ok(matrices) => {
                            current.matrices = matrices;
                            current.next = position + 1;
                            continue;
                        }
                        Err(error) => {
                            *state = None;
                            *first = None;
                            return Err(error);
                        }
                    }
                }
                *state = None;
                *first = None;
                return Err(refusal(
                    "a frame whose reference frame the decode does not hold, against the random access rule",
                ));
            }
            let decoded = decode_coded_frame(
                stream,
                frame,
                sequence,
                &mut current.matrices,
                first,
                forward,
                backward,
            );
            let decoded = match decoded {
                Ok(decoded) => decoded,
                Err((error, refused)) => {
                    *first = None;
                    // 6.3.11: a refused B-frame's quant matrix extensions
                    // still change the matrices of every later picture,
                    // and no picture predicts from a B-frame, so the
                    // downloads its headers carry are applied without its
                    // slices and the decode goes on. A refused I-frame or
                    // P-frame breaks the references every later frame
                    // reads, so the state is dropped.
                    let applied = if frame.kind.is_reference() {
                        None
                    } else {
                        header_downloads(stream, frame, refused, sequence, current.matrices).ok()
                    };
                    let Some(matrices) = applied else {
                        *state = None;
                        return Err(error);
                    };
                    current.matrices = matrices;
                    current.next = position + 1;
                    if position == target {
                        return Err(error);
                    }
                    continue;
                }
            };
            current.next = position + 1;
            if frame.kind.is_reference() {
                current.older = current.newer.take();
                let newer = current.newer.insert((position, decoded));
                if position == target {
                    out.clone_from(&newer.1);
                    return Ok(());
                }
            } else if position == target {
                *out = decoded;
                return Ok(());
            }
        }
    }
}

/// The matrices after the quant matrix extensions of a coded frame's
/// pictures from index `from` on, read from their headers alone, the
/// pictures before `from` having decoded and applied theirs. A header the
/// picture layer refuses leaves the matrices unknown, and its refusal comes
/// back.
fn header_downloads(
    stream: &[u8],
    frame: &CodedFrame,
    from: usize,
    sequence: &SequenceParams,
    mut matrices: QuantMatrices,
) -> Result<QuantMatrices, VideoError> {
    for picture in frame.pictures.get(from..).unwrap_or_default() {
        let bytes = picture_bytes(stream, &picture.range)
            .ok_or_else(|| refusal("a picture past the stream's bytes"))?;
        apply_quant_matrix_extensions(bytes, sequence, &mut matrices)?;
    }
    Ok(matrices)
}

/// Decodes one coded frame, a frame picture or a field pair, through the
/// picture layer. `first` holds the first field between the two field
/// pictures, and is left holding it when the second is refused, for the
/// caller to drop. A refusal comes back with the index of the first
/// picture whose matrices did not reach `matrices`.
fn decode_coded_frame(
    stream: &[u8],
    frame: &CodedFrame,
    sequence: &SequenceParams,
    matrices: &mut QuantMatrices,
    first: &mut Option<FirstField>,
    forward: Option<&Frame>,
    backward: Option<&Frame>,
) -> Result<Frame, (VideoError, usize)> {
    let mut complete = None;
    for (index, picture) in frame.pictures.iter().enumerate() {
        let at = |error: VideoError| (error, index);
        if complete.is_some() {
            return Err(at(refusal(
                "a picture after its sample's coded frame is complete, where a sample holds one coded frame, 6.1.1.4",
            )));
        }
        let bytes = picture_bytes(stream, &picture.range)
            .ok_or_else(|| at(refusal("a picture past the stream's bytes")))?;
        match picture.structure.map_err(at)? {
            PictureStructure::Frame => {
                if first.is_some() {
                    return Err(at(refusal(
                        "a frame picture after a first field picture, which 6.1.1.4.1 pairs with a second field",
                    )));
                }
                complete =
                    Some(decode_picture(bytes, sequence, matrices, forward, backward).map_err(at)?);
            }
            PictureStructure::TopField | PictureStructure::BottomField => {
                match decode_field_picture(
                    bytes,
                    sequence,
                    matrices,
                    first.as_ref(),
                    forward,
                    backward,
                )
                .map_err(at)?
                {
                    FieldOutcome::First(field) => *first = Some(field),
                    FieldOutcome::Complete(whole) => {
                        *first = None;
                        complete = Some(whole);
                    }
                }
            }
        }
    }
    complete.ok_or_else(|| {
        (
            refusal(
                "a lone first field picture, an incomplete coded frame, which 6.1.1.4.1 forbids",
            ),
            frame.pictures.len(),
        )
    })
}

/// The sequence_end_code of Table 6-1, which the session places between
/// two samples in its stream so that every sample but the last ends at a
/// start code of its own and no byte of the next sample is read with it.
const SAMPLE_END: [u8; 4] = [0x00, 0x00, 0x01, 0xB7];

/// A picture's bytes for the picture layer: its own range, and the start
/// code after it when that is a picture start code of its own sample or
/// the [`SAMPLE_END`] the session put after the sample. The picture layer
/// then sees a start code end the picture wherever the sample ends, so a
/// cut gets one name whether the container ends the sample or a start code
/// inside it does. No byte of another sample is ever part of a picture,
/// because [`SAMPLE_END`] stands between the samples, and only the last
/// sample, which the end of the stream cuts, runs out of bytes and is
/// [`VideoError::Truncated`].
fn picture_bytes<'a>(stream: &'a [u8], range: &Range<usize>) -> Option<&'a [u8]> {
    let follows = stream.get(range.end..range.end + 4);
    let end = match follows {
        Some([0x00, 0x00, 0x01, value]) if !(0x01..=0xAF).contains(value) => range.end + 4,
        _ => range.end,
    };
    stream.get(range.start..end)
}

/// sequence_header()'s two size values, aspect_ratio_information,
/// frame_rate_code and the matrices it puts in force, 6.2.2.1.
type HeaderFields = (u32, u32, u32, u32, QuantMatrices);

/// sequence_extension()'s profile_and_level_indication,
/// progressive_sequence, chroma_format and the two size extensions,
/// 6.2.2.3.
type ExtensionFields = (u32, bool, u32, u32, u32);

/// A header the sample's next start code cut short, renamed from the
/// truncation its reader reports. The sample holds a picture after the
/// header, so the stream did not end there. Any other refusal keeps its
/// name.
fn cut(error: VideoError, reason: &'static str) -> VideoError {
    match error {
        VideoError::Truncated { .. } => cut_short(reason),
        other => other,
    }
}

/// The refusal of a header cut short, named for the header.
fn cut_short(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: "MPEG-2 video",
        reason,
    }
}

/// Reads one sample's start codes: its sequence header and extensions,
/// its group of pictures header and its pictures. `base` is the sample's
/// first byte within the session's stream, so picture ranges index it.
/// More picture start codes than one coded frame holds leave the fault
/// the sample is refused by when it is decoded, and keep only one frame
/// picture's or two field pictures' records.
fn parse_sample(bytes: &[u8], base: usize) -> Result<SampleSyntax, VideoError> {
    let mut found = SampleSyntax {
        sequence: None,
        group: None,
        ranges: Vec::new(),
        pictures: Vec::new(),
        quant_matrix_extension: false,
        fault: None,
    };
    let mut header: Option<Result<HeaderFields, VideoError>> = None;
    let mut sequence_extension: Option<Result<ExtensionFields, VideoError>> = None;
    let mut after_sequence_header = false;
    let mut scalable = false;
    // The open picture's first byte within the sample.
    let mut picture_start: Option<usize> = None;
    let mut starts = Vec::new();
    // One unit record for every start code of the sample, and one range
    // for every picture start code below, both collected before the
    // per-sample cap applies. Fallible like the tables of `open`, so a
    // stream that carries a sample packed with start codes is refused at
    // open, by name, and never aborts.
    let mut found_units: Vec<Unit> = Vec::new();
    for unit in units(bytes) {
        found_units
            .try_reserve(1)
            .map_err(|_| refusal("a sample's start codes larger than this build allocates"))?;
        found_units.push(unit);
    }
    for (index, unit) in found_units.iter().enumerate() {
        let Some(value) = bytes.get(unit.payload).copied() else {
            continue;
        };
        // A unit's body runs to the next 0x000001 prefix. The zero bytes
        // before it may be stuffing or the last fields of the unit, which
        // 5.2.3 cannot tell apart, so they are kept for the header reads.
        let body_end = found_units
            .get(index + 1)
            .and_then(|next| next.payload.checked_sub(3))
            .unwrap_or(bytes.len());
        let body = bytes.get(unit.payload + 1..body_end).unwrap_or_default();
        match value {
            code::SEQUENCE_HEADER => {
                if picture_start.is_some() || header.is_some() {
                    return Err(refusal(
                        "a sequence header after a picture or a second one in one sample, which holds one coded frame",
                    ));
                }
                header = Some(
                    sequence_header(body)
                        .map_err(|error| cut(error, "a sequence header cut short")),
                );
                after_sequence_header = true;
            }
            code::EXTENSION => {
                // An extension too short for its identifier is read as no
                // extension. The picture layer names a picture's, and a
                // sequence header's is a sequence extension cut short.
                let mut bits = Bits::plain(body, "MPEG-2 extension");
                let identifier = bits.bits(4).ok();
                if picture_start.is_some() {
                    if identifier == Some(extension::QUANT_MATRIX) {
                        found.quant_matrix_extension = true;
                    }
                } else if after_sequence_header {
                    match identifier {
                        Some(extension::SEQUENCE) => {
                            sequence_extension = Some(
                                sequence_extension_fields(&mut bits)
                                    .map_err(|error| cut(error, "a sequence extension cut short")),
                            );
                        }
                        Some(extension::SEQUENCE_SCALABLE) => scalable = true,
                        Some(_) => {}
                        None => {
                            sequence_extension
                                .get_or_insert(Err(cut_short("a sequence extension cut short")));
                        }
                    }
                }
            }
            code::GROUP => {
                if picture_start.is_some() {
                    return Err(refusal(
                        "a group of pictures header after a picture in one sample, which holds one coded frame",
                    ));
                }
                let mut bits = Bits::plain(body, "MPEG-2 group of pictures header");
                // time_code, 6.2.2.6, then closed_gop and broken_link.
                found.group = Some(
                    bits.skip(25)
                        .and_then(|()| {
                            Ok(GroupFlags {
                                closed_gop: bits.flag()?,
                                broken_link: bits.flag()?,
                            })
                        })
                        .map_err(|error| cut(error, "a group of pictures header cut short")),
                );
                after_sequence_header = false;
            }
            code::PICTURE => {
                // The picture opens at its 0x000001 prefix, three bytes
                // before the start code value.
                let start = unit
                    .payload
                    .checked_sub(3)
                    .ok_or_else(|| refusal("a start code with no prefix"))?;
                if let Some(open) = picture_start.replace(start) {
                    starts.try_reserve(1).map_err(|_| {
                        refusal("a sample's picture ranges larger than this build allocates")
                    })?;
                    starts.push(open..start);
                }
                after_sequence_header = false;
            }
            code::SYSTEM_FIRST..=0xFF => {
                return Err(refusal("a system start code inside a video sample"));
            }
            _ => {}
        }
    }
    if let Some(open) = picture_start {
        starts
            .try_reserve(1)
            .map_err(|_| refusal("a sample's picture ranges larger than this build allocates"))?;
        starts.push(open..bytes.len());
    }
    // One sample is one coded frame: a frame picture or two field
    // pictures, 6.1.1.4. More picture start codes than that do not refuse
    // the stream, the way a second sequence header does not: the sample
    // is refused by name when it is decoded, the per-sample rule, and the
    // records past the cap are dropped, so a sample packed with picture
    // start codes cannot grow the session's retained heap.
    if starts.len() > 2 {
        found.fault = Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a sample with more pictures than one frame",
        });
        starts.truncate(2);
    }
    if scalable {
        return Err(unsupported(
            "a sequence_scalable_extension, which the Main profile forbids, Table 8-5,",
        ));
    }
    found.sequence = header.map(|header| {
        let (horizontal, vertical, aspect, rate, matrices) = header?;
        let (profile, progressive, chroma, horizontal_extension, vertical_extension) =
            sequence_extension.unwrap_or(Err(VideoError::Unsupported {
                feature: "an ISO/IEC 11172-2 stream with no sequence_extension",
            }))?;
        Ok((
            SequenceFields {
                horizontal_size_value: horizontal,
                vertical_size_value: vertical,
                aspect_ratio_information: aspect,
                frame_rate_code: rate,
                profile_and_level_indication: profile,
                progressive_sequence: progressive,
                chroma_format: chroma,
                horizontal_size_extension: horizontal_extension,
                vertical_size_extension: vertical_extension,
            },
            matrices,
        ))
    });
    for range in starts {
        bytes
            .get(range.clone())
            .ok_or_else(|| refusal("a picture past its sample"))?;
        let start = base
            .checked_add(range.start)
            .ok_or_else(|| refusal("a stream larger than this build addresses"))?;
        let end = base
            .checked_add(range.end)
            .ok_or_else(|| refusal("a stream larger than this build addresses"))?;
        found.ranges.push(start..end);
    }
    if found.ranges.is_empty() {
        return Err(refusal("a sample with no picture"));
    }
    Ok(found)
}

/// 6.2.2.1's sequence_header after its start code: the two size values,
/// aspect_ratio_information, frame_rate_code and the two matrices it may
/// download, built into the matrices 6.3.11 puts in force.
fn sequence_header(body: &[u8]) -> Result<(u32, u32, u32, u32, QuantMatrices), VideoError> {
    let mut bits = Bits::plain(body, "MPEG-2 sequence header");
    let horizontal = bits.bits(12)?;
    let vertical = bits.bits(12)?;
    let aspect = bits.bits(4)?;
    let rate = bits.bits(4)?;
    bits.skip(18)?; // bit_rate_value
    if !bits.flag()? {
        return Err(bits.malformed("a marker_bit of zero in the sequence header, 6.2.2.1"));
    }
    bits.skip(10)?; // vbv_buffer_size_value
    bits.skip(1)?; // constrained_parameters_flag
    let intra = if bits.flag()? {
        Some(matrix_download(&mut bits)?)
    } else {
        None
    };
    let non_intra = if bits.flag()? {
        Some(matrix_download(&mut bits)?)
    } else {
        None
    };
    let matrices = QuantMatrices::from_sequence_header(intra.as_ref(), non_intra.as_ref())?;
    Ok((horizontal, vertical, aspect, rate, matrices))
}

/// Sixty-four 8 bit matrix entries as the bitstream carries them.
fn matrix_download(bits: &mut Bits<'_>) -> Result<[u8; 64], VideoError> {
    let mut download = [0u8; 64];
    for entry in &mut download {
        *entry = bits.byte()?;
    }
    Ok(download)
}

/// 6.2.2.3's sequence_extension after its identifier:
/// profile_and_level_indication, progressive_sequence, chroma_format and
/// the two size extensions.
fn sequence_extension_fields(
    bits: &mut Bits<'_>,
) -> Result<(u32, bool, u32, u32, u32), VideoError> {
    let profile = bits.bits(8)?;
    let progressive = bits.flag()?;
    let chroma = bits.bits(2)?;
    let horizontal = bits.bits(2)?;
    let vertical = bits.bits(2)?;
    Ok((profile, progressive, chroma, horizontal, vertical))
}

/// The refusals of the first sequence header, the profile, level, chroma
/// and size bounds of clause 8, before any frame is allocated.
fn check_sequence(fields: &SequenceFields) -> Result<(), VideoError> {
    // Table 8-1: bit 7 is the escape bit, bits 6 to 4 the profile and bits
    // 3 to 0 the level. Table 8-4's escaped forms, the 4:2:2 and multi-view
    // profiles among them, are outside the Main profile.
    let indication = fields.profile_and_level_indication;
    if indication & 0x80 != 0 {
        return Err(unsupported(
            "an escaped profile_and_level_indication, Table 8-4, outside the Main profile,",
        ));
    }
    // Table 8-2: 100 is the Main profile.
    if (indication >> 4) & 0b111 != 0b100 {
        return Err(unsupported("an MPEG-2 profile other than Main, Table 8-2,"));
    }
    // Table 8-3: 0100 High, 0110 High 1440, 1000 Main and 1010 Low, the
    // rest reserved. Table 8-11's Main profile column bounds each: samples
    // per line and lines per frame. Table 8-3 of the in-force 02/2012
    // edition names 0010 HighP, which 02/2000 reserved, and 0000, 0001
    // and 0011 stay reserved with no name. Clause 8's sentence that a
    // numerically larger identification is a subset of a smaller one makes
    // "above High" right for HighP and an inference for the three reserved
    // values, so the refusal says above High while the table says reserved.
    let (samples_per_line, lines_per_frame, level_reason) = match indication & 0b1111 {
        0b0100 => (
            1920,
            1088,
            "a horizontal_size or vertical_size above Table 8-11's 1920 by 1088 at High level",
        ),
        0b0110 => (
            1440,
            1088,
            "a horizontal_size or vertical_size above Table 8-11's 1440 by 1088 at High 1440 level",
        ),
        0b1000 => (
            720,
            576,
            "a horizontal_size or vertical_size above Table 8-11's 720 by 576 at Main level",
        ),
        0b1010 => (
            352,
            288,
            "a horizontal_size or vertical_size above Table 8-11's 352 by 288 at Low level",
        ),
        0b0000..=0b0011 => {
            return Err(unsupported(
                "an MPEG-2 level identification above High, Table 8-3,",
            ));
        }
        _ => {
            return Err(refusal("a reserved level identification, Table 8-3"));
        }
    };
    // Table 6-5: 01 is 4:2:0, 10 4:2:2 and 11 4:4:4, and 00 is reserved.
    match fields.chroma_format {
        0b01 => {}
        0b10 => {
            return Err(unsupported(
                "4:2:2 MPEG-2, which the Main profile does not code, Table 8-5,",
            ));
        }
        0b11 => {
            return Err(unsupported(
                "4:4:4 MPEG-2, which the Main profile does not code, Table 8-5,",
            ));
        }
        _ => return Err(refusal("a reserved chroma_format of 00, Table 6-5")),
    }
    let horizontal = fields.horizontal_size();
    let vertical = fields.vertical_size();
    if horizontal == 0 || vertical == 0 {
        return Err(refusal("a zero horizontal_size or vertical_size, 6.3.3"));
    }
    if u64::from(horizontal) * u64::from(vertical) > MAX_PIXELS {
        return Err(unsupported(
            "an MPEG-2 sequence above MAX_PIXELS, 8192 by 8192 samples,",
        ));
    }
    if horizontal > samples_per_line || vertical > lines_per_frame {
        return Err(refusal(level_reason));
    }
    Ok(())
}

/// Builds the coded frames from the samples' syntax in coded order: the
/// sequence header each one decodes under, its references, whether it is
/// a random access point and where a decode of it starts. `display` is
/// the coded position of each sample of the table, which 6.1.1.11's order
/// is checked against and which reads each unknown frame as a B-frame or
/// a reference. `unknown_as_b` is whether that reading may plan an
/// unknown frame as a B-frame. Only the containers whose order comes from
/// the splitter may, because there the stream's own temporal_reference
/// decided the order the check reads. In MP4 and the transport stream the
/// container's times decided it, and the check cannot verify an order
/// through an unknown frame, so there an unknown frame stays a reference
/// and every frame planned through it is refused.
fn plan(
    syntax: Vec<SampleSyntax>,
    display: &[usize],
    unknown_as_b: bool,
) -> Result<(Vec<CodedFrame>, Vec<QuantMatrices>, SequenceFields), VideoError> {
    // Each sample's kind and the fault of a header it could not read. The
    // first sequence header describes the stream, so a first one that
    // cannot be read refuses it.
    let mut readable_header = false;
    let mut kinds = Vec::with_capacity(syntax.len());
    let mut faults = Vec::with_capacity(syntax.len());
    for sample in &syntax {
        let mut fault = None;
        match &sample.sequence {
            Some(Ok(_)) => readable_header = true,
            Some(Err(error)) if !readable_header => return Err(*error),
            Some(Err(error)) => fault = Some(*error),
            None => {}
        }
        if let Some(Err(error)) = &sample.group {
            fault.get_or_insert(*error);
        }
        // A header fault names the earlier structure. The picture count
        // names the sample's own rule when no header fault stands.
        if let Some(error) = sample.fault {
            fault.get_or_insert(error);
        }
        let Some((_, coding_type, _)) = sample.pictures.first() else {
            return Err(refusal("a sample with no picture"));
        };
        kinds.push(match coding_type {
            Ok(PictureCodingType::Intra) => FrameKind::Intra,
            Ok(PictureCodingType::Predictive) => FrameKind::Predictive,
            Ok(PictureCodingType::Bidirectional) => FrameKind::Bidirectional,
            Err(_) => FrameKind::Unknown,
        });
        faults.push(fault);
    }
    let b_frames = order_readings(&kinds, display)?;
    // An unknown frame is planned as a reference unless this container's
    // order came from the splitter, which `unknown_as_b` says. The order
    // check still runs either way, so a table whose order is not
    // 6.1.1.11's is refused whatever the unknown frames read as.
    if unknown_as_b {
        for (kind, b_frame) in kinds.iter_mut().zip(b_frames) {
            if b_frame {
                *kind = FrameKind::UnknownB;
            }
        }
    }
    // One quant matrix header slot per readable sequence header, not one
    // per sample, so a stream with few headers never reserves a heap of
    // one a sample.
    let header_slots = syntax
        .iter()
        .filter(|sample| matches!(&sample.sequence, Some(Ok(_))))
        .count();
    let mut headers = Vec::new();
    headers
        .try_reserve_exact(header_slots)
        .map_err(|_| refusal("a header table larger than this build allocates"))?;
    let mut first_fields: Option<SequenceFields> = None;
    let mut frames = Vec::new();
    frames
        .try_reserve_exact(syntax.len())
        .map_err(|_| refusal("a frame table larger than this build allocates"))?;
    let mut is_start = Vec::with_capacity(syntax.len());
    // The two most recent reference frames, older then newer.
    let mut older: Option<usize> = None;
    let mut newer: Option<usize> = None;
    // A group header read and not yet followed by its first I-frame, with
    // whether its leading B-frames lose their forward reference.
    let mut group_pending: Option<bool> = None;
    // While the leading B-frames of a group follow its first I-frame,
    // whether they lose their forward reference.
    let mut leading_cut: Option<bool> = None;
    // Whether a picture since the last sequence header carried a quant
    // matrix extension.
    let mut matrices_changed = false;
    // Whether the next coded frame is the first after a sequence header.
    let mut after_header = false;
    // Whether the last sequence header could not be read. Its matrices are
    // not known, 6.3.11, so no frame is a random access point until the
    // next readable one.
    let mut unread_header = false;
    for (position, ((sample, kind), fault)) in syntax.into_iter().zip(kinds).zip(faults).enumerate()
    {
        let sequence_header = match sample.sequence {
            Some(Ok((fields, matrices))) => {
                match first_fields {
                    None => {
                        check_sequence(&fields)?;
                        first_fields = Some(fields);
                    }
                    Some(first) if first != fields => {
                        return Err(refusal(
                            "a repeat sequence header whose fields differ from the first, which 6.1.1.6 forbids",
                        ));
                    }
                    Some(_) => {}
                }
                headers.push(matrices);
                matrices_changed = false;
                after_header = true;
                unread_header = false;
                Some(headers.len() - 1)
            }
            Some(Err(_)) => {
                unread_header = true;
                after_header = false;
                None
            }
            None => None,
        };
        let governing = headers.len().checked_sub(1).ok_or_else(|| {
            refusal("a first sample in coded order with no sequence header, 6.1.1.6")
        })?;
        if after_header && kind == FrameKind::Bidirectional {
            return Err(refusal(
                "a B-frame first after a sequence header, which 6.1.1.11 forbids",
            ));
        }
        after_header = false;
        match sample.group {
            Some(Ok(group)) => {
                if !(matches!(kind, FrameKind::Intra) || kind.is_unknown()) {
                    return Err(refusal(
                        "a group of pictures whose first coded frame is not an I-frame, which 6.1.1.7 forbids",
                    ));
                }
                group_pending = Some(group.closed_gop || group.broken_link);
            }
            // The flags are not known, so the group's leading B-frames are
            // planned without a forward reference. Each is decoded through
            // this sample, whose fault refuses it first.
            Some(Err(_)) => group_pending = Some(true),
            None => {}
        }
        let (forward, backward) = match kind {
            // An unknown frame names no reference, so its decode reaches the
            // picture layer, which refuses it by name.
            FrameKind::Intra | FrameKind::Unknown => {
                leading_cut = group_pending.take();
                (None, None)
            }
            FrameKind::Predictive => {
                leading_cut = None;
                (newer, None)
            }
            FrameKind::Bidirectional | FrameKind::UnknownB => {
                let cut = leading_cut == Some(true);
                (if cut { None } else { older }, newer)
            }
        };
        // Plan item 1, with 6.3.11's matrices known: an I-frame after a
        // sequence header, or after a group header with no matrix change
        // since the sequence header, whose own headers are all read.
        is_start.push(
            kind == FrameKind::Intra
                && fault.is_none()
                && !unread_header
                && (sequence_header.is_some()
                    || (matches!(sample.group, Some(Ok(_))) && !matrices_changed)),
        );
        if sample.quant_matrix_extension {
            matrices_changed = true;
        }
        if kind.is_reference() {
            older = newer;
            newer = Some(position);
        }
        let pictures = sample
            .pictures
            .into_iter()
            .map(|(range, _, structure)| CodedPicture { range, structure })
            .collect();
        frames.push(CodedFrame {
            pictures,
            kind,
            sequence_header,
            governing,
            quant_matrix_extension: sample.quant_matrix_extension,
            forward,
            backward,
            start: None,
            fault,
            position_unknown: false,
        });
    }
    let mut latest = Vec::with_capacity(frames.len());
    let mut last_start = None;
    for &start in &is_start {
        if start {
            last_start = Some(latest.len());
        }
        latest.push(last_start);
    }
    for (position, frame) in frames.iter_mut().enumerate() {
        // The earliest frame this one needs: its forward reference, which
        // for a B-frame comes before its backward one, else itself.
        let needed = if frame.kind.is_reference() {
            position
        } else {
            frame.forward.or(frame.backward).unwrap_or(position)
        };
        frame.start = latest.get(needed).copied().flatten();
    }
    let fields = first_fields.ok_or_else(|| refusal("a stream with no sequence header"))?;
    Ok((frames, headers, fields))
}

/// One reading of 6.1.1.11's output in progress: the reference held for
/// output, and how many of the table's known frames it has output in
/// order. Every unknown frame held is one value, `usize::MAX`, since its
/// output checks nothing.
type Reading = (Option<usize>, usize);

/// 6.1.1.11's frame re-ordering from the coded order alone, checked
/// against the table's presentation order. A B-frame is output as it is
/// decoded, an I-frame or P-frame when the next one is decoded, and the
/// last one at the end. An unknown frame may have been either, so the
/// table passes when some reading of every unknown frame shows the known
/// frames in its order, and an unknown frame's own position is not
/// checked. Returns, for each coded position, whether the frame is an
/// unknown one that every passing reading takes for a B-frame.
///
/// The readings between two unknown frames follow from the frames whose
/// kind is known, so they are kept only at each unknown frame, as a layer
/// of at most a few readings, with the reading each choice leads to in the
/// next layer. A backward pass then marks the readings that end in the
/// table's order, and a choice is possible when it leads to one.
fn order_readings(kinds: &[FrameKind], display: &[usize]) -> Result<Vec<bool>, VideoError> {
    let unknown = |position: usize| kinds.get(position).is_none_or(|kind| kind.is_unknown());
    let known: Vec<usize> = display
        .iter()
        .copied()
        .filter(|&position| !unknown(position))
        .collect();
    let output = |(held, matched): Reading, shown: Option<usize>| match shown {
        Some(position) if !unknown(position) => {
            (known.get(matched) == Some(&position)).then_some((held, matched + 1))
        }
        _ => Some((held, matched)),
    };
    // One frame decoded as a reference or as a B-frame.
    let step = |reading: Reading, position: usize, reference: bool| {
        let holds = if unknown(position) {
            usize::MAX
        } else {
            position
        };
        if reference {
            output((Some(holds), reading.1), reading.0)
        } else {
            output(reading, Some(position))
        }
    };
    // The frames of known kind in `from..to`.
    let run = |mut reading: Reading, from: usize, to: usize| {
        for position in from..to {
            let reference = kinds.get(position).is_some_and(|kind| kind.is_reference());
            reading = step(reading, position, reference)?;
        }
        Some(reading)
    };
    let complete = |(held, matched): Reading| {
        output((None, matched), held).is_some_and(|(_, matched)| matched == known.len())
    };
    let refused = || refusal("a presentation order other than the frame re-ordering of 6.1.1.11");
    let unknowns: Vec<usize> = (0..kinds.len())
        .filter(|&position| unknown(position))
        .collect();
    let mut b_frames = vec![false; kinds.len()];
    let Some(&first) = unknowns.first() else {
        return run((None, 0), 0, kinds.len())
            .filter(|&reading| complete(reading))
            .map(|_| b_frames)
            .ok_or_else(refused);
    };
    // layers[i] holds the readings before unknown frame i, and edges[i][j]
    // where reading j leads as a B-frame and as a reference: an index into
    // layers[i + 1], or for the last unknown frame Some(0) for a complete
    // reading.
    let mut layers: Vec<Vec<Reading>> = vec![run((None, 0), 0, first).into_iter().collect()];
    let mut edges: Vec<Vec<[Option<usize>; 2]>> = Vec::with_capacity(unknowns.len());
    for (index, &position) in unknowns.iter().enumerate() {
        let to = unknowns.get(index + 1).copied();
        let mut next: Vec<Reading> = Vec::new();
        let mut layer_edges = Vec::new();
        for &reading in layers.get(index).map(Vec::as_slice).unwrap_or_default() {
            let mut choice = [None, None];
            for (slot, reference) in choice.iter_mut().zip([false, true]) {
                let after = step(reading, position, reference)
                    .and_then(|after| run(after, position + 1, to.unwrap_or(kinds.len())));
                *slot = match (after, to) {
                    (Some(after), None) => complete(after).then_some(0),
                    (Some(after), Some(_)) => Some(
                        next.iter()
                            .position(|known_reading| *known_reading == after)
                            .unwrap_or_else(|| {
                                next.push(after);
                                next.len() - 1
                            }),
                    ),
                    (None, _) => None,
                };
            }
            layer_edges.push(choice);
        }
        edges.push(layer_edges);
        layers.push(next);
    }
    // Backward: which readings of each layer reach a complete reading.
    let mut live_next = vec![true];
    let mut feasible = vec![[false, false]; unknowns.len()];
    for index in (0..unknowns.len()).rev() {
        let layer_edges = edges.get(index).map(Vec::as_slice).unwrap_or_default();
        let live: Vec<bool> = layer_edges
            .iter()
            .map(|choice| {
                let mut any = false;
                for (slot, target) in choice.iter().enumerate() {
                    let reaches = target
                        .is_some_and(|target| live_next.get(target).copied().unwrap_or(false));
                    if reaches && let Some(possible) = feasible.get_mut(index) {
                        if let Some(flag) = possible.get_mut(slot) {
                            *flag = true;
                        }
                        any = true;
                    }
                }
                any
            })
            .collect();
        live_next = live;
    }
    if !live_next.iter().any(|&live| live) {
        return Err(refused());
    }
    for (&position, [as_b_frame, as_reference]) in unknowns.iter().zip(feasible) {
        if let Some(flag) = b_frames.get_mut(position) {
            *flag = as_b_frame && !as_reference;
        }
    }
    Ok(b_frames)
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use super::{CodedFrame, CodedPicture, Mpeg2Session};
    use crate::video::mpeg2::picture::QuantMatrices;
    use crate::video::{VideoCodec, VideoError, bits::Writer, demux};

    /// Opens a session over an elementary stream through F-241's demuxer.
    fn open(stream: &[u8]) -> Result<Mpeg2Session, VideoError> {
        let table = demux(stream, VideoCodec::Mpeg2)?;
        Mpeg2Session::open(&table, stream)
    }

    /// One start code of the value given with the written body, 5.2.1.
    fn unit(code: u8, writer: &Writer) -> Vec<u8> {
        let mut out = vec![0, 0, 1, code];
        out.extend(writer.bytes());
        out
    }

    /// sequence_header 6.2.2.1 for 16 by 32 at frame_rate_code 3 and
    /// sequence_extension 6.2.2.3, interlaced, progressive_sequence 0,
    /// low_delay 0.
    fn sequence() -> Vec<u8> {
        let mut header = Writer::default();
        header
            .u(12, 16)
            .u(12, 32)
            .u(4, 1)
            .u(4, 3)
            .u(18, 1)
            .flag(true)
            .u(10, 1);
        header.flag(false).flag(false).flag(false);
        let mut extension = Writer::default();
        extension
            .u(4, 0b0001)
            .u(8, 0x48)
            .flag(false)
            .u(2, 1)
            .u(2, 0)
            .u(2, 0);
        extension
            .u(12, 0)
            .flag(true)
            .u(8, 0)
            .flag(false)
            .u(2, 0)
            .u(5, 0);
        [unit(0xB3, &header), unit(0xB5, &extension)].concat()
    }

    /// group_of_pictures_header, 6.2.2.6: a zero time_code with its marker
    /// bit, closed_gop 1 and broken_link 0.
    fn group_header() -> Vec<u8> {
        let mut group = Writer::default();
        group.u(12, 0).flag(true).u(12, 0).flag(true).flag(false);
        unit(0xB8, &group)
    }

    /// picture_coding_extension 6.2.3.1 with the picture_structure given.
    /// A frame picture carries frame_pred_frame_dct 1, which 6.3.10 reads
    /// beside the dct_type it would otherwise code, and chroma_420_type
    /// and progressive_frame 1, as a frame picture of a 4:2:0 sequence
    /// carries them. A field picture carries the three clear.
    fn coding_extension(picture_structure: u64) -> Vec<u8> {
        let frame = picture_structure == 0b11;
        let mut coding = Writer::default();
        coding
            .u(4, 0b1000)
            .u(16, 0xFFFF)
            .u(2, 0)
            .u(2, picture_structure);
        // top_field_first, concealment_motion_vectors, q_scale_type,
        // intra_vlc_format, alternate_scan and repeat_first_field clear.
        coding
            .flag(false)
            .flag(frame)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(frame);
        coding.flag(frame).flag(false);
        unit(0xB5, &coding)
    }

    /// One slice, 6.2.4, its quantiser_scale_code and payload.
    fn slice_unit() -> Vec<u8> {
        let mut slice = Writer::default();
        slice.u(5, 1).flag(false).u(8, 0x80);
        unit(0x01, &slice)
    }

    /// One intra picture, 6.2.3 and 6.2.3.1, of the temporal_reference and
    /// picture_structure given, with one slice.
    fn picture(temporal_reference: u64, picture_structure: u64) -> Vec<u8> {
        let mut header = Writer::default();
        header
            .u(10, temporal_reference)
            .u(3, 0b001)
            .u(16, 0xFFFF)
            .flag(false);
        [
            unit(0x00, &header),
            coding_extension(picture_structure),
            slice_unit(),
        ]
        .concat()
    }

    /// The exact heap a three-sample elementary stream retains, each sample
    /// carrying its own sequence header, so the headers' term of
    /// `retained_bytes` is load bearing: one `QuantMatrices` a sample, on top
    /// of one presentation position, one coded frame record and one coded
    /// picture record a sample, and the stream's own bytes with one sequence
    /// end code between each two samples. Every element size comes from
    /// [`std::mem::size_of`], the two records' from this module's own
    /// `CodedFrame` and `CodedPicture`, which are private.
    #[test]
    fn a_sample_carrying_a_sequence_header_counts_its_quant_matrix_headers()
    -> Result<(), VideoError> {
        let samples = [
            [sequence(), picture(0, 0b11)].concat(),
            [sequence(), picture(1, 0b11)].concat(),
            [sequence(), picture(2, 0b11)].concat(),
        ];
        let stream = samples.concat();
        let session = open(&stream)?;
        assert_eq!(session.sample_count(), samples.len());
        // The stream is the samples' bytes and one sequence end code between
        // each two of them, one presentation position, one coded frame
        // record, one coded picture record and one QuantMatrices a sample.
        // `retained_bytes` reports one total of the session's tables' own
        // capacities, so this equality pins each term only while
        // `shrink_to_fit` has left every capacity at its length, which the
        // standard does not guarantee and the LLD records. Every term can
        // only be pinned by assuming that, because the session reports no
        // per-table capacity. On a target whose allocator rounds a capacity
        // up, the equality runs red without a regression.
        let stream_bytes: usize =
            samples.iter().map(|sample| sample.len()).sum::<usize>() + 4 * (samples.len() - 1);
        let per_sample = size_of::<usize>()
            + size_of::<CodedFrame>()
            + size_of::<CodedPicture>()
            + size_of::<QuantMatrices>();
        let expected = stream_bytes + samples.len() * per_sample;
        let retained = session.retained_bytes();
        assert_eq!(retained, expected, "the tables retain a different heap");
        Ok(())
    }

    /// The exact heap one field-pair sample retains: one coded frame of two
    /// field pictures, so the pictures' term of `retained_bytes` is load
    /// bearing at two coded picture records, on top of one presentation
    /// position, one coded frame record and the one sequence header's
    /// `QuantMatrices`, and the sample's own bytes, with no sequence end code
    /// in a one-sample stream. Every element size comes from
    /// [`std::mem::size_of`], and the capacity assumption the three-sample
    /// test's comment states applies here too.
    #[test]
    fn a_field_pair_sample_counts_two_pictures() -> Result<(), VideoError> {
        let sample = [
            sequence(),
            group_header(),
            picture(0, 0b01),
            picture(0, 0b10),
        ]
        .concat();
        let session = open(&sample)?;
        assert_eq!(session.sample_count(), 1);
        // One presentation position, one coded frame record, two coded
        // picture records and one QuantMatrices, and the sample's own bytes.
        let expected = sample.len()
            + size_of::<usize>()
            + size_of::<CodedFrame>()
            + 2 * size_of::<CodedPicture>()
            + size_of::<QuantMatrices>();
        let retained = session.retained_bytes();
        assert_eq!(retained, expected, "the tables retain a different heap");
        Ok(())
    }
}
